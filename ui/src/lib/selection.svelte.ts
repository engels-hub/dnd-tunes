// Track selection (click, Ctrl-click, Shift-click) in the open list.
import {SvelteSet} from "svelte/reactivity";
import {app} from "./state.svelte";

export const chosen = new SvelteSet<string>();
let from: string | null = null;

const listed = () => app.rows.map(t => t.uri);
export const selected = () => listed().filter(u => chosen.has(u));
export function clearSelection() { chosen.clear(); from = null; }
export function selectAll() { for (const u of listed()) chosen.add(u); }
export function selectOnly(uri: string) { chosen.clear(); chosen.add(uri); from = uri; }

export function select(uri: string, e: MouseEvent) {
  if (e.shiftKey && from) {
    const all = listed(), [a, b] = [all.indexOf(from), all.indexOf(uri)].sort((x, y) => x - y);
    if (!e.ctrlKey && !e.metaKey) chosen.clear();
    for (const u of all.slice(a, b + 1)) chosen.add(u);
  } else if (e.ctrlKey || e.metaKey) {
    chosen.has(uri) ? chosen.delete(uri) : chosen.add(uri);
    from = uri;
  } else selectOnly(uri);
}
