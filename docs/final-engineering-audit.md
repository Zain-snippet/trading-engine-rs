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

## Closing verification (2026-12-10)

The evidence in this section applies to commit `7dd302d` (code fix `07c88e8`,
dependency refresh `87e054e`, documentation `7dd302d`). CI run `48447949585`
completed successfully. A user-authored MIT `LICENSE` commit (`ca53c09`)
appeared on the remote during the pass; the local work was rebased onto it, not
force-pushed over it.

### Authenticated `doctor` failure: diagnosed and fixed

Symptom: `[FAIL] account: Testnet request failed: builder error` and
`[FAIL] open orders: Testnet request failed: builder error`, with 13 checks
passing and 2 failing. Public connectivity, server-time synchronization, and
local credential acceptance had all passed, so the failure was not an endpoint,
TLS, or signing problem.

The failure was reproduced exactly (same message, same 13/2 counts) with a
synthetic API key containing an embedded control character (U+000B). `reqwest`
refuses to put such a byte in the `X-MBX-APIKEY` header, but its `Display`
output is only `builder error`; the code discarded the error source chain,
classified the failure as a transient transport error, and printed guidance
that blamed network connectivity. A real Testnet key containing an embedded
line break or other control character produces precisely this failure, so the
earlier failure is explained by the credential value itself rather than by the
exchange, network, or signing logic.

Fix (`07c88e8`):

- `TestnetCredentials::new` trims surrounding whitespace as before, then
  rejects any remaining non-printable or non-ASCII byte and names the offending
  environment variable.
- `TestnetError::RequestBuild` preserves the `reqwest` source chain while still
  stripping the signed URL. It is non-transient, never retried, and never
  classified as an ambiguous order outcome, because no bytes reached the
  network.
- `doctor` validates the credential format before authenticated checks, so it
  reports the malformed variable instead of two opaque account failures.
- Regression tests cover credential rejection, builder-cause preservation,
  non-transient classification, and the live submission classifier.

Observed results after the fix:

| Scenario | Result |
|---|---|
| Key with an embedded control character | `[FAIL] credentials: invalid Testnet credentials: BINANCE_TESTNET_API_KEY contains non-printable or non-ASCII characters`; authenticated checks skipped; 9 passed, 1 failed, 1 skipped |
| Printable synthetic key | Credential, endpoint, public metadata/ticker, client, and server-time checks pass; Binance answers HTTP 401 `-2014` for account and open orders; 13 passed, 2 failed |
| Real Testnet credentials | Not available in the current shell; authenticated account/open-order acceptance remains unverified |
| Order submission, fills, cancellation | Not attempted; no authorization was granted |

### Dependency advisories found during the closing pass

The advisory database of 2026-12-06 reported three `serde_json` 1.0.154 issues
(RUSTSEC-2026-0649, -0650, -0659). Exchange responses are untrusted input, so
the stack-exhaustion issue was relevant. `serde_json` was upgraded to 1.0.157
and the yanked `serde` 1.0.229 and `pin-project-lite` 0.2.18 were replaced
(`87e054e`). `cargo audit` and an independent OSV query now report no
advisories for the 173-crate locked graph.

### Verification performed

- `cargo fmt --all -- --check`: pass.
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: pass.
- `cargo test --locked --all-targets`: 187 tests pass.
- `cargo build --locked --release --workspace`: pass.
- `cargo audit` (1,630 advisories): no vulnerabilities. Independent OSV query
  over 162 registry crates: no hits.
- Tracked-file secret scan: 84 files, no credentials, `.env`, state, logs, or
  key material.
- `doctor` release binary: public Testnet checks pass for both configured
  symbols; authenticated path verified as described above.
- CLI smoke: `--help`, `validate-config`, and `status` exit as documented.
- CI run `48447949585`: success.

### Remaining gaps after this pass

1. Account-level execution coordination is still absent; the lock remains
   scoped to one state directory.
2. Protective exits are still process-polled market orders; no exchange-native
   stop order is placed.
3. Crash-consistency fault injection does not cover every interruption point,
   disk-full conditions, or permission failures.
4. Fresh Python/Rust parity execution remains blocked; checked-in golden parity
   tests pass.
5. Authenticated read-only acceptance and the real order lifecycle remain
   externally blocked as described above.

No production readiness is claimed.

## Task checklist disposition

- [x] Baseline audit and status document (this file)
- [x] Replace `chrono` with a maintained dependency without behaviour changes
  (`17b8f36`)
- [ ] Account-level execution lock with tests and documentation: deferred; the
  lock remains state-directory scoped
- [x] Audit and harden persistence/crash consistency (`7f71d89`, journal outbox
  and lock tests)
- [x] Audit order lifecycle, ambiguity handling, and reconciliation
  (`2ebd651`, plus the builder-error classification in this pass)
- [x] Audit decimal and exchange-filter calculations (validation regression
  tests)
- [x] Audit risk-management boundaries and UTC daily reset (`time` migration
  tests)
- [ ] Fresh Python/Rust parity execution: blocked; checked-in golden Rust
  parity tests pass
- [x] Extend deterministic mock exchange failure injection (rejection,
  ambiguity, restart, rate limit, timestamp resynchronisation)
- [x] Complete security, dependency, and secret review (`docs/security-audit.md`)
- [x] Audit CLI help, exit codes, locking, and operator output (process-level
  tests)
- [x] Extend and record performance measurements (`docs/performance.md`)
- [ ] Exchange-native protective orders: deferred; process-polled exits remain
  the active protection model
- [x] Production-readiness gap analysis (this document and
  `IMPLEMENTATION_STATUS.md`)
- [x] Update all documentation and release notes
- [x] Run full verification, review diff, push milestones, verify CI

