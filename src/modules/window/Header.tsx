import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Settings, ExternalLink, Clock, Loader2 } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button } from "../../components/ui/button";
import { Tooltip } from "../../components/ui/Tooltip";
import { measureClock } from "../../core/commands";
import { secondClock, useNow } from "../../hooks/useNow";
import { formatOffset } from "../../lib/formatTime";
import { webUrls } from "../../lib/webUrls";
import {
  ConnectionStatus,
  ScreenName,
  type AppView,
  type Screen,
} from "../../models/AppView";
import { SettingsPanel } from "../settings/SettingsPanel";

const CLOCK_RESYNC_COOLDOWN_MS = 60_000;
const CLOCK_OFFSET_BAD_MS = 250;

const DOT_COLORS: Record<ConnectionStatus, string> = {
  [ConnectionStatus.Connected]: "bg-green",
  [ConnectionStatus.Connecting]: "bg-accent animate-pulse",
  [ConnectionStatus.Disconnected]: "bg-red",
};

function webLinkUrl(screen: Screen): string | null {
  if (screen.name === ScreenName.Race) return webUrls.lobby(screen.code);
  if (screen.name === ScreenName.Training)
    return webUrls.training(screen.session_id);
  return null;
}

export function Header({ view }: { view: AppView }) {
  const { username, clock, screen, settings, encoders } = view;
  const { t: tCommon } = useTranslation("common");
  const { t: tApp } = useTranslation("app");
  const { t: tSettings } = useTranslation("settings");
  const [settingsOpen, setSettingsOpen] = useState(false);

  const cooldownEndMs = (clock.measured_at_ms ?? 0) + CLOCK_RESYNC_COOLDOWN_MS;
  const now = useNow(secondClock, Date.now() < cooldownEndMs);
  const remainingMs = Math.max(0, cooldownEndMs - now);
  const onCooldown = remainingMs > 0;
  const isMeasured = clock.measured_at_ms !== null;
  const offset = formatOffset(clock.offset_ms);
  const clockBad =
    isMeasured && Math.abs(clock.offset_ms) > CLOCK_OFFSET_BAD_MS;

  const connection =
    username === null ? ConnectionStatus.Disconnected : view.connection;
  const webUrl = webLinkUrl(screen);
  const webLabel =
    screen.name === ScreenName.Training
      ? tApp("header.open_training")
      : tApp("header.open_lobby");

  return (
    <div className="px-4 py-3 flex items-center justify-between">
      <span className="flex items-center gap-1.5">
        <span className={`w-2 h-2 rounded-full ${DOT_COLORS[connection]}`} />
        <span className="text-xs font-mono tracking-wide text-muted">
          {username ?? tCommon("not_logged")}
        </span>
      </span>

      <span className="flex items-center gap-1">
        <Tooltip
          content={
            clock.measuring
              ? tApp("header.clock_syncing")
              : onCooldown
                ? tApp("header.clock_cooldown", {
                    offset,
                    seconds: Math.ceil(remainingMs / 1000),
                  })
                : isMeasured
                  ? tApp("header.clock_synced", { offset })
                  : tApp("header.clock_unknown")
          }
          side="bottom"
        >
          <Button
            variant="ghost"
            size="icon"
            onClick={() => void measureClock()}
            disabled={clock.measuring || onCooldown}
            aria-label={tApp("header.clock_syncing")}
          >
            {clock.measuring ? (
              <Loader2 size={14} className="animate-spin" />
            ) : (
              <Clock size={14} className={clockBad ? "text-red" : undefined} />
            )}
          </Button>
        </Tooltip>

        {webUrl && (
          <Tooltip content={webLabel} side="bottom">
            <Button
              variant="ghost"
              size="icon"
              onClick={() => void openUrl(webUrl)}
              aria-label={webLabel}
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
            disabled={username === null}
            aria-label={tSettings("tooltip")}
          >
            <Settings size={14} />
          </Button>
        </Tooltip>
      </span>

      {settingsOpen && (
        <SettingsPanel
          settings={settings}
          encoders={encoders}
          onClose={() => setSettingsOpen(false)}
        />
      )}
    </div>
  );
}
