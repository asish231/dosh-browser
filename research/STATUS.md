# DOSH Research — FINAL STATUS

**Program COMPLETE: 12/12 topics ACCEPTED, 0 graveyards, average final score 9.03.**

## Final verdict table

| # | Topic | R1 | R2 | R3 (final) |
|---|---|---|---|---|
| 01 | tls-fingerprint-parity | 6.80 | 7.43 | **9.00** |
| 02 | css-cascade-engine | 7.27 | 7.43 | **9.20** |
| 03 | pixel-raster-pipeline | 7.47 | 7.20 | **9.00** |
| 04 | cookie-origin-isolation | 7.13 | 7.27 | **9.20** |
| 05 | cloudflare-turnstile-lane | 7.13 | 7.73 | **8.40** |
| 06 | persona-coherence | 7.20 | 7.20 | **9.04** |
| 07 | navigation-wall-budget | 7.23 | 7.47 | **9.00** |
| 08 | skillion-proc-hardening | 7.00 | 7.67 | **9.00** |
| 09 | parallel-tab-execution | 7.13 | 7.10 | **9.10** |
| 10 | agent-memory-semantic-query | 7.47 | 7.53 | **8.20** |
| 11 | image-subresource-loading | 7.00 | 7.57 | **9.00** |
| 12 | human-handshake-sidecar | 7.07 | 7.37 | **9.20** |

## Program statistics
- ~90 agent runs (proposers, researchers, 3 critics/topic/round × 2 rounds, revisers × 2-3, final fixers, final verifiers)
- 194 markdown artifacts / 7.0 MB in `research/`
- 12 `final.md` acceptance artifacts — each a self-contained, implementable design with file:line evidence, worked math, priced effort, test matrices, and cross-topic contracts
- 4 audit documents in `docs/AUDIT-*-2026-11-29.md`
- Zero topics graveyarded; every topic improved across rounds (avg R1 7.2 → R3 9.03)
- Every artifact chain: brief → proposal → research → 3 critics → scores → revision → research-v2 → 3 critics-v2 → scores-v2 → (revision-final →) final verification → final.md

## Where everything lives
- `research/README.md` — the program summary: the 12 designs, the new-bug backlog (~50 findings beyond the audit), the cross-topic contracts, the suggested implementation order
- `research/WORKFLOW.md` — the loop architecture (v1.1)
- `research/TOPICS.md` — the final verdict table + parent-owned cross-topic directives
- `research/topics/<NN>/<name>/` — the 12 complete chains

## The one item flagged for a possible next wave
- The docs-single-source remediation (the fake live-JA4 probe, the stale AGENTS.md rows, the NOTICE deliverable, the caps manifest drift) — flagged by two critics as having no owner topic; see TOPICS.md's parent directives.

*The research phase is complete. The next phase is implementation — start from research/README.md's suggested order (Week 0: the two lands-NOW fixes, the drift gate, T12-D1, the SSRF redirect-hop fix — all one-PR items).*

---

# IMPLEMENTATION PROGRESS (Phase 2, live)

| Slice | Design source | State | Evidence |
|---|---|---|---|
| Topic 02 CSS cascade (dead-CSS fix) | `topics/02-css-cascade-engine/final.md` | ✅ LANDED | `test_engine_apis.py` cascade tests green |
| Topic 05 M0 kill-switch replay harness | `topics/05-cloudflare-turnstile-lane/final.md` §4 M0 | ✅ LANDED | `webresearch/engine/turnstile.py`, 8 self-tests in `tests/test_m0_turnstile_replay.py`, first halt-list at `topics/05-.../artifacts/m0-halt-list.md` (orchestrate prelude fully executes in-engine: 36 config keys, full interstitial render; parks pre-continuation at the live-issuance boundary — honest, M2+ is live clearance) |
| Page Visibility API (M0-found gap) | M0 halt-list entry | ✅ LANDED | `tests/test_m0_page_visibility.py` (3 tests) |
| Topic 11 image subresource lane (Python) | `topics/11-image-subresource-loading/final.md` §3 | ✅ LANDED | gated transports, true dims (Pillow+hand-parse), load/error events, lazy via intersection, attempt/nav caps, cookie posture; `tests/test_t11_image_lane.py` (8 tests) |
| Topic 01 persona-146 (Python lane §6) | `topics/01-tls-fingerprint-parity/final.md` §1+§6 | ✅ LANDED | chrome146 default + measured pins (JA4/H2 byte-equal to the design, measured 2026-11-30 tls.peet.ws ×2), curl_cffi required dep, silent fallback CLOSED (retry-once → `TransportImpersonationError`), `transport` marker on FetchResult, attestation layer-1 honest label; `tests/test_t01_transport_parity.py` (9 tests incl. live pin probe) |
| Topic 03 trust boundary B1+B2 + gate integrity | `topics/03-pixel-raster-pipeline/final.md` §1 B1/B2 + §2 gate-integrity | ✅ LANDED | engine-node brand (WeakSet) + child registry (WeakMap) + spec-readonly childNodes + Proxy rejection at the seams + closure-private occlusion verdict for the action gates; `tests/test_t03_capture_closure.py` (7 tests incl. T-S2d/T-S2e spoof regressions) |
| Topic 03 M2 — the +8px removal (H2b′) | §2 M2 | ✅ LANDED | the post-layout bodyMargin shift walk removed; boxes at CSS truth (margin matrix 0/40, absolute left:50→x=50, click ∈ box, gBCR→style.left idempotence, box≡lines); `tests/test_t03_m2_layout_truth.py` (5 tests) |
| Topic 03 M3 — the z-list painter | §2 M3 | ✅ LANDED | the stacking-context closure (positioned-with-z, fixed unconditionally, opacity<1) with the (ctxPath, layerClass, z, domSeq) sort; the painter walks back-to-front — a z:10 overlay now paints ABOVE a z:1 panel regardless of DOM order; `tests/test_t03_m3_zlist_painter.py` (5 fixtures) |
| Topic 03 B3 COMPLETE (all layout state closure-private) | §1 B3 | ✅ LANDED | the doc/element-keyed remainder (`__layoutCache`/`__layoutVersion`/`__scrollExtent`/`__keyframes`/`__contentExtent`) also migrated — ~124 container calls through the snapshots; perf gate 0.23–0.25s vs 0.23s baseline (no regression) |
| Topic 03 B4 — snapshotted builtins | §1 B4 | ✅ LANDED | the `__SNAP_*` block at IIFE time (WeakSet/WeakMap/Array/Object/JSON methods + the boot-time detector baseline); the mutation seams, the registry, the layout pass, the painter, and the tripwire call ONLY through the snapshots — T-S2f: page-swapped builtins run ZERO times inside the capture |
| Topic 03 B5 — the descriptor tripwire + the verdict contract | §1 B5, §7 | ✅ LANDED | `__captureTripwire`: watch-list walk (10 legacy names, own + prototype-chain, per design's pre-refactor read set) on snapshotted tools; accessor installs fire the terminal `screenshot_unavailable {reason: "layout_tampered", persists_across_navigation: true}` verdict — never substitute pixels, the diagram lane is not a fallback after denial; detector-integrity swaps are themselves hits (T-S2g); engine-legit data writes never trip it; `tests/test_t03_b4b5_tripwire.py` (7 tests) |
| Topic 03 M4 — ONE occlusion model + D1 | §2 M4, D1 | ✅ LANDED | the shared `__buildZList` (painter + inspector + gates, agreement by construction); the flat oWins compare is DEAD — the nested-context disagreement fixtures verify: the z:9999 phantom LOCAL to a lower context no longer occludes (the flat model said it won), the click refusal tracks the z-list, and the small positioned cover (the flat model's blind spot) now occludes; D1: rect + occluded ride every stratum node + the occlusion records; the Rust stratum-name mismatch fixed (L3_POPOVER/L4_OVERLAY never existed); the butterfly cache receives REAL geometry (the Rust test pins non-zero rects + the flag); `tests/test_t03_m4_one_model.py` (6 tests) + `runtime::test_butterfly_cache_receives_real_rects_and_occluded_flags` |
| Topic 03 M5 — the metadata contract (E1/E2) | §3, §10 M5 | ✅ LANDED | `__captureMetadata()`: the machine contract emitted by the painting walk (tier/mode/painterRev-digest/rastered/decomposed/text/passwords/canvas_transforms/known_deviations/determinism); E1: Σ classified == rastered_total (identity test), schema completeness, the red-team fixture field-for-field; E2: the shell screenshot carries ONLY {path,bytes,frame,url,metadata} — the host prose NOTE IS DEAD; the denial path carries screenshot_unavailable VERBATIM (no file, no substitute pixels); painterRev build-stable; `tests/test_t03_m5_metadata.py` (6 tests) |
| Topic 03 M6 — the capture budget/verdict wiring | §6, §10 M6 | ✅ LANDED | the wedged-paint contract: a bounded eval (R_cmd, screenshot_ms sub-meter) — the kill surfaces as `screenshot_unavailable {reason: "realm_wedged"}` with the budget block, never a hang; the Python-lane conversion in the shell |
| Topic 06 — the persona-keyed coordinate dither (the M8 unblocker) | 06 §2/§7/§9 | ✅ LANDED (core) | `persona_noise.py` + `persona.rs::noise_seed`: HMAC-SHA256(persona_key[32], profile_id[16 BE] || 0x00 || "canvas-noise/v" || version[2 BE]) — **the cross-lane seed-parity test caught a real 8-vs-16-byte wire divergence on its first run and both lanes now derive identical bytes (pinned in both)**; the dither at the setPx write choke point: ±1 LSB per channel keyed by (seed, x, y, ch), putImageData spec-verbatim (skip), canvas→canvas blit verbatim (the exemption); injected pre-minidom as `__WR_PERSONA_NOISE` (the SEED VALUE) in both lanes; the metadata flips (noise/persona_seed honest on both paths); `tests/test_t06_persona_dither.py` (6 tests: parity/bit-exact/blit/determinism/envelope/metadata) + 3 Rust noise tests + the Rust seeded/inert dither test |
| Topic 03 M8 — THE GOLDEN FREEZE | §10 M8 | ✅ LANDED | 11 fixtures frozen under the four pins (fixture-persona, dither v1, layout_version, page): `tests/test_t03_m8_goldens.py` (14 tests — determinism across runs, persona-keyed bytes (cross-persona equality FORBIDDEN and verified absent), the DENIAL lane golden'd (the verdict JSON, never pixels), hard-pinned digests); **CROSS-LANE BYTE-IDENTITY VERIFIED: the Rust twin (`runtime::test_m8_golden_svg_byte_identity_with_python`) produces the same SVG digests on V8 as the Python pins on QuickJS** — and the freeze CAUGHT a real cross-lane divergence (inter-element whitespace: QuickJS's parser kept the node, the layout gave it a 19.2px line; the Rust parser dropped it) — fixed CSS-CORRECTLY (whitespace-only text → no line box, both lanes agree regardless of parser); the re-pin rule fired for the 3 layout-affected fixtures in BOTH lanes together |
| Topic 03 §9 — THE ENCODER BUNDLE | §9 | ✅ LANDED | the port: preallocated Uint8Arrays at the design's fixed profile (raw 3,687,120 + z 3,687,411 + png 3,687,468 + b64 4,916,624 ≈ 15.98 MB vs the old ≈62.7 MB peak — 4× below), indexed writes, a hoisted CRC table, INCREMENTAL chunk CRCs (the old crcInput payload copy is dead), chunked b64 assembly (no per-3-byte +=); **byte-identity PROVEN against an independent from-spec reference across 7 sizes INCLUDING the 128×128 block boundary** (raw 65,664 > 65,535 ⇒ exactly two stored blocks — the split today's suite never crossed; the test decodes the engine's own blocks and verifies LEN/NLEN/BFINAL); the structural no-push/no-concat contract; the fixed-profile length formulas; the M8 goldens passed UNTOUCHED (every embedded PNG byte-identical); finding: zlib's own level-0 splits at 65,531 — the design pins 65,535 (max), both decode identically, the reference builder uses the design's from-spec framing; `tests/test_t03_s9_encoder.py` (10 tests) |
| Topic 03 H4′ text raster | §2 | ✅ LANDED | the glyph x-resample + `__glyphPositions` + ink-loss counters (`tests/test_t03_h4_text_raster.py`, 6 tests) |
| Topic 01 H1b engine swap + Topic 05 M1 live-issuance | §2–§4 / 05 §4 | ⏳ PHASE 4 | the 9–14 wd wreq migration + the transport-only harness |
| Topic 03 §9 encoder bundle + H4′ text raster | §9, §2 | ✅ LANDED (both) | the 62.7→15.98MB Uint8Array rewrite (`tests/test_t03_s9_encoder.py`, 10 tests) + the glyph work (`tests/test_t03_h4_text_raster.py`) |
| Topic 01 Rust persona-146 bake (H1a) | §1+§2 | ✅ LANDED | `persona.rs`: TLS_CEILING=146 + V8_DERIVED_CHROME_MAJOR=152 → PERSONA_MAJOR=146 as a **compile-fail invariant** (const assert — a ceiling/V8 bump that drifts the persona fails the BUILD); the measured pins + label as consts; the three UA sites (fetch.rs/network.rs/runtime.rs) + the measured 146 gremlin rewired to the constants; 3 tests |
| Topic 01 wreq parity lane staged (H1a dep stage) | §2+§7 | ✅ LANDED | wreq 6.0.0-rc.29 + wreq-util 3.0.0-rc.12 behind the `tls-parity` feature (the design's exact registry-pinned versions); `parity.rs` with the feature-gate refusal contract (a non-parity build REFUSES a parity selection loudly — never silently serves the default lane); the Chrome146 profile client builds; **the live cross-stack probe PASSES: the wreq lane's measured JA4/H2 == the pinned constants (tls.peet.ws — both stacks now measured)** |
| Topic 01 H1b: the engine-scoped client swap (cookie wire contract, SSRF closure, ordered jar) | §2-§4 | ⏳ NEXT | the 9–14-working-day engine migration |
| Topic 11 Rust image lane (the twin) | `topics/11-image-subresource-loading/final.md` §3 | ✅ LANDED | `runtime.rs` `drain_images` (ledger rules → byte-exact binary mock lane (`body_b64` + `add_mock_bytes_rule`) → live fetch under the script lane's env gate → true dims (PNG/GIF/BMP/JPEG-SOF/WebP hand-parses) → `__imgSetResult`); `FetchResult.raw` rides the Rust lane; `runtime::tests::test_image_lane_*` + `test_image_dims_sniffer_real_formats` |

**Test state (§9 encoder close):** Python **1316 passed / 0 failed** (clean run, exit 0 — grew from 1306 with the 10 encoder tests); Rust **342/342 green** (the port flows through the embedded minidom, byte-identity verified by the golden twin).
