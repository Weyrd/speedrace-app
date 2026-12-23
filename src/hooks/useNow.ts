import { useSyncExternalStore } from "react";
import { createClockStore, type ClockStore } from "../lib/clockStore";

const secondClock = createClockStore((tick) => {
  const id = setInterval(tick, 1000);
  return () => clearInterval(id);
});

const subscribeNever = () => () => {};

export function useNow(
  enabled = true,
  clock: ClockStore = secondClock,
): number {
  return useSyncExternalStore(
    enabled ? clock.subscribe : subscribeNever,
    clock.getNow,
  );
}
