use crate::state::AppState;
use axum::{
    extract::{Json as JsonExtract, Path, Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Json, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use trading_engine_binance::Decimal;
use trading_engine_control::{ControlCommand, ControlError, ControlState};
use trading_engine_core::{Side, SymbolId};
use trading_engine_live::{ManualOrderError, ManualOrderReport, ManualOrderRequest};
use trading_engine_persistence::StateStore;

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

/// JSON `404` for unknown `/api/*` paths. The router registers this before the
/// SPA history fallback, so an API client never receives `index.html` with a
/// `200` status for a typo'd endpoint.
pub async fn api_not_found() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "error": "unknown API route" })),
    )
}

#[derive(Debug, Deserialize)]
pub struct PlaceOrderRequest {
    pub symbol: String,
    pub side: String,
    pub order_type: String,
    pub quantity: String,
    /// Mark price used only for local pre-trade validation. A market order
    /// carries no price to the exchange.
    pub price: Option<String>,
    pub client_order_id: Option<String>,
}

/// Maps a manual-order failure to an honest HTTP status. No branch here ever
/// reports success for an order that was not executed.
fn manual_error_response(error: ManualOrderError) -> Response {
    let (status, kind) = match &error {
        ManualOrderError::Validation(_) => (StatusCode::BAD_REQUEST, "validation_failed"),
        ManualOrderError::Blocked(_) => (StatusCode::CONFLICT, "blocked"),
        ManualOrderError::Rejected(_) => (StatusCode::CONFLICT, "rejected"),
        ManualOrderError::Ambiguous(_) => (StatusCode::CONFLICT, "ambiguous"),
        ManualOrderError::NeedsReconciliation(_) => (StatusCode::CONFLICT, "needs_reconciliation"),
        ManualOrderError::NotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
        ManualOrderError::Unavailable(_) => (StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
        ManualOrderError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal_error"),
    };
    (
        status,
        Json(json!({ "status": kind, "error": error.to_string() })),
    )
        .into_response()
}

fn order_report_json(report: ManualOrderReport) -> serde_json::Value {
    json!({
        "client_order_id": report.client_order_id,
        "status": report.status,
        "executed_quantity": report.executed_qty,
        "cumulative_quote_quantity": report.cumulative_quote_qty,
        "reason": report.reason,
    })
}

/// Returned when no engine is hosted. This is the honest answer for a
/// monitoring-only server; it is never a fabricated acceptance.
fn execution_unavailable() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({
            "status": "unavailable",
            "error": "order execution is not configured; run the engine host \
                      (trading-engine serve with Testnet credentials) to place real orders"
        })),
    )
        .into_response()
}

pub async fn place_order_handler(
    State(state): State<AppState>,
    JsonExtract(req): JsonExtract<PlaceOrderRequest>,
) -> Response {
    // Only market orders exist in this engine; a limit order is refused rather
    // than silently downgraded to a market order.
    if !req.order_type.eq_ignore_ascii_case("MARKET") {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "only MARKET orders are supported"})),
        )
            .into_response();
    }
    let side = match req.side.to_ascii_uppercase().as_str() {
        "BUY" => Side::Buy,
        "SELL" => Side::Sell,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": "side must be BUY or SELL"})),
            )
                .into_response()
        }
    };
    let symbol = match SymbolId::parse(&req.symbol) {
        Ok(symbol) => symbol,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": format!("invalid symbol {:?}", req.symbol)})),
            )
                .into_response()
        }
    };
    let quantity = match Decimal::parse(&req.quantity) {
        Ok(quantity) => quantity,
        Err(error) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": format!("invalid quantity: {error}")})),
            )
                .into_response()
        }
    };
    let reference_price = if let Some(value) = req.price.as_deref() {
        Decimal::parse(value).ok()
    } else if req.order_type.eq_ignore_ascii_case("MARKET") {
        None
    } else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "price (reference mark for pre-trade validation) is required"
            })),
        )
            .into_response();
    };

    let Some(execution) = state.execution.clone() else {
        return execution_unavailable();
    };

    // New entries respect the operator's kill/pause markers exactly as the
    // trading loop does. Protective exits (sells) are never blocked here.
    let controls = ControlState::read(&state.state_dir);
    if side == Side::Buy && controls.killed {
        return (
            StatusCode::CONFLICT,
            Json(json!({"error": "kill switch is active; new entries are blocked"})),
        )
            .into_response();
    }
    if side == Side::Buy && controls.paused {
        return (
            StatusCode::CONFLICT,
            Json(json!({"error": "engine is paused; new entries are blocked"})),
        )
            .into_response();
    }

    let request = ManualOrderRequest {
        symbol,
        side,
        quantity,
        reference_price: reference_price.unwrap_or(Decimal::default()),
        atr: None,
        client_order_id: req.client_order_id,
    };
    // The engine call performs blocking network I/O; a request-scoped lock keeps
    // the single engine writer serialized.
    let mut executor = execution.lock().await;
    match executor.place_market(request) {
        Ok(report) => (StatusCode::OK, Json(order_report_json(report))).into_response(),
        Err(error) => manual_error_response(error),
    }
}

pub async fn cancel_order_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    let Some(execution) = state.execution.clone() else {
        return execution_unavailable();
    };
    let mut executor = execution.lock().await;
    match executor.cancel(&id) {
        Ok(report) => (StatusCode::OK, Json(order_report_json(report))).into_response(),
        Err(error) => manual_error_response(error),
    }
}

/// Shared implementation for every control route. It calls the same
/// `trading_engine_control` primitives the CLI uses, so an API control call and
/// the equivalent CLI command produce identical marker files and state
/// transitions. A refused command (for example `resume` with unresolved
/// reconciliation) returns `409 Conflict`; other failures return `500`.
async fn apply_control(state: &AppState, command: ControlCommand) -> Response {
    match trading_engine_control::apply(&state.state_dir, command) {
        Ok(controls) => {
            let halted = StateStore::open(state.state_dir.join("testnet-state.json"))
                .map(|store| store.state.halted)
                .unwrap_or(false);
            Json(json!({
                "command": command.as_str(),
                "state_dir": state.state_dir.display().to_string(),
                "controls": {
                    "paused": controls.paused,
                    "killed": controls.killed,
                    "stop_requested": controls.stop_requested,
                },
                "halted": halted,
            }))
            .into_response()
        }
        Err(ControlError::Blocked(message)) => {
            (StatusCode::CONFLICT, Json(json!({ "error": message }))).into_response()
        }
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

pub async fn pause_handler(State(state): State<AppState>) -> Response {
    apply_control(&state, ControlCommand::Pause).await
}

pub async fn resume_handler(State(state): State<AppState>) -> Response {
    apply_control(&state, ControlCommand::Resume).await
}

/// `start` maps onto the same real `resume` mechanism. There is no separate
/// "start" primitive in the engine; inventing one would be a parallel control
/// system, so this is an explicit alias.
pub async fn start_handler(State(state): State<AppState>) -> Response {
    apply_control(&state, ControlCommand::Resume).await
}

pub async fn stop_handler(State(state): State<AppState>) -> Response {
    apply_control(&state, ControlCommand::Stop).await
}

pub async fn kill_handler(State(state): State<AppState>) -> Response {
    apply_control(&state, ControlCommand::Kill).await
}
