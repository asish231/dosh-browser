from __future__ import annotations

import contextlib
import inspect
import json
import os
from urllib.parse import urlencode, urlparse

import httpx

from webresearch.types import FetchResult, Kind

DEFAULT_UA = (
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) "
    "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/146.0.0.0 Safari/537.36"
)

DEFAULT_TIMEOUT = 20.0
DEFAULT_MAX_BYTES = 8_000_000
# Topic 01 §6: the persona-146 default. curl_cffi 0.16.3 carries the profile;
# measured twice against https://tls.peet.ws/api/all (2026-11-30), byte-equal
# to the design's pins. WR_IMPERSONATE="" remains the explicit opt-out.
DEFAULT_IMPERSONATE = os.environ.get("WR_IMPERSONATE", "chrome146")
PERSONA_PROFILE = "chrome146"
PERSONA_MAJOR = "146"
# Measured pins (two independent firings, tls.peet.ws, 2026-11-30):
PERSONA_146_JA4 = "t13d1516h2_8daaf6152771_d8a2da3f94cd"
PERSONA_146_H2_FP = "1:65536;2:0;4:6291456;6:262144|15663105|0|m,a,s,p"
# The identity label, binding every publication of these pins (topic 01 §1):
# two-emulation-stack convergence; NOT a first-party capture.
PERSONA_LABEL = (
    "two-emulation-stack convergence (wreq-util/BoringSSL and curl_cffi "
    "curl/BoringSSL, independent codebases, shared published-wire-shape "
    "ancestry); NOT a first-party Chrome capture"
)

class TransportImpersonationError(RuntimeError):
    """The impersonated transport failed after its retry budget.

    Raised INSTEAD of silently degrading to plain httpx: a mid-session
    fingerprint class-flip is a persona-coherence violation by construction
    (the clearance HMAC binds the JA4), so the caller must see the failure
    and decide — the ledger records a healthy fetch otherwise.
    """


def _is_transient_transport_error(exc: Exception) -> bool:
    """Transient classes (timeout, connection reset/refused) earn ONE retry;
    everything else (TLS/cert/profile errors) is fatal — retrying cannot
    change the wire shape."""
    name = type(exc).__name__
    msg = str(exc).lower()
    if "timeout" in name.lower() or "timeout" in msg or "timed out" in msg:
        return True
    if "reset" in msg or "connection reset" in msg:
        return True
    if name in {"ConnectionError", "ConnectError", "ReadError", "WriteError", "RemoteProtocolError"}:
        return True
    return False


HTML_TYPES = {"text/html", "application/xhtml+xml"}
XML_TYPES = {"text/xml", "application/xml", "application/rss+xml", "application/atom+xml"}
JSON_TYPES = {"application/json", "application/ld+json", "text/json"}

try:  # optional TLS impersonation
    from curl_cffi import requests as _curl_requests
except Exception:  # pragma: no cover - optional dependency
    _curl_requests = None


def _enforce_cookies(client, url, set_cookies):
    from webresearch.engine.security import enforce_cookie_policy

    return enforce_cookie_policy(client, url, set_cookies)


def browser_client_hints(ua: str = DEFAULT_UA, platform: str = "macOS") -> dict[str, str]:
    """Client hints consistent with a Chrome desktop User-Agent."""
    version = PERSONA_MAJOR
    full = PERSONA_MAJOR + ".0.0.0"
    for token in ua.split():
        if token.startswith("Chrome/"):
            full = token.split("/", 1)[1]
            version = full.split(".", 1)[0]
            break
    mobile = "?1" if "Mobile" in ua else "?0"
    arch = "arm" if "Mac" in ua else "x86"
    # Real Chrome sends ONLY the low-entropy trio unrequested; the
    # high-entropy hints (arch/bitness/model/platform-version/
    # full-version-list) require the server's Accept-CH opt-in. Sending
    # them unrequested is spec-impossible — a zero-support axis no real
    # Chrome population exhibits (persona Slice 0).
    return {
        "sec-ch-ua": f'"Chromium";v="{version}", "Not-A.Brand";v="24", "Google Chrome";v="{version}"',
        "sec-ch-ua-mobile": mobile,
        "sec-ch-ua-platform": f'"{platform}"',
        "upgrade-insecure-requests": "1",
    }


def navigate_headers(url: str) -> dict[str, str]:
    """Sec-Fetch-* headers for a top-level document load."""
    return {
        "User-Agent": DEFAULT_UA,
        "sec-fetch-dest": "document",
        "sec-fetch-mode": "navigate",
        "sec-fetch-site": "none",
        "sec-fetch-user": "?1",
        "Accept": (
            "text/html,application/xhtml+xml,application/xml;q=0.9,"
            "image/avif,image/webp,image/apng,*/*;q=0.8,"
            "application/signed-exchange;v=b3;q=0.7"
        ),
    }


def classify(content_type: str) -> Kind:
    mime = content_type.split(";")[0].strip().lower()
    if mime in HTML_TYPES or mime.endswith("+html"):
        return "html"
    if mime in JSON_TYPES or mime.endswith("+json"):
        return "json"
    if mime in XML_TYPES or mime.endswith("+xml"):
        return "xml"
    if mime.startswith("text/"):
        return "text"
    return "other"


def client_kwargs(
    *,
    timeout: float = DEFAULT_TIMEOUT,
    headers: dict[str, str] | None = None,
    proxy: str | None = None,
) -> dict:
    merged = {
        "User-Agent": DEFAULT_UA,
        "Accept-Language": "en-US,en;q=0.9",
        **browser_client_hints(),
    }
    if headers:
        merged.update(headers)
    kwargs: dict = {
        "timeout": timeout,
        "follow_redirects": True,
        "headers": merged,
        "limits": httpx.Limits(max_connections=20, max_keepalive_connections=10),
    }
    try:  # HTTP/2 when the h2 package is present
        import h2  # noqa: F401

        kwargs["http2"] = True
    except Exception:
        pass
    if proxy:
        kwargs["proxy"] = proxy
    return kwargs


def decode_body(raw: bytes, content_type: str) -> str:
    charset = "utf-8"
    for part in content_type.split(";"):
        part = part.strip()
        if part.lower().startswith("charset="):
            charset = part.split("=", 1)[1].strip().strip("\"'")
            break
    try:
        return raw.decode(charset, errors="replace")
    except LookupError:
        return raw.decode("utf-8", errors="replace")


def pretty_json(text: str) -> str:
    try:
        return json.dumps(json.loads(text), indent=2, ensure_ascii=False)
    except json.JSONDecodeError:
        return text


def _build_result(
    *,
    url: str,
    final_url: str,
    status: int,
    content_type: str,
    headers: dict[str, str],
    raw: bytes,
    truncated: bool,
) -> FetchResult:
    kind = classify(content_type)
    body = decode_body(raw, content_type)
    if kind == "json":
        body = pretty_json(body)
    stored_raw = b"" if truncated else bytes(raw)
    return FetchResult(
        url=url,
        final_url=final_url,
        status=status,
        content_type=content_type,
        headers={k.lower(): v for k, v in headers.items()},
        kind=kind,
        body=body,
        truncated=truncated,
        raw=stored_raw,
    )


def response_to_result(
    response: httpx.Response,
    *,
    url: str | None = None,
    final_url: str | None = None,
    max_bytes: int = DEFAULT_MAX_BYTES,
) -> FetchResult:
    """Convert an already-read ``httpx.Response`` into a ``FetchResult``.

    This is a pure adapter: it does not record cookies, HSTS state, or cache
    entries, all of which belong to an actual network fetch. It exists so a
    response supplied by a caller or a test transport can enter the normal
    parse pipeline without reconstructing a ``FetchResult`` by hand.
    """
    request_url: str | None = None
    request = getattr(response, "request", None)
    if request is not None:
        try:
            request_url = str(request.url)
        except Exception:
            request_url = None
    response_url = str(response.url) if getattr(response, "url", None) is not None else ""
    raw = response.content or b""
    truncated = len(raw) > max_bytes
    if truncated:
        raw = raw[:max_bytes]
    return _build_result(
        url=request_url or url or response_url,
        final_url=final_url or response_url or request_url or url or "",
        status=response.status_code,
        content_type=response.headers.get("content-type", ""),
        headers=dict(response.headers),
        raw=raw,
        truncated=truncated,
    )


def make_client(
    *,
    timeout: float = DEFAULT_TIMEOUT,
    headers: dict[str, str] | None = None,
    proxy: str | None = None,
) -> httpx.AsyncClient:
    """Create a client tagged with its proxy so the impersonated lane can use it."""
    client = httpx.AsyncClient(**client_kwargs(timeout=timeout, headers=headers, proxy=proxy))
    client._wr_proxy = proxy
    return client


def _impersonated_session(
    client: httpx.AsyncClient,
    *,
    impersonate: str,
    timeout: float,
    headers: dict[str, str],
    proxy: str | None,
):
    """Reuse one impersonated session per client so cookies + TLS persist."""
    key = (impersonate, proxy)
    cached = getattr(client, "_wr_impersonated", None)
    if cached is not None and getattr(client, "_wr_impersonated_key", None) == key:
        return cached
    if cached is not None:
        client._wr_impersonated = None
        client._wr_impersonated_key = None
        with contextlib.suppress(Exception):
            res = cached.close()
            if asyncio.iscoroutine(res):
                try:
                    loop = asyncio.get_running_loop()
                    loop.create_task(res)
                except Exception:
                    pass
    session = _curl_requests.AsyncSession(
        impersonate=impersonate,
        timeout=timeout,
        headers=headers,
        cookies={k: v for k, v in client.cookies.items()},
        proxy=proxy,
    )
    client._wr_impersonated = session
    client._wr_impersonated_key = key
    return session


async def _close_session(session) -> None:
    """Close a curl session. AsyncSession.close() returns a coroutine."""
    with contextlib.suppress(Exception):
        result = session.close()
        if inspect.isawaitable(result):
            await result


async def close_impersonated(client: httpx.AsyncClient) -> None:
    """Dispose the cached impersonated session attached to a client."""
    session = getattr(client, "_wr_impersonated", None)
    client._wr_impersonated = None
    client._wr_impersonated_key = None
    if session is not None:
        await _close_session(session)


async def _fetch_impersonated(
    url: str,
    *,
    client: httpx.AsyncClient,
    method: str,
    data: dict[str, str] | None,
    json_body: dict | None,
    headers: dict[str, str] | None,
    max_bytes: int,
    impersonate: str,
    timeout: float,
    files: Any | None = None,
    content: str | bytes | None = None,
) -> FetchResult:
    merged = dict(client.headers)
    merged.update(navigate_headers(url))
    if headers:
        merged.update(headers)
    proxy = getattr(client, "_wr_proxy", None)
    session = _impersonated_session(
        client, impersonate=impersonate, timeout=timeout, headers=merged, proxy=proxy
    )
    response = await session.request(
        method.upper(),
        url,
        # curl_cffi (requests semantics) takes a raw urlencoded string body
        # in data=; the explicit form content-type rides in merged headers.
        data=content if content is not None else data,
        json=json_body,
        files=files,
        headers=merged,
        allow_redirects=True,
    )
    raw = response.content or b""
    truncated = len(raw) > max_bytes
    if truncated:
        raw = raw[:max_bytes]
    _note_response(method, url, merged, response.status_code, dict(response.headers), raw, truncated)
    for key, value in session.cookies.items():
        client.cookies.set(key, value)
    _enforce_cookies(client, str(response.url), response.headers.get_list("set-cookie"))
    return _build_result(
        url=url,
        final_url=str(response.url),
        status=response.status_code,
        content_type=response.headers.get("content-type", ""),
        headers=dict(response.headers),
        raw=raw,
        truncated=truncated,
    )


async def _fetch_httpx(
    url: str,
    *,
    client: httpx.AsyncClient,
    method: str,
    data: dict[str, str] | None,
    json_body: dict | None,
    files: Any | None = None,
    headers: dict[str, str] | None,
    max_bytes: int,
    content: str | bytes | None = None,
) -> FetchResult:
    req_headers = dict(navigate_headers(url))
    if headers:
        req_headers.update(headers)
    async with client.stream(
        method.upper(),
        url,
        # httpx only accepts Mapping form data; repeated names arrive
        # pre-encoded as urlencoded content instead.
        content=content,
        data=data,
        json=json_body,
        files=files,
        headers=req_headers,
    ) as response:
        chunks: list[bytes] = []
        size = 0
        truncated = False
        async for chunk in response.aiter_bytes():
            size += len(chunk)
            if size > max_bytes:
                truncated = True
                leftover = max_bytes - (size - len(chunk))
                if leftover > 0:
                    chunks.append(chunk[:leftover])
                break
            chunks.append(chunk)
        raw = b"".join(chunks)
        _note_response(method, url, req_headers, response.status_code, dict(response.headers), raw, truncated)
        _enforce_cookies(client, str(response.url), response.headers.get_list("set-cookie"))
        return _build_result(
            url=url,
            final_url=str(response.url),
            status=response.status_code,
            content_type=response.headers.get("content-type", ""),
            headers=dict(response.headers),
            raw=raw,
            truncated=truncated,
        )


_plain_fetch = _fetch_httpx


def _impersonation_allowed(client: httpx.AsyncClient) -> bool:
    """Skip impersonation for in-memory test transports."""
    transport = getattr(client, "_transport", None)
    if transport is None:
        return True
    name = type(transport).__name__
    return name not in {"MockTransport", "ASGITransport", "WSGITransport"}


def _note_response(
    method: str,
    url: str,
    req_headers: dict[str, str],
    status: int,
    resp_headers: dict,
    raw: bytes,
    truncated: bool = False,
) -> None:
    from urllib.parse import urlparse as _up
    from webresearch.cache import CACHE
    from webresearch.engine.hsts import STATE as _HSTS
    if status == 304 or truncated:
        return
    lowered = {k.lower(): v for k, v in (resp_headers or {}).items()}
    if _up(url).scheme == "https" and "strict-transport-security" in lowered:
        _HSTS.observe(_up(url).hostname or "", lowered["strict-transport-security"], secure=True)
    CACHE.store(method, url, req_headers or {}, status, dict(resp_headers or {}), raw or b"")


async def _finalize_package(result: FetchResult, url: str, client) -> FetchResult:
    ctype = (result.headers.get("content-type") or "").lower()
    try:
        if "application/signed-exchange" in ctype:
            from webresearch.engine.sxg import validate_sxg
            import json as _json
            report = await validate_sxg(url, result.headers, result.raw or b"", client)
            return result.model_copy(update={"headers": {
                **result.headers, "x-webresearch-sxg": _json.dumps(report)[:2000]}})
        if "application/webbundle" in ctype:
            from webresearch.engine.sxg import inspect_webbundle
            import json as _json
            report = inspect_webbundle(result.raw or b"")
            return result.model_copy(update={"headers": {
                **result.headers, "x-webresearch-bundle": _json.dumps(report)[:2000]}})
    except Exception:
        pass
    return result


async def _finalize(result: FetchResult, method: str, url: str, use_headers: dict,
                    entry, upgraded_from: str | None, client) -> FetchResult:
    result = _after_fetch(result, method, url, use_headers, entry)
    result = await _finalize_package(result, url, client)
    return _mark_upgraded(result, upgraded_from)


def _mark_upgraded(result: FetchResult, upgraded_from: str | None) -> FetchResult:
    if upgraded_from:
        return result.model_copy(
            update={"headers": {**result.headers, "x-webresearch-upgraded": f"hsts:{upgraded_from}"}}
        )
    return result


def _mark_header_rules(result: FetchResult, applied: list[str]) -> FetchResult:
    """Observable evidence of which header rules attached to this request."""
    if applied:
        return result.model_copy(
            update={"headers": {**result.headers, "x-dosh-header-rules": ",".join(applied)}}
        )
    return result


def _after_fetch(
    result: FetchResult,
    method: str,
    url: str,
    req_headers: dict[str, str],
    entry,
) -> FetchResult:
    from webresearch.cache import CACHE
    if result.status == 304 and entry is not None:
        CACHE.update_on_304(entry, result.headers)
        cached = dict(entry.resp_headers)
        cached["x-webresearch-cache"] = "revalidated"
        return _build_result(
            url=url,
            final_url=result.final_url or url,
            status=entry.status,
            content_type=cached.get("content-type", ""),
            headers=cached,
            raw=entry.body,
            truncated=False,
        )
    return result


async def fetch(
    url: str,
    *,
    client: httpx.AsyncClient,
    method: str = "GET",
    data: dict[str, str] | list[tuple[str, str]] | None = None,
    json_body: dict | None = None,
    files: Any | None = None,
    headers: dict[str, str] | None = None,
    max_bytes: int = DEFAULT_MAX_BYTES,
    impersonate: str | None = None,
    timeout: float = DEFAULT_TIMEOUT,
) -> FetchResult:
    """HTTP fetch with browser TLS impersonation when available.

    Keeps the httpx client as the cookie jar / identity so the rest of the
    engine can stay on one session, but performs the request through
    curl_cffi so JA3/JA4, HTTP/2 and header order match a real Chrome.
    """
    parsed = urlparse(url)
    if parsed.scheme not in {"http", "https"}:
        raise ValueError(f"unsupported url scheme: {parsed.scheme or 'missing'}")

    upgraded_from: str | None = None
    if parsed.scheme == "http":
        from webresearch.engine.hsts import STATE as _HSTS_STATE
        upgraded = _HSTS_STATE.upgrade_url(url)
        if upgraded is not None:
            upgraded_from = url
            url = upgraded
            parsed = urlparse(url)

    if (parsed.hostname or "").lower().endswith(".onion"):
        from webresearch.engine.onion import onion_refusal
        status, reason = onion_refusal(parsed.hostname or "")
        return FetchResult(
            url=url,
            final_url=url,
            status=status,
            content_type="text/plain",
            kind="other",
            body=reason,
            headers={"x-webresearch-blocked": "onion"},
        )

    from webresearch.engine.safebrowsing import is_blocked_host, blocked_result
    if is_blocked_host(parsed.hostname or ""):
        return blocked_result(url)

    from webresearch.engine.throttles import REGISTRY
    verdict = REGISTRY.evaluate(url)
    if not verdict.proceed:
        return FetchResult(
            url=url,
            final_url=url,
            status=403,
            content_type="text/plain",
            kind="other",
            body=f"blocked by navigation throttle: {verdict.reason}",
            headers={"x-webresearch-blocked": "throttle"},
        )
    await REGISTRY.pace(url)

    from webresearch.cache import CACHE
    req_headers = dict(navigate_headers(url))
    if headers:
        req_headers.update(headers)
    entry = CACHE.lookup(method, url, req_headers)
    if entry is not None and entry.is_fresh():
        cached = dict(entry.resp_headers)
        cached["x-webresearch-cache"] = "hit"
        return _mark_upgraded(_build_result(
            url=url,
            final_url=url,
            status=entry.status,
            content_type=cached.get("content-type", ""),
            headers=cached,
            raw=entry.body,
            truncated=False,
        ), upgraded_from)
    use_headers = dict(headers or {})
    if entry is not None and entry.has_validator():
        for k, v in entry.conditional_headers().items():
            use_headers.setdefault(k, v)

    # Additive header-rule attachment (e.g. PST redemption records): ALL
    # matching enabled header rules attach, in order. block/mock rules are
    # runtime fetch/XHR-only (host_fetch) and never intercept navigation —
    # that boundary is pinned by the shell contract tests.
    from webresearch.telemetry import apply_header_rules
    use_headers, _applied_rules = apply_header_rules(client, url, method, use_headers)

    # Normalize pair-list form data: unambiguous name->value pairs become a
    # plain dict (what httpx/curl_cffi expect), and repeated names — a
    # multiple select submits one pair per selected option — ride as a
    # pre-encoded urlencoded body with the standard form content type,
    # because a dict cannot carry them and httpx refuses raw iterables as
    # data (verified: RuntimeError "sync request with an AsyncClient").
    content: str | None = None
    if isinstance(data, list):
        names = [k for k, _ in data]
        if len(names) == len(set(names)):
            data = dict(data)
        else:
            use_headers["content-type"] = "application/x-www-form-urlencoded"
            content = urlencode(data)
            data = None

    choice = DEFAULT_IMPERSONATE if impersonate is None else impersonate
    try:
        if choice and _curl_requests is not None and _impersonation_allowed(client):
            # Topic 01 §6.3 — the silent fallback is CLOSED. A mid-session
            # fingerprint class-flip (impersonated → plain httpx) is a persona-
            # coherence violation by construction: the clearance HMAC binds the
            # JA4, so a fallback-fired request's cookies die verification while
            # the ledger recorded a healthy fetch. Contract: one retry on
            # transient-class failures, then a TYPED error the caller can see —
            # never a silent `pass`. Plain httpx is reached only when
            # impersonation is not configured (the operator's explicit choice).
            last_exc: Exception | None = None
            for attempt in (1, 2):
                try:
                    result = await _fetch_impersonated(
                        url,
                        client=client,
                        method=method,
                        data=data,
                        json_body=json_body,
                        files=files,
                        headers=use_headers or None,
                        max_bytes=max_bytes,
                        impersonate=choice,
                        timeout=timeout,
                        content=content,
                    )
                    result.transport = "impersonated"
                    from webresearch.engine.throttles import REGISTRY as _REG

                    _REG.note_status(url, result.status)
                    return _mark_header_rules(
                        await _finalize(result, method, url, use_headers, entry, upgraded_from, client),
                        _applied_rules,
                    )
                except Exception as exc:
                    last_exc = exc
                    if not _is_transient_transport_error(exc):
                        break  # fatal class: a retry cannot help
            raise TransportImpersonationError(
                f"impersonated transport ({choice}) failed after "
                f"{'2 attempts' if last_exc is not None and _is_transient_transport_error(last_exc) else '1 attempt'}: "
                f"{type(last_exc).__name__ if last_exc else 'unknown'}: {str(last_exc)[:180] if last_exc else ''}"
            ) from last_exc
        result = await _fetch_httpx(
            url,
            client=client,
            method=method,
            data=data,
            json_body=json_body,
            files=files,
            headers=use_headers or None,
            max_bytes=max_bytes,
            content=content,
        )
        result.transport = "plain_httpx"
        # G7: the persona was CONFIGURED but the impersonation library is
        # absent — a config-state degradation. It is annotated on the
        # result (and so on the ledger), never silent. (A genuine
        # mid-session flip stays CLOSED — that path raises
        # TransportImpersonationError above.)
        if choice:
            result.transport_note = "curl_cffi_missing"
        from webresearch.engine.throttles import REGISTRY as _REG2

        _REG2.note_status(url, result.status)
        return _mark_header_rules(
            await _finalize(result, method, url, use_headers, entry, upgraded_from, client),
            _applied_rules,
        )
    except Exception as exc:
        # Topic 01 §6.3: the typed impersonation failure is NOT a TLS-policy
        # question — it must reach the caller, never become an interstitial
        # (the interstitial path serves genuine wire-level TLS failures with
        # an explicit decision policy; a transport-class failure is a
        # configuration/health failure the caller must see).
        if isinstance(exc, TransportImpersonationError):
            raise
        from webresearch.engine.tls_policy import handle_tls_error
        interstitial = handle_tls_error(parsed.hostname or "", exc)
        if interstitial is None:
            raise
        if interstitial.decision == "deny":
            return _mark_upgraded(FetchResult(
                url=url,
                final_url=url,
                status=525,
                content_type="text/plain",
                kind="other",
                body=f"TLS interstitial: {interstitial.kind} for {interstitial.host} (overridable={interstitial.overridable}); decision=deny",
                headers={"x-webresearch-tls": f"denied:{interstitial.kind}"},
            ), upgraded_from)
        async with httpx.AsyncClient(cookies=client.cookies, verify=False) as plain:
            result = await _plain_fetch(
                url,
                client=plain,
                method=method,
                data=data,
                json_body=json_body,
                headers=use_headers or None,
                max_bytes=max_bytes,
                content=content,
            )
        for key, value in plain.cookies.items():
            try:
                client.cookies.set(key, value)
            except Exception:
                pass
        result = result.model_copy(
            update={"headers": {**result.headers, "x-webresearch-tls": f"proceeded-unverified:{interstitial.kind}"}}
        )
        return _mark_header_rules(
            await _finalize(result, method, url, use_headers, entry, upgraded_from, plain),
            _applied_rules,
        )