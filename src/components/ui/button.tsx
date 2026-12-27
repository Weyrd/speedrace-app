import type { ComponentProps } from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "../../lib/utils";

const focus =
  "bg-sdr-accent font-semibold text-sdr-on-accent hover:bg-sdr-accent-hover";
const ready =
  "font-semibold bg-sdr-green text-sdr-on-accent hover:bg-sdr-green/90";
const danger =
  "font-semibold bg-sdr-danger/10 text-sdr-danger hover:bg-sdr-danger/20";

const buttonVariants = cva(
  "inline-flex shrink-0 items-center justify-center gap-2 rounded-sm text-sm font-medium whitespace-nowrap transition-all cursor-pointer outline-none focus-visible:ring-3 focus-visible:ring-sdr-accent/50 disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
  {
    variants: {
      variant: {
        default:
          "bg-sdr-surface-card font-semibold text-sdr-text-primary hover:bg-sdr-surface-darker",
        darker:
          "bg-sdr-surface-darker font-semibold text-sdr-text-primary hover:bg-sdr-surface-darker/50",
        outline:
          "border border-sdr-edge-tooltip bg-sdr-surface-page font-semibold text-sdr-text-primary hover:bg-sdr-edge",
        ghost:
          "hover:bg-sdr-surface-page hover:text-sdr-text-primary rounded-sm",
        focus,
        primary: focus,
        ready,
        success: ready,
        finish: ready,
        "ready-off":
          "font-semibold bg-sdr-green/15 text-sdr-green hover:bg-sdr-green/25",
        danger,
        forfeit: danger,
        warn: "font-semibold bg-sdr-gold/15 text-sdr-gold hover:bg-sdr-gold/25",
        destructive:
          "bg-sdr-danger-soft text-sdr-on-accent hover:bg-sdr-danger-soft/80 focus-visible:ring-sdr-danger/20",
      },
      size: {
        default: "min-h-11 px-4 py-2 has-[>svg]:px-3",
        sm: "min-h-8 gap-1.5 px-3 has-[>svg]:px-2.5",
        lg: "min-h-12 px-4 py-2",
        icon: "size-8",
        tag: "h-6 gap-1 px-2 text-xs has-[>svg]:px-1.5 [&_svg:not([class*='size-'])]:size-3",
      },
    },
    defaultVariants: {
      variant: "outline",
      size: "default",
    },
  },
);

export function Button({
  className,
  variant,
  size,
  ...props
}: ComponentProps<"button"> & VariantProps<typeof buttonVariants>) {
  return (
    <button
      data-slot="button"
      className={cn(buttonVariants({ variant, size, className }))}
      {...props}
    />
  );
}
