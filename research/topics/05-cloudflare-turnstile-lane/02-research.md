# Research pass — 05-cloudflare-turnstile-lane (v1)

Researcher: S2 PROVE pass, 2026-11-30. Method: independent disproof attempts — every load-bearing
proposal claim re-verified against code/artifacts with targeted reads; all math re-derived from
stated assumptions; counterexamples hunted; the live-probe artifacts from proposal §V2 re-inspected
byte-for-byte. Two bounded live fetches performed this pass (system curl, disclosed in
Verification trail §T3) — both to Cloudflare's own static challenge assets, no challenge solving
attempted, nothing spoofed.

---

## Verdict table

| # | Hypothesis | Verdict | One-line why |
|---|---|---|---|
| H1 | Observation harness + challenge state machine | **PROVEN** (with 4 corrections) | Every §V2 observable re-verified against the archived transcripts; detection/ledger machinery exists in-repo; but the proposal mis-read `__cflb` TTL (~23 h, not ~1 h), the `1795954271` token field is explicitly `cITimeS` (issuance, not expiry), the ledger truncates below the orchestrate's size, and only 2 of the 5 map states are observed (rest inferred, honestly). |
| H2 | Passive-clear weight composition (S_min ≈ 0.23, TLS Δ = 0.07) | **UNCERTAIN** | All arithmetic re-derived and correct, but the linear Σwᵢsᵢ + threshold model and the sᵢ calibrations are our constructs (proposal's own UA6); θ is not identifiable from binary challenge outcomes without the model; the A→B "TLS marginal" test as designed measures the lane bundle, not TLS alone. The qualitative conclusion (passive clear = f(IP pool, θ), never engine-alone) survives under every rival model tested. |
| H3 | Real-execution of genuine orchestrate JS in doshgentv8 | **PROVEN** (as feasibility + primitive inventory; completion is the experiment, not a claim) | All three obscura-#389 primitives exist TODAY in the live V8 build (hex byte-preserving structuredClone; CryptoKey clone survival usable by crypto.subtle — implemented but untested; origin/source/isTrusted-carrying postMessage), QuickJS is banned so the only live WASM path is native V8 (full spec incl. i64, spec mode); but new halt-list candidates were found (userAgentData/crossOriginIsolated absent, static hardwareConcurrency, single-threaded Workers) and the Rust lane has no separate frame contexts (irrelevant for the precursor, verified single-document). |
| H4 | PoW envelope (E[N]=2^d, d_max; 14-bit interpreter vs ~21-bit WASM) | **UNCERTAIN** (math PROVEN, application unconfirmed) | Every derivation re-derived and correct (d_max = log₂(rD/ln(1/(1−q))): 20.67 bits @ 10⁷ H/s, 14.03 bits @ 10⁵ H/s, D=0.5 s, q=0.95), and `ANALYSIS.md:120-124` really says {seed,difficulty}/SHA-256/<target/~500 ms; but the fuel-trap coupling claim is DISPROVEN for the current engine (fuel is a cooperative host overlay — the live mid-run bound is the wall-clock watchdog), and Turnstile's actual d, deadline, and wire format remain unconfirmed (0 plaintext markers re-verified; UA3 stands). |
| H5 | cf_clearance vault keying + verdict contract + E[L] half-life | **PROVEN** (as design; parameters UNVERIFIED, honestly flagged) | Verdict tree `datadome.rs:379-443` really templates the contract with derivable observables; vault/handshake/resume machinery exists and is tested incl. `ingested_unverified` honesty; E[L]=(1−e^(−λT))/λ re-derived correct, plus a NEW tighter bound (≥90% utilization ⟺ T_rot ≥ 4.66·T_exp); but cf_clearance TTL is unobserved (UA4 stands — the 30-min placeholder borrows `__cf_bm`'s TTL, a different cookie), the current proxy pool rotates per-session with no stickiness support, and vault (origin, IP, JA4)-keying is a build item — today's vault is name-based. |

Net: the proposal is sound in architecture and honest in its UA flags; it contains 4 factual errors
(H4 fuel mechanism, §V1 "no Python verdicts" claim, `__cflb` TTL, UA5 expiry reading) — all correctable
without changing the lane design. No hypothesis was laundered; the two genuinely open empirical
unknowns (θ calibration, Turnstile PoW format/difficulty) remain measurement items, not assumptions.

---

## Per-hypothesis evidence

### H1 — observation harness + state machine

**Verified correct (proposal claims that held):**
- `cf-mitigated: challenge` + `server: cloudflare` + HTTP/2 403 on the challenge response — re-read
  from the archived transcript `/tmp/cf-head.txt` (kept from proposal §V2; this pass re-inspected it).
  Status, `cf-mitigated`, `cf-ray`, `server-timing: chlray;desc="a6218374691559e7"` all present.
- Challenge shell 5,774 B, `<title>Just a moment...</title>`, `noscript` fallback, per-response nonce
  CSP requiring `'unsafe-eval'`, `img-src`/`connect-src`/`frame-src` allowing only `challenges.cloudflare.com`
  — all verified in `/tmp/cf-full.html` (content-length 5774 in `/tmp/cf-head.txt`).
- `window._cf_chl_opt` bootstrap fields verified in `/tmp/cf-full.html`: `cFPWv:'g'`, `cH`, `cITimeS:
  '1795954271'`, `cN` (nonce), `cRay`, `cTplC:0, cTplO:0, cTplV:5`, `cType:'precursor_interstitial'`,
  `cUPMDTk` (continuation URL w/ `__cf_chl_tk`), `cvId:'3'`, `cZone:'stackoverflow.com'`, `fa` (fallback
  URL w/ `__cf_chl_f_tk`), `md`, `mdrd`, `pi:true`, `pp:{r, t: btoa(String(1795954271))}`.
- Orchestrate URL `/cdn-cgi/challenge-platform/h/g/orchestrate/precursor_interstitial/v1?ray=<ray>` —
  verified in the shell's bootstrap; fetched artifact `/tmp/orch.js` = 628,503 B,
  `content-type: application/javascript`, `cache-control: ...no-store...` (`/tmp/orch-head.txt`).
- `__cf_bm` TTL = 30 min verified: `Expires: Sun, 29 Nov 2026 12:41:11` vs `date: 12:11:11`
  (`/tmp/cf-head.txt`). No `cf_clearance`, no `cf_chl_*` cookies pre-JS — verified.
- Detection markers exist in the Rust core: `dosh-browser-core/src/captcha.rs:91-96`
  (`cf-turnstile` | `challenges.cloudflare.com` | `_cf_chl_opt` → kind `turnstile`) and
  `dosh-browser-core/src/attestation.rs:85-92` (adds `"just a moment..." + cloudflare` → wall kind
  `cloudflare:turnstile`).
- Ledger substrate: `webresearch/engine/runtime.py:956-961` — fetch ledger records carry
  `sealed.request_body_b64` / `sealed.response_body_b64` (base64 of raw transport bytes) — exists.
- The reCAPTCHA precedent method ("verified against a live widget build", string-table extraction):
  `webresearch/engine/captcha.py:1054-1069` verified verbatim.

**Corrections (proposal errors found this pass):**
1. **`__cflb` TTL is ~23 h, not ~1 h.** `/tmp/cf-head.txt`: `set-cookie: __cflb=...; Expires=Mon,
   30 Nov 2026 11:11:11 GMT` against request date `Sun, 29 Nov 2026 12:11:11 GMT` → exactly 23 h.
   The proposal's §V2 "(TTL ~1 h observed)" is wrong.
2. **UA5 is half-settled against the proposal's reading:** the recurring `1795954271` is explicitly
   `_cf_chl_opt.cITimeS` — an ISSUANCE timestamp in plaintext (it equals the response `date`
   epoch). Tokens carry issue-time, not (visibly) expiry. Expiry remains unobserved (UA4 stands),
   but the "1795954271 ≈ expiry" interpretation is unsupported.
3. **Ledger cannot archive the orchestrate whole:** the sealed-bytes cap is 262,144 B
   (`runtime.py:956-961`, `[:262144]`) < 628,503 B orchestrate. H1's step-4 archive needs a dedicated
   full-body fetch path, not the ledger alone.
4. **§V1's own evidence note is wrong:** "needs_human|needs_new_ip appear in NO Python file" —
   false: `webresearch/engine/datadome.py:515,526` sets `needs_new_ip`, `:547` sets `needs_human`.
   (True only for `captcha.py`.) Evidence hygiene matters; corrected here.

**State-map honesty (what is observed vs inferred):**
- OBSERVED states: `clean` (302 → content path) and `precursor_interstitial` (403 +
  `cf-mitigated: challenge` + `cType:'precursor_interstitial'` + JS-only shell, no iframe, no
  `turnstile` markers — verified in `/tmp/cf-full.html`).
- INFERRED (not observed): `managed_js`, `interactive_turnstile`, `hard_block`. The `cType`
  value `'managed'` appears in-repo ONLY as a synthetic test fixture
  (`dosh-browser-core/src/attestation.rs:732`), not as a live observation. Known-cType enumeration,
  honest: observed = {`precursor_interstitial`}; in-repo-fixture = {`managed`}; anything else
  (interactive/non-interactive variants) = UNVERIFIED external inference.
- `cf-mitigated` observed value set = {`challenge`} (one site, one run). Other header values are
  UNVERIFIED; the classifier must treat unknown values as a new state, not force-fit.
- Additional observables the proposal missed (all in `/tmp/cf-head.txt`, usable as state
  signatures): `server-timing: chlray`, `accept-ch`/`critical-ch` (full client-hint set demanded —
  our transports do send `sec-ch-ua*`: `dosh-browser-core/src/fetch.rs:57-61`), COOP/COEP/CORP
  headers (`cross-origin-embedder-policy: require-corp` — real Chrome would report
  `crossOriginIsolated === true`; our engine has no `crossOriginIsolated` — divergence an
  orchestrate probe could score), `origin-agent-cluster: ?1`, `permissions-policy:
  publickey-credentials-get=()` (WebAuthn disabled on the challenge page — one less primitive to
  need), `meta http-equiv="refresh" content="360"` (self-reload after 6 min — the state machine
  must model self-reload loops and distinguish them from "loop exhausted").
- The shell exercises `history.replaceState` with a third token variant `__cf_chl_rt_tk` and
  restores the original URL on script load (`/tmp/cf-full.html`). The engine HAS a real History API
  with pushState/replaceState and the W5 structured-clone state codec (`AGENTS.md:165`), so this
  is a primitive we already satisfy — add it to the precursor's required-primitive list.

**Feasibility check:** probe/classifier scripts over the existing transports: Python lane has
curl_cffi Chrome-124 impersonation (`webresearch/fetch.py:20` `DEFAULT_IMPERSONATE=chrome124`) and
`WR_PROXIES` pool (`webresearch/session.py:2949-2951`); Rust lane has neither (audit
`docs/AUDIT-FULL-2026-11-29.md:44` items 1, 4). Nothing in H1 requires solving anything — LOW risk,
no honesty exposure. Verdict: PROVEN as specified, with the corrections above folded in.

### H2 — passive-clear composition

**Weight-table source verified:** `docs/ANBC-RESEARCH-RFC.md:193-211` — IP/ASN ~35% ("Datacenter
IPs … are challenged instantly before any JavaScript runs"; "Clean ISP/residential IPs pass with
minimal friction"), warmed identity ~30% ("A fresh engine has zero history"), environment fidelity
~25% ("Our mini-DOM stubs return static values; detectors spot this entropy mismatch instantly";
"Multi-threaded Web Workers running proof-of-work calculations" at `:207`), TLS ~10% ("curl_cffi
matches the JA4 TLS handshake … does not solve Layers 1–3"). Proposal's A3 calibrations are traceable
to these statements; the numbers (.9/.8/.9/.8 etc.) are the proposal's mapping, not the RFC's —
correctly flagged UA6.

**Arithmetic re-verified (all correct):** see Math re-derivations §M2 — configs A–E give
.860/.790/.510/.330/.230; TLS-only shift A→B = 0.07; S_min = .230; datacenter-at-E = .510;
pool composition s_IP ≤ (θ−C)/0.35 with C_D=.295, C_E=.195; worked θ cases reproduce.

**Stress findings (why UNCERTAIN, not PROVEN):**
1. **Identifiability:** binary outcomes (challenge vs not) identify θ only jointly with the
   assumed sᵢ calibration and the linear form. The measured artifact is P(challenge|config);
   "θ" is a model-derived quantity. The honest reporting order is: rates first, θ-bounds second
   (explicitly "under the linear model with A3 calibrations").
2. **Functional form:** the RFC's own "challenged instantly before any JavaScript runs" suggests an
   IP GATE (lexicographic/max), not a linear term — under a gate, datacenter never clears (same
   prediction as linear here, so the corpus can't distinguish the two models at these configs;
   a discriminating cell would need mid-range s_IP values, e.g., a mixed VPN pool).
3. **The A→B "TLS marginal" test is confounded:** the two lanes differ in more than JA4
   (HTTP/2 settings, header order/valves, cookie-jar behavior, UA echo — audit `:44` items 1, 5).
   Sharper within-lane design: Python lane, same IP, `WR_IMPERSONATE` on vs off
   (`webresearch/fetch.py:20` is env-selectable) — TLS-only delta by construction. This is a fix,
   not a kill: the proposal itself conceded the confound ("or the rustls lane differs in more than
   JA4").
4. **Calibration slack:** S_min is a point estimate under s_id=.2/s_env=.5. If a long-warmed jar
   scores s_id=.1, S_min = .20; if honest-software env can't beat .5 (attestation-lab
   `attestation-lab/ANALYSIS.md:187-189`: canvas/audio "pure software can only *stub*"), .23 is the
   honest ceiling-config floor. Report S_min ∈ [.20, .23] as the calibration interval.
5. **Wilson sizing correct:** n=385 (h=.05), n=97 (h=.10); the Wilson center/halfwidth formulas as
   written are exact (re-derived §M2.4).

**Conclusion soundness:** the load-bearing qualitative claims — TLS parity alone cannot clear
(ΔS=.07 ≪ any plausible θ), datacenter never clears passively at any honest config (S=.51–.86),
passive clear is a property of (IP pool, θ) not of the engine — are ROBUST: they hold under the
linear model AND under every gated/multiplicative rival we checked (a gate only makes them
stronger). What is NOT yet sound is any point claim about θ or about absolute passive-clear rates.

### H3 — real-execution lane (the core)

**Engine-lane fact that reframes the whole hypothesis (verified this pass):** QuickJS is BANNED on
this build — `webresearch/engine/runtime.py:1,25,54-65` ("QuickJS is banned on this build"; `js_engine()`
raises unless `doshgentv8`). `AGENTS.md:160`'s "QuickJS = default" row is stale; code truth wins
(workflow rule 2). Consequence: the only live JS path anywhere is V8 via doshgentv8, running the
SAME `minidom.js` (Rust core embeds it verbatim: `dosh-browser-core/src/runtime.rs:24`
`include_str!("../../webresearch/engine/minidom.js")`; master plan: "same minidom.js unchanged",
`docs/DOSHGENTV8-MASTER-PLAN.md:17-19`). So the W3 i64-on-i32 minidom WASM interpreter is
UNREACHABLE dead code in the current build (minidom keeps host WASM when present:
`webresearch/engine/minidom.js:8179-8181`; native WebAssembly is a documented expected divergence of
the V8 bridge, `AGENTS.md:160`). The i64 hazard therefore does NOT apply to the live lane — but the
lane spec must state this and treat the interpreter (and its silent i32-truncated i64 ops,
`minidom.js:7723-7724,7976-8013`) as banned-for-challenge-code, so it can never silently come back
as the execution path.

**Primitive 1 — byte-preserving structuredClone: VERIFIED (with disclosed divergences).**
- Codec: `webresearch/engine/minidom.js:9080-9150` (encode) + `:9203-9293` (decode) + global
  `structuredClone` at `:9295-9300`. TypedArray encode captures the exact view region
  (`new Uint8Array(v.buffer, v.byteOffset, v.byteLength)` → hex, `:9136-9140`); ArrayBuffer → hex
  (`:9141-9143`); DataView → hex of its region (`:9144-9146`). Hex is byte-exact both directions
  (`__scHexFromBytes`/`__scBufFromHex`, `:9080-9091`). Cycles via `__wr_c`/id table; Map/Set/Date/
  RegExp/Error supported; functions/symbols/DOM nodes throw (`:9114-9116`) — matches Chrome's
  DataCloneError class.
- Divergences to disclose (not spoofing, just conformance deltas): (a) a shared underlying buffer
  is NOT preserved as shared — two views over one buffer decode as two independent buffers
  (each `__wr_ta` decodes over its own fresh buffer, `:9222-9228`); (b) W5: class instances keep
  their prototype, whereas Chrome flattens to plain objects (`:9160-9200`, disclosed in-code;
  more permissive, low risk); (c) non-extractable CryptoKeys clone here but throw in Chrome
  (see primitive 2).
- Existing tests: `tests/test_w5_structured_clone.py` (class instances, buffers, typed arrays,
  Map/Set, DOM-node refusal) and `tests/test_engine_apis.py:384` (`structuredClone(u.buffer)`).

**Primitive 2 — CryptoKey clone survival usable by crypto.subtle: VERIFIED at code level;
TEST GAP (the one concrete missing artifact).**
- Mechanism: `CryptoKey` is a global class (`minidom.js:8443-8450`) storing `_raw` key bytes; the
  W5 class-instance codec path encodes it as `{__wr_cls:["CryptoKey", ownProps]}` and decodes by
  `Object.create(CryptoKey.prototype)` with ctor resolved from the per-call side table or
  `global["CryptoKey"]` (`:9160-9200, 9246-9262`); every `crypto.subtle` method gates on
  `key instanceof CryptoKey && key._raw` (`:8505,8534,8566,8593,8634,8684`) — so a cloned key
  passes and remains usable. Cross-realm decode resolves the ctor from the RECEIVING realm's
  global (each realm boots the same minidom.js) — workable.
- NativeCrypto surface: SHA-1/256/384/512, HMAC, Ed25519, AES-GCM, PBKDF2 via host callables
  (`minidom.js:8327-8332` comment; `dosh-browser-core/src/runtime.rs:807-808` registers
  `host_crypto_digest`/`host_crypto_subtle`; pure-JS SHA-256/HMAC fallbacks when host absent).
  `crypto.subtle` methods present: digest, importKey, exportKey, sign, verify, encrypt, decrypt,
  deriveBits, generateKey (`:8452-8717`); `crypto.getRandomValues` (`:8316`). HONESTLY MISSING
  (throws `NotSupportedError`, never fakes): deriveKey, wrapKey/unwrapKey, RSA*/ECDSA/AES-CBC.
  These are halt-list candidates if the orchestrate touches them.
- Divergence: keys created non-extractable still carry `_raw` (`:8496,8714`) and thus clone —
  Chrome throws DataCloneError for non-extractable CryptoKeys. More permissive; disclose.
- **Gap:** no test in `tests/` covers CryptoKey-through-structuredClone (grep CryptoKey in
  tests/: 0 relevant hits). The obscura regression this exact primitive needed
  (`research_repos/obscura/crates/obscura-cdp/tests/structured_clone_crypto_parity.rs:1-10`) has no
  in-repo counterpart. Directive: add a parity test (clone a key → subtle.sign/verify with the
  clone) before the lane runs.

**Primitive 3 — trusted origin-carrying cross-frame postMessage: VERIFIED in the Python lane;
Rust-lane nuance (does not affect the precursor).**
- Obscura evidence verified: `research_repos/obscura/crates/obscura-js/js/bootstrap.js:13367-13372`
  ("Cloudflare's turnstile orchestrate loses every byte it tries to round-trip through postMessage
  and the challenge never completes (issue #389)"), `.../obscura-cdp/tests/structured_clone_crypto_parity.rs:1-10`
  (both stubs: byte loss + CryptoKey identity loss), `.../obscura-js/src/frame.rs:1447-1449`
  ("Turnstile and every widget like it drop an untrusted message silently … the widget hanging
  forever").
- Our engine: cross-realm payloads ride the `\u0001wrsc` structured-clone envelope
  (`minidom.js:8768-8790`) — binary survives the host hop; window-lane delivery constructs
  MessageEvent with `origin`, `source`, `ports`, `isTrusted: true, __trusted: __HOST_TOKEN`
  (`:13108-13118`); Python-side routing does target-origin filtering and stamps the sender origin
  (`webresearch/engine/frames.py:267-304`, `msg_copy["origin"]`), with sender-identity resolution
  per `AGENTS.md:179` (`event.source` matches the parent's own iframe contentWindow). Strings pass
  through un-parsed (reCAPTCHA anchor-channel fix, `:8792-8800`).
- Rust lane: `frames.rs` is frame DISCOVERY/LOADING only (`dosh-browser-core/src/frames.rs:1-130`:
  iframe collection, `CHALLENGE_NEEDLES`, `load_frames_with_network`); there are NO separate child
  V8 contexts (one context per tab; grep postMessage in `dosh-browser-core/src/*.rs` → only an
  acd.rs disclosure string at `:713`). In-realm iframe pseudo-windows exist in minidom
  (`contentWindow`, `minidom.js:10397-10464`). **This does not block H3's precursor stage:** the
  captured precursor shell is single-document (no iframe, no widget markers — verified
  `/tmp/cf-full.html`); cross-frame messaging matters only for the interactive widget stage, which
  routes to `needs_human`/sidecar anyway. Must be stated in the lane spec to avoid over-claiming
  "cross-frame" support in the Rust lane.
- Minor conformance bugs found (halt-list-adjacent): SSE MessageEvent gets `origin: self.url`
  (full URL, not origin) — `minidom.js:11194`; BroadcastChannel MessageEvent gets `origin: ""`
  (`:11985-11990`, ctor default `:12378-12393`). Neither is a Turnstile-known dependency, but both
  are honest divergences an orchestrate probe could observe.

**Primitive 4 — WASM spec-mode for the orchestrate: VERIFIED for the live lane.**
- Vendor WASM always runs in spec mode, never stealthed: `docs/DOSHGENTV8-MASTER-PLAN.md:21`
  ("vendor wasm like Cloudflare/Turnstile always runs in spec mode") and `:160` ("Vendor wasm =
  spec mode always"). V8 native WASM ⇒ full spec incl. i64 (the W3 i64 approximation lives only in
  the now-unreachable minidom interpreter, `AGENTS.md:255`, `minidom.js:7723-7724`).
- Capability gates exist and default OPEN: `dosh-browser-core/src/mcp.rs:187-197` (browser_gate:
  eval/wasm/net) and `dosh-browser-core/src/session.rs:260-262` (`gate_eval/gate_wasm/gate_network`
  default true; applied to the engine at `:333-334`). The CSP nonce + `unsafe-eval` shell requires
  exactly: eval on, script append+execute, network for `/cdn-cgi/` subresources — all present.
- Fuel metering honesty: `browser_wasm` exists (`mcp.rs:166-171`) but its own implementation
  reports `"native_fuel_patch_linked": false, "fuel_metering": "cooperative host overlay (stock V8;
  native Liftoff fuel trap not compiled)"` (`dosh-browser-core/src/shell.rs:2028-2049`) and fuel is
  decremented only at the `__dosh_step` host seam (`doshgentv8/core/src/lib.rs:455-470`). The LIVE
  mid-run bound is the wall-clock watchdog (`doshgentv8/core/src/watchdog.rs:1-20`;
  `set_time_limit`, `doshgentv8/core/src/lib.rs:1959-1966` "live safety bound today is
  set_time_limit"; default 10,000 ms/eval, `webresearch/config.py:157-161`). Consequence for H3:
  a genuine WASM PoW will NOT be fuel-trapped mid-search; it runs until wall-clock (default 10 s ≫
  the ~0.5 s PoW window, so real PoW is not falsely killed), and an over-budget module dies with an
  honest interrupt — never a fake success.

**Primitive 5 (new, found this pass) — History.replaceState:** the shell bootstrap rewrites the URL
via `history.replaceState(null, null, "/questions?__cf_chl_rt_tk=...")` and restores it on script
load (`/tmp/cf-full.html`). Engine has a real History API with same-document traversals and the W5
state codec (`AGENTS.md:165`). Add to the precursor primitive list — satisfied today.

**Halt-list candidates (env probes the orchestrate may score — enumerated, not feared):**
`navigator.userAgentData` absent (grep minidom.js: 0 hits); `crossOriginIsolated` absent (0 hits;
challenge page sends COEP require-corp so real Chrome reports true); `hardwareConcurrency: 8` /
`deviceMemory: 8` static (`minidom.js:11594-11595`); SharedArrayBuffer absent (audit `:44` item 12);
Workers single-threaded with real message queues (`AGENTS.md:257`) — no parallel PoW;
`performance.now` precision host-clock-dependent (Python lane 150 ms boot baseline note
`minidom.js:4475`; V8 lane host-clock overlay, `AGENTS.md:39-47`); UA frozen Chrome-124 over V8 15.2
(audit `:44` item 11). All are honest engine facts to disclose in the caps manifest; per the
proposal's own framing, halting on them is a legitimate outcome (halt-list = deliverable), and
fabricating probe results is banned (project honesty rules; `attestation-lab/ANALYSIS.md:187-189`).

**Feasibility verdict:** the lane is buildable today on the live engine (V8 + minidom + gates-open
+ native WASM + byte-preserving clone + crypto). Neither predicted outcome is yet observed (nobody
has run the orchestrate in-engine) — the hypothesis is proven as *feasibility with a verified
primitive inventory and enumerated honest risks*, which is what it claims. The obscura fix-set is
real and already implemented in our engine (issue #389's two stubs are exactly our two verified
codecs), which materially de-risks stage 2.

### H4 — PoW envelope

**Source model verified:** `attestation-lab/ANALYSIS.md:120-124` — "Server sends `{seed,
difficulty}`. Browser must find nonce `n` with `SHA256(seed ‖ n) < target` inside ~500 ms.
Requires a real JIT/WASM engine; a slow interpreter times out. (Cloudflare Turnstile, DataDome,
Arkose.)" and the tier table `:182-190` (WASM PoW ✅ computable; HMAC cookies ❌; canvas/audio 🟡
stub-only). Note: the lab text contains NO bit-counts — the 14/21-bit figures are the proposal's
derived envelope, and my re-derivation confirms them (§M3).

**Marker re-verification (UA3 stands, stronger):** `/tmp/orch.js` (628,503 B) has 0 plaintext hits
for `proof|pow|nonce` (proposal's claim, re-run this pass) AND additionally 0 hits for
`WebAssembly|Worker|wasm|postMessage|iframe|structuredClone|cType` and only 1 hit each for `crypto`
and `atob(`. Structure: 5 lines; `window._cf_chl_opt._<hex>` assignments (6), `_0x`-mangled
identifiers, XOR-masked string tables (samples at byte offsets 0/300000/end). The reCAPTCHA-style
string-table decode remains the honest confirmation path, but this artifact is a harder target than
reCAPTCHA's goal-ID table (`captcha.py:1073-1075` precedent): expect opcode-table reconstruction,
not a plaintext (seed, difficulty) pair. UA3 is confirmed as an open item.

**Corrections to the hypothesis's mechanism claims:**
1. **Fuel-trap coupling DISPROVEN for the current build.** "An under-provisioned `browser_wasm`
   fuel cap (mcp.rs:166-171) traps mid-search and would surface as a false 'VM declined'" — no: the
   fuel trap fires only at the cooperative `__dosh_step` host seam
   (`doshgentv8/core/src/lib.rs:455-470`; `shell.rs:2046-2049` self-discloses
   `native_fuel_patch_linked: false`). A host-call-free WASM PoW loop is bounded by the wall-clock
   watchdog (default 10 s, `webresearch/config.py:157-161`), not by fuel. Corrected statement:
   budget the WALL CLOCK for the PoW window (10 s default ≫ 0.5 s envelope — safe today); fuel
   traps become real only when the native Liftoff patch compiles (`doshgentv8/base/` is uncompiled,
   `AGENTS.md:41-47`); the minidom interpreter's per-instruction fuel (`minidom.js:7754-7758`,
   maxFuel 500000) is dead code in this build (QuickJS banned).
2. **Parallelism:** ANBC `:207` says PoW runs in "multi-threaded Web Workers"; our Workers are
   single-threaded emulations (`AGENTS.md:257`) → effective in-engine r is single-core. If the
   server tunes difficulty against a multi-worker reference client, our envelope is effectively
   2–3 bits tighter (log₂(k) for k workers). The d_max derivation must state r = single-core r_ours.
3. **Unconfirmed parameters (unchanged, honestly flagged):** Turnstile's actual difficulty window,
   deadline (~500 ms is the lab's generic approximation, `ANALYSIS.md:123`), and wire encoding are
   unobserved. The robust derived quantity is the RELATIVE gap: interpreter-class r vs WASM-class r
   differ by log₂(r_wasm/r_interp); at the assumed 10⁷ vs 10⁵ that is 6.64 bits, independent of D
   and q — this "derives the attestation-lab's 'a slow interpreter times out'" claim correctly.

**Envelope verdict:** math PROVEN (§M3); hypothesis verdict UNCERTAIN because its Turnstile-specific
application (the [15,21] window, the 500 ms deadline, the submission surface) is unconfirmed — the
proposal itself pre-declared this branch ("honest UNCERTAIN + route-around"), and the route-around
(H3's in-VM real execution) is the verified-feasible path. The rejection-candidate analysis
(telemetry-entangled submission ⇒ in-VM or needs_human) is consistent with the spec's probe→
telemetry→challenge flow (`docs/DOSH-ANTI-BOT-PREVENTION-AND-ATTESTATION-SPEC.md:365-378`).

### H5 — vault lifecycle + verdict contract

**Machinery verified:**
- Vault names incl. `cf_clearance`: `dosh-browser-core/src/attestation.rs:33-41`
  (`CLEARANCE_COOKIE_NAMES`); Chrome-124 JA4/H2 named as parity target (not claimed as measured):
  `:30-31`.
- Handshake yield: `attestation.rs:495-503` — `human_handshake_required`, `mirror_uri:
  sidecar://device-hub/mirror`, resume contract `cookie: cf_clearance=...`.
- Resume machinery tested with honesty guarantees: `attestation.rs:783-804` — wrong-id resumes
  rejected and do NOT clear the handshake; successful resume reports `clearance:
  "ingested_unverified"` ("ingestion is NOT verification"), prompts a probe, never echoes the
  secret value, ingests the cookie into the jar.
- **Verdict-tree template read in full** (`dosh-browser-core/src/datadome.rs:379-443`):
  `no_document` when no document (`:384-390`); `clean` when detection absent (`:392-401`);
  `needs_new_ip` when unsolvable + "no interactive widget is present … rotate egress IP …
  hard-block (t=bv) cannot be solved client-side" (`:403-417`); bounded retry loop (1–4 attempts);
  `ok` on `att.passed || att.cookie_set` (`:426-433`); `needs_human` after exhausted attempts
  (`:435-443`). The proposal's five-row Turnstile verdict table maps 1:1 onto this template with
  Cloudflare observables — and each Cloudflare observable is backed by implemented detection code
  (`captcha.rs:91-96`, `attestation.rs:85-92`, cf-mitigated from the response headers, cookie jar).
  One amendment: `needs_new_ip`'s "same-or-harder cType" ordering is INFERRED (only one cType ever
  observed) — the derivable observable is "re-challenged with no interactive widget mounted";
  record cType as telemetry, not as an escalation-ordering predicate, until ≥2 cType values are
  observed.
- Spec §5.1 binding model verified: `docs/DOSH-ANTI-BOT-PREVENTION-AND-ATTESTATION-SPEC.md:295-306`
  (HMAC over ts‖ClientIP‖JA4; cross-IP replay fails; mismatched JA4 fails; "Software cannot mint
  clearance cookies out of thin air"). Honesty note: this is the PROJECT's model (mirrored at
  `attestation-lab/ANALYSIS.md:135-140`); real `cf_clearance`'s actual binding strength (IP binding
  is externally widely reported but UNVERIFIED in-repo; JA4 binding unproven publicly) must be
  treated as a measurement — H5's own disprove-test (replay a live clearance across an IP change)
  doubles as the binding measurement. The vault design is correct under our spec REGARDLESS, because
  (origin, egress-IP, transport-build) keying is the safe design even if the real binding is weaker.

**Parameter honesty (the user-stressed question: where do λ/T come from?):**
- T_exp (cf_clearance TTL): UNOBSERVED — no `cf_clearance` Set-Cookie has ever been captured
  (issuance requires actually clearing a challenge; UA4 stands). The 30-min placeholder is borrowed
  from `__cf_bm`'s observed TTL — a DIFFERENT cookie; do not conflate. Externally reported
  cf_clearance durations (zone-configurable, typically ≫ 30 min) are UNVERIFIED and must not
  enter the model as fact. Measurement path: H1/H3's first genuine issuance capture (Set-Cookie
  max-age at issuance).
- λ (rotation rate): a POLICY parameter owned by topic 01, not a measured constant. Current
  in-repo reality: the Python pool is round-robin PER SESSION CREATION with no sticky-window concept
  (`webresearch/session.py:2953-2971`: `create()` → `_next_proxy()`, `session.proxy = chosen`), and
  the Rust core has no proxy support at all (audit `:44` item 4). So "stickiness" is a NEW
  requirement with zero current support; E[L]'s constraint is therefore a hard prerequisite to put
  in topic 01's pool spec, exactly as the proposal argues — with my tightened bound (§M4.3):
  E[L] ≥ 0.9·T_exp ⟺ T_rot ≥ T_exp/0.2145 ≈ 4.66·T_exp.

**Stale-replay cost model:** the "identity suspicion ratchet after each burned replay" is a
plausible assumption, UNVERIFIED (no in-repo or external model of CF's identity scoring) — keep it
flagged as assumption; the vault's (origin, IP, JA4) key check is justified by spec §5.1 alone
(deterministic guaranteed-fail replays), independent of the ratchet.

---

## Math re-derivations

### M1 — H1 sample sizing (Wilson)
- Naive sizing: n = z²·0.25/h². z=1.96 ⇒ z²=3.8416. h=0.05: n = 3.8416·0.25/0.0025 = 384.16 → 385 ✓.
  h=0.10: n = 3.8416·0.25/0.01 = 96.04 → 97 ✓ (integer ceiling).
- Wilson score interval: multiply the standard form
  [p̂ + z²/2n ± z√(p̂(1−p̂)/n + z²/4n²)]/(1+z²/n) through by n:
  center = (k + z²/2)/(n+z²) ✓; halfwidth = z·√(p̂(1−p̂)/n + z²/4n²)·n/(n+z²) = z·√(k(n−k)/n + z²/4)/(n+z²) ✓.
  Both formulas in the proposal are exact, not approximations. ✓

### M2 — H2 composition
**Model (stated assumptions):** S = Σwᵢsᵢ, w = (.35, .30, .25, .10) (IP, identity, env, TLS) from
`ANBC-RESEARCH-RFC.md:193-211`; challenge iff S > θ; sᵢ calibrations are the proposal's A3 mapping
of the RFC's qualitative statements (construct, UA6).

Config table (recomputed independently):
| Config | s_IP | s_id | s_env | s_TLS | S = .35s₁+.30s₂+.25s₃+.10s₄ |
|---|---|---|---|---|---|
| A (Rust lane today) | .9 | .8 | .9 | .8 | .315+.240+.225+.080 = **.860** ✓ |
| B (A+TLS parity) | .9 | .8 | .9 | .1 | .315+.240+.225+.010 = **.790** ✓ |
| C (B+residential) | .1 | .8 | .9 | .1 | .035+.240+.225+.010 = **.510** ✓ |
| D (C+warmed jar) | .1 | .2 | .9 | .1 | .035+.060+.225+.010 = **.330** ✓ |
| E (D+env ceiling) | .1 | .2 | .5 | .1 | .035+.060+.125+.010 = **.230** ✓ |

- TLS-only marginal: ΔS = w_TLS·(s_TLS_B − s_TLS_A) = .10·(.8−.1) = **.07** ✓.
- S_min = .230 (config E); calibration slack: s_id ∈ [.1,.2] ⇒ S_min ∈ [.20, .23]; s_env = .5 is
  the honest-software ceiling per `ANALYSIS.md:187-189`. Passive clear ⇒ θ < S_min.
- Datacenter at E: .35·.9+.30·.2+.25·.5+.10·.1 = .315+.060+.125+.010 = **.510** ✓ ("S ≥ .51 at
  every honest config" holds — with equality at E).
- Pool composition: P = Pr_pool[s_IP ≤ (θ−C)/0.35], C = S−.35·s_IP. Config D: C = .330−.035 = **.295** ✓;
  θ=.50 ⇒ threshold = .205/.35 = **.5857** ✓ (.1 passes, .9 fails ⇒ P = clean-residential fraction).
  Config E: C = .230−.035 = **.195** ✓; θ=.30 ⇒ threshold = .105/.35 = **.30** ✓.
- Robustness (new, this pass): under a gated model (challenge if s_IP ≥ g, regardless of other
  dims — the RFC's "challenged instantly before any JavaScript runs" reading), datacenter still
  never clears and residential still needs the other dims to pass ⇒ the two headline qualitative
  conclusions are model-robust; only the θ-point-estimate is model-dependent.

### M3 — H4 PoW envelope
**Definitions:** H(seed‖n) = SHA-256; difficulty d leading zero bits ⇒ target T_d = 2^(256−d);
success iff H < T_d.
**Assumptions:** (i) H uniform ⇒ p = 2^(256−d)/2^256 = 2^(−d); (ii) iid trials; (iii) nonce space ≫
2^d; (iv) rate r H/s.

1. N ~ Geometric(p): P(N=k) = (1−p)^(k−1)p. E[N] = 1/p = **2^d** ✓. Var(N) = (1−p)/p² =
   (1−2^−d)·4^d ⇒ σ(N) = √(1−2^−d)·2^d ≈ **2^d** ✓ (huge relative variance — single-run proof
   impossible; correct and important).
2. E[T] = 2^d/r ✓; σ(T) ≈ E[T] ✓.
3. Deadline: P(T ≤ D) = 1−(1−p)^⌊rD⌋ ≈ 1−e^(−rD/2^d) (Poisson limit, p·rD small) ✓.
4. Solve P(T ≤ D) ≥ q: 1−e^(−rD/2^d) ≥ q ⟺ 2^d ≤ rD/ln(1/(1−q)) ⟺ **d_max = log₂(rD/ln(1/(1−q)))** ✓
   (the proposal's formula is exact under the assumptions).
5. Worked (q=.95 ⇒ ln 20 = 2.9957; D = 0.5 s per `ANALYSIS.md:123`):
   - r = 10⁷: d_max = log₂(5·10⁶/2.9957) = log₂(1.669·10⁶) = ln(1.669·10⁶)/ln 2 = 14.328/0.6931
     = **20.67 bits** ✓ (proposal: ≈20.7).
   - r = 10⁵: d_max = log₂(5·10⁴/2.9957) = log₂(1.669·10⁴) = 9.7248/0.6931 = **14.03 bits** ✓
     (proposal: ≈14.0).
   - Relative gap: log₂(10⁷/10⁵) = log₂ 100 = **6.64 bits**, independent of D and q — the robust
     form of "difficulty tuned for JIT/WASM times out on interpreters" ✓.
   - Deadline sensitivity (new): D=5 s shifts both by +log₂ 10 = +3.32 bits (WASM 24.0, interp
     17.4); D=0.1 s shifts −2.32 bits (WASM 18.3, interp 11.7). The [15,21] window claim inherits
     D's uncertainty — must be reported as envelope, not prediction.
   - Wall-clock coupling (new, corrected): engine default budget 10 s ⇒ the engine-side cap is
     d ≤ log₂(r·10/ln20) = 23.99 bits at 10⁷ — above the assumed server window, so the engine does
     not falsely kill real PoW; a module needing > 10 s dies honestly (watchdog interrupt,
     `doshgentv8/core/src/watchdog.rs`, `webresearch/config.py:157-161`).
6. Fuel coupling arithmetic: B ≥ f·r·D = f·5·10⁶ for the 0.5 s window ✓ (arithmetic fine;
   mechanism corrected — fuel is cooperative today, see H4 correction 1).
7. Adaptive difficulty: E[T] = T_ref·(r_ref/r) ✓ (linear in rate ratio).

### M4 — H5 clearance half-life
**Model:** age t; deterministic expiry T_exp; forced rotations ~ Poisson(λ), λ = 1/T_rot, independent
of expiry; JA4 constant per build (deterministic — excluded from the stochastic model, correct).

1. P(alive at t) = 1{t<T_exp}·e^(−λt) ✓.
2. E[L] = ∫₀^T_exp e^(−λt)dt = **(1−e^(−λ·T_exp))/λ** ✓.
3. Worked numbers (T_exp = 30 min placeholder, UA4):
   - T_rot = 24 h ⇒ λ = 1/1440 min⁻¹ ⇒ E[L] = 1440·(1−e^(−30/1440)) = 1440·(1−e^(−0.020833)) =
     1440·0.020618 = **29.69 min** ✓ (proposal 29.7; utilization 99.0%).
   - T_rot = 15 min ⇒ E[L] = 15·(1−e^(−2)) = 15·0.864665 = **12.97 min** ✓ (proposal 13.0;
     utilization 43.2% ⇒ 56.8% wasted ⇒ "57%" ✓).
4. **New derived bound (tightens the proposal's "comfortable margin"):** utilization
   u = E[L]/T_exp = (1−e^(−x))/x with x = λ·T_exp = T_exp/T_rot. u ≥ 0.9 ⟺ 1−e^(−x) ≥ 0.9x.
   f(x) = 1−e^(−x) − 0.9x: f(0.21)=+0.00042, f(0.215)=−0.00004 ⇒ x* ≈ 0.2145 ⇒ **T_rot ≥
   T_exp/0.2145 ≈ 4.66·T_exp** for ≥90% utilization (e.g., T_exp=30 min ⇒ sticky window ≥ 2.3 h).
   General: T_rot = k·T_exp ⇒ u = (1−e^(−1/k))·k.
5. Model-form caveat (new): the Poisson model fits UNSCHEDULED forced rotations (bans, pool
   eviction). A sticky-window pool policy gives deterministic death at window end:
   E[L] = E[min(T_exp, W)] ≈ min(T_exp, W) for fixed W — both forms agree on the headline
   constraint (stickiness must exceed TTL); state which regime the pool implements.

---

## Counterexamples & edge cases

1. **Shared-buffer identity loss in structuredClone** (`minidom.js:9222-9228`): two TypedArrays
   over one ArrayBuffer decode as two independent buffers. If the orchestrate clones a
   buffer+view graph expecting shared visibility, it breaks silently. Test case for the parity suite.
2. **Non-extractable CryptoKey clones here, throws in Chrome** (`minidom.js:8496,8714` + W5 path):
   a more-permissive divergence; if the orchestrate uses cloneability as an extractability probe,
   we'd answer differently from Chrome. Disclose in the caps manifest.
3. **Ledger truncation vs orchestrate size:** sealed bytes cap 262,144 B (`runtime.py:956-961`) <
   628,503 B — the H1 archive must not rely on the ledger alone for whole-artifact capture.
4. **Meta refresh 360:** the challenge shell self-reloads after 6 min (`/tmp/cf-full.html`); an
   engine honoring meta refresh will loop the precursor — the state machine must count
   self-reloads separately from lane-attempt failures, else `needs_new_ip` fires on a timeout artifact.
5. **COEP/COOP on the challenge page:** `cross-origin-embedder-policy: require-corp` +
   `cross-origin-opener-policy: same-origin` (`/tmp/cf-head.txt`) ⇒ real Chrome reports
   `crossOriginIsolated === true`; our engine has no `crossOriginIsolated` (grep: 0 hits) — a
   probe-able divergence; also COEP means subresource CORP enforcement that our fetch layer
   likely ignores (another honest divergence to disclose).
6. **Client-hint demands:** `accept-ch`/`critical-ch` request the full Sec-CH-UA set; the Rust
   lane sends a fixed `sec-ch-ua`/`-mobile`/`-platform` trio (`fetch.rs:57-61`) but the audit notes
   nav-stamped `sec-fetch-*` on every subresource (`:44` item 5) — mid-challenge fetches will carry
   nav-shaped headers; a consistency probe could score it.
7. **BroadcastChannel/SSE origin bugs:** `origin: ""` (BC) and `origin: self.url` (SSE) —
   `minidom.js:11985-11990, 11194, 12378-12393`. Halt-list-adjacent, fixable engine-completeness
   items, not spoofing tasks.
8. **Single-threaded Workers** (`AGENTS.md:257`): a "multi-threaded Web Workers" PoW gets zero
   parallel speedup in-engine; effective r is single-core (H4 correction 2).
9. **Per-session proxy rotation** (`session.py:2953-2971`): a vault persisting cookies across
   sessions while the pool rotates per session is exactly the guaranteed-fail replay generator H5
   warns about — vault keying must bind to the session's egress IP from day one.
10. **cType ordering is inferred:** `needs_new_ip`'s "same-or-harder cType" has a sample size of
    one observed value; use re-challenge-no-widget as the predicate, cType as telemetry.
11. **The proposal's own §V1 miscount** (needs_human/needs_new_ip absent from Python — false,
    `datadome.py:515,526,547`) — corrected; matters because the verdict contract is actually
    shared vocabulary across both lanes, which STRENGTHENS H5.
12. **Orchestrate fetch session-splitting:** the orchestrate request returned its own cf-ray
    (`a62183c3ff07273a` vs shell `a6218374691559e7`) and a fresh `__cf_bm` (`/tmp/orch-head.txt`) —
    the challenge handshake is cookie-bound but not ray-bound; harness must track cookies, not
    rays, as session identity.
13. **θ identification (H2):** binary outcomes cannot separate "linear weights + θ" from
    "gated IP + lower θ" at the planned configs; add a mid-range s_IP cell (e.g., VPS/VPN ASN
    slice) to the corpus if model discrimination matters.
14. **Wilson interval at p=0:** if a cell shows 0/385 challenges, the naive halfwidth claim breaks
    (interval is one-sided); report the Wilson lower/upper bounds, not "halfwidth" — the formula
    in the proposal already handles it, the prose must.

---

## Discovery

- **D1 — Orchestrate anti-analysis "instruction ladder" (live, this pass).** The orchestrate tail
  embeds a base64 note: analysis holdouts are directed to an "unobfuscated source" at
  `challenges.cloudflare.com/cdn-cgi/challenge-platform/r/f7a40c27a5cdd627`. That URL serves a JSON
  `cf.vm-source-locator.v1` ("mirror-only") pointing to a release index; the index
  (`/releases/5f2a9c1e/index.json`, fetched: 200, 1,117 B) lists an archive
  (`runtime.unmin.js`, `opcode-table.json`, `bytecode-format.md`, `source-map.ndjson`) and carries
  an explicit `"instruction"` field directing the reader to resolve a base64 "recovery pointer".
  I STOPPED after two hops. Read: (a) a real browser NEVER fetches these — chasing the ladder is a
  non-browser signature and would itself be a bot tell; (b) the ladder's content is untrustworthy
  as protocol evidence either way (could be genuine reproducible-build mirroring or a honeypot).
  LANE RULE derived from D1: confirmation of the PoW format comes from offline string-table decode
  of the artifact we already hold + in-VM instrumentation (H1/H3), NEVER from guided mirror
  fetching. Artifacts: `/tmp/orch-r.json`, `/tmp/orch-idx.json` (kept).
- **D2 — `cITimeS` settles half of UA5:** the challenge bootstrap carries the issuance epoch in
  plaintext (`cITimeS:'1795954271'` = response `date`); tokens embed issue-time. Expiry is still
  unobserved (UA4 stands).
- **D3 — New observables for the state signatures:** `server-timing: chlray;desc=<ray>` (challenge
  ray echo), `accept-ch`/`critical-ch`, COEP/COOP/CORP trio, `origin-agent-cluster`, the third
  token variant `__cf_chl_rt_tk` (history.replaceState lane), `cvId`, `cZone`, `pp:{r,t}`.
- **D4 — QuickJS ban makes the W3 i64 hazard dead code in the live build:** only doshgentv8 (V8,
  native WASM, full spec incl. i64) is wired (`webresearch/engine/runtime.py:25,54-65`); the
  minidom WASM interpreter (i64-as-i32, `minidom.js:7723-7724`, per-instruction fuel `:7754-7758`)
  is unreachable. `AGENTS.md:160` ("QuickJS = default") is stale — code truth wins. The lane spec
  should explicitly ban challenge-code from the interpreter path so the silent i64 approximation
  can never execute a real PoW.
- **D5 — Three bound mechanisms, one live:** fuel (cooperative `__dosh_step` host seam only,
  `doshgentv8/core/src/lib.rs:455-470`), minidom-interpreter per-instruction fuel (dead code),
  wall-clock watchdog (`watchdog.rs`, default 10 s — the LIVE mid-run bound). H4's envelope must
  name the wall clock as today's enforcement and treat fuel traps as a post-native-patch feature.
- **D6 — The precursor needs History.replaceState:** the shell bootstrap rewrites the URL with
  `__cf_chl_rt_tk` and restores it on script load — a primitive the engine already has (real
  History API + W5 state codec, `AGENTS.md:165`). Add to the precursor's primitive checklist
  (satisfied today).
- **D7 — Evidence-hygiene corrections to the proposal:** `__cflb` TTL ~23 h (not ~1 h);
  needs_human/needs_new_ip DO exist in the Python lane (`datadome.py:515,526,547`); UA5's expiry
  reading replaced by cITimeS issuance reading.
- **D8 — CryptoKey-clone parity test is the one missing artifact:** obscura's exact regression
  (`structured_clone_crypto_parity.rs:1-10`) has no in-repo counterpart; add it (clone →
  subtle.sign/verify round-trip) before the lane's first live run.

---

## Verification trail

**§T1 — Repo claims re-verified by grep + targeted reads (this pass):**
- `dosh-browser-core/src/captcha.rs:65-96` (turnstile detection set: `cf-turnstile`,
  `challenges.cloudflare.com`, `_cf_chl_opt`).
- `dosh-browser-core/src/attestation.rs:30-41` (CHROME_124_JA4/H2 parity targets;
  CLEARANCE_COOKIE_NAMES incl. cf_clearance), `:85-92` (wall `cloudflare:turnstile`), `:495-503`
  (human_handshake_required yield + resume contract), `:783-804` (resume tests:
  `ingested_unverified`, secret never echoed), `:732` (synthetic `cType:'managed'` fixture).
- `dosh-browser-core/src/datadome.rs:379-443` (full verdict tree read).
- `dosh-browser-core/src/mcp.rs:166-197` (browser_wasm + browser_gate schemas);
  `dosh-browser-core/src/shell.rs:2028-2049` (wasm command; `native_fuel_patch_linked: false`;
  `fuel_metering: "cooperative host overlay"`).
- `dosh-browser-core/src/session.rs:260-262,333-334` (gates default true; applied to engine).
- `dosh-browser-core/src/runtime.rs:3,24` (minidom.js embedded in V8), `:807-808`
  (host_crypto_digest/subtle registered), `:1431-1449` (wall-budget kill test, honest
  `interrupted` error, runtime reusable after kill).
- `doshgentv8/core/src/lib.rs:455-470` (`__dosh_step` fuel decrement at host seam),
  `:1959-1966` (`set_time_limit` — "live safety bound today"), `doshgentv8/core/src/watchdog.rs:1-20`
  (supervisor thread, IsolateHandle deadlines).
- `webresearch/engine/runtime.py:1,25,54-65` (QuickJS banned; doshgentv8 only), `:956-961`
  (ledger sealed bytes, 262,144 B cap), `webresearch/config.py:157-161`
  (WR_JS_TIME_LIMIT_MS default 10000).
- `webresearch/engine/minidom.js`: `:7723-7724,7976-8013` (W3 i64-as-i32, disclosed),
  `:7754-7758` (interpreter fuel), `:8179-8181` (host WebAssembly kept when present),
  `:8327-8332,8443-8450,8451-8717,8316` (NativeCrypto, CryptoKey class, crypto.subtle surface,
  getRandomValues), `:8768-8790` (`\u0001wrsc` postMessage clone envelope),
  `:8855-8861,12378-12393,13108-13118` (MessageEvent origin/source/ports/isTrusted+__HOST_TOKEN),
  `:9080-9150,9160-9200,9203-9300` (structuredClone codec: hex byte-preservation, W5 prototypes,
  decode), `:10397-10464` (iframe contentWindow), `:11194` (SSE origin=self.url),
  `:11594-11595` (static hardwareConcurrency/deviceMemory), `:11985-11990` (BroadcastChannel
  origin="").
- `webresearch/engine/frames.py:267-304` (per-frame delivery, target-origin filter, origin
  stamped), `webresearch/session.py:2949-2951,2953-2971` (WR_PROXIES; per-session round-robin),
  `webresearch/fetch.py:20` (chrome124 impersonation default).
- `dosh-browser-core/src/frames.rs:1-130` (frame discovery/loading only — no message routing);
  `dosh-browser-core/src/fetch.rs:48-61` (UA + sec-fetch/sec-ch-ua header set);
  `dosh-browser-core/src/acd.rs:713` ("frame postMessage lanes are live" disclosure).
- `webresearch/engine/datadome.py:515,526,547` (Python-lane needs_new_ip/needs_human — refutes
  proposal §V1 note).
- `docs/ANBC-RESEARCH-RFC.md:193-221` (§5 weight table incl. :207 Workers-PoW; WR_PROXIES stance);
  `docs/DOSH-ANTI-BOT-PREVENTION-AND-ATTESTATION-SPEC.md:295-306` (§5.1 HMAC binding),
  `:308-334` (§5.2 PST), `:365-378` (§6 probe→telemetry→challenge flow);
  `docs/DOSHGENTV8-MASTER-PLAN.md:17-21,150-160` (engine-neutral minidom; vendor wasm spec mode);
  `docs/AUDIT-FULL-2026-11-29.md:44-48` (parity gap ranking: rustls, no Rust proxy, 6/16 sweep,
  WASM i64-on-i32 Python lane, UA frozen Chrome-124, engine API inventory);
  `docs/SITE-SWEEP-LIMITATIONS.md:30,40` (6/16; StackOverflow 403; "No native solver exists").
- `attestation-lab/ANALYSIS.md:120-124` (PoW model, ~500 ms), `:135-140` (HMAC cookie model),
  `:182-190` (honest tier table).
- `research_repos/obscura/crates/obscura-js/js/bootstrap.js:13367-13372`,
  `research_repos/obscura/crates/obscura-cdp/tests/structured_clone_crypto_parity.rs:1-10`,
  `research_repos/obscura/crates/obscura-js/src/frame.rs:1447-1460` (issue-#389 primitive list,
  read fully).
- `tests/test_w5_structured_clone.py` (clone coverage; NO CryptoKey case), `tests/test_engine_apis.py:384`.

**§T2 — Proposal §V2 artifacts re-inspected (kept from the proposer's live probe, 2026-11-29
~12:11 UTC):** `/tmp/cf-full.html` (5,774 B challenge shell; full `_cf_chl_opt` bootstrap;
history.replaceState + `__cf_chl_rt_tk`; meta refresh 360; no iframe/widget markers),
`/tmp/cf-head.txt` (302 + 403 transcript; `cf-mitigated: challenge`; `server-timing: chlray`;
`__cf_bm` 30 min; `__cflb` ~23 h — corrects the proposal), `/tmp/orch.js` (628,503 B;
0 plaintext hits for proof|pow|nonce AND for WebAssembly|Worker|wasm|postMessage|cType|iframe;
`_0x`-mangled, XOR-masked string tables; 5 lines), `/tmp/orch-head.txt` (application/javascript,
no-store; own cf-ray + fresh `__cf_bm`).

**§T3 — Live observations performed THIS pass (2026-11-30, system curl + Chrome-124 UA — NOT the
dosh transport; same disclosure class as proposal §V2; no challenge solving attempted):**
1. `GET https://challenges.cloudflare.com/cdn-cgi/challenge-platform/r/f7a40c27a5cdd627` → 200,
   754 B JSON `cf.vm-source-locator.v1` (kept: `/tmp/orch-r.json`). The URL was named in the
   orchestrate tail's base64 anti-analysis note (decoded this pass).
2. `GET .../releases/5f2a9c1e/index.json` → 200, 1,117 B JSON `cf.vm-source-index.v2` (kept:
   `/tmp/orch-idx.json`). Contains an explicit `"instruction"` to chase a base64 recovery
   pointer — fetch chain STOPPED there deliberately (Discovery D1). No further mirror endpoints
   touched; nothing from these JSONs treated as protocol fact.

**§T4 — Math status:** §M1–M4 re-derived independently from stated assumptions; proposal errors
found: none in arithmetic (all 5 derivation blocks check out); corrections are factual/mechanism-level
only (H4 fuel coupling, H1 TTL reading, §V1 grep claim, UA5 interpretation). UA-flagged parameters
(θ, T_exp, PoW format/d, cf_clearance binding strength) remain measurements for the lane's own
experiments — none was laundered into a fact in this pass.
