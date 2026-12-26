import { useEffect, useState } from "react";
import { Check, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { SplitList } from "../../components/SplitList";
import { Button } from "../../components/ui/button";
import { finish, forfeit } from "../../core/commands";
import { useIsPast } from "../../hooks/useNow";
import { loadCountdown, scheduleCountdown } from "../../lib/sound";
import type { RaceView } from "../../models/Race";
import { WhepPreview } from "../stream/WhepPreview";
import { LobbyHeader } from "./LobbyHeader";
import { RaceClock } from "./RaceClock";
import { raceProgress } from "./raceProgress";
import { StopModal } from "./StopModal";

export function Racing({
  race,
  startedAtMs,
  debugStream,
}: {
  race: RaceView;
  startedAtMs: number;
  debugStream: boolean;
}) {
  const { t } = useTranslation("app");
  const [showModal, setShowModal] = useState(false);
  const hasStarted = useIsPast(startedAtMs);

  useEffect(() => {
    let cancelled = false;
    let cancel: (() => void) | undefined;
    void loadCountdown().then(() => {
      if (!cancelled) cancel = scheduleCountdown(startedAtMs);
    });
    return () => {
      cancelled = true;
      cancel?.();
    };
  }, [startedAtMs]);

  return (
    <div className="h-full flex flex-col gap-3 px-4 py-4 overflow-y-auto">
      <LobbyHeader
        race={race}
        live
        earlyStart={!hasStarted && race.autosplit.run_in_progress}
      />
      <WhepPreview race={race} debugStream={debugStream} />
      <RaceClock startedAtMs={startedAtMs} />
      <SplitList
        segments={race.segments}
        progress={raceProgress(race.splits, startedAtMs)}
      />
      <div className="flex gap-2 mt-auto">
        {race.finish_by_hand && (
          <Button
            variant="finish"
            size="lg"
            onClick={() => void finish(race.lobby_id)}
            disabled={!hasStarted || race.finish_sent}
            className="flex-1"
          >
            <Check size={14} />
            {t("race.finish")}
          </Button>
        )}
        <Button
          variant="forfeit"
          size="lg"
          onClick={() => setShowModal(true)}
          disabled={race.finish_sent}
          className="flex-1"
        >
          <X size={14} />
          {t("race.forfeit")}
        </Button>
      </div>
      {showModal && !race.finish_sent && (
        <StopModal
          raceInProgress={true}
          onConfirm={() => forfeit(race.lobby_id)}
          onCancel={() => setShowModal(false)}
        />
      )}
    </div>
  );
}
