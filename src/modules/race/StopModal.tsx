import { useState } from "react";
import { useTranslation, Trans } from "react-i18next";
import { Loader2 } from "lucide-react";
import { Modal } from "../../components/ui/Modal";
import { Button } from "../../components/ui/button";
import { logError } from "../../core/commands";
import { tryCatch } from "../../lib/tryCatch";

export function StopModal({
  raceInProgress,
  onConfirm,
  onCancel,
}: {
  raceInProgress: boolean;
  onConfirm: () => Promise<void>;
  onCancel: () => void;
}) {
  const { t } = useTranslation(["app", "common"]);
  const [busy, setBusy] = useState(false);

  const handleConfirm = async () => {
    setBusy(true);
    const { error } = await tryCatch(onConfirm());
    if (!error) return;
    void logError(`stop: ${error}`);
    setBusy(false);
  };

  return (
    <Modal open onOpenChange={(open) => !open && onCancel()}>
      <Modal.Title>
        {raceInProgress
          ? t("app:stop_modal.title_racing")
          : t("app:stop_modal.title_idle")}
      </Modal.Title>

      <Modal.Description className="mt-2">
        {raceInProgress ? (
          <Trans
            t={t}
            i18nKey="app:stop_modal.message_racing"
            components={{
              red: <span className="font-semibold text-sdr-danger" />,
            }}
          />
        ) : (
          t("app:stop_modal.message_idle")
        )}
      </Modal.Description>

      <div className="mt-5 flex gap-2">
        <Button
          variant="darker"
          onClick={onCancel}
          disabled={busy}
          className="flex-1"
        >
          {t("common:cancel")}
        </Button>
        <Button
          variant="danger"
          onClick={() => void handleConfirm()}
          disabled={busy}
          className="flex-1"
        >
          {busy && <Loader2 className="size-4 animate-spin" />}
          {raceInProgress
            ? t("app:stop_modal.confirm_forfeit")
            : t("common:stop")}
        </Button>
      </div>
    </Modal>
  );
}
