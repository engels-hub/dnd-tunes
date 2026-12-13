// Spotify's Web Playback SDK makes this tab a Spotify device, so scenes (drafts included)
// play without being pushed to Spotify first. Needs Spotify Premium.
import {api} from "./api";
import {BANDS, fits, type Band} from "./intensity";
import {app} from "./state.svelte";
import type {Track} from "./types";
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
  /** Each scene's own intensity filter: only tracks of that level go into its loop. */
  bands: JSON.parse(localStorage.sceneBands || "{}") as Record<string, Band>,
  /** The scene being played, or "" for any other list of tracks. */
  scene: "",
  /** Everything in the list being played, before the intensity filter. */
  list: [] as Track[],
});

let sdk: SdkPlayer | null = null;
let device: string | null = null;
let connecting: Promise<void> | null = null;
let seen = {position: 0, at: 0};
let stale = false; // the level changed while paused: reload the queue on resume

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

export const bandOfScene = (scene: string): Band => player.bands[scene] ?? "all";
function keepBand(scene: string, band: Band) {
  player.bands[scene] = band;
  const {"": _, ...scenes} = player.bands; // other lists start unfiltered next time
  localStorage.sceneBands = JSON.stringify(scenes);
}

/** The URIs to hand to Spotify. `keep` is a track the user asked for by name, whatever its level. */
function queueOf(list: Track[], band: Band, keep?: Track) {
  return list.filter(t => t === keep || fits(t, band)).map(t => t.uri);
}

async function send(uris: string[], offset: number, position_ms = 0) {
  if (!app.status.player_ready) throw new Error("Run `dnd-tunes login` again to allow playback, then reload.");
  // Must run inside the click, or the browser blocks audio.
  sdk?.activateElement?.();
  await connect();
  sdk?.activateElement?.();
  const args = {device_id: device, uris, offset, position_ms: Math.round(position_ms)};
  try { await api("play", args); }
  catch (e) {
    if (!(e as Error).message.includes("404")) throw e; // a new device can take a moment to register
    await new Promise(r => setTimeout(r, 1500));
    await api("play", args);
  }
  stale = false;
  // a filtered list is meant to go round and round
  if (bandOfScene(player.scene) !== "all") await api("set_repeat", {device_id: device, mode: "context"});
}

/** Play a list, from track `index` if one was picked, keeping to the chosen intensity. */
export async function play(list: Track[], index?: number, scene = "") {
  if (!list.length) return;
  const keep = index === undefined ? undefined : list[index];
  const band = bandOfScene(scene);
  let uris = queueOf(list, band, keep);
  if (!uris.length) {
    toast(`Nothing ${band} here, playing everything`);
    uris = list.map(t => t.uri);
  }
  player.list = list.slice();
  player.scene = scene;
  await send(uris, keep ? Math.max(0, uris.indexOf(keep.uri)) : 0);
}

/** Set a scene's level. If it is playing, the current track carries on if it fits, else cross-fade to one that does. */
export async function setBand(scene: string, band: Band) {
  const before = bandOfScene(scene);
  if (band === before) return;
  keepBand(scene, band);
  if (!active() || scene !== player.scene) return;
  const uris = queueOf(player.list, band);
  if (!uris.length) {
    keepBand(scene, before);
    return toast(`No ${band} tracks in this list`);
  }
  if (player.paused) { stale = true; return; }
  const current = uris.findIndex(u => player.uris.includes(u));
  try {
    if (current >= 0) await send(uris, current, position());
    else await crossfade(() => send(uris, 0));
  } catch (e) { keepBand(scene, before); throw e; }
}
/** Keep the queue being played in step with a track whose stats were edited. */
export function updateTrack(track: Track) {
  player.list = player.list.map(t => t.uri === track.uri ? track : t);
}
export function stepBand(scene: string, step: -1 | 1) {
  const next = BANDS[BANDS.indexOf(bandOfScene(scene)) + step];
  return next ? setBand(scene, next) : Promise.resolve();
}

export const active = () => !!player.track;
export function toggle() {
  if (!player.paused || !stale) return sdk?.togglePlay();
  const uris = queueOf(player.list, bandOfScene(player.scene)), current = uris.findIndex(u => player.uris.includes(u));
  send(uris, Math.max(0, current), current >= 0 ? position() : 0).catch(e => toast(e.message, true));
}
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
/** Fade out what is playing, start something else with `change`, and fade that in. */
async function crossfade(change: () => Promise<unknown>) {
  const turn = ++cueing, fading = active() && !player.paused;
  if (fading) await fade(level ?? player.volume, 0, 1500, turn);
  if (turn !== cueing) return; // a newer change took over
  try { await change(); }
  catch (e) { level = null; sdk?.setVolume(player.volume); throw e; }
  if (fading) await fade(0, player.volume, 1500, turn);
  else sdk?.setVolume(player.volume);
  if (turn === cueing) level = null;
}

/** Switch scenes at the table: cross-fade to the new one and loop it. */
export async function cue(scene: string, getTracks: () => Promise<Track[]>) {
  sdk?.activateElement?.();
  const tracks = await getTracks();
  if (!tracks.length) throw new Error("That scene has no tracks.");
  await crossfade(async () => {
    await play(tracks, undefined, scene);
    await api("set_repeat", {device_id: device, mode: "context"});
  });
}
