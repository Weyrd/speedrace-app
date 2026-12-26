import { useState } from "react";
import { createPortal } from "react-dom";
import { Loader2, X, Monitor, AppWindow, RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import { Button } from "../../components/ui/button";
import {
  captureSupported,
  listMonitors,
  listWindows,
  monitorThumb,
  setSource,
  windowThumb,
} from "../../core/commands";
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
  const [tab, setTab] = useState<CaptureSource["kind"]>(
    CaptureSourceKind.Window,
  );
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
    <div className="fixed inset-0 z-panel flex flex-col bg-bg0">
      <div className="flex items-center justify-between px-4 py-3 border-b border-border">
        <span className="flex items-center gap-2 text-xs font-mono tracking-wide text-muted">
          <Monitor size={14} className="text-dim" />
          {t("stream.source_picker_title")}
        </span>
        <Button
          variant="ghost"
          size="icon"
          onClick={onClose}
          aria-label={t("stream.source_picker_close")}
        >
          <X size={16} />
        </Button>
      </div>

      {supportedLoading ? (
        <div className="flex-1 flex items-center justify-center">
          <Loader2 size={18} className="animate-spin text-dim" />
        </div>
      ) : !supported ? (
        <div className="flex-1 flex items-center justify-center px-4">
          <p className="text-2xs text-dim font-mono tracking-wide text-center">
            {t("stream.capture_unsupported")}
          </p>
        </div>
      ) : (
        <>
          <div className="flex gap-2 px-4 pt-3">
            <Button
              variant={tab === CaptureSourceKind.Window ? "primary" : "outline"}
              onClick={() => setTab(CaptureSourceKind.Window)}
              className="flex-1 py-2"
            >
              <AppWindow size={13} />
              {t("stream.tab_windows")}
            </Button>
            <Button
              variant={
                tab === CaptureSourceKind.Monitor ? "primary" : "outline"
              }
              onClick={() => setTab(CaptureSourceKind.Monitor)}
              className="flex-1 py-2"
            >
              <Monitor size={13} />
              {t("stream.tab_fullscreen")}
            </Button>
            {tab === CaptureSourceKind.Window && (
              <Button
                variant="outline"
                size="sm"
                onClick={() => void refetchWindows()}
                disabled={windowsFetching}
                aria-label={t("stream.refresh_windows")}
                title={t("stream.refresh_windows")}
              >
                <RefreshCw
                  size={13}
                  className={windowsFetching ? "animate-spin" : undefined}
                />
              </Button>
            )}
          </div>

          <div className="flex-1 overflow-y-auto px-4 py-3">
            {tab === CaptureSourceKind.Monitor ? (
              <div className="grid grid-cols-2 gap-2">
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
            ) : (
              <>
                {windowsLoading ? (
                  <div className="h-full flex items-center justify-center">
                    <Loader2 size={18} className="animate-spin text-dim" />
                  </div>
                ) : windows.length === 0 ? (
                  <p className="text-2xs text-dim font-mono tracking-wide text-center py-6">
                    {t("stream.no_windows")}
                  </p>
                ) : (
                  <div className="grid grid-cols-2 gap-2">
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
                          <div className="w-full h-full flex items-center justify-center p-2">
                            <span className="text-2xs text-dim font-mono tracking-wide text-center leading-snug">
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
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => setTab(CaptureSourceKind.Monitor)}
                  className="mt-3 w-full whitespace-normal text-center"
                >
                  {t("stream.fullscreen_hint")}
                </Button>
              </>
            )}
          </div>
        </>
      )}
    </div>,
    document.body,
  );
}
