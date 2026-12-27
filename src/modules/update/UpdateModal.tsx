import { useTranslation } from "react-i18next";
import { Loader2 } from "lucide-react";
import { Modal } from "../../components/ui/Modal";
import { Button } from "../../components/ui/button";

interface Props {
  version?: string;
  body?: string;
  busy?: boolean;
  onConfirm: () => void;
  onDismiss: () => void;
}

export function UpdateModal({
  version,
  body,
  busy = false,
  onConfirm,
  onDismiss,
}: Props) {
  const { t } = useTranslation("app");
  return (
    <Modal open onOpenChange={(open) => !open && !busy && onDismiss()}>
      <Modal.Title>{t("update_modal.title", { version })}</Modal.Title>
      {body && (
        <Modal.Description className="mt-2 line-clamp-6 whitespace-pre-line">
          {body}
        </Modal.Description>
      )}
      <div className="mt-5 flex gap-2">
        <Button
          variant="darker"
          onClick={onDismiss}
          disabled={busy}
          className="flex-1"
        >
          {t("update_modal.later")}
        </Button>
        <Button
          variant="focus"
          onClick={onConfirm}
          disabled={busy}
          className="flex-1"
        >
          {busy && <Loader2 className="size-4 animate-spin" />}
          {t("update_modal.install")}
        </Button>
      </div>
    </Modal>
  );
}
