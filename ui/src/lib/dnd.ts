// Drag and drop: tracks reorder inside a scene or drop onto another scene; scenes drag between groups.
import type {Attachment} from "svelte/attachments";

export type Drag = {type: "tracks"; uris: string[]} | {type: "scene"; name: string};
/** A drop that would happen here, `false` to block it, or `null` to let the parent decide. */
export type Drop = {mark: string; run: () => unknown} | false | null;

let drag: Drag | null = null;
let marked: {node: Element; cls: string} | null = null;

function mark(node?: Element, cls?: string) {
  marked?.node.classList.remove(marked.cls);
  marked = node && cls ? {node, cls} : null;
  marked?.node.classList.add(marked.cls);
}
function end() {
  mark();
  drag = null;
  document.body.classList.remove("dragging-scene", "dragging-tracks");
}
// Reached only when no drop target claimed the event.
document.addEventListener("dragover", () => mark());
document.addEventListener("dragend", end);
document.addEventListener("dragleave", e => { if (!e.relatedTarget) mark(); });

export function draggable(start: () => {data: Drag; label: string}): Attachment<HTMLElement> {
  return node => {
    node.draggable = true;
    const onStart = (e: DragEvent) => {
      const {data, label} = start();
      drag = data;
      const ghost = Object.assign(document.createElement("div"), {className: "drag-ghost", textContent: label});
      document.body.append(ghost);
      e.dataTransfer!.setDragImage(ghost, -12, -8);
      e.dataTransfer!.effectAllowed = "copyMove";
      e.dataTransfer!.setData("text/plain", data.type === "scene" ? data.name : data.uris.join("\n"));
      // Changing layout during dragstart itself cancels the drag in Chrome.
      setTimeout(() => { ghost.remove(); if (drag) document.body.classList.add(`dragging-${data.type}`); });
    };
    node.addEventListener("dragstart", onStart);
    return () => node.removeEventListener("dragstart", onStart);
  };
}

export function droppable(at: (drag: Drag, e: DragEvent, node: Element) => Drop): Attachment<HTMLElement> {
  return node => {
    const handle = (e: DragEvent) => {
      const drop = drag && at(drag, e, node);
      if (drop === null) return;
      e.stopPropagation();
      if (e.type === "drop") { e.preventDefault(); end(); if (drop) drop.run(); return; }
      if (!drop) return mark();
      e.preventDefault();
      mark(node, drop.mark);
    };
    node.addEventListener("dragover", handle);
    node.addEventListener("drop", handle);
    return () => { node.removeEventListener("dragover", handle); node.removeEventListener("drop", handle); };
  };
}

export const lowerHalf = (node: Element, e: DragEvent) => { const r = node.getBoundingClientRect(); return e.clientY > r.top + r.height / 2; };
export const rightHalf = (node: Element, e: DragEvent) => { const r = node.getBoundingClientRect(); return e.clientX > r.left + r.width / 2; };
