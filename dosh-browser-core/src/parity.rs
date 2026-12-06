//! Topic 01 §2/§7 — the wreq TLS-parity transport lane (feature-gated).
//!
//! The parity lane is the Chrome-146 wire shape via wreq + BoringSSL —
//! the emulation stack whose v146 arm the design measured against
//! `tls.peet.ws` (byte-equal to `curl_cffi`'s chrome146, two firings each).
//! It is **feature-gated**: a build without `tls-parity` REFUSES a
//! `WR_TLS=parity` selection with a typed error — never silently serves
//! the default reqwest lane (a parity selection that quietly degraded
//! would be a persona-coherence violation by construction).
//!
//! The full H1b migration (the engine-scoped client swap, the cookie wire
//! contract, the SSRF closure) is the next milestone ladder; this module
//! stages the lane so the swap has somewhere to land.

#[cfg(feature = "tls-parity")]
pub mod parity {
    use std::time::Duration;

    /// True when this binary carries the parity lane (the `tls-parity`
    /// feature). The caps paragraph and the transport report read this.
    pub fn available() -> bool {
        true
    }

    /// The profile name the lane pins (persona.rs owns the constants).
    pub fn profile_name() -> &'static str {
        "Chrome146"
    }

    /// Build the parity client: wreq with the Chrome146 profile — the TLS
    /// stack, the h2 SETTINGS/WINDOW_UPDATE shape, and the header order all
    /// come from the profile arm (the emulation stack owns the wire shape;
    /// wreq-util's v146 arm is the exact one the design measured).
    pub fn client() -> Result<wreq::Client, String> {
        wreq::Client::builder()
            .emulation(wreq_util::Profile::Chrome146)
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| format!("parity client build failed: {e}"))
    }
}

#[cfg(not(feature = "tls-parity"))]
pub mod parity {
    /// The feature-gate contract (topic 01 §7): without the feature, a
    /// `WR_TLS=parity` selection refuses LOUDLY — the typed error is the
    /// product behavior, not a fallback to the default lane.
    pub fn available() -> bool {
        false
    }

    pub fn profile_name() -> &'static str {
        "unavailable — feature-gated on this target (build with --features tls-parity)"
    }

    pub fn client() -> Result<wreq_unavailable::NoClient, String> {
        Err(
            "parity unavailable — feature-gated on this target; a WR_TLS=parity \
             selection is refused rather than silently serving the default lane \
             (build with --features tls-parity)"
                .to_string(),
        )
    }

    /// A never-constructed stand-in so the refusal signature stays uniform.
    pub mod wreq_unavailable {
        pub struct NoClient;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_parity_lane_reports_its_availability_honestly() {
        if cfg!(feature = "tls-parity") {
            assert!(super::parity::available());
            assert_eq!(super::parity::profile_name(), "Chrome146");
        } else {
            // The gate contract: unavailable + the refusal message names the
            // feature — never a silent default-lane degradation.
            assert!(!super::parity::available());
            let err = match super::parity::client() { Err(e) => e, Ok(_) => unreachable!("the gate test only runs the refusal branch") };
            assert!(err.contains("refused"), "the refusal must be explicit: {err}");
            assert!(err.contains("tls-parity"), "the fix must be named: {err}");
        }
    }

    #[cfg(feature = "tls-parity")]
    #[test]
    fn test_parity_client_builds_with_the_pinned_profile() {
        let _client = super::parity::client().expect("the parity client must build");
        // The persona constants stay coherent with the lane's profile name.
        assert_eq!(crate::persona::PERSONA_MAJOR, 146);
    }
}

#[cfg(all(test, feature = "tls-parity"))]
mod live_probe_tests {
    use super::parity::client;

    fn tls_echo_reachable() -> bool {
        std::net::TcpStream::connect(("tls.peet.ws", 443))
            .and_then(|s| s.set_read_timeout(Some(std::time::Duration::from_secs(2))))
            .is_ok()
    }

    /// The design's re-pin instrument, Rust leg: the wreq chrome146 lane
    /// measured against the echo must equal the pinned JA4/H2 (the
    /// cross-stack convergence claim: wreq-util/BoringSSL AND curl_cffi both
    /// produce the same wire shape). Skips when the network is unreachable.
    #[test]
    fn test_live_wreq_chrome146_ja4_equals_pinned() {
        if !tls_echo_reachable() {
            eprintln!("tls.peet.ws unreachable — live parity probe skipped");
            return;
        }
        let v: serde_json::Value = tokio_runtime().block_on(async {
            // The client builds INSIDE the runtime context (wreq's timers
            // bind to the runtime that constructs it).
            let client = client().expect("parity client");
            let resp = client
                .get("https://tls.peet.ws/api/all")
                .send()
                .await
                .expect("probe request");
            let body = resp.text().await.expect("probe body");
            serde_json::from_str(&body).expect("probe json")
        });
        let ja4 = v["tls"]["ja4"].as_str().unwrap_or_default();
        assert_eq!(
            ja4,
            crate::persona::PERSONA_146_JA4,
            "the wreq chrome146 JA4 must equal the pinned constant"
        );
        let h2 = v["http2"]["akamai_fingerprint"].as_str().unwrap_or_default();
        assert_eq!(h2, crate::persona::PERSONA_146_H2_FP);
    }

    fn tokio_runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("probe runtime")
    }
}
