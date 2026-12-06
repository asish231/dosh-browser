//! `step.rs` — Agent-Native Step API for RL/Evaluation.
//!
//! One step = capture before-state → apply the action through the session's
//! HOST action lanes (trusted dispatch, never forged events) → capture
//! after-state → identity-keyed DOM delta + network/console deltas → reward
//! events derived from REAL signals (navigation, mutation, JS errors,
//! dialogs). `done_condition` is evaluated honestly against the after-state.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::session::Session;
use crate::types::{AcdBlock, Target};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepObservation {
    pub acd_blocks: Vec<AcdBlock>,
    pub actions: Vec<Target>,
    pub network_delta: Vec<Value>,
    pub console_delta: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepResult {
    pub observation: StepObservation,
    pub delta: Value,
    pub done: bool,
    pub reward_events: Vec<RewardEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewardEvent {
    pub kind: String,
    pub signal: i32,
    pub description: String,
}

/// Everything a step compares, captured at one instant.
struct StepState {
    url: String,
    html: String,
    epoch: u64,
    acd: crate::types::Acd,
    actions: Vec<Target>,
    ledger_cursor: u64,
    console_cursor: usize,
    dialog_cursor: usize,
}

async fn capture_state(session: &mut Session) -> StepState {
    let (url, html) = {
        let tab = session.current_tab();
        (tab.url.clone(), tab.html.clone())
    };
    let actions = if html.is_empty() {
        Vec::new()
    } else {
        crate::actions::extract_actions(&html, &url, 1000)
    };
    let links = crate::links::links(&html, &url, 50);
    let title = crate::session::extract_title(&html);
    let acd = crate::acd::build_acd(&url, &title, &html, &actions, &links, &[], &json!({}), 200);
    let ledger_cursor = {
        let ledger = session.network_ledger.lock().await;
        ledger.query(0, 0, "")["latest_id"].as_u64().unwrap_or(0)
    };
    StepState {
        url,
        html,
        epoch: session.document_epoch,
        acd,
        actions,
        ledger_cursor,
        console_cursor: session.console_logs.len(),
        dialog_cursor: session.last_dialogs.len(),
    }
}

/// Evaluate a done condition against the after-state. Supported forms:
/// - `url:<substring>` / `url_matches:<substring>` — current URL contains it
/// - `selector:<css>` / `css:<css>` — an element matching the CSS exists
/// - bare string: tried as a CSS selector first, then as a URL substring
/// Returns (done, honest explanation).
fn evaluate_done(condition: &str, after: &StepState) -> (bool, String) {
    let cond = condition.trim();
    if cond.is_empty() {
        return (false, "no done_condition supplied".to_string());
    }
    let (kind, payload) = if let Some(rest) = cond.strip_prefix("url:").or_else(|| cond.strip_prefix("url_matches:")) {
        ("url", rest)
    } else if let Some(rest) = cond.strip_prefix("selector:").or_else(|| cond.strip_prefix("css:")) {
        ("selector", rest)
    } else {
        ("bare", cond)
    };
    let url_hit = |p: &str| after.url.contains(p);
    let selector_hit = |p: &str| -> Result<bool, String> {
        use kuchiki::traits::TendrilSink;
        let dom = kuchiki::parse_html().one(after.html.clone());
        let mut sel = dom.select(p).map_err(|e| format!("invalid selector '{p}': {e:?}"))?;
        Ok(sel.next().is_some())
    };
    match kind {
        "url" => (
            url_hit(payload),
            format!("url '{}' {} contain '{}'", after.url, if url_hit(payload) { "does" } else { "does not" }, payload),
        ),
        "selector" => match selector_hit(payload) {
            Ok(hit) => (hit, format!("selector '{payload}' {} in the after-state DOM", if hit { "present" } else { "absent" })),
            Err(e) => (false, e),
        },
        _ => match selector_hit(payload) {
            Ok(true) => (true, format!("bare condition matched as CSS selector '{payload}'")),
            Ok(false) => (
                url_hit(payload),
                format!("bare condition: no DOM match for '{payload}'; URL substring {}", if url_hit(payload) { "matched" } else { "did not match" }),
            ),
            Err(_) => (
                url_hit(payload),
                format!("bare condition: not a valid selector; URL substring {}", if url_hit(payload) { "matched" } else { "did not match" }),
            ),
        },
    }
}

/// Drive an async session future from a SYNC call site (the shell's `step`
/// arm is sync). Multi-thread runtime → `block_in_place`; current-thread or
/// no runtime → a scoped helper thread with its own current-thread runtime
/// (blocking the outer worker directly would deadlock it).
pub(crate) fn drive_async<F, T>(fut: F) -> Result<T, String>
where
    F: std::future::Future<Output = Result<T, String>> + Send,
    T: Send,
{
    match tokio::runtime::Handle::try_current() {
        Ok(handle) if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => {
            tokio::task::block_in_place(|| handle.block_on(fut))
        }
        Ok(_) => std::thread::scope(|s| {
            s.spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| format!("step bridge runtime: {e}"))?;
                rt.block_on(fut)
            })
            .join()
            .map_err(|_| "step bridge thread panicked".to_string())?
        }),
        Err(_) => {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| format!("step bridge runtime: {e}"))?;
            rt.block_on(fut)
        }
    }
}

/// Sync shell-compatible form of [`step_async`] (same contract).
pub fn step(
    session: &mut Session,
    action: Option<&Value>,
    done_condition: Option<&str>,
) -> Result<StepResult, String> {
    drive_async(step_async(session, action, done_condition))
}

/// Sync shell-compatible form of [`reset_async`] (same contract).
pub fn reset(session: &mut Session, url: &str) -> Result<StepObservation, String> {
    drive_async(reset_async(session, url))
}

/// Execute one agent step: apply action through the session host lanes,
/// observe the delta, compute reward signals from real evidence.
///
/// `action` forms:
/// - `null` — observation-only step (no action, no reward events)
/// - a JSON string — treated as a click on that action ref/selector
/// - an object — `{"kind": "click|type|press_key|drag|goto|text_select", ...}`
///   dispatched via `Session::apply_action` (ref or selector addressing).
///
/// Action failures propagate as `Err` — a failed actuation is never reported
/// as a successful step.
pub async fn step_async(
    session: &mut Session,
    action: Option<&Value>,
    done_condition: Option<&str>,
) -> Result<StepResult, String> {
    let before = capture_state(session).await;

    // Apply the action through the HOST lane (trusted by construction).
    let mut action_error: Option<String> = None;
    let action_desc = match action {
        None => Value::Null,
        Some(Value::String(ref_id)) => {
            let payload = json!({ "kind": "click", "ref": ref_id });
            match session.apply_action(&payload).await {
                Ok(_) => payload,
                Err(e) => {
                    action_error = Some(e.clone());
                    json!({ "kind": "click", "ref": ref_id, "error": e })
                }
            }
        }
        Some(obj) => match session.apply_action(obj).await {
            Ok(_) => obj.clone(),
            Err(e) => {
                action_error = Some(e.clone());
                let mut o = obj.clone();
                o["error"] = json!(e);
                o
            }
        },
    };
    if let Some(e) = action_error {
        return Err(format!("step action failed: {e}"));
    }

    let after = capture_state(session).await;

    // Identity-keyed DOM delta (content-hash + locator keyed, via acd::diff_acd).
    let dom_delta = crate::acd::diff_acd(&before.acd, &after.acd);
    let navigated = before.url != after.url;

    // Network delta: ledger records created after the before-cursor.
    let network_delta: Vec<Value> = {
        let ledger = session.network_ledger.lock().await;
        ledger.query(before.ledger_cursor, 200, "")["records"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    // Console delta: entries appended since the before-cursor.
    let console_delta: Vec<Value> = session
        .console_logs
        .iter()
        .skip(before.console_cursor)
        .cloned()
        .collect();
    let dialog_delta: Vec<Value> = session
        .last_dialogs
        .iter()
        .skip(before.dialog_cursor)
        .cloned()
        .collect();

    // Reward events from REAL signals only.
    let mut reward_events: Vec<RewardEvent> = Vec::new();
    if action.is_some() {
        if navigated {
            reward_events.push(RewardEvent {
                kind: "navigation".to_string(),
                signal: 1,
                description: format!("URL changed: {} -> {}", before.url, after.url),
            });
        }
        let mutated = dom_delta["mutated_count"].as_u64().unwrap_or(0);
        let removed = dom_delta["removed_block_ids"].as_array().map(|a| a.len()).unwrap_or(0);
        if mutated > 0 || removed > 0 {
            reward_events.push(RewardEvent {
                kind: "dom_mutation".to_string(),
                signal: 1,
                description: format!("{mutated} ACD blocks changed/added, {removed} removed (identity-keyed diff)"),
            });
        }
        let new_errors: Vec<&Value> = console_delta
            .iter()
            .filter(|c| c["level"].as_str() == Some("error"))
            .collect();
        if !new_errors.is_empty() {
            reward_events.push(RewardEvent {
                kind: "js_error".to_string(),
                signal: -1,
                description: format!(
                    "{} console error(s) during step, first: {}",
                    new_errors.len(),
                    new_errors[0]["message"].as_str().unwrap_or("").chars().take(160).collect::<String>()
                ),
            });
        }
        if !dialog_delta.is_empty() {
            reward_events.push(RewardEvent {
                kind: "dialog".to_string(),
                signal: 0,
                description: format!("{} dialog(s) opened; answer via respond_dialog before continuing", dialog_delta.len()),
            });
        }
        if reward_events.is_empty() {
            reward_events.push(RewardEvent {
                kind: "no_effect".to_string(),
                signal: 0,
                description: "action executed through the host lane; no DOM/network/console/dialog change observed".to_string(),
            });
        }
    }

    let (done, done_detail) = match done_condition {
        Some(cond) if !cond.trim().is_empty() => evaluate_done(cond, &after),
        _ => (false, "no done_condition supplied".to_string()),
    };

    let delta = json!({
        "url_before": before.url,
        "url_after": after.url,
        "navigated": navigated,
        "document_epoch_before": before.epoch,
        "document_epoch_after": after.epoch,
        "dom": dom_delta,
        "network_record_count": network_delta.len(),
        "console_entry_count": console_delta.len(),
        "dialog_count": dialog_delta.len(),
        "action": action_desc,
        "done_evaluation": done_detail,
    });

    Ok(StepResult {
        observation: StepObservation {
            acd_blocks: after.acd.blocks,
            actions: after.actions,
            network_delta,
            console_delta,
        },
        delta,
        done,
        reward_events,
    })
}

/// Reset environment to initial state (for episodic RL): a REAL navigation
/// through the session transport, then a fresh observation.
pub async fn reset_async(session: &mut Session, url: &str) -> Result<StepObservation, String> {
    if url.trim().is_empty() {
        return Err("reset requires a non-empty url".to_string());
    }
    session.goto(url, 8000).await.map_err(|e| format!("reset navigation failed: {e}"))?;
    let state = capture_state(session).await;
    Ok(StepObservation {
        acd_blocks: state.acd.blocks,
        actions: state.actions,
        network_delta: Vec::new(),
        console_delta: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::Client;

    /// Real captured page (quotes.toscrape.com), read-only fixture.
    const QUOTES_HTML: &str = include_str!("../../tests/fixtures/quotes_toscrape.html");

    #[tokio::test]
    async fn test_step_observation_only_over_captured_markup() {
        let mut session = Session::new(Client::new());
        session.goto_html("https://quotes.toscrape.com/", QUOTES_HTML, 8000).unwrap();
        let res = step_async(&mut session, None, None).await.unwrap();
        assert!(!res.done);
        assert!(res.reward_events.is_empty(), "observation-only step has no reward signals");
        assert!(!res.observation.acd_blocks.is_empty(), "real page must yield ACD blocks");
        assert!(!res.observation.actions.is_empty(), "real page must yield an action surface");
        // The captured page has a Login link.
        assert!(res.observation.actions.iter().any(|a| a.tag == "a" && a.text.contains("Login")));
        assert_eq!(res.delta["navigated"], false);
    }

    #[tokio::test]
    async fn test_step_click_mutation_reward_and_done_selector() {
        let mut session = Session::new(Client::new());
        // NOTE: the ACD block builder only emits block-level content
        // (h1-h6/p/li/pre/blockquote/table). A fixture with just a button
        // and a div yields ZERO blocks — correct behavior, but the mutation
        // test needs at least one block element that the click mutates.
        let html = r#"<!DOCTYPE html><html><body>
            <h1>Counter Demo</h1>
            <button id="counter-btn">Count: 0</button>
            <p id="status">idle</p>
            <script>
                var count = 0;
                var btn = document.getElementById("counter-btn");
                btn.addEventListener("click", function() {
                    count++;
                    btn.textContent = "Count: " + count;
                    document.getElementById("status").textContent = "clicked-" + count;
                });
            </script>
        </body></html>"#;
        session.goto_html("https://counter.example.com/", html, 8000).unwrap();

        // Find the button's ref on the real action surface.
        let before = step_async(&mut session, None, None).await.unwrap();
        let btn_ref = before.observation.actions.iter()
            .find(|a| a.tag == "button")
            .map(|a| a.ref_id.clone())
            .expect("button must be on the action surface");

        let res = step_async(&mut session, Some(&json!({"kind": "click", "ref": btn_ref})), Some("selector:#status"))
            .await
            .unwrap();
        assert_eq!(res.delta["dom"]["mutated_count"].as_u64().unwrap() > 0, true, "click must mutate ACD blocks: {}", res.delta);
        assert!(res.reward_events.iter().any(|r| r.kind == "dom_mutation" && r.signal == 1));
        assert!(res.done, "done_condition selector:#status must be satisfied");
        assert!(session.current_tab().html.contains("Count: 1"));
        // Observation reflects the AFTER state.
        assert!(res.observation.acd_blocks.iter().any(|b| b.text.contains("clicked-1")));
    }

    #[tokio::test]
    async fn test_step_done_url_condition_and_bare_forms() {
        let mut session = Session::new(Client::new());
        session.goto_html("https://quotes.toscrape.com/page/2/", QUOTES_HTML, 8000).unwrap();
        let res = step_async(&mut session, None, Some("url:page/2")).await.unwrap();
        assert!(res.done);
        let res2 = step_async(&mut session, None, Some("url:page/99")).await.unwrap();
        assert!(!res2.done);
        // Bare condition falls back to URL substring when not a selector match.
        let res3 = step_async(&mut session, None, Some("quotes.toscrape.com")).await.unwrap();
        assert!(res3.done);
        // Bare CSS selector form.
        let res4 = step_async(&mut session, None, Some(".quote")).await.unwrap();
        assert!(res4.done, "bare .quote selector must match the captured page");
    }

    #[tokio::test]
    async fn test_step_js_error_reward_is_negative() {
        let mut session = Session::new(Client::new());
        let html = r#"<!DOCTYPE html><html><body>
            <button id="boom">Boom</button>
            <script>
                document.getElementById("boom").addEventListener("click", function() {
                    console.error("synthetic failure for reward test");
                });
            </script>
        </body></html>"#;
        session.goto_html("https://errors.example.com/", html, 8000).unwrap();
        let res = step_async(&mut session, Some(&json!({"kind": "click", "ref": "boom"})), None).await.unwrap();
        let err_event = res.reward_events.iter().find(|r| r.kind == "js_error").expect("console.error must produce a js_error reward");
        assert_eq!(err_event.signal, -1);
        assert!(res.observation.console_delta.iter().any(|c| c["level"] == "error"));
    }

    #[tokio::test]
    async fn test_step_failed_action_is_error_not_silent_success() {
        let mut session = Session::new(Client::new());
        session.goto_html("https://x.example.com/", "<html><body><p>hi</p></body></html>", 4000).unwrap();
        let res = step_async(&mut session, Some(&json!({"kind": "click", "ref": "#does-not-exist"})), None).await;
        assert!(res.is_err(), "unresolvable ref must fail the step honestly");
    }

    #[tokio::test]
    async fn test_sync_step_bridge_works_from_current_thread_runtime() {
        // The shell's `step` arm is SYNC; prove the bridge drives the real
        // async lane from a current-thread tokio context without deadlock.
        let mut session = Session::new(Client::new());
        session.goto_html("https://bridge.example.com/", "<html><body><button id='b'>Go</button><div id='out'>start</div><script>document.getElementById('b').addEventListener('click',function(){document.getElementById('out').textContent='done';});</script></body></html>", 4000).unwrap();
        let res = step(&mut session, Some(&json!({"kind":"click","ref":"b"})), Some("selector:#out")).unwrap();
        assert!(res.done);
        assert!(session.current_tab().html.contains("done"));
        let obs = reset(&mut session, "http://127.0.0.1:1/"); // unroutable: honest error, no panic
        assert!(obs.is_err());
    }

    #[tokio::test]
    async fn test_reset_real_navigation_and_fresh_observation() {
        // Hermetic origin serving the captured page through OUR transport.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let body = QUOTES_HTML.to_string();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut buf = [0u8; 8192];
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(), body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        let mut session = Session::new(Client::new());
        // Hermetic loopback sink: exempt the test's own 127.0.0.1 from the
        // SSRF filter (the production default blocks private IPs).
        session.network.ip_filter.add_allow_cidr("127.0.0.0/8").unwrap();
        let url = format!("http://{}/", addr);
        let obs = reset_async(&mut session, &url).await.expect("reset must navigate for real");
        assert!(!obs.acd_blocks.is_empty());
        assert!(!obs.actions.is_empty());
        assert!(obs.network_delta.is_empty(), "fresh observation carries no deltas");
        assert_eq!(session.current_tab().url, url);
        assert!(session.current_tab().html.contains("Quotes to Scrape"));
        // The navigation is in the network ledger (real transport evidence).
        let ledger = session.network_ledger.lock().await;
        assert!(ledger.records().iter().any(|r| r.url.contains(&addr.to_string())));
    }
}
