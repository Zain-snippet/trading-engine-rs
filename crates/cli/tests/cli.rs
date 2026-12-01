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
fn invalid_configuration_exits_nonzero_and_names_the_path() {
    let output = run(&["validate-config", "definitely-missing-cli-test.toml"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("definitely-missing-cli-test.toml"));
}
