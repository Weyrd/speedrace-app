import { useState, type ReactNode } from "react";
import { CloudOff, Hourglass, Loader2, RotateCcw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/ui/button";
import { endTraining, resetAttempt } from "../../core/commands";
import { TrainingStatus, type TrainingView } from "../../models/Training";
import { EndTrainingModal } from "./EndTrainingModal";
import { TrainingCard } from "./TrainingCard";
import { TrainingRun } from "./TrainingRun";

export function Training({ training }: { training: TrainingView }) {
  const { t } = useTranslation("app");
  const [confirming, setConfirming] = useState(false);

  const running = training.attempt !== null && !training.attempt.finished;

  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto pb-4">
      <TrainingCard training={training} />
      <Body training={training} />
      <div className="mt-auto flex shrink-0 flex-col gap-3 px-5">
        {training.pending_count > 0 && (
          <p className="flex items-center justify-center gap-2 text-sm text-sdr-text-muted tabular-nums">
            <CloudOff className="size-4 text-sdr-text-subtle" />
            {t("training.pending", { count: training.pending_count })}
          </p>
        )}
        <div className="flex gap-2">
          {training.status === TrainingStatus.Ready && (
            <Button
              variant="focus"
              size="lg"
              onClick={() => void resetAttempt()}
              disabled={!running}
              className="flex-1"
            >
              <RotateCcw className="size-4" />
              {t("training.reset")}
            </Button>
          )}
          <Button
            variant="default"
            size="lg"
            onClick={() => (running ? setConfirming(true) : void endTraining())}
            className="flex-1"
          >
            {t("training.end")}
          </Button>
        </div>
      </div>
      {confirming && (
        <EndTrainingModal
          onConfirm={() => void endTraining()}
          onCancel={() => setConfirming(false)}
        />
      )}
    </div>
  );
}

function Body({ training }: { training: TrainingView }) {
  const { t } = useTranslation("app");
  switch (training.status) {
    case TrainingStatus.Loading:
      return (
        <Waiting
          icon={
            <Loader2 className="size-8 animate-spin text-sdr-text-subtle" />
          }
          title={t("training.loading")}
        />
      );
    case TrainingStatus.NoSource:
      return (
        <Waiting
          icon={<Hourglass className="size-8 text-sdr-text-subtle" />}
          title={t("training.no_source")}
        />
      );
    case TrainingStatus.Ready:
      return <TrainingRun training={training} />;
  }
}

function Waiting({ icon, title }: { icon: ReactNode; title: string }) {
  return (
    <div
      role="status"
      className="flex flex-1 flex-col items-center justify-center gap-3 px-5 text-center"
    >
      {icon}
      <p className="text-sm font-semibold text-sdr-text-muted">{title}</p>
    </div>
  );
}
