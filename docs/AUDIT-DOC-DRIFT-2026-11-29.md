# Documentation Drift & Honesty Mismatch Audit — 2026-11-29

Companion to `docs/AUDIT-FULL-2026-11-29.md` §7. For a project whose brand is honesty, contradictory docs are a product defect. Where code and docs disagree, the CODE was verified and wins.

## Resolved by code (stale rows corrected)

| Claim in docs | Code truth | Evidence |
|---|---|---|
| AGENTS.md capability table: "no caret, plain text only"; roadmap "Caret + selection model… INVENT" | **Caret/Selection EXISTS** | `minidom.js:12681` `__caretOffsetOf`, `Document.getSelection` `:4134`, passing tests `tests/test_engine_apis.py:625` (`test_typing_lands_at_caret`, `assert got["caret"] == 4`) |
| AGENTS.md Layer-2 roadmap: "Real rAF frame clock (today: setTimeout shim) — INVENT" | **Real frame clock EXISTS** | `minidom.js:4463` `__rafQueue` ("L8: the real frame clock"), `:4455` |
| AGENTS.md header "36 shell commands" vs table "55" vs README "45" vs stale binary help "41" | **86 Rust** (asserted by its own test) / **76 Python** | `shell.rs:3437` `assert_eq!(COMMANDS.len(), 86)`; `from webresearch.shell import COMMANDS` → 76 |
| README "Rust core has no WebSocket client yet" | `ws.rs` implements RFC 6455 with binary frames delivered | `ws.rs:1-16`, `ws::tests::test_ws_roundtrip_text_binary_and_ledger` passes |
| Pruning doc marks WebGL/WebAudio/CSS-animations/floats "🟢 stubbed/pruned" | All four built for real | R2 WebGL framebuffer, M1 WebAudio graph, Phase-4 transitions, float regions |

## Still-open mismatches

1. **V8 version:** README badge "doshgentv8 (V8 15.9)" vs linked stock prebuilt `v8` 152.2.0 (**15.2**) — the 15.9 fork is hand-edited but NOT compiled (`doshgentv8/core/Cargo.toml:14` comment: fork "drops in later via RUSTY_V8_ARCHIVE"). `docs/DCP-PROTOCOL-AND-V8-UNIFIED-SHELL-PLAN.md` marks fork-dependent Phase 4 "[x]" and `docs/AGENTIC-PRUNING-CANDIDATES.md` describes "Patch 0010 fuel trap" as active — both describe an engine that does not exist yet (AGENTS.md:41-46 is the honest version).
2. **"Fingerprint parity" is Python-lane-only** (curl_cffi); the primary Rust lane is rustls. The claim's lane-scoping is omitted in AGENTS.md.
3. **Binary-WS row** in AGENTS.md completed-table is self-contradictory ("❌ Implementation exists, flagged as unimplemented"); the Rust lane actually delivers binary frames (test passes) — the Python lane still skips them, disclosed.
4. **Test counts** appear as 169, 189, 228, 251, 258, 874, 926, 1082 across docs with no canonical source. Current truth: Rust 310+10 failed; Python 1,193+2+8 skip+1 error; doshgentv8-core 51.
5. **Four cited audit docs don't exist:** `DOSH-CAPABILITY-REALITY-AUDIT.md`, `DOSH-BROWSER-REPO-RESEARCH.md`, `DOSH-SESSION-FINDINGS-EXACT.md`, `v8_lane/RESULTS.md` (referenced by AUDIT-REMEDIATION, STATE-WEAVE, master plan, AGENTIC-VERIFY-CLASSIFY).
6. **Lane authority flipped** in `docs/AGENTIC-NATIVE-CAPABILITY-MAP.md:383` ("Python = OFFICIAL PRODUCT") vs AGENTS.md:7/config.py ("Rust primary").
7. **WAASM plan header "IMPLEMENTED"** vs its own roadmap table listing phases 0–9 all "TODO".
8. **"95%+ passive clear"** (anti-bot spec §8) is an unmeasured aspiration vs the sweep's 6/16 blocked and ANBC RFC's own weight table.
9. **bfcache:** AGENTS.md "Not yet invented" bullet says "serviced via documented rebuild, not live heap" while the capability table + tests say S8 parked-live-ctx restore is DONE — the out-of-scope bullet is stale.
10. **Skills registry:** completed-table says ✅ (SHA-256 pinning) while Layer-5 roadmap says INVENT.
11. **`caps` manifest drift (live test failure):** `test_caps_reports_unavailable_capabilities` fails because the manifest no longer lists `canvas pixels` (it was built — R1) but still lists `caret/selection in editors` (which exists). The honesty layer drifts in both directions.
12. **Live projection divergence between lanes:** Python keeps example.com's 6 language translations, Rust drops them; the Rust reading model emitted the HN story list ~3x (duplicate blocks — token waste).
13. **Packaging/UX:** `.venv/bin/dosh` is the Python CLI script, not the Rust binary; no Linux aarch64 asset, no Docker, `cargo install --git` broken (unregistered `research_repos/` submodule URLs), not on PyPI, license research-only.

## Historical false-then-fixed claims (worth recording — proof the audit loop works)
- `net.rule` was decorative (rules appended to the ledger, never consulted — every "rule engine" claim false for real traffic; fixed 2026-11-08).
- `heap` returned hardcoded constants; `wasm` returned fake instances; `login` wrote plaintext credentials to `$TMP`; `act` was a silent no-op (Rust); `Session::fork` produced an empty runtime; `crypto.subtle.encrypt()` resolved an empty ArrayBuffer with no error. All fixed with tests.

## Recommended single-source-of-truth pass
1. Regenerate README from `config.py` + the real COMMANDS registry (86/76) + current test counts; badge "V8 15.2 (fork 15.9 pending compile)".
2. Reconcile the 5 stale AGENTS.md rows (caret, rAF, skills, bfcache, binary WS) to the completed tables.
3. Demote every fork-patch claim to "planned (Branch B, uncompiled)" until `build_native.sh` actually runs.
4. Fix the WAASM TODO table; retire or re-verify the pruning register.
5. Restore/replace the 4 missing cited audit docs; adopt PROJECT_REVIEW's capability-evidence matrix (capability, path, test, result, limitations, verification date) as the one status table.
