<script lang="ts">
  import Tag from "./Tag.svelte";

  let {tags, max = 99}: {tags: string; max?: number} = $props();
  // when cut short, intensity goes last: the filter and the energy meter already say it
  let all = $derived((tags || "").split(" ").filter(Boolean).sort((a, b) => max < 99 ? +a.startsWith("intensity:") - +b.startsWith("intensity:") : 0));
</script>

<div class="tags">
  {#each all.slice(0, max) as t}<Tag tag={t.replace(/\?$/, "")} suggested={t.endsWith("?")} />{/each}
  {#if all.length > max}<span class="more-tags" title={all.slice(max).join(", ")}>+{all.length - max}</span>{/if}
</div>
