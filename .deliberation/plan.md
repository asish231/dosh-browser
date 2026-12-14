## Current Phase: 5 — Implementation

## Steps
1. Phase 3 complete: runtime callers, persona inputs, tests, compatibility, and boot ordering are recorded in `context-map.md`.
2. Phase 4 complete: full challenge-question pass found no new objections; verdict and pre-mortem are recorded in `critique.md`.
3. Add a hermetic regression from sanitized captured DuckDuckGo challenge markup and prove it fails before the fix.
4. Implement Navigator prototype semantics and derive UAData from each lane's configured `sec-ch-ua`; supply both persona values before `__load` initializes a page realm. Add `document.scripts` as a live, same-object `HTMLCollection` after the live Dosh probe confirms it is absent.
5. Run focused regressions, broader build/test checks, and a real-product probe when available; preserve challenge behavior honestly.
6. Review the diff for scope, native implementation, and no challenge bypass; complete evidence and final report.
