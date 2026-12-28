import { useTranslation } from "react-i18next";
import { ClockText } from "../../components/ClockText";
import { formatTime } from "../../lib/formatTime";
import { cn } from "../../lib/utils";
import {
  BingoOutcome,
  type BingoResult as BingoResultData,
} from "../../models/Race";
import { RESULT_HERO_CLASS, RESULT_PLACE_CLASS } from "./ResultSummary";

export function BingoResult({ bingo }: { bingo: BingoResultData }) {
  const { t } = useTranslation("app");
  const lost = bingo.outcome === BingoOutcome.Lost;

  return (
    <div className="flex flex-col items-center gap-3 text-center">
      <span
        className={cn(
          RESULT_HERO_CLASS,
          lost ? "text-sdr-text-muted" : "text-sdr-text-primary",
        )}
      >
        <ClockText text={formatTime(bingo.duration_ms)} />
      </span>

      <span
        className={cn(
          RESULT_PLACE_CLASS,
          bingo.outcome === BingoOutcome.Won
            ? "text-sdr-gold"
            : lost
              ? "text-sdr-text-muted"
              : "text-sdr-text-primary",
        )}
      >
        {t(`bingo.${bingo.outcome}`)}
      </span>

      <span className="text-sm text-sdr-text-muted tabular-nums">
        {bingo.claimed_squares}/{bingo.total_squares} {t("bingo.squares")}
      </span>

      {lost && bingo.winners.length > 0 && (
        <span className="text-sm wrap-break-word text-sdr-text-muted">
          {t("bingo.won_by", { names: bingo.winners.join(", ") })}
        </span>
      )}
    </div>
  );
}
