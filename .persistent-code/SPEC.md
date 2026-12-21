# SPEC — make dorabash.in open

## Goal (verbatim)
"fix it and well compelt eit .. i want that the dorabash.in finally opens"

## Acceptance criteria (testable)
1. `open https://dorabash.in/` in the dosh shell yields REAL SITE CONTENT: the page
   title is the site's (not "Just a moment..."), and the reading projection contains
   site blocks (episodes/menus), not the challenge shell.
2. `cookies` shows `cf_clearance` present after the challenge flow.
3. The widget VM no longer throws: `__WR_EVENT_ERRORS` is empty on the execute pass,
   and `__wrCwOutLog` shows a `complete` (token) event.
4. The full suite stays green (391 tests) — no regression.
5. If 1–3 cannot be achieved this session: the exact missing host value is NAMED with
   evidence (D/H dump + decoded slot k), filed in the ledger, and the honest state
   reported. No faked pass.

## Non-goals
- No Chromium/Playwright/CDP lane. No callable-everything Proxy stub.
- No vendoring external solver code.
- Not fixing unrelated sites' bugs in this pass.

## Technical path (from CONTEXT_MAP)
The one remaining decisive instrument: run the widget bundle OFFLINE (Node replay,
/tmp/ott/nrun.js) past its 16-step bootstrap so the VM instrumentation dumps the D/H
write history and the failing slot k, then decode WHICH host value the writer should
have stored. Implement that value/facility natively in minidom/engine, verify live.

## Verification plan
- Offline: nrun.js bootstrap passes, D/H dump captured, slot k decoded.
- Live: the shell sequence open→wait→probe shows errs=0 + complete + cf_clearance +
  real content; then read the page blocks.
- Regression: cargo test --release --features tls-parity --lib == 391 passed.
