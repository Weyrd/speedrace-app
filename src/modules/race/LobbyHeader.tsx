import { Radio, RotateCcw, TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { GameTitle } from "../../components/GameTitle";
import { AutosplitterIcon, LiveSplitIcon } from "../../components/SourceIcons";
import { Button } from "../../components/ui/button";
import { Tooltip } from "../../components/ui/Tooltip";
import { resetTimer } from "../../core/commands";
import { RaceType, type RaceView } from "../../models/Race";

const RACE_TYPE_LABEL = {
  [RaceType.Casual]: { key: "race.type_casual", color: "text-sdr-green" },
  [RaceType.Ranked]: { key: "race.type_ranked", color: "text-sdr-gold" },
  [RaceType.Bingo]: { key: "race.type_bingo", color: "text-sdr-blue" },
} as const;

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
  const { code, race_type: raceType, autosplit } = race;
  const dash = code.indexOf("-");
  const codePrefix = dash >= 0 ? code.slice(0, dash) : code;
  const codeSuffix = dash >= 0 ? code.slice(dash) : "";

  return (
    <div className="flex shrink-0 flex-col gap-1 bg-sdr-edge px-5 py-3">
      <div className="flex items-center gap-3 text-xs font-semibold tracking-wider uppercase tabular-nums">
        {live ? (
          <span className="flex items-center gap-1 text-sdr-danger">
            <Radio className="size-4" />
            LIVE
          </span>
        ) : (
          <span className="text-sdr-text-muted">{t("stream.lobby")}</span>
        )}
        <span className={RACE_TYPE_LABEL[raceType].color}>
          {t(RACE_TYPE_LABEL[raceType].key)}
        </span>
        <span>
          <span className="text-sdr-text-muted">#{codePrefix}</span>
          <span className="text-sdr-accent">{codeSuffix}</span>
        </span>
        <span className="ml-auto flex">
          <div className="flex shrink-0 items-center gap-3">
            {(autosplit.autosplitter || autosplit.autosplitter_failed) && (
              <AutosplitterIcon failed={!autosplit.autosplitter} />
            )}
            {autosplit.livesplit && <LiveSplitIcon />}
            {earlyStart && (
              <Tooltip content={t("autosplit.early_start_tooltip")} side="top">
                <Button
                  variant="ghost"
                  size="tag"
                  onClick={() => void resetTimer(race.lobby_id)}
                  className="text-sdr-danger hover:text-sdr-danger"
                >
                  <RotateCcw className="size-4" />
                  {t("autosplit.reset_timer")}
                </Button>
              </Tooltip>
            )}
            {!autosplit.names_match && (
              <Tooltip
                content={t("autosplit.splits_mismatch_tooltip")}
                side="top"
              >
                <TriangleAlert className="size-4 text-sdr-danger" />
              </Tooltip>
            )}
          </div>
        </span>
      </div>
      <GameTitle gameName={race.game_name} categories={race.category_name} />
    </div>
  );
}
