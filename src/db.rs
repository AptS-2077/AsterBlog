use aster_forge_db::DatabaseConfigInput;
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement, Value};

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
    if let Some(row) = db
        .query_one_raw(sql(
            db,
            "SELECT version_no FROM ab_schema ORDER BY version_no DESC LIMIT 1",
            [],
        ))
        .await?
    {
        anyhow::ensure!(
            row.try_get::<i64>("", "version_no")? == 1,
            "Unsupported schema version"
        );
        return Ok(());
    }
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
