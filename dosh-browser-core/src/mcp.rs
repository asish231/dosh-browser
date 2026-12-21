use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::session::Session;
use crate::shell::{execute_command, ShellStore};

/// The MCP revisions this server implements.
///
/// `initialize` ECHOES the client's requested revision when it appears here and
/// otherwise answers with the newest one supported — exactly what the spec
/// requires ("if the server does not support the requested version it MUST
/// respond with the latest version it supports"). A server that answers with a
/// revision the client does not implement must be disconnected by that client,
/// so a hardcoded string is not cosmetic: every client newer than 2024-11-05
/// asked for its own revision, was told 2024-11-05, and dropped the connection
/// during the handshake — which is why no coding CLI could use this server
/// while `tools/list` and `tools/call` worked perfectly when driven by hand.
pub const MCP_PROTOCOL_SUPPORTED: [&str; 3] = ["2024-11-05", "2025-03-26", "2025-06-18"];

/// Newest revision implemented. Advertised when the client's request cannot be
/// honoured, and used when a client omits `protocolVersion` entirely.
pub const MCP_PROTOCOL_VERSION: &str = MCP_PROTOCOL_SUPPORTED[MCP_PROTOCOL_SUPPORTED.len() - 1];

/// Pick the revision for this connection: the client's own when supported,
/// otherwise our newest.
pub fn negotiate_protocol_version(requested: Option<&str>) -> &'static str {
    match requested {
        Some(v) => MCP_PROTOCOL_SUPPORTED
            .iter()
            .find(|s| **s == v)
            .copied()
            .unwrap_or(MCP_PROTOCOL_VERSION),
        None => MCP_PROTOCOL_VERSION,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
}

pub fn get_tools_list() -> Value {
    json!([
        {
            "name": "browser_search",
            "description": "Search the web with automatic fallback across Bing, Google, DuckDuckGo, and Yahoo. Returns clean markdown hits.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Search query terms" },
                    "engine": { "type": "string", "description": "Search engine: auto (default), bing, google, ddg, yahoo, lite", "enum": ["auto", "bing", "google", "ddg", "yahoo", "lite"] },
                    "max_hits": { "type": "integer", "default": 8 }
                },
                "required": ["query"]
            }
        },
        {
            "name": "browser_navigate",
            "description": "Open a URL, execute client-side JavaScript in V8, auto-dismiss consent banners, and return the structured Page snapshot.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "The absolute HTTP/HTTPS URL to open" },
                    "max_chars": { "type": "integer", "default": 8000 }
                },
                "required": ["url"]
            }
        },
        {
            "name": "browser_click",
            "description": "Click an interactive element by reference ref (e.g. 'e1', 'e2') or navigate a link.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ref": { "type": "string", "description": "The element reference marker" },
                    "max_chars": { "type": "integer", "default": 8000 },
                    "stealth": { "type": "boolean", "default": false }
                },
                "required": ["ref"]
            }
        },
        {
            "name": "browser_type",
            "description": "Type text into an input field by ref using humanized keystroke cadence.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ref": { "type": "string", "description": "The input element reference" },
                    "text": { "type": "string", "description": "The text string to type into the field" },
                    "max_chars": { "type": "integer", "default": 8000 }
                },
                "required": ["ref", "text"]
            }
        },
        {
            "name": "browser_actions",
            "description": "List the full action surface of the current page: every reachable control.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "max_actions": { "type": "integer", "default": 200 }
                }
            }
        },
        {
            "name": "browser_shell",
                        "description": "Execute a dosh-browser terminal command.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "command": { "type": "string", "description": "Command string" },
                    "arguments": { "type": "object" }
                },
                "required": ["command"]
            }
        },
        {
            "name": "browser_login",
            "description": "Log in to a site using credentials with honest verification.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string" },
                    "username": { "type": "string" },
                    "password": { "type": "string" }
                },
                "required": ["url", "username", "password"]
            }
        },
        {
            "name": "browser_submit_otp",
            "description": "Submit a verification OTP code the user received.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "checkpoint_id": { "type": "string" },
                    "code": { "type": "string" }
                },
                "required": ["checkpoint_id", "code"]
            }
        },
        {
            "name": "browser_acd",
            "description": "Retrieve the full Agent Content Document (ACD 2.0) with micro-ML semantic classifications (ArticleBody, ProductCard, SearchResult), DOM tag provenance (CSS path & XPath), and clustered collections.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "max_blocks": { "type": "integer", "default": 200 }
                }
            }
        },
        {
            "name": "browser_query",
            "description": "Query semantic content blocks in the current page by term.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "term": { "type": "string", "description": "Search term" },
                    "limit": { "type": "integer", "default": 40 }
                },
                "required": ["term"]
            }
        },
        {
            "name": "browser_slice",
            "description": "Slice a range of content blocks by block ID (e.g. from 'b1' to 'b10').",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "start": { "type": "string", "description": "Starting block ID" },
                    "end": { "type": "string", "description": "Ending block ID" },
                    "limit": { "type": "integer", "default": 120 }
                }
            }
        },
        {
            "name": "browser_wasm",
            "description": "Inspect and control Liftoff WASM fuel traps, query remaining fuel, anti-tarpit state, and challenge exports.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "fuel": { "type": "integer", "description": "Set fuel units limit for Liftoff WASM execution" }
                }
            }
        },
        {
            "name": "browser_clock",
            "description": "Inspect and manipulate the deterministic virtual host clock.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "set": { "type": "integer", "description": "Set virtual clock timestamp in milliseconds" },
                    "advance": { "type": "integer", "description": "Advance virtual clock by milliseconds" }
                }
            }
        },
        {
            "name": "browser_gate",
            "description": "Inspect and toggle runtime capability gates: dynamic code generation (eval), Liftoff WASM, and network access.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "eval": { "type": "boolean", "description": "Enable or disable eval and Function constructor" },
                    "wasm": { "type": "boolean", "description": "Enable or disable WebAssembly execution" },
                    "net": { "type": "boolean", "description": "Enable or disable network access" }
                }
            }
        },
        {
            "name": "browser_heap",
            "description": "Report V8 128MB pruned heap statistics, allocated bytes, and GC policy.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "browser_page_eval",
            "description": "Evaluate a JavaScript expression in the live page's V8 context (the DevTools console). Returns a deep JSON-safe inspection of the result: objects, arrays, DOM nodes, Maps/Sets/typed arrays. Async: promise-returning expressions auto-resolve.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "expr": { "type": "string", "description": "JavaScript expression to evaluate in the page realm" }
                },
                "required": ["expr"]
            }
        },
        {
            "name": "browser_dom_tree",
            "description": "The Elements panel: a depth-bounded DOM outline from the live page (tag#id.class + text content, 400-node bound).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "selector": { "type": "string", "description": "CSS selector to root the tree at a subtree (optional)" }
                }
            }
        },
        {
            "name": "browser_dom_styles",
            "description": "Computed styles for an element (the Elements panel sidebar): display, flex, color, font, spacing, z-index.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "selector": { "type": "string", "description": "CSS selector for the element" }
                },
                "required": ["selector"]
            }
        },
        {
            "name": "browser_sources_list",
            "description": "The Sources panel: list every script and stylesheet the page loaded, from the sealed network ledger.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "browser_sources_get",
            "description": "Read a loaded source file's body by sealed record id. Optionally beautify JavaScript with the native formatter.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "integer", "description": "Record id from sources_list" },
                    "beautify": { "type": "boolean", "default": false, "description": "Pretty-print the source" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "browser_js_beautify",
            "description": "Structural JavaScript pretty-printer (tokens never renamed or reordered). Beautify inline source or a sealed record.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source": { "type": "string", "description": "Inline JavaScript source to beautify" },
                    "id": { "type": "integer", "description": "Or: sealed record id to beautify" }
                }
            }
        },
        {
            "name": "browser_net_search",
            "description": "The Network tab's filter box: full-text search across URLs, headers, and captured response bodies with excerpts.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "pattern": { "type": "string", "description": "Search pattern" },
                    "in": { "type": "string", "enum": ["all", "url", "headers", "bodies"], "default": "all" }
                },
                "required": ["pattern"]
            }
        },
        {
            "name": "browser_net_export",
            "description": "Export the network ledger as a standard HAR 1.2 file.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute output path" },
                    "include_bodies": { "type": "boolean", "default": false }
                },
                "required": ["path"]
            }
        },
        {
            "name": "browser_security_overview",
            "description": "The Security panel: transport fingerprint, HSTS, mixed-content count, cookie security flags for the live page.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "browser_idb",
            "description": "The Application panel's IndexedDB view: databases, stores, keys, and values from the live realm.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "max_entries": { "type": "integer", "default": 200 }
                }
            }
        },
        {
            "name": "browser_task_create",
            "description": "Create a durable task (tmux new-session): binds a goal to a live browser session with checkpoint lineage.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "goal": { "type": "string", "description": "What the task should accomplish" },
                    "name": { "type": "string", "description": "Human-readable task name" },
                    "url": { "type": "string", "description": "URL to open first (optional)" }
                },
                "required": ["goal"]
            }
        },
        {
            "name": "browser_task_attach",
            "description": "Attach to a task (tmux attach): restores the latest lineage checkpoint into this session and acquires the lease with a fresh fencing token. Works from any process.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Task ID" },
                    "holder": { "type": "string", "description": "Name of the attaching worker/model" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "browser_task_list",
            "description": "List all tasks with their status. Optionally filter by status (created/running/paused/completed/failed).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "status": { "type": "string", "enum": ["created", "running", "paused", "completed", "failed"] }
                }
            }
        },
        {
            "name": "browser_task_checkpoint",
            "description": "Save a lineage checkpoint of the current session into the task (tmux-resurrect).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Task ID" },
                    "note": { "type": "string", "description": "What was done since the last checkpoint" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "browser_task_status",
            "description": "Full task detail + live resource metrics: V8 heap, DOM bytes, timers, network records, wasm fuel.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Task ID" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "browser_task_complete",
            "description": "Mark a task completed with a result payload.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Task ID" },
                    "result": { "type": "string", "description": "The task's result/summary" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "browser_task_record",
            "description": "Flow recorder: start/stop capturing shell commands during a task, then save as a replayable skill.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Task ID" },
                    "action": { "type": "string", "enum": ["start", "stop", "status"], "description": "Recording action" }
                },
                "required": ["id", "action"]
            }
        },
        {
            "name": "browser_assist",
            "description": "Run the in-session DevTools agent walkthrough against the live page: inspects the live cookie jar, local/session storage keys, and discovered background APIs, then synthesizes a unified replay (cURL) command. Secrets are referenced by name only, never echoed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "goal": { "type": "string", "description": "What to collect or investigate, e.g. 'collect all tokens for this chat API'" }
                }
            }
        },
        {
            "name": "browser_video",
            "description": "Download a video from a legitimate platform (direct media URL, HLS/DASH manifest, or platform page). Streams through the session transport (cookies honored), hashes the output (sha256), refuses DRM subscription services and known piracy mirrors. Absent yt-dlp is reported as a missing capability, never faked.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "Video URL: direct media file, HLS/DASH manifest, or platform page URL" },
                    "dest_dir": { "type": "string", "description": "Absolute destination directory for the download" },
                    "format": { "type": "string", "description": "Preferred format (e.g. mp4)" },
                    "max_bytes": { "type": "integer", "description": "Optional byte cap for the download" },
                    "timeout": { "type": "integer", "description": "Optional timeout in seconds" }
                },
                "required": ["url"]
            }
        },
        {
            "name": "browser_video_stream",
            "description": "Parse an HLS/DASH video manifest: lists variants, resolutions, and segments; optionally downloads segments (byte-exact MPEG-TS, sha256-hashed).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "The HLS (.m3u8) or DASH (.mpd) manifest URL" },
                    "download": { "type": "boolean", "description": "Download the segments (default false)" },
                    "max_segments": { "type": "integer", "description": "Cap on segments to download" },
                    "dest_dir": { "type": "string", "description": "Absolute destination directory for segments" }
                },
                "required": ["url"]
            }
        },
        {
            "name": "browser_video_capture",
            "description": "Monitor a loaded page's network traffic for video streams: finds HLS/DASH manifests, media segments, and video files the page actually requested (byte-exact capture, sha256-hashed).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "Page URL to open and monitor (default: the current tab)" },
                    "download": { "type": "boolean", "description": "Download the discovered streams (default false)" },
                    "dest_dir": { "type": "string", "description": "Absolute destination directory" }
                }
            }
        },
        {
            "name": "browser_video_transcript",
            "description": "Download a video's transcript/subtitles when the platform serves them.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "Video URL" }
                },
                "required": ["url"]
            }
        },
        {
            "name": "browser_screenshot",
            "description": "Save the engine's computed layout as an SVG diagram: real boxes, colors, text, drawn-canvas pixels embedded as spec-complete PNG data URLs, top-layer/::backdrop rendering. Honest limits: Latin-only text metrics, URL images not inlined, type=hidden paints nothing, passwords paint dots.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dest_dir": { "type": "string", "description": "Absolute destination directory for the SVG file" },
                    "frame": { "type": "boolean", "description": "Include frame layout regions (default false)" }
                }
            }
        },
        {
            "name": "browser_console",
            "description": "The Console panel: per-realm console entries (log/info/warn/error) with caused_by links to the actions that produced them. Filters by level, paginates with after/limit.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "after": { "type": "integer", "description": "Return entries after this index" },
                    "level": { "type": "string", "enum": ["log", "info", "warn", "error"], "description": "Minimum level filter" },
                    "limit": { "type": "integer", "description": "Max entries to return" }
                }
            }
        },
        {
            "name": "browser_cookies",
            "description": "The live cookie jar for the current session (read from the resident runtime, not stale response headers). values=raw returns full values for inspection; default redacts.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "values": { "type": "string", "enum": ["raw"], "description": "Pass 'raw' to include full cookie values" }
                }
            }
        },
        {
            "name": "browser_report_limitation",
            "description": "File a capability limitation in DOSH's self-improvement ledger (~/.dosh/limitations/): one markdown file per issue, new sightings appended with date and evidence. Use it whenever DOSH cannot do something a real browser would — report what you expected, what actually happened, and the output that proves it. Same-title reports append to the same file; distinct issues create new files.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "One-line summary of the limitation (identical titles append to the same issue file)" },
                    "category": { "type": "string", "enum": ["capability-gap", "engine-bug", "fidelity-gap", "network", "dom", "js-engine", "other"], "description": "What kind of gap this is" },
                    "url": { "type": "string", "description": "The URL where it surfaced, if any" },
                    "expected": { "type": "string", "description": "What a real browser does here" },
                    "actual": { "type": "string", "description": "What DOSH did instead" },
                    "evidence": { "type": "string", "description": "The command output / console / stack that proves it" },
                    "reported_by": { "type": "string", "description": "Your agent/CLI name, so the report is attributable" }
                },
                "required": ["title"]
            }
        },
        {
            "name": "browser_limitations",
            "description": "Read DOSH's capability-limitation ledger: the index of every open issue plus the markdown of each issue file, so agents can check known gaps instead of re-reporting them.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "browser_caps",
            "description": "Per-page capability manifest: live counts of controls/frames/dialogs/tabs plus every unavailable capability WITH its reason — the honest 'what can I do here' surface. The agent never plans against invisible gaps.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "browser_watch",
            "description": "The real mutation stream: arm a host-side MutationObserver on the current document (enable=true), then drain DOM deltas (after/limit) instead of re-reading pages. Records are host-side only and reset on navigation.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "enable": { "type": "boolean", "description": "true: arm the observer; false: disconnect (retained records stay)" },
                    "after": { "type": "integer", "description": "Drain records after this index" },
                    "limit": { "type": "integer", "description": "Max records to return" }
                }
            }
        },
        {
            "name": "browser_wait",
            "description": "Wait for a condition on the live page: URL substring, page text, an action ref, or network idle — timeout-bounded (default 5s, max 30s). Pumps timers and drains appended scripts while waiting (challenge continuations and SPA hydration complete).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "Wait until the tab URL contains this substring" },
                    "text": { "type": "string", "description": "Wait until the page HTML contains this text" },
                    "ref": { "type": "string", "description": "Wait until this action ref exists on the page" },
                    "timeout": { "type": "number", "description": "Seconds before giving up (default 5, max 30)" }
                }
            }
        }
    ])
}

pub async fn handle_mcp_message(
    req: JsonRpcRequest,
    session: &Arc<Mutex<Session>>,
    store: &Arc<ShellStore>,
) -> Option<JsonRpcResponse> {
    let id = req.id;
    match req.method.as_str() {
        "initialize" => {
            let requested = req
                .params
                .as_ref()
                .and_then(|p| p.get("protocolVersion"))
                .and_then(|v| v.as_str());
            let version = negotiate_protocol_version(requested);
            Some(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id,
                result: Some(json!({
                    "protocolVersion": version,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "dosh-browser-core",
                        "version": "1.0.0"
                    }
                })),
                error: None,
            })
        }
        /* Liveness. Clients send `ping` as a keepalive and treat silence as a
           dead server, so it must be answered — an empty result is the spec's
           reply. */
        "ping" => Some(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(json!({})),
            error: None,
        }),
        /* Capability probes. This server advertises only `tools`, but clients
           ask about the other primitives at startup; answering with an empty
           list is the spec's "capability not present" answer, while
           method-not-found (the old behaviour) makes some clients log a
           startup error and mark the server unhealthy. */
        "prompts/list" => Some(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(json!({ "prompts": [] })),
            error: None,
        }),
        "resources/list" => Some(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(json!({ "resources": [] })),
            error: None,
        }),
        "resources/templates/list" => Some(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(json!({ "resourceTemplates": [] })),
            error: None,
        }),
        "logging/setLevel" => Some(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(json!({})),
            error: None,
        }),
        "notifications/cancelled" => None,
        "notifications/initialized" => None,
        "tools/list" => Some(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(json!({
                "tools": get_tools_list()
            })),
            error: None,
        }),
        "tools/call" => {
            let params = req.params.unwrap_or(Value::Null);
            let name = params["name"].as_str().unwrap_or("");
            let arguments = &params["arguments"];
            // S14 (argument plumbing): the tool arms below read params.get(...)
            // — with `params` bound to the OUTER {name, arguments} envelope those
            // reads returned None and every argumented tool silently received
            // empty strings (page.eval's expr, video's url, ...). Shadowing
            // params with the arguments object fixes every arm in one line;
            // `name` was already extracted above.
            let params = arguments;

            // S13 remediation: the match now yields Result<String, String>.
            // Ok = tool output (normal content); Err = tool failure
            // (returned as a result with isError:true per the MCP spec);
            // Err with the UNKNOWN sentinel = a tool name that is neither
            // advertised nor routable → JSON-RPC -32601, never the shell.
            // The old fallthrough let ANY unknown name reach the full
            // 86-command shell (cookie injection, gate flips, skillion
            // installs) through a surface that advertises 16 tools.
            const UNKNOWN_TOOL: &str = "__mcp_unknown_tool__:";
            let outcome: Result<String, String> = match name {
                "browser_navigate" => {
                    let url = arguments["url"].as_str().unwrap_or("");
                    let max_chars = arguments["max_chars"].as_u64().unwrap_or(8000) as usize;
                    let mut sess = session.lock().await;
                    sess.goto(url, max_chars)
                        .await
                        .map(|p| p.view)
                        .map_err(|e| format!("Error navigating: {}", e))
                }
                "browser_search" => {
                    let mut args_map: std::collections::HashMap<String, Value> = match arguments {
                        Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                        _ => std::collections::HashMap::new(),
                    };
                    if !args_map.contains_key("q") {
                        if let Some(query) = args_map.get("query") {
                            args_map.insert("q".to_string(), query.clone());
                        }
                    }
                    crate::dispatch::invoke(session.clone(), "browser_search", &args_map)
                        .await
                        .map(|res| res.get("view").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| res.to_string()))
                        .map_err(|e| format!("Search error: {}", e))
                }
                "browser_read" => {
                    let args_map: std::collections::HashMap<String, Value> = match arguments {
                        Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                        _ => std::collections::HashMap::new(),
                    };
                    crate::dispatch::invoke(session.clone(), "browser_read", &args_map)
                        .await
                        .map(|res| res.get("view").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| res.to_string()))
                        .map_err(|e| format!("Read error: {}", e))
                }
                "browser_goto" => {
                    let args_map: std::collections::HashMap<String, Value> = match arguments {
                        Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                        _ => std::collections::HashMap::new(),
                    };
                    crate::dispatch::invoke(session.clone(), "browser_goto", &args_map)
                        .await
                        .map(|res| res.get("view").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| res.to_string()))
                        .map_err(|e| format!("Goto error: {}", e))
                }
                "browser_click" => {
                    let r = arguments["ref"].as_str().unwrap_or("");
                    let mut sess = session.lock().await;
                    let mut args = json!({ "ref": r });
                    if let Some(ep) = arguments.get("expected_epoch") {
                        args["expected_epoch"] = ep.clone();
                    }
                    if let Some(ik) = arguments.get("idempotency_key") {
                        args["idempotency_key"] = ik.clone();
                    }
                    execute_command("act", &args, &mut sess, store)
                        .await
                        .map(|res| res.to_string())
                        .map_err(|e| format!("Error clicking {}: {}", r, e))
                }
                "browser_type" => {
                    let r = arguments["ref"].as_str().unwrap_or("");
                    let text = arguments["text"].as_str().unwrap_or("");
                    let mut sess = session.lock().await;
                    let mut args = json!({ "ref": r, "text": text });
                    if let Some(ep) = arguments.get("expected_epoch") {
                        args["expected_epoch"] = ep.clone();
                    }
                    if let Some(ik) = arguments.get("idempotency_key") {
                        args["idempotency_key"] = ik.clone();
                    }
                    execute_command("act", &args, &mut sess, store)
                        .await
                        .map(|res| res.to_string())
                        .map_err(|e| format!("Error typing into {}: {}", r, e))
                }
                "browser_actions" => {
                    let sess = session.lock().await;
                    let max_actions = arguments["max_actions"].as_u64().unwrap_or(200) as usize;
                    let targets = crate::actions::extract_actions(&sess.current_tab().html, &sess.current_tab().url, max_actions);
                    Ok(serde_json::to_string_pretty(&targets).unwrap_or_default())
                }
                "browser_acd" => {
                    let sess = session.lock().await;
                    let tab = sess.current_tab();
                    let max_blocks = arguments["max_blocks"].as_u64().unwrap_or(200) as usize;
                    let title = tab.page().map(|p| p.title).unwrap_or_default();
                    let acd = crate::acd::build_acd(&tab.url, &title, &tab.html, &[], &[], &[], &serde_json::json!({}), max_blocks);
                    Ok(serde_json::to_string_pretty(&acd).unwrap_or_default())
                }
                "browser_query" => {
                    let sess = session.lock().await;
                    let tab = sess.current_tab();
                    let term = arguments["term"].as_str().unwrap_or("");
                    let limit = arguments["limit"].as_u64().unwrap_or(40) as usize;
                    let title = tab.page().map(|p| p.title).unwrap_or_default();
                    let acd = crate::acd::build_acd(&tab.url, &title, &tab.html, &[], &[], &[], &serde_json::json!({}), 400);
                    let results = crate::acd::query_acd(&acd, term, limit);
                    Ok(serde_json::to_string_pretty(&results).unwrap_or_default())
                }
                "browser_slice" => {
                    let sess = session.lock().await;
                    let tab = sess.current_tab();
                    let start = arguments["start"].as_str().unwrap_or("");
                    let end = arguments["end"].as_str().unwrap_or("");
                    let limit = arguments["limit"].as_u64().unwrap_or(120) as usize;
                    let title = tab.page().map(|p| p.title).unwrap_or_default();
                    let acd = crate::acd::build_acd(&tab.url, &title, &tab.html, &[], &[], &[], &serde_json::json!({}), 400);
                    crate::acd::slice_acd(&acd, start, end, limit)
                        .map(|results| serde_json::to_string_pretty(&results).unwrap_or_default())
                        .map_err(|e| format!("Slice error: {}", e))
                }
                "browser_shell" => {
                    let cmd = arguments["command"].as_str().unwrap_or("help");
                    let sub_args = &arguments["arguments"];
                    let mut sess = session.lock().await;
                    execute_command(cmd, sub_args, &mut sess, store)
                        .await
                        .map(|res| res.to_string())
                        .map_err(|e| format!("Shell error: {}", e))
                }
                "browser_wasm" => {
                    let mut sess = session.lock().await;
                    execute_command("wasm", arguments, &mut sess, store)
                        .await
                        .map(|res| serde_json::to_string_pretty(&res).unwrap_or_default())
                        .map_err(|e| format!("WASM error: {}", e))
                }
                "browser_clock" => {
                    let mut sess = session.lock().await;
                    execute_command("clock", arguments, &mut sess, store)
                        .await
                        .map(|res| serde_json::to_string_pretty(&res).unwrap_or_default())
                        .map_err(|e| format!("Clock error: {}", e))
                }
                "browser_gate" => {
                    let mut sess = session.lock().await;
                    execute_command("gate", arguments, &mut sess, store)
                        .await
                        .map(|res| serde_json::to_string_pretty(&res).unwrap_or_default())
                        .map_err(|e| format!("Gate error: {}", e))
                }
                "browser_heap" => {
                    let mut sess = session.lock().await;
                    execute_command("heap", arguments, &mut sess, store)
                        .await
                        .map(|res| serde_json::to_string_pretty(&res).unwrap_or_default())
                        .map_err(|e| format!("Heap error: {}", e))
                }
                                "browser_page_eval" => {
                    let expr = params.get("expr").and_then(|v| v.as_str()).unwrap_or_default();
                    let args = json!({ "expr": expr });
                    let mut sess = session.lock().await;
                    execute_command("page.eval", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_dom_tree" => {
                    let selector = params.get("selector").and_then(|v| v.as_str()).unwrap_or_default();
                    let args = json!({ "selector": selector });
                    let mut sess = session.lock().await;
                    execute_command("dom.tree", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_dom_styles" => {
                    let selector = params.get("selector").and_then(|v| v.as_str()).unwrap_or_default();
                    let args = json!({ "selector": selector });
                    let mut sess = session.lock().await;
                    execute_command("dom.styles", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_sources_list" => {
                    let mut sess = session.lock().await;
                    execute_command("sources.list", &json!({}), &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_sources_get" => {
                    let id = params.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                    let beautify = params.get("beautify").and_then(|v| v.as_bool()).unwrap_or(false);
                    let args = json!({ "id": id, "beautify": beautify });
                    let mut sess = session.lock().await;
                    execute_command("sources.get", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_js_beautify" => {
                    let source = params.get("source").and_then(|v| v.as_str());
                    let id = params.get("id").and_then(|v| v.as_u64());
                    let mut args = json!({});
                    if let Some(s) = source { args["source"] = json!(s); }
                    if let Some(i) = id { args["id"] = json!(i); }
                    let mut sess = session.lock().await;
                    execute_command("js.beautify", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_net_search" => {
                    let pattern = params.get("pattern").and_then(|v| v.as_str()).unwrap_or_default();
                    let where_in = params.get("in").and_then(|v| v.as_str()).unwrap_or("all");
                    let args = json!({ "pattern": pattern, "in": where_in });
                    let mut sess = session.lock().await;
                    execute_command("net.search", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_net_export" => {
                    let path = params.get("path").and_then(|v| v.as_str()).unwrap_or_default();
                    let bodies = params.get("include_bodies").and_then(|v| v.as_bool()).unwrap_or(false);
                    let args = json!({ "path": path, "include_bodies": bodies });
                    let mut sess = session.lock().await;
                    execute_command("net.export", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_security_overview" => {
                    let mut sess = session.lock().await;
                    execute_command("security.overview", &json!({}), &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_idb" => {
                    let max = params.get("max_entries").and_then(|v| v.as_u64()).unwrap_or(200);
                    let args = json!({ "max_entries": max });
                    let mut sess = session.lock().await;
                    execute_command("idb", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_task_create" => {
                    let goal = params.get("goal").and_then(|v| v.as_str()).unwrap_or_default();
                    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let url = params.get("url").and_then(|v| v.as_str());
                    let args = json!({ "goal": goal, "name": name, "url": url });
                    let mut sess = session.lock().await;
                    execute_command("task.create", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_task_attach" => {
                    let id = params.get("id").and_then(|v| v.as_str()).unwrap_or_default();
                    let holder = params.get("holder").and_then(|v| v.as_str()).unwrap_or("mcp-agent");
                    let args = json!({ "id": id, "holder": holder });
                    let mut sess = session.lock().await;
                    execute_command("task.attach", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_task_list" => {
                    let status = params.get("status").and_then(|v| v.as_str());
                    let args = json!({ "status": status });
                    let mut sess = session.lock().await;
                    execute_command("task.list", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_task_checkpoint" => {
                    let id = params.get("id").and_then(|v| v.as_str()).unwrap_or_default();
                    let note = params.get("note").and_then(|v| v.as_str()).unwrap_or("");
                    let args = json!({ "id": id, "note": note });
                    let mut sess = session.lock().await;
                    execute_command("task.checkpoint", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_task_status" => {
                    let id = params.get("id").and_then(|v| v.as_str()).unwrap_or_default();
                    let args = json!({ "id": id });
                    let mut sess = session.lock().await;
                    execute_command("task.status", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_task_complete" => {
                    let id = params.get("id").and_then(|v| v.as_str()).unwrap_or_default();
                    let result = params.get("result").and_then(|v| v.as_str()).unwrap_or("");
                    let args = json!({ "id": id, "result": result });
                    let mut sess = session.lock().await;
                    execute_command("task.complete", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_task_record" => {
                    let id = params.get("id").and_then(|v| v.as_str()).unwrap_or_default();
                    let action = params.get("action").and_then(|v| v.as_str()).unwrap_or("status");
                    let args = json!({ "id": id, "action": action });
                    let mut sess = session.lock().await;
                    execute_command("task.record", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_assist" => {
                    let mut sess = session.lock().await;
                    let goal = arguments.get("goal").cloned().unwrap_or(json!("inspect this page and collect tokens"));
                    let args = json!({ "goal": goal });
                    execute_command("assist", &args, &mut sess, store)
                        .await
                        .map(|res| serde_json::to_string_pretty(&res).unwrap_or_default())
                        .map_err(|e| format!("Assist error: {}", e))
                }
                "browser_video" => {
                    let url = params.get("url").and_then(|v| v.as_str()).unwrap_or_default();
                    let mut args = json!({ "url": url });
                    if let Some(d) = params.get("dest_dir").and_then(|v| v.as_str()) { args["dest_dir"] = json!(d); }
                    if let Some(f) = params.get("format").and_then(|v| v.as_str()) { args["format"] = json!(f); }
                    if let Some(m) = params.get("max_bytes").and_then(|v| v.as_u64()) { args["max_bytes"] = json!(m); }
                    if let Some(t) = params.get("timeout").and_then(|v| v.as_u64()) { args["timeout"] = json!(t); }
                    let mut sess = session.lock().await;
                    execute_command("video", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_video_stream" => {
                    let url = params.get("url").and_then(|v| v.as_str()).unwrap_or_default();
                    let mut args = json!({ "url": url });
                    if let Some(d) = params.get("download").and_then(|v| v.as_bool()) { args["download"] = json!(d); }
                    if let Some(m) = params.get("max_segments").and_then(|v| v.as_u64()) { args["max_segments"] = json!(m); }
                    if let Some(dd) = params.get("dest_dir").and_then(|v| v.as_str()) { args["dest_dir"] = json!(dd); }
                    let mut sess = session.lock().await;
                    execute_command("video.stream", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_video_capture" => {
                    let mut args = json!({});
                    if let Some(u) = params.get("url").and_then(|v| v.as_str()) { args["url"] = json!(u); }
                    if let Some(d) = params.get("download").and_then(|v| v.as_bool()) { args["download"] = json!(d); }
                    if let Some(dd) = params.get("dest_dir").and_then(|v| v.as_str()) { args["dest_dir"] = json!(dd); }
                    let mut sess = session.lock().await;
                    execute_command("video.capture", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_video_transcript" => {
                    let url = params.get("url").and_then(|v| v.as_str()).unwrap_or_default();
                    let args = json!({ "url": url });
                    let mut sess = session.lock().await;
                    execute_command("video.transcript", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_screenshot" => {
                    let mut args = json!({});
                    if let Some(d) = params.get("dest_dir").and_then(|v| v.as_str()) { args["dest_dir"] = json!(d); }
                    if let Some(f) = params.get("frame").and_then(|v| v.as_bool()) { args["frame"] = json!(f); }
                    let mut sess = session.lock().await;
                    execute_command("screenshot", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_console" => {
                    let mut args = json!({});
                    if let Some(a) = params.get("after").and_then(|v| v.as_i64()) { args["after"] = json!(a); }
                    if let Some(l) = params.get("level").and_then(|v| v.as_str()) { args["level"] = json!(l); }
                    if let Some(m) = params.get("limit").and_then(|v| v.as_u64()) { args["limit"] = json!(m); }
                    let mut sess = session.lock().await;
                    execute_command("console", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_cookies" => {
                    let mut args = json!({});
                    if let Some(v) = params.get("values").and_then(|v| v.as_str()) { args["values"] = json!(v); }
                    let mut sess = session.lock().await;
                    execute_command("cookies", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_report_limitation" => {
                    // Self-improvement ledger: the agent files what DOSH could
                    // not do, with the evidence that proves it. One markdown
                    // file per issue under ~/.dosh/limitations/, new sightings
                    // appended to the same file.
                    let rep = crate::limitations::LimitationReport {
                        title: arguments["title"].as_str().unwrap_or("").to_string(),
                        category: arguments["category"].as_str().unwrap_or("capability-gap").to_string(),
                        url: arguments["url"].as_str().unwrap_or("").to_string(),
                        expected: arguments["expected"].as_str().unwrap_or("").to_string(),
                        actual: arguments["actual"].as_str().unwrap_or("").to_string(),
                        evidence: arguments["evidence"].as_str().unwrap_or("").to_string(),
                        reported_by: arguments["reported_by"].as_str().unwrap_or("").to_string(),
                    };
                    crate::limitations::report(&rep)
                        .map(|out| {
                            serde_json::json!({
                                "file": out.file,
                                "created": out.created,
                                "reports": out.reports,
                                "index": out.index,
                                "note": if out.created {
                                    "New limitation file created in the DOSH ledger"
                                } else {
                                    "Appended to the existing limitation file (recurring issue)"
                                }
                            })
                            .to_string()
                        })
                        .map_err(|e| format!("Limitation report error: {}", e))
                }
                "browser_limitations" => {
                    // Read the ledger: the index plus each open issue file, so
                    // an agent can see known gaps before assuming a page bug.
                    let dir = crate::limitations::limitations_dir();
                    let mut out = serde_json::Map::new();
                    out.insert("dir".to_string(), json!(dir.to_string_lossy()));
                    match std::fs::read_to_string(dir.join("INDEX.md")) {
                        Ok(idx) => { out.insert("index".to_string(), json!(idx)); }
                        Err(_) => { out.insert("index".to_string(), json!("(no limitations recorded yet)")); }
                    }
                    let mut files: Vec<String> = Vec::new();
                    if let Ok(rd) = std::fs::read_dir(&dir) {
                        let mut names: Vec<String> = rd
                            .filter_map(|e| e.ok())
                            .map(|e| e.file_name().to_string_lossy().to_string())
                            .filter(|n| n.ends_with(".md") && n != "README.md" && n != "INDEX.md")
                            .collect();
                        names.sort();
                        for n in names {
                            if let Ok(t) = std::fs::read_to_string(dir.join(&n)) {
                                files.push(format!("--- {} ---\n{}", n, t));
                            }
                        }
                    }
                    out.insert("issues".to_string(), json!(files));
                    Ok(serde_json::to_string_pretty(&Value::Object(out)).unwrap_or_default())
                }
                "browser_caps" => {
                    let mut sess = session.lock().await;
                    execute_command("caps", &json!({}), &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_watch" => {
                    let mut args = json!({});
                    if let Some(e) = params.get("enable").and_then(|v| v.as_bool()) { args["enable"] = json!(e); }
                    if let Some(a) = params.get("after").and_then(|v| v.as_i64()) { args["after"] = json!(a); }
                    if let Some(l) = params.get("limit").and_then(|v| v.as_u64()) { args["limit"] = json!(l); }
                    let mut sess = session.lock().await;
                    execute_command("watch", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                "browser_wait" => {
                    let mut args = json!({});
                    if let Some(u) = params.get("url").and_then(|v| v.as_str()) { args["url"] = json!(u); }
                    if let Some(t) = params.get("text").and_then(|v| v.as_str()) { args["text"] = json!(t); }
                    if let Some(r) = params.get("ref").and_then(|v| v.as_str()) { args["ref"] = json!(r); }
                    if let Some(to) = params.get("timeout").and_then(|v| v.as_f64()) { args["timeout"] = json!(to); }
                    let mut sess = session.lock().await;
                    execute_command("wait", &args, &mut sess, &store).await
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .map_err(|e| e.to_string())
                }
                _ => {
                    if name.starts_with("browser_") {
                        // Canonical closed router: unknown browser_* names
                        // error there ("unknown tool").
                        let args_map: std::collections::HashMap<String, Value> = match arguments {
                            Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                            _ => std::collections::HashMap::new(),
                        };
                        crate::dispatch::invoke(session.clone(), name, &args_map)
                            .await
                            .map(|res| serde_json::to_string_pretty(&res).unwrap_or_default())
                            .map_err(|e| format!("Dispatch error: {}", e))
                    } else {
                        // S13: no fallthrough to the full shell. A tool
                        // name that is not advertised and not a browser_*
                        // route is a protocol error, not a shell command.
                        Err(format!("{}{}", UNKNOWN_TOOL, name))
                    }
                }
            };

            match outcome {
                Ok(result_text) => Some(JsonRpcResponse {
                    jsonrpc: "2.0".to_string(),
                    id,
                    result: Some(json!({
                        "content": [
                            {
                                "type": "text",
                                "text": result_text
                            }
                        ]
                    })),
                    error: None,
                }),
                Err(e) if e.starts_with(UNKNOWN_TOOL) => {
                    // Unknown tool: JSON-RPC method-not-found, never a result.
                    let tool = e.trim_start_matches(UNKNOWN_TOOL);
                    Some(JsonRpcResponse {
                        jsonrpc: "2.0".to_string(),
                        id,
                        result: None,
                        error: Some(json!({
                            "code": -32601,
                            "message": format!("Method not found: {}", tool)
                        })),
                    })
                }
                Err(e) => Some(JsonRpcResponse {
                    jsonrpc: "2.0".to_string(),
                    id,
                    result: Some(json!({
                        "content": [
                            {
                                "type": "text",
                                "text": e
                            }
                        ],
                        "isError": true
                    })),
                    error: None,
                }),
            }
        }
        _ => Some(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id,
            result: None,
            error: Some(json!({
                "code": -32601,
                "message": format!("Method not found: {}", req.method)
            })),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::Client;

    #[tokio::test]
    async fn test_mcp_initialize() {
        let store = Arc::new(ShellStore::new(None).unwrap());
        let session = Arc::new(Mutex::new(Session::new(Client::new())));

        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(1)),
            method: "initialize".to_string(),
            params: None,
        };

        let resp = handle_mcp_message(req, &session, &store).await;
        assert!(resp.is_some());
        let r = resp.unwrap();
        assert_eq!(r.jsonrpc, "2.0");
        assert_eq!(r.id, Some(json!(1)));
        assert_eq!(r.result.unwrap()["serverInfo"]["name"], "dosh-browser-core");
    }

    /// The handshake must answer in the CLIENT's revision. Answering with a
    /// revision the client does not implement is a spec violation that clients
    /// enforce by disconnecting — the failure that made every CLI unusable.
    #[tokio::test]
    async fn test_mcp_initialize_negotiates_protocol_version() {
        let store = Arc::new(ShellStore::new(None).unwrap());
        let session = Arc::new(Mutex::new(Session::new(Client::new())));

        for requested in MCP_PROTOCOL_SUPPORTED {
            let req = JsonRpcRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(1)),
                method: "initialize".to_string(),
                params: Some(json!({
                    "protocolVersion": requested,
                    "capabilities": {},
                    "clientInfo": { "name": "probe", "version": "1" }
                })),
            };
            let resp = handle_mcp_message(req, &session, &store).await.unwrap();
            assert_eq!(
                resp.result.unwrap()["protocolVersion"], requested,
                "a supported client revision must be echoed back"
            );
        }

        // Unknown revision: answer with the newest supported, never with one
        // we do not implement.
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(2)),
            method: "initialize".to_string(),
            params: Some(json!({ "protocolVersion": "1999-01-01" })),
        };
        let resp = handle_mcp_message(req, &session, &store).await.unwrap();
        assert_eq!(resp.result.unwrap()["protocolVersion"], MCP_PROTOCOL_VERSION);
    }

    /// Keepalives and capability probes must be answered: silence reads as a
    /// dead server, and method-not-found makes clients log a startup failure.
    #[tokio::test]
    async fn test_mcp_ping_and_empty_capability_lists() {
        let store = Arc::new(ShellStore::new(None).unwrap());
        let session = Arc::new(Mutex::new(Session::new(Client::new())));

        for (method, key) in [
            ("ping", None),
            ("prompts/list", Some("prompts")),
            ("resources/list", Some("resources")),
            ("resources/templates/list", Some("resourceTemplates")),
        ] {
            let req = JsonRpcRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(9)),
                method: method.to_string(),
                params: None,
            };
            let resp = handle_mcp_message(req, &session, &store)
                .await
                .unwrap_or_else(|| panic!("{} must be answered, not ignored", method));
            let result = resp.result.unwrap_or_else(|| panic!("{} must not error", method));
            if let Some(k) = key {
                assert!(result[k].is_array(), "{} must return an array at {}", method, k);
                assert_eq!(result[k].as_array().unwrap().len(), 0);
            }
        }
    }

    #[tokio::test]
    async fn test_mcp_tools_list() {
        let store = Arc::new(ShellStore::new(None).unwrap());
        let session = Arc::new(Mutex::new(Session::new(Client::new())));

        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(2)),
            method: "tools/list".to_string(),
            params: None,
        };

        let resp = handle_mcp_message(req, &session, &store).await;
        assert!(resp.is_some());
        let tools = resp.unwrap().result.unwrap()["tools"].as_array().unwrap().clone();
        assert!(tools.len() >= 6);
        assert!(tools.iter().any(|t| t["name"] == "browser_navigate"));
        assert!(tools.iter().any(|t| t["name"] == "browser_shell"));
    }

    #[tokio::test]
    async fn test_mcp_tools_call_shell() {
        let store = Arc::new(ShellStore::new(None).unwrap());
        let session = Arc::new(Mutex::new(Session::new(Client::new())));

        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(3)),
            method: "tools/call".to_string(),
            params: Some(json!({
                "name": "browser_shell",
                "arguments": {
                    "command": "help"
                }
            })),
        };

        let resp = handle_mcp_message(req, &session, &store).await;
        assert!(resp.is_some());
        let res = resp.unwrap();
        assert!(res.error.is_none());
        let text = res.result.unwrap()["content"][0]["text"].as_str().unwrap().to_string();
        assert!(text.contains("commands"));
    }

    #[tokio::test]
    async fn test_mcp_unknown_tool_returns_method_not_found() {
        // S13: a tool name that is not advertised and not a browser_* route
        // must be a JSON-RPC -32601 error, never a fallthrough into the full
        // shell ("gate"/"login"/"skillion.install" are shell commands, not
        // MCP tools).
        let store = Arc::new(ShellStore::new(None).unwrap());
        let session = Arc::new(Mutex::new(Session::new(Client::new())));

        for name in ["gate", "login", "skillion.install", "totally_made_up"] {
            let req = JsonRpcRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(91)),
                method: "tools/call".to_string(),
                params: Some(json!({ "name": name, "arguments": {} })),
            };
            let resp = handle_mcp_message(req, &session, &store).await;
            assert!(resp.is_some(), "unknown tool {name} must get a reply");
            let res = resp.unwrap();
            assert!(res.result.is_none(), "unknown tool {name} must not return a result");
            let err = res.error.expect("unknown tool must be a JSON-RPC error");
            assert_eq!(err["code"], -32601, "unknown tool {name} → -32601");
            assert!(
                err["message"].as_str().unwrap_or("").contains(name),
                "error names the tool"
            );
        }
    }

    #[tokio::test]
    async fn test_mcp_tool_failure_sets_is_error() {
        // S13: a KNOWN tool that fails must return result.isError = true
        // (MCP spec) — not a normal content result with error:null.
        let store = Arc::new(ShellStore::new(None).unwrap());
        let session = Arc::new(Mutex::new(Session::new(Client::new())));

        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(92)),
            method: "tools/call".to_string(),
            params: Some(json!({
                "name": "browser_navigate",
                "arguments": { "url": "not a valid url at all" }
            })),
        };
        let resp = handle_mcp_message(req, &session, &store).await;
        assert!(resp.is_some());
        let res = resp.unwrap();
        assert!(res.error.is_none(), "tool failures are results, not protocol errors");
        let result = res.result.expect("failure carries a result");
        assert_eq!(result["isError"], true, "failure must set isError:true");
        assert!(
            result["content"][0]["text"].as_str().unwrap_or("").contains("Error"),
            "failure text describes the error"
        );
    }

    #[tokio::test]
    async fn test_mcp_tools_call_wasm_and_clock() {
        let store = Arc::new(ShellStore::new(None).unwrap());
        let session = Arc::new(Mutex::new(Session::new(Client::new())));

        // Test browser_wasm via MCP
        let req_wasm = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(4)),
            method: "tools/call".to_string(),
            params: Some(json!({
                "name": "browser_wasm",
                "arguments": {
                    "fuel": 75000
                }
            })),
        };
        let resp_wasm = handle_mcp_message(req_wasm, &session, &store).await.unwrap();
        assert!(resp_wasm.error.is_none());
        let text_wasm = resp_wasm.result.unwrap()["content"][0]["text"].as_str().unwrap().to_string();
        assert!(text_wasm.contains("75000"));

        // Test browser_clock via MCP
        let req_clock = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(5)),
            method: "tools/call".to_string(),
            params: Some(json!({
                "name": "browser_clock",
                "arguments": {
                    "set": 1700000000000u64
                }
            })),
        };
        let resp_clock = handle_mcp_message(req_clock, &session, &store).await.unwrap();
        assert!(resp_clock.error.is_none());
        let text_clock = resp_clock.result.unwrap()["content"][0]["text"].as_str().unwrap().to_string();
        assert!(text_clock.contains("1700000000000"));
    }

    #[tokio::test]
    async fn test_mcp_assist_tool_listed_and_callable() {
        let store = Arc::new(ShellStore::new(None).unwrap());
        let session = Arc::new(Mutex::new(Session::new(Client::new())));

        // Listed.
        let list = handle_mcp_message(
            JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(10)),
                method: "tools/list".into(),
                params: None,
            },
            &session,
            &store,
        )
        .await
        .unwrap();
        let tools = list.result.unwrap()["tools"].as_array().unwrap().clone();
        assert!(tools.iter().any(|t| t["name"] == "browser_assist"));

        // Callable (empty page: honest zero-finding walkthrough).
        let call = handle_mcp_message(
            JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(11)),
                method: "tools/call".into(),
                params: Some(json!({
                    "name": "browser_assist",
                    "arguments": { "goal": "collect tokens" }
                })),
            },
            &session,
            &store,
        )
        .await
        .unwrap();
        assert!(call.error.is_none());
        let text = call.result.unwrap()["content"][0]["text"].as_str().unwrap().to_string();
        assert!(text.contains("steps"));
        assert!(text.contains("artifact"));
    }
}
