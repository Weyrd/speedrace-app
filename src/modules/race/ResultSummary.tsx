import { useTranslation } from "react-i18next";
import { ClockText } from "../../components/ClockText";
import { formatTime } from "../../lib/formatTime";
import { cn } from "../../lib/utils";

export const RESULT_HERO_CLASS =
  "font-display text-7xl leading-none font-extrabold tabular-nums";
export const RESULT_PLACE_CLASS =
  "font-display text-2xl leading-tight font-extrabold tabular-nums uppercase";

export function ResultSummary({
  finished,
  position,
  timeMs,
}: {
  finished: boolean;
  position: number | null;
  timeMs: number | null;
}) {
  const { t } = useTranslation("app");

  const positionLabel = position
    ? t("race.position_ordinal" as "race.finish_position", {
        count: position,
        ordinal: true,
      })
    : null;

  return (
    <div className="flex flex-col items-center gap-3 text-center">
      {timeMs != null ? (
        <span
          className={cn(
            RESULT_HERO_CLASS,
            finished ? "text-sdr-text-primary" : "text-sdr-text-muted",
          )}
        >
          <ClockText text={formatTime(timeMs)} />
        </span>
      ) : (
        !finished && (
          <span className={cn(RESULT_HERO_CLASS, "text-sdr-danger")}>
            {t("race.status_dnf")}
          </span>
        )
      )}

      <div
        className={cn(
          "flex items-baseline justify-center gap-3 empty:hidden",
          RESULT_PLACE_CLASS,
        )}
      >
        {positionLabel && (
          <span
            className={
              !finished
                ? "text-sdr-text-muted"
                : position === 1
                  ? "text-sdr-gold"
                  : "text-sdr-text-primary"
            }
          >
            {positionLabel}
          </span>
        )}
        {finished && !positionLabel && (
          <span className="text-sdr-text-primary">
            {t("race.finished_title")}
          </span>
        )}
        {!finished && timeMs != null && (
          <span className="text-sdr-danger">{t("race.status_dnf")}</span>
        )}
      </div>
    </div>
  );
}
