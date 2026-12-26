import { loadCountdown, playSound, Sound } from "../../lib/sound";
import { ScreenName, type Screen } from "../../models/AppView";
import { PlayerStatus } from "../../models/Race";

export function soundBetween(
  before: Screen | undefined,
  after: Screen,
): Sound | null {
  const lobbyId = before?.name === ScreenName.Race ? before.lobby_id : null;
  if (after.name === ScreenName.Race) {
    return after.lobby_id === lobbyId ? null : Sound.LobbyEnter;
  }
  if (lobbyId === null) return null;
  if (after.name === ScreenName.Home) return Sound.LobbyClosed;
  if (after.name !== ScreenName.Result) return null;
  return after.result.player_status === PlayerStatus.Forfeited
    ? Sound.RaceForfeit
    : Sound.RaceFinish;
}

export function playScreenSound(
  before: Screen | undefined,
  after: Screen,
): void {
  const sound = soundBetween(before, after);
  if (sound) playSound(sound);
  if (sound === Sound.LobbyEnter) void loadCountdown();
}
