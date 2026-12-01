# Final engineering audit

Date opened: 2026-12-01
Baseline commit: `b709ffaafb78398f72a80c7f6fa6571dde671f4b`
Branch: `main` (local `HEAD` equalled `origin/main` when the audit began)

This document records the state of the project at the start of the final
engineering pass, the defects found, and the work completed. It is updated at
the end of the pass; see the closing sections for the final verified state.

## Scope and authority

The project is a long-only Binance **Spot Testnet** research and simulation
engine. It must never contact production Binance, use futures or margin, enable
leverage, open shorts, or place real-money orders.

Authenticated read-only Testnet requests are permitted when credentials already
exist. Order submission, cancellation, replacement, and every other
account-mutating operation require explicit operator authorization; none was
granted during this pass. The engine and its exchange-facing order lifecycle are
therefore exercised with deterministic mocks and local simulations only.

## Architecture at baseline

| Crate | Responsibility |
|---|---|
| `core` | Validated candles, UTC timestamps, symbol identity, decimal money, long-only signals, positions, fills, market-order intents. |
| `config` | Strict TOML configuration and validation, including symbol defaults and risk limits. |
| `indicators` | EMA, RSI, true range, pandas-compatible ATR, shifted Donchian channels. |
| `strategies` | Long-only Donchian breakout, EMA crossover, and RSI mean-reversion signals. |
| `risk` | Sizing helpers, equity calculation, initial stops, daily loss/kill/pause gates. |
| `persistence` | Atomic JSON state, CSV journal, staged journal outbox, state-directory lock, secret redaction. |
| `sim` | Deterministic single-process simulated orchestration. |
| `backtest` | Historical simulation with next-candle-open execution and performance metrics. |
| `binance` | Spot Testnet public REST client, signed authenticated client, decimal parsing, exchange filters, order lifecycle types. |
| `live` | Testnet orchestration: intent persistence, submission, ambiguity handling, reconciliation, protective exits. |
| `cli` | Operator commands, configuration loading, read-only acceptance checks, run loop. |

The public and authenticated HTTP clients are pinned to
`https://testnet.binance.vision/api`, reject other bases except loopback under
unit tests, and refuse redirects. Credentials come only from
`BINANCE_TESTNET_API_KEY` and `BINANCE_TESTNET_API_SECRET`.

## Capabilities present at baseline

- Public market data: server time, exchange information, filters, tickers,
  completed klines.
- Signed authenticated requests: account, balances, open orders, order status,
  order submission, cancellation, `myTrades`, server-time synchronisation.
- Durable order intents with deterministic client order IDs before any POST.
- Ambiguity classification for transport failures, HTTP 5xx, and Binance
  `-1000`, `-1001`, `-1006`, and `-1007`; reconciliation by client order ID.
- Long-only spot position tracking, partial-fill accounting by exchange trade
  ID, fee recording, and reconciliation against exchange balances and open
  orders.
- Atomic JSON state replacement and a staged journal outbox with idempotent
  replay.
- State-directory advisory lock and control files (`PAUSE`, `KILL`, `STOP`).
- Read-only `doctor` acceptance command with exact-decimal balance validation.
- Deterministic mocked HTTP and broker tests; checked-in Python-era golden
  fixtures for indicators, strategies, backtests, and boundary trades.
- CI on GitHub Actions: formatting, Clippy with `-D warnings`, and all tests.

## Outstanding limitations found at baseline

1. `chrono 0.4.45` was flagged unmaintained (RUSTSEC-2026-0543). It was a
   direct dependency used for UTC instants, calendar dates, parsing, and
   formatting. **Resolved** by migrating to `time 0.3`, preserving UTC
   semantics, the fixture format, ISO date serialization, journal formatting,
   and backtest daily grouping.
2. The single-writer lock is scoped to one state directory. Two processes using
   different state directories but the same Testnet account can both run
   execution loops.
3. Protective exits are process-polled market orders. No exchange-native stop
   order is placed, so downtime leaves a tracked position unprotected.
4. Crash-consistency tests cover the main outbox path but not every interruption
   point, disk-full behavior, permission errors, or Windows replacement
   semantics.
5. The mock broker covers many lifecycle transitions but has limited
   deterministic coverage of malformed responses, duplicate execution reports,
   changing filters, and staged failure injection.
6. The Python reference repository is not present locally and NumPy is not
   installed, so the original implementation cannot currently be executed for
   fresh fixture generation.
7. The CLI reports several states, but operator output does not clearly
   distinguish process-polled protection from exchange-native protection, nor
   does it expose the account-lock identity.
8. No production-readiness gap analysis existed.
9. Benchmarks cover backtests but not indicator evaluation, candle processing,
   state serialization, journal replay, or startup recovery.

## Defects and risks recorded before changes

| Item | Kind | Impact | Planned disposition |
|---|---|---|---|
| Unmaintained `chrono` | Dependency advisory | No current memory-safety CVE, but no upstream fixes | Migrate to a maintained time library if behaviour can be preserved |
| State-directory-only lock | Concurrency | Same account can run twice from two directories | Add account-scoped lock derived from a hash of the API key |
| Process-polled protection | Operational safety | Position unprotected while the process is down | Research exchange-native protection; implement only what can be proven safe |
| Outbox interruption coverage | Persistence | Unknown gaps at rare crash points | Add fault-injection tests and fix reproducible issues |
| Mock failure coverage | Verification | Some exchange failures unexercised | Extend deterministic failure injection |
| Python parity | Correctness evidence | Fresh cross-language comparison missing | Clone reference read-only and attempt a reproducible environment |
| Release documentation | Operability | No gap analysis or release notes | Add both without claiming production readiness |

## Test coverage at baseline

- 183 tests pass with `cargo test --locked --all-targets`.
- Formatting and Clippy (`-D warnings`) pass.
- `cargo audit` (1,594 advisories, 180 crates) and an independent OSV query both
  report only the informational `chrono` advisory.
- The tracked-file secret scan reports no credentials, `.env`, runtime state, or
  logs.
- CI run `46734186432` for the baseline commit completed successfully.

## External verification requirements

| Requirement | Status |
|---|---|
| Public Spot Testnet connectivity | Previously verified read-only; re-checked when possible |
| Authenticated account/open-order read | Blocked: credentials absent |
| Actual order submission, fills, cancellation | Blocked: credentials and explicit authorization absent |
| Fresh Python fixture generation | Blocked: reference repository and NumPy absent locally |

## Task checklist for this pass

- [ ] Baseline audit and status document (this file)
- [x] Replace `chrono` with a maintained dependency without behaviour changes
- [ ] Add account-level execution lock with tests and documentation
- [ ] Audit and harden persistence/crash consistency with fault injection
- [ ] Audit order lifecycle, ambiguity handling, and reconciliation; add tests
- [ ] Audit decimal and exchange-filter calculations
- [ ] Audit risk-management boundaries and UTC daily reset
- [ ] Attempt reproducible Python/Rust parity comparison
- [ ] Extend deterministic mock exchange failure injection
- [ ] Complete security, dependency, and secret review
- [ ] Audit CLI help, exit codes, locking, and operator output
- [ ] Extend and record performance measurements
- [ ] Research exchange-native protective orders; implement safe mock-tested design or document exact blocker
- [ ] Add production-readiness gap analysis
- [ ] Update all documentation and release notes
- [ ] Run full verification, review diff, push milestones, verify CI
