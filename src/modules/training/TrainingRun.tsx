import { useTranslation } from "react-i18next";
import { LiveTime } from "../../components/LiveTime";
import { SplitList } from "../../components/SplitList";
import { formatTime } from "../../lib/formatTime";
import { cn } from "../../lib/utils";
import type { TrainingView } from "../../models/Training";
import { attemptProgress } from "./attemptProgress";

export function TrainingRun({ training }: { training: TrainingView }) {
  const { t } = useTranslation("app");
  const { attempt, segments } = training;
  const finished = attempt?.finished ?? false;

  return (
    <>
      <div className="flex flex-col items-center gap-2 py-6">
        <span
          role="status"
          className={cn(
            "text-xs font-mono tracking-wide text-muted",
            finished && "text-green",
          )}
        >
          {!attempt
            ? t("training.ready")
            : finished
              ? t("training.finished")
              : t("training.running")}
        </span>
        <span
          className={cn(
            "text-4xl font-bold font-mono tracking-wide text-text",
            !attempt && "text-dim",
          )}
        >
          {attempt && !finished ? (
            <LiveTime sinceMs={attempt.started_at_ms} />
          ) : (
            formatTime(attempt?.splits[attempt.splits.length - 1] ?? 0)
          )}
        </span>
      </div>
      <SplitList
        segments={segments}
        progress={attempt ? attemptProgress(attempt) : undefined}
      />
    </>
  );
}
