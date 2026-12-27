import type { RaceView, ResultView, Upload } from "./Race";
import type { Settings } from "./Settings";
import type { CaptureSource, Encoder } from "./Stream";
import type { TrainingView } from "./Training";

export const ConnectionStatus = {
  Disconnected: "disconnected",
  Connecting: "connecting",
  Connected: "connected",
} as const;
export type ConnectionStatus =
  (typeof ConnectionStatus)[keyof typeof ConnectionStatus];

export const LobbyClosedReason = {
  Left: "left",
  Deleted: "deleted",
  DeletedByReferee: "deleted_by_referee",
  Kicked: "kicked",
  DeletedByAdmin: "deleted_by_admin",
} as const;
export type LobbyClosedReason =
  (typeof LobbyClosedReason)[keyof typeof LobbyClosedReason];

interface ClockView {
  offset_ms: number;
  measured_at_ms: number | null;
  measuring: boolean;
}

export const ScreenName = {
  Outdated: "outdated",
  Banned: "banned",
  Login: "login",
  Race: "race",
  Training: "training",
  Result: "result",
  Unavailable: "unavailable",
  Home: "home",
} as const;

export type Screen =
  | { name: typeof ScreenName.Outdated }
  | { name: typeof ScreenName.Banned }
  | { name: typeof ScreenName.Login; opening: boolean }
  | ({ name: typeof ScreenName.Race } & RaceView)
  | ({ name: typeof ScreenName.Training } & TrainingView)
  | ({ name: typeof ScreenName.Result } & ResultView)
  | { name: typeof ScreenName.Unavailable; retrying: boolean }
  | { name: typeof ScreenName.Home; closed_reason: LobbyClosedReason | null };

export interface AppView {
  username: string | null;
  connection: ConnectionStatus;
  was_connected: boolean;
  clock: ClockView;
  settings: Settings;
  source: CaptureSource;
  encoders: Encoder[];
  uploads: Upload[];
  uploads_paused: boolean;
  screen: Screen;
}
