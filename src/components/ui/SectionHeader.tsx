import type { LucideIcon } from "lucide-react";
import { InfoTip } from "./InfoTip";

export function SectionHeader({
  icon: Icon,
  label,
  info,
}: {
  icon: LucideIcon;
  label: string;
  info?: string;
}) {
  return (
    <h2 className="flex items-center gap-2 font-display text-base font-bold text-sdr-text-primary uppercase">
      <Icon className="size-4 shrink-0 text-sdr-text-muted" />
      {label}
      {info && <InfoTip content={info} />}
    </h2>
  );
}
