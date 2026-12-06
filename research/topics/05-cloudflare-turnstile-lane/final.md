# Cloudflare Turnstile Lane — Final Design (topic 05, ACCEPTED round 3, score 8.40)

**Status:** ACCEPT (avg 8.40 ≥ 8.0; progression 7.13 → 7.73 → 8.40 across the three rounds). This is
the implementable design document assembled from the full artifact chain (01→10); an implementer
needs no intermediate artifact. Honesty rules throughout: no fake success, no spoofed trusted
events, no Chromium/CDP, untrusted remote content never fetched or executed. All experiments
(M0 replay, corpus, θ sweep, first mint) run AFTER this accept, under the pre-registrations below.

## 1. Lane architecture

Two lanes, one contract; the Rust core is authoritative, the Python `webresearch` lane mirrors.

- **Transport-only lane (M1):** fetch through the *owned* transports only — Python `curl_cffi`
  chrome124 + `WR_PROXIES`; Rust `reqwest-rustls` today, wreq-parity post-topic-01. Every request
  ledger-sealed (`runtime.py:956-961`) with per-origin full-body artifact capture (allowlist
  `/cdn-cgi/challenge-platform/` or a hash-keyed store — NOT a global sealed-cap raise:
  628,503 B → base64 ≈ 838 KB/record × 100-300 records/nav is the heap-pressure class the ledger
  caps exist to prevent). Probe egress IPs recorded and excluded (with ASN slice) from all cells.
- **Engine lane (M2+):** the genuine Cloudflare orchestrate JS runs in doshgentv8 (V8-only,
  QuickJS banned). No headless browser, no CDP, no spoofed input events. The bootstrap injects
  via `createElement`+`appendChild`; both lanes eval-and-clear injected scripts
  (`runtime.py:191-258`; `runtime.rs:1027-1055`) — the injected-element `load`/`error` events are
  M2 work (today the `a.onload` URL-restore registration never fires — a probe-able divergence).
- **Observation harness (H1-v2):** every response classifies into a typed state machine —
  **3xx chains are edges; states assign at the terminal response** (the observed 302→403 edge
  taught this). Unknown `cf-mitigated`/`cType` values → new states (telemetry, never force-fit;
  the unknown-value census is a deliverable). The `cf-mitigated` header classifier wires at
  `session.rs:650` / `read.py:224-235` with both `detect_wall(html, url, headers)` signature
  changes. Observed-vs-inferred labeling on every state; today 1 of 5 states is observed.
- **Execution-disabled floor:** `attestation.rs:85-92`'s `solvable=false` is today's honest
  floor; nothing graduates to "attempted" until its milestone's exit condition is met.

## 2. The honest verdict contract (six states)

Every classified challenge page emits exactly one of:

```
clean | ok | needs_human | needs_new_ip | no_document | stale_clearance
```

plus a mandatory `vault_status: absent | valid | stale:<reason>` on every verdict (absent is the
honest value until M4.5 lands AND the first genuine clear occurs; `valid`/`stale` graduate only
after both).

**The `ok` predicate** (the `ingested_unverified` precedent, `attestation.rs:539/:602`: ingestion
is NOT verification; never echo the secret) — every conjunct ledger-observable, each with a derived
failure mode:
1. **Context pinning:** the verification re-GET runs through the same egress IP, same transport
   build (JA4), same jar that minted the clearance (spec §5.1 binds the HMAC over ts‖ClientIP‖JA4);
   a context mismatch reports `stale_clearance`, never "clearance invalid".
2. **Terminal 2xx:** follow 3xx chains; only a terminal 2xx counts.
3. **No challenge DOM markers:** `cf-turnstile`/`challenges.cloudflare.com`/`_cf_chl_opt`
   (`captcha.rs:91-96`), "just a moment…" (`attestation.rs:85-92`), + content-shape check.
4. **`cf-mitigated` absent or value ∈ observed set:** unknown value ⇒ NOT ok → new-state path.
5. **Cache-bypass evidence:** the verification GET must not be served from cache.
6. **`cf_clearance` presence is telemetry, not a conjunct:** the only observed challenge class
   completed with `__cf_bm`+`__cflb` and no `cf_clearance`; a verified clear without the cookie
   reports `ok` with `clearance_cookie: absent`.

**`needs_new_ip` discipline:** rotation is what kills a warmed cookie; each forced rotation burns
a warmed identity. `stale_clearance` (with its vault-key mismatch reason) is the required verdict
for every stale case — never `needs_new_ip`. `needs_human` is emitted only on confirmed widget
markers, with the checkpoint id for the sidecar handoff.

## 3. The clearance vault (milestone M4.5)

**Substrate:** its own `clearance_vault` table in each lane's existing SQLite session store —
Rust: the store module in `shell.rs` (`CREATE TABLE IF NOT EXISTS` block at :144-164;
`save_checkpoint` at :361; the checkpoint path already persists the live cookie jar to SQLite,
:1148-1156); Python: `profile_dir/profile.sqlite` (`profile.py:93`, `_init_sqlite` at :100). The
vault is NOT a projection of topic 04's cookie records, NOT the attestation name list
(`CLEARANCE_COOKIE_NAMES`, `attestation.rs:34-41` — read-side presence filter only), NOT a
NetworkRecord.

**Schema:**
- Key: `origin` (canonical scheme+host+port) · `egress_ip` (v1: the proxy-URL/exit identity the
  session had at mint — the honest observable; named for its post-topic-01 meaning, substitution
  disclosed) · `ja4_build` (the `CHROME_124_JA4` class constant, `attestation.rs:31`, + build
  stamp; post-topic-01/06 derived from the live persona per the flush rule) · `expiry` (captured
  from the real Set-Cookie max-age at mint — the T_exp measurement).
- Payload: `cookie_name`, `cookie_value` (stored, never echoed in any verdict/what_next/mirror,
  per the `ingested_unverified` redaction), `minted_at`, `mint_run_id` (ledger pointer),
  `last_lookup` result.
- Unique key `(origin, egress_ip, ja4_build, expiry)`; re-mint at the same key overwrites.

**Operations:** `mint` (on a verified clear only — harvest via the M2 session-jar path, read
value/expiry through topic 04's `agent_evidence` projection, record the session's key);
`lookup` (at challenge classification: compare current session's key against stored keys);
`flush` (`vault_flush_on_build_change`: build bump ⇒ table flush + re-mint); `replay` is
M6-gated cross-session (refuse cross-key; serve same-key only through the agent write path).

**The stale contract, stated honestly** — the key's egress component is only as observable as
the egress itself (residential providers rotate exit IPs server-side, behind the same URL):
- Lookup-time (pre-replay) reasons — all observable: `origin_mismatch`, `egress_observable_mismatch`
  (proxy URL changed), `build_mismatch`, `expired` ⇒ replay refused, emit `stale:<reason>`.
- The invisible class: server-side rotation behind an unchanged proxy URL is **undetectable at
  lookup** — the vault reports `valid`. Detection is post-replay only: a valid-key replay whose
  context-pinned verification re-GET (ok-conjunct 1) comes back re-challenged ⇒ emit
  `stale_clearance` reason `unobservable_rotation`, disclosed as detected-post-replay, route into
  the normal challenge pipeline (re-mint) — **never `needs_new_ip`**.
- Contract sentence: `vault_status: valid` means "every *observable* key component matches" — no
  claim that the §5.1 HMAC will validate; only the context-pinned re-GET makes that claim.
- **Serve-time binding (the round-3 fix):** the clearance cookie is served from the vault-marked
  record only while the session's egress observable still matches the mint key; on a
  rotation-observable change the vault invalidates the served record so the next classification
  emits `stale_clearance`. Where the hook is not yet implementable (no rotation events
  pre-topic-01), the residual is disclosed: a valid-key replay's binding is verified only by the
  context-pinned re-GET — never a silently-served mismatched clearance counted toward `ok`.

**Topic-04 field-composition statement (lands verbatim in BOTH topics' finals):** topic 04's
cookie record is `{partition, name, value, domain, host_only, path, secure, http_only, same_site,
expires, created_at}` keyed `(partition, domain, host_only, path, name)` — no egress-IP field, no
JA4/build field, and it must not grow them. The clearance vault is a **sibling table**, composing
at exactly two seams: (a) the mint read via 04's `agent_evidence(u,t)` projection (HttpOnly
readable; the repo's own fixture models `cf_clearance` as HttpOnly, `attestation.rs:850-852`);
(b) the replay write via 04's agent write path (the agent is the browser's principal; HttpOnly
writes allowed). Persistence boundary: the vault rides the same SQLite store and 04's disclosed
disk-trust boundary — clearance values are already persisted ungated at today's checkpoint sites
(`attestation.rs:464`; `shell.rs:1149/:1222`), so the vault adds key metadata, not a new secret
class; it does add a new **aggregation point** (key+value+build in one row), disclosed in the caps
`challenge` section.

## 4. Milestones M0–M6 (M4.5 inserted)

- **M0 (wk 1) — KILL-SWITCH, with four pre-registered harness rules.** Replay the archived
  challenge in-engine (serve `cf-full.html` + `orch.js` from a local mock through the owned
  transport) and capture the first halt-list. **Ordering: replay the BROKEN codec first** — the
  CryptoKey clone failure is a *predicted* halt (verified end-to-end: non-enumerable `_raw`
  `minidom.js:8448`; for-in encode drops it `:9178-9180`; decode never re-attaches
  `:9250-9262`), so a pre-fix replay either halts exactly there (converting the prediction into
  a measured halt and validating the halt-list machinery on known ground truth at zero cost) or
  doesn't (itself a finding about the dependency graph). Then land the **scoped** codec fix
  (~40-80 LoC `instanceof CryptoKey` branches; the generic getOwnPropertynames switch is
  rejected — it changes wire output for URL/Event-class instances), with `defineProperty`
  explicit re-attach at decode (the ctor path is structurally unavailable), then re-replay for
  the clean first halt-list. **Post-fix key-material disclosure surface stated:** a CryptoKey in
  a pushState state object puts raw key bytes into agent-visible `history_pushes`/postMessage
  (pre-fix they were silently dropped). Harness rules (they gate *trusting* M0 output):
  (a) **No-progress detector:** a missing `load`/`error` on injected script elements is a stall
  generator, not an error generator (onload-chained dependencies park in a retry loop the pump
  drains to its bound; `run_scripts` returns zero error messages). Post-run ledger diff — no
  `cUPMDTk` continuation POST ∧ no navigation ∧ no pending timers ∧ no DOM challenge markers ⇒
  classify "silent stall" as its own outcome, distinct from halt and completion.
  (b) **Mock-sanity precondition:** the Python drain swallows fetch failure silently
  (`runtime.py:213-214`), the Rust has no else-branch (`runtime.rs:1043-1047`) — so before any
  halt-list conclusion the harness asserts fetch status 200 ∧ body 628,503 B ∧ sha256 ==
  `d2a65b4de171ffd3…` for orch.js (and cf-full.html's manifest hash): a kill-switch that can
  silently test nothing is not a kill-switch. (c) **Default-deny egress:** the orchestrate
  prelude seeds absolute third-party origins and the real page's CSP allow-lists
  challenges.cloudflare.com; the Python SSRF filter is assigned but never called
  (`session.py:276`, zero call sites). M0's harness pins egress **default-DENY to the mock
  origin** — every `resource_requests`/ledger entry must target the mock origin; any
  absolute-URL fetch is blocked and recorded as divergence telemetry. The H7 containment
  allowlist is the LIVE-ISSUANCE configuration, explicitly NOT active in the M0 replay
  configuration. (d) **Mock-artifact taxonomy:** every observed abort classifies into {engine
  gap, unimplementable; engine gap, implementable+owner; harness divergence; **mock artifact**;
  **stale-issuance artifact**} — a mock-404 abort must not be misread as an unimplementable
  primitive (which would wrongly kill the lane), nor a canned mock response mask a genuine halt.
  CSP scoping (corrected): CSP **is** enforced on statically-extracted scripts (`csp.py:124`,
  applied `runtime.py:1208/:1243`), **unenforced** on the runtime-injected drain path, and the
  archived shell's http-equiv meta CSP is ignored (headers only, `runtime.py:1182`); the
  bootstrap passes either way (nonce matches). **Exit:** a first halt-list with every entry
  owner-classified; outcomes are engine-capability classifications — a mock pass or halt says
  nothing about live clearance. If the orchestrate hard-requires an unimplementable primitive,
  the lane degrades to honest detection + verdicts (still worth shipping for the 6/16 blocked
  sites) — a success of the method.
- **M1 (wk 1-2):** transport-only harness — state machine + `cf-mitigated` classifier (both
  detect_wall signature changes + the two hook sites) + probe corpus + artifact capture.
- **M2 (wk 2):** engine-lane plumbing — orchestrate-fetch through NetworkEngine with session
  cookies and the full gate pipeline (Rust `fetch_script_source` is env-gated OFF/cookie-less/
  NetworkEngine-bypassing today); **all Python engine-lane JS-fetch clients rerouted through the
  session proxy** (split-IP handshake is invalid measurement + privacy leak — an audit-ledger
  bug); Set-Cookie harvest into the current jar behind a minimal trait (the topic-04-shaped
  adapter defers to M6, avoiding a double write against an un-scored schema); injected-element
  `load`/`error` events. **Prerequisites:** adopt topic 11's test-infra loopback exemption
  BEFORE the reroute (the Rust ip_filter blocks loopback by construction — `ip_filter.rs:114`,
  `test_loopback_blocked` :402, no exemption knob; as written M2 would break the mock harness at
  `network.rs:323`). **Exit (H3-v2):** a fresh-issuance in-engine run reaches ≥ the first
  `cUPMDTk` continuation POST with ledger evidence of genuine computation; replay outcomes remain
  explicitly non-evidentiary.
- **M3 (wk 2-3):** `turnstile.rs` verdict module (mirroring `datadome.rs:379-443`) + attestation
  wiring + synthetic-state tests; ships execution-disabled + the H6-v2 caps entries. **Exit
  (H6-v2):** synthetic-state tests + the archived shell produce the `challenge` caps section in
  BOTH lanes' manifests.
- **M4 (wk 3+, open-ended):** halt-list iteration from M0+M2 findings — enumerable only by
  running; owners per §6.
- **M4.5 (new): the vault store.** The `clearance_vault` table (§3) + mint/lookup/flush wiring
  into M3's `turnstile.rs` verdict emission sites + synthetic-state unit tests (H5-v2's first
  prove criterion). Internally unblocked ("a table plus the M2 Set-Cookie harvest"); a genuine
  mint requires the lane to clear, which M0-M4 establish; M5's executor needs somewhere to
  record what it mints. **Exit (H5-v2):** synthetic-state tests mapping every verdict + conjunct
  to ledger states, and one live end-to-end verified clear on a sweep site; the first genuine
  vault write occurs at/after M4.5.
- **M5 (post-M4):** prior-free PoW decode + executor with its own hard iteration cap
  (n_max = r·D_hard) and wall deadline — overrun surfaces as `budget_exhausted`, never a hang
  (the watchdog kills only when control returns to JS; NetworkEngine's client has no timeout,
  `network.rs:159-163` — an unbounded native hash loop is uninterruptible; the session
  `Arc<Mutex>` amplifies a stall to the whole session). **Exit (H4-v2):** the (seed, difficulty,
  verifier, submission) quadruple extracted from the held artifact via prior-free decode AND a
  ledger-sealed replayed PoW the continuation endpoint accepts — or an in-VM WASM PoW completing
  within the wall-clock envelope (d_max 24.99 bits @ 10 s single-core; 20.67 @ r=10⁷; 14.03 @
  r=10⁵; gap 6.64; 26.58-26.99 @ 30-40 s).
- **M6 (externally blocked; shrunk to the residue):** cross-session replay utility, sidecar
  handoff (topic 12), topic-01 stickiness integration, topic-04 adapter swap. Blocked on topics
  01 (proxies + the stickiness item this lane registered), 04, 12.
- **Pricing, honestly split:** M0-M3 ≈ 3 weeks to a shippable honest-detection lane; M4
  open-ended (2-6+ wks); M5 1-2 wks; the 6-site corpus and θ gate are externally gated on 01+06
  persona stability and a clean-residential procurement dependency. **The θ gate sits after
  M2-Python and before the open-ended M4 investment; its NO-GO keeps the detection+verdict lane
  while killing the active half.**

## 5. The θ pre-registration (before any sweep)

**Priors:** θ=.15 (strict) vs θ=.45 (lenient); both fit every observation to date. Discriminating
cell C′ (fresh jar, coherent TLS): S_single = .410, S_serve(two-stage) = .285 — both strictly
inside (.15,.45), so both pre-registered models make identical C′ predictions (model-robust).

- **Decision rule:** 10 probes at C′, GO iff ≥5 clear. α = P(Bin(10,.10)≥5) = **.001635**;
  power at p₁=.90 = **.999853**; boundary P(k=5) = .001488.
- **Heavier-noise fallback (p₀=.25, p₁=.75, α ≤ .05, power ≥ .8), CORRECTED TABLE**
  (majority threshold k\* = ⌊n/2⌋+1; the round-3 trail note that mislabeled k\*=5 as "majority"
  for n=7 is corrected here — per-figure, only-what-was-re-derived):
  - n=6, k\*=4: α = **.0376**, power = **.8306** — passes both; **the minimal majority rule**
    (the round-2 "unconstrained n=6" label was wrong — 4 of 6 is a majority).
  - n=7, k\*=4: α = **.0706** > .05, power = .9294 — **fails on α** (this was critic A's figure,
    which was majority-correct; the k\*=5 alternative gives α=.0129/power=.7564 and fails on power
    instead — n=7 fails either way).
  - n=8, k\*=5: α = .0273, power = .8862 — passes.
  - **n=9, k\*=5: α = .0489, power = .9511 — the pre-registered fallback, chosen for power
    headroom.** (The v2 "n≈19, GO iff ≥5" fallback is dead: α = P(Bin(19,.25)≥5) = .5346 — fires
    GO on pure noise more than half the time; 19 sizes a .25→.50 shift, ≈20.6, not .25→.75.)
- **Secondary cell D (warmed jar):** brackets θ jointly with C′ and measures the identity
  dimension (s_id .2 vs C′'s .8). The D/C′ contrast discriminates the stage decomposition itself:
  two-stage predicts JS-env work never moves *serve* rates (D and E share serve score .105).
- **Model pre-registration table:** predicted clear-rate per cell {C′, D, A-datacenter control,
  impersonation-bundle on/off} × {single-stage, two-stage} × {θ=.15, θ=.45}; report order: rates
  first, θ-bands second, explicitly "under model M". Datacenter control: **.565 fresh / .385
  warmed** (coherent TLS) or .635/.455 (mismatch) — the v2's .625/.415 needed an undocumented
  s_TLS=.70 and is dead; the warmed sub-cell's "predicted ~0 clear" is restated per-θ/model.
- **Interleave controls:** randomized ordering across cells and sites in the same wall-clock
  window (the orchestrate is `no-store`, per-ray; θ drifts with CF model updates); per-site rate
  caps; mid-cell-ban abort rule (a ban censors the cell — Wilson bounds on uncensored data only,
  censoring disclosed); probe egress IPs recorded and excluded with ASN slice.
- **iid honesty:** C′ is fresh-jar (genuinely iid); D consumes identity state (each 403 re-stamps
  `__cf_bm`/`__cflb`) — D's budget is jar-count × warming-time, not requests.
- **Floor corrections:** serve floor **.105** (two-stage); the single-stage .230 becomes the
  challenge-pass floor under the single-stage model; "active lane mandatory if θ ≥ 0.3" is dead
  (at θ=.3 serve=.105 < θ ⇒ no challenge is served at all).

**Volumes, stated honestly:** decision gate 20 probes → serve-rate matrix 4 cells × 6 sites × 97
(h=.10) = 2,328 → refinement to 385/cell (h=.05) only near decision boundaries (full refinement
4×6×385 = 9,240; the honest ceiling ≈ 11.5k stands).

**The politeness envelope (five lines + basis, before any sweep):**
1. **Quantified per-site caps:** 1 req/s per host (the repo's crawl norm; the 20 req/s engine
   default is 20× it). At that cap: matrix 388 req/site ≈ 6.5 min/site; refinement ceiling
   1,540/site ≈ 25.7 min; decision gate 20 requests. Implemented in the probe harness itself
   (the Python lane has NO fetch-side rate limiter; NetworkEngine's GCRA 50 ms/5-burst is
   self-protection, not politeness), with robots (RFC 9309; default-off, stated) and Crawl-delay
   respected.
2. **Own-property-first staging:** ALL protocol-mechanics measurements that do not need θ run
   against a project-controlled Cloudflare zone (free tier) first — cf-mitigated value census,
   cType states, T_exp/max-age capture, issuance telemetry, caps disclosures, state-machine
   validation; consented by construction, zero third-party load. Limitation stated: θ is per-zone
   config — an own zone measures our zone's θ, not the targets'; only θ discrimination + the
   serve-rate matrix need third parties.
3. **Generated-traffic disclosure:** calibration traffic is synthetic measurement traffic, not
   browsing, disclosed with its observable signature (bursts of fresh-jar Chrome-persona GETs
   from residential/datacenter egress across persona cells) — the tracker-row precedent applied
   to measurement.
4. **Abort as target-protection:** a mid-cell ban (403/429/challenge-serve onset) aborts the
   cell first because it is the target's only voice in the protocol — the target saying stop;
   interval hygiene is second.
5. **Unsigned-traffic statement:** all probes are unsigned (no RFC 9421 WebBotAuth signature;
   `bot_auth: None` default) — signing collapses the measurement to declared-bot treatment,
   which is not the condition being measured. Stated explicitly because "human-passing unsigned
   personas at third parties" is exactly the sentence this envelope bounds.
- **Measurement basis:** GET-only, no credentials beyond the jar each cell defines, no
  destructive actions, impersonation disclosed as the treatment variable (the honest
  "impersonation-bundle marginal" label).

## 6. Halt-list taxonomy and remediation owners

**ρ definition (amended):** H3-v2's ρ := A_ok/A counts only the **genuine web-platform surface**
— engine-private host lanes (`Element.prototype.__nativeClick`, `minidom.js:1367`;
`global.__activateSelector`, :13596 — page-reachable) are excluded from the numerator: an
engine-only affordance succeeding is not conformance (real Chrome throws there); counting it
overcounts ρ and masks a divergence point.

**Three halt-list buckets:** (1) engine-completeness work item (with owner); (2) persona/backing
gap (owner: topic 06/03); (3) **engine-private surface touched → anti-probe telemetry, owner
topic 12** (T12-D1 trusted-seam closure) — post-closure an orchestrate touch of a privatized
lane throws, and that halt is the defense working; M4's owner-assignment can never misroute it
as a missing primitive.

**Five remediation-owner classes (the halt-list generator consumes these):**
1. **RFC-named probe surfaces** (font enumeration — `measureText` returns deterministic
   `__textWidth` metrics; Canvas 2D/WebGL — canned 1×1 PNG dataURL + "Apple GPU M11 Pro Metal"
   fallback strings; AudioContext 44100 static vs media caps 48000 — internally inconsistent;
   single-threaded Workers ⇒ in-engine PoW is single-core). Owner: topic 06 (persona-backed
   values) + topic 03 (real rasterization); until then: disclosed caps, never fabricated probe
   results. **The canvas class-1 entry carries all four probe facts:** canned
   content-independence; toDataURL/getImageData pair incoherence; consecutive-call instability
   (two `toDataURL()` calls on an unchanged canvas return different strings); `toBlob` → null.
   Fix direction: route all readbacks through the R1 raster + deterministic persona dither.
2. **Cloak coverage of the lane-critical surface = zero** (`__makeNative`/`__cloakRuntimeGlobals`,
   minidom.js:53-205, covers none of: structuredClone, crypto.subtle.*, getRandomValues,
   performance.now, Worker, WebSocket, XMLHttpRequest, history.pushState/replaceState,
   TextEncoder, document.* methods — so `crypto.subtle.digest.toString()` leaks non-native source
   on a single call). Owner: this lane's M2/M4, shared with topic 06's `__makeNative` invariant.
3. **globalThis namespace leak** (dozens of `__`-prefixed own properties post-boot;
   `Object.getOwnPropertyNames(globalThis).filter(k=>k.startsWith("__"))` enumerates the
   engine). Owner: shared with topic 12's D1 + topic 06's "no `__WR_*` enumerable post-boot"
   invariant.
4. **crossOriginIsolated — resolved per topic 06 (owner):** `:= false, the truthful value` (the
   engine does not implement cross-origin isolation), disclosed in caps; on COEP challenge pages
   a halt-list residual paired with the single-threaded-Workers/SAB gaps — honest engine limits,
   not persona claims. The v2 "derive from COOP/COEP headers" one-liner is DEAD (the archived
   page sends `cross-origin-embedder-policy: require-corp`, so it would fabricate `true∧no-SAB`).
5. **Carried items with owners:** userAgentData (topic 06); SharedArrayBuffer absent +
   single-threaded Workers + performance.now precision (05 disclosed-caps until a
   parent-promoted engine-completeness topic picks them up); static `hardwareConcurrency: 8` /
   `deviceMemory: 8` (topic 06 persona-backed, caps reason string names
   `persona.navigator.*` post-06); UA frozen Chrome-124 over V8 15.2 (topic 06's derive-up, with
   the sequencing: 06's support restoration + 01's TLS retarget land BEFORE the stage-1
   measurement cells and stage-3 vault go-live; if the vault ships first, the flush rule
   applies); Error.stack normalization (engine frames name `minidom.js`).

**D8(e) re-registered (engine-pinned):** the test pins the engine's own choice — clone succeeds;
`extractable:false` preserved; sign/verify work on the clone; `exportKey` still refuses at the
extractable gate (`minidom.js:8505-8512`). The Chrome-parity divergence is **evidence-open**
until the implementer produces a spec clause (WebCrypto CryptoKey serialization) or a real
Chrome observation. The fix's mechanics are unchanged: raw bytes must travel for the extractable
case regardless.

## 7. Caps/disclosure surface (H6-v2)

A JS-only precursor page yields an EMPTY `page_unavailable` today (keyed only on DOM counts in
both lanes) — the most consequential per-page state is invisible, violating the AGENTS.md:220
contract. Both lanes gain (Rust authoritative, Python mirrors):

- **`challenge` section:** `{kind: "turnstile" (captcha.rs:91-96 vocabulary), wall:
  "cloudflare:turnstile" (attestation.rs:85-92), state: <H1-v2 machine state>, verdict: <H5-v2
  contract verdict>, why: "<state signature: precursor_interstitial unsolved | interactive
  markers after N attempts | lane halted on <primitive>>", handoff: "sidecar://device-hub/mirror
  (checkpoint_id …)" | null, vault_status: "absent | valid | stale:<key-mismatch>", halt_list:
  [<the run's enumerated divergences — §6's classes>]}`.
- **`page_unavailable` entry when detection fires:** `{"capability": "page content", "reason":
  "challenge wall; see challenge.verdict"}`.
- **Per-verdict disclosures:** `ok` → available-with-evidence citing the verification re-GET
  conjuncts; `needs_new_ip` → attempt count + cType telemetry + the rotation-cost/cold-jar
  disclosure; `stale_clearance` → the vault-key mismatch; `needs_human` → the checkpoint id.
- **The read view's honest challenge entry:** "returned: the interstitial in full; omitted: the
  protected target content — absent from this response; retrieve:
  `challenge.verdict.what_next`" (plus read.py:184/:214's dormant "quickjs" labels fixed).
- **Pre-existing contradictions fixed:** shell.rs:1713's "service worker execution: simulated,
  not executed" is stale — corrected to the executed truth (Python + AGENTS.md:258 are
  code-truth); the Rust wasm entry describing the minidom interpreter describes dead code
  (QuickJS banned) — replaced with the live truth: V8 native WASM, spec mode, wall-clock
  watchdog bounded.

## 8. Untrusted-content containment (H7-v2) and the artifact manifest

- Researcher rule (pre-registered before any v2 fetch, and permanently): remote challenge-page
  content is a **specimen** — archive (with hash + byte size), then analyze offline; verdicts
  never rest on fetched-ladder content; embedded agent-targeted notes are quarantined
  (the v1's two live fetches executed untrusted instructions before the rule was derived — the
  record states this plainly; "stopped after two hops" was two hops late).
- Engine-egress allowlist for genuine subresource paths (live-issuance configuration:
  `challenges.cloudflare.com`); block on the `/r/` recovery namespace; agent-boundary disclosure
  for the product. The M0 replay configuration is default-deny-to-mock (§4) — the two
  configurations are scoped apart.
- **Artifact manifest (7/7, sha256 + bytes; reboot-proof acceptance check):**

| file | bytes | sha256 |
|---|---|---|
| cf-full.html | 5,774 | f3abc64ad199cc711452b06c6c2d384767833f163ca47cc95dfeef34f547aaa0 |
| cf-head.txt | 3,597 | 81b70fb8e240a743f581661118df3b05b5db8aa0a48e17d97e917ab51b2600ac |
| orch.js | 628,503 | d2a65b4de171ffd379125be40201fb7070a9ce495119b817356a58d1a3ff36ec |
| orch-head.txt | 702 | fa37658b53cffe22f05bafd7876aeb7275d152b968f11ede75f3583755605a5c |
| orch-idx.json | 1,117 | ac8d069a2a9baf379bb0c0001a0e51d0b7127a995e8e77e932c4d15f189acea5 |
| orch-r.js | 754 | 7e34eecf6bc4d3c166f9bb1e0e91660cdf71f50b958a907387cd2057bbf4ac43 |
| cf-jar.txt | 625 | 7bb6f7c0d6a39bd536904ff42274566b965cfbaf854a88c1988eb14202d1b407 |

## 9. Cross-topic contracts

- **Topic 04:** the vault sibling-table composition statement (§3) lands in both finals; the
  agent write path retains HttpOnly-write rights; the vault's key columns live only in the vault
  table; persistence rides 04's disclosed disk-trust boundary.
- **Topic 06:** `crossOriginIsolated := false` (06 owns the field; 05's halt-list carries only
  the residual with owner: topic 06); persona lands → halt-list persona items leave,
  engine-capability items stay; 06 + 01 land before stage-1 cells and stage-3 vault go-live;
  deviceMemory's read-site (minidom.js:11595) is in 06's table (code truth); the halt-list and
  06's migration table generate from ONE enumeration of navigator-surface read-sites.
- **Topic 12:** the third halt-list bucket (engine-private surface touched → anti-probe
  telemetry) with owner T12-D1; the `__nativeClick`/`__activateSelector` privatization closes
  both topics' exposure surface.
- **Topic 01:** stickiness ownership (T_rot ≥ 4.661·T_exp for utilization ≥ .90; u(1)=.6321 ⇒
  stale .3679 at T_rot=T_exp); the stale metric from `stale_clearance` feeds 01's stickiness
  budget; egress observability improves post-01.
- **Topic 11:** M2 adopts 11's test-infra loopback exemption before the NetworkEngine reroute;
  the tracker-row disclosure precedent applies to calibration traffic.
- **Topic 03:** canvas/font readbacks route through the R1 raster (fix direction for class 1/2).
- **Topic 09:** the 1 req/s per-host crawl norm (the politeness cap's premise).

## 10. Hypothesis verdict table (deflated; standing rule: no label stronger than its body)

| Hypothesis | Verdict | Milestone exit condition |
|---|---|---|
| H1-v2 observation harness + state machine | PARTIAL (design verified; corpus pending) | 6-site × ≥2-run × two-transport corpus: exhaustiveness + signature stability + transition table + unknown-value census |
| H2-v2 serve-stage model + θ experiment | PROVEN with mandatory corrections (researcher's in-round corrections; verified) | θ sweep runs under §5's pre-registration |
| H3-v2 precursor real-execution lane | PARTIAL-PROVEN (design + 5 preconditions + M0 replayability verified) | M2: fresh-issuance in-engine run reaches ≥ first `cUPMDTk` continuation POST with ledger evidence |
| H4-v2 PoW envelope | PARTIAL-PROVEN (envelope math proven; 0 plaintext markers on the archived artifact) | M5: (seed, difficulty, verifier, submission) extracted + ledger-sealed replayed PoW accepted — or in-VM WASM PoW within envelope |
| H5-v2 vault lifecycle + six-state contract | PARTIAL-PROVEN (contract + conjuncts + 04-composition + E[L]/utilization math verified) | M4.5 + first post-M2 sweep: synthetic-state unit matrix + one live verified clear + first genuine vault write |
| H6-v2 caps/disclosure surface | PARTIAL-PROVEN (design + 6 stale-manifest items verified) | M3: synthetic-state tests + archived shell produce the `challenge` section in BOTH lanes |
| H7-v2 untrusted-content containment | PROVEN (containment verified and practiced; archive 7/7) | standing rule; every future fetch pre-registers it |

"PROVEN (design; \<criterion\> pending)" is the required label shape whenever a pre-registered
prove criterion is unmet. The parent reconciles scores from this table; the table may never read
stronger than the bodies.

## 11. Test matrix

1. **D8 codec parity (M0):** CryptoKey clone round-trip — clone succeeds; `extractable:false`
   preserved; sign/verify work on the clone; `exportKey` refuses at the extractable gate;
   Chrome parity evidence-open (§6). Post-fix: the key-material disclosure surface test
   (pushState/postMessage state objects).
2. **M0 harness self-tests:** mock-sanity hash gate (200 ∧ 628,503 B ∧ sha256); default-deny
   egress (every ledger entry targets the mock origin); the silent-stall detector (ledger-diff
   classification); the five-way abort taxonomy.
3. **M3/M4.5 synthetic-state unit matrix:** every verdict + every ok-conjunct mapped to
   synthetic ledger states; every `stale:<reason>` emitted; flush-on-build-change; replay
   refusal cross-key; the serve-time binding invalidation; the unobservable-rotation post-replay
   path emits `stale_clearance`, never `needs_new_ip`.
4. **H6-v2 manifest test:** a precursor page's caps manifest shows the `challenge` section +
   `page_unavailable` entry in both lanes; the archived shell triggers it.
5. **H1-v2 corpus tests:** every observed response maps to exactly one state; signatures stable
   across runs; the 302-edge rule; unknown-value census telemetry.
6. **θ gate:** the 20-probe decision rule (α=.001635/power=.999853) under the politeness
   envelope; the fallback printed as n=9 majority (with the corrected minimality note: n=6
   k\*=4 is the minimal majority rule passing both constraints).
7. **H7-v2 standing:** zero egress outside the allowlist across all runs (ledger check);
   every archived artifact re-hashed against the manifest on use.

## 12. Verification trail (per-figure, attributed — the standing rule)

Each figure states only what the named agent actually re-derived; carried figures are
attributed; anything not re-derived in a pass is labeled "carried, not re-derived this pass."
No blanket re-derivation claims. Attribution for the record: the three round-2 corrections
(datacenter .565/.385; the n≈19 fallback kill; d_max 24.99@10s) were the researcher's in-round
work (06-research-v2 §M2/§M4/§M7), reproduced independently by critics A and C. The final
verifier's round-3 pass re-derived all printed binomial tails, the utilization arithmetic, the
politeness volumes, and the artifact hashes by direct computation/shasum, and **corrected one
figure-attribution error in 09-revision-final's own trail**: its "n=7 majority α=.0129 /
power=.7564" note used the k\*=5 supermajority threshold — the majority threshold for n=7 is
k\*=4 (α=.0706, power=.9294; critic A's α figure was majority-correct), and the minimal
majority rule passing both constraints is n=6 (k\*=4: α=.0376, power=.8306), not n=8. No design
decision changes: the pre-registered fallback is n=9 (α=.0489, power=.9511), chosen for power
headroom. The honesty rules held end-to-end: zero remote fetches in any research pass after the
containment rule was derived; no untrusted content executed; the repo is read-only outside this
topic's research folder.
