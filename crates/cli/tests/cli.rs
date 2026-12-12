//! Process-level CLI contract tests: exit codes and user-facing errors.

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_trading-engine"))
        .args(args)
        .output()
        .expect("CLI binary should start")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

#[test]
fn no_arguments_or_help_exits_zero_and_prints_usage() {
    for args in [vec![], vec!["--help"], vec!["help"]] {
        let output = run(&args);
        assert!(output.status.success(), "args {args:?} should succeed");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("trading-engine doctor --environment testnet"));
        assert!(stdout.contains("trading-engine run --environment testnet"));
    }
}

#[test]
fn unknown_command_exits_nonzero_with_a_clear_error() {
    let output = run(&["not-a-command"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("unknown command: not-a-command"));
}

#[test]
fn exchange_commands_require_explicit_testnet_selection() {
    let output = run(&["account"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("pass --environment testnet explicitly"));

    let output = run(&["doctor", "--environment", "production"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("only --environment testnet is available"));
}

#[test]
fn snapshot_is_read_only_json_without_environment_flag() {
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "cli-snapshot-{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let state_dir = dir.join("state");
    let log_dir = dir.join("logs");
    std::fs::create_dir_all(&state_dir).unwrap();
    std::fs::create_dir_all(&log_dir).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(state_dir.join("PAUSE"), "paused\n").unwrap();
    let state = serde_json::json!({
        "positions": {
            "ETH/USDT": {
                "qty": 0.5, "entry": 2000.0, "stop": 1980.0, "atr": 10.0,
                "entry_time": "2024-12-31T00:00:00Z", "candle": "1735603200000",
                "entry_fee": 0.0, "client_id": "client-1", "order_id": "42",
                "risk_quote": 10.0
            }
        },
        "pending": {},
        "last_candle": {"ETH/USDT": "1735603200000"},
        "day": "2024-12-31",
        "day_start_equity": 1000.0,
        "paused_day": null,
        "halted": true,
        "closed": [{
            "symbol": "ETH/USDT", "entry_time": "2024-12-30T00:00:00Z",
            "exit_time": "2024-12-31T00:00:00Z", "entry": 2000.0, "exit": 2010.0,
            "qty": 0.5, "pnl": 5.0, "r": 0.5, "reason": "signal"
        }],
        "journal_sequence": 0
    });
    std::fs::write(
        state_dir.join("testnet-state.json"),
        serde_json::to_vec_pretty(&state).unwrap(),
    )
    .unwrap();
    let config = format!(
        "state_dir = {:?}\nlog_dir = {:?}\n",
        state_dir.display().to_string().replace('\\', "/"),
        log_dir.display().to_string().replace('\\', "/")
    );
    let config_path = dir.join("config.toml");
    std::fs::write(&config_path, config).unwrap();

    let output = run(&["snapshot", config_path.to_str().unwrap()]);
    assert!(output.status.success(), "snapshot should succeed");
    let text = String::from_utf8(output.stdout).unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&text).expect("snapshot must be JSON");
    assert_eq!(snapshot["schema_version"], 1);
    assert_eq!(snapshot["environment"], "spot_testnet");
    assert_eq!(snapshot["halted"].as_bool(), Some(true));
    assert_eq!(snapshot["controls"]["paused"].as_bool(), Some(true));
    assert_eq!(snapshot["controls"]["killed"].as_bool(), Some(false));
    assert_eq!(snapshot["risk"]["day"], "2024-12-31");
    assert_eq!(snapshot["positions"][0]["symbol"], "ETH/USDT");
    assert_eq!(snapshot["positions"][0]["client_order_id"], "client-1");
    assert_eq!(snapshot["closed_trades"]["count"], 1);
    assert_eq!(snapshot["closed_trades"]["realized_pnl"], 5.0);
    assert_eq!(snapshot["exchange"]["orders"].as_array().unwrap().len(), 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_configuration_exits_nonzero_and_names_the_path() {
    let output = run(&["validate-config", "definitely-missing-cli-test.toml"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("definitely-missing-cli-test.toml"));
}
