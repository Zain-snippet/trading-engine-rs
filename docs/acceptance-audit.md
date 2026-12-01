# Acceptance audit baseline

Date: 2026-12-01

This document records the repository state and independently verified
capabilities at the start of the current acceptance cycle. Historical status
claims were re-checked against the checked-out source, tests, and remote branch.

## Repository state at baseline

- Repository: `Zain-snippet/trading-engine-rs`
- Branch: `main`
- Starting `HEAD`: `30f6593b033afb14cd4c095968c236fef02f4b47`
- `origin/main`: the same commit at baseline
- Worktree: clean
- CI at baseline: GitHub Actions success for the reported commit
- Binary name: `trading-engine` (`crates/cli`)

## Existing capabilities verified in source

- Spot Testnet REST base is compiled in as `https://testnet.binance.vision/api`;
  no production, futures, or margin endpoint is configurable.
- Credentials are read only from `BINANCE_TESTNET_API_KEY` and
  `BINANCE_TESTNET_API_SECRET`; `TestnetCredentials` has no `Debug`
  implementation and values are never written to configuration.
- HMAC-SHA256 signing, canonical parameter encoding, configurable receive
  window, and server-time offset synchronization are implemented.
- Signed `GET` requests retry bounded transient failures; signed `POST` order
  requests are never retried automatically.
- Durable order intents are persisted before submission; ambiguous submissions
  are reconciled by deterministic client ID and exchange trade IDs.
- Decimal-safe exchange filter and balance validation runs before submission.
- Partial fills are accumulated by trade ID; positions and fees are persisted
  with the deduplication ledger in one state save.
- Startup reconciliation checks in-flight orders, untracked open orders, and
  tracked base balances against the exchange; unresolved findings halt new
  entries and block `resume`.
- Protective exits are process-polled market orders, not exchange-native stop
  orders.
- CLI commands exist for configuration validation, diagnostics, account/order
  inspection, reconciliation, market data, controls, and the run loop.
- State replacement is atomic; journal appends are now committed through a
  durable outbox so a crash between state and journal writes can be replayed
  idempotently.
- A per-state-directory advisory lock prevents two writers.

## Existing test coverage at baseline

- Unit and golden tests across core, config, indicators, strategies, risk,
  persistence, simulator, backtest, Binance transport, live engine, and CLI.
- 163 tests passed before this cycle's additions.
- Golden Python-era fixtures cover indicator initialization, strategy grids,
  backtest summaries, and boundary trades.
- Mocked HTTP tests cover signing, timestamp errors, rate limiting, malformed
  responses, and non-retry of signed `POST`.

## Known limitations at baseline

- No credentialed Spot Testnet account or order has been exercised in this
  checkout; credentials were absent.
- No actual Testnet order may be submitted without explicit authorization.
- Protective exits stop running while the process is offline.
- Balanced dust below exchange filters blocks graceful `stop` completion.
- A state directory lock is not account-level coordination; two state
  directories can still act on one Testnet account.
- The original Python repository and NumPy are not available locally, so the
  external parity harness cannot be rerun. Checked-in golden fixtures remain
  the parity evidence.
- Credentials are held in ordinary process memory; memory zeroization is not
  implemented.

## Independently verified in this cycle

- Baseline commit and remote branch equality.
- Clean worktree, crate layout, CI workflow contents, and status document.
- Authenticated requests now reject non-Testnet base URLs and do not follow
  HTTP redirects, so the API-key header cannot be forwarded to another host.
- Journal appends are flushed to durable storage and protected by a state
  outbox with idempotent restart replay.

## Requires credentials or explicit authorization

- Authenticated `doctor` account/open-order checks.
- Real Testnet order submission, cancellation, partial-fill observation, and
  final reconciliation.
- Any claim of live trading success.

No order was submitted during this audit.
