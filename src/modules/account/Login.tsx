import { useTranslation } from "react-i18next";
import { Button } from "../../components/ui/button";
import { login } from "../../core/commands";

export function Login({ opening }: { opening: boolean }) {
  const { t } = useTranslation(["common", "app"]);
  return (
    <div className="h-full flex flex-col items-center justify-center gap-3 px-6 py-10">
      <span className="text-3xl font-bold tracking-wide text-text font-mono">
        {t("common:brand")}
        <span className="text-accent">.</span>run
      </span>

      <div className="w-full flex flex-col items-center gap-2 pt-10">
        <Button
          variant="success"
          size="lg"
          onClick={() => void login()}
          className="w-full"
        >
          {opening ? t("app:login.connecting") : t("app:login.connect")}
        </Button>
      </div>
    </div>
  );
}
