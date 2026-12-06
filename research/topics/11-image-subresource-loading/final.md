# final.md — 11-image-subresource-loading: the image subresource lane (ACCEPTED)

**Verdict:** ACCEPT at round 3 (10-scores-v3: E9 F9 I9 N9 R9, avg 9.0). Scope: load image subresources honestly — real transports, real ledger records, real dims, honest timing inside topic 07's navigation budget, a tracker-pixel evidence contract, and a cookie posture that cannot leak — while closing the Python lane's ungated-fetch surface that would have made any image lane security theater. Design source: 09-revision-final.md's 15 directive responses + 06-research-v2's verified mechanisms + 05-revision's Phase 0/Phase 1 restructure; the scorer re-verified ~35 load-bearing pins against the working tree (all held; three cosmetic discrepancies noted inline: the sdk.rs rule-skip is :112-116; drain callers :1608/:1716 are `rt.` test-module sites; grid-AVIF canvas dims live in the grid item's ispe via ipma, not the payload — the guard's behavior is unaffected).

## 1. The problem, in one screen

Today the engine loads **zero** image subresources: `<img>` elements never transport, so the audit's own fixture (testhtml/test1.html — 23 `<img>`, 16 `loading="lazy"`) paints placeholders where Chrome paints pixels. The evidence ledger is dishonest in both directions: `net.apis` on that fixture is **exactly [the HTML document]** (100 % misclassification — the sdk.compile consumer sees nothing), while the Rust gate arms (SSRF :322-325, tracker-surrogate :327-343, tracker-block :344-346, robots :350-356 in network.rs) append **no record at all** on their returns. The Python lane has **10 ungated fetch entry points** (the page's own `fetch()` reads `169.254.169.254` today — the attacker never needs `<img>`). Cross-origin image requests have no cookie story. And the Python lane's `time.sleep`-class pacing at async sites would stall the event loop. This design fixes all five, in three milestones, in two languages.

## 2. Phase 0 — the Python gating fix (M2; ships before any image work)

**The rule: every fetch entry point routes through one gate helper** (~60–80 LOC, `webresearch/engine/`), composable synchronously, applying the Rust lane's chain in order: operator net rules → SSRF `ip_filter` → tracker `evaluate` (surrogate or block) → robots policy → GCRA pacer. The 10 entry points (re-verified, 05:17-24):

| # | Entry point | Path | Today |
|---|---|---|---|
| 1–4 | JS `fetch` / XHR / `sendBeacon` / EventSource | minidom.js host hooks → runtime.py `host_fetch` → `do_request` (curl `timeout=12` at :702) | operator rules only |
| 5–6 | injected `<script src>` / dynamic import | runtime.py `curl_sync.get` | **no gates; body executed as code** |
| 7–10 | navigation/forms async sites | `await fetch(` at session.py:980/:982/:1583/:2220 (verified, exactly 4) | rules only |

**The pacer split (B1, the asyncio discipline):** sync `_pace` (inline sleep, the same GCRA arithmetic as the Rust acquire) at the 6 sync host-call sites; the **existing async `RateLimiter`** (`async def check` rate_limiter.py:48, `async def acquire` :67 — dead-wired today, its sole consumer the dead engine) re-wired at the 4 async sites. Never `time.sleep` inside `async def` — it stalls the whole event loop for the wait duration. Both pacers implement the same GCRA rate so the two site classes are observable-equivalent.

**Records on every arm (C3's universal rule):** one fetch in ⇒ exactly one record out, on every gate arm — `blocked:ssrf` / `blocked:tracker` / `blocked:robots` / `surrogate-served` (per §5). The Python Phase-0 helper appends blocked records on all gate outcomes (net-new, per the Rust rule_mock shape, network.rs:257).

**Booking:** ~200–280 source + ~300–500 test LOC.

## 3. The image lane (M3, both lanes)

### 3.1 Fetch policy

`<img>` (and `Image()`-constructed) elements enqueue on attribute landing (§3.3). Classification: `loading="lazy"` or below-fold ⇒ the **lazy queue** (never fetched at load; fetched on intersection/scroll-pump); otherwise the **eager queue**, drained batched inside drain passes. Fixture class (23 imgs / 16 lazy): lazy is the dominant path — below-fold mass costs zero load wall. Caps: `N_max = 120` images per navigation (pre-registered policy — see §7), per-URL attempt cap 2 (§3.5).

### 3.2 Timing — the admission form, composed with topic 07's shipping design

Topic 07 (accepted, final.md) ships per-eval guards `set_time_limit(min(T_eval, R))` (floor 0.1 s, never 0/NaN/inf), with `R = budget − spent`, `B = 45 s` (`WR_NAV_BUDGET_MS`, the renamed knob — today's `WR_NAV_TIMEOUT_MS`, runtime.rs:796, default 10_000), and **T_eval = 10 s today → 5 s at 07's M2**. One drain pass = one `__drainTimers()` eval (runtime.rs:897; runtime.py:1374) ⇒

**W_pass = min(T_eval, R_at_pass_start)** — fresh each pass, declining as the navigation spends.

**The admission check (the deadline IS the check, evaluated between dispatches):** dispatch image k only if

```
elapsed_pass(k) + T̂_k ≤ W_pass − r_js        with  T̂_k = min(T_img, W_pass − elapsed_pass(k) − r_js)
```

- `r_js = 1 s` (policy, named): the page-JS reserve, **charged once**. The v2's static pair (D = 4 s "leaving 60 % for page JS", T_timeout ≤ 6 s for the straggler) double-counted the same W−D = 6 s; the joint constraint is `s_js + D + T_timeout ≤ W`, and `__drainTimers` pumps `__drainRaf` and the timer queue at the head of the pass (minidom.js:4530-4531), so a JS-free pass is not a state the substrate guarantees. One declared reserve kills the double-count.
- `T_img = 2 s` (configured ceiling) is the image-lane per-request override riding **07's consolidated transport deadline** (07 final §12 names 11's image lane as the per-request-override consumer; effective cap = min(client-level, per-request, pass-clamp), both ends named).
- **Worked at defaults.** Today (pre-07, T_eval = 10 s flat): window 9 s. Post-07-M2, early page (R ≫): W_pass = 5 s, window 4 s, T̂ ≤ 2 s ⇒ 8 keep-alive dispatches/pass (T = 0.5 s ⇒ 4.0 s, the 9th refused by the window; T = 0.15 s ⇒ 1.2 s). Late page: R = 3 s ⇒ window 2 s; R = 1.2 s ⇒ window 0.2 s, T̂ ≤ 0.2 s. Degradation is item-level and **self-bounded: a dispatch starts only if its own worst case fits the pass** — the image lane never trips the watchdog on its own work (the residual: transport-timeout overshoot is best-effort, owned by §3.5).
- **Pass math:** 60 eager images ⇒ 8 dispatches/pass ⇒ 8 passes; image work ≤ min(P·T, window) per pass; totals 32 s charged at T = 0.5 s, 9.6 s at T = 0.15 s. The 25-pass drain budget (MAX_TIMER_PASSES) suffices **for images alone** — the page's own deferred work competes for the remaining passes; bounded by the window/byte/count caps, disclosed.
- **Nothing is pinned to a constant 07 deletes:** the v2's static 4 s/6 s pair is dead (graveyard); at 07's landing the form runs unchanged.

**The heavy-finite admission stop (B7, ~15 LOC on the same between-dispatch check):** before admitting (and at pass admission), consult the nav-ledger R via 07's seam slot — **if R < P_remaining·T̂ + h or R ≤ 0 ⇒ stop admitting; every still-queued item finalizes `skipped:image-budget`** (per-item honest skips, the same degradation class as the byte/count caps — item-level instead of page-level). This converts the exact false-kill class 07's B = 45 exists to prevent (heavy page 28 s + eager storm 32 s > 45 s ⇒ `budget_exhausted` mid-queue) into pre-kill skips. Sub-meter `image_work_ms` (07's `throttle_wait_ms` pattern) so a budget verdict is attributable to image mass. Pre-07 interim: a conservative image-side wall estimate (07's seam does not exist yet), honestly labeled interim.

### 3.3 The DOM surface — three attribute-landing paths, one hook

All three paths by which an img's source lands funnel into **one setAttribute enqueue hook**:

1. **Constructor paths** — parser markup, `createElement`+attrs, `innerHTML`, `new Image()` (the parsed-attribute walk at element creation);
2. **`setAttribute`** — runtime mutation (the data-src lazy-swap path);
3. **Reflected setters** — `img.src = x`, `.srcset/.sizes/.loading/.decoding = x`.

The reflected setters follow **this repo's own id/className resolution** (minidom.js): the post-mortem at :1063-1068 ("id/className write straight onto the instance as plain properties — shadowing any prototype accessor — … Route both through setAttribute") and the delegating accessors at :1069-1077 (`set: function (v) { this.setAttribute("id", String(v)); }`); the sync lives in setAttribute, never in the accessor (:1038-1039: "syncing here would recurse"). img's setters delegate the same way ⇒ the invariant is guaranteed by construction, and no recursion exists (the enqueue hook is not a property write). `currentSrc` is read-only (spec). Tests: `img.src = x` enqueues (a transport fires); `new Image()` + `.src = beacon` enqueues; parsed-markup and data-src-swap tests unchanged.

### 3.4 Dims — the two-valued ladder, one honest rung on both lanes

`decode_state ∈ {parsed, dims-unknown}` — **no dims-wrong state is ever reported.** Parsed formats, both lanes: **JPEG / PNG / WebP / AVIF-still / GIF**.

- **GIF (Rust, ~6 LOC):** LSD fixed offsets — width LE16 @ offset 6, height LE16 @ offset 8 (after the 6-byte signature; GIF87a/89a share the layout; LSD = canvas dims regardless of frame count). The image crate carries no GIF features (Cargo.toml:54: `features = ["jpeg", "png"]`), so the hand parse is the whole cost. Python keeps Pillow (13.0.0). Post-fix: **GA tracker pixels report dims (1,1) on both lanes, matching Chrome's `naturalWidth`** — closing the anti-bot fidelity tell.
- **Grid-AVIF guard (~10 LOC):** scan the meta box **box-bounded** (parse size/type, descend iprp→ipco only; never a raw substring scan past the meta boundary) for the `grid` item type in iinf; **grid present ⇒ dims-unknown** (a first-ispe walk returns tile dims — wrong, not unknown; the grid item's canvas ispe is beyond the ~60-LOC parser). Sequences (brand avis): no canvas ispe ⇒ dims-unknown, already honest. Brand-agnostic by construction ('avif', 'mif1'+compat, 'MA1B' — no precheck).
- **Stays dims-unknown, disclosed:** SVG / ICO / BMP; identify-failures on truncated bodies. Coverage of the grid fraction is bounded **structurally, not statistically** (zero corpus in-repo; fixtures are net-new).
- Dims are **parsed, not decoded** — rasterization fidelity is topic 03's T3 tier (its caps row: shell.rs:1719).

### 3.5 Kill/resume — the spill machinery, designed

Queue states (one minidom source, both lanes): `queued → inflight → (done | broken)`; **mark-inflight-at-dispatch, remove-at-finalize.**

- **Where the canonical kill lands:** host calls are uninterruptible (07's finding); the watchdog fires at the first instruction check after the pass exceeds W_pass — i.e. after `host_fetch_image` returns, before JS finalize. The item is transported-but-unfinalized (record appended, bytes charged, sealed evidence retained; dims died with the eval's stack).
- **Neither lost nor duplicated:** pop-before-call loses the item (bytes charged, no transition); pop-after-call re-dispatches it (duplicate transport, duplicate record, double byte-charge). The resolution: the **resume sweep** — every drain entry, before dispatching, scans for inflight items and terminally finalizes each **broken, disposition `aborted:eval-kill`** (the transport result is unrecoverable; the honest resolution is a truthful record, not a re-transport), fires the honest `error` event, `complete = true`, `currentSrc` retained. The queued remainder resumes normally — **dispatched exactly once**. A kill therefore loses at most the finalize of one image and duplicates no transport.
- **Attempt cap:** per-URL counter, cap 2 — re-enqueues of a twice-dispatched URL finalize broken `aborted:attempts-exceeded` (bounds the pathological src-reset class; the persistent-straggler re-transport storm cannot occur for killed-inflight items at all under the sweep).
- **The kill detector:** the Rust drain callers stop swallowing `Result` — `let _ =` at runtime.rs:1145/:1316 (production) and :1608/:1716 (test module) match the outcome; on `Err` they set a `drain_killed` disclosure bit (rides the nav verdict / next Page), console-log one line, and the next drain's sweep does the queue work. Python's three `except Exception: break` drain loops (runtime.py:1372-1381/:1478-1486/:1678-1686) set the same bit in the except arm.
- **Post-load catch-up (~5 LOC):** a load-time kill abandons that drain call's remaining passes; without a catch-up, spilled eager images fetch at the next lifecycle pump — after load, a Chrome-divergent timing. Fix: one bounded catch-up drain at the end of the load sequence, run only when the queue is non-empty and the kill bit is set, admitted against the ledger R; the residual timing delta disclosed in caps.

### 3.6 Transport truncation — img-scoped; the residual owned by 07

The byte-counted streaming read with early stop ships **img-scoped in Python** (the img callable bypasses `do_request`'s text path) and as the early break in `net.fetch`'s chunk loop in Rust (`NetworkRequest.max_bytes`, exercised by the img lane; today's fetch.rs :135-137 is a full download then post-hoc slice — the general lane keeps that until 07 lifts it). Disclosed residual: Python's `do_request` remains uncapped/double-materializing on the general lanes, and the ~1.5 GB single-fetch DoS class survives Phase 0/M3 there. **Owner: topic 07's consolidated transport lane** (final §12 + M5) — the byte-cap generalization is the same mechanism (Content-Length precheck + byte-counted read), so the later lift is cheap, but it is 07's lane.

## 4. The ledger — records for everything, and the survivor acceptance

### 4.1 The completed disposition vocabulary (one field, closed set)

| disposition | meaning | transport | tracker_entity |
|---|---|---|---|
| `ok` | fetched, stored, dims parsed | full | — |
| `discarded-tracker` | fetched in full (default posture), bytes discarded from the image store; sealed evidence ≤ 256 KiB | full | set |
| `surrogate-served` | 200 + no-op surrogate stub (script-lane tracker hosts, trackers.py:88-95) | surrogate bytes only | set |
| `blocked:ssrf` / `blocked:tracker` / `blocked:robots` | knob/policy blocks (knob-on tracker-image block = the disclosed persona deviation) | zero | set (tracker arms) |
| `skipped:image-budget` / `skipped:image-count` | admission-stop / cap skips | zero | — |
| `aborted:eval-kill` / `aborted:attempts-exceeded` | kill-resume terminal states | already charged | — |
| `truncated` | composes with `ok`/`discarded-tracker` at the b_img cut | ≤ b_img | — |

`decode_state` is the separate field (`parsed` | `dims-unknown`). **Rule: one fetch in ⇒ exactly one record out, on every arm** — including the Rust surrogate `Ok` arm (network.rs:327-343 appends nothing today; it gains the `surrogate-served` record per the rule_mock shape at network.rs:257) and every Phase-0 gate outcome.

### 4.2 The initiator fix

- **Key-case bug:** telemetry.py:638 stores snake `initiator_type` while :734 reads camel `initiatorType` — the fetch/xhr arm matches nothing. Fix ships in the same commit as the source-arm deletion (:733) — or that arm swaps "matches everything" for "matches nothing" (the site-constant note).
- **Site-constant initiators:** the two requestless record sites (runtime.rs:942 rule_block / :957 rule_mock appends) set initiator `"script"` at the site — the exception to the populate-from-request rule, stated.
- **Rust Default** `initiator_type: "fetch"` (telemetry.rs:237) stands; image transports set `"img"`.
- **net.apis excludes rule records** (operator-fabricated evidence is not a site API surface): `discover_apis` (telemetry.py:717) gains the skip the Rust sdk.rs:112-116 compile path already has — the two consumers reconcile in the same commit.

### 4.3 The survivor acceptance (three boundaries + a belt — the suite can never go green over an emptied net.apis)

1. **Boundary 1 — the pre-fix state pinned first:** on the audit fixture, today's `net.apis` == **[the page itself]** (the HTML document is the only record: external scripts are opt-in-unfetched — `WR_FETCH_EXTERNAL_SCRIPTS`, runtime.rs:985 — and fetch.rs has zero ledger references).
2. **Boundary 2 — the image records excluded:** post-M3, the 23 img transports do NOT appear in `net.apis` (initiator `img`, not an API surface).
3. **Boundary 3 — the genuine survivor asserted:** **`/maker/api/clickstream/sendNuxtPreHydrationInsight` IS in `net.apis` when the inline probe fires** — non-empty, with expected membership. The probe (test1.html:30) executes hermetically (inline `<script>`) and drives 1 × `fetch(C.endpoint` + 2 × `sendBeacon(C.endpoint` against its configured endpoint (scorer-verified on the raw line); its listeners (submit/pagehide/visibilitychange) are driven deterministically. The two `_nuxt/*.json.*.js` chunks (:4431/:4549) are NOT APIs (URLs end `.js`; ct `application/javascript` contains no "json" substring).
4. **Belt:** a hermetic fixture whose inline JS calls the test server's own JSON endpoint asserts membership independent of the probe's lifecycle — the positive is never conditional-only.

## 5. The tracker fetch-and-discard contract

**Default posture (evidence over blocking):** a known-tracker image URL (GA pixel class — the topic's own exhibit format) is **fetched in full, its bytes discarded from the image store** (a 1×1 placeholder paints), disposition **`discarded-tracker`**, `tracker_entity` set, sealed evidence ≤ 256 KiB per the existing policy. The record says exactly what happened: real transport, no store.

**Knob-on (`enable_tracker_blocking`):** `blocked:tracker`, zero transport, status-blocked. **The two states differ in disposition AND status AND bytes — never only in status** (pinned by the distinguishability prove-test: same GA pixel fixture under both postures).

**Surrogate-served scripts:** the five surrogate script hosts (trackers.py:88-95) keep their no-op stubs (the anti-bot conformance mechanism — `ga()` not throwing), and now append `surrogate-served` records — the untreated case C3 diagnosed (a success-shaped return invisible to the ledger) is closed.

## 6. Cookie posture (the 04 seam, two-sided)

Topic 11's img lane is the **first production consumer of topic 04's partition seam.**

- **Default (pre-04):** cross-origin image requests carry **no third-party cookies** (tracking-protection posture, caps-disclosed as the persona deviation it is).
- **The mechanical flip trigger (nothing flips on hope):** `WR_IMG_XO_COOKIES ∈ {block, partition}`; the `partition` value selects **only when 04's production wiring exists** (its knob/capability probe), both lanes, the caps entry flipping in the same PR that wires 04's production partitioning. No calendar trigger.
- **The convention (the API call the flip depends on):** `request_cookies(request_url=img_url, *, page_url=page_url, frame_url=img_url)` — the partition key is `partition_key(page_url, frame_url)` (partition.py:56; `request_url` is unused in the key computation). To obtain the **(top, img-host)** partition the caller MUST pass `frame_url = the image's URL`; `frame_url=None` yields the (top, top) **first-party jar — the exact leak the design exists to prevent**. Set-Cookie from cross-origin img responses stores into the (top, img-host) partition — never the domain-less `client.cookies.set` (runtime.py:930/:936, off-limits).
- **Prove-test:** hermetic cross-origin img fixture with a planted partition cookie AND a planted first-party cookie; the sink asserts only the partition cookie arrives on the wire, and the stored Set-Cookie lands in the partition, not the page jar.
- **Label-independent:** the third-party-cookie posture (partition-or-block) holds across the persona label range (CHIPS-era semantics, 146 through 158) — nothing in this design moves with topic 06's ship-time-computed label.

## 7. Caps manifest entries

- `images: dimension parse coverage` — "formats outside the dims parsers (SVG/ICO/BMP; grid and sequence AVIF by guard; identify-failures on truncated bodies) ⇒ decode_state dims-unknown, load fired, placeholder paint — JPEG/PNG/WebP/AVIF-still/GIF parsed both lanes."
- `images: count cap` — "N_max = 120 — pre-registered policy (f = 0.4 of B, assumed keep-alive round-trip ≤ 0.15 s; B-safe iff T ≤ 0.375 s; honest budget kill at ~90 fetched under pessimistic latency — kill path disclosed); re-derived from the harness-measured p95 when 07's M0 image fixture lands."
- `images: timing composition` — "image dispatches admitted per drain pass against the pass cap min(T_eval, R) (T_eval = 10 s today, 5 s post-07-M2; R = 07's remaining nav budget) with a 1 s page-JS reserve; per-request timeout = min(configured 2 s, pass headroom), riding 07's consolidated transport deadline (owner 07)."
- `images: transport byte-truncation` — "image lane only; general subresource transport uncapped (known, disclosed — owned by topic 07's consolidated transport work)."
- `images: third-party cookies` — "cross-origin image requests carry no third-party cookies (tracking-protection posture); partition flip gated on topic 04's production wiring (`WR_IMG_XO_COOKIES`)."
- `images: heavy-finite collision` — the admission stop's skip count with `image_work_ms` attribution; the killed-mid-storm wording alongside the skip classes (at pessimistic latency the page can die mid-storm — ~90 fetched — and the unfetched items' skips are unreachable; the admission stop converts most of that class into pre-kill per-item skips).
- `images: load-time kill` — the `drain_killed` disclosure bit; the post-load catch-up's residual timing delta (Chrome loads eager during load).
- `persona: claimed Chrome major` — 06-owned, ship-time-computed (146 today); this topic's posture is label-independent.

## 8. Milestones (three, both languages; ~2.0–2.8 k source + ~1.2 k test LOC total — a multi-week program, booked as such)

- **M1 — test-infra + the stale-copy control (precondition):** the test-infra loopback exemption (fixture server must be reachable, not SSRF-blocked); the stale-copy fix as an **editable-install bootstrap action, not a file delete** (the site-packages `webresearch/` is a namespace husk — `engine/` only, no `__init__.py`; the repo regular package shadows it, so the drift is **latent, not live** — the hazard is one non-editable `pip install .` away, and on that path the engine silently loses `__HOST_TOKEN` trusted-event anti-forging (minidom.js:51) and 06's persona migration: **the drift-gate, not the delete, is the control**); and **topic 03's H0′ drift-gate, all three parts, cited to 03's stage-0** — (i) purge the copy, (ii) a drift-gate test asserting `MINIDOM_JS` byte-identity with the source file + `__file__`-in-repo, (iii) a Rust embedded-JS self-test — before M3 ships +650–1,041 minidom lines with nothing asserting the executing copy is the shipped copy.
- **M2 — Phase 0 (§2):** the gate helper at the 10 entry points, the sync/async pacer split, blocked/surrogate records in the Python lane, ~200–280 source + ~300–500 test.
- **M3 — the image lane (§3–§7):** the three-path enqueue, the admission-form timing against min(T_eval, R), the kill/resume machinery (states, sweep, detector, catch-up, attempt cap), per-lane dims (GIF + the grid guard), the disposition vocabulary + records-for-everything, the tracker fetch-and-discard contract, the cookie posture, the survivor acceptance, the caps entries.

## 9. Test matrix

1. **Survivor acceptance:** the three boundaries + the belt (§4.3) — pre-fix `net.apis == [page]` pinned; post-fix non-empty with expected membership (`/maker/api/clickstream/…` + the hermetic JSON-endpoint belt); image records excluded; rule records excluded (consumer reconciliation).
2. **Kill/resume (instrumented; net-new infra — a stall-the-Nth-request fixture knob, short watchdog):** (i) kill mid-queue ⇒ next drain resumes, each remaining image dispatched exactly once, one record per URL, bytes charged exactly once; (ii) the canonical half-state (stalled transport returning past the pass window) ⇒ inflight finalizes broken `aborted:eval-kill` + error event + `complete=true`, exactly one transport record, no re-dispatch; (iii) the detector: `drain_timers` returns `Err`, kill bit set, both lanes; (iv) the attempt cap: src-reset loop ⇒ `aborted:attempts-exceeded` after 2 dispatches.
3. **Three-path enqueue:** parsed markup; `setAttribute` data-src swap; `img.src = x`; `new Image()` + `.src = beacon` — each fires a transport.
4. **Disposition walk:** a fixture per disposition, both lanes — one fetch in, one record out with the named disposition (ok / blocked:ssrf / blocked:tracker / blocked:robots / surrogate-served / discarded-tracker / skipped:* / aborted:*).
5. **Distinguishability:** the same GA pixel fixture, default ⇒ `discarded-tracker` + status 200 + bytes = s; knob-on ⇒ `blocked:tracker` + zero transport + status-blocked — differing in disposition AND status AND bytes.
6. **Dims parity:** the minimal GIF87a/89a beacon ⇒ dims (1,1) on both lanes (Chrome-match); a grid AVIF ⇒ dims-unknown on both lanes (the guard); an AVIF sequence ⇒ dims-unknown; truncated bodies ⇒ identify-failure ⇒ dims-unknown.
7. **Partition prove-test (§6).**
8. **Timing:** window admission at defaults (dispatch refused past `W_pass − r_js`); late-page degradation self-bounded; the admission stop under a heavy-finite page ⇒ per-item `skipped:image-budget`, page survives.
9. **Pacer split:** the async RateLimiter wired at the 4 async sites; the 6 sync sites paced; the two site classes rate-equivalent (observable-equivalence test).
10. **Drift-gate (M1):** `MINIDOM_JS` byte-identity + `__file__`-in-repo + the Rust embedded-JS self-test; a re-install cannot silently re-arm the husk.
11. **Phase 0 bypass:** each of the 10 entry points against the gate chain (SSRF, tracker, robots, net rules) — the injected-script/module paths (5/6) are the critical arms.

## 10. Cross-topic contracts

- **Topic 07 (bidirectional, the load-bearing composition):** 11's image lane is a named per-request-override consumer of 07's consolidated transport deadline (07 final §12, row 13) and composes with its per-eval guard `min(T_eval, R)` — no image-lane constant is pinned to anything 07 deletes; the admission stop consumes 07's ledger seam (interim honestly labeled); the M0 harness gains the image-latency fixture that re-derives N_max's T_ka (pre-registered rule: `N_max = min(200, ⌊0.4·45/T̂_p95⌋, retention headroom)`, recomputed in the same diff that lands the harness — the same pattern 07 pre-registered for B and B_frame).
- **Topic 04 (the two-sided seam paragraph; the parent propagates it to 04's final):** topic 11's img lane is the first production consumer of 04's partition seam; pre-04 the img lane carries no third-party cookies; the flip to partition (a) lands in the same PR that wires 04's production partitioning, gated on the mechanical `WR_IMG_XO_COOKIES` trigger; the `frame_url = img-URL` convention is pinned on both sides; the reciprocal consumer list lives in both finals.
- **Topic 03 (consumed, not duplicated):** H0′ is 03's stage-0 BLOCKER, landed here in M1 with the cross-topic citation (owner 03, consumer 11 — no duplicated gate, no gap); rasterization fidelity (T3) stays 03's — this topic ships parsed dims only.
- **Topic 06 (inherited):** the persona label is 06-owned and ship-time-computed (major 146 today, live stable 158); this topic's 3P-cookie posture is label-independent across the range.

## 11. Disclosed approximations (each with its replacement path)

`sizes`/`srcset` width-conditions only (spec-ladder, fixture-pinned); dims parsed-not-decoded (T3 is 03's); the grid-AVIF fraction unverifiable in-repo (bounded structurally by the guard, not statistically); T_ka unmeasured (07-M0 image fixture re-derives N_max); the pre-07 admission-stop interim (07's seam replaces it); the killed-eager post-load timing delta (the catch-up bounds it); transport truncation img-scoped (07's consolidated lane lifts it); the persona label inherited (06-owned, ship-time).

## 12. Graveyard

Fifteen round-3 rejections with causes of death are recorded in 09-revision-final.md (the static 4 s/6 s timing pair; the all-negative acceptance; first-ispe-without-guard; both naive pop timings; the "any test run executes the divergent minidom" claim; the M1 file-delete-only fix; the MV3 absolute; the hardcoded Chrome-152 label; the "unique integer" N_max framing; the one-sided 04 seam; the one-sync-choke-point pacer; the unconditional "one drain sequence suffices"; the "K skipped" storm wording; the earlier rounds' entries stand). Never deleted; a later wave re-seeding this class starts there.

*Chain: 00-brief → 01-proposal → 02-research → 03-critic-{A,B,C} → 04-scores (REVISE) → 05-revision → 06-research-v2 → 07-critic-{A,B,C}-v2 → 08-scores-v2 (REVISE, round 3) → 09-revision-final → 10-scores-v3 (ACCEPT, 9.0) → this file.*
