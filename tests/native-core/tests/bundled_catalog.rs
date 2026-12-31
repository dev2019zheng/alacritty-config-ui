use alacritty_native_core_tests::{
    config_graph::ConfigGraph,
    theme_catalog::{ThemeCatalog, ThemeSource},
};
use std::{fs, path::Path};
use tempfile::TempDir;

#[test]
fn every_bundled_theme_is_diagnosed_or_staged_and_saved_without_changing_presets() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let resource_dir = repo.join("vendor/alacritty-theme");
    let themes_dir = resource_dir.join("themes");
    let total = fs::read_dir(&themes_dir)
        .expect("initialize recursive theme submodule first")
        .filter_map(Result::ok)
        .filter(|item| item.path().extension().is_some_and(|ext| ext == "toml"))
        .count();
    assert!(total > 100, "bundled catalog unexpectedly incomplete");
    let workspace = TempDir::new().unwrap();
    let catalog = ThemeCatalog::load(workspace.path(), Some(&resource_dir)).unwrap();
    assert!(catalog.entries.len() + catalog.warnings.len() >= total);
    let mut failures = Vec::new();
    for (index, entry) in catalog.entries.iter().enumerate() {
        assert_eq!(entry.source, ThemeSource::BundledPreset);
        let dir = workspace.path().join(index.to_string());
        fs::create_dir(&dir).unwrap();
        let root = dir.join("alacritty.toml");
        let target = dir.join("themes/custom/review.toml");
        let original = fs::read_to_string(&entry.path).unwrap();
        let result = (|| -> anyhow::Result<()> {
            let mut graph = ConfigGraph::create(&root)?;
            graph.save()?;
            let before = fs::read(&root)?;
            graph.stage_theme(target.clone(), &original, true)?;
            anyhow::ensure!(!target.exists(), "preset copied before explicit save");
            anyhow::ensure!(
                fs::read(&root)? == before,
                "root changed before explicit save"
            );
            graph.save()?;
            let reloaded = ConfigGraph::load(&root)?;
            anyhow::ensure!(
                fs::canonicalize(&target)? == reloaded.active_theme_path.clone().unwrap(),
                "theme path not effective after re-read"
            );
            anyhow::ensure!(
                fs::read_to_string(&entry.path)? == original,
                "preset source modified"
            );
            Ok(())
        })();
        if let Err(error) = result {
            failures.push(format!("{}: {error:#}", entry.name));
        }
    }
    println!(
        "Bundled themes: {} usable, {} diagnostics, {} save failures",
        catalog.entries.len(),
        catalog.warnings.len(),
        failures.len()
    );
    for warning in catalog.warnings {
        println!("catalog diagnostic: {warning}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn four_catalog_sources_keep_paths_distinct_and_diagnose_only_broken_files() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let resource_dir = repo.join("vendor/alacritty-theme");
    let workspace = TempDir::new().unwrap();
    let root = workspace.path();
    let raw = "[colors.primary]\nbackground = \"#123456\"\nforeground = \"#abcdef\"\n";
    let local = root.join("themes/shared.toml");
    let local_preset = root.join("themes/themes/shared.toml");
    let custom = root.join("themes/custom/shared.toml");
    fs::create_dir_all(local_preset.parent().unwrap()).unwrap();
    fs::create_dir_all(custom.parent().unwrap()).unwrap();
    for path in [&local, &local_preset, &custom] {
        fs::write(path, raw).unwrap();
    }
    let broken = root.join("themes/broken.toml");
    let empty = root.join("themes/empty.toml");
    fs::write(&broken, "[colors.primary\n").unwrap();
    fs::write(&empty, "").unwrap();
    let catalog = ThemeCatalog::load(root, Some(&resource_dir)).unwrap();
    for (path, source) in [
        (&local, ThemeSource::LocalTheme),
        (&local_preset, ThemeSource::LocalPreset),
        (&custom, ThemeSource::CustomTheme),
    ] {
        let canonical = fs::canonicalize(path).unwrap();
        assert!(
            catalog
                .entries
                .iter()
                .any(|entry| entry.path == canonical && entry.source == source)
        );
    }
    assert!(
        catalog
            .entries
            .iter()
            .any(|entry| entry.source == ThemeSource::BundledPreset)
    );
    assert_eq!(catalog.warnings.len(), 2);
    fs::write(&broken, raw).unwrap();
    fs::write(&empty, raw).unwrap();
    let recovered = ThemeCatalog::load(root, Some(&resource_dir)).unwrap();
    assert_eq!(recovered.entries.len(), catalog.entries.len() + 2);
    assert!(recovered.warnings.is_empty());
}

#[test]
fn catalog_reports_mixed_local_file_without_exposing_unsafe_theme_action() {
    let workspace = TempDir::new().unwrap();
    let dir = workspace.path().join("themes");
    fs::create_dir(&dir).unwrap();
    let mixed = dir.join("mixed.toml");
    let independent = dir.join("appearance.toml");
    fs::write(
        &mixed,
        "[colors.primary]\nbackground='#123456'\n[env]\nKEEP='untouched'\n",
    )
    .unwrap();
    fs::write(&independent, "[colors.primary]\nbackground='#abcdef'\n").unwrap();
    let catalog = ThemeCatalog::load(workspace.path(), None).unwrap();
    let mixed = fs::canonicalize(mixed).unwrap();
    let independent = fs::canonicalize(independent).unwrap();
    assert!(!catalog.entries.iter().any(|entry| entry.path == mixed));
    assert!(
        catalog
            .entries
            .iter()
            .any(|entry| entry.path == independent)
    );
    assert!(
        catalog
            .warnings
            .iter()
            .any(|warning| warning.contains("mixed.toml")
                && warning.contains("edit mixed configuration imports in Configuration instead"))
    );
}
