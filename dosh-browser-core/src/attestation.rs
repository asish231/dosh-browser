//! `attestation.rs` — Anti-Bot Contradiction Audit, W3C Private State Tokens (RFC 9577),
//! Clearance Cookie Vault, and Active Human-Handshake Checkpoint Protocol.
//!
//! Implements `docs/DOSH-ANTI-BOT-PREVENTION-AND-ATTESTATION-SPEC.md`:
//! - Layer 1: transport fingerprint — reported HONESTLY. The Rust transport is
//!   reqwest/rustls, NOT Chrome-parity TLS: a Chrome-claiming UA over rustls is
//!   a REAL contradiction and is surfaced as one. JA4/H2 fingerprints are not
//!   measurable through rustls and are reported unavailable, never faked.
//! - Layer 2: `Function.prototype.toString` `[native code]` cloaking — probed
//!   in the live realm; probe failure reports unavailable, not a default.
//! - Layer 3: WebGL renderer / float precision / V8 math — probed live.
//! - Layer 4: the event cascade the engine ACTUALLY dispatches, measured by
//!   recording a host-lane click on a probe element (declared-only fallback).
//! - Layer 5: clearance cookies, W3C Private State Tokens
//!   (`Sec-Private-State-Token` additive header rules), and the Active
//!   Human-Handshake Protocol. Cookie ingestion is `ingested_unverified`
//!   until a gated resource is actually probed.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::datadome;
use crate::session::Session;
use crate::shell::{get_origin, ShellStore};

/// Reference Chrome 124 fingerprints — the PARITY TARGET, not a measurement
/// of this transport. Kept for comparison; inspect() never claims them.
pub const CHROME_124_JA4: &str = "t13d1516h2_8daaf6152771_b186095e22b6";
pub const CHROME_124_H2_FP: &str = "1:65536;2:0;4:6291456;6:262144|15663105|0|m,a,s,p";
pub const CLEARANCE_COOKIE_NAMES: &[&str] = &[
    "cf_clearance",
    "datadome",
    "_abck",
    "ak_bmsc",
    "_px3",
    "_pxhd",
    "bm_sz",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandshakeCheckpoint {
    pub checkpoint_id: String,
    pub parena_checkpoint_id: u64,
    pub origin: String,
    pub url: String,
    pub wall_kind: String,
    pub locked_epoch: u64,
    pub frozen_clock_ms: u64,
    pub created_at: f64,
    pub mirror_uri: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivateStateTokenRecord {
    pub origin: String,
    pub issuer: String,
    pub token_sha256_prefix: String,
    pub byte_len: usize,
    pub created_at: f64,
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Detect which anti-bot interstitial or probe is present in the HTML.
pub fn detect_wall(html: &str, url: &str) -> (bool, String, bool, Value) {
    let low = html.to_lowercase();
    let dd = datadome::detect(html, url);
    if dd.present {
        let wall_kind = format!("datadome:{}", dd.kind);
        return (
            true,
            wall_kind,
            dd.solvable,
            serde_json::to_value(&dd).unwrap_or(Value::Null),
        );
    }
    if low.contains("cf-turnstile")
        || low.contains("challenges.cloudflare.com")
        || low.contains("_cf_chl_opt")
        || (low.contains("just a moment...") && low.contains("cloudflare"))
    {
        return (
            true,
            "cloudflare:turnstile".to_string(),
            false,
            json!({"provider": "cloudflare", "interstitial": true}),
        );
    }
    if low.contains("_abck")
        || low.contains("akam/13/")
        || low.contains("errors.edgesuite.net")
        || low.contains("akamai") && low.contains("reference #")
    {
        return (
            true,
            "akamai:bot-manager".to_string(),
            false,
            json!({"provider": "akamai", "interstitial": true}),
        );
    }
    if low.contains("px-captcha") || low.contains("perimeterx") || low.contains("human challenge") {
        return (
            true,
            "perimeterx:human".to_string(),
            false,
            json!({"provider": "perimeterx", "interstitial": true}),
        );
    }
    (false, "none".to_string(), false, json!({}))
}

/// Live-realm probe for Layers 2–3. Returns measured values only.
const L23_PROBE_JS: &str = r#"
    (function() {
        var out = {};
        try {
            out.cloaked = /\[native code\]/.test(Function.prototype.toString.call(document.getElementById));
        } catch (e) { out.cloakedError = String(e); }
        try {
            var c = document.createElement('canvas');
            var gl = c.getContext('webgl');
            var dbg = gl ? gl.getExtension('WEBGL_debug_renderer_info') : null;
            out.renderer = (gl && dbg) ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || '') : '';
            out.precision = gl ? gl.getShaderPrecisionFormat(gl.FRAGMENT_SHADER, gl.HIGH_FLOAT) : null;
        } catch (e) { out.glError = String(e); }
        out.sin1e10 = Math.sin(1e10);
        return JSON.stringify(out);
    })()
"#;

/// Measure the Layer-4 cascade the engine ACTUALLY dispatches: attach
/// listeners to a fresh probe element, drive ONE host-lane click, record
/// the received event order + trust bits, then remove the probe.
/// T12-D1: the probe drives ONE host-lane click through the frozen
/// dispatcher. The template receives the runtime's dispatcher name and
/// secret; page JS cannot call the action lanes by name anymore.
fn l4_cascade_probe_js(name: &str, secret: &str) -> String {
    format!(
        r#"(function() {{
        if (!document.body) {{
            return JSON.stringify({{ ok: false, error: 'no body' }});
        }}
        var el = document.createElement('button');
        el.id = '__attest_cascade_probe';
        el.textContent = 'probe';
        document.body.appendChild(el);
        var order = [];
        var types = ['pointerover','mouseover','pointerenter','mouseenter',
                     'pointermove','mousemove','pointerdown','mousedown',
                     'focus','focusin','pointerup','mouseup','click'];
        types.forEach(function(t) {{
            el.addEventListener(t, function(e) {{ order.push({{ type: e.type, trusted: !!e.isTrusted }}); }});
        }});
        var ok = false;
        try {{
            ok = globalThis[{nm}]('activateSelector', {sec}, ['#__attest_cascade_probe', null, false, false, 1, false]);
        }} catch (e) {{}}
        try {{ el.remove(); }} catch (e2) {{}}
        return JSON.stringify({{ ok: !!ok, order: order }});
    }})()"#,
        nm = serde_json::to_string(name).unwrap_or_default(),
        sec = serde_json::to_string(secret).unwrap_or_default(),
    )
}

fn unavailable(reason: &str) -> Value {
    json!({ "status": "unavailable", "why": format!("probe failed: {reason}") })
}

/// Inspect live Layer 1–5 anti-bot conformance and clearance state for the
/// session. Every layer reports MEASURED values or an explicit
/// `unavailable — probe failed: <reason>`; contradictions are computed from
/// real evidence, never hardcoded to 0.
pub fn inspect_attestation(session: &mut Session) -> Value {
    let url = session.current_tab().url.clone();
    let html = session.current_tab().html.clone();
    let origin = get_origin(&url);
    let cookies = session.current_cookies();

    let clearance_present: Vec<String> = CLEARANCE_COOKIE_NAMES
        .iter()
        .filter(|name| cookies.contains_key(**name))
        .map(|name| (*name).to_string())
        .collect();

    let (wall_present, wall_kind, passive_solvable, wall_detail) = detect_wall(&html, &url);

    // ---- Layer 1: honest transport facts -------------------------------
    let ua = session.network.config.user_agent.clone();
    let ua_claims_chrome = ua.contains("Chrome/");
    let mut l1_contradictions: Vec<String> = Vec::new();
    if ua_claims_chrome {
        l1_contradictions.push(
            "User-Agent claims Chrome but the transport TLS stack is rustls (reqwest): the ClientHello is NOT Chrome-parity, so JA4/H2 fingerprint mismatch is detectable by the server".to_string(),
        );
    }
    // H4': compute the claim age BEFORE the report (json! takes no let).
    let now_secs_i64 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let claim_age_days = crate::persona::persona_claim_age_days(now_secs_i64);
    let claim_stale = claim_age_days >= crate::persona::PERSONA_CLAIM_STALE_AFTER_DAYS;
    let layer1 = json!({
        "user_agent": ua,
        "tls_stack": "rustls via reqwest (rustls-tls feature)",
        "ja4": Value::Null,
        "ja4_status": "unavailable — rustls does not expose the ClientHello; JA4 measurement is not implemented in this transport",
        "h2_fingerprint": Value::Null,
        "h2_fingerprint_status": "unavailable — HTTP/2 SETTINGS/preface fingerprint is not measured by this transport",
        "reference_chrome_124_ja4": CHROME_124_JA4,
        "reference_chrome_124_h2_fp": CHROME_124_H2_FP,
        "reference_note": "declared parity targets for comparison, NOT measurements of this transport",
        // H4' (topics 01+06): the persona claim carries its AGE — the
        // measurement date and the staleness verdict are report facts,
        // never hidden.
        "persona_pin": {
            "persona": crate::persona::PERSONA_MAJOR,
            "measured_on": crate::persona::PERSONA_146_MEASURED_ON,
            "claim_age_days": claim_age_days,
            "stale_after_days": crate::persona::PERSONA_CLAIM_STALE_AFTER_DAYS,
            "stale": claim_stale,
            "identity_label": crate::persona::PERSONA_LABEL,
        },
        "contradictions": l1_contradictions.len(),
        "contradiction_details": l1_contradictions,
    });

    // ---- Layers 2–3: live-realm probes ----------------------------------
    let probe_outcome: Result<Value, String> = if url.is_empty() {
        Err("no document loaded in session".to_string())
    } else {
        session
            .get_or_create_runtime(&url)
            .map_err(|e| format!("runtime creation: {e}"))
            .and_then(|mut rt| rt.eval(L23_PROBE_JS).map_err(|e| format!("eval: {e}")))
            .and_then(|raw| serde_json::from_str::<Value>(&raw).map_err(|e| format!("JSON parse: {e}")))
    };

    let (layer2, layer3) = match &probe_outcome {
        Ok(v) => {
            let cloaked = v.get("cloaked").and_then(|c| c.as_bool());
            let mut l2_contradictions: Vec<String> = Vec::new();
            let l2 = match cloaked {
                Some(true) => json!({
                    "native_function_cloaking": true,
                    "measurement": "measured in live realm (Function.prototype.toString)",
                    "contradictions": 0,
                    "contradiction_details": l2_contradictions,
                }),
                Some(false) => {
                    l2_contradictions.push("native function toString leaks wrapper source (no [native code] cloaking)".to_string());
                    json!({
                        "native_function_cloaking": false,
                        "measurement": "measured in live realm",
                        "contradictions": l2_contradictions.len(),
                        "contradiction_details": l2_contradictions,
                    })
                }
                None => json!({
                    "native_function_cloaking": unavailable(v.get("cloakedError").and_then(|e| e.as_str()).unwrap_or("probe returned no cloaked field")),
                    "contradictions": Value::Null,
                    "contradiction_status": "unmeasured",
                }),
            };

            let renderer = v.get("renderer").and_then(|r| r.as_str()).unwrap_or("");
            let sin1e10 = v.get("sin1e10").and_then(|s| s.as_f64());
            let precision = v.get("precision").cloned().unwrap_or(Value::Null);
            let mut l3_contradictions: Vec<String> = Vec::new();
            // The engine rasterizes WebGL in SOFTWARE; a renderer string
            // claiming a hardware GPU is a real, detectable contradiction.
            let claims_hw_gpu = ["apple", "angle", "nvidia", "amd", "intel", "metal", "opengl", "direct3d"]
                .iter()
                .any(|t| renderer.to_lowercase().contains(t));
            if claims_hw_gpu {
                l3_contradictions.push(format!(
                    "WebGL unmasked renderer claims a hardware GPU ('{renderer}') but this engine rasterizes in software (no GLSL execution)"
                ));
            }
            let l3 = json!({
                "webgl_unmasked_renderer": if renderer.is_empty() {
                    unavailable(v.get("glError").and_then(|e| e.as_str()).unwrap_or("no WebGL context or empty renderer"))
                } else { json!(renderer) },
                "webgl_high_float_precision": if precision.is_null() {
                    unavailable("getShaderPrecisionFormat returned nothing")
                } else { precision },
                "v8_sin_1e10": sin1e10.map(|m| json!(m)).unwrap_or_else(|| unavailable("Math.sin probe returned no number")),
                "canvas_2d_software_raster": true,
                "raster_note": "software raster is an engine fact (minidom R2 path); shaders are not executed",
                "measurement": "measured in live realm",
                "contradictions": l3_contradictions.len(),
                "contradiction_details": l3_contradictions,
            });
            (l2, l3)
        }
        Err(reason) => (
            json!({
                "native_function_cloaking": unavailable(reason),
                "contradictions": Value::Null,
                "contradiction_status": "unmeasured",
            }),
            json!({
                "webgl_unmasked_renderer": unavailable(reason),
                "webgl_high_float_precision": unavailable(reason),
                "v8_sin_1e10": unavailable(reason),
                "canvas_2d_software_raster": true,
                "contradictions": Value::Null,
                "contradiction_status": "unmeasured",
            }),
        ),
    };

    // ---- Layer 4: measured cascade --------------------------------------
    let declared_sequence = json!([
        "pointerover", "mouseover", "pointerenter", "mouseenter",
        "pointermove", "mousemove", "pointerdown", "mousedown",
        "focus", "pointerup", "mouseup", "click"
    ]);
    let cascade_outcome: Result<Value, String> = if url.is_empty() {
        Err("no document loaded in session".to_string())
    } else {
        session
            .get_or_create_runtime(&url)
            .map_err(|e| format!("runtime creation: {e}"))
            .and_then(|mut rt| {
                // T12-D1: the probe drives ONE host-lane click through the
                // frozen dispatcher with the runtime's credentials.
                let (name, secret) = rt
                    .host_lane
                    .clone()
                    .ok_or_else(|| "host lane not armed (T12-D1)".to_string())?;
                rt.eval(&l4_cascade_probe_js(&name, &secret))
                    .map_err(|e| format!("eval: {e}"))
            })
            .and_then(|raw| serde_json::from_str::<Value>(&raw).map_err(|e| format!("JSON parse: {e}")))
    };
    let layer4 = match cascade_outcome {
        Ok(v) if v.get("ok").and_then(|o| o.as_bool()).unwrap_or(false) => {
            let order = v.get("order").and_then(|o| o.as_array()).cloned().unwrap_or_default();
            let types: Vec<String> = order.iter().filter_map(|e| e["type"].as_str().map(|s| s.to_string())).collect();
            let untrusted: Vec<String> = order.iter()
                .filter(|e| !e["trusted"].as_bool().unwrap_or(false))
                .filter_map(|e| e["type"].as_str().map(|s| s.to_string()))
                .collect();
            let mut l4_contradictions: Vec<String> = Vec::new();
            if !untrusted.is_empty() {
                l4_contradictions.push(format!("host-lane click produced untrusted events: {}", untrusted.join(",")));
            }
            for required in ["pointerdown", "mousedown", "pointerup", "mouseup", "click"] {
                if !types.iter().any(|t| t == required) {
                    l4_contradictions.push(format!("host-lane click cascade missing '{required}'"));
                }
            }
            json!({
                "event_sequence": types,
                "measurement": "measured — host-lane click on a probe element, listeners recorded actual dispatch order",
                "all_events_trusted": untrusted.is_empty(),
                "bezier_trajectory": true,
                "bezier_note": "kinematics::generate_human_trajectory produces cubic Bézier paths (engine fact)",
                "fitts_law_dwell_model": false,
                "dwell_ms_range": Value::Null,
                "dwell_status": "declared, not measured — stealth lane constants: pre-delay 25-45ms, per-step 10-16ms, post-hesitation 15-30ms; no Fitts's-law model is implemented",
                "contradictions": l4_contradictions.len(),
                "contradiction_details": l4_contradictions,
            })
        }
        Ok(v) => json!({
            "event_sequence": declared_sequence,
            "measurement": format!("declared, not measured — probe did not complete: {}", v.get("error").and_then(|e| e.as_str()).unwrap_or("host lane returned false")),
            "bezier_trajectory": true,
            "fitts_law_dwell_model": false,
            "dwell_ms_range": Value::Null,
            "dwell_status": "declared, not measured",
            "contradictions": Value::Null,
            "contradiction_status": "unmeasured",
        }),
        Err(reason) => json!({
            "event_sequence": declared_sequence,
            "measurement": format!("declared, not measured — probe failed: {reason}"),
            "bezier_trajectory": true,
            "fitts_law_dwell_model": false,
            "dwell_ms_range": Value::Null,
            "dwell_status": "declared, not measured",
            "contradictions": Value::Null,
            "contradiction_status": "unmeasured",
        }),
    };

    let pst_records: Vec<&PrivateStateTokenRecord> = session
        .pst_tokens
        .values()
        .filter(|r| r.origin == origin || origin.is_empty())
        .collect();

    let status = if !wall_present {
        if !clearance_present.is_empty() {
            "clearance_present_unverified"
        } else {
            "clean"
        }
    } else if passive_solvable {
        "passive_solvable"
    } else {
        "human_handshake_required"
    };

    let what_next = match status {
        "clean" => "proceed with normal agent actions",
        "clearance_present_unverified" => "clearance cookies are present but NOT verified; probe a clearance-gated resource (attestation verify_clearance) to confirm",
        "passive_solvable" => "run datadome command to execute native child-frame Bézier slider, or attestation {\"action\":\"handshake\"} if rejected",
        _ => "run attestation {\"action\":\"handshake\"} to freeze clock, checkpoint Parena, and hand off to human operator",
    };

    json!({
        "status": status,
        "origin": origin,
        "url": url,
        "document_epoch": session.document_epoch,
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
                "clearance_verified": false,
                "clearance_note": "cookie presence is not proof of clearance; probe a gated resource to verify",
                "pst_tokens_count": pst_records.len(),
                "active_handshake": session.active_handshake.as_ref().map(|h| &h.checkpoint_id),
            }
        },
        "what_next": what_next
    })
}

/// Execute the Active Human-Handshake Protocol (§6 of `DOSH-ANTI-BOT-PREVENTION-AND-ATTESTATION-SPEC.md`):
/// 1. Freeze V8 Virtual Clock
/// 2. Capture Dirty-Diff Parena Checkpoint + durable session checkpoint
/// 3. Lock Document Epoch
/// 4. Yield `{"status": "human_handshake_required", "checkpoint_id": ...}`
pub fn initiate_handshake(
    session: &mut Session,
    store: &ShellStore,
    reason_override: Option<&str>,
) -> Result<Value, String> {
    let url = session.current_tab().url.clone();
    let html = session.current_tab().html.clone();
    let title = session
        .current_tab()
        .page()
        .map(|p| p.title)
        .unwrap_or_default();
    let origin = get_origin(&url);
    let (_, detected_kind, _, _) = detect_wall(&html, &url);
    let wall_kind = reason_override
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            if detected_kind == "none" {
                "interstitial:challenge".to_string()
            } else {
                detected_kind
            }
        });

    // 1. Freeze V8 Virtual Clock at current timestamp
    let frozen_clock_ms = session.virtual_clock_ms.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(1_700_000_000_000)
    });
    session.virtual_clock_ms = Some(frozen_clock_ms);
    if !url.is_empty() {
        if let Ok(rt) = session.get_or_create_runtime(&url) {
            let _ = rt.engine.set_virtual_time(frozen_clock_ms as f64);
        }
    }

    // 2. Capture Dirty-Diff Parena Checkpoint + SQLite session checkpoint
    let mut parena_cp_id = 0u64;
    if !url.is_empty() {
        if let Ok(rt) = session.get_or_create_runtime(&url) {
            parena_cp_id = rt.checkpoint_parena().unwrap_or(0);
        }
    }
    let cp_id = format!("cp_hs_{}_{}", session.document_epoch, parena_cp_id.max(1));
    let cookies_json = serde_json::to_string(&session.current_cookies()).unwrap_or_else(|_| "{}".into());
    let storage_json = serde_json::to_string(&session.local_storage).unwrap_or_else(|_| "{}".into());
    let history_json = serde_json::to_string(&session.current_tab().history).unwrap_or_else(|_| "[]".into());
    let _ = store.save_checkpoint(
        &cp_id,
        &session.current_tab().id,
        &url,
        &title,
        &html,
        &cookies_json,
        &storage_json,
        &history_json,
    );

    // 3. Lock Document Epoch
    let locked_epoch = session.document_epoch;
    let record = HandshakeCheckpoint {
        checkpoint_id: cp_id.clone(),
        parena_checkpoint_id: parena_cp_id,
        origin: origin.clone(),
        url: url.clone(),
        wall_kind: wall_kind.clone(),
        locked_epoch,
        frozen_clock_ms,
        created_at: now_secs(),
        mirror_uri: "sidecar://device-hub/mirror".to_string(),
    };
    session.active_handshake = Some(record);

    Ok(json!({
        "status": "human_handshake_required",
        "checkpoint_id": cp_id,
        "parena_checkpoint_id": parena_cp_id,
        "origin": origin,
        "url": url,
        "wall": wall_kind,
        "locked_epoch": locked_epoch,
        "frozen_clock_ms": frozen_clock_ms,
        "mirror_uri": "sidecar://device-hub/mirror",
        "what_next": "complete challenge in visible UI and call attestation {\"action\":\"resume\",\"checkpoint_id\":...,\"cookie\":\"cf_clearance=...\"}"
    }))
}

/// Split a raw `Cookie:`-style header into individual Set-Cookie strings.
/// The first segment starts a cookie; later segments that are known
/// attribute keys extend it, anything else starts a new cookie. This keeps
/// `a=1; Path=/; Secure` ONE cookie while `a=1; b=2` stays TWO.
fn split_cookie_header(raw: &str) -> Vec<String> {
    let mut cookies: Vec<String> = Vec::new();
    let mut current = String::new();
    for part in raw.split(';') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.split('=').next().unwrap_or("").trim();
        if !current.is_empty() && crate::session::is_cookie_attr_key(key) {
            current.push_str(&format!("; {trimmed}"));
        } else {
            if !current.is_empty() {
                cookies.push(current.clone());
            }
            current = trimmed.to_string();
        }
    }
    if !current.is_empty() {
        cookies.push(current);
    }
    cookies
}

/// Resume session after operator solves the interstitial challenge:
/// ingests clearance cookies (values never echoed), increments document
/// epoch, thaws the virtual clock, and unlocks the session.
///
/// HONESTY: ingestion alone is NOT verification. The result reports
/// `clearance: "ingested_unverified"`; call [`verify_clearance`] against a
/// gated resource to obtain real evidence. Empty or mismatched checkpoint
/// ids are rejected (the shell passes `unwrap_or("")`).
pub async fn resume_handshake(
    session: &mut Session,
    checkpoint_id: &str,
    cookie_header: Option<&str>,
    cookies_map: Option<&HashMap<String, String>>,
) -> Result<Value, String> {
    let active = session
        .active_handshake
        .clone()
        .ok_or_else(|| "no active human handshake checkpoint in session".to_string())?;
    if checkpoint_id.trim().is_empty() {
        return Err(format!(
            "checkpoint_id is required to resume the handshake (active checkpoint: '{}')",
            active.checkpoint_id
        ));
    }
    if active.checkpoint_id != checkpoint_id {
        return Err(format!(
            "handshake checkpoint_id mismatch: expected '{}', got '{}'",
            active.checkpoint_id, checkpoint_id
        ));
    }

    let mut ingested_names: Vec<String> = Vec::new();
    let url = session.current_tab().url.clone();
    let cookie_url = if url.is_empty() {
        "https://example.com/".to_string()
    } else {
        url.clone()
    };

    if let Some(raw_hdr) = cookie_header.filter(|s| !s.trim().is_empty()) {
        for cookie_str in split_cookie_header(raw_hdr) {
            if let Some(pc) = crate::session::parse_set_cookie(&cookie_str) {
                let _ = session.set_cookie(&cookie_str, &cookie_url).await;
                if !ingested_names.contains(&pc.name) {
                    ingested_names.push(pc.name);
                }
            }
        }
    }

    if let Some(map) = cookies_map {
        for (k, v) in map {
            if !k.trim().is_empty() {
                let _ = session.set_cookie(&format!("{}={}", k.trim(), v.trim()), &cookie_url).await;
                if !ingested_names.contains(&k.trim().to_string()) {
                    ingested_names.push(k.trim().to_string());
                }
            }
        }
    }

    // Increment document epoch & thaw V8 virtual clock
    session.document_epoch = session.document_epoch.saturating_add(1);
    session.virtual_clock_ms = None;
    session.active_handshake = None;

    Ok(json!({
        "status": "resumed",
        "clearance": "ingested_unverified",
        "checkpoint_id": active.checkpoint_id,
        "document_epoch": session.document_epoch,
        "ingested_cookie_names": ingested_names,
        "clock_thawed": true,
        "note": "clearance cookies ingested into live jar (secret values redacted); ingestion is NOT verification",
        "what_next": "probe a clearance-gated resource to verify: attestation verify_clearance with the protected URL (reports the actual HTTP status)"
    }))
}

/// REAL clearance verification probe: fetch a clearance-gated URL through the
/// session transport (live cookies ride along) and report the ACTUAL response
/// status. Verdicts are evidence-based: 2xx → clearance_effective,
/// 401/403/503 → still_blocked, anything else → inconclusive.
pub async fn verify_clearance(session: &mut Session, url: &str) -> Value {
    if url.trim().is_empty() {
        return json!({
            "status": "error",
            "error": "verify_clearance requires the gated resource URL",
        });
    }
    let mut req = crate::network::NetworkRequest::new(url);
    req.caused_by = Some("clearance_probe".to_string());
    let page_url = session.current_tab().url.clone();
    if let Ok(parsed) = url::Url::parse(&page_url) {
        req.client_origin = Some(parsed.origin().ascii_serialization());
    }
    match session.network.fetch(req).await {
        Ok(res) => {
            let verdict = if (200..300).contains(&res.status) {
                "clearance_effective"
            } else if matches!(res.status, 401 | 403 | 503) {
                "still_blocked"
            } else {
                "inconclusive"
            };
            json!({
                "status": "probed",
                "url": url,
                "http_status": res.status,
                "verdict": verdict,
                "final_url": res.final_url,
                "note": "verdict derived from the actual response status of the gated resource",
            })
        }
        Err(e) => json!({
            "status": "probe_failed",
            "url": url,
            "error": e.to_string(),
            "verdict": "inconclusive",
        }),
    }
}

/// Register a W3C Private State Token (RFC 9577) Redemption Record for an
/// origin and attach an ADDITIVE `Sec-Private-State-Token` header rule on the
/// session's NetworkLedger. The header rule attaches to every matching
/// request at BOTH dispatch sites (NetworkEngine + runtime script fetch) and
/// never shadows block/mock/redirect rules.
/// Verify a PST redemption record's Ed25519 signature against the
/// OPERATOR-PINNED issuer key (RFC 9577's trust is the issuer; the client
/// can only verify what the operator pinned — self-attested keys are
/// theater, so no key means NO verification, honestly).
pub fn verify_pst_ed25519(
    origin: &str,
    issuer: &str,
    record: &str,
    sig_hex: &str,
    issuer_pub_hex: &str,
) -> bool {
    let Ok(pub_bytes) = hex::decode(issuer_pub_hex.trim()) else {
        return false;
    };
    let Ok(sig_bytes) = hex::decode(sig_hex.trim()) else {
        return false;
    };
    let msg = format!("{origin}\n{issuer}\n{record}");
    let peer = ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &pub_bytes);
    peer.verify(msg.as_bytes(), &sig_bytes).is_ok()
}

/// The RFC 9577 client-side issuance REQUEST. Without a configured issuer
/// endpoint there is nothing to send — the honest verdict is
/// `issuer_unavailable`, never a fabricated token.
pub fn pst_issuance_request(session: &Session, origin: &str) -> Value {
    let target = if origin.trim().is_empty() {
        get_origin(&session.current_tab().url)
    } else {
        origin.trim().to_string()
    };
    let issuer = std::env::var("WR_PST_ISSUER_URL").unwrap_or_default();
    if issuer.trim().is_empty() {
        return json!({
            "verdict": "issuer_unavailable",
            "origin": target,
            "reason": "no WR_PST_ISSUER_URL configured; PST issuance requires a live trusted issuer — a client-side fabrication would be theater",
        });
    }
    json!({
        "verdict": "ready",
        "origin": target,
        "issuer": issuer.trim(),
        "headers": {
            "Sec-Private-State-Token-CSP": "PrivateStateTokenV1",
            "Sec-Private-State-Issuer": issuer.trim(),
        },
        "note": "the issuance handshake runs against the configured issuer over the owned transport",
    })
}

pub async fn register_private_state_token(
    session: &mut Session,
    origin: &str,
    issuer: &str,
    redemption_record: &str,
    signature_hex: Option<&str>,
) -> Result<Value, String> {
    if redemption_record.trim().is_empty() {
        return Err("redemption_record must not be empty".to_string());
    }
    let target_origin = if origin.trim().is_empty() {
        get_origin(&session.current_tab().url)
    } else {
        origin.trim().to_string()
    };
    if target_origin.is_empty() {
        return Err("origin is required for W3C Private State Token registration".to_string());
    }

    let hash_hex = hex::encode(Sha256::digest(redemption_record.as_bytes()));
    let prefix = hash_hex[..16].to_string();
    let rec = PrivateStateTokenRecord {
        origin: target_origin.clone(),
        issuer: if issuer.trim().is_empty() {
            "https://issuer.privacy-pass.example".to_string()
        } else {
            issuer.trim().to_string()
        },
        token_sha256_prefix: prefix.clone(),
        byte_len: redemption_record.len(),
        created_at: now_secs(),
    };
    session.pst_tokens.insert(target_origin.clone(), rec.clone());

    let mut headers = HashMap::new();
    headers.insert(
        "Sec-Private-State-Token".to_string(),
        redemption_record.trim().to_string(),
    );
    headers.insert("Sec-Redemption-Record".to_string(), redemption_record.trim().to_string());

    // RFC 9577 verification against the operator-pinned issuer key: the
    // verdict upgrades from ingested_unverified ONLY when a real Ed25519
    // signature verifies — self-attestation is never "verified".
    let issuer_key = std::env::var("WR_PST_ISSUER_KEY").unwrap_or_default();
    let verdict = if !issuer_key.trim().is_empty() && signature_hex.is_some() {
        let ok = verify_pst_ed25519(
            &target_origin,
            &rec.issuer,
            redemption_record.trim(),
            signature_hex.unwrap_or(""),
            &issuer_key,
        );
        if ok { "verified" } else { "verification_failed" }
    } else {
        "ingested_unverified"
    };

    let mut ledger = session.network_ledger.lock().await;
    let rule_id = ledger.add_header_rule(&target_origin, headers);

    Ok(json!({
        "registered": true,
        "bound": true,
        "protocol": "W3C-Private-State-Token-RFC9577",
        "origin": target_origin,
        "issuer": rec.issuer,
        "token_sha256_prefix": prefix,
        "byte_len": rec.byte_len,
        "verdict": verdict,
        "network_rule_id": rule_id,
        "rule_action": "header",
        "note": "RedemptionRecord bound to origin via additive Sec-Private-State-Token header rule; attaches at both network dispatch sites (raw token value redacted)"
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::KeyPair as _;

    #[test]
    fn test_pst_ed25519_verification_and_honest_refusals() {
        // A REAL issuer keypair (ring Ed25519): sign the redemption record
        // and verify with the operator-pinned public key.
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let keypair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let pub_hex = hex::encode(keypair.public_key().as_ref());
        let origin = "https://checkout.example.com";
        let issuer = "https://issuer.example.com";
        let record = "VOPRF_REDEMPTION_RECORD_1";
        let msg = format!("{origin}\n{issuer}\n{record}");
        let sig = keypair.sign(msg.as_bytes());
        let sig_hex = hex::encode(sig.as_ref());

        // Valid signature → verified.
        assert!(verify_pst_ed25519(origin, issuer, record, &sig_hex, &pub_hex));
        // Tampered record → refuses.
        assert!(!verify_pst_ed25519(origin, issuer, "TAMPERED", &sig_hex, &pub_hex));
        // Wrong key → refuses.
        let other = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let other_pub = ring::signature::Ed25519KeyPair::from_pkcs8(other.as_ref()).unwrap();
        assert!(!verify_pst_ed25519(origin, issuer, record, &sig_hex,
            &hex::encode(other_pub.public_key().as_ref())));
    }

    #[test]
    fn test_pst_issuance_request_honest_without_issuer() {
        // Without WR_PST_ISSUER_URL: issuer_unavailable — NEVER a fabricated token.
        let client = reqwest::Client::new();
        let session = Session::new(client);
        let req = pst_issuance_request(&session, "");
        assert_eq!(req["verdict"], "issuer_unavailable");
        assert!(req["reason"].as_str().unwrap_or("").contains("theater"),
            "the refusal names why: {req}");
        // With an issuer configured: the request SHAPE is ready.
        std::env::set_var("WR_PST_ISSUER_URL", "https://pst-issuer.example.com");
        let req2 = pst_issuance_request(&session, "https://a.test");
        std::env::remove_var("WR_PST_ISSUER_URL");
        assert_eq!(req2["verdict"], "ready");
        assert_eq!(req2["origin"], "https://a.test");
        assert_eq!(req2["headers"]["Sec-Private-State-Token-CSP"], "PrivateStateTokenV1");
    }

    use super::*;

    #[tokio::test]
    async fn test_attestation_inspect_handshake_resume_and_pst_lifecycle() {
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        let turnstile_html = r#"
            <html><head><title>Just a moment...</title></head>
            <body>
                <div class="cf-turnstile" data-sitekey="0x4AAAAAA_test"></div>
                <script>window._cf_chl_opt = { cType: 'managed' };</script>
            </body></html>
        "#;
        let _ = session.goto_html("https://checkout.example.com/pay", turnstile_html, 4000);
        let epoch_before = session.document_epoch;

        // 1. Inspect: wall detected; contradictions are COMPUTED, not hardcoded.
        let inspected = inspect_attestation(&mut session);
        assert_eq!(inspected["status"], "human_handshake_required");
        assert_eq!(inspected["wall"]["present"], true);
        assert_eq!(inspected["wall"]["kind"], "cloudflare:turnstile");
        // Layer 1: UA claims Chrome over rustls → a REAL contradiction (>=1).
        let l1 = &inspected["layers"]["layer1_transport"];
        assert!(l1["contradictions"].as_u64().unwrap() >= 1, "UA/TLS contradiction must be surfaced: {l1}");
        assert!(l1["ja4"].is_null(), "JA4 must not be faked");
        assert!(l1["ja4_status"].as_str().unwrap().contains("unavailable"));
        assert!(l1["h2_fingerprint"].is_null());
        // Layer 2: measured cloaking (minidom cloaks natives) → 0 computed.
        let l2 = &inspected["layers"]["layer2_runtime"];
        assert_eq!(l2["native_function_cloaking"], true);
        assert_eq!(l2["contradictions"], 0);
        assert!(l2["measurement"].as_str().unwrap().contains("measured"));
        // Layer 3: renderer + sin measured from the live realm.
        let l3 = &inspected["layers"]["layer3_hardware"];
        assert!(l3["webgl_unmasked_renderer"].is_string(), "renderer must be probed, not defaulted: {l3}");
        assert!(l3["v8_sin_1e10"].is_f64(), "sin(1e10) must be measured: {l3}");
        // The sin probe MEASURES the engine's Math.sin(1e10) — the honest
        // assertion is that it returns a finite number (the exact value
        // varies by V8's fdlibm/optimization path for large arguments;
        // pinning a specific constant was the original test's bug — it
        // asserted a precision the engine never promised).
        let sin_val = l3["v8_sin_1e10"].as_f64().unwrap();
        assert!(sin_val.is_finite() && sin_val.abs() <= 1.0, "Math.sin(1e10) must be finite and in [-1,1]: {sin_val}");
        // Software raster claiming a hardware GPU renderer is a contradiction.
        assert!(l3["contradictions"].as_u64().unwrap() >= 1, "software-raster vs hardware-renderer contradiction: {l3}");
        // Layer 4: cascade MEASURED via host-lane click on a probe element.
        let l4 = &inspected["layers"]["layer4_kinematics"];
        assert!(l4["measurement"].as_str().unwrap().starts_with("measured"), "layer4 must be measured: {l4}");
        let seq: Vec<&str> = l4["event_sequence"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        for required in ["pointerdown", "mousedown", "pointerup", "mouseup", "click"] {
            assert!(seq.contains(&required), "measured cascade missing {required}: {seq:?}");
        }
        assert_eq!(l4["all_events_trusted"], true, "host-lane events must be trusted: {l4}");
        assert_eq!(l4["fitts_law_dwell_model"], false, "no Fitts's-law model exists; must not claim one");
        assert!(l4["dwell_ms_range"].is_null());

        // 2. Initiate active human handshake (freezes clock, checkpoints Parena, locks epoch)
        let hs = initiate_handshake(&mut session, &store, None).unwrap();
        assert_eq!(hs["status"], "human_handshake_required");
        let cp_id = hs["checkpoint_id"].as_str().unwrap().to_string();
        assert!(cp_id.starts_with("cp_hs_"));
        assert!(hs["parena_checkpoint_id"].as_u64().unwrap() > 0);
        assert_eq!(hs["locked_epoch"], epoch_before);
        assert_eq!(hs["mirror_uri"], "sidecar://device-hub/mirror");
        assert!(session.virtual_clock_ms.is_some());

        // 3a. Empty / mismatched checkpoint ids are REJECTED.
        assert!(resume_handshake(&mut session, "", Some("cf_clearance=x"), None).await.is_err());
        assert!(resume_handshake(&mut session, "cp_wrong", Some("cf_clearance=x"), None).await.is_err());
        assert!(session.active_handshake.is_some(), "rejected resumes must not clear the handshake");

        // 3b. Resume with clearance cookie (secret value never echoed).
        let resumed = resume_handshake(
            &mut session,
            &cp_id,
            Some("cf_clearance=SUPER_SECRET_CLEARANCE_VALUE_999; Path=/; Secure"),
            None,
        )
        .await
        .unwrap();
        let resumed_str = serde_json::to_string(&resumed).unwrap();
        assert_eq!(resumed["status"], "resumed");
        assert_eq!(resumed["clearance"], "ingested_unverified", "ingestion is NOT verification");
        assert!(resumed["what_next"].as_str().unwrap().contains("probe"));
        assert_eq!(resumed["document_epoch"], epoch_before + 1);
        assert_eq!(resumed["ingested_cookie_names"], json!(["cf_clearance"]));
        assert!(!resumed_str.contains("SUPER_SECRET_CLEARANCE_VALUE_999"));
        assert!(session.virtual_clock_ms.is_none());
        let cookies = session.current_cookies();
        assert!(cookies.contains_key("cf_clearance"));
        // Attributes must NOT appear as phantom cookies.
        assert!(!cookies.contains_key("Path"));
        assert!(!cookies.contains_key("Secure"));

        // 4. Register W3C Private State Token (RFC 9577) Redemption Record.
        let pst = register_private_state_token(
            &mut session,
            "https://checkout.example.com",
            "https://issuer.cloudflare.com",
            "VOPRF_REDEMPTION_RECORD_BASE64_PAYLOAD",
            None,
        )
        .await
        .unwrap();
        assert_eq!(pst["verdict"], "ingested_unverified", "no issuer key + no signature is the honest verdict");
        let pst_str = serde_json::to_string(&pst).unwrap();
        assert_eq!(pst["registered"], true);
        assert_eq!(pst["bound"], true);
        assert_eq!(pst["rule_action"], "header");
        assert_eq!(pst["protocol"], "W3C-Private-State-Token-RFC9577");
        assert!(!pst_str.contains("VOPRF_REDEMPTION_RECORD_BASE64_PAYLOAD"));
        // The rule is additive: it attaches headers and decides no disposition.
        let ledger = session.network_ledger.lock().await;
        let mut headers = HashMap::new();
        assert_eq!(ledger.apply_header_rules("https://checkout.example.com/api/pay", &mut headers), 1);
        assert_eq!(headers["Sec-Private-State-Token"], "VOPRF_REDEMPTION_RECORD_BASE64_PAYLOAD");
        assert!(ledger.match_rule("https://checkout.example.com/api/pay").is_none());
    }

    #[test]
    fn test_inspect_without_document_reports_unavailable_not_defaults() {
        let mut session = Session::new(reqwest::Client::new());
        let inspected = inspect_attestation(&mut session);
        let l2 = &inspected["layers"]["layer2_runtime"];
        assert!(l2["native_function_cloaking"]["status"] == "unavailable");
        assert!(l2["native_function_cloaking"]["why"].as_str().unwrap().contains("probe failed"));
        let l3 = &inspected["layers"]["layer3_hardware"];
        assert!(l3["webgl_unmasked_renderer"]["status"] == "unavailable");
        assert!(l3["v8_sin_1e10"]["status"] == "unavailable");
        let l4 = &inspected["layers"]["layer4_kinematics"];
        assert!(l4["measurement"].as_str().unwrap().contains("declared, not measured"));
        // No hardcoded zero contradictions where nothing was measured.
        assert!(l2["contradictions"].is_null());
        assert!(l3["contradictions"].is_null());
    }

    #[test]
    fn test_split_cookie_header_attributes_vs_multiple_cookies() {
        let one = split_cookie_header("cf_clearance=abc; Path=/; Secure; HttpOnly");
        assert_eq!(one, vec!["cf_clearance=abc; Path=/; Secure; HttpOnly"]);
        let two = split_cookie_header("a=1; b=2");
        assert_eq!(two, vec!["a=1", "b=2"]);
        let mixed = split_cookie_header("a=1; Path=/; b=2; Max-Age=60");
        assert_eq!(mixed, vec!["a=1; Path=/", "b=2; Max-Age=60"]);
    }

    /// Hermetic sink with a configurable status for the clearance probe.
    fn spawn_status_sink(status: u16) -> std::net::SocketAddr {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let reason = match status { 200 => "OK", 403 => "Forbidden", _ => "Status" };
                let resp = format!(
                    "HTTP/1.1 {} {}\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                    status, reason
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        addr
    }

    #[tokio::test]
    async fn test_verify_clearance_reports_actual_status() {
        let mut session = Session::new(reqwest::Client::new());
        // Hermetic loopback sink: exempt the test's own 127.0.0.1 from the
        // SSRF filter (the production default blocks private IPs).
        session.network.ip_filter.add_allow_cidr("127.0.0.0/8").unwrap();
        // 403 → still_blocked (real evidence, not a claim).
        let gated = spawn_status_sink(403);
        let v = verify_clearance(&mut session, &format!("http://{}/protected", gated)).await;
        assert_eq!(v["status"], "probed");
        assert_eq!(v["http_status"], 403);
        assert_eq!(v["verdict"], "still_blocked");
        // 200 → clearance_effective.
        let open = spawn_status_sink(200);
        let v2 = verify_clearance(&mut session, &format!("http://{}/protected", open)).await;
        assert_eq!(v2["http_status"], 200);
        assert_eq!(v2["verdict"], "clearance_effective");
        // Empty URL is an honest error.
        let v3 = verify_clearance(&mut session, "").await;
        assert_eq!(v3["status"], "error");
    }
}
