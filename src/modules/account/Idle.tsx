import { useTranslation } from "react-i18next";
import { ExternalLink, Hourglass } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { MessageScreen, MessageTone } from "../../components/MessageScreen";
import { Button } from "../../components/ui/button";
import { webUrls } from "../../lib/webUrls";

export function Idle() {
  const { t } = useTranslation("app");
  return (
    <MessageScreen
      icon={Hourglass}
      tone={MessageTone.Brand}
      title={t("idle.title")}
      description={t("idle.description")}
    >
      <Button
        variant="focus"
        size="lg"
        onClick={() => void openUrl(webUrls.createLobby)}
        className="w-full"
      >
        {t("idle.create_lobby")}
        <ExternalLink className="size-4" />
      </Button>
    </MessageScreen>
  );
}
