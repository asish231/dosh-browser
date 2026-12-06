# Critique C — 08-skillion-proc-hardening (v1)

**Stage:** S3 CRITIQUE · **Critic:** C (spec/rules/honesty) · **Inputs read in full:** 00-brief.md, 01-proposal.md, 02-research.md, plus independent code/spec verification (trail in §Verification trail).

---

## Attacks

### Attack 1 — The rules adjudication is missing: neither artifact cites AGENTS.md's OS-shell ban or the Skillion architecture doc that sanctions the proc lane

**Claim under attack.** 01-proposal.md §Internal reasoning §3.6: *"Just delete the proc runner.* Amputation removes a capability class the architecture deliberately reserved (the code comments describe it as opt-in Phase 5)"* — and R2 presents removal only as a UX-cost fallback. 02-research.md never mentions either governing document. Verified: `grep "AGENTS.md|OS shell|POSIX shell|browser terminal|DOSH-SKILLION-ARCHITECTURE"` over both files returns nothing except two incidental "POSIX shell grammar" mentions (01-proposal.md:38, :185). The topic hardened a lane without reading the lane's own specification or the project rule that most directly governs it.

**The attack.** The keep-vs-remove decision is a *rules* question, and the rules were never adjudicated. The two governing texts, read exactly:

- **AGENTS.md:227** (under "### Not yet invented / explicitly out of scope"): *"**OS shell** — never build one; this is a browser terminal, not a POSIX shell."* The ban is scoped to the *product surface*: the terminal the user/agent drives must not be a POSIX shell. It does not say "no subprocess may ever exist" — and AGENTS.md itself, in its Skillion Kernel row (AGENTS.md:222 region), lists *"js/wasm/proc runners"* as ✅ implemented, citing `DOSH-SKILLION-ARCHITECTURE.md`. So the two rules coexist by design: a *subprocess capability class* for signed extensions is sanctioned; a *POSIX shell as a product surface* is banned.
- **DOSH-SKILLION-ARCHITECTURE.md §6.3** (lines 145-160) — the sanction, and it is *conditional*: the proc runner is *"For languages that can't target WASM"*, *"Runs as a child process; the ONLY channel is a length-prefixed JSON pipe carrying the same syscall verbs. No inherited env, working dir jailed to the skillion's private dir."*, *"**Off by default.** Requires `proc_allowed` session gate + a valid Ed25519 signature + explicit per-skillion operator grant. Reported honestly as the weakest isolation lane"*, plus a supervision mode ("start/health/stop"). §12 closes: *"The `proc` runner is the only lane that leaves the sandbox, and it stays opt-in, signed, and audited — never the default."*

**The evidence (shipped runner vs its own sanction, each condition checkable):**

| §6.3 promise | Shipped code | Verdict |
|---|---|---|
| ONLY channel = JSON pipe carrying syscall verbs | `Command::new("sh").arg("-c").arg(&artifact_cmd)` (skillion.rs:1162-1163, research-verified) — the artifact is executed **as a POSIX shell program**; the JSON line on stdin (:1150-1156) is merely readable data | **Violated** — the child speaks the full shell language, not the syscall ABI |
| working dir jailed to the skillion's private dir | no `.current_dir()` at all — inherits the server cwd (research H2, verified) | **Violated** |
| explicit per-skillion operator grant | no grant mechanism exists; `set_operator_pubkey` has zero production callers (research stress #3) | **Violated** — the P2 consent row is this missing promise finally implemented |
| valid Ed25519 signature | self-signed passes as `valid:true, integrity_only_self_signed` (skillion.rs:236-241 — read directly this pass) | **Half-violated** — "valid" is crypto-validity, not the doc's authorization sense |
| no inherited env | `.env_clear()` + fixed PATH (:1165-1166) | **Met** |
| off by default / proc_allowed gate | `gate_proc_allowed=false` default, no production setter (session.rs:264; grep this pass: writes only :1407/:1428 behind `#[cfg(test)]` at :1281) | **Met** — by omission, not policy (research Counterexample 1) |
| supervision (start/health/stop) | no proc supervision command exists (shell.rs:104-111 command list) | **Absent** (minor) |

**Adjudication (the position the topic must adopt).** The proc *class* is sanctioned; the shipped *implementation* is out of conformance with its own sanction, and — this is the load-bearing point the proposal misses — **as shipped it IS an OS shell by the back door that AGENTS.md:227 bans**: `sh -c <attacker-authored string>` is a POSIX shell whose program text arrives over the network, no matter how many gates sit in front of it. The honest position is therefore not "keep-with-fail-closed vs remove" as a free choice: **keep is licit only if the lane stops being a shell.** H2's argv-array/allowlist design is what makes the keep legal — an argv-templated, operator-allowlisted lane *cannot express shell syntax* (C1–C9 are inert bytes; the research's `$(( ))` counterexample included), so it is a subprocess capability, not an OS shell. A lattice-closed `sh -c` lane would still be an OS shell, merely hard to reach. The fix contract must state this explicitly: **P1–P5 without H2 is rules-nonconformant; if H2 is deferred or dropped, R2 (removal) is the only AGENTS.md-conformant option.** The proposal presents H2 as a surface-reduction hypothesis and R2 as a UX fallback; the rules reading makes H2 mandatory for the keep decision.

**Severity: MAJOR.** The engineering destination is right, but the rules justification is absent, and without it a reviewer applying AGENTS.md:227 literally could justify either outcome; the doc contract must pin H2 as the condition of the keep.

---

### Attack 2 — The TOFU ceremony is transplanted from a distribution ecosystem this product does not have, and it silently bricks proc on 2 of 3 deployment modes

**Claim under attack.** 01-proposal.md §H1.5: the four-command ceremony (`dosh skillion keygen` → 0600 keyfile, `pin enroll`, `sign`, `consent`), with P4's console-only gate. 02-research.md Counterexample 4 and Discovery 2 document that serve/MCP modes run `ShellStore::new(None)` (in-memory; bin/dosh.rs:407/:418) and serve mode has no `--database` flag — *"under the proposal as written, P1 … would make proc installs permanently impossible on the network lane (fail-closed into a dead capability class — safe, but it should be a decision, not an accident)"* — but neither artifact derives what the ceremony should be for THIS product.

**The attack.** Two honesty defects:

**(a) The threat model the pin answers is mislabeled.** There is no skillion distribution channel: no marketplace, no registry, no third-party authors. The only built-in is `design.harvest` (wasm), installed by `skillion.learn` (shell.rs:2573-2576); the proposal itself concedes (H2.3) *"the only proc skillions installable today are attacker-authored ones"*. In a research-mode product with no distribution, "operator" means exactly one thing: **the human at the terminal who launched the process** — and the pin's honest function is not third-party *identity* but local *provenance*: proving an install entered via the operator's hands rather than the network surface. The §H1.5 ceremony (signing keys, refuse-to-rotate, store-review-style pinning) is a supply-chain ritual borrowed from the Chrome-extension model the architecture doc §1 explicitly rejects. The honest derivation for this product is a **first-install interactive TOFU prompt at the console**: on a proc `skillion.install` arriving via stdin, prompt `proc skillion <name> sha256=<…> signed by <pin_fingerprint>; no operator pin enrolled — enroll this key and record consent? [y/N]`. Because the console is the one surface the network attacker cannot drive (it is the operator's own terminal), interactive TOFU there is both honest and sufficient; the four-command ceremony remains available for scripted/server deployments. Neither artifact considers the interactive form; the proposal's own A-2 boundary (operator-local vs network) supports it.

**(b) No mode matrix was derived — and the ceremony quietly cannot function on two of three modes.** Derived from the code read this pass (bin/dosh.rs:283-300, :310-333, :398-431):

| Mode | Operator presence | Store today | Honest proc policy |
|---|---|---|---|
| `dosh shell` console (stdin) | **present at a TTY** | `--database` optional, else in-memory | Interactive first-use TOFU prompt licit at install (per (a)); P4 console-only `GateCtx` works as designed. Pin in an *in-memory* store is per-process — must be disclosed, and per Attack 4 the proc ledger requires persistence anyway |
| `dosh serve` (REST daemon, loopback, port flag only) | **none** — detached, no TTY | `ShellStore::new(None)`, no `--database` flag (bin/dosh.rs:407) | TOFU impossible → **proc disabled by default with a startup disclosure line** ("proc lane: DISABLED — no operator pin in this store; provision via `--skillion-db <path>` + `dosh skillion pin enroll --db <path>` and restart"). Enablement requires a new persistent-store option; without it P1 makes proc permanently uninstallable and nobody is told — the "decision, not an accident" the research demands is left unmade |
| `dosh mcp` (stdio, client-launched) | launch line only | `ShellStore::new(None)` (bin/dosh.rs:418) | Consent surface = the operator's own launch flags (H3.3's `--allow-shell` pattern generalized: `--skillion-db` + pre-consented rows); no mid-session enrollment; `skx_*` proc tools never advertised while the lane is unavailable (Attack 6) |
| `webresearch` serve (Python) | none | n/a | **No proc lane exists in Python** — parity here is tenants/hosts/uploads (Attack 5), not proc; the mode matrix must say so or the "parity" framing overpromises |

The research *found* the in-memory-store constraint but did not close it into a design decision; the proposal's H1.5 ceremony is unreachable by the server deployment it must govern. The honest position: keep-with-fail-closed **plus the mode matrix above**, with serve-mode proc-disabled-by-default stated in the caps/verdict surface (Attack 6), not discovered by the operator when the deny fires.

**Severity: MAJOR.**

---

### Attack 3 — Cross-topic D1 (page-realm trusted-event minting) perforates this topic's capability model: the skillion runners share the page's V8 context, so the broker is a tollbooth with a free road — and 02-research never checked

**Claim under attack.** 02-research.md H1's fix corrections treat broker∩gates as the containment mechanism (P3 relocation, closed-world match); the architecture doc §3 states *"the only thing a Skillion can do is make syscalls, each one brokered against its granted capabilities and the session gates. No ambient authority, in any language."* Topic 12's D1 (12-human-handshake-sidecar/02-research.md:148: *"page-realm JS can mint trusted events today … `Element.prototype.__nativeClick` (minidom.js:1367) and `global.__activateSelector` (:13596), `__typePath` (:13590) … are exposed, unauthenticated, callable from page scripts … promote to topic-08/05"*) — and this topic's research contains no examination of it.

**The attack — the question posed: can a PAGE drive a skillion run, i.e. is `run_skillion` reachable from page-realm JS today?** I checked the callable surface directly. **Answer: NO** — the Rust seam registry (runtime.rs:805-817: `host_parse_html`, `host_log`, `host_crypto_digest`, `host_crypto_subtle`, `host_get_cookie`, `host_set_cookie`, `host_post_message`, `host_fetch`, `host_load_module`, `host_ws_connect/send/send_binary/close`) contains **no skillion entry**; no JS callable reaches `execute_command`; `skillion.run` is reachable only from the three host transports. The proc spawn is not page-reachable today; that specific boundary holds. **But the adjacent finding is worse than the question, and it is inside this topic's blast radius:**

1. **The skillion js/wasm runners execute in the page's own runtime context.** Both arms call `session.get_or_create_runtime(&url)` (skillion.rs:929-934 js, :977-980 wasm) — the same V8 context that boots minidom.js (runtime.rs:24: `pub const MINIDOM_JS: &str = include_str!("../../webresearch/engine/minidom.js")`) and executes page scripts (session.rs:659). Topic 12's D1 therefore applies verbatim to skillion artifacts, both lanes: **a js skillion with `capabilities: []` and `allow_actions=false` can call `__activateSelector(sel, null, false, false, 1, false)` or `el.__nativeClick()` and act on the page with `isTrusted:true` and the occlusion gate bypassed — never touching the broker's `"act" => allow_actions` arm (skillion.rs:913-919).** The architecture doc's "no ambient authority, in any language" is false for the js class while D1 stands: the ambient authority is the shared context's public host lanes.
2. **The V8 capability gates are JS closure state with a public setter, defaulted open.** `_waasmCaps` defaults every capability to `true` (doshgentv8/core/src/lib.rs:783-795), `_actionAllowed` defaults `true` (:1215), and `globalThis.__setCapabilityGate` is callable by any script in the context (:920-935). The wasm runner's careful snapshot/set/restore (skillion.rs:1013-1023, :1066-1068) is a **JS-side TOCTOU**: any code in the context can flip gates between the broker's set and the call. And `eval_bounded`'s `control_realm=true` is decorative: `_controlRealm` is defined, set, and read (lib.rs:1214-1221) but **enforced nowhere** (grep: those three lines are the only references) — lib.rs:2089-2119 shows `control_realm` merely wraps the code in an IIFE. The doc §6.1's "isolated control realm" is a flag with no isolation behind it — doc-vs-code drift inside this topic's own scope.
3. **The host callable surface is ungated at dispatch and leaks the cookie jar past `secret_reveal`.** Page-realm JS (same context) can call `globalThis.__dispatchHost("host_get_cookie", …)` and receive the **entire session cookie jar** — the filter at runtime.rs:371-381 is expiry-only, no origin scoping, no gate check — while the shell refuses `cookies values=raw` without the `secret_reveal` gate (shell.rs:1015). `host_fetch` (host network position), `host_set_cookie`, and the ws ops are likewise dispatchable with **no caller-identity check** at lib.rs:440-470. The `secret_reveal` gate — the audit's N8 control — is bypassable by any page or js skillion that knows the global's name.
4. **02-research.md's Discovery section is silent on all of this.** It verified the proc arm's gates exhaustively but never asked whether the runner's *context* undermines the broker — even though topic 12's D1 explicitly named topic-08 as the promotion target, and both files predate this pass.

**Consolidated fix position (with topics 05/12).** Topic 08's P1–P5 are necessary but **not sufficient**; the topic's final contract must either (i) land with topic 12's D1 fix — host-lane invocation keys (a host-minted per-call token at `__activateSelector`/`__nativeClick`/`__typePath` **and** `__dispatchHost`), plus making `__setCapabilityGate` unreachable from page-context scripts, plus origin-scoping `host_get_cookie` — or (ii) run js/wasm skillion artifacts in a genuinely separate V8 context (what §6.1 already promises as the "isolated control realm"). Topic 05 depends on the same fix: its verified trusted-lane `MessageEvent … isTrusted:true, __trusted: __HOST_TOKEN` (topic-05 02-research.md:214) is only as honest as the invocation lanes that mint it. Without this pairing, this topic's final.md would advertise a containment ("caps ∩ gates, no ambient authority") that does not exist for the js/wasm classes — an honesty violation in the deliverable itself.

**Severity: MAJOR — escalating to BLOCKER for final.md acceptance** if the topic's fixed-machine theorem is presented as sufficient containment for the js/wasm capability classes. (The proc spawn unreachability theorem itself is unaffected; see What survives.)

---

### Attack 4 — The audit-ledger write contract is underived: "append-only row per call" is a promise, not a mechanism, and both the proposal and research leave it aspirational

**Claim under attack.** DOSH-SKILLION-ARCHITECTURE.md promises an *"append-only ledger row per call: who, caps used, bytes, fuel, verdict"* (§3, line 62) and *"one append-only row per call"* (§9, line 207). 01-proposal.md H5 fixes the timeout path and adds verdict vocabulary; 02-research.md Discovery 5 finds `record_audit` swallows insert failures (`let _ =` — and, read directly this pass, skillion.rs:704-721 wraps the whole body in `if let Ok(conn)`, so a **poisoned lock also silently skips**) and Discovery 2 finds the serve/MCP ledgers are in-memory ("restart wipes the evidence the ledger exists to hold"). Neither artifact derives the write contract.

**The attack.** Three distinct failure classes make the doc's promise false today: (1) paths that never call `record_audit` (the timeout kill — re-reproduced this pass: `cargo test --lib skillion::tests::test_proc_runner_wall_ms_timeout_kills_hanging_child -- --exact` → FAILED at the missing-`verdict:"error"` assertion); (2) insert/lock failures swallowed inside `record_audit`; (3) non-durability — an in-memory "append-only" ledger is append-only *until the process exits*, so H5's own claim that *"the ledger can answer 'was this proc run operator-authorized, by which pin, under which consent' for every row ever written"* is false on the network lanes (serve/MCP), which are precisely the lanes the threat model is about. The H5 fix (one `record_audit` before the `?`) patches class 1 for one path; classes 2 and 3 remain, and no contract is stated.

**What real accountable systems do (the pattern to adopt):**
- **Write-ahead logging** (PostgreSQL): the log record is written and flushed *before* the modification it describes is considered committed; a failed WAL write fails the transaction. The log precedes and **gates** the operation — not the reverse.
- **Linux kernel audit** `audit_failure` mode: value 2 directs the kernel to panic rather than continue executing with audit records being lost — fail-closed accountability as an explicit configuration contract.
- **Microsoft SQL Server Audit**: `ON_FAILURE = CONTINUE | SHUTDOWN | FAIL_INSTANCE` — the vendor ships *fail-the-system* as the strict option for audit-trail failure; "continue silently" is the disclosed weak option.

**Derived write contract for dosh (proc class — the accountability-critical class):**
1. `record_audit` returns `Result`; swallowed inserts/locks are banned. Minimum everywhere: stderr + a lost-row counter; **never** `let _ =` or `if let Ok` without an else.
2. **Write-ahead for proc:** a `proc_start` verdict row (who = pin fingerprint + consent id, caps, budget) is committed **before** the spawn; if it cannot be written, the run is refused with a new deny verdict `denied_audit_unavailable`. The terminal row (`ok`/`error`/`timeout_killed`) follows. This makes the timeout-kill honest **by construction** (the start row proves the run began even if the terminal row races the kill) and converts the currently-failing test from a patched `?` into a structural property. The start row needs a correlation id — a `run_id` column to pair rows; **this schema addition is absent from H5's schema list.**
3. **Durability precondition:** any mode with proc enabled must run on a persistent store (ties to Attack 2's mode matrix); the doc's "append-only" promise is only honest with `--database`/`--skillion-db` on the lane in question.
4. For js/wasm, fail-the-call on audit-write failure is the honest default under the repo's rule *"Never fake success — if a capability is missing, report 'unavailable and why'"* (WAASM-AGENTIC-WASM-PLAN.md:329); running unlogged is the silent-skip class the honesty rules ban. The caller-visible error must carry the audit failure (see Attack 6's shape).

**Severity: MAJOR.**

---

### Attack 5 — The tenant story: today's isolation is enforceable only against callers who don't know the header; and 02-research's "no auth tests exist" verification is factually WRONG — the test contract already promises isolation

**Claim under attack.** 01-proposal.md H4: *"the audit trail shows none exist today (`server.py` has no auth tests to break)"*; 02-research.md H4: *"**No auth tests exist:** grep of `webresearch/tests/` for `WR_API_TOKEN|x-tenant-id|WR_TENANT_TOKENS` → only `server.py` itself matches. The proposal's 'no auth tests to break' is verified."* And P4.2: *"delete the `x-tenant-id` trust."*

**The attack — two parts.**

**(a) The research's verification is disproven by a file it never looked in.** `tests/test_production_hardening.py:262-305` (`test_api_tenant_session_ownership_and_client_isolation`) sets `WR_TENANT_TOKENS`, creates a session as `token_alpha`, and asserts: *"Tenant Beta attempts to access Tenant Alpha's session -> MUST be 403 Forbidden!"* — 403 + "access denied" (lines 288-296), 403 on cross-tenant delete, 401 unauthenticated. The research grepped only `webresearch/tests/` and missed the top-level `tests/` directory. Consequences: (i) a load-bearing verification claim in 02-research is wrong; (ii) the fix has an **existing test contract to preserve**, not a green field — P4.2 must keep this test passing while adding the bypass rows; (iii) the test is what makes today's bypass a *contract violation* rather than a mere doc gap: the product already promises (in executable form) the isolation that `server.py:268-273` (`if header_tenant: tenant_id = header_tenant` — precedence over token-derived tenant, read directly this pass) silently voids for any caller that adds the header. The honest statement of today's state: **tenant isolation is decorative against any caller that sets `x-tenant-id`, enforced only against callers that don't** — the test passes because it never tries the header.

**(b) Does shipping P4.2 require a doc contract change? Derived answer — both yes and no, and the proposal decides neither:**
- **No removal-contract breakage:** no README or docs mention tenants at all (grep over README.md, docs/*.md, AGENTS.md: only AUDIT-FULL-2026-11-29.md:29 and AUDIT-SECURITY-2026-11-29.md:35-36 — the audit describing the bypass); no in-repo client sends `x-tenant-id` (grep: only server.py itself). The header is an *undocumented* trust root; deleting it **enforces** the existing test contract rather than changing it. The H4 framing "parity fix" understates it: this is contract enforcement.
- **Yes, an addition is required:** after P4.2, `WR_TENANT_TOKENS` becomes the *sole* tenant-derivation function and therefore load-bearing deployment surface with no documented semantics. The deployment docs must state: `tenant = f(token)` only; a tenant exists iff a token maps to it; `api_token` → `"default"`; sessions are partitioned per tenant (server.py:284-288 per-tenant HTTP clients; session.py:2967-2974 tenant-scoped lookup).
- **The proposal leaves the reject-vs-ignore decision unmade — and silently ignoring is itself an honesty defect.** A caller that relied on the header gets tenant=`default` and confusing 403/404s: a silent behavior change of exactly the class this repo bans. Per "never fake success" (WAASM-AGENTIC-WASM-PLAN.md:329) and rule 6's represent-don't-pretend (AGENTS.md:139-141), the honest behavior when tokens are configured is an **explicit 400**: `"x-tenant-id is not a trust root; tenant is derived from the API token"` — not silent acceptance-then-ignoring. The H5 matrix row `py_tenant_header_ignored` should assert this explicit rejection, and the existing test gains the spoofing rows.

**Severity: MAJOR** (a false verification claim in the research plus an unmade honesty decision in the proposal; the underlying fix direction survives — see What survives).

---

### Attack 6 — Caller-facing honesty for refused proc runs is missing: the caps manifest has no skillion section, and today's deny error actively coaches the re-arm attack

**Claim under attack.** The repo's own honesty apparatus: conversion protocol rule 6 — *"**Represent—not pretend—unsupported controls.** If mini-DOM cannot move a control, expose its structure, label, action requirements, and the missing capability. Never let an unavailable action appear successful."* (AGENTS.md:139-141), with the protocol's closing question *"What is still unavailable, and why?"* (AGENTS.md:152), implemented as the *"Capability manifest per page ('unavailable — and why')"* `caps` command (AGENTS.md:213). 01-proposal.md H5 makes the *ledger* honest but says nothing about what the **caller** (the LLM planning a task) sees; 02-research.md likewise.

**The attack.** Two caller-facing defects:

**(a) Today's deny error is an active misdirection.** skillion.rs:1127-1128 (read this pass): the refused run returns `"proc runner is disabled by default; enable gate 'proc_allowed' first"` — an error that (i) **teaches an unauthenticated remote caller the exact re-arm instruction**, i.e. it coaches the one-line match-arm commit the entire proposal exists to make survivable (research Counterexample 1); and (ii) is *false under the fixed design* — with P4, the gate cannot be enabled from any caller-reachable surface, so the message would lie about the remedy. Post-fix it must become the represent-not-pretend shape: `unavailable: proc lane closed (reasons: …)`, listing the first failed link (pin → consent → gate → allowlist), never an enabling instruction.

**(b) The caps manifest has no skillion section — verified this pass** (shell.rs:1581-1727): its fields are `url`, `counts`, `source`, `tabs`, `frames`, `dialogs_pending`, `page_unavailable`, `engine_gaps`, `note`. An agent planning work has **no way to discover the proc lane's availability before attempting a run**: it learns proc is closed only by calling and eating an error, burning turns — the exact waste the caps manifest exists to prevent, and the exact "unavailable action" rule 6 requires to be *represented*. The H5 matrix has no caller-representation row at all. **Specify the entry** (consistent with the existing `{capability, reason}` shape and with `list_skillions`'s `runner` field, skillion.rs:585-590):

```jsonc
"skillion_lane": {
  "runners": {
    "js":  { "available": true,  "reason": "" },
    "wasm": { "available": true,  "reason": "" },
    "proc": { "available": false,
              "reasons": ["no operator pin enrolled in this store",
                          "session proc gate not granted",
                          "binary not in operator allowlist: <bin>"] }
  },
  "installed": [ { "name": "...", "runner": "proc", "status": "unavailable+why" } ],
  "note": "proc lane is operator-gated (pin+consent+session gate+allowlist); see skillion.list"
}
```

with the determinism rule that `reasons` names the first failed link of the chain (or all, but fixed order), and the **MCP honesty rule from H3.3 extended to `skx_*` proc tools: never advertise a proc skillion whose lane is unavailable** — an advertised-but-inert tool entry is a pretend-available capability, the same violation H3.3 itself flags for `browser_shell`. This also composes with Attack 2's mode matrix: serve-mode's proc-disabled-by-default must be *represented* here (and in the startup disclosure), not discovered on first deny.

**Severity: MAJOR** (this is the topic's own honesty deliverable — the ledger is operator-facing; this is the caller-facing half — and both 01 and 02 omit it entirely).

---

### Attack 7 — Adjacent honesty bugs in the same surface the topic touches (verified, unclaimed by 01/02)

**Claim under attack.** The topic's scope is the skillion surface; two represent-not-pretend violations sit inside it unexamined:

1. **`list_skillions` silently masquerades a corrupt row as the built-in.** skillion.rs:583-584: `serde_json::from_str(&m_str).unwrap_or_else(|_| builtin_design_harvest_manifest())` — an unparsable stored manifest is *reported as* `design.harvest` (wasm, its description, its capabilities) in `skillion.list` output. A corrupted or tampered row pretends to be the trusted built-in: the display layer fabricates an identity the store does not contain. Under rule 6 this must be `{"name": <stored>, "runner": "unknown", "status": "unavailable+why: manifest unparsable"}`, never a substitution.
2. **`skillion.learn` swallows its own install result.** shell.rs:2576: `let _ = install_skillion(store, builtin_manifest, "", None);` — a failed built-in install reports success-shaped output (nothing), the same `let _ =` class as `record_audit` (Attack 4) and `caps export` (research Counterexample 8).

**Severity: MINOR** (small fixes, but they are honesty-rule violations inside the exact surface this topic ships, and they belong in the H5 matrix as rows).

---

## What survives

What I attacked and could not break — stated explicitly:

1. **The latent-not-live core verdict.** My own whole-crate grep confirms exactly 5 occurrences of `gate_proc_allowed` (session.rs:202 declaration, :264 default-false, skillion.rs:1126 read, :1407/:1428 writes) with both writes inside `#[cfg(test)]` (module boundary :1281, read directly). T4-closed-by-omission and the re-arm counterexample (one `gate` match arm converts latent→live) both survive re-derivation.
2. **The self-signed install acceptance.** `verify_ed25519_signature_with_pin`'s `_` arm (skillion.rs:236-241, read this pass) returns `valid:true, integrity_only_self_signed` — the brief's claim 1 and the M3 authorization≠integrity reading are correct and correctly evidenced.
3. **The timeout-test failure.** Independently re-executed this pass: FAILED at the same missing-verdict assertion. The root cause (`?` propagation before `record_audit`) is consistent with the code I read; the H5 minimal fix is sound (and Attack 4 strengthens it to write-ahead).
4. **The tenant bypass mechanics.** Read directly: server.py:268-273 header-precedence over token-derived tenant is real; H4's P4.2 direction (token-only derivation) is the correct fix — my attack is on the research's *verification claim* and the proposal's *unmade reject-vs-ignore decision*, not on the fix.
5. **`run_skillion` is NOT page-reachable today.** The seam registry (runtime.rs:805-817) has no skillion entry; no JS callable reaches `execute_command`. The specific new-proc-attack-path worry is disproven for today's code — the proc boundary's open side is the transports, which the topic already covers (Attack 3 concerns the js/wasm capability classes, not proc spawn reachability).
6. **The proc runner's shipped mitigations.** `.env_clear()`, fixed PATH, `kill_on_drop` (skillion.rs:1165-1170) match §6.3's "no inherited env" promise; the kill in the timeout test works (the disclosure, not the kill, is the bug).
7. **H2's language-reduction logic.** No counterexample exists in which argv-array exec re-interprets shell syntax — including the research's `$(( ))` addition to the class list; the fix removes the parser, so enumeration completeness is rhetorical (research's own honest note).
8. **The in-memory-store consequence chain.** bin/dosh.rs:407 (serve) and :418 (mcp) both `ShellStore::new(None)`; only `dosh shell --database` persists (bin/dosh.rs:287-289) — Discovery 2's facts are exact.

---

## Scoring inputs

| Dimension | Score | Justification |
|---|---|---|
| **Evidence (E)** | **7** | Code evidence is strong and independently re-verified (test re-run, whole-repo greps), but the spec layer is absent (AGENTS.md:227, DOSH-SKILLION-ARCHITECTURE.md §6.3 cited nowhere), the "no auth tests exist" verification is disproven (tests/test_production_hardening.py:262), and the V8-context-sharing question was never examined despite topic 12 naming this topic as D1's promotion target. |
| **Feasibility (F)** | **7** | The fix surface is correctly sized (one spawn site, one verifier, one ledger), but the ceremony cannot reach 2 of 3 deployment modes without new flags (`--skillion-db` on serve/mcp), the mode matrix is underived, and P4's console-only type-state plus the consent table plus the H3 token churn land together — the 2-3 day estimates ignore the serve-mode store work. |
| **Impact (I)** | **9** | Closes the audit's Tier-0 latent RCE chain, the unauthenticated transport trio, and the Python bypass; the reachability proof turns a contingent invariant into a checkable one; the H5 matrix is a real fix contract. |
| **Novelty/Honesty (N)** | **6** | The authorization≠integrity separation and consent-row design are genuinely good, but the topic's own honesty deliverables are missing or wrong: no rules adjudication (Attack 1), no caller-facing representation (Attack 6), an error message that coaches the re-arm (skillion.rs:1127), an underived audit write contract (Attack 4), and a ceremony transplanted from a distribution model that doesn't exist (Attack 2). |
| **Risk-fit (R)** | **6** | The re-arm argument is right and defense-in-depth is real, but the js/wasm classes' containment claim is perforated by the shared-context host lanes (Attack 3) — without the topic-12 pairing the final contract would overclaim confinement; legacy-row and in-memory-store edge cases are found but not closed into decisions. |

**Verdict input to S4: REVISE.** The proc lattice itself is sound and survives attack; the revision must (1) adjudicate AGENTS.md:227 and make H2 the explicit condition of the keep, (2) derive the mode matrix with serve-mode proc-disabled-by-default + `--skillion-db`, (3) add the topic-12 D1 pairing or a separate-context runner to the capability claims, (4) adopt the write-ahead audit contract for proc with `run_id`, (5) correct the tests/ verification error and decide reject-vs-ignore for `x-tenant-id`, (6) add the caps `skillion_lane` section + fix the deny error text + the MCP advertise-honesty rule.

---

## Verification trail

All checks performed this pass (read-only; repo untouched except this file). Working tree at `/Users/asishsharma/dosh-browser`.

1. **Read in full:** 00-brief.md (21 lines), 01-proposal.md (369 lines), 02-research.md (248 lines); research/WORKFLOW.md (loop contract).
2. **AGENTS.md:** sed 99-160 (conversion protocol; rule 6 at :139-141, closing questions at :152), sed 195-260 (caps row :213, Skillion Kernel row citing `DOSH-SKILLION-ARCHITECTURE.md`, **:227 "OS shell — never build one; this is a browser terminal, not a POSIX shell"**), grep honesty/silent (:156 "Be honest about these rather than working around them silently", :334 "Never drop controls silently").
3. **DOSH-SKILLION-ARCHITECTURE.md:** read 1-245 in full — §2 trust row (:44), §3 kernel diagram (:62 "append-only ledger row per call", :67 proc runner), §4 (:99 "a bash micro-server … need the proc runner"), §5 manifest (:119 sig "optional, required for proc"), **§6.3 (:145-160 proc promises incl. JSON-pipe-only channel, cwd jail, operator grant, weakest-lane honesty)**, §7 syscall surface (:166-178), §8 surfaces, **§9 (:207 "one append-only row per call")**, §12 (:239-240 "the proc runner is the only lane that leaves the sandbox … never the default").
4. **Topic 12 cross-reference:** 12-human-handshake-sidecar/02-research.md — H2 corollary DISPROVEN (:48-52), **D1 (:148 "page-realm JS can mint trusted events today … promote to topic-08/05")**, trail (:156 minidom.js sites).
5. **Topic 05 cross-reference:** 05-cloudflare-turnstile-lane/02-research.md — :214 (trusted `MessageEvent … __HOST_TOKEN`), :574 (runtime.rs:3,24 minidom embedded in V8).
6. **Independent greps/reads (Rust lane):** `gate_proc_allowed` whole-crate (5 hits, all verified above); skillion.rs:212-247 (`_` arm), :437-508 region per research, :576-591 (`list_skillions` — **:583-584 corrupt-row→builtin fallback**), :704-721 (`record_audit` — `if let Ok(conn)` + `let _ =`), :925-1010 (js arm — `get_or_create_runtime`, wrapper, `eval_bounded(…, true, allow_actions, &[])`), :1010-1123 (wasm arm — gate snapshot/set/restore, `host_waasm_read_dom/emit` installed on `globalThis`, not cleaned up), :1123-1135 (proc deny message **"enable gate 'proc_allowed' first"**), #[cfg(test)] at :1281, :1400-1410 (test body).
7. **Callable surface (the attack-3 core):** doshgentv8/core/src/lib.rs — :778-795 (`_waasmCaps` all-true defaults), :920-935 (`__setCapabilityGate`/`__getCapabilityGate` public), :945+ (`globalThis.waasm`), :987-1051 (per-cap gate checks + `host_waasm_*` dispatch), :1214-1221 (`_controlRealm` set/read, **enforced nowhere** — grep 3 refs), :1227-1239 (`dosh.call/act/emit`), :2089-2119 (`eval_bounded` — control_realm wraps in IIFE only), :440-470 (`dispatch_host` — no caller-identity check). runtime.rs — :24 (**MINIDOM_JS embeds webresearch/engine/minidom.js**), :371-381 (`host_get_cookie` returns full jar, expiry-only filter), :805-817 (seam registry — **no skillion entry**), session.rs:659 (page scripts through the same runtime). shell.rs:1015 (`cookies values=raw` gated by `secret_reveal`), :1581-1727 (caps manifest — **no skillion section**), :2573-2576 (`skillion.learn` `let _ =`).
8. **Mode facts:** bin/dosh.rs — :283-300 (`shell --database`), :310-333 (stdin console), :398-413 (`serve`: `ShellStore::new(None)`, 127.0.0.1, no --database/--host), :415-431 (`mcp`: stdio, `ShellStore::new(None)`).
9. **Python lane:** server.py:230-300 (WR_API_TOKEN default, WR_TENANT_TOKENS parsing, `tenant_isolation_middleware` — **:269-273 `if header_tenant: tenant_id = header_tenant`**, :284-288 per-tenant clients, :298 tenant-scoped lookup); session.py:2967-2974 per research. Grep tenant across README.md/docs/*.md/AGENTS.md → audit docs only; grep `x-tenant-id`/`WR_TENANT_TOKENS` across repo → server.py + **tests/test_production_hardening.py:264** (missed by 02-research).
10. **Test contract:** tests/test_production_hardening.py:262-305 read in full — cross-tenant 403 + "access denied" + 401 assertions; the header-bypass lane never tested.
11. **Rules text:** docs/WAASM-AGENTIC-WASM-PLAN.md:329 — *"Never fake success — if a capability is missing, report 'unavailable and why.'"*
12. **Test re-execution:** `cargo test --lib skillion::tests::test_proc_runner_wall_ms_timeout_kills_hanging_child -- --exact` (dosh-browser-core) → **FAILED** (0 passed, 1 failed) — independently reproduced, matching 02-research's report.
13. **Citation absence check:** grep over 01/02 for AGENTS.md / OS shell / POSIX shell / DOSH-SKILLION-ARCHITECTURE → no rules/spec citation exists in either artifact (only two incidental "POSIX shell grammar" mentions).

**Honesty disclosures:** (i) Attack 3's end-to-end exploit paths (page→`__dispatchHost("host_get_cookie")`, js-skillion→`__activateSelector`) are component-verified (globals present in shared context, no dispatch-side identity check, no enforcement of `_controlRealm`) but not executed as live exploits — no sessions were driven against a real page this pass; (ii) the `sh -c` sites and gate defaults were verified by reading, not by spawning processes; (iii) severity labels are judgments, not measurements; (iv) the only file modified is this `03-critic-C.md`.
