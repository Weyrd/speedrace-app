import { useTranslation } from "react-i18next";
import { RefreshCw, ServerOff } from "lucide-react";
import { MessageScreen, MessageTone } from "../../components/MessageScreen";
import { Button } from "../../components/ui/button";
import { retryConnection } from "../../core/commands";
import { cn } from "../../lib/utils";

export function ServerUnavailable({ retrying }: { retrying: boolean }) {
  const { t } = useTranslation("app");
  return (
    <MessageScreen
      icon={ServerOff}
      tone={MessageTone.Danger}
      title={t("server_unavailable.title")}
      description={t("server_unavailable.description")}
    >
      <Button
        variant="default"
        size="lg"
        onClick={() => void retryConnection()}
        disabled={retrying}
        className="w-full"
      >
        <RefreshCw className={cn("size-4", retrying && "animate-spin")} />
        {t("server_unavailable.retry")}
      </Button>
    </MessageScreen>
  );
}
