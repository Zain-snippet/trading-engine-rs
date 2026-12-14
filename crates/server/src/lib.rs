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

pub async fn run_server() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info,tower_http=debug".into()),
        ))
        .with(tracing_subscriber::fmt::layer().json())
        .init();

    let config = ServerConfig::from_env();
    info!("Starting trading engine server on port {}", config.port);

    let app_state = AppState::new(config.clone()).await?;

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/api/health", get(api::health_handler))
        .route("/api/snapshot", get(api::snapshot_handler))
        .route("/snapshot.json", get(api::snapshot_handler))
        .route("/api/orders", post(api::place_order_handler))
        .route("/api/orders/:id", delete(api::cancel_order_handler))
        .route("/ws", get(ws::ws_handler))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(app_state);

    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    info!("Server listening on {}", addr);

    axum::serve(listener, app).await?;
    Ok(())
}
