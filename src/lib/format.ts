/** Display formatters. Everything the eye reads as a number goes through here. */

const grouped = new Intl.NumberFormat("en-US");

/** 1234567 → "1,234,567" */
export function num(value: number | null | undefined): string {
  if (value === null || value === undefined || Number.isNaN(value)) return "—";
  return grouped.format(value);
}

/** 0xA37A55D7-style hex, lower case by default. */
export function hex(value: number, width = 0, upper = false): string {
  const body = Math.abs(value).toString(16).padStart(width, "0");
  const text = `0x${body}`;
  return upper ? text.toUpperCase() : text;
}

/** 12345678 → "3,429h 21m" (playtime is stored in seconds). */
export function playtime(seconds: number): string {
  if (!seconds || seconds < 0) return "0h 00m";
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  return `${grouped.format(h)}h ${String(m).padStart(2, "0")}m`;
}

/** Byte counts, always base-10 so they line up with the file manager. */
export function bytes(value: number): string {
  if (!value) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let v = value;
  let i = 0;
  while (v >= 1000 && i < units.length - 1) {
    v /= 1000;
    i += 1;
  }
  return `${v.toFixed(i === 0 ? 0 : 2)} ${units[i]}`;
}

export function pad(value: number, width = 2): string {
  return String(value).padStart(width, "0");
}

/** 0x3010D8 → "0x3010D8" with a grouped upper group, used in tables. */
export function offset(value: number): string {
  return `0x${value.toString(16).toUpperCase().padStart(6, "0")}`;
}

export function shortHash(value: string, head = 10): string {
  if (!value) return "—";
  return value.length <= head ? value : `${value.slice(0, head)}…`;
}

export function timestamp(ms: number): string {
  if (!ms) return "—";
  const d = new Date(ms);
  const date = `${d.getFullYear()}.${pad(d.getMonth() + 1)}.${pad(d.getDate())}`;
  const time = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  return `${date} ${time}`;
}

/** 1 → "01" for rail numbering. */
export function ordinal(index: number): string {
  return pad(index, 2);
}
