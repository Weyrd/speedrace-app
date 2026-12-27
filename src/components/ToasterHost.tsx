import type { CSSProperties } from "react";
import { Toaster } from "sonner";

const TOASTER_STYLE: CSSProperties & Record<`--${string}`, string> = {
  "--width": "360px",
  "--normal-bg": "var(--color-sdr-surface-card)",
  "--normal-text": "var(--color-sdr-text-primary)",
  "--normal-border": "var(--color-sdr-edge)",
  "--border-radius": "var(--radius-sm)",
  fontFamily: "var(--font-sans)",
};

const TOAST_OPTIONS = { style: { fontSize: "0.875rem" } };

const TOASTER_OFFSET = { top: 60 };
const TOASTER_MOBILE_OFFSET = { top: 60, left: 20, right: 20 };

export function ToasterHost() {
  return (
    <Toaster
      theme="dark"
      position="top-center"
      duration={1750}
      visibleToasts={1}
      offset={TOASTER_OFFSET}
      mobileOffset={TOASTER_MOBILE_OFFSET}
      style={TOASTER_STYLE}
      toastOptions={TOAST_OPTIONS}
    />
  );
}
