## Original Request (verbatim)
> so can we fake it .. adn well make the ?

## Goal
Make Dosh expose browser APIs DuckDuckGo can inspect using coherent native semantics. Correct the measured `Navigator` mismatch and the separately observed missing `document.scripts` collection.

## Scope / Non-goals
- Will do: implement the Navigator interface/prototype needed for inherited `webdriver`; align JavaScript UA client-hint brands with the configured transport persona in both Rust and Python realms; preserve existing navigator capabilities and values; implement `document.scripts` as a live, same-object `HTMLCollection`.
- Will NOT do: synthesize DDG cookies, forge challenge tokens or trusted events, solve or bypass the human challenge, or add a Chromium/Playwright lane.

## Acceptance Criteria
- AC1: In owned realms, `navigator instanceof Navigator` is true, `navigator` has no own `webdriver`, `navigator.webdriver` is false, and `new Navigator()` throws `TypeError("Illegal constructor")`. The inherited WebIDL getter validates its receiver: reading `Navigator.prototype.webdriver` or `navigator.__proto__.webdriver` throws `TypeError("Illegal invocation")`. → verified by Rust and Python regressions using captured challenge markup.
- AC2: `navigator.userAgentData.brands` and `fullVersionList` use the same configured grease brand/version as Dosh's HTTP `sec-ch-ua` persona in Rust and Python contexts. → verified by regression tests and source comparison.
- AC3: Existing `navigator` values and page behavior remain available; the fix does not manufacture challenge tokens, cookies, or event trust. → verified by focused engine tests and diff review.
- AC4: The challenge remains an honest server response; this change claims only browser API consistency, not that DuckDuckGo will stop challenging. → verified by an end-to-end Dosh probe if the current runtime can be rebuilt/restarted here.
- AC5: `document.scripts` is a same-object live `HTMLCollection` with indexed reads, `item()`, `namedItem()`, supported named properties, and the standard non-iterable surface. → verified by a hermetic regression covering insertion, removal, identity, and property descriptors.

## Edge Cases & Failure Modes
- A page attempts `new Navigator()` or writes to the readonly `webdriver` attribute.
- A page retains `document.scripts` while adding/removing script elements or reads named properties that collide with collection members.
- `__WR_UA` is absent, customized, or has an unexpected Chrome version.
- `getHighEntropyValues(["fullVersionList"])` must agree with the low-entropy `brands` list.
- Existing code reads navigator properties directly or enumerates own properties; preserve documented values and avoid unrelated descriptor changes.
- The live MCP browser may be a separate running binary and may not pick up workspace changes without a rebuild/restart.
- A coherent Navigator shape may remove one detectable inconsistency while the DDG server continues to challenge for other undisclosed signals.

## Spec Challenge
The phrase “fake it” could mean spoofing a challenge response. That would conflict with the repository rule against forged signals. The accepted interpretation is to implement actual Navigator/WebIDL behavior and align the browser's own UA data with its configured transport. No site-specific challenge bypass is in scope.
