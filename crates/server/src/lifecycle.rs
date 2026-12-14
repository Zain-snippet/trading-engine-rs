//! Lifecycle and monitoring-source derivation for API responses.
//!
//! The API is a monitoring surface: it reads the persisted snapshot from disk.
//! `monitoring_source` makes that explicit and distinguishes it from the case
//! where a live trading-loop process currently holds the state lock.

/// The API is reading a persisted snapshot from disk; no live engine process is
/// running in this process.
pub const MONITORING_PERSISTED: &str = "persisted_snapshot";
/// A live engine process currently holds the state lock, so control state and
/// protection reflect an active loop.
pub const MONITORING_ACTIVE: &str = "active_engine";

/// Reports where the engine state is coming from.
#[must_use]
pub fn monitoring_source(engine_running: bool) -> &'static str {
    if engine_running {
        MONITORING_ACTIVE
    } else {
        MONITORING_PERSISTED
    }
}

/// Human-readable lifecycle derived from the control markers and the persisted
/// halt flag. Precedence: `killed` > `stopping` > `paused` > `halted` >
/// `active` > `idle`.
#[must_use]
pub fn lifecycle(
    halted: bool,
    paused: bool,
    killed: bool,
    stop_requested: bool,
    engine_running: bool,
) -> &'static str {
    if killed {
        "killed"
    } else if stop_requested {
        "stopping"
    } else if paused {
        "paused"
    } else if halted {
        "halted"
    } else if engine_running {
        "active"
    } else {
        "idle"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitoring_source_tracks_the_engine_lock() {
        assert_eq!(monitoring_source(true), MONITORING_ACTIVE);
        assert_eq!(monitoring_source(false), MONITORING_PERSISTED);
    }

    #[test]
    fn lifecycle_prefers_the_most_severe_marker() {
        assert_eq!(lifecycle(true, true, true, true, true), "killed");
        assert_eq!(lifecycle(false, true, false, true, true), "stopping");
        assert_eq!(lifecycle(false, true, false, false, true), "paused");
        assert_eq!(lifecycle(true, false, false, false, true), "halted");
        assert_eq!(lifecycle(false, false, false, false, true), "active");
        assert_eq!(lifecycle(false, false, false, false, false), "idle");
    }
}
