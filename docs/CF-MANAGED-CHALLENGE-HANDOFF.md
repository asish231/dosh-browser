# Cloudflare managed challenge on dorabash.in — the complete handoff

**Purpose.** dorabash.in must finally open in this browser, natively. This file is the
full issue brief for any agent taking it over: the exact failure, everything already
eliminated, the instrument, and the one remaining step. Nothing in here is a guess —
every claim carries the evidence that produced it.

**Binding repo rules.** No Chromium/Playwright/Puppeteer/Selenium/CDP — not as a
fallback, not "just to test". No fake browser: returning a callable Proxy for every
property read (what some public solvers do) is FORBIDDEN here. The fix must be a real,
named host facility implemented natively. Commits: no AI attribution (repo owner's rule).
A concurrent session has uncommitted WIP in `session.rs`, `network.rs`, `mcp.rs`,
`shell.rs`, `fetch.rs`, `search.rs`, `tools.rs`, `agent.rs`, `agent.py`, `README.md`,
`AGENTS.md` — do not commit or revert it; commit only your own hunks.

## 1. The goal (testable)

1. `open https://dorabash.in/` yields the real site (title is not "Just a moment...",
   reading projection contains episodes/menus).
2. `cf_clearance` in the jar after the flow; reload serves content.
3. The widget posts `interactiveBegin`/`complete` (token); no bare TypeError
   (`__WR_EVENT_ERRORS` empty on the execute pass).
4. Suite stays green: `cargo test --release --features tls-parity --lib` == 391 passed.

## 2. How the challenge works (measured from real Chrome, Dec 21)

```
GET dorabash.in/ → 403 challenge shell (no set-cookie; verified with curl)
GET .../orchestrate/chl_page/v1?ray=…         → 200
GET challenges.cloudflare.com/…/api.js        → 200
GET …/turnstile/f/av0/rch/<wid>/<sitekey>/…   → 200 (widget iframe)
POST dorabash.in/cdn-cgi/challenge-platform/h/g/fo/<stage>          (PARENT stage; works in ours, 200)
POST challenges.cloudflare.com/…/fo/<pow>     → 200 + cf-chl-gen    (WIDGET's own PoW POST — never reached in ours)
GET  challenges.cloudflare.com/…/pat/<ray>/…                      (attestation)
final brunhild.challenges.cloudflare.com/…/i/<ray>/…               (token exchange)
→ widget posts the token → page reloads with cf_clearance → real content
```

Even headless Chrome 159 gets to the last exchange and fails it (404) — a real browser
must be HEADED to fully pass at this IP. That does not matter for us: we fail at the
widget's execute stage, far earlier.

The parent's `fo` POST returns a ~178 KB obfuscated continuation (JS). Our engine
executes it: under deliberate virtual-clock advance
(`__setClockLeadCap(2000000)` + 400× `__advanceTimerClock(5000)` in the page realm)
the orchestrate's own timers complete and the server MINTS a staged `cf_clearance`
(+`cf_chl_rc_ni`) — reproduced twice. But the staged clearance alone does NOT authorize
content (reload / `f_tk` GET / `md`+`mdrd` POST all re-challenge): the completing value
is the widget's PoW token.

## 3. The exact failure (byte-level, invariant across 10+ rotating builds)

The widget's bytecode VM aborts ON the execute pass:

- The interpreter's invoke arm loads its CALLEE from the program's operand tables
  (D[k]/H[k] — an Int32Array tag store plus a raw value store).
- The failing slot was NEVER WRITTEN (it still holds its fill value), so the callee is
  undefined, and the wrap factory's first opcode — `typeof callee === "function"` —
  throws ONE bare, message-less `TypeError`. The listener dies; only heartbeats remain.
- Writer chain (proven): the SET-family router (tag-0 path, storing HOST FUNCTION
  references) should have written that slot; the instruction that produces the value
  never ran or never got one in our realm.

**Named in one live build (Dec 21, build bdctc — NAMES ROTATE EVERY VISIT; the SHAPES
are invariant):**

| Role | In build bdctc |
|---|---|
| The throw | `case 6245: if(!fq(CI)) throw new TypeError` (script offset 381641) |
| The operand | `CI === undefined` (captured live: `tv:"undefined"`) |
| The wrap factory | `function KQ(CI){...}` — its first opcode is the guard |
| The invoke arm | `CW===void CC ? CW=KQ(CY)(Ck,CG) : (Cq=KQ(CY), CW=KF(Cq,CW,[Ck,CG]))` — **CY is the callee register, undefined at the failing call** |
| The micro-step | `function wO(Cq,Cx,CG,CZ,CS,CJ,Cz,CY,CW,Ck,CP,Cp,...)` — **CY arrives as a parameter**; the missing writer is ONE LAYER UP: the dispatch that loads CY from the operand tables |

## 4. Already eliminated — DO NOT RE-TEST (all with evidence)

- Interface prototype scan: Worker/BroadcastChannel/ServiceWorker/Client prototype
  methods now exist and are named exactly like Chrome (5/5 parity, live-probed) — the
  scan RUNS and reads them as functions; the throw persists.
- Blob worker skip (`SKIPPED-TERMINATED`): 5-way causal elimination; the 13-byte worker
  is a no-op probe that posts nothing in any browser.
- Clock pacing (the old 16–20× drift), intrinsic `eval`/`Function`, stack sourceURL
  attribution, `document.write` family, `cloneNode`, 64 MB body caps, cross-origin
  Window facade, host-GPU WebGL renderer, User Timing `clearMarks` family,
  `clientInformation`/`Client`/`onerror`/`onclick`/`status`/`document.dir`,
  `readyState` lifecycle (loading→interactive→complete), constructor names,
  `structuredClone` transfer detach, bare `onmessage=` worker handlers — all real bugs,
  all fixed and landed; none is the gate.
- Promise/microtask stalls: all promises settle; zero pending at throw; the widget made
  ZERO XHR before the failing invoke (the /fo/ PoW POST is never even scheduled).
- Stack line-number divergence: api.js has an early newline, so `:2:20812` frames are
  Chrome-correct parity.
- An exposed global hash function: none exists in the widget realm (the bundle's
  SHA-256 is closure-local) — scanned all 323 global functions.

## 5. The instrument (committed, env-gated, verified working)

`dosh-browser-core/src/frames.rs` → `instrument_guard_sites` (commit 50917c43):
with `WR_CF_GUARD_LOG=1`, every live-fetched document from
`challenges.cloudflare.com/cdn-cgi/challenge-platform` is rewritten: each bare
`if(!X(Y))throw new TypeError` becomes a logging guard that pushes
`{fname, op, tv (typeof), v (String), st (stack)}` into `globalThis.__GL`, then dumps
the instrumented document to `/tmp/live_widget_doc_<pid>.html`.
Off by default; zero behaviour change otherwise.

Run it:

```bash
cd /Users/asishsharma/dosh-browser
WR_CF_GUARD_LOG=1 WR_TLS=parity WR_FETCH_EXTERNAL_SCRIPTS=1 timeout 280 \
  ./target/release/dosh shell <<'SHEOF'
open {"url":"https://dorabash.in/"}
wait {"timeout":13}
frame.eval {"frame":"frame-1","expr":"JSON.stringify((globalThis.__GL||[])[0]||null)"}
SHEOF
```

Reads `__GL[0]` = the failing guard's operand (that's how CI/undefined was captured).
Stack offsets in the log are script offsets: the script begins after the `<script>`
tag — html_offset = script_start + script_offset.

**Critical confound (proven)**: a mocked or stale widget document produces NO throw at
all (quiet handshake, errs=0) — the guard only fires on the LIVE per-visit document.
Never use `net.rule` mocks for the widget doc; instrument the live fetch only.

## 6. The remaining step (one layer, then the fix)

1. **Wrap the micro-step's caller.** In the live dumped doc, find the interpreter
   function that calls `wO` (the shape: a big switch dispatch loading registers from
   the operand tables — per the operand_writer_report the loader reads
   `D[k]&3` tags and the SET router writes `D[k]/H[k]`). Extend the instrument to wrap
   THAT dispatch: log every operand load `(k, typeof result)` and every SET-router write
   `(k, typeof value)`. The read-without-write slot index at the failing invoke is the
   missing value's address.
2. **Decode what that slot should hold**: per the operand_writer_report, the writer
   stores a HOST FUNCTION REFERENCE fetched from the realm — cross-check the writer's
   source value against our realm (the per-build decoders are in /tmp/ott/, e.g.
   dec8419.py-style base64+xorshift decoders; the string table decodes with each build's
   own decoder, verified by 'svg','rtl','bind','fromBase64' probes).
3. **Implement the missing host facility natively** in minidom.js/engine.
4. **Verify live** (Section 1's criteria) + full suite, then commit only your hunks.

## 7. Reference material (READ-ONLY; never vendor)

- The full opcode-path trace: `/tmp/ott/operand_writer_report.md` (writer→slot→invoke,
  10 builds, D/H table semantics, loader tags).
- The decode report: `/tmp/widget_vm_decode_report.md`; hypothesis ranking:
  `/tmp/verify/VERDICT.md`; worker audit: `/tmp/wlr/REPORT.md`.
- A public reversed solver (yeatdiddy/Cloudflare-Turnstile-Reversed) documents the
  protocol and its browser-stub list — READ IT AS REFERENCE ONLY. Its stub "works" by
  returning a callable Proxy for EVERY read, which is the fake-browser antipattern this
  repo forbids; its value is the protocol map and the confirmation that the abort is a
  host-read gap.
- The ledger: `~/.dosh/limitations/` (5 reports, `browser_limitations` MCP tool reads
  them). `.persistent-code/{CONTEXT_MAP,SPEC,EVIDENCE,TODO,REPORT}.md` in the repo.

## 8. Known-good state (as of this handoff)

- HEAD: 50917c43. Suite: 391 passed, 0 failed.
- Engine diagnostics in the widget realm: `__WR_EVENT_ERRORS` (window-listener errors),
  `__wrCwOutLog` (widget→parent non-heartbeat), `__WR_WINDOW_MSGS` (inbound, capped 60),
  `__wrTimerQueue()`, `__WR_WORKER_LOG`, `__wrXhrLog`, `__GL` (the guard instrument).
- Shell commands are single-line JSON, one per line. `frame.eval` results truncate at
  ~300 chars — store on globalThis and page out in slices.
- The challenge has run-to-run variance (some visits are "deep"); retry if a probe
  comes back quiet.
