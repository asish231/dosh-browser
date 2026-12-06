//! Navigation wall-budget ledger (topic 07, Phase 1).
//!
//! Every navigation's wall time is bounded honestly: no hang, no silent
//! truncation, no fake success. The ledger is a spent-accumulator of
//! EXECUTED-WORK wall (evals, host calls, doc fetch, serialize, telemetry
//! evals) — poll sleeps, parked/frozen/think time, and sidecar mirror reads
//! charge ZERO (a 20-minute human handshake never triggers exhaustion).
//!
//! The ledger mints BEFORE the transport fetch (the fetch hang is the
//! disease: goto fetched on a client with no timeout today — the cnn.com
//! 221s class), injects into the runtime via the seam slot pattern, and
//! the runtime's guard consults it at every admission.

use std::sync::{Arc, Mutex};
use std::time::Instant;

/// The phase an admission belongs to (for honest per-phase diagnostics).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavPhase {
    DocFetch,
    ScriptEval,
    HostCall,
    Serialize,
    Telemetry,
    FrameFetch,
}

impl NavPhase {
    pub fn as_str(&self) -> &'static str {
        match self {
            NavPhase::DocFetch => "doc_fetch",
            NavPhase::ScriptEval => "script_eval",
            NavPhase::HostCall => "host_call",
            NavPhase::Serialize => "serialize",
            NavPhase::Telemetry => "telemetry",
            NavPhase::FrameFetch => "frame_fetch",
        }
    }
}

/// The internal ledger state. All fields are private to this module; the
/// only mutation paths are `charge` and `settle` (no refund/reset mutator
/// exists — charges are facts). The pinned public surface of
/// `NavLedgerHandle` is: `remaining_ms`, `snapshot`, `verdict`, `settle`,
/// `mint_site`.
#[derive(Debug)]
pub struct NavLedgerState {
    /// Total budget for this navigation, in milliseconds.
    budget_ms: f64,
    /// Executed-work wall accumulated so far, in milliseconds.
    spent_ms: f64,
    /// The mint site (agent vs induced) for the verdict.
    mint_site: &'static str,
    /// When the navigation started (wall clock).
    started: Instant,
    /// Per-phase counters for honest diagnostics.
    phase_meters: std::collections::HashMap<&'static str, f64>,
    /// Whether the budget was exhausted (set at first refusal, never cleared).
    exhausted: bool,
    /// Scripts that ran vs were skipped by admission.
    scripts_ran: u64,
    scripts_skipped: u64,
}

impl NavLedgerState {
    fn new(budget_ms: f64, mint_site: &'static str) -> Self {
        Self {
            budget_ms: budget_ms.max(1.0),
            spent_ms: 0.0,
            mint_site,
            started: Instant::now(),
            phase_meters: std::collections::HashMap::new(),
            exhausted: false,
            scripts_ran: 0,
            scripts_skipped: 0,
        }
    }
}

/// Thread-safe handle to the navigation ledger. Injected into the
/// runtime's seam slot; the engine's admission guard consults it.
///
/// The `Default` is an UNARMED ledger (infinite budget — the honest
/// state for runtimes created outside a navigation, e.g. frame eval).
#[derive(Clone, Default)]
pub struct NavLedgerHandle {
    state: Option<Arc<Mutex<NavLedgerState>>>,
}

impl NavLedgerHandle {
    /// Mint a new ledger for a navigation (the only constructor).
    /// budget_ms must be positive and finite (the trap guards).
    pub fn mint(budget_ms: f64, mint_site: &'static str) -> Result<Self, String> {
        if !budget_ms.is_finite() {
            return Err(format!(
                "nav budget must be finite (got {budget_ms}); NaN/inf disarms the watchdog — this is a bug"
            ));
        }
        if budget_ms <= 0.0 {
            return Err(format!(
                "nav budget must be positive (got {budget_ms}); 0/negative disarms the watchdog — this is a bug"
            ));
        }
        Ok(Self {
            state: Some(Arc::new(Mutex::new(NavLedgerState::new(
                budget_ms,
                mint_site,
            )))),
        })
    }

    /// Remaining budget in milliseconds. None = unarmed (infinite).
    pub fn remaining_ms(&self) -> Option<f64> {
        let st = self.state.as_ref()?.lock().ok()?;
        Some((st.budget_ms - st.spent_ms).max(0.0))
    }

    /// Charge executed-work wall to the ledger. Returns false if the
    /// charge would exceed the budget (the caller must refuse the
    /// admission — this is the HONEST refusal, never a hang).
    pub fn charge(&self, phase: NavPhase, wall_ms: f64) -> bool {
        let Some(arc) = &self.state else { return true };
        let Ok(mut st) = arc.lock() else { return true };
        st.spent_ms += wall_ms.max(0.0);
        *st.phase_meters.entry(phase.as_str()).or_insert(0.0) += wall_ms.max(0.0);
        let remaining = st.budget_ms - st.spent_ms;
        if remaining <= 0.0 {
            st.exhausted = true;
            return false;
        }
        true
    }

    /// Record a script that ran (vs skipped by admission).
    pub fn record_script(&self, ran: bool) {
        if let Some(arc) = &self.state {
            if let Ok(mut st) = arc.lock() {
                if ran {
                    st.scripts_ran += 1;
                } else {
                    st.scripts_skipped += 1;
                }
            }
        }
    }

    /// The honest verdict. None = unarmed (no verdict to report).
    pub fn verdict(&self) -> Option<serde_json::Value> {
        let st = self.state.as_ref()?.lock().ok()?;
        let remaining = (st.budget_ms - st.spent_ms).max(0.0);
        Some(serde_json::json!({
            "verdict": if st.exhausted { "budget_exhausted" } else { "ok" },
            "budget_ms": st.budget_ms,
            "spent_ms": (st.spent_ms * 1000.0).round() / 1000.0,
            "remaining_ms": (remaining * 1000.0).round() / 1000.0,
            "mint_site": st.mint_site,
            "scripts_ran": st.scripts_ran,
            "scripts_skipped": st.scripts_skipped,
            "phases": st.phase_meters.iter()
                .map(|(k, v)| (k.to_string(), (v * 1000.0).round() / 1000.0))
                .map(|(k, v)| (k, serde_json::json!(v)))
                .collect::<serde_json::Map<String, serde_json::Value>>(),
        }))
    }

    /// The mint site (for the two-tier mint's XOR check).
    pub fn mint_site(&self) -> Option<&'static str> {
        self.state.as_ref()?.lock().ok().map(|st| st.mint_site)
    }

    /// Whether this ledger is armed (minted for a navigation).
    pub fn is_armed(&self) -> bool {
        self.state.is_some()
    }
}

impl std::fmt::Debug for NavLedgerHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.state {
            None => write!(f, "NavLedgerHandle(unarmed)"),
            Some(_) => write!(f, "NavLedgerHandle(armed, remaining={:?}ms)", self.remaining_ms()),
        }
    }
}

// ---------------------------------------------------------------------------
// Defaults (topic 07's final.md: the config invariant B >= T_doc + S)
// ---------------------------------------------------------------------------

/// Agent-tier navigation budget (goto from a command). Default 45s.
pub const DEFAULT_NAV_BUDGET_MS: f64 = 45_000.0;
/// Effect-tier budget (page-initiated navs). Default 10s.
pub const DEFAULT_NAV_BUDGET_INDUCED_MS: f64 = 10_000.0;
/// Frame-lane budget. Default 30s (16 fetches × ~1s + 10s realm + 4s margin).
pub const DEFAULT_NAV_BUDGET_FRAME_MS: f64 = 30_000.0;
/// Transport (doc fetch) deadline. Default 20s.
pub const DEFAULT_T_DOC_MS: f64 = 20_000.0;
/// Per-eval deadline. Default 5s (was 10s; topic 07 moves it a full bit).
pub const DEFAULT_T_EVAL_MS: f64 = 5_000.0;
/// Serialize deadline. Default 3s.
pub const DEFAULT_T_SER_MS: f64 = 3_000.0;
/// Per-host-call deadline (static). Default 3s.
pub const DEFAULT_H_TIER_MS: f64 = 3_000.0;
/// Per-host-call deadline (fetch/XHR). Default 12s.
pub const DEFAULT_H_FETCH_MS: f64 = 12_000.0;
/// Maximum consecutive budget exhaustions before the futility cooldown
/// (topic 07: after 3, the page is pathological — further navigations
/// are refused with an honest retry_after).
pub const MAX_CONSECUTIVE_EXHAUSTIONS: u32 = 3;
/// Futility cooldown duration (ms). The fleet-scale derivation gave
/// C >= 724.5s; we round to 12 minutes (720s = 720_000ms).
pub const FUTILITY_COOLDOWN_MS: f64 = 720_000.0;

/// Read the nav budget from the environment (the new knob — NOT the old
/// WR_NAV_TIMEOUT_MS which had a different semantics; reusing it would be
/// a silent semantic break).
pub fn nav_budget_ms_from_env() -> f64 {
    std::env::var("WR_NAV_BUDGET_MS")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(DEFAULT_NAV_BUDGET_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mint_rejects_trap_values() {
        assert!(NavLedgerHandle::mint(0.0, "test").is_err());
        assert!(NavLedgerHandle::mint(-1.0, "test").is_err());
        assert!(NavLedgerHandle::mint(f64::NAN, "test").is_err());
        assert!(NavLedgerHandle::mint(f64::INFINITY, "test").is_err());
        assert!(NavLedgerHandle::mint(45_000.0, "test").is_ok());
    }

    #[test]
    fn test_charge_admission_and_verdict() {
        let ledger = NavLedgerHandle::mint(100.0, "test").unwrap();
        assert!(ledger.charge(NavPhase::ScriptEval, 30.0));
        assert_eq!(ledger.remaining_ms(), Some(70.0));
        // The charge goes through (spent increases — charges are facts)
        // but returns false because the budget is exhausted (30+80=110>100).
        assert!(!ledger.charge(NavPhase::ScriptEval, 80.0));
        assert_eq!(ledger.remaining_ms(), Some(0.0)); // budget is exhausted
        assert!(!ledger.charge(NavPhase::HostCall, 1.0)); // next admission refused

        let v = ledger.verdict().unwrap();
        assert_eq!(v["verdict"], "budget_exhausted");
        assert_eq!(v["budget_ms"], 100.0);
        assert_eq!(v["mint_site"], "test");
    }

    #[test]
    fn test_unarmed_ledger_never_exhausts() {
        let ledger = NavLedgerHandle::default(); // unarmed
        assert!(!ledger.is_armed());
        assert_eq!(ledger.remaining_ms(), None);
        assert!(ledger.charge(NavPhase::ScriptEval, 1e9)); // always admits
        assert_eq!(ledger.verdict(), None);
    }

    #[test]
    fn test_pause_rule_charges_zero() {
        // The pause rule is enforced by the CALLER (who decides what is
        // executed work vs parked time); the ledger itself just records
        // what it's told. The test proves the ledger handles zero charges.
        let ledger = NavLedgerHandle::mint(1000.0, "test").unwrap();
        assert!(ledger.charge(NavPhase::ScriptEval, 0.0)); // zero = parked time
        assert_eq!(ledger.remaining_ms(), Some(1000.0)); // unchanged
    }

    #[test]
    fn test_script_counters() {
        let ledger = NavLedgerHandle::mint(100.0, "test").unwrap();
        ledger.record_script(true);
        ledger.record_script(true);
        ledger.record_script(false); // skipped by admission
        let v = ledger.verdict().unwrap();
        assert_eq!(v["scripts_ran"], 2);
        assert_eq!(v["scripts_skipped"], 1);
    }
}
