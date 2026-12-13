<script lang="ts">
  import {playFrom, pushScene, sceneMenu} from "../lib/actions";
  import {api} from "../lib/api";
  import {fmtLong, hue, plural} from "../lib/format";
  import {resource} from "../lib/state.svelte";
  import {anchor} from "../lib/ui.svelte";
  import type {SceneDetail} from "../lib/types";
  import BusyButton from "../components/BusyButton.svelte";
  import Cover from "../components/Cover.svelte";
  import Icon from "../components/Icon.svelte";
  import TrackTable from "../components/TrackTable.svelte";

  let {name}: {name: string} = $props();
  const scene = resource(() => api<SceneDetail>("get_scene", {scene: name}));
  let sc = $derived(scene.data);
  let total = $derived(sc?.tracks.reduce((a, t) => a + (t.duration_ms || 0), 0) ?? 0);
</script>

{#if scene.error}
  <div class="empty"><h3>Scene not found</h3><p>{scene.error}</p><a class="btn btn-white" href="#/">Go home</a></div>
{:else if sc}
  <header class="hero" style="--hero: hsl({hue(sc.name)} 28% 32%)">
    <Cover name={sc.name} images={sc.images} />
    <div style="min-width:0">
      <div class="kind">{sc.state === "live" ? "Scene · on Spotify" : "Scene · draft"}{sc.group ? ` · ${sc.group}` : ""}</div>
      <h1>{sc.name}</h1>
      {#if sc.description}<div class="desc">{sc.description}</div>{/if}
      <div class="meta">dnd-tunes <span>· {plural(sc.tracks.length, "track")}, {fmtLong(total)}</span></div>
    </div>
  </header>
  <div class="actions">
    <button class="play-btn big" title="Play" aria-label="Play scene" disabled={!sc.tracks.length} onclick={() => playFrom()}><Icon name="play" large /></button>
    <BusyButton class="btn btn-outline" disabled={!sc.tracks.length} onclick={async () => { await pushScene(name); }}>{sc.state === "live" ? "Sync to Spotify" : "Add to Spotify"}</BusyButton>
    {#if sc.spotify_id}<a class="icon-btn" href="https://open.spotify.com/playlist/{sc.spotify_id}" target="_blank" rel="noopener" title="Open in Spotify" aria-label="Open in Spotify"><Icon name="ext" large /></a>{/if}
    <button class="icon-btn" title="More options" aria-label="More options" onclick={e => sceneMenu(anchor(e), name)}><Icon name="more" large /></button>
  </div>
  <div style="padding:0 24px 24px">
    {#if sc.tracks.length}<TrackTable rows={sc.tracks} scene />
    {:else}<div class="empty"><h3>This scene is empty</h3><p>Find tracks in your library and add them here.</p><a class="btn btn-white" href="#/tracks">Browse tracks</a></div>{/if}
  </div>
{/if}
