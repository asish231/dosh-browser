//! CLI binary for dosh-browser-core.
//! Direct port of `webresearch/cli.py` & `webresearch/__main__.py`.

use std::env;
use std::process;
use dosh_browser_core::read::{read, JsMode};
use dosh_browser_core::search::search;
use dosh_browser_core::session::Session;

fn parse_shell_line(line: &str) -> (&str, serde_json::Value) {
    let raw = line.trim();
    if let Some((cmd, rest)) = raw.split_once(' ') {
        let rest = rest.trim();
        if rest.starts_with('{') {
            (cmd, serde_json::from_str(rest).unwrap_or(serde_json::json!({})))
        } else if rest.contains('=') && cmd != "eval" && cmd != "frame.eval" {
            let mut map = serde_json::Map::new();
            for token in rest.split_whitespace() {
                if let Some((k, v)) = token.split_once('=') {
                    if let Ok(num) = v.parse::<i64>() {
                        map.insert(k.to_string(), serde_json::json!(num));
                    } else if let Ok(b) = v.parse::<bool>() {
                        map.insert(k.to_string(), serde_json::json!(b));
                    } else {
                        map.insert(k.to_string(), serde_json::json!(v));
                    }
                }
            }
            if !map.is_empty() {
                (cmd, serde_json::Value::Object(map))
            } else {
                (cmd, serde_json::json!({ "value": rest }))
            }
        } else {
            match cmd {
                "open" => (cmd, serde_json::json!({ "url": rest })),
                "act" => (cmd, serde_json::json!({ "ref": rest })),
                "ref" => (cmd, serde_json::json!({ "stable": rest })),
                "tabs" => (cmd, serde_json::json!({ "id": rest })),
                "assist" => (cmd, serde_json::json!({ "goal": rest })),
                "eval" => (cmd, serde_json::json!({ "source": rest })),
                "frame.eval" => (cmd, serde_json::json!({ "expr": rest })),
                "query" => (cmd, serde_json::json!({ "category": rest })),
                "slice" => (cmd, serde_json::json!({ "path": rest })),
                "wasm" => {
                    if let Ok(n) = rest.parse::<u64>() {
                        (cmd, serde_json::json!({ "fuel": n }))
                    } else {
                        (cmd, serde_json::json!({ "subcommand": rest }))
                    }
                }
                "clock" => {
                    if let Ok(n) = rest.parse::<u64>() {
                        (cmd, serde_json::json!({ "set": n }))
                    } else {
                        (cmd, serde_json::json!({ "subcommand": rest }))
                    }
                }
                "rng" => {
                    if let Ok(n) = rest.parse::<u64>() {
                        (cmd, serde_json::json!({ "seed": n }))
                    } else {
                        (cmd, serde_json::json!({ "seed": rest }))
                    }
                }
                "checkpoint" => (cmd, serde_json::json!({ "id": rest })),
                "restore" => (cmd, serde_json::json!({ "id": rest })),
                _ => (cmd, serde_json::json!({ "value": rest })),
            }
        }
    } else {
        (raw, serde_json::json!({}))
    }
}

fn find_python_executable() -> String {
    if let Ok(venv) = env::var("VIRTUAL_ENV") {
        for candidate in &["bin/python3", "bin/python", "Scripts/python.exe", "Scripts/python"] {
            let p = std::path::Path::new(&venv).join(candidate);
            if p.exists() {
                return p.to_string_lossy().to_string();
            }
        }
    }
    for candidate in &[".venv/bin/python3", ".venv/bin/python", ".venv/Scripts/python.exe", ".venv/Scripts/python"] {
        let p = std::path::Path::new(candidate);
        if p.exists() {
            return p.to_string_lossy().to_string();
        }
    }
    if cfg!(windows) {
        "python".to_string()
    } else {
        "python3".to_string()
    }
}

#[tokio::main]
async fn main() {
    let raw_args: Vec<String> = env::args().collect();
    let mut is_python_mode = false;
    let mut args: Vec<String> = Vec::new();

    for (idx, a) in raw_args.into_iter().enumerate() {
        if idx == 0 {
            args.push(a);
            continue;
        }
        if a == "-p" || a == "--python" || a == "--py" {
            is_python_mode = true;
        } else if a == "-d" || a == "--default" || a == "--rust" {
            is_python_mode = false;
        } else {
            args.push(a);
        }
    }

    if is_python_mode {
        let py_bin = find_python_executable();
        let mut py_cmd = std::process::Command::new(py_bin);
        py_cmd.arg("-m").arg("webresearch");
        for a in args.iter().skip(1) {
            py_cmd.arg(a);
        }
        match py_cmd.status() {
            Ok(status) => {
                process::exit(status.code().unwrap_or(0));
            }
            Err(e) => {
                eprintln!("Error executing Python companion SDK: {}", e);
                eprintln!("\nTo install or activate the Python companion SDK:");
                eprintln!("    pip install dosh-browser");
                eprintln!("Or reinstall via:");
                eprintln!("    curl -fsSL https://raw.githubusercontent.com/asish231/dosh-browser/main/install.sh | bash -s -- -p");
                process::exit(1);
            }
        }
    }

    if args.len() < 2 {
        eprintln!("dosh — Agent-native browser (pure Rust core, doshgentv8 V8 engine)");
        eprintln!("Usage: dosh [-p|--python] [-d|--rust] <command> [args...]");
        eprintln!("\nLanes:");
        eprintln!("  -d, --rust, --default     Official standalone pure-Rust browser (default)");
        eprintln!("  -p, --py, --python        Optional Python companion SDK (webresearch)");
        eprintln!("\nCommands:");
        eprintln!("  read <url> [--json]       Read and project an LLM-ready page model");
        eprintln!("  search <query> [--json]   Web search with DuckDuckGo fallback");
        eprintln!("  download <url>            Download file or PDF streaming to disk with SHA-256");
        eprintln!("  ask <prompt>              Let an agent research and answer using browser tools");
        eprintln!("  assist <goal> [--url U]   In-session DevTools walkthrough -> unified command");
        eprintln!("  shell [-c <command>]      Agent browser terminal (46 commands)");
        eprintln!("  attach [session_id]       Attach to a Dosh Loom daemon session (persistent)");
        eprintln!("  sessions                  List live sessions in the Dosh Loom daemon");
        eprintln!("  journal [--session ID]    Show the Dosh Loom event journal");
        eprintln!("  server / serve [--port N] Run REST HTTP API & tool invoke endpoints");
        eprintln!("  mcp                       Run Model Context Protocol server over stdio");
        eprintln!("  product / status          Show official lane and engine status");
        process::exit(1);
    }

    let cmd = &args[1];
    match cmd.as_str() {
        "--version" | "-v" | "version" => {
            println!("dosh {} (doshgentv8 1.0.0, pointer compression enabled)", env!("CARGO_PKG_VERSION"));
            process::exit(0);
        }
        "--help" | "-h" | "help" => {
            eprintln!("dosh — Agent-native browser (pure Rust core, doshgentv8 V8 engine)");
            eprintln!("Usage: dosh [-p|--python] [-d|--rust] <command> [args...]");
            eprintln!("\nLanes:");
            eprintln!("  -d, --rust, --default     Official standalone pure-Rust browser (default)");
            eprintln!("  -p, --py, --python        Optional Python companion SDK (webresearch)");
            eprintln!("\nCommands:");
            eprintln!("  read <url> [--json]       Read and project an LLM-ready page model");
            eprintln!("  search <query> [--json] [--engine <auto|bing|google|ddg|yahoo|lite>]");
            eprintln!("                            Web search with multi-engine waterfall fallback");
            eprintln!("  download <url>            Download file or PDF streaming to disk with SHA-256");
            eprintln!("  ask <prompt>              Let an agent research and answer using browser tools");
        eprintln!("  assist <goal> [--url U]   In-session DevTools walkthrough -> unified command");
            eprintln!("  shell [-c <command>]      Agent browser terminal (46 commands)");
            eprintln!("  server / serve [--port N] Run REST HTTP API & tool invoke endpoints");
            eprintln!("  mcp                       Run Model Context Protocol server over stdio");
            eprintln!("  product / status          Show official lane and engine status");
            eprintln!("  version / --version / -v  Show binary and engine version");
            process::exit(0);
        }
        "read" => {
            if args.len() < 3 {
                eprintln!("Usage: dosh read <url> [--json]");
                process::exit(1);
            }
            let url = &args[2];
            let as_json = args.iter().any(|a| a == "--json");
            match read(url, 8000, JsMode::Auto).await {
                Ok(page) => {
                    if as_json {
                        println!("{}", serde_json::to_string_pretty(&page).unwrap_or_default());
                    } else {
                        println!("{}", page.view);
                    }
                }
                Err(e) => {
                    eprintln!("Error reading {}: {}", url, e);
                    process::exit(1);
                }
            }
        }
        "search" => {
            if args.len() < 3 {
                eprintln!("Usage: dosh search <query> [--json] [--engine <auto|bing|google|ddg|yahoo|lite>]");
                process::exit(1);
            }
            let query = &args[2];
            let as_json = args.iter().any(|a| a == "--json");
            let engine = args.iter().position(|a| a == "--engine")
                .and_then(|idx| args.get(idx + 1).map(|s| s.as_str()))
                .unwrap_or("auto");
            let client = reqwest::Client::new();
            match search(&client, query, 8, engine).await {
                Ok(res) => {
                    if as_json {
                        println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
                    } else {
                        println!("{}", res.view);
                    }
                }
                Err(e) => {
                    eprintln!("Error searching {}: {}", query, e);
                    process::exit(1);
                }
            }
        }
        "download" => {
            if args.len() < 3 {
                eprintln!("Usage: dosh download <url> [--expected <hash>]");
                process::exit(1);
            }
            let url = &args[2];
            let expected = args.iter().position(|a| a == "--expected")
                .and_then(|idx| args.get(idx + 1).map(|s| s.as_str()));
            let client = reqwest::Client::new();
            let rec = dosh_browser_core::download::download(&client, url, expected, None, 50_000_000).await;
            println!("{}", serde_json::to_string_pretty(&rec).unwrap_or_default());
        }
        "ask" => {
            if args.len() < 3 {
                eprintln!("Usage: dosh ask <prompt>");
                process::exit(1);
            }
            let prompt = &args[2];
            let client = reqwest::Client::new();
            let session = std::sync::Arc::new(tokio::sync::Mutex::new(Session::new(client)));
            match dosh_browser_core::agent::ask(prompt, session).await {
                Ok(res) => {
                    println!("{}", res.answer);
                }
                Err(e) => {
                    eprintln!("Agent error: {}", e);
                    process::exit(1);
                }
            }
        }
        "assist" => {
            // In-session DevTools walkthrough. Optionally open a URL first.
            let url = args.iter().position(|a| a == "--url")
                .and_then(|idx| args.get(idx + 1).map(|s| s.as_str()));
            let goal = args.get(2).map(|s| s.as_str())
                .filter(|s| !s.starts_with("--"))
                .unwrap_or("inspect this page and collect tokens");
            let client = reqwest::Client::new();
            let mut session = Session::new(client);
            let store = dosh_browser_core::shell::ShellStore::new(None)
                .expect("Failed to initialize shell store");
            if let Some(u) = url {
                if let Err(e) = session.goto(u, 8000).await {
                    eprintln!("Error opening {}: {}", u, e);
                    process::exit(1);
                }
            }
            let result = dosh_browser_core::assist::plan_walkthrough(goal, &mut session, &store).await;
            println!("{}", serde_json::to_string_pretty(&result).unwrap_or_default());
        }
        "shell" => {
            let client = reqwest::Client::new();
            let mut session = Session::new(client);
            let db_path = args.iter().position(|a| a == "--database")
                .and_then(|idx| args.get(idx + 1).map(|s| s.as_str()));
            let store = dosh_browser_core::shell::ShellStore::new(db_path.map(std::path::PathBuf::from)).expect("Failed to initialize shell store");
            
            // Collect all -c commands
            let mut c_commands = Vec::new();
            let mut i = 0;
            while i < args.len() {
                if args[i] == "-c" && i + 1 < args.len() {
                    c_commands.push(args[i + 1].clone());
                    i += 2;
                } else {
                    i += 1;
                }
            }

            if !c_commands.is_empty() {
                for cmd_str in c_commands {
                    let (exec_cmd, shell_args) = parse_shell_line(&cmd_str);
                    match dosh_browser_core::shell::execute_command(exec_cmd, &shell_args, &mut session, &store).await {
                        Ok(val) => {
                            println!("{}", serde_json::to_string(&val).unwrap_or_default());
                            // Flow recorder: capture into any recording task
                            dosh_browser_core::shell::capture_recording_command(&store, &mut session, exec_cmd, &shell_args).await;
                        }
                        Err(e) => eprintln!("Error: {}", e),
                    }
                }
                return;
            }

            // Interactive stdin loop
            use std::io::BufRead;
            let stdin = std::io::stdin();
            for line in stdin.lock().lines() {
                if let Ok(l) = line {
                    let trimmed = l.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if trimmed == "exit" || trimmed == "quit" {
                        break;
                    }
                    let (exec_cmd, shell_args) = parse_shell_line(trimmed);
                    match dosh_browser_core::shell::execute_command(exec_cmd, &shell_args, &mut session, &store).await {
                        Ok(val) => {
                            println!("{}", serde_json::to_string(&val).unwrap_or_default());
                            // Flow recorder: capture into any recording task
                            dosh_browser_core::shell::capture_recording_command(&store, &mut session, exec_cmd, &shell_args).await;
                        }
                        Err(e) => eprintln!("Error: {}", e),
                    }
                }
            }
        }
        "attach" => {
            let session_id = args.get(2).map(|s| s.as_str());
            match dosh_browser_core::daemon_client::Session::attach(None, session_id) {
                Ok(mut sess) => {
                    println!("{{\"ok\":true,\"session_id\":\"{}\"}}", sess.session_id);
                    // Interactive: relay shell commands over the persistent connection.
                    use std::io::BufRead;
                    let stdin = std::io::stdin();
                    for line in stdin.lock().lines() {
                        let Ok(l) = line else { break };
                        let trimmed = l.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        if trimmed == "exit" || trimmed == "quit" || trimmed == "detach" {
                            let _ = sess.detach();
                            break;
                        }
                        let (exec_cmd, shell_args) = parse_shell_line(trimmed);
                        match sess.command(exec_cmd, Some(shell_args)) {
                            Ok(resp) => println!("{}", serde_json::to_string(&resp).unwrap_or_default()),
                            Err(e) => eprintln!("Error: {}", e),
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                }
            }
        }
        "sessions" => {
            let client = dosh_browser_core::daemon_client::DaemonClient::new(None);
            match client.list() {
                Ok(resp) => println!("{}", serde_json::to_string(&resp).unwrap_or_default()),
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                }
            }
        }
        "task" => {
            // tmux-like CLI over the durable task store:
            //   dosh task ls | new <goal> | attach <id> | pause <id> |
            //        checkpoint <id> | note <id> <text> | status <id> |
            //        log <id> | complete <id> | fail <id> | gc
            // Durable by default: the store is $DOSH_DB or ~/.dosh/shell.db,
            // so tasks survive across invocations (the tmux contract).
            let db_path = args
                .iter()
                .position(|a| a == "--database")
                .and_then(|idx| args.get(idx + 1).map(|s| s.to_string()))
                .or_else(|| std::env::var("DOSH_DB").ok())
                .unwrap_or_else(|| {
                    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                    format!("{home}/.dosh/shell.db")
                });
            if let Some(dir) = std::path::Path::new(&db_path).parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let store = dosh_browser_core::shell::ShellStore::new(Some(std::path::PathBuf::from(
                db_path.clone(),
            )))
            .expect("Failed to initialize task store");
            let client = reqwest::Client::new();
            let mut session = Session::new(client);

            let sub = args.get(2).map(|s| s.as_str()).unwrap_or("list").to_string();
            let rest: Vec<String> = args[3..].to_vec();
            let joined = rest.join(" ");
            let id0 = rest.first().map(|s| s.as_str()).unwrap_or("");
            let text_after_id = rest.get(1..).map(|r| r.join(" ")).unwrap_or_default();
            let (cmd, cmd_args): (String, serde_json::Value) = match sub.as_str() {
                "ls" | "list" => ("task.list".into(), serde_json::json!({})),
                "new" | "create" => ("task.create".into(), serde_json::json!({ "goal": joined })),
                "attach" | "resume" => ("task.attach".into(), serde_json::json!({ "id": id0 })),
                "pause" => ("task.pause".into(), serde_json::json!({ "id": id0 })),
                "checkpoint" | "cp" => ("task.checkpoint".into(), serde_json::json!({ "id": id0 })),
                "note" => (
                    "task.note".into(),
                    serde_json::json!({ "id": id0, "text": text_after_id }),
                ),
                "status" => ("task.status".into(), serde_json::json!({ "id": id0 })),
                "log" => ("task.log".into(), serde_json::json!({ "id": id0 })),
                "complete" | "done" => ("task.complete".into(), serde_json::json!({ "id": id0 })),
                "fail" => ("task.fail".into(), serde_json::json!({ "id": id0 })),
                "gc" => ("task.gc".into(), serde_json::json!({})),
                other => {
                    // Pass-through: `dosh task <cmd> k=v k=v` → `task.<cmd> {k:v,...}`
                    let mut map = serde_json::Map::new();
                    for tok in &rest {
                        if let Some((k, v)) = tok.split_once('=') {
                            map.insert(k.to_string(), serde_json::json!(v));
                        }
                    }
                    (format!("task.{other}"), serde_json::Value::Object(map))
                }
            };
            match dosh_browser_core::shell::execute_command(&cmd, &cmd_args, &mut session, &store).await {
                Ok(val) => println!("{}", serde_json::to_string_pretty(&val).unwrap_or_default()),
                Err(e) => {
                    eprintln!("Error: {e}");
                    process::exit(1);
                }
            }
        }
        "journal" => {
            // Journal lives in the SQLite file the daemon writes; read it with rusqlite.
            let db = std::env::var("WR_LOOM_DB").unwrap_or_else(|_| {
                let home = std::env::var("HOME").unwrap_or_default();
                format!("{}/.dosh/loom.db", home)
            });
            let session_filter = args.iter().position(|a| a == "--session")
                .and_then(|idx| args.get(idx + 1).map(|s| s.clone()));
            match dosh_browser_core::daemon_client::read_journal(&db, session_filter.as_deref()) {
                Ok(rows) => {
                    if rows.is_empty() {
                        println!("No journal entries found.");
                    } else {
                        for r in rows {
                            println!("{}", r);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                }
            }
        }
        "server" | "serve" => {
            let port: u16 = if let Some(pos) = args.iter().position(|a| a == "--port") {
                args.get(pos + 1).and_then(|p| p.parse().ok()).unwrap_or(4747)
            } else {
                4747
            };
            let addr = format!("127.0.0.1:{}", port);
            println!("Starting dosh HTTP server on {}...", addr);
            let store = dosh_browser_core::shell::ShellStore::new(None).expect("Failed to initialize shell store");
            let state = dosh_browser_core::server::AppState::new(store);
            let app = dosh_browser_core::server::app(state);
            let listener = tokio::net::TcpListener::bind(&addr)
                .await
                .unwrap_or_else(|_| panic!("Failed to bind to {}", addr));
            axum::serve(listener, app).await.expect("Server failed");
        }
        "mcp" => {
            let client = reqwest::Client::new();
            let session = std::sync::Arc::new(tokio::sync::Mutex::new(Session::new(client)));
            let store = std::sync::Arc::new(dosh_browser_core::shell::ShellStore::new(None).expect("Failed to init store"));
            use std::io::BufRead;
            let stdin = std::io::stdin();
            for line in stdin.lock().lines() {
                if let Ok(l) = line {
                    if l.trim().is_empty() {
                        continue;
                    }
                    match serde_json::from_str(&l) {
                        Ok(req) => {
                            if let Some(resp) = dosh_browser_core::mcp::handle_mcp_message(req, &session, &store).await {
                                println!("{}", serde_json::to_string(&resp).unwrap_or_default());
                            }
                        }
                        // S13: JSON-RPC 2.0 requires a -32700 Parse error
                        // reply for invalid JSON (id is unknowable → null).
                        // The old loop dropped the line silently, so a
                        // malformed client request looked like a hang.
                        Err(_) => {
                            println!("{{\"jsonrpc\":\"2.0\",\"id\":null,\"error\":{{\"code\":-32700,\"message\":\"Parse error\"}}}}");
                        }
                    }
                }
            }
        }
        "product" | "status" => {
            let status = dosh_browser_core::config::project_status();
            println!("{}", serde_json::to_string_pretty(&status).unwrap_or_default());
        }
        _ => {
            eprintln!("Unknown command: {}", cmd);
            process::exit(1);
        }
    }
}
