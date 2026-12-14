use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub port: u16,
    pub state_dir: PathBuf,
    pub log_dir: PathBuf,
    pub config_path: PathBuf,
}

impl ServerConfig {
    pub fn from_env() -> Self {
        Self {
            port: std::env::var("SERVER_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8080),
            state_dir: PathBuf::from(std::env::var("STATE_DIR").unwrap_or_else(|_| "state".into())),
            log_dir: PathBuf::from(std::env::var("LOG_DIR").unwrap_or_else(|_| "logs".into())),
            config_path: PathBuf::from(
                std::env::var("CONFIG_PATH").unwrap_or_else(|_| "config.toml".into()),
            ),
        }
    }
}
