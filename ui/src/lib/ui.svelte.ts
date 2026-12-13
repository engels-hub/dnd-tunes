// Toasts and the one overlay slot: a dialog, a menu or the quick switcher.
export interface Field { name: string; label: string; value?: string; placeholder?: string; options?: string[] }
export interface ModalOptions {
  title: string;
  strong?: string;
  text?: string;
  fields?: Field[];
  keys?: [string, string][];
  confirm?: string;
  cancel?: boolean;
}
export type MenuItem = "-" | {label: string; danger?: boolean; run: () => unknown};
export interface PickerItem { label: string; hint?: string; run: () => unknown; alt?: () => unknown }
export interface Point { left: number; top: number; bottom: number }

export type Overlay =
  | ({kind: "modal"; done: (v: Record<string, string> | null) => void} & ModalOptions)
  | {kind: "menu"; at: Point; items: MenuItem[]}
  | {kind: "picker"; placeholder: string; items: PickerItem[]};

export const overlay = $state({current: null as Overlay | null});

export function closeOverlay() {
  const open = overlay.current;
  overlay.current = null;
  if (open?.kind === "modal") open.done(null);
}
export function modal(options: ModalOptions) {
  closeOverlay();
  return new Promise<Record<string, string> | null>(done => { overlay.current = {kind: "modal", done, ...options}; });
}
export function menu(at: Point, items: MenuItem[]) {
  closeOverlay();
  overlay.current = {kind: "menu", at, items};
}
export function picker(placeholder: string, items: PickerItem[]) {
  closeOverlay();
  overlay.current = {kind: "picker", placeholder, items};
}
/** Where to open a menu for a click: under the button, or at the pointer for a right-click. */
export function anchor(e: MouseEvent): Point {
  if (e.type === "contextmenu") return {left: e.clientX, top: e.clientY, bottom: e.clientY};
  return (e.currentTarget as HTMLElement).getBoundingClientRect();
}

export const note = $state({msg: "", error: false, undo: null as (() => unknown) | null});
let timer: ReturnType<typeof setTimeout>;
export function toast(msg: string, error = false, undo: (() => unknown) | null = null) {
  Object.assign(note, {msg, error, undo});
  clearTimeout(timer);
  timer = setTimeout(() => { note.msg = ""; }, error || undo ? 7000 : 3000);
}

/** Run an action and show its error, if any, as a toast. */
export async function busy<T>(fn: () => Promise<T>) {
  try { return await fn(); } catch (e) { toast((e as Error).message, true); }
}
