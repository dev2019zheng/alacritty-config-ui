import { useMemo, useState } from "react";
import { Search } from "lucide-react";
import type { ThemeEntryDto, ThemeSourceDto } from "../types/config";
import type { PageProps, Translate } from "../ui/contracts";
import { ANSI_NAMES, isCurrentTheme, themePalette } from "./color-utils";
import "./colors-themes.css";

type SourceFilter = "All" | ThemeSourceDto;
type SortOrder = "recommended" | "az" | "za";
const sources: SourceFilter[] = ["All", "BundledPreset", "LocalPreset", "LocalTheme", "CustomTheme"];
const sourceLabel = (source: SourceFilter, t: Translate) => ({
  All: t("All", "全部"),
  BundledPreset: t("Bundled", "内置"),
  LocalPreset: t("Local preset", "本地预设"),
  LocalTheme: t("Local", "本地"),
  CustomTheme: t("Custom", "自定义"),
})[source];
const featured = ["tokyonight", "githublight", "catppuccinmocha", "gruvboxdark", "nord", "dracula", "onedark", "solarizedlight", "rosepine", "kanagawawave", "everforestdark", "monokai"];
const featuredRank = (entry: ThemeEntryDto) => {
  const filename = entry.path.split(/[\\/]/).at(-1)?.replace(/\.toml$/i, "") ?? "";
  const name = filename.toLowerCase().replace(/[^a-z0-9]/g, "");
  const index = featured.indexOf(name);
  return index < 0 ? featured.length : index;
};

function matches(entry: ThemeEntryDto, query: string, t: Translate) {
  return [entry.name, entry.path, entry.source, sourceLabel(entry.source, t), entry.source.replace(/([a-z])([A-Z])/g, "$1 $2")]
    .some(field => field.toLocaleLowerCase().includes(query));
}

export function ThemesPage({ config, themes, selectedTheme, selectTheme, t, busy,autoThemePanel }: PageProps) {
  const [query, setQuery] = useState("");
  const [source, setSource] = useState<SourceFilter>("All");
  const [sort, setSort] = useState<SortOrder>("recommended");
  const matching = useMemo(() => {
    const normalized = query.trim().toLocaleLowerCase();
    return normalized ? themes.filter(entry => matches(entry, normalized, t)) : themes;
  }, [themes, query, t]);
  const counts = useMemo(() => {
    const output: Record<SourceFilter, number> = { All: matching.length, BundledPreset: 0, LocalPreset: 0, LocalTheme: 0, CustomTheme: 0 };
    for (const entry of matching) output[entry.source] += 1;
    return output;
  }, [matching]);
  const visibleThemes = useMemo(() => {
    const items = source === "All" ? [...matching] : matching.filter(entry => entry.source === source);
    const compareNames = (a: ThemeEntryDto, b: ThemeEntryDto) => a.name.localeCompare(b.name, undefined, { sensitivity: "base", numeric: true }) || a.path.localeCompare(b.path);
    return items.sort((a, b) => sort === "recommended"
      ? featuredRank(a) - featuredRank(b) || compareNames(a, b)
      : sort === "az" ? compareNames(a, b) : compareNames(b, a));
  }, [matching, source, sort]);

  const selectedPath = selectedTheme?.path ?? config.activeThemePath;
  function resetFilters() { setQuery(""); setSource("All"); }

  return (
    <div className="themes-page" data-guide="themes">
      <header className="pagehead">
        <div>
          <h1>{t("Themes", "主题")}</h1>
          <p>{t("Choose a terminal color scheme.", "选择终端配色。")}</p>
        </div>
      </header>
      <div data-guide-invite-slot />
      {autoThemePanel}
      <div className="searchrow" data-guide="theme-search">
        <div className="searchbox">
          <Search aria-hidden="true" size={16} />
          <input type="search" aria-label={t("Search themes", "搜索主题")} placeholder={t("Search themes…", "搜索主题…")}
            value={query} onChange={event => setQuery(event.target.value)} />
        </div>
        <select aria-label={t("Sort themes", "主题排序")} value={sort} onChange={event => setSort(event.target.value as SortOrder)}>
          <option value="recommended">{t("Featured", "推荐")}</option>
          <option value="az">{t("Name A–Z", "名称 A–Z")}</option>
          <option value="za">{t("Name Z–A", "名称 Z–A")}</option>
        </select>
      </div>
      <div className="tabs theme-source-tabs" role="group" aria-label={t("Theme source", "主题来源")}>
        {sources.map(item => (
          <button key={item} type="button" className={source === item ? "active" : ""} aria-pressed={source === item}
            onClick={() => setSource(item)}>
            {sourceLabel(item, t)} <span className="muted">{counts[item]}</span>
          </button>
        ))}
      </div>
      <p className="count" role="status" aria-live="polite">{t(`${visibleThemes.length} themes`, `${visibleThemes.length} 款主题`)}</p>
      {visibleThemes.length ? (
        <div className="tiles">
          {visibleThemes.map(entry => {
            const palette = themePalette(entry, config.merged.colors);
            const current = isCurrentTheme(entry, config.activeThemePath);
            const selected = selectedPath === entry.path;
            return (
              <button key={entry.path} type="button" className={`tile${selected ? " selected" : ""}`}
                aria-pressed={selected} disabled={busy}
                aria-label={`${entry.name}, ${sourceLabel(entry.source, t)}${current ? ", " + t("Current", "当前") : ""}`}
                title={entry.path} onClick={() => selectTheme(current ? null : entry)}>
                <div className="mini" style={{ background: palette.background, color: palette.foreground }} aria-hidden="true">
                  <span><b style={{ color: palette.normal.green }}>~/project</b>{" "}<b style={{ color: palette.normal.blue }}>main</b></span>
                  <span>$ git status</span>
                  <span style={{ color: palette.normal.green }}>✓ {t("Working tree clean", "工作区干净")}</span>
                  <div className="swatches">
                    {ANSI_NAMES.map(name => <i key={name} style={{ background: palette.normal[name] }} />)}
                  </div>
                </div>
                <div className="tilemeta">
                  <strong>{entry.name}</strong>
                  <small>{sourceLabel(entry.source, t)} {current && <span className="current">{t("Current", "当前")}</span>}</small>
                  {palette.inherited && <small className="theme-inherited">{t("Includes inherited colors", "含继承配色")}</small>}
                </div>
              </button>
            );
          })}
        </div>
      ) : <div className="empty theme-empty">
        <p>{themes.length === 0 ? t("No themes available. Check the configuration directory and bundled themes.", "没有可用主题。请检查配置目录和内置主题。")
          : t("No matching themes.", "没有匹配的主题。")}</p>
        {(query || source !== "All") && <button type="button" className="outline" onClick={resetFilters}>{t("Clear filters", "清除筛选")}</button>}
      </div>}
    </div>
  );
}
