import { useState } from "react";
import { createPortal } from "react-dom";
import { RotateCw, Upload as UploadIcon, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { GameTitle } from "../../components/GameTitle";
import { Button } from "../../components/ui/button";
import { Tooltip } from "../../components/ui/Tooltip";
import { abandonUpload, retryUpload } from "../../core/commands";
import { formatRecordedAt } from "../../lib/formatRecordedAt";
import { toast } from "../../lib/toast";
import { cn } from "../../lib/utils";
import { UploadPhase, type Upload, type UploadError } from "../../models/Race";
import { AbandonUploadModal } from "./AbandonUploadModal";

export const uploadPercent = (upload: Upload | null) =>
  upload && upload.total_bytes > 0
    ? Math.min(100, (upload.sent_bytes / upload.total_bytes) * 100)
    : 0;

const UPLOAD_FAILED = new Set<UploadPhase>([
  UploadPhase.Failed,
  UploadPhase.QuotaExhausted,
]);

export const isUploadFailed = (phase: UploadPhase) => UPLOAD_FAILED.has(phase);

export const uploadStatusKey = (phase: UploadPhase) =>
  isUploadFailed(phase)
    ? ("upload.failed" as const)
    : (`upload.${phase}` as const);

export function uploadReasonKey(phase: UploadPhase, error: UploadError | null) {
  if (phase === UploadPhase.QuotaExhausted)
    return "upload.quota_exhausted" as const;
  return error ? (`upload.error.${error}` as const) : null;
}

const UPLOAD_ACTIVE = new Set<UploadPhase>([
  UploadPhase.Preparing,
  UploadPhase.Uploading,
  UploadPhase.Processing,
]);

export const isUploadActive = (phase: UploadPhase) => UPLOAD_ACTIVE.has(phase);

const reasonOf = ({ phase, error }: Upload) =>
  phase === UploadPhase.Queued ? null : uploadReasonKey(phase, error);

export function Uploads({
  uploads,
  paused,
}: {
  uploads: Upload[];
  paused: boolean;
}) {
  const { t } = useTranslation(["app", "settings"]);
  const [open, setOpen] = useState(false);
  const [abandoningId, setAbandoningId] = useState<string | null>(null);

  const shown: Upload | undefined =
    uploads.find(({ phase }) => isUploadActive(phase)) ??
    uploads.find(({ phase }) => isUploadFailed(phase)) ??
    uploads[0];
  const failed = shown !== undefined && isUploadFailed(shown.phase);
  const abandoning = uploads.find(({ lobby_id }) => lobby_id === abandoningId);

  if (!shown && !open) return null;

  return (
    <>
      {shown && (
        <Tooltip
          content={
            failed
              ? t(reasonOf(shown) ?? "app:upload.failed")
              : paused
                ? t("app:upload.paused")
                : t("app:upload.waiting", { count: uploads.length })
          }
          side="bottom"
        >
          <Button
            variant="ghost"
            size="icon"
            onClick={() => setOpen(true)}
            aria-label={t("app:upload.list_title")}
          >
            <UploadIcon
              className={cn(
                "size-4",
                failed
                  ? "text-sdr-danger"
                  : isUploadActive(shown.phase) && !paused && "text-sdr-accent",
              )}
            />
          </Button>
        </Tooltip>
      )}

      {open &&
        createPortal(
          <div className="fixed inset-0 z-panel flex flex-col bg-sdr-surface-page">
            <div className="flex h-12 shrink-0 items-center justify-between bg-sdr-surface-darker px-5">
              <h1 className="font-display text-lg font-bold text-sdr-text-primary uppercase">
                {t("app:upload.list_title")}
              </h1>
              <Button
                variant="ghost"
                size="icon"
                onClick={() => setOpen(false)}
                aria-label={t("settings:close")}
              >
                <X className="size-4" />
              </Button>
            </div>
            <div className="flex min-h-0 flex-1 flex-col gap-6 overflow-y-auto px-5 py-6">
              {paused && uploads.length > 0 && (
                <p className="shrink-0 text-sm text-sdr-text-muted">
                  {t("app:upload.paused")}
                </p>
              )}
              {uploads.length === 0 ? (
                <p className="text-center text-sm text-sdr-text-muted">
                  {t("app:upload.list_empty")}
                </p>
              ) : (
                <ul className="flex flex-col gap-2">
                  {uploads.map((upload) => (
                    <UploadRow
                      key={upload.lobby_id}
                      upload={upload}
                      onAbandon={() => setAbandoningId(upload.lobby_id)}
                    />
                  ))}
                </ul>
              )}
            </div>
          </div>,
          document.body,
        )}

      {abandoning && (
        <AbandonUploadModal
          gameName={abandoning.game_name}
          layerClassName="z-panel"
          onConfirm={() => {
            setAbandoningId(null);
            void abandonUpload(abandoning.lobby_id).catch(() =>
              toast.error(t("app:toast.upload_abandon_failed")),
            );
          }}
          onCancel={() => setAbandoningId(null)}
        />
      )}
    </>
  );
}

function UploadRow({
  upload,
  onAbandon,
}: {
  upload: Upload;
  onAbandon: () => void;
}) {
  const { t, i18n } = useTranslation("app");
  const failed = isUploadFailed(upload.phase);
  const reason = reasonOf(upload);

  return (
    <li className="flex flex-col gap-2 rounded-sm bg-sdr-surface-card px-4 py-3">
      <div className="flex items-center justify-between gap-3">
        <div className="flex min-w-0 flex-col gap-1">
          <GameTitle
            gameName={upload.game_name}
            categories={upload.category_name}
          />
          <span className="text-sm text-sdr-text-muted tabular-nums">
            {formatRecordedAt(upload.recorded_at_ms, i18n.language)}
          </span>
        </div>
        {failed ? (
          <Button
            variant="darker"
            size="sm"
            onClick={() =>
              void retryUpload(upload.lobby_id).catch(() =>
                toast.error(t("toast.upload_retry_failed")),
              )
            }
          >
            <RotateCw className="size-4" />
            {t("upload.retry_short")}
          </Button>
        ) : (
          <Tooltip content={t("upload.abandon")} side="top">
            <Button
              variant="ghost"
              size="icon"
              aria-label={`${t("upload.abandon")}, ${upload.game_name}`}
              onClick={onAbandon}
            >
              <X className="size-4" />
            </Button>
          </Tooltip>
        )}
      </div>
      {failed && (
        <span className="text-sm font-semibold text-sdr-danger">
          {t("upload.failed")}
        </span>
      )}
      {reason && (
        <p className="line-clamp-2 text-sm text-sdr-text-muted">{t(reason)}</p>
      )}
      {upload.phase === UploadPhase.Queued && (
        <span className="text-sm text-sdr-text-muted">
          {t("upload.queued")}
        </span>
      )}
      {(upload.phase === UploadPhase.Preparing ||
        upload.phase === UploadPhase.Processing) && (
        <span className="text-sm text-sdr-text-primary">
          {t(uploadStatusKey(upload.phase))}
        </span>
      )}
      {upload.phase === UploadPhase.Uploading && (
        <UploadProgress upload={upload} />
      )}
    </li>
  );
}

function UploadProgress({ upload }: { upload: Upload }) {
  const { t } = useTranslation("app");
  const percent = Math.floor(uploadPercent(upload));
  return (
    <div className="flex items-center gap-3">
      <div
        role="progressbar"
        aria-label={t("upload.uploading")}
        aria-valuenow={percent}
        aria-valuemin={0}
        aria-valuemax={100}
        className="h-2 flex-1 overflow-hidden rounded-sm bg-sdr-surface-darker"
      >
        <div
          className="h-full bg-sdr-accent transition-all duration-300"
          style={{ width: `${percent}%` }}
        />
      </div>
      <span className="w-10 shrink-0 text-right text-sm font-semibold text-sdr-text-primary tabular-nums">
        {percent}%
      </span>
    </div>
  );
}
