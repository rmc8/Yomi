import { browser } from "$app/environment";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  backgroundSyncTick,
  showDesktopNotification,
  syncReadingState,
  unreadDocumentCount,
  updateTrayUnread
} from "./api";

const NOTIFY_KEY = "yomi-notify-new";
const BACKGROUND_KEY = "yomi-background-sync";
const POLL_MS = 10 * 60 * 1000;

function readBool(key: string, fallback: boolean): boolean {
  if (!browser) return fallback;
  const raw = localStorage.getItem(key);
  if (raw === null) return fallback;
  return raw === "1";
}

function isTauri(): boolean {
  return browser && "__TAURI_INTERNALS__" in window;
}

class BackgroundStore {
  notifyNew = $state<boolean>(readBool(NOTIFY_KEY, true));
  backgroundSync = $state<boolean>(readBool(BACKGROUND_KEY, true));
  lastSyncAt = $state<number | null>(null);
  lastError = $state<string | null>(null);
  private nextId = 1000;
  private running = false;

  setNotifyNew(enabled: boolean) {
    this.notifyNew = enabled;
    if (browser) localStorage.setItem(NOTIFY_KEY, enabled ? "1" : "0");
  }

  setBackgroundSync(enabled: boolean) {
    this.backgroundSync = enabled;
    if (browser) localStorage.setItem(BACKGROUND_KEY, enabled ? "1" : "0");
  }

  async refreshTrayUnread(): Promise<void> {
    if (!isTauri()) return;
    try {
      await updateTrayUnread(await unreadDocumentCount());
    } catch {
      // Tray may be unavailable (e.g. headless).
    }
  }

  /**
   * Runs one sync tick: syncs subscriptions, updates the tray count, and shows a desktop
   * notification when new articles arrived while the user is away.
   */
  async tick(): Promise<void> {
    if (!isTauri() || this.running) return;
    this.running = true;
    try {
      await syncReadingState().catch(() => 0);
      const report = await backgroundSyncTick();
      this.lastSyncAt = Date.now();
      this.lastError = null;
      await updateTrayUnread(report.unread);
      const away = document.hidden || !document.hasFocus();
      if (report.new_count > 0 && this.notifyNew && away) {
        const body =
          report.new_count === 1
            ? "New article arrived"
            : `${report.new_count} new articles arrived`;
        try {
          await showDesktopNotification(
            this.nextId++,
            "Yomi",
            body,
            "home",
            report.new_uris[0] ?? null
          );
        } catch {
          // Notification permission may be denied; the tray count still updates.
        }
      }
    } catch (err) {
      this.lastError = String(err);
    } finally {
      this.running = false;
    }
  }
}

export const backgroundStore = new BackgroundStore();

/** Starts the background sync loop; returns a teardown function. */
export function startBackgroundLoop(): () => void {
  if (!isTauri()) return () => {};
  let disposed = false;
  const unlisteners: UnlistenFn[] = [];

  void backgroundStore.refreshTrayUnread();

  const timer = setInterval(() => {
    if (!disposed) void backgroundStore.tick();
  }, POLL_MS);

  void listen<{ target: string; subject?: string | null }>(
    "notification://open",
    () => {
      window.location.assign("/");
    }
  )
    .then((unlisten) => {
      if (disposed) unlisten();
      else unlisteners.push(unlisten);
    })
    .catch(() => {});

  const onFocus = () => void backgroundStore.refreshTrayUnread();
  window.addEventListener("focus", onFocus);

  return () => {
    disposed = true;
    clearInterval(timer);
    window.removeEventListener("focus", onFocus);
    for (const unlisten of unlisteners) unlisten();
    unlisteners.length = 0;
  };
}
