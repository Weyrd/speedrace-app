import { useEffect, useState } from "react";
import { Check, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { SplitList } from "../../components/SplitList";
import { Button } from "../../components/ui/button";
import { Tooltip } from "../../components/ui/Tooltip";
import { finish, forfeit } from "../../core/commands";
import { useIsPast } from "../../hooks/useNow";
import { formatAccelerator } from "../../lib/formatAccelerator";
import { loadCountdown, scheduleCountdown } from "../../lib/sound";
import { toast } from "../../lib/toast";
import type { RaceView } from "../../models/Race";
import { StreamStatus } from "../../models/Stream";
import { WhepPreview } from "../stream/WhepPreview";
import { LobbyHeader } from "./LobbyHeader";
import { RaceClock } from "./RaceClock";
import { raceProgress } from "./raceProgress";
import { StopModal } from "./StopModal";
import { StreamLine } from "./StreamLine";

export function Racing({
  race,
  startedAtMs,
  debugStream,
  shortcut,
}: {
  race: RaceView;
  startedAtMs: number;
  debugStream: boolean;
  shortcut: string;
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

  const finishButton = (
    <Button
      variant="ready"
      size="lg"
      onClick={() => void finish(race.lobby_id)}
      disabled={!hasStarted || race.finish_sent}
      className="w-full"
    >
      <Check className="size-4" />
      {t("race.finish")}
    </Button>
  );

  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto">
      <div className="flex shrink-0 flex-col">
        <WhepPreview race={race} debugStream={debugStream} />
        <LobbyHeader
          race={race}
          live={race.stream === StreamStatus.Live}
          earlyStart={!hasStarted && race.autosplit.run_in_progress}
        />
      </div>
      <StreamLine stream={race.stream} failedEncoder={race.failed_encoder} />
      <RaceClock startedAtMs={startedAtMs} hasSplits={race.has_splits} />
      {race.has_splits && (
        <SplitList
          segments={race.segments}
          progress={raceProgress(race.splits, startedAtMs)}
        />
      )}
      {race.finish_sent && (
        <p
          role="status"
          className="shrink-0 px-5 text-center text-sm text-sdr-text-muted"
        >
          {t("race.finish_pending")}
        </p>
      )}
      <div className="flex shrink-0 gap-2 px-5 pb-4">
        {race.finish_by_hand && (
          <div className="grid flex-1">
            {shortcut ? (
              <Tooltip
                content={t("race.finish_shortcut", {
                  keys: formatAccelerator(shortcut),
                })}
                side="top"
              >
                {finishButton}
              </Tooltip>
            ) : (
              finishButton
            )}
          </div>
        )}
        <Button
          variant="danger"
          size="lg"
          onClick={() => setShowModal(true)}
          disabled={race.finish_sent}
          className="flex-1"
        >
          <X className="size-4" />
          {t("race.forfeit")}
        </Button>
      </div>
      {showModal && !race.finish_sent && (
        <StopModal
          raceInProgress={true}
          onConfirm={() =>
            forfeit(race.lobby_id).catch((error: unknown) => {
              toast.error(t("toast.forfeit_failed"));
              throw error;
            })
          }
          onCancel={() => setShowModal(false)}
        />
      )}
    </div>
  );
}
