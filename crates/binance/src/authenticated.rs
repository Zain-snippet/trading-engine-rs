use std::{
    collections::HashMap,
    env, fmt,
    sync::atomic::{AtomicI64, Ordering},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::{Decimal, OrderValidationError, OrderValidator};
use hmac::{Hmac, Mac};
use reqwest::{blocking::Client, Method};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use trading_engine_core::{Side, SymbolId};

const TESTNET_REST_BASE: &str = "https://testnet.binance.vision/api";
const RECEIVE_WINDOW_MS: u64 = 5_000;
/// Signed GET requests are idempotent and may be retried. Signed POST and
/// DELETE requests are never retried automatically.
const MAX_GET_ATTEMPTS: usize = 3;
const RETRY_BASE_MS: u64 = 150;
type HmacSha256 = Hmac<Sha256>;

#[derive(Debug)]
pub enum TestnetError {
    MissingCredentials,
    /// A credential value cannot be sent: Binance keys are printable ASCII,
    /// so control characters or non-ASCII text mean a corrupted paste.
    InvalidCredentials(&'static str),
    /// `reqwest` refused to build the request locally (for example an illegal
    /// header value). No bytes reached the network, so this is deterministic
    /// and must never be treated as an ambiguous order outcome.
    RequestBuild(String),
    Transport(String),
    Http {
        status: u16,
        code: Option<i64>,
        message: String,
    },
    Malformed(String),
    InvalidInput(&'static str),
}

impl fmt::Display for TestnetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCredentials => write!(
                f,
                "set BINANCE_TESTNET_API_KEY and BINANCE_TESTNET_API_SECRET"
            ),
            Self::InvalidCredentials(message) => {
                write!(f, "invalid Testnet credentials: {message}")
            }
            Self::RequestBuild(message) => {
                write!(f, "Testnet request could not be built: {message}")
            }
            Self::Transport(message) => write!(f, "Testnet request failed: {message}"),
            Self::Http {
                status,
                code,
                message,
            } => write!(f, "Binance HTTP {status} (code {code:?}): {message}"),
            Self::Malformed(message) => write!(f, "malformed Binance response: {message}"),
            Self::InvalidInput(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for TestnetError {}

impl TestnetError {
    #[must_use]
    pub const fn code(&self) -> Option<i64> {
        match self {
            Self::Http { code, .. } => *code,
            _ => None,
        }
    }

    #[must_use]
    pub const fn is_rate_limit(&self) -> bool {
        matches!(
            self,
            Self::Http { status: 429, .. }
                | Self::Http {
                    code: Some(-1003),
                    ..
                }
        )
    }

    #[must_use]
    pub const fn is_timestamp_error(&self) -> bool {
        matches!(self.code(), Some(-1021))
    }

    #[must_use]
    pub const fn is_auth_error(&self) -> bool {
        matches!(
            self,
            Self::Http {
                status: 401 | 403,
                ..
            } | Self::Http {
                code: Some(-1022 | -2014 | -2015),
                ..
            }
        )
    }

    /// Transient failures that a read-only request may retry.
    #[must_use]
    pub const fn is_transient(&self) -> bool {
        match self {
            Self::Transport(_) => true,
            Self::Http { status, code, .. } => {
                *status == 429 || *status >= 500 || matches!(code, Some(-1003 | -1007))
            }
            _ => false,
        }
    }

    /// Operator-facing explanation for the most common Testnet failures.
    #[must_use]
    pub const fn guidance(&self) -> &'static str {
        if self.is_auth_error() {
            "check BINANCE_TESTNET_API_KEY and BINANCE_TESTNET_API_SECRET; Testnet keys differ from production keys"
        } else if self.is_timestamp_error() {
            "the local clock is outside the receive window; retry after server-time synchronization"
        } else if self.is_rate_limit() {
            "Binance rate limit reached; wait before retrying and reduce request frequency"
        } else {
            match self {
                Self::MissingCredentials => {
                    "set both Testnet environment variables in the current shell"
                }
                Self::InvalidCredentials(_) => {
                    "re-enter the values shown in the Spot Testnet dashboard without quotes, spaces, or line breaks"
                }
                Self::RequestBuild(_) => {
                    "the signed request could not be built locally; check that the credentials contain only printable ASCII characters"
                }
                Self::Transport(_) => {
                    "check network connectivity and that the Spot Testnet endpoint is reachable"
                }
                _ => "inspect the Binance response code and message",
            }
        }
    }
}

/// API credentials intentionally have no `Debug` implementation.
pub struct TestnetCredentials {
    api_key: String,
    api_secret: String,
}

impl TestnetCredentials {
    pub fn from_env() -> Result<Self, TestnetError> {
        let api_key =
            env::var("BINANCE_TESTNET_API_KEY").map_err(|_| TestnetError::MissingCredentials)?;
        let api_secret =
            env::var("BINANCE_TESTNET_API_SECRET").map_err(|_| TestnetError::MissingCredentials)?;
        Self::new(api_key, api_secret)
    }

    pub fn new(api_key: String, api_secret: String) -> Result<Self, TestnetError> {
        // Shells and editors often leave surrounding whitespace or a trailing
        // newline. Binance keys are alphanumeric, so trimming is safe and
        // avoids a confusing authentication failure.
        let api_key = api_key.trim().to_owned();
        let api_secret = api_secret.trim().to_owned();
        if api_key.is_empty() || api_secret.is_empty() {
            return Err(TestnetError::MissingCredentials);
        }
        // A control character (for example an embedded newline from a
        // multi-line paste) or non-ASCII text cannot be put in the
        // `X-MBX-APIKEY` header. Rejecting it here names the offending
        // variable instead of surfacing an opaque `reqwest` builder error.
        if !api_key.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(TestnetError::InvalidCredentials(
                "BINANCE_TESTNET_API_KEY contains non-printable or non-ASCII characters",
            ));
        }
        if !api_secret.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(TestnetError::InvalidCredentials(
                "BINANCE_TESTNET_API_SECRET contains non-printable or non-ASCII characters",
            ));
        }
        Ok(Self {
            api_key,
            api_secret,
        })
    }

    /// Stable, non-reversible fingerprint of the API key, used only to
    /// coordinate local processes that would otherwise trade the same Testnet
    /// account concurrently. It contains no secret material and cannot be used
    /// to recover the key. Different API keys (even for the same Binance
    /// account) produce different fingerprints.
    #[must_use]
    pub fn account_fingerprint(&self) -> String {
        let digest = Sha256::digest(self.api_key.as_bytes());
        let mut fingerprint = String::with_capacity(32);
        for byte in &digest[..16] {
            use fmt::Write as _;
            let _ = write!(fingerprint, "{byte:02x}");
        }
        fingerprint
    }
}

pub struct BinanceTestnetClient {
    client: Client,
    base_url: String,
    credentials: TestnetCredentials,
    /// Difference between Binance server time and the local clock, in
    /// milliseconds. Updated by [`Self::sync_time`].
    time_offset_ms: AtomicI64,
}

impl BinanceTestnetClient {
    pub fn from_env() -> Result<Self, TestnetError> {
        Self::new(TestnetCredentials::from_env()?)
    }

    pub fn new(credentials: TestnetCredentials) -> Result<Self, TestnetError> {
        Self::with_base_url(credentials, TESTNET_REST_BASE.to_owned())
    }

    fn with_base_url(
        credentials: TestnetCredentials,
        base_url: String,
    ) -> Result<Self, TestnetError> {
        if !is_permitted_testnet_base(&base_url) {
            return Err(TestnetError::InvalidInput(
                "only the fixed Binance Spot Testnet endpoint is permitted",
            ));
        }
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            // Authenticated requests carry the API key header. Following a
            // redirect could disclose it to an untrusted host, so any 3xx is
            // surfaced as an error instead.
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("trading-engine-rs/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(transport_error)?;
        Ok(Self {
            client,
            base_url,
            credentials,
            time_offset_ms: AtomicI64::new(0),
        })
    }

    /// Synchronizes signed-request timestamps with Binance server time.
    ///
    /// Binance rejects signed requests whose timestamp falls outside the
    /// receive window (default here: 5 seconds). Calling this after a long
    /// sleep, a VM resume, or a host clock correction avoids `-1021` failures.
    pub fn sync_time(&self) -> Result<(), TestnetError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct ServerTime {
            server_time: i64,
        }

        let response = self
            .client
            .get(format!("{}/v3/time", self.base_url))
            .send()
            .map_err(transport_error)?;
        let status = response.status();
        let body = response.text().map_err(transport_error)?;
        if !status.is_success() {
            return Err(http_error(status, &body));
        }
        let server: ServerTime = serde_json::from_str(&body)
            .map_err(|error| TestnetError::Malformed(error.to_string()))?;
        let local = i64::try_from(current_time_ms()?)
            .map_err(|_| TestnetError::InvalidInput("system clock is outside supported range"))?;
        self.time_offset_ms
            .store(server.server_time.saturating_sub(local), Ordering::Relaxed);
        Ok(())
    }

    /// Reports the configured base URL for read-only diagnostics. It contains
    /// no credentials.
    #[must_use]
    pub fn endpoint(&self) -> &str {
        &self.base_url
    }

    /// Non-secret fingerprint of the account identity, used for local
    /// account-wide execution locking. See
    /// [`TestnetCredentials::account_fingerprint`].
    #[must_use]
    pub fn account_fingerprint(&self) -> String {
        self.credentials.account_fingerprint()
    }

    /// Signed `GET /api/v3/account`.
    pub fn account(&self) -> Result<AccountInfo, TestnetError> {
        self.request(Method::GET, "/v3/account", Vec::new())
    }

    /// Public `GET /api/v3/exchangeInfo`, retained here alongside trading metadata.
    pub fn exchange_info(&self, symbol: Option<&SymbolId>) -> Result<ExchangeInfo, TestnetError> {
        let mut request = self
            .client
            .get(format!("{}/v3/exchangeInfo", self.base_url));
        if let Some(symbol) = symbol {
            request = request.query(&[("symbol", symbol.binance_symbol())]);
        }
        let response = request.send().map_err(transport_error)?;
        let status = response.status();
        let body = response.text().map_err(transport_error)?;
        if !status.is_success() {
            return Err(http_error(status, &body));
        }
        serde_json::from_str(&body).map_err(|error| TestnetError::Malformed(error.to_string()))
    }

    /// Signed market order. `quantity` is a decimal string so filter validation
    /// can supply its exact, validated representation in M4.
    fn market_order(
        &self,
        symbol: &SymbolId,
        side: Side,
        quantity: &str,
        client_order_id: &str,
    ) -> Result<OrderResponse, TestnetError> {
        if !valid_positive_decimal(quantity) {
            return Err(TestnetError::InvalidInput(
                "quantity must be a positive decimal string",
            ));
        }
        if client_order_id.is_empty() || client_order_id.len() > 36 {
            return Err(TestnetError::InvalidInput(
                "client order ID must contain 1 to 36 characters",
            ));
        }
        self.request(
            Method::POST,
            "/v3/order",
            vec![
                ("symbol".to_owned(), symbol.binance_symbol()),
                ("side".to_owned(), side.as_str().to_ascii_uppercase()),
                ("type".to_owned(), "MARKET".to_owned()),
                ("quantity".to_owned(), quantity.to_owned()),
                ("newClientOrderId".to_owned(), client_order_id.to_owned()),
                ("newOrderRespType".to_owned(), "FULL".to_owned()),
            ],
        )
    }

    /// Validates the exact market order against cached exchange rules and
    /// current free balances immediately before submitting it to Testnet.
    #[allow(clippy::too_many_arguments)]
    pub fn market_order_validated(
        &self,
        validator: &OrderValidator,
        symbol: &SymbolId,
        side: Side,
        quantity: &Decimal,
        reference_price: &Decimal,
        free_balances: &HashMap<String, Decimal>,
        client_order_id: &str,
    ) -> Result<OrderResponse, OrderSubmitError> {
        validator
            .validate_market_order(symbol, side, *quantity, *reference_price, free_balances)
            .map_err(OrderSubmitError::Validation)?;
        self.market_order(symbol, side, &quantity.to_string(), client_order_id)
            .map_err(OrderSubmitError::Exchange)
    }

    pub fn query_order(
        &self,
        symbol: &SymbolId,
        order_id: Option<u64>,
        client_order_id: Option<&str>,
    ) -> Result<OrderResponse, TestnetError> {
        if order_id.is_some() == client_order_id.is_some() {
            return Err(TestnetError::InvalidInput(
                "provide exactly one of order ID or client order ID",
            ));
        }
        let mut params = vec![("symbol".to_owned(), symbol.binance_symbol())];
        if let Some(order_id) = order_id {
            params.push(("orderId".to_owned(), order_id.to_string()));
        }
        if let Some(client_id) = client_order_id {
            params.push(("origClientOrderId".to_owned(), client_id.to_owned()));
        }
        self.request(Method::GET, "/v3/order", params)
    }

    /// Signed `GET /api/v3/openOrders`; omitting the symbol returns all open
    /// Spot orders on the Testnet account.
    pub fn open_orders(
        &self,
        symbol: Option<&SymbolId>,
    ) -> Result<Vec<OrderResponse>, TestnetError> {
        let params = symbol
            .map(|symbol| vec![("symbol".to_owned(), symbol.binance_symbol())])
            .unwrap_or_default();
        self.request(Method::GET, "/v3/openOrders", params)
    }

    pub fn cancel_order(
        &self,
        symbol: &SymbolId,
        client_order_id: &str,
    ) -> Result<OrderResponse, TestnetError> {
        self.request(
            Method::DELETE,
            "/v3/order",
            vec![
                ("symbol".to_owned(), symbol.binance_symbol()),
                ("origClientOrderId".to_owned(), client_order_id.to_owned()),
            ],
        )
    }

    /// Signed `GET /api/v3/myTrades` filtered by exchange order ID.
    pub fn my_trades(
        &self,
        symbol: &SymbolId,
        order_id: u64,
    ) -> Result<Vec<BinanceTrade>, TestnetError> {
        self.request(
            Method::GET,
            "/v3/myTrades",
            vec![
                ("symbol".to_owned(), symbol.binance_symbol()),
                ("orderId".to_owned(), order_id.to_string()),
                ("limit".to_owned(), "1000".to_owned()),
            ],
        )
    }

    fn request<T: for<'de> Deserialize<'de>>(
        &self,
        method: Method,
        path: &str,
        params: Vec<(String, String)>,
    ) -> Result<T, TestnetError> {
        // Signed GETs are read-only and safe to repeat. Signed POSTs create
        // orders, so an ambiguous failure must be reconciled by client ID
        // rather than retried here.
        let idempotent = method == Method::GET;
        let max_attempts = if idempotent { MAX_GET_ATTEMPTS } else { 1 };
        let mut last_error = None;
        for attempt in 1..=max_attempts {
            let mut attempt_params = params.clone();
            attempt_params.push(("recvWindow".to_owned(), RECEIVE_WINDOW_MS.to_string()));
            attempt_params.push((
                "timestamp".to_owned(),
                current_time_ms_with_offset(self.time_offset_ms.load(Ordering::Relaxed))?
                    .to_string(),
            ));
            let encoded = encode_params(&attempt_params);
            let signature = sign_query(&self.credentials.api_secret, &encoded)?;
            let url = format!(
                "{}{}?{}&signature={signature}",
                self.base_url, path, encoded
            );
            let response = self
                .client
                .request(method.clone(), url)
                .header("X-MBX-APIKEY", &self.credentials.api_key)
                .send();
            let mut retry_after = None;
            let error = match response {
                Ok(response) => {
                    let status = response.status();
                    retry_after = retry_after_seconds(response.headers());
                    let body = response.text().map_err(transport_error)?;
                    if status.is_success() {
                        return serde_json::from_str(&body)
                            .map_err(|error| TestnetError::Malformed(error.to_string()));
                    }
                    http_error(status, &body)
                }
                Err(error) => transport_error(error),
            };
            let can_retry = idempotent && attempt < max_attempts;
            if can_retry && error.is_timestamp_error() && self.sync_time().is_ok() {
                last_error = Some(error);
                continue;
            }
            if can_retry && error.is_transient() {
                thread::sleep(retry_delay(error.is_rate_limit(), retry_after, attempt));
                last_error = Some(error);
                continue;
            }
            return Err(error);
        }
        Err(last_error.unwrap_or(TestnetError::InvalidInput(
            "signed request retry loop ended unexpectedly",
        )))
    }
}

fn retry_after_seconds(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
}

fn retry_delay(rate_limited: bool, retry_after: Option<u64>, attempt: usize) -> Duration {
    if rate_limited {
        if let Some(seconds) = retry_after {
            // Bound the wait so an unattended loop cannot stall for hours.
            return Duration::from_secs(seconds.min(2));
        }
    }
    Duration::from_millis(RETRY_BASE_MS * attempt as u64)
}

#[derive(Debug)]
pub enum OrderSubmitError {
    Validation(OrderValidationError),
    Exchange(TestnetError),
}

impl fmt::Display for OrderSubmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(error) => write!(f, "local order validation failed: {error}"),
            Self::Exchange(error) => write!(f, "Testnet order submission failed: {error}"),
        }
    }
}

impl std::error::Error for OrderSubmitError {}

fn valid_positive_decimal(value: &str) -> bool {
    let mut dot_seen = false;
    let mut digit_seen = false;
    let mut nonzero_seen = false;
    for byte in value.bytes() {
        match byte {
            b'0'..=b'9' => {
                digit_seen = true;
                nonzero_seen |= byte != b'0';
            }
            b'.' if !dot_seen => dot_seen = true,
            _ => return false,
        }
    }
    digit_seen && nonzero_seen
}

/// The production client is hard-wired to the Spot Testnet base. Unit tests
/// may inject a loopback HTTP server; no other host is accepted, so a mistyped
/// or production URL cannot silently receive signed requests.
fn is_permitted_testnet_base(base_url: &str) -> bool {
    base_url == TESTNET_REST_BASE || (cfg!(test) && base_url.starts_with("http://127.0.0.1:"))
}

/// Maps a `reqwest` failure to a Testnet error.
///
/// The URL is always stripped because signed URLs contain the HMAC signature.
/// The source chain is kept because `reqwest` reports builder failures as a
/// bare "builder error" with the actual cause (for example an illegal header
/// value) only in `source()`.
fn transport_error(error: reqwest::Error) -> TestnetError {
    use std::error::Error as _;

    let error = error.without_url();
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
    if error.is_builder() {
        TestnetError::RequestBuild(message)
    } else {
        TestnetError::Transport(message)
    }
}

fn http_error(status: reqwest::StatusCode, body: &str) -> TestnetError {
    let parsed: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let code = parsed.get("code").and_then(Value::as_i64);
    let message = parsed.get("msg").and_then(Value::as_str).unwrap_or(body);
    TestnetError::Http {
        status: status.as_u16(),
        code,
        message: message.chars().take(512).collect(),
    }
}

fn current_time_ms() -> Result<u64, TestnetError> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| TestnetError::InvalidInput("system clock is before Unix epoch"))?
        .as_millis();
    u64::try_from(millis)
        .map_err(|_| TestnetError::InvalidInput("system clock is outside supported range"))
}

fn current_time_ms_with_offset(offset_ms: i64) -> Result<u64, TestnetError> {
    let local = i64::try_from(current_time_ms()?)
        .map_err(|_| TestnetError::InvalidInput("system clock is outside supported range"))?;
    let adjusted = local
        .checked_add(offset_ms)
        .ok_or(TestnetError::InvalidInput(
            "system clock adjustment overflowed",
        ))?;
    u64::try_from(adjusted)
        .map_err(|_| TestnetError::InvalidInput("system clock is before Unix epoch"))
}

fn encode_params(params: &[(String, String)]) -> String {
    params
        .iter()
        .map(|(key, value)| format!("{}={}", percent_encode(key), percent_encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            use fmt::Write as _;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn sign_query(secret: &str, query: &str) -> Result<String, TestnetError> {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| TestnetError::InvalidInput("invalid HMAC key"))?;
    mac.update(query.as_bytes());
    let bytes = mac.finalize().into_bytes();
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use fmt::Write as _;
        let _ = write!(result, "{byte:02x}");
    }
    Ok(result)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInfo {
    #[serde(default)]
    pub balances: Vec<AssetBalance>,
    #[serde(default)]
    pub can_trade: bool,
}

impl AccountInfo {
    /// Returns the exchange-reported free amount for an asset, without a
    /// lossy floating-point conversion.
    #[must_use]
    pub fn free_balance(&self, asset: &str) -> Option<&str> {
        self.balances
            .iter()
            .find(|balance| balance.asset == asset)
            .map(|balance| balance.free.as_str())
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AssetBalance {
    pub asset: String,
    pub free: String,
    pub locked: String,
}

#[derive(Debug, Deserialize)]
pub struct ExchangeInfo {
    #[serde(default)]
    pub symbols: Vec<ExchangeSymbol>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeSymbol {
    pub symbol: String,
    pub status: String,
    pub base_asset: String,
    pub quote_asset: String,
    #[serde(default)]
    pub filters: Vec<Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderStatus {
    New,
    PartiallyFilled,
    Filled,
    Canceled,
    Rejected,
    Expired,
    ExpiredInMatch,
}

impl<'de> Deserialize<'de> for OrderStatus {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let status = String::deserialize(deserializer)?;
        match status.as_str() {
            "NEW" => Ok(Self::New),
            "PARTIALLY_FILLED" => Ok(Self::PartiallyFilled),
            "FILLED" => Ok(Self::Filled),
            "CANCELED" => Ok(Self::Canceled),
            "REJECTED" => Ok(Self::Rejected),
            "EXPIRED" => Ok(Self::Expired),
            "EXPIRED_IN_MATCH" => Ok(Self::ExpiredInMatch),
            _ => Err(serde::de::Error::custom("unknown Binance order status")),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderResponse {
    pub symbol: String,
    pub order_id: u64,
    pub client_order_id: String,
    pub status: OrderStatus,
    pub executed_qty: String,
    #[serde(rename = "cummulativeQuoteQty")]
    pub cumulative_quote_qty: String,
    #[serde(default)]
    pub fills: Vec<OrderFill>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderFill {
    pub price: String,
    pub qty: String,
    pub commission: String,
    pub commission_asset: String,
    pub trade_id: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BinanceTrade {
    pub id: u64,
    pub order_id: u64,
    pub price: String,
    pub qty: String,
    pub quote_qty: String,
    pub commission: String,
    pub commission_asset: String,
    pub time: u64,
    pub is_buyer: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    fn mock_request(body: String) -> (BinanceTestnetClient, thread::JoinHandle<String>) {
        let credentials =
            TestnetCredentials::new("public-test-key".to_owned(), "not-a-real-secret".to_owned())
                .unwrap();
        mock_with_credentials(credentials, body)
    }

    fn mock_with_credentials(
        credentials: TestnetCredentials,
        body: String,
    ) -> (BinanceTestnetClient, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut data = [0; 4096];
            let size = stream.read(&mut data).unwrap();
            let request = String::from_utf8_lossy(&data[..size]).to_string();
            let response = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            stream.write_all(response.as_bytes()).unwrap();
            request
        });
        (
            BinanceTestnetClient::with_base_url(credentials, format!("http://{addr}")).unwrap(),
            handle,
        )
    }

    fn mock_sequence(
        responses: Vec<(u16, String)>,
    ) -> (BinanceTestnetClient, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let mut requests = Vec::new();
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut data = [0; 8192];
                let size = stream.read(&mut data).unwrap();
                requests.push(String::from_utf8_lossy(&data[..size]).to_string());
                let reason = match status {
                    200 => "OK",
                    400 => "Bad Request",
                    401 => "Unauthorized",
                    429 => "Too Many Requests",
                    500 => "Internal Server Error",
                    _ => "Status",
                };
                let response = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nRetry-After: 0\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).unwrap();
            }
            requests
        });
        let credentials =
            TestnetCredentials::new("public-test-key".to_owned(), "not-a-real-secret".to_owned())
                .unwrap();
        (
            BinanceTestnetClient::with_base_url(credentials, format!("http://{addr}")).unwrap(),
            handle,
        )
    }

    #[test]
    fn hmac_sha256_matches_rfc_4231_vector() {
        assert_eq!(
            sign_query(&"\x0b".repeat(20), "Hi There").unwrap(),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn server_time_offset_is_applied_to_signed_requests() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server_time = 1_700_000_000_000_i64;
        let handle = thread::spawn(move || {
            let bodies = [
                format!(r#"{{"serverTime":{server_time}}}"#),
                r#"{"canTrade":true,"balances":[]}"#.to_owned(),
            ];
            let mut requests = Vec::new();
            for body in bodies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut data = [0; 4096];
                let size = stream.read(&mut data).unwrap();
                requests.push(String::from_utf8_lossy(&data[..size]).to_string());
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).unwrap();
            }
            requests
        });
        let credentials =
            TestnetCredentials::new("public-test-key".to_owned(), "not-a-real-secret".to_owned())
                .unwrap();
        let client =
            BinanceTestnetClient::with_base_url(credentials, format!("http://{addr}")).unwrap();
        client.sync_time().unwrap();
        client.account().unwrap();
        let requests = handle.join().unwrap();
        assert!(requests[0].starts_with("GET /v3/time"));
        assert!(requests[1].starts_with("GET /v3/account?"));
        let timestamp = requests[1]
            .split("timestamp=")
            .nth(1)
            .unwrap()
            .split('&')
            .next()
            .unwrap()
            .parse::<i64>()
            .unwrap();
        assert!(timestamp >= server_time);
        assert!(timestamp - server_time < 5_000);
    }

    #[test]
    fn request_parameter_encoding_is_canonical() {
        assert_eq!(
            encode_params(&[
                ("symbol".to_owned(), "ETHUSDT".to_owned()),
                ("note".to_owned(), "a b".to_owned())
            ]),
            "symbol=ETHUSDT&note=a%20b"
        );
    }

    #[test]
    fn account_request_is_signed_and_credentials_are_only_in_header() {
        let (client, server) = mock_request(
            r#"{"canTrade":true,"balances":[{"asset":"USDT","free":"12.3","locked":"0"}]}"#
                .to_owned(),
        );
        let account = client.account().unwrap();
        let request = server.join().unwrap();
        assert!(request.contains("GET /v3/account?"));
        assert!(request.contains("signature="));
        assert!(request
            .to_ascii_lowercase()
            .contains("x-mbx-apikey: public-test-key"));
        assert!(!request.contains("not-a-real-secret"));
        assert!(account.can_trade);
        assert_eq!(account.balances[0].free, "12.3");
    }

    #[test]
    fn market_order_uses_testnet_post_and_signed_client_id() {
        let body = r#"{"symbol":"ETHUSDT","orderId":42,"clientOrderId":"run-entry-1","status":"FILLED","executedQty":"0.1","cummulativeQuoteQty":"200","fills":[]}"#.to_owned();
        let (client, server) = mock_request(body);
        let symbol = SymbolId::parse("ETH/USDT").unwrap();
        let order = client
            .market_order(&symbol, Side::Buy, "0.1", "run-entry-1")
            .unwrap();
        let request = server.join().unwrap();
        assert!(request.starts_with("POST /v3/order?"));
        assert!(request.contains("side=BUY"));
        assert!(request.contains("type=MARKET"));
        assert!(request.contains("quantity=0.1"));
        assert!(request.contains("newClientOrderId=run-entry-1"));
        assert!(request
            .to_ascii_lowercase()
            .contains("x-mbx-apikey: public-test-key"));
        assert_eq!(order.status, OrderStatus::Filled);
    }

    #[test]
    fn market_order_rejects_bad_quantity_before_submission() {
        let credentials = TestnetCredentials::new("key".to_owned(), "secret".to_owned()).unwrap();
        let client =
            BinanceTestnetClient::with_base_url(credentials, "http://127.0.0.1:1".to_owned())
                .unwrap();
        let symbol = SymbolId::parse("ETH/USDT").unwrap();
        for quantity in ["", ".", "0", "-1", "1.2.3", "1e-4"] {
            assert!(matches!(
                client.market_order(&symbol, Side::Buy, quantity, "client-1"),
                Err(TestnetError::InvalidInput(_))
            ));
        }
    }

    #[test]
    fn validated_market_order_rejects_exchange_filter_failures_locally() {
        let metadata: ExchangeSymbol = serde_json::from_value(serde_json::json!({
            "symbol":"ETHUSDT", "status":"TRADING", "baseAsset":"ETH", "quoteAsset":"USDT",
            "filters":[
                {"filterType":"PRICE_FILTER","minPrice":"0.01","maxPrice":"1000000","tickSize":"0.01"},
                {"filterType":"LOT_SIZE","minQty":"0.001","maxQty":"1000","stepSize":"0.001"},
                {"filterType":"MIN_NOTIONAL","minNotional":"5","applyToMarket":true}
            ]
        })).unwrap();
        let validator = OrderValidator::new([&metadata]).unwrap();
        let credentials = TestnetCredentials::new("key".to_owned(), "secret".to_owned()).unwrap();
        let client =
            BinanceTestnetClient::with_base_url(credentials, "http://127.0.0.1:1".to_owned())
                .unwrap();
        let balances = HashMap::from([("USDT".to_owned(), Decimal::parse("100").unwrap())]);
        let error = client
            .market_order_validated(
                &validator,
                &SymbolId::parse("ETH/USDT").unwrap(),
                Side::Buy,
                &Decimal::parse("0.001").unwrap(),
                &Decimal::parse("2000").unwrap(),
                &balances,
                "entry-1",
            )
            .unwrap_err();
        assert!(matches!(
            error,
            OrderSubmitError::Validation(OrderValidationError::NotionalBelowMinimum)
        ));
    }

    #[test]
    fn query_and_cancel_use_client_order_id_without_resubmission() {
        let body = r#"{"symbol":"ETHUSDT","orderId":42,"clientOrderId":"entry-1","status":"NEW","executedQty":"0","cummulativeQuoteQty":"0","fills":[]}"#;
        let (client, server) = mock_request(body.to_owned());
        let symbol = SymbolId::parse("ETH/USDT").unwrap();
        assert_eq!(
            client
                .query_order(&symbol, None, Some("entry-1"))
                .unwrap()
                .status,
            OrderStatus::New
        );
        assert!(server.join().unwrap().contains("origClientOrderId=entry-1"));

        let (client, server) = mock_request(body.to_owned());
        assert_eq!(
            client.cancel_order(&symbol, "entry-1").unwrap().order_id,
            42
        );
        assert!(server.join().unwrap().starts_with("DELETE /v3/order?"));
    }

    #[test]
    fn my_trades_returns_exchange_fill_commission_and_identity_fields() {
        let body = r#"[{"symbol":"ETHUSDT","id":7,"orderId":44,"price":"2000","qty":"0.1","quoteQty":"200","commission":"0.0001","commissionAsset":"ETH","time":123,"isBuyer":true,"isMaker":false,"isBestMatch":true}]"#;
        let (client, server) = mock_request(body.to_owned());
        let trades = client
            .my_trades(&SymbolId::parse("ETH/USDT").unwrap(), 44)
            .unwrap();
        let request = server.join().unwrap();
        assert!(request.contains("GET /v3/myTrades?"));
        assert!(request.contains("orderId=44"));
        assert_eq!(trades[0].id, 7);
        assert_eq!(trades[0].commission_asset, "ETH");
        assert!(trades[0].is_buyer);
    }

    #[test]
    fn account_free_balance_is_exact_exchange_text() {
        let account: AccountInfo = serde_json::from_str(
            r#"{"canTrade":true,"balances":[{"asset":"USDT","free":"123.4500","locked":"0"}]}"#,
        )
        .unwrap();
        assert_eq!(account.free_balance("USDT"), Some("123.4500"));
        assert_eq!(account.free_balance("ETH"), None);
    }

    #[test]
    fn exchange_info_remains_a_public_testnet_request() {
        let body = r#"{"symbols":[{"symbol":"ETHUSDT","status":"TRADING","baseAsset":"ETH","quoteAsset":"USDT","filters":[]}]}"#;
        let (client, server) = mock_request(body.to_owned());
        let info = client
            .exchange_info(Some(&SymbolId::parse("ETH/USDT").unwrap()))
            .unwrap();
        let request = server.join().unwrap();
        assert!(request.starts_with("GET /v3/exchangeInfo?symbol=ETHUSDT"));
        assert!(!request.contains("signature="));
        assert_eq!(info.symbols[0].base_asset, "ETH");
    }

    #[test]
    fn order_models_parse_actual_fill_fields_and_reject_unknown_status() {
        let response: OrderResponse = serde_json::from_str(r#"{"symbol":"ETHUSDT","orderId":42,"clientOrderId":"abc","status":"PARTIALLY_FILLED","executedQty":"0.2","cummulativeQuoteQty":"400","fills":[{"price":"2000","qty":"0.2","commission":"0.2","commissionAsset":"USDT","tradeId":9}]}"#).unwrap();
        assert_eq!(response.status, OrderStatus::PartiallyFilled);
        assert_eq!(response.fills[0].trade_id, 9);
        assert_eq!(response.cumulative_quote_qty, "400");
        assert!(serde_json::from_str::<OrderStatus>("\"FUTURE_STATUS\"").is_err());
    }

    #[test]
    fn authentication_errors_are_not_retried() {
        let (client, server) = mock_sequence(vec![(
            401,
            r#"{"code":-2015,"msg":"Invalid API-key, IP, or permissions for action."}"#.to_owned(),
        )]);
        let error = client.account().unwrap_err();
        assert!(error.is_auth_error());
        assert!(!error.is_transient());
        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 1, "an auth failure must not be retried");
    }

    #[test]
    fn permanent_api_errors_are_not_retried() {
        let (client, server) = mock_sequence(vec![(
            400,
            r#"{"code":-2010,"msg":"Account has insufficient balance for requested action."}"#
                .to_owned(),
        )]);
        let error = client.account().unwrap_err();
        assert_eq!(error.code(), Some(-2010));
        assert!(!error.is_transient());
        assert_eq!(server.join().unwrap().len(), 1);
    }

    #[test]
    fn signed_get_retries_rate_limit_then_succeeds() {
        let (client, server) = mock_sequence(vec![
            (
                429,
                r#"{"code":-1003,"msg":"Too many requests"}"#.to_owned(),
            ),
            (200, r#"{"canTrade":true,"balances":[]}"#.to_owned()),
        ]);
        let account = client.account().unwrap();
        assert!(account.can_trade);
        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests
            .iter()
            .all(|request| request.starts_with("GET /v3/account?")));
    }

    #[test]
    fn timestamp_error_resynchronizes_and_retries_read_only_request() {
        let (client, server) = mock_sequence(vec![
            (
                400,
                r#"{"code":-1021,"msg":"Timestamp for this request is outside of the recvWindow."}"#
                    .to_owned(),
            ),
            (200, r#"{"serverTime":1700000000000}"#.to_owned()),
            (
                200,
                r#"{"canTrade":true,"balances":[]}"#.to_owned(),
            ),
        ]);
        assert!(client.account().unwrap().can_trade);
        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 3);
        assert!(requests[0].starts_with("GET /v3/account?"));
        assert!(requests[1].starts_with("GET /v3/time"));
        assert!(requests[2].starts_with("GET /v3/account?"));
    }

    #[test]
    fn signed_post_is_never_retried_after_a_server_error() {
        use std::time::Instant;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut data = [0; 4096];
            let size = stream.read(&mut data).unwrap();
            let request = String::from_utf8_lossy(&data[..size]).to_string();
            let body =
                r#"{"code":-1007,"msg":"Timeout waiting for response from backend server."}"#;
            let response = format!(
                "HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
            listener.set_nonblocking(true).unwrap();
            let deadline = Instant::now() + Duration::from_millis(400);
            let mut extra_connections = 0;
            while Instant::now() < deadline {
                match listener.accept() {
                    Ok(_) => extra_connections += 1,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(20));
                    }
                    Err(_) => break,
                }
            }
            (request, extra_connections)
        });
        let credentials =
            TestnetCredentials::new("public-test-key".to_owned(), "not-a-real-secret".to_owned())
                .unwrap();
        let client =
            BinanceTestnetClient::with_base_url(credentials, format!("http://{addr}")).unwrap();
        let error = client
            .market_order(
                &SymbolId::parse("ETH/USDT").unwrap(),
                Side::Buy,
                "0.1",
                "entry-1",
            )
            .unwrap_err();
        assert!(matches!(error, TestnetError::Http { status: 500, .. }));
        let (request, extra_connections) = handle.join().unwrap();
        assert!(request.starts_with("POST /v3/order?"));
        assert_eq!(extra_connections, 0);
    }

    #[test]
    fn authentication_and_rate_limit_errors_are_classified_with_guidance() {
        let (client, server) = mock_sequence(vec![(
            401,
            r#"{"code":-2015,"msg":"Invalid API-key, IP, or permissions for action."}"#.to_owned(),
        )]);
        let error = client.account().unwrap_err();
        assert!(error.is_auth_error());
        assert_eq!(error.code(), Some(-2015));
        assert!(error.guidance().contains("BINANCE_TESTNET_API_KEY"));
        server.join().unwrap();

        let rate = TestnetError::Http {
            status: 429,
            code: Some(-1003),
            message: "Too many requests".to_owned(),
        };
        assert!(rate.is_rate_limit());
        assert!(rate.is_transient());
        assert!(rate.guidance().contains("rate limit"));
    }

    #[test]
    fn credentials_are_trimmed_before_they_reach_the_header() {
        let credentials = TestnetCredentials::new(
            " public-test-key \r\n".to_owned(),
            " not-a-real-secret\n".to_owned(),
        )
        .unwrap();
        let (client, server) =
            mock_with_credentials(credentials, r#"{"canTrade":true,"balances":[]}"#.to_owned());
        client.account().unwrap();
        let request = server.join().unwrap();
        assert!(request
            .to_ascii_lowercase()
            .contains("x-mbx-apikey: public-test-key\r\n"));
        assert!(!request.contains("not-a-real-secret"));
        assert!(TestnetCredentials::new(" \n".to_owned(), "secret".to_owned()).is_err());
    }

    #[test]
    fn credentials_with_control_or_non_ascii_bytes_are_rejected_before_transport() {
        for rejected in [
            "public\x0btest-key",
            "public\ntest-key",
            "public\rtest-key",
            "p\u{00e9}blic-key",
            "\u{feff}public-key",
        ] {
            let error = match TestnetCredentials::new(rejected.to_owned(), "secret".to_owned()) {
                Err(error) => error,
                Ok(_) => panic!("unusable key must be rejected before a request is built"),
            };
            match &error {
                TestnetError::InvalidCredentials(message) => {
                    assert!(message.contains("BINANCE_TESTNET_API_KEY"), "{message}");
                }
                other => panic!("expected InvalidCredentials, got {other:?}"),
            }
            assert!(error.guidance().contains("dashboard"));
        }
        let error = match TestnetCredentials::new("key".to_owned(), "sec\x00ret".to_owned()) {
            Err(error) => error,
            Ok(_) => panic!("unusable secret must be rejected"),
        };
        match &error {
            TestnetError::InvalidCredentials(message) => {
                assert!(message.contains("BINANCE_TESTNET_API_SECRET"), "{message}");
            }
            other => panic!("expected InvalidCredentials, got {other:?}"),
        }
        // Surrounding whitespace is still trimmed rather than rejected.
        assert!(TestnetCredentials::new(" key \r\n".to_owned(), " secret ".to_owned()).is_ok());
    }

    #[test]
    fn account_fingerprint_is_stable_non_secret_and_key_specific() {
        let first = TestnetCredentials::new(
            " public-test-key \r\n".to_owned(),
            "not-a-real-secret".to_owned(),
        )
        .unwrap();
        let trimmed =
            TestnetCredentials::new("public-test-key".to_owned(), "not-a-real-secret".to_owned())
                .unwrap();
        let other = TestnetCredentials::new(
            "public-test-key-2".to_owned(),
            "not-a-real-secret".to_owned(),
        )
        .unwrap();

        let fingerprint = first.account_fingerprint();
        assert_eq!(fingerprint, trimmed.account_fingerprint());
        assert_ne!(fingerprint, other.account_fingerprint());
        assert_eq!(fingerprint.len(), 32);
        assert!(fingerprint
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)));
        assert!(!fingerprint.contains("public-test-key"));
        assert!(!fingerprint.contains("not-a-real-secret"));
    }

    #[test]
    fn request_build_failures_keep_their_cause_and_are_not_transient() {
        let failure = reqwest::blocking::Client::new()
            .get("https://testnet.binance.vision/api/v3/account")
            .header("X-MBX-APIKEY", "\u{0b}")
            .send()
            .expect_err("an illegal header value must fail before any transport");
        assert!(failure.is_builder());
        let mapped = transport_error(failure);
        match &mapped {
            TestnetError::RequestBuild(message) => {
                assert!(message.starts_with("builder error"), "{message}");
                assert!(
                    message.len() > "builder error".len(),
                    "the source chain must be preserved: {message}"
                );
            }
            other => panic!("expected a request-build error, got {other:?}"),
        }
        assert!(!mapped.is_transient());
        assert!(mapped.guidance().contains("printable ASCII"));
    }

    #[test]
    fn production_and_untrusted_bases_are_rejected() {
        let credentials = || {
            TestnetCredentials::new("public-test-key".to_owned(), "not-a-real-secret".to_owned())
                .unwrap()
        };
        assert!(BinanceTestnetClient::with_base_url(
            credentials(),
            "https://api.binance.com".to_owned()
        )
        .is_err());
        assert!(BinanceTestnetClient::with_base_url(
            credentials(),
            "https://testnet.binance.vision.evil.example/api".to_owned()
        )
        .is_err());
        assert!(BinanceTestnetClient::with_base_url(
            credentials(),
            "http://127.0.0.1:12345".to_owned()
        )
        .is_ok());
    }

    #[test]
    fn authenticated_client_does_not_follow_redirects() {
        let evil = TcpListener::bind("127.0.0.1:0").unwrap();
        evil.set_nonblocking(true).unwrap();
        let evil_addr = evil.local_addr().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut data = [0; 4096];
            let _ = stream.read(&mut data).unwrap();
            let response = format!(
                "HTTP/1.1 302 Found\r\nLocation: http://{evil_addr}/v3/account\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(response.as_bytes()).unwrap();
        });
        let credentials =
            TestnetCredentials::new("public-test-key".to_owned(), "not-a-real-secret".to_owned())
                .unwrap();
        let client =
            BinanceTestnetClient::with_base_url(credentials, format!("http://{addr}")).unwrap();
        let error = client.account().unwrap_err();
        assert!(matches!(error, TestnetError::Http { status: 302, .. }));
        server.join().unwrap();

        // The redirect target must never receive a connection carrying the key.
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(300);
        while std::time::Instant::now() < deadline {
            match evil.accept() {
                Ok(_) => panic!("authenticated client followed a redirect"),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(std::time::Duration::from_millis(20));
                }
                Err(_) => break,
            }
        }
    }
}

