import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import type { Update } from "@tauri-apps/plugin-updater";
import { UpdateModal } from "./UpdateModal";
import { installUpdate, updateQuery } from "./updater";

export function UpdateChecker({ required }: { required: boolean }) {
  const { t } = useTranslation("app");
  const { data: found, refetch } = useQuery(updateQuery);
  const [dismissed, setDismissed] = useState<Update | null>(null);
  const [installing, setInstalling] = useState(false);
  const [noneFound, setNoneFound] = useState(false);

  const pendingUpdate = found === dismissed ? null : found;

  if (required) {
    const installRequired = async () => {
      setInstalling(true);
      setNoneFound(false);
      try {
        const update = pendingUpdate ?? (await refetch()).data;
        if (update) await installUpdate(update);
        else setNoneFound(true);
      } finally {
        setInstalling(false);
      }
    };
    return (
      <UpdateModal
        required
        busy={installing}
        body={
          noneFound
            ? `${t("update_modal.required_body")}\n${t("update_modal.none_found")}`
            : t("update_modal.required_body")
        }
        onConfirm={() => void installRequired()}
      />
    );
  }

  if (!pendingUpdate) return null;

  return (
    <UpdateModal
      version={pendingUpdate.version}
      body={pendingUpdate.body ?? undefined}
      onConfirm={() => {
        setDismissed(pendingUpdate);
        void installUpdate(pendingUpdate);
      }}
      onDismiss={() => setDismissed(pendingUpdate)}
    />
  );
}
