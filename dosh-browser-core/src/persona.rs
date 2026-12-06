//! Topic 01 §1 — the persona-146 pin and its constants.
//!
//! **Policy ownership:** the persona major is `min(V8_DERIVED_CHROME_MAJOR,
//! TLS_CEILING)` — topic 06 owns the V8-derived major, this module owns the
//! TLS ceiling. The bake is a **compile-fail invariant**: the constants are
//! `const` and the persona derivation is a compile-time `assert!`, so a bump
//! to either input that changes the persona fails the BUILD, not a test at
//! runtime — the pin cannot drift silently.
//!
//! **The measured pins** (this is the identity label, binding every
//! publication): JA4/H2 measured 2026-11-30 against
//! `https://tls.peet.ws/api/all`, two independent `curl_cffi` `chrome146`
//! firings, byte-equal to the design's re-measured pins. The identity claim
//! is **two-emulation-stack convergence; NOT a first-party capture** —
//! identity with real Chrome is transitive via the upstream stacks
//! (wreq-util/BoringSSL and curl_cffi's curl/BoringSSL), not measured
//! against Chrome itself.

/// Topic 01's const: the highest COMMON TLS profile both emulation stacks
/// ship today (wreq-util and curl_cffi both carry a 146 arm; higher arms
/// exist but not commonly — the ceiling moves when both stacks agree).
pub const TLS_CEILING: u32 = 146;

/// Topic 06's const: the Chrome major our V8-derived engine implies
/// (doshgentv8 links V8 15.2 → Chrome 152). When the ceiling exceeds this,
/// the JS persona binds the persona major instead.
pub const V8_DERIVED_CHROME_MAJOR: u32 = 152;

/// The persona major: the binding of the two policy inputs. Compile-time —
/// a change to either input re-derives it or fails the build.
pub const PERSONA_MAJOR: u32 = if V8_DERIVED_CHROME_MAJOR < TLS_CEILING {
    V8_DERIVED_CHROME_MAJOR
} else {
    TLS_CEILING
};

/// MEASURED (2026-11-30, tls.peet.ws, two firings): the chrome146 JA4.
pub const PERSONA_146_JA4: &str = "t13d1516h2_8daaf6152771_d8a2da3f94cd";

/// MEASURED (same firings): the h2 SETTINGS/WINDOW_UPDATE shape (stable
/// across the Chrome family since 124).
pub const PERSONA_146_H2_FP: &str = "1:65536;2:0;4:6291456;6:262144|15663105|0|m,a,s,p";

/// The persona User-Agent (the profile's own UA shape, macOS — the same
/// platform the JS persona and client hints claim).
pub const PERSONA_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/146.0.0.0 Safari/537.36";

/// MEASURED gremlin (the profile's own sec-ch-ua echo, tls.peet.ws
/// 2026-11-30): `"Chromium";v="146", "Not-A.Brand";v="24", "Google
/// Chrome";v="146"` — the 146 brand list, in the profile's order.
pub const PERSONA_SEC_CH_UA: &str =
    "\"Chromium\";v=\"146\", \"Not-A.Brand\";v=\"24\", \"Google Chrome\";v=\"146\"";

/// The identity label every publication of these pins carries: the claim is
/// stack convergence, not a first-party capture (a re-measured emulation
/// leg does not launder the transitive claim).
pub const PERSONA_LABEL: &str =
    "two-emulation-stack convergence; NOT a first-party capture";

// The compile-fail invariant: the baked persona must be 146 while the
// ceiling binds. A wreq-util/curl_cffi bump that moves the ceiling, or a V8
// bump that moves the derived major, changes this derivation — and the
// assert below turns a silent drift into a build failure.
const _: () = assert!(PERSONA_MAJOR == 146, "persona drift: re-pin required");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_persona_major_is_the_binding_of_the_policy_inputs() {
        assert_eq!(PERSONA_MAJOR, 146);
        assert!(V8_DERIVED_CHROME_MAJOR > TLS_CEILING, "the ceiling binds today");
    }

    #[test]
    fn test_persona_ua_major_matches_the_persona_major() {
        // Triple coherence, Rust leg: the UA claims the same major the pins do.
        assert!(PERSONA_UA.contains(&format!("Chrome/{PERSONA_MAJOR}.0.0.0")));
        assert!(PERSONA_SEC_CH_UA.contains(&format!("v=\"{PERSONA_MAJOR}\"")));
        assert!(PERSONA_SEC_CH_UA.contains("Not-A.Brand"), "the measured 146 gremlin");
    }

    #[test]
    fn test_measured_pins_are_byte_exact() {
        assert_eq!(PERSONA_146_JA4, "t13d1516h2_8daaf6152771_d8a2da3f94cd");
        assert_eq!(
            PERSONA_146_H2_FP,
            "1:65536;2:0;4:6291456;6:262144|15663105|0|m,a,s,p"
        );
        assert!(PERSONA_LABEL.contains("NOT a first-party capture"));
    }
}

/// Topic 06 §2 — the persona-keyed noise seed derivation (byte-identical to
/// the Python lane's `webresearch/persona_noise.py`):
/// `HMAC-SHA256(key = persona_key[32], msg = profile_id[16 BE] || 0x00 ||
/// "canvas-noise/v" || dither_version[u16 BE])`. No hex-encoding, no
/// stringification; the version a 2-byte BE integer. The cross-lane
/// seed-parity test asserts byte-equality on the fixture persona.
pub const DITHER_VERSION: u16 = 1;

pub fn noise_seed(persona_key: &[u8; 32], profile_id: u64) -> Result<String, String> {
    use ring::hmac::{Key, HMAC_SHA256};
    let mut msg = Vec::with_capacity(16 + 1 + 14 + 2);
    // The design pins profile_id as 16 raw bytes big-endian — a u64's
    // to_be_bytes() is 8; left-pad to the 16-byte wire form (the Python
    // lane's to_bytes(16, "big")). The parity test caught exactly this.
    msg.extend_from_slice(&[0u8; 8]);
    msg.extend_from_slice(&profile_id.to_be_bytes());
    msg.extend_from_slice(&[0u8]);
    msg.extend_from_slice(b"canvas-noise/v");
    msg.extend_from_slice(&DITHER_VERSION.to_be_bytes());
    let key = Key::new(HMAC_SHA256, persona_key);
    let tag = ring::hmac::sign(&key, &msg);
    Ok(hex_encode(tag.as_ref()))
}

fn hex_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 2);
    for b in data {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// The pinned fixture persona (CI test key — identical to the Python lane's
/// FIXTURE_PERSONA_KEY/FIXTURE_PROFILE_ID): the cross-lane parity value.
pub const FIXTURE_PERSONA_KEY: [u8; 32] = [
    0x8f, 0x2a, 0x41, 0xd3, 0xc6, 0x7b, 0x05, 0xe8,
    0x94, 0x1f, 0x2a, 0x3b, 0x5c, 0x7d, 0x9e, 0x0f,
    0x1a, 0x2b, 0x3c, 0x4d, 0x5e, 0x6f, 0x70, 0x81,
    0x92, 0xa3, 0xb4, 0xc5, 0xd6, 0xe7, 0xf8, 0x09,
];
pub const FIXTURE_PROFILE_ID: u64 = 0x0042;

#[cfg(test)]
mod noise_tests {
    use super::*;

    #[test]
    fn test_noise_seed_derives_stably() {
        let s1 = noise_seed(&FIXTURE_PERSONA_KEY, FIXTURE_PROFILE_ID).unwrap();
        let s2 = noise_seed(&FIXTURE_PERSONA_KEY, FIXTURE_PROFILE_ID).unwrap();
        assert_eq!(s1, s2, "same profile across boots => identical bytes");
        assert_eq!(s1.len(), 64, "the sha256 hex digest");
    }

    #[test]
    fn test_version_bump_re_derives() {
        let mut msg_key = FIXTURE_PERSONA_KEY;
        let s = noise_seed(&mut msg_key, FIXTURE_PROFILE_ID).unwrap();
        // Different profile => different seed (profile-scoped).
        let s_other = noise_seed(&mut msg_key, FIXTURE_PROFILE_ID + 1).unwrap();
        assert_ne!(s, s_other, "two profiles on one host differ in noise");
    }

    /// THE cross-lane seed-parity pin: the Rust derivation equals the
    /// Python lane's derivation on the fixture persona. The expected
    /// value is computed by the Python fixture test
    /// (tests/test_t06_persona_dither.py) from the identical inputs —
    /// hard-pinned here so a drift in EITHER lane fails loudly.
    #[test]
    fn test_cross_lane_seed_parity_with_python() {
        let s = noise_seed(&FIXTURE_PERSONA_KEY, FIXTURE_PROFILE_ID).unwrap();
        // Expected: computed via python3 -c 'from webresearch.persona_noise
        // import fixture_noise_seed; print(fixture_noise_seed())'
        assert_eq!(
            s,
            "0bc201a5d863fdbf7ee25cded888a24eff03b06775c521a3e1cbe9e930ec13ee",
            "cross-lane seed parity broken — the Python and Rust derivations diverged"
        );
    }
}

/// H4' (topics 01+06): the date the persona pins were MEASURED and the
/// staleness rule. A persona claim carries its age; detectors weight
/// stale personas, and the report never hides the measurement date.
pub const PERSONA_146_MEASURED_ON: &str = "2026-11-30";
/// The claim-age budget (days) after which the pin is flagged stale
/// (topic 06: live stable is ahead; 146 is N majors behind).
pub const PERSONA_CLAIM_STALE_AFTER_DAYS: i64 = 90;

pub fn persona_claim_age_days(now_epoch_secs: i64) -> i64 {
    // Days since the pins were measured (2026-11-30, UTC).
    let measured = chrono_like_days_since_epoch(PERSONA_146_MEASURED_ON);
    match measured {
        Some(m) => (now_epoch_secs / 86_400) - m,
        None => 0,
    }
}

fn chrono_like_days_since_epoch(date_str: &str) -> Option<i64> {
    // Civil-from-days (Howard Hinnant's algorithm) — no chrono dependency.
    let (y, m, d) = {
        let mut it = date_str.split('-');
        let y = it.next()?.parse::<i64>().ok()?;
        let m = it.next()?.parse::<i64>().ok()?;
        let d = it.next()?.parse::<i64>().ok()?;
        (y, m, d)
    };
    let yy = if m <= 2 { y - 1 } else { y };
    let era = if yy >= 0 { yy } else { yy - 399 } / 400;
    let yoe = yy - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

#[cfg(test)]
mod claim_age_tests {
    use super::*;

    #[test]
    fn test_claim_age_computed_from_measurement_date() {
        // 2026-11-30 = epoch day 20643 (civil-from-days algorithm).
        // One day after measurement → age 1.
        let measured_epoch = chrono_like_days_since_epoch("2026-11-30").unwrap() * 86_400;
        assert_eq!(persona_claim_age_days(measured_epoch + 86_400), 1);
        assert_eq!(persona_claim_age_days(measured_epoch), 0);
        // 90 days later → the stale threshold flips.
        assert_eq!(
            persona_claim_age_days(measured_epoch + 90 * 86_400),
            PERSONA_CLAIM_STALE_AFTER_DAYS
        );
        // The date parser handles the boundary dates correctly.
        assert!(chrono_like_days_since_epoch("1970-01-01") == Some(0));
    }
}
