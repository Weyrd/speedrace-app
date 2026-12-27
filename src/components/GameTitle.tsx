import { Tooltip } from "./ui/Tooltip";

export function GameTitle({
  gameName,
  categories,
}: {
  gameName: string;
  categories: string[];
}) {
  const category = categories[categories.length - 1];

  return (
    <div className="flex min-w-0 items-baseline gap-3">
      <span className="min-w-0 truncate font-display text-2xl leading-tight font-extrabold text-sdr-text-primary uppercase">
        {gameName}
      </span>
      {category && (
        <span className="flex shrink-0">
          <Tooltip content={categories.join(" · ")} side="top">
            <span className="max-w-40 truncate text-sm font-semibold text-sdr-text-muted">
              {category}
            </span>
          </Tooltip>
        </span>
      )}
    </div>
  );
}
