import { useCallback, useEffect, useState } from "react";
import type { Language, PageId, Translate } from "./contracts";

export type UiMode = "light" | "dark";
const THEME_KEY = "alacritty.ui.mode";
const LANGUAGE_KEY = "alacritty.ui.language";
const PAGE_KEY = "alacritty.ui.page";
const PAGE_IDS: readonly PageId[] = ["themes", "colors", "window", "font", "terminal", "config"];

export function readPreference(key: string): string | null {
  try { return localStorage.getItem(key); } catch { return null; }
}

export function writePreference(key: string, value: string) {
  try { localStorage.setItem(key, value); } catch { /* application remains usable when storage is unavailable */ }
}

export function getInitialMode(): UiMode {
  const value = readPreference(THEME_KEY);
  if (value === "light" || value === "dark") return value;
  return typeof matchMedia === "function" && matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

export function getInitialLanguage(): Language {
  return readPreference(LANGUAGE_KEY) === "zh" ? "zh" : "en";
}

export function getInitialPage(): PageId {
  const page = readPreference(PAGE_KEY);
  return PAGE_IDS.find(id => id === page) ?? "themes";
}

export function rememberPage(page: PageId, source: "user" | "guide" = "user") {
  // The guide's temporary trip to Themes must not replace the user's last page.
  if (source === "user" && PAGE_IDS.includes(page)) writePreference(PAGE_KEY, page);
}

export function useUiPreferences() {
  const [mode, setModeState] = useState<UiMode>(getInitialMode);
  const [language, setLanguageState] = useState<Language>(getInitialLanguage);
  const setMode = useCallback((next: UiMode) => { writePreference(THEME_KEY, next); setModeState(next); }, []);
  const setLanguage = useCallback((next: Language) => { writePreference(LANGUAGE_KEY, next); setLanguageState(next); }, []);
  const t: Translate = useCallback((english: string, chinese: string) => language === "zh" ? chinese : english, [language]);
  useEffect(() => {
    document.documentElement.dataset.theme = mode;
    document.documentElement.style.colorScheme = mode;
    // Preserve initial system preference after the first launch, independent of config TOML.
    writePreference(THEME_KEY, mode);
  }, [mode]);
  useEffect(() => { document.documentElement.lang = language === "zh" ? "zh-CN" : "en"; }, [language]);
  return { mode, setMode, language, setLanguage, t };
}
