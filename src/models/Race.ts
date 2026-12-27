import type { Encoder, StreamStatus } from "./Stream";

export const StreamFailure = {
  ConnectionLost: "connection_lost",
  EncoderStopped: "encoder_stopped",
  SourceLost: "source_lost",
  Unknown: "unknown",
} as const;
export type StreamFailure = (typeof StreamFailure)[keyof typeof StreamFailure];

export const ReplayFailure = {
  DiskFull: "disk_full",
  Unknown: "unknown",
} as const;
export type ReplayFailure = (typeof ReplayFailure)[keyof typeof ReplayFailure];

export const Stage = {
  Setup: "setup",
  Waiting: "waiting",
  Racing: "racing",
} as const;
export type Stage = (typeof Stage)[keyof typeof Stage];

export const RaceType = {
  Casual: "casual",
  Ranked: "ranked",
  Bingo: "bingo",
} as const;
export type RaceType = (typeof RaceType)[keyof typeof RaceType];

interface AutosplitView {
  autosplitter: boolean;
  livesplit: boolean;
  names_match: boolean;
  run_in_progress: boolean;
  autosplitter_failed: boolean;
}

export interface RaceView {
  lobby_id: string;
  code: string;
  game_name: string;
  category_name: string[];
  race_type: RaceType;
  stage: Stage;
  stream: StreamStatus;
  stream_error: StreamFailure | null;
  failed_encoder: Encoder | null;
  whep_url: string;
  has_splits: boolean;
  segments: string[];
  splits: (number | null)[];
  autosplit: AutosplitView;
  started_at_ms: number | null;
  finish_by_hand: boolean;
  finish_sent: boolean;
  finish_refused: boolean;
  replay_error: ReplayFailure | null;
}

export const PlayerStatus = {
  Preparing: "preparing",
  InProgress: "in_progress",
  Finished: "finished",
  Forfeited: "forfeited",
} as const;
export type PlayerStatus = (typeof PlayerStatus)[keyof typeof PlayerStatus];

export const BingoOutcome = {
  Won: "won",
  Lost: "lost",
  Draw: "draw",
} as const;
export type BingoOutcome = (typeof BingoOutcome)[keyof typeof BingoOutcome];

export interface BingoResult {
  outcome: BingoOutcome;
  claimed_squares: number;
  total_squares: number;
  duration_ms: number;
  lobby_code: string;
  winners: string[];
}

export const ForfeitCause = {
  AdminForced: "admin_forced",
  Disconnected: "disconnected",
  StreamStopped: "stream_stopped",
  AutosplitLost: "autosplit_lost",
  SplitsInvalid: "splits_invalid",
  Kicked: "kicked",
  Expired: "expired",
} as const;
export type ForfeitCause = (typeof ForfeitCause)[keyof typeof ForfeitCause];

interface PlayerResult {
  player_status: PlayerStatus;
  finishing_time_ms: number | null;
  finish_position: number | null;
  bingo: BingoResult | null;
  cause: ForfeitCause | null;
}

export const UploadPhase = {
  Queued: "queued",
  Preparing: "preparing",
  Uploading: "uploading",
  Processing: "processing",
  Done: "done",
  Failed: "failed",
  QuotaExhausted: "quota_exhausted",
  Abandoned: "abandoned",
} as const;
export type UploadPhase = (typeof UploadPhase)[keyof typeof UploadPhase];

export const UploadError = {
  NoConnection: "no_connection",
  Refused: "refused",
  VideoNotFound: "video_not_found",
  Unknown: "unknown",
} as const;
export type UploadError = (typeof UploadError)[keyof typeof UploadError];

export interface Upload {
  lobby_id: string;
  game_name: string;
  category_name: string[];
  recorded_at_ms: number;
  phase: UploadPhase;
  sent_bytes: number;
  total_bytes: number;
  error: UploadError | null;
}

export interface ResultView {
  code: string;
  race_type: RaceType;
  result: PlayerResult;
  replay_saved: boolean;
  replay_error: ReplayFailure | null;
  upload: Upload | null;
}
