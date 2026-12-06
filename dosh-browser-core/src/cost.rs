//! `cost.rs` — Per-Origin Cost Ledger.
//!
//! Implements `cost` command from `AGENTIC-NATIVE-CAPABILITY-MAP.md` §5.6 —
//! track tokens/compute/network per origin for budget-aware agents.

use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::shell::ShellStore;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostEntry {
    pub origin: String,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub compute_ms: u64,
    pub network_bytes_in: u64,
    pub network_bytes_out: u64,
    pub timestamp: f64,
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Record a cost entry for an origin.
pub fn record_cost(
    store: &ShellStore,
    origin: &str,
    tokens_in: u64,
    tokens_out: u64,
    compute_ms: u64,
    network_bytes_in: u64,
    network_bytes_out: u64,
) -> Result<(), String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    conn.execute(
        "INSERT INTO cost_ledger (origin, tokens_in, tokens_out, compute_ms, network_bytes_in, network_bytes_out, timestamp)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            origin,
            tokens_in as i64,
            tokens_out as i64,
            compute_ms as i64,
            network_bytes_in as i64,
            network_bytes_out as i64,
            now_secs()
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Get cost summary per origin.
pub fn get_cost_summary(store: &ShellStore, limit: usize) -> Result<Vec<Value>, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    let mut stmt = conn
        .prepare(
            "SELECT origin,
                    SUM(tokens_in) as total_tokens_in,
                    SUM(tokens_out) as total_tokens_out,
                    SUM(compute_ms) as total_compute_ms,
                    SUM(network_bytes_in) as total_bytes_in,
                    SUM(network_bytes_out) as total_bytes_out,
                    COUNT(*) as entry_count,
                    MAX(timestamp) as last_activity
             FROM cost_ledger
             GROUP BY origin
             ORDER BY total_tokens_in + total_tokens_out DESC
             LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![limit as i64], |row| {
            Ok(json!({
                "origin": row.get::<_, String>(0)?,
                "tokens_in": row.get::<_, i64>(1)?,
                "tokens_out": row.get::<_, i64>(2)?,
                "compute_ms": row.get::<_, i64>(3)?,
                "network_bytes_in": row.get::<_, i64>(4)?,
                "network_bytes_out": row.get::<_, i64>(5)?,
                "entry_count": row.get::<_, i64>(6)?,
                "last_activity": row.get::<_, f64>(7)?,
            }))
        })
        .map_err(|e| e.to_string())?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

/// Get detailed cost history for a specific origin.
pub fn get_cost_history(store: &ShellStore, origin: &str, limit: usize) -> Result<Vec<Value>, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    let mut stmt = conn
        .prepare(
            "SELECT origin, tokens_in, tokens_out, compute_ms, network_bytes_in, network_bytes_out, timestamp
             FROM cost_ledger
             WHERE origin = ?1
             ORDER BY timestamp DESC
             LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![origin, limit as i64], |row| {
            Ok(json!({
                "origin": row.get::<_, String>(0)?,
                "tokens_in": row.get::<_, i64>(1)?,
                "tokens_out": row.get::<_, i64>(2)?,
                "compute_ms": row.get::<_, i64>(3)?,
                "network_bytes_in": row.get::<_, i64>(4)?,
                "network_bytes_out": row.get::<_, i64>(5)?,
                "timestamp": row.get::<_, f64>(6)?,
            }))
        })
        .map_err(|e| e.to_string())?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

/// Reset cost ledger for an origin (or all if origin is empty).
pub fn reset_cost_ledger(store: &ShellStore, origin: Option<&str>) -> Result<usize, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    let changed = if let Some(orig) = origin {
        conn.execute("DELETE FROM cost_ledger WHERE origin = ?1", params![orig])
            .map_err(|e| e.to_string())?
    } else {
        conn.execute("DELETE FROM cost_ledger", params![])
            .map_err(|e| e.to_string())?
    };
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cost_ledger_crud() {
        let store = ShellStore::new(None).unwrap();

        record_cost(&store, "https://api.example.com", 100, 200, 50, 1024, 2048).unwrap();
        record_cost(&store, "https://api.example.com", 150, 250, 75, 512, 1024).unwrap();
        record_cost(&store, "https://other.example.com", 50, 100, 25, 256, 512).unwrap();

        let summary = get_cost_summary(&store, 10).unwrap();
        assert_eq!(summary.len(), 2);

        let deleted = reset_cost_ledger(&store, Some("https://api.example.com")).unwrap();
        assert_eq!(deleted, 2);

        let summary_after = get_cost_summary(&store, 10).unwrap();
        assert_eq!(summary_after.len(), 1);
    }

    #[test]
    fn test_cost_history_and_full_reset_on_real_store() {
        let store = ShellStore::new(None).unwrap();
        record_cost(&store, "https://a.example.com", 10, 20, 5, 100, 200).unwrap();
        record_cost(&store, "https://a.example.com", 30, 40, 15, 300, 400).unwrap();
        record_cost(&store, "https://b.example.com", 1, 2, 3, 4, 5).unwrap();

        // History is per-origin, newest first, limited.
        let hist = get_cost_history(&store, "https://a.example.com", 10).unwrap();
        assert_eq!(hist.len(), 2);
        assert!(hist.iter().all(|h| h["origin"] == "https://a.example.com"));
        assert!(hist[0]["timestamp"].as_f64().unwrap() >= hist[1]["timestamp"].as_f64().unwrap());
        let limited = get_cost_history(&store, "https://a.example.com", 1).unwrap();
        assert_eq!(limited.len(), 1);
        assert!(get_cost_history(&store, "https://absent.example.com", 10).unwrap().is_empty());

        // Summary aggregates real rows.
        let summary = get_cost_summary(&store, 10).unwrap();
        let a = summary.iter().find(|s| s["origin"] == "https://a.example.com").unwrap();
        assert_eq!(a["tokens_in"], 40);
        assert_eq!(a["tokens_out"], 60);
        assert_eq!(a["compute_ms"], 20);
        assert_eq!(a["network_bytes_in"], 400);
        assert_eq!(a["network_bytes_out"], 600);
        assert_eq!(a["entry_count"], 2);

        // Reset one origin, then all.
        assert_eq!(reset_cost_ledger(&store, Some("https://a.example.com")).unwrap(), 2);
        assert_eq!(get_cost_summary(&store, 10).unwrap().len(), 1);
        assert_eq!(reset_cost_ledger(&store, None).unwrap(), 1);
        assert!(get_cost_summary(&store, 10).unwrap().is_empty());
        assert_eq!(reset_cost_ledger(&store, None).unwrap(), 0);
    }
}
