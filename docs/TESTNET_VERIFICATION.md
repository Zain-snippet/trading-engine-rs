# Testnet Verification

## Prerequisites

- Rust toolchain (`cargo`, `rustc`)
- Binance Spot Testnet API credentials (`BINANCE_TESTNET_API_KEY`, `BINANCE_TESTNET_API_SECRET`)
- Local config file (`config.toml`) with state and log directories

## Quick Start

```powershell
Copy-Item config.example.toml config.toml
$env:BINANCE_TESTNET_API_KEY = "<your-key>"
$env:BINANCE_TESTNET_API_SECRET = "<your-secret>"
cargo run --locked -p trading-engine-cli -- validate-config config.toml
```

## Acceptance Checklist

### 1. Doctor (read-only acceptance)

```powershell
cargo run --locked -p trading-engine-cli -- doctor --environment testnet config.toml
```

This runs the full read-only acceptance checklist:
- Configuration validity
- Credential presence
- Public connectivity to Binance Spot Testnet
- Per-symbol exchange metadata and ticker
- Server-time synchronization
- Account access and balances
- Exact-decimal balance parsing
- Configured quote-asset presence
- Open orders

### 2. Account and Order Inspection

```powershell
cargo run --locked -p trading-engine-cli -- account --environment testnet
cargo run --locked -p trading-engine-cli -- open-orders --environment testnet
cargo run --locked -p trading-engine-cli -- reconcile --environment testnet config.toml
cargo run --locked -p trading-engine-cli -- rules ETH/USDT --environment testnet
cargo run --locked -p trading-engine-cli -- candles ETH/USDT --interval 4h --environment testnet
```

### 3. Engine Control

```powershell
cargo run --locked -p trading-engine-cli -- run --environment testnet config.toml
```

Start the API server in another window:

```powershell
cargo run --locked -p trading-engine-cli -- serve config.toml
```

Control the running engine:

```powershell
cargo run --locked -p trading-engine-cli -- pause config.toml
cargo run --locked -p trading-engine-cli -- resume config.toml
cargo run --locked -p trading-engine-cli -- stop config.toml
cargo run --locked -p trading-engine-cli -- kill config.toml
cargo run --locked -p trading-engine-cli -- status config.toml
cargo run --locked -p trading-engine-cli -- snapshot config.toml
```

### 4. WebSocket / Control Integration

The API server supports WebSocket connections at `ws://127.0.0.1:8080/ws`. The server sends an initial snapshot followed by broadcast updates every 5 seconds. The control endpoints require bearer token authentication.

### 5. Testnet Check

```powershell
cargo run --locked -p trading-engine-cli -- testnet-check --environment testnet config.toml
```

Performs a quick validation of the testnet setup without submitting orders.

### 5. Lifecycle Test

```powershell
cargo run --locked -p trading-engine-cli -- execute-lifecycle-test --environment testnet config.toml
```

Runs a controlled lifecycle test that:
- Submits a market order
- Checks position tracking
- Verifies protective exits
- Cleans up on graceful shutdown

Graceful failure occurs without proper credentials; the test will report missing credentials and exit cleanly.

## Credential-Less Operation

Many read-only checks (`doctor`, `account`, `open-orders`, `rules`, `candles`) work without credentials and will explicitly `[SKIP]` authenticated checks. Authenticated commands (`run`, `reconcile`, order placement) require `BINANCE_TESTNET_API_KEY` and `BINANCE_TESTNET_API_SECRET` environment variables.

## State and Log Management

- State directory (`state/`) persists position, order, and control marker data
- Journal directory (`logs/`) contains the CSV trade journal
- Control markers (`PAUSE`, `KILL`, `STOP`) are files in the state directory
- `.engine-api-token` is written automatically when the first authenticated command runs

## Known Limitations

- Third-asset commissions are recorded but not converted into quote accounting
- Protective exits are evaluated by the running process, not resting exchange-side stop orders
- Ambiguous order submissions are reconciled by deterministic client ID and not automatically resubmitted
- The CLI does not install as a Windows service or provide process supervision
