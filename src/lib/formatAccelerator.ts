const isMac =
  typeof navigator !== "undefined" &&
  /Mac|iPhone|iPad/.test(navigator.platform);

export function formatAccelerator(accel: string): string {
  return accel
    .split("+")
    .map((part) => {
      switch (part) {
        case "CmdOrCtrl":
        case "CommandOrControl":
          return isMac ? "⌘" : "Ctrl";
        case "Ctrl":
        case "Control":
          return isMac ? "⌃" : "Ctrl";
        case "Alt":
          return isMac ? "⌥" : "Alt";
        case "Shift":
          return isMac ? "⇧" : "Shift";
        case "Super":
        case "Meta":
          return isMac ? "⌘" : "Win";
        default:
          return part;
      }
    })
    .join("+");
}
