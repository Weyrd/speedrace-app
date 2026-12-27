import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import {
  X,
  Keyboard,
  RotateCcw,
  LogOut,
  Volume2,
  MonitorPlay,
  Clapperboard,
  FolderOpen,
  Languages,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/ui/button";
import { Checkbox } from "../../components/ui/Checkbox";
import { Field, Description } from "../../components/ui/Field";
import { LanguageFlag } from "../../components/ui/LanguageFlag";
import { Modal } from "../../components/ui/Modal";
import { SectionHeader } from "../../components/ui/SectionHeader";
import { Select } from "../../components/ui/Select";
import {
  logout,
  openReplayDir,
  pauseShortcut,
  pickReplayDir,
  setSettings,
} from "../../core/commands";
import { formatAccelerator } from "../../lib/formatAccelerator";
import { Language, setStoredLanguage } from "../../lib/language";
import {
  getSoundVolume,
  setSoundVolume,
  playSound,
  Sound,
} from "../../lib/sound";
import { toast } from "../../lib/toast";
import type { Settings } from "../../models/Settings";
import { ENCODER_LABELS, type Encoder } from "../../models/Stream";
import { eventToAccelerator, eventToLiveAccelerator } from "./shortcut";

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
  username,
  settings,
  encoders,
  finishSent,
  onClose,
}: {
  username: string | null;
  settings: Settings;
  encoders: Encoder[];
  finishSent: boolean;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation(["settings", "app", "common"]);
  const [capturing, setCapturing] = useState(false);
  const [liveCombo, setLiveCombo] = useState("");
  const [volume, setVolume] = useState(getSoundVolume);
  const [confirmingLogout, setConfirmingLogout] = useState(false);
  const showLogoutModal = confirmingLogout && finishSent;

  const change = (patch: Partial<Settings>) =>
    void setSettings({ ...settings, ...patch });

  const {
    shortcut,
    framerate: fps,
    encoder,
    replay_dir: replayDir,
    replay_autodelete: replayAutodelete,
    replay_casual: replayCasual,
    replay_delete_uploaded: replayDeleteUploaded,
    debug_stream: debugStream,
  } = settings;
  const resolution = settings.resolution === 1080 ? 1080 : 720;
  const preset = QUALITY_PRESETS[resolution];
  const safeBitrate =
    preset.bitrates.find((kbps) => kbps === settings.bitrate_kbps) ??
    preset.defaultBitrate;
  const detected = encoders[0];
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
    if (capturing || showLogoutModal) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [capturing, showLogoutModal, onClose]);

  const resetDefault = () => change({ shortcut: "" });

  const handleVolumeChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const v = Number(e.target.value) / 100;
    setVolume(v);
    setSoundVolume(v);
  };

  const handleLogout = () => {
    void logout().catch(() => toast.error(t("app:toast.logout_failed")));
    onClose();
  };

  return createPortal(
    <div className="fixed inset-0 z-panel flex flex-col bg-sdr-surface-page">
      <div className="flex h-12 shrink-0 items-center justify-between bg-sdr-surface-darker px-5">
        <h1 className="font-display text-lg font-bold text-sdr-text-primary uppercase">
          {t("tooltip")}
        </h1>
        <Button
          variant="ghost"
          size="icon"
          onClick={onClose}
          aria-label={t("close")}
        >
          <X className="size-4" />
        </Button>
      </div>

      <div className="flex min-h-0 flex-1 flex-col gap-8 overflow-y-auto px-5 py-6">
        <div className="flex flex-col gap-3">
          <SectionHeader icon={Languages} label={t("language_title")} />
          <div className="grid grid-cols-2 gap-2">
            {[
              { language: Language.En, name: "English" },
              { language: Language.Fr, name: "Français" },
            ].map(({ language, name }) => (
              <Button
                key={language}
                variant={
                  i18n.resolvedLanguage === language ? "focus" : "default"
                }
                onClick={() => {
                  setStoredLanguage(language);
                  void i18n.changeLanguage(language);
                }}
                lang={language}
                aria-pressed={i18n.resolvedLanguage === language}
              >
                <LanguageFlag language={language} />
                {name}
              </Button>
            ))}
          </div>
        </div>

        <div className="flex flex-col gap-3">
          <SectionHeader
            icon={Keyboard}
            label={t("finish_hotkey_title")}
            info={t("finish_hotkey_description")}
          />

          <div className="flex items-center gap-2">
            <Button
              variant={capturing ? "ready-off" : "default"}
              onClick={startCapture}
              className="h-10 flex-1"
            >
              {capturing
                ? liveCombo
                  ? formatAccelerator(liveCombo)
                  : " "
                : shortcut
                  ? formatAccelerator(shortcut)
                  : "-"}
            </Button>
            <Button
              variant="ghost"
              size="icon"
              onClick={resetDefault}
              title={t("reset_default")}
              aria-label={t("reset_default")}
              className="size-11 hover:bg-sdr-surface-card"
            >
              <RotateCcw className="size-4" />
            </Button>
          </div>
        </div>

        <div className="flex flex-col gap-3">
          <SectionHeader icon={Volume2} label={t("sound_title")} />
          <div className="flex items-center gap-3">
            <div className="group relative h-6 flex-1">
              <input
                type="range"
                min={0}
                max={100}
                value={Math.round(volume * 100)}
                onChange={handleVolumeChange}
                onPointerUp={() => playSound(Sound.LobbyEnter)}
                className="absolute inset-0 z-10 w-full cursor-pointer opacity-0"
              />
              <div className="absolute inset-x-2 top-1/2 h-1.5 -translate-y-1/2 rounded-full bg-sdr-edge">
                <div
                  className="h-full rounded-full bg-sdr-accent"
                  style={{ width: `${Math.round(volume * 100)}%` }}
                />
                <div
                  className="absolute top-1/2 size-4 -translate-x-1/2 -translate-y-1/2 rounded-full bg-sdr-accent group-has-focus-visible:ring-3 group-has-focus-visible:ring-sdr-accent/50"
                  style={{ left: `${Math.round(volume * 100)}%` }}
                />
              </div>
            </div>
            <span className="w-12 text-right text-sm font-semibold text-sdr-text-primary tabular-nums">
              {Math.round(volume * 100)}%
            </span>
          </div>
        </div>

        <div className="flex flex-col gap-3">
          <SectionHeader
            icon={MonitorPlay}
            label={t("stream_title")}
            info={t("stream_quality_note")}
          />
          <Field label={t("resolution_label")}>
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
          <div className="flex items-end gap-3">
            <Field label={t("framerate_label")} className="min-w-0 flex-1">
              <Select
                value={fps}
                onChange={(e) => change({ framerate: Number(e.target.value) })}
              >
                <option value={30}>30 fps</option>
                <option value={60}>60 fps</option>
              </Select>
            </Field>
            <Field label={t("bitrate_label")} className="min-w-0 flex-1">
              <Select
                value={safeBitrate}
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
              fps,
              size: gbPerHour(safeBitrate),
            })}
          </Description>
          <Field
            label={t("encoder_label")}
            info={
              detected
                ? t("encoder_detected_short", {
                    encoder: ENCODER_LABELS[detected],
                  })
                : t("encoder_detecting")
            }
          >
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
          <Checkbox
            checked={debugStream}
            onChange={(checked) => change({ debug_stream: checked })}
            label={t("debug_stream_label")}
            className="mt-1"
          />
        </div>

        <div className="flex flex-col gap-3">
          <SectionHeader icon={Clapperboard} label={t("replay_title")} />
          <span
            className="flex min-w-0 text-sm font-medium text-sdr-text-primary"
            title={replayDir}
          >
            {replayDir ? (
              <>
                <span className="truncate">{replayDir}</span>
                <span className="shrink-0 text-sdr-text-muted">
                  {replayDir.includes("\\") ? "\\" : "/"}****.mp4
                </span>
              </>
            ) : (
              t("replay_folder_unset")
            )}
          </span>
          <div className="grid grid-cols-2 gap-2">
            <Button variant="default" onClick={handlePickReplayDir}>
              {t("replay_change_folder")}
            </Button>
            <Button variant="default" onClick={() => void openReplayDir()}>
              <FolderOpen className="size-4" />
              {t("replay_open_folder")}
            </Button>
          </div>
          <Checkbox
            checked={replayCasual}
            onChange={(checked) => change({ replay_casual: checked })}
            label={t("replay_casual_label")}
            className="mt-1"
          />
          <Checkbox
            checked={replayAutodelete}
            onChange={(checked) => change({ replay_autodelete: checked })}
            label={t("replay_autodelete_label")}
          />
          <Checkbox
            checked={replayDeleteUploaded}
            onChange={(checked) => change({ replay_delete_uploaded: checked })}
            label={t("replay_delete_uploaded_label")}
          />
        </div>
      </div>

      {username !== null && (
        <div className="shrink-0 px-5 py-4">
          <Button
            variant="danger"
            onClick={
              finishSent ? () => setConfirmingLogout(true) : handleLogout
            }
            className="w-full"
          >
            <LogOut className="size-4" />
            {t("logout")}
          </Button>
        </div>
      )}

      {showLogoutModal && (
        <Modal
          open
          onOpenChange={(open) => !open && setConfirmingLogout(false)}
          layerClassName="z-panel"
        >
          <Modal.Title>{t("logout_pending_title")}</Modal.Title>
          <Modal.Description className="mt-2">
            {t("logout_pending_body")}
          </Modal.Description>
          <div className="mt-5 flex gap-2">
            <Button
              variant="darker"
              onClick={() => setConfirmingLogout(false)}
              className="flex-1"
            >
              {t("common:cancel")}
            </Button>
            <Button variant="danger" onClick={handleLogout} className="flex-1">
              {t("logout")}
            </Button>
          </div>
        </Modal>
      )}
    </div>,
    document.body,
  );
}
