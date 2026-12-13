export type SceneState = "live" | "draft";

export interface Scene {
  name: string;
  description: string;
  group: string;
  state: SceneState;
  spotify_id: string | null;
  tracks: number;
  duration_ms: number;
  images: string[];
}

export interface Track {
  uri: string;
  name: string;
  artist: string;
  /** Space separated; a trailing "?" marks a suggestion. */
  tags: string;
  features: string | null;
  duration_ms: number;
  image: string | null;
  /** The user set this track's stats by hand: analyzers and Claude leave it alone. */
  user_edited?: boolean;
}

export interface Numbers { energy: number | null; valence: number | null; tempo: number | null }
export interface Stats { track: Track; auto: Numbers; mine: Numbers }

export interface SceneDetail extends Omit<Scene, "tracks" | "duration_ms"> {
  tracks: Track[];
}

export interface Status {
  spotify_logged_in?: boolean;
  player_ready?: boolean;
  tracks: number;
  pending_tag_proposals?: number;
  tracks_with_features: number;
  tracks_with_artwork: number;
  tracks_needing_artwork: number;
  tracks_needing_feature_lookup: number;
  tracks_audio_analyzed: number;
  tracks_needing_audio_analysis: number;
  audio_analyzer_installed?: boolean;
}

export interface PendingTags {
  by_tag: {tag: string; source: string; count: number}[];
  tracks: {uri: string; name: string; artist: string; approved: string; pending: {tag: string; source: string}[]}[];
}

export interface Cluster {
  cluster: number;
  label: string;
  size: number;
  space: string;
  avg_features: string | null;
  top_tags: string[];
  closest_to_center: string[];
}

export interface Playlist {
  id: string;
  name: string;
  tracks: number | null;
  managed: boolean;
}
