import { frameClock, useNow } from "../hooks/useNow";
import { formatTime } from "../lib/formatTime";

export function LiveTime({ sinceMs }: { sinceMs: number }) {
  return formatTime(Math.max(0, useNow(frameClock) - sinceMs));
}
