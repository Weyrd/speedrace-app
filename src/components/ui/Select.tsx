import type { ComponentProps } from "react";
import { cn } from "../../lib/utils";

export function Select({ className, ...props }: ComponentProps<"select">) {
  return (
    <select
      {...props}
      className={cn(
        "h-11 w-full min-w-0 cursor-pointer rounded-sm bg-sdr-surface-card px-3 text-sm font-medium text-sdr-text-primary outline-none focus-visible:ring-3 focus-visible:ring-sdr-accent/50 disabled:opacity-50",
        className,
      )}
    />
  );
}
