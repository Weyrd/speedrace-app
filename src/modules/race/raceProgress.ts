import type { SplitProgress } from "../../components/SplitList";

export function raceProgress(
  splits: (number | null)[],
  startedAtMs: number,
): SplitProgress {
  let currentIndex = 0;
  let previousMs = 0;
  const times = splits.map((endMs, index) => {
    if (endMs === null) return null;
    const time = endMs - previousMs;
    currentIndex = index + 1;
    previousMs = endMs;
    return time;
  });
  return { times, currentIndex, currentSinceMs: startedAtMs + previousMs };
}
