//! Per-user dashboard preferences, persisted on disk.
//!
//! Preferences are keyed by the authenticated OAuth identity (`provider:subject`)
//! so two signed-in operators do not overwrite each other's display name. When
//! no OAuth provider is configured the server runs in local operator mode and
//! uses a single `local:operator` key, which keeps the settings page fully
//! functional for a loopback-only deployment without inventing a user.
//!
//! The store is deliberately small: one JSON map file inside the existing state
//! directory, read once at startup and rewritten atomically on each change.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Json, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::state::AppState;

/// Longest accepted display name, in characters.
const MAX_DISPLAY_NAME: usize = 48;

/// Dashboard preferences for one identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
    /// Optional override for the name shown in the header/account menu.
    pub display_name: Option<String>,
    /// Raise a warning when the engine's protection posture degrades.
    pub notify_protection: bool,
    /// Denser table rows on monitoring pages.
    pub compact_tables: bool,
    /// Disable non-essential motion for this browser profile.
    pub reduce_motion: bool,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            display_name: None,
            notify_protection: true,
            compact_tables: false,
            reduce_motion: false,
        }
    }
}

/// Durable store for [`UiSettings`].
pub struct UiSettingsStore {
    path: PathBuf,
    entries: Mutex<HashMap<String, UiSettings>>,
}

impl std::fmt::Debug for UiSettingsStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.entries.lock().map(|guard| guard.len()).unwrap_or(0);
        // Subject keys are identity data; the debug form only reports the shape.
        f.debug_struct("UiSettingsStore")
            .field("path", &self.path)
            .field("profiles", &count)
            .finish()
    }
}

impl UiSettingsStore {
    /// Opens (or lazily creates) the settings file inside `state_dir`. A
    /// malformed file is treated as empty rather than failing startup: losing
    /// cosmetic preferences must never stop the monitoring surface.
    #[must_use]
    pub fn open(state_dir: &Path) -> Self {
        let path = state_dir.join("ui-settings.json");
        let entries = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<HashMap<String, UiSettings>>(&raw).ok())
            .unwrap_or_default();
        Self {
            path,
            entries: Mutex::new(entries),
        }
    }

    /// Returns a profile's settings, falling back to defaults.
    #[must_use]
    pub fn get(&self, key: &str) -> UiSettings {
        self.entries
            .lock()
            .ok()
            .and_then(|guard| guard.get(key).cloned())
            .unwrap_or_default()
    }

    /// Applies `update` to a profile and persists the result.
    pub fn update<F>(&self, key: &str, update: F) -> std::io::Result<UiSettings>
    where
        F: FnOnce(&mut UiSettings),
    {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| std::io::Error::other("settings store lock poisoned"))?;
        let mut settings = guard.get(key).cloned().unwrap_or_default();
        update(&mut settings);
        guard.insert(key.to_owned(), settings.clone());
        persist(&self.path, &guard)?;
        Ok(settings)
    }
}

/// Writes the map atomically: a temp file followed by a rename means a crash
/// mid-write cannot leave a truncated settings file behind.
fn persist(path: &Path, entries: &HashMap<String, UiSettings>) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let serialized = serde_json::to_vec_pretty(entries)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serialized)?;
    std::fs::rename(&tmp, path)
}

/// The caller a settings request belongs to.
struct Caller {
    key: String,
    provider: String,
    local: bool,
}

/// Resolves the caller from the session bearer token, or falls back to the
/// local operator identity *only* when no OAuth provider is configured.
fn resolve_caller(state: &AppState, headers: &HeaderMap) -> Option<Caller> {
    if let Some((provider, subject)) = crate::auth::session_identity(state, headers) {
        return Some(Caller {
            key: format!("{provider}:{subject}"),
            provider,
            local: false,
        });
    }
    if !state.auth.auth_available() {
        return Some(Caller {
            key: "local:operator".to_owned(),
            provider: "local".to_owned(),
            local: true,
        });
    }
    None
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "sign in to manage dashboard settings" })),
    )
        .into_response()
}

/// Partial update accepted by `PUT /api/settings`; absent fields are untouched.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsUpdate {
    pub display_name: Option<String>,
    pub notify_protection: Option<bool>,
    pub compact_tables: Option<bool>,
    pub reduce_motion: Option<bool>,
}

/// `GET /api/settings` — the caller's profile and preferences.
pub async fn get_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(caller) = resolve_caller(&state, &headers) else {
        return unauthorized();
    };
    let settings = state.ui_settings.get(&caller.key);
    Json(json!({
        "identity": {
            "subject": caller.key,
            "provider": caller.provider,
            "local": caller.local,
        },
        "settings": settings,
    }))
    .into_response()
}

/// `PUT /api/settings` — updates the caller's preferences.
pub async fn put_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(update): axum::Json<SettingsUpdate>,
) -> Response {
    let Some(caller) = resolve_caller(&state, &headers) else {
        return unauthorized();
    };

    // Validate before touching the store so a bad name never persists.
    let name_present = update.display_name.is_some();
    let display_name = match update.display_name {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.chars().count() > MAX_DISPLAY_NAME {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "error": format!("display_name must be at most {MAX_DISPLAY_NAME} characters")
                    })),
                )
                    .into_response();
            }
            if trimmed.chars().any(char::is_control) {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "display_name must not contain control characters" })),
                )
                    .into_response();
            }
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        }
        None => None,
    };

    let result = state.ui_settings.update(&caller.key, |settings| {
        if name_present {
            settings.display_name = display_name;
        }
        if let Some(value) = update.notify_protection {
            settings.notify_protection = value;
        }
        if let Some(value) = update.compact_tables {
            settings.compact_tables = value;
        }
        if let Some(value) = update.reduce_motion {
            settings.reduce_motion = value;
        }
    });

    match result {
        Ok(settings) => Json(json!({
            "identity": {
                "subject": caller.key,
                "provider": caller.provider,
                "local": caller.local,
            },
            "settings": settings,
        }))
        .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("failed to persist settings: {error}") })),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "trading-settings-{label}-{}-{}",
            trading_engine_core::now_millis(),
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_are_operator_friendly() {
        let settings = UiSettings::default();
        assert!(settings.notify_protection);
        assert!(!settings.compact_tables);
        assert!(!settings.reduce_motion);
        assert!(settings.display_name.is_none());
    }

    #[test]
    fn updates_persist_across_reopen() {
        let dir = temp_dir("persist");
        let store = UiSettingsStore::open(&dir);
        store
            .update("google:123", |settings| {
                settings.display_name = Some("Ada".to_owned());
                settings.compact_tables = true;
            })
            .unwrap();

        let reopened = UiSettingsStore::open(&dir);
        let settings = reopened.get("google:123");
        assert_eq!(settings.display_name.as_deref(), Some("Ada"));
        assert!(settings.compact_tables);
        // A different identity keeps its own defaults.
        assert_eq!(reopened.get("binance:999"), UiSettings::default());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn malformed_file_falls_back_to_defaults() {
        let dir = temp_dir("malformed");
        std::fs::write(dir.join("ui-settings.json"), "{not json").unwrap();
        let store = UiSettingsStore::open(&dir);
        assert_eq!(store.get("local:operator"), UiSettings::default());
        let _ = std::fs::remove_dir_all(dir);
    }
}
