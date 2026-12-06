//! `research.rs` — Multi-Page Research Orchestrator.
//!
//! Implements `research.{plan,checkpoint,resume,track}` from
//! `AGENTIC-NATIVE-CAPABILITY-MAP.md` §5.6 — structured research workflows
//! with deduplication and progress tracking.

use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::shell::ShellStore;

/// Monotonic per-process counter: combined with nanosecond time it makes
/// same-instant plan creation collision-free (the old seconds-only hash
/// collided on the PRIMARY KEY for plans created in the same second).
static PLAN_ID_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchPlan {
    pub id: String,
    pub topic: String,
    pub queries: Vec<String>,
    pub visited_urls: Vec<String>,
    pub findings: Vec<Value>,
    pub created_at: f64,
    pub updated_at: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchCheckpoint {
    pub plan_id: String,
    pub url: String,
    pub content_hash: String,
    acd_summary: String,
    timestamp: f64,
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn generate_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = PLAN_ID_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut hasher = Sha256::new();
    hasher.update(nanos.to_le_bytes());
    hasher.update(seq.to_le_bytes());
    format!("research_{:x}", hasher.finalize())
        .chars()
        .take(24)
        .collect()
}

/// Create a new research plan.
pub fn create_plan(
    store: &ShellStore,
    topic: &str,
    queries: Vec<String>,
) -> Result<ResearchPlan, String> {
    let id = generate_id();
    let now = now_secs();

    let plan = ResearchPlan {
        id: id.clone(),
        topic: topic.to_string(),
        queries,
        visited_urls: Vec::new(),
        findings: Vec::new(),
        created_at: now,
        updated_at: now,
    };

    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    conn.execute(
        "INSERT INTO research_plans (id, topic, queries_json, visited_urls_json, findings_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            topic,
            serde_json::to_string(&plan.queries).unwrap_or("[]".to_string()),
            "[]",
            "[]",
            now,
            now
        ],
    )
    .map_err(|e| e.to_string())?;

    Ok(plan)
}

/// Get a research plan by ID.
pub fn get_plan(store: &ShellStore, id: &str) -> Result<Option<ResearchPlan>, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    let res = conn.query_row(
        "SELECT id, topic, queries_json, visited_urls_json, findings_json, created_at, updated_at
         FROM research_plans WHERE id = ?1",
        params![id],
        |row| {
            Ok(ResearchPlan {
                id: row.get(0)?,
                topic: row.get(1)?,
                queries: serde_json::from_str(&row.get::<_, String>(2)?).unwrap_or_default(),
                visited_urls: serde_json::from_str(&row.get::<_, String>(3)?).unwrap_or_default(),
                findings: serde_json::from_str(&row.get::<_, String>(4)?).unwrap_or_default(),
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        },
    );

    match res {
        Ok(plan) => Ok(Some(plan)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Record a checkpoint for a research plan (visited URL + content hash).
pub fn checkpoint(
    store: &ShellStore,
    plan_id: &str,
    url: &str,
    content: &str,
    acd_summary: &str,
) -> Result<ResearchCheckpoint, String> {
    let content_hash = hex::encode(Sha256::digest(content.as_bytes()));
    let now = now_secs();

    let cp = ResearchCheckpoint {
        plan_id: plan_id.to_string(),
        url: url.to_string(),
        content_hash: content_hash.clone(),
        acd_summary: acd_summary.to_string(),
        timestamp: now,
    };

    let plan = get_plan(store, plan_id)?
        .ok_or_else(|| format!("research plan not found: {}", plan_id))?;

    let mut visited = plan.visited_urls;
    if !visited.contains(&url.to_string()) {
        visited.push(url.to_string());
    }

    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;

    // Record checkpoint
    conn.execute(
        "INSERT INTO research_checkpoints (plan_id, url, content_hash, acd_summary, timestamp)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![plan_id, url, content_hash, acd_summary, now],
    )
    .map_err(|e| e.to_string())?;

    conn.execute(
        "UPDATE research_plans SET visited_urls_json = ?1, updated_at = ?2 WHERE id = ?3",
        params![serde_json::to_string(&visited).unwrap_or("[]".to_string()), now, plan_id],
    )
    .map_err(|e| e.to_string())?;

    Ok(cp)
}

/// Resume a research plan (get next unvisited query).
pub fn resume_plan(store: &ShellStore, plan_id: &str) -> Result<Value, String> {
    let plan = get_plan(store, plan_id)?
        .ok_or_else(|| format!("research plan not found: {}", plan_id))?;

    // Get visited URL hashes
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT content_hash FROM research_checkpoints WHERE plan_id = ?1")
        .map_err(|e| e.to_string())?;

    let visited_hashes: Vec<String> = stmt
        .query_map(params![plan_id], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    Ok(json!({
        "plan": plan,
        "visited_count": plan.visited_urls.len(),
        "findings_count": plan.findings.len(),
        "next_query": plan.queries.get(plan.visited_urls.len()).cloned(),
        "is_complete": plan.visited_urls.len() >= plan.queries.len(),
        "visited_hashes": visited_hashes
    }))
}

/// Track findings for a research plan.
pub fn track_finding(
    store: &ShellStore,
    plan_id: &str,
    finding: &Value,
) -> Result<(), String> {
    let plan = get_plan(store, plan_id)?
        .ok_or_else(|| format!("research plan not found: {}", plan_id))?;

    let mut findings = plan.findings;
    findings.push(finding.clone());

    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;

    conn.execute(
        "UPDATE research_plans SET findings_json = ?1, updated_at = ?2 WHERE id = ?3",
        params![serde_json::to_string(&findings).unwrap_or("[]".to_string()), now_secs(), plan_id],
    )
    .map_err(|e| e.to_string())?;

    Ok(())
}

/// List all research plans.
pub fn list_plans(store: &ShellStore) -> Result<Vec<Value>, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, topic, created_at, updated_at FROM research_plans ORDER BY updated_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "topic": row.get::<_, String>(1)?,
                "created_at": row.get::<_, f64>(2)?,
                "updated_at": row.get::<_, f64>(3)?,
            }))
        })
        .map_err(|e| e.to_string())?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

/// Delete a research plan.
pub fn delete_plan(store: &ShellStore, id: &str) -> Result<bool, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    let deleted = conn
        .execute("DELETE FROM research_plans WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    let _ = conn.execute("DELETE FROM research_checkpoints WHERE plan_id = ?1", params![id]);
    Ok(deleted > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_research_plan_lifecycle() {
        let store = ShellStore::new(None).unwrap();

        let plan = create_plan(&store, "AI Safety", vec!["intro".to_string(), "risks".to_string(), "alignment".to_string()]).unwrap();
        assert_eq!(plan.topic, "AI Safety");
        assert_eq!(plan.queries.len(), 3);

        // Checkpoint first URL
        let cp = checkpoint(&store, &plan.id, "https://example.com/intro", "<html>intro</html>", "Introduction to AI Safety").unwrap();
        assert_eq!(cp.url, "https://example.com/intro");

        // Track a finding
        track_finding(&store, &plan.id, &json!({ "source": "https://example.com/intro", "finding": "AI safety is important" })).unwrap();

        // Resume plan
        let resumed = resume_plan(&store, &plan.id).unwrap();
        assert_eq!(resumed["visited_count"], 1);
        assert_eq!(resumed["findings_count"], 1);
        assert_eq!(resumed["next_query"], "risks");
        assert_eq!(resumed["is_complete"], false);

        // List plans
        let plans = list_plans(&store).unwrap();
        assert_eq!(plans.len(), 1);

        // Delete plan
        let deleted = delete_plan(&store, &plan.id).unwrap();
        assert!(deleted);
    }

    #[test]
    fn test_plan_ids_collision_free_same_instant() {
        // The old seconds-only hash collided on the PK for plans created in
        // the same second. 500 rapid creations must all persist distinctly.
        let store = ShellStore::new(None).unwrap();
        let mut ids = std::collections::HashSet::new();
        for i in 0..500 {
            let plan = create_plan(&store, &format!("topic-{i}"), vec!["q".to_string()]).unwrap();
            assert!(ids.insert(plan.id.clone()), "duplicate plan id: {}", plan.id);
        }
        let listed = list_plans(&store).unwrap();
        assert_eq!(listed.len(), 500);
    }

    #[test]
    fn test_list_and_delete_plans_with_checkpoints() {
        let store = ShellStore::new(None).unwrap();
        let p1 = create_plan(&store, "first", vec!["a".to_string()]).unwrap();
        let p2 = create_plan(&store, "second", vec!["b".to_string()]).unwrap();
        checkpoint(&store, &p1.id, "https://x.example.com/1", "content", "summary").unwrap();

        let listed = list_plans(&store).unwrap();
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().all(|p| p["id"].is_string() && p["topic"].is_string()));

        // Deleting a plan removes its checkpoints too.
        assert!(delete_plan(&store, &p1.id).unwrap());
        assert!(!delete_plan(&store, &p1.id).unwrap(), "second delete is honest false");
        assert!(get_plan(&store, &p1.id).unwrap().is_none());
        assert!(get_plan(&store, &p2.id).unwrap().is_some());
        let cp_count: i64 = {
            let conn = store.conn.lock().unwrap();
            conn.query_row("SELECT COUNT(*) FROM research_checkpoints WHERE plan_id = ?1", params![p1.id], |r| r.get(0))
                .unwrap()
        };
        assert_eq!(cp_count, 0);
        assert_eq!(list_plans(&store).unwrap().len(), 1);
    }
}
