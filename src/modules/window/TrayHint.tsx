import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { onTrayHint } from "../../core/events";
import { hideToTray } from "../../core/commands";
import { Modal } from "../../components/ui/Modal";
import { Button } from "../../components/ui/button";

export function TrayHint() {
  const { t } = useTranslation(["app", "common"]);
  const [open, setOpen] = useState(false);

  useEffect(() => onTrayHint(() => setOpen(true)).stop, []);

  const dismiss = () => {
    setOpen(false);
    void hideToTray();
  };

  if (!open) return null;

  return (
    <Modal open onOpenChange={(next) => !next && dismiss()}>
      <Modal.Title>{t("app:tray_hint.title")}</Modal.Title>
      <Modal.Description className="mt-2 whitespace-pre-line">
        {t("app:tray_hint.message")}
      </Modal.Description>
      <div className="mt-5 flex gap-2">
        <Button variant="focus" onClick={dismiss} className="flex-1">
          {t("common:got_it")}
        </Button>
      </div>
    </Modal>
  );
}
