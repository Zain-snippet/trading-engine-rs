# Trading Engine (Rust)

A long-only Binance Spot **testnet** trading engine written in Rust, with a React
operator dashboard that reports what the engine is actually doing. Signals come
from deterministic rules, every order passes a pre-trade risk gate, and every
decision is recorded in an append-only journal before and after it reaches the
exchange.

The strategy logic was migrated from a Python research bot, which remains a
read-only behavioural reference. Parity with that reference is tested against
frozen fixtures rather than assumed.

- Live dashboard (static, no API): https://zain-snippet.github.io/trading-engine-rs/
- Testnet setup guide: [`docs/binance-testnet-setup.md`](docs/binance-testnet-setup.md)

![TradingEngine dashboard showing +$198.23 realized across 15 closed trades, no working orders and one open ETH/USDT position with $101.98 at risk](docs/marketing/dashboard.png)

*Dashboard captured from the bundled simulator replaying frozen Binance 4h
candles. A simulated paper session: no real orders, no real money.*

## The problem

Retail trading bots usually fail in three ways.

**Local state drifts from the exchange.** A timed-out HTTP POST is not a
rejection, but most bots treat it as one and either retry (a second fill) or give
up (a position nobody is tracking). Restarts lose the fact that an order was in
flight, and the bot keeps trading against a balance that no longer exists.

**Results cannot be reproduced.** The same candle history produces different
signals after a refactor because an indicator was seeded differently, a timestamp
was interpreted as local time, or a fill was modelled at close instead of the
next open. Without frozen fixtures, "it backtests well" is a memory, not a test.

**The dashboard is decorative.** Panels show a win rate, an equity curve or a
"RUNNING" badge that nothing in the engine actually produced. That is the worst
failure mode of all: it hides the first two.

## What this project solves

- **No ambiguous orders.** Each order is written as a durable intent with a
  deterministic client ID before submission. Transport errors, 5xx responses and
  Binance `-1000/-1001/-1006/-1007` are treated as *unknown*, never as failures,
  and are reconciled by client ID after a restart. An ambiguous POST is never
  blindly retried.
- **One writer, one source of truth.** A state-directory lock stops two processes
  from writing the same state, and an account fingerprint lock stops two
  processes with different state directories from trading the same testnet key
  on one machine. Journal rows are committed through a durable outbox and
  replayed idempotently; a journal with a missing or mismatched header fails
  closed instead of being parsed as data.
- **Risk is checked before execution.** Position sizing, the daily loss cap, the
  capital cap, and pause/kill state all run before an order can be created.
  Pause blocks new entries but keeps protective exits alive. `kill` also persists
  the halted risk state.
- **The same rules everywhere.** Simulated, backtested and testnet runs share the
  core types, indicators, strategies and risk gates. Python-derived details are
  pinned by tests: UTC epoch milliseconds, shifted Donchian channels, pandas
  `ewm(alpha=1/n, adjust=False, min_periods=n)` ATR, next-open backtest fills
  with adverse slippage and fees.
- **An honest UI.** The dashboard renders the engine snapshot. With no closed
  trades it shows empty states, not sample profits; a monitoring-only server
  answers order routes with `503` instead of fabricating a fill; transport
  problems are labelled `offline` rather than hidden behind a green dot.

## The core idea

The engine is a state machine fed by completed candles:

```text
candle close -> indicators -> strategy signal -> risk gate -> order intent
             -> exchange -> fill -> position + journal
```

Everything that can be replayed is a pure function of candle history and
configuration. Everything that touches the network is explicit, durable and
reconciled. Three rules follow from that:

1. **Decide, record, then act.** Never infer state from a response you did not
   receive.
2. **One fact, one owner.** State, journal and exchange balances have dedicated
   owners; the dashboard only renders the snapshot it is given.
3. **Refusal is a result.** "No trade" and "paused" are reported as clearly as a
   fill.

## Stack and why

| Layer | Choice | Why here |
| --- | --- | --- |
| Engine | Rust (edition 2021) | Deterministic execution without a GC pause, exhaustive error handling, and a single static binary to deploy. `f64` is retained deliberately for parity with the Python/pandas reference. |
| API | `axum` + `tokio` | One process serves the JSON snapshot, the WebSocket stream, the operator routes and the built SPA, so there is no second service to keep in sync. |
| Config | TOML + `serde` | Strict, typed and validated at startup; no half-parsed environment soup. |
| State | JSON state + CSV journal | Inspectable and diffable without a database to operate. The journal stays append-only and human-readable. |
| UI | React 18 + TypeScript + Vite + Tailwind | The snapshot contract is typed end to end, builds are measured in seconds, and theme tokens keep one component set legible on dark and paper backgrounds. |
| CI/CD | GitHub Actions | `fmt`, `clippy`, tests, frontend typecheck/lint/build and a static Pages deploy run on every push to `main`. |

There is no ML dependency. Signals stay explainable, testable and cheap to
backtest; the interesting engineering is correctness under failure, not model
fitting.

## How to run

### Prerequisites

- Rust stable (`rustup`) and Cargo
- Node.js 20 and npm (only for the dashboard)
- Binance Spot **testnet** API credentials (only for `run` / exchange commands)
- Docker (optional)

### 1. Configure

```bash
cp config.example.toml config.toml
```

The example trades ETH/USDT and BTC/USDT on 4-hour candles with 1% risk per
trade, a 3% daily loss cap and a 10,000 USDT capital cap. `state_dir` and
`log_dir` decide where state, the journal, locks and preferences live.

Validate the file before anything else:

```bash
cargo run -p trading-engine-cli -- validate-config config.toml
```

### 2. Run against the testnet

Credentials are read from the process environment. The application does **not**
auto-load `.env` files, and credentials must never be committed.

```powershell
# PowerShell
$env:BINANCE_TESTNET_API_KEY = "<key>"
$env:BINANCE_TESTNET_API_SECRET = "<secret>"
cargo run --release -p trading-engine-cli -- run --environment testnet config.toml
```

```bash
# bash
export BINANCE_TESTNET_API_KEY="<key>"
export BINANCE_TESTNET_API_SECRET="<secret>"
cargo run --release -p trading-engine-cli -- run --environment testnet config.toml
```

`--environment testnet` is mandatory for every exchange command. Without it the
CLI refuses to start. Useful read-only commands: `account`, `open-orders`,
`reconcile`, `rules SYMBOL`, `candles SYMBOL`. Local controls:
`status`, `pause`, `kill`, `resume`, `stop`.

### 3. Build and serve the dashboard

```bash
cd frontend
npm ci
npm run build
cd ..
cargo run --release -p trading-engine-cli -- serve config.toml --port 8080
# http://127.0.0.1:8080/ — SPA shell for deep links such as /settings
```

`serve` resolves the build from `FRONTEND_DIST` when set, otherwise
`frontend/dist`. Unknown `/api/*` routes stay JSON `404`s instead of returning
HTML. A generated command token is written to `<state_dir>/.engine-api-token`;
set `ENGINE_API_TOKEN` to supply your own. The browser never holds that token, so
control buttons work through the Vite dev proxy or a reverse proxy that injects
it.

For frontend development, the Vite server proxies `/api`, `/snapshot.json` and
`/ws` to `127.0.0.1:8080`:

```bash
cd frontend
npm ci
npm run dev      # http://localhost:5173
```

### 4. Docker

```bash
docker build -t trading-engine .
docker run --rm -p 8080:8080 \
  -v "$PWD/state:/app/state" \
  -e ENGINE_API_TOKEN="$(openssl rand -hex 32)" \
  trading-engine
```

The image builds the frontend, compiles the release binary and sets
`FRONTEND_DIST=/app/frontend/dist`. Persist `/app/state` and terminate TLS at a
reverse proxy.

### 5. Static preview

The dashboard also deploys as a static GitHub Pages site:

https://zain-snippet.github.io/trading-engine-rs/

Pages hosts the UI only — there is no engine behind it. Public pages render
normally; console pages report the missing API as an offline transport instead
of inventing data. The deploy workflow is
[`.github/workflows/pages.yml`](.github/workflows/pages.yml); the site is built
with `PUBLIC_BASE=/trading-engine-rs/` so assets and routes resolve under the
project sub-path, and `dist/404.html` is the SPA shell for deep links.

### Checks

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets

cd frontend
npm run typecheck
npm run lint
npm run build
```

## What it deliberately does not do

- **Spot testnet only.** The API host is fixed and the adapter has no production,
  futures, leverage or shorting mode.
- **No liquidation on pause, kill or process exit.** Those are operator controls,
  not a stop-loss; positions stay on the exchange and require reconciliation.
- **No fabricated performance.** Demonstrations and screenshots use the engine's
  own simulated or testnet state, and are labelled as such.
- **No coordinated multi-machine safety.** The locks protect one machine and one
  user profile; they are not a distributed lock. Fees paid in a third asset are
  recorded but not included in quote-denominated position accounting.

## Documentation

- [`docs/binance-testnet-setup.md`](docs/binance-testnet-setup.md) — Windows
  setup, credentials and command examples
- [`docs/binance-testnet-architecture.md`](docs/binance-testnet-architecture.md)
  — order lifecycle, recovery and reconciliation design
- [`docs/frontend-integration-contract.md`](docs/frontend-integration-contract.md)
  — snapshot fields, transport and `schema_version` rules
- [`validation/parity/README.md`](validation/parity/README.md) — tested
  Python/Rust parity scope, fixtures and known limitations
- [`docs/acceptance-audit.md`](docs/acceptance-audit.md),
  [`docs/security-audit.md`](docs/security-audit.md),
  [`docs/performance.md`](docs/performance.md) — acceptance, security and
  performance evidence

## Workspace

```text
crates/
  core/          domain types, validated candles, signals, positions, fills
  config/        typed TOML configuration and validation
  indicators/    EMA, RSI, true range, pandas-compatible ATR, Donchian channels
  strategies/    long-only breakout, EMA crossover and mean-reversion signals
  risk/          sizing, equity, stops and daily loss/kill/pause gates
  persistence/   JSON state, CSV journal, outbox, state and account locks
  sim/           deterministic ticker-price simulation
  backtest/      next-candle-open backtester and metrics
  binance/       public market data and authenticated Spot Testnet API
  live/          testnet orchestration, recovery and reconciliation
  control/       operator control markers shared by CLI and server
  server/        HTTP/WebSocket API and static dashboard hosting
  cli/           local operator CLI
frontend/        React + TypeScript + Tailwind dashboard
fixtures/        frozen parity data
validation/parity/  Python reference comparison and fixture provenance
```

## Licence

MIT — see [`LICENSE`](LICENSE). Not financial advice; use the testnet.
