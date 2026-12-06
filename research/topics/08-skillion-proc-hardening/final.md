# FINAL — 08-skillion-proc-hardening: the skillion proc-lane hardening design (ACCEPTED)

**Verdict:** ACCEPT — 10-scores-v3: E 9 / F 9 / I 9 / N 9 / R 9 → **9.0** (threshold 8.0). Round 3 of 3.
**Chain:** 00-brief → 01-proposal → 02-research → 03-critic-{A,B,C} → 04-scores (7.0 REVISE) → 05-revision → 06-research-v2 → 07-critic-{A,B,C}-v2 → 08-scores-v2 (7.67 REVISE) → 09-revision-final → 10-scores-v3 (**9.0 ACCEPT**). Zero mechanism failures and zero false code claims across three adversarial rounds (final pass: ~30 independent working-tree checks, all passing).
**Severity anchor (held throughout):** the proc runner's RCE is **CRITICAL-latent, not live** — `run_skillion` is not page-reachable (no SharedSeam arm reaches it; verified), but the runner is `Command::new("sh").arg("-c")` over network-supplied program text (skillion.rs:1161-1162), which AGENTS.md:227 bans as an OS shell. Every design below is the condition under which the lane may exist at all.

---

## 1. The gate lattice and its reachability argument

The proc class is fail-closed: a proc skillion runs **iff** every link holds, in order, and the first failed link is the disclosed reason.

```
install:  manifest valid → signature verified → PIN (pinned_verified only; self-signed ≠ pin)
          → consent row exists for (name, version, sha256)
run:      pin re-verify → consent SELECT → session proc gate → binary allowlist →
          audit write-ahead (proc_start row; unwritable store ⇒ denied_audit_unavailable, NO child)
spawn:    argv-array exec (no shell), runner-owned cwd + env, JSON-pipe stdin ABI, wall_ms timeout
```

**Reachability, per mode.** The operator transitions O_pin (enroll), O_consent (record), O_gate (enable) are the only arcs into the enable state; the attacker model A′ (network + cross-origin JS + unauthenticated co-resident callers) contains none of them.
- *Serve-default:* `pin_set = 0` is structurally invariant — no channel reaches another process's in-memory store — so every proc install lands in the absorbing `denied_proc_unpinned` deny, disclosed at startup. Even a future remote `gate proc` arm cannot reach spawn without the install-side chain.
- *Serve-enabled (`--database`):* the reachable proc subgraph under A′ is `{install_pending} ∪ deny-sinks`; T2′ (the enable path) consumes O_pin + O_consent (local CLI ceremony against the store file) + the operator-scope token (O_gate), all minted operator-side.
- *Console:* the interactive prompt **is** the O_pin+O_consent transition — the operator's terminal is not in A′.
- *Corollary that survived every attack:* the lattice is closed under composition; no sequence of in-model actions reaches spawn without an operator transition. The lattice confines the **proc class**; js/wasm containment is §5 (a different, honestly weaker contract).

## 2. The mode matrix

| Mode | Operator | Store | Proc policy | Operator transitions |
|---|---|---|---|---|
| `dosh shell` (console) | present at a TTY | `--database` optional | interactive first-use TOFU **licit** | O_pin/O_consent interactive or CLI; O_gate via `GateCtx::privileged()` |
| `dosh serve` | none (detached) | today in-memory, no `--database` flag | **disabled by default + startup disclosure**; enable = `--database` (SQLite + WAL + `synchronous=FULL`) + CLI ceremony + operator-scope token | O_pin/O_consent via local CLI→store (0600 custody); O_gate = operator-scope token |
| `dosh mcp` (stdio) | launch line only | in-memory unless `--skillion-db` | consent = launch flags; no mid-session enrollment; `skx_*` proc tools never advertised while unavailable | O_shell-consent (launch line); O_pin/O_consent via CLI |
| Python serve | none | n/a | **no proc lane exists** — parity = tenants/uploads/docs/roots, stated | n/a |

The `--database` wiring (5 items, ~35-45 LOC): flag parse in the serve arm; **chmod 0600 before the WAL pragma** (SQLite's unix VFS creates `-wal`/`-shm` inheriting the main file's mode — chmod after ships world-readable sidecars; create via `OpenOptions::mode(0o600)` or disclose the 0644→chmod window); explicit `busy_timeout` in the store constructor (rusqlite 0.32.1 already sets 5000 ms at open — inner_connection.rs:119-123 — make it explicit, never silent; `SQLITE_BUSY` beyond it ⇒ honest error + retry disclosure); parent-dir creation 0700; pragmas `journal_mode=WAL` + `synchronous=FULL`. **MCP dispatch pins to `state.store`** — the throwaway `ShellStore::new(None)` at dispatch.rs:155-158 dies (matrix row 30).

## 3. Custody and pin ceremonies (normative)

**3.1 `custody_home()` — the named path.** The custody dir is **`<custody_home>/.dosh`**, a first-class member of the write-roots exclusion set X. Resolution: `$HOME` if set ∧ non-empty ∧ absolute; else `getpwuid(geteuid()).pw_dir`; **degenerate** (unset ∧ no passwd entry, empty, `/`, relative) ⇒ refuse to start any custody-dependent mode, exit non-zero, reason printed. The two in-repo fallback patterns are **banned** (graveyard): `""`-concatenation (daemon_client.rs:17-18 → `/.dosh/loom.sock`) and `/tmp` (lib.rs:116/:133) — both land outside X in exactly the HOME-less detached-serve deployment the enable path creates. Startup validation: created 0700 if absent; resolved dir must be **owned by the effective uid** and mode-no-broader-than-0700 (planted dir ⇒ loud refusal).

**3.2 Conditional mint + custody-write failure rule.** The token mint runs only in modes that need it (serve-with-proc: operator-scope O_gate token; token-configured serve: transport token). On custody-dir creation or write failure: **refuse to start that mode** — never a silent skip, never fail-open, never a swallowed mint. Proc-disabled tokenless serve is unaffected (no mint ⇒ no failure path ⇒ the default mode never regresses). The ceremony's writes obey the pair invariant: no pin row without attest, no attest without the row; a failed custody write is an honest enrollment refusal.

**3.3 TOFU enrollment that survives pre-planting.** Attest file `~/.dosh/skillion_enrolled` (0600; magic + checksum + pin fingerprint + nonce; strict validation, fail-closed). First-boot store-vs-attest consistency check: pin row without matching attest ⇒ proc disabled + loud disclosure. Rotation guard **inside the store API** (`INSERT … ON CONFLICT DO NOTHING` → `Err("pin already enrolled")`); rotation = separate revoke+enroll with proof-of-possession, audited. Enrollment via any socket is banned (kills the first-call-wins race at the channel). Ids: loom `token_hex(4)` → `token_hex(16)`; Rust session tokens CSPRNG (`ring` 0.17, in-tree).

**3.4 Informed TOFU — the prompt spec (one renderer; console + CLI ceremony).** The `[y/N]` decision is presented only after displaying: (1) the **argv template** — canonical argv with typed `${input.*}` holes, `argv[0]` highlighted (operator-allowlisted; the loudest possible diff row); (2) the **capability list**, each cap annotated with per-class semantics (js ⇒ "labeled"); (3) **cost/origins** — wall_ms, fuel, origins; (4) on version bump / re-consent, the **upgrade diff** (version, argv-sha256, argv template, caps, wall_ms, origins; `argv[0]` change flagged loudest). Display never skippable — scripted enrollment prints and requires explicit proceed; `--force` may skip the pause, never the display.

**3.5 Consent contract.** PK = **(name, version, artifact_sha256)** — matches the signed tuple exactly. **Revoke = tombstone** (`revoked_at` UPDATE + `consent_revoked` row), never DELETE; the run-time single SELECT distinguishes: row absent ⇒ `denied_proc_no_consent`; row present ∧ `revoked_at NOT NULL` ⇒ `denied_proc_consent_revoked` (error names the remediation). Re-consent = explicit operator UPSERT + `consent_re_enrolled` row. **Any version bump requires re-consent** (bumped version misses the old key ⇒ honest deny with remediation; the prompt shows the diff). Residual disclosed: a manifest-only change without a version bump runs under stale consent — version discipline is the author↔operator contract; optional hardening (store manifest sha256, flag drift) is optional.

**3.6 Pin-orphan disclosure contract.** Attest present, pin row absent (M4's (0,1) cell): **overwrite on enrollment, never refusal** (refusal = free permanent ceremony DoS for the pre-planting attacker). The disclosure prints the orphan's **pin fingerprint + nonce** — the only datum distinguishing store-wipe leftover (operator's old key) from attacker plant: `untrusted attest at <path> (pin fingerprint sha256:<first12>, nonce <n>); no pin row; overwritten by this enrollment`. Audit row `pin_orphan_overwritten` written **before** the overwrite (write-ahead: the planted file may be destroyed, the never-deleted ledger never is); the boot check writes deduped `pin_orphan_detected` per distinct (fingerprint, nonce). **Both processes check:** the server at startup (may be invisible to a detached operator) and the CLI ceremony at enroll time — the human deciding sees it in their own terminal.

## 4. argv-exec — the rules condition of the keep

The proc class is sanctioned by DOSH-SKILLION-ARCHITECTURE.md §6.3 **only** as a non-shell; the shipped `sh -c` violates every condition of its own sanction (JSON-pipe ABI, cwd jail, operator grant). Adjudication: **keep is licit ONLY with this section; if it is dropped, removal (R2) is the only rules-conformant option.**

- **Manifests** gain `runner.argv: Vec<String>` with typed `${input.*}` holes; `argv[0]` from the operator allowlist only, absolute path, never a hole; NUL in fills rejected.
- **sha256 + Ed25519 signature over the canonical argv serialization** — the exact bytes the runner interprets (post-migration signed tuple: name + version + canonical-argv-sha256).
- **Runner-owned cwd** (fresh temp dir per run; today the child inherits the server cwd) and **env** (`env_clear()` + minimal explicit set; manifests only request names from an operator-approved env allowlist, default ∅). §6.3's JSON-pipe ABI is the stdin contract.
- **`B_allowlist`**: a `skillion_config` row, default ∅, operator-extended, setuid statically denied. The language is `B_allowlist × schema-bounded args`, not POSIX shell — C1-C9 and `$(( ))` are inert bytes.
- **Legacy artifacts** (shell-string rows) ⇒ `denied_proc_legacy_artifact`, never a serde error. The disclosure at skillion.rs:1233 states the argv/allowlist model honestly.
- **Migration window is the cheapest possible** (verified): zero proc skillions in the wild; two `#[cfg(test)]` bodies rewrite. **Landing order: argv-exec lands in the same change as, or before, any lane-enable path — no intermediate state ships a reachable `sh -c` with an enable path live.**
- Residual stated: allowlisted binaries parse their own arguments (`curl --output`, `find -delete`) — allowlist minimality is the load-bearing operator decision; per-arg size bounds carried.

## 5. The capability grammar and the two-tier containment (M7, corrected)

**The closed 12-string broker grammar** (the shipped runner legalizes exactly 12 — skillion.rs:148-161): `dom.read | net.query | storage | cookies | image.decode | emit | log | snapshot | kv | on_delta => allow` (read-class, fuel-bounded in V8); `act => allow_actions`; `net.fetch => session.gate_network`; `_ => deny "denied_capability_unknown"`. The **pinned ∧ consented ∧ gate ∧ allowlisted-argv predicate lives in the proc runner arm and install** — never the broker, which never sees `"proc"` (runner.kind, not a cap). Tripwire: `design.harvest` (dom.read, net.query, image.decode, emit) still runs post-rewrite (matrix row 19).

**Two tiers, stated once (the round-2 one-tier scramble is dead):**
- **Tier 1 — session GATES** (`eval`/`wasm`/`network`/`action`): engine-realm state, cap-independent, enforced in-realm. The broker's `act` arm reaches the engine (`eval_bounded(..., allow_actions, ...)` → `set_action_allowed`: Rust atomic + JS gate); `net.fetch` reaches it via `configure_runtime` (session.rs:333-335), as do eval/wasm. Tier-1 strength = the T12-D1 lock.
- **Tier 2 — skillion CAPS**: **js = capability-LABELED, not capability-ENFORCED** (declarative; the broker checks only declared strings, so under-declaration is free — the inverted incentive is disclosed); **wasm = engine-enforced** for the 7 mapped caps + `on_delta`, inert-decorative for `storage`/`cookies`/`kv`/`net.fetch`; **proc = gated class, no caps**.

**The `globalThis.dosh` agent SDK is agent surface, not page surface** (verified verbatim in doshgentv8 lib.rs): `dosh.call(name, ...)` is a generic `__dispatchHost` dispatch primitive; `checkpoint`/`rewind`/`fork`/`batchRead` are engine-state verbs; `__dosh_step`, `__setControlRealm`, `__isControlRealm`, `__setCapabilityGate` (flips `_evalAllowed`/`_wasmAllowed` — deleting/restoring `globalThis.WebAssembly` — `_actionAllowed`, `_waasmCaps.*`) are public; `set_action_allowed`/`set_control_realm` are one JS call from undone (Rust atomic + eval of the public setter). Every js skillion runs with `control_realm=true` (skillion.rs:959). **T12-D1 line items gained:** remove the SDK from page reach (embedder-gated install or invocation-keyed wrappers), in **both lanes + the diverged venv copy**; pin the `__dosh_*` authority source; `__setCapabilityGate` flippability is its own finding (the in-realm action-gate checks in minidom are only as strong as that public setter). **Frozen-host-surface regression row:** post-pairing, page-realm `dosh.call("host_get_cookie")`, `dosh.fork()`, `__setCapabilityGate('action', true)`, `__setControlRealm(true)` must all fail/no-op. `host_get_cookie` origin scoping is **topic 04's** fix (§10); 08 owns the callable-exposure contract and the regression test that pins it.

**Containment claim language (pinned):** js/wasm = "no host-elevated authority beyond page semantics," **conditional on T12-D1 landing in both lanes + the venv copy + the `dosh.*` line item**. "Caps ∩ gates confines js/wasm" may not appear in any form. **Booked honesty surfaces:** the arch-doc's five false broker promises (:61/:71/:115/:163/:201) are rewritten to the per-class statement (js = labeled-not-enforced); `caps skillion_lane` gains `cap_semantics` (`labeled_not_enforced` / `engine_enforced(7)+inert(4)` / `gated_class_no_caps`); the de-coached proc deny names the first failed link, never an enabling instruction; corrupt rows report `unavailable+why`, never a builtin substitution; `skillion.learn` propagates failures.

## 6. The audit write contract

- **`record_audit` returns `Result`** — both swallow layers (poisoned-lock skip, `let _ = execute`) removed; stderr + a process-global `audit_write_failures` counter. Deny paths attempt the row but the deny is not contingent on it (never fail open); completion paths surface `audit_persisted: true|false`.
- **`run_id`** column pairs start/terminal rows. **Write-ahead `run_start` on ALL THREE runner classes** (js, wasm, proc — the arms already hold `&ShellStore`): a start row commits before execution; unwritable store ⇒ `denied_audit_unavailable`, no run, on every class. Terminal rows are **idempotent per `run_id`** (first writer wins — a racing timeout/drop pair cannot double-write).
- **The unified verdict enum** (closed grammar; the ledger's `verdict` column; cross-topic members land via the parent's registry, owning topic named):

```
ok | error | timeout_killed | spawn_failed | killed_on_disconnect | outcome_unknown |
denied_origin | denied_warrant_expired | denied_integrity | denied_capability |
denied_capability_unknown | denied_gate | denied_proc_gate | denied_signature |
denied_proc_unpinned | denied_proc_no_consent | denied_proc_consent_revoked |
denied_proc_legacy_artifact | denied_audit_unavailable |
consent_recorded | consent_revoked | consent_re_enrolled | pin_orphan_detected |
pin_orphan_overwritten | skillion_removed | mcp_refusal |
budget_exhausted | budget_exhausted_repeat | doc_fetch_timeout   /* topic-07 registry members */
```

  `spawn_failed` splits never-executed (ENOENT/EACCES/allowlist misconfig) from `error` (ran, non-zero). 07's H5′ no-ALTER-TABLE/"error"-verdict resolution is **superseded**; its `(String, usize)` refactor is absorbed into 08's terminal-row write (`timeout_killed` carries `bytes_out`).
- **Detector split at read time:** *id contiguity* (never-deleted AUTOINCREMENT ledger — zero `DELETE` exists) = insert integrity; a gap = the loud-counter/investigation class, **tamper semantics attach only here**. *`run_id` pairing* = outcome integrity, **classified, not alarmed**: in-flight if within the run's `wall_ms` bound (resolves interleaved concurrency), `killed_on_disconnect` if the Drop-guard row landed, `outcome_unknown` beyond budget with no terminal and no guard row. **A Drop-guard on the proc run** writes `killed_on_disconnect` (spawn_blocking, best-effort) — ordinary mid-run client disconnects never trip the tamper detector.
- **Durability:** proc-enabled modes run persistent stores (WAL + `synchronous=FULL` pinned — a NORMAL store converts the write-ahead gate into an advisory, matrix row 27). **Pricing, per-lane, disclosed (derived; falsifiable by bench):** one fsync per audit commit on every lane; ceiling ≈ 1/L_f — proc never fsync-bound (fork/exec dominates); NVMe/SSD-class js/wasm unaffected (~10³-10⁴ runs/s); **HDD-class js/wasm batch ~25-100 runs/s at 2 fsyncs/run** (start + terminal) — the exposed class, disclosed, with batch-commit and terminal-only as documented operator opt-outs, **never defaults**. The exhaustion attacker retains a **loud, disclosed, fail-closed proc-lane DoS** until the operator frees space (store on a separate volume/quota — deployment recommendation; `statvfs` advisory-only, its TOCTOU disclosed). Removals audited (`skillion_removed`); MCP consent refusals audited (`mcp_refusal`).

## 7. Transport auth retrofit + the break-list

- **Tokens:** startup-minted 256-bit server token (0600 custody file, conditional mint §3.2); per-session 128-bit CSPRNG attach tokens; scopes incl. `operator`; `ring` 0.17 in-tree (no new dep). Middleware: 401 on unauthenticated `/v1/*`; **any configured token authenticates the route class it holds — tenant tokens never authenticate admin surfaces** (the `/proc` fix below).
- **Break-list (the honesty mechanism):** client.rs/client.py Bearer support (~15/~10 LOC); 8 server.rs test fixtures; `AttachHandshake` gains the token field **and fails closed** (malformed first frame closes the socket — no session, registry count unchanged; today `from_str(&first).unwrap_or(...)` fails open); the daemon Unix-socket lane (0600) stated as covered; posture parity: mint-on-start mirrors into `cli.py serve`; the **docs family guarded** (`/docs` `/redoc` `/openapi.json` `/` leak today even in token mode — 404/401 in serve, matrix row 23).
- **WS upgrade predicate (composed rule, 08-owned):** allow iff **(Origin present ∧ exact-match allowlisted) ∨ (valid per-session token)**. Pages fail both; `dosh attach` (the no-Origin reconnect client, bin/dosh.rs:332+) passes via token — the loom/tmux pattern lives; local forgers fail both. Topic-12's reject-if-absent-Origin governs the tokenless class; the composition is stated once.
- **Creator-principal session scoping** (not redaction): `create_session` tags the slot with the authenticated principal; owners list full metadata; non-owners get counts, not ids; attach requires the per-session token; operator scope supervises. Mirrors the in-tree Python ownership precedent (tests/test_production_hardening.py:263-303).
- **MCP advertise-equals-dispatch:** tools/list reconciled with the dispatchable set (~16 advertised vs ~24 dispatchable today); unknown non-`browser_` names → `-32602` (the shell-executing `_` fallthrough dies); `browser_shell` behind `--allow-shell` on advertisement **and** dispatch, refusals audited, both lanes (mcp.py twin gated identically); `skx_*` step-4 booked as new build, proc `skx_*` never advertised while unavailable.
- **The `/proc/self/environ` sharp case (verified):** token mode lets **any tenant token** read `file_path:"/proc/self/environ"` via the upload route (middleware authenticates any configured token; `session.py` base64-reads arbitrary paths) → the entire `WR_TENANT_TOKENS` map + `WR_API_TOKEN` — cross-tenant → admin. **Fix:** `WR_UPLOAD_ROOT`/`WR_DOWNLOAD_ROOT` are **fail-closed** (unset in serve ⇒ route refuses 400); the root passes the same startup validation as write roots (§8), startup-loud on misconfiguration (`=/proc` ⇒ refuse startup); `x-tenant-id` → explicit 400 whenever supplied (tenant = f(token) only; the existing 403 rows stay green).

## 8. Write-roots: the ownership lattice (kills the `$HOME ∈ X` blanket)

Content-bearing write primitives (Rust `caps export` — the only exact-path primitive, `screenshot`, `video`/`video_sweep`; Python `download`) are bounded by server-configured roots R. **Prefix exclusions X (enumerated, inclusive — `p == x` denies):** the store file + `-wal`/`-shm`; the custody dir; the enumerated sourced-rc files (`~/.zshenv`, `~/.zprofile`, `~/.zlogin`, `~/.bash_profile`, `~/.bash_login`, `~/.profile` — exact paths via `custody_home()`, not the whole home); `/proc`-class namespaces. **Ownership rule per root (startup-enforced, loud):** exists-or-creatable; canonicalizes (realpath); **owned by the effective uid**; not group/world-writable; not sticky/world-writable class — **`/tmp`, `/var/tmp` rejected as roots**; no symlink chain escaping to another-uid; no intersection with X (bidirectional, inclusive). **Grant predicate:** `p` grantable iff ∃r ∈ R: p ∈ inclusive-descendants(r) ∧ p ∉ inclusive-descendants(X) ∧ realpath(p) stays within r (O_NOFOLLOW-class hardening). Residuals: roots remain content-trust boundaries (a root overlapping an unlisted sourced path reopens the url-vector chain — disclosed); degenerate home ⇒ non-empty roots refused (default-deny safe). Python parity: same rules, plus the Python store/journal in X. This closes the `~/.zshenv` plant chain (goto+export url vector) in both lanes; export fake-success fixed; the video denylist-vs-allowlist decision made explicit.

## 9. The 31-row acceptance matrix (the executable contract — pre-fix red, post-fix green)

| # | Test | Lane | Passes when |
|---|---|---|---|
| 1 | `proc_timeout_writes_verdict` | Rust | timeout pairs a `run_start` row with a `timeout_killed` terminal via `run_id` (the currently-red anchor test goes green structurally) |
| 2 | `proc_self_signed_install_refused` | Rust | integrity-only proc install → `denied_proc_unpinned` + Err (today's opposite-asserting test flips) |
| 3 | `proc_pinned_no_consent_refused` | Rust | pinned sig, no consent row → `denied_proc_no_consent` |
| 4 | `proc_gate_via_http_refused` | Rust | remote gate cannot enable; run → `denied_proc_gate` with the de-coached unavailable+why message |
| 5 | `v1_routes_require_token` | Rust | every `/v1/*` 401 without Authorization |
| 6 | `ws_origin_rejected` | Rust | browser-Origin upgrade refused before handshake |
| 7 | `ws_attach_requires_session_token` | Rust | handshake without per-session token closed |
| 8 | `mcp_unknown_tool_refused` | Rust | `tools/call {"name":"skillion.install"}` → `-32602` (today: executes) |
| 9 | `mcp_browser_shell_requires_flag` | Rust | without `--allow-shell`: consent error + audited refusal; advertised only with flag |
| 10 | `argv_no_metacharacter_effects` | Rust | all C1-C9 (+`$(( ))`) payloads spawn inert args; no side-effect file/process; legacy → `denied_proc_legacy_artifact` |
| 11 | `py_nonloopback_requires_token` | Python | serve on `0.0.0.0` without tokens exits 2 |
| 12 | `py_tenant_header_rejected` | Python | `x-tenant-id` → 400; token's tenant unchanged; existing 403 rows green |
| 13 | `py_upload_root_only` | Python | `file_path:"/etc/passwd"` → 400; root-internal path works |
| 14 | `py_download_root_only` | Python | `dest_dir:"/etc"` → 400 |
| 15 | `sessions_scoped_to_creator` | Rust | owner sees own sessions' metadata (enumerate-and-attach preserved); non-owner gets counts; attach requires token |
| 16 | `ws_handshake_fail_closed` | Rust | malformed first frame closes; no session; registry count unchanged |
| 17 | `legacy_proc_row_denied_at_run` | Rust | pre-fix integrity-only row + flag → denied at run (`denied_proc_no_consent`) |
| 18 | `consent_revoke_stops_run` | Rust | tombstoned consent → `denied_proc_consent_revoked` **before spawn**; no child, no fuel; revoke-then-re-consent runs again |
| 19 | `broker_closed_world_keeps_12_caps` | Rust | post-rewrite `design.harvest` still runs (the P3 regression tripwire) |
| 20 | `rust_dest_dir_root_only` (param: export/screenshot/video+sweep) | Rust | all write primitives refuse out-of-root destinations incl. goto-then-export; export failure honest |
| 21 | `audit_write_contract` (param: js/wasm/proc) | Rust | forced insert failure → loud; unwritable store → `denied_audit_unavailable`, no run, **every class**; id-gap detected on read |
| 22 | `serve_mode_proc_disabled_with_disclosure` | Rust | serve default discloses + caps shows unavailable+why; with `--database` + ceremony install/run succeed; store path excluded from roots |
| 23 | `py_docs_not_exposed_in_serve` | Python | `/docs` `/redoc` `/openapi.json` `/` → 404/401 in serve, both modes |
| 24 | `py_mcp_browser_shell_requires_flag` | Python | mcp.py browser_shell refuses without the consent flag |
| 25 | `py_upload_proc_env_refused` | Python | **tenant-token** `file_path:"/proc/self/environ"` → 400, no base64; `WR_UPLOAD_ROOT=/proc` → startup refuses |
| 26 | `pin_orphan_enrollment_overwrites_with_disclosure` | Rust | planted orphan + enrollment ⇒ overwrite succeeds, fingerprint printed in the operator's terminal, `pin_orphan_detected` + `pin_orphan_overwritten` rows exist (companion renamed to the 4-case attest semantics) |
| 27 | `store_pragmas_pinned` | Rust | post-`--database`: `journal_mode=wal` AND `synchronous=FULL`; a NORMAL-store proc run against a full disk **refuses** |
| 28 | `o_gate_token_presentation` | Rust | mint → 0600 custody file (X-member) → client Bearer → gated call passes; absent/wrong-scope token → denied; custody-write failure → startup refusal |
| 29 | `js_runner_realm_cleanup` | Rust | post-run (normal **and** throwing artifacts, try/finally): `globalThis.skillion`/`__skillion_emits`/`host_waasm_read_dom`/`host_waasm_emit` absent from the page realm |
| 30 | `mcp_browser_shell_uses_state_store` | Rust | `browser_shell`-routed skillion calls read `state.store`; the throwaway `ShellStore::new(None)` is gone; pre-consented rows visible to the MCP lane |
| 31 | `kill_on_disconnect_writes_terminal` | Rust | WS drop mid-run ⇒ start + `killed_on_disconnect` rows (guard failure ⇒ `outcome_unknown`); the id-contiguity detector stays quiet |

**Companion units (outside the 31):** corrupt-row honesty; `skillion.learn` propagation; loom id entropy (128-bit); attest-4-case first-boot; fork/engine-sync never re-arm the proc gate (session.rs:1448-1453/:333-335); frozen-host-surface regression (incl. the `dosh.*` SDK rows, §5); write-root startup validation (`/tmp` root refused); custody-dir creation/ownership check.

## 10. Cross-topic ownership table (one owner per shared line; the parent registers)

| Shared line | Owner | Consumers / one line each |
|---|---|---|
| Proc-runner verdict, `skillion_audit` schema, anchor test, verdict-enum registry | **08** | **07** consumes (budget verdicts via the registry; its H5′ no-ALTER-TABLE/"error" resolution superseded); the parent registers new members |
| `host_get_cookie` origin scoping | **04** (the store swap — H1-v2's js-projection) | **08** owns the callable-exposure contract + the frozen-host-surface regression test pinning the scoping; **12** — the origin-scoped callable rides 04's swap, not a D1-internal filter |
| WS upgrade predicate | **08** (transport-auth surface) | Composed rule §7; **12**'s reject-if-absent-Origin governs the tokenless class; 12's final.md references it |
| `AttachHandshake` wire struct | **08** (token field + fail-closed parsing) | **12**'s `role` field lands inside 08's change; role **semantics** (driver/mirror command-loop allowlist) are 12's; the role × token validation matrix is booked here |
| serve-mode `--database`/WAL/0600 wiring | **08** | **12** registered co-consumer (restart survival); one-PR consolidation acknowledged from the owner's side |
| The throwaway MCP store | **08** (matrix row 30) | **12**'s identical need satisfied by the same fix |

## 11. Pricing, acceptance conditions, disclosed residuals

**Price:** mode matrix + ceremony cluster ~400-500 LOC (subcommand routing ~150; prompt plumbing + console type-state ~60-100; store-API enroll/revoke/consent incl. tombstone/version key ~100; run-time SELECT + verdicts ~25; prompt renderer ~25-50); argv-exec ~140-160; auth retrofit ~300 + fixtures; write-roots ~60 + Python parity ~180-220; audit contract ~150 + matrix ~400 LOC of tests. **Topic total ~1,150-1,350 LOC, ~8-10 focused days.**

**Acceptance conditions (final.md is contingent on all five):**
1. The parent registers §10 (and the verdict-enum registry); topics 04/07/12 each carry their one-line acknowledgments.
2. Claim language pinned: containment = "no host-elevated authority beyond page semantics," conditional on T12-D1 in both lanes + the venv copy + the `dosh.*` line item; js caps = labeled-not-enforced everywhere; "caps ∩ gates confines js/wasm" never appears.
3. Landing order: argv-exec lands with, or before, any lane-enable path.
4. The 31-row matrix (as amended) is the executable acceptance contract — pre-red, post-green.
5. Honesty residuals disclosed, not hidden (below).

**Disclosed residuals:** the per-lane fsync ceilings (HDD-class js/wasm batch ~25-100 runs/s; derived, falsifiable by bench); the retained loud exhaustion-DoS with operator-side quota mitigation; same-version manifest-change consent residual; the 0644 open→chmod TOCTOU window (unless `OpenOptions::mode(0o600)` creation is taken); store-space deployment recommendation; macOS no-`/proc` disclosure (the Linux lane is where §7 binds); allowlist minimality as the operator's load-bearing decision. **Runbooks:** custody-write failure (fix dir/permissions or set HOME, restart, re-run ceremony); reinstall-lockout (revoke + re-enroll with proof-of-possession); pin-orphan disclosure (read the fingerprint: your old key ⇒ store wipe; unknown ⇒ attacker plant — investigate before proceeding).

**Graveyard:** 37 entries with causes of death in 05-revision.md and 09-revision-final.md — load-bearing deaths: `sh -c` as sanctioned keep (§4 conditionality); "natural" custody dir (§3.1); `$HOME ∈ X` (§8); hash-only consent (§3.4); revoke-as-DELETE (§3.5); proc-only write-ahead (§6); unpaired-start-as-tamper (§6); one-tier M7 (§5); "lane DoSes closed" (§6 — the fake-success register); topic-07's no-ALTER-TABLE resolution (§6/§10).

*Accepted by 10-scores-v3 (9.0). Design ready to implement against the 31-row matrix; the round cap (3 of 3) is closed ACCEPTED.*
