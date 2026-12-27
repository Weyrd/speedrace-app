import type { ReactNode } from "react";
import { cn } from "../../lib/utils";
import { InfoTip } from "./InfoTip";

export function Field({
  label,
  info,
  className,
  children,
}: {
  label: string;
  info?: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <label className={cn("flex flex-col gap-1.5", className)}>
      <span className="flex items-center gap-2 text-xs font-semibold tracking-wider text-sdr-text-subtle uppercase">
        {label}
        {info && <InfoTip content={info} />}
      </span>
      {children}
    </label>
  );
}

export function Description({ children }: { children: ReactNode }) {
  return <p className="text-sm text-sdr-text-muted">{children}</p>;
}
