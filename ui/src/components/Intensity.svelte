<script lang="ts">
  import {intensityItems} from "../lib/actions";
  import {bandOf, BAND_LABEL, BANDS} from "../lib/intensity";
  import {bandOfScene, setBand} from "../lib/player.svelte";
  import type {Track} from "../lib/types";
  import {anchor, busy, menu} from "../lib/ui.svelte";
  import Icon from "./Icon.svelte";

  /** One scene's filter. `button` is a single pill that opens a menu; otherwise a row of pills. */
  let {scene, tracks, button = false}: {scene: string; tracks: Track[]; button?: boolean} = $props();
  let on = $derived(bandOfScene(scene));
  const count = (band: string) => tracks.filter(t => band === "all" || bandOf(t) === band).length;
</script>

{#if button}
  <button class={["pill", on !== "all" && "on"]} title="Intensity ([ and ] step through)" aria-haspopup="menu"
    onclick={e => menu(anchor(e), intensityItems(scene, tracks))}><Icon name="level" />{on === "all" ? "Intensity" : BAND_LABEL[on]}</button>
{:else}
  <div class="pills" role="group" aria-label="Intensity">
    {#each BANDS as band}
      <button class={["pill", on === band && "on"]} aria-pressed={on === band} title="{count(band)} tracks ([ and ] step through)"
        disabled={on !== band && !count(band)} onclick={() => busy(() => setBand(scene, band))}>{BAND_LABEL[band]}</button>
    {/each}
  </div>
{/if}
