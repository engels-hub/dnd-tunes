<script lang="ts">
  import {overlay, type Overlay} from "../lib/ui.svelte";

  let {menu}: {menu: Extract<Overlay, {kind: "menu"}>} = $props();

  // Open below the anchor, or above it when there is no room.
  const place = (node: HTMLElement) => {
    const {left, top, bottom} = menu.at, h = node.offsetHeight;
    node.style.left = Math.min(left, innerWidth - 220) + "px";
    node.style.top = Math.max(8, bottom + 4 + h > innerHeight ? top - h - 4 : bottom + 4) + "px";
  };
</script>

<div class="menu" role="menu" {@attach place}>
  {#each menu.items as item}
    {#if item === "-"}<div class="sep"></div>
    {:else}<button role="menuitem" class={[item.danger && "danger"]} onclick={() => { overlay.current = null; item.run(); }}>{item.label}</button>{/if}
  {/each}
</div>
