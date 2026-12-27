import { useTranslation } from "react-i18next";
import { Loader2 } from "lucide-react";
import logo from "../../assets/logo.svg";
import { MessageScreen } from "../../components/MessageScreen";
import { Button } from "../../components/ui/button";
import { login } from "../../core/commands";
import { toast } from "../../lib/toast";

export function Login({ opening }: { opening: boolean }) {
  const { t } = useTranslation(["common", "app"]);
  return (
    <MessageScreen
      logo={logo}
      title={
        <>
          {t("common:brand")}
          <span className="text-sdr-accent">.</span>run
        </>
      }
    >
      <Button
        variant="focus"
        size="lg"
        onClick={() =>
          void login().catch(() => toast.error(t("app:toast.login_failed")))
        }
        className="w-full"
      >
        {opening && <Loader2 className="size-4 animate-spin" />}
        {opening ? t("app:login.connecting") : t("app:login.connect")}
      </Button>
    </MessageScreen>
  );
}
