import { listen } from "@tauri-apps/api/event";

import type { AppView } from "../models/AppView";
import type { PreviewEvent } from "../models/Stream";
import { logError } from "./commands";

function on<T>(event: string, callback: (payload: T) => void) {
  const listening = listen<T>(event, ({ payload }) => callback(payload));
  listening.catch((e) => logError(`${event} not listened to: ${e}`));
  const stop = () => {
    void listening.then((unlisten) => unlisten());
  };
  return { listening, stop };
}

export const onView = (callback: (view: AppView) => void) =>
  on("app:view", callback);

export const onPreview = (callback: (event: PreviewEvent) => void) =>
  on("stream:preview", callback);

export const onTrayHint = (callback: () => void) =>
  on("window:tray_hint", callback);
