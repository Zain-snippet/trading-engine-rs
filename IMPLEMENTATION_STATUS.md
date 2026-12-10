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
- [x] CLI positional/option parsing and UTF-8 BOM tolerance
- [x] Operator warning before stop/kill with tracked positions
- [x] Run-loop retry after transient cycle errors
- [x] Signed-request server-time synchronization
- [P] Testnet error classification and bounded read-only retry
- [P] Read-only Testnet acceptance command (`doctor`)
- [P] Single-writer state-directory lock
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
- Latest verified remote commit `7dd302d00a158ea595a6be5fed4d7755351409b6`;
  CI run `48447949585` completed successfully. Preceding commits
  `87e054e` (dependency refresh), `07c88e8` (credential and builder-error fix),
  and user-authored `ca53c09` (MIT license) are included in the verified tree.
  Earlier verified commits: `53ffe00` (CI `46770146926`), `0383211`
  (CI `46742345871`), and `b43ab2e` (CI `46733833812`). The intermediate
  `17b8f36` commit failed CI and was corrected by `53ffe00`.

## External verification still required

- [!] Credentialed Spot Testnet connectivity and account check: the earlier
  `doctor` failure (`Testnet request failed: builder error`, 13 passed / 2
  failed) is reproducible only when `BINANCE_TESTNET_API_KEY` contains an
  embedded control character. The client now rejects such a value by name
  before building any request. The current shell has no Testnet variables set,
  so the read-only account and open-order checks remain unverified with real
  credentials. With a synthetic printable key, `doctor` passed configuration,
  credential validation, endpoint, public metadata/ticker, and server-time
  checks, and Binance answered HTTP 401 `-2014` for account and open orders.
  Public Testnet connectivity was verified read-only: `doctor` reached
  `exchangeInfo` and ticker endpoints for `ETH/USDT` and `BTC/USDT`.
- [!] Actual Testnet order lifecycle check: not run; no order authorization was
  granted. No Testnet orders have been submitted.
- [!] Standalone Python–Rust parity harness: this checkout lacks the original
  Python reference repository and NumPy. Checked-in Rust golden parity tests
  are available and pass; the previously documented 76-configuration harness
  results were not rerun during this integration.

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
- JSON state replacement is atomic, and journal rows are staged in the state
  outbox before the same save, then appended and acknowledged. A crash at any
  point loses no event and cannot duplicate one on replay. A corrupt journal
  still fails closed at startup.
- Both HTTP clients accept only the fixed Spot Testnet base (plus loopback in
  unit tests) and refuse redirects, so authenticated headers cannot be
  forwarded to another host.
- A submission that fails with a transport error, a 5xx response, or Binance
  `-1000`, `-1001`, `-1006`, or `-1007` is treated as an unknown outcome. The
  process halts new entries and reconciles by client order ID instead of
  assuming rejection or resubmitting.
- `run`, `reconcile`, and `resume` hold an exclusive advisory lock on
  `state_dir/testnet.lock`. A second writer fails with a clear error instead of
  racing on the state file. The lock is released when the process exits.
- Signed `GET` requests retry a bounded number of transient failures and
  resynchronize on `-1021`; signed `POST` order requests are never retried
  automatically. An ambiguous order is reconciled by client order ID.
- `doctor` performs only read-only checks and never submits, cancels, or mutates
  an order.
