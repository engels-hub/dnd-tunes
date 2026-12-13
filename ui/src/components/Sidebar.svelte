<script lang="ts">
  import {groupMenu, newScene, sceneMenu, cueScene} from "../lib/actions";
  import {sceneHash} from "../lib/format";
  import {dragScene, dropOnGroup, dropOnNewGroup, dropOnScene} from "../lib/scene-dnd";
  import {app, groupNames, sceneOnPage, toggleFold} from "../lib/state.svelte";
  import {anchor} from "../lib/ui.svelte";
  import type {Scene} from "../lib/types";
  import Cover from "./Cover.svelte";
  import Icon, {type IconName} from "./Icon.svelte";

  const ROUTES: [string, string, IconName][] = [["#/review", "Review tags", "review"], ["#/clusters", "Clusters", "clusters"], ["#/sources", "Sources", "sources"]];
  let groups = $derived(groupNames());
  let loose = $derived(app.scenes.filter(s => !s.group));

  function contextmenu(s: Scene, e: MouseEvent) {
    e.preventDefault();
    sceneMenu(anchor(e), s.name, [{label: "Play", run: () => cueScene(s.name)}]);
  }
</script>

{#snippet item(s: Scene)}
  <a class={["lib-item", s.name === sceneOnPage() && "on"]} href={sceneHash(s.name)} {@attach dragScene(s)} {@attach dropOnScene(s, "down")} oncontextmenu={e => contextmenu(s, e)}>
    <Cover name={s.name} images={s.images} />
    <div class="t">{s.name}</div>{#if s.state === "live"}<span class="dot" title="On Spotify"></span>{/if}
  </a>
{/snippet}

<div class="lib-head">
  <h2><Icon name="library" />My Library</h2>
  <button class="icon-btn" title="New scene" aria-label="New scene" onclick={newScene}><Icon name="plus" /></button>
</div>
<nav class="nav">
  {#each ROUTES as [href, label, icon]}
    <a {href} class={[app.hash.startsWith(href) && "on"]}><Icon name={icon} />{label}
      {#if icon === "review" && app.status.pending_tag_proposals}<span class="count">{app.status.pending_tag_proposals}</span>{/if}</a>
  {/each}
</nav>
<div class="lib-list">
  {#each groups as g (g)}
    <div class="group-head" {@attach dropOnGroup(g)} role="group" aria-label={g}>
      <button class={["fold", app.closed.includes(g) && "closed"]} aria-expanded={!app.closed.includes(g)} onclick={() => toggleFold(g)}><span>{g}</span><Icon name="down" /></button>
      <button class="icon-btn" title="Group options" aria-label="Options for {g}" onclick={e => groupMenu(anchor(e), g)}><Icon name="more" /></button>
    </div>
    {#if !app.closed.includes(g)}{#each app.scenes.filter(s => s.group === g) as s (s.name)}{@render item(s)}{/each}{/if}
  {/each}
  {#if groups.length && loose.length}<div class="group-head" style="padding-left:8px" role="group" aria-label="Ungrouped" {@attach dropOnGroup("")}>Ungrouped</div>{/if}
  {#each loose as s (s.name)}{@render item(s)}{/each}
  <div class="new-group" role="group" {@attach dropOnNewGroup()}>Drop here for a new group</div>
</div>
