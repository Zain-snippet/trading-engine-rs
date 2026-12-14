use std::path::PathBuf;

/// Runtime configuration for the embedded API server.
///
/// Defaults are resolved from the environment:
///
/// * `SERVER_HOST` selects the bind address (default loopback `127.0.0.1`),
/// * `SERVER_PORT` / `PORT` select the listening port (default `8080`),
/// * `ALLOWED_ORIGINS` is a comma-separated CORS allow-list (default: the local
///   Vite dev server origins),
/// * `ENGINE_API_TOKEN` is the bearer token required by mutating endpoints.
///   When it is unset a random token is generated and written to
///   `<state_dir>/.engine-api-token` so a local client or dev proxy can pick it
///   up without the operator copying it by hand.
///
/// A `--host` / `--port` flag supplied on the CLI takes precedence by
/// overwriting the resolved field after [`ServerConfig::from_env`].
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub state_dir: PathBuf,
    pub log_dir: PathBuf,
    pub config_path: PathBuf,
    pub allowed_origins: Vec<String>,
    /// Directory holding a built frontend (`index.html` + assets), served from
    /// the same origin with SPA history fallback when present.
    pub frontend_dist: Option<PathBuf>,
    pub api_token: String,
    /// True when [`ServerConfig::api_token`] was generated rather than supplied
    /// through the environment, so startup knows to persist it locally.
    pub api_token_generated: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self::from_env()
    }
}

impl ServerConfig {
    pub fn from_env() -> Self {
        let (api_token, api_token_generated) = resolve_api_token();
        Self {
            host: resolve_host(),
            port: resolve_port(),
            state_dir: PathBuf::from(std::env::var("STATE_DIR").unwrap_or_else(|_| "state".into())),
            log_dir: PathBuf::from(std::env::var("LOG_DIR").unwrap_or_else(|_| "logs".into())),
            config_path: PathBuf::from(
                std::env::var("CONFIG_PATH").unwrap_or_else(|_| "config.toml".into()),
            ),
            allowed_origins: resolve_allowed_origins(),
            frontend_dist: resolve_frontend_dist(),
            api_token,
            api_token_generated,
        }
    }

    /// Returns a copy of this configuration bound to `port`.
    #[must_use]
    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }

    /// Returns a copy of this configuration bound to `host`.
    #[must_use]
    pub fn with_host(mut self, host: impl Into<String>) -> Self {
        self.host = host.into();
        self
    }

    /// Path of the runtime token file written when the token is generated. It
    /// lives inside the (git-ignored) state directory.
    #[must_use]
    pub fn token_file(&self) -> PathBuf {
        self.state_dir.join(".engine-api-token")
    }
}

/// The default bind host. Loopback keeps the API off the LAN unless the
/// operator explicitly overrides it with `--host` / `SERVER_HOST`.
pub const DEFAULT_HOST: &str = "127.0.0.1";

/// Resolves the bind host, defaulting to loopback so the API is never exposed
/// on a LAN without an explicit override.
fn resolve_host() -> String {
    resolve_host_from(std::env::var("SERVER_HOST").ok())
}

/// Pure form of [`resolve_host`]: a blank or missing value falls back to the
/// loopback default.
fn resolve_host_from(value: Option<String>) -> String {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_HOST.to_owned())
}

/// Resolves the listening port with the precedence `SERVER_PORT` then `PORT`,
/// falling back to `8080`. Invalid or out-of-range values are ignored so a
/// stray environment variable cannot stop the server from starting.
fn resolve_port() -> u16 {
    ["SERVER_PORT", "PORT"]
        .iter()
        .find_map(|name| std::env::var(name).ok())
        .and_then(|value| value.trim().parse::<u16>().ok())
        .unwrap_or(8080)
}

/// Resolves the CORS allow-list, defaulting to the local Vite dev server. The
/// wildcard `*` is deliberately never used so a browser page on an unrelated
/// origin cannot read API responses.
fn resolve_allowed_origins() -> Vec<String> {
    resolve_allowed_origins_from(std::env::var("ALLOWED_ORIGINS").ok())
}

/// Pure form of [`resolve_allowed_origins`].
fn resolve_allowed_origins_from(configured: Option<String>) -> Vec<String> {
    let origins: Vec<String> = configured
        .as_deref()
        .unwrap_or("http://127.0.0.1:5173,http://localhost:5173")
        .split(',')
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .collect();
    if origins.is_empty() {
        vec![
            "http://127.0.0.1:5173".to_owned(),
            "http://localhost:5173".to_owned(),
        ]
    } else {
        origins
    }
}

/// Resolves the built-frontend directory. `FRONTEND_DIST` wins when set;
/// otherwise a checkout's own `frontend/dist` is used if it has been built.
/// Returning `None` keeps the API in pure API mode (the Vite dev server serves
/// the UI during development).
fn resolve_frontend_dist() -> Option<PathBuf> {
    frontend_dist_from(
        std::env::var("FRONTEND_DIST").ok(),
        PathBuf::from("frontend/dist").join("index.html").is_file(),
    )
}

/// Pure form of [`resolve_frontend_dist`].
fn frontend_dist_from(configured: Option<String>, default_built: bool) -> Option<PathBuf> {
    if let Some(value) = configured {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    default_built.then(|| PathBuf::from("frontend/dist"))
}

/// Resolves the command bearer token from `ENGINE_API_TOKEN`, generating a
/// random one when it is unset or blank. The bool reports whether the token was
/// generated.
fn resolve_api_token() -> (String, bool) {
    match std::env::var("ENGINE_API_TOKEN") {
        Ok(value) if !value.trim().is_empty() => (value.trim().to_owned(), false),
        _ => (
            format!(
                "{}{}",
                uuid::Uuid::new_v4().simple(),
                uuid::Uuid::new_v4().simple()
            ),
            true,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> ServerConfig {
        ServerConfig {
            host: "127.0.0.1".to_owned(),
            port: 8080,
            state_dir: PathBuf::from("state"),
            log_dir: PathBuf::from("logs"),
            config_path: PathBuf::from("config.toml"),
            allowed_origins: vec!["http://localhost:5173".to_owned()],
            frontend_dist: None,
            api_token: "test-token".to_owned(),
            api_token_generated: false,
        }
    }

    #[test]
    fn with_port_overrides_the_resolved_port() {
        assert_eq!(config().with_port(9123).port, 9123);
    }

    #[test]
    fn with_host_overrides_the_resolved_host() {
        assert_eq!(config().with_host("0.0.0.0").host, "0.0.0.0");
    }

    #[test]
    fn token_file_lives_in_the_state_dir() {
        assert_eq!(
            config().token_file(),
            PathBuf::from("state").join(".engine-api-token")
        );
    }

    #[test]
    fn generated_tokens_are_non_empty_and_distinct() {
        let (first, _) = resolve_api_token();
        let (second, _) = resolve_api_token();
        assert!(!first.is_empty());
        assert_ne!(first, second);
    }

    #[test]
    fn missing_host_defaults_to_loopback() {
        assert_eq!(resolve_host_from(None), DEFAULT_HOST);
        assert_eq!(resolve_host_from(Some("   ".to_owned())), DEFAULT_HOST);
        assert_eq!(DEFAULT_HOST, "127.0.0.1");
    }

    #[test]
    fn explicit_host_is_used() {
        assert_eq!(resolve_host_from(Some("0.0.0.0".to_owned())), "0.0.0.0");
    }

    #[test]
    fn blank_allowed_origins_fall_back_to_local_dev() {
        assert_eq!(
            resolve_allowed_origins_from(Some(String::new())),
            vec![
                "http://127.0.0.1:5173".to_owned(),
                "http://localhost:5173".to_owned()
            ]
        );
    }

    #[test]
    fn allowed_origins_are_split_and_trimmed() {
        assert_eq!(
            resolve_allowed_origins_from(Some("https://a.example , https://b.example".to_owned())),
            vec![
                "https://a.example".to_owned(),
                "https://b.example".to_owned()
            ]
        );
    }

    #[test]
    fn frontend_dist_prefers_explicit_configuration() {
        assert_eq!(
            frontend_dist_from(Some(" /srv/app/ui ".to_owned()), false),
            Some(PathBuf::from("/srv/app/ui"))
        );
    }

    #[test]
    fn frontend_dist_falls_back_only_when_a_build_exists() {
        assert_eq!(frontend_dist_from(None, false), None);
        assert_eq!(
            frontend_dist_from(None, true),
            Some(PathBuf::from("frontend/dist"))
        );
        assert_eq!(frontend_dist_from(Some("  ".to_owned()), false), None);
    }
}
