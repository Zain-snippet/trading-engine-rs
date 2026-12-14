pub mod api;
pub mod config;
pub mod state;
pub mod ws;

use tracing_subscriber::prelude::*;

use crate::config::ServerConfig;
use crate::state::AppState;
use axum::{
    routing::{delete, get, post},
    Router,
};
use std::net::SocketAddr;
use tower_http::{
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};
use tracing::info;

/// Builds the HTTP/WebSocket router with all `/api` routes, the
/// `/snapshot.json` compatibility route, and permissive CORS for local
/// development. Exposed so tests can exercise the routes without binding a
/// socket.
pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/api/health", get(api::health_handler))
        .route("/api/snapshot", get(api::snapshot_handler))
        .route("/snapshot.json", get(api::snapshot_handler))
        .route("/api/orders", post(api::place_order_handler))
        .route("/api/orders/:id", delete(api::cancel_order_handler))
        .route("/ws", get(ws::ws_handler))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// Starts the API server using configuration resolved from the environment.
pub async fn run_server() -> anyhow::Result<()> {
    run_server_with(ServerConfig::from_env()).await
}

/// Starts the API server on the port and state directories described by
/// `config`. Binding failures (for example, the port is already in use) are
/// returned so the CLI exits with a clear error instead of hanging.
pub async fn run_server_with(config: ServerConfig) -> anyhow::Result<()> {
    // `try_init` keeps embedded uses (tests, repeated library calls) from
    // panicking when a global subscriber already exists.
    let _ = tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info,tower_http=debug".into()),
        ))
        .with(tracing_subscriber::fmt::layer().json())
        .try_init();

    info!("Starting trading engine server on port {}", config.port);

    let app_state = AppState::new(config.clone()).await?;
    let app = build_router(app_state);

    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    info!("Server listening on {}", addr);

    axum::serve(listener, app).await?;
    Ok(())
}
