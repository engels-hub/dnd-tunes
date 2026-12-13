// What scenes and groups accept, shared by the sidebar and the home page.
import {draggable, droppable, lowerHalf, rightHalf} from "./dnd";
import {addToScene, placeInNewGroup, placeScene} from "./edits";
import {sceneOnPage} from "./state.svelte";
import type {Scene} from "./types";

export const dragScene = (s: Scene) => draggable(() => ({data: {type: "scene", name: s.name}, label: s.name}));

/** A scene takes tracks, and other scenes before or after it. */
export const dropOnScene = (s: Scene, flow: "down" | "right") => droppable((drag, e, node) => {
  if (drag.type === "tracks") return s.name === sceneOnPage() ? false : {mark: "drop-into", run: () => addToScene(s.name, drag.uris)};
  if (drag.name === s.name) return false;
  const after = flow === "down" ? lowerHalf(node, e) : rightHalf(node, e);
  const side = flow === "down" ? (after ? "drop-after" : "drop-before") : (after ? "drop-right" : "drop-left");
  return {mark: side, run: () => placeScene(drag.name, s.group, s.name, after)};
});

export const dropOnGroup = (group: string) => droppable(drag =>
  drag.type === "scene" ? {mark: "drop-into", run: () => placeScene(drag.name, group)} : null);

export const dropOnNewGroup = () => droppable(drag =>
  drag.type === "scene" ? {mark: "drop-into", run: () => placeInNewGroup(drag.name)} : null);
