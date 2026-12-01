# Backtest performance

Date: 2026-12-01

## Method

`crates/backtest/examples/benchmark.rs` runs the checked-in 4-hour fixtures
through the production backtest path (`run` + `metrics`) for a fixed number of
iterations, asserts that every run produces the same trade count, and reports
wall-clock time. It adds no dependencies and works on stable Rust.

```text
cargo run --release -p trading-engine-backtest --example benchmark
```

This is a throughput smoke benchmark, not a statistical benchmark with
confidence intervals. Results vary with CPU frequency scaling, background load,
and the Rust toolchain.

## Environment

- OS: Windows 10 Home (10.0.19045), x86_64
- CPU: Intel Core i5-7200U @ 2.50 GHz (2 cores / 4 threads)
- Memory: 12 GB
- Rust: `rustc 1.100.0 (0ef1bc386 2026-11-09)`
- Profile: `--release` (workspace default)

## Measured results

| Fixture | Strategy | Candles | Runs | Trades | Final equity | Total | Per run | Throughput |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| ETHUSDT 4h 2023-09–2024-12 | Donchian 55/50, 2 ATR | 2,928 | 100 | 16 | 13,943.0967 | 102.359 ms | 1.024 ms | 2.86 M candles/s |
| BTCUSDT 4h 2020-01–2026-11 | Donchian 100/20, 2 ATR | 15,125 | 30 | 83 | 28,448.3375 | 146.347 ms | 4.878 ms | 3.10 M candles/s |

The final-equity values match the Python-derived golden tests in
`crates/backtest/tests/`, so the benchmark exercises the same execution path
rather than a reduced copy.

## Interpretation and limits

- A full BTC 4-hour history backtest completes in roughly 5 ms on this
  machine, so parameter sweeps are inexpensive and the live loop's backtest
  work is not a throughput concern.
- The numbers cover CPU-side backtest logic only. They exclude fixture parsing,
  disk I/O, network market-data retrieval, and exchange round trips.
- The benchmark intentionally does not run in CI, where shared-runner timing
  would be noisy and not actionable.
