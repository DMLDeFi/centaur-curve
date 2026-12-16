use std::env;
use std::net::SocketAddr;
use tracing::info;

#[tokio::main]
async fn main() {
    centaur_curve::init_tracing();
    let (app, mode) = centaur_curve::build_app();

    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    info!("CentaurCurve Rust server running at http://localhost:{port} [{mode}]");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");
    axum::serve(listener, app)
        .await
        .expect("server exited with error");
}
