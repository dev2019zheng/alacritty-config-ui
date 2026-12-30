import { useCallback, useEffect, useState } from "react";
import type { Language, Translate } from "./contracts";

export type UiMode = "light" | "dark";
const THEME_KEY = "alacritty.ui.mode";
const LANGUAGE_KEY = "alacritty.ui.language";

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

export function useUiPreferences() {
  const [mode, setModeState] = useState<UiMode>(getInitialMode);
  const [language, setLanguageState] = useState<Language>(() => readPreference(LANGUAGE_KEY) === "zh" ? "zh" : "en");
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
