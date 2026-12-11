//! `task.rs` — the task-session framework.
//!
//! A task is the browser-lane equivalent of a **tmux session**: a durable,
//! named unit of work that binds a goal to a live browser session, carries a
//! checkpoint lineage (tmux-resurrect), a progress log, and a lease with a
//! fencing token so concurrent models can attach without clobbering each
//! other.
//!
//! The mapping:
//! - `task.create`  = `tmux new-session`
//! - `task.attach` = `tmux attach` (restores the latest lineage checkpoint —
//!   even in a NEW process — and acquires the lease + a fresh fencing token)
//! - `task.pause`  = detach-with-checkpoint (the session survives the shell)
//! - `task.checkpoint` = tmux-resurrect save
//! - `task.gc`     = retention cleanup
//! - lease + fencing = the stability layer: a live lease refuses competing
//!   attaches; a stale fencing token (from an older epoch) refuses writes.
//!
//! Durability lives in the ShellStore SQLite `tasks` table plus the existing
//! `checkpoints` table (lineage entries reference checkpoint ids). With the
//! default in-memory store tasks live for the process only — the persistent
//! lane is `dosh shell --database <path>` (or the server bridge, whose store
//! is persistent).

use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::session::Session;
use crate::shell::ShellStore;

/// Retention cap: how many lineage checkpoints each task keeps. Older
/// checkpoint rows are pruned from the store when the cap is exceeded.
pub const LINEAGE_CAP: usize = 5;
/// Default lease lifetime (ms): a model that attaches and goes silent for
/// this long loses the lease (another worker may steal it).
pub const DEFAULT_LEASE_MS: f64 = 10.0 * 60_000.0;

pub fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

pub fn new_task_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    format!("task-{:x}", nanos)
}

fn touch(task: &mut Value) {
    task["updated"] = json!(now_ms());
}

/// Fencing check: a caller that provides a fencing token must present the
/// CURRENT epoch. Refusing a stale token is the whole point — an old worker
/// resuming after a pause must not overwrite a newer worker's state.
pub fn fence_ok(task: &Value, provided: Option<i64>) -> Result<(), String> {
    if let Some(token) = provided {
        let current = task["fencing_epoch"].as_i64().unwrap_or(0);
        if token != current {
            return Err(format!(
                "fencing token {} is stale (current epoch {}): the task was attached by a newer worker; re-attach to get a fresh token",
                token, current
            ));
        }
    }
    Ok(())
}

fn lease_live(task: &Value, now: f64) -> bool {
    let expires = task["lease_expires"].as_f64().unwrap_or(0.0);
    expires > now && !task["lease_holder"].as_str().unwrap_or("").is_empty()
}

fn origin_of(url: &str) -> String {
    crate::shell::get_origin(url)
}

/// Create a task: a durable row binding the goal to the current live
/// session. With `url`, the session navigates there first (the task's site).
pub async fn create(
    store: &ShellStore,
    session: &mut Session,
    goal: &str,
    name: &str,
    url: Option<&str>,
) -> Result<Value, String> {
    if goal.trim().is_empty() {
        return Err("task.create requires a goal".into());
    }
    let mut origin = String::new();
    let mut live_url = String::new();
    if let Some(u) = url {
        if !u.is_empty() {
            let page = session.goto(u, 8000).await.map_err(|e| e.to_string())?;
            live_url = page.url.clone();
            origin = origin_of(&live_url);
        }
    }
    let id = new_task_id();
    let status = if url.is_some() { "running" } else { "created" };
    let mut task = json!({
        "id": id,
        "name": name,
        "goal": goal,
        "status": status,
        "origin": origin,
        "created": now_ms(),
        "updated": now_ms(),
        "lineage": [],
        "notes": [],
        "lease_holder": "",
        "lease_expires": 0.0,
        "fencing_epoch": 0,
        "result": "",
    });
    store.save_task(&task).map_err(|e| e.to_string())?;
    if !live_url.is_empty() {
        let note = format!("task created at {}", live_url);
        task = note_progress(store, &task, &note)?;
    }
    Ok(task)
}

pub fn get(store: &ShellStore, id: &str) -> Result<Value, String> {
    store.get_task(id).map_err(|e| e.to_string())
}

pub fn list(store: &ShellStore, status: Option<&str>) -> Result<Vec<Value>, String> {
    store.list_tasks(status).map_err(|e| e.to_string())
}

/// Save a lineage checkpoint of the CURRENT live session into the task's
/// lineage (tmux-resurrect). Older lineage entries past LINEAGE_CAP are
/// pruned — both the lineage entry and its checkpoint row.
pub async fn checkpoint(
    store: &ShellStore,
    session: &mut Session,
    id: &str,
    note: &str,
    fencing: Option<i64>,
) -> Result<Value, String> {
    let mut task = get(store, id)?;
    let status = task["status"].as_str().unwrap_or("created").to_string();
    if status == "completed" || status == "failed" {
        return Err(format!("task {id} is {status}; fork a new task instead"));
    }
    fence_ok(&task, fencing)?;

    let tab = session.current_tab();
    let cp_id = format!("{}-cp{}", id, task["lineage"].as_array().map(|a| a.len()).unwrap_or(0) + 1);
    let title = tab.page().map(|p| p.title).unwrap_or_default();
    let cookies = serde_json::to_string(&session.current_cookies()).unwrap_or_default();
    let storage = serde_json::to_string(&session.local_storage).unwrap_or_default();
    let history = serde_json::to_string(&tab.history).unwrap_or_default();
    store
        .save_checkpoint(&cp_id, &tab.id, &tab.url, &title, &tab.html, &cookies, &storage, &history)
        .map_err(|e| e.to_string())?;

    let entry = json!({
        "checkpoint_id": cp_id,
        "created": now_ms(),
        "url": tab.url,
        "title": title,
        "note": note,
    });
    let mut lineage = task["lineage"].as_array().cloned().unwrap_or_default();
    lineage.push(entry);
    // Retention: prune the oldest past the cap (row + lineage entry).
    let mut pruned = Vec::new();
    while lineage.len() > LINEAGE_CAP {
        let old = lineage.remove(0);
        if let Some(cpid) = old["checkpoint_id"].as_str() {
            pruned.push(cpid.to_string());
        }
    }
    if !pruned.is_empty() {
        store.delete_checkpoints(&pruned).map_err(|e| e.to_string())?;
    }
    task["lineage"] = json!(lineage);
    if task["status"].as_str() == Some("created") {
        task["status"] = json!("running");
    }
    touch(&mut task);
    store.save_task(&task).map_err(|e| e.to_string())?;
    if !note.is_empty() {
        task = note_progress(store, &task, note)?;
    }
    Ok(task)
}

/// Attach: the tmux `attach-session`. Acquires the lease (refuses while a
/// live lease is held by another holder), bumps the fencing epoch (the
/// caller receives the fresh token), and — if the task has lineage —
/// restores the latest checkpoint into the CURRENT session, so a brand-new
/// process continues exactly where the task paused. Returns the full task
/// context (goal, notes, lineage, lease) so a model re-enters informed.
pub async fn attach(
    store: &ShellStore,
    session: &mut Session,
    id: &str,
    holder: &str,
) -> Result<Value, String> {
    let mut task = get(store, id)?;
    let status = task["status"].as_str().unwrap_or("created").to_string();
    if status == "completed" || status == "failed" {
        return Err(format!(
            "task {id} is {status}; create a new task (result: {})",
            task["result"].as_str().unwrap_or("")
        ));
    }
    let now = now_ms();
    if lease_live(&task, now) {
        let cur = task["lease_holder"].as_str().unwrap_or("");
        if cur != holder {
            let left = (task["lease_expires"].as_f64().unwrap_or(0.0) - now) / 1000.0;
            return Err(format!(
                "task {id} is leased by '{cur}' ({left:.0}s left); task.lease renew with that holder or wait for expiry"
            ));
        }
    }
    task["fencing_epoch"] = json!(task["fencing_epoch"].as_i64().unwrap_or(0) + 1);
    task["lease_holder"] = json!(holder);
    task["lease_expires"] = json!(now + DEFAULT_LEASE_MS);
    task["status"] = json!("running");
    touch(&mut task);

    // Restore the latest lineage checkpoint — the tmux-resurrect step.
    let lineage = task["lineage"].as_array().cloned().unwrap_or_default();
    let mut restored: Option<String> = None;
    if let Some(latest) = lineage.last() {
        let cpid = latest["checkpoint_id"].as_str().unwrap_or_default();
        if !cpid.is_empty() {
            let chk = store.get_checkpoint(cpid).map_err(|e| e.to_string())?;
            crate::shell::apply_checkpoint_to_session(session, &chk).await?;
            restored = Some(cpid.to_string());
        }
    }
    store.save_task(&task).map_err(|e| e.to_string())?;
    task["restored_checkpoint"] = json!(restored);
    task["lease_expires_in_s"] = json!((task["lease_expires"].as_f64().unwrap_or(0.0) - now_ms()) / 1000.0);
    Ok(task)
}

/// Pause: checkpoint now (the session survives the shell — the tmux
/// detach), then mark the task paused.
pub async fn pause(
    store: &ShellStore,
    session: &mut Session,
    id: &str,
    note: &str,
    fencing: Option<i64>,
) -> Result<Value, String> {
    let mut task = checkpoint(store, session, id, note, fencing).await?;
    task["status"] = json!("paused");
    task["lease_holder"] = json!("");
    task["lease_expires"] = json!(0.0);
    touch(&mut task);
    store.save_task(&task).map_err(|e| e.to_string())?;
    Ok(task)
}

fn note_progress(store: &ShellStore, task: &Value, text: &str) -> Result<Value, String> {
    let mut t = task.clone();
    let mut notes = t["notes"].as_array().cloned().unwrap_or_default();
    notes.push(json!({ "ts": now_ms(), "text": text }));
    // Bounded log: keep the last 200 notes.
    while notes.len() > 200 {
        notes.remove(0);
    }
    t["notes"] = json!(notes);
    touch(&mut t);
    store.save_task(&t).map_err(|e| e.to_string())?;
    Ok(t)
}

pub fn note(
    store: &ShellStore,
    id: &str,
    text: &str,
    fencing: Option<i64>,
) -> Result<Value, String> {
    let task = get(store, id)?;
    let status = task["status"].as_str().unwrap_or_default().to_string();
    if status == "completed" || status == "failed" {
        return Err(format!("task {id} is {status}; notes are closed"));
    }
    fence_ok(&task, fencing)?;
    note_progress(store, &task, text)
}

/// The task timeline: notes + lineage, oldest first — the model's re-entry
/// brief on attach.
pub fn log(store: &ShellStore, id: &str) -> Result<Value, String> {
    let task = get(store, id)?;
    Ok(json!({
        "id": id,
        "goal": task["goal"],
        "status": task["status"],
        "origin": task["origin"],
        "notes": task["notes"],
        "lineage": task["lineage"],
        "result": task["result"],
    }))
}

pub fn complete(store: &ShellStore, id: &str, result: &str, fencing: Option<i64>) -> Result<Value, String> {
    let mut task = get(store, id)?;
    let status = task["status"].as_str().unwrap_or_default().to_string();
    if status == "completed" {
        return Ok(task);
    }
    if status == "failed" {
        return Err(format!("task {id} already failed; cannot complete"));
    }
    fence_ok(&task, fencing)?;
    task["status"] = json!("completed");
    task["result"] = json!(result);
    task["lease_holder"] = json!("");
    task["lease_expires"] = json!(0.0);
    touch(&mut task);
    store.save_task(&task).map_err(|e| e.to_string())?;
    Ok(task)
}

pub fn fail(store: &ShellStore, id: &str, reason: &str, fencing: Option<i64>) -> Result<Value, String> {
    let mut task = get(store, id)?;
    let status = task["status"].as_str().unwrap_or_default().to_string();
    if status == "completed" {
        return Err(format!("task {id} already completed; cannot fail"));
    }
    if status == "failed" {
        return Ok(task);
    }
    fence_ok(&task, fencing)?;
    task["status"] = json!("failed");
    task["result"] = json!(reason);
    task["lease_holder"] = json!("");
    task["lease_expires"] = json!(0.0);
    touch(&mut task);
    store.save_task(&task).map_err(|e| e.to_string())?;
    Ok(task)
}

/// Lease management (model stability): acquire (steals only if expired),
/// renew, release. Every grant returns the current fencing token.
pub fn lease(
    store: &ShellStore,
    id: &str,
    action: &str,
    holder: &str,
    ttl_ms: Option<f64>,
    fencing: Option<i64>,
) -> Result<Value, String> {
    let mut task = get(store, id)?;
    let status = task["status"].as_str().unwrap_or_default().to_string();
    if status == "completed" || status == "failed" {
        return Err(format!("task {id} is {status}; its lease is closed"));
    }
    let now = now_ms();
    let ttl = ttl_ms.unwrap_or(DEFAULT_LEASE_MS);
    let cur_holder = task["lease_holder"].as_str().unwrap_or("").to_string();
    match action {
        "acquire" => {
            if lease_live(&task, now) && cur_holder != holder {
                let left = (task["lease_expires"].as_f64().unwrap_or(0.0) - now) / 1000.0;
                return Err(format!("lease held by '{cur_holder}' ({left:.0}s left)"));
            }
            task["fencing_epoch"] = json!(task["fencing_epoch"].as_i64().unwrap_or(0) + 1);
            task["lease_holder"] = json!(holder);
            task["lease_expires"] = json!(now + ttl);
        }
        "renew" => {
            fence_ok(&task, fencing)?;
            if !lease_live(&task, now) {
                return Err("no live lease to renew; acquire first".into());
            }
            if cur_holder != holder {
                return Err(format!("lease held by '{cur_holder}'; only the holder renews"));
            }
            task["lease_expires"] = json!(now + ttl);
        }
        "release" => {
            fence_ok(&task, fencing)?;
            if !lease_live(&task, now) {
                return Ok(json!({ "id": id, "released": false, "note": "no live lease" }));
            }
            if cur_holder != holder {
                return Err(format!("lease held by '{cur_holder}'; only the holder releases"));
            }
            task["lease_holder"] = json!("");
            task["lease_expires"] = json!(0.0);
        }
        other => return Err(format!("lease action must be acquire|renew|release, got '{other}'")),
    }
    touch(&mut task);
    store.save_task(&task).map_err(|e| e.to_string())?;
    Ok(json!({
        "id": id,
        "holder": task["lease_holder"],
        "expires_in_s": (task["lease_expires"].as_f64().unwrap_or(0.0) - now_ms()) / 1000.0,
        "fencing_token": task["fencing_epoch"],
    }))
}

/// Retention: delete tasks by status and/or age, pruning their lineage
/// checkpoint rows. tmux's cleanup.
pub fn gc(
    store: &ShellStore,
    status: Option<&str>,
    older_than_hours: Option<f64>,
) -> Result<Value, String> {
    let cutoff = older_than_hours.map(|h| now_ms() - h * 3_600_000.0);
    let all = store.list_tasks(status).map_err(|e| e.to_string())?;
    let mut deleted = Vec::new();
    let mut pruned_cps = 0usize;
    for t in all {
        if let Some(cut) = cutoff {
            if t["updated"].as_f64().unwrap_or(0.0) > cut {
                continue;
            }
        }
        let mut cp_ids = Vec::new();
        if let Some(lineage) = t["lineage"].as_array() {
            for e in lineage {
                if let Some(cpid) = e["checkpoint_id"].as_str() {
                    cp_ids.push(cpid.to_string());
                }
            }
        }
        if !cp_ids.is_empty() {
            pruned_cps += store.delete_checkpoints(&cp_ids).map_err(|e| e.to_string())?;
        }
        store.delete_task(t["id"].as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
        deleted.push(t["id"].as_str().unwrap_or_default().to_string());
    }
    Ok(json!({
        "deleted_tasks": deleted,
        "pruned_checkpoints": pruned_cps,
        "status_filter": status,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::ShellStore;

    fn store() -> ShellStore {
        ShellStore::new(None).unwrap()
    }

    async fn fresh_session(store: &ShellStore) -> (Session, ()) {
        // hermetic: a session with a mock page + cookie
        let mut s = Session::new(reqwest::Client::new());
        let ledger = s.network_ledger.clone();
        let mut l = ledger.lock().await;
        l.add_rule("tasktest.example/page", "mock", 200,
            "<html><body><h1>Work Page</h1><script>document.cookie='session_token=tok123';</script></body></html>",
            "text/html", "");
        drop(l);
        let page = s.goto("https://tasktest.example/page", 2000).await.unwrap();
        assert!(page.view.contains("Work Page"));
        (s, ())
    }

    fn has_cookie(s: &Session, name: &str) -> bool {
        s.current_cookies().contains_key(name)
    }

    #[tokio::test]
    async fn test_task_lifecycle_with_cross_process_resume() {
        let st = store();
        // Process 1: create + work + checkpoint + pause.
        let (mut s, _) = fresh_session(&st).await;
        let task = create(&st, &mut s, "Collect the work page data", "collector", Some("https://tasktest.example/page")).await.unwrap();
        let id = task["id"].as_str().unwrap().to_string();
        assert_eq!(task["status"], "running");
        assert!(has_cookie(&s, "session_token"));
        let paused = pause(&st, &mut s, &id, "mid-work pause", None).await.unwrap();
        assert_eq!(paused["status"], "paused");
        assert_eq!(paused["lineage"].as_array().unwrap().len(), 1);

        // Process 2 (fresh session, empty jar): attach restores the checkpoint.
        let mut s2 = Session::new(reqwest::Client::new());
        assert!(!has_cookie(&s2, "session_token"));
        let ctx = attach(&st, &mut s2, &id, "model-b").await.unwrap();
        assert_eq!(ctx["status"], "running");
        assert!(ctx["fencing_epoch"].as_i64().unwrap() >= 1);
        assert!(has_cookie(&s2, "session_token"), "restored session carries the cookie");
        assert!(s2.current_tab().html.contains("Work Page"), "restored DOM is the task's document");

        // Notes + log.
        let noted = note(&st, &id, "resumed in a new process", None).unwrap();
        assert_eq!(noted["notes"].as_array().unwrap().len(), 3);
        let timeline = log(&st, &id).unwrap();
        assert_eq!(timeline["notes"].as_array().unwrap().len(), 3);

        // Complete; further mutation refused.
        let done = complete(&st, &id, "collected", ctx["fencing_epoch"].as_i64()).unwrap();
        assert_eq!(done["status"], "completed");
        assert!(checkpoint(&st, &mut s2, &id, "late", None).await.is_err());
    }

    #[tokio::test]
    async fn test_task_lease_fencing_and_gc() {
        let st = store();
        let (mut s, _) = fresh_session(&st).await;
        let task = create(&st, &mut s, "Lease test goal", "", None).await.unwrap();
        let id = task["id"].as_str().unwrap().to_string();

        // model-a acquires.
        let a = lease(&st, &id, "acquire", "model-a", None, None).unwrap();
        let token_a = a["fencing_token"].as_i64().unwrap();
        assert!(token_a >= 1);
        // model-b cannot acquire while a's lease is live.
        assert!(lease(&st, &id, "acquire", "model-b", None, None).is_err());
        // model-a renews.
        assert!(lease(&st, &id, "renew", "model-a", Some(60_000.0), Some(token_a)).is_ok());
        // A stale token (older epoch) is refused.
        assert!(lease(&st, &id, "renew", "model-a", Some(60_000.0), Some(token_a - 1)).is_err());
        // Release; b can now acquire with a NEW epoch.
        assert!(lease(&st, &id, "release", "model-a", None, Some(token_a)).is_ok());
        let b = lease(&st, &id, "acquire", "model-b", None, None).unwrap();
        assert!(b["fencing_token"].as_i64().unwrap() > token_a);

        // Retention: gc nothing young; gc by status removes + prunes lineage.
        let gc_young = gc(&st, Some("running"), Some(24.0)).unwrap();
        assert_eq!(gc_young["deleted_tasks"].as_array().unwrap().len(), 0);
        fail(&st, &id, "test done", None).unwrap();
        let cp_before = { checkpoint(&st, &mut s, &id, "pre-fail", None).await.is_err() }; // failed → refused
        assert!(cp_before);
        let gc_done = gc(&st, Some("failed"), None).unwrap();
        assert_eq!(gc_done["deleted_tasks"].as_array().unwrap().len(), 1);
        assert!(get(&st, &id).is_err(), "row gone");
    }

    #[tokio::test]
    async fn test_task_lineage_retention_cap() {
        let st = store();
        let (mut s, _) = fresh_session(&st).await;
        let task = create(&st, &mut s, "Lineage cap", "", Some("https://tasktest.example/page")).await.unwrap();
        let id = task["id"].as_str().unwrap().to_string();
        for i in 0..(LINEAGE_CAP + 3) {
            checkpoint(&st, &mut s, &id, &format!("cp {i}"), None).await.unwrap();
        }
        let t = get(&st, &id).unwrap();
        let lineage = t["lineage"].as_array().unwrap().clone();
        assert_eq!(lineage.len(), LINEAGE_CAP, "retention cap enforced");
        // Pruned checkpoint rows are really gone from the store.
        for e in &lineage {
            assert!(st.get_checkpoint(e["checkpoint_id"].as_str().unwrap()).is_ok());
        }
        // The first few checkpoint ids should no longer exist.
        let first = format!("{}-cp1", id);
        assert!(st.get_checkpoint(&first).is_err(), "pruned lineage checkpoint row removed");
    }
}
