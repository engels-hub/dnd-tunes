<script lang="ts">
  import {shortcutsHelp, switcher} from "../lib/actions";
  import {app} from "../lib/state.svelte";
  import Icon, {type IconName} from "./Icon.svelte";

  const TABS: [string, string, IconName][] = [["#/", "Home", "home"], ["#/table", "Table mode", "table"], ["#/tracks", "Tracks", "search"]];
  const on = (href: string) => href === "#/" ? app.hash === href : app.hash.startsWith(href) || (href === "#/table" && app.hash.startsWith("#/group/"));
</script>

<nav class="topbar">
  {#each TABS as [href, label, icon]}
    <a {href} class={[on(href) && "on"]}><Icon name={icon} large />{label}</a>
  {/each}
  <span class="grow"></span>
  <button class="icon-btn" title="Jump to (Ctrl K)" aria-label="Jump to a scene" onclick={switcher}><Icon name="similar" /></button>
  <button class="icon-btn" title="Keyboard shortcuts (?)" aria-label="Keyboard shortcuts" onclick={shortcutsHelp}>?</button>
</nav>
