import { useTranslation } from "react-i18next";
import { AlertBanner, AlertTone } from "../../components/ui/AlertBanner";
import {
  ENCODER_LABELS,
  StreamStatus,
  type Encoder,
} from "../../models/Stream";

export function StreamLine({
  stream,
  failedEncoder,
}: {
  stream: StreamStatus;
  failedEncoder: Encoder | null;
}) {
  const { t } = useTranslation("app");
  const live = stream === StreamStatus.Live;

  if (live && !failedEncoder) return null;

  return (
    <div className="flex shrink-0 flex-col gap-2 px-5">
      {!live && (
        <AlertBanner
          tone={
            stream === StreamStatus.Reconnecting
              ? AlertTone.Warn
              : AlertTone.Danger
          }
        >
          {stream === StreamStatus.Reconnecting
            ? t("stream.reconnecting")
            : t("stream.stream_lost")}
        </AlertBanner>
      )}
      {failedEncoder && (
        <span className="text-xs text-sdr-text-muted">
          {t("stream.encoder_fallback_hint", {
            encoder: ENCODER_LABELS[failedEncoder],
          })}
        </span>
      )}
    </div>
  );
}
