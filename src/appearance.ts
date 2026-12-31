export type AppearanceMode = "system" | "light" | "dark";
export type ResolvedTheme = "light" | "dark";
export type AccentPaletteId =
  | "cobalt"
  | "sky"
  | "teal"
  | "vermilion"
  | "indigo"
  | "peach"
  | "emerald"
  | "amber";
export type DynamicBgEffect = "off" | "rain" | "snow" | "meteor" | "firefly";
export type UiLanguage = "zh-CN" | "en";

export interface AppearancePrefs {
  mode: AppearanceMode;
  accent: AccentPaletteId;
  dynamicBg: DynamicBgEffect;
  language: UiLanguage;
}

export interface AccentPreset {
  id: AccentPaletteId;
  swatch: string;
  labelZh: string;
  labelEn: string;
}

export const ACCENT_PRESETS: AccentPreset[] = [
  { id: "cobalt", swatch: "#7fb2ff", labelZh: "冰川钴蓝", labelEn: "Glacier Cobalt" },
  { id: "sky", swatch: "#3b82f6", labelZh: "晴空雾蓝", labelEn: "Arctic Sky" },
  { id: "teal", swatch: "#6da9a3", labelZh: "青瓷松雾", labelEn: "Celadon Teal" },
  { id: "vermilion", swatch: "#f0523b", labelZh: "朱砂暖纸", labelEn: "Warm Coral" },
  { id: "indigo", swatch: "#7c9bf5", labelZh: "星靛雾紫", labelEn: "Periwinkle" },
  { id: "peach", swatch: "#f2b9a8", labelZh: "暖樱杏沙", labelEn: "Warm Sand" },
  { id: "emerald", swatch: "#4ade80", labelZh: "翠影护眼", labelEn: "Meadow Mint" },
  { id: "amber", swatch: "#e59a3c", labelZh: "琥珀暖卷", labelEn: "Warm Cream" },
];

export const DEFAULT_APPEARANCE: AppearancePrefs = {
  mode: "system",
  accent: "cobalt",
  dynamicBg: "off",
  language: "zh-CN",
};

const APPEARANCE_STORAGE_KEY = "nasus-find-appearance-v1";
const LEGACY_THEME_KEY = "nasus-find-theme-v3";

const VALID_MODES = new Set<AppearanceMode>(["system", "light", "dark"]);
const VALID_ACCENTS = new Set<AccentPaletteId>(ACCENT_PRESETS.map((p) => p.id));
const VALID_BGS = new Set<DynamicBgEffect>(["off", "rain", "snow", "meteor", "firefly"]);
const VALID_LANGS = new Set<UiLanguage>(["zh-CN", "en"]);

export function loadAppearancePrefs(): AppearancePrefs {
  if (typeof window === "undefined") return { ...DEFAULT_APPEARANCE };

  let prefs: AppearancePrefs = { ...DEFAULT_APPEARANCE };

  try {
    const raw = window.localStorage.getItem(APPEARANCE_STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<AppearancePrefs>;
      if (parsed.mode && VALID_MODES.has(parsed.mode)) prefs.mode = parsed.mode;
      if (parsed.accent && VALID_ACCENTS.has(parsed.accent)) prefs.accent = parsed.accent;
      if (parsed.dynamicBg && VALID_BGS.has(parsed.dynamicBg)) prefs.dynamicBg = parsed.dynamicBg;
      if (parsed.language && VALID_LANGS.has(parsed.language)) prefs.language = parsed.language;
    } else {
      const legacy = window.localStorage.getItem(LEGACY_THEME_KEY);
      if (legacy === "light" || legacy === "dark") {
        prefs.mode = legacy;
      }
    }
  } catch {
    // ignore corrupt preferences
  }

  // Optional URL query overrides for visual inspection & preview
  const params = new URLSearchParams(window.location.search);
  const urlTheme = params.get("theme");
  if (urlTheme === "light" || urlTheme === "dark" || urlTheme === "system") {
    prefs.mode = urlTheme;
  }
  const urlAccent = params.get("accent") as AccentPaletteId | null;
  if (urlAccent && VALID_ACCENTS.has(urlAccent)) {
    prefs.accent = urlAccent;
  }
  const urlBg = params.get("bg") as DynamicBgEffect | null;
  if (urlBg && VALID_BGS.has(urlBg)) {
    prefs.dynamicBg = urlBg;
  }
  const urlLang = params.get("lang") as UiLanguage | null;
  if (urlLang && VALID_LANGS.has(urlLang)) {
    prefs.language = urlLang;
  }

  return prefs;
}

export function saveAppearancePrefs(prefs: AppearancePrefs): void {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(APPEARANCE_STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // ignore quota errors
  }
}

export function getSystemTheme(): ResolvedTheme {
  if (typeof window === "undefined" || !window.matchMedia) return "dark";
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

export function resolveTheme(mode: AppearanceMode, systemTheme: ResolvedTheme): ResolvedTheme {
  return mode === "system" ? systemTheme : mode;
}

export function applyAppearanceToDom(prefs: AppearancePrefs, resolvedTheme: ResolvedTheme): void {
  if (typeof document === "undefined") return;
  const el = document.documentElement;
  el.setAttribute("data-theme", resolvedTheme);
  el.setAttribute("data-accent", prefs.accent);
  el.setAttribute("lang", prefs.language);
}
