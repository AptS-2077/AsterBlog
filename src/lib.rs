mod auth;
mod comments;
mod db;
mod http;
mod password;
mod posts;
pub mod setup;
mod site;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use http::{Error, MISSING, Result, internal};
use rust_embed::RustEmbed;
use sea_orm::DatabaseConnection;
use site::Site;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};

type App = Arc<Blog>;
struct Blog {
    db: DatabaseConnection,
    guard: password::Guard,
    proxy: Option<std::net::IpAddr>,
    comment_guard: password::Guard,
    client: reqwest::Client,
    dummy: String,
    secure: bool,
    title: String,
    writes: Mutex<()>,
    release: RwLock<Option<Site>>,
}

async fn open(
    db: DatabaseConnection,
    title: &str,
    secure: bool,
    site: Site,
) -> anyhow::Result<Router> {
    let guard = password::Guard::new();
    let dummy = guard
        .hash(aster_forge_crypto::bytes_to_hex(&rand::random::<[u8; 24]>()))
        .await
        .map_err(|e| anyhow::anyhow!(e.1))?;
    let release = RwLock::new(Some(site));
    let proxy = std::env::var("AB_TRUSTED_PROXY")
        .ok()
        .map(|s| s.parse())
        .transpose()?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let app = Arc::new(Blog {
        db,
        client,
        proxy,
        comment_guard: password::Guard::new(),
        guard,
        dummy,
        secure,
        title: title.to_owned(),
        writes: Mutex::new(()),
        release,
    });
    Ok(Router::new()
        .route(
            "/",
            get(|State(app): State<App>| public(app, "index.html".into())),
        )
        .route(
            "/blog.css",
            get(|State(app): State<App>| public(app, "blog.css".into())),
        )
        .route(
            "/posts/{id}/",
            get(|State(app): State<App>, Path(id): Path<String>| {
                public(app, format!("posts/{id}/index.html"))
            }),
        )
        .route("/admin", get(|| async { Redirect::permanent("/admin/") }))
        .route("/admin/", get(|| async { asset("index.html") }))
        .route(
            "/admin/{file}",
            get(|Path(file): Path<String>| async move { asset(&file) }),
        )
        .route("/api/login", post(auth::login))
        .route("/api/register", post(auth::register))
        .route("/api/logout", post(auth::logout))
        .route("/api/me", get(auth::me))
        .route("/api/users", get(auth::users).post(auth::manage))
        .route("/api/registration", get(auth::settings).post(auth::toggle))
        .route("/api/profile", post(auth::profile))
        .route("/api/profile/nickname", post(auth::rename))
        .route(
            "/api/comments/{id}",
            get(comments::list).post(comments::submit),
        )
        .route("/api/avatar/{id}", get(comments::image))
        .route(
            "/api/moderation/{id}/avatar",
            get(comments::moderation_image),
        )
        .route(
            "/api/moderation",
            get(comments::queue).post(comments::review),
        )
        .route(
            "/comments.js",
            get(|State(app): State<App>| public(app, "comments.js".into())),
        )
        .route("/api/preview", post(preview))
        .route("/api/posts", get(posts::list).post(posts::change))
        .route("/api/posts/{id}", get(posts::detail))
        .fallback(|| async { MISSING })
        .layer(DefaultBodyLimit::max(512 * 1024))
        .layer(axum::middleware::from_fn(http::secure))
        .with_state(app))
}
async fn public(app: App, path: String) -> Result<Response> {
    let release = app.release.read().await;
    let file = release
        .as_ref()
        .ok_or(Error(StatusCode::SERVICE_UNAVAILABLE, "站点正在恢复"))?
        .get(&path)
        .ok_or(MISSING)?;
    let mime = if path.ends_with(".js") {
        "text/javascript"
    } else if path.ends_with(".css") {
        "text/css"
    } else {
        "text/html; charset=utf-8"
    };
    Ok(([(header::CONTENT_TYPE, mime)], file).into_response())
}

#[derive(RustEmbed)]
#[folder = "admin-panel/dist/"]
struct Assets;
fn asset(file: &str) -> Result<Response> {
    let mime = match file.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css",
        Some("js") => "text/javascript",
        Some("woff2") => "font/woff2",
        _ => return Err(MISSING),
    };
    let data = Assets::get(file).ok_or(MISSING)?;
    Ok(([(header::CONTENT_TYPE, mime)], data.data.into_owned()).into_response())
}

#[derive(serde::Deserialize)]
struct Preview {
    content: String,
}
async fn preview(
    State(app): State<App>,
    h: HeaderMap,
    Json(input): Json<Preview>,
) -> Result<Json<String>> {
    auth::current(&app.db, &h).await?.scope()?;
    Ok(Json(
        tokio::task::spawn_blocking(move || site::markdown(&input.content))
            .await
            .map_err(internal)?,
    ))
}
