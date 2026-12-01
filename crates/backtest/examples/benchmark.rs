//! Stable-Rust backtest throughput benchmark.
//!
//! Run with:
//! `cargo run --release -p trading-engine-backtest --example benchmark`
//!
//! It uses the checked-in fixtures and reports wall-clock duration over a fixed
//! number of runs. Results are environment-specific and are recorded in
//! `docs/performance.md`; this is not a correctness test.

use std::time::Instant;

use trading_engine_backtest::{metrics, run, BacktestConfig};
use trading_engine_core::{Candle, Money, Timestamp};
use trading_engine_strategies::Donchian;

fn parse_fixture(csv: &str) -> Vec<Candle> {
    csv.lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let fields: Vec<_> = line.split(',').collect();
            Candle::new(
                Timestamp::parse_fixture(fields[0]).expect("fixture timestamp"),
                Money::new(fields[1].parse().expect("fixture open")).expect("valid open"),
                Money::new(fields[2].parse().expect("fixture high")).expect("valid high"),
                Money::new(fields[3].parse().expect("fixture low")).expect("valid low"),
                Money::new(fields[4].parse().expect("fixture close")).expect("valid close"),
                fields[5].parse().expect("fixture volume"),
            )
            .expect("valid candle")
        })
        .collect()
}

fn bench(
    label: &str,
    candles: &[Candle],
    entry: usize,
    exit: usize,
    stop_mult: f64,
    iterations: usize,
) {
    let strategy = Donchian::new(entry, exit, stop_mult).expect("valid strategy");
    let config = BacktestConfig::default();
    let warm = run(candles, &strategy, config).expect("warm-up run");
    let summary = metrics(&warm, config.initial);
    let trades = warm.trades.len();

    let started = Instant::now();
    for _ in 0..iterations {
        let result = run(candles, &strategy, config).expect("benchmark run");
        assert_eq!(result.trades.len(), trades, "nondeterministic trade count");
    }
    let elapsed = started.elapsed();
    let per_run = elapsed / u32::try_from(iterations).expect("iteration count fits");
    let bars = candles.len() * iterations;
    let bars_per_second = bars as f64 / elapsed.as_secs_f64();

    println!(
        "{label}: {} candles x {iterations} runs, {trades} trades, final={:.4}, \
         total={:.3?}, per-run={:.3?}, {:.0} candles/s",
        candles.len(),
        summary.final_equity,
        elapsed,
        per_run,
        bars_per_second
    );
}

fn main() {
    let eth = parse_fixture(include_str!(
        "../../../fixtures/ETHUSDT_4h_2023-09_2024-12.csv"
    ));
    let btc = parse_fixture(include_str!(
        "../../../fixtures/BTCUSDT_4h_2020-01_2026-11-25.csv"
    ));
    println!(
        "{} {} / release profile",
        std::env::consts::OS,
        std::env::consts::ARCH
    );

    bench("ETHUSDT 4h Donchian 55/50/2", &eth, 55, 50, 2.0, 100);
    bench("BTCUSDT 4h Donchian 100/20/2", &btc, 100, 20, 2.0, 30);
}
