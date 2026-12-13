// Low / medium / high, from the approved intensity:1-5 tag, or from audio energy when there is none.
import type {Track} from "./types";

export const BANDS = ["all", "low", "medium", "high"] as const;
export type Band = (typeof BANDS)[number];
export const BAND_LABEL: Record<Band, string> = {all: "All", low: "Low", medium: "Medium", high: "High"};

export function bandOf(t: Track): Band | null {
  const tagged = /(?:^| )intensity:([1-5])(?= |$)/.exec(t.tags || "");
  if (tagged) return +tagged[1] <= 2 ? "low" : +tagged[1] === 3 ? "medium" : "high";
  const energy = /energy ([\d.]+)/.exec(t.features || "");
  if (energy) return +energy[1] < 0.34 ? "low" : +energy[1] < 0.67 ? "medium" : "high";
  return null;
}
export const fits = (t: Track, band: Band) => band === "all" || bandOf(t) === band;
