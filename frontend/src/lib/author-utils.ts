import { i18n } from "#lib/i18n.svelte";

export function formatAuthorDate(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString(i18n.locale, {
    year: "numeric",
    month: "2-digit",
    day: "2-digit"
  });
}
