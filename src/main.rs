mod cluster;
mod db;
mod enrich;
mod http;
mod mcp;
mod ops;
mod spotify;
mod web;

const HELP: &str = "dnd-tunes: D&D scene playlists for Spotify

USAGE:
  dnd-tunes login --client-id <ID>   Spotify login, ID only needed the first time Spotify login (PKCE; register http://127.0.0.1:8888/callback)
  dnd-tunes serve [--port 7878]      web UI on http://127.0.0.1:7878
  dnd-tunes mcp                      MCP server on stdio (for Claude)
  dnd-tunes setup-analyzer           one-time install of the local audio AI (Python venv + models)
  dnd-tunes enrich                   fetch ReccoBeats features and album art for all tracks
  dnd-tunes analyze [--limit N]      run the local audio AI on tracks not yet analyzed
  dnd-tunes status                   library summary
  dnd-tunes call <tool> '<json>'     run any tool directly (same names as the MCP tools)

Data: $DND_TUNES_HOME or ~/.local/share/dnd-tunes (library) and ~/.config/dnd-tunes (login).";

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn ctx() -> ops::Ctx {
    match db::open() {
        Ok(c) => ops::Ctx::new(c),
        Err(e) => die(&e),
    }
}

fn die(msg: &str) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(1)
}

fn print(r: Result<serde_json::Value, String>) {
    match r {
        Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap()),
        Err(e) => die(&e),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("login") => {
            let id = arg(&args, "--client-id").or_else(|| std::env::var("SPOTIFY_CLIENT_ID").ok()).or_else(spotify::saved_client_id);
            let id = match id {
                Some(i) => { spotify::save_client_id(&i).unwrap_or_else(|e| die(&e)); i }
                None => die("pass --client-id <ID> (from developer.spotify.com/dashboard)"),
            };
            spotify::login(&id).unwrap_or_else(|e| die(&e));
            eprintln!("logged in.");
        }
        Some("serve") => {
            let port = arg(&args, "--port").and_then(|p| p.parse().ok()).unwrap_or(7878);
            web::serve(port).unwrap_or_else(|e| die(&e));
        }
        Some("mcp") => mcp::serve(ctx()),
        Some("setup-analyzer") => enrich::setup_analyzer().unwrap_or_else(|e| die(&e)),
        Some("status") => print(ops::call(&mut ctx(), "status", &serde_json::json!({}))),
        Some("enrich") => {
            let mut c = ctx();
            print(ops::call(&mut c, "enrich_features", &serde_json::json!({})));
            print(ops::call(&mut c, "fetch_artwork", &serde_json::json!({})));
        }
        Some("analyze") => {
            let mut c = ctx();
            let total: i64 = arg(&args, "--limit").and_then(|l| l.parse().ok()).unwrap_or(i64::MAX);
            let mut done = 0;
            while done < total {
                let batch = (total - done).min(100);
                match ops::call(&mut c, "analyze_audio", &serde_json::json!({"limit": batch})) {
                    Ok(v) => {
                        eprintln!("{v}");
                        let n = v["analyzed"].as_i64().unwrap_or(0) + v["failed"].as_i64().unwrap_or(0) + v["no_preview"].as_i64().unwrap_or(0);
                        done += n;
                        if n == 0 || v["remaining"].as_i64().unwrap_or(0) == 0 { break; }
                    }
                    Err(e) => die(&e),
                }
            }
        }
        Some("call") => {
            let tool = args.get(1).unwrap_or_else(|| die("usage: dnd-tunes call <tool> '<json>'"));
            let a = args.get(2).map(|s| serde_json::from_str(s).unwrap_or_else(|e| die(&format!("bad json: {e}")))).unwrap_or(serde_json::json!({}));
            print(ops::call(&mut ctx(), tool, &a));
        }
        _ => println!("{HELP}"),
    }
}
