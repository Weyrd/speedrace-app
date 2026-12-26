export const StreamStatus = {
  Off: "off",
  Connecting: "connecting",
  Live: "live",
  Reconnecting: "reconnecting",
} as const;
export type StreamStatus = (typeof StreamStatus)[keyof typeof StreamStatus];

export const Encoder = {
  X264: "libx264",
  Nvenc: "h264_nvenc",
  Amf: "h264_amf",
} as const;
export type Encoder = (typeof Encoder)[keyof typeof Encoder];

export const ENCODER_LABELS: Record<Encoder, string> = {
  [Encoder.X264]: "CPU (x264)",
  [Encoder.Nvenc]: "NVIDIA (NVENC)",
  [Encoder.Amf]: "AMD (AMF)",
};

export const CaptureSourceKind = {
  Monitor: "monitor",
  Window: "window",
} as const;

export type CaptureSource =
  | { kind: typeof CaptureSourceKind.Monitor; index: number }
  | { kind: typeof CaptureSourceKind.Window; hwnd: number; title: string };

export interface MonitorInfo {
  index: number;
  width: number;
  height: number;
  primary: boolean;
}

export interface WindowInfo {
  hwnd: number;
  title: string;
  process_name: string;
  iconic: boolean;
}

export type PreviewEvent = { frame: string } | { error: string };

type StreamErrorCode =
  | "NOT_IN_STREAM_SETUP"
  | "NO_WHIP_URL"
  | "FFMPEG_MISSING"
  | "CAPTURE_FAILED"
  | "FFMPEG_SPAWN"
  | "FFMPEG_REJECTED_ARGS"
  | "NOT_LIVE"
  | "STREAM_READY_FAILED";

export interface StreamError {
  code: StreamErrorCode;
  detail?: string;
}
