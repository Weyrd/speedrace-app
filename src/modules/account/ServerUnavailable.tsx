import { useTranslation } from "react-i18next";
import { RefreshCw, ServerOff } from "lucide-react";
import { MessageScreen } from "../../components/MessageScreen";
import { Button } from "../../components/ui/button";
import { retryConnection } from "../../core/commands";

export function ServerUnavailable({ retrying }: { retrying: boolean }) {
  const { t } = useTranslation("app");
  return (
    <MessageScreen
      icon={<ServerOff size={40} className="text-dim" />}
      title={t("server_unavailable.title")}
      description={t("server_unavailable.description")}
    >
      <Button
        variant="default"
        onClick={() => void retryConnection()}
        disabled={retrying}
        className="mt-2 text-sm"
      >
        <RefreshCw
          size={15}
          className={retrying ? "animate-spin" : undefined}
        />
        {t("server_unavailable.retry")}
      </Button>
    </MessageScreen>
  );
}
