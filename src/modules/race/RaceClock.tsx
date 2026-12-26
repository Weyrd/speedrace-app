import { frameClock, useNow } from "../../hooks/useNow";
import { formatTime } from "../../lib/formatTime";

export function RaceClock({ startedAtMs }: { startedAtMs: number }) {
  const elapsed = useNow(frameClock) - startedAtMs;
  const negative = elapsed < 0;
  return (
    <div className="flex justify-center py-2">
      <span
        className={`text-4xl font-bold font-mono tracking-wide transition-colors ${negative ? "text-muted" : "text-text"}`}
      >
        {(negative ? "-" : "") + formatTime(Math.abs(elapsed))}
      </span>
    </div>
  );
}
