//! `network.rs` — Central Network Coordinator Pipeline for Dosh-Browser.
//!
//! Integrates all network capabilities into an orchestrated, agent-grade pipeline:
//! 1. SSRF & Private IP Guard (`IpFilter`)
//! 2. SafeBrowsing & Malicious Host Filtering
//! 3. Tor / .onion Address Refusal
//! 4. Third-Party Tracker & Ad Blocking (`TrackerGraph`)
//! 5. RFC 9309 Robots.txt Compliance (`RobotsStore`)
//! 6. Origin Rate Limiting via GCRA Leaky Bucket (`RateLimiter`)
//! 7. W3C Cross-Origin Resource Sharing (`CorsGate` & `CorsStore`)
//! 8. RFC 9111 HTTP Cache with SQLite Persistence (`SqliteCache`)
//! 9. Concurrent Request Coalescing (`SingleFlight`)
//! 10. RFC 9421 Cryptographic Bot Authentication (`WebBotAuth`)
//! 11. Causal Network Ledger & Telemetry (`NetworkLedger`)
//! 12. HTTP/2 Transport with Chrome 124 TLS matching (`reqwest`)

use crate::cache::{now_secs, CacheEntry};
use crate::cache_sqlite::SqliteCache;
use crate::cors::{CorsDecision, CorsError, CorsGate};
use crate::fetch::{classify, decode_body, navigate_headers, FetchResult};
use crate::ip_filter::{IpFilter, IpFilterError};
use crate::onion::onion_refusal;
use crate::rate_limiter::RateLimiter;
use crate::robots::RobotsStore;
use crate::safebrowsing::is_blocked_host;
// CookieStore brings Jar::cookies() into scope for the parity cookie fold.
use reqwest::cookie::CookieStore as _;
use crate::singleflight::SingleFlight;
use crate::telemetry::{NetworkLedger, NetworkRecord, SealedRequest};
use crate::trackers::TrackerGraph;
use crate::web_bot_auth::{sign_request, BotAuthConfig};

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use url::Url;

/// Configuration for the unified NetworkEngine.
#[derive(Clone)]
pub struct NetworkConfig {
    pub block_private_ips: bool,
    pub enable_rate_limiting: bool,
    pub rate_limit_interval_ms: u64,
    pub rate_limit_burst: u32,
    pub enable_cache: bool,
    pub enable_robots: bool,
    pub enable_tracker_blocking: bool,
    pub bot_auth: Option<BotAuthConfig>,
    pub max_bytes: usize,
    pub user_agent: String,
}

/// Body-size ceiling for a single response.
///
/// Real-world bundles routinely exceed 10 MB — the Labour portal's React build
/// is 12 MB — and a cap that low cut the source off mid-expression, so the
/// page's own JavaScript never ran and the SPA stayed on its <noscript> text.
/// Defaults to 64 MB and is configurable so a hermetic test can pin it down.
pub fn configured_max_body_bytes() -> usize {
    std::env::var("WR_MAX_BODY_BYTES")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(64 * 1024 * 1024)
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            block_private_ips: true,
            enable_rate_limiting: true,
            rate_limit_interval_ms: 50,
            rate_limit_burst: 5,
            enable_cache: true,
            enable_robots: false,
            enable_tracker_blocking: true,
            bot_auth: None,
            max_bytes: configured_max_body_bytes(),
            user_agent: crate::persona::PERSONA_UA.to_string(),
        }
    }
}

/// Request descriptor for the network pipeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkRequest {
    pub url: String,
    pub method: String,
    pub headers: HashMap<String, String>,
    pub body: Option<String>,
    /// D1: multipart/form-data payload (file uploads). When present the
    /// dispatch builds a reqwest multipart form — exact bytes, no
    /// lossy string round-trip.
    pub multipart: Option<MultipartPayload>,
    pub client_origin: Option<String>,
    pub caused_by: Option<String>,
    pub is_subresource: bool,
    /// A document NAVIGATION (iframe document load, form submission). Real
    /// browsers do not CORS-gate navigations — a cross-origin iframe loads
    /// without Access-Control-Allow-Origin (every captcha/embed widget
    /// depends on this), and a form POST to another origin is not a CORS
    /// response check. CORS applies to fetch()/XHR subresources, not to
    /// document loads. SSRF, mixed-content, and tracker gates still apply.
    pub is_navigation: bool,
    /// Sanitized JS call-site hint for the launch point (N9).
    pub initiator_stack: Vec<String>,
}

/// A multipart/form-data part carrying raw file bytes (D1).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MultipartFile {
    pub field: String,
    pub filename: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

/// The multipart payload: text fields + file parts.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MultipartPayload {
    pub fields: Vec<(String, String)>,
    pub files: Vec<MultipartFile>,
}

impl MultipartPayload {
    /// The exact wire size (fields + file bytes + framing) — the ledger
    /// records this so the upload's size is observable without the body.
    pub fn wire_bytes(&self) -> usize {
        let mut n = 0usize;
        for (k, v) in &self.fields {
            n += k.len() + v.len() + 160; // boundary/disposition framing
        }
        for f in &self.files {
            n += f.field.len() + f.filename.len() + f.mime.len() + 200 + f.bytes.len();
        }
        n + 40
    }
}

impl NetworkRequest {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_string(),
            method: "GET".to_string(),
            headers: HashMap::new(),
            body: None,
            multipart: None,
            client_origin: None,
            caused_by: None,
            is_subresource: false,
            is_navigation: false,
            initiator_stack: Vec::new(),
        }
    }
}

/// Pipeline error categories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworkError {
    InvalidUrl(String),
    BlockedSsrf(IpFilterError),
    BlockedOnion(String),
    BlockedMaliciousHost(String),
    BlockedTracker(String),
    BlockedRobots(String),
    BlockedCors(CorsError),
    HttpTransport(String),
}

impl std::fmt::Display for NetworkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidUrl(u) => write!(f, "Network error: Invalid URL: {}", u),
            Self::BlockedSsrf(e) => write!(f, "Network error: Blocked by SSRF filter: {}", e),
            Self::BlockedOnion(msg) => write!(f, "Network error: Blocked .onion address: {}", msg),
            Self::BlockedMaliciousHost(h) => write!(f, "Network error: Blocked malicious host: {}", h),
            Self::BlockedTracker(e) => write!(f, "Network error: Blocked tracker: {}", e),
            Self::BlockedRobots(r) => write!(f, "Network error: Blocked by robots.txt: {}", r),
            Self::BlockedCors(c) => write!(f, "Network error: CORS violation: {}", c),
            Self::HttpTransport(e) => write!(f, "Network error: HTTP transport failure: {}", e),
        }
    }
}

impl std::error::Error for NetworkError {}

/// Central Network Coordinator for Dosh-Browser.
/// The ordered-jar record (H1b / topic 01 §4-§5.4). The reqwest Jar cannot
/// be iterated, so the parity lane keeps a parallel, ORDERED store; the
/// Cookie header it emits follows RFC 6265 §5.4: longer paths first,
/// older cookies first.
#[derive(Clone, Debug)]
pub struct OrderedCookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub created_ms: u64,
}

#[derive(Clone)]
pub struct NetworkEngine {
    pub config: NetworkConfig,
    client: Client,
    pub cookie_jar: Arc<reqwest::cookie::Jar>,
    /// H1b: the parity lane (WR_TLS=parity + the tls-parity feature). When
    /// armed, dispatch goes through the wreq Chrome-146 client with the
    /// persona headers and the §5.4-ordered Cookie adapter.
    #[cfg(feature = "tls-parity")]
    pub parity_client: Option<wreq::Client>,
    /// The ordered cookie store the parity adapter reads (the reqwest Jar
    /// is not iterable; this store is updated at every set_cookie).
    pub ordered_jar: std::sync::Arc<tokio::sync::Mutex<Vec<OrderedCookie>>>,
    /// Retry client with `danger_accept_invalid_certs(true)`, used only for
    /// requests to hosts listed in `WEBRESEARCH_TLS_PROCEED_HOSTS` (an explicit
    /// operator decision; recorded in the network ledger as proceeded-unverified).
    insecure_client: Option<Client>,
    /// DevTools-style network throttling: every dispatch sleeps this long
    /// before send. None = normal speed.
    pub throttle: std::sync::Arc<tokio::sync::Mutex<Option<std::time::Duration>>>,
    pub ip_filter: IpFilter,
    pub rate_limiter: RateLimiter,
    pub singleflight: SingleFlight<FetchResult, String>,
    pub robots: RobotsStore,
    pub cors: CorsGate,
    pub cache: SqliteCache,
    pub trackers: Arc<TrackerGraph>,
    pub ledger: Arc<Mutex<NetworkLedger>>,
}

impl Default for NetworkEngine {
    fn default() -> Self {
        Self::new(NetworkConfig::default())
    }
}

/// SSRF-safe DNS resolver: resolves via tokio::net::lookup_host and vets
/// EVERY resolved address against the IpFilter before the connector can dial
/// it. This closes the DNS-rebinding TOCTOU (the old check-time resolution
/// and the connect-time resolution were separate lookups — a short-TTL A
/// record could pass the check and rebind by the connect). Any blocked
/// address rejects the whole resolution: a rebinding DNS that mixes public
/// and private answers must not let the connector pick the private one.
pub struct FilteredResolver {
    pub filter: IpFilter,
}

impl reqwest::dns::Resolve for FilteredResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        let filter = self.filter.clone();
        Box::pin(async move {
            let addrs: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?
                .collect();
            for sa in &addrs {
                if let Err(e) = filter.is_ip_allowed(sa.ip()) {
                    return Err(Box::new(e) as Box<dyn std::error::Error + Send + Sync>);
                }
            }
            let iter: Box<dyn Iterator<Item = std::net::SocketAddr> + Send> =
                Box::new(addrs.into_iter());
            Ok(iter)
        })
    }
}

/// Build the per-hop SSRF redirect policy: every redirect target is
/// re-checked against the IpFilter before the hop is followed. The default
/// reqwest policy (`limited(10)`) NEVER re-enters the caller's pipeline, so a
/// 302 to a private/metadata IP bypassed the request-time check entirely —
/// this closes the redirect-hop bypass (page-drivable today before this fix).
fn ssrf_redirect_policy(filter: IpFilter) -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(move |attempt| {
        if let Err(e) = filter.check_url(attempt.url()) {
            return attempt.error(format!("SSRF: redirect hop blocked: {e}"));
        }
        // Allowed hops keep the default 10-redirect limit.
        reqwest::redirect::Policy::limited(10).redirect(attempt)
    })
}

impl NetworkEngine {
    /// Initialize a new NetworkEngine with the given configuration.
    pub fn new(config: NetworkConfig) -> Self {
        let cookie_jar = Arc::new(reqwest::cookie::Jar::default());
        let ip_filter = IpFilter::new(config.block_private_ips);
        let resolver = Arc::new(FilteredResolver { filter: ip_filter.clone() });
        let redirect = ssrf_redirect_policy(ip_filter.clone());
        // The protected client must build; a silent fallback to an unprotected
        // Client::new() would quietly drop the SSRF resolver and redirect
        // policy — exactly the silent-protection-loss class this engine forbids.
        let client = Client::builder()
            .cookie_provider(Arc::clone(&cookie_jar))
            .dns_resolver(resolver.clone())
            .redirect(redirect)
            .build()
            .expect("protected reqwest client must build");

        // Build an accept-invalid-certs fallback client only when the operator
        // has explicitly listed proceed hosts. Per-request host matching is
        // delegated to tls_policy::decision_for_host at dispatch time.
        // The insecure lane keeps the SAME SSRF resolver + redirect policy —
        // invalid-cert proceeding is a TLS decision, not an SSRF carve-out.
        let insecure_client = if std::env::var("WEBRESEARCH_TLS_PROCEED_HOSTS").is_ok() {
            Client::builder()
                .cookie_provider(Arc::clone(&cookie_jar))
                .dns_resolver(resolver.clone())
                .redirect(ssrf_redirect_policy(ip_filter.clone()))
                .danger_accept_invalid_certs(true)
                .build()
                .ok()
        } else {
            None
        };
        // H1b: the parity selection is LOUD on both sides of the feature
        // gate: armed + feature → the wreq Chrome-146 client is the
        // engine's dispatch lane; selected without the feature → the
        // constructor REFUSES (topic 01 §7: never silently serve the
        // default lane under a parity selection).
        #[cfg(feature = "tls-parity")]
        let parity_client = if std::env::var("WR_TLS").as_deref() == Ok("parity") {
            Some(crate::parity::parity::client()
                .expect("WR_TLS=parity selected but the parity client failed to build"))
        } else {
            None
        };
        #[cfg(not(feature = "tls-parity"))]
        if std::env::var("WR_TLS").as_deref() == Ok("parity") {
            panic!(
                "WR_TLS=parity selected but this binary lacks the tls-parity feature \
                 (build with --features tls-parity); refusing to serve the default \
                 lane under a parity selection"
            );
        }
        let throttle: std::sync::Arc<tokio::sync::Mutex<Option<std::time::Duration>>> = std::sync::Arc::new(tokio::sync::Mutex::new(None));
        let rate_limiter = RateLimiter::new(
            config.rate_limit_interval_ms,
            config.rate_limit_burst,
        );
        let singleflight = SingleFlight::new();
        let robots = RobotsStore::new();
        let cors = CorsGate::new();
        let cache = SqliteCache::new(None).expect("Failed to initialize SQLite cache");
        let trackers = Arc::new(TrackerGraph::new());
        // Shared with the owning Session (same Arc): 1000 records so the
        // shell's `net` view keeps the deep history it always documented.
        let ledger = Arc::new(Mutex::new(NetworkLedger::new(1000, true)));

        Self {
            config,
            client,
            cookie_jar,
            #[cfg(feature = "tls-parity")]
            parity_client,
            ordered_jar: std::sync::Arc::new(tokio::sync::Mutex::new(Vec::new())),
            insecure_client,
            throttle,
            ip_filter,
            rate_limiter,
            singleflight,
            robots,
            cors,
            cache,
            trackers,
            ledger,
        }
    }

    /// Inject raw cookie header string for a URL into the live HTTP/2 cookie jar
    /// AND the ordered store the parity adapter reads (H1b §4).
    /// DevTools network throttling: the artificial per-dispatch delay.
    pub async fn set_throttle(&self, d: Option<std::time::Duration>) {
        *self.throttle.lock().await = d;
    }

    pub async fn set_cookie(&self, cookie_str: &str, url: &Url) {
        let sanitized = Self::sanitize_cookie_for_jar(cookie_str);
        self.cookie_jar.add_cookie_str(&sanitized, url);
        self.record_ordered_cookie(cookie_str, url).await;
    }

    /// The ordered-store side of set_cookie: parse the Set-Cookie pair and
    /// record (or delete on expiry) with RFC 6265 §5.4 ordering metadata.
    pub async fn record_ordered_cookie(&self, cookie_str: &str, url: &Url) {
        let mut parts = cookie_str.split(';');
        let kv = parts.next().unwrap_or("");
        let eq = kv.find('=').unwrap_or(kv.len());
        let name = kv[..eq].trim().to_string();
        let value = kv[eq.min(kv.len())..].trim_start_matches('=').to_string();
        if name.is_empty() {
            return;
        }
        let mut domain = String::new();
        let mut path = String::new();
        let mut expired = false;
        for p in parts {
            let pl = p.trim();
            let low = pl.to_ascii_lowercase();
            if let Some(d) = low.strip_prefix("domain=") {
                domain = d.to_string();
            } else if let Some(pa) = low.strip_prefix("path=") {
                path = pa.to_string();
            } else if low.starts_with("expires=") || low.starts_with("max-age=") {
                let v = pl.split('=').nth(1).unwrap_or("");
                if v.contains("1970") || v.trim() == "0" || v.trim() == "-1" {
                    expired = true;
                }
            }
        }
        if domain.is_empty() {
            domain = url.host_str().unwrap_or("").to_string();
        }
        if path.is_empty() {
            path = "/".to_string();
        }
        let mut jar = self.ordered_jar.lock().await;
        jar.retain(|c| !(c.name == name && c.domain == domain && c.path == path));
        if !expired {
            jar.push(OrderedCookie {
                name,
                value,
                domain,
                path,
                created_ms: crate::telemetry::epoch_ms_f64() as u64,
            });
        }
    }

    /// RFC 6265 §5.4 Cookie header for a URL from the ORDERED store:
    /// domain+path matched cookies, longest path first, oldest first.
    ///
    /// The reqwest jar is folded in as the existence authority (H1b §4
    /// coherence): page-JS `document.cookie` writes land there through
    /// the session drain, and JS deletions remove them. Ordered entries
    /// whose name no longer exists there must not ride; reqwest-jar
    /// cookies missing from the ordered store (page writes) append after
    /// the §5.4-ordered ones so the parity lane never DROPS a cookie the
    /// default lane would send (a challenge-minted aws-waf-token /
    /// datadome cookie silently vanishing is exactly that class).
    /// Strip attributes reqwest's RFC 6265 parser does not know
    /// (`Partitioned`, `Priority`): one unknown attribute makes the parser
    /// REJECT the whole Set-Cookie string silently — the CF challenge's
    /// `cf_clearance=...; Path=/; Secure; SameSite=None; Partitioned` never
    /// reached the jar this way, so the cleared request re-challenged.
    /// The attributes still live in the seam store (the page-visible jar);
    /// this only sanitizes the HTTP-lane copy.
    pub fn sanitize_cookie_for_jar(raw: &str) -> String {
        let mut parts: Vec<&str> = Vec::new();
        for (i, seg) in raw.split(';').enumerate() {
            let t = seg.trim();
            if i > 0 {
                let name = t.split('=').next().unwrap_or("").trim().to_ascii_lowercase();
                if name == "partitioned" || name == "priority" {
                    continue;
                }
            }
            parts.push(t);
        }
        parts.join("; ")
    }

    pub async fn cookie_header_for(&self, url: &Url) -> Option<String> {
        let host = url.host_str().unwrap_or("").to_lowercase();
        let path = url.path().to_string();
        let reqwest_pairs: Vec<(String, String)> = self
            .cookie_jar
            .cookies(url)
            .and_then(|h| h.to_str().ok().map(|s| s.to_string()))
            .map(|s| {
                s.split(';')
                    .filter_map(|p| {
                        let t = p.trim();
                        t.split_once('=')
                            .map(|(n, v)| (n.trim().to_string(), v.trim().to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let jar = self.ordered_jar.lock().await;
        let mut matched: Vec<&OrderedCookie> = jar
            .iter()
            .filter(|c| {
                let d = c.domain.trim_start_matches('.').to_lowercase();
                (d.is_empty() || host == d || host.ends_with(&format!(".{d}")))
                    && (path.starts_with(&c.path) || c.path == "/")
                    // Existence authority: a cookie deleted by page JS
                    // (or by a Max-Age=0 response) is gone from the reqwest
                    // jar — the ordered copy must not resurrect it.
                    && reqwest_pairs.iter().any(|(n, _)| n == &c.name)
            })
            .collect();
        if matched.is_empty() && reqwest_pairs.is_empty() {
            return None;
        }
        matched.sort_by(|a, b| {
            b.path.len().cmp(&a.path.len()).then(a.created_ms.cmp(&b.created_ms))
        });
        let mut pairs: Vec<(String, String)> = matched
            .iter()
            .map(|c| (c.name.clone(), c.value.clone()))
            .collect();
        // Page-written cookies (document.cookie → drain → reqwest jar)
        // ride after the server-set §5.4-ordered ones, deduped by name.
        for (n, v) in &reqwest_pairs {
            if !pairs.iter().any(|(pn, _)| pn == n) {
                pairs.push((n.clone(), v.clone()));
            }
        }
        Some(
            pairs
                .iter()
                .map(|(n, v)| format!("{}={}", n, v))
                .collect::<Vec<_>>()
                .join("; "),
        )
    }

    /// Primary entry point: process a request through the full network pipeline.
    pub async fn fetch(&self, mut req: NetworkRequest) -> Result<FetchResult, NetworkError> {
        // 0. Request rule engine (mock / block / redirect — Audit P1-06):
        // Check operator-configured `net.rule` rules before network dispatch.
        let matched_rule = {
            let ledger = self.ledger.lock().await;
            ledger.match_rule(&req.url).cloned()
        };
        if let Some(rule) = matched_rule {
            match rule.action.as_str() {
                "block" => {
                    let mut ledger = self.ledger.lock().await;
                    ledger.append(NetworkRecord {
                        source: "rule_block".into(),
                        url: req.url.clone(),
                        method: req.method.clone(),
                        status: None,
                        request_headers: req.headers.clone(),
                        state: "blocked_by_rule".into(),
                        network_sent: Some(false),
                        caused_by: req.caused_by.clone(),
                        initiator_stack: req.initiator_stack.clone(),
                        ..Default::default()
                    });
                    return Err(NetworkError::HttpTransport(format!(
                        "blocked by rule #{} ({})",
                        rule.id, rule.pattern
                    )));
                }
                "mock" => {
                    let mut resp_headers = HashMap::new();
                    resp_headers.insert("content-type".to_string(), rule.content_type.clone());
                    let sealed = SealedRequest {
                        record_id: 0,
                        url: req.url.clone(),
                        method: req.method.clone(),
                        headers: req.headers.clone(),
                        body: req.body.clone().unwrap_or_default().into_bytes(),
                        response_body: rule.body.as_bytes().to_vec(),
                        content_type: rule.content_type.clone(),
                    };
                    let mut ledger = self.ledger.lock().await;
                    let capture = ledger.capture_bodies;
                    ledger.append_with_sealed(
                        NetworkRecord {
                            source: "rule_mock".into(),
                            url: req.url.clone(),
                            method: req.method.clone(),
                            status: Some(rule.status),
                            content_type: rule.content_type.clone(),
                            bytes: rule.body.len(),
                            request_headers: req.headers.clone(),
                            response_headers: resp_headers.clone(),
                            response_body: if capture { Some(rule.body.clone()) } else { None },
                            state: "complete".into(),
                            network_sent: Some(false),
                            caused_by: req.caused_by.clone(),
                            initiator_stack: req.initiator_stack.clone(),
                            ..Default::default()
                        },
                        Some(sealed),
                    );
                    drop(ledger);
                    let kind = classify(&rule.content_type).to_string();
                    return Ok(FetchResult {
                        url: req.url.clone(),
                        final_url: req.url,
                        status: rule.status,
                        content_type: rule.content_type,
                        headers: resp_headers,
                        kind,
                        body: rule.body,
                        truncated: false,
                    raw: Vec::new(),
                    });
                }
                "redirect" if !rule.redirect_url.is_empty() => {
                    req.url = rule.redirect_url;
                }
                _ => {}
            }
        }

        // 0b. Additive header rules (e.g. W3C Private State Token redemption):
        // ALL matching header rules attach their headers. They never decide
        // disposition — block/mock/redirect above already had their chance,
        // and an origin-wide header rule must not shadow them.
        {
            let ledger = self.ledger.lock().await;
            ledger.apply_header_rules(&req.url, &mut req.headers);
        }

        let parsed_url = Url::parse(&req.url)
            .map_err(|e| NetworkError::InvalidUrl(format!("{}: {}", req.url, e)))?;

        let host = parsed_url
            .host_str()
            .ok_or_else(|| NetworkError::InvalidUrl("Missing host in URL".into()))?;

        // 1. Tor .onion check
        if host.ends_with(".onion") {
            let (_, msg) = onion_refusal(host);
            return Err(NetworkError::BlockedOnion(msg));
        }

        // 2. SafeBrowsing malicious host check
        if is_blocked_host(host) {
            return Err(NetworkError::BlockedMaliciousHost(host.to_string()));
        }

        // 3. SSRF & Private IP check
        if let Err(e) = self.ip_filter.check_url(&parsed_url) {
            return Err(NetworkError::BlockedSsrf(e));
        }

        // 4. Tracker & Ad blocking check for subresources
        if req.is_subresource && self.config.enable_tracker_blocking {
            let context_url = req.client_origin.as_deref().unwrap_or(&req.url);
            let decision = self.trackers.evaluate(&req.url, context_url);
            if decision.status == "BLOCKED" {
                if !decision.surrogate.is_empty() {
                    // Return functional surrogate script
                    return Ok(FetchResult {
                        url: req.url.clone(),
                        final_url: req.url.clone(),
                        status: 200,
                        content_type: "application/javascript".to_string(),
                        headers: HashMap::new(),
                        kind: "other".to_string(),
                        body: decision.surrogate,
                        truncated: false,
                    raw: Vec::new(),
                    });
                }
                return Err(NetworkError::BlockedTracker(decision.entity));
            }
        }

        // 5. Robots.txt policy gate
        if self.config.enable_robots {
            if !self.robots.check_url(&parsed_url, &self.config.user_agent).await {
                return Err(NetworkError::BlockedRobots(format!(
                    "Path {} disallowed for agent",
                    parsed_url.path()
                )));
            }
        }

        // 6. Origin Rate Limiter (GCRA Leaky Bucket)
        if self.config.enable_rate_limiting {
            self.rate_limiter.acquire(host).await;
        }

        // 7. W3C CORS Gate — fetch()/XHR subresources only. Document
        // NAVIGATIONS (iframe loads, form submissions) are not CORS-gated
        // in real browsers; the response check below is skipped the same
        // way.
        if let Some(ref client_origin) = req.client_origin {
            if !req.is_navigation {
                let decision = self
                    .cors
                    .evaluate_request(client_origin, &parsed_url, &req.method, &req.headers)
                    .await;

                match decision {
                    CorsDecision::PreflightRequired { .. } => {
                        // Execute preflight OPTIONS request
                        self.execute_preflight(client_origin, &parsed_url).await?;
                    }
                    CorsDecision::SameOrigin
                    | CorsDecision::SimpleRequest { .. }
                    | CorsDecision::PreflightCached { .. } => {}
                }
            }
        }

        // 8. RFC 9111 HTTP Cache Lookup
        let mut cached_entry: Option<CacheEntry> = None;
        if self.config.enable_cache && req.method.eq_ignore_ascii_case("GET") {
            if let Some(entry) = self.cache.get(&req.url) {
                if entry.is_fresh(None) {
                    let mut ledger = self.ledger.lock().await;
                    ledger.append(NetworkRecord {
                        source: "cache".into(),
                        url: req.url.clone(),
                        method: req.method.clone(),
                        status: Some(entry.status),
                        request_headers: req.headers.clone(),
                        response_headers: entry.resp_headers.clone(),
                        state: "complete".into(),
                        network_sent: Some(false),
                        bytes: entry.body.len(),
                        content_type: entry.resp_headers.get("content-type").cloned().unwrap_or_default(),
                        caused_by: req.caused_by.clone(),
                        initiator_stack: req.initiator_stack.clone(),
                        ..Default::default()
                    });

                    let ct = entry.resp_headers.get("content-type").cloned().unwrap_or_default();
                    let body = decode_body(&entry.body, &ct);
                    let kind = classify(&ct).to_string();

                    return Ok(FetchResult {
                        url: req.url.clone(),
                        final_url: entry.url,
                        status: entry.status,
                        content_type: ct,
                        headers: entry.resp_headers,
                        kind,
                        body,
                        truncated: false,
                    raw: Vec::new(),
                    });
                } else {
                    cached_entry = Some(entry);
                }
            }
        }

        // 9. SingleFlight Request Coalescing & Network Dispatch
        let sf_key = format!("{}:{}", req.method.to_uppercase(), req.url);
        let this = self.clone();
        let req_clone = req.clone();

        self.singleflight
            .execute(&sf_key, move || async move {
                this.dispatch_http_request(req_clone, cached_entry).await
            })
            .await
            .map_err(NetworkError::HttpTransport)
    }

    /// Internal network dispatch for non-cached or coalesced requests.
    async fn dispatch_http_request(
        &self,
        req: NetworkRequest,
        stale_cache: Option<CacheEntry>,
    ) -> Result<FetchResult, String> {
        let mut req_headers = navigate_headers(&req.url);

        // Inject custom user agent
        req_headers.insert(
            "user-agent",
            HeaderValue::from_str(&self.config.user_agent).unwrap_or(HeaderValue::from_static("dosh-browser")),
        );

        // Inject conditional cache validation headers if stale cache entry is available
        if let Some(ref entry) = stale_cache {
            if let Some(etag) = entry.resp_headers.get("etag") {
                if let Ok(val) = HeaderValue::from_str(etag) {
                    req_headers.insert("if-none-match", val);
                }
            }
            if let Some(lm) = entry.resp_headers.get("last-modified") {
                if let Ok(val) = HeaderValue::from_str(lm) {
                    req_headers.insert("if-modified-since", val);
                }
            }
        }

        // Apply caller-supplied headers
        for (k, v) in &req.headers {
            if let (Ok(kh), Ok(vh)) = (HeaderName::try_from(k.as_str()), HeaderValue::try_from(v.as_str())) {
                req_headers.insert(kh, vh);
            }
        }

        // Inject RFC 9421 Bot Authentication Signatures if configured
        if let Some(ref bot_config) = self.config.bot_auth {
            let parsed_url = Url::parse(&req.url).map_err(|e| e.to_string())?;
            let authority = parsed_url.host_str().unwrap_or("");
            if let Ok(signed) = sign_request(bot_config, &req.method, &req.url, authority, None) {
                if let Ok(v) = HeaderValue::from_str(&signed.signature_agent) {
                    req_headers.insert("signature-agent", v);
                }
                if let Ok(v) = HeaderValue::from_str(&signed.signature_input) {
                    req_headers.insert("signature-input", v);
                }
                if let Ok(v) = HeaderValue::from_str(&signed.signature) {
                    req_headers.insert("signature", v);
                }
            }
        }

        // DevTools network throttling: the artificial per-request delay
        // (slow-network emulation). Applies before every dispatch.
        if let Some(d) = *self.throttle.lock().await {
            tokio::time::sleep(d).await;
        }

        // H1b: THE PARITY DISPATCH. When the operator armed WR_TLS=parity
        // (and the tls-parity feature is compiled in), the wreq Chrome-146
        // client SERVES the request: the emulation stack owns the TLS/h2
        // wire shape, the persona headers ride, and the §5.4-ordered Cookie
        // header comes from the ordered jar (never a scrambled order). The
        // response finishes through the SAME shared pipeline — identical
        // ledger, cache, and sealed evidence to the default lane.
        #[cfg(feature = "tls-parity")]
        if self.parity_client.is_some() {
            let pclient = self.parity_client.as_ref().unwrap();
            // Parity redirect loop: the emulation client is one-hop by
            // default; the ENGINE follows redirects itself so that EVERY
            // hop is re-vetted against the IpFilter (the same per-hop
            // SSRF closure the reqwest lane's custom policy provides),
            // every hop's Set-Cookies land in the jars, and the Cookie
            // header is re-folded for the hop's own URL. Bounded at 10
            // (the reqwest lane's limit). 301/302/303 rewrite POST→GET
            // (browser behavior); 307/308 replay method+body verbatim.
            let method_orig = wreq::Method::from_bytes(req.method.as_bytes())
                .map_err(|e| format!("invalid method {}: {e}", req.method))?;
            let mut current_url = req.url.clone();
            let mut current_method = method_orig.clone();
            let mut current_body = req.body.clone();
            let mut redirect_hops = 0usize;
            let t0_p = crate::telemetry::epoch_ms_f64();
            let (wresp, status_p, final_url_p, hop_origin_url) = loop {
                let parsed_cur = Url::parse(&current_url).map_err(|e| e.to_string())?;
                let mut hop_headers = navigate_headers(&current_url);
                hop_headers.insert(
                    "user-agent",
                    HeaderValue::from_str(&self.config.user_agent)
                        .unwrap_or(HeaderValue::from_static("dosh-browser")),
                );
                for (k, v) in &req.headers {
                    // Empty value = explicit "strip this header" marker
                    // (the Chrome reload contract: sec-fetch-user is absent on
                    // script-initiated navigations — MDN).
                    if v.is_empty() {
                        hop_headers.remove(k.as_str());
                        continue;
                    }
                    if let (Ok(kh), Ok(vh)) = (HeaderName::try_from(k.as_str()), HeaderValue::try_from(v.as_str())) {
                        hop_headers.insert(kh, vh);
                    }
                }
                if let Some(ordered) = self.cookie_header_for(&parsed_cur).await {
                    if let (Ok(ck), Ok(cv)) = (
                        wreq::header::HeaderName::from_lowercase(b"cookie"),
                        wreq::header::HeaderValue::from_str(&ordered),
                    ) {
                        hop_headers.insert(ck, cv);
                    }
                }
                // Chrome 146 always sends accept-encoding on every request.
                // The chrome_146 emulation profile includes it only under
                // the emulation-compression feature — if the feature is off,
                // the header silently vanishes from the wire, and a Chrome-UA
                // GET without it is a textbook bot rule (the CF clearance
                // validation sees it as the #1 non-browser signal).
                if !hop_headers.contains_key("accept-encoding") {
                    if let (Ok(ek), Ok(ev)) = (
                        wreq::header::HeaderName::from_lowercase(b"accept-encoding"),
                        wreq::header::HeaderValue::from_str("gzip, deflate, br, zstd"),
                    ) {
                        hop_headers.insert(ek, ev);
                    }
                }
                let mut builder_p = pclient.request(current_method.clone(), current_url.clone());
                // Chrome 146 wire order (measured against the peet echo
                // with the reference curl_cffi chrome146 arm): without the
                // map, explicit headers ride in insertion order and the
                // navigation pair upgrade-insecure-requests/sec-fetch-user
                // lands after `priority` — a shape no real Chrome sends.
                builder_p = builder_p
                    .orig_headers(crate::parity::parity::chrome146_header_order());
                for (hk, hv) in hop_headers.iter() {
                    builder_p = builder_p.header(hk.clone(), hv.clone());
                }
                if let Some(ref b) = current_body {
                    builder_p = builder_p.body(b.clone());
                }
                let wresp = builder_p.send().await.map_err(|e| format!("parity dispatch: {e}"))?;
                let status_p = wresp.status().as_u16();
                let cur_uri = wresp.uri().to_string();
                let is_redirect = matches!(status_p, 301 | 302 | 303 | 307 | 308);
                if is_redirect && redirect_hops < 10 {
                    if let Some(loc) = wresp
                        .headers()
                        .get("location")
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s.to_string())
                    {
                        // Per-hop SSRF vet: a redirect target the filter
                        // refuses is an error, never silently followed.
                        let next = Url::parse(&cur_uri)
                            .and_then(|base| base.join(&loc))
                            .map(|u| u.to_string())
                            .unwrap_or(loc.clone());
                        if let Err(e) = self.ip_filter.check_url(&Url::parse(&next).map_err(|e| e.to_string())?) {
                            return Err(format!("SSRF: parity redirect hop blocked: {e}"));
                        }
                        // Browser redirect semantics: 303 always, and
                        // 301/302 historically, rewrite POST→GET and drop
                        // the body; 307/308 replay verbatim.
                        if matches!(status_p, 301 | 302 | 303) && current_method == wreq::Method::POST {
                            current_method = wreq::Method::GET;
                            current_body = None;
                        }
                        current_url = next;
                        redirect_hops += 1;
                        continue;
                    }
                }
                break (wresp, status_p, cur_uri, current_url.clone());
            };
            // wreq reports the final target as the URI; the engine's own
            // loop followed the hops, so this is the LAST hop's response.
            // Response Set-Cookie harvest: the parity client carries no
            // cookie store, so the engine's jars are updated HERE — the
            // same contract the reqwest lane gets from its cookie_provider
            // (H1b §4: both jars, so §5.4 ordering and page-JS visibility
            // both hold). get_all preserves duplicates the header map
            // would collapse. The hop's origin URL scopes the cookies.
            {
                let parsed_hop = Url::parse(&hop_origin_url).map_err(|e| e.to_string())?;
                let sc_all: Vec<String> = wresp
                    .headers()
                    .get_all("set-cookie")
                    .iter()
                    .filter_map(|v| v.to_str().ok().map(|s| s.to_string()))
                    .collect();
                for sc in &sc_all {
                    self.set_cookie(sc, &parsed_hop).await;
                }
            }
            let mut resp_headers_p: HashMap<String, String> = wresp
                .headers()
                .iter()
                .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
                .collect();
            resp_headers_p.insert("x-webresearch-transport".to_string(), "wreq-parity".to_string());
            // Single-shot body read with the arrival stamp (wreq exposes
            // bytes(), not a chunk stream; the evidence contract keeps the
            // total-byte stamp and the duration).
            let mut arrivals_p: Vec<(usize, f64)> = Vec::new();
            let raw_p: Vec<u8> = wresp.bytes().await.map_err(|e| e.to_string())?.to_vec();
            let now_p = crate::telemetry::epoch_ms_f64();
            arrivals_p.push((raw_p.len(), now_p));
            let ttfb_p = Some(now_p - t0_p);
            return self
                .finish_fetch_result(req, status_p, final_url_p, resp_headers_p, raw_p, arrivals_p, ttfb_p, t0_p, stale_cache)
                .await;
        }

        // Build reqwest request
        let method = req.method.parse().unwrap_or(reqwest::Method::GET);
        let mut builder = self.client.request(method.clone(), &req.url).headers(req_headers.clone());
        if let Some(mp) = req.multipart.as_ref() {
            // D1: file uploads ride multipart/form-data with exact bytes.
            let mut form = reqwest::multipart::Form::new();
            for (k, v) in &mp.fields {
                form = form.text(k.clone(), v.clone());
            }
            for f in &mp.files {
                let part = reqwest::multipart::Part::bytes(f.bytes.clone())
                    .file_name(f.filename.clone())
                    .mime_str(if f.mime.is_empty() { "application/octet-stream" } else { &f.mime })
                    .unwrap_or_else(|_| reqwest::multipart::Part::bytes(Vec::new()));
                form = form.part(f.field.clone(), part);
            }
            builder = builder.multipart(form);
        } else if let Some(ref b) = req.body {
            builder = builder.body(b.clone());
        }

        // TLS proceed intercept: if the primary client fails with a TLS error
        // and the host is explicitly allowed, retry once with the insecure client.
        let parsed = Url::parse(&req.url).map_err(|e| e.to_string())?;
        let host = parsed.host_str().unwrap_or("");
        // N4: timing起点 is the transport dispatch itself.
        let t0_ms = crate::telemetry::epoch_ms_f64();
        let resp = match builder.send().await {
            Ok(r) => r,
            Err(err) => {
                // reqwest's Display prints only the top-level message; rustls/TLS
                // details live in the source chain. Walk it for honest classification.
                let mut err_text = err.to_string();
                let mut src: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(&err);
                while let Some(e) = src {
                    err_text.push_str(&format!(": {}", e));
                    src = e.source();
                }
                if let Some(interstitial) = crate::tls_policy::handle_tls_error(host, &err_text) {
                    if interstitial.decision == "proceed" {
                        let insecure = self.insecure_client
                            .as_ref()
                            .ok_or_else(|| format!("TLS proceed decision but no insecure client available for {}", host))?;
                        let mut builder2 = insecure.request(method, &req.url).headers(req_headers.clone());
                        if let Some(ref b) = req.body {
                            builder2 = builder2.body(b.clone());
                        }
                        let resp2 = builder2.send().await.map_err(|e2| e2.to_string())?;
                        // Attach x-webresearch-tls header to mark the response
                        return self.build_fetch_result(req, resp2, Some(format!("proceeded-unverified:{}", interstitial.kind)), stale_cache, t0_ms).await;
                    }
                }
                return Err(err_text);
            }
        };

        self.build_fetch_result(req, resp, None, stale_cache, t0_ms).await
    }

    /// Common path for building a FetchResult from a successful reqwest Response.
    /// Optionally injects an `x-webresearch-tls` header (e.g. "proceeded-unverified:untrusted-chain").
    async fn build_fetch_result(
        &self,
        req: NetworkRequest,
        resp: reqwest::Response,
        tls_header: Option<String>,
        stale_cache: Option<CacheEntry>,
        t0_ms: f64,
    ) -> Result<FetchResult, String> {
        let status = resp.status().as_u16();
        let final_url = resp.url().as_str().to_string();

        let mut resp_headers: HashMap<String, String> = resp
            .headers()
            .iter()
            .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
            .collect();

        if let Some(tls_val) = tls_header {
            resp_headers.insert("x-webresearch-tls".to_string(), tls_val);
        }

        // ---- N1/N4: chunked body read with real arrival timestamps --------
        let mut raw_bytes: Vec<u8> = Vec::new();
        let mut arrivals: Vec<(usize, f64)> = Vec::new();
        let mut ttfb_ms: Option<f64> = None;
        {
            use futures_util::StreamExt as _;
            let mut chunk_stream = resp;
            while let Some(chunk) = chunk_stream
                .chunk()
                .await
                .map_err(|e| e.to_string())?
            {
                let now = crate::telemetry::epoch_ms_f64();
                if ttfb_ms.is_none() {
                    ttfb_ms = Some(now - t0_ms);
                }
                raw_bytes.extend_from_slice(&chunk);
                arrivals.push((raw_bytes.len(), now));
            }
        }

        self.finish_fetch_result(
            req,
            status,
            final_url,
            resp_headers,
            raw_bytes,
            arrivals,
            ttfb_ms,
            t0_ms,
            stale_cache,
        )
        .await
    }

    /// The SHARED response pipeline (H1b): ledger, sealed evidence, cache,
    /// CORS validation, truncation, kind classification — every transport
    /// (reqwest default, insecure TLS-proceed, wreq parity) finishes here
    /// so a parity request and a default request leave the SAME evidence.
    async fn finish_fetch_result(
        &self,
        req: NetworkRequest,
        status: u16,
        final_url: String,
        mut resp_headers: HashMap<String, String>,
        raw_bytes: Vec<u8>,
        arrivals: Vec<(usize, f64)>,
        ttfb_ms: Option<f64>,
        t0_ms: f64,
        stale_cache: Option<CacheEntry>,
    ) -> Result<FetchResult, String> {
        let content_type = resp_headers
            .get("content-type")
            .cloned()
            .unwrap_or_default();

        // Check for 304 Not Modified
        if status == 304 {
            if let Some(entry) = stale_cache {
                let mut updated = entry.clone();
                updated.stored_at = now_secs();
                self.cache.store(&updated);

                let body = decode_body(&updated.body, &content_type);
                let kind = classify(&content_type).to_string();

                return Ok(FetchResult {
                    url: req.url.clone(),
                    final_url,
                    status: 200,
                    content_type,
                    headers: updated.resp_headers,
                    kind,
                    body,
                    truncated: false,
                    raw: Vec::new(),
                });
            }
        }

        let duration_ms = Some(crate::telemetry::epoch_ms_f64() - t0_ms);
        let truncated = raw_bytes.len() > self.config.max_bytes;
        let body_slice = if truncated {
            &raw_bytes[..self.config.max_bytes]
        } else {
            &raw_bytes[..]
        };

        // Cache response if eligible
        if self.config.enable_cache && status == 200 && req.method.eq_ignore_ascii_case("GET") && !truncated {
            self.cache.store(&CacheEntry {
                url: req.url.clone(),
                status,
                resp_headers: resp_headers.clone(),
                body: raw_bytes.to_vec(),
                stored_at: now_secs(),
                vary: HashMap::new(),
            });
        }

        // Validate CORS headers on response if origin was provided —
        // EXCEPT for document navigations (iframe loads, form submits):
        // real browsers do not CORS-check navigation responses.
        if let Some(ref client_origin) = req.client_origin {
            if !req.is_navigation {
                if !CorsGate::is_same_origin(client_origin, &Url::parse(&req.url).unwrap()) {
                    CorsGate::validate_response(client_origin, false, &resp_headers)
                        .map_err(|e| e.to_string())?;
                }
            }
        }

        // Record in telemetry ledger with sealed (unredacted) transport
        // evidence for authorized replay/decode/reveal, measured timing, and
        // arrival-stamped SSE events.
        {
            let mut sealed = SealedRequest {
                record_id: 0,
                url: req.url.clone(),
                method: req.method.clone(),
                headers: req.headers.clone(),
                body: req.body.clone().unwrap_or_default().into_bytes(),
                response_body: raw_bytes
                    .iter()
                    .take(crate::telemetry::SEALED_MAX_BYTES_DEFAULT)
                    .copied()
                    .collect(),
                content_type: content_type.clone(),
            };
            let stream_events = if content_type.to_lowercase().contains("text/event-stream") {
                crate::telemetry::parse_sse_with_arrivals(
                    &String::from_utf8_lossy(&raw_bytes),
                    &arrivals,
                )
            } else {
                Vec::new()
            };
            let mut ledger = self.ledger.lock().await;
            ledger.append_with_sealed(
                NetworkRecord {
                    source: "network".into(),
                    url: req.url.clone(),
                    method: req.method.clone(),
                    status: Some(status),
                    request_headers: req.headers.clone(),
                    response_headers: resp_headers.clone(),
                    state: "complete".into(),
                    network_sent: Some(true),
                    bytes: raw_bytes.len(),
                    content_type: content_type.clone(),
                    stream_events,
                    timing: Some(crate::telemetry::TimingBreakdown {
                        started_at_ms: t0_ms,
                        ttfb_ms,
                        duration_ms,
                    }),
                    caused_by: req.caused_by.clone(),
                    initiator_stack: req.initiator_stack.clone(),
                    truncated,
                    ..Default::default()
                },
                Some(std::mem::take(&mut sealed)),
            );
        }

        let body = decode_body(body_slice, &content_type);
        let kind = classify(&content_type).to_string();

        Ok(FetchResult {
            url: req.url,
            final_url,
            status,
            content_type,
            headers: resp_headers,
            kind,
            body,
            truncated,
                    raw: Vec::new(),
        })

    }

    /// Execute a preflight OPTIONS request for CORS.
    async fn execute_preflight(&self, client_origin: &str, target_url: &Url) -> Result<(), NetworkError> {
        let mut preflight_headers = HeaderMap::new();
        let origin_val = HeaderValue::from_str(client_origin).map_err(|e| {
            NetworkError::HttpTransport(format!(
                "preflight origin is not a valid header value: {e}"
            ))
        })?;
        preflight_headers.insert("origin", origin_val);
        preflight_headers.insert("access-control-request-method", HeaderValue::from_static("GET"));

        let resp = self
            .client
            .request(reqwest::Method::OPTIONS, target_url.as_str())
            .headers(preflight_headers)
            .send()
            .await
            .map_err(|e| NetworkError::HttpTransport(format!("Preflight failed: {}", e)))?;

        let headers: HashMap<String, String> = resp
            .headers()
            .iter()
            .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
            .collect();

        let target_origin = crate::cors::get_origin(target_url);
        self.cors
            .store
            .record_preflight(client_origin, &target_origin, &headers)
            .await;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::robots::RobotsPolicy;

    /// Serializes WR_TLS env manipulation (parallel tests share the env).
    static H1B_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[tokio::test]
    async fn test_h1b_ordered_cookie_header_follows_rfc6265_5_4() {
        // H1b §4-§5.4: the parity adapter's Cookie header orders by
        // longest path first, then oldest first. (A real Chrome emits
        // exactly this order; a scrambled order is a fingerprint.)
        let engine = NetworkEngine::default();
        let url = url::Url::parse("https://x.test/a/b/c").unwrap();
        engine.set_cookie("root=1; Path=/", &url).await;
        engine.set_cookie("short=2; Path=/a", &url).await;
        engine.set_cookie("deep=3; Path=/a/b/c", &url).await;
        engine.set_cookie("wide=4; Path=/a/b", &url).await;
        let header = engine.cookie_header_for(&url).await.unwrap();
        assert_eq!(header, "deep=3; wide=4; short=2; root=1",
            "longest path first, then oldest first: {header}");

        // Domain matching: a subdomain sees the parent's cookie; a sibling
        // host does not.
        let other = url::Url::parse("https://other.test/").unwrap();
        assert!(engine.cookie_header_for(&other).await.is_none(),
            "no cross-origin leak from the ordered jar");

        // Expiry removes the record (deletion cookies).
        engine.set_cookie("root=; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT", &url).await;
        let header2 = engine.cookie_header_for(&url).await.unwrap();
        assert!(!header2.contains("root=1"), "expired cookies drop: {header2}");
    }

    #[tokio::test]
    async fn test_h1b_cookie_fold_page_written_cookies_ride_parity() {
        // The challenge-continuation coherence contract: a page-JS
        // document.cookie write (aws-waf-token / datadome minted by a
        // challenge script) reaches the reqwest jar through the session
        // drain but never the ordered store — the parity fold must send
        // it (dropping it silently loses the clearance cookie and the
        // challenge loop never ends).
        let engine = NetworkEngine::default();
        let url = url::Url::parse("https://booking.test/search").unwrap();
        // Server-set cookie: both jars (the set_cookie contract).
        engine.set_cookie("srv=1; Path=/", &url).await;
        // Page-written cookie: reqwest jar only (what the drain produces).
        use reqwest::cookie::CookieStore as _;
        engine.cookie_jar.add_cookie_str("aws-waf-token=tok123", &url);
        let header = engine.cookie_header_for(&url).await.unwrap();
        assert!(header.starts_with("srv=1"), "server cookie keeps §5.4 head: {header}");
        assert!(header.contains("aws-waf-token=tok123"),
            "page-written cookie must ride the parity lane: {header}");
        // JS deletion: gone from the reqwest jar → the ordered copy must
        // not resurrect it.
        engine.cookie_jar.add_cookie_str("srv=; Path=/; Max-Age=0", &url);
        let header2 = engine.cookie_header_for(&url).await.unwrap();
        assert!(!header2.contains("srv=1"), "deleted cookie must not ride: {header2}");
        assert!(header2.contains("aws-waf-token=tok123"), "undeleted page cookie stays: {header2}");
    }

    #[tokio::test]
    async fn test_h1b_parity_selection_gate() {
        // The feature-gate contract (topic 01 §7): with the feature ON,
        // WR_TLS=parity arms the wreq lane; without it the constructor
        // refuses LOUDLY (tested in parity.rs on the unarmed build).
        // Here: the DEFAULT build state never arms parity silently.
        // (Under the lock: the sibling test sets WR_TLS briefly and both
        // tests construct engines that read the shared env.)
        let _guard = H1B_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let engine = NetworkEngine::default();
        drop(_guard);
        #[cfg(feature = "tls-parity")]
        {
            // On a parity build without the env var: not armed.
            assert!(engine.parity_client.is_none(),
                "parity arms ONLY on WR_TLS=parity (silent arming is a coherence violation)");
        }
        let _ = engine;
    }

    #[tokio::test]
    #[cfg(feature = "tls-parity")]
    async fn test_h1b_parity_dispatch_arms_on_env() {
        // WR_TLS=parity + the feature → the engine's dispatch lane IS the
        // wreq client (the H1b swap). Serialization against the unarmed
        // tests: this is the only test that touches WR_TLS.
        let key = "WR_H1B_TEST_MUTEX";
        let _guard = H1B_ENV_LOCK.lock().unwrap();
        let _ = key;
        std::env::set_var("WR_TLS", "parity");
        let engine = NetworkEngine::default();
        std::env::remove_var("WR_TLS");
        assert!(engine.parity_client.is_some(),
            "WR_TLS=parity on a tls-parity build arms the wreq dispatch lane");
        // And the shared pipeline is the SAME the default lane uses: the
        // ordered jar exists on both lanes (§5.4 evidence). set_cookie is
        // the coherent contract (both jars — the reqwest jar is the
        // existence authority for the parity cookie fold).
        let url = url::Url::parse("https://x.test/").unwrap();
        engine.set_cookie("a=1; Path=/", &url).await;
        assert_eq!(engine.cookie_header_for(&url).await.unwrap(), "a=1");
    }

    #[tokio::test]
    async fn test_network_engine_ssrf_blocked() {
        let engine = NetworkEngine::default();

        let req1 = NetworkRequest::new("http://127.0.0.1:8080/admin");
        let res1 = engine.fetch(req1).await;
        assert!(matches!(res1, Err(NetworkError::BlockedSsrf(_))));

        let req2 = NetworkRequest::new("http://169.254.169.254/latest/meta-data/");
        let res2 = engine.fetch(req2).await;
        assert!(matches!(res2, Err(NetworkError::BlockedSsrf(_))));

        let req3 = NetworkRequest::new("http://localhost/secret");
        let res3 = engine.fetch(req3).await;
        assert!(matches!(res3, Err(NetworkError::BlockedSsrf(_))));
    }

    #[tokio::test]
    async fn test_network_engine_onion_blocked() {
        let engine = NetworkEngine::default();
        let req = NetworkRequest::new("http://mkxyobdwj6xy5kbpyyootrgdscfwzol5iy5ggtu6lb6xzcc5wdxynwad.onion/index.html");
        let res = engine.fetch(req).await;
        assert!(matches!(res, Err(NetworkError::BlockedOnion(_))));
    }

    #[tokio::test]
    async fn test_network_engine_tracker_surrogate() {
        let mut cfg = NetworkConfig::default();
        cfg.block_private_ips = false; // allow localhost/mocking
        let engine = NetworkEngine::new(cfg);

        let mut req = NetworkRequest::new("https://www.google-analytics.com/analytics.js");
        req.is_subresource = true;
        req.client_origin = Some("https://example.com".into());

        let res = engine.fetch(req).await.expect("Tracker surrogate should return successfully");
        assert_eq!(res.status, 200);
        assert!(res.body.contains("surrogate: google-analytics"));
    }

    /// Hermetic local HTTP sink: accepts one connection, captures the raw
    /// request head, replies 200. Uses OUR transport only (no external net).
    fn spawn_request_sink() -> (std::net::SocketAddr, std::sync::mpsc::Receiver<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                // Read until end of headers (requests here are body-less GETs).
                loop {
                    match stream.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            buf.extend_from_slice(&chunk[..n]);
                            if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let _ = tx.send(String::from_utf8_lossy(&buf).to_string());
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}",
                );
                let _ = stream.flush();
            }
        });
        (addr, rx)
    }

    #[tokio::test]
    async fn test_header_rule_actually_lands_on_request_and_block_still_fires() {
        let mut cfg = NetworkConfig::default();
        cfg.block_private_ips = false; // hermetic localhost sink
        cfg.enable_cache = false;
        let engine = NetworkEngine::new(cfg);
        let (addr, rx) = spawn_request_sink();
        let base = format!("http://{}", addr);

        {
            let mut ledger = engine.ledger.lock().await;
            // Origin-wide PST header rule FIRST, narrower block rule SECOND.
            let mut hdrs = HashMap::new();
            hdrs.insert("Sec-Private-State-Token".to_string(), "RR_PAYLOAD_123".to_string());
            hdrs.insert("Sec-Redemption-Record".to_string(), "RR_PAYLOAD_123".to_string());
            ledger.add_header_rule(&base, hdrs);
            ledger.add_rule(&format!("{}/blocked", base), "block", 0, "", "", "");
        }

        // 1. The header rule attaches to a real dispatched request.
        let req = NetworkRequest::new(&format!("{}/catalog/item-1", base));
        let res = engine.fetch(req).await.expect("fetch should succeed");
        assert_eq!(res.status, 200);
        let raw = rx.recv_timeout(std::time::Duration::from_secs(5)).expect("sink got request");
        let lower = raw.to_lowercase();
        assert!(lower.contains("sec-private-state-token: rr_payload_123"), "PST header must land on the wire, got:\n{raw}");
        assert!(lower.contains("sec-redemption-record: rr_payload_123"));

        // 2. The later block rule STILL fires despite the origin-wide header rule.
        let blocked_req = NetworkRequest::new(&format!("{}/blocked/x", base));
        let blocked = engine.fetch(blocked_req).await;
        let err = match blocked {
            Err(e) => e.to_string(),
            Ok(_) => panic!("block rule must not be shadowed by header rule"),
        };
        assert!(err.contains("blocked by rule"), "got: {err}");

        // 3. Ledger evidence: the PUBLIC record redacts token-bearing header
        // values (N8 default); the SEALED evidence keeps the real value for
        // authorized reveal. The wire capture above proves actual delivery.
        let ledger = engine.ledger.lock().await;
        let sent = ledger.records().iter().find(|r| r.url.contains("catalog")).unwrap();
        assert_eq!(sent.request_headers.get("sec-private-state-token").map(|s| s.as_str()), Some("[REDACTED]"));
        assert_eq!(sent.network_sent, Some(true));
        let sealed = ledger.sealed_for(sent.id).expect("sealed evidence captured");
        assert_eq!(sealed.headers.get("Sec-Private-State-Token").map(|s| s.as_str()), Some("RR_PAYLOAD_123"));
    }

    #[tokio::test]
    async fn test_preflight_invalid_origin_is_error_not_panic() {
        let mut cfg = NetworkConfig::default();
        cfg.block_private_ips = false;
        let engine = NetworkEngine::new(cfg);
        // A client origin with a non-header-safe byte must error, never panic.
        let bad_origin = "https://example.com\u{0000}";
        let url = Url::parse("http://127.0.0.1:9/").unwrap();
        let res = engine.execute_preflight(bad_origin, &url).await;
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("not a valid header value"));
    }

    #[tokio::test]
    async fn test_network_engine_robots_disallow() {
        let mut cfg = NetworkConfig::default();
        cfg.enable_robots = true;
        let engine = NetworkEngine::new(cfg);

        // Populate robots policy
        let origin = "https://restricted.example.com";
        let robots_txt = "User-agent: *\nDisallow: /no-agent/\n";
        engine.robots.set(origin, RobotsPolicy::parse(robots_txt)).await;

        let req = NetworkRequest::new("https://restricted.example.com/no-agent/confidential.html");
        let res = engine.fetch(req).await;
        assert!(matches!(res, Err(NetworkError::BlockedRobots(_))));
    }
}

    /// Regression (topic 01, Phase 0): a redirect hop to a private/metadata
    /// IP must be blocked. reqwest's default `Policy::limited(10)` never
    /// re-enters the caller's pipeline, so before the per-hop policy a 302
    /// from any reachable page to `169.254.169.254` bypassed the SSRF check
    /// entirely — page-drivable cloud-metadata theft.
    #[tokio::test]
    async fn test_redirect_hop_to_private_ip_blocked() {
        // A sink on 127.0.0.1 that replies 302 -> the cloud metadata service.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest/meta-data/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
                let _ = stream.flush();
            }
        });

        // Allow the loopback sink explicitly (the test's "public" origin)
        // while the private/metadata blocklists stay fully armed.
        let mut cfg = NetworkConfig::default();
        cfg.enable_cache = false;
        let mut engine = NetworkEngine::new(cfg);
        engine
            .ip_filter
            .add_allow_cidr(&format!("{}/32", addr.ip()))
            .unwrap();

        let req = NetworkRequest::new(&format!("http://{addr}/start"));
        let res = engine.fetch(req).await;
        let err = res.err().expect("redirect to the metadata service must fail");
        assert!(
            err.to_string().contains("redirect hop blocked"),
            "the per-hop SSRF policy must fire, got: {err}"
        );
    }

    /// Regression (topic 01, Phase 0): the FilteredResolver vets every resolved
    /// address — resolving `localhost` (-> 127.0.0.1) with the private block
    /// armed must reject the resolution at connect time, closing the
    /// separate-resolution DNS-rebinding TOCTOU.
    #[tokio::test]
    async fn test_filtered_resolver_blocks_private_dns() {
        use std::str::FromStr;
        let resolver = FilteredResolver { filter: IpFilter::new(true) };
        let name = reqwest::dns::Name::from_str("localhost").expect("valid name");
        let resolving = reqwest::dns::Resolve::resolve(&resolver, name);
        let outcome = resolving.await;
        assert!(outcome.is_err(), "localhost resolves to 127.0.0.1; the resolver must reject it with the private block armed");
    }
