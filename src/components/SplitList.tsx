import { useRef, useLayoutEffect } from "react";
import { formatTime } from "../lib/formatTime";
import {
  groupSegments,
  hasSubsplitStructure,
  type SegmentSplit,
} from "../lib/subsplits";
import { LiveTime } from "./LiveTime";

export interface SplitProgress {
  times: (number | null)[];
  currentIndex: number;
  currentSinceMs: number | null;
}

export function SplitList({
  segments,
  progress,
}: {
  segments: string[];
  progress?: SplitProgress;
}) {
  const activeItemRef = useRef<HTMLDivElement>(null);
  const currentIndex = progress?.currentIndex;

  useLayoutEffect(() => {
    activeItemRef.current?.scrollIntoView({
      behavior: "smooth",
      block: "nearest",
    });
  }, [currentIndex]);

  if (segments.length === 0) return null;

  const grouped = hasSubsplitStructure(segments);
  const sections = groupSegments(segments);

  const renderRow = ({ index, label, isSubsplit }: SegmentSplit) => {
    const isActive = index === progress?.currentIndex;
    const isCompleted = progress !== undefined && index < progress.currentIndex;
    const time = progress?.times[index];

    return (
      <div
        key={index}
        ref={isActive ? activeItemRef : undefined}
        className={`flex items-center justify-between px-3 py-2 border-b border-border last:border-b-0 ${isActive ? "bg-bg2" : ""}`}
      >
        <span
          className={`text-xs font-mono tracking-wide truncate ${
            grouped && isSubsplit ? "pl-4" : ""
          } ${isActive ? "text-accent" : isCompleted ? "text-text" : "text-dim"}`}
        >
          {isActive ? "> " : "  "}
          {label}
        </span>
        {isCompleted && time != null && (
          <SplitTime>{formatTime(time)}</SplitTime>
        )}
        {isActive && progress.currentSinceMs !== null && (
          <SplitTime>
            <LiveTime sinceMs={progress.currentSinceMs} />
          </SplitTime>
        )}
      </div>
    );
  };

  return (
    <div className="flex flex-col overflow-y-auto max-h-[140px] border border-border rounded-sm">
      {sections.map((section, si) => (
        <div key={si} className="flex flex-col">
          {grouped && section.name && (
            <div className="px-3 py-1 bg-bg2/60 border-b border-border">
              <span className="text-2xs font-mono uppercase tracking-wider text-dim">
                {section.name}
              </span>
            </div>
          )}
          {section.splits.map(renderRow)}
        </div>
      ))}
    </div>
  );
}

function SplitTime({ children }: { children: React.ReactNode }) {
  return (
    <span className="text-xs font-mono text-text tracking-wide ml-3 shrink-0">
      {children}
    </span>
  );
}
