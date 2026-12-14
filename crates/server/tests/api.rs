//! Integration tests for the embedded HTTP/WebSocket API. They exercise the
//! `/api/*` routes through the real router (no socket required) and verify the
//! server binds the exact port it is configured with.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

use trading_engine_core::now_millis;
use trading_engine_server::auth::AuthState;
use trading_engine_server::config::ServerConfig;
use trading_engine_server::state::AppState;
use trading_engine_server::{build_router, run_server_with};

const ALLOWED_ORIGIN: &str = "http://localhost:5173";
const TOKEN: &str = "test-command-token";

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Returns a process-unique temporary directory for isolated server state.
fn temp_dir(label: &str) -> PathBuf {
    let suffix = now_millis();
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("trading-server-{label}-{suffix}-{sequence}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn test_config(dir: PathBuf) -> ServerConfig {
    ServerConfig {
        host: "127.0.0.1".to_owned(),
        port: 8080,
        state_dir: dir,
        log_dir: PathBuf::from("logs"),
        config_path: PathBuf::from("config.toml"),
        allowed_origins: vec![ALLOWED_ORIGIN.to_owned()],
        frontend_dist: None,
        api_token: TOKEN.to_owned(),
        api_token_generated: false,
    }
}

async fn state_for(dir: PathBuf) -> AppState {
    // Create AppState without a hosted engine. Order routes will return 503
    // (execution unavailable) which is the expected behavior for most tests.
    AppState::new(test_config(dir)).await.unwrap()
}

async fn request(
    router: axum::Router,
    method: &str,
    uri: &str,
    body: Option<serde_json::Value>,
    headers: &[(&str, &str)],
) -> (StatusCode, axum::http::HeaderMap, serde_json::Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let body = match body {
        Some(value) => {
            builder = builder.header("content-type", "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    let response = router.oneshot(builder.body(body).unwrap()).await.unwrap();
    let status = response.status();
    let response_headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    let value = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, response_headers, value)
}

async fn request_json(
    router: axum::Router,
    method: &str,
    uri: &str,
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value) {
    let (status, _headers, value) = request(router, method, uri, body, &[]).await;
    (status, value)
}

#[tokio::test]
async fn health_route_returns_ok_json() {
    let dir = temp_dir("api-health");
    let app = build_router(state_for(dir.clone()).await);

    let (status, body) = request_json(app, "GET", "/api/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
    assert!(body["environment"].is_string());
    assert!(body["uptime_ms"].is_number());
    // With no open positions the honest protective mode is "nothing to protect",
    // never a hardcoded reassuring label.
    assert_eq!(body["protective_mode"], "NoOpenPositions");

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn snapshot_routes_return_schema_version_one_json() {
    let dir = temp_dir("api-snapshot");
    let app = build_router(state_for(dir.clone()).await);

    // Both the canonical `/api/snapshot` route and the legacy `/snapshot.json`
    // compatibility route must serve the same schema.
    for uri in ["/api/snapshot", "/snapshot.json"] {
        let (status, body) = request_json(app.clone(), "GET", uri, None).await;
        assert_eq!(status, StatusCode::OK, "uri {uri}");
        assert_eq!(body["schema_version"], 1, "uri {uri}");
        assert!(body["controls"].is_object(), "uri {uri}");
        assert!(body["positions"].is_array(), "uri {uri}");
        assert!(body["exchange"]["orders"].is_array(), "uri {uri}");
        assert!(body["server"]["protective_mode"].is_string(), "uri {uri}");
    }

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn mutating_routes_reject_requests_without_a_valid_token() {
    let dir = temp_dir("api-auth");
    let app = build_router(state_for(dir.clone()).await);

    let order = serde_json::json!({
        "symbol": "ETH/USDT",
        "side": "BUY",
        "order_type": "MARKET",
        "quantity": "0.5"
    });

    // No Authorization header.
    let (status, _headers, body) =
        request(app.clone(), "POST", "/api/orders", Some(order.clone()), &[]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body["error"].is_string());

    // Wrong token.
    let (status, _headers, _body) = request(
        app.clone(),
        "POST",
        "/api/orders",
        Some(order.clone()),
        &[("authorization", "Bearer nope")],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Cancel is protected too.
    let (status, _headers, _body) =
        request(app.clone(), "DELETE", "/api/orders/eth-1", None, &[]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn mutating_routes_accept_requests_with_the_bearer_token() {
    let dir = temp_dir("api-auth-ok");
    let app = build_router(state_for(dir.clone()).await);
    let auth = [("authorization", "Bearer test-command-token")];

    let order = serde_json::json!({
        "symbol": "ETH/USDT",
        "side": "BUY",
        "order_type": "MARKET",
        "quantity": "0.5"
    });
    // Without a hosted engine, order routes honestly report that execution is
    // unavailable (503) rather than fabricating an acceptance. The bearer-token
    // auth middleware is what's being verified here - the request reached the
    // handler (not 401), and the 503 is because no engine is configured.
    let (status, _headers, body) =
        request(app.clone(), "POST", "/api/orders", Some(order), &auth).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        body["status"].is_string(),
        "expected execution-unavailable status"
    );
    // When an engine IS hosted, the same auth-protected route would return 200.

    let (status, _headers, body) = request(app, "DELETE", "/api/orders/eth-123", None, &auth).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body["status"].is_string());

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn cors_allow_list_reflects_only_configured_origins() {
    let dir = temp_dir("api-cors");
    let app = build_router(state_for(dir.clone()).await);

    // A configured origin is echoed back in the CORS response header.
    let (status, headers, _body) = request(
        app.clone(),
        "GET",
        "/api/health",
        None,
        &[("origin", ALLOWED_ORIGIN)],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers
            .get("access-control-allow-origin")
            .and_then(|value| value.to_str().ok()),
        Some(ALLOWED_ORIGIN)
    );

    // An unrelated origin receives no CORS grant, so a browser on that origin
    // cannot read the response.
    let (status, headers, _body) = request(
        app,
        "GET",
        "/api/health",
        None,
        &[("origin", "https://evil.example")],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers.get("access-control-allow-origin").is_none());

    let _ = std::fs::remove_dir_all(dir);
}

/// Control routes share the exact `trading_engine_control` primitives with the
/// CLI, so asserting the marker files here also asserts CLI parity.
async fn post_control(app: axum::Router, command: &str) -> (StatusCode, serde_json::Value) {
    request_json(app, "POST", &format!("/api/control/{command}"), None).await
}

#[tokio::test]
async fn control_routes_require_the_bearer_token() {
    let dir = temp_dir("api-control-auth");
    let app = build_router(state_for(dir.clone()).await);

    for command in ["pause", "resume", "stop", "kill"] {
        let (status, body) = post_control(app.clone(), command).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "command {command}");
        assert!(body["error"].is_string(), "command {command}");
    }
    // Nothing was written without authentication.
    assert!(!dir.join("PAUSE").exists());
    assert!(!dir.join("KILL").exists());
    assert!(!dir.join("STOP").exists());

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn control_routes_write_markers_and_resume_clears_them() {
    let dir = temp_dir("api-control");
    let app = build_router(state_for(dir.clone()).await);
    let auth = [("authorization", "Bearer test-command-token")];

    // Pause writes the PAUSE marker.
    let (status, _h, body) = request(app.clone(), "POST", "/api/control/pause", None, &auth).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["controls"]["paused"], true);
    assert!(dir.join("PAUSE").exists());

    // The snapshot reflects it and reports the derived lifecycle.
    let (_, snapshot) = request_json(app.clone(), "GET", "/api/snapshot", None).await;
    assert_eq!(snapshot["controls"]["paused"], true);
    assert_eq!(snapshot["server"]["lifecycle"], "paused");
    assert_eq!(
        snapshot["server"]["monitoring_source"],
        "persisted_snapshot"
    );

    // Stop and kill write their own markers.
    let (status, _h, _b) = request(app.clone(), "POST", "/api/control/stop", None, &auth).await;
    assert_eq!(status, StatusCode::OK);
    assert!(dir.join("STOP").exists());
    let (status, _h, body) = request(app.clone(), "POST", "/api/control/kill", None, &auth).await;
    assert_eq!(status, StatusCode::OK);
    assert!(dir.join("KILL").exists());
    assert_eq!(body["controls"]["killed"], true);

    // Resume clears every marker.
    let (status, _h, body) = request(app.clone(), "POST", "/api/control/resume", None, &auth).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["controls"]["paused"], false);
    assert_eq!(body["controls"]["killed"], false);
    assert_eq!(body["controls"]["stop_requested"], false);
    assert!(!dir.join("PAUSE").exists());
    assert!(!dir.join("KILL").exists());
    assert!(!dir.join("STOP").exists());

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn resume_is_refused_while_reconciliation_issues_remain() {
    use trading_engine_persistence::{ExchangeState, ReconciliationDiscrepancy, StateStore};

    let dir = temp_dir("api-control-resume-blocked");
    // Seed an unresolved reconciliation discrepancy.
    let state_path = dir.join("testnet-state.json");
    let mut store = StateStore::open(&state_path).unwrap();
    let mut exchange = ExchangeState::default();
    exchange.discrepancies.push(ReconciliationDiscrepancy {
        symbol: "ETH/USDT".to_owned(),
        local_quantity: "1".to_owned(),
        exchange_quantity: "0".to_owned(),
        reason: "quantity_mismatch".to_owned(),
        observed_at_ms: 0,
    });
    store.state.exchange = Some(exchange);
    store.save().unwrap();

    let app = build_router(state_for(dir.clone()).await);
    let auth = [("authorization", "Bearer test-command-token")];
    let (status, _h, body) = request(app, "POST", "/api/control/resume", None, &auth).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(body["error"].is_string());

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn server_binds_the_configured_port() {
    // Reserve then release an ephemeral port so the server binds a specific,
    // non-default port that the test can connect to.
    let probe = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);
    assert_ne!(port, 8080);

    let dir = temp_dir("api-port");
    let mut config = test_config(dir.clone());
    config.port = port;
    let handle = tokio::spawn(async move { run_server_with(config).await });

    let mut connected = false;
    for _ in 0..200 {
        if tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_ok()
        {
            connected = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    handle.abort();
    let _ = std::fs::remove_dir_all(dir);
    assert!(connected, "server did not bind to configured port {port}");
}

#[tokio::test]
async fn auth_routes_report_providers_and_reject_bad_sessions() {
    let dir = temp_dir("api-auth-oauth");
    let app = build_router(state_for(dir.clone()).await);

    let (status, body) = request_json(app.clone(), "GET", "/api/auth/providers", None).await;
    assert_eq!(status, StatusCode::OK);
    let providers = body["providers"].as_array().expect("providers array");
    assert!(providers.iter().any(|item| item["id"] == "google"));
    assert!(providers.iter().any(|item| item["id"] == "binance"));

    // Without configured OAuth client ids the start route must honestly report
    // that login is unavailable rather than fabricating a redirect.
    if body["auth_required"] == serde_json::Value::Bool(false) {
        let (status, _) = request_json(app.clone(), "GET", "/api/auth/google/start", None).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    }

    // An unknown provider is always a 404.
    let (status, _) = request_json(app.clone(), "GET", "/api/auth/nope/start", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Session-protected routes reject a missing or invalid session token.
    let (status, _) = request_json(app.clone(), "GET", "/api/auth/me", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _headers, _body) = request(
        app.clone(),
        "GET",
        "/api/auth/me",
        None,
        &[("authorization", "Bearer not-a-session")],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn settings_round_trip_in_local_mode_and_persist_to_disk() {
    let dir = temp_dir("api-settings");
    let mut state = state_for(dir.clone()).await;
    // Force local-operator mode deterministically, regardless of the developer's
    // environment: no OAuth providers configured.
    state.auth = std::sync::Arc::new(AuthState::with_providers(
        Vec::new(),
        "http://localhost:5173".to_owned(),
        "http://127.0.0.1:8080".to_owned(),
    ));
    let app = build_router(state);

    let (status, body) = request_json(app.clone(), "GET", "/api/settings", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["identity"]["local"], serde_json::Value::Bool(true));
    assert_eq!(
        body["settings"]["notify_protection"],
        serde_json::Value::Bool(true)
    );
    assert!(body["settings"]["display_name"].is_null());

    let (status, body) = request_json(
        app.clone(),
        "PUT",
        "/api/settings",
        Some(serde_json::json!({ "display_name": "  Ada  ", "compact_tables": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["settings"]["display_name"], "Ada");
    assert_eq!(
        body["settings"]["compact_tables"],
        serde_json::Value::Bool(true)
    );

    // A fresh process boundary (new store reading the same directory) must see
    // the persisted preference rather than defaults.
    let mut restarted = state_for(dir.clone()).await;
    restarted.auth = std::sync::Arc::new(AuthState::with_providers(
        Vec::new(),
        "http://localhost:5173".to_owned(),
        "http://127.0.0.1:8080".to_owned(),
    ));
    let (status, body) = request_json(build_router(restarted), "GET", "/api/settings", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["settings"]["display_name"], "Ada");

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn settings_reject_invalid_display_names() {
    let dir = temp_dir("api-settings-invalid");
    let mut state = state_for(dir.clone()).await;
    state.auth = std::sync::Arc::new(AuthState::with_providers(
        Vec::new(),
        "http://localhost:5173".to_owned(),
        "http://127.0.0.1:8080".to_owned(),
    ));
    let app = build_router(state);

    let long_name = "x".repeat(200);
    let (status, body) = request_json(
        app.clone(),
        "PUT",
        "/api/settings",
        Some(serde_json::json!({ "display_name": long_name })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].is_string());

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn unknown_api_routes_are_json_404s() {
    let dir = temp_dir("api-404");
    let app = build_router(state_for(dir.clone()).await);

    let (status, body) = request_json(app, "GET", "/api/nope", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "unknown API route");

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn every_api_response_carries_hardening_headers() {
    let dir = temp_dir("api-headers");
    let app = build_router(state_for(dir.clone()).await);

    // Both a success and an error response are hardened, so a browser never
    // sniffs a JSON error body as markup or lets another origin frame the API.
    for (uri, expected) in [
        ("/api/health", StatusCode::OK),
        ("/api/definitely-not-a-route", StatusCode::NOT_FOUND),
    ] {
        let (status, headers, _body) = request(app.clone(), "GET", uri, None, &[]).await;
        assert_eq!(status, expected, "{uri}");
        assert_eq!(headers["x-content-type-options"], "nosniff", "{uri}");
        assert_eq!(headers["x-frame-options"], "DENY", "{uri}");
        assert_eq!(headers["referrer-policy"], "same-origin", "{uri}");
        assert!(
            headers.contains_key("permissions-policy"),
            "{uri} is missing a permissions policy"
        );
        assert_eq!(
            headers["cross-origin-opener-policy"], "same-origin",
            "{uri}"
        );
    }

    let _ = std::fs::remove_dir_all(dir);
}
