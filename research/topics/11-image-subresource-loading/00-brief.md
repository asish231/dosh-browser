# Brief 11 — Image Subresource Loading

## Problem
Images are never fetched by either lane: no `Image` constructor, no `naturalWidth`/`naturalHeight`, no img `load`/`error` events (onload exists only for scripts — `minidom.js:370-401`), no `srcset`/`<picture>` resolution, no `currentSrc`, no `initiatorType: "img"` in the network ledger (grep-verified). Consequences (audit-verified): lazy-load-gated content never proceeds, `drawImage` from page URLs fails, image beacons (anti-bot) never fire, vision checks get nothing (ties to topic 03's T3 pixel tier).

## Evidence base
- The network engine records script/fetch/module initiator types (Python `runtime.py`); the ledger has a record schema with headers/bodies/timing (both lanes).
- `host_fetch` lane exists for subresources with cookies + SSRF/robots/CORS gates (AGENTS.md fingerprint-parity row: "both page fetch and subresource host_fetch lanes").
- Bandwidth/payload discipline exists (b64 caps ~12MB uploads; response caps with honest truncation).
- Canvas `drawImage` accepts a canvas — the data-URL image decode path partially exists? (verify: grep what `drawImage` accepts in minidom.js — the R1 raster lists drawImage; does it accept an HTMLImageElement or only canvas/data URLs — this is a load-bearing fact for the design).
- `image` crate (jpeg/png decode) is already a dependency of dosh-browser-core (Cargo.toml — skillion image.decode uses it).

## What the research must answer
1. **The fetch policy:** which images load at all? (all `<img>`/`<picture>`/srcset candidates, CSS `url()` backgrounds? — scope honestly), when (eager on parse vs lazy on IntersectionObserver approximations — the IO engine exists), through which lane (host_fetch with page cookies, SSRF/robots respected), with what budget (per-page image byte cap — derive a sane default from real page distributions: median page ~2-4MB with ~1-2MB images; state the cap arithmetic), and what gets persisted (ledger record only? blob cache? decode only to dimensions?).
2. **The DOM surface:** implement `Image` constructor, `naturalWidth/Height`, `complete`, `onload/onerror` (trusted events), `currentSrc`, `srcset`/`sizes` parsing (derive the candidate-selection algorithm from the HTML spec — work a concrete example: DPR from topic 06's persona × viewport width × density descriptors; show the arithmetic), `decoding` attr semantics (async decode → `requestAnimationFrame` checkpoint). CSS `image-set()` and background `url()` — same machinery.
3. **Decode budget:** the `image` crate decodes JPEG/PNG — what about WebP/AVIF (dominant on real CDNs)? Honest disclosure ladder: decode-what-the-crate-supports, `naturalWidth` requires header parse only (JPEG SOF/PNG IHDR — derive the header-parse design that gets dimensions WITHOUT full decode: byte offsets, worked example). WebP/AVIF header parse is small — derive.
4. **Anti-bot honesty:** loading images also FIRES beacons the page expects (good for conformance) but must not exfiltrate beyond policy (robots/SSRF gates apply to img lane — prove no bypass: enumerate the fetch entry points and show all route through the same gate).
5. **Ledger integration:** `initiatorType: "img"`, byte counts, timing, the `net.apis` catalog must NOT misclassify image CDN calls as APIs (the sdk.compile .css bug from the audit is the precedent — derive the filter).
6. **Test plan:** hermetic fixtures (local binary images served by the test server — the SSRF loopback exemption from the audit's test-infra fix is a precondition), lazy-load gate tests, drawImage-from-real-image test, cap/truncation honesty tests.

## Success looks like
The fetch/decode policy with cap derivations, the exact DOM surface implemented (with spec-arithmetic for srcset selection), header-only dimension parsing with worked byte-offset examples, gate-composition proof, ledger schema deltas, and the test plan.
