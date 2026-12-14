//! Diagnostic probe: what the parity lane ACTUALLY puts on the wire.
//!
//! Two firings against tls.peet.ws (the echo):
//!  1. the bare profile client (wreq-util's implicit headers, its own order),
//!  2. the engine-style dispatch (navigate_headers + one .header() per
//!     entry, exactly like network.rs's parity loop).
//!
//! Prints both echoed HEADERS frames so the wire order is inspectable
//! without guessing through net.search excerpts.

#[cfg(feature = "tls-parity")]
fn main() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("probe runtime");
    rt.block_on(async {
        let client = dosh_browser_core::parity::parity::client().expect("parity client");

        // --- Firing 1: bare profile client ---
        let resp = client
            .get("https://tls.peet.ws/api/all")
            .send()
            .await
            .expect("bare probe request");
        let body = resp.text().await.expect("bare probe body");
        print_frames("BARE PROFILE CLIENT", &body);

        // --- Firing 2: engine-style explicit headers ---
        let mut hop_headers = dosh_browser_core::fetch::navigate_headers("https://tls.peet.ws/api/all");
        hop_headers.insert(
            "user-agent",
            reqwest::header::HeaderValue::from_static(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/146.0.0.0 Safari/537.36",
            ),
        );
        hop_headers.insert(
            reqwest::header::HeaderName::from_lowercase(b"accept-encoding").unwrap(),
            reqwest::header::HeaderValue::from_static("gzip, deflate, br, zstd"),
        );
        let mut builder = client.get("https://tls.peet.ws/api/all");
        builder = builder.orig_headers(dosh_browser_core::parity::parity::chrome146_header_order());
        for (hk, hv) in hop_headers.iter() {
            builder = builder.header(hk.clone(), hv.clone());
        }
        let resp2 = builder.send().await.expect("engine-style probe request");
        let body2 = resp2.text().await.expect("engine-style probe body");
        print_frames("ENGINE-STYLE DISPATCH", &body2);
    });
}

#[cfg(feature = "tls-parity")]
fn print_frames(label: &str, body: &str) {
    let v: serde_json::Value = serde_json::from_str(body).expect("probe json");
    let frames = &v["http2"]["sent_frames"];
    println!("=== {label} ===");
    if let Some(arr) = frames.as_array() {
        for f in arr {
            if f["frame_type"] == "HEADERS" {
                if let Some(hdrs) = f["headers"].as_array() {
                    for h in hdrs {
                        println!("  {}", h.as_str().unwrap_or("?"));
                    }
                }
            }
        }
    }
    let ja4 = v["tls"]["ja4"].as_str().unwrap_or("?");
    println!("  ja4: {ja4}");
    let h2 = v["http2"]["akamai_fingerprint"].as_str().unwrap_or("?");
    println!("  h2fp: {h2}");
    println!();
}

#[cfg(not(feature = "tls-parity"))]
fn main() {
    eprintln!("build with --features tls-parity");
}
