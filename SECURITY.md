# Security Policy

## Supported versions

The `main` branch is the only supported line. Releases are cut from tags
(`v*.*.*`); each published release ships `.sha256` checksums and a combined
`SHA256SUMS.txt`.

## Reporting a vulnerability

Report privately to the maintainer (asishkksharma@gmail.com) with:

- the affected surface (Rust core / Python companion / REST / MCP / WS bridge),
- a minimal reproduction, and
- the honest impact assessment.

Please do not open public issues for exploitable findings. Include a fix
proposal if you have one; the project's convention is typed, honest failure
over silent behavior.

## Security model (what the project assumes)

- **Local trust boundary by default.** The REST API and attach bridge bind
  `127.0.0.1` and mint a bearer token at start (`WR_SERVE_NO_AUTH=1` is a
  hermetic-test opt-out only). The attach WebSocket refuses cross-origin
  handshakes (loopback origins only).
- **No telemetry.** Nothing is reported beyond the pages you ask the browser
  to fetch.
- **Secrets are memory-only.** Credentials and OTP codes are never persisted
  and never echoed in views or results; `.env` is the only at-rest secret
  store and it is gitignored.
- **SSRF posture.** The owned transport enforces an IP filter
  (private/metadata/link-local CIDRs, DNS rebinding checks, redirect-hop
  re-checks), robots handling, CORS, and per-origin rate limits before any
  fetch.
- **The browser is the attack surface too.** Page scripts are untrusted
  code: trusted events (`isTrusted`) are minted only through the closure
  host lane, engine-made DOM nodes are brand-checked at the insertion
  seams, and the caps manifest reports what is genuinely unavailable.

## Known limitations (disclosed, not hidden)

- Credentials in checkpoints/journals are stored in local SQLite without
  at-rest encryption (see the audit docs in `docs/AUDIT-*-2026-11-29.md`);
  treat any host that can read your `$HOME` as able to read them.
- The reCAPTCHA/DataDome/Turnstile lanes are research tools; the Rust lane's
  production fetch path is rustls until the wreq parity lane (`tls-parity`
  feature) becomes the default (`H1b`).
- No malware verdict engine ships beyond the pluggable scanner hook; download
  hashes (SHA-256) are provided so you can run your own verdict tooling.
