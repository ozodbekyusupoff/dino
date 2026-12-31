// No console window on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(target_os = "android")]
fn main() {}

#[cfg(not(target_os = "android"))]
fn main() {
    use std::io::{BufRead, Write};
    #[cfg(windows)]
    unsafe { let _ = windows::Win32::System::Console::AttachConsole(windows::Win32::System::Console::ATTACH_PARENT_PROCESS); }
    let args: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("-psn")).collect();
    let dir = std::env::var_os("DINO_HOME").map(Into::into).unwrap_or_else(|| dirs::data_local_dir().unwrap_or_else(|| ".".into()).join("Dino"));
    if let Err(e) = std::fs::create_dir_all(&dir) { eprintln!("dino: {}: {e}", dir.display()); std::process::exit(1) }
    let up = || dino::mcp::send(&dir, r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#).is_ok();
    // Starts the browser if it is not open yet.
    let ensure = || {
        if up() || std::env::var_os("DINO_ADDR").is_some() { return }
        if let Ok(exe) = std::env::current_exe() { let _ = std::process::Command::new(exe).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn(); }
        for _ in 0..150 { std::thread::sleep(std::time::Duration::from_millis(100)); if up() { break } }
    };
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => println!("dino {}", env!("CARGO_PKG_VERSION")),
        Some("--help" | "-h") => println!("dino [address…]          open the browser\ndino mcp                 MCP server for AI apps (stdio)\ndino call TOOL ['JSON']  use one tool from a script, e.g. dino call go '{{\"url\":\"example.com\"}}'"),
        Some("mcp") => {
            ensure();
            let mut threads = vec![];
            for line in std::io::stdin().lock().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
                let dir = dir.clone();
                threads.push(std::thread::spawn(move || {
                    let out = dino::mcp::send(&dir, &line).unwrap_or_else(|e| {
                        let id = serde_json::from_str::<serde_json::Value>(&line).ok().and_then(|v| v.get("id").cloned());
                        id.map_or(String::new(), |id| serde_json::json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": e } }).to_string())
                    });
                    if !out.is_empty() { let mut o = std::io::stdout().lock(); let _ = writeln!(o, "{out}"); let _ = o.flush(); }
                }));
                threads.retain(|t| !t.is_finished());
            }
            for t in threads { let _ = t.join(); }
        }
        Some("call") => {
            ensure();
            let a: serde_json::Value = match serde_json::from_str(args.get(2).map_or("{}", |s| s)) { Ok(v) => v, Err(e) => { eprintln!("dino: bad JSON: {e}"); std::process::exit(2) } };
            let m = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": args.get(1), "arguments": a } });
            let r = dino::mcp::send(&dir, &m.to_string()).unwrap_or_else(|e| { eprintln!("dino: {e}"); std::process::exit(1) });
            let v: serde_json::Value = serde_json::from_str(&r).unwrap_or_default();
            let c = &v["result"]["content"][0];
            println!("{}", c["text"].as_str().or(c["data"].as_str()).unwrap_or(&r));
            if v["result"]["isError"] == true { std::process::exit(1) }
        }
        _ => {
            // Already open: hand the addresses over and leave.
            let m = serde_json::json!({ "jsonrpc": "2.0", "id": 0, "method": "dino/open", "params": { "urls": if args.is_empty() { vec!["dino://newtab".to_string()] } else { args.clone() } } });
            if dino::mcp::send(&dir, &m.to_string()).is_ok() { return }
            desktop::main(dir, args)
        }
    }
}
