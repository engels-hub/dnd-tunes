<script lang="ts">
  import {onMount} from "svelte";
  import Overlay from "./components/Overlay.svelte";
  import PlayerBar from "./components/PlayerBar.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import Toast from "./components/Toast.svelte";
  import TopBar from "./components/TopBar.svelte";
  import {onKey} from "./lib/keys";
  import {clearSelection} from "./lib/selection.svelte";
  import {app, groupOnPage, path, refresh, sceneOnPage, statsOnPage} from "./lib/state.svelte";
  import {busy, closeOverlay} from "./lib/ui.svelte";
  import Clusters from "./views/Clusters.svelte";
  import Home from "./views/Home.svelte";
  import Review from "./views/Review.svelte";
  import Scene from "./views/Scene.svelte";
  import Sources from "./views/Sources.svelte";
  import Stats from "./views/Stats.svelte";
  import TableMode from "./views/TableMode.svelte";
  import Tracks from "./views/Tracks.svelte";

  let main: HTMLElement;
  onMount(() => { busy(refresh); });

  function onHash() {
    app.hash = location.hash || "#/";
    clearSelection();
    closeOverlay();
    if (!app.hash.startsWith("#/tracks")) app.similar = null;
    main.scrollTop = 0;
  }
</script>

<svelte:window onhashchange={onHash} onkeydown={onKey} />

<div class="app">
  <aside class="side"><Sidebar /></aside>
  <TopBar />
  <main class="panel content" id="main" bind:this={main}>
    {#if app.loaded}
      {#key path()}
        {#if sceneOnPage() !== null}<Scene name={sceneOnPage()!} />
        {:else if statsOnPage() !== null}<Stats uri={statsOnPage()!} />
        {:else if groupOnPage() !== null}<TableMode group={groupOnPage()!} />
        {:else if path() === "/review"}<Review />
        {:else if path() === "/tracks"}<Tracks />
        {:else if path() === "/clusters"}<Clusters />
        {:else if path() === "/sources"}<Sources />
        {:else}<Home />{/if}
      {/key}
    {/if}
  </main>
</div>
<PlayerBar />
<Toast />
<Overlay />
