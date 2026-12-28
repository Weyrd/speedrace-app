import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { AlertBanner, AlertTone } from "./components/ui/AlertBanner";
import { ToasterHost } from "./components/ToasterHost";
import { useAppView } from "./core/appView";
import { DevToolbar } from "./dev/DevToolbar";
import { ConnectionStatus, ScreenName, type AppView } from "./models/AppView";
import { Stage } from "./models/Race";
import { Banned } from "./modules/account/Banned";
import { Idle } from "./modules/account/Idle";
import { Login } from "./modules/account/Login";
import { ServerUnavailable } from "./modules/account/ServerUnavailable";
import { Finished } from "./modules/race/Finished";
import { Racing } from "./modules/race/Racing";
import { StreamSetup } from "./modules/race/StreamSetup";
import { Uploads } from "./modules/race/Uploads";
import { WaitingForStart } from "./modules/race/WaitingForStart";
import { Training } from "./modules/training/Training";
import { UpdateChecker } from "./modules/update/UpdateChecker";
import { Header } from "./modules/window/Header";
import { TrayHint } from "./modules/window/TrayHint";

const WIN_TALL = new LogicalSize(400, 740);
const WIN_NORMAL = new LogicalSize(400, 600);

async function resizeWindow(tall: boolean) {
  const win = getCurrentWindow();
  if (await win.isFullscreen()) return;
  await win.setSize(tall ? WIN_TALL : WIN_NORMAL);
}

export default function App() {
  const view = useAppView();
  const { t } = useTranslation("app");
  const screen = view?.screen;
  const tall =
    screen?.name === ScreenName.Training ||
    (screen?.name === ScreenName.Race && screen.has_splits);

  useEffect(() => {
    void resizeWindow(tall);
  }, [tall]);

  const offline =
    view &&
    view.was_connected &&
    view.username !== null &&
    view.connection !== ConnectionStatus.Connected &&
    screen?.name !== ScreenName.Login &&
    screen?.name !== ScreenName.Unavailable &&
    screen?.name !== ScreenName.Banned &&
    screen?.name !== ScreenName.Outdated;
  const isReconnecting = view?.connection === ConnectionStatus.Connecting;

  return (
    <div className="flex h-screen flex-col bg-sdr-surface-page">
      {view && (
        <Header
          view={view}
          actions={
            <Uploads uploads={view.uploads} paused={view.uploads_paused} />
          }
        />
      )}
      <div className="relative min-h-0 flex-1 overflow-hidden">
        {view && <CurrentScreen view={view} />}
        <UpdateChecker required={screen?.name === ScreenName.Outdated} />
        {offline && (
          <AlertBanner
            tone={isReconnecting ? AlertTone.Warn : AlertTone.Danger}
            className="absolute inset-x-3 top-3 shadow-lg"
          >
            {isReconnecting
              ? t("connection.reconnecting")
              : t("connection.lost")}
          </AlertBanner>
        )}
      </div>
      <TrayHint />
      <ToasterHost />
      {import.meta.env.DEV && <DevToolbar />}
    </div>
  );
}

function CurrentScreen({ view }: { view: AppView }) {
  const { screen, settings, source } = view;
  switch (screen.name) {
    case ScreenName.Login:
      return <Login opening={screen.opening} />;
    case ScreenName.Home:
      return <Idle />;
    case ScreenName.Race:
      if (screen.started_at_ms !== null) {
        return (
          <Racing
            key={screen.lobby_id}
            race={screen}
            startedAtMs={screen.started_at_ms}
            debugStream={settings.debug_stream}
            shortcut={settings.shortcut}
          />
        );
      }
      return screen.stage === Stage.Waiting ? (
        <WaitingForStart
          key={screen.lobby_id}
          race={screen}
          debugStream={settings.debug_stream}
        />
      ) : (
        <StreamSetup
          key={screen.lobby_id}
          race={screen}
          source={source}
          debugStream={settings.debug_stream}
        />
      );
    case ScreenName.Training:
      return <Training key={screen.session_id} training={screen} />;
    case ScreenName.Result:
      return <Finished race={screen} />;
    case ScreenName.Unavailable:
      return <ServerUnavailable retrying={screen.retrying} />;
    case ScreenName.Banned:
      return <Banned />;
    case ScreenName.Outdated:
      return null;
  }
}
