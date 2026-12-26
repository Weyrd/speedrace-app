import { queryOptions } from "@tanstack/react-query";
import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import type { Update } from "@tauri-apps/plugin-updater";
import { logError } from "../../core/commands";
import { tryCatch } from "../../lib/tryCatch";

const CHECK_INTERVAL_MS = 30 * 60 * 1000;

async function checkForUpdate(): Promise<Update | null> {
  const { data, error } = await tryCatch(check());
  if (error) {
    void logError(`update check: ${error}`);
    throw error;
  }
  return data;
}

export const updateQuery = queryOptions({
  queryKey: ["update"],
  queryFn: checkForUpdate,
  staleTime: Infinity,
  refetchInterval: CHECK_INTERVAL_MS,
  refetchIntervalInBackground: true,
  networkMode: "always",
});

export async function installUpdate(update: Update): Promise<void> {
  await update.downloadAndInstall();
  await relaunch();
}
