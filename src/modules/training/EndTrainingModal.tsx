import { useTranslation } from "react-i18next";
import { Modal } from "../../components/ui/Modal";
import { Button } from "../../components/ui/button";

export function EndTrainingModal({
  onConfirm,
  onCancel,
}: {
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation(["app", "common"]);
  return (
    <Modal open onOpenChange={(open) => !open && onCancel()} className="p-4">
      <Modal.Title asChild>
        <p className="text-text font-mono tracking-wide font-bold mb-3">
          {t("app:training.end_title")}
        </p>
      </Modal.Title>
      <Modal.Description asChild>
        <p className="text-xs text-muted font-mono tracking-wide leading-relaxed mb-4">
          {t("app:training.end_message")}
        </p>
      </Modal.Description>
      <div className="flex gap-2">
        <Button variant="outline" onClick={onCancel} className="flex-1 py-3">
          {t("common:cancel")}
        </Button>
        <Button variant="primary" onClick={onConfirm} className="flex-1 py-3">
          {t("app:training.end")}
        </Button>
      </div>
    </Modal>
  );
}
