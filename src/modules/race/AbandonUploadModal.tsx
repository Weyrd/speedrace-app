import { Trans, useTranslation } from "react-i18next";
import { Modal } from "../../components/ui/Modal";
import { Button } from "../../components/ui/button";

export function AbandonUploadModal({
  gameName,
  layerClassName,
  onConfirm,
  onCancel,
}: {
  gameName: string;
  layerClassName?: string;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation(["app", "common"]);
  return (
    <Modal
      open
      onOpenChange={(open) => !open && onCancel()}
      layerClassName={layerClassName}
    >
      <Modal.Title>{t("app:upload.abandon_title")}</Modal.Title>
      <Modal.Description className="mt-2">
        <Trans
          t={t}
          i18nKey="app:upload.abandon_message"
          values={{ game: gameName }}
          components={{
            red: <span className="font-semibold text-sdr-danger" />,
          }}
        />
      </Modal.Description>
      <div className="mt-5 flex gap-2">
        <Button variant="darker" onClick={onCancel} className="flex-1">
          {t("common:cancel")}
        </Button>
        <Button variant="danger" onClick={onConfirm} className="flex-1">
          {t("app:upload.abandon_confirm")}
        </Button>
      </div>
    </Modal>
  );
}
