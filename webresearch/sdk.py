"""Site-as-SDK Compiler — catalog endpoints from the shell's NetworkLedger.

The ledger lives on ``DoshShell.network`` (attached to the session client);
this module reads it through the public ``query()`` API, mirrors the
``net.apis`` discovery predicate (telemetry.discover_apis), and persists the
catalog in the workspace SQLite store. Calls replay through the session's
own HTTP transport with live cookies — never a fabricated response.
"""
from __future__ import annotations

import json
import time
from dataclasses import asdict, dataclass
from typing import Any
from urllib.parse import urlencode, urlsplit

from webresearch.telemetry import _redact_header_value, _url

_STATIC_EXTS = (
    ".js", ".css", ".png", ".jpg", ".jpeg", ".gif", ".svg", ".ico",
    ".woff", ".woff2", ".ttf", ".eot",
)


def _origin(url: str) -> str:
    """Extract normalized origin (scheme://host[:port])."""
    p = urlsplit(url or "")
    if p.scheme not in {"http", "https"} or not p.hostname:
        return ""
    port = p.port
    host = f"[{p.hostname}]" if ":" in p.hostname else p.hostname
    if port and (p.scheme, port) not in {("http", 80), ("https", 443)}:
        host += f":{port}"
    return f"{p.scheme}://{host}"


@dataclass
class SdkEndpoint:
    name: str
    origin: str
    method: str
    url_template: str
    schema_json: str
    created_at: float


def _ledger_of(session: Any):
    """The NetworkLedger lives on the attached DoshShell, not on the Session.

    No shell attached is a real precondition failure, not an empty catalog:
    without the ledger there is no traffic evidence to compile from.
    """
    shell = getattr(session, "_shell", None)
    ledger = getattr(shell, "network", None) if shell is not None else None
    if ledger is None:
        raise ValueError(
            "sdk.compile needs an attached shell NetworkLedger; "
            "drive the page through DoshShell so traffic is observed"
        )
    return ledger


def _is_api_record(rec: dict) -> bool:
    """Mirror telemetry.discover_apis: initiatorType OR source, JSON/API
    markers, static assets excluded. Runtime records carry ``initiator_type``
    (snake_case); the camelCase key is accepted for forward compatibility."""
    url = rec.get("url", "") or ""
    if urlsplit(url).path.lower().endswith(_STATIC_EXTS):
        return False
    content_type = str(rec.get("content_type", "") or "")
    return (
        "/api/" in url
        or "json" in content_type.lower()
        or rec.get("source") in ("runtime", "fetch", "xhr")
        or rec.get("initiator_type") in ("fetch", "xmlhttprequest")
        or rec.get("initiatorType") in ("fetch", "xmlhttprequest")
        or url.endswith((".json", ".graphql"))
    )


def compile_sdk_from_ledger(
    session: Any, store: Any = None, origin_filter: str | None = None
) -> dict[str, Any]:
    """Compile SDK endpoints by scanning NetworkLedger records for API traffic."""
    ledger = _ledger_of(session)
    records = ledger.query(after=0, limit=1_000_000)["records"]

    endpoint_map: dict[str, dict[str, Any]] = {}
    for rec in records:
        if not _is_api_record(rec):
            continue
        raw_url = rec.get("url", "") or ""
        method = str(rec.get("method") or "GET").upper()
        origin = _origin(raw_url)
        if origin_filter and origin != origin_filter:
            continue

        path_parts = [s for s in urlsplit(raw_url).path.split("/") if s]
        name = "_".join(path_parts) if path_parts else "root"
        key = f"{origin}:{method}:{name}"
        if key in endpoint_map:
            continue

        output_schema: dict[str, Any] = {}
        resp_body = rec.get("response_body")
        if resp_body:
            try:
                output_schema = _infer_schema(json.loads(resp_body))
            except (ValueError, TypeError):
                output_schema = {}

        schema_json = json.dumps({
            "input": {"type": "object", "properties": {}},
            "output": output_schema,
            "method": method,
            "url_template": raw_url.split("?")[0],
        })
        ep = SdkEndpoint(
            name=name,
            origin=origin,
            method=method,
            url_template=raw_url.split("?")[0],
            schema_json=schema_json,
            created_at=time.time(),
        )
        endpoint_map[key] = asdict(ep)

    if store is not None:
        conn = getattr(store, "conn", None)
        if conn is None:
            raise ValueError("store must expose a sqlite3 connection (.conn)")
        lock = getattr(store, "lock", None)
        with lock if lock is not None else _nullcontext():
            with conn:
                for ep_dict in endpoint_map.values():
                    conn.execute(
                        "INSERT OR REPLACE INTO sdk_endpoints "
                        "(name, origin, method, url_template, schema_json, created_at) "
                        "VALUES (?, ?, ?, ?, ?, ?)",
                        (ep_dict["name"], ep_dict["origin"], ep_dict["method"],
                         ep_dict["url_template"], ep_dict["schema_json"], ep_dict["created_at"]),
                    )

    return {
        "compiled": len(endpoint_map),
        "endpoints": list(endpoint_map.values()),
    }


class _nullcontext:
    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


def list_sdk_endpoints(store: Any, origin: str | None = None) -> list[dict[str, Any]]:
    """List cataloged SDK endpoints (real sqlite3 rows)."""
    conn = getattr(store, "conn", None) if store is not None else None
    if conn is None:
        raise ValueError("store must expose a sqlite3 connection (.conn)")
    query = "SELECT name, origin, method, url_template, schema_json, created_at FROM sdk_endpoints"
    params: list[Any] = []
    if origin:
        query += " WHERE origin = ?"
        params.append(origin)
    query += " ORDER BY name"
    rows = conn.execute(query, params).fetchall()
    return [
        {
            "name": r[0],
            "origin": r[1],
            "method": r[2],
            "url_template": r[3],
            "schema": _json_load(r[4]),
            "created_at": r[5],
        }
        for r in rows
    ]


async def call_sdk_endpoint(
    session: Any,
    store: Any = None,
    endpoint_name: str = "",
    args: dict[str, Any] | None = None,
    *,
    max_bytes: int = 1_048_576,
) -> dict[str, Any]:
    """Call a cataloged SDK endpoint through the session's HTTP transport.

    Live cookies ride on ``session.client``; the response is the real one —
    status, headers (secret values redacted), body with an honest byte cap.
    GET/HEAD args become query parameters; other methods send a JSON body.
    """
    from webresearch.fetch import fetch as http_fetch

    if not endpoint_name:
        raise ValueError("endpoint name is required for sdk.call")
    endpoints = list_sdk_endpoints(store)
    ep = next((e for e in endpoints if e["name"] == endpoint_name), None)
    if ep is None:
        raise ValueError(f"unknown SDK endpoint '{endpoint_name}'; run sdk.compile first")
    client = getattr(session, "client", None)
    if client is None:
        raise ValueError("sdk.call needs the session client (live cookies/transport)")

    args = args or {}
    if not isinstance(args, dict):
        raise ValueError("args must be a JSON object")
    method = str(ep["method"]).upper()
    url = ep["url_template"]
    json_body = None
    data = None
    if method in {"GET", "HEAD", "DELETE"}:
        if args:
            url += ("&" if "?" in url else "?") + urlencode(args, doseq=True)
    else:
        json_body = args

    result = await http_fetch(
        url,
        client=client,
        method=method,
        json_body=json_body,
        data=data,
        max_bytes=max_bytes,
    )
    headers = {
        k: _redact_header_value(k, v) for k, v in (result.headers or {}).items()
    }
    body = result.body or ""
    return {
        "endpoint": endpoint_name,
        "method": method,
        "url": _url(result.final_url or url),
        "status": result.status,
        "content_type": result.content_type,
        "headers": headers,
        "body": body,
        "bytes": len(result.raw or b""),
        "truncated": bool(result.truncated),
        "note": (
            "real response through the session transport (live cookies); "
            "secret header values redacted; body capped at "
            f"{max_bytes} bytes" + (" — TRUNCATED" if result.truncated else "")
        ),
    }


def remove_sdk_endpoint(store: Any, name: str) -> bool:
    """Remove an SDK endpoint from the catalog (real DELETE, errors surface)."""
    conn = getattr(store, "conn", None) if store is not None else None
    if conn is None:
        raise ValueError("store must expose a sqlite3 connection (.conn)")
    lock = getattr(store, "lock", None)
    with lock if lock is not None else _nullcontext():
        with conn:
            cur = conn.execute("DELETE FROM sdk_endpoints WHERE name = ?", (name,))
    return cur.rowcount > 0


# ---- Helpers ----

def _json_load(val: str) -> dict[str, Any]:
    try:
        return json.loads(val) if val else {}
    except (ValueError, TypeError):
        return {}


def _infer_schema(sample: Any) -> dict[str, Any]:
    """Infer minimal JSON schema from a sample value."""
    if isinstance(sample, dict):
        props = {k: _infer_schema(v) for k, v in sample.items()}
        return {"type": "object", "properties": props}
    if isinstance(sample, list):
        items = _infer_schema(sample[0]) if sample else {}
        return {"type": "array", "items": items}
    if isinstance(sample, bool):
        return {"type": "boolean"}
    if isinstance(sample, str):
        return {"type": "string"}
    if isinstance(sample, int):
        return {"type": "integer"}
    if isinstance(sample, float):
        return {"type": "number"}
    return {}
