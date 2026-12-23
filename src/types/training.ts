export const TrainingStatus = {
  Loading: "loading",
  NoSource: "no_source",
  Ready: "ready",
} as const;
export type TrainingStatus =
  (typeof TrainingStatus)[keyof typeof TrainingStatus];

export const TrainingSource = {
  Autosplitter: "autosplitter",
  LiveSplit: "livesplit",
} as const;
export type TrainingSource =
  (typeof TrainingSource)[keyof typeof TrainingSource];

export interface TrainingAttempt {
  started_at_ms: number;
  splits: (number | null)[];
  finished: boolean;
}

export interface TrainingState {
  session_id: string;
  game_name: string;
  category_name: string[];
  status: TrainingStatus;
  source: TrainingSource | null;
  attempt_number: number;
  attempt: TrainingAttempt | null;
  pending_count: number;
}
