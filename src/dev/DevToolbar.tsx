import { useState, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { ChevronUp } from "lucide-react";
import { Button } from "../components/ui/button";
import { useAppView, VIEW_KEY } from "../core/appView";
import { playSound, Sound } from "../lib/sound";
import { cn } from "../lib/utils";
import {
  ConnectionStatus,
  ScreenName,
  type AppView,
  type Screen,
} from "../models/AppView";
import { RaceType } from "../models/Race";
import {
  DEFAULT_MOCK_OPTIONS,
  DEV_SCREENS,
  DEV_UPLOADS,
  DevScreen,
  MOCK_USERNAME,
  MockResult,
  MockUploads,
  SIGNED_IN_SCREENS,
  type MockOptions,
} from "./devScreens";

const SCREEN_LABELS: Record<DevScreen, string> = {
  [DevScreen.Login]: "Login",
  [DevScreen.Connecting]: "Connecting",
  [DevScreen.Home]: "Home",
  [DevScreen.Setup]: "Setup",
  [DevScreen.Waiting]: "Waiting",
  [DevScreen.Racing]: "Race",
  [DevScreen.Training]: "Training",
  [DevScreen.Result]: "Result",
  [DevScreen.Unavailable]: "Server down",
  [DevScreen.Banned]: "Banned",
  [DevScreen.Outdated]: "Outdated",
};

const RACE_TYPE_LABELS: Record<RaceType, string> = {
  [RaceType.Casual]: "Casual",
  [RaceType.Ranked]: "Ranked",
  [RaceType.Bingo]: "Bingo",
};

const RESULT_LABELS: Record<MockResult, string> = {
  [MockResult.First]: "1st",
  [MockResult.Placed]: "4th",
  [MockResult.Forfeit]: "DNF",
};

const LINK_LABELS: Record<ConnectionStatus, string> = {
  [ConnectionStatus.Connected]: "Connected",
  [ConnectionStatus.Connecting]: "Retrying",
  [ConnectionStatus.Disconnected]: "Lost",
};

const UPLOADS_LABELS: Record<MockUploads, string> = {
  [MockUploads.None]: "None",
  [MockUploads.Waiting]: "Waiting",
  [MockUploads.Failed]: "Failed",
};

const SOUND_LABELS: Record<Sound, string> = {
  [Sound.LobbyEnter]: "Enter",
  [Sound.LobbyClosed]: "Closed",
  [Sound.Countdown3]: "3",
  [Sound.Countdown2]: "2",
  [Sound.Countdown1]: "1",
  [Sound.CountdownGo]: "Go",
  [Sound.RaceFinish]: "Finish",
  [Sound.RaceForfeit]: "Forfeit",
};

function devScreenOf(screen: Screen | undefined): DevScreen {
  if (!screen) return DevScreen.Login;
  if (screen.name === ScreenName.Race) return screen.stage;
  if (screen.name === ScreenName.Login && screen.opening)
    return DevScreen.Connecting;
  return screen.name;
}

function Group({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-2">
      <span className="text-xs font-semibold tracking-wider text-sdr-text-subtle uppercase">
        {label}
      </span>
      {children}
    </div>
  );
}

function Choice<Value extends string>({
  labels,
  value,
  onChange,
}: {
  labels: Record<Value, string>;
  value: Value;
  onChange: (value: Value) => void;
}) {
  return (
    <div className="grid grid-cols-3 gap-1">
      {(Object.keys(labels) as Value[]).map((option) => (
        <Button
          key={option}
          size="sm"
          variant={option === value ? "focus" : "default"}
          aria-pressed={option === value}
          onClick={() => onChange(option)}
        >
          {labels[option]}
        </Button>
      ))}
    </div>
  );
}

export function DevToolbar() {
  const client = useQueryClient();
  const current = devScreenOf(useAppView()?.screen);
  const [open, setOpen] = useState(false);
  const [options, setOptions] = useState(DEFAULT_MOCK_OPTIONS);

  function goToScreen(name: DevScreen, next: MockOptions = options) {
    const signedIn = SIGNED_IN_SCREENS.has(name);
    client.setQueryData<AppView>(VIEW_KEY, (view) => {
      if (!view) return view;
      const screen = DEV_SCREENS[name](next, view.settings);
      return {
        ...view,
        username: signedIn ? MOCK_USERNAME : null,
        connection: signedIn ? next.link : ConnectionStatus.Disconnected,
        was_connected: true,
        uploads: signedIn ? DEV_UPLOADS[next.uploads]() : [],
        uploads_paused: screen.name === ScreenName.Race,
        screen,
      };
    });
  }

  function change(patch: Partial<MockOptions>) {
    const next = { ...options, ...patch };
    setOptions(next);
    goToScreen(current, next);
  }

  return (
    <div className="relative z-dev shrink-0">
      {open && (
        <div className="absolute inset-x-0 bottom-full flex max-h-130 flex-col gap-4 overflow-y-auto bg-sdr-surface-darker px-5 py-3 shadow-lg">
          <Group label="Screen">
            <Choice
              labels={SCREEN_LABELS}
              value={current}
              onChange={(name) => {
                goToScreen(name);
                setOpen(false);
              }}
            />
          </Group>
          <Group label="Race type">
            <Choice
              labels={RACE_TYPE_LABELS}
              value={options.raceType}
              onChange={(raceType) => change({ raceType })}
            />
          </Group>
          <Group label="Result">
            <Choice
              labels={RESULT_LABELS}
              value={options.result}
              onChange={(result) => change({ result })}
            />
          </Group>
          <Group label="Server link">
            <Choice
              labels={LINK_LABELS}
              value={options.link}
              onChange={(link) => change({ link })}
            />
          </Group>
          <Group label="Uploads">
            <Choice
              labels={UPLOADS_LABELS}
              value={options.uploads}
              onChange={(uploads) => change({ uploads })}
            />
          </Group>
          <Group label="Sound">
            <div className="grid grid-cols-4 gap-1">
              {Object.values(Sound).map((sound) => (
                <Button
                  key={sound}
                  size="sm"
                  variant="default"
                  onClick={() => playSound(sound)}
                >
                  {SOUND_LABELS[sound]}
                </Button>
              ))}
            </div>
          </Group>
        </div>
      )}
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex h-8 w-full cursor-pointer items-center gap-3 bg-sdr-edge px-5 text-xs font-semibold tracking-wider uppercase"
      >
        <span className="text-sdr-accent">DEV</span>
        <span className="text-sdr-text-muted">{SCREEN_LABELS[current]}</span>
        <ChevronUp
          className={cn(
            "ml-auto size-4 text-sdr-text-muted transition-transform",
            open && "rotate-180",
          )}
        />
      </button>
    </div>
  );
}
