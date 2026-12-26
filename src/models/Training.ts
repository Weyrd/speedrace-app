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

export interface AttemptView {
  started_at_ms: number;
  splits: (number | null)[];
  finished: boolean;
}

export interface TrainingView {
  session_id: string;
  game_name: string;
  category_name: string[];
  status: TrainingStatus;
  source: TrainingSource | null;
  segments: string[];
  attempt_number: number;
  attempt: AttemptView | null;
  pending_count: number;
}
