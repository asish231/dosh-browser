//! Capability-limitation ledger — the self-improvement surface.
//!
//! A browser that hits its own limits silently teaches its agent nothing. This
//! module gives every limitation DOSH catches (or an agent runs into) a durable
//! markdown report under `~/.dosh/limitations/`:
//!
//!   - one file per distinct issue (`<slug>.md`), so the folder holds many
//!     issue files at once;
//!   - each new occurrence APPENDS a dated report section to that file — the
//!     agent that hit the issue writes what it expected, what DOSH did, and
//!     the evidence that proves it;
//!   - `INDEX.md` is regenerated on every write so an agent can list the open
//!     gaps without parsing every file.
//!
//! Reports arrive two ways: the engine writes one itself wherever it catches a
//! limitation (a truncated script today), and the MCP tool
//! `browser_report_limitation` lets the driving agent file one from outside.
//! Both land in the same ledger, because both are the same fact: a thing this
//! browser cannot do yet, named honestly so it can be built.
//!
//! `DOSH_LIMITATIONS_DIR` relocates the folder (tests use it to avoid touching
//! the real one).

use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Where the ledger lives.
pub fn limitations_dir() -> PathBuf {
    if let Ok(d) = std::env::var("DOSH_LIMITATIONS_DIR") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".dosh").join("limitations")
}

/// Timestamp in `2026-12-21T12:34:56Z` form (UTC, second resolution).
fn iso_utc_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, mo, d, h, mi, s) = civil_from_secs(secs);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, mo, d, h, mi, s)
}

/// Days-to-civil conversion (Howard Hinnant's algorithm), sufficient for
/// timestamps in this ledger's lifetime.
fn civil_from_secs(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = (secs % 86_400) as u32;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if m <= 2 { y + 1 } else { y };
    (
        year,
        m,
        d,
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60,
    )
}

/// Filename-safe stable id for a title: lowercase alphanumerics and dashes.
pub fn slug_for(title: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in title.trim().chars().take(60) {
        let c = ch.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() {
            out.push(c);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let s = out.trim_matches('-').to_string();
    if s.is_empty() {
        "untitled-limitation".to_string()
    } else {
        s
    }
}

/// A single limitation report, from an agent or from the engine itself.
#[derive(Debug, Clone, Default)]
pub struct LimitationReport {
    /// One-line summary; identical summaries append to the same file.
    pub title: String,
    /// capability-gap | engine-bug | fidelity-gap | network | dom | js-engine | other
    pub category: String,
    /// Where it surfaced, if anywhere.
    pub url: String,
    /// What a real browser does.
    pub expected: String,
    /// What DOSH did instead.
    pub actual: String,
    /// The command output / console / stack that proves it.
    pub evidence: String,
    /// Who filed it: the agent's own name, or "dosh-engine".
    pub reported_by: String,
}

/// Result of recording a report.
#[derive(Debug, Clone)]
pub struct ReportOutcome {
    /// The issue file the report landed in.
    pub file: String,
    /// First report for this issue file (false = appended to an existing one).
    pub created: bool,
    /// How many reports the file now holds.
    pub reports: usize,
    /// The regenerated index.
    pub index: String,
}

const README: &str = r#"# DOSH capability limitations

This folder is this browser's self-improvement ledger. Every capability
limitation DOSH catches — or an agent hits while driving it — gets a markdown
file here, one per distinct issue.

Rules of the ledger:

- One issue = one file (`<slug>.md`). A new occurrence of the same issue
  APPENDS a dated report section to that file instead of opening a duplicate.
- Every report states what a real browser would do, what DOSH did, and the
  evidence that proves it. No evidence, no report.
- The agent that hit the limitation writes the report; the engine files its
  own for limits it catches itself.
- Flip `Status:` to `fixed` in the file when the gap is closed, with the
  commit that closed it.

`INDEX.md` lists every issue and how often it has been seen.
"#;

fn ensure_dir_and_readme(dir: &PathBuf) -> Result<(), String> {
    if !dir.exists() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create limitations dir: {}", e))?;
    }
    let readme = dir.join("README.md");
    if !readme.exists() {
        let mut f = std::fs::File::create(&readme).map_err(|e| format!("write readme: {}", e))?;
        f.write_all(README.as_bytes())
            .map_err(|e| format!("write readme: {}", e))?;
    }
    Ok(())
}

fn count_reports(text: &str) -> usize {
    text.lines()
        .filter(|l| l.starts_with("### "))
        .count()
}

fn escape_md(s: &str) -> String {
    // Free text lands inside bullet lines; keep it one line per field.
    s.replace('\n', " / ").trim().to_string()
}

/// Record a limitation in the default ledger. Appends to the issue file,
/// creating it when the issue is new, and regenerates INDEX.md.
pub fn report(r: &LimitationReport) -> Result<ReportOutcome, String> {
    report_in(&limitations_dir(), r)
}

/// The same, into an explicit directory (tests pass a temp dir so they cannot
/// race on the environment or touch the real ledger).
pub fn report_in(dir: &std::path::Path, r: &LimitationReport) -> Result<ReportOutcome, String> {
    if r.title.trim().is_empty() {
        return Err("a limitation report needs a title".to_string());
    }
    let dir = dir.to_path_buf();
    ensure_dir_and_readme(&dir)?;

    let slug = slug_for(&r.title);
    let file = dir.join(format!("{}.md", slug));
    let now = iso_utc_now();
    let category = if r.category.trim().is_empty() {
        "other".to_string()
    } else {
        r.category.trim().to_string()
    };

    let field = |v: &str| -> String {
        let t = v.trim();
        if t.is_empty() { "n/a".to_string() } else { escape_md(t) }
    };
    let expected_s = field(&r.expected);
    let actual_s = field(&r.actual);
    let evidence_s = field(&r.evidence);
    let url_s = field(&r.url);
    let by_s = {
        let t = r.reported_by.trim();
        if t.is_empty() { "agent".to_string() } else { t.to_string() }
    };
    let entry = format!(
        "### {} — {}\n\n- **Expected:** {}\n- **Actual:** {}\n- **Evidence:** {}\n- **URL:** {}\n- **Reported by:** {}\n",
        now, url_s, expected_s, actual_s, evidence_s, url_s, by_s
    );

    let (created, reports) = if file.exists() {
        let existing = std::fs::read_to_string(&file).map_err(|e| format!("read issue file: {}", e))?;
        // Same issue, later occurrence: keep the file's header, add the entry.
        let mut out = existing.trim_end().to_string();
        out.push_str("\n\n");
        out.push_str(&entry);
        std::fs::write(&file, out).map_err(|e| format!("append issue file: {}", e))?;
        (false, count_reports(&existing) + 1)
    } else {
        let header = format!(
            "# {}\n\n- **Status:** open\n- **Category:** {}\n- **First reported:** {}\n\n## Reports\n\n{}",
            r.title.trim(),
            category,
            now,
            entry
        );
        std::fs::write(&file, header).map_err(|e| format!("write issue file: {}", e))?;
        (true, 1)
    };

    let index = regenerate_index(&dir)?;
    Ok(ReportOutcome {
        file: file.to_string_lossy().to_string(),
        created,
        reports,
        index,
    })
}

/// Rebuild INDEX.md from the issue files on disk.
fn regenerate_index(dir: &PathBuf) -> Result<String, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("list limitations dir: {}", e))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "md").unwrap_or(false))
        .collect();
    files.sort();
    let mut out = String::from("# Limitation index\n\n");
    out.push_str("| Issue | Status | Reports | First seen | File |\n|---|---|---|---|---|\n");
    for p in &files {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if name == "README.md" || name == "INDEX.md" {
            continue;
        }
        let text = std::fs::read_to_string(p).unwrap_or_default();
        let title = text
            .lines()
            .find(|l| l.starts_with("# "))
            .map(|l| l.trim_start_matches("# ").to_string())
            .unwrap_or_else(|| name.clone());
        let status = text
            .lines()
            .find(|l| l.contains("**Status:**"))
            .and_then(|l| l.split("**Status:**").nth(1))
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| "unknown".to_string());
        let first = text
            .lines()
            .find(|l| l.contains("**First reported:**"))
            .and_then(|l| l.split("**First reported:**").nth(1))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        out.push_str(&format!(
            "| {} | {} | {} | {} | `{}` |\n",
            title.replace('|', "\\|"),
            status,
            count_reports(&text),
            first,
            name
        ));
    }
    let index_path = dir.join("INDEX.md");
    std::fs::write(&index_path, &out).map_err(|e| format!("write index: {}", e))?;
    Ok(index_path.to_string_lossy().to_string())
}

/// Engine-caught limitation: file it automatically. Set `DOSH_LIMITATION_AUTO=0`
/// to keep a run quiet (tests do).
pub fn engine_report(r: &LimitationReport) {
    if let Ok(v) = std::env::var("DOSH_LIMITATION_AUTO") {
        if v == "0" {
            return;
        }
    }
    let mut rep = r.clone();
    if rep.reported_by.trim().is_empty() {
        rep.reported_by = "dosh-engine".to_string();
    }
    if let Err(e) = report(&rep) {
        // The ledger is a side surface: a failure to record a limitation must
        // never break the page that hit it.
        eprintln!("limitation ledger: {}", e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dosh-limit-tests-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn test_report_creates_appends_and_indexes() {
        let dir = temp_dir("basic");
        let r = report_in(&dir, &LimitationReport {
            title: "Canvas 2D fillText uses a microfont".to_string(),
            category: "capability-gap".to_string(),
            url: "https://example.com/".to_string(),
            expected: "Real font glyph rasterization".to_string(),
            actual: "5x7 glyph microfont".to_string(),
            evidence: "canvas.toDataURL() shows blocky glyphs".to_string(),
            reported_by: "test-agent".to_string(),
        })
        .unwrap();
        assert!(r.created);
        assert_eq!(r.reports, 1);
        assert!(std::path::Path::new(&r.file).exists());
        assert!(std::path::Path::new(&r.index).exists());

        // Same title: append, not a second file.
        let again = report_in(&dir, &LimitationReport {
            title: "Canvas 2D fillText uses a microfont".to_string(),
            category: "capability-gap".to_string(),
            url: "https://other.example.com/".to_string(),
            expected: "Real font glyph rasterization".to_string(),
            actual: "5x7 glyph microfont".to_string(),
            evidence: "second sighting".to_string(),
            reported_by: "test-agent".to_string(),
        })
        .unwrap();
        assert!(!again.created);
        assert_eq!(again.reports, 2);
        assert_eq!(again.file, r.file);

        let idx = std::fs::read_to_string(&again.index).unwrap();
        assert!(idx.contains("Canvas 2D fillText uses a microfont"));
        assert!(idx.contains("| 2 |"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_slug_and_timestampt() {
        assert_eq!(slug_for("  Can't   draw: real text?! "), "can-t-draw-real-text");
        assert_eq!(slug_for(""), "untitled-limitation");
        assert_eq!(iso_utc_now().len(), 20);
    }
}
