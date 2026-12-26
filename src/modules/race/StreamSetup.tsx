import { useState } from "react";
import { Loader2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { SplitList } from "../../components/SplitList";
import { Button } from "../../components/ui/button";
import { logError, publish } from "../../core/commands";
import { tryCatch } from "../../lib/tryCatch";
import type { RaceView } from "../../models/Race";
import { CaptureSourceKind, type CaptureSource } from "../../models/Stream";
import { CopyLogsButton } from "../stream/CopyLogsButton";
import { PreviewCanvas } from "../stream/PreviewCanvas";
import { SourcePicker } from "../stream/SourcePicker";
import { streamErrorMessage, type PublishError } from "../stream/streamError";
import { LobbyHeader } from "./LobbyHeader";

export function StreamSetup({
  race,
  source,
  debugStream,
}: {
  race: RaceView;
  source: CaptureSource;
  debugStream: boolean;
}) {
  const { t } = useTranslation("app");
  const { t: tError } = useTranslation("streamErrors");
  const [error, setError] = useState<string | null>(null);
  const [publishing, setPublishing] = useState(false);
  const [pickerOpen, setPickerOpen] = useState(false);

  const sourceLabel =
    source.kind === CaptureSourceKind.Window
      ? source.title
      : t("stream.monitor_short", { index: source.index + 1 });

  const handlePublish = async () => {
    setError(null);
    setPublishing(true);
    const { error } = await tryCatch<void, PublishError>(
      publish(race.lobby_id),
    );
    setPublishing(false);
    if (error) {
      void logError(`publish: ${JSON.stringify(error)}`);
      setError(streamErrorMessage(error, t, tError));
    }
  };

  return (
    <div className="h-full flex flex-col gap-3 px-4 py-4 overflow-y-auto">
      <LobbyHeader race={race} earlyStart={race.autosplit.run_in_progress} />

      <div className="relative shrink-0">
        <PreviewCanvas
          onClick={publishing ? undefined : () => setPickerOpen(true)}
        />
        {debugStream && (
          <CopyLogsButton className="absolute bottom-2 right-2" />
        )}
      </div>
      <p className="text-2xs text-dim font-mono tracking-wide text-center -mt-1">
        {t("stream.change_source_hint")}
        {sourceLabel && <span className="text-text"> ({sourceLabel})</span>}
      </p>

      <SplitList segments={race.segments} />

      {error && (
        <p className="text-2xs text-red font-mono tracking-wide leading-relaxed">
          ⚠ {error}
        </p>
      )}

      <Button
        variant="primary"
        size="lg"
        onClick={() => void handlePublish()}
        disabled={publishing}
        className="w-full mt-auto"
      >
        {publishing && <Loader2 size={14} className="animate-spin" />}
        {publishing ? t("stream.publishing") : t("stream.publish")}
      </Button>

      {pickerOpen && (
        <SourcePicker current={source} onClose={() => setPickerOpen(false)} />
      )}
    </div>
  );
}
