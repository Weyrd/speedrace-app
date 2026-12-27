import type { ReactNode } from "react";
import { Tooltip as RadixTooltip } from "radix-ui";

interface TooltipProps {
  content: string;
  children: ReactNode;
  side?: "top" | "bottom";
}

export function Tooltip({ content, children, side = "bottom" }: TooltipProps) {
  return (
    <RadixTooltip.Root>
      <RadixTooltip.Trigger asChild>
        <span className="inline-flex">{children}</span>
      </RadixTooltip.Trigger>
      <RadixTooltip.Portal>
        <RadixTooltip.Content
          side={side}
          sideOffset={4}
          collisionPadding={8}
          className="z-tooltip pointer-events-none w-max max-w-72 rounded-sm border border-sdr-edge-tooltip bg-sdr-surface-card px-3 py-1.5 text-xs text-balance wrap-break-word whitespace-pre-line text-sdr-text-primary shadow-md"
        >
          {content}
          <RadixTooltip.Arrow className="fill-sdr-edge-tooltip" />
        </RadixTooltip.Content>
      </RadixTooltip.Portal>
    </RadixTooltip.Root>
  );
}
