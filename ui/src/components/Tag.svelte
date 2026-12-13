<script lang="ts">
  import type {Snippet} from "svelte";

  let {tag, suggested = false, children}: {tag: string; suggested?: boolean; children?: Snippet} = $props();
  let colon = $derived(tag.indexOf(":"));
</script>

<span class={["tag", suggested && "sugg"]} title={suggested ? "Suggested" : "Approved"}>{#if colon > 0}<span class="k">{tag.slice(0, colon + 1)}</span>{tag.slice(colon + 1)}{:else}{tag}{/if}{@render children?.()}</span>
