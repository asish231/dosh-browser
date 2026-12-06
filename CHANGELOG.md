# Changelog

Notable, user-visible changes to DOSH Browser. Dates are UTC.

## Unreleased

- **S7 upload allowlist**: `upload.file_path` reads are confined to
  `~/.dosh/uploads/` (or `WR_UPLOAD_ROOT`), with the size cap checked
  BEFORE reading (stat, not read — the old lane read any caller path like
  `~/.ssh/id_rsa` fully into memory before refusing). Symlink escapes are
  refused via resolve() (`tests/test_s7_upload_allowlist.py`, 5 tests).
- **S17 + the S2 layer-order fix**: `/v1/*` now carries a per-instance
  GCRA request-rate governor (50 req/s sustained, 100 burst, honest 429 +
  Retry-After). While testing this, the auth middleware was found WRAPPED
  AROUND NOTHING (axum's `Router::layer` only wraps routes added before
  it — every `/v1/*` route was unauthenticated despite the minted token).
  The layer now sits after the routes; armed servers refuse unauthenticated
  requests with 401; the token compare is cross-thread (OnceLock, not the
  per-thread thread_local that never matched).
- **S20 iframe sandbox enforced**: `sandbox` (including the empty,
  maximally-restrictive form) blocks a frame's scripts unless
  `allow-scripts` is present; the document still loads and the
  enforcement note rides `FrameInfo.sandbox` so an agent sees the trust
  state (`tests/test_s20_iframe_sandbox.py`).
- **C5 interaction vocabulary**: `dblclick` (two full presses, detail 1
  then 2, dblclick after the second click), `contextmenu` (button-2 lane,
  no click), and `hover` (the pointer prelude without a press) — host-lane
  actions on both engines (`tests/test_c5_interaction_vocabulary.py`).
- **D1 Rust file upload**: the `upload` command (87th) sets `el.files`
  through the trusted host lane and submits the enclosing form; the
  multipart POST carries the EXACT decoded bytes (binary payloads prove
  the byte-exact lane; hermetic mock sink on the ledger).
- **S4 session leases + fencing**: `lease_acquire/lease_release/
  lease_renew/fencing_valid` on the session registry — exclusive writer
  leases with monotonic fencing tokens; expired leases are stolen with a
  token bump so a crashed holder is fenced forever.
- **WebCrypto per-origin key vault (AC3 completion)**:
  `extractable:false` secret/private keys now keep their material in a
  closure-private, per-origin vault — the CryptoKey object carries only an
  opaque keyId (no property to leak via JSON/for-in), ops resolve material
  at use time, and a key minted under origin A refuses to sign after the
  realm navigates to origin B. Fixing the cross-origin test surfaced a
  REAL engine bug: `__load` never updated `location` — a realm kept
  reporting its first origin forever; every load now updates location
  truth (`tests/test_key_vault.py`).
- **M1 Turnstile live-issuance harness**: `attempt_turnstile` drives the
  widget through the owned transport and reports one of six HONEST
  verdicts (`issued | stale_clearance | needs_human | refused |
  unresolved | no_challenge`) computed only from observed state — a
  clearance is `issued` only when a clearance-shaped cookie actually
  landed. The ClearanceVault records sha256 evidence (never the value).
  Refusals are classified by status (a 403 wall is `refused`, not
  `no_challenge`); probes read the RAW document (the reading projection
  drops challenge chrome) (`tests/test_m1_turnstile_live.py`).
- **S9 secrets-at-rest**: checkpoint cookies/storage seal at rest with
  AES-256-GCM when the operator arms `WR_STATE_KEY` (the raw SQLite row
  never contains the secret); reads open with the key and refuse
  honestly on a wrong key; unarmed stores stay plaintext AND every
  write/read reports `secrets_encryption: none` — no theater key stored
  beside the ciphertext.
- **H1b COMPLETE — the dispatch swap**: with `WR_TLS=parity` on a `tls-parity`
  build, the wreq Chrome-146 client now SERVES the engine's requests
  (persona headers + the §5.4-ordered Cookie header), and the response
  finishes through the SAME shared pipeline as the default lane (identical
  ledger, sealed evidence, cache) — extracted into `finish_fetch_result`
  so parity and default requests leave the same evidence. The response is
  stamped `x-webresearch-transport: wreq-parity`. Ordered-jar store:
  RFC 6265 §5.4 Cookie headers (longest-path-first, oldest-first).
- **S20 sandbox flags complete**: `allow-forms` (form.submit refuses in
  the realm + console error), `allow-popups` (window.open returns null,
  nothing queued), `allow-same-origin` (a sandboxed frame's storage seeds
  under a UNIQUE opaque origin, never the real URL's partition).
- **PST (RFC 9577) client protocol**: real Ed25519 verification of
  redemption records against the operator-pinned issuer key
  (`WR_PST_ISSUER_KEY` + `signature`) — the registration verdict upgrades
  from `ingested_unverified` to `verified` only when the signature
  verifies; issuance requests report `issuer_unavailable` honestly without
  a configured `WR_PST_ISSUER_URL` (a client-side fabrication would be
  theater).
- **H1b staged core (earlier)**: the engine network layer carries the ordered
  cookie store (RFC 6265 §5.4: longest-path-first, oldest-first Cookie
  headers — a scrambled order is a fingerprint) and the parity selection
  gate: `WR_TLS=parity` arms the wreq Chrome-146 client on a
  `tls-parity` build and PANICS LOUDLY on a non-parity build (never
  silently serves the default lane). The full dispatch swap lands next
  on this seam.
- **G4**: the orphaned `webresearch/engine/wasm.py` interpreter (imported
  by nothing, kept alive only by its own test) was RETIRED; the live
  WASM lane is minidom.js's in-JS engine (both engines, W3-float tested).
- **G7**: when curl_cffi is configured but missing, every fetch carries
  `transport_note: "curl_cffi_missing"` — the degradation is on the
  ledger, never silent.
- Earlier in this release: T12-D1 trust boundary completion, MCP hardening
  (`-32601` refusal of unknown tools, `isError`, `-32700`), WS Origin gate,
  PBKDF2 cap, cookie scope fidelity (S6), Loom attach/evict race fix
  (S15b), SDK auth (S16), WebCrypto ECDSA P-256/X25519/wrapKey (oracle-
  verified), evidence-write honesty (S18), caps manifest honesty, and the
  doc-drift gate.

## v1.0.1

- Tagged release of the pure-Rust core with prebuilt `dosh` binaries
  (macOS arm64/x64, Linux x64, Windows x64) and SHA-256 checksums.

## v1.0.0

- First public release: dual-lane architecture (Rust primary, Python
  companion), 12-topic research program completed, ACD 2.0, MCP/REST/CLI
  surfaces.
