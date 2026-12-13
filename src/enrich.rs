//! Layer 1 (ReccoBeats audio features) and Layer 2 (local Essentia analysis of Deezer previews).
use crate::db::data_dir;
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const ANALYZER_PY: &str = include_str!("../analyzer/analyze.py");
const MODEL_BASE: &str = "https://essentia.upf.edu/models";
const MODEL_FILES: &[&str] = &[
    "feature-extractors/discogs-effnet/discogs-effnet-bs64-1.pb",
    "classification-heads/mtg_jamendo_moodtheme/mtg_jamendo_moodtheme-discogs-effnet-1.pb",
    "classification-heads/mtg_jamendo_moodtheme/mtg_jamendo_moodtheme-discogs-effnet-1.json",
    "classification-heads/voice_instrumental/voice_instrumental-discogs-effnet-1.pb",
    "classification-heads/voice_instrumental/voice_instrumental-discogs-effnet-1.json",
    "classification-heads/mood_aggressive/mood_aggressive-discogs-effnet-1.pb",
    "classification-heads/mood_aggressive/mood_aggressive-discogs-effnet-1.json",
    "classification-heads/mood_relaxed/mood_relaxed-discogs-effnet-1.pb",
    "classification-heads/mood_relaxed/mood_relaxed-discogs-effnet-1.json",
];

fn agent_for(base: &str) -> ureq::Agent {
    crate::http::agent(base)
}
fn env_or(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.to_string())
}

// ---------------- Layer 1: ReccoBeats ----------------

#[derive(Debug, Default, Clone)]
pub struct Features {
    pub energy: f64,
    pub valence: f64,
    pub danceability: f64,
    pub acousticness: f64,
    pub instrumentalness: f64,
    pub speechiness: f64,
    pub tempo: f64,
    pub loudness: f64,
}

/// Look up audio features by Spotify track id (max 40 per request). Unknown ids are absent from the result.
pub fn reccobeats(ids: &[String]) -> Result<Vec<(String, Features, Option<String>)>, String> {
    let base = env_or("RECCOBEATS_BASE", "https://api.reccobeats.com/v1");
    let ag = agent_for(&base);
    let mut out = vec![];
    for c in ids.chunks(40) {
        let j = c.join(",");
        let v: Value = match ag.get(&format!("{base}/audio-features")).query("ids", &j).call() {
            Ok(r) => r.into_json().map_err(|e| e.to_string())?,
            Err(ureq::Error::Status(429, _)) => {
                std::thread::sleep(Duration::from_secs(3));
                ag.get(&format!("{base}/audio-features")).query("ids", &j).call().map_err(|e| format!("ReccoBeats: {e}"))?.into_json().map_err(|e| e.to_string())?
            }
            Err(e) => return Err(format!("ReccoBeats: {e}")),
        };
        for f in v["content"].as_array().cloned().unwrap_or_default() {
            let Some(id) = f["href"].as_str().and_then(|h| h.rsplit('/').next()).map(|s| s.split('?').next().unwrap_or(s).to_string()) else { continue };
            let g = |k: &str| f[k].as_f64().unwrap_or(0.0);
            out.push((id, Features {
                energy: g("energy"), valence: g("valence"), danceability: g("danceability"), acousticness: g("acousticness"),
                instrumentalness: g("instrumentalness"), speechiness: g("speechiness"), tempo: g("tempo"), loudness: g("loudness"),
            }, f["isrc"].as_str().map(String::from)));
        }
    }
    Ok(out)
}

/// Tag proposals derived from features. These are hints for review, not truth.
pub fn feature_tags(f: &Features) -> Vec<String> {
    let mut t = vec![format!("intensity:{}", 1 + ((f.energy * 5.0).floor() as i64).clamp(0, 4))];
    if f.instrumentalness >= 0.7 { t.push("vocals:none".into()); }
    if f.tempo > 0.0 && f.tempo < 80.0 { t.push("tempo:slow".into()); }
    if f.tempo >= 140.0 && f.energy >= 0.3 { t.push("tempo:fast".into()); } // low energy + high bpm is usually a doubled tempo estimate
    match (f.energy, f.valence) {
        (e, v) if e < 0.4 && v < 0.3 => t.push("mood:somber".into()),
        (e, v) if e >= 0.7 && v < 0.35 => t.push("mood:tense".into()),
        (e, v) if e >= 0.6 && v >= 0.65 => t.push("mood:joyful".into()),
        (e, v) if e < 0.4 && v >= 0.6 => t.push("mood:peaceful".into()),
        _ => {}
    }
    t
}

// ---------------- Layer 2: Deezer previews + Essentia sidecar ----------------

/// Find the track on Deezer: exact ISRC match first, then an artist+title search.
fn deezer_track(isrc: Option<&str>, artist: &str, title: &str) -> Option<Value> {
    let base = env_or("DEEZER_BASE", "https://api.deezer.com");
    let ag = agent_for(&base);
    if let Some(i) = isrc {
        if let Ok(r) = ag.get(&format!("{base}/2.0/track/isrc:{i}")).call() {
            if let Ok(v) = r.into_json::<Value>() {
                if v["id"].is_number() { return Some(v); }
            }
        }
    }
    let first_artist = artist.split(',').next().unwrap_or("").trim();
    let q = format!("artist:\"{first_artist}\" track:\"{title}\"");
    let v: Value = ag.get(&format!("{base}/search")).query("q", &q).query("limit", "1").call().ok()?.into_json().ok()?;
    v["data"].get(0).cloned()
}

/// 30 s preview MP3 URL.
pub fn deezer_preview(isrc: Option<&str>, artist: &str, title: &str) -> Option<String> {
    deezer_track(isrc, artist, title)?["preview"].as_str().filter(|p| !p.is_empty()).map(String::from)
}

/// 250 px album cover, used when Spotify gave none.
pub fn deezer_cover(isrc: Option<&str>, artist: &str, title: &str) -> Option<String> {
    deezer_track(isrc, artist, title)?["album"]["cover_medium"].as_str().filter(|p| !p.is_empty()).map(String::from)
}

pub struct AudioResult {
    pub uri: String,
    pub ok: bool,
    pub emb: Option<Vec<u8>>,
    pub instrumental: f64,
    pub aggressive: f64,
    pub relaxed: f64,
    pub moodtheme: Option<Value>,
    pub error: Option<String>,
}

const VIBES: &[&str] = &["action", "adventure", "calm", "dark", "deep", "dramatic", "dream", "emotional", "energetic", "epic",
    "fast", "fun", "funny", "game", "happy", "heavy", "hopeful", "inspiring", "meditative", "melancholic", "nature", "party",
    "powerful", "relaxing", "retro", "romantic", "sad", "slow", "soft", "soundscape", "space", "uplifting"];

pub fn audio_tags(r: &AudioResult) -> Vec<String> {
    let mut t = vec![];
    if r.instrumental >= 0.85 { t.push("vocals:none".to_string()); }
    if r.instrumental <= 0.15 { t.push("vocals:yes".to_string()); }
    if r.aggressive >= 0.6 { t.push("vibe:aggressive".to_string()); }
    if let Some(m) = r.moodtheme.as_ref().and_then(|m| m.as_object()) {
        let mut v: Vec<(&String, f64)> = m.iter().filter(|(k, _)| VIBES.contains(&k.as_str())).map(|(k, p)| (k, p.as_f64().unwrap_or(0.0))).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        t.extend(v.into_iter().take(4).filter(|x| x.1 >= 0.15).map(|(k, _)| format!("vibe:{k}")));
    }
    t
}

pub fn analyzer_dir() -> PathBuf {
    data_dir().join("analyzer")
}
fn analyzer_python() -> PathBuf {
    std::env::var("DND_TUNES_PYTHON").map(PathBuf::from).unwrap_or_else(|_| analyzer_dir().join("venv/bin/python"))
}
fn models_dir() -> PathBuf {
    std::env::var("DND_TUNES_MODELS").map(PathBuf::from).unwrap_or_else(|_| analyzer_dir().join("models"))
}
pub fn analyzer_ready() -> bool {
    analyzer_python().exists() && models_dir().join("discogs-effnet-bs64-1.pb").exists()
}

/// One-time install: Python venv with essentia-tensorflow + ~23 MB of models.
pub fn setup_analyzer() -> Result<(), String> {
    let dir = analyzer_dir();
    std::fs::create_dir_all(dir.join("models")).map_err(|e| e.to_string())?;
    let run = |cmd: &mut Command| -> Result<(), String> {
        let st = cmd.status().map_err(|e| format!("{cmd:?}: {e}"))?;
        if st.success() { Ok(()) } else { Err(format!("{cmd:?} failed ({st})")) }
    };
    if !dir.join("venv/bin/python").exists() {
        eprintln!("creating Python venv in {}", dir.join("venv").display());
        run(Command::new("python3").args(["-m", "venv"]).arg(dir.join("venv")))?;
    }
    eprintln!("installing essentia-tensorflow (one-time, ~500 MB download incl. TensorFlow)...");
    run(Command::new(dir.join("venv/bin/pip")).args(["install", "-q", "--upgrade", "essentia-tensorflow", "numpy"]))?;
    let ag = agent_for(MODEL_BASE);
    for f in MODEL_FILES {
        let name = f.rsplit('/').next().unwrap();
        let dest = dir.join("models").join(name);
        if dest.exists() { continue; }
        eprintln!("downloading model {name}");
        let r = ag.get(&format!("{MODEL_BASE}/{f}")).call().map_err(|e| format!("{name}: {e}"))?;
        let mut buf = vec![];
        std::io::copy(&mut r.into_reader(), &mut buf).map_err(|e| e.to_string())?;
        let tmp = dest.with_extension("part");
        std::fs::write(&tmp, buf).map_err(|e| e.to_string())?;
        std::fs::rename(tmp, dest).map_err(|e| e.to_string())?;
    }
    eprintln!("analyzer ready.");
    Ok(())
}

/// Run the sidecar over (uri, preview_url) jobs. `on_result` is called as each track finishes,
/// so progress is saved even if the run is interrupted.
pub fn run_analyzer(jobs: Vec<(String, String)>, mut on_result: impl FnMut(AudioResult)) -> Result<(), String> {
    if !analyzer_ready() {
        return Err("audio analyzer not installed: run `dnd-tunes setup-analyzer` once".into());
    }
    let dir = analyzer_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let script = dir.join("analyze.py");
    if std::fs::read_to_string(&script).ok().as_deref() != Some(ANALYZER_PY) {
        std::fs::write(&script, ANALYZER_PY).map_err(|e| e.to_string())?;
    }
    let log = std::fs::File::create(dir.join("analyzer.log")).map_err(|e| e.to_string())?;
    let mut child = Command::new(analyzer_python()).arg("-I").arg(&script).arg(models_dir())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::from(log))
        .spawn().map_err(|e| format!("start analyzer: {e}"))?;
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || {
        for (uri, url) in jobs {
            let line = serde_json::json!({"uri": uri, "url": url}).to_string() + "\n";
            if stdin.write_all(line.as_bytes()).is_err() { break; }
        }
    });
    for line in BufReader::new(child.stdout.take().unwrap()).lines() {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let emb = v["emb"].as_str().and_then(|b| {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD.decode(b).ok()
        });
        on_result(AudioResult {
            uri: v["uri"].as_str().unwrap_or("").into(),
            ok: v["ok"].as_bool().unwrap_or(false) && emb.is_some(),
            emb,
            instrumental: v["instrumental"].as_f64().unwrap_or(0.0),
            aggressive: v["aggressive"].as_f64().unwrap_or(0.0),
            relaxed: v["relaxed"].as_f64().unwrap_or(0.0),
            moodtheme: v.get("moodtheme").cloned().filter(|m| m.is_object()),
            error: v["error"].as_str().map(String::from),
        });
    }
    let _ = writer.join();
    let st = child.wait().map_err(|e| e.to_string())?;
    if !st.success() {
        return Err(format!("analyzer exited with {st}; see {}", dir.join("analyzer.log").display()));
    }
    Ok(())
}
