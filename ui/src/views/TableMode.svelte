<script lang="ts">
  import {cueScene} from "../lib/actions";
  import {coverBg, plural} from "../lib/format";
  import {app, inGroup} from "../lib/state.svelte";

  let {group}: {group: string} = $props();
  let scenes = $derived(inGroup(group));
</script>

{#if !scenes.length}
  <div class="empty"><h3>No such group</h3><a class="btn btn-white" href="#/">Go home</a></div>
{:else}
  <div class="page">
    <h1 class="page-title">{group}</h1>
    <p class="lede">Click a scene or press its number. The music fades across and loops until you pick another.</p>
    <div class="cues">
      {#each scenes as s, i (s.name)}
        <button class={["cue", app.cued === s.name && "on"]} style={coverBg(s.name)} disabled={!s.tracks} onclick={() => cueScene(s.name)}>
          {#if i < 9}<kbd>{i + 1}</kbd>{/if}<b>{s.name}</b><span>{plural(s.tracks, "track")}{s.description ? ` · ${s.description}` : ""}</span>
        </button>
      {/each}
    </div>
  </div>
{/if}
