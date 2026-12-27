import { useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { getVersion } from "@tauri-apps/api/app";
import { useTranslation } from "react-i18next";
import { Settings, ExternalLink, Clock, Loader2 } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button } from "../../components/ui/button";
import { Tooltip } from "../../components/ui/Tooltip";
import { measureClock } from "../../core/commands";
import { secondClock, useNow } from "../../hooks/useNow";
import { formatOffset } from "../../lib/formatTime";
import { cn } from "../../lib/utils";
import { webUrls } from "../../lib/webUrls";
import { ScreenName, type AppView } from "../../models/AppView";
import { SettingsPanel } from "../settings/SettingsPanel";

const CLOCK_RESYNC_COOLDOWN_MS = 60_000;
const CLOCK_OFFSET_BAD_MS = 250;

export function Header({
  view,
  actions,
}: {
  view: AppView;
  actions?: ReactNode;
}) {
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
  const clockDisabled = clock.measuring || onCooldown;
  const clockBad =
    isMeasured && Math.abs(clock.offset_ms) > CLOCK_OFFSET_BAD_MS;

  const { data: version } = useQuery({
    queryKey: ["app-version"],
    queryFn: getVersion,
    staleTime: Infinity,
  });

  const webLink =
    screen.name === ScreenName.Race
      ? { url: webUrls.lobby(screen.code), label: tApp("header.open_lobby") }
      : screen.name === ScreenName.Training
        ? {
            url: webUrls.training(screen.session_id),
            label: tApp("header.open_training"),
          }
        : null;

  return (
    <div className="grid h-12 shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-3 bg-sdr-surface-darker px-5">
      <span
        className={cn(
          "min-w-0 truncate text-sm font-semibold",
          username ? "text-sdr-text-primary" : "text-sdr-text-muted",
        )}
      >
        {username ?? tCommon("not_logged")}
      </span>

      <span className="text-xs text-sdr-text-subtle tabular-nums">
        v{version}
      </span>

      <span className="flex shrink-0 items-center justify-end gap-1">
        {actions}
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
            disabled={clockDisabled}
            aria-label={tApp("header.clock_syncing")}
          >
            {clock.measuring ? (
              <Loader2 className="size-4 animate-spin" />
            ) : (
              <Clock className={cn("size-4", clockBad && "text-sdr-danger")} />
            )}
          </Button>
        </Tooltip>

        {webLink && (
          <Tooltip content={webLink.label} side="bottom">
            <Button
              variant="ghost"
              size="icon"
              onClick={() => void openUrl(webLink.url)}
              aria-label={webLink.label}
            >
              <ExternalLink className="size-4" />
            </Button>
          </Tooltip>
        )}

        <Tooltip content={tSettings("tooltip")} side="bottom">
          <Button
            variant="ghost"
            size="icon"
            onClick={() => setSettingsOpen(true)}
            aria-label={tSettings("tooltip")}
          >
            <Settings className="size-4" />
          </Button>
        </Tooltip>
      </span>

      {settingsOpen && (
        <SettingsPanel
          username={username}
          settings={settings}
          encoders={encoders}
          finishSent={screen.name === ScreenName.Race && screen.finish_sent}
          onClose={() => setSettingsOpen(false)}
        />
      )}
    </div>
  );
}
