// Commands shared by buttons, menus, shortcuts and the quick switcher.
import {api} from "./api";
import {groupHash, plural, sceneHash} from "./format";
import {addToScene, placeScene, removeFromScene} from "./edits";
import {bandOf, BAND_LABEL, BANDS} from "./intensity";
import {bandOfScene, cue, play, setBand} from "./player.svelte";
import type {SceneDetail, Track} from "./types";
import {app, go, groupNames, inGroup, refresh, sceneOnPage} from "./state.svelte";
import {busy, menu, modal, picker, toast, type MenuItem, type Point} from "./ui.svelte";

export const playFrom = (index?: number) => busy(() => play(app.rows, index, sceneOnPage() ?? ""));

export const cueScene = (name: string) => busy(async () => {
  // Light the tile up straight away: a cross-fade takes a few seconds.
  const before = app.cued;
  app.cued = name;
  try { await cue(name, async () => (await api<SceneDetail>("get_scene", {scene: name})).tracks); }
  catch (e) { if (app.cued === name) app.cued = before; throw e; }
});

export const intensityItems = (scene: string, tracks: Track[]): MenuItem[] => BANDS.map(band => {
  const n = tracks.filter(t => band === "all" || bandOf(t) === band).length;
  return {label: `${bandOfScene(scene) === band ? "✓ " : ""}${BAND_LABEL[band]} (${n})`, run: () => busy(() => setBand(scene, band))};
});
export const sceneLevelMenu = (at: Point, scene: string) => busy(async () => {
  menu(at, intensityItems(scene, (await api<SceneDetail>("get_scene", {scene})).tracks));
});

export const editStats = (uri: string) => go("#/stats/" + encodeURIComponent(uri));

export function findSimilar(uri: string, name: string) {
  app.similar = {uri, name};
  if (!app.hash.startsWith("#/tracks")) go("#/tracks");
}

export async function addTag(uris: string[]) {
  const v = await modal({title: uris.length === 1 ? "Add tag" : `Tag ${plural(uris.length, "track")}`, fields: [{name: "tag", label: "Tag", placeholder: "setting:crypt"}], confirm: "Add"});
  if (v?.tag.trim()) await busy(async () => {
    const r = await api("user_tag", {uris, tags: [v.tag]});
    toast(`Tagged ${plural(r.tagged, "track")}`);
    await refresh();
  });
}

export function addToScenePicker(uris: string[]) {
  picker(`Add ${plural(uris.length, "track")} to…`, app.scenes.map(s => ({label: s.name, hint: s.group, run: () => addToScene(s.name, uris)})));
}

export function trackMenu(at: Point, uris: string[]) {
  const scene = sceneOnPage(), one = uris.length === 1;
  const row = app.rows.find(t => t.uri === uris[0]);
  menu(at, [
    ...(one ? [{label: "Play from here", run: () => playFrom(app.rows.findIndex(t => t.uri === uris[0]))}] : []),
    {label: "Add to scene…", run: () => addToScenePicker(uris)},
    {label: "Add tag…", run: () => addTag(uris)},
    ...(one ? [{label: "Edit stats…", run: () => editStats(uris[0])}] : []),
    ...(one && row ? [{label: "Find similar", run: () => findSimilar(row.uri, row.name)}] : []),
    ...(scene ? ["-" as const, {label: one ? "Remove from scene" : `Remove ${uris.length} from scene`, danger: true, run: () => removeFromScene(scene, uris)}] : []),
  ]);
}

export async function newScene() {
  const v = await modal({title: "New scene", fields: [
    {name: "name", label: "Name", placeholder: "Session 13: The Sunken Temple"},
    {name: "description", label: "Description", placeholder: "Optional"},
    {name: "group", label: "Group", placeholder: "Optional", options: groupNames()},
  ], confirm: "Create"});
  if (!v?.name.trim()) return;
  await busy(async () => { await api("create_scene", v); await refresh(); go(sceneHash(v.name.trim())); });
}

export const pushScene = (scene: string) => busy(async () => {
  const r = await api("push_scene", {scene});
  toast(r.created ? `Added "${r.scene}" to Spotify` : `Synced "${r.scene}"`);
  await refresh();
});

export async function retireScenes(scenes: string[], title: string, strong = "") {
  if (await modal({title, strong, text: scenes.length === 1 && strong ? "will disappear from your Spotify library. It stays here as a draft." : "They disappear from your Spotify library and stay here as drafts.", confirm: "Remove"}))
    await busy(async () => { await api("retire_scene", {scenes}); toast(`Removed ${plural(scenes.length, "playlist")} from Spotify`); await refresh(); });
}

async function editDetails(name: string) {
  const sc = app.scenes.find(s => s.name === name);
  const v = await modal({title: "Edit details", fields: [{name: "name", label: "Name", value: name}, {name: "description", label: "Description", value: sc?.description}], confirm: "Save"});
  if (!v?.name.trim()) return;
  const next = v.name.trim();
  await busy(async () => {
    await api("update_scene", {scene: name, name: next !== name ? next : undefined, description: v.description});
    toast(sc?.state === "live" ? "Saved. Sync to update Spotify." : "Saved");
    await refresh();
    if (sceneOnPage() === name) go(sceneHash(next));
  });
}

async function deleteScene(name: string) {
  if (await modal({title: "Delete scene?", strong: name, text: "will be deleted. Its tracks and tags stay in your library.", confirm: "Delete"}))
    await busy(async () => { await api("delete_scene", {scene: name}); toast("Scene deleted"); if (sceneOnPage() === name) go("#/"); await refresh(); });
}

export function sceneMenu(at: Point, name: string, first: MenuItem[] = []) {
  const sc = app.scenes.find(s => s.name === name);
  if (!sc) return;
  const peers = sc.group ? inGroup(sc.group).map(s => s.name) : [], i = peers.indexOf(name);
  menu(at, [
    ...first,
    {label: "Move to group…", run: async () => {
      const v = await modal({title: "Move to group", text: "Leave empty to ungroup.", fields: [{name: "group", label: "Group", value: sc.group, placeholder: "Session 5", options: groupNames()}], confirm: "Move"});
      if (v) await placeScene(name, v.group.trim());
    }},
    ...(i > 0 ? [{label: "Move up in group", run: () => placeScene(name, sc.group, peers[i - 1], false)}] : []),
    ...(i >= 0 && i < peers.length - 1 ? [{label: "Move down in group", run: () => placeScene(name, sc.group, peers[i + 1], true)}] : []),
    {label: "Edit details", run: () => editDetails(name)},
    "-",
    sc.state === "live"
      ? {label: "Remove from Spotify", run: () => retireScenes([name], "Remove from Spotify?", name)}
      : {label: "Delete scene", danger: true, run: () => deleteScene(name)},
  ]);
}

export function groupMenu(at: Point, group: string) {
  const scenes = inGroup(group), all = scenes.map(s => s.name);
  const drafts = scenes.filter(s => s.state === "draft" && s.tracks).map(s => s.name);
  const live = scenes.filter(s => s.state === "live").map(s => s.name);
  menu(at, [
    {label: "Table mode", run: () => go(groupHash(group))},
    ...(drafts.length ? [{label: `Add ${plural(drafts.length, "scene")} to Spotify`, run: () => busy(async () => {
      // one at a time: stop at the first failure but still show what worked
      try { for (const scene of drafts) await api("push_scene", {scene}); toast(`Added ${plural(drafts.length, "playlist")} to Spotify`); }
      finally { await refresh(); }
    })}] : []),
    ...(live.length ? [{label: `Remove ${plural(live.length, "scene")} from Spotify`, run: () => retireScenes(live, `Remove ${group} from Spotify?`)}] : []),
    "-",
    {label: "Rename group", run: async () => {
      const v = await modal({title: "Rename group", fields: [{name: "group", label: "Name", value: group}], confirm: "Save"});
      const next = v?.group.trim();
      if (next && next !== group) await busy(async () => { await api("set_group", {scenes: all, group: next}); await refresh(); });
    }},
    {label: "Ungroup scenes", run: () => busy(async () => { await api("set_group", {scenes: all, group: ""}); await refresh(); })},
  ]);
}

export function switcher() {
  picker("Jump to a scene, group or page. Shift+Enter plays.", [
    ...app.scenes.map(s => ({label: s.name, hint: s.group || "Scene", run: () => go(sceneHash(s.name)), alt: () => cueScene(s.name)})),
    ...groupNames().map(g => ({label: g, hint: "Table mode", run: () => go(groupHash(g))})),
    ...[["Home", "#/"], ["Tracks", "#/tracks"], ["Review tags", "#/review"], ["Clusters", "#/clusters"], ["Sources", "#/sources"]].map(([label, h]) => ({label, hint: "Page", run: () => go(h)})),
  ]);
}

export function shortcutsHelp() {
  modal({title: "Shortcuts", confirm: "Done", cancel: false, keys: [
    ["Ctrl K", "Jump to a scene (Shift+Enter plays it)"], ["Space", "Play or pause"], ["← →", "Seek 10 seconds"], ["Shift ← →", "Previous or next track"],
    ["− =", "Volume down or up"], ["R", "Change repeat"], ["[ ]", "Lower or raise the intensity"], ["/", "Search tracks"], ["Ctrl A", "Select all tracks"], ["Alt ↑ ↓", "Move selected tracks"],
    ["Del", "Remove selected tracks from the scene"], ["Ctrl Z", "Undo"], ["1 – 9", "Table mode: fade into that scene"], ["?", "This list"],
  ], text: "Drag tracks to reorder them or onto a scene to add them. Drag scenes between groups. Right-click for more."});
}
