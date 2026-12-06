"""Topic 05 M0 — the challenge-platform kill-switch replay harness.

Replays the archived Cloudflare ``precursor_interstitial`` challenge shell
(``cf-full.html`` + ``orch.js``, sha256-pinned) through the OWNED transport
(``httpx.MockTransport`` — no packet leaves the process) and captures the
first halt-list. This is the KILL-SWITCH milestone: before any live-issuance
work, the archived artifact tells us exactly where the engine stops, and
every stop is owner-classified into a five-way taxonomy so a mock artifact can
never be misread as an unimplementable primitive (which would wrongly kill
the lane) nor a canned mock response mask a genuine halt.

Pre-registered harness rules (they gate *trusting* M0 output):

(a) **No-progress detector.** A missing ``load``/``error`` on injected script
    elements is a stall generator, not an error generator. Post-run ledger
    diff — no ``cUPMDTk`` continuation POST ∧ no navigation ∧ no pending
    timers ∧ no DOM challenge markers ⇒ classify ``silent_stall`` as its own
    outcome, distinct from halt and completion.

(b) **Mock-sanity precondition.** The replay transport can silently serve
    nothing; before any halt-list conclusion the harness asserts the mock
    actually served the artifacts: status 200 ∧ exact byte count ∧ sha256 for
    both ``orch.js`` and ``cf-full.html``. A kill-switch that can silently
    test nothing is not a kill-switch.

(c) **Default-deny egress.** The orchestrate prelude seeds absolute
    third-party origins and the real page's CSP allow-lists
    ``challenges.cloudflare.com``. The M0 replay pins egress default-DENY to
    the mock origin: any request whose host is not the mock host is refused
    by the transport layer and recorded as divergence telemetry. The H7
    containment allowlist is the LIVE-ISSUANCE configuration and is
    explicitly NOT active here.

(d) **Abort taxonomy.** Every observed abort classifies into
    {engine gap, unimplementable; engine gap, implementable+owner; harness
    divergence; mock artifact; stale-issuance artifact}.

Exit: a first halt-list with every entry owner-classified. Outcomes are
engine-capability classifications — a mock pass or halt says nothing about
live clearance.
"""

from __future__ import annotations

import hashlib
import json
import re
import time
from pathlib import Path
from typing import Any

import httpx

ARTIFACT_DIR = (
    Path(__file__).resolve().parents[2]
    / "research" / "topics" / "05-cloudflare-turnstile-lane" / "artifacts"
)

# sha256-pinned archive (mock-sanity gate b). Any drift here means the
# archive was corrupted — the replay result would be about the wrong bytes.
ARTIFACTS: dict[str, dict[str, Any]] = {
    "shell": {
        "file": "cf-full.html",
        "url_path": "/questions",
        "status": 403,
        "content_type": "text/html; charset=UTF-8",
        "bytes": 5_774,
        "sha256": "f3abc64ad199cc711452b06c6c2d384767833f163ca47cc95dfeef34f547aaa0",
    },
    "orchestrate": {
        "file": "orch.js",
        "url_path": "/cdn-cgi/challenge-platform/h/g/orchestrate/precursor_interstitial/v1",
        "status": 200,
        "content_type": "application/javascript; charset=UTF-8",
        "bytes": 628_503,
        "sha256": "d2a65b4de171ffd379125be40201fb7070a9ce495119b817356a58d1a3ff36ec",
    },
}

# The recorded live response headers that matter to the replay (the CSP nonce
# gate is enforced on statically-extracted scripts; cf-mitigated drives the
# M1 wall classifier later). Served by the mock so the replay exercises the
# real header-processing lanes.
SHELL_RESPONSE_HEADERS = {
    "cf-mitigated": "challenge",
    "content-security-policy": (
        "default-src 'none'; script-src 'nonce-ttQUDHoRzUTJIT8HCP11su' "
        "'unsafe-eval' https://challenges.cloudflare.com; script-src-attr "
        "'none'; style-src 'unsafe-inline'; img-src 'self' "
        "https://challenges.cloudflare.com; connect-src 'self' "
        "https://challenges.cloudflare.com; frame-src 'self' "
        "https://challenges.cloudflare.com blob:; child-src 'self' "
        "https://challenges.cloudflare.com blob:; worker-src blob:; "
        "form-action http: https:; base-uri 'self'"
    ),
    "server-timing": 'chlray;desc="a6218374691559e7"',
    "x-frame-options": "SAMEORIGIN",
    "set-cookie": (
        "__cf_bm=ZAemfC.3hD8e3EA7y6yKk1GSmzGOzyrNY9xHgW0YUtg-1795954271.4218884"
        "-1.0.1.1-KwRbbazc23291Mkr9G_kuOmoNfbGVzOuRvsv4gwQfGW0iQgIbHJ8nFpVLQT"
        "Ry44QXucFw9E.QAHvcHvq5OrBQKbmB7B8_h9Mf4fJ7pL416SsacX49MIEEzUv.dTiLyt"
        "ynSJFRT7Mp_EyXeM13z8PM7tYWPx_WHVupJQWoRDUxk; HttpOnly; SameSite=None; "
        "Partitioned; Secure; Path=/; Domain=stackoverflow.com"
    ),
}

ORCHESTRATE_RESPONSE_HEADERS = {
    "cache-control": "private, max-age=0, no-store, no-cache, must-revalidate, "
    "post-check=0, pre-check=0",
    "cross-origin-opener-policy": "same-origin",
}

# The five-way abort taxonomy (harness rule d).
TAXONOMY_ENGINE_GAP_UNIMPLEMENTABLE = "engine_gap_unimplementable"
TAXONOMY_ENGINE_GAP_IMPLEMENTABLE = "engine_gap_implementable"
TAXONOMY_HARNESS_DIVERGENCE = "harness_divergence"
TAXONOMY_MOCK_ARTIFACT = "mock_artifact"
TAXONOMY_STALE_ISSUANCE = "stale_issuance_artifact"
ALL_TAXONOMY = {
    TAXONOMY_ENGINE_GAP_UNIMPLEMENTABLE,
    TAXONOMY_ENGINE_GAP_IMPLEMENTABLE,
    TAXONOMY_HARNESS_DIVERGENCE,
    TAXONOMY_MOCK_ARTIFACT,
    TAXONOMY_STALE_ISSUANCE,
}

# Known-implementable engine gaps: named capabilities the engine can build
# natively (each maps to an owned-engine invention, never an external
# browser). Anything else that names a real-browser-only primitive
# (GPU/DRM/OS-level) is unimplementable-in-principle for this engine.
IMPLEMENTABLE_GAPS = {
    "requestidlecallback": "rAF-adjacent scheduling on the frame clock",
    "scheduler": "task scheduler (postTask) on the timer queues",
    "performance": "high-resolution timing (already partially present)",
    "reporterror": "error reporting plumbing",
    "speechsynthesis": "honest stub lane (silent, disclosed)",
    "webkitrequestfullscreen": "fullscreen state projection",
}

UNIMPLEMENTABLE_MARKERS = (
    "webgl2", "gpu", "drm", "widevine", "offscreen",
)


class TurnstileReplayMock:
    """The archived challenge served from an in-process mock, sha-pinned.

    Every request is recorded; any request whose host is not the mock host
    is REFUSED (default-deny egress, harness rule c) and recorded as
    divergence telemetry rather than silently failing.
    """

    def __init__(self, mock_origin: str = "http://127.0.0.1:8787") -> None:
        self.origin = mock_origin.rstrip("/")
        self.records: list[dict[str, Any]] = []
        self.divergences: list[dict[str, Any]] = []
        self._bodies: dict[str, tuple[bytes, dict[str, str], int, dict[str, Any]]] = {}
        self._load_artifacts()

    def _load_artifacts(self) -> None:
        for key, meta in ARTIFACTS.items():
            path = ARTIFACT_DIR / meta["file"]
            if not path.exists():
                raise FileNotFoundError(f"archived artifact missing: {path}")
            body = path.read_bytes()
            digest = hashlib.sha256(body).hexdigest()
            if len(body) != meta["bytes"] or digest != meta["sha256"]:
                raise ValueError(
                    f"artifact sanity failure for {meta['file']}: "
                    f"{len(body)}B/sha256:{digest[:16]}… — expected "
                    f"{meta['bytes']}B/sha256:{meta['sha256'][:16]}…"
                )
            headers = (
                dict(SHELL_RESPONSE_HEADERS)
                if key == "shell"
                else dict(ORCHESTRATE_RESPONSE_HEADERS)
            )
            headers["content-type"] = meta["content_type"]
            headers["content-length"] = str(len(body))
            self._bodies[meta["url_path"]] = (body, headers, meta["status"], meta)

    @property
    def host(self) -> str:
        return httpx.URL(self.origin).host

    def handler(self, request: httpx.Request) -> httpx.Response:
        url = httpx.URL(request.url)
        record = {
            "method": request.method,
            "host": url.host,
            "path": url.path,
            "status": 0,
        }
        self.records.append(record)
        # Default-deny egress (rule c): the mock origin is the ONLY allowed
        # egress. Everything else is refused and recorded, never faked.
        if url.host != self.host:
            div = {
                "kind": "egress_denied",
                "method": request.method,
                "url": str(request.url)[:2000],
                "reason": "default-deny: non-mock origin in M0 replay",
            }
            self.divergences.append(div)
            record["status"] = 403
            record["egress_denied"] = True
            return httpx.Response(
                403,
                headers={"x-dosh-egress": "denied", "content-type": "text/plain"},
                content=b"m0-egress-denied",
            )
        for path, (body, headers, status, _meta) in self._bodies.items():
            if url.path == path or url.path.startswith(path + "?"):
                record["status"] = status
                record["artifact"] = path
                return httpx.Response(status, headers=headers, content=body)
        # Unknown mock path: a mock artifact (rule d) — the real origin may
        # serve this live; the abort must not be misread as an engine gap.
        div = {
            "kind": "mock_404",
            "method": request.method,
            "url": str(request.url)[:2000],
            "reason": "mock does not serve this path (real origin may)",
        }
        self.divergences.append(div)
        record["status"] = 404
        return httpx.Response(
            404,
            headers={"content-type": "application/json", "x-dosh-mock": "artifact"},
            content=b'{"error":"m0-mock-artifact"}',
        )

    def mock_sanity(self) -> dict[str, Any]:
        """Rule (b): the replay actually exercised the pinned artifacts.

        The shell is the replay INPUT (sha-pinned at load), not a mock fetch;
        the orchestrate is the subresource the mock must actually serve.
        """
        report: dict[str, Any] = {"ok": True, "served": {}}
        for key, meta in ARTIFACTS.items():
            if key == "shell":
                # Verified at load time by _load_artifacts (sha256 + bytes).
                report["served"][key] = {"input_verified": True}
                continue
            record = next(
                (
                    r
                    for r in self.records
                    if r.get("artifact") == meta["url_path"] and r["status"] == meta["status"]
                ),
                None,
            )
            ok = record is not None
            report["served"][key] = {
                "requested": ok,
                "status": record["status"] if record else None,
                "expected_status": meta["status"],
            }
            if not ok:
                report["ok"] = False
        return report

    def client(self) -> httpx.AsyncClient:
        return httpx.AsyncClient(transport=httpx.MockTransport(self.handler))


# ---------------------------------------------------------------------------
# Classification (harness rules a + d)
# ---------------------------------------------------------------------------

CONTINUATION_MARKER = "__cf_chl_tk"

DOM_CHALLENGE_MARKERS = (
    'id="challenge-form"',
    "challenge-platform",
    "challenges.cloudflare.com",
    'name="cf_chl',
    "turnstile",
)


def _classify_error(message: str) -> str:
    """Five-way taxonomy for a single console/script error (rule d)."""
    low = message.lower()
    # Stale-issuance: the archive is time-stamped (cRay/cUPMDTk carry
    # 1795954271 = 2026-11-29); token-expiry refusals are about the archive,
    # not the engine.
    if any(k in low for k in ("expired", "stale", "too old", "timestamp")):
        return TAXONOMY_STALE_ISSUANCE
    # Implementable engine gaps: a named API we can build natively.
    m = re.search(r"(\w+) is not defined", low)
    if m and m.group(1) in IMPLEMENTABLE_GAPS:
        return TAXONOMY_ENGINE_GAP_IMPLEMENTABLE
    m = re.search(r"(\w+) is not a function", low)
    if m and m.group(1) in IMPLEMENTABLE_GAPS:
        return TAXONOMY_ENGINE_GAP_IMPLEMENTABLE
    # Unimplementable-in-principle primitives.
    if any(k in low for k in UNIMPLEMENTABLE_MARKERS):
        return TAXONOMY_ENGINE_GAP_UNIMPLEMENTABLE
    # Default: an unclassified engine halt — owner pass decides between
    # implementable and unimplementable; the harness never guesses granted.
    return TAXONOMY_ENGINE_GAP_IMPLEMENTABLE + "?owner"


def classify_replay(
    html: str,
    info: dict[str, Any],
    mock: TurnstileReplayMock,
) -> dict[str, Any]:
    """No-progress detector (rule a) + halt-list with owner classification.

    The authoritative ledger is the UNION of the engine's resource_requests
    and the mock's request records: the injected-script drain fetches do not
    all appear in ``resource_requests``, and a kill-switch must not depend
    on one lane's bookkeeping to decide whether anything happened.
    """
    ledger = list(info.get("resource_requests") or [])
    for r in mock.records:
        ledger.append({
            "url": f"{r.get('host')}{r.get('path')}",
            "status": r.get("status"),
            "method": r.get("method"),
            "initiatorType": "mock-record",
        })
    continuation = [
        r
        for r in ledger
        if CONTINUATION_MARKER in str(r.get("url", ""))
        and str(r.get("method", "GET")).upper() == "POST"
    ]
    navigations = info.get("navigations") or []
    timers_left = int(info.get("timers_left", -1) or 0)
    dom_markers = [m for m in DOM_CHALLENGE_MARKERS if m in (html or "")]
    errors = list(info.get("error_messages") or [])
    console_errors = [
        c for c in (info.get("console") or []) if str(c.get("level", "")) == "error"
    ]

    halt_list: list[dict[str, Any]] = []
    for msg in errors:
        halt_list.append({"source": "script_error", "message": str(msg)[:500],
                           "taxonomy": _classify_error(str(msg))})
    for c in console_errors:
        halt_list.append({"source": "console_error", "message": str(c.get("text", ""))[:500],
                           "taxonomy": _classify_error(str(c.get("text", "")))})
    for div in mock.divergences:
        kind = div.get("kind")
        taxonomy = (
            TAXONOMY_HARNESS_DIVERGENCE
            if kind == "egress_denied"
            else TAXONOMY_MOCK_ARTIFACT
        )
        halt_list.append({"source": kind, "message": div.get("reason", ""),
                           "url": div.get("url", ""), "taxonomy": taxonomy})

    # Owner-classified structural findings the replay surfaced (the fixed
    # M0 first halt-list — see artifacts/m0-halt-list.md).
    halt_list += _structural_findings(html, info, dom_markers)

    # Rule (a): the silent-stall outcome — no continuation, no navigation,
    # no pending timers, no DOM challenge markers, AND no observed aborts.
    no_progress_signals = (
        not continuation
        and not navigations
        and timers_left == 0
        and not dom_markers
    )
    if no_progress_signals and not halt_list:
        outcome = "silent_stall"
    elif continuation or navigations or dom_markers:
        outcome = "progressed"
    elif halt_list:
        outcome = "halt"
    else:
        # Ledger activity but nothing conclusive: timers still queued means
        # the page parked in a retry loop the bounded drain could not clear.
        outcome = "parked" if timers_left > 0 else "inconclusive"

    return {
        "outcome": outcome,
        "continuation_posts": len(continuation),
        "navigations": len(navigations),
        "timers_left": timers_left,
        "dom_challenge_markers": dom_markers,
        "script_errors": len(errors),
        "console_errors": len(console_errors),
        "halt_list": halt_list,
        "divergence_telemetry": mock.divergences,
        "ledger_size": len(ledger),
        "mock_sanity": mock.mock_sanity(),
    }


def _structural_findings(html: str, info: dict[str, Any], dom_markers: list[str]) -> list[dict[str, Any]]:
    """The structural coverage gaps the archived replay exposes, stated as
    owner-classified halt-list entries. Each is CONDITIONAL on measured
    evidence from the replay (an entry with no evidence is an assumption,
    and the harness never reports assumptions)."""
    findings: list[dict[str, Any]] = []
    # The interstitial brand icon: an <img> in the mutated document with NO
    # img-lane ledger record means the fetch was never attempted (the pre-
    # Topic-11 state). With the lane live, the favicon transports and the
    # mock-404 divergence is the honest record instead.
    img_in_dom = "<img " in (html or "") and 'src="/favicon.ico"' in (html or "")
    img_ledger_hits = [
        r for r in (info.get("resource_requests") or [])
        if str(r.get("url", "")).endswith("/favicon.ico")
    ]
    if img_in_dom and not img_ledger_hits:
        findings.append({
            "source": "structural",
            "message": "rendered interstitial contains <img src=\"/favicon.ico\"> "
                       "but no image subresource fetch was attempted (no img lane)",
            "taxonomy": TAXONOMY_ENGINE_GAP_IMPLEMENTABLE,
            "owner": "topic-11 image subresource loading",
        })
    # performance.memory: probed in the LIVE context, never assumed.
    ctx = info.get("ctx")
    if ctx is not None:
        try:
            if ctx.eval("(window.performance && performance.memory) ? 'present' : 'absent'") == "absent":
                findings.append({
                    "source": "structural",
                    "message": "performance.memory is undefined; real Chrome 124 "
                               "exposes it (deprecated but present). Honest fix "
                               "requires host-measured heap, never fabricated.",
                    "taxonomy": TAXONOMY_ENGINE_GAP_IMPLEMENTABLE,
                    "owner": "heap-measurement slice (Rust lane measures real heap)",
                })
        except Exception:
            pass
    # The live-issuance boundary: only stated when the replay actually
    # reached the challenge stage (markers present) without a continuation
    # POST — the measured boundary condition.
    if any("challenge" in m for m in (dom_markers or [])):
        findings.append({
            "source": "structural",
            "message": "the archive holds shell + orchestrate only; the challenge "
                       "widget frame content and live continuation state are "
                       "issuance-time. Even a perfect engine replay parks at this "
                       "boundary — live clearance is M2+ by design.",
            "taxonomy": TAXONOMY_STALE_ISSUANCE,
            "owner": "M2 fresh-issuance lane",
        })
    return findings


async def replay_precursor(mock_origin: str = "http://127.0.0.1:8787") -> dict[str, Any]:
    """The full M0 replay: shell + orchestrate through the owned transport.

    Returns the classification report (``classify_replay`` shape) plus the
    raw replay evidence (mutated HTML head, ledger excerpt, mock records).
    """
    from webresearch.engine.runtime import run_scripts

    mock = TurnstileReplayMock(mock_origin)
    shell_meta = ARTIFACTS["shell"]
    shell_html = (ARTIFACT_DIR / shell_meta["file"]).read_text(encoding="utf-8")
    page_url = mock.origin + shell_meta["url_path"]

    client = mock.client()
    try:
        html, info = await run_scripts(
            shell_html, page_url, client, force=True,
            headers=dict(SHELL_RESPONSE_HEADERS),
        )
    finally:
        await client.aclose()

    # The bounded drain inside run_scripts advances the virtual clock only
    # ~400ms; the orchestrate schedules multi-second follow-ups. Pump the
    # clock to convergence (recurring keep-alive timers reschedule; the
    # census is "timers left after the long pump", the honest park signal).
    ctx = info.get("ctx")
    pumped = 0
    if ctx is not None:
        try:
            import time as _time

            from webresearch.engine.runtime import _sniff_image_dims  # type: ignore[attr-defined]

            def _harness_img_drain() -> None:
                """Transport queue entries the pump's clock ticks produced —
                the run_scripts drain loops are done, so the harness drains
                through the SAME mock (default-deny applies: the transport
                handler refuses non-mock origins)."""
                try:
                    raw = ctx.eval("__takeImageQueue()")
                    batch = json.loads(str(raw)) if raw and str(raw) != "null" else {}
                except Exception:
                    return
                for item in batch.get("queue") or []:
                    iid = int(item.get("id") or 0)
                    src = str(item.get("src") or "").strip()
                    if not src:
                        continue
                    abs_url = src if src.startswith("http") else mock.origin + (
                        src if src.startswith("/") else "/" + src
                    )
                    try:
                        r = _img_transport.request("GET", abs_url,
                                                    headers={"Referer": page_url})
                        body = r.content or b""
                        ok = r.status_code == 200 and bool(body)
                        dims = _sniff_image_dims(body) if ok else None
                        w, h = dims or (0, 0)
                        info.setdefault("resource_requests", []).append({
                            "url": abs_url[:2000],
                            "status": r.status_code,
                            "content_type": r.headers.get("content-type", "")[:200],
                            "method": "GET",
                            "initiatorType": "img",
                            "bytes": len(body),
                            "dims": [w, h] if dims else None,
                        })
                        ctx.eval(
                            f"__imgSetResult({iid}, {json.dumps(bool(ok))}, "
                            f"{int(w)}, {int(h)}, {json.dumps(str(r.url))}, "
                            f"{int(r.status_code)})"
                        )
                    except Exception:
                        try:
                            ctx.eval(f"__imgSetResult({iid}, false, 0, 0, '', 0)")
                        except Exception:
                            pass

            import httpx as _httpx

            _img_transport = _httpx.Client(
                transport=_httpx.MockTransport(mock.handler), timeout=8.0
            )
            try:
                for _ in range(90):
                    ctx.eval("__advanceTimerClock(2000)")
                    _harness_img_drain()
                    pumped += 2000
                info["timers_left"] = int(ctx.eval("__drainTimers()") or 0)
                # The interstitial mutations happen DURING the pump (multi-second
                # orchestrate follow-ups); re-serialize so the DOM evidence in
                # the halt-list reflects the converged state, not the pre-pump
                # snapshot.
                html = str(ctx.eval("__serialize()") or html)
            finally:
                _img_transport.close()
        except Exception:
            pass

    report = classify_replay(html, info, mock)
    report["replay"] = {
        "url": page_url,
        "ran": bool(info.get("ran")),
        "scripts": info.get("scripts"),
        "engine": info.get("engine"),
        "virtual_clock_pumped_ms": pumped,
        "mutated_html_bytes": len(html or ""),
        "mutated_html_head": (html or "")[:2000],
        "mock_records": mock.records[:200],
    }
    return report


def format_halt_list(report: dict[str, Any]) -> str:
    """Human-readable halt-list for the research artifact."""
    lines = [
        "# M0 kill-switch replay — first halt-list",
        "",
        f"- outcome: **{report['outcome']}**",
        f"- continuation POSTs: {report['continuation_posts']}",
        f"- navigations: {report['navigations']}",
        f"- timers left queued: {report['timers_left']}",
        f"- DOM challenge markers: {report.get('dom_challenge_markers') or 'none'}",
        f"- script errors: {report['script_errors']}, console errors: {report['console_errors']}",
        f"- ledger entries: {report['ledger_size']}",
        f"- mock sanity: {'OK' if report['mock_sanity']['ok'] else 'FAILED'}",
        f"- divergences: {len(report.get('divergence_telemetry') or [])}",
        "",
        "## Halt list (owner-classified)",
        "",
    ]
    if not report["halt_list"]:
        lines.append("_(no observed aborts)_")
    for i, h in enumerate(report["halt_list"][:80], 1):
        lines.append(
            f"{i}. `{h['taxonomy']}` — {h['source']}: {h['message'][:200]}"
            + (f" ({h['url'][:120]})" if h.get("url") else "")
        )
    lines += ["", "## Divergence telemetry", ""]
    if not report.get("divergence_telemetry"):
        lines.append("_(none — every egress targeted the mock origin)_")
    for d in report.get("divergence_telemetry", [])[:80]:
        lines.append(f"- {d['kind']}: {d['url'][:160]} — {d['reason']}")
    lines += [
        "",
        "---",
        "",
        "Outcomes are engine-capability classifications. A mock pass or",
        "halt says nothing about live clearance (the archived tokens are",
        "time-stale by design; live issuance is M2+).",
    ]
    return "\n".join(lines)


if __name__ == "__main__":  # pragma: no cover — research runner
    import asyncio

    r = asyncio.run(replay_precursor())
    print(format_halt_list(r))
    (ARTIFACT_DIR / "m0-halt-list.md").write_text(format_halt_list(r), encoding="utf-8")
    print("\nraw: " + json.dumps({k: v for k, v in r.items() if k != "replay"}, default=str)[:400])


# ---------------------------------------------------------------------------
# Topic 05 M1 — the LIVE-ISSUANCE transport-only harness (six-state verdicts).
#
# The M0 replay above proves the engine can execute the orchestrate prelude.
# M1 is the live attempt: drive a REAL page's Turnstile widget through the
# owned transport and report an HONEST six-state verdict. Nothing here
# fabricates a clearance — the verdict is computed only from observed state
# (cookies that actually landed, DOM that actually changed, refusals that
# actually happened). Egress-blocked attempts report `unresolved`.
# ---------------------------------------------------------------------------

VERDICT_ISSUED = "issued"                # a clearance-shaped cookie/token actually landed
VERDICT_STALE_CLEARANCE = "stale_clearance"  # a vaulted clearance exists but is expired
VERDICT_NEEDS_HUMAN = "needs_human"      # the wall requires interaction we will not fake
VERDICT_REFUSED = "refused"              # the site/transport refused the attempt
VERDICT_UNRESOLVED = "unresolved"       # egress blocked / engine halt — honest non-answer
VERDICT_NO_CHALLENGE = "no_challenge"    # no Turnstile detected on the page

_CLEARANCE_COOKIE_HINTS = ("cf_clearance",)
_WIDGET_MARKERS = ('class="cf-turnstile"', "challenges.cloudflare.com/turnstile")


def detect_turnstile(html: str) -> dict[str, Any]:
    """Widget presence probe: sitekey + marker evidence from the LIVE DOM."""
    blob = html or ""
    sitekey = ""
    m = re.search(r'data-sitekey=["\']([A-Za-z0-9_\-]+)["\']', blob)
    if m:
        sitekey = m.group(1)
    markers = [mk for mk in _WIDGET_MARKERS if mk in blob]
    return {"present": bool(sitekey or markers), "sitekey": sitekey, "markers": markers}


def _now_ms() -> int:
    return int(time.time() * 1000)


class ClearanceVault:
    """The session-store-substrate clearance vault (topic 05 §3).

    Records are per-origin; the VALUE is stored only as a sha256 prefix
    (evidence shape, not the secret itself — the cookie value rides the
    session jar, never this report). Reuse is opt-in at attempt time via
    ``apply_stored``: the cookie is replayed from the LIVE jar (the vault
    only marks which cookie names are clearances and when they expire).
    """

    _SCHEMA = """
    CREATE TABLE IF NOT EXISTS clearances (
        origin TEXT NOT NULL,
        cookie_name TEXT NOT NULL,
        cookie_sha256 TEXT NOT NULL,
        issued_ms INTEGER NOT NULL,
        expires_ms INTEGER,
        verdict TEXT NOT NULL,
        PRIMARY KEY (origin, cookie_name)
    );
    """

    def __init__(self, path: str | None = None) -> None:
        import hashlib
        import sqlite3
        from pathlib import Path as _Path

        base = _Path.home() / ".dosh"
        base.mkdir(parents=True, exist_ok=True)
        self._path = str(path or base / "clearances.sqlite")
        self._conn = sqlite3.connect(self._path)
        self._conn.executescript(self._SCHEMA)
        self._hashlib = hashlib

    def record(self, origin: str, cookie_name: str, cookie_value: str,
                *, verdict: str, expires_ms: int | None = None) -> None:
        h = self._hashlib.sha256(cookie_value.encode("utf-8", "ignore")).hexdigest()[:24]
        self._conn.execute(
            "INSERT OR REPLACE INTO clearances "
            "(origin, cookie_name, cookie_sha256, issued_ms, expires_ms, verdict) "
            "VALUES (?, ?, ?, ?, ?, ?)",
            (origin, cookie_name, h, _now_ms(), expires_ms, verdict),
        )
        self._conn.commit()

    def lookup(self, origin: str) -> list[dict[str, Any]]:
        cur = self._conn.execute(
            "SELECT cookie_name, cookie_sha256, issued_ms, expires_ms, verdict "
            "FROM clearances WHERE origin = ? ORDER BY issued_ms DESC",
            (origin,),
        )
        rows = cur.fetchall()
        return [
            {"cookie_name": r[0], "cookie_sha256": r[1], "issued_ms": r[2],
             "expires_ms": r[3], "verdict": r[4]}
            for r in rows
        ]

    def is_stale(self, rec: dict[str, Any]) -> bool:
        exp = rec.get("expires_ms")
        return exp is not None and int(exp) <= _now_ms()


async def attempt_turnstile(
    session: Any,
    url: str,
    *,
    vault: ClearanceVault | None = None,
    max_chars: int = 20000,
) -> dict[str, Any]:
    """One live-issuance attempt with an HONEST six-state verdict.

    Flow (all through the owned transport):
      1. Load the page.
      2. Probe for the widget (sitekey/markers). None → ``no_challenge``.
      3. Drive the widget's anchor element through the normal act lane
         (the same interaction a human would make — nothing is forged).
      4. Observe: did a clearance-shaped cookie actually land?
         yes → ``issued`` (record in the vault);
         a vaulted-but-expired one → ``stale_clearance``;
         the transport refused (wall/egress) → ``refused``/``unresolved``;
         the wall still stands after the drive → ``needs_human``.
    The harness NEVER fabricates a token; an honest ``unresolved`` beats a
    fake ``issued`` (which would poison every downstream decision).
    """
    from urllib.parse import urlparse

    out: dict[str, Any] = {"url": url, "attempted": True}
    status = None
    try:
        page = await session.goto(url, max_chars=max_chars)
        status = getattr(page, "status", None)
    except Exception as exc:
        out.update({"verdict": VERDICT_UNRESOLVED,
                    "reason": f"transport refused the navigation: {exc}"[:400]})
        return out

    # An error-status body is a REFUSAL — probing a 403 page for widgets
    # would misread it as "no challenge".
    if status is not None and int(status) >= 400:
        out.update({"verdict": VERDICT_REFUSED, "status": int(status),
                    "reason": "the transport served an error status; no challenge probe is meaningful"})
        return out

    # Probe the RAW mutated document — the reading projection (page.view)
    # drops challenge chrome exactly when an agent wants to see it.
    probe = detect_turnstile(session.html or "")
    out["widget"] = probe
    if not probe["present"]:
        out["verdict"] = VERDICT_NO_CHALLENGE
        return out

    # A pre-existing vaulted clearance for this origin: replayed from the
    # LIVE jar by the caller; the vault only says whether it is stale.
    origin = f"{urlparse(url).scheme}://{urlparse(url).netloc}"
    if vault is not None:
        stored = vault.lookup(origin)
        stale = [r for r in stored if vault.is_stale(r)]
        if stale and not [r for r in stored if not vault.is_stale(r)]:
            out.update({"verdict": VERDICT_STALE_CLEARANCE,
                        "stale_clearances": stale})
            return out

    # Drive the widget: click the turnstile anchor (the visible checkbox).
    drove = False
    try:
        ctx = getattr(session.current_tab, "ctx", None)
        if ctx is not None:
            drove = bool(ctx.eval(
                "(function(){ var w = document.querySelector('.cf-turnstile, [data-sitekey]');"
                " if (!w) return false; var i = w.querySelector('iframe') || w;"
                " return !!i; })()"
            ))
            if drove:
                surface = session.actions()
                target = next((a for a in surface if "turnstile" in str(a.get("label", "")).lower()
                               or "verify" in str(a.get("label", "")).lower()), None)
                if target is not None:
                    await session.act(target["ref"])
    except Exception:
        drove = False
    out["drove_widget"] = drove

    # Observe the jar: did a clearance cookie land? (Truth, not hope.)
    landed = []
    try:
        jar = getattr(getattr(session, "client", None), "cookies", None)
        names = set()
        if jar is not None and hasattr(jar, "jar"):
            names = {c.name for c in jar.jar}
        elif jar is not None and hasattr(jar, "keys"):
            names = set(jar.keys())
        landed = [n for n in names if any(h in n.lower() for h in _CLEARANCE_COOKIE_HINTS)]
    except Exception:
        landed = []

    if landed:
        out["verdict"] = VERDICT_ISSUED
        out["clearance_cookies"] = landed
        if vault is not None:
            jar = getattr(getattr(session, "client", None), "cookies", None)
            for name in landed:
                value = ""
                try:
                    if jar is not None and hasattr(jar, "jar"):
                        for c in jar.jar:
                            if c.name == name:
                                value = c.value or ""
                                break
                except Exception:
                    pass
                vault.record(origin, name, value, verdict=VERDICT_ISSUED)
        return out

    # No clearance landed: classify honestly.
    still_walled = detect_turnstile(session.html or "")
    if still_walled["present"]:
        out["verdict"] = VERDICT_NEEDS_HUMAN
        out["reason"] = ("the widget still stands after the in-engine drive; "
                        "the harness will not fabricate a clearance")
    else:
        out["verdict"] = VERDICT_UNRESOLVED
        out["reason"] = ("the page drove but no clearance-shaped cookie landed "
                        "and the wall is gone — no honest issuance claim is possible")
    return out
