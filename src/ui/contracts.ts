import type {ReactNode} from "react";
import type { ConfigStateDto, EditorConfig, ThemeEntryDto } from "../types/config";

export type PageId = "themes" | "colors" | "window" | "font" | "terminal" | "config";
export type Language = "en" | "zh";
export type Translate = (english: string, chinese: string) => string;
export interface FontFamilyInfo { family: string; styles: string[] }
export interface RuntimeInfo {
  version: string | null;
  executable: string | null;
  platform: string;
  ipcSupported: boolean;
  wheelBindings: boolean;
  viActions: boolean;
  resizeIncrements: boolean;
  error: string | null;
}
export interface PageProps {
  config: ConfigStateDto;
  savedConfig?: EditorConfig;
  themes: ThemeEntryDto[];
  fonts: FontFamilyInfo[];
  selectedTheme: ThemeEntryDto | null;
  selectTheme: (entry: ThemeEntryDto | null) => void;
  patch: (mutate: (draft: EditorConfig) => void) => void;
  t: Translate;
  runtime: RuntimeInfo | null;
  busy: boolean;
  invalid: (field: string, invalid: boolean) => void;
  configurationTools?:ReactNode;
  autoThemePanel?:ReactNode;
  autoManaged?:boolean;
  autoDraftDirty?:boolean;
  fontDoctor?:ReactNode;
}

export interface PreviewProps {
  config: EditorConfig;
  themeName: string;
  t: Translate;
  detached?: boolean;
}
