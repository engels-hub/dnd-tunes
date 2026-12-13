<script lang="ts">
  import {fmtDur} from "../lib/format";
  import {player, position, seek} from "../lib/player.svelte";

  let at = $state(0);
  let dragging = $state<number | null>(null);

  $effect(() => {
    // re-read on play, pause and track change, then tick while playing
    void [player.paused, player.track, player.duration];
    at = position();
    const timer = setInterval(() => { at = position(); }, 500);
    return () => clearInterval(timer);
  });
</script>

<div class="seek">
  <span class="pos">{fmtDur(dragging ?? at)}</span>
  <input type="range" class="pos-range" min="0" max={player.duration} value={dragging ?? at} aria-label="Seek"
    oninput={e => dragging = +e.currentTarget.value}
    onchange={async e => { await seek(+e.currentTarget.value); at = position(); dragging = null; }}>
  <span class="len">{fmtDur(player.duration)}</span>
</div>
