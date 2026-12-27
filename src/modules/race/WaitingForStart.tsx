import { useState } from "react";
import { useTranslation } from "react-i18next";
import { SplitList } from "../../components/SplitList";
import { Button } from "../../components/ui/button";
import { stopStream } from "../../core/commands";
import { toast } from "../../lib/toast";
import type { RaceView } from "../../models/Race";
import { StreamStatus } from "../../models/Stream";
import { WhepPreview } from "../stream/WhepPreview";
import { LobbyHeader } from "./LobbyHeader";
import { StopModal } from "./StopModal";
import { StreamLine } from "./StreamLine";

export function WaitingForStart({
  race,
  debugStream,
}: {
  race: RaceView;
  debugStream: boolean;
}) {
  const [showModal, setShowModal] = useState(false);
  const { t } = useTranslation("app");
  const hasSplits = race.has_splits;
  const waiting = (
    <p className="m-0 text-center text-sm whitespace-pre-line text-sdr-text-muted">
      {t("waiting.waiting_host")}
    </p>
  );

  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto">
      <div className="flex shrink-0 flex-col">
        <WhepPreview race={race} debugStream={debugStream} />
        <LobbyHeader
          race={race}
          live={race.stream === StreamStatus.Live}
          earlyStart={race.autosplit.run_in_progress}
        />
      </div>

      <StreamLine stream={race.stream} failedEncoder={race.failed_encoder} />

      {hasSplits ? (
        <SplitList segments={race.segments} />
      ) : (
        <div className="flex flex-1 items-center justify-center px-5">
          {waiting}
        </div>
      )}

      <div className="flex shrink-0 flex-col gap-4 px-5 pb-4">
        {hasSplits && waiting}
        <Button
          variant="default"
          size="lg"
          onClick={() => setShowModal(true)}
          className="w-full"
        >
          {t("stream.stop_stream")}
        </Button>
      </div>

      {showModal && (
        <StopModal
          raceInProgress={false}
          onConfirm={() =>
            stopStream(race.lobby_id).catch((error: unknown) => {
              toast.error(t("toast.stop_stream_failed"));
              throw error;
            })
          }
          onCancel={() => setShowModal(false)}
        />
      )}
    </div>
  );
}
