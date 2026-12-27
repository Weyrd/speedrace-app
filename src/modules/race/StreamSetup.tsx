import { useState } from "react";
import { Loader2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { SplitList } from "../../components/SplitList";
import { AlertBanner } from "../../components/ui/AlertBanner";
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
    <div className="flex h-full flex-col gap-4 overflow-y-auto">
      <div className="flex shrink-0 flex-col">
        <div className="relative flex shrink-0">
          <PreviewCanvas
            onClick={publishing ? undefined : () => setPickerOpen(true)}
            sourceLabel={sourceLabel}
          />
          {debugStream && <CopyLogsButton className="absolute top-2 right-2" />}
        </div>
        <LobbyHeader race={race} earlyStart={race.autosplit.run_in_progress} />
      </div>

      <SplitList segments={race.segments} />

      <div className="mt-auto flex shrink-0 flex-col gap-3 px-5 pb-4">
        {error && <AlertBanner>{error}</AlertBanner>}
        <Button
          variant="focus"
          size="lg"
          onClick={() => void handlePublish()}
          disabled={publishing}
          className="w-full"
        >
          {publishing && <Loader2 className="size-4 animate-spin" />}
          {publishing ? t("stream.publishing") : t("stream.publish")}
        </Button>
      </div>

      {pickerOpen && (
        <SourcePicker current={source} onClose={() => setPickerOpen(false)} />
      )}
    </div>
  );
}
