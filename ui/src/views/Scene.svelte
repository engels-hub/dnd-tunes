<script lang="ts">
  import {playFrom, pushScene, sceneMenu} from "../lib/actions";
  import {api} from "../lib/api";
  import {fmtLong, hue, plural} from "../lib/format";
  import {resource} from "../lib/state.svelte";
  import {anchor} from "../lib/ui.svelte";
  import type {SceneDetail, Track} from "../lib/types";
  import BusyButton from "../components/BusyButton.svelte";
  import Cover from "../components/Cover.svelte";
  import Icon from "../components/Icon.svelte";
  import Intensity from "../components/Intensity.svelte";
  import Tag from "../components/Tag.svelte";
  import TrackTable from "../components/TrackTable.svelte";

  let {name}: {name: string} = $props();
  const scene = resource(() => api<SceneDetail>("get_scene", {scene: name}));
  let sc = $derived(scene.data);
  let total = $derived(sc?.tracks.reduce((a, t) => a + (t.duration_ms || 0), 0) ?? 0);

  /** The most common values of `pick` across the tracks, with the first track that had each. */
  function top(tracks: Track[], pick: (t: Track) => string[], limit: number) {
    const seen = new Map<string, {n: number; t: Track}>();
    for (const t of tracks) for (const v of pick(t)) { const s = seen.get(v) ?? {n: 0, t}; s.n++; seen.set(v, s); }
    return [...seen].sort((a, b) => b[1].n - a[1].n).slice(0, limit);
  }
  // approved tags only, and not intensity: that one is the filter above them
  let tags = $derived(top(sc?.tracks ?? [], t => (t.tags || "").split(" ").filter(x => x && !x.endsWith("?") && !x.startsWith("intensity:")), 6));
  let artists = $derived(top(sc?.tracks ?? [], t => t.artist ? [t.artist] : [], 3));
</script>

{#if scene.error}
  <div class="empty"><h3>Scene not found</h3><p>{scene.error}</p><a class="btn btn-white" href="#/">Go home</a></div>
{:else if sc}
  <div class="detail" style="--hero: hsl({hue(sc.name)} 30% 24%)">
    <div class="main">
      <h1>{sc.name}</h1>
      <div class="meta">{sc.state === "live" ? "On Spotify" : "Draft"}{sc.group ? ` · ${sc.group}` : ""} · {plural(sc.tracks.length, "track")} · {fmtLong(total)}</div>
      {#if sc.description}<div class="desc">{sc.description}</div>{/if}
      <div class="actions">
        <button class="play-btn big" title="Play" aria-label="Play scene" disabled={!sc.tracks.length} onclick={() => playFrom()}><Icon name="play" large /></button>
        <BusyButton class="btn btn-outline btn-sm" disabled={!sc.tracks.length} onclick={async () => { await pushScene(name); }}>{sc.state === "live" ? "Sync to Spotify" : "Add to Spotify"}</BusyButton>
        {#if sc.spotify_id}<a class="icon-btn" href="https://open.spotify.com/playlist/{sc.spotify_id}" target="_blank" rel="noopener" title="Open in Spotify" aria-label="Open in Spotify"><Icon name="ext" large /></a>{/if}
        <button class="icon-btn" title="More options" aria-label="More options" onclick={e => sceneMenu(anchor(e), name)}><Icon name="more" large /></button>
      </div>
      {#if sc.tracks.length}<TrackTable rows={sc.tracks} scene />
      {:else}<div class="empty"><h3>This scene is empty</h3><p>Find tracks in your library and add them here.</p><a class="btn btn-white" href="#/tracks">Browse tracks</a></div>{/if}
    </div>
    <aside class="about">
      <Cover name={sc.name} images={sc.images} />
      {#if sc.tracks.length}<Intensity scene={name} tracks={sc.tracks} />{/if}
      {#if tags.length}<div class="about-tags">{#each tags as [tag] (tag)}<Tag {tag} />{/each}</div>{/if}
      {#each artists as [artist, a] (artist)}
        <div class="tc">{#if a.t.image}<img class="thumb round" src={a.t.image} alt="" referrerpolicy="no-referrer">{:else}<span class="thumb round"><Icon name="note" /></span>{/if}<span class="who">{artist}</span></div>
      {/each}
    </aside>
  </div>
{/if}
