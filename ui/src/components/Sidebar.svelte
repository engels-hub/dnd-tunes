<script lang="ts">
  import {groupMenu, newScene, sceneMenu, shortcutsHelp, cueScene} from "../lib/actions";
  import {plural, sceneHash} from "../lib/format";
  import {dragScene, dropOnGroup, dropOnNewGroup, dropOnScene} from "../lib/scene-dnd";
  import {app, groupNames, sceneOnPage, toggleFold} from "../lib/state.svelte";
  import {anchor} from "../lib/ui.svelte";
  import type {Scene} from "../lib/types";
  import Cover from "./Cover.svelte";
  import Icon, {type IconName} from "./Icon.svelte";

  const ROUTES: [string, string, IconName][] = [["#/", "Home", "home"], ["#/review", "Review tags", "review"], ["#/tracks", "Tracks", "tracks"], ["#/clusters", "Clusters", "clusters"], ["#/sources", "Sources", "sources"]];
  let list = $derived(app.scenes.filter(s => app.libFilter === "all" || s.state === app.libFilter));
  let groups = $derived(groupNames(list));
  let loose = $derived(list.filter(s => !s.group));

  function contextmenu(s: Scene, e: MouseEvent) {
    e.preventDefault();
    sceneMenu(anchor(e), s.name, [{label: "Play", run: () => cueScene(s.name)}]);
  }
</script>

{#snippet item(s: Scene)}
  <a class={["lib-item", s.name === sceneOnPage() && "on"]} href={sceneHash(s.name)} {@attach dragScene(s)} {@attach dropOnScene(s, "down")} oncontextmenu={e => contextmenu(s, e)}>
    <Cover name={s.name} images={s.images} />
    <div style="min-width:0"><div class="t">{s.name}</div><div class="s">{#if s.state === "live"}<span class="dot" title="On Spotify"></span>On Spotify{:else}Draft{/if} · {plural(s.tracks, "track")}</div></div>
  </a>
{/snippet}

<nav class="panel nav">
  {#each ROUTES as [href, label, icon]}
    <a {href} class={[(app.hash === href || (href !== "#/" && app.hash.startsWith(href))) && "on"]}><Icon name={icon} large />{label}
      {#if icon === "review" && app.status.pending_tag_proposals}<span class="count">{app.status.pending_tag_proposals}</span>{/if}</a>
  {/each}
</nav>
<section class="panel lib">
  <div class="lib-head">
    <h2><Icon name="library" large />Your scenes</h2>
    <span class="head-btns">
      <button class="icon-btn" title="Keyboard shortcuts (?)" aria-label="Keyboard shortcuts" onclick={shortcutsHelp}>?</button>
      <button class="icon-btn" title="New scene" aria-label="New scene" onclick={newScene}><Icon name="plus" /></button>
    </span>
  </div>
  <div class="chips">
    {#each [["all", "All"], ["live", "On Spotify"], ["draft", "Drafts"]] as const as [key, label]}
      <button class={["chip", app.libFilter === key && "on"]} onclick={() => app.libFilter = key}>{label}</button>
    {/each}
  </div>
  <div class="lib-list">
    {#each groups as g (g)}
      <div class="group-head" {@attach dropOnGroup(g)} role="group" aria-label={g}>
        <button class={["fold", app.closed.includes(g) && "closed"]} aria-expanded={!app.closed.includes(g)} onclick={() => toggleFold(g)}><Icon name="down" /><span>{g}</span></button>
        <button class="icon-btn" title="Group options" aria-label="Options for {g}" onclick={e => groupMenu(anchor(e), g)}><Icon name="more" /></button>
      </div>
      {#if !app.closed.includes(g)}{#each list.filter(s => s.group === g) as s (s.name)}{@render item(s)}{/each}{/if}
    {/each}
    {#if groups.length && loose.length}<div class="group-head" style="padding-left:8px" role="group" aria-label="Ungrouped" {@attach dropOnGroup("")}>Ungrouped</div>{/if}
    {#each loose as s (s.name)}{@render item(s)}{/each}
    {#if !list.length}<p style="color:var(--subdued);padding:8px 16px;margin:0">No scenes here.</p>{/if}
    <div class="new-group" role="group" {@attach dropOnNewGroup()}>Drop here for a new group</div>
  </div>
</section>
