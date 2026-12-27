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
    <Modal open onOpenChange={(open) => !open && onCancel()}>
      <Modal.Title>{t("app:training.end_title")}</Modal.Title>
      <Modal.Description className="mt-2">
        {t("app:training.end_message")}
      </Modal.Description>
      <div className="mt-5 flex gap-2">
        <Button variant="darker" onClick={onCancel} className="flex-1">
          {t("common:cancel")}
        </Button>
        <Button variant="danger" onClick={onConfirm} className="flex-1">
          {t("app:training.end")}
        </Button>
      </div>
    </Modal>
  );
}
