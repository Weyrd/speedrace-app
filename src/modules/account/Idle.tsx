import { useTranslation } from "react-i18next";
import { ExternalLink, Hourglass } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { MessageScreen } from "../../components/MessageScreen";
import { Button } from "../../components/ui/button";
import { webUrls } from "../../lib/webUrls";

export function Idle() {
  const { t } = useTranslation("app");
  return (
    <MessageScreen
      icon={<Hourglass size={40} className="text-dim" />}
      title={t("idle.title")}
      description={t("idle.description")}
    >
      <Button
        variant="default"
        onClick={() => void openUrl(webUrls.createLobby)}
        className="mt-2 text-sm"
      >
        {t("idle.create_lobby")}
        <ExternalLink size={15} />
      </Button>
    </MessageScreen>
  );
}
