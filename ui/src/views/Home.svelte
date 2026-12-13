<script lang="ts">
  import {groupMenu, retireScenes, sceneMenu, cueScene} from "../lib/actions";
  import {fmtLong, groupHash, plural, sceneHash} from "../lib/format";
  import {dragScene, dropOnGroup, dropOnScene} from "../lib/scene-dnd";
  import {app, groupNames, inGroup} from "../lib/state.svelte";
  import {anchor} from "../lib/ui.svelte";
  import type {Scene} from "../lib/types";
  import Cover from "../components/Cover.svelte";

  let live = $derived(app.scenes.filter(s => s.state === "live"));
  let loose = $derived(app.scenes.filter(s => s.state === "draft" && !s.group));
  let groups = $derived(groupNames());
  let pending = $derived(app.status.pending_tag_proposals);

  function contextmenu(s: Scene, e: MouseEvent) {
    e.preventDefault();
    sceneMenu(anchor(e), s.name, [{label: "Play", run: () => cueScene(s.name)}]);
  }
</script>

{#snippet card(s: Scene)}
  <a class="card" href={sceneHash(s.name)} {@attach dragScene(s)} {@attach dropOnScene(s, "right")} oncontextmenu={e => contextmenu(s, e)}>
    <Cover name={s.name} images={s.images} />
    <div class="t">{s.name}</div><div class="s">{#if s.state === "live"}<span class="dot"></span>{/if}{plural(s.tracks, "track")} · {fmtLong(s.duration_ms)}</div>
  </a>
{/snippet}

<div class="page">
  {#if !app.status.spotify_logged_in}<div class="notice"><p><b>Spotify isn't connected.</b> Run <code>dnd-tunes login --client-id &lt;ID&gt;</code> in a terminal, then reload.</p></div>{/if}
  {#if pending}<div class="notice"><p><b>{plural(pending, "tag suggestion")}</b> waiting for review. Claude only searches by tags you've approved.</p><a class="btn btn-white btn-sm" href="#/review">Review</a></div>{/if}
  <section class="shelf">
    <div class="shelf-head"><h2>On Spotify now</h2>{#if live.length}<button class="link" onclick={() => retireScenes(live.map(s => s.name), `Remove ${plural(live.length, "scene")} from Spotify?`)}>Remove all from Spotify</button>{/if}</div>
    {#if live.length}<div class="cards">{#each live as s (s.name)}{@render card(s)}{/each}</div>
    {:else}<p class="lede">Nothing is on Spotify. Add the scenes you need before a session.</p>{/if}
  </section>
  {#each groups as g (g)}
    <section class="shelf" {@attach dropOnGroup(g)}>
      <div class="shelf-head"><h2>{g}</h2><span class="shelf-links"><a class="link" href={groupHash(g)}>Table mode</a><button class="link" onclick={e => groupMenu(anchor(e), g)}>Group options</button></span></div>
      <div class="cards">{#each inGroup(g) as s (s.name)}{@render card(s)}{/each}</div>
    </section>
  {/each}
  <section class="shelf" {@attach dropOnGroup("")}>
    <div class="shelf-head"><h2>{groups.length ? "Ungrouped drafts" : "Drafts"}</h2></div>
    {#if loose.length}<div class="cards">{#each loose as s (s.name)}{@render card(s)}{/each}</div>
    {:else}<p class="lede">{groups.length ? "Every draft is in a group." : "No drafts. Ask Claude to build a scene, or import playlists from Sources."}</p>{/if}
  </section>
</div>
