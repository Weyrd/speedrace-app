import { frameClock, useNow } from "../hooks/useNow";
import { formatTime } from "../lib/formatTime";
import { ClockText } from "./ClockText";

export function LiveTime({ sinceMs }: { sinceMs: number }) {
  return (
    <ClockText text={formatTime(Math.max(0, useNow(frameClock) - sinceMs))} />
  );
}
