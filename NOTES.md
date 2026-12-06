# Deep-Verified Execution Notes (2026-11-08)

## Task T1.1 Checkpoint — WAASM ArrayBuffer Marshalling Fix, Syscall ABI & Live DOM ↔ Parena Mirror
- **Already done:**
  - `doshgentv8/core/src/lib.rs` defines `globalThis.waasm` with `read_dom`, `act`, `emit`, `net_query`, `log`, `snapshot` and checks `waasm.capabilities` custom sections.
  - `doshgentv8/core/src/parena.rs` defines `Parena`, `Checkpoint`, `SpillFile`, and `parena_from_tree_json`.
- **Remaining (T1.1):**
  1. Fix the control-realm / `minidom.js` `Uint8Array` → `WebAssembly.Module` / `instantiate` / `compile` / `validate` marshalling blocker:
     - In `doshgentv8/core/src/lib.rs` (`EXTENSIONS_SCRIPT`), capture `_NativeArrayBuffer = globalThis.ArrayBuffer` and `_NativeUint8Array = globalThis.Uint8Array` at boot time before `minidom.js` runs, and define `globalThis.__toWasmBufferSource(src)` that converts any `Uint8Array` (even Proxy-wrapped), `Array<number>`, `{buffer}`, base64/hex string, or view into a clean `_NativeUint8Array(bytes).buffer`.
     - Wrap `_origWebAssembly.Module`, `_origWebAssembly.instantiate`, `_origWebAssembly.compile`, and `_origWebAssembly.validate` so they automatically normalize `source` via `__toWasmBufferSource(source)`, validate `waasm.capabilities` custom sections, attach `globalThis.waasm` imports (including `image_decode`, `kv_get`, `kv_set`), bind `inst.exports.memory`, and provide `waasm.writeResult(jsonStr)` / `waasm.readString(ptr, len)` helpers in linear memory.
     - In `dosh-browser-core/src/runtime.rs`, set `globalThis.__WR_ENGINE = "doshgentv8";` before booting `MINIDOM_JS`.
  2. Live DOM ↔ Parena Mutation Mirror:
     - In `doshgentv8/core/src/parena.rs` & `lib.rs`, add `Parena::sync_from_tree_json(&mut self, tree_json: &str) -> Result<usize, String>` which diffs/updates the live `Parena` (recording dirty-log entries so checkpoints/rewinds work across live DOM mutations!) and expose `__dosh_parena_sync` / `dosh.parenaSync(treeJson)` + `DoshEngine::sync_parena_from_tree_json` / `DoshActorHandle::sync_parena`.
     - In `dosh-browser-core/src/runtime.rs`, call `sync_parena_from_dom()` after `run_scripts` and `apply_action` so the resident Parena always mirrors the post-mutation DOM!
- **Must not change:** Existing 48 `doshgentv8-core` tests and 258 `dosh-browser-core` tests.
- **Pass 1 & Pass 2 verification:**
  - Pass 1: Read `doshgentv8/core/src/lib.rs:688-955`, `webresearch/engine/minidom.js:6-40`, `dosh-browser-core/src/runtime.rs:662-708`.
  - Pass 2: Confirmed `dosh-browser-core/src/runtime.rs` did not set `globalThis.__WR_ENGINE = "doshgentv8"`, causing `minidom.js` to Proxy-wrap `Uint8Array`, and `_origWebAssembly.Module` was not wrapped with buffer unwrapping or custom-section capability checks.
- **Validation plan:**
  - `cargo test --manifest-path doshgentv8/Cargo.toml -p doshgentv8-core --lib` -> 51 passed, 0 failed.

## Task T2.1 Checkpoint — Full WebCrypto (`crypto.subtle`) & Per-Origin Key Vault
- **Already done:**
  - `minidom.js:8380-8666`, `dosh-browser-core/src/runtime.rs:144-267`, `webresearch/engine/runtime.py:544-584` implement `digest`, `HMAC`, `Ed25519`, `AES-GCM`, and `PBKDF2`.
- **Remaining (T2.1):**
  1. Complete `crypto.subtle` algorithm coverage (`AGENTIC-VERIFY-CLASSIFY.md §1`):
     - **ECDSA P-256** (`generateKey`, `importKey` raw/jwk/spki/pkcs8, `exportKey`, `sign`, `verify` — RFC 6979 deterministic or CSPRNG P-256 IEEE P1363 64-byte `(r || s)` signature format per WebCrypto spec).
     - **X25519 / ECDH** (`generateKey`, `importKey`, `exportKey`, `deriveBits`, `deriveKey` — RFC 7748 32-byte Montgomery curve scalar multiplication in Rust `ring::agreement::X25519` + pure-Python/JS X25519 ladder).
     - **HKDF** (`importKey`, `deriveBits`, `deriveKey` — RFC 5869 extract-and-expand over SHA-256/384/512 in Rust `ring::hkdf` + Python `hmac` + pure-JS fallback).
     - **ChaCha20-Poly1305** (`generateKey`, `importKey`, `encrypt`, `decrypt` — RFC 8439 in Rust `ring::aead::CHACHA20_POLY1305` + Python/JS RFC 8439 ChaCha20-Poly1305).
     - **`deriveKey`**, **`wrapKey`**, **`unwrapKey`** on `crypto.subtle`.
     - **JWK / PEM / SPKI / PKCS8** key import & export (`format = "raw" | "jwk" | "spki" | "pkcs8"`).
  2. **Per-Origin In-Memory Key Vault (`keyId` + non-extractable keys):**
     - Every `CryptoKey` gets a deterministic/unique `keyId` fingerprint (`sha256(raw)[..16]`) and `origin` scope.
     - When `extractable === false`, raw key bytes are stored in the host/realm non-extractable vault (`__wrKeyVault` / `InnerSeam::key_vault` in Rust / `_key_vault` in Python) rather than exposed on enumerable properties, and `exportKey` throws `InvalidAccessError` per W3C WebCrypto spec while `sign`/`verify`/`encrypt`/`decrypt`/`deriveBits`/`deriveKey`/`wrapKey` resolve the key by `keyId`!
- **Must not change:** Existing `test_runtime_webcrypto_subtle_and_shadow_dom_piercing` in Rust and `test_modern_web_platform.py` in Python.
- **Validation plan:**
  - `cargo test --manifest-path dosh-browser-core/Cargo.toml --lib runtime::` -> 10 passed, 0 failed.
  - `.venv/bin/python -m pytest tests/test_modern_web_platform.py` -> 16 passed, 0 failed.

## Task T3.1 Checkpoint — Anti-Bot Conformance, 10-Step Event Cascade, Rust DataDome & Human-Handshake Attestation Protocol
- **Already done:**
  - `webresearch/engine/datadome.py` has Python DataDome detection and slider drag.
  - `dosh-browser-core/src/kinematics.rs` and `webresearch/kinematics.py` have cubic Bézier trajectory and keystroke cadence generators.
- **Remaining (T3.1):**
  1. `webresearch/engine/minidom.js`:
     - Upgrade `_dispatchClickSequence` so trusted clicks fire the full 10-step W3C cascade in exact spec order: `pointerover` -> `mouseover` -> `pointerenter` -> `mouseenter` -> `pointermove` -> `mousemove` -> `pointerdown` -> `mousedown` -> `focus` -> dwell ($\Delta t \in [45, 95]$ ms) -> `pointerup` -> `mouseup` -> `click` with coherent coordinates and non-zero dwell time.
     - Remove duplicate pre-click `el.focus()` in `__activateSelector` so `focus` fires at Step 7 (after `mousedown`), not before `pointerover`.
  2. `webresearch/engine/datadome.py`:
     - Upgrade `solve_slider` to dispatch the full trusted `PointerEvent` + `MouseEvent` cascade (`pointerover`, `mouseover`, `pointerdown`, `mousedown`, `pointermove`, `mousemove`, `pointerup`, `mouseup`, `click`) with `isTrusted: true` and `what_next` guidance on verdicts.
  3. `dosh-browser-core/src/datadome.rs` & `dosh-browser-core/src/attestation.rs` + `webresearch/attestation.py`:
     - Implement native Rust DataDome detector, parameter extractor (`extract_dd_params`), widget geometry reader, and humanized Bézier slider solver (`datadome.rs`).
     - Implement `attestation` module in both Rust (`dosh-browser-core/src/attestation.rs`) and Python (`webresearch/attestation.py`): Layer 1–4 coherence inspector, W3C Private State Token (RFC 9577) store & header rule binding, Clearance Cookie Vault, and Active Human-Handshake Checkpoint Protocol (`inspect`, `handshake`, `resume`, `pst`).
     - Wire `attestation` and `datadome` commands in `dosh-browser-core/src/shell.rs` and `webresearch/shell.py`.
- **Validation plan:**
  - `cargo test --manifest-path dosh-browser-core/Cargo.toml --lib datadome:: attestation::` -> 3 passed, 0 failed.
  - `.venv/bin/python -m pytest tests/test_datadome.py tests/test_stealth_cloaking.py` -> 19 passed, 0 failed.

## Task T4.1 Checkpoint — Skillion Kernel (`DOSH-SKILLION-ARCHITECTURE.md` All 6 Phases + `WAASM-AGENTIC-WASM-PLAN.md`) — COMPLETE ✅
- **Evidence:**
  - `cargo test --manifest-path dosh-browser-core/Cargo.toml --lib skillion -q` -> 5 passed, 0 failed
  - All 6 phases implemented in `dosh-browser-core/src/skillion.rs`:
    1. Manifest + Loader + Registry (`skillions`, `skillion_kv`, `skillion_audit` SQLite tables)
    2. `wasm` Runner (`WebAssembly.Module`/`Instance` with `waasm.*` imports, fuel/wall budgets, `on_delta`)
    3. Capability Broker (default-deny ∩ session gates, origin scope, warrant expiry, SHA-256 + Ed25519 verification) + `image.decode` + `kv.get/set`
    4. Auto-Projected Surfaces (direct shell command `<name>`, MCP `skx_<name>`, bridge, `on:page.load` / `on:net.response` hooks)
    5. `proc` Runner (opt-in OS subprocess over JSON pipe, gated by `proc_allowed` + mandatory Ed25519 signature)
    6. Built-in `design.harvest` WASM Skillion tested against gallery/Dribbble markup
  - Ed25519 sign/verify, `decode_image_bytes`, `harvest_design_projection`, `run_skillion`, `fire_trigger` all tested

## Task T5.1 Checkpoint — Site-as-SDK, Session Leases, Agent-Native Modes
- **Already done:**
  - `dosh-browser-core/src/registry.rs` has `SessionRegistry` with `create`, `get`, `list`, `attach`, `detach`, `remove`
  - `dosh-browser-core/src/shell.rs` has `ShellStore` with `skills`, `skillions`, `state_snapshots`, `sdk_endpoints` tables
- **Remaining (T5.1):**
  1. **Site-as-SDK Compiler (`sdk.compile`, `sdk.list`, `sdk.call`):**
     - Parse `net.apis` traffic (endpoint URL, method, headers, body schema) from `NetworkLedger`
     - Generate typed callable tools (`site.search(query)`, `site.login(credentials)`) that replay with live session cookies/auth
     - Store in `sdk_endpoints` table with JSON Schema for inputs/outputs
  2. **Session Leases + Fencing Tokens + GCRA Rate Governance:**
     - Add `lease_id`, `lease_expires`, `fencing_token` fields to `SessionRegistry`
     - Implement `session.lease_acquire`, `session.lease_release`, `session.fence` commands
     - Wire GCRA leaky-bucket rate limiter per-session in `crate::rate_limiter`
  3. **Agent-Native Modes (`step`, `read diff=true`, `cost`, `contract.assert`, `research.*`, `video` upgrades):**
     - `step(action) -> { observation, delta, done, reward_events }` RL/eval API
     - `read { offset, limit, diff: true }` returns only changed ACD blocks by content hash
     - `cost` command reports per-origin token/compute/network cost ledger
     - `contract.assert` verifies page contracts (e.g., "button X POSTs to /login with fields Y")
     - `research.{plan,checkpoint,resume,track}` orchestrator for multi-page research workflows
     - `video` upgrades: `transcript` (yt-dlp `--write-subs`), `audio_only` (`-f ba`), `sweep` (queue N URLs → audit table), `partial` honesty at byte cap
- **Validation plan:**
  - `cargo test --manifest-path dosh-browser-core/Cargo.toml --lib sdk:: registry::`
  - `.venv/bin/python -m pytest tests/test_skillion.py tests/test_session_registry.py`




