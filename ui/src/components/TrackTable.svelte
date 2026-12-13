<script lang="ts">
  import {findSimilar, playFrom, trackMenu} from "../lib/actions";
  import {draggable, droppable, lowerHalf} from "../lib/dnd";
  import {moveTracks, removeFromScene} from "../lib/edits";
  import {fits} from "../lib/intensity";
  import {fmtDur, plural} from "../lib/format";
  import {player, bandOfScene} from "../lib/player.svelte";
  import {chosen, select, selected, selectOnly} from "../lib/selection.svelte";
  import {app, sceneOnPage} from "../lib/state.svelte";
  import {anchor} from "../lib/ui.svelte";
  import type {Track} from "../lib/types";
  import Icon from "./Icon.svelte";
  import Tags from "./Tags.svelte";

  let {rows, scene = false}: {rows: Track[]; scene?: boolean} = $props();

  // Selection, shortcuts and "play" work on whatever list is open.
  $effect(() => {
    app.rows = rows;
    return () => { app.rows = []; };
  });

  const energy = (f: string | null) => { const m = /energy ([\d.]+)/.exec(f || ""); return m ? Math.round(+m[1] * 100) : null; };
  const onControl = (e: Event) => !!(e.target as Element).closest("button, a");

  const drag = (t: Track) => draggable(() => {
    if (!chosen.has(t.uri)) selectOnly(t.uri);
    const uris = selected();
    return {data: {type: "tracks", uris}, label: uris.length === 1 ? t.name : plural(uris.length, "track")};
  });
  const drop = (t: Track) => droppable((d, e, node) => {
    const name = sceneOnPage();
    if (d.type !== "tracks" || !name) return null;
    if (d.uris.includes(t.uri)) return false;
    const after = lowerHalf(node, e);
    return {mark: after ? "drop-after" : "drop-before", run: () => moveTracks(name, d.uris, t.uri, after)};
  });

  function contextmenu(t: Track, e: MouseEvent) {
    e.preventDefault();
    if (!chosen.has(t.uri)) selectOnly(t.uri);
    trackMenu(anchor(e), selected());
  }
</script>

<table class="tl">
  <thead><tr><th class="num">#</th><th>Title</th><th class="hide-sm" style="width:30%">Tags</th><th class="hide-sm energy">Energy</th><th class="dur"><Icon name="clock" /></th><th class="act"></th></tr></thead>
  <tbody>
    {#each rows as t, i (t.uri)}
      <tr class={["row", chosen.has(t.uri) && "selected", player.uris.includes(t.uri) && "playing", scene && !fits(t, bandOfScene(sceneOnPage()!)) && "muted"]} data-uri={t.uri}
        {@attach drag(t)} {@attach drop(t)}
        onclick={e => { if (!onControl(e)) select(t.uri, e); }}
        ondblclick={e => { if (!onControl(e)) playFrom(i); }}
        onmousedown={e => { if (e.shiftKey) e.preventDefault(); }}
        oncontextmenu={e => contextmenu(t, e)}>
        <td class="num"><button class="row-btn row-play" title="Play" aria-label="Play {t.name}" onclick={() => playFrom(i)}><Icon name="play" /></button><span>{i + 1}</span></td>
        <td class="title-cell"><div class="tc">
          {#if t.image}<img class="thumb" src={t.image} alt="" loading="lazy" referrerpolicy="no-referrer" draggable="false">{:else}<span class="thumb"><Icon name="note" /></span>{/if}
          <div style="min-width:0"><div class="n">{t.name}{#if t.user_edited}<span class="edited" title="Stats edited by you"><Icon name="edit" /></span>{/if}</div><div class="a">{t.artist}</div></div></div></td>
        <td class="hide-sm"><Tags tags={t.tags} max={2} /></td>
        <td class="hide-sm energy">{#if energy(t.features) === null}<span style="color:var(--dim)">–</span>{:else}<div class="meter" title={t.features}><i style="width:{energy(t.features)}%"></i></div>{/if}</td>
        <td class="dur">{t.duration_ms ? fmtDur(t.duration_ms) : ""}</td>
        <td class="act"><span class="hover">
          <button class="row-btn" title="Find tracks that sound like this" aria-label="Similar tracks" onclick={() => findSimilar(t.uri, t.name)}><Icon name="similar" /></button>
          {#if scene}<button class="row-btn" title="Remove from scene" aria-label="Remove from scene" onclick={() => removeFromScene(sceneOnPage()!, [t.uri])}><Icon name="minus" /></button>
          <button class="row-btn" title="More" aria-label="More options" onclick={e => trackMenu(anchor(e), [t.uri])}><Icon name="more" /></button>
          {:else}<button class="row-btn" title="More" aria-label="More options" onclick={e => trackMenu(anchor(e), [t.uri])}><Icon name="more" /></button>{/if}
        </span></td>
      </tr>
    {/each}
  </tbody>
</table>
