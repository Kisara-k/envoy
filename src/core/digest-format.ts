const weekday = new Intl.DateTimeFormat(undefined, { weekday: "long", day: "numeric", month: "long" });
const short = new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short", year: "numeric" });

/** A `YYYY-MM-DD` day as a local date at midnight. */
export function dateOf(day: string): Date {
  const [y, m, d] = day.split("-").map(Number);
  return new Date(y, m - 1, d);
}

export function longDay(day: string): string {
  return weekday.format(dateOf(day));
}

export function shortDay(day: string): string {
  return short.format(dateOf(day));
}

/** Whole days from today to `day`; negative when it has passed. */
export function daysUntil(day: string, now = new Date()): number {
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  return Math.round((dateOf(day).getTime() - today.getTime()) / 86_400_000);
}

/** How far a deadline is, in words. */
export function deadlineText(day: string, now = new Date()): string {
  const days = daysUntil(day, now);
  if (days < 0) return "Passed";
  if (days === 0) return "Today";
  if (days === 1) return "Tomorrow";
  return `In ${days} days`;
}

/** How long ago something happened, coarsely. */
export function ago(ms: number, now = Date.now()): string {
  const minutes = Math.max(0, Math.round((now - ms) / 60_000));
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.round(hours / 24);
  return days === 1 ? "yesterday" : `${days} days ago`;
}

export function every(minutes: number): string {
  if (minutes < 60) return `Every ${minutes} min`;
  if (minutes % 1440 === 0) return minutes === 1440 ? "Daily" : `Every ${minutes / 1440} days`;
  const hours = minutes / 60;
  return Number.isInteger(hours) ? (hours === 1 ? "Hourly" : `Every ${hours} h`) : `Every ${minutes} min`;
}

export function cost(usd: number, unknown: boolean): string {
  if (unknown) return "Cost unknown";
  return usd < 0.005 ? "Under $0.01" : `About $${usd.toFixed(2)}`;
}
