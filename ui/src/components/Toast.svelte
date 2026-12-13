<script lang="ts">
  import {note} from "../lib/ui.svelte";
</script>

{#if note.msg}
  <div id="toast" class={[note.error && "err"]} role="status">
    {note.msg}
    {#if note.undo}<button onclick={() => { note.msg = ""; note.undo?.(); }}>Undo</button>{/if}
  </div>
{/if}
