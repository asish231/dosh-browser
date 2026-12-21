# REPORT — the unknown is now a named variable (this pass)

## Goal (verbatim)
"find what is not known and well how can we fix it"

## What was not known (before this pass)
Which host value the widget VM's SET writer should have stored — the operand whose
`typeof !== "function"` aborts the challenge at the execute stage.

## What is now known (evidence: E8 in EVIDENCE.md)
- The wrap factory is `function KQ(CI)` (build bdctc; names rotate). At the failing
  invoke, **CI === undefined** — the predicate `fq` (typeof === "function") is the
  first observer.
- The invoke arms of the interpreter are visible:
  `CW===void CC ? CW=KQ(CY)(Ck,CG) : (Cq=KQ(CY), CW=KF(Cq,CW,[Ck,CG]))` —
  **CY is the callee register** and it is undefined at the failing call.
- The interpreter micro-step is `function wO(Cq,Cx,CG,CZ,CS,CJ,Cz,CY,CW,Ck,CP,Cp,…)` —
  **CY arrives as a parameter of wO**. The writer hunt is now one layer up: the main
  interpreter dispatch that calls wO and loads CY from the operand store
  (the W4-equivalent loader; per the operand_writer_report, the SET router is the
  tag-0 path storing host function references).
- Confound proven and closed (E9): a mocked/stale widget doc produces NO throw —
  the guard only fires on the LIVE per-visit document. Instruments must run on the
  live fetch (the env-gated frames.rs hook does exactly that).

## How we fix it (the remaining path)
1. One more instrumentation layer: patch the live doc's `wO` CALLER (the dispatch that
   loads CY from the program tables) to log the slot index k it reads and the writes
   the SET router performs on k. (The frames.rs instrument exists; extend it from
   guard-wrapping to caller-wrapping, or wrap `wO` itself to log its CY argument's
   provenance.)
2. The slot that is read but never written identifies the exact host facility the VM
   expected. Implement that facility natively in the engine.
3. Verify: errs=0, the widget's own POST to challenges.cloudflare.com/.../fo/ appears
   in the ledger, token posted, page reloads with cf_clearance, real content renders.

## Artifacts
- .persistent-code/{CONTEXT_MAP,SPEC,EVIDENCE,TODO,REPORT}.md
- /tmp/ott/ (per-build decoders, offline replay), /tmp/live_widget_doc_*.html (live dumps)
- ~/.dosh/limitations/ (4 ledger reports)
- Temporary instrument: frames.rs `instrument_guard_sites` (env-gated WR_CF_GUARD_LOG,
  off by default) — this pass's tool; disclosed.

## Verdict
NOT FIXED YET — but the unknown is no longer "some host value somewhere": it is the
`undefined` CY register entering `wO`/`KQ` at one specific invoke, one instrumented
layer from the writer.
