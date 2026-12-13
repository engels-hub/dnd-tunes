<script lang="ts">
  import {fmtDur, sceneHash} from "../lib/format";
  import {cycleRepeat, player, position, REPEAT, seek, setVolume, skip, toggle} from "../lib/player.svelte";
  import Icon from "./Icon.svelte";
  import Intensity from "./Intensity.svelte";

  const LABEL = {off: "Repeat off", context: "Repeat scene", track: "Repeat track"};
  let at = $state(0);
  let dragging = $state<number | null>(null);
  let mode = $derived(REPEAT[player.repeat] ?? "off");

  $effect(() => { document.body.classList.toggle("has-player", !!player.track); });
  $effect(() => {
    // re-read on play, pause and track change, then tick while playing
    void [player.paused, player.track, player.duration];
    at = position();
    const timer = setInterval(() => { at = position(); }, 500);
    return () => clearInterval(timer);
  });
</script>

{#if player.track}
  <footer id="player" aria-label="Player">
    <div class="buttons">
      <button class="play-btn" aria-label={player.paused ? "Play" : "Pause"} onclick={toggle}><Icon name={player.paused ? "play" : "pause"} /></button>
      <button class="icon-btn" title="Previous" aria-label="Previous" onclick={() => skip(-1)}><Icon name="prev" /></button>
      <button class="icon-btn" title="Next" aria-label="Next" onclick={() => skip(1)}><Icon name="next" /></button>
      <button class={["icon-btn", "repeat", mode !== "off" && "on"]} data-mode={mode} title={LABEL[mode]} aria-label={LABEL[mode]} onclick={cycleRepeat}><Icon name="repeat" /></button>
    </div>
    <div class="seek">
      <span class="pos">{fmtDur(dragging ?? at)}</span>
      <input type="range" class="pos-range" min="0" max={player.duration} value={dragging ?? at} aria-label="Seek"
        oninput={e => dragging = +e.currentTarget.value}
        onchange={async e => { await seek(+e.currentTarget.value); at = position(); dragging = null; }}>
      <span class="len">{fmtDur(player.duration)}</span>
    </div>
    <label class="vol"><Icon name="volume" /><input type="range" class="vol-range" min="0" max="1" step="0.01" value={player.volume} aria-label="Volume" oninput={e => setVolume(+e.currentTarget.value)}></label>
    <div class="now">
      {#if player.track.image}<img class="thumb" src={player.track.image} alt="">{:else}<span class="thumb"><Icon name="note" /></span>{/if}
      <div style="min-width:0"><div class="n">{player.track.name}</div><div class="a">{player.track.artists}</div>
        {#if player.scene}<a class="a from" href={sceneHash(player.scene)}>{player.scene}</a>{/if}</div>
    </div>
    <Intensity scene={player.scene} tracks={player.list} button />
  </footer>
{/if}
