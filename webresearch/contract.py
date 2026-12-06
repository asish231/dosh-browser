"""Page Contract Assertion Verifier — machine-checkable page contracts.

Real DOM parsing with the product's parser (selectolax/lexbor, the same one
content.py and actions.py use). No whole-HTML substring checks: a string in
a script or attribute is not a button, a link, or visible text. Button
labels prefer visible text, then aria-label/title/alt/placeholder, then
name/value/id — the same priority the action surface uses. Form assertions
correlate action + method + fields WITHIN THE SAME form.
"""
from __future__ import annotations

import re
from typing import Any
from urllib.parse import urljoin

from selectolax.lexbor import LexborHTMLParser

_BUTTON_SELECTOR = "button, [role=button], input[type=submit], input[type=button]"
_FIELD_SELECTOR = "input, select, textarea"


def _norm(text: str) -> str:
    return re.sub(r"\s+", " ", (text or "")).strip()


def _label_of(node) -> str:
    """Visible text > aria-label > title > alt > placeholder > name/value/id."""
    text = _norm(node.text(deep=True))
    if text:
        return text
    attrs = node.attributes or {}
    for key in ("aria-label", "title", "alt", "placeholder"):
        val = _norm(attrs.get(key) or "")
        if val:
            return val
    for key in ("name", "value", "id"):
        val = _norm(attrs.get(key) or "")
        if val:
            return val
    return ""


def _matches_label(node, expected: str) -> bool:
    want = _norm(expected).lower()
    if not want:
        return False
    return _label_of(node).lower() == want


def _visible_text(tree: LexborHTMLParser) -> str:
    """Document text without script/style/noscript/template content."""
    for tag in ("script", "style", "noscript", "template"):
        for node in tree.css(tag):
            node.decompose()
    body = tree.body
    return _norm(body.text(deep=True)) if body is not None else ""


def _resolve_action(form, url: str) -> str:
    raw = (form.attributes.get("action") or "").strip()
    if not raw:
        return url or ""
    return urljoin(url, raw) if url else raw


def _form_method(form, submitter=None) -> str:
    method = (form.attributes.get("method") or "GET").strip().upper()
    if submitter is not None:
        override = (submitter.attributes.get("formmethod") or "").strip()
        if override:
            method = override.upper()
    return method


def _form_fields(form) -> list[str]:
    names = []
    for field in form.css(_FIELD_SELECTOR):
        name = field.attributes.get("name")
        if name:
            names.append(name)
    return names


def _forms_of(html: str) -> list:
    return LexborHTMLParser(html or "").css("form")


def evaluate_assertion(
    condition: str,
    expected: Any,
    url: str = "",
    html: str = "",
) -> tuple[bool, dict[str, Any], str | None]:
    """Evaluate a single contract assertion against current page state."""
    try:
        tree = LexborHTMLParser(html or "")

        if condition == "has_button":
            label = str(expected)
            matches = [n for n in tree.css(_BUTTON_SELECTOR) if _matches_label(n, label)]
            found = bool(matches)
            actual = {
                "found": found,
                "matches": len(matches),
                "labels": [_label_of(n) for n in tree.css(_BUTTON_SELECTOR)][:20],
            }
            return (found, actual, None if found else f"Button '{label}' not found")

        if condition == "has_link":
            text = str(expected)
            want = _norm(text).lower()
            matches = []
            for a in tree.css("a"):
                label = _norm(a.text(deep=True)) or _norm(a.attributes.get("aria-label") or "") \
                    or _norm(a.attributes.get("title") or "")
                if want and label.lower() == want:
                    matches.append(a)
            found = bool(matches)
            actual = {
                "found": found,
                "matches": len(matches),
                "hrefs": [(m.attributes.get("href") or "") for m in matches][:10],
            }
            return (found, actual, None if found else f"Link text '{text}' not found")

        if condition == "has_form_field":
            field_name = str(expected)
            matches = [
                n for n in tree.css(_FIELD_SELECTOR)
                if (n.attributes.get("name") or "") == field_name
            ]
            found = bool(matches)
            actual = {
                "found": found,
                "matches": len(matches),
                "tags": [n.tag for n in matches],
            }
            return (found, actual, None if found else f"Field '{field_name}' not found")

        if condition == "url_matches":
            pattern = str(expected)
            found = pattern in (url or "")
            return (found, {"url": url, "pattern": pattern},
                    None if found else f"URL '{url}' does not contain '{pattern}'")

        if condition == "has_text":
            text = str(expected)
            visible = _visible_text(tree)
            found = bool(_norm(text)) and _norm(text).lower() in visible.lower()
            return (found, {"found": found, "visible_chars": len(visible)},
                    None if found else f"Text '{text[:50]}' not found in page")

        if condition == "form_submits_to":
            action_url = str(expected)
            matches = []
            for form in tree.css("form"):
                resolved = _resolve_action(form, url)
                raw = (form.attributes.get("action") or "").strip()
                if resolved == action_url or raw == action_url:
                    matches.append(form)
            found = bool(matches)
            actual = {
                "found": found,
                "matches": len(matches),
                "forms": [
                    {"action": _resolve_action(f, url), "method": _form_method(f),
                     "fields": _form_fields(f)}
                    for f in matches
                ],
            }
            return (found, actual, None if found else f"Form does not submit to '{action_url}'")

        if condition == "has_input_type":
            input_type = str(expected).lower()
            matches = [
                n for n in tree.css("input")
                if (n.attributes.get("type") or "text").lower() == input_type
            ]
            found = bool(matches)
            return (found, {"found": found, "matches": len(matches)},
                    None if found else f"Input type '{input_type}' not found")

        if condition == "button_posts_to":
            post_url = str(expected)
            hits = []
            for form in tree.css("form"):
                resolved = _resolve_action(form, url)
                raw = (form.attributes.get("action") or "").strip()
                if resolved != post_url and raw != post_url:
                    continue
                for btn in form.css(_BUTTON_SELECTOR):
                    if _form_method(form, btn) == "POST":
                        hits.append({"button": _label_of(btn), "action": resolved,
                                     "method": "POST", "fields": _form_fields(form)})
            found = bool(hits)
            return (found, {"found": found, "matches": hits},
                    None if found else f"No POST form to '{post_url}' with a button")

        if condition == "has_meta_tag":
            meta_name = str(expected)
            matches = [
                n for n in tree.css("meta")
                if (n.attributes.get("name") or "") == meta_name
                or (n.attributes.get("property") or "") == meta_name
            ]
            found = bool(matches)
            actual = {
                "found": found,
                "matches": len(matches),
                "content": [(m.attributes.get("content") or "") for m in matches][:5],
            }
            return (found, actual, None if found else f"Meta tag '{meta_name}' not found")

        return False, {}, f"Unknown assertion condition: {condition}"

    except Exception as e:
        return False, {}, f"Error evaluating assertion: {str(e)}"


def assert_contract(assertions: list[dict[str, Any]], url: str = "", html: str = "") -> dict[str, Any]:
    """Run contract assertions against current page state."""
    results = []
    all_passed = True
    for assertion in assertions:
        name = assertion.get("name", "unnamed")
        condition = assertion.get("condition", "")
        expected = assertion.get("expected", {})
        passed, actual, error = evaluate_assertion(condition, expected, url, html)
        if not passed:
            all_passed = False
        results.append({
            "name": name,
            "condition": condition,
            "passed": passed,
            "actual": actual,
            "error": error,
        })
    failed_count = sum(1 for r in results if not r["passed"])
    return {
        "assertions": results,
        "passed": all_passed,
        "failed_count": failed_count,
    }


def contract_template(url: str = "", html: str = "", limit: int = 10) -> dict[str, Any]:
    """Derive a starter contract from the REAL page: its actual buttons,
    forms, and links become assertion templates with true expected values."""
    tree = LexborHTMLParser(html or "")
    assertions: list[dict[str, Any]] = []
    for form in tree.css("form")[:limit]:
        assertions.append({
            "name": f"form submits to {_resolve_action(form, url)}",
            "condition": "form_submits_to",
            "expected": _resolve_action(form, url),
        })
        if _form_method(form) == "POST":
            assertions.append({
                "name": "form posts",
                "condition": "button_posts_to",
                "expected": _resolve_action(form, url),
            })
    seen_labels: set[str] = set()
    for btn in tree.css(_BUTTON_SELECTOR):
        label = _label_of(btn)
        if label and label.lower() not in seen_labels and len(assertions) < limit * 3:
            seen_labels.add(label.lower())
            assertions.append({"name": f"button {label}", "condition": "has_button", "expected": label})
    for a in tree.css("a")[:limit]:
        label = _norm(a.text(deep=True))
        if label:
            assertions.append({"name": f"link {label}", "condition": "has_link", "expected": label})
    return {
        "url": url,
        "assertions": assertions[: limit * 3],
        "total": len(assertions),
        "returned": min(len(assertions), limit * 3),
        "note": "templates derived from the loaded document's real controls; edit expected values to tighten the contract",
    }
