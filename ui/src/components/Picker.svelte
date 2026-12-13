<script lang="ts">
  import {overlay, type Overlay, type PickerItem} from "../lib/ui.svelte";

  let {picker}: {picker: Extract<Overlay, {kind: "picker"}>} = $props();
  let query = $state("");
  let at = $state(0);
  let found = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    return picker.items.filter(i => words.every(w => `${i.label} ${i.hint ?? ""}`.toLowerCase().includes(w))).slice(0, 50);
  });

  function run(item: PickerItem | undefined, alt: boolean) {
    if (!item) return;
    overlay.current = null;
    ((alt && item.alt) || item.run)();
  }
  function keydown(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      at = (at + (e.key === "ArrowDown" ? 1 : -1) + found.length) % (found.length || 1);
    } else if (e.key === "Enter") { e.preventDefault(); run(found[at], e.shiftKey); }
  }
  const focus = (node: HTMLInputElement) => { node.focus(); };
  const keepInView = (on: boolean) => (node: HTMLElement) => { if (on) node.scrollIntoView({block: "nearest"}); };
</script>

<div class="picker" role="dialog" aria-modal="true">
  <input placeholder={picker.placeholder} aria-label={picker.placeholder} autocomplete="off" bind:value={query} oninput={() => at = 0} onkeydown={keydown} {@attach focus}>
  <div class="results" role="listbox">
    {#each found as item, n}
      <button role="option" aria-selected={n === at} class={[n === at && "on"]} onclick={e => run(item, e.shiftKey)} {@attach keepInView(n === at)}><span>{item.label}</span><small>{item.hint}</small></button>
    {:else}<p>Nothing matches.</p>{/each}
  </div>
</div>
