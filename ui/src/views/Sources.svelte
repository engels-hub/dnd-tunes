<script lang="ts">
  import {api} from "../lib/api";
  import {plural} from "../lib/format";
  import {app, refresh} from "../lib/state.svelte";
  import {modal, toast} from "../lib/ui.svelte";
  import type {Playlist} from "../lib/types";
  import BusyButton from "../components/BusyButton.svelte";

  let s = $derived(app.status);
  let picked = $state<string[]>([]);
  let retire = $state(false);
  const pct = (a: number, b: number) => b ? Math.round(100 * a / b) : 0;

  async function load() { app.playlists = await api<Playlist[]>("list_spotify_playlists"); picked = []; }
  async function importPicked() {
    if (!picked.length) return toast("Select at least one playlist", true);
    if (retire && !await modal({title: `Import and remove ${plural(picked.length, "playlist")}?`, text: "They become scenes here and disappear from your Spotify library once the import is saved.", confirm: "Import"})) return;
    const r = await api("import_playlists", {playlists: picked, retire_from_spotify: retire});
    app.playlists = null;
    toast(`Imported ${plural(r.length, "scene")}`);
    await refresh();
  }
  async function enrich() { const r = await api("enrich_features"); toast(`Found features for ${r.found} of ${plural(r.looked_up, "track")}`); await refresh(); }
  async function artwork() { const r = await api("fetch_artwork"); toast(`Found covers for ${r.found} of ${plural(r.looked_up, "track")}`); await refresh(); }
  async function analyze() { const r = await api("analyze_audio", {limit: 50}); toast(`Listened to ${plural(r.analyzed, "track")}${r.no_preview ? `, ${r.no_preview} without a preview` : ""}`); await refresh(); }
</script>

<div class="page">
  <h1 class="page-title">Sources</h1>
  <p class="lede">Where tracks and sound data come from.</p>
  <section class="group"><h2>Spotify</h2>
    <div class="setting"><div class="l"><div>Account</div><div>{#if s.spotify_logged_in}Connected{:else}Not connected. Run <code>dnd-tunes login --client-id &lt;ID&gt;</code> in a terminal.{/if}</div></div></div>
    <div class="setting"><div class="l"><div>Import playlists</div><div>Turn existing Spotify playlists into scenes. You can remove them from Spotify afterwards.</div></div>
      <BusyButton class="btn btn-outline btn-sm" disabled={!s.spotify_logged_in} onclick={load}>Choose playlists</BusyButton></div>
    {#if app.playlists && !app.playlists.length}<p class="lede" style="margin-top:16px">No playlists on your Spotify account.</p>
    {:else if app.playlists}
      <div style="margin:8px 0 0">
        <table class="tl"><thead><tr><th style="width:40px"></th><th>Playlist</th><th style="width:100px">Tracks</th><th style="width:140px"></th></tr></thead>
          <tbody><tr class="spacer"><td colspan="4"></td></tr>
            {#each app.playlists as p (p.id)}
              <tr class="row"><td><input type="checkbox" class="check" value={p.id} bind:group={picked} disabled={p.managed} aria-label="Select {p.name}"></td>
                <td>{p.name}</td><td style="color:var(--subdued)">{p.tracks ?? ""}</td><td style="color:var(--subdued);font-size:13px">{p.managed ? "Already a scene" : ""}</td></tr>
            {/each}
          </tbody></table>
        <div class="toolbar"><label style="display:flex;gap:8px;align-items:center;color:var(--subdued)"><input type="checkbox" class="check" bind:checked={retire}>Remove from Spotify after importing</label>
          <span class="grow"></span><BusyButton class="btn btn-white btn-sm" onclick={importPicked}>Import selected</BusyButton></div>
      </div>
    {/if}
  </section>
  <section class="group"><h2>Sound data</h2>
    <div class="setting"><div class="l"><div>Audio features</div><div>Energy, mood and tempo from ReccoBeats. {s.tracks_with_features} of {s.tracks} tracks{s.tracks_needing_feature_lookup ? `, ${s.tracks_needing_feature_lookup} not checked yet` : ""}.</div>
      <div class="progress"><i style="width:{pct(s.tracks - s.tracks_needing_feature_lookup, s.tracks)}%"></i></div></div>
      <BusyButton class="btn btn-outline btn-sm" disabled={!s.tracks_needing_feature_lookup} onclick={enrich}>Fetch</BusyButton></div>
    <div class="setting"><div class="l"><div>Album art</div><div>Covers for scene mosaics, from Spotify or Deezer. {s.tracks_with_artwork} of {s.tracks} tracks.</div>
      <div class="progress"><i style="width:{pct(s.tracks - s.tracks_needing_artwork, s.tracks)}%"></i></div></div>
      <BusyButton class="btn btn-outline btn-sm" disabled={!s.tracks_needing_artwork} onclick={artwork}>Fetch</BusyButton></div>
    <div class="setting"><div class="l"><div>Listening</div><div>{#if s.audio_analyzer_installed}A local model listens to 30-second previews on this computer. {s.tracks_audio_analyzed} of {s.tracks} tracks done.{:else}Not installed. Run <code>dnd-tunes setup-analyzer</code> once in a terminal.{/if}</div>
      <div class="progress"><i style="width:{pct(s.tracks - s.tracks_needing_audio_analysis, s.tracks)}%"></i></div></div>
      <BusyButton class="btn btn-outline btn-sm" disabled={!s.audio_analyzer_installed || !s.tracks_needing_audio_analysis} onclick={analyze}>{s.tracks_needing_audio_analysis ? `Analyze ${Math.min(50, s.tracks_needing_audio_analysis)}` : "Up to date"}</BusyButton></div>
  </section>
</div>
