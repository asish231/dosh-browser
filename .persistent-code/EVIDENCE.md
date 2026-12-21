# EVIDENCE — this session's runs (command → output → verdict)

## E1: virtual-clock advance mints cf_clearance — PASS (clearance minted)
Command: `open https://dorabash.in/ → wait 8 → page.eval __setClockLeadCap(2000000); 400× __advanceTimerClock(5000)`
Output: `cookies: [{"name":"cf_clearance"},{"name":"cf_chl_rc_ni"}] count:2`
         `clock: {"virtual":984268,"wall":13448,"lead":970820,"cap":2000000}`
Verdict: the page-level orchestrate continuation COMPLETES under accelerated virtual time
and the server mints the staged clearance. Reproduced at 2× (2000s and 15000s advances).

## E2: reload with staged clearance still challenged — FAIL (content not served)
Command: second `open /` with cf_clearance in the jar (http_fold shows it is sent)
Output: `title: "Just a moment..."`, challenge shell re-served.
Verdict: the staged clearance alone does not authorize content.

## E3: f_tk final-answer URL extracted and navigated — FAIL (second-stage challenge)
Command: scan `_cf_chl_opt` for `__cf_chl_f_tk=` → `location.href = https://dorabash.in<ftk>`
Output: token found (len=180); navigation executed (location shows the f_tk URL);
        the response is a second, lighter challenge page (bodyLen 2252 vs 3430), no forms (n:0).
Verdict: the f_tk GET alone is not the completing exchange.

## E4: md/mdrd POST to the f_tk URL — FAIL (403)
Command: page-realm `fetch(ftk, {method:POST, body:'md=...&mdrd=...'})` (md len 523, mdrd len 1092)
Output: `status:403`, another challenge shell (4557 bytes).
Verdict: per the mapped protocol, the completing value is the WIDGET's PoW token
(`turnstileResults`), which only the live widget VM can compute.

## E5: stack line-number parity — PASS (hypothesis eliminated)
Command: inspect captured api.js bytes
Output: the file contains an early `\n` after the `"use strict";(function(__c0,__c1){` prologue
        (90678 bytes, 3 newlines total) → frames at `:2:20812` are CORRECT, matching Chrome.
Verdict: the stack-format divergence hypothesis is disproven.

## E6: widget-realm global hash scan — negative (crypto is closure-local)
Command: probe all 323 global functions in the widget realm for hash-like output
Output: no global function produces a digest; the bundle's SHA-256 lives inside its closure.
Verdict: the missing SET-writer value cannot be found from outside the VM; the offline
replay remains the only instrument to name it.

## E7: suite — PASS
Command: `cargo test --release --features tls-parity --lib`
Output: `391 passed; 0 failed` (one earlier run had a single live tls.peet.ws probe timeout
        under load; rerun clean).

## E8: the failing operand is NAMED — PASS (the unknown becomes a variable)
Command: WR_CF_GUARD_LOG=1 (temporary env-gated instrument in frames.rs) → open dorabash.in → read __GL[0]
Output: {fn:1, fname:"fq", op:"CI", tv:"undefined", v:"undefined", st:"Error at KQ (:1:381641) at o1 (:1:24...)"}
Verdict: the wrap factory is `function KQ(CI)` — called with CI === undefined. The predicate
`fq` is the typeof==="function" guard. The invoke arms are visible:
`CW===void CC ? CW=KQ(CY)(Ck,CG) : (Cq=KQ(CY), CW=KF(Cq,CW,[Ck,CG]))` — CY is the callee
register. The micro-step is `function wO(Cq,...,CY,CW,...)` — CY arrives as a parameter.
Next layer: the caller of wO (main interpreter dispatch) and ITS operand load (the W4-equivalent).

## E9: the instrument proved the doc-staleness confound — PASS
The same unpatched doc served via net.rule mock produces NO throw (errs:0) — the throw only
fires on the LIVE per-visit document. Any mock-based replay cannot reach the guard; the
instrument must run on the live fetch (as E8 does).
