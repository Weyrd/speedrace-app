import { useTranslation } from "react-i18next";
import { Ban } from "lucide-react";
import { MessageScreen, MessageTone } from "../../components/MessageScreen";
import { Button } from "../../components/ui/button";
import { logout } from "../../core/commands";
import { toast } from "../../lib/toast";

export function Banned() {
  const { t } = useTranslation("app");
  return (
    <MessageScreen
      icon={Ban}
      tone={MessageTone.Danger}
      title={t("banned.title")}
      description={t("banned.description")}
    >
      <Button
        variant="default"
        size="lg"
        onClick={() =>
          void logout().catch(() => toast.error(t("toast.logout_failed")))
        }
        className="w-full"
      >
        {t("banned.logout")}
      </Button>
    </MessageScreen>
  );
}
