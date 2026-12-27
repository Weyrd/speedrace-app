import { useState } from "react";
import { ExternalLink, FolderOpen, Loader2, RotateCw, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button } from "../../components/ui/button";
import { InfoTip } from "../../components/ui/InfoTip";
import { Tooltip } from "../../components/ui/Tooltip";
import {
  abandonUpload,
  leaveResult,
  openReplayDir,
  retryUpload,
} from "../../core/commands";
import { toast } from "../../lib/toast";
import { webUrls } from "../../lib/webUrls";
import {
  ForfeitCause,
  PlayerStatus,
  UploadPhase,
  type ResultView,
} from "../../models/Race";
import { AbandonUploadModal } from "./AbandonUploadModal";
import { BingoResult } from "./BingoResult";
import { ResultSummary } from "./ResultSummary";
import {
  isUploadActive,
  isUploadFailed,
  uploadPercent,
  uploadReasonKey,
  uploadStatusKey,
} from "./Uploads";

const CAUSE_KEYS = {
  [ForfeitCause.AdminForced]: "race.cause.admin_forced",
  [ForfeitCause.Disconnected]: "race.cause.disconnected",
  [ForfeitCause.StreamStopped]: "race.cause.stream_stopped",
  [ForfeitCause.AutosplitLost]: "race.cause.autosplit_lost",
  [ForfeitCause.SplitsInvalid]: "race.cause.splits_invalid",
  [ForfeitCause.Kicked]: "race.cause.kicked",
  [ForfeitCause.Expired]: "race.cause.expired",
} as const;

export function Finished({ race }: { race: ResultView }) {
  const { t } = useTranslation("app");
  const [confirmingAbandon, setConfirmingAbandon] = useState(false);

  const { result, upload, replay_saved: replaySaved } = race;

  const finished = result.player_status === PlayerStatus.Finished;
  const causeKey = !finished && result.cause ? CAUSE_KEYS[result.cause] : null;

  const uploadActive = upload != null && isUploadActive(upload.phase);
  const uploadPct = uploadPercent(upload);
  const uploadRetryable =
    upload != null &&
    (isUploadFailed(upload.phase) || upload.phase === UploadPhase.Abandoned);
  const uploadReason = upload && uploadReasonKey(upload.phase, upload.error);

  return (
    <div className="flex h-full flex-col gap-6 overflow-y-auto px-5 py-4">
      <div className="flex flex-1 flex-col justify-center gap-10">
        {result.bingo ? (
          <BingoResult bingo={result.bingo} />
        ) : (
          <div className="flex flex-col gap-4">
            <ResultSummary
              finished={finished}
              position={result.finish_position}
              timeMs={result.finishing_time_ms}
            />
            {causeKey && (
              <p
                role="status"
                className="text-center text-sm text-sdr-text-muted"
              >
                {t(causeKey)}
              </p>
            )}
          </div>
        )}

        {upload && (
          <div className="flex flex-col gap-3">
            <div className="flex items-center justify-between gap-3">
              <div className="flex min-w-0 items-center gap-2">
                {uploadActive && upload.phase !== UploadPhase.Uploading && (
                  <Loader2 className="size-4 shrink-0 animate-spin text-sdr-text-muted" />
                )}
                <span
                  className={`min-w-0 text-sm font-semibold ${
                    upload.phase === UploadPhase.Done
                      ? "text-sdr-green"
                      : uploadRetryable
                        ? "text-sdr-danger"
                        : "text-sdr-text-primary"
                  }`}
                >
                  {t(uploadStatusKey(upload.phase))}
                </span>
                {uploadActive && <InfoTip content={t("upload.blocking")} />}
              </div>
              {uploadActive && (
                <Tooltip content={t("upload.abandon")} side="top">
                  <Button
                    variant="ghost"
                    size="icon"
                    onClick={() => setConfirmingAbandon(true)}
                    aria-label={t("upload.abandon")}
                    className="hover:bg-sdr-surface-card"
                  >
                    <X className="size-4" />
                  </Button>
                </Tooltip>
              )}
              {uploadRetryable && (
                <Button
                  variant="default"
                  size="sm"
                  onClick={() =>
                    void retryUpload(upload.lobby_id).catch(() =>
                      toast.error(t("toast.upload_retry_failed")),
                    )
                  }
                >
                  <RotateCw className="size-4" />
                  {t("upload.retry")}
                </Button>
              )}
            </div>
            {uploadReason && (
              <p className="line-clamp-2 text-sm text-sdr-text-muted">
                {t(uploadReason)}
              </p>
            )}
            {upload.phase === UploadPhase.Uploading && (
              <div className="flex items-center gap-3">
                <div className="h-2 flex-1 overflow-hidden rounded-sm bg-sdr-surface-card">
                  <div
                    className="h-full bg-sdr-accent transition-all duration-300"
                    style={{ width: `${uploadPct}%` }}
                  />
                </div>
                <span className="w-10 shrink-0 text-right text-sm font-semibold text-sdr-text-primary tabular-nums">
                  {Math.round(uploadPct)}%
                </span>
              </div>
            )}
          </div>
        )}
      </div>

      <div className="flex shrink-0 flex-col gap-2">
        {replaySaved ? (
          <Button
            variant="default"
            size="lg"
            onClick={() => void openReplayDir()}
            className="w-full"
          >
            <FolderOpen className="size-4" />
            {t("replay.show_in_folder")}
          </Button>
        ) : (
          race.replay_error && (
            <p
              role="status"
              className="text-center text-sm text-sdr-text-muted"
            >
              {t("race.replay_not_saved")}{" "}
              {t(`replay.failure.${race.replay_error}`)}
            </p>
          )
        )}
        <Button
          variant="default"
          size="lg"
          onClick={() => void openUrl(webUrls.history(race.code))}
          className="w-full"
        >
          <ExternalLink className="size-4" />
          {t("bingo.view_results")}
        </Button>
        <Button
          variant="focus"
          size="lg"
          onClick={() => void leaveResult()}
          disabled={uploadActive}
          className="w-full"
        >
          {t("race.new_race")}
        </Button>
      </div>

      {confirmingAbandon && upload && uploadActive && (
        <AbandonUploadModal
          gameName={upload.game_name}
          onConfirm={() => {
            setConfirmingAbandon(false);
            void abandonUpload(upload.lobby_id).catch(() =>
              toast.error(t("toast.upload_abandon_failed")),
            );
          }}
          onCancel={() => setConfirmingAbandon(false)}
        />
      )}
    </div>
  );
}
