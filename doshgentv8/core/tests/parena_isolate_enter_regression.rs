//! Permanent regression tests for the Parena external-memory reporting path.
//!
//! `DoshEngine::report_external_parena` calls the V8 API
//! `Isolate::adjust_amount_of_external_allocated_memory`, which requires the
//! isolate to be ENTERED on the calling thread. Every call site must therefore
//! be wrapped in `isolate.enter()` / `isolate.exit()`.
//!
//! The bug this guards: `sync_parena_from_tree_json` reported the arena delta
//! without entering the isolate. It runs on the actor thread, outside
//! `eval_raw`, where the isolate sits at depth 0 — so V8 dereferenced a null
//! current-isolate and the process died with SIGSEGV (exit 139). It stayed
//! hidden on small pages because `report_external_parena` early-returns when
//! the arena size has not changed; it only tripped on pages large enough to
//! shift the arena (a Cloudflare challenge page did it reliably).
//!
//! A SIGSEGV cannot be caught by `#[should_panic]`; the only real guard is to
//! never let it happen. These tests exercise the exact call path on a thread
//! where the isolate is not entered, so the process abort fails the suite.

use doshgentv8_core::{DoshEngine, HostSeam};
use std::sync::Arc;

struct Seam;
impl HostSeam for Seam {
    fn call(&self, _name: &str, _args: &[String]) -> Result<Option<String>, String> {
        Ok(None)
    }
}

/// A tree JSON shaped like a real parsed document: a handful of elements,
/// each carrying attributes and a text child, so the projected arena is
/// large enough that `external_bytes()` moves and the report path is taken.
///
/// Shape: `{"t": tag, "a": {attrs}, "c": [children]}` with `#text` nodes
/// carrying their text in `"x"`.
fn page_tree_json(text_len: usize) -> String {
    let text = "x".repeat(text_len);
    let children: Vec<serde_json::Value> = (0..8)
        .map(|i| {
            serde_json::json!({
                "t": "div",
                "a": { "class": format!("c{i}"), "id": format!("e{i}") },
                "c": [ { "t": "#text", "x": text } ],
            })
        })
        .collect();
    serde_json::json!({
        "t": "html",
        "a": {},
        "c": [ { "t": "body", "a": {}, "c": children } ],
    })
    .to_string()
}

#[test]
fn sync_parena_from_tree_json_does_not_crash_outside_eval() {
    // The engine's isolate is entered at construction and exited by the
    // constructor, so it sits at depth 0 on this thread — exactly the
    // condition that made the un-guarded report call SIGSEGV.
    let mut engine = DoshEngine::new_with_limit(Arc::new(Seam), 64 * 1024 * 1024).unwrap();

    let changed = engine
        .sync_parena_from_tree_json(&page_tree_json(4096))
        .expect("sync_parena_from_tree_json must not fail");
    assert!(changed > 0, "the arena must have nodes projected into it");

    // The engine must still be usable afterwards: a crash here would take
    // the whole process down rather than return an error.
    assert_eq!(engine.eval("6*7").unwrap(), "42");
}

#[test]
fn sync_parena_from_tree_json_reports_growing_arena() {
    // Same path, but growing the arena between syncs. This is the shape that
    // moved `external_bytes()` and reached the unguarded V8 call.
    let mut engine = DoshEngine::new_with_limit(Arc::new(Seam), 64 * 1024 * 1024).unwrap();

    engine.sync_parena_from_tree_json(&page_tree_json(512)).unwrap();
    let first = engine.parena_stats().0;

    engine.sync_parena_from_tree_json(&page_tree_json(8192)).unwrap();
    let second = engine.parena_stats().0;

    assert!(
        second > first,
        "arena must grow across syncs (first={first}, second={second})"
    );
    assert_eq!(engine.eval("1+1").unwrap(), "2");
}

#[test]
fn sync_parena_from_tree_json_is_repeatable() {
    // Re-syncing the same tree must stay stable and must not accumulate a
    // delta that grows without bound.
    let mut engine = DoshEngine::new_with_limit(Arc::new(Seam), 64 * 1024 * 1024).unwrap();
    let tree = page_tree_json(4096);

    engine.sync_parena_from_tree_json(&tree).unwrap();
    let first = engine.parena_stats().0;
    engine.sync_parena_from_tree_json(&tree).unwrap();
    let second = engine.parena_stats().0;

    assert_eq!(first, second, "an unchanged tree must not resize the arena");
    assert_eq!(engine.eval("'ok'").unwrap(), "ok");
}
