# Critique C — 02-css-cascade-engine (v1)

Spec/rules conformance pass. Every attack below cites `02-research.md`, `01-proposal.md`, or code I re-verified myself. Spec citations marked **[VERIFIED — primary]** were fetched this session from the archived W3C TR (css-cascade-4 and css-cascade-5) or MDN spec tables; **[VERIFIED — secondary]** are sources quoting the spec; **[knowledge]** is my own recall, unverified this session.

---

## Attacks

### Attack 1 — The proposal's quoted cascade ladder REVERSES the normal-tier origin order, and the research endorsed it as "held" (MAJOR)

**Claim under attack.** `01-proposal.md` H5: "The full ladder, descending precedence: transition declarations > **important UA > important user > important author** > animation > **normal UA > normal user > normal author** (inline included)." `02-research.md` H5 "What held": "the overlay-after-inline position is correct for the normal tier per CSS Cascading 4 §6.4 (animation > all normal author, inline included); the missing structure is the important tier above animation" — and the verdict table marks H5 **PROVEN** without flagging the quote.

**The attack.** The important rungs are correct, but the normal rungs are backwards. Per the primary spec text, normal **author** beats normal **user**, which beats normal **user agent**. The proposal's chain, read left-to-right with `>` meaning "beats," asserts normal UA beats normal author — the exact inversion of the cascade's reason to exist (it is why the proposal's own `#keep[hidden] { display: block }` author rule overrides the UA `[hidden]` default, pinned at `tests/test_visibility_truth.py:144-154`). The researcher verified only the animation-vs-inline slice and never compared the quoted ladder against the spec list it cites.

**The evidence.** **[VERIFIED — primary]** CSS Cascading and Inheritance Level 4 and Level 5, §6.1 "Cascade Sorting Order" (archived W3C TR, fetched this session): "The precedence of the various origins is, in descending order: 1. Transition declarations 2. Important user agent declarations 3. Important user declarations 4. Important author declarations 5. Animation declarations 6. **Normal author declarations 7. Normal user declarations 8. Normal user agent declarations.** Declarations from origins earlier in this list win over declarations from later origins." Cross-checked against an independent secondary source quoting the same 8-rung order **[VERIFIED — secondary]**.

**What this does NOT invalidate.** The animation position your brief asks about is **CORRECT and now spec-verified**: animations sit at rung 5, below important author (rung 4) and above normal author (rung 6) — exactly "between important author and normal author." The reduced implementable ladder the research derives (`important-author > animation > author-normal (inline included) > implicit-UA-defaults`) occupies spec rungs 4>5>6>8 and is conformant in every relative position it implements. The defect is in the artifact's *statement of the spec*, not in the reduced design — but an implementer must not be able to read a backwards ladder in a doc the researcher stamped PROVEN. It must also be fixed because a future user-origin rung (reader accessibility styles) ordered by this quote would invert the accessibility intent of `!important` user origin — which the spec's reversed-important ordering exists to protect.

**Sub-finding (citation number).** Both artifacts cite "CSS Cascading 4 §6.4" for the origin ladder. **[VERIFIED — primary]** In both Level 4 and Level 5 the sorting order is **§6.1**; in Level 5, §6.4 is the *Cascade Layers* section — i.e., the citation points at the one part of the sorting order (layers) the design ignores (Attack 2). Severity within this attack: MINOR, but fix it — a spec-conformance topic that misnumbers its central section in both documents has a verification discipline problem.

**Severity: MAJOR** (spec statement verifiably wrong and researcher-endorsed; zero behavioral impact on the reduced ladder as designed).

---

### Attack 2 — The Layers criterion of the cited section is absent from the ladder, the at-rule census, and the disclosure plan (MINOR)

**Claim under attack.** `01-proposal.md` H3 feature set and H5 ladder; `02-research.md` at-rule census greps `@media|@supports|@font-face|@import|@container` (Discovery #8) and never mentions `@layer`; neither artifact lists cascade layers as out-of-scope.

**The attack.** Cascade 5 §6.1 sorts partly by **Layers**: for normal declarations unlayered styles beat layered ones; for important declarations the order **reverses** **[knowledge — the archived fetch truncated at the Layers criterion; the criteria sequence Origin → Context is primary-verified, Layers order is recall]**. The proposal builds an origin ladder and a specificity tuple with no layer dimension and no `@layer` parsing, and neither artifact discloses the omission. A sheet using `@layer` (Tailwind v4 output leads with it; modern resets and design systems follow) would be mis-prioritized silently — the same silent-misordering class this topic exists to eliminate.

**The evidence.** My greps: `@layer` in `testhtml/test1.html` → **0 hits**; in `webresearch/engine/minidom.js` → **0 hits**. So the flagship fixture is clean today and the omission is defensible as staged scope — but per AGENTS.md:71/92 ("If a capability is missing, name it explicitly") the unimplemented layer criterion must be a named exclusion with the layer ordering rule stated for when it lands, not an invisible hole. The census's grep set (`@container` was remembered; `@layer` was not) shows the at-rule inventory was enumerated from habit, not from the spec's at-rule landscape.

**Severity: MINOR** (no fixture evidence today; must appear in the deferred-with-disclosure list).

---

### Attack 3 — The `:hover` deferral's justification is factually wrong: the engine dispatches trusted hover events TODAY, creating an undisclosed three-way incoherence (MAJOR)

**Claim under attack.** `01-proposal.md` H4: "Deferred with explicit disclosure: `:hover`, `:focus-within`, `:focus-visible`, `:active` — they need pointer/focus-chain plumbing owned by the interaction lane; **fake-matching them would violate the no-spoofing honesty rule**." `02-research.md` H4: "Hover/active: grep `__hovered|setHover|__pointer` = 0 — deferring `:hover`/`:active` and disclosing it is the honest choice, **confirmed**."

**The attack.** The grep proves no *stored* hover state — it says nothing about pointer *semantics*, which exist and are trusted. The engine's trusted click path dispatches the full pointer sequence — `pointerover → mouseover → pointerenter → mousemove` — with `isTrusted: true, __trusted: __HOST_TOKEN`, under the comment "Native (host/agent) click — **full W3C cascade in spec order**" (`minidom.js:1296-1306`), and a second trusted hover dispatch exists at `:13931-13934`. So the engine already asserts "this element is being hovered" to the page on every action, with real coordinates derived from the element's own box (`:1285-1286`). The claim "no pointer state exists" is therefore false as stated: the state exists transiently at exactly the two dispatch sites where real browsers update their own `:hover` state. Matching `:hover` against "the element that last received trusted pointerover/pointerenter" is **representation, not spoofing** — the "fake-matching" framing is a strawman against a nonexistent design. Worse, the chosen arrangement is a three-way contradiction on the single question "can this engine hover?":
- media layer: `(hover: hover)` → false (H3 "honest false"),
- CSS layer: `:hover` → never-match (H4 deferral),
- event layer: `mouseenter`/`pointerenter` fire on every trusted click (`:1300-1303`) — which by definition is hover capability.

A page with a JS-driven hover tooltip shows it; the same page's CSS `:hover` dropdown never opens; the media query says the engine can't hover at all. No surface discloses any of this to the planner. That is precisely the class of mixed-signal behavior AGENTS.md:90-92 ("No spoofed trusted events... If a capability is missing, name it explicitly") and conversion protocol rule 6 (`AGENTS.md:136-138`, "Represent—not pretend... Never let an unavailable action appear successful") exist to prevent: the engine makes hover *appear* to happen at the event layer while the capability is unavailable at the CSS layer.

**The evidence.** `minidom.js:1296-1306` (trusted pointerover/mouseover/pointerenter/mousemove with `__HOST_TOKEN`), `:13931-13934` (second site), research H4's own grep line (correct for stored state, irrelevant for events), research verdict "confirmed" — a confirmation reached without ever grepping the event vocabulary (`mouseover|mouseenter|pointerover` → 15+ hits, my grep). Note the pointer sequence also never dispatches `pointerout`/`pointerleave` (my grep found none), so even the honest implementation must define sticky-vs-cleared semantics — a real design question the artifacts never reach because they believe there is nothing to design.

Deferring `:hover` remains a legitimate *staging* choice; what is not legitimate is the false justification, the "confirmed" stamp on it, and the missing disclosure of the event/CSS/media incoherence. The honest v2 must either (a) store hover state at the two existing dispatch sites and support `:hover` in tranche 2, or (b) defer AND disclose the incoherence explicitly, including to the agent via caps (Attack 4).

**Severity: MAJOR.**

---

### Attack 4 — "Disclosed" is claimed five times, but neither artifact ever names the project's disclosure surface — the caps manifest — and that surface has already drifted between the two lanes (MAJOR)

**Claim under attack.** `01-proposal.md` H3: "the code comment must disclose this — matching the project rule that no-op surface must be labeled, never silently faked"; H4: "Deferred with explicit disclosure"; `02-research.md` Discovery #11: "a disclosed out-of-scope list should be added to H4." Grep for `caps` in `01-proposal.md` and `02-research.md`: **0 hits** (my grep).

**The attack.** Code comments are developer-visible. The project's **agent-visible** disclosure architecture is the `caps` manifest, and the artifacts never touch it. Verified structure: `webresearch/shell.py:1282` (`if name == "caps"`), `engine_available` at `:1325`, `engine_gaps` at `:1337` with the self-description "honest manifest: available items cite engine evidence; unavailable items state why" (`:1348-1349`), mirrored in the Rust core at `dosh-browser-core/src/shell.rs:1581` (caps arm) and `:1713` (`engine_gaps`), with a pinned test `test_caps_manifest_live_counts_and_honest_unavailable` (`shell.rs:3052`). This is where caret/canvas are disclosed today — exactly the pattern your brief points at: `shell.py:1317-1318` `{"capability": "caret/selection in editors", "reason": "contenteditable types plain text only; no caret model..."}` and `:1345-1349` `{"capability": "canvas text glyphs", ...}`, plus `page_unavailable` entries gated on live per-page counts (`:1289-1296`). ACD is the *wrong* surface for this: ACD is the typed content-block projection (AGENTS.md:211 — references/frames/JSON-LD into heading/text/list blocks); a capability gap is not content.

Under the project's own rules, the deferred `:hover`/`:active` (research counts `:hover`×23, `:active`×5 on the flagship fixture) and the 42 in-no-tranche selectors (30 pseudo-element + 12 `-webkit-*`, Discovery #11) are **silent drops** as currently planned:
- AGENTS.md:92 — "If a capability is missing, **name it explicitly**, implement it natively, and add a hermetic regression test."
- AGENTS.md:334 — "**Never drop controls silently.** If a budget hides part of the action surface, **say how many**." An agent planning against a mega-nav that opens via `.menu-item:hover > .dropdown` gets a dead menu with no signal why; per AGENTS.md:334's principle, the surface shape must be visible.
- Conversion protocol rule 5 (AGENTS.md:131-134) — "**Silent truncation is a conversion failure**": 42 of 207 colon-dropped candidates silently never-match with no count, no reason, and no surface.
- Conversion protocol rule 6 (AGENTS.md:136-138) — "**Represent—not pretend**... expose its structure, label, action requirements, and **the missing capability**."

The correct disclosure (v2 must specify it): `engine_gaps` entries in **both** shells, e.g. `{capability: "CSS pseudo-elements (::before/::after generated content)", reason: "no generated-content subsystem; rules parse but never apply — icons/separators injected via :before may be missing"}`, `{capability: "CSS :hover/:active state", reason: "no stored pointer state; hover rules never match (trusted mouseenter events ARE dispatched on actions)"}`, plus optionally a live per-page count in the caps probe (the probe already runs `document.querySelectorAll` per shell.rs:1608).

**The evidence gets worse — the surface is already drifted between lanes.** Rust `shell.rs:1717` says `{"workers as real threads", "single-threaded emulation; **constructors inert**"}` while Python `shell.py:1329-1332` lists `"workers (W1)"` under **engine_available** — "Worker constructor live: script fetch + postMessage/onmessage message channels (tests...)" (AGENTS.md:257 confirms W1 DONE). Rust `shell.rs:1718` says `"service worker execution — **simulated, not executed**"` while Python `shell.py:1332-1336` lists SW execution under engine_available with W2 test evidence (AGENTS.md:220: "service worker execution... ✅ Implemented, both lanes"). Two capabilities are described oppositely in the two caps manifests **today**. Any CSS disclosure added to one lane only repeats this; the v2 must declare which lane's caps is authoritative (or keep both in lockstep with a shared test).

**Severity: MAJOR** (process/rules violation, verified, cheap to fix, but it is the difference between "honest disclosure" and "comments nobody reads").

---

### Attack 5 — The pseudo-element census misdescribes the fixture's syntax: the 30 pseudo-element rules use LEGACY SINGLE-COLON forms the planned tokenizer will misclassify, and "pseudo-elements: none today" is false (MINOR)

**Claim under attack.** `02-research.md` Discovery #11: "Unserved by any tranche: `::after`×21 + `::before`×9 (pseudo-elements) + `-webkit-*`×12"; `01-proposal.md` H5: "pseudo-elements would count in C; **none today**."

**The attack.** The fixture contains **zero** double-colon pseudo-element selectors: grep `::after|::before` on `testhtml/test1.html` → **0 hits**. The pseudo-element rules are written in the **legacy single-colon syntax**: `:after` ×28, `:before` ×16 token occurrences, e.g. `.select__option[data-v-bcd03a67]:after {` (my grep + sample read). Per Selectors 4, the four legacy pseudo-elements (`:before`, `:after`, `:first-line`, `:first-letter`) MUST accept the single-colon form **[knowledge — not fetched this session]**. This creates two concrete defects:
1. **The research's census notation is wrong about the fixture** — it reports `::after`/`::before`, a syntax that appears nowhere in the file it counted.
2. **The unified tokenizer must classify single-colon `:after`/`:before` as pseudo-ELEMENTS, not pseudo-classes** — or H5's tuple counts them in the B component (pseudo-class) instead of C (spec: `.x:after` = (0,1,1)), and H4's deferred-list routes them through the unknown-pseudo-class path (invalid → drop) instead of the pseudo-element path (valid → applies only to generated boxes). The observable cascade behavior coincidentally coincides (never-match either way), but the two paths diverge the moment pseudo-elements or `getComputedStyle`-adjacent work lands, and the classification belongs in the parse design, not luck.

Also false as stated: "pseudo-elements... none today." The engine paints `::backdrop` — R4 gives promoted dialogs/popovers "a real backing box" at `minidom.js:3995-4028` (`:4011-4015`: full-viewport `__backdropBox`), documented in AGENTS.md:177 ("promoted dialogs/popovers render with their ::backdrop"). It is not *cascade-selected*, so the kernel of truth survives, but the caps entry and deferred-list language must say "**no cascade-selected pseudo-elements / no generated content**," not "no pseudo-elements" — a disclosure that overstates a gap is as dishonest as one that hides it.

**The evidence.** Greps above; `minidom.js:3995-4028`; AGENTS.md:177; research Discovery #11's own numbers.

**Severity: MINOR** (unobservable in today's cascade; becomes observable the moment the specificity tuple or any pseudo-element work ships).

---

### Attack 6 — The media feature set is silently Level-mixed, the per-feature "honest today" answers are unstated, and the persona seam that must feed `__mediaState` already exists but is never wired (MAJOR)

**Claim under attack.** Your brief's framing ("CSS Media Queries 4 feature list — width/height/dpr/prefers-reduced-motion/prefers-color-scheme") and `01-proposal.md` H3's feature set ("min/max-width, ..., `prefers-color-scheme`, `prefers-reduced-motion`, `hover`/`pointer` (honest `none` — headless has no pointer), range syntax").

**The attack, in four parts.**

**(a) Level attribution is wrong for the user-preference features.** `prefers-reduced-motion` is a **Media Queries Level 5** feature **[VERIFIED — MDN spec table: "Media Queries Level 5 # prefers-reduced-motion"]**, as are `prefers-color-scheme` and `prefers-contrast` **[knowledge]**; width/height/aspect-ratio/orientation/resolution/range-syntax and `hover`/`pointer`/`any-hover`/`any-pointer` are MQ4. The honest enumeration for this engine:
| Feature | Level | Honest answer TODAY |
|---|---|---|
| width/height (+range syntax) | MQ4 | **truthful from the real layout viewport** — `innerWidth/innerHeight = 1280/720` write-once (`:13152-13153`), consumed by layout; the current lie is `matchMedia`'s constant false, not the 1280 |
| aspect-ratio / orientation | MQ4 | derived (16:9, landscape) — truthful |
| resolution / dpr | MQ4 | **conditionally honest** — `devicePixelRatio = 2` (`:11937`) asserts a 2× physical raster; screenshots are "SVG layout diagram only... not pixel-faithful" (AGENTS.md:177, caps engine_gaps "pixel-faithful screenshot") — the dpr answer is only as honest as topic 03's raster makes it. **Cross-topic flag 03.** |
| prefers-reduced-motion | **MQ5** | `no-preference` is truthful (the engine runs keyframes on the real frame clock, `:2311-2341`, overlay `:5343-5348`) — but there is **no config knob** (grep `prefers|reduced` in `webresearch/*.py` + engine = 0, mine and the research's) — a persona later claiming "reduce" while animations still run would be a NEW lie. **Cross-topic flag 06.** |
| prefers-color-scheme | **MQ5** | `light` truthful (no dark-mode rendering exists); same config caveat |
| hover / pointer | MQ4 | **incoherent today** — see Attack 3; "headless has no pointer" is contradicted by the engine's own trusted `pointerenter` dispatch. Real headless Chromium answers `hover: hover` true. Pick one story for media + CSS + events |

**(b) Is 1280×720 the honest answer?** Yes — *for the layout viewport*. It is what layout actually lays out at (`:13152` write-once, defensive consumers at `:2716`, `:3530-3531`, etc. — research's map held under my spot checks), so H3's invariant (τ over the same V layout uses) is the right honesty frame, and `matchMedia("(min-width: 768px)") === false` at a 1280px viewport is the live lie (verified stubs, Attack 7).

**(c) The persona seam exists and is never mentioned.** Topic 06's brief (`research/topics/06-persona-coherence/00-brief.md:8`) names the incoherent trio: `screen` 1920×1080 (verified at `:11925-11930`), `devicePixelRatio` hardcoded 2 (`:11937`), `visualViewport` static 1280×720 (`:11938-11948`). Persona coherence requires a **stable, coherent, configurable** viewport — and the host→JS injection seam already exists: `runtime.py:1032` injects `globalThis.__WR_DEVICE = {...}` (built by `_device_block()`, runtime.py:141+, "Only genuine OS-reported values are used; nothing is fabricated"), consumed at `minidom.js:5700/:5713`. The proposal instead hardcodes `__mediaState` values **inside minidom.js** and converts `innerWidth` to a getter over them. If topic 06 lands persona screen/dpr/viewport through `__WR_DEVICE` while H3's state stays hardcoded, two sources of truth re-emerge — the exact dual-literal drift class (`:11938` vs `:13152`) the proposal cites as motivation. The v2 must place `__mediaState`'s authoritative values on the host side of the seam (extend the device block or a sibling `__WR_VIEWPORT`), defaulting to 1280×720/2, and read them everywhere.

**(d) `prefers-reduced-motion` as a fixed value interacts with the cascade.** MDN's own example for the feature is a pair of animation rules where the reduced-motion override wins by source order **[VERIFIED — MDN prefers-reduced-motion page]**. Since ~5 `prefers-reduced-motion` headers exist on the flagship fixture (research Discovery #8), the fixed `no-preference` decision makes those overrides never-apply — correct given the engine does animate, but the reasoning ("engine runs animations ⇒ no-preference is what we truthfully do") must be written down, because the inverse config (persona says reduce, engine still animates) is the dishonesty trap.

**Severity: MAJOR** (the persona-seam omission is a real design gap in H3's single-source claim; the level mis-attributions are MINOR inside it).

---

### Attack 7 — The "one evaluator" cannot serve the styles.py gate as designed: the single-evaluator claim spans a language boundary with no specified state home, and the two matchMedia stubs have different interfaces (MAJOR)

**Claim under attack.** `01-proposal.md` H3: "One query parser + one evaluator `evaluateMediaQuery(qAST, state)` serves BOTH the `@media` pre-pass... and `matchMedia(q)`." Your brief: "the single-evaluator design must serve THREE consumers (@media blocks, matchMedia at two sites, the styles.py gate): does the proposal actually enumerate all three?"

**The attack.** The proposal enumerates **two** (@media + one matchMedia site at `:5352`). The research correctly finds the missing two — the second stub at `:9585` (Discovery #5) and the `applies_to_screen` gate (H3 "What broke" #2) — so the full consumer set is **four**: (1) `@media` pre-pass in JS; (2) `matchMedia` at `:5354`; (3) the `matchMedia` fallback at `:9585`; (4) `applies_to_screen` at `styles.py:34`, called from `load_stylesheets` at `:67-68`, which blocks `<link media="(min-width: 768px)">` as `media-mismatch:{media}` — so **responsive external sheets are never fetched today**. Verified all four anchors myself.

But neither artifact closes the architectural loop: **`styles.py` runs in Python; `evaluateMediaQuery` is specified in minidom.js; Python cannot call it.** `load_stylesheets` is invoked from `runtime.py:1063-1065` with `(links, url, client, headers)` — **no viewport state is passed** (my read), and no bridge exists from JS media state to fetch-time Python. There are only two ways out, and the artifacts choose neither: (a) the state lives host-side (the Attack 6 seam) and feeds BOTH a JS evaluator and a **second, Python evaluator** — two implementations that must be kept in behavioral lockstep with an equivalence test suite (a new drift surface of exactly the two-matcher kind H1 exists to kill), or (b) fetch all candidate sheets and move the media gate to JS apply-time — changing styles.py's fetch economics, its CSP/tracker/SRI reporting granularity (gates at `:70-78` run pre-fetch), and the meaning of `media-mismatch` in `info["stylesheets"]`. The load-bearing sentence of H3 — one evaluator, three (four) consumers — is unimplementable as written.

Two further verified defects in the consumer set:
1. **The two stubs have different interfaces.** The primary stub `:5354-5355` exposes `addListener/removeListener/addEventListener/removeEventListener`; the fallback at `:9585` — `global.matchMedia = global.matchMedia || function () { return { matches: false, addListener: ..., removeListener: ... } }` — has **no `addEventListener`/`removeEventListener`** (my read of `:9585`). A page calling `mql.addEventListener(cb)` in a context that receives the fallback throws `TypeError` where the primary context would no-op. H3 must unify the MediaQueryList interface, not just `matches`.
2. **Fetch-time gating has different semantics from runtime evaluation.** Real browsers fetch media-mismatched sheets and re-apply on change; styles.py blocks the **fetch** permanently. H3 promises a future viewport-emulation API that mutates `__mediaState` — after which JS `@media` re-evaluates but Python's fetch decision is frozen. That divergence is by-construction, must be disclosed (or the gate re-checked on state mutation), and neither artifact mentions it.

**Severity: MAJOR** (the central claim of H3 is incomplete across a language boundary the artifacts never acknowledge).

---

### Attack 8 — The research's own attribute-case recommendation contradicts the spec sentence it quotes in the same paragraph, and the `i`/`s` flags are missing entirely (MAJOR)

**Claim under attack.** `02-research.md` Counterexample #6: "Spec: attribute *values* are case-sensitive for `data-*`/custom attributes, case-insensitive for a small enumerated set. The unified core must pick (recommend: **sensitive for `data-*`, insensitive elsewhere**, disclosed)."

**The attack.** The recommendation contradicts the spec statement it just paraphrased, in the same paragraph. Per Selectors 4 attribute-selector semantics **[VERIFIED — MDN Attribute selectors, spec table "Selectors Level 4 # attribute-selectors"]**: attribute *values* are **case-sensitive by default** — "If the attribute value is case-sensitive, like `class`, `id`, and `data-*` attributes, the attribute selector value match is case-sensitive. Attributes defined outside of the HTML specification, like `role` and `aria-*` attributes, are also case-sensitive." Case-insensitivity applies ONLY to the HTML-enumerated attribute list (e.g. `type` on `input`) or when the explicit **`i`** flag is used; the **`s`** flag forces sensitivity: "[attr operator value i] causes the value to be compared case-insensitively... [attr operator value s] causes the value to be compared case-sensitively." "Insensitive elsewhere" makes `[title="hello"]` match `title="Hello"` and `[role="Button"]` match `role="button"` — spec-wrong on both counts — and it drags the unified core toward `__matchesSel`'s blanket lowercasing (`:2390-2391`) when `matchSimple`'s case-sensitive compare (`:4291`) is the leg that is *already spec-correct*. The unification direction matters and the research points it the wrong way.

Additionally: H1's attribute operator list (`=, ~=, ^=, $=, *=, |=`) has **no flag support**, and neither artifact mentions the `i`/`s` modifiers at all — a Selectors 4 feature the unified core must either implement or explicitly exclude. Same discipline for **class/ID case-sensitivity**: per HTML/Selectors, class and ID matching is case-sensitive; `matchSimple` already does it right (`:4287-4289`, `indexOf` without lowercasing) while `__matchesSel` lowercases (`:2390-2391`) — the artifacts discuss the attribute-value drift but never name the class/ID drift, so an implementer could "unify" onto the insensitive behavior and regress the query path.

**Severity: MAJOR** (a spec-backwards recommendation sitting in the implementation-guidance slot of the research doc).

---

### Attack 9 — The query-path spec contract is under-enumerated: `:scope`, relative selectors, pseudo-element failure, and two `:has()` parse-time rules are unnamed (MINOR)

**Claim under attack.** `01-proposal.md` H1: "same matcher powers BOTH the cascade and `querySelector`" — the artifacts' query-path semantics are: never-throw (research #13), document order (research #9), early-exit hybrid (H1 math). Nothing else.

**The attack.** These are the semantics **only the query path needs** (the cascade never needs them) — the exact enumeration your brief asks for, and the artifacts miss four of five:
1. **`:scope`** — in `querySelector(All)`, `:scope` refers to the context element (Selectors 4/DOM). The engine has none: a `:scope` token fails `matchSimple`'s regex (`:4281`) and falls to the raw-tag compare (`:4294`, `el.nodeName === tok.toLowerCase()` → false) → `el.querySelectorAll(':scope > div')` returns `[]` **silently today** — a standard framework pattern getting a silent empty. The unification could fix it; neither artifact names it.
2. **Relative selectors with leading combinators** — per DOM, `querySelectorAll("> div")` is a relative selector against `:scope`. The engine's `matchSelector` swallows the leading `>` into `pendingComb` (`:4242-4249`) and then pushes the first compound carrying that combinator — but `seq[0].comb` is never consulted (`:4251-4253` uses only `seq[0].simple`), so `"> div"` silently matches **all** div descendants at any depth — a match-set expansion vs spec (my read of the exact code path).
3. **Pseudo-element selectors are query-invalid** — real DOMs throw `SyntaxError` for `querySelector('.x:before')`; the engine returns `[]` (never-throw contract). Fine as a disclosed deviation — but it must be a *rule* in the unified core ("pseudo-elements are query-invalid, cascade-only constructs"), not an accident of the token classifier, or Attack 5's misclassification leaks into the query path.
4. **`:has()` parse-time guards are half-stated.** The research correctly forbids `:has()` inside `:has()` (citing "§4.1" — section number UNVERIFIED; MDN anchors `:has` to "Selectors Level 4 **#relational**") but misses the second parse-time rule, verified: **"Pseudo-elements are also not valid selectors within `:has()` and pseudo-elements are not valid anchors for `:has()`"** **[VERIFIED — MDN :has]**. Both guards belong at parse time in H4's design. Related: **`:has()`/:`is()`/:`not()` take the specificity of the most specific argument** ("the same way as `:is()` and `:not()`", MDN — verified) — H5's tuple covers `:where()`=0 but never states the max-of-args rule the other three require.

**What the cascade does NOT need and the query path must NOT inherit:** the animation/important overlays, the `__spec_` bookkeeping, and UA-defaults application are cascade-only; conversely `:scope`/relative-selector anchoring must not leak into cascade matching (where `:scope` in a stylesheet means the scoping root — a different concept this engine's non-scoped sheets don't have). The unified core needs an explicit mode flag (`{purpose: "cascade" | "query", anchor: element}`), which neither artifact specifies.

**Severity: MINOR** (each item is small; collectively they ARE the query-path half of the unification contract).

---

## What survives

I tried to break the following and could not:

1. **The implementable ladder's relative order.** `important-author > animation > author-normal (inline) > implicit-UA-defaults` sits at spec rungs 4>5>6>8 of the verified §6.1 list, in the right relative positions, including the subtle "important author beats animation" and "animation beats inline" placements. Attack 1 breaks the *quote*, not the design.
2. **The `!important` inversion bug chain.** `display: none !important` producing computed `"none !important"` that fails every `=== "none"` gate (all seven re-verified in the research; I checked the gates exist via the research trail and the code reads) and dies in `__parsePx` — the strip-at-parse + flag design (H2+H5) is the right layering; my attacks never touched it because it holds.
3. **The tuple-vs-weighted boundary proof.** The 99<100 derivation and the 11-class counterexample re-derive correctly (and the research's own B=10 tie case is the sharpest row — it holds).
4. **The an+b predicate.** The `(i−b) mod a = 0 ∧ (i−b)/a ≥ 0` form with the a=0 branch taken *before* the `% a` (the NaN trap) is correct JS; edge cases (`-n+3`, `2n`, both-zero) check out by brute force.
5. **The matchMedia lie itself.** Both stubs verified at `:5354` and `:9585` returning constant `matches:false` while layout runs at 1280px — H3's invariant (one τ over the V layout actually uses) is the correct honesty frame, and the truth table at 1280×720 is arithmetically right.
6. **The no-Chromium / from-scratch rule.** Hand-written scanner and selector core, parser libraries explicitly rejected, `@import` routed through the existing CSP/mixed-content/tracker/SRI gates (`styles.py:70-78`, my read) with cycle protection — no external browser code anywhere; security posture is preserved, not weakened, by the design.
7. **The research's fixture census core numbers.** I independently re-counted `:after`/`:before`/`-webkit-*`/`nth-child` on `test1.html` and everything except the double-colon notation (Attack 5) is consistent, including `:nth-child` = 0 hits — the research's own tranche-1 correction ("prediction half wrong") survives my re-count.
8. **The never-throw querySelector contract** as a *disclosed* deviation — defensible given the action-surface dependence (`_css_path` machinery), as long as the disclosure lands in caps alongside everything else (Attack 4).

## Scoring inputs

| Dimension | Score | Justification |
|---|---|---|
| Evidence (E) | **8** | Code evidence is exceptional (every file:line I re-checked held within ~2 lines), but the spec layer was memory-based and verifiably wrong twice (ladder quote, §6.1/§6.4), a recommendation is spec-backwards (C6), and the census notation misstates the fixture's syntax — an implementer can trust the code cites more than the spec cites. |
| Feasibility (F) | **7** | The matcher/tokenizer/tranche work is implementable as scoped, but H3's single-evaluator claim does not close the Python/JS boundary (state home unspecified, second evaluator or gate-move undecided), the persona seam is unwired, and the batch-DP depends on a rule cache that does not exist (research's own qualification) — three open architecture decisions before an implementer can start H3. |
| Impact (I) | **9** | 474 dead rules → 0, the matchMedia truth inversion, and the `!important` visibility-inversion fix each unlock multiple downstream site classes (responsive sheets, utility-CSS visibility, hydration guards); this remains the engine's largest correctness multiplier. |
| Novelty/Honesty (N) | **6** | The honesty *intent* is genuine (τ-invariant, `:visited` never-match, dormant listeners, deferred-with-disclosure), but the execution violates the project's own disclosure architecture: zero mention of caps in either artifact, a false "no pointer state" justification with a researcher "confirmed" stamp, an undisclosed three-way hover incoherence, an undisclosed 42-selector drop class, and spec statements that don't survive the primary text — for a topic whose selling point is honesty, that gap is the difference between 8 and 6. |
| Risk-fit (R) | **8** | Regression risk is actively managed (pinned tests enumerated per hypothesis, staged plan, fixture harness), the security gates are preserved, and the new drift risks I found (dual-lane caps, JS/Python evaluator pair, persona seam) are real but revision-fixable; no Chromium/CDP exposure anywhere. |

## Verification trail

Code (all my own reads this session, against `webresearch/engine/minidom.js` 14,691 lines — never read linearly, grep + ≤120-line windows only):

1. `minidom.js:9585` — second `matchMedia` fallback stub verified verbatim; interface is `addListener/removeListener` only (no `addEventListener`/`removeEventListener`) vs the primary stub at `:5354-5355` (all four) — both read directly.
2. `minidom.js:1296-1306` — trusted click dispatch sequence `pointerover → mouseover → pointerenter → mouseenter → pointermove → mousemove` with `__trusted: __HOST_TOKEN`, comment "full W3C cascade in spec order"; `:13931-13934` — second trusted hover dispatch site; `:1285-1286` — element-box-derived coordinates; `:2307-2317` — `__collectStyleRules` walks `childNodes` only (shadow-root styles unreachable; `attachShadow` at `:10373`, `>>>` pierce only in query path at `:4249-4254`).
3. `minidom.js:4208-4300` — `cssSelect` raw `,` split `:4210`; `matchSelector` pendingComb loop `:4242-4249` with `seq[0].comb` unused at `:4251-4253`; `matchSimple` regex `:4281`, case-sensitive class compare `:4287-4289`, case-sensitive attr compare `:4291`, raw-tag fallthrough `:4294` (→ `:scope` returns `[]`).
4. `minidom.js:11925-11948` — `screen` 1920×1080/avail 1040, `devicePixelRatio = 2`, `visualViewport` 1280×720 literal; `:13152-13153` write-once `innerWidth/innerHeight`; `:3995-4028` — R4 `::backdrop` real backing box (`:4011-4015`); `:5700/:5713` — `__WR_DEVICE` consumption.
5. `webresearch/engine/styles.py` — `applies_to_screen:34`, media-mismatch block `:67-68`, gates `:70-78` (mixed-content/tracker/CSP); read in full earlier by the researcher, my reads confirm the cited lines.
6. `webresearch/engine/runtime.py:1032` — `globalThis.__WR_DEVICE = ...` injection; `:141+` `_device_block()` ("Only genuine OS-reported values"); `:1060-1068` — `load_stylesheets(links, url, client, headers)` with no viewport param.
7. `webresearch/shell.py:1282` (caps arm), `:1289-1323` (page_available/page_unavailable incl. canvas `:1289-1293`, caret `:1317-1318`), `:1325` (engine_available incl. workers W1, SW W2), `:1337-1357` (engine_gaps incl. "canvas text glyphs" `:1345-1349`), `:1348-1349` (honest-manifest note).
8. `dosh-browser-core/src/shell.rs:1581` (caps arm), `:1608` (live querySelector probe), `:1713-1720` (engine_gaps — "workers... constructors inert" `:1717`, "service worker execution — simulated, not executed" `:1718` — both contradicting shell.py's engine_available), `:3052` (caps test).
9. `AGENTS.md` — `:69-71` (honest-limitation rule), `:90-92` (no spoofed trusted events; name missing capabilities), `:131-134` (rule 5, silent truncation), `:136-138` (rule 6, represent-not-pretend), `:177` (::backdrop), `:211` (ACD v2 scope), `:220/:257` (W1/W2 "both lanes" status vs Rust caps), `:334` (never drop silently).
10. `testhtml/test1.html` — greps: `::after|::before` = **0**; `:after` ×28, `:before` ×16 (legacy syntax); `::-webkit-scrollbar` ×6 + button ×1 + corner ×3 + thumb ×3; `nth-child` ×0; `first-child` ×2, `last-child` ×3; `@layer` ×0. Sample rule read: `.select__option[data-v-bcd03a67]:after {`.
11. `research/topics/06-persona-coherence/00-brief.md:8` — incoherent-trio statement (screen/DPR/viewport).
12. `01-proposal.md` + `02-research.md` — read in full; `grep caps` over both = 0 hits; all quoted claims above taken from their text.

Spec sources (fetched this session):

13. **CSS Cascading and Inheritance Level 5** — archived W3C TR (`web.archive.org/web/2024id_/https://www.w3.org/TR/css-cascade-5/`): §6.1 "Cascade Sorting Order" full 8-rung origin list quoted in Attack 1; criteria continue Origin → Context (fetch truncated before Element-Attached/Layers — those marked [knowledge]).
14. **CSS Cascading and Inheritance Level 4** — archived W3C TR (`...css-cascade-4/`): same §6.1 numbering and 8-rung list; §6.4 in Level 5 is Cascade Layers (ToC of `drafts.csswg.org/css-cascade-5/`, also fetched).
15. **MDN `prefers-reduced-motion`** — spec table "Media Queries Level 5 # prefers-reduced-motion" + source-order override example (fetched).
16. **MDN Attribute selectors** — Selectors Level 4 `#attribute-selectors`; case-sensitivity defaults (`class`, `id`, `data-*`, `role`, `aria-*` sensitive; HTML-enumerated insensitive) + `i`/`s` flag syntax (fetched, quoted in Attack 8).
17. **MDN `:has`** — Selectors Level 4 `#relational`; nesting prohibition + pseudo-elements-within-`:has()` prohibition + max-of-args specificity (fetched, quoted in Attack 9).
18. **katmh.com/keyframes-important** — independent secondary source quoting the 8-rung cascade order, confirming the animation-between-important-and-normal placement (fetched).
19. UNVERIFIED items, explicitly: Layers-criterion ordering within §6.1 (fetch truncated); Element-Attached-Styles criterion text; legacy single-colon pseudo-element rule's exact spec section; `:has` "§4.1" section number in the research (MDN anchors it to `#relational`); `prefers-color-scheme`/`prefers-contrast` as MQ5 (same chapter as the verified reduced-motion; not individually fetched).
