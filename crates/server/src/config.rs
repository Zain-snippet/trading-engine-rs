use std::path::PathBuf;

/// Runtime configuration for the embedded API server.
///
/// The default port is resolved from the environment so both `SERVER_PORT`
/// (used by this workspace) and the conventional `PORT` (used by many hosting
/// platforms) are honored. A `--port` flag supplied on the CLI takes precedence
/// by overwriting [`ServerConfig::port`] after [`ServerConfig::from_env`].
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub port: u16,
    pub state_dir: PathBuf,
    pub log_dir: PathBuf,
    pub config_path: PathBuf,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self::from_env()
    }
}

impl ServerConfig {
    pub fn from_env() -> Self {
        Self {
            port: resolve_port(),
            state_dir: PathBuf::from(std::env::var("STATE_DIR").unwrap_or_else(|_| "state".into())),
            log_dir: PathBuf::from(std::env::var("LOG_DIR").unwrap_or_else(|_| "logs".into())),
            config_path: PathBuf::from(
                std::env::var("CONFIG_PATH").unwrap_or_else(|_| "config.toml".into()),
            ),
        }
    }

    /// Returns a copy of this configuration bound to `port`.
    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_port_overrides_the_resolved_port() {
        let config = ServerConfig {
            port: 8080,
            state_dir: PathBuf::from("state"),
            log_dir: PathBuf::from("logs"),
            config_path: PathBuf::from("config.toml"),
        };
        assert_eq!(config.with_port(9123).port, 9123);
    }
}
