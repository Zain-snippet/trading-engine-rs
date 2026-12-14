# Frontend integration contract (read-only, schema version 1)

Date: 2026-12-12
Status: implemented and locally verified; the frontend itself is intentionally
deferred.

This document defines how a user interface may read this engine without coupling
to private Rust types. The read paths are monitoring only. Command endpoints
(mutating routes) are authenticated and route through the engine's real control
and execution mechanisms; they are documented separately below and are never
stubs that fabricate success.

## Boundaries

- The engine embeds an HTTP/WebSocket API server (`trading-engine serve`,
  `crates/server`). It binds **loopback (`127.0.0.1`) by default** so it is never
  reachable from the LAN unless an operator explicitly sets `--host` /
  `SERVER_HOST`.
- Monitoring is read-only: `GET /api/health`, `GET /api/snapshot`,
  `GET /snapshot.json`, and the `/ws` WebSocket stream never mutate state, the
  journal, or control markers.
- Every **mutating** route (`POST`/`DELETE` on orders and control) requires a
  bearer token in `Authorization: Bearer <ENGINE_API_TOKEN>`. When
  `ENGINE_API_TOKEN` is unset the server generates a random token and writes it to
  `<state_dir>/.engine-api-token` (git-ignored). Requests without a valid token
  are rejected with `401`; a server with no configured token rejects commands
  with `503`.
- CORS is an explicit allow-list (`ALLOWED_ORIGINS`, default the local Vite dev
  origins `http://127.0.0.1:5173` and `http://localhost:5173`). The wildcard `*`
  is never used, so an unrelated web page cannot read API responses.
- The snapshot command never contacts Binance. It reads only local state.
- Binance access is still restricted to Spot Testnet by a fixed host and an
  explicit `--environment testnet` flag on exchange-facing commands.
- Credentials are never exposed. The snapshot contains no API key, secret,
  signature, or authorization header, and the engine never prints them.
- Paths in the snapshot are local filesystem paths. Treat them as
  machine-specific and do not render them to untrusted users without review.

## Primary data source: `snapshot`

```bash
trading-engine snapshot [config.toml]
```

- Writes **one JSON object** to stdout and exits `0` on success.
- Requires no `--environment` flag and performs no exchange request.
- Reads the atomically replaced `testnet-state.json`; a reader cannot observe a
  partially written state file.
- Fails with a non-zero exit code and a diagnostic on stderr if the config is
  invalid, the state file is unreadable, or the state JSON is corrupt. A corrupt
  state file is reported, never silently reset.
- Output is deterministic in ordering: `positions` are sorted by symbol and
  `exchange.orders` by `client_order_id`. Other arrays preserve their stored
  order. Consumers must not depend on object key order.

### Top-level fields

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | Contract version. Currently `1`. |
| `environment` | string | Always `"spot_testnet"`. |
| `generated_at` | string | RFC 3339 UTC time the snapshot was produced. |
| `config_path` | string | Config file used for this snapshot. |
| `state_path` | string | State file read by the engine. |
| `journal_path` | string | CSV journal the engine appends to. |
| `halted` | boolean | Persisted halt flag. `true` blocks new entries. |
| `controls` | object | Presence of local control markers (see below). |
| `risk` | object | Persisted daily risk bookkeeping (see below). |
| `positions` | array | Open long positions, sorted by symbol. |
| `closed_trades` | object | Aggregate realized results. |
| `exchange` | object | Durable exchange order metadata and reconciliation state. |
| `server` | object | **HTTP API snapshots only.** Server uptime and the engine's real protective mode (see below). The CLI `snapshot` command omits this block. |

### `server` (HTTP API snapshots only)

| Field | Type | Meaning |
| --- | --- | --- |
| `uptime_ms` | integer | Milliseconds since the API server process started. |
| `protective_mode` | string | The engine's **actual** protection posture, never a hardcoded label (see below). |
| `monitoring_source` | string | `active_engine` when a trading-loop process holds the state lock, otherwise `persisted_snapshot`. |
| `lifecycle` | string | Derived state: `killed` > `stopping` > `paused` > `halted` > `active` > `idle`. |

`protective_mode` values:

- `ExchangeNative` — a live exchange-native stop/OCO order is resting, so a
  position stays protected even if this process dies. The only reassuring value.
- `ProcessPolled` — open positions are protected by the running engine process
  polling prices and submitting market exits.
- `ProcessPolledUnattendedUnsafe` — open positions rely on process polling but no
  engine process currently holds the state lock. The UI must surface this as
  unsafe, because a stop will not execute until a process restarts.
- `NoOpenPositions` — nothing to protect (no open positions and no resting stop
  orders).
- `Unknown` — state could not be read, so the posture is unknown.

### `controls`

| Field | Type | Meaning |
| --- | --- | --- |
| `paused` | boolean | `PAUSE` marker exists; new entries blocked, protective exits active. |
| `killed` | boolean | `KILL` marker exists; entries blocked and halt persisted. |
| `stop_requested` | boolean | `STOP` marker exists; graceful drain requested. |

A marker file's contents are informational only. Presence is the signal.
Control markers are created by `pause|kill|stop` and cleared by `resume`.

### `risk`

Mirrors the persisted `DailyRiskState`:

| Field | Type | Meaning |
| --- | --- | --- |
| `day` | string or null | Current UTC day, `YYYY-MM-DD`. |
| `day_start_equity` | number or null | Equity recorded at the start of `day`. |
| `paused_day` | string or null | Day on which the daily loss cap paused entries. |

`risk` is bookkeeping, not a live equity quote. The frontend must not present it
as a current balance.

### `positions[]`

| Field | Type | Meaning |
| --- | --- | --- |
| `symbol` | string | Configured symbol, e.g. `ETH/USDT`. |
| `quantity` | number | Open base-asset quantity after fills and commissions. |
| `entry_price` | number | Average entry price in the quote asset. |
| `stop_price` | number | Initial stop used for risk sizing. |
| `atr` | number | ATR at entry. |
| `entry_time` | string | RFC 3339 UTC entry timestamp. |
| `risk_quote` | number | Quote amount at risk for the open quantity. |
| `client_order_id` | string | Entry client order ID; empty when unknown. |
| `exchange_order_id` | string | Entry exchange order ID; empty when unknown. |

Values are `f64` (via JSON numbers) for Python/pandas parity. A position whose
quantity cannot satisfy exchange filters is intentionally retained and reported;
the frontend must not imply it was liquidated.

### `closed_trades`

| Field | Type | Meaning |
| --- | --- | --- |
| `count` | integer | Number of closed trade records. |
| `realized_pnl` | number | Sum of `pnl` across closed trades, quote asset. |
| `wins` | integer | Closed trades with `pnl > 0`. |
| `losses` | integer | Closed trades with `pnl <= 0` (break-even counts as a loss here). |

These are aggregates over persisted records, not a statement of account equity.
Fees paid in a third asset (for example BNB) are recorded in the journal but are
not part of quote-denominated position accounting; see `README.md`.

### `exchange`

| Field | Type | Meaning |
| --- | --- | --- |
| `orders` | array | Durable order intents/orders, sorted by `client_order_id`. |
| `discrepancies` | array | Latest exchange/local quantity mismatches. |
| `untracked_open_orders` | array of strings | Exchange open orders with no active local intent. |

`orders[]`:

| Field | Type | Meaning |
| --- | --- | --- |
| `client_order_id` | string | Deterministic client ID used for reconciliation. |
| `symbol` | string | Symbol. |
| `side` | string | `BUY` or `SELL` as the exchange records it. |
| `status` | string | One of `prepared`, `submitting`, `unknown`, `new`, `partially_filled`, `filled`, `canceled`, `rejected`, `expired`, `expired_in_match`. |
| `requested_quantity` | string | Exact requested base quantity (decimal text). |
| `executed_quantity` | string | Exact executed base quantity (decimal text). |
| `cumulative_quote_quantity` | string | Exact executed quote amount (decimal text). |
| `signal_candle` | string or null | Candle open time in epoch milliseconds that produced the signal. |
| `reason` | string or null | `entry`, `signal`, or `stop`. |
| `discrepancy` | string or null | Human-readable reconciliation problem for this order. |

Quantities are kept as strings to preserve exact exchange precision; parse them
with a decimal type, not binary floating point, when comparing to filters.
`prepared`, `submitting`, and `unknown` mean the outcome is unresolved; the
engine blocks new entries until reconciliation resolves them.

`discrepancies[]`:

| Field | Type | Meaning |
| --- | --- | --- |
| `symbol` | string | Symbol. |
| `local_quantity` | string | Locally tracked base quantity (decimal text). |
| `exchange_quantity` | string | Exchange-reported base quantity (decimal text). |
| `reason` | string | Short machine-readable cause. |
| `observed_at_ms` | integer | Observation time in epoch milliseconds. |

`untracked_open_orders` lists exchange order IDs the engine did not create or
cannot map to an intent. A non-empty list is an operator warning and halts new
entries.

## Control endpoints (authenticated)

All control routes are `POST`, require the bearer token, and call the exact same
`trading_engine_control` primitives the CLI `pause|resume|stop|kill` commands
use. An API control call and the matching CLI command produce identical marker
files (`PAUSE`, `KILL`, `STOP`) and the same persisted `halted` transition.

| Route | CLI equivalent | Effect |
| --- | --- | --- |
| `POST /api/control/pause` | `pause` | Create the `PAUSE` marker; block new entries, keep protective exits. |
| `POST /api/control/resume` | `resume` | Clear every marker and the persisted halt flag. Refused with `409` while reconciliation issues remain. |
| `POST /api/control/start` | `resume` | Alias for `resume`; the engine has no separate "start" primitive. |
| `POST /api/control/stop` | `stop` | Create the `STOP` marker; graceful drain that keeps protective exits running. |
| `POST /api/control/kill` | `kill` | Create the `KILL` marker; block entries and persist the halt. |

A successful response reports the resulting markers and `halted`:

```json
{
  "command": "pause",
  "state_dir": "state",
  "controls": { "paused": true, "killed": false, "stop_requested": false },
  "halted": false
}
```

## Secondary data source: CSV journal

The journal is append-only history, not a source of truth for current state.

- Path: `journal_path` from the snapshot (default `logs/testnet-journal.csv`).
- Header, in exact order:

```text
ts_utc,event,symbol,side,qty,price,ref_price,stop,equity,pnl,r_multiple,order_id,client_id,details
```

- `event` values written by the engine include `fill` and `reconcile`.
- A non-empty journal whose header is missing or differs fails closed at engine
  startup; the engine will not reinterpret rows as data. A zero-length journal is
  repaired with a synced header.
- Journal rows are staged in the state outbox before the state save, then
  appended and acknowledged. A crash cannot lose or duplicate a committed row.
  A reader may therefore observe a state that is ahead of the journal until the
  outbox drains; use `snapshot` for current state and the journal for history.

## Versioning

- `schema_version` is an integer that changes when a field is removed, renamed,
  retyped, or changes meaning. Additive fields do not require a version bump;
  readers must ignore unknown fields.
- Consumers must handle `null` explicitly for every field documented as
  nullable, and must treat unknown `status`/`event` strings as opaque labels.
- This contract covers only local reads. It does not promise stable CLI help
  text, log line formats, error message wording, or state-file internals.

## Intentionally excluded

- No unauthenticated mutation. Order and control routes require the bearer token
  and route through the engine's real control/execution primitives; they never
  return a fabricated success.
- No production, futures, margin, leverage, borrowing, or short exposure.
- No cross-machine coordination. Locks are local advisory locks only.
- No exchange-native stop orders are placed by the engine; protective exits are
  process-polled market orders while the process runs (reported as
  `ProcessPolled`, or `ProcessPolledUnattendedUnsafe` when no process is running).
- No serving of balances fetched live from Binance. An authenticated live view
  would require a separately reviewed, read-only design.
