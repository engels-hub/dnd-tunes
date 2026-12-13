<script lang="ts">
  /** A slider and a number box for one value. null means "automatic": the slider then rests, dimmed, on the looked-up number. */
  let {label, value = $bindable(), auto, min = 0, max = 100}:
    {label: string; value: number | null; auto: number | null; min?: number; max?: number} = $props();
</script>

<div class="number-slider">
  <b>{label}</b>
  <input type="range" class={[value === null && "auto"]} {min} {max} value={value ?? auto ?? Math.round((min + max) / 2)}
    aria-label={label} oninput={e => value = +e.currentTarget.value}>
  <input type="number" min="0" aria-label="{label}, number" bind:value placeholder={auto === null ? "unknown" : `auto ${auto}`}>
  <button type="button" class="link" disabled={value === null} onclick={() => value = null}>Auto</button>
</div>
