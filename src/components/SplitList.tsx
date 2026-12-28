import { useCallback } from "react";
import { formatTime } from "../lib/formatTime";
import {
  groupSegments,
  hasSubsplitStructure,
  type SegmentSplit,
} from "../lib/subsplits";
import { ClockText } from "./ClockText";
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
  const scrollToRow = useCallback((row: HTMLDivElement | null) => {
    const list = row?.offsetParent;
    if (!row || !list) return;
    list.scrollTo({
      top: row.offsetTop - (list.clientHeight - row.offsetHeight) / 2,
      behavior: "smooth",
    });
  }, []);

  if (segments.length === 0) return null;

  const isRacing = progress !== undefined;
  const grouped = hasSubsplitStructure(segments);
  const sections = groupSegments(segments);

  const renderRow = (split: SegmentSplit, inSection: boolean) => {
    const i = split.index;
    const isActive = i === progress?.currentIndex;
    const isCompleted = progress !== undefined && i < progress.currentIndex;

    let timeDisplay: React.ReactNode = null;
    const completedTime = progress?.times[i];
    if (isCompleted && completedTime != null) {
      timeDisplay = <ClockText text={formatTime(completedTime)} />;
    } else if (isActive && progress.currentSinceMs !== null) {
      timeDisplay = <LiveTime sinceMs={progress.currentSinceMs} />;
    }

    return (
      <div
        key={i}
        ref={isActive ? scrollToRow : undefined}
        className={`flex shrink-0 items-center justify-between gap-3 rounded-sm border-l-2 px-3 py-1.5 ${isActive ? "border-sdr-accent bg-sdr-surface-card" : "border-transparent"}`}
      >
        <span
          className={`truncate text-sm ${inSection ? "pl-3" : ""} ${
            !isRacing
              ? "text-sdr-text-primary"
              : isActive
                ? "font-semibold text-sdr-text-primary"
                : isCompleted
                  ? "text-sdr-text-muted"
                  : "text-sdr-text-subtle"
          }`}
        >
          {split.label}
        </span>
        {timeDisplay !== null && (
          <span className="shrink-0 text-sm font-semibold text-sdr-text-primary tabular-nums">
            {timeDisplay}
          </span>
        )}
      </div>
    );
  };

  return (
    <div className="relative flex min-h-24 flex-1 flex-col gap-0.5 overflow-y-auto px-5">
      <div className="pointer-events-none sticky top-0 h-3 shrink-0 bg-linear-to-b from-sdr-surface-page to-transparent" />
      {sections.map((section, si) => {
        const named = grouped && section.name != null;
        return (
          <div key={si} className="flex shrink-0 flex-col gap-0.5">
            {named && (
              <span
                className={`px-3 pb-1 text-xs font-semibold tracking-wider text-sdr-text-subtle uppercase ${si > 0 ? "pt-3" : ""}`}
              >
                {section.name}
              </span>
            )}
            {section.splits.map((split) => renderRow(split, named))}
          </div>
        );
      })}
      <div className="pointer-events-none sticky bottom-0 h-8 shrink-0 bg-linear-to-t from-sdr-surface-page to-transparent" />
    </div>
  );
}
