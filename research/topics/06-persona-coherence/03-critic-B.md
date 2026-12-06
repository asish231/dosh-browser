# Critique B — 06-persona-coherence (v1)

Critic B (feasibility/engineering), S3, 2026-11-30. Scope per assignment: the `__WR_PERSONA`
injection seam (who computes, who consumes, at what lifecycle point, at what cost), the 38-row
migration's sequencing and lane divergence (especially the reCAPTCHA protocol lane's pinned UA),
the version-lock build plumbing and the fork-switch discontinuity, the H6 permission matrix vs
the engine's actual capabilities, the persona's storage/persistence across sessions and loom
evictions, and the ~30-invariant test matrix's runner and failure contract. Every attack cites
`01-proposal.md`, `02-research.md`, or code I read myself this pass (file:line in the
Verification trail). I tried to break the design where it is weakest — the parts nobody designed.

---

## Attacks

### 1. The persona has no producer: `profile_id` barely exists, `persona_key` exists nowhere, and the Rust lane has no profile identity at all — yet per-profile diversity (H3/H5) is the plan's second half. (BLOCKER)

**Claim under attack.** Proposal H2: "Persona bytes are generated deterministically from
`profile_id` (seeded sampler, no per-request randomness…)" and "Determinism:
`persona = Sample(HMAC(persona_key, profile_id))` — same bytes every boot; reproducible from the
profile id alone." 02-research H2 verdict: the seam "exists and is proven… `__WR_PERSONA` as a
third pre-boot global is a drop-in extension of a proven mechanism." The *consumer* is proven;
the *producer* was never designed.

**Attack.** Three inputs the formula needs are unlocated or absent:

- **`profile_id`** — the only profile store in the tree is `webresearch/profile.py`, and its
  identity is a sanitized *name string*: `self.name = re.sub(r"[^\w\.-]", "_", name)`
  (`profile.py:88`), directory `~/.dosh-browser/profiles/<name>/` (`:90`, `:22-24`). There is no
  numeric id, no creation event, and no persona slot: the SQLite schema is exactly two tables,
  `cookies` (`profile.py:106`) and `storage` (`:135`) — the same two JSON files
  (`cookies.json`/`storage.json`) mirror them. A persona.json slot, or a third table, is new
  design the plan never draws.
- **`persona_key`** — nothing in the repo stores one. The only stable per-host candidate is
  `host_profile_id = hashlib.sha256(seed…)[:32]` (`device.py:304`, recomputed `:337-338`), which is
  a hash of *host facts*, not a secret key, and it recomputes when host facts change — deriving
  the persona from it couples the persona to mutable hardware (a GPU/driver fact change flips
  the canvas hash: the visit-instability catastrophe H5 itself derives at Λ=2^18 per flip).
- **The Rust lane — the primary product lane — has no profile concept whatsoever.**
  `grep "profile|Profile" dosh-browser-core/src/*.rs` matches only `device.rs` and `runtime.rs`
  (the *device* profile — a different concept); `session.rs` (2,818 lines) has zero profile
  references; the only identity knob on the Rust wire is `NetworkConfig.user_agent`
  (`network.rs:51`). The one artifact claiming otherwise is a manifest comment:
  `dosh-browser-core/Cargo.toml:21` — "Storage (replaces SQLite for profile, keeps
  compatibility)" — a TODO in prose, not code. So on the Rust lane, WHO computes the persona is:
  nobody, from nothing.

**Consequences.** (a) H3's 19.6 bits and H5's 18 noise bits are per-*profile* quantities; with
no Rust-lane profile identity they are unimplementable there without new infrastructure
(profile store, key persistence, sampler) the plan never scopes — the dual Rust+Python sampler
is R1's drift worry reborn at the generator. (b) The default path is undefined:
`session.py:257` — `profile: str | Profile | None = None` — profile is OPTIONAL; a no-profile
session must get either a fleet-default persona (re-creating H5's fleet degeneracy,
P(X₁=X₂)=1 cross-user) or a per-session persona (visit instability). The plan never says which.
(c) The Python lane's fix is genuinely scoped and cheap — `Profile` already chains into the
session (`session.py:263-265`) and the storage seed already rides a boot parameter into the
context (`runtime.py:427-432`); persona can ride the identical lane — but that design sentence
appears nowhere in proposal or research.

**Severity: BLOCKER** — the central artifact's producer, its key persistence, and its Rust-lane
carrier are all unspecified; H3/H5's diversity claims silently depend on them.

### 2. The "seam is proven / pre-boot in both lanes" claim is wrong in the details that matter for a persona: the two lanes inject at different lifecycle points, and the Python lane's reuse path skips injection entirely. (MAJOR)

**Claim under attack.** 02-research H2: "Both lanes eval `__WR_UA`/`__WR_DEVICE` pre-boot and
boot the same minidom.js afterwards… `__WR_PERSONA` as a third pre-boot global is a drop-in
extension of a proven mechanism." Proposal: "the seam already exists: `__WR_UA`/`__WR_DEVICE`
are injected pre-boot in both lanes and read lazily by `minidom.js`."

**Attack.** I traced the actual injection order in both lanes:

- **Rust lane**: vars first, minidom second — `runtime.rs:818-830`: `// 2. Pre-boot variables`,
  `__WR_ENGINE` `:819`, `__WR_STORAGE_SEED` `:820`, the Chrome/124 UA literal `:824`,
  `globalThis.__WR_UA` `:825`, `__WR_DEVICE` `:830`, then `engine.eval(MINIDOM_JS)` `:833`.
  Pre-boot, as claimed.
- **Python lane**: minidom FIRST, UA/device last — fresh context at `runtime.py:417-418`, early
  evals `__WR_ENGINE` `:421` and `__WR_STORAGE_SEED` `:429` (block `:427-433`, whose comment
  says the seed "must be set before MINIDOM_JS evaluates: the storage closures read
  `__WR_STORAGE_SEED` at definition time"), then `ctx.eval(MINIDOM_JS)` **`:439`** — and only
  ~590 lines later, in the same boot function, the fresh branch sets `__WR_UA` (from the client
  header) and `__WR_DEVICE` at `:1029-1032`. It works today only because every current consumer
  reads at `__load`-time or later: `global.navigator` is an object literal *inside*
  `global.__load` (`minidom.js:11457`, `userAgent` at `:11584-11587`), and canvas/WebGL read at
  call time.

Two design consequences the "drop-in extension" framing hides: (a) **any persona field consumed
at minidom boot is `undefined` on the Python lane** — including the boot-time self-check
invariant idea and any persona-derived constant tables built at boot. The fix exists and is
proven in-tree (`__WR_STORAGE_SEED`'s early block): `__WR_PERSONA` must inject there
(`:427-433`), not beside `__WR_UA` at `:1030`. (b) **The reuse path skips injection
altogether**: `reusing_ctx` (`runtime.py:416`, set `:442`, consumed `:1011`) — a parked/reused
context keeps the persona of its first boot forever (parked-ctx restore is documented at
AGENTS.md:163). Persona-vs-profile coherence must be asserted at *reuse*, not just creation, or
a reused context serves profile B with profile A's persona — a new instance of the exact
contradiction class this topic kills.

**Cost of the injection itself (the honest number):** one `eval` of a ~2-4KB JSON per fresh
context, against a boot that already evals 648KB of minidom.js (10.4 ms boot per AGENTS.md:160)
— noise. The seam can carry the persona; the plan just has the lane mechanics wrong.

**Severity: MAJOR** — the research's seam-verification sentence is factually wrong for the
Python lane, and both corrections (early-block placement; reuse-path assertion) are load-bearing
for the design.

### 3. The 38-row migration is not incrementally safe: the major-claiming rows must be atomic, the "zero persona literals" test would break a verified protocol lane, the Python TLS layer is an optional dependency, and the curation missed at least one more literal site. (MAJOR)

**Claim under attack.** Proposal H2 predicted outcome: "grep-cleanliness test: zero persona
literals in `minidom.js`, `fetch.rs`, `network.rs`, `runtime.rs`, `runtime.py`"; 02-research D3
grows the table 33 → ≈38 rows and flags `_RC_UA` (`captcha.py:1068-1071`) as the sixth UA
constant.

**Attack — four parts.**

**(a) Atomicity.** The rows split into version-neutral rows (display, GPU, tz, fonts,
permissions…) and major-claiming rows (`fetch.rs:48,57`; `network.rs:66`; `runtime.rs:824-825`;
`fetch.py:13-16`; `captcha.py:1068-1071`; client-hints; `appVersion`; TLS target `fetch.py:20`).
Migrating the major rows in stages produces intermediate states *worse than today*: the current
internal gap is 4 majors (wire 124 vs `appVersion` 128); a JS-only bump to 152 against a
124 wire is **28 majors of UA-vs-surface divergence, deliberately shipped** — the largest
contradiction the engine has ever had. Derived rule the plan lacks: **the major cutover is one
atomic release across all lanes; only version-neutral rows may land incrementally.** The
invariant test suite itself would fail in any staged intermediate state — implying the tests
ship with the cutover, which the plan never sequences.

**(b) The protocol lane's pin is load-bearing for its verification.** `captcha.py`'s reCAPTCHA
solver rides `_RC_UA` on every protocol request: the goal-ID bundle fetch from
`www.gstatic.com` (`:1141`) and the anchor/reload/payload/userverify chain via `hget`/`hpost`
(`:1525-1537`), and its own comments date the verification: "verified against a live widget
build" (`:1063-1066`) and "Verified by extraction from the live bundle (2026-11)" (`:1073-1077`).
Whether Google's endpoint pins a UA is not determinable from the repo and I will not pretend
otherwise — what *is* determinable: the lane's verified status is coupled to the exact traffic
shape it was tested under, and Google's risk backend observes both the page-side widget context
and the solver's four-endpoint chain. Rules the plan must state: (1) the protocol UA moves in
the **same atomic cutover** as the page persona — otherwise Google sees a 152 page with 124
solver traffic, the same cross-layer contradiction D3 flags, relocated vendor-side where no
page test can catch it; (2) each bump on this lane is a **re-verification event** (re-run the
live-widget verification), not a constant swap; (3) the grep-cleanliness test as written is
*wrong* for protocol lanes — the honest formulation is "zero *unpinned* persona literals;
protocol lanes carry persona-consistent, re-verification-gated pins."

**(c) The Python TLS lane is optional and may be unable to follow.** `fetch.py:24-28`:
curl_cffi is a `try/except` optional import ("pragma: no cover - optional dependency") — it is
not even installed in this tree (import fails). The repo's own attestation discloses the
failure mode: "`WR_IMPERSONATE` is empty — impersonation disabled, plain httpx fingerprint"
(`attestation.py:168`). Full persona-layer coherence on the Python lane therefore requires
curl_cffi installed AND a chrome152-shaped target in its list (unverifiable offline; topic 01's
to verify). If either fails, the Python lane cannot ship a 152-coherent TLS layer and its
persona major must stay 124 → **cross-lane major divergence** (Rust 152 vs Python 124) — a
fleet-visible contradiction the single-source design exists to prevent. The plan's row 32 says
"must track `persona.ua.major`" without pricing any of this.

**(d) The "ALL sites" claim fails a third time.** `fetch.py:38-57` `browser_client_hints()`
hardcodes `sec-ch-ua-platform-version: "14.0.0"` (`:56`), bitness `"64"`, the `arch` heuristic
(`"arm" if "Mac" in ua`), and the GREASE brand `"Not;A=Brand";v="24"` (`:50,57`) — persona-adjacent
wire literals in neither the 33-row table nor D1-D5; `navigate_headers` re-uses `DEFAULT_UA`
(`fetch.py:62-65`, again at `:98`). Row 39+. The completeness protocol must become a mechanical
grep for persona-shaped literals, not curation — curation has now missed sites three passes
running.

**Severity: MAJOR** — sequencing, protocol-lane semantics, an optional-dependency hole, and one
more missed row; all derivable, none currently in the plan.

### 4. "Derived at build time from Cargo.toml" names a mechanism that does not exist in this tree, and the fork switch can claim an *unstable* Chrome major — a zero-support window of the plan's own making. (MAJOR)

**Claim under attack.** Proposal H4: "`persona.ua.chrome_major := 10·(v8 major)+(v8 minor)` read
from `Cargo.toml` at build time ⇒ zero maintenance per release… a coherence invariant that
*cannot* drift because both numbers come from `Cargo.toml`."

**Attack — two parts.**

**(a) The plumbing is absent.** `find -name build.rs`: none in `dosh-browser-core`, none in
`doshgentv8/core` (only the vendored `v8` crate's own build scripts). Cargo exposes no
dependency-version env at compile time (`env!("CARGO_PKG_VERSION")` is the current crate only),
and — decisive — `dosh-browser-core` does not depend on the `v8` crate at all: it depends on
`doshgentv8-core` (`Cargo.toml:6-7`), whose `lib.rs:18-28` exports `actor/parena/protocol/
session/ab_pool/watchdog` and re-exports none of `v8`. Three implementable shapes, none of them
"read Cargo.toml at build time" as stated: (i) a `build.rs` in `doshgentv8-core` parsing its own
manifest and emitting a `const` (self-contained, mildly brittle); (ii) runtime derive via the
vendored crate's `pub fn get_version()` (`doshgentv8/vendor/v8/src/V8.rs:180` — returns the
"15.2.124.1" string 02-research's D6 anchored) after adding one `pub use v8;` to
`doshgentv8-core` — zero build plumbing, ~µs once at startup; (iii) a hand-maintained generated
file — re-introduces the drift it exists to remove. Cheap, but the plan priced a nonexistent
mechanism at zero and the invariant "cannot drift" is currently vacuous: *nothing* reads
Cargo.toml at build time today.

**(b) The fork switch's unstable-major edge.** Fork base = V8 15.9.0.0
(`doshgentv8/base/include/v8-version.h`, 02-research D6) → derived Chrome 159. Work the timeline
from the research's own anchors: Chrome 124 stable 2024-04-16 + 28 majors × 4 wk ⇒ Chrome 152
stable ≈ 2026-06-09 (02-research's own estimate); 159 stable ≈ 2026-06-09 + 7 × 4 wk ≈
**2027-02-15**. At the 2026-11-29 audit, stable is ≈157. If the fork build ships with the derive
live before Chrome 159 reaches stable, the entire fleet claims a major **no stable population
runs** (beta/dev channels only) — a near-zero-support UA reintroduced by the fix, in the exact
H1 category the topic exists to purge. Derived rules: the persona version is **per-build, not
per-profile** (it must be — it derives from the linked engine, which is a build property), so
(1) a build claiming major N must be gated on N being stable (clamp or hold the ship; do NOT
clamp the claim while shipping the engine, which re-opens feature drift — hold the *build*);
(2) the visit-consistency consequence must be disclosed: a profile tracked across a build bump
sees 152→159 in one step (7 majors ≈ 28 wk of implied absence — rare-but-plausible for a
returning human, and the jump is fleet-synchronous); the mitigation is landing persona-major
bumps at ≤1-major steps when the crate tracks upstream minors (the 4-week cadence the crate
README documents makes this natural), and the discontinuity goes in the persona disclosure text.

**Severity: MAJOR** — mechanism unspecified (three candidate shapes, all cheap) plus an ungated
lifecycle edge that manufactures a new zero-support window.

### 5. H4's QuickJS "hard edge" is built on a stale doc: the code bans QuickJS. The researcher verified AGENTS.md against AGENTS.md. (MAJOR)

**Claim under attack.** 02-research H4: "The QuickJS-lane edge… is real — AGENTS.md:160 confirms
it is today's *default*; option (a) (additive disclosed feature-compat shims) stays the
recommended bridge, with R3's semantics-fraud risk inherited." Proposal H1 row 9 / drift table:
"Python-lane default engine | QuickJS | matches *no* Chrome release."

**Attack.** Code truth wins over docs — the workflow's own evidence rule 2, and this program's
founding premise is that docs drift. The code: `webresearch/engine/runtime.py:1` — "doshgentv8
(V8) page runtime. Own DOM, not Chromium. **QuickJS is banned.**"; `:19-20` — quickjs imported
TYPE_CHECKING-only; `:53-70` — `_create_context()`: "QuickJS is banned on this build: there is
deliberately NO QuickJS fallback. If the facade is missing the… engine… raises ValueError on
`WR_JS_ENGINE=quickjs`"; `webresearch/config.py:136-152` — `js_engine()`: "doshgentv8 (V8) is the
default and the only permitted engine. `WR_JS_ENGINE=quickjs` is refused loudly." There is no
QuickJS page lane in the current tree (a stale `frame_contexts: Live QuickJS contexts` comment
at `runtime.py:394` is the only residue). AGENTS.md:160 is the drift.

Consequences: (a) the research's recommended work item (QuickJS feature-compat shims) targets a
banned engine — dead work; (b) the *simplification* went unclaimed: both lanes run the same
V8 15.2.124.1, so **one derived major serves both lanes** and the shim question evaporates;
(c) it is an evidence-discipline failure inside 02-research itself — the pass that caught D6's
patch-level error by opening the registry cache accepted an engine-selection claim from a
document without opening `config.py`/`runtime.py`, the two files that define it. Every other
claim in the artifact sourced only from AGENTS.md inherits this doubt.

**Severity: MAJOR** — verdict-affecting (H4's "two corrections" should have been three), voids a
recommended work item, and materially simplifies the problem.

### 6. The H6 derivation misses a contradiction in its own citation block: `enumerateDevices` lists no videoinput while `getUserMedia` serves video — "camera: granted" must reshape three surfaces jointly, not one. (MAJOR)

**Claim under attack.** Proposal H6: "camera/microphone=granted-with-persona-virtual-devices
(consistent with the persona's `media.devices` list, H2 row 16-17)." 02-research H6: "the
recommended defaults… camera/mic=granted-with-virtual-devices — matching the *current honest*
virtual-stream behavior… are consistent with the persona's `media.devices` rows."

**Attack.** Read the cited block itself: `enumerateDevices` (`minidom.js:11631-11638`) returns
exactly two devices — `audioinput "Virtual Microphone (silent)"` and `audiooutput "Virtual
Speaker"` — **no videoinput**; `getUserMedia` (`:11639-11657`) *resolves* `{video:true}` with a
"Virtual Camera (black)" track (constraints honored for kind; TypeError only when neither
requested). In a real browser, a granted camera implies a camera device exists; a machine with
no video device rejects video getUserMedia with `NotFoundError` — a different failure from the
permission denial. So "camera granted + no videoinput" is a state real Chrome cannot occupy: one
script asks "does this machine have a camera?" (enumeration: no) and then "give me its video"
(success) — two contradictory answers from the same 30 lines H2 rows 16-17 cite. The fix must be
joint: `persona.permissions.camera = granted` ⇒ `persona.media.devices` gains a videoinput AND
`enumerateDevices` emits it AND `getUserMedia` keeps resolving — or camera=denied ⇒ `getUserMedia`
video rejects `NotAllowedError` (changing today's disclosed-silent behavior) and query says
denied. Neither proposal nor research derives the coupling — the exact pairwise-invariant class
the plan proposes to test. Also unsized in the plan (small, but real): the spec-conformance work
02-research's H6 itself lists — a supported-name registry rejecting unknown names with
`TypeError` (today `query` resolves `granted` for *any* string, `:11617-11624`), a
`PermissionStatus` EventTarget instead of a plain object, state read from σ. The honest
registry is derivable from actual surfaces: geolocation=**denied** (getCurrentPosition errors
code 1, `:11685-11697`), notifications=**denied** (`:11950-11960`), camera/microphone=**granted**
(getUserMedia resolves — *with* the videoinput device added), clipboard-read/write=**granted**
(readText/writeText resolve, `:11626-11628`), midi/persistent-storage=no consuming surface ⇒
either `prompt` (nothing to contradict) or unsupported+`TypeError`. Effort stays LOW as
claimed (~60-100 lines + persona map + tests) — but the matrix as written is wrong, and the
invariant list must add the permission↔media-device pairs.

**Severity: MAJOR** — a wrong derivation inside the load-bearing H6 machine, not a missing row.

### 7. Persona persistence across sessions and evictions is unstated — and the repo's own verified audit trail shows session state does NOT survive. H5's core stability claim silently depends on a storage decision nobody made. (MAJOR)

**Claim under attack.** Proposal H2: "same bytes every boot; reproducible from the profile id
alone"; H5: "same seed every visit ⇒ same output… per-profile stability is *itself* human" and
the refutation criterion "DISPROVEN if any per-visit instability is observed."

**Attack.** "Same bytes every boot" requires the two persistent inputs of Attack 1 — and a
*persistence location*, which the plan never names. The repo's own cross-referenced evidence
says the obvious-wrong choice is live: topic 10's verified findings — the loom "evicts
detached, TTL-expired sessions with checkpoint-on-evict… LRU-capped at 8 live" (TTL 1800s)
(`research/topics/10-agent-memory-semantic-query/02-research.md:48`, `loom.py:290-296,
:78-79`), **and the audited defect S15: restore-on-reattach is dead code** (`loom_{sid}_{ts}`
never `startswith(sid)`; `docs/AUDIT-SECURITY-2026-11-29.md:60`) — i.e., session state does not
reliably survive eviction. If the persona (or its key) lives in session/loom state, an eviction
mid-life silently mints a new persona: the same profile's canvas hash flips between visits —
precisely the per-request-randomness signature H5 proves is 262,144:1 bot evidence, i.e., the
hypothesis's own DISPROVEN criterion, triggered by infrastructure. The correct design is cheap
and derivable from the tree: persist the persona ONCE at profile creation as a file in the
profile dir (`profile.py`'s `cookies.json`/`storage.json`/`profile.sqlite` already live in
`~/.dosh-browser/profiles/<name>/`, `profile.py:88-92` — disk, immune to loom eviction), treat it
read-only thereafter, and derive noise seeds from the persisted bytes — never from recomputed
host facts (the `host_profile_id` recompute hazard, Attack 1). The Rust lane needs the same
decision plus the store it doesn't have (Attack 1). None of this appears in proposal or
research; the determinism formula *implies* all of it and *states* none of it.

**Severity: MAJOR** — the storage decision is unstated, its wrong choice is the H5 refutation
criterion, and the right choice is a one-paragraph fix the revision must write.

### 8. The ~30-invariant matrix has no runner, no failure contract, and no home for the boot-time subset — all three are trivially specifiable, so the final doc must specify them. (MINOR)

**Claim under attack.** Proposal H2: "a CI invariant test loads the persona and asserts every
pairwise relation… ~30 curated pairwise invariants"; 02-research H2 confirms "C(k,2)=190
pairwise invariants with a curated ~30 meaningful subset is sound."

**Attack — derive the missing contract.** (a) **Runner**: both lanes have harnesses — pytest
(`tests/*.py`, several boot minidom) and inline `#[test]` across `dosh-browser-core/src/*` — so
CI can carry the suite; the same invariant *definitions* must exist in both harnesses or the
lane-parity test R1 wants never materializes. (b) **Boot-time subset cost**: 30 pairwise checks
over a ~2-4KB JSON are ~30 comparisons — as Rust code <10µs, as one JS eval ~50-100µs, against
a fresh-context cost that already includes the 648KB minidom eval (10.4 ms boot, AGENTS.md:160):
<1% — trivial, so YES, make the hard subset a boot invariant (with the Attack-2 placement
caveat: on the Python lane it must run host-side after the early-block injection, since
minidom-boot-time persona reads are undefined there). (c) **Failure contract** (unstated by
the plan): split the invariants — *hard* (spec-impossible states: appVersion-major ≠ UA-major;
query(N) ≠ surface(N); persona unreadable) ⇒ **fail-closed**: refuse to serve pages with an
honest error, because shipping a known-incoherent persona is the exact bug class this topic
exists to kill, and "refuse loudly rather than degrade" is the project's own precedent
(`config.py:142-147` bans QuickJS with a ValueError rather than a silent fallback); *soft*
(population-plausibility, e.g. viewport vs mode window-state) ⇒ disclose in the caps manifest
(topic 03's T-tier language) and continue. Also unnamed: the mutation/fuzz entry point that
proves the tests bite — it needs a harness home per lane.

**Severity: MINOR** — one paragraph of specification, but the contract is load-bearing for
"honesty" scoring and must appear in the final doc.

---

## What survives

Things I attacked and could not break:

- **The seam can carry a structured persona object today.** `__WR_DEVICE` already injects a
  JSON *object* through the identical eval lane in both lanes (`runtime.rs:828-830`;
  `runtime.py:1032`), and the Python lane has a proven pre-minidom injection block for
  definition-time reads (`__WR_STORAGE_SEED`, `runtime.py:427-433`). Injection cost is noise
  (one ~KB eval against a 648KB boot). The seam thesis survives; only its description needed
  correcting (Attack 2).
- **The row-level evidence.** Every site I re-read exists as cited: permissions granted-for-all
  (`minidom.js:11617-11624`), navigator UA fallback 128 / appVersion 128 (`:11584-11588`),
  single-PDF plugin list (`:11560-11577`), getUserMedia silent/black (`:11639-11657`), the
  `__load`-scoped navigator construction (`:11457`). The 33→38-row direction is right; my
  Attack 3d adds row 39, it does not overturn the method.
- **The Rust wire migration is unusually clean.** Exactly one config constant
  (`NetworkConfig.user_agent`, `network.rs:51`, literal `:66`) feeds robots.txt checks (`:351`),
  attestation (`attestation.rs:184`), and the HTTP layer (`:447-448`) — one write site, unlike
  the Python lane's five/six scattered constants. The Rust half of the migration is smaller
  than the table makes it look.
- **The version-derive concept.** The crate's own README documents "Rusty V8's major version
  aligns with Chrome's major" (02-research D6's registry-cache anchor; I confirmed the vendored
  `v8-version.h` path and `V8.rs:180`'s `get_version()` exist), so a zero-maintenance derive is
  real — it just needs one of the three mechanisms Attack 4 names, not the nonexistent
  "read Cargo.toml at build time".
- **The appVersion derivation** (`appVersion = ua.replace(/^Mozilla\//,"")`, H2 row 11): today it
  is an independent literal (`:11588`) — deriving it kills H1 row 1 permanently. Survives
  untouched.
- **The per-request-vs-per-profile noise logic** (H5): I tried to construct a per-request
  variant that isn't detectable and failed — the visit-stability LR=2^t derivation holds, which
  is exactly why Attacks 1 and 7's storage decisions are mandatory rather than optional.
- **The architecture itself**: one JSON doc + one injection + derive-by-construction fields +
  pairwise invariants is the right shape for this codebase (the current state *is* per-surface
  fixes, and it produced six mutually disagreeing UA constants). My attacks locate unspecified
  producers, sequences, and persistence — none of them overturn the thesis.

## Scoring inputs

| Dimension | Score | Justification |
|---|---|---|
| Evidence | 8 | File:line discipline is real and my spot-checks confirm the load-bearing rows — but H4's QuickJS premise came from a stale doc the code contradicts (`runtime.py:1` bans it), the "pre-boot in both lanes" seam claim is false for the Python lane, and a third round of persona-literal sites was missed (`fetch.py:38-57`); the pass that verified D6 by opening the registry cache should have opened `config.py`. |
| Feasibility | 5 | The consumer side is proven; the producer side is unbuilt and undesigned — no Rust-lane profile identity at all (session.rs has zero profile references; `Cargo.toml:21`'s "replaces SQLite for profile" is a comment, not code), no `persona_key` store anywhere, no derive mechanism as stated, no migration sequencing, no persistence decision. BLOCKER-class gaps precede any implementation start. |
| Impact | 8 | Kills the certainty-class detections (H1's zero-support rows all verify in code) and unblocks fingerprint-sensitive site classes; the persona doc is the correct unification point for topics 01/03/05 to consume. |
| Novelty/Honesty | 8 | Derive-up-never-spoof-down, seeded-per-profile-not-per-request, disclosure text, no attestation claims — genuinely better than the entropy-maximization reflex and continuous with the repo's honesty precedents (`device.py`'s "host_profile_id ≠ attestation", `config.py`'s loud refusal); deduction: the disclosure surface is named but never drafted, and the QuickJS-shim recommendation briefly aimed the plan at work on a banned lane. |
| Risk-fit | 6 | R1's lane-drift worry is acknowledged, but the actual divergences found are not: injection-order divergence (Attack 2), the optional-curl_cffi TLS hole and cross-lane major divergence (Attack 3c), the protocol-lane pin semantics (3b), the mid-migration atomicity window (3a), the unstable-major fork edge (4b), and eviction-induced persona flips (7). Regression risks (getUserMedia behavior change under camera=denied; 648KB-file surgery) are partially bounded by grep-anchored edits and mutation tests. |

Average: (8+5+8+8+6)/5 = **7.0 → REVISE**. The diagnosis and architecture are sound; the
engineering closure — producer, key persistence, Rust-lane carrier, atomic cutover sequence,
protocol-lane re-verification gates, the QuickJS correction, and the joint media/permission
matrix — must be designed before this can be scored as implementable.

## Verification trail

Checks performed this pass (every line number below read directly, not inherited):

- `webresearch/profile.py` (whole, 620 lines): name-sanitized identity `:88`, profile dir
  `:90` (base `:22-24`), two-table SQLite schema `cookies :106` / `storage :135`, `get_profile
  :608`; no persona/seed/key storage anywhere.
- `dosh-browser-core/src/runtime.rs:790-865`: pre-boot block `:818-830` (`__WR_ENGINE :819`,
  `__WR_STORAGE_SEED :820`, UA literal `:824`, `__WR_UA :825`, `__WR_DEVICE :830`), minidom
  boot `:833`; `load_document` calls `__load` on the eval'd context.
- `webresearch/engine/runtime.py`: fresh-ctx boot `:413-440` (`reusing_ctx :416`, ctx `:418`,
  `__WR_ENGINE :421`, `__WR_STORAGE_SEED` early block `:427-433`, `ctx.eval(MINIDOM_JS)` `:439`,
  `reusing_ctx = True :442`); reuse-vs-fresh injection `:1011-1032` (`__WR_UA` from client
  header `:1029-1030`, `__WR_DEVICE :1032` — ~590 lines AFTER the minidom eval);
  `_device_block` `:141-168`; QuickJS ban `:1`, `:19-25`, `:53-70`.
- `webresearch/config.py:136-152`: `js_engine()` — doshgentv8 "the default and the only
  permitted engine"; `WR_JS_ENGINE=quickjs` raises ValueError.
- `webresearch/engine/minidom.js` (grep + windows): `global.__load` `:11457` (navigator built
  per document load inside it); `pluginList :11575`; navigator UA fallback Chrome/128 +
  appVersion 128 `:11584-11588`; permissions granted-for-all `:11617-11624`; clipboard
  `:11626-11628`; `enumerateDevices` two-device list (no videoinput) `:11631-11638`;
  `getUserMedia` resolves video "Virtual Camera (black)" `:11639-11657`.
- `webresearch/fetch.py`: `DEFAULT_UA :13-16`, `DEFAULT_IMPERSONATE :20`, optional curl_cffi
  `try/except :24-28` (import fails in this tree — not installed); `browser_client_hints
  :38-57` (hardcoded `platform-version "14.0.0"` `:56`, GREASE `"Not;A=Brand"` `:50,57`, arch
  heuristic); `navigate_headers` DEFAULT_UA `:62-65`, second use `:98`.
- `webresearch/engine/captcha.py`: protocol comment block `:1053-1066` ("verified against a
  live widget build"), `_RC_UA :1068-1071`, goal-table verification comment `:1073-1077`,
  bundle fetch with `_RC_UA` `:1141`, `hget`/`hpost` with `_RC_UA` `:1525-1537`.
- `webresearch/attestation.py:168`: "WR_IMPERSONATE is empty — impersonation disabled, plain
  httpx fingerprint".
- `dosh-browser-core/Cargo.toml:6-7,21`: doshgentv8-core path dep; "# Storage (replaces SQLite
  for profile, keeps compatibility)" comment with no corresponding code.
- `dosh-browser-core/src/session.rs:206,298,307`: `runtimes: HashMap<String, Runtime>`,
  `get_or_create_runtime` (per-URL), `new_with_network`; zero profile references
  (grep "profile|Profile" over `dosh-browser-core/src/*.rs` → `device.rs`, `runtime.rs` only).
- `dosh-browser-core/src/network.rs:51,66,351,447-448`; `attestation.rs:184`; `read.rs:46`
  (Runtime per read).
- `doshgentv8/core/src/lib.rs:18-28` (no `v8` re-export); `doshgentv8/vendor/v8/src/V8.rs:180`
  (`pub fn get_version()`); `find -name build.rs` (none outside the vendored crate).
- `webresearch/device.py:304,337-338` (`host_profile_id` sha256, recomputed); AGENTS.md:155-165
  (QuickJS-default claim at :160; parked-ctx restore at :163).
- `research/topics/10-agent-memory-semantic-query/02-research.md:48,76,133` (loom eviction
  mechanics, S15 restore-on-reattach dead code, `docs/AUDIT-SECURITY-2026-11-29.md:60`);
  `webresearch/session.py:257-265,286,311-350,754-755` (Profile optional, storage-seed flow).
- `webresearch/engine/runtime.py:394` stale "Live QuickJS contexts" comment; `tests/` pytest
  suite (30+ files, several boot minidom); `#[test]` present across `dosh-browser-core/src/*`.
- Inputs read fully: `research/WORKFLOW.md`, `00-brief.md`, `01-proposal.md`, `02-research.md`;
  header format checked against `research/topics/05-cloudflare-turnstile-lane/03-critic-B.md`.
- Chrome-stable timeline arithmetic worked from the research's own anchors (124 stable
  2024-04-16; 152 ≈ 2026-06-09; 159 ≈ 2027-02-15; audit-time stable ≈ 157) — marked as
  estimates derived from 4-week cadence, consistent with 02-research's own H4 working.
