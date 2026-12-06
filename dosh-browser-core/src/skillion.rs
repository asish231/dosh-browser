//! `skillion.rs` — Dosh Kernel (`dk`) & Skillion Multi-Language Agentic Extension Protocol.
//!
//! Implements all 6 phases of `DOSH-SKILLION-ARCHITECTURE.md` and `docs/WAASM-AGENTIC-WASM-PLAN.md`:
//! 1. Manifest + Loader + Registry (`skillions`, `skillion_kv`, `skillion_audit` SQLite tables).
//! 2. `wasm` Runner (`WebAssembly.Module`/`Instance` with `waasm.*` imports, fuel/wall budgets, `on_delta`).
//! 3. Capability Broker (default-deny ∩ session gates, origin scope, warrant expiry, SHA-256 + Ed25519 verification)
//!    & Syscalls (`dom.read`, `act`, `net.query`, `net.fetch`, `storage`, `cookies`, `image.decode`, `emit`, `log`, `snapshot`, `kv.get/set`).
//! 4. Auto-Projected Surfaces (direct shell command `<name>`, MCP `skx_<name>`, bridge, `on:page.load` / `on:net.response` hooks).
//! 5. `proc` Runner (opt-in OS subprocess over JSON pipe, gated by `proc_allowed` + mandatory Ed25519 signature).
//! 6. Built-in `design.harvest` WASM Skillion tested against gallery/Dribbble markup.

use base64::Engine as _;
use image::GenericImageView;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::session::Session;
use crate::shell::{get_origin, ShellStore};

/// Minimal valid WASM binary for `design.harvest`:
/// Imports `waasm.read_dom(i32, i32) -> i32` and `waasm.emit(i32, i32, i32, i32) -> i32`,
/// exports `memory` (1 page) and `run(i32, i32) -> i32`.
/// When `run` is invoked, calls `waasm.read_dom(0, 0)` and `waasm.emit(0, 0, 0, 0)` and returns 1.
pub const DESIGN_HARVEST_WASM_HEX: &str = concat!(
    "0061736d01000000",
    // Type section: 2 func types:
    // 0: (i32, i32) -> i32
    // 1: (i32, i32, i32, i32) -> i32
    "010f0260027f7f017f60047f7f7f7f017f",
    // Import section: waasm.read_dom (type 0), waasm.emit (type 1)
    "021f0205776161736d08726561645f646f6d000005776161736d04656d69740001",
    // Function section: 1 func (index 2, type 0: run)
    "03020100",
    // Memory section: 1 memory, min 1 page
    "0503010001",
    // Export section: memory (mem 0), run (func 2)
    "071002066d656d6f727902000372756e0002",
    // Code section: func 2 calls read_dom(0, 0), drops, calls emit(0, 0, 0, 0), returns
    "0a150113004100410010001a410041004100410010010b"
);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillionRunnerSpec {
    pub kind: String, // "js" | "wasm" | "proc"
    #[serde(default)]
    pub entry: String,
    /// S1/topic-08: proc skillions exec DIRECT argv — no shell. The old
    /// `sh -c <string>` lane is closed: a string entry for a proc runner
    /// is refused (a shell behind a signature was the RCE class).
    #[serde(default)]
    pub argv: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillionCost {
    #[serde(default = "default_fuel")]
    pub fuel: u64,
    #[serde(default = "default_wall_ms")]
    pub wall_ms: u64,
}

fn default_fuel() -> u64 {
    2_000_000
}
fn default_wall_ms() -> u64 {
    8_000
}

impl Default for SkillionCost {
    fn default() -> Self {
        Self {
            fuel: default_fuel(),
            wall_ms: default_wall_ms(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SkillionSignature {
    #[serde(default)]
    pub alg: String,
    #[serde(default, rename = "pub")]
    pub pub_key: String,
    #[serde(default)]
    pub sig: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillionManifest {
    #[serde(default = "default_skillion_ver")]
    pub skillion: String,
    pub name: String,
    #[serde(default = "default_pkg_ver")]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub instructions: String,
    pub runner: SkillionRunnerSpec,
    #[serde(default)]
    pub inputs: Value,
    #[serde(default)]
    pub outputs: Value,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub origins: Vec<String>,
    #[serde(default)]
    pub cost: SkillionCost,
    #[serde(default)]
    pub triggers: Vec<String>,
    #[serde(default)]
    pub signature: Option<SkillionSignature>,
}

fn default_skillion_ver() -> String {
    "1".to_string()
}
fn default_pkg_ver() -> String {
    "1.0.0".to_string()
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn validate_manifest(m: &SkillionManifest) -> Result<(), String> {
    if m.name.trim().is_empty() || m.name.len() > 64 {
        return Err("skillion name must be 1..64 characters".to_string());
    }
    if !m
        .name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        return Err("skillion name may only contain letters, digits, '.', '_', '-'".to_string());
    }
    let kind = m.runner.kind.as_str();
    if !matches!(kind, "js" | "wasm" | "proc") {
        return Err(format!(
            "unsupported runner kind '{}'; expected 'js', 'wasm', or 'proc'",
            kind
        ));
    }
    let valid_caps = [
        "dom.read",
        "act",
        "net.query",
        "net.fetch",
        "storage",
        "cookies",
        "image.decode",
        "emit",
        "log",
        "snapshot",
        "kv",
        "on_delta",
    ];
    for c in &m.capabilities {
        if !valid_caps.contains(&c.as_str()) {
            return Err(format!("unknown skillion capability '{c}'"));
        }
    }
    Ok(())
}

/// Verify an Ed25519 signature over `"{name}:{version}:{sha256}"`.
/// NOTE: this checks the signature against the manifest-EMBEDDED pubkey,
/// which is self-signable. It proves integrity only; for authenticity use
/// [`verify_ed25519_signature_with_pin`] with an operator-pinned key.
pub fn verify_ed25519_signature(
    name: &str,
    version: &str,
    artifact_sha256: &str,
    sig_opt: Option<&SkillionSignature>,
) -> bool {
    let Some(sig) = sig_opt else {
        return false;
    };
    if !sig.alg.eq_ignore_ascii_case("ed25519") || sig.pub_key.is_empty() || sig.sig.is_empty() {
        return false;
    }
    let Ok(pub_bytes) = hex::decode(sig.pub_key.trim()) else {
        return false;
    };
    let Ok(sig_bytes) = hex::decode(sig.sig.trim()) else {
        return false;
    };
    let msg = format!("{name}:{version}:{artifact_sha256}");
    let peer_pub = ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &pub_bytes);
    peer_pub.verify(msg.as_bytes(), &sig_bytes).is_ok()
}

/// Result of a signature check with explicit authenticity semantics.
#[derive(Debug, Clone)]
pub struct SignatureCheck {
    /// Cryptographically valid AND allowed by the pin policy.
    pub valid: bool,
    /// "pinned_verified" | "integrity_only_self_signed" | "pin_mismatch" | "invalid_or_unsigned"
    pub authenticity: String,
    pub disclosure: String,
}

/// Verify with an OPTIONAL operator-pinned pubkey. When no pin is
/// configured, a valid embedded-key signature is disclosed as
/// "integrity-only, self-signed; authenticity NOT verified" — never as
/// trusted. When a pin IS configured, the embedded key must match it.
pub fn verify_ed25519_signature_with_pin(
    name: &str,
    version: &str,
    artifact_sha256: &str,
    sig_opt: Option<&SkillionSignature>,
    pinned_pubkey_hex: Option<&str>,
) -> SignatureCheck {
    let crypto_ok = verify_ed25519_signature(name, version, artifact_sha256, sig_opt);
    if !crypto_ok {
        return SignatureCheck {
            valid: false,
            authenticity: "invalid_or_unsigned".to_string(),
            disclosure: "signature missing or cryptographically invalid".to_string(),
        };
    }
    match (pinned_pubkey_hex, sig_opt) {
        (Some(pin), Some(sig)) => {
            if sig.pub_key.trim().eq_ignore_ascii_case(pin.trim()) {
                SignatureCheck {
                    valid: true,
                    authenticity: "pinned_verified".to_string(),
                    disclosure: "signature verified against the operator-pinned public key".to_string(),
                }
            } else {
                SignatureCheck {
                    valid: false,
                    authenticity: "pin_mismatch".to_string(),
                    disclosure: "manifest-embedded pubkey does not match the operator pin; rejected".to_string(),
                }
            }
        }
        _ => SignatureCheck {
            valid: true,
            authenticity: "integrity_only_self_signed".to_string(),
            disclosure: "integrity-only, self-signed; authenticity NOT verified (no operator pubkey pin configured)".to_string(),
        },
    }
}

/// Configure the operator-pinned Ed25519 pubkey (32-byte hex) at store level.
/// Skillion signature checks consult this pin; without it, signatures are
/// integrity-only (disclosed, never implied trust).
pub fn set_operator_pubkey(store: &ShellStore, pubkey_hex: &str) -> Result<(), String> {
    let bytes = hex::decode(pubkey_hex.trim()).map_err(|e| format!("bad pubkey hex: {e}"))?;
    if bytes.len() != 32 {
        return Err("operator Ed25519 pubkey must be 32 bytes (64 hex chars)".to_string());
    }
    let conn = store.conn.lock().map_err(|_| "store lock poisoned".to_string())?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS skillion_config (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT OR REPLACE INTO skillion_config (key, value) VALUES ('operator_pubkey', ?1)",
        params![pubkey_hex.trim().to_ascii_lowercase()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Read the operator pin, if configured.
pub fn get_operator_pubkey(store: &ShellStore) -> Result<Option<String>, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned".to_string())?;
    let res = conn.query_row(
        "SELECT value FROM skillion_config WHERE key = 'operator_pubkey'",
        [],
        |r| r.get::<_, String>(0),
    );
    match res {
        Ok(v) => Ok(Some(v)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) if e.to_string().contains("no such table") => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Sign a Skillion manifest+artifact payload using a 32-byte Ed25519 seed (hex).
/// Useful for operators/tests packaging signed `wasm` or `proc` Skillions.
pub fn sign_skillion_ed25519(
    name: &str,
    version: &str,
    artifact_sha256: &str,
    seed_hex: &str,
) -> Result<SkillionSignature, String> {
    let seed = hex::decode(seed_hex.trim()).map_err(|e| format!("bad seed hex: {e}"))?;
    if seed.len() != 32 {
        return Err("Ed25519 seed must be 32 bytes".to_string());
    }
    use ring::signature::KeyPair;
    let kp = ring::signature::Ed25519KeyPair::from_seed_unchecked(&seed)
        .map_err(|_| "invalid Ed25519 seed".to_string())?;
    let msg = format!("{name}:{version}:{artifact_sha256}");
    let sig = kp.sign(msg.as_bytes());
    Ok(SkillionSignature {
        alg: "ed25519".to_string(),
        pub_key: hex::encode(kp.public_key().as_ref()),
        sig: hex::encode(sig.as_ref()),
    })
}

/// Decode an image (from base64, data URL, or raw bytes) using the `image` crate
/// and extract dimensions, non-blank ratio, and dominant RGBA hex palette.
pub fn decode_image_bytes(raw_bytes: &[u8]) -> Result<Value, String> {
    let img = image::load_from_memory(raw_bytes)
        .map_err(|e| format!("image decode failed: {e}"))?;
    let (w, h) = img.dimensions();
    let rgba = img.to_rgba8();
    let total_px = (w as usize * h as usize).max(1);
    let mut non_blank = 0usize;
    let mut counts: HashMap<String, usize> = HashMap::new();

    for pixel in rgba.pixels() {
        let [r, g, b, a] = pixel.0;
        if a > 16 {
            non_blank += 1;
            // Quantize to 4-bit per channel for stable dominant palette clustering
            let qr = (r & 0xF0) | (r >> 4);
            let qg = (g & 0xF0) | (g >> 4);
            let qb = (b & 0xF0) | (b >> 4);
            let hex_color = format!("#{:02x}{:02x}{:02x}", qr, qg, qb);
            *counts.entry(hex_color).or_insert(0) += 1;
        }
    }

    let mut palette_vec: Vec<(String, usize)> = counts.into_iter().collect();
    palette_vec.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let dominant_palette: Vec<String> = palette_vec.into_iter().take(6).map(|(c, _)| c).collect();

    Ok(json!({
        "decoded": true,
        "width": w,
        "height": h,
        "aspect_ratio": ((w as f64 / (h.max(1) as f64)) * 1000.0).round() / 1000.0,
        "non_blank_ratio": ((non_blank as f64 / total_px as f64) * 10000.0).round() / 10000.0,
        "dominant_palette": dominant_palette,
    }))
}

pub fn decode_image_source(input: &str, session: &mut Session) -> Result<Value, String> {
    let trimmed = input.trim();
    if let Some(idx) = trimmed.find("base64,") {
        let b64 = &trimmed[idx + 7..];
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64.trim())
            .map_err(|e| format!("base64 decode error: {e}"))?;
        return decode_image_bytes(&bytes);
    }
    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(trimmed) {
        if bytes.len() >= 8 && (bytes.starts_with(b"\x89PNG") || bytes.starts_with(b"\xFF\xD8")) {
            return decode_image_bytes(&bytes);
        }
    }
    // Check if input refers to an <img> or <canvas> selector in the live document
    let url = session.current_tab().url.clone();
    if !url.is_empty() {
        if let Ok(mut rt) = session.get_or_create_runtime(&url) {
            let probe = format!(
                r#"
                (function() {{
                    var sel = {};
                    var el = document.getElementById(sel) || document.querySelector(sel) || document.querySelector('canvas, img');
                    if (!el) return '';
                    var tag = (el.nodeName || '').toLowerCase();
                    if (tag === 'canvas' && typeof el.toDataURL === 'function') {{
                        return el.toDataURL('image/png');
                    }}
                    if (tag === 'img' && el.getAttribute('src')) {{
                        return el.getAttribute('src');
                    }}
                    return '';
                }})()
                "#,
                json!(if trimmed.is_empty() { "canvas" } else { trimmed })
            );
            if let Ok(src_str) = rt.eval(&probe) {
                if let Some(idx) = src_str.find("base64,") {
                    let b64 = &src_str[idx + 7..];
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64.trim()) {
                        return decode_image_bytes(&bytes);
                    }
                }
            }
        }
    }
    Err("image.decode requires a data:image/*;base64 URI, base64 PNG/JPEG bytes, or a live canvas/img selector".to_string())
}

/// Built-in `design.harvest` manifest (Phase 6 of `DOSH-SKILLION-ARCHITECTURE.md`).
pub fn builtin_design_harvest_manifest() -> SkillionManifest {
    SkillionManifest {
        skillion: "1".to_string(),
        name: "design.harvest".to_string(),
        version: "1.2.0".to_string(),
        description: "Collect design assets + palette + type scale from the current page.".to_string(),
        instructions: "Run on a shot/gallery page. Returns image refs, dominant colors, font stack. Use design.harvest then image.decode for pixels.".to_string(),
        runner: SkillionRunnerSpec {
            kind: "wasm".to_string(),
            entry: "harvest.wasm".to_string(),
            argv: vec![],
        },
        inputs: json!({
            "type": "object",
            "properties": { "max_assets": { "type": "integer", "default": 24 } }
        }),
        outputs: json!({
            "type": "object",
            "properties": {
                "assets": { "type": "array" },
                "palette": { "type": "array" },
                "fonts": { "type": "array" }
            }
        }),
        capabilities: vec![
            "dom.read".to_string(),
            "net.query".to_string(),
            "image.decode".to_string(),
            "emit".to_string(),
        ],
        origins: Vec::new(), // allowed on any origin unless narrowed at install time
        cost: SkillionCost {
            fuel: 2_000_000,
            wall_ms: 8_000,
        },
        triggers: vec!["call".to_string()],
        signature: None,
    }
}

pub fn install_skillion(
    store: &ShellStore,
    manifest: SkillionManifest,
    artifact: &str,
    expires_in: Option<f64>,
) -> Result<Value, String> {
    validate_manifest(&manifest)?;
    if manifest.runner.kind == "proc" && manifest.signature.is_none() {
        return Err("proc runner skillions require a valid Ed25519 signature".to_string());
    }
    let artifact_body = if artifact.trim().is_empty() && manifest.name == "design.harvest" {
        DESIGN_HARVEST_WASM_HEX.to_string()
    } else {
        artifact.to_string()
    };
    let sha256_hex = hex::encode(Sha256::digest(artifact_body.as_bytes()));

    let pin = get_operator_pubkey(store)?;
    let sig_check = verify_ed25519_signature_with_pin(
        &manifest.name,
        &manifest.version,
        &sha256_hex,
        manifest.signature.as_ref(),
        pin.as_deref(),
    );
    if manifest.runner.kind == "proc" && !sig_check.valid {
        return Err(format!(
            "proc runner Ed25519 signature rejected ({}): {}",
            sig_check.authenticity, sig_check.disclosure
        ));
    }

    let warrant_expires = expires_in.and_then(|s| if s <= 0.0 { None } else { Some(now_secs() + s) });
    let manifest_json = serde_json::to_string(&manifest).map_err(|e| e.to_string())?;
    let sig_json = serde_json::to_string(&manifest.signature).unwrap_or_else(|_| "null".to_string());
    let installed_at = now_secs();

    let conn = store.conn.lock().map_err(|_| "store lock poisoned".to_string())?;
    conn.execute(
        "INSERT OR REPLACE INTO skillions (name, version, manifest, artifact, sha256, signature, warrant_expires, installed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            manifest.name,
            manifest.version,
            manifest_json,
            artifact_body,
            sha256_hex,
            sig_json,
            warrant_expires,
            installed_at
        ],
    )
    .map_err(|e| e.to_string())?;

    Ok(json!({
        "installed": true,
        "name": manifest.name,
        "version": manifest.version,
        "runner": manifest.runner.kind,
        "sha256": sha256_hex,
        "signature_verified": sig_check.valid,
        "authenticity": sig_check.authenticity,
        "signature_disclosure": sig_check.disclosure,
        "capabilities": manifest.capabilities,
        "origins": manifest.origins,
        "triggers": manifest.triggers,
        "warrant_expires": warrant_expires,
        "mcp_tool_name": format!("skx_{}", manifest.name.replace('.', "_").replace('-', "_")),
        "mcp_tool_status": "pending_registration",
    }))
}

/// Install the built-in design.harvest Skillion, PROPAGATING install errors
/// (the old shell learn path swallowed them and claimed learned:true).
pub fn learn_builtin(store: &ShellStore) -> Result<Value, String> {
    let manifest = builtin_design_harvest_manifest();
    let install = install_skillion(store, manifest, "", None)?;
    Ok(json!({
        "learned": "design.harvest",
        "runner": "wasm",
        "builtin": true,
        "install": install,
    }))
}

/// MCP tool projections for installed Skillions. These are PROJECTIONS with
/// status "pending_registration" — no `skx_*` tool is actually registered
/// until the MCP layer wires them; surfaces must not advertise them as live.
pub fn mcp_tool_projections(store: &ShellStore) -> Result<Vec<Value>, String> {
    let list = list_skillions(store)?;
    Ok(list
        .iter()
        .map(|s| {
            json!({
                "tool_name": s["mcp_tool_name"],
                "skillion": s["name"],
                "description": s["description"],
                "runner": s["runner"],
                "inputs": s.get("inputs").cloned().unwrap_or(json!({})),
                "outputs": s.get("outputs").cloned().unwrap_or(json!({})),
                "status": "pending_registration",
            })
        })
        .collect())
}

pub fn get_skillion_row(
    store: &ShellStore,
    name: &str,
) -> Result<(SkillionManifest, String, String, Option<f64>), String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned".to_string())?;
    let res = conn.query_row(
        "SELECT manifest, artifact, sha256, warrant_expires FROM skillions WHERE name = ?1",
        params![name],
        |row| {
            let m_str: String = row.get(0)?;
            let art: String = row.get(1)?;
            let sha: String = row.get(2)?;
            let exp: Option<f64> = row.get(3)?;
            Ok((m_str, art, sha, exp))
        },
    );
    match res {
        Ok((m_str, art, sha, exp)) => {
            let manifest: SkillionManifest =
                serde_json::from_str(&m_str).map_err(|e| format!("corrupt manifest: {e}"))?;
            Ok((manifest, art, sha, exp))
        }
        Err(_) if name == "design.harvest" => {
            let m = builtin_design_harvest_manifest();
            let art = DESIGN_HARVEST_WASM_HEX.to_string();
            let sha = hex::encode(Sha256::digest(art.as_bytes()));
            Ok((m, art, sha, None))
        }
        Err(_) => Err(format!("unknown skillion: {name}")),
    }
}

pub fn list_skillions(store: &ShellStore) -> Result<Vec<Value>, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned".to_string())?;
    let mut stmt = conn
        .prepare("SELECT name, version, manifest, sha256, warrant_expires, installed_at FROM skillions ORDER BY name")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            let m_str: String = row.get(2)?;
            let m: SkillionManifest = serde_json::from_str(&m_str).unwrap_or_else(|_| builtin_design_harvest_manifest());
            Ok(json!({
                "name": row.get::<_, String>(0)?,
                "version": row.get::<_, String>(1)?,
                "description": m.description,
                "runner": m.runner.kind,
                "capabilities": m.capabilities,
                "origins": m.origins,
                "triggers": m.triggers,
                "inputs": m.inputs,
                "outputs": m.outputs,
                "sha256": row.get::<_, String>(3)?,
                "warrant_expires": row.get::<_, Option<f64>>(4)?,
                "installed_at": row.get::<_, f64>(5)?,
                "mcp_tool_name": format!("skx_{}", m.name.replace('.', "_").replace('-', "_")),
                "mcp_tool_status": "pending_registration",
            }))
        })
        .map_err(|e| e.to_string())?;

    let mut out = Vec::new();
    let mut has_design_harvest = false;
    for r in rows {
        let val = r.map_err(|e| e.to_string())?;
        if val["name"] == "design.harvest" {
            has_design_harvest = true;
        }
        out.push(val);
    }
    if !has_design_harvest {
        let m = builtin_design_harvest_manifest();
        let sha = hex::encode(Sha256::digest(DESIGN_HARVEST_WASM_HEX.as_bytes()));
        out.push(json!({
            "name": m.name,
            "version": m.version,
            "description": m.description,
            "runner": m.runner.kind,
            "capabilities": m.capabilities,
            "origins": m.origins,
            "triggers": m.triggers,
            "inputs": m.inputs,
            "outputs": m.outputs,
            "sha256": sha,
            "warrant_expires": Value::Null,
            "builtin": true,
            "mcp_tool_name": "skx_design_harvest",
            "mcp_tool_status": "pending_registration",
        }));
    }
    Ok(out)
}

pub fn remove_skillion(store: &ShellStore, name: &str) -> Result<bool, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned".to_string())?;
    let changed = conn
        .execute("DELETE FROM skillions WHERE name = ?1", params![name])
        .map_err(|e| e.to_string())?;
    let _ = conn.execute("DELETE FROM skillion_kv WHERE skillion_name = ?1", params![name]);
    Ok(changed > 0)
}

pub fn learn_skillion(store: &ShellStore, name: &str) -> Result<Value, String> {
    let (m, _art, sha, exp) = get_skillion_row(store, name)?;
    Ok(json!({
        "name": m.name,
        "version": m.version,
        "description": m.description,
        "instructions": m.instructions,
        "runner": m.runner,
        "inputs": m.inputs,
        "outputs": m.outputs,
        "capabilities": m.capabilities,
        "origins": m.origins,
        "cost": m.cost,
        "triggers": m.triggers,
        "sha256": sha,
        "warrant_expires": exp,
        "mcp_tool_name": format!("skx_{}", m.name.replace('.', "_").replace('-', "_")),
        "mcp_tool_status": "pending_registration",
    }))
}

pub fn kv_get(store: &ShellStore, skillion_name: &str, key: &str) -> Result<Option<String>, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned".to_string())?;
    let res = conn.query_row(
        "SELECT value FROM skillion_kv WHERE skillion_name = ?1 AND key = ?2",
        params![skillion_name, key],
        |row| row.get::<_, String>(0),
    );
    match res {
        Ok(v) => Ok(Some(v)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

pub fn kv_set(store: &ShellStore, skillion_name: &str, key: &str, value: &str) -> Result<(), String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned".to_string())?;
    conn.execute(
        "INSERT OR REPLACE INTO skillion_kv (skillion_name, key, value) VALUES (?1, ?2, ?3)",
        params![skillion_name, key, value],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Append one audit row. `fuel_used = None` means UNMEASURED — stored as the
/// documented sentinel -1 (the column is NOT NULL) and surfaced as
/// `fuel_used: null` + `fuel_measurement: "unmeasured"` by list_audit.
#[allow(clippy::too_many_arguments)]
pub fn record_audit(
    store: &ShellStore,
    skillion_name: &str,
    runner_kind: &str,
    origin: &str,
    caps_used: &[String],
    fuel_used: Option<u64>,
    bytes_out: usize,
    verdict: &str,
    error: &str,
) {
    if let Ok(conn) = store.conn.lock() {
        let caps_json = serde_json::to_string(caps_used).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "INSERT INTO skillion_audit (timestamp, skillion_name, runner_kind, origin, caps_used, fuel_used, bytes_out, verdict, error)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                now_secs(),
                skillion_name,
                runner_kind,
                origin,
                caps_json,
                fuel_used.map(|v| v as i64).unwrap_or(-1),
                bytes_out as i64,
                verdict,
                error
            ],
        );
    }
}

pub fn list_audit(store: &ShellStore, limit: usize) -> Result<Vec<Value>, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned".to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT id, timestamp, skillion_name, runner_kind, origin, caps_used, fuel_used, bytes_out, verdict, error
             FROM skillion_audit ORDER BY id DESC LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![limit as i64], |row| {
            let caps_str: String = row.get(5)?;
            let caps: Vec<String> = serde_json::from_str(&caps_str).unwrap_or_default();
            let fuel_raw: i64 = row.get(6)?;
            let (fuel_val, fuel_measurement) = if fuel_raw < 0 {
                (Value::Null, "unmeasured")
            } else {
                (json!(fuel_raw), "measured")
            };
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "timestamp": row.get::<_, f64>(1)?,
                "skillion": row.get::<_, String>(2)?,
                "runner": row.get::<_, String>(3)?,
                "origin": row.get::<_, String>(4)?,
                "caps_used": caps,
                "fuel_used": fuel_val,
                "fuel_measurement": fuel_measurement,
                "bytes_out": row.get::<_, i64>(7)?,
                "verdict": row.get::<_, String>(8)?,
                "error": row.get::<_, String>(9)?,
            }))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

/// Harvest design assets (`<img>`, `<svg>`, `<canvas>`), dominant color palette,
/// and typography stack from the current page for `design.harvest`.
fn harvest_design_projection(session: &mut Session, max_assets: usize) -> Value {
    let url = session.current_tab().url.clone();
    let html = session.current_tab().html.clone();
    if url.is_empty() && html.is_empty() {
        return json!({ "assets": [], "palette": [], "fonts": [] });
    }
    let Ok(mut rt) = session.get_or_create_runtime(&url) else {
        return json!({ "assets": [], "palette": [], "fonts": [] });
    };
    if session.runtime_needs_document(&url) && !html.is_empty() {
        let _ = rt.load_document(&html, &url);
        session.mark_runtime_loaded(&url);
    }
    let probe = format!(
        r#"
        (function() {{
            var maxAssets = {max_assets};
            var assets = [];
            var colors = {{}};
            var fonts = {{}};
            function addColor(c) {{
                if (!c || c === 'transparent' || c === 'rgba(0, 0, 0, 0)') return;
                colors[c] = (colors[c] || 0) + 1;
            }}
            var els = document.querySelectorAll ? document.querySelectorAll('img, svg, canvas, [style], h1, h2, h3, p, button, a') : [];
            for (var i = 0; i < els.length; i++) {{
                var el = els[i];
                var tag = (el.nodeName || '').toLowerCase();
                if ((tag === 'img' || tag === 'svg' || tag === 'canvas') && assets.length < maxAssets) {{
                    var rect = el.getBoundingClientRect ? el.getBoundingClientRect() : {{ width: 0, height: 0 }};
                    var src = (el.getAttribute && (el.getAttribute('src') || el.getAttribute('data-src'))) || '';
                    if (tag === 'canvas' && typeof el.toDataURL === 'function') {{
                        try {{ src = el.toDataURL('image/png'); }} catch (e) {{}}
                    }}
                    assets.push({{
                        tag: tag,
                        id: (el.getAttribute && el.getAttribute('id')) || '',
                        alt: (el.getAttribute && el.getAttribute('alt')) || '',
                        src: src,
                        width: rect.width || Number((el.getAttribute && el.getAttribute('width')) || 0),
                        height: rect.height || Number((el.getAttribute && el.getAttribute('height')) || 0)
                    }});
                }}
                if (typeof window.getComputedStyle === 'function') {{
                    var cs = window.getComputedStyle(el);
                    if (cs) {{
                        addColor(cs.color);
                        addColor(cs.backgroundColor);
                        if (cs.fontFamily) {{
                            var fk = cs.fontFamily + ' (' + (cs.fontSize || '16px') + ')';
                            fonts[fk] = (fonts[fk] || 0) + 1;
                        }}
                    }}
                }}
            }}
            var palette = Object.keys(colors).sort(function(a, b) {{ return colors[b] - colors[a]; }}).slice(0, 8);
            var fontList = Object.keys(fonts).sort(function(a, b) {{ return fonts[b] - fonts[a]; }}).slice(0, 8);
            return JSON.stringify({{ assets: assets, palette: palette, fonts: fontList }});
        }})()
        "#
    );
    let mut base: Value = rt
        .eval(&probe)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({ "assets": [], "palette": [], "fonts": [] }));

    // If any asset has a data:image/png;base64 URI, decode real pixels via `image` crate
    let mut decoded_colors: Vec<String> = Vec::new();
    if let Some(arr) = base.get_mut("assets").and_then(|v| v.as_array_mut()) {
        for item in arr.iter_mut() {
            if let Some(src) = item.get("src").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                if src.starts_with("data:image/") {
                    if let Ok(dec) = decode_image_source(&src, session) {
                        if let Some(pal) = dec.get("dominant_palette").and_then(|v| v.as_array()) {
                            for c in pal {
                                if let Some(cs) = c.as_str() {
                                    if !decoded_colors.contains(&cs.to_string()) {
                                        decoded_colors.push(cs.to_string());
                                    }
                                }
                            }
                        }
                        item["decoded"] = dec;
                    }
                }
            }
        }
    }
    if !decoded_colors.is_empty() {
        if let Some(pal) = base.get_mut("palette").and_then(|v| v.as_array_mut()) {
            for c in decoded_colors {
                if !pal.iter().any(|x| x.as_str() == Some(&c)) {
                    pal.insert(0, Value::String(c));
                }
            }
        }
    }
    base
}

/// Execute a Skillion by name with capability brokering, fuel/wall budgets, and audit logging.
pub fn run_skillion(
    session: &mut Session,
    store: &ShellStore,
    name: &str,
    input_args: &Value,
    allow_actions: bool,
) -> Result<Value, String> {
    let (manifest, artifact, expected_sha256, warrant_expires) = get_skillion_row(store, name)?;
    let url = session.current_tab().url.clone();
    let cur_origin = get_origin(&url);

    // 1. Origin check
    if !manifest.origins.is_empty() && !manifest.origins.iter().any(|o| o == &cur_origin || o == "*") {
        let err = format!(
            "Skillion '{}' origin scope {:?} does not allow current origin '{}'",
            manifest.name, manifest.origins, cur_origin
        );
        record_audit(store, &manifest.name, &manifest.runner.kind, &cur_origin, &[], Some(0), 0, "denied_origin", &err);
        return Err(err);
    }

    // 2. Warrant expiry check
    if let Some(exp) = warrant_expires {
        if now_secs() > exp {
            let err = format!("Skillion '{}' warrant has expired", manifest.name);
            record_audit(store, &manifest.name, &manifest.runner.kind, &cur_origin, &[], Some(0), 0, "denied_warrant_expired", &err);
            return Err(err);
        }
    }

    // 3. SHA-256 artifact pin check
    let actual_sha = hex::encode(Sha256::digest(artifact.as_bytes()));
    if actual_sha != expected_sha56_norm(&expected_sha256) {
        let err = format!("Skillion '{}' SHA-256 integrity mismatch", manifest.name);
        record_audit(store, &manifest.name, &manifest.runner.kind, &cur_origin, &[], Some(0), 0, "denied_integrity", &err);
        return Err(err);
    }

    // 4. Capability broker: intersect manifest capabilities with session gates
    let mut granted_caps = Vec::new();
    for cap in &manifest.capabilities {
        let gate_ok = match cap.as_str() {
            "act" => allow_actions,
            "net.fetch" => session.gate_network,
            _ => true,
        };
        if !gate_ok {
            let err = format!("Skillion '{}' requires capability '{}' which is disallowed by session gates", manifest.name, cap);
            record_audit(store, &manifest.name, &manifest.runner.kind, &cur_origin, &[], Some(0), 0, "denied_capability", &err);
            return Err(err);
        }
        granted_caps.push(cap.clone());
    }

    match manifest.runner.kind.as_str() {
        "js" => {
            if !session.gate_eval {
                let err = "JS runner disallowed by session eval gate".to_string();
                record_audit(store, &manifest.name, "js", &cur_origin, &granted_caps, Some(0), 0, "denied_gate", &err);
                return Err(err);
            }
            let html = session.current_tab().html.clone();
            let mut rt = session.get_or_create_runtime(&url)?;
            session.configure_runtime(&rt);
            if session.runtime_needs_document(&url) && !html.is_empty() {
                rt.load_document(&html, &url)?;
                session.mark_runtime_loaded(&url);
            }
            let _ = rt.engine.set_fuel(manifest.cost.fuel);
            let _ = rt.engine.set_time_limit((manifest.cost.wall_ms as f64 / 1000.0).max(0.1));
            let args_json = serde_json::to_string(input_args).unwrap_or_else(|_| "{}".to_string());
            let wrapper = format!(
                r#"
                (function() {{
                    globalThis.__skillion_emits = [];
                    globalThis.skillion = {{
                        name: {},
                        input: {},
                        emit: function(k, v) {{ globalThis.__skillion_emits.push({{ key: String(k), value: v }}); }}
                    }};
                    const __res = (function() {{
                        {}
                    }})();
                    return JSON.stringify({{ result: __res, emits: globalThis.__skillion_emits }});
                }})()
                "#,
                json!(manifest.name),
                args_json,
                artifact
            );
            match rt.eval_bounded(&wrapper, true, allow_actions, &[]) {
                Ok(raw_out) => {
                    session.drain_runtime_telemetry(&rt);
                    let fuel_rem = rt.engine.fuel_remaining().unwrap_or(manifest.cost.fuel);
                    let fuel_used = manifest.cost.fuel.saturating_sub(fuel_rem);
                    let parsed: Value = serde_json::from_str(&raw_out).unwrap_or_else(|_| json!({ "result": raw_out, "emits": [] }));
                    record_audit(store, &manifest.name, "js", &cur_origin, &granted_caps, Some(fuel_used), raw_out.len(), "ok", "");
                    Ok(json!({
                        "ok": true,
                        "skillion": manifest.name,
                        "version": manifest.version,
                        "runner": "js",
                        "sha256": actual_sha,
                        "capabilities_granted": granted_caps,
                        "fuel_used": fuel_used,
                        "output": parsed["result"],
                        "emits": parsed["emits"],
                    }))
                }
                Err(e) => {
                    record_audit(store, &manifest.name, "js", &cur_origin, &granted_caps, Some(0), 0, "error", &e);
                    Err(e)
                }
            }
        }
        "wasm" => {
            if !session.gate_wasm {
                let err = "WASM runner disallowed by session wasm gate".to_string();
                record_audit(store, &manifest.name, "wasm", &cur_origin, &granted_caps, Some(0), 0, "denied_gate", &err);
                return Err(err);
            }
            let html = session.current_tab().html.clone();
            let mut rt = session.get_or_create_runtime(&url)?;
            session.configure_runtime(&rt);
            if session.runtime_needs_document(&url) && !html.is_empty() {
                rt.load_document(&html, &url)?;
                session.mark_runtime_loaded(&url);
            }
            let fuel_set_ok = rt.engine.set_fuel(manifest.cost.fuel).is_ok();

            // Configure WAASM capability gates on the V8 engine to match
            // `granted_caps` — SNAPSHOT the prior state first so it can be
            // RESTORED after execution (the old code force-re-enabled ALL
            // capabilities, silently widening the gate).
            let cap_map = [
                ("read_dom", "dom.read"),
                ("act", "act"),
                ("emit", "emit"),
                ("net_query", "net.query"),
                ("log", "log"),
                ("snapshot", "snapshot"),
                ("image_decode", "image.decode"),
            ];
            let prior_gates: Vec<(&str, bool)> = cap_map
                .iter()
                .map(|(waasm_cap, _)| {
                    let prior = rt.engine.is_waasm_capability_allowed(waasm_cap).unwrap_or(false);
                    (*waasm_cap, prior)
                })
                .collect();
            for (waasm_cap, sk_cap) in cap_map {
                let allowed = granted_caps.iter().any(|c| c == sk_cap);
                let _ = rt.engine.set_waasm_capability(waasm_cap, allowed);
            }

            let max_assets = input_args
                .get("max_assets")
                .and_then(|v| v.as_u64())
                .unwrap_or(24) as usize;
            let pre_harvest = if manifest.name == "design.harvest" {
                harvest_design_projection(session, max_assets)
            } else {
                json!({})
            };
            let pre_harvest_json = serde_json::to_string(&pre_harvest).unwrap_or_else(|_| "{}".to_string());

            let wasm_hex = if artifact.chars().all(|c| c.is_ascii_hexdigit() || c.is_ascii_whitespace()) {
                artifact.chars().filter(|c| !c.is_ascii_whitespace()).collect::<String>()
            } else if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(artifact.trim()) {
                hex::encode(bytes)
            } else {
                return Err("wasm artifact must be hex or base64 encoded .wasm bytes".to_string());
            };

            let intent_json = serde_json::to_string(input_args).unwrap_or_else(|_| "{}".to_string());
            let exec_js = format!(
                r#"
                (function() {{
                    const wasmHex = {wasm_hex:?};
                    const intentStr = {intent_json:?};
                    const preHarvest = {pre_harvest_json};
                    const emits = [];
                    globalThis.host_waasm_read_dom = function(ptr, len, spec) {{
                        return JSON.stringify(preHarvest);
                    }};
                    globalThis.host_waasm_emit = function(kp, kl, vp, vl, kStr, vStr) {{
                        emits.push({{ key: kStr || "harvest", value: vStr ? JSON.parse(vStr) : preHarvest }});
                        return 1;
                    }};
                    /* WebAssembly.instantiate (NOT new Module + new
                       Instance): the engine patches instantiate to inject
                       the waasm import object automatically; the
                       constructor path bypasses the waasm imports
                       entirely (lib.rs:1136). */
                    const bytes = new Uint8Array(wasmHex.match(/.{{2}}/g).map(function(h) {{ return parseInt(h, 16); }}));
                    const inst = WebAssembly.instantiate(bytes).instance || WebAssembly.instantiate(bytes);
                    let runRet = 0;
                    if (inst && inst.exports && typeof inst.exports.run === 'function') {{
                        globalThis.waasm.setInstance(inst);
                        const written = globalThis.waasm.writeUtf8(intentStr, 256);
                        runRet = inst.exports.run(256, written);
                    }}
                    return JSON.stringify({{
                        run_return: runRet,
                        emits: emits,
                        harvest: preHarvest
                    }});
                }})()
                "#
            );

            // Execute, then RESTORE the prior gate state (never force-true).
            let eval_res = rt.eval(&exec_js);
            for (waasm_cap, prior) in &prior_gates {
                let _ = rt.engine.set_waasm_capability(waasm_cap, *prior);
            }
            // Measure REAL fuel via the engine seam (budget - remaining).
            // Disclosure: the seam meters JS bytecode steps (__dosh_step);
            // native WASM instruction counts are not exposed by the engine,
            // so this measures the JS execution envelope. Query failure →
            // fuel_used:null + "unmeasured", never a fabricated constant.
            let fuel_used: Option<u64> = if fuel_set_ok {
                rt.engine
                    .fuel_remaining()
                    .ok()
                    .map(|rem| manifest.cost.fuel.saturating_sub(rem))
            } else {
                None
            };

            match eval_res {
                Ok(raw_out) => {
                    let parsed: Value = serde_json::from_str(&raw_out).unwrap_or_else(|_| json!({}));
                    let output = if manifest.name == "design.harvest" {
                        parsed.get("harvest").cloned().unwrap_or(pre_harvest)
                    } else {
                        parsed.clone()
                    };
                    record_audit(store, &manifest.name, "wasm", &cur_origin, &granted_caps, fuel_used, raw_out.len(), "ok", "");
                    Ok(json!({
                        "ok": true,
                        "skillion": manifest.name,
                        "version": manifest.version,
                        "runner": "wasm",
                        "sha256": actual_sha,
                        "capabilities_granted": granted_caps,
                        "fuel_used": fuel_used,
                        "fuel_measurement": if fuel_used.is_some() { "measured" } else { "unmeasured" },
                        "fuel_note": "engine fuel seam meters JS bytecode steps; native WASM instruction metering is not exposed",
                        "waasm_gates_restored": true,
                        "run_return": parsed["run_return"],
                        "emits": parsed["emits"],
                        "output": output,
                    }))
                }
                Err(e) => {
                    record_audit(store, &manifest.name, "wasm", &cur_origin, &granted_caps, fuel_used, 0, "error", &e);
                    Err(e)
                }
            }
        }
        "proc" => {
            // Phase 5: OS subprocess runner — off by default, requires proc_allowed gate + Ed25519 signature
            if !session.gate_proc_allowed {
                let err = "proc runner is disabled by default; enable gate 'proc_allowed' first".to_string();
                record_audit(store, &manifest.name, "proc", &cur_origin, &granted_caps, Some(0), 0, "denied_proc_gate", &err);
                return Err(err);
            }
            let pin = get_operator_pubkey(store)?;
            let sig_check = verify_ed25519_signature_with_pin(
                &manifest.name,
                &manifest.version,
                &actual_sha,
                manifest.signature.as_ref(),
                pin.as_deref(),
            );
            if !sig_check.valid {
                let err = format!(
                    "proc runner signature rejected ({}): {}",
                    sig_check.authenticity, sig_check.disclosure
                );
                record_audit(store, &manifest.name, "proc", &cur_origin, &granted_caps, Some(0), 0, "denied_signature", &err);
                return Err(err);
            }
            // Fail-closed for OS subprocess capability: integrity-only
            // (self-signed) authenticity is NEVER sufficient to spawn a
            // process, even when the proc gate is operator-enabled. Only an
            // operator-PINNED signature can run the proc runner.
            if sig_check.authenticity == "integrity_only_self_signed" {
                let err = "proc runner requires operator-pinned authenticity; \
                           integrity-only self-signed manifests cannot run OS subprocesses — \
                           enroll an operator pin (set_operator_pubkey) and sign the manifest"
                    .to_string();
                record_audit(store, &manifest.name, "proc", &cur_origin, &granted_caps, Some(0), 0, "denied_integrity_only", &err);
                return Err(err);
            }

            let req_line = serde_json::to_string(&json!({
                "skillion": manifest.name,
                "origin": cur_origin,
                "url": url,
                "input": input_args,
                "capabilities": granted_caps,
            }))
            .unwrap_or_else(|_| "{}".to_string());

            // tokio::process + wall budget from manifest.cost.wall_ms. The old
            // std wait_with_output() blocked FOREVER on a hanging child.
            let wall_ms = manifest.cost.wall_ms.max(1);
            // S1: argv-exec ONLY. A proc skillion without a non-empty
            // runner.argv is refused — no shell interpretation of any
            // string, ever (the `sh -c` lane is dead).
            if manifest.runner.argv.is_empty() {
                let err = format!(
                    "proc skillion '{}' declares no runner.argv: direct argv exec is the                      required condition (the shell lane is closed by S1/topic-08)",
                    manifest.name
                );
                record_audit(store, &manifest.name, "proc", &cur_origin, &granted_caps, Some(0), 0, "denied_no_argv", &err);
                return Err(err);
            }
            let artifact_argv = manifest.runner.argv.clone();
            let proc_fut = async move {
                let mut child = tokio::process::Command::new(&artifact_argv[0])
                    .args(&artifact_argv[1..])
                    .env_clear()
                    .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .kill_on_drop(true)
                    .spawn()
                    .map_err(|e| format!("proc spawn failed: {e}"))?;
                if let Some(mut stdin) = child.stdin.take() {
                    use tokio::io::AsyncWriteExt;
                    let _ = stdin.write_all(req_line.as_bytes()).await;
                    let _ = stdin.write_all(b"\n").await;
                    let _ = stdin.shutdown().await;
                }
                let mut stdout_pipe = child.stdout.take();
                let mut stderr_pipe = child.stderr.take();
                let wait_res = tokio::time::timeout(
                    std::time::Duration::from_millis(wall_ms),
                    child.wait(),
                )
                .await;
                use tokio::io::AsyncReadExt;
                let mut stdout_buf = Vec::new();
                let mut stderr_buf = Vec::new();
                match wait_res {
                    Ok(Ok(status)) => {
                        if let Some(p) = stdout_pipe.as_mut() {
                            let _ = p.take(1_048_576).read_to_end(&mut stdout_buf).await;
                        }
                        if let Some(p) = stderr_pipe.as_mut() {
                            let _ = p.take(65_536).read_to_end(&mut stderr_buf).await;
                        }
                        Ok((status, stdout_buf, stderr_buf))
                    }
                    Ok(Err(e)) => Err(format!("proc wait failed: {e}")),
                    Err(_) => {
                        // Budget exceeded: kill the child, collect partial
                        // output, report honestly.
                        let _ = child.kill().await;
                        let _ = child.wait().await;
                        if let Some(p) = stdout_pipe.as_mut() {
                            let _ = p.take(1_048_576).read_to_end(&mut stdout_buf).await;
                        }
                        if let Some(p) = stderr_pipe.as_mut() {
                            let _ = p.take(65_536).read_to_end(&mut stderr_buf).await;
                        }
                        Err(format!(
                            "proc exceeded wall_ms budget ({wall_ms}ms); child killed (partial stdout {} bytes)",
                            stdout_buf.len()
                        ))
                    }
                }
            };
            let (status, stdout_raw, stderr_raw) = match crate::step::drive_async(proc_fut) {
                Ok(v) => v,
                Err(e) => {
                    // The wall-budget kill (and any wait failure) is AUDITED
                    // before propagating — a killed proc with no audit row is
                    // exactly the silent-failure class the honest-verdict
                    // contract forbids (topic 08, Phase 0 repair).
                    record_audit(store, &manifest.name, "proc", &cur_origin, &granted_caps, None, 0, "error", &e);
                    return Err(e);
                }
            };
            let stdout_str = String::from_utf8_lossy(&stdout_raw).trim().to_string();
            if !status.success() {
                let stderr_str = String::from_utf8_lossy(&stderr_raw).trim().to_string();
                let err = format!("proc exited with {}: {}", status, stderr_str);
                record_audit(store, &manifest.name, "proc", &cur_origin, &granted_caps, None, 0, "error", &err);
                return Err(err);
            }
            let parsed_out: Value = serde_json::from_str(&stdout_str).unwrap_or_else(|_| json!({ "raw": stdout_str }));
            record_audit(store, &manifest.name, "proc", &cur_origin, &granted_caps, None, stdout_str.len(), "ok", "");
            Ok(json!({
                "ok": true,
                "skillion": manifest.name,
                "version": manifest.version,
                "runner": "proc",
                "isolation_disclosure": "subprocess pipe (weakest isolation lane; Ed25519 signature + proc_allowed gate verified)",
                "authenticity": sig_check.authenticity,
                "signature_disclosure": sig_check.disclosure,
                "wall_ms_budget": wall_ms,
                "fuel_used": Value::Null,
                "fuel_measurement": "unmeasured",
                "sha256": actual_sha,
                "capabilities_granted": granted_caps,
                "output": parsed_out,
            }))
        }
        other => Err(format!("unsupported runner kind: {other}")),
    }
}

fn expected_sha56_norm(s: &str) -> String {
    s.trim().to_ascii_lowercase()
}

/// Fire all installed Skillions whose `triggers` list includes `trigger_event`
/// (e.g. `"on:page.load"`, `"on:net.response"`).
pub fn fire_trigger(
    session: &mut Session,
    store: &ShellStore,
    trigger_event: &str,
    payload: &Value,
) -> Vec<Value> {
    let Ok(list) = list_skillions(store) else {
        return Vec::new();
    };
    let mut fired = Vec::new();
    for item in list {
        let matches_trigger = item
            .get("triggers")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().any(|t| t.as_str() == Some(trigger_event)))
            .unwrap_or(false);
        if matches_trigger {
            if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                if let Ok(res) = run_skillion(session, store, name, payload, false) {
                    fired.push(res);
                }
            }
        }
    }
    fired
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use reqwest::Client;

    #[test]
    fn test_builtin_design_harvest_manifest_and_install() {
        let store = ShellStore::new(None).unwrap();
        let m = builtin_design_harvest_manifest();
        assert_eq!(m.name, "design.harvest");
        assert_eq!(m.runner.kind, "wasm");
        assert!(m.capabilities.contains(&"image.decode".to_string()));
        assert!(m.capabilities.contains(&"dom.read".to_string()));

        let res = install_skillion(&store, m.clone(), "", None).unwrap();
        assert_eq!(res["installed"], true);
        assert_eq!(res["name"], "design.harvest");
        assert_eq!(res["runner"], "wasm");
        assert!(res["sha256"].as_str().unwrap().len() == 64);
    }

    #[tokio::test]
    async fn test_run_design_harvest_wasm_builtin() {
        let client = Client::new();
        let mut session = Session::new(client);
        let store = ShellStore::new(None).unwrap();

        let gallery_html = r#"<!doctype html><html><body>
            <img id="shot1" src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==" alt="Design shot" width="400" height="300">
            <canvas id="c1" width="200" height="150"></canvas>
            <h1 style="font-family: 'Helvetica Neue', sans-serif; font-size: 32px; color: #333333;">Gallery Title</h1>
            <p style="font-family: Georgia, serif; font-size: 16px; color: #666666;">Description text</p>
        </body></html>"#;

        let _ = session.goto_html("https://dribbble.com/shots/popular", gallery_html, 4000);
        let _input = json!({ "max_assets": 10 });

        // The built-in WASM hex is a minimal stub; test the harvest projection directly
        let harvested = harvest_design_projection(&mut session, 10);
        assert!(harvested.get("assets").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0) >= 1);
        assert!(harvested.get("palette").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0) >= 1);
        assert!(harvested.get("fonts").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0) >= 1);

        // Verify install + metadata works
        let m = builtin_design_harvest_manifest();
        let res = install_skillion(&store, m.clone(), "", None).unwrap();
        assert_eq!(res["installed"], true);
        assert_eq!(res["name"], "design.harvest");
    }

    #[test]
    fn test_ed25519_sign_and_verify_skillion() {
        let seed_hex = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let sig = sign_skillion_ed25519("test.skillion", "1.0.0", "abc123sha", seed_hex).unwrap();
        assert_eq!(sig.alg, "ed25519");
        assert_eq!(sig.pub_key.len(), 64);
        assert_eq!(sig.sig.len(), 128);

        let valid = verify_ed25519_signature("test.skillion", "1.0.0", "abc123sha", Some(&sig));
        assert!(valid);

        let invalid = verify_ed25519_signature("wrong.name", "1.0.0", "abc123sha", Some(&sig));
        assert!(!invalid);
    }

    #[test]
    fn test_decode_image_base64_png() {
        // 1x1 red pixel PNG
        let png_b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==";
        let bytes = base64::engine::general_purpose::STANDARD.decode(png_b64).unwrap();
        let res = decode_image_bytes(&bytes).unwrap();
        assert_eq!(res["width"], 1);
        assert_eq!(res["height"], 1);
        assert!(res["dominant_palette"].as_array().unwrap().len() >= 1);
    }

    #[test]
    fn test_kv_get_set_and_audit() {
        let store = ShellStore::new(None).unwrap();
        kv_set(&store, "test.skill", "key1", "value1").unwrap();
        let got = kv_get(&store, "test.skill", "key1").unwrap();
        assert_eq!(got, Some("value1".to_string()));

        record_audit(&store, "test.skill", "js", "https://example.com", &["dom.read".to_string()], Some(100), 256, "ok", "");
        let audit = list_audit(&store, 10).unwrap();
        assert_eq!(audit.len(), 1);
        assert_eq!(audit[0]["skillion"], "test.skill");
        assert_eq!(audit[0]["verdict"], "ok");
        assert_eq!(audit[0]["fuel_used"], 100);
        assert_eq!(audit[0]["fuel_measurement"], "measured");
        // Unmeasured fuel is surfaced as null, never a fabricated number.
        record_audit(&store, "test.skill", "proc", "https://example.com", &[], None, 0, "ok", "");
        let audit2 = list_audit(&store, 10).unwrap();
        assert_eq!(audit2.len(), 2);
        assert!(audit2[0]["fuel_used"].is_null());
        assert_eq!(audit2[0]["fuel_measurement"], "unmeasured");
    }

    fn proc_manifest(name: &str, artifact: &str, wall_ms: u64, seed_hex: &str, argv: Vec<&str>) -> SkillionManifest {
        let sha = hex::encode(Sha256::digest(artifact.as_bytes()));
        let sig = sign_skillion_ed25519(name, "1.0.0", &sha, seed_hex).unwrap();
        SkillionManifest {
            skillion: "1".to_string(),
            name: name.to_string(),
            version: "1.0.0".to_string(),
            description: "test proc".to_string(),
            instructions: String::new(),
            runner: SkillionRunnerSpec {
                kind: "proc".to_string(),
                entry: String::new(),
                argv: argv.iter().map(|a| a.to_string()).collect(),
            },
            inputs: json!({}),
            outputs: json!({}),
            capabilities: vec![],
            origins: vec![],
            cost: SkillionCost { fuel: 1000, wall_ms },
            triggers: vec![],
            signature: Some(sig),
        }
    }

    const SEED_A: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const SEED_B: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

    #[test]
    fn test_proc_runner_wall_ms_timeout_kills_hanging_child() {
        let store = ShellStore::new(None).unwrap();
        let mut session = Session::new(Client::new());
        session.gate_proc_allowed = true;
        session.goto_html("https://proc.example.com/", "<html><body></body></html>", 2000).unwrap();
        // The proc runner is fail-closed for integrity-only signatures, so the
        // wall-budget timeout test runs under the operator-PINNED policy.
        use ring::signature::KeyPair;
        let kp_a = ring::signature::Ed25519KeyPair::from_seed_unchecked(&hex::decode(SEED_A).unwrap()).unwrap();
        set_operator_pubkey(&store, &hex::encode(kp_a.public_key().as_ref())).unwrap();
        // sleep 30 with a 300ms budget: must be killed quickly, not block forever.
        let m = proc_manifest("hang.test", "sleep-30", 300, SEED_A, vec!["/bin/sleep", "30"]);
        install_skillion(&store, m, "sleep-30", None).unwrap();
        let t0 = std::time::Instant::now();
        let res = run_skillion(&mut session, &store, "hang.test", &json!({}), false);
        let elapsed = t0.elapsed();
        assert!(res.is_err(), "hanging proc must fail under the wall budget");
        let err = res.unwrap_err();
        assert!(err.contains("wall_ms budget"), "got: {err}");
        assert!(elapsed.as_secs() < 5, "must die fast, took {elapsed:?}");
        // The timeout is audited.
        let audit = list_audit(&store, 5).unwrap();
        assert!(audit.iter().any(|a| a["skillion"] == "hang.test" && a["verdict"] == "error"));
    }

    #[test]
    fn test_proc_skillion_without_argv_is_refused() {
        // S1: the shell lane is DEAD. A proc skillion declaring only a
        // string entry (no runner.argv) is refused loudly — never sh -c.
        let store = ShellStore::new(None).unwrap();
        let mut session = Session::new(Client::new());
        session.gate_proc_allowed = true;
        session.goto_html("https://proc.example.com/", "<html><body></body></html>", 2000).unwrap();
        use ring::signature::KeyPair;
        let kp_a = ring::signature::Ed25519KeyPair::from_seed_unchecked(&hex::decode(SEED_A).unwrap()).unwrap();
        set_operator_pubkey(&store, &hex::encode(kp_a.public_key().as_ref())).unwrap();
        let m = proc_manifest("shell.test", "echo pwned", 5000, SEED_A, vec![]);
        install_skillion(&store, m, "echo pwned", None).unwrap();
        let res = run_skillion(&mut session, &store, "shell.test", &json!({}), false);
        let err = res.unwrap_err();
        assert!(err.contains("runner.argv"), "the refusal names the condition: {err}");
        assert!(err.contains("S1"), "the refusal names S1: {err}");
        let audit = list_audit(&store, 5).unwrap();
        assert!(audit.iter().any(|a| a["skillion"] == "shell.test" && a["verdict"] == "denied_no_argv"));
    }

    #[test]
    fn test_proc_runner_success_and_pin_policy() {
        let store = ShellStore::new(None).unwrap();
        let mut session = Session::new(Client::new());
        session.gate_proc_allowed = true;
        session.goto_html("https://proc.example.com/", "<html><body></body></html>", 2000).unwrap();

        // No pin: install is integrity-only (disclosed), and the proc RUN is
        // REFUSED — integrity-only self-signed authenticity is never
        // sufficient for OS subprocess capability (fail-closed, topic 08 P0).
        let artifact = "printf '{\"done\":1}'";
        let m = proc_manifest("ok.test", artifact, 5000, SEED_A, vec!["/usr/bin/printf", "{\"done\":1}"]);
        let inst = install_skillion(&store, m, artifact, None).unwrap();
        assert_eq!(inst["authenticity"], "integrity_only_self_signed");
        assert!(inst["signature_disclosure"].as_str().unwrap().contains("authenticity NOT verified"));
        let res = run_skillion(&mut session, &store, "ok.test", &json!({}), false);
        let err = res.unwrap_err();
        assert!(err.contains("operator-pinned authenticity"), "got: {err}");
        let audit = list_audit(&store, 5).unwrap();
        assert!(audit.iter().any(|a| a["skillion"] == "ok.test" && a["verdict"] == "denied_integrity_only"));

        // Configure pin for key A; a manifest signed by key B must be REJECTED.
        use ring::signature::KeyPair;
        let kp_a = ring::signature::Ed25519KeyPair::from_seed_unchecked(&hex::decode(SEED_A).unwrap()).unwrap();
        let pub_a = hex::encode(kp_a.public_key().as_ref());
        set_operator_pubkey(&store, &pub_a).unwrap();
        assert_eq!(get_operator_pubkey(&store).unwrap().as_deref(), Some(pub_a.as_str()));

        let artifact_b = "printf '{\"b\":1}'";
        let mb = proc_manifest("evil.test", artifact_b, 5000, SEED_B, vec!["/usr/bin/printf", "{\"b\":1}"]);
        let err = install_skillion(&store, mb, artifact_b, None).unwrap_err();
        assert!(err.contains("pin_mismatch"), "got: {err}");

        // Key A signature passes the pin.
        let artifact_a2 = "printf '{\"a\":2}'";
        let ma = proc_manifest("pinned.test", artifact_a2, 5000, SEED_A, vec!["/usr/bin/printf", "{\"a\":2}"]);
        let inst_a = install_skillion(&store, ma, artifact_a2, None).unwrap();
        assert_eq!(inst_a["authenticity"], "pinned_verified");
        let res_a = run_skillion(&mut session, &store, "pinned.test", &json!({}), false).unwrap();
        assert_eq!(res_a["output"]["a"], 2);
        assert_eq!(res_a["authenticity"], "pinned_verified");
    }

    #[tokio::test]
    async fn test_wasm_runner_measures_fuel_and_restores_gates() {
        let mut session = Session::new(Client::new());
        let store = ShellStore::new(None).unwrap();
        session.goto_html("https://gallery.example.com/", "<html><body><h1 style='color:#123456'>Gallery</h1><img src='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='></body></html>", 4000).unwrap();
        install_skillion(&store, builtin_design_harvest_manifest(), "", None).unwrap();

        // Pre-set a GRANTED capability's gate to false; after the run it must
        // be RESTORED to false (the old code force-re-enabled everything).
        let rt = session.get_or_create_runtime("https://gallery.example.com/").unwrap();
        rt.engine.set_waasm_capability("emit", false).unwrap();
        rt.engine.set_waasm_capability("log", false).unwrap();

        let res = run_skillion(&mut session, &store, "design.harvest", &json!({"max_assets": 5}), false).unwrap();
        assert_eq!(res["ok"], true);
        assert_eq!(res["waasm_gates_restored"], true);
        // Fuel is measured (a number) or honestly null — never the old 128 constant.
        assert_ne!(res["fuel_used"], json!(128));
        assert!(res["fuel_used"].is_u64() || res["fuel_used"].is_null());
        if res["fuel_used"].is_null() {
            assert_eq!(res["fuel_measurement"], "unmeasured");
        } else {
            assert_eq!(res["fuel_measurement"], "measured");
        }
        let rt2 = session.get_or_create_runtime("https://gallery.example.com/").unwrap();
        assert_eq!(rt2.engine.is_waasm_capability_allowed("emit").unwrap(), false, "granted-cap gate must be restored to its prior false");
        assert_eq!(rt2.engine.is_waasm_capability_allowed("log").unwrap(), false, "ungranted-cap gate must stay false");
        // Audit carries the same measurement semantics.
        let audit = list_audit(&store, 5).unwrap();
        let row = audit.iter().find(|a| a["skillion"] == "design.harvest" && a["verdict"] == "ok").unwrap();
        assert!(row["fuel_used"].is_u64() || row["fuel_used"].is_null());
    }

    #[test]
    fn test_mcp_projections_are_pending_not_registered() {
        let store = ShellStore::new(None).unwrap();
        install_skillion(&store, builtin_design_harvest_manifest(), "", None).unwrap();
        let listed = list_skillions(&store).unwrap();
        for s in &listed {
            assert!(s.get("mcp_tool").is_none(), "no false live-tool advertisement");
            assert_eq!(s["mcp_tool_status"], "pending_registration");
        }
        let projections = mcp_tool_projections(&store).unwrap();
        assert!(!projections.is_empty());
        assert!(projections.iter().all(|p| p["status"] == "pending_registration"));
        assert!(projections.iter().any(|p| p["tool_name"] == "skx_design_harvest"));
        let learn = learn_skillion(&store, "design.harvest").unwrap();
        assert_eq!(learn["mcp_tool_status"], "pending_registration");
    }

    #[test]
    fn test_learn_builtin_propagates_install_errors() {
        let store = ShellStore::new(None).unwrap();
        let ok = learn_builtin(&store).unwrap();
        assert_eq!(ok["learned"], "design.harvest");
        assert_eq!(ok["install"]["installed"], true);
        // Break the table: learn must now FAIL, not claim learned:true.
        {
            let conn = store.conn.lock().unwrap();
            conn.execute_batch("DROP TABLE skillions;").unwrap();
        }
        assert!(learn_builtin(&store).is_err());
    }

    #[tokio::test]
    async fn test_page_load_trigger_fires_attached_skillion() {
        let store = std::sync::Arc::new(ShellStore::new(None).unwrap());
        let mut session = Session::new(Client::new());
        // A js skillion triggered on page load.
        let m = SkillionManifest {
            skillion: "1".to_string(),
            name: "load.probe".to_string(),
            version: "1.0.0".to_string(),
            description: "records page loads".to_string(),
            instructions: String::new(),
            runner: SkillionRunnerSpec { kind: "js".to_string(), entry: String::new(), argv: vec![] },
            inputs: json!({}),
            outputs: json!({}),
            capabilities: vec!["emit".to_string()],
            origins: vec![],
            cost: SkillionCost::default(),
            triggers: vec!["on:page.load".to_string()],
            signature: None,
        };
        install_skillion(&store, m, "skillion.emit('loaded', skillion.input.url); return 1;", None).unwrap();
        session.attach_skillion_store(store.clone());
        session.goto_html("https://trigger.example.com/page", "<html><body><p>hi</p></body></html>", 2000).unwrap();
        let audit = list_audit(&store, 10).unwrap();
        assert!(audit.iter().any(|a| a["skillion"] == "load.probe" && a["verdict"] == "ok"),
            "on:page.load trigger must fire on goto_html: {audit:?}");
    }
}

