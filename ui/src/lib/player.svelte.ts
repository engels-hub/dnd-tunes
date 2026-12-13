// Spotify's Web Playback SDK makes this tab a Spotify device, so scenes (drafts included)
// play without being pushed to Spotify first. Needs Spotify Premium.
import {api} from "./api";
import {app} from "./state.svelte";
import {toast} from "./ui.svelte";

interface SdkState {
  paused: boolean;
  position: number;
  duration: number;
  repeat_mode: number;
  track_window: {current_track: null | {uri: string; name: string; linked_from?: {uri?: string | null}; artists: {name: string}[]; album?: {images?: {url: string}[]}}};
}
interface SdkPlayer {
  addListener(event: string, fn: (payload: any) => void): void;
  connect(): Promise<boolean>;
  disconnect(): void;
  activateElement?(): void;
  setVolume(v: number): Promise<void>;
  togglePlay(): void;
  nextTrack(): void;
  previousTrack(): void;
  seek(ms: number): Promise<void>;
}
declare global {
  interface Window {
    Spotify?: {Player: new (options: {name: string; volume: number; getOAuthToken: (cb: (token: string) => void) => void}) => SdkPlayer};
    onSpotifyWebPlaybackSDKReady?: () => void;
  }
}

export const REPEAT = ["off", "context", "track"] as const;

export const player = $state({
  track: null as null | {name: string; artists: string; image?: string},
  /** Spotify may substitute a regional copy of a track; linked_from is the one we asked for. */
  uris: [] as string[],
  paused: true,
  duration: 0,
  repeat: 0,
  volume: +(localStorage.volume ?? 0.7),
});

let sdk: SdkPlayer | null = null;
let device: string | null = null;
let connecting: Promise<void> | null = null;
let seen = {position: 0, at: 0};

export const position = () => !player.track ? 0 : Math.min(player.duration, seen.position + (player.paused ? 0 : performance.now() - seen.at));

function update(s: SdkState | null) {
  const cur = s?.track_window.current_track;
  seen = {position: s?.position ?? 0, at: performance.now()};
  player.track = cur ? {name: cur.name, artists: cur.artists.map(a => a.name).join(", "), image: cur.album?.images?.[0]?.url} : null;
  player.uris = [cur?.uri, cur?.linked_from?.uri].filter((u): u is string => !!u);
  player.paused = s?.paused ?? true;
  player.duration = s?.duration ?? 0;
  player.repeat = s?.repeat_mode ?? 0;
}

function loadSdk() {
  if (window.Spotify) return Promise.resolve();
  return new Promise<void>((res, rej) => {
    window.onSpotifyWebPlaybackSDKReady = res;
    const s = document.createElement("script");
    s.src = "https://sdk.scdn.co/spotify-player.js";
    s.onerror = () => { s.remove(); rej(new Error("Couldn't load Spotify's player. Are you offline?")); };
    document.head.append(s);
  });
}

function connect() {
  if (device) return Promise.resolve();
  return connecting ??= (async () => {
    await loadSdk();
    const p = sdk = new window.Spotify!.Player({
      name: "dnd-tunes",
      volume: player.volume,
      getOAuthToken: cb => api("player_token").then(r => cb(r.access_token)).catch(e => toast(e.message, true)),
    });
    await new Promise<void>((res, rej) => {
      const timer = setTimeout(() => rej(new Error("Spotify's player didn't respond. Check that this browser allows DRM content.")), 15000);
      const fail = (msg: string) => { clearTimeout(timer); rej(new Error(msg)); toast(msg, true); };
      p.addListener("ready", e => { clearTimeout(timer); device = e.device_id; res(); });
      p.addListener("not_ready", () => { device = null; });
      p.addListener("initialization_error", e => fail(`This browser can't play Spotify: ${e.message}`));
      p.addListener("authentication_error", () => fail("Spotify rejected the login. Run `dnd-tunes login` again."));
      p.addListener("account_error", () => fail("Playing inside the browser needs Spotify Premium."));
      p.addListener("playback_error", e => toast(e.message, true));
      p.addListener("player_state_changed", update);
      Promise.resolve(p.connect()).then(ok => { if (ok === false) fail("Couldn't connect to Spotify."); });
    });
  })().catch(e => { sdk?.disconnect(); sdk = null; device = null; throw e; })
    .finally(() => { connecting = null; });
}

export async function play(uris: string[], offset = 0) {
  if (!uris.length) return;
  if (!app.status.player_ready) throw new Error("Run `dnd-tunes login` again to allow playback, then reload.");
  // Must run inside the click, or the browser blocks audio.
  sdk?.activateElement?.();
  await connect();
  sdk?.activateElement?.();
  const args = {device_id: device, uris, offset};
  try { await api("play", args); }
  catch (e) {
    if (!(e as Error).message.includes("404")) throw e; // a new device can take a moment to register
    await new Promise(r => setTimeout(r, 1500));
    await api("play", args);
  }
}

export const active = () => !!player.track;
export const toggle = () => sdk?.togglePlay();
export const skip = (dir: -1 | 1) => dir < 0 ? sdk?.previousTrack() : sdk?.nextTrack();
export async function seek(ms: number) {
  if (!sdk || !player.track) return;
  const to = Math.max(0, Math.min(player.duration - 1000, ms));
  await sdk.seek(Math.round(to));
  seen = {position: to, at: performance.now()};
}
export const seekBy = (ms: number) => seek(position() + ms);
export function setVolume(v: number) {
  player.volume = Math.max(0, Math.min(1, v));
  localStorage.volume = player.volume;
  sdk?.setVolume(player.volume);
}
export function cycleRepeat() {
  api("set_repeat", {device_id: device, mode: REPEAT[(player.repeat + 1) % 3]}).catch(e => toast(e.message, true));
}

let cueing = 0;
let level: number | null = null; // where a fade currently has the volume
async function fade(from: number, to: number, ms: number, turn: number) {
  for (let i = 1; i <= 15 && turn === cueing; i++) {
    level = from + (to - from) * i / 15;
    await sdk!.setVolume(level);
    await new Promise(r => setTimeout(r, ms / 15));
  }
}
/** Switch scenes at the table: fade out what is playing, fade the new one in, and loop it. */
export async function cue(getUris: () => Promise<string[]>) {
  const turn = ++cueing, fading = active() && !player.paused;
  sdk?.activateElement?.();
  const uris = await getUris();
  if (!uris.length) throw new Error("That scene has no tracks.");
  if (fading) await fade(level ?? player.volume, 0, 1500, turn);
  if (turn !== cueing) return; // a newer cue took over
  try {
    await play(uris);
    await api("set_repeat", {device_id: device, mode: "context"});
  } catch (e) { level = null; sdk?.setVolume(player.volume); throw e; }
  if (fading) await fade(0, player.volume, 1500, turn);
  else sdk?.setVolume(player.volume);
  if (turn === cueing) level = null;
}
