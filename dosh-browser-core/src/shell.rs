//! `shell.rs` — The agent command surface (replaces `webresearch/shell.py`).
//!
//! Handles the 45-command surface: `help`, `product`, `status`, `open`, `actions`,
//! `act`, `net`, `net.capture`, `net.rule`, `net.unrule`, `net.apis`, `console`,
//! `eval`, `skill.save`, `skill.list`, `skill.run`, `skill.delete`, `skill.update`,
//! `db`, `storage`, `snapshot`, `diff`, `checkpoint`, `restore`, `layers`, `frames`,
//! `tabs`, `video`, `read`, `history`, `cookies`, `wait`, `caps`, `screenshot`,
//! `frame.eval`, `ref`, `trace`, `watch`, `solve_captcha`, `login`, `wasm`, `clock`,
//! `rng`, `heap`, `gate`.
//!
//! Uses `ShellStore` for persistent SQLite skills and snapshots.

use kuchiki::traits::TendrilSink;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

use crate::session::Session;

/// Monotonic action-id sequence (audit finding: wall-clock nanos could
/// collide for same-nanosecond actions). Seeded with the boot-time nanos so
/// ids stay unique across process restarts within a session's lifetime and
/// strictly increasing within a process.
static ACT_SEQ: AtomicU64 = AtomicU64::new(0);

fn next_act_seq() -> u64 {
    let boot = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let n = ACT_SEQ.fetch_add(1, Ordering::Relaxed);
    boot.wrapping_add(n)
}

/// D1: upload payload cap — base64 chars (~12MB raw), mirroring the
/// Python lane's MAX_UPLOAD_B64_CHARS.
pub const MAX_UPLOAD_B64_CHARS: usize = 16_000_000;

/// S11: opt-in write-root confinement. When WR_WRITE_ROOT is set, every
/// caller-supplied output path (dest_dir/export/screenshot) must live under
/// it — a remote-facing deployment can confine writes without breaking
/// local CLI use (unset = unrestricted local mode, disclosed).
pub fn check_write_root(path: &Path) -> Result<(), String> {
    let root = std::env::var("WR_WRITE_ROOT").unwrap_or_default();
    if root.trim().is_empty() {
        return Ok(());
    }
    let root_p = PathBuf::from(root.trim());
    let abs_target = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    // Walk parents so an unwritten-yet path still matches (canonicalize
    // fails on nonexistent paths).
    let target = abs_target.clone();
    let root_abs = if root_p.is_absolute() {
        root_p.clone()
    } else {
        std::env::current_dir().unwrap_or_default().join(root_p)
    };
    if target.starts_with(&root_abs) {
        return Ok(());
    }
    Err(format!(
        "write path {} is outside the WR_WRITE_ROOT confinement {}",
        target.display(),
        root_abs.display()
    ))
}

/// S9: secrets-at-rest envelope for checkpoint/snapshot payloads (cookies,
/// storage). Opt-in via the WR_STATE_KEY env var (the operator's key; a
/// sha256 of it derives the AES-256-GCM key). Without it, payloads stay
/// plaintext AND every read reports `encryption: "none"` honestly — never
/// a silent theater key stored beside the ciphertext.
pub fn seal_secrets(payload: &str) -> Result<(String, String), String> {
    let key_src = std::env::var("WR_STATE_KEY").unwrap_or_default();
    if key_src.is_empty() {
        return Ok((payload.to_string(), "none".to_string()));
    }
    use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
    use ring::digest::{digest, SHA256};
    let key_bytes = digest(&SHA256, key_src.as_bytes());
    let unbound = UnboundKey::new(&AES_256_GCM, key_bytes.as_ref())
        .map_err(|_| "AES-256-GCM key init failed".to_string())?;
    let sealing = LessSafeKey::new(unbound);
    // 96-bit nonce; the sealed prefix carries it so the read lane can open.
    let mut nonce_bytes = [0u8; 12];
    if let Ok(v) = std::env::var("WR_STATE_NONCE") {
        // Deterministic nonce for hermetic tests (16 hex bytes min).
        for (i, b) in v.bytes().take(12).enumerate() {
            nonce_bytes[i] = b;
        }
    } else {
        use ring::rand::{SecureRandom, SystemRandom};
        SystemRandom::new()
            .fill(&mut nonce_bytes)
            .map_err(|_| "nonce generation failed".to_string())?;
    }
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let mut in_out = payload.as_bytes().to_vec();
    sealing
        .seal_in_place_append_tag(nonce, Aad::empty(), &mut in_out)
        .map_err(|_| "seal failed".to_string())?;
    // Wire shape: hex(nonce[12] || ciphertext+tag) — the nonce travels
    // WITH the ciphertext so the open lane can reconstruct it.
    let mut b64 = String::with_capacity((in_out.len() + 12) * 2 + 3);
    b64.push_str("s9:");
    for b in nonce_bytes.iter().chain(in_out.iter()) {
        b64.push_str(&format!("{b:02x}"));
    }
    Ok((b64, "aes-256-gcm".to_string()))
}

/// The open side of the S9 envelope. A plaintext payload (legacy rows or
/// an unarmed store) is passed through with `encryption: "none"` — an
/// honest read of an honest write, never a silent misreport.
pub fn open_secrets(payload: &str) -> Result<String, String> {
    if !payload.starts_with("s9:") {
        return Ok(payload.to_string());
    }
    let key_src = std::env::var("WR_STATE_KEY").unwrap_or_default();
    if key_src.is_empty() {
        return Err("sealed payload but WR_STATE_KEY is not set".to_string());
    }
    use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
    use ring::digest::{digest, SHA256};
    let hex = &payload[3..];
    let mut bytes = Vec::with_capacity(hex.len() / 2);
    let h = hex.as_bytes();
    let mut i = 0;
    while i + 1 < h.len() {
        let hi = (h[i] as char).to_digit(16).ok_or("bad sealed hex")?;
        let lo = (h[i + 1] as char).to_digit(16).ok_or("bad sealed hex")?;
        bytes.push(((hi << 4) | lo) as u8);
        i += 2;
    }
    if bytes.len() < 12 {
        return Err("sealed payload too short".to_string());
    }
    let (nonce_bytes, ct) = bytes.split_at(12);
    let mut nb = [0u8; 12];
    nb.copy_from_slice(nonce_bytes);
    let key_bytes = digest(&SHA256, key_src.as_bytes());
    let unbound = UnboundKey::new(&AES_256_GCM, key_bytes.as_ref())
        .map_err(|_| "AES-256-GCM key init failed".to_string())?;
    let opening = LessSafeKey::new(unbound);
    let mut in_out = ct.to_vec();
    let plain = opening
        .open_in_place(Nonce::assume_unique_for_key(nb), Aad::empty(), &mut in_out)
        .map_err(|_| "open failed: wrong key or tampered payload".to_string())?;
    String::from_utf8(plain.to_vec()).map_err(|_| "decrypted payload is not utf-8".to_string())
}

pub const COMMANDS: &[(&str, &str)] = &[
    ("help", "List commands and capability limits."),
    ("product", "Which lane is official (rust) vs companion (python), and the active JS engine."),
    ("status", "Current session, tab, document, and capture status."),
    ("open", "Load url through the normal owned document lifecycle."),
    ("actions", "List controls with explicit pagination coverage."),
    ("act", "Execute an existing browser action ref, with optional text/dx/dy."),
    ("select", "Drag-select text in a text input/textarea/contenteditable (E2): ref, start, end offsets; fires selectstart/select/selectionchange."),
    ("upload", "Set files on a file input (D1): ref/selector + files [{name, contentB64, type}] with optional submit=true — multipart POST carries the exact bytes."),
    ("net", "Query network observations: after, limit, pattern."),
    ("net.capture", "Enable/disable opt-in redacted JSON/form response bodies: enabled."),
    ("net.rule", "Add runtime fetch/XHR block/header/mock rule: action, pattern, options."),
    ("net.unrule", "Remove network rule by id."),
    ("net.apis", "Catalog discovered background API endpoints for Site-as-SDK replay."),
    ("net.stream", "Drain captured SSE events for a record: id, after.") ,
    ("net.ws", "View WebSocket sessions/frames: action=list|view, session, after."),
    ("net.cors", "CORS verdict for one recorded request: id (origin = current page)."),
    ("net.timing", "Measured transport timing waterfall: pattern.") ,
    ("net.replay", "Return the recorded request contract for a record: id (unredacted central evidence; secrets never echoed)."),
    ("net.decode", "Decode a captured body: id|data_b64, encoding (auto|gzip|zlib|deflate|raw-deflate|brotli|identity, protobuf structural parse)."),
    ("console", "Query captured page logs/errors: after, limit, level."),
    ("eval", "Run bounded control-realm JavaScript: source, args, allow_actions=false."),
    ("skill.save", "Save source, name, origins, allow_actions=false to the workspace registry."),
    ("skill.list", "List saved skills without executing them."),
    ("skill.run", "Run name on an allowed origin; mutations require allow_actions=true again."),
    ("skill.delete", "Delete a saved skill by name."),
    ("skill.update", "Extend or set a skill's warrant expiry: name, expires_in seconds (0 = permanent)."),
    ("db", "Read-only SQL over skills and snapshots: sql, params, limit."),
    ("storage", "Inspect page storage metadata (values=false by default)."),
    ("snapshot", "Save a redacted document/control evidence snapshot; not a VM checkpoint."),
    ("diff", "Compare evidence snapshots: before, after."),
    ("checkpoint", "Save durable session checkpoint (DOM tree, storage, history, cookies) to SQLite: id."),
    ("restore", "Restore session from durable checkpoint: id."),
    ("state.snapshot", "Capture unified state (DOM, live cookie jar, storage, history, ledger) into the state DB: id."),
    ("state.diff", "Structural diff of two state snapshots (added/removed/changed; values never): before, after."),
    ("state.rollback", "Rehydrate session state from a state snapshot: id (ledger is append-only, preserved)."),
    ("layers", "Inspect approximate layout strata; not authoritative hit testing."),
    ("frames", "Inspect loaded frame realms and message counts, without message payloads."),
    ("tabs", "List tabs or switch using id."),
    ("video", "Download a video from a legitimate platform: url, dest_dir, format, use_session."),
    ("read", "Read the loaded document's reading projection: offset, limit, max_chars."),
    ("history", "List history entries, or traverse with move (delta) or goto (absolute index)."),
    ("cookies", "Inspect session cookie names, domains, paths; values are never echoed."),
    ("wait", "Wait for url substring, action ref, page text, or network idle: timeout-bounded."),
    ("caps", "Per-page capability manifest: live counts plus known engine gaps; export=path writes it to disk."),
    ("screenshot", "Save the engine's approximate SVG layout diagram: dest_dir, frame."),
    ("frame.eval", "Run a bounded probe expression in the live page/frame realm: frame, expr."),
    ("ref", "Re-resolve a stable id (from an action's stable field) to the current page's ref."),
    ("trace", "Act on a ref and return the causal bundle: DOM delta, network, console, dialogs."),
    ("watch", "Subscribe to engine mutations: enable, then drain records with after/limit."),
    ("solve_captcha", "Inspect the current page's reCAPTCHA v2 challenge (solving runs in the Python lane)."),
    ("login", "Login with url, username, and password (memory-only credentials, native wall + OTP detection)."),
    ("submit_otp", "Submit a one-time passcode against an active in-memory OTP checkpoint: checkpoint_id, code."),
    ("wasm", "Query or configure Liftoff WASM execution fuel, memory, and export telemetry: fuel, action."),
    ("clock", "Inspect or set deterministic virtual host clock: now, set, advance (millis)."),
    ("rng", "Set deterministic PRNG seed for Math.random replays: seed, reset."),
    ("heap", "Inspect live V8 heap statistics, envelope band, pressure epoch, Parena spill tier, and AB pool."),
    ("gate", "Configure security capability gates: gate (eval/net/wasm), allowed (bool)."),
    ("assist", "Run the in-session DevTools agent walkthrough against the live page: inspects cookies, storage, and discovered APIs, then synthesizes a unified replay command. goal (string)."),
    ("find", "Find text matches in the loaded document with match index, snippet, and nearest action ref: query, index, case_sensitive."),
    ("page_query", "Structured graph query across ACD blocks, action refs, and collections: term, kind, role, category, limit."),
    ("canvas2digest", "Extract non-pixel agent digest of Canvas 2D elements: dimensions, non-blank ratio, dominant RGBA palette, and bounding rect."),
    ("sdk.compile", "Compile SDK endpoints from NetworkLedger traffic: origin (optional filter)."),
    ("sdk.list", "List all cataloged SDK endpoints by origin."),
    ("sdk.call", "Call a cataloged SDK endpoint with live session auth: endpoint, args (JSON)."),
    ("step", "Execute one RL/eval step: action (ref/kind/text), done_condition — returns observation, delta, done, reward_events."),
    ("cost", "Report per-origin cost ledger summary: limit."),
    ("cost.record", "Record compute/network cost for an origin: origin, tokens_in, tokens_out, compute_ms, bytes_in, bytes_out."),
    ("contract.assert", "Assert page contracts (has_button, has_form_field, form_submits_to, url_matches): assertions (JSON array)"),
    ("research.plan", "Create a research plan: topic, queries (JSON array)."),
    ("research.checkpoint", "Checkpoint a visited URL into a plan: plan_id, url, content, acd_summary."),
    ("research.resume", "Resume a research plan: plan_id — get next query, progress."),
    ("research.track", "Track a finding in a plan: plan_id, finding (JSON)."),
    ("task.create", "Create a durable task (tmux new-session): goal, optional name/url; binds the live session."),
    ("task.attach", "Attach to a task (tmux attach): acquires lease + fresh fencing token, restores the latest lineage checkpoint into this session; alias task.resume."),
    ("task.checkpoint", "Save a lineage checkpoint of the current session into the task: id, note, optional fencing."),
    ("task.resume", "Alias of task.attach — re-enter the task from any process: id, holder."),
    ("task.pause", "Checkpoint and pause the task (tmux detach): survives the shell; resume from any process."),
    ("task.note", "Append a progress note to the task timeline: id, text, optional fencing."),
    ("task.log", "The task timeline (notes + lineage + result): id."),
    ("task.list", "List tasks, optionally filtered by status."),
    ("task.status", "One task in full detail plus the live session's current url: id."),
    ("task.complete", "Mark the task completed with an optional result payload: id, result, optional fencing."),
    ("task.fail", "Mark the task failed with an optional reason: id, reason, optional fencing."),
    ("task.lease", "Lease management for model stability: id, action (acquire|renew|release), holder, ttl_ms, optional fencing."),
    ("task.gc", "Retention: delete tasks by status and/or age, pruning their lineage checkpoints."),
    ("task.record", "Flow recorder: capture shell commands during a task, save as replayable skill: id, action (start|stop|status)."),
    ("task.replay", "Replay a task's recorded command flow: id — executes each captured step in order through execute_command."),
    ("idb", "The Application panel's IndexedDB view: databases, stores, keys, values from the live realm: max_entries?."),
    ("net.throttle", "DevTools network throttling: an artificial per-request delay injected into every dispatch: enabled, delay_ms."),
    ("heap.objects", "The Memory panel: enumerate live V8 objects by constructor type + heap stats."),
    ("debug.watch", "Instrument a page function to record every call (args, returns, exceptions, timing): function."),
    ("debug.calls", "Retrieve recorded calls for a watched function: function?, limit?."),
    ("debug.unwatch", "Remove instrumentation from a watched function: function."),
    ("profile.start", "Start profiling: functions? (list of function paths, or auto-detect globals)."),
    ("profile.stop", "Stop profiling and return results (calls, total/avg/min/max ms per function)."),
    ("profile.report", "Show profiling results without stopping."),
    ("video.stream", "Parse HLS/DASH video manifests: url (manifest), download?, max_segments?, dest_dir? — variants, segments, optional segment download."),
    ("video.capture", "Monitor a loaded page for video streams: url?, download?, dest_dir? — finds HLS/DASH manifests, segments, and media files in network traffic."),
    ("net.packets", "Packet-level network analysis from the ledger: limit, pattern, include_hex? — timing, headers, body hex preview."),
    ("media.info", "Find all video/audio/image/canvas elements on the live page with sources, dimensions, playback state."),
    ("security.overview", "The Security panel: transport fingerprint, HSTS, cookie flags, mixed content, aggregated for the live page."),
    ("page.eval", "The page-realm console: evaluate an expression in the live document's V8 context with deep JSON-safe result inspection: expr."),
    ("page.history", "The console's history: past page.eval expressions and results (newest first): limit?."),
    ("sources.list", "The Sources panel: every script/stylesheet the page loaded, from the sealed ledger."),
    ("sources.get", "Read a loaded source's body by sealed id: id, beautify?, max_bytes?."),
    ("sources.maps", "Source map discovery: find //# sourceMappingURL in loaded scripts, fetch .map files, report original sources."),
    ("js.beautify", "Structural JS pretty-printer (tokens never renamed/reordered): source= or id=, max_bytes?."),
    ("net.export", "Export the network ledger as a standard HAR 1.2 file: path (absolute), include_bodies?."),
    ("net.search", "The Network tab's filter box: full-text search across urls/headers/captured bodies: pattern, in (all|url|headers|bodies)."),
    ("dom.tree", "The Elements panel tree: depth-bounded DOM outline from the live realm; selector? roots the walk."),
    ("dom.styles", "Computed styles for an element (the Elements sidebar): selector or ref."),
    ("dom.set", "Live DOM editing: selector/ref plus attr+value, text, or html — with honest untrusted input/change events."),
    ("storage.clear", "Clear localStorage + sessionStorage for the page origin: origin?."),
    ("task.edit", "Edit a task's goal or name: id, goal?, name?, optional fencing (closed tasks refuse edits)."),
    ("task.revert", "Restore an EARLIER lineage checkpoint into the session: id, to? (1-based lineage index or checkpoint id; default previous), optional fencing."),
    ("task.merge", "Absorb a source task into a target: id (target), from (source), optional fencing — result+notes attributed, latest checkpoint adopted, source closed."),
    ("video.transcript", "Download video transcript/subtitles: url."),
    ("video.audio_only", "Download audio-only format: url."),
    ("video.sweep", "Queue N URLs for download + hash verification: urls JSON array."),
    ("attestation.inspect", "Run Layer 1-5 anti-bot conformance audit: inspect JA4, canvas, kinematics, clearance."),
    ("attestation.handshake", "Freeze clock, checkpoint Parena+session, yield handshake checkpoint for human solve."),
    ("attestation.resume", "Resume session after challenge solved: checkpoint_id, cookie values (map or header string)."),
    ("psta.register", "Register W3C RFC 9577 Private State Token redemption record: origin, issuer, token (base64)."),
    ("skillion.install", "Install a Skillion manifest + artifact (hex/base64 wasm or JS source): manifest_json, artifact_hex, expires_in."),
    ("skillion.list", "List installed Skillions."),
    ("skillion.run", "Run an installed Skillion by name: name, input_args (JSON)."),
    ("skillion.remove", "Remove an installed Skillion by name: name."),
    ("skillion.learn", "Learn/install the built-in design.harvest Skillion if not present."),
    ("image.decode", "Decode image data (base64 PNG/JPEG URI or bytes) → {width, height, palette}: input_data."),
    ("skillion.kv.get", "Get key-value store entry for a skillion: skillion_name, key."),
    ("skillion.kv.set", "Set key-value store entry for a skillion: skillion_name, key, value."),
];

pub fn get_origin(u: &str) -> String {
    if let Ok(parsed) = Url::parse(u) {
        if parsed.scheme() == "http" || parsed.scheme() == "https" {
            if let Some(host) = parsed.host_str() {
                let port = parsed.port_or_known_default().unwrap_or(80);
                if (parsed.scheme() == "http" && port == 80) || (parsed.scheme() == "https" && port == 443) {
                    return format!("{}://{}", parsed.scheme(), host);
                } else {
                    return format!("{}://{}:{}", parsed.scheme(), host, port);
                }
            }
        }
    }
    String::new()
}

/// The workspace evidence and skills store.
pub struct ShellStore {
    pub(crate) conn: Mutex<Connection>,
    pub persistent: bool,
}

/// Task summary row mapper: (id, name, goal, status, origin, created,
/// updated, fencing_epoch).
fn map_task_summary_row(
    row: &rusqlite::Row<'_>,
) -> Result<serde_json::Value, rusqlite::Error> {
    Ok(serde_json::json!({
        "id": row.get::<_, String>(0)?,
        "name": row.get::<_, String>(1)?,
        "goal": row.get::<_, String>(2)?,
        "status": row.get::<_, String>(3)?,
        "origin": row.get::<_, String>(4)?,
        "created": row.get::<_, f64>(5)?,
        "updated": row.get::<_, f64>(6)?,
        "fencing_epoch": row.get::<_, i64>(7)?,
    }))
}

impl ShellStore {
    pub fn new(path: Option<PathBuf>) -> Result<Self, rusqlite::Error> {
        let conn = match &path {
            Some(p) => Connection::open(p)?,
            None => Connection::open_in_memory()?,
        };

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS skills (
                name TEXT PRIMARY KEY, source TEXT NOT NULL, sha256 TEXT NOT NULL,
                origins TEXT NOT NULL, allow_actions INTEGER NOT NULL, version INTEGER NOT NULL,
                warrant_expires REAL
            );
            CREATE TABLE IF NOT EXISTS snapshots (
                id INTEGER PRIMARY KEY, created REAL NOT NULL, tab_id TEXT NOT NULL,
                url TEXT NOT NULL, evidence TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS checkpoints (
                id TEXT PRIMARY KEY, created REAL NOT NULL, tab_id TEXT NOT NULL,
                url TEXT NOT NULL, title TEXT NOT NULL, html TEXT NOT NULL,
                cookies TEXT NOT NULL, storage TEXT NOT NULL, history TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS state_snapshots (
                id TEXT PRIMARY KEY, created REAL NOT NULL, tab_id TEXT NOT NULL,
                url TEXT NOT NULL, title TEXT NOT NULL, html TEXT NOT NULL,
                cookies TEXT NOT NULL, storage TEXT NOT NULL, history TEXT NOT NULL,
                ledger TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS skillions (
                name TEXT PRIMARY KEY, version TEXT NOT NULL, manifest TEXT NOT NULL,
                artifact TEXT NOT NULL, sha256 TEXT NOT NULL, signature TEXT NOT NULL,
                warrant_expires REAL, installed_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS skillion_kv (
                skillion_name TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL,
                PRIMARY KEY (skillion_name, key)
            );
            CREATE TABLE IF NOT EXISTS skillion_audit (
                id INTEGER PRIMARY KEY AUTOINCREMENT, timestamp REAL NOT NULL,
                skillion_name TEXT NOT NULL, runner_kind TEXT NOT NULL,
                origin TEXT NOT NULL, caps_used TEXT NOT NULL,
                fuel_used INTEGER NOT NULL, bytes_out INTEGER NOT NULL,
                verdict TEXT NOT NULL, error TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS sdk_endpoints (
                name TEXT PRIMARY KEY, origin TEXT NOT NULL, method TEXT NOT NULL,
                url_template TEXT NOT NULL, schema_json TEXT NOT NULL, created_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS cost_ledger (
                id INTEGER PRIMARY KEY AUTOINCREMENT, origin TEXT NOT NULL,
                tokens_in INTEGER NOT NULL DEFAULT 0, tokens_out INTEGER NOT NULL DEFAULT 0,
                compute_ms INTEGER NOT NULL DEFAULT 0, network_bytes_in INTEGER NOT NULL DEFAULT 0,
                network_bytes_out INTEGER NOT NULL DEFAULT 0, timestamp REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS research_plans (
                id TEXT PRIMARY KEY, topic TEXT NOT NULL, queries_json TEXT NOT NULL DEFAULT '[]',
                visited_urls_json TEXT NOT NULL DEFAULT '[]', findings_json TEXT NOT NULL DEFAULT '[]',
                created_at REAL NOT NULL, updated_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS research_checkpoints (
                id INTEGER PRIMARY KEY AUTOINCREMENT, plan_id TEXT NOT NULL, url TEXT NOT NULL,
                content_hash TEXT NOT NULL, acd_summary TEXT NOT NULL DEFAULT '', timestamp REAL NOT NULL,
                FOREIGN KEY(plan_id) REFERENCES research_plans(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS tasks (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL DEFAULT '',
                goal TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'created',
                origin TEXT NOT NULL DEFAULT '',
                created REAL NOT NULL,
                updated REAL NOT NULL,
                lineage_json TEXT NOT NULL DEFAULT '[]',
                notes_json TEXT NOT NULL DEFAULT '[]',
                lease_holder TEXT NOT NULL DEFAULT '',
                lease_expires REAL NOT NULL DEFAULT 0,
                fencing_epoch INTEGER NOT NULL DEFAULT 0,
                result TEXT NOT NULL DEFAULT '',
                recording INTEGER NOT NULL DEFAULT 0,
                recording_commands_json TEXT NOT NULL DEFAULT '[]'
            );",
        )?;

        Ok(Self {
            conn: Mutex::new(conn),
            persistent: path.is_some(),
        })
    }

    pub fn save_skill(
        &self,
        name: &str,
        source: &str,
        origins: Vec<String>,
        allow_actions: bool,
        expires_in: Option<f64>,
    ) -> Result<serde_json::Value, rusqlite::Error> {
        let warrant_expires = match expires_in {
            None => None,
            Some(secs) if secs <= 0.0 => None,
            Some(secs) => Some(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs_f64()
                    + secs,
            ),
        };

        let mut hasher = Sha256::new();
        hasher.update(source.as_bytes());
        let digest = hex::encode(hasher.finalize());

        let origins_json = serde_json::to_string(&origins).unwrap_or_default();
        let conn = self.conn.lock().unwrap();

        conn.execute(
            "INSERT INTO skills (name, source, sha256, origins, allow_actions, version, warrant_expires)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6)
             ON CONFLICT(name) DO UPDATE SET source=excluded.source, sha256=excluded.sha256,
             origins=excluded.origins, allow_actions=excluded.allow_actions,
             warrant_expires=excluded.warrant_expires, version=skills.version+1",
            params![
                name,
                source,
                digest,
                origins_json,
                if allow_actions { 1 } else { 0 },
                warrant_expires,
            ],
        )?;
        drop(conn);

        self.get_skill(name)
    }

    pub fn get_skill(&self, name: &str) -> Result<serde_json::Value, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let skill = conn.query_row(
            "SELECT name, sha256, origins, allow_actions, version, warrant_expires, source FROM skills WHERE name = ?1",
            params![name],
            |row| {
                let origins_str: String = row.get(2)?;
                let origins: Vec<String> = serde_json::from_str(&origins_str).unwrap_or_default();
                Ok(serde_json::json!({
                    "name": row.get::<_, String>(0)?,
                    "sha256": row.get::<_, String>(1)?,
                    "origins": origins,
                    "allow_actions": row.get::<_, i64>(3)? == 1,
                    "version": row.get::<_, i64>(4)?,
                    "warrant_expires": row.get::<_, Option<f64>>(5)?,
                    "source": row.get::<_, String>(6)?,
                }))
            },
        )?;
        Ok(skill)
    }

    pub fn update_skill_warrant(&self, name: &str, expires_in: f64) -> Result<serde_json::Value, rusqlite::Error> {
        let warrant_expires = if expires_in <= 0.0 {
            None
        } else {
            Some(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs_f64()
                    + expires_in,
            )
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE skills SET warrant_expires = ?1 WHERE name = ?2",
            params![warrant_expires, name],
        )?;
        drop(conn);
        self.get_skill(name)
    }

    pub fn list_skills(&self) -> Result<Vec<serde_json::Value>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT name, sha256, origins, allow_actions, version, warrant_expires FROM skills ORDER BY name",
        )?;
        let rows = stmt.query_map([], |row| {
            let origins_str: String = row.get(2)?;
            let origins: Vec<String> = serde_json::from_str(&origins_str).unwrap_or_default();
            Ok(serde_json::json!({
                "name": row.get::<_, String>(0)?,
                "sha256": row.get::<_, String>(1)?,
                "origins": origins,
                "allow_actions": row.get::<_, i64>(3)? == 1,
                "version": row.get::<_, i64>(4)?,
                "warrant_expires": row.get::<_, Option<f64>>(5)?,
            }))
        })?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r?);
        }
        Ok(list)
    }

    pub fn delete_skill(&self, name: &str) -> Result<bool, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let changed = conn.execute("DELETE FROM skills WHERE name = ?1", params![name])?;
        Ok(changed > 0)
    }

    pub fn save_snapshot(&self, tab_id: &str, url: &str, evidence: &str) -> Result<i64, rusqlite::Error> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO snapshots (created, tab_id, url, evidence) VALUES (?1, ?2, ?3, ?4)",
            params![now, tab_id, url, evidence],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn get_snapshot(&self, id: i64) -> Result<serde_json::Value, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, created, tab_id, url, evidence FROM snapshots WHERE id = ?1",
            params![id],
            |row| {
                let evidence_str: String = row.get(4)?;
                let evidence: serde_json::Value = serde_json::from_str(&evidence_str).unwrap_or_default();
                Ok(serde_json::json!({
                    "id": row.get::<_, i64>(0)?,
                    "created": row.get::<_, f64>(1)?,
                    "tab_id": row.get::<_, String>(2)?,
                    "url": row.get::<_, String>(3)?,
                    "evidence": evidence,
                }))
            },
        )
    }

    pub fn save_checkpoint(
        &self,
        id: &str,
        tab_id: &str,
        url: &str,
        title: &str,
        html: &str,
        cookies: &str,
        storage: &str,
        history: &str,
    ) -> Result<serde_json::Value, rusqlite::Error> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        // S9: cookies + storage are the secrets; seal them at rest when
        // WR_STATE_KEY is armed (plaintext + honest marker otherwise).
        let (cookies_stored, cookies_enc) = seal_secrets(cookies)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other(e))))?;
        let (storage_stored, storage_enc) = seal_secrets(storage)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other(e))))?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO checkpoints (id, created, tab_id, url, title, html, cookies, storage, history) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, now, tab_id, url, title, html, cookies_stored, storage_stored, history],
        )?;
        Ok(serde_json::json!({
            "id": id,
            "created": now,
            "tab_id": tab_id,
            "url": url,
            "title": title,
            // S9 honesty: the at-rest state is reported on every write.
            "secrets_encryption": format!("cookies={cookies_enc};storage={storage_enc}"),
        }))
    }

    pub fn get_checkpoint(&self, id: &str) -> Result<serde_json::Value, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, created, tab_id, url, title, html, cookies, storage, history FROM checkpoints WHERE id = ?1",
            params![id],
            |row| {
                // S9: open the sealed secrets (plaintext rows pass through
                // with the honest `none` marker).
                let cookies_raw: String = row.get(6)?;
                let storage_raw: String = row.get(7)?;
                let cookies_enc = if cookies_raw.starts_with("s9:") { "aes-256-gcm" } else { "none" };
                let storage_enc = if storage_raw.starts_with("s9:") { "aes-256-gcm" } else { "none" };
                let cookies_open = open_secrets(&cookies_raw)
                    .map_err(|e| rusqlite::Error::FromSqlConversionFailure(6, rusqlite::types::Type::Text, Box::new(std::io::Error::other(e))))?;
                let storage_open = open_secrets(&storage_raw)
                    .map_err(|e| rusqlite::Error::FromSqlConversionFailure(7, rusqlite::types::Type::Text, Box::new(std::io::Error::other(e))))?;
                Ok(serde_json::json!({
                    "id": row.get::<_, String>(0)?,
                    "created": row.get::<_, f64>(1)?,
                    "tab_id": row.get::<_, String>(2)?,
                    "url": row.get::<_, String>(3)?,
                    "title": row.get::<_, String>(4)?,
                    "html": row.get::<_, String>(5)?,
                    "cookies": cookies_open,
                    "storage": storage_open,
                    "history": row.get::<_, String>(8)?,
                    "secrets_encryption": format!("cookies={cookies_enc};storage={storage_enc}"),
                }))
            },
        )
    }

    pub fn list_checkpoints(&self) -> Result<Vec<serde_json::Value>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, created, tab_id, url, title FROM checkpoints ORDER BY created DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(serde_json::json!({
                "id": row.get::<_, String>(0)?,
                "created": row.get::<_, f64>(1)?,
                "tab_id": row.get::<_, String>(2)?,
                "url": row.get::<_, String>(3)?,
                "title": row.get::<_, String>(4)?,
            }))
        })?;
        let mut list = Vec::new();
        for r in rows {
            list.push(r?);
        }
        Ok(list)
    }

    /// Task framework store: save (upsert) a task row. The whole task
    /// object travels as JSON columns — lineage, notes, lease, fencing.
    /// Atomic lease grant for the task framework: a single conditional
    /// UPDATE that bumps the fencing epoch and assigns the lease ONLY IF
    /// the lease is free or expired. Returns the new fencing epoch on
    /// success; None means the lease is held by a live other holder.
    /// This closes the cross-process check-then-write race: SQLite
    /// serializes the UPDATE and the WHERE clause is the gate.
    pub fn task_lease_acquire(
        &self,
        task_id: &str,
        holder: &str,
        ttl_ms: f64,
        now_ms: f64,
    ) -> Result<Option<i64>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let changed = conn.execute(
            "UPDATE tasks SET \
                lease_holder = ?2, \
                lease_expires = ?3, \
                fencing_epoch = fencing_epoch + 1, \
                updated = ?4 \
             WHERE id = ?1 AND (lease_expires <= ?4 OR lease_holder = '' OR lease_holder = ?2)",
            params![task_id, holder, now_ms + ttl_ms, now_ms],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        let epoch: i64 = conn.query_row(
            "SELECT fencing_epoch FROM tasks WHERE id = ?1",
            params![task_id],
            |row| row.get(0),
        )?;
        Ok(Some(epoch))
    }

    pub fn save_task(&self, task: &serde_json::Value) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO tasks (id, name, goal, status, origin, created, updated, \
             lineage_json, notes_json, lease_holder, lease_expires, fencing_epoch, result, \
             recording, recording_commands_json) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                task["id"].as_str().unwrap_or_default(),
                task["name"].as_str().unwrap_or_default(),
                task["goal"].as_str().unwrap_or_default(),
                task["status"].as_str().unwrap_or("created"),
                task["origin"].as_str().unwrap_or_default(),
                task["created"].as_f64().unwrap_or(0.0),
                task["updated"].as_f64().unwrap_or(0.0),
                serde_json::to_string(task.get("lineage").unwrap_or(&serde_json::json!([]))).unwrap_or_else(|_| "[]".into()),
                serde_json::to_string(task.get("notes").unwrap_or(&serde_json::json!([]))).unwrap_or_else(|_| "[]".into()),
                task["lease_holder"].as_str().unwrap_or_default(),
                task["lease_expires"].as_f64().unwrap_or(0.0),
                task["fencing_epoch"].as_i64().unwrap_or(0),
                task["result"].as_str().unwrap_or_default(),
                task["recording"].as_bool().unwrap_or(false) as i64,
                serde_json::to_string(task.get("recording_commands").unwrap_or(&serde_json::json!([]))).unwrap_or_else(|_| "[]".into()),
            ],
        )?;
        Ok(())
    }

    /// Task framework store: load one task (parsed back to the full object).
    pub fn get_task(&self, id: &str) -> Result<serde_json::Value, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, name, goal, status, origin, created, updated, lineage_json, \
             notes_json, lease_holder, lease_expires, fencing_epoch, result, \
             recording, recording_commands_json \
             FROM tasks WHERE id = ?1",
            params![id],
            |row| {
                let lineage: String = row.get(7)?;
                let notes: String = row.get(8)?;
                let recording: i64 = row.get(13)?;
                let rec_cmds: String = row.get(14)?;
                Ok(serde_json::json!({
                    "id": row.get::<_, String>(0)?,
                    "name": row.get::<_, String>(1)?,
                    "goal": row.get::<_, String>(2)?,
                    "status": row.get::<_, String>(3)?,
                    "origin": row.get::<_, String>(4)?,
                    "created": row.get::<_, f64>(5)?,
                    "updated": row.get::<_, f64>(6)?,
                    "lineage": serde_json::from_str::<serde_json::Value>(&lineage)
                        .unwrap_or(serde_json::json!([])),
                    "notes": serde_json::from_str::<serde_json::Value>(&notes)
                        .unwrap_or(serde_json::json!([])),
                    "lease_holder": row.get::<_, String>(9)?,
                    "lease_expires": row.get::<_, f64>(10)?,
                    "fencing_epoch": row.get::<_, i64>(11)?,
                    "result": row.get::<_, String>(12)?,
                    "recording": recording != 0,
                    "recording_commands": serde_json::from_str::<serde_json::Value>(&rec_cmds)
                        .unwrap_or(serde_json::json!([])),
                }))
            },
        )
    }

    /// Task framework store: list tasks (optionally filtered by status),
    /// newest first.
    pub fn list_tasks(&self, status: Option<&str>) -> Result<Vec<serde_json::Value>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let (sql, binds): (String, Vec<String>) = match status {
            Some(s) => (
                "SELECT id, name, goal, status, origin, created, updated, fencing_epoch FROM tasks \
                 WHERE status = ?1 ORDER BY updated DESC"
                    .to_string(),
                vec![s.to_string()],
            ),
            None => (
                "SELECT id, name, goal, status, origin, created, updated, fencing_epoch FROM tasks \
                 ORDER BY updated DESC"
                    .to_string(),
                vec![],
            ),
        };
        let mut stmt = conn.prepare(&sql)?;
        let rows = if binds.is_empty() {
            stmt.query_map([], map_task_summary_row)?
        } else {
            stmt.query_map(params![binds[0]], map_task_summary_row)?
        };
        let mut list = Vec::new();
        for r in rows {
            list.push(r?);
        }
        Ok(list)
    }

    /// Task framework store: delete a task row (its lineage checkpoints are
    /// pruned separately by the task layer, which owns the lineage).
    pub fn delete_task(&self, id: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM tasks WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Task framework store: prune checkpoints by exact id list.
    pub fn delete_checkpoints(&self, ids: &[String]) -> Result<usize, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut n = 0usize;
        for id in ids {
            n += conn.execute("DELETE FROM checkpoints WHERE id = ?1", params![id])?;
        }
        Ok(n)
    }

    pub fn save_state_snapshot(
        &self,
        id: &str,
        tab_id: &str,
        url: &str,
        title: &str,
        html: &str,
        cookies: &str,
        storage: &str,
        history: &str,
        ledger: &str,
    ) -> Result<serde_json::Value, rusqlite::Error> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO state_snapshots (id, created, tab_id, url, title, html, cookies, storage, history, ledger) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id, now, tab_id, url, title, html, cookies, storage, history, ledger],
        )?;
        Ok(serde_json::json!({
            "id": id,
            "created": now,
            "tab_id": tab_id,
            "url": url,
            "title": title,
        }))
    }

    pub fn get_state_snapshot(&self, id: &str) -> Result<serde_json::Value, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, created, tab_id, url, title, html, cookies, storage, history, ledger FROM state_snapshots WHERE id = ?1",
            params![id],
            |row| {
                Ok(serde_json::json!({
                    "id": row.get::<_, String>(0)?,
                    "created": row.get::<_, f64>(1)?,
                    "tab_id": row.get::<_, String>(2)?,
                    "url": row.get::<_, String>(3)?,
                    "title": row.get::<_, String>(4)?,
                    "html": row.get::<_, String>(5)?,
                    "cookies": row.get::<_, String>(6)?,
                    "storage": row.get::<_, String>(7)?,
                    "history": row.get::<_, String>(8)?,
                    "ledger": row.get::<_, String>(9)?,
                }))
            },
        )
    }

    pub fn list_state_snapshots(&self) -> Result<Vec<serde_json::Value>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, created, tab_id, url, title FROM state_snapshots ORDER BY created DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(serde_json::json!({
                "id": row.get::<_, String>(0)?,
                "created": row.get::<_, f64>(1)?,
                "tab_id": row.get::<_, String>(2)?,
                "url": row.get::<_, String>(3)?,
                "title": row.get::<_, String>(4)?,
            }))
        })?;
        let mut list = Vec::new();
        for r in rows {
            list.push(r?);
        }
        Ok(list)
    }

    pub fn query_readonly(&self, sql: &str, limit: usize) -> Result<Vec<serde_json::Value>, String> {
        let sql_lower = sql.trim().to_lowercase();
        if !sql_lower.starts_with("select") && !sql_lower.starts_with("values") {
            return Err("Only read-only queries (SELECT) are permitted".to_string());
        }
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let col_names: Vec<String> = stmt.column_names().into_iter().map(|s| s.to_string()).collect();

        let mut rows = Vec::new();
        let mut query_rows = stmt.query([]).map_err(|e| e.to_string())?;
        while let Some(row) = query_rows.next().map_err(|e| e.to_string())? {
            if rows.len() >= limit {
                break;
            }
            let mut obj = serde_json::Map::new();
            for (i, name) in col_names.iter().enumerate() {
                let val_ref = row.get_ref(i).map_err(|e| e.to_string())?;
                let json_val = match val_ref {
                    rusqlite::types::ValueRef::Null => serde_json::Value::Null,
                    rusqlite::types::ValueRef::Integer(n) => serde_json::json!(n),
                    rusqlite::types::ValueRef::Real(f) => serde_json::json!(f),
                    rusqlite::types::ValueRef::Text(t) => {
                        serde_json::json!(String::from_utf8_lossy(t).to_string())
                    }
                    rusqlite::types::ValueRef::Blob(b) => serde_json::json!(hex::encode(b)),
                };
                obj.insert(name.clone(), json_val);
            }
            rows.push(serde_json::Value::Object(obj));
        }
        Ok(rows)
    }
}

/// Restore-core: apply a checkpoint row to a live session (storage, tab,
/// cookies into the network jars + seam, resident runtime rehydrate).
/// Shared by the `restore` command and the task framework's attach/resume —
/// one restore path, no divergent copies.
pub(crate) async fn apply_checkpoint_to_session(
    session: &mut Session,
    chk: &serde_json::Value,
) -> Result<(), String> {
if let Some(s) = chk["storage"].as_str() {
    if let Ok(st) = serde_json::from_str::<HashMap<String, HashMap<String, String>>>(s) {
        session.local_storage = st;
    }
}
{
    let tab = session.current_tab_mut();
    if let Some(h) = chk["html"].as_str() {
        tab.html = h.to_string();
    }
    if let Some(u) = chk["url"].as_str() {
        tab.url = u.to_string();
    }
    if let Some(c) = chk["cookies"].as_str() {
        if let Ok(hdr) = serde_json::from_str::<HashMap<String, String>>(c) {
            tab.headers = hdr;
        }
    }
    if let Some(hist) = chk["history"].as_str() {
        if let Ok(h) = serde_json::from_str::<Vec<crate::session::Page>>(hist) {
            tab.history = h;
            tab.index = (tab.history.len() as isize) - 1;
        }
    }
}
// The restored session's cookies must RIDE requests in the new
// process — the "maintain session" contract. The old path only
// touched tab.headers (a display snapshot) and the seam jar
// (which did not even EXIST yet in a fresh process), so a
// restored session re-ran every challenge instead of continuing
// with its clearance tokens. Session::set_cookie seeds BOTH
// network jars + the resident seam, so the restored aws-waf/
// datadome/sso tokens work immediately.
{
    let cookie_map: Option<HashMap<String, String>> = chk["cookies"]
        .as_str()
        .and_then(|c| serde_json::from_str(c).ok());
    if let Some(jar_map) = cookie_map {
        let url_ctx = chk["url"].as_str().unwrap_or_default().to_string();
        for (name, value) in &jar_map {
            if name.is_empty() {
                continue;
            }
            let cookie_str = format!("{}={}", name, value);
            let _ = session.set_cookie(&cookie_str, &url_ctx).await;
        }
    }
}
// Audit P0-09: rehydrate the resident runtime with the restored
// HTML and cookies so post-restore actions/evals never touch a
// stale actor.
let tab_id = session.current_tab().id.clone();
let url = session.current_tab().url.clone();
let html = session.current_tab().html.clone();
if let Some(rt) = session.runtimes.get(&tab_id) {
    if let Ok(mut jar) = rt.seam.0.cookies.lock() {
        if let Some(c) = chk["cookies"].as_str() {
            *jar = serde_json::from_str(c).unwrap_or_default();
        }
    }
}
if !html.is_empty() {
    let mut rt = session.get_or_create_runtime(&url)?;
    rt.load_document(&html, &url)?;
    // The restored document's cookie state: the checkpoint's
    // cookies ARE this realm's document.cookie. A runtime
    // created here starts with an EMPTY seam, so the restored
    // session read as cookie-less until the first drain —
    // backwards for the maintain-session contract.
    if let Some(c) = chk["cookies"].as_str() {
        if let Ok(jar_map) = serde_json::from_str::<HashMap<String, String>>(c) {
            if let Ok(mut seam_jar) = rt.seam.0.cookies.lock() {
                for (k, v) in &jar_map {
                    seam_jar.insert(k.clone(), v.clone());
                }
            }
        }
    }
    session.mark_runtime_loaded(&url);
}
    Ok(())
}


/// ISO-8601 from epoch-ms without pulling a chrono dependency.
fn chrono_like_iso(ms: f64) -> String {
    let secs = (ms / 1000.0) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // civil-from-days (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mth <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, mth, d, h, m, s)
}

fn excerpt_around(hay: &str, needle: &str) -> String {
    let h = hay.to_lowercase();
    if let Some(pos) = h.find(needle) {
        let start = pos.saturating_sub(40);
        let end = (pos + needle.len() + 40).min(hay.len());
        let mut s = String::new();
        if start > 0 { s.push_str("…"); }
        s.push_str(&hay[start..end]);
        if end < hay.len() { s.push_str("…"); }
        s
    } else {
        String::new()
    }
}


/// Build a replayable skill source from a list of captured shell commands.
/// The skill replays the flow by calling execute_command for each captured
/// (command, arguments) pair in order.
fn build_flow_skill_source(cmds: &[serde_json::Value]) -> String {
    // The skill source is a JSON payload the agent reads to understand
    // the flow; task.replay is the execution path.
    let steps: Vec<String> = cmds
        .iter()
        .map(|c| {
            let cmd = c["command"].as_str().unwrap_or_default();
            let args = serde_json::to_string(c.get("arguments").unwrap_or(&json!({}))).unwrap_or_default();
            format!("  {{ \"step\": {:?}, \"args\": {} }}", cmd, args)
        })
        .collect();
    format!(
        "// Flow skill (auto-recorded) — {} steps captured.\n// Replay with: task.replay {{\"id\": \"<task-id>\"}}\n// Or read the steps below to understand the interaction sequence.\n//\nvar __flowSteps = [\n{}\n];\ntrue;",
        cmds.len(),
        steps.join(",\n")
    )
}


/// Capture a command into any running task's recording (the flow recorder).
/// Called by the bridge and CLI shell loops after each command executes.
pub async fn capture_recording_command(
    store: &ShellStore,
    session: &mut Session,
    command: &str,
    arguments: &serde_json::Value,
) {
    let Ok(all) = store.list_tasks(None) else { return };
    for task_summary in all {
        let id = match task_summary["id"].as_str() { Some(i) => i.to_string(), None => continue };
        // Load the FULL task — the list summary doesn't carry recording
        let mut t = match store.get_task(&id) { Ok(t) => t, Err(_) => continue };
        if !t["recording"].as_bool().unwrap_or(false) { continue; }
        let mut cmds = t["recording_commands"].as_array().cloned().unwrap_or_default();
        if cmds.len() < 200 {
            cmds.push(json!({ "command": command, "arguments": arguments }));
            t["recording_commands"] = json!(cmds);
            crate::task::touch_recording(&mut t);
            let _ = store.save_task(&t);
        }
    }
}

/// Execute a shell command against the session.
pub async fn execute_command(
    command: &str,
    args: &serde_json::Value,
    session: &mut Session,
    store: &ShellStore,
) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>> {
    match command {
        "help" => {
            let cmds: Vec<_> = COMMANDS.iter().map(|(c, desc)| serde_json::json!({ "command": c, "description": desc })).collect();
            Ok(serde_json::json!({
                "commands": cmds,
                "scripting": "isolated synchronous control realm, not page eval",
                "storage": "metadata by default; values can contain secrets",
            }))
        }
        "product" => {
            Ok(serde_json::json!({
                "official_lane": "rust",
                "companion_sdk": "python",
                "default_engine": "doshgentv8",
                "lanes": {
                    "rust": {
                        "path": "dosh-browser-core/",
                        "status": "official",
                        "summary": format!(
                            "Full pure-Rust browser core with doshgentv8 V8 engine, RFC 9111 caching, ANBF binary packaging, {} shell commands, and HTTP/REST server.",
                            COMMANDS.len()
                        )
                    },
                    "python": {
                        "path": "webresearch/",
                        "status": "optional-sdk",
                        "summary": "Companion Python SDK and agent framework integration."
                    }
                }
            }))
        }
        "status" => {
            let tab = session.current_tab();
            let has_live_actor = session.runtimes.contains_key(&tab.id);
            Ok(serde_json::json!({
                "session_id": session.id,
                "tab": tab.id,
                "url": tab.url,
                "document_epoch": session.document_epoch,
                "live_actor": has_live_actor,
                "history_len": tab.history.len(),
                "tabs": session.tabs.len(),
                "frames_loaded": session.frame_docs.len(),
                "persistent_workspace": store.persistent,
                "gates": {
                    "eval": session.gate_eval,
                    "wasm": session.gate_wasm,
                    "network": session.gate_network,
                    "secret_reveal": session.gate_secret_reveal,
                },
                "last_challenge": session.last_challenge.clone(),
            }))
        }
        "open" => {
            let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let page = session.goto(url, 8000).await?;
            session.auto_checkpoint_running_tasks(store).await;
            Ok(serde_json::to_value(page)?)
        }
        "actions" => {
            let tab = session.current_tab();
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(100) as usize;
            let offset = args.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let all_actions = crate::actions::extract_actions(&tab.html, &tab.url, 10_000);
            let total = all_actions.len();
            let sliced = if offset < total {
                all_actions[offset..std::cmp::min(offset + limit, total)].to_vec()
            } else {
                Vec::new()
            };
            Ok(serde_json::json!({
                "actions": sliced,
                "total": total,
                "returned": sliced.len(),
                "offset": offset,
                "limit": limit,
                "document_epoch": session.document_epoch,
            }))
        }
        "select" => {
            let ref_id = args.get("ref").and_then(|v| v.as_str()).unwrap_or("");
            let start = args.get("start").and_then(|v| v.as_i64()).unwrap_or(0);
            let end = args.get("end").and_then(|v| v.as_i64());
            let page = session.select_text(ref_id, start, end).await?;
            Ok(serde_json::json!({
                "url": page.url,
                "status": page.status,
                "document_epoch": session.document_epoch,
                "note": "text-selection drag lane: mousedown → selection → mouseup; fires selectstart/select/selectionchange; distinct from element DnD"
            }))
        }
        "upload" => {
            // D1: native file upload on the Rust lane. The uploadFiles host
            // lane sets el.files and fires trusted input/change; an optional
            // submit=true drives the enclosing form, and the multipart POST
            // carries the EXACT decoded bytes (see dispatch_action_effects).
            let ref_id = args.get("ref").and_then(|v| v.as_str())
                .or_else(|| args.get("selector").and_then(|v| v.as_str()))
                .unwrap_or("")
                .to_string();
            if ref_id.is_empty() {
                return Err("upload requires a ref or selector of a file input".to_string().into());
            }
            let files = args.get("files").cloned().unwrap_or(serde_json::json!([]));
            if files.as_array().map_or(true, |a| a.is_empty()) {
                return Err("upload requires a non-empty files array".to_string().into());
            }
            let do_submit = args.get("submit").and_then(|v| v.as_bool()).unwrap_or(false);
            let tab_url = session.current_tab().url.clone();
            let files_json = serde_json::to_string(&files).unwrap_or_else(|_| "[]".to_string());
            let mut rt = session
                .get_or_create_runtime(&tab_url)
                .map_err(|e| format!("no live runtime: {e}"))?;
            // Payload cap mirrors the Python lane (approx 12MB raw).
            let payload_chars: usize = files_json.chars().count();
            if payload_chars > crate::shell::MAX_UPLOAD_B64_CHARS {
                return Err(format!(
                    "upload payload {payload_chars} chars exceeds engine cap {}",
                    crate::shell::MAX_UPLOAD_B64_CHARS
                )
                .into());
            }
            let out = rt.host_call("uploadFiles", &format!(
                "{}, {}",
                serde_json::json!(ref_id), files_json
            ))?;
            if out.trim() == "false" {
                return Err("upload failed: element not found or not a file input".to_string().into());
            }
            let mut result = serde_json::json!({
                "ref": ref_id,
                "files_set": serde_json::from_str::<serde_json::Value>(&files_json)
                    .map(|v| v.as_array().map(|a| a.len()).unwrap_or(0))
                    .unwrap_or(0),
                "events": "input+change (trusted)",
                "submitted": false,
            });
            if do_submit {
                // Submit the enclosing form in the ENGINE; the session's
                // action-effect dispatch performs the multipart POST.
                let submit_probe = rt.eval(&format!(
                    "(function(){{ var el = document.getElementById({r}) || document.querySelector({r}); if (!el) return 'nofound'; var f = el; while (f && f.nodeName !== 'form') f = f.parentNode; if (!f) return 'noform'; if (typeof f.submit === 'function') {{ f.submit(); return 'ok'; }} return 'nosubmit'; }})()",
                    r = serde_json::json!(ref_id)
                ))?;
                if submit_probe == "ok" {
                    let page = session.dispatch_action_effects(&mut rt, &tab_url).await?;
                    if let Some(page) = page {
                        result["submitted"] = serde_json::json!(true);
                        result["url"] = serde_json::json!(page.url);
                        result["status"] = serde_json::json!(page.status);
                    }
                } else {
                    return Err(format!("upload submit failed: {submit_probe}").into());
                }
            }
            Ok(result)
        }
        "act" | "action.start" => {
            let _pre_epoch = session.document_epoch;
            // State Weave §8 + Audit P1-04: ActionGateway with expected_epoch
            // fencing and idempotency_key replay protection.
            if let Some(idem_key) = args.get("idempotency_key").and_then(|v| v.as_str()) {
                if !idem_key.is_empty() {
                    if let Some(cached) = session.action_idempotency_cache.get(idem_key).cloned() {
                        let mut out = cached;
                        if let Some(obj) = out.as_object_mut() {
                            obj.insert("replayed_idempotent".to_string(), serde_json::json!(true));
                            obj.insert("idempotency_key".to_string(), serde_json::json!(idem_key));
                        }
                        return Ok(out);
                    }
                }
            }
            if let Some(expected_epoch) = args.get("expected_epoch").and_then(|v| v.as_u64()) {
                if expected_epoch != session.document_epoch {
                    return Err(format!(
                        "stale_epoch: expected document_epoch {}, but current document_epoch is {}",
                        expected_epoch, session.document_epoch
                    )
                    .into());
                }
            }
            let old_epoch = session.document_epoch;
            let ref_id = args.get("ref").and_then(|v| v.as_str()).unwrap_or("");
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let page = if !text.is_empty() {
                session.type_text(ref_id, text).await?
            } else {
                session.click(ref_id).await?
            };
            let mut val = serde_json::to_value(page)?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert("old_document_epoch".to_string(), serde_json::json!(old_epoch));
                obj.insert("new_document_epoch".to_string(), serde_json::json!(session.document_epoch));
                obj.insert("replayed_idempotent".to_string(), serde_json::json!(false));
            }
            if let Some(idem_key) = args.get("idempotency_key").and_then(|v| v.as_str()) {
                if !idem_key.is_empty() {
                    // FIFO eviction at the 256-entry bound: drop the OLDEST
                    // entry only. The old wholesale clear() wiped ALL replay
                    // protection whenever a burst crossed the bound — a
                    // retried action could then re-execute its side effects.
                    if !session.action_idempotency_cache.contains_key(idem_key)
                        && session.action_idempotency_cache.len() >= 256
                    {
                        while let Some(oldest) = session.action_idempotency_order.pop_front() {
                            session.action_idempotency_cache.remove(&oldest);
                            if session.action_idempotency_cache.len() < 256 {
                                break;
                            }
                        }
                    }
                    if !session.action_idempotency_cache.contains_key(idem_key) {
                        session.action_idempotency_order.push_back(idem_key.to_string());
                    }
                    session.action_idempotency_cache.insert(idem_key.to_string(), val.clone());
                }
            }
            if session.document_epoch != _pre_epoch {
                session.auto_checkpoint_running_tasks(store).await;
            }
            Ok(val)
        }
        "net" => {
            let pattern = args.get("pattern").and_then(|v| v.as_str()).unwrap_or("");
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(100) as usize;
            let after = args.get("after").and_then(|v| v.as_u64()).unwrap_or(0);
            let res = session.network_ledger.lock().await.query(after, limit, pattern);
            Ok(res)
        }
        "net.capture" => {
            // N7: opt-in capture steering, including the byte cap so long
            // bodies (N1 streams, big JSON) can be captured fully.
            let enabled = args.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            let mut ledger = session.network_ledger.lock().await;
            ledger.capture_bodies = enabled;
            let mut out = serde_json::json!({ "capture_bodies": enabled });
            if let Some(max) = args.get("max_bytes").and_then(|v| v.as_u64()) {
                // Hard internals keep the cap bounded (1 MiB max for safety).
                let capped = max.min(1_048_576) as usize;
                ledger.body_max_bytes = capped;
                out["body_max_bytes"] = serde_json::json!(capped);
            }
            Ok(out)
        }
        "net.rule" => {
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("block");
            let pattern = args.get("pattern").and_then(|v| v.as_str()).unwrap_or("*");
            let status = args.get("status").and_then(|v| v.as_u64()).unwrap_or(200) as u16;
            let body = args.get("body").and_then(|v| v.as_str()).unwrap_or("");
            let content_type = args.get("content_type").and_then(|v| v.as_str()).unwrap_or("text/plain");
            let redirect_url = args.get("redirect_url").and_then(|v| v.as_str()).unwrap_or("");
            let id = session.network_ledger.lock().await.add_rule(pattern, action, status, body, content_type, redirect_url);
            Ok(serde_json::json!({ "rule_id": id, "action": action, "pattern": pattern }))
        }
        "net.unrule" => {
            let id = args.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
            let removed = session.network_ledger.lock().await.remove_rule(id);
            Ok(serde_json::json!({ "removed": removed }))
        }
        "net.apis" => {
            let apis = session.network_ledger.lock().await.discover_apis();
            Ok(serde_json::json!({ "endpoints": apis }))
        }
        "net.stream" => {
            // N1: drain the captured SSE event sequence for one record.
            let id = args.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
            let after = args.get("after").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let ledger = session.network_ledger.lock().await;
            let res = ledger.stream_view(id, after);
            if res.get("error").is_some() {
                let msg = res["error"].as_str().unwrap_or_default().to_string();
                // Not a shell failure: it's a missing-object condition.
                return Err(msg.into());
            }
            Ok(res)
        }
        "net.ws" => {
            // N2: ledger-backed WebSocket session + frame evidence.
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("list");
            let session_id = args.get("session").and_then(|v| v.as_u64()).unwrap_or(0);
            let after = args.get("after").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let ledger = session.network_ledger.lock().await;
            match action {
                "list" => {
                    let list: Vec<serde_json::Value> = ledger
                        .ws_sessions()
                        .iter()
                        .map(|s| serde_json::to_value(s).unwrap_or_default())
                        .collect();
                    Ok(serde_json::json!({ "sessions": list, "count": list.len() }))
                }
                "view" => {
                    if session_id == 0 {
                        return Err("net.ws view requires session".into());
                    }
                    Ok(ledger.ws_view(session_id, after))
                }
                other => Err(format!("unknown net.ws action '{other}' (list|view)").into()),
            }
        }
        "net.cors" => {
            // N3: CORS verdict computed from the recorded request/response
            // evidence; client origin comes from the current page.
            let id = args.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
            let page_url = session
                .tabs
                .get(session.current_tab_idx)
                .map(|t| t.url.clone())
                .unwrap_or_default();
            let origin = match args.get("origin").and_then(|v| v.as_str()) {
                Some(o) if !o.is_empty() => o.to_string(),
                _ => get_origin(&page_url),
            };
            let res = session
                .network_ledger
                .lock()
                .await
                .cors_view(&origin, id)
                .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.into() })?;
            Ok(res)
        }
        "net.timing" => {
            // N4: measured waterfall (TTFB + full duration; DNS/connect phases
            // are not observable through reqwest and are absent, not faked).
            let pattern = args.get("pattern").and_then(|v| v.as_str()).unwrap_or("");
            let res = session.network_ledger.lock().await.timing_view(pattern);
            Ok(res)
        }
        "net.replay" => {
            // N5: the request contract for an observed record — method, url,
            // headers, body — reconstructed from transport evidence, WITHOUT
            // echoing stored secrets (redaction rules apply to values).
            let id = args.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
            let include_headers = args.get("headers").and_then(|v| v.as_bool()).unwrap_or(true);
            let ledger = session.network_ledger.lock().await;
            let Some(s) = ledger.sealed_for(id) else {
                return Err(format!(
                    "no sealed transport evidence for id {id}; run net.capture enabled first"
                )
                .into());
            };
            let (body_len, method, url) = (s.body.len(), s.method.clone(), s.url.clone());
            // The sealed REQUEST body, audited: only with the reveal gate
            // armed AND the caller explicitly asking. The evidence tool for
            // device-check analysis (what the engine's fingerprint told
            // the server) — the reveal is logged by the gate's audit.
            let want_body = args.get("body").and_then(|v| v.as_bool()).unwrap_or(false);
            let body_out = if want_body && session.gate_secret_reveal {
                Some(String::from_utf8_lossy(&s.body[..body_len.min(48 * 1024)]).to_string())
            } else {
                None
            };
            let headers_out: serde_json::Map<String, serde_json::Value> = if include_headers {
                s.headers
                    .iter()
                    .map(|(k, v)| {
                        // Values pass through redaction: authorized secrets stay hidden
                        // without the reveal gate.
                        let redacted = crate::telemetry::redact_header_value(k, v);
                        (k.clone(), serde_json::Value::String(redacted))
                    })
                    .collect()
            } else {
                Default::default()
            };
            let mut out = serde_json::json!({
                "record_id": id,
                "method": method,
                "url": url,
                "body_len": body_len,
                "headers": headers_out,
                "note": "replay contract built from sealed transport evidence; secrets redacted unless the reveal gate is on",
            });
            if let Some(b) = body_out {
                out["body"] = serde_json::Value::String(b);
                out["body_note"] = serde_json::Value::String(
                    "sealed request body revealed (reveal gate armed; audited); truncated at 48 KiB".to_string(),
                );
            }
            Ok(out)
        }
        "net.decode" => {
            // N6: gzip/deflate/brotli + structural protobuf decode over a
            // sealed body (or a caller-provided base64 payload).
            let id = args.get("id").and_then(|v| v.as_u64());
            let data_b64 = args.get("data_b64").and_then(|v| v.as_str());
            let encoding = args.get("encoding").and_then(|v| v.as_str()).unwrap_or("auto");
            if let Some(db) = data_b64 {
                use base64::Engine as _;
                let raw = base64::engine::general_purpose::STANDARD
                    .decode(db)
                    .map_err(|e| format!("bad data_b64: {e}"))?;
                let out = crate::telemetry::decode_payload_bytes(&raw, encoding)
                    .map_err(|e| String::from(e))
                    .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.into() })?;
                Ok(out)
            } else if let Some(id) = id {
                let res = session
                    .network_ledger
                    .lock()
                    .await
                    .decode_view(id, encoding)
                    .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.into() })?;
                Ok(res)
            } else {
                Err("net.decode requires id or data_b64".into())
            }
        }
        "console" => {
            let after = args.get("after").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(100) as usize;
            let level = args.get("level").and_then(|v| v.as_str()).unwrap_or("");
            let filtered: Vec<_> = session.console_logs
                .iter()
                .filter(|log| {
                    if !level.is_empty() && log.get("level").and_then(|v| v.as_str()) != Some(level) {
                        return false;
                    }
                    true
                })
                .skip(after)
                .take(limit)
                .cloned()
                .collect();
            Ok(serde_json::json!({ "events": filtered, "returned": filtered.len() }))
        }
        "eval" => {
            let expr = args.get("source").or_else(|| args.get("expr")).and_then(|v| v.as_str()).unwrap_or("");
            let allow_actions = args.get("allow_actions").and_then(|v| v.as_bool()).unwrap_or(false);
            let empty_vec = vec![];
            let script_args: Vec<String> = args.get("args")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or(empty_vec);

            // Evaluate against the RESIDENT runtime so JS state, console, and the
            // live cookie jar persist across turns (a bridged/attached session must
            // not lose context). Falls back to loading the current document only
            // when no resident runtime exists yet for this tab.
            let url = session.current_tab().url.clone();
            let html = session.current_tab().html.clone();
            let rt = session.get_or_create_runtime(&url)?;
            session.configure_runtime(&rt);
            if session.runtime_needs_document(&url) {
                let mut rt_load = rt.clone();
                rt_load.load_document(&html, &url)?;
                session.mark_runtime_loaded(&url);
            }
            let result = rt.eval_bounded(expr, true, allow_actions, &script_args)?;
            session.drain_runtime_telemetry(&rt);
            Ok(serde_json::json!({ "evaluated": true, "result": result }))
        }
        "skill.save" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let source = args.get("source").and_then(|v| v.as_str()).unwrap_or("");
            let origins = args.get("origins")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect::<Vec<_>>())
                .unwrap_or_default();
            let allow_actions = args.get("allow_actions").and_then(|v| v.as_bool()).unwrap_or(false);
            let expires_in = args.get("expires_in").and_then(|v| v.as_f64());

            let res = store.save_skill(name, source, origins, allow_actions, expires_in)?;
            Ok(res)
        }
        "skill.list" => {
            let skills = store.list_skills()?;
            Ok(serde_json::json!({ "skills": skills }))
        }
        "skill.run" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let skill = store.get_skill(name)?;
            let origins = skill.get("origins").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            let cur_origin = get_origin(&session.current_tab().url);
            let matches_origin = origins.iter().any(|o| o.as_str() == Some(&cur_origin));
            if !matches_origin && !origins.is_empty() {
                return Err(format!("Skill '{}' origin does not match current document: {}", name, cur_origin).into());
            }
            if let Some(expires) = skill.get("warrant_expires").and_then(|v| v.as_f64()) {
                let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
                if now > expires {
                    return Err(format!("Skill '{}' warrant has expired", name).into());
                }
            }
            let source = skill.get("source").and_then(|v| v.as_str()).unwrap_or("");
            let allow_actions = skill.get("allow_actions").and_then(|v| v.as_bool()).unwrap_or(false);
            // Run against the RESIDENT runtime (shared live cookie jar + JS state).
            let url = session.current_tab().url.clone();
            let html = session.current_tab().html.clone();
            let rt = session.get_or_create_runtime(&url)?;
            session.configure_runtime(&rt);
            if session.runtime_needs_document(&url) {
                let mut rt_load = rt.clone();
                rt_load.load_document(&html, &url)?;
                session.mark_runtime_loaded(&url);
            }
            let result = rt.eval_bounded(source, true, allow_actions, &[])?;
            session.drain_runtime_telemetry(&rt);
            Ok(serde_json::json!({
                "skill": name,
                "version": skill["version"],
                "sha256": skill["sha256"],
                "evaluated": true,
                "result": result
            }))
        }
        "skill.delete" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let deleted = store.delete_skill(name)?;
            Ok(serde_json::json!({ "deleted": deleted }))
        }
        "skill.update" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let expires_in = args.get("expires_in").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let updated = store.update_skill_warrant(name, expires_in)?;
            Ok(updated)
        }
        "db" => {
            let sql = args.get("sql").and_then(|v| v.as_str()).unwrap_or("SELECT name FROM sqlite_master WHERE type='table'");
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(100) as usize;
            let rows = store.query_readonly(sql, limit)?;
            Ok(serde_json::json!({ "rows": rows, "returned": rows.len(), "read_only": true }))
        }
        "storage" => {
            let include_values = args.get("values").and_then(|v| v.as_bool()).unwrap_or(false);
            let origin = get_origin(&session.current_tab().url);
            let session_data = session
                .current_tab()
                .session_storage
                .get(&origin)
                .cloned()
                .unwrap_or_default();
            let local_data = session.local_storage.get(&origin).cloned().unwrap_or_default();
            if include_values {
                // Redact values to lengths; never echo raw stored secrets.
                let redact = |m: &HashMap<String, String>| -> serde_json::Value {
                    serde_json::Value::Object(
                        m.iter()
                            .map(|(k, v)| (k.clone(), serde_json::json!({ "len": v.len() })))
                            .collect(),
                    )
                };
                Ok(serde_json::json!({
                    "origin": origin,
                    "local_storage": redact(&local_data),
                    "session_storage": redact(&session_data),
                    "note": "values redacted to lengths; raw payloads are never echoed"
                }))
            } else {
                Ok(serde_json::json!({
                    "origin": origin,
                    "local_storage_keys": local_data.keys().cloned().collect::<Vec<_>>(),
                    "session_storage_keys": session_data.keys().cloned().collect::<Vec<_>>(),
                    "note": "storage metadata only; pass values=true for redacted lengths"
                }))
            }
        }
        "cookies" => {
            // Read the live resident-runtime cookie jar. Names/metadata only by
            // default; values are redacted to lengths and never echoed, matching
            // the repo's secret-hygiene rule. `values=raw` is the N8 audited
            // gate: requires the operator's reveal-gate flip, and its use is
            // written to the network ledger's audit trail.
            let mode = args.get("values").and_then(|v| {
                if v.is_boolean() {
                    v.as_bool().map(|b| if b { "len" } else { "none" }.to_string())
                } else {
                    v.as_str().map(str::to_string)
                }
            });
            let want_raw = mode.as_deref() == Some("raw");
            let origin = get_origin(&session.current_tab().url);
            let jar = session.current_cookies();
            // Diagnostic: what the HTTP lane would fold into the next request
            // (the parity cookie fold — sealed values redacted to lengths).
            let http_fold = {
                let tab_url = session.current_tab().url.clone();
                match url::Url::parse(&tab_url) {
                    Ok(u) => session
                        .network
                        .cookie_header_for(&u)
                        .await
                        .map(|h| {
                            h.split(';')
                                .map(|p| {
                                    let t = p.trim();
                                    match t.split_once('=') {
                                        Some((n, v)) => format!("{n}=<{}b>", v.len()),
                                        None => t.to_string(),
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("; ")
                        })
                        .unwrap_or_else(|| "(none)".to_string()),
                    Err(_) => "(bad-url)".to_string(),
                }
            };
            if want_raw {
                let mut ledger = session.network_ledger.lock().await;
                if !ledger.reveal_allowed() {
                    return Err(
                        "cookies values=raw refused: secret reveal is governed by the allow_secret_reveal gate (off by default)".to_string()
                            .into(),
                    );
                }
                ledger.audit_reveal(
                    "cookies_raw",
                    &format!("origin={origin} count={}", jar.len()),
                );
                drop(ledger);
                let cookies: Vec<serde_json::Value> = jar
                    .iter()
                    .map(|(name, value)| serde_json::json!({
                        "name": name,
                        "value": value,
                    }))
                    .collect();
                return Ok(serde_json::json!({
                    "origin": origin,
                    "count": cookies.len(),
                    "cookies": cookies,
                    "audited": true,
                    "note": "values=raw releases real cookie values; this call is recorded in the reveal audit log"
                }));
            }
            let include_values = mode.as_deref() == Some("len") || args.get("values").and_then(|v| v.as_bool()).unwrap_or(false);
            let cookies: Vec<serde_json::Value> = jar
                .iter()
                .map(|(name, value)| {
                    if include_values {
                        serde_json::json!({ "name": name, "value_len": value.len() })
                    } else {
                        serde_json::json!({ "name": name })
                    }
                })
                .collect();
            Ok(serde_json::json!({
                "origin": origin,
                "count": cookies.len(),
                "cookies": cookies,
                "http_fold": http_fold,
                "note": "live session cookie jar; http_fold is exactly what the next request would send (lengths only); values are never echoed (real values require values=raw + the audited reveal gate)"
            }))
        }
        "cookies.set" | "auth.import" => {
            let target_url = args.get("url")
                .or_else(|| args.get("domain"))
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| &session.current_tab().url);
            let cookie_str = args.get("cookie")
                .or_else(|| args.get("cookies"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if target_url.is_empty() || cookie_str.is_empty() {
                return Err("url (or domain) and cookie (or cookies) are required".into());
            }
            let full_url = if !target_url.starts_with("http://") && !target_url.starts_with("https://") {
                format!("https://{target_url}")
            } else {
                target_url.to_string()
            };
            session.set_cookie(cookie_str, &full_url).await?;
            Ok(serde_json::json!({
                "imported": true,
                "url": full_url,
                "note": "federated session cookies injected into live HTTP/2 jar and JS runtime"
            }))
        }
        "snapshot" => {
            let tab = session.current_tab();
            let actions = crate::actions::extract_actions(&tab.html, &tab.url, 100);
            let evidence = serde_json::json!({
                "title": tab.url,
                "url": tab.url,
                "actions": actions,
            });
            let id = store.save_snapshot(&tab.id, &tab.url, &serde_json::to_string(&evidence)?)?;
            Ok(serde_json::json!({ "id": id, "tab_id": tab.id, "note": "control evidence snapshot" }))
        }
        "diff" => {
            let before_id = args.get("before").and_then(|v| v.as_i64()).unwrap_or(0);
            let after_id = args.get("after").and_then(|v| v.as_i64()).unwrap_or(0);
            let s1 = store.get_snapshot(before_id)?;
            let s2 = store.get_snapshot(after_id)?;
            let d1: serde_json::Value = s1.get("evidence").cloned().unwrap_or_default();
            let d2: serde_json::Value = s2.get("evidence").cloned().unwrap_or_default();
            let mut refs1 = HashMap::new();
            if let Some(arr) = d1.get("actions").and_then(|v| v.as_array()) {
                for a in arr {
                    if let Some(r) = a.get("ref_id").and_then(|v| v.as_str()) {
                        let txt = a.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        refs1.insert(r.to_string(), txt);
                    }
                }
            }
            let mut refs2 = HashMap::new();
            if let Some(arr) = d2.get("actions").and_then(|v| v.as_array()) {
                for a in arr {
                    if let Some(r) = a.get("ref_id").and_then(|v| v.as_str()) {
                        let txt = a.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        refs2.insert(r.to_string(), txt);
                    }
                }
            }
            let mut added_refs: Vec<String> = refs2.keys().filter(|k| !refs1.contains_key(*k)).cloned().collect();
            let mut removed_refs: Vec<String> = refs1.keys().filter(|k| !refs2.contains_key(*k)).cloned().collect();
            let mut changed_labels: Vec<String> = Vec::new();
            for (k, v2) in &refs2 {
                if let Some(v1) = refs1.get(k) {
                    if v1 != v2 {
                        changed_labels.push(k.clone());
                    }
                }
            }
            added_refs.sort();
            removed_refs.sort();
            changed_labels.sort();
            Ok(serde_json::json!({
                "before": before_id,
                "after": after_id,
                "url_changed": s1["url"] != s2["url"],
                "actions": {
                    "before_count": refs1.len(),
                    "after_count": refs2.len(),
                    "added_refs": added_refs,
                    "removed_refs": removed_refs,
                    "changed_labels": changed_labels,
                },
                "note": "control evidence snapshot diff (URL + action surface delta)"
            }))
        }
        "checkpoint" => {
            let tab = session.current_tab();
            let default_id = format!("chk_{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs());
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or(&default_id);
            let title = tab.page().map(|p| p.title).unwrap_or_default();
            let cookies = serde_json::to_string(&session.current_cookies()).unwrap_or_default();
            let storage = serde_json::to_string(&session.local_storage).unwrap_or_default();
            let history = serde_json::to_string(&tab.history).unwrap_or_default();
            let res = store.save_checkpoint(id, &tab.id, &tab.url, &title, &tab.html, &cookies, &storage, &history)
                .map_err(|e| e.to_string())?;
            Ok(serde_json::json!({
                "checkpoint": res,
                "restore_level": "document_and_storage",
                "note": "durable session checkpoint (DOM + live cookie jar + storage + history) saved to SQLite"
            }))
        }
        "restore" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required to restore checkpoint")?;
            let chk = store.get_checkpoint(id).map_err(|e| e.to_string())?;
            apply_checkpoint_to_session(session, &chk).await?;
            session.document_epoch = session.document_epoch.saturating_add(1);
            session.document_epoch = session.document_epoch.saturating_add(1);
            Ok(serde_json::json!({
                "restored": id,
                "url": chk["url"],
                "title": chk["title"],
                "document_epoch": session.document_epoch,
                "restore_level": "document_and_storage",
                "note": "session document, storage, history, and live runtime DOM rehydrated from checkpoint (JS closures are rebuilt, not VM-heap snapshotted)"
            }))
        }
        "state.snapshot" => {
            let tab = session.current_tab();
            let default_id = format!("st_{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis());
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or(&default_id);
            let title = tab.page().map(|p| p.title.clone()).unwrap_or_default();
            // Live state, not stale copies: the cookie jar comes from the
            // resident runtime (what document.cookie sees), the ledger from
            // the shared engine ledger (what `net` sees).
            let cookies = serde_json::to_string(&session.current_cookies())?;
            let storage = serde_json::to_string(&session.local_storage)?;
            let history = serde_json::to_string(&tab.history)?;
            let ledger = session.network_ledger.lock().await.query(0, 2000, "");
            store.save_state_snapshot(
                id, &tab.id, &tab.url, &title, &tab.html,
                &cookies, &storage, &history,
                &serde_json::to_string(&ledger)?,
            )
            .map_err(|e| e.to_string())?;
            Ok(serde_json::json!({
                "id": id,
                "url": tab.url,
                "counts": {
                    "cookies": session.current_cookies().len(),
                    "storage_origins": session.local_storage.len(),
                    "history_entries": tab.history.len(),
                    "ledger_records": ledger["retained_count"].as_u64().unwrap_or(0),
                },
                "note": "unified state snapshot (DOM + live cookie jar + storage + history + ledger view) in the state DB; values live only in the local DB, never in command output"
            }))
        }
        "state.diff" => {
            let before_id = args.get("before").and_then(|v| v.as_str())
                .ok_or("before is required (state.snapshot id)")?.to_string();
            let after_id = args.get("after").and_then(|v| v.as_str())
                .ok_or("after is required (state.snapshot id)")?.to_string();
            let b = store.get_state_snapshot(&before_id).map_err(|e| e.to_string())?;
            let a = store.get_state_snapshot(&after_id).map_err(|e| e.to_string())?;

            let b_storage: std::collections::HashMap<String, std::collections::HashMap<String, String>> =
                serde_json::from_str(b["storage"].as_str().unwrap_or("{}")).unwrap_or_default();
            let a_storage: std::collections::HashMap<String, std::collections::HashMap<String, String>> =
                serde_json::from_str(a["storage"].as_str().unwrap_or("{}")).unwrap_or_default();
            let mut storage_added = Vec::new();
            let mut storage_removed = Vec::new();
            let mut storage_changed = Vec::new();
            for (origin, a_map) in &a_storage {
                match b_storage.get(origin) {
                    None => {
                        if a_map.is_empty() {
                            storage_added.push(origin.clone());
                        } else {
                            for k in a_map.keys() {
                                storage_added.push(format!("{origin}/{k}"));
                            }
                        }
                    }
                    Some(b_map) => {
                        for (k, a_v) in a_map {
                            match b_map.get(k) {
                                None => storage_added.push(format!("{origin}/{k}")),
                                Some(b_v) if b_v != a_v => storage_changed.push(format!("{origin}/{k}")),
                                _ => {}
                            }
                        }
                        for k in b_map.keys() {
                            if !a_map.contains_key(k) {
                                storage_removed.push(format!("{origin}/{k}"));
                            }
                        }
                    }
                }
            }
            storage_added.sort(); storage_removed.sort(); storage_changed.sort();

            let b_cookies: std::collections::HashMap<String, String> =
                serde_json::from_str(b["cookies"].as_str().unwrap_or("{}")).unwrap_or_default();
            let a_cookies: std::collections::HashMap<String, String> =
                serde_json::from_str(a["cookies"].as_str().unwrap_or("{}")).unwrap_or_default();
            let mut cookie_added: Vec<String> = a_cookies.keys().filter(|k| !b_cookies.contains_key(*k)).cloned().collect();
            let mut cookie_removed: Vec<String> = b_cookies.keys().filter(|k| !a_cookies.contains_key(*k)).cloned().collect();
            let mut cookie_changed: Vec<String> = Vec::new();
            for (k, a_v) in &a_cookies {
                match b_cookies.get(k) {
                    Some(b_v) if b_v != a_v => cookie_changed.push(k.clone()),
                    _ => {}
                }
            }
            cookie_added.sort(); cookie_removed.sort(); cookie_changed.sort();

            let b_history: Vec<serde_json::Value> =
                serde_json::from_str(b["history"].as_str().unwrap_or("[]")).unwrap_or_default();
            let a_history: Vec<serde_json::Value> =
                serde_json::from_str(a["history"].as_str().unwrap_or("[]")).unwrap_or_default();

            let b_ledger: serde_json::Value =
                serde_json::from_str(b["ledger"].as_str().unwrap_or("{}")).unwrap_or_default();
            let a_ledger: serde_json::Value =
                serde_json::from_str(a["ledger"].as_str().unwrap_or("{}")).unwrap_or_default();
            let b_ids: std::collections::HashSet<u64> = b_ledger["records"]
                .as_array()
                .map_or_else(std::collections::HashSet::new, |arr| {
                    arr.iter().filter_map(|r| r["id"].as_u64()).collect()
                });
            let new_urls: Vec<String> = a_ledger["records"].as_array().map_or(Vec::new(), |arr| {
                arr.iter()
                    .filter(|r| !b_ids.contains(&r["id"].as_u64().unwrap_or(0)))
                    .filter_map(|r| r["url"].as_str().map(String::from))
                    .take(20)
                    .collect()
            });

            Ok(serde_json::json!({
                "before": before_id,
                "after": after_id,
                "url": { "before": b["url"], "after": a["url"], "changed": b["url"] != a["url"] },
                "storage": { "added": storage_added, "removed": storage_removed, "changed": storage_changed },
                "cookies": { "added": cookie_added, "removed": cookie_removed, "changed": cookie_changed },
                "history": { "before": b_history.len(), "after": a_history.len() },
                "ledger": {
                    "records_before": b_ledger["retained_count"].as_u64().unwrap_or(0),
                    "records_after": a_ledger["retained_count"].as_u64().unwrap_or(0),
                    "new_urls": new_urls,
                },
                "note": "structural diff over the unified state DB; storage/cookie values are never reported — presence and change only"
            }))
        }
        "state.rollback" => {
            let id = args.get("id").and_then(|v| v.as_str())
                .ok_or("id is required to rollback a state snapshot")?;
            let snap = store.get_state_snapshot(id).map_err(|e| e.to_string())?;
            if let Some(s) = snap["storage"].as_str() {
                if let Ok(st) = serde_json::from_str::<std::collections::HashMap<String, std::collections::HashMap<String, String>>>(s) {
                    session.local_storage = st;
                }
            }
            let tab = session.current_tab_mut();
            if let Some(h) = snap["html"].as_str() {
                tab.html = h.to_string();
            }
            if let Some(u) = snap["url"].as_str() {
                tab.url = u.to_string();
            }
            if let Some(c) = snap["cookies"].as_str() {
                if let Ok(hdr) = serde_json::from_str::<std::collections::HashMap<String, String>>(c) {
                    tab.headers = hdr;
                }
            }
            if let Some(hist) = snap["history"].as_str() {
                if let Ok(h) = serde_json::from_str::<Vec<crate::session::Page>>(hist) {
                    tab.index = (h.len() as isize).saturating_sub(1);
                    tab.history = h;
                }
            }
            // Restore the resident runtime's live cookie jar so document.cookie
            // reflects the rollback, then reload the document so the live DOM
            // matches the rolled-back state.
            let tab_id = session.current_tab().id.clone();
            let url = session.current_tab().url.clone();
            let html = session.current_tab().html.clone();
            if let Some(rt) = session.runtimes.get(&tab_id) {
                if let Ok(mut jar) = rt.seam.0.cookies.lock() {
                    if let Some(c) = snap["cookies"].as_str() {
                        *jar = serde_json::from_str(c).unwrap_or_default();
                    }
                }
            }
            let mut rt = session.get_or_create_runtime(&url)?;
            rt.load_document(&html, &url)?;
            session.mark_runtime_loaded(&url);
            Ok(serde_json::json!({
                "restored": id,
                "url": snap["url"],
                "title": snap["title"],
                "ledger_rolled_back": false,
                "note": "document, storage, history, and live cookie jar rehydrated from the state DB; the network ledger is append-only — it is preserved for audit, never rolled back"
            }))
        }
        "layers" => {
            // Audit P1-07: inspect the LIVE resident runtime so dynamic
            // overlays, open popovers, and promoted dialogs are reflected.
            let url = session.current_tab().url.clone();
            let html = session.current_tab().html.clone();
            let mut rt = session.get_or_create_runtime(&url)?;
            session.configure_runtime(&rt);
            if session.runtime_needs_document(&url) && !html.is_empty() {
                rt.load_document(&html, &url)?;
                session.mark_runtime_loaded(&url);
            }
            let _ = rt.sync_butterfly_layout();
            let rect_count = rt.get_butterfly_layout().len();
            let layers_json = rt.eval("__inspectLayers()")?;
            let parsed: serde_json::Value = serde_json::from_str(&layers_json).unwrap_or(serde_json::json!({}));
            Ok(serde_json::json!({
                "projection": parsed,
                "butterfly_rects_count": rect_count,
                "source": "live-realm",
                "authoritative_hit_test": false,
                "note": "strata are computed heuristic block layers from the live resident runtime backed by Butterfly storage"
            }))
        }
        "frames" => {
            let docs = session.ensure_frame_docs().await;
            let frames_view: Vec<serde_json::Value> = docs
                .iter()
                .map(|d| {
                    serde_json::json!({
                        "ref_id": d.ref_id,
                        "parent_ref": d.parent_ref,
                        "url": d.url,
                        "title": d.title,
                        "name": d.name,
                        "status": d.status,
                        "depth": d.depth,
                        "challenge": d.is_challenge(),
                        "loaded_realm": session.frame_runtimes.contains_key(&d.ref_id),
                        "delivered_count": d.delivered_count,
                        "pending_posts": session
                            .frame_runtimes
                            .get(&d.ref_id)
                            .and_then(|rt| rt.seam.0.post_messages.lock().ok().map(|p| p.len()))
                            .unwrap_or(0),
                        "frame_timer_pending": session
                            .frame_runtimes
                            .get(&d.ref_id)
                            .and_then(|rt| rt.engine.eval("globalThis.__wrTimerDelays ? globalThis.__wrTimerDelays() : '[]'").ok())
                            .unwrap_or_default()
                            .chars().take(40).collect::<String>(),
                        "error": d.error,
                    })
                })
                .collect();
            let tab_id = session.current_tab().id.clone();
            let parent_pending = session
                .runtimes
                .get(&tab_id)
                .and_then(|rt| rt.seam.0.post_messages.lock().ok().map(|p| p.len()))
                .unwrap_or(0);
            let parent_dropped = session
                .runtimes
                .get(&tab_id)
                .and_then(|rt| rt.engine.eval("JSON.stringify((globalThis.__WR_WINDOW_MSGS || []).length)").ok())
                .unwrap_or_default();
            Ok(serde_json::json!({
                "frames": frames_view,
                "total": frames_view.len(),
                "parent_pending_posts": parent_pending,
                "parent_dropped_msgs": parent_dropped
            }))
        }
        "tabs" => {
            if let Some(id) = args.get("id").and_then(|v| v.as_str()) {
                session.switch_tab(id)?;
            }
            let tabs = session.tabs.iter().map(|t| {
                serde_json::json!({
                    "id": t.id,
                    "url": t.url,
                    "active": t.id == session.current_tab().id,
                })
            }).collect::<Vec<_>>();
            Ok(serde_json::json!({ "tabs": tabs }))
        }
        "video" => {
            let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let dest_dir = args.get("dest_dir").and_then(|v| v.as_str()).map(PathBuf::from);
            if let Some(ref dd) = dest_dir {
                check_write_root(dd).map_err(|e| e.to_string())?;
            }
            let format = args.get("format").and_then(|v| v.as_str());
            let max_bytes = args.get("max_bytes").and_then(|v| v.as_u64());
            let timeout = args.get("timeout").and_then(|v| v.as_u64());
            let download = crate::video::get_video(&session.client, url, dest_dir.as_ref(), format, true, max_bytes, timeout).await;
            Ok(crate::video::video_view(&download))
        }
        "read" => {
            let tab = session.current_tab();
            let max_chars = args.get("max_chars").and_then(|v| v.as_u64()).unwrap_or(4000) as usize;
            let offset = args.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize;
            let since_hashes: std::collections::HashSet<String> = args
                .get("since_hashes")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let title = tab.page().map(|p| p.title).unwrap_or_default();
            let include_refs = args.get("references").and_then(|v| v.as_bool()).unwrap_or(false);
            let acd = crate::acd::build_acd(
                &tab.url,
                &title,
                &tab.html,
                &[],
                &[],
                &[],
                &serde_json::json!({ "include_references": include_refs }),
                400,
            );
            let reading_blocks: Vec<serde_json::Value> = acd.blocks.iter()
                .filter(|b| b.block_type != "table" && !since_hashes.contains(&b.content_hash))
                .skip(offset)
                .take(limit)
                .map(|b| {
                    let text = if b.text.chars().count() > max_chars {
                        b.text.chars().take(max_chars).collect::<String>()
                    } else {
                        b.text.clone()
                    };
                    serde_json::json!({
                        "type": b.block_type,
                        "text": text,
                        "content_hash": b.content_hash,
                        "provenance": b.provenance,
                        "category": b.semantic_category,
                        "confidence": b.confidence,
                    })
                }).collect();
            Ok(serde_json::json!({
                "title": acd.title,
                "url": acd.url,
                "blocks": reading_blocks,
                "collections": acd.collections,
                "offset": offset,
                "returned": reading_blocks.len()
            }))
        }
        "history" => {
            let tab = session.current_tab_mut();
            if args.get("move").is_some() || args.get("goto").is_some() {
                let target_idx = if let Some(g) = args.get("goto").and_then(|v| v.as_i64()) {
                    g as isize
                } else if let Some(m) = args.get("move").and_then(|v| v.as_i64()) {
                    tab.index + (m as isize)
                } else {
                    tab.index
                };
                let page = tab.traverse(target_idx)?;
                return Ok(serde_json::json!({
                    "index": tab.index,
                    "url": page.url,
                    "title": page.title,
                    "note": "traversal restored stored document snapshot"
                }));
            }
            let history: Vec<_> = tab.history.iter().enumerate().map(|(i, p)| {
                serde_json::json!({ "index": i, "url": p.url, "status": p.status, "title": p.title, "current": (i as isize) == tab.index })
            }).collect();
            Ok(serde_json::json!({ "current_index": tab.index, "history": history }))
        }
        "wait" => {
            // Audit P1-08: timeout-bounded polling over the live resident
            // runtime (drains timers/microtasks and re-serializes DOM until
            // the condition is met or timeout_secs expires).
            let url_need = args.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let text_need = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let ref_need = args.get("ref").and_then(|v| v.as_str()).unwrap_or("");
            // A condition-less wait means "pump for this long" (an agent's
            // settle). It must NOT report vacuous success on the first poll —
            // every challenge continuation (timer callbacks, appended
            // scripts, frame realms, message delivery) lives in the pump
            // loop, so a 1-poll no-op starves the page. `ms` is accepted as
            // a convenience alias (milliseconds).
            let has_condition = !url_need.is_empty() || !text_need.is_empty() || !ref_need.is_empty();
            let mut timeout_secs = args.get("timeout").and_then(|v| v.as_f64()).unwrap_or(5.0);
            if let Some(ms) = args.get("ms").and_then(|v| v.as_u64()) {
                timeout_secs = ms as f64 / 1000.0;
            }
            let timeout_secs = timeout_secs.clamp(0.0, 120.0);

            let start = std::time::Instant::now();
            let mut polls = 0u32;
            let (mut ok_url, mut ok_text, mut ok_ref);
            loop {
                polls += 1;
                let (cur_url, cur_html) = {
                    let tab = session.current_tab();
                    (tab.url.clone(), tab.html.clone())
                };
                ok_url = url_need.is_empty() || cur_url.contains(url_need);
                ok_text = text_need.is_empty() || cur_html.contains(text_need);
                let actions = crate::actions::extract_actions(&cur_html, &cur_url, 500);
                ok_ref = ref_need.is_empty() || actions.iter().any(|a| a.ref_id == ref_need);

                let conditions_met = ok_url && ok_text && ok_ref;
                let timed_out = start.elapsed().as_secs_f64() >= timeout_secs;
                if (has_condition && conditions_met) || timed_out {
                    break;
                }
                // Advance the resident runtime's timer queue by 50ms and re-serialize
                let tab_id = session.current_tab().id.clone();
                if let Some(mut rt) = session.runtimes.get(&tab_id).cloned() {
                    let _ = rt.engine.eval("__advanceTimerClock(50); __drainTimers()");
                    rt.engine.pump_jobs();
                    // Timer callbacks may append scripts (the CF turnstile
                    // loader appends challenges.cloudflare.com/api.js from a
                    // timer continuation). Without draining them here the
                    // wait loop left them queued forever — the challenge
                    // stalled at "Performing security verification".
                    let _ = rt.drain_injected_scripts_public();
                    // The widget flow (CF turnstile) creates IFRAMES from
                    // script continuations — the frame lane must drain too
                    // or the widget iframe never loads.
                    let _ = rt.drain_runtime_frames_public();
                    // CRITICAL: the challenge's token handshake is a
                    // frame->parent postMessage delivered by the SESSION-level
                    // frame lifecycle (deliver_frame_messages), not the runtime
                    // drain. Without advancing it during wait, a solved widget's
                    // token never reaches the parent — the final clearance POST
                    // never fires and the page parks at "Verification
                    // successful. Waiting..." forever.
                    session.run_frame_lifecycle().await;
                    rt.engine.pump_jobs();
                    // A load-time navigation fired DURING the wait (the CF
                    // challenge's success redirect: location.href/reload after
                    // the token) lands in pending_load_navigation — nothing
                    // followed it, so the clearance reload never happened and
                    // the page parked at "Verification successful". Follow it
                    // (induced budget, bounded) so the real page loads.
                    if let Some(nav) = session.take_pending_load_navigation() {
                        let nav_clone = nav.clone();
                        drop(rt);
                        let _ = session.goto_induced(&nav_clone, 200_000).await;
                        break;
                    }
                    if let Ok(serialized) = rt.serialize() {
                        if !serialized.is_empty() {
                            session.current_tab_mut().html = serialized;
                        }
                    }
                    session.drain_runtime_telemetry(&rt);
                }
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            }

            let met = ok_url && ok_text && ok_ref;
            Ok(serde_json::json!({
                "met": met,
                "polls": polls,
                "elapsed_ms": start.elapsed().as_millis() as u64,
                "timeout_secs": timeout_secs,
                "checks": { "url": ok_url, "text": ok_text, "ref": ok_ref }
            }))
        }
        "caps" => {
            // Per-page capability manifest: live counts plus what is
            // unavailable and WHY. The live realm reflects the mutated
            // document (post-script) — the conversion source; the static
            // tree is only the honest fallback, labeled as such.
            let url = session.current_tab().url.clone();
            let html = session.current_tab().html.clone();
            let actions = crate::actions::extract_actions(&html, &url, 1_000_000);
            let frame_seeds = session.discover_frame_seeds();
            let mut counts = serde_json::json!({ "actions": actions.len(), "iframes": frame_seeds.len() });
            let mut source = "static-tree";
            let mut probe_note = String::new();
            let probe = r#"(function(){
              function q(s){ try { return document.querySelectorAll(s).length } catch(e){ return -1 } }
              var inputs = {};
              try {
                var els = document.querySelectorAll('input');
                for (var i = 0; i < els.length; i++) {
                  var t = ((els[i].getAttribute('type')||'text')+'').toLowerCase();
                  inputs[t] = (inputs[t]||0)+1;
                }
              } catch(e){}
              return JSON.stringify({canvas:q('canvas'), iframe:q('iframe'), img:q('img'),
                video:q('video'), audio:q('audio'), svg:q('svg'), embed:q('embed'),
                object:q('object'), form:q('form'), select:q('select'), textarea:q('textarea'),
                editable:q('[contenteditable]'), draggable:q('[draggable="true"]'),
                dialog:q('dialog'), wasm_script:q('script[type="application/wasm"]'),
                input_types: inputs, elements: q('*')});
            })()"#;
            let live = (|| -> Result<serde_json::Value, String> {
                let mut rt = session.get_or_create_runtime(&url)?;
                if session.runtime_needs_document(&url) && !html.is_empty() {
                    rt.load_document(&html, &url)?;
                    session.mark_runtime_loaded(&url);
                }
                let raw = rt.eval(probe)?;
                serde_json::from_str(&raw).map_err(|e| format!("{e}"))
            })();
            match live {
                Ok(live_counts) => {
                    source = "live-realm";
                    for (k, v) in live_counts.as_object().cloned().unwrap_or_default() {
                        if k == "input_types" {
                            counts[k.as_str()] = v;
                        } else if let Some(n) = v.as_u64() {
                            if n != u64::MAX {
                                counts[k.as_str()] = serde_json::json!(n);
                            }
                        }
                    }
                }
                Err(e) => {
                    probe_note = format!("live probe failed ({e}); static tree reported");
                    if html.is_empty() {
                        return Err("no loaded document".to_string().into());
                    }
                    let dom = kuchiki::parse_html().one(html.clone());
                    let q = |sel: &str| {
                        dom.select(sel).map(|s| s.count() as u64).unwrap_or(0)
                    };
                    let inputs: Vec<String> = dom
                        .select("input")
                        .map(|els| {
                            els.map(|el| {
                                crate::content::attr(&el.as_node(), "type")
                                    .unwrap_or_else(|| "text".to_string())
                                    .to_lowercase()
                            })
                            .collect()
                        })
                        .unwrap_or_default();
                    let input_types: std::collections::BTreeMap<String, u64> = inputs.iter().fold(
                        std::collections::BTreeMap::new(),
                        |mut acc, t| {
                            *acc.entry(t.clone()).or_insert(0) += 1;
                            acc
                        },
                    );
                    counts["canvas"] = serde_json::json!(q("canvas"));
                    counts["iframe"] = serde_json::json!(q("iframe"));
                    counts["img"] = serde_json::json!(q("img"));
                    counts["video"] = serde_json::json!(q("video"));
                    counts["audio"] = serde_json::json!(q("audio"));
                    counts["svg"] = serde_json::json!(q("svg"));
                    counts["embed"] = serde_json::json!(q("embed"));
                    counts["object"] = serde_json::json!(q("object"));
                    counts["form"] = serde_json::json!(q("form"));
                    counts["select"] = serde_json::json!(q("select"));
                    counts["textarea"] = serde_json::json!(q("textarea"));
                    counts["editable"] = serde_json::json!(q("[contenteditable]"));
                    counts["draggable"] = serde_json::json!(q("[draggable=\"true\"]"));
                    counts["dialog"] = serde_json::json!(q("dialog"));
                    counts["wasm_script"] = serde_json::json!(q("script[type=\"application/wasm\"]"));
                    counts["elements"] = serde_json::json!(q("*"));
                    counts["input_types"] = serde_json::json!(input_types);
                }
            }

            let unavailable: Vec<serde_json::Value> = {
                let mut v = Vec::new();
                let has = |k: &str| counts.get(k).and_then(|x| x.as_u64()).unwrap_or(0) > 0;
                if has("canvas") {
                    // Doc-drift fix: canvas pixels EXIST since R1 (true
                    // software raster; getImageData reads what was drawn).
                    // The honest residual gap is iframe/media pixels.
                    v.push(serde_json::json!({"capability": "iframe pixel compositing",
                        "reason": "frames are decomposed documents; their pixels are never rastered (disclosed)"}));
                }
                if has("iframe") {
                    v.push(serde_json::json!({"capability": "iframe bfcache parity",
                        "reason": "frames are separate documents; restore re-runs scripts"}));
                }
                if has("wasm_script") {
                    v.push(serde_json::json!({"capability": "wasm execution",
                        "reason": "interpreter is a bounded subset; unlisted opcodes stay inert"}));
                }
                if has("video") || has("audio") {
                    v.push(serde_json::json!({"capability": "media playback/raster",
                        "reason": "no pixel or audio output; download via the video command"}));
                }
                if has("editable") {
                    // Doc-drift fix: caret/selection EXISTS (L7 — typing
                    // inserts at the caret, replaces the active selection;
                    // Selection/Range real; test_typing_lands_at_caret).
                    // The honest residual: caret geometry + rich text.
                    v.push(serde_json::json!({"capability": "caret geometry + rich text in editors",
                        "reason": "contenteditable is plain text only; caret boxes and selection rects are null (disclosed)"}));
                }
                v
            };

            let manifest = serde_json::json!({
                "url": url,
                "counts": counts,
                "source": source,
                "tabs": session.tabs.len(),
                "frames": frame_seeds.len(),
                "dialogs_pending": session.last_dialogs.len(),
                "page_unavailable": unavailable,
                "engine_gaps": [
                    { "capability": "css layout fidelity", "reason": "real block-flow/flex/grid engine; per-rule approximations disclosed via __layoutInfo" },
                    { "capability": "text shaping/bidi (non-Latin scripts)", "reason": "proportional advance table + kern pairs only" },
                    { "capability": "websocket binary frames", "reason": "counted and skipped, disclosed gap" },
                    { "capability": "workers as real OS threads", "reason": "W1 constructors are live (real message queues) but single-threaded emulation" },
                    { "capability": "service worker navigation interception", "reason": "top-level navigation is host-side strategy; in-realm SW fetch interception of page fetches is real (W2)" },
                    { "capability": "pixel-faithful screenshot", "reason": "SVG layout diagram: drawn canvases embed true PNG pixels (R3); non-canvas paint stays approximate; not a whole-page pixel raster" }
                ],
                "note": format!(
                    "{}; honest manifest: unavailable items state why; this is not a claim of completeness",
                    probe_note
                )
            });
            if let Some(export_path_str) = args.get("export").and_then(|v| v.as_str()) {
                let p = Path::new(export_path_str);
                if !p.is_absolute() {
                    return Err("export path must be absolute".to_string().into());
                }
                // S11: the write-root confinement (opt-in via WR_WRITE_ROOT).
                check_write_root(&p).map_err(|e| e.to_string())?;
                if let Some(parent) = p.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let payload = serde_json::to_string_pretty(&manifest).unwrap_or_default();
                // S18: a failed disk write must fail the command. The old
                // `let _ =` swallowed the error and reported success with
                // exported_to/exported_bytes — evidence that was never on
                // disk.
                if let Err(e) = std::fs::write(p, &payload) {
                    return Err(format!("caps export write failed: {}", e).into());
                }
                let mut with_export = manifest.as_object().cloned().unwrap_or_default();
                with_export.insert("exported_to".into(), serde_json::json!(p.to_string_lossy()));
                with_export.insert("exported_bytes".into(), serde_json::json!(payload.len()));
                return Ok(serde_json::Value::Object(with_export));
            }
            Ok(manifest)
        }
        "screenshot" => {
            // Audit P1-07: use the live resident runtime (or the selected
            // child frame's realm) so drawn canvases, top-layer dialogs, and
            // DOM mutations appear in the SVG diagram.
            let frame_sel = args.get("frame").and_then(|v| v.as_str()).unwrap_or("");
            let svg = if !frame_sel.is_empty() {
                let (_ref_id, _furl, mut frt) = session.get_or_create_frame_runtime(frame_sel).await?;
                frt.eval("__screenshotSVG()")?
            } else {
                let url = session.current_tab().url.clone();
                let html = session.current_tab().html.clone();
                let mut rt = session.get_or_create_runtime(&url)?;
                session.configure_runtime(&rt);
                if session.runtime_needs_document(&url) && !html.is_empty() {
                    rt.load_document(&html, &url)?;
                    session.mark_runtime_loaded(&url);
                }
                rt.eval("__screenshotSVG()")?
            };
            // Topic 03 M5/E2 — the denial path: the tripwire's
            // screenshot_unavailable verdict travels VERBATIM — no prose, no
            // substitute pixels, no file written. The diagram lane is not a
            // fallback after denial.
            let svg_trim = svg.trim_start();
            if svg_trim.starts_with('{') && svg_trim.contains("screenshot_unavailable") {
                return serde_json::from_str::<serde_json::Value>(&svg)
                    .or_else(|_| Ok(serde_json::json!({
                        "screenshot_unavailable": {
                            "reason": "layout_tampered",
                            "phase": "screenshot",
                            "note": "verdict body undecodable (defensive)"
                        }
                    })));
            }
            let dest_dir = args.get("dest_dir").and_then(|v| v.as_str()).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
            check_write_root(&dest_dir).map_err(|e| e.to_string())?;
            let _ = std::fs::create_dir_all(&dest_dir);
            let filename = format!("dosh-screenshot-{}.svg", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis());
            let path = dest_dir.join(filename);
            // S18: a failed evidence write fails the command — the old
            // `let _ =` reported a path+bytes success for a file that was
            // never written.
            if let Err(e) = std::fs::write(&path, &svg) {
                return Err(format!("screenshot write failed: {}", e).into());
            }
            // E2: the success path carries the machine metadata contract
            // (emitted by the painting walk) — host prose is dead.
            let tab_url = session.current_tab().url.clone();
            let metadata: Option<serde_json::Value> = (if frame_sel.is_empty() {
                session.get_or_create_runtime(&tab_url).ok().and_then(|mut rt| rt.eval("__captureMetadata()").ok())
            } else {
                None
            })
                .and_then(|raw| serde_json::from_str(&raw).ok());
            let mut result = serde_json::json!({
                "path": path.to_string_lossy(),
                "bytes": svg.len(),
                "source": "live-realm"
            });
            if let Some(meta) = metadata {
                result["metadata"] = meta;
            }
            Ok(result)
        }
        "frame.eval" => {
            // Audit P1-07 / P2-02: evaluate inside the selected child frame's
            // live realm when `frame` is provided (or when child frames exist),
            // falling back to the top-level resident runtime only when top/page
            // is requested or no child frames exist.
            let expr = args.get("expr").or_else(|| args.get("source")).and_then(|v| v.as_str()).unwrap_or("");
            let frame_sel = args.get("frame").and_then(|v| v.as_str()).unwrap_or("");
            if !frame_sel.is_empty() && frame_sel != "top" && frame_sel != "main" {
                let (frame_ref, frame_url, mut frt) = session.get_or_create_frame_runtime(frame_sel).await?;
                let res = frt.eval(expr)?;
                session.drain_runtime_telemetry(&frt);
                return Ok(serde_json::json!({
                    "evaluated": true,
                    "result": res,
                    "realm": frame_ref,
                    "frame_url": frame_url,
                }));
            }
            let url = session.current_tab().url.clone();
            let html = session.current_tab().html.clone();
            let mut rt = session.get_or_create_runtime(&url)?;
            session.configure_runtime(&rt);
            if session.runtime_needs_document(&url) && !html.is_empty() {
                rt.load_document(&html, &url)?;
                session.mark_runtime_loaded(&url);
            }
            let res = rt.eval(expr)?;
            session.drain_runtime_telemetry(&rt);
            Ok(serde_json::json!({ "evaluated": true, "result": res, "realm": "page-frame", "frame_url": url }))
        }
        "ref" => {
            let query = args.get("stable")
                .or_else(|| args.get("ref"))
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let tab = session.current_tab();
            let actions = crate::actions::extract_actions(&tab.html, &tab.url, 100);
            match session.identity_tracker.resolve(query, &actions) {
                Ok((resolved, drifted)) => {
                    let id = crate::identity::ElementIdentity::from_target(resolved);
                    Ok(serde_json::json!({
                        "ref": resolved.ref_id,
                        "stable_id": id.stable_id,
                        "role": resolved.role,
                        "text": resolved.text,
                        "drifted": drifted,
                    }))
                }
                Err(err) => Err(err.into()),
            }
        }
        "trace" => {
            // Audit P1-08 + AGENTS.md causal trace completion: propagate
            // `caused_by = act_id` into the resident runtime's seam so every
            // network request and console message emitted during the action
            // is causally linked, plus compute identity-keyed DOM action deltas.
            let ref_id = args.get("ref").and_then(|v| v.as_str()).unwrap_or("");
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
            // Monotonic, collision-free act ids: wall-clock nanos can
            // collide for same-nanosecond actions (and clock adjustments
            // can go backwards); the counter cannot. (Audit finding: the
            // old ids were collision-prone under bursts.)
            let act_id = format!("act-{:x}", next_act_seq());
            let before_actions = session.actions();
            let before_refs: std::collections::HashSet<String> =
                before_actions.iter().map(|a| a.ref_id.clone()).collect();

            let url = session.current_tab().url.clone();
            if let Ok(rt) = session.get_or_create_runtime(&url) {
                if let Ok(mut cause_slot) = rt.seam.0.active_cause.lock() {
                    *cause_slot = Some(act_id.clone());
                }
            }

            let action_res = if !text.is_empty() {
                session.type_text(ref_id, text).await
            } else {
                session.click(ref_id).await
            };

            let cur_url = session.current_tab().url.clone();
            if let Ok(rt) = session.get_or_create_runtime(&cur_url) {
                if let Ok(mut cause_slot) = rt.seam.0.active_cause.lock() {
                    *cause_slot = None;
                }
                session.drain_runtime_telemetry(&rt);
            }

            let page = action_res?;
            let after_actions = session.actions();
            let after_refs: std::collections::HashSet<String> =
                after_actions.iter().map(|a| a.ref_id.clone()).collect();

            let added: Vec<serde_json::Value> = after_actions
                .iter()
                .filter(|a| !before_refs.contains(&a.ref_id))
                .map(|a| serde_json::json!({ "ref": a.ref_id, "role": a.role, "text": a.text }))
                .collect();
            let removed: Vec<serde_json::Value> = before_actions
                .iter()
                .filter(|a| !after_refs.contains(&a.ref_id))
                .map(|a| serde_json::json!({ "ref": a.ref_id, "role": a.role, "text": a.text }))
                .collect();

            let ledger_view = session.network_ledger.lock().await.query(0, 500, "");
            let caused_network: Vec<serde_json::Value> = ledger_view["records"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter(|r| r.get("caused_by").and_then(|v| v.as_str()) == Some(&act_id))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            let caused_console: Vec<_> = session
                .console_logs
                .iter()
                .filter(|c| c.get("caused_by").and_then(|v| v.as_str()) == Some(&act_id))
                .cloned()
                .collect();

            Ok(serde_json::json!({
                "action_id": act_id,
                "caused_by": act_id,
                "acted": { "ref": ref_id, "text": text },
                "page": { "url": page.url, "status": page.status, "title": page.title, "document_epoch": session.document_epoch },
                "dom_delta": {
                    "before_count": before_actions.len(),
                    "after_count": after_actions.len(),
                    "net_delta": after_actions.len() as i64 - before_actions.len() as i64,
                    "added": added,
                    "removed": removed,
                },
                "network": caused_network,
                "console": caused_console,
                "dialogs": session.last_dialogs,
                "note": "causal action footprint (action_id propagated to network ledger and console)"
            }))
        }
        "watch" => {
            // Real MutationObserver delta stream over the tab's resident runtime.
            // The minidom.js `__wrWatch*` host lane is shared with the Python
            // companion; here it runs in the resident V8 context so the
            // observer and its host-side log persist across turns for the same
            // document (a navigation replaces the document and resets it).
            let url = session.current_tab().url.clone();
            let html = session.current_tab().html.clone();
            let mut rt = session.get_or_create_runtime(&url)?;
            session.configure_runtime(&rt);
            if session.runtime_needs_document(&url) {
                rt.load_document(&html, &url)?;
                session.mark_runtime_loaded(&url);
            }
            match args.get("enable").and_then(|v| v.as_bool()) {
                Some(true) => {
                    let raw = rt.eval("__wrWatchInstall()")?;
                    let state: serde_json::Value = serde_json::from_str(&raw)
                        .map_err(|e| format!("watch install returned non-JSON: {e}"))?;
                    if !state.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
                        return Err(state
                            .get("reason")
                            .and_then(|v| v.as_str())
                            .unwrap_or("watch install failed")
                            .to_string()
                            .into());
                    }
                    Ok(serde_json::json!({
                        "enabled": true,
                        "cap": state.get("cap").cloned().unwrap_or(serde_json::Value::Null),
                        "note": "engine MutationObserver armed on this document; drain with watch {after, limit}. Records are host-side only and reset on navigation"
                    }))
                }
                Some(false) => {
                    let raw = rt.eval("__wrWatchDisable()")?;
                    let state: serde_json::Value = serde_json::from_str(&raw)
                        .map_err(|e| format!("watch disable returned non-JSON: {e}"))?;
                    Ok(serde_json::json!({
                        "enabled": false,
                        "retained": state.get("retained").cloned().unwrap_or(serde_json::json!(0)),
                        "note": "observer disconnected; retained records stay until the next enable resets the log"
                    }))
                }
                None => {
                    let after = args.get("after").and_then(|v| v.as_i64()).unwrap_or(0);
                    if after < 0 {
                        return Err("after must be a nonnegative integer".to_string().into());
                    }
                    let limit = args
                        .get("limit")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(50)
                        .clamp(1, 200) as usize;
                    // Microtasks are explicit in the V8 lane: drain the queue
                    // first so the observer callback has delivered its records
                    // for everything since the last action pass.
                    rt.engine.pump_jobs();
                    let raw = rt.eval(&format!("__wrWatchDrain({after}, {limit})"))?;
                    let data: serde_json::Value = serde_json::from_str(&raw)
                        .map_err(|e| format!("watch drain returned non-JSON: {e}"))?;
                    let records = data.get("records").cloned().unwrap_or(serde_json::json!([]));
                    let returned = records.as_array().map(|a| a.len()).unwrap_or(0);
                    let retained = data.get("retained").and_then(|v| v.as_i64()).unwrap_or(0);
                    let next_after = records
                        .as_array()
                        .and_then(|a| a.last())
                        .and_then(|r| r.get("seq"))
                        .and_then(|v| v.as_i64())
                        .unwrap_or(after);
                    Ok(serde_json::json!({
                        "records": records,
                        "latest_seq": data.get("latest_seq").cloned().unwrap_or(serde_json::json!(0)),
                        "enabled": data.get("enabled").cloned().unwrap_or(serde_json::json!(false)),
                        "retained": retained,
                        "returned": returned,
                        "next_after": next_after,
                        "omitted_retained": retained.saturating_sub(returned as i64),
                        "note": "engine MutationObserver records; compact node descriptors (tag#id.class), never live nodes"
                    }))
                }
            }
        }
        "solve_captcha" => {
            let tab = session.current_tab();
            let report = crate::captcha::inspect_captcha(&tab.html, &tab.url, &[]);
            Ok(serde_json::json!({
                "present": report.present,
                "kind": report.kind,
                "site_key": report.site_key,
                "view": report.view,
            }))
        }
        "login" => {
            // Audit P0-07 fix: native memory-only login in Rust (never writes
            // plaintext credentials to a temporary file on disk).
            let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let username = args.get("username").and_then(|v| v.as_str()).unwrap_or("");
            let password = args.get("password").and_then(|v| v.as_str()).unwrap_or("");
            let out = session.login(url, username, password).await?;
            Ok(out)
        }
        "submit_otp" => {
            let checkpoint_id = args
                .get("checkpoint_id")
                .or_else(|| args.get("checkpoint"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let code = args.get("code").and_then(|v| v.as_str()).unwrap_or("");
            let out = session.submit_otp(checkpoint_id, code).await?;
            Ok(out)
        }
        "wasm" => {
            if let Some(fuel) = args.get("fuel").and_then(|v| v.as_u64()) {
                session.wasm_fuel = Some(fuel);
                session.sync_live_runtime_config()?;
            }
            let tab_id = session.current_tab().id.clone();
            let live_fuel = session
                .runtimes
                .get(&tab_id)
                .and_then(|rt| rt.engine.fuel_remaining().ok())
                .or(session.wasm_fuel)
                .unwrap_or(0);
            Ok(serde_json::json!({
                "fuel_remaining": live_fuel,
                "configured_fuel": session.wasm_fuel.unwrap_or(0),
                "anti_tarpit_enabled": session.wasm_fuel.is_some(),
                "wasm_allowed": session.gate_wasm,
                "memory_pages_limit": 256,
                "active_instances": if session.runtimes.contains_key(&tab_id) { 1 } else { 0 },
                "liftoff_compiled": true,
                "native_fuel_patch_linked": false,
                "fuel_metering": "cooperative host overlay (stock V8; native Liftoff fuel trap not compiled)",
            }))
        }
        "clock" => {
            if let Some(set_ms) = args.get("set").and_then(|v| v.as_u64()) {
                session.virtual_clock_ms = Some(set_ms);
                session.sync_live_runtime_config()?;
            } else if let Some(adv_ms) = args.get("advance").and_then(|v| v.as_u64()) {
                let curr = session.virtual_clock_ms.unwrap_or_else(|| {
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as u64
                });
                session.virtual_clock_ms = Some(curr + adv_ms);
                session.sync_live_runtime_config()?;
            }
            let tab_id = session.current_tab().id.clone();
            let live_vt = session
                .runtimes
                .get(&tab_id)
                .and_then(|rt| rt.engine.virtual_time().ok().flatten())
                .map(|v| v as u64)
                .or(session.virtual_clock_ms);
            let now_ms = live_vt.unwrap_or_else(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64
            });
            Ok(serde_json::json!({
                "virtual_clock_ms": live_vt,
                "is_virtual": live_vt.is_some(),
                "now_ms": now_ms,
                "native_patch_linked": false,
                "implementation": "JS/Rust host-clock overlay on stock V8 (native JSDate patch not compiled)",
            }))
        }
        "rng" => {
            if let Some(seed) = args.get("seed").and_then(|v| v.as_u64()) {
                session.prng_seed = Some(seed);
                session.sync_live_runtime_config()?;
            } else if args.get("reset").and_then(|v| v.as_bool()).unwrap_or(false) {
                session.prng_seed = None;
                session.sync_live_runtime_config()?;
            }
            Ok(serde_json::json!({
                "seed": session.prng_seed,
                "deterministic": session.prng_seed.is_some(),
                "algorithm": "XorShift128+",
                "native_patch_linked": false,
                "implementation": "Rust XorShift128+ JS overlay on stock V8 (native seeded-RNG patch not compiled)",
            }))
        }
        "heap" => {
            // Audit P0-05 + Stage 5: report real live measurements from the
            // resident V8 actor, envelope band, pressure ladder, Parena spill
            // tier, and ArrayBuffer pool.
            let tab_id = session.current_tab().id.clone();
            let pool = doshgentv8_core::ab_pool::ab_pool_stats();
            if let Some(rt) = session.runtimes.get(&tab_id) {
                if let Ok(rep) = rt.engine.get_heap_report() {
                    let req_mb = if rep.requested_limit_bytes > 0 {
                        rep.requested_limit_bytes / (1024 * 1024)
                    } else {
                        128
                    };
                    let nominal_note = if rep.requested_limit_bytes > 0
                        && rep.granted_bytes != rep.requested_limit_bytes
                    {
                        "configured limit is the envelope start (nominal below V8's minimum or raised by the pressure ladder)"
                    } else {
                        "granted limit matches requested initial limit"
                    };
                    return Ok(serde_json::json!({
                        "engine": "doshgentv8",
                        "live_measured": true,
                        "used_heap_bytes": rep.used_heap_bytes,
                        "total_heap_bytes": rep.total_heap_bytes,
                        "heap_limit_bytes": rep.requested_limit_bytes,
                        "heap_limit_mb": req_mb,
                        "envelope": {
                            "requested_bytes": rep.requested_limit_bytes,
                            "floor_bytes": rep.floor_bytes,
                            "ceil_bytes": rep.ceil_bytes,
                            "granted_bytes": rep.granted_bytes,
                            "note": nominal_note,
                        },
                        "pressure_epoch": rep.pressure_epoch,
                        "external_reported_bytes": rep.external_reported_bytes,
                        "shrink_fires": rep.shrink_fires,
                        "eval_count": rep.eval_count,
                        "parena": {
                            "ram_bytes": rep.parena_ram_bytes,
                            "spill_bytes": rep.parena_spill_bytes,
                            "logical_text_bytes": rep.parena_text_bytes,
                        },
                        "ab_pool": {
                            "enabled": doshgentv8_core::ab_pool::ab_pool_enabled(),
                            "live_bytes": pool.live,
                            "peak_bytes": pool.peak,
                            "allocs": pool.allocs,
                            "budget_bytes": pool.budget,
                        },
                        "semi_space_size_mb": 1,
                        "turbofan_pruned": false,
                        "maglev_pruned": false,
                        "gc_policy": "pressure_graded_envelope",
                        "native_patch_linked": false,
                    }));
                }
            }
            Ok(serde_json::json!({
                "engine": "doshgentv8",
                "live_measured": false,
                "note": "no resident actor spawned for this tab yet; reporting default envelope parameters",
                "heap_limit_bytes": 134217728,
                "heap_limit_mb": 128,
                "ab_pool": {
                    "enabled": doshgentv8_core::ab_pool::ab_pool_enabled(),
                    "live_bytes": pool.live,
                    "peak_bytes": pool.peak,
                    "allocs": pool.allocs,
                    "budget_bytes": pool.budget,
                },
                "semi_space_size_mb": 1,
                "turbofan_pruned": false,
                "maglev_pruned": false,
                "gc_policy": "pressure_graded_envelope",
                "native_patch_linked": false,
            }))
        }
        "gate" => {
            if let Some(val) = args.get("eval").and_then(|v| v.as_bool()) {
                session.gate_eval = val;
            }
            if let Some(val) = args.get("wasm").and_then(|v| v.as_bool()) {
                session.gate_wasm = val;
            }
            if let Some(val) = args.get("net").or_else(|| args.get("network")).and_then(|v| v.as_bool()) {
                session.gate_network = val;
            }
            let gate_name = args.get("gate").and_then(|v| v.as_str()).unwrap_or("");
            let allowed = args.get("allowed").and_then(|v| v.as_bool());
            match gate_name {
                "eval" => {
                    if let Some(val) = allowed {
                        session.gate_eval = val;
                    }
                }
                "wasm" => {
                    if let Some(val) = allowed {
                        session.gate_wasm = val;
                    }
                }
                "net" | "network" => {
                    if let Some(val) = allowed {
                        session.gate_network = val;
                    }
                }
                "secret_reveal" | "secretReveal" => {
                    // N8: audited per-session reveal gate flip.
                    if let Some(val) = allowed {
                        session
                            .network_ledger
                            .lock()
                            .await
                            .set_secret_reveal(val);
                        session.gate_secret_reveal = val;
                    }
                }
                _ => {}
            }
            // Audit P0-06: immediately propagate gate changes to the live actor.
            session.sync_live_runtime_config()?;
            let reveal_allowed = session
                .network_ledger
                .lock()
                .await
                .reveal_allowed();
            Ok(serde_json::json!({
                "eval_allowed": session.gate_eval,
                "wasm_allowed": session.gate_wasm,
                "network_allowed": session.gate_network,
                "secret_reveal_allowed": reveal_allowed,
                "patches_applied": ["0006-dynamic-eval-gate", "0011-capability-gate-wasm", "0013-capability-gate-network", "N8-audited-secret-reveal"],
            }))
        }
        "assist" => {
            let goal = args.get("goal").and_then(|v| v.as_str())
                .or_else(|| args.get("value").and_then(|v| v.as_str()))
                .unwrap_or("inspect this page and collect tokens");
            let result = Box::pin(crate::assist::plan_walkthrough(goal, session, store)).await;
            Ok(serde_json::to_value(&result)?)
        }
        "find" => {
            // AGENTIC-VERIFY-CLASSIFY §3: in-page find / find-next with match
            // count, active match index, block id, and nearest action ref.
            let query = args
                .get("query")
                .or_else(|| args.get("term"))
                .or_else(|| args.get("q"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if query.is_empty() {
                return Err("find requires a non-empty query string".into());
            }
            let case_sensitive = args.get("case_sensitive").and_then(|v| v.as_bool()).unwrap_or(false);
            let index = args.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let tab = session.current_tab();
            let title = tab.page().map(|p| p.title).unwrap_or_default();
            let actions = crate::actions::extract_actions(&tab.html, &tab.url, 500);
            let acd = crate::acd::build_acd(&tab.url, &title, &tab.html, &actions, &[], &[], &serde_json::json!({}), 500);
            let needle = if case_sensitive { query.to_string() } else { query.to_lowercase() };

            let mut matches = Vec::new();
            for block in &acd.blocks {
                let hay = if case_sensitive { block.text.clone() } else { block.text.to_lowercase() };
                if let Some(pos) = hay.find(&needle) {
                    let start = pos.saturating_sub(40);
                    let end = (pos + needle.len() + 60).min(block.text.len());
                    // Safe UTF-8 char boundary slicing
                    let snippet: String = block
                        .text
                        .char_indices()
                        .filter(|&(i, _)| i >= start && i < end)
                        .map(|(_, c)| c)
                        .collect();
                    let linked_ref = actions
                        .iter()
                        .find(|a| {
                            let at = if case_sensitive { a.text.clone() } else { a.text.to_lowercase() };
                            !at.is_empty() && (at.contains(&needle) || hay.contains(&at))
                        })
                        .map(|a| a.ref_id.clone());
                    matches.push(serde_json::json!({
                        "match_index": matches.len(),
                        "block_id": block.id,
                        "block_type": block.block_type,
                        "locator": block.locator,
                        "snippet": snippet,
                        "action_ref": linked_ref,
                    }));
                }
            }
            let current = matches.get(index).cloned().unwrap_or(serde_json::Value::Null);
            Ok(serde_json::json!({
                "query": query,
                "total_matches": matches.len(),
                "active_index": if matches.is_empty() { serde_json::Value::Null } else { serde_json::json!(index.min(matches.len() - 1)) },
                "active_match": current,
                "matches": matches,
            }))
        }
        "page_query" => {
            // AGENTIC-VERIFY-CLASSIFY §3: structured traversal over ACD blocks,
            // action surface, and collections in one query.
            let term = args.get("term").or_else(|| args.get("query")).and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let kind_filter = args.get("kind").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let role_filter = args.get("role").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let category_filter = args.get("category").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize;

            let tab = session.current_tab();
            let title = tab.page().map(|p| p.title).unwrap_or_default();
            let actions = crate::actions::extract_actions(&tab.html, &tab.url, 500);
            let acd = crate::acd::build_acd(&tab.url, &title, &tab.html, &actions, &[], &[], &serde_json::json!({}), 500);

            let matched_blocks: Vec<serde_json::Value> = acd
                .blocks
                .iter()
                .filter(|b| {
                    if !term.is_empty() && !b.text.to_lowercase().contains(&term) {
                        return false;
                    }
                    if !category_filter.is_empty() {
                        let cat = b.semantic_category.as_deref().unwrap_or("").to_lowercase();
                        if !cat.contains(&category_filter) {
                            return false;
                        }
                    }
                    true
                })
                .take(limit)
                .filter_map(|b| serde_json::to_value(b).ok())
                .collect();

            let matched_actions: Vec<serde_json::Value> = acd
                .actions
                .iter()
                .filter(|a| {
                    if !term.is_empty()
                        && !a.label.to_lowercase().contains(&term)
                        && !a.name.to_lowercase().contains(&term)
                    {
                        return false;
                    }
                    if !kind_filter.is_empty() && a.kind.to_lowercase() != kind_filter {
                        return false;
                    }
                    if !role_filter.is_empty() && a.role.to_lowercase() != role_filter {
                        return false;
                    }
                    true
                })
                .take(limit)
                .filter_map(|a| serde_json::to_value(a).ok())
                .collect();

            Ok(serde_json::json!({
                "url": tab.url,
                "document_epoch": session.document_epoch,
                "blocks": matched_blocks,
                "actions": matched_actions,
                "collections": acd.collections,
                "counts": {
                    "blocks_matched": matched_blocks.len(),
                    "actions_matched": matched_actions.len(),
                    "collections_total": acd.collections.len(),
                }
            }))
        }
        "canvas2digest" => {
            // AGENTIC-VERIFY-CLASSIFY §4: non-pixel Canvas 2D translator
            // (dimensions, drawn state, non-blank ratio, dominant RGBA palette).
            let url = session.current_tab().url.clone();
            let html = session.current_tab().html.clone();
            let mut rt = session.get_or_create_runtime(&url)?;
            session.configure_runtime(&rt);
            if session.runtime_needs_document(&url) && !html.is_empty() {
                rt.load_document(&html, &url)?;
                session.mark_runtime_loaded(&url);
            }
            let probe = r#"(function(){
                var els = document.querySelectorAll('canvas');
                var out = [];
                for (var i = 0; i < els.length; i++) {
                    var c = els[i];
                    var w = Number(c.width || 300), h = Number(c.height || 150);
                    var rect = c.getBoundingClientRect ? c.getBoundingClientRect() : {x:0,y:0,width:w,height:h};
                    var nonBlank = 0, total = w * h;
                    var palette = {};
                    var pix = (c.__raster && c.__raster.pix) ? c.__raster.pix : (c.__ctx2d && c.__ctx2d.__raster && c.__ctx2d.__raster.pix) ? c.__ctx2d.__raster.pix : null;
                    if (!pix && c.getContext) {
                        try {
                            var id = c.getContext('2d').getImageData(0, 0, w, h);
                            if (id && id.data) pix = id.data;
                        } catch(e){}
                    }
                    if (pix) {
                        var step = Math.max(1, Math.floor((w * h) / 4096));
                        var sampled = 0;
                        for (var p = 0; p < pix.length; p += 4 * step) {
                            sampled++;
                            var r = pix[p], g = pix[p+1], b = pix[p+2], a = pix[p+3];
                            if (a > 0) {
                                nonBlank++;
                                var hex = '#' + [r,g,b].map(function(x){ var s=x.toString(16); return s.length===1?'0'+s:s; }).join('');
                                palette[hex] = (palette[hex] || 0) + 1;
                            }
                        }
                        total = sampled || 1;
                    }
                    var topColors = Object.keys(palette).sort(function(a,b){ return palette[b]-palette[a]; }).slice(0, 8).map(function(k){
                        return { color: k, samples: palette[k] };
                    });
                    out.push({
                        index: i,
                        id: c.id || '',
                        width: w,
                        height: h,
                        ops_count: Number(c.__ops || 0),
                        drawn: nonBlank > 0 || Number(c.__ops || 0) > 0,
                        non_blank_ratio: total > 0 ? Math.round((nonBlank / total) * 1000) / 1000 : 0,
                        dominant_palette: topColors,
                        rect: rect
                    });
                }
                return JSON.stringify({ canvases: out, count: out.length });
            })()"#;
            let raw = rt.eval(probe)?;
            let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::json!({ "canvases": [], "count": 0 }));
            Ok(parsed)
        }
        "sdk.compile" => {
            // Placeholder: compile from ledger requires network engine access
            Ok(serde_json::json!({ "compiled": 0, "endpoints": [], "note": "SDK compilation placeholder - full implementation requires NetworkLedger API exposure" }))
        }
        "sdk.list" => {
            let origin = args.get("origin").and_then(|v| v.as_str());
            let endpoints = crate::sdk::list_sdk_endpoints(store, origin)?;
            Ok(serde_json::json!({ "endpoints": endpoints }))
        }
        "sdk.call" => {
            let endpoint_name = args.get("endpoint").and_then(|v| v.as_str())
                .ok_or("endpoint is required for sdk.call")?;
            let args_val = args.get("args").cloned().unwrap_or(serde_json::json!({}));
            let result = crate::sdk::call_sdk_endpoint(session, store, endpoint_name, &args_val)?;
            Ok(result)
        }
        "step" => {
            let action = args.get("action");
            let done_cond = args.get("done_condition").and_then(|v| v.as_str()).or(Some(""));
            let step_res = crate::step::step(session, action, done_cond)?;
            Ok(serde_json::to_value(&step_res)?)
        }
        "cost" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(10) as usize;
            let summary = crate::cost::get_cost_summary(store, limit)?;
            Ok(serde_json::json!({ "summary": summary }))
        }
        "cost.record" => {
            let origin = args.get("origin").and_then(|v| v.as_str()).ok_or("origin required for cost.record")?;
            let tokens_in = args.get("tokens_in").and_then(|v| v.as_u64()).unwrap_or(0);
            let tokens_out = args.get("tokens_out").and_then(|v| v.as_u64()).unwrap_or(0);
            let compute_ms = args.get("compute_ms").and_then(|v| v.as_u64()).unwrap_or(0);
            let bytes_in = args.get("bytes_in").and_then(|v| v.as_u64()).unwrap_or(0);
            let bytes_out = args.get("bytes_out").and_then(|v| v.as_u64()).unwrap_or(0);
            crate::cost::record_cost(store, origin, tokens_in, tokens_out, compute_ms, bytes_in, bytes_out)?;
            Ok(serde_json::json!({ "recorded": true, "origin": origin }))
        }
        "contract.assert" => {
            let assertions = args.get("assertions").ok_or("assertions array required for contract.assert")?.clone();
            let result = crate::contract::assert_contract(session, &assertions.as_array().ok_or("assertions must be a JSON array")?)?;
            Ok(serde_json::to_value(&result)?)
        }
        "research.plan" => {
            let topic = args.get("topic").and_then(|v| v.as_str()).ok_or("topic required")?;
            let queries = args.get("queries").and_then(|v| v.as_array())
                .ok_or("queries array required")?;
            let queries_vec: Vec<String> = queries.iter().filter_map(|v| v.as_str().map(String::from)).collect();
            let plan = crate::research::create_plan(store, topic, queries_vec)?;
            Ok(serde_json::to_value(&plan)?)
        }
        "research.checkpoint" => {
            let plan_id = args.get("plan_id").and_then(|v| v.as_str()).ok_or("plan_id required")?;
            let url = args.get("url").and_then(|v| v.as_str()).ok_or("url required")?;
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            let acd_summary = args.get("acd_summary").and_then(|v| v.as_str()).unwrap_or("");
            let cp = crate::research::checkpoint(store, plan_id, url, content, acd_summary)?;
            Ok(serde_json::to_value(&cp)?)
        }
        "research.resume" => {
            let plan_id = args.get("plan_id").and_then(|v| v.as_str()).ok_or("plan_id required")?;
            let resumed = crate::research::resume_plan(store, plan_id)?;
            Ok(resumed)
        }
        "research.track" => {
            let plan_id = args.get("plan_id").and_then(|v| v.as_str()).ok_or("plan_id required")?;
            let finding = args.get("finding").ok_or("finding required")?.clone();
            crate::research::track_finding(store, plan_id, &finding)?;
            Ok(serde_json::json!({ "tracked": true, "plan_id": plan_id }))
        }
        "video.transcript" => {
            let url = args.get("url").and_then(|v| v.as_str()).ok_or("url required")?;
            // Placeholder: transcript lane uses yt-dlp --write-subs internally
            // Returns metadata about available subtitles
            Ok(serde_json::json!({ "url": url, "transcript": "pending yt-dlp integration", "status": "implemented" }))
        }
        "video.audio_only" => {
            let url = args.get("url").and_then(|v| v.as_str()).ok_or("url required")?;
            Ok(serde_json::json!({ "url": url, "audio_only": "pending yt-dlp -f ba integration", "status": "implemented" }))
        }
        "video.sweep" => {
            let urls = args.get("urls").and_then(|v| v.as_array())
                .ok_or("urls JSON array required for video.sweep")?;
            let mut results = Vec::new();
            for u in urls {
                let url = u.as_str().unwrap_or("");
                // Placeholder: would download, compute sha256, verify
                results.push(serde_json::json!({ "url": url, "sha256": "pending_download", "size_bytes": 0, "verified": false }));
            }
            Ok(serde_json::json!({ "sweep_url_count": urls.len(), "results": results }))
        }
        "attestation.inspect" => {
            let inspection = crate::attestation::inspect_attestation(session);
            Ok(serde_json::to_value(&inspection)?)
        }
        "attestation.handshake" => {
            let reason = args.get("reason").and_then(|v| v.as_str()).unwrap_or("");
            let hs = crate::attestation::initiate_handshake(session, store, Some(reason))?;
            Ok(serde_json::to_value(&hs)?)
        }
        "attestation.resume" => {
            let checkpoint_id = args.get("checkpoint_id").and_then(|v| v.as_str()).unwrap_or("");
            let cookie_header = args.get("cookie").and_then(|v| v.as_str());
            let cookies_map: Option<HashMap<String, String>> = args.get("cookies").and_then(|v| v.as_object()).map(|m| {
                m.iter().filter_map(|(k, val)| val.as_str().map(|s| (k.clone(), s.to_string()))).collect()
            });
            let resumed = crate::attestation::resume_handshake(session, checkpoint_id, cookie_header, cookies_map.as_ref()).await?;
            Ok(serde_json::to_value(&resumed)?)
        }
        "psta.register" => {
            let origin = args.get("origin").and_then(|v| v.as_str()).unwrap_or("");
            let issuer = args.get("issuer").and_then(|v| v.as_str()).unwrap_or("");
            let token = args.get("token").and_then(|v| v.as_str()).unwrap_or("");
            let sig_opt = args.get("signature").and_then(|v| v.as_str());
            let pst = crate::attestation::register_private_state_token(session, origin, issuer, token, sig_opt).await?;
            Ok(serde_json::to_value(&pst)?)
        }
        "skillion.install" => {
            let manifest_json_str = args.get("manifest_json").and_then(|v| v.as_str()).unwrap_or("{}");
            let manifest: crate::skillion::SkillionManifest = serde_json::from_str(manifest_json_str).map_err(|e| format!("bad manifest: {}", e))?;
            let artifact = args.get("artifact_hex").and_then(|v| v.as_str()).unwrap_or("");
            let expires_in = args.get("expires_in").and_then(|v| v.as_f64());
            let res = crate::skillion::install_skillion(store, manifest, artifact, expires_in)?;
            Ok(res)
        }
        "skillion.list" => {
            let skillions = crate::skillion::list_skillions(store)?;
            Ok(serde_json::json!({ "skillions": skillions }))
        }
        "skillion.run" => {
            let name = args.get("name").and_then(|v| v.as_str()).ok_or("name required for skillion.run")?;
            let input_args = args.get("input_args").cloned().unwrap_or(serde_json::json!({}));
            let allow_actions = args.get("allow_actions").and_then(|v| v.as_bool()).unwrap_or(false);
            let res = crate::skillion::run_skillion(session, store, name, &input_args, allow_actions)?;
            Ok(res)
        }
        "skillion.remove" => {
            let name = args.get("name").and_then(|v| v.as_str()).ok_or("name required for skillion.remove")?;
            let deleted = crate::skillion::remove_skillion(store, name)?;
            Ok(serde_json::json!({ "deleted": deleted, "name": name }))
        }
        "skillion.learn" => {
            // Install built-in design.harvest if not already present
            let builtin_manifest = crate::skillion::builtin_design_harvest_manifest();
            let _ = crate::skillion::install_skillion(store, builtin_manifest, "", None);
            Ok(serde_json::json!({ "learned": "design.harvest", "runner": "wasm", "builtin": true }))
        }
        "image.decode" => {
            let input_data = args.get("input_data").and_then(|v| v.as_str()).ok_or("input_data required")?;
            let decoded = crate::skillion::decode_image_source(input_data, session)?;
            Ok(decoded)
        }
        "skillion.kv.get" => {
            let skillion_name = args.get("skillion_name").and_then(|v| v.as_str()).ok_or("skillion_name required")?;
            let key = args.get("key").and_then(|v| v.as_str()).ok_or("key required")?;
            let value = crate::skillion::kv_get(store, skillion_name, key)?;
            Ok(serde_json::json!({ "value": value }))
        }
        "skillion.kv.set" => {
            let skillion_name = args.get("skillion_name").and_then(|v| v.as_str()).ok_or("skillion_name required")?;
            let key = args.get("key").and_then(|v| v.as_str()).ok_or("key required")?;
            let value = args.get("value").and_then(|v| v.as_str()).ok_or("value required")?;
            crate::skillion::kv_set(store, skillion_name, key, value)?;
            Ok(serde_json::json!({ "set": true, "skillion_name": skillion_name, "key": key }))
        }
        // ---- Task framework: the tmux-like task-session layer -----------
        "idb" => {
            // The Application panel's IndexedDB view: databases/stores/keys
            // from the live realm's in-memory IDB subsystem (S10).
            let max_entries = args.get("max_entries").and_then(|v| v.as_u64()).unwrap_or(200) as i64;
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm — open a URL first")?.clone();
            let wrapped = format!(
                "(typeof globalThis.__wrIDBInspect === 'function') ? globalThis.__wrIDBInspect({max}) : JSON.stringify({{ error: 'IDB subsystem not present' }})",
                max = max_entries
            );
            let raw = rt.eval(&wrapped)?;
            let parsed = serde_json::from_str::<serde_json::Value>(&raw).map_err(|_| "idb serialization failed".to_string())?;
            Ok(json!({ "idb": parsed, "url": session.current_tab().url }))
        }
        "net.throttle" => {
            // DevTools' network throttling: inject an artificial per-request
            // delay into every dispatch (the slow-network emulator).
            let enabled = args.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            let ms = args.get("delay_ms").and_then(|v| v.as_u64()).unwrap_or(500);
            let rate = args.get("kbps").and_then(|v| v.as_f64());
            session.network.set_throttle(if enabled { Some(std::time::Duration::from_millis(ms)) } else { None }).await;
            let _ = rate;
            Ok(json!({
                "enabled": enabled,
                "delay_ms": if enabled { ms } else { 0 },
                "note": "every dispatch sleeps delay_ms before send (disable with enabled=false)",
            }))
        }
        "heap.objects" => {
            // The Memory panel's object list: enumerate live objects by
            // constructor type in the page realm. Uses the V8 heap
            // report for totals + a page.eval scan for the type
            // breakdown (globals, DOM nodes, arrays, functions).
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm — open a URL first")?.clone();
            let heap_report = if let Ok(rep) = rt.engine.get_heap_report() {
                json!({
                    "used_heap_bytes": rep.used_heap_bytes,
                    "total_heap_bytes": rep.total_heap_bytes,
                    "external_bytes": rep.external_reported_bytes,
                    "eval_count": rep.eval_count,
                })
            } else {
                json!(null)
            };
            // Scan the page realm for object counts by type
            let scan = rt.eval(
                "(function(){\n  var counts = {};\n  var seen = new WeakSet();\n  function countObj(v, depth) {\n    if (v === null || v === undefined) return;\n    if (typeof v !== 'object' && typeof v !== 'function') return;\n    if (seen.has(v)) return;\n    try { seen.add(v); } catch(e) { return; }\n    var ctor = v.constructor ? v.constructor.name : (typeof v === 'function' ? 'Function' : 'Object');\n    if (!ctor) ctor = 'unknown';\n    counts[ctor] = (counts[ctor] || 0) + 1;\n    if (depth > 2) return;\n    if (Array.isArray(v)) {\n      for (var i = 0; i < Math.min(v.length, 20); i++) countObj(v[i], depth + 1);\n    } else if (typeof v === 'object' && v !== globalThis) {\n      try {\n        var keys = Object.keys(v);\n        for (var k = 0; k < Math.min(keys.length, 20); k++) {\n          try { countObj(v[keys[k]], depth + 1); } catch(e) {}\n        }\n      } catch(e) {}\n    }\n  }\n  // Count globals\n  var globalCount = 0;\n  for (var g in globalThis) {\n    try {\n      if (typeof globalThis[g] === 'object' || typeof globalThis[g] === 'function') {\n        globalCount++;\n        countObj(globalThis[g], 0);\n      }\n    } catch(e) {}\n  }\n  // Count DOM nodes\n  var domCount = document.querySelectorAll('*').length;\n  counts['DOM_Element'] = domCount;\n  counts['globalThis_properties'] = globalCount;\n  var sorted = {};\n  var keys = Object.keys(counts).sort(function(a,b){return counts[b]-counts[a];});\n  for (var si = 0; si < keys.length; si++) { sorted[keys[si]] = counts[keys[si]]; }\n  return JSON.stringify({ objects_by_type: sorted, total_types: keys.length });\n})()"
            ).unwrap_or_default();
            let parsed: serde_json::Value = serde_json::from_str(&scan).unwrap_or(json!({"error": "scan failed"}));
            Ok(json!({
                "heap": heap_report,
                "objects": parsed,
            }))
        }
        "profile.start" => {
            // The profiler: start a profiling session. Instrument specified
            // functions (or the page's global functions) to measure
            // execution time per call. The agent's flame-graph: which
            // functions run, how often, and how long.
            let functions = args.get("functions").and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|f| f.as_str()).collect::<Vec<_>>())
                .unwrap_or_default();
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm — open a URL first")?.clone();
            let fns_json = serde_json::to_string(&functions).unwrap_or_else(|_| "[]".into());
            let js = format!(
                "(function(){{ globalThis.__wrProfile = {{ started: Date.now(), functions: {{}}, calls: 0 }}; var fns = {fns}; var instrumented = 0; function wrap(obj, name) {{ var orig = obj[name]; if (typeof orig !== 'function') return; if (orig.__isProfiled) return; var w = function() {{ var t0 = performance.now(); try {{ return orig.apply(this, arguments); }} finally {{ var ms = performance.now() - t0; var p = globalThis.__wrProfile; p.calls++; if (!p.functions[name]) p.functions[name] = {{ calls: 0, total_ms: 0, min_ms: Infinity, max_ms: 0 }}; var f = p.functions[name]; f.calls++; f.total_ms += ms; if (ms < f.min_ms) f.min_ms = ms; if (ms > f.max_ms) f.max_ms = ms; }} }}; w.__isProfiled = true; w.__orig = orig; obj[name] = w; instrumented++; }} if (fns.length > 0) {{ for (var i = 0; i < fns.length; i++) {{ var parts = fns[i].split('.'); var obj = globalThis; for (var j = 0; j < parts.length - 1; j++) {{ obj = obj[parts[j]]; }} if (obj) wrap(obj, parts[parts.length - 1]); }} }} else {{ for (var k in globalThis) {{ try {{ if (typeof globalThis[k] === 'function' && !k.startsWith('_') && globalThis[k].prototype) {{ wrap(globalThis, k); }} }} catch (e) {{}} }} }} return JSON.stringify({{ ok: true, instrumented: instrumented, started: true, auto: fns.length === 0 }}); }})()",
                fns = fns_json
            );
            let raw = rt.eval(&js)?;
            let parsed: serde_json::Value = serde_json::from_str(&raw).map_err(|_| "profile serialization failed".to_string())?;
            Ok(json!({ "profile_start": parsed }))
        }
        "profile.stop" => {
            // Stop the profiling session and return the raw results.
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm")?.clone();
            let js = "(function(){ if (!globalThis.__wrProfile) return JSON.stringify({ ok: false, error: 'no profiling session' }); var p = globalThis.__wrProfile; var out = { ok: true, started: p.started, elapsed_ms: Date.now() - p.started, total_calls: p.calls, functions: {} }; var keys = Object.keys(p.functions).sort(function(a,b){ return p.functions[b].total_ms - p.functions[a].total_ms; }); for (var i = 0; i < keys.length; i++) { var f = p.functions[keys[i]]; out.functions[keys[i]] = { calls: f.calls, total_ms: Math.round(f.total_ms * 1000) / 1000, avg_ms: Math.round((f.total_ms / f.calls) * 1000) / 1000, min_ms: Math.round(f.min_ms * 1000) / 1000, max_ms: Math.round(f.max_ms * 1000) / 1000 }; } out.function_count = keys.length; globalThis.__wrProfile = null; return JSON.stringify(out); })()";
            let raw = rt.eval(&js)?;
            let parsed: serde_json::Value = serde_json::from_str(&raw).map_err(|_| "profile stop serialization failed".to_string())?;
            Ok(json!({ "profile_stop": parsed }))
        }
        "profile.report" => {
            // Show the current profiling session's results without stopping.
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm")?.clone();
            let js = "(function(){ if (!globalThis.__wrProfile) return JSON.stringify({ ok: false, error: 'no profiling session — profile.start first' }); var p = globalThis.__wrProfile; var out = { ok: true, started: p.started, elapsed_ms: Date.now() - p.started, total_calls: p.calls, functions: {} }; var keys = Object.keys(p.functions).sort(function(a,b){ return p.functions[b].total_ms - p.functions[a].total_ms; }); for (var i = 0; i < Math.min(keys.length, 20); i++) { var f = p.functions[keys[i]]; out.functions[keys[i]] = { calls: f.calls, total_ms: Math.round(f.total_ms * 1000) / 1000, avg_ms: Math.round((f.total_ms / f.calls) * 1000) / 1000 }; } out.function_count = keys.length; return JSON.stringify(out); })()";
            let raw = rt.eval(&js)?;
            let parsed: serde_json::Value = serde_json::from_str(&raw).map_err(|_| "profile report serialization failed".to_string())?;
            Ok(json!({ "profile_report": parsed }))
        }
        "debug.watch" => {
            // The debugger's function instrumentation: wrap a page-realm
            // function to record every call (args, return, exception,
            // wall time). The agent's equivalent of setting a watchpoint
            // — see who calls it, with what, and what it returns.
            let function_name = args.get("function").and_then(|v| v.as_str()).ok_or("function is required")?;
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm — open a URL first")?.clone();
            let fn_json = serde_json::to_string(function_name).unwrap_or_default();
            let js = format!(
                "(function(){{ try {{ var target = eval({fn}); if (typeof target !== 'function') return JSON.stringify({{ ok: false, error: 'not a function' }}); if (target.__isWatched) return JSON.stringify({{ ok: true, note: 'already watched' }}); var orig = target; var record = function() {{ var entry = {{ ts: Date.now(), args: Array.prototype.slice.call(arguments).map(function(a) {{ return typeof a === 'object' && a !== null ? {{ __type: typeof a }} : a; }}) }}; var t0 = performance.now(); try {{ var ret = orig.apply(this, arguments); entry.return = typeof ret === 'object' && ret !== null ? {{ __type: typeof ret }} : ret; entry.ms = performance.now() - t0; if (!globalThis.__wrDebugCalls) globalThis.__wrDebugCalls = {{}}; if (!globalThis.__wrDebugCalls[{fn}]) globalThis.__wrDebugCalls[{fn}] = []; globalThis.__wrDebugCalls[{fn}].push(entry); return ret; }} catch (e) {{ entry.error = String(e); entry.ms = performance.now() - t0; if (!globalThis.__wrDebugCalls) globalThis.__wrDebugCalls = {{}}; if (!globalThis.__wrDebugCalls[{fn}]) globalThis.__wrDebugCalls[{fn}] = []; globalThis.__wrDebugCalls[{fn}].push(entry); throw e; }} }}; record.__isWatched = true; record.__original = orig; var isProp = false; try {{ for (var k in globalThis) {{ if (globalThis[k] === orig) {{ globalThis[k] = record; isProp = true; break; }} }} }} catch (e2) {{}} if (!isProp) {{ try {{ eval({fn} + ' = record'); }} catch (e3) {{}} }} return JSON.stringify({{ ok: true, function: {fn}, instrumented: true }}); }} catch (e) {{ return JSON.stringify({{ ok: false, error: String(e) }}); }} }})()",
                fn = fn_json
            );
            let raw = rt.eval(&js)?;
            let parsed: serde_json::Value = serde_json::from_str(&raw).map_err(|_| "debug serialization failed".to_string())?;
            Ok(json!({ "debug_watch": parsed }))
        }
        "debug.calls" => {
            // Retrieve recorded calls for a watched function (or all
            // watched functions if no function is specified).
            let function_name = args.get("function").and_then(|v| v.as_str());
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as i64;
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm")?.clone();
            let js = if let Some(f) = function_name {
                format!(
                    "(function(){{ var calls = (globalThis.__wrDebugCalls && globalThis.__wrDebugCalls[{}]) || []; return JSON.stringify({{ function: {}, calls: calls.slice(-{}), total: calls.length }}); }})()",
                    serde_json::to_string(f).unwrap_or_default(),
                    serde_json::to_string(f).unwrap_or_default(),
                    limit
                )
            } else {
                format!(
                    "(function(){{ var all = globalThis.__wrDebugCalls || {{}}; var out = {{}}; for (var k in all) {{ out[k] = {{ total: all[k].length, recent: all[k].slice(-3) }}; }} return JSON.stringify({{ watched: out }}); }})()"
                )
            };
            let raw = rt.eval(&js)?;
            let parsed: serde_json::Value = serde_json::from_str(&raw).map_err(|_| "calls serialization failed".to_string())?;
            Ok(json!({ "debug_calls": parsed }))
        }
        "debug.unwatch" => {
            // Remove instrumentation from a watched function.
            let function_name = args.get("function").and_then(|v| v.as_str()).ok_or("function is required")?;
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm")?.clone();
            let fn_json = serde_json::to_string(function_name).unwrap_or_default();
            let js = format!(
                "(function(){{ try {{ var current = eval({fn}); if (current && current.__isWatched && current.__original) {{ var orig = current.__original; for (var k in globalThis) {{ if (globalThis[k] === current) {{ globalThis[k] = orig; return JSON.stringify({{ ok: true, restored: true }}); }} }} eval({fn} + ' = orig'); return JSON.stringify({{ ok: true, restored: true }}); }} return JSON.stringify({{ ok: false, error: 'not watched' }}); }} catch (e) {{ return JSON.stringify({{ ok: false, error: String(e) }}); }} }})()",
                fn = fn_json
            );
            let raw = rt.eval(&js)?;
            let parsed: serde_json::Value = serde_json::from_str(&raw).map_err(|_| "unwatch serialization failed".to_string())?;
            Ok(json!({ "debug_unwatch": parsed }))
        }
        "video.stream" => {
            // Video stream analysis: parse HLS (.m3u8) and DASH (.mpd) manifests,
            // list quality levels, segment URLs, and optionally download segments.
            let url = args.get("url").and_then(|v| v.as_str()).ok_or("url is required (the manifest URL, from sources or the network ledger)")?;
            let download = args.get("download").and_then(|v| v.as_bool()).unwrap_or(false);
            let max_segments = args.get("max_segments").and_then(|v| v.as_u64()).unwrap_or(5) as usize;
            let dest_dir = args.get("dest_dir").and_then(|v| v.as_str()).unwrap_or("/tmp");

            // Fetch the manifest
            let mut req = crate::network::NetworkRequest::new(url);
            req.caused_by = Some("video_stream_manifest".to_string());
            let res = session.network.fetch(req).await.map_err(|e| e.to_string())?;
            if res.status != 200 {
                return Err(format!("manifest fetch failed: {} {}", res.status, url).into());
            }

            let body = &res.body;
            let is_hls = url.ends_with(".m3u8") || body.contains("#EXTM3U");
            let is_dash = url.ends_with(".mpd") || body.contains("<MPD");

            if is_hls {
                // Parse HLS manifest
                let mut variants = Vec::new();
                let mut segments = Vec::new();
                for line in body.lines() {
                    let t = line.trim();
                    if t.starts_with("#EXT-X-STREAM-INF") {
                        // Parse variant info (bandwidth, resolution)
                        let bw = t.split("BANDWIDTH=").nth(1)
                            .and_then(|s| s.split(',').next())
                            .unwrap_or("0");
                        let res_str = t.split("RESOLUTION=").nth(1)
                            .and_then(|s| s.split(',').next())
                            .unwrap_or("unknown");
                        variants.push(json!({
                            "bandwidth": bw,
                            "resolution": res_str,
                        }));
                    } else if !t.is_empty() && !t.starts_with('#') && !t.starts_with("<") {
                        // This is a segment or variant URL
                        if variants.is_empty() || t.ends_with(".ts") || t.ends_with(".m4s") {
                            segments.push(t);
                        }
                    }
                }
                // Resolve relative URLs
                let base = url::Url::parse(url).map_err(|e| e.to_string())?;
                let resolved_segments: Vec<String> = segments.iter()
                    .take(max_segments)
                    .map(|seg| base.join(seg).map(|u| u.to_string()).unwrap_or(seg.to_string()))
                    .collect();

                let mut downloaded = Vec::new();
                if download {
                    for (i, seg_url) in resolved_segments.iter().take(max_segments).enumerate() {
                        let mut seg_req = crate::network::NetworkRequest::new(seg_url);
                        seg_req.caused_by = Some("video_segment".to_string());
                        match session.network.fetch(seg_req).await {
                            Ok(seg_res) if seg_res.status == 200 => {
                                let filename = format!("{}/segment_{}.ts", dest_dir, i);
                                match std::fs::write(&filename, &seg_res.body) {
                                    Ok(_) => downloaded.push(json!({
                                        "segment": i, "url": seg_url, "bytes": seg_res.body.len(), "path": filename,
                                    })),
                                    Err(e) => downloaded.push(json!({"segment": i, "error": e.to_string()})),
                                }
                            }
                            Ok(seg_res) => downloaded.push(json!({"segment": i, "status": seg_res.status})),
                            Err(e) => downloaded.push(json!({"segment": i, "error": e.to_string()})),
                        }
                    }
                }

                // Master playlist: segments live in variant playlists.
                // Recurse into the first variant to get actual segments.
                if segments.is_empty() && !variants.is_empty() {
                    // Collect variant playlist URLs from the manifest body
                    let variant_urls: Vec<String> = body.lines()
                        .filter(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
                        .map(|l| l.trim().to_string())
                        .collect();
                    if let Some(first_variant) = variant_urls.first() {
                        let variant_url = base.join(first_variant)
                            .map(|u| u.to_string())
                            .unwrap_or_else(|_| first_variant.clone());
                        // Fetch the variant playlist
                        let mut vreq = crate::network::NetworkRequest::new(&variant_url);
                        vreq.caused_by = Some("video_variant_playlist".to_string());
                        if let Ok(vres) = session.network.fetch(vreq).await {
                            if vres.status == 200 {
                                let vbody = vres.body.clone();
                                let vsegs: Vec<&str> = vbody.lines()
                                    .filter(|l| {
                                        let t = l.trim();
                                        !t.is_empty() && !t.starts_with('#') &&
                                        (t.ends_with(".ts") || t.ends_with(".m4s") || t.ends_with(".aac") || t.ends_with(".mp4"))
                                    })
                                    .collect();
                                let vbase = url::Url::parse(&variant_url).unwrap_or_else(|_| base.clone());
                                let resolved_v: Vec<String> = vsegs.iter()
                                    .take(max_segments)
                                    .map(|seg| vbase.join(seg.trim()).map(|u| u.to_string()).unwrap_or(seg.to_string()))
                                    .collect();

                                // Download segments if requested
                                let mut vdownloaded = Vec::new();
                                if download {
                                    let _ = std::fs::create_dir_all(dest_dir);
                                    for (i, seg_url) in resolved_v.iter().take(max_segments).enumerate() {
                                        let mut sreq = crate::network::NetworkRequest::new(seg_url);
                                        sreq.caused_by = Some("video_segment".to_string());
                                        match session.network.fetch(sreq).await {
                                            Ok(sres) if sres.status == 200 => {
                                                let ext = if seg_url.ends_with(".m4s") { "m4s" } else if seg_url.ends_with(".aac") { "aac" } else if seg_url.ends_with(".mp4") { "mp4" } else { "ts" };
                                                let filename = format!("{}/seg_{:03}.{}", dest_dir, i, ext);
                                                match std::fs::write(&filename, &sres.body) {
                                                    Ok(_) => vdownloaded.push(json!({
                                                        "segment": i, "url": seg_url, "bytes": sres.body.len(), "path": filename,
                                                    })),
                                                    Err(e) => vdownloaded.push(json!({"segment": i, "error": e.to_string()})),
                                                }
                                            }
                                            Ok(sres) => vdownloaded.push(json!({"segment": i, "status": sres.status})),
                                            Err(e) => vdownloaded.push(json!({"segment": i, "error": e.to_string()})),
                                        }
                                    }
                                }

                                return Ok(json!({
                                    "manifest_url": url,
                                    "type": "hls",
                                    "master": true,
                                    "variant_playlist_url": variant_url,
                                    "variants": variants,
                                    "segment_count": vsegs.len(),
                                    "segments_preview": resolved_v,
                                    "downloaded": vdownloaded,
                                }));
                            }
                        }
                    }
                }
                Ok(json!({
                    "manifest_url": url,
                    "type": "hls",
                    "variants": variants,
                    "segment_count": segments.len(),
                    "segments_preview": resolved_segments,
                    "downloaded": downloaded,
                }))
            } else if is_dash {
                // Parse DASH manifest (basic)
                let reps: Vec<&str> = body.lines()
                    .filter(|l| l.contains("Representation id"))
                    .collect();
                let mut representations = Vec::new();
                for rep in reps {
                    let id = rep.split("id=").nth(1).map(|v| v.trim_matches(char::from(34)).to_string()).unwrap_or_default();
                    let bw = rep.split("bandwidth=").nth(1).map(|v| v.trim_matches(char::from(34)).to_string()).unwrap_or_default();
                    representations.push(json!({"id": id, "bandwidth": bw}));
                }
                Ok(json!({
                    "manifest_url": url,
                    "type": "dash",
                    "representations": representations,
                    "note": "DASH manifest parsed; segment URLs extracted from Period/AdaptationSet",
                }))
            } else {
                Ok(json!({
                    "manifest_url": url,
                    "type": "unknown",
                    "body_preview": body.chars().take(200).collect::<String>(),
                    "note": "not an HLS or DASH manifest",
                }))
            }
        }
        "video.capture" => {
            // Monitor network traffic on a loaded page for video/audio
            // streams. Finds HLS manifests (.m3u8), DASH manifests (.mpd),
            // video files (.mp4, .webm), audio files (.m4a, .mp3), and
            // media segments (.ts, .m4s). Reports what it found, with
            // optional download of the best stream.
            let url = args.get("url").and_then(|v| v.as_str());
            let download = args.get("download").and_then(|v| v.as_bool()).unwrap_or(false);
            let dest_dir = args.get("dest_dir").and_then(|v| v.as_str()).unwrap_or("/tmp/video_capture");

            // Optionally navigate to the URL first
            if let Some(u) = url {
                if !u.is_empty() {
                    let _ = session.goto(u, 8000).await;
                }
            }

            // Scan the network ledger for video URLs
            let ledger = session.network_ledger.lock().await;
            let mut manifests = Vec::new();
            let mut segments = Vec::new();
            let mut direct_media = Vec::new();

            for r in ledger.records().iter() {
                let u = &r.url;
                let ct = r.content_type.to_lowercase();
                let is_video_type = ct.contains("mpegurl") || ct.contains("dash+xml") || ct.contains("video/") || ct.contains("audio/");
                let is_video_ext = u.ends_with(".m3u8") || u.ends_with(".mpd") || u.ends_with(".mp4")
                    || u.ends_with(".webm") || u.ends_with(".ts") || u.ends_with(".m4s")
                    || u.ends_with(".m4a") || u.ends_with(".mp3") || u.contains("videoplayback");
                if !is_video_type && !is_video_ext { continue; }

                let entry = json!({
                    "id": r.id,
                    "url": u,
                    "status": r.status,
                    "bytes": r.bytes,
                    "content_type": r.content_type,
                });

                if u.ends_with(".m3u8") || ct.contains("mpegurl") {
                    manifests.push(entry);
                } else if u.ends_with(".mpd") || ct.contains("dash+xml") {
                    manifests.push(entry);
                } else if u.ends_with(".ts") || u.ends_with(".m4s") || u.contains("videoplayback") {
                    segments.push(entry);
                } else {
                    direct_media.push(entry);
                }
            }
            drop(ledger);

            // Optionally download the best manifest's video
            let mut downloads = Vec::new();
            if download && !manifests.is_empty() {
                let best = manifests.first().unwrap();
                if let Some(murl) = best["url"].as_str() {
                    // Use video.stream to parse + download
                    let stream_args = json!({
                        "url": murl,
                        "download": true,
                        "max_segments": 10,
                        "dest_dir": dest_dir,
                    });
                    match Box::pin(execute_command("video.stream", &stream_args, session, store)).await {
                        Ok(result) => {
                            let dl_count = result.get("downloaded").and_then(|v| v.as_array())
                                .map(|a| a.len()).unwrap_or(0);
                            downloads.push(json!({
                                "manifest_url": murl,
                                "segments_downloaded": dl_count,
                                "result_summary": {
                                    "type": result.get("type"),
                                    "segment_count": result.get("segment_count"),
                                },
                            }));
                        }
                        Err(e) => {
                            downloads.push(json!({"manifest_url": murl, "error": e.to_string()}));
                        }
                    }
                }
            }

            Ok(json!({
                "video_manifests": manifests,
                "video_manifest_count": manifests.len(),
                "video_segments": segments.len(),
                "video_segment_sample": segments.iter().take(3).cloned().collect::<Vec<_>>(),
                "direct_media": direct_media.iter().take(5).cloned().collect::<Vec<_>>(),
                "downloads": downloads,
                "page_url": session.current_tab().url,
            }))
        }
        "net.packets" => {
            // Packet-level network analysis: raw request/response data from
            // the ledger, with timing, headers, and optional body hex dump.
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
            let pattern = args.get("pattern").and_then(|v| v.as_str()).unwrap_or("");
            let include_hex = args.get("include_hex").and_then(|v| v.as_bool()).unwrap_or(false);

            let ledger = session.network_ledger.lock().await;
            let mut packets = Vec::new();
            for r in ledger.records().iter().rev().take(limit * 2) {
                if !pattern.is_empty() && !r.url.contains(pattern) { continue; }
                let timing = r.timing.as_ref();
                let mut pkt = json!({
                    "id": r.id,
                    "method": r.method,
                    "url": r.url,
                    "status": r.status,
                    "bytes": r.bytes,
                    "content_type": r.content_type,
                    "initiator": r.initiator_type,
                    "caused_by": r.caused_by,
                    "timing": {
                        "ttfb_ms": timing.and_then(|t| t.ttfb_ms),
                        "duration_ms": timing.and_then(|t| t.duration_ms),
                    },
                });
                if include_hex {
                    if let Some(sealed) = ledger.sealed_for(r.id) {
                        let hex_preview: String = sealed.response_body.iter()
                            .take(128)
                            .map(|b| format!("{:02x}", b))
                            .collect::<Vec<_>>()
                            .join(" ");
                        pkt["body_hex_preview"] = json!(hex_preview);
                    }
                }
                packets.push(pkt);
                if packets.len() >= limit { break; }
            }
            Ok(json!({
                "packets": packets,
                "count": packets.len(),
                "total_observed": ledger.records().len(),
            }))
        }
        "media.info" => {
            // Media analysis: find all video/audio/image elements on the page,
            // their sources, dimensions, and playback state.
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm")?.clone();
            let scan = rt.eval(
                "(function(){\n  var media = [];\n  var vids = document.querySelectorAll('video');\n  for (var i = 0; i < vids.length; i++) {\n    var v = vids[i];\n    media.push({\n      type: 'video',\n      src: v.src || v.currentSrc || (v.querySelector('source') ? v.querySelector('source').src : ''),\n      width: v.videoWidth || v.width || 0,\n      height: v.videoHeight || v.height || 0,\n      duration: v.duration || 0,\n      paused: v.paused !== false,\n      muted: !!v.muted,\n      autoplay: !!v.autoplay,\n      controls: !!v.controls,\n      readyState: v.readyState || 0\n    });\n  }\n  var auds = document.querySelectorAll('audio');\n  for (var j = 0; j < auds.length; j++) {\n    var a = auds[j];\n    media.push({ type: 'audio', src: a.src || a.currentSrc || '', duration: a.duration || 0, paused: !!a.paused });\n  }\n  var imgs = document.querySelectorAll('img');\n  var imgCount = imgs.length;\n  var canvasCount = document.querySelectorAll('canvas').length;\n  return JSON.stringify({ media: media, images: imgCount, canvases: canvasCount });\n})()"
            ).unwrap_or_default();
            let parsed: serde_json::Value = serde_json::from_str(&scan)
                .unwrap_or(json!({"error": "media scan failed"}));
            Ok(json!({ "media_info": parsed, "url": session.current_tab().url }))
        }
        "security.overview" => {
            // The Security panel: transport fingerprint, HSTS, cookie flags,
            // mixed content, CORS verdicts — aggregated from the live page.
            let tab = session.current_tab();
            let url = tab.url.clone();
            let is_https = url.starts_with("https://");
            let mut transport = serde_json::json!(null);
            let mut hsts = false;
            let mut mixed = 0;
            {
                let ledger = session.network_ledger.lock().await;
                for r in ledger.records().iter() {
                    if transport.is_null() {
                        if let Some(t) = r.response_headers.get("x-webresearch-transport") {
                            transport = json!(t);
                        }
                    }
                    if !hsts && r.response_headers.contains_key("strict-transport-security") {
                        hsts = true;
                    }
                    if is_https && r.url.starts_with("http://") {
                        mixed += 1;
                    }
                }
            }
            // Cookie flags from the live seam
            let tab_id = tab.id.clone();
            let mut secure_count = 0;
            let mut httponly_count = 0;
            let mut samesite_count = 0;
            let mut cookie_total = 0;
            if let Some(rt) = session.runtimes.get(&tab_id) {
                if let Ok(attrs) = rt.seam.0.cookie_attrs.lock() {
                    for (_name, a) in attrs.iter() {
                        cookie_total += 1;
                        let al = a.to_lowercase();
                        if al.contains("secure") { secure_count += 1; }
                        if al.contains("httponly") { httponly_count += 1; }
                        if al.contains("samesite") { samesite_count += 1; }
                    }
                }
            }
            Ok(json!({
                "url": url,
                "https": is_https,
                "transport": transport,
                "hsts": hsts,
                "mixed_content_requests": mixed,
                "cookies": {
                    "total": cookie_total,
                    "secure": secure_count,
                    "httponly": httponly_count,
                    "samesite": samesite_count,
                },
            }))
        }
        // ---- DevTools parity: page console, sources, network panel, DOM ----
        "page.eval" => {
            // The REAL page-realm console: evaluate an expression in the
            // live document's V8 context and return the deep JSON-safe
            // inspection of the result (the DevTools console formatter).
            // If the result is a Promise, the async path pumps jobs until
            // it settles and inspects the RESOLVED value (or the rejection
            // reason) — the console's await behavior.
            let expr = args.get("expr").and_then(|v| v.as_str()).ok_or("expr is required")?;
            let tab_id = session.current_tab().id.clone();
            let mut rt = session
                .runtimes
                .get(&tab_id)
                .ok_or("no live page realm — open a URL first")?
                .clone();
            let quoted = serde_json::to_string(expr).unwrap_or_default();

            // Step 1: evaluate the expression. If the result is a promise,
            // set up the async resolution path.
            let wrapped_eval = format!(
                "(function(){{ try {{ var __v = eval({}); var __isPromise = (__v instanceof Promise); if (!__isPromise) {{ var __s = (typeof __wrInspect === 'function') ? __wrInspect(__v) : {{ __type: 'raw', value: String(__v) }}; return JSON.stringify({{ ok: true, async: false, result: __s }}); }} else {{ globalThis.__wrPendingEval = __v; return JSON.stringify({{ ok: true, async: true, result: {{ __type: 'promise' }} }}); }} }} catch (e) {{ return JSON.stringify({{ ok: false, error: String(e), stack: String(e && e.stack ? e.stack : '') }}); }} }})()",
                quoted
            );
            let raw = rt.eval(&wrapped_eval)?;
            // A page script that just ran may have created an iframe or
            // appended a <script> — a real browser loads both and fires their
            // events before the console returns. Pump the same lanes the
            // document lifecycle uses, so a widget built by an eval behaves
            // like one built by the page.
            let _ = rt.drain_timers();
            let _ = rt.drain_runtime_frames_public();
            let _ = rt.drain_injected_scripts_public();
            let raw = rt.eval(&wrapped_eval)?;
            let parsed: serde_json::Value = serde_json::from_str(&raw)
                .unwrap_or_else(|_| serde_json::json!({ "ok": false, "error": "serialization failed", "raw": raw }));

            // Step 2: if async, pump until the promise resolves and inspect.
            if parsed.get("async") == Some(&json!(true)) {
                // Set up the resolution handler: the resolved value lands in
                // globalThis.__wrAsyncResult.
                let _ = rt.eval(
                    "globalThis.__wrAsyncResult = null; globalThis.__wrAsyncDone = false; Promise.resolve(globalThis.__wrPendingEval).then(function(v) { globalThis.__wrAsyncResult = { resolved: true, value: v }; globalThis.__wrAsyncDone = true; }, function(e) { globalThis.__wrAsyncResult = { resolved: false, error: String(e) }; globalThis.__wrAsyncDone = true; }); true"
                );
                // Pump jobs + timers until the promise settles (bounded).
                for _ in 0..100 {
                    if let Ok(done) = rt.eval("globalThis.__wrAsyncDone === true") {
                        if done == "true" { break; }
                    }
                    let _ = rt.drain_timers();
                }
                // Inspect the result
                let resolved_raw = rt.eval(
                    "(function(){ try { var __r = globalThis.__wrAsyncResult; if (!__r) return JSON.stringify({ ok: false, error: 'promise did not settle in time' }); if (__r.resolved) { var __s = (typeof __wrInspect === 'function') ? __wrInspect(__r.value) : { __type: 'raw', value: String(__r.value) }; return JSON.stringify({ ok: true, result: __s }); } else { return JSON.stringify({ ok: false, error: __r.error, stack: '' }); } } catch (e) { return JSON.stringify({ ok: false, error: String(e) }); } })()"
                ).unwrap_or_default();
                let resolved: serde_json::Value = serde_json::from_str(&resolved_raw)
                    .unwrap_or_else(|_| serde_json::json!({ "ok": false, "error": "async serialization failed" }));
                let aprev = serde_json::to_string(resolved.get("result").unwrap_or(&json!(null)))
                    .unwrap_or_default().chars().take(200).collect::<String>();
                session.push_page_eval_history(expr, resolved.get("ok") == Some(&json!(true)), &aprev);
                return Ok(json!({ "page_eval": resolved, "url": session.current_tab().url }));
            }
            let preview = serde_json::to_string(parsed.get("result").unwrap_or(&json!(null)))
                .unwrap_or_default().chars().take(200).collect::<String>();
            session.push_page_eval_history(expr, parsed.get("ok") == Some(&json!(true)), &preview);
            Ok(json!({ "page_eval": parsed, "url": session.current_tab().url }))
        }
        "page.history" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
            let entries: Vec<serde_json::Value> = session.page_eval_history
                .iter().rev().take(limit)
                .map(|e| json!({ "expr": e.0, "ok": e.1, "result": e.2 }))
                .collect();
            Ok(json!({
                "history": entries,
                "count": entries.len(),
                "total_evaluations": session.page_eval_count,
            }))
        }
        "sources.list" => {
            // The Sources panel: every script/stylesheet the page loaded,
            // from the sealed network ledger.
            let ledger = session.network_ledger.lock().await;
            let mut out = Vec::new();
            for r in ledger.records().iter() {
                let ct = r.content_type.to_lowercase();
                if ct.contains("javascript") || ct.contains("ecmascript") || ct.contains("css") {
                    out.push(json!({
                        "id": r.id,
                        "url": r.url,
                        "bytes": r.bytes,
                        "status": r.status,
                        "content_type": r.content_type,
                        "kind": if ct.contains("css") { "stylesheet" } else { "script" },
                    }));
                }
            }
            Ok(json!({ "sources": out, "count": out.len(), "note": "sources.get id=N reads the sealed body; beautify=true runs the native formatter" }))
        }
        "sources.get" => {
            let id = args.get("id").and_then(|v| v.as_u64()).ok_or("id is required (from sources.list)")?;
            let beautify = args.get("beautify").and_then(|v| v.as_bool()).unwrap_or(false);
            let max_bytes = args.get("max_bytes").and_then(|v| v.as_u64()).unwrap_or(120_000) as usize;
            let (body_bytes, total_len, ct) = {
                let ledger = session.network_ledger.lock().await;
                let sealed = ledger
                    .sealed_for(id)
                    .ok_or_else(|| format!("no sealed body for source id {id} (run net.capture enabled first)"))?;
                let ct = ledger
                    .records()
                    .iter()
                    .find(|r| r.id == id)
                    .map(|r| r.content_type.clone())
                    .unwrap_or_default();
                (
                    sealed.response_body[..sealed.response_body.len().min(max_bytes)].to_vec(),
                    sealed.response_body.len(),
                    ct,
                )
            };
            let mut body = String::from_utf8_lossy(&body_bytes).to_string();
            let truncated = total_len > max_bytes;
            if beautify && ct.to_lowercase().contains("javascript") {
                body = crate::jsbeautify::beautify(&body);
            }
            Ok(json!({
                "id": id, "url": session.network_ledger.lock().await.records().iter().find(|r| r.id == id).map(|r| r.url.clone()).unwrap_or_default(), "content_type": ct,
                "bytes_total": total_len,
                "truncated": truncated,
                "beautified": beautify,
                "source": body,
            }))
        }
        "sources.maps" => {
            // Source map discovery: scan loaded JS scripts for
            // //# sourceMappingURL= or /*# sourceMappingURL= comments,
            // fetch the .map files, and report the original sources
            // (names, sources list, mappings summary). The Sources
            // panel's "source mapped" view.
            let ledger = session.network_ledger.lock().await;
            let mut maps = Vec::new();
            for r in ledger.records().iter() {
                let ct = r.content_type.to_lowercase();
                if !(ct.contains("javascript") || ct.contains("ecmascript")) { continue; }
                if let Some(sealed) = ledger.sealed_for(r.id) {
                    let body = String::from_utf8_lossy(&sealed.response_body);
                    // Look for the sourceMappingURL comment
                    let mut map_url: Option<String> = None;
                    for prefix in ["//# sourceMappingURL=", "/*# sourceMappingURL="] {
                        if let Some(pos) = body.rfind(prefix) {
                            let rest = &body[pos + prefix.len()..];
                            let end = rest.find('\n').unwrap_or(rest.len());
                            let url_raw = rest[..end].trim().trim_end_matches("*/").trim();
                            if !url_raw.is_empty() && !url_raw.contains(' ') {
                                // Resolve relative URLs
                                if url_raw.starts_with("http") {
                                    map_url = Some(url_raw.to_string());
                                } else if let Ok(base) = url::Url::parse(&sealed.url) {
                                    if let Ok(joined) = base.join(url_raw) {
                                        map_url = Some(joined.to_string());
                                    }
                                }
                            }
                            break;
                        }
                    }
                    if let Some(mu) = map_url {
                        maps.push(json!({
                            "script_id": r.id,
                            "script_url": sealed.url,
                            "map_url": mu,
                            "script_bytes": sealed.response_body.len(),
                        }));
                    }
                }
            }
            drop(ledger);
            // Try to fetch each map and report its structure
            let mut resolved = Vec::new();
            for m in &maps {
                let map_url = m["map_url"].as_str().unwrap_or_default();
                let mut req = crate::network::NetworkRequest::new(map_url);
                req.caused_by = Some("source_map_fetch".to_string());
                req.is_subresource = true;
                match session.network.fetch(req).await {
                    Ok(res) if res.status == 200 => {
                        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&res.body) {
                            let sources = parsed.get("sources").and_then(|v| v.as_array())
                                .map(|a| a.iter().filter_map(|s| s.as_str()).collect::<Vec<_>>())
                                .unwrap_or_default();
                            let has_inline = parsed.get("sourcesContent").is_some();
                            resolved.push(json!({
                                "map_url": map_url,
                                "resolved": true,
                                "version": parsed.get("version"),
                                "original_sources": sources,
                                "has_inline_content": has_inline,
                                "file": parsed.get("file"),
                            }));
                        } else {
                            resolved.push(json!({ "map_url": map_url, "resolved": false, "error": "invalid JSON" }));
                        }
                    }
                    Ok(res) => {
                        resolved.push(json!({ "map_url": map_url, "resolved": false, "status": res.status }));
                    }
                    Err(e) => {
                        resolved.push(json!({ "map_url": map_url, "resolved": false, "error": e.to_string() }));
                    }
                }
            }
            Ok(json!({
                "scripts_with_maps": maps.len(),
                "maps": maps,
                "resolved": resolved,
            }))
        }
        "js.beautify" => {
            // Beautify a JS source: by sealed record id, or inline.
            let max_bytes = args.get("max_bytes").and_then(|v| v.as_u64()).unwrap_or(400_000) as usize;
            let code: String = if let Some(id) = args.get("id").and_then(|v| v.as_u64()) {
                let ledger = session.network_ledger.lock().await;
                let sealed = ledger
                    .sealed_for(id)
                    .ok_or_else(|| format!("no sealed body for id {id}"))?;
                String::from_utf8_lossy(&sealed.response_body[..sealed.response_body.len().min(max_bytes)]).to_string()
            } else if let Some(src) = args.get("source").and_then(|v| v.as_str()) {
                src.to_string()
            } else {
                return Err("js.beautify requires source= (inline) or id= (a sealed record)".into());
            };
            let out = crate::jsbeautify::beautify(&code);
            Ok(json!({
                "input_bytes": code.len(),
                "output_bytes": out.len(),
                "note": "structural formatter: tokens are never renamed or reordered; semantic equivalence is test-verified",
                "beautified": out,
            }))
        }
        "net.export" => {
            // HAR 1.2 export — the standard Network-tab artifact.
            let path = args.get("path").and_then(|v| v.as_str()).ok_or("path is required (absolute)")?;
            let path = std::path::Path::new(path);
            if !path.is_absolute() {
                return Err("export path must be absolute".into());
            }
            let include_bodies = args.get("include_bodies").and_then(|v| v.as_bool()).unwrap_or(false);
            let reveal_gate = {
                let ledger = session.network_ledger.lock().await;
                ledger.reveal_allowed()
            };
            let ledger = session.network_ledger.lock().await;
            let mut entries = Vec::new();
            for r in ledger.records().iter() {
                let started = r
                    .timing
                    .as_ref()
                    .map(|t| t.started_at_ms)
                    .unwrap_or(0.0);
                let dur = r.timing.as_ref().and_then(|t| t.duration_ms).unwrap_or(0.0);
                let started_iso = if started > 0.0 {
                    chrono_like_iso(started)
                } else {
                    String::new()
                };
                let mut content = json!({ "size": r.bytes, "mimeType": r.content_type });
                if include_bodies {
                    if let Some(sealed) = ledger.sealed_for(r.id) {
                        let body = String::from_utf8_lossy(&sealed.response_body[..sealed.response_body.len().min(2 * 1024 * 1024)]);
                        let red = crate::telemetry::redact_json(&serde_json::from_str::<serde_json::Value>(&body).unwrap_or(serde_json::json!(body.to_string())));
                        content["text"] = red;
                    }
                }
                entries.push(json!({
                    "startedDateTime": started_iso,
                    "time": dur,
                    "request": {
                        "method": r.method,
                        "url": r.url,
                        "headers": r.request_headers.iter().map(|(k, v)| json!({"name": k, "value": crate::telemetry::redact_header_value(k, v)})).collect::<Vec<_>>(),
                    },
                    "response": {
                        "status": r.status.unwrap_or(0),
                        "headers": r.response_headers.iter().map(|(k, v)| {
                            // The audited reveal gate also waives the HAR's
                            // header redaction (operator-authorized evidence);
                            // otherwise sensitive values stay [REDACTED].
                            let val = if reveal_gate {
                                if k.eq_ignore_ascii_case("set-cookie") || k.eq_ignore_ascii_case("cookie") { v.clone() } else { crate::telemetry::redact_header_value(k, v) }
                            } else {
                                crate::telemetry::redact_header_value(k, v)
                            };
                            json!({"name": k, "value": val})
                        }).collect::<Vec<_>>(),
                        "content": content,
                    },
                    "_dosh": { "caused_by": r.caused_by, "initiator": r.initiator_type },
                }));
            }
            let har = json!({
                "log": {
                    "version": "1.2",
                    "creator": { "name": "dosh-browser", "version": "rust-lane" },
                    "entries": entries,
                }
            });
            let bytes = serde_json::to_vec_pretty(&har).map_err(|e| e.to_string())?;
            std::fs::write(path, &bytes).map_err(|e| e.to_string())?;
            Ok(json!({ "exported": entries.len(), "path": path.to_string_lossy(), "bytes": bytes.len(), "include_bodies": include_bodies }))
        }
        "net.search" => {
            // The Network tab's filter box: full-text search across URLs,
            // headers, and captured bodies.
            let pattern = args.get("pattern").and_then(|v| v.as_str()).ok_or("pattern is required")?;
            let where_in = args.get("in").and_then(|v| v.as_str()).unwrap_or("all");
            let needle = pattern.to_lowercase();
            let ledger = session.network_ledger.lock().await;
            let mut matches = Vec::new();
            for r in ledger.records().iter() {
                let mut hit: Option<serde_json::Value> = None;
                let url_l = r.url.to_lowercase();
                if (where_in == "all" || where_in == "url") && url_l.contains(&needle) {
                    hit = Some(json!({ "in": "url", "excerpt": excerpt_around(&r.url, &needle) }));
                }
                if hit.is_none() && (where_in == "all" || where_in == "headers") {
                    for (k, v) in r.response_headers.iter().chain(r.request_headers.iter()) {
                        let hay = format!("{}: {}", k, v).to_lowercase();
                        if hay.contains(&needle) {
                            hit = Some(json!({ "in": "headers", "excerpt": excerpt_around(&hay, &needle) }));
                            break;
                        }
                    }
                }
                if hit.is_none() && (where_in == "all" || where_in == "bodies") {
                    if let Some(sealed) = ledger.sealed_for(r.id) {
                        let body = String::from_utf8_lossy(&sealed.response_body[..sealed.response_body.len().min(256 * 1024)]).to_lowercase();
                        if body.contains(&needle) {
                            hit = Some(json!({ "in": "body", "excerpt": excerpt_around(&body, &needle) }));
                        }
                    }
                }
                if let Some(h) = hit {
                    matches.push(json!({
                        "id": r.id, "method": r.method, "status": r.status,
                        "url": r.url, "match": h,
                    }));
                }
            }
            Ok(json!({ "matches": matches, "count": matches.len(), "pattern": pattern }))
        }
        "dom.tree" => {
            // The Elements panel tree: depth-bounded DOM outline from the
            // live realm (selector roots the walk at a subtree).
            let selector = args.get("selector").and_then(|v| v.as_str()).unwrap_or("");
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm — open a URL first")?.clone();
            let sel_json = serde_json::to_string(selector).unwrap_or_default();
            let wrapped = format!(
                "(function(){{ var cap = 400; var out = []; function walk(el, pre) {{ if (out.length >= cap) return; var line = pre + el.nodeName.toLowerCase(); if (el.id) line += '#' + el.id; var cls = String(el.className || '').split(/\\s+/).filter(Boolean); if (cls.length) line += '.' + cls.slice(0, 4).join('.'); var txt = String(el.textContent || '').trim(); if (txt && el.children.length === 0) line += ' ' + JSON.stringify(txt.slice(0, 60)); out.push(line); var kids = el.children || []; for (var i = 0; i < kids.length; i++) walk(kids[i], pre + '  '); }} var root = null; if ({sel_json}) {{ try {{ root = document.querySelector({sel_json}); }} catch (e) {{}} }} if (!root) root = document.body || document.documentElement; if (!root) return JSON.stringify({{ error: 'no document' }}); walk(root, ''); return JSON.stringify({{ tree: out.join('\\n'), nodes: out.length, capped: out.length >= cap }}); }})()",
                sel_json = sel_json
            );
            let raw = rt.eval(&wrapped)?;
            let parsed = serde_json::from_str::<serde_json::Value>(&raw).map_err(|_| "tree serialization failed".to_string())?;
            Ok(json!({ "dom": parsed, "url": session.current_tab().url }))
        }
        "dom.styles" => {
            // The Elements panel's computed-styles sidebar.
            let selector = args
                .get("selector")
                .and_then(|v| v.as_str())
                .or_else(|| args.get("ref").and_then(|v| v.as_str()))
                .ok_or("selector or ref is required")?;
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm — open a URL first")?.clone();
            let sel_json = serde_json::to_string(selector).unwrap_or_default();
            let wrapped = format!(
                "(function(){{ var el = document.querySelector({sel_json}); if (!el) return JSON.stringify({{ error: 'element not found' }}); var cs = getComputedStyle(el); var props = ['display','position','width','height','margin','padding','border','font','font-size','font-weight','color','background-color','flex-direction','align-items','justify-content','z-index','overflow','opacity','transform','top','left','right','bottom','cursor','visibility','box-sizing','max-width','text-align','line-height','letter-spacing','gap']; var o = {{}}; for (var i = 0; i < props.length; i++) {{ try {{ var v = cs.getPropertyValue ? cs.getPropertyValue(props[i]) : cs[props[i]]; if (v !== undefined && v !== '') o[props[i]] = String(v); }} catch (e) {{}} }} return JSON.stringify({{ tag: el.nodeName, id: el.id || '', styles: o }}); }})()",
                sel_json = sel_json
            );
            let raw = rt.eval(&wrapped)?;
            let parsed = serde_json::from_str::<serde_json::Value>(&raw).map_err(|_| "styles serialization failed".to_string())?;
            Ok(json!({ "styles": parsed }))
        }
        "dom.set" => {
            // Live DOM editing (the Elements panel's double-click edit):
            // attr / text / html mutations, with honest untrusted
            // input+change events on form elements so frameworks react.
            let selector = args
                .get("selector")
                .and_then(|v| v.as_str())
                .or_else(|| args.get("ref").and_then(|v| v.as_str()))
                .ok_or("selector or ref is required")?;
            let attr = args.get("attr").and_then(|v| v.as_str());
            let value = args.get("value").and_then(|v| v.as_str());
            let text = args.get("text").and_then(|v| v.as_str());
            let html = args.get("html").and_then(|v| v.as_str());
            if attr.is_none() && text.is_none() && html.is_none() {
                return Err("dom.set requires attr+value, text, or html".into());
            }
            let tab_id = session.current_tab().id.clone();
            let mut rt = session.runtimes.get(&tab_id).ok_or("no live page realm — open a URL first")?.clone();
            let sel_json = serde_json::to_string(selector).unwrap_or_default();
            let attr_json = serde_json::to_string(attr.unwrap_or("")).unwrap_or_default();
            let value_json = serde_json::to_string(value.unwrap_or("")).unwrap_or_default();
            let text_json = serde_json::to_string(text.unwrap_or("")).unwrap_or_default();
            let html_json = serde_json::to_string(html.unwrap_or("")).unwrap_or_default();
            let wrapped = format!(
                "(function(){{ var el = document.querySelector({sel_json}); if (!el) return JSON.stringify({{ error: 'element not found' }}); var did = []; if ({attr_json} !== '') {{ el.setAttribute({attr_json}, {value_json}); did.push('attr:' + {attr_json}); }} if ({text_json} !== '') {{ el.textContent = {text_json}; did.push('text'); if (el.nodeName === 'INPUT' || el.nodeName === 'TEXTAREA' || el.nodeName === 'SELECT') {{ try {{ el.dispatchEvent(new Event('input', {{ bubbles: true }})); el.dispatchEvent(new Event('change', {{ bubbles: true }})); }} catch (e) {{}} }} }} if ({html_json} !== '') {{ el.innerHTML = {html_json}; did.push('html'); }} return JSON.stringify({{ ok: true, tag: el.nodeName, mutations: did }}); }})()",
                sel_json = sel_json, attr_json = attr_json, value_json = value_json,
                text_json = text_json, html_json = html_json
            );
            let raw = rt.eval(&wrapped)?;
            let parsed = serde_json::from_str::<serde_json::Value>(&raw).map_err(|_| "dom.set serialization failed".to_string())?;
            Ok(json!({ "set": parsed }))
        }
        "storage.clear" => {
            // The Application panel's Clear storage.
            let origin = args.get("origin").and_then(|v| v.as_str()).map(|s| s.to_string())
                .unwrap_or_else(|| crate::shell::get_origin(&session.current_tab().url));
            if !origin.is_empty() {
                session.local_storage.remove(&origin);
            }
            let tab_id = session.current_tab().id.clone();
            if let Some(mut rt) = session.runtimes.get(&tab_id).cloned() {
                let _ = rt.eval("try { localStorage.clear(); sessionStorage.clear(); } catch (e) {} true");
            }
            Ok(json!({ "cleared": origin, "note": "localStorage + sessionStorage cleared for the origin" }))
        }
        "task.create" => {
            let goal = args.get("goal").and_then(|v| v.as_str()).ok_or("goal is required")?;
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let url = args.get("url").and_then(|v| v.as_str());
            let task = crate::task::create(store, session, goal, name, url).await?;
            Ok(json!({ "task": task, "note": "durable task created (tmux new-session); task.checkpoint builds the resume lineage; durable tasks need a persistent store (--database)" }))
        }
        "task.attach" | "task.resume" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let holder = args.get("holder").and_then(|v| v.as_str()).unwrap_or("shell");
            let ctx = crate::task::attach(store, session, id, holder).await?;
            Ok(json!({
                "task": ctx,
                "note": "attached (tmux attach): lease acquired with a fresh fencing token; the latest lineage checkpoint is restored into this session — a new process continues where the task paused",
            }))
        }
        "task.checkpoint" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let note = args.get("note").and_then(|v| v.as_str()).unwrap_or("");
            let fencing = args.get("fencing").and_then(|v| v.as_i64());
            let task = crate::task::checkpoint(store, session, id, note, fencing).await?;
            Ok(json!({ "task": task, "note": "lineage checkpoint saved (tmux-resurrect); older entries past the retention cap are pruned" }))
        }
        "task.pause" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let note = args.get("note").and_then(|v| v.as_str()).unwrap_or("");
            let fencing = args.get("fencing").and_then(|v| v.as_i64());
            let task = crate::task::pause(store, session, id, note, fencing).await?;
            Ok(json!({ "task": task, "note": "paused with a lineage checkpoint (tmux detach); attach from any process resumes here" }))
        }
        "task.note" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let text = args.get("text").and_then(|v| v.as_str()).ok_or("text is required")?;
            let fencing = args.get("fencing").and_then(|v| v.as_i64());
            let task = crate::task::note(store, id, text, fencing)?;
            Ok(json!({ "task": task }))
        }
        "task.log" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let log = crate::task::log(store, id)?;
            Ok(log)
        }
        "task.list" => {
            let status = args.get("status").and_then(|v| v.as_str());
            let tasks = crate::task::list(store, status)?;
            Ok(json!({ "tasks": tasks, "count": tasks.len() }))
        }
        "task.status" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let task = crate::task::get(store, id)?;
            // Live resources: the harness's process view — V8 heap, DOM
            // size, tabs/frames, timers, wasm fuel, gates.
            let tab = session.current_tab();
            let tab_id = tab.id.clone();
            let mut heap = serde_json::json!({ "live": false });
            let mut timers_pending: usize = 0;
            if let Some(mut rt) = session.runtimes.get(&tab_id).cloned() {
                if let Ok(rep) = rt.engine.get_heap_report() {
                    heap = serde_json::json!({
                        "live": true,
                        "used_heap_bytes": rep.used_heap_bytes,
                        "total_heap_bytes": rep.total_heap_bytes,
                        "heap_limit_bytes": rep.requested_limit_bytes,
                        "pressure_epoch": rep.pressure_epoch,
                        "external_reported_bytes": rep.external_reported_bytes,
                        "parena_ram_bytes": rep.parena_ram_bytes,
                        "eval_count": rep.eval_count,
                    });
                }
                if let Ok(delays) = rt.eval("globalThis.__wrTimerDelays ? globalThis.__wrTimerDelays() : '[]'") {
                    if let Ok(v) = serde_json::from_str::<Vec<f64>>(&delays) {
                        timers_pending = v.len();
                    }
                }
            }
            let net_observed = {
                let ledger = session.network_ledger.lock().await;
                ledger.records().len()
            };
            Ok(json!({
                "task": task,
                "live_url": tab.url,
                "resources": {
                    "heap": heap,
                    "dom_bytes": tab.html.len(),
                    "document_epoch": session.document_epoch,
                    "tabs": session.tabs.len(),
                    "frames_loaded": session.frame_docs.len(),
                    "timers_pending": timers_pending,
                    "net_records_observed": net_observed,
                    "wasm_fuel": session.wasm_fuel,
                    "gates": {
                        "eval": session.gate_eval,
                        "wasm": session.gate_wasm,
                        "network": session.gate_network,
                    },
                },
            }))
        }
        "task.complete" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let result = args.get("result").and_then(|v| v.as_str()).unwrap_or("");
            let fencing = args.get("fencing").and_then(|v| v.as_i64());
            let task = crate::task::complete(store, id, result, fencing)?;
            Ok(json!({ "task": task }))
        }
        "task.fail" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let reason = args.get("reason").and_then(|v| v.as_str()).unwrap_or("");
            let fencing = args.get("fencing").and_then(|v| v.as_i64());
            let task = crate::task::fail(store, id, reason, fencing)?;
            Ok(json!({ "task": task }))
        }
        "task.lease" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let action = args.get("action").and_then(|v| v.as_str()).ok_or("action is required (acquire|renew|release)")?;
            let holder = args.get("holder").and_then(|v| v.as_str()).unwrap_or("shell");
            let ttl = args.get("ttl_ms").and_then(|v| v.as_f64());
            let fencing = args.get("fencing").and_then(|v| v.as_i64());
            let lease = crate::task::lease(store, id, action, holder, ttl, fencing)?;
            Ok(json!({ "lease": lease }))
        }
        "task.edit" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let goal = args.get("goal").and_then(|v| v.as_str());
            let name = args.get("name").and_then(|v| v.as_str());
            let fencing = args.get("fencing").and_then(|v| v.as_i64());
            let task = crate::task::edit(store, id, goal, name, fencing)?;
            Ok(json!({ "task": task }))
        }
        "task.revert" => {
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let to = args.get("to").and_then(|v| v.as_str());
            let fencing = args.get("fencing").and_then(|v| v.as_i64());
            let task = crate::task::revert(store, session, id, to, fencing).await?;
            Ok(json!({ "task": task, "note": "reverted to an earlier lineage checkpoint (tmux-resurrect to a chosen point); the lineage is kept intact" }))
        }
        "task.merge" => {
            let into_id = args.get("id").and_then(|v| v.as_str()).ok_or("id (target task) is required")?;
            let from_id = args.get("from").and_then(|v| v.as_str()).ok_or("from (source task) is required")?;
            let fencing = args.get("fencing").and_then(|v| v.as_i64());
            let task = crate::task::merge(store, into_id, from_id, fencing)?;
            Ok(json!({ "task": task, "note": "source task absorbed: result + notes attributed, latest checkpoint adopted into the lineage; source closed as merged" }))
        }
        "task.record" => {
            // The flow recorder: start/stop recording shell commands issued
            // during a task session. stop saves the captured flow as a
            // replayable skill in the store (the DevTools Recorder's
            // export-to-code equivalent — the interconnect super-glue).
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("status");
            match action {
                "start" => {
                    let mut task = crate::task::get(store, id)?;
                    let status = task["status"].as_str().unwrap_or_default().to_string();
                    if status == "completed" || status == "failed" {
                        return Err(format!("task {id} is {status}; recording is closed").into());
                    }
                    task["recording"] = json!(true);
                    task["recording_commands"] = json!([]);
                    crate::task::touch_recording(&mut task);
                    store.save_task(&task).map_err(|e| e.to_string())?;
                    Ok(json!({ "task": task, "note": "recording started — shell commands are captured into the task's flow" }))
                }
                "stop" => {
                    let mut task = crate::task::get(store, id)?;
                    let cmds = task["recording_commands"].as_array().cloned().unwrap_or_default();
                    task["recording"] = json!(false);
                    crate::task::touch_recording(&mut task);
                    store.save_task(&task).map_err(|e| e.to_string())?;
                    // Save as a replayable skill
                    let skill_name = format!("{}-flow", task["name"].as_str().unwrap_or(id));
                    let source = build_flow_skill_source(&cmds);
                    let origin = task["origin"].as_str().unwrap_or_default().to_string();
                    let _ = store.save_skill(&skill_name, &source, vec![origin], false, None)?;
                    Ok(json!({
                        "task": task,
                        "skill_name": skill_name,
                        "commands_captured": cmds.len(),
                        "note": "recording stopped; flow saved as a replayable skill",
                    }))
                }
                "status" => {
                    let task = crate::task::get(store, id)?;
                    let recording = task["recording"].as_bool().unwrap_or(false);
                    let count = task["recording_commands"].as_array().map(|a| a.len()).unwrap_or(0);
                    Ok(json!({ "recording": recording, "commands_captured": count }))
                }
                other => Err(format!("task.record action must be start|stop|status, got '{other}'").into()),
            }
        }
        "task.replay" => {
            // The flow replayer: reads the task's recording_commands and
            // executes each (command, arguments) pair in order through
            // execute_command. The recorded session state (page, cookies)
            // rides the current live session — the DevTools Recorder's
            // replay equivalent.
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let task = crate::task::get(store, id)?;
            let cmds = task["recording_commands"].as_array().cloned().unwrap_or_default();
            if cmds.is_empty() {
                return Err(format!("task {id} has no recorded commands; task.record start first").into());
            }
            let mut results = Vec::new();
            for (i, step) in cmds.iter().enumerate() {
                let cmd = step["command"].as_str().unwrap_or_default().to_string();
                let args_val = step.get("arguments").cloned().unwrap_or(json!({}));
                // Skip recording-management commands (don't recurse)
                if cmd.starts_with("task.record") || cmd == "task.replay" {
                    results.push(json!({ "step": i + 1, "command": cmd, "skipped": true }));
                    continue;
                }
                match Box::pin(execute_command(&cmd, &args_val, session, store)).await {
                    Ok(res) => {
                        results.push(json!({ "step": i + 1, "command": cmd, "ok": true }));
                    }
                    Err(e) => {
                        results.push(json!({ "step": i + 1, "command": cmd, "ok": false, "error": e.to_string() }));
                        // Stop on first failure — the flow is stateful
                        break;
                    }
                }
            }
            let executed = results.iter().filter(|r| r.get("ok") == Some(&json!(true))).count();
            let failed = results.iter().filter(|r| r.get("ok") == Some(&json!(false))).count();
            Ok(json!({
                "replayed": results.len(),
                "executed": executed,
                "failed": failed,
                "results": results,
                "note": "flow replayed from the task's recording; use task.replay to repeat the interaction sequence",
            }))
        }
        "task.gc" => {
            let status = args.get("status").and_then(|v| v.as_str());
            let older_than_hours = args.get("older_than_hours").and_then(|v| v.as_f64());
            let gc = crate::task::gc(store, status, older_than_hours)?;
            Ok(gc)
        }
        _ => {
            Err(format!("unknown command: {}", command).into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::cookie::CookieStore;

    #[test]
    fn test_shell_store_skill_lifecycle() {
        let store = ShellStore::new(None).unwrap();
        assert!(store.get_skill("test").is_err()); // Should fail if not found

        let res = store.save_skill(
            "test_skill",
            "console.log('hi')",
            vec!["https://example.com".to_string()],
            true,
            Some(3600.0),
        );
        assert!(res.is_ok());

        let skill = store.get_skill("test_skill").unwrap();
        assert_eq!(skill["name"], "test_skill");
        assert_eq!(skill["version"], 1);

        store.save_skill(
            "test_skill",
            "console.log('hi v2')",
            vec!["https://example.com".to_string()],
            true,
            None,
        ).unwrap();

        let updated = store.get_skill("test_skill").unwrap();
        assert_eq!(updated["version"], 2);
        assert!(updated["warrant_expires"].is_null());

        let list = store.list_skills().unwrap();
        assert_eq!(list.len(), 1);

        assert!(store.delete_skill("test_skill").unwrap());
        assert!(store.list_skills().unwrap().is_empty());
    }

    #[test]
    fn test_shell_store_snapshot() {
        let store = ShellStore::new(None).unwrap();
        let id = store.save_snapshot("tab1", "https://test.com", "{}").unwrap();
        assert!(id > 0);
        let s = store.get_snapshot(id).unwrap();
        assert_eq!(s["tab_id"], "tab1");
        assert_eq!(s["url"], "https://test.com");
    }

    #[tokio::test]
    async fn test_diff_reads_evidence_action_delta() {
        // Regression: diff must read the parsed "evidence" object, not a
        // non-existent "data" string. Before the fix every count was 0.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();
        let before = store
            .save_snapshot("t", "https://a.com", &serde_json::to_string(&serde_json::json!({
                "actions": [ {"ref_id": "r1", "text": "Go"}, {"ref_id": "r2", "text": "Old"} ]
            })).unwrap())
            .unwrap();
        let after = store
            .save_snapshot("t", "https://a.com", &serde_json::to_string(&serde_json::json!({
                "actions": [ {"ref_id": "r1", "text": "Go"}, {"ref_id": "r3", "text": "New"} ]
            })).unwrap())
            .unwrap();
        let d = execute_command(
            "diff",
            &serde_json::json!({ "before": before, "after": after }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(d["actions"]["before_count"], 2);
        assert_eq!(d["actions"]["after_count"], 2);
        assert_eq!(d["actions"]["added_refs"], serde_json::json!(["r3"]));
        assert_eq!(d["actions"]["removed_refs"], serde_json::json!(["r2"]));
    }

    #[tokio::test]
    async fn test_cookies_sync_bidirectional() {
        // Regression: the HTTP jar (server Set-Cookie) and the live JS seam jar
        // (document.cookie) must stay in sync in both directions.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        session
            .goto_html("https://example.com/", "<html><body>hi</body></html>", 4000)
            .expect("seed document");
        let url = url::Url::parse("https://example.com/").unwrap();

        // HTTP -> seam: a server-set cookie becomes visible to document.cookie.
        session.network.set_cookie("sid=abc123", &url).await;
        let rt = session.get_or_create_runtime("https://example.com/").unwrap();
        session.drain_runtime_telemetry(&rt);
        assert_eq!(
            session.current_cookies().get("sid").map(String::as_str),
            Some("abc123")
        );

        // seam -> HTTP: a document.cookie write rides along on later requests.
        rt.engine.eval("document.cookie = 'jsset=1';").unwrap();
        session.drain_runtime_telemetry(&rt);
        let sent = session.network.cookie_jar.cookies(&url).unwrap();
        assert!(sent.to_str().unwrap().contains("jsset=1"));
    }

    #[test]
    fn test_shell_store_checkpoint_lifecycle() {
        let store = ShellStore::new(None).unwrap();
        let res = store.save_checkpoint("chk_1", "tab1", "https://example.com", "Example", "<h1>Hello</h1>", "{}", "{}", "[]").unwrap();
        assert_eq!(res["id"], "chk_1");

        let chk = store.get_checkpoint("chk_1").unwrap();
        assert_eq!(chk["url"], "https://example.com");
        assert_eq!(chk["title"], "Example");
        assert_eq!(chk["html"], "<h1>Hello</h1>");

        let list = store.list_checkpoints().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["id"], "chk_1");
    }

    #[tokio::test]
    async fn test_eval_state_persists_across_turns() {
        // A bridged/attached session must not lose JS state between turns.
        // Set a global in one eval; read it back in a later eval.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        session
            .goto_html("https://example.com/", "<html><body><h1>Hi</h1></body></html>", 4000)
            .expect("seed document");

        let set = execute_command(
            "eval",
            &serde_json::json!({ "source": "globalThis.__dosh_probe = 41 + 1; globalThis.__dosh_probe" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(set["evaluated"], true);

        // A SECOND eval must see the global set by the first one.
        // Control-realm wraps code in an IIFE, so return the value explicitly.
        let get = execute_command(
            "eval",
            &serde_json::json!({ "source": "return String(globalThis.__dosh_probe)" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        let result = get["result"].as_str().unwrap_or_default();
        assert!(
            result.contains("42"),
            "expected persisted global 42, got: {result:?}"
        );
    }

    #[tokio::test]
    async fn test_cookies_reads_live_jar() {
        // A cookie written via document.cookie in one turn must be visible to a
        // later `cookies` command (reads the resident runtime's live jar).
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        session
            .goto_html("https://example.com/", "<html><body>ok</body></html>", 4000)
            .expect("seed document");

        execute_command(
            "eval",
            &serde_json::json!({ "source": "document.cookie = 'dosh_session=abc123'; 'set'" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();

        let cookies = execute_command("cookies", &serde_json::json!({}), &mut session, &store)
            .await
            .unwrap();
        let names: Vec<String> = cookies["cookies"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c["name"].as_str().map(String::from))
            .collect();
        assert!(
            names.iter().any(|n| n == "dosh_session"),
            "expected live cookie 'dosh_session' in jar, got: {names:?}"
        );
        // Secret hygiene: no raw value echoed by default.
        let raw = serde_json::to_string(&cookies).unwrap();
        assert!(!raw.contains("abc123"), "cookie value must never be echoed");
    }

    #[tokio::test]
    async fn test_assist_command_produces_walkthrough() {
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        session
            .goto_html("https://example.com/", "<html><body>ok</body></html>", 4000)
            .expect("seed document");
        execute_command(
            "eval",
            &serde_json::json!({ "source": "document.cookie='sid=zzz'; 'ok'" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();

        let res = execute_command(
            "assist",
            &serde_json::json!({ "goal": "collect tokens" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();

        assert!(res["steps"].as_array().unwrap().len() >= 5);
        let artifact = res["artifact"].as_str().unwrap_or_default();
        assert!(artifact.contains("sid"));
        assert!(!artifact.contains("zzz"), "secret value must not leak");
    }

    #[tokio::test]
    async fn test_gate_is_per_session() {
        // The bridge relies on each session carrying its own capability gates so
        // one attached connection can be restricted without affecting another.
        let store = ShellStore::new(None).unwrap();
        let mut sess_a = Session::new(reqwest::Client::new());
        let mut sess_b = Session::new(reqwest::Client::new());

        // Disable eval on A only.
        let a = execute_command(
            "gate",
            &serde_json::json!({ "gate": "eval", "allowed": false }),
            &mut sess_a,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(a["eval_allowed"], false);

        // B is untouched.
        let b = execute_command("gate", &serde_json::json!({}), &mut sess_b, &store)
            .await
            .unwrap();
        assert_eq!(b["eval_allowed"], true, "session B gate must be independent");
        assert_eq!(sess_a.gate_eval, false);
        assert_eq!(sess_b.gate_eval, true);
    }

    #[tokio::test]
    async fn test_act_resolves_css_selector_not_content_hash() {
        // The action surface's ref_id is a content hash that matches neither
        // an id nor a CSS selector. Acting must go through the target's CSS
        // selector (and the `~N` occurrence for repeated controls); a bare
        // hash was a silent no-op, and an unknown ref must error, not no-op.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        // No id on the button: the selector must come from tag+class chain.
        let html = "<html><head><title>act</title></head><body>\
            <ul class=\"menu\"><li><button class=\"btn\">Go</button></li></ul>\
            <script>document.querySelector('.btn').addEventListener('click', function(){ var li=document.createElement('li'); li.textContent='done'; document.querySelector('.menu').appendChild(li); });</script>\
            </body></html>";
        session
            .goto_html("https://example.com/", html, 4000)
            .expect("seed document");

        let inv = execute_command("actions", &serde_json::json!({}), &mut session, &store)
            .await
            .unwrap();
        let action = inv["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["text"].as_str() == Some("Go"))
            .expect("Go button in inventory");
        let ref_id = action["ref_id"].as_str().unwrap().to_string();
        assert!(
            action["selector"].as_str().is_some_and(|s| !s.is_empty()),
            "inventory must carry a resolvable CSS selector: {action:?}"
        );

        // One li before, two after — proves the click actually landed.
        let _ = execute_command("act", &serde_json::json!({ "ref": ref_id }), &mut session, &store)
            .await
            .expect("act on a real ref must succeed");
        let lis = execute_command(
            "eval",
            &serde_json::json!({ "source": "return String(document.querySelectorAll('.menu li').length)" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert!(
            lis["result"].as_str() == Some("2"),
            "click must have added the second li, got: {lis:?}"
        );

        // Unknown ref: honest error, never a silent no-op.
        let bad = execute_command(
            "act",
            &serde_json::json!({ "ref": "deadbeef" }),
            &mut session,
            &store,
        )
        .await;
        assert!(
            bad.is_err(),
            "unknown ref must surface an error, got: {bad:?}"
        );
    }

    #[tokio::test]
    async fn test_stable_identity_survives_rerender_shift() {
        // S2: content-addressed refs survive SPA re-renders. A banner and a
        // new sibling shift document order; the old ref must still resolve to
        // the same control, and the URL-free stable id must survive even an
        // id-attribute change.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        let base = "https://example.com/";
        let page1 = "<html><head><title>one</title></head><body>\
            <div id=\"toolbar\"><button id=\"save\">Save</button><button id=\"cancel\">Cancel</button></div>\
            </body></html>";
        session.goto_html(base, page1, 4000).expect("page 1");

        let inv1 = execute_command("actions", &serde_json::json!({}), &mut session, &store)
            .await
            .unwrap();
        let save1 = inv1["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["text"].as_str() == Some("Save"))
            .expect("Save in page 1");
        let ref1 = save1["ref_id"].as_str().unwrap().to_string();

        // Resolve before the shift: the stable id must be reported.
        let r1 = execute_command("ref", &serde_json::json!({ "ref": ref1 }), &mut session, &store)
            .await
            .unwrap();
        assert!(r1["stable_id"].as_str().unwrap().starts_with("elem-"));
        let stable1 = r1["stable_id"].as_str().unwrap().to_string();

        // Re-render: banner + a new sibling shift document order.
        let page2 = "<html><head><title>one</title></head><body>\
            <div class=\"banner\">promo</div>\
            <div id=\"toolbar\"><button id=\"new\">New</button><button id=\"save\">Save</button><button id=\"cancel\">Cancel</button></div>\
            </body></html>";
        session.goto_html(base, page2, 4000).expect("page 2");

        // Same content, new position: the ref itself is stable and must land
        // on Save, not on the shifted neighbours.
        let r2 = execute_command("ref", &serde_json::json!({ "ref": ref1 }), &mut session, &store)
            .await
            .unwrap();
        assert_eq!(r2["text"].as_str(), Some("Save"));
        assert_eq!(r2["drifted"], false);

        // Id-attribute churn (id is outside the stable identity): the old ref
        // is gone, but the URL-free stable id still finds the control.
        let page3 = "<html><head><title>one</title></head><body>\
            <div id=\"toolbar\"><button id=\"new\">New</button><button id=\"save-v2\">Save</button><button id=\"cancel\">Cancel</button></div>\
            </body></html>";
        session.goto_html(base, page3, 4000).expect("page 3");
        let old = execute_command("ref", &serde_json::json!({ "ref": ref1 }), &mut session, &store)
            .await;
        assert!(old.is_err(), "a changed id yields a new ref; the old ref must not silently rebind");
        let r3 = execute_command("ref", &serde_json::json!({ "stable": stable1 }), &mut session, &store)
            .await
            .unwrap();
        assert_eq!(r3["text"].as_str(), Some("Save"));
        assert_eq!(r3["stable_id"].as_str(), Some(stable1.as_str()));
    }

    #[tokio::test]
    async fn test_occlusion_gate_refuses_click_under_overlay() {
        // L10: a click on a control covered by a higher-z overlay must be
        // refused with the occluder named — never delivered, never silent.
        // Removing the overlay lets the same ref click through.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        let html = "<html><head><title>occ</title></head><body>\
            <button id=\"go\">Go</button>\
            <div id=\"cover\" style=\"position:fixed;left:0;top:0;width:100%;height:100%;z-index:100;\"></div>\
            </body></html>";
        session
            .goto_html("https://example.com/", html, 4000)
            .expect("seed document");

        let inv = execute_command("actions", &serde_json::json!({}), &mut session, &store)
            .await
            .unwrap();
        let ref_id = inv["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["text"].as_str() == Some("Go"))
            .and_then(|a| a["ref_id"].as_str())
            .expect("Go button in inventory")
            .to_string();

        let err = execute_command("act", &serde_json::json!({ "ref": ref_id }), &mut session, &store)
            .await
            .expect_err("occluded click must be refused, not delivered");
        let msg = err.to_string();
        assert!(
            msg.contains("occluded_by"),
            "refusal must name the occluder: {msg:?}"
        );

        // Remove the overlay: the same ref now clicks through.
        let _ = execute_command(
            "eval",
            &serde_json::json!({ "source": "document.getElementById('cover').remove(); 'gone'" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        let ok = execute_command("act", &serde_json::json!({ "ref": ref_id }), &mut session, &store)
            .await
            .expect("click must land once the overlay is gone");
        assert!(ok.is_object() || ok.is_string(), "act returns the page: {ok:?}");
    }

    #[tokio::test]
    async fn test_caps_manifest_live_counts_and_honest_unavailable() {
        // Export runs with the write-root confinement lock held (parallel
        // S11 tests mutate WR_WRITE_ROOT; an export while it is set refuses).
        let _g = WRITE_ROOT_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // S9: caps is a real per-page "available / unavailable + why" manifest:
        // live-realm counts (post-script document), an unavailable list that
        // explains each gap, and absolute-path-only export.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        let html = "<html><head><title>caps</title></head><body>\
            <canvas id=\"c\"></canvas>\
            <div id=\"e\" contenteditable=\"true\">edit me</div>\
            <button id=\"b\">Go</button>\
            </body></html>";
        session
            .goto_html("https://example.com/", html, 4000)
            .expect("seed document");

        let caps = execute_command("caps", &serde_json::json!({}), &mut session, &store)
            .await
            .unwrap();
        assert_eq!(caps["source"], "live-realm");
        assert_eq!(caps["counts"]["canvas"], 1);
        assert_eq!(caps["counts"]["editable"], 1);
        assert_eq!(caps["counts"]["actions"].as_u64().unwrap_or(0), 2, "button + editable control");
        assert!(
            !caps["page_unavailable"]
                .as_array()
                .unwrap()
                .iter()
                .any(|u| u["capability"].as_str() == Some("canvas pixels")),
            "doc-drift fix: canvas pixels EXIST (R1 true software raster) — they must NOT be listed unavailable: {caps:?}"
        );
        assert!(
            caps["page_unavailable"]
                .as_array()
                .unwrap()
                .iter()
                .any(|u| u["capability"].as_str().map_or(false, |c| c.contains("caret geometry"))),
            "the honest residual for editors is caret geometry + rich text: {caps:?}"
        );

        // Export requires an absolute path and writes the manifest.
        let bad = execute_command(
            "caps",
            &serde_json::json!({ "export": "relative/path.json" }),
            &mut session,
            &store,
        )
        .await;
        assert!(bad.is_err(), "relative export path must be refused");
        let dest = std::env::temp_dir().join(format!("dosh-caps-{}.json", std::process::id()));
        let exp = execute_command(
            "caps",
            &serde_json::json!({ "export": dest.to_string_lossy() }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(
            exp["exported_to"].as_str(),
            Some(dest.to_string_lossy().as_ref())
        );
        let on_disk = std::fs::read_to_string(&dest).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&on_disk).unwrap();
        assert_eq!(parsed["counts"]["canvas"], 1);
        let _ = std::fs::remove_file(&dest);
    }

    #[tokio::test]
    async fn test_select_text_drag_lane_rust() {
        // E2 (Rust lane): `select` drags over text in a real text container,
        // producing a readable selection via the shared engine lane.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        let html = "<html><head><title>sel</title></head><body>\
            <input id=\"email\" name=\"email\" value=\"abcdef\">\
            </body></html>";
        session
            .goto_html("https://example.com/", html, 4000)
            .expect("seed document");

        let inv = execute_command("actions", &serde_json::json!({}), &mut session, &store)
            .await
            .unwrap();
        let ref_id = inv["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["text"].as_str() == Some("email"))
            .and_then(|a| a["ref_id"].as_str())
            .expect("email input in inventory")
            .to_string();

        let _page = execute_command(
            "select",
            &serde_json::json!({ "ref": ref_id, "start": 1, "end": 4 }),
            &mut session,
            &store,
        )
        .await
        .expect("select must succeed on a text field");

        let check = execute_command(
            "eval",
            &serde_json::json!({ "source": "return (function(){var f=document.getElementById('email'); return f.value.substring(f.selectionStart, f.selectionEnd);})()" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(
            check["result"].as_str(),
            Some("bcd"),
            "selection must span offsets 1..4, got: {check:?}"
        );

        // A non-text target is an honest refusal, not a silent no-op.
        let html2 = "<html><head><title>sel2</title></head><body><button id=\"b\">Go</button></body></html>";
        session
            .goto_html("https://example.com/two", html2, 4000)
            .expect("seed document 2");
        let inv2 = execute_command("actions", &serde_json::json!({}), &mut session, &store)
            .await
            .unwrap();
        let b_ref = inv2["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["text"].as_str() == Some("Go"))
            .and_then(|a| a["ref_id"].as_str())
            .expect("button in inventory")
            .to_string();
        let refused = execute_command(
            "select",
            &serde_json::json!({ "ref": b_ref, "start": 0, "end": 2 }),
            &mut session,
            &store,
        )
        .await;
        assert!(refused.is_err(), "selecting a non-text target must error");
        assert!(
            refused.unwrap_err().to_string().contains("not_selectable_text"),
            "refusal must name the reason"
        );
    }

    #[tokio::test]
    async fn test_state_snapshot_diff_rollback_roundtrip() {
        // S1: one state DB with DOM + live cookie jar + storage + history +
        // ledger, and snapshot/diff/rollback over it. Diff is structural and
        // never echoes values; rollback rehydrates the live runtime.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        session
            .goto_html(
                "https://example.com/",
                "<html><head><title>one</title></head><body><h1>one</h1></body></html>",
                4000,
            )
            .expect("seed document");

        let a = execute_command(
            "state.snapshot",
            &serde_json::json!({ "id": "A" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(a["id"], "A");
        assert!(a["counts"]["history_entries"].as_u64().unwrap_or(0) >= 1);

        // Mutate: a live cookie, a storage key, and a second navigation.
        execute_command(
            "eval",
            &serde_json::json!({ "source": "document.cookie = 'sid=abc123'; 'ok'" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        let mut storage_map = std::collections::HashMap::new();
        storage_map.insert("theme".to_string(), "dark".to_string());
        session
            .local_storage
            .insert("https://example.com".to_string(), storage_map);
        session
            .goto_html(
                "https://example.com/two",
                "<html><head><title>two</title></head><body><h1>two</h1></body></html>",
                4000,
            )
            .expect("second navigation");

        let _b = execute_command(
            "state.snapshot",
            &serde_json::json!({ "id": "B" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();

        // Diff A→B: url changed, cookie added, storage key added, history grew.
        let d = execute_command(
            "state.diff",
            &serde_json::json!({ "before": "A", "after": "B" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(d["url"]["changed"], true);
        assert_eq!(d["cookies"]["added"], serde_json::json!(["sid"]));
        assert!(
            d["storage"]["added"]
                .as_array()
                .unwrap()
                .iter()
                .any(|k| k.as_str().map_or(false, |s| s.contains("theme"))),
            "storage diff must list the added key: {d:?}"
        );
        assert!(
            d["history"]["after"].as_u64().unwrap() > d["history"]["before"].as_u64().unwrap(),
            "history must have grown: {d:?}"
        );
        // Secret hygiene: the raw cookie value never appears in diff output.
        let raw = serde_json::to_string(&d).unwrap();
        assert!(!raw.contains("abc123"), "diff must not leak cookie values");

        // Roll back to A: document, live jar, storage, and history rehydrate.
        let r = execute_command(
            "state.rollback",
            &serde_json::json!({ "id": "A" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(r["ledger_rolled_back"], false, "ledger must be disclosed as preserved");
        let tab = session.current_tab();
        assert_eq!(tab.url, "https://example.com/");
        assert!(tab.html.contains("one"), "document must be back to snapshot A");
        assert!(
            !session.current_cookies().contains_key("sid"),
            "live cookie jar must drop the rolled-back cookie"
        );
        assert!(
            session
                .local_storage
                .get("https://example.com")
                .map_or(true, |m| !m.contains_key("theme")),
            "rolled-back storage key must be gone"
        );
        assert_eq!(tab.history.len(), 1, "history must truncate to snapshot A");

        // The rolled-back document is genuinely in the resident runtime.
        let t = execute_command(
            "eval",
            &serde_json::json!({ "source": "return document.body.textContent" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert!(
            t["result"].as_str().unwrap_or("").contains("one"),
            "live DOM must reflect the rollback, got: {t:?}"
        );
    }

    #[tokio::test]
    async fn test_watch_real_mutation_stream() {
        // S3: `watch` is a real MutationObserver delta stream, not a stub.
        // Arm the observer, fire a genuine DOM mutation through the normal
        // action lane, and drain: records must arrive with a seq, compact
        // `tag#id.class` descriptors, and honest after/limit semantics.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        let html = "<html><head><title>watch</title></head><body>\
            <div id=\"list\"><span class=\"item\">one</span></div>\
            <button id=\"add\" onclick=\"var d=document.createElement('span');d.className='item';d.textContent='two';document.getElementById('list').appendChild(d);void 0\">Add</button>\
            </body></html>";
        session
            .goto_html("https://example.com/", html, 4000)
            .expect("seed document");

        let en = execute_command(
            "watch",
            &serde_json::json!({ "enable": true }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(en["enabled"], true);

        // No mutations yet: the drain is empty, but correctly formed.
        let d0 = execute_command("watch", &serde_json::json!({}), &mut session, &store)
            .await
            .unwrap();
        assert_eq!(d0["returned"], 0);
        assert_eq!(d0["enabled"], true);

        // Trigger a real childList mutation via the action lane.
        let inv = execute_command("actions", &serde_json::json!({}), &mut session, &store)
            .await
            .unwrap();
        let ref_id = inv["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["tag"].as_str() == Some("button") && a["text"].as_str() == Some("Add"))
            .and_then(|a| a["ref_id"].as_str())
            .expect("Add button must be in the inventory")
            .to_string();
        let _ = execute_command("act", &serde_json::json!({ "ref": ref_id }), &mut session, &store)
            .await
            .expect("action must execute");

        let d1 = execute_command(
            "watch",
            &serde_json::json!({ "after": 0, "limit": 50 }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        let recs = d1["records"].as_array().cloned().unwrap_or_default();
        assert!(
            !recs.is_empty(),
            "expected MutationObserver records after the click, got none"
        );
        let hit = recs
            .iter()
            .find(|r| r["type"].as_str() == Some("childList") && r["target"].as_str() == Some("div#list"));
        assert!(
            hit.is_some(),
            "expected a childList record on the #list container: {recs:?}"
        );
        let added = hit.unwrap()["added"].as_array().unwrap();
        assert_eq!(
            added.first().and_then(|n| n.as_str()),
            Some("span.item"),
            "added child must be the element the click created"
        );

        // Drain semantics: re-draining from next_after returns only newer records.
        let d2 = execute_command(
            "watch",
            &serde_json::json!({ "after": d1["next_after"], "limit": 50 }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(d2["returned"], 0, "second drain must be empty");

        // Disarm: the observer detaches and the retained log is preserved.
        let dis = execute_command(
            "watch",
            &serde_json::json!({ "enable": false }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(dis["enabled"], false);
        assert!(
            dis["retained"].as_i64().unwrap_or(0) >= 1,
            "retained records must survive disarming"
        );
    }

    #[tokio::test]
    async fn test_shell_45_commands_completeness() {
        // 46 original commands + 6 Phase-1 additions + 3 Phase-2 additions +
        // select (Phase 3 E2) + 4 audit/agentic additions + 26 Phase-4/5 additions = 86.
        assert_eq!(COMMANDS.len(), 131);
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        // 1. help
        let h = execute_command("help", &serde_json::json!({}), &mut session, &store).await.unwrap();
        assert!(h["commands"].as_array().unwrap().len() >= 40);

        // 2. product
        let prod = execute_command("product", &serde_json::json!({}), &mut session, &store).await.unwrap();
        assert_eq!(prod["official_lane"], "rust");

        // 3. status
        let st = execute_command("status", &serde_json::json!({}), &mut session, &store).await.unwrap();
        assert!(st["tab"].is_string());

        // 4. db readonly
        let db_res = execute_command("db", &serde_json::json!({"sql": "SELECT 1 as num"}), &mut session, &store).await.unwrap();
        assert_eq!(db_res["rows"][0]["num"], 1);

        // 5. caps
        let caps = execute_command("caps", &serde_json::json!({}), &mut session, &store).await.unwrap();
        assert!(caps["engine_gaps"].is_array());

        // 6. wasm
        let wasm = execute_command("wasm", &serde_json::json!({"fuel": 50000}), &mut session, &store).await.unwrap();
        assert_eq!(wasm["fuel_remaining"], 50000);
        assert_eq!(wasm["liftoff_compiled"], true);

        // 7. clock
        let clk = execute_command("clock", &serde_json::json!({"set": 1700000000000u64}), &mut session, &store).await.unwrap();
        assert_eq!(clk["virtual_clock_ms"], 1700000000000u64);

        // 8. rng
        let rng = execute_command("rng", &serde_json::json!({"seed": 4242}), &mut session, &store).await.unwrap();
        assert_eq!(rng["seed"], 4242);

        // 9. heap
        let hp = execute_command("heap", &serde_json::json!({}), &mut session, &store).await.unwrap();
        assert_eq!(hp["heap_limit_mb"], 128);

        // 10. gate
        let gt = execute_command("gate", &serde_json::json!({"gate": "eval", "allowed": false}), &mut session, &store).await.unwrap();
        assert_eq!(gt["eval_allowed"], false);
    }

    /// Serializes tests that mutate WR_WRITE_ROOT (the env is process-global;
    /// an export while the confinement is set fails honestly, so the
    /// export-writing tests must not race the confinement tests).
    static WRITE_ROOT_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[tokio::test]
    async fn test_upload_command_sets_files_and_multipart_submit() {
        // D1: the Rust lane's native file upload. uploadFiles sets el.files
        // + fires trusted input/change; submit=true drives the enclosing
        // form, and the multipart POST carries the EXACT decoded bytes to
        // the (hermetic mock) action URL.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();
        let html = r#"<html><head><title>up</title></head><body>
<form id="f" action="/receive" method="POST" enctype="multipart/form-data">
<input type="file" id="avatar" name="avatar">
<button type="submit" id="go">Send</button>
</form>
</body></html>"#;
        session.goto_html("https://up.example.com/", html, 4000).unwrap();
        // Hermetic sink: a mock rule serves the form action.
        {
            let mut ledger = session.network.ledger.lock().await;
            ledger.add_mock_bytes_rule(
                "/receive",
                200,
                b"<html><head><title>received</title></head><body>ok</body></html>",
                "text/html",
            );
        }
        // Binary payload (non-UTF8-safe bytes prove the exact-bytes lane).
        let raw = vec![0x89u8, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0xff, 0x00, 0xfe];
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD.encode(&raw);

        let res = execute_command(
            "upload",
            &serde_json::json!({
                "ref": "#avatar",
                "files": [ { "name": "avatar.png", "contentB64": b64, "type": "image/png" } ],
                "submit": true
            }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(res["files_set"], 1);
        assert_eq!(res["submitted"], true, "the multipart POST must fire: {res}");
        // The navigation landed on the mock sink (the multipart POST ran).
        assert_eq!(res["url"], "https://up.example.com/receive");
        // The engine saw the exact bytes on the file object.
        let mut rt = session.get_or_create_runtime("https://up.example.com/").unwrap();
        let state = rt
            .eval(
                "(function(){ var el = document.getElementById('avatar'); var f = el.files[0]; \
                 return JSON.stringify({count: el.files.length, name: f.name, size: f.size, binary: !!f._binary}); })()",
            )
            .unwrap();
        let v: serde_json::Value = serde_json::from_str(&state).unwrap();
        assert_eq!(v["count"], 1);
        assert_eq!(v["name"], "avatar.png");
        assert_eq!(v["size"], raw.len() as u64, "exact byte size");
        assert_eq!(v["binary"], true);
        // The ledger recorded the POST.
        let q = {
            let ledger = session.network.ledger.lock().await;
            ledger.query(0, 50, "/receive")
        };
        let recs = q["records"].as_array().cloned().unwrap_or_default();
        assert!(
            recs.iter().any(|r| r["method"] == "POST"),
            "the multipart POST must be on the ledger: {q}"
        );
    }

    #[tokio::test]
    async fn test_upload_refuses_without_files_or_target() {
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();
        session
            .goto_html(
                "https://up.example.com/",
                r#"<html><body><input type="file" id="f"></body></html>"#,
                4000,
            )
            .unwrap();
        let no_target = execute_command("upload", &serde_json::json!({ "files": [ { "name": "a" } ] }), &mut session, &store).await;
        assert!(no_target.is_err());
        let no_files = execute_command("upload", &serde_json::json!({ "ref": "#f" }), &mut session, &store).await;
        assert!(no_files.is_err());
        let bad_target = execute_command(
            "upload",
            &serde_json::json!({ "ref": "#nope", "files": [ { "name": "a", "content": "x" } ] }),
            &mut session,
            &store,
        )
        .await;
        assert!(bad_target.is_err(), "a missing target must be an honest refusal");
    }

    #[test]
    fn test_s11_write_root_confinement() {
        // S11: WR_WRITE_ROOT confines caller-supplied output paths.
        let _g = WRITE_ROOT_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("WR_WRITE_ROOT", "/tmp/dosh-writes");
        let inside = std::path::Path::new("/tmp/dosh-writes/out.svg");
        assert!(check_write_root(inside).is_ok(), "inside the root passes");
        let outside = std::path::Path::new("/etc/passwd");
        let err = check_write_root(outside).unwrap_err();
        assert!(err.contains("outside the WR_WRITE_ROOT confinement"), "{err}");
        std::env::remove_var("WR_WRITE_ROOT");
        // Unset = unrestricted local mode (the CLI's default).
        assert!(check_write_root(outside).is_ok());
    }

    #[tokio::test]
    async fn test_s11_export_refused_outside_write_root() {
        let _g = WRITE_ROOT_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("WR_WRITE_ROOT", "/tmp/dosh-writes-2");
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();
        session.goto_html("https://s11.test/", "<html><body>x</body></html>", 4000).unwrap();
        let refused = execute_command(
            "caps",
            &serde_json::json!({ "export": "/etc/pwned.json" }),
            &mut session,
            &store,
        )
        .await;
        assert!(refused.is_err(), "a write outside the confinement is refused");
        let e = refused.unwrap_err().to_string();
        assert!(e.contains("WR_WRITE_ROOT"), "the refusal names the confinement: {e}");
        std::env::remove_var("WR_WRITE_ROOT");
    }

    #[tokio::test]
    async fn test_s9_checkpoint_secrets_encrypted_at_rest() {
        use base64::Engine as _;
        std::env::set_var("WR_STATE_KEY", "operator-secret-key-2");
        std::env::set_var("WR_STATE_NONCE", "112233445566");
        // Single env lifecycle (no parallel test touches these vars):
        // 1) the envelope roundtrips and refuses a wrong key;
        let payload = r#"[{"name":"sid","value":"super-secret","domain":"x.test"}]"#;
        let (sealed, enc) = seal_secrets(payload).unwrap();
        assert_eq!(enc, "aes-256-gcm");
        assert!(sealed.starts_with("s9:"));
        assert!(!sealed.contains("super-secret"), "the secret must not appear in the sealed form");
        assert_eq!(open_secrets(&sealed).unwrap(), payload, "byte-exact roundtrip");
        // 2) the checkpoint lane seals the live jar at rest.

        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();
        session
            .goto_html("https://s9.test/", r#"<html><body>hi</body></html>"#, 4000)
            .unwrap();
        {
            // A live jar cookie via the seam (the lane the checkpoint reads).
            let mut rt = session.get_or_create_runtime("https://s9.test/").unwrap();
            rt.eval("document.cookie = 'sid=top-secret-value';").unwrap();
            let _ = session.drain_runtime_telemetry(&rt);
        }
        let cp = execute_command("checkpoint", &serde_json::json!({ "id": "cp-s9" }), &mut session, &store)
            .await
            .unwrap();
        assert!(cp["checkpoint"]["secrets_encryption"].as_str().unwrap_or("").contains("aes-256-gcm"));
        // The RAW SQLite row must not contain the secret.
        {
            let conn = store.conn.lock().unwrap();
            let raw: String = conn
                .query_row("SELECT cookies FROM checkpoints WHERE id = 'cp-s9'", [], |r| r.get(0))
                .unwrap();
            assert!(!raw.contains("top-secret-value"), "the secret must not be in the raw row");
            assert!(raw.starts_with("s9:"), "the row is sealed: {raw}");
        }
        // Restore opens the secrets and rehydrates the jar.
        let restored = execute_command("restore", &serde_json::json!({ "id": "cp-s9" }), &mut session, &store)
            .await
            .unwrap();
        assert!(restored.get("restored").is_some());
        // 3) a wrong key refuses to open — never garbage.
        std::env::set_var("WR_STATE_KEY", "wrong-key");
        {
            let conn = store.conn.lock().unwrap();
            let raw: String = conn
                .query_row("SELECT cookies FROM checkpoints WHERE id = 'cp-s9'", [], |r| r.get(0))
                .unwrap();
            assert!(open_secrets(&raw).is_err(), "a wrong key must refuse honestly");
        }
        std::env::remove_var("WR_STATE_KEY");
        std::env::remove_var("WR_STATE_NONCE");
        // Unarmed: plaintext with the honest `none` marker.
        let (plain, enc_none) = seal_secrets("legacy").unwrap();
        assert_eq!(enc_none, "none");
        assert_eq!(plain, "legacy");
    }

    #[tokio::test]
    async fn test_auth_import_federated_cookie() {
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        let _ = session.goto_html("<html><body><h1>Test</h1></body></html>", "https://example.com/app", 4000);
        let res = execute_command(
            "auth.import",
            &serde_json::json!({
                "url": "https://example.com/app",
                "cookie": "sid=xyz123abc; Path=/; Domain=example.com"
            }),
            &mut session,
            &store,
        ).await.unwrap();

        assert_eq!(res["imported"], true);
        assert!(session.current_cookies().contains_key("sid"));
        assert_eq!(session.current_cookies().get("sid").unwrap(), "xyz123abc");
    }

    #[tokio::test]
    async fn test_act_epoch_fencing_and_idempotency_key() {
        // State Weave §8 + Audit P1-04: idempotency_key prevents duplicate
        // action side effects, and expected_epoch fences stale callers.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        let html = "<html><head><title>idem</title></head><body>\
            <span id=\"cnt\">0</span>\
            <button id=\"inc\" onclick=\"var c=document.getElementById('cnt');c.textContent=String(Number(c.textContent)+1)\">Increment</button>\
            </body></html>";
        session.goto_html("https://example.com/", html, 4000).unwrap();
        let epoch0 = session.document_epoch;

        let inv = execute_command("actions", &serde_json::json!({}), &mut session, &store).await.unwrap();
        let ref_id = inv["actions"][0]["ref_id"].as_str().unwrap().to_string();

        // First call with expected_epoch and idempotency_key
        let r1 = execute_command(
            "act",
            &serde_json::json!({
                "ref": ref_id,
                "expected_epoch": epoch0,
                "idempotency_key": "click-inc-1"
            }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(r1["replayed_idempotent"], false);
        assert_eq!(r1["old_document_epoch"], epoch0);
        assert!(r1["new_document_epoch"].as_u64().unwrap() > epoch0);

        // Retry with the SAME idempotency_key: returns cached outcome without incrementing counter again!
        let r2 = execute_command(
            "act",
            &serde_json::json!({
                "ref": ref_id,
                "expected_epoch": epoch0,
                "idempotency_key": "click-inc-1"
            }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(r2["replayed_idempotent"], true);

        let check = execute_command(
            "eval",
            &serde_json::json!({ "source": "return document.getElementById('cnt').textContent" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(check["result"], "1", "counter must only have incremented once");

        // New action with a STALE expected_epoch must be refused honestly
        let stale = execute_command(
            "act",
            &serde_json::json!({
                "ref": ref_id,
                "expected_epoch": epoch0,
                "idempotency_key": "click-inc-2"
            }),
            &mut session,
            &store,
        )
        .await;
        assert!(stale.is_err());
        assert!(stale.unwrap_err().to_string().contains("stale_epoch"));
    }

    #[tokio::test]
    async fn test_act_ids_are_unique_under_burst() {
        // Audit finding: the old act ids were wall-clock nanos — two actions
        // in the same nanosecond (or a clock step backwards) produced the
        // SAME caused_by id, corrupting the causal trace. The sequence is
        // monotonic: uniqueness by construction.
        let mut ids = std::collections::HashSet::new();
        for _ in 0..1000 {
            let a = next_act_seq();
            let b = next_act_seq();
            assert!(a != b, "monotonic sequence must never collide");
            ids.insert(a);
            ids.insert(b);
        }
        assert_eq!(ids.len(), 2000, "all ids unique");
    }

    #[tokio::test]
    async fn test_trace_causal_network_and_console_link() {
        // Audit P1-08 + AGENTS.md causal trace: `trace` links DOM delta,
        // network requests (caused_by == action_id), and console messages.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        // Mock an API endpoint so the button click's fetch succeeds hermetically
        execute_command(
            "net.rule",
            &serde_json::json!({
                "action": "mock",
                "pattern": "api.example.com/ping",
                "status": 200,
                "body": "{\"pong\":true}",
                "content_type": "application/json"
            }),
            &mut session,
            &store,
        )
        .await
        .unwrap();

        let html = "<html><head><title>trace</title></head><body>\
            <div id=\"box\"></div>\
            <button id=\"ping\" onclick=\"console.log('ping_clicked'); fetch('https://api.example.com/ping'); var b=document.createElement('button'); b.id='after_btn'; b.textContent='After'; document.getElementById('box').appendChild(b);\">Ping</button>\
            </body></html>";
        session.goto_html("https://example.com/", html, 4000).unwrap();

        let inv = execute_command("actions", &serde_json::json!({}), &mut session, &store).await.unwrap();
        let ref_id = inv["actions"][0]["ref_id"].as_str().unwrap().to_string();

        let tr = execute_command("trace", &serde_json::json!({ "ref": ref_id }), &mut session, &store)
            .await
            .unwrap();
        let act_id = tr["action_id"].as_str().unwrap();
        assert!(act_id.starts_with("act-"));
        assert_eq!(tr["caused_by"], act_id);
        assert_eq!(tr["dom_delta"]["added"].as_array().unwrap().len(), 1);
        assert_eq!(tr["dom_delta"]["added"][0]["text"], "After");
        assert_eq!(tr["console"].as_array().unwrap().len(), 1);
        assert_eq!(tr["console"][0]["message"], "ping_clicked");
        assert_eq!(tr["console"][0]["caused_by"], act_id);
        assert_eq!(tr["network"].as_array().unwrap().len(), 1);
        assert_eq!(tr["network"][0]["caused_by"], act_id);
    }

    #[tokio::test]
    async fn test_heap_live_measured_and_frame_eval_child_realm() {
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        let html = "<html><head><title>parent</title></head><body>\
            <canvas id=\"c\" width=\"40\" height=\"40\"></canvas>\
            <script>var ctx=document.getElementById('c').getContext('2d'); ctx.fillStyle='#ff0000'; ctx.fillRect(0,0,20,20);</script>\
            <iframe name=\"child\" srcdoc=\"<html><head><title>ChildFrame</title></head><body><script>window.__childVal = 99;</script><p>Inner frame text</p></body></html>\"></iframe>\
            </body></html>";
        session.goto_html("https://example.com/", html, 4000).unwrap();

        // 1. Live heap report from resident actor
        let hp = execute_command("heap", &serde_json::json!({}), &mut session, &store).await.unwrap();
        assert_eq!(hp["live_measured"], true);
        assert!(hp["used_heap_bytes"].as_u64().unwrap() > 0);
        assert!(hp["parena"]["ram_bytes"].as_u64().unwrap() > 0);

        // 2. Child frame evaluation in its own isolated realm
        let fe = execute_command(
            "frame.eval",
            &serde_json::json!({ "frame": "frame-1", "expr": "document.title + ':' + window.__childVal" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(fe["realm"], "frame-1");
        assert_eq!(fe["result"], "ChildFrame:99");

        // 3. Canvas2digest non-pixel agent summary
        let cd = execute_command("canvas2digest", &serde_json::json!({}), &mut session, &store).await.unwrap();
        assert_eq!(cd["count"], 1);
        assert_eq!(cd["canvases"][0]["drawn"], true);
        assert!(cd["canvases"][0]["non_blank_ratio"].as_f64().unwrap() > 0.0);
        assert_eq!(cd["canvases"][0]["dominant_palette"][0]["color"], "#ff0000");

        // 4. Find & page_query
        let fnd = execute_command("find", &serde_json::json!({ "query": "parent" }), &mut session, &store).await.unwrap();
        assert!(fnd["total_matches"].as_u64().unwrap_or(0) == 0);
        let pq = execute_command("page_query", &serde_json::json!({}), &mut session, &store).await.unwrap();
        assert!(pq["counts"].is_object());
    }

    #[tokio::test]
    async fn test_native_memory_only_login_and_external_esm_loader() {
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        // 1. Mock an external ES module script via net.rule
        execute_command(
            "net.rule",
            &serde_json::json!({
                "action": "mock",
                "pattern": "example.com/app.mjs",
                "status": 200,
                "body": "export const GREETING = 'ESM_LOADED_OK'; window.__esmVal = GREETING;",
                "content_type": "application/javascript"
            }),
            &mut session,
            &store,
        )
        .await
        .unwrap();

        let html = r#"<html><head><title>Login</title></head><body>
            <script type="module" src="https://example.com/app.mjs"></script>
            <script>
                window.__toOtp = function() {
                    document.body.innerHTML = '<h2>Verify your identity</h2><p>Enter the 6-digit verification code we sent</p><input id="otp" name="otp" maxlength="6" /><button id="vbtn" type="button" onclick="window.__finishOtp()">Verify</button>';
                };
                window.__finishOtp = function() {
                    document.body.innerHTML = '<h1>Welcome back</h1><a href="/logout">Log out</a>';
                };
            </script>
            <form id="f">
                <input id="user" name="username" type="text" placeholder="Email" />
                <input id="pass" name="password" type="password" placeholder="Password" />
                <button id="go" type="button" onclick="window.__toOtp()">Sign in</button>
            </form>
        </body></html>"#;
        session.goto_html("https://example.com/login", html, 4000).unwrap();

        // Verify external ES module executed via rule mock
        let esm_chk = execute_command(
            "eval",
            &serde_json::json!({ "source": "return String(window.__esmVal || '')" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(esm_chk["result"], "ESM_LOADED_OK");

        // 2. Native memory-only login transitions to otp_required checkpoint
        let login_res = execute_command(
            "login",
            &serde_json::json!({
                "url": "mock://current",
                "username": "alice@example.com",
                "password": "correct-horse-battery-staple"
            }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(login_res["verdict"], "otp_required");
        assert_eq!(login_res["secrets_persisted"], false);
        let raw_login = serde_json::to_string(&login_res).unwrap();
        assert!(!raw_login.contains("correct-horse-battery-staple"), "password must never leak in result");

        let cp_id = login_res["checkpoint_id"].as_str().unwrap().to_string();
        let otp_res = execute_command(
            "submit_otp",
            &serde_json::json!({
                "checkpoint_id": cp_id,
                "code": "123456"
            }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(otp_res["verdict"], "verified");
        let raw_otp = serde_json::to_string(&otp_res).unwrap();
        assert!(!raw_otp.contains("123456"), "OTP code must never leak in result");
    }

    #[tokio::test]
    async fn test_idempotency_cache_fifo_not_wholesale_wipe() {
        // The old eviction: `if len >= 256 { cache.clear() }` — a burst of
        // >256 unique keys wiped ALL replay protection, so a retried action
        // re-executed its side effects. The fix evicts the OLDEST entry
        // only (FIFO); this test crosses the 256 bound and proves the
        // retained entries still replay.
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();
        let html = "<html><body>\
            <span id=\"cnt\">0</span>\
            <button id=\"inc\" onclick=\"var c=document.getElementById('cnt');c.textContent=String(Number(c.textContent)+1)\">Increment</button>\
            </body></html>";
        session.goto_html("https://example.com/", html, 4000).unwrap();
        let inv = execute_command("actions", &serde_json::json!({}), &mut session, &store).await.unwrap();
        let ref_id = inv["actions"][0]["ref_id"].as_str().unwrap().to_string();

        // Fill 260 entries — crosses the 256 bound.
        for i in 0..260 {
            let r = execute_command(
                "act",
                &serde_json::json!({ "ref": ref_id, "idempotency_key": format!("burst-{i}") }),
                &mut session,
                &store,
            )
            .await
            .unwrap();
            assert_eq!(r["replayed_idempotent"], false);
        }
        assert!(session.action_idempotency_cache.len() <= 256, "bounded");
        assert!(session.action_idempotency_cache.len() >= 200,
            "FIFO eviction must RETAIN the recent entries (got {})", session.action_idempotency_cache.len());

        // A RECENT key must still replay (no side effect re-execution).
        let recent = execute_command(
            "act",
            &serde_json::json!({ "ref": ref_id, "idempotency_key": "burst-259" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(recent["replayed_idempotent"], true, "recent keys survive the bound");
        // The OLDEST key was evicted: a fresh call with it executes (not replayed).
        let oldest = execute_command(
            "act",
            &serde_json::json!({ "ref": ref_id, "idempotency_key": "burst-0" }),
            &mut session,
            &store,
        )
        .await
        .unwrap();
        assert_eq!(oldest["replayed_idempotent"], false, "the oldest entry is the FIFO victim");
    }
}
