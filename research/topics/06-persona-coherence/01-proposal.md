# Proposal — Persona coherence (v1)

## Internal reasoning

**What the verified evidence actually implies.** I re-checked every load-bearing claim of `00-brief.md` against the code, and the real situation is *worse and more precise* than the brief states. The engine does not merely have "low-entropy fingerprint surfaces" — it emits, on every page load, at least eight values that have **probability zero under the real macOS-Chrome population** (each verified this turn):

1. `navigator.appVersion` says **Chrome/128** (`webresearch/engine/minidom.js:11588`) while the UA sent over the wire and injected as `navigator.userAgent` says **Chrome/124** (`dosh-browser-core/src/fetch.rs:48`, `network.rs:66`, `runtime.rs:825`). In a real browser, `appVersion` is by spec the UA minus the `Mozilla/` prefix (WHATWG HTML, `NavigatorID.appVersion`); the two can never disagree.
2. `navigator.userAgentData` is **absent** (no occurrence anywhere in `minidom.js`), while the UA claims Chrome ≥ 101. Every real Chrome ≥ 101 on every platform exposes it. A site needs one `typeof` check.
3. `navigator.permissions.query()` returns `granted` **for every name** (`minidom.js:11616-11624`) while `Notification.permission` is `"denied"` (`:11950-11960`) and geolocation errors with `PERMISSION_DENIED` (`:11685-11697`). These surfaces reflect one permission store in a real browser; this combination cannot occur.
4. `canvas.toDataURL()` returns a **canned 1×1-pixel PNG** regardless of canvas size: `_canvasDataURL` (`minidom.js:5699-5710`) hashes `(size, __ops, canvas id, device facts)` and pastes the hash bytes into a fixed 1×1 PNG base64 template. The PNG IHDR of any real browser's output for a 300×150 canvas says 300×150, not 1×1.
5. The `__WR_*` host-fact globals (`__WR_DEVICE`, `__WR_UA`, `__WR_ENGINE='doshgentv8'`, …) are set as **plain enumerable `globalThis` properties** (`dosh-browser-core/src/runtime.rs:819-831`, `webresearch/engine/runtime.py:1030-1032`) with nothing deleting or hiding them — a page can read the *real* host's platform, CPU brand, machine model and GPU renderer straight off the global object, plus the literal string `doshgentv8`.
6. `Intl.DateTimeFormat().resolvedOptions().timeZone` is hardcoded `"UTC"` (`minidom.js:6337`) while `Date.prototype.getTimezoneOffset` returns the **real host's** offset (it is not shimmed; the shim itself computes GMT offsets from it at `:6329`). On any non-UTC host these contradict.
7. The Python lane sets `navigator.userAgent` from the **HTTP client's** UA header (`runtime.py:1030`), so when the engine is driven by `python-httpx`, pages see a UA no human Chrome population contains — and even driven from a real browser it won't match the UA the page was fetched with.
8. WebRTC `createOffer` emits a fake SDP containing a fleet-constant LAN IP `192.168.1.150` (`minidom.js:7103-7104`). Real Chrome ≥ 76 obfuscates host candidates behind mDNS `.local` names; a literal RFC1918 host candidate in an offer is zero-support in a modern-Chrome persona.

Beyond these, the brief's claims all verified: UA frozen at Chrome 124 over an engine that is actually V8 15.2 (`doshgentv8/core/Cargo.toml:14` links `v8 = "152.2.0"`; AGENTS.md:39-46 documents rusty_v8 152.2.0 = V8 15.2, fork base V8 15.9; Python lane's default engine is QuickJS, which matches no Chrome at all — AGENTS.md:160); `device.py` reports real host facts by design (`device.py:1-8`), and both lanes inject them into WebGL strings (`runtime.py:141-167`, `runtime.rs:823-829`, `device.rs:23-29,102-103`), including a **Direct3D11 renderer string fabricated for non-Darwin hosts** (`runtime.py:156-158`) — a Windows-only string emitted under a macOS UA; the static trio is `screen` 1920×1080 (`minidom.js:11916-11927`), `devicePixelRatio = 2` (`:11937`), `visualViewport` 1280×720 with noop listeners (`:11938-11948`), `innerWidth/innerHeight` 1280/720 (`:13152-13153`); audio decode is honest-silent but keeps a "legacy stealth noise lane" of canned oscillator data (`:6701-6703`); there is no font enumeration API (no `queryLocalFonts`/`FontFace`/`document.fonts` anywhere) and no `navigator.connection`.

**The reframe this forces.** The problem is not entropy — it is **support**. A vendor's model `P(obs | human)` assigns some of our values probability *zero*, which makes detection a certainty, not a statistic. The likelihood-ratio math (H1) shows that one zero-support axis yields LR = ∞ regardless of how good every other surface looks; we currently have ≥ 4 *host-independent* ones (items 1–4, plus the V8 feature drift on the doshgentv8 lane). Entropy work on top of zero-support surfaces is wasted effort; conversely, once every surface is in-support, the *remaining* risk is (a) joint-cell rarity (the trio, H3) and (b) fleet degeneracy — every install emitting the same values, which turns each surface into a cross-user tracking ID (the canvas analysis, H5). The persona program therefore has three strictly ordered goals: **(1) support restoration, (2) joint plausibility, (3) seeded per-profile diversity** — in that order.

**What a naive solution gets wrong.**
- *Naive entropy maximization*: sample random UA majors, screens, DPRs per session to "look unique". This creates joint cells that don't exist in the human population (e.g. 1440×900@DPR 1) and ages instantly. Worse, claiming an old Chrome major forces the JS surface to be patched *down* (hide post-124 builtins) to stay coherent — unbounded forgery work (H4 derives the maintenance-cost bound), and it collides with the fork strategy: the whole point of doshgentv8 is a *newer* engine than the UA claims.
- *Per-request randomization*: the standard anti-fingerprint reflex. H5 derives why it is catastrophic: humans are stable across visits (same GPU ⇒ same canvas hash, same screen), so a hash that *changes* between two visits is itself a ~2^t-bit bot signal. Noise must be seeded **per profile**, deterministic across visits.
- *"Honesty = report real host facts"*: the current device.py/device.rs philosophy. It is honest about the *host* but dishonest about the *persona the network stack claims* (macOS Chrome), it leaks host identity to pages (item 5), and it goes zero-support the moment the engine runs on Linux (Direct3D11-under-macOS-UA). The honest path for an agent browser is a **consistent synthetic persona that says it is synthetic** (disclosure file, no hardware-attestation claims) — this matches the project's existing honesty precedent: `device.py:1-8` already carefully distinguishes a `host_profile_id` from an attestation.
- *Cloak-first fixes*: extending the existing `Function.prototype.toString` patch / `__cloakRuntimeGlobals` layer (`minidom.js:53-131`) to hide more things. Cloaking is whack-a-mole, it is the project's banned direction (it drifts toward forged-trusted-signal territory), and it is pointless while `__WR_ENGINE` sits enumerable on the global object.
- *Fixing JS only*: the persona spans three layers — HTTP headers (`fetch.rs`), TLS (`webresearch/fetch.py:20` pins the Python lane's TLS impersonation to `"chrome124"`), and JS surfaces. Fixing one layer leaves cross-layer contradictions (the fetched-with-124 vs navigator-UA mismatch already exists in the Python lane).

**What THIS architecture rewards.** A single injection seam already exists and is proven: both lanes eval `__WR_UA` / `__WR_DEVICE` into the context before booting the same `minidom.js` (Rust: `runtime.rs:819-831`; Python: `runtime.py:1028-1032`), and `minidom.js` reads them lazily (e.g. `:5712-5715`). So the persona design that fits this codebase is: **one JSON persona document, one injection (`__WR_PERSONA`), zero hardcoded persona literals left in code**, with the version field *derived at build time from the linked V8* (the `v8` crate's semver major is the Chrome milestone — verified: crate 152.2.0 carries upstream tag V8 15.2.124.45, i.e. Chrome 152; see H4). The Rust lane can `include_str!` the persona and derive the Chrome major from the `v8` crate version at compile time — a coherence invariant that *cannot* drift because both numbers come from `Cargo.toml`. The disclosure culture already has a template (`localePack: "en-US-fallback"` at `minidom.js:6339-6341` discloses an approximation inline); the persona doc extends that pattern. Cross-topic couplings must be honored: topic 01 (TLS parity) must target the *same* Chrome major the persona claims; topic 03 (raster) must land before canvas noise makes sense (the 1×1 canned PNG must die first); topic 05 (Turnstile) consumes whatever coherence we ship.

---

## Hypotheses

### H1 — The zero-support detection theorem (diagnosis): the current engine is detected with *certainty*, not statistically, and support restoration must precede all entropy work

**Mechanism.** A vendor observes a fingerprint vector `o = (o₁ … o_k)` and holds two models: `P(o | H)` (real macOS-Chrome humans) and `P(o | B)` (known bot families). Posterior odds factor as prior odds × likelihood ratio. If the vendor treats axis groups produced by disjoint subsystems (network stack, JS engine, display server, GPU driver, OS tz database) as conditionally independent given the hypothesis class — the standard fingerprinting model — then

  Λ = P(o|B)/P(o|H) = Π_i P(o_i|B)/P(o_i|H),  with coupled axes (screen↔DPR, UA↔engine-features) evaluated as joint cells rather than marginal products (justification for coupling in H3).

**The theorem (worked).** Suppose some axis i has `P(o_i | H) = 0` while `P(o_i | B) > 0`. Then `P(o | H) ≤ P(o_i|H) = 0`, so Λ = ∞ and the posterior `P(B | o) = 1` for any prior — *detection with certainty from that single axis*, regardless of the quality of every other surface. No threshold tuning, no ML, no entropy budget survives one zero-support axis.

**Enumerated zero-support axes of the current engine** (values verified in §Verification trail):

| # | Axis | Engine value | Why P = 0 under real Chrome | Host-independent? |
|---|---|---|---|---|
| 1 | `appVersion` vs `userAgent` major | 128 vs 124 | appVersion ≡ UA minus `Mozilla/` (HTML spec) | YES |
| 2 | `navigator.userAgentData` | `undefined` | present in every Chrome ≥ 101 | YES |
| 3 | `permissions.query` vs `Notification.permission` | granted vs denied | one permission store per spec | YES |
| 4 | `toDataURL` PNG geometry | 1×1 IHDR for any canvas | real PNG encodes the canvas's own dims | YES |
| 5 | `__WR_*` globals incl. `__WR_ENGINE='doshgentv8'` | enumerable on globalThis | no real browser exposes these | YES |
| 6 | JS feature set vs claimed UA (doshgentv8 lane) | V8 15.2 features under Chrome-124 UA | Chrome 124 ships V8 12.4 (see H4 drift table) | YES |
| 7 | `Intl` tz `UTC` vs `Date` offset | UTC vs host offset | both derive from the same OS tz | host-conditional (vanishes on UTC hosts) |
| 8 | WebGL unmasked renderer on non-Darwin hosts | `ANGLE (…, Direct3D11 …)` under macOS UA | D3D11 renderer strings occur only on Windows Chrome | host-conditional |
| 9 | Python-lane `navigator.userAgent` | the driving client's UA (e.g. `python-httpx/x.y`) | no human population contains it | lane-conditional |
| 10 | WebRTC offer candidate | literal `192.168.1.150` host candidate | Chrome ≥ 76 emits mDNS `.local` candidates | YES |

**Predicted outcome.** A CreepJS-class probe run today flags the engine on axes 1–6 (all host-independent) with certainty; entropy-style countermeasures applied before fixing these change nothing. Concretely: fixing the trio's rarity (H3) while `appVersion` still says 128 leaves LR = ∞.

**Feasibility.** Effort: low for the diagnosis (this enumeration is done); the fixes are distributed across H2–H6. Risk: near zero — it is a model, falsifiable by exhibiting a real Chrome that matches any row (impossible by spec for rows 1–4).

**Evidence to prove/disprove.** PROVEN by code inspection (file:line table above) plus spec citations (HTML spec `NavigatorID`; UA-CH spec for userAgentData; Permissions API for the permission-store coupling; RFC mDNS-candidate behavior for WebRTC). S2 can additionally run the repo's own JS against a CreepJS-style feature-matrix check to demonstrate the flag empirically. DISPROVEN only if a real Chrome on macOS reproduces any row (e.g., if `appVersion` and UA can legally diverge — they cannot, per WHATWG HTML).

**Math (worked).** Detection certainty: for any vendor prior π = P(B)/P(H) > 0, posterior odds = π·Λ = π·∞ ⇒ P(B|o) = 1. Fleet-size irrelevance: with N visits from distinct IPs, the probability that a human-fleet passes all six host-independent zero-support axes is Πᵢ P(oᵢ|H)^N = 0^N = 0 — no amount of IP rotation, proxy diversity, or timing humanization compensates.

---

### H2 — Single-source persona document: one JSON persona + one injection seam (`__WR_PERSONA`) eliminates the contradiction *class* by construction

**Mechanism.** Today persona-adjacent values are produced by ≥ 8 independent code sites across 3 languages, with no shared source (table below). Every contradiction in H1 exists because two sites disagree. Replace all of them with reads from one persona document injected once per context (the seam already exists: `__WR_UA`/`__WR_DEVICE` are injected pre-boot in both lanes and read lazily by `minidom.js`). Persona bytes are generated deterministically from `profile_id` (seeded sampler, no per-request randomness; the file is disclosed on disk and in an about-page surface; it never claims hardware attestation).

**Complete read-site migration table** (every site verified this turn; these are ALL sites that read or hardcode a persona-adjacent value):

| # | Site (today) | Value | Migrates to persona field |
|---|---|---|---|
| 1 | `dosh-browser-core/src/fetch.rs:48` | UA Chrome/124 macOS | `persona.ua.string` |
| 2 | `fetch.rs:57` | sec-ch-ua brands v="124" | `persona.ua.brands` |
| 3 | `fetch.rs:60-62` | sec-ch-ua-mobile ?0, platform "macOS", accept-language | `persona.ua.platform`, `persona.locale.headers` |
| 4 | `dosh-browser-core/src/network.rs:66` | duplicate UA constant | delete literal → read persona |
| 5 | `dosh-browser-core/src/runtime.rs:825` | third UA constant (`__WR_UA`) | delete literal → `__WR_PERSONA` |
| 6 | `webresearch/engine/runtime.py:1030` | `__WR_UA` = HTTP client's UA (wrong source) | delete → `__WR_PERSONA` |
| 7 | `runtime.rs:821` / `runtime.py` | `__WR_ENGINE` global, page-readable | remove from global scope (closure) |
| 8 | `runtime.rs:823-829` / `runtime.py:1032` + `runtime.py:141-167` `_device_block()` | `__WR_DEVICE` = real host facts (incl. D3D11-on-Linux fabrication, `runtime.py:156-158`) | `__WR_PERSONA.device` (synthetic); device.py stays a *host* diagnostic, never page-visible |
| 9 | `dosh-browser-core/src/device.rs:23-29,102-103` | Rust device profile; GPU strings hardcoded "ANGLE (Apple, Metal)" on all OSes | persona GPU class; device.rs becomes host-side only |
| 10 | `minidom.js:11584-11587` | `navigator.userAgent` ← `__WR_UA` | ← persona |
| 11 | `minidom.js:11588` | `appVersion` hardcoded Chrome/**128** | derive: `appVersion = ua.replace(/^Mozilla\//, "")` (spec relation — cannot drift) |
| 12 | `minidom.js:11589-11594` | vendor, language(s), webdriver, platform "MacIntel", hardwareConcurrency 8 | `persona.navigator.*` (hardwareConcurrency from persona machine class) |
| 13 | `minidom.js:11560-11577` | `plugins`: single "PDF Viewer" (real Chrome 124: 5 PDF plugin entries) | `persona.plugins` (exact Chrome-124 plugin array) |
| 14 | `minidom.js:11601-11609` | battery charging/1.0 | `persona.battery` |
| 15 | `minidom.js:11616-11624` | `permissions.query` → granted ∀name | `persona.permissions` map (H6 machine) |
| 16 | `minidom.js:11628-11646` | enumerateDevices: 2 "Virtual …" labeled devices | `persona.media.devices` (persona machine-class device list) |
| 17 | `minidom.js:11647-11657` | getUserMedia silent/black virtual streams | persona policy (consistent with #15 camera/mic state) |
| 18 | `minidom.js:11685-11697` | geolocation PERMISSION_DENIED | `persona.permissions.geolocation` |
| 19 | `minidom.js:11916-11927` | screen 1920×1080, avail 1920×1040, depth 24 | `persona.display.mode` (+ avail *derived*: screen − menubar/dock, see H3) |
| 20 | `minidom.js:11937` | `devicePixelRatio = 2` | `persona.display.mode.dpr` (same field as #19 — cannot desync) |
| 21 | `minidom.js:11938-11948` | visualViewport 1280×720 static, noop listeners | `persona.display.viewport` + real resize/scroll event dispatch |
| 22 | `minidom.js:13152-13153` | innerWidth/innerHeight 1280/720 | same field as #21 |
| 23 | `minidom.js:11950-11960` | Notification.permission "denied" | `persona.permissions.notifications` (same map as #15) |
| 24 | `minidom.js:5712-5715` | WebGL unmasked vendor/renderer ← `__WR_DEVICE` (real host), fallback "Apple GPU M11 Pro Metal" | `persona.gpu.*` |
| 25 | `minidom.js:5735-5739,5747-5750` | VENDOR "WebKit", RENDERER "WebKit WebGL", VERSION strings, extension list | `persona.gpu.*` (Chrome-124 macOS exact strings) |
| 26 | `minidom.js:5699-5710` | `_canvasDataURL`: canned 1×1 PNG + hash over host facts | delete → raster output + seeded noise (H5, depends on topic 03) |
| 27 | `minidom.js:6698,6756` vs `:4799,4829` | AudioContext rate 44100 vs media caps 48000 (split defaults) | `persona.audio.rate` (one value) |
| 28 | `minidom.js:6330-6341` | Intl resolvedOptions: tz "UTC" (Date offset = host) | `persona.tz` (one value feeds Intl shim *and* a shimmed Date offset) |
| 29 | `minidom.js:6176-6186` | Intl locale semantics / J4 packs | `persona.locale.*` |
| 30 | `minidom.js:7061-7110` | WebRTC fake SDP with hardcoded `192.168.1.150` | `persona.webrtc` policy (mDNS-shaped candidates, no real/fake LAN IPs) |
| 31 | font read sites: `minidom.js:5632` measureText (metrics) — no enumeration APIs exist | n/a | `persona.fonts` (system set + user-set; metrics table keyed by persona — couples to topic 03 raster) |
| 32 | `webresearch/fetch.py:20` | TLS impersonation target `"chrome124"` (Python lane) | must track `persona.ua.major` (cross-topic 01) |
| 33 | `minidom.js:53-131` | `__makeNative` / `Function.prototype.toString` patch, `__cloakRuntimeGlobals` | out of persona scope; but `__WR_*` hiding (row 7) is mandatory |

**The schema (v1, fields the brief demands):** `version` {chrome_major (derived, H4), chrome_full, v8_expected}, `os` {family: "macOS", version tokens}, `ua` {string (derived), brands, platform, mobile}, `userAgentData` {brands, mobile, platform}, `navigator` {vendor, platform, language, languages, hardwareConcurrency, deviceMemory, maxTouchPoints, webdriver:false}, `display` {mode: {w,h,dpr}, avail (derived), viewport (derived), screenX/Y}, `gpu` {vendor, renderer, versionStrings, maxTextureSize, extensions}, `fonts` {systemSet, userSet}, `media` {devices[], defaultSampleRate}, `tz` {iana, offsetMinutes}, `locale` {icu, headers}, `permissions` {map (H6)}, `canvas_noise` {seedId, policy, t_bits, disclosure}, `webrtc` {ipPolicy}, `profile_id`, `disclosure` (text). Determinism: `persona = Sample(HMAC(persona_key, profile_id))` — same bytes every boot; reproducible from the profile id alone; disclosed.

**Predicted outcome.** The contradiction class dies *by construction*: a CI invariant test loads the persona and asserts every pairwise relation (below). Grep-cleanliness test: zero persona literals in `minidom.js`, `fetch.rs`, `network.rs`, `runtime.rs`, `runtime.py` (only the persona reader remains).

**Coherence invariant tests (the test plan the brief demands — any surface-pair contradiction = test failure).** ~30 curated pairwise invariants; the math of exhaustiveness: k surfaces ⇒ C(k,2) pairs; with k ≈ 20 persona-visible surfaces that is 190 pairs, of which the meaningful subset is curated (e.g. UA-major = sec-ch-ua-major = appVersion-major = userAgentData.brands; viewport ⊆ screen-avail minus chrome (per-mode model); DPR = mode.dpr; Intl tz = Date offset = persona.tz; WebGL renderer ∈ persona.gpu set consistent with os.family; permissions.query(N) = API-surface(N) ∀N in map; plugins array = exact Chrome-124 shape; measureText widths consistent with persona.fonts; AudioContext rate = persona.audio.rate; no `__WR_*` enumerable post-boot).

**Feasibility.** Effort: medium — ~8 files touched, both lanes, careful surgery in a 648KB `minidom.js` (grep-anchored edits only). Risk: the seam change (`__WR_DEVICE` → `__WR_PERSONA`) touches WebGL (5712-5715) and canvas (5700-5703) lazy reads — must keep lazy-read semantics (context created after boot reads current persona).

**Evidence to prove/disprove.** PROVEN when (a) the migration table is empty of literals, (b) invariant tests exist and pass, (c) a fuzz test that mutates one persona field and expects the corresponding invariant to fail (proves the tests bite). DISPROVEN if any surface is found that reads a persona value from a non-persona source (grep protocol + runtime global snapshot diff).

---

### H3 — Joint-plausibility sampling: persona fields must be sampled from the *joint* human distribution, not independent marginals (worked display-mode table, mutual-information refutation of independence, fleet entropy budget)

**Mechanism.** The persona sampler draws a profile from a curated population model. If fields are sampled independently, the sampler can emit joint cells with zero human probability. The display trio is the worked case.

**Math (worked; assumptions stated explicitly).**

*Assumption A1 (display-mode table).* macOS-Chrome population display modes, `screen.width×height` in CSS px (Chrome semantics) with the mode's DPR, single category per physical config:

| Mode (CSS px @ DPR) | Share p | Contribution −p·log₂p |
|---|---|---|
| 1512×982 @ 2 (14″ MBP default) | 0.30 | 0.30×1.7370 = 0.5211 |
| 1728×1117 @ 2 (16″ MBP) | 0.15 | 0.15×2.7370 = 0.4106 |
| 1440×900 @ 2 (13″ MBP/Air) | 0.15 | 0.15×2.7370 = 0.4106 |
| 1920×1080 @ 1 (FHD external) | 0.11 | 0.11×3.1844 = 0.3503 |
| 2560×1440 @ 1 (QHD external) | 0.09 | 0.09×3.4739 = 0.3127 |
| 2240×1260 @ 2 (iMac class) | 0.05 | 0.05×4.3219 = 0.2161 |
| **1920×1080 @ 2 (4K HiDPI default)** | **0.04** | 0.04×4.6439 = 0.1858 |
| 1728×1080 @ 2 (XDR scaled) | 0.05 | 0.05×4.3219 = 0.2161 |
| other @ 1 | 0.06 | 0.06×4.0589 = 0.2435 |
| **Sum** | 1.00 | **H(M) = 2.867 bits** |

These shares are *stated assumptions* (S2 must replace them with measured/published telemetry and mark uncertainty; see Rejection R2).

*Entropy of the mode variable:* H(M) = 2.867 bits (sum shown, worked).

*Marginal DPR:* P(DPR=2) = 0.30+0.15+0.15+0.05+0.04+0.05 = 0.74; P(DPR=1) = 0.26.
H(DPR) = −(0.74·log₂0.74 + 0.26·log₂0.26) = 0.74×0.4344 + 0.26×1.9434 = 0.3215 + 0.5053 = **0.827 bits**.

*Independence refuted (worked).* In this model DPR is a deterministic function of the mode, so H(DPR | M) = 0 and the mutual information
  I(DPR; M) = H(DPR) − H(DPR|M) = 0.827 − 0 = **0.827 bits**.
Sampling screen and DPR as *independent* marginals would (a) overcount fleet entropy by 0.827 bits and (b) emit zero-support cells — e.g. 1440×900@1 (an extinct non-Retina panel) with probability 0.15×0.26 ≈ 3.9% of profiles. Quantitatively for the current-engine cell: P(DPR=2 | screen=1920×1080) = 0.04/0.15 = 0.267, which is 2.77× smaller than the marginal 0.74 — the naive independence model materially misestimates the joint.

*The trio probability — independence vs chain rule (the brief's required justification/refutation, worked both ways).*
- Under **assumed independence**: P(screen=1920×1080) = 0.11+0.04 = 0.15; P(DPR=2) = 0.74; P(viewport=1280×720) ≈ 0.03 (A2: niche window size — the Playwright default — among all modes). P_indep(trio) = 0.15×0.74×0.03 = 3.33×10⁻³ ≈ 2^−8.2.
- Under the **joint (chain-rule) model** — which is what the vendor effectively holds, since no independence assumption is needed to factor P(M)·P(V|M): P(trio) = P(mode=1920×1080@2) × P(viewport=1280×720 | that mode) = 0.04 × 0.03 = **1.2×10⁻³ ≈ 2^−9.7**.
- The independence model **overstates the trio's human probability by 2.77× (≈1.47 bits)**, i.e. it *underestimates* its rarity. Independence is therefore REFUTED for the (screen, DPR, viewport) triple: use chain-rule factorizations over the coupled bundle, and reserve independence for cross-subsystem group products (H1's conditional-independence argument).
- Detection likelihood ratio for the trio as it stands: the engine deterministically emits exactly (1920×1080, DPR 2, viewport 1280×720) (`minidom.js:11916-11948,13152-13153`), so P(trio | B) = 1 and **Λ_trio = 1/1.2×10⁻³ ≈ 833 ≈ 2^9.7 bits of bot evidence** — large, but *finite*: this is the correct calibration of the brief's "incoherent trio" claim. The trio is rare-but-possible; it is the zero-support axes (H1) that make detection certain. Under the persona fix, viewport becomes a *derived* field of the mode (maximized: viewport = mode minus chrome ≈ 70% of windows, tiled/custom otherwise), collapsing the trio's rarity into the mode's own 2.87-bit cell.

*Viewport conditional entropy (worked).* Assumption A3: window state given mode ∈ {maximized 0.7, tiled 0.2, custom 0.1}: H(state) = −(0.7·log₂0.7+0.2·log₂0.2+0.1·log₂0.1) = 0.3602+0.4644+0.3322 = **1.157 bits**, and custom sizes sample from a plausible range. Viewport must also be *live*: visualViewport and resize listeners must actually dispatch (today they are noops, `minidom.js:11944-11945`).

*Fleet entropy budget (worked).* Summing the *diversity* surfaces of the persona (the coherence surfaces — UA major, engine features — deliberately stay fleet-shared, see H4):
- display mode M: 2.87 bits; viewport state | M: 1.16 bits
- GPU renderer class (A4: 14 macOS categories, Apple-silicon share 0.70 over 8 chips, AMD/Intel 0.23 over 5, other 0.07): H = 3.64 bits (sum: Apple 0.4106+0.3671+0.3322+0.3127+0.2915+0.2685+0.2161+0.1858 = 2.385; AMD/Intel 0.2915+0.2435+0.1858+0.1518+0.1129 = 0.986; other 0.2685; total 3.64)
- timezone (A5: US shares Eastern 0.42 / Central 0.29 / Mountain 0.07 / Pacific 0.18 / other 0.04): H = 0.5256+0.5179+0.2686+0.4453+0.1858 = 1.94 bits — but tz must be sampled *jointly with* locale/language (persona families), so its standalone budget is spent once
- fonts user-set (A6: count ∈ {0:0.5, 1:0.25, 2:0.15, ≥3:0.1} over a top-20 user-font list): H(count) = 0.5+0.5+0.4106+0.3322 = 1.743; Σ p·H(identity|count) = 0.25×log₂20 + 0.15×log₂C(20,2) + 0.10×log₂C(20,3) = 0.25×4.322 + 0.15×7.576 + 0.10×10.154 = 1.080+1.136+1.015 = 3.232; H(fonts) = 1.743+3.232 = **4.98 bits**
- hardwareConcurrency | GPU class (A7: [8:0.35, 10:0.20, 12:0.15, 6:0.15, 4:0.10, 16:0.05]): marginal H = 0.5301+0.4644+0.4106+0.4106+0.3322+0.2161 = 2.36 bits; conditional on GPU class ≈ **1.0 bit effective**
- media device labels | machine class ≈ 2 bits; audio rate (48k/44.1k) ≈ 1 bit; locale family ≈ 1 bit
Total between-persona diversity ≈ 2.87+1.16+3.64+1.94+4.98+1.0+2+1+1 = **≈ 18.6 bits ⇒ ~2^18.6 ≈ 4×10⁵ distinct personas** before seeded canvas/audio noise; with H5's 18-bit seeded noise the between-profile distinctness is ≈ 36.6 bits — two agents colliding on the full vector with probability ≈ 2^−36.6 ≈ 1.2×10⁻¹¹.

**Predicted outcome.** Personas land inside populated human joint cells; no zero-support cell is reachable by the sampler (enforced by sampling *bundles* — mode, GPU class, tz+locale family, font set — never independent marginals of coupled fields).

**Feasibility.** Effort: medium — the code is a small sampler; the real work is curating population tables (S2 data task). Risk: the numbers are assumptions (R2); a wrong table shifts personas into *collectively* odd cells (fleet-level spike detection).

**Evidence to prove/disprove.** PROVEN when the sampler's output distribution is checked against the curated tables (χ² per axis + joint-cell audit: every emitted profile must be in the table's support) and the invariant tests of H2 pass. DISPROVEN if any sampled profile violates a population constraint (e.g. DPR 2 with a mode the table doesn't pair it with).

---

### H4 — Version-locked persona lifecycle: the claimed Chrome major is *derived at build time from the linked V8*, eliminating UA↔engine drift permanently (worked drift table)

**Mechanism.** The `v8` crate's semver major is the Chrome milestone: rusty_v8 release 152.2.0 carries upstream V8 tag **15.2.124.45** (externally verified this turn via the rusty_v8 release notes) and AGENTS.md:42 states "152.2.0 = V8 15.2". The stable mapping rule for V8 ≥ 11.0 is:

  **Chrome_major = 10·V8_major + V8_minor**  (anchors: V8 12.4 ↔ Chrome 124 — the v8-dev branch-cut announcement of 2024-03-18 for Chrome 124, externally verified; V8 13.6 ↔ 136; V8 15.2 ↔ 152 ✓ consistent with the crate scheme).

**The drift table (derived; every version number cited to the repo or an external anchor):**

| Surface (today) | Claims / is | Chrome ↔ V8 equivalent | Source |
|---|---|---|---|
| UA header (navigate) | Chrome/**124**.0.0.0, macOS | 124 ↔ **V8 12.4** (Apr 2024) | `dosh-browser-core/src/fetch.rs:48` |
| sec-ch-ua brands | v="124" | 124 ↔ 12.4 | `fetch.rs:57` |
| network client UA | Chrome/124 (duplicate constant) | 124 ↔ 12.4 | `network.rs:66` |
| JS `__WR_UA` (Rust lane) | Chrome/124 (third constant) | 124 ↔ 12.4 | `runtime.rs:825` |
| `navigator.appVersion` | Chrome/**128** (fourth constant — disagrees with the other three) | 128 ↔ V8 12.8 | `minidom.js:11588` |
| Linked engine (doshgentv8 lane) | `v8` crate **152.2.0** = V8 **15.2.124.45** | **Chrome 152** ↔ 15.2 | `doshgentv8/core/Cargo.toml:14`; AGENTS.md:42; rusty_v8 release tag |
| Fork base (uncompiled) | V8 **15.9** | Chrome ~159 ↔ 15.9 | AGENTS.md:42 |
| Python-lane default engine | QuickJS | matches *no* Chrome release | AGENTS.md:160 |
| Python-lane TLS target | `WR_IMPERSONATE=chrome124` | TLS shape of Chrome 124 | `webresearch/fetch.py:20` |

**Drift worked.** Claimed 124 vs actual 152 ⇒ **28 Chrome majors** of engine-vs-UA drift. Chrome ships a major every 4 weeks, so 28 majors ≈ 112 weeks ≈ **2.2 years** of feature-surface drift at the 2026-11 audit date. The claimed persona (April 2024) is older than the engine by more than a year, and `appVersion` (128) is *further* internally inconsistent with the other three 124s.

**Feature-probe consequence (worked).** V8 minors 12.5→15.2 (13.0–13.9, 14.0–14.9, 15.0–15.2 = 23 releases) shipped JS builtins absent from 12.4 that a probe reads with one `typeof` each — e.g. `Promise.try` (Chrome 128), `Error.isError` (134), `Float16Array` (135), `RegExp.escape` (136), `Atomics.pause` (137), explicit-resource-management `using` (134). Each is present in the engine and absent in real Chrome 124 ⇒ zero-support axis (H1 row 6). A single probe suffices (H1 theorem); ~10–15 independent discriminators exist today and grow by ≈ 1/major ≈ 13/year.

**Spoof-down vs derive-up (maintenance-cost derivation, worked).** Option S (claim 124, hide post-12.4 builtins): each hidden feature needs ≥ 5 touch points (constructor, prototype methods, `typeof`, enumeration/for-in, stack/error traces) ⇒ ≥ 50 patches today, growing ~65/year, each individually fragile — and it is forgery of the engine surface, against project honesty. Option D (derive the claim from the engine): `persona.ua.chrome_major := 10·(v8 major)+(v8 minor)` read from `Cargo.toml` at build time ⇒ **zero maintenance per release**: every `v8` crate bump auto-bumps the persona (152 → 159 with the fork). The claimed version *never* lies about the feature set — the honest direction is always up (derive), never down (spoof). Consequence: `appVersion`, `sec-ch-ua`, `userAgentData.brands` all derive from the same field (H2 rows 2, 11), and the Python lane's TLS impersonation target (`fetch.py:20`) must follow the derived major — a cross-topic directive to topic 01 (Chrome ClientHello shape is stable across majors in practice; the curl_cffi target list is the practical constraint, S2 must verify a 152-shaped target or hand-rolled ClientHello parity).

**The QuickJS lane (the hard edge).** The Python lane's *default* engine (AGENTS.md:160) is QuickJS, whose feature vector matches no V8 release — no honestly derivable Chrome major exists for it. Two sub-options: (a) additive feature-compat shims in `minidom.js` implementing the probe-visible builtins of the claimed version (adding a missing builtin with correct semantics is feature-compat work — the same category as the existing Intl/J4 shims, disclosed — not forgery; bounded: the probe-visible set for one major is ~a dozen builtins); (b) the Python lane's persona claims only surfaces QuickJS can back until the lane migrates to doshgentv8. (a) is recommended; both are testable by the same feature-matrix invariant.

**Predicted outcome.** A version-coherence probe (CreepJS-class UA-vs-features check) passes on the doshgentv8 lane; the drift table shrinks to a single derived row; `appVersion`-class contradictions are unreachable.

**Feasibility.** Effort: high-payoff/low-cost for the Rust lane (build-time derive from Cargo.toml + delete three literals + CI invariant `persona.ua.chrome_major == f(v8 crate semver)`); medium for QuickJS shims; the TLS coupling is topic 01's cost. Risk: the mapping rule must be re-anchored if V8 ever breaks the 10·M+m arithmetic (detect: CI compares against the v8 crate's release metadata).

**Evidence to prove/disprove.** PROVEN when the CI invariant holds at three checkpoints (152 today, 159 with the fork, and a synthetic downgrade test) and a feature-matrix script over ~15 builtins matches the claimed major's matrix on both lanes. DISPROVEN if the v8 crate semver major ever stops tracking the Chrome milestone (monitor at bump time), or if a shim's semantics diverge from V8's (S2 runs conformance snippets against a real-Chrome oracle set).

---

### H5 — Seeded-noise honesty contract: canvas/WebGL/audio get *deterministic per-profile* perturbations sized to the population's entropy, disclosed — and per-request randomness is proven catastrophic

**Mechanism.** Deterministic rendering (software raster, no GPU variance) means the canvas/WebGL/audio fingerprint is a function of (script, persona) alone. Within one build+persona: H(output | script, persona) = **0 bits** — stable across visits. That per-profile stability is *itself human* (a real user's canvas hash is also stable: same GPU every visit). The problem is **between-user degeneracy**: the real population spreads over an effective support of size |S| while our fleet collapses onto persona-class-level values.

**Math (worked).**
*Assumption A8:* |S| ≈ 2^18 distinct canvas-hash outcomes across the real macOS-Chrome population for a standard text+arc probe (stated ballpark from fingerprinting literature; S2 must measure it — the derivation below holds for any |S| by setting t = log₂|S|).

1. *Humans, per-profile:* H(X | user) ≈ 0 (stable). *Humans, between users:* P(X₁ = X₂) ≈ 2^−18.
2. *Engine, per-profile:* H(X | persona) = 0 — matches humans. *Engine, between users (today):* the canvas "hash" is a djb2 over `(size, ops, canvas-id, host facts)` (`minidom.js:5699-5710`) — for the same page, every agent on the same host class emits the **same** value: P(X₁ = X₂) = 1. The canvas surface is therefore a *perfect cross-user tracking ID*: a vendor seeing N visits with identical canvas values from different ASNs computes P(all equal | humans) = 2^(−18(N−1)) — at N=3 that is 2^−36 ≈ 1.4×10⁻¹¹: the fleet is identified as a cluster with near-total certainty. **This is the precise sense in which ~0 within-build entropy is a bot signal: not the stability (humans are stable too) but the cross-user collision (humans differ between each other; our fleet does not).** Compounding it, the current output is structurally zero-support (1×1 PNG — H1 row 4) and *leaks host facts into a page-visible string* (device.py facts hashed into `toDataURL` output).
3. *Seeded per-profile noise:* persona key → `seed = HMAC-SHA256(persona_key, "canvas-noise/v1")` → deterministic ±1-LSB perturbations on t pixel-channels of the true raster output (post-raster, pre-encode; magnitude bounded to natural GPU/driver variance). Observable entropy added: t bits (each channel's LSB carries 1 bit). Set **t = 18 = log₂|S|**: the engine's between-user canvas distribution then has the *same effective support size as the human population* — P(X₁ = X₂) drops from 1 to ≈ 2^−18, matching humans, while per-profile stability is preserved (same seed every visit ⇒ same output). Fleet distinctness: this is exactly the 18 bits added in H3's budget (total ≈ 36.6 bits between profiles).
4. *Per-request randomness refuted (the required derivation):* suppose instead noise were re-drawn per visit with t bits. Then P(X same across two visits | profile) = 2^−t while P(X same | human) ≈ 1. The visit-stability axis has likelihood ratio Λ = 1/2^−t = 2^t — at t=18 that is 262,144:1 evidence of botness *from the instability alone*. (Human GPUs do not change between page loads.) Therefore noise must be seeded per *profile*, deterministic across visits, and never per-request/per-session. The same argument covers WebGL readPixels (true flat framebuffer today, `minidom.js:5716-5722` — deterministic ⇒ same fleet-degeneracy analysis applies once the raster output is probe-credible, which itself needs topic 03's pipeline) and OfflineAudioContext float output (the honest-silent path, `:6701-6703`, must stay deterministic-per-profile; the *legacy stealth canned-oscillator lane must be deleted* — it is undisclosed fake data, against the honesty contract).
5. *Honesty contract:* the noise is disclosed in the persona doc (`canvas_noise: {policy: "seeded ±1 LSB on 18 channels, deterministic per profile_id, disclosed"}`), reproducible from profile_id, and never claims hardware attestation (a noisy hash does not "prove" a GPU; it merely avoids fleet collision). This extends the repo's existing disclosure pattern (`minidom.js:6339-6341` `localePack`).

**Sequencing constraint (honest).** H5 depends on topic 03: seeding noise on top of the canned 1×1 PNG (`_canvasDataURL`) is lipstick on a zero-support structure — the raster-backed `toDataURL` must land first (delete `minidom.js:5699-5710,6023-6026` in favor of real raster serialization), *then* apply seeded noise.

**Predicted outcome.** Canvas/WebGL/audio hashes: per-profile stable (human-like), between-profile distinct at population scale (2^−18 collisions), within-natural-variance magnitudes (no zero-support outliers), and disclosed.

**Feasibility.** Effort: medium (raster integration = topic 03; noise layer itself is small — seeded PRNG already exists as a fork seam, AGENTS.md:160 "seeded RNG"). Risk: perturbation must not break site logic (±1 LSB is visually null); a page rendering exact-pixel comparisons is unaffected in practice.

**Evidence to prove/disprove.** PROVEN when (a) two different profile_ids on the same host produce different but individually stable hashes; (b) the distribution over ≥100 profiles has ≈18-bit empirical entropy with no cell spikes; (c) magnitudes stay within measured natural GPU variance (S2 compares against a real-device sample or published deltas). DISPROVEN if any per-visit instability is observed (bug = per-request seeding) or if a vendor's "known-impossible canvas value" classifier still flags the output (magnitude/spectrum wrong).

---

### H6 — Permission coherence state machine: one permission map feeds `Permissions.query`, every consuming API surface, and `Notification.permission`, with host-only transitions

**Mechanism.** Spec invariant: `navigator.permissions.query({name: N}).state` and the API surface that consumes N (e.g. `Notification.permission`, `geolocation.getCurrentPosition`, `getUserMedia`) reflect **one underlying permission state** (W3C Permissions API; Chrome implements the notifications coupling). Today the engine hardcodes three independent answers that cannot co-occur: query → `granted` ∀N (`minidom.js:11616-11624`), `Notification.permission = "denied"` (`:11950-11960`), geolocation → `PERMISSION_DENIED` (`:11685-11697`).

**State machine (derived).** Per profile, one map σ: Names → {prompt, granted, denied}. Transitions: prompt → granted|denied only via *host* actions (user grant in a host UI, or persona policy at profile creation); pages can *request* (requestPermission / getUserMedia triggers the prompt state honestly: agent personas default to resolved states, so no UI is required). Invariants (test list): ∀N: `query(N).state == σ(N)`; every consuming surface's behavior == σ(N) (granted ⇒ success path; denied ⇒ the spec's denial error with correct `code`/name; prompt ⇒ the spec's prompt behavior); `Notification.permission == σ(notifications)`; requestPermission resolves σ(N) and never silently flips σ. Recommended agent σ: notifications=denied (the engine shows no notifications — honest), geolocation=denied (no location hardware), camera/microphone=granted-with-persona-virtual-devices (consistent with the persona's `media.devices` list, H2 row 16-17), clipboard-read=denied, midi/persistent-storage=prompt-or-persona defaults. The *values* are persona policy; the invariant that one map feeds everything is the fix. Note the battery API stays persona-owned but minor (H2 row 14).

**Predicted outcome.** The permissions contradiction class (H1 row 3) is unreachable; a site cross-checking query vs Notification vs geolocation sees one coherent store; the state machine is grep-testable (no `state: "granted"` literal outside the map).

**Feasibility.** Effort: low — the map + one query implementation + tests; touches `minidom.js:11616-11624, 11685-11697, 11950-11960` and the persona schema. Risk: minimal; must not regress getUserMedia's honest virtual streams (they must reflect σ).

**Evidence to prove/disprove.** PROVEN by the invariant tests (query(N) vs surface(N) ∀N in the map, plus mutation tests). DISPROVEN if any surface consumes a hardcoded state (grep) or a transition occurs without a host action (fuzz: page calls requestPermission in every state; state must not change unless host approves).

---

## Rejection candidates

- **R1 — The full persona-document schema (H2) as ONE artifact.** I suspect the 30-field schema is heavyweight and risks *re-creating the contradiction class between lanes*: Rust `serde` and a Python dataclass mirroring the same JSON can drift (a field added in one lane, unread in the other). It still deserves testing because the alternative — scoped per-surface fixes — provably leaves contradictions alive (the current state *is* per-surface fixes). Mitigation to test: schema versioning + a lane-parity test asserting both readers expose identical field sets.
- **R2 — The population tables (H3).** Every share in the worked math (0.30 for 1512×982, 0.04 for 4K-HiDPI, |S|=2^18 canvas support…) is a stated assumption, not a measurement. If the tables are wrong, personas are *collectively* biased — a vendor seeing a fleet spike at one joint cell flags the cell itself (cluster detection). Deserves testing anyway because coherence without plausibility data still eliminates the certainty-class detections (H1), which dominate; and S2 can bound the damage by sampling ≥ the population's tail diversity.
- **R3 — Additive QuickJS feature shims (H4a).** A shim with subtly wrong semantics (`Promise.try` microtask timing, `Error.isError` brand checks) creates a *new* zero-support axis that is harder to find than a missing feature. Still deserves testing: the Python QuickJS lane is today's *default* (AGENTS.md:160), so shipping version-locked personas only on the V8 lane leaves the default lane incoherent — worse than shimming.
- **R4 — Seeded canvas noise (H5) sequencing.** If implemented before topic 03's raster-backed `toDataURL`, it decorates the canned 1×1 PNG and changes nothing structurally. Kept as a hypothesis because the *policy* (seeded per-profile, t = log₂|S|, disclosed, never per-request) is load-bearing regardless of raster timing — it must be in the schema from day one even if its activation waits for topic 03.
- **R5 — macOS-only persona family.** The proposal deliberately fixes the *macOS Chrome* persona (what the UA already claims) and defers OS-family diversity (Windows/Linux personas). A critic could say the fleet is thus one-OS-shaped. Rejected from v1 scope because OS diversity multiplies the population tables (R2 risk) across families while adding no coherence this wave; it is a later-wave extension of the same sampler.

## Verification trail (checks performed this turn)

- `research/WORKFLOW.md` (whole, 97 lines) and `research/topics/06-persona-coherence/00-brief.md` (whole) — role contract and evidence base.
- `dosh-browser-core/src/fetch.rs:30-70` — UA Chrome/124 at :48, sec-ch-ua brands v="124" at :57, sec-ch-ua-mobile/platform at :60-61, accept-language at :62; grep `Chrome/1..` across `*.rs/*.py/*.js/*.toml` (repo-wide UA sites: `fetch.rs:48`, `network.rs:66`, `runtime.rs:825`; plus `webresearch/fetch.py:20` `WR_IMPERSONATE=chrome124`).
- `doshgentv8/core/Cargo.toml:14` — `v8 = "152.2.0"`; `AGENTS.md:39-46` (rusty_v8 152.2.0 = V8 15.2; fork base V8 15.9), `AGENTS.md:160` (QuickJS default lane; seeded-RNG seam), `AGENTS.md:223` (attestation/PST context).
- External anchors (web search): v8-dev branch-cut "V8 12.4 … for the upcoming Chrome version 124" (2024-03-18) + Chrome 124 stable 2024-04-16; rusty_v8 release "v152.2.0 … V8: 15.2.124.45 (upstream tag 15.2.124.45)".
- `webresearch/engine/minidom.js` (648KB — grep + ≤90-line windows only): navigator block `:11584-11594` (appVersion Chrome/**128** at :11588; platform "MacIntel" :11593; hardwareConcurrency 8 :11594); plugins `:11560,11575-11577`; battery `:11601-11609`; permissions granted-all `:11616-11624`; mediaDevices virtual list `:11628-11646`; getUserMedia `:11647-11657`; geolocation denied `:11685-11697`; screen `:11916-11927`; DPR 2 `:11937`; visualViewport `:11938-11948` (noop listeners :11944-11945); Notification denied `:11950-11960`; innerWidth/Height `:13152-13153`; cloak layer `:53-131` (`__makeNative`, patched `Function.prototype.toString` :70-88, `__cloakRuntimeGlobals` :99); canvas stubs comment `:5360`; measureText `:5632`; `_canvasDataURL` `:5699-5710`; WebGL device strings `:5712-5715` (fallback "Apple GPU M11 Pro Metal"), params `:5735-5739`, extensions/debug-renderer `:5747-5750`; getContext cache + toDataURL `:6006-6027`; OffscreenCanvas-ish path `:6066`; Intl shim comments `:6176-6186`, resolvedOptions tz "UTC" `:6330-6341` (localePack disclosure :6339-6341), GMT-offset derivation :6329; audio silent-vs-legacy-stealth `:6701-6703`, sampleRate 44100 `:6698,6756` vs 48000 `:4799,4829`; WebRTC fake SDP `192.168.1.150` `:7061-7110`; greps confirming absence: `userAgentData`, `deviceMemory`, `navigator.connection`/`effectiveType`, `queryLocalFonts`/`FontFace`/`document.fonts`, `Intl.*` shims vs native, `__WR_PERSONA` (absent).
- `webresearch/engine/runtime.py:1028-1032` (`__WR_UA` = client UA; `__WR_DEVICE` = `_device_block()`), `:141-167` (`_device_block`: real host facts; Darwin ANGLE-Metal chip strings; non-Darwin `ANGLE (gpu, Direct3D11 vs_5_0 ps_5_0)` + "NVIDIA GeForce GTX 1080" fallback).
- `dosh-browser-core/src/runtime.rs:815-835` — `__WR_ENGINE='doshgentv8'` (:821), hardcoded UA (:825), `__WR_DEVICE` from `crate::device::detect_device_profile()` (:826-829).
- `dosh-browser-core/src/device.rs:9-29,36-110` — Rust device profile: real sysctl CPU/model/hv_vmm on macOS, real `available_parallelism` cpu count, **GPU strings hardcoded "ANGLE (Apple, Metal)" / "Google Inc. (Apple)" on all OSes** (:102-103), host_profile_id sha256.
- `webresearch/device.py:1-40` — "Nothing here is fabricated" host-facts docstring; cache; host_profile_id ≠ attestation.
- `research/TOPICS.md:12` — topic 06 P1 (Tier 3), QUEUED.
