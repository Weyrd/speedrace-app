import { useState } from "react";
import { Check, Copy, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/ui/button";
import { Tooltip } from "../../components/ui/Tooltip";
import { debugReport, logError } from "../../core/commands";
import { tryCatch } from "../../lib/tryCatch";
import { cn } from "../../lib/utils";

const CopyState = {
  Idle: "idle",
  Copied: "copied",
  Error: "error",
} as const;
type CopyState = (typeof CopyState)[keyof typeof CopyState];

export function CopyLogsButton({ className }: { className?: string }) {
  const { t } = useTranslation("app");
  const [state, setState] = useState<CopyState>(CopyState.Idle);

  const handleClick = async (e: React.MouseEvent) => {
    e.stopPropagation();
    const { data: report, error } = await tryCatch(debugReport());
    if (error || report === null) {
      void logError(`debug report: ${error}`);
      setState(CopyState.Error);
      setTimeout(() => setState(CopyState.Idle), 1500);
      return;
    }
    const { error: clipboardError } = await tryCatch(
      navigator.clipboard.writeText(report),
    );
    setState(clipboardError ? CopyState.Error : CopyState.Copied);
    setTimeout(() => setState(CopyState.Idle), 1500);
  };

  const Icon =
    state === CopyState.Copied ? Check : state === CopyState.Error ? X : Copy;

  return (
    <span className={cn("flex", className)}>
      <Tooltip content={t("stream.copy_logs")}>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          onClick={(e) => void handleClick(e)}
          aria-label={t("stream.copy_logs")}
          className="bg-sdr-surface-darker/80 text-sdr-text-muted hover:bg-sdr-surface-darker hover:text-sdr-text-primary"
        >
          <Icon className="size-4" />
        </Button>
      </Tooltip>
    </span>
  );
}
