# Brief 02 — Real CSS Cascade: Selector Engine + At-Rules + matchMedia

## Problem
`minidom.js` (14,691 lines, the heart of both lanes) silently drops most real-world CSS:

1. **Every selector containing `:` is dropped** (`minidom.js:2320`: `if (sel && !/:/.test(sel)) rules.push(...)`) — all `:hover`, `:focus`, `:nth-child()`, `:not()`, `:checked` rules never enter the cascade.
2. **Only single compound selectors match**: `__matchesSel` (`minidom.js:2383-2392`) is one regex `^([a-z][a-z0-9]*)?(#[a-z0-9\-_]+)?((?:\.[a-z0-9\-_]+)*)(\[...\])?$` — descendant/child/sibling combinators never apply.
3. **Zero at-rule handling**: `@media`, `@supports`, `@font-face`, `@import`, `@container` — grep = 0. `styles.py:35-38` only checks the `media="all|screen"` attribute.
4. **`matchMedia` always returns `matches:false`** (`minidom.js:5354-5356`) and its listeners are no-ops.
5. Declaration parsing splits on raw `;` (`__parseStyleDecls`, `minidom.js:2294`) — `url(data:...;base64,...)` and quoted `;`/`}` corrupt rule parsing.
6. `querySelector(All)` mirrors the same weakness (`matchSelector` `:4220`, `matchSimple` `:4246+`): no pseudo-classes, no `+`/`~` combinators, one attribute operator.

## Why it matters
Every downstream decision — `getComputedStyle`, visibility, `__layoutInfo` geometry, occlusion gating, IntersectionObserver clipping, action targeting — **inherits the error silently**. This is the single largest correctness multiplier in the engine: fix the cascade and dozens of downstream behaviors get more correct for free.

## Existing strengths to build on (do not regress)
- The rule-injection architecture already supports author-rule override of UA rules (the `[hidden]` fix comment at `:2383-2390` proves the cascade respects specificity ordering for compound selectors).
- Cascade order tag < class < id < inline is real (`AGENTS.md` layout row).
- `@keyframes` parsing EXISTS (`:2328-2341`) and runs on the real frame clock — at-rule parsing is not alien to this codebase.
- The layout engine has real block-flow/flex/grid/floats/sticky.

## What the research must answer
1. Selector engine design: a real matcher for THIS DOM (element tree, no DOM walks cost model?) — which subset first? Combinators (descendant, `>`, `+`, `~`), attribute operators (`^= $= *= ~= |=`), structural pseudo-classes (`:nth-child` with an+b math — derive the arithmetic, `:first-child`, `:last-child`, `:not()`, `:has()`?). What's the minimal set that covers the top-20 real sites, and what's the complexity bound for `:has()` (tree cost)?
2. At-rule plan: `@media` evaluation against the engine's REAL configured viewport (what IS the viewport? `minidom.js:3203` says "approximated as viewport" for sticky; `visualViewport` is static 1280×720 at `:11938` — reconcile!), `@supports` against a feature-registry, `@font-face` (ties to shaping — out of scope here but design the hook), `@import` (fetch through the owned transport with cycle protection).
3. `matchMedia` must answer the SAME query set `@media` evaluates — one source of truth for media features (`min-width`, `max-width`, `prefers-reduced-motion`, `prefers-color-scheme`).
4. Parser hardening: `__parseStyleDecls` must respect quotes/parens (data-URIs, `;` inside strings). Derive a correct tokenizer approach that fits the existing string-splitting style (don't import a parser library — project builds from scratch).
5. Integration: same matcher powers BOTH the cascade and `querySelector` (two matchers today = drift; unify — prove the shared-core approach against the existing call sites at `:2320`, `:4220`).
6. Math to prove: an+b evaluation (spec arithmetic with edge cases a=0, negative a, b=0), specificity tuple comparison (a,b,c) ordering, `:nth-child` matching complexity per element, and a worked example of cascade resolution (author `:hover` vs inline style vs `!important` — the current engine's `!important` handling must be verified: grep how it's treated today).

## Success looks like
A staged implementation plan: (1) tokenizer hardening, (2) selector-core matcher + cascade unification, (3) `@media`/`@supports` + real matchMedia, (4) combinator expansion, (5) pseudo-class subset — with per-stage regression tests against `testhtml/test1.html` (the captured Nuxt/Vue page, 205 links) and hermetic fixtures, plus the exact list of minidom.js functions that change.
