<script lang="ts">
  import type {Snippet} from "svelte";
  import Icon from "./Icon.svelte";

  let {title, extra, children}: {title: string; extra?: Snippet; children: Snippet} = $props();
  let row: HTMLElement;
  let left = $state(false), right = $state(false);

  const measure = () => { left = row.scrollLeft > 4; right = row.scrollLeft + row.clientWidth < row.scrollWidth - 4; };
  const page = (dir: number) => row.scrollBy({left: dir * row.clientWidth * .8, behavior: "smooth"});
  function watch(node: HTMLElement) {
    row = node;
    const sizes = new ResizeObserver(measure), edits = new MutationObserver(measure);
    sizes.observe(node);
    edits.observe(node, {childList: true});
    return () => { sizes.disconnect(); edits.disconnect(); };
  }
</script>

<div class="shelf-head">
  <h2>{title}</h2>
  <span class="shelf-links">
    <button class="icon-btn" aria-label="Scroll {title} left" disabled={!left} onclick={() => page(-1)}><Icon name="back" /></button>
    <button class="icon-btn flip" aria-label="Scroll {title} right" disabled={!right} onclick={() => page(1)}><Icon name="back" /></button>
    {@render extra?.()}
  </span>
</div>
<div class="row-scroll" {@attach watch} onscroll={measure}>{@render children()}</div>
