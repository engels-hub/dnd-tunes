// Changes to scenes that can be undone. Used by drag and drop, menus and shortcuts.
import {api} from "./api";
import {plural} from "./format";
import {app, groupNames, inGroup, refresh} from "./state.svelte";
import {busy, modal, toast} from "./ui.svelte";
import type {SceneDetail} from "./types";

let lastUndo: (() => Promise<unknown>) | null = null;
function done(message: string, undo: () => Promise<unknown>) {
  lastUndo = undo;
  toast(message, false, undoLast);
}
export function undoLast() {
  const u = lastUndo;
  if (!u) return toast("Nothing to undo");
  lastUndo = null;
  return busy(async () => { await u(); await refresh(); toast("Undone"); });
}

const liveNote = (name: string) => app.scenes.find(s => s.name === name)?.state === "live" ? ". Sync to update Spotify" : "";
export const trackUris = async (scene: string) => (await api<SceneDetail>("get_scene", {scene})).tracks.map(t => t.uri);

export const addToScene = (scene: string, uris: string[]) => busy(async () => {
  const have = new Set(await trackUris(scene)), fresh = uris.filter(u => !have.has(u));
  if (!fresh.length) return toast(`Already in "${scene}"`);
  await api("add_to_scene", {scene, uris: fresh});
  await refresh();
  done(`Added ${plural(fresh.length, "track")} to "${scene}"${liveNote(scene)}`, () => api("remove_from_scene", {scene, uris: fresh}));
});

export const removeFromScene = (scene: string, uris: string[]) => busy(async () => {
  const before = await trackUris(scene);
  await api("remove_from_scene", {scene, uris});
  await refresh();
  done(`Removed ${plural(uris.length, "track")}${liveNote(scene)}`, async () => {
    await api("add_to_scene", {scene, uris});
    await api("set_scene_order", {scene, uris: before});
  });
});

async function saveOrder(scene: string, before: string[], order: string[]) {
  if (order.join() === before.join()) return;
  await api("set_scene_order", {scene, uris: order});
  await refresh();
  done(`Reordered${liveNote(scene)}`, () => api("set_scene_order", {scene, uris: before}));
}

/** Move `uris` so they sit before (or after) `target` in the scene. */
export const moveTracks = (scene: string, uris: string[], target: string, after: boolean) => busy(async () => {
  if (uris.includes(target)) return;
  const before = await trackUris(scene), rest = before.filter(u => !uris.includes(u));
  rest.splice(rest.indexOf(target) + (after ? 1 : 0), 0, ...uris);
  await saveOrder(scene, before, rest);
});

/** Keyboard reordering: shift the chosen tracks one step up (-1) or down (+1). */
export const nudgeTracks = (scene: string, uris: string[], step: -1 | 1) => busy(async () => {
  const before = await trackUris(scene), order = [...before], picked = new Set(uris);
  const at = order.map((u, i) => picked.has(u) ? i : -1).filter(i => i >= 0);
  if (step > 0) at.reverse();
  for (const i of at) {
    const j = i + step;
    if (j >= 0 && j < order.length && !picked.has(order[j])) [order[i], order[j]] = [order[j], order[i]];
  }
  await saveOrder(scene, before, order);
});

const names = (group: string) => inGroup(group).map(s => s.name);

/** Put a scene in `group`; with `target`, right before or after that scene. */
export const placeScene = (name: string, group: string, target?: string, after = false) => busy(async () => {
  const from = app.scenes.find(s => s.name === name)?.group || "";
  if (name === target || (!target && from === group)) return;
  const fromOrder = names(from), toOrder = names(group).filter(n => n !== name);
  await api("set_group", {scenes: [name], group});
  if (target) toOrder.splice(toOrder.indexOf(target) + (after ? 1 : 0), 0, name);
  else toOrder.push(name);
  await api("set_group_order", {scenes: toOrder});
  await refresh();
  done(from === group ? "Reordered" : group ? `Moved to "${group}"` : "Ungrouped", async () => {
    await api("set_group", {scenes: [name], group: from});
    await api("set_group_order", {scenes: fromOrder});
  });
});

export async function placeInNewGroup(name: string) {
  const v = await modal({title: "New group", fields: [{name: "group", label: "Name", placeholder: "Session 5", options: groupNames()}], confirm: "Move"});
  if (v?.group.trim()) await placeScene(name, v.group.trim());
}
