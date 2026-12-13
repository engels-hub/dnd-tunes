<script lang="ts">
  import {api} from "../lib/api";
  import {play, player, toggle, updateTrack} from "../lib/player.svelte";
  import {refresh, resource} from "../lib/state.svelte";
  import type {Numbers, Stats, Track} from "../lib/types";
  import {busy, toast} from "../lib/ui.svelte";
  import BusyButton from "../components/BusyButton.svelte";
  import Icon from "../components/Icon.svelte";
  import NumberSlider from "../components/NumberSlider.svelte";
  import Seek from "../components/Seek.svelte";
  import Tag from "../components/Tag.svelte";

  let {uri}: {uri: string} = $props();
  const stats = resource(() => api<Stats>("get_stats", {uris: [uri]}));
  const vocabulary = resource(() => api<{tag: string}[]>("tag_vocabulary"));

  let intensity = $state(0); // 0 = not set
  let tags = $state<string[]>([]);
  let energy = $state<number | null>(null), valence = $state<number | null>(null), tempo = $state<number | null>(null);
  let adding = $state("");
  /** This track is the one in the player, so the controls here act on it. */
  let loaded = $derived(player.uris.includes(uri));
  const listen = (track: Track) => loaded ? toggle() : busy(() => play([track], 0));

  const percent = (v: number | null) => v === null ? null : Math.round(v * 100);
  // fill the form from the library whenever it loads
  $effect(() => {
    const s = stats.data;
    if (!s) return;
    const approved = (s.track.tags || "").split(" ").filter(t => t && !t.endsWith("?"));
    intensity = +(approved.find(t => t.startsWith("intensity:"))?.slice(10) ?? 0);
    tags = approved.filter(t => !t.startsWith("intensity:"));
    energy = percent(s.mine.energy);
    valence = percent(s.mine.valence);
    tempo = s.mine.tempo === null ? null : Math.round(s.mine.tempo);
  });

  const auto = (n: Numbers, k: keyof Numbers) => n[k] === null ? null : Math.round(n[k] * (k === "tempo" ? 1 : 100));

  function addTag(e: Event) {
    e.preventDefault();
    const t = adding.trim().toLowerCase().replace(/\s+/g, "-");
    if (t.startsWith("intensity:")) intensity = +t.slice(10) || intensity;
    else if (t && !tags.includes(t)) tags = [...tags, t];
    adding = "";
  }

  async function reload() {
    const [track] = await api<Track[]>("describe_tracks", {uris: [uri]});
    if (player.list.some(t => t.uri === uri)) updateTrack(track);
    await refresh();
  }
  const fraction = (v: number | null) => v === null ? null : Math.max(0, Math.min(100, v)) / 100;
  const save = () => busy(async () => {
    await api("set_stats", {uris: [uri], tags: intensity ? [...tags, `intensity:${intensity}`] : tags,
      energy: fraction(energy), valence: fraction(valence), tempo: tempo === null ? null : Math.max(0, tempo)});
    await reload();
    toast("Saved");
    history.back();
  });
  const unlock = () => busy(async () => {
    await api("unlock_stats", {uris: [uri]});
    await reload();
    toast("Unlocked. Analysis and Claude can suggest changes again.");
  });
</script>

{#if stats.error}
  <div class="empty"><h3>Track not found</h3><p>{stats.error}</p><a class="btn btn-white" href="#/">Go home</a></div>
{:else if stats.data}
  {@const s = stats.data}
  <div class="page stats">
    <div class="stats-head">
      {#if s.track.image}<img class="thumb" src={s.track.image} alt="" referrerpolicy="no-referrer">{:else}<span class="thumb"><Icon name="note" /></span>{/if}
      <div><h1>{s.track.name}</h1><div class="lede" style="margin:0">{s.track.artist}</div>
        {#if s.track.user_edited}<div class="help">Edited by you. Analysis and Claude leave this track alone.</div>{/if}</div>
    </div>

    <div class="preview">
      <button type="button" class="play-btn" aria-label={loaded && !player.paused ? "Pause" : "Play this track"} onclick={() => listen(s.track)}><Icon name={loaded && !player.paused ? "pause" : "play"} /></button>
      {#if loaded}<Seek />{:else}<span class="help">Play it while you decide. This replaces what is playing now.</span>{/if}
    </div>

    <fieldset>
      <legend>Intensity</legend>
      <div class="pills">
        {#each [[0, "Auto"], [1, "1"], [2, "2 · low"], [3, "3 · medium"], [4, "4 · high"], [5, "5"]] as const as [value, label]}
          <button type="button" class={["pill", intensity === value && "on"]} aria-pressed={intensity === value} onclick={() => intensity = value}>{label}</button>
        {/each}
      </div>
      <p class="help">1–2 is low, 3 medium, 4–5 high. Auto goes by the energy value.</p>
    </fieldset>

    <div class="numbers">
      <NumberSlider label="Energy" bind:value={energy} auto={auto(s.auto, "energy")} />
      <NumberSlider label="Mood, dark to bright" bind:value={valence} auto={auto(s.auto, "valence")} />
      <NumberSlider label="Tempo (bpm)" bind:value={tempo} auto={auto(s.auto, "tempo")} min={40} max={220} />
    </div>

    <fieldset>
      <legend>Tags</legend>
      {#each tags as t (t)}
        <Tag tag={t}><button type="button" class="tb" title="Remove" aria-label="Remove {t}" onclick={() => tags = tags.filter(x => x !== t)}><Icon name="x" /></button></Tag>
      {/each}
      <form onsubmit={addTag}>
        <input type="text" bind:value={adding} list="vocabulary" placeholder="mood:tense, then Enter" aria-label="Add a tag">
        <datalist id="vocabulary">{#each vocabulary.data ?? [] as v (v.tag)}<option value={v.tag}></option>{/each}</datalist>
      </form>
    </fieldset>

    <div class="foot">
      <BusyButton class="btn btn-white" onclick={async () => { await save(); }}>Save</BusyButton>
      <button class="btn btn-outline" onclick={() => history.back()}>Cancel</button>
      {#if s.track.user_edited}<button class="link" onclick={unlock}>Unlock and use automatic numbers</button>{/if}
    </div>
    <p class="help">Saving replaces this track's tags with the ones above, in every scene. Suggestions waiting for review are dropped.</p>
  </div>
{/if}
