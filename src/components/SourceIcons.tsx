import { MonitorCheck } from "lucide-react";
import { useTranslation } from "react-i18next";
import livesplitIcon from "../assets/livesplit.svg";
import { Tooltip } from "./ui/Tooltip";

export function AutosplitterIcon({ failed = false }: { failed?: boolean }) {
  const { t } = useTranslation("app");
  return (
    <Tooltip
      content={
        failed
          ? t("autosplit.wasm_failed_tooltip")
          : t("autosplit.wasm_connected_tooltip")
      }
      side="top"
    >
      <MonitorCheck
        className={`size-4 ${failed ? "text-sdr-danger" : "text-sdr-green"}`}
      />
    </Tooltip>
  );
}

export function LiveSplitIcon() {
  const { t } = useTranslation("app");
  return (
    <Tooltip content={t("autosplit.livesplit_connected_tooltip")} side="top">
      <img src={livesplitIcon} alt="LiveSplit" className="size-4" />
    </Tooltip>
  );
}
