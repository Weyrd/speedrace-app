import type { Encoder, StreamStatus } from "./Stream";

export const Stage = {
  Setup: "setup",
  Waiting: "waiting",
  Racing: "racing",
} as const;
export type Stage = (typeof Stage)[keyof typeof Stage];

interface AutosplitView {
  autosplitter: boolean;
  livesplit: boolean;
  names_match: boolean;
  run_in_progress: boolean;
}

export interface RaceView {
  lobby_id: string;
  code: string;
  game_name: string;
  category_name: string[];
  stage: Stage;
  stream: StreamStatus;
  failed_encoder: Encoder | null;
  whep_url: string;
  has_splits: boolean;
  segments: string[];
  splits: (number | null)[];
  autosplit: AutosplitView;
  started_at_ms: number | null;
  finish_by_hand: boolean;
  finish_sent: boolean;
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

interface PlayerResult {
  player_status: PlayerStatus;
  finishing_time_ms: number | null;
  finish_position: number | null;
  bingo: BingoResult | null;
}

export const UploadPhase = {
  Preparing: "preparing",
  Uploading: "uploading",
  Processing: "processing",
  Done: "done",
  Failed: "failed",
  QuotaExhausted: "quota_exhausted",
  Abandoned: "abandoned",
} as const;
export type UploadPhase = (typeof UploadPhase)[keyof typeof UploadPhase];

interface Upload {
  lobby_id: string;
  phase: UploadPhase;
  sent_bytes: number;
  total_bytes: number;
}

export interface ResultView {
  result: PlayerResult;
  replay_saved: boolean;
  upload: Upload | null;
}
