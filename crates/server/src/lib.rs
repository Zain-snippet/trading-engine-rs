pub mod api;
pub mod auth;
pub mod config;
pub mod lifecycle;
pub mod protection;
pub mod settings;
pub mod state;
pub mod ws;

use tracing_subscriber::prelude::*;

use crate::config::ServerConfig;
use crate::state::{AppState, SharedExecution};
use axum::{
    extract::Request,
    http::{header, HeaderName, HeaderValue, Method},
    middleware::Next,
    response::Response,
    routing::{delete, get, post},
    Router,
};
use std::net::{IpAddr, SocketAddr};
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing::{info, warn};

/// Builds the HTTP/WebSocket router with all `/api` routes, the
/// `/snapshot.json` compatibility route, a locked-down CORS allow-list, and
/// bearer-token authentication on every mutating route. Exposed so tests can
/// exercise the routes without binding a socket.
pub fn build_router(state: AppState) -> Router {
    let cors = build_cors(&state.allowed_origins);
    let auth_state = state.clone();

    // Every route that changes engine or exchange state is grouped so a single
    // auth layer protects all of them.
    let mutating = Router::new()
        .route("/api/orders", post(api::place_order_handler))
        .route("/api/orders/:id", delete(api::cancel_order_handler))
        .route("/api/control/pause", post(api::pause_handler))
        .route("/api/control/resume", post(api::resume_handler))
        .route("/api/control/start", post(api::start_handler))
        .route("/api/control/stop", post(api::stop_handler))
        .route("/api/control/kill", post(api::kill_handler))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_state,
            api::require_bearer,
        ));

    // Read-only routes stay unauthenticated so monitoring (and the WebSocket
    // snapshot stream) keeps working for any allowed origin.
    let read_only = Router::new()
        .route("/api/health", get(api::health_handler))
        .route("/api/snapshot", get(api::snapshot_handler))
        .route("/snapshot.json", get(api::snapshot_handler))
        // OAuth login is a user-identity flow, separate from the engine command
        // token. The handlers validate their own session/state, so these routes
        // stay outside the command-auth layer.
        .route("/api/auth/providers", get(auth::providers_handler))
        .route("/api/auth/me", get(auth::me_handler))
        .route("/api/auth/logout", post(auth::logout_handler))
        .route("/api/auth/:provider/start", get(auth::start_handler))
        .route("/api/auth/:provider/callback", get(auth::callback_handler))
        // Per-identity dashboard preferences. These self-authorize: a valid OAuth
        // session, or the local operator identity when no provider is configured.
        .route(
            "/api/settings",
            get(settings::get_handler).put(settings::put_handler),
        )
        // Unknown API paths must stay JSON 404s so an SPA fallback never answers
        // an API client with `index.html`.
        .route("/api/*rest", axum::routing::any(api::api_not_found))
        .route("/ws", get(ws::ws_handler));

    harden(
        read_only
            .merge(mutating)
            .layer(cors)
            .layer(TraceLayer::new_for_http()),
    )
    .with_state(state)
}

/// Response headers that are safe for both the JSON API and the hosted SPA.
///
/// They are deliberately scheme-independent: HSTS belongs at the TLS
/// terminator, and a content policy that pins script sources belongs there too,
/// because only the proxy knows the public scheme and the hashed asset names.
/// `nosniff` keeps a browser from reinterpreting a JSON error body as markup,
/// and the frame/opener policies stop another origin from framing the console
/// while the operator is signed in.
async fn harden_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=()"),
    );
    headers.insert(
        HeaderName::from_static("cross-origin-opener-policy"),
        HeaderValue::from_static("same-origin"),
    );
    response
}

/// Applies the hardening layer to a router. A router that already carries it is
/// harmless to wrap again: every header is inserted, so the value is replaced
/// rather than duplicated.
fn harden<S>(app: Router<S>) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    app.layer(axum::middleware::from_fn(harden_headers))
}

/// Builds the CORS layer from the configured origin allow-list. Origins that do
/// not parse as header values are dropped rather than failing startup. The
/// wildcard `*` is never used.
fn build_cors(origins: &[String]) -> CorsLayer {
    let allowed: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|origin| origin.parse::<HeaderValue>().ok())
        .collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::CONTENT_TYPE,
            axum::http::header::AUTHORIZATION,
        ])
}

/// Starts the API server using configuration resolved from the environment.
pub async fn run_server() -> anyhow::Result<()> {
    run_server_with(ServerConfig::from_env()).await
}

/// Starts the API server as a monitoring surface: read-only routes work and the
/// order/control routes use real engine primitives, but no engine is hosted, so
/// the order routes honestly report that execution is not configured.
pub async fn run_server_with(config: ServerConfig) -> anyhow::Result<()> {
    run_server_with_executor(config, None).await
}

/// Starts the API server, optionally hosting a live engine. When `execution` is
/// `Some`, the order routes execute real orders through that engine (the same
/// primitives the CLI uses); when `None`, they return `503` rather than a
/// fabricated acceptance.
pub async fn run_server_with_executor(
    config: ServerConfig,
    execution: Option<SharedExecution>,
) -> anyhow::Result<()> {
    // `try_init` keeps embedded uses (tests, repeated library calls) from
    // panicking when a global subscriber already exists.
    let _ = tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info,tower_http=debug".into()),
        ))
        .with(tracing_subscriber::fmt::layer().json())
        .try_init();

    // Default to loopback so the API is never exposed on a LAN unless the
    // operator explicitly overrides `--host` / `SERVER_HOST`.
    let addr = resolve_bind_addr(&config).await?;

    let mut app_state = AppState::new(config.clone()).await?;
    if let Some(execution) = execution {
        app_state.set_execution(execution);
        info!("hosting a live engine; order routes will execute real orders");
    } else {
        info!("no engine hosted; order routes will report execution as unavailable");
    }
    persist_runtime_token(&config)?;
    let app = build_router(app_state);
    let app = with_static_frontend(app, &config);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    let bound = listener.local_addr().unwrap_or(addr);
    info!("Server listening on {}", bound);

    axum::serve(listener, app).await?;
    Ok(())
}

/// Serves a built frontend from the same origin as the API when one is present
/// (`FRONTEND_DIST`, or `frontend/dist` in a checkout). API and WebSocket routes
/// are matched first, so the SPA fallback only answers page navigations.
fn with_static_frontend(app: Router, config: &ServerConfig) -> Router {
    let Some(dir) = config.frontend_dist.as_ref() else {
        return app;
    };
    let index = dir.join("index.html");
    if !index.is_file() {
        warn!(
            path = %dir.display(),
            "frontend directory has no index.html; static hosting stays disabled"
        );
        return app;
    }
    info!(path = %dir.display(), "serving built frontend with SPA history fallback");
    // `fallback` (not `not_found_service`) keeps the SPA shell's `200` status:
    // `not_found_service` deliberately stamps the fallback response with `404`,
    // which would make every deep link look like a broken page. The fallback is
    // added after `build_router`, so the hardening layer is re-applied here to
    // cover the HTML/asset responses too.
    harden(app.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index))))
}

/// Resolves the socket address to bind. A bare IP is used directly; a hostname
/// is resolved through the system resolver so `--host localhost` also works.
async fn resolve_bind_addr(config: &ServerConfig) -> anyhow::Result<SocketAddr> {
    let host = config.host.trim();
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(SocketAddr::new(ip, config.port));
    }
    let target = format!("{host}:{}", config.port);
    let mut addrs = tokio::net::lookup_host(&target)
        .await
        .map_err(|error| anyhow::anyhow!("failed to resolve bind host {host:?}: {error}"))?;
    addrs
        .next()
        .ok_or_else(|| anyhow::anyhow!("bind host {host:?} resolved to no addresses"))
}

/// Writes a generated command token to a git-ignored file inside the state
/// directory so a local client or dev proxy can pick it up, and prints it for
/// the operator. A token supplied through `ENGINE_API_TOKEN` is left untouched.
fn persist_runtime_token(config: &ServerConfig) -> anyhow::Result<()> {
    if !config.api_token_generated {
        return Ok(());
    }
    let token_file = config.token_file();
    if let Some(parent) = token_file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&token_file, format!("{}\n", config.api_token))?;
    println!(
        "Generated command bearer token for mutating endpoints.\n  token file: {}\n  reuse it with ENGINE_API_TOKEN=<token>",
        token_file.display()
    );
    info!(path = %token_file.display(), "wrote generated command bearer token");
    Ok(())
}
