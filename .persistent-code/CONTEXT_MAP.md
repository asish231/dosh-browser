# CONTEXT MAP — dorabash.in Cloudflare managed challenge

## Goal (verbatim)
"fix it and well compelt eit .. i want that the dorabash.in finally opens"

## The failure, byte-exact (evidence: 10+ rotating builds, /tmp/ott/operand_writer_report.md)
- Transport, persona (JA4/H2 pins verified), orchestrate prelude, widget boot, UI mount,
  and the full handshake all work: meow×5 → init → extraParams → execute delivered.
- The widget's bytecode VM aborts ON the execute pass: its invoke opcode reads a callee
  operand from the program's D/H tables; the slot was NEVER WRITTEN (kept its fill value),
  so the wrap factory's first opcode — `typeof callee === "function"` — throws ONE bare,
  message-less TypeError. Everything downstream never happens: no PoW, no /fo/ round 2,
  no /eb/, no token postMessage, no cf_clearance, no reload.
- Writer chain (proven invariant across builds): SET router W8(prog,k,v) → tag-0 path
  Es writes HOST FUNCTION REFERENCES into H[k]; the writer for the failing slot never ran.
- Environment scan (proven live via prototype-access probes): DOES run; reads
  Worker/MessagePort/ServiceWorker .prototype.postMessage — all functions now (5/5
  Chrome parity after our fixes). Not the gate.

## The full Chrome protocol (mapped from yeatdiddy/Cloudflare-Turnstile-Reversed, read as reference ONLY)
iframe → init/extraParams/execute → widget posts translationInit →
PAGE calls turnstile.getResponse() → api.js sends gcs {cs:[[4,elapsed,stack,1]]} →
widget oY() fires → PoW (SHA-256 ×16384) in a WEB WORKER →
XHR POST /fo/ round 2 → POST /eb/ → token → postMessage → page reloads with cf_clearance.
- Verified live in our engine: gcs IS deliverable and received when getResponse() is called
  manually; the orchestrate continuation (178KB obfuscated stage, fetched by the parent's
  /fo/ round-1 POST, status 200) never calls it.
- Our ledger: 1 × /fo/ (200), 0 × /eb/, no set-cookie anywhere (curl confirms: the 403
  challenge response sets no cookies).

## Disproved hypotheses (do NOT re-test)
- Interface prototype scan (fixed 5/5, throw persists)
- Blob worker skip (5-way causal elimination; 13-byte probe worker posts nothing)
- Clock pacing, eval/Function intrinsics, stack sourceURL, document.write family,
  cloneNode, body caps, cross-origin Window facade, GPU renderer, User Timing,
  constructor names, readyState lifecycle — all real fixes, all landed, none is the gate
- promise/microtask stalls (all promises settle; zero pending at throw)

## Key artifacts on disk
- /tmp/ott/operand_writer_report.md — the writer→slot→invoke trace, 10 builds
- /tmp/ott/nrun.js — offline Node replay harness with VM instrumentation (STALLS in the
  widget's 16-step bootstrap `vg`; this is the single remaining shim gap)
- /tmp/verify/VERDICT.md — hypothesis ranking + live probes
- /tmp/wlr/REPORT.md — worker lane audit
- /tmp/api_real.js — api.js capture (gcs sender: ze→Ar→t.shadow.querySelector→ve)
- ~/.dosh/limitations/*.md — two ledger entries with the full evidence chain
- Engine diagnostics in the widget realm: __WR_EVENT_ERRORS, __wrCwOutLog,
  __wrCwOutHeartbeats, __WR_WINDOW_MSGS, __wrTimerQueue, __WR_WORKER_LOG, __wrXhrLog

## Constraints (binding)
- No Chromium/Playwright/Selenium/CDP — no external browser lane, not as fallback.
- No fake browser: the reference solver's "return a callable Proxy for every read" is
  FORBIDDEN here. The fix must be a real, named host facility or a real engine behaviour.
- No vendoring external code (user said: report before adding anything external).
- Commits: no AI attribution (repo owner's rule). Only my hunks; the concurrent session's
  uncommitted WIP (session.rs 196-line diagnostics etc.) must not be committed.
