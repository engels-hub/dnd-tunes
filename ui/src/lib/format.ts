export const fmtDur = (ms: number) => { const s = Math.round(ms / 1000); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; };
export const fmtLong = (ms: number) => { const m = Math.round(ms / 60000); return m >= 60 ? `${Math.floor(m / 60)} hr ${m % 60} min` : `${m} min`; };
export const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;
export const hue = (s: string) => { let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) % 360; return h; };
export const coverBg = (name: string) => `background:hsl(${hue(name)} 26% 26%);color:hsl(${hue(name)} 30% 75%)`;
export const sceneHash = (name: string) => "#/scene/" + encodeURIComponent(name);
export const groupHash = (name: string) => "#/group/" + encodeURIComponent(name);
