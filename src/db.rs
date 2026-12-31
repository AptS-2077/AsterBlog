use aster_forge_db::DatabaseConfigInput;
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement, TransactionTrait, Value};

pub async fn connect(url: &str) -> anyhow::Result<DatabaseConnection> {
    let config = DatabaseConfigInput::default().resolve(url)?;
    let writer = config.opener().open().await?;
    Ok(writer.writer().clone())
}

// Static SQL only, '?' exclusively for bound values. PostgreSQL numbers them.
pub fn sql(
    db: &impl ConnectionTrait,
    text: &'static str,
    values: impl IntoIterator<Item = Value>,
) -> Statement {
    let backend = db.get_database_backend();
    let mut sql = text.to_owned();
    if backend == DbBackend::Postgres {
        for n in 1..=text.matches('?').count() {
            sql = sql.replacen('?', &format!("${n}"), 1);
        }
    }
    Statement::from_sql_and_values(backend, sql, values)
}

pub async fn migrate(db: &DatabaseConnection) -> anyhow::Result<()> {
    db.execute_unprepared("CREATE TABLE IF NOT EXISTS ab_schema (version_no BIGINT PRIMARY KEY)")
        .await?;
    let version = db
        .query_one_raw(sql(
            db,
            "SELECT version_no FROM ab_schema ORDER BY version_no DESC LIMIT 1",
            [],
        ))
        .await?
        .map(|row| row.try_get::<i64>("", "version_no"))
        .transpose()?
        .unwrap_or(0);
    match version {
        0 => install_v1(db).await?,
        1 => (),
        2 => return Ok(()),
        _ => anyhow::bail!("Unsupported schema version {version}"),
    }
    migrate_accounts(db).await
}

async fn install_v1(db: &DatabaseConnection) -> anyhow::Result<()> {
    for statement in include_str!("../migration/001.sql")
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        db.execute_unprepared(statement).await?;
    }
    db.execute_unprepared("INSERT INTO ab_schema (version_no) VALUES (1)")
        .await?;
    Ok(())
}

// MySQL commits DDL separately. Inspect the schema before each restartable step.
// Renaming the PK preserves the existing FK constraints on all three engines.
async fn migrate_accounts(db: &DatabaseConnection) -> anyhow::Result<()> {
    let columns = match db.get_database_backend() {
        DbBackend::Sqlite => "SELECT name AS col FROM pragma_table_info('ab_users')",
        DbBackend::Postgres => {
            "SELECT column_name AS col FROM information_schema.columns WHERE table_schema=current_schema() AND table_name='ab_users'"
        }
        DbBackend::MySql => {
            "SELECT COLUMN_NAME AS col FROM information_schema.columns WHERE TABLE_SCHEMA=DATABASE() AND TABLE_NAME='ab_users'"
        }
        _ => anyhow::bail!("Unsupported database"),
    };
    let cols = db
        .query_all_raw(sql(db, columns, []))
        .await?
        .iter()
        .map(|r| r.try_get::<String>("", "col"))
        .collect::<Result<Vec<_>, _>>()?;
    for (column, ddl) in [
        ("id", "ALTER TABLE ab_users RENAME COLUMN name TO id"),
        (
            "username",
            "ALTER TABLE ab_users ADD COLUMN username VARCHAR(32) NOT NULL DEFAULT ''",
        ),
        (
            "nickname",
            "ALTER TABLE ab_users ADD COLUMN nickname VARCHAR(64) NOT NULL DEFAULT ''",
        ),
    ] {
        if !cols.iter().any(|c| c == column) {
            db.execute_unprepared(ddl).await?;
        }
    }
    let tx = db.begin().await?;
    // Insert the new parent first, then move its references before retiring the old row.
    // A committed batch is safe to skip if the process stopped before indexing.
    for row in tx
        .query_all_raw(sql(&tx, "SELECT id FROM ab_users WHERE username=''", []))
        .await?
    {
        let old: String = row.try_get("", "id")?;
        let id = crate::posts::id();
        tx.execute_raw(sql(
            &tx,
            "INSERT INTO ab_users(id,username,nickname,password_hash,avatar,role,disabled)
             SELECT ?,id,id,password_hash,avatar,role,disabled FROM ab_users WHERE id=?",
            [id.clone().into(), old.clone().into()],
        ))
        .await?;
        for statement in [
            "UPDATE ab_sessions SET account=? WHERE account=?",
            "UPDATE ab_posts SET author=? WHERE author=?",
            "UPDATE ab_versions SET saved_by=? WHERE saved_by=?",
            "UPDATE ab_comments SET account=?,nickname='' WHERE account=?",
            "UPDATE ab_comments SET acted_by=? WHERE acted_by=?",
        ] {
            tx.execute_raw(sql(&tx, statement, [id.clone().into(), old.clone().into()]))
                .await?;
        }
        tx.execute_raw(sql(
            &tx,
            "DELETE FROM ab_users WHERE id=? AND username=''",
            [old.into()],
        ))
        .await?;
    }
    tx.commit().await?;
    if db.get_database_backend() == DbBackend::MySql {
        if db.query_one_raw(sql(db,"SELECT 1 FROM information_schema.statistics WHERE table_schema=DATABASE() AND table_name='ab_users' AND index_name='ab_users_username'",[])).await?.is_none() {
            db.execute_unprepared("CREATE UNIQUE INDEX ab_users_username ON ab_users(username)").await?;
        }
    } else {
        db.execute_unprepared(
            "CREATE UNIQUE INDEX IF NOT EXISTS ab_users_username ON ab_users(username)",
        )
        .await?;
    }
    db.execute_unprepared("UPDATE ab_schema SET version_no=2 WHERE version_no=1")
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn resumes_legacy_accounts_without_reassigning_ids() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let db = connect(&format!(
            "sqlite://{}/legacy.sqlite?mode=rwc",
            dir.path().display()
        ))
        .await?;
        db.execute_unprepared("CREATE TABLE ab_schema (version_no BIGINT PRIMARY KEY)")
            .await?;
        install_v1(&db).await?;
        for statement in [
            "INSERT INTO ab_users(name,password_hash,role) VALUES ('alice','hash','author')",
            "INSERT INTO ab_sessions VALUES ('session','alice',10)",
            "INSERT INTO ab_posts(id,author,head,updated_at) VALUES ('p','alice',1,'now')",
            "INSERT INTO ab_versions VALUES ('p',1,'title','body','alice','now')",
            "INSERT INTO ab_comments(id,post_id,nickname,account,avatar,website,message,ip,status,acted_by,created_at)
             VALUES ('c','p','alice','alice','','','text','127.0.0.1','public','alice','now')",
            "ALTER TABLE ab_users RENAME COLUMN name TO id",
        ] {
            db.execute_unprepared(statement).await?;
        }
        migrate(&db).await?;
        let read_id = || async {
            let row = db
                .query_one_raw(sql(
                    &db,
                    "SELECT u.id FROM ab_users u JOIN ab_sessions s ON u.id=s.account
                 JOIN ab_posts p ON p.author=u.id JOIN ab_versions v ON v.saved_by=u.id
                 JOIN ab_comments c ON c.account=u.id AND c.acted_by=u.id
                 WHERE u.username='alice' AND u.nickname='alice' AND u.password_hash='hash'",
                    [],
                ))
                .await?
                .expect("legacy references must resolve");
            anyhow::Ok(row.try_get::<String>("", "id")?)
        };
        let id = read_id().await?;
        assert_ne!(id, "alice");
        // Simulate a stop after indexing, just before recording the version.
        db.execute_unprepared("UPDATE ab_schema SET version_no=1")
            .await?;
        migrate(&db).await?;
        assert_eq!(read_id().await?, id);
        assert!(
            db.query_all_raw(sql(&db, "PRAGMA foreign_key_check", []))
                .await?
                .is_empty()
        );
        Ok(())
    }
}
