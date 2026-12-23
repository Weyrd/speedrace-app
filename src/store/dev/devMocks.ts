import {
  WsStatus,
  type User,
  type LobbySetup,
  PlayerStatus,
  RaceType,
  TrainingSource,
  TrainingStatus,
  type TrainingState,
} from "../../types";
import { Phase, ActionType, type AppAction } from "../types";

export const MOCK_USER: User = {
  username: "Mk-username",
};

export const MOCK_LOBBY: LobbySetup = {
  lobby_id: "MOCK-4821",
  lobby_status: "waiting",
  race_type: RaceType.Casual,
  code: "FM56GE",
  player_status: PlayerStatus.Preparing,
  stream_key: "MOCK-stream-key",
  whip_url: "https://mock.local:8889/MOCK-stream/whip",
  whep_url: "https://mock.local:8889/MOCK-stream/whep",
  game_name: "MOCK-Game",
  category_name: ["MOCK-Game", "Any%"],
  max_duration_minutes: 60,
  race_start_at_ms: null,
  expires_at_ms: Date.now() + 30 * 60 * 1000,
  game_id: "MOCK-game-id",
  category_id: "MOCK-category-id",
  race_config: null,
};

export const MOCK_TRAINING: TrainingState = {
  session_id: "MOCK-training-id",
  game_name: "MOCK-Game",
  category_name: ["Any%"],
  status: TrainingStatus.Ready,
  source: TrainingSource.LiveSplit,
  attempt_number: 14,
  attempt: null,
  pending_count: 2,
};

export const MOCK_PHASE_ACTIONS: Record<Phase, () => AppAction[]> = {
  [Phase.Unauthenticated]: () => [{ type: ActionType.Logout }],

  [Phase.Connecting]: () => [{ type: ActionType.LoginStart }],

  [Phase.Idle]: () => [{ type: ActionType.AuthOk, user: MOCK_USER }],

  [Phase.StreamSetup]: () => [
    { type: ActionType.AuthOk, user: MOCK_USER },
    { type: ActionType.WsStatus, ws_status: WsStatus.Connected },
    { type: ActionType.LobbySetup, lobby: MOCK_LOBBY },
  ],

  [Phase.WaitingForStart]: () => [
    { type: ActionType.AuthOk, user: MOCK_USER },
    { type: ActionType.WsStatus, ws_status: WsStatus.Connected },
    { type: ActionType.LobbySetup, lobby: MOCK_LOBBY },
    { type: ActionType.StreamReady },
  ],

  [Phase.RaceInProgress]: () => [
    { type: ActionType.AuthOk, user: MOCK_USER },
    { type: ActionType.WsStatus, ws_status: WsStatus.Connected },
    { type: ActionType.LobbySetup, lobby: MOCK_LOBBY },
    { type: ActionType.StreamReady },
    { type: ActionType.LobbyStart, raceStartAt: Date.now() + 3000 },
  ],

  [Phase.Training]: () => [
    { type: ActionType.AuthOk, user: MOCK_USER },
    { type: ActionType.WsStatus, ws_status: WsStatus.Connected },
    { type: ActionType.TrainingChanged, training: MOCK_TRAINING },
  ],

  [Phase.Finished]: () => [
    { type: ActionType.AuthOk, user: MOCK_USER },
    { type: ActionType.WsStatus, ws_status: WsStatus.Connected },
    { type: ActionType.LobbySetup, lobby: MOCK_LOBBY },
    { type: ActionType.StreamReady },
    { type: ActionType.LobbyStart, raceStartAt: Date.now() - 10_000 },
    {
      type: ActionType.PlayerResult,
      result: {
        player_status: PlayerStatus.Finished,
        finishing_time_ms: 125_430,
        finish_position: 1,
      },
    },
  ],

  [Phase.ServerUnavailable]: () => [{ type: ActionType.ServerUnavailable }],

  [Phase.Banned]: () => [{ type: ActionType.Banned }],

  [Phase.Outdated]: () => [{ type: ActionType.Outdated }],
};
