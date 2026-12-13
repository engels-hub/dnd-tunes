use crate::db::config_dir;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const REDIRECT_PORT: u16 = 8888;
const SCOPES: &str = "playlist-read-private playlist-modify-private playlist-modify-public user-library-read user-library-modify streaming user-read-email user-read-private user-read-playback-state user-modify-playback-state";

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}
fn api_base() -> String {
    std::env::var("SPOTIFY_API_BASE").unwrap_or_else(|_| "https://api.spotify.com/v1".into())
}
fn accounts_base() -> String {
    std::env::var("SPOTIFY_ACCOUNTS_BASE").unwrap_or_else(|_| "https://accounts.spotify.com".into())
}
fn rand_b64(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::getrandom(&mut b).expect("rng");
    B64.encode(b)
}

#[derive(Debug, Clone)]
pub struct Track {
    pub uri: String,
    pub name: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub isrc: Option<String>,
    pub image: Option<String>,
}

/// Album art closest to 300 px (Spotify lists 640/300/64).
fn pick_image(images: &Value) -> Option<String> {
    let mut v: Vec<(i64, &str)> = images.as_array()?.iter()
        .filter_map(|i| Some((i["width"].as_i64().unwrap_or(300), i["url"].as_str()?))).collect();
    v.sort_by_key(|(w, _)| (*w - 300).abs());
    v.first().map(|(_, u)| u.to_string())
}

fn parse_track(t: &Value) -> Option<Track> {
    let uri = t["uri"].as_str()?;
    if t["is_local"].as_bool().unwrap_or(false) || !uri.starts_with("spotify:track:") {
        return None;
    }
    Some(Track {
        uri: uri.to_string(),
        name: t["name"].as_str().unwrap_or("").to_string(),
        artist: t["artists"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
        album: t["album"]["name"].as_str().unwrap_or("").to_string(),
        duration_ms: t["duration_ms"].as_i64().unwrap_or(0),
        isrc: t["external_ids"]["isrc"].as_str().map(String::from),
        image: pick_image(&t["album"]["images"]),
    })
}

#[derive(Default)]
struct Tokens {
    access: String,
    refresh: String,
    expires_at: u64,
    scope: String,
}

pub struct Spotify {
    agent: ureq::Agent,
    client_id: String,
    tok: Tokens,
}

fn cfg_path() -> std::path::PathBuf {
    config_dir().join("spotify.json")
}

pub fn saved_client_id() -> Option<String> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(cfg_path()).ok()?).ok()?;
    v["client_id"].as_str().map(String::from)
}

pub fn save_client_id(id: &str) -> Result<(), String> {
    let mut v = std::fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or(json!({}));
    v["client_id"] = json!(id);
    write_cfg(&v)
}

fn write_cfg(v: &Value) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(config_dir()).map_err(|e| e.to_string())?;
    let tmp = cfg_path().with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(v).unwrap()).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)).ok();
    std::fs::rename(&tmp, cfg_path()).map_err(|e| e.to_string())
}

fn agent() -> ureq::Agent {
    crate::http::agent(&api_base())
}

fn parse_body(r: ureq::Response) -> Result<Value, String> {
    let s = r.into_string().map_err(|e| e.to_string())?;
    if s.trim().is_empty() {
        return Ok(Value::Null);
    }
    Ok(serde_json::from_str(&s).unwrap_or(Value::String(s)))
}

fn token_request(agent: &ureq::Agent, form: &[(&str, &str)]) -> Result<Value, String> {
    match agent.post(&format!("{}/api/token", accounts_base())).send_form(form) {
        Ok(r) => parse_body(r),
        Err(ureq::Error::Status(c, r)) => Err(format!("token endpoint {c}: {}", r.into_string().unwrap_or_default())),
        Err(e) => Err(e.to_string()),
    }
}

impl Spotify {
    pub fn load() -> Result<Spotify, String> {
        let v: Value = std::fs::read_to_string(cfg_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .ok_or("not logged in: run `dnd-tunes login --client-id <ID>` first")?;
        let client_id = v["client_id"].as_str().ok_or("no client_id saved: run `dnd-tunes login --client-id <ID>`")?.to_string();
        let refresh = v["refresh_token"].as_str().ok_or("not logged in: run `dnd-tunes login`")?.to_string();
        Ok(Spotify {
            agent: agent(),
            client_id,
            tok: Tokens {
                access: v["access_token"].as_str().unwrap_or("").into(),
                refresh,
                expires_at: v["expires_at"].as_u64().unwrap_or(0),
                scope: v["scope"].as_str().unwrap_or("").into(),
            },
        })
    }

    pub fn logged_in() -> bool {
        Self::load().is_ok()
    }

    /// True once the saved login includes the Web Playback SDK permission.
    pub fn can_stream() -> bool {
        Self::load().map_or(false, |s| s.tok.scope.split(' ').any(|x| x == "streaming"))
    }

    /// A valid access token, for the in-browser player.
    pub fn access_token(&mut self) -> Result<String, String> {
        // Re-read the file: the CLI may have logged in again since we loaded it.
        *self = Self::load()?;
        if now() + 300 >= self.tok.expires_at {
            self.refresh()?;
        }
        Ok(self.tok.access.clone())
    }

    pub fn play(&mut self, device_id: &str, uris: &[String], offset: u64, position_ms: u64) -> Result<(), String> {
        let body = json!({"uris": uris, "offset": {"position": offset}, "position_ms": position_ms});
        self.req("PUT", "/me/player/play", &[("device_id", device_id)], Some(body)).map(|_| ())
    }

    pub fn set_repeat(&mut self, device_id: &str, mode: &str) -> Result<(), String> {
        self.req("PUT", "/me/player/repeat", &[("state", mode), ("device_id", device_id)], Some(json!({}))).map(|_| ())
    }

    fn store(&self) -> Result<(), String> {
        write_cfg(&json!({"client_id": self.client_id, "access_token": self.tok.access,
            "refresh_token": self.tok.refresh, "expires_at": self.tok.expires_at, "scope": self.tok.scope}))
    }

    fn refresh(&mut self) -> Result<(), String> {
        // Refresh tokens rotate, and the web workers, MCP server and CLI share one file:
        // if someone else already refreshed, adopt theirs.
        if let Ok(s) = Self::load() {
            if s.tok.expires_at > self.tok.expires_at && s.tok.expires_at > now() + 60 {
                self.tok = s.tok;
                return Ok(());
            }
        }
        let v = token_request(&self.agent, &[("grant_type", "refresh_token"), ("refresh_token", &self.tok.refresh), ("client_id", &self.client_id)])?;
        self.tok.access = v["access_token"].as_str().ok_or("no access_token in refresh response")?.into();
        if let Some(r) = v["refresh_token"].as_str() {
            self.tok.refresh = r.into();
        }
        self.tok.expires_at = now() + v["expires_in"].as_u64().unwrap_or(3600);
        self.store()
    }

    fn req(&mut self, method: &str, path: &str, query: &[(&str, &str)], body: Option<Value>) -> Result<Value, String> {
        if now() + 60 >= self.tok.expires_at {
            self.refresh()?;
        }
        let mut refreshed = false;
        for attempt in 0..5 {
            let mut r = self.agent.request(method, &format!("{}{}", api_base(), path))
                .set("Authorization", &format!("Bearer {}", self.tok.access));
            for (k, v) in query {
                r = r.query(k, v);
            }
            let res = match &body {
                Some(b) => r.send_json(b.clone()),
                None => r.call(),
            };
            match res {
                Ok(resp) => return parse_body(resp),
                Err(ureq::Error::Status(401, _)) if !refreshed => {
                    refreshed = true;
                    self.refresh()?;
                }
                Err(ureq::Error::Status(429, resp)) if attempt < 4 => {
                    let wait = resp.header("Retry-After").and_then(|s| s.parse::<u64>().ok()).unwrap_or(2).min(30);
                    std::thread::sleep(Duration::from_secs(wait + 1));
                }
                Err(ureq::Error::Status(c, resp)) => {
                    return Err(format!("Spotify {method} {path} -> {c}: {}", resp.into_string().unwrap_or_default()))
                }
                Err(e) => return Err(format!("network error: {e}")),
            }
        }
        Err("gave up after retries".into())
    }

    // ---- high-level calls (Spotify Web API, post Feb-2026 endpoints) ----

    pub fn create_playlist(&mut self, name: &str, description: &str, public: bool) -> Result<String, String> {
        let v = self.req("POST", "/me/playlists", &[], Some(json!({"name": name, "description": description, "public": public})))?;
        v["id"].as_str().map(String::from).ok_or_else(|| "create playlist: no id in response".into())
    }

    pub fn add_items(&mut self, id: &str, uris: &[String]) -> Result<(), String> {
        for c in uris.chunks(100) {
            self.req("POST", &format!("/playlists/{id}/items"), &[], Some(json!({"uris": c})))?;
        }
        Ok(())
    }

    /// Replace all items (first 100 via PUT, rest appended).
    pub fn replace_items(&mut self, id: &str, uris: &[String]) -> Result<(), String> {
        let first: Vec<&String> = uris.iter().take(100).collect();
        self.req("PUT", &format!("/playlists/{id}/items"), &[], Some(json!({"uris": first})))?;
        if uris.len() > 100 {
            self.add_items(id, &uris[100..])?;
        }
        Ok(())
    }

    pub fn update_details(&mut self, id: &str, name: &str, description: &str) -> Result<(), String> {
        self.req("PUT", &format!("/playlists/{id}"), &[], Some(json!({"name": name, "description": description}))).map(|_| ())
    }

    /// Spotify has no hard delete: removing a playlist from the library unfollows it.
    pub fn unfollow_playlist(&mut self, id: &str) -> Result<(), String> {
        let uri = format!("spotify:playlist:{id}");
        self.req("DELETE", "/me/library", &[("uris", &uri)], None).map(|_| ())
    }

    pub fn my_playlists(&mut self) -> Result<Vec<Value>, String> {
        let mut out = vec![];
        let mut off = 0;
        loop {
            let o = off.to_string();
            let v = self.req("GET", "/me/playlists", &[("limit", "50"), ("offset", &o)], None)?;
            let items = v["items"].as_array().cloned().unwrap_or_default();
            let n = items.len();
            out.extend(items.into_iter().filter(|p| !p.is_null()));
            if n < 50 || v["next"].is_null() {
                break;
            }
            off += 50;
        }
        Ok(out)
    }

    pub fn playlist_meta(&mut self, id: &str) -> Result<Value, String> {
        self.req("GET", &format!("/playlists/{id}"), &[("fields", "id,name,description")], None)
    }

    pub fn playlist_tracks(&mut self, id: &str) -> Result<Vec<Track>, String> {
        let mut out = vec![];
        let mut off = 0;
        loop {
            let o = off.to_string();
            let v = self.req("GET", &format!("/playlists/{id}/items"), &[("limit", "100"), ("offset", &o)], None)?;
            let items = v["items"].as_array().cloned().unwrap_or_default();
            let n = items.len();
            for e in &items {
                // Feb-2026 API names the entry "item"; older responses use "track".
                let t = if e["item"].is_object() { &e["item"] } else { &e["track"] };
                if t["type"].as_str().map_or(false, |x| x != "track") { continue; }
                if let Some(tr) = parse_track(t) { out.push(tr); }
            }
            if n < 100 || v["next"].is_null() {
                break;
            }
            off += 100;
        }
        Ok(out)
    }

    pub fn search_tracks(&mut self, q: &str, limit: u32) -> Result<Vec<Track>, String> {
        let l = limit.clamp(1, 10).to_string(); // Feb 2026: search limit max is 10
        let v = self.req("GET", "/search", &[("q", q), ("type", "track"), ("limit", &l)], None)?;
        Ok(v["tracks"]["items"].as_array().map(|a| a.iter().filter_map(parse_track).collect()).unwrap_or_default())
    }

    /// Full track objects (for ISRCs). Personal tier: GET /tracks?ids= (max 50).
    pub fn tracks(&mut self, ids: &[String]) -> Result<Vec<Track>, String> {
        let mut out = vec![];
        for c in ids.chunks(50) {
            let j = c.join(",");
            let v = self.req("GET", "/tracks", &[("ids", &j)], None)?;
            out.extend(v["tracks"].as_array().map(|a| a.iter().filter_map(parse_track).collect::<Vec<_>>()).unwrap_or_default());
        }
        Ok(out)
    }
}

/// Interactive PKCE login: opens a loopback listener, waits for the redirect.
pub fn login(client_id: &str) -> Result<(), String> {
    let verifier = rand_b64(48);
    let challenge = B64.encode(Sha256::digest(verifier.as_bytes()));
    let state = rand_b64(12);
    let redirect = format!("http://127.0.0.1:{REDIRECT_PORT}/callback");
    let url = format!(
        "{}/authorize?response_type=code&client_id={}&scope={}&redirect_uri={}&state={}&code_challenge_method=S256&code_challenge={}",
        accounts_base(), urlencoding::encode(client_id), urlencoding::encode(SCOPES), urlencoding::encode(&redirect), state, challenge
    );
    let server = tiny_http::Server::http(format!("127.0.0.1:{REDIRECT_PORT}")).map_err(|e| format!("cannot listen on {REDIRECT_PORT}: {e}"))?;
    eprintln!("Open this URL to authorize:\n\n{url}\n\n(Redirect URI to register in your Spotify app: {redirect})");
    let _ = std::process::Command::new("xdg-open").arg(&url).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    let code = loop {
        let req = server.recv().map_err(|e| e.to_string())?;
        let full = format!("http://x{}", req.url());
        let q: std::collections::HashMap<String, String> = full.split_once('?').map(|(_, q)| q).unwrap_or("").split('&')
            .filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.to_string(), urlencoding::decode(v).map(|c| c.into_owned()).unwrap_or_default())).collect();
        if !req.url().starts_with("/callback") {
            let _ = req.respond(tiny_http::Response::from_string("not found").with_status_code(404));
            continue;
        }
        if q.get("state") != Some(&state) {
            let _ = req.respond(tiny_http::Response::from_string("state mismatch").with_status_code(400));
            continue;
        }
        if let Some(e) = q.get("error") {
            let _ = req.respond(tiny_http::Response::from_string(format!("Authorization failed: {e}")));
            return Err(format!("authorization denied: {e}"));
        }
        let _ = req.respond(tiny_http::Response::from_string("dnd-tunes: logged in. You can close this tab."));
        break q.get("code").cloned().ok_or("no code in callback")?;
    };
    let ag = agent();
    let v = token_request(&ag, &[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &redirect), ("client_id", client_id), ("code_verifier", &verifier)])?;
    let s = Spotify {
        agent: ag,
        client_id: client_id.into(),
        tok: Tokens {
            access: v["access_token"].as_str().ok_or("no access_token")?.into(),
            refresh: v["refresh_token"].as_str().ok_or("no refresh_token")?.into(),
            expires_at: now() + v["expires_in"].as_u64().unwrap_or(3600),
            scope: v["scope"].as_str().unwrap_or("").into(),
        },
    };
    s.store()
}
