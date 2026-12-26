import { useQueryClient } from "@tanstack/react-query";
import { Button } from "../components/ui/button";
import { useAppView, VIEW_KEY } from "../core/appView";
import { playSound, Sound } from "../lib/sound";
import { ScreenName, type AppView } from "../models/AppView";
import { DEV_SCREENS } from "./devScreens";

export function DevToolbar() {
  const client = useQueryClient();
  const screen = useAppView()?.screen;
  const current =
    screen?.name === ScreenName.Race ? screen.stage : screen?.name;

  return (
    <div className="bottom-0 left-0 right-0 bg-bg1 border-t border-border px-2 py-1 flex gap-1 flex-wrap z-dev">
      {" "}
      <span className="text-2xs text-dim font-mono tracking-wide self-center mr-1">
        DEV
      </span>
      {Object.entries(DEV_SCREENS).map(([name, screen]) => (
        <Button
          key={name}
          size="tag"
          variant={current === name ? "primary" : "outline"}
          onClick={() =>
            client.setQueryData<AppView>(
              VIEW_KEY,
              (view) => view && { ...view, screen: screen() },
            )
          }
        >
          {name}
        </Button>
      ))}
      <span className="text-2xs text-dim font-mono tracking-wide self-center mx-1">
        SND
      </span>
      {Object.values(Sound).map((s) => (
        <Button key={s} size="tag" onClick={() => playSound(s)}>
          {s}
        </Button>
      ))}
    </div>
  );
}
