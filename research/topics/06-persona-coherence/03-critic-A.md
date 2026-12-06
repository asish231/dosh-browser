# Critique A — 06-persona-coherence (v1)

CRITIC A (adversarial). Every attack below re-verifies against the code (own greps, ≤90-line windows), the two prior artifacts (01-proposal.md, 02-research.md), and worked math (all numbers recomputed in-session, exact, see Verification trail). Six assigned charges: (1) migration-table completeness incl. test-fixture classification, (2) zero-support theorem strength + evidence classes, (3) H3 mutual information + calibration, (4) H5 framebuffer dither vs topic-03 golden tests, (5) QuickJS shim path, (6) fleet-budget collision scope.

---

## Attacks

### Attack 1 — The migration table is STILL incomplete: ≈38 → 47 must-migrate rows, plus four structural classes the table cannot represent

**Claim under attack.** 02-research H2 verdict: "the claim 'these are ALL sites' is false: ≥4 persona-literal sites are missing … ⇒ table grows 33 → ≈38 rows" — i.e., the research asserts the corrected table is now complete ("The invariant list must add: round-trip canvas consistency, speechSynthesis.getVoices() vs persona voice list, and network.rs UA-fallback").

**The attack.** The research's own completeness claim is falsified the same way it falsified the proposal's: a repo-wide literal hunt (Chrome/, sec-ch-ua, accept-language, en-US, sec-fetch-*, timezone, Intl locale fallbacks, the `chrome` object, attestation parity constants) finds **9 more engine-literal sites/families** the ≈38-row table omits — including an entire wire-header family (Accept-Language across BOTH lanes' search clients) and a whole high-entropy client-hints set.

**Evidence (all greps run this pass; classification: A = engine literal, must migrate; B = deliberate self-identification, must NOT migrate; C = test pin, update-don't-migrate; D = look-alike, must NOT be swept; E = missing surface, needs a companion artifact).**

New Class-A rows (added to the ≈38):
1. `webresearch/fetch.py:33-58` — `browser_client_hints()`: hardcoded hint set — `sec-ch-ua-arch` derived as `"arm" if "Mac" in ua else "x86"` (always "arm" for our UA — contradicts any Intel-GPU-class persona drawn from H3's A4 table, which gives AMD/Intel a 0.23 share), `sec-ch-ua-bitness '"64"'`, `sec-ch-ua-model '""'`, **`sec-ch-ua-platform-version '"14.0.0"'** (a macOS-version persona claim, hardcoded), `sec-ch-ua-full-version-list`, fallback `version="124"/full="124.0.0.0"`. Not mentioned anywhere in proposal or research (the research's own verification trail read `fetch.py:10-25` and stopped).
2. `dosh-browser-core/src/search.rs:362,380,447` — `Accept-Language: "en-US,en;q=0.9"` ×3 (bing/google/yahoo search clients). These ride `fetch::fetch`, which builds `navigate_headers(url)` first and overrides with the passed map (`fetch.rs:102-107`) — so search traffic IS persona traffic.
3. `webresearch/search.py:267,366,389` — `Accept-Language: "en-US,en;q=0.9"` ×3 (the Python search client).
4. `webresearch/fetch.py:99` — `client_kwargs`'s base `Accept-Language` default.
5. `minidom.js:11565-11573` — the `mimeTypes` array shape: one entry (`application/pdf`); real Chrome 124 ships 2 (`application/pdf` + `text/pdf`), and `pdfPlugin.length` is 1 where the real PDF plugin's `length` is 2. Row 13 of the proposal covers `plugins` but not the `mimeTypes` array or the Plugin.length shape.
6. `minidom.js:6334,6413,6530` — Intl locale fallback literals (`this._locale === "en" ? "en-US" : this._locale`; `return ["en-US"]`).
7. sec-fetch-* request-context literals — `fetch.rs:51-55` (incl. `sec-fetch-user: "?1"`, claiming user activation on every top-level load), `fetch.py:73-78`, `search.rs:374-377` (google client claims `sec-fetch-site: "same-origin"` + `Referer: https://www.google.com/`). Persona-adjacent: they assert a request context the persona model must own (couples to `userActivation`, research D8).
8. `dosh-browser-core/src/attestation.rs:29-33` — `CHROME_124_JA4` / `CHROME_124_H2_FP` "Reference Chrome 124 fingerprints — the PARITY TARGET". Version-pinned persona constants; when H4 derives the major to 152, these must follow or the attestation lane compares against the wrong parity target. (Cross-ref: STATUS.md's [01-tls] discovery says the JA4 tail `b186095e22b6` is bogus anyway — doubly stale.)
9. `minidom.js:12048-12072` — `global.chrome = { app, runtime:{OnInstalledReason,PlatformOs}, loadTimes(), csi() }`. A persona-adjacent literal object with NO row in either table and NO field in the schema (`persona.chrome` does not exist). Worse, its shape is version-impossible (see Attack 2b) and `loadTimes()` fabricates timing data (`wasFetchedViaSpdy: true`, per-call `now-0.15` values) while the adjacent ResourceTiming path explicitly refuses fabrication (`minidom.js:12077+` "Timing values are 0 — no fabricated timing data").

Corrected count: **Class A = 47 rows** (≈38 + 9). Counting raw literal sites rather than rows: ≈60+.

Class B (documented exemptions — migrating these would be WRONG):
- `webresearch/network.py:147` — `ua_str = user_agent or "dosh-browser"` for **robots.txt** fetches: honest RFC 9309 self-identification, correct crawler etiquette. Must NOT be persona'd — but the persona doc must disclose the split (a site's logs can correlate a "dosh-browser" robots fetch with Chrome-persona page fetches from the same IP; that tension is a design decision neither artifact states).
- `dosh-browser-core/src/server.rs:38,154,170` — client defaults `.user_agent("dosh-browser-core/1.0.0")`. Inert for `fetch::fetch` traffic (overridden by `navigate_headers`), but a raw `.get()` on those clients would leak a non-persona UA; needs an invariant, not a migration.

Class C (test pins — a test asserting the canned persona is a pin, not a bug; update on migration, don't "migrate"):
- `tests/test_hardening.py:67` — `assertIn("v=Google Inc. (Apple)", html)` pins a GPU-string literal (one whose VALUE is incidentally the real-Chrome macOS shape).
- `tests/test_minidom_layout_upgrades.py:126`, `tests/test_p2_scroll_frames.py:106-107,121-122`, `tests/test_r4_top_layer.py:61,160` — **five assertions pinning 1280×720-derived viewport geometry**. Under the persona fix, viewport becomes `persona.display.viewport` (derived per profile) — these tests break for every sampled persona unless the design ships a **fixture persona with a pinned viewport**. Neither artifact defines one; the proposal's invariant-test list never mentions it. This is the single most concrete way the current plan breaks the existing suite.
- Keep-pins (correct as-is): `tests/test_j4_intl.py` (pins the disclosed `en-US-fallback` behavior — persona.locale must preserve this disclosure contract), `tests/test_engine_apis.py:290-298`, `tests/test_quickjs_deadline.py` (engine-lane pins).

Class D (look-alikes that a naive persona-literal sweep MUST NOT touch — the cleanliness grep must be allow-listed, not just deny-listed):
- `tests/fixtures/ytdlp_archive_org.json` — recorded yt-dlp output; the `Chrome/147.0.0.0` Windows UA inside is yt-dlp's own recorded header, third-party data.
- `testhtml/test1.html` — recorded real page; its embedded `Chrome/64.0.3282.39` is the site's own string.
- `webresearch/agent.py:280` — `Accept-Language: "en-US,en"` on the **LLM API** POST — internal API traffic, not web persona traffic (note it also differs from every other lane's `en-US,en;q=0.9`, harmlessly).
- `tests/test_m5_manifests.py:27,31` — HLS `RESOLUTION=1920x1080` strings (video, not display).
- `tests/test_network_pipeline.py:61,478,502-503`, `dosh-browser-core/src/ip_filter.rs:233,437`, `cors.rs:610-612`, `webresearch/engine/cors.py:60` — RFC1918 CIDR and CORS-safelist *validation* logic (a naive `192.168` / `accept-language` grep would sweep them).
- `dosh-browser-core/src/attestation.rs:185` (`ua.contains("Chrome/")` — a checker, not a UA), `webresearch/fetch.py:43` (UA parser), `webresearch/profile.py:491` (docstring), `pyproject.toml:4` (description string — doc-drift candidate), `scripts/stress_search.py:61` (dev script), `doshgentv8/base/tools/*` (vendored V8 tools).

Class E (missing surfaces — the literal table structurally CANNOT hold absences; the schema needs a companion "surface-parity" list): `navigator.pdfViewerEnabled` (0 hits in minidom.js; real Chrome 86+ exposes `true`), `navigator.connection` (0 hits; research grepped it, never classified it), `navigator.userAgentData` (known, H1 row 2), `document.fonts`/`queryLocalFonts` (known), plus the wrong-shape plugin/mimeTypes arrays (row 5 above).

**Severity: MAJOR.** The "contradiction class dies by construction" claim rests on the table being exhaustive; it is not, even after the research's own correction. The grep-cleanliness test as specified ("zero persona literals in minidom.js, fetch.rs, network.rs, runtime.rs, runtime.py") would also false-positive on Class-B/D sites and false-negative on Class E unless the test is class-aware.

---

### Attack 2 — The zero-support theorem's row set is stale: two NEW host-independent K-class axes in the current tree that H1 (and the research's corrections) missed

**Claim under attack.** 01-proposal H1: "Enumerated zero-support axes of the current engine" (10 rows; 6 host-independent). 02-research H1 confirms all 6 and adds the ε-caveat but no new rows.

**The attack.** Two host-independent impossible values exist today that neither artifact enumerates — both found by the greps of Attack 1.

**(a) Unrequested high-entropy client hints (wire-level, K-class by spec).** `webresearch/fetch.py:99-100` merges `browser_client_hints()` into the base headers of **every** Python-lane request; `fetch.py:50-57` sends `sec-ch-ua-arch`, `sec-ch-ua-bitness`, `sec-ch-ua-model`, `sec-ch-ua-platform-version`, `sec-ch-ua-full-version-list` unconditionally. Per the UA Client Hints model, real Chrome sends only the low-entropy set (`sec-ch-ua`, `-mobile`, `-platform`) by default; high-entropy hints go out only after an origin opts in via `Accept-CH` (and third-party delegation is permissions-policy-scoped). No real Chrome emits this header set on a first request to an arbitrary origin — spec-determinable, no population table needed, host-independent. The Rust lane is clean here (`fetch.rs:57-61` sends the low-entropy trio only), which makes it also a cross-lane divergence: the same fleet presents two different hint personalities.

**(b) `chrome.loadTimes()` / `chrome.csi()` present under a Chrome-124+ UA (K-class by version data).** `minidom.js:12059-12072` exposes both functions. These APIs were formally deprecated (blink-dev "Intent to Deprecate and remove chrome.loadTimes()", chromestatus feature 5637885046816768; deprecation notices from the Chrome 64 era) and are absent from shipping Chrome well before 124 — a UA claiming Chrome 124 alongside `typeof chrome.loadTimes === "function"` matches no real Chrome. (Exact removal major not re-pinned this pass — flagged for the Chrome-oracle; the direction is not in doubt.) Bonus honesty-rule hit: the returned object fabricates timing data (see Attack 1, row 9) — the same "undisclosed fake data" class as the legacy stealth oscillator lane H5 orders deleted.

**(c) Cross-lane grease divergence (near-K).** `fetch.py:50` sends `"Chromium";v="124", "Not;A=Brand";v="24", "Google Chrome";v="124"`; `fetch.rs:57` sends `"Chromium";v="124", "Google Chrome";v="124", "Not-A.Brand";v="99"`. Both cannot be the real Chrome-124 string; the Python string's grease (`"Not;A=Brand";v="24"`) matches no Chrome release of any era I can anchor, and vendors hold per-version brand tables. At minimum this is a lane incoherence of the exact class H2 exists to kill; at maximum it is another K-class wire axis on the default Python lane.

**Severity: MAJOR.** The host-independent K-class count is 6 → 8-9, and one of the new axes (a) is on the *default* lane's every request. The theorem's *priority claim* (support restoration before entropy work) is strengthened, not weakened — but the row set the topic will be scored on is wrong.

---

### Attack 3 — The ε-smoothing bound is invalid: the same pass proves a lemma that contradicts it (Λ ≥ 1/ε, not 1/ε⁶)

**Claim under attack.** 02-research H1: "with ε-smoothing, `P(o_i|H)=ε` per row gives `Λ ≥ 1/ε^k` for k host-independent rows (k=6): even ε=10⁻³ ⇒ Λ ≥ 10¹⁸."

**The attack.** The pass itself proves (correctly) the independence-free form: `P(o|H) ≤ min_i P(o_i|H)` — a joint is bounded by any single marginal. Under ε-smoothing that bound gives `P(o|H) ≤ ε`, hence **Λ ≥ P(o|B)/ε ≈ 1/ε = 10³**, not 10¹⁸. The `1/ε^k` form requires `P(o|H) ≤ Π P(o_i|H)` — i.e., exactly the conditional-independence factorization the same paragraph declares unnecessary ("the theorem needs only P(o|H) ≤ P(o_i|H) … no conditional-independence assumption needed at all"). The caveat smuggles the removed assumption back in and overstates the robustness bound by ~15 orders of magnitude.

**Evidence.** Derivation: for events A,B: P(A∩B) ≤ min(P(A),P(B)). With all six smoothed marginals at ε, the joint is ≤ ε regardless of correlation structure; multiplying them is only valid under independence, which real vendor models may or may not assume. The honest sentence is: "under the vendor's conditional-independence model, Λ ≥ 1/ε⁶; without it, the min-P lemma still yields Λ ≥ 1/ε — 10³ at ε=10⁻³, decisive at any prior ≥ 0.1%."

**Severity: MAJOR.** The conclusion (detection with practical certainty) survives — 10³ is decisive — but the printed bound is false under the pass's own lemma, and this program's rule is math-derived-not-asserted. v2 must state both bounds and the assumption that separates them.

---

### Attack 4 — Evidence-class audit of the six host-independent rows: classification stands; deviceMemory: 8 is modal and in-support (U-class-clean); but the Discovery section blurs K vs U and misses a tz residual

**Claim under attack.** The assigned question: are ALL 6 rows *known* impossibles (Λ=∞ legitimately) or merely unlikely (finite LR)? And is `deviceMemory: 8` (research D2) a rarity?

**The attack and verdict (per row).**
- Row 1 (appVersion 128 vs UA 124): K-class, spec-internal — I attempted to find a conformant divergence and cannot: WHATWG HTML makes `appVersion` the UA minus `Mozilla/`. The contradiction is *intra-observation* — a detector needs no population table at all. **Classification correct.**
- Row 2 (`userAgentData` absent): K-class via public version data (Chrome 90 per MDN BCD; research's threshold correction accepted). Baked into the binary; no policy removes it. **Correct.**
- Row 3 (permissions granted ∀N vs Notification denied): K-class by spec algorithm — a garbage name must throw `TypeError` (research's spec analysis verified); one permission store per spec. The probe is self-contained. **Correct.**
- Row 4 (1×1 PNG IHDR): K-class + intra-observation (the canvas's own 300×150 dimensions are in the same observation as the 1×1 IHDR). **Correct.**
- Row 5 (`__WR_*` enumerable): K-class by definitional universality — the property names exist in no Chrome build; knowable from one probe of any real browser, no telemetry needed. **Correct.**
- Row 6 (V8 15.2 features under Chrome-124 UA): K-class via public branch-cut/ship tables (the exact tables CreepJS-class vendors hold). **Correct.**

**deviceMemory: 8** (`minidom.js:11595`): the Device Memory spec caps the reported value at 8 GiB precisely to limit entropy; every Mac with ≥8 GiB reports 8, and ≥8 GiB describes essentially the entire active macOS-Chrome population in 2026. So 8 is the **modal, capped, high-probability** value: in-support, U-class-clean, correctly *excluded* from the diversity budget (real H(deviceMemory) < 1 bit post-cap) and correctly NOT a zero-support axis. The research recorded D2 (the value exists; the proposal's grep was wrong) but never classified its plausibility — the v2 must state it so nobody "fixes" a non-problem.

**Where the class language does blur:**
- D4 voices: "3 Google network voices is near-zero-support" — that is a **U-class low-support** claim (how many macOS users run trimmed voice lists? — needs population data), not "near-zero-support". A finite LR, not ∞.
- Plugins shape (row 13): the 5-plugin/2-mime array is *version-constant* across Chrome 124 installs — closer to K-class than U (a detector needs a version table, not a population table). The v2 needs an explicit **evidence-class column** (K-spec / K-version-data / U-population) on every row of the migration table and H1 list; the theorem only fires on K, and the ε-bound's k only counts K.
- Residual the research missed: on UTC hosts, H1 row 7 "vanishes" — but the *literal* `timeZone: "UTC"` has a U-class residual everywhere: real user Macs resolve to IANA names (`Europe/London`, `America/New_York`); bare `UTC` is the zone of *servers*. Low finite LR even when the Date-offset contradiction is absent.

**Severity: MINOR** (the 6 rows stand — I tried to break each and could not; the defects are classification hygiene and one missed residual, but the topic's central row set survives adversarial re-derivation).

---

### Attack 5 — H3: the MI correction is right (re-derived exactly), but the 19.6-bit budget double-counts tz∩locale against the design's own rule, and the "82×" is 23×

**Claim under attack.** 02-research H3: "the fleet budget's written terms sum to 19.59 bits… re-derived total 19.579 ⇒ ≈7.8×10⁵ distinct personas"; and "a populated cell (2⁻⁵·¹⁶), an 82× improvement over today's 1.2×10⁻³ cell."

**The attack — three parts.**

**(a) The MI numbers re-derive exactly (research's correction CONFIRMED).** From the A1 table: `H(M)=2.8666`; `P(DPR=2)=0.74`, `H(DPR)=0.8267`; DPR is deterministic given mode ⇒ `I(DPR;M)=0.8267−0=0.8267` ✓. Screen 1920×1080 straddles two modes (FHD@1 p=0.11, 4K@2 p=0.04): `P(DPR=2|1920×1080)=0.2667`, cell H=0.8366, weighted 0.15 ⇒ `H(DPR|screen)=0.1255` ⇒ **`I(screen;DPR)=0.8267−0.1255=0.7013`** ✓. The research's correction of the proposal's label is valid; the trio math also re-derives exactly (3.33×10⁻³ naive vs 1.2×10⁻³ chain, overstatement 2.775× = 1.472 bits; Λ_trio = 833 = 2^9.70). Nothing to break here — see What survives.

**(b) The budget double-counts the tz↔locale coupling the design itself mandates.** 01-proposal H3 states its own rule: "tz must be sampled *jointly with* locale/language (persona families), so its standalone budget is spent once" — and then the sum adds `H(tz)=1.94` **and** `H(locale family)=1` as separate terms; the research corrected the addition (18.6→19.6) but inherited the double-count. If locale is drawn jointly with tz (US zones ↔ en-US), the honest joint term is `H(tz, locale) = H(tz) + H(locale|tz)`; with the A5 table (US zones 0.96 of mass ⇒ en-US; the 0.04 "other" splitting into a few families), `H(locale|tz) ≈ 0.07–0.1`, so the joint ≈ 2.02 bits, not 2.94. **Honest budget ≈ 18.5 bits, not 19.6** — and the same criticism applies to three more asserted-not-derived terms (`hardwareConcurrency|GPU ≈ 1.0`, `media labels ≈ 2`, `audio rate ≈ 1`), which neither artifact derives. Every downstream collision number inherits ~1.1 bits of overcount.

**(c) The "82×" is an arithmetic slip.** 0.028 / 1.2×10⁻³ = **23.3×** (2^4.54 — the research's own sentence quotes 2⁻⁵·¹⁶ vs 2⁻⁹·⁷⁰, whose difference is 4.54 bits = 23×). The conclusion (populated cell, no longer rarity-class) is unchanged; the printed multiplier is wrong.

**Also: H(GPU)=3.6384 is not reproducible from the artifacts.** Neither doc publishes the per-chip shares; the research asserts "per-chip shares 0.15…0.04 and 0.08…0.02 reconstruct exactly" without listing them. I reconstructed them (Apple [0.15,0.12,0.10,0.09,0.08,0.07,0.05,0.04] → H=2.3844; AMD/Intel [0.08,0.06,0.04,0.03,0.02] → H=0.9854; +H(0.07)=0.2686 ⇒ 3.6383 ✓ — so the number is *probably* right), but an auditor must not have to guess input tables for a load-bearing budget term. v2 must publish every population table it sums.

**Severity: MAJOR** (the budget is the input to the collision claims the topic stakes its fix on; both artifacts violate the derive-don't-assert rule on it in different ways).

---

### Attack 6 — The 2.8% post-fix cell is assumption-laden twice over; the calibration observation is statable and must be in v2

**Claim under attack.** 02-research H3: "under the fix… `P = P(1920×1080@2) × P(maximized) = 0.04 × 0.7 = 2.8%` of the modeled population — a populated cell."

**The attack.** Both factors are unanchored assumptions (A1's 0.04 mode share; A3's 0.7 maximized share) and the research acknowledges R2 but never states what observation would settle it. The calibration observation, concretely: a joint histogram of `(screen.width, screen.height, devicePixelRatio, innerWidth, innerHeight)` over ≥10⁵ real macOS-Chrome sessions (analytics/RUM corpus or data partner), reduced to per-mode shares with confidence intervals (Dirichlet-multinomial), with `P(maximized|mode)` estimated from the viewport≈screen−chrome ratio in the same corpus. Until such a corpus exists, the design must carry a sensitivity statement, which is cheap and honest: ±50% error on *both* factors moves the cell only within [0.7%, 5.6%] — populated (U-class) across the whole range, so the "no longer rarity-class" conclusion is **insensitive** to the assumption error. What IS sensitive is the fleet-spike risk (if the true share is 0.004, the sampler overweights that cell 10×) — R2 stands and needs a monitoring hook (sampled-share vs measured-share drift test), which neither artifact specifies.

**Severity: MINOR** (the qualitative conclusion is robust to the assumption error — I attacked it and it held; the defect is the missing calibration protocol and table provenance, both stateable in one paragraph).

---

### Attack 7 — H5's framebuffer-dither resolution is half right: cross-read consistency holds, but the claimed round-trip invariant provably FAILS under the stated design — a new divergence from real Chrome the fix itself creates

**Claim under attack.** 02-research H5 resolution: "every observer of the framebuffer (getImageData, toDataURL, readPixels, T2 screenshot embed) sees the same persona-dithered pixels: per-profile deterministic ✓, cross-read consistent ✓ (**round-trip invariant holds**), disclosed ✓ — provided the T2 caps text is amended."

**The attack.** "Round-trip invariant" cannot hold for ANY non-identity dither, at any placement. Write it down: let T be the true raster, D(·) the dither (a function of pixel coords, content, seed — per the resolution's own "seeded by HMAC(persona_key, 'canvas-noise/v1') over (pixel coordinates, content)"). Reads of canvas A return D(T). Now the page does `toDataURL(A) → Image → drawImage → canvas B` (the exact round trip the research says to test):
- write-time/composition-time dither: B's framebuffer = D(D(T)) — a second noise application;
- read-time dither: B stores D(T) raw; reading B returns D(D(T)) — same failure;
- even an *involution* (LSB-flip on selected channels, D(D(x))=x) fails: the round trip returns T, not D(T) — delta ±1 LSB again.
In every case `getImageData(B) ≠ getImageData(A)` on the noise channels, by exactly one extra dither application. Real Chrome's same-size canvas→canvas source-over blit is **bit-exact** — so a page running this round trip sees a delta no real Chrome produces: a new finite-to-∞ LR axis of the engine's own making, the precise "subtle new zero-support-ish axis" class R3 warned about. The invariant as specified ("== original getImageData") would fail its own test.

**The fix for v2 (state it, don't paper over it):** restate the invariant in bounded form — `|Δ| ≤ 1 additional LSB on ≤ t channels` — disclose the double-dither residual in the same breath as the noise policy (the persona is disclosed anyway; the project's honesty contract makes this cheap), and add the bounded-delta test to H2's invariant list in place of the equality test. Cross-read consistency (all read paths agree) DOES hold under the framebuffer placement and survives — that half of the resolution's claim is correct and is the right reason to bake the dither at raster time rather than per-API encode time (per-API noise fails *cross-read* consistency too, which the research correctly rejects).

**Severity: MAJOR** (the resolution contains a provably false internal claim; the corrected design is still viable and strictly better than encode-time noise, but v2 must carry the bounded-delta invariant or its own test suite will falsify its own design).

---

### Attack 8 — Topic-03 adjudication: golden-test byte-identity survives ONLY if the fixture pins the persona; pixel-faithfulness survives under 03's own contract with four amendments — none of which either topic currently states

**Claim under attack.** The assigned conflict: topic-03's critics demand pixel-faithful screenshots with cross-lane golden tests asserting byte-identity; a persona-keyed dither makes output a function of the persona, so either the golden fixture pins the persona or byte-identity breaks.

**The evidence from topic 03 (read this pass).** 03-brief §4: per-tier metadata "stating EXACTLY what is rastered (never lie with pixels)"; 03/02-research:33 "the golden-cross-lane-test premise is sound (same file, same V8 semantics)"; 03/02-research:206 "the cross-lane golden test's byte-identity remains a P1 assumption"; 03-critic-B:16 "Byte-identity is a requirement with no test… every downstream bandwidth number in H6 depend on it"; **03-critic-C:47 the metadata schema already carries `determinism: { noise: "none", persona_seed: null, layout_version: <__layoutVersion> }`** — topic 03 anticipated persona-seeded noise as a metadata field.

**Adjudication.**
1. **Byte-identity across lanes: holds, conditionally.** Both lanes run the same `minidom.js` (verified seam: `runtime.rs:820-834`, `runtime.py:1029-1032`), so the dither — implemented once in the JS paint path — yields identical bytes for identical (page, seed). The condition: the golden fixture must pin **a checked-in fixture persona document** (not a sampled one — any population-table bump re-rolls sampled personas and silently re-pins every golden), plus dither_version and layout_version. Four pins total: `(fixture-persona.json, dither_version, layout_version, page)`. This directive appears in NEITHER topic's test plan.
2. **Byte-identity across builds: not required** — golden re-pins on renderer change are normal; but the drift-gate purpose (03-critic-B) means dither_version must be bumped on any dither-algorithm change, or stale goldens mask regressions.
3. **Pixel-faithfulness: survives, by 03's own contract.** Post-fix, the page's canvas *holds* the dithered pixels (every read path returns them — Attack 7's surviving half), so the screenshot is faithful to the page state; it would lie only if the metadata said `noise: "none"`. The four amendments: (i) `determinism.noise = "persona-keyed ±1 LSB dither (deterministic per profile)"`, `persona_seed = <profile id or key-hash>`; (ii) the T2 tier text amended exactly as 02-research directs (consistent with 03-critic-C's per-tier disclosure requirement); (iii) the fixture-persona pin of point 1; (iv) the dither lives ONLY in the JS paint path — no Rust-side twin, or 03's entire single-pipeline anti-drift architecture (its H1) is defeated and byte-identity breaks for the wrong reason.
4. **One residual to disclose:** the screenshot is faithful to the *dithered* canvas, not to a persona-less raster — 02-research's own redefinition ("the screenshot shows exactly what the page's canvas holds"). That redefinition is honest and compatible with 03-critic-C's "pixels never lie" provided the metadata carries the amendment; it is NOT compatible with 03's current T2 text ("ALREADY true pixels" of "the recorded ops") left unamended.

**Severity: MAJOR** (the two topics' test plans are currently incompatible without the fixture-persona + metadata amendments; the conflict is real but fully adjudicable — v2 of both topics must carry the four amendments and the shared fixture contract).

---

### Attack 9 — QuickJS is NOT banned in code truth: dropping the shim path now would strand the DEFAULT lane; but the shim bound is wrong and the path must be deprecation-conditioned, not permanent

**Claim under attack.** The assigned question: "QuickJS is banned — does the persona design still need a QuickJS shim path? Verify it's dead and remove it from v2." Also 01-proposal H4 option (a) / R3 (additive feature-compat shims for the QuickJS lane) and 02-research H4's "option (a) stays the recommended bridge."

**The evidence.** The "ban" is a stated *target*, contradicted by current code truth:
- `AGENTS.md:39-42`: "moving to our own forked V8 (doshgentv8/) as the SOLE engine (target: no QuickJS or stock-binary fallback). HONEST CURRENT STATE: … the fork source … is NOT yet compiled" — target language, with the honest-current-state caveat attached.
- `AGENTS.md:160`: "**QuickJS** = default (`webresearch/engine/runtime.py`, `from quickjs import Context`). … Select via `WR_JS_ENGINE`."
- `pyproject.toml:12`: `"quickjs>=1.19.0,<2.0"` — a pinned runtime dependency.
- The Python test suite runs on it: `from quickjs import Context` in `tests/test_r1_canvas_raster.py:15`, `test_j4_intl.py:13`, `test_m1_web_audio.py:19`, `test_minidom_layout_upgrades.py:10`, `test_r4_top_layer.py:16`, `test_spec_edges_and_fixes.py:6`, `test_tier1_capabilities.py:18`, `test_s10_indexeddb.py:12`, `test_dnd_negotiation.py:24`, `test_esm_engine_fixes.py:8`, …
- The only "banned" phrasing in-repo: `tests/test_quickjs_deadline.py:51` ("set_time_limit, host-callable safe on this bridge, unlike banned QuickJS") — about the binding's unsafe `set_time_limit`, in a test file that pins the QuickJS runtime's limits.

WORKFLOW rule 2 (code truth wins over docs): **QuickJS is live and is the default lane.** The persona design cannot drop the QuickJS path without leaving the *default* lane incoherent — the exact outcome the proposal's R3 says is worse than shimming.

**But the shim bound is wrong, and the research didn't audit it.** `tests/test_esm_engine_fixes.py:114-136` documents a divergence class the proposal's "~a dozen builtins per major" bound does not cover: "QuickJS rejects `\; \, \-` in classes; Chrome accepts them" — patched in-repo by a `_quickjs_regex_compat` preprocessing layer. That is evidence the QuickJS divergence surface is bidirectional (Annex-B regex Chrome HAS that QuickJS lacks, on top of post-12.4 builtins QuickJS lacks) and *already* partially shimmed. H4's own spoof-down cost math (≥5 touch points per feature, ~13/yr growth) applies in reduced form to this additive path too: the shim set for a derived Chrome 152 under QuickJS is larger than for 124 and grows with every major.

**v2 directive:** keep the path, but (i) explicitly **deprecation-conditioned** with a written kill trigger (WR_JS_ENGINE default flips to doshgentv8 AND the quickjs dep drops from pyproject.toml) — at that trigger the shim layer and its invariant rows are deleted, not maintained; (ii) fold `_quickjs_regex_compat` into the feature-matrix invariant so its drift is testable; (iii) keep the persona schema engine-agnostic (no QuickJS-specific fields — the schema describes Chrome, the shim describes the lane); (iv) re-derive the shim bound to include non-builtin divergences (regex grammar, error/stack shapes), with the R3 semantics-fraud caveat restated per class.

**Severity: MAJOR** (removing the path on the strength of a target-state sentence would ship an incoherent default lane; keeping it unbounded inherits a growing maintenance curve the proposal itself priced against spoof-down).

---

### Attack 10 — BLOCKER: the noise-seed derivation contradicts the reproducibility claim — under the only reading that makes "reproducible from the profile id alone" true, the 18 between-profile noise bits are PHANTOM and the fleet self-triggers H5's own cluster detector

**Claim under attack.** 01-proposal H2: "Determinism: `persona = Sample(HMAC(persona_key, profile_id))` — same bytes every boot; **reproducible from the profile id alone**." 01-proposal H5: "persona key → `seed = HMAC-SHA256(persona_key, "canvas-noise/v1")`" — **profile_id is not in the noise formula**. 02-research re-derives "Seeded fix: t=18 ⇒ between-profile collision ≈ 2⁻¹⁸" without auditing the key structure.

**The attack.** Two readings, both fatal to a load-bearing claim:
- **Reading 1 — persona_key is a fixed system/build key** (the only reading under which "reproducible from the profile id alone" is true): then `HMAC(persona_key, "canvas-noise/v1")` is **fleet-constant**. Every profile gets the same dither pattern; same page + same persona class ⇒ byte-identical canvas output across profiles ⇒ `P(X₁=X₂)=1` — the *exact* fleet degeneracy H5 exists to kill is not killed. The 18 noise bits vanish from the between-profile budget: distinctness = the persona-vector bits only (~18.5-19.6, Attack 5), pairwise canvas collision 2⁻¹⁹·⁶ ≈ 1.3×10⁻⁶, and the collision numbers the research corrected (4.9×10⁻¹²) are wrong by ~2⁶·⁰.
- **Reading 2 — persona_key is a fresh per-profile secret** (stored in the profile): then the noise works, but "reproducible from the profile id alone" is **false** — the key is required, and the disclosure/reproducibility contract as written misleads.

**The within-fleet collision model (the assigned derivation).** With n same-build profiles, expected full-vector collisions ≈ C(n,2)·2⁻ᵇ:
- promised b = 37.6: n=10³ → 2.4×10⁻⁶; n=10⁴ → 2.4×10⁻⁴. Safe.
- phantom-noise b = 19.6: n=10³ → **0.64 expected collisions (63% chance of ≥1)**; n=10⁴ → **~64**; n=10⁵ → ~6.4×10³.
- **Shared-seed case (the prompt's scenario):** two instances running the SAME (key, profile_id) — copied profile directories, shared config, or a defaulted id under Reading 1 — collide with probability **exactly 1**: identical persona vector AND identical noise AND (same host class) identical canvas hashes. Three such agents on one network emitting identical canvas values from different IPs is precisely the N=3 all-equal cluster H5 itself prices at 2⁻³⁶ ≈ 1.4×10⁻¹¹ under the human model — the fleet walks into its own detector.
- The per-profile seed covers the shared-seed case ONLY IF key derivation includes fresh per-install/per-profile entropy at profile creation — which contradicts Reading 1 and must be REQUIRED by v2.

**What the 19.6/37.6-bit budget actually BUYS, honestly scoped:** cross-*profile* collision resistance under (a) fresh per-profile keys, (b) unique profile_ids, (c) a fixed table/dither version. It buys nothing against seed reuse (copied profiles), nothing against build-time table bumps re-rolling identities (a cross-visit instability axis the disclosure must address: a table update changes a profile's persona — acceptable, like an OS update, but must be versioned and disclosed), and nothing at fleet scale without the noise bits being real. The proposal's own PROVE criterion (a) ("two different profile_ids on the same host produce different but individually stable hashes") is the right test but does not distinguish the two readings — both pass it under Reading 2, and under Reading 1 it passes only when the persona *vector* differs (the noise still doesn't).

**v2 directives (all five required):** (i) `persona_key := fresh 256-bit secret generated at profile creation, stored in the profile directory`; (ii) `noise_seed := HMAC(persona_key, profile_id || "canvas-noise/v1")` (or persona_key alone, since it is already per-profile — but then say so); (iii) reproducibility scoped to "(persona_key, profile_id)", with the key's location disclosed in the persona doc; (iv) invariants: two fresh profiles on one host differ in persona AND in noise pattern; a copied profile dir is documented as identity cloning (ops guidance: never copy profile dirs across agents); (v) CI uses a pinned test key, distinct from production keys.

**Severity: BLOCKER.** The topic's headline guarantee — fleet degeneracy killed by seeded noise — is unproven under the specified derivation; an implementer cannot build it without the parent adjudicating the key structure, and every collision number in the artifacts depends on the choice.

---

## What survives

Explicitly — what I attacked and could NOT break:

1. **The min-P lemma and its application to the six host-independent rows.** `P(o|H) ≤ min_i P(o_i|H)` is sound and independence-free; I attacked it through the ε-caveat (Attack 3) and the lemma held — the caveat broke, not the theorem. For each of rows 1-6 I attempted to construct a real-Chrome escape (spec exception for appVersion, PNG dimension rules, permission-store coupling, userAgentData policy flags, `__WR_*` naming collision, feature-matrix versioning) — none exists. The six rows are genuinely K-class; detection-by-certainty stands for them.
2. **The seam.** Pre-boot `__WR_*` injection in both lanes (`runtime.rs:820-834`, `runtime.py:1029-1032`) with lazy reads in minidom.js — verified in my own reads; `__WR_PERSONA` is a drop-in third global. The single-source design's architecture claim survives my attack.
3. **H3's MI correction.** `I(DPR;M)=0.8267` and `I(screen;DPR)=0.7013` re-derived to four decimals from the A1 table; the straddle cell (1920×1080 shared by FHD@1 p=0.11 and 4K@2 p=0.04) is real. The research's correction of the proposal's label is right, and the independence refutation (2.775× = 1.472-bit overstatement; chain-rule trio 1.2×10⁻³ vs naive 3.33×10⁻³; Λ_trio = 833 = 2^9.70 finite) re-derives exactly.
4. **H4's decisive evidence.** I re-verified all anchors myself this pass: `doshgentv8/core/Cargo.toml:16` `v8 = { version = "152.2.0" }`; registry `v8-152.2.0/README.md:3` "V8 Version: 15.2.124.1" and `:35` "Rusty V8's major version aligns with Chrome's major version"; `v8/include/v8-version.h` `15.2.124.1`. The derive-up policy (Chrome major := crate major, zero per-release maintenance) stands; the 124↔152 = 28-major drift and 2.15-year arithmetic check out.
5. **The 19.579 sum as arithmetic** (vs the proposal's 18.6) — re-summed exactly; the research's correction is right as an addition (my Attack 5 is against a term, not the sum).
6. **2⁻³⁷·⁶ = 4.8×10⁻¹²** — recomputed; the research's 4.9×10⁻¹² is correct *as pairwise arithmetic* (Attack 10 is against what it assumes, not how it multiplies).
7. **The permissions spec analysis** — `TypeError` for unsupported names, state-must-reflect, EventTarget shape: spec-sound; the H6 machine's invariants are correctly derived.
8. **`deviceMemory: 8` as in-support** — I tried to turn it into a rarity axis and could not: the spec caps the value at 8 GiB; it is the modal/capped value, correctly excluded from the diversity budget.
9. **The framebuffer placement choice (dither at raster time, not per-API encode)** — the cross-read consistency half of the resolution survives my derivation; per-API noise fails cross-read consistency in addition to the round trip, so the placement decision is right even though its round-trip claim is wrong.
10. **The spot-checked rows of the proposal's 33-row table** — every row I re-grepped this pass (fetch.rs:48,57,60-62; network.rs:66; runtime.rs:825; minidom.js:11584-11595, 11924-11937, 13152-13153, 5699-5710, 5712-5715, 11617-11624, 11685-11697, 11950-11960; the ~10 viewport fallbacks at 2716…9417-18) verifies at the cited lines.

## Scoring inputs

| Dimension | Score | One-line justification |
|---|---|---|
| Evidence | 7 | Real greps, real re-derivations, registry-cache verification of the V8 anchor — but the ε^k bound is invalid under its own lemma (Attack 3), the 82× is 23× (Attack 5c), H(GPU)'s input table is unpublished (Attack 5), and the load-bearing seed structure was never audited (Attack 10). |
| Feasibility | 7 | The seam is proven and the design is buildable in ~8 files; but the fixture-persona prerequisite for the 1280-viewport test pins (Attack 1C), the pinned-key CI story (Attack 10), and the topic-03 fixture coupling (Attack 8) are unbuilt prerequisites the pass didn't surface. |
| Impact | 8 | The support-before-entropy ordering plus the single-source seam genuinely kills the certainty class; the corrected 47-row table plus the missing-surface class makes the migration actually auditable. |
| Novelty/Honesty | 8 | The zero-support reframe and per-profile seeded noise are better than the obvious entropy-max approach and stay inside the honesty contract (disclosure, no attestation claims); minus for the unaudited key provenance and the in-tree fabricated `chrome.loadTimes` data the pass walked past. |
| Risk-fit | 6 | Fleet-spike risk (R2) is acknowledged, but the fix itself introduces unswept detectable axes (double-dither round trip, grease divergence, unrequested hints), and the within-fleet/shared-seed collision model was absent until derived here (Attack 10). |

## Verification trail

**Reads (whole):** `research/WORKFLOW.md` (97 lines); topic `00-brief.md`, `01-proposal.md`, `02-research.md` (whole); `research/topics/03-pixel-raster-pipeline/00-brief.md` (whole); `research/STATUS.md` + `research/TOPICS.md` (heads); `AGENTS.md:36-48,155-170`.

**Greps (this pass, repo-wide unless noted, excluding research_repos/, vendor/, target/, .venv/):** `Chrome/` (10 files — classified in Attack 1); `sec-ch-ua` (fetch.rs:57-61; fetch.py:50-57; cors.rs:214,484; cors.py:74,183 — filters, not literals); `Accept-Language`/-i (11 code sites — classified); `en-US` (minidom.js:6176-6530, 7026, 7048, 11590-11591; fetch.rs:62; search.rs:362,380,447; fetch.py:99; cors tests); `MacIntel|oscpu|Google Inc.` (oscpu: 0 hits — spec-correct absence, not a gap; minidom.js:11589,11593; device.rs:28,103; runtime.py:150,154; minidom.js:5715); `UTC|America/|timeZone` (no `America/` literals anywhere; minidom.js:6284,6329,6337); `plugins|mimeTypes` (minidom.js:11559-11577,11611-11612); `window.chrome|global.chrome` (minidom.js:12048 — a grep-pattern lesson: my first narrower pattern returned 0 and was wrong); `pdfViewerEnabled` (0), `navigator.connection|effectiveType` (0); `User-Agent|user_agent|userAgent` (server.rs:38,154,170; robots.rs logic; network.rs:51,66,448; network.py:147; captcha.py:1141,1526,1534; scripts/stress_search.py:61); `QuickJS` (AGENTS.md:17,40,110,160,163; pyproject.toml:4,12; 11 test files importing quickjs; test_quickjs_deadline.py); viewport fallbacks (`|| 1280` → minidom.js:2716,2739,3216,3224,3530-31,3568-69,4013-14,4975-76,9417-18,13152-53); persona-pin greps over `tests/*.py` (test_hardening.py:67; test_minidom_layout_upgrades.py:126; test_p2_scroll_frames.py:106-122; test_r4_top_layer.py:61,160; test_m5_manifests.py:27,31; test_network_pipeline.py:61,478,502-503; test_j4_intl.py; test_engine_apis.py:290-298).

**Windows read (≤90 lines):** `webresearch/engine/minidom.js:11555-11625` (plugins/navigator/userActivation/permissions), `:11924-11940` (screen/DPR/visualViewport), `:5712-5726` (WebGL strings + fallback "Apple GPU M11 Pro Metal"), `:12040-12090` (chrome object + resource-timing honesty comment); `webresearch/fetch.py:10-110` (DEFAULT_UA, browser_client_hints, navigate_headers, client_kwargs); `dosh-browser-core/src/fetch.rs:30-160` (navigate_headers, header-merge semantics of `fetch()`); `search.rs:355-395,440-455` (bing/google/yahoo headers); `agent.py:270-290` (LLM API Accept-Language); `network.py:140-155` (robots UA); `server.rs:30-45,145-175` (inert client UAs); `captcha.py:1065-1075,1135-1145` (_RC_UA + wire sites); `attestation.rs:25-40,180-195` (CHROME_124 constants; UA checker); `tests/test_quickjs_deadline.py:1-60` (the only in-repo "banned QuickJS" phrasing); `tests/test_esm_engine_fixes.py` (grep hits :114-136, `_quickjs_regex_compat` Annex-B layer).

**Math (all recomputed in-session, exact double precision):** H(M)=2.8666; P(DPR=2)=0.74, H(DPR)=0.8267; I(DPR;M)=0.8267; H(DPR|screen)=0.1255 (straddle cell P=0.2667, H=0.8366, ×0.15), I(screen;DPR)=0.7013; P_indep(trio)=3.330×10⁻³ (2⁻⁸·²³), P_chain=1.200×10⁻³ (2⁻⁹·⁷⁰), overstatement 2.775×=1.472 bits, Λ_trio=833=2⁹·⁷⁰; H(viewport state)=1.1568; H(GPU) reconstruction [0.15,0.12,0.10,0.09,0.08,0.07,0.05,0.04]+[0.08,0.06,0.04,0.03,0.02]+[0.07] → 2.3844+0.9854+0.2686=3.6383; H(tz)=1.9432; H(fonts)=1.7427+3.2314=4.9742; H(hc)=2.3639; budget sum=19.5791 (2^19.579=7.83×10⁵); H(locale|tz)≈0.074 ⇒ honest joint tz+locale ≈2.02 ⇒ honest budget ≈18.5; 2⁻³⁷·⁶=4.80×10⁻¹²; 2⁻¹⁹·⁶=1.26×10⁻⁶; birthday expectations C(n,2)·2⁻ᵇ for n=10²/10³/10⁴/10⁵ at b=19.6 (6.3×10⁻³ / 0.64 / 64 / 6.4×10³) and b=37.6 (2.4×10⁻⁸ / 2.4×10⁻⁶ / 2.4×10⁻⁴ / 2.4×10⁻²); min-P lemma vs ε^k comparison (Λ ≥ 1/ε=10³ at ε=10⁻³, vs the printed 1/ε⁶=10¹⁸); round-trip dither proof (D(D(T))≠D(T) for additive and involutive dithers, both placements).

**Registry / build anchors (independently re-verified):** `doshgentv8/core/Cargo.toml:16` (`v8 = { version = "152.2.0", … }`); `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/v8-152.2.0/README.md:3` ("V8 Version: 15.2.124.1"), `:35` ("Rusty V8's major version aligns with Chrome's major version"); `…/v8-152.2.0/v8/include/v8-version.h` (15/2/124/1).

**External anchors (web search this pass):** blink-dev "Intent to Deprecate and remove chrome.loadTimes()" (groups.google.com/a/chromium.org/g blink-dev QqvFGFgoTyI) + chromestatus feature 5637885046816768 (deprecation from the Chrome 64 era) — the exact removal major was NOT pinned; Attack 2b carries the oracle flag. Device Memory spec cap-at-8 stated from spec knowledge — v2 should cite the spec section. Real-Chrome-124 sec-ch-ua grease exact string flagged for oracle (Attack 2c rests on the lanes' mutual divergence, which is in-code fact, not on the oracle).

**Not re-verified this pass (accepted from 02-research with spot-checks):** the remaining ~25 rows of the migration table beyond those grepped above; the PNG IHDR byte-decode (accepted; the 1×1 shape is corroborated by `minidom.js:5699-5710`'s hash-and-template structure); the v8-dev 12.4↔124 branch-cut anchor (consistent with the crate's own README rule, which I did verify).
