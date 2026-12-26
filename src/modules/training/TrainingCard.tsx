import { useTranslation } from "react-i18next";
import { AutosplitterIcon, LiveSplitIcon } from "../../components/SourceIcons";
import { TrainingSource, type TrainingView } from "../../models/Training";

export function TrainingCard({ training }: { training: TrainingView }) {
  const { t } = useTranslation("app");
  return (
    <div className="border border-border rounded-sm bg-bg1 px-3.5 py-3 flex flex-col gap-1.5">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2 text-2xs font-mono tracking-wider uppercase text-dim">
          <span>{t("training.title")}</span>
          <span>
            {t("training.attempt", { number: training.attempt_number })}
          </span>
        </div>
        {training.source === TrainingSource.Autosplitter && (
          <AutosplitterIcon />
        )}
        {training.source === TrainingSource.LiveSplit && <LiveSplitIcon />}
      </div>
      <span className="text-base font-bold font-mono tracking-wide text-text leading-tight">
        {training.game_name}
      </span>
      <span className="text-2xs font-mono tracking-wide text-dim">
        {training.category_name.join(" · ")}
      </span>
    </div>
  );
}
