# Security audit

Date: 2026-12-01; updated 2026-12-10 for credential validation and the December
2026 advisory database.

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
- Dependency advisory check with `cargo audit` 0.23.0 against the RustSec
  database (1,630 advisories on 2026-12-10), scanning the complete locked graph,
  plus an independent OSV query. The final graph is rechecked before release.
- CI workflow review for permissions, credential persistence, and secret use.

No request used real credentials during the audit. Diagnostics contacted only the
read-only Spot Testnet endpoints, using synthetic values. No order was
submitted.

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

### Fixed: malformed credentials caused an opaque request-builder error

A credential value containing an embedded control character (for example a
line break from a multi-line paste) or non-ASCII text cannot be placed in the
`X-MBX-APIKEY` header. `reqwest` refused to build the request and the CLI
reported only `Testnet request failed: builder error`, with guidance that
blamed network connectivity. The cause chain, which explains the header-value
failure, had been discarded.

`TestnetCredentials::new` still trims surrounding whitespace, but now rejects
any remaining non-printable or non-ASCII byte and names the offending
environment variable. `TestnetError::RequestBuild` preserves the `reqwest`
source chain, is classified as non-transient, is never retried, and is never
treated as an ambiguous order outcome because no bytes reached the network.
The CLI validates the same way before starting authenticated checks, so
`doctor` fails with the specific variable instead of two opaque account
failures. Regression tests cover credential rejection, the preserved builder
cause, retry classification, and the CLI diagnostics.

### Resolved: `chrono` unmaintained advisory (RUSTSEC-2026-0543)

Every `chrono` version is marked unmaintained. The project used it directly for
UTC timestamps, calendar dates, parsing, and formatting. It has been replaced
with the maintained `time` crate. UTC conversions, the fixture timestamp
format, ISO date serialization, journal timestamps, daily risk-date boundaries,
and backtest daily-equity grouping are preserved and covered by tests. A fresh
`cargo audit` reports no advisories for the 173-crate locked graph.

### Resolved: `serde_json` advisories (RUSTSEC-2026-0649/0650/0659)

The advisory database of 2026-12-06 added three `serde_json` 1.0.154
advisories: unvalidated `RawValue` deserialization from a map, stack exhaustion
when parsing deeply nested untrusted input as `Value`, and a non-UTF-8 error
message from a boolean map key. Exchange responses are untrusted input, so the
stack-exhaustion issue is relevant even though the project does not use
`RawValue`. `serde_json` was upgraded to 1.0.157. The same pass replaced the
yanked `serde` 1.0.229 and `pin-project-lite` 0.2.18 with 1.0.230 and 0.2.19.
`cargo audit` and an independent OSV query now report no advisories for the
173-crate locked graph.

### Accepted: credentials live in process memory

`TestnetCredentials` has no `Debug` implementation, is only read from the two
environment variables, and its secret is used only as an HMAC key. Memory
zeroization is not implemented; any process that can read the bot's memory can
already read its environment.

### Accepted: the account lock is local and API-key-scoped

`StateLock` prevents two writers on the same state directory, including across
processes on Unix and within one process on Windows. `AccountLock` extends that
to one machine and user profile by locking a non-secret fingerprint of the API
key in a per-user directory outside every state directory. The fingerprint is
the first 16 bytes of SHA-256 as hex; it cannot be used to authenticate and is
not a credential, though it is derived from the key and should still be treated
as an opaque identifier. Different API keys for the same Binance account and
processes on different machines remain uncoordinated. Closing that fully needs a
server-side lease, which is deliberately out of scope.

### Accepted: `snapshot` exposes local filesystem paths

`trading-engine snapshot` is a read-only projection of persisted state. It never
reads credentials, never contacts the exchange, and never writes state, journal
rows, or control markers. It does include the config, state, and journal paths so
an operator can correlate the view with local files; those paths are
machine-specific and should not be published. No credential, signature, header,
or balance fetched live from Binance appears in the output. The contract is
documented in `docs/frontend-integration-contract.md`.

## Residual risk summary

| Area | Status |
|---|---|
| Exchange endpoint allowlist | Enforced in code, tested |
| Redirect/key forwarding | Refused, tested |
| Signed POST retry | Never retried; ambiguous outcomes reconciled by client ID |
| Concurrent executions | State-directory and local account lock fail closed |
| Credential format | Non-printable/non-ASCII values rejected by name before any request |
| Request-builder failures | Cause chain preserved; not retried; not ambiguous |
| Credential logging | No `Debug`, explicit redaction before terminal output |
| Locked dependency advisories | None reported by `cargo audit` for the final graph |
| CI permissions | Read-only contents, no persisted checkout credentials |
| Secrets or runtime state in Git | None tracked |
| Protection while process is offline | Not provided; process-polled exits are documented |

No unresolved high-severity security issue was found. The engine remains a
Spot Testnet research bot, not a production trading system.
