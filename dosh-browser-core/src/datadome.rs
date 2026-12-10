//! `datadome.rs` — Native DataDome challenge detection, HTTP protocol extraction,
//! and child-frame realm slider execution for `dosh-browser-core`.
//!
//! Mirrors `webresearch/engine/datadome.py`:
//! - Extracts `var dd = {...}` interstitial parameters (`cid`, `hsh`, `t`, `s`, `e`, `host`)
//!   and constructs the canonical `geo.captcha-delivery.com/captcha/` protocol URL.
//! - Distinguishes `hard-block` (`t: 'bv'`, IP blacklisted, no widget) from
//!   `captcha` (`t: 'fe'`, interactive slider widget).
//! - Evaluates widget geometry inside the isolated child-frame V8 realm and
//!   dispatches a humanized cubic Bézier trajectory (`kinematics::generate_human_trajectory`)
//!   using the full W3C PointerEvents + MouseEvents cascade.
//! - Reports outcomes honestly (`ok | needs_human | needs_new_ip` + `what_next`);
//!   never fabricates clearance tokens.

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use url::Url;

use crate::kinematics::generate_human_trajectory;
use crate::session::Session;

pub const CHALLENGE_HOST: &str = "captcha-delivery.com";
pub const CHALLENGE_IFRAME_MARKER: &str = "geo.captcha-delivery.com";

const BLOCK_MARKERS: &[&str] = &[
    "ct.captcha-delivery.com/c.js",
    CHALLENGE_IFRAME_MARKER,
    "data-dd-captcha-container",
    "dd-response-page",
];

const GEOMETRY_JS: &str = r#"
(() => {
  const box = (el) => {
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { x: r.x, y: r.y, width: r.width, height: r.height };
  };
  const handle = document.querySelector('.sliderContainer .slider');
  const target = document.querySelector('.sliderTarget');
  const container = document.querySelector('.sliderContainer');
  const canvas = document.querySelector('#captcha__puzzle canvas');
  const audio = document.querySelector('.audio-captcha-track');
  const pass = document.getElementById('analyticsCaptchaPassed');
  const frame = document.querySelector('#captcha__frame');
  return JSON.stringify({
    handle: box(handle),
    target: box(target),
    container: box(container),
    canvasSize: canvas ? { w: canvas.width, h: canvas.height } : null,
    audioSrc: audio ? audio.src : '',
    passed: pass ? pass.getAttribute('data-analytics-captcha-passed') : null,
    widgetMode: frame ? frame.className : '',
    bodyClass: document.body ? document.body.className : ''
  });
})()
"#;

const PASS_JS: &str = r#"
(() => {
  const pass = document.getElementById('analyticsCaptchaPassed');
  return pass ? pass.getAttribute('data-analytics-captcha-passed') : null;
})()
"#;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DataDomeDetection {
    pub present: bool,
    pub kind: String, // "captcha" | "hard-block" | ""
    pub variant: String, // "" | "fe" | "bv"
    pub request_id: String,
    pub hash_key: String,
    pub challenge_url: String,
    pub network_flagged: bool,
    pub flagged_ip: String,
    pub detail: String,
    pub solvable: bool,
    pub frames: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SolveAttempt {
    pub dragged: bool,
    pub distance: f64,
    pub handle_box: Option<Value>,
    pub pass_signal: Option<String>,
    pub passed: bool,
    pub cookie_set: bool,
    pub notes: String,
    /// Which dispatch lane produced the events. Always the engine's host
    /// drag lane ("host_drag") — never page-realm event construction.
    #[serde(default)]
    pub lane: String,
    /// Number of trajectory points handed to the host lane.
    #[serde(default)]
    pub trajectory_points: usize,
}

/// Extract the `var dd = {...}` interstitial configuration object and
/// build the canonical `geo.captcha-delivery.com/captcha/` protocol URL.
pub fn extract_dd_params(html: &str, referer: &str) -> HashMap<String, String> {
    let mut params = HashMap::new();
    if html.is_empty() {
        return params;
    }

    for key in ["cid", "hsh", "t", "s", "e", "host", "cp"] {
        let pattern = format!(r#"(?:['"]|\b){key}['"]?\s*:\s*['"]([^'"]*)['"]"#);
        if let Ok(re) = Regex::new(&pattern) {
            if let Some(cap) = re.captures(html).and_then(|c| c.get(1)) {
                params.insert(key.to_string(), cap.as_str().to_string());
            }
        }
    }
    if !params.contains_key("s") {
        if let Ok(re_s) = Regex::new(r#"(?:['"]|\b)s['"]?\s*:\s*(\d+)"#) {
            if let Some(cap) = re_s.captures(html).and_then(|c| c.get(1)) {
                params.insert("s".to_string(), cap.as_str().to_string());
            }
        }
    }

    if params.contains_key("cid") && params.contains_key("hsh") {
        let host = params
            .get("host")
            .cloned()
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| "geo.captcha-delivery.com".to_string());
        if let Ok(mut u) = Url::parse(&format!("https://{host}/captcha/")) {
            let cid = params.get("cid").cloned().unwrap_or_default();
            let hsh = params.get("hsh").cloned().unwrap_or_default();
            let t = params.get("t").cloned().unwrap_or_else(|| "fe".to_string());
            let s = params.get("s").cloned().unwrap_or_default();
            let e = params.get("e").cloned().unwrap_or_default();
            u.query_pairs_mut()
                .append_pair("initialCid", &cid)
                .append_pair("hash", &hsh)
                .append_pair("cid", &cid)
                .append_pair("t", &t)
                .append_pair("referer", referer)
                .append_pair("s", &s)
                .append_pair("e", &e);
            params.insert("challenge_url".to_string(), u.to_string());
        }
    }

    params
}

/// Classify a page body as clean content, a solvable widget (`t='fe'`), or a hard block (`t='bv'`).
pub fn detect(html: &str, referer: &str) -> DataDomeDetection {
    if html.is_empty() {
        return DataDomeDetection::default();
    }
    let low = html.to_lowercase();
    if !BLOCK_MARKERS.iter().any(|m| low.contains(m)) {
        return DataDomeDetection::default();
    }

    let dd_params = extract_dd_params(html, referer);
    let variant = dd_params.get("t").cloned().unwrap_or_default();
    let request_id = dd_params.get("cid").cloned().unwrap_or_default();
    let hash_key = dd_params.get("hsh").cloned().unwrap_or_default();
    let challenge_url = dd_params.get("challenge_url").cloned().unwrap_or_default();

    let mut is_hard_block = low.contains("dd-response-page--hard-block") || variant == "bv";
    if low.contains("dd-response-page--captcha") && variant != "bv" {
        is_hard_block = false;
    }
    let kind = if is_hard_block {
        "hard-block".to_string()
    } else {
        "captcha".to_string()
    };
    let solvable = kind == "captcha" && variant != "bv";

    let flagged_ip = Regex::new(r"IP (\d{1,3}(?:\.\d{1,3}){3})")
        .ok()
        .and_then(|re| re.captures(html))
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .unwrap_or_default();
    let network_flagged = html.contains("Automated (bot) activity on your network");

    let detail = if is_hard_block {
        "hard block: no widget to solve"
    } else {
        "widget iframe present"
    }
    .to_string();

    let frames = BLOCK_MARKERS
        .iter()
        .filter(|m| low.contains(**m))
        .map(|m| (*m).to_string())
        .collect();

    DataDomeDetection {
        present: true,
        kind,
        variant,
        request_id,
        hash_key,
        challenge_url,
        network_flagged,
        flagged_ip,
        detail,
        solvable,
        frames,
    }
}

async fn find_challenge_frame_selector(session: &mut Session) -> Option<String> {
    let docs = session.ensure_frame_docs().await;
    for fdoc in &docs {
        if fdoc.url.contains(CHALLENGE_HOST)
            || fdoc.seed_src.contains(CHALLENGE_HOST)
            || fdoc.html.to_lowercase().contains("slidercontainer")
        {
            return Some(fdoc.ref_id.clone());
        }
    }
    docs.first().map(|d| d.ref_id.clone())
}

/// Execute one humanized Bézier slider drag inside the child challenge frame realm.
pub async fn solve_slider_in_session(session: &mut Session, overshoot: f64) -> SolveAttempt {
    let Some(frame_sel) = find_challenge_frame_selector(session).await else {
        return SolveAttempt {
            dragged: false,
            notes: "no native challenge frame loaded".to_string(),
            ..Default::default()
        };
    };

    let Ok((_ref_id, _furl, mut frame_rt)) = session.get_or_create_frame_runtime(&frame_sel).await else {
        return SolveAttempt {
            dragged: false,
            notes: "failed to initialize challenge frame runtime".to_string(),
            ..Default::default()
        };
    };

    let geom_raw = frame_rt.eval(GEOMETRY_JS).unwrap_or_default();
    let geom: Value = serde_json::from_str(&geom_raw).unwrap_or(Value::Null);
    let Some(handle) = geom.get("handle").filter(|h| h.is_object()) else {
        let body_cls = geom
            .get("bodyClass")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_lowercase();
        let reason = if body_cls.contains("hard-block") {
            "hard-block variant: DataDome is not offering a challenge"
        } else if !geom
            .get("audioSrc")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .is_empty()
        {
            "no slider in this challenge variant: audio-only variant"
        } else {
            "no slider rendered"
        };
        return SolveAttempt {
            dragged: false,
            notes: reason.to_string(),
            ..Default::default()
        };
    };

    let handle_w = handle["width"].as_f64().unwrap_or(40.0).max(20.0);
    let hx = handle["x"].as_f64().unwrap_or(10.0) + handle_w / 2.0;
    let hy = handle["y"].as_f64().unwrap_or(10.0) + handle["height"].as_f64().unwrap_or(40.0) / 2.0;
    let container_w = geom
        .get("container")
        .and_then(|c| c.get("width"))
        .and_then(|v| v.as_f64())
        .unwrap_or(260.0)
        .max(200.0);
    let target_obj = geom
        .get("target")
        .filter(|t| t.is_object())
        .or_else(|| geom.get("container").filter(|c| c.is_object()));
    let mut tx = match target_obj {
        Some(t) => t["x"].as_f64().unwrap_or(hx + 222.0) + t["width"].as_f64().unwrap_or(40.0) / 2.0,
        None => hx + 222.0,
    };
    if (tx - hx).abs() < 20.0 {
        tx = hx + (container_w - handle_w).max(180.0);
    }
    let ty = hy;
    let distance = tx - hx;

    // Bézier kinematics (read-only kinematics module), then dispatch through
    // the ENGINE'S HOST DRAG LANE (__dragSelector via Runtime::apply_action).
    // The engine's internal trusted dispatcher produces the full
    // pointerover→…→pointerdown→pointermove*→pointerup cascade with
    // isTrusted:true BY CONSTRUCTION. No event init dicts are built here and
    // no trust bits are ever forged — the trust-gate contract forbids it.
    let target_x = tx + overshoot;
    let traj_pts = generate_human_trajectory((hx, hy), (target_x, ty), 22);
    let mut trajectory: Vec<Value> = Vec::with_capacity(traj_pts.len() + 1);
    // First point anchors the drag start (movement 0): __executeDrag derives
    // startX/startY from traj[0].x - traj[0].movementX.
    trajectory.push(json!({"x": hx, "y": hy, "movementX": 0.0, "movementY": 0.0, "dt": 0}));
    let mut prev = (hx, hy);
    for (x, y) in traj_pts {
        let x = (x * 100.0).round() / 100.0;
        let y = (y * 100.0).round() / 100.0;
        trajectory.push(json!({
            "x": x, "y": y,
            "movementX": ((x - prev.0) * 100.0).round() / 100.0,
            "movementY": ((y - prev.1) * 100.0).round() / 100.0,
            "dt": 12,
        }));
        prev = (x, y);
    }
    let traj_len = trajectory.len();
    let dx = target_x - hx;
    let dy = ty - hy;

    let drag_payload = json!({
        "kind": "drag",
        "selector": ".sliderContainer .slider",
        "occurrence": 1,
        "dx": dx,
        "dy": dy,
        "steps": 22,
        "trajectory": trajectory,
        "stealth": true,
    });
    if let Err(e) = frame_rt.apply_action(&drag_payload) {
        return SolveAttempt {
            dragged: false,
            distance,
            notes: format!("host drag lane failed: {e}"),
            lane: "host_drag".to_string(),
            ..Default::default()
        };
    }
    let action_err = frame_rt
        .eval("String(globalThis.__lastActionError || '')")
        .unwrap_or_default();
    if !action_err.trim().is_empty() {
        return SolveAttempt {
            dragged: false,
            distance,
            notes: format!("host drag lane reported: {}", action_err.trim()),
            lane: "host_drag".to_string(),
            ..Default::default()
        };
    }

    let mut pass_signal: Option<String> = None;
    for _ in 0..3 {
        let _ = frame_rt.drain_timers();
        let pass_raw = frame_rt.eval(PASS_JS).unwrap_or_default();
        let sig = if pass_raw.is_empty() || pass_raw == "null" || pass_raw == "undefined" {
            None
        } else {
            Some(pass_raw.trim_matches('"').to_string())
        };
        if sig.is_some() {
            pass_signal = sig;
            break;
        }
    }
    let passed = pass_signal.as_deref() == Some("true");
    let cookie_set = session.current_cookies().contains_key("datadome");

    SolveAttempt {
        dragged: true,
        distance,
        handle_box: Some(json!({"x": hx, "y": hy, "target_x": target_x, "target_y": ty})),
        pass_signal,
        passed,
        cookie_set,
        notes: "Bézier trajectory dispatched through the engine host drag lane (__dragSelector); events trusted by construction".to_string(),
        lane: "host_drag".to_string(),
        trajectory_points: traj_len,
    }
}

/// Run the full DataDome protocol inspection + native frame solver loop.
pub async fn solve(session: &mut Session, retries: usize) -> Value {
    let html = session.current_tab().html.clone();
    let target_url = session.current_tab().url.clone();
    if html.is_empty() {
        return json!({
            "ok": false,
            "verdict": "no_document",
            "reason": "no document loaded in session",
            "what_next": "open a URL before running datadome inspection"
        });
    }

    let detection = detect(&html, &target_url);
    if !detection.present {
        return json!({
            "ok": true,
            "verdict": "clean",
            "reason": "page is not a DataDome challenge",
            "target_url": target_url,
            "detection": detection,
            "what_next": "proceed with normal page actions"
        });
    }

    if !detection.solvable {
        return json!({
            "ok": false,
            "verdict": "needs_new_ip",
            "reason": format!(
                "DataDome served '{}' (variant={}); no interactive widget is present",
                detection.kind,
                if detection.variant.is_empty() { "none" } else { &detection.variant }
            ),
            "target_url": target_url,
            "detection": detection,
            "what_next": "rotate egress IP or residential proxy; hard-block (t=bv) cannot be solved client-side"
        });
    }

    let mut attempts = Vec::new();
    let max_tries = retries.clamp(1, 4);
    for idx in 0..max_tries {
        let overshoot = if idx == 0 { 1.0 } else { -1.5 * idx as f64 };
        let att = solve_slider_in_session(session, overshoot).await;
        let ok_now = att.passed || att.cookie_set;
        attempts.push(att);
        if ok_now {
            return json!({
                "ok": true,
                "verdict": "ok",
                "target_url": target_url,
                "detection": detection,
                "attempts": attempts,
                "what_next": "clearance verified; reload or continue task"
            });
        }
    }

    json!({
        "ok": false,
        "verdict": "needs_human",
        "reason": "slider trajectory executed in native frame realm without server clearance",
        "target_url": target_url,
        "detection": detection,
        "attempts": attempts,
        "what_next": "call attestation {\"action\":\"handshake\"} to freeze clock, checkpoint Parena, and hand off to human operator"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_dd_params_and_detect_variants() {
        let fe_html = r#"
            <html><body class="dd-response-page dd-response-page--captcha">
            <script>
            var dd = {'cid':'AHrlqAAAAAMA_test','hsh':'A1B2C3D4','t':'fe','s':46694,'e':'9988','host':'geo.captcha-delivery.com'};
            </script>
            <iframe src="https://geo.captcha-delivery.com/captcha/?initialCid=AHrlqAAAAAMA_test"></iframe>
            </body></html>
        "#;
        let det = detect(fe_html, "https://www.booking.com/hotel");
        assert!(det.present);
        assert_eq!(det.kind, "captcha");
        assert_eq!(det.variant, "fe");
        assert!(det.solvable);
        assert_eq!(det.request_id, "AHrlqAAAAAMA_test");
        assert!(det.challenge_url.contains("geo.captcha-delivery.com/captcha/"));
        assert!(det.challenge_url.contains("hash=A1B2C3D4"));

        let bv_html = r#"
            <html><body class="dd-response-page dd-response-page--hard-block">
            <p>Automated (bot) activity on your network (IP 203.0.113.42)</p>
            <script>var dd = {'cid':'BLOCKED123','hsh':'DEAD','t':'bv'};</script>
            </body></html>
        "#;
        let bv_det = detect(bv_html, "https://www.tripadvisor.com/");
        assert!(bv_det.present);
        assert_eq!(bv_det.kind, "hard-block");
        assert_eq!(bv_det.variant, "bv");
        assert!(!bv_det.solvable);
        assert!(bv_det.network_flagged);
        assert_eq!(bv_det.flagged_ip, "203.0.113.42");
    }

    #[tokio::test]
    async fn test_solve_slider_via_host_lane_trusted_order_and_coords() {
        let client = reqwest::Client::new();
        let mut session = Session::new(client);
        // The widget records EVERY received event (type/coords/trust) into
        // __ddEvents and only passes on a trusted pointerdown → ≥5 trusted
        // pointermoves → pointerup sequence. Trust is asserted on events the
        // ENGINE's host lane produced — the solver never builds event inits.
        let parent_html = r#"
            <html><body class="dd-response-page dd-response-page--captcha">
            <script>var dd = {'cid':'CID_LIVE_1','hsh':'HSH_1','t':'fe'};</script>
            <iframe id="dd-frame" src="https://geo.captcha-delivery.com/captcha/?cid=CID_LIVE_1"
                srcdoc="<html><body><div class='sliderContainer' style='width:260px;height:40px'><div class='slider' style='width:40px;height:40px'></div><div class='sliderTarget' style='left:200px;width:40px;height:40px'></div></div><div id='analyticsCaptchaPassed' data-analytics-captcha-passed='false'></div><script>globalThis.__ddEvents=[];var ptrDown=false,ptrMoves=0;function rec(e){globalThis.__ddEvents.push({type:e.type,x:e.clientX,y:e.clientY,trusted:!!e.isTrusted});}['pointerover','mouseover','pointerdown','mousedown','pointermove','mousemove','pointerup','mouseup','click'].forEach(function(t){document.addEventListener(t,rec,true);});document.querySelector('.slider').addEventListener('pointerdown',function(e){if(e.isTrusted)ptrDown=true;});document.addEventListener('pointermove',function(e){if(ptrDown&&e.isTrusted)ptrMoves++;});document.querySelector('.slider').addEventListener('pointerup',function(e){if(ptrDown&&ptrMoves>=5&&e.isTrusted){document.getElementById('analyticsCaptchaPassed').setAttribute('data-analytics-captcha-passed','true');}});</script></body></html>">
            </iframe>
            </body></html>
        "#;
        let _ = session.goto_html("https://protected.example.com/checkout", parent_html, 5000);
        let res = solve(&mut session, 1).await;
        assert_eq!(res["ok"], true, "solve result: {res}");
        assert_eq!(res["verdict"], "ok");
        let att = &res["attempts"][0];
        assert_eq!(att["passed"], true);
        assert_eq!(att["lane"], "host_drag");
        assert!(att["trajectory_points"].as_u64().unwrap() >= 6);
        assert!(att["distance"].as_f64().unwrap() > 100.0, "slider must travel a real distance");

        // Read back the events the page ACTUALLY received from the host lane.
        let frame_sel = find_challenge_frame_selector(&mut session).await.unwrap();
        let (_rid, _furl, mut frame_rt) = session.get_or_create_frame_runtime(&frame_sel).await.unwrap();
        let events_raw = frame_rt.eval("JSON.stringify(globalThis.__ddEvents || [])").unwrap();
        let events: Vec<Value> = serde_json::from_str(&events_raw).unwrap();
        assert!(!events.is_empty(), "host lane must have dispatched events");
        // Every event the widget received is trusted (host-lane construction).
        assert!(events.iter().all(|e| e["trusted"].as_bool() == Some(true)), "untrusted event in host lane cascade: {events_raw}");
        let types: Vec<&str> = events.iter().filter_map(|e| e["type"].as_str()).collect();
        let down_pos = types.iter().position(|t| *t == "pointerdown").expect("pointerdown dispatched");
        let up_pos = types.iter().rposition(|t| *t == "pointerup").expect("pointerup dispatched");
        let first_move = types.iter().position(|t| *t == "pointermove").expect("pointermove dispatched");
        assert!(down_pos < first_move && first_move < up_pos, "dispatch order must be down → moves → up: {types:?}");
        assert!(types.iter().filter(|t| **t == "pointermove").count() >= 5, "Bézier trajectory must produce ≥5 moves");
        // Coordinates: pointerdown at the handle center, pointerup at target.
        let hb = att["handle_box"].clone();
        let down = &events[down_pos];
        assert!((down["x"].as_f64().unwrap() - hb["x"].as_f64().unwrap()).abs() < 1.5, "down coords must match handle: {down} vs {hb}");
        assert!((down["y"].as_f64().unwrap() - hb["y"].as_f64().unwrap()).abs() < 1.5);
        let up = &events[up_pos];
        assert!((up["x"].as_f64().unwrap() - hb["target_x"].as_f64().unwrap()).abs() < 1.5, "up coords must match target: {up} vs {hb}");
    }

    #[tokio::test]
    async fn test_solve_hard_block_verdict_needs_new_ip() {
        let mut session = Session::new(reqwest::Client::new());
        let bv_html = r#"
            <html><body class="dd-response-page dd-response-page--hard-block">
            <p>Automated (bot) activity on your network (IP 203.0.113.42)</p>
            <script>var dd = {'cid':'BLOCKED123','hsh':'DEAD','t':'bv'};</script>
            </body></html>
        "#;
        session.goto_html("https://blocked.example.com/", bv_html, 4000).unwrap();
        let res = solve(&mut session, 2).await;
        assert_eq!(res["ok"], false);
        assert_eq!(res["verdict"], "needs_new_ip");
        assert!(res["what_next"].as_str().unwrap().contains("IP"));
    }

    #[tokio::test]
    async fn test_solve_clean_page_verdict() {
        let mut session = Session::new(reqwest::Client::new());
        session.goto_html("https://clean.example.com/", "<html><body><p>hello</p></body></html>", 2000).unwrap();
        let res = solve(&mut session, 1).await;
        assert_eq!(res["verdict"], "clean");
        assert_eq!(res["ok"], true);
    }
}
