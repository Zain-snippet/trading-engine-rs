use crate::state::AppState;
use axum::{
    extract::{Json as JsonExtract, Path, Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Json, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Bearer-token guard for every mutating endpoint.
///
/// Untrusted web pages and LAN clients must not be able to issue commands, so
/// the `POST`/`DELETE` routes are wrapped in this middleware. The token comes
/// from `ENGINE_API_TOKEN` (or the generated runtime token file). A request
/// without a matching `Authorization: Bearer <token>` header is rejected with
/// `401`, and a server with no configured token rejects commands with `503`
/// rather than silently allowing them.
pub async fn require_bearer(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let Some(expected) = state.api_token.as_deref().filter(|token| !token.is_empty()) else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(
                json!({"error": "command authentication is not configured; set ENGINE_API_TOKEN"}),
            ),
        )
            .into_response();
    };

    let provided = request
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim);

    if provided != Some(expected) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": "missing or invalid command bearer token"})),
        )
            .into_response();
    }

    next.run(request).await
}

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
