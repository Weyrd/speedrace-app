import { FolderOpen } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/ui/button";
import {
  abandonUpload,
  leaveResult,
  openReplayDir,
  retryUpload,
} from "../../core/commands";
import { formatTime } from "../../lib/formatTime";
import { PlayerStatus, UploadPhase, type ResultView } from "../../models/Race";
import { BingoResult } from "./BingoResult";

const UPLOAD_ACTIVE = new Set<UploadPhase>([
  UploadPhase.Preparing,
  UploadPhase.Uploading,
  UploadPhase.Processing,
]);

export function Finished({ race }: { race: ResultView }) {
  const { t } = useTranslation("app");
  const { result, upload, replay_saved: replaySaved } = race;

  const finished = result.player_status === PlayerStatus.Finished;
  const position = result.finish_position;

  const positionLabel = position
    ? t("race.position_ordinal" as "race.finish_position", {
        count: position,
        ordinal: true,
      })
    : null;

  const uploadActive = upload != null && UPLOAD_ACTIVE.has(upload.phase);
  const uploadPct =
    upload && upload.total_bytes > 0
      ? Math.min(100, (upload.sent_bytes / upload.total_bytes) * 100)
      : 0;
  const uploadRetryable =
    upload != null &&
    (upload.phase === UploadPhase.Failed ||
      upload.phase === UploadPhase.QuotaExhausted ||
      upload.phase === UploadPhase.Abandoned);

  return (
    <div className="h-full flex flex-col items-center justify-center gap-6 px-6 py-10">
      {result.bingo ? (
        <BingoResult bingo={result.bingo} />
      ) : (
        <>
          <div className="flex flex-col items-center gap-1">
            {finished && positionLabel ? (
              <>
                <span className="text-4xl font-bold font-mono tracking-wide text-text">
                  {positionLabel}
                </span>
                <span className="text-2xs text-dim font-mono tracking-wide">
                  {t("race.finish_position")}
                </span>
              </>
            ) : finished ? (
              <>
                <span className="text-4xl font-bold font-mono tracking-wide text-text">
                  {t("race.finished_title")}
                </span>
                <span className="text-2xs text-dim font-mono tracking-wide">
                  {t("race.finished_subtitle")}
                </span>
              </>
            ) : (
              <>
                <span className="text-4xl font-bold font-mono tracking-wide text-muted">
                  {positionLabel
                    ? `${t("race.status_dnf")} - ${positionLabel}`
                    : t("race.status_dnf")}
                </span>
                <span className="text-2xs text-dim font-mono tracking-wide">
                  {t("race.status_forfeited")}
                </span>
              </>
            )}
          </div>

          {result.finishing_time_ms != null && (
            <div className="flex flex-col items-center gap-1">
              <span
                className={`text-2xl font-bold font-mono tracking-wide ${finished ? "text-text" : "text-muted"}`}
              >
                {formatTime(result.finishing_time_ms)}
              </span>
              <span className="text-2xs text-dim font-mono tracking-wide">
                {t("race.finish_time")}
              </span>
            </div>
          )}

          <span
            className={`text-xs font-mono tracking-wider uppercase ${finished ? "text-green" : "text-red"}`}
          >
            {finished ? t("race.status_finished") : t("race.status_dnf")}
          </span>
        </>
      )}

      {upload && (
        <div className="flex w-full flex-col items-center gap-2">
          <span
            className={`text-2xs font-mono tracking-wide ${
              upload.phase === UploadPhase.Done
                ? "text-green"
                : uploadRetryable
                  ? "text-red"
                  : "text-dim"
            }`}
          >
            {t(`upload.${upload.phase}`)}
          </span>
          {upload.phase === UploadPhase.Uploading && (
            <div className="h-1.5 w-full rounded-sm bg-bg2 overflow-hidden">
              <div
                className="h-full rounded-sm bg-green transition-[width] duration-300"
                style={{ width: `${uploadPct}%` }}
              />
            </div>
          )}
          {uploadActive && (
            <>
              <span className="text-2xs font-mono tracking-wide text-dim">
                {t("upload.blocking")}
              </span>
              <Button
                variant="outline"
                onClick={() => void abandonUpload()}
                className="w-full py-2"
              >
                {t("upload.abandon")}
              </Button>
            </>
          )}
          {uploadRetryable && (
            <Button
              variant="outline"
              onClick={() => void retryUpload()}
              className="w-full py-2"
            >
              {t("upload.retry")}
            </Button>
          )}
        </div>
      )}

      {replaySaved && (
        <div className="mt-auto flex w-full flex-col items-center gap-2">
          <span className="text-2xs font-mono tracking-wide text-dim">
            {t("replay.saved")}
          </span>
          <Button
            variant="outline"
            onClick={() => void openReplayDir()}
            className="w-full py-3"
          >
            <FolderOpen size={14} />
            {t("replay.show_in_folder")}
          </Button>
        </div>
      )}

      <Button
        variant="outline"
        size="lg"
        onClick={() => void leaveResult()}
        disabled={uploadActive}
        className={`w-full ${replaySaved ? "" : "mt-auto"}`}
      >
        {t("race.new_race")}
      </Button>
    </div>
  );
}
