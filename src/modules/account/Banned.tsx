import { useTranslation } from "react-i18next";
import { Ban } from "lucide-react";
import { MessageScreen } from "../../components/MessageScreen";
import { Button } from "../../components/ui/button";
import { logout } from "../../core/commands";

export function Banned() {
  const { t } = useTranslation("app");
  return (
    <MessageScreen
      icon={<Ban size={40} className="text-red" />}
      title={t("banned.title")}
      description={t("banned.description")}
    >
      <Button
        variant="default"
        onClick={() => void logout()}
        className="mt-2 text-sm"
      >
        {t("banned.logout")}
      </Button>
    </MessageScreen>
  );
}
