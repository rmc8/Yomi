import { browser } from "$app/environment";

export type ThemeMode = "system" | "light" | "dark";

const STORAGE_KEY = "yomi-theme";
const FONT_SIZE_KEY = "yomi-font-size";
const DEFAULT_FONT_SIZE = 18;
const MIN_FONT_SIZE = 14;
const MAX_FONT_SIZE = 24;

function readInitialTheme(): ThemeMode {
  if (!browser) return "system";
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved === "light" || saved === "dark" || saved === "system") {
    return saved;
  }
  return "system";
}

function readInitialFontSize(): number {
  if (!browser) return DEFAULT_FONT_SIZE;
  const saved = Number(localStorage.getItem(FONT_SIZE_KEY));
  if (Number.isFinite(saved) && saved >= MIN_FONT_SIZE && saved <= MAX_FONT_SIZE) {
    return saved;
  }
  return DEFAULT_FONT_SIZE;
}

function applyTheme(mode: ThemeMode) {
  if (!browser) return;
  const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const isDark = mode === "dark" || (mode === "system" && prefersDark);
  document.documentElement.classList.toggle("dark", isDark);
}

function applyFontSize(size: number) {
  if (!browser) return;
  document.documentElement.style.setProperty("--yomi-font-size", `${size}px`);
}

class ThemeStore {
  mode = $state<ThemeMode>(readInitialTheme());
  fontSize = $state<number>(readInitialFontSize());

  init() {
    if (!browser) return;
    applyTheme(this.mode);
    applyFontSize(this.fontSize);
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

  setFontSize(next: number) {
    const clamped = Math.max(MIN_FONT_SIZE, Math.min(MAX_FONT_SIZE, Math.round(next)));
    this.fontSize = clamped;
    if (browser) {
      localStorage.setItem(FONT_SIZE_KEY, String(clamped));
      applyFontSize(clamped);
    }
  }

  cycle() {
    const order: ThemeMode[] = ["system", "light", "dark"];
    const next = order[(order.indexOf(this.mode) + 1) % order.length] ?? "system";
    this.set(next);
  }
}

export const themeStore = new ThemeStore();
