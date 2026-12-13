<script lang="ts">
  import {api} from "../lib/api";
  import {plural} from "../lib/format";
  import {app, refresh, resource} from "../lib/state.svelte";
  import {busy, modal, toast} from "../lib/ui.svelte";
  import type {PendingTags} from "../lib/types";
  import BusyButton from "../components/BusyButton.svelte";
  import Icon from "../components/Icon.svelte";
  import Tag from "../components/Tag.svelte";
  import Tags from "../components/Tags.svelte";

  const LABEL: Record<string, string> = {claude: "Claude", features: "Audio features", audio: "Listening", cluster: "Clusters"};
  const res = resource(() => api<PendingTags>("pending_tags", {limit: 500, source: app.reviewSrc || undefined}));
  let counts = $derived.by(() => {
    const out: Record<string, number> = {};
    for (const t of res.data?.by_tag ?? []) out[t.source] = (out[t.source] || 0) + t.count;
    return out;
  });
  let total = $derived(Object.values(counts).reduce((a, b) => a + b, 0));
  let byTag = $derived(res.data?.by_tag.filter(t => !app.reviewSrc || t.source === app.reviewSrc) ?? []);

  const review = (tool: "approve_tags" | "reject_tags", args: object, message?: (r: any) => string) => busy(async () => {
    const r = await api(tool, args);
    if (message) toast(message(r));
    await refresh();
  });
  async function rejectAll() {
    const text = app.reviewSrc ? "Every suggestion from this source will be discarded." : "Every pending suggestion will be discarded.";
    if (await modal({title: "Reject all suggestions?", text, confirm: "Reject all"}))
      await review("reject_tags", {source: app.reviewSrc || undefined}, r => `Rejected ${plural(r.rejected, "tag")}`);
  }
</script>

{#if res.error}<div class="empty"><h3>Something went wrong</h3><p>{res.error}</p></div>
{:else if res.data}
  <div class="page">
    <h1 class="page-title">Review tags</h1>
    <p class="lede">Suggestions from Claude and the analyzers. Approved tags are what Claude searches by when it builds scenes.</p>
    <div class="toolbar">
      <button class={["chip", !app.reviewSrc && "on"]} onclick={() => app.reviewSrc = ""}>All {total}</button>
      {#each Object.keys(LABEL).filter(k => counts[k]) as k}<button class={["chip", app.reviewSrc === k && "on"]} onclick={() => app.reviewSrc = k}>{LABEL[k]} {counts[k]}</button>{/each}
      <span class="grow"></span>
      {#if res.data.tracks.length}
        <button class="btn btn-outline btn-sm" onclick={rejectAll}>Reject all</button>
        <BusyButton class="btn btn-white btn-sm" onclick={async () => { await review("approve_tags", {source: app.reviewSrc || undefined}, r => `Approved ${plural(r.approved, "tag")}`); }}>Approve all</BusyButton>
      {/if}
    </div>
    {#if !res.data.tracks.length}
      <div class="empty"><h3>You're all caught up</h3><p>New suggestions show up here after Claude tags tracks or the analyzers run.</p></div>
    {:else}
      <section class="shelf"><div class="shelf-head"><h2>By tag</h2></div>
        <table class="tl"><thead><tr><th>Tag</th><th style="width:160px">Suggested by</th><th style="width:100px">Tracks</th><th style="width:200px"></th></tr></thead>
          <tbody><tr class="spacer"><td colspan="4"></td></tr>
            {#each byTag.slice(0, 12) as t}
              <tr class="row"><td><Tag tag={t.tag} suggested /></td><td style="color:var(--subdued)">{LABEL[t.source] || t.source}</td><td style="color:var(--subdued)">{t.count}</td>
                <td style="text-align:right"><span class="hover">
                  <button class="link" onclick={() => review("reject_tags", {tags: [t.tag], source: t.source}, r => `Rejected ${t.tag} on ${plural(r.rejected, "track")}`)}>Reject</button>&nbsp;&nbsp;&nbsp;
                  <button class="link" style="color:var(--text)" onclick={() => review("approve_tags", {tags: [t.tag], source: t.source}, r => `Approved ${t.tag} on ${plural(r.approved, "track")}`)}>Approve</button>
                </span></td></tr>
            {/each}
          </tbody></table>
        {#if byTag.length > 12}<p class="hint">and {byTag.length - 12} more tags</p>{/if}
      </section>
      <section class="shelf"><div class="shelf-head"><h2>By track</h2></div>
        <table class="tl"><thead><tr><th class="num">#</th><th style="width:28%">Title</th><th>Suggested</th><th class="hide-sm" style="width:26%">Approved</th><th class="act"></th></tr></thead>
          <tbody><tr class="spacer"><td colspan="5"></td></tr>
            {#each res.data.tracks as t, i (t.uri)}
              <tr class="row"><td class="num">{i + 1}</td>
                <td class="title-cell"><div class="n">{t.name}</div><div class="a">{t.artist}</div></td>
                <td><div class="tags">{#each t.pending as p}<Tag tag={p.tag} suggested>
                  <span class="src">{LABEL[p.source] || p.source}</span>
                  <button class="tb" title="Approve" aria-label="Approve {p.tag}" onclick={() => review("approve_tags", {tags: [p.tag], uris: [t.uri]})}><Icon name="check" /></button>
                  <button class="tb" title="Reject" aria-label="Reject {p.tag}" onclick={() => review("reject_tags", {tags: [p.tag], uris: [t.uri]})}><Icon name="x" /></button>
                </Tag>{/each}</div></td>
                <td class="hide-sm"><Tags tags={t.approved} /></td>
                <td class="act"><span class="hover"><button class="link" onclick={() => review("approve_tags", {uris: [t.uri]})}>Approve</button></span></td></tr>
            {/each}
          </tbody></table>
      </section>
    {/if}
  </div>
{/if}
