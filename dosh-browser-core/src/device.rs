use sha2::{Digest, Sha256};
use serde::{Deserialize, Serialize};
use std::process::Command;
use std::sync::OnceLock;

pub const UNKNOWN: &str = "unknown";

static GPU_CACHE: OnceLock<(String, String)> = OnceLock::new();

/// (renderer, vendor) as Chrome reports them for THIS host's GPU.
///
/// Cloudflare's widget VM collects the graphics vendor/renderer through
/// WEBGL_debug_renderer_info as part of its environment fingerprint, and it
/// reads them as strings. A placeholder like "ANGLE (Apple, Metal)" does not
/// have the shape a real Chrome produces on this host, and an environment
/// assertion that branches on that string leaves the VM's state wrong far
/// downstream. So detect the real GPU and format it the way Chrome does
/// rather than inventing a value: the hardware reported is hardware this
/// machine actually has.
pub fn host_gpu() -> (String, String) {
    GPU_CACHE.get_or_init(detect_gpu).clone()
}

fn detect_gpu() -> (String, String) {
    if let Some(model) = macos_gpu_model() {
        let lower = model.to_lowercase();
        let (family, vendor) = if lower.contains("apple") {
            ("Apple", "Google Inc. (Apple)")
        } else if lower.contains("intel") {
            ("Intel", "Google Inc. (Intel)")
        } else if lower.contains("amd") || lower.contains("radeon") {
            ("AMD", "Google Inc. (AMD)")
        } else {
            ("Apple", "Google Inc. (Apple)")
        };
        return (
            format!("ANGLE ({}, ANGLE Metal Renderer: {}, Unspecified Version)", family, model),
            vendor.to_string(),
        );
    }
    if let Some(pair) = linux_gpu() {
        return pair;
    }
    // Nothing detectable: keep the previous generic value rather than
    // fabricating a specific GPU this machine may not have.
    ("ANGLE (Apple, Metal)".to_string(), "Google Inc. (Apple)".to_string())
}

#[cfg(target_os = "macos")]
fn macos_gpu_model() -> Option<String> {
    let out = Command::new("system_profiler").arg("SPDisplaysDataType").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    for line in s.lines() {
        if let Some(rest) = line.trim().strip_prefix("Chipset Model:") {
            let model = rest.trim();
            if !model.is_empty() {
                return Some(model.to_string());
            }
        }
    }
    None
}

#[cfg(not(target_os = "macos"))]
fn macos_gpu_model() -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
fn linux_gpu() -> Option<(String, String)> {
    let out = Command::new("lspci").arg("-mm").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    for line in s.lines() {
        if !(line.contains("VGA") || line.contains("3D controller")) {
            continue;
        }
        let parts: Vec<&str> = line.split('"').collect();
        if parts.len() >= 5 {
            let vendor = parts[3];
            let device = parts[4];
            let short = vendor.split_whitespace().next().unwrap_or("Google");
            return Some((
                format!("ANGLE ({}, {}, D3D11)", short, device),
                format!("Google Inc. ({})", short),
            ));
        }
    }
    None
}

#[cfg(not(target_os = "linux"))]
fn linux_gpu() -> Option<(String, String)> {
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceProfile {
    pub platform: String,
    pub cpu_brand: String,
    pub cpu_count: usize,
    pub machine_model: String,
    pub gpu_renderer: String,
    pub gpu_vendor: String,
    pub is_virtual: bool,
    pub is_real_device: bool,
    pub host_profile_id: String,
}

impl Default for DeviceProfile {
    fn default() -> Self {
        Self {
            platform: "Darwin".to_string(),
            cpu_brand: "Apple M-Series".to_string(),
            cpu_count: 8,
            machine_model: "MacBookPro".to_string(),
            gpu_renderer: host_gpu().0,
            gpu_vendor: host_gpu().1,
            is_virtual: false,
            is_real_device: true,
            host_profile_id: String::new(),
        }
    }
}

pub fn detect_device_profile() -> DeviceProfile {
    let os = std::env::consts::OS;
    let mut cpu_brand = UNKNOWN.to_string();
    let mut machine_model = UNKNOWN.to_string();
    let mut is_virtual = false;

    if os == "macos" {
        if let Ok(out) = Command::new("sysctl").args(["-n", "machdep.cpu.brand_string"]).output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    cpu_brand = s;
                }
            }
        }
        if let Ok(out) = Command::new("sysctl").args(["-n", "hw.model"]).output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    machine_model = s;
                }
            }
        }
        if let Ok(out) = Command::new("sysctl").args(["-n", "kern.hv_vmm_present"]).output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                is_virtual = s == "1";
            }
        }
    }

    if cpu_brand == UNKNOWN {
        cpu_brand = if cfg!(target_arch = "aarch64") {
            "Apple M-Series".to_string()
        } else {
            "x86_64 Processor".to_string()
        };
    }

    if machine_model == UNKNOWN {
        machine_model = "MacBookPro".to_string();
    }

    let cpu_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(8);

    let platform_name = match os {
        "macos" => "Darwin",
        "linux" => "Linux",
        "windows" => "Windows",
        _ => "Unknown",
    };

    let mut hasher = Sha256::new();
    hasher.update(platform_name.as_bytes());
    hasher.update(cpu_brand.as_bytes());
    hasher.update(machine_model.as_bytes());
    hasher.update(&(cpu_count as u64).to_le_bytes());
    let host_profile_id = hex::encode(hasher.finalize());

    DeviceProfile {
        platform: platform_name.to_string(),
        cpu_brand,
        cpu_count,
        machine_model,
        gpu_renderer: host_gpu().0,
        gpu_vendor: host_gpu().1,
        is_virtual,
        is_real_device: !is_virtual,
        host_profile_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_device_profile() {
        let p = detect_device_profile();
        assert!(!p.platform.is_empty());
        assert!(!p.cpu_brand.is_empty());
        assert!(p.cpu_count > 0);
        assert!(!p.host_profile_id.is_empty());
    }
}

