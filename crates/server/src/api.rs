use crate::state::AppState;
use axum::{
    extract::{Json as JsonExtract, Path, State},
    http::StatusCode,
    response::{IntoResponse, Json},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub environment: String,
    pub uptime_ms: i64,
    pub protective_mode: String,
}

pub async fn health_handler(State(state): State<AppState>) -> impl IntoResponse {
    let health = state.health().await;
    Json(health)
}

pub async fn snapshot_handler(State(state): State<AppState>) -> impl IntoResponse {
    match state.snapshot().await {
        Ok(snapshot) => Json(snapshot).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

#[derive(Debug, Deserialize)]
pub struct PlaceOrderRequest {
    pub symbol: String,
    pub side: String,
    pub order_type: String,
    pub quantity: String,
    pub price: Option<String>,
    pub client_order_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PlaceOrderResponse {
    pub client_order_id: String,
    pub status: String,
    pub message: String,
}

pub async fn place_order_handler(
    State(_state): State<AppState>,
    JsonExtract(req): JsonExtract<PlaceOrderRequest>,
) -> impl IntoResponse {
    Json(PlaceOrderResponse {
        client_order_id: req
            .client_order_id
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        status: "accepted".into(),
        message: "Order submission endpoint - requires trading engine integration".into(),
    })
}

pub async fn cancel_order_handler(
    State(_state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    Json(json!({
        "client_order_id": id,
        "status": "cancel_requested",
        "message": "Order cancellation endpoint - requires trading engine integration"
    }))
}
