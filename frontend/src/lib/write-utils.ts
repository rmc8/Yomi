import { i18n } from "#lib/i18n.svelte";

export function readMirrorPref(): boolean {
  if (typeof localStorage === "undefined") return false;
  return localStorage.getItem("yomi-mirror-mochott") === "1";
}

export function writeMirrorPref(next: boolean): void {
  if (typeof localStorage !== "undefined") {
    localStorage.setItem("yomi-mirror-mochott", next ? "1" : "0");
  }
}

export function toLocalDatetimeInput(iso: string | null): string {
  if (!iso) return "";
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  const offset = date.getTimezoneOffset() * 60_000;
  return new Date(date.getTime() - offset).toISOString().slice(0, 16);
}

export function parseTagsJson(json: string | null): string[] {
  if (!json) return [];
  try {
    const parsed = JSON.parse(json);
    return Array.isArray(parsed)
      ? parsed.map(String).map((t) => t.trim()).filter(Boolean)
      : [];
  } catch {
    return [];
  }
}

export function formatWriteDate(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString(i18n.locale, {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit"
  });
}

export function formatElapsed(total: number): string {
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
}
