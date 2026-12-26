import type { RaceView, ResultView } from "./Race";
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
  | { name: typeof ScreenName.Home };

export interface AppView {
  username: string | null;
  connection: ConnectionStatus;
  clock: ClockView;
  settings: Settings;
  source: CaptureSource;
  encoders: Encoder[];
  screen: Screen;
}
