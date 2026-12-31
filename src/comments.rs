use crate::{
    App, Blog,
    auth::current,
    db::sql,
    http::*,
    posts::{id, now},
};
use axum::{
    Json,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
};
use sea_orm::{ConnectionTrait, FromQueryResult};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, SocketAddr};

impl Blog {
    pub fn peer(&self, h: &HeaderMap, peer: IpAddr) -> IpAddr {
        if self.proxy == Some(peer)
            && let Some(ip) = h
                .get("x-real-ip")
                .and_then(|s| s.to_str().ok())
                .and_then(|s| s.parse().ok())
        {
            return ip;
        }
        peer
    }
}
pub fn avatar_key(email: &str) -> Result<String> {
    let email = email.trim().to_lowercase();
    if email.is_empty() {
        return Ok(String::new());
    }
    if email.len() > 254
        || email.contains(char::is_whitespace)
        || email
            .split_once('@')
            .is_none_or(|(n, d)| n.is_empty() || d.is_empty() || d.contains('@'))
    {
        return Err(invalid("请检查邮箱地址"));
    }
    Ok(aster_forge_crypto::sha256_hex(email.as_bytes()))
}
fn serialize_login<S: serde::Serializer>(
    account: &Option<String>,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    serializer.serialize_bool(account.is_some())
}

#[derive(FromQueryResult, Serialize)]
pub struct PublicComment {
    id: String,
    nickname: String,
    #[serde(rename = "logged_in", serialize_with = "serialize_login")]
    account: Option<String>,
    message: String,
    created_at: String,
    website: String,
}

pub async fn list(
    State(app): State<App>,
    Path(post): Path<String>,
) -> Result<Json<Vec<PublicComment>>> {
    let db = &app.db;
    let stmt = sql(
        db,
        "SELECT c.id,COALESCE(u.nickname,c.nickname) AS nickname,c.account,c.message,c.created_at,c.website
         FROM ab_comments c JOIN ab_posts p ON c.post_id=p.id
         LEFT JOIN ab_users u ON u.id=c.account WHERE p.id=? AND p.published IS NOT NULL AND c.status='public' ORDER BY c.created_at",
        [post.into()],
    );
    Ok(Json(PublicComment::find_by_statement(stmt).all(db).await?))
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Input {
    nickname: String,
    email: String,
    website: String,
    message: String,
    anonymous: bool,
}
pub async fn submit(
    State(app): State<App>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Path(post): Path<String>,
    h: HeaderMap,
    Json(c): Json<Input>,
) -> Result<Json<String>> {
    let ip = app.peer(&h, addr.ip());
    app.comment_guard.check(ip)?;
    let _guard = app.writes.lock().await;
    let db = &app.db;
    if db
        .query_one_raw(sql(
            db,
            "SELECT id FROM ab_posts WHERE id=? AND published IS NOT NULL",
            [post.clone().into()],
        ))
        .await?
        .is_none()
    {
        return Err(MISSING);
    }
    let (nickname, account, avatar, status) = if c.anonymous {
        let name = c.nickname.trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err(invalid("请输入昵称，最多 64 字"));
        }
        (name.to_owned(), None, avatar_key(&c.email)?, "pending")
    } else {
        let u = current(db, &h).await?;
        (String::new(), Some(u.id), String::new(), "public")
    };
    let website = if c.website.trim().is_empty() {
        String::new()
    } else {
        let url = url::Url::parse(c.website.trim()).map_err(|_| invalid("请检查网站地址"))?;
        if !matches!(url.scheme(), "http" | "https")
            || url.as_str().len() > 512
            || url.host().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(invalid("请使用 HTTP 或 HTTPS 网站地址"));
        }
        url.to_string()
    };
    let message = c.message.trim();
    if message.is_empty() || message.chars().count() > 2000 {
        return Err(invalid("评论需 1–2000 字"));
    }
    let previous = match &account {
        Some(id) => sql(
            db,
            "SELECT message FROM ab_comments WHERE post_id=? AND ip=? AND account=? ORDER BY created_at DESC LIMIT 1",
            [
                post.clone().into(),
                ip.to_string().into(),
                id.clone().into(),
            ],
        ),
        None => sql(
            db,
            "SELECT message FROM ab_comments WHERE post_id=? AND ip=? AND account IS NULL AND nickname=? ORDER BY created_at DESC LIMIT 1",
            [
                post.clone().into(),
                ip.to_string().into(),
                nickname.clone().into(),
            ],
        ),
    };
    if let Some(row) = db.query_one_raw(previous).await?
        && row.try_get::<String>("", "message")? == message
    {
        return Err(invalid("请勿重复提交相同评论"));
    }
    db.execute_raw(sql(db,"INSERT INTO ab_comments (id,post_id,nickname,account,avatar,website,message,ip,status,created_at) VALUES (?,?,?,?,?,?,?,?,?,?)",
        [id().into(),post.into(),nickname.into(),account.into(),avatar.into(),website.into(),message.into(),ip.to_string().into(),status.into(),now().into()])).await?;
    Ok(Json(status.to_owned()))
}

#[derive(FromQueryResult, Serialize)]
pub struct Moderation {
    id: String,
    nickname: String,
    #[serde(rename = "logged_in", serialize_with = "serialize_login")]
    account: Option<String>,
    message: String,
    ip: String,
    status: String,
    title: String,
    created_at: String,
    acted_by: Option<String>,
    acted_at: Option<String>,
}
pub async fn queue(State(app): State<App>, h: HeaderMap) -> Result<Json<Vec<Moderation>>> {
    let db = &app.db;
    let author = current(db, &h).await?.scope()?.unwrap_or_default();
    let stmt = sql(
        db,
        "SELECT c.id,COALESCE(u.nickname,c.nickname) AS nickname,c.account,c.message,c.ip,c.status,
                v.title,c.created_at,r.nickname AS acted_by,c.acted_at
         FROM ab_comments c JOIN ab_posts p ON p.id=c.post_id
         JOIN ab_versions v ON v.post_id=p.id AND v.revision=p.head
         LEFT JOIN ab_users u ON u.id=c.account LEFT JOIN ab_users r ON r.id=c.acted_by
         WHERE (p.author=? OR ?='') ORDER BY c.created_at DESC",
        [author.clone().into(), author.into()],
    );
    Ok(Json(Moderation::find_by_statement(stmt).all(db).await?))
}
#[derive(Deserialize)]
pub struct Review {
    id: String,
    from: String,
    to: String,
}
pub async fn review(
    State(app): State<App>,
    h: HeaderMap,
    Json(c): Json<Review>,
) -> Result<Json<()>> {
    let _guard = app.writes.lock().await;
    let db = &app.db;
    let user = current(db, &h).await?;
    let row = db
        .query_one_raw(sql(
            db,
            "SELECT p.author FROM ab_posts p JOIN ab_comments c ON c.post_id=p.id WHERE c.id=?",
            [c.id.clone().into()],
        ))
        .await?
        .ok_or(MISSING)?;
    user.can_manage(&row.try_get::<String>("", "author")?)?;
    if !matches!(
        (c.from.as_str(), c.to.as_str()),
        ("pending", "public" | "rejected") | ("public", "hidden") | ("hidden", "public")
    ) {
        return Err(CONFLICT);
    }
    let result = db
        .execute_raw(sql(
            db,
            "UPDATE ab_comments SET status=?,acted_by=?,acted_at=? WHERE id=? AND status=?",
            [
                c.to.into(),
                user.id.into(),
                now().into(),
                c.id.into(),
                c.from.into(),
            ],
        ))
        .await?;
    if result.rows_affected() != 1 {
        return Err(CONFLICT);
    }
    Ok(Json(()))
}

// The browser sees a comment id. Neither email nor hash is in the public DTO.
pub async fn image(State(app): State<App>, Path(id): Path<String>) -> Result<Response> {
    comment_image(&app, id, None).await
}

pub async fn moderation_image(
    State(app): State<App>,
    Path(id): Path<String>,
    h: HeaderMap,
) -> Result<Response> {
    let reviewer = current(&app.db, &h).await?;
    comment_image(&app, id, Some(reviewer)).await
}

async fn comment_image(
    app: &Blog,
    id: String,
    reviewer: Option<crate::auth::User>,
) -> Result<Response> {
    let row = app
        .db
        .query_one_raw(sql(
            &app.db,
            "SELECT COALESCE(u.avatar,c.avatar) AS digest, p.author, p.published, c.status
         FROM ab_comments c JOIN ab_posts p ON c.post_id=p.id
         LEFT JOIN ab_users u ON u.id=c.account WHERE c.id=?",
            [id.into()],
        ))
        .await?
        .ok_or(MISSING)?;
    if let Some(user) = reviewer {
        user.can_manage(&row.try_get::<String>("", "author")?)?;
    } else if row.try_get::<String>("", "status")? != "public"
        || row.try_get::<Option<i64>>("", "published")?.is_none()
    {
        return Err(MISSING);
    }
    let key: String = row.try_get("", "digest")?;
    if key.len() == 64
        && key.bytes().all(|b| b.is_ascii_hexdigit())
        && let Some(response) = fetch_avatar(&app.client, &key).await
    {
        return Ok(response);
    }
    Ok(([(header::CONTENT_TYPE,"image/svg+xml")],r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><circle fill="#e1ebe6" cx="20" cy="20" r="20"/><path fill="#37685d" d="M7 33a13 11 0 0126 0z"/><circle fill="#37685d" cx="20" cy="14" r="7"/></svg>"##).into_response())
}
async fn fetch_avatar(client: &reqwest::Client, key: &str) -> Option<Response> {
    let mut res = client
        .get(format!(
            "https://secure.gravatar.com/avatar/{key}?s=80&d=404&r=g"
        ))
        .send()
        .await
        .ok()?;
    if !res.status().is_success() {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.ok()? {
        if bytes.len() + chunk.len() > 262144 {
            return None;
        }
        bytes.extend(chunk);
    }
    let mime = if bytes.starts_with(&[255, 216, 255]) {
        "image/jpeg"
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else {
        return None;
    };
    Some(([(header::CONTENT_TYPE, mime)], bytes).into_response())
}
