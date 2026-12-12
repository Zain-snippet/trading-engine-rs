# Binance Spot Testnet integration status

This checklist tracks the Testnet integration end to end:

- `[ ]` Not started.
- `[~]` In progress.
- `[x]` Implemented and locally verified.
- `[P]` Committed and pushed; remote commit verified.
- `[!]` Blocked by a genuine external dependency or unresolved issue.

## Implementation and local verification

- [x] Architecture integration
- [x] Public REST market data
- [x] Completed-candle handling
- [x] Testnet authentication and request signing
- [x] Account and balance retrieval
- [x] Exchange information and symbol filters
- [x] Quantity and price validation
- [x] Order submission
- [x] Order-status tracking
- [P] Exchange-rejection handling without position or resubmission
- [x] Partial-fill reconciliation
- [x] Ambiguous timeout recovery
- [x] Duplicate-order prevention
- [x] Persistent state
- [x] Restart recovery
- [x] Exchange/local-state reconciliation
- [x] Pause and kill controls
- [x] Daily risk limits
- [x] CLI operations
- [x] Read-only JSON `snapshot` command and frontend integration contract
  (`docs/frontend-integration-contract.md`)
- [x] CLI positional/option parsing and UTF-8 BOM tolerance
- [x] Operator warning before stop/kill with tracked positions
- [x] Run-loop retry after transient cycle errors
- [x] Signed-request server-time synchronization
- [P] Testnet error classification and bounded read-only retry
- [P] Read-only Testnet acceptance command (`doctor`)
- [P] Single-writer state-directory lock
- [x] Account-wide API-key lock for `run`/`reconcile` (non-secret fingerprint)
- [x] Endpoint allowlist and redirect refusal for both HTTP clients
- [x] Durable journal outbox with idempotent restart replay
- [x] Ambiguous Binance 4xx outcome classification (`-1000/-1001/-1006/-1007`)
- [x] Terminal error redaction and CI checkout credential hardening
- [x] Credential format validation and request-builder error diagnosis
- [x] Dependency refresh for the December 2026 `serde_json` advisories and
  yanked crates
- [x] Baseline acceptance audit (`docs/acceptance-audit.md`)
- [x] Security and secret-handling audit (`docs/security-audit.md`)
- [x] Stable-Rust backtest benchmark and recorded results (`docs/performance.md`)
- [x] Automated test suite
- [x] Existing Python–Rust parity golden-test regression
- [x] Documentation
- [x] GitHub Actions fmt/clippy/test verification for the pushed changes

## Remote state

- [P] Implementation, safety fixes, and documentation are committed to
  `origin/main`.
- [P] GitHub Actions (`fmt`, `clippy`, `test`) passed for every pushed change.
- Code verification commit `096fe66ed1aa2baff691deb6e7d79c62d5f0372d`
  (partial-exit R denominator fix, read-only `snapshot` and frontend contract,
  fresh 76-case Python/Rust parity evidence); CI run `48929354504` completed
  successfully on that exact commit. Preceding verified commits: `df26f3b`
  (docs, CI `48833533344`), `8b4a056` (journal header fail-closed/empty-journal
  repair, Unix directory fsync, regression tests; CI `48833033331`), `9be860e`
  (docs, CI `48455421071`), `77c2589` (account-wide Testnet lock, CI
  `48455223304`), `8045cf8` (final audit close, CI `48448287274`), `7dd302d`
  (CI `48447949585`), `87e054e` (dependency refresh), `07c88e8` (credential and
  builder-error fix), and user-authored `ca53c09` (MIT license). Earlier
  verified commits: `53ffe00` (CI `46770146926`), `0383211` (CI
  `46742345871`), and `b43ab2e` (CI `46733833812`). The intermediate `17b8f36`
  commit failed CI and was corrected by `53ffe00`.
- Final local verification on the code commit: 201 tests pass across 21 targets
  (`cargo test --locked --workspace --all-targets`), formatting and Clippy
  `-D warnings` pass, the release workspace builds (10,728,007-byte binary),
  `cargo audit` reports no vulnerabilities or warnings for the 173-crate graph
  against 1,641 advisories, an OSV `querybatch` over all 173 crates returns 0
  hits, a 87-file tracked/new secret scan returns 0 hits, and the public
  read-only `doctor` checks pass for both configured symbols (credentials still
  absent, so authenticated checks remain skipped).

## External verification still required

- [!] Credentialed Spot Testnet connectivity and account check: the earlier
  `doctor` failure (`Testnet request failed: builder error`, 13 passed / 2
  failed) is reproducible only when `BINANCE_TESTNET_API_KEY` contains an
  embedded control character. The client now rejects such a value by name
  before building any request. Process, User, and Machine environment scopes
  were re-checked on 2026-12-10 and contain neither variable, so the read-only
  account and open-order checks remain unverified with real credentials. With a
  synthetic printable key, `doctor` passed configuration, credential
  validation, endpoint, public metadata/ticker, and server-time checks, and
  Binance answered HTTP 401 `-2014` for account and open orders. Public Testnet
  connectivity was verified read-only again: the release `doctor` passed
  `exchangeInfo`, filter, and ticker checks for `ETH/USDT` and `BTC/USDT`
  (9 passed, 1 failed for missing credentials, 1 skipped; exit 1).
- [!] Actual Testnet order lifecycle check: not run; no order authorization was
  granted. No Testnet orders have been submitted.
- [x] Standalone Python–Rust parity harness rerun on 2026-12-12 against the
  public reference checkout at commit
  `c3eee178fc84004b67e5cf5f79041f8c2182a05e` (Python 3.12.10, NumPy 2.5.5,
  pandas 3.1.2): 76 cases, 6,505,008 scalar comparisons, 912 aggregate metric
  comparisons, 2,668 trades, 0 cases with differences; maximum absolute
  difference `1.36e-12`, maximum relative difference `2.99e-14`. The frozen
  fixture hashes were verified first. Checked-in Rust golden parity tests also
  pass and require no Python.

## Current safety notes

- REST endpoints are fixed to Binance Spot Testnet; commands that access the
  exchange require the explicit `--environment testnet` option.
- Ambiguous submissions and unresolved exchange discrepancies block new
  entries. Existing protective exits remain enabled while the process runs.
- Startup reconciliation also flags a non-zero base balance in a configured
  symbol when no local position exists, and halts new entries for operator
  review; the balance is never auto-liquidated.
- A failed polling cycle is logged and retried after `poll_s`; the process does
  not exit on a transient network error.
- `stop` and `kill` print a warning when tracked positions remain open, because
  protective exits only run while the process is alive.
- Protective exits are process-polled market orders, not exchange-side stop
  orders. Process or network downtime can delay exit handling.
- If a position is below market quantity or notional filters, it remains
  tracked and the CLI reports the blocked exit. No automatic liquidation or
  dust conversion is applied.
- JSON state replacement is atomic (with a best-effort parent-directory sync on
  Unix), and journal rows are staged in the state outbox before the same save,
  then appended and acknowledged. A crash at any point loses no event and cannot
  duplicate one on replay. A zero-length journal is repaired with a synced
  header; a non-empty journal whose header is missing or differs from the
  documented columns fails closed at startup instead of silently dropping the
  first data row.
- Both HTTP clients accept only the fixed Spot Testnet base (plus loopback in
  unit tests) and refuse redirects, so authenticated headers cannot be
  forwarded to another host.
- A submission that fails with a transport error, a 5xx response, or Binance
  `-1000`, `-1001`, `-1006`, or `-1007` is treated as an unknown outcome. The
  process halts new entries and reconciles by client order ID instead of
  assuming rejection or resubmitting.
- `run` and `reconcile` hold an exclusive advisory lock on
  `state_dir/testnet.lock`, so a second writer fails with a clear error instead
  of racing on the state file. Before that they take an account-wide advisory
  lock keyed by a non-secret 128-bit API-key fingerprint in a per-user directory
  outside every state directory (`%LOCALAPPDATA%\trading-engine-rs\account-locks`
  on Windows). Two processes with different state directories but the same key
  now fail closed. Both locks are released when the process exits, including
  after a crash. Limits: different API keys for the same Binance account and
  processes on different machines are not coordinated.
- Signed `GET` requests retry a bounded number of transient failures and
  resynchronize on `-1021`; signed `POST` order requests are never retried
  automatically. Authentication and permanent API errors are not retried. An
  ambiguous order is reconciled by client order ID.
- `doctor` performs only read-only checks and never submits, cancels, or mutates
  an order.
