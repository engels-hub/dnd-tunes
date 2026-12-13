<script lang="ts">
  import type {Snippet} from "svelte";
  import {busy} from "../lib/ui.svelte";

  let {onclick, disabled = false, class: cls = "", children}: {onclick: () => Promise<unknown>; disabled?: boolean; class?: string; children: Snippet} = $props();
  let working = $state(false);
  async function run() {
    working = true;
    await busy(onclick);
    working = false;
  }
</script>

<button class={cls} disabled={disabled || working} onclick={run}>{#if working}<span class="spin"></span>{/if}{@render children()}</button>
