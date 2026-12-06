//! `contract.rs` — Page Contract Assertion Verifier.
//!
//! Implements `contract.assert` from `AGENTIC-NATIVE-CAPABILITY-MAP.md` §5.6 —
//! machine-checkable page contracts for QA/security workflows.
//!
//! All assertions run against a REAL parsed DOM (kuchiki/html5ever), never
//! `html.contains` over the whole page (which matched scripts, comments and
//! unrelated elements). Form assertions correlate action + method + fields
//! WITHIN THE SAME form element; methods compare case-insensitively. Button
//! labels follow the AGENTS.md priority: visible text → aria-label → title →
//! alt → placeholder → name/value/id.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use kuchiki::traits::TendrilSink;
use kuchiki::NodeRef;

use crate::content::{attr, tag_name, text_content};
use crate::session::Session;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractAssertion {
    pub name: String,
    pub condition: String,
    pub expected: Value,
    pub actual: Value,
    pub passed: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractResult {
    pub assertions: Vec<ContractAssertion>,
    pub passed: bool,
    pub failed_count: usize,
}

/// Assert a page contract: verify controls, navigation, form behavior.
pub fn assert_contract(
    session: &mut Session,
    assertions: &[Value],
) -> Result<ContractResult, String> {
    let url = session.current_tab().url.clone();
    let html = session.current_tab().html.clone();
    let dom = kuchiki::parse_html().one(html);

    let mut results = Vec::new();
    let mut all_passed = true;
    let mut failed_count = 0;

    for assertion in assertions {
        let name = assertion.get("name").and_then(|v| v.as_str()).unwrap_or("unnamed").to_string();
        let condition = assertion.get("condition").and_then(|v| v.as_str()).unwrap_or("");
        let expected = assertion.get("expected").cloned().unwrap_or(Value::Null);

        let (passed, actual, error) = evaluate_assertion(condition, &expected, &url, &dom);

        if !passed {
            all_passed = false;
            failed_count += 1;
        }

        results.push(ContractAssertion {
            name,
            condition: condition.to_string(),
            expected,
            actual,
            passed,
            error,
        });
    }

    Ok(ContractResult {
        assertions: results,
        passed: all_passed,
        failed_count,
    })
}

/// Accessible label per AGENTS.md priority. For submit/button inputs the
/// `value` attribute IS the visible label, so it leads.
fn accessible_label(node: &NodeRef) -> String {
    let tag = tag_name(node);
    let input_type = attr(node, "type").unwrap_or_default().to_ascii_lowercase();
    let is_value_button = tag == "input" && matches!(input_type.as_str(), "submit" | "button" | "image" | "reset");
    if is_value_button {
        if let Some(v) = attr(node, "value") {
            if !v.trim().is_empty() {
                return v.trim().to_string();
            }
        }
    }
    let text = text_content(node);
    if !text.trim().is_empty() {
        return text.trim().to_string();
    }
    for a in ["aria-label", "title", "alt", "placeholder"] {
        if let Some(v) = attr(node, a) {
            if !v.trim().is_empty() {
                return v.trim().to_string();
            }
        }
    }
    for a in ["name", "value", "id"] {
        if let Some(v) = attr(node, a) {
            if !v.trim().is_empty() {
                return v.trim().to_string();
            }
        }
    }
    String::new()
}

fn label_matches(label: &str, expected: &str) -> bool {
    let l = label.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let e = expected.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    !e.is_empty() && (l == e || l.contains(&e))
}

/// True for elements that act as buttons: <button>, [role=button],
/// input[type=submit|button].
fn is_button_element(node: &NodeRef) -> bool {
    let tag = tag_name(node);
    if tag == "button" {
        return true;
    }
    if attr(node, "role").map(|r| r.eq_ignore_ascii_case("button")).unwrap_or(false) {
        return true;
    }
    if tag == "input" {
        let t = attr(node, "type").unwrap_or_default().to_ascii_lowercase();
        return t == "submit" || t == "button";
    }
    false
}

/// A submit control inside a form: <button> defaults to type=submit;
/// input[type=submit|image] submits.
fn is_form_submit_control(node: &NodeRef) -> bool {
    let tag = tag_name(node);
    if tag == "button" {
        let t = attr(node, "type").unwrap_or_else(|| "submit".into()).to_ascii_lowercase();
        return t == "submit";
    }
    if tag == "input" {
        let t = attr(node, "type").unwrap_or_default().to_ascii_lowercase();
        return t == "submit" || t == "image";
    }
    false
}

fn elements<'a>(dom: &'a NodeRef) -> Vec<NodeRef> {
    dom.inclusive_descendants()
        .filter(|n| n.as_element().is_some())
        .collect()
}

/// Visible text: descendant text excluding script/style/noscript/template
/// content (a contract about page text must not pass on script source).
fn visible_text(dom: &NodeRef) -> String {
    fn walk(node: &NodeRef, out: &mut Vec<String>) {
        if let Some(el) = node.as_element() {
            let tag = el.name.local.to_string().to_ascii_lowercase();
            if matches!(tag.as_str(), "script" | "style" | "noscript" | "template") {
                return;
            }
        }
        if let Some(text) = node.as_text() {
            out.push(text.borrow().to_string());
        }
        for child in node.children() {
            walk(&child, out);
        }
    }
    let mut parts = Vec::new();
    walk(dom, &mut parts);
    parts.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Resolve a form action against the page URL; returns (raw, resolved).
fn form_action_urls(form: &NodeRef, page_url: &str) -> (String, String) {
    let raw = attr(form, "action").unwrap_or_default();
    let resolved = if raw.is_empty() {
        page_url.to_string()
    } else if let Ok(base) = url::Url::parse(page_url) {
        base.join(&raw).map(|u| u.to_string()).unwrap_or_else(|_| raw.clone())
    } else {
        raw.clone()
    };
    (raw, resolved)
}

fn action_matches(form: &NodeRef, page_url: &str, expected: &str) -> bool {
    if expected.is_empty() {
        return false;
    }
    let (raw, resolved) = form_action_urls(form, page_url);
    let expected_resolved = if let Ok(base) = url::Url::parse(page_url) {
        base.join(expected).map(|u| u.to_string()).unwrap_or_else(|_| expected.to_string())
    } else {
        expected.to_string()
    };
    raw == expected || resolved == expected_resolved || resolved == expected || raw == expected_resolved
}

fn form_method(form: &NodeRef) -> String {
    attr(form, "method").unwrap_or_else(|| "GET".into()).to_ascii_uppercase()
}

fn evaluate_assertion(
    condition: &str,
    expected: &Value,
    url: &str,
    dom: &NodeRef,
) -> (bool, Value, Option<String>) {
    let els = elements(dom);
    match condition {
        "has_button" => {
            let label = expected.as_str().unwrap_or("");
            let buttons: Vec<String> = els.iter().filter(|n| is_button_element(n)).map(accessible_label).collect();
            let matched = buttons.iter().find(|b| label_matches(b, label));
            let found = matched.is_some();
            (
                found,
                json!({ "found": found, "matched_label": matched, "button_labels": buttons }),
                if found { None } else { Some(format!("Button '{label}' not found among actual button/[role=button]/submit controls")) },
            )
        }
        "has_link" => {
            let text = expected.as_str().unwrap_or("");
            let links: Vec<(String, String)> = els.iter()
                .filter(|n| tag_name(n) == "a" && attr(n, "href").is_some())
                .map(|n| (accessible_label(n), attr(n, "href").unwrap_or_default()))
                .collect();
            let matched = links.iter().find(|(l, _)| label_matches(l, text));
            let found = matched.is_some();
            (
                found,
                json!({ "found": found, "matched": matched.map(|(l, h)| json!({"label": l, "href": h})) }),
                if found { None } else { Some(format!("Link '{text}' not found")) },
            )
        }
        "has_form_field" => {
            // expected: "name" OR {"name": ..., "form_action": ...} to scope
            // the field to a specific form (same-form correlation).
            let (field_name, form_action) = match expected {
                Value::Object(o) => (
                    o.get("name").and_then(|v| v.as_str()).unwrap_or(""),
                    o.get("form_action").and_then(|v| v.as_str()),
                ),
                _ => (expected.as_str().unwrap_or(""), None),
            };
            let mut found_in: Option<String> = None;
            for n in &els {
                let tag = tag_name(n);
                if !matches!(tag.as_str(), "input" | "select" | "textarea") {
                    continue;
                }
                if attr(n, "name").as_deref() != Some(field_name) || field_name.is_empty() {
                    continue;
                }
                // Locate the owning form (if any).
                let owning_form = n.ancestors().find(|a| tag_name(a) == "form");
                if let Some(fa) = form_action {
                    match &owning_form {
                        Some(f) if action_matches(f, url, fa) => {
                            found_in = Some(attr(f, "action").unwrap_or_default());
                            break;
                        }
                        _ => continue,
                    }
                }
                found_in = Some(match &owning_form {
                    Some(f) => attr(f, "action").unwrap_or_else(|| "(no action)".into()),
                    None => "(outside any form)".into(),
                });
                break;
            }
            let found = found_in.is_some();
            (
                found,
                json!({ "found": found, "field": field_name, "form_action": found_in }),
                if found { None } else { Some(format!("Form field '{field_name}' not found on any input/select/textarea")) },
            )
        }
        "url_matches" => {
            let pattern = expected.as_str().unwrap_or("");
            let found = !pattern.is_empty() && url.contains(pattern);
            (found, json!(url), if found { None } else { Some(format!("URL '{url}' does not match pattern '{pattern}'")) })
        }
        "has_text" => {
            let text = expected.as_str().unwrap_or("");
            let vt = visible_text(dom);
            let found = !text.is_empty() && vt.contains(text);
            (
                found,
                json!({ "found": found }),
                if found { None } else { Some(format!("Text '{text}' not found in visible page text (scripts/styles excluded)")) },
            )
        }
        "form_submits_to" => {
            let action_url = expected.as_str().unwrap_or("");
            let forms: Vec<&NodeRef> = els.iter().filter(|n| tag_name(n) == "form").collect();
            let matched = forms.iter().find(|f| action_matches(f, url, action_url));
            let found = matched.is_some();
            (
                found,
                json!({
                    "found": found,
                    "matched_form": matched.map(|f| json!({
                        "action": attr(f, "action").unwrap_or_default(),
                        "method": form_method(f),
                    })),
                }),
                if found { None } else { Some(format!("No form submits to '{action_url}'")) },
            )
        }
        "has_input_type" => {
            let input_type = expected.as_str().unwrap_or("").to_ascii_lowercase();
            let count = els.iter()
                .filter(|n| tag_name(n) == "input" && attr(n, "type").unwrap_or_else(|| "text".into()).to_ascii_lowercase() == input_type)
                .count();
            let found = count > 0 && !input_type.is_empty();
            (found, json!({ "found": found, "count": count }), if found { None } else { Some(format!("Input type '{input_type}' not found")) })
        }
        "button_posts_to" => {
            // expected: "url" OR {"url": ..., "button": label}. Correlates
            // method=POST (case-insensitive) + action + a submit control
            // WITHIN ONE form element.
            let (post_url, button_label) = match expected {
                Value::Object(o) => (
                    o.get("url").and_then(|v| v.as_str()).unwrap_or(""),
                    o.get("button").and_then(|v| v.as_str()),
                ),
                _ => (expected.as_str().unwrap_or(""), None),
            };
            let forms: Vec<&NodeRef> = els.iter().filter(|n| tag_name(n) == "form").collect();
            let mut matched_form: Option<Value> = None;
            for f in &forms {
                if form_method(f) != "POST" || !action_matches(f, url, post_url) {
                    continue;
                }
                let submits: Vec<String> = f.inclusive_descendants()
                    .filter(|n| n.as_element().is_some() && is_form_submit_control(n))
                    .map(|n| accessible_label(&n))
                    .collect();
                if submits.is_empty() {
                    continue;
                }
                if let Some(bl) = button_label {
                    if !submits.iter().any(|s| label_matches(s, bl)) {
                        continue;
                    }
                }
                matched_form = Some(json!({
                    "action": attr(f, "action").unwrap_or_default(),
                    "method": form_method(f),
                    "submit_labels": submits,
                }));
                break;
            }
            let found = matched_form.is_some();
            (
                found,
                json!({ "found": found, "matched_form": matched_form }),
                if found { None } else { Some(format!("No single form POSTs to '{post_url}' with a submit control{}", button_label.map(|b| format!(" labelled '{b}'")).unwrap_or_default())) },
            )
        }
        "has_meta_tag" => {
            let meta_name = expected.as_str().unwrap_or("");
            let matched = els.iter().find(|n| {
                tag_name(n) == "meta"
                    && (attr(n, "name").as_deref() == Some(meta_name)
                        || attr(n, "property").as_deref() == Some(meta_name)
                        || attr(n, "http-equiv").map(|v| v.eq_ignore_ascii_case(meta_name)).unwrap_or(false))
            });
            let found = matched.is_some() && !meta_name.is_empty();
            (
                found,
                json!({ "found": found, "content": matched.and_then(|m| attr(m, "content")) }),
                if found { None } else { Some(format!("Meta tag '{meta_name}' not found")) },
            )
        }
        _ => (false, Value::Null, Some(format!("Unknown assertion condition: {condition}"))),
    }
}

/// Define a named contract template for reuse.
pub fn define_contract_template(
    name: &str,
    assertions: &[Value],
) -> Value {
    json!({
        "name": name,
        "assertions": assertions,
        "description": format!("Contract template '{}'", name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use reqwest::Client;

    const LOGIN_HTML: &str = r#"<!doctype html><html><head><meta name="viewport" content="width=device-width"></head>
        <body>
            <form action="/login" method="POST">
                <input type="email" name="email" />
                <input type="password" name="password" />
                <button type="submit">Sign In</button>
            </form>
            <a href="/signup">Create Account</a>
        </body></html>"#;

    #[tokio::test]
    async fn test_contract_assertions() {
        let client = Client::new();
        let mut session = Session::new(client);
        let _ = session.goto_html("https://example.com/login", LOGIN_HTML, 4000);

        let assertions = vec![
            json!({ "name": "has_email_field", "condition": "has_form_field", "expected": "email" }),
            json!({ "name": "has_password_field", "condition": "has_form_field", "expected": "password" }),
            json!({ "name": "has_submit_button", "condition": "has_button", "expected": "Sign In" }),
            json!({ "name": "form_posts_to_login", "condition": "form_submits_to", "expected": "/login" }),
            json!({ "name": "has_signup_link", "condition": "has_link", "expected": "Create Account" }),
            json!({ "name": "has_viewport_meta", "condition": "has_meta_tag", "expected": "viewport" }),
        ];

        let result = assert_contract(&mut session, &assertions).unwrap();
        assert!(result.passed, "failed: {:?}", result.assertions.iter().filter(|a| !a.passed).collect::<Vec<_>>());
        assert_eq!(result.failed_count, 0);
        assert_eq!(result.assertions.len(), 6);

        let bad_assertions = vec![
            json!({ "name": "has_nonexistent", "condition": "has_button", "expected": "NonExistent" }),
        ];
        let bad_result = assert_contract(&mut session, &bad_assertions).unwrap();
        assert!(!bad_result.passed);
        assert_eq!(bad_result.failed_count, 1);
    }

    #[tokio::test]
    async fn test_false_positive_regressions() {
        let mut session = Session::new(Client::new());
        // Adversarial page: the label exists ONLY as link text; a script
        // mentions name="email" and method="POST"; a GET form points at /login;
        // a comment mentions a meta tag; lowercase post method on another form.
        let html = r#"<html><head>
            <script>var cfg = {field: 'name="email"', submit: 'method="POST"', meta: 'name="viewport"'};</script>
            <!-- name="description" -->
            </head><body>
            <a href="/signin">Sign In</a>
            <form action="/login" method="get"><input name="q"></form>
            <form action="/other" method="post"><input name="email"><button type="submit">Go</button></form>
            <div role="button" aria-label="Open menu"></div>
            <input type="submit" value="Send Now">
            </body></html>"#;
        session.goto_html("https://adv.example.com/", html, 4000).unwrap();

        let checks = vec![
            // Link text must NOT satisfy has_button.
            json!({ "name": "link_is_not_button", "condition": "has_button", "expected": "Sign In" }),
            // Script source must NOT satisfy has_form_field for a name that
            // only appears in the /other form — scope to the /login form.
            json!({ "name": "email_not_in_login_form", "condition": "has_form_field",
                    "expected": {"name": "email", "form_action": "/login"} }),
            // The GET form to /login must NOT satisfy button_posts_to.
            json!({ "name": "get_form_is_not_post", "condition": "button_posts_to", "expected": "/login" }),
            // Comment content must NOT satisfy has_meta_tag.
            json!({ "name": "comment_is_not_meta", "condition": "has_meta_tag", "expected": "description" }),
            // Script text must NOT satisfy has_text.
            json!({ "name": "script_is_not_text", "condition": "has_text", "expected": "var cfg" }),
        ];
        let res = assert_contract(&mut session, &checks).unwrap();
        for a in &res.assertions {
            assert!(!a.passed, "false positive on {}: {:?}", a.name, a.actual);
        }
        assert_eq!(res.failed_count, checks.len());

        // Positive controls on the same page.
        let ok_checks = vec![
            // role=button with aria-label IS a button.
            json!({ "name": "role_button", "condition": "has_button", "expected": "Open menu" }),
            // input[type=submit] value IS a button label.
            json!({ "name": "submit_value", "condition": "has_button", "expected": "Send Now" }),
            // lowercase method=post correlates with its OWN form's action+submit.
            json!({ "name": "lowercase_post", "condition": "button_posts_to", "expected": "/other" }),
            // button label scoping within the POST form.
            json!({ "name": "post_with_button", "condition": "button_posts_to",
                    "expected": {"url": "/other", "button": "Go"} }),
            // email exists in the /other form (unscoped).
            json!({ "name": "email_unscoped", "condition": "has_form_field", "expected": "email" }),
        ];
        let ok_res = assert_contract(&mut session, &ok_checks).unwrap();
        assert!(ok_res.passed, "failed: {:?}", ok_res.assertions.iter().filter(|a| !a.passed).map(|a| (&a.name, &a.error)).collect::<Vec<_>>());
    }

    #[tokio::test]
    async fn test_button_label_priority_and_case_insensitive_method() {
        let mut session = Session::new(Client::new());
        let html = r#"<html><body>
            <form action="/search" method="PoSt">
                <input name="q" placeholder="Search queries">
                <button type="submit" aria-label="Run search"><span>ignored?</span></button>
            </form>
            <button id="plain"></button>
            <button title="Tooltip label"></button>
        </body></html>"#;
        session.goto_html("https://p.example.com/", html, 4000).unwrap();
        let checks = vec![
            // Visible text wins over aria-label when present.
            json!({ "name": "visible_text_first", "condition": "has_button", "expected": "ignored?" }),
            // aria-label used when no visible text... (button above HAS text,
            // so a separate empty button with title uses title).
            json!({ "name": "title_label", "condition": "has_button", "expected": "Tooltip label" }),
            // id is the last-resort label.
            json!({ "name": "id_label", "condition": "has_button", "expected": "plain" }),
            // Mixed-case method still POSTs.
            json!({ "name": "mixed_case_post", "condition": "button_posts_to", "expected": "/search" }),
            // Placeholder labels an input for has_form_field by name.
            json!({ "name": "field_q", "condition": "has_form_field", "expected": "q" }),
        ];
        let res = assert_contract(&mut session, &checks).unwrap();
        assert!(res.passed, "failed: {:?}", res.assertions.iter().filter(|a| !a.passed).map(|a| (&a.name, &a.error)).collect::<Vec<_>>());
    }

    #[test]
    fn test_define_contract_template() {
        let assertions = vec![
            json!({ "name": "a", "condition": "has_button", "expected": "Go" }),
        ];
        let t = define_contract_template("login_flow", &assertions);
        assert_eq!(t["name"], "login_flow");
        assert_eq!(t["assertions"].as_array().unwrap().len(), 1);
        assert!(t["description"].as_str().unwrap().contains("login_flow"));
        // Template assertions are reusable verbatim.
        let mut session = Session::new(Client::new());
        session.goto_html("https://t.example.com/", "<html><body><button>Go</button></body></html>", 2000).unwrap();
        let res = assert_contract(&mut session, t["assertions"].as_array().unwrap()).unwrap();
        assert!(res.passed);
    }

    #[tokio::test]
    async fn test_real_captured_page_contract() {
        // Real captured markup (quotes.toscrape.com), read-only fixture.
        let html = include_str!("../../tests/fixtures/quotes_toscrape.html");
        let mut session = Session::new(Client::new());
        session.goto_html("https://quotes.toscrape.com/", html, 8000).unwrap();
        let checks = vec![
            json!({ "name": "login_link", "condition": "has_link", "expected": "Login" }),
            json!({ "name": "einstein_text", "condition": "has_text", "expected": "Albert Einstein" }),
            json!({ "name": "no_login_button", "condition": "has_button", "expected": "Login" }),
        ];
        let res = assert_contract(&mut session, &checks).unwrap();
        assert!(res.assertions[0].passed);
        assert!(res.assertions[1].passed);
        // "Login" is a LINK on this page, not a button — must fail.
        assert!(!res.assertions[2].passed);
    }
}
