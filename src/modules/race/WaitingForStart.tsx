import { useState } from "react";
import { useTranslation } from "react-i18next";
import { SplitList } from "../../components/SplitList";
import { Button } from "../../components/ui/button";
import { stopStream } from "../../core/commands";
import type { RaceView } from "../../models/Race";
import { WhepPreview } from "../stream/WhepPreview";
import { LobbyHeader } from "./LobbyHeader";
import { StopModal } from "./StopModal";

export function WaitingForStart({
  race,
  debugStream,
}: {
  race: RaceView;
  debugStream: boolean;
}) {
  const [showModal, setShowModal] = useState(false);
  const { t } = useTranslation("app");

  return (
    <div className="h-full flex flex-col gap-3 px-4 py-4 overflow-y-auto">
      <LobbyHeader
        race={race}
        live
        earlyStart={race.autosplit.run_in_progress}
      />

      <WhepPreview race={race} debugStream={debugStream} />

      <SplitList segments={race.segments} />

      <p className="text-2xs text-dim font-mono tracking-wide text-center leading-relaxed whitespace-pre-line">
        {t("waiting.waiting_host")}
      </p>

      <Button
        variant="outline"
        size="lg"
        onClick={() => setShowModal(true)}
        className="w-full mt-auto border-dim"
      >
        {t("stream.stop_stream")}
      </Button>

      {showModal && (
        <StopModal
          raceInProgress={false}
          onConfirm={() => stopStream(race.lobby_id)}
          onCancel={() => setShowModal(false)}
        />
      )}
    </div>
  );
}
