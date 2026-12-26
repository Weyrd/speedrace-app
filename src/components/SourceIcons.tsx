import { MonitorCheck } from "lucide-react";
import { useTranslation } from "react-i18next";
import livesplitIcon from "../assets/livesplit.svg";
import { Tooltip } from "./ui/Tooltip";

export function AutosplitterIcon() {
  const { t } = useTranslation("app");
  return (
    <Tooltip content={t("autosplit.wasm_connected_tooltip")} side="top">
      <MonitorCheck className="w-3.5 h-3.5 text-green" />
    </Tooltip>
  );
}

export function LiveSplitIcon() {
  const { t } = useTranslation("app");
  return (
    <Tooltip content={t("autosplit.livesplit_connected_tooltip")} side="top">
      <img src={livesplitIcon} alt="LiveSplit" className="w-3.5 h-3.5" />
    </Tooltip>
  );
}
