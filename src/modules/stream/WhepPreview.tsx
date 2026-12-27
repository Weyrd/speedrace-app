import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { logError } from "../../core/commands";
import type { RaceView } from "../../models/Race";
import { StreamStatus } from "../../models/Stream";
import { CopyLogsButton } from "./CopyLogsButton";
import { PreviewStatus, useStreamPreviewFrame } from "./useStreamPreviewFrame";
import { WhepClient } from "./whep";

export function WhepPreview({
  race,
  debugStream,
}: {
  race: RaceView;
  debugStream: boolean;
}) {
  const videoRef = useRef<HTMLVideoElement>(null);
  const { t } = useTranslation("app");
  const { whep_url: whepUrl, stream } = race;
  const live = stream === StreamStatus.Live;
  const { status: localPreviewStatus, attachImg: attachLocalPreview } =
    useStreamPreviewFrame();

  useEffect(() => {
    if (!live) return;
    const client = new WhepClient();
    let stopped = false;
    client
      .start(whepUrl)
      .then((media) => {
        if (!stopped && videoRef.current) videoRef.current.srcObject = media;
      })
      .catch((e) => void logError(`preview of the live: ${e}`));
    return () => {
      stopped = true;
      client.stop();
    };
  }, [whepUrl, live]);

  return (
    <div className="relative aspect-video w-full shrink-0 overflow-hidden bg-sdr-surface-darker">
      <video
        ref={videoRef}
        autoPlay
        muted
        playsInline
        className="h-full w-full object-cover"
      />
      {debugStream && (
        <div
          className={`absolute top-2 right-2 aspect-video w-1/3 overflow-hidden rounded-sm bg-sdr-surface-darker ${
            localPreviewStatus === PreviewStatus.Live ? "" : "hidden"
          }`}
        >
          <img
            ref={attachLocalPreview}
            alt=""
            className="h-full w-full object-cover"
          />
          <span className="absolute bottom-0.5 left-1 rounded-sm bg-sdr-surface-darker/80 px-1 text-xs text-sdr-text-primary">
            {t("stream.local_capture_label")}
          </span>
        </div>
      )}
      {debugStream && <CopyLogsButton className="absolute right-2 bottom-2" />}
    </div>
  );
}
