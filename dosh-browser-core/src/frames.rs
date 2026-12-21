use reqwest::Client;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::tree::collect_iframes;
use crate::types::FrameInfo;

pub const MAX_FRAMES: usize = 16;
pub const MAX_FRAME_DEPTH: usize = 3;
pub const MAX_EXCERPT: usize = 4000;

const CHALLENGE_NEEDLES: &[&str] = &[
    "recaptcha",
    "hcaptcha",
    "h-captcha",
    "turnstile",
    "cf-challenge",
    "datadome",
];

/// Extract normalized scheme://host[:port] origin from a URL.
pub fn extract_origin(raw_url: &str) -> String {
    if let Ok(parsed) = Url::parse(raw_url) {
        let scheme = parsed.scheme().to_lowercase();
        if scheme.is_empty() {
            return String::new();
        }
        let Some(host) = parsed.host_str() else {
            return String::new();
        };
        let host = host.to_lowercase();
        let port = parsed.port();
        let port = match (scheme.as_str(), port) {
            ("http", Some(80)) => None,
            ("https", Some(443)) => None,
            (_, p) => p,
        };
        if let Some(p) = port {
            format!("{}://{}:{}", scheme, host, p)
        } else {
            format!("{}://{}", scheme, host)
        }
    } else {
        String::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameDocument {
    pub ref_id: String,
    pub parent_ref: String,
    pub url: String,
    pub title: String,
    pub name: String,
    pub depth: usize,
    pub status: u16,
    pub content_type: String,
    pub html: String,
    pub error: String,
    pub origin_url: String,
    pub seed_src: String,
    pub seed_srcdoc: String,
    pub delivered_count: usize,
}

impl Default for FrameDocument {
    fn default() -> Self {
        Self {
            ref_id: String::new(),
            parent_ref: String::new(),
            url: String::new(),
            title: String::new(),
            name: String::new(),
            depth: 1,
            status: 0,
            content_type: String::new(),
            html: String::new(),
            error: String::new(),
            origin_url: String::new(),
            seed_src: String::new(),
            seed_srcdoc: String::new(),
            delivered_count: 0,
        }
    }
}

impl FrameDocument {
    pub fn is_challenge(&self) -> bool {
        let blob = format!("{} {} {}", self.url, self.title, self.html).to_lowercase();
        CHALLENGE_NEEDLES.iter().any(|&n| blob.contains(n))
    }

    pub fn to_info(&self) -> FrameInfo {
        let excerpt = self
            .html
            .split_whitespace()
            .collect::<Vec<&str>>()
            .join(" ");
        let excerpt = if excerpt.chars().count() > MAX_EXCERPT {
            excerpt.chars().take(MAX_EXCERPT).collect::<String>()
        } else {
            excerpt
        };

        FrameInfo {
            ref_id: self.ref_id.clone(),
            url: self.url.clone(),
            title: self.title.clone(),
            name: self.name.clone(),
            status: self.status as i64,
            depth: self.depth as i64,
            content_type: self.content_type.clone(),
            challenge: self.is_challenge(),
            error: self.error.clone(),
            html_excerpt: excerpt,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameSeed {
    pub parent_ref: String,
    pub parent_url: String,
    pub depth: usize,
    pub src: String,
    pub srcdoc: String,
    pub title: String,
    pub name: String,
}

pub fn discover_seeds(
    html: &str,
    parent_url: &str,
    parent_ref: &str,
    depth: usize,
) -> Vec<FrameSeed> {
    let iframes = collect_iframes(html);
    iframes
        .into_iter()
        .map(|item| FrameSeed {
            parent_ref: parent_ref.to_string(),
            parent_url: parent_url.to_string(),
            depth,
            src: item.src,
            srcdoc: item.srcdoc,
            title: item.title,
            name: item.name,
        })
        .collect()
}

/// Fetch and load frame documents for all discovered frame seeds up to max_frames limit.
pub async fn load_frames(
    client: &Client,
    seeds: &[FrameSeed],
    max_frames: usize,
) -> Vec<FrameDocument> {
    let mut docs = Vec::new();
    let limit = seeds.len().min(max_frames).min(MAX_FRAMES);

    for (i, seed) in seeds.iter().take(limit).enumerate() {
        let ref_id = format!("frame-{}", i + 1);
        if !seed.srcdoc.is_empty() {
            docs.push(FrameDocument {
                ref_id,
                parent_ref: seed.parent_ref.clone(),
                url: format!("about:srcdoc#{}", i + 1),
                title: seed.title.clone(),
                name: seed.name.clone(),
                depth: seed.depth,
                status: 200,
                content_type: "text/html".to_string(),
                html: seed.srcdoc.clone(),
                error: String::new(),
                origin_url: seed.parent_url.clone(),
                seed_src: seed.src.clone(),
                seed_srcdoc: seed.srcdoc.clone(),
                delivered_count: 0,
            });
            continue;
        }

        if seed.src.is_empty() || seed.src.starts_with("javascript:") {
            continue;
        }

        let resolved_url = match Url::parse(&seed.parent_url) {
            Ok(base) => base.join(&seed.src).map(|u| u.to_string()).unwrap_or_else(|_| seed.src.clone()),
            Err(_) => seed.src.clone(),
        };

        match crate::fetch::fetch(client, &resolved_url, "GET", None, "{}", 4_000_000).await {
            Ok(res) => {
                docs.push(FrameDocument {
                    ref_id,
                    parent_ref: seed.parent_ref.clone(),
                    url: res.final_url,
                    title: seed.title.clone(),
                    name: seed.name.clone(),
                    depth: seed.depth,
                    status: res.status,
                    content_type: res.content_type,
                    html: res.body,
                    error: String::new(),
                    origin_url: resolved_url,
                    seed_src: seed.src.clone(),
                    seed_srcdoc: String::new(),
                    delivered_count: 0,
                });
            }
            Err(e) => {
                docs.push(FrameDocument {
                    ref_id,
                    parent_ref: seed.parent_ref.clone(),
                    url: resolved_url.clone(),
                    title: seed.title.clone(),
                    name: seed.name.clone(),
                    depth: seed.depth,
                    status: 0,
                    content_type: String::new(),
                    html: String::new(),
                    error: e.to_string(),
                    origin_url: resolved_url,
                    seed_src: seed.src.clone(),
                    seed_srcdoc: String::new(),
                    delivered_count: 0,
                });
            }
        }
    }

    docs
}

/// TEMPORARY DIAGNOSTIC (revert with the WR_CF_GUARD_LOG hook): rewrite the
/// bare `if(!X(Y))throw new TypeError` type-guards of a challenge document so
/// the operand is logged the moment one fires. The Cloudflare widget VM
/// throws one such bare TypeError whose operand has never been observed;
/// this names it.
pub fn instrument_guard_sites(html: &str) -> String {
    if !html.contains("throw new TypeError") {
        return html.to_string();
    }
    let needle = "throw new TypeError";
    let mut out = String::with_capacity(html.len() + 16384);
    let mut i = 0usize;
    while i < html.len() {
        if html[i..].starts_with(needle) {
            // Backward window: extract the operand when the guard has the
            // `if(!X(args))` shape. ALWAYS log the stack; only evaluate the
            // operand when it is a simple identifier (a literal "-" would be
            // a syntax error).
            let start = i.saturating_sub(200);
            let window = &html[start..i];
            let mut operand = String::new();
            let mut fname = String::from("-");
            let mut args = String::from("-");
            if let Some(p) = window.rfind("if(!") {
                let after = &window[p + 4..];
                if let Some(op_paren) = after.find('(') {
                    let f2 = &after[..op_paren];
                    if !f2.is_empty() && f2.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') {
                        if let Some(close) = after[op_paren..].find(')') {
                            fname = f2.to_string();
                            args = after[op_paren + 1..op_paren + close].to_string();
                            let last = args.rsplit(',').next().unwrap_or("").trim();
                            if !last.is_empty() && last.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') {
                                operand = last.to_string();
                            }
                        }
                    }
                }
            }
            // A bare throw inside `if(..)throw new TypeError;else ...` cannot be
            // wrapped in a block (the trailing `;else` would orphan). Skip those.
            let tail = html[i + needle.len()..].trim_start();
            let skip = tail.starts_with(";else") || tail.starts_with("else");
            let ins = if skip {
                needle.to_string()
            } else if operand.is_empty() {
                "{globalThis.__GL=globalThis.__GL||[];globalThis.__GL.push({fn:0,st:String(new Error().stack).slice(0,700)});throw new TypeError}".to_string()
            } else {
                let opn = operand.as_str();
                let fnm = fname.as_str();
                format!(
                    "{{globalThis.__GL=globalThis.__GL||[];globalThis.__GL.push({{fn:1,fname:\"{fnm}\",op:\"{opn}\",tv:typeof {opn},v:String({opn}).slice(0,200),st:String(new Error().stack).slice(0,700)}});throw new TypeError}}"
                )
            };
            out.push_str(&ins);
            i += needle.len();
            continue;
        }
        let b = html.as_bytes()[i];
        let ch_len = if b < 0x80 { 1 } else if b >> 5 == 0b110 { 2 } else if b >> 4 == 0b1110 { 3 } else { 4 };
        let end = (i + ch_len).min(html.len());
        out.push_str(&html[i..end]);
        i = end;
    }
    out
}

/// Fetch and load frame documents through the central NetworkEngine (SSRF, rules, ledger).
pub async fn load_frames_with_network(
    network: &crate::network::NetworkEngine,
    seeds: &[FrameSeed],
    max_frames: usize,
) -> Vec<FrameDocument> {
    let mut docs = Vec::new();
    let limit = seeds.len().min(max_frames).min(MAX_FRAMES);

    for (i, seed) in seeds.iter().take(limit).enumerate() {
        let ref_id = format!("frame-{}", i + 1);
        if !seed.srcdoc.is_empty() {
            docs.push(FrameDocument {
                ref_id,
                parent_ref: seed.parent_ref.clone(),
                url: format!("about:srcdoc#{}", i + 1),
                title: seed.title.clone(),
                name: seed.name.clone(),
                depth: seed.depth,
                status: 200,
                content_type: "text/html".to_string(),
                html: seed.srcdoc.clone(),
                error: String::new(),
                origin_url: seed.parent_url.clone(),
                seed_src: seed.src.clone(),
                seed_srcdoc: seed.srcdoc.clone(),
                delivered_count: 0,
            });
            continue;
        }

        if seed.src.is_empty() || seed.src.starts_with("javascript:") {
            continue;
        }

        let resolved_url = match Url::parse(&seed.parent_url) {
            Ok(base) => base.join(&seed.src).map(|u| u.to_string()).unwrap_or_else(|_| seed.src.clone()),
            Err(_) => seed.src.clone(),
        };

        let mut req = crate::network::NetworkRequest::new(&resolved_url);
        req.caused_by = Some("iframe_seed".to_string());
        req.is_subresource = true;
        // An iframe document load is a NAVIGATION, not a CORS fetch: real
        // browsers load cross-origin frame documents (every captcha/embed
        // widget) without Access-Control-Allow-Origin. The CORS gate is
        // skipped for navigations; SSRF/mixed-content/trackers still apply.
        req.is_navigation = true;
        if !seed.parent_url.is_empty() {
            req.client_origin = Some(extract_origin(&seed.parent_url));
        }

        match network.fetch(req).await {
            Ok(res) => {
                // TEMPORARY DIAGNOSTIC (env-gated, revert after the trace):
                // instrument the LIVE widget document's bare type-guards so
                // the operand that fails `typeof === "function"` is logged at
                // the throw. Only applies when WR_CF_GUARD_LOG is set.
                let body_out = if std::env::var("WR_CF_GUARD_LOG").is_ok()
                    && resolved_url.contains("challenges.cloudflare.com/cdn-cgi/challenge-platform")
                {
                    let patched = crate::frames::instrument_guard_sites(&res.body);
                    let _ = std::fs::write(format!("/tmp/live_widget_doc_{}.html", std::process::id()), &patched);
                    patched
                } else {
                    res.body.clone()
                };
                docs.push(FrameDocument {
                    ref_id,
                    parent_ref: seed.parent_ref.clone(),
                    url: res.final_url,
                    title: seed.title.clone(),
                    name: seed.name.clone(),
                    depth: seed.depth,
                    status: res.status,
                    content_type: res.content_type,
                    html: body_out,
                    error: String::new(),
                    origin_url: resolved_url,
                    seed_src: seed.src.clone(),
                    seed_srcdoc: String::new(),
                    delivered_count: 0,
                });
            }
            Err(e) => {
                docs.push(FrameDocument {
                    ref_id,
                    parent_ref: seed.parent_ref.clone(),
                    url: resolved_url.clone(),
                    title: seed.title.clone(),
                    name: seed.name.clone(),
                    depth: seed.depth,
                    status: 0,
                    content_type: String::new(),
                    html: String::new(),
                    error: e.to_string(),
                    origin_url: resolved_url,
                    seed_src: seed.src.clone(),
                    seed_srcdoc: String::new(),
                    delivered_count: 0,
                });
            }
        }
    }

    docs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_origin() {
        assert_eq!(extract_origin("https://example.com/page?x=1"), "https://example.com");
        assert_eq!(extract_origin("http://example.com:8080/foo"), "http://example.com:8080");
        assert_eq!(extract_origin("https://example.com:443/bar"), "https://example.com");
        assert_eq!(extract_origin("http://example.com:80/bar"), "http://example.com");
        assert_eq!(extract_origin("not a url"), "");
    }

    #[test]
    fn test_discover_seeds() {
        let html = r#"
            <html><body>
                <iframe src="/child1" title="Child One" name="frame1"></iframe>
                <iframe srcdoc="<p>Inline child</p>" name="frame2"></iframe>
            </body></html>
        "#;
        let seeds = discover_seeds(html, "https://parent.test", "", 1);
        assert_eq!(seeds.len(), 2);
        assert_eq!(seeds[0].src, "/child1");
        assert_eq!(seeds[0].title, "Child One");
        assert_eq!(seeds[1].srcdoc, "<p>Inline child</p>");
        assert_eq!(seeds[1].name, "frame2");
    }

    #[test]
    fn test_frame_document_challenge_detection() {
        let mut doc = FrameDocument::default();
        doc.url = "https://www.google.com/recaptcha/api2/anchor".to_string();
        assert!(doc.is_challenge());

        doc.url = "https://example.com".to_string();
        assert!(!doc.is_challenge());
        doc.html = "<div>Checking cf-challenge tokens</div>".to_string();
        assert!(doc.is_challenge());
    }
}
