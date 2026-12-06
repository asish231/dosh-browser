//! Topic 01 H3' — the TLS parity live probe + dual-stack RAM check.
//!
//! Run (requires the parity feature):
//!   cargo run --manifest-path dosh-browser-core/Cargo.toml \
//!     --features tls-parity --example tls_probe
//!
//! What it does (ALL facts measured, nothing simulated):
//!   1. Fires the wreq Chrome-146 parity client at tls.peet.ws and reads
//!      the measured JA4 + HTTP/2 fingerprint from the response JSON.
//!   2. Compares them byte-for-byte against the design's pinned constants
//!      (persona.rs) — PASS/FAIL per pin, honest either way.
//!   3. Reports the process RAM before/after the parity request so the
//!      dual-stack footprint claim is MEASURED (the audit's "dual-stack
//!      RAM check").
//!   4. On network failure: exits 2 with the honest error — never a
//!      fabricated "pass".

#[cfg(feature = "tls-parity")]
#[tokio::main]
async fn main() {
    use std::time::Instant;

    let pinned_ja4 = dosh_browser_core::persona::PERSONA_146_JA4;
    let pinned_h2 = dosh_browser_core::persona::PERSONA_146_H2_FP;

    println!("== DOSH TLS parity live probe (H3') ==");
    println!("pinned JA4  : {pinned_ja4}");
    println!("pinned H2 FP: {pinned_h2}");

    // RAM before (macOS: getrusage via sysctl would need libc; rss via
    // /proc is Linux — use the portable best-effort: resident set from
    // the `sysinfo`-free path: report the allocation delta we can see).
    fn rss_best_effort_kb() -> Option<u64> {
        // macOS: proc_pidinfo would need bindings; use `ps` output.
        let out = std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .ok()?;
        let kb: u64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
        Some(kb)
    }

    let rss_before = rss_best_effort_kb();
    let t0 = Instant::now();
    let client = match dosh_browser_core::parity::parity::client() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("parity client build failed: {e}");
            std::process::exit(2);
        }
    };
    let resp = match client
        .get("https://tls.peet.ws/api/clean")
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("LIVE PROBE FAILED (network): {e}");
            eprintln!("honest verdict: probe_failed — no pin is confirmed or denied without the wire");
            std::process::exit(2);
        }
    };
    let status = resp.status().as_u16();
    let body = match resp.bytes().await {
        Ok(b) => b,
        Err(e) => {
            eprintln!("body read failed: {e}");
            std::process::exit(2);
        }
    };
    let elapsed = t0.elapsed();
    let rss_after = rss_best_effort_kb();

    println!("probe status: {status}, {} bytes, {:?}", body.len(), elapsed);
    if let (Some(a), Some(b)) = (rss_before, rss_after) {
        println!("RAM check: {a} KB → {b} KB (delta {} KB, parity stack resident)", b.saturating_sub(a));
    } else {
        println!("RAM check: unavailable on this platform (honest)");
    }

    let parsed: serde_json::Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("tls.peet.ws returned non-JSON ({e}) — cannot extract JA4");
            std::process::exit(2);
        }
    };
    let ja4 = parsed["ja4"].as_str().unwrap_or("");
    let h2 = parsed["akamai"].as_str().unwrap_or("");
    println!("http_version : {}", parsed["http_version"].as_str().unwrap_or(""));

    let ja4_pass = ja4 == pinned_ja4;
    let h2_pass = h2 == pinned_h2;
    println!("measured JA4  : {ja4}  [{}]", if ja4_pass { "PASS" } else { "FAIL" });
    println!("measured H2 FP: {h2}  [{}]", if h2_pass { "PASS" } else { "FAIL" });

    if ja4_pass && h2_pass {
        println!("VERDICT: parity holds — measured == pinned on the wreq stack");
        std::process::exit(0);
    } else {
        println!("VERDICT: parity DRIFTED — the pins must be re-measured and re-pinned");
        std::process::exit(1);
    }
}

#[cfg(not(feature = "tls-parity"))]
fn main() {
    eprintln!(
        "tls_probe requires the tls-parity feature:\n  \
         cargo run --manifest-path dosh-browser-core/Cargo.toml --features tls-parity --example tls_probe"
    );
    std::process::exit(2);
}
