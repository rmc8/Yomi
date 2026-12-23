import type { DocumentRecord } from "./types";

const SENSITIVE_LABELS: Record<string, true> = {
  nsfw: true,
  porn: true,
  adult: true,
  sensitive: true,
  spoiler: true,
  "graphic-media": true,
  gore: true,
  violence: true
};

export function parseLabels(labelsJson: string | null | undefined): string[] {
  if (!labelsJson) return [];
  try {
    const parsed: unknown = JSON.parse(labelsJson);
    if (!Array.isArray(parsed)) return [];
    const values: string[] = [];
    for (const item of parsed) {
      if (typeof item === "string") {
        values.push(item);
      } else if (item && typeof item === "object") {
        const record = item as { val?: unknown; value?: unknown; id?: unknown };
        const value = record.val ?? record.value ?? record.id;
        if (typeof value === "string") values.push(value);
      }
    }
    return values;
  } catch {
    return [];
  }
}

export function hasSensitiveLabel(doc: DocumentRecord | null | undefined): boolean {
  if (!doc) return false;
  return parseLabels(doc.labels_json).some(
    (label) => SENSITIVE_LABELS[label.toLowerCase()] === true
  );
}
