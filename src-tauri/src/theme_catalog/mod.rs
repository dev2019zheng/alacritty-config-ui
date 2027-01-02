use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::config_graph::ThemeDocumentConfig;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeSource {
    BundledPreset,
    LocalPreset,
    LocalTheme,
    CustomTheme,
}

impl ThemeSource {
    pub fn label(&self) -> &'static str {
        match self {
            Self::BundledPreset => "Bundled preset",
            Self::LocalPreset => "Local preset repo",
            Self::LocalTheme => "Local theme",
            Self::CustomTheme => "Custom theme",
        }
    }

    pub fn is_preset(&self) -> bool {
        matches!(self, Self::BundledPreset | Self::LocalPreset)
    }

    fn rank(&self) -> u8 {
        match self {
            Self::BundledPreset => 0,
            Self::LocalPreset => 1,
            Self::LocalTheme => 2,
            Self::CustomTheme => 3,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ThemeEntry {
    pub name: String,
    pub path: PathBuf,
    pub source: ThemeSource,
    pub fragment: ThemeDocumentConfig,
    pub explicit_fields: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ThemeCatalog {
    pub entries: Vec<ThemeEntry>,
    pub warnings: Vec<String>,
}

impl ThemeCatalog {
    pub fn load(config_root: &Path, resource_dir: Option<&Path>) -> Result<Self> {
        let mut entries = Vec::new();
        let mut warnings = Vec::new();
        if let Some(bundled_dir) = bundled_theme_dir(resource_dir) {
            collect_theme_entries(
                &bundled_dir,
                ThemeSource::BundledPreset,
                &mut entries,
                &mut warnings,
            );
        }
        collect_theme_entries(
            &config_root.join("themes/themes"),
            ThemeSource::LocalPreset,
            &mut entries,
            &mut warnings,
        );
        collect_theme_entries(
            &config_root.join("themes/custom"),
            ThemeSource::CustomTheme,
            &mut entries,
            &mut warnings,
        );
        collect_theme_entries(
            &config_root.join("themes"),
            ThemeSource::LocalTheme,
            &mut entries,
            &mut warnings,
        );

        entries.sort_by(|left, right| {
            left.source
                .rank()
                .cmp(&right.source.rank())
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });

        Ok(Self { entries, warnings })
    }

    /// Resolve only the selected candidate, not the entire catalog again.
    /// The preview request cannot designate an arbitrary user file. An alias
    /// escaping the real catalog directories is rejected with a recoverable
    /// error; valid direct catalog files are independently read and stamped.
    pub fn preview_candidate(
        config_root: &Path,
        resource_dir: Option<&Path>,
        selected: &Path,
    ) -> Result<crate::preview_source::ThemeSnapshot> {
        use anyhow::{Context, ensure};
        ensure!(
            selected.is_absolute()
                && selected.extension().is_some_and(|ext| ext == "toml")
                && crate::config_graph::normalized(selected)? == selected,
            "theme trial requires a current catalog file"
        );
        let parent = selected.parent().context("theme has no directory")?;
        let mut dirs = bundled_theme_dir(resource_dir)
            .into_iter()
            .collect::<Vec<_>>();
        for dir in ["themes/themes", "themes/custom", "themes"] {
            dirs.push(config_root.join(dir));
        }
        ensure!(
            dirs.iter()
                .any(|path| fs::canonicalize(path).ok().as_deref() == Some(parent)),
            "theme trial file is outside the current catalog"
        );
        let snapshot = crate::preview_source::theme_snapshot(
            selected,
            selected
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("theme")
                .replace(['-', '_'], " ")
                .chars()
                .filter(|c| !c.is_control())
                .take(120)
                .collect(),
        )?;
        Ok(snapshot)
    }

    pub fn suggested_custom_path(&self, config_root: &Path, theme_name: &str) -> PathBuf {
        let custom_dir = config_root.join("themes/custom");
        let slug = slugify(theme_name);
        let slug = if slug.is_empty() {
            "custom-theme".to_owned()
        } else {
            slug
        };
        let mut candidate = custom_dir.join(format!("{slug}.toml"));
        let mut index = 2;
        while candidate.exists() || self.entries.iter().any(|entry| entry.path == candidate) {
            candidate = custom_dir.join(format!("{slug}-{index}.toml"));
            index += 1;
        }
        candidate
    }
}

fn bundled_theme_dir(resource_dir: Option<&Path>) -> Option<PathBuf> {
    first_existing_dir(bundled_theme_dir_candidates(resource_dir))
}

fn bundled_theme_dir_candidates(resource_dir: Option<&Path>) -> Vec<PathBuf> {
    let current_exe = std::env::current_exe().ok();
    let current_dir = std::env::current_dir().ok();
    bundled_theme_dir_candidates_for(resource_dir, current_exe.as_deref(), current_dir.as_deref())
}

fn bundled_theme_dir_candidates_for(
    resource_dir: Option<&Path>,
    exe_path: Option<&Path>,
    current_dir: Option<&Path>,
) -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    if let Some(resource_dir) = resource_dir {
        candidates.push(resource_dir.join("themes"));
    }

    if let Some(exe_path) = exe_path
        && let Some(exe_dir) = exe_path.parent()
    {
        candidates.push(exe_dir.join("themes"));
        if let Some(contents_dir) = exe_dir.parent()
            && contents_dir.file_name().and_then(|name| name.to_str()) == Some("Contents")
        {
            candidates.push(contents_dir.join("Resources/themes"));
        }
    }

    if let Some(current_dir) = current_dir {
        candidates.push(current_dir.join("vendor/alacritty-theme/themes"));
    }

    if let Some(repo_root) = Path::new(env!("CARGO_MANIFEST_DIR")).parent() {
        candidates.push(repo_root.join("vendor/alacritty-theme/themes"));
    }
    candidates
}

fn first_existing_dir(paths: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    let mut seen = Vec::new();

    for path in paths {
        if seen.iter().any(|existing| existing == &path) {
            continue;
        }
        if path.is_dir() {
            return Some(path);
        }
        seen.push(path);
    }

    None
}

fn collect_theme_entries(
    dir: &Path,
    source: ThemeSource,
    entries: &mut Vec<ThemeEntry>,
    warnings: &mut Vec<String>,
) {
    if !dir.is_dir() {
        return;
    }
    let files = match fs::read_dir(dir) {
        Ok(files) => files,
        Err(error) => {
            warnings.push(format!("{}: {error}", dir.display()));
            return;
        }
    };
    for entry in files {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                warnings.push(format!("{}: {error}", dir.display()));
                continue;
            }
        };
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|ext| ext.to_str()) != Some("toml") {
            continue;
        }
        let path = match fs::canonicalize(&path) {
            Ok(path) => path,
            Err(error) => {
                warnings.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(error) => {
                warnings.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        let fragment = match crate::config_graph::parse_theme(&raw, &path) {
            Ok(fragment)
                if fragment.colors.is_some()
                    || fragment.font.is_some()
                    || fragment.window.is_some() =>
            {
                fragment
            }
            Ok(_) => {
                warnings.push(format!(
                    "{}: no supported appearance fields",
                    path.display()
                ));
                continue;
            }
            Err(error) => {
                warnings.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        let explicit_fields = match crate::config_graph::explicit_fields(&raw) {
            Ok(fields) => fields,
            Err(error) => {
                warnings.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        entries.push(ThemeEntry {
            name: path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("theme")
                .replace(['-', '_'], " "),
            path,
            source: source.clone(),
            fragment,
            explicit_fields,
        });
    }
}

fn slugify(value: &str) -> String {
    let mut slug = String::new();
    let mut last_was_dash = false;

    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_was_dash = false;
        } else if !last_was_dash {
            slug.push('-');
            last_was_dash = true;
        }
    }

    slug.trim_matches('-').to_owned()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;

    use super::{bundled_theme_dir_candidates_for, first_existing_dir};

    #[test]
    fn first_existing_dir_prefers_earliest_existing_candidate() {
        let temp_dir = TempDir::new().unwrap();
        let first = temp_dir.path().join("first");
        let second = temp_dir.path().join("second");
        fs::create_dir_all(&second).unwrap();
        fs::create_dir_all(&first).unwrap();

        let resolved = first_existing_dir(vec![second.clone(), first.clone()]).unwrap();

        assert_eq!(resolved, second);
    }

    #[test]
    fn first_existing_dir_skips_missing_candidates() {
        let temp_dir = TempDir::new().unwrap();
        let missing = temp_dir.path().join("missing");
        let existing = temp_dir.path().join("existing");
        fs::create_dir_all(&existing).unwrap();

        let resolved = first_existing_dir(vec![missing, existing.clone()]).unwrap();

        assert_eq!(resolved, existing);
    }

    #[test]
    fn bundled_theme_dir_candidates_prefer_runtime_resource_dir() {
        let resource_dir = Path::new("/Applications/Alacritty Config UI.app/Contents/Resources");
        let exe_path =
            Path::new("/Applications/Alacritty Config UI.app/Contents/MacOS/alacritty-config-ui");
        let current_dir = Path::new("/tmp/alacritty-config-ui");

        let candidates =
            bundled_theme_dir_candidates_for(Some(resource_dir), Some(exe_path), Some(current_dir));

        assert_eq!(
            candidates[0],
            Path::new("/Applications/Alacritty Config UI.app/Contents/Resources/themes")
        );
        assert_eq!(
            candidates[1],
            Path::new("/Applications/Alacritty Config UI.app/Contents/MacOS/themes")
        );
        assert_eq!(
            candidates[2],
            Path::new("/Applications/Alacritty Config UI.app/Contents/Resources/themes")
        );
        assert_eq!(
            candidates[3],
            current_dir.join("vendor/alacritty-theme/themes")
        );
        assert_eq!(
            candidates[4],
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("vendor/alacritty-theme/themes")
        );
    }

    #[test]
    fn bundled_theme_dir_candidates_skip_macos_resource_guess_for_plain_executable() {
        let exe_path = Path::new("/usr/local/bin/alacritty-config-ui");
        let current_dir = Path::new("/tmp/alacritty-config-ui");

        let candidates = bundled_theme_dir_candidates_for(None, Some(exe_path), Some(current_dir));

        assert_eq!(candidates[0], Path::new("/usr/local/bin/themes"));
        assert!(!candidates.contains(&Path::new("/usr/local/Resources/themes").into()));
    }
}
