import { createPortal } from "react-dom";
import { Loader2, X, Monitor, AppWindow, RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import { AlertBanner, AlertTone } from "../../components/ui/AlertBanner";
import { Button } from "../../components/ui/button";
import { SectionHeader } from "../../components/ui/SectionHeader";
import {
  captureSupported,
  listMonitors,
  listWindows,
  monitorThumb,
  setSource,
  windowThumb,
} from "../../core/commands";
import { cn } from "../../lib/utils";
import { CaptureSourceKind, type CaptureSource } from "../../models/Stream";
import { SourceCard } from "./SourceCard";
import { Thumb } from "./Thumb";

export function SourcePicker({
  current,
  onClose,
}: {
  current: CaptureSource;
  onClose: () => void;
}) {
  const { t } = useTranslation("app");
  const { data: monitors = [] } = useQuery({
    queryKey: ["monitors"],
    queryFn: listMonitors,
  });
  const {
    data: windows = [],
    isLoading: windowsLoading,
    isFetching: windowsFetching,
    refetch: refetchWindows,
  } = useQuery({ queryKey: ["windows"], queryFn: listWindows });
  const { data: supported = true, isLoading: supportedLoading } = useQuery({
    queryKey: ["captureSupported"],
    queryFn: captureSupported,
    staleTime: Infinity,
  });

  const select = (source: CaptureSource) => {
    void setSource(source);
    onClose();
  };

  return createPortal(
    <div className="fixed inset-0 z-panel flex flex-col bg-sdr-surface-page">
      <div className="flex h-12 shrink-0 items-center justify-between bg-sdr-surface-darker px-5">
        <h1 className="font-display text-lg font-bold text-sdr-text-primary uppercase">
          {t("stream.source_picker_title")}
        </h1>
        <Button
          variant="ghost"
          size="icon"
          onClick={onClose}
          aria-label={t("stream.source_picker_close")}
        >
          <X className="size-4" />
        </Button>
      </div>

      {supportedLoading ? (
        <div className="flex flex-1 items-center justify-center">
          <Loader2 className="size-5 animate-spin text-sdr-text-subtle" />
        </div>
      ) : !supported ? (
        <div className="flex flex-1 flex-col justify-center px-5 py-6">
          <AlertBanner tone={AlertTone.Warn}>
            {t("stream.capture_unsupported")}
          </AlertBanner>
        </div>
      ) : (
        <div className="flex min-h-0 flex-1 flex-col gap-8 overflow-y-auto px-5 py-6">
          <section className="flex shrink-0 flex-col gap-3">
            <div className="flex h-8 items-center">
              <SectionHeader
                icon={Monitor}
                label={t("stream.tab_fullscreen")}
              />
            </div>
            <div className="grid grid-cols-2 gap-3">
              {monitors.map((m) => (
                <SourceCard
                  key={m.index}
                  selected={
                    current.kind === CaptureSourceKind.Monitor &&
                    current.index === m.index
                  }
                  label={
                    t("stream.monitor_option", {
                      index: m.index + 1,
                      width: m.width,
                      height: m.height,
                    }) + (m.primary ? t("stream.monitor_primary") : "")
                  }
                  onSelect={() =>
                    select({
                      kind: CaptureSourceKind.Monitor,
                      index: m.index,
                    })
                  }
                >
                  <Thumb
                    queryKey={["monitorThumb", m.index]}
                    fetcher={() => monitorThumb(m.index)}
                  />
                </SourceCard>
              ))}
            </div>
          </section>

          <section className="flex shrink-0 flex-col gap-3">
            <div className="flex h-8 items-center justify-between">
              <SectionHeader icon={AppWindow} label={t("stream.tab_windows")} />
              <Button
                variant="ghost"
                size="icon"
                onClick={() => void refetchWindows()}
                disabled={windowsFetching}
                aria-label={t("stream.refresh_windows")}
                title={t("stream.refresh_windows")}
                className="hover:bg-sdr-surface-card"
              >
                <RefreshCw
                  className={cn("size-4", windowsFetching && "animate-spin")}
                />
              </Button>
            </div>
            {windowsLoading ? (
              <div className="flex h-24 items-center justify-center">
                <Loader2 className="size-5 animate-spin text-sdr-text-subtle" />
              </div>
            ) : windows.length === 0 ? (
              <p className="text-sm text-sdr-text-muted">
                {t("stream.no_windows")}
              </p>
            ) : (
              <div className="grid grid-cols-2 gap-3">
                {windows.map((w) => (
                  <SourceCard
                    key={w.hwnd}
                    selected={
                      current.kind === CaptureSourceKind.Window &&
                      current.hwnd === w.hwnd
                    }
                    label={w.title}
                    sub={w.process_name}
                    onSelect={() =>
                      select({
                        kind: CaptureSourceKind.Window,
                        hwnd: w.hwnd,
                        title: w.title,
                      })
                    }
                  >
                    {w.iconic ? (
                      <div className="flex size-full items-center justify-center p-2">
                        <span className="text-center text-xs leading-snug text-sdr-text-subtle">
                          {t("stream.minimized_thumb")}
                        </span>
                      </div>
                    ) : (
                      <Thumb
                        queryKey={["windowThumb", w.hwnd]}
                        fetcher={() => windowThumb(w.hwnd)}
                      />
                    )}
                  </SourceCard>
                ))}
              </div>
            )}
          </section>
        </div>
      )}
    </div>,
    document.body,
  );
}
