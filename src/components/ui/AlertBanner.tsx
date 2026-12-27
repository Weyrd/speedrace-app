import type { ReactNode } from "react";
import { TriangleAlert } from "lucide-react";
import { cn } from "../../lib/utils";

export const AlertTone = { Danger: "danger", Warn: "warn" } as const;
export type AlertTone = (typeof AlertTone)[keyof typeof AlertTone];

const TONE_CLASS: Record<AlertTone, { edge: string; icon: string }> = {
  [AlertTone.Danger]: { edge: "border-sdr-danger", icon: "text-sdr-danger" },
  [AlertTone.Warn]: { edge: "border-sdr-gold", icon: "text-sdr-gold" },
};

export function AlertBanner({
  tone = AlertTone.Danger,
  className,
  children,
}: {
  tone?: AlertTone;
  className?: string;
  children: ReactNode;
}) {
  return (
    <div
      role="alert"
      className={cn(
        "flex items-start gap-2 rounded-sm border-l-4 bg-sdr-surface-darker py-3 pr-4 pl-3",
        TONE_CLASS[tone].edge,
        className,
      )}
    >
      <TriangleAlert
        className={cn("mt-0.5 size-4 shrink-0", TONE_CLASS[tone].icon)}
        aria-hidden
      />
      <p className="m-0 text-sm text-sdr-text-primary">{children}</p>
    </div>
  );
}
