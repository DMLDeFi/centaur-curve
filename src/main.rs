use std::env;
use std::net::SocketAddr;
use tower::ServiceBuilder;
use tracing::info;
use vercel_runtime::{axum::VercelLayer, Error};

#[tokio::main]
async fn main() -> Result<(), Error> {
    centaur_curve::init_tracing();
    let (router, mode) = centaur_curve::build_app();

    if env::var_os("VERCEL").is_some() || env::var_os("VERCEL_IPC_PATH").is_some() {
        let app = ServiceBuilder::new()
            .layer(VercelLayer::new())
            .service(router);
        return vercel_runtime::run(app).await;
    }

    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    info!("CentaurCurve Rust server running at http://localhost:{port} [{mode}]");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router).await?;
    Ok(())
}
