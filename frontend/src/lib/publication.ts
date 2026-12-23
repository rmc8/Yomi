import type { PublicationRecord } from "./api";

const PLATFORM_BY_HOST: Record<string, string> = {
  "mochott.site": "Mochott",
  "offprint.app": "Offprint",
  "leaflet.pub": "Leaflet",
  "pckt.blog": "PCKT",
  "standard.site": "Standard.site",
  "whtwnd.com": "WhiteWind"
};

/** True for real `site.standard.publication` records (excludes synthetic Mochott profile rows). */
export function isStandardPublication(pub: PublicationRecord): boolean {
  return pub.uri.includes("/site.standard.publication/");
}

/** True for the synthetic publication mapped from `site.mochott.profile/self`. */
export function isMochottPublication(pub: PublicationRecord): boolean {
  return pub.uri.includes("/site.mochott.profile/");
}

/** True when the target is delivered in Mochott mode (Mochott-hosted or profile-only). */
export function isMochottModePublication(pub: PublicationRecord): boolean {
  return isMochottPublication(pub) || publicationPlatform(pub.url) === "Mochott";
}

/** Normalizes trailing slashes/case for comparing publication URLs. */
export function normalizePublicationUrl(url: string): string {
  return url.trim().replace(/\/+$/, "").toLowerCase();
}

/**
 * Delivery targets: every Standard.site publication plus a Mochott profile target only when
 * no Standard.site publication already renders at the same URL.
 */
export function deliveryPublications(publications: PublicationRecord[]): PublicationRecord[] {
  const standards = publications.filter(isStandardPublication);
  const standardUrls = new Set(standards.map((p) => normalizePublicationUrl(p.url)));
  const profile = publications.find(
    (p) => isMochottPublication(p) && !standardUrls.has(normalizePublicationUrl(p.url))
  );
  return profile ? [...standards, profile] : standards;
}

/** Host-derived platform name; custom domains fall back to their host. */
export function publicationPlatform(url: string): string {
  try {
    const host = new URL(url).hostname.toLowerCase().replace(/^www\./, "");
    for (const [domain, name] of Object.entries(PLATFORM_BY_HOST)) {
      if (host === domain || host.endsWith(`.${domain}`)) return name;
    }
    return host;
  } catch {
    return "";
  }
}

/** Platform first, then publication name: e.g. `Mochott · K`, `rmc-8.com · Scriptone`. */
export function publicationLabel(pub: PublicationRecord): string {
  const platform = publicationPlatform(pub.url);
  const name = pub.name.trim();
  if (!platform) return name || pub.uri;
  if (!name || platform.toLowerCase() === name.toLowerCase()) return platform;
  return `${platform} · ${name}`;
}
