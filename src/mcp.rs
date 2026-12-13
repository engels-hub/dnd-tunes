//! Minimal MCP server over stdio (JSON-RPC 2.0, newline-delimited).
use crate::ops::{self, Ctx};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

const INSTRUCTIONS: &str = r#"dnd-tunes manages the user's D&D scene playlists. Scenes live in a local library as DRAFTS and only
become Spotify playlists when pushed (push_scene). After a session, retire_scene removes them from Spotify but keeps
them locally. Never retire or delete scenes unless the user asks.

TAGS use "category:value", lowercase, hyphens for spaces. Reuse existing tags (tag_vocabulary) before inventing new ones.
Core categories:
  mood:      eerie, tense, somber, melancholy, peaceful, joyful, triumphant, mysterious, ominous, whimsical, heroic, romantic
  intensity: 1..5   (1 = background ambience, 5 = boss fight)
  setting:   tavern, city, court, forest, wilderness, mountains, sea, desert, swamp, dungeon, crypt, cave, underdark, castle, temple, feywild, hells, astral, camp
  use:       combat, boss, chase, exploration, travel, social, ambient, stealth, ritual, victory, death, montage
  vocals:    none, yes      tempo: slow, fast
  vibe:*     comes from the audio analyzer (vibe:dark, vibe:epic, vibe:soundscape, ...). Treat as evidence, not final.
Tag status: PROPOSED (by you or the analyzers) vs APPROVED (by the user). propose_tags only ever proposes.
Only call approve_tags when the user has explicitly confirmed. find_tracks uses approved tags unless include_pending=true.

HOW TO CLUSTER / PICK SONGS
1. status -> see what is missing. enrich_features (fast, web lookup) and analyze_audio (local AI, ~1 s/track,
   call repeatedly with limit until remaining=0) add evidence and proposed tags.
2. untagged_tracks / pending_tags -> propose setting:/use:/mood: tags using the track, its existing scene names,
   features (energy/valence/tempo) and vibe:* tags.
3. discover_clusters groups tracks by how they SOUND. Name each cluster from its samples + top tags, then
   label_cluster with tags so all members get proposals. Ask the user to review proposals in the web UI.
4. To build a scene: find_tracks (tags with GLOB wildcards like "setting:*", numeric ranges like energy_max),
   similar_tracks ("more like these"), then create_scene with an ordered list of URIs (aim for 45-90 minutes),
   and push_scene only when the user wants it on Spotify."#;

fn t(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({"name": name, "description": desc, "inputSchema": {"type": "object", "properties": props, "required": required}})
}

fn tools() -> Value {
    let uris = json!({"type": "array", "items": {"type": "string"}, "description": "Spotify track URIs, IDs or open.spotify.com links"});
    let strs = json!({"type": "array", "items": {"type": "string"}});
    let num = json!({"type": "number"});
    let int = json!({"type": "integer"});
    let str_ = json!({"type": "string"});
    let boolean = json!({"type": "boolean"});
    json!([
        t("status", "Library overview: counts of tracks, untagged tracks, pending proposals, draft/live scenes, enrichment progress, login state.", json!({}), &[]),
        t("tag_vocabulary", "All tags in use with approved/pending counts. Check before proposing to keep tags consistent.", json!({}), &[]),
        t("untagged_tracks", "Tracks with no tags yet, with the scenes they appear in, features and cluster (hints for tagging).", json!({"limit": int}), &[]),
        t("propose_tags", "Propose tags for tracks (stored as PROPOSED for the user to review).",
          json!({"items": {"type": "array", "items": {"type": "object", "properties": {"uri": str_, "tags": strs}, "required": ["uri", "tags"]}}}), &["items"]),
        t("pending_tags", "Tracks with proposed (unapproved) tags, plus counts per tag/source. source filter: claude|features|audio|cluster.", json!({"limit": int, "source": str_}), &[]),
        t("approve_tags", "Approve pending tags. ONLY when the user confirmed. Narrow with uris, tags and/or source; none = approve everything pending.", json!({"uris": uris, "tags": strs, "source": str_}), &[]),
        t("reject_tags", "Delete pending tags. Narrow with uris, tags and/or source.", json!({"uris": uris, "tags": strs, "source": str_}), &[]),
        t("remove_tags", "Remove tags (approved or not) from tracks. Tracks the user edited (user_edited) are locked and skipped.", json!({"uris": uris, "tags": strs}), &["uris", "tags"]),
        t("find_tracks", "Search the local library. all/any/none take tags with GLOB wildcards (\"setting:*\"). Numeric filters: energy_min/max, valence_min/max, tempo_min/max, instrumentalness_min/max, acousticness_min/max, danceability_min/max (ReccoBeats, 0..1, tempo bpm) and aggressive_min/max, relaxed_min/max, instrumental_min/max (audio analyzer, 0..1). Approved tags only unless include_pending.",
          json!({"all": strs, "any": strs, "none": strs, "text": str_, "in_scene": str_, "not_in_scene": str_, "cluster": int, "include_pending": boolean, "limit": int,
                 "energy_min": num, "energy_max": num, "valence_min": num, "valence_max": num, "tempo_min": num, "tempo_max": num,
                 "instrumentalness_min": num, "acousticness_min": num, "acousticness_max": num, "danceability_max": num,
                 "aggressive_min": num, "aggressive_max": num, "relaxed_min": num, "relaxed_max": num, "instrumental_min": num}), &[]),
        t("describe_tracks", "Full details (tags incl. pending marked '?', scenes, features, cluster) for given tracks.", json!({"uris": uris}), &["uris"]),
        t("similar_tracks", "'More like these': nearest tracks by sound (audio embeddings, else ReccoBeats features, else shared tags).", json!({"uris": uris, "limit": int, "space": {"type": "string", "enum": ["audio", "features"]}}), &["uris"]),
        t("add_tracks", "Add tracks to the library you already know metadata for.", json!({"tracks": {"type": "array", "items": {"type": "object", "properties": {"uri": str_, "name": str_, "artist": str_, "album": str_}, "required": ["uri", "name"]}}}), &["tracks"]),
        t("search_spotify", "Search Spotify for tracks (max 10 results). Results are added to the library automatically.", json!({"query": str_, "limit": int}), &["query"]),
        t("enrich_features", "Layer 1: fetch audio features (energy, valence, tempo, instrumentalness...) from ReccoBeats for tracks that lack them, and propose intensity/vocals/tempo/mood tags.", json!({"limit": int}), &[]),
        t("fetch_artwork", "Fill in missing album art for tracks (Spotify first, then Deezer). Used for scene cover mosaics.", json!({"limit": int}), &[]),
        t("analyze_audio", "Layer 2: run the local audio AI on 30 s previews of not-yet-analyzed tracks (default 25 per call, ~1 s each). Proposes vibe:* and vocals tags and stores sound embeddings. Repeat until remaining=0.", json!({"limit": int}), &[]),
        t("discover_clusters", "Layer 3: k-means cluster the library by sound (audio embeddings, else features). Replaces the previous clustering. Returns per cluster: samples closest to the centre, top tags, average features.", json!({"k": int, "space": {"type": "string", "enum": ["audio", "features"]}, "sample": int}), &[]),
        t("list_clusters", "Show the current clusters (same summary as discover_clusters).", json!({"sample": int}), &[]),
        t("label_cluster", "Name a cluster and propose tags for its members (optionally only those within max_distance of the centre).", json!({"cluster": int, "label": str_, "tags": strs, "max_distance": num}), &["cluster", "label"]),
        t("list_spotify_playlists", "The user's playlists on Spotify; 'managed' = already linked to a scene.", json!({}), &[]),
        t("import_playlists", "Import Spotify playlists into the library as scenes. retire_from_spotify=true removes them from Spotify after the import is saved (only with user's consent).", json!({"playlists": strs, "retire_from_spotify": boolean}), &["playlists"]),
        t("list_scenes", "List scenes with their group, ordered by group. state: draft | live | all.", json!({"state": str_}), &[]),
        t("get_scene", "A scene with its ordered tracks and their tags.", json!({"scene": str_}), &["scene"]),
        t("create_scene", "Create a draft scene (local only) with an ordered list of tracks.", json!({"name": str_, "description": str_, "group": str_, "uris": uris}), &["name"]),
        t("set_group", "Put scenes into a named group (e.g. one per session or campaign), appended in the order given. group=\"\" ungroups.", json!({"scenes": strs, "group": str_}), &["scenes", "group"]),
        t("set_group_order", "Set the order of scenes inside a group: pass the scene names in the wanted order.", json!({"scenes": strs}), &["scenes"]),
        t("update_scene", "Rename a scene and/or change its description.", json!({"scene": str_, "name": str_, "description": str_}), &["scene"]),
        t("add_to_scene", "Append tracks to a scene.", json!({"scene": str_, "uris": uris}), &["scene", "uris"]),
        t("remove_from_scene", "Remove tracks from a scene.", json!({"scene": str_, "uris": uris}), &["scene", "uris"]),
        t("set_scene_order", "Reorder a scene: pass its URIs in the new order.", json!({"scene": str_, "uris": uris}), &["scene", "uris"]),
        t("push_scene", "Create the Spotify playlist for a draft scene, or sync an already-live one. Private unless public=true.", json!({"scene": str_, "public": boolean}), &["scene"]),
        t("retire_scene", "Remove scene playlist(s) from Spotify; they stay in the local library as drafts.", json!({"scene": str_, "scenes": strs}), &[]),
        t("delete_scene", "Permanently delete a DRAFT scene from the local library (tracks and tags are kept).", json!({"scene": str_}), &["scene"]),
    ])
}

pub fn serve(mut ctx: Ctx) {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() { continue; }
        let msg: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let _ = writeln!(out, "{}", json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}}));
                let _ = out.flush();
                continue;
            }
        };
        let Some(id) = msg.get("id").cloned() else { continue }; // notification: no reply
        let method = msg["method"].as_str().unwrap_or("");
        let result: Result<Value, (i64, String)> = match method {
            "initialize" => Ok(json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "dnd-tunes", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUCTIONS
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools()})),
            "tools/call" => {
                let name = msg["params"]["name"].as_str().unwrap_or("");
                let args = msg["params"].get("arguments").cloned().unwrap_or(json!({}));
                if !tools().as_array().unwrap().iter().any(|t| t["name"] == name) {
                    Err((-32602, format!("unknown tool {name}")))
                } else {
                    Ok(match ops::call(&mut ctx, name, &args) {
                        Ok(v) => json!({"content": [{"type": "text", "text": v.to_string()}]}),
                        Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
                    })
                }
            }
            _ => Err((-32601, format!("method not found: {method}"))),
        };
        let resp = match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err((c, m)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": m}}),
        };
        let _ = writeln!(out, "{resp}");
        let _ = out.flush();
    }
}
