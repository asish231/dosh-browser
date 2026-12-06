# Critique C — 03-pixel-raster-pipeline (v1)

Stage: S3 CRITIQUE, Critic C (spec/rules/honesty). Every attack cites `02-research.md`, `01-proposal.md`, or code I grepped/read myself this pass. Line numbers were pinned with targeted reads (50–120 lines); no file >100KB was read linearly (minidom.js reads were all ≤70-line windows).

Rules under test (the project's own text):

- **Conversion protocol rule 5** (AGENTS.md:126-129): "Report coverage honestly. A complete page can still exceed a response budget. In that case, report the total, what was returned, what was omitted, and how to retrieve the rest. Silent truncation is a conversion failure."
- **Conversion protocol rule 6** (AGENTS.md:130-133): "Represent—not pretend—unsupported controls. … Never let an unavailable action appear successful."
- **Engineering rule** (AGENTS.md:90-92): "No spoofed trusted events, forged tokens, hidden unverifiable behavior, copied engine shortcuts, **fake layout coordinates**, or controls reported as actionable when they are not."
- **Primary-lane doctrine** (AGENTS.md:7-8, config.py:34 `status: "primary"`): the Rust core is the primary product; the engine rule is "implement more of the engine," never a browser binary (AGENTS.md:48-50).

---

## Attacks

### Attack 1 — The proposed metadata block is not rule-5 compliant: no totals, no retrieval path, no truncation policy, and prose where a machine contract is promised

**Claim under attack.** 01-proposal.md H5 (line 114): "Each screenshot result carries a `metadata` JSON: `{tier: "T1", rastered: ["boxes","solid-colors","borders","latin-bitmap-text","canvas2d","webgl"], decomposed: {"images": [urls…], "iframes": [urls…], "scripts_hidden": true}, text: "uppercase-5x7-bitmap, latin-only, advance-faithful"}`" — and the brief's demand for "a screenshot metadata block stating EXACTLY what is rastered vs decomposed (never lie with pixels)" (00-brief.md, item 4). 02-research.md H5 verdicts this "PROVEN … the metadata-block design is consistent with what the painter can actually count."

**Attack.** The proposed block violates rule 5 three ways, and the word "enforceable" (00-brief item 4) is not earned:

1. **Unbounded lists, no totals, no truncation statement.** `decomposed: {images: [urls…]}` puts every omitted image URL into every screenshot result. A feed page with 300 images puts 300 URLs (~15–25 KB) into the MCP-path response of *every* capture — the exact token-waste class the audit flagged (lane reading-filter divergence, docs/AUDIT-FULL-2026-11-29.md:58). Rule 5 does not say "list everything you omitted"; it says **report the total, what was returned, what was omitted, and how to retrieve the rest**. The block has no `total`, no cap on the listed subset, no `truncated: true` flag, and no retrieval path. Silent truncation of the *URL list itself* would be a conversion failure inside the very artifact that exists to police conversion failures.
2. **`tier: "T1"` is a free-text string, not a contract.** The caps flip (01-proposal H5) and consumers (vision models, the topic-12 sidecar, test code) must branch on capability — `if (metadata.tier >= 3)`. A string invites the drift disease the whole topic exists to kill ("T1" vs "t1" vs "tier-1"); an integer enum with a `painterRev` capability version is checkable by test.
3. **`text:` is prose inside a machine block.** "uppercase-5x7-bitmap, latin-only, advance-faithful" is a sentence, not fields. After 02-research's H4 correction (5.5 px / 55% ink loss on `I`-class glyphs at fs=16, `#` has no glyph at all — D4), the text disclosure must carry structured facts: glyph set size, ink policy, scripts covered, and a *count* of advance-without-glyph chars (02-research counterexample 9 demands exactly this counter; the proposed block has nowhere to put it).

**Evidence.** 01-proposal.md:114 (the block as written); 00-brief.md item 4 ("stating EXACTLY what is rastered vs decomposed"); AGENTS.md:126-129 (rule 5 text); 02-research.md H5 ("consistent with what the painter can actually count" — counting is asserted, the fields to hold counts are absent); 02-research.md counterexample 9 ("The metadata block needs a 'chars-with-advance-but-no-ink' counter, not just a 'non-Latin' one" — the researcher's own requirement that the proposed schema cannot express).

**The contract I would hold the revision to (concrete design).**

```
metadata: {
  tier: 1,                              // integer enum: 1 layout, 2 +canvas/webgl, 3 +images, 4 +iframes
  mode: "pixels" | "diagram",           // diagram = legacy SVG, explicit fallback (H1 keeps it)
  painterRev: "T1.0",                   // bump on any behavior change; test-pinned
  rastered: { boxes, borders, text_runs, canvas2d, webgl, glyphs_clipped, glyphs_resampled },  // counts
  decomposed: {
    images:  { total: n, listed: min(n, 20), urls: [...first 20], truncated: n > 20,
               retrieval: "topic 11 ships image subresources; URLs listed for fetch" },
    iframes: { total: n, refs: [...], composited: false,
               retrieval: "screenshot {frame: \"<ref>\"}",        // lane EXISTS: shell.rs:1749-1750
               frames_dropped_by_cap: n },                        // MAX_FRAMES=16 / depth 3, frames.py:23-24
    non_latin_runs: n, advance_without_glyph: n
  },
  text: { glyph_set: "5x7-uppercase-43", advance: "layout-proportional",
          ink_policy: "x-resample" | "clip", scripts: "latin-only", ink_case: "uppercased" },
  known_deviations: [ { id, scope: "geometry|paint", since: "T1.0" } ],
  determinism: { noise: "none", persona_seed: null, layout_version: <__layoutVersion> }
}
```

Two contract rules the proposal misses and the research does not state:

- **E1 (provenance):** every count must be emitted *by the painting walk itself* (a counter in the same pass that emits ops), never assembled by host prose — otherwise the metadata and the pixels can disagree, which is the lie this block exists to make impossible.
- **E2 (single source):** both hosts must pass this block through verbatim. Today each host hardcodes its own note and the two notes **already contradict each other** (Attack 3). `__screenshotPNG` returning the block is necessary but not sufficient — the revision must mandate that `shell.rs`/`shell.py` stop authoring screenshot prose entirely.

**On the "known-lies" field.** The assignment asks whether the contract needs a "known-lies" field. It must **not** be named that: a contract field called `known_lies` normalizes lying as a shipped category. The correct field is `known_deviations`, and an entry may be listed only if it passes a three-part test: (a) **systematic** — deterministic given page + painterRev; (b) **bounded** — a quantified error; (c) **not a bug** — a capability/approximation decision, because rule 6 is about *capability gaps* (images, iframes, shaping), and disclosing a *fixable bug* as a "deviation" is dishonesty laundering: the 8-px split (D2) is a bug → fix it, never list it; the 5.5-px ink clip is a policy → choose resample/clip and list it; `top/left` resolving against the flow cursor (D7) is an approximation with unbounded error → list it with scope `geometry` until layout fixes it.

**Severity: MAJOR** (blocks the H5 acceptance criterion "every test fixture's metadata block exactly matches what the painter did" — the schema as proposed cannot express what the painter did).

---

### Attack 2 — The 8-px `__box`/`__lines` split under rules 5/6 and AGENTS.md:90 "fake layout coordinates": where the honest line actually is

**Claim under attack.** 01-proposal.md H1/H2 treat the painter as "reads the layout tree and rasterizes" with the D2 split as a fix-it item; 02-research.md D2 says "Any `__paintPage` consuming both as-is inherits the split … fix before painter work." Neither document classifies the split against the project's honesty rules, and neither states the honest line for a painter that must consume *known-buggy* geometry.

**Attack.** Three sub-questions, answered from the rules:

1. **Is the current approximate SVG painting text 8 px off a "lie" under rules 5/6? Yes — by omission, not by approximation.** The approximation label in AGENTS.md:177 covers *fidelity limits* ("Latin-only text metrics, images referenced by URL not inlined") — bounds a consumer can reason about. It does not cover a *systematic geometry error*: the diagram's `<rect x="8" y="8">` comes from `__box` (post-shift, minidom.js:3233, 3249-3254) while its `<text x="0" y="13.1">` comes from `__lines` (never shifted; painted from `ln.x` at minidom.js:13416). I verified both writers myself: the shift loop at 3249-3254 touches only `n.__box`; the text painter uses `ln.x` directly. "Approximate" implies an error *budget*; a consumer who reads "approximate diagram" cannot factor an undisclosed 8-px systematic offset into their use of the artifact — that is rule 5's "silent truncation" in spatial form: a known deviation between what the artifact shows and what the engine's own state says, with no disclosure. It also fails rule 6's spirit ("represent" means represent the *real* computed layout, not a chimera of two coordinate spaces).
2. **Does a painter reading known-buggy layout violate "fake layout coordinates" (AGENTS.md:90)? No — but the tempting "fix" does.** The rule bans *fabricated* coordinates. A painter that faithfully rasterizes the engine's actual layout state is honest even when the state is buggy: the pixels agree with `getBoundingClientRect` (which returns `__box` — minidom.js:3302-3306, verified), with click hit-geometry, and with every page-visible coordinate API. The violation arises in the *cosmetic* fix: if the painter painted text at `ln.x + 8` to "look right" while the layout engine still disagrees internally, the screenshot would show coordinates the engine's APIs do not hold — ink at odds with `getBoundingClientRect`, i.e., fabricated-for-prettiness coordinates. That is the exact "fake layout coordinates" shape. **The honest line: paint exactly what the layout says (buggy or not), fix the bug in the layout pass (D2's route), and disclose residual approximations as bounded `known_deviations`. Never correct at paint time what the engine does not believe.**
3. **The split is not cosmetic — it corrupts pixel-derived input.** The engine's dispatched clicks pick coordinates from `getBoundingClientRect` + `Math.random()` jitter (minidom.js:1285-1286: `cx = Math.round(rect.left + rect.width * (0.4 + 0.2 * Math.random()))` — verified), i.e., clicks land in `__box` space. Ink is 8 px away in `__lines` space. Any coordinate-based input derived from pixels — topic 12's `act {xy}` stretch goal, a vision model clicking on the text it reads, the H4 hit-box test ("the element whose ink covers pixel (x,y) is the element layout says occupies (x,y)", 01-proposal H4) — systematically misses by 8 px. The H4 acceptance test *cannot pass* until D2 is fixed, which the research correctly says is painter-blocking; the proposal's H4 predicted-outcome sentence does not carry that dependency (it presents the hit-box test as a T1 deliverable while the geometry it needs is broken on every page).

**Per-tier disclosure requirement (what the note/metadata must say, derived):**

- **Diagram mode (today, T0):** must disclose (i) text positions deviate from element boxes by the current shift until fixed; (ii) alpha is dropped by `__colorHex` (`rgba(0,0,0,0.9)` → `#000000` — I verified the 8-digit-hex slice at minidom.js:13196-13204 and the `__colorHex(cs.color)` calls at :13357/:13417; 02-research D6): a 90%-opaque backdrop renders as *fully opaque*, so the topic-12 sidecar showing a modal to a human operator shows a black rectangle where a real browser would show the page dimmed underneath — an honest-mode UX failure neither topic flags; (iii) text is rendered by the viewer's font stack, not the engine.
- **T1 pixels:** disclose the corrected text statement (43-glyph uppercase ink, layout-faithful advances, ink policy with the 02-research-corrected 5.5 px worst case, `#`-class gaps counted), group-opacity leaf-only folding (H2 constraint 3) as a tier limit until scratch tiles exist, and D7 absolute-position flow-anchoring as an unbounded `known_deviations` entry.
- **T2 pixels:** canvas/WebGL are true pixels *of the recorded ops* — but canvas `clip/translate/scale/rotate` are no-ops (minidom.js:5610-5611, verified: `clip: noop, save: noop, restore: noop, translate: noop, scale: noop, rotate: noop`), and `drawImage` of a non-canvas source paints "presence, honestly non-photographic" (minidom.js:5616-5619). AGENTS.md:176's Canvas row does not disclose the transform no-ops. The T2 metadata must carry `canvas_transforms: "no-op"` or the "already true pixels" claim overstates.

**Severity: MAJOR** — and **BLOCKER-conditional**: if the T1 painter ships painting from both spaces without the D2 fix, it ships pixels that lie about click targets on every page; with the fix (already mandated by 02-research H1) it is a disclosure gap.

---

### Attack 3 — The Python screenshot note is a live false disclosure, and the plan leaves it false until "T1 ships"

**Claim under attack.** 02-research.md D5: "shell.py:1378 says 'no canvas pixels; images referenced by URL, not inlined; not pixel-faithful' — but the shared `__screenshotSVG()` it just called *does* embed canvas pixels (R3) … Disclosure drift in the *underclaiming* direction; H5's tier language is the systematic fix." 01-proposal.md H5: "The caps manifest … flips … *only when T1 ships*."

**Attack.** I verified the underclaim first-hand: shell.py:1378-1380's note says "no canvas pixels" while the function it just evaluated (`ctx.eval("__screenshotSVG()")`, shell.py:1367) embeds drawn canvases as PNG data URLs (minidom.js:13375-13395 — the R3 embed block, read this pass), and the Rust lane's note on the *same shared function* says the opposite (shell.rs:1771: "drawn canvases embedded as PNG data URLs"). Two host-authored prose notes about one shared function already contradict each other — the lane-drift disease inside the honesty contract itself. Two further problems:

1. **Classification:** the research calls it "stale" and "understates." Under rule 5 it is stronger than that: it is a **false coverage report returned to the agent on every capture**. An agent reading "no canvas pixels" will not attempt canvas-verification workflows ("did the chart render?") that the product can actually serve — a capability silently hidden by a wrong disclosure. Underclaiming is not victimless honesty; it is misreporting with the sign flipped.
2. **The fix schedule is dishonest:** "tier language fixes this once, in both lanes" (02-research H5 conclusion) couples a one-line correction to a multi-day painter build. A live false statement in shipped output must not wait for T1. The honest fix is immediate: correct shell.py:1378-1380 now (or make both notes identical strings sourced from minidom.js), then replace both with the metadata pass-through at T1.

**Evidence.** shell.py:1367 (`ctx.eval("__screenshotSVG()")`), :1378-1380 (the note); minidom.js:13375-13395 (R3 canvas→PNG embed, read this pass); shell.rs:1771 (contradicting note); AGENTS.md:126-129 (rule 5: report coverage honestly); 02-research.md D5.

**Severity: MAJOR** (a live false disclosure is a rule-5 failure today; the two-lane contradiction proves host-authored prose is structurally incapable of staying honest — which is the strongest possible argument for E2 in Attack 1).

---

### Attack 4 — The H3 verdict is doctrine-consistent, but the research never analyzes the stranding scenario (JS realm wedged/eval-gated/budgeted) nor derives the topic-07 fuel/budget interaction of a page-realm paint pass

**Claim under attack.** 02-research.md H3: "PROVEN (it loses, worse than claimed)" — the Rust-side rasterizer is rejected on drift (D1: every cached butterfly rect is (0,0,0,0) because runtime.rs:1352-1356 reads a nested `rect` object the JS never emits). H1: the single JS paint pass is "the incumbent architecture," both lanes eval the same repo minidom.js (runtime.rs:24 `include_str!`; runtime.py:89/439).

**Attack — part 1 (doctrine): H3's rejection is *consistent* with Rust-primary, and I could not break it.** The doctrine (config.py:34) makes Rust the primary *product*, not a mandate that rendering logic live in Rust. The Rust binary embeds minidom.js at compile time (`include_str!`, runtime.rs:24, verified by the research and spot-checked), so the JS paint pass adds no Python dependency to the primary lane — the opposite of stranding. H3 would have created the second renderer whose drift disease is already live (D1). Where the research is **incomplete** is the failure-mode analysis the assignment names:

- **If the JS engine stalls, the Rust product has no pixels — and no honest verdict for that state.** The screenshot is `rt.eval("__screenshotSVG()")` (shell.rs:1750/1760), soon `__screenshotPNG()` — a page-realm eval on the *same single-threaded actor* as page scripts. Three live gates can kill or hang it, none analyzed in 01/02: (i) a wedged realm (infinite loop; the watchdog is **disarmed by default** — topic-07 brief: "`wall_limit: 0.0` default disarms it"), in which case the screenshot eval hangs with *no verdict at all* — the worst-case dishonesty, worse than a wrong note; (ii) the eval capability gate — `session.configure_runtime` arms `set_eval_allowed(self.gate_eval)` (session.rs:320-334, read this pass; gate stored in doshgentv8, lib.rs:2024-2031): a security-hardened session that disables eval silently loses the screenshot capability, invisible until invoked; (iii) the 512 MiB JS cap (config.py:169-175) against *painter transients + resident page heap* — the research's math (b) bounds the painter in isolation (~15 MB typical, 75-90 MB with the current encoder) but never adds the page: the benchmark record shows nvidia-class pages already exceeded 256 MB caps (topic-07 brief, benchmarks), so a screenshot on a 400 MB page can OOM where math (b) said "fits." The honest contract for all three must be a rule-6 verdict — `screenshot_unavailable {reason: "realm_wedged" | "eval_gate" | "memory_cap", phase}` — never a hang, never silent fallback. The diagram fallback (H1's `mode: "diagram"`) is *also* a realm eval, so it is not a fallback against any of these.

**Attack — part 2 (topic-07 budget interaction, derived).** The assignment asks whether a JS paint pass consumes page fuel/budget. Derivation from the metering code:

- **Fuel: no, today — and that is itself an unreported hole.** Fuel is decremented only through the `__dosh_step` host callable (doshgentv8/core/src/lib.rs:452-467, read this pass: `ActorCommand::SetFuel`; `bridge.fuel.store(current - units)`), and **minidom.js never calls `__dosh_step`** (grep over the file: zero hits; the only callers are the skillion runner's instrumented JS, skillion.rs:1080-1084, and tests). Therefore a page-realm paint+encode of ~3.7 MB costs **zero fuel** while a navigation's script passes are charged — topic-07's verdict contract (`budget_exhausted {wall_ms, fuel_spent, phase}`) would report `fuel_spent` that omits the engine's own paint/encode work. A budget model that meters page JS but not engine-internal evals under-reports real CPU — a rule-5 problem in the budget report, not just an accounting nit.
- **Wall: yes, and it double-charges the page.** The paint eval consumes wall time inside the navigation epoch; at the research's own estimates (sort ~1.3 M comparisons + blit + encode of 3.7 MB — and the *current* encoder does ~11 M+ `push` calls per 02-research math (b), plausibly hundreds of ms), an agent taking 30 verification screenshots during one navigation burns seconds of the page's wall budget — agent tooling stealing page budget. The screencast (H6) makes it structural: 1-3 fps × t_paint inside the realm competes with page JS on the same actor. Topic-07's composition model ("a navigation = fetch + N script passes + M host calls", 07-brief item 1) has **no category for agent-driven engine-internal evals**; neither topic names it.
- **The rule to state:** engine-internal evals (paint, encode, layout) must be either metered (call `__dosh_step` from the painter — but then agent screenshots drain the *page's* fuel: self-DoS) or explicitly declared meter-exempt with a `phase: "screenshot"` line in the verdict, and the host must arm a wall limit on the screenshot eval so a wedged paint returns `budget_exhausted` instead of hanging. Determinism (no `Math.random` in the painter, verified) makes a killed-then-retried paint byte-identical — retry-safety is free, and both topics should say so.

**Evidence.** 02-research.md H1/H3 + D10 (512 MiB cap; no eval size cap); lib.rs:452-473 (`__dosh_step`/`__dosh_fuel_remaining`, read this pass); session.rs:320-334 (fuel/seed/eval-gate arming, read this pass); skillion.rs:1080-1084 (the only fuel consumer); topic-07 brief (`wall_limit: 0.0` default disarmed; nvidia 256 MB; `budget_exhausted {wall_ms, fuel_spent, phase}`); AGENTS.md:41-46 (HONEST CURRENT STATE: the engine is stock rusty_v8 15.2, fork uncompiled — "if the JS engine stalls" is not hypothetical, and the proposal's own H1 disprove criterion names engine-observable disagreement).

**Severity: MAJOR** (the architecture verdict stands; the failure-mode contract and budget classification are missing and are prerequisites for an honest T1 ship).

---

### Attack 5 — T4 (iframe compositing): the tier ladder parks "pixels await frame-doc compositing" without analyzing what compositing requires, and the naive handoff (postMessage of pixel buffers) would violate the frame-isolation design

**Claim under attack.** 01-proposal.md H5: "**T4** = iframe compositing — iframe boxes paint as disclosed decomposition placeholders with frame URLs; pixels await frame-doc compositing (out of T1 scope)." 02-research.md H5 confirms T4 matches the code and never revisits the compositing mechanism.

**Attack.** The placeholder is honest; the silence about the mechanism is not, because the mechanism is constrained by isolation rules the project already enforces:

1. **What exists (verified).** Frames are separate documents with separate JS contexts (frames.py:3-5 — "Each iframe is fetched into its own HTML document and receives a fresh [JS] context"; Rust: one `Runtime` per `ref_id`, session.rs:1497-1545, with same-origin-only localStorage seeding at :1533-1543); frame counts are capped (MAX_FRAMES=16, MAX_FRAME_DEPTH=3 — frames.py:23-24, frames.rs:8-9); postMessage routing enforces origin checks and structured-clone string contracts with sender-identity resolution (frames.py:293-307). The per-frame screenshot lane already exists (shell.rs:1749-1750: `get_or_create_frame_runtime` + `frt.eval("__screenshotSVG()")`).
2. **The handoff options and their honesty costs:**
   - **(a) postMessage the child's PNG into the parent realm — BLOCKER-grade isolation violation.** The parent realm would then *hold cross-origin child pixels* (a reCAPTCHA/Turnstile widget's canvas) in JS-reachable memory. Real browsers treat cross-origin canvas as tainted precisely to prevent parent scripts reading child pixels; this engine's page scripts share the same global as all `__`-prefixed engine APIs (e.g., `__wrWatchInstall` is on `global`, minidom.js:779 — I verified it is a plain global despite the comment claiming page code "cannot read this log"; the log *content* is host-only, the *callable* is page-reachable). Handing frame pixels to the parent realm would be a cross-origin information disclosure plus spoofed channel traffic (a host-fabricated message observable by the parent — the frame-messaging honesty row, AGENTS.md:179, promises only real widget traffic is routed). **Rule: child-frame pixels must never enter any page realm.**
   - **(b) host-side compositing (Rust/Python paste child PNG at the parent's iframe `__box`) — isolation-safe but re-opens the drift lane in miniature:** two host implementations of "place pixels at coordinates," the exact D1 bug class (JS payload shape vs Rust consumer). If chosen, the paste must be a fixed byte contract (parent box + child PNG bytes) with a cross-lane golden test — the butterfly lesson applied *before* the second bug ships.
   - **(c) closure-captured host seam — the design consistent with the engine's privilege pattern:** the engine already separates trusted from spoofed events via a closure-private `__HOST_TOKEN` (minidom.js:51, minted inside the IIFE; page scripts cannot reach it — events without it are untrusted even with `isTrusted` copied, minidom.js:1195 et seq.). The T4 seam should follow the same pattern: the host registers a frame-raster callable, minidom.js captures it into the closure at boot and deletes the global before page scripts run, so only `__paintPage` (closure-internal) can invoke it. Pixels flow child-realm → host → parent painter *without ever being JS-reachable from the parent page context*. None of this is in either document; "out of T1 scope" is fine, but a tier ladder that promises T4 without stating its isolation constraints invites option (a) when someone implements it under deadline.
3. **Rule 5 in T4's metadata:** the frame caps (16 frames, depth 3) silently truncate frame *trees* today; a composited screenshot of a page with 24 iframes shows ≤16 placeholders with no disclosure of the 8 dropped — "silent truncation is a conversion failure" (AGENTS.md:126-129). The T4 metadata must carry `frames_dropped_by_cap` (schema in Attack 1) and the retrieval path (`screenshot {frame}` — exists today).

**Evidence.** 01-proposal.md:114 (T4 text); 02-research.md H5 (T4 confirmed, no mechanism); frames.py:3-5, :23-24, :293-307 (read this pass); frames.rs:8-9; session.rs:1497-1545 (read this pass); shell.rs:1749-1750; minidom.js:51 (closure token), :779 (`global.__wrWatchInstall`); AGENTS.md:90 (no spoofed… hidden unverifiable behavior), :126-129 (rule 5), :179 (frame-messaging honesty row).

**Severity: MAJOR** (design gap with a security side-effect if the naive path is chosen; the placeholder itself is honest and survives).

---

### Attack 6 — Topic 12's dependency on this topic is direction-honest but number-dishonest: it assumes a ~30:1-compressing PNG that this topic's own verified math proves does not exist

**Claim under attack.** Topic 12 (sidecar) 01-proposal.md:38: "Post-topic-03: full-frame 1280×720 RGBA = 3,686,400 ≈ 3.5 MB raw; **PNG-compressed at ~30:1 for typical UI ≈ 120 KB/frame**; at 3 fps ≈ 0.36 MB/s ≈ 2.9 Mbps — loopback-trivial; dirty-rect frames scale this down … $A_{rect}$ ≈ 2–8 KB (**topic 03's own numbers**)." And the dependency statement: "pre-raster: the `__screenshotSVG()` diagram … post-topic-03: the frame-diff screencast stream" (topic-12 01-proposal H1 mechanism).

**Attack.** The *direction* of the dependency is honest in both docs: topic 12 designs the mirror around SVG+ACD now and defers the raster stream (topic-12 brief: "no screenshots/pixels yet → the sidecar's FIRST version may need the SVG diagram + DOM/action-surface projection instead of pixels (design for both)"), and topic 03's H6 is explicitly the later screencast lane. But the *numbers* contradict this topic's verified findings:

1. **The 30:1 compression premise is false for this engine.** 02-research.md math (b)/(c), re-derived and code-verified (minidom.js:13281-13296): the PNG encoder is **stored-block deflate — no compression, content-independent**; a full frame is **3,687,468 B ≈ 3.5 MB**, and H6's own conclusion is that full-frame streaming at 39.3-118 Mbit/s is "infeasible sustained." Topic 12's "120 KB/frame, 2.9 Mbps loopback-trivial" is off by ~30× and inverts this topic's feasibility verdict. If the sidecar's push-frame design (topic-12 rejection-candidate: "push moves to v1 with topic 03") were sized on that number, the first live handshake with a busy page would saturate the WS.
2. **"2–8 KB per rect (topic 03's own numbers)" misquotes topic 03.** This topic's worked rect sizes are ~153.8 KB for a 240×160 card, ~143.5 KB for a 1280×28 ticker, ~4.7 KB for a 48×24 badge (02-research math (c)). The 2-8 KB range matches only the smallest class of rect; a feed-card-class rect is ~20-30× the quoted size.
3. **The pre-raster mirror inherits this topic's undisclosed bugs.** Topic 12's v1 mirror renders the SVG diagram to a human operator — the same diagram that (i) paints text 8 px outside its boxes (D2, Attack 2), (ii) drops alpha so a 0.9 backdrop renders opaque black (D6 — for a *human* looking at a challenge modal, "the mirror went black" is a user-visible lie), and (iii) renders text with the operator's local font stack. Topic 12's H2 discloses "canvas/pixel challenges honestly display 'pixel interaction not yet available'" but nothing about the diagram's own geometry/opacity deviations. The dependency is honest only if topic 12's `mirror_rendered` state contract carries this topic's T0 disclosure set (Attack 2's diagram-mode list).

**Evidence.** topic-12 01-proposal.md:38, H1 mechanism, rejection candidates (lines 135-136), verification trail item 9; topic-12 00-brief.md ("design for both"); 02-research.md math (b)/(c) + H6 conclusion; minidom.js:13281-13296 (stored blocks, read by the researcher; I read :13235-13310 window myself this pass for the encoder shape).

**Severity: MAJOR** (cross-doc consistency is a scoring input; topic 12's bandwidth math must be re-derived against the stored-block encoder before any push-frame decision, and its mirror disclosure must import the T0 deviation list).

---

### Attack 7 — The persona interaction (topic 06): the determinism contract is unstated in BOTH docs, and the one rule that reconciles them must be written down before either lands

**Claim under attack.** Topic-06 brief item 2(c): "canvas/WebGL hash entropy under deterministic software rendering (derive the bits of entropy … ~0 within a build; show why that alone is a strong bot signal and **what honest noise (seeded per-profile, disclosed) adds**)" and item 4: "no per-request randomness (derive why per-request randomness is itself detectable: entropy instability across visits)." 02-research.md H1: "No `Math.random` anywhere in the R1 region (deterministic-raster discipline verified)." 01-proposal.md H5/H6 hinge screenshot honesty on byte-stable output (golden cross-lane test; "the stream never lies" exactness).

**Attack.** The tension is real and verified, and neither topic states the rule that resolves it:

- **Verify the premise.** True. The R1/R2 rasters are pure functions of the drawing ops (AGENTS.md:176: "the old seeded pseudo-noise is gone; `getImageData` returns what was actually drawn"); 02-research verified no `Math.random` in the R1 region. So a canvas challenge hash is a pure function of the drawing script → **identical across every dosh install on earth** — entropy ~0 not just within a build but within the *population*, which is strictly worse than the GPU-variance masking topic 06 describes. Topic 06 correctly wants per-profile seeded noise at the raster.
- **The rule (derived).** Noise and pixel-faithfulness are reconcilable iff **all three** hold: (1) the painter NEVER adds noise — it renders the raster buffer as-is; the screenshot must embed byte-identically what `getImageData`/`toDataURL` return, otherwise the agent-visible and page-visible surfaces disagree (an internal lie: two consumers of one canvas, different pixels); (2) noise enters only **upstream, inside the R1/R2 raster ops**, so the fingerprint surface (`toDataURL`) and the screenshot carry the same bytes; (3) the seed is **per-profile and stable across renders, sessions, and visits** — the only in-realm randomness source is `Math.random`, which the host seeds **per session** (session.rs:323-329 `set_random_seed`, read this pass) — so per-profile noise must NOT derive from `Math.random` (per-session re-seeding = hash instability across visits, the exact bot signal topic-06 item 4 says to avoid) but from the persona document's profile id.
- **What breaks if the rule is unstated and topic 06 lands first:** (a) H1's golden cross-lane test (byte-identical PNGs) fails spuriously unless both lanes pin the same persona seed — the fixtures must either disable persona noise or fix the seed in metadata (`determinism.persona_seed`, Attack 1 schema); (b) H6's exactness corollary dies if noise is re-rolled per repaint — clipped re-paint would no longer be pixel-identical to full repaint, breaking "the stream never lies" *inside* the engine (02-research counterexample 5 names dropped-seq as the other way); (c) topic-06's own stability argument is violated. Per-render noise is thus simultaneously a pixel-faithfulness violation (this topic) and a detectability regression (topic 06) — the rare case where two topics' honesty rules reinforce rather than trade off.

**Evidence.** topic-06 00-brief items 2(c)/4; 02-research.md H1 (no-randomness verification) + counterexample 5; 01-proposal.md H1 (golden test) / H6 (exactness); AGENTS.md:176 (seeded pseudo-noise removal); session.rs:323-329 (per-session PRNG seeding, read this pass).

**Severity: MAJOR** (an unstated cross-topic contract whose violation invalidates this topic's two central test mechanisms; the fix is one paragraph in each doc).

---

### Attack 8 — The honesty tables around this feature lie about the engine itself: AGENTS.md still says QuickJS is the default and frames.py's docstring says frames get "a fresh QuickJS context"

**Claim under attack.** 01-proposal.md internal reasoning: "QuickJS is banned (`config.py:117-121`) … both lanes evaluate the same minidom.js inside the same home-grown V8." 02-research D12: R1/R3 tests still import banned quickjs.

**Attack.** The code truth: `webresearch/config.py:111-117` — "QuickJS is BANNED on this build (2026-11-07) … `JS_ENGINE_DEFAULT = "doshgentv8"`" (read this pass). But AGENTS.md:160 (the capability table the tier ladder must update) still opens with "**QuickJS** = default (`webresearch/engine/runtime.py`, `from quickjs import Context`)" — a false statement in the very file whose rows 176-177 carry the screenshot honesty contract this topic is rewriting. Similarly frames.py:3-4's docstring: "receives a fresh **QuickJS** context" (read this pass) — stale in the frame lane this topic's T4 will touch. If the T1 ship updates AGENTS.md's Canvas/SVG rows (as H5 mandates) but leaves the engine row lying, the pixel-pipeline documentation lands on top of a table that misreports the engine executing it — the audit's "docs drift" disease (docs/AUDIT-DOC-DRIFT-2026-11-29.md) recurring inside this topic's own deliverable. The disclosure-text update must include these two rows/docstrings, and D12's test-migration item (new tests target the doshgentv8 facade) should be an acceptance criterion, not a footnote.

**Evidence.** AGENTS.md:160 (read this pass); config.py:111-117; frames.py:3-4; 02-research.md D12; docs/AUDIT-DOC-DRIFT-2026-11-29.md:18-22 (drift precedent).

**Severity: MINOR** (cheap fix, real drift, already half-known).

---

### Attack 9 — Residual disclosure gaps in the tier contract: password-dot length elision, the elementFromPoint stub, and the missing canvas-tainting precondition for T3

**Claim under attack.** 01-proposal H5: "Proven if … a red-team test — page with an image, an iframe, CJK text — shows the metadata says all three are decomposed/absent." 02-research H4 evidence: "(iii) hit-box test: `document.elementFromPoint`-equivalent on the raster matches `node.__box` occupancy."

**Attack.** Three small honesty holes the revision should close:

1. **Password dots are a fixed 10 glyphs regardless of value length** (minidom.js:13401: the painter emits a literal `"••••••••••"` — read this pass). That is good secret hygiene (length-eliding) but undisclosed: a vision model reading the screenshot will infer "10 characters." The metadata should say `passwords: "fixed-10-dots, length-eliding"` — an honest pixel needs its honest caption.
2. **`elementFromPoint` is a stub** (`doc.elementFromPoint = function () { return doc.body; }`, minidom.js:11555) — so H4's "elementFromPoint-equivalent" test cannot use the DOM API; it must be a custom `__box` walk. The research's wording implies the API exists; the acceptance test must name the custom comparator or it will silently test the stub.
3. **T3's real precondition set is missing the canvas origin-clean rule.** Today `drawImage` of a non-canvas source paints a "presence, honestly non-photographic" rect (minidom.js:5616-5619), so cross-origin pixel tainting is unreachable. The moment topic 11 ships image loading, `drawImage(<img>)` + `getImageData`/`toDataURL` on a cross-origin image becomes a **cross-origin pixel disclosure** real browsers prevent via canvas tainting (origin-clean flag). Neither 01/02 nor the T3 tier text mentions it; if it ships unmarked, T2's "already true pixels" claim becomes an overclaim over a security gap. T3 must ship with origin-clean semantics (taint the raster on cross-origin draw; `toDataURL`/`getImageData` throw) or disclose the gap.

**Evidence.** minidom.js:13401, :11555, :5616-5619 (all read this pass); 01-proposal H4/H5; 02-research H4 evidence item (iii).

**Severity: MINOR** (individually small; #3 is a hard precondition for T3 and should be promoted to the revision's tier table).

---

## What survives

Things I attacked and could **not** break (stated explicitly):

1. **The core architecture verdict (H1): both lanes eval the same repo minidom.js.** I independently verified `runtime.rs:24` (`include_str!` of the repo copy) and `runtime.py:89/439` (repo copy, editable install) — the bytes-out seam premise is code-true. The `.venv` drift is latent (research D11), not live.
2. **The H3 rejection evidence (D1).** I read runtime.rs:1352-1360 against the flat boxObj literal (minidom.js:14417-14427): the nested-`rect` read is real, `unwrap_or(0.0)` fires on every field, `occluded` is absent from boxObj — the butterfly cache really is degenerate. The drift argument against a Rust renderer is sound and strengthened, not refuted.
3. **The underclaim finding (D5) itself.** I verified shell.py:1378-1380 against minidom.js:13375-13395: the note is false today. The research's *finding* survives; my attack is only against its classification and fix schedule (Attack 3).
4. **The Porter-Duff/associativity derivation (math a).** The algebra is correct as re-derived (I checked the premultiplied expansion independently); the group-opacity counterexample (0.75 vs 0.5) is right, and the exact-dirty-rect corollary is valid under the no-group-opacity-crossing condition — the corollary is what topic 12's push-stream would rely on, and it holds *given* the determinism rule of Attack 7.
5. **The bandwidth math (H6 math c).** The stored-block cost model is code-true (minidom.js:13281-13296), the +12 B/rect correction checks out, and the infeasibility conclusion for full-frame streaming stands — indeed it is the very number that falsifies topic 12's 30:1 premise (Attack 6): the math survives, and it indicts the neighbor doc.
6. **The corrected H2 counterexample (z-index:0, not auto).** The re-derivation matches CSS2.1 §9.9.1/App. E; the corrected context rule ("positioned AND integer z-index; z:auto never captures") is right, and the flat-sort counterexample with `z-index:0` on the parent genuinely distinguishes flat from context-path keys.
7. **The D2 finding (8-px split) as a fact.** I verified the shift loop (3249-3254) touches only `__box` and the text painter uses `ln.x` raw — the split is real and unconditional. What does not survive is the proposal's implicit claim that its H4 hit-box test can pass before the fix (Attack 2.3).
8. **The tier ladder's direction (T2 already true pixels; T3 blocked on topic 11; T4 placeholder-not-fake).** The embed path, the neutral placeholders, and the placeholder-never-fake policy all match code (minidom.js:13375-13399). The ladder concept survives; its *contract* does not (Attack 1).

---

## Scoring inputs

Dimension scores for the research pass (02-research.md), per rubric §5 (0-10):

| Dimension | Score | Justification (one line) |
|---|---|---|
| Evidence | 9 | File:line everywhere plus empirical harness runs; docked 1 for leaving the V8-parity assumption unpinned (its own P1, trail item 11) and for zero budget/fuel interaction evidence despite topic-07's live seams. |
| Feasibility | 7 | The painter core is honestly bounded and its prerequisites (typed-array encoder, D2 fix) are correctly ordered — but the failure-mode contract (wedged realm/eval gate/memory cap) and the rule-5-compliant metadata schema are missing, so an implementer cannot ship the *honest* part of T1 from this doc alone. |
| Impact | 9 | Attacks the audit's single largest product-parity gap (audit D1-class "pixel screenshots" on the primary lane); tier ladder maps cleanly onto the vision-verification, sidecar, and persona consumers. |
| Novelty/Honesty | 7 | The never-lie-with-pixels framing and placeholder policy are genuinely strong and code-aligned — but the metadata block as designed violates rule 5 (no totals/retrieval/truncation), the live false note is left unfixed until T1, and no cross-topic honesty contract (noise, budget, topic-12 numbers) is stated. |
| Risk-fit | 7 | Drift risk is handled better than any prior subsystem (golden cross-lane test, D1 contract-test upgrade) — but realm-stranding, fuel/wall accounting, T4 isolation constraints, and canvas-tainting-at-T3 are unanalyzed risk surfaces with security side-effects. |

Average: (9+7+9+7+7)/5 = **7.8 → REVISE** (threshold 8.0). The revision's shortest path to 8.0: (1) replace the H5 metadata JSON with the rule-5-compliant contract (Attack 1) + pass-through mandate (Attack 3); (2) add the screenshot failure-verdict + budget-classification paragraph (Attack 4); (3) write the determinism/persona-noise rule into both topics (Attack 7); (4) add the T4 isolation constraints and T3 tainting precondition to the tier table (Attacks 5, 9.3); (5) file the topic-12 number corrections upstream (Attack 6).

---

## Verification trail

All reads were targeted greps + 50-120-line windows; repo root `/Users/asishsharma/dosh-browser`.

1. `research/WORKFLOW.md` (full, 120-line head) — stage contract, rubric, evidence rules; `research/topics/03-pixel-raster-pipeline/00-brief.md` (22 lines), `01-proposal.md` (176 lines, full), `02-research.md` (208 lines, full) — read completely as required.
2. AGENTS.md:20-60 (no-Chromium rule, engine honesty state), :85-98 (the "no fake layout coordinates" rule), :99-133 (conversion protocol rules 1-7 — rule 5 at :126-129, rule 6 at :130-133), :160 (QuickJS-default row), :174-180 (Canvas/iframe pixels row, SVG-diagram honesty row, Trusted-events row, frame-messaging row), :317-340 (engineering rules).
3. `webresearch/config.py:100-130` (QuickJS ban block, `JS_ENGINE_DEFAULT`), grep `primary` → :34/:214 (Rust primary).
4. `webresearch/shell.py:1350-1390` — screenshot arm: :1367 eval, :1378-1380 note (underclaim pinned).
5. `dosh-browser-core/src/shell.rs:1700-1790` — caps manifest :1719 (pixel-faithful entry), screenshot arm :1743-1764, frame screenshot :1749-1750, Rust note :1771.
6. `webresearch/engine/minidom.js` targeted reads: :3226-3260 (bodyMargin=8 :3233; shift loop :3249-3254 — `__box` only), :13313-13430 (`__screenshotSVG` painter: R3 canvas embed :13375-13395, blank-canvas placeholder :13396-13399, hidden-input policy, password dots :13401, text from `ln.x` :13416, doc-order recursion), :13196-13204 (`__colorHex` drops alpha: 8-digit hex sliced to 6), :3302-3306 (`getBoundingClientRect` returns `__box`), :1284-1286 (click coords = `getBoundingClientRect` + `Math.random()` jitter), :51 (`__HOST_TOKEN` closure token), :755-805 (`__wrWatch`: descriptor strings, cap 500 + shift, `global.__wrWatchInstall` at :779), :11555 (`elementFromPoint` stub), :5600-5650 (canvas `drawImage` non-canvas presence-rect :5616-5619; transform no-ops :5610-5611).
7. `webresearch/engine/frames.py:1-30` (separate documents + fresh JS context, MAX_FRAMES/MAX_FRAME_DEPTH :23-24), :275-307 (origin checks, structured-clone strings, sender identity); `dosh-browser-core/src/frames.rs:1-40` (same caps :8-9).
8. `dosh-browser-core/src/session.rs:320-334` (configure_runtime: virtual clock, PRNG seed, fuel, eval/wasm/network gates), :1490-1545 (`get_or_create_frame_runtime`: per-frame Runtime, same-origin localStorage seeding).
9. `doshgentv8/core/src/lib.rs:440-480` (`__dosh_step` fuel decrement + `__dosh_fuel_remaining`; `set_eval_allowed` :2024-2031); grep `__dosh_step` across minidom.js → **zero hits** (the painter is fuel-exempt today); `dosh-browser-core/src/skillion.rs:1060-1110` (the only live fuel consumer, disclosure comment).
10. `research/topics/07-navigation-wall-budget/00-brief.md` (full) + `01-proposal.md` (grep-targeted: budget composition, `budget_exhausted {wall_ms, fuel_spent, phase}`, fork/restore, honest-verdict items).
11. `research/topics/12-human-handshake-sidecar/00-brief.md` (full) + `01-proposal.md` (grep-targeted: H1 mechanism `mirror.frame`, :38 bandwidth math with "PNG-compressed at ~30:1" and "A_rect ≈ 2-8 KB (topic 03's own numbers)", rejection candidates, verification trail).
12. `research/topics/06-persona-coherence/00-brief.md` (full) — items 2(c) and 4 (canvas noise, per-request-randomness detectability).
13. Not re-run this pass (accepted from 02-research.md's own trail, spot-checked against code): the empirical harness results (D2 geometry, D7 absolute-position flow anchoring), the PNG byte arithmetic, and the `.venv` 5,289-line diff — each has a file:line anchor I verified independently where it mattered to an attack.
