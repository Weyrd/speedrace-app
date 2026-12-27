import { useTranslation } from "react-i18next";
import { GameTitle } from "../../components/GameTitle";
import { AutosplitterIcon, LiveSplitIcon } from "../../components/SourceIcons";
import { TrainingSource, type TrainingView } from "../../models/Training";

export function TrainingCard({ training }: { training: TrainingView }) {
  const { t } = useTranslation("app");
  return (
    <div className="flex shrink-0 flex-col gap-1 bg-sdr-edge px-5 py-3">
      <div className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-3 text-xs font-semibold tracking-wider text-sdr-text-muted uppercase">
          <span>{t("training.title")}</span>
          <span className="tabular-nums">
            {t("training.attempt", { number: training.attempt_number })}
          </span>
        </div>
        {training.source === TrainingSource.Autosplitter && (
          <AutosplitterIcon />
        )}
        {training.source === TrainingSource.LiveSplit && <LiveSplitIcon />}
      </div>
      <GameTitle
        gameName={training.game_name}
        categories={training.category_name}
      />
    </div>
  );
}
