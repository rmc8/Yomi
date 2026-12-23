import { convertFileSrc } from "@tauri-apps/api/core";
import { cacheImage } from "#lib/api";

export function createCachedImageLoader(): (url: string) => Promise<string> {
  const cache = new Map<string, Promise<string>>();
  return (url: string) => {
    let pending = cache.get(url);
    if (!pending) {
      pending = cacheImage(url)
        .then((path) => convertFileSrc(path))
        .catch(() => url);
      cache.set(url, pending);
    }
    return pending;
  };
}
