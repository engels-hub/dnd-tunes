<script lang="ts">
  import {groupMenu, retireScenes, sceneMenu, cueScene} from "../lib/actions";
  import {fmtLong, hue, plural, sceneHash} from "../lib/format";
  import {dragScene, dropOnGroup, dropOnScene} from "../lib/scene-dnd";
  import {app, groupNames, inGroup} from "../lib/state.svelte";
  import {anchor} from "../lib/ui.svelte";
  import type {Scene} from "../lib/types";
  import Cover from "../components/Cover.svelte";
  import Icon from "../components/Icon.svelte";
  import Shelf from "../components/Shelf.svelte";

  const shown = (list: Scene[]) => list.filter(s => app.libFilter === "all" || s.state === app.libFilter);
  let live = $derived(app.scenes.filter(s => s.state === "live"));
  let loose = $derived(shown(app.scenes.filter(s => !s.group)));
  let groups = $derived(groupNames(shown(app.scenes)));
  let pending = $derived(app.status.pending_tag_proposals);

  function contextmenu(s: Scene, e: MouseEvent) {
    e.preventDefault();
    sceneMenu(anchor(e), s.name, [{label: "Play", run: () => cueScene(s.name)}]);
  }
</script>

{#snippet card(s: Scene)}
  <a class="card" style="--tint: hsl({hue(s.name)} 55% 68%)" href={sceneHash(s.name)} {@attach dragScene(s)} {@attach dropOnScene(s, "right")} oncontextmenu={e => contextmenu(s, e)}>
    <Cover name={s.name} images={s.images} />
    <div class="head"><span class="t">{s.name}</span><span class="n" title={plural(s.tracks, "track")}>{s.tracks}</span></div>
    <div class="s">{#if s.state === "live"}<span class="dot" title="On Spotify"></span>{/if}{s.description || fmtLong(s.duration_ms)}</div>
  </a>
{/snippet}

<div class="page">
  <div class="chips flush">
    {#each [["all", "All"], ["live", "On Spotify"], ["draft", "Drafts"]] as const as [key, label]}
      <button class={["chip", app.libFilter === key && "on"]} onclick={() => app.libFilter = key}>{label}</button>
    {/each}
  </div>
  {#if !app.status.spotify_logged_in}<div class="notice"><p><b>Spotify isn't connected.</b> Run <code>dnd-tunes login --client-id &lt;ID&gt;</code> in a terminal, then reload.</p></div>{/if}
  {#if pending}<div class="notice"><p><b>{plural(pending, "tag suggestion")}</b> waiting for review. Claude only searches by tags you've approved.</p><a class="btn btn-white btn-sm" href="#/review">Review</a></div>{/if}
  {#each groups as g (g)}
    <section class="shelf" {@attach dropOnGroup(g)}>
      <Shelf title={g}>
        {#snippet extra()}<button class="icon-btn" title="Group options" aria-label="Options for {g}" onclick={e => groupMenu(anchor(e), g)}><Icon name="more" /></button>{/snippet}
        {#each shown(inGroup(g)) as s (s.name)}{@render card(s)}{/each}
      </Shelf>
    </section>
  {/each}
  <section class="shelf" {@attach dropOnGroup("")}>
    {#if loose.length}
      <Shelf title={groups.length ? "Ungrouped" : "Scenes"}>{#each loose as s (s.name)}{@render card(s)}{/each}</Shelf>
    {:else if !groups.length}
      <p class="lede">{app.scenes.length ? "No scenes match this filter." : "No scenes yet. Ask Claude to build one, or import playlists from Sources."}</p>
    {/if}
  </section>
  {#if live.length}<p><button class="link" onclick={() => retireScenes(live.map(s => s.name), `Remove ${plural(live.length, "scene")} from Spotify?`)}>Remove all from Spotify ({live.length})</button></p>{/if}
</div>
