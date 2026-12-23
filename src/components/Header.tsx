import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Settings, ExternalLink, Clock, Loader2 } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useAppState, Phase } from "../store";
import { WsStatus } from "../types";
import { Tooltip } from "./ui/Tooltip";
import SettingsPanel from "./SettingsPanel";
import { useClockOffset } from "../hooks/useClockOffset";
import { useNow } from "../hooks/useNow";
import { formatOffset } from "../lib/formatTime";
import { webUrls } from "../lib/webUrls";
import { Button } from "./ui/button";

const LOBBY_PHASES: ReadonlySet<string> = new Set([
  Phase.StreamSetup,
  Phase.WaitingForStart,
  Phase.RaceInProgress,
]);

const CLOCK_RESYNC_COOLDOWN_MS = 60_000;
const CLOCK_OFFSET_BAD_MS = 250;

export default function Header() {
  const state = useAppState();
  const { t: tCommon } = useTranslation("common");
  const { t: tApp } = useTranslation("app");
  const { t: tSettings } = useTranslation("settings");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const { offsetMs, syncedAt, isSynced, isSyncing, resync } = useClockOffset();

  const now = useNow(
    syncedAt != null && Date.now() < syncedAt + CLOCK_RESYNC_COOLDOWN_MS,
  );
  const remainingMs = syncedAt
    ? Math.max(0, syncedAt + CLOCK_RESYNC_COOLDOWN_MS - now)
    : 0;
  const onCooldown = remainingMs > 0;
  const clockDisabled = isSyncing || onCooldown;
  const clockBad = isSynced && Math.abs(offsetMs) > CLOCK_OFFSET_BAD_MS;

  const username = "user" in state ? state.user.username : null;
  const isAuthenticated = username != null;

  const wsStatus = "wsStatus" in state ? state.wsStatus : undefined;
  const dotColor =
    wsStatus === WsStatus.Connected
      ? "bg-green"
      : wsStatus === WsStatus.Connecting
        ? "bg-accent animate-pulse"
        : "bg-red";

  const hasLobby = LOBBY_PHASES.has(state.phase);
  const lobbyCode = hasLobby && "lobby" in state ? state.lobby.code : null;

  const webLink = lobbyCode
    ? { url: webUrls.lobby(lobbyCode), label: tApp("header.open_lobby") }
    : state.phase === Phase.Training
      ? {
          url: webUrls.training(state.training.session_id),
          label: tApp("header.open_training"),
        }
      : null;

  return (
    <div className="px-4 py-3 flex items-center justify-between">
      <span className="flex items-center gap-1.5">
        <span className={`w-2 h-2 rounded-full ${dotColor}`} />
        <span className="text-xs font-mono tracking-wide text-muted">
          {username ?? tCommon("not_logged")}
        </span>
      </span>

      <span className="flex items-center gap-1">
        <Tooltip
          content={
            isSyncing
              ? tApp("header.clock_syncing")
              : onCooldown
                ? tApp("header.clock_cooldown", {
                    offset: formatOffset(offsetMs),
                    seconds: Math.ceil(remainingMs / 1000),
                  })
                : isSynced
                  ? tApp("header.clock_synced", {
                      offset: formatOffset(offsetMs),
                    })
                  : tApp("header.clock_unknown")
          }
          side="bottom"
        >
          <Button
            variant="ghost"
            size="icon"
            onClick={() => resync()}
            disabled={clockDisabled}
            aria-label={tApp("header.clock_syncing")}
          >
            {isSyncing ? (
              <Loader2 size={14} className="animate-spin" />
            ) : (
              <Clock size={14} className={clockBad ? "text-red" : undefined} />
            )}
          </Button>
        </Tooltip>

        {webLink && (
          <Tooltip content={webLink.label} side="bottom">
            <Button
              variant="ghost"
              size="icon"
              onClick={() => openUrl(webLink.url)}
              aria-label={webLink.label}
            >
              <ExternalLink size={14} />
            </Button>
          </Tooltip>
        )}

        <Tooltip content={tSettings("tooltip")} side="bottom">
          <Button
            variant="ghost"
            size="icon"
            onClick={() => setSettingsOpen(true)}
            disabled={!isAuthenticated}
            aria-label={tSettings("tooltip")}
          >
            <Settings size={14} />
          </Button>
        </Tooltip>
      </span>

      {settingsOpen && <SettingsPanel onClose={() => setSettingsOpen(false)} />}
    </div>
  );
}
