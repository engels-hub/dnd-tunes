import {cueScene, shortcutsHelp, switcher} from "./actions";
import {nudgeTracks, removeFromScene, undoLast} from "./edits";
import * as player from "./player.svelte";
import {clearSelection, selectAll, selected} from "./selection.svelte";
import {app, go, groupOnPage, inGroup, sceneOnPage} from "./state.svelte";
import {busy, closeOverlay, overlay} from "./ui.svelte";

export function onKey(e: KeyboardEvent) {
  const mod = e.ctrlKey || e.metaKey, key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
  if (mod && key === "k") { e.preventDefault(); return switcher(); }
  if (key === "Escape" && overlay.current) return closeOverlay();
  const target = e.target as HTMLElement;
  const typing = target.closest?.<HTMLInputElement>("input, textarea, select");
  if (overlay.current || (typing && typing.type !== "range")) return;
  const hit = () => e.preventDefault();
  if (mod) {
    if (key === "a" && app.rows.length) { hit(); selectAll(); }
    else if (key === "z") { hit(); undoLast(); }
    return;
  }
  const scene = sceneOnPage(), group = groupOnPage();
  if (e.altKey) {
    if (scene && selected().length && (key === "ArrowUp" || key === "ArrowDown")) { hit(); nudgeTracks(scene, selected(), key === "ArrowUp" ? -1 : 1); }
    return;
  }
  if (key === " " && player.active() && !target.closest("button, a")) { hit(); player.toggle(); }
  else if ((key === "ArrowLeft" || key === "ArrowRight") && player.active() && !typing) {
    hit();
    const dir = key === "ArrowLeft" ? -1 : 1;
    e.shiftKey ? player.skip(dir) : player.seekBy(dir * 10000);
  }
  else if (key === "-" || key === "=" || key === "+") player.setVolume(player.player.volume + (key === "-" ? -0.05 : 0.05));
  else if (key === "r" && player.active()) player.cycleRepeat();
  else if (key === "[" || key === "]") busy(() => player.stepBand(scene ?? player.player.scene, key === "[" ? -1 : 1));
  else if (key === "/") { hit(); go("#/tracks"); setTimeout(() => document.querySelector<HTMLInputElement>("#q")?.focus(), 100); }
  else if (key === "?") shortcutsHelp();
  else if (key === "Escape") clearSelection();
  else if ((key === "Delete" || key === "Backspace") && scene && selected().length) { hit(); removeFromScene(scene, selected()); }
  else if (group && /^[1-9]$/.test(key)) {
    const s = inGroup(group)[+key - 1];
    if (s?.tracks) cueScene(s.name);
  }
}
