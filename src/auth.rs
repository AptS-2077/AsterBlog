use crate::{App, db::sql, http::*};
use aster_forge_crypto::{TokenHash, bytes_to_hex};
use axum::{
    Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use sea_orm::{ConnectionTrait, FromQueryResult, TransactionTrait};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    name: String,
    password: String,
}

#[derive(FromQueryResult, Serialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub nickname: String,
    pub role: String,
    pub disabled: i64,
}

pub fn validate(name: &str) -> Result<()> {
    if !(3..=32).contains(&name.len())
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return Err(invalid(
            "用户名须为 3–32 位小写英文字母、数字、横线或下划线",
        ));
    }
    Ok(())
}

fn token(headers: &HeaderMap) -> Result<String> {
    let key = headers
        .get(header::COOKIE)
        .and_then(|s| s.to_str().ok())
        .and_then(|s| {
            s.split(';')
                .find_map(|c| c.trim().strip_prefix("ab_session="))
        })
        .ok_or(UNAUTHORIZED)?;
    Ok(TokenHash::of(key).into())
}
pub async fn current(db: &impl ConnectionTrait, headers: &HeaderMap) -> Result<User> {
    let stmt = sql(
        db,
        "SELECT u.id,u.username,u.nickname,u.role,u.disabled FROM ab_users u JOIN ab_sessions s ON u.id=s.account WHERE s.digest=? AND s.expires>? AND u.disabled=0",
        [token(headers)?.into(), Utc::now().timestamp().into()],
    );
    User::find_by_statement(stmt)
        .one(db)
        .await?
        .ok_or(UNAUTHORIZED)
}
pub async fn me(State(app): State<App>, h: HeaderMap) -> Result<Json<User>> {
    Ok(Json(current(&app.db, &h).await?))
}
pub async fn login(
    State(app): State<App>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(input): Json<Credentials>,
) -> Result<Response> {
    app.guard.check(app.peer(&h, addr.ip()))?;
    authenticate(app, h, input, false).await
}
pub async fn register(
    State(app): State<App>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(input): Json<Credentials>,
) -> Result<Response> {
    app.guard.check(app.peer(&h, addr.ip()))?;
    authenticate(app, h, input, true).await
}
const LIFE: i64 = 43200;
fn cookie(value: &str, ttl: i64, secure: bool) -> String {
    format!(
        "ab_session={value}; Path=/api; Max-Age={ttl}; HttpOnly; SameSite=Strict{}",
        if secure { "; Secure" } else { "" }
    )
}
async fn authenticate(
    app: App,
    h: HeaderMap,
    Credentials { name, password }: Credentials,
    register: bool,
) -> Result<Response> {
    validate(&name)?;
    let hash = if register {
        if !registration(&app.db).await? {
            return Err(FORBIDDEN);
        }
        Some(app.guard.hash(password).await?)
    } else {
        let denied = Error(StatusCode::UNAUTHORIZED, "用户名或密码错误，或账号已停用");
        let account = app
            .db
            .query_one_raw(sql(
                &app.db,
                "SELECT password_hash FROM ab_users WHERE username=? AND disabled=0",
                [name.clone().into()],
            ))
            .await?;
        let hash = match account.as_ref() {
            Some(row) => row.try_get("", "password_hash")?,
            None => app.dummy.clone(),
        };
        if !app.guard.matches(password, hash).await? || account.is_none() {
            return Err(denied);
        }
        None
    };
    let _lock = app.writes.lock().await;
    let db = app.db.begin().await?;
    if let Some(hash) = hash {
        if !registration(&db).await? {
            return Err(FORBIDDEN);
        }
        if db
            .query_one_raw(sql(
                &db,
                "SELECT username FROM ab_users WHERE username=?",
                [name.clone().into()],
            ))
            .await?
            .is_some()
        {
            return Err(Error(StatusCode::CONFLICT, "用户名已被占用"));
        }
        db.execute_raw(sql(
            &db,
            "INSERT INTO ab_users (id,username,nickname,password_hash,role) VALUES (?,?,?,?,?)",
            [
                crate::posts::id().into(),
                name.clone().into(),
                name.clone().into(),
                hash.into(),
                "visitor".into(),
            ],
        ))
        .await?;
    }
    let user = User::find_by_statement(sql(
        &db,
        "SELECT id,username,nickname,role,disabled FROM ab_users WHERE username=? AND disabled=0",
        [name.clone().into()],
    ))
    .one(&db)
    .await?
    .ok_or(FORBIDDEN)?;
    let value = bytes_to_hex(&rand::random::<[u8; 32]>());
    let now = Utc::now().timestamp();
    db.execute_raw(sql(
        &db,
        "DELETE FROM ab_sessions WHERE expires<=? OR digest=?",
        [now.into(), token(&h).unwrap_or_default().into()],
    ))
    .await?;
    db.execute_raw(sql(
        &db,
        "INSERT INTO ab_sessions (digest,account,expires) VALUES (?,?,?)",
        [
            TokenHash::of(&value).as_str().into(),
            user.id.clone().into(),
            (now + LIFE).into(),
        ],
    ))
    .await?;
    db.commit().await?;
    Ok((
        [(header::SET_COOKIE, cookie(&value, LIFE, app.secure))],
        Json(user),
    )
        .into_response())
}
pub async fn logout(State(app): State<App>, h: HeaderMap) -> Result<Response> {
    let _lock = app.writes.lock().await;
    app.db
        .execute_raw(sql(
            &app.db,
            "DELETE FROM ab_sessions WHERE digest=?",
            [token(&h)?.into()],
        ))
        .await?;
    Ok(([(header::SET_COOKIE, cookie("", 0, app.secure))], Json(())).into_response())
}

pub async fn users(State(app): State<App>, h: HeaderMap) -> Result<Json<Vec<User>>> {
    if current(&app.db, &h).await?.role != "admin" {
        return Err(FORBIDDEN);
    }
    Ok(Json(
        User::find_by_statement(sql(
            &app.db,
            "SELECT id,username,nickname,role,disabled FROM ab_users ORDER BY username",
            [],
        ))
        .all(&app.db)
        .await?,
    ))
}
#[derive(Deserialize)]
pub struct AccountChange {
    id: String,
    role: String,
    disabled: bool,
}

pub async fn manage(
    State(app): State<App>,
    h: HeaderMap,
    Json(input): Json<AccountChange>,
) -> Result<Json<()>> {
    let _lock = app.writes.lock().await;
    let db = app.db.begin().await?;
    if current(&db, &h).await?.role != "admin"
        || !matches!(input.role.as_str(), "visitor" | "author")
    {
        return Err(FORBIDDEN);
    }
    let id = input.id;
    let n = db
        .execute_raw(sql(
            &db,
            "UPDATE ab_users SET role=?,disabled=? WHERE id=? AND role<>'admin'",
            [
                input.role.into(),
                i64::from(input.disabled).into(),
                id.clone().into(),
            ],
        ))
        .await?;
    if n.rows_affected() != 1 {
        return Err(MISSING);
    }
    db.execute_raw(sql(
        &db,
        "DELETE FROM ab_sessions WHERE account=?",
        [id.into()],
    ))
    .await?;
    db.commit().await?;
    Ok(Json(()))
}
async fn registration(db: &impl ConnectionTrait) -> Result<bool> {
    Ok(db
        .query_one_raw(sql(
            db,
            "SELECT registration FROM ab_settings WHERE id=1",
            [],
        ))
        .await?
        .ok_or(MISSING)?
        .try_get::<i64>("", "registration")?
        == 1)
}
pub async fn settings(State(app): State<App>) -> Result<Json<bool>> {
    Ok(Json(registration(&app.db).await?))
}
pub async fn toggle(
    State(app): State<App>,
    h: HeaderMap,
    Json(enabled): Json<bool>,
) -> Result<Json<bool>> {
    let _lock = app.writes.lock().await;
    if current(&app.db, &h).await?.role != "admin" {
        return Err(FORBIDDEN);
    }
    app.db
        .execute_raw(sql(
            &app.db,
            "UPDATE ab_settings SET registration=? WHERE id=1",
            [i64::from(enabled).into()],
        ))
        .await?;
    Ok(Json(enabled))
}
pub async fn profile(
    State(app): State<App>,
    h: HeaderMap,
    Json(email): Json<String>,
) -> Result<Json<()>> {
    let _lock = app.writes.lock().await;
    let u = current(&app.db, &h).await?;
    let hash = crate::comments::avatar_key(&email)?;
    app.db
        .execute_raw(sql(
            &app.db,
            "UPDATE ab_users SET avatar=? WHERE id=?",
            [hash.into(), u.id.into()],
        ))
        .await?;
    Ok(Json(()))
}

pub async fn rename(
    State(app): State<App>,
    h: HeaderMap,
    Json(nickname): Json<String>,
) -> Result<Json<User>> {
    let nickname = nickname.trim().to_owned();
    if nickname.is_empty() || nickname.chars().count() > 64 || nickname.contains(char::is_control) {
        return Err(invalid("昵称需 1–64 个字符，不能包含控制字符"));
    }
    // Finish the database commit and site swap even if the browser disconnects.
    tokio::spawn(async move {
        let _lock = app.writes.lock().await;
        let tx = app.db.begin().await?;
        let mut user = current(&tx, &h).await?;
        if user.nickname != nickname {
            tx.execute_raw(sql(
                &tx,
                "UPDATE ab_users SET nickname=? WHERE id=?",
                [nickname.clone().into(), user.id.clone().into()],
            ))
            .await?;
            user.nickname = nickname;
            if tx
                .query_one_raw(sql(
                    &tx,
                    "SELECT 1 FROM ab_posts WHERE author=? AND published IS NOT NULL LIMIT 1",
                    [user.id.clone().into()],
                ))
                .await?
                .is_some()
            {
                let next = crate::posts::render(&tx, &app.title)
                    .await
                    .map_err(internal)?;
                let mut release = app.release.write().await;
                tx.commit().await?;
                *release = Some(next);
                return Ok(Json(user));
            }
        }
        tx.commit().await?;
        Ok(Json(user))
    })
    .await
    .map_err(internal)?
}
