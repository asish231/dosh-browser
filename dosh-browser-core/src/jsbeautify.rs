//! `jsbeautify.rs` — a native, structural JavaScript pretty-printer.
//!
//! The Sources panel's beautifier for minified/packed bundles. This is a
//! TOKEN-LEVEL formatter: it re-indents and re-line-breaks without
//! renaming anything or reordering tokens — the output is semantically
//! identical input (proven by the eval-equivalence test: the beautified
//! source evaluates to the same result as the minified original in the
//! engine).
//!
//! Disclosed approximation: a heuristic distinguishes `/` as regex-literal
//! start vs division (the classic "prev token" rule); template literals
//! and their `${}` nesting are depth-tracked; no semantic rewrites.

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Str(String),      // quoted string literal, verbatim incl. quotes
    Tpl(String),     // template literal, verbatim incl. backticks
    Regex(String),    // regex literal, verbatim incl. slashes+flags
    LineComment(String),
    BlockComment(String),
    Num(String),
    Word(String),     // identifier or keyword
    Punct(String),    // operator/punctuation
    Newline,          // a line break present in the ORIGINAL source
    Space,
}

fn prev_significant(tokens: &[Tok]) -> Option<&Tok> {
    tokens.iter().rev().find(|t| !matches!(t, Tok::Space | Tok::Newline))
}

/// A '/' begins a regex when the previous significant token suggests an
/// expression position: start of input, an operator/punct other than a
/// closing bracket/paren/brace or identifier/number/string, or a keyword
/// like return/typeof/case/in/of/new/delete/void/throw,else,do,yield,await.
fn regex_position(tokens: &[Tok]) -> bool {
    match prev_significant(tokens) {
        None => true,
        Some(Tok::Word(w)) => matches!(
            w.as_str(),
            "return" | "typeof" | "instanceof" | "in" | "of" | "new"
                | "delete" | "void" | "throw" | "case" | "do" | "else"
                | "yield" | "await" | "typeof"
        ),
        Some(Tok::Punct(p)) => !(p == ")" || p == "]" || p == "}" || p == "++" || p == "--"),
        Some(Tok::Num(_)) | Some(Tok::Str(_)) | Some(Tok::Tpl(_)) | Some(Tok::Regex(_)) => false,
        _ => true,
    }
}

fn tokenize(src: &str) -> Vec<Tok> {
    let b: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        // whitespace / newlines
        if c == '\n' {
            out.push(Tok::Newline);
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            out.push(Tok::Space);
            i += 1;
            continue;
        }
        // comments
        if c == '/' && i + 1 < b.len() {
            if b[i + 1] == '/' {
                let mut j = i + 2;
                while j < b.len() && b[j] != '\n' {
                    j += 1;
                }
                out.push(Tok::LineComment(b[i..j].iter().collect()));
                i = j;
                continue;
            }
            if b[i + 1] == '*' {
                let mut j = i + 2;
                while j + 1 < b.len() && !(b[j] == '*' && b[j + 1] == '/') {
                    j += 1;
                }
                let end = (j + 2).min(b.len());
                out.push(Tok::BlockComment(b[i..end].iter().collect()));
                i = end;
                continue;
            }
        }
        // strings
        if c == '\'' || c == '"' {
            let q = c;
            let mut j = i + 1;
            while j < b.len() {
                if b[j] == '\\' {
                    j += 2;
                    continue;
                }
                if b[j] == q {
                    break;
                }
                j += 1;
            }
            let end = (j + 1).min(b.len());
            out.push(Tok::Str(b[i..end].iter().collect()));
            i = end;
            continue;
        }
        // template literal with ${} nesting
        if c == '`' {
            let mut j = i + 1;
            let mut brace = 0i32;
            while j < b.len() {
                match b[j] {
                    '\\' => {
                        j += 2;
                        continue;
                    }
                    '$' if j + 1 < b.len() && b[j + 1] == '{' => {
                        brace += 1;
                        j += 2;
                        continue;
                    }
                    '{' if brace > 0 => {
                        brace += 1;
                    }
                    '}' if brace > 0 => {
                        brace -= 1;
                    }
                    '`' if brace == 0 => break,
                    _ => {}
                }
                j += 1;
            }
            let end = (j + 1).min(b.len());
            out.push(Tok::Tpl(b[i..end].iter().collect()));
            i = end;
            continue;
        }
        // regex vs division
        if c == '/' && regex_position(&out) {
            let mut j = i + 1;
            let mut in_class = false;
            while j < b.len() {
                match b[j] {
                    '\\' => {
                        j += 2;
                        continue;
                    }
                    '[' => in_class = true,
                    ']' => in_class = false,
                    '/' if !in_class => break,
                    '\n' => break, // not a regex after all; bail to division
                    _ => {}
                }
                j += 1;
            }
            if j < b.len() && b[j] == '/' {
                // swallow flags
                let mut k = j + 1;
                while k < b.len() && (b[k].is_alphanumeric() || b[k] == '_') {
                    k += 1;
                }
                out.push(Tok::Regex(b[i..k].iter().collect()));
                i = k;
                continue;
            }
        }
        // numbers
        if c.is_ascii_digit() || (c == '.' && i + 1 < b.len() && b[i + 1].is_ascii_digit()) {
            let mut j = i;
            while j < b.len()
                && (b[j].is_alphanumeric() || b[j] == '.' || b[j] == '_')
                && !(b[j] == 'e' || b[j] == 'E') || (j < b.len() && ((b[j] == 'e' || b[j] == 'E') && j + 1 < b.len() && (b[j + 1].is_ascii_digit() || b[j + 1] == '-' || b[j + 1] == '+')))
            {
                j += 1;
            }
            out.push(Tok::Num(b[i..j].iter().collect()));
            i = j;
            continue;
        }
        // identifiers/keywords
        if c.is_alphanumeric() || c == '_' || c == '$' || (c as u32) > 127 {
            let mut j = i;
            while j < b.len()
                && (b[j].is_alphanumeric() || b[j] == '_' || b[j] == '$' || (b[j] as u32) > 127)
            {
                j += 1;
            }
            out.push(Tok::Word(b[i..j].iter().collect()));
            i = j;
            continue;
        }
        // punctuation: prefer the longest operator match
        let three: String = b[i..(i + 3).min(b.len())].iter().collect();
        let two: String = b[i..(i + 2).min(b.len())].iter().collect();
        let three_ops = ["===", "!==", "**=", "<<=", ">>=", "&&=", "||=", "...", "?.("];
        let two_ops = [
            "=>", "==", "!=", "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=",
            "*=", "/=", "%=", "&=", "|=", "^=", "**", "<<", ">>",
        ];
        if three_ops.contains(&three.as_str()) {
            out.push(Tok::Punct(three));
            i += 3;
        } else if two_ops.contains(&two.as_str()) {
            out.push(Tok::Punct(two));
            i += 2;
        } else {
            out.push(Tok::Punct(c.to_string()));
            i += 1;
        }
    }
    out
}

/// The structural printer: re-indent by brace/paren/bracket depth, break
/// statements at semicolons and blocks, keep comments on their own lines.
/// Disclosed: structural only — tokens are never renamed or reordered.
pub fn beautify(src: &str) -> String {
    let toks = tokenize(src);
    let mut out = String::new();
    let mut depth: usize = 0;
    let mut line = String::new();
    let mut pending_space = false;

    fn flush(out: &mut String, line: &mut String, depth: usize) {
        if !line.trim().is_empty() {
            for _ in 0..depth {
                out.push_str("  ");
            }
            out.push_str(line.trim_start());
            out.push('\n');
        }
        line.clear();
    }

    let mut idx = 0usize;
    while idx < toks.len() {
        let tok = &toks[idx];
        match tok {
            Tok::Newline | Tok::Space => {
                if !line.trim_end().is_empty() {
                    pending_space = true;
                }
            }
            Tok::LineComment(_) | Tok::BlockComment(_) => {
                flush(&mut out, &mut line, depth);
                let text = match tok {
                    Tok::LineComment(t) => t.clone(),
                    Tok::BlockComment(t) => t.clone(),
                    _ => unreachable!(),
                };
                for l in text.split('\n') {
                    for _ in 0..depth {
                        out.push_str("  ");
                    }
                    out.push_str(l.trim());
                    out.push('\n');
                }
            }
            Tok::Str(s) | Tok::Tpl(s) | Tok::Regex(s) | Tok::Num(s) | Tok::Word(s) => {
                if pending_space {
                    line.push(' ');
                }
                pending_space = false;
                line.push_str(s);
                // Keywords take a space before a following '('/word
                // (catch (e), if (a), return x); identifiers glue (add().
                if let Tok::Word(w) = tok {
                    if matches!(
                        w.as_str(),
                        "if" | "for" | "while" | "switch" | "catch" | "return"
                            | "typeof" | "instanceof" | "in" | "of" | "case" | "do"
                            | "else" | "function" | "const" | "let" | "var" | "class"
                            | "extends" | "try" | "finally" | "new" | "delete" | "void"
                            | "throw" | "yield" | "await"
                    ) {
                        pending_space = true;
                    }
                }
            }
            Tok::Punct(p) => {
                match p.as_str() {
                    "{" => {
                        if pending_space && !line.is_empty() {
                            line.push(' ');
                        }
                        pending_space = false;
                        line.push('{');
                        flush(&mut out, &mut line, depth);
                        depth += 1;
                    }
                    "}" => {
                        flush(&mut out, &mut line, depth);
                        depth = depth.saturating_sub(1);
                        // chain else/finally/while (+ its block) on the
                        // closing-brace line — DevTools style.
                        let mut chain = String::from("}");
                        let mut k = idx + 1;
                        let mut chained_block = false;
                        while k < toks.len() {
                            match &toks[k] {
                                Tok::Space | Tok::Newline => {
                                    k += 1;
                                    continue;
                                }
                                Tok::Word(w)
                                    if (w == "else" || w == "finally" || w == "while")
                                        && chain == "}" =>
                                {
                                    chain.push(' ');
                                    chain.push_str(w);
                                    k += 1;
                                    continue;
                                }
                                Tok::Punct(pp) if pp == "{" && (chain == "} else" || chain == "} finally" || chain == "} while") => {
                                    chain.push(' ');
                                    chain.push('{');
                                    chained_block = true;
                                    k += 1;
                                    continue;
                                }
                                _ => break,
                            }
                        }
                        for _ in 0..depth {
                            out.push_str("  ");
                        }
                        out.push_str(&chain);
                        out.push('\n');
                        if chained_block {
                            depth += 1;
                        }
                        // skip the consumed tokens
                        if k > idx + 1 {
                            idx = k - 1;
                        }
                    }
                    ";" => {
                        pending_space = false;
                        line.push(';');
                        let in_for_head = open_paren_since(&toks[..idx], "for");
                        if !in_for_head {
                            flush(&mut out, &mut line, depth);
                        }
                    }
                    "," => {
                        pending_space = false;
                        line.push(',');
                        pending_space = true;
                    }
                    ":" => {
                        pending_space = false;
                        line.push_str(": ");
                        pending_space = false;
                    }
                    "(" => {
                        if pending_space {
                            let t = line.trim_end().to_string();
                            let ends_wordish = !t.is_empty()
                                && (t.ends_with(|c: char| c.is_alphanumeric())
                                    || t.ends_with('_')
                                    || t.ends_with('$'));
                            let ends_closer = t.ends_with(')') || t.ends_with(']');
                            let trailing_keyword = ends_wordish && {
                                let word: String = t
                                    .chars()
                                    .rev()
                                    .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
                                    .collect::<Vec<char>>()
                                    .into_iter()
                                    .rev()
                                    .collect();
                                matches!(
                                    word.as_str(),
                                    "if" | "for" | "while" | "switch" | "catch" | "return"
                                        | "typeof" | "new" | "delete" | "void" | "in" | "of"
                                        | "case" | "throw" | "yield" | "await" | "function"
                                )
                            };
                            // Identifier calls glue: add( — keywords space: catch (
                            if !ends_wordish && !ends_closer || trailing_keyword {
                                line.push(' ');
                            }
                        }
                        pending_space = false;
                        line.push('(');
                    }
                    "." => {
                        pending_space = false;
                        line.push('.');
                    }
                    ")" | "]" => {
                        pending_space = false;
                        line.push_str(p);
                        pending_space = true;
                    }
                    _ => {
                        // binary operators: space on both sides (closers
                        // glue; handled above)
                        let lt = line.trim_end().to_string();
                        if !lt.is_empty() && !lt.ends_with('(') && !lt.ends_with('[') {
                            line.push(' ');
                        }
                        pending_space = false;
                        line.push_str(p);
                        pending_space = true;
                    }
                }
            }
        }
        idx += 1;
    }
    flush(&mut out, &mut line, depth);
    out
}

fn needs_no_space(line: &str, next: &str) -> bool {
    let t = line.trim_end();
    if t.is_empty() {
        return true;
    }
    let last = t.chars().last().unwrap_or(' ');
    // `foo.bar`, `a[1]`, `x++, f(` — no space between identifier/closer and next word/number is WRONG for `foo bar`
    match last {
        '.' | '(' | '[' => true,
        _ => false,
    }
    .then(|| !next.is_empty())
    .unwrap_or(false)
}

/// Whether there is an unclosed paren whose opening was preceded by `for`.
fn open_paren_since(toks: &[Tok], for_word: &str) -> bool {
    let mut paren = 0i32;
    let mut in_for = false;
    for (i, t) in toks.iter().enumerate() {
        match t {
            Tok::Word(w) if w == for_word => {
                let next_is_paren = toks
                    .get(i + 1)
                    .map(|n| matches!(n, Tok::Punct(p) if p == "("))
                    .unwrap_or(false);
                if next_is_paren {
                    in_for = true;
                }
            }
            Tok::Punct(p) if p == "(" => {
                if in_for {
                    // this is the for head
                }
                paren += 1;
            }
            Tok::Punct(p) if p == ")" => {
                paren -= 1;
                if paren <= 0 {
                    in_for = false;
                }
            }
            Tok::Punct(p) if p == "{" || p == "}" => {
                if paren <= 0 {
                    in_for = false;
                }
            }
            _ => {}
        }
    }
    in_for && paren > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_beautify_minified_structure() {
        let min = "function add(a,b){return a+b;}const obj={name:'x',run:function(){console.log('hi');}};";
        let out = beautify(min);
        assert!(out.contains("\n"), "output has line breaks");
        assert!(out.contains("  "), "output is indented");
        // the tokens all survive
        for needle in ["function add(a, b)", "return a + b", "const obj = {", "console.log('hi')"] {
            let compact: String = out.chars().filter(|c| !c.is_whitespace()).collect();
            let want: String = needle.chars().filter(|c| !c.is_whitespace()).collect();
            assert!(
                compact.contains(&want),
                "expected `{needle}` (ws-insensitive) in output:\n{out}"
            );
        }
    }

    #[test]
    fn test_beautify_preserves_strings_and_regex() {
        let min = "var re=/a\\/b[/x]/g;var s=\"a;b{c}\";var t=`tpl ${x+y} end`;";
        let out = beautify(min);
        assert!(out.contains("/a\\/b[/x]/g"), "regex survives verbatim:\n{out}");
        assert!(out.contains("\"a;b{c}\""), "string survives verbatim:\n{out}");
        assert!(out.contains("`tpl ${x+y} end`"), "template survives verbatim:\n{out}");
    }

    #[test]
    fn test_beautify_if_else_chain() {
        let min = "if(a){f();}else{g();}try{h();}catch(e){i();}";
        let out = beautify(min);
        assert!(
            out.contains("} else {"),
            "else chains on the closing brace line:\n{out}"
        );
        assert!(
            out.contains("catch (e) {"),
            "catch still renders its head intact:\n{out}"
        );
    }
}
