<script lang="ts">
  import {coverBg} from "../lib/format";
  import Icon from "./Icon.svelte";

  let {name, images = []}: {name: string; images?: string[]} = $props();
  let shown = $derived(images.length >= 4 ? images.slice(0, 4) : images.slice(0, 1));
</script>

<div class={["cover", shown.length === 4 && "mosaic"]} style={shown.length ? undefined : coverBg(name)}>
  {#each shown as src}<img {src} alt="" loading="lazy" referrerpolicy="no-referrer" draggable="false">{:else}<Icon name="note" />{/each}
</div>
