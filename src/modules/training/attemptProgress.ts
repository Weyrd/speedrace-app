import type { SplitProgress } from "../../components/SplitList";
import type { AttemptView } from "../../models/Training";

export function attemptProgress({
  splits,
  started_at_ms,
}: AttemptView): SplitProgress {
  const ends = [0, ...splits];
  const last = ends[splits.length];
  return {
    times: splits.map((end, index) => {
      const start = ends[index];
      return end === null || start === null ? null : end - start;
    }),
    currentIndex: splits.length,
    currentSinceMs: last === null ? null : started_at_ms + last,
  };
}
