# Brief 01 — TLS / HTTP-2 Fingerprint Parity for the Rust Lane

## Problem
The PRIMARY product (Rust `dosh-browser-core`) uses `reqwest` + `rustls` (`dosh-browser-core/Cargo.toml:12`). Its TLS ClientHello is a rustls handshake, which anti-bot frontlines (Cloudflare, DataDome, Akamai) fingerprint and block **before a byte of HTTP is exchanged**. The project's Chrome-124 JA3/JA4 parity exists ONLY in the Python lane via `curl_cffi` (`webresearch/fetch.py:27,218-250`) — the "fingerprint parity" capability claim in AGENTS.md omits this lane-scoping. The Rust transport honestly discloses the gap (`attestation.rs:196`: "rustls does not expose the ClientHello; JA4 measurement is not implemented in this transport").

## Additional hard evidence
- Every subresource request starts from `navigate_headers()` (`network.rs:444`) with navigation Sec-Fetch values (`fetch.rs:55-62`); UA falls back to literal `"dosh-browser"` when unset (`network.rs:446-448`).
- No proxy support anywhere in the Rust core (only advice text `datadome.rs:414`, header redaction `telemetry.rs:980-983`). The Python lane has proxies (`fetch.py:95-117`).
- No HTTP/2 SETTINGS/pseudo-header-order shaping; no HTTP/3.
- Reference calibration: `research_repos/obscura` solved this class with a custom wreq stack ("browser-matching TLS fingerprints: ClientHello, ALPN, cipher order"). Kernel-level TCP-stack fingerprints are acknowledged as out of reach there too — calibrate "solved" against that.
- Project rule: NO external browser engines. A native Chrome-shaped TLS stack must be invented in Rust (or a legally acceptable embedding strategy that stays within the no-Chromium rule — that boundary itself needs research: e.g., rustls with a custom ClientHello builder, or a Rust TLS stack with full cipher/extension-order control).

## What the research must answer
1. Which concrete, implementable path gives the Rust lane a Chrome-124/125/126-class ClientHello (JA3/JA4 match) — rustls custom extensions? a fork of rustls's ClientHello emission? an alternative pure-Rust TLS stack with extension-order control? Verify what each crate ACTUALLY controls today (read the crate source in the Cargo registry cache if present, or cite crate docs/API).
2. HTTP/2 fingerprint: what h2 SETTINGS/pseudo-header-order/flow-control signature does Chrome emit, and can reqwest/h2 be configured to match? Cite the h2 crate's actual knobs.
3. Where does JA4-R (TCP-level) sit in this decision, and what is honestly achievable vs disclosed?
4. A migration plan that keeps the existing `NetworkEngine` contracts (ledger, rules, SSRF filter, cache) intact — the change must be at the transport seam, not a rewrite.
5. Math: derive the expected JA3/JA4 string(s) for the chosen config and verify the derivation produces a real Chrome hash (work the MD64/JA4 format arithmetic by hand for a small example — prove the methodology is correct before claiming parity).

## Success looks like
A design that a Rust implementer could start on Monday: chosen crate path, exact ClientHello field order + cipher list + extension list to emit, h2 settings table, proxy wiring points, the disclosure updates required, and the test plan (including a self-JA3/JA4 measurement harness — e.g., a local TLS echo server that records ClientHello bytes).
