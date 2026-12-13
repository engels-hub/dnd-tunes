//! Local web UI: static page + POST /api/<tool> -> ops::call. Loopback only.
use crate::{db, ops};
use serde_json::{json, Value};
use std::io::Read;
use std::sync::Arc;
use tiny_http::{Header, Method, Response, Server};

/// The Svelte UI, built by `build.rs` and compiled into the binary.
fn asset(path: &str) -> Option<(&'static str, &'static str)> {
    Some(match path {
        "/" => ("text/html; charset=utf-8", include_str!(concat!(env!("OUT_DIR"), "/ui/index.html"))),
        "/app.js" => ("text/javascript; charset=utf-8", include_str!(concat!(env!("OUT_DIR"), "/ui/app.js"))),
        "/app.css" => ("text/css; charset=utf-8", include_str!(concat!(env!("OUT_DIR"), "/ui/app.css"))),
        _ => return None,
    })
}

// sdk.scdn.co: Spotify's Web Playback SDK (script + the iframe that streams).
const CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self' https://sdk.scdn.co; frame-src https://sdk.scdn.co; img-src 'self' data: https://i.scdn.co https://mosaic.scdn.co https://*.spotifycdn.com https://*.dzcdn.net";

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap()
}

pub fn serve(port: u16) -> Result<(), String> {
    let addr = format!("127.0.0.1:{port}");
    let server = Arc::new(Server::http(&addr).map_err(|e| format!("listen {addr}: {e}"))?);
    eprintln!("dnd-tunes UI: http://{addr}");
    let allowed_hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    // A few workers, each with its own DB connection, so a long analyze run doesn't freeze the page.
    let workers: Vec<_> = (0..3).map(|_| {
        let server = server.clone();
        let allowed = allowed_hosts.clone();
        std::thread::spawn(move || {
            let mut ctx = match db::open() { Ok(c) => ops::Ctx::new(c), Err(e) => { eprintln!("{e}"); return; } };
            for mut req in server.incoming_requests() {
                let host = req.headers().iter().find(|h| h.field.equiv("Host")).map(|h| h.value.as_str().to_string()).unwrap_or_default();
                // DNS-rebinding / cross-site protection: only our own origin may talk to us.
                if !allowed.contains(&host) {
                    let _ = req.respond(Response::from_string("forbidden host").with_status_code(403));
                    continue;
                }
                let url = req.url().to_string();
                match (req.method(), url.as_str()) {
                    (Method::Get, p) if asset(p).is_some() => {
                        let (kind, body) = asset(p).unwrap();
                        let _ = req.respond(Response::from_string(body)
                            .with_header(header("Content-Type", kind))
                            .with_header(header("Cache-Control", "no-cache"))
                            .with_header(header("Content-Security-Policy", CSP))
                            .with_header(header("X-Frame-Options", "DENY")));
                    }
                    (Method::Post, p) if p.starts_with("/api/") => {
                        let origin_ok = req.headers().iter().find(|h| h.field.equiv("Origin"))
                            .map_or(true, |h| allowed.iter().any(|a| h.value.as_str() == format!("http://{a}")));
                        let json_ct = req.headers().iter().any(|h| h.field.equiv("Content-Type") && h.value.as_str().starts_with("application/json"));
                        if !origin_ok || !json_ct {
                            let _ = req.respond(Response::from_string("forbidden").with_status_code(403));
                            continue;
                        }
                        let tool = p.trim_start_matches("/api/").to_string();
                        let mut body = String::new();
                        let _ = req.as_reader().take(4_000_000).read_to_string(&mut body);
                        let args: Value = serde_json::from_str(&body).unwrap_or(json!({}));
                        let out = match ops::call(&mut ctx, &tool, &args) {
                            Ok(v) => json!({"ok": true, "result": v}),
                            Err(e) => json!({"ok": false, "error": e}),
                        };
                        let _ = req.respond(Response::from_string(out.to_string()).with_header(header("Content-Type", "application/json")));
                    }
                    _ => { let _ = req.respond(Response::from_string("not found").with_status_code(404)); }
                }
            }
        })
    }).collect();
    for w in workers { let _ = w.join(); }
    Ok(())
}
