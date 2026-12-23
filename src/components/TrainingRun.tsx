import { useTranslation } from "react-i18next";
import { useNow } from "../hooks/useNow";
import { rafClock } from "../lib/clockStore";
import { formatTime } from "../lib/formatTime";
import { cn } from "../lib/utils";
import type { TrainingAttempt } from "../types";
import { SplitList } from "./ui/SplitList";

export function TrainingRun({ attempt }: { attempt: TrainingAttempt | null }) {
  const { t } = useTranslation("app");
  const finished = attempt?.finished ?? false;
  const now = useNow(attempt !== null && !finished, rafClock);
  const splits = attempt?.splits ?? [];
  const lastSplit = splits.length > 0 ? splits[splits.length - 1] : 0;
  const elapsed = finished
    ? (lastSplit ?? 0)
    : Math.max(0, now - (attempt?.started_at_ms ?? now));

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
          {formatTime(elapsed)}
        </span>
      </div>
      <SplitList
        currentIndex={attempt?.splits.length}
        completedTimes={splits.map((end, index) => {
          const start = index === 0 ? 0 : splits[index - 1];
          return end === null || start === null ? null : end - start;
        })}
        raceElapsedMs={elapsed}
        currentSegmentStartMs={lastSplit}
      />
    </>
  );
}
