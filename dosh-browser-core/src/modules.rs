//! ES module support & import specifier resolver.
//! Direct port of `webresearch/engine/modules.py`.

use std::collections::HashMap;
use url::Url;

#[derive(Debug, Clone, Default)]
pub struct ModuleSource {
    pub url: String,
    pub code: String,
    pub imports: HashMap<String, String>,
}

#[derive(Debug, Clone, Default)]
pub struct ModuleGraph {
    pub order: Vec<ModuleSource>,
    pub missing: Vec<String>,
    pub blocked: Vec<HashMap<String, String>>,
}

/// Resolves an import specifier against a base URL, honoring an import map if present.
pub fn resolve_specifier(
    specifier: &str,
    base_url: &str,
    import_map: &HashMap<String, String>,
) -> Option<String> {
    if let Some(target) = import_map.get(specifier) {
        return Some(target.clone());
    }
    if specifier.starts_with("./") || specifier.starts_with("../") || specifier.starts_with('/') {
        if let Ok(base) = Url::parse(base_url) {
            if let Ok(joined) = base.join(specifier) {
                return Some(joined.to_string());
            }
        }
    }
    if specifier.starts_with("https://") || specifier.starts_with("http://") {
        return Some(specifier.to_string());
    }
    None
}

/// Scans source code for static `import ... from "..."` or `export ... from "..."` specifiers.
pub fn iter_imports(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let import_re = regex::Regex::new(r#"(?:import|export)\s+.*?from\s*["']([^"']+)["']"#).unwrap();
    for cap in import_re.captures_iter(code) {
        if let Some(m) = cap.get(1) {
            let spec = m.as_str().to_string();
            if !out.contains(&spec) {
                out.push(spec);
            }
        }
    }
    out
}

/// Parses inline `<script type="importmap">` JSON contents.
pub fn extract_import_map(html: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let re = regex::Regex::new(r#"(?is)<script[^>]*type=["']importmap["'][^>]*>(.*?)</script>"#).unwrap();
    for cap in re.captures_iter(html) {
        if let Some(m) = cap.get(1) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(m.as_str()) {
                if let Some(imports) = val.get("imports").and_then(|v| v.as_object()) {
                    for (k, v) in imports {
                        if let Some(s) = v.as_str() {
                            out.insert(k.clone(), s.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

const REGEX_KEYWORDS: &[&str] = &[
    "instanceof",
    "return",
    "typeof",
    "delete",
    "yield",
    "await",
    "throw",
    "case",
    "void",
    "else",
    "new",
    "do",
    "in",
    "of",
];

fn prev_ends_keyword(code: &str, pos: usize) -> bool {
    for kw in REGEX_KEYWORDS {
        let len = kw.len();
        if pos < len {
            continue;
        }
        let start = pos - len;
        if !code.is_char_boundary(start) || &code[start..pos] != *kw {
            continue;
        }
        let boundary = if start == 0 {
            true
        } else {
            match code[..start].chars().next_back() {
                Some(b) => !(b.is_alphanumeric() || b == '_' || b == '$'),
                None => true,
            }
        };
        if boundary {
            return true;
        }
    }
    false
}

fn blank_bytes(out: &mut [u8], start: usize, end: usize) {
    if start < end && end <= out.len() {
        for b in &mut out[start..end] {
            *b = 0;
        }
    }
}

fn next_char(code: &str, i: usize) -> Option<char> {
    code.get(i..).and_then(|s| s.chars().next())
}

/// Blank string, template, comment, and regex literals, preserving length.
///
/// A production bundle (excalidraw.com) embeds the sentence
/// ``import { useStore } from 'zustand'`` inside a double-quoted warning.
/// Rewriting that as code injects quotes into the string and V8 reports
/// `SyntaxError: missing ) after argument list`. Matches on the mask map
/// back to the original because indices line up.
fn mask_literals(code: &str) -> String {
    let n = code.len();
    let mut out = code.as_bytes().to_vec();
    let mut i = 0usize;
    let mut prev: Option<char> = None;
    while i < n {
        let Some(ch) = next_char(code, i) else { break };
        let ch_len = ch.len_utf8();
        let i_next = i + ch_len;
        let nxt = next_char(code, i_next);

        if ch == '/' && nxt == Some('/') {
            let j = code[i..].find('\n').map(|off| i + off).unwrap_or(n);
            if j - i > 500 {
                out[i] = 0;
                out[i + 1] = 0;
                i += 2;
                continue;
            }
            blank_bytes(&mut out, i, j);
            i = j;
            continue;
        }
        if ch == '/' && nxt == Some('*') {
            let j = if let Some(off) = code[i..].find("*/") {
                i + off + 2
            } else {
                i + 2
            };
            blank_bytes(&mut out, i, j.min(n));
            i = j.min(n);
            continue;
        }
        if ch == '`' || ch == '"' || ch == '\'' {
            let mut j = i_next;
            let mut closed = false;
            while j < n {
                let Some(c) = next_char(code, j) else { break };
                let cl = c.len_utf8();
                if c == '\\' {
                    j += cl;
                    if let Some(skip) = next_char(code, j) {
                        j += skip.len_utf8();
                    }
                    continue;
                }
                if c == ch {
                    j += cl;
                    closed = true;
                    break;
                }
                j += cl;
            }
            if !closed {
                if ch.is_ascii() {
                    out[i] = 0;
                }
                i = i_next;
                prev = Some(ch);
                continue;
            }
            if ch == '`' {
                blank_bytes(&mut out, i, j);
            } else {
                blank_bytes(&mut out, i_next, j - ch_len);
            }
            i = j;
            prev = Some(ch);
            continue;
        }
        let value_end = match prev {
            Some(p) => ")]}\"'`".contains(p) || p.is_alphanumeric() || p == '_' || p == '$',
            None => false,
        };
        if ch == '/' && (prev_ends_keyword(code, i) || !value_end) {
            let mut j = i_next;
            let mut in_class = false;
            let mut regex_closed = false;
            while j < n {
                let Some(c) = next_char(code, j) else { break };
                let cl = c.len_utf8();
                if c == '\\' {
                    j += cl;
                    if let Some(skip) = next_char(code, j) {
                        j += skip.len_utf8();
                    }
                    continue;
                }
                if c == '[' {
                    in_class = true;
                } else if c == ']' {
                    in_class = false;
                } else if c == '/' && !in_class {
                    j += cl;
                    regex_closed = true;
                    break;
                } else if c == '\n' {
                    break;
                }
                j += cl;
            }
            while regex_closed {
                if let Some(c) = next_char(code, j) {
                    if c.is_ascii_alphabetic() {
                        j += c.len_utf8();
                        continue;
                    }
                }
                break;
            }
            if !regex_closed {
                out[i] = 0;
                i += 1;
                prev = Some('/');
                continue;
            }
            blank_bytes(&mut out, i, j);
            i = j;
            prev = Some('/');
            continue;
        }
        if !ch.is_whitespace() {
            prev = Some(ch);
        }
        i = i_next;
    }
    String::from_utf8(out).unwrap_or_else(|_| code.to_string())
}

/// `re.sub` restricted to real code. Captures are re-read from the original
/// slice so specifier text is not the blanked mask.
fn sub_code(code: &str, re: &regex::Regex, mut repl: impl FnMut(&regex::Captures) -> String) -> String {
    let masked = mask_literals(code);
    let mut out = String::with_capacity(code.len());
    let mut last = 0usize;
    for m in re.find_iter(&masked) {
        let start = m.start();
        let end = m.end();
        if start < last || end > code.len() || !code.is_char_boundary(start) || !code.is_char_boundary(end) {
            continue;
        }
        out.push_str(&code[last..start]);
        let original = &code[start..end];
        if let Some(caps) = re.captures(original) {
            if caps.get(0).map(|g| g.range()) == Some(0..original.len()) {
                out.push_str(&repl(&caps));
                last = end;
                continue;
            }
        }
        out.push_str(original);
        last = end;
    }
    out.push_str(&code[last..]);
    out
}

/// Translates ES module syntax (`import` / `export` / `import.meta`) into an
/// executable script backed by `globalThis.__WR_MODS` and `host_load_module`
/// so `<script type="module">` and dynamic module graphs execute in V8's
/// classic script evaluation path (Audit P2-01).
pub fn translate_module(
    code: &str,
    module_url: &str,
    import_map: &HashMap<String, String>,
) -> String {
    let url_json = serde_json::to_string(module_url).unwrap_or_else(|_| "\"\"".to_string());
    let map_json = serde_json::to_string(import_map).unwrap_or_else(|_| "{}".to_string());

    // import.meta is legal only in modules. Replace it in real code, not
    // inside string literals (a quoted rewrite splits the surrounding string).
    let meta_url_re = regex::Regex::new(r"(?m)\bimport\s*\.\s*meta\s*\.\s*url\b").unwrap();
    let mut body = sub_code(code, &meta_url_re, |_| url_json.clone());
    let meta_re = regex::Regex::new(r"(?m)\bimport\s*\.\s*meta\b").unwrap();
    let meta_obj = format!("({{ url: {url_json}, env: {{}} }})");
    body = sub_code(&body, &meta_re, |_| meta_obj.clone());

    // 1. `import * as ns from "spec"`
    let ns_re = regex::Regex::new(r#"(?m)\bimport\s+\*\s+as\s+([A-Za-z_$][\w$]*)\s+from\s*["']([^"']+)["']\s*;?"#).unwrap();
    body = sub_code(&body, &ns_re, |caps| {
        let ns = &caps[1];
        let spec = &caps[2];
        let spec_json = serde_json::to_string(spec).unwrap_or_default();
        format!("const {ns} = __wrRequireModule({spec_json}, {url_json});")
    });

    // 2. `import def, { a, b as c } from "spec"`
    let both_re = regex::Regex::new(r#"(?m)\bimport\s+([A-Za-z_$][\w$]*)\s*,\s*\{([^}]*)\}\s+from\s*["']([^"']+)["']\s*;?"#).unwrap();
    body = sub_code(&body, &both_re, |caps| {
        let def_ident = &caps[1];
        let named = caps[2].replace(" as ", ": ");
        let spec = &caps[3];
        let spec_json = serde_json::to_string(spec).unwrap_or_default();
        format!(
            "const __m_{def_ident} = __wrRequireModule({spec_json}, {url_json}); const {def_ident} = (__m_{def_ident} && 'default' in __m_{def_ident}) ? __m_{def_ident}.default : __m_{def_ident}; const {{ {named} }} = __m_{def_ident} || {{}};"
        )
    });

    // 3. `import { a, b as c } from "spec"`
    let named_re = regex::Regex::new(r#"(?m)\bimport\s*\{([^}]*)\}\s*from\s*["']([^"']+)["']\s*;?"#).unwrap();
    body = sub_code(&body, &named_re, |caps| {
        let named = caps[1].replace(" as ", ": ");
        let spec = &caps[2];
        let spec_json = serde_json::to_string(spec).unwrap_or_default();
        format!("const {{ {named} }} = __wrRequireModule({spec_json}, {url_json}) || {{}};")
    });

    // 4. `import def from "spec"`
    let def_re = regex::Regex::new(r#"(?m)\bimport\s+([A-Za-z_$][\w$]*)\s+from\s*["']([^"']+)["']\s*;?"#).unwrap();
    body = sub_code(&body, &def_re, |caps| {
        let def_ident = &caps[1];
        let spec = &caps[2];
        let spec_json = serde_json::to_string(spec).unwrap_or_default();
        format!(
            "const __m_{def_ident} = __wrRequireModule({spec_json}, {url_json}); const {def_ident} = (__m_{def_ident} && 'default' in __m_{def_ident}) ? __m_{def_ident}.default : __m_{def_ident};"
        )
    });

    // 5. Bare `import "spec"`
    let bare_re = regex::Regex::new(r#"(?m)\bimport\s*["']([^"']+)["']\s*;?"#).unwrap();
    body = sub_code(&body, &bare_re, |caps| {
        let spec = &caps[1];
        let spec_json = serde_json::to_string(spec).unwrap_or_default();
        format!("__wrRequireModule({spec_json}, {url_json});")
    });

    // Minified bundles keep dynamic import() mid-statement. A classic eval
    // rejects it. Callers use both `await import()` and `import().then()`,
    // so the rewrite has to return a promise.
    let dyn_re = regex::Regex::new(r"\bimport\s*\(").unwrap();
    body = sub_code(&body, &dyn_re, |_| "__wrDyn(".to_string());

    // 6. `export default function/class Name` or `export default expr`
    let exp_def_named_re = regex::Regex::new(r"(?m)\bexport\s+default\s+(function|class)\s+([A-Za-z_$][\w$]*)").unwrap();
    body = sub_code(&body, &exp_def_named_re, |caps| {
        let kw = &caps[1];
        let name = &caps[2];
        format!("__exports.default = {kw} {name}")
    });
    let exp_def_re = regex::Regex::new(r"(?m)\bexport\s+default\s+").unwrap();
    body = sub_code(&body, &exp_def_re, |_| "__exports.default = ".to_string());

    // 7. `export const/let/var name = ...`
    let exp_var_re = regex::Regex::new(r"(?m)\bexport\s+(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=").unwrap();
    body = sub_code(&body, &exp_var_re, |caps| {
        let name = &caps[1];
        format!("const {name} = __exports.{name} =")
    });

    // 8. `export function/class name`
    let exp_fn_re = regex::Regex::new(r"(?m)\bexport\s+(function|class)\s+([A-Za-z_$][\w$]*)").unwrap();
    body = sub_code(&body, &exp_fn_re, |caps| {
        let kw = &caps[1];
        let name = &caps[2];
        format!("const {name} = __exports.{name} = {kw} {name}")
    });

    // 9. `export { a, b as c } from "spec"`
    let reexp_re = regex::Regex::new(r#"(?m)\bexport\s*\{([^}]*)\}\s*from\s*["']([^"']+)["']\s*;?"#).unwrap();
    body = sub_code(&body, &reexp_re, |caps| {
        let list = &caps[1];
        let spec = &caps[2];
        let spec_json = serde_json::to_string(spec).unwrap_or_default();
        let mut assigns = Vec::new();
        for item in list.split(',') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            if let Some((orig, alias)) = item.split_once(" as ") {
                assigns.push(format!("__exports.{} = __re.{};", alias.trim(), orig.trim()));
            } else {
                assigns.push(format!("__exports.{item} = __re.{item};"));
            }
        }
        format!(
            "{{ const __re = __wrRequireModule({spec_json}, {url_json}) || {{}}; {} }}",
            assigns.join(" ")
        )
    });

    // 10. `export { a, b as c }`
    let exp_list_re = regex::Regex::new(r"(?m)\bexport\s*\{([^}]*)\}\s*;?").unwrap();
    body = sub_code(&body, &exp_list_re, |caps| {
        let list = &caps[1];
        let mut assigns = Vec::new();
        for item in list.split(',') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            if let Some((orig, alias)) = item.split_once(" as ") {
                assigns.push(format!("__exports.{} = {};", alias.trim(), orig.trim()));
            } else {
                assigns.push(format!("__exports.{item} = {item};"));
            }
        }
        assigns.join(" ")
    });

    format!(
        r#"(function() {{
  globalThis.__WR_MODS = globalThis.__WR_MODS || Object.create(null);
  globalThis.__WR_IMPORT_MAP = Object.assign(globalThis.__WR_IMPORT_MAP || {{}}, {map_json});
  if (typeof globalThis.__wrRequireModule !== 'function') {{
    globalThis.__wrRequireModule = function(spec, baseUrl) {{
      if (globalThis.__WR_MODS[spec]) return globalThis.__WR_MODS[spec];
      if (typeof globalThis.host_load_module === 'function') {{
        var raw = globalThis.host_load_module(spec, baseUrl || '', JSON.stringify(globalThis.__WR_IMPORT_MAP || {{}}));
        if (raw) {{
          try {{
            var info = JSON.parse(raw);
            if (info && info.url && globalThis.__WR_MODS[info.url]) return globalThis.__WR_MODS[info.url];
            if (info && info.translated) {{
              var ex = eval(info.translated);
              if (info.url) globalThis.__WR_MODS[info.url] = ex;
              globalThis.__WR_MODS[spec] = ex;
              return ex;
            }}
          }} catch (e) {{}}
        }}
      }}
      return globalThis.__WR_MODS[spec] || {{}};
    }};
  }}
  var __wrDyn = function(spec) {{ try {{ return Promise.resolve(globalThis.__wrRequireModule(spec, {url_json})); }} catch (e) {{ return Promise.reject(e); }} }};
  var __exports = globalThis.__WR_MODS[{url_json}] = globalThis.__WR_MODS[{url_json}] || {{}};
  {body}
  return __exports;
}})()"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_import_map() {
        let html = r#"
            <script type="importmap">
            {
                "imports": {
                    "react": "https://esm.sh/react@18",
                    "lodash": "/vendor/lodash.js"
                }
            }
            </script>
        "#;
        let map = extract_import_map(html);
        assert_eq!(map.get("react").map(|s| s.as_str()), Some("https://esm.sh/react@18"));
        assert_eq!(map.get("lodash").map(|s| s.as_str()), Some("/vendor/lodash.js"));
    }

    #[test]
    fn test_resolve_specifier() {
        let mut import_map = HashMap::new();
        import_map.insert("vue".to_string(), "https://esm.sh/vue@3".to_string());

        assert_eq!(
            resolve_specifier("vue", "https://example.com/app.js", &import_map),
            Some("https://esm.sh/vue@3".to_string())
        );
        assert_eq!(
            resolve_specifier("./utils.js", "https://example.com/js/main.js", &import_map),
            Some("https://example.com/js/utils.js".to_string())
        );
    }

    #[test]
    fn test_iter_imports() {
        let code = r#"
            import React, { useState } from "react";
            import { helper } from "./utils.js";
            export { Button } from "./button.js";
            const x = 42;
        "#;
        let imports = iter_imports(code);
        assert_eq!(imports.len(), 3);
        assert_eq!(imports[0], "react");
        assert_eq!(imports[1], "./utils.js");
        assert_eq!(imports[2], "./button.js");
    }

    #[test]
    fn test_translate_minified_import_not_at_line_start() {
        // Vite production output, taken from excalidraw.com's entry bundle:
        // the import sits after other statements on the same line.
        let code = r#"var T=(e,t,n)=>e;import{g as Yl,_ as Se,c as cl}from"./bundler-helpers-CEDABylm.js";function eJ(e){return import("./chunk.js");}"#;
        let out = translate_module(code, "https://excalidraw.com/assets/index.js", &HashMap::new());
        assert!(
            !out.contains("import{") && !out.contains("import("),
            "minified import survived translation: {out}"
        );
        assert!(out.contains("__wrRequireModule(\"./bundler-helpers-CEDABylm.js\""));
        assert!(out.contains("__wrDyn(\"./chunk.js\")"));
        assert!(out.contains("Promise.resolve(globalThis.__wrRequireModule(spec"));
        assert!(out.contains("const { g: Yl,_: Se,c: cl }"));
    }

    #[test]
    fn test_translate_ignores_import_sentence_inside_string() {
        // excalidraw's zustand build embeds this sentence in a console.warn
        // string. Rewriting it injects quotes and V8 reports
        // "missing ) after argument list".
        let code = r#"console.warn("Instead use `import { useStore } from 'zustand'`.");import{g as Yl}from"./h.js";const g=1,x=2;export{g as j,x as r};"#;
        let out = translate_module(code, "https://excalidraw.com/assets/index.js", &HashMap::new());
        assert!(
            out.contains("import { useStore } from 'zustand'"),
            "string import was rewritten: {out}"
        );
        assert!(!out.contains("__wrRequireModule(\"zustand\""));
        assert!(out.contains("__wrRequireModule(\"./h.js\""));
        assert!(out.contains("__exports.j = g;"));
        assert!(out.contains("__exports.r = x;"));
        let masked = mask_literals(&out);
        assert!(
            !regex::Regex::new(r"\b(import|export)\b").unwrap().is_match(&masked),
            "keyword survived in real code"
        );
    }

    #[test]
    fn test_translate_saved_excalidraw_bundle_parses() {
        let path = "/tmp/dosh-live/excal.js";
        let Ok(code) = std::fs::read_to_string(path) else {
            return;
        };
        let out = translate_module(&code, "https://excalidraw.com/assets/index-B_hJXNjr.js", &HashMap::new());
        assert!(out.contains("import { useStore } from 'zustand'"));
        assert!(out.contains("__wrRequireModule(\"./bundler-helpers-CEDABylm.js\""));
        assert!(!out.contains("__wrRequireModule(\"zustand\""));
        let masked = mask_literals(&out);
        // Property keys named `export` are legal classic-script syntax.
        // Only a real import/export statement is a syntax error here.
        let stmt = regex::Regex::new(
            r#"(?m)\bimport\s*(?:[\*\{'"(]|[A-Za-z_$][\w$]*\s+from\b)|\bexport\s*(?:\{|\*|default\b|const\b|let\b|var\b|function\b|class\b|async\b)"#,
        )
        .unwrap();
        if let Some(m) = stmt.find(&masked) {
            let s = m.start();
            let ctx = &out[s.saturating_sub(100)..(s + 160).min(out.len())];
            panic!("surviving statement near {s}: {ctx}");
        }
        let translated = "/tmp/dosh-live/excal-translated.js";
        std::fs::write(translated, &out).unwrap();
        let node = std::process::Command::new("node")
            .arg("--check")
            .arg(translated)
            .output();
        if let Ok(node) = node {
            assert!(
                node.status.success(),
                "node --check failed: {}",
                String::from_utf8_lossy(&node.stderr).chars().take(2000).collect::<String>()
            );
        }
    }
}
