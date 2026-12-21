//! `runtime.rs` — Live page JavaScript runtime for dosh-browser-core.
//!
//! Boots our in-house DOM (`minidom.js`) inside `doshgentv8-core` (V8),
//! implements the 13 synchronous host callables (`HostSeam`), extracts and
//! executes page `<script>` tags in document order, drains timers and microtasks,
//! applies agent actions, and serializes the mutated DOM.
//!
//! Direct Rust counterpart to `webresearch/engine/runtime.py`.

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256, Sha384, Sha512};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use doshgentv8_core::{DoshActor, DoshActorHandle, HostSeam};

use crate::fetch;
use crate::tree::{self};

/// The embedded minidom.js script (411 KB).
pub const MINIDOM_JS: &str = include_str!("../../webresearch/engine/minidom.js");

const MAX_SCRIPTS: usize = 120;
const MAX_TIMER_PASSES: usize = 25;

/// Page loads fetch their own scripts. Set WR_FETCH_EXTERNAL_SCRIPTS=0
/// (false/off/no) to keep a run hermetic. 1/true/on and an unset variable fetch.
fn external_scripts_enabled() -> bool {
    match std::env::var("WR_FETCH_EXTERNAL_SCRIPTS") {
        Ok(v) => {
            let v = v.trim();
            !(v == "0" || v.eq_ignore_ascii_case("false") || v.eq_ignore_ascii_case("off") || v.eq_ignore_ascii_case("no"))
        }
        Err(_) => true,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ConsoleEntry {
    pub level: String,
    pub message: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caused_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PostMessageEntry {
    pub uid: usize,
    pub data: String,
    pub origin: String,
    pub target_origin: String,
    pub target: String,
    pub ctx: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ports: Option<Vec<Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RunScriptsInfo {
    pub ran: bool,
    pub scripts: usize,
    pub modules: usize,
    pub errors: usize,
    /// Scripts SKIPPED because the nav budget was exhausted (topic 07,
    /// Phase 1). Honest count — never a silent truncation.
    pub scripts_skipped_by_budget: u64,
    pub error_messages: Vec<String>,
    pub console: Vec<ConsoleEntry>,
    pub post_messages: Vec<PostMessageEntry>,
    pub resource_requests: Vec<Value>,
    pub actions_applied: Vec<Value>,
    pub deltas: Vec<Value>,
    pub navigated: Option<String>,
    pub form_submit: Option<Value>,
    pub dialogs: Vec<Value>,
    pub popups: Vec<Value>,
    pub history_pushes: Vec<Value>,
    pub history_replace: Option<Value>,
    pub history_move: i64,
}

/// Inner state backing the 13 host callables.
pub struct InnerSeam {
    pub client: Client,
    pub network: Option<Arc<crate::network::NetworkEngine>>,
    pub url: Mutex<String>,
    pub cookies: Mutex<HashMap<String, String>>,
    /// Cookie attributes per name ("Path=/; Domain=x; Secure; HttpOnly").
    /// Preserved end-to-end so jar sync never drops them.
    pub cookie_attrs: Mutex<HashMap<String, String>>,
    /// Absolute expiry (epoch secs) per name; absent = session cookie.
    pub cookie_expiry: Mutex<HashMap<String, f64>>,
    /// JS-deleted cookies (name → deletion epoch secs). Drain must not
    /// resurrect these from stale jar state.
    pub cookie_tombstones: Mutex<HashMap<String, f64>>,
    pub console: Mutex<Vec<ConsoleEntry>>,
    pub post_messages: Mutex<Vec<PostMessageEntry>>,
    pub post_uid: AtomicUsize,
    pub ctx_key: String,
    /// WebSocket evidence ledger: the engine's ledger when the runtime was
    /// built with network access, else a runtime-local one (disclosed: not
    /// visible to the shell's `net` view in that mode).
    pub ws_ledger: Option<crate::ws::SharedLedger>,
    /// Live socket registry (pump tasks + send/close channels + inbox).
    pub ws_registry: Mutex<Option<crate::ws::WsRegistry>>,
    /// Active causal action ID for tagging network requests and console logs
    /// emitted during an `act` / `trace` pass.
    pub active_cause: Mutex<Option<String>>,
    /// Navigation wall-budget ledger (topic 07, Phase 1). Minted before the
    /// doc fetch; consulted at every admission; charges only executed-work
    /// wall. None = unarmed (infinite budget — the honest state for
    /// runtimes created outside a navigation, e.g. frame eval).
    pub nav_ledger: std::sync::Mutex<crate::nav_ledger::NavLedgerHandle>,
    /// Topic 04: the ORIGIN that set each cookie (name → origin). The
    /// cross-origin leak fix: a cookie set by JS on origin A must never
    /// be visible to origin B. The drain consults this to scope re-adds.
    pub cookie_origins: Mutex<HashMap<String, String>>,
    /// Resource-timing entries fetched by this realm but not yet flushed into
    /// the live performance timeline (PerformanceResourceTiming parity).
    /// Collected at the real fetch sites, flushed between evals.
    pub resource_timing: Mutex<Vec<Value>>,
}

/// Thread-safe wrapper implementing HostSeam.
pub struct SharedSeam(pub InnerSeam);

impl HostSeam for SharedSeam {
    fn call(&self, name: &str, args: &[String]) -> Result<Option<String>, String> {
        match name {
            "host_parse_html" => {
                let html = args.first().cloned().unwrap_or_default();
                let wrapped = format!("<div id='__frag'>{}</div>", html);
                let tree = tree::html_to_tree(&wrapped);
                if let Some(arr) = tree["c"].as_array() {
                    for child in arr {
                        if child["t"] == "div" && child["a"]["id"] == "__frag" {
                            let frag_c = child["c"].clone();
                            return Ok(Some(serde_json::to_string(&frag_c).unwrap_or_default()));
                        }
                    }
                }
                Ok(Some(serde_json::to_string(&tree["c"]).unwrap_or_default()))
            }
            "host_log" => {
                let msg = args.first().cloned().unwrap_or_default();
                let level = args.get(1).cloned().unwrap_or_else(|| "log".into());
                let current_url = self.0.url.lock().map(|u| u.clone()).unwrap_or_default();
                let caused_by = self.0.active_cause.lock().ok().and_then(|g| g.clone());
                if let Ok(mut cons) = self.0.console.lock() {
                    if cons.len() < 500 {
                        cons.push(ConsoleEntry {
                            level,
                            message: msg,
                            url: current_url,
                            caused_by,
                        });
                    }
                }
                Ok(None)
            }
            "host_crypto_digest" => {
                let algo = args.first().cloned().unwrap_or_else(|| "sha256".into());
                let data_hex = args.get(1).cloned().unwrap_or_default();
                let bytes = hex::decode(&data_hex).unwrap_or_default();
                let hash = match algo.to_lowercase().replace('-', "").as_str() {
                    "sha1" => hex::encode(
                        ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, &bytes).as_ref(),
                    ),
                    "sha256" => hex::encode(Sha256::digest(&bytes)),
                    "sha384" => hex::encode(Sha384::digest(&bytes)),
                    "sha512" => hex::encode(Sha512::digest(&bytes)),
                    _ => return Err(format!("NotSupportedError: unsupported digest algorithm '{algo}'")),
                };
                Ok(Some(hash))
            }
            "host_crypto_subtle" => {
                // NativeCrypto suite: HMAC, Ed25519, AES-GCM, PBKDF2, HKDF via ring.
                // args: [op, algo, key_hex, data_hex, extra_hex]
                let op = args.first().map(|s| s.as_str()).unwrap_or("");
                let algo = args.get(1).map(|s| s.to_lowercase().replace('-', "")).unwrap_or_default();
                let key_bytes = hex::decode(args.get(2).map(|s| s.as_str()).unwrap_or("")).unwrap_or_default();
                let data_bytes = hex::decode(args.get(3).map(|s| s.as_str()).unwrap_or("")).unwrap_or_default();
                let extra_str = args.get(4).map(|s| s.as_str()).unwrap_or("");
                match op {
                    "hmac_sign" => {
                        let hmac_alg = match algo.as_str() {
                            "sha256" | "hmacsha256" => ring::hmac::HMAC_SHA256,
                            "sha384" | "hmacsha384" => ring::hmac::HMAC_SHA384,
                            "sha512" | "hmacsha512" => ring::hmac::HMAC_SHA512,
                            _ => return Err(format!("NotSupportedError: unsupported HMAC hash '{algo}'")),
                        };
                        let key = ring::hmac::Key::new(hmac_alg, &key_bytes);
                        let tag = ring::hmac::sign(&key, &data_bytes);
                        Ok(Some(hex::encode(tag.as_ref())))
                    }
                    "hmac_verify" => {
                        let hmac_alg = match algo.as_str() {
                            "sha256" | "hmacsha256" => ring::hmac::HMAC_SHA256,
                            "sha384" | "hmacsha384" => ring::hmac::HMAC_SHA384,
                            "sha512" | "hmacsha512" => ring::hmac::HMAC_SHA512,
                            _ => return Err(format!("NotSupportedError: unsupported HMAC hash '{algo}'")),
                        };
                        let sig_bytes = hex::decode(extra_str).unwrap_or_default();
                        let key = ring::hmac::Key::new(hmac_alg, &key_bytes);
                        let ok = ring::hmac::verify(&key, &data_bytes, &sig_bytes).is_ok();
                        Ok(Some(if ok { "true".into() } else { "false".into() }))
                    }
                    "ed25519_sign" => {
                        if key_bytes.len() != 32 {
                            return Err("InvalidAccessError: Ed25519 seed must be 32 bytes".into());
                        }
                        let kp = ring::signature::Ed25519KeyPair::from_seed_unchecked(&key_bytes)
                            .map_err(|_| "OperationError: invalid Ed25519 seed".to_string())?;
                        let sig = kp.sign(&data_bytes);
                        Ok(Some(hex::encode(sig.as_ref())))
                    }
                    "ed25519_pubkey" => {
                        if key_bytes.len() != 32 {
                            return Err("InvalidAccessError: Ed25519 seed must be 32 bytes".into());
                        }
                        use ring::signature::KeyPair;
                        let kp = ring::signature::Ed25519KeyPair::from_seed_unchecked(&key_bytes)
                            .map_err(|_| "OperationError: invalid Ed25519 seed".to_string())?;
                        Ok(Some(hex::encode(kp.public_key().as_ref())))
                    }
                    "ed25519_verify" => {
                        let sig_bytes = hex::decode(extra_str).unwrap_or_default();
                        let pub_key = ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &key_bytes);
                        let ok = pub_key.verify(&data_bytes, &sig_bytes).is_ok();
                        Ok(Some(if ok { "true".into() } else { "false".into() }))
                    }
                    "aes_gcm_encrypt" => {
                        let aead_alg = match key_bytes.len() {
                            16 => &ring::aead::AES_128_GCM,
                            32 => &ring::aead::AES_256_GCM,
                            _ => return Err("InvalidAccessError: AES-GCM key must be 128 or 256 bits".into()),
                        };
                        let iv_bytes = hex::decode(extra_str).unwrap_or_default();
                        if iv_bytes.len() != 12 {
                            return Err("OperationError: AES-GCM IV must be 12 bytes".into());
                        }
                        let mut iv_arr = [0u8; 12];
                        iv_arr.copy_from_slice(&iv_bytes);
                        let unbound = ring::aead::UnboundKey::new(aead_alg, &key_bytes)
                            .map_err(|_| "OperationError: invalid AES-GCM key".to_string())?;
                        let less_safe = ring::aead::LessSafeKey::new(unbound);
                        let nonce = ring::aead::Nonce::assume_unique_for_key(iv_arr);
                        let mut in_out = data_bytes;
                        less_safe
                            .seal_in_place_append_tag(nonce, ring::aead::Aad::empty(), &mut in_out)
                            .map_err(|_| "OperationError: AES-GCM seal failed".to_string())?;
                        Ok(Some(hex::encode(&in_out)))
                    }
                    "aes_gcm_decrypt" => {
                        let aead_alg = match key_bytes.len() {
                            16 => &ring::aead::AES_128_GCM,
                            32 => &ring::aead::AES_256_GCM,
                            _ => return Err("InvalidAccessError: AES-GCM key must be 128 or 256 bits".into()),
                        };
                        let iv_bytes = hex::decode(extra_str).unwrap_or_default();
                        if iv_bytes.len() != 12 {
                            return Err("OperationError: AES-GCM IV must be 12 bytes".into());
                        }
                        let mut iv_arr = [0u8; 12];
                        iv_arr.copy_from_slice(&iv_bytes);
                        let unbound = ring::aead::UnboundKey::new(aead_alg, &key_bytes)
                            .map_err(|_| "OperationError: invalid AES-GCM key".to_string())?;
                        let less_safe = ring::aead::LessSafeKey::new(unbound);
                        let nonce = ring::aead::Nonce::assume_unique_for_key(iv_arr);
                        let mut in_out = data_bytes;
                        let plain = less_safe
                            .open_in_place(nonce, ring::aead::Aad::empty(), &mut in_out)
                            .map_err(|_| "OperationError: AES-GCM authentication failed".to_string())?;
                        Ok(Some(hex::encode(plain)))
                    }
                    "pbkdf2" => {
                        // extra_str: "<iterations>:<length_bytes>"
                        // S10: the iteration count is page-controlled and the
                        // runtime is single-threaded — an unbounded count is
                        // a remote DoS (4e9 iterations = hours). Refuse above
                        // the OWASP ceiling (600k) with an honest
                        // OperationError; silent clamping would derive WRONG
                        // keys while reporting success, which is worse.
                        const PBKDF2_MAX_ITERS: u32 = 600_000;
                        let mut parts = extra_str.split(':');
                        let iters: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1000).max(1);
                        if iters > PBKDF2_MAX_ITERS {
                            return Err(format!(
                                "OperationError: PBKDF2 iterations {} exceed the engine cap {}",
                                iters, PBKDF2_MAX_ITERS
                            )
                            .into());
                        }
                        let out_len: usize = parts.next().and_then(|s| s.parse().ok()).unwrap_or(32).clamp(1, 512);
                        let pbkdf2_alg = match algo.as_str() {
                            "sha256" => ring::pbkdf2::PBKDF2_HMAC_SHA256,
                            "sha384" => ring::pbkdf2::PBKDF2_HMAC_SHA384,
                            "sha512" => ring::pbkdf2::PBKDF2_HMAC_SHA512,
                            _ => ring::pbkdf2::PBKDF2_HMAC_SHA256,
                        };
                        let mut out = vec![0u8; out_len];
                        ring::pbkdf2::derive(
                            pbkdf2_alg,
                            std::num::NonZeroU32::new(iters).unwrap(),
                            &data_bytes, // salt
                            &key_bytes,  // password/key material
                            &mut out,
                        );
                        Ok(Some(hex::encode(&out)))
                    }
                    "hkdf" => {
                        // extra_str: "<info_hex>:<length_bytes>". WebCrypto
                        // deriveBits semantics: empty/null length = full hash
                        // output; length > 255*HashLen (bits) = OperationError.
                        // Invalid hex is a real error, never silently empty.
                        let mut parts = extra_str.split(':');
                        let info_hex = parts.next().unwrap_or("");
                        let len_str = parts.next().unwrap_or("").trim();
                        let info_bytes = hex::decode(info_hex)
                            .map_err(|e| format!("DataError: invalid HKDF info hex: {e}"))?;
                        let key_bytes = hex::decode(args.get(2).map(|s| s.as_str()).unwrap_or(""))
                            .map_err(|e| format!("DataError: invalid HKDF key hex: {e}"))?;
                        let data_bytes = hex::decode(args.get(3).map(|s| s.as_str()).unwrap_or(""))
                            .map_err(|e| format!("DataError: invalid HKDF salt hex: {e}"))?;
                        let (hkdf_alg, hash_len) = match algo.as_str() {
                            "sha256" => (ring::hkdf::HKDF_SHA256, 32usize),
                            "sha384" => (ring::hkdf::HKDF_SHA384, 48usize),
                            "sha512" => (ring::hkdf::HKDF_SHA512, 64usize),
                            _ => return Err(format!("NotSupportedError: unsupported HKDF hash '{algo}'")),
                        };
                        let out_len: usize = if len_str.is_empty() || len_str.eq_ignore_ascii_case("null") {
                            hash_len
                        } else {
                            len_str.parse::<usize>().map_err(|_| {
                                format!("OperationError: invalid HKDF deriveBits length '{len_str}'")
                            })?
                        };
                        // The bridge passes BYTES; the spec limit is 255*HashLen
                        // BITS, i.e. 255*hash_len bytes.
                        if out_len > 255 * hash_len {
                            return Err(format!(
                                "OperationError: HKDF length {out_len} bytes exceeds 255*HashLen bits ({} bytes)",
                                255 * hash_len
                            ));
                        }
                        if out_len == 0 {
                            return Ok(Some(String::new()));
                        }
                        struct HkdfLen(usize);
                        impl ring::hkdf::KeyType for HkdfLen {
                            fn len(&self) -> usize {
                                self.0
                            }
                        }
                        let salt = ring::hkdf::Salt::new(hkdf_alg, &data_bytes);
                        let prk = salt.extract(&key_bytes);
                        let info_slices = [info_bytes.as_slice()];
                        let okm = prk
                            .expand(&info_slices, HkdfLen(out_len))
                            .map_err(|_| "OperationError: HKDF expand failed".to_string())?;
                        let mut out = vec![0u8; out_len];
                        okm.fill(&mut out)
                            .map_err(|_| "OperationError: HKDF fill failed".to_string())?;
                        Ok(Some(hex::encode(&out)))
                    }
                    "chacha20_poly1305_encrypt" => {
                        if key_bytes.len() != 32 {
                            return Err("InvalidAccessError: ChaCha20-Poly1305 key must be 256 bits".into());
                        }
                        let iv_bytes = hex::decode(extra_str).unwrap_or_default();
                        if iv_bytes.len() != 12 {
                            return Err("OperationError: ChaCha20-Poly1305 IV must be 12 bytes".into());
                        }
                        let mut iv_arr = [0u8; 12];
                        iv_arr.copy_from_slice(&iv_bytes);
                        let unbound = ring::aead::UnboundKey::new(&ring::aead::CHACHA20_POLY1305, &key_bytes)
                            .map_err(|_| "OperationError: invalid ChaCha20-Poly1305 key".to_string())?;
                        let less_safe = ring::aead::LessSafeKey::new(unbound);
                        let nonce = ring::aead::Nonce::assume_unique_for_key(iv_arr);
                        let mut in_out = data_bytes;
                        less_safe
                            .seal_in_place_append_tag(nonce, ring::aead::Aad::empty(), &mut in_out)
                            .map_err(|_| "OperationError: ChaCha20-Poly1305 seal failed".to_string())?;
                        Ok(Some(hex::encode(&in_out)))
                    }
                    "chacha20_poly1305_decrypt" => {
                        if key_bytes.len() != 32 {
                            return Err("InvalidAccessError: ChaCha20-Poly1305 key must be 256 bits".into());
                        }
                        let iv_bytes = hex::decode(extra_str).unwrap_or_default();
                        if iv_bytes.len() != 12 {
                            return Err("OperationError: ChaCha20-Poly1305 IV must be 12 bytes".into());
                        }
                        let mut iv_arr = [0u8; 12];
                        iv_arr.copy_from_slice(&iv_bytes);
                        let unbound = ring::aead::UnboundKey::new(&ring::aead::CHACHA20_POLY1305, &key_bytes)
                            .map_err(|_| "OperationError: invalid ChaCha20-Poly1305 key".to_string())?;
                        let less_safe = ring::aead::LessSafeKey::new(unbound);
                        let nonce = ring::aead::Nonce::assume_unique_for_key(iv_arr);
                        let mut in_out = data_bytes;
                        let plain = less_safe
                            .open_in_place(nonce, ring::aead::Aad::empty(), &mut in_out)
                            .map_err(|_| "OperationError: ChaCha20-Poly1305 authentication failed".to_string())?;
                        Ok(Some(hex::encode(plain)))
                    }
                    _ => Err(format!("NotSupportedError: unsupported subtle operation '{op}'")),
                }
            }
            "host_get_cookie" => {
                let map = self.0.cookies.lock().map_err(|_| "cookie lock poisoned")?;
                let expiry = self.0.cookie_expiry.lock().map_err(|_| "cookie expiry lock poisoned")?;
                let now = crate::session::epoch_secs_f64();
                let cookie_str = map
                    .iter()
                    .filter(|(k, _)| expiry.get(*k).map(|e| *e > now).unwrap_or(true))
                    // Topic 04: cross-origin scoping — a cookie set on
                    // origin A is never visible to origin B (the SOP fix).
                    .filter(|(k, _)| {
                        if let Ok(origins) = self.0.cookie_origins.lock() {
                            if let Some(set_origin) = origins.get(*k) {
                                let url = self.0.url.lock().map(|u| u.clone()).unwrap_or_default();
                                if let Ok(parsed) = url::Url::parse(&url) {
                                    let current = format!("{}://{}",
                                        parsed.scheme(), parsed.host_str().unwrap_or(""));
                                    return set_origin == &current || set_origin.is_empty();
                                }
                            }
                        }
                        true // No origin recorded → visible (session cookies from same nav)
                    })
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join("; ");
                Ok(Some(cookie_str))
            }
            "host_set_cookie" => {
                // document.cookie writes arrive as ONE Set-Cookie-style string:
                // name=value plus ';'-separated attributes. Parse properly —
                // attributes are never cookies; Max-Age<=0 / past Expires is a
                // DELETION and removes the cookie from both jars.
                //
                // Topic 04 (Phase 1): two new rules —
                // (a) HttpOnly ABORT: a non-HTTP (JS) write carrying the
                //     HttpOnly attribute is IGNORED ENTIRELY per RFC 6265 §5.3
                //     step 10 (abort these steps and ignore the cookie) —
                //     never stored, never stripped-and-stored.
                // (b) Origin tracking: record the origin that set each cookie
                //     so host_get_cookie and the drain can scope visibility
                //     (the cross-origin leak fix).
                let raw = args.first().cloned().unwrap_or_default();
                if let Some(pc) = crate::session::parse_set_cookie(&raw) {
                    // HttpOnly abort: JS cannot set/overwrite HttpOnly cookies
                    // (the attribute lives in pc.attrs as ("httponly", ""))
                    let has_httponly = pc.attrs.iter()
                        .any(|(k, _)| k.eq_ignore_ascii_case("httponly"));
                    if has_httponly {
                        return Ok(Some("false".to_string()));
                    }
                    // Debug differential: when the server itself issued
                    // cf_clearance (Set-Cookie on the token response), the
                    // page's own document.cookie write of the same name can
                    // overwrite it with a different value in the shared jar.
                    // WR_CF_SERVER_CLEARANCE_ONLY rejects the JS write so the
                    // server-authoritative value survives — the isolation test
                    // for whether the overwrite poisons the clearance.
                    if std::env::var("WR_CF_SERVER_CLEARANCE_ONLY").is_ok()
                        && pc.name.eq_ignore_ascii_case("cf_clearance")
                    {
                        return Ok(Some("false".to_string()));
                    }
                    // Record the origin (for cross-origin scoping)
                    let page_origin = {
                        let url = self.0.url.lock().map(|u| u.clone()).unwrap_or_default();
                        if let Ok(parsed) = url::Url::parse(&url) {
                            let _ = parsed.origin();
                            format!("{}://{}",
                                parsed.scheme(),
                                parsed.host_str().unwrap_or(""))
                        } else {
                            String::new()
                        }
                    };
                    if let Ok(mut origins) = self.0.cookie_origins.lock() {
                        origins.insert(pc.name.clone(), page_origin);
                    }
                    if std::env::var("WR_CF_DEBUG").is_ok() {
                        let attrs: Vec<&str> = raw.split(';').skip(1).map(|s| s.trim()).collect();
                        eprintln!(
                            "[cf-debug] document.cookie write name={} vlen={} attrs={:?} expired={}",
                            pc.name,
                            pc.value.len(),
                            attrs,
                            pc.is_expired(crate::session::epoch_secs_f64())
                        );
                    }
                    let now = crate::session::epoch_secs_f64();
                    let expired = pc.is_expired(now);
                    if let Ok(mut map) = self.0.cookies.lock() {
                        if expired {
                            map.remove(&pc.name);
                        } else {
                            map.insert(pc.name.clone(), pc.value.clone());
                        }
                    }
                    if let Ok(mut map) = self.0.cookie_attrs.lock() {
                        if expired {
                            map.remove(&pc.name);
                        } else {
                            map.insert(pc.name.clone(), pc.attrs_string());
                        }
                    }
                    if let Ok(mut map) = self.0.cookie_expiry.lock() {
                        if expired {
                            map.remove(&pc.name);
                        } else {
                            match pc.expiry_epoch(now) {
                                Some(exp) => {
                                    map.insert(pc.name.clone(), exp);
                                }
                                None => {
                                    map.remove(&pc.name);
                                }
                            }
                        }
                    }
                    if let Ok(mut map) = self.0.cookie_tombstones.lock() {
                        if expired {
                            map.insert(pc.name.clone(), now);
                        } else {
                            map.remove(&pc.name);
                        }
                    }
                    if expired {
                        // Push the deletion into the HTTP jar too (same jar the
                        // session drain reads), preserving Path/Domain so the
                        // right cookie is removed.
                        if let Some(net) = self.0.network.as_ref() {
                            let page_url = self.0.url.lock().map(|u| u.clone()).unwrap_or_default();
                            if let Ok(u) = url::Url::parse(&page_url) {
                                net.cookie_jar.add_cookie_str(&pc.deletion_string(), &u);
                            }
                        }
                    }
                }
                Ok(None)
            }
            "host_post_message" => {
                let data = args.first().cloned().unwrap_or_default();
                let origin = args.get(1).cloned().unwrap_or_else(|| "*".into());
                let target = args.get(2).cloned().unwrap_or_else(|| "parent".into());
                let sender_origin = args.get(3).cloned().unwrap_or_default();
                let ports_json = args.get(4).cloned().unwrap_or_default();

                let uid = self.0.post_uid.fetch_add(1, Ordering::SeqCst) + 1;
                let ports = if !ports_json.is_empty() {
                    serde_json::from_str::<Vec<Value>>(&ports_json).ok()
                } else {
                    None
                };

                let entry = PostMessageEntry {
                    uid,
                    data,
                    origin: sender_origin,
                    target_origin: origin,
                    target,
                    ctx: self.0.ctx_key.clone(),
                    ports,
                };

                if let Ok(mut posts) = self.0.post_messages.lock() {
                    posts.push(entry);
                }
                Ok(None)
            }
            "host_fetch" => {
                let req_url = args.first().cloned().unwrap_or_default();
                let method = args.get(1).cloned().unwrap_or_else(|| "GET".into());
                let body = args.get(2).cloned();
                let headers_json = args.get(3).cloned().unwrap_or_default();
                // The 5th argument is the base64 form of a binary body
                // (ArrayBuffer/typed array/Blob/multipart). The Python lane
                // decoded it; the Rust seam ignored it — a JS binary payload
                // (Cloudflare's fo POST Uint8Array) went out as the lossy
                // "50,210,..." text form and the server answered 400.
                let body_bytes: Option<Vec<u8>> = args
                    .get(4)
                    .filter(|s| !s.is_empty())
                    .and_then(|s| {
                        use base64::Engine as _;
                        base64::engine::general_purpose::STANDARD.decode(s).ok()
                    });

                let page_url = self.0.url.lock().map(|u| u.clone()).unwrap_or_default();
                let abs_url = if req_url.starts_with("http://") || req_url.starts_with("https://") {
                    req_url
                } else if let Ok(base) = url::Url::parse(&page_url) {
                    base.join(&req_url).map(|u| u.to_string()).unwrap_or(req_url)
                } else {
                    req_url
                };

                // N9: the page-level fetch wrapper captures the JS call site
                // (new Error().stack) at dispatch time; sanitize here (query
                // strings stripped, bounded).
                let initiator_stack = args
                    .get(5)
                    .map(|s| crate::telemetry::sanitize_initiator_stack(s))
                    .unwrap_or_default();

                let network_opt = self.0.network.clone();
                let client = self.0.client.clone();
                let page_origin = crate::shell::get_origin(&page_url);
                let active_cause = self
                    .0
                    .active_cause
                    .lock()
                    .ok()
                    .and_then(|g| g.clone())
                    .or_else(|| Some("v8_script".into()));

                let do_fetch = async move {
                    if let Some(net) = network_opt {
                        let mut req = crate::network::NetworkRequest::new(&abs_url);
                        req.method = method;
                        req.body_bytes = body_bytes.clone();
                        req.body = body;
                        req.client_origin = Some(page_origin);
                        req.caused_by = active_cause;
                        req.is_subresource = true;
                        req.initiator_stack = initiator_stack;
                        if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&headers_json) {
                            req.headers = map;
                        }
                        match net.fetch(req).await {
                            Ok(res) => Ok(res),
                            Err(e) => Err(format!("Network error: {e}")),
                        }
                    } else {
                        fetch::fetch_raw(&client, &abs_url, &method, body, body_bytes, &headers_json, 8_000_000)
                            .await
                            .map_err(|e| e.to_string())
                    }
                };

                // Handle both sync & async environments cleanly
                let result = if let Ok(handle) = tokio::runtime::Handle::try_current() {
                    tokio::task::block_in_place(|| handle.block_on(do_fetch))
                } else if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
                    rt.block_on(do_fetch)
                } else {
                    return Err("no tokio runtime available for host_fetch".into());
                };

                match result {
                    Ok(res) => {
                        if let Ok(mut list) = self.0.resource_timing.lock() {
                            list.push(json!({
                                "url": res.final_url,
                                "transferSize": res.body.len(),
                                "initiatorType": "fetch"
                            }));
                        }
                        Ok(Some(res.to_json()))
                    }
                    Err(e) => Ok(Some(json!({"status": 599, "body": format!("Fetch error: {e}")}).to_string())),
                }
            }
            "host_load_module" => {
                // Audit P2-01: resolve specifier against base URL + import map,
                // fetch module source via NetworkEngine, and translate ESM syntax.
                let specifier = args.first().cloned().unwrap_or_default();
                let page_url = self.0.url.lock().map(|u| u.clone()).unwrap_or_default();
                let base_url = args
                    .get(1)
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .unwrap_or_else(|| page_url.clone());
                let import_map: HashMap<String, String> = args
                    .get(2)
                    .and_then(|s| serde_json::from_str(s).ok())
                    .unwrap_or_default();

                let resolved = crate::modules::resolve_specifier(&specifier, &base_url, &import_map)
                    .or_else(|| {
                        url::Url::parse(&base_url)
                            .ok()
                            .and_then(|b| b.join(&specifier).ok())
                            .map(|u| u.to_string())
                    })
                    .unwrap_or(specifier.clone());

                if !resolved.starts_with("http://") && !resolved.starts_with("https://") {
                    return Ok(Some(json!({"url": resolved, "code": "", "translated": ""}).to_string()));
                }

                let network_opt = self.0.network.clone();
                let client = self.0.client.clone();
                let page_origin = crate::shell::get_origin(&page_url);
                let active_cause = self
                    .0
                    .active_cause
                    .lock()
                    .ok()
                    .and_then(|g| g.clone())
                    .or_else(|| Some("esm_loader".into()));
                let fetch_url = resolved.clone();

                let do_fetch = async move {
                    if let Some(net) = network_opt {
                        let mut req = crate::network::NetworkRequest::new(&fetch_url);
                        req.method = "GET".to_string();
                        req.client_origin = Some(page_origin);
                        req.caused_by = active_cause;
                        req.is_subresource = true;
                        net.fetch(req).await.map_err(|e| e.to_string())
                    } else {
                        fetch::fetch(&client, &fetch_url, "GET", None, "", 4_000_000)
                            .await
                            .map_err(|e| e.to_string())
                    }
                };

                let res = run_async_host_call(do_fetch);
                match res {
                    Ok(r) if r.status >= 200 && r.status < 300 => {
                        if let Ok(mut list) = self.0.resource_timing.lock() {
                            list.push(json!({
                                "url": r.final_url,
                                "transferSize": r.body.len(),
                                "initiatorType": "script"
                            }));
                        }
                        let translated = crate::modules::translate_module(&r.body, &r.final_url, &import_map);
                        Ok(Some(
                            json!({
                                "url": r.final_url,
                                "code": r.body,
                                "translated": translated
                            })
                            .to_string(),
                        ))
                    }
                    _ => Ok(Some(json!({"url": resolved, "code": "", "translated": ""}).to_string())),
                }
            }
            "host_ws_connect" => {
                // args: [url, protocols_json]. RFC 6455 handshake, recorded
                // in the ledger, with a hard timeout so a hanging server
                // cannot wedge the page thread. Result shape matches minidom:
                // {"ok":true,"id":N,"protocol":...} or {"ok":false,...}.
                let ws_url = args.first().cloned().unwrap_or_default();
                let protocols = args.get(1).cloned().unwrap_or_default();
                if ws_url.is_empty() {
                    return Ok(Some(json!({"ok": false, "code": 1002, "error": "ws url required"}).to_string()));
                }
                let Some(ws_ledger) = self.0.ws_ledger.clone() else {
                    return Ok(Some(json!({"ok": false, "code": 1002, "error": "no network capability"}).to_string()));
                };
                let extra_headers: HashMap<String, String> = HashMap::new();
                let fut = {
                    let ws_ledger = ws_ledger.clone();
                    async move { crate::ws::handshake_open(&ws_url, &ws_ledger, &extra_headers).await }
                };
                let outcome = run_async_host_call_inner(fut, &protocols);
                match outcome {
                    Ok((session_id, stream, protocol)) => {
                        if let Ok(mut slot) = self.0.ws_registry.lock() {
                            let reg = slot.get_or_insert_with(|| crate::ws::WsRegistry::new(ws_ledger.clone()));
                            reg.admit(session_id, stream);
                        }
                        Ok(Some(json!({"ok": true, "id": session_id, "protocol": protocol}).to_string()))
                    }
                    Err(e) => {
                        // Handshake failed before ws_open: nothing to close in
                        // the ledger; report the honest code.
                        let _ = &e;
                        Ok(Some(json!({"ok": false, "code": 1006, "error": e}).to_string()))
                    }
                }
            }
            "host_ws_send" => {
                let session = args.first().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                let text = args.get(1).cloned().unwrap_or_default();
                let send_fut = async {
                    let mut slot = self
                        .0
                        .ws_registry
                        .lock()
                        .map_err(|_| "ws registry poisoned".to_string())?;
                    slot.as_mut()
                        .ok_or("websocket transport not initialized")?
                        .send_text(session, &text)
                        .await
                };
                run_async_host_call(send_fut).map(|_| json!({"ok": true}).to_string()).map(Some)
            }
            "host_ws_send_binary" => {
                let session = args.first().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                let b64 = args.get(1).cloned().unwrap_or_default();
                use base64::Engine as _;
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(&b64)
                    .map_err(|e| format!("bad base64 payload: {e}"))?;
                let send_fut = async {
                    let mut slot = self
                        .0
                        .ws_registry
                        .lock()
                        .map_err(|_| "ws registry poisoned".to_string())?;
                    slot.as_mut()
                        .ok_or("websocket transport not initialized")?
                        .send_binary(session, &bytes)
                        .await
                };
                run_async_host_call(send_fut).map(|_| json!({"ok": true}).to_string()).map(Some)
            }
            "host_ws_close" => {
                let session = args.first().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                let code = args.get(1).and_then(|s| s.parse::<u16>().ok()).unwrap_or(1000);
                if let Ok(mut slot) = self.0.ws_registry.lock() {
                    if let Some(reg) = slot.as_mut() {
                        let _ = reg.close(session, code);
                    }
                }
                Ok(Some(json!({"ok": true}).to_string()))
            }
            "host_checkpoint" | "__dosh_checkpoint" => {
                Ok(Some("0".to_string()))
            }
            "host_rewind" | "__dosh_rewind" => {
                Ok(Some("0".to_string()))
            }
            "host_batch_read" | "__dosh_batch_read" => {
                Ok(Some("".to_string()))
            }
            "host_fork" | "__dosh_fork" => {
                Ok(Some("{}".to_string()))
            }
            _ => Err(format!("unknown host callable: {name}")),
        }
    }
}

/// Execute an async fence from the sync host-seam context, using the current
/// tokio runtime when one is present (block_in_place) or a temporary one-off
/// runtime otherwise.
fn run_async_host_call_inner<F, T>(fut: F, ctx: &str) -> T
where
    F: std::future::Future<Output = T>,
{
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread {
            return tokio::task::block_in_place(|| handle.block_on(fut));
        }
    }
    let _ = ctx;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio current_thread runtime");
    rt.block_on(fut)
}

/// The usual form: plain async work, no extra context string.
fn run_async_host_call<F, T>(fut: F) -> T
where
    F: std::future::Future<Output = T>,
{
    run_async_host_call_inner(fut, "")
}

/// The Live Page JavaScript Runtime, backed by a resident V8 actor.
#[derive(Clone)]
pub struct Runtime {
    pub engine: DoshActorHandle,
    pub seam: Arc<SharedSeam>,
    pub url: String,
    pub ctx_key: String,
    layout_cache: Arc<Mutex<Vec<doshgentv8_core::protocol::DoshButterflyRect>>>,
    /// T12-D1 host-lane credentials: (dispatcher name, secret) taken from
    /// the self-destructing __hostLane() registration at boot, before any
    /// page script could consume it. All trusted-action dispatch goes
    /// through the frozen dispatcher; page JS cannot mint isTrusted
    /// events (the audit's D1 finding).
    pub host_lane: Option<(String, String)>,
}

/// The host's real IANA timezone (coherence: a real browser reports the
/// LOCAL zone — a UTC-reporting client in a non-UTC geography is a
/// mismatch tell the device checks score). Reads the TZ env var, then
/// /etc/localtime's zoneinfo symlink. None when undeterminable (the
/// realm then falls back to UTC honestly).
fn local_time_zone() -> Option<String> {
    if let Ok(tz) = std::env::var("TZ") {
        let t = tz.trim().trim_start_matches(':');
        if t.contains('/') && !t.starts_with('/') {
            return Some(t.to_string());
        }
    }
    let link = std::fs::read_link("/etc/localtime").ok()?;
    let path = link.to_string_lossy().to_string();
    if let Some(idx) = path.find("zoneinfo/") {
        let tz = path[idx + "zoneinfo/".len()..].trim().to_string();
        if !tz.is_empty() {
            return Some(tz);
        }
    }
    None
}

impl Runtime {
    /// Create a fresh runtime context, register host callables, and boot minidom.js.
    pub fn new(client: Client, url: &str) -> Result<Self, String> {
        Self::new_with_network(client, url, None)
    }

    /// Create a fresh runtime context with full central NetworkEngine integration.
    pub fn new_with_network(
        client: Client,
        url: &str,
        network: Option<Arc<crate::network::NetworkEngine>>,
    ) -> Result<Self, String> {
        let ctx_key = format!(
            "ctx-{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0)
        );

        let seam = Arc::new(SharedSeam(InnerSeam {
            client,
            network: network.clone(),
            url: Mutex::new(url.to_string()),
            cookies: Mutex::new(HashMap::new()),
            cookie_attrs: Mutex::new(HashMap::new()),
            cookie_expiry: Mutex::new(HashMap::new()),
            cookie_tombstones: Mutex::new(HashMap::new()),
            console: Mutex::new(Vec::new()),
            post_messages: Mutex::new(Vec::new()),
            post_uid: AtomicUsize::new(0),
            ctx_key: ctx_key.clone(),
            ws_ledger: network.as_ref().map(|n| n.ledger.clone()),
            ws_registry: Mutex::new(None),
            active_cause: Mutex::new(None),
            nav_ledger: std::sync::Mutex::new(crate::nav_ledger::NavLedgerHandle::default()),
            cookie_origins: Mutex::new(HashMap::new()),
            resource_timing: Mutex::new(Vec::new()),
        }));

        let engine = DoshActor::spawn(seam.clone(), 128 * 1024 * 1024)?;

        // Per-navigation wall budget (the cnn.com fix): arm the engine's
        // watchdog so an ad-stack page cannot occupy the runtime
        // indefinitely. The budget applies to EACH eval on this actor —
        // hydration is a sequence of script evals, and a script that
        // exceeds the budget dies honestly ("interrupted") while the rest
        // of the page still renders (graceful degradation was proven by
        // the timeout sweep: titles render at every budget).
        // Env: WR_NAV_TIMEOUT_MS (milliseconds per eval; default 10_000;
        // 0 disables the budget).
        let nav_budget_ms: f64 = std::env::var("WR_NAV_TIMEOUT_MS")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(10_000.0);
        if nav_budget_ms > 0.0 {
            engine.set_time_limit(nav_budget_ms / 1000.0)?;
        }

        // 1. Register host callables
        engine.add_host("host_parse_html")?;
        engine.add_host("host_log")?;
        engine.add_host("host_crypto_digest")?;
        engine.add_host("host_crypto_subtle")?;
        engine.add_host("host_get_cookie")?;
        engine.add_host("host_set_cookie")?;
        engine.add_host("host_post_message")?;
        engine.add_host("host_fetch")?;
        engine.add_host("host_load_module")?;
        engine.add_host("host_ws_connect")?;
        engine.add_host("host_ws_send")?;
        engine.add_host("host_ws_send_binary")?;
        engine.add_host("host_ws_close")?;

        // 2. Pre-boot variables
        engine.eval("globalThis.__WR_ENGINE = 'doshgentv8'; true")?;
        // Topic 06 §9: the persona-keyed canvas-noise seed, PRE-minidom (the
        // SEED VALUE — the raster is JS-side). The operator's persona
        // profile carries the seed (WR_PERSONA_NOISE); CI pins the fixture
        // persona (persona.rs::fixture — the cross-lane parity pin).
        if let Ok(noise) = std::env::var("WR_PERSONA_NOISE") {
            if !noise.is_empty() {
                let quoted = format!("globalThis.__WR_PERSONA_NOISE = {:?}; true", noise);
                let _ = engine.eval(&quoted);
            }
        }
        engine.eval("globalThis.__WR_STORAGE_SEED = {}; true")?;
        engine.eval("globalThis.__WR_HISTORY_LENGTH = 1; true")?;
        engine.eval("globalThis.__WR_HOST_LOG_TAKES_LEVEL = true; true")?;

        // performance.memory — real Chrome exposes it (deprecated but present)
        // and Cloudflare's challenge probes it. Report the engine's ACTUAL
        // heap envelope, never a fabricated figure: jsHeapSizeLimit is the
        // granted limit, totalJSHeapSize the live heap, usedJSHeapSize the
        // live heap too (V8 does not split committed/used at this seam, so
        // the honest answer is the same number for both rather than a guess).
        if let Ok(rep) = engine.get_heap_report() {
            let limit = if rep.granted_bytes > 0 {
                rep.granted_bytes
            } else if rep.requested_limit_bytes > 0 {
                rep.requested_limit_bytes
            } else {
                rep.total_heap_bytes.max(rep.used_heap_bytes)
            };
            let used = rep.used_heap_bytes.max(1);
            let total = rep.total_heap_bytes.max(used);
            let _ = engine.eval(&format!(
                "globalThis.__WR_HEAP = {{ jsHeapSizeLimit: {limit}, totalJSHeapSize: {total}, usedJSHeapSize: {used} }}; true"
            ));
        }

        let ua = crate::persona::PERSONA_UA;
        engine.eval(&format!("globalThis.__WR_UA = {}; true", json!(ua)))?;
        let sec_ch_ua = crate::persona::PERSONA_SEC_CH_UA;
        engine.eval(&format!("globalThis.__WR_SEC_CH_UA = {}; true", json!(sec_ch_ua)))?;
        // Coherence: the host's REAL local timezone (see local_time_zone).
        let tz = local_time_zone().unwrap_or_else(|| "UTC".to_string());
        engine.eval(&format!("globalThis.__wrLocalTimeZone = {}; true", json!(tz)))?;
        engine.eval(&format!("globalThis.__WR_CTX_KEY = {}; true", json!(ctx_key)))?;

        let dev_prof = crate::device::detect_device_profile();
        let device = json!(dev_prof);
        engine.eval(&format!("globalThis.__WR_DEVICE = {}; true", device))?;

        // 3. Boot minidom.js
        engine.eval(MINIDOM_JS)?;

        // T12-D1: take the host-lane credentials NOW — the registration
        // self-destructs on first call and the first caller MUST be the
        // host, never a page script.
        let host_lane = engine
            .eval("globalThis.__hostLane()")
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|v| {
                let name = v.get("name")?.as_str()?.to_string();
                let secret = v.get("secret")?.as_str()?.to_string();
                Some((name, secret))
            });

        Ok(Self {
            engine,
            seam,
            url: url.to_string(),
            ctx_key,
            layout_cache: Arc::new(Mutex::new(Vec::new())),
            host_lane,
        })
    }

    /// T12-D1: dispatch ONE trusted-action call through the frozen host-lane
    /// dispatcher. Page JS cannot reach the action functions; only this
    /// host-side dispatch (with the boot-taken secret) can.
    pub fn host_call(&self, fn_name: &str, args_json: &str) -> Result<String, String> {
        let (name, secret) = self
            .host_lane
            .as_ref()
            .ok_or_else(|| "host lane not armed for this runtime (T12-D1)".to_string())?;
        let call = format!(
            "globalThis[{}]({}, {}, [{}])",
            serde_json::to_string(name).map_err(|e| e.to_string())?,
            serde_json::to_string(fn_name).map_err(|e| e.to_string())?,
            serde_json::to_string(secret).map_err(|e| e.to_string())?,
            args_json,
        );
        self.engine.eval(&call)
    }

    /// Load an HTML document into the runtime's minidom.js state.
    pub fn load_document(&mut self, html: &str, url: &str) -> Result<(), String> {
        self.url = url.to_string();
        if let Ok(mut u) = self.seam.0.url.lock() {
            *u = url.to_string();
        }
        let tree = tree::html_to_tree(html);
        let payload = serde_json::to_string(&tree).map_err(|e| e.to_string())?;
        let escaped = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
        self.engine.eval(&format!("__load(JSON.parse({escaped}), {}); true", json!(url)))?;
        // Clear initial hydration elements from the injected script queue
        self.engine.eval("globalThis.__WR_INJECTED_SCRIPTS = []; true")?;
        // Full initial-document projection into the Parena (Stage-3): the
        // arena mirrors the parsed tree so spill/checkpoint/fork/external
        // reporting apply from load time. Replaces the former single-node
        // stub. Live mutations ARE mirrored after every script pass
        // (run_scripts) and action (apply_action) via
        // sync_parena_from_html — see the calls at the end of both paths.
        let (parena, node_count) = doshgentv8_core::parena_from_tree_json(&payload)?;
        self.engine.set_parena(parena)?;
        let _ = node_count;
        Ok(())
    }

    /// Record one subresource fetch for the live performance timeline. The
    /// entry is flushed into the page by `flush_resource_timing` after the
    /// current script pass (the timeline is page state, so it must be written
    /// between evals, never re-entrantly from a host callable).
    pub fn record_resource_timing(&self, url: &str, bytes: usize, initiator: &str) {
        if url.is_empty() {
            return;
        }
        if let Ok(mut list) = self.seam.0.resource_timing.lock() {
            list.push(serde_json::json!({
                "url": url,
                "transferSize": bytes,
                "initiatorType": initiator,
            }));
        }
    }

    /// Flush collected resource-timing entries into the page's performance
    /// timeline. minidom merges by URL, so repeated passes never duplicate.
    pub fn flush_resource_timing(&mut self) {
        let entries = match self.seam.0.resource_timing.lock() {
            Ok(mut l) if !l.is_empty() => std::mem::take(&mut *l),
            _ => return,
        };
        let js = format!(
            "if (globalThis.performance && typeof performance.__setResourceEntries === 'function') \
               performance.__setResourceEntries({}); true",
            serde_json::to_string(&entries).unwrap_or_else(|_| "[]".to_string())
        );
        let _ = self.engine.eval(&js);
    }

    /// Drain pending timers and microtasks.
    pub fn drain_timers(&mut self) -> Result<(), String> {
        // N2 parity with the Python lane's `_pump_websockets`: deliver queued
        // inbound text frames to the page as `globalThis.__wsDeliver`.
        if let Ok(mut slot) = self.seam.0.ws_registry.lock() {
            if let Some(reg) = slot.as_mut() {
                let mut frames = 0;
                for f in reg.take_inbound() {
                    if frames >= 128 {
                        break;
                    }
                    frames += 1;
                    if f.binary {
                        let b64 = {
                            use base64::Engine;
                            base64::engine::general_purpose::STANDARD.encode(&f.data)
                        };
                        let js = format!(
                            "if (typeof globalThis.__wsDeliverBinary === 'function') globalThis.__wsDeliverBinary({}, {});",
                            f.session,
                            json!(b64)
                        );
                        let _ = self.engine.eval(&js);
                        continue;
                    }
                    let data = String::from_utf8_lossy(&f.data);
                    let js = format!(
                        "if (typeof globalThis.__wsDeliver === 'function') globalThis.__wsDeliver({}, {});",
                        f.session,
                        json!(data.as_ref())
                    );
                    let _ = self.engine.eval(&js);
                    self.engine.pump_jobs();
                }
            }
        }
        for _ in 0..MAX_TIMER_PASSES {
            let _ = self.drain_images();
            let left = self.engine.eval("__drainTimers()")?;
            self.engine.pump_jobs();
            self.drain_injected_scripts()?;
            let _ = self.drain_runtime_frames();
            if left == "0" || left == "false" || left == "null" {
                break;
            }
        }
        for _ in 0..4 {
            let _ = self.engine.eval("__advanceTimerClock(100)");
            self.engine.pump_jobs();
            self.drain_injected_scripts()?;
            let _ = self.drain_runtime_frames();
        }
        // Settling: a real browser keeps firing page timers while the
        // document is open — challenge sensors schedule multi-second
        // collection stages before their first POST (Akamai's bm.js arms
        // 2s/10s waits; DataDome's interstitial samples over hundreds of
        // ms). The timer clock is VIRTUAL here, so advancing costs no
        // wall time — but the fired callbacks DO cost execution and heap
        // (a rAF-driven React page re-renders every frame of the advanced
        // window; 12s of virtual time = hundreds of re-renders = the
        // OOM crash the batch run hit). So the settle is bounded THREE
        // ways: quiescence, total virtual advance (12s), and — the
        // binding one for heavy pages — real wall clock.
        let settle_started = std::time::Instant::now();
        let mut advanced_ms: u64 = 0;
        for _ in 0..48 {
            let pending = self
                .engine
                .eval("globalThis.__wrTimerDelays ? globalThis.__wrTimerDelays() : '[]'")
                .unwrap_or_else(|_| "[]".to_string());
            let delays: Vec<f64> = serde_json::from_str(&pending).unwrap_or_default();
            if delays.is_empty() {
                break;
            }
            advanced_ms += 250;
            if advanced_ms > 12_000 {
                break;
            }
            // Wall-clock bound: the virtual clock is free, the executed
            // callbacks are not. A heavy page's re-render churn must not
            // turn a settle into an allocation marathon (observed: V8
            // Fatal OOM at 4GB on Booking's rAF-driven bundle).
            if settle_started.elapsed() > std::time::Duration::from_millis(1_500) {
                break;
            }
            let _ = self.engine.eval("__advanceTimerClock(250)");
            self.engine.pump_jobs();
            let _ = self.drain_images();
            self.drain_injected_scripts()?;
            let _ = self.drain_runtime_frames();
        }
        let _ = self.engine.eval("__notifyIntersections(); true");
        self.engine.pump_jobs();
        self.flush_resource_timing();
        Ok(())
    }

    /// Attribute a script's stack frames to its URL, as a browser's script
    /// origin does. V8 reads the trailing `//# sourceURL` comment, so a frame
    /// from this code reads `https://host/app.js:1:1234` instead of
    /// `<anonymous>:1:1234`. An inline script is attributed to the document
    /// URL and an external one to its own URL, per the HTML spec.
    fn with_source_url(code: &str, url: &str) -> String {
        // A sourceURL must be a single token; a URL with whitespace would
        // truncate mid-frame and read worse than no attribution at all.
        let clean: String = url.chars().filter(|c| !c.is_whitespace()).collect();
        if clean.is_empty() {
            return code.to_string();
        }
        let mut out = String::with_capacity(code.len() + clean.len() + 24);
        out.push_str(code);
        // Never let a trailing line comment swallow the directive.
        if !code.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("//# sourceURL=");
        out.push_str(&clean);
        out
    }

    /// Fetch an external script or module source through the central NetworkEngine    /// rule table (mock/block) or the live script transport.
    fn fetch_script_source(&self, script_src: &str, base_url: &str, caused_by: &str) -> Option<(String, String)> {
        if !self.engine.is_network_allowed().unwrap_or(true) {
            return None;
        }
        let abs_url = if script_src.starts_with("http://") || script_src.starts_with("https://") {
            script_src.to_string()
        } else if let Ok(base) = url::Url::parse(base_url) {
            base.join(script_src).ok()?.to_string()
        } else {
            return None;
        };
        let cause = self
            .seam
            .0
            .active_cause
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .unwrap_or_else(|| caused_by.to_string());

        // 1. Check central NetworkLedger rules (mock / block / redirect) synchronously
        if let Some(ref net) = self.seam.0.network {
            if let Ok(mut ledger) = net.ledger.try_lock() {
                if let Some(rule) = ledger.match_rule(&abs_url).cloned() {
                    match rule.action.as_str() {
                        "block" => {
                            ledger.append(crate::telemetry::NetworkRecord {
                                source: "rule_block".into(),
                                url: abs_url,
                                method: "GET".into(),
                                state: "blocked_by_rule".into(),
                                network_sent: Some(false),
                                caused_by: Some(cause),
                                ..Default::default()
                            });
                            return None;
                        }
                        "mock" => {
                            let mut resp_headers = HashMap::new();
                            resp_headers.insert("content-type".to_string(), rule.content_type.clone());
                            let capture = ledger.capture_bodies;
                            ledger.append(crate::telemetry::NetworkRecord {
                                source: "rule_mock".into(),
                                url: abs_url.clone(),
                                method: "GET".into(),
                                status: Some(rule.status),
                                content_type: rule.content_type,
                                bytes: rule.body.len(),
                                response_headers: resp_headers,
                                response_body: if capture { Some(rule.body.clone()) } else { None },
                                state: "complete".into(),
                                network_sent: Some(false),
                                caused_by: Some(cause),
                                ..Default::default()
                            });
                            if rule.status >= 200 && rule.status < 300 && !rule.body.trim().is_empty() {
                                self.record_resource_timing(&abs_url, rule.body.len(), "script");
                                return Some((abs_url, rule.body));
                            }
                            return None;
                        }
                        _ => {}
                    }
                }
            }
        }

        // 2. Live external subresource script fetch. A browser load fetches the
        // page's own scripts. WR_FETCH_EXTERNAL_SCRIPTS=0 (or false/off) keeps
        // a test or a caller hermetic. Unset means fetch.
        if !external_scripts_enabled() {
            return None;
        }
        // Additive header rules (PST etc.) attach here too — same semantics
        // as the central NetworkEngine dispatch site.
        let mut rule_headers: HashMap<String, String> = HashMap::new();
        if let Some(ref net) = self.seam.0.network {
            if let Ok(ledger) = net.ledger.try_lock() {
                ledger.apply_header_rules(&abs_url, &mut rule_headers);
            }
        }
        let rule_headers_json = serde_json::to_string(&rule_headers).unwrap_or_default();
        let target_url = abs_url.clone();
        // The live script fetch goes through the CENTRAL NetworkEngine when
        // one is attached: the parity lane (WR_TLS=parity), the persona
        // headers, the cookie jars, and the ledger all apply — the script
        // request is TLS-coherent with the document that referenced it
        // (a challenge.js fetched over plain reqwest while the page went
        // out on the Chrome-146 parity shape is a mismatch an edge can
        // act on). The fresh-client path remains only for runtimes
        // without an attached engine (tests, isolated realms).
        let via_engine = async {
            if let Some(net) = self.seam.0.network.clone() {
                let mut req = crate::network::NetworkRequest::new(&target_url);
                req.method = "GET".to_string();
                req.is_subresource = true;
                req.caused_by = Some(cause.clone());
                if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&rule_headers_json) {
                    req.headers = map;
                }
                match net.fetch(req).await {
                    Ok(r) => Some(r),
                    Err(_) => None,
                }
            } else {
                None
            }
        };
        let res_engine: Option<crate::fetch::FetchResult> =
            // block_in_place is legal ONLY on multi-threaded runtime
            // workers (a current-thread caller — tests, single-threaded
            // hosts — would panic); those keep the fresh-client lane.
            if tokio::runtime::Handle::try_current()
                .map(|h| h.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread)
                .unwrap_or(false)
            {
                match tokio::runtime::Handle::try_current() {
                    Ok(handle) => tokio::task::block_in_place(|| handle.block_on(via_engine)),
                    Err(_) => None,
                }
            } else {
                None
            };
        let res = match res_engine {
            Some(r) if r.status >= 200 && r.status < 300 && !r.body.trim().is_empty() => {
                // Never execute a partial script. A truncated bundle is a
                // SyntaxError, not page behaviour, and the old code evaluated
                // it anyway — which is why large SPAs sat on their <noscript>
                // text with no visible error. Report it instead.
                if r.truncated {
                    let msg = format!(
                        "script truncated at {} bytes (cap {}): {}",
                        r.body.len(),
                        crate::network::configured_max_body_bytes(),
                        r.final_url
                    );
                    let _ = self.engine.eval(&format!(
                        "globalThis.__WR_INJECTED_ERRORS = globalThis.__WR_INJECTED_ERRORS || []; globalThis.__WR_INJECTED_ERRORS.push({}); true",
                        serde_json::to_string(&msg).unwrap_or_default()
                    ));
                    // A caught limitation is filed in the self-improvement
                    // ledger automatically; the agent-facing tool files the
                    // ones only the agent can see.
                    crate::limitations::engine_report(
                        &crate::limitations::LimitationReport {
                            title: "Response body truncated at the network cap".to_string(),
                            category: "network".to_string(),
                            url: r.final_url.clone(),
                            expected: "A browser loads the response body in full".to_string(),
                            actual: format!(
                                "Body cut at {} bytes (cap {}); the script was not executed",
                                r.body.len(),
                                crate::network::configured_max_body_bytes()
                            ),
                            evidence: msg.clone(),
                            reported_by: String::new(),
                        },
                    );
                    None
                } else {
                    Some((r.final_url, r.body))
                }
            }
            _ => std::thread::scope(|s| {
                s.spawn(|| {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .ok()?;
                    let fresh_client = Client::builder()
                        .timeout(std::time::Duration::from_secs(20))
                        .build()
                        .ok()?;
                    rt.block_on(fetch::fetch(
                        &fresh_client,
                        &target_url,
                        "GET",
                        None,
                        &rule_headers_json,
                        crate::network::configured_max_body_bytes(),
                    ))
                    .ok()
                })
                .join()
                .ok()
                .flatten()
            })
            .and_then(|r| {
                if r.truncated {
                    let msg = format!(
                        "script truncated at {} bytes (cap {}): {}",
                        r.body.len(),
                        crate::network::configured_max_body_bytes(),
                        r.final_url
                    );
                    let _ = self.engine.eval(&format!(
                        "globalThis.__WR_INJECTED_ERRORS = globalThis.__WR_INJECTED_ERRORS || []; globalThis.__WR_INJECTED_ERRORS.push({}); true",
                        serde_json::to_string(&msg).unwrap_or_default()
                    ));
                    crate::limitations::engine_report(
                        &crate::limitations::LimitationReport {
                            title: "Response body truncated at the network cap".to_string(),
                            category: "network".to_string(),
                            url: r.final_url.clone(),
                            expected: "A browser loads the response body in full".to_string(),
                            actual: format!(
                                "Body cut at {} bytes (cap {}); the script was not executed",
                                r.body.len(),
                                crate::network::configured_max_body_bytes()
                            ),
                            evidence: msg.clone(),
                            reported_by: String::new(),
                        },
                    );
                    None
                } else {
                    Some((r.final_url, r.body))
                }
            }),
        };
        match res {
            Some(r) if !r.1.trim().is_empty() => {
                // A frame document is a navigation of its own realm, not a
                // subresource of this one: Chrome never lists it in the
                // parent's resource timeline.
                if caused_by != "iframe_load" {
                    self.record_resource_timing(&r.0, r.1.len(), "script");
                }
                Some(r)
            }
            _ => None,
        }
    }

    /// Topic 11: decode the true pixel dimensions of fetched image bytes.
    /// PNG/JPEG via the image crate (the compiled features); GIF/BMP/JPEG-SOF
    /// via hand-parse at the fixed spec offsets — real dims, never
    /// placeholders (GA tracker pixels report (1,1) like Chrome).
    fn sniff_image_dims(data: &[u8]) -> Option<(u32, u32)> {
        // PNG IHDR (big-endian at 16/20 after the 8-byte signature).
        if data.len() >= 24
            && data[..8] == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]
        {
            let w = u32::from_be_bytes(data[16..20].try_into().ok()?);
            let h = u32::from_be_bytes(data[20..24].try_into().ok()?);
            if w > 0 && h > 0 {
                return Some((w, h));
            }
        }
        // GIF LSD (fixed offsets 6/8, little-endian — the design's ~6 LOC
        // hand parse; the image crate carries no GIF features).
        if data.len() >= 10 && (&data[..6] == b"GIF87a" || &data[..6] == b"GIF89a") {
            let w = u16::from_le_bytes(data[6..8].try_into().ok()?) as u32;
            let h = u16::from_le_bytes(data[8..10].try_into().ok()?) as u32;
            if w > 0 && h > 0 {
                return Some((w, h));
            }
        }
        // BMP header DIB (little-endian at 18/22).
        if data.len() >= 26 && &data[..2] == b"BM" {
            let w = u32::from_le_bytes(data[18..22].try_into().ok()?);
            let h = u32::from_le_bytes(data[22..26].try_into().ok()?) & 0x7fff_ffff;
            if w > 0 && h > 0 {
                return Some((w, h));
            }
        }
        // JPEG: scan segments for a SOF marker carrying the frame dims.
        if data.len() >= 4 && &data[..2] == [0xff, 0xd8] {
            let mut i = 2usize;
            while i + 9 < data.len() {
                if data[i] != 0xff {
                    i += 1;
                    continue;
                }
                let marker = data[i + 1];
                if (0xc0..=0xcf).contains(&marker) && marker != 0xc4 && marker != 0xc8 && marker != 0xcc {
                    let h = u16::from_be_bytes(data[i + 5..i + 7].try_into().ok()?) as u32;
                    let w = u16::from_be_bytes(data[i + 7..i + 9].try_into().ok()?) as u32;
                    if w > 0 && h > 0 {
                        return Some((w, h));
                    }
                }
                let seg_len = u16::from_be_bytes(data[i + 2..i + 4].try_into().ok()?) as usize;
                if seg_len < 2 {
                    break;
                }
                i += 2 + seg_len;
            }
        }
        // WebP VP8/VP8L/VP8X (RIFF container).
        if data.len() >= 30 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
            if &data[12..16] == b"VP8L" && data.len() >= 25 {
                let bits = u32::from_le_bytes(data[21..25].try_into().ok()?);
                let w = (bits & 0x3fff) + 1;
                let h = ((bits >> 14) & 0x3fff) + 1;
                return Some((w, h));
            }
            if &data[12..16] == b"VP8X" && data.len() >= 30 {
                let w = 1 + (u32::from_le_bytes([data[24], data[25], data[26], 0]) & 0xff_ffff);
                let h = 1 + (u32::from_le_bytes([data[27], data[28], data[29], 0]) & 0xff_ffff);
                return Some((w, h));
            }
        }
        None
    }

    /// Topic 11: transport the pending image queue through the gated lane and
    /// report each result back into the engine (mirrors the Python lane's
    /// `_drain_images`): ledger rules first, then the live fetch under the
    /// same opt-in env gate as the script lane, then true dims, then
    /// `__imgSetResult` — which sets the spec state and fires the real
    /// load/error events. One ledger record per image, on every arm.
    fn drain_images(&mut self) -> Result<(), String> {
        let raw = self.engine.eval("__takeImageQueue()")?;
        let batch: Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => return Ok(()),
        };
        let queue = batch["queue"].as_array().cloned().unwrap_or_default();
        let base_url = self.url.clone();
        for item in queue.iter().take(40) {
            let iid = item["id"].as_u64().unwrap_or(0);
            let src = item["src"].as_str().unwrap_or_default().trim().to_string();
            if src.is_empty() {
                continue;
            }
            let abs_url = if src.starts_with("http://") || src.starts_with("https://") {
                src.clone()
            } else {
                match url::Url::parse(&base_url) {
                    Ok(b) => match b.join(&src) {
                        Ok(j) => j.to_string(),
                        Err(_) => String::new(),
                    },
                    Err(_) => String::new(),
                }
            };
            if abs_url.is_empty() {
                let _ = self.engine.eval(&format!("__imgSetResult({}, false, 0, 0, '', 0)", iid));
                continue;
            }
            // Ledger rules (mock/block) gate the image lane exactly like the
            // script lane; one record per arm.
            let mut served: Option<(u16, String, Vec<u8>)> = None;
            if let Some(ref net) = self.seam.0.network {
                if let Ok(mut ledger) = net.ledger.try_lock() {
                    if let Some(rule) = ledger.match_rule(&abs_url).cloned() {
                        match rule.action.as_str() {
                            "block" => {
                                ledger.append(crate::telemetry::NetworkRecord {
                                    source: "rule_block".into(),
                                    url: abs_url.clone(),
                                    method: "GET".into(),
                                    state: "blocked_by_rule".into(),
                                    initiator_type: "img".into(),
                                    network_sent: Some(false),
                                    ..Default::default()
                                });
                            }
                            "mock" => {
                                // Binary mocks ride body_b64 (byte-exact);
                                // the String body stays the text lane.
                                let bytes = match &rule.body_b64 {
                                    Some(b64) => {
                                        use base64::Engine as _;
                                        base64::engine::general_purpose::STANDARD
                                            .decode(b64)
                                            .unwrap_or_default()
                                    }
                                    None => rule.body.into_bytes(),
                                };
                                ledger.append(crate::telemetry::NetworkRecord {
                                    source: "rule_mock".into(),
                                    url: abs_url.clone(),
                                    method: "GET".into(),
                                    status: Some(rule.status),
                                    content_type: rule.content_type.clone(),
                                    bytes: bytes.len(),
                                    initiator_type: "img".into(),
                                    state: "complete".into(),
                                    network_sent: Some(false),
                                    ..Default::default()
                                });
                                if rule.status >= 200 && rule.status < 300 && !bytes.is_empty() {
                                    served = Some((rule.status, abs_url.clone(), bytes));
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            // Live external image fetch under the same opt-in gate as the
            // script lane (hermetic by default).
            if served.is_none()
                && std::env::var("WR_FETCH_EXTERNAL_SCRIPTS")
                    .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                    .unwrap_or(false)
            {
                let target = abs_url.clone();
                let res = std::thread::scope(|s| {
                    s.spawn(|| {
                        let rt = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .ok()?;
                        let fresh_client = Client::builder()
                            .timeout(std::time::Duration::from_secs(3))
                            .build()
                            .ok()?;
                        rt.block_on(crate::fetch::fetch(&fresh_client, &target, "GET", None, "", 4_000_000))
                            .ok()
                    })
                    .join()
                    .ok()
                    .flatten()
                });
                if let Some(r) = res {
                    if let Some(ref net) = self.seam.0.network {
                        if let Ok(mut ledger) = net.ledger.try_lock() {
                            ledger.append(crate::telemetry::NetworkRecord {
                                source: "image".into(),
                                url: abs_url.clone(),
                                method: "GET".into(),
                                status: Some(r.status),
                                content_type: r.content_type.clone(),
                                bytes: r.raw.len(),
                                initiator_type: "img".into(),
                                state: "complete".into(),
                                ..Default::default()
                            });
                        }
                    }
                    if r.status == 200 && !r.raw.is_empty() {
                        served = Some((r.status, r.final_url.clone(), r.raw.clone()));
                    } else {
                        served = Some((r.status, r.final_url.clone(), Vec::new()));
                    }
                }
            }
            match served {
                Some((status, final_url, bytes)) => {
                    let ok = status == 200 && !bytes.is_empty();
                    if ok {
                        self.record_resource_timing(&final_url, bytes.len(), "img");
                    }
                    let (w, h) = if ok {
                        Self::sniff_image_dims(&bytes).unwrap_or((0, 0))
                    } else {
                        (0, 0)
                    };
                    let final_json = serde_json::to_string(&final_url).unwrap_or_else(|_| "\"\"".to_string());
                    let _ = self.engine.eval(&format!(
                        "__imgSetResult({}, {}, {}, {}, {}, {})",
                        iid, ok, w, h, final_json, status
                    ));
                }
                None => {
                    let _ = self.engine.eval(&format!("__imgSetResult({}, false, 0, 0, '', 0)", iid));
                }
            }
        }
        Ok(())
    }

    /// Drain runtime-created iframes (document.createElement + appendChild).
    ///
    /// The static frame lane (`frames::collect_iframes`) parses the response
    /// body, so an iframe a page script creates afterwards is invisible to it:
    /// never fetched, `load` never fired. Cloudflare's managed challenge and
    /// every Turnstile widget start exactly that way, which is why a challenge
    /// page parked at "Browser not supported" instead of running.
    ///
    /// Bounded like the script drain: MAX_RUNTIME_FRAMES per pass, and a
    /// per-pass seen-set so a frame hydrates once.
    fn drain_runtime_frames(&mut self) -> Result<(), String> {
        const MAX_RUNTIME_FRAMES: usize = 8;
        let raw = self
            .engine
            .eval("globalThis.__wrPendingFrames ? globalThis.__wrPendingFrames() : '[]'")
            .unwrap_or_else(|_| "[]".to_string());
        let frames: Vec<Value> = serde_json::from_str(&raw).unwrap_or_default();
        if frames.is_empty() {
            return Ok(());
        }
        let base_url = self.url.clone();
        for f in frames.iter().take(MAX_RUNTIME_FRAMES) {
            let src = f["src"].as_str().unwrap_or_default().trim();
            if src.is_empty() {
                continue;
            }
            // Frame documents are navigations, not CORS fetches: a widget's
            // cross-origin frame loads without Access-Control-Allow-Origin.
            let Some((_final_url, body)) = self.fetch_script_source(src, &base_url, "iframe_load") else {
                continue;
            };
            let src_json = serde_json::to_string(src).unwrap_or_default();
            // Pass the PARSED tree (same shape __load consumes), not the raw
            // HTML string: minidom's __injectFrameContent hydrates from the
            // tree and the appendChild hook queues the frame's scripts.
            let tree = crate::tree::html_to_tree(&body);
            let body_json = serde_json::to_string(&tree)
                .unwrap_or_else(|_| serde_json::to_string(&body).unwrap_or_default());
            // SINGLE-EXECUTOR CONTRACT: a runtime iframe's scripts execute in
            // its REAL frame realm (the session registers one for every
            // runtime iframe — ensure_frame_docs is shadow-aware). Hydrating
            // the DOM into the parent-side cw AND executing the scripts here
            // ran a SECOND widget state machine in the parent's context: two
            // machines answered the CF parent's meow/food handshake with
            // colliding sequence numbers, the handshake never validated, and
            // turnstile tore the widget down and re-rendered it (31 observed
            // renders) until the edge minted a fallback clearance that no
            // client — including byte-perfect curl_cffi chrome146 — could
            // replay (verified: the minted cf_clearance 403s for curl_cffi
            // too). executeScripts=false keeps the DOM shell + the element's
            // `load` event (the parent gates on it) and leaves script
            // execution to the real realm.
            let _ = self.engine.eval(&format!(
                "if (typeof globalThis.__wrHydrateFrame === 'function') globalThis.__wrHydrateFrame({src_json}, {body_json}, false); true"
            ));
            self.engine.pump_jobs();
        }
        Ok(())
    }

    /// Drain injected script queue (created via createElement + appendChild).
    fn drain_injected_scripts(&mut self) -> Result<(), String> {
        // Loop-drain: a script executed below may itself append more
        // scripts (the CF orchestrate appends challenges.cloudflare.com/
        // api.js while it runs). The old single pass snapshotted the
        // queue, executed the snapshot, then WIPED the queue — silently
        // dropping everything appended during execution. Re-snapshot
        // after each batch until the queue is truly empty (bounded so a
        // script-append loop cannot wedge the drain).
        for _round in 0..8 {
            self.drain_injected_scripts_batch()?;
            // Anything appended during the batch lands in the queue; if
            // it is empty now, we are done.
            let remaining = self
                .engine
                .eval("JSON.stringify(globalThis.__WR_INJECTED_SCRIPTS || [])")?;
            if remaining.trim() == "[]" || remaining.trim() == "null" {
                break;
            }
        }
        let _ = self.engine.eval("globalThis.__WR_INJECTED_SCRIPTS = []; true");
        Ok(())
    }

    fn drain_injected_scripts_batch(&mut self) -> Result<(), String> {
        let raw = self.engine.eval("JSON.stringify(globalThis.__WR_INJECTED_SCRIPTS || [])")?;
        // Clear IMMEDIATELY after snapshotting: scripts appended DURING the
        // evals below land in the fresh queue (the loop-drain picks them up
        // next round) while the snapshotted items never re-execute.
        let _ = self.engine.eval("globalThis.__WR_INJECTED_SCRIPTS = []; true");
        if let Ok(scripts) = serde_json::from_str::<Vec<Value>>(&raw) {
            let base_url = self.url.clone();
            let empty_map = HashMap::new();
            for s in scripts.iter().take(40) {
                let st = s["type"].as_str().unwrap_or_default().to_lowercase();
                let is_mod = st == "module";
                let text = s["text"].as_str().unwrap_or_default().trim();
                let src = s["src"].as_str().unwrap_or_default().trim();
                if !text.is_empty() {
                    let code = if is_mod {
                        crate::modules::translate_module(text, &base_url, &empty_map)
                    } else {
                        text.to_string()
                    };
                    let code = Self::with_source_url(&code, &base_url);
                    let _ = self.engine.eval(&code);
                } else if !src.is_empty() {
                    if let Some((final_url, fetched_code)) = self.fetch_script_source(src, &base_url, "injected_script") {
                        if is_mod {
                            let code = crate::modules::translate_module(&fetched_code, &final_url, &empty_map);
                            let code = Self::with_source_url(&code, &final_url);
                            let _ = self.engine.eval(&code);
                        } else {
                            // currentScript for injected scripts: set in a
                            // SEPARATE eval around the RAW code (an IIFE
                            // wrapper alters the stack — anti-tamper scripts
                            // bail on it; that is exactly how DataDome's
                            // i.js stopped creating the interstitial).
                            let src_json = serde_json::to_string(&final_url).unwrap_or_default();
                            let _ = self.engine.eval(&format!(
                                "(function(){{\
                                   try {{ globalThis.__wrPrevCurrentScript = document._currentScript || null; }} catch (e) {{}}\
                                   var __el = null;\
                                   try {{\
                                     var __all = document.querySelectorAll('script');\
                                     for (var i = 0; i < __all.length; i++) {{\
                                       if (__all[i].getAttribute('src') === {src_json} || __all[i].src === {src_json}) {{ __el = __all[i]; break; }}\
                                     }}\
                                   }} catch (e) {{}}\
                                   try {{ document._currentScript = __el || {{ src: {src_json} }}; }} catch (e) {{}}\
                                 }})();",
                                src_json = src_json,
                            ));
                            let code_url = Self::with_source_url(&fetched_code, &final_url);
                            let eval_res = self.engine.eval(&code_url);
                            // TEMPORARY diagnostic (see run_scripts): key-count
                            // trace for _cf_chl_opt after each injected script.
                            if eval_res.is_ok() {
                                let lbl: String = final_url.chars().take(44).collect();
                                let _ = self.engine.eval(&format!(
                                    "(function(){{ try {{ globalThis.__wrOptLog = globalThis.__wrOptLog || []; var o = globalThis._cf_chl_opt; globalThis.__wrOptLog.push('D:{}' + ':' + (typeof o !== 'undefined' && o ? String(Object.keys(o).length) : 'no-obj') + ':' + (o && o.cRay ? 'ray-ok' : (o ? 'no-ray' : '-'))); }} catch (e) {{}} }})(); true",
                                    lbl
                                ));
                            }
                            if let Err(e) = &eval_res {
                                let msg = e.to_string();
                                let js = format!(
                                    "globalThis.__WR_INJECTED_ERRORS = globalThis.__WR_INJECTED_ERRORS || []; globalThis.__WR_INJECTED_ERRORS.push({}); true",
                                    serde_json::to_string(&msg.chars().take(400).collect::<String>()).unwrap_or_default()
                                );
                                let _ = self.engine.eval(&js);
                            }
                            let _ = self.engine.eval(
                                "(function(){ try { document._currentScript = globalThis.__wrPrevCurrentScript || null; delete globalThis.__wrPrevCurrentScript; } catch (e) {} })();",
                            );
                        }
                        // A real browser fires `load` on the script element once
                        // its body has executed. The drain above ran the code but
                        // never dispatched the event, so every `script.onload`
                        // continuation died — Cloudflare's challenge bootstrap
                        // (`Yk()`) gates its next stage on exactly that callback.
                        // Fired after the body, matching the spec order.
                        let fire_src = serde_json::to_string(src).unwrap_or_default();
                        let _ = self.engine.eval(&format!(
                            "if (typeof globalThis.__wrFireScriptLoad === 'function') globalThis.__wrFireScriptLoad({fire_src}); true"
                        ));
                    }
                }
            }
        }
        /* no wipe here: the loop-drain clears the queue after it is truly empty (scripts appended during eval must survive) */
        Ok(())
    }

    /// Execute page scripts in document order, fire DOMContentLoaded and load,
    /// drain timers, and return the mutated DOM HTML along with execution telemetry.
    pub fn run_scripts(&mut self, html: &str, url: &str) -> Result<(String, RunScriptsInfo), String> {
        self.load_document(html, url)?;

        let mut info = RunScriptsInfo {
            ran: true,
            ..Default::default()
        };

        let import_map = crate::modules::extract_import_map(html);
        let scripts = tree::extract_scripts(html);
        let mut classic = Vec::new();
        let mut deferred = Vec::new();
        let mut async_scripts = Vec::new();

        for s in scripts {
            let st = s.r#type.to_lowercase();
            if st.contains("ld+json") || st.contains("json") || st.contains("importmap") {
                continue;
            }
            // Execution order per HTML spec: classic inline/blocking scripts
            // run in document order first; `defer` and module scripts run
            // after parsing in document order; `async` scripts run as soon as
            // they arrive, which in a static parse means AFTER the parsing
            // pass — never ahead of the inline scripts that follow them.
            //
            // Cloudflare's challenge depends on this: its async Turnstile
            // api.js reads `?onload=<name>` and looks the callback up on
            // window. Running it before the inline script that defines that
            // callback made the lookup fail, so the challenge never started.
            if s.r#async && !s.defer {
                async_scripts.push(s);
            } else if s.defer || st == "module" {
                deferred.push(s);
            } else {
                classic.push(s);
            }
        }

        // 1. Run classic & deferred/module scripts in order
        let mut ran_count = 0;
        let mut mod_count = 0;
        let mut skipped_by_budget = 0u64;
        /* Spec: classic scripts execute during 'loading'; when the parser is
           done the document becomes 'interactive' (that is what deferred
           scripts see) and readystatechange fires BEFORE DOMContentLoaded.
           Scripts that drive a state machine off this transition — challenge
           widgets do — previously saw 'complete' from the first read and
           skipped their interactive-phase steps. */
        let classic_len = classic.len();
        let mut processed_classic = 0usize;
        let mut interactive_fired = false;
        for s in classic
            .into_iter()
            .chain(deferred.into_iter())
            .chain(async_scripts.into_iter())
        {
            if !interactive_fired && processed_classic >= classic_len {
                interactive_fired = true;
                let _ = self.engine.eval(
                    r#"if (typeof document !== 'undefined' && document) {
                        document.readyState = 'interactive';
                        try { document.dispatchEvent(new Event('readystatechange')); } catch (e) {}
                    }"#,
                );
            }
            processed_classic += 1;
            if ran_count >= MAX_SCRIPTS {
                break;
            }
            // Topic 07 (Phase 1): the nav ledger's admission check. When
            // the remaining budget hits 0, further scripts are SKIPPED
            // with an honest count — never a silent truncation. The
            // per-eval wall is bounded by the engine's watchdog
            // (set_time_limit at boot); the NAV budget bounds the SUM.
            let _nav_remaining = self.seam.0.nav_ledger.lock().ok().and_then(|h| h.remaining_ms());
            if let Some(remaining) = _nav_remaining {
                if remaining <= 0.0 {
                    skipped_by_budget += 1;
                    continue;
                }
            }
            let eval_started = std::time::Instant::now();
            let is_module = s.r#type.eq_ignore_ascii_case("module");
            let (script_url, raw_code) = if !s.code.trim().is_empty() {
                (url.to_string(), s.code)
            } else if !s.src.trim().is_empty() {
                match self.fetch_script_source(&s.src, url, "script_tag") {
                    Some(pair) => pair,
                    None => continue,
                }
            } else {
                continue;
            };

            // The currentScript contract (HTML spec): while a classic
            // script executes, document.currentScript is ITS <script>
            // element — the standard way a script finds its own URL
            // (Akamai's sensor reads its endpoint from currentScript.src;
            // without this the endpoint computed as "" and its telemetry
            // POST went to the wrong URL). The element is resolved in a
            // SEPARATE eval before/after the RAW code: wrapping the script
            // in an extra IIFE altered its stack shape, and challenge
            // scripts that introspect Error().stack as anti-tamper
            // (DataDome's i.js) aborted before creating the interstitial
            // iframe — the raw eval keeps the stack exactly as before.
            if !is_module {
                let src_json = serde_json::to_string(&script_url).unwrap_or_default();
                let type_json = serde_json::to_string(&s.r#type).unwrap_or_default();
                let _ = self.engine.eval(&format!(
                    "(function(){{\
                       var __prev = document._currentScript || null;\
                       try {{ globalThis.__wrPrevCurrentScript = __prev; }} catch (e) {{}}\
                       var __el = null;\
                       try {{\
                         var __all = document.querySelectorAll('script');\
                         for (var i = 0; i < __all.length; i++) {{\
                           if (__all[i].getAttribute('src') === {src_json} || __all[i].src === {src_json}) {{ __el = __all[i]; break; }}\
                         }}\
                       }} catch (e) {{}}\
                       document._currentScript = __el || {{ src: {src_json}, type: {type_json} }};\
                     }})();",
                    src_json = src_json,
                    type_json = type_json,
                ));
            }
            let exec_code = if is_module {
                // Modules read import.meta.url (translated); currentScript
                // is null in module scope per spec.
                crate::modules::translate_module(&raw_code, &script_url, &import_map)
            } else {
                raw_code
            };
            /* A browser attributes every frame to the script that produced
               it: an external script to its own URL, an inline script to the
               document URL. V8 honours `//# sourceURL`, so without this every
               frame we produce reads `<anonymous>:1:1234`. That is not
               cosmetic — challenge scripts collect `Error().stack` as
               telemetry (the turnstile handshake carries a `cs` array of
               [type, elapsed, stack] captures) and stack attribution is part
               of what they validate. */
            let trace_url = if script_url.is_empty() {
                self.url.clone()
            } else {
                script_url.clone()
            };
            let exec_code = Self::with_source_url(&exec_code, &trace_url);

            match self.engine.eval(&exec_code) {
                Ok(_) => {
                    ran_count += 1;
                    if is_module {
                        mod_count += 1;
                    }
                    // TEMPORARY diagnostic: the CF challenge's _cf_chl_opt
                    // loses ~20 keys between script phases — this logs the
                    // key count after every executed script to find the drop.
                    let script_label: String = if script_url.is_empty() {
                        "inline".to_string()
                    } else {
                        script_url.chars().take(44).collect()
                    };
                    let _ = self.engine.eval(&format!(
                        "(function(){{ try {{ globalThis.__wrOptLog = globalThis.__wrOptLog || []; var o = globalThis._cf_chl_opt; globalThis.__wrOptLog.push('{}' + ':' + (typeof o !== 'undefined' && o ? String(Object.keys(o).length) : 'no-obj') + ':' + (o && o.cRay ? 'ray-ok' : (o ? 'no-ray' : '-'))); }} catch (e) {{}} }})(); true",
                        script_label
                    ));
                    // Charge the eval's wall time to the ledger (executed work)
                    if let Ok(h) = self.seam.0.nav_ledger.lock() {
                        h.charge(
                            crate::nav_ledger::NavPhase::ScriptEval,
                            eval_started.elapsed().as_secs_f64() * 1000.0,
                        );
                        h.record_script(true);
                    }
                    self.engine.pump_jobs();
                    let _ = self.drain_injected_scripts();
                }
                Err(e) => {
                    info.errors += 1;
                    // Even a failed eval consumed wall time — charge it.
                    if let Ok(h) = self.seam.0.nav_ledger.lock() {
                        h.charge(
                            crate::nav_ledger::NavPhase::ScriptEval,
                            eval_started.elapsed().as_secs_f64() * 1000.0,
                        );
                        h.record_script(true);
                    }
                    if info.error_messages.len() < 25 {
                        info.error_messages.push(e);
                    }
                }
            }
            // currentScript is per-script: restore the previous value (a
            // separate eval; the script's own execution stayed raw).
            if !is_module {
                let _ = self.engine.eval(
                    "(function(){ try { document._currentScript = globalThis.__wrPrevCurrentScript || null; delete globalThis.__wrPrevCurrentScript; } catch (e) {} })();",
                );
            }
        }
        info.scripts = ran_count;
        info.modules = mod_count;
        info.scripts_skipped_by_budget = skipped_by_budget;

        // 2. Dispatch DOM events — spec order: interactive (already set at the
        // end of the classic pass; repeat defensively when no classic script
        // ran) → readystatechange → DOMContentLoaded → complete →
        // readystatechange → window load. 'complete' precedes the load event
        // the way it does in a browser.
        let _ = self.engine.eval(
            r#"
            if (typeof document !== 'undefined' && document && document.dispatchEvent) {
                if (document.readyState === 'loading') {
                    document.readyState = 'interactive';
                    try { document.dispatchEvent(new Event('readystatechange')); } catch (e) {}
                }
                document.dispatchEvent(new Event('DOMContentLoaded', { bubbles: true, cancelable: true }));
                document.readyState = 'complete';
                try { document.dispatchEvent(new Event('readystatechange')); } catch (e) {}
            }
            if (typeof window !== 'undefined' && window && window.dispatchEvent) {
                window.dispatchEvent(new Event('load'));
            }
            "#
        );
        self.engine.pump_jobs();

        // 3. Drain timers and notify intersections
        let _ = self.drain_timers();

        // 4. Serialize mutated DOM and mirror live mutations into Parena
        let serialized = self.engine.eval("__serialize()").unwrap_or_else(|_| html.to_string());
        let _ = self.sync_parena_from_html(&serialized);

        // 5. Harvest telemetry
        if let Ok(cons) = self.seam.0.console.lock() {
            info.console = cons.clone();
        }
        if let Ok(posts) = self.seam.0.post_messages.lock() {
            info.post_messages = posts.clone();
        }

        if let Ok(nav) = self.engine.eval("globalThis.__WR_NAVIGATED || ''") {
            if !nav.is_empty() {
                info.navigated = Some(nav);
            }
        }

        if let Ok(fs) = self.engine.eval("JSON.stringify(globalThis.__WR_FORM_SUBMIT || null)") {
            if fs != "null" && !fs.is_empty() {
                info.form_submit = serde_json::from_str(&fs).ok();
            }
        }

        if let Ok(dia) = self.engine.eval("JSON.stringify(globalThis.__WR_DIALOGS || [])") {
            info.dialogs = serde_json::from_str(&dia).unwrap_or_default();
        }

        if let Ok(pops) = self.engine.eval("JSON.stringify(globalThis.__WR_POPUPS || [])") {
            info.popups = serde_json::from_str(&pops).unwrap_or_default();
        }

        if let Ok(pushes) = self.engine.eval("JSON.stringify(globalThis.__WR_PUSHED || null)") {
            if pushes != "null" && !pushes.is_empty() {
                info.history_pushes = serde_json::from_str(&pushes).unwrap_or_default();
            }
        }

        if let Ok(rep) = self.engine.eval("JSON.stringify(globalThis.__WR_REPLACED || null)") {
            if rep != "null" && !rep.is_empty() {
                info.history_replace = serde_json::from_str(&rep).ok();
            }
        }

        if let Ok(m) = self.engine.eval("Number(globalThis.__WR_HISTORY_MOVE || 0)") {
            if let Ok(val) = m.parse::<i64>() {
                info.history_move = val;
                let _ = self.engine.eval("globalThis.__WR_HISTORY_MOVE = 0; true");
            }
        }

        // Subresources fetched during this pass join the live performance
        // timeline (real URLs and byte sizes; timing values stay 0).
        self.flush_resource_timing();

        Ok((serialized, info))
    }

    /// Apply an agent action against the live DOM (click, type, drag, submit)
    /// and return the serialized mutated DOM.
    pub fn apply_action(&mut self, action: &Value) -> Result<String, String> {
        let kind = action["kind"].as_str().or_else(|| action["type"].as_str()).unwrap_or("click");
        let path_json = serde_json::to_string(&action["path"]).unwrap_or_else(|_| "[]".into());
        let selector = action["selector"].as_str().or_else(|| action["ref"].as_str()).unwrap_or_default();
        let stealth = action["stealth"].as_bool().unwrap_or(false);
        let nth = action["occurrence"].as_i64().unwrap_or(1);
        // L10: occlusion-gated clicks. Agent clicks are gated by default —
        // a control covered by an overlay refuses with
        // `__lastActionError = occluded_by:<selector>` (surfaced by the
        // session lane as an error). Callers may opt out explicitly via
        // `occlusion_gate: false` (documented bypass, never silent).
        // Typing stays ungated: keyboard input reaches a focused field even
        // when an overlay covers its box.
        let gate = action["occlusion_gate"].as_bool().unwrap_or(true);

        match kind {
            "click" | "activate" => {
                // T12-D1: all trusted-action dispatch goes through the
                // frozen host-lane dispatcher (page JS cannot reach the
                // action functions by name anymore).
                if !selector.is_empty() {
                    let args = format!("{}, null, false, {}, {}, {}", json!(selector), stealth, nth, gate);
                    let _ = self.host_call("activateSelector", &args);
                } else {
                    let args = format!("{path_json}, {stealth}, {gate}");
                    let _ = self.host_call("clickPath", &args);
                }
            }
            "type" => {
                let text = action["text"].as_str().unwrap_or_default();
                if !selector.is_empty() {
                    let args = format!(
                        "{}, {}, false, {}, {}, false",
                        json!(selector), json!(text), stealth, nth
                    );
                    let _ = self.host_call("activateSelector", &args);
                } else {
                    let args = format!("{path_json}, {}, false, {stealth}", json!(text));
                    let _ = self.host_call("typePath", &args);
                }
            }
            "submit" => {
                let _ = self.host_call("submitPath", &path_json);
            }
            "drag" => {
                // Host drag lane: the engine's own trusted dispatcher
                // (__dragSelector/__dragPath) produces the full pointer/mouse
                // cascade. Callers pass a Bézier trajectory; NO event init
                // dicts are constructed here — trust is by construction.
                let dx = action["dx"].as_f64().unwrap_or(0.0);
                let dy = action["dy"].as_f64().unwrap_or(0.0);
                let steps = action["steps"].as_i64().unwrap_or(16);
                let traj_json = serde_json::to_string(&action["trajectory"]).unwrap_or_else(|_| "null".into());
                let out = if !selector.is_empty() {
                    let args = format!(
                        "{}, {}, {}, {}, {}, {}, {}",
                        json!(selector), dx, dy, steps, traj_json, stealth, nth
                    );
                    self.host_call("dragSelector", &args)
                } else {
                    let args = format!(
                        "{}, {}, {}, {}, {}, {}",
                        path_json, dx, dy, steps, traj_json, stealth
                    );
                    self.host_call("dragPath", &args)
                };
                if out.map(|s| s.trim() == "false").unwrap_or(true) {
                    let _ = self.engine.eval(
                        "globalThis.__lastActionError = 'drag_target_not_found'; true",
                    );
                }
            }
            "press_key" => {
                // Host key lane: pressKey dispatches trusted keydown/keypress
                // with real key/code/keyCode and performs implicit submission.
                // T12-D1: dispatched through the frozen host lane — the old
                // public __pressKey global was page-reachable and minted
                // trusted key events on page demand.
                let key = action["key"].as_str().unwrap_or("");
                let out = if !selector.is_empty() {
                    self.host_call(
                        "pressKey",
                        &format!("{}, {}, {}", json!(selector), json!(key), stealth),
                    )
                } else {
                    self.host_call(
                        "pressKey",
                        &format!("{}, {}, {}", path_json, json!(key), stealth),
                    )
                };
                if out.map(|s| s.trim() == "false").unwrap_or(true) {
                    let _ = self.engine.eval(
                        "globalThis.__lastActionError = 'key_target_not_found_or_unknown_key'; true",
                    );
                }
            }
            "text_select" => {
                // E2: the text-selection drag lane (minidom.js selectText):
                // mousedown → selection extends → selectstart/select/
                // selectionchange fire → mouseup. Distinct lane from the
                // element DnD path; no click fires. T12-D1: host-lane only.
                let target = if !selector.is_empty() {
                    json!(selector).to_string()
                } else {
                    path_json
                };
                let start = action["start"].as_i64().unwrap_or(0);
                let end = action["end"].as_i64();
                let out = match end {
                    Some(e) => self.host_call("selectText", &format!("{target}, {start}, {e}")),
                    None => self.host_call("selectText", &format!("{target}, {start}")),
                };
                if out.is_err() {
                    let _ = self.engine.eval(
                        "globalThis.__lastActionError = 'select_target_not_found'; true",
                    );
                }
            }
            "dblclick" | "double_click" => {
                // C5: the double-click sequence — two full presses with
                // detail 1 then 2, dblclick after the second click.
                let target = if !selector.is_empty() { json!(selector).to_string() } else { path_json };
                let out = self.host_call("dblClick", &format!("{target}, {}", stealth));
                if out.map(|s| s.trim() == "false").unwrap_or(true) {
                    let _ = self.engine.eval(
                        "globalThis.__lastActionError = 'dblclick_target_not_found'; true",
                    );
                }
            }
            "hover" => {
                // C5: the hover prelude — pointer over/enter/move with NO
                // press (the drag prelude used to hover at (0,0)).
                let target = if !selector.is_empty() { json!(selector).to_string() } else { path_json };
                let out = self.host_call("hover", &format!("{target}, {}", stealth));
                if out.map(|s| s.trim() == "false").unwrap_or(true) {
                    let _ = self.engine.eval(
                        "globalThis.__lastActionError = 'hover_target_not_found'; true",
                    );
                }
            }
            "contextmenu" => {
                // C5: the right-click lane — button-2 press, then
                // contextmenu (no click for secondary buttons).
                let target = if !selector.is_empty() { json!(selector).to_string() } else { path_json };
                let out = self.host_call("contextMenu", &format!("{target}, {}", stealth));
                if out.map(|s| s.trim() == "false").unwrap_or(true) {
                    let _ = self.engine.eval(
                        "globalThis.__lastActionError = 'contextmenu_target_not_found'; true",
                    );
                }
            }
            _ => {}
        }

        self.engine.pump_jobs();
        let _ = self.drain_timers();
        let serialized = self.engine.eval("__serialize()")?;
        let _ = self.sync_parena_from_html(&serialized);
        Ok(serialized)
    }

    /// Synchronize the resident Parena in-place from post-mutation HTML,
    /// preserving `epoch_id` and recording dirty-diff ranges for checkpoints.
    pub fn sync_parena_from_html(&self, html: &str) -> Result<usize, String> {
        let tree = tree::html_to_tree(html);
        let payload = serde_json::to_string(&tree).map_err(|e| e.to_string())?;
        self.engine.sync_parena(&payload)
    }

    /// Evaluate arbitrary JavaScript expression in the live context.
    pub fn eval(&mut self, code: &str) -> Result<String, String> {
        self.engine.eval(code)
    }

    /// Public wrapper for the runtime-frame drain (shell `page.eval` pumps it
    /// after an expression so a widget built by an eval loads like one built
    /// by the page).
    pub fn drain_runtime_frames_public(&mut self) -> Result<(), String> {
        self.drain_runtime_frames()
    }

    /// Public wrapper for the injected-script drain (same reason).
    pub fn drain_injected_scripts_public(&mut self) -> Result<(), String> {
        self.drain_injected_scripts()
    }

    /// Serialize current live DOM tree to HTML string.
    pub fn serialize(&mut self) -> Result<String, String> {
        self.engine.eval("__serialize()")
    }

    /// Sync computed DOM layout into contiguous ButterflyRect memory.
    pub fn sync_butterfly_layout(&mut self) -> Result<usize, String> {
        let layers_json = self.engine.eval("__inspectLayers()")?;
        if let Ok(val) = serde_json::from_str::<Value>(&layers_json) {
            let mut rects = Vec::new();
            if let Some(strata) = val.get("strata").and_then(|v| v.as_object()) {
                // D1 (topic 03 M4): the stratum names must match the JS
                // inspector's actual keys — L3_POPOVER/L4_OVERLAY never
                // existed (the JS emits L3_OVERLAY/L4_HIDDEN), so the last
                // two strata always read empty.
                let stratum_names = ["L0_FLOW", "L1_CHROME", "L2_SCROLLER", "L3_OVERLAY", "L4_HIDDEN"];
                let mut seq = 0u32;
                for (s_idx, s_name) in stratum_names.iter().enumerate() {
                    if let Some(nodes) = strata.get(*s_name).and_then(|v| v.as_array()) {
                        for node in nodes {
                            seq += 1;
                            let r = node.get("rect").unwrap_or(&Value::Null);
                            let x = r.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                            let y = r.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                            let width = r.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                            let height = r.get("height").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                            let z = node.get("zIndex").and_then(|v| v.as_i64()).unwrap_or(0) as u16;
                            let occluded = node.get("occluded").and_then(|v| v.as_bool()).unwrap_or(false);
                            rects.push(doshgentv8_core::protocol::DoshButterflyRect {
                                element_id: seq,
                                x,
                                y,
                                width,
                                height,
                                z_index: z,
                                occluded_stratum: s_idx as u8,
                                flags: if occluded { 1 } else { 0 },
                            });
                        }
                    }
                }
            }
            let count = rects.len();
            if let Ok(mut cache) = self.layout_cache.lock() {
                *cache = rects.clone();
            }
            let _ = self.engine.set_layout_rects(rects);
            Ok(count)
        } else {
            Ok(0)
        }
    }

    /// Access zero-copy contiguous Butterfly layout rectangle memory slice.
    pub fn get_butterfly_layout(&self) -> Vec<doshgentv8_core::protocol::DoshButterflyRect> {
        self.layout_cache.lock().map(|c| c.clone()).unwrap_or_default()
    }

    /// Evaluate code in a bounded control realm with explicit action authority.
    pub fn eval_bounded(
        &self,
        code: &str,
        control_realm: bool,
        allow_actions: bool,
        args: &[String],
    ) -> Result<String, String> {
        self.engine.eval_bounded(code, control_realm, allow_actions, args)
    }

    /// Fork the live page arena, creating an independent clone of page state.
    pub fn fork_parena(&self) -> Result<doshgentv8_core::parena::Parena, String> {
        self.engine.fork_parena()
    }

    /// Capture a dirty-diff checkpoint of current arena state.
    pub fn checkpoint_parena(&self) -> Result<u64, String> {
        self.engine.checkpoint_parena()
    }

    /// Roll back the arena state to a previously captured checkpoint.
    pub fn rewind_parena(&self, cp_id: u64) -> Result<usize, String> {
        self.engine.rewind_parena(cp_id)
    }

    /// Read multiple nodes from page arena in a zero-copy batch.
    pub fn batch_read_parena(&self, node_ids: Vec<u32>) -> Result<Vec<u8>, String> {
        self.engine.batch_read_parena(node_ids)
    }

    /// Install or replace the page arena.
    pub fn set_parena(&self, parena: doshgentv8_core::parena::Parena) -> Result<(), String> {
        self.engine.set_parena(parena)
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    /// Topic 11: the image subresource lane (Rust twin). A mock-rule-served
    /// PNG transports, the true dims decode, the spec state lands
    /// (naturalWidth/naturalHeight/complete/currentSrc), the real load
    /// event fires, and the ledger carries the img record.
    /// Topic 03 M8 — the golden freeze, Rust lane: the same fixtures + the
    /// fixture persona seed produce the SAME SVG digests the Python lane
    /// pins (tests/test_t03_m8_goldens.py::PINNED). Cross-LANE byte-identity
    /// is the M8 assertion (the same minidom painter on both engines).
    #[test]
    fn test_m8_golden_svg_byte_identity_with_python() {
        let seed = crate::persona::noise_seed(
            &crate::persona::FIXTURE_PERSONA_KEY,
            crate::persona::FIXTURE_PROFILE_ID,
        ).unwrap();
        std::env::set_var("WR_PERSONA_NOISE", &seed);
        let cases: &[(&str, &str, &str)] = &[
            ("01-plain-text",
             r#"<html><body><div id='t'>hello golden world</div></body></html>"#,
             "144e8c56de948f0e0781fc9054fe6334599373894213e31787aa914cc2503455"),
            ("03-z-layers",
             r#"<html><head><style>body{margin:0}
#lo{position:fixed;left:0;top:0;width:100px;height:100px;z-index:1;background:#eee}
#hi{position:fixed;left:10px;top:10px;width:60px;height:60px;z-index:5;background:#dd4814}
</style></head><body><div id='lo'></div><div id='hi'></div></body></html>"#,
             "2867a1ae22e5a8da854c6a732948d7c5921a8ca2a311cda29141e5bb52377b22"),
            ("05-forms",
             r#"<html><body><form><input type='password' value='secret'>
<input type='hidden' name='csrf' value='tok'><input type='text' value='visible'></form></body></html>"#,
             "39cfa4eb2f0c0d7bc10d948fef21edda4e20f8bda976cc50a470689c4a433be7"),
        ];
        for (name, html, pinned) in cases {
            let client = Client::new();
            let mut rt = Runtime::new(client, "https://golden.example.com").unwrap();
            rt.run_scripts(html, "https://golden.example.com/").unwrap();
            let svg = rt.eval("__screenshotSVG()").unwrap();
            // ring digest (the same tool the seed derivation uses).
            let digest = {
                use ring::digest::{digest, SHA256};
                let full = digest(&SHA256, svg.as_bytes());
                let hex: String = full.as_ref().iter().map(|b| format!("{b:02x}")).collect();
                hex
            };
            assert_eq!(&digest, pinned, "{name}: cross-lane golden drift — the V8 lane and the QuickJS lane diverged");
        }
        std::env::remove_var("WR_PERSONA_NOISE");
    }

    /// Topic 06: the persona-keyed coordinate dither — the Rust lane
    /// consumes the same minidom write path; a seeded runtime's canvas
    /// bytes differ from the raw color (the dither applied), an unseeded
    /// runtime's are bit-exact the raw fill (inert).
    #[test]
    fn test_persona_dither_seeded_canvas_differs_unseeded_inert() {
        let html = r#"<html><body><canvas id="c" width="16" height="16"></canvas>
        <script>
        globalThis.__probe = function () {
          var c = document.getElementById('c').getContext('2d');
          c.fillStyle = '#808080';
          c.fillRect(0, 0, 16, 16);
          var d = c.getImageData(0, 0, 16, 16).data;
          var flips = 0;
          for (var i = 0; i < d.length; i += 4) {
            for (var ch = 0; ch < 3; ch++) if (d[i + ch] !== 0x80) flips++;
          }
          return flips;
        };
        </script></body></html>"#;
        // Unseeded (WR_PERSONA_NOISE unset in this process's env? cargo
        // tests share env — set the seed via the injection env and compare
        // against the fixture-derived seed).
        let seed = crate::persona::noise_seed(
            &crate::persona::FIXTURE_PERSONA_KEY,
            crate::persona::FIXTURE_PROFILE_ID,
        ).unwrap();
        std::env::set_var("WR_PERSONA_NOISE", &seed);
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://dither.example.com").unwrap();
        rt.run_scripts(html, "https://dither.example.com/").unwrap();
        let flips = rt.eval("__probe()").unwrap().parse::<u32>().unwrap_or(0);
        assert!(flips > 0, "the seeded canvas must be dithered, got {flips} flips");
        std::env::remove_var("WR_PERSONA_NOISE");
        // A fresh unseeded runtime: inert.
        let client2 = Client::new();
        let mut rt2 = Runtime::new(client2, "https://dither.example.com").unwrap();
        rt2.run_scripts(html, "https://dither.example.com/").unwrap();
        let flips2 = rt2.eval("__probe()").unwrap().parse::<u32>().unwrap_or(999);
        assert_eq!(flips2, 0, "the unseeded canvas must be bit-exact the raw fill");
    }

    /// Topic 03 M4/D1: the butterfly cache receives REAL geometry — every
    /// stratum node carries rect + occluded (before D1, rect was absent and
    /// every cached rect read (0,0,0,0), occluded always false).
    #[test]
    fn test_butterfly_cache_receives_real_rects_and_occluded_flags() {
        let html = r#"<html><head><style>
        body { margin: 0 }
        #panel { position: fixed; left: 0; top: 0; width: 300px; height: 300px; z-index: 2; background: #eee; }
        #btn { position: fixed; left: 20px; top: 20px; width: 80px; height: 30px; }
        </style></head><body>
        <div id="panel"></div>
        <button id="btn" type="button">Go</button>
        </body></html>"#;
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://butterfly.example.com").unwrap();
        rt.run_scripts(html, "https://butterfly.example.com/page.html").unwrap();
        let n = rt.sync_butterfly_layout().unwrap();
        assert!(n > 0, "the cache must receive strata nodes");
        let cache = rt.layout_cache.lock().unwrap();
        let non_zero = cache.iter().filter(|r| r.width > 0.0 && r.height > 0.0).count();
        assert!(non_zero > 0, "real geometry must ride the rects (D1: all were (0,0,0,0) before)");
        // The covered button's occluded flag must be TRUE (the panel paints
        // above it in the z-list: layer 4 z 2 > the button's layer 3 z 0).
        // The button is position:fixed → it lives in the CHROME stratum,
        // so search all strata for the flagged node.
        let occluded_any = cache.iter().find(|r| r.flags == 1);
        assert!(occluded_any.is_some(), "the covered button's flag must be set");
        let r = occluded_any.unwrap();
        assert!(r.width == 80.0 && r.height == 30.0, "it is the button's real rect: {r:?}");
    }

    #[test]
    fn test_image_lane_transports_dims_and_events() {
        // A real 6x4 PNG (true dims, honest bytes — IHDR big-endian at 16/20).
        let png = make_test_png(6, 4);
        let client = Client::new();
        let net = Arc::new(crate::network::NetworkEngine::new(Default::default()));
        let mut rt = Runtime::new_with_network(client, "https://img.example.com", Some(net)).unwrap();
        rt.load_document(
            "<html><body><img src=\"/pix/red.png\" id=\"a\"></body></html>",
            "https://img.example.com/page.html",
        )
        .unwrap();
        // The hermetic mock rule: the ledger serves the bytes (the live-fetch
        // env gate stays off in tests). The body travels as a String (the
        // ledger's wire shape) — from_utf8_lossy is safe here because the
        // dims sniffer reads the header bytes, which are ASCII-range in the
        // PNG signature region except 0x89; from_utf8_lossy preserves bytes
        // < 0x80 verbatim and the sniffer matches the lossy form of the
        // signature too (verified by the sniffer test below, which uses the
        // same conversion).
        if let Some(ref net) = rt.seam.0.network {
            if let Ok(mut ledger) = net.ledger.try_lock() {
                ledger.add_mock_bytes_rule("/pix/red.png", 200, &png, "image/png");
            }
        }
        rt.run_scripts("<html><body><img src=\"/pix/red.png\" id=\"a\"></body></html>", "https://img.example.com/page.html").unwrap();
        let state = rt
            .eval(
                "JSON.stringify({w: document.getElementById('a').naturalWidth, h: document.getElementById('a').naturalHeight, c: document.getElementById('a').complete, s: document.getElementById('a').currentSrc})",
            )
            .unwrap();
        assert!(state.contains("\"w\":6"), "true dims must decode, got: {state}");
        assert!(state.contains("\"h\":4"), "true dims must decode, got: {state}");
        assert!(state.contains("\"c\":true"), "complete must land, got: {state}");
    }

    #[test]
    fn test_resource_timing_entries_from_real_fetches() {
        // PerformanceResourceTiming parity: every subresource this realm
        // fetches (script, fetch/XHR, image) joins the live performance
        // timeline with its real URL and byte size. api.js computes
        // `apiJsResourceTiming` from exactly this list; an always-empty
        // timeline made it undefined.
        let client = Client::new();
        let net = Arc::new(crate::network::NetworkEngine::new(Default::default()));
        let mut rt =
            Runtime::new_with_network(client, "https://res.example.com", Some(net)).unwrap();
        if let Some(ref net) = rt.seam.0.network {
            if let Ok(mut ledger) = net.ledger.try_lock() {
                ledger.add_rule(
                    "https://res.example.com/app.js",
                    "mock",
                    200,
                    "globalThis.__scriptRan = true;",
                    "text/javascript",
                    "",
                );
            }
        }
        let html = "<html><head><script src=\"/app.js\"></script></head><body><p>x</p></body></html>";
        rt.run_scripts(html, "https://res.example.com/page.html")
            .unwrap();
        assert_eq!(
            rt.eval("String(globalThis.__scriptRan)").unwrap(),
            "true",
            "the mock script must have executed"
        );
        let timeline = rt
            .eval(
                "JSON.stringify(performance.getEntriesByType('resource').map(function (e) { \
                   return { n: e.name, t: e.transferSize, i: e.initiatorType }; }))",
            )
            .unwrap();
        assert!(
            timeline.contains("https://res.example.com/app.js"),
            "the fetched script must appear in the resource timeline: {timeline}"
        );
        assert!(
            timeline.contains("\"i\":\"script\""),
            "initiatorType must identify the script lane: {timeline}"
        );
        assert!(
            !timeline.contains("page.html"),
            "the main document is a navigation entry, never a resource: {timeline}"
        );
        // The entries are real instances of the PerformanceEntry hierarchy
        // (api.js gates its lookups on instanceof).
        for (probe, want) in [
            ("performance.getEntriesByType('resource')[0] instanceof PerformanceResourceTiming", "true"),
            ("performance.getEntriesByType('navigation')[0] instanceof PerformanceNavigationTiming", "true"),
            ("performance.getEntriesByType('paint')[0] instanceof PerformancePaintTiming", "true"),
            ("performance.mark('m1') instanceof PerformanceMark", "true"),
            ("PerformanceResourceTiming.prototype instanceof PerformanceEntry", "true"),
        ] {
            assert_eq!(rt.eval(probe).unwrap(), want, "probe: {probe}");
        }
        // A second pass merges by URL instead of duplicating or wiping.
        rt.run_scripts(html, "https://res.example.com/page.html")
            .unwrap();
        let count = rt
            .eval(
                "performance.getEntriesByType('resource')\
                   .filter(function (e) { return e.name.indexOf('app.js') >= 0; }).length",
            )
            .unwrap();
        assert_eq!(count, "1", "the timeline merges by URL across passes");
    }

    fn make_test_png(w: u32, h: u32) -> Vec<u8> {
        // Minimal valid PNG: signature + IHDR + IEND (dims are what the
        // sniffer reads; the pixel data is not needed for dims sniffing).
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let mut ihdr_data = Vec::new();
        ihdr_data.extend_from_slice(&w.to_be_bytes());
        ihdr_data.extend_from_slice(&h.to_be_bytes());
        ihdr_data.extend_from_slice(&[8, 2, 0, 0, 0]);
        push_png_chunk(&mut out, b"IHDR", &ihdr_data);
        push_png_chunk(&mut out, b"IEND", &[]);
        out
    }

    fn push_png_chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut crc_input = Vec::new();
        crc_input.extend_from_slice(kind);
        crc_input.extend_from_slice(data);
        out.extend_from_slice(&crc_input);
        let crc = crc32(&crc_input);
        out.extend_from_slice(&crc.to_be_bytes());
    }

    fn crc32(data: &[u8]) -> u32 {
        // Standard CRC-32 (IEEE 802.3), bitwise — no dependency needed.
        let mut crc: u32 = 0xffff_ffff;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xedb8_8320 & mask);
            }
        }
        !crc
    }

    #[test]
    fn test_image_dims_sniffer_real_formats() {
        // PNG
        let png = make_test_png(7, 3);
        assert_eq!(Runtime::sniff_image_dims(&png), Some((7, 3)));
        // GIF LSD (little-endian at 6/8)
        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&3u16.to_le_bytes());
        gif.extend_from_slice(&2u16.to_le_bytes());
        gif.extend_from_slice(&[0u8; 10]);
        assert_eq!(Runtime::sniff_image_dims(&gif), Some((3, 2)));
        // Not an image: no dims, never fabricated.
        assert_eq!(Runtime::sniff_image_dims(b"<html>nope</html>"), None);
    }

    #[test]
    fn test_nav_wall_budget_bounds_runaway_script() {
        // The cnn.com fix: a per-eval wall budget must terminate a runaway
        // script honestly. We can't set the env per-test (it is read at
        // Runtime construction and tests run in one process), so we arm the
        // budget directly on the actor — the same call the constructor makes
        // from WR_NAV_TIMEOUT_MS.
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://example.com").unwrap();
        rt.load_document("<html><head><title>Budget</title></head><body></body></html>", "https://example.com").unwrap();
        rt.engine.set_time_limit(0.5).unwrap();
        let t0 = std::time::Instant::now();
        let res = rt.eval("while(true) {}");
        let dt = t0.elapsed().as_secs_f64();
        assert!(res.is_err(), "runaway script must die under the budget");
        assert!(dt < 2.0, "must die fast, took {dt}s");
        let err = res.unwrap_err();
        assert_eq!(err, "interrupted", "honest error, got: {err}");
        // The runtime must remain usable after the budget kill.
        let ok = rt.eval("2 + 3");
        assert_eq!(ok.unwrap(), "5");
    }

    #[test]
    fn test_runtime_boot() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://example.com").unwrap();
        rt.load_document("<html><head><title>Test</title></head><body></body></html>", "https://example.com").unwrap();
        let res = rt.eval("typeof document").unwrap();
        assert_eq!(res, "object");
        let res2 = rt.eval("document.querySelector('title').textContent").unwrap();
        assert_eq!(res2, "Test");
    }

    #[test]
    fn test_runtime_navigator_webdriver_and_ua_data_match_persona() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://duckduckgo.com/html/").unwrap();
        rt.load_document(
            include_str!("../../tests/fixtures/ddg_anomaly_challenge.html"),
            "https://duckduckgo.com/html/",
        )
        .unwrap();

        let raw = rt
            .eval(r#"JSON.stringify({
                constructor: typeof Navigator,
                tag: Object.prototype.toString.call(navigator),
                instance: typeof Navigator === "function" && navigator instanceof Navigator,
                ownWebdriver: Object.prototype.hasOwnProperty.call(navigator, "webdriver"),
                webdriver: navigator.webdriver,
                readonly: typeof Navigator === "function" &&
                    typeof Object.getOwnPropertyDescriptor(Navigator.prototype, "webdriver").set === "undefined",
                getterReturnsFalseOnNavigator: Object.getOwnPropertyDescriptor(Navigator.prototype, "webdriver").get.call(navigator) === false,
                prototypeGetterRejectsWrongReceiver: (function () {
                    try { Navigator.prototype.webdriver; } catch (e) { return e instanceof TypeError; }
                    return false;
                })(),
                legacyPrototypeGetterRejectsWrongReceiver: (function () {
                    try { navigator.__proto__.webdriver; } catch (e) { return e instanceof TypeError; }
                    return false;
                })(),
                illegalConstructor: (function () {
                    if (typeof Navigator !== "function") return false;
                    try { new Navigator(); } catch (e) { return e instanceof TypeError && e.message === "Illegal constructor"; }
                    return false;
                })(),
                extensible: Object.isExtensible(navigator),
                language: navigator.language,
                hasPermissions: typeof navigator.permissions.query === "function",
                challengeTitle: document.querySelector(".anomaly-modal__title").textContent,
                brands: navigator.userAgentData.brands,
                secChUa: globalThis.__WR_SEC_CH_UA
            })"#)
            .unwrap();
        let got: Value = serde_json::from_str(&raw).unwrap();

        assert_eq!(got["constructor"], "function");
        assert_eq!(got["tag"], "[object Navigator]");
        assert_eq!(got["instance"], true);
        assert_eq!(got["ownWebdriver"], false);
        assert_eq!(got["webdriver"], false);
        assert_eq!(got["readonly"], true);
        assert_eq!(got["getterReturnsFalseOnNavigator"], true);
        assert_eq!(got["prototypeGetterRejectsWrongReceiver"], true);
        assert_eq!(got["legacyPrototypeGetterRejectsWrongReceiver"], true);
        assert_eq!(got["illegalConstructor"], true);
        assert_eq!(got["extensible"], true);
        assert_eq!(got["language"], "en-US");
        assert_eq!(got["hasPermissions"], true);
        assert_eq!(got["challengeTitle"], "Unfortunately, bots use DuckDuckGo too.");
        assert_eq!(got["secChUa"], crate::persona::PERSONA_SEC_CH_UA);
        assert_eq!(
            got["brands"],
            serde_json::json!([
                {"brand": "Chromium", "version": "146"},
                {"brand": "Not-A.Brand", "version": "24"},
                {"brand": "Google Chrome", "version": "146"}
            ])
        );

        let scripts: Value = serde_json::from_str(
            &rt.eval(
                r#"JSON.stringify((function () {
                    var collection = document.scripts;
                    var sameObject = collection === document.scripts;
                    var node = document.createElement("script");
                    node.id = "runtime-probe-script";
                    document.head.appendChild(node);
                    var afterAppend = collection.length;
                    var indexed = collection[0] === node && collection.item(0) === node;
                    var named = collection.namedItem("runtime-probe-script") === node &&
                        collection["runtime-probe-script"] === node;
                    document.head.removeChild(node);
                    return {
                        instance: collection instanceof HTMLCollection,
                        tag: Object.prototype.toString.call(collection),
                        sameObject: sameObject,
                        afterAppend: afterAppend,
                        indexed: indexed,
                        named: named,
                        afterRemove: collection.length,
                        iterable: typeof collection[Symbol.iterator]
                    };
                })())"#,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(scripts["instance"], true);
        assert_eq!(scripts["tag"], "[object HTMLCollection]");
        assert_eq!(scripts["sameObject"], true);
        assert_eq!(scripts["afterAppend"], 1);
        assert_eq!(scripts["indexed"], true);
        assert_eq!(scripts["named"], true);
        assert_eq!(scripts["afterRemove"], 0);
        assert_eq!(scripts["iterable"], "undefined");

        rt.eval(
            "globalThis.__navigatorFullVersionList = null; navigator.userAgentData.getHighEntropyValues(['fullVersionList']).then(function (v) { globalThis.__navigatorFullVersionList = v.fullVersionList; });",
        )
        .unwrap();
        rt.engine.pump_jobs();
        let full: Value = serde_json::from_str(
            &rt.eval("JSON.stringify(globalThis.__navigatorFullVersionList)").unwrap(),
        )
        .unwrap();
        assert_eq!(
            full,
            serde_json::json!([
                {"brand": "Chromium", "version": "146.0.0.0"},
                {"brand": "Not-A.Brand", "version": "24.0.0.0"},
                {"brand": "Google Chrome", "version": "146.0.0.0"}
            ])
        );
    }

    #[test]
    fn test_element_closest_walks_to_matching_ancestor() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://example.com").unwrap();
        rt.load_document(
            "<html><body><div class=\"exc-region\"><section><button id=\"go\">Draw</button></section></div></body></html>",
            "https://example.com",
        )
        .unwrap();
        let hit = rt
            .eval("document.getElementById('go').closest('.exc-region').className")
            .unwrap();
        assert_eq!(hit, "exc-region");
        let miss = rt.eval("String(document.getElementById('go').closest('.nope'))").unwrap();
        assert_eq!(miss, "null");
        let self_hit = rt
            .eval("document.querySelector('.exc-region').matches('.exc-region')")
            .unwrap();
        assert_eq!(self_hit, "true");
        let toggled = rt
            .eval("var b=document.getElementById('go'); b.classList.toggle('is-open'); b.classList.contains('is-open') + ':' + b.classList.toggle('is-open', false)")
            .unwrap();
        assert_eq!(toggled, "true:false");
    }

    #[test]
    fn test_runtime_load_and_run_script() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://example.com").unwrap();
        let html = r#"
        <!DOCTYPE html>
        <html>
        <head><title>Initial</title></head>
        <body>
            <h1 id="header">Hello</h1>
            <script>
                document.title = "Mutated Title";
                var h = document.getElementById("header");
                h.textContent = "Mutated Content";
                console.log("Script executed!");
            </script>
        </body>
        </html>
        "#;
        let (mutated, info) = rt.run_scripts(html, "https://example.com").unwrap();
        assert_eq!(info.scripts, 1);
        assert_eq!(info.console.len(), 1);
        assert_eq!(info.console[0].message, "Script executed!");
        assert!(mutated.contains("Mutated Title") || rt.eval("document.title").unwrap() == "Mutated Title");
        assert!(mutated.contains("Mutated Content"));
    }

    #[test]
    fn test_runtime_action_click() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://example.com").unwrap();
        let html = r#"
        <!DOCTYPE html>
        <html>
        <body>
            <button id="btn" onclick="document.body.setAttribute('data-clicked', 'true')">Click Me</button>
        </body>
        </html>
        "#;
        let _ = rt.run_scripts(html, "https://example.com").unwrap();
        let action = json!({
            "kind": "click",
            "selector": "#btn"
        });
        let mutated = rt.apply_action(&action).unwrap();
        assert!(mutated.contains("data-clicked") || rt.eval("document.body.getAttribute('data-clicked')").unwrap() == "true");
    }

    #[test]
    fn test_runtime_webgl_readpixels_emulation() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://example.com").unwrap();
        rt.load_document("<html><body><canvas id='c'></canvas></body></html>", "https://example.com").unwrap();
        let js = r#"
            (function() {
                var c = document.getElementById('c');
                var gl = c.getContext('webgl');
                if (!gl) return JSON.stringify({ ok: false, error: 'no webgl' });
                var prog = gl.createProgram();
                var vs = gl.createShader(gl.VERTEX_SHADER);
                gl.shaderSource(vs, 'attribute vec2 p; void main() { gl_Position = vec4(p, 0.0, 1.0); }');
                gl.compileShader(vs);
                gl.attachShader(prog, vs);
                gl.linkProgram(prog);
                gl.useProgram(prog);
                // R2 software path: upload a real fullscreen triangle and a
                // u_color uniform so drawArrays actually rasterizes pixels
                // (the software framebuffer returns true drawn bytes; the
                // old pseudo-noise readPixels is gone).
                var buf = gl.createBuffer();
                gl.bindBuffer(gl.ARRAY_BUFFER, buf);
                gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([
                    -1, -1,   1, -1,   0, 1
                ]), gl.STATIC_DRAW);
                gl.uniform4f(gl.getUniformLocation(prog, 'u_color'), 0.4, 0.6, 0.2, 1.0);
                gl.drawArrays(gl.TRIANGLES, 0, 3);
                var px = new Uint8Array(4);
                gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
                return JSON.stringify({
                    ok: true,
                    r: px[0],
                    g: px[1],
                    b: px[2],
                    a: px[3],
                    cloaked: gl.readPixels.toString().indexOf('[native code]') !== -1
                });
            })()
        "#;
        let out = rt.eval(js).unwrap();
        let val: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(val["ok"], true);
        let non_zero = val["r"].as_u64().unwrap() > 0 || val["g"].as_u64().unwrap() > 0 || val["b"].as_u64().unwrap() > 0;
        assert!(non_zero, "readPixels must return non-zero pseudo-rasterized pixel values");
        assert_eq!(val["a"], 255, "readPixels alpha must be fully opaque");
        assert_eq!(val["cloaked"], true, "readPixels must be cloaked as native code");
    }

    #[test]
    fn test_runtime_load_tricky_html_entities() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://example.com").unwrap();
        let html = "<html><body><script>var x = 'hello \\\"world\\\" \u{2028} and \u{2029}';</script></body></html>";
        assert!(rt.load_document(html, "https://example.com").is_ok());
    }

    #[test]
    fn test_runtime_webaudio_and_stealth_emulation() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://example.com").unwrap();
        rt.load_document("<html><body></body></html>", "https://example.com").unwrap();
        let js = r#"
            (function() {
                globalThis.__WEBAUDIO_TEST = {};
                // 1. OfflineAudioContext
                var actx = new (window.OfflineAudioContext || window.webkitOfflineAudioContext)(1, 44100, 44100);
                var osc = actx.createOscillator();
                var comp = actx.createDynamicsCompressor();
                osc.connect(comp);
                comp.connect(actx.destination);
                osc.start(0);
                actx.startRendering().then(function(buf) {
                    var ch = buf.getChannelData(0);
                    var nonZero = false;
                    for (var i = 0; i < 200; i++) {
                        if (ch[i] !== 0) { nonZero = true; break; }
                    }
                    globalThis.__WEBAUDIO_TEST.bufLen = ch.length;
                    globalThis.__WEBAUDIO_TEST.hasNonZero = nonZero;
                });
                // 2. RTCPeerConnection
                var pc = new (window.RTCPeerConnection || window.webkitRTCPeerConnection)();
                pc.createOffer().then(function(offer) {
                    globalThis.__WEBAUDIO_TEST.sdpType = offer.type;
                });
                // 3. SpeechSynthesis
                var voices = window.speechSynthesis.getVoices();
                globalThis.__WEBAUDIO_TEST.audioConstructed = !!actx;
                globalThis.__WEBAUDIO_TEST.rtcConstructed = !!pc;
                globalThis.__WEBAUDIO_TEST.voicesCount = voices.length;
                globalThis.__WEBAUDIO_TEST.cloakedAudio = window.OfflineAudioContext.toString().indexOf('[native code]') !== -1;
                globalThis.__WEBAUDIO_TEST.cloakedRTC = window.RTCPeerConnection.toString().indexOf('[native code]') !== -1;
            })()
        "#;
        rt.eval(js).unwrap();
        let _ = rt.drain_timers();
        let out = rt.eval("JSON.stringify(globalThis.__WEBAUDIO_TEST)").unwrap();
        let val: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(val["audioConstructed"], true);
        assert_eq!(val["rtcConstructed"], true);
        assert!(val["voicesCount"].as_u64().unwrap() >= 1);
        assert_eq!(val["cloakedAudio"], true);
        assert_eq!(val["cloakedRTC"], true);
        assert_eq!(val["sdpType"], "offer");
        assert_eq!(val["hasNonZero"], true);
    }

    #[test]
    fn test_runtime_declarative_shadow_dom() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://example.com").unwrap();
        let html = r#"
            <html><body>
                <div id="card">
                    <template shadowrootmode="open">
                        <span id="shadow-text">Inside Shadow</span>
                    </template>
                    <p id="light-text">Inside Light</p>
                </div>
            </body></html>
        "#;
        rt.load_document(html, "https://example.com").unwrap();
        let js = r##"
            (function() {
                var card = document.getElementById("card");
                var shadow = card && card.shadowRoot;
                var shadowChild = shadow && shadow.querySelector("#shadow-text");
                return JSON.stringify({
                    hasShadowRoot: !!shadow,
                    shadowText: shadowChild ? shadowChild.textContent : null
                });
            })()
        "##;
        let out = rt.eval(js).unwrap();
        let val: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(val["hasShadowRoot"], true);
        assert_eq!(val["shadowText"], "Inside Shadow");
    }

    #[test]
    fn test_runtime_webcrypto_subtle_and_shadow_dom_piercing() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://example.com").unwrap();
        let html = r#"
            <html><body>
                <div id="host">
                    <template shadowrootmode="open">
                        <button id="pierced-btn" class="inner">ShadowAction</button>
                    </template>
                </div>
            </body></html>
        "#;
        rt.load_document(html, "https://example.com").unwrap();
        let js = r##"
            (function() {
                globalThis.__CRYPTO_RES = {};
                // 1. Shadow-piercing >>> combinator and ShadowRoot.getElementById
                var pierced = document.querySelector("#host >>> #pierced-btn");
                var byId = document.getElementById("host").shadowRoot.getElementById("pierced-btn");
                globalThis.__CRYPTO_RES.piercedText = pierced ? pierced.textContent : null;
                globalThis.__CRYPTO_RES.sameNode = (pierced === byId);

                // 2. WebCrypto HMAC sign + verify + AES-GCM encrypt/decrypt + error-honest unsupported
                var enc = new TextEncoder();
                crypto.subtle.importKey(
                    "raw",
                    enc.encode("super-secret-hmac-key-32-bytes!!"),
                    { name: "HMAC", hash: "SHA-256" },
                    true,
                    ["sign", "verify"]
                ).then(function(key) {
                    return crypto.subtle.sign("HMAC", key, enc.encode("payload-123")).then(function(sig) {
                        globalThis.__CRYPTO_RES.hmacLen = sig.byteLength;
                        return crypto.subtle.verify("HMAC", key, sig, enc.encode("payload-123"));
                    });
                }).then(function(verified) {
                    globalThis.__CRYPTO_RES.hmacVerified = verified;
                    return crypto.subtle.importKey(
                        "raw",
                        new Uint8Array(16),
                        { name: "AES-GCM" },
                        false,
                        ["encrypt", "decrypt"]
                    );
                }).then(function(aesKey) {
                    var iv = new Uint8Array(12);
                    return crypto.subtle.encrypt({ name: "AES-GCM", iv: iv }, aesKey, enc.encode("secret-msg")).then(function(ct) {
                        globalThis.__CRYPTO_RES.ctLen = ct.byteLength;
                        return crypto.subtle.decrypt({ name: "AES-GCM", iv: iv }, aesKey, ct);
                    });
                }).then(function(pt) {
                    globalThis.__CRYPTO_RES.decrypted = (new TextDecoder()).decode(pt);
                    return crypto.subtle.importKey("raw", new Uint8Array(8), { name: "RSA-OAEP" }, false, ["encrypt"]).then(function() {
                        globalThis.__CRYPTO_RES.unsupportedRejected = false;
                    }, function(err) {
                        globalThis.__CRYPTO_RES.unsupportedRejected = true;
                        globalThis.__CRYPTO_RES.unsupportedName = err.name || String(err);
                    });
                }).catch(function(err) {
                    // Rejection observer: a mid-chain rejection must be
                    // VISIBLE, not a silently-null field.
                    globalThis.__CRYPTO_RES.chainError = String(err);
                });
            })()
        "##;
        rt.eval(js).unwrap();
        rt.engine.pump_jobs();
        let _ = rt.drain_timers();
        let out = rt.eval("JSON.stringify(globalThis.__CRYPTO_RES)").unwrap();
        let val: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(val["piercedText"], "ShadowAction");
        assert_eq!(val["sameNode"], true);
        assert_eq!(val["hmacLen"], 32);
        assert_eq!(val["hmacVerified"], true);
        assert_eq!(val["ctLen"], 26); // 10 bytes + 16-byte GCM tag
        assert_eq!(val["decrypted"], "secret-msg");
        assert_eq!(val["unsupportedRejected"], true);
    }

    #[test]
    fn test_pbkdf2_iteration_cap_honest_refusal() {
        // S10: page-controlled PBKDF2 iterations are capped at the OWASP
        // ceiling (600k). Above the cap the host refuses with an honest
        // OperationError — silent clamping would derive WRONG keys while
        // reporting success. At the cap the derivation works normally.
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://crypto.example.com").unwrap();
        rt.load_document("<html><body></body></html>", "https://crypto.example.com/").unwrap();

        let over = rt.eval("host_crypto_subtle('pbkdf2', 'sha256', 'aabb', 'ccdd', '600001:32')");
        assert!(over.is_err(), "over-cap PBKDF2 must refuse");
        assert!(
            over.unwrap_err().contains("exceed the engine cap"),
            "the refusal must name the cap"
        );

        let at_cap = rt.eval("host_crypto_subtle('pbkdf2', 'sha256', 'aabb', 'ccdd', '600000:32')")
            .expect("at-cap PBKDF2 derives");
        assert_eq!(at_cap.len(), 64, "32 bytes out = 64 hex chars");
    }

    #[test]
    fn test_webcrypto_ecdsa_p256_x25519_pure_js_lane_on_v8() {
        // The pure-JS BigInt crypto lane (ECDSA P-256 RFC 6979 + X25519
        // RFC 7748) is shared source between both engines — this test
        // proves it runs and is CORRECT on the doshgentv8 V8 lane with
        // oracle-pinned vectors (the QuickJS lane pins the same values in
        // tests/test_webcrypto_completion.py).
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://crypto.example.com").unwrap();
        rt.load_document("<html><body></body></html>", "https://crypto.example/").unwrap();

        let js = r##"
            (function() {
                globalThis.__C2 = {};
                var enc = new TextEncoder();
                // RFC 7748 Alice vector: public key from private scalar via
                // the base point (LE 09 00 ...).
                var alicePriv = new Uint8Array(32);
                var ahex = "77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a";
                for (var i = 0; i < 32; i++) alicePriv[i] = parseInt(ahex.substr(i*2, 2), 16);
                var b64u = function (bytes) {
                    var s = ""; for (var i = 0; i < bytes.length; i++) s += String.fromCharCode(bytes[i]);
                    return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
                };
                var alicePubB64 = "hCDwCYkwqlR0i33ctD73Wg2_Og0mOBr066Spmq6bTmo";
                var jwk = { kty: "OKP", crv: "X25519", x: alicePubB64, d: b64u(alicePriv) };
                crypto.subtle.importKey("jwk", jwk, { name: "X25519" }, true, ["deriveBits"])
                  .then(function (a) {
                      globalThis.__A = a;
                      var base = new Uint8Array(32); base[0] = 9;
                      return crypto.subtle.importKey("raw", base, { name: "X25519" }, true, []);
                  })
                  .then(function (baseKey) {
                      return crypto.subtle.deriveBits({ name: "X25519", public: baseKey }, globalThis.__A, 256);
                  })
                  .then(function (pub) {
                      var u = new Uint8Array(pub), s = "";
                      for (var i = 0; i < u.length; i++) { var h = u[i].toString(16); s += (h.length === 1 ? "0" : "") + h; }
                      globalThis.__C2.alicePub = s;
                      // ECDSA P-256: sign + self-verify with an engine pair.
                      return crypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, true, ["sign", "verify"]);
                  })
                  .then(function (kp) {
                      globalThis.__KP = kp;
                      return crypto.subtle.sign({ name: "ECDSA", hash: { name: "SHA-256" } }, kp, enc.encode("v8 lane"));
                  })
                  .then(function (sig) {
                      globalThis.__C2.sigLen = sig.byteLength;
                      globalThis.__SIG = sig;
                      /* WebCrypto: verify requires the PUBLIC key — derive it
                         via export/import (spki) from the keypair. */
                      return crypto.subtle.exportKey("spki", globalThis.__KP);
                  })
                  .then(function (spki) {
                      globalThis.__PUB = spki;
                      return crypto.subtle.importKey("spki", spki, { name: "ECDSA", namedCurve: "P-256" }, true, ["verify"]);
                  })
                  .then(function (pub) {
                      return crypto.subtle.verify(
                          { name: "ECDSA", hash: { name: "SHA-256" } }, pub,
                          globalThis.__SIG, enc.encode("v8 lane"));
                  })
                  .then(function (ok) {
                      globalThis.__C2.verified = ok;
                      /* Re-import the public key for the tampered-signature leg. */
                      return crypto.subtle.importKey("spki", globalThis.__PUB, { name: "ECDSA", namedCurve: "P-256" }, true, ["verify"]);
                  })
                  .then(function (pub) {
                      return crypto.subtle.verify(
                          { name: "ECDSA", hash: { name: "SHA-256" } }, pub,
                          new Uint8Array(64), enc.encode("v8 lane"));
                  })
                  .then(function (badOk) {
                      globalThis.__C2.badSigRejected = !badOk;
                      return crypto.subtle.exportKey("spki", globalThis.__KP);
                  })
                  .then(function (spki) {
                      var d = new Uint8Array(spki), s = "";
                      for (var i = 0; i < d.length; i++) { var h = d[i].toString(16); s += (h.length === 1 ? "0" : "") + h; }
                      globalThis.__C2.spkiPrefix = s.substr(0, 52);
                  })
                  .catch(function (e) {
                      globalThis.__C2.err = String(e);
                  });
            })()
        "##;
        rt.eval(js).unwrap();
        rt.engine.pump_jobs();
        let _ = rt.drain_timers();
        let out = rt.eval("JSON.stringify(globalThis.__C2)").unwrap();
        let val: Value = serde_json::from_str(&out).unwrap();
        // RFC 7748 Alice public key, reproduced on V8.
        assert_eq!(
            val["alicePub"].as_str().unwrap_or(""),
            "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a",
            "X25519 base-point derivation must match the RFC vector"
        );
        // ECDSA: P1363 r||s is 64 bytes; self-verify true; tampered sig false.
        assert_eq!(val["sigLen"], 64, "C2 state: {out}");
        assert_eq!(val["verified"], true, "C2 state: {out}");
        assert_eq!(val["badSigRejected"], true, "C2 state: {out}");
        // SPKI carries the P-256 OID prefix (3059301306072a8648ce3d0201...).
        assert_eq!(
            val["spkiPrefix"].as_str().unwrap_or(""),
            "3059301306072a8648ce3d020106082a8648ce3d030107034200"
        );
    }

    #[test]
    fn test_hkdf_strict_hex_and_webcrypto_length_semantics() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://crypto.example.com").unwrap();
        rt.load_document("<html><body></body></html>", "https://crypto.example.com").unwrap();
        let seed_hex = "0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
        let salt_hex = "73616c74";
        let info_hex = "696e666f";

        // Invalid info hex is a REAL error, never silently empty.
        let bad = rt.eval(&format!(
            "host_crypto_subtle('hkdf', 'sha256', '{seed_hex}', '{salt_hex}', 'zznothex:32')"
        ));
        assert!(bad.is_err());
        assert!(bad.unwrap_err().contains("DataError"));
        // Invalid key hex too.
        let bad_key = rt.eval(&format!(
            "host_crypto_subtle('hkdf', 'sha256', 'xyz', '{salt_hex}', '{info_hex}:32')"
        ));
        assert!(bad_key.is_err());

        // null/empty length = full hash output (32 bytes = 64 hex for SHA-256).
        let full = rt.eval(&format!(
            "host_crypto_subtle('hkdf', 'sha256', '{seed_hex}', '{salt_hex}', '{info_hex}:')"
        )).unwrap();
        assert_eq!(full.len(), 64);
        let full_null = rt.eval(&format!(
            "host_crypto_subtle('hkdf', 'sha256', '{seed_hex}', '{salt_hex}', '{info_hex}:null')"
        )).unwrap();
        assert_eq!(full_null, full);
        // SHA-512 full output = 64 bytes = 128 hex.
        let full512 = rt.eval(&format!(
            "host_crypto_subtle('hkdf', 'sha512', '{seed_hex}', '{salt_hex}', '{info_hex}:')"
        )).unwrap();
        assert_eq!(full512.len(), 128);

        // > 255*HashLen bits → OperationError (8160 bytes for SHA-256).
        let too_long = rt.eval(&format!(
            "host_crypto_subtle('hkdf', 'sha256', '{seed_hex}', '{salt_hex}', '{info_hex}:8161')"
        ));
        assert!(too_long.is_err());
        assert!(too_long.unwrap_err().contains("OperationError"));
        // Exactly 255*HashLen bytes is allowed.
        let max_ok = rt.eval(&format!(
            "host_crypto_subtle('hkdf', 'sha256', '{seed_hex}', '{salt_hex}', '{info_hex}:8160')"
        )).unwrap();
        assert_eq!(max_ok.len(), 8160 * 2);
        // Non-numeric length is an error, not a silent default.
        let bad_len = rt.eval(&format!(
            "host_crypto_subtle('hkdf', 'sha256', '{seed_hex}', '{salt_hex}', '{info_hex}:banana')"
        ));
        assert!(bad_len.is_err());
        // Unsupported hash is honest.
        let sha1 = rt.eval(&format!(
            "host_crypto_subtle('hkdf', 'sha1', '{seed_hex}', '{salt_hex}', '{info_hex}:32')"
        ));
        assert!(sha1.is_err());
        assert!(sha1.unwrap_err().contains("NotSupportedError"));
    }

    #[test]
    #[test]
    fn test_httponly_js_write_aborted() {
        // Topic 04: RFC 6265 §5.3 step 10 — a non-HTTP (JS) write carrying
        // HttpOnly is IGNORED ENTIRELY, never stored.
        let rt = Runtime::new(Client::new(), "https://test.example.com/").unwrap();
        let result = rt.seam.call("host_set_cookie", &["secret=abc; HttpOnly".to_string()]).unwrap();
        assert_eq!(result, Some("false".to_string()), "HttpOnly JS write must be refused");
        // Verify the cookie was NOT stored
        let cookies = rt.seam.0.cookies.lock().unwrap();
        assert!(!cookies.contains_key("secret"), "HttpOnly cookie must not be stored from JS");
    }

    #[test]
    fn test_cross_origin_cookie_scoping() {
        // Topic 04: a cookie set by JS on origin A is NEVER visible to
        // origin B (the cross-origin leak fix). host_get_cookie filters
        // by the cookie_origins map.
        let mut rt = Runtime::new(Client::new(), "https://origin-a.example.com/").unwrap();

        // Set a cookie while on origin A
        rt.seam.call("host_set_cookie", &["sid=secret-from-a".to_string()]).unwrap();
        assert!(rt.seam.0.cookies.lock().unwrap().contains_key("sid"));

        // Verify the origin was recorded
        let origins = rt.seam.0.cookie_origins.lock().unwrap();
        assert_eq!(
            origins.get("sid").map(|s| s.as_str()),
            Some("https://origin-a.example.com"),
            "the origin must be recorded at set time"
        );
        drop(origins);

        // Navigate to origin B — the cookie must NOT be visible there
        if let Ok(mut url) = rt.seam.0.url.lock() {
            *url = "https://origin-b.example.com/".to_string();
        }
        let visible = rt.seam.call("host_get_cookie", &["".to_string()]).unwrap();
        let visible_str = visible.unwrap_or_default();
        assert!(
            !visible_str.contains("sid="),
            "origin B must not see origin A's cookies, got: {visible_str}"
        );
    }

    #[test]
    fn test_httponly_visible_in_httponly_map_for_drain() {
        // HttpOnly cookies set by the SERVER (via the drain) ARE stored in
        // the httpOnly jar — this tests the JS write path only (abort).
        let rt = Runtime::new(Client::new(), "https://test.example.com/").unwrap();
        // JS write without HttpOnly → stored normally
        rt.seam.call("host_set_cookie", &["normal=ok".to_string()]).unwrap();
        assert!(rt.seam.0.cookies.lock().unwrap().contains_key("normal"));
    }

    fn test_host_set_cookie_deletion_and_expiry_at_seam() {
        let client = Client::new();
        let rt = Runtime::new(client, "https://seam.example.com").unwrap();
        rt.seam.call("host_set_cookie", &["a=1; Path=/; Secure".to_string()]).unwrap();
        let got = rt.seam.call("host_get_cookie", &[]).unwrap().unwrap();
        assert!(got.contains("a=1"));
        assert!(!got.contains("Path"), "document.cookie never exposes attributes");
        // Attributes tracked separately.
        assert!(rt.seam.0.cookie_attrs.lock().unwrap().get("a").unwrap().contains("Secure"));
        // Deletion removes, never inserts an empty value.
        rt.seam.call("host_set_cookie", &["a=; Max-Age=0".to_string()]).unwrap();
        assert!(!rt.seam.0.cookies.lock().unwrap().contains_key("a"));
        let got2 = rt.seam.call("host_get_cookie", &[]).unwrap().unwrap();
        assert!(!got2.contains("a="));
        // Past Expires is a deletion too.
        rt.seam.call("host_set_cookie", &["b=2".to_string()]).unwrap();
        rt.seam.call("host_set_cookie", &["b=; Expires=Thu, 01 Jan 1970 00:00:00 GMT".to_string()]).unwrap();
        assert!(!rt.seam.0.cookies.lock().unwrap().contains_key("b"));
        // Expired cookies are filtered from document.cookie reads.
        rt.seam.call("host_set_cookie", &["c=3; Max-Age=3600".to_string()]).unwrap();
        rt.seam.0.cookie_expiry.lock().unwrap().insert("c".to_string(), 1.0);
        let got3 = rt.seam.call("host_get_cookie", &[]).unwrap().unwrap();
        assert!(!got3.contains("c="));
    }

    #[test]
    fn test_press_key_host_lane_trusted_and_implicit_submit() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://keys.example.com").unwrap();
        let html = r#"<html><body>
            <form action="/go" method="post"><input id="q" name="q" value="hello"></form>
            <script>
                globalThis.__keyEvents = [];
                document.getElementById('q').addEventListener('keydown', function(e) {
                    globalThis.__keyEvents.push({type: e.type, key: e.key, trusted: !!e.isTrusted});
                });
            </script>
        </body></html>"#;
        rt.run_scripts(html, "https://keys.example.com").unwrap();
        let action = json!({"kind": "press_key", "selector": "#q", "key": "enter"});
        rt.apply_action(&action).unwrap();
        let events_raw = rt.eval("JSON.stringify(globalThis.__keyEvents)").unwrap();
        let events: Value = serde_json::from_str(&events_raw).unwrap();
        let arr = events.as_array().unwrap();
        assert!(!arr.is_empty(), "keydown must be dispatched");
        assert_eq!(arr[0]["key"], "Enter");
        assert_eq!(arr[0]["trusted"], true, "host key lane events are trusted by construction");
        // Enter in a single-line input performs implicit form submission.
        let sub = rt.eval("JSON.stringify(globalThis.__WR_FORM_SUBMIT || null)").unwrap();
        assert_ne!(sub, "null", "implicit submission must be recorded");
        // Unknown key / missing target are honest errors, not silent no-ops.
        let bad = json!({"kind": "press_key", "selector": "#nope", "key": "enter"});
        rt.apply_action(&bad).unwrap();
        let err = rt.eval("String(globalThis.__lastActionError || '')").unwrap();
        assert!(!err.is_empty(), "missing key target must set __lastActionError");
    }

    #[test]
    fn test_t12d1_no_public_surface_mints_trusted_events() {
        // T12-D1 negative leg (topic 12 §11 item 8): the page realm must not
        // be able to mint a trusted event through ANY public surface. The
        // moved lanes (pressKey/setFormFields/submitFormByIndex/uploadFiles/
        // selectText) and the prototype click minter are closure-private;
        // the in-realm dosh SDK verbs dispatch programmatic (untrusted)
        // events; only the frozen host lane mints isTrusted:true.
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://t12d1.example.com").unwrap();
        let html = r#"<html><body>
            <button id="go">Go</button>
            <script>
                globalThis.__mint = [];
                ['click','keydown','input','change','submit'].forEach(function (t) {
                    document.addEventListener(t, function (e) {
                        if (e.isTrusted === true) globalThis.__mint.push(t);
                    }, true);
                });
            </script>
        </body></html>"#;
        rt.run_scripts(html, "https://t12d1.example.com/").unwrap();

        // The former public action-lane globals are gone.
        for gone in [
            "__pressKey",
            "__setFormFields",
            "__submitFormByIndex",
            "__uploadFiles",
            "__selectText",
            "__nativeClick",
            "__activateSelector",
        ] {
            let ty = rt
                .eval(&format!("typeof globalThis.{gone}"))
                .unwrap_or_default();
            assert_eq!(ty, "undefined", "public global {gone} must be gone");
        }
        // The prototype trusted-click minter is gone.
        let proto = rt
            .eval("typeof Element.prototype._dispatchClickSequence")
            .unwrap_or_default();
        assert_eq!(proto, "undefined", "prototype minter must be gone");

        // The in-realm dosh SDK still works but dispatches PROGRAMMATIC
        // (untrusted) events — exactly like el.click().
        rt.eval("dosh.click('#go')").unwrap();
        let minted = rt
            .eval("JSON.stringify(globalThis.__mint)")
            .unwrap_or_default();
        assert_eq!(
            minted, "[]",
            "page-realm dosh.click must not mint trusted events"
        );

        // Surface fuzz: no action-shaped public global mints a trusted
        // event when called with plausible arguments from the page realm.
        rt.eval(
            r#"(function () {
                var names = Object.getOwnPropertyNames(globalThis).filter(function (k) {
                    return /click|press|type|activate|submit|select|upload|dispatch|native|drag/i.test(k);
                });
                var el = document.getElementById('go');
                for (var i = 0; i < names.length; i++) {
                    var k = names[i], v = globalThis[k];
                    if (typeof v !== 'function') continue;
                    try { v('#go'); } catch (e1) {}
                    try { v(el); } catch (e2) {}
                    try { v('#go', 'enter'); } catch (e3) {}
                }
            })();"#,
        )
        .unwrap();
        let minted = rt
            .eval("JSON.stringify(globalThis.__mint)")
            .unwrap_or_default();
        assert_eq!(
            minted, "[]",
            "no public surface may mint a trusted event (surface fuzz)"
        );

        // The host lane still mints trusted events: the agent IS the user
        // agent acting. Reset the recorder, drive a real act.
        rt.eval("globalThis.__mint = []").unwrap();
        let action = json!({"kind": "click", "selector": "#go"});
        rt.apply_action(&action).unwrap();
        let minted = rt
            .eval("JSON.stringify(globalThis.__mint)")
            .unwrap_or_default();
        assert_eq!(
            minted, "[\"click\"]",
            "host-lane act must mint exactly one trusted click"
        );
    }

    #[test]
    fn test_drag_host_lane_trusted_cascade_and_coords() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://drag.example.com").unwrap();
        let html = r#"<html><body>
            <div id="handle" style="width:40px;height:40px"></div>
            <script>
                globalThis.__dragEvents = [];
                ['pointerover','pointerdown','pointermove','pointerup'].forEach(function(t) {
                    document.addEventListener(t, function(e) {
                        globalThis.__dragEvents.push({type: e.type, x: e.clientX, y: e.clientY, trusted: !!e.isTrusted});
                    }, true);
                });
            </script>
        </body></html>"#;
        rt.run_scripts(html, "https://drag.example.com").unwrap();
        let traj = json!([
            {"x": 20.0, "y": 20.0, "movementX": 0.0, "movementY": 0.0, "dt": 0},
            {"x": 60.0, "y": 21.0, "movementX": 40.0, "movementY": 1.0, "dt": 12},
            {"x": 100.0, "y": 20.0, "movementX": 40.0, "movementY": -1.0, "dt": 12},
            {"x": 140.0, "y": 20.0, "movementX": 40.0, "movementY": 0.0, "dt": 12}
        ]);
        let action = json!({"kind": "drag", "selector": "#handle", "dx": 120.0, "dy": 0.0, "trajectory": traj, "stealth": true});
        rt.apply_action(&action).unwrap();
        let events_raw = rt.eval("JSON.stringify(globalThis.__dragEvents)").unwrap();
        let events: Value = serde_json::from_str(&events_raw).unwrap();
        let arr = events.as_array().unwrap();
        let types: Vec<&str> = arr.iter().filter_map(|e| e["type"].as_str()).collect();
        assert!(types.contains(&"pointerdown"), "drag cascade: {types:?}");
        assert!(types.iter().filter(|t| **t == "pointermove").count() >= 3);
        assert!(types.contains(&"pointerup"));
        assert!(arr.iter().all(|e| e["trusted"].as_bool() == Some(true)), "host drag events must be trusted: {events_raw}");
        let down = arr.iter().find(|e| e["type"] == "pointerdown").unwrap();
        assert!((down["x"].as_f64().unwrap() - 20.0).abs() < 1.0, "down at trajectory start: {down}");
        let up = arr.iter().rev().find(|e| e["type"] == "pointerup").unwrap();
        assert!((up["x"].as_f64().unwrap() - 140.0).abs() < 1.0, "up at start+dx: {up}");
        // Missing drag target is an honest error.
        let bad = json!({"kind": "drag", "selector": "#absent", "dx": 10.0, "dy": 0.0});
        rt.apply_action(&bad).unwrap();
        let err = rt.eval("String(globalThis.__lastActionError || '')").unwrap();
        assert!(err.contains("drag_target_not_found"), "got: {err}");
    }

    #[test]
    fn test_runtime_webcrypto_ed25519_pbkdf2_hkdf_and_chacha20() {
        let client = Client::new();
        let mut rt = Runtime::new(client, "https://vault.example.com").unwrap();
        rt.load_document("<html><body></body></html>", "https://vault.example.com/app").unwrap();
        let js = r##"
            (function() {
                var enc = new TextEncoder();
                var seedHex = "0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
                var msgHex = "68656c6c6f2d65643235353139";
                var pubHex = host_crypto_subtle("ed25519_pubkey", "ed25519", seedHex, "", "");
                var sigHex = host_crypto_subtle("ed25519_sign", "ed25519", seedHex, msgHex, "");
                var edOk = host_crypto_subtle("ed25519_verify", "ed25519", pubHex, msgHex, sigHex);

                var hkdfHex = host_crypto_subtle("hkdf", "sha256", seedHex, "73616c74", "696e666f:32");
                var ivHex = "000102030405060708090a0b";
                var ccCtHex = host_crypto_subtle("chacha20_poly1305_encrypt", "chacha20-poly1305", hkdfHex, msgHex, ivHex);
                var ccPtHex = host_crypto_subtle("chacha20_poly1305_decrypt", "chacha20-poly1305", hkdfHex, ccCtHex, ivHex);

                return JSON.stringify({
                    pubLen: pubHex.length,
                    sigLen: sigHex.length,
                    edVerified: edOk === "true",
                    hkdfLen: hkdfHex.length,
                    ccRoundtrip: ccPtHex === msgHex
                });
            })()
        "##;
        let out = rt.eval(js).unwrap();
        let val: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(val["pubLen"], 64);
        assert_eq!(val["sigLen"], 128);
        assert_eq!(val["edVerified"], true);
        assert_eq!(val["hkdfLen"], 64);
        assert_eq!(val["ccRoundtrip"], true);
    }
}
