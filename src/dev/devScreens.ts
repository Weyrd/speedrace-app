import { ScreenName, type Screen } from "../models/AppView";
import { PlayerStatus, Stage, type RaceView } from "../models/Race";
import { StreamStatus } from "../models/Stream";
import { TrainingSource, TrainingStatus } from "../models/Training";

const SEGMENTS = ["MOCK-Intro", "MOCK-Middle", "MOCK-End"];

const RACE: RaceView = {
  lobby_id: "MOCK-4821",
  code: "FM56GE",
  game_name: "MOCK-Game",
  category_name: ["MOCK-Game", "Any%"],
  stage: Stage.Setup,
  stream: StreamStatus.Off,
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
  },
  started_at_ms: null,
  finish_by_hand: true,
  finish_sent: false,
};

export const DEV_SCREENS: Record<string, () => Screen> = {
  login: () => ({ name: ScreenName.Login, opening: false }),
  home: () => ({ name: ScreenName.Home }),
  setup: () => ({ name: ScreenName.Race, ...RACE }),
  waiting: () => ({
    name: ScreenName.Race,
    ...RACE,
    stage: Stage.Waiting,
    stream: StreamStatus.Live,
  }),
  racing: () => ({
    name: ScreenName.Race,
    ...RACE,
    stage: Stage.Racing,
    stream: StreamStatus.Live,
    started_at_ms: Date.now() + 3000,
  }),
  training: () => ({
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
  result: () => ({
    name: ScreenName.Result,
    result: {
      player_status: PlayerStatus.Finished,
      finishing_time_ms: 125_430,
      finish_position: 1,
      bingo: null,
    },
    replay_saved: false,
    upload: null,
  }),
  unavailable: () => ({ name: ScreenName.Unavailable, retrying: false }),
  banned: () => ({ name: ScreenName.Banned }),
  outdated: () => ({ name: ScreenName.Outdated }),
};
