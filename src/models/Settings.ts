import type { Encoder } from "./Stream";

export interface Settings {
  shortcut: string;
  bitrate_kbps: number;
  framerate: number;
  resolution: number;
  encoder: Encoder | null;
  replay_dir: string;
  replay_autodelete: boolean;
  replay_casual: boolean;
  replay_delete_uploaded: boolean;
  debug_stream: boolean;
}
