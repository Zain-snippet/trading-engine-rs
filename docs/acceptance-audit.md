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
- A per-state-directory advisory lock prevents two writers, and an account-wide
  advisory lock keyed by a non-secret API-key fingerprint prevents two
  `run`/`reconcile` processes with different state directories from trading the
  same Testnet key on one machine and user profile.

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
- The account lock cannot coordinate two different API keys for the same Binance
  account, or processes on different machines. Operationally one key and one
  machine should own an account while an execution loop runs.
- The original Python reference and NumPy are not vendored in this repository;
  the external parity harness requires cloning the public reference and
  installing NumPy/pandas. A fresh run was completed successfully on 2026-12-12;
  checked-in golden fixtures remain the offline parity evidence.
- Credentials are held in ordinary process memory; memory zeroization is not
  implemented.
- Deleting the CSV journal while the state file survives is not detected by the
  outbox, which only covers rows not yet acknowledged. Back up state and journal
  together; a missing journal does not change trading decisions.

## Independently verified in this cycle

- Baseline commit and remote branch equality.
- Clean worktree, crate layout, CI workflow contents, and status document.
- Authenticated requests now reject non-Testnet base URLs and do not follow
  HTTP redirects, so the API-key header cannot be forwarded to another host.
  Dedicated tests prove the redirect target is never contacted.
- Journal rows are staged in the state outbox and become durable in the same
  atomic state replacement as the position or reconciliation change. Restart
  replay is idempotent by exact row, with unit tests for stage, save, crash
  before acknowledgement, and repeated startup.
- Binance HTTP 4xx codes `-1000`, `-1001`, `-1006`, and `-1007`, all 5xx
  responses, and transport failures are classified as ambiguous submissions.
  They halt new entries and are reconciled by client order ID; `-2010` and
  `-2015` remain clean rejections. A regression test covers the classification.
- CLI terminal errors are passed through secret redaction before printing.
- `doctor` validates the exact decimals of every account balance and reports
  whether each configured quote asset is present, without printing amounts.
- Startup reconciliation flags a configured symbol whose exchange base balance
  is non-zero without a tracked local position, records it once, and halts new
  entries. Dust at or below `1e-8` is treated as settled. A changed observation
  replaces the previous one for the same symbol and reason instead of stacking
  stale quantities, while an unchanged repeat records nothing.
- A corrupt or truncated journal fails closed when the engine opens, even when
  the state outbox is empty; a regression test appends a malformed row and
  asserts that startup is refused.
- The full locked dependency graph was checked with `cargo audit` 0.23.0
  against 1,594 RustSec advisories. The earlier informational `chrono`
  unmaintained advisory was removed by migrating to the maintained `time`
  crate; the final graph reports no advisories.
- The tracked-file secret scan found no credentials, private keys, `.env`,
  runtime state, or logs.
- A release-mode backtest benchmark ran both checked-in fixtures with
  deterministic trade counts; results are in `docs/performance.md`.
- The state lock rejects equivalent path spellings of the same directory and
  allows independent state directories, which documents its exact scope.
- The account lock rejects a second holder of the same non-secret identity across
  different directories, treats equivalent path spellings as the same lock,
  allows different identities and different directories independently, and
  rejects non-alphanumeric identities so no path or credential can be injected
  into the lock file name.
- Account lock acquisition order is account lock first, then state-directory
  lock, in both `run` and `reconcile`, which prevents inconsistent lock ordering.
- The checked-in BTC fixture is validated against its provenance record: SHA-256
  checksum, byte size, row count, boundary timestamps, monotonic timestamps, and
  numeric/finite OHLCV fields.
- Process-level CLI tests verify help/unknown-command exit codes, the mandatory
  `--environment testnet` selection, and that invalid configuration errors name
  the offending path.

## Verification on 2026-12-10

- The authenticated `doctor` failure `Testnet request failed: builder error`
  (13 passed, 2 failed) was reproduced with a synthetic API key containing an
  embedded control character. `TestnetCredentials::new` now rejects
  non-printable or non-ASCII values by environment-variable name, and
  `TestnetError::RequestBuild` preserves the `reqwest` cause chain, is not
  retried, and is never classified as an ambiguous order outcome. Regression
  tests cover both paths, and `doctor` now fails with the specific variable
  instead of two opaque account failures.
- With a printable synthetic key, `doctor` passed configuration, credential
  validation, endpoint allowlist, public `exchangeInfo`/filter/ticker checks for
  `ETH/USDT` and `BTC/USDT`, local client construction, and server-time
  synchronization; Binance then answered HTTP 401 `-2014` (`API-key format
  invalid`) for the read-only account/open-order checks. No real credential was
  used, printed, or committed, and no order was submitted.
- The current shell has no Testnet credentials set, so authenticated
  account/open-order verification with real credentials remains outstanding.
- Second pass: `run`/`reconcile` now take an account-wide advisory lock keyed by
  a non-secret API-key fingerprint before the state-directory lock. Tests cover
  contention, release, path aliasing, independence, and identity validation.
  This closes the different-`state_dir` concurrency gap for one machine and user
  profile; different keys for one Binance account and different machines remain
  uncoordinated.
- A new regression test validates the committed BTC fixture against its
  provenance record (SHA-256, byte size, row count, boundaries, ordering,
  numeric fields).
- `serde_json` was upgraded to 1.0.157 for RUSTSEC-2026-0649, -0650, and -0659;
  yanked `serde` 1.0.229 and `pin-project-lite` 0.2.18 were replaced. Both
  `cargo audit` and the independent OSV query report no advisories for the
  173-crate locked graph.
- Third pass: journal recovery now fails closed on a missing or mismatched
  header and repairs an empty journal with a synced header, preserving outbox
  replay idempotency. Non-Windows state replacement also syncs the parent
  directory best-effort after rename. Four regression tests cover these paths.
- Fourth pass (2026-12-12): a partial protective-exit fill now records an R
  multiple against the risk of the filled quantity, not the whole position's
  risk; a regression test covers the difference. `snapshot` was added as a
  read-only JSON projection of persisted state for a future frontend, with a
  versioned contract and a process-level test; it never contacts the exchange.
- Fresh Python–Rust parity was completed against the public reference checkout
  `c3eee178fc84004b67e5cf5f79041f8c2182a05e` with Python 3.12.10, NumPy 2.5.5,
  and pandas 3.1.2: 76 cases, 6,505,008 scalar comparisons, 912 aggregate
  metrics, 2,668 trades, 0 differences, maximum absolute difference
  `1.36e-12`, maximum relative difference `2.99e-14`. Both frozen fixture
  hashes were verified before the run. The earlier "reference and NumPy absent"
  limitation is therefore resolved for this environment; the harness still
  requires network access when rerun elsewhere.

## Test count at the latest verification

- 201 tests pass with `cargo test --locked --workspace --all-targets` (exit 0)
  across 21 targets, including the partial-exit R regression and the read-only
  `snapshot` process test.
- `cargo fmt --all -- --check` and
  `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`
  pass.
- The workspace release build (`cargo build --locked --release --workspace`)
  succeeds; the release binary is 10,728,007 bytes.
- `cargo audit --json` reports 0 vulnerabilities and 0 warnings for 173 locked
  dependencies against 1,641 advisories; an independent OSV query over all 173
  packages returns 0 hits.
- A tracked/new-file secret scan covered 87 files with 0 credential or
  private-key hits; no `.env`, state, logs, or local `config.toml` is tracked.
- Release CLI smoke: `--help`, `validate-config`, `status`, and `snapshot` exit
  0; unknown command and missing config exit 1. `doctor --environment testnet`
  with no credentials reports 9 passed, 1 failed (missing credentials), 1
  skipped, exit 1, with public Testnet metadata and tickers passing read-only.
- CI run `48833033331` on code commit `8b4a056`: success.
- CI run `48929354504` on code commit `096fe66`: success.

## Requires credentials or explicit authorization

- Authenticated `doctor` account/open-order checks beyond local validation.
- Real Testnet order submission, cancellation, partial-fill observation, and
  final reconciliation.
- Any claim of live trading success.

No order was submitted during this audit.
