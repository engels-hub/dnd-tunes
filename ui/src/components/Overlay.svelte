<script lang="ts">
  import {closeOverlay, overlay} from "../lib/ui.svelte";
  import Menu from "./Menu.svelte";
  import Modal from "./Modal.svelte";
  import Picker from "./Picker.svelte";

  let open = $derived(overlay.current);
  const outside = (e: MouseEvent) => { if (e.target === e.currentTarget) closeOverlay(); };
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (Escape is handled globally) -->
  <div class={["scrim", open.kind === "picker" && "top"]} style={open.kind === "menu" ? "background:none" : undefined} onclick={outside}>
    {#key open}
      {#if open.kind === "modal"}<Modal modal={open} />
      {:else if open.kind === "menu"}<Menu menu={open} />
      {:else}<Picker picker={open} />{/if}
    {/key}
  </div>
{/if}
