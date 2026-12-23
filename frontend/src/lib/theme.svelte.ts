import { browser } from "$app/environment";

export type ThemeMode = "system" | "light" | "dark";

const STORAGE_KEY = "yomi-theme";

function readInitialTheme(): ThemeMode {
  if (!browser) return "system";
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved === "light" || saved === "dark" || saved === "system") {
    return saved;
  }
  return "system";
}

function applyTheme(mode: ThemeMode) {
  if (!browser) return;
  const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const isDark = mode === "dark" || (mode === "system" && prefersDark);
  document.documentElement.classList.toggle("dark", isDark);
}

class ThemeStore {
  mode = $state<ThemeMode>(readInitialTheme());

  init() {
    if (!browser) return;
    applyTheme(this.mode);
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    mq.addEventListener("change", () => {
      if (this.mode === "system") applyTheme("system");
    });
  }

  set(next: ThemeMode) {
    this.mode = next;
    if (browser) {
      localStorage.setItem(STORAGE_KEY, next);
      applyTheme(next);
    }
  }

  cycle() {
    const order: ThemeMode[] = ["system", "light", "dark"];
    const next = order[(order.indexOf(this.mode) + 1) % order.length] ?? "system";
    this.set(next);
  }
}

export const themeStore = new ThemeStore();
