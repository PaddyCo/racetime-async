/** `1:02:03`, or `1:02:03.4` with tenths. Rounds down, like a stopwatch. */
export function formatTime(ms: number, tenths = false): string {
  const total = Math.floor(ms / 100);
  const seconds = Math.floor(total / 10);
  const pad = (n: number) => String(n).padStart(2, "0");
  const base = `${Math.floor(seconds / 3600)}:${pad(Math.floor(seconds / 60) % 60)}:${pad(seconds % 60)}`;
  return tenths ? `${base}.${total % 10}` : base;
}

const DAY = 24 * 60 * 60 * 1000;

/** How long ago a race was held; old seeds may no longer be available. */
export function formatAge(startedAt: number, now = Date.now()): string {
  const days = Math.floor((now - startedAt) / DAY);
  if (days < 1) return "today";
  const relative = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
  if (days < 60) return relative.format(-days, "day");
  if (days < 730) return relative.format(-Math.floor(days / 30.44), "month");
  return relative.format(-Math.floor(days / 365.25), "year");
}
