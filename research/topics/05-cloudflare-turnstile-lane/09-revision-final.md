# Final revision — 05-cloudflare-turnstile-lane (round 3)

Reviser: S5 REVISE, round 3 of 3 (final), 2026-11-30. Inputs read fully: 04-scores.md,
05-revision.md (1,031 lines), 06-research-v2.md, 07-critic-{A,B,C}-v2.md, 08-scores-v2.md.
Method: every load-bearing code fact behind the seven directives re-verified with my own
greps/targeted reads (vault substrate, topic-04 record format, topic-06's crossOriginIsolated
position, the A3 config table, the M0 harness sites, the artifact prelude/CSP); all round-3
math re-derived by direct computation (nothing copied — and one critic-file figure
discrepancy found and recorded in the Verification trail). Zero remote fetches; repo +
archived specimens only. This file is my only write; final.md is the next stage's artifact
built from this revision.

---

## Directive responses

### 1. [BLOCKER — B4] The clearance vault store: substrate, schema, milestone M4.5, the unobservable-rotation contract, the topic-04 field-composition statement

**The store gets a home. Concrete substrate, verified this pass:** its own **`clearance_vault`
table in each lane's existing SQLite session store** — Rust: the store module in `shell.rs`
already owns the session-store tables (`CREATE TABLE IF NOT EXISTS …` for skills/snapshots/
checkpoints/state_snapshots/skillions at shell.rs:144-164; `save_checkpoint` at :361; the
checkpoint path persists the live cookie jar to SQLite — shell.rs:1148-1156, note "saved to
SQLite"); Python: `profile_dir/profile.sqlite` (profile.py:93, `_init_sqlite` at :100). The
vault is NOT a projection of topic 04's cookie records, NOT the attestation name list
(`CLEARANCE_COOKIE_NAMES`, attestation.rs:34-41 — that stays a read-side presence filter), and
NOT a NetworkRecord. Critic B's finding stands and is answered: the only "vault" tokens in
`dosh-browser-core/src` are a test URL; no keyed record exists anywhere today.

**Schema (key as directed; C verified the keying carries these components, 07-C attack 7):**
- **Key columns:** `origin` (canonical scheme+host+port), `egress_ip` — **the egress
  observable, stored as the proxy-URL/exit identity the session actually had at mint**
  (v1's honest observable; the column is named for what it will become post-topic-01, and the
  substitution is disclosed per 05-revision directive 4(b)(iii)), `ja4_build` (the engine
  build's JA4 parity identity — the `CHROME_124_JA4` class constant, attestation.rs:31, plus
  a build stamp; post-topic-01/06 it derives from the live persona per the vault_flush rule),
  `expiry` (the clearance's own expiry, captured from the real Set-Cookie max-age at mint —
  the T_exp measurement, killing UA4 when the first genuine mint runs).
- **Payload columns:** `cookie_name`, `cookie_value` (the secret — stored but never echoed in
  any verdict/what_next/mirror, mirroring the `ingested_unverified` redaction,
  attestation.rs:783-806), `minted_at`, `mint_run_id` (ledger pointer to the minting
  NetworkRecord), `last_lookup` result.
- **Unique key:** `(origin, egress_ip, ja4_build, expiry)` — one live clearance per key;
  re-mint at the same key overwrites.
- **Operations:** `mint` (on a verified clear only — harvest the Set-Cookie via the M2
  session-jar path, read value+expiry through topic 04's `agent_evidence` projection, record
  the session's key); `lookup` (at challenge classification: compare the current session's key
  against stored keys); `flush` (`vault_flush_on_build_change`: build bump ⇒ table flush +
  re-mint — the rule 05-revision directive 11(b) already registered); `replay` is **M6-gated
  cross-session** (refuse cross-key; serve same-key only through the agent write path).

**Milestone assignment: M4.5** (new milestone between M4's halt-list iteration and M5's PoW
executor). Contents: the table + mint/lookup/flush wiring into M3's `turnstile.rs` verdict
emission sites + the synthetic-state unit tests (H5-v2's first prove criterion). Rationale:
the store is internally unblocked — "a table plus the M2 Set-Cookie harvest" (critic B) — but
a *genuine* mint requires the lane to be able to clear, which is what M0-M4 establish; M5's
executor needs somewhere to record what it mints. This resolves the round-2 contradiction:
directive 4(d)'s write-only vault (mint-and-record + refuse-replay + `stale_clearance`
emission) now exists **before** M6, and **M6 shrinks to the externally-blocked residue**
(cross-session replay utility, sidecar handoff, topic-01 stickiness integration, topic-04
adapter swap). Sequencing note: M3's `vault_status: absent` is the honest value until M4.5
lands AND the first genuine clear occurs; `valid`/`stale` graduate only after both.

**The unobservable-rotation stale contract (stated honestly):** the vault key's egress
component is only as observable as the egress itself. Today's observable is the proxy URL;
residential providers rotate exit IPs **server-side, behind the same URL** (05-revision
directive 4(b)(iii)). Therefore the contract splits:
- **Lookup-time (pre-replay) stale reasons — all observable:** `origin_mismatch`,
  `egress_observable_mismatch` (the proxy URL changed), `build_mismatch` (the flush rule),
  `expired`. On any of these, replay is **refused** and `stale:<reason>` is emitted.
- **The invisible class:** server-side exit-IP rotation behind an unchanged proxy URL is
  **undetectable at lookup** — the vault reports `valid`. Detection is post-replay only: a
  valid-key replay whose context-pinned verification re-GET (the ok-predicate's conjunct 1)
  comes back re-challenged ⇒ emit `stale_clearance` with reason `unobservable_rotation`,
  disclosed as **detected-post-replay**, and route into the normal challenge pipeline
  (re-mint) — **never `needs_new_ip`**: rotation already happened server-side; rotating again
  burns another warmed identity (the C6 harm the fourth state exists to stop).
- **The contract sentence for the record:** `vault_status: valid` means "every *observable*
  key component matches" — it is not a claim that the §5.1 HMAC (over ts‖ClientIP‖JA4) will
  validate; only the context-pinned re-GET makes that claim. The vault never asserts the
  invisible binding.

**Topic-04 field-composition statement (to land verbatim in BOTH topics' final artifacts; the
parent mirrors it into 04's final):** Topic 04's cookie record is
`{partition, name, value, domain, host_only, path, secure, http_only, same_site, expires,
created_at}` keyed `(partition, domain, host_only, path, name)` (04/05-revision.md:60) — **no
egress-IP field, no JA4/build field, and it must not grow them** (they are not cookie
attributes; adding them would pollute every non-vault cookie record in the store). The
clearance vault is therefore a **sibling table, not a projection**: it composes with 04's
store at exactly two seams — (a) **the mint read**: the clearance cookie's value/expiry/
http_only come from 04's `agent_evidence(u,t)` projection (HttpOnly readable; the repo's own
fixture models `cf_clearance` as HttpOnly, attestation.rs:850-852); (b) **the replay write**:
04's agent write path, which retains the right to write HttpOnly ("the agent is the browser's
principal", 04/05-revision.md:18). The vault's key columns live only in the vault table.
Persistence boundary: the vault rides the same SQLite session store and the same disclosed
disk-trust boundary 04 already states (persistence ungated-to-disk) — clearance values are
already persisted ungated at today's checkpoint sites (attestation.rs:464; shell.rs:1149/1222),
so the vault adds key metadata, not a new secret *class*; it does add a new **aggregation
point** (key+value+build in one row), disclosed in the caps `challenge` section.

### 2. [MAJOR — C3] Verdict-table deflation: H3/H4/H5/H6-v2 → PARTIAL-PROVEN, criteria restated as milestone exit conditions

Adopted in full. The round-2 verdict table's flat PROVEN labels out-ran each hypothesis's own
pre-registered prove criteria — the A2 failure pattern recurring at the label layer. The four
rows are re-verdicted; the pre-registered criteria become the named milestone's exit
condition:

- **H3-v2 — PARTIAL-PROVEN** (design + all five preconditions verified at exact lines; M0
  replayability — no B1/B2/M2 plumbing — verified end-to-end). **Exit condition (M2):** a
  fresh-issuance in-engine run reaches ≥ the first `cUPMDTk` continuation POST with ledger
  evidence of genuine computation; replay outcomes remain explicitly non-evidentiary.
- **H4-v2 — PARTIAL-PROVEN** (envelope math proven — every figure re-derived, incl. the
  corrected d_max 24.99 bits @10 s; 0 plaintext markers re-confirmed on the archived
  628,503 B artifact). **Exit condition (M5):** the (seed, difficulty, verifier, submission)
  quadruple extracted from the held artifact via the prior-free decode AND a ledger-sealed
  replayed PoW the continuation endpoint accepts — or an in-VM WASM PoW completing within the
  wall-clock envelope.
- **H5-v2 — PARTIAL-PROVEN** (six-state contract + ok-conjuncts + topic-04 composition + the
  E[L]/utilization math all verified). **Exit condition (M4.5 + first post-M2 sweep):**
  synthetic-state unit tests mapping every verdict + conjunct to ledger states, and one live
  end-to-end verified clear on a sweep site; the first genuine vault write occurs at/after
  M4.5.
- **H6-v2 — PARTIAL-PROVEN** (design + all six stale-manifest items verified — the four
  round-1 items and the researcher's two new ones). **Exit condition (M3):** synthetic-state
  tests + the archived shell produce the `challenge` section in BOTH lanes' manifests.

Unchanged rows: H1-v2 stays PARTIAL (design verified; corpus pending — its label was already
the honest pattern the other four now copy); H2-v2 stays PROVEN-with-mandatory-corrections
(the model + experiment; the three corrections were the researcher's in-round work — see
directive 3); H7-v2 stays PROVEN (containment verified and practiced; archive 7/7). Standing
rule carried into final.md's verdict table: **"PROVEN (design; <criterion> pending)" is the
required shape whenever a pre-registered prove criterion is unmet** — the parent reconciles
scores from the table, so the table may never read stronger than the bodies.

### 3. [MAJOR — C2] Verification-trail honesty: only what was actually re-derived, with attribution

Stated plainly: 05-revision.md §R4's blanket claim "Math re-derived independently this pass"
was **false on arrival for two printed figures** — the datacenter serve scores .625/.415
(requiring s_TLS=.70, which exists in no documented calibration; the A3 table at
02-research.md:388-410 carries s_TLS ∈ {.1,.8} only — re-checked this pass) and the
heavier-noise fallback "n≈19" (α = P(Bin(19,.25)≥5) = **.5346** on my own summation — a test
that fires GO on pure noise more than half the time). Both were caught and corrected **in
round 2 by the researcher** (06-research-v2 §M2/§M4/§M7), not by the reviser that printed them.
The round-3 record attributes them to the researcher; critic C independently reproduced every
correction, and so do I (below).

The fix, adopted as final.md's standing verification-trail rule: **the trail states, per
figure, only what the named agent actually re-derived; carried figures are attributed to their
deriving agent; anything not re-derived in a pass is labeled "carried, not re-derived this
pass."** No blanket re-derivation claims. This pass's own re-derivations are listed in my
Verification trail (§ below) — including one discrepancy I found in a critic file (critic A's
n=7 minimality evidence), recorded there rather than silently absorbed.

### 4. [MAJOR — C4/B8] The calibration politeness envelope (five lines added to the θ pre-registration, before any sweep)

The 9,240-probe campaign was stated in volume but never in nature (C4; B8's operational
hollowing-out). The pre-registration gains:

- **(i) Quantified per-site caps, with derivation.** **1 req/s per host** — the repo's own
  crawl norm (topic 09's round-1 directive 7: the 20 req/s engine default is "20× the 1 req/s
  per-host crawl norm"). At that cap the whole campaign is small: matrix stage 2,328/6 =
  **388 req/site ≈ 6.5 min/site**; refinement ceiling 9,240/6 = **1,540/site ≈ 25.7 min/site**
  (my arithmetic); the decision gate is 20 requests total. The cap is implemented in the probe
  harness itself — the Python lane has **no fetch-side rate limiter** to lean on (topic 09's
  finding; NetworkEngine's GCRA 50 ms/5-burst is a self-protection bound, not a politeness
  budget) — with robots (RFC 9309; default-off today, stated) and Crawl-delay respected.
- **(ii) Own-property-first staging.** ALL protocol-mechanics measurements that do not need
  third-party θ run first against a **project-controlled Cloudflare zone** (free tier):
  the cf-mitigated value census, cType states, T_exp/max-age capture, issuance telemetry,
  caps disclosures, state-machine validation — consented by construction, zero third-party
  load. Stated limitation: **θ is per-zone config — an own zone measures our zone's θ, not
  the targets'**; own-property validates the machinery, and only θ discrimination + the
  serve-rate matrix need third parties.
- **(iii) Generated-traffic disclosure.** The calibration traffic is **synthetic measurement
  traffic, not browsing**, disclosed as such with its observable signature at the target
  (bursts of fresh-jar Chrome-persona GETs from residential/datacenter egress across persona
  cells). This is the tracker-row precedent (topic 11: a persona deviation is disclosed,
  never silent) applied to measurement.
- **(iv) Abort reframed as target-protection.** A mid-cell ban (403/429/challenge-serve
  onset) aborts the cell **first because it is the target's only voice in the protocol** —
  the target saying stop; interval hygiene (Wilson bounds on uncensored data only,
  censoring disclosed) is second.
- **(v) Unsigned-traffic statement.** All probes are **unsigned** — no RFC 9421 WebBotAuth
  signature (`bot_auth: None` default), because signing collapses the measurement to
  declared-bot treatment, which is not the condition being measured. Stated explicitly
  because "human-passing unsigned personas at third parties" is exactly the sentence this
  envelope exists to bound.

Plus the measurement-basis line: GET-only, no credentials beyond the jar each cell defines,
no destructive actions, impersonation disclosed as the treatment variable (the honest
"impersonation-bundle marginal" label), probe egress IPs recorded and excluded with their
ASN slice. Nothing here has run yet — this is registration completeness, landed before the
θ sweep, per C4's ruling.

### 5. [MAJOR — A1/A2/A4] M0 harness rules (four pre-registered rules; they gate trusting M0's output, not running it)

- **(a) No-progress detector.** The first divergence class — missing `load`/`error` events on
  injected script elements (both lanes eval-and-clear: runtime.py:191-258; runtime.rs:
  1027-1055) — is a **stall generator inside orchestrate code, not an error generator**: an
  onload-chained dependency parks in a retry loop the pump drains to its bound
  (MAX_TIMER_PASSES=25 + 4 advance passes) and `run_scripts` returns with **zero error
  messages**, indistinguishable from a completed no-op (A2). Rule: post-run ledger diff — no
  `cUPMDTk` continuation POST ∧ no navigation ∧ no pending timers ∧ no DOM challenge markers
  ⇒ classify **"silent stall"** as its own outcome, distinct from halt and from completion.
- **(b) Mock-sanity precondition.** The Python drain swallows fetch failure silently
  (`code = resp.text if resp.status_code < 400 else ""` — runtime.py:213-214, read this
  pass) and the Rust lane's `if let Some((final_url, fetched_code)) = …` has no else-branch
  (runtime.rs:1043-1047, read this pass): a misconfigured mock (a 404) yields the kill-switch's
  null output with no trace (A3). Rule: **before any halt-list conclusion**, the harness
  asserts fetch status 200 ∧ body length 628,503 B ∧ sha256 == `d2a65b4de171ffd3…` for
  orch.js (and the cf-full.html manifest hash likewise) — a kill-switch that can silently
  test nothing is not a kill-switch.
- **(c) Default-deny egress allowlist (the "no third-party egress" claim is now derived, not
  asserted).** The orchestrate's runtime fetch targets are VM-encoded and unknowable offline;
  its plaintext prelude seeds absolute third-party origins (`challenges.cloudflare.com`
  plus URL-encoded `www.cloudflare.com` / `unbotnet.me` / `developers.cloudflare.com` links —
  my grep of the archived orch.js's first 4,500 B) and the real page's own CSP allow-lists
  `challenges.cloudflare.com` at `connect-src` (cf-head.txt line 28, read this pass). The
  engine's JS-fetch clients are real network clients with no mock sandboxing, and the Python
  lane's NetworkEngine + SSRF filter is **assigned but never called** (session.py:276; zero
  `self.network.` call sites — my grep), so nothing stands between a runtime fetch and the
  real network. Rule: M0's harness pins egress **default-DENY to the mock origin** — every
  `resource_requests`/ledger entry must target the mock origin; any absolute-URL fetch
  attempt is blocked and recorded as divergence telemetry. The H7-v2 containment allowlist
  (`challenges.cloudflare.com`) is the **live-issuance** configuration and is explicitly NOT
  active in the M0 replay configuration — the round-2 containment/replay contradiction
  (A1) is resolved by scoping the two configurations apart.
- **(d) Mock-artifact taxonomy (pre-registered five-way classification of every observed
  abort).** {engine gap, unimplementable; engine gap, implementable+owner; harness
  divergence; **mock artifact**; **stale-issuance artifact**}. The mock serves non-genuine
  responses (404s on continuation/telemetry paths, no real Set-Cookie flow) and the archived
  bootstrap is issuance-stale (`cITimeS` is per-response issuance) — a mock-404 abort must
  not be misread as an unimplementable primitive (which would wrongly kill the lane), and a
  canned mock response must not mask a genuine halt (C5). M0's success-direction sentence
  stays: outcomes are engine-capability classifications; a mock pass or halt says nothing
  about live clearance.
- **CSP-scoping correction (A4), folded into (d)'s harness-divergence class:** the v2's "No
  CSP enforcement exists in-engine (0 hits)" is false as a blanket claim — CSP **is** enforced
  on statically-extracted scripts (csp.py:124 `script_source_allowed`, applied at
  runtime.py:1208/:1243), **unenforced** on the runtime-injected drain path, and the archived
  shell's `http-equiv` **meta** CSP is ignored entirely (headers only, runtime.py:1182). The
  halt-list records the correct three-way scoping; the bootstrap passes either way (the
  nonce matches, csp.py:131-135).

### 6. [MAJOR — C6] crossOriginIsolated reconciliation: adopt topic 06's honest-false; strike the derive-from-headers one-liner

**Adopted verbatim — topic 06 owns the field:** `crossOriginIsolated := false, the truthful
value` (the engine does not implement cross-origin isolation), disclosed in caps; on COEP
challenge pages it remains a **halt-list residual**, paired with the single-threaded-Workers/
SAB gaps — honest engine limits, not persona claims (06/05-revision.md:109, read this pass).

**Struck:** 05-revision directive 8's class-4 item ("derive from the response's COOP/COEP at
fetch processing — an engine-completeness one-liner"). My own derivation of why it dies:
implemented as written it would report `crossOriginIsolated: true` on the archived challenge
page (which sends `cross-origin-embedder-policy: require-corp`) while `SharedArrayBuffer` is
absent (0 hits, the v2's own item 5) and no agent-cluster semantics exist — a
**true∧no-SAB internally inconsistent surface**, exactly the probe-comparison class the v2
itself flags as detectable (the 44100-vs-48000 audio mismatch), and a fabricated boolean in
topic 06's row-class machinery. The one-liner was never a one-liner: real isolation semantics
(SAB + agent cluster) are the prerequisite, and until they exist the honest value is false.
05's halt-list carries the field only as the residual entry with **owner: topic 06**.

### 7. [MINOR — C7/A6/A8/B9] The minors

- **(a) Vault wire-projection staleness — fixed at the design layer, with the residual
  disclosed.** The round-2 hole (C7): the binding is enforced at mint/lookup (vault-time) but
  the wire projection that serves the cookie is origin-keyed only, so a post-replay egress
  rotation serves an IP-mismatched clearance until the NEXT verdict catches it — verdict-time
  detection, not serve-time. Fix in the M4.5/M6 design: a **serve-time binding check** — the
  clearance cookie is served from the vault-marked record only while the session's egress
  observable still matches the mint key; on a rotation-observable change, the vault
  **invalidates the served record** (rotation-event invalidation hook) so the next
  classification emits `stale_clearance` instead of serving a dead cookie into a request.
  Where the hook is not yet implementable (no rotation events pre-topic-01), the residual is
  **disclosed**: the v1 contract states that a valid-key replay's binding is verified only by
  the context-pinned re-GET (ok-conjunct 1), and any rotation between replay and verification
  surfaces as `stale:unobservable_rotation` (the directive-1 contract) — never as a
  silently-served mismatched clearance counted toward `ok`.
- **(b) ρ-exclusion folded into H3-v2's definition + the post-closure bucket.** H3-v2's
  ρ := A_ok/A is amended in the hypothesis text itself (not left in a counterexample):
  **A_ok counts only the genuine web-platform surface** — engine-private host lanes
  (`Element.prototype.__nativeClick`, minidom.js:1367; `global.__activateSelector`, :13596 —
  page-reachable pre-closure) are excluded from the numerator, because an engine-only
  affordance succeeding is not conformance (real Chrome throws there); counting it both
  overcounts ρ and masks a genuine divergence point (A7; topic 12's own artifacts record the
  stricter 05 contract). The halt-list taxonomy gains its third bucket: **"engine-private
  surface touched" → anti-probe telemetry, owner topic 12 (T12-D1 trusted-seam closure)** —
  NOT an engine-completeness work item. Post-closure, an orchestrate touch of a privatized
  lane throws, and that halt is the defense working as designed — M4's owner-assignment can
  never misroute it as a missing primitive.
- **(c) D8(e) — re-registered, not cited.** No spec section, no Chrome observation, and no
  repo test backs "Chrome throws DataCloneError" for a non-extractable CryptoKey clone (B9;
  carried uncited through two rounds — the exact drift class round 1 killed). Without
  fetching anything new, D8(e) is re-registered as: **the test pins the engine's own choice**
  (clone succeeds; `extractable:false` preserved; sign/verify work on the clone; `exportKey`
  still refuses at the extractable gate — minidom.js:8505-8512), and the Chrome-parity
  divergence is labeled **evidence-open** until the implementer produces a spec clause
  (WebCrypto CryptoKey serialization) or a real Chrome observation. The fix's mechanics are
  unchanged either way: the raw bytes must travel for the extractable case regardless.
- **(d) Replay-BROKEN-codec-first — adopted.** M0's ordering is amended: the kill-switch
  replay runs **before (or in parallel with) the codec fix**. The CryptoKey clone failure is
  a *predicted* halt (BROKEN-TODAY, verified end-to-end at minidom.js:8448/:9178-9180/
  :9255-9262/:8505-8507), so a pre-fix replay either (a) halts exactly there — converting the
  predicted halt into a **measured** one and validating the halt-list machinery on known
  ground truth at zero extra cost — or (b) doesn't, which is itself a finding about where the
  orchestrate's dependency graph actually sits. The fix then lands and the replay re-runs for
  the clean first halt-list. The kill-switch gets **more** evidence from the pre-fix replay
  (A8's construction, adopted); the week-1 claim is unaffected either way.

---

## Final design deltas

What changed from v2 (concise; the carried non-directive critic findings are included because
final.md is the implementable design doc and must not omit known landmines):

1. **New milestone M4.5** — the `clearance_vault` table (both lanes' SQLite session stores),
   mint/lookup/flush + synthetic-state tests; M6 shrinks to cross-session replay + sidecar
   + 01/04 integrations. First vault home in any milestone; directive 4(d)'s circularity
   resolved.
2. **Vault = sibling table to topic 04's records** (two seams: `agent_evidence` read at mint,
   agent write path at replay); the field-composition statement lands in both topics' finals;
   the unobservable-rotation contract splits lookup-time vs post-replay detection.
3. **Verdict table deflated**: H3/H4/H5/H6-v2 → PARTIAL-PROVEN with milestone exit
   conditions; "PROVEN (design; … pending)" becomes the required label shape.
4. **Verification-trail rule**: per-figure, only-what-was-re-derived, with agent attribution
   (the researcher's three round-2 corrections attributed to the researcher).
5. **θ pre-registration gains the politeness envelope**: 1 req/site cap (388/site ≈ 6.5 min;
   1,540/site ≈ 25.7 min at the ceiling), own-property-first staging, generated-traffic
   disclosure, target-protection abort, unsigned-traffic statement, measurement-basis line.
6. **M0 harness rules**: no-progress detector; hash-gated mock-sanity precondition;
   default-deny mock-origin egress allowlist (H7 allowlist scoped to live-issuance only);
   five-way mock-artifact taxonomy; CSP three-way scoping correction.
7. **crossOriginIsolated**: 06's honest-false adopted; the derive-from-headers one-liner
   struck (would fabricate true∧no-SAB on the archived page).
8. **ρ excludes engine-private lanes**; halt-list gains the third bucket (anti-probe
   telemetry, owner 12).
9. **D8(e) re-registered** engine-pinned, Chrome parity evidence-open.
10. **M0 ordering reversed**: replay the BROKEN codec first, then fix, then re-replay.
11. **Carried from critic B (one-liners, now in final.md):** the codec fix is pinned to the
    **scoped** shape (~40-80 LoC `instanceof CryptoKey` branches; the generic
    getOwnPropertyNames switch rejected — it changes wire output for URL/Event-class
    instances too), decode must `defineProperty` explicitly (the ctor path is structurally
    unavailable at decode), and the post-fix **key-material disclosure surface** is stated
    (a CryptoKey in a pushState state object puts raw key bytes into agent-visible
    `history_pushes`/postMessage — pre-fix they were silently dropped); **M2 must adopt
    topic 11's test-infra loopback exemption before the NetworkEngine reroute** (the Rust
    ip_filter blocks loopback by construction, ip_filter.rs:114 + `test_loopback_blocked`
    :402, no exemption knob — as written M2 would break the mock harness at network.rs:323);
    **the read view gains its honest challenge entry** ("returned: the interstitial in full;
    omitted: the protected target content — absent from this response; retrieve:
    `challenge.verdict.what_next`") plus its own stale-label fixes (read.py:184/:214's
    dormant "quickjs" labels); **milestone pricing splits** code from validation (M0-M3 ≈ 3
    weeks to code; the 6-site corpus and θ gate are externally gated on 01+06 persona
    stability and a clean-residential procurement dependency — the θ gate is placed
    explicitly after M2-Python and before the open-ended M4 investment, and its NO-GO keeps
    the detection+verdict lane while killing the active half); **M2 harvests into the current
    jar behind a minimal trait** — the topic-04-shaped adapter defers to M6 (04-gated
    already), avoiding a double write against an un-scored schema.
12. **Carried from critic A (one-liner):** the canvas halt-list class-1 entry carries all
    four probe facts (canned content-independence; toDataURL/getImageData pair incoherence;
    consecutive-call instability — two `toDataURL()` calls on an unchanged canvas return
    different strings; `toBlob` → null), and the fix direction is route-all-readbacks-
    through-the-R1-raster + deterministic persona dither — the M0/M4 halt-list generator
    consumes the amended entry, not the revision's one-fact version.

## Graveyard

v2 elements killed this round (one line each):

1. **The round-2 verdict-table flat "PROVEN" labels on H3/H4/H5/H6-v2** — the label layer
   out-ran each row's pre-registered prove criteria; replaced by PARTIAL-PROVEN + milestone
   exit conditions (C3).
2. **05-revision §R4's blanket "math re-derived independently" claim** — false for two printed
   figures (.625/.415 datacenter scores; the n≈19 fallback at α≈.53); replaced by per-figure
   attribution; the corrections themselves were the researcher's in-round work (C2).
3. **The v2 heavier-noise fallback as printed (n≈19, "GO iff ≥5")** — a test with α=.5346 on
   my own summation; killed in-round by the researcher (06 §M2), attribution now recorded;
   the replacement is the n=9 majority rule (α=.0489, power=.9511), with n=8 the minimal
   majority rule (α=.0273, power=.8862).
4. **The v2 datacenter-control scores .625/.415** — not derivable from any documented
   calibration (needs s_TLS=.70; the record has {.1,.8}); replaced by .565/.385 (coherent
   TLS) with the warmed sub-cell's "predicted ~0 clear" restated per-θ/model (researcher's
   correction, verified).
5. **05-revision halt-list class-4 "derive crossOriginIsolated from COOP/COEP headers"** —
   would fabricate `true∧no-SAB` on the archived challenge page; 06 owns the field at honest
   false (C6; my derivation).
6. **06-research-v2's "no third-party egress" (M0 replay) as an asserted fact** — the
   orchestrate prelude seeds absolute third-party origins and the CSP allow-lists them;
   replaced by the default-deny mock-origin allowlist (A1; my greps).
7. **06-research-v2's "No CSP enforcement exists in-engine (grep: 0 hits)"** — false for the
   static path (csp.py:124; runtime.py:1208/:1243); replaced by the three-way scoping
   (static-enforced / injected-unenforced / meta-ignored) (A4; my reads).
8. **The v2 M0 ordering "codec fix + D8 test first, then replay"** — forfeited the free
   empirical confirmation of the predicted codec halt; reversed to replay-BROKEN-first
   (A8, adopted).
9. **The v2 "per-site rate caps" placeholder and the abort-as-censoring framing** — no
   number, wrong emphasis; replaced by the quantified 1 req/s cap and the target-protection
   abort (C4/B8).
10. **H3-v2's ρ = A_ok/A as printed (unexcluded)** — engine-private host lanes overcounted
    conformance; folded into the hypothesis definition with the post-closure bucket (A7).
11. **D8(e)'s "Chrome throws DataCloneError" as carried fact** — uncited through two rounds;
    re-registered engine-pinned, Chrome parity evidence-open (B9).
12. **The v1 write-only-vault-without-a-store ("mint-and-record" with no substrate in any
    milestone)** — killed by the M4.5 store design; `vault_status` now has a home and a
    graduation sequence (B4, this revision).

## Final.md readiness statement

final.md will contain, in order:

1. **The lane architecture and honest verdict contract** — the H1-v2 state machine
   (terminal-response rule, unknown-value census, observed-vs-inferred labeling at 1-of-5),
   the six-state contract with `vault_status` on every verdict, the ok-predicate's six
   ledger-observable conjuncts on the `ingested_unverified` precedent, and the **PARTIAL-PROVEN
   verdict table** (directive 2's wording verbatim — no label stronger than its body).
2. **The milestone plan M0-M6 with M4.5 inserted** — M0 with the four harness rules and the
   replay-BROKEN-first ordering (directives 5, 7d); M1-M3 with the classifier wiring sites,
   the read-view entry, and the M3 exit test; **M4.5 = the vault store** (directive 1's
   schema, operations, contract, and composition statement verbatim); M4-M6 with the M2
   loopback-exemption prerequisite, the θ-gate placement, and the code-vs-validation pricing
   split.
3. **The θ pre-registration** — cells, decision rule (α=.001635/power=.999853), corrected
   figures (datacenter .565/.385; n=9 fallback), model pre-registration table, interleave
   controls, staged volumes, and **the politeness envelope** (directive 4's five lines +
   measurement basis, verbatim).
4. **H3-v2's amended ρ definition and the three-bucket halt-list taxonomy** (directive 7b),
   the five remediation-owner classes, crossOriginIsolated at honest-false with owner 06
   (directive 6), the D8(e) re-registration (7c), and the amended canvas class-1 entry.
5. **H6-v2's disclosure surface** — the `challenge` caps section, the page_unavailable entry,
   per-verdict disclosures, both lanes' wasm/SW/canvas/read-view manifest corrections.
6. **H7-v2's containment rules and the hash-verified artifact manifest** (7/7 sha256,
   unchanged from round 2 — reboot-proof).
7. **The verification trail under directive 3's rule** — per-figure, attributed.

**Every round-3 directive (1-7) is answered above and lands in final.md at the stated
location; every round-1 directive remains ANSWERED-VERIFIED (critic C's 11/11 audit, round 2).
Two parent actions are required for cross-topic coherence: (a) mirror the topic-04
field-composition statement (directive 1) into topic 04's final artifact; (b) confirm topic
06's final carries `crossOriginIsolated := false` with 05's halt-list residual pointer
consistent with directive 6. No experiment is required to close any directive — all seven
are text-and-schema fixes; the experiments they gate (M0 replay, corpus, θ sweep, first mint)
run after ACCEPT under the pre-registrations this revision completes.**

## Verification trail

This pass's own evidence (2026-11-30; zero remote fetches — repo code + the topic's archived
specimens only; windows ≤ ~40 lines; nothing re-fetched):

- **Inputs read fully:** 04-scores.md, 05-revision.md (1,031 lines, both chunks),
  06-research-v2.md, 07-critic-A-v2.md, 07-critic-B-v2.md, 07-critic-C-v2.md,
  08-scores-v2.md, WORKFLOW.md (round-2 role brief).
- **Code facts verified by my own reads/greps this pass (the directive-1 substrate and the
  directive-5 sites):** attestation.rs:28-46 (`CHROME_124_JA4` at :31; `CLEARANCE_COOKIE_NAMES`
  at :34-41 — the vault today is a name list, confirmed) and :595-616 (the
  `ingested_unverified` resume path with redacted secret values; `verify_clearance` as the
  existing context-pinned re-GET probe); shell.rs:1144-1156 (checkpoint persists the live
  cookie jar to SQLite — "saved to SQLite" note), :1215-1230 (state snapshots), :144-164 (the
  session-store CREATE TABLE block — the `clearance_vault` table's home), save_checkpoint at
  :361; profile.py:85-103 (`profile_dir/profile.sqlite`, `_init_sqlite` — the Python vault
  substrate); runtime.py:205-220 (the silent `resp.text if resp.status_code < 400 else ""`
  swallow at :213-214); runtime.rs:1040-1050 (the no-else `if let Some` fetch-failure silence
  at :1043-1047); ip_filter.rs:110-117 (loopback 127.0.0.0/8 in PRIVATE_V4) + `test_loopback_blocked`
  at :402; csp.py:120-138 (`script_source_allowed` — static-path CSP enforcement); session.py:
  274-278 (`self.network: NetworkEngine = DEFAULT_NETWORK_ENGINE` at :276) with zero
  `self.network.` call sites across session.py/read.py/fetch.py (my grep) — the M0 egress
  pin's "nothing stands between a runtime fetch and the network" premise.
- **Artifacts re-inspected (archived copies, no network):** orch.js head 4,500 B — the
  absolute-origin prelude seeds (`challenges.cloudflare.com`; URL-encoded
  `www.cloudflare.com`/`unbotnet.me`/`developers.cloudflare.com` — my grep, directive 5c's
  evidence); cf-head.txt line 28 — the nonce CSP with `connect-src 'self'
  https://challenges.cloudflare.com` (my read, directives 5c/6).
- **Cross-topic facts verified by my own reads:** 04/05-revision.md:60 (record format + key —
  no egress-IP/JA4 field, directive 1's composition premise), :12/:67 (three projections;
  agent_evidence includes http_only); 06/05-revision.md:99-111 (the crossOriginIsolated
  honest-false owner row + the halt-list-residual pairing, directive 6's adopted text);
  09/04-scores.md:29 (the 1 req/s per-host crawl norm vs the 20 req/s default, directive
  4(i)'s cap premise); 02-research.md:386-412 (the A3 config table — s_TLS ∈ {.1,.8} only;
  datacenter-at-E .510; directive 3's non-derivability premise).
- **Math re-derived this pass by direct computation (mine, nothing copied):**
  α(10,.10,≥5)=.001635; power(10,.90,≥5)=.999853; P(k=5)=.001488; α(19,.25,≥5)=.5346 (the
  killed fallback); α(10,.25,≥5)=.0781; α(15,.25,≥5)=.3135; **n=9 majority α=.0489/power=.9511;
  n=8 majority α=.0273/power=.8862; n=7 majority α=.0129/power=.7564; n=6,k*=4
  α=.0376/power=.8306**; u(1)=.6321 ⇒ stale .3679 at T_rot=T_exp; u(x)=.90 at x=.2146 ⇒
  T_rot ≥ 4.661·T_exp; u(10)=.1000; E[L]=29.69 min (T_rot=24 h) / 12.97 min (T_rot=15 min) at
  the UA4 placeholder; serve floor .105; C′ .410 single / .285 two-stage; **datacenter serve
  .565 fresh/.385 warmed (coherent) and .635/.455 (mismatch)** — .625 would require
  s_TLS=.70 (not in the record); per-site volumes 388 (matrix, ≈6.5 min at 1 req/s) and
  1,540 (refinement ceiling, ≈25.7 min); totals 2,328/9,240/11,550; d_max 20.67 bits
  (r=10⁷)/14.03 (r=10⁵)/gap 6.64; **24.99 @ 10 s (the corrected figure) vs 23.99 @ 5 s**;
  26.58-26.99 @ 30-40 s.
- **Figures carried, not re-derived this pass** (attribution per directive 3's rule): the
  archive's 7/7 sha256 matches (recomputed by critics B and C in round 2 and by the
  researcher; I read the manifest and relied on the archived copies' byte-level greps only);
  the binomial corrections' first derivation (researcher, 06 §M2/M4/M7; reproduced
  independently by critics A and C, and by me above); the M0 both-lanes replayability chain
  (researcher D1-v2; end-to-end re-verified by critics A and B; I spot-verified the four
  harness sites load-bearing for directive 5).
- **One discrepancy found and recorded (my own):** critic A's "n=7 fails (α=.0706)" prints
  the k*=4 threshold (P(Bin(7,.25)≥4)=.0706), not the majority threshold — under majority,
  n=7's α is .0129 and it fails on **power** (.7564 < .8). Critic A's conclusion (n=7 fails;
  n=8 is the minimal majority rule satisfying both constraints) holds on my summation either
  way; the final.md fallback is printed as n=9 (chosen for power headroom) with n=8 noted as
  the minimum.
- **Honesty notes:** no remote content fetched; the injection specimen was not re-decoded
  this pass (its two offset citations are carried from the researcher's and critics' verified
  decodes — nothing new rests on them); the only file created/modified this pass is
  `09-revision-final.md`; the repo is otherwise read-only. All seven directives are answered
  above; nothing was routed to graveyard.md for unanswerability (the Graveyard section lists
  v2 elements killed by this round, per the revision format).
