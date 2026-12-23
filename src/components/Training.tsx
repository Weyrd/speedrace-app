import { useState, type ReactNode } from "react";
import { CloudOff, Hourglass, Loader2, RotateCcw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useActions, useAppState, Phase } from "../store";
import { TrainingStatus, type TrainingState } from "../types";
import { EndTrainingModal } from "./EndTrainingModal";
import { TrainingCard } from "./TrainingCard";
import { TrainingRun } from "./TrainingRun";
import { Button } from "./ui/button";

export default function Training() {
  const state = useAppState();
  const actions = useActions();
  const { t } = useTranslation("app");
  const [confirming, setConfirming] = useState(false);

  if (state.phase !== Phase.Training) return null;
  const { training } = state;
  const running = training.attempt !== null && !training.attempt.finished;

  return (
    <div className="h-full flex flex-col gap-3 px-4 py-4 overflow-y-auto">
      <TrainingCard training={training} />
      <Body training={training} />
      <div className="mt-auto flex flex-col gap-3">
        {training.pending_count > 0 && (
          <p className="flex items-center justify-center gap-2 text-2xs font-mono tracking-wide text-muted">
            <CloudOff size={14} className="text-dim" />
            {t("training.pending", { count: training.pending_count })}
          </p>
        )}
        <div className="flex gap-2">
          {training.status === TrainingStatus.Ready && (
            <Button
              variant="default"
              size="lg"
              onClick={() => actions.resetTraining()}
              disabled={!running}
              className="flex-1"
            >
              <RotateCcw size={14} />
              {t("training.reset")}
            </Button>
          )}
          <Button
            variant="outline"
            size="lg"
            onClick={() =>
              running ? setConfirming(true) : actions.endTraining()
            }
            className="flex-1"
          >
            {t("training.end")}
          </Button>
        </div>
      </div>
      {confirming && (
        <EndTrainingModal
          onConfirm={() => actions.endTraining()}
          onCancel={() => setConfirming(false)}
        />
      )}
    </div>
  );
}

function Body({ training }: { training: TrainingState }) {
  const { t } = useTranslation("app");
  switch (training.status) {
    case TrainingStatus.Loading:
      return (
        <Waiting
          icon={<Loader2 size={32} className="animate-spin text-dim" />}
          title={t("training.loading")}
        />
      );
    case TrainingStatus.NoSource:
      return (
        <Waiting
          icon={<Hourglass size={32} className="text-dim" />}
          title={t("training.no_source")}
        />
      );
    case TrainingStatus.Ready:
      return <TrainingRun attempt={training.attempt} />;
  }
}

function Waiting({ icon, title }: { icon: ReactNode; title: string }) {
  return (
    <div
      role="status"
      className="flex flex-1 flex-col items-center justify-center gap-4 text-center"
    >
      {icon}
      <p className="text-base font-bold font-mono tracking-wide text-text">
        {title}
      </p>
    </div>
  );
}
