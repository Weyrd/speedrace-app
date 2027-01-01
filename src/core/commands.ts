import { invoke } from "@tauri-apps/api/core";

import type { AppView } from "../models/AppView";
import type { Settings } from "../models/Settings";
import type { CaptureSource, MonitorInfo, WindowInfo } from "../models/Stream";

export const getView = () => invoke<AppView>("get_view");

export const login = () => invoke<void>("login");

export const logout = () => invoke<void>("logout");

export const retryConnection = () => invoke<void>("retry_connection");

export const publish = (lobbyId: string) =>
  invoke<void>("publish", { lobbyId });

export const stopStream = (lobbyId: string) =>
  invoke<void>("stop_stream", { lobbyId });

export const finish = (lobbyId: string) => invoke<void>("finish", { lobbyId });

export const resetTimer = (lobbyId: string) =>
  invoke<void>("reset_timer", { lobbyId });

export const forfeit = (lobbyId: string) =>
  invoke<void>("forfeit", { lobbyId });

export const leaveResult = () => invoke<void>("leave_result");

export const abandonUpload = (lobbyId: string) =>
  invoke<void>("abandon_upload", { lobbyId });

export const retryUpload = (lobbyId: string) =>
  invoke<void>("retry_upload", { lobbyId });

export const resetAttempt = () => invoke<void>("reset_attempt");

export const endTraining = () => invoke<void>("end_training");

export const measureClock = () => invoke<void>("measure_clock");

export const setSettings = (settings: Settings) =>
  invoke<void>("set_settings", { settings });

export const pauseShortcut = (paused: boolean) =>
  invoke<void>("pause_shortcut", { paused });

export const setSource = (source: CaptureSource) =>
  invoke<void>("set_source", { source });

export const listMonitors = () => invoke<MonitorInfo[]>("list_monitors");

export const listWindows = () => invoke<WindowInfo[]>("list_windows");

export const captureSupported = () => invoke<boolean>("capture_supported");

export const monitorThumb = (index: number) =>
  invoke<string>("monitor_thumb", { index });

export const windowThumb = (hwnd: number) =>
  invoke<string>("window_thumb", { hwnd });

export const pickReplayDir = () => invoke<string | null>("pick_replay_dir");

export const openReplayDir = () => invoke<void>("open_replay_dir");

export const hideToTray = () => invoke<void>("hide_to_tray");

export const debugReport = () => invoke<string>("debug_report");

export const logError = (message: string) =>
  invoke<void>("log_error", { message });
