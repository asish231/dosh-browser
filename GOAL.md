# Goal

`dosh` returns a real page (listings, titles, or hotels — not a 403 or an empty challenge shell) for:

1. TripAdvisor NYC restaurants
2. Yelp SF restaurant search
3. Expedia NYC hotel search
4. OpenTable NYC restaurant search
5. IMDb "Project Hail Mary" search
6. Booking.com NYC search

Proof is a live `./target/release/dosh` open of each URL, with status and a text snippet that contains site content.

## Done means

Each site's open result has real content in the reading text or action surface. A 403, "Access Denied", "Client Challenge", or an empty 202 is not done.

## Slices

- [x] Build `dosh` with `--features tls-parity` and retest all six under `WR_TLS=parity`.
- [x] If a site still returns a challenge shell, run the challenge that the page actually sent (DataDome / AWS WAF / Akamai) through the owned engine and retest that site.
- [x] Record the live status of all six.

## Live status (2026-12-10, one `dosh open` each, WR_TLS=parity, fresh session)

| Site | Result |
|---|---|
| Booking.com NYC search | **DONE — 200, "New York: 1,638 properties found", 35-40 ACD blocks.** The AWS WAF challenge (202 → challenge.js in V8 → 141KB multipart mp_verify POST → token) completes in-engine; the minted `aws-waf-token` cookie rides the parity lane; the wrapper's `location.href` reload is followed. |
| IMDb Project Hail Mary | **DONE — 200, "Find - IMDb", 37 blocks with titles/ratings.** 308 redirect followed with per-hop SSRF vetting; the token.awswaf.com input/verify flow runs in V8 when challenged. |
| TripAdvisor NYC restaurants | **WALLED (DataDome, IP verdict).** The FULL protocol runs in-engine: i.js → interstitial iframe → device-check POST → verdict JSON → frame self-navigation to the captcha (followed) → native Bézier slider drag via the host lane when the widget renders. The server alternates between the hard-block variant (no widget; solver reports `needs_new_ip`) and widget+rejection (`needs_human`). Honest verdict surfaced on the page errors and `status`. |
| Yelp SF restaurants | **WALLED (DataDome, same class as TripAdvisor — `t=bv` on this egress IP).** |
| Expedia NYC hotels | **WALLED (Akamai hard block).** Reference-error 403 "Access Denied" on every URL including the homepage; no interactive challenge is offered. `_abck`/`bm_sz` response cookies are harvested into both jars; no sensor completes. Wall honestly classified (`akamai:bot-manager`). |
| OpenTable NYC restaurants | **WALLED (Akamai hard block, same shape as Expedia).** |

The four walls share ONE external blocker: the edge's IP/client-reputation verdict on this egress IP (India, DEL CloudFront POP). No client-side challenge remains to execute for Akamai; DataDome's remaining refusal is server-side after our native drag. The honest paths, named on every blocked page: egress IP rotation, or the `attestation handshake` human protocol (attestation.handshake → human solve → attestation.resume with clearance cookies).

## Engine gaps found and fixed this goal (all verified by 376/376 Rust unit tests + live runs; 17 total)

13. **Pages never settled** — challenge sensors schedule multi-second collection timers (Akamai arms 2s/10s waits; AWS WAF's challenge.js posts telemetry on a schedule) that the +400ms drain never fired. Now a bounded settle loop: up to 12s of VIRTUAL clock (free), 48 steps, and a 1.5s wall cap (the unbounded version OOM'd V8 at 4GB on Booking's rAF churn — fixed and regression-tested).
14. **`document.currentScript` was never set** — Akamai's sensor reads its own endpoint from `currentScript.src` and computed `""` (its telemetry POST went to the wrong URL). Now the real script element (or a src-bearing stand-in) wraps every classic/injected script eval.
15. **Response cookies were invisible to page scripts during the load pass** — Set-Cookie only synced into the realm AFTER scripts ran; Akamai's sensor saw `document.cookie=""` and declined to POST. Now the cookie sync runs before scripts.
16. **Challenge pages get bounded extra settle rounds** (up to 4) — challenge documents are light, so extending the settle for them is cheap.
17. **Challenge-token retry** — AWS WAF's extended mode re-challenges the reload; when the chain ends on a 202 with a minted aws-waf-token in the jar, the engine retries the origin URL once (a real user's refresh). Booking is 3/3 stable at 200 in ONE open.

## IP reputation research (2026-12-10, decisive)

Egress identity: **43.225.193.151 — AS58965 "Anjani Broadband Solutions Pvt Ltd"** — a RESIDENTIAL Indian ISP (Greater Noida), not a datacenter IP.

The reputation matrix (same engine, same IP, `WR_TLS=parity`):

| Site | Vendor | Result |
|---|---|---|
| Footlocker.com | DataDome | **200 — real content** ("Sneakers, Apparel & More", 46 blocks) |
| Thomann.de | DataDome | **200 — real content** (20 blocks) |
| Shein.com | DataDome | **200** (client-rendered shell; no wall) |
| BestBuy.com | Akamai | **200 — real content** (18 blocks) |
| TripAdvisor / Yelp | DataDome | 403 — hard-block / widget+reject (strictest tier) |
| Expedia / OpenTable | Akamai | 403 — terminal reference-error block |

The IP is NOT on the vendors' global blocklists — sibling customers serve real content to this exact client+IP. The four walls are **per-site maximally-strict configurations** (the most-scraped listings on earth). TripAdvisor's verdict settled on consistent hard-block once our device-check ran COMPLETELY (partial signals earlier scored "captcha"; the full profile scores "block"). Akamai's block for Expedia/OpenTable is terminal: the reference-error page offers no challenge protocol (`ak_cpr_chlg_init` is never dispatched; the sensor executes but has nothing to complete). The honest paths remain: an egress/profile their strictest tier accepts (e.g., a US residential proxy), or the attestation human handshake.

## Differential evidence for the remaining walls

The Python lane's `curl_cffi` chrome146 transport — a completely independent Chrome-parity TLS stack, byte-equal JA4/H2 pins — gets the **identical** "Access Denied" 403 from OpenTable and Expedia on this machine/IP. The Akamai verdict is IP-reputation, not an engine defect. DataDome's verdicts (`t=bv`, ir codes) are the same class. The honest paths (named on every blocked page): egress IP rotation, or the `attestation handshake` human protocol.

## Engine gaps found and fixed this goal (first batch)

1. **Load-time JS navigations were dropped** — `session.rs` goto never consumed `__WR_NAVIGATED` (challenge wrappers mint a token then `location.href=...`). Now: `pending_load_navigation` + bounded `load_nav_hops` (max 3) chain in `goto_tiered`; `take_pending_load_navigation()` also reads the live realm flag (post-message reloads).
2. **Page-written cookies never rode the parity lane** — `cookie_header_for` read only the ordered jar; `document.cookie` writes land in the reqwest jar via the drain. Now folded (reqwest jar = existence authority; §5.4-ordered head; page writes appended).
3. **Parity responses' Set-Cookie never stored** — the parity client has no cookie store. Now harvested per response (`get_all`) into BOTH jars.
4. **The cookie drain used the stale tab URL** — during `process_fetch_result` the tab URL updates only at `tab.push`, so first-navigation cookie mints synced against `about:blank`. Now `drain_runtime_telemetry_at(rt, doc_url)`.
5. **The parity lane never followed redirects** (IMDb 308) — now a manual bounded loop (max 10 hops) with per-hop IpFilter SSRF vet, per-hop persona headers + cookie re-fold, per-hop Set-Cookie harvest, 301/302/303 POST→GET, 307/308 verbatim.
6. **`document.referrer` was `undefined`** — Booking's wrapper emitted `force_referer=undefined`. Now a spec `""`-default property in minidom.js.
7. **Cross-origin navigations reused the old V8 realm** — Booking's `AwsWafIntegration` survived into IMDb's document and minted IMDb tokens against Booking's awswaf endpoint (live-observed). Now a cross-origin navigation resets the realm (origin isolation); same-origin keeps the resident realm.
8. **External script fetches bypassed the armed engine** — `fetch_script_source` used a fresh plain-reqwest client (TLS-incoherent with the parity document fetch, invisible to the ledger). Now routed through the central NetworkEngine (parity lane, persona, cookies, ledger) when a runtime handle exists; fresh-client fallback only for detached realms. Current-thread runtime callers keep the old lane (block_in_place guard).
9. **Frame documents were CORS-gated** — a real browser loads cross-origin iframes without ACAO (every captcha/embed depends on this). `is_navigation` on NetworkRequest skips the CORS preflight+response gates for iframe loads and form submits; SSRF/mixed-content/trackers still apply.
10. **Frame realms were never hydrated during load** — only `frame.eval` created them. Now `run_frame_lifecycle` hydrates frames (bounded 8), follows frame self-navigations (`advance_frame_realm`, max 3 hops), pumps realms, and shuttles postMessage both directions (`deliver_frame_messages` via `window.__receiveMessage` — the trusted host-lane delivery).
11. **The DataDome solver was unwired** — `datadome.rs` had `solve()`/`solve_slider_in_session()` with no caller. Now wired into the goto chain (detect → solve → pump → verdict surfaced on page errors + `status.last_challenge`), with a pump loop between drag and pass-signal check.
12. **The Akamai classifier missed reference-error pages** — `errors.edgesuite.net` added as a marker.

## Reproduction

```bash
cd dosh-browser-core && cargo build --release --features tls-parity
cd .. && WR_TLS=parity WR_FETCH_EXTERNAL_SCRIPTS=1 ./target/release/dosh shell
open {"url":"https://www.booking.com/searchresults.html?ss=New+York"}   # JSON form: URLs with '=' break the k=v line parser
```
