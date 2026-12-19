/** `1:02:03`, or `1:02:03.4` with tenths. Rounds down, like a stopwatch. */
export function formatTime(ms: number, tenths = false): string {
  const total = Math.floor(ms / 100);
  const seconds = Math.floor(total / 10);
  const pad = (n: number) => String(n).padStart(2, "0");
  const base = `${Math.floor(seconds / 3600)}:${pad(Math.floor(seconds / 60) % 60)}:${pad(seconds % 60)}`;
  return tenths ? `${base}.${total % 10}` : base;
}

/** Read `1:23:45`, `23:45` or either with decimals into milliseconds. */
export function parseTime(text: string): number | undefined {
  const match = /^(?:(\d{1,3}):)?(\d{1,2}):(\d{2})(?:\.(\d{1,3}))?$/.exec(text.trim());
  if (!match) return undefined;
  const [, hours = "0", minutes = "", seconds = "", fraction = ""] = match;
  if (Number(minutes) > 59 || Number(seconds) > 59) return undefined;
  const total = (Number(hours) * 60 + Number(minutes)) * 60 + Number(seconds);
  return total * 1000 + Number(fraction.padEnd(3, "0")) || undefined;
}

export const formatPercent = (share: number | null) =>
  share === null ? "–" : `${Math.round(share * 100)}%`;

export const formatScore = (score: number | null) => score?.toLocaleString("en") ?? "n/a";

/** `+56`, `−12` or `±0`. */
export function formatChange({ before, after }: { before: number; after: number }): string {
  const change = after - before;
  const sign = change > 0 ? "+" : change < 0 ? "−" : "±";
  return sign + Math.abs(change).toLocaleString("en");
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

/** 1st, 2nd, 3rd, 11th... */
export function ordinal(n: number): string {
  const suffix = { one: "st", two: "nd", few: "rd" } as Record<string, string>;
  return n + (suffix[new Intl.PluralRules("en", { type: "ordinal" }).select(n)] ?? "th");
}

export type TextPart = { text: string; url?: string };

/** Split text into plain parts and http(s) links. */
export function splitLinks(text: string): TextPart[] {
  const parts: TextPart[] = [];
  let end = 0;
  for (const match of text.matchAll(/https?:\/\/[^\s<>"]*[^\s<>".,;:!?)\]}']/g)) {
    if (match.index > end) parts.push({ text: text.slice(end, match.index) });
    parts.push({ text: match[0], url: match[0] });
    end = match.index + match[0].length;
  }
  if (end < text.length) parts.push({ text: text.slice(end) });
  return parts;
}
