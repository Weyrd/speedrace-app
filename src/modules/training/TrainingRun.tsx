import { ClockText } from "../../components/ClockText";
import { LiveTime } from "../../components/LiveTime";
import { SplitList } from "../../components/SplitList";
import { formatTime } from "../../lib/formatTime";
import { cn } from "../../lib/utils";
import type { TrainingView } from "../../models/Training";
import { attemptProgress } from "./attemptProgress";

export function TrainingRun({ training }: { training: TrainingView }) {
  const { attempt, segments } = training;
  const finished = attempt?.finished ?? false;

  return (
    <>
      <div className="flex shrink-0 justify-center px-5">
        <span
          className={cn(
            "font-display text-6xl leading-none font-extrabold tabular-nums",
            !attempt
              ? "text-sdr-text-subtle"
              : finished
                ? "text-sdr-green"
                : "text-sdr-text-primary",
          )}
        >
          {attempt && !finished ? (
            <LiveTime sinceMs={attempt.started_at_ms} />
          ) : (
            <ClockText
              text={formatTime(attempt?.splits[attempt.splits.length - 1] ?? 0)}
            />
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
