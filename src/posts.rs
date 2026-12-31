use crate::{
    App,
    auth::{User, current},
    db::sql,
    http::*,
    site::{Article, Site},
};
use axum::{
    Json,
    extract::{Path, State},
    http::HeaderMap,
};
use chrono::{SecondsFormat, Utc};
use sea_orm::{ConnectionTrait, FromQueryResult, TransactionTrait};
use serde::{Deserialize, Serialize};

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}
pub fn id() -> String {
    aster_forge_crypto::bytes_to_hex(&rand::random::<[u8; 16]>())
}

#[derive(FromQueryResult, Serialize)]
pub struct Post {
    id: String,
    author_id: String,
    author: String,
    title: String,
    head: i64,
    published: Option<i64>,
    blocked: i64,
    trashed: i64,
    reason: String,
    generation: i64,
    updated_at: String,
}

#[derive(Serialize, FromQueryResult)]
struct Version {
    revision: i64,
    title: String,
    content: String,
    saved_at: String,
    saved_by: String,
}

#[derive(Serialize)]
pub struct Detail {
    post: Post,
    versions: Vec<Version>,
}

const SELECT: &str = "SELECT p.id,p.author AS author_id,u.nickname AS author,p.head,p.published,p.blocked,p.trashed,p.reason,p.generation,p.updated_at,v.title FROM ab_posts p JOIN ab_users u ON u.id=p.author JOIN ab_versions v ON v.post_id=p.id AND v.revision=p.head";
fn query(
    db: &impl ConnectionTrait,
    clause: &'static str,
    values: Vec<sea_orm::Value>,
) -> sea_orm::Statement {
    let mut stmt = sql(db, clause, values);
    stmt.sql = format!("{SELECT} {}", stmt.sql);
    stmt
}
impl User {
    pub fn scope(&self) -> Result<Option<String>> {
        match self.role.as_str() {
            "admin" => Ok(None),
            "author" => Ok(Some(self.id.clone())),
            _ => Err(FORBIDDEN),
        }
    }
    pub fn can_manage(&self, author: &str) -> Result<()> {
        if self.scope()?.is_some_and(|owner| owner != author) {
            return Err(FORBIDDEN);
        }
        Ok(())
    }
}
pub async fn list(State(app): State<App>, h: HeaderMap) -> Result<Json<Vec<Post>>> {
    let db = &app.db;
    let scope = current(db, &h).await?.scope()?;
    let stmt = match scope {
        Some(id) => query(
            db,
            "WHERE p.author=? ORDER BY p.updated_at DESC",
            vec![id.into()],
        ),
        None => query(db, "ORDER BY p.updated_at DESC", vec![]),
    };
    Ok(Json(Post::find_by_statement(stmt).all(db).await?))
}
async fn find(db: &impl ConnectionTrait, user: &User, id: &str) -> Result<Post> {
    let post = Post::find_by_statement(query(db, "WHERE p.id=?", vec![id.into()]))
        .one(db)
        .await?
        .ok_or(MISSING)?;
    user.can_manage(&post.author_id)?;
    Ok(post)
}
pub async fn detail(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Detail>> {
    let db = app.db.begin().await?;
    let user = current(&db, &h).await?;
    let post = find(&db, &user, &id).await?;
    let versions = Version::find_by_statement(sql(
        &db,
        "SELECT v.revision,v.title,v.content,v.saved_at,u.nickname AS saved_by FROM ab_versions v JOIN ab_users u ON u.id=v.saved_by WHERE v.post_id=? ORDER BY v.revision DESC",
        [id.into()],
    ))
    .all(&db)
    .await?;
    db.commit().await?;
    Ok(Json(Detail { post, versions }))
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Action {
    Save,
    Publish,
    PublishDraft,
    Withdraw,
    Block,
    Unblock,
    Trash,
    Restore,
    Purge,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    action: Action,
    id: Option<String>,
    generation: Option<i64>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    content: String,
    #[serde(default)]
    reason: String,
}

pub async fn change(
    State(app): State<App>,
    h: HeaderMap,
    Json(input): Json<Change>,
) -> Result<Json<String>> {
    // A disconnected client must not cancel a commit between the DB and site swap.
    tokio::spawn(apply(app, h, input))
        .await
        .map_err(internal)?
        .map(Json)
}

async fn saved_content(db: &impl ConnectionTrait, post: &Post) -> Result<String> {
    let row = db
        .query_one_raw(sql(
            db,
            "SELECT content FROM ab_versions WHERE post_id=? AND revision=?",
            [post.id.clone().into(), post.head.into()],
        ))
        .await?
        .ok_or(MISSING)?;
    Ok(row.try_get("", "content")?)
}

async fn apply(app: App, h: HeaderMap, c: Change) -> Result<String> {
    use Action::*;
    let _lock = app.writes.lock().await;
    let db = app.db.begin().await?;
    let user = current(&db, &h).await?;
    user.scope()?;
    let time = now();
    let admin = user.role == "admin";
    let mut p = if let Some(id) = &c.id {
        let row = find(&db, &user, id).await?;
        if Some(row.generation) != c.generation {
            return Err(CONFLICT);
        }
        row
    } else {
        if !matches!(c.action, Save | Publish) {
            return Err(MISSING);
        }
        let id = id();
        db.execute_raw(sql(
            &db,
            "INSERT INTO ab_posts (id,author,head,updated_at) VALUES (?,?,0,?)",
            [
                id.clone().into(),
                user.id.clone().into(),
                time.clone().into(),
            ],
        ))
        .await?;
        Post {
            id,
            author_id: user.id.clone(),
            author: user.nickname.clone(),
            head: 0,
            title: String::new(),
            reason: String::new(),
            trashed: 0,
            blocked: 0,
            generation: 1,
            published: None,
            updated_at: time.clone(),
        }
    };
    let live = p.published.is_some();
    if (p.trashed == 1) != matches!(c.action, Restore | Purge) {
        return Err(CONFLICT);
    }
    match c.action {
        Save | Publish => {
            let publishing = c.action == Publish;
            if (publishing && p.blocked == 1) || (!publishing && live) {
                return Err(FORBIDDEN);
            }
            let title = c.title.trim();
            if title.is_empty()
                || title.chars().count() > 160
                || c.content.len() > 60000
                || (publishing && c.content.trim().is_empty())
            {
                return Err(invalid(
                    "标题需 1–160 个字符，正文最多 60000 字节，发布时不能为空",
                ));
            }
            let changed =
                p.head == 0 || title != p.title || saved_content(&db, &p).await? != c.content;
            if changed {
                p.head += 1;
                db.execute_raw(sql(&db,"INSERT INTO ab_versions (post_id,revision,title,content,saved_by,saved_at) VALUES (?,?,?,?,?,?)",
                  [p.id.clone().into(),p.head.into(),title.into(),c.content.into(),user.id.into(),time.clone().into()])).await?;
            }
            p.published = publishing.then_some(p.head);
        }
        PublishDraft if !live && p.blocked == 0 => {
            if saved_content(&db, &p).await?.trim().is_empty() {
                return Err(invalid("草稿正文为空，请编辑文章后再发布"));
            }
            p.published = Some(p.head);
        }
        Withdraw if live && p.author_id == user.id => p.published = None,
        Block if live && admin && p.author_id != user.id => {
            if c.reason.trim().is_empty() || c.reason.chars().count() > 512 {
                return Err(invalid("请填写下架原因，最多 512 字"));
            }
            p.blocked = 1;
            p.published = None;
            p.reason = c.reason;
        }
        Unblock if p.blocked == 1 && admin => {
            p.blocked = 0;
            p.reason.clear()
        }
        Trash => {
            p.trashed = 1;
            p.published = None
        }
        Restore => p.trashed = 0,
        Purge => {
            db.execute_raw(sql(
                &db,
                "DELETE FROM ab_posts WHERE id=? AND trashed=1",
                [p.id.clone().into()],
            ))
            .await?;
            db.commit().await?;
            return Ok(p.id);
        }
        _ => return Err(FORBIDDEN),
    }
    let published_at = p.published.map(|_| time.clone());
    let n=db.execute_raw(sql(&db,"UPDATE ab_posts SET head=?,published=?,published_at=?,blocked=?,trashed=?,reason=?,updated_at=?,generation=generation+1 WHERE id=? AND generation=?",
        [p.head.into(),p.published.into(),published_at.into(),p.blocked.into(),p.trashed.into(),p.reason.into(),time.into(),p.id.clone().into(),p.generation.into()])).await?;
    if n.rows_affected() != 1 {
        return Err(CONFLICT);
    }
    if live || p.published.is_some() {
        // Hold readers back during takedowns. On an ambiguous commit, fail closed.
        let mut barrier = if live && p.published.is_none() {
            Some(app.release.write().await)
        } else {
            None
        };
        let next = render(&db, &app.title).await;
        if let Err(ref e) = next
            && barrier.is_none()
        {
            return Err(internal(e));
        }
        let mut release = match barrier.take() {
            Some(lock) => lock,
            None => app.release.write().await,
        };
        *release = None;
        db.commit().await?;
        *release = Some(next.map_err(internal)?);
    } else {
        db.commit().await?
    }
    Ok(p.id)
}

pub async fn render(db: &impl ConnectionTrait, title: &str) -> anyhow::Result<Site> {
    let mut articles = vec![];
    for row in db.query_all_raw(sql(db,"SELECT p.id,u.nickname AS author,p.published_at,v.title,v.content FROM ab_posts p JOIN ab_users u ON u.id=p.author JOIN ab_versions v ON v.post_id=p.id AND v.revision=p.published WHERE p.trashed=0 AND p.blocked=0 ORDER BY p.published_at DESC,p.id",[])).await?{
        let date:String=row.try_get("","published_at")?;
        articles.push(Article{id:row.try_get("","id")?,author:row.try_get("","author")?,title:row.try_get("","title")?,content:row.try_get("","content")?,date:date.chars().take(10).collect()});
    }
    let title = title.to_owned();
    tokio::task::spawn_blocking(move || Site::build(&title, articles)).await?
}
