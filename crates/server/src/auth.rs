//! OAuth2 "Sign in with Google / Binance" support for the local dashboard.
//!
//! This module implements the standard authorization-code flow (with PKCE for
//! Binance). A provider is only offered when its client id is configured through
//! the environment; an unconfigured provider is reported honestly as such and
//! never fabricates a login. User sessions are an identity gate for the web UI
//! only: they do **not** grant the bearer token required by the engine's
//! mutating control/order routes.
//!
//! Configuration (environment):
//!
//! * `GOOGLE_OAUTH_CLIENT_ID` / `GOOGLE_OAUTH_CLIENT_SECRET`
//! * `BINANCE_OAUTH_CLIENT_ID` / `BINANCE_OAUTH_CLIENT_SECRET`
//! * `BINANCE_OAUTH_USERINFO_URL` (optional; Binance's userinfo endpoint varies
//!   by partnership program)
//! * `OAUTH_REDIRECT_BASE` (optional; defaults to `http://<loopback host>:<port>`
//!   so Google/Binance redirect back to this API server)

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Json, Redirect, Response},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use trading_engine_core::now_millis;

use crate::state::AppState;

const SESSION_TTL_MS: i64 = 24 * 60 * 60 * 1000;
const PENDING_TTL_MS: i64 = 10 * 60 * 1000;

/// A configured OAuth2 provider.
#[derive(Debug, Clone)]
pub struct Provider {
    pub id: &'static str,
    pub label: &'static str,
    pub auth_url: String,
    pub token_url: String,
    pub userinfo_url: Option<String>,
    pub client_id: String,
    pub client_secret: Option<String>,
    pub scope: String,
    pub pkce: bool,
    /// Binance expects the token-exchange parameters as a query string; Google
    /// expects them in the form body.
    pub token_in_query: bool,
}

impl Provider {
    fn google(client_id: String, client_secret: Option<String>) -> Self {
        Self {
            id: "google",
            label: "Google",
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".to_owned(),
            token_url: "https://oauth2.googleapis.com/token".to_owned(),
            userinfo_url: Some("https://openidconnect.googleapis.com/v1/userinfo".to_owned()),
            client_id,
            client_secret,
            scope: "openid email profile".to_owned(),
            pkce: false,
            token_in_query: false,
        }
    }

    fn binance(client_id: String, client_secret: Option<String>, userinfo: Option<String>) -> Self {
        Self {
            id: "binance",
            label: "Binance",
            auth_url: "https://accounts.binance.com/en/oauth/authorize".to_owned(),
            token_url: "https://accounts.binance.com/oauth/token".to_owned(),
            userinfo_url: userinfo,
            client_id,
            client_secret,
            scope: "user:openId".to_owned(),
            pkce: true,
            token_in_query: true,
        }
    }

    fn is_configured(&self) -> bool {
        !self.client_id.trim().is_empty()
    }
}

/// A resolved end-user session.
#[derive(Debug, Clone)]
struct Session {
    provider: String,
    subject: String,
    email: Option<String>,
    name: Option<String>,
    picture: Option<String>,
    expires_at_ms: i64,
}

#[derive(Debug, Clone)]
struct Pending {
    provider: &'static str,
    code_verifier: Option<String>,
    redirect_uri: String,
    created_ms: i64,
}

/// Shared OAuth state: configured providers, in-flight authorization requests,
/// and active user sessions.
pub struct AuthState {
    pub providers: Vec<Provider>,
    pub frontend_base: String,
    pub redirect_base: String,
    pending: Mutex<HashMap<String, Pending>>,
    sessions: Mutex<HashMap<String, Session>>,
}

impl std::fmt::Debug for AuthState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthState")
            .field(
                "providers",
                &self
                    .providers
                    .iter()
                    .map(|provider| (provider.id, provider.is_configured()))
                    .collect::<Vec<_>>(),
            )
            .field("frontend_base", &self.frontend_base)
            .field("redirect_base", &self.redirect_base)
            .finish()
    }
}

impl AuthState {
    /// Builds the OAuth state from the environment for a server bound to
    /// `host:port` and serving the frontend at `frontend_base`.
    #[must_use]
    pub fn from_env(host: &str, port: u16, frontend_base: String) -> Self {
        let redirect_host = if host == "0.0.0.0" || host == "::" || host.trim().is_empty() {
            "127.0.0.1"
        } else {
            host
        };
        let redirect_base = std::env::var("OAUTH_REDIRECT_BASE")
            .ok()
            .map(|value| value.trim().trim_end_matches('/').to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| format!("http://{redirect_host}:{port}"));

        Self {
            providers: resolve_providers(),
            frontend_base: frontend_base.trim_end_matches('/').to_owned(),
            redirect_base,
            pending: Mutex::new(HashMap::new()),
            sessions: Mutex::new(HashMap::new()),
        }
    }
    /// Builds auth state from explicit providers. Used by tests and by
    /// embedding applications that already resolved credentials themselves.
    #[must_use]
    pub fn with_providers(
        providers: Vec<Provider>,
        frontend_base: String,
        redirect_base: String,
    ) -> Self {
        Self {
            providers,
            frontend_base: frontend_base.trim_end_matches('/').to_owned(),
            redirect_base: redirect_base.trim_end_matches('/').to_owned(),
            pending: Mutex::new(HashMap::new()),
            sessions: Mutex::new(HashMap::new()),
        }
    }

    /// Whether at least one provider can actually complete a login.
    #[must_use]
    pub fn auth_available(&self) -> bool {
        self.providers.iter().any(Provider::is_configured)
    }

    fn provider(&self, id: &str) -> Option<&Provider> {
        self.providers.iter().find(|provider| provider.id == id)
    }

    fn insert_pending(&self, token: String, pending: Pending) {
        let now = now_millis();
        if let Ok(mut guard) = self.pending.lock() {
            guard.retain(|_, item| now.saturating_sub(item.created_ms) < PENDING_TTL_MS);
            guard.insert(token, pending);
        }
    }

    fn take_pending(&self, token: &str) -> Option<Pending> {
        let now = now_millis();
        let mut guard = self.pending.lock().ok()?;
        let taken = guard.remove(token);
        taken.filter(|item| now.saturating_sub(item.created_ms) < PENDING_TTL_MS)
    }

    fn insert_session(&self, token: String, session: Session) {
        let now = now_millis();
        if let Ok(mut guard) = self.sessions.lock() {
            guard.retain(|_, item| item.expires_at_ms > now);
            guard.insert(token, session);
        }
    }

    fn session(&self, token: &str) -> Option<Session> {
        let now = now_millis();
        let guard = self.sessions.lock().ok()?;
        guard
            .get(token)
            .filter(|session| session.expires_at_ms > now)
            .cloned()
    }

    fn remove_session(&self, token: &str) {
        if let Ok(mut guard) = self.sessions.lock() {
            guard.remove(token);
        }
    }

    fn redirect_uri(&self, provider_id: &str) -> String {
        format!(
            "{}/api/auth/{provider_id}/callback",
            self.redirect_base.trim_end_matches('/')
        )
    }
}

/// Reads provider credentials from the environment. A provider without a client
/// id is still listed (so the UI can explain it) but is reported unconfigured.
fn resolve_providers() -> Vec<Provider> {
    let google_id = env_first(&["GOOGLE_OAUTH_CLIENT_ID", "GOOGLE_CLIENT_ID"]).unwrap_or_default();
    let google_secret = env_first(&["GOOGLE_OAUTH_CLIENT_SECRET", "GOOGLE_CLIENT_SECRET"]);
    let binance_id =
        env_first(&["BINANCE_OAUTH_CLIENT_ID", "BINANCE_CLIENT_ID"]).unwrap_or_default();
    let binance_secret = env_first(&["BINANCE_OAUTH_CLIENT_SECRET", "BINANCE_CLIENT_SECRET"]);
    let binance_userinfo = env_first(&["BINANCE_OAUTH_USERINFO_URL"]);
    vec![
        Provider::google(google_id, google_secret),
        Provider::binance(binance_id, binance_secret, binance_userinfo),
    ]
}

fn env_first(names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        std::env::var(name)
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    })
}

/// `GET /api/auth/providers` — what the UI needs to render the login screen.
pub async fn providers_handler(State(state): State<AppState>) -> Json<Value> {
    let providers: Vec<Value> = state
        .auth
        .providers
        .iter()
        .map(|provider| {
            json!({
                "id": provider.id,
                "label": provider.label,
                "configured": provider.is_configured(),
                "login_url": format!("/api/auth/{}/start", provider.id),
            })
        })
        .collect();
    Json(json!({
        "providers": providers,
        "auth_required": state.auth.auth_available(),
    }))
}

/// `GET /api/auth/:provider/start` — redirects the browser to the provider.
pub async fn start_handler(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Response {
    let Some(provider) = state.auth.provider(&provider_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("unknown provider {provider_id:?}") })),
        )
            .into_response();
    };
    if !provider.is_configured() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "error": format!(
                    "{} login is not configured; set {}_OAUTH_CLIENT_ID",
                    provider.label,
                    provider.id.to_uppercase()
                )
            })),
        )
            .into_response();
    }

    let csrf = random_token();
    let redirect_uri = state.auth.redirect_uri(provider.id);
    let verifier = provider.pkce.then(random_token);
    let challenge = verifier.as_deref().map(pkce_challenge);

    state.auth.insert_pending(
        csrf.clone(),
        Pending {
            provider: provider.id,
            code_verifier: verifier,
            redirect_uri: redirect_uri.clone(),
            created_ms: now_millis(),
        },
    );

    let mut url = format!(
        "{}?response_type=code&client_id={}&redirect_uri={}&state={}",
        provider.auth_url,
        urlencode(&provider.client_id),
        urlencode(&redirect_uri),
        urlencode(&csrf)
    );
    if !provider.scope.is_empty() {
        url.push_str("&scope=");
        url.push_str(&urlencode(&provider.scope));
    }
    if let Some(challenge) = challenge {
        url.push_str("&code_challenge=");
        url.push_str(&challenge);
        url.push_str("&code_challenge_method=S256");
    }
    Redirect::to(&url).into_response()
}

/// `GET /api/auth/:provider/callback` — completes the flow and hands a session
/// token to the SPA via the URL fragment (which is never sent to the server).
pub async fn callback_handler(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if let Some(error) = params.get("error") {
        return redirect_login_error(&state, &format!("{provider_id}: {error}"));
    }
    let Some(provider) = state
        .auth
        .provider(&provider_id)
        .cloned()
        .filter(Provider::is_configured)
    else {
        return redirect_login_error(&state, "provider is not configured");
    };

    let Some(csrf) = params.get("state") else {
        return redirect_login_error(&state, "missing OAuth state");
    };
    let Some(pending) = state.auth.take_pending(csrf) else {
        return redirect_login_error(&state, "OAuth state is invalid or expired");
    };
    if pending.provider != provider.id {
        return redirect_login_error(&state, "OAuth state does not match the provider");
    }
    let Some(code) = params.get("code").cloned() else {
        return redirect_login_error(&state, "missing authorization code");
    };

    let exchange = exchange_code(
        &provider,
        &code,
        pending.code_verifier.as_deref(),
        &pending.redirect_uri,
    );
    let identity = match tokio::task::spawn_blocking(move || exchange).await {
        Ok(Ok(identity)) => identity,
        Ok(Err(message)) => return redirect_login_error(&state, &message),
        Err(_) => return redirect_login_error(&state, "OAuth exchange task failed"),
    };

    let token = random_token();
    state.auth.insert_session(
        token.clone(),
        Session {
            provider: provider.id.to_owned(),
            subject: identity.subject,
            email: identity.email,
            name: identity.name,
            picture: identity.picture,
            expires_at_ms: now_millis() + SESSION_TTL_MS,
        },
    );
    Redirect::to(&format!(
        "{}/auth/callback#token={}",
        state.auth.frontend_base, token
    ))
    .into_response()
}

/// `GET /api/auth/me` — resolves the bearer session token to a profile.
pub async fn me_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(session) = session_from_headers(&state, &headers) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "missing or expired session" })),
        )
            .into_response();
    };
    Json(json!({
        "user": {
            "provider": session.provider,
            "subject": session.subject,
            "email": session.email,
            "name": session.name,
            "picture": session.picture,
            "expires_at_ms": session.expires_at_ms,
        }
    }))
    .into_response()
}

/// `POST /api/auth/logout` — invalidates the bearer session token.
pub async fn logout_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(token) = session_token(&headers) {
        state.auth.remove_session(token);
    }
    Json(json!({ "status": "logged_out" })).into_response()
}

fn session_from_headers(state: &AppState, headers: &HeaderMap) -> Option<Session> {
    state.auth.session(session_token(headers)?)
}

/// Resolves the `(provider, subject)` identity behind a request's session
/// bearer token. Used by the settings routes; `None` means there is no valid
/// session for this request.
pub(crate) fn session_identity(state: &AppState, headers: &HeaderMap) -> Option<(String, String)> {
    let session = session_from_headers(state, headers)?;
    Some((session.provider, session.subject))
}

fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn redirect_login_error(state: &AppState, message: &str) -> Response {
    Redirect::to(&format!(
        "{}/login?error={}",
        state.auth.frontend_base,
        urlencode(message)
    ))
    .into_response()
}

#[derive(Debug)]
struct Identity {
    subject: String,
    email: Option<String>,
    name: Option<String>,
    picture: Option<String>,
}

/// Exchanges an authorization code for a token and resolves the user identity.
fn exchange_code(
    provider: &Provider,
    code: &str,
    code_verifier: Option<&str>,
    redirect_uri: &str,
) -> Result<Identity, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|error| format!("failed to build OAuth HTTP client: {error}"))?;

    let mut params: Vec<(&str, String)> = vec![
        ("grant_type", "authorization_code".to_owned()),
        ("code", code.to_owned()),
        ("client_id", provider.client_id.clone()),
        ("redirect_uri", redirect_uri.to_owned()),
    ];
    if let Some(secret) = provider.client_secret.as_deref().filter(|s| !s.is_empty()) {
        params.push(("client_secret", secret.to_owned()));
    }
    if let Some(verifier) = code_verifier {
        params.push(("code_verifier", verifier.to_owned()));
    }

    let request = if provider.token_in_query {
        let query: String = params
            .iter()
            .map(|(key, value)| format!("{}={}", urlencode(key), urlencode(value)))
            .collect::<Vec<_>>()
            .join("&");
        client.post(format!("{}?{query}", provider.token_url))
    } else {
        client.post(&provider.token_url).form(&params)
    };

    let token_response = request
        .header(header::ACCEPT, "application/json")
        .send()
        .map_err(|error| format!("token request failed: {error}"))?;
    let status = token_response.status();
    let token_json: Value = token_response
        .json()
        .map_err(|error| format!("token response was not JSON ({status}): {error}"))?;
    let access_token = token_json
        .get("access_token")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            let detail = token_json
                .get("error_description")
                .or_else(|| token_json.get("error"))
                .and_then(Value::as_str)
                .unwrap_or("no access_token in token response");
            format!("token exchange rejected: {detail}")
        })?
        .to_owned();

    let identity_json = match provider.userinfo_url.as_deref() {
        Some(url) => {
            let response = client
                .get(url)
                .bearer_auth(&access_token)
                .header(header::ACCEPT, "application/json")
                .send()
                .map_err(|error| format!("userinfo request failed: {error}"))?;
            let status = response.status();
            response
                .json::<Value>()
                .map_err(|error| format!("userinfo response was not JSON ({status}): {error}"))?
        }
        None => token_json,
    };

    parse_identity(&identity_json)
}

fn parse_identity(value: &Value) -> Result<Identity, String> {
    let string = |keys: &[&str]| -> Option<String> {
        keys.iter().find_map(|key| {
            value
                .get(*key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(ToOwned::to_owned)
        })
    };
    let subject = string(&["sub", "openId", "open_id", "userId", "user_id", "id"])
        .ok_or_else(|| "identity response had no subject/openId".to_owned())?;
    Ok(Identity {
        subject,
        email: string(&["email"]),
        name: string(&["name", "nickname", "preferred_username", "displayName"]),
        picture: string(&["picture", "avatar", "avatarUrl"]),
    })
}

fn random_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

fn pkce_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    base64url(&digest)
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        out.push(ALPHABET[(b0 >> 2) as usize] as char);
        out.push(ALPHABET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(b2 & 0x3f) as usize] as char);
        }
    }
    out
}

fn urlencode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Convenience type so `AppState` can hold the OAuth state without exposing the
/// private session/pending maps.
pub type SharedAuth = Arc<AuthState>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unconfigured_provider_is_not_available() {
        let google = Provider::google(String::new(), None);
        assert!(!google.is_configured());
    }

    #[test]
    fn configured_provider_is_available() {
        let google = Provider::google("client-id".to_owned(), None);
        assert!(google.is_configured());
    }

    #[test]
    fn pkce_challenge_matches_rfc_example_shape() {
        // A known verifier/challenge pair from RFC 7636 Appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn urlencode_escapes_reserved_characters() {
        assert_eq!(urlencode("a b/c"), "a%20b%2Fc");
        assert_eq!(urlencode("openid email"), "openid%20email");
    }

    #[test]
    fn identity_prefers_standard_claims() {
        let identity = parse_identity(&json!({
            "sub": "123",
            "email": "user@example.com",
            "name": "Ada",
            "picture": "https://example.com/ada.png"
        }))
        .unwrap();
        assert_eq!(identity.subject, "123");
        assert_eq!(identity.email.as_deref(), Some("user@example.com"));
        assert_eq!(identity.name.as_deref(), Some("Ada"));
    }

    #[test]
    fn identity_falls_back_to_binance_open_id() {
        let identity = parse_identity(&json!({ "openId": "binance-open-id" })).unwrap();
        assert_eq!(identity.subject, "binance-open-id");
    }

    #[test]
    fn identity_without_subject_is_an_error() {
        assert!(parse_identity(&json!({ "email": "user@example.com" })).is_err());
    }

    #[test]
    fn auth_state_only_requires_login_when_a_provider_is_configured() {
        let state = AuthState {
            providers: vec![Provider::google(String::new(), None)],
            frontend_base: "http://127.0.0.1:5173".to_owned(),
            redirect_base: "http://127.0.0.1:8080".to_owned(),
            pending: Mutex::new(HashMap::new()),
            sessions: Mutex::new(HashMap::new()),
        };
        assert!(!state.auth_available());

        let configured = AuthState {
            providers: vec![Provider::google("id".to_owned(), None)],
            ..state
        };
        assert!(configured.auth_available());
    }

    #[test]
    fn sessions_round_trip_and_logout() {
        let state = AuthState {
            providers: vec![],
            frontend_base: "http://127.0.0.1:5173".to_owned(),
            redirect_base: "http://127.0.0.1:8080".to_owned(),
            pending: Mutex::new(HashMap::new()),
            sessions: Mutex::new(HashMap::new()),
        };
        state.insert_session(
            "session".to_owned(),
            Session {
                provider: "google".to_owned(),
                subject: "sub".to_owned(),
                email: None,
                name: None,
                picture: None,
                expires_at_ms: now_millis() + 1000,
            },
        );
        assert!(state.session("session").is_some());
        state.remove_session("session");
        assert!(state.session("session").is_none());
    }

    #[test]
    fn expired_pending_states_are_rejected() {
        let state = AuthState {
            providers: vec![],
            frontend_base: "http://127.0.0.1:5173".to_owned(),
            redirect_base: "http://127.0.0.1:8080".to_owned(),
            pending: Mutex::new(HashMap::new()),
            sessions: Mutex::new(HashMap::new()),
        };
        state.insert_pending(
            "csrf".to_owned(),
            Pending {
                provider: "google",
                code_verifier: None,
                redirect_uri: "http://127.0.0.1:8080/cb".to_owned(),
                created_ms: now_millis() - PENDING_TTL_MS - 1,
            },
        );
        assert!(state.take_pending("csrf").is_none());
    }
}
