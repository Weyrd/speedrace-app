import { MonitorCheck } from "lucide-react";
import { useTranslation } from "react-i18next";
import livesplitIcon from "../assets/livesplit.svg";
import { TrainingSource, type TrainingState } from "../types";
import { Tooltip } from "./ui/Tooltip";

export function TrainingCard({ training }: { training: TrainingState }) {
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
          <Tooltip content={t("autosplit.wasm_connected_tooltip")} side="top">
            <MonitorCheck className="w-3.5 h-3.5 text-green" />
          </Tooltip>
        )}
        {training.source === TrainingSource.LiveSplit && (
          <Tooltip
            content={t("autosplit.livesplit_connected_tooltip")}
            side="top"
          >
            <img src={livesplitIcon} alt="LiveSplit" className="w-3.5 h-3.5" />
          </Tooltip>
        )}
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
