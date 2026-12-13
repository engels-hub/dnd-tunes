<script lang="ts">
  import {api} from "../lib/api";
  import {plural} from "../lib/format";
  import {app, refresh, resource} from "../lib/state.svelte";
  import {busy, modal, toast} from "../lib/ui.svelte";
  import type {Cluster} from "../lib/types";
  import BusyButton from "../components/BusyButton.svelte";
  import Tag from "../components/Tag.svelte";

  const res = resource(() => api<Cluster[]>("list_clusters", {sample: 6}));
  let k = $state(0);
  let ready = $derived((app.status.tracks_audio_analyzed || 0) + (app.status.tracks_with_features || 0) >= 4);

  async function regroup() {
    const r = await api("discover_clusters", k ? {k} : {});
    toast(`Grouped ${plural(r.tracks, "track")} into ${r.k} groups`);
    await refresh();
  }
  async function name(c: Cluster) {
    const v = await modal({title: "Name this group", text: "The tags you add are suggested for every track in the group. You can review them afterwards.",
      fields: [{name: "label", label: "Name", value: c.label, placeholder: "Battle music"}, {name: "tags", label: "Tags", placeholder: "use:combat mood:heroic"}], confirm: "Save"});
    if (v) await busy(async () => {
      const r = await api("label_cluster", {cluster: c.cluster, label: v.label, tags: v.tags.split(/[\s,]+/).filter(Boolean)});
      toast(r.tags_proposed ? `Saved. ${plural(r.tags_proposed, "suggestion")} added to Review` : "Saved");
      await refresh();
    });
  }
  const song = (s: string) => { const [title, ...artist] = s.split(" — "); return {title, artist: artist.join(" — ")}; };
</script>

{#if res.error}<div class="empty"><h3>Something went wrong</h3><p>{res.error}</p></div>
{:else if res.data}
  {@const cl = res.data}
  <div class="page">
    <h1 class="page-title">Clusters</h1>
    <p class="lede">Your library grouped by how it sounds{cl.length ? `, using ${cl[0].space === "audio" ? "audio fingerprints" : "energy, mood and tempo"}` : ""}. Name a group and its tags are suggested for every track in it.</p>
    <div class="toolbar">
      <BusyButton class="btn btn-white btn-sm" disabled={!ready} onclick={regroup}>{cl.length ? "Regroup" : "Group my library"}</BusyButton>
      <select bind:value={k} aria-label="Number of groups" style="background:var(--elevated);border:0;border-radius:4px;padding:6px 8px">
        <option value={0}>Automatic</option>{#each [3, 4, 5, 6, 8, 10, 12, 16] as n}<option value={n}>{n} groups</option>{/each}
      </select>
      {#if cl.length}<span style="color:var(--dim);font-size:13px">Regrouping clears group names. Approved tags stay.</span>{/if}
    </div>
    {#if !cl.length}
      <div class="empty"><h3>{ready ? "No groups yet" : "Not enough sound data yet"}</h3><p>{ready ? "Group your library to see which tracks sound alike." : "Fetch audio features or run the listener in Sources first."}</p>
        {#if !ready}<a class="btn btn-white" href="#/sources">Open Sources</a>{/if}</div>
    {:else}
      {#each cl as c (c.cluster)}
        <section class="cluster">
          <div class="cover" style="background:hsl({(c.cluster * 67) % 360} 22% 26%)">{c.cluster + 1}</div>
          <div style="min-width:0">
            <h3 class={[!c.label && "unnamed"]}>{c.label || "Unnamed group"}</h3>
            <div class="meta">{plural(c.size, "track")}{c.avg_features ? ` · ${c.avg_features}` : ""}</div>
            <div class="tags">{#each c.top_tags.slice(0, 8) as t}<Tag tag={t.split(" ")[0]}><span class="src">{t.split(" ")[1]}</span></Tag>{/each}</div>
            <ol>{#each c.closest_to_center as s}<li><span>{song(s).title}</span> · {song(s).artist}</li>{/each}</ol>
            <div style="display:flex;gap:8px">
              <button class="btn btn-outline btn-sm" onclick={() => name(c)}>{c.label ? "Rename & tag" : "Name & tag"}</button>
              <a class="btn btn-sm link" href="#/tracks?cluster={c.cluster}">See all {c.size}</a>
            </div>
          </div>
        </section>
      {/each}
    {/if}
  </div>
{/if}
