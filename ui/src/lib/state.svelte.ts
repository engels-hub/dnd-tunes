import {api} from "./api";
import type {Playlist, Scene, Status, Track} from "./types";

export const app = $state({
  status: {} as Status,
  scenes: [] as Scene[],
  loaded: false,
  /** Bumped after every change so that the open page reloads its data. */
  version: 0,
  hash: location.hash || "#/",
  libFilter: "all" as "all" | "live" | "draft",
  reviewSrc: "",
  query: "",
  includePending: false,
  similar: null as {uri: string; name: string} | null,
  playlists: null as Playlist[] | null,
  cued: "",
  closed: JSON.parse(localStorage.closedGroups || "[]") as string[],
  /** The tracks listed on the open page, in order. */
  rows: [] as Track[],
});

export async function refresh() {
  [app.status, app.scenes] = await Promise.all([api<Status>("status"), api<Scene[]>("list_scenes")]);
  app.loaded = true;
  app.version++;
}

export const go = (hash: string) => { location.hash = hash; };
export const groupNames = (scenes: Scene[] = app.scenes) => [...new Set(scenes.map(s => s.group).filter(Boolean))];
export const inGroup = (group: string) => app.scenes.filter(s => (s.group || "") === group);

const route = () => app.hash.slice(1).split("?");
export const path = () => route()[0];
export const params = () => new URLSearchParams(route()[1] || "");
export const sceneOnPage = () => path().startsWith("/scene/") ? decodeURIComponent(path().slice(7)) : null;
export const statsOnPage = () => path().startsWith("/stats/") ? decodeURIComponent(path().slice(7)) : null;
export const groupOnPage = () => path().startsWith("/group/") ? decodeURIComponent(path().slice(7)) : path() === "/table" ? lastTableGroup() : null;
function lastTableGroup(): string {
  const saved: string | undefined = localStorage.tableGroup;
  return saved !== undefined && inGroup(saved).length ? saved : groupNames()[0] ?? "";
}

export function toggleFold(group: string) {
  app.closed = app.closed.includes(group) ? app.closed.filter(g => g !== group) : [...app.closed, group];
  localStorage.closedGroups = JSON.stringify(app.closed);
}

/** Data for a page: reloads when anything `load` reads changes, and after every edit. */
export function resource<T>(load: () => Promise<T>) {
  const r = $state({data: undefined as T | undefined, error: ""});
  let turn = 0;
  $effect(() => {
    void app.version;
    const mine = ++turn;
    load().then(
      data => { if (mine === turn) { r.data = data; r.error = ""; } },
      (e: Error) => { if (mine === turn) r.error = e.message; },
    );
  });
  return r;
}
