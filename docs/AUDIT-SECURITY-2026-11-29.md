# Security Audit — 2026-11-29

Severity-ordered. All paths verified by direct code reads. Companion to `docs/AUDIT-FULL-2026-11-29.md` §3.

## CRITICAL

### S1. Unauthenticated RCE: skillion proc runner executes `sh -c`
- **Where:** `dosh-browser-core/src/skillion.rs:1162-1166` (`Command::new("sh").arg("-c").arg(&artifact_cmd)`); install path `shell.rs:2549-2560`.
- **Reachable from (all unauthenticated):** `POST /v1/invoke` (`server.rs:127`), WS bridge (`server.rs:343`), MCP `browser_shell` (`mcp.rs:368`), MCP `tools/call` fallthrough (`mcp.rs:414-431` — ANY unknown tool name dispatches to the shell).
- **Why it fires:** with no operator pin configured (default), `verify_ed25519_signature_with_pin` returns `valid:true, "integrity_only_self_signed"` for **any key embedded in the manifest itself** (`skillion.rs:242-247`); empty `origins` skips the origin check (`skillion.rs:881-883`).
- **Impact:** any local process — or any webpage via S3 — installs a self-signed proc skillion and runs arbitrary shell as the operator.
- **Fix direction:** reject `integrity_only_self_signed` for `proc` skillions outright; require an operator pin at install time for any OS-subprocess capability.

## HIGH

### S2. No authentication/authorization on the Rust REST API or attach bridge
- `server.rs:85-92` — router has no auth layer; `bin/dosh.rs:400-413` binds `127.0.0.1:4747`.
- Every shell command (cookie injection `shell.rs:1057`, gate flips, skillion install, file writes) reachable by any local process.

### S3. Attach WebSocket: no Origin check → cross-site WS hijacking
- `server.rs:227-228` upgrades unconditionally. WS is not covered by CORS; any non-HTTPS page the operator visits can open `ws://127.0.0.1:4747/v1/attach` and run every `BridgeCommand`.

### S4. No session ownership / shared default session
- `registry.rs:99-124` — `attach` does no caller binding; `server.rs:121` — `/v1/invoke` operates on the shared default session. Caller A can drive caller B's logged-in session; cookie fixation across callers.

### S5. Cross-origin cookie leak (Rust lane)
- `session.rs:298-313` — per-tab runtime reused across navigations; seam cookie jar never cleared. `session.rs:468-488` — drain re-adds JS cookies scoped to the *current* URL. `runtime.rs:371-382` — `host_get_cookie` returns all seam cookies unfiltered. Host-only cookies from origin A become readable (and re-scoped) on origin B. SOP break; session-token exfiltration to every subsequent site in the tab.

### S6. Wildcard cookie replay (Python lane)
- `shell.py:392-406` (`_restore_cookie_map`: `client.cookies.set(name, value)` with empty domain — http.cookiejar's `endswith("")` matches all hosts), `_live_cookie_map` collapses name→value (domain/path/secure/expiry lost). Same bug in `checkpoint` (`shell.py:822`). Origin-scoped cookies become wildcard after restore/rollback.

### S7. Local file exfiltration via `upload.file_path` (Python)
- `server.py:655-660` → `session.py:1274-1283`: arbitrary caller-supplied path → `read_bytes()` → base64 → multipart POST to a page-controlled form. `~/.ssh/id_rsa`/`~/.aws/credentials` one call away; size cap enforced only after the full read (OOM vector).

### S8. Python server: auth off by default; tenant bypass
- `server.py:259` — middleware enforces tokens only if configured (default: none). `cli.py:21` — `--host` accepts `0.0.0.0`. `server.py:268-273` — `x-tenant-id` header trusted regardless of the authenticating token; token→tenant binding decorative.

### S9. Secrets at rest, plaintext
- Rust: `shell.rs:1146-1150` + INSERT `:357-378` — checkpoints persist the live cookie jar + localStorage to SQLite unencrypted, unpruned. `shell.rs:1230` / `telemetry.rs:866-876` — `state.snapshot`/`step` serialize the raw ledger (Authorization/Cookie headers, bodies); only `net.replay` redacts (`shell.rs:801-816`).
- Python: `loom.py:266-268` — checkpoint cookie values to SQLite; `loom.py:378-382` + `loom_journal.py` — journal stores full command + arguments (OTP codes, cookie values) in cleartext `~/.dosh/loom.db`; `cli.py:163-172` prints them verbatim.

## MEDIUM

### S10. Unbounded PBKDF2 → remote DoS
- `runtime.rs:255-267` — page-controlled iteration count unclamped; `iters=4e9` blocks the single-threaded runtime for hours. Clamp (OWASP ≤ 600k).

### S11. Arbitrary directory writes from unauthenticated callers
- `video.dest_dir` (`shell.rs:1449-1456`), `download` (`download.rs:123-127`), `caps.export` (`shell.rs:1726-1739` — only requires absolute path, then `create_dir_all` + `fs::write`).

### S12. assist curl synthesizer shell injection
- `assist.rs:211-241` — page-controlled cookie *names* and endpoint *URLs* interpolated into a single-quoted shell template; a `'` in a cookie name breaks quoting. The artifact is meant to be pasted into a shell.

### S13. MCP protocol weaknesses
- Rust `mcp.rs:414-431`: unknown tool names fall through to the full shell (~60 commands beyond the 16 advertised). `mcp.rs:452-464`: tool errors returned as `result` with `error:null`, no `isError:true` (Python `mcp.py:390-397` does it right — the two implementations disagree). `bin/dosh.rs:414-424`: stdio parse errors get no `-32700` reply; notifications get error responses.

### S14. Registry / WS bridge races and lifecycle
- `registry.rs:116-122` — exclusive-attach TOCTOU (two exclusive attaches can both succeed). No TTL; sessions never evicted from the server path. `server.rs:247-253` — malformed handshake JSON silently creates a fresh session. No request correlation ids; head-of-line blocking (a 180 s `video` blocks the socket); binary frames silently dropped.

### S15. Loom lifecycle defects
- `loom.py:264` vs `:204` — reattach checkpoint matching is dead code (`loom_{sid}_{ts}` never `startswith(sid)`): reattach silently creates a fresh empty session. `_evict_lru_locked` (`loom.py:225-250`) never checks `attached_clients` (evicts live sessions); `_current_session` overwrite never detaches the previous session (TTL never collects). `mcp.py:225-228` — first tool call after daemon startup fails (`AttributeError` on None session).

### S16. Python MCP / SDK gaps
- `client.py:61-64` — SDK sends no auth header (enabling `WR_API_TOKEN` breaks the project's own SDK). `loom_journal.py:4` vs `loom.py:57-62` — journal and registry point at different DB files; the Rust reader (`daemon_client.rs:252-256`) reads the checkpoint DB, never the journal → journaling silently no-ops end-to-end.

## LOW

### S17. No rate limits; per-request `reqwest::Client` construction (`server.rs:150-153`); caller-controlled `max_chars` (`server.rs:143`).

### S18. Screenshot evidence lies: `let _ = fs::write(...)` then success JSON (`shell.rs:1763-1771`, `:1732-1737`); same-millisecond filename collisions overwrite evidence.

### S19. Subtitle temp dirs leak per call (`session.rs:1990`); no retention path.

### S20. `security.rs` CSP checks exist but `iframe sandbox` attribute is unenforced anywhere (`frames.rs`/`frames.py` grep = 0).

## Fix order (highest value first)
1. Fail proc closed (S1) — one afternoon.
2. Token auth on `/v1/*` + attach Origin check + remove MCP fallthrough (S2, S3, S13).
3. Full cookie-record serialization + origin scoping (S5, S6) + fork isolation.
4. Redaction chokepoint + at-rest secret handling (S9).
5. Upload allowlist + PBKDF2 clamp + raw-path removal (S7, S10, S11).
