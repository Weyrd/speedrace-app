import { Info } from "lucide-react";
import { Tooltip } from "./Tooltip";

export function InfoTip({ content }: { content: string }) {
  return (
    <Tooltip content={content} side="top">
      <Info
        aria-label={content}
        className="size-4 shrink-0 text-sdr-text-subtle"
      />
    </Tooltip>
  );
}
