# Scores — 08-skillion-proc-hardening (v1 → verdict)

**Stage:** S4 SCORE | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules).

## Dimension table (critic inputs, 0–10)

| Dimension | A | B | C | Avg |
|---|---|---|---|---|
| Evidence | 7 | 7 | 7 | 7.00 |
| Feasibility | 6 | 6 | 7 | 6.33 |
| Impact | 9 | 8 | 9 | 8.67 |
| Novelty/Honesty | 7 | 8 | 6 | 7.00 |
| Risk-fit | 6 | 6 | 6 | 6.00 |
| **Critic total** | **7.0** | **7.0** | **7.0** | — |

**Overall: 7.0 → REVISE** (threshold 8.0; round-1 of 3).

## What survives
- **The latent-not-live verdict held under the strongest hunt**: critic A enumerated the skillion JS runner's full host-callable surface (13 SharedSeam arms + 8 `__dosh_*` engine arms — none reach Session fields, execute_command, or spawn). The RCE is latent; severity stays CRITICAL-latent.
- The deterministic-hijack correction (unauthenticated session enumeration), the argv-exec direction (zero proc skillions in the wild — cheapest possible fix window), the TOFU/mode-matrix skeleton, the timeout-test anchor (reproduced 3×), and the audit-contract direction.

## Revision directives (v2 MUST address all — BLOCKERs first)

1. **[BLOCKER — A6] The pin ceremony is structurally unreachable in serve mode.** The console is a separate process; server sessions live in the server process; `ShellStore::new(None)` is in-memory there (bin/dosh.rs:407) and serve mode has no `--database`. O_gate cannot be satisfied on the ONLY lane with network attackers. v2: serve mode ships **proc-disabled-by-default with startup disclosure** + the persistent-store wiring (the `--database` flag + WAL) as the path to enabling it — plus the mode matrix (console = interactive TOFU licit; serve = disabled default; MCP = launch-flag consent).
2. **[BLOCKER — B1] The closed-world broker as written breaks the flagship built-in.** P3's `"act"/"net.fetch"/dead-"proc"/_=>deny` would deny 10 of 12 legal capability strings — `design.harvest` declares 4 of them (`dom.read, net.query, image.decode, emit`, skillion.rs:421-426). v2 enumerates the full 12-string capability grammar and the per-capability default policy; the pinned∧consented predicate lives in the RUNNER arm (the research's own correction); the 14-case matrix gains a P3 regression tripwire row.
3. **[MAJOR — C3/A1] The js/wasm runner lane is the containment hole.** `run_skillion` is not page-reachable today, but the runners execute in the page's own V8 context — topic-12's exposed host lanes (`__nativeClick`/`__activateSelector`) let a zero-capability js skillion act with `isTrusted:true` and read the whole cookie jar (`host_get_cookie`). v2 pairs P1–P5 with topic-12's host-lane invocation keys (consolidated fix: embedder-private dispatch or self-destructing registration, both lanes: runtime.py:1495-1545, runtime.rs:1218-1295, step.rs:198-206, the diverged venv copy) — broker∩gates alone is NOT sufficient containment and final.md may not claim it is.
4. **[MAJOR — A4] The caps-export chain is stronger than stated.** Second injection vector (manifest `url` field — no eval needed); drive-by delivery lane is the WS (no preflight, no Origin, fail-open handshake); the fake-success bug enables blind username spray; JSON quoting provides the double-quote context for `$(…)`. v2: content-bearing write enumeration (caps export = the only exact-path primitive; video/sweep = denylist policy for arbitrary hosts), `~/.zshenv`-class targets, sourced-not-parsed preconditions, and the write-allowlist primitive (server-configured roots) as the structural fix.
5. **[MAJOR — A5/B] TOFU enrollment must survive pre-planting.** The pin file can be pre-planted via caps export BEFORE first enrollment; the rotation guard sits at the CLI while the store API keeps `INSERT OR REPLACE`; loom ids are 32-bit (`secrets.token_hex(4)`). v2: enrollment writes an attest file with restrictive perms + first-boot check, rotation guard moves INTO the store API, ids upgraded, and the threat-model self-contradiction (A-2 vs R4) resolved.
6. **[MAJOR — A3/B2] Session discovery is a designed feature — don't kill it, scope it.** Redacting `/v1/sessions` breaks the loom/tmux attach pattern. v2 adopts creator-principal scoping (mirroring the Python tenant-ownership tests that already exist — the "no auth tests" claim was wrong, tests/test_production_hardening.py:263-303), with the enumerate-and-attach feature preserved for owners.
7. **[MAJOR — B3] The MCP fallthrough fix must reconcile advertised vs dispatchable.** mcp.rs handles `browser_read`/`browser_goto` that `tools/list` never advertises (16 advertised vs ~21 dispatchable); `skx_*` step-4 is new build not a port (zero handlers); browser_shell consent refusals have no audit sink; `webresearch/mcp.py:229-231` keeps an ungated Python twin. v2: advertise-equals-dispatch (or explicit consent rows), the Python twin gated, the consent refusal audited.
8. **[MAJOR — B4] The auth retrofit break-list.** Rust `client.rs` AND Python `client.py` have zero token support (the audit found this); 8 server.rs tests + the WS handshake wire protocol change; Python `daemon_client` is actually a Unix-socket lane (0600, defensible but must be stated); the Rust-always-on vs Python-loopback posture asymmetry; `/docs` `/redoc` `/openapi.json` leak even in token mode (middleware guards only `/v1*` — server.py:227/255-266, cli.py:19 advertises /docs). `ring` 0.17 already in-tree → CSPRNG needs no new dep.
9. **[MAJOR — C1] The rules adjudication: keep is licit ONLY with H2.** AGENTS.md:227 bans OS shells; §6.3 sanctions proc conditionally (JSON-pipe ABI, cwd jail, operator grant) — the shipped runner violates nearly every condition. v2 carries: argv-exec + allowlist + cwd/env jail as the conformant keep-path; without them, removal is the only rules-conformant option. The lattice-closed `sh -c` is still an OS shell by the back door.
10. **[MAJOR — C4] The audit write contract.** `record_audit` swallow is two-layered (lock + insert) and attacker-reachable (500MiB-default `video_sweep` disk exhaustion silences the ledger). v2: `record_audit` returns Result, write-ahead `proc_start` row before spawn (refuse with `denied_audit_unavailable` if unwritable — the Linux `audit_failure=2` precedent), `run_id` correlation column, id-gap detection on read.
11. **[MAJOR — C5] Tenant fix enforces an existing test contract.** The 400-reject (not silent-ignore) of `x-tenant-id` + new `WR_TENANT_TOKENS` deployment docs; removal breaks no documented contract (the header is undocumented) and enforces the 403 the suite already promises.
12. **[MAJOR — C6/A7] Caps + the coaching error message.** The caps manifest has no skillion section (shell.rs:1581-1727); today's deny error coaches the re-arm attack ("enable gate 'proc_allowed' first"). v2: `skillion_lane` caps entry with unavailable+why, `list_skillions` corrupt-row fallback fixed, MCP advertise-honesty for `skx_*`, and the deny message de-coached.
13. **[MINOR — A2/B-matrix] Consent needs a run-time half** (`consent revoke` subcommand + the honest `denied_proc_consent_revoked` verdict — ~1-10µs SELECT against a ms-scale spawn); argv migration details (sha256 pin byte coverage post-migration, cwd/env ownership, legacy-artifact verdict); the 14-case matrix extended to 24 rows covering every new discovery.

## Verdict
**REVISE — round 1 of 3.** The severity anchor held (latent-not-live survived the runner-lane hunt) and Impact is the highest of any topic (8.67 — this is the RCE fix); the gaps are serve-mode reality (the ceremony can't reach the network-exposed lane), the broker grammar, and the topic-12 containment pairing.

*Scores reconciled by the parent from 03-critic-{A,B,C}.md. Next: 05-revision.md → re-enter S2 (research pass v2) → fresh critic round.*
