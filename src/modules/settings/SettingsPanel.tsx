import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import {
  X,
  Settings as SettingsIcon,
  Keyboard,
  RotateCcw,
  LogOut,
  Volume2,
  MonitorPlay,
  Clapperboard,
  FolderOpen,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/ui/button";
import { Checkbox } from "../../components/ui/Checkbox";
import { Field, Description } from "../../components/ui/Field";
import { SectionHeader } from "../../components/ui/SectionHeader";
import { Select } from "../../components/ui/Select";
import {
  logout,
  openReplayDir,
  pauseShortcut,
  pickReplayDir,
  setSettings,
} from "../../core/commands";
import {
  getSoundVolume,
  setSoundVolume,
  playSound,
  Sound,
} from "../../lib/sound";
import { cn } from "../../lib/utils";
import type { Settings } from "../../models/Settings";
import { ENCODER_LABELS, type Encoder } from "../../models/Stream";
import {
  eventToAccelerator,
  eventToLiveAccelerator,
  formatAccelerator,
} from "./shortcut";

const QUALITY_PRESETS = {
  720: { bitrates: [1500, 2000, 2500], defaultBitrate: 2000 },
  1080: { bitrates: [3000, 4500, 6000], defaultBitrate: 4500 },
} as const;

const REPLAY_AUDIO_KBPS = 160;

function gbPerHour(bitrateKbps: number): string {
  const bytes = ((bitrateKbps + REPLAY_AUDIO_KBPS) * 1000 * 3600) / 8;
  return (bytes / 1024 ** 3).toFixed(1);
}

const AUTO = "auto";

export function SettingsPanel({
  settings,
  encoders,
  onClose,
}: {
  settings: Settings;
  encoders: Encoder[];
  onClose: () => void;
}) {
  const { t } = useTranslation("settings");
  const [capturing, setCapturing] = useState(false);
  const [liveCombo, setLiveCombo] = useState("");
  const [volume, setVolume] = useState(getSoundVolume);

  const change = (patch: Partial<Settings>) =>
    void setSettings({ ...settings, ...patch });

  const { shortcut, framerate, encoder } = settings;
  const resolution = settings.resolution === 1080 ? 1080 : 720;
  const preset = QUALITY_PRESETS[resolution];
  const bitrate =
    preset.bitrates.find((kbps) => kbps === settings.bitrate_kbps) ??
    preset.defaultBitrate;
  const encoderChoices =
    encoder && !encoders.includes(encoder) ? [...encoders, encoder] : encoders;

  const handleQualityChange = (next: 720 | 1080) =>
    change({
      resolution: next,
      bitrate_kbps: QUALITY_PRESETS[next].defaultBitrate,
    });

  const handlePickReplayDir = async () => {
    const dir = await pickReplayDir();
    if (dir) change({ replay_dir: dir });
  };

  const startCapture = () => {
    setLiveCombo("");
    setCapturing(true);
  };

  useEffect(() => {
    if (!capturing) return;
    void pauseShortcut(true);
    return () => void pauseShortcut(false);
  }, [capturing]);

  useEffect(() => {
    if (!capturing) return;

    let candidate: string | null = null;

    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();

      if (e.code === "Escape") {
        setCapturing(false);
        return;
      }

      setLiveCombo(eventToLiveAccelerator(e));
      const accel = eventToAccelerator(e);
      if (accel) candidate = accel;
    };

    const onKeyUp = (e: KeyboardEvent) => {
      e.preventDefault();
      if (!candidate) return;
      void setSettings({ ...settings, shortcut: candidate });
      setCapturing(false);
    };

    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("keyup", onKeyUp, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp, true);
    };
  }, [capturing, settings]);

  useEffect(() => {
    if (capturing) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [capturing, onClose]);

  const handleVolumeChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const v = Number(e.target.value) / 100;
    setVolume(v);
    setSoundVolume(v);
  };

  const handleLogout = () => {
    void logout();
    onClose();
  };

  return createPortal(
    <div className="fixed inset-0 z-panel flex flex-col bg-bg0">
      <div className="flex items-center justify-between px-4 py-3 border-b border-border">
        <SectionHeader icon={SettingsIcon} label={t("tooltip")} />
        <Button
          variant="ghost"
          size="icon"
          onClick={onClose}
          aria-label={t("close")}
        >
          <X size={16} />
        </Button>
      </div>

      <div className="flex-1 min-h-0 overflow-y-auto flex flex-col gap-4 px-5 py-5">
        <div className="flex flex-col gap-2">
          <SectionHeader icon={Keyboard} label={t("finish_hotkey_title")} />
          <Description>{t("finish_hotkey_description")}</Description>

          <div className="flex items-center gap-2 mt-1">
            <Button
              onClick={startCapture}
              className={cn(
                "flex-1 h-10",
                capturing
                  ? "border-green text-green hover:border-green ring-1 ring-green/40"
                  : "text-text hover:border-dim",
              )}
            >
              {capturing
                ? liveCombo
                  ? formatAccelerator(liveCombo)
                  : " "
                : formatAccelerator(shortcut)}
            </Button>
            <Button
              variant="ghost"
              onClick={() => change({ shortcut: "" })}
              title={t("reset_default")}
              aria-label={t("reset_default")}
              className="h-10 w-10 border border-border"
            >
              <RotateCcw size={14} />
            </Button>
          </div>
        </div>

        <div className="flex flex-col gap-2">
          <SectionHeader icon={Volume2} label={t("sound_title")} />
          <Description>{t("sound_description")}</Description>
          <div className="flex items-center gap-3 mt-1">
            <input
              type="range"
              min={0}
              max={100}
              value={Math.round(volume * 100)}
              onChange={handleVolumeChange}
              onPointerUp={() => playSound(Sound.LobbyEnter)}
              className="flex-1 accent-accent cursor-pointer"
            />
            <span className="w-10 text-right text-xs font-mono tracking-wide tabular-nums text-text">
              {Math.round(volume * 100)}%
            </span>
          </div>
        </div>

        <div className="flex flex-col gap-2">
          <SectionHeader icon={MonitorPlay} label={t("stream_title")} />
          <Description>{t("stream_description")}</Description>
          <Field label={t("resolution_label")} className="mt-1">
            <Select
              value={resolution}
              onChange={(e) =>
                handleQualityChange(Number(e.target.value) as 720 | 1080)
              }
            >
              <option value={720}>720p</option>
              <option value={1080}>1080p</option>
            </Select>
          </Field>
          <div className="flex items-center gap-3">
            <Field label={t("framerate_label")} className="flex-1">
              <Select
                value={framerate}
                onChange={(e) => change({ framerate: Number(e.target.value) })}
              >
                <option value={30}>30 fps</option>
                <option value={60}>60 fps</option>
              </Select>
            </Field>
            <Field label={t("bitrate_label")} className="flex-1">
              <Select
                value={bitrate}
                onChange={(e) =>
                  change({ bitrate_kbps: Number(e.target.value) })
                }
              >
                {preset.bitrates.map((kbps) => (
                  <option key={kbps} value={kbps}>
                    {kbps} kbps
                  </option>
                ))}
              </Select>
            </Field>
          </div>
          <Description>
            {t("stream_size_hint", {
              resolution,
              fps: framerate,
              size: gbPerHour(bitrate),
            })}
          </Description>
          <Description>{t("stream_quality_note")}</Description>
          <Field label={t("encoder_label")} className="mt-1">
            <Select
              value={encoder ?? AUTO}
              onChange={(e) =>
                change({
                  encoder:
                    encoderChoices.find((c) => c === e.target.value) ?? null,
                })
              }
            >
              <option value={AUTO}>{t("encoder_auto")}</option>
              {encoderChoices.map((c) => (
                <option key={c} value={c}>
                  {encoders.length > 0 && !encoders.includes(c)
                    ? `${ENCODER_LABELS[c]} (${t("encoder_unavailable")})`
                    : ENCODER_LABELS[c]}
                </option>
              ))}
            </Select>
          </Field>
          <Description>
            {encoders.length > 0
              ? t("encoder_detected", { encoder: ENCODER_LABELS[encoders[0]] })
              : t("encoder_detecting")}
          </Description>
          <Checkbox
            checked={settings.debug_stream}
            onChange={(checked) => change({ debug_stream: checked })}
            label={t("debug_stream_label")}
            className="mt-1"
          />
        </div>

        <div className="flex flex-col gap-2">
          <SectionHeader icon={Clapperboard} label={t("replay_title")} />
          <Description>{t("replay_description")}</Description>
          <div className="flex items-center gap-2 mt-1">
            <span
              className="flex-1 truncate rounded-sm border border-border bg-bg2 px-2 py-2 text-2xs font-mono text-text"
              title={settings.replay_dir}
            >
              {settings.replay_dir || t("replay_folder_unset")}
            </span>
            <Button
              variant="outline"
              onClick={() => void handlePickReplayDir()}
              className="px-3 border-dim"
            >
              {t("replay_change_folder")}
            </Button>
            <Button
              variant="outline"
              onClick={() => void openReplayDir()}
              className="px-3 border-dim"
            >
              <FolderOpen size={14} />
              {t("replay_open_folder")}
            </Button>
          </div>
          <Checkbox
            checked={settings.replay_casual}
            onChange={(checked) => change({ replay_casual: checked })}
            label={t("replay_casual_label")}
            className="mt-1"
          />
          <Checkbox
            checked={settings.replay_autodelete}
            onChange={(checked) => change({ replay_autodelete: checked })}
            label={t("replay_autodelete_label")}
          />
          <Checkbox
            checked={settings.replay_delete_uploaded}
            onChange={(checked) => change({ replay_delete_uploaded: checked })}
            label={t("replay_delete_uploaded_label")}
          />
        </div>
      </div>

      <div className="px-5 py-4 border-t border-border">
        <Button variant="danger" onClick={handleLogout} className="w-full h-10">
          <LogOut size={14} />
          {t("logout")}
        </Button>
      </div>
    </div>,
    document.body,
  );
}
