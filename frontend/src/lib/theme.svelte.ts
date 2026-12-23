import { browser } from "$app/env";

export type ThemeMode = "system" | "light" | "dark";
export type AccentColor =
  | "mono"
  | "vermilion"
  | "rose"
  | "amber"
  | "lime"
  | "green"
  | "teal"
  | "blue"
  | "indigo"
  | "violet";
export type ReadingFont = "noto" | "system" | "serif";
export type LabelMode = "show" | "blur" | "hide";

export const ACCENT_OPTIONS: { value: AccentColor }[] = [
  { value: "mono" },
  { value: "vermilion" },
  { value: "rose" },
  { value: "amber" },
  { value: "lime" },
  { value: "green" },
  { value: "teal" },
  { value: "blue" },
  { value: "indigo" },
  { value: "violet" }
];

export const FONT_OPTIONS: { value: ReadingFont }[] = [
  { value: "noto" },
  { value: "system" },
  { value: "serif" }
];

export const LABEL_MODE_OPTIONS: { value: LabelMode }[] = [
  { value: "show" },
  { value: "blur" },
  { value: "hide" }
];

const STORAGE_KEY = "yomi-theme";
const FONT_SIZE_KEY = "yomi-font-size";
const ACCENT_KEY = "yomi-accent";
const FONT_FAMILY_KEY = "yomi-font-family";
const LABEL_MODE_KEY = "yomi-label-mode";
const DEFAULT_FONT_SIZE = 18;
const MIN_FONT_SIZE = 14;
const MAX_FONT_SIZE = 24;

const ACCENTS: AccentColor[] = [
  "mono",
  "vermilion",
  "rose",
  "amber",
  "lime",
  "green",
  "teal",
  "blue",
  "indigo",
  "violet"
];
const FONTS: ReadingFont[] = ["noto", "system", "serif"];
const LABEL_MODES: LabelMode[] = ["show", "blur", "hide"];

function readTheme(): ThemeMode {
  if (!browser) return "system";
  const saved = localStorage.getItem(STORAGE_KEY);
  return saved === "light" || saved === "dark" || saved === "system" ? saved : "system";
}

function readFontSize(): number {
  if (!browser) return DEFAULT_FONT_SIZE;
  const saved = Number(localStorage.getItem(FONT_SIZE_KEY));
  return Number.isFinite(saved) && saved >= MIN_FONT_SIZE && saved <= MAX_FONT_SIZE
    ? saved
    : DEFAULT_FONT_SIZE;
}

function readAccent(): AccentColor {
  if (!browser) return "vermilion";
  const saved = localStorage.getItem(ACCENT_KEY) as AccentColor | null;
  return saved && ACCENTS.includes(saved) ? saved : "vermilion";
}

function readFontFamily(): ReadingFont {
  if (!browser) return "noto";
  const saved = localStorage.getItem(FONT_FAMILY_KEY) as ReadingFont | null;
  return saved && FONTS.includes(saved) ? saved : "noto";
}

function readLabelMode(): LabelMode {
  if (!browser) return "blur";
  const saved = localStorage.getItem(LABEL_MODE_KEY) as LabelMode | null;
  return saved && LABEL_MODES.includes(saved) ? saved : "blur";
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

function applyAccent(accent: AccentColor) {
  if (!browser) return;
  document.documentElement.dataset.accent = accent;
}

function applyFontFamily(font: ReadingFont) {
  if (!browser) return;
  document.documentElement.dataset.font = font;
}

class ThemeStore {
  mode = $state<ThemeMode>(readTheme());
  fontSize = $state<number>(readFontSize());
  accent = $state<AccentColor>(readAccent());
  fontFamily = $state<ReadingFont>(readFontFamily());
  labelMode = $state<LabelMode>(readLabelMode());

  init() {
    if (!browser) return;
    applyTheme(this.mode);
    applyFontSize(this.fontSize);
    applyAccent(this.accent);
    applyFontFamily(this.fontFamily);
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

  setAccent(next: AccentColor) {
    this.accent = next;
    if (browser) {
      localStorage.setItem(ACCENT_KEY, next);
      applyAccent(next);
    }
  }

  setFontFamily(next: ReadingFont) {
    this.fontFamily = next;
    if (browser) {
      localStorage.setItem(FONT_FAMILY_KEY, next);
      applyFontFamily(next);
    }
  }

  setLabelMode(next: LabelMode) {
    this.labelMode = next;
    if (browser) {
      localStorage.setItem(LABEL_MODE_KEY, next);
    }
  }

  cycle() {
    const order: ThemeMode[] = ["system", "light", "dark"];
    const next = order[(order.indexOf(this.mode) + 1) % order.length] ?? "system";
    this.set(next);
  }
}

export const themeStore = new ThemeStore();
