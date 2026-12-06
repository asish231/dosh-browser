//! `sdk.rs` — Site-as-SDK Compiler.
//!
//! Implements §5.6 "Mode-Derived Inventions" from `AGENTIC-NATIVE-CAPABILITY-MAP.md`:
//! Catalog endpoint↔schema pairs from `net.apis` traffic and compile typed callable tools
//! (`site.search(query)`, `site.login(credentials)`) that replay with live session cookies/auth.
//!
//! Honesty contract:
//! - Compilation uses the SAME API predicate as `net.apis`
//!   (`telemetry::is_api_record`) over the sources the Rust transport actually
//!   records ("network"/"runtime"/"cache"), never the imaginary "fetch"/"xhr"
//!   sources. Operator block/mock records are excluded and counted.
//! - `call_sdk_endpoint` performs a REAL request through the session's
//!   NetworkEngine (live cookie jar, SSRF/CORS/rate-limit pipeline) and returns
//!   the actual status/headers/body, capped with a `truncated` flag.

use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::session::Session;
use crate::shell::ShellStore;

/// Honest body cap for `sdk.call` responses (bytes). Oversize bodies are cut
/// at a char boundary and flagged; the total size is always reported.
pub const SDK_BODY_CAP: usize = 262_144;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdkEndpoint {
    pub name: String,
    pub origin: String,
    pub method: String,
    pub url_template: String,
    pub schema_json: String,
    pub created_at: f64,
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Infer a minimal JSON schema from a sample value.
fn infer_json_schema(val: &Value) -> Value {
    match val {
        Value::Null => json!({ "type": "null" }),
        Value::Bool(_) => json!({ "type": "boolean" }),
        Value::Number(n) => {
            if n.is_f64() {
                json!({ "type": "number" })
            } else {
                json!({ "type": "integer" })
            }
        }
        Value::String(_) => json!({ "type": "string" }),
        Value::Array(arr) => {
            let items = arr.first().map(infer_json_schema).unwrap_or_else(|| json!({}));
            json!({ "type": "array", "items": items })
        }
        Value::Object(obj) => {
            let mut props = serde_json::Map::new();
            for (k, v) in obj {
                props.insert(k.clone(), infer_json_schema(v));
            }
            json!({ "type": "object", "properties": props })
        }
    }
}

/// Catalog name for an endpoint: host-qualified so the SQLite PRIMARY KEY
/// (name) cannot silently collide across origins; non-GET methods suffix the
/// verb so GET/POST on one path stay distinct.
fn endpoint_name(origin: &str, method: &str, path: &str) -> String {
    let host = url::Url::parse(origin)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| origin.trim_start_matches("https://").trim_start_matches("http://").to_string());
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let base = if segments.is_empty() {
        "root".to_string()
    } else {
        segments.join("_")
    };
    let qualified = format!("{}.{}", host.replace('.', "_"), base);
    if method.eq_ignore_ascii_case("GET") {
        qualified
    } else {
        format!("{}_{}", qualified, method.to_lowercase())
    }
}

/// Extract API endpoints from NetworkLedger traffic and catalog them.
///
/// The source predicate matches what the Rust pipeline ACTUALLY records:
/// `telemetry::is_api_record` (the `net.apis` predicate) over real transport
/// records. `rule_block`/`rule_mock` records are operator-injected, not site
/// APIs — they are skipped and the skip count is reported.
pub fn compile_sdk_from_ledger(
    store: &ShellStore,
    session: &mut Session,
    origin_filter: Option<&str>,
) -> Result<Value, String> {
    let ledger = session.network_ledger.try_lock().map_err(|_| "ledger locked")?;
    let mut endpoint_map: HashMap<String, SdkEndpoint> = HashMap::new();
    let mut skipped_rules = 0usize;
    let mut skipped_non_api = 0usize;

    for record in ledger.records() {
        // Operator block/mock evidence is not a site API surface.
        if record.source == "rule_block" || record.source == "rule_mock" {
            skipped_rules += 1;
            continue;
        }
        if !crate::telemetry::is_api_record(record) {
            skipped_non_api += 1;
            continue;
        }
        let url = record.url.clone();
        let method = record.method.to_uppercase();
        let origin = crate::shell::get_origin(&url);
        if origin.is_empty() {
            continue;
        }
        if let Some(filter) = origin_filter {
            if origin != filter {
                continue;
            }
        }

        let path = url.split('?').next().unwrap_or(&url);
        let name = endpoint_name(&origin, &method, path);

        // Output schema from the captured (redacted) response body, if any.
        let output_schema = if let Some(body) = &record.response_body {
            if let Ok(v) = serde_json::from_str::<Value>(body) {
                infer_json_schema(&v)
            } else {
                json!({ "type": "object", "note": "response body was not JSON or not captured" })
            }
        } else {
            json!({ "type": "object", "note": "response body not captured (net.capture)" })
        };

        // Query params observed on the wire become the input schema. The
        // ledger sanitizes VALUES but keeps keys — keys are safe to catalog.
        let query_keys: Vec<String> = url::Url::parse(&url)
            .map(|u| u.query_pairs().map(|(k, _)| k.to_string()).collect())
            .unwrap_or_default();
        let mut input_props = serde_json::Map::new();
        for k in &query_keys {
            input_props.insert(k.clone(), json!({ "type": "string" }));
        }

        // Replay headers: cataloged request headers MINUS redacted values
        // (secrets are not recoverable from the public ledger; the live cookie
        // jar supplies cookie auth at call time).
        let replay_headers: HashMap<String, String> = record
            .request_headers
            .iter()
            .filter(|(_, v)| v.as_str() != crate::telemetry::REDACTED)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();

        let schema = json!({
            "input": { "type": "object", "properties": input_props },
            "output": output_schema,
            "method": method,
            "url_template": path.to_string(),
            "query_params": query_keys,
            "replay_headers": replay_headers,
            "replay_note": "GET args become query params; non-GET args become a JSON body (or args.body). Redacted catalog headers are omitted; live cookies ride the session jar.",
        });

        let key = format!("{}:{}:{}", origin, method, name);
        endpoint_map.entry(key).or_insert_with(|| SdkEndpoint {
            name: name.clone(),
            origin: origin.clone(),
            method: method.clone(),
            url_template: path.to_string(),
            schema_json: schema.to_string(),
            created_at: now_secs(),
        });
    }
    drop(ledger);

    // Persist to SQLite
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    for (_, ep) in endpoint_map.iter() {
        conn.execute(
            "INSERT OR REPLACE INTO sdk_endpoints (name, origin, method, url_template, schema_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![ep.name, ep.origin, ep.method, ep.url_template, ep.schema_json, ep.created_at],
        )
        .map_err(|e| e.to_string())?;
    }

    Ok(json!({
        "compiled": endpoint_map.len(),
        "endpoints": endpoint_map.values().collect::<Vec<_>>(),
        "skipped_rule_records": skipped_rules,
        "skipped_non_api_records": skipped_non_api,
    }))
}

/// List all cataloged SDK endpoints for an origin.
pub fn list_sdk_endpoints(store: &ShellStore, origin: Option<&str>) -> Result<Vec<Value>, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    let mut out = Vec::new();
    let row_mapper = |row: &rusqlite::Row<'_>| -> rusqlite::Result<Value> {
        Ok(json!({
            "name": row.get::<_, String>(0)?,
            "origin": row.get::<_, String>(1)?,
            "method": row.get::<_, String>(2)?,
            "url_template": row.get::<_, String>(3)?,
            "schema": serde_json::from_str::<Value>(&row.get::<_, String>(4)?)
                .unwrap_or_else(|_| json!({})),
            "created_at": row.get::<_, f64>(5)?,
        }))
    };
    if let Some(orig) = origin.filter(|s| !s.is_empty()) {
        let mut stmt = conn
            .prepare("SELECT name, origin, method, url_template, schema_json, created_at FROM sdk_endpoints WHERE origin = ?1 ORDER BY name")
            .map_err(|e| e.to_string())?;
        let rows = stmt.query_map(params![orig], row_mapper).map_err(|e| e.to_string())?;
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
    } else {
        let mut stmt = conn
            .prepare("SELECT name, origin, method, url_template, schema_json, created_at FROM sdk_endpoints ORDER BY name")
            .map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], row_mapper).map_err(|e| e.to_string())?;
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
    }
    Ok(out)
}

fn get_endpoint_row(store: &ShellStore, name: &str) -> Result<Option<SdkEndpoint>, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    let res = conn.query_row(
        "SELECT name, origin, method, url_template, schema_json, created_at FROM sdk_endpoints WHERE name = ?1",
        params![name],
        |row| {
            Ok(SdkEndpoint {
                name: row.get(0)?,
                origin: row.get(1)?,
                method: row.get(2)?,
                url_template: row.get(3)?,
                schema_json: row.get(4)?,
                created_at: row.get(5)?,
            })
        },
    );
    match res {
        Ok(ep) => Ok(Some(ep)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Sync shell-compatible form of [`call_sdk_endpoint_async`] (same contract).
pub fn call_sdk_endpoint(
    session: &mut Session,
    store: &ShellStore,
    endpoint_name: &str,
    args: &Value,
) -> Result<Value, String> {
    crate::step::drive_async(call_sdk_endpoint_async(session, store, endpoint_name, args))
}

/// Call a cataloged SDK endpoint with live session auth — a REAL request
/// through the session's NetworkEngine (cookie jar, SSRF guard, CORS, rate
/// limiting, ledger evidence). Returns the actual status/headers/body; the
/// body is capped at `SDK_BODY_CAP` bytes with `truncated` + total reported.
///
/// Args contract:
/// - GET/HEAD/DELETE: object entries become query params (`args.query` object
///   is used verbatim when present).
/// - POST/PUT/PATCH: `args.body` (string or JSON value) is the body, else the
///   whole args object is sent as JSON. `args.headers` object merges over the
///   cataloged replay headers.
pub async fn call_sdk_endpoint_async(
    session: &mut Session,
    store: &ShellStore,
    endpoint_name: &str,
    args: &Value,
) -> Result<Value, String> {
    let ep = get_endpoint_row(store, endpoint_name)?
        .ok_or_else(|| format!("unknown SDK endpoint '{endpoint_name}'; run sdk.compile then sdk.list"))?;
    let schema: Value = serde_json::from_str(&ep.schema_json).unwrap_or_else(|_| json!({}));

    let mut url = url::Url::parse(&ep.url_template)
        .map_err(|e| format!("cataloged url_template is not a valid URL: {e}"))?;

    let mut headers: HashMap<String, String> = schema
        .get("replay_headers")
        .and_then(|v| serde_json::from_value::<HashMap<String, String>>(v.clone()).ok())
        .unwrap_or_default();
    // Never replay a redacted placeholder as a real header value.
    headers.retain(|_, v| v != crate::telemetry::REDACTED);
    if let Some(extra) = args.get("headers").and_then(|v| v.as_object()) {
        for (k, v) in extra {
            if let Some(vs) = v.as_str() {
                headers.insert(k.clone(), vs.to_string());
            }
        }
    }

    let method = ep.method.to_uppercase();
    let mut body: Option<String> = None;
    let is_body_method = matches!(method.as_str(), "POST" | "PUT" | "PATCH");
    if is_body_method {
        let body_val = args.get("body").unwrap_or(args);
        let serialized = match body_val {
            Value::String(s) => s.clone(),
            other => serde_json::to_string(other).map_err(|e| e.to_string())?,
        };
        if !serialized.is_empty() && serialized != "{}" {
            body = Some(serialized);
        } else if args.get("body").is_some() {
            body = Some(serialized);
        }
        headers
            .entry("content-type".to_string())
            .or_insert_with(|| "application/json".to_string());
    } else {
        // Query args: explicit args.query object wins, else the args object
        // minus the reserved control keys.
        let query_src = args.get("query").and_then(|v| v.as_object()).cloned().unwrap_or_else(|| {
            args.as_object()
                .map(|m| {
                    m.iter()
                        .filter(|(k, _)| !matches!(k.as_str(), "body" | "headers" | "query"))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect()
                })
                .unwrap_or_default()
        });
        if !query_src.is_empty() {
            let mut serializer = url::form_urlencoded::Serializer::new(String::new());
            // Preserve any query already on the template.
            for (k, v) in url.query_pairs() {
                serializer.append_pair(&k, &v);
            }
            for (k, v) in &query_src {
                let vs = match v {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                serializer.append_pair(k, &vs);
            }
            url.set_query(Some(&serializer.finish()));
        }
    }

    let mut req = crate::network::NetworkRequest::new(url.as_str());
    req.method = method.clone();
    req.headers = headers;
    req.body = body;
    req.caused_by = Some(format!("sdk_call:{endpoint_name}"));
    let page_url = session.current_tab().url.clone();
    if let Ok(parsed) = url::Url::parse(&page_url) {
        req.client_origin = Some(parsed.origin().ascii_serialization());
    }

    let result = session
        .network
        .fetch(req)
        .await
        .map_err(|e| format!("sdk call '{endpoint_name}' failed: {e}"))?;

    let total_bytes = result.body.len();
    let truncated = total_bytes > SDK_BODY_CAP;
    let body_out = if truncated {
        let mut end = SDK_BODY_CAP;
        while end > 0 && !result.body.is_char_boundary(end) {
            end -= 1;
        }
        result.body[..end].to_string()
    } else {
        result.body.clone()
    };

    Ok(json!({
        "endpoint": endpoint_name,
        "implemented": true,
        "url": url.to_string(),
        "method": method,
        "status": result.status,
        "content_type": result.content_type,
        "headers": result.headers,
        "body": body_out,
        "body_bytes": body_out.len(),
        "body_bytes_total": total_bytes,
        "truncated": truncated,
        "final_url": result.final_url,
    }))
}

/// Remove an SDK endpoint from the catalog.
pub fn remove_sdk_endpoint(store: &ShellStore, name: &str) -> Result<bool, String> {
    let conn = store.conn.lock().map_err(|_| "store lock poisoned")?;
    let changed = conn
        .execute("DELETE FROM sdk_endpoints WHERE name = ?1", params![name])
        .map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::{NetworkLedger, NetworkRecord};

    fn record(url: &str, source: &str, method: &str, ct: &str, body: Option<&str>) -> NetworkRecord {
        NetworkRecord {
            source: source.to_string(),
            url: url.to_string(),
            method: method.to_string(),
            status: Some(200),
            content_type: ct.to_string(),
            initiator_type: "fetch".to_string(),
            response_body: body.map(|s| s.to_string()),
            state: "complete".to_string(),
            network_sent: Some(true),
            ..Default::default()
        }
    }

    #[test]
    fn test_list_empty_sdk_endpoints() {
        let store = ShellStore::new(None).unwrap();
        let endpoints = list_sdk_endpoints(&store, None).unwrap();
        assert!(endpoints.is_empty());
    }

    #[test]
    fn test_compile_uses_real_transport_sources_and_skips_rules() {
        let store = ShellStore::new(None).unwrap();
        let mut session = Session::new(reqwest::Client::new());
        {
            let mut ledger = session.network_ledger.blocking_lock();
            // Real transport source forms.
            ledger.append(record(
                "https://api.example.com/api/v1/users?page=1",
                "network",
                "GET",
                "application/json",
                Some(r#"[{"id":1,"name":"alice"}]"#),
            ));
            ledger.append(record(
                "https://api.example.com/api/v1/users?page=2",
                "runtime",
                "GET",
                "application/json",
                None,
            ));
            ledger.append(record(
                "https://api.example.com/api/v1/login",
                "network",
                "POST",
                "application/json",
                Some(r#"{"ok":true}"#),
            ));
            // Non-API traffic must not compile.
            ledger.append(record(
                "https://api.example.com/static/app.css",
                "network",
                "GET",
                "text/css",
                None,
            ));
            // Operator rules are not site APIs.
            ledger.append(record(
                "https://api.example.com/api/v1/blocked",
                "rule_block",
                "GET",
                "application/json",
                None,
            ));
            ledger.append(record(
                "https://api.example.com/api/v1/mocked",
                "rule_mock",
                "GET",
                "application/json",
                Some("{}"),
            ));
        }
        let res = compile_sdk_from_ledger(&store, &mut session, None).unwrap();
        // users GET (deduped across 2 observations) + login POST = 2.
        assert_eq!(res["compiled"], 2, "got: {res}");
        assert_eq!(res["skipped_rule_records"], 2);
        assert!(res["skipped_non_api_records"].as_u64().unwrap() >= 1);

        let listed = list_sdk_endpoints(&store, Some("https://api.example.com")).unwrap();
        assert_eq!(listed.len(), 2);
        let users = listed.iter().find(|e| e["name"].as_str().unwrap().contains("users")).unwrap();
        assert_eq!(users["method"], "GET");
        let schema = &users["schema"];
        assert!(schema["input"]["properties"]["page"].is_object());
        assert_eq!(schema["output"]["type"], "array");
        let login = listed.iter().find(|e| e["method"] == "POST").unwrap();
        assert!(login["name"].as_str().unwrap().ends_with("_post"));

        // Origin filter narrows.
        let none = compile_sdk_from_ledger(&store, &mut session, Some("https://other.example.com")).unwrap();
        assert_eq!(none["compiled"], 0);

        // Remove works and is honest about absence.
        let name = users["name"].as_str().unwrap().to_string();
        assert!(remove_sdk_endpoint(&store, &name).unwrap());
        assert!(!remove_sdk_endpoint(&store, &name).unwrap());
        assert_eq!(list_sdk_endpoints(&store, None).unwrap().len(), 1);
    }

    #[test]
    fn test_compile_empty_ledger_is_zero_not_fake() {
        let store = ShellStore::new(None).unwrap();
        let mut session = Session::new(reqwest::Client::new());
        let res = compile_sdk_from_ledger(&store, &mut session, None).unwrap();
        assert_eq!(res["compiled"], 0);
        assert!(res["endpoints"].as_array().unwrap().is_empty());
    }

    /// Hermetic HTTP sink returning a fixed JSON body.
    fn spawn_json_sink(body: &'static str) -> (std::net::SocketAddr, std::sync::mpsc::Receiver<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                loop {
                    match stream.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            buf.extend_from_slice(&chunk[..n]);
                            if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let _ = tx.send(String::from_utf8_lossy(&buf).to_string());
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        (addr, rx)
    }

    #[tokio::test]
    async fn test_call_sdk_endpoint_real_request_with_args_and_cookies() {
        let store = ShellStore::new(None).unwrap();
        let mut session = Session::new(reqwest::Client::new());
        let (addr, rx) = spawn_json_sink(r#"{"ok":true,"items":[1,2,3]}"#);
        // Hermetic loopback sink: exempt the test's own 127.0.0.1 from the
        // SSRF filter (the production default blocks private IPs).
        session.network.ip_filter.add_allow_cidr("127.0.0.0/8").unwrap();
        let base = format!("http://{}", addr);

        // Catalog an endpoint pointing at the sink via a real ledger record.
        {
            let mut ledger = session.network_ledger.lock().await;
            ledger.append(record(
                &format!("{}/api/v1/search?q=seed", base),
                "network",
                "GET",
                "application/json",
                Some(r#"{"ok":true}"#),
            ));
        }
        let compiled = compile_sdk_from_ledger(&store, &mut session, None).unwrap();
        assert_eq!(compiled["compiled"], 1);
        let name = compiled["endpoints"][0]["name"].as_str().unwrap().to_string();

        // Live cookie in the session jar must ride along.
        let jar_url = url::Url::parse(&format!("{}/", base)).unwrap();
        session.network.cookie_jar.add_cookie_str("sid=live-session-cookie", &jar_url);

        let res = call_sdk_endpoint_async(&mut session, &store, &name, &json!({"q": "hello world", "page": "2"}))
            .await
            .expect("real call must succeed");
        assert_eq!(res["implemented"], true);
        assert_eq!(res["status"], 200);
        assert_eq!(res["body"], r#"{"ok":true,"items":[1,2,3]}"#);
        assert_eq!(res["truncated"], false);
        assert_eq!(res["body_bytes_total"], res["body_bytes"]);

        let raw = rx.recv_timeout(std::time::Duration::from_secs(5)).expect("sink got request");
        assert!(raw.contains("q=hello+world") || raw.contains("q=hello%20world"), "query args must land: {raw}");
        assert!(raw.contains("page=2"));
        let lower = raw.to_lowercase();
        assert!(lower.contains("cookie: sid=live-session-cookie"), "live jar cookie must ride: {raw}");

        // Unknown endpoint is an honest error.
        let err = call_sdk_endpoint_async(&mut session, &store, "no_such_endpoint", &json!({})).await;
        assert!(err.is_err());
        assert!(err.unwrap_err().contains("unknown SDK endpoint"));
    }

    #[tokio::test]
    async fn test_call_sdk_endpoint_post_body_and_truncation() {
        let store = ShellStore::new(None).unwrap();
        let mut session = Session::new(reqwest::Client::new());
        // Hermetic loopback sink: exempt the test's own 127.0.0.1 from the
        // SSRF filter (the production default blocks private IPs).
        session.network.ip_filter.add_allow_cidr("127.0.0.0/8").unwrap();
        // Body larger than the cap → honest truncation.
        let big = format!("{{\"pad\":\"{}\"}}", "x".repeat(SDK_BODY_CAP + 5000));
        let big_static: &'static str = Box::leak(big.into_boxed_str());
        let (addr, rx) = spawn_json_sink(big_static);
        let base = format!("http://{}", addr);
        {
            let mut ledger = session.network_ledger.lock().await;
            ledger.append(record(
                &format!("{}/api/v1/ingest", base),
                "network",
                "POST",
                "application/json",
                None,
            ));
        }
        let compiled = compile_sdk_from_ledger(&store, &mut session, None).unwrap();
        let name = compiled["endpoints"][0]["name"].as_str().unwrap().to_string();
        assert!(name.ends_with("_post"));

        let res = call_sdk_endpoint_async(&mut session, &store, &name, &json!({"body": {"k": "v"}}))
            .await
            .expect("post call");
        assert_eq!(res["status"], 200);
        assert_eq!(res["truncated"], true);
        assert!(res["body_bytes"].as_u64().unwrap() <= SDK_BODY_CAP as u64);
        assert!(res["body_bytes_total"].as_u64().unwrap() > SDK_BODY_CAP as u64);

        let raw = rx.recv_timeout(std::time::Duration::from_secs(5)).expect("sink got request");
        assert!(raw.starts_with("POST "), "method must be POST: {raw}");
        assert!(raw.to_lowercase().contains("content-type: application/json"));
        // Body follows the header terminator.
        let body_part = raw.split("\r\n\r\n").nth(1).unwrap_or("");
        assert_eq!(body_part, r#"{"k":"v"}"#);
    }
}
