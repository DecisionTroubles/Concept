mod server;

use concept_workspace::Workspace;
use server::McpServer;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

fn default_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CONCEPT_DATA_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("com.tauri-app.my");
    }
    #[cfg(not(target_os = "windows"))]
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("com.tauri-app.my");
    } else if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local/share/com.tauri-app.my");
    }
    PathBuf::from(".concept-data")
}

fn parse_args() -> (PathBuf, Option<String>) {
    let mut args = std::env::args().skip(1);
    let mut data_dir = default_data_dir();
    let mut pack_id = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => {
                if let Some(val) = args.next() {
                    data_dir = PathBuf::from(val);
                }
            }
            "--pack" => {
                pack_id = args.next();
            }
            _ => {}
        }
    }
    (data_dir, pack_id)
}

fn main() {
    let (data_dir, pack_id) = parse_args();
    let ws = match Workspace::open(&data_dir) {
        Ok(ws) => ws,
        Err(err) => {
            eprintln!("concept-mcp failed to open {}: {err}", data_dir.display());
            std::process::exit(1);
        }
    };
    if let Some(pack) = pack_id {
        if let Err(err) = ws.select_pack(&pack) {
            eprintln!("concept-mcp failed to select pack '{pack}': {err}");
            std::process::exit(1);
        }
    } else if let Err(err) = ws.ensure_default_pack() {
        eprintln!("concept-mcp failed to initialize default pack: {err}");
        std::process::exit(1);
    }

    let server = McpServer::new(ws);
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(response) = server.handle_line(trimmed) {
            if serde_json::to_writer(&mut out, &response).is_err() {
                break;
            }
            if out.write_all(b"\n").is_err() || out.flush().is_err() {
                break;
            }
        }
    }
}
