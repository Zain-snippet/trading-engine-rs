# trading-engine-rs

A modular Rust migration of the long-only Binance Spot research and paper-trading bot at `mafzalkalwardev/binance-trading-bot`. The original Python repository is a read-only behavioral reference.

## Current implementation

The workspace contains the research libraries plus a separate Binance Spot Testnet integration and CLI:

- `trading-engine-core`: validated candles, UTC timestamps, symbols, money, long-only signals and positions, fills, and market-order intents.
- `trading-engine-config`: strict TOML configuration and validation, including the original ETH/USDT and BTC/USDT defaults.
- `trading-engine-indicators`: EMA, RSI, true range, pandas-compatible ATR, and shifted Donchian channels.
- `trading-engine-strategies`: long-only Donchian breakout, EMA crossover, and RSI mean-reversion signals.
- `trading-engine-risk`: paper and backtest sizing helpers, equity calculation, initial stops, and daily loss/kill/pause entry gates.
- `trading-engine-persistence`: JSON state, CSV journal, durable outbox, and single-writer state/account locks.
- `trading-engine-sim`: deterministic single-process simulated orchestration using caller-supplied completed candles and ticker prices.
- `trading-engine-backtest`: single-symbol historical simulation with next-candle-open execution and performance metrics.
- `trading-engine-binance`: public market data and authenticated Binance Spot Testnet API, exact symbol filter validation, and recoverable order lifecycle types.
- `trading-engine-live`: Testnet-only orchestration, durable order intents, exchange reconciliation, fills, position updates, and protective exits.
- `trading-engine-cli`: local CLI for configuration checks, Testnet inspection, engine controls, and the Testnet loop.

The deterministic ETH 4-hour fixture is in `fixtures/`. Unit and fixture tests cover the implemented library behavior. CI is configured to run formatting, Clippy, and Cargo tests.

## Operating model and limitations

Binance execution is restricted to Spot Testnet by a fixed API host and an explicit `--environment testnet` argument. The CLI supports long-only spot market orders; there is no production endpoint, futures, leverage, or shorting. A state-directory lock prevents two writers from using the same paths, and an account-wide lock keyed by a non-secret fingerprint of the API key prevents two `run`/`reconcile` processes with different state directories from trading the same Testnet key on one machine and user profile. The account lock does not coordinate different API keys for the same Binance account or processes on different machines. API credentials are read from `BINANCE_TESTNET_API_KEY` and `BINANCE_TESTNET_API_SECRET`; set them in the process environment and never put credentials in source control. The application does not auto-load `.env` files.

The simulator evaluates each symbol's strategy on completed candle history and fills at the ticker price supplied for that step. It persists positions, balances, closed trades, and last-processed candle IDs, and writes deterministic journal timestamps from candle time. Pause and kill gates block new entries; they do not stop this engine or suppress a position's signal exit or stop-loss. Emergency process shutdown is an operator action and does not liquidate positions. On restart, the persisted last candle prevents replaying the same entry.

The backtester operates on one symbol per run, matching the Python backtest API; callers run symbols independently. It uses close-generated signals, next-open orders, adverse slippage, per-fill fees, intrabar stop checks, and final-close liquidation. Metrics require initial capital explicitly so returns are not silently measured against the Python helper's hard-coded default. The reference `metrics()` helper defaults to 10,000; callers that omit `initial=cfg.initial` get incorrect total return/CAGR and synthetic daily Sharpe when using another starting balance. The reference runner passes the custom initial balance for its primary grid but not consistently in all evaluation paths.

The Testnet loop writes order intent before submission and uses deterministic client IDs to reconcile uncertain submissions after restart. It does not blindly retry an ambiguous POST; transport failures, 5xx responses, and Binance `-1000/-1001/-1006/-1007` responses are all treated as unknown outcomes and reconciled by client ID. Exchange fills and position changes are saved together, and journal rows are committed through a durable state outbox that is replayed idempotently after a crash. A zero-length journal is repaired with a synced header, and a non-empty journal whose header is missing or does not match the documented columns fails closed instead of being parsed as data. Startup compares local tracked base quantities with exchange balances and records discrepancies without silently replacing local positions. A configured symbol with a non-zero base balance but no tracked position is treated as an unexplained balance, reported, and halts new entries. Fees paid in an asset other than the traded base or quote asset are recorded but not included in quote-denominated position accounting. The adapter does not provide a futures or production mode.

`pause` blocks new entries but keeps protective exits active. `kill` also blocks entries and persists the halted risk state; `resume` clears control markers and the persisted halt after reconciliation issues are resolved. `stop` requests a graceful drain: no new entries, continue protective exits, keep reconciling orders, then stop only after tracked positions and exchange orders are settled. These controls change engine behavior; they do not terminate or supervise the OS process. Closing the process directly leaves positions on Testnet and requires reconciliation on restart.

See [`docs/binance-testnet-setup.md`](docs/binance-testnet-setup.md) for Windows setup and command examples. A starter configuration is provided in [`config.example.toml`](config.example.toml). Exchange commands require `--environment testnet`: `account`, `open-orders`, `reconcile`, `rules SYMBOL`, `candles SYMBOL`, and `run`. `run` can submit Spot Testnet market orders when strategy and risk conditions pass. The default config uses ETH/USDT and BTC/USDT, a 4-hour interval, and `state/` and `logs/` paths. Local controls are `status|pause|kill|stop|resume`. `snapshot` prints a read-only JSON view of local state for a future frontend; it never contacts the exchange, and its fields and versioning rules are defined in [`docs/frontend-integration-contract.md`](docs/frontend-integration-contract.md).

## Behavioral parity constraints

- Timestamps are UTC milliseconds since Unix epoch. Naive fixture timestamps are interpreted as UTC.
- `f64` is retained for parity with Python/pandas calculations.
- Donchian channels exclude the current candle through shifted rolling extrema.
- ATR preserves pandas `ewm(alpha=1/n, adjust=False, min_periods=n)` initialization, not an SMA-seeded Wilder initialization.
- Historical backtest fills use the next candle open with modeled adverse slippage and fees. Paper trading fills use the current public ticker price after candle close. These models are implemented separately in `backtest` and `sim`.
- Existing strategy parameters, risk calculations, timestamp handling, and state formats should not change without parity tests.

Expanded Python/Rust validation scope, exact tested configurations, dataset provenance, tolerances, and known limitations are documented in [`validation/parity/README.md`](validation/parity/README.md). Demonstrated parity is limited to those listed long-only spot backtest configurations and datasets; it is not a blanket claim for every strategy, configuration, or market. The original Python checkout remains read-only.

## Workspace

```text
crates/
  core/          domain types
  config/        typed configuration
  indicators/    technical indicators
  strategies/    long-only strategy signals
  risk/          sizing and entry risk gates
  persistence/   state, journal, redaction
  sim/           deterministic ticker-price simulation orchestration
  backtest/      next-candle-open historical backtester and metrics
  binance/       Spot Testnet API and filter validation
  live/          Testnet execution orchestration and recovery
  cli/           local operator CLI
validation/parity/  Python reference comparison and fixture provenance tools
fixtures/        frozen parity data
```

## Development checks

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets
```

GitHub Actions runs the same checks on pushes to `main` and pull requests.

## Frontend

The UI is a React + Tailwind + Vite dashboard consuming the Rust engine snapshot API:

```bash
cd frontend
npm ci
npm run dev      # http://localhost:5173 (proxies /api and /ws to the server)
npm run build    # Production build in /dist
```

Pages:

- `/` — public landing page with a live engine card and FAQ
- `/docs` — quickstart, environment variables, auth model and API reference
- `/about` — architecture, principles and the workspace layout
- `/dashboard` — posture, PnL, open risk, working orders and quick controls
- `/terminal` — order book, manual market order, control markers, closed trades
- `/telemetry` — server facts, control flags and observed stream events
- `/strategy-lab` — outcome statistics and an equity curve from the journal
- `/portfolio` — positions, fills, orders and reconciliation tabs
- `/settings` — display name, theme, protection warnings, compact tables, motion

The dashboard reads `/snapshot.json` (HTTP polling) and `/ws` (live stream) and
falls back between them; the header badge reports `live`, `polling` or
`offline`. Pages never invent data: with no closed trades the win-rate donut,
equity curve and trade history render explicit empty states, and a
monitoring-only server answers order routes with `503` rather than a fake fill.

Preferences (display name, protection warnings, compact tables, reduce motion)
are persisted per identity by the API in `<STATE_DIR>/ui-settings.json`. The
light/dark theme is a client-side preference stored in `localStorage`; the
toggle sits at the top left of every shell and animates the switch.

Both palettes are tokenised so the same component classes stay legible on dark
and paper backgrounds. Every page scores 100 on Lighthouse accessibility,
best-practices and SEO in either theme: the palette floor is a 5:1 contrast
ratio for muted text, accents swap to a darker hue on paper, semantic status
colours are theme-aware, and interactive controls expose names that include
their visible text. A `Ctrl`/`Cmd` + `K` palette jumps between pages and runs
the actions the UI already exposes, and a skip link reaches the main landmark
from the keyboard.

### Hosting the built dashboard

The API server serves the built SPA itself when the dist directory exists:

```bash
cd frontend && npm ci && npm run build && cd ..
cargo run --release -p trading-engine-cli -- serve config.toml --port 8080
# http://127.0.0.1:8080/ — SPA shell for deep links such as /settings
```

Resolution order: `FRONTEND_DIST` if set, otherwise `frontend/dist` when it
exists. Unknown `/api/*` routes stay JSON `404`s instead of returning HTML, and
`FRONTEND_BASE_URL` overrides the base used for post-login redirects when the
dashboard is served from a different public origin than the callback.

### Docker

```bash
docker build -t trading-engine .
docker run --rm -p 8080:8080 \
  -v "$PWD/state:/app/state" \
  -e ENGINE_API_TOKEN="$(openssl rand -hex 32)" \
  trading-engine
```

The image builds the frontend, compiles the release binary, and sets
`FRONTEND_DIST=/app/frontend/dist`. Persist `/app/state` (positions, journal,
UI settings, generated token) and put TLS in front with a reverse proxy. The
browser deliberately does not hold the command bearer token, so inject it at the
proxy (or use the Vite dev proxy locally) if operators should press the control
buttons from a hosted deployment.

The header has an animated light/dark theme toggle on the top left; the choice
is stored in `localStorage` and defaults to the dark obsidian palette.

### Authentication (optional)

The dashboard supports OAuth2 sign-in with **Google** and **Binance**. A
provider is only offered when configured; with no provider configured the
dashboard stays usable in local operator mode. Sign-in is an identity gate for
the UI only — engine control/order routes still require the server-side
`ENGINE_API_TOKEN` bearer token.

```powershell
$env:GOOGLE_OAUTH_CLIENT_ID = "<google-client-id>"
$env:GOOGLE_OAUTH_CLIENT_SECRET = "<google-client-secret>"
$env:BINANCE_OAUTH_CLIENT_ID = "<binance-client-id>"
$env:BINANCE_OAUTH_CLIENT_SECRET = "<binance-client-secret>"
# Optional; depends on your Binance Login partnership program.
$env:BINANCE_OAUTH_USERINFO_URL = "https://<binance-userinfo-endpoint>"
# Defaults to http://127.0.0.1:<port>; also used to build the callback URIs.
$env:OAUTH_REDIRECT_BASE = "http://127.0.0.1:8080"
```

Register these redirect URIs with the providers:

- Google: `http://127.0.0.1:8080/api/auth/google/callback`
- Binance: `http://127.0.0.1:8080/api/auth/binance/callback`

Relevant routes:

- `GET /api/auth/providers` — lists providers and whether each is configured.
- `GET /api/auth/:provider/start` — begins the authorization-code flow.
- `GET /api/auth/:provider/callback` — exchanges the code and sends the SPA a
  session token in the URL fragment (`/auth/callback#token=…`).
- `GET /api/auth/me` — resolves `Authorization: Bearer <session>` to a profile.
- `POST /api/auth/logout` — invalidates the session.

Acceptance, security, and performance evidence is recorded in
[`docs/acceptance-audit.md`](docs/acceptance-audit.md),
[`docs/security-audit.md`](docs/security-audit.md), and
[`docs/performance.md`](docs/performance.md). The read-only frontend contract is
[`docs/frontend-integration-contract.md`](docs/frontend-integration-contract.md).
