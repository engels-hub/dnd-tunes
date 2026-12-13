<script lang="ts">
  import {cueScene, sceneLevelMenu} from "../lib/actions";
  import {groupHash, hue, plural} from "../lib/format";
  import {BAND_LABEL} from "../lib/intensity";
  import {bandOfScene} from "../lib/player.svelte";
  import {app, groupNames, inGroup} from "../lib/state.svelte";
  import {anchor} from "../lib/ui.svelte";
  import Cover from "../components/Cover.svelte";

  let {group}: {group: string} = $props();
  let scenes = $derived(inGroup(group));
  let groups = $derived(inGroup("").length ? [...groupNames(), ""] : groupNames());
  // the Table mode tab comes back to the group you used last
  $effect(() => { if (scenes.length) localStorage.tableGroup = group; });
</script>

{#if !app.scenes.length}
  <div class="empty"><h3>No scenes yet</h3><a class="btn btn-white" href="#/">Go home</a></div>
{:else}
  <div class="page">
    <div class="chips flush">
      {#each groups as g (g)}
        <a class={["chip", g === group && "on"]} href={groupHash(g)}>{g || "Ungrouped"}</a>
      {/each}
    </div>
    <p class="lede">Click a scene or press its number to fade into it. Right-click a scene to set its intensity.</p>
    <div class="cues">
      {#each scenes as s, i (s.name)}
        <button class={["card", app.cued === s.name && "on"]} style="--tint: hsl({hue(s.name)} 55% 68%)" disabled={!s.tracks}
          onclick={() => cueScene(s.name)} oncontextmenu={e => { e.preventDefault(); sceneLevelMenu(anchor(e), s.name); }}>
          <span class="art"><Cover name={s.name} images={s.images} />{#if i < 9}<kbd>{i + 1}</kbd>{/if}</span>
          <span class="head"><span class="t">{s.name}</span><span class="n">{s.tracks}</span></span>
          <span class="s">{bandOfScene(s.name) === "all" ? s.description || plural(s.tracks, "track") : `${BAND_LABEL[bandOfScene(s.name)]} intensity`}</span>
        </button>
      {/each}
    </div>
  </div>
{/if}
