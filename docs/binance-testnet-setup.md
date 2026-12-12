# Local Binance Spot Testnet CLI

This CLI is fixed to Binance Spot Testnet. It has no production endpoint. `run`
can submit Testnet market orders when the configured strategy and risk checks
produce an entry or exit; review the configuration and Testnet balances first.
No command sends an order as part of the automated test suite.

## Windows PowerShell setup

Install a current stable Rust toolchain, clone the repository, then from the
repository root create a local config and set the credentials in the current
PowerShell session:

```powershell
Copy-Item config.example.toml config.toml
$env:BINANCE_TESTNET_API_KEY = "<spot-testnet-key>"
$env:BINANCE_TESTNET_API_SECRET = "<spot-testnet-secret>"
cargo run --locked -p trading-engine-cli -- validate-config config.toml
```

Credentials are read only from these environment variables. The executable
does not parse `.env` files. Keep credentials out of command history where
possible and do not commit the local config, credentials, state, or logs.

Surrounding whitespace is trimmed. The remaining value must be printable ASCII;
an embedded line break, control character, or non-ASCII text is rejected by
name before any request is built, because such a value cannot be sent in the
`X-MBX-APIKEY` header. Credential values are never printed.

## Read-only inspection

`doctor` runs the complete read-only acceptance checklist: configuration,
credential presence, public connectivity, per-symbol exchange metadata and
ticker, server-time synchronization, account access, exact-decimal balance
parsing, configured quote-asset presence, and open orders. It never submits,
cancels, or mutates an order, and it exits non-zero if any check fails:

```powershell
cargo run --locked -p trading-engine-cli -- doctor --environment testnet config.toml
```

Account and order inspection need Testnet credentials. Public candles and
exchange-rule metadata do not:

```powershell
cargo run --locked -p trading-engine-cli -- account --environment testnet
cargo run --locked -p trading-engine-cli -- open-orders --environment testnet
cargo run --locked -p trading-engine-cli -- reconcile --environment testnet config.toml
cargo run --locked -p trading-engine-cli -- rules ETH/USDT --environment testnet
cargo run --locked -p trading-engine-cli -- candles ETH/USDT --interval 4h --environment testnet
```

`account` reports Testnet free and locked balances. `open-orders` reports current
exchange orders. `rules` prints public exchange metadata and filters. `candles`
only prints completed candles. When credentials are absent, `doctor` reports the
public checks as passing and skips the authenticated checks with an explicit
`[SKIP]` line.

`run` and `reconcile` take an account-wide lock derived from a non-secret
fingerprint of the API key, stored outside every state directory
(`%LOCALAPPDATA%\trading-engine-rs\account-locks` on Windows). A second process
using the same key fails closed even with a different `state_dir`. Different API
keys for the same Binance account and processes on different machines are not
coordinated. Read-only `account` and `open-orders` do not take the lock.

## Starting and controlling the engine

```powershell
cargo run --locked -p trading-engine-cli -- run --environment testnet config.toml
```

The engine fetches current Testnet ticker prices, completed candles, account
balances, and symbol filters. It reconciles persisted orders and positions
before entering its polling loop and reconciles pending exchange orders again
at the end of each polling cycle. Ambiguous submissions or fill/accounting
discrepancies halt new entries across symbols until reconciliation and explicit
`resume`; protective exits for tracked positions remain enabled. A failed cycle
(for example a transient network error) is logged and retried after `poll_s`
rather than terminating the process. Persisted state goes under `state_dir`; the
CSV journal goes under `log_dir`. `run`, `reconcile`, and `resume` acquire an
exclusive advisory lock (`state_dir/testnet.lock`) so a second writer fails
instead of racing on the same state; the lock is released automatically when
the process exits. Do not point two independently configured state directories
at the same exchange account and expect coordinated risk limits.

In another PowerShell window, control the running process using the same
configuration:

```powershell
cargo run --locked -p trading-engine-cli -- pause config.toml
cargo run --locked -p trading-engine-cli -- kill config.toml
cargo run --locked -p trading-engine-cli -- stop config.toml
cargo run --locked -p trading-engine-cli -- status config.toml
cargo run --locked -p trading-engine-cli -- snapshot config.toml
```

`snapshot` prints a read-only JSON view of persisted state for a future
frontend. It never contacts the exchange and never changes state, the journal,
or control markers; its schema is documented in
[`frontend-integration-contract.md`](frontend-integration-contract.md).

`pause` and `kill` prevent new entries; existing signal exits and stop-losses
remain active. Protective stops are evaluated by the running process and sent
as market orders; they are not resting exchange-side stop orders. Process or
network downtime can delay their execution. `stop` prevents new entries and
asks the loop to continue until tracked positions are closed, then return. It
does not force liquidation, and it can continue waiting if no protective exit
occurs. `resume` removes the
pause, kill and stop markers and clears the persisted halt, but refuses while
reconciliation findings remain. After correcting the Testnet account/order
mismatch, run the one-shot `reconcile` command, inspect `status`, then run
`resume`.

Stopping the process directly does not liquidate positions. On the next start
or one-shot `reconcile` command, the engine looks up persisted active or incompletely accounted orders by
client ID, checks open exchange orders, and compares tracked base quantities to
Testnet balances. A mismatch is recorded and local positions are retained. A
configured symbol with a non-zero base balance but no locally tracked position
is also recorded as an unexplained balance and halts new entries until the
operator reviews it. An untracked open exchange order or failed open-order
lookup halts new entries; protective exits for already tracked positions remain
available. Reconciliation findings appear in `status` and in the journal where
applicable.

## Safety and limitations

- The CLI requires `--environment testnet` for all commands that access the
  exchange. The REST base URL is compiled as the Spot Testnet URL.
- Authenticated commands synchronize a server-time offset before signing, which
  avoids `-1021` timestamp rejections after sleeps or host clock corrections.
  A failed synchronization is a warning, not a fatal error. Signed `GET`
  requests retry transient transport/5xx/rate-limit failures a bounded number
  of times and resynchronize once on `-1021`. Signed `POST` order requests are
  never retried automatically. Transport failures, 5xx responses, and Binance
  `-1000`, `-1001`, `-1006`, or `-1007` responses are treated as unknown
  outcomes and reconciled by client order ID; `-2010` and `-2015` are clean
  rejections.
- Authentication, timestamp, and rate-limit failures include operator guidance
  in `doctor` and other command errors. Credential values are never printed.
- Strategies and long-only spot risk calculations reuse existing workspace
  crates; this integration does not enable shorting, margin, leverage, or
  futures.
- Exact symbol quantity filters are checked before order submission.
- Protective sell quantities are floored to the market quantity step. If the
  remaining tracked amount is below the exchange step or minimum notional, the
  CLI reports a blocked protective exit and retains the position; it does not
  invent a liquidation or dust-conversion policy. A graceful `stop` will keep
  waiting while such tracked dust remains.
- Ambiguous order submissions are reconciled by deterministic client ID and
  are not automatically resubmitted.
- State-file updates are atomic and fill accounting plus fill IDs are saved in
  one state update. Journal rows are committed through a durable state outbox
  and replayed idempotently on restart, so a crash between the state save and
  the CSV append does not permanently lose or duplicate the row. A corrupt or
  unreadable journal still fails closed at startup rather than guessing.
- Both HTTP clients reject non-Testnet base URLs and refuse redirects. An
  authenticated request cannot be forwarded to another host with its API-key
  header.
- Fees paid in a third asset are recorded but are not converted into quote
  accounting. The integration has mocked tests but has not been certified by a
  credentialed Testnet order run.
- `run` is an unattended loop while its process remains active. The CLI does
  not install itself as a Windows service or provide process supervision.
- The security review and its residual risks are in
  `docs/security-audit.md`; backtest throughput measurements are in
  `docs/performance.md`.
