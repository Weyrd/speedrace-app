import { useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { useAppView } from "./core/appView";
import { DevToolbar } from "./dev/DevToolbar";
import { ScreenName, type AppView } from "./models/AppView";
import { Stage } from "./models/Race";
import { Banned } from "./modules/account/Banned";
import { Idle } from "./modules/account/Idle";
import { Login } from "./modules/account/Login";
import { ServerUnavailable } from "./modules/account/ServerUnavailable";
import { Finished } from "./modules/race/Finished";
import { Racing } from "./modules/race/Racing";
import { StreamSetup } from "./modules/race/StreamSetup";
import { WaitingForStart } from "./modules/race/WaitingForStart";
import { Training } from "./modules/training/Training";
import { UpdateChecker } from "./modules/update/UpdateChecker";
import { Footer } from "./modules/window/Footer";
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
  const screen = view?.screen;
  const tall = screen?.name === ScreenName.Race && screen.has_splits;

  useEffect(() => {
    void resizeWindow(tall);
  }, [tall]);

  return (
    <div className="h-screen bg-bg0 flex flex-col">
      {view && (
        <>
          <Header view={view} />
          <div className="flex-1 min-h-0 overflow-hidden">
            <CurrentScreen view={view} />
          </div>
          <Footer />
        </>
      )}
      <UpdateChecker required={screen?.name === ScreenName.Outdated} />
      <TrayHint />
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
