import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Download, Loader2 } from "lucide-react";
import type { Update } from "@tauri-apps/plugin-updater";
import { MessageScreen, MessageTone } from "../../components/MessageScreen";
import { Button } from "../../components/ui/button";
import { logError } from "../../core/commands";
import { tryCatch } from "../../lib/tryCatch";
import { UpdateModal } from "./UpdateModal";
import { installUpdate, updateQuery } from "./updater";

export function UpdateChecker({ required }: { required: boolean }) {
  const { t } = useTranslation("app");
  const { data: found, refetch } = useQuery(updateQuery);
  const [dismissed, setDismissed] = useState<Update | null>(null);
  const [installing, setInstalling] = useState(false);
  const [noneFound, setNoneFound] = useState(false);

  const pendingUpdate = found === dismissed ? null : found;

  const install = async (update: Update) => {
    const { error } = await tryCatch(installUpdate(update));
    if (error) void logError(`update install: ${error}`);
  };

  if (required) {
    const installRequired = async () => {
      setInstalling(true);
      setNoneFound(false);
      const update = pendingUpdate ?? (await refetch()).data;
      if (update) await install(update);
      else setNoneFound(true);
      setInstalling(false);
    };
    return (
      <MessageScreen
        icon={Download}
        tone={MessageTone.Brand}
        title={t("update_modal.required_title")}
        description={t("update_modal.required_body")}
      >
        {pendingUpdate && (
          <p className="text-sm font-semibold text-sdr-text-primary tabular-nums">
            {t("update_modal.required_version", {
              version: pendingUpdate.version,
            })}
          </p>
        )}
        <Button
          variant="focus"
          size="lg"
          onClick={() => void installRequired()}
          disabled={installing}
          className="w-full"
        >
          {installing && <Loader2 className="size-4 animate-spin" />}
          {t("update_modal.install")}
        </Button>
        {noneFound && (
          <p className="text-sm text-sdr-text-muted">
            {t("update_modal.none_found")}
          </p>
        )}
      </MessageScreen>
    );
  }

  if (!pendingUpdate) return null;

  const installOffered = async () => {
    setInstalling(true);
    await install(pendingUpdate);
    setInstalling(false);
    setDismissed(pendingUpdate);
  };

  return (
    <UpdateModal
      version={pendingUpdate.version}
      body={pendingUpdate.body ?? undefined}
      busy={installing}
      onConfirm={() => void installOffered()}
      onDismiss={() => setDismissed(pendingUpdate)}
    />
  );
}
