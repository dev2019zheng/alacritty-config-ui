import type { CellColor, Colors, HexColor, NamedColors, ThemeEntryDto } from "../types/config";

export const ANSI_NAMES = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"] as const;
export type AnsiName = (typeof ANSI_NAMES)[number];

// Alacritty accepts #RRGGBB and 0xRRGGBB. Normalize to its canonical RGB string.
export function normalizeHex(value: string): HexColor | null {
  const match = /^(?:#|0x)([0-9a-f]{6})$/i.exec(value.trim());
  return match ? `#${match[1].toLowerCase()}` : null;
}

// Alacritty 0.17.0 display/color.rs derives dim RGB from normal RGB using DIM_FACTOR=0.66.
export function automaticDim(hex: HexColor): HexColor {
  const rgb = normalizeHex(hex);
  if (!rgb) throw new Error("Invalid RGB in color model");
  return `#${[1, 3, 5].map((offset) =>
    Math.floor(Math.fround(Number.parseInt(rgb.slice(offset, offset + 2), 16) * Math.fround(0.66)))
      .toString(16).padStart(2, "0")
  ).join("")}`;
}

export function automaticDimPalette(normal: NamedColors): NamedColors {
  return Object.fromEntries(ANSI_NAMES.map((name) => [name, automaticDim(normal[name])])) as unknown as NamedColors;
}

export function resolveCell(value: CellColor, colors: Colors): HexColor {
  if (value === "CellForeground") return colors.primary.foreground;
  if (value === "CellBackground") return colors.primary.background;
  return value;
}

// Match only native DTO paths, never names or basenames (different sources may share names).
export function isCurrentTheme(entry: ThemeEntryDto, activePath: string | null): boolean {
  return entry.path === activePath;
}

type PartialTheme = ThemeEntryDto & { explicitFields?: string[] };

export interface ThemePalette {
  background: HexColor;
  foreground: HexColor;
  normal: NamedColors;
  inherited: boolean;
}

/**
 * The catalog provides typed sections, but a TOML theme may omit individual
 * keys. Use the current configuration for omitted keys, explicitly indicating
 * inheritance rather than presenting synthesized defaults as theme colors.
 */
export function themePalette(entry: PartialTheme, current: Colors): ThemePalette {
  let inherited = false;
  const palette = entry.fragment.colors;
  const hasField = (path: string) => !!palette && (
    entry.explicitFields === undefined ||
    entry.explicitFields.some(field => field === path || path.startsWith(field + "."))
  );
  const get = (path: string, value: HexColor | undefined, fallback: HexColor): HexColor => {
    if (hasField(path) && value) return value;
    inherited = true;
    return fallback;
  };
  const background = get("colors.primary.background", palette?.primary.background, current.primary.background);
  const foreground = get("colors.primary.foreground", palette?.primary.foreground, current.primary.foreground);
  const normal = Object.fromEntries(ANSI_NAMES.map(name => [
    name, get(`colors.normal.${name}`, palette?.normal[name], current.normal[name])
  ])) as unknown as NamedColors;
  return { background, foreground, normal, inherited };
}
