//! `server.rs` — The HTTP server (replaces `webresearch/server.py` + parts of `tools.py`).
//!
//! Exposes the browser capabilities as a REST API for the agent.

// S2/S17 fix: the minted auth token must be readable from ANY worker
// thread (the old thread_local was per-thread, so a token minted on the
// builder thread never matched a request handled elsewhere).
static MINTED_TOKEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The auth token minted by the most recent `app()` construction
/// (crate-visible for tests; unarmed runs leave it unset).
pub(crate) fn last_minted_token() -> Option<String> {
    MINTED_TOKEN.get().cloned()
}

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::StatusCode,
    response::{Json, IntoResponse, Response},
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::registry::SessionRegistry;
use crate::session::Session;
use crate::shell::{execute_command, ShellStore};
use reqwest::Client;

/// Shared application state.
#[derive(Clone)]
pub struct AppState {
    /// Backward-compatible default session used by the stateless REST endpoints.
    pub session: Arc<Mutex<Session>>,
    pub store: Arc<ShellStore>,
    /// Registry of live, isolated sessions for the bridged/attached model.
    pub registry: SessionRegistry,
    /// Topic 08: auth token for /v1/* (Bearer or X-Dosh-Token). None =
    /// unarmed (hermetic test runs via WR_SERVE_NO_AUTH=1).
    pub auth_token: Option<String>,
    /// S17: per-instance request-rate governor for /v1/* (GCRA, the same
    /// engine the outbound transport uses). Per-instance so test servers
    /// and production servers never share a budget.
    pub api_limiter: crate::rate_limiter::RateLimiter,
}

impl AppState {
    pub fn new(store: ShellStore) -> Self {
        let client = Client::builder()
            .user_agent("dosh-browser-core/1.0.0")
            .build()
            .unwrap();
        let session = Session::new(client.clone());

        Self {
            session: Arc::new(Mutex::new(session)),
            store: Arc::new(store),
            registry: SessionRegistry::new(client),
            auth_token: None,
            // S17: 50 req/s sustained, 100-request burst per server instance.
            api_limiter: crate::rate_limiter::RateLimiter::new(20, 100),
        }
    }
}

#[derive(Deserialize)]
pub struct CommandRequest {
    #[serde(alias = "name")]
    pub command: String,
    #[serde(default)]
    pub arguments: serde_json::Value,
}

#[derive(Deserialize)]
pub struct AskRequest {
    #[serde(alias = "q")]
    pub query: String,
    pub max_hits: Option<usize>,
}

#[derive(Deserialize)]
pub struct ReadRequest {
    pub url: String,
    pub max_chars: Option<usize>,
    pub js: Option<String>,
}

#[derive(Deserialize)]
pub struct SearchRequest {
    pub q: String,
    pub max_hits: Option<usize>,
    pub engine: Option<String>,
}

/// The Axum router.
pub fn app(state: AppState) -> Router {
    // Topic 08 (Phase 1): mint the auth token at server start.
    // Set WR_SERVE_NO_AUTH=1 for hermetic test runs only.
    let no_auth = std::env::var("WR_SERVE_NO_AUTH").as_deref() == Ok("1");
    let auth_token: Option<String> = if no_auth {
        None
    } else {
        let token = format!(
            "{:016x}-{:016x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
            std::process::id() as u128
        );
        eprintln!("[dosh] REST auth token minted: {} (WR_SERVE_NO_AUTH=1 disables for tests)", token);
        Some(token)
    };
    let state = AppState { auth_token, ..state };
    let armed = state.auth_token.is_some();
    if let Some(ref t) = state.auth_token {
        let _ = MINTED_TOKEN.set(t.clone());
    }
    // S2 FIX: the layer is applied AFTER the routes (axum's Router::layer
    // only wraps routes added BEFORE it — the old placement wrapped
    // NOTHING, so every /v1/* route was unauthenticated despite the
    // minted token). Rate-limit (S17) + auth in one middleware.
    let limiter = state.api_limiter.clone();
    let expected: Option<String> = state.auth_token.clone();

    Router::new()
        .route("/health", get(health))
        .route("/v1/tools", get(list_tools))
        .route("/v1/invoke", post(invoke_command))
        .route("/v1/read", post(read_page))
        .route("/v1/search", post(search_page))
        .route("/v1/ask", post(ask))
        // Bridge: session registry + SSH-like persistent attach channel.
        .route("/v1/sessions", get(list_sessions).post(create_session))
        .route("/v1/attach", get(attach_ws))
        // Applied AFTER the routes: this is the S2/S17 gate — rate limit
        // (GCRA 50/s, burst 100) then the Bearer check when armed. /health
        // is deliberately exempt (the liveness probe).
        .layer(axum::middleware::from_fn(move |req: axum::http::Request<axum::body::Body>, next: axum::middleware::Next| {
            let limiter = limiter.clone();
            let expected = expected.clone();
            let armed = armed;
            async move {
            let path = req.uri().path().to_string();
            if path.starts_with("/v1/") {
                // S17: rate-limit every /v1/* request (armed or not) — an
                // unauthenticated hammer gets throttled before it burns
                // the shared session.
                if let Err(wait) = limiter.check("dosh_rest_api").await {
                    let retry_after = wait.as_secs().max(1).to_string();
                    return axum::http::Response::builder()
                        .status(axum::http::StatusCode::TOO_MANY_REQUESTS)
                        .header("retry-after", retry_after)
                        .body(axum::body::Body::from(
                            "429 Too Many Requests: rate limit exceeded (see Retry-After)",
                        ))
                        .unwrap();
                }
                // S2: when armed, /v1/* requires the token. /health stays
                // open (the liveness probe).
                if armed {
                    let token = req.headers()
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.strip_prefix("Bearer "))
                        .map(|s| s.to_string())
                        .or_else(|| req.headers().get("x-dosh-token").and_then(|v| v.to_str().ok()).map(|s| s.to_string()));
                    let ok = match (&token, &expected) {
                        (Some(t), Some(e)) => t == e,
                        _ => false,
                    };
                    if !ok {
                        return axum::http::Response::builder()
                            .status(axum::http::StatusCode::UNAUTHORIZED)
                            .body(axum::body::Body::from(
                                "401 Unauthorized: missing or invalid Bearer token",
                            ))
                            .unwrap();
                    }
                }
            }
            next.run(req).await
            }
        }))
        .with_state(state)
}

/// Health check endpoint.
async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "ok": true,
        "engine": "doshgentv8",
        "lane": "dosh-browser-core"
    }))
}

/// List available tools (matches `tools.py`).
async fn list_tools() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "tools": crate::tools::get_tools()
    }))
}

/// Execute a shell command or dispatch tool.
async fn invoke_command(
    State(state): State<AppState>,
    Json(req): Json<CommandRequest>,
) -> Json<serde_json::Value> {
    if req.command.starts_with("browser_") {
        let args_map: HashMap<String, serde_json::Value> = match req.arguments {
            serde_json::Value::Object(map) => map.into_iter().collect(),
            _ => HashMap::new(),
        };
        match crate::dispatch::invoke(state.session.clone(), &req.command, &args_map).await {
            Ok(res) => Json(serde_json::json!({ "status": "success", "result": res })),
            Err(e) => Json(serde_json::json!({ "status": "error", "error": e })),
        }
    } else {
        let mut session = state.session.lock().await;
        match execute_command(&req.command, &req.arguments, &mut session, &state.store).await {
            Ok(res) => Json(serde_json::json!({ "status": "success", "result": res })),
            Err(e) => Json(serde_json::json!({ "status": "error", "error": e.to_string() })),
        }
    }
}

/// Read a page (REST endpoint).
async fn read_page(
    Json(req): Json<ReadRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let js_mode = match req.js.as_deref().unwrap_or("auto") {
        "always" => crate::read::JsMode::Always,
        "never" => crate::read::JsMode::Never,
        _ => crate::read::JsMode::Auto,
    };
    match crate::read::read(&req.url, req.max_chars.unwrap_or(8000), js_mode).await {
        Ok(page) => Ok(Json(serde_json::to_value(&page).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?)),
        Err(_) => Err(StatusCode::BAD_GATEWAY),
    }
}

/// Search the web (REST endpoint).
async fn search_page(
    Json(req): Json<SearchRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let client = Client::builder()
        .user_agent("dosh-browser-core/1.0.0")
        .build()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let engine = req.engine.unwrap_or_else(|| "auto".to_string());
    match crate::search::search(&client, &req.q, req.max_hits.unwrap_or(8), &engine).await {
        Ok(results) => Ok(Json(serde_json::to_value(&results).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?)),
        Err(_) => Err(StatusCode::BAD_GATEWAY),
    }
}

/// Search/ask endpoint.
async fn ask(
    State(_state): State<AppState>,
    Json(req): Json<AskRequest>,
) -> Json<serde_json::Value> {
    let client = Client::builder()
        .user_agent("dosh-browser-core/1.0.0")
        .build()
        .unwrap_or_default();
    let hits = match crate::search::search(&client, &req.query, req.max_hits.unwrap_or(8), "auto").await {
        Ok(res) => serde_json::to_value(&res).unwrap_or_default(),
        Err(e) => serde_json::json!({ "error": e.to_string() }),
    };

    Json(serde_json::json!({
        "query": req.query,
        "results": hits
    }))
}

// ---------------------------------------------------------------------------
// Bridge: session registry + SSH-like persistent attach channel
// ---------------------------------------------------------------------------

/// List live sessions in the registry.
async fn list_sessions(State(state): State<AppState>) -> Json<serde_json::Value> {
    let sessions = state.registry.list().await;
    Json(serde_json::json!({ "sessions": sessions, "count": sessions.len() }))
}

/// Create a fresh isolated session, returning its id.
async fn create_session(State(state): State<AppState>) -> Json<serde_json::Value> {
    let (id, _slot) = state.registry.create().await;
    Json(serde_json::json!({ "session_id": id }))
}

/// First frame a client sends over the attach socket.
#[derive(Deserialize)]
struct AttachHandshake {
    /// Session id to attach to; if absent or unknown, a new session is created.
    #[serde(default)]
    session_id: Option<String>,
    /// Refuse the attach if another connection already holds this session.
    #[serde(default)]
    exclusive: bool,
}

/// A command frame sent over an attached socket.
#[derive(Deserialize)]
struct BridgeCommand {
    #[serde(alias = "name")]
    command: String,
    #[serde(default)]
    arguments: serde_json::Value,
}

/// Upgrade an HTTP request to a persistent WebSocket attached to one session.
///
/// This is the "SSH-like" channel: the first message is an `AttachHandshake`
/// naming (or creating) a session; every subsequent message is a `BridgeCommand`
/// executed against THAT session's live state, with the response streamed back
/// over the same socket. Session context persists for the life of the socket and
/// is isolated from other connections' sessions.
///
/// S3 (cross-site WebSocket hijacking): browsers stamp an `Origin` header on
/// every WS handshake; non-browser clients (the SDK, CLI, curl) do not. A
/// webpage the operator visits must not be able to open
/// `ws://127.0.0.1:4747/v1/attach` and drive every BridgeCommand — WS is not
/// covered by CORS. Any Origin whose host is not loopback is refused with
/// 403 before the upgrade.
async fn attach_ws(
    ws: WebSocketUpgrade,
    headers: axum::http::HeaderMap,
    State(state): State<AppState>,
) -> Response {
    if let Some(origin) = headers.get("origin").and_then(|v| v.to_str().ok()) {
        let without_scheme = origin.split_once("://").map(|(_, rest)| rest).unwrap_or(origin);
        let host_port = without_scheme.split('/').next().unwrap_or("");
        let host = host_port
            .rsplit_once(':')
            .map(|(h, _)| h)
            .unwrap_or(host_port)
            .trim_matches(['[', ']']);
        let loopback = matches!(host, "localhost" | "127.0.0.1" | "::1");
        if !loopback {
            return (
                StatusCode::FORBIDDEN,
                "cross-origin attach refused (S3): the bridge accepts loopback origins only",
            )
                .into_response();
        }
    }
    ws.on_upgrade(move |socket| handle_attach(socket, state))
}

async fn handle_attach(mut socket: WebSocket, state: AppState) {
    // 1. Handshake — the first text frame selects/creates the session.
    let first = match socket.recv().await {
        Some(Ok(Message::Text(t))) => t,
        _ => {
            let _ = socket
                .send(Message::Text(
                    serde_json::json!({ "type": "error", "error": "expected attach handshake" })
                        .to_string()
                        .into(),
                ))
                .await;
            return;
        }
    };

    let handshake: AttachHandshake = serde_json::from_str(&first).unwrap_or(AttachHandshake {
        session_id: None,
        exclusive: false,
    });

    let (resolved_id, slot) = match state
        .registry
        .attach(handshake.session_id.as_deref(), handshake.exclusive)
        .await
    {
        Ok((maybe_id, slot)) => {
            // `attach` returns the requested id for an existing session, or an
            // empty string when it created a new one — recover the real id.
            let id = if maybe_id.is_empty() {
                let session = slot.session.lock().await;
                session.id.clone()
            } else {
                maybe_id
            };
            (id, slot)
        }
        Err(e) => {
            let _ = socket
                .send(Message::Text(
                    serde_json::json!({ "type": "error", "error": e }).to_string().into(),
                ))
                .await;
            return;
        }
    };

    // Confirm the attach.
    let _ = socket
        .send(Message::Text(
            serde_json::json!({
                "type": "attached",
                "session_id": resolved_id,
                "exclusive": handshake.exclusive,
            })
            .to_string()
            .into(),
        ))
        .await;

    // 2. Command loop — every frame runs against THIS session, context persists.
    while let Some(msg) = socket.recv().await {
        match msg {
            Ok(Message::Text(text)) => {
                let cmd: BridgeCommand = match serde_json::from_str(&text) {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = socket
                            .send(Message::Text(
                                serde_json::json!({ "type": "error", "error": format!("bad command frame: {e}") })
                                    .to_string()
                                    .into(),
                            ))
                            .await;
                        continue;
                    }
                };

                let response = run_bridge_command(&state, &slot, &cmd).await;
                if socket.send(Message::Text(response.to_string().into())).await.is_err() {
                    break;
                }
            }
            Ok(Message::Close(_)) | Err(_) => break,
            Ok(Message::Ping(p)) => {
                let _ = socket.send(Message::Pong(p)).await;
            }
            _ => {}
        }
    }

    // 3. Detach when the socket closes.
    state.registry.detach(&resolved_id).await;
}

/// Execute one bridge command against an attached session.
async fn run_bridge_command(
    state: &AppState,
    slot: &Arc<crate::registry::SessionSlot>,
    cmd: &BridgeCommand,
) -> serde_json::Value {
    if cmd.command.starts_with("browser_") {
        let args_map: HashMap<String, serde_json::Value> = match &cmd.arguments {
            serde_json::Value::Object(map) => map.clone().into_iter().collect(),
            _ => HashMap::new(),
        };
        match crate::dispatch::invoke(slot.session.clone(), &cmd.command, &args_map).await {
            Ok(res) => serde_json::json!({ "type": "result", "command": cmd.command, "result": res }),
            Err(e) => serde_json::json!({ "type": "error", "command": cmd.command, "error": e }),
        }
    } else {
        let mut session = slot.session.lock().await;
        match execute_command(&cmd.command, &cmd.arguments, &mut session, &state.store).await {
            Ok(res) => serde_json::json!({ "type": "result", "command": cmd.command, "result": res }),
            Err(e) => {
                serde_json::json!({ "type": "error", "command": cmd.command, "error": e.to_string() })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use axum::body::to_bytes;
    use tower::ServiceExt;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    /// S2 fix companion: the auth middleware is now actually WRAPPED
    /// around /v1/* (the old layer placement wrapped nothing), so
    /// hermetic tests must opt out the documented way.
    /// S2 fix companion: the auth middleware is now actually WRAPPED
    /// around /v1/* (the old layer placement wrapped nothing), so hermetic
    /// tests opt out the documented way. The guard serializes app()
    /// construction against the armed-auth test's remove_var window.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn disarm_auth() -> std::sync::MutexGuard<'static, ()> {
        let guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("WR_SERVE_NO_AUTH", "1");
        guard
    }

    #[tokio::test]
    async fn test_list_tools() {
        let _auth_guard = disarm_auth();
        let store = ShellStore::new(None).unwrap();
        let state = AppState::new(store);
        let app = app(state);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/v1/tools")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert!(json["tools"].is_array());
        assert!(json["tools"].as_array().unwrap().len() >= 10);
    }

    #[tokio::test]
    async fn test_invoke_help() {
        let _auth_guard = disarm_auth();
        let store = ShellStore::new(None).unwrap();
        let state = AppState::new(store);
        let app = app(state);

        let req_body = serde_json::json!({
            "command": "help",
            "arguments": {}
        });

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/invoke")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_string(&req_body).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["status"], "success");
        assert!(json["result"]["commands"].is_array());
    }

    // --- Bridge (attach) integration tests ---

    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message as WsMessage;

    async fn spawn_server() -> String {
        let store = ShellStore::new(None).unwrap();
        let state = AppState::new(store);
        let app = app(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        // Give the server a moment to start accepting.
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        format!("ws://{}/v1/attach", addr)
    }

    async fn recv_json(
        ws: &mut (impl StreamExt<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>> + Unpin),
    ) -> serde_json::Value {
        loop {
            match ws.next().await {
                Some(Ok(WsMessage::Text(t))) => {
                    return serde_json::from_str(&t).unwrap();
                }
                Some(Ok(_)) => continue,
                other => panic!("expected text frame, got {other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn test_v1_requires_bearer_when_armed() {
        // S2 regression: the old layer placement wrapped NOTHING, so every
        // /v1/* route was unauthenticated despite the minted token. Now
        // armed servers must refuse unauthenticated /v1 requests and
        // accept a valid Bearer. /health stays open.
        let _env_guard = ENV_LOCK.lock().unwrap();
        std::env::remove_var("WR_SERVE_NO_AUTH");
        let store = ShellStore::new(None).unwrap();
        let state = AppState::new(store);
        let app = app(state);
        let token = last_minted_token().expect("armed server mints a token");
        drop(_env_guard);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        let client = reqwest::Client::new();
        // No token → 401.
        let r = client.get(format!("http://{addr}/v1/tools")).send().await.unwrap();
        assert_eq!(r.status(), reqwest::StatusCode::UNAUTHORIZED);
        // Wrong token → 401.
        let r = client
            .get(format!("http://{addr}/v1/tools"))
            .header("authorization", "Bearer wrong")
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), reqwest::StatusCode::UNAUTHORIZED);
        // Valid Bearer → 200.
        let r = client
            .get(format!("http://{addr}/v1/tools"))
            .header("authorization", format!("Bearer {token}"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), reqwest::StatusCode::OK);
        // x-dosh-token alternative header → 200.
        let r = client
            .get(format!("http://{addr}/v1/tools"))
            .header("x-dosh-token", &token)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), reqwest::StatusCode::OK);
        // /health stays open without a token.
        let r = client.get(format!("http://{addr}/health")).send().await.unwrap();
        assert_eq!(r.status(), reqwest::StatusCode::OK);
    }

    #[tokio::test]
    async fn test_rest_api_rate_limit_returns_429_on_hammering() {
        let _auth_guard = disarm_auth();
        // S17: /v1/* is rate-governed (GCRA, 50/s sustained, burst 100).
        // A hammering client must eventually see an honest 429 with a
        // Retry-After header — the old server had no request limit.
        let store = ShellStore::new(None).unwrap();
        let state = AppState::new(store);
        let app = app(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        let client = reqwest::Client::new();
        let mut saw_429 = false;
        let mut ok_count = 0;
        // /health is deliberately NOT limited; hammer /v1/tools.
        for _ in 0..300 {
            let r = client
                .get(format!("http://{addr}/v1/tools"))
                .send()
                .await
                .unwrap();
            if r.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
                assert!(
                    r.headers().contains_key("retry-after"),
                    "429 must carry Retry-After"
                );
                saw_429 = true;
                break;
            }
            ok_count += 1;
        }
        assert!(saw_429, "a 300-request hammer must hit the rate limit (only {ok_count} ok)");
        // /health (not /v1/*) stays unlimited.
        let h = client.get(format!("http://{addr}/health")).send().await.unwrap();
        assert_eq!(h.status(), reqwest::StatusCode::OK);
    }

    #[tokio::test]
    async fn test_bridge_refuses_cross_origin_ws_handshake() {
        let _auth_guard = disarm_auth();
        // S3: a webpage's WS handshake carries its (attacker's) Origin.
        // Only loopback origins may attach; anything else must be refused
        // BEFORE the upgrade — the bridge is not drivable by any website
        // the operator visits.
        let url = spawn_server().await;

        for evil in ["https://evil.example", "https://evil.example:8080/path", "null"] {
            let mut request = (&url)
                .into_client_request()
                .expect("client request");
            request
                .headers_mut()
                .insert("origin", http::HeaderValue::from_static(evil));
            let res = tokio_tungstenite::connect_async(request).await;
            assert!(res.is_err(), "cross-origin attach ({evil}) must be refused");
        }

        // Loopback origins (local devtools pages) still attach.
        let mut request = (&url).into_client_request().expect("client request");
        request
            .headers_mut()
            .insert("origin", http::HeaderValue::from_static("http://localhost:5173"));
        let (mut ws, _) = tokio_tungstenite::connect_async(request).await.unwrap();
        ws.send(WsMessage::Text("{}".into())).await.unwrap();
        let attached = recv_json(&mut ws).await;
        assert_eq!(attached["type"], "attached");
    }

    #[tokio::test]
    async fn test_bridge_attach_and_persist_context() {
        let _auth_guard = disarm_auth();
        let url = spawn_server().await;
        let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
        // Handshake: create a new session.
        ws.send(WsMessage::Text("{}".into())).await.unwrap();
        let attached = recv_json(&mut ws).await;
        assert_eq!(attached["type"], "attached");
        let session_id = attached["session_id"].as_str().unwrap().to_string();
        assert!(!session_id.is_empty());

        // Seed a document via the open command so eval has a realm.
        ws.send(WsMessage::Text(
            serde_json::json!({ "command": "open", "arguments": { "url": "https://example.com/" } })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
        let _ = recv_json(&mut ws).await;

        // Turn 1: set a global over the bridge.
        ws.send(WsMessage::Text(
            serde_json::json!({ "command": "eval", "arguments": { "source": "globalThis.__bridge = 7; 'set'" } })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
        let _ = recv_json(&mut ws).await;

        // Turn 2: read it back — context MUST persist across bridge frames.
        ws.send(WsMessage::Text(
            serde_json::json!({ "command": "eval", "arguments": { "source": "return String(globalThis.__bridge)" } })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
        let got = recv_json(&mut ws).await;
        let result = got["result"]["result"].as_str().unwrap_or_default();
        assert!(result.contains('7'), "persisted global lost over bridge: {got:?}");
    }

    #[tokio::test]
    async fn test_bridge_two_connections_are_isolated() {
        let _auth_guard = disarm_auth();
        let url = spawn_server().await;

        // Connection A creates a session and sets a global.
        let (mut a, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
        a.send(WsMessage::Text("{}".into())).await.unwrap();
        let a_attached = recv_json(&mut a).await;
        let a_id = a_attached["session_id"].as_str().unwrap().to_string();
        a.send(WsMessage::Text(
            serde_json::json!({ "command": "open", "arguments": { "url": "https://a.example/" } })
                .to_string().into(),
        )).await.unwrap();
        let _ = recv_json(&mut a).await;
        a.send(WsMessage::Text(
            serde_json::json!({ "command": "eval", "arguments": { "source": "globalThis.__who='A'; 'ok'" } })
                .to_string().into(),
        )).await.unwrap();
        let _ = recv_json(&mut a).await;

        // Connection B attaches to a DIFFERENT (new) session.
        let (mut b, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
        b.send(WsMessage::Text("{}".into())).await.unwrap();
        let b_attached = recv_json(&mut b).await;
        let b_id = b_attached["session_id"].as_str().unwrap().to_string();
        assert_ne!(a_id, b_id, "each fresh attach must get its own session");

        // B must NOT see A's global — sessions are isolated.
        b.send(WsMessage::Text(
            serde_json::json!({ "command": "open", "arguments": { "url": "https://b.example/" } })
                .to_string().into(),
        )).await.unwrap();
        let _ = recv_json(&mut b).await;
        b.send(WsMessage::Text(
            serde_json::json!({ "command": "eval", "arguments": { "source": "return String(globalThis.__who)" } })
                .to_string().into(),
        )).await.unwrap();
        let b_got = recv_json(&mut b).await;
        let b_result = b_got["result"]["result"].as_str().unwrap_or_default();
        assert!(
            !b_result.contains('A'),
            "session B leaked session A's state: {b_got:?}"
        );
    }

    #[tokio::test]
    async fn test_invoke_browser_tool_dispatch() {
        let _auth_guard = disarm_auth();
        let store = ShellStore::new(None).unwrap();
        let state = AppState::new(store);
        let app = app(state);

        let req_body = serde_json::json!({
            "name": "browser_actions",
            "arguments": {}
        });

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/invoke")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_string(&req_body).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["status"], "success");
        assert!(json["result"].is_array());
    }

    #[tokio::test]
    async fn test_invoke_status() {
        let _auth_guard = disarm_auth();
        let store = ShellStore::new(None).unwrap();
        let state = AppState::new(store);
        let app = app(state);

        let req_body = serde_json::json!({
            "command": "status",
            "arguments": {}
        });

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/invoke")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_string(&req_body).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["status"], "success");
        assert!(json["result"]["tabs"].is_number());
    }

    #[tokio::test]
    async fn test_health() {
        let _auth_guard = disarm_auth();
        let store = ShellStore::new(None).unwrap();
        let state = AppState::new(store);
        let app = app(state);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["ok"], true);
        assert_eq!(json["engine"], "doshgentv8");
    }

    #[tokio::test]
    async fn test_ask_endpoint() {
        let _auth_guard = disarm_auth();
        let store = ShellStore::new(None).unwrap();
        let state = AppState::new(store);
        let app = app(state);

        let req_body = serde_json::json!({
            "query": "rust lang",
            "max_hits": 3
        });

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/ask")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_string(&req_body).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["query"], "rust lang");
        assert!(json.get("results").is_some());
    }
}
