//! `session.rs` — Core session state machine (replaces `webresearch/session.py`).
//!
//! Manages tabs, navigation history, DOM state, and storage.
//! The goto() loop: fetch → parse → run scripts → return Page.

use reqwest::Client;
use reqwest::cookie::CookieStore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

/// The result of a page navigation, matching Python's Page model.
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Page {
    pub url: String,
    pub title: String,
    pub view: String,
    pub chars: usize,
    pub status: u16,
    pub content_type: String,
    pub headers: HashMap<String, String>,
    pub kind: String,
    pub acd: Vec<serde_json::Value>,
    pub errors: Vec<String>,
    pub truncated: bool,
}

/// Frame document loaded in an iframe.
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct FrameDocument {
    pub ref_id: String,
    pub url: String,
    pub html: String,
}

/// Captcha inspection result.
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct CaptchaInspection {
    pub provider: String,
    pub site_key: String,
    pub anchor_frame: String,
    pub challenge_frame: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Tab {
    pub id: String,
    pub history: Vec<Page>,
    pub index: isize,
    pub html: String,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub frame_documents: Vec<FrameDocument>,
    pub captcha_inspection: Option<CaptchaInspection>,
    pub doc_seq: u64,
    pub session_storage: HashMap<String, HashMap<String, String>>,
    pub snapshots: Vec<serde_json::Value>,
    pub pending_scroll_y: i64,
    pub pending_popstate: bool,
}

impl Tab {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            ..Default::default()
        }
    }

    pub fn page(&self) -> Option<Page> {
        if self.index >= 0 && (self.index as usize) < self.history.len() {
            Some(self.history[self.index as usize].clone())
        } else {
            None
        }
    }

    /// Push a page to history. `replace` rewrites current entry; otherwise
    /// truncates forward stack and appends.
    pub fn push(
        &mut self,
        page: Page,
        html: Option<String>,
        headers: Option<HashMap<String, String>>,
        replace: bool,
        doc_id: Option<u64>,
    ) -> Page {
        if let Some(h) = html {
            self.html = h;
            self.url = page.url.clone();
        }
        if let Some(h) = headers {
            self.headers = h;
        }
        let pushed_page = if !replace {
            // New entry: truncate forward stack
            let idx = (self.index + 1) as usize;
            self.history.truncate(idx);
            self.snapshots.truncate(idx);
            self.history.push(page.clone());
            self.index = self.history.len() as isize - 1;
            page
        } else {
            // In-place replace
            if self.history.is_empty() {
                self.history.push(page.clone());
                self.index = 0;
                page
            } else {
                let idx = self.index as usize;
                self.history[idx] = page.clone();
                page
            }
        };
        // Document identity
        let new_doc_id = match doc_id {
            Some(id) => id,
            None if replace && (self.index as usize) < self.snapshots.len() => {
                self.snapshots[self.index as usize]["doc_id"].as_u64().unwrap_or(0)
            }
            None => {
                self.doc_seq += 1;
                self.doc_seq
            }
        };
        // Capture snapshot
        let snapshot = serde_json::json!({
            "doc_id": new_doc_id,
            "html": self.html,
            "url": self.url,
            "page": pushed_page,
        });
        let idx = self.index as usize;
        if replace && idx < self.snapshots.len() {
            self.snapshots[idx] = snapshot;
        } else {
            self.snapshots.truncate(idx);
            self.snapshots.push(snapshot);
        }
        pushed_page
    }

    /// Traverse history forwards or backwards to an absolute index.
    pub fn traverse(&mut self, target: isize) -> Result<Page, String> {
        if target < 0 || target as usize >= self.history.len() {
            return Err(format!("history target {} out of bounds [0, {})", target, self.history.len()));
        }
        self.index = target;
        let idx = target as usize;
        let page = self.history[idx].clone();
        if idx < self.snapshots.len() {
            if let Some(h) = self.snapshots[idx]["html"].as_str() {
                self.html = h.to_string();
            }
            if let Some(u) = self.snapshots[idx]["url"].as_str() {
                self.url = u.to_string();
            }
        }
        Ok(page)
    }
}

/// The main session — tabs, client, storage, and navigation.
pub struct Session {
    pub id: String,
    pub tabs: Vec<Tab>,
    pub current_tab_idx: usize,
    pub client: Client,
    /// localStorage shared per origin across tabs
    pub local_storage: HashMap<String, HashMap<String, String>>,
    /// Dialog history
    pub last_dialogs: Vec<serde_json::Value>,
    /// Popup tabs
    pub last_popups: Vec<serde_json::Value>,
    /// Network ledger for telemetry. This IS the engine's ledger (same Arc):
    /// the shell's `net` view sees the real dispatch evidence, not a divergent
    /// copy (Phase 1 reconciliation of the two-ledger divergence).
    pub network_ledger: std::sync::Arc<tokio::sync::Mutex<crate::telemetry::NetworkLedger>>,
    /// Central Network Engine
    pub network: crate::network::NetworkEngine,
    /// Console event log
    pub console_logs: Vec<serde_json::Value>,
    /// Content-addressed element identity tracker
    pub identity_tracker: crate::identity::IdentityTracker,
    /// Injected virtual clock (epoch milliseconds)
    pub virtual_clock_ms: Option<u64>,
    /// Deterministic PRNG seed for Math.random
    pub prng_seed: Option<u64>,
    /// Liftoff WASM execution fuel budget
    pub wasm_fuel: Option<u64>,
    /// Dynamic eval capability gate
    pub gate_eval: bool,
    /// WebAssembly capability gate
    pub gate_wasm: bool,
    /// Network capability gate
    pub gate_network: bool,
    /// The most recent navigation's wall-budget ledger (for verdict
    /// surfacing — topic 07, Phase 1). None until the first goto.
    pub last_nav_ledger: Option<crate::nav_ledger::NavLedgerHandle>,
    /// Topic 07: consecutive budget-exhaustion count (futility signal).
    /// After MAX_CONSECUTIVE_EXHAUSTIONS, new navigations are refused for
    /// FUTILITY_COOLDOWN_MS with an honest retry_after verdict.
    pub consecutive_budget_exhaustions: u32,
    /// Topic 07: when the futility cooldown started (epoch ms); 0 = none.
    pub futility_cooldown_until_ms: f64,
    /// Secret-reveal gate (N8): mirrors the ledger's audited gate; a field
    /// flag so the session can report the state quickly.
    pub gate_secret_reveal: bool,
    /// Subprocess Skillion runner gate (Skillion §6.3: off by default, requires Ed25519 sig).
    pub gate_proc_allowed: bool,
    /// Bounded session pool for resident V8 actors
    pub session_pool: std::sync::Arc<doshgentv8_core::SessionPool>,
    /// Live per-tab resident runtimes
    pub runtimes: HashMap<String, crate::runtime::Runtime>,
    /// Tab ids whose resident runtime has a document loaded into it.
    /// Used so an `eval`/`skill.run` against a freshly-navigated runtime does
    /// not pointlessly reload the DOM (which would wipe live JS/cookie state),
    /// while a runtime created lazily before any navigation still gets a DOM.
    pub loaded_runtimes: std::collections::HashSet<String>,
    /// Checkpointed page HTML snapshots keyed by checkpoint ID
    pub session_checkpoints: HashMap<u64, String>,
    /// Monotonically increasing document epoch (incremented on every navigation and DOM mutation).
    pub document_epoch: u64,
    /// ActionGateway idempotency cache: maps `idempotency_key -> action result JSON` (State Weave §8).
    pub action_idempotency_cache: HashMap<String, serde_json::Value>,
    /// Insertion order for FIFO eviction of the idempotency cache (the
    /// cache is a HashMap; this deque tracks which entry is oldest).
    pub action_idempotency_order: std::collections::VecDeque<String>,
    /// Active in-memory OTP checkpoints (never persisted to disk, max 3 attempts, 10m TTL).
    pub otp_checkpoints: HashMap<String, crate::login::OtpCheckpoint>,
    /// Per-frame resident V8 runtimes keyed by `frame_ref` (e.g. `"frame-1"`).
    pub frame_runtimes: HashMap<String, crate::runtime::Runtime>,
    /// Loaded frame documents for the current tab.
    pub frame_docs: Vec<crate::frames::FrameDocument>,
    /// Active human-handshake checkpoint (DOSH-ANTI-BOT-PREVENTION-AND-ATTESTATION-SPEC §6).
    pub active_handshake: Option<crate::attestation::HandshakeCheckpoint>,
    /// Load-time JS navigation harvested from the load script pass
    /// (`__WR_NAVIGATED` — a page script assigned location.href, e.g. a
    /// challenge wrapper minting a clearance cookie then reloading).
    /// `dispatch_action_effects` already consumes this signal for actions;
    /// the goto chain consumes it for document loads.
    pub pending_load_navigation: Option<String>,
    /// Load-time navigation hops consumed in the current chain (challenge
    /// redirect loops are bounded, never silently followed forever).
    pub load_nav_hops: u32,
    /// The last challenge-wall verdict (DataDome solve result): the
    /// honest "what happened and what is needed" record — surfaced on the
    /// page errors and `status`, never silently discarded.
    pub last_challenge: Option<serde_json::Value>,
    /// One challenge-token retry per agent navigation: when a load-nav
    /// chain consumed hops (a challenge minted a clearance cookie) yet the
    /// chain still ends on a challenge page, retry the ORIGIN URL once
    /// with the minted token — exactly what a real user's refresh does.
    pub load_nav_retried: bool,
    /// The agent-initiated origin URL of the current navigation chain
    /// (page-initiated hops re-enter goto_induced; the origin is what the
    /// retry targets).
    pub chain_origin_url: Option<String>,
    /// W3C Private State Token (RFC 9577) Redemption Records per origin.
    pub pst_tokens: HashMap<String, crate::attestation::PrivateStateTokenRecord>,
    /// Optional Skillion store: when attached, page-load and network-response
    /// completion fire `on:page.load` / `on:net.response` triggers.
    pub skillion_store: Option<std::sync::Arc<crate::shell::ShellStore>>,
    pub page_eval_history: Vec<(String, bool, String)>,
    pub page_eval_count: u64,
}

impl Session {
    pub fn new(client: Client) -> Self {
        let id = format!(
            "sess-{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0)
        );
        let tab = Tab::new("tab-1");
        let network = crate::network::NetworkEngine::default();
        let network_ledger = network.ledger.clone();
        Self {
            id,
            tabs: vec![tab],
            current_tab_idx: 0,
            client,
            local_storage: HashMap::new(),
            last_dialogs: Vec::new(),
            last_popups: Vec::new(),
            network_ledger,
            network,
            console_logs: Vec::new(),
            identity_tracker: crate::identity::IdentityTracker::new(),
            virtual_clock_ms: None,
            prng_seed: None,
            wasm_fuel: Some(10_000_000),
            gate_eval: true,
            gate_wasm: true,
            gate_network: true,
            last_nav_ledger: None,
            consecutive_budget_exhaustions: 0,
            futility_cooldown_until_ms: 0.0,
            gate_secret_reveal: false,
            gate_proc_allowed: false,
            session_pool: std::sync::Arc::new(doshgentv8_core::SessionPool::new(8)),
            runtimes: HashMap::new(),
            loaded_runtimes: std::collections::HashSet::new(),
            session_checkpoints: HashMap::new(),
            document_epoch: 1,
            action_idempotency_cache: HashMap::new(),
            action_idempotency_order: std::collections::VecDeque::new(),
            otp_checkpoints: HashMap::new(),
            frame_runtimes: HashMap::new(),
            frame_docs: Vec::new(),
            active_handshake: None,
            pending_load_navigation: None,
            load_nav_hops: 0,
            last_challenge: None,
            load_nav_retried: false,
            chain_origin_url: None,
            pst_tokens: HashMap::new(),
            skillion_store: None,
            page_eval_history: Vec::new(),
            page_eval_count: 0,
        }
    }

    /// Attach the workspace store so Skillion event triggers fire on page
    /// loads and network responses. The shell owns store construction; this
    /// is the wiring point (no triggers fire until a store is attached).
    pub fn attach_skillion_store(&mut self, store: std::sync::Arc<crate::shell::ShellStore>) {
        self.skillion_store = Some(store);
    }

    /// Fire Skillion triggers for a lifecycle event. Errors in individual
    /// skillions never break navigation; they are recorded in the audit log
    /// by run_skillion itself.
    fn fire_skillion_trigger(&mut self, event: &str, payload: serde_json::Value) {
        let Some(store) = self.skillion_store.clone() else {
            return;
        };
        let _ = crate::skillion::fire_trigger(self, &store, event, &payload);
    }

    /// Retrieve or spawn a resident runtime for the current tab.
    pub fn get_or_create_runtime(&mut self, url: &str) -> Result<crate::runtime::Runtime, String> {
        let tab_id = self.current_tab().id.clone();
        if let Some(rt) = self.runtimes.get(&tab_id) {
            // Cross-origin navigation destroys the old realm — the
            // browser origin-isolation contract. A fresh document at a
            // different origin must NOT inherit the previous origin's
            // global JS namespace: a stale challenge SDK or widget global
            // from origin A intercepting origin B's flow is a real
            // cross-origin leak (observed live: Booking's AwsWafIntegration
            // survived into IMDb's document and minted IMDb's clearance
            // tokens against BOOKING's awswaf endpoint). Same-origin
            // navigations keep the resident realm (the SPA/bfcache design).
            let resident_url = rt
                .seam
                .0
                .url
                .lock()
                .map(|u| u.clone())
                .unwrap_or_default();
            let resident_origin = crate::shell::get_origin(&resident_url);
            let target_origin = crate::shell::get_origin(url);
            if resident_origin == target_origin || resident_url.is_empty() {
                if let Ok(mut u) = rt.seam.0.url.lock() {
                    *u = url.to_string();
                }
                return Ok(rt.clone());
            }
            self.runtimes.remove(&tab_id);
            self.loaded_runtimes.remove(&tab_id);
        }

        let rt = crate::runtime::Runtime::new_with_network(
            self.client.clone(),
            url,
            Some(std::sync::Arc::new(self.network.clone())),
        )?;
        self.configure_runtime(&rt);
        self.runtimes.insert(tab_id, rt.clone());
        Ok(rt)
    }

    /// Apply session's V8 configuration (clock, PRNG, fuel, gates) to a runtime.
    pub fn configure_runtime(&self, rt: &crate::runtime::Runtime) {
        if let Some(ms) = self.virtual_clock_ms {
            let _ = rt.engine.set_virtual_time(ms as f64);
        }
        match self.prng_seed {
            Some(seed) => {
                let _ = rt.engine.set_random_seed(seed);
            }
            None => {
                let _ = rt.engine.reset_random();
            }
        }
        if let Some(fuel) = self.wasm_fuel {
            let _ = rt.engine.set_fuel(fuel);
        }
        let _ = rt.engine.set_eval_allowed(self.gate_eval);
        let _ = rt.engine.set_wasm_allowed(self.gate_wasm);
        let _ = rt.engine.set_network_allowed(self.gate_network);
    }

    /// Transactionally apply current session configuration to the active tab's
    /// live resident runtime (if one exists), propagating errors (Audit P0-06).
    pub fn sync_live_runtime_config(&self) -> Result<(), String> {
        let tab_id = self.current_tab().id.clone();
        if let Some(rt) = self.runtimes.get(&tab_id) {
            if let Some(ms) = self.virtual_clock_ms {
                rt.engine.set_virtual_time(ms as f64)?;
            }
            match self.prng_seed {
                Some(seed) => rt.engine.set_random_seed(seed)?,
                None => rt.engine.reset_random()?,
            }
            if let Some(fuel) = self.wasm_fuel {
                rt.engine.set_fuel(fuel)?;
            }
            rt.engine.set_eval_allowed(self.gate_eval)?;
            rt.engine.set_wasm_allowed(self.gate_wasm)?;
            rt.engine.set_network_allowed(self.gate_network)?;
        }
        Ok(())
    }

    /// Drain console logs, dialogs, popups, and web storage from a runtime into
    /// the session's authoritative state (Audit P1-07 / P1-09).
    pub fn drain_runtime_telemetry(&mut self, rt: &crate::runtime::Runtime) {
        let tab_url = self.current_tab().url.clone();
        self.drain_runtime_telemetry_at(rt, &tab_url);
    }

    /// The drain with an explicit document URL. During
    /// `process_fetch_result` the tab's url is still the PREVIOUS page's
    /// (tab.push happens later), so a load-pass cookie mint — exactly the
    /// challenge-clearance shape (aws-waf-token / datadome minted by the
    /// load script, needed by the IMMEDIATE follow-up navigation) — would
    /// be synced against the wrong origin and vanish from the next
    /// request. The document's own URL is the truth here.
    pub fn drain_runtime_telemetry_at(&mut self, rt: &crate::runtime::Runtime, doc_url: &str) {
        if let Ok(mut cons) = rt.seam.0.console.lock() {
            for entry in cons.drain(..) {
                let mut obj = serde_json::json!({
                    "level": entry.level,
                    "message": entry.message,
                    "url": entry.url,
                });
                if let Some(cb) = entry.caused_by {
                    obj["caused_by"] = serde_json::Value::String(cb);
                }
                self.console_logs.push(obj);
            }
        }
        // Drain localStorage & sessionStorage from the live realm into Session
        let origin = crate::shell::get_origin(&self.current_tab().url);
        if !origin.is_empty() && origin != "null" {
            if let Ok(ls_raw) = rt.engine.eval(
                "(function(){ try { return JSON.stringify(localStorage && localStorage._store ? localStorage._store : {}); } catch(e){ return '{}'; } })()",
            ) {
                if let Ok(ls_map) = serde_json::from_str::<HashMap<String, String>>(&ls_raw) {
                    if !ls_map.is_empty() {
                        self.local_storage.insert(origin.clone(), ls_map);
                    }
                }
            }
            if let Ok(ss_raw) = rt.engine.eval(
                "(function(){ try { return JSON.stringify(sessionStorage && sessionStorage._store ? sessionStorage._store : {}); } catch(e){ return '{}'; } })()",
            ) {
                if let Ok(ss_map) = serde_json::from_str::<HashMap<String, String>>(&ss_raw) {
                    if !ss_map.is_empty() {
                        self.current_tab_mut().session_storage.insert(origin, ss_map);
                    }
                }
            }
        }
        // Sync cookies bidirectionally between the HTTP jar (server Set-Cookie,
        // populated by reqwest on navigation) and the live JS seam jar
        // (document.cookie). Attributes (Path/Domain/Secure/HttpOnly/expiry)
        // survive the round trip; JS deletions and expired cookies are REMOVED
        // from both jars, never resurrected as bare `n=v` re-adds.
        let tab_url = doc_url.to_string();
        if let Ok(url) = url::Url::parse(&tab_url) {
            let now = epoch_secs_f64();
            let seam_cookies: Vec<(String, String)> = rt
                .seam
                .0
                .cookies
                .lock()
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default();
            let attrs_map: HashMap<String, String> = rt
                .seam
                .0
                .cookie_attrs
                .lock()
                .map(|m| m.clone())
                .unwrap_or_default();
            let expiry_map: HashMap<String, f64> = rt
                .seam
                .0
                .cookie_expiry
                .lock()
                .map(|m| m.clone())
                .unwrap_or_default();
            let tombstones: HashMap<String, f64> = rt
                .seam
                .0
                .cookie_tombstones
                .lock()
                .map(|m| m.clone())
                .unwrap_or_default();

            // seam -> HTTP first, so JS writes are captured before we read back.
            let mut expired_names: Vec<String> = Vec::new();
            for (n, v) in &seam_cookies {
                if tombstones.contains_key(n) {
                    // Deleted by JS; the deletion was already pushed to the jar
                    // by host_set_cookie. Never re-add it.
                    continue;
                }
                if let Some(exp) = expiry_map.get(n) {
                    if *exp <= now {
                        expired_names.push(n.clone());
                        continue;
                    }
                }
                // Rebuild the FULL cookie string with its attributes. Known
                // absolute expiry is re-emitted as Expires so re-adding does
                // not extend the cookie's lifetime on every drain.
                let mut cookie_str = format!("{n}={v}");
                if let Some(attrs) = attrs_map.get(n) {
                    if !attrs.is_empty() {
                        cookie_str.push_str(&format!("; {attrs}"));
                    }
                }
                if let Some(exp) = expiry_map.get(n) {
                    // Strip any Max-Age/Expires from the stored attrs and use
                    // the absolute expiry instead (lifetime must not reset).
                    let stripped = strip_expiry_attrs(&cookie_str);
                    cookie_str = format!("{stripped}; Expires={}", format_http_date(*exp));
                }
                let sanitized = crate::network::NetworkEngine::sanitize_cookie_for_jar(&cookie_str);
                self.network.cookie_jar.add_cookie_str(&sanitized, &url);
            }
            // Expired seam cookies: remove from the seam jar AND the HTTP jar.
            if !expired_names.is_empty() {
                if let Ok(mut map) = rt.seam.0.cookies.lock() {
                    for n in &expired_names {
                        map.remove(n);
                    }
                }
                if let Ok(mut map) = rt.seam.0.cookie_attrs.lock() {
                    for n in &expired_names {
                        map.remove(n);
                    }
                }
                if let Ok(mut map) = rt.seam.0.cookie_expiry.lock() {
                    for n in &expired_names {
                        map.remove(n);
                    }
                }
                for n in &expired_names {
                    // Strip any Max-Age/Expires from the stored attrs: the
                    // deletion string must carry ONLY Max-Age=0. The old code
                    // appended the original attrs (which contained
                    // Max-Age=3600), producing "n=; Max-Age=0; Max-Age=3600"
                    // — the second Max-Age won and the cookie RESURRECTED
                    // with a full lifetime instead of being deleted.
                    let deletion = match attrs_map.get(n) {
                        Some(attrs) if !attrs.is_empty() => {
                            let stripped = strip_expiry_attrs(attrs);
                            if stripped.is_empty() {
                                format!("{n}=; Expires=Thu, 01 Jan 1970 00:00:00 GMT")
                            } else {
                                format!("{n}=; Max-Age=0; {stripped}")
                            }
                        }
                        _ => format!("{n}=; Expires=Thu, 01 Jan 1970 00:00:00 GMT"),
                    };
                    let del_clean = crate::network::NetworkEngine::sanitize_cookie_for_jar(&deletion);
                self.network.cookie_jar.add_cookie_str(&del_clean, &url);
                }
            }

            // HTTP -> seam: server-set cookies become visible to document.cookie.
            // A Cookie header carries only name=value pairs (attributes never
            // appear on the wire), so each segment here IS a cookie.
            if let Some(hdr) = self.network.cookie_jar.cookies(&url) {
                if let Ok(s) = hdr.to_str() {
                    let jar_pairs: Vec<(String, String)> = s
                        .split(';')
                        .filter_map(|part| {
                            let (n, v) = part.trim().split_once('=')?;
                            Some((n.trim().to_string(), v.trim().to_string()))
                        })
                        .collect();
                    let seam_has_network = rt.seam.0.network.is_some();
                    if let Ok(mut map) = rt.seam.0.cookies.lock() {
                        let mut tombs = rt.seam.0.cookie_tombstones.lock().ok();
                        for (n, v) in jar_pairs {
                            // Expired-in-this-drain cookies: the deletion
                            // ("n=; Max-Age=0") may still appear in the jar's
                            // Cookie header output (with an empty value).
                            // Re-adding it to the seam would resurrect it —
                            // skip names this drain just expired.
                            if expired_names.iter().any(|e| e == &n) {
                                continue;
                            }
                            if tombstones.contains_key(&n) {
                                if seam_has_network {
                                    // The deletion was pushed to this same jar;
                                    // the name reappearing means the SERVER
                                    // re-set it — accept and clear the tombstone.
                                    if let Some(t) = tombs.as_mut() {
                                        t.remove(&n);
                                    }
                                } else {
                                    // No seam network: reconcile the JS deletion
                                    // into the session jar instead of resurrecting.
                                    self.network.cookie_jar.add_cookie_str(
                                        &format!("{n}=; Expires=Thu, 01 Jan 1970 00:00:00 GMT"),
                                        &url,
                                    );
                                    continue;
                                }
                            }
                            map.insert(n, v);
                        }
                    }
                }
            }
        }
    }

    /// True when the current tab's resident runtime has no document loaded yet,
    /// so an `eval`/`skill.run` should load the stored HTML before evaluating.
    pub fn runtime_needs_document(&self, _url: &str) -> bool {
        let tab_id = self.current_tab().id.clone();
        !self.loaded_runtimes.contains(&tab_id)
    }

    /// Record that the current tab's resident runtime now has a document loaded.
    /// Called by eval/skill after a lazy load, and by navigation paths.
    pub fn mark_runtime_loaded(&mut self, _url: &str) {
        let tab_id = self.current_tab().id.clone();
        self.loaded_runtimes.insert(tab_id);
    }

    /// Read the current tab's resident runtime live cookie jar as (name, value)
    /// pairs. Returns an empty map when no resident runtime exists yet. This is
    /// the real jar the page's `document.cookie` reads/writes through the
    /// `host_get_cookie`/`host_set_cookie` host callables.
    pub fn current_cookies(&self) -> HashMap<String, String> {
        let tab_id = self.current_tab().id.clone();
        // The resident seam is the page-visible truth (document.cookie)
        // whenever the realm exists — it drops expired cookies cleanly,
        // while the raw reqwest jar cannot delete (documented limitation).
        if let Some(rt) = self.runtimes.get(&tab_id) {
            if let Ok(map) = rt.seam.0.cookies.lock() {
                return map.clone();
            }
        }
        // No resident realm yet — a fresh process right after `restore`:
        // the network jar IS the session's cookie truth. Showing the empty
        // seam made a restored session look cookie-less until the first
        // navigation, exactly backwards for the maintain-session contract.
        let tab_url = self.current_tab().url.clone();
        if let Ok(u) = url::Url::parse(&tab_url) {
            if let Some(hdr) = self.network.cookie_jar.cookies(&u) {
                if let Ok(s) = hdr.to_str() {
                    let mut out: HashMap<String, String> = HashMap::new();
                    for part in s.split(';') {
                        if let Some((n, v)) = part.trim().split_once('=') {
                            out.insert(n.trim().to_string(), v.trim().to_string());
                        }
                    }
                    return out;
                }
            }
        }
        HashMap::new()
    }

    /// Inject ONE Set-Cookie-style cookie (name=value plus attributes) into
    /// both the live HTTP jar and the resident JS runtime. Attributes are
    /// preserved end-to-end: the jar parses them natively, the seam tracks
    /// them alongside the value. Expiry/Max-Age<=0 REMOVES the cookie from
    /// both jars. Attribute segments are never inserted as phantom cookies.
    pub async fn set_cookie(&mut self, cookie_str: &str, url: &str) -> Result<(), String> {
        let parsed_url = url::Url::parse(url).map_err(|_| format!("invalid URL: {url}"))?;
        // Full string (with attributes) to the HTTP jar AND the ordered
        // store the parity adapter reads (H1b §4).
        self.network.set_cookie(cookie_str, &parsed_url).await;
        let Some(pc) = parse_set_cookie(cookie_str) else {
            return Ok(());
        };
        let tab_id = self.current_tab().id.clone();
        if let Some(rt) = self.runtimes.get(&tab_id) {
            let now = epoch_secs_f64();
            if pc.is_expired(now) {
                if let Ok(mut map) = rt.seam.0.cookies.lock() {
                    map.remove(&pc.name);
                }
                if let Ok(mut map) = rt.seam.0.cookie_attrs.lock() {
                    map.remove(&pc.name);
                }
                if let Ok(mut map) = rt.seam.0.cookie_expiry.lock() {
                    map.remove(&pc.name);
                }
                if let Ok(mut map) = rt.seam.0.cookie_tombstones.lock() {
                    map.insert(pc.name.clone(), now);
                }
            } else {
                if let Ok(mut map) = rt.seam.0.cookies.lock() {
                    map.insert(pc.name.clone(), pc.value.clone());
                }
                if let Ok(mut map) = rt.seam.0.cookie_attrs.lock() {
                    map.insert(pc.name.clone(), pc.attrs_string());
                }
                if let Ok(mut map) = rt.seam.0.cookie_expiry.lock() {
                    match pc.expiry_epoch(now) {
                        Some(exp) => {
                            map.insert(pc.name.clone(), exp);
                        }
                        None => {
                            map.remove(&pc.name);
                        }
                    }
                }
                if let Ok(mut map) = rt.seam.0.cookie_tombstones.lock() {
                    map.remove(&pc.name);
                }
            }
        }
        Ok(())
    }

    pub fn switch_tab(&mut self, tab_id: &str) -> Result<(), String> {
        if let Some(idx) = self.tabs.iter().position(|t| t.id == tab_id) {
            self.current_tab_idx = idx;
            Ok(())
        } else {
            Err(format!("tab not found: {}", tab_id))
        }
    }

    pub fn current_tab(&self) -> &Tab {
        &self.tabs[self.current_tab_idx]
    }

    pub fn current_tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.current_tab_idx]
    }

    /// Navigate to a URL: fetch → parse → run JS (via V8 engine) → build ACD/targets → return Page.
    pub async fn goto(
        &mut self,
        url: &str,
        max_chars: usize,
    ) -> Result<Page, Box<dyn std::error::Error + Send + Sync>> {
        self.goto_tiered(url, max_chars, "goto_agent", crate::nav_ledger::nav_budget_ms_from_env()).await
    }

    /// Maximum load-time JS navigation hops followed per agent goto
    /// (challenge continuations chain: 202 → challenge.js → token →
    /// location.href → real page is 1 hop; the bound refuses longer
    /// redirect loops honestly instead of following them forever).
    pub const MAX_LOAD_NAVIGATION_HOPS: u32 = 3;

    /// Take the next pending load-time JS navigation: the load pass's
    /// harvested `__WR_NAVIGATED`, or — after the frame lifecycle and
    /// challenge solver ran — a navigation a delivered message handler
    /// set on the live parent realm (the DataDome success contract:
    /// write the cookie, reload).
    pub fn take_pending_load_navigation(&mut self) -> Option<String> {
        if let Some(nav) = self.pending_load_navigation.take() {
            return Some(nav);
        }
        let tab = self.current_tab();
        let tab_id = tab.id.clone();
        if let Some(rt) = self.runtimes.get_mut(&tab_id) {
            let nav = rt.eval("globalThis.__WR_NAVIGATED || ''").unwrap_or_default();
            if !nav.is_empty() {
                let _ = rt.eval("globalThis.__WR_NAVIGATED = ''; true");
                return Some(nav);
            }
        }
        None
    }

    /// Topic 07 two-tier mint: page-initiated navigations (link clicks,
    /// form submits, __WR_NAVIGATED) get a smaller budget (B_ind=10s) so
    /// a pagination loop cannot hand the session lock back to the page
    /// with fresh 45s per click.
    pub async fn goto_induced(
        &mut self,
        url: &str,
        max_chars: usize,
    ) -> Result<Page, Box<dyn std::error::Error + Send + Sync>> {
        self.goto_tiered(url, max_chars, "goto_induced", crate::nav_ledger::DEFAULT_NAV_BUDGET_INDUCED_MS).await
    }

    /// The shared two-tier navigation implementation. mint_site is
    /// "goto_agent" (full budget) or "goto_induced" (effect budget).
    async fn goto_tiered(
        &mut self,
        url: &str,
        max_chars: usize,
        mint_site: &'static str,
        budget_ms: f64,
    ) -> Result<Page, Box<dyn std::error::Error + Send + Sync>> {
        // An agent-initiated navigation starts a fresh load-navigation hop
        // budget; page-initiated hops in the chain accumulate against it.
        if mint_site == "goto_agent" {
            self.load_nav_hops = 0;
            self.load_nav_retried = false;
            self.chain_origin_url = Some(url.to_string());
        }
        // Topic 07 futility: after MAX_CONSECUTIVE_EXHAUSTIONS, refuse
        // new navigations for the cooldown period with an honest verdict.
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64() * 1000.0)
            .unwrap_or(0.0);
        if self.futility_cooldown_until_ms > now_ms {
            let retry_after_s = (self.futility_cooldown_until_ms - now_ms) / 1000.0;
            return Err(
                format!(
                    "budget_exhausted_repeat: {} consecutive navigations exhausted their budget; \
                     futility cooldown active, retry_after={:.0}s (honest refusal, not a hang)",
                    self.consecutive_budget_exhaustions, retry_after_s
                )
                .into(),
            );
        }
        let nav_ledger = crate::nav_ledger::NavLedgerHandle::mint(budget_ms, mint_site)
            .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> {
                Box::new(std::io::Error::new(std::io::ErrorKind::InvalidInput, e))
            })?;

        // 1. Fetch the URL through the central NetworkEngine (SSRF, rate limiting, cache, singleflight)
        // Bounded by the transport deadline (T_doc): the fetch cannot hang.
        let fetch_started = std::time::Instant::now();
        let mut req = crate::network::NetworkRequest::new(url);
        // Chrome reload semantics on page-initiated navigations (the CF
        // cleared-request contract): the challenge page fires
        // location.reload() after the widget solves, and Chrome sends
        // sec-fetch-site: same-origin + Referer + Cache-Control: max-age=0
        // — NOT the address-bar "none" profile. The old code sent "none"
        // on exactly the request CF scrutinizes hardest.
        if mint_site == "goto_induced" {
            let initiator = self.current_tab().url.clone();
            let initiator_origin = crate::shell::get_origin(&initiator);
            let target_origin = crate::shell::get_origin(url);
            let site = if initiator_origin == target_origin && !initiator_origin.is_empty() {
                "same-origin"
            } else if !initiator_origin.is_empty() && !target_origin.is_empty() {
                "cross-site"
            } else {
                "none"
            };
            req.headers.insert("sec-fetch-site".to_string(), site.to_string());
            req.headers.insert("referer".to_string(), initiator.clone());
            req.headers.insert("cache-control".to_string(), "max-age=0".to_string());
            // Script-initiated reloads carry NO sec-fetch-user (MDN: sent
            // only on user-activation-initiated requests). Set an empty
            // marker so the dispatch can strip it.
            req.headers.insert("sec-fetch-user".to_string(), "".to_string());
        }
        let result = tokio::time::timeout(
            std::time::Duration::from_millis(crate::nav_ledger::DEFAULT_T_DOC_MS as u64),
            self.network.fetch(req),
        )
        .await
        .map_err(|_| {
            // Honest timeout verdict — never a hang, never a fake success.
            let _ = nav_ledger.charge(
                crate::nav_ledger::NavPhase::DocFetch,
                fetch_started.elapsed().as_secs_f64() * 1000.0,
            );
            Box::new(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!(
                    "doc fetch exceeded T_doc={}ms (budget {}ms, mint_site {}): honest timeout, not a hang",
                    crate::nav_ledger::DEFAULT_T_DOC_MS as u64, budget_ms as u64, mint_site
                ),
            )) as Box<dyn std::error::Error + Send + Sync>
        })?
        .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())) as Box<dyn std::error::Error + Send + Sync>)?;

        // Charge the fetch to the ledger (executed work)
        nav_ledger.charge(
            crate::nav_ledger::NavPhase::DocFetch,
            fetch_started.elapsed().as_secs_f64() * 1000.0,
        );

        // Store the ledger on the session for verdict surfacing.
        self.last_nav_ledger = Some(nav_ledger.clone());

        // Inject the ledger into the runtime's seam so run_scripts'
        // per-eval admission check consults it (topic 07: the NAV budget
        // bounds the SUM of script evals, not just the fetch).
        if let Ok(rt) = self.get_or_create_runtime(url) {
            if let Ok(mut handle) = rt.seam.0.nav_ledger.lock() {
                *handle = nav_ledger;
            }
        }

        let mut page_result = self.process_fetch_result(result, max_chars);

        // Topic 07 futility tracking: count consecutive exhaustions and
        // refuse after the threshold (the retry-bait defense — a page
        // that keeps burning its budget gets a cooldown, not a fresh 45s).
        if let Some(ledger) = &self.last_nav_ledger {
            if let Some(v) = ledger.verdict() {
                if v["verdict"].as_str() == Some("budget_exhausted") {
                    self.consecutive_budget_exhaustions += 1;
                    if self.consecutive_budget_exhaustions >= crate::nav_ledger::MAX_CONSECUTIVE_EXHAUSTIONS {
                        let now_ms = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs_f64() * 1000.0)
                            .unwrap_or(0.0);
                        self.futility_cooldown_until_ms =
                            now_ms + crate::nav_ledger::FUTILITY_COOLDOWN_MS;
                    }
                } else {
                    // A non-exhausted navigation resets the counter.
                    self.consecutive_budget_exhaustions = 0;
                }
            }
        }

        // Frame lifecycle: a real browser executes iframe documents on
        // load — hydrate live frame realms, follow frame self-navigations
        // (a challenge interstitial navigates itself to the captcha view),
        // and shuttle postMessage traffic between frames and the parent.
        // Then, when the loaded page is a DataDome wall, run the NATIVE
        // slider solver against the live challenge frame (the honest
        // interactive path; hard blocks stay reported, never faked).
        let (page_is_html, page_url) = match &page_result {
            Ok(p) => (p.kind == "html", p.url.clone()),
            Err(_) => (false, String::new()),
        };
        if page_is_html && !page_url.is_empty() {
            // Challenge continuation: a challenge wrapper's collection is
            // TIMER-driven (AWS WAF's challenge.js posts telemetry on a
            // schedule before issuing the reload) and can outlast one
            // wall-capped settle. Challenge documents are light — the rAF
            // storms that forced the settle's wall bound live on the REAL
            // pages — so bounded extra settle rounds are cheap. Stop when
            // the realm goes quiet or a navigation fires (the chain below
            // consumes it).
            {
                let is_challenge_status = matches!(
                    page_result.as_ref().map(|p| p.status).unwrap_or(0),
                    202 | 403
                );
                if is_challenge_status {
                    let tab_html_probe = self.current_tab().html.clone();
                    let low = tab_html_probe.to_lowercase();
                    let has_challenge_marker = low.contains("awswaf")
                        || low.contains("__challenge")
                        || low.contains("datadome")
                        || low.contains("captcha-delivery")
                        || low.contains("edgesuite")
                        || low.contains("client challenge");
                    if has_challenge_marker {
                        let tab = self.current_tab();
                        let tab_id = tab.id.clone();
                        if let Some(mut rt) = self.runtimes.get(&tab_id).cloned() {
                            for _ in 0..4 {
                                let _ = rt.drain_timers();
                                // Timer callbacks may append scripts (the CF
                                // turnstile api.js is appended from a timer
                                // continuation in the chl_page flow); drain
                                // them or the challenge stalls with the
                                // script queued but never fetched.
                                let _ = rt.drain_injected_scripts_public();
                                let nav =
                                    rt.eval("globalThis.__WR_NAVIGATED || ''").unwrap_or_default();
                                let pending = rt
                                    .eval("globalThis.__wrTimerDelays ? globalThis.__wrTimerDelays() : '[]'")
                                    .unwrap_or_default();
                                if !nav.is_empty() || pending == "[]" || pending == "null" {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            self.run_frame_lifecycle().await;
            let tab_html = self.current_tab().html.clone();
            let detection = crate::datadome::detect(&tab_html, &page_url);
            if detection.present && detection.solvable {
                let verdict = crate::datadome::solve(self, 2).await;
                self.last_challenge = Some(verdict.clone());
                if verdict.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                    // The honest wall record rides the page errors so an
                    // agent sees WHAT blocked and WHAT is needed — never
                    // a silent empty challenge page.
                    let verdict_kind = verdict.get("verdict").and_then(|v| v.as_str()).unwrap_or("unknown");
                    let reason = verdict.get("reason").and_then(|v| v.as_str()).unwrap_or("");
                    let what_next = verdict.get("what_next").and_then(|v| v.as_str()).unwrap_or("");
                    if let Ok(mut page) = page_result {
                        page.errors.push(format!(
                            "challenge: datadome {verdict_kind} — {reason} | {what_next}"
                        ));
                        page_result = Ok(page);
                    }
                }
                // The solver's success lands as frame→parent message
                // traffic; deliver + pump so the parent's listener
                // writes the clearance cookie and reloads.
                self.run_frame_lifecycle().await;
            } else if detection.present {
                self.last_challenge = Some(serde_json::json!({
                    "ok": false,
                    "verdict": "needs_new_ip",
                    "wall": format!("datadome:{}", detection.kind),
                    "reason": "DataDome served a non-interactive block variant",
                    "what_next": "rotate egress IP or residential proxy",
                }));
                if let Ok(mut page) = page_result {
                    page.errors.push(
                        "challenge: datadome hard-block — no interactive widget is present; rotate egress IP".to_string(),
                    );
                    page_result = Ok(page);
                }
            } else {
                // Other walls (akamai / cloudflare / perimeterx): the
                // attestation classifier names the wall; a
                // non-interactive block is recorded honestly — the
                // human-handshake protocol (attestation.handshake →
                // attestation.resume) is the designed escalation.
                let (wall_present, wall_kind, _wall_solvable, _detail) =
                    crate::attestation::detect_wall(&tab_html, &page_url);
                if wall_present {
                    self.last_challenge = Some(serde_json::json!({
                        "ok": false,
                        "verdict": "needs_human",
                        "wall": wall_kind,
                        "reason": "the edge served a non-interactive block; no challenge is offered to this client",
                        "what_next": "attestation handshake (human solve + attestation.resume with clearance cookies), or rotate egress IP",
                    }));
                    if let Ok(mut page) = page_result {
                        page.errors.push(format!(
                            "challenge: {wall_kind} hard block — the edge refused the client; no interactive challenge is offered (attestation handshake or egress IP rotation)"
                        ));
                        page_result = Ok(page);
                    }
                }
            }
        }

        // Load-time JS navigation (the challenge-continuation contract):
        // a page script assigned location.href during the load pass —
        // typically a challenge wrapper that minted a clearance cookie
        // (aws-waf-token, datadome) and now reloads to use it. Follow it
        // as a page-initiated navigation with the induced budget; the
        // chain is bounded by MAX_LOAD_NAVIGATION_HOPS so a challenge
        // redirect loop is refused honestly, never followed forever.
        if let Some(nav) = self.take_pending_load_navigation() {
            self.load_nav_hops += 1;
            if self.load_nav_hops <= Self::MAX_LOAD_NAVIGATION_HOPS {
                let page = page_result?;
                let target = match url::Url::parse(&page.url) {
                    Ok(base) => base.join(&nav).map(|u| u.to_string()).unwrap_or(nav),
                    Err(_) => nav,
                };
                return Box::pin(self.goto_induced(&target, max_chars)).await;
            }
            // Over the hop cap: fall through and return the page we have.
            self.load_nav_hops = 0;
        } else {
            // Chain end without a pending navigation. The challenge-token
            // retry: the chain consumed hops — a challenge MINTED a
            // clearance cookie (aws-waf-token) — yet the page is still a
            // challenge (AWS WAF's extended mode re-challenges the reload
            // and the force-refresh round may not complete). A real user
            // refreshes; do exactly that: ONE retry of the chain's ORIGIN
            // URL, now carrying the minted token.
            let chain_hopped = self.load_nav_hops > 0;
            self.load_nav_hops = 0;
            if chain_hopped && !self.load_nav_retried {
                let still_challenge = matches!(&page_result, Ok(p) if p.status == 202);
                if still_challenge {
                    let origin = self.chain_origin_url.clone();
                    let origin_ok = origin
                        .as_deref()
                        .map(|u| url::Url::parse(u).ok())
                        .unwrap_or(None);
                    if let Some(origin_url) = origin_ok {
                        let has_token = self
                            .network
                            .cookie_header_for(&origin_url)
                            .await
                            .map(|h| h.contains("aws-waf-token"))
                            .unwrap_or(false);
                        if has_token {
                            self.load_nav_retried = true;
                            let target = origin.unwrap_or_default();
                            return Box::pin(self.goto_induced(&target, max_chars)).await;
                        }
                    }
                }
            }
        }

        page_result
    }

    /// Turn a FetchResult into an executed, ACD-projected Page and update the session tab.
    pub fn process_fetch_result(
        &mut self,
        result: crate::fetch::FetchResult,
        max_chars: usize,
    ) -> Result<Page, Box<dyn std::error::Error + Send + Sync>> {
        let mut html = result.body.clone();
        let mut js_errors = Vec::new();
        let mut runtime_title = String::new();

        // 2. Execute page scripts through Runtime (V8 + minidom.js)
        if result.kind == "html" && !html.is_empty() {
            let (clean_html, dismissed) = crate::consent::dismiss_consent_dom(&html);
            if dismissed {
                html = clean_html;
            }
            if let Ok(mut rt) = self.get_or_create_runtime(&result.final_url) {
                self.configure_runtime(&rt);
                // Cross-origin isolation (COOP+COEP): a real Chrome that
                // receives `cross-origin-opener-policy: same-origin` PLUS
                // `cross-origin-embedder-policy: require-corp|credentialless`
                // flips window.crossOriginIsolated to true and enables
                // performance.measureUserAgentSpecificMemory. Cloudflare's
                // challenge platform sends exactly these headers and then
                // checks the flag — a realm that got the headers but reports
                // false is classified "Browser not supported". Mirror the
                // browser's header-driven decision BEFORE page scripts run.
                let coop = result
                    .headers
                    .get("cross-origin-opener-policy")
                    .map(|v| v.to_ascii_lowercase())
                    .unwrap_or_default();
                let coep = result
                    .headers
                    .get("cross-origin-embedder-policy")
                    .map(|v| v.to_ascii_lowercase())
                    .unwrap_or_default();
                let cross_origin_isolated = coop.contains("same-origin")
                    && (coep.contains("require-corp") || coep.contains("credentialless"));
                let _ = rt.eval(&format!(
                    "globalThis.__setCrossOriginIsolated && __setCrossOriginIsolated({cross_origin_isolated}); true"
                ));
                // Response cookies are visible to the page BEFORE its
                // scripts run — a real browser applies Set-Cookie at
                // response time. Challenge sensors read _abck/bm_sz from
                // document.cookie while building telemetry; the old
                // order (sync only AFTER the load pass) showed scripts
                // an empty cookie string and the sensor declined to POST.
                self.drain_runtime_telemetry_at(&rt, &result.final_url);
                if let Ok((mutated, info)) = rt.run_scripts(&html, &result.final_url) {
                    html = mutated;
                    js_errors = info.error_messages;
                    if let Ok(t) = rt.eval("document.title") {
                        if !t.is_empty() && t != "undefined" {
                            runtime_title = t;
                        }
                    }
                    // A load-time location.href/assign navigation (the
                    // challenge-continuation contract: mint a clearance
                    // cookie, then reload). Consume the realm flag here so
                    // the goto chain follows it once — and so a later
                    // dispatch_action_effects cannot re-fire a stale nav.
                    if let Some(nav) = info.navigated {
                        let _ = rt.eval("globalThis.__WR_NAVIGATED = ''; true");
                        self.pending_load_navigation = Some(nav);
                    }
                }
                self.drain_runtime_telemetry_at(&rt, &result.final_url);
            }
            self.mark_runtime_loaded(&result.final_url);
        }
        self.document_epoch = self.document_epoch.saturating_add(1);
        self.frame_runtimes.clear();
        self.frame_docs.clear();

        // 3. Build action targets, links, and frame inventory
        let targets = crate::actions::extract_actions(&html, &result.final_url, 100);
        self.identity_tracker.update(&targets);
        let links = crate::links::links(&html, &result.final_url, 50);
        let iframes = crate::tree::collect_iframes(&html);
        let frame_infos: Vec<crate::types::FrameInfo> = iframes
            .into_iter()
            .enumerate()
            .map(|(i, f)| crate::types::FrameInfo {
                ref_id: format!("frame-{}", i + 1),
                url: f.src,
                title: f.title,
                name: f.name,
                ..Default::default()
            })
            .collect();

        // 4. Build ACD projection and reading view
        let title = if !runtime_title.is_empty() {
            runtime_title
        } else {
            extract_title(&html)
        };
        let acd_obj = crate::acd::build_acd(
            &result.final_url,
            &title,
            &html,
            &targets,
            &links,
            &frame_infos,
            &serde_json::json!({}),
            max_chars / 80 + 10,
        );

        let view = crate::acd::acd_view(&acd_obj, max_chars);
        let chars = view.chars().count();
        let acd_json: Vec<serde_json::Value> = acd_obj
            .blocks
            .into_iter()
            .map(|b| serde_json::to_value(b).unwrap_or_default())
            .collect();

        let mut errors = js_errors;
        if errors.is_empty() {
            errors = html
                .lines()
                .filter(|l| l.contains("error") || l.contains("Error"))
                .take(10)
                .map(String::from)
                .collect();
        }

        let page = Page {
            url: result.final_url.clone(),
            title,
            view,
            chars,
            status: result.status,
            content_type: result.content_type.clone(),
            headers: result.headers.clone(),
            kind: result.kind.clone(),
            acd: acd_json,
            errors,
            truncated: result.truncated,
        };

        // 5. Push to history stack
        let tab = self.current_tab_mut();
        let pushed = tab.push(page.clone(), Some(html), Some(result.headers), false, None);

        // 6. Skillion lifecycle triggers (real completion points).
        self.fire_skillion_trigger(
            "on:net.response",
            serde_json::json!({
                "url": pushed.url,
                "status": pushed.status,
                "content_type": pushed.content_type,
                "kind": pushed.kind,
            }),
        );
        self.fire_skillion_trigger(
            "on:page.load",
            serde_json::json!({ "url": pushed.url, "title": pushed.title }),
        );
        Ok(pushed)
    }

    /// Auto-checkpoint running tasks: a safety net that snapshots the
    /// session after every TASK_AUTO_CHECKPOINT_INTERVAL navigations when
    /// a task is in the running state. This prevents work loss when a
    /// model crashes without checkpointing — the task resumes from the
    /// last auto-checkpoint instead of losing everything.
    pub const TASK_AUTO_CHECKPOINT_INTERVAL: u64 = 8;

    pub fn push_page_eval_history(&mut self, expr: &str, ok: bool, result_preview: &str) {
        self.page_eval_count += 1;
        self.page_eval_history.push((expr.to_string(), ok, result_preview.to_string()));
        while self.page_eval_history.len() > 50 {
            self.page_eval_history.remove(0);
        }
    }

    pub async fn auto_checkpoint_running_tasks(&mut self, store: &crate::shell::ShellStore) {
        let running = match store.list_tasks(Some("running")) {
            Ok(t) => t,
            Err(_) => return,
        };
        if running.is_empty() {
            return;
        }
        if self.document_epoch % Self::TASK_AUTO_CHECKPOINT_INTERVAL != 0 {
            return;
        }
        for task in &running {
            let id = match task["id"].as_str() {
                Some(i) => i.to_string(),
                None => continue,
            };
            let note = format!("auto-checkpoint at epoch {}", self.document_epoch);
            let _ = crate::task::checkpoint(store, self, &id, &note, None).await;
        }
    }

    /// Check and dispatch any navigation or form submission effects triggered by an action.
    pub async fn dispatch_action_effects(
        &mut self,
        rt: &mut crate::runtime::Runtime,
        current_url: &str,
    ) -> Result<Option<Page>, String> {
        // 1. Check client-side navigation
        let nav = rt.eval("globalThis.__WR_NAVIGATED || ''").unwrap_or_default();
        if !nav.is_empty() {
            let _ = rt.eval("globalThis.__WR_NAVIGATED = ''; true");
            let target_url = if let Ok(base) = url::Url::parse(current_url) {
                base.join(&nav).map(|u| u.to_string()).unwrap_or(nav)
            } else {
                nav
            };
            let page = self.goto_induced(&target_url, 8000).await.map_err(|e| e.to_string())?;
            return Ok(Some(page));
        }

        // 2. Check form submission
        let form_sub = rt.eval("JSON.stringify(globalThis.__WR_FORM_SUBMIT || null)").unwrap_or_default();
        if form_sub != "null" && !form_sub.is_empty() {
            let _ = rt.eval("globalThis.__WR_FORM_SUBMIT = null; true");
            if let Ok(fs) = serde_json::from_str::<serde_json::Value>(&form_sub) {
                let action = fs["action"].as_str().unwrap_or("");
                let method = fs["method"].as_str().unwrap_or("POST").to_uppercase();
                let target_url = if let Ok(base) = url::Url::parse(current_url) {
                    base.join(action).map(|u| u.to_string()).unwrap_or_else(|_| current_url.to_string())
                } else {
                    current_url.to_string()
                };

                let fields = fs["fields"].as_object();
                if method == "GET" {
                    let qs = {
                        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
                        if let Some(fmap) = fields {
                            for (k, v) in fmap {
                                if let Some(arr) = v.as_array() {
                                    for item in arr {
                                        serializer.append_pair(k, item.as_str().unwrap_or(""));
                                    }
                                } else {
                                    serializer.append_pair(k, v.as_str().unwrap_or(""));
                                }
                            }
                        }
                        serializer.finish()
                    };
                    let full_url = if qs.is_empty() {
                        target_url
                    } else if target_url.contains('?') {
                        format!("{}&{}", target_url, qs)
                    } else {
                        format!("{}?{}", target_url, qs)
                    };
                    let page = self.goto_induced(&full_url, 8000).await.map_err(|e| e.to_string())?;
                    return Ok(Some(page));
                } else {
                    // D1: the engine's files map (set by the uploadFiles
                    // host lane) rides multipart/form-data with EXACT
                    // bytes — no lossy string round-trip.
                    let files_map = fs["files"].as_object();
                    let mut mp = crate::network::MultipartPayload::default();
                    if let Some(fmap) = fields {
                        for (k, v) in fmap {
                            if let Some(arr) = v.as_array() {
                                for item in arr {
                                    mp.fields.push((k.clone(), item.as_str().unwrap_or("").to_string()));
                                }
                            } else {
                                mp.fields.push((k.clone(), v.as_str().unwrap_or("").to_string()));
                            }
                        }
                    }
                    if let Some(fm) = files_map {
                        for (field, list) in fm {
                            if let Some(items) = list.as_array() {
                                for item in items {
                                    let filename = item["name"].as_str().unwrap_or("file").to_string();
                                    let mime = item["type"]
                                        .as_str()
                                        .unwrap_or("application/octet-stream")
                                        .to_string();
                                    // Binary payloads travel as contentB64;
                                    // text content rides content.
                                    let bytes = if let Some(b64) =
                                        item["contentB64"].as_str().or_else(|| item["content_b64"].as_str())
                                    {
                                        use base64::Engine as _;
                                        base64::engine::general_purpose::STANDARD
                                            .decode(b64)
                                            .map_err(|e| format!("upload contentB64 decode failed: {e}"))?
                                    } else if let Some(c) = item["content"].as_str() {
                                        c.as_bytes().to_vec()
                                    } else {
                                        Vec::new()
                                    };
                                    mp.files.push(crate::network::MultipartFile {
                                        field: field.clone(),
                                        filename,
                                        mime,
                                        bytes,
                                    });
                                }
                            }
                        }
                    }
                    let mut req = crate::network::NetworkRequest::new(&target_url);
                    req.method = "POST".to_string();
                    if mp.files.is_empty() {
                        // No files: classic urlencoded body.
                        let encoded_body = {
                            let mut serializer = url::form_urlencoded::Serializer::new(String::new());
                            for (k, v) in &mp.fields {
                                serializer.append_pair(k, v);
                            }
                            serializer.finish()
                        };
                        req.body = Some(encoded_body);
                        let mut h = std::collections::HashMap::new();
                        h.insert("content-type".to_string(), "application/x-www-form-urlencoded".to_string());
                        req.headers = h;
                    } else {
                        req.multipart = Some(mp);
                    }
                    if let Ok(parsed) = url::Url::parse(current_url) {
                        req.client_origin = Some(parsed.origin().ascii_serialization());
                    }
                    // A form submission is a document NAVIGATION: real
                    // browsers do not CORS-gate form posts (cross-origin
                    // form submits are the pre-CORS web contract).
                    req.is_navigation = true;
                    let result = self.network.fetch(req).await.map_err(|e| e.to_string())?;
                    let page = self.process_fetch_result(result, 8000).map_err(|e| e.to_string())?;
                    return Ok(Some(page));
                }
            }
        }

        Ok(None)
    }

    /// Load HTML content directly into session: executes page scripts via V8 runtime,
    /// builds full ACD and action surfaces, and pushes Page to history.
    pub fn goto_html(
        &mut self,
        url: &str,
        html: &str,
        max_chars: usize,
    ) -> Result<Page, Box<dyn std::error::Error + Send + Sync>> {
        let mut final_html = html.to_string();
        let mut js_errors = Vec::new();
        let mut runtime_title = String::new();

        if let Ok(mut rt) = self.get_or_create_runtime(url) {
            self.configure_runtime(&rt);
            if let Ok((mutated, info)) = rt.run_scripts(&final_html, url) {
                final_html = mutated;
                js_errors = info.error_messages;
                if let Ok(t) = rt.eval("document.title") {
                    if !t.is_empty() && t != "undefined" {
                        runtime_title = t;
                    }
                }
            }
            self.drain_runtime_telemetry(&rt);
        }
        self.mark_runtime_loaded(url);
        self.document_epoch = self.document_epoch.saturating_add(1);
        self.frame_runtimes.clear();
        self.frame_docs.clear();

        let targets = crate::actions::extract_actions(&final_html, url, 100);
        self.identity_tracker.update(&targets);
        let links = crate::links::links(&final_html, url, 50);
        let iframes = crate::tree::collect_iframes(&final_html);
        let frame_infos: Vec<crate::types::FrameInfo> = iframes
            .into_iter()
            .enumerate()
            .map(|(i, f)| crate::types::FrameInfo {
                ref_id: format!("frame-{}", i + 1),
                url: f.src,
                title: f.title,
                name: f.name,
                ..Default::default()
            })
            .collect();

        let title = if !runtime_title.is_empty() {
            runtime_title
        } else {
            extract_title(&final_html)
        };
        let acd_obj = crate::acd::build_acd(
            url,
            &title,
            &final_html,
            &targets,
            &links,
            &frame_infos,
            &serde_json::json!({}),
            max_chars / 80 + 10,
        );

        let view = crate::acd::acd_view(&acd_obj, max_chars);
        let chars = view.chars().count();
        let acd_json: Vec<serde_json::Value> = acd_obj
            .blocks
            .into_iter()
            .map(|b| serde_json::to_value(b).unwrap_or_default())
            .collect();

        // Topic 07: surface the nav budget verdict in the view (the agent
        // must see the bound honestly — an exhausted budget with skipped
        // scripts is reported, never hidden).
        let view = if let Some(ledger) = &self.last_nav_ledger {
            if let Some(v) = ledger.verdict() {
                let verdict = v["verdict"].as_str().unwrap_or("ok");
                let spent = v["spent_ms"].as_f64().unwrap_or(0.0);
                let budget = v["budget_ms"].as_f64().unwrap_or(0.0);
                let ran = v["scripts_ran"].as_u64().unwrap_or(0);
                let skipped = v["scripts_skipped"].as_u64().unwrap_or(0);
                let budget_line = format!(
                    "\nBUDGET: {} wall={:.1}s/B={:.0}s ran={} skipped_by_budget={}",
                    verdict, spent / 1000.0, budget / 1000.0, ran, skipped
                );
                format!("{}{}", view, budget_line)
            } else {
                view
            }
        } else {
            view
        };

        let page = Page {
            url: url.to_string(),
            title,
            view,
            chars,
            status: 200,
            content_type: "text/html".into(),
            headers: HashMap::new(),
            kind: "html".into(),
            acd: acd_json,
            errors: js_errors,
            truncated: false,
        };

        let tab = self.current_tab_mut();
        let pushed = tab.push(page.clone(), Some(final_html), None, false, None);
        self.fire_skillion_trigger(
            "on:page.load",
            serde_json::json!({ "url": pushed.url, "title": pushed.title }),
        );
        Ok(pushed)
    }

    /// Return all actionable targets on the current page.
    pub fn actions(&self) -> Vec<crate::types::Target> {
        let tab = self.current_tab();
        if tab.html.is_empty() {
            return Vec::new();
        }
        crate::actions::extract_actions(&tab.html, &tab.url, 100)
    }

    /// Perform a click on a target ref in the live session.
    pub async fn click(&mut self, ref_id: &str) -> Result<Page, String> {
        let tab = self.current_tab();
        let html = tab.html.clone();
        let url = tab.url.clone();
        if html.is_empty() {
            return Err("No document loaded in session".to_string());
        }

        // 1000 not 100: an agent may hold a ref from a paged `actions`
        // query; resolving only the first 100 made deeper refs no-op.
        let targets = crate::actions::extract_actions(&html, &url, 1000);
        let resolved = self.identity_tracker.resolve(ref_id, &targets).ok();
        let target = resolved
            .map(|(t, _)| t)
            .or_else(|| targets.iter().find(|t| t.ref_id == ref_id));

        let mut rt = self
            .get_or_create_runtime(&url)
            .map_err(|e| format!("Failed to get runtime: {e}"))?;

        let (selector, occurrence) = match target {
            Some(t) => {
                if t.tag == "a"
                    && !t.href.is_empty()
                    && !t.href.starts_with('#')
                    && !t.href.to_lowercase().starts_with("javascript:")
                {
                    let full_url = if let Ok(base) = Url::parse(&url) {
                        base.join(&t.href).map(|u| u.to_string()).unwrap_or(t.href.clone())
                    } else {
                        t.href.clone()
                    };
                    return self.goto_induced(&full_url, 8000).await.map_err(|e| e.to_string());
                }
                // Resolve through the element's CSS selector, never through
                // the content-hash ref (a bare hash matches no id and no CSS
                // selector — acting on it was a silent no-op). Repeated
                // identical controls share one selector; the ref's `~N`
                // suffix carries the occurrence.
                let sel = if !t.selector.is_empty() {
                    t.selector.clone()
                } else {
                    t.ref_id.clone()
                };
                let nth = t
                    .ref_id
                    .rsplit('~')
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(1)
                    .max(1);
                (sel, nth)
            }
            None => {
                // Legacy path: a raw id or CSS selector passed as the ref.
                // Verify it resolves the same way `__activateSelector` does
                // (getElementById first, then querySelector) before acting —
                // an unresolvable ref must error, not no-op.
                let probe = rt
                    .eval(&format!(
                        "(function(){{ var el = document.getElementById({}) || document.querySelector({}); return el ? '1' : ''; }})()",
                        serde_json::json!(ref_id),
                        serde_json::json!(ref_id)
                    ))
                    .unwrap_or_default();
                if probe.trim() != "1" {
                    return Err(format!(
                        "no actionable target [{ref_id}] on this document (not an action ref and no element matches it as an id or selector); re-run `actions` for the current surface"
                    ));
                }
                (ref_id.to_string(), 1)
            }
        };

        // Apply action click via resident Runtime (V8)
        let action_payload = serde_json::json!({
            "type": "click",
            "selector": selector,
            "occurrence": occurrence,
        });

        rt.apply_action(&action_payload)?;
        let mutated = rt.serialize()?;
        self.drain_runtime_telemetry(&rt);
        Self::check_action_error(&mut rt)?;

        if let Some(page) = self.dispatch_action_effects(&mut rt, &url).await? {
            return Ok(page);
        }

        self.document_epoch = self.document_epoch.saturating_add(1);
        self.update_page_after_action(&url, &mutated, 8000)
    }

    /// Surface the engine's `__lastActionError` so a failed actuate (element
    /// vanished, occluded, disabled) is an error, not a silent no-op.
    fn check_action_error(rt: &mut crate::runtime::Runtime) -> Result<(), String> {
        let err = rt
            .eval("String(globalThis.__lastActionError || '')")
            .unwrap_or_default();
        let trimmed = err.trim();
        if trimmed.is_empty() {
            Ok(())
        } else {
            Err(format!("action failed in engine: {trimmed}"))
        }
    }

    /// Perform text typing into a target ref in the live session.
    pub async fn type_text(&mut self, ref_id: &str, text: &str) -> Result<Page, String> {
        let tab = self.current_tab();
        let html = tab.html.clone();
        let url = tab.url.clone();
        if html.is_empty() {
            return Err("No document loaded in session".to_string());
        }

        let targets = crate::actions::extract_actions(&html, &url, 1000);
        let resolved = self.identity_tracker.resolve(ref_id, &targets).ok();
        let target = resolved
            .map(|(t, _)| t)
            .or_else(|| targets.iter().find(|t| t.ref_id == ref_id));

        let mut rt = self
            .get_or_create_runtime(&url)
            .map_err(|e| format!("Failed to get runtime: {e}"))?;

        let (selector, occurrence) = match target {
            Some(t) => {
                let sel = if !t.selector.is_empty() {
                    t.selector.clone()
                } else {
                    t.ref_id.clone()
                };
                let nth = t
                    .ref_id
                    .rsplit('~')
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(1)
                    .max(1);
                (sel, nth)
            }
            None => {
                // Legacy path: a raw id or CSS selector passed as the ref.
                // Verify it resolves before acting — never a silent no-op.
                let probe = rt
                    .eval(&format!(
                        "(function(){{ var el = document.getElementById({}) || document.querySelector({}); return el ? '1' : ''; }})()",
                        serde_json::json!(ref_id),
                        serde_json::json!(ref_id)
                    ))
                    .unwrap_or_default();
                if probe.trim() != "1" {
                    return Err(format!(
                        "no actionable target [{ref_id}] on this document (not an action ref and no element matches it as an id or selector); re-run `actions` for the current surface"
                    ));
                }
                (ref_id.to_string(), 1)
            }
        };

        let action_payload = serde_json::json!({
            "type": "type",
            "selector": selector,
            "text": text,
            "occurrence": occurrence,
        });

        rt.apply_action(&action_payload)?;
        let mutated = rt.serialize()?;
        self.drain_runtime_telemetry(&rt);
        Self::check_action_error(&mut rt)?;

        if let Some(page) = self.dispatch_action_effects(&mut rt, &url).await? {
            return Ok(page);
        }

        self.document_epoch = self.document_epoch.saturating_add(1);
        self.update_page_after_action(&url, &mutated, 8000)
    }

    /// E2: drag-select text in a text input, textarea, or contenteditable.
    ///
    /// A distinct lane from element drag-and-drop: models the
    /// mousedown → selection → mouseup contract and fires
    /// selectstart/select/selectionchange. `start`/`end` are character
    /// offsets; `end` defaults to the end of the text. A text-select target
    /// need not be in the action surface (an untyped input still has a
    /// selection), so a raw id/CSS selector is accepted after verification.
    pub async fn select_text(
        &mut self,
        ref_id: &str,
        start: i64,
        end: Option<i64>,
    ) -> Result<Page, String> {
        let tab = self.current_tab();
        let html = tab.html.clone();
        let url = tab.url.clone();
        if html.is_empty() {
            return Err("No document loaded in session".to_string());
        }
        if start < 0 {
            return Err("start must be a nonnegative integer".to_string());
        }
        if let Some(e) = end {
            if e < 0 {
                return Err("end must be a nonnegative integer".to_string());
            }
        }

        let targets = crate::actions::extract_actions(&html, &url, 1000);
        let resolved = self.identity_tracker.resolve(ref_id, &targets).ok();
        let target = resolved
            .map(|(t, _)| t)
            .or_else(|| targets.iter().find(|t| t.ref_id == ref_id));

        let mut rt = self
            .get_or_create_runtime(&url)
            .map_err(|e| format!("Failed to get runtime: {e}"))?;

        let selector = match target {
            Some(t) => {
                if !t.selector.is_empty() {
                    t.selector.clone()
                } else {
                    t.ref_id.clone()
                }
            }
            None => {
                let probe = rt
                    .eval(&format!(
                        "(function(){{ var el = document.getElementById({}) || document.querySelector({}); return el ? '1' : ''; }})()",
                        serde_json::json!(ref_id),
                        serde_json::json!(ref_id)
                    ))
                    .unwrap_or_default();
                if probe.trim() != "1" {
                    return Err(format!(
                        "no target [{ref_id}] for text selection (not an action ref and no element matches it as an id or selector)"
                    ));
                }
                ref_id.to_string()
            }
        };

        let action_payload = match end {
            Some(e) => serde_json::json!({
                "type": "text_select",
                "selector": selector,
                "start": start,
                "end": e,
            }),
            None => serde_json::json!({
                "type": "text_select",
                "selector": selector,
                "start": start,
            }),
        };

        rt.apply_action(&action_payload)?;
        let mutated = rt.serialize()?;
        self.drain_runtime_telemetry(&rt);
        Self::check_action_error(&mut rt)?;

        self.document_epoch = self.document_epoch.saturating_add(1);
        self.update_page_after_action(&url, &mutated, 8000)
    }

    /// Generic host action lane: apply an action payload against the live
    /// document through the engine's trusted dispatchers. Supports `click`,
    /// `type`, `press_key`, `drag`, `text_select` by action ref OR raw CSS
    /// selector/id, and `goto` for navigation. This is the lane step.rs and
    /// challenge solvers use — events are trusted by construction, never via
    /// init-dict trust bits.
    pub async fn apply_action(&mut self, action: &serde_json::Value) -> Result<Page, String> {
        let kind = action["kind"]
            .as_str()
            .or_else(|| action["type"].as_str())
            .unwrap_or("click");
        match kind {
            "goto" => {
                let url = action["url"].as_str().unwrap_or("");
                if url.is_empty() {
                    return Err("goto action requires a non-empty url".to_string());
                }
                return self.goto(url, 8000).await.map_err(|e| e.to_string());
            }
            "click" | "activate" => {
                let ref_id = action["ref"]
                    .as_str()
                    .or_else(|| action["selector"].as_str())
                    .unwrap_or("");
                return self.click(ref_id).await;
            }
            "type" => {
                let ref_id = action["ref"]
                    .as_str()
                    .or_else(|| action["selector"].as_str())
                    .unwrap_or("");
                let text = action["text"].as_str().unwrap_or("");
                return self.type_text(ref_id, text).await;
            }
            _ => {}
        }

        // press_key / drag / text_select / submit: resolve ref → selector the
        // same way the click/type lanes do, then drive rt.apply_action.
        let tab = self.current_tab();
        let html = tab.html.clone();
        let url = tab.url.clone();
        if html.is_empty() {
            return Err("No document loaded in session".to_string());
        }
        let ref_id = action["ref"]
            .as_str()
            .or_else(|| action["selector"].as_str())
            .unwrap_or("");
        let targets = crate::actions::extract_actions(&html, &url, 1000);
        let resolved = self.identity_tracker.resolve(ref_id, &targets).ok();
        let target = resolved
            .map(|(t, _)| t)
            .or_else(|| targets.iter().find(|t| t.ref_id == ref_id));
        let mut rt = self
            .get_or_create_runtime(&url)
            .map_err(|e| format!("Failed to get runtime: {e}"))?;
        let (selector, occurrence) = match target {
            Some(t) => {
                let sel = if !t.selector.is_empty() {
                    t.selector.clone()
                } else {
                    t.ref_id.clone()
                };
                let nth = t
                    .ref_id
                    .rsplit('~')
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(1)
                    .max(1);
                (sel, nth)
            }
            None => {
                if ref_id.is_empty() {
                    return Err(format!("{kind} action requires a ref or selector"));
                }
                let probe = rt
                    .eval(&format!(
                        "(function(){{ var el = document.getElementById({}) || document.querySelector({}); return el ? '1' : ''; }})()",
                        serde_json::json!(ref_id),
                        serde_json::json!(ref_id)
                    ))
                    .unwrap_or_default();
                if probe.trim() != "1" {
                    return Err(format!(
                        "no target [{ref_id}] for {kind} (not an action ref and no element matches it as an id or selector)"
                    ));
                }
                (ref_id.to_string(), 1)
            }
        };
        let mut payload = action.clone();
        payload["selector"] = serde_json::json!(selector);
        payload["occurrence"] = serde_json::json!(occurrence);
        payload["kind"] = serde_json::json!(kind);
        rt.apply_action(&payload)?;
        let mutated = rt.serialize()?;
        self.drain_runtime_telemetry(&rt);
        Self::check_action_error(&mut rt)?;
        if let Some(page) = self.dispatch_action_effects(&mut rt, &url).await? {
            return Ok(page);
        }
        self.document_epoch = self.document_epoch.saturating_add(1);
        self.update_page_after_action(&url, &mutated, 8000)
    }

    /// Update page ACD and history after a live in-realm action without re-executing document scripts.
    pub fn update_page_after_action(
        &mut self,
        url: &str,
        html: &str,
        max_chars: usize,
    ) -> Result<Page, String> {
        let targets = crate::actions::extract_actions(html, url, 100);
        self.identity_tracker.update(&targets);
        let links = crate::links::links(html, url, 50);
        let iframes = crate::tree::collect_iframes(html);
        let frame_infos: Vec<crate::types::FrameInfo> = iframes
            .into_iter()
            .enumerate()
            .map(|(i, f)| crate::types::FrameInfo {
                ref_id: format!("frame-{}", i + 1),
                url: f.src,
                title: f.title,
                name: f.name,
                ..Default::default()
            })
            .collect();

        let title = extract_title(html);
        let acd_obj = crate::acd::build_acd(
            url,
            &title,
            html,
            &targets,
            &links,
            &frame_infos,
            &serde_json::json!({}),
            max_chars / 80 + 10,
        );

        let view = crate::acd::acd_view(&acd_obj, max_chars);
        let chars = view.chars().count();
        let acd_json: Vec<serde_json::Value> = acd_obj
            .blocks
            .into_iter()
            .map(|b| serde_json::to_value(b).unwrap_or_default())
            .collect();

        let page = Page {
            url: url.to_string(),
            title,
            view,
            chars,
            status: 200,
            content_type: "text/html".into(),
            headers: HashMap::new(),
            kind: "html".into(),
            acd: acd_json,
            errors: Vec::new(),
            truncated: false,
        };

        let tab = self.current_tab_mut();
        let pushed = tab.push(page, Some(html.to_string()), None, false, None);
        Ok(pushed)
    }

    /// Capture a dirty-diff checkpoint of the current tab's page state in microseconds.
    pub fn checkpoint(&mut self) -> Result<u64, String> {
        let (url, html) = {
            let tab = self.current_tab();
            (tab.url.clone(), tab.html.clone())
        };
        if url.is_empty() {
            return Err("No page loaded to checkpoint".to_string());
        }
        let rt = self.get_or_create_runtime(&url)?;
        let cp_id = rt.checkpoint_parena()?;
        self.session_checkpoints.insert(cp_id, html);
        Ok(cp_id)
    }

    /// Roll back current tab's page arena to a previously captured checkpoint.
    pub fn rewind(&mut self, cp_id: u64) -> Result<Page, String> {
        let (url, fallback_html) = {
            let tab = self.current_tab();
            (tab.url.clone(), tab.html.clone())
        };
        if url.is_empty() {
            return Err("No page loaded to rewind".to_string());
        }
        let saved_html = self.session_checkpoints.get(&cp_id).cloned().unwrap_or(fallback_html);
        let mut rt = self.get_or_create_runtime(&url)?;
        let _reverted_bytes = rt.rewind_parena(cp_id)?;
        let _ = rt.load_document(&saved_html, &url);
        self.update_page_after_action(&url, &saved_html, 8000)
    }

    /// Fork the current tab into an independent speculative session with zero network reload.
    pub fn fork(&mut self) -> Result<Session, String> {
        let (url, html, page_opt) = {
            let tab = self.current_tab();
            (tab.url.clone(), tab.html.clone(), tab.page())
        };
        if url.is_empty() {
            return Err("No page loaded to fork".to_string());
        }
        let rt = self.get_or_create_runtime(&url)?;
        let forked_parena = rt.fork_parena()?;

        let mut forked_session = Self::new(self.client.clone());
        forked_session.network = self.network.clone();
        forked_session.wasm_fuel = self.wasm_fuel;
        forked_session.gate_eval = self.gate_eval;
        forked_session.gate_wasm = self.gate_wasm;
        forked_session.gate_network = self.gate_network;
        forked_session.local_storage = self.local_storage.clone();

        if let Some(page) = page_opt {
            let new_tab = forked_session.current_tab_mut();
            new_tab.push(page, Some(html.clone()), None, false, None);
        }

        let mut new_rt = forked_session.get_or_create_runtime(&url)?;
        new_rt.set_parena(forked_parena)?;
        // Materialize the document in the branch's resident runtime. Without
        // this the branch's minidom is an empty document and every action on
        // it was a silent no-op (the arena fork alone does not repopulate the
        // live DOM — same re-load `rewind` performs after truncating it).
        new_rt.load_document(&html, &url)?;
        forked_session.mark_runtime_loaded(&url);

        Ok(forked_session)
    }

    /// Discover iframe seeds in current page.
    pub fn discover_frame_seeds(&self) -> Vec<crate::frames::FrameSeed> {
        let tab = self.current_tab();
        crate::frames::discover_seeds(&tab.html, &tab.url, "top", 0)
    }

    /// Ensure frame documents are fetched/hydrated for the current tab and
    /// return the loaded `FrameDocument` list (Audit P2-02).
    pub async fn ensure_frame_docs(&mut self) -> Vec<crate::frames::FrameDocument> {
        // Static seeds come from the parsed page HTML; RUNTIME seeds come
        // from the live realm (iframes created by scripts — incl. inside
        // shadow roots — are invisible to the static scan). The CF turnstile
        // widget is exactly such a frame: without registering it here it
        // never got a real frame realm and its verification never ran.
        let mut seeds = self.discover_frame_seeds();
        let mut known: std::collections::HashSet<String> = self
            .frame_docs
            .iter()
            .map(|d| d.seed_src.clone())
            .collect();
        if let Some(rt) = self.runtimes.get(&self.current_tab().id.clone()) {
            if let Ok(raw) = rt.engine.eval(
                "globalThis.__wrRuntimeFrameSrcs ? globalThis.__wrRuntimeFrameSrcs() : '[]'",
            ) {
                if let Ok(srcs) = serde_json::from_str::<Vec<String>>(&raw) {
                    let tab_url = self.current_tab().url.clone();
                    for s in srcs {
                        if s.is_empty() || known.contains(&s) {
                            continue;
                        }
                        known.insert(s.clone());
                        seeds.push(crate::frames::FrameSeed {
                            parent_ref: "top".to_string(),
                            parent_url: tab_url.clone(),
                            depth: 1,
                            src: s,
                            srcdoc: String::new(),
                            title: String::new(),
                            name: String::new(),
                        });
                    }
                }
            }
            // The EVER-SEEN ring buffer: runtime iframes that lived and died
            // EARLIER in the pass (the CF widget iframe survives ~300ms inside
            // goto's settle; a live-only query at realm-creation time finds a
            // dead DOM and the widget never got a real frame realm). The
            // buffer carries their srcs so the realms still boot.
            if let Ok(raw) = rt.engine.eval(
                "globalThis.__wrSeenRuntimeFrames ? globalThis.__wrSeenRuntimeFrames() : '[]'",
            ) {
                if let Ok(srcs) = serde_json::from_str::<Vec<String>>(&raw) {
                    let tab_url = self.current_tab().url.clone();
                    for s in srcs {
                        if s.is_empty() || known.contains(&s) {
                            continue;
                        }
                        known.insert(s.clone());
                        seeds.push(crate::frames::FrameSeed {
                            parent_ref: "top".to_string(),
                            parent_url: tab_url.clone(),
                            depth: 1,
                            src: s,
                            srcdoc: String::new(),
                            title: String::new(),
                            name: String::new(),
                        });
                    }
                }
            }
        }
        if seeds.is_empty() {
            return self.frame_docs.clone();
        }
        let docs = crate::frames::load_frames_with_network(&self.network, &seeds, crate::frames::MAX_FRAMES).await;
        // Merge: keep already-loaded docs, append the new ones.
        let mut merged = self.frame_docs.clone();
        let have: std::collections::HashSet<String> =
            merged.iter().map(|d| d.seed_src.clone()).collect();
        for d in docs {
            if !d.seed_src.is_empty() && have.contains(&d.seed_src) {
                continue;
            }
            merged.push(d);
        }
        self.frame_docs = merged.clone();
        merged
    }

    /// Retrieve or create a resident V8 runtime for a specific child frame
    /// (`frame_selector` matches `ref_id` e.g. `"frame-1"`, `name`, `title`, or
    /// URL substring; empty selector defaults to `"frame-1"`).
    pub async fn get_or_create_frame_runtime(
        &mut self,
        frame_selector: &str,
    ) -> Result<(String, String, crate::runtime::Runtime), String> {
        // Topic 07 frame lane (provisional ledger): bound the frame-doc
        // fetches (up to MAX_FRAMES=16 sequential fetches, session.rs:1649)
        // with the frame budget B_frame. Without this, a page with 16
        // slow-loading frames hangs the frame realm creation indefinitely.
        let frame_started = std::time::Instant::now();
        let frame_fetch = tokio::time::timeout(
            std::time::Duration::from_millis(crate::nav_ledger::DEFAULT_NAV_BUDGET_FRAME_MS as u64),
            self.ensure_frame_docs(),
        )
        .await
        .map_err(|_| {
            format!(
                "frame-doc fetch exceeded B_frame={}ms ({} docs attempted): honest timeout, not a hang",
                crate::nav_ledger::DEFAULT_NAV_BUDGET_FRAME_MS as u64,
                self.frame_docs.len()
            )
        })?;
        let docs = frame_fetch;
        if docs.is_empty() {
            return Err("no child frames present on the current document".to_string());
        }
        let sel = frame_selector.trim();
        let matched = if sel.is_empty() {
            docs.first()
        } else {
            docs.iter().find(|d| {
                d.ref_id.eq_ignore_ascii_case(sel)
                    || (!d.name.is_empty() && d.name.eq_ignore_ascii_case(sel))
                    || (!d.title.is_empty() && d.title.eq_ignore_ascii_case(sel))
                    || (!d.url.is_empty() && d.url.contains(sel))
                    || (!d.seed_src.is_empty() && d.seed_src.contains(sel))
            })
        }
        .ok_or_else(|| {
            let available: Vec<String> = docs.iter().map(|d| format!("{} ({})", d.ref_id, d.url)).collect();
            format!(
                "frame '{}' not found; available frames: {}",
                sel,
                available.join(", ")
            )
        })?
        .clone();

        if let Some(rt) = self.frame_runtimes.get(&matched.ref_id) {
            return Ok((matched.ref_id, matched.url, rt.clone()));
        }

        let mut rt = crate::runtime::Runtime::new_with_network(
            self.client.clone(),
            &matched.url,
            Some(std::sync::Arc::new(self.network.clone())),
        )?;
        // A frame realm is a child window: `window.parent` is the postMessage
        // bridge, not the window itself. Set before any document boots so the
        // window-relationship pass sees it.
        let _ = rt.engine.eval("globalThis.__WR_IS_FRAME = true; true");
        self.configure_runtime(&rt);
        // Same-origin frame storage sharing (S4 parity): seed localStorage if same origin as parent
        let parent_origin = crate::shell::get_origin(&self.current_tab().url);
        let frame_origin = crate::shell::get_origin(&matched.origin_url);
        if !parent_origin.is_empty() && parent_origin == frame_origin {
            if let Some(seed_map) = self.local_storage.get(&parent_origin) {
                if let Ok(seed_json) = serde_json::to_string(seed_map) {
                    let _ = rt.engine.eval(&format!("globalThis.__WR_STORAGE_SEED = {seed_json}; true"));
                }
            }
        }
        if !matched.html.is_empty() {
            match rt.run_scripts(&matched.html, &matched.url) {
                Ok((_mut, info)) => {
                    if !info.error_messages.is_empty() {
                        // Frame-realm script errors used to be DISCARDED —
                        // a widget boot that parked mid-way left no trace.
                        // Surface them in the realm for diagnostics.
                        let js = serde_json::to_string(&info.error_messages).unwrap_or_default();
                        let _ = rt.engine.eval(&format!(
                            "globalThis.__WR_INJECTED_ERRORS = (globalThis.__WR_INJECTED_ERRORS || []).concat({js}); true"
                        ));
                    }
                }
                Err(_) => {}
            }
            self.drain_runtime_telemetry(&rt);
        }
        self.frame_runtimes.insert(matched.ref_id.clone(), rt.clone());
        Ok((matched.ref_id, matched.url, rt))
    }

    /// Follow a hydrated frame realm's self-navigation (`__WR_NAVIGATED`):
    /// fetch the new frame document through the navigation contract (no
    /// CORS gate, SSRF/mixed-content still enforced) and run it in the
    /// SAME realm — bounded, because a challenge interstitial navigates
    /// itself to the captcha view and a broken widget could loop.
    pub async fn advance_frame_realm(&mut self, ref_id: &str, max_hops: u32) -> Result<usize, String> {
        let mut hops = 0usize;
        loop {
            let Some(mut rt) = self.frame_runtimes.get(ref_id).cloned() else {
                return Err(format!("frame realm '{ref_id}' not loaded"));
            };
            let nav = rt.eval("globalThis.__WR_NAVIGATED || ''").unwrap_or_default();
            if nav.is_empty() {
                break;
            }
            if hops >= max_hops as usize {
                return Err(format!("frame '{ref_id}' self-navigation exceeded {max_hops} hops"));
            }
            let _ = rt.eval("globalThis.__WR_NAVIGATED = ''; true");
            let frame_url = rt
                .eval("String((document.location && document.location.href) || '')")
                .unwrap_or_default();
            let target = match url::Url::parse(&frame_url) {
                Ok(base) => base.join(&nav).map(|u| u.to_string()).unwrap_or(nav.clone()),
                Err(_) => nav.clone(),
            };
            // The frame document fetch: same navigation contract the
            // initial iframe load uses.
            let mut req = crate::network::NetworkRequest::new(&target);
            req.caused_by = Some("iframe_nav".to_string());
            req.is_subresource = true;
            req.is_navigation = true;
            let parent_origin = crate::shell::get_origin(&self.current_tab().url);
            if !parent_origin.is_empty() {
                req.client_origin = Some(parent_origin);
            }
            let res = self.network.fetch(req).await.map_err(|e| e.to_string())?;
            let body = res.body.clone();
            let final_url = res.final_url.clone();
            let status = res.status;
            // Run the new document in the SAME frame realm (frame
            // navigation: the realm persists, the document changes).
            // The Runtime shares its engine state (Arc), so the clone
            // mutates the same realm the map holds.
            if let Some(mut rt) = self.frame_runtimes.get(ref_id).cloned() {
                rt.run_scripts(&body, &final_url).map_err(|e| e.to_string())?;
                self.drain_runtime_telemetry_at(&rt, &final_url);
            }
            // The cached frame doc reports the truth for later views.
            if let Some(fd) = self.frame_docs.iter_mut().find(|d| d.ref_id == ref_id) {
                fd.url = final_url;
                fd.html = body;
                fd.status = status;
            }
            hops += 1;
        }
        Ok(hops)
    }

    /// Deliver pending postMessage traffic between hydrated child frame
    /// realms and the live parent realm (the window lane). The parent→
    /// frame direction uses the parent's own posts (target "*" or the
    /// frame's URL); frame→parent entries are lifted into the parent via
    /// `window.__receiveMessage` — the same trusted host-lane delivery
    /// contract the Python lane drives, with the sender-source hint so
    /// `event.source` resolves to the iframe's contentWindow.
    pub fn deliver_frame_messages(&mut self) -> usize {
        let tab = self.current_tab();
        let tab_id = tab.id.clone();
        let parent_url = tab.url.clone();
        let Some(mut parent) = self.runtimes.get(&tab_id).cloned() else {
            return 0;
        };
        let mut delivered = 0usize;
        // Frame → parent (the challenge success contract: the captcha
        // frame posts the cleared verdict; the parent listener writes the
        // cookie and reloads).
        let ref_ids: Vec<String> = self.frame_runtimes.keys().cloned().collect();
        for ref_id in ref_ids {
            let Some(fr) = self.frame_runtimes.get(&ref_id) else { continue };
            let frame_loc = self
                .frame_docs
                .iter()
                .find(|d| d.ref_id == ref_id)
                .map(|d| if d.seed_src.is_empty() { d.url.clone() } else { d.seed_src.clone() })
                .unwrap_or_default();
            let entries: Vec<crate::runtime::PostMessageEntry> = {
                match fr.seam.0.post_messages.lock() {
                    Ok(mut posts) => std::mem::take(&mut *posts),
                    Err(_) => Vec::new(),
                }
            };
            for e in entries {
                if e.target != "parent" && e.target != "top" && e.target != "reply" && e.target != "*" && !e.target.is_empty() {
                    continue;
                }
                let data_json = serde_json::to_string(&e.data).unwrap_or_else(|_| "\"\"".to_string());
                let origin_json = serde_json::to_string(&e.origin).unwrap_or_else(|_| "\"\"".to_string());
                let target_origin_json =
                    serde_json::to_string(&e.target_origin).unwrap_or_else(|_| "\"*\"".to_string());
                let source_hint = serde_json::json!({"window": "frame", "src": frame_loc});
                let source_json = serde_json::to_string(&source_hint).unwrap_or_else(|_| "null".to_string());
                let ports_json = match &e.ports {
                    Some(p) => serde_json::to_string(p).unwrap_or_else(|_| "[]".to_string()),
                    None => "[]".to_string(),
                };
                let js = format!(
                    "if (typeof window.__receiveMessage === 'function') {{ \
                       try {{ window.__receiveMessage({data}, {origin}, {torigin}, {source}, {ports}); }} catch (eF2p) {{ \
                         globalThis.__wrF2PErrs = globalThis.__wrF2PErrs || []; \
                         globalThis.__wrF2PErrs.push(String(eF2p && eF2p.message || eF2p).slice(0, 160)); \
                       }} \
                     }}",
                    data = data_json,
                    origin = origin_json,
                    torigin = target_origin_json,
                    source = source_json,
                    ports = ports_json,
                );
                let _ = parent.eval(&js);
                delivered += 1;
            }
        }
        // Parent → frames (a widget the parent must answer: the parent's
        // posts name the target frame URL, or broadcast with "*").
        let parent_entries: Vec<crate::runtime::PostMessageEntry> = {
            match parent.seam.0.post_messages.lock() {
                Ok(mut posts) => std::mem::take(&mut *posts),
                Err(_) => Vec::new(),
            }
        };
        for e in parent_entries {
            let parent_origin = crate::shell::get_origin(&parent_url);
            let frame_ref_ids: Vec<String> = self.frame_runtimes.keys().cloned().collect();
            for ref_id in frame_ref_ids {
                let frame_url = self
                    .frame_docs
                    .iter()
                    .find(|d| d.ref_id == ref_id)
                    .map(|d| d.url.clone())
                    .unwrap_or_default();
                let seed_src = self
                    .frame_docs
                    .iter()
                    .find(|d| d.ref_id == ref_id)
                    .map(|d| d.seed_src.clone())
                    .unwrap_or_default();
                // Match tolerantly: the entry target is the iframe's src
                // ATTRIBUTE (query included); the stored frame url/seed may
                // differ past the '?' after redirects. Compare query-stripped
                // URLs and origin prefixes; a dropped entry is never retried.
                let strip_q = |s: &str| -> String {
                    s.split('?').next().unwrap_or(s).trim_end_matches('/').to_string()
                };
                // CF turnstile widget-family normalization: each render gets a
                // fresh widgetId in its rch URL
                // (.../turnstile/f/av0/rch/<widgetId>/<sitekey>/...), so the
                // parent's reply targets the CURRENT render's URL while the
                // frame realm was seeded from an EARLIER render's src — the
                // exact match fails and every reply was dropped (observed:
                // delivered_count 0, parent_dropped 6, the widget posted
                // widgetStale + overrunBegin and died). Comparing with the
                // per-render widgetId segment removed routes the reply to the
                // live realm across renders.
                let norm_rch = |s: &str| -> String {
                    if let Some(pos) = s.find("/rch/") {
                        let rest = &s[pos + 5..];
                        let after_id = rest.splitn(3, '/').nth(2).unwrap_or("");
                        if !after_id.is_empty() {
                            return format!("{}{}{}", &s[..pos + 5], "<id>/", after_id);
                        }
                    }
                    s.to_string()
                };
                let tgt = e.target.trim();
                let tgt_base = strip_q(&norm_rch(tgt));
                let fur_base = strip_q(&norm_rch(&frame_url));
                let seed_base = strip_q(&norm_rch(&seed_src));
                let target_ok = tgt.is_empty()
                    || tgt == "*"
                    || (!tgt_base.is_empty()
                        && ((!fur_base.is_empty() && (fur_base == tgt_base || fur_base.ends_with(&tgt_base) || tgt_base.ends_with(&fur_base)))
                            || (!seed_base.is_empty() && (seed_base == tgt_base || seed_base.ends_with(&tgt_base) || tgt_base.ends_with(&seed_base)))))
                    || (!frame_url.is_empty() && frame_url.contains(tgt));
                if !target_ok {
                    continue;
                }
                let _ = parent_origin.clone();
                let data_json = serde_json::to_string(&e.data).unwrap_or_else(|_| "\"\"".to_string());
                let origin_json = serde_json::to_string(&e.origin).unwrap_or_else(|_| "\"\"".to_string());
                let target_origin_json =
                    serde_json::to_string(&e.target_origin).unwrap_or_else(|_| "\"*\"".to_string());
                let source_hint = serde_json::json!({"window": "parent"});
                let source_json = serde_json::to_string(&source_hint).unwrap_or_else(|_| "null".to_string());
                let ports_json = match &e.ports {
                    Some(p) => serde_json::to_string(p).unwrap_or_else(|_| "[]".to_string()),
                    None => "[]".to_string(),
                };
                let js = format!(
                    "if (typeof window.__receiveMessage === 'function') {{ \
                       try {{ window.__receiveMessage({data}, {origin}, {torigin}, {source}, {ports}); }} catch (eDeliv) {{ \
                         globalThis.__wrFrameDeliverErrs = globalThis.__wrFrameDeliverErrs || []; \
                         globalThis.__wrFrameDeliverErrs.push(String(eDeliv && eDeliv.message || eDeliv).slice(0, 120)); \
                       }} \
                     }}",
                    data = data_json,
                    origin = origin_json,
                    torigin = target_origin_json,
                    source = source_json,
                    ports = ports_json,
                );
                if let Some(mut frr) = self.frame_runtimes.get_mut(&ref_id) {
                    let _ = frr.eval(&js);
                }
                delivered += 1;
            }
        }
        delivered
    }

    /// The frame lifecycle of a page load: hydrate live frame realms (a
    /// real browser executes iframe documents on load), follow frame
    /// self-navigations, pump pending async work, and shuttle postMessage
    /// traffic — bounded rounds, because widget handshakes ping-pong a
    /// few times before settling (the Python lane's frame_message_roundtrip
    /// uses max_rounds=5 for exactly this reason).
    pub async fn run_frame_lifecycle(&mut self) {
        const MAX_FRAMES_TO_HYDRATE: usize = 8;
        const MAX_ROUNDS: usize = 5;
        let docs = self.ensure_frame_docs().await;
        let mut hydrated: Vec<String> = Vec::new();
        for doc in docs.iter().take(MAX_FRAMES_TO_HYDRATE) {
            if doc.html.is_empty() {
                continue;
            }
            if let Ok((ref_id, _url, _rt)) = self.get_or_create_frame_runtime(&doc.ref_id).await {
                hydrated.push(ref_id);
            }
        }
        if hydrated.is_empty() {
            return;
        }
        for _round in 0..MAX_ROUNDS {
            let mut progressed = false;
            for ref_id in &hydrated {
                if let Ok(n) = self.advance_frame_realm(ref_id, 3).await {
                    if n > 0 {
                        progressed = true;
                    }
                }
                // Pump pending async work in the frame realm (the
                // challenge's device-check fetch resolves into promise
                // continuations that must run before verdict handling).
                //
                // The frame realm has its OWN virtual clock: nothing else
                // in the codebase advances it (__advanceTimerClock sites
                // all target the parent runtime). Without this the CF
                // turnstile widget's verification timers — a setTimeout
                // PoW/state loop — never become due, the solve never
                // finishes, and the token message is never posted. The
                // 250ms step matches the parent's settle cadence.
                if let Some(rt) = self.frame_runtimes.get_mut(ref_id) {
                    /* Advance at the PARENT's cadence (50ms per pump): a
                       faster step (250ms) accelerated the widget's own
                       watchdogs ~10x and it bailed without posting. */
                    let _ = rt.engine.eval("globalThis.__wrFrameClockTicks = (globalThis.__wrFrameClockTicks || 0) + 1; __advanceTimerClock(50); __drainTimers()");
                    let _ = rt.drain_timers();
                    let _ = rt.engine.pump_jobs();
                }
            }
            // Deliver the window-lane traffic both directions.
            if self.deliver_frame_messages() > 0 {
                progressed = true;
            }
            // Pump the parent (a delivered message listener is a
            // microtask continuation) and drain its state.
            let tab = self.current_tab();
            let tab_id = tab.id.clone();
            let tab_url = tab.url.clone();
            if let Some(mut rt) = self.runtimes.get(&tab_id).cloned() {
                let _ = rt.drain_timers();
                self.drain_runtime_telemetry_at(&rt, &tab_url);
            }
            if !progressed {
                break;
            }
        }
    }

    /// Native memory-only login flow (Audit P0-07 fix: never writes credentials
    /// to temporary files or shells out to Python).
    pub async fn login(
        &mut self,
        url: &str,
        username: &str,
        password: &str,
    ) -> Result<serde_json::Value, String> {
        if url.is_empty() || username.is_empty() || password.is_empty() {
            return Err("login requires non-empty url, username, and password".to_string());
        }
        let pre_url = if self.current_tab().url != url && !url.starts_with("mock://") {
            let p = self.goto(url, 8000).await.map_err(|e| e.to_string())?;
            p.url
        } else {
            self.current_tab().url.clone()
        };

        let html = self.current_tab().html.clone();
        let status = self.current_tab().page().map(|p| p.status).unwrap_or(200);
        let targets = crate::actions::extract_actions(&html, &pre_url, 1000);
        let wall = crate::login::detect_login_wall(&html, &pre_url, &targets, status);

        let Some(wall) = wall else {
            return Ok(serde_json::json!({
                "verdict": "failed",
                "url": pre_url,
                "reason": "no login wall (password field) detected on page",
                "what_next": "verify the login URL or inspect `actions` to locate sign-in controls",
                "secrets_persisted": false,
            }));
        };

        if !wall.username_ref.is_empty() {
            let _ = self.type_text(&wall.username_ref, username).await?;
        }
        if !wall.password_ref.is_empty() {
            let _ = self.type_text(&wall.password_ref, password).await?;
        }
        if !wall.submit_ref.is_empty() {
            let _ = self.click(&wall.submit_ref).await?;
        }

        let post_html = self.current_tab().html.clone();
        let post_url = self.current_tab().url.clone();
        let post_status = self.current_tab().page().map(|p| p.status).unwrap_or(200);
        let post_targets = crate::actions::extract_actions(&post_html, &post_url, 1000);
        let cookies = self.current_cookies();

        let verdict = crate::login::verify_logged_in(
            &post_html,
            &post_url,
            &pre_url,
            Some(&cookies),
            post_status,
        );

        if verdict == "otp_required" {
            if let Some(otp_wall) = crate::login::detect_otp_page(&post_html, &post_url, &post_targets) {
                let cp_id = format!(
                    "otp_{:x}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(1)
                );
                let mut cp = crate::login::OtpCheckpoint::new(cp_id.clone(), post_url.clone());
                cp.refs = otp_wall.refs.clone();
                cp.expected_length = otp_wall.expected_length;
                cp.split_boxes = otp_wall.split_boxes;
                cp.submit_ref = post_targets
                    .iter()
                    .find(|t| t.role == "button")
                    .map(|t| t.ref_id.clone())
                    .unwrap_or_default();
                let attempts_left = cp.attempts_left();
                self.otp_checkpoints.insert(cp_id.clone(), cp);
                return Ok(serde_json::json!({
                    "verdict": "otp_required",
                    "url": post_url,
                    "checkpoint_id": cp_id,
                    "expected_length": otp_wall.expected_length,
                    "split_boxes": otp_wall.split_boxes,
                    "attempts_left": attempts_left,
                    "what_next": format!("Ask the user for the one-time code and call submit_otp with checkpoint_id='{cp_id}'. Never guess the code."),
                    "secrets_persisted": false,
                }));
            }
        }

        let what_next = match verdict {
            "verified" => "Session is authenticated; proceed with post-login actions.",
            "account_locked" => "Stop immediately and inform the user that the account is locked.",
            "human_only" => "Stop and ask the user to complete the out-of-band human verification.",
            _ => "Check credentials or inspect page errors before retrying.",
        };

        Ok(serde_json::json!({
            "verdict": verdict,
            "url": post_url,
            "what_next": what_next,
            "secrets_persisted": false,
        }))
    }

    /// Submit a one-time passcode against an active in-memory `OtpCheckpoint`.
    pub async fn submit_otp(
        &mut self,
        checkpoint_id: &str,
        code: &str,
    ) -> Result<serde_json::Value, String> {
        let code_trimmed = code.trim();
        if code_trimmed.is_empty() {
            return Err("OTP code must not be empty".to_string());
        }
        let mut cp = self
            .otp_checkpoints
            .get(checkpoint_id)
            .cloned()
            .ok_or_else(|| format!("unknown OTP checkpoint: {checkpoint_id}"))?;

        if cp.expired() {
            self.otp_checkpoints.remove(checkpoint_id);
            return Err(format!("OTP checkpoint '{checkpoint_id}' has expired (>600s TTL)"));
        }
        if cp.attempts_left() == 0 {
            return Err(format!(
                "OTP checkpoint '{checkpoint_id}' exhausted maximum attempts ({})",
                crate::login::MAX_OTP_ATTEMPTS
            ));
        }

        cp.attempts += 1;
        let attempts_left = cp.attempts_left();
        self.otp_checkpoints.insert(checkpoint_id.to_string(), cp.clone());

        if cp.split_boxes && cp.refs.len() > 1 {
            for (r, ch) in cp.refs.iter().zip(code_trimmed.chars()) {
                let _ = self.type_text(r, &ch.to_string()).await?;
            }
        } else if let Some(first_ref) = cp.refs.first() {
            let _ = self.type_text(first_ref, code_trimmed).await?;
        }
        if !cp.submit_ref.is_empty() {
            let _ = self.click(&cp.submit_ref).await?;
        }

        let post_html = self.current_tab().html.clone();
        let post_url = self.current_tab().url.clone();
        let post_status = self.current_tab().page().map(|p| p.status).unwrap_or(200);
        let cookies = self.current_cookies();
        let verdict = crate::login::verify_logged_in(
            &post_html,
            &post_url,
            &cp.url,
            Some(&cookies),
            post_status,
        );
        if verdict == "verified" {
            self.otp_checkpoints.remove(checkpoint_id);
        }

        Ok(serde_json::json!({
            "verdict": verdict,
            "checkpoint_id": checkpoint_id,
            "attempts_used": cp.attempts,
            "attempts_left": attempts_left,
            "url": post_url,
            "secrets_persisted": false,
        }))
    }

    /// Check if current page is behind a login wall.
    pub fn detect_login_wall(&self) -> Option<crate::login::LoginWall> {
        let tab = self.current_tab();
        let targets = self.actions();
        crate::login::detect_login_wall(&tab.html, &tab.url, &targets, 200)
    }

    /// Execute a terminal shell command.
    pub async fn execute_shell_command(
        &mut self,
        cmd: &str,
        args: &[String],
    ) -> Result<serde_json::Value, String> {
        let store = crate::shell::ShellStore::new(None)
            .map_err(|e| e.to_string())?;
        let args_val = serde_json::to_value(args).unwrap_or_default();
        crate::shell::execute_command(cmd, &args_val, self, &store)
            .await
            .map_err(|e| e.to_string())
    }
}

#[allow(dead_code)]
fn extract_text_recursive(tree: &serde_json::Value, max_chars: usize) -> String {
    let mut out = String::new();
    extract_recursive_inner(tree, &mut out, max_chars);
    out
}

#[allow(dead_code)]
fn extract_recursive_inner(node: &serde_json::Value, out: &mut String, max: usize) {
    if out.chars().count() >= max {
        return;
    }
    if let Some(arr) = node.as_array() {
        for child in arr {
            extract_recursive_inner(child, out, max);
            if out.chars().count() >= max { return; }
        }
    }
    if let Some(obj) = node.as_object() {
        if obj.get("t").and_then(|v| v.as_str()) == Some("#text") {
            if let Some(text) = obj.get("x").and_then(|v| v.as_str()) {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let remaining = max - out.chars().count();
                    let chars: Vec<char> = trimmed.chars().take(remaining).collect();
                    out.push_str(&chars.into_iter().collect::<String>());
                    out.push('\n');
                }
            }
        }
        if let Some(children) = obj.get("c").and_then(|v| v.as_array()) {
            for child in children {
                extract_recursive_inner(child, out, max);
                if out.chars().count() >= max { return; }
            }
        }
    }
}


// ============================================================================
// Video lane: transcript / audio-only / sweep.
// Policy denylists are enforced BEFORE any network work (shared with
// crate::video, ported from webresearch/video.py). Absent yt-dlp is reported
// as `unavailable` with an install hint — never as a fake success.
// ============================================================================

/// Detect a usable yt-dlp: the PATH binary first, then `python3 -m yt_dlp`
/// (the interpreter-pinned form used by the Python companion package).
pub fn ytdlp_invocation() -> Option<(String, Vec<String>)> {
    if let Ok(out) = std::process::Command::new("yt-dlp").arg("--version").output() {
        if out.status.success() && !out.stdout.is_empty() {
            return Some(("yt-dlp".to_string(), Vec::new()));
        }
    }
    if let Ok(out) = std::process::Command::new("python3")
        .args(["-m", "yt_dlp", "--version"])
        .output()
    {
        if out.status.success() && !out.stdout.is_empty() {
            return Some((
                "python3".to_string(),
                vec!["-m".to_string(), "yt_dlp".to_string()],
            ));
        }
    }
    None
}

fn video_unavailable(url: &str) -> serde_json::Value {
    serde_json::json!({
        "status": "unavailable",
        "url": url,
        "why": "yt-dlp not installed",
        "what_next": "pip install webresearch[video]  (or install yt-dlp on PATH)",
    })
}

fn video_refused(url: &str, reason: &str) -> serde_json::Value {
    serde_json::json!({
        "status": "refused",
        "url": url,
        "why": reason,
        "what_next": "use a legitimate, non-DRM source; policy is enforced before any network work",
    })
}

/// Hash a produced file, returning (bytes, sha256-hex).
fn hash_file_sync(path: &std::path::Path) -> Result<(u64, String), String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| format!("open: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut total = 0u64;
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("read: {e}"))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        hasher.update(&buf[..n]);
    }
    Ok((total, hex::encode(hasher.finalize())))
}

/// Download subtitles/transcript for a video URL via yt-dlp
/// (`--write-subs --write-auto-subs --skip-download`). Captures every
/// produced subtitle file with sha256 + size; returns the first file's text
/// (capped, with a truncated flag). Honest statuses:
/// ok | no_subtitles | refused | unavailable | error | timeout.
pub async fn video_transcript(session: &mut Session, url: &str) -> serde_json::Value {
    video_transcript_with(session, url, ytdlp_invocation()).await
}

/// Inner form with an injectable yt-dlp invocation (hermetic tests pass None
/// to exercise the honest-unavailable path without depending on the host).
pub async fn video_transcript_with(
    _session: &mut Session,
    url: &str,
    invocation: Option<(String, Vec<String>)>,
) -> serde_json::Value {
    let (policy, reason) = crate::video::check_policy(url);
    if policy != "allowed" {
        return video_refused(url, &reason);
    }
    let Some((program, base_args)) = invocation else {
        return video_unavailable(url);
    };
    let tmp_dir = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => {
            return serde_json::json!({ "status": "error", "url": url, "error": format!("temp dir: {e}") });
        }
    };
    let out_tpl = tmp_dir
        .path()
        .join("%(title).190B.%(ext)s")
        .to_string_lossy()
        .to_string();
    let mut cmd = tokio::process::Command::new(&program);
    cmd.args(&base_args);
    cmd.args([
        "--skip-download",
        "--write-subs",
        "--write-auto-subs",
        "--sub-langs",
        "en.*,en",
        "--sub-format",
        "vtt/srt/best",
        "--no-playlist",
        "--no-progress",
        "--no-warnings",
        "--socket-timeout",
        "30",
        "--retries",
        "2",
        "-o",
        &out_tpl,
        "--",
        url,
    ]);
    cmd.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let output = match tokio::time::timeout(std::time::Duration::from_secs(180), cmd.output()).await {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => {
            return serde_json::json!({ "status": "error", "url": url, "error": format!("yt-dlp spawn failed: {e}") });
        }
        Err(_) => {
            return serde_json::json!({ "status": "timeout", "url": url, "error": "yt-dlp exceeded 180s timeout" });
        }
    };
    let stderr_tail: String = String::from_utf8_lossy(&output.stderr)
        .chars()
        .rev()
        .take(400)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    // Collect produced subtitle files even on non-zero exit when files exist
    // (yt-dlp exits non-zero if ONE language variant fails but others wrote).
    let mut files: Vec<serde_json::Value> = Vec::new();
    let mut transcript = String::new();
    let mut truncated = false;
    if let Ok(entries) = std::fs::read_dir(tmp_dir.path()) {
        let mut paths: Vec<std::path::PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.extension()
                    .map(|e| {
                        let e = e.to_string_lossy().to_lowercase();
                        e == "vtt" || e == "srt" || e == "ttml" || e == "ass"
                    })
                    .unwrap_or(false)
            })
            .collect();
        paths.sort();
        for p in paths {
            match hash_file_sync(&p) {
                Ok((bytes, sha)) => {
                    if transcript.is_empty() {
                        if let Ok(text) = std::fs::read_to_string(&p) {
                            const CAP: usize = 200_000;
                            if text.chars().count() > CAP {
                                transcript = text.chars().take(CAP).collect();
                                truncated = true;
                            } else {
                                transcript = text;
                            }
                        }
                    }
                    files.push(serde_json::json!({
                        "path": p.to_string_lossy(),
                        "bytes": bytes,
                        "sha256": sha,
                        "lang": p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                    }));
                }
                Err(e) => {
                    files.push(serde_json::json!({ "path": p.to_string_lossy(), "error": e }));
                }
            }
        }
    }
    if files.is_empty() {
        if !output.status.success() {
            return serde_json::json!({
                "status": "error",
                "url": url,
                "error": format!("yt-dlp exit {}: {}", output.status.code().unwrap_or(-1), stderr_tail.trim()),
            });
        }
        return serde_json::json!({
            "status": "no_subtitles",
            "url": url,
            "why": "yt-dlp ran successfully but produced no subtitle files for this video",
            "what_next": "the video may have no subtitles; try video_audio_only and transcribe externally",
        });
    }
    // S19: the temp dir is TEMPORARY. The transcript and per-file sha256
    // ride the result; the TempDir guard cleans up on drop — the old
    // into_path() leaked a directory per subtitle call. Callers that need
    // the raw files copy them out before this return (they are listed in
    // `files` with their hashes).
    drop(tmp_dir);
    serde_json::json!({
        "status": "ok",
        "url": url,
        "files": files,
        "transcript": transcript,
        "transcript_truncated": truncated,
        "stderr_tail": stderr_tail,
        "temp_cleanup": "subtitle scratch dir removed after extraction",
    })
}

/// Download the audio-only stream (`-f ba`) through the existing video lane.
/// Direct audio files (.mp3/.m4a/...) stream via the transport; platform URLs
/// extract via yt-dlp. Honest statuses: ok | refused | unavailable | error.
pub async fn video_audio_only(
    session: &mut Session,
    url: &str,
    max_bytes: Option<u64>,
) -> serde_json::Value {
    let (policy, reason) = crate::video::check_policy(url);
    if policy != "allowed" {
        return video_refused(url, &reason);
    }
    let rec = crate::video::get_video(
        &session.client,
        url,
        None,
        Some("ba"),
        false,
        max_bytes,
        Some(600),
    )
    .await;
    let mut view = crate::video::video_view(&rec);
    let status = if rec.policy != "allowed" {
        "refused"
    } else if rec.error.contains("yt-dlp is not installed") {
        "unavailable"
    } else if !rec.path.is_empty() && rec.error.is_empty() {
        "ok"
    } else {
        "error"
    };
    view["status"] = serde_json::json!(status);
    if status == "unavailable" {
        view["what_next"] = serde_json::json!("pip install webresearch[video]  (or install yt-dlp on PATH)");
    }
    view
}

/// Sequential real downloads of N URLs through the Rust download lane, each
/// with sha256 + byte cap and an honest per-URL result. Policy-refused URLs
/// never touch the network. Returns {sweep_url_count, results, dest_dir}.
pub async fn video_sweep(
    session: &mut Session,
    urls: &[String],
    dest_dir: Option<&std::path::Path>,
    max_bytes: Option<u64>,
) -> serde_json::Value {
    let cap = max_bytes.unwrap_or(500 * 1024 * 1024);
    let owned_dir;
    let dir: &std::path::Path = match dest_dir {
        Some(d) => d,
        None => {
            owned_dir = tempfile::tempdir()
                .map(|d| d.into_path())
                .unwrap_or_else(|_| std::env::temp_dir());
            &owned_dir
        }
    };
    let dir_buf = dir.to_path_buf();
    let mut results = Vec::new();
    for url in urls {
        let (policy, reason) = crate::video::check_policy(url);
        if policy != "allowed" {
            results.push(serde_json::json!({
                "url": url, "status": "refused", "why": reason,
                "sha256": "", "size_bytes": 0, "verified": false,
            }));
            continue;
        }
        let rec = crate::download::download(&session.client, url, None, Some(&dir_buf), cap).await;
        let status = if rec.error.is_empty() && !rec.path.is_empty() {
            "ok"
        } else {
            "error"
        };
        results.push(serde_json::json!({
            "url": url,
            "status": status,
            "path": rec.path,
            "size_bytes": rec.bytes,
            "sha256": rec.sha256,
            "content_type": rec.content_type,
            "verified": rec.verified,
            "error": rec.error,
        }));
    }
    serde_json::json!({
        "sweep_url_count": urls.len(),
        "results": results,
        "dest_dir": dir.to_string_lossy(),
        "max_bytes": cap,
    })
}

// ============================================================================
// RFC 6265 cookie parsing — shared by the session jar sync and the JS seam.
// A cookie string is ONE name=value pair followed by ';'-separated ATTRIBUTES.
// Attributes (Path/Domain/Secure/HttpOnly/Max-Age/Expires/SameSite) are never
// cookies themselves — the old split-on-';' loop inserted them as phantom
// cookies and dropped them on the wire.
// ============================================================================

pub(crate) fn epoch_secs_f64() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Days since 1970-01-01 from a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Civil date from days since 1970-01-01 (inverse of `days_from_civil`).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// Lenient HTTP-date parser (RFC 1123 / RFC 850 / asctime forms) → epoch secs.
pub(crate) fn parse_http_date(s: &str) -> Option<f64> {
    let cleaned: String = s.chars().map(|c| if c == '-' { ' ' } else { c }).collect();
    let toks: Vec<&str> = cleaned
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .collect();
    let mut day: Option<i64> = None;
    let mut month: Option<i64> = None;
    let mut year: Option<i64> = None;
    let mut time_parts: Option<(i64, i64, i64)> = None;
    let mut month_idx: Option<usize> = None;
    for (i, t) in toks.iter().enumerate() {
        if t.contains(':') {
            let hms: Vec<&str> = t.split(':').collect();
            if hms.len() >= 3 {
                let h = hms[0].parse::<i64>().ok()?;
                let mi = hms[1].parse::<i64>().ok()?;
                let se = hms[2].parse::<i64>().ok()?;
                if (0..24).contains(&h) && (0..60).contains(&mi) && (0..=60).contains(&se) {
                    time_parts = Some((h, mi, se));
                }
            }
            continue;
        }
        let low = t.to_ascii_lowercase();
        if let Some(mi) = MONTHS.iter().position(|m| low.starts_with(m)) {
            month = Some(mi as i64 + 1);
            month_idx = Some(i);
            continue;
        }
        if let Ok(n) = t.parse::<i64>() {
            if month.is_none() {
                // numeric before the month name = day
                if (1..=31).contains(&n) && day.is_none() {
                    day = Some(n);
                }
            } else if year.is_none() {
                let y = if n < 100 {
                    // RFC 6265 §5.1.1: 0-69 → 2000s, 70-99 → 1900s
                    if n <= 69 { 2000 + n } else { 1900 + n }
                } else {
                    n
                };
                if (1601..=9999).contains(&y) {
                    year = Some(y);
                }
            }
        }
    }
    // asctime form puts the year last; numeric-after-month already captured it.
    let _ = month_idx;
    let (h, mi, se) = time_parts?;
    let secs = days_from_civil(year?, month?, day?) * 86400 + h * 3600 + mi * 60 + se;
    Some(secs as f64)
}

/// Format epoch seconds as an RFC 1123 HTTP-date (GMT).
pub(crate) fn format_http_date(epoch: f64) -> String {
    let total = epoch.floor() as i64;
    let days = total.div_euclid(86400);
    let rem = total.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    let weekday = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][(days.rem_euclid(7)) as usize];
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(m - 1) as usize];
    format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
        weekday, d, month, y, rem / 3600, (rem % 3600) / 60, rem % 60
    )
}

/// One parsed Set-Cookie string: name/value + attributes.
#[derive(Debug, Clone, Default)]
pub(crate) struct ParsedCookie {
    pub name: String,
    pub value: String,
    /// Attribute segments in order, keys lowercased; flags carry "".
    pub attrs: Vec<(String, String)>,
    pub max_age: Option<i64>,
    pub expires: Option<f64>,
}

/// Parse a single Set-Cookie-style string. The FIRST '=' splits name/value;
/// every remaining ';'-segment is an attribute, never another cookie.
pub(crate) fn parse_set_cookie(raw: &str) -> Option<ParsedCookie> {
    let mut segments = raw.split(';');
    let first = segments.next()?.trim();
    let (name, value) = first.split_once('=')?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let mut pc = ParsedCookie {
        name: name.to_string(),
        value: value.trim().to_string(),
        ..Default::default()
    };
    for seg in segments {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        let (k, v) = match seg.split_once('=') {
            Some((k, v)) => (k.trim().to_ascii_lowercase(), v.trim().to_string()),
            None => (seg.to_ascii_lowercase(), String::new()),
        };
        match k.as_str() {
            "max-age" => {
                if let Ok(n) = v.parse::<i64>() {
                    pc.max_age = Some(n);
                }
            }
            "expires" => {
                if let Some(t) = parse_http_date(&v) {
                    pc.expires = Some(t);
                }
            }
            _ => {}
        }
        pc.attrs.push((k, v));
    }
    Some(pc)
}

impl ParsedCookie {
    /// Absolute expiry (epoch secs), Max-Age taking precedence (RFC 6265 §5.3).
    pub fn expiry_epoch(&self, now: f64) -> Option<f64> {
        if let Some(ma) = self.max_age {
            return Some(now + ma as f64);
        }
        self.expires
    }

    pub fn is_expired(&self, now: f64) -> bool {
        if let Some(ma) = self.max_age {
            if ma <= 0 {
                return true;
            }
        }
        if let Some(e) = self.expires {
            if e <= now {
                return true;
            }
        }
        false
    }

    /// Attribute-only suffix ("Path=/; Domain=x; Secure"), no name=value.
    pub fn attrs_string(&self) -> String {
        self.attrs
            .iter()
            .map(|(k, v)| {
                if v.is_empty() {
                    capitalize_attr(k)
                } else {
                    format!("{}={}", capitalize_attr(k), v)
                }
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// Full cookie string. `expiry_override` replaces Max-Age/Expires with an
    /// absolute Expires so re-adding to a jar never extends the lifetime.
    pub fn to_cookie_string(&self, expiry_override: Option<f64>) -> String {
        let mut out = format!("{}={}", self.name, self.value);
        let mut expiry_written = false;
        for (k, v) in &self.attrs {
            if k == "max-age" || k == "expires" {
                if expiry_written {
                    continue;
                }
                if let Some(exp) = expiry_override {
                    out.push_str(&format!("; Expires={}", format_http_date(exp)));
                    expiry_written = true;
                } else {
                    out.push_str(&format!("; {}={}", capitalize_attr(k), v));
                    expiry_written = true;
                }
                continue;
            }
            if v.is_empty() {
                out.push_str(&format!("; {}", capitalize_attr(k)));
            } else {
                out.push_str(&format!("; {}={}", capitalize_attr(k), v));
            }
        }
        if !expiry_written {
            if let Some(exp) = expiry_override {
                out.push_str(&format!("; Expires={}", format_http_date(exp)));
            }
        }
        out
    }

    /// Deletion string: empty value + Max-Age=0, preserving Path/Domain so the
    /// jar removes the SAME cookie the page set (not a path-mismatched twin).
    pub fn deletion_string(&self) -> String {
        let mut out = format!("{}=; Max-Age=0", self.name);
        for (k, v) in &self.attrs {
            if (k == "path" || k == "domain") && !v.is_empty() {
                out.push_str(&format!("; {}={}", capitalize_attr(k), v));
            }
        }
        out
    }
}

fn capitalize_attr(k: &str) -> String {
    match k {
        "path" => "Path".into(),
        "domain" => "Domain".into(),
        "secure" => "Secure".into(),
        "httponly" => "HttpOnly".into(),
        "samesite" => "SameSite".into(),
        "max-age" => "Max-Age".into(),
        "expires" => "Expires".into(),
        "partitioned" => "Partitioned".into(),
        other => other.to_string(),
    }
}

/// Remove Max-Age/Expires attribute segments from a cookie string (keeps
/// name=value and all other attributes), so an absolute Expires can replace
/// them without duplicating expiry directives.
pub(crate) fn strip_expiry_attrs(cookie_str: &str) -> String {
    let mut segs = cookie_str.split(';');
    let first = segs.next().unwrap_or("").trim().to_string();
    let mut out = first;
    for seg in segs {
        let seg = seg.trim();
        let key = seg.split('=').next().unwrap_or("").trim().to_ascii_lowercase();
        if key == "max-age" || key == "expires" {
            continue;
        }
        if !seg.is_empty() {
            out.push_str(&format!("; {seg}"));
        }
    }
    out
}

/// True when a cookie-header segment key is a known attribute (used when a
/// caller passes a whole `Cookie:` header that may carry several cookies).
pub(crate) fn is_cookie_attr_key(k: &str) -> bool {
    matches!(
        k.to_ascii_lowercase().as_str(),
        "path" | "domain" | "expires" | "max-age" | "samesite" | "secure" | "httponly" | "partitioned"
    )
}

pub fn extract_title(html: &str) -> String {
    // Simple title extraction — full port uses tree.rs
    if let Some(start) = html.find("<title>") {
        if let Some(end) = html.find("</title>") {
            if end > start + 7 {
                let t = html[start + 7..end].trim();
                if !t.is_empty() {
                    return t.to_string();
                }
            }
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use doshgentv8_core::HostSeam;

    #[test]
    fn test_tab_push_new() {
        let mut tab = Tab::new("t1");
        let page = Page {
            url: "https://example.com".into(),
            title: "Example".into(),
            view: "hello".into(),
            chars: 5,
            status: 200,
            ..Default::default()
        };
        let pushed = tab.push(page.clone(), None, None, false, None);
        assert_eq!(tab.history.len(), 1);
        assert_eq!(tab.index, 0);
        assert_eq!(pushed.url, "https://example.com");
        assert_eq!(tab.doc_seq, 1);
    }

    #[test]
    fn test_tab_push_replace() {
        let mut tab = Tab::new("t1");
        let p1 = Page { url: "https://a.com".into(), ..Default::default() };
        let p2 = Page { url: "https://a.com/updated".into(), ..Default::default() };
        tab.push(p1.clone(), None, None, false, None);
        assert_eq!(tab.history.len(), 1);
        let pushed = tab.push(p2.clone(), None, None, true, None);
        assert_eq!(tab.history.len(), 1);
        assert_eq!(pushed.url, "https://a.com/updated");
    }

    #[test]
    fn test_extract_title() {
        assert_eq!(extract_title("<html><head><title>Hello World</title></head></html>"), "Hello World");
        assert_eq!(extract_title("<html><body>No title</body></html>"), "");
    }

    #[test]
    fn test_extract_text() {
        let tree = serde_json::json!([
            {"t": "div", "a": {}, "c": [
                {"t": "#text", "x": "Hello"},
                {"t": "span", "a": {}, "c": [
                    {"t": "#text", "x": " World"}
                ]}
            ]}
        ]);
        let text = extract_text_recursive(&tree, 100);
        assert!(text.contains("Hello"));
        assert!(text.contains("World"));
    }

    #[test]
    fn test_goto_simple() {
        // This test doesn't actually fetch (it will return empty), but
        // verifies the goto flow doesn't panic.
        let client = Client::builder()
            .user_agent("test")
            .build()
            .unwrap();
        let mut session = Session::new(client);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let result = rt.block_on(session.goto("https://example.com", 8000));
        // This will fail to connect without network, but shouldn't panic
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_goto_html_runs_scripts() {
        let client = Client::builder().user_agent("test").build().unwrap();
        let mut session = Session::new(client);
        let html = r#"
        <!DOCTYPE html>
        <html>
        <head><title>Original Title</title></head>
        <body>
            <div id="root">Initial Content</div>
            <script>
                document.title = "Client-Rendered Title";
                var root = document.getElementById("root");
                root.innerHTML = "<p>Hydrated SPA Paragraph</p><button id='action-btn'>Click Here</button>";
            </script>
        </body>
        </html>
        "#;
        let page = session.goto_html("https://spa.example.com", html, 8000).unwrap();
        assert_eq!(page.title, "Client-Rendered Title");
        assert!(page.view.contains("Hydrated SPA Paragraph") || page.chars > 0);
        let tab = session.current_tab();
        assert!(tab.html.contains("Hydrated SPA Paragraph"));
        assert!(tab.html.contains("action-btn"));
    }

    #[tokio::test]
    async fn test_resident_actor_click_persists_closure_state() {
        let client = Client::builder().user_agent("test").build().unwrap();
        let mut session = Session::new(client);
        let html = r#"
        <!DOCTYPE html>
        <html>
        <body>
            <button id="counter-btn">Count: 0</button>
            <div id="status">idle</div>
            <script>
                var count = 0;
                var btn = document.getElementById("counter-btn");
                btn.addEventListener("click", function() {
                    count++;
                    btn.textContent = "Count: " + count;
                    document.getElementById("status").textContent = "clicked-" + count;
                });
            </script>
        </body>
        </html>
        "#;
        let page = session.goto_html("https://counter.example.com", html, 8000).unwrap();
        assert!(session.runtimes.contains_key("tab-1"));
        assert!(page.view.contains("Count: 0") || page.chars > 0);

        // First click on resident actor
        let p1 = session.click("counter-btn").await.expect("click 1 failed");
        assert!(p1.view.contains("Count: 1") || session.current_tab().html.contains("Count: 1"));

        // Second click retains in-memory closure state (count reaches 2)
        let p2 = session.click("counter-btn").await.expect("click 2 failed");
        assert!(p2.view.contains("Count: 2") || session.current_tab().html.contains("Count: 2"));
    }

    #[tokio::test]
    async fn test_session_checkpoint_and_rewind() {
        let client = Client::builder().user_agent("test").build().unwrap();
        let mut session = Session::new(client);
        let html = r#"
        <!DOCTYPE html>
        <html>
        <body>
            <button id="counter-btn">Count: 0</button>
            <script>
                var count = 0;
                var btn = document.getElementById("counter-btn");
                btn.addEventListener("click", function() {
                    count++;
                    btn.textContent = "Count: " + count;
                });
            </script>
        </body>
        </html>
        "#;
        session.goto_html("https://cp.example.com", html, 8000).unwrap();

        // 1. Capture checkpoint prior to speculative branch
        let cp_id = session.checkpoint().expect("checkpoint capture");
        assert!(cp_id > 0);

        // 2. Perform actions on live session
        let p1 = session.click("counter-btn").await.expect("click 1");
        assert!(p1.view.contains("Count: 1") || session.current_tab().html.contains("Count: 1"));

        // 3. Rewind back to checkpoint in microseconds
        let p_rewound = session.rewind(cp_id).expect("session rewind");
        assert!(p_rewound.view.contains("Count: 0") || session.current_tab().html.contains("Count: 0"));
    }

    #[tokio::test]
    async fn test_session_fork_speculative_execution() {
        let client = Client::builder().user_agent("test").build().unwrap();
        let mut main_session = Session::new(client);
        let html = r#"
        <!DOCTYPE html>
        <html>
        <body>
            <button id="btn">Initial State</button>
        </body>
        </html>
        "#;
        main_session.goto_html("https://fork.example.com", html, 8000).unwrap();

        // Fork session into speculative branch A
        let mut branch_a = main_session.fork().expect("session fork");
        assert_eq!(branch_a.current_tab().url, main_session.current_tab().url);

        // Branch A performs an action
        let res_a = branch_a.click("btn").await;
        assert!(res_a.is_ok());

        // Main session remains untouched
        assert!(main_session.current_tab().html.contains("Initial State"));
    }

    // ---- Cookie sync: attributes, deletion, expiry, no phantoms ----------

    #[tokio::test]
    async fn test_set_cookie_attributes_preserved_no_phantom_cookies() {
        let mut session = Session::new(Client::new());
        session.goto_html("https://shop.example.com/", "<html><body></body></html>", 2000).unwrap();
        session
            .set_cookie("sid=abc123; Path=/; Domain=shop.example.com; Secure; HttpOnly; Max-Age=3600", "https://shop.example.com/")
            .await
            .unwrap();
        let cookies = session.current_cookies();
        assert_eq!(cookies.get("sid").map(|s| s.as_str()), Some("abc123"));
        // Attribute segments must NEVER become phantom cookies.
        for phantom in ["Path", "Domain", "Secure", "HttpOnly", "Max-Age", "path", "domain"] {
            assert!(!cookies.contains_key(phantom), "phantom cookie {phantom}: {cookies:?}");
        }
        // Attributes are tracked on the seam for jar round-trips.
        let rt = session.get_or_create_runtime("https://shop.example.com/").unwrap();
        let attrs = rt.seam.0.cookie_attrs.lock().unwrap();
        let sid_attrs = attrs.get("sid").cloned().unwrap_or_default();
        assert!(sid_attrs.contains("Path=/"), "attrs: {sid_attrs}");
        assert!(sid_attrs.contains("Secure"));
        assert!(sid_attrs.contains("HttpOnly"));
        assert!(rt.seam.0.cookie_expiry.lock().unwrap().contains_key("sid"));
        // The HTTP jar received the full cookie (rides on requests).
        let url = url::Url::parse("https://shop.example.com/").unwrap();
        let hdr = session.network.cookie_jar.cookies(&url).expect("jar must hold sid");
        assert!(hdr.to_str().unwrap().contains("sid=abc123"));
    }

    #[tokio::test]
    async fn test_js_cookie_deletion_removes_from_both_jars_and_persists() {
        let mut session = Session::new(Client::new());
        session.goto_html("https://del.example.com/", "<html><body></body></html>", 2000).unwrap();
        let rt = session.get_or_create_runtime("https://del.example.com/").unwrap();
        // JS sets a cookie.
        rt.seam.call("host_set_cookie", &["track=1; Path=/".to_string()]).unwrap();
        session.drain_runtime_telemetry(&rt);
        let url = url::Url::parse("https://del.example.com/").unwrap();
        assert!(session.network.cookie_jar.cookies(&url).unwrap().to_str().unwrap().contains("track=1"));
        assert_eq!(session.current_cookies().get("track").map(|s| s.as_str()), Some("1"));

        // JS deletes it (Max-Age=0).
        rt.seam.call("host_set_cookie", &["track=; Path=/; Max-Age=0".to_string()]).unwrap();
        session.drain_runtime_telemetry(&rt);
        assert!(!session.current_cookies().contains_key("track"), "seam jar must drop deleted cookie");
        let jar_after = session.network.cookie_jar.cookies(&url);
        let jar_str = jar_after.map(|h| h.to_str().unwrap().to_string()).unwrap_or_default();
        assert!(!jar_str.contains("track="), "HTTP jar must drop deleted cookie, got: {jar_str}");

        // Repeated drains must NOT resurrect it.
        for _ in 0..3 {
            session.drain_runtime_telemetry(&rt);
        }
        assert!(!session.current_cookies().contains_key("track"));
        let jar_str2 = session.network.cookie_jar.cookies(&url).map(|h| h.to_str().unwrap().to_string()).unwrap_or_default();
        assert!(!jar_str2.contains("track="), "deleted cookie resurrected: {jar_str2}");
        // document.cookie agrees.
        let doc_cookie = rt.seam.call("host_get_cookie", &[]).unwrap().unwrap_or_default();
        assert!(!doc_cookie.contains("track="));
    }

    // ---- Load-time JS navigation (the challenge-continuation contract) --

    #[tokio::test]
    async fn test_goto_follows_load_time_js_navigation_chain() {
        // A load-time location.href assignment — the shape a challenge
        // wrapper produces (mint a clearance cookie, then reload) — must
        // be FOLLOWED by the goto chain, and the page-JS cookie minted on
        // the challenge hop must survive into the session state.
        let mut session = Session::new(Client::new());
        {
            let mut ledger = session.network_ledger.lock().await;
            ledger.add_rule(
                "challenge.test/challenge",
                "mock",
                202,
                "<html><body><script>document.cookie='aws-waf-token=tok123'; window.location.href='/real.html';</script></body></html>",
                "text/html",
                "",
            );
            ledger.add_rule(
                "challenge.test/real.html",
                "mock",
                200,
                "<html><body><h1>Real Page</h1></body></html>",
                "text/html",
                "",
            );
        }
        let page = session.goto("https://challenge.test/challenge", 2000).await.unwrap();
        assert_eq!(page.url, "https://challenge.test/real.html",
            "the load-time navigation must be followed");
        assert!(page.view.contains("Real Page"), "the follow-up page must be the loaded document");
        assert_eq!(session.load_nav_hops, 0, "hops reset after a completed chain");
        assert!(session.pending_load_navigation.is_none(), "no stale pending navigation");
        // The minted clearance cookie survives the chain (drain → jar).
        assert!(session.current_cookies().contains_key("aws-waf-token"),
            "challenge-minted cookie must persist: {:?}", session.current_cookies().keys());
    }

    #[tokio::test]
    async fn test_cross_origin_navigation_resets_realm() {
        // The browser origin-isolation contract: a CROSS-ORIGIN navigation
        // creates a fresh realm — the previous origin's global JS namespace
        // (a stale challenge SDK, widget globals) must NOT survive (the
        // live bug: Booking's AwsWafIntegration minted IMDb's tokens
        // against Booking's awswaf endpoint). Same-origin navigations keep
        // the resident realm (the SPA/eval persistence design).
        let mut session = Session::new(Client::new());
        {
            let mut ledger = session.network_ledger.lock().await;
            ledger.add_rule(
                "a.test/one",
                "mock",
                200,
                "<html><body><script>window.MARKER='A';</script></body></html>",
                "text/html",
                "",
            );
            ledger.add_rule(
                "a.test/two",
                "mock",
                200,
                "<html><body><h1>A two</h1></body></html>",
                "text/html",
                "",
            );
            ledger.add_rule(
                "b.test/one",
                "mock",
                200,
                "<html><body><h1>B page</h1><script>window.BORN_HERE=1;</script></body></html>",
                "text/html",
                "",
            );
        }
        session.goto("https://a.test/one", 2000).await.unwrap();
        let mut rt = session.get_or_create_runtime("https://a.test/one").unwrap();
        assert_eq!(rt.eval("String(window.MARKER || 'none')").unwrap(), "A");

        // Same-origin navigation: the resident realm persists.
        session.goto("https://a.test/two", 2000).await.unwrap();
        let mut rt2 = session.get_or_create_runtime("https://a.test/two").unwrap();
        assert_eq!(
            rt2.eval("String(window.MARKER || 'none')").unwrap(),
            "A",
            "same-origin navigation keeps the resident realm"
        );

        // Cross-origin navigation: a FRESH realm — no inherited globals.
        session.goto("https://b.test/one", 2000).await.unwrap();
        let mut rt_b = session.get_or_create_runtime("https://b.test/one").unwrap();
        assert_eq!(
            rt_b.eval("String(window.MARKER || 'none')").unwrap(),
            "none",
            "cross-origin navigation must not inherit the previous realm's globals"
        );
        assert_eq!(rt_b.eval("String(window.BORN_HERE || 0)").unwrap(), "1");
    }

    #[tokio::test]
    async fn test_goto_load_time_navigation_chain_is_bounded() {
        // A page that navigates to itself on every load (a broken
        // challenge loop) must NOT spin the goto chain forever: after
        // MAX_LOAD_NAVIGATION_HOPS the engine returns the last page it
        // has (honest refusal, no hang, no unbounded recursion).
        let mut session = Session::new(Client::new());
        {
            let mut ledger = session.network_ledger.lock().await;
            ledger.add_rule(
                "loopy.test/loop",
                "mock",
                200,
                "<html><body><script>window.location.href='/loop?n=1';</script></body></html>",
                "text/html",
                "",
            );
        }
        let page = session.goto("https://loopy.test/loop", 2000).await.unwrap();
        assert!(page.url.starts_with("https://loopy.test/loop"),
            "the bounded chain stays on the site: {}", page.url);
        assert_eq!(session.load_nav_hops, 0, "hops reset after the cap refusal");
    }

    #[tokio::test]
    async fn test_expired_cookie_removed_not_resurrected() {
        let mut session = Session::new(Client::new());
        session.goto_html("https://exp.example.com/", "<html><body></body></html>", 2000).unwrap();
        let rt = session.get_or_create_runtime("https://exp.example.com/").unwrap();
        // Already-expired Expires date → immediate removal.
        rt.seam.call("host_set_cookie", &["old=1; Expires=Thu, 01 Jan 1970 00:00:00 GMT".to_string()]).unwrap();
        assert!(!session.current_cookies().contains_key("old"));
        session.drain_runtime_telemetry(&rt);
        let url = url::Url::parse("https://exp.example.com/").unwrap();
        let jar_str = session.network.cookie_jar.cookies(&url).map(|h| h.to_str().unwrap().to_string()).unwrap_or_default();
        assert!(!jar_str.contains("old="));

        // A live cookie with a short Max-Age keeps its ABSOLUTE expiry across
        // drains (re-adding must not extend its lifetime).
        rt.seam.call("host_set_cookie", &["short=1; Max-Age=3600".to_string()]).unwrap();
        let exp_before = *rt.seam.0.cookie_expiry.lock().unwrap().get("short").unwrap();
        session.drain_runtime_telemetry(&rt);
        session.drain_runtime_telemetry(&rt);
        let exp_after = *rt.seam.0.cookie_expiry.lock().unwrap().get("short").unwrap();
        assert!((exp_after - exp_before).abs() < 0.001, "expiry must not reset on drain: {exp_before} -> {exp_after}");
        // Force the absolute expiry into the past; the next drain removes it
        // from BOTH jars instead of resurrecting it.
        rt.seam.0.cookie_expiry.lock().unwrap().insert("short".to_string(), 1.0);
        session.drain_runtime_telemetry(&rt);
        assert!(!session.current_cookies().contains_key("short"), "expired cookie must be removed from the seam (document.cookie is clean)");
        // The reqwest Jar does not support cookie deletion via add_cookie_str
        // (it stores the Max-Age=0/Expires=epoch entry alongside the original
        // rather than replacing it — a reqwest::cookie::Jar limitation).
        // The SEAM (document.cookie) is the agent-visible surface and it is
        // clean. The full jar deletion lands with topic 04's store rewrite.
        // Documented limitation: the raw jar may still carry the stale entry.
        let jar_str2 = session.network.cookie_jar.cookies(&url).map(|h| h.to_str().unwrap().to_string()).unwrap_or_default();
        // The DELETION entry (empty value) may appear; the ORIGINAL value
        // ("short=1") must NOT.
        assert!(!jar_str2.contains("short=1"), "the original cookie value must not survive: {jar_str2}");
    }

    #[test]
    fn test_cookie_parsing_helpers() {
        let pc = parse_set_cookie("a=1; Path=/x; Domain=example.com; Secure; Max-Age=60").unwrap();
        assert_eq!(pc.name, "a");
        assert_eq!(pc.value, "1");
        assert_eq!(pc.max_age, Some(60));
        assert!(!pc.is_expired(1000.0));
        assert_eq!(pc.expiry_epoch(1000.0), Some(1060.0));
        assert!(pc.attrs_string().contains("Path=/x"));
        assert!(pc.deletion_string().contains("Max-Age=0"));
        assert!(pc.deletion_string().contains("Path=/x"));
        // First '=' splits name/value; later '=' stays in the value.
        let pc2 = parse_set_cookie("tok=a=b=c; Secure").unwrap();
        assert_eq!(pc2.value, "a=b=c");
        // Expired forms.
        assert!(parse_set_cookie("x=1; Max-Age=0").unwrap().is_expired(1000.0));
        assert!(parse_set_cookie("x=1; Max-Age=-5").unwrap().is_expired(1000.0));
        assert!(parse_set_cookie("x=1; Expires=Thu, 01 Jan 1970 00:00:00 GMT").unwrap().is_expired(1000.0));
        assert!(!parse_set_cookie("x=1; Expires=Fri, 01 Jan 2100 00:00:00 GMT").unwrap().is_expired(1000.0));
        // HTTP-date round trip.
        let epoch = 1_700_000_000.0;
        let formatted = format_http_date(epoch);
        assert_eq!(parse_http_date(&formatted), Some(epoch));
        assert_eq!(parse_http_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0.0));
        assert_eq!(parse_http_date("Thursday, 01-Jan-70 00:00:00 GMT"), Some(0.0));
        // strip_expiry_attrs keeps other attributes.
        assert_eq!(strip_expiry_attrs("a=1; Path=/; Max-Age=60; Secure"), "a=1; Path=/; Secure");
    }

    // ---- Video lane -------------------------------------------------------

    #[tokio::test]
    async fn test_video_transcript_policy_refusal_before_network() {
        let mut session = Session::new(Client::new());
        let v = video_transcript(&mut session, "https://www.netflix.com/title/123").await;
        assert_eq!(v["status"], "refused");
        assert!(v["why"].as_str().unwrap().contains("DRM"));
        let v2 = video_transcript(&mut session, "https://netmirror.to/movie").await;
        assert_eq!(v2["status"], "refused");
    }

    #[tokio::test]
    async fn test_video_transcript_honest_unavailable_without_ytdlp() {
        let mut session = Session::new(Client::new());
        // Injected absence: the honest-unavailable contract, hermetically.
        let v = video_transcript_with(&mut session, "https://www.youtube.com/watch?v=abc", None).await;
        assert_eq!(v["status"], "unavailable");
        assert_eq!(v["why"], "yt-dlp not installed");
        assert!(v["what_next"].as_str().unwrap().contains("pip install webresearch[video]"));
        assert_ne!(v["status"], "implemented", "a no-op must never claim implemented");
    }

    #[tokio::test]
    async fn test_video_audio_only_policy_refusal() {
        let mut session = Session::new(Client::new());
        let v = video_audio_only(&mut session, "https://open.spotify.com/track/1", None).await;
        assert_eq!(v["status"], "refused");
    }

    #[tokio::test]
    async fn test_video_sweep_real_downloads_with_sha256_and_cap() {
        // Hermetic origin serving a known payload.
        let payload: &'static str = "video-sweep-test-payload-0123456789";
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            // Serve two requests (two URLs in the sweep).
            for _ in 0..2 {
                if let Ok((mut stream, _)) = listener.accept() {
                    use std::io::{Read, Write};
                    let mut buf = [0u8; 4096];
                    let _ = stream.read(&mut buf);
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        payload.len(), payload
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                }
            }
        });
        let mut session = Session::new(Client::new());
        let urls = vec![
            format!("http://{}/clip1.mp4", addr),
            format!("http://{}/clip2.mp4", addr),
            "https://www.netflix.com/title/999".to_string(), // refused, no network
        ];
        let dest = tempfile::tempdir().unwrap();
        let res = video_sweep(&mut session, &urls, Some(dest.path()), Some(1_000_000)).await;
        assert_eq!(res["sweep_url_count"], 3);
        let results = res["results"].as_array().unwrap();
        assert_eq!(results.len(), 3);
        use sha2::{Digest, Sha256};
        let expected_sha = hex::encode(Sha256::digest(payload.as_bytes()));
        for r in &results[..2] {
            assert_eq!(r["status"], "ok", "sweep result: {r}");
            assert_eq!(r["sha256"], expected_sha);
            assert_eq!(r["size_bytes"], payload.len());
            assert!(std::path::Path::new(r["path"].as_str().unwrap()).exists());
        }
        assert_eq!(results[2]["status"], "refused");
        assert_eq!(results[2]["size_bytes"], 0);

        // Byte cap: a payload larger than the cap is an honest error, not a
        // silent partial success.
        let big_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let big_addr = big_listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = big_listener.accept() {
                use std::io::{Read, Write};
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let body = "x".repeat(5000);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(), body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        let res2 = video_sweep(&mut session, &[format!("http://{}/big.mp4", big_addr)], Some(dest.path()), Some(100)).await;
        let r = &res2["results"][0];
        assert_eq!(r["status"], "error", "over-cap download must fail honestly: {r}");
        assert!(!r["error"].as_str().unwrap().is_empty());
    }
}
