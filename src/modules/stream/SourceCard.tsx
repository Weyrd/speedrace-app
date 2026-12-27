import { Button } from "../../components/ui/button";
import { cn } from "../../lib/utils";

export function SourceCard({
  selected,
  label,
  sub,
  onSelect,
  children,
}: {
  selected: boolean;
  label: string;
  sub?: string;
  onSelect: () => void;
  children: React.ReactNode;
}) {
  return (
    <Button
      variant="ghost"
      onClick={onSelect}
      aria-pressed={selected}
      className="group flex min-h-0 w-full min-w-0 flex-col items-stretch justify-start gap-2 p-0 text-left whitespace-normal hover:bg-transparent"
    >
      <div
        className={cn(
          "aspect-video w-full shrink-0 overflow-hidden rounded-sm bg-sdr-surface-darker",
          selected
            ? "ring-2 ring-sdr-accent"
            : "group-hover:ring-2 group-hover:ring-sdr-edge",
        )}
      >
        {children}
      </div>
      <span className="flex min-w-0 flex-col">
        <span
          title={label}
          className={cn(
            "truncate text-sm",
            selected
              ? "font-semibold text-sdr-text-primary"
              : "font-medium text-sdr-text-muted group-hover:text-sdr-text-primary",
          )}
        >
          {label}
        </span>
        {sub && (
          <span className="truncate text-xs font-medium text-sdr-text-subtle">
            {sub}
          </span>
        )}
      </span>
    </Button>
  );
}
