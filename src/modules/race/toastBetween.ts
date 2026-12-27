import i18n from "i18next";
import { toast } from "../../lib/toast";
import {
  LobbyClosedReason,
  ScreenName,
  type Screen,
} from "../../models/AppView";
import { StreamStatus } from "../../models/Stream";

export function showScreenToast(
  before: Screen | undefined,
  after: Screen,
): void {
  if (before?.name !== ScreenName.Race) return;
  if (after.name === ScreenName.Home) {
    const reason = after.closed_reason;
    if (reason !== null && reason !== LobbyClosedReason.Left) {
      toast.warning(i18n.t(`toast.lobby_closed.${reason}`, { ns: "app" }));
    }
    return;
  }
  if (after.name !== ScreenName.Race || after.lobby_id !== before.lobby_id)
    return;
  if (!before.finish_refused && after.finish_refused) {
    toast.error(
      i18n.t("toast.finish_refused", { ns: "app" }),
      i18n.t("toast.finish_refused_detail", { ns: "app" }),
    );
  }
  if (
    before.replay_error === null &&
    after.replay_error !== null &&
    after.started_at_ms !== null
  ) {
    toast.warning(
      i18n.t("toast.replay_stopped", { ns: "app" }),
      i18n.t(`replay.failure.${after.replay_error}`, { ns: "app" }),
    );
  }
  if (
    !before.autosplit.autosplitter_failed &&
    after.autosplit.autosplitter_failed
  ) {
    toast.warning(
      i18n.t("toast.autosplitter_failed", { ns: "app" }),
      i18n.t("toast.autosplitter_failed_detail", { ns: "app" }),
    );
  }
  const wasOnline =
    before.stream === StreamStatus.Live ||
    before.stream === StreamStatus.Reconnecting;
  if (
    wasOnline &&
    after.stream === StreamStatus.Off &&
    after.stream_error !== null
  ) {
    toast.error(
      i18n.t("toast.stream_error", { ns: "app" }),
      i18n.t(`stream.failure.${after.stream_error}`, { ns: "app" }),
    );
  }
}
