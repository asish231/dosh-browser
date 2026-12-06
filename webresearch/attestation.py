"""Anti-Bot Contradiction Audit, W3C Private State Tokens (RFC 9577),
Clearance Cookie Vault, and Active Human-Handshake Checkpoint Protocol.

Python companion mirror of `dosh-browser-core/src/attestation.rs`.

Honesty contract (re-audit): every layer reports LIVE probed values or
"unavailable — <reason>"; contradictions are COMPUTED from evidence, never
hardcoded. Ingesting clearance cookies is not verification — resume reports
``ingested_unverified`` until a real probe says otherwise. Parena
checkpoints are reported unavailable when the engine facade does not expose
``checkpoint_parena`` (no fabricated checkpoint ids).
"""
from __future__ import annotations

import hashlib
import json
import re
import time
from dataclasses import asdict, dataclass
from typing import Any
from urllib.parse import urlsplit

from webresearch.engine import datadome

# Topic 01 §1/§5: the persona-146 pins. MEASURED (2026-11-30, tls.peet.ws,
# two independent curl_cffi chrome146 firings), byte-equal to the design's
# re-measured pins. The old CHROME_124_JA4 constant (b186095e22b6) is proven
# to have no preimage and is dead — a measured-looking field that was never
# a measurement must not ride an attestation report.
PERSONA_146_JA4 = "t13d1516h2_8daaf6152771_d8a2da3f94cd"
PERSONA_146_H2_FP = "1:65536;2:0;4:6291456;6:262144|15663105|0|m,a,s,p"
PERSONA_PROFILE = "chrome146"
PERSONA_LABEL = (
    "two-emulation-stack convergence; NOT a first-party capture"
)
CLEARANCE_COOKIE_NAMES = (
    "cf_clearance",
    "datadome",
    "_abck",
    "ak_bmsc",
    "_px3",
    "_pxhd",
    "bm_sz",
)

# One read-only realm probe for layers 2-3. It creates a DETACHED canvas
# (never touches the page DOM), reads live values twice where determinism
# matters, and reports its own failures instead of throwing.
_REALM_PROBE = """(function(){
  var out = {ok: true};
  try {
    out.cloaked = /\\[native code\\]/.test(Function.prototype.toString.call(document.getElementById));
    out.tostring_sample = String(Function.prototype.toString.call(document.getElementById)).slice(0, 80);
  } catch (e) { out.cloaked_error = String(e); }
  try {
    var c = document.createElement('canvas');
    var gl = c.getContext('webgl');
    out.webgl = !!gl;
    if (gl) {
      var dbg = gl.getExtension('WEBGL_debug_renderer_info');
      out.renderer = dbg ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || '') : '';
      out.renderer_debug_ext = !!dbg;
      try {
        var hp = gl.getShaderPrecisionFormat(gl.FRAGMENT_SHADER, gl.HIGH_FLOAT);
        out.high_float = hp ? {rangeMin: hp.rangeMin, rangeMax: hp.rangeMax, precision: hp.precision} : null;
      } catch (e2) { out.high_float_error = String(e2); }
    }
  } catch (e) { out.webgl_error = String(e); }
  try {
    out.sin1e10_a = Math.sin(1e10);
    out.sin1e10_b = Math.sin(1e10);
  } catch (e) { out.sin_error = String(e); }
  try {
    var c2 = document.createElement('canvas');
    c2.width = 4; c2.height = 4;
    var g = c2.getContext('2d');
    out.canvas2d = !!g;
    if (g && g.getImageData) {
      g.fillStyle = '#ff0000';
      g.fillRect(0, 0, 4, 4);
      var d = g.getImageData(1, 1, 1, 1).data;
      out.raster_pixel = [d[0], d[1], d[2], d[3]];
    }
  } catch (e) { out.canvas_error = String(e); }
  return JSON.stringify(out);
})()"""


@dataclass
class HandshakeCheckpoint:
    checkpoint_id: str
    parena_checkpoint_id: int | None
    origin: str
    url: str
    wall_kind: str
    locked_epoch: int
    frozen_clock_ms: int
    created_at: float
    mirror_uri: str = "sidecar://device-hub/mirror"


@dataclass
class PrivateStateTokenRecord:
    origin: str
    issuer: str
    token_sha256_prefix: str
    byte_len: int
    created_at: float


def _origin(url: str) -> str:
    p = urlsplit(url or "")
    if p.scheme not in {"http", "https"} or not p.hostname:
        return ""
    port = p.port
    host = f"[{p.hostname}]" if ":" in p.hostname else p.hostname
    if port and (p.scheme, port) not in {("http", 80), ("https", 443)}:
        host += f":{port}"
    return f"{p.scheme}://{host}"


def detect_wall(html: str, url: str = "") -> tuple[bool, str, bool, dict[str, Any]]:
    low = (html or "").lower()
    dd = datadome.detect(html or "", referer=url)
    if dd.present:
        return True, f"datadome:{dd.kind}", dd.solvable, asdict(dd)
    if (
        "cf-turnstile" in low
        or "challenges.cloudflare.com" in low
        or "_cf_chl_opt" in low
        or ("just a moment..." in low and "cloudflare" in low)
    ):
        return True, "cloudflare:turnstile", False, {"provider": "cloudflare", "interstitial": True}
    if "_abck" in low or "akam/13/" in low or ("akamai" in low and "reference #" in low):
        return True, "akamai:bot-manager", False, {"provider": "akamai", "interstitial": True}
    if "px-captcha" in low or "perimeterx" in low or "human challenge" in low:
        return True, "perimeterx:human", False, {"provider": "perimeterx", "interstitial": True}
    return False, "none", False, {}


def _cookie_names_in_session(session: Any) -> list[str]:
    client = getattr(session, "client", None)
    if client is None or not hasattr(client, "cookies"):
        return []
    jar = getattr(client.cookies, "jar", None)
    if jar is not None:
        return sorted({c.name for c in jar})
    if hasattr(client.cookies, "keys"):
        return sorted(str(k) for k in client.cookies.keys())
    return []


def _realm_probe(session: Any) -> tuple[dict[str, Any] | None, str]:
    """Run the live realm probe; return (parsed, '') or (None, reason)."""
    tab = getattr(session, "current_tab", None)
    ctx = getattr(tab, "ctx", None) if tab is not None else None
    if ctx is None or not hasattr(ctx, "eval"):
        return None, "no live JS realm on the active tab (load with js=always)"
    try:
        raw = ctx.eval(_REALM_PROBE)
        parsed = json.loads(raw)
        if not isinstance(parsed, dict):
            return None, "realm probe returned a non-object"
        return parsed, ""
    except Exception as exc:
        return None, f"realm probe failed: {type(exc).__name__}: {str(exc)[:160]}"


def _transport_evidence() -> tuple[bool, str]:
    """Can the owned transport actually produce the claimed Chrome fingerprint?"""
    from webresearch import fetch as fetch_mod

    impersonate = fetch_mod.DEFAULT_IMPERSONATE
    if fetch_mod._curl_requests is None:
        return False, "curl_cffi not installed — transport is plain httpx (no TLS impersonation)"
    if not impersonate:
        return False, "WR_IMPERSONATE is empty — impersonation disabled, plain httpx fingerprint"
    return True, f"curl_cffi impersonation active ({impersonate})"


def inspect_attestation(session: Any) -> dict[str, Any]:
    """Run Layer 1-5 anti-bot conformance audit with live probes.

    Unavailable probes say why; contradictions are computed from evidence
    (None = unknown because the probe could not run — never a hardcoded 0).
    """
    url = getattr(session, "url", "") or ""
    html = getattr(session, "html", "") or ""
    origin = _origin(url)
    cookie_names = _cookie_names_in_session(session)
    clearance_present = [c for c in CLEARANCE_COOKIE_NAMES if c in cookie_names]

    wall_present, wall_kind, passive_solvable, wall_detail = detect_wall(html, url)

    # ---- Layer 1: transport fingerprint capability (computed) ----
    transport_ok, transport_note = _transport_evidence()
    layer1 = {
        "profile": PERSONA_PROFILE,
        "ja4": PERSONA_146_JA4,
        "h2_fingerprint": PERSONA_146_H2_FP,
        "header_order": "IndexMap(:method,:authority,:scheme,:path)",
        "impersonation": transport_note,
        "identity_label": PERSONA_LABEL,
        "claim_source": "measured 2026-11-30 against tls.peet.ws/api/all, "
                        "two independent curl_cffi chrome146 firings",
        "contradictions": 0 if transport_ok else 1,
        "note": "claimed persona-146 profile vs the transport actually configured; "
                "per-request wire fingerprints are not captured by the ledger; "
                "the JA4 pin is a stack-convergence claim, not a first-party "
                "Chrome capture",
    }

    # ---- Layers 2-3: live realm probe ----
    probe, probe_reason = _realm_probe(session)
    if probe is None:
        unavailable = f"unavailable — {probe_reason}"
        layer2 = {
            "native_function_cloaking": unavailable,
            "wrapper_frames_leaked": unavailable,
            "probe": "unavailable",
            "contradictions": None,
            "note": probe_reason,
        }
        layer3 = {
            "webgl_unmasked_renderer": unavailable,
            "webgl_high_float_precision": unavailable,
            "v8_sin_1e10": unavailable,
            "canvas_2d_software_raster": unavailable,
            "probe": "unavailable",
            "contradictions": None,
            "note": probe_reason,
        }
    else:
        cloaked = probe.get("cloaked")
        if "cloaked_error" in probe:
            layer2 = {
                "native_function_cloaking": f"unavailable — {probe['cloaked_error']}",
                "wrapper_frames_leaked": "unavailable — cloaking probe failed",
                "probe": "partial",
                "contradictions": None,
                "note": probe["cloaked_error"],
            }
        else:
            layer2 = {
                "native_function_cloaking": bool(cloaked),
                "wrapper_frames_leaked": 0 if cloaked else 1,
                "toString_sample": probe.get("tostring_sample", ""),
                "probe": "ok",
                "contradictions": 0 if cloaked else 1,
                "note": "computed: Function.prototype.toString leaks a wrapper frame"
                        if not cloaked else "native cloaking observed live",
            }

        contradictions3 = 0
        reasons3: list[str] = []
        renderer = probe.get("renderer")
        if probe.get("webgl_error"):
            renderer_out: Any = f"unavailable — {probe['webgl_error']}"
        elif not probe.get("webgl"):
            renderer_out = "unavailable — engine exposes no WebGL context"
        elif not probe.get("renderer_debug_ext"):
            renderer_out = "unavailable — WEBGL_debug_renderer_info not exposed"
        else:
            renderer_out = str(renderer or "")
            if not renderer_out:
                contradictions3 += 1
                reasons3.append("WebGL present but unmasked renderer empty")
        sin_a, sin_b = probe.get("sin1e10_a"), probe.get("sin1e10_b")
        if "sin_error" in probe:
            sin_out: Any = f"unavailable — {probe['sin_error']}"
        else:
            sin_out = sin_a
            if sin_a != sin_b:
                contradictions3 += 1
                reasons3.append("Math.sin(1e10) is nondeterministic across calls")
        hp = probe.get("high_float")
        hp_out: Any = hp if isinstance(hp, dict) else (
            f"unavailable — {probe.get('high_float_error', 'no shader precision format')}"
        )
        if probe.get("canvas_error"):
            raster_out: Any = f"unavailable — {probe['canvas_error']}"
        elif not probe.get("canvas2d"):
            raster_out = "unavailable — no 2D context"
        else:
            pixel = probe.get("raster_pixel")
            raster_out = pixel == [255, 0, 0, 255]
            if not raster_out:
                contradictions3 += 1
                reasons3.append(f"canvas readback {pixel} != drawn [255,0,0,255]")
        layer3 = {
            "webgl_unmasked_renderer": renderer_out,
            "webgl_high_float_precision": hp_out,
            "v8_sin_1e10": sin_out,
            "canvas_2d_software_raster": raster_out,
            "probe": "ok",
            "contradictions": contradictions3,
            "note": "; ".join(reasons3) if reasons3 else "live values; determinism and raster readback checked",
        }

    # ---- Layer 4: kinematics (configured host lane; no mutating probe) ----
    layer4 = {
        "event_sequence": [
            "pointerover", "mouseover", "pointerenter", "mouseenter",
            "pointermove", "mousemove", "pointerdown", "mousedown",
            "focus", "pointerup", "mouseup", "click",
        ],
        "bezier_fitts_law": True,
        "dwell_ms_range": [45, 95],
        "probe": "not-run (a live kinematics probe would mutate the page)",
        "contradictions": None,
        "note": "configured host-lane cascade (kinematics + engine dispatchers); "
                "verified by host-lane regression tests, not by this inspect",
    }

    pst_map: dict[str, PrivateStateTokenRecord] = getattr(session, "_pst_tokens", {})
    pst_for_origin = [r for r in pst_map.values() if r.origin == origin or not origin]
    active_hs: HandshakeCheckpoint | None = getattr(session, "_active_handshake", None)
    doc_epoch = int(getattr(session, "document_epoch", 1))

    if not wall_present:
        status = "clearance_verified" if clearance_present else "clean"
    elif passive_solvable:
        status = "passive_solvable"
    else:
        status = "human_handshake_required"

    if status in {"clean", "clearance_verified"}:
        what_next = "proceed with normal agent actions"
    elif status == "passive_solvable":
        what_next = "run datadome command to execute native child-frame Bézier slider, or attestation {\"action\":\"handshake\"} if rejected"
    else:
        what_next = "run attestation {\"action\":\"handshake\"} to freeze clock, checkpoint Parena, and hand off to human operator"

    return {
        "status": status,
        "origin": origin,
        "url": url,
        "document_epoch": doc_epoch,
        "wall": {
            "present": wall_present,
            "kind": wall_kind,
            "passive_solvable": passive_solvable,
            "detail": wall_detail,
        },
        "layers": {
            "layer1_transport": layer1,
            "layer2_runtime": layer2,
            "layer3_hardware": layer3,
            "layer4_kinematics": layer4,
            "layer5_attestation": {
                "clearance_cookies_present": clearance_present,
                "pst_tokens_count": len(pst_for_origin),
                "active_handshake": active_hs.checkpoint_id if active_hs else None,
            },
        },
        "what_next": what_next,
    }


def initiate_handshake(session: Any, store: Any = None, reason_override: str = "") -> dict[str, Any]:
    """Freeze V8 Virtual Clock → Capture Parena (when exposed) + SQLite checkpoint → Lock Epoch."""
    url = getattr(session, "url", "") or ""
    html = getattr(session, "html", "") or ""
    title = getattr(getattr(session, "page", None), "title", "") or ""
    origin = _origin(url)
    _, detected_kind, _, _ = detect_wall(html, url)
    wall_kind = reason_override.strip() or (
        "interstitial:challenge" if detected_kind == "none" else detected_kind
    )

    frozen_clock_ms = int(getattr(session, "_virtual_clock_ms", 0) or int(time.time() * 1000))
    setattr(session, "_virtual_clock_ms", frozen_clock_ms)

    # Parena checkpoint: only real when the engine facade exposes it. The
    # shipping facade build does not — report unavailable, never fabricate 1.
    parena_cp_id: int | None = None
    parena_status = "unavailable — engine facade does not expose checkpoint_parena (native fork rebuild pending)"
    tab = getattr(session, "current_tab", None)
    ctx = getattr(tab, "ctx", None) if tab is not None else None
    if ctx is not None and hasattr(ctx, "checkpoint_parena"):
        try:
            parena_cp_id = int(ctx.checkpoint_parena())
            parena_status = "captured"
        except Exception as exc:
            parena_status = f"unavailable — checkpoint_parena failed: {type(exc).__name__}: {str(exc)[:120]}"

    doc_epoch = int(getattr(session, "document_epoch", 1))
    cp_id = f"cp_hs_{doc_epoch}_{parena_cp_id if parena_cp_id is not None else 0}"

    checkpoint_saved = False
    checkpoint_error = ""
    if store is not None and hasattr(store, "save_checkpoint"):
        try:
            store.save_checkpoint(
                cp_id,
                getattr(session, "active_tab_id", "t1"),
                url,
                title,
                html,
                "{}",
                "{}",
                "[]",
            )
            checkpoint_saved = True
        except Exception as exc:
            checkpoint_error = f"{type(exc).__name__}: {str(exc)[:200]}"

    rec = HandshakeCheckpoint(
        checkpoint_id=cp_id,
        parena_checkpoint_id=parena_cp_id,
        origin=origin,
        url=url,
        wall_kind=wall_kind,
        locked_epoch=doc_epoch,
        frozen_clock_ms=frozen_clock_ms,
        created_at=time.time(),
    )
    setattr(session, "_active_handshake", rec)

    return {
        "status": "human_handshake_required",
        "checkpoint_id": cp_id,
        "parena_checkpoint_id": parena_cp_id,
        "parena_status": parena_status,
        "checkpoint_saved": checkpoint_saved,
        "checkpoint_error": checkpoint_error,
        "origin": origin,
        "url": url,
        "wall": wall_kind,
        "locked_epoch": doc_epoch,
        "frozen_clock_ms": frozen_clock_ms,
        "mirror_uri": rec.mirror_uri,
        "what_next": "complete challenge in visible UI and call attestation {\"action\":\"resume\",\"checkpoint_id\":...,\"cookie\":\"cf_clearance=...\"}",
    }


def resume_handshake(
    session: Any,
    checkpoint_id: str = "",
    cookie_header: str = "",
    cookies_map: dict[str, str] | None = None,
) -> dict[str, Any]:
    """Resume after operator solves interstitial — ingests clearance cookies,
    increments epoch, thaws clock.

    Ingestion is NOT verification: the server may still reject the cookie.
    The verdict is ``ingested_unverified`` until a real probe (re-open the
    guarded URL + attestation.inspect) confirms clearance.
    """
    active: HandshakeCheckpoint | None = getattr(session, "_active_handshake", None)
    if active is None:
        raise ValueError("no active human handshake checkpoint in session")
    if checkpoint_id and active.checkpoint_id != checkpoint_id:
        raise ValueError(
            f"handshake checkpoint_id mismatch: expected '{active.checkpoint_id}', got '{checkpoint_id}'"
        )

    ingested_names: list[str] = []
    client = getattr(session, "client", None)
    if cookie_header and cookie_header.strip():
        for part in cookie_header.split(";"):
            trimmed = part.strip()
            if "=" in trimmed:
                k, _, v = trimmed.partition("=")
                k_trim, v_trim = k.strip(), v.strip()
                if k_trim.lower() in {"path", "domain", "expires", "max-age", "samesite", "secure", "httponly"}:
                    continue
                if k_trim and client is not None and hasattr(client, "cookies"):
                    client.cookies.set(k_trim, v_trim)
                    ingested_names.append(k_trim)

    if isinstance(cookies_map, dict):
        for k, v in cookies_map.items():
            k_trim = str(k).strip()
            if k_trim and client is not None and hasattr(client, "cookies"):
                client.cookies.set(k_trim, str(v).strip())
                if k_trim not in ingested_names:
                    ingested_names.append(k_trim)

    new_epoch = int(getattr(session, "document_epoch", 1)) + 1
    setattr(session, "document_epoch", new_epoch)
    setattr(session, "_virtual_clock_ms", None)
    setattr(session, "_active_handshake", None)

    return {
        "status": "resumed",
        "clearance": "ingested_unverified",
        "checkpoint_id": active.checkpoint_id,
        "document_epoch": new_epoch,
        "ingested_cookie_names": ingested_names,
        "clock_thawed": True,
        "what_next": (
            f"re-open {active.url or 'the guarded URL'} and run attestation.inspect to verify "
            "the wall is gone; cookie ingestion alone does not prove server acceptance"
        ),
        "note": "clearance cookies ingested into live jar (secret values redacted); clearance NOT verified by this call",
    }


def register_private_state_token(
    session: Any,
    origin: str = "",
    issuer: str = "",
    redemption_record: str = "",
) -> dict[str, Any]:
    """Register W3C RFC 9577 Private State Token Redemption Record and bind
    it to the origin with a REAL header rule on the shared client rule list
    (the same list NetworkLedger.add_rule writes and host_fetch/fetch read).
    """
    if not redemption_record or not redemption_record.strip():
        raise ValueError("redemption_record must not be empty")
    target_origin = origin.strip() or _origin(getattr(session, "url", "") or "")
    if not target_origin:
        raise ValueError("origin is required for W3C Private State Token registration")

    raw_rr = redemption_record.strip()
    prefix = hashlib.sha256(raw_rr.encode("utf-8")).hexdigest()[:16]
    rec = PrivateStateTokenRecord(
        origin=target_origin,
        issuer=issuer.strip() or "https://issuer.privacy-pass.example",
        token_sha256_prefix=prefix,
        byte_len=len(raw_rr),
        created_at=time.time(),
    )
    if not hasattr(session, "_pst_tokens"):
        setattr(session, "_pst_tokens", {})
    session._pst_tokens[target_origin] = rec

    # Real binding through the product's rule API (correct signature:
    # action, pattern, method, **options). No shell required: rules live on
    # the client, shared by every attached ledger.
    rule_id: str | None = None
    bound = False
    binding_note = ""
    client = getattr(session, "client", None)
    if client is None:
        binding_note = "unbound — session has no HTTP client to carry the header rule"
    else:
        import httpx

        from webresearch.telemetry import NetworkLedger

        if not isinstance(client, httpx.AsyncClient):
            binding_note = "unbound — session client is not an httpx.AsyncClient"
        else:
            shell = getattr(session, "_shell", None)
            ledger = getattr(shell, "network", None) or NetworkLedger(client)
            headers = {
                "Sec-Private-State-Token": raw_rr,
                "Sec-Redemption-Record": raw_rr,
            }
            rule = ledger.add_rule("header", re.escape(target_origin), "*", headers=headers)
            rule_id = rule["id"]
            # Read back the shared rule list to verify the binding landed.
            rules = getattr(client, "_dosh_network_rules", [])
            bound = any(
                isinstance(r, dict) and r.get("id") == rule_id
                and r.get("action") == "header"
                and (r.get("headers") or {}).get("Sec-Private-State-Token") == raw_rr
                for r in rules
            )
            binding_note = (
                "bound via header rule on the shared client rule list — attaches on runtime "
                "fetch/XHR (host_fetch) and the owned fetch lane; block/mock rules are unaffected"
                if bound else "unbound — rule write could not be verified on the client"
            )

    return {
        "registered": True,
        "protocol": "W3C-Private-State-Token-RFC9577",
        "origin": target_origin,
        "issuer": rec.issuer,
        "token_sha256_prefix": prefix,
        "byte_len": rec.byte_len,
        "network_rule_id": rule_id,
        "bound": bound,
        "note": f"RedemptionRecord stored for origin (raw token value redacted); {binding_note}",
    }
