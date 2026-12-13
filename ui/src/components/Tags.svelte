<script lang="ts">
  import Tag from "./Tag.svelte";

  let {tags}: {tags: string} = $props();
</script>

<div class="tags">
  {#each (tags || "").split(" ").filter(Boolean) as t}<Tag tag={t.replace(/\?$/, "")} suggested={t.endsWith("?")} />{/each}
</div>
