import { useSyncExternalStore } from "react";

interface ClockStore {
  subscribe(onTick: () => void): () => void;
  getNow(): number;
}

function createClock(schedule: (tick: () => void) => () => void): ClockStore {
  let now = Date.now();
  const listeners = new Set<() => void>();
  let stop: (() => void) | undefined;

  function tick() {
    now = Date.now();
    listeners.forEach((listener) => listener());
  }

  return {
    subscribe(onTick) {
      listeners.add(onTick);
      if (listeners.size === 1) {
        now = Date.now();
        stop = schedule(tick);
      }
      return () => {
        listeners.delete(onTick);
        if (listeners.size === 0) stop?.();
      };
    },
    getNow: () => now,
  };
}

export const secondClock = createClock((tick) => {
  const id = setInterval(tick, 1000);
  return () => clearInterval(id);
});

export const frameClock = createClock((tick) => {
  let id = requestAnimationFrame(function loop() {
    tick();
    id = requestAnimationFrame(loop);
  });
  return () => cancelAnimationFrame(id);
});

const subscribeNever = () => () => {};

export function useNow(clock: ClockStore, enabled = true): number {
  return useSyncExternalStore(
    enabled ? clock.subscribe : subscribeNever,
    clock.getNow,
  );
}

export function useIsPast(atMs: number): boolean {
  return useSyncExternalStore(
    frameClock.subscribe,
    () => frameClock.getNow() >= atMs,
  );
}
