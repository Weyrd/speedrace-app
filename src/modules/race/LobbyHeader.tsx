import { TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { AutosplitterIcon, LiveSplitIcon } from "../../components/SourceIcons";
import { Tooltip } from "../../components/ui/Tooltip";
import type { RaceView } from "../../models/Race";

export function LobbyHeader({
  race,
  live = false,
  earlyStart,
}: {
  race: RaceView;
  live?: boolean;
  earlyStart: boolean;
}) {
  const { t } = useTranslation("app");
  const { code, autosplit } = race;
  const dash = code.indexOf("-");
  const codePrefix = dash >= 0 ? code.slice(0, dash) : code;
  const codeSuffix = dash >= 0 ? code.slice(dash) : "";

  return (
    <div className="border border-border rounded-sm bg-bg1 px-3.5 py-3 flex flex-col gap-1.5">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          {live ? (
            <span className="text-2xs font-mono tracking-wider uppercase text-red font-bold">
              LIVE
            </span>
          ) : (
            <span className="text-2xs font-mono tracking-wider uppercase text-dim">
              {t("stream.lobby")}
            </span>
          )}
          <span className="text-2xs font-mono tracking-wider">
            <span className="text-dim">{codePrefix}</span>
            <span className="font-medium text-accent">{codeSuffix}</span>
          </span>
        </div>

        <div className="flex items-center gap-2">
          {autosplit.autosplitter && <AutosplitterIcon />}
          {autosplit.livesplit && <LiveSplitIcon />}
          {earlyStart && (
            <Tooltip content={t("autosplit.early_start_tooltip")} side="top">
              <TriangleAlert className="w-3.5 h-3.5 text-red" />
            </Tooltip>
          )}
          {!autosplit.names_match && (
            <Tooltip
              content={t("autosplit.splits_mismatch_tooltip")}
              side="top"
            >
              <TriangleAlert className="w-3.5 h-3.5 text-red" />
            </Tooltip>
          )}
        </div>
      </div>

      <span className="text-base font-bold font-mono tracking-wide text-text leading-tight">
        {race.game_name}
      </span>

      {race.category_name.length > 0 && (
        <span className="text-2xs font-mono tracking-wide text-dim">
          {race.category_name.join(" · ")}
        </span>
      )}
    </div>
  );
}
