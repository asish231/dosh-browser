"""OpenAI-style tools for an LLM agent. Primary product surface."""

from __future__ import annotations

SHELL_TOOL = {
    "name": "browser_shell",
    "description": (
        "Agent-native browser terminal. Use command=help for JSON commands: open, actions, act, select, net, "
        "console, eval, skill.*, db, storage, snapshot/diff, checkpoint/restore, state.snapshot/diff/rollback, "
        "layers, frames, tabs, video, video.transcript/audio_only/sweep, read (diff=true + since_hashes), "
        "history, cookies, wait, caps, heap, screenshot, frame.eval, ref, trace, watch, assist, "
        "sdk.compile/list/call/remove, step, step.reset, cost, cost.record/history/reset, "
        "contract.assert/template, research.plan/checkpoint/resume/track/list/delete, "
        "attestation.inspect/handshake/resume, psta.register, gate. "
        "No OS shell. Capture begins on attachment. Scripts run in an isolated bounded control realm."
    ),
    "parameters": {
        "type": "object",
        "properties": {
            "session_id": {"type": "string"},
            "command": {"type": "string"},
            "arguments": {"type": "object"},
        },
        "required": ["session_id", "command"],
    },
}

TOOLS: list[dict] = [
    {"type": "function", "function": SHELL_TOOL},
    {
        "type": "function",
        "function": {
            "name": "browser_search",
            "description": (
                "Search the web for an agent. Waterfall Google -> Bing -> DuckDuckGo -> Yahoo -> DDG Lite "
                "with automatic fallback when an engine blocks. Prefer this over opening google.com. "
                "Returns numbered hits [n] with url + snippet. Accepts q (or query)."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "q": {"type": "string", "description": "Search query (query is an accepted alias)"},
                    "query": {"type": "string", "description": "Alias for q"},
                    "max_hits": {"type": "integer", "default": 8},
                    "engine": {"type": "string", "enum": ["auto", "google", "bing", "ddg", "yahoo", "lite"], "default": "auto"},
                },
                "anyOf": [{"required": ["q"]}, {"required": ["query"]}],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_images",
            "description": (
                "Image search over HTTP (no Chromium). Waterfall brave-images -> bing-images -> "
                "ddg-images -> google-images. Returns numbered hits with title [source], direct "
                "image url, and proxy snippet. Google/DDG may report blocked with reason."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "q": {"type": "string"},
                    "max_hits": {"type": "integer", "default": 8},
                    "engine": {"type": "string", "enum": ["auto", "brave", "bing-images", "ddg-images", "google-images"], "default": "auto"},
                },
                "required": ["q"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_read",
            "description": (
                "Open a URL. Runs page JS in the built-in doshgentv8 V8 mini-DOM (not Chromium). "
                "Returns compact text, numbered links [n], forms, inspect refs [eN], and any bot challenge."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "url": {"type": "string"},
                    "max_chars": {"type": "integer", "default": 8000},
                    "js": {"type": "string", "enum": ["auto", "always", "never"], "default": "auto"},
                },
                "required": ["url"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_session_create",
            "description": "Start a multi-step agent session (cookies, history, click/type).",
            "parameters": {"type": "object", "properties": {}},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_goto",
            "description": "Session: open a URL.",
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "url": {"type": "string"},
                    "js": {"type": "string", "enum": ["auto", "always", "never"], "default": "auto"},
                },
                "required": ["session_id", "url"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_open",
            "description": "Session: follow numbered link [n] from the current page view.",
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "n": {"type": "integer"},
                },
                "required": ["session_id", "n"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_inspect",
            "description": (
                "List clickable/typeable refs [eN] on the current top-level page. "
                "Use browser_captcha for challenge iframe internals."
            ),
            "parameters": {
                "type": "object",
                "properties": {"session_id": {"type": "string"}},
                "required": ["session_id"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_actions",
            "description": (
                "List the complete action surface of a session's current page: every control "
                "reachable, with a stable ref, its kind (navigate/submit/activate/drag/"
                "dropzone/embed) and its target. Prefer this over browser_inspect when you "
                "need to act: inspect refs are numbered in document order and stop at 80, "
                "while this enumerates the whole page and reports what it omitted. Controls "
                "with 'needs real engine' have no href and no form, so browser_click cannot "
                "reach them; use browser_act, which routes to a real browser."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "max_actions": {"type": "integer", "default": 200},
                },
                "required": ["session_id"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_act",
            "description": (
                "Carry out one action from browser_actions by ref. Navigates for links, fills "
                "and submits for form fields (pass text), uploads files for file inputs (pass files), "
                "and uses a real browser for activate and drag controls. Pass dx/dy for a drag."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "ref": {"type": "string", "description": "Action ref from browser_actions"},
                    "text": {"type": "string", "description": "Value for a form field"},
                    "dx": {"type": "number", "description": "Horizontal drag distance in px"},
                    "dy": {"type": "number", "description": "Vertical drag distance in px"},
                    "files": {
                        "type": "array",
                        "description": "Optional list of files to upload for a file input",
                        "items": {
                            "type": "object",
                            "properties": {
                                "name": {"type": "string"},
                                "content": {"type": "string", "description": "Plain text content (text files only)"},
                                "content_b64": {"type": "string", "description": "Base64 raw bytes; required for binary files"},
                                "type": {"type": "string"},
                            },
                            "required": ["name"],
                        },
                    },
                    "max_chars": {"type": "integer", "default": 8000},
                },
                "required": ["session_id", "ref"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_upload",
            "description": (
                "Upload a file or files to an <input type='file'> control on the current page. "
                "Simulates native file picker selection and fires input/change events. "
                "Accepts local file path or in-memory file list with name and content (text) "
                "or content_b64 (base64 raw bytes for binary/video/image files, byte-exact)."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "ref": {"type": "string", "description": "Element ref or action ref of file input"},
                    "file_path": {"type": "string", "description": "Path to local file on disk to upload"},
                    "files": {
                        "type": "array",
                        "description": "List of file descriptors to upload",
                        "items": {
                            "type": "object",
                            "properties": {
                                "name": {"type": "string"},
                                "content": {"type": "string", "description": "Plain text content (text files only)"},
                                "content_b64": {"type": "string", "description": "Base64 raw bytes; required for binary files"},
                                "type": {"type": "string"},
                            },
                            "required": ["name"],
                        },
                    },
                    "max_chars": {"type": "integer", "default": 8000},
                },
                "required": ["session_id", "ref"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_press_key",
            "description": (
                "Press a named key on a control: enter, tab, escape, backspace, delete, space, "
                "arrowup, arrowdown, arrowleft, arrowright, home, end, pageup, pagedown. "
                "Enter in a text input submits its form; Tab moves focus; arrows change selects."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "ref": {"type": "string", "description": "Element ref ([eN] or action ref)"},
                    "key": {"type": "string", "default": "enter"},
                    "max_chars": {"type": "integer", "default": 8000},
                },
                "required": ["session_id", "ref"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_respond_dialog",
            "description": (
                "List page dialogs (alert/confirm/prompt) or stage an answer. The engine is "
                "synchronous: stage the answer, then re-run the action that triggers the dialog."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "accept": {"type": "boolean", "description": "True to accept, False to dismiss (stages an answer)"},
                    "dismiss": {"type": "boolean", "description": "Alternative to accept: true dismisses"},
                    "text": {"type": "string", "description": "Text to return for prompt() dialogs"},
                },
                "required": ["session_id"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_download",
            "description": (
                "Download a file with the session's cookies: streams to disk, reports path, "
                "byte count, sha256, content type, and optional hash verification. "
                "No malware verdict engine; the hash is provided instead."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "url": {"type": "string"},
                    "expected": {"type": "string", "description": "Expected hash (hex or base64, sha256- prefix allowed)"},
                    "dest_dir": {"type": "string", "description": "Optional destination directory"},
                },
                "required": ["session_id", "url"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_get_video",
            "description": (
                "Download a video from a legitimate platform: direct media files stream through "
                "the session transport; pages and HLS/DASH/platform URLs extract via yt-dlp with "
                "the session's cookies. Reports path, bytes, sha256, extractor metadata, and "
                "honest errors. Policy: DRM services and known piracy mirrors are refused; "
                "absent yt-dlp is reported as a missing capability, never faked. "
                "No malware verdict engine; the hash is provided instead."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "url": {"type": "string"},
                    "dest_dir": {"type": "string", "description": "Optional destination directory"},
                    "format": {"type": "string", "description": "yt-dlp format selector (default bv*+ba/b)"},
                    "use_session": {"type": "boolean", "description": "Pass the session's cookies to the extractor (default true)"},
                    "max_bytes": {"type": "integer", "description": "Byte cap, enforced by the extractor and post-hoc"},
                    "timeout": {"type": "number", "description": "Extractor subprocess timeout in seconds"},
                },
                "required": ["session_id", "url"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_login",
            "description": (
                "Log in to a site with credentials obtained from the user. Detects the login "
                "form, fills username/password through the page's own lanes, submits, and "
                "returns an honest verdict: verified, otp_required (with a checkpoint id), "
                "failed, account_locked, or human_only. If OTP is required, ask the user for "
                "the code and call browser_submit_otp. Never invent credentials."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "url": {"type": "string", "description": "Login page URL"},
                    "username": {"type": "string", "description": "Username/email, from the user"},
                    "password": {"type": "string", "description": "Password, from the user; never echoed back"},
                },
                "required": ["session_id", "url", "username", "password"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_submit_otp",
            "description": (
                "Submit a verification code the user received. One call fills, submits, and "
                "verifies. Max 3 attempts per checkpoint; ~10 minute expiry. The code comes "
                "from the user — never guess it."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "checkpoint": {"type": "string", "description": "Checkpoint id from browser_login"},
                    "code": {"type": "string", "description": "The code the user received"},
                },
                "required": ["session_id", "checkpoint", "code"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_login_state",
            "description": (
                "Probe whether the session is logged in at a URL (no credentials used). "
                "Loads the page and reads logged-in evidence: markers, logout links, auth cookies."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "url": {"type": "string"},
                },
                "required": ["session_id", "url"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_frames",
            "description": (
                "List iframe documents loaded in isolated doshgentv8 contexts. Returns [fN] refs, "
                "parent refs, URLs, status, JS counts, challenge flags, and HTML excerpts."
            ),
            "parameters": {
                "type": "object",
                "properties": {"session_id": {"type": "string"}},
                "required": ["session_id"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_frame_source",
            "description": "Read the loaded HTML source for iframe ref [fN].",
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "ref": {"type": "string", "description": "e.g. f2"},
                    "max_chars": {"type": "integer", "default": 20000},
                },
                "required": ["session_id", "ref"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_captcha",
            "description": (
                "Inspect a CAPTCHA as a separate structured object. Returns provider/site key, "
                "challenge frames, checkbox state, prompt, sprite metadata, tile crop offsets, "
                "controls, and hidden-field metadata. Inspection only; never solves or bypasses."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {
                        "type": "string",
                        "description": "Inspect the current page in this session.",
                    },
                    "url": {
                        "type": "string",
                        "description": "One-shot alternative when no session is available.",
                    },
                    "max_chars": {"type": "integer", "default": 8000},
                    "js": {
                        "type": "string",
                        "enum": ["auto", "always", "never"],
                        "default": "auto",
                    },
                },
                "anyOf": [{"required": ["session_id"]}, {"required": ["url"]}],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_click_captcha",
            "description": (
                "Click the 'I'm not a robot' checkbox in a reCAPTCHA challenge. "
                "Finds the captcha iframe and clicks the checkbox element inside it. "
                "Use after browser_captcha confirms a reCAPTCHA is present."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {
                        "type": "string",
                        "description": "Session to click captcha in.",
                    },
                    "max_chars": {"type": "integer", "default": 8000},
                },
                "required": ["session_id"],
            },
        },
    },

    {
        "type": "function",
        "function": {
            "name": "browser_click_captcha_tile",
            "description": (
                "Click a specific tile in a reCAPTCHA image-select challenge. "
                "Use after browser_captcha_solve returns tile selections."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "tile_index": {"type": "integer", "description": "Tile index to click (1-based or 0-based as returned)."},
                    "max_chars": {"type": "integer", "default": 8000},
                },
                "required": ["session_id", "tile_index"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_click_captcha_tiles",
            "description": (
                "Click multiple tiles in a reCAPTCHA image-select challenge. "
                "Pass tile indices from browser_captcha_solve results."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "tile_indices": {"type": "array", "items": {"type": "integer"}, "description": "Tile indices to click."},
                    "max_chars": {"type": "integer", "default": 8000},
                },
                "required": ["session_id", "tile_indices"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_click_captcha_verify",
            "description": (
                "Click the Verify/Submit button in a reCAPTCHA image-select challenge after selecting tiles."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "max_chars": {"type": "integer", "default": 8000},
                },
                "required": ["session_id"],
            },
        },
    },

    {
        "type": "function",
        "function": {
            "name": "browser_click_captcha_solution",
            "description": (
                "Click tiles from a solve result and submit the captcha challenge."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "solution": {"type": "object", "description": "Solution dict from browser_captcha_solve"},
                    "max_chars": {"type": "integer", "default": 8000},
                },
                "required": ["session_id", "solution"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_captcha_code",
            "description": (
                "When a CAPTCHA is present, dump its loaded source: parent widget HTML, "
                "iframe documents, checkbox/token/tile markup, related scripts, and sprite "
                "bytes as base64. This returns code for inspection; it does not solve or bypass."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {
                        "type": "string",
                        "description": "Dump CAPTCHA code from the current session page.",
                    },
                    "url": {
                        "type": "string",
                        "description": "One-shot alternative when no session is available.",
                    },
                    "js": {
                        "type": "string",
                        "enum": ["auto", "always", "never"],
                        "default": "auto",
                    },
                },
                "anyOf": [{"required": ["session_id"]}, {"required": ["url"]}],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_captcha_solve",
            "description": (
                "Attempt to solve a tile-based visual CAPTCHA (reCAPTCHA v2, hCaptcha) using "
                "a vision model. Requires a prior browser_captcha call to fetch the sprite image. "
                "Returns tile selections to click. This only handles image-select captchas with "
                "visible tiles, not slider puzzles or audio challenges. Requires an OpenAI-compatible "
                "vision model endpoint configured."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {
                        "type": "string",
                        "description": "Session with a loaded CAPTCHA page.",
                    },
                    "model": {
                        "type": "string",
                        "description": (
                            "Vision model id to use. Must support images. "
                            "Default: auto-selects from configured models."
                        ),
                        "default": "auto",
                    },
                    "max_attempts": {
                        "type": "integer",
                        "description": "Max solve attempts before giving up.",
                        "default": 1,
                    },
                },
                "required": ["session_id"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_click",
            "description": (
                "Click top-level inspect ref [eN]. Links navigate and local checkboxes toggle. "
                "This does not solve or submit CAPTCHA verification."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "ref": {"type": "string", "description": "e.g. e3"},
                },
                "required": ["session_id", "ref"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_type",
            "description": "Type into inspect ref [eN] (input/textarea).",
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "ref": {"type": "string"},
                    "text": {"type": "string"},
                },
                "required": ["session_id", "ref", "text"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_submit",
            "description": "Submit numbered form [n] with field values.",
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "n": {"type": "integer"},
                    "fields": {"type": "object", "additionalProperties": {"type": "string"}},
                },
                "required": ["session_id", "n"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_back",
            "description": "Session: go back one page.",
            "parameters": {
                "type": "object",
                "properties": {"session_id": {"type": "string"}},
                "required": ["session_id"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_scroll",
            "description": (
                "Session: scroll the page (default one viewport down). Fires the scroll "
                "event and IntersectionObserver notifications so lazy content loads."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "y": {"type": "integer", "default": 800},
                    "x": {"type": "integer", "default": 0},
                },
                "required": ["session_id"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_query",
            "description": (
                "Retrieve matching ACD blocks from the current page by substring. "
                "Use this instead of re-reading the whole page: returns block ids [bN], "
                "text/tables/actions relevant to the term."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "term": {"type": "string"},
                    "limit": {"type": "integer", "default": 40},
                },
                "required": ["session_id", "term"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_slice",
            "description": (
                "Read a contiguous range of ACD blocks by block id, e.g. start=b12 end=b40. "
                "Use for pagination over long pages."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "start": {"type": "string"},
                    "end": {"type": "string"},
                    "limit": {"type": "integer", "default": 120},
                },
                "required": ["session_id"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_extract",
            "description": "Extract fields from a URL. CSS selector or builtin: title, description, url, headings, text.",
            "parameters": {
                "type": "object",
                "properties": {
                    "url": {"type": "string"},
                    "fields": {"type": "object", "additionalProperties": {"type": "string"}},
                },
                "required": ["url", "fields"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_dialogs",
            "description": (
                "List pending page dialogs (alert/confirm/prompt) recorded by the engine. "
                "Stage answers with browser_respond_dialog, then re-run the triggering action."
            ),
            "parameters": {
                "type": "object",
                "properties": {"session_id": {"type": "string"}},
                "required": ["session_id"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_login_wall",
            "description": (
                "Report the login wall detected on the current page (provider, form evidence), "
                "or null when none was detected. Detection only — never fills credentials."
            ),
            "parameters": {
                "type": "object",
                "properties": {"session_id": {"type": "string"}},
                "required": ["session_id"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_video_transcript",
            "description": (
                "Fetch a video's transcript/subtitles via yt-dlp (--write-subs --skip-download). "
                "Captures the real subtitle file, sha256-hashes it, and returns plain text. "
                "No subtitles or absent yt-dlp is reported honestly, never faked. "
                "Policy: DRM services and known piracy mirrors are refused."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "url": {"type": "string"},
                    "langs": {"type": "string", "description": "yt-dlp subtitle language selector (default en.*)", "default": "en.*"},
                    "dest_dir": {"type": "string"},
                    "use_session": {"type": "boolean", "description": "Pass session cookies to the extractor (default true)"},
                    "max_bytes": {"type": "integer"},
                    "timeout": {"type": "number"},
                },
                "required": ["session_id", "url"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_video_audio_only",
            "description": (
                "Download the best AUDIO-ONLY format (yt-dlp -f ba), hashed and size-checked. "
                "Strict ba: no silent fallback to a muxed video file. Direct audio-file URLs stream "
                "through the session transport. Absent yt-dlp is reported as a missing capability."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "url": {"type": "string"},
                    "dest_dir": {"type": "string"},
                    "use_session": {"type": "boolean"},
                    "max_bytes": {"type": "integer"},
                    "timeout": {"type": "number"},
                },
                "required": ["session_id", "url"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_video_sweep",
            "description": (
                "Queue N URLs through the video download lane: per-URL sha256/size/verdict, "
                "persisted to the workspace audit table. A total byte budget stops the queue "
                "honestly (remaining URLs reported skipped). Max 50 URLs per call."
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "session_id": {"type": "string"},
                    "urls": {"type": "array", "items": {"type": "string"}, "description": "URLs to download and verify"},
                    "dest_dir": {"type": "string"},
                    "use_session": {"type": "boolean"},
                    "max_bytes": {"type": "integer", "description": "Per-URL byte cap"},
                    "total_max_bytes": {"type": "integer", "description": "Total byte budget across the sweep"},
                    "timeout": {"type": "number"},
                },
                "required": ["session_id", "urls"],
            },
        },
    },
]


# ---------------------------------------------------------------------------
# MCP-only extras: the stdio MCP server hosts ONE shared session and offers a
# few convenience tools beyond the shared agent surface. Schemas live HERE
# (single source of truth); mcp.py derives its tool list from TOOLS + these.
# ---------------------------------------------------------------------------

MCP_EXTRA_TOOLS: list[dict] = [
    {
        "type": "function",
        "function": {
            "name": "browser_navigate",
            "description": "Open a URL, execute client-side JavaScript in the doshgentv8 mini-DOM, and return the structured Page snapshot.",
            "parameters": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "The absolute HTTP/HTTPS URL to open"},
                    "js": {"type": "string", "enum": ["auto", "always", "never"], "default": "auto"},
                    "max_chars": {"type": "integer", "default": 8000},
                },
                "required": ["url"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_tabs",
            "description": "Manage multi-tab browsing: list open tabs, open a new tab, switch tabs, or close a tab.",
            "parameters": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "enum": ["list", "new", "switch", "close"]},
                    "tab_id": {"type": "string", "description": "Target tab ID for switch or close"},
                    "url": {"type": "string", "description": "Optional initial URL for a new tab"},
                },
                "required": ["action"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_tls_proceed",
            "description": "Add a host to the runtime TLS proceed allowlist so overridable certificate errors (untrusted chain, expired, etc.) are accepted without an interstitial. Only works for overridable errors; wrong-host and HSTS-pinned hosts are never overridable.",
            "parameters": {
                "type": "object",
                "properties": {
                    "host": {"type": "string", "description": "Hostname to allow (e.g. 'erp.aktu.ac.in')"},
                },
                "required": ["host"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_solve_recaptcha",
            "description": "Solve the current page's reCAPTCHA v2 challenge through the challenge protocol (anchor -> reload -> payload -> userverify) with vision tile classification. Returns whether a g-recaptcha-response token was obtained (never the token itself). Server-side acceptance is the site's decision.",
            "parameters": {
                "type": "object",
                "properties": {
                    "max_rounds": {"type": "integer", "default": 8, "description": "Challenge rounds to attempt"},
                },
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_add_captcha_token",
            "description": "Add a captcha token to session cookies for retrying blocked requests.",
            "parameters": {
                "type": "object",
                "properties": {
                    "token": {"type": "string", "description": "The solved captcha token value"},
                    "provider": {"type": "string", "enum": ["datadome", "recaptcha", "hcaptcha", "cloudflare"], "description": "The captcha provider"},
                },
                "required": ["token", "provider"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_stealth",
            "description": "Configure or inspect humanised stealth mode (biological Bézier trajectories with tremor, keystroke cadences, smoothed wheel scrolling). Defaults to false for maximum speed.",
            "parameters": {
                "type": "object",
                "properties": {
                    "enabled": {"type": "boolean", "description": "True to enable humanised stealth mode, False for fast execution mode. Omit to query current state."},
                },
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_token_usage",
            "description": "Report total tokens burned by dosh-browser during this session across all web navigation, scraping, and reading tasks.",
            "parameters": {"type": "object", "properties": {}},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "browser_acd",
            "description": "Retrieve the full Agent Content Document (ACD 2.0) with micro-ML semantic classifications (ArticleBody, ProductCard, SearchResult), DOM tag provenance (CSS path & XPath), and clustered collections.",
            "parameters": {
                "type": "object",
                "properties": {
                    "max_blocks": {"type": "integer", "default": 200},
                },
            },
        },
    },
]


def tool_names() -> list[str]:
    """Every shared agent tool name (the dispatch surface contract)."""
    return [t["function"]["name"] for t in TOOLS]
