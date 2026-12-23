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
