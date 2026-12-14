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
        api_token: TOKEN.to_owned(),
        api_token_generated: false,
    }
}

async fn state_for(dir: PathBuf) -> AppState {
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
    let (status, _headers, body) =
        request(app.clone(), "POST", "/api/orders", Some(order), &auth).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["client_order_id"].is_string());

    let (status, _headers, body) = request(app, "DELETE", "/api/orders/eth-123", None, &auth).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["client_order_id"], "eth-123");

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
