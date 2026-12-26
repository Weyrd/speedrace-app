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
    <Modal
      open
      onOpenChange={(open) => !open && onCancel()}
      className="border-red-dim p-4"
    >
      <Modal.Title asChild>
        <p className="text-text font-mono tracking-wide font-bold mb-3">
          {raceInProgress
            ? t("app:stop_modal.title_racing")
            : t("app:stop_modal.title_idle")}
        </p>
      </Modal.Title>

      <Modal.Description asChild>
        <p className="text-xs text-muted font-mono tracking-wide leading-relaxed mb-4">
          {raceInProgress ? (
            <Trans
              t={t}
              i18nKey="app:stop_modal.message_racing"
              components={{ red: <span className="text-red" /> }}
            />
          ) : (
            t("app:stop_modal.message_idle")
          )}
        </p>
      </Modal.Description>

      <div className="flex gap-2">
        <Button
          variant="outline"
          onClick={onCancel}
          disabled={busy}
          className="flex-1 py-3"
        >
          {t("common:cancel")}
        </Button>
        <Button
          variant="destructive"
          onClick={() => void handleConfirm()}
          disabled={busy}
          className="flex-1 py-3"
        >
          {busy && <Loader2 size={14} className="animate-spin" />}
          {raceInProgress
            ? t("app:stop_modal.confirm_forfeit")
            : t("common:stop")}
        </Button>
      </div>
    </Modal>
  );
}
