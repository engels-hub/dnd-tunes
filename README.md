# dnd-tunes

Scene playlists for a D&D campaign, without drowning your Spotify in them.

- **Local playlist drafts.** Every scene playlist is stored in a small SQLite library. It only becomes a real
  Spotify playlist when you *push* it, and after the session you *retire* it again. It stays in the library.
- **Agent accessible** through an MCP server: it can search your library by tags and sound,
  draft scenes, and push them when you say so.
- **Clustering in three layers**, all feeding one *propose → you approve* tag flow:
  1. **Audio features** (energy, valence, tempo, instrumentalness) from ReccoBeats: a fast web lookup.
  2. **Local AI listening**: Essentia models analyze 30 s Deezer previews on your machine and propose
     `vibe:*` / `vocals:*` tags and store a sound fingerprint.
  3. **Clusters**: k-means over those fingerprints groups tracks that sound alike. Name a cluster
     ("Battle & epic") and its tags are proposed for every member.

![Scene page](docs/screenshots/2-scene.png)

## Why

- Declutters your Spotify page
- Allows better clustering of music (intensity, mood, tempo and other tags)
- Thinner client, takes less space and works faster
- Better Agent integration
- Speeds up prep

## Requirements

- Linux x86-64 (the audio AI's `essentia-tensorflow` is x86-64 only; everything else is portable)
- Rust toolchain and Node.js 22+ to build (`cargo` runs `npm` for the web UI; neither is needed to run it)
- Python 3.9+ with `venv`, only for the optional audio analyzer
- A Spotify account and a free app on the Spotify developer dashboard (Personal tier)

## Setup

```bash
# 1. build (≈3 MB static-ish binary)
cargo build --release
install -m755 target/release/dnd-tunes ~/.local/bin/

# 2. Spotify app: https://developer.spotify.com/dashboard → Create app
#    Redirect URI: http://127.0.0.1:8888/callback     APIs: Web API, Web Playback SDK
#    Copy the Client ID (no secret needed — login uses PKCE)
dnd-tunes login --client-id <YOUR_CLIENT_ID>

# 3. optional: install the local audio AI (one-time, ~500 MB incl. TensorFlow, models ~23 MB)
dnd-tunes setup-analyzer
```

### Connect Claude

Claude Code:

```bash
claude mcp add dnd-tunes -- ~/.local/bin/dnd-tunes mcp
```

Any other MCP client: run `dnd-tunes mcp` as a stdio server, e.g.

```json
{ "mcpServers": { "dnd-tunes": { "command": "/home/YOU/.local/bin/dnd-tunes", "args": ["mcp"] } } }
```

### Web UI

```bash
dnd-tunes serve            # http://127.0.0.1:7878
```

### Groups

Scenes can be put into named groups (a session, a campaign) from a scene's **⋯** menu, the New scene
dialog, or by asking Claude. A group's **⋯** menu adds or removes all its scenes on Spotify at once.

### Mouse and keyboard

- Drag tracks to reorder a scene, or onto a scene in the sidebar to add them. Ctrl/Shift-click selects several.
- Drag scenes to reorder them or move them between groups; drop on *new group* to start one.
- Right-click a track or scene for its menu. Removals, moves and reorders can be undone (Ctrl+Z).
- **Ctrl+K** jumps to any scene, **?** lists every shortcut.
- **Table mode** (a tab at the top) shows a group's scenes as big buttons: press 1-9 to fade across to a scene and loop it.
- **Intensity** (Low / Medium / High, or `[` and `]`) limits a scene's loop to tracks tagged `intensity:1-2`, `3` or `4-5`. Each scene keeps its own setting.
  Set it on the scene page, in the player, or by right-clicking a scene in Table mode.
- **Edit stats** (a track's **⋯** or right-click menu) sets its intensity, energy, mood, tempo and tags by
  hand. An edited track is locked: analysis suggests nothing for it and Claude can't remove its tags.
  It has a player, so you can listen while you decide.

### Player

Press play on a scene or a track and the browser tab itself becomes a Spotify device (Web Playback SDK).
Drafts play too, without creating a playlist. It needs Spotify Premium and a browser with DRM (Widevine)
enabled. Logins made before the player existed lack the permission: run `dnd-tunes login` once more.
The page receives your Spotify access token from the loopback server, so don't run `serve` on a machine
shared with people you don't trust.

### Working on the UI

With `dnd-tunes serve` running, `cd ui && npm run dev` serves the UI with hot reload and forwards API calls
to it (`DND_TUNES_PORT` if it is not on 7878). `npm run check` type-checks it.

## Typical workflow

1. **Clean up Spotify:** *Sources → Choose playlists*, select your scene playlists, tick
   *Remove from Spotify after importing*, then *Import selected*. They become draft scenes; Spotify is tidy.
2. **Gather evidence:** *Sources → Audio features → Fetch*, then *Listening → Analyze* (or `dnd-tunes enrich && dnd-tunes analyze`).
3. **Cluster:** *Clusters → Group my library*, or ask Claude: *"cluster my library and name the clusters"*.
4. **Review:** *Review tags* in the sidebar. Approve or reject a whole tag at once, or per track.
   Claude only ever *proposes* tags; `find_tracks` uses approved tags by default.
5. **Before a session:** *"Claude, build a scene for a crypt delve that ends in a boss fight and push it"*.
6. **After the session:** *Home → Remove all from Spotify*.

## Tags

`category:value`, lowercase. Core categories (Claude is told to reuse these):

| category | examples |
|---|---|
| `mood:` | eerie, tense, somber, peaceful, joyful, triumphant, mysterious, ominous, heroic |
| `intensity:` | 1 (background) … 5 (boss fight) |
| `setting:` | tavern, city, forest, dungeon, crypt, underdark, sea, castle, feywild … |
| `use:` | combat, boss, chase, exploration, travel, social, ambient, stealth, victory |
| `vocals:` / `tempo:` | none / yes, slow / fast |
| `vibe:` | from the audio AI: dark, epic, action, soundscape, meditative … |

Searches accept wildcards (`setting:*`) and numeric ranges (`energy_max`, `valence_min`, `tempo_min`, …).

## Command line

```
dnd-tunes status | enrich | analyze [--limit N] | serve [--port P] | mcp | setup-analyzer
dnd-tunes call <tool> '<json>'      # any MCP tool, e.g.
dnd-tunes call find_tracks '{"all":["setting:crypt"],"none":["vocals:yes"]}'
```

## Where things are

| | |
|---|---|
| Library | `~/.local/share/dnd-tunes/library.db` (SQLite: back it up, it's your memory) |
| Spotify login | `~/.config/dnd-tunes/spotify.json` (mode 600) |
| Audio analyzer | `~/.local/share/dnd-tunes/analyzer/` (venv, models, log) |

`DND_TUNES_HOME=/some/dir` puts everything in one directory instead.

## Performance

Measured on the test library (34 tracks):

- Binary 3.2 MB; the web UI server idles at ~5.5 MB RSS; the MCP server is similar.
- ReccoBeats lookup: ~1 s for 34 tracks (batches of 40).
- Audio analysis runs as a separate process only while analyzing: ~1–2 s per track,
  **~830 MB peak RAM** (TensorFlow), then exits.
- Similarity and k-means run in-process on the stored fingerprints (1280 floats per track), which
  is milliseconds for thousands of tracks.

## Notes and limits

- Spotify has no hard playlist delete. *Retire* removes the playlist from your library (`DELETE /me/library`),
  which is the same as deleting it in the Spotify app.
- Uses the post-Feb-2026 Web API (`/me/playlists`, `/playlists/{id}/items`, `/me/library`).
  Spotify search returns at most 10 results per query.
- ReccoBeats and Deezer are free third-party services with no guarantees. Unknown tracks are skipped and
  remembered, so they are not looked up again. Some tracks have no Deezer preview and skip the audio step.
- The analyzers are evidence, not truth (e.g. a tempo estimate can be doubled; the mood model once called
  *Into the West* "christmas"). That is why everything they produce goes through review.
- The web UI listens on 127.0.0.1 only, rejects foreign `Host`/`Origin` headers and non-JSON posts.

## Layout

```
src/main.rs      CLI
src/ops.rs       every operation (MCP tools + web API call the same functions)
src/mcp.rs       MCP stdio server, tool schemas, instructions for Claude
src/web.rs       local web server
ui/              the web UI: Svelte 5 + TypeScript, built by Vite (build.rs) and compiled into the binary
                 ui/src/lib: state, player, edits, drag and drop; ui/src/views: one file per page
src/spotify.rs   Spotify Web API client + PKCE login
src/enrich.rs    ReccoBeats, Deezer previews, analyzer sidecar runner
src/cluster.rs   vector spaces, similarity, k-means
src/db.rs        schema
analyzer/analyze.py   Essentia sidecar (embedded in the binary, written out at run time)
```
