# Security audit

Date: 2026-12-01

Scope: the `trading-engine` workspace at the commit that adds this document.
The audit covers exchange endpoints, credential handling, request signing,
untrusted response parsing, redirect behavior, process/file safety, dependency
advisories, CI permissions, and repository secret hygiene.

## Method

- Source review of every crate that handles credentials, HTTP, persistence, or
  process control (`binance`, `live`, `persistence`, `cli`).
- Secret scan over all tracked files for high-entropy assignments, Binance
  variable assignments, AWS-style keys, and private-key blocks. `.env`,
  `config.toml`, `state/`, `logs/`, `*.log`, `*.pem`, and `*.key` are not
  tracked; `.env` and `config.toml` are ignored.
- Dependency advisory check with `cargo audit` 0.23.0 against 1,594 RustSec
  advisories, scanning the complete locked graph of 180 crates. An independent
  OSV query of the same graph returned the same single informational advisory.
- CI workflow review for permissions, credential persistence, and secret use.

No credentialed request was made and no order was submitted during the audit.

## Findings and actions

### Fixed: redirects could forward the API-key header

Both HTTP clients now use `reqwest::redirect::Policy::none()`. An authenticated
`GET`/`POST`/`DELETE` that receives a 3xx surfaces as an HTTP error instead of
replaying the request against an arbitrary `Location`. Regression tests assert
that the redirect target is never contacted.

### Fixed: only the Testnet base URL is accepted

`BinanceTestnetClient::with_base_url` and `BinancePublicClient::with_base_url`
reject every base except `https://testnet.binance.vision/api`; loopback is
accepted only under `cfg!(test)`. A production or look-alike host therefore
cannot receive signed requests through misconfiguration.

### Fixed: ambiguous 4xx order codes were treated as clean rejections

Binance can return HTTP 400 with `-1000` UNKNOWN, `-1001` DISCONNECTED,
`-1006` UNEXPECTED_RESP, or `-1007` TIMEOUT after the order may have reached the
matching engine. These codes, all 5xx responses, and transport failures are now
classified as ambiguous: the order is persisted as unknown, new entries halt,
and recovery queries the order by deterministic client order ID. They are never
retried blindly. `-2010` (insufficient balance) and `-2015` (invalid key) remain
clean rejections.

### Fixed: terminal error output is redacted

CLI errors are passed through the existing `redact_secrets` helper with the
current `BINANCE_TESTNET_API_KEY` and `BINANCE_TESTNET_API_SECRET` values before
printing. This is defense in depth; the code never intentionally includes
credential values in errors.

### Hardened: CI checkout does not persist credentials

The workflow still declares `permissions: contents: read` and now checks out
with `persist-credentials: false`, so the job token is not left in the local Git
configuration for later steps.

### Accepted: `chrono` is unmaintained (RUSTSEC-2026-0543)

The advisory database marks every `chrono` version as unmaintained. It is not a
memory-safety or correctness CVE. `chrono` is used for UTC timestamps, calendar
dates, and fixed-format state/journal timestamps; the engine does not parse
attacker-controlled date strings. Replacing it with `time` or `jiff` touches
public date types in `core`, `risk`, `backtest`, `persistence`, and `live`, so
it is tracked as a planned migration rather than an unreviewed bulk change.

### Accepted: credentials live in process memory

`TestnetCredentials` has no `Debug` implementation, is only read from the two
environment variables, and its secret is used only as an HMAC key. Memory
zeroization is not implemented; any process that can read the bot's memory can
already read its environment.

### Accepted: the state lock is directory-scoped

`StateLock` prevents two writers on the same state directory, including across
processes on Unix and within one process on Windows. Two different state
directories configured for the same Testnet account remain uncoordinated. This
is documented in the operator guide and cannot be solved locally without a
server-side lease.

## Residual risk summary

| Area | Status |
|---|---|
| Exchange endpoint allowlist | Enforced in code, tested |
| Redirect/key forwarding | Refused, tested |
| Signed POST retry | Never retried; ambiguous outcomes reconciled by client ID |
| Credential logging | No `Debug`, explicit redaction before terminal output |
| Locked dependency advisories | One informational unmaintained advisory (`chrono`) |
| CI permissions | Read-only contents, no persisted checkout credentials |
| Secrets or runtime state in Git | None tracked |
| Protection while process is offline | Not provided; process-polled exits are documented |

No unresolved high-severity security issue was found. The engine remains a
Spot Testnet research bot, not a production trading system.
