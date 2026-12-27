import { useTranslation } from "react-i18next";
import { Button } from "../../components/ui/button";
import { PreviewStatus, useStreamPreviewFrame } from "./useStreamPreviewFrame";

export function PreviewCanvas({
  onClick,
  sourceLabel,
}: {
  onClick?: () => void;
  sourceLabel?: string | null;
}) {
  const { t } = useTranslation("app");
  const { status, attachImg } = useStreamPreviewFrame();

  return (
    <Button
      type="button"
      variant="ghost"
      onClick={onClick}
      disabled={!onClick}
      aria-label={t("stream.change_source_hint")}
      className="relative aspect-video h-auto w-full shrink-0 overflow-hidden rounded-none bg-sdr-surface-darker p-0 hover:bg-sdr-surface-darker focus-visible:ring-inset"
    >
      <img
        ref={attachImg}
        alt=""
        className={`h-full w-full object-contain ${status === PreviewStatus.Live ? "" : "hidden"}`}
      />
      {status !== PreviewStatus.Live && (
        <div className="absolute inset-0 flex items-center justify-center px-5 whitespace-normal">
          <span
            className={`text-sm ${status === PreviewStatus.Error ? "text-sdr-danger" : "text-sdr-accent"}`}
          >
            {status === PreviewStatus.Error
              ? t("stream.preview_error")
              : t("stream.preview_starting")}
          </span>
        </div>
      )}
      {onClick && (
        <span className="absolute right-2 bottom-2 flex max-w-[90%] items-center gap-1 rounded-sm bg-black/60 px-2 py-0.5 text-sm font-semibold text-white backdrop-blur-sm">
          <span className="shrink-0">{t("stream.change_source_short")}</span>
          {sourceLabel && <span className="truncate">({sourceLabel})</span>}
        </span>
      )}
    </Button>
  );
}
