import { browser } from "$app/environment";

export type ThemeMode = "system" | "light" | "dark";
export type FontSizeMode = "sm" | "md" | "lg";

const STORAGE_KEY = "yomi-theme";
const FONT_SIZE_KEY = "yomi-font-size";

const FONT_SIZE_PX: Record<FontSizeMode, string> = {
  sm: "16px",
  md: "18px",
  lg: "20px"
};

function readInitialTheme(): ThemeMode {
  if (!browser) return "system";
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved === "light" || saved === "dark" || saved === "system") {
    return saved;
  }
  return "system";
}

function readInitialFontSize(): FontSizeMode {
  if (!browser) return "md";
  const saved = localStorage.getItem(FONT_SIZE_KEY);
  if (saved === "sm" || saved === "md" || saved === "lg") {
    return saved;
  }
  return "md";
}

function applyTheme(mode: ThemeMode) {
  if (!browser) return;
  const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const isDark = mode === "dark" || (mode === "system" && prefersDark);
  document.documentElement.classList.toggle("dark", isDark);
}

function applyFontSize(size: FontSizeMode) {
  if (!browser) return;
  document.documentElement.style.setProperty("--yomi-font-size", FONT_SIZE_PX[size]);
}

class ThemeStore {
  mode = $state<ThemeMode>(readInitialTheme());
  fontSize = $state<FontSizeMode>(readInitialFontSize());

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

  setFontSize(next: FontSizeMode) {
    this.fontSize = next;
    if (browser) {
      localStorage.setItem(FONT_SIZE_KEY, next);
      applyFontSize(next);
    }
  }

  cycle() {
    const order: ThemeMode[] = ["system", "light", "dark"];
    const next = order[(order.indexOf(this.mode) + 1) % order.length] ?? "system";
    this.set(next);
  }
}

export const themeStore = new ThemeStore();
