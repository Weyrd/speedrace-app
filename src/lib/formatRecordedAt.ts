const DAY_MS = 24 * 60 * 60 * 1000;

const startOfDay = (date: Date) => new Date(date).setHours(0, 0, 0, 0);

export function formatRecordedAt(ms: number, language: string): string {
  const date = new Date(ms);
  const days = Math.round((startOfDay(date) - startOfDay(new Date())) / DAY_MS);
  const day =
    days === 0 || days === -1
      ? new Intl.RelativeTimeFormat(language, { numeric: "auto" }).format(
          days,
          "day",
        )
      : new Intl.DateTimeFormat(language, { dateStyle: "medium" }).format(date);
  const time = new Intl.DateTimeFormat(language, {
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  }).format(date);
  return `${day}, ${time}`;
}
