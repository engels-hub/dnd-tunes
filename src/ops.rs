//! All operations live here; MCP tools and the web UI are thin wrappers over `call`.
use crate::cluster;
use crate::enrich;
use crate::spotify::{Spotify, Track};
use rusqlite::{params, params_from_iter, types::Value as Sql, Connection};
use serde_json::{json, Value};

pub struct Ctx {
    pub db: Connection,
    sp: Option<Spotify>,
}
type R = Result<Value, String>;

fn e<T: std::fmt::Display>(x: T) -> String {
    x.to_string()
}

impl Ctx {
    pub fn new(db: Connection) -> Ctx {
        Ctx { db, sp: None }
    }
    fn sp(&mut self) -> Result<&mut Spotify, String> {
        if self.sp.is_none() {
            self.sp = Some(Spotify::load()?);
        }
        Ok(self.sp.as_mut().unwrap())
    }
}

// ---------- argument helpers ----------
fn s<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a[k].as_str().map(str::trim).filter(|x| !x.is_empty())
}
fn req<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    s(a, k).ok_or_else(|| format!("missing '{k}'"))
}
fn strs(a: &Value, k: &str) -> Vec<String> {
    match &a[k] {
        Value::Array(v) => v.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).filter(|x| !x.is_empty()).collect(),
        Value::String(x) if !x.trim().is_empty() => vec![x.trim().to_string()],
        _ => vec![],
    }
}
fn flag(a: &Value, k: &str) -> bool {
    a[k].as_bool().unwrap_or(false)
}

/// Accepts spotify:track:ID, open.spotify.com/track/ID?..., or a bare 22-char id.
pub fn norm_uri(x: &str) -> Option<String> {
    let x = x.trim();
    if x.starts_with("spotify:track:") {
        return Some(x.to_string());
    }
    if let Some(i) = x.find("/track/") {
        let id: String = x[i + 7..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        if id.len() == 22 { return Some(format!("spotify:track:{id}")); }
    }
    if x.len() == 22 && x.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Some(format!("spotify:track:{x}"));
    }
    None
}
fn norm_playlist(x: &str) -> Option<String> {
    let x = x.trim();
    let id: String = if let Some(r) = x.strip_prefix("spotify:playlist:") {
        r.into()
    } else if let Some(i) = x.find("/playlist/") {
        x[i + 10..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect()
    } else {
        x.chars().take_while(|c| c.is_ascii_alphanumeric()).collect()
    };
    (id.len() >= 10).then_some(id)
}
fn norm_tag(t: &str) -> String {
    t.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-")
}
fn uris(a: &Value, k: &str) -> Result<Vec<String>, String> {
    let raw = strs(a, k);
    let mut out = vec![];
    for r in &raw {
        out.push(norm_uri(r).ok_or_else(|| format!("not a track URI: {r}"))?);
    }
    Ok(out)
}

// ---------- shared helpers ----------
fn upsert_track(db: &Connection, t: &Track) -> Result<(), String> {
    db.execute(
        "INSERT INTO tracks(uri,name,artist,album,duration_ms,isrc,image) VALUES(?1,?2,?3,?4,?5,?6,?7)
         ON CONFLICT(uri) DO UPDATE SET name=excluded.name, artist=excluded.artist, album=excluded.album,
           duration_ms=excluded.duration_ms, isrc=coalesce(excluded.isrc, tracks.isrc),
           image=CASE WHEN coalesce(excluded.image,'')<>'' THEN excluded.image ELSE tracks.image END",
        params![t.uri, t.name, t.artist, t.album, t.duration_ms, t.isrc, t.image],
    ).map_err(e)?;
    Ok(())
}

/// Insert a proposed tag; never touches a tag that already exists (approved stays approved).
fn propose(db: &Connection, uri: &str, tag: &str, source: &str) -> Result<usize, String> {
    // nothing is suggested for a track whose stats the user set
    db.execute("INSERT OR IGNORE INTO track_tags(uri,tag,status,source) SELECT ?1,?2,0,?3 WHERE NOT EXISTS(SELECT 1 FROM edits WHERE uri=?1)",
        params![uri, norm_tag(tag), source]).map_err(e)
}

fn scene_id(db: &Connection, name: &str) -> Result<i64, String> {
    db.query_row("SELECT id FROM scenes WHERE name=?1 COLLATE NOCASE", [name], |r| r.get(0))
        .map_err(|_| format!("no scene named '{name}'"))
}

/// Up to four distinct album covers in playlist order (Spotify-style mosaic).
fn scene_images(db: &Connection, id: i64) -> Vec<String> {
    let Ok(mut st) = db.prepare_cached("SELECT t.image FROM scene_tracks st JOIN tracks t ON t.uri=st.uri WHERE st.scene_id=?1 AND coalesce(t.image,'')<>'' ORDER BY st.pos") else { return vec![] };
    let mut out: Vec<String> = vec![];
    if let Ok(rows) = st.query_map([id], |r| r.get::<_, String>(0)) {
        for img in rows.flatten() {
            if !out.contains(&img) { out.push(img); }
            if out.len() == 4 { break; }
        }
    }
    out
}

fn scene_uris(db: &Connection, id: i64) -> Result<Vec<String>, String> {
    let mut st = db.prepare_cached("SELECT uri FROM scene_tracks WHERE scene_id=?1 ORDER BY pos").map_err(e)?;
    let v = st.query_map([id], |r| r.get(0)).map_err(e)?.collect::<Result<Vec<String>, _>>().map_err(e)?;
    Ok(v)
}

fn unique_scene_name(db: &Connection, base: &str) -> String {
    let mut n = base.to_string();
    let mut i = 2;
    while db.query_row("SELECT 1 FROM scenes WHERE name=?1 COLLATE NOCASE", [&n], |_| Ok(())).is_ok() {
        n = format!("{base} ({i})");
        i += 1;
    }
    n
}

/// "energy 0.42, valence 0.10, 96 bpm, instrumental 0.90", leaving out what isn't known.
fn describe_sound(energy: Option<f64>, valence: Option<f64>, tempo: Option<f64>, instrumental: Option<f64>) -> Option<String> {
    let parts: Vec<String> = [energy.map(|v| format!("energy {v:.2}")), valence.map(|v| format!("valence {v:.2}")),
        tempo.map(|v| format!("{} bpm", v.round())), instrumental.map(|v| format!("instrumental {v:.2}"))].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn track_rows(db: &Connection, where_sql: &str, p: Vec<Sql>, min_status: i64, limit: i64) -> R {
    let sql = format!(
        "SELECT t.uri,t.name,t.artist,
           (SELECT group_concat(tag || CASE status WHEN 0 THEN '?' ELSE '' END, ' ') FROM track_tags WHERE uri=t.uri AND status>={min_status}),
           (SELECT group_concat(s.name, ' | ') FROM scene_tracks st JOIN scenes s ON s.id=st.scene_id WHERE st.uri=t.uri),
           coalesce((SELECT energy FROM edits WHERE uri=t.uri), (SELECT energy FROM features WHERE uri=t.uri AND found=1)),
           (SELECT c.id || CASE WHEN c.label<>'' THEN ' ' || c.label ELSE '' END FROM track_cluster tc JOIN clusters c ON c.id=tc.cluster WHERE tc.uri=t.uri),
           t.album, t.duration_ms, nullif(t.image,''),
           coalesce((SELECT valence FROM edits WHERE uri=t.uri), (SELECT valence FROM features WHERE uri=t.uri AND found=1)),
           coalesce((SELECT tempo FROM edits WHERE uri=t.uri), (SELECT tempo FROM features WHERE uri=t.uri AND found=1)),
           (SELECT instrumentalness FROM features WHERE uri=t.uri AND found=1),
           EXISTS(SELECT 1 FROM edits WHERE uri=t.uri)
         FROM tracks t WHERE {where_sql} ORDER BY t.artist, t.name LIMIT {limit}"
    );
    let mut st = db.prepare(&sql).map_err(e)?;
    let rows = st.query_map(params_from_iter(p), |r| {
        Ok(json!({"uri": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "artist": r.get::<_, String>(2)?,
                  "tags": r.get::<_, Option<String>>(3)?.unwrap_or_default(), "scenes": r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                  "features": describe_sound(r.get(5)?, r.get(10)?, r.get(11)?, r.get(12)?), "user_edited": r.get::<_, bool>(13)?, "cluster": r.get::<_, Option<String>>(6)?,
                  "album": r.get::<_, String>(7)?, "duration_ms": r.get::<_, i64>(8)?, "image": r.get::<_, Option<String>>(9)?}))
    }).map_err(e)?.collect::<Result<Vec<_>, _>>().map_err(e)?;
    Ok(json!(rows))
}

// ---------- dispatcher ----------
pub fn call(c: &mut Ctx, name: &str, a: &Value) -> R {
    match name {
        "status" => status(c),
        "tag_vocabulary" => tag_vocabulary(c),
        "untagged_tracks" => {
            let lim = a["limit"].as_i64().unwrap_or(50).clamp(1, 500);
            track_rows(&c.db, "NOT EXISTS(SELECT 1 FROM track_tags WHERE uri=t.uri)", vec![], 0, lim)
        }
        "propose_tags" => propose_tags(c, a),
        "pending_tags" => pending_tags(c, a),
        "approve_tags" => review_tags(c, a, true),
        "reject_tags" => review_tags(c, a, false),
        "remove_tags" => remove_tags(c, a),
        // web-UI only: the Edit stats view
        "get_stats" => get_stats(c, a),
        "set_stats" => set_stats(c, a),
        "unlock_stats" => {
            let u = one_uri(a)?;
            c.db.execute("DELETE FROM edits WHERE uri=?1", [&u]).map_err(e)?;
            Ok(json!({"unlocked": u}))
        }
        // web-UI only (not exposed over MCP): the human adds tags directly as approved
        "user_tag" => {
            let u = uris(a, "uris")?;
            let tags = strs(a, "tags");
            let mut n = 0;
            for x in &u { for t in &tags {
                // a track has one intensity: setting it replaces whatever was there
                if norm_tag(t).starts_with("intensity:") {
                    c.db.execute("DELETE FROM track_tags WHERE uri=?1 AND tag GLOB 'intensity:*'", params![x]).map_err(e)?;
                }
                n += c.db.execute("INSERT INTO track_tags(uri,tag,status,source) VALUES(?1,?2,1,'user') ON CONFLICT(uri,tag) DO UPDATE SET status=1",
                    params![x, norm_tag(t)]).map_err(e)?;
            } }
            Ok(json!({"tagged": n}))
        }
        "find_tracks" => find_tracks(c, a),
        "describe_tracks" => {
            let u = uris(a, "uris")?;
            if u.is_empty() { return Err("missing 'uris'".into()); }
            let ph = vec!["?"; u.len()].join(",");
            track_rows(&c.db, &format!("t.uri IN ({ph})"), u.into_iter().map(Sql::Text).collect(), 0, 500)
        }
        "similar_tracks" => similar(c, a),
        "enrich_features" => enrich_features(c, a),
        "fetch_artwork" => fetch_artwork(c, a),
        "analyze_audio" => analyze_audio(c, a),
        "discover_clusters" => discover_clusters(c, a),
        "list_clusters" => list_clusters(c, a),
        "label_cluster" => label_cluster(c, a),
        "add_tracks" => add_tracks(c, a),
        "search_spotify" => search_spotify(c, a),
        "list_spotify_playlists" => {
            let v = c.sp()?.my_playlists()?;
            let linked: std::collections::HashSet<String> = c.db.prepare("SELECT spotify_id FROM scenes WHERE spotify_id IS NOT NULL").map_err(e)?
                .query_map([], |r| r.get(0)).map_err(e)?.filter_map(Result::ok).collect();
            Ok(json!(v.iter().map(|p| json!({
                "id": p["id"], "name": p["name"],
                "tracks": p["items"]["total"].as_i64().or(p["tracks"]["total"].as_i64()),
                "managed": p["id"].as_str().map_or(false, |i| linked.contains(i))
            })).collect::<Vec<_>>()))
        }
        "import_playlists" => import_playlists(c, a),
        "create_scene" => create_scene(c, a),
        "add_to_scene" => add_to_scene(c, a),
        "remove_from_scene" => remove_from_scene(c, a),
        "set_scene_order" => {
            let id = scene_id(&c.db, req(a, "scene")?)?;
            let u = uris(a, "uris")?;
            let tx = c.db.unchecked_transaction().map_err(e)?;
            for (i, x) in u.iter().enumerate() {
                tx.execute("UPDATE scene_tracks SET pos=?1 WHERE scene_id=?2 AND uri=?3", params![i as i64, id, x]).map_err(e)?;
            }
            tx.commit().map_err(e)?;
            Ok(json!({"ok": true}))
        }
        "get_scene" => get_scene(c, a),
        "update_scene" => {
            let id = scene_id(&c.db, req(a, "scene")?)?;
            if let Some(n) = s(a, "name") {
                c.db.execute("UPDATE scenes SET name=?1 WHERE id=?2", params![n, id])
                    .map_err(|x| if x.to_string().contains("UNIQUE") { format!("a scene named '{n}' already exists") } else { e(x) })?;
            }
            if a.get("description").map_or(false, |d| d.is_string()) {
                c.db.execute("UPDATE scenes SET description=?1 WHERE id=?2", params![a["description"].as_str().unwrap_or("").trim(), id]).map_err(e)?;
            }
            let live: Option<String> = c.db.query_row("SELECT spotify_id FROM scenes WHERE id=?1", [id], |r| r.get(0)).map_err(e)?;
            Ok(json!({"ok": true, "note": if live.is_some() { "scene is live: push_scene to update Spotify" } else { "" }}))
        }
        "list_scenes" => list_scenes(c, a),
        "set_group" => set_group(c, a),
        "set_group_order" => set_group_order(c, a),
        // web-UI only (not exposed over MCP): the in-browser player
        "player_token" => Ok(json!({"access_token": c.sp()?.access_token()?})),
        "play" => {
            let u = uris(a, "uris")?;
            if u.is_empty() { return Err("nothing to play".into()); }
            let offset = a["offset"].as_u64().unwrap_or(0).min(u.len() as u64 - 1);
            c.sp()?.play(req(a, "device_id")?, &u, offset, a["position_ms"].as_u64().unwrap_or(0))?;
            Ok(json!({"ok": true}))
        }
        "set_repeat" => {
            let mode = req(a, "mode")?;
            if !["off", "context", "track"].contains(&mode) { return Err("mode must be off, context or track".into()); }
            c.sp()?.set_repeat(req(a, "device_id")?, mode)?;
            Ok(json!({"ok": true}))
        }
        "delete_scene" => delete_scene(c, a),
        "push_scene" => push_scene(c, a),
        "retire_scene" => retire_scene(c, a),
        _ => Err(format!("unknown tool '{name}'")),
    }
}

fn status(c: &mut Ctx) -> R {
    let n = |sql: &str| c.db.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0);
    Ok(json!({
        "spotify_logged_in": Spotify::logged_in(),
        "player_ready": Spotify::can_stream(),
        "tracks": n("SELECT count(*) FROM tracks"),
        "untagged_tracks": n("SELECT count(*) FROM tracks t WHERE NOT EXISTS(SELECT 1 FROM track_tags WHERE uri=t.uri)"),
        "pending_tag_proposals": n("SELECT count(*) FROM track_tags WHERE status=0"),
        "scenes_draft": n("SELECT count(*) FROM scenes WHERE spotify_id IS NULL"),
        "scenes_live": n("SELECT count(*) FROM scenes WHERE spotify_id IS NOT NULL"),
        "tracks_with_features": n("SELECT count(*) FROM features WHERE found=1"),
        "tracks_with_artwork": n("SELECT count(*) FROM tracks WHERE coalesce(image,'')<>''"),
        "tracks_needing_artwork": n("SELECT count(*) FROM tracks WHERE image IS NULL"),
        "tracks_needing_feature_lookup": n("SELECT count(*) FROM tracks t WHERE NOT EXISTS(SELECT 1 FROM features f WHERE f.uri=t.uri)"),
        "tracks_audio_analyzed": n("SELECT count(*) FROM audio WHERE ok=1"),
        "tracks_needing_audio_analysis": n("SELECT count(*) FROM tracks t WHERE NOT EXISTS(SELECT 1 FROM audio x WHERE x.uri=t.uri)"),
        "audio_analyzer_installed": enrich::analyzer_ready(),
        "clusters": n("SELECT count(*) FROM clusters"),
    }))
}

fn tag_vocabulary(c: &mut Ctx) -> R {
    let mut st = c.db.prepare("SELECT tag, sum(status=1), sum(status=0) FROM track_tags GROUP BY tag ORDER BY tag").map_err(e)?;
    let rows = st.query_map([], |r| Ok(json!({"tag": r.get::<_, String>(0)?, "approved": r.get::<_, i64>(1)?, "pending": r.get::<_, i64>(2)?})))
        .map_err(e)?.collect::<Result<Vec<_>, _>>().map_err(e)?;
    Ok(json!(rows))
}

fn propose_tags(c: &mut Ctx, a: &Value) -> R {
    let items = a["items"].as_array().ok_or("missing 'items': [{uri, tags:[...]}]")?;
    let tx = c.db.unchecked_transaction().map_err(e)?;
    let (mut added, mut unknown) = (0, vec![]);
    for it in items {
        let u = norm_uri(it["uri"].as_str().unwrap_or("")).ok_or_else(|| format!("bad uri in items: {}", it["uri"]))?;
        if tx.query_row("SELECT 1 FROM tracks WHERE uri=?1", [&u], |_| Ok(())).is_err() { unknown.push(u); continue; }
        for t in strs(it, "tags") {
            let t = norm_tag(&t);
            // never downgrade an already-approved tag
            added += propose(&tx, &u, &t, "claude")?;
        }
    }
    tx.commit().map_err(e)?;
    Ok(json!({"proposed": added, "unknown_tracks": unknown}))
}

fn pending_tags(c: &mut Ctx, a: &Value) -> R {
    let lim = a["limit"].as_i64().unwrap_or(100).clamp(1, 1000);
    let src = s(a, "source").unwrap_or("%").to_string();
    let mut st = c.db.prepare(
        "SELECT t.uri, t.name, t.artist, json_group_array(json_object('tag', x.tag, 'source', x.source)),
                (SELECT group_concat(tag, ' ') FROM track_tags WHERE uri=t.uri AND status=1)
         FROM track_tags x JOIN tracks t ON t.uri=x.uri
         WHERE x.status=0 AND x.source LIKE ?2 GROUP BY t.uri ORDER BY t.artist, t.name LIMIT ?1").map_err(e)?;
    let rows = st.query_map(params![lim, src], |r| Ok(json!({"uri": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "artist": r.get::<_, String>(2)?,
            "pending": serde_json::from_str::<Value>(&r.get::<_, String>(3)?).unwrap_or(Value::Null),
            "approved": r.get::<_, Option<String>>(4)?.unwrap_or_default()})))
        .map_err(e)?.collect::<Result<Vec<_>, _>>().map_err(e)?;
    let by_tag: Vec<Value> = c.db.prepare("SELECT tag, source, count(*) FROM track_tags WHERE status=0 GROUP BY tag, source ORDER BY count(*) DESC").map_err(e)?
        .query_map([], |r| Ok(json!({"tag": r.get::<_, String>(0)?, "source": r.get::<_, String>(1)?, "count": r.get::<_, i64>(2)?}))).map_err(e)?
        .filter_map(Result::ok).collect();
    Ok(json!({"tracks": rows, "by_tag": by_tag}))
}

/// approve/reject pending tags. Optional `uris` and `tags` narrow the scope; neither => all pending.
fn review_tags(c: &mut Ctx, a: &Value, approve: bool) -> R {
    let u = uris(a, "uris")?;
    let tags: Vec<String> = strs(a, "tags").iter().map(|t| norm_tag(t)).collect();
    let mut sql = if approve { "UPDATE track_tags SET status=1 WHERE status=0".to_string() } else { "DELETE FROM track_tags WHERE status=0".to_string() };
    let mut p: Vec<Sql> = vec![];
    if !u.is_empty() {
        sql += &format!(" AND uri IN ({})", vec!["?"; u.len()].join(","));
        p.extend(u.into_iter().map(Sql::Text));
    }
    if !tags.is_empty() {
        sql += &format!(" AND tag IN ({})", vec!["?"; tags.len()].join(","));
        p.extend(tags.into_iter().map(Sql::Text));
    }
    if let Some(src) = s(a, "source") {
        sql += " AND source=?";
        p.push(Sql::Text(src.into()));
    }
    let n = c.db.execute(&sql, params_from_iter(p)).map_err(e)?;
    Ok(json!({if approve {"approved"} else {"rejected"}: n}))
}

fn remove_tags(c: &mut Ctx, a: &Value) -> R {
    let u = uris(a, "uris")?;
    let tags: Vec<String> = strs(a, "tags").iter().map(|t| norm_tag(t)).collect();
    if u.is_empty() || tags.is_empty() { return Err("need 'uris' and 'tags'".into()); }
    let (mut n, mut locked) = (0, 0);
    for x in &u {
        if c.db.query_row("SELECT 1 FROM edits WHERE uri=?1", [x], |_| Ok(())).is_ok() { locked += 1; continue; }
        for t in &tags { n += c.db.execute("DELETE FROM track_tags WHERE uri=?1 AND tag=?2", params![x, t]).map_err(e)?; }
    }
    Ok(json!({"removed": n, "skipped_user_edited_tracks": locked}))
}

fn one_uri(a: &Value) -> Result<String, String> {
    uris(a, "uris")?.into_iter().next().ok_or_else(|| "missing 'uris'".into())
}

/// The values behind one track, for the Edit stats view: looked-up ones and the user's own.
fn get_stats(c: &mut Ctx, a: &Value) -> R {
    let u = one_uri(a)?;
    let row = track_rows(&c.db, "t.uri=?", vec![Sql::Text(u.clone())], 1, 1)?;
    let track = row.get(0).cloned().ok_or("unknown track")?;
    let numbers = |table: &str, extra: &str| c.db.query_row(&format!("SELECT energy,valence,tempo FROM {table} WHERE uri=?1{extra}"), [&u],
        |r| Ok(json!({"energy": r.get::<_, Option<f64>>(0)?, "valence": r.get::<_, Option<f64>>(1)?, "tempo": r.get::<_, Option<f64>>(2)?})))
        .unwrap_or_else(|_| json!({"energy": null, "valence": null, "tempo": null}));
    Ok(json!({"track": track, "auto": numbers("features", " AND found=1"), "mine": numbers("edits", "")}))
}

/// Save the user's values: `tags` becomes the track's whole tag list, and the track is locked.
fn set_stats(c: &mut Ctx, a: &Value) -> R {
    let u = one_uri(a)?;
    let tags: Vec<String> = strs(a, "tags").iter().map(|t| norm_tag(t)).filter(|t| !t.is_empty()).collect();
    let tx = c.db.unchecked_transaction().map_err(e)?;
    tx.execute("INSERT OR REPLACE INTO edits(uri,energy,valence,tempo) VALUES(?1,?2,?3,?4)",
        params![u, a["energy"].as_f64(), a["valence"].as_f64(), a["tempo"].as_f64()]).map_err(e)?;
    tx.execute("DELETE FROM track_tags WHERE uri=?1", [&u]).map_err(e)?;
    for t in &tags { tx.execute("INSERT OR IGNORE INTO track_tags(uri,tag,status,source) VALUES(?1,?2,1,'user')", params![u, t]).map_err(e)?; }
    tx.commit().map_err(e)?;
    Ok(json!({"saved": u}))
}

fn find_tracks(c: &mut Ctx, a: &Value) -> R {
    let min = if flag(a, "include_pending") { 0 } else { 1 };
    let mut w: Vec<String> = vec![];
    let mut p: Vec<Sql> = vec![];
    for t in strs(a, "all") {
        w.push("EXISTS(SELECT 1 FROM track_tags x WHERE x.uri=t.uri AND x.tag GLOB ? AND x.status>=?)".into());
        p.push(Sql::Text(norm_tag(&t))); p.push(Sql::Integer(min));
    }
    let any = strs(a, "any");
    if !any.is_empty() {
        let ors = vec!["x.tag GLOB ?"; any.len()].join(" OR ");
        w.push(format!("EXISTS(SELECT 1 FROM track_tags x WHERE x.uri=t.uri AND x.status>=? AND ({ors}))"));
        p.push(Sql::Integer(min));
        p.extend(any.iter().map(|t| Sql::Text(norm_tag(t))));
    }
    for t in strs(a, "none") {
        w.push("NOT EXISTS(SELECT 1 FROM track_tags x WHERE x.uri=t.uri AND x.tag GLOB ? AND x.status>=?)".into());
        p.push(Sql::Text(norm_tag(&t))); p.push(Sql::Integer(min));
    }
    if let Some(q) = s(a, "text") {
        w.push("(t.name LIKE ? OR t.artist LIKE ? OR t.album LIKE ?)".into());
        for _ in 0..3 { p.push(Sql::Text(format!("%{q}%"))); }
    }
    if let Some(sc) = s(a, "in_scene") {
        w.push("EXISTS(SELECT 1 FROM scene_tracks st JOIN scenes s ON s.id=st.scene_id WHERE st.uri=t.uri AND s.name=? COLLATE NOCASE)".into());
        p.push(Sql::Text(sc.into()));
    }
    if let Some(sc) = s(a, "not_in_scene") {
        w.push("NOT EXISTS(SELECT 1 FROM scene_tracks st JOIN scenes s ON s.id=st.scene_id WHERE st.uri=t.uri AND s.name=? COLLATE NOCASE)".into());
        p.push(Sql::Text(sc.into()));
    }
    for (key, table, col) in [("energy", "features", "energy"), ("valence", "features", "valence"), ("tempo", "features", "tempo"),
        ("instrumentalness", "features", "instrumentalness"), ("acousticness", "features", "acousticness"), ("danceability", "features", "danceability"),
        ("aggressive", "audio", "aggressive"), ("relaxed", "audio", "relaxed"), ("instrumental", "audio", "instrumental")] {
        for (suf, op) in [("_min", ">="), ("_max", "<=")] {
            if let Some(x) = a[format!("{key}{suf}")].as_f64() {
                // the user's own numbers win over the looked-up ones
                w.push(if matches!(col, "energy" | "valence" | "tempo") {
                    format!("coalesce((SELECT {col} FROM edits WHERE uri=t.uri), (SELECT {col} FROM {table} WHERE uri=t.uri)) {op} ?")
                } else {
                    format!("EXISTS(SELECT 1 FROM {table} z WHERE z.uri=t.uri AND z.{col} {op} ?)")
                });
                p.push(Sql::Real(x));
            }
        }
    }
    if let Some(cl) = a["cluster"].as_i64() {
        w.push("EXISTS(SELECT 1 FROM track_cluster tc WHERE tc.uri=t.uri AND tc.cluster=?)".into());
        p.push(Sql::Integer(cl));
    }
    let w = if w.is_empty() { "1=1".to_string() } else { w.join(" AND ") };
    track_rows(&c.db, &w, p, min, a["limit"].as_i64().unwrap_or(60).clamp(1, 500))
}

/// "More like these": nearest neighbours to the centroid of the seed tracks in sound space
/// (audio embeddings, else ReccoBeats features), falling back to shared approved tags.
fn similar(c: &mut Ctx, a: &Value) -> R {
    let mut seeds = uris(a, "uris")?;
    if let Some(u) = s(a, "uri") { seeds.push(norm_uri(u).ok_or("bad uri")?); }
    if seeds.is_empty() { return Err("missing 'uris'".into()); }
    let lim = a["limit"].as_i64().unwrap_or(20).clamp(1, 200) as usize;
    let sp = cluster::best_space(&c.db, s(a, "space"))?;
    let idx: Vec<usize> = seeds.iter().filter_map(|u| sp.index_of(u)).collect();
    if !idx.is_empty() {
        let mut cen = vec![0f32; sp.dim];
        for &i in &idx { for (j, x) in sp.row(i).iter().enumerate() { cen[j] += x / idx.len() as f32; } }
        let mut d: Vec<(usize, f32)> = (0..sp.uris.len()).filter(|i| !idx.contains(i)).map(|i| (i, cluster::dist2(sp.row(i), &cen))).collect();
        d.sort_by(|x, y| x.1.total_cmp(&y.1));
        d.truncate(lim);
        let order: Vec<String> = d.iter().map(|x| sp.uris[x.0].clone()).collect();
        let rows = track_rows(&c.db, &format!("t.uri IN ({})", vec!["?"; order.len()].join(",")), order.iter().cloned().map(Sql::Text).collect(), 0, 500)?;
        let mut rows = rows.as_array().cloned().unwrap_or_default();
        rows.sort_by_key(|r| order.iter().position(|u| Some(u.as_str()) == r["uri"].as_str()));
        return Ok(json!({"method": sp.name, "seeds_used": idx.len(), "tracks": rows}));
    }
    // fallback: shared approved tags
    let ph = vec!["?"; seeds.len()].join(",");
    let sql = format!(
        "SELECT b.uri, count(*) n FROM track_tags a JOIN track_tags b ON a.tag=b.tag AND b.status=1
         WHERE a.uri IN ({ph}) AND a.status=1 AND b.uri NOT IN ({ph}) GROUP BY b.uri ORDER BY n DESC LIMIT {lim}");
    let mut p: Vec<Sql> = seeds.iter().cloned().map(Sql::Text).collect();
    p.extend(seeds.iter().cloned().map(Sql::Text));
    let order: Vec<String> = c.db.prepare(&sql).map_err(e)?.query_map(params_from_iter(p), |r| r.get(0)).map_err(e)?.filter_map(Result::ok).collect();
    if order.is_empty() { return Ok(json!({"method": "tags", "tracks": []})); }
    let rows = track_rows(&c.db, &format!("t.uri IN ({})", vec!["?"; order.len()].join(",")), order.iter().cloned().map(Sql::Text).collect(), 1, 500)?;
    let mut rows = rows.as_array().cloned().unwrap_or_default();
    rows.sort_by_key(|r| order.iter().position(|u| Some(u.as_str()) == r["uri"].as_str()));
    Ok(json!({"method": "tags", "tracks": rows}))
}

// ---------- Layer 1: ReccoBeats ----------
fn enrich_features(c: &mut Ctx, a: &Value) -> R {
    let lim = a["limit"].as_i64().unwrap_or(2000);
    let todo: Vec<String> = c.db.prepare("SELECT uri FROM tracks t WHERE NOT EXISTS(SELECT 1 FROM features f WHERE f.uri=t.uri) LIMIT ?1").map_err(e)?
        .query_map([lim], |r| r.get(0)).map_err(e)?.filter_map(Result::ok).collect();
    if todo.is_empty() { return Ok(json!({"looked_up": 0, "found": 0, "note": "all tracks already have features"})); }
    let ids: Vec<String> = todo.iter().map(|u| u.trim_start_matches("spotify:track:").to_string()).collect();
    let found = enrich::reccobeats(&ids)?;
    let tx = c.db.unchecked_transaction().map_err(e)?;
    let mut proposed = 0;
    for (id, f, isrc) in &found {
        let uri = format!("spotify:track:{id}");
        tx.execute("INSERT OR REPLACE INTO features VALUES(?1,1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![uri, f.energy, f.valence, f.danceability, f.acousticness, f.instrumentalness, f.speechiness, f.tempo, f.loudness]).map_err(e)?;
        if let Some(i) = isrc { tx.execute("UPDATE tracks SET isrc=coalesce(isrc,?1) WHERE uri=?2", params![i, uri]).map_err(e)?; }
        for t in enrich::feature_tags(f) { proposed += propose(&tx, &uri, &t, "features")?; }
    }
    // remember misses so we don't ask again
    for u in &todo { tx.execute("INSERT OR IGNORE INTO features(uri,found) VALUES(?1,0)", [u]).map_err(e)?; }
    tx.commit().map_err(e)?;
    Ok(json!({"looked_up": todo.len(), "found": found.len(), "tags_proposed": proposed}))
}

// ---------- album art ----------
/// Fill in missing covers: Spotify track objects first (when logged in), then Deezer.
fn fetch_artwork(c: &mut Ctx, a: &Value) -> R {
    let lim = a["limit"].as_i64().unwrap_or(2000);
    let todo: Vec<(String, Option<String>, String, String)> = c.db.prepare(
        "SELECT uri, isrc, artist, name FROM tracks WHERE image IS NULL LIMIT ?1").map_err(e)?
        .query_map([lim], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(e)?.filter_map(Result::ok).collect();
    if todo.is_empty() { return Ok(json!({"looked_up": 0, "found": 0})); }
    let mut found = std::collections::HashMap::new();
    let ids: Vec<String> = todo.iter().map(|t| t.0.trim_start_matches("spotify:track:").to_string()).collect();
    if let Ok(sp) = c.sp() {
        if let Ok(ts) = sp.tracks(&ids) { for t in ts { if let Some(i) = t.image { found.insert(t.uri, i); } } }
    }
    let mut from_deezer = 0;
    for (uri, isrc, artist, name) in &todo {
        if found.contains_key(uri) { continue; }
        if let Some(img) = enrich::deezer_cover(isrc.as_deref(), artist, name) { found.insert(uri.clone(), img); from_deezer += 1; }
    }
    let tx = c.db.unchecked_transaction().map_err(e)?;
    for (uri, ..) in &todo {
        tx.execute("UPDATE tracks SET image=?1 WHERE uri=?2", params![found.get(uri).map(String::as_str).unwrap_or(""), uri]).map_err(e)?;
    }
    tx.commit().map_err(e)?;
    Ok(json!({"looked_up": todo.len(), "found": found.len(), "from_deezer": from_deezer}))
}

// ---------- Layer 2: local audio analysis ----------
fn analyze_audio(c: &mut Ctx, a: &Value) -> R {
    let lim = a["limit"].as_i64().unwrap_or(25).clamp(1, 5000);
    if !enrich::analyzer_ready() { return Err("audio analyzer not installed: ask the user to run `dnd-tunes setup-analyzer` once".into()); }
    let todo: Vec<(String, Option<String>, String, String)> = c.db.prepare(
        "SELECT uri, isrc, artist, name FROM tracks t WHERE NOT EXISTS(SELECT 1 FROM audio x WHERE x.uri=t.uri) LIMIT ?1").map_err(e)?
        .query_map([lim], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(e)?.filter_map(Result::ok).collect();
    if todo.is_empty() { return Ok(json!({"analyzed": 0, "note": "every track has been analyzed"})); }
    // Fill in missing ISRCs from Spotify when logged in (best effort).
    let missing: Vec<String> = todo.iter().filter(|t| t.1.is_none()).map(|t| t.0.trim_start_matches("spotify:track:").to_string()).collect();
    let mut isrcs = std::collections::HashMap::new();
    if !missing.is_empty() {
        if let Ok(sp) = c.sp() { if let Ok(ts) = sp.tracks(&missing) { for t in ts { if let Some(i) = t.isrc { isrcs.insert(t.uri, i); } } } }
    }
    let mut jobs = vec![];
    let mut no_preview = 0;
    for (uri, isrc, artist, name) in &todo {
        let isrc = isrc.clone().or_else(|| isrcs.get(uri).cloned());
        if let Some(i) = &isrc { c.db.execute("UPDATE tracks SET isrc=?1 WHERE uri=?2", params![i, uri]).map_err(e)?; }
        match enrich::deezer_preview(isrc.as_deref(), artist, name) {
            Some(url) => jobs.push((uri.clone(), url)),
            None => {
                no_preview += 1;
                c.db.execute("INSERT OR REPLACE INTO audio(uri,ok,error) VALUES(?1,0,'no preview found')", [uri]).map_err(e)?;
            }
        }
    }
    let (mut ok, mut failed, mut proposed) = (0, 0, 0);
    let db = &c.db;
    let mut err: Option<String> = None;
    enrich::run_analyzer(jobs, |r| {
        let res = (|| -> Result<(), String> {
            db.execute("INSERT OR REPLACE INTO audio VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![r.uri, r.ok as i64, r.emb, r.instrumental, r.aggressive, r.relaxed, r.moodtheme.as_ref().map(|m| m.to_string()), r.error]).map_err(e)?;
            if r.ok { ok += 1; for t in enrich::audio_tags(&r) { proposed += propose(db, &r.uri, &t, "audio")?; } } else { failed += 1; }
            Ok(())
        })();
        if let Err(x) = res { err.get_or_insert(x); }
    })?;
    if let Some(x) = err { return Err(x); }
    let remaining: i64 = c.db.query_row("SELECT count(*) FROM tracks t WHERE NOT EXISTS(SELECT 1 FROM audio x WHERE x.uri=t.uri)", [], |r| r.get(0)).map_err(e)?;
    Ok(json!({"analyzed": ok, "failed": failed, "no_preview": no_preview, "tags_proposed": proposed, "remaining": remaining}))
}

// ---------- Layer 3: clusters ----------
fn discover_clusters(c: &mut Ctx, a: &Value) -> R {
    let sp = cluster::best_space(&c.db, s(a, "space"))?;
    let n = sp.uris.len();
    if n < 4 { return Err(format!("only {n} tracks have {} data; run enrich_features / analyze_audio first", sp.name)); }
    let k = a["k"].as_u64().map(|k| k as usize).unwrap_or_else(|| ((n as f64 / 2.0).sqrt().round() as usize).clamp(2, 24)).clamp(2, n / 2);
    let (asg, dist, _) = cluster::kmeans(&sp, k, 100);
    let tx = c.db.unchecked_transaction().map_err(e)?;
    tx.execute_batch("DELETE FROM track_cluster; DELETE FROM clusters;").map_err(e)?;
    for cl in 0..k { tx.execute("INSERT INTO clusters(id,space) VALUES(?1,?2)", params![cl as i64, sp.name]).map_err(e)?; }
    for i in 0..n { tx.execute("INSERT INTO track_cluster VALUES(?1,?2,?3)", params![sp.uris[i], asg[i] as i64, dist[i] as f64]).map_err(e)?; }
    tx.commit().map_err(e)?;
    let summary = list_clusters(c, a)?;
    Ok(json!({"space": sp.name, "tracks": n, "k": k, "clusters": summary,
        "next": "name each cluster from its sample tracks and tags, then call label_cluster (tags are proposed for all members)"}))
}

fn list_clusters(c: &mut Ctx, a: &Value) -> R {
    let sample = a["sample"].as_i64().unwrap_or(8).clamp(1, 50);
    let ids: Vec<(i64, String, String)> = c.db.prepare("SELECT id,label,space FROM clusters ORDER BY id").map_err(e)?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(e)?.filter_map(Result::ok).collect();
    let mut out = vec![];
    for (id, label, space) in ids {
        let size: i64 = c.db.query_row("SELECT count(*) FROM track_cluster WHERE cluster=?1", [id], |r| r.get(0)).map_err(e)?;
        let samples: Vec<String> = c.db.prepare("SELECT t.name || ' — ' || t.artist FROM track_cluster tc JOIN tracks t ON t.uri=tc.uri WHERE tc.cluster=?1 ORDER BY tc.dist LIMIT ?2").map_err(e)?
            .query_map(params![id, sample], |r| r.get(0)).map_err(e)?.filter_map(Result::ok).collect();
        let tags: Vec<String> = c.db.prepare("SELECT x.tag || ' ' || count(*) FROM track_cluster tc JOIN track_tags x ON x.uri=tc.uri WHERE tc.cluster=?1 GROUP BY x.tag ORDER BY count(*) DESC LIMIT 10").map_err(e)?
            .query_map([id], |r| r.get(0)).map_err(e)?.filter_map(Result::ok).collect();
        let avg: Option<String> = c.db.query_row("SELECT printf('energy %.2f, valence %.2f, %d bpm', avg(energy), avg(valence), avg(tempo)) FROM features f JOIN track_cluster tc ON tc.uri=f.uri WHERE tc.cluster=?1 AND f.found=1 HAVING count(*)>0", [id], |r| r.get(0)).ok();
        out.push(json!({"cluster": id, "label": label, "space": space, "size": size, "closest_to_center": samples, "top_tags": tags, "avg_features": avg}));
    }
    Ok(json!(out))
}

fn label_cluster(c: &mut Ctx, a: &Value) -> R {
    let id = a["cluster"].as_i64().ok_or("missing 'cluster' (number)")?;
    let label = s(a, "label").unwrap_or("");
    let n = c.db.execute("UPDATE clusters SET label=?1 WHERE id=?2", params![label, id]).map_err(e)?;
    if n == 0 { return Err(format!("no cluster {id}")); }
    let tags = strs(a, "tags");
    // optional: only members within this distance of the centre (tight core) get the tags
    let maxd = a["max_distance"].as_f64().unwrap_or(f64::MAX);
    let members: Vec<String> = c.db.prepare("SELECT uri FROM track_cluster WHERE cluster=?1 AND dist<=?2").map_err(e)?
        .query_map(params![id, maxd], |r| r.get(0)).map_err(e)?.filter_map(Result::ok).collect();
    let tx = c.db.unchecked_transaction().map_err(e)?;
    let mut proposed = 0;
    for u in &members { for t in &tags { proposed += propose(&tx, u, t, "cluster")?; } }
    tx.commit().map_err(e)?;
    Ok(json!({"cluster": id, "label": label, "members": members.len(), "tags_proposed": proposed}))
}

fn add_tracks(c: &mut Ctx, a: &Value) -> R {
    let items = a["tracks"].as_array().ok_or("missing 'tracks': [{uri,name,artist}]")?;
    let tx = c.db.unchecked_transaction().map_err(e)?;
    for t in items {
        let u = norm_uri(t["uri"].as_str().unwrap_or("")).ok_or_else(|| format!("bad uri {}", t["uri"]))?;
        upsert_track(&tx, &Track { uri: u, name: t["name"].as_str().unwrap_or("?").into(), artist: t["artist"].as_str().unwrap_or("").into(),
            album: t["album"].as_str().unwrap_or("").into(), duration_ms: t["duration_ms"].as_i64().unwrap_or(0), isrc: t["isrc"].as_str().map(String::from),
            image: t["image"].as_str().map(String::from) })?;
    }
    tx.commit().map_err(e)?;
    Ok(json!({"added": items.len()}))
}

fn search_spotify(c: &mut Ctx, a: &Value) -> R {
    let q = req(a, "query")?.to_string();
    let hits = c.sp()?.search_tracks(&q, a["limit"].as_u64().unwrap_or(10) as u32)?;
    let tx = c.db.unchecked_transaction().map_err(e)?;
    for h in &hits { upsert_track(&tx, h)?; }
    tx.commit().map_err(e)?;
    Ok(json!(hits.iter().map(|h| json!({"uri": h.uri, "name": h.name, "artist": h.artist})).collect::<Vec<_>>()))
}

fn import_playlists(c: &mut Ctx, a: &Value) -> R {
    let ids: Vec<String> = strs(a, "playlists").iter().filter_map(|x| norm_playlist(x)).collect();
    if ids.is_empty() { return Err("missing 'playlists' (ids or URLs)".into()); }
    let retire = flag(a, "retire_from_spotify");
    let mut report = vec![];
    for id in ids {
        let meta = c.sp()?.playlist_meta(&id)?;
        let pname = meta["name"].as_str().unwrap_or("Imported").to_string();
        let tracks = c.sp()?.playlist_tracks(&id)?;
        let name = unique_scene_name(&c.db, &pname);
        let tx = c.db.unchecked_transaction().map_err(e)?;
        tx.execute("INSERT INTO scenes(name,description) VALUES(?1,?2)", params![name, meta["description"].as_str().unwrap_or("")]).map_err(e)?;
        let sid = tx.last_insert_rowid();
        for (i, t) in tracks.iter().enumerate() {
            upsert_track(&tx, t)?;
            tx.execute("INSERT OR IGNORE INTO scene_tracks(scene_id,uri,pos) VALUES(?1,?2,?3)", params![sid, t.uri, i as i64]).map_err(e)?;
        }
        tx.commit().map_err(e)?;
        // Only unfollow after the data is safely stored.
        let retired = if retire { c.sp()?.unfollow_playlist(&id).is_ok() } else { false };
        // Not retired => the playlist still exists on Spotify, so link the scene to it.
        if !retired { c.db.execute("UPDATE scenes SET spotify_id=?1 WHERE id=?2", params![id, sid]).map_err(e)?; }
        report.push(json!({"scene": name, "tracks": tracks.len(), "retired_from_spotify": retired}));
    }
    Ok(json!(report))
}

/// Next free position at the end of a group.
fn group_end(db: &Connection, group: &str) -> Result<i64, String> {
    if group.is_empty() { return Ok(0); }
    db.query_row("SELECT coalesce(max(pos)+1,0) FROM scenes WHERE grp=?1", [group], |r| r.get(0)).map_err(e)
}

/// Put scenes into a group (appended in the order given); an empty group ungroups them.
fn set_group(c: &mut Ctx, a: &Value) -> R {
    let names = strs(a, "scenes");
    if names.is_empty() { return Err("missing 'scenes'".into()); }
    let group = a["group"].as_str().ok_or("missing 'group' (use \"\" to ungroup)")?.trim();
    let tx = c.db.unchecked_transaction().map_err(e)?;
    let mut n = 0;
    for name in &names {
        let id = scene_id(&tx, name)?;
        let current: String = tx.query_row("SELECT grp FROM scenes WHERE id=?1", [id], |r| r.get(0)).map_err(e)?;
        if current == group { continue; }
        let pos = group_end(&tx, group)?;
        n += tx.execute("UPDATE scenes SET grp=?1, pos=?2 WHERE id=?3", params![group, pos, id]).map_err(e)?;
    }
    tx.commit().map_err(e)?;
    Ok(json!({"moved": n, "group": group}))
}

/// Set the order of scenes inside their group: pass the names in the wanted order.
fn set_group_order(c: &mut Ctx, a: &Value) -> R {
    let tx = c.db.unchecked_transaction().map_err(e)?;
    for (i, name) in strs(a, "scenes").iter().enumerate() {
        let id = scene_id(&tx, name)?;
        tx.execute("UPDATE scenes SET pos=?1 WHERE id=?2", params![i as i64, id]).map_err(e)?;
    }
    tx.commit().map_err(e)?;
    Ok(json!({"ok": true}))
}

fn create_scene(c: &mut Ctx, a: &Value) -> R {
    let name = req(a, "name")?;
    let u = uris(a, "uris")?;
    let tx = c.db.unchecked_transaction().map_err(e)?;
    let group = s(a, "group").unwrap_or("");
    let pos = group_end(&tx, group)?;
    tx.execute("INSERT INTO scenes(name,description,grp,pos) VALUES(?1,?2,?3,?4)", params![name, s(a, "description").unwrap_or(""), group, pos])
        .map_err(|x| if x.to_string().contains("UNIQUE") { format!("scene '{name}' already exists") } else { e(x) })?;
    let sid = tx.last_insert_rowid();
    let (mut missing, mut added) = (vec![], 0i64);
    for x in &u {
        if tx.query_row("SELECT 1 FROM tracks WHERE uri=?1", [x], |_| Ok(())).is_err() { missing.push(x.clone()); continue; }
        added += tx.execute("INSERT OR IGNORE INTO scene_tracks(scene_id,uri,pos) VALUES(?1,?2,?3)", params![sid, x, added]).map_err(e)? as i64;
    }
    tx.commit().map_err(e)?;
    Ok(json!({"scene": name, "tracks": added, "unknown_tracks": missing}))
}

fn add_to_scene(c: &mut Ctx, a: &Value) -> R {
    let id = scene_id(&c.db, req(a, "scene")?)?;
    let u = uris(a, "uris")?;
    let mut pos: i64 = c.db.query_row("SELECT coalesce(max(pos)+1,0) FROM scene_tracks WHERE scene_id=?1", [id], |r| r.get(0)).map_err(e)?;
    let (mut n, mut missing) = (0, vec![]);
    for x in u {
        if c.db.query_row("SELECT 1 FROM tracks WHERE uri=?1", [&x], |_| Ok(())).is_err() { missing.push(x); continue; }
        let k = c.db.execute("INSERT OR IGNORE INTO scene_tracks(scene_id,uri,pos) VALUES(?1,?2,?3)", params![id, x, pos]).map_err(e)?;
        if k > 0 { pos += 1; n += 1; }
    }
    Ok(json!({"added": n, "unknown_tracks": missing, "note": "if the scene is live, run push_scene to sync Spotify"}))
}

fn remove_from_scene(c: &mut Ctx, a: &Value) -> R {
    let id = scene_id(&c.db, req(a, "scene")?)?;
    let mut n = 0;
    for x in uris(a, "uris")? { n += c.db.execute("DELETE FROM scene_tracks WHERE scene_id=?1 AND uri=?2", params![id, x]).map_err(e)?; }
    Ok(json!({"removed": n}))
}

fn get_scene(c: &mut Ctx, a: &Value) -> R {
    let name = req(a, "scene")?;
    let id = scene_id(&c.db, name)?;
    let (n, d, sp): (String, String, Option<String>) = c.db.query_row("SELECT name,description,spotify_id FROM scenes WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(e)?;
    let tracks = track_rows(&c.db, &format!("t.uri IN (SELECT uri FROM scene_tracks WHERE scene_id={id})"), vec![], 1, 1000)?;
    // keep playlist order
    let order = scene_uris(&c.db, id)?;
    let mut tv = tracks.as_array().cloned().unwrap_or_default();
    tv.sort_by_key(|t| order.iter().position(|u| Some(u.as_str()) == t["uri"].as_str()).unwrap_or(usize::MAX));
    let group: String = c.db.query_row("SELECT grp FROM scenes WHERE id=?1", [id], |r| r.get(0)).map_err(e)?;
    Ok(json!({"name": n, "group": group, "description": d, "state": if sp.is_some() {"live"} else {"draft"}, "spotify_id": sp, "tracks": tv, "images": scene_images(&c.db, id)}))
}

fn list_scenes(c: &mut Ctx, a: &Value) -> R {
    let f = match s(a, "state") { Some("draft") => "WHERE spotify_id IS NULL", Some("live") => "WHERE spotify_id IS NOT NULL", _ => "" };
    let mut st = c.db.prepare(&format!(
        "SELECT s.name, s.description, s.spotify_id, (SELECT count(*) FROM scene_tracks WHERE scene_id=s.id), s.id,
           (SELECT coalesce(sum(t.duration_ms),0) FROM scene_tracks st JOIN tracks t ON t.uri=st.uri WHERE st.scene_id=s.id),
           s.grp
         FROM scenes s {f} ORDER BY s.grp='', s.grp COLLATE NOCASE, s.pos, s.name COLLATE NOCASE")).map_err(e)?;
    let rows = st.query_map([], |r| Ok(json!({"name": r.get::<_, String>(0)?, "description": r.get::<_, String>(1)?,
        "state": if r.get::<_, Option<String>>(2)?.is_some() {"live"} else {"draft"}, "spotify_id": r.get::<_, Option<String>>(2)?,
        "tracks": r.get::<_, i64>(3)?, "id": r.get::<_, i64>(4)?, "duration_ms": r.get::<_, i64>(5)?, "group": r.get::<_, String>(6)?})))
        .map_err(e)?.collect::<Result<Vec<_>, _>>().map_err(e)?;
    let rows: Vec<Value> = rows.into_iter().map(|mut v| {
        let id = v["id"].as_i64().unwrap_or(0);
        v["images"] = json!(scene_images(&c.db, id));
        v.as_object_mut().map(|o| o.remove("id"));
        v
    }).collect();
    Ok(json!(rows))
}

fn delete_scene(c: &mut Ctx, a: &Value) -> R {
    let id = scene_id(&c.db, req(a, "scene")?)?;
    let live: Option<String> = c.db.query_row("SELECT spotify_id FROM scenes WHERE id=?1", [id], |r| r.get(0)).map_err(e)?;
    if live.is_some() { return Err("scene is live on Spotify: retire_scene first (or you'd orphan the playlist)".into()); }
    c.db.execute("DELETE FROM scenes WHERE id=?1", [id]).map_err(e)?;
    Ok(json!({"deleted": true}))
}

/// Create the Spotify playlist for a draft, or sync an already-live one.
fn push_scene(c: &mut Ctx, a: &Value) -> R {
    let name = req(a, "scene")?;
    let id = scene_id(&c.db, name)?;
    let (n, d, sp): (String, String, Option<String>) = c.db.query_row("SELECT name,description,spotify_id FROM scenes WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(e)?;
    let u = scene_uris(&c.db, id)?;
    if u.is_empty() { return Err("scene has no tracks".into()); }
    let public = flag(a, "public");
    let (pid, created) = match sp {
        Some(p) => { c.sp()?.update_details(&p, &n, &d)?; c.sp()?.replace_items(&p, &u)?; (p, false) }
        None => {
            let p = c.sp()?.create_playlist(&n, &d, public)?;
            // Persist the id first so a failed add doesn't orphan a playlist.
            c.db.execute("UPDATE scenes SET spotify_id=?1 WHERE id=?2", params![p, id]).map_err(e)?;
            c.sp()?.add_items(&p, &u)?;
            (p, true)
        }
    };
    Ok(json!({"scene": n, "spotify_id": pid, "url": format!("https://open.spotify.com/playlist/{pid}"), "tracks": u.len(), "created": created}))
}

/// Remove the playlist from Spotify (unfollow); the scene stays in the local library as a draft.
fn retire_scene(c: &mut Ctx, a: &Value) -> R {
    let names = strs(a, "scenes");
    let names = if names.is_empty() { vec![req(a, "scene")?.to_string()] } else { names };
    let mut out = vec![];
    for n in names {
        let id = scene_id(&c.db, &n)?;
        let sp: Option<String> = c.db.query_row("SELECT spotify_id FROM scenes WHERE id=?1", [id], |r| r.get(0)).map_err(e)?;
        match sp {
            None => out.push(json!({"scene": n, "retired": false, "reason": "already a draft"})),
            Some(p) => {
                c.sp()?.unfollow_playlist(&p)?;
                c.db.execute("UPDATE scenes SET spotify_id=NULL WHERE id=?1", [id]).map_err(e)?;
                out.push(json!({"scene": n, "retired": true}));
            }
        }
    }
    Ok(json!(out))
}
