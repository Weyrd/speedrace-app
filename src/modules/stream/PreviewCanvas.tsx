import { useTranslation } from "react-i18next";
import { Button } from "../../components/ui/button";
import { PreviewStatus, useStreamPreviewFrame } from "./useStreamPreviewFrame";

export function PreviewCanvas({ onClick }: { onClick?: () => void }) {
  const { t } = useTranslation("app");
  const { status, attachImg } = useStreamPreviewFrame();

  return (
    <Button
      type="button"
      variant="ghost"
      onClick={onClick}
      disabled={!onClick}
      aria-label={t("stream.change_source_hint")}
      className="relative aspect-video w-full shrink-0 overflow-hidden rounded-sm border border-border bg-black p-0"
    >
      <img
        ref={attachImg}
        alt=""
        className={`w-full h-full object-contain ${status === PreviewStatus.Live ? "" : "hidden"}`}
      />
      {status !== PreviewStatus.Live && (
        <div className="absolute inset-0 flex items-center justify-center">
          <span
            className={`text-sm font-mono tracking-wide ${status === PreviewStatus.Error ? "text-red" : "text-accent"}`}
          >
            {status === PreviewStatus.Error
              ? t("stream.preview_error")
              : t("stream.preview_starting")}
          </span>
        </div>
      )}
    </Button>
  );
}
