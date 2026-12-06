# Critique B — 05-cloudflare-turnstile-lane (v2)

Critic: B (feasibility/engineering), round 2. Inputs read fully: 04-scores.md (round-1
directives), 05-revision.md (v2 design, 1,031 lines), 06-research-v2.md (S2-v2 proof pass);
01/02 consulted for history only. Every load-bearing v2 claim below was re-verified against
the repo with my own greps/reads (windows ≤ 165 lines) and against the archived artifacts
(3 of 7 sha256 independently re-hashed, all match). Zero remote fetches; repo + archived
specimens only.

## Attacks

### 1. The CryptoKey codec fix is correctly sized ONLY in its scoped shape — and the revision leaves that shape unpinned while omitting a new disclosure surface the fix opens.

**Claim (05-revision directive 3; 06 H3-v2).** "M0's first work item is the codec fix + parity
test"; the fix is "a CryptoKey case in the W5 codec — encode `_raw`'s bytes… or a general
mechanism for registered engine classes with non-enumerable payload properties."

**Attack.** The two offered shapes differ by an order of magnitude in blast radius, and the
revision does not choose. The generic alternative — switching the W5 class encode from for-in
to `Object.getOwnPropertyNames` — changes wire output for every class instance with
non-enumerable own properties, not just CryptoKey: my grep finds two more such classes,
the URL-shaped wrapper (`minidom.js:4607-4629`, `search`/`origin`/`href` accessors defined
via `defineProperty(this, …)`) and `Event` (`:12286`, `isTrusted`). A generic switch reads
accessors on encode (side-effect/throw risk) and changes every class round-trip's payload —
for zero benefit to M0. The scoped shape is small and safe: an `instanceof CryptoKey` branch
in `__scEncode`'s class arm (~15–25 LoC) emitting `__wr_cls: [ctorName, cobj, rawHex]` —
additive, since decode reads only index 1 (`minidom.js:9253-9254`) — plus a CryptoKey branch
in decode that re-attaches via `Object.defineProperty(out, "_raw", {value, enumerable:false})`
(~10–20 LoC). Note decode MUST use defineProperty explicitly: `Object.create(Ctor.prototype)`
at `:9255` never invokes the constructor, so the ctor's `:8448` defineProperty never runs —
the v2 says "re-attach" but not that the ctor path is structurally unavailable. Consumer
enumeration (my greps): the codec serves (a) `global.structuredClone` (`:9295-9305`), (b)
history pushState/replaceState state objects (`:9340` `__structuredCloneEncode(state)` →
`__WR_PUSHED` `:9345` → host drain `runtime.py:1757-1765` `info["history_pushes"]` →
agent-visible → replay into a fresh ctx `session.py:520-521`), and (c) every postMessage /
MessagePort / frame-proxy / Worker wire payload (`__wrWireEncode` `:8774-8777`, callers
`:8964`, `:8981`, `:10419`, `:12929`, `:12958`, `:13063`). Pinned tests
(`tests/test_w5_structured_clone.py`, 184 lines, 7 tests — methods/getters/nested/cyclic/
unknown-class-degrade/plain-builtins/DOM-refused; **zero CryptoKey cases**, my grep;
plus `test_history_fidelity.py`, `test_port_string_contract.py`, `test_engine_apis.py`):
a SCOPED fix alters none of them; a GENERIC fix's effect on them is untested and untestable
without new pins. Wire compatibility: old-format payloads decode to keyless clones — today's
broken behavior, no regression. **What the v2 entirely misses:** post-fix, a CryptoKey placed
in a `pushState` state object puts its raw key bytes (hex) into `info["history_pushes"]` —
an agent-visible telemetry surface (`runtime.py:1757-1765`) — and into postMessage wire
strings. Pre-fix the bytes were silently dropped (accidentally safer). Under topic 04's own
framing ("the agent is the browser's principal") this disclosure is consistent — but it is a
new secret-material surface and the design must state it, not discover it in review.
**Evidence.** minidom.js:4607-4629, :8442-8448, :9178-9180, :9253-9267, :9295-9305, :9340-9345
(my reads); runtime.py:1757-1765, session.py:520-521 (my reads); tests/test_w5_structured_clone.py
(my read); 05-revision.md directive 3; 06-research-v2.md H3-v2.
**Severity: MAJOR** — the scoped fix is genuinely a week-1-sized item (~40–80 LoC + a ~200-line
D8 test), but round 3 must pin the scoped shape, note the ctor-path detail, and add the
key-material-disclosure statement.

### 2. The M0 "both lanes replay in week 1" claim is code-true, but the harness design omits three things it must state: the replay runs entirely UNGATED, the Rust knob is process-global, and no egress assertion bounds the untrusted 628 KB execution.

**Claim (06 D1-v2).** M0 needs no B1/B2 plumbing: the Python lane drains injected scripts
unconditionally; the Rust lane's gate is "an existing runtime knob"; the root-relative src
means "zero rewriting of the archived bytes."

**Attack.** All mechanically true — I verified the Python drain (`runtime.py:191-235`:
`curl_sync.get(urljoin(url, src))` unconditionally, availability check only, no policy gate),
the Rust env gate (`runtime.rs:982-989`, "1"/"true", default off; fresh 3 s client, 4 MB cap
`:1006-1011`; `drain_injected_scripts` eval-and-clear with no load/error dispatch,
`:1027-1055`), and the archived shell's root-relative src (my grep of artifacts/cf-full.html:
`.src = '/cdn-cgi/challenge-platform/h/g/orchestrate/precursor_interstitial/v1?ray=…'`).
But the harness design stops at "it runs" and never states what it runs WITHOUT:
(a) **The ungated irony must be stated, not just exploited.** The Python lane has a full SSRF
filter — `webresearch/engine/ip_filter.py` with its own loopback exemption
`WR_ALLOW_PRIVATE_IPS=1` (`:64-66`) — wired into a `NetworkEngine`
(`webresearch/network.py:63, :106-117`) that is assigned to every session
(`session.py:276`) and then **never called** (my grep: zero `self.network.` call sites; zero
`check_url` calls in `read.py`/`fetch.py`/`session.py`). So yes — no exemption is needed for
the localhost mock — but only because the Python replay executes with NO SSRF gate, NO rate
limit, NO robots check on either its page fetch or its engine fetches. Acceptable for a
loopback mock; the design must say so, because the same ungated paths are what B2's fix will
harden and the harness inherits them until then.
(b) **The Rust knob is process-global.** `WR_FETCH_EXTERNAL_SCRIPTS=1` enables external
injected-script fetch for EVERY page in the process, not the challenge origin — D1-v2's "no
code change needed" is true but the framing should disclose that the scoped challenge-origin
gate is M2, and until then any Rust replay run must not navigate real pages in the same
process.
(c) **No egress assertion.** The replay executes 628,503 B of untrusted VM bytecode whose
network behavior is the experiment. My census of the artifact finds 0 absolute
`https://challenges.cloudflare.com` URLs and 2 bare string mentions, so mock-origin
resolution is likely — but the design's "page, orchestrate-src, in-page fetch/XHR, and the
continuation POST all resolve to the mock origin" (06 H3-v2) is an ASSUMPTION about untrusted
code, and the harness can cheaply make it a checked invariant: assert every
`resource_requests`/ledger entry targets the mock origin, fail otherwise. Nowhere specified.
**Evidence.** runtime.py:191-235 (my read); runtime.rs:982-989, :1006-1011, :1027-1055 (my
read); webresearch/network.py:46-63, :106-117; webresearch/engine/ip_filter.py:64-66;
session.py:276 (my reads/greps); artifacts/cf-full.html (my grep); 06-research-v2.md D1-v2,
H3-v2.
**Severity: MAJOR** — three missing sentences/one assertion in the harness spec; M0's
feasibility itself SURVIVES (that is to the v2's credit).

### 3. M2 breaks the M0 harness: the NetworkEngine reroute sends the orchestrate fetch into a Rust SSRF filter that blocks loopback and has NO exemption — a sequencing landmine the milestone plan never sees.

**Claim (05-revision directive 1; M2).** M2-Rust reroutes `fetch_script_source` through
`NetworkEngine.fetch` "with session cookies and the full gate pipeline — SSRF ip_filter,
rate limiter, singleflight, cache, robots, ledger."

**Attack.** The mock harness M0 builds (and H6-v2's test plan depends on — "synthetic-state
unit tests + the archived shell") serves `cf-full.html` and `orch.js` from `http://localhost:P`.
The Rust ip_filter blocks loopback by construction: `ip_filter.rs:114` (`CidrV4 127.0.0.0/8`),
with the red test `test_loopback_blocked` at `:402-405` — and my grep finds **no env knob, no
exemption path** in `ip_filter.rs` (the Python knob `WR_ALLOW_PRIVATE_IPS` has no Rust
counterpart). This is exactly topic 11's round-1 finding (its 04-scores.md directive 13: "the
audit's own red tests prove no Rust loopback exemption exists — sequencing: test-infra
exemption → host_fetch gate fix → image lane"). Consequence: the moment M2 lands, every
mock-based replay/regression test on the Rust lane fails at `network.rs:323`
(`ip_filter.check_url`) — the lane's own acceptance substrate is broken by its own next
milestone. The fix is known and shared (topic 11 already sequences the test-infra exemption
as a prerequisite item), but 05's milestone plan (M0 wk 1 → M2 wk 2) does not carry it, and M2
is on the critical path for "every in-VM milestone."
**Evidence.** dosh-browser-core/src/ip_filter.rs:114, :402-405 (my grep/read);
network.rs:323; 05-revision.md directive 1 + M2; topic 11 04-scores.md directive 13;
06-research-v2.md (silent on the collision).
**Severity: MAJOR** — one work item (adopt or add the Rust loopback test-infra exemption
before M2) is all it takes, but the plan as written self-sabotages.

### 4. `vault_status` has no home: the "clearance vault" is a cookie-name list, not a store — directive 4(d) promises a write-only vault in v1 while the plan parks all vault work in externally-blocked M6, and the stale-detection keying is partially unobservable.

**Claim (05-revision directive 4; H5-v2 PROVEN).** Six states + "a mandatory `vault_status:
absent | valid | stale:<reason>` field on every challenge verdict"; "(d) … the vault ships
write-only: mint-and-record `(origin, proxy-URL, JA4/build, expiry…)` , refuse cross-key
replay (each forced rotation ⇒ `stale_clearance`)."

**Attack.** Where does the vault record live? Nowhere, in any milestone, at any fidelity.
My greps: the only "vault" tokens in `dosh-browser-core/src` are a test URL
(`runtime.rs:1892-1893`); attestation.rs's entire vault machinery is `CLEARANCE_COOKIE_NAMES`
(`:34-41`) — a name list scanned against the live jar by `inspect()` (`:165-178`,
`clearance_present_unverified` `:365-366`) — plus the resume path (`:595-608`) and the
`verify_clearance` re-GET probe (`:612-616`). No `(origin, egress-IP, JA4/build, expiry)`-
keyed record exists anywhere in the repo. Three consequences:
(i) **Directive 4(d) vs M6 is a live contradiction.** "Mint-and-record" requires a record
store; "refuse cross-key replay (each forced rotation ⇒ stale_clearance)" requires comparing
the current session's key against the mint record — no record, no detection, no stale
emission. Yet the milestone plan places "vault" exclusively in M6 ("externally blocked") —
so the v1 honest-verdict machinery directive 4(d) promises is in NO milestone before M6, and
M6's own text says v1 = "write-only vault + refuse-replay + stale_clearance," i.e. the same
unhomed store. Either the write-only record store ships in M2/M3 (it needs no external topic —
it is a table plus the M2 Set-Cookie harvest), or directive 4(d)'s answer is circular.
(ii) **The key cannot live in the "topic-04-shaped adapter."** 04's record format is
`{partition, name, value, domain, host_only, path, secure, http_only, same_site, expires,
created_at}` (its 05-revision.md:60) — **no egress-IP, no JA4/build field.** The adapter
covers the cookie read (presence + expiry via `agent_evidence` — that part of D4-v2 is sound)
but not the vault's key; the vault needs its own parallel record, which the composition
narrative ("the handoff is consistent from both sides") glosses.
(iii) **The stale reasons are only partially emit-able.** The v2 itself admits "today's
observable is the proxy URL; residential providers rotate exit IPs server-side." So
`stale:<reason>` can honestly emit proxy-URL mismatch and expiry — but the §5.1-relevant
failure (server-side exit-IP rotation behind the SAME proxy URL) is undetectable pre-replay:
the vault says `valid`, the replayed clearance fails the HMAC binding, and the contract has
no state for "context-valid-but-replay-failed." The design must enumerate the emit-able stale
reasons and disclose the invisible class, or implementers will invent unobservable reasons
and the state machine will misroute §5.1 binding failures into `needs_new_ip` — the exact
harmful rotation directive 4 exists to stop.
**Evidence.** attestation.rs:34-41, :165-178, :365-366, :595-616 (my reads);
grep "vault" over dosh-browser-core/src (2 hits, both a test URL — my grep);
04's 05-revision.md:60 (record fields); 05-revision.md directive 4(a)-(d) + M6;
06-research-v2.md H5-v2, D4-v2.
**Severity: BLOCKER** — this is the round-1 BLOCKER B3/C6's answer, and its central detection
state plus its v1 contract both rest on a store that exists in no milestone, with keying the
engine cannot fully observe. The fix is a specification task (name the store's substrate,
lifetime, and observable-key enumeration; place the write-only record in M2/M3; add the
replay-failed-despite-valid-key routing) — but round 3 cannot pass without it.

### 5. The classifier wiring is verified at both hook sites — but the body-marker channel false-positives on CSP allow-lists, and the read view (the agent's primary surface) has NO specified honest entry: the v2 fixes the caps manifest and leaves the read view/ACD silent.

**Claim (05-revision directive 4(c), 10; 06 H1-v2).** The cf-mitigated classifier wires at
"session.rs:650 / read.py:224-235"; H6-v2 specifies the disclosure surface ("the challenge
caps section… page_unavailable entry… per-verdict disclosures").

**Attack.** The wiring points check out (my reads): Rust `process_fetch_result`
(session.rs:648-652) has `FetchResult.headers` in scope (`fetch.rs:18`, public field) and
currently runs consent-dismiss + scripts only — no challenge classification; Python
read.py:224-235's 403 block sits beside `_try_resolve_datadome` with `result.headers` already
threaded (`:223`, `:232`). Two real holes:
(a) **The body-marker channel is a CSP-mention detector.** My grep of the archived shell:
`cf-turnstile`/`<iframe` = 0; `challenges.cloudflare.com` = exactly 1 — the CSP allow-list.
That single hit is what makes `detect_wall` (attestation.rs:74-76) fire on the precursor
shell — the same substring fires on ANY ordinary page whose CSP allow-lists the challenge
platform (common on sites embedding Turnstile in their own login forms). The six-state
contract defines `clean` = "detection absent, terminal 2xx" — such sites can never receive
`clean`, and the read view would report a challenge wall that does not exist. The state
machine must gate the wall verdict on the header classifier + terminal response + DOM shape,
never the body substring alone; un-pinned in v2.
(b) **The read view's honest entry is unspecified — and its own labels are stale.** AGENTS.md
rule 5 (:131-136) binds the read view ("report the total, what was returned, what was
omitted, and how to retrieve the rest. Silent truncation is a conversion failure"). The v2's
H6-v2 specifies the CAPS manifest only. The Python Page model (read.py:186-197:
view/chars/js_ran/targets/challenges/frames/captcha/acd/engine) has no wall/verdict field;
the "CAPTCHA OBJECT" extra fires only on `captcha.present` (:147-150) and the precursor shell
has no captcha markers — so today the read view returns the near-empty shell as a silent
"successful" read, and after M3 it will STILL do so unless the design adds a read-view entry.
Note also rule 5's total/returned/omitted shape does not fit challenge SUBSTITUTION: the
shell is returned in full (nothing truncated) — the protected content is absent from the
response, not paginated away. The honest entry is a new shape: "returned: the interstitial
in full; omitted: the protected target content — absent from this response; retrieve:
`challenge.verdict.what_next`." Nobody has specified it. And the read view carries its own
stale-manifest items the v2 never audited: a dormant `"quickjs"` fallback engine label
(read.py:184 — an engine banned at runtime.py:1) and a `read_live` docstring saying
"Fetch (+ QuickJS + frames)" (read.py:214) that contradicts the ban — the same
stale-entry class H6-v2 is fixing in the caps, found in the third surface.
**Evidence.** session.rs:648-652 + fetch.rs:18; read.py:147-150, :184, :214, :224-235 (my
reads); attestation.rs:74-76; artifacts/cf-full.html (my greps: 0 turnstile/iframe, 1
challenges.cloudflare.com); AGENTS.md:131-136; 05-revision.md directive 10; 06-research-v2.md
H1-v2, H6-v2.
**Severity: MAJOR** — the wiring is feasible; the contract's `clean` state and the agent-facing
honesty surface are half-specified. The read-view entry must be added to H6-v2's fix and the
marker vocabulary pinned to the header/DOM-shape gate.

### 6. The milestone plan conflates "code lands" with "prove criteria met": M1's validation corpus and the θ decision gate are externally blocked on topics whose round-2 outcomes are not in — and the 20-probe go/no-go that justifies building M2-M5 is scheduled NOWHERE.

**Claim (05-revision directive 11(c); 06 D5-v2).** "M0-M3 ≈ 3 weeks to a shippable
honest-detection lane"; M1 (wk 1-2) includes "probe corpus"; the persona rule (directive
11(b)) puts 06's derive-up + 01's TLS retarget BEFORE "05's stage-1 measurement cells."

**Attack.** Re-deriving the dependency graph against the topics' CURRENT states (my ls of the
topic folders + topic-01's 04-scores):
- **Topic 01 has NO revision artifact** — round-1 directives only. Its own directive 4 says
  the wreq migration is "honest serial timeline **3–4.5 weeks (not 1–2)**" AFTER its round-2,
  and directive 5 consolidates the persona at **Chrome 146** (owned by 06, consumed by 01) —
  which re-determines attestation.rs:30-31's Chrome-124 parity targets and, per 05's own
  directive 11(b), kills every vaulted clearance at the build change.
- The v2's persona-stability argument ("else the cells measure a persona in flux") applies
  with EQUAL force to M1's corpus — H1-v2's prove criterion is "6-site × ≥2-run × **both
  owned transports**," and signature stability across runs is a persona-stability property.
  The Rust side of that corpus would run on reqwest-rustls — the transport topic 01 will
  REPLACE — measuring state signatures on a dying persona, to be re-measured after the
  retarget.
- Therefore: M1-CODE (classifier, state machine, capture path — testable against synthetic
  states + the archived shell) is genuinely week 1-2; **M1-VALIDATION (the corpus, the prove
  criterion) is blocked on 01+06 landings that are ≥4-6 weeks out** (01's round 2 has not
  started). An M3 "shippable honest-detection lane" at week 3 ships with H1-v2 still PARTIAL
  (its own honest label) — the plan's "3 weeks" claim needs the split: 3 weeks to code,
  validation externally gated.
- **The θ decision gate is unscheduled.** H2-v2's 20-probe rule exists to decide "passive
  machinery worth building" — yet the milestone plan builds M2-M4 regardless and never
  places the experiment. It cannot run before M2-Python (proxied cells), a clean-residential
  provider (a procurement dependency never listed), and persona stability (01+06) — i.e. it
  is a week-5+ event. If the honest intent is "build M0-M1, run the gate, then build
  M2-M5," the plan must say so; as written, the go/no-go that H2-v2's pre-registration exists
  for has no milestone.
- M6's external blocks verified: 01 (proxies + stickiness — round 2 not started; the
  stickiness item is registered in 01's directives but unwritten), 04 (store rewrite —
  05-revision exists, round-2 un-scored), 12 (sidecar — round-2 research PROVEN in serve
  mode, but its 06-research-v2 shows the **MCP-mode hole**: `dosh mcp` has no HTTP server,
  "no sidecar exists there by construction" — 05's `handoff: "sidecar://device-hub/mirror"`
  must degrade to `null` in MCP mode, a boundary the v2's `handoff … | null` syntax allows
  but never scopes).
**Evidence.** ls of topics 01/04/06/12 (my check); topic-01 04-scores.md directives 4/5 + verdict
line ("05 stickiness, 06 version, 09 pool, 11 gating, 12 resume"); topic-12 06-research-v2.md
H1v2/MCP-mode findings; 05-revision.md M0-M6 + directive 11(b)/(c); 06-research-v2.md H1-v2
mechanism ("Rust: reqwest-rustls today, wreq-parity post-topic-01"), D5-v2.
**Severity: MAJOR** — the plan is not wrong about the code; it is wrong about what "shippable"
and "3 weeks" mean, and it leaves its own decision experiment unscheduled.

### 7. M2's "Set-Cookie harvest into the session jar behind a topic-04-shaped adapter" couples to an un-scored schema and contradicts itself in one clause.

**Claim (05-revision M2).** "Set-Cookie harvest into the session jar behind a topic-04-shaped
adapter."

**Attack.** "Into the session jar" (the current cookie seam) and "topic-04-shaped" (04's v2
record store, which REPLACES the jar seam with `{partition, name, value, domain, host_only,
path, secure, http_only, same_site, expires, created_at}` keyed on
`(partition, domain, host_only, path, name)`) are two different targets — 04's H1-v2 is a
designed-but-un-scored proposal (no round-2 research in its folder). Building the M2 adapter
against the un-scored shape risks writing it twice when 04's round 2 lands; building against
the jar risks the same at the M6 swap. The honest sequencing: M2 harvests into the CURRENT
jar behind a minimal trait; the topic-04-shaped adapter is deferred to M6, which is already
04-gated — the same forward-gating the vault uses (D4-v2).
**Evidence.** 05-revision.md M2; topic-04 05-revision.md:60 (record format); my ls of
04's folder (no 06-research-v2).
**Severity: MINOR** — a sequencing wording fix, not a break.

### 8. The staged volume budget (20 → 2,328 → ≤9,240) is arithmetically honest but operationally un-anchored: no rate-cap number, no own-property staging, no runner, no timeline, no consent line — without which the calibration is an abuse vector.

**Claim (05-revision directive 6 / H2-v2; 06 M6).** "Per-site rate caps" (twice, no value);
"the staged program is (i) 20 probes; (ii) 4 cells × 6 sites × 97 = 2,328; (iii) ≤9,240
refinement… All cells run through the owned transports."

**Attack.** The arithmetic re-derives (4×6×97 = 2,328; 4×6×385 = 9,240 — my check), and the
v2's own corrections (datacenter control scores, n≈19 → α≈.53 fallback) were needed and
right. What is missing is the operational protocol, and every missing line is cheap:
- **Rate cap: no number.** The repo's own norm is 1 req/s per host (topic 09's 04-scores
  directive 7: the CURRENT engine default is 20 req/s — "20× the 1 req/s per-host crawl
  norm" — and 09's politeness fix is itself an un-landed v2). At 1 req/s the whole matrix is
  2,328/6 ≈ 388 s/site ≈ 6.5 minutes; the refinement ceiling is 1,540/site ≈ 26 minutes.
  The cap costs nothing, so not pre-registering its number is unforced — and the probe
  program (Python lane) has NO rate limiter to lean on (topic 09's research: "no fetch GCRA
  in the Python lane" — my confirm-by-grep of agent.py's LLM-side-only limiters), so the cap
  must be implemented in the probe harness and pre-registered with its value and its
  crawl-delay/robots behavior.
- **No own-property staging.** The protocol-mechanics measurements — the cf-mitigated value
  census, cType states, T_exp/max-age capture, issuance telemetry, the caps disclosures — can
  run first against a Cloudflare zone the project controls (free tier): consented by
  construction, zero third-party load, and it validates the state machine before any external
  probe. Per-zone security settings mean an own zone CANNOT calibrate the third-party θ —
  say so explicitly; it sharpens exactly what needs third parties (θ discrimination + the
  serve-rate matrix) versus what does not (everything else).
- **No runner/timeline/consent posture.** Who executes up to 9,240 challenge-eliciting GETs
  against six third-party production properties, from what infrastructure (the C′ cell needs
  a clean-residential provider — a procurement dependency absent from every milestone), in
  what wall-clock window (the design's own interleave rule requires ONE window for θ-drift
  control — so this is a scheduled campaign, not background traffic)? The pre-registration
  carries abort-on-ban and probe-IP exclusion (good) but no statement of the measurement
  basis: GET-only, no credentials, no destructive actions, robots/crawl-delay respected,
  impersonation disclosed as the treatment variable, and a stated identification posture.
  Without those lines, a third party reading the pre-registration cannot distinguish polite
  measurement from a probe farm — which is precisely the honesty standard this topic set for
  itself elsewhere (the injection containment, the archive discipline).
**Evidence.** 05-revision.md H2-v2 + directive 6; 06-research-v2.md M6 (volumes re-derived);
topic-09 04-scores.md directive 7 + its 05-revision.md ("no fetch GCRA in the Python lane";
20 req/s defaults); my grep confirming no fetch-side limiter in webresearch.
**Severity: MAJOR** — the campaign is small enough that honesty is nearly free; its absence
from a pre-registration whose entire point is pre-honesty is a self-inconsistency round 3
must close.

### 9. D8(e)'s "Chrome throws DataCloneError" is carried uncited through two rounds — the "choose, assert, disclose" framing rests on an unverified behavioral claim.

**Claim (05-revision directive 3).** "The non-extractable divergence is pinned explicitly
(Chrome throws `DataCloneError`; this engine currently clones — choose, assert, disclose)."
Also 06 counterexample #8 ("non-extractable CryptoKey clones here vs Chrome's DataCloneError").

**Attack.** No spec section, no Chrome observation, and no repo test backs the claim that
Chrome refuses to structured-clone a non-extractable CryptoKey; the WebCrypto spec's
CryptoKey serializable/structured-clone story (which the repo's own WebAuthn-era docs never
engage) is the plausible contrary reading, and the engine's current behavior (clone preserves
`extractable:false` as an enumerable own prop while carrying `_raw`) matches the
clone-but-keep-unextractable shape. Under this program's evidence rules a load-bearing
behavioral claim carried across two rounds without a citation is exactly the drift the rubric
punishes. The fix's mechanics do not change either way (the raw bytes must travel for the
extractable case regardless); only the disclosed-divergence label depends on it — so D8(e)
should either cite the spec clause + a real Chrome observation, or be re-registered as
"engine behavior asserted; Chrome parity evidence-open," with the test pinning the engine's
own choice (clone, preserve extractable:false, sign works, exportKey still refuses).
**Evidence.** 05-revision.md directive 3; 06-research-v2.md counterexample #8; my greps (no
CryptoKey test anywhere in tests/; no spec citation in either artifact); minidom.js:8505-8512
(exportKey's extractable gate — my read).
**Severity: MINOR** — one case of one acceptance test; but it is the same class of
uncited-carry that round 1 killed in H1's over-verdict, and it should not survive round 3.

## What survives

- **The M0 kill-switch is real and week-1-sized.** Both lanes replay the archived challenge
  today: the Python drain is unconditional (runtime.py:191-235), the Rust gate is an env
  knob (runtime.rs:982-989), the shell's orchestrate src is root-relative (my grep of the
  archived shell), and the archived artifacts are hash-intact in-repo (3/7 independently
  re-hashed by me, all match the manifest). D1-v2's claim is verified — with the disclosure
  gaps in Attack 2.
- **The codec-broken-today chain is verified end-to-end** at the exact sites (ctor
  minidom.js:8442-8448; for-in encode :9178-9180; decode :9253-9267; subtle gates :8506+),
  and the fix in its scoped shape is small, wire-additive, and touches none of the pinned
  clone tests (no CryptoKey cases exist — my read of all 7 tests).
- **The classifier wiring points are real and header-capable** (session.rs:648-652 +
  fetch.rs:18; read.py:224-235 with headers threaded at :223/:232), and the ok-conjuncts are
  observable: `verify_clearance` (attestation.rs:612-616) is an existing context-pinned
  re-GET probe, and cache state is ledger-observable (`source: "cache"`, network.rs:389).
- **The six-state verdict shape is implementable** on the datadome template (datadome.rs:379-445
  — my read: no_document/clean/needs_new_ip/needs_human/ok in json! form) — with
  `vault_status` honestly `absent` until the Attack-4 store exists.
- **The evidence archive and injection discipline held**: zero remote fetches this round,
  the specimen is where the v2 says it is, and the v2's own three arithmetic corrections
  (datacenter control, n≈19 → α≈.53, 24.99-bit transposition) were needed, self-reported, and
  correct in direction.
- **The v2's self-found stale-manifest items are real** (my reads): shell.py:1291-1293
  over-claims toDataURL readback, shell.py:1305-1310 credits the dead fuel-metered
  interpreter — both belong in the H6 fix alongside shell.rs:1690-1692/:1713.
- **H1-v2's PARTIAL honesty stands**: my independent artifact greps confirm the 302→403 chain,
  `cf-mitigated: challenge` at line 27, zero 2xx, and 1-of-5 observed coverage.

## Scoring inputs

| Dimension | Score | Basis |
|---|---|---|
| Evidence | 8 | Nearly every load-bearing claim re-verified against code and artifacts (this critique independently confirmed ~25 of them); deductions: the vault store asserted without a seam audit (Attack 4), D8(e)'s uncited carry (Attack 9), the read-view surface never audited (Attack 5). |
| Feasibility | 7 | M0 verified feasible on both lanes; the codec fix correctly sized in its scoped shape; the classifier/verdict/caps code is real engineering on real seams — but the vault record store is unspecified (BLOCKER), M2 self-breaks the mock harness (Attack 3), and M1-validation + the θ gate are externally blocked while billed as week-1-3 (Attack 6). |
| Impact | 8 | Unchanged from round 1: the honest-detection + verdict lane unlocks the 6/16 blocked site class even on a kill-switch outcome; the state machine and caps disclosures generalize to the WAF program. |
| Novelty/Honesty | 7 | The pre-registration discipline, self-reported arithmetic corrections, and injection containment are genuine strengths; deductions: the probe campaign omits its own operational honesty lines (Attack 8), "both lanes today" presents a process-global env knob as if it were a scoped gate (Attack 2), and directive 4(d)'s write-only-vault promise is not backed by any scheduled store (Attack 4). |
| Risk-fit | 6 | Adapter coupling to an un-scored topic-04 schema (Attack 7); persona-flux scheduling risk acknowledged for cells but not the corpus (Attack 6); the codec fix's new key-material disclosure surface unstated (Attack 1); the CSP-mention false-positive channel in the wall vocabulary (Attack 5); the M2/mock ip_filter collision (Attack 3). |

**Critic-B total: 7.2 → REVISE.** The v2 answered round 1's three engineering BLOCKERs with
designs whose wiring points are real (that is why Feasibility is not lower) — but the
clearance-persistence answer (round 1's B3/C6) still has no storage substrate, the milestone
plan misprices its own external dependencies, and the probe pre-registration omits the
operational honesty lines it demands of everything else. All fixes are specification work a
single round-3 revision can land.

## Verification trail

**§V1 — Code re-verified by my own greps/reads this round (windows ≤ 165 lines):**
- `webresearch/engine/minidom.js`: :4607-4629 (URL accessors, non-enumerable own props);
  :8442-8448 (CryptoKey ctor, `_raw` non-enumerable); :8506-8512 (exportKey gate);
  :8774-8799 (`__wrWireEncode`/`wrsc` envelope); :9040-9150 (history-codec comment block,
  `__scEncode` head); :9150-9315 (class encode for-in :9178-9180; `__wr_cls` decode
  :9253-9267; `structuredClone` + finally :9295-9305); :9316-9350 (pushState →
  `__structuredCloneEncode` → `__WR_PUSHED`); grep `__scEncode|__wrWireEncode` call-site
  census (:8964, :8981, :10419, :12929, :12958, :13063); grep `defineProperty(this` (4 hits).
- `webresearch/engine/runtime.py`: :191-235 (`_drain_injected_scripts` — unconditional
  `curl_sync.get(urljoin(url, src))`, no policy gate); :1750-1795 (`__WR_PUSHED` drain →
  `info["history_pushes"]`); :1/:25 (QuickJS ban); grep `__structuredCloneDecode` (host seam).
- `webresearch/session.py`: :276 (`self.network = DEFAULT_NETWORK_ENGINE` — assigned, grep
  `self.network.` → **0 call sites**); :506-521 (history-state decode-back into fresh ctx);
  :1479-1490 (`_detect_wall` — login/OTP only, body-only).
- `webresearch/read.py`: :108-135 (build_acd wiring); :147-150 (CAPTCHA OBJECT gate);
  :184 (`"quickjs"` fallback label), :214 ("Fetch (+ QuickJS…)" docstring); :218-248 (403
  block + `_try_resolve_datadome` hook, headers threaded :223/:232); :186-197 (Page fields).
- `webresearch/network.py` + `webresearch/engine/ip_filter.py`: :46-63/:106-117 (IpFilter
  wiring), :64-66 (`WR_ALLOW_PRIVATE_IPS=1` loopback exemption); grep `check_url` in
  read.py/session.py/fetch.py → 0.
- `dosh-browser-core/src/runtime.rs`: :975-1060 (env gate :982-989; fresh 3 s client
  :1006-1011; `drain_injected_scripts` :1027-1055 — eval-and-clear, no events);
  :1892-1893 (the only "vault" tokens in core).
- `dosh-browser-core/src/attestation.rs`: :28-100 (CHROME_124 constants, CLEARANCE_COOKIE_NAMES
  :34-41, detect_wall body-only :72-92 — the `challenges.cloudflare.com` substring);
  :485-510 (handshake yield/mirror/resume); :595-616 (`ingested_unverified`, verify_clearance).
- `dosh-browser-core/src/datadome.rs`: :379-445 (verdict template shapes).
- `dosh-browser-core/src/session.rs` :633-680 (goto → process_fetch_result; headers in
  scope; no challenge classification today); `src/fetch.rs` :13-21 (FetchResult.headers
  public). `src/ip_filter.rs`: :114 (127.0.0.0/8), :402-405 (test_loopback_blocked), grep →
  **no exemption knob**. `src/shell.rs` :1705-1725 (count-keyed caps + static gaps).
- `webresearch/shell.py`: :1288-1312 (canvas/toDataURL evidence string; dead-interpreter
  wasm entry) — the v2's two new stale items confirmed.
- `dosh-browser-core/src/network.rs`: :323 (ip_filter.check_url), :383-389 (cache
  `source: "cache"` observable).
- `tests/test_w5_structured_clone.py` (read in full, 184 lines, 7 tests, 0 CryptoKey);
  grep `CryptoKey` tests/ → 0 files; codec-adjacent pins: test_history_fidelity.py,
  test_port_string_contract.py, test_engine_apis.py.

**§V2 — Artifacts (independent spot-checks):** artifacts/ contains exactly the 7 manifest
files; sha256 re-hashed orch.js (d2a65b4de171ffd3…), cf-full.html (f3abc64ad199cc71…),
cf-head.txt (81b70fb8e240a743…) — 3/3 match the 06 manifest. cf-head.txt: line 1 `HTTP/2 302`,
line 8 `location: /questions`, line 22 `HTTP/2 403`, line 27 `cf-mitigated: challenge`.
cf-full.html greps: `cf-turnstile|<iframe` = 0; `challenges.cloudflare.com` = 1 (CSP
allow-list); `.src = '/cdn-cgi/challenge-platform/h/g/orchestrate/precursor_interstitial/v1?ray=…'`
(root-relative); `cType: 'precursor_interstitial'`. orch.js: `https://challenges.cloudflare.com`
= 0; bare `challenges.cloudflare.com` = 2.

**§V3 — Cross-topic state reads:** ls of topics 01/04/06/09/11/12 (which round artifacts
exist); topic-01 04-scores.md directives 4-5 (wreq "3–4.5 weeks (not 1–2)"; persona 146
consolidation) + verdict cross-load line; topic-11 04-scores.md directive 13 ("no Rust
loopback exemption exists — sequencing: test-infra exemption → …"); topic-09 04-scores.md
directive 7 (1 req/s norm; 20 req/s default) + its 05-revision.md (no Python fetch GCRA);
topic-04 05-revision.md:60 (record format — no egress-IP/JA4 fields) + :12 (three
projections, agent_evidence includes http_only); topic-12 06-research-v2.md (H1v2-H5v2
verdicts; the MCP-mode "no sidecar exists there by construction" hole).

**§V4 — Honesty notes.** Zero remote fetches; repo code, docs, cross-topic artifacts, and
the topic's own archived specimens only. Volume arithmetic re-derived (4×6×97 = 2,328;
4×6×385 = 9,240; per-site 388/1,540; at 1 req/s ≈ 6.5/26 min). The only files touched this
round: this critique file. Read-only otherwise.
