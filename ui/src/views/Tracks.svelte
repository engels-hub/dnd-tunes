<script lang="ts">
  import {addTag} from "../lib/actions";
  import {api} from "../lib/api";
  import {addToScene} from "../lib/edits";
  import {plural} from "../lib/format";
  import {parseQuery} from "../lib/query";
  import {app, params, resource} from "../lib/state.svelte";
  import {anchor, menu} from "../lib/ui.svelte";
  import type {Track} from "../lib/types";
  import Icon from "../components/Icon.svelte";
  import TrackTable from "../components/TrackTable.svelte";

  let draft = $state(app.query);
  let cluster = $derived(params().get("cluster"));
  const res = resource(async (): Promise<{rows: Track[]; method?: string}> => {
    if (app.similar) {
      const r = await api("similar_tracks", {uris: [app.similar.uri], limit: 30});
      return {rows: r.tracks, method: r.method};
    }
    const q = parseQuery(app.query);
    if (cluster !== null) q.cluster = +cluster;
    return {rows: await api<Track[]>("find_tracks", {...q, include_pending: app.includePending, limit: 300})};
  });
  let rows = $derived(res.data?.rows ?? []);
  const HOW: Record<string, string> = {audio: "Nearest tracks by audio fingerprint.", features: "Nearest by energy, mood and tempo."};

  function search(e: SubmitEvent) {
    e.preventDefault();
    app.query = draft;
    app.similar = null;
  }
  const addAll = (e: MouseEvent) => menu(anchor(e), app.scenes.length
    ? app.scenes.map(s => ({label: s.name, run: () => addToScene(s.name, rows.map(t => t.uri))}))
    : [{label: "No scenes yet", run: () => {}}]);
</script>

<div class="page">
  <h1 class="page-title">Tracks</h1>
  <p class="lede">{plural(app.status.tracks, "track")} in your library.</p>
  <form class="search" onsubmit={search}><Icon name="search" large /><input id="q" bind:value={draft} placeholder="Search by tag, title or sound" autocomplete="off" aria-label="Search tracks"></form>
  <p class="hint">Try <code>setting:crypt</code> <code>-vocals:yes</code> <code>mood:eerie|mood:ominous</code> <code>energy&lt;0.4</code> <code>setting:*</code></p>
  {#if app.similar}
    <div class="toolbar"><button class="link" style="display:flex;gap:6px;align-items:center" onclick={() => app.similar = null}><Icon name="back" />Back to search</button></div>
    <h2 style="margin:0 0 4px;font-size:24px">Sounds like {app.similar.name}</h2>
    <p class="lede">{HOW[res.data?.method ?? ""] ?? "Tracks sharing the most approved tags."}</p>
  {:else}
    <div class="toolbar">
      <button class={["chip", app.includePending && "on"]} onclick={() => app.includePending = !app.includePending}>Include suggested tags</button>
      {#if cluster !== null}<a class="chip on" href="#/tracks" title="Clear cluster filter">Cluster {cluster} &times;</a>{/if}
      <span class="grow"></span><span style="color:var(--subdued)">{plural(rows.length, "result")}</span>
      {#if rows.length}
        <button class="btn btn-outline btn-sm" onclick={() => addTag(rows.map(t => t.uri))}>Tag all</button>
        <button class="btn btn-outline btn-sm" onclick={addAll}>Add all to scene</button>
      {/if}
    </div>
  {/if}
  {#if res.error}<div class="empty"><h3>Something went wrong</h3><p>{res.error}</p></div>
  {:else if rows.length}<TrackTable {rows} />
  {:else if res.data}<div class="empty"><h3>No tracks found</h3><p>{app.includePending ? "Try fewer filters." : "Only approved tags are searched. Include suggested tags to widen the search."}</p></div>{/if}
</div>
