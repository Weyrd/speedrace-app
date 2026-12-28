import { ClockText } from "../../components/ClockText";
import { frameClock, useNow } from "../../hooks/useNow";
import { formatTime } from "../../lib/formatTime";

export function RaceClock({
  startedAtMs,
  hasSplits,
}: {
  startedAtMs: number;
  hasSplits: boolean;
}) {
  const elapsed = useNow(frameClock) - startedAtMs;
  const negative = elapsed < 0;
  return (
    <div
      className={`flex justify-center px-5 ${hasSplits ? "shrink-0" : "flex-1 items-center"}`}
    >
      <span
        className={`font-display text-6xl leading-none font-extrabold tabular-nums transition-colors ${negative ? "text-sdr-text-muted" : "text-sdr-text-primary"}`}
      >
        <ClockText
          text={(negative ? "-" : "") + formatTime(Math.abs(elapsed))}
        />
      </span>
    </div>
  );
}
