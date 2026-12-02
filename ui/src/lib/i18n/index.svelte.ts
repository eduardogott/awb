// Interface language and theme preferences, and the t() translation helper.
import { en, type MessageKey, type Messages } from "./en";
import { pt } from "./pt";

export type Locale = "en" | "pt";
export type LocaleSetting = "auto" | Locale;
export type ThemeSetting = "auto" | "light" | "dark";

export const LOCALES: { id: Locale; name: string }[] = [
  { id: "en", name: "English" },
  { id: "pt", name: "Português" },
];

const dictionaries: Record<Locale, Messages> = { en, pt };

function stored(key: string): string | null {
  try {
    return localStorage.getItem(`awb-rs:${key}`);
  } catch {
    return null;
  }
}

function store(key: string, value: string) {
  try {
    localStorage.setItem(`awb-rs:${key}`, value);
  } catch {
    /* settings just won't persist */
  }
}

function systemLocale(): Locale {
  const langs = navigator.languages?.length ? navigator.languages : [navigator.language];
  for (const lang of langs) {
    const base = lang?.toLowerCase().split("-")[0];
    if (base === "pt" || base === "en") return base;
  }
  return "en";
}

class UiSettings {
  language = $state<LocaleSetting>((stored("language") as LocaleSetting | null) ?? "auto");
  theme = $state<ThemeSetting>(((stored("theme") || "auto") as ThemeSetting));

  locale = $derived<Locale>(this.language === "auto" ? systemLocale() : this.language);
  /** Diff layout: one column (unified) or old/new side by side. */
  diffView = $state<"unified" | "split">((stored("diffView") as "unified" | "split" | null) ?? "unified");
  /** Check for a new version at startup. */
  autoUpdate = $state(stored("autoUpdate") !== "false");

  setDiffView(value: "unified" | "split") {
    this.diffView = value;
    store("diffView", value);
  }

  setAutoUpdate(value: boolean) {
    this.autoUpdate = value;
    store("autoUpdate", String(value));
  }

  setLanguage(value: LocaleSetting) {
    this.language = value;
    store("language", value);
  }

  setTheme(value: ThemeSetting) {
    this.theme = value;
    store("theme", value === "auto" ? "" : value);
  }

  cycleTheme() {
    this.setTheme(this.theme === "auto" ? "light" : this.theme === "light" ? "dark" : "auto");
  }
}

export const ui = new UiSettings();

/** Translate `key` into the current language, filling {placeholders}. */
export function t(key: MessageKey, params: Record<string, string | number> = {}): string {
  const text = dictionaries[ui.locale][key] ?? en[key];
  return text.replace(/\{(\w+)\}/g, (match, name: string) =>
    name in params ? String(params[name]) : match,
  );
}

/** Pick the singular or plural key by `count`. */
export function tn(one: MessageKey, many: MessageKey, count: number, params: Record<string, string | number> = {}) {
  return t(count === 1 ? one : many, { count: formatNumber(count), ...params });
}

export function formatNumber(n: number, digits?: number): string {
  return n.toLocaleString(ui.locale === "pt" ? "pt-BR" : "en-US", {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits,
  });
}

export type { MessageKey };
