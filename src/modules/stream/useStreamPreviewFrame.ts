import { useCallback, useRef, useState } from "react";
import { onPreview } from "../../core/events";

export const PreviewStatus = {
  Starting: "starting",
  Live: "live",
  Error: "error",
} as const;
type PreviewStatus = (typeof PreviewStatus)[keyof typeof PreviewStatus];

export function useStreamPreviewFrame() {
  const [status, setStatus] = useState<PreviewStatus>(PreviewStatus.Starting);
  const stopRef = useRef<(() => void) | null>(null);

  const attachImg = useCallback((node: HTMLImageElement | null) => {
    stopRef.current?.();
    stopRef.current = null;
    if (!node) return;
    stopRef.current = onPreview((event) => {
      if ("frame" in event) {
        node.src = `data:image/jpeg;base64,${event.frame}`;
        setStatus(PreviewStatus.Live);
      } else {
        setStatus(PreviewStatus.Error);
      }
    }).stop;
  }, []);

  return { status, attachImg };
}
