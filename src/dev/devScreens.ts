import { ConnectionStatus, ScreenName, type Screen } from "../models/AppView";
import {
  BingoOutcome,
  ForfeitCause,
  PlayerStatus,
  RaceType,
  Stage,
  UploadError,
  UploadPhase,
  type RaceView,
  type ResultView,
  type Upload,
} from "../models/Race";
import type { Settings } from "../models/Settings";
import { StreamStatus } from "../models/Stream";
import { TrainingSource, TrainingStatus } from "../models/Training";

export const DevScreen = {
  Login: ScreenName.Login,
  Connecting: "connecting",
  Home: ScreenName.Home,
  Setup: Stage.Setup,
  Waiting: Stage.Waiting,
  Racing: Stage.Racing,
  Training: ScreenName.Training,
  Result: ScreenName.Result,
  Unavailable: ScreenName.Unavailable,
  Banned: ScreenName.Banned,
  Outdated: ScreenName.Outdated,
} as const;
export type DevScreen = (typeof DevScreen)[keyof typeof DevScreen];

export const SIGNED_IN_SCREENS: ReadonlySet<DevScreen> = new Set([
  DevScreen.Home,
  DevScreen.Setup,
  DevScreen.Waiting,
  DevScreen.Racing,
  DevScreen.Training,
  DevScreen.Result,
]);

export const MockResult = {
  First: "first",
  Placed: "placed",
  Forfeit: "forfeit",
} as const;
export type MockResult = (typeof MockResult)[keyof typeof MockResult];

export const MockUploads = {
  None: "none",
  Waiting: "waiting",
  Failed: "failed",
} as const;
export type MockUploads = (typeof MockUploads)[keyof typeof MockUploads];

export interface MockOptions {
  raceType: RaceType;
  result: MockResult;
  link: ConnectionStatus;
  uploads: MockUploads;
}

export const DEFAULT_MOCK_OPTIONS: MockOptions = {
  raceType: RaceType.Casual,
  result: MockResult.First,
  link: ConnectionStatus.Connected,
  uploads: MockUploads.None,
};

export const MOCK_USERNAME = "Mk-username";

const MOCK_CODE = "FM56GE";
const MOCK_TIME_MS = 125_430;
const SEGMENTS = ["MOCK-Intro", "MOCK-Middle", "MOCK-End"];

function upload(
  id: number,
  phase: UploadPhase,
  overrides: Partial<Upload> = {},
): Upload {
  return {
    lobby_id: `MOCK-upload-${id}`,
    game_name: `MOCK-Game ${id}`,
    category_name: ["Any%"],
    recorded_at_ms: Date.now() - (id - 1) * 24 * 60 * 60 * 1000,
    phase,
    sent_bytes: 0,
    total_bytes: 1_000_000,
    error: null,
    ...overrides,
  };
}

export const DEV_UPLOADS: Record<MockUploads, () => Upload[]> = {
  [MockUploads.None]: () => [],
  [MockUploads.Waiting]: () => [
    upload(1, UploadPhase.Uploading, { sent_bytes: 420_000 }),
    upload(2, UploadPhase.Queued),
    upload(3, UploadPhase.Queued),
  ],
  [MockUploads.Failed]: () => [
    upload(1, UploadPhase.Failed, { error: UploadError.NoConnection }),
  ],
};

function race({ raceType }: MockOptions): RaceView {
  return {
    lobby_id: "MOCK-4821",
    code: MOCK_CODE,
    game_name: "MOCK-Game",
    category_name: ["MOCK-Game", "Any%"],
    race_type: raceType,
    stage: Stage.Setup,
    stream: StreamStatus.Off,
    stream_error: null,
    failed_encoder: null,
    whep_url: "https://mock.local:8889/MOCK-stream/whep",
    has_splits: false,
    segments: [],
    splits: [],
    autosplit: {
      autosplitter: false,
      livesplit: false,
      names_match: true,
      run_in_progress: false,
      autosplitter_failed: false,
    },
    started_at_ms: null,
    finish_by_hand: true,
    finish_sent: false,
    finish_refused: false,
    replay_error: null,
  };
}

function playerResult({ raceType, result }: MockOptions): ResultView["result"] {
  if (raceType === RaceType.Bingo) {
    return {
      player_status: PlayerStatus.Finished,
      finishing_time_ms: null,
      finish_position: null,
      bingo: {
        outcome:
          result === MockResult.First
            ? BingoOutcome.Won
            : result === MockResult.Placed
              ? BingoOutcome.Draw
              : BingoOutcome.Lost,
        claimed_squares: 9,
        total_squares: 25,
        duration_ms: MOCK_TIME_MS,
        lobby_code: MOCK_CODE,
        winners: [MOCK_USERNAME],
      },
      cause: null,
    };
  }
  if (result === MockResult.Forfeit) {
    return {
      player_status: PlayerStatus.Forfeited,
      finishing_time_ms: null,
      finish_position: null,
      bingo: null,
      cause: ForfeitCause.StreamStopped,
    };
  }
  return {
    player_status: PlayerStatus.Finished,
    finishing_time_ms: MOCK_TIME_MS,
    finish_position: result === MockResult.First ? 1 : 4,
    bingo: null,
    cause: null,
  };
}

export const DEV_SCREENS: Record<
  DevScreen,
  (options: MockOptions, settings: Settings) => Screen
> = {
  [DevScreen.Login]: () => ({ name: ScreenName.Login, opening: false }),
  [DevScreen.Connecting]: () => ({ name: ScreenName.Login, opening: true }),
  [DevScreen.Home]: () => ({ name: ScreenName.Home, closed_reason: null }),
  [DevScreen.Setup]: (options) => ({ name: ScreenName.Race, ...race(options) }),
  [DevScreen.Waiting]: (options) => ({
    name: ScreenName.Race,
    ...race(options),
    stage: Stage.Waiting,
    stream: StreamStatus.Live,
  }),
  [DevScreen.Racing]: (options) => ({
    name: ScreenName.Race,
    ...race(options),
    stage: Stage.Racing,
    stream: StreamStatus.Live,
    started_at_ms: Date.now() + 3000,
  }),
  [DevScreen.Training]: () => ({
    name: ScreenName.Training,
    session_id: "MOCK-training-id",
    game_name: "MOCK-Game",
    category_name: ["Any%"],
    status: TrainingStatus.Ready,
    source: TrainingSource.LiveSplit,
    segments: SEGMENTS,
    attempt_number: 14,
    attempt: null,
    pending_count: 2,
  }),
  [DevScreen.Result]: (options, settings) => ({
    name: ScreenName.Result,
    code: MOCK_CODE,
    race_type: options.raceType,
    result: playerResult(options),
    replay_saved:
      options.raceType === RaceType.Ranked || settings.replay_casual,
    replay_error: null,
    upload: null,
  }),
  [DevScreen.Unavailable]: () => ({
    name: ScreenName.Unavailable,
    retrying: false,
  }),
  [DevScreen.Banned]: () => ({ name: ScreenName.Banned }),
  [DevScreen.Outdated]: () => ({ name: ScreenName.Outdated }),
};
