//! Single-process installation. After activation only the normal router receives requests.
use crate::{
    asset, auth, comments,
    db::{self, sql},
    http::*,
    password, posts,
};
use aster_forge_crypto::constant_time_eq;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Request, State},
    response::Redirect,
    routing::{get, post},
};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, TransactionTrait};
use serde::Deserialize;
use std::{
    fs,
    io::Write,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use tokio::sync::Mutex;
use tower::ServiceExt;

const CONFIG: &str = "data/connection";
const SQLITE: &str = "sqlite://data/aster.sqlite?mode=rwc";
const ENV: &str = "@AB_DATABASE_URL";

async fn inspect(db: &DatabaseConnection) -> anyhow::Result<Option<String>> {
    let tables = match db.get_database_backend() {
        DbBackend::Sqlite => {
            "SELECT name FROM sqlite_master WHERE type='table' AND substr(name,1,3)='ab_'"
        }
        DbBackend::Postgres => {
            "SELECT table_name FROM information_schema.tables WHERE table_schema=current_schema() AND substr(table_name,1,3)='ab_'"
        }
        DbBackend::MySql => {
            "SELECT table_name FROM information_schema.tables WHERE table_schema=DATABASE() AND substr(table_name,1,3)='ab_'"
        }
        _ => anyhow::bail!("Unsupported database"),
    };
    if db.query_one_raw(sql(db, tables, [])).await?.is_none() {
        return Ok(None);
    }
    // Partial installations must never be treated as an empty database.
    let row=db.query_one_raw(sql(db,"SELECT s.title FROM ab_settings s JOIN ab_schema v ON v.version_no IN (1,2) WHERE s.id=1 AND EXISTS (SELECT 1 FROM ab_users WHERE role='admin' AND disabled=0)",[])).await?;
    let row = row.ok_or_else(|| anyhow::anyhow!("数据库缺少有效站点或管理员，请检查备份"))?;
    for check in [
        "SELECT id FROM ab_posts",
        "SELECT post_id FROM ab_versions",
        "SELECT digest FROM ab_sessions",
        "SELECT id FROM ab_comments",
    ] {
        db.query_one_raw(sql(db, check, [])).await?;
    }
    Ok(Some(row.try_get("", "title")?))
}

fn config() -> anyhow::Result<Option<String>> {
    if std::path::Path::new(CONFIG).try_exists()? {
        let value = fs::read_to_string(CONFIG)?;
        return Ok(Some(if value == ENV {
            std::env::var("AB_DATABASE_URL")?
        } else {
            value
        }));
    }
    if let Some(url) = std::env::var_os("AB_DATABASE_URL") {
        return Ok(Some(
            url.into_string()
                .map_err(|_| anyhow::anyhow!("AB_DATABASE_URL 编码错误"))?,
        ));
    }
    Ok(std::path::Path::new("data/aster.sqlite")
        .try_exists()?
        .then(|| SQLITE.into()))
}

fn persist(url: &str) -> anyhow::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(CONFIG)?;
    file.write_all(
        if std::env::var_os("AB_DATABASE_URL").is_some() {
            ENV
        } else {
            url
        }
        .as_bytes(),
    )?;
    file.sync_all()?;
    Ok(())
}

pub async fn export(path: &std::path::Path) -> anyhow::Result<()> {
    let url = config()?.ok_or_else(|| anyhow::anyhow!("尚未安装"))?;
    let db = db::connect(&url).await?;
    let title = inspect(&db)
        .await?
        .ok_or_else(|| anyhow::anyhow!("未找到站点"))?;
    anyhow::ensure!(
        db.query_one_raw(sql(
            &db,
            "SELECT version_no FROM ab_schema WHERE version_no=2",
            []
        ))
        .await?
        .is_some(),
        "请先启动服务完成数据库升级，再导出静态站点"
    );
    posts::render(&db, &title).await?.export(path)
}

struct Wizard {
    secret: String,
    verified: bool,
    started: Instant,
    fixed: Option<String>,
    checked: Option<String>,
    secure: bool,
    live: Arc<OnceLock<Router>>,
}
type Setup = Arc<Mutex<Wizard>>;

pub async fn router(secure: bool) -> anyhow::Result<Router> {
    fs::create_dir_all("data")?;
    let fixed = config()?;
    if let Some(url) = &fixed {
        let db = db::connect(url).await?;
        if let Some(title) = inspect(&db).await? {
            db::migrate(&db).await?;
            if !std::path::Path::new(CONFIG).try_exists()? {
                persist(url)?
            }
            let site = posts::render(&db, &title).await?;
            return crate::open(db, &title, secure, site).await;
        }
        anyhow::ensure!(
            !std::path::Path::new(CONFIG).try_exists()?,
            "安装记录存在，但未找到站点，请检查数据库"
        );
    }
    let live = Arc::new(OnceLock::<Router>::new());
    let secret = posts::id();
    println!("AsterBlog /setup · 一次性安装码 (30 min): {secret}");
    let wizard = Arc::new(Mutex::new(Wizard {
        secret,
        verified: false,
        started: Instant::now(),
        fixed,
        checked: None,
        secure,
        live: live.clone(),
    }));
    let setup = Router::new()
        .route("/", get(|| async { Redirect::temporary("/setup") }))
        .route("/admin/", get(|| async { Redirect::temporary("/setup") }))
        .route("/setup", get(|| async { asset("index.html") }))
        .route(
            "/admin/{file}",
            get(|Path(file): Path<String>| async move {
                if file.ends_with(".html") {
                    Err(MISSING)
                } else {
                    asset(&file)
                }
            }),
        )
        .route("/api/setup", post(step))
        .layer(DefaultBodyLimit::max(8192))
        .layer(axum::middleware::from_fn(crate::http::secure))
        .with_state(wizard);
    Ok(Router::new().fallback(move |req: Request| {
        let app = live.get().unwrap_or(&setup).clone();
        async move { app.oneshot(req).await }
    }))
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Input {
    action: String,
    code: String,
    database: String,
    title: String,
    name: String,
    password: String,
    email: String,
    registration: bool,
}
async fn step(State(w): State<Setup>, Json(input): Json<Input>) -> Result<Json<serde_json::Value>> {
    tokio::spawn(advance(w, input)).await.map_err(internal)?
}
async fn advance(w: Setup, i: Input) -> Result<Json<serde_json::Value>> {
    let mut w = w.lock().await;
    if w.live.get().is_some() {
        return Err(MISSING);
    }
    if w.started.elapsed() > Duration::from_secs(1800) {
        return Err(invalid("安装码已过期，请重启服务"));
    }
    if !constant_time_eq(i.code.as_bytes(), w.secret.as_bytes()) {
        return Err(invalid("安装码无效或已使用"));
    }
    if !w.verified && i.action == "verify" {
        w.verified = true;
        w.secret = posts::id();
        return Ok(Json(
            serde_json::json!({"ticket":w.secret,"configured":w.fixed.is_some()}),
        ));
    }
    if !w.verified {
        return Err(FORBIDDEN);
    }
    if i.action == "database" {
        w.checked = None;
        let url = if let Some(url) = &w.fixed {
            url.clone()
        } else if i.database == "sqlite" {
            SQLITE.into()
        } else if i.database.starts_with("postgres://") || i.database.starts_with("mysql://") {
            i.database
        } else {
            return Err(invalid("请选择支持的数据库"));
        };
        let conn = db::connect(&url)
            .await
            .map_err(|_| invalid("连接失败，请检查数据库地址及凭据"))?;
        if inspect(&conn)
            .await
            .map_err(|_| invalid("检测到不完整的站点，请检查数据库"))?
            .is_some()
        {
            return Err(invalid("数据库已有站点，禁止重复安装"));
        }
        w.checked = Some(url);
        return Ok(Json(serde_json::json!(true)));
    }
    if i.action != "finish" {
        return Err(CONFLICT);
    }
    let url = w.checked.as_ref().ok_or(CONFLICT)?;
    let title = i.title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err(invalid("站点标题需 1–120 字"));
    }
    auth::validate(&i.name)?;
    let avatar = comments::avatar_key(&i.email)?;
    let hash = password::Guard::new().hash(i.password).await?;
    let db = db::connect(url)
        .await
        .map_err(|_| invalid("数据库连接失败"))?;
    if inspect(&db).await.map_err(internal)?.is_some() {
        return Err(CONFLICT);
    }
    db::migrate(&db).await.map_err(internal)?;
    let tx = db.begin().await?;
    tx.execute_raw(sql(
        &tx,
        "INSERT INTO ab_settings(id,title,registration) VALUES (1,?,?)",
        [title.into(), i64::from(i.registration).into()],
    ))
    .await?;
    let admin_id = posts::id();
    tx.execute_raw(sql(
        &tx,
        "INSERT INTO ab_users(id,username,nickname,password_hash,avatar,role) VALUES (?,?,?,?,?,'admin')",
        [admin_id.clone().into(),i.name.clone().into(),i.name.into(),hash.into(),avatar.into()],
    ))
    .await?;
    let id = posts::id();
    let time = posts::now();
    tx.execute_raw(sql(&tx,"INSERT INTO ab_posts(id,author,head,published,published_at,updated_at) VALUES (?,?,1,1,?,?)",[id.clone().into(),admin_id.clone().into(),time.clone().into(),time.clone().into()])).await?;
    tx.execute_raw(sql(&tx,"INSERT INTO ab_versions(post_id,revision,title,content,saved_by,saved_at) VALUES (?,1,'你好，世界！','欢迎来到 **AsterBlog**。这是你的第一篇文章。你可以在创作中心修改或删除它。',?,?)",[id.into(),admin_id.into(),time.into()])).await?;
    // Prepare every fallible part of the live router before publishing the site.
    let site = posts::render(&tx, title).await.map_err(internal)?;
    let app = crate::open(db, title, w.secure, site)
        .await
        .map_err(internal)?;
    persist(url).map_err(internal)?;
    if let Err(error) = tx.commit().await {
        // A lost connection may mean the commit succeeded. Never reopen the installer.
        let _ = w.live.set(Router::new().fallback(|| async { MISSING }));
        return Err(error.into());
    }
    w.live.set(app).map_err(|_| CONFLICT)?;
    w.secret.clear();
    w.checked = None;
    w.fixed = None;
    Ok(Json(serde_json::json!(true)))
}
