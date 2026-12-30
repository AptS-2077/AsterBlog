use std::{env, net::SocketAddr, path::Path};
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, path] if cmd == "export" => aster_blog::setup::export(Path::new(path)).await,
        [] => {
            let addr = env::var("AB_BIND")
                .unwrap_or_else(|_| "127.0.0.1:3100".into())
                .parse::<SocketAddr>()?;
            let secure = match env::var("AB_SECURE_COOKIE").as_deref() {
                Ok("1") => true,
                Ok("0") => false,
                Err(_) => !addr.ip().is_loopback(),
                _ => anyhow::bail!("AB_SECURE_COOKIE 应为 1 或 0"),
            };
            let listener = tokio::net::TcpListener::bind(addr).await?;
            let app = aster_blog::setup::router(secure).await?;
            println!("AsterBlog listening on {addr} · /admin/");
            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await?;
            Ok(())
        }
        _ => anyhow::bail!("Usage: aster_blog [export NEW_DIRECTORY]"),
    }
}
