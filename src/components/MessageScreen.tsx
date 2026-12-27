import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { cn } from "../lib/utils";

export const MessageTone = {
  Neutral: "neutral",
  Brand: "brand",
  Danger: "danger",
} as const;
export type MessageTone = (typeof MessageTone)[keyof typeof MessageTone];

const TONE_CLASS: Record<MessageTone, string> = {
  [MessageTone.Neutral]: "bg-sdr-surface-card text-sdr-text-muted",
  [MessageTone.Brand]: "bg-sdr-accent/10 text-sdr-accent",
  [MessageTone.Danger]: "bg-sdr-danger/10 text-sdr-danger",
};

type Visual = { icon: LucideIcon; tone: MessageTone } | { logo: string };

export function MessageScreen({
  title,
  description,
  children,
  ...visual
}: Visual & {
  title: ReactNode;
  description?: string;
  children: ReactNode;
}) {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-4 px-8 text-center">
      {"logo" in visual ? (
        <img src={visual.logo} alt="" className="size-16 shrink-0" />
      ) : (
        <span
          className={cn(
            "flex size-14 shrink-0 items-center justify-center rounded-sm",
            TONE_CLASS[visual.tone],
          )}
        >
          <visual.icon className="size-7" aria-hidden />
        </span>
      )}
      <h1 className="font-display text-2xl leading-tight font-extrabold text-sdr-text-primary uppercase">
        {title}
      </h1>
      {description && (
        <p className="text-sm whitespace-pre-line text-sdr-text-muted">
          {description}
        </p>
      )}
      <div className="mt-2 flex w-full flex-col items-center gap-4">
        {children}
      </div>
    </div>
  );
}
