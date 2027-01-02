//! Exact one-face draft changes for Font Doctor. The normal editor's broad
//! update() intentionally cascades normal-family changes to inherited faces;
//! a diagnostic suggestion must not silently change other faces.
use super::{ConfigGraph, GraphRevision, collect, parse, path_value, save};
use crate::{
    config_types::{EditorConfig, FontFace},
    preview_source::FontRole,
};
use anyhow::{Context, Result, ensure};
use serde_json::Value as Json;
use std::{collections::BTreeMap, path::Path};
use toml_edit::DocumentMut;

fn managed_color_path(path: &Path) -> bool {
    path.components()
        .any(|part| part.as_os_str() == ".alacritty-config-ui-auto")
}
fn role_key(role: FontRole) -> &'static str {
    match role {
        FontRole::Normal => "normal",
        FontRole::Bold => "bold",
        FontRole::Italic => "italic",
        FontRole::BoldItalic => "bold_italic",
    }
}
fn face_mut(config: &mut EditorConfig, role: FontRole) -> &mut FontFace {
    match role {
        FontRole::Normal => &mut config.font.normal,
        FontRole::Bold => &mut config.font.bold,
        FontRole::Italic => &mut config.font.italic,
        FontRole::BoldItalic => &mut config.font.bold_italic,
    }
}
impl ConfigGraph {
    /// Stage the two exact selected font-face keys in native memory. Existing
    /// owner follows graph order; a protected owner's effective scalar is
    /// overridden in Root (never write protected import). New keys are local
    /// Root overrides, never materialized into color-only theme resources.
    pub(crate) fn stage_font_doctor_face(
        &mut self,
        expected: &GraphRevision,
        role: FontRole,
        family: &str,
        style: &str,
    ) -> Result<()> {
        self.verify_revision(expected)?;
        ensure!(
            self.is_complete() && !self.read_only,
            "Font adoption needs a complete writable configuration"
        );
        let mut next = self.clone();
        next.staged = save::patch_draft(self)?;
        let loaded = collect(&next.root_path, &next.staged, next.originals.clone())?;
        let mut before = loaded.merged;
        let mut values = BTreeMap::new();
        for path in &loaded.order {
            if let Some(raw) = next.working(path)? {
                values.insert(path.clone(), parse(&raw, path)?);
            }
        }
        let raw_key =
            |r: FontRole, k: &str| vec!["font".to_owned(), role_key(r).to_owned(), k.to_owned()];
        let winner = |keys: &[String]| {
            loaded.order.iter().rev().find_map(|path| {
                values
                    .get(path)
                    .and_then(|value| path_value(value, keys))
                    .map(|value| (path, value))
            })
        };
        if role == FontRole::Normal && before.font.normal.family != family {
            for r in [FontRole::Bold, FontRole::Italic, FontRole::BoldItalic] {
                ensure!(
                    winner(&raw_key(r, "family")).is_some(),
                    "Normal family changes inherited faces; use the regular Font editor"
                );
            }
        }
        let mut docs = BTreeMap::<_, DocumentMut>::new();
        for (key, desired) in [("family", family), ("style", style)] {
            let keys = raw_key(role, key);
            let winning = winner(&keys);
            if winning.is_some_and(|(_, v)| v.as_str() == Some(desired)) {
                continue;
            }
            let owner = winning
                .map(|(path, _)| {
                    if next.path_read_only(path) || managed_color_path(path) {
                        &next.root_path
                    } else {
                        path
                    }
                })
                .unwrap_or(&next.root_path)
                .clone();
            ensure!(
                loaded.order.contains(&owner)
                    && !next.path_read_only(&owner)
                    && !managed_color_path(&owner),
                "Font adoption target is not a writable loaded source"
            );
            if !docs.contains_key(&owner) {
                let raw = next
                    .working(&owner)?
                    .context("Font adoption source missing")?;
                docs.insert(owner.clone(), raw.parse()?);
            }
            save::set_value(
                docs.get_mut(&owner).expect("owner inserted"),
                &keys,
                &Json::String(desired.to_owned()),
            )?;
        }
        ensure!(
            !docs.is_empty(),
            "Font face already uses these explicit values"
        );
        for (owner, document) in docs {
            next.staged.insert(owner, Some(document.to_string()));
        }
        next.refresh()?;
        *face_mut(&mut before, role) = FontFace::new(family, style);
        ensure!(
            next.baseline == before,
            "Font adoption would change unrelated configuration"
        );
        // A model default matching a requested style is not proof it was written:
        // independently confirm the actual explicit effective winning raw values.
        for (key, desired) in [("family", family), ("style", style)] {
            let keys = raw_key(role, key);
            let mut found = None;
            for path in next.order.iter().rev() {
                if let Some(raw) = next.working(path)? {
                    let value = parse(&raw, path)?;
                    if let Some(value) = path_value(&value, &keys) {
                        found = value.as_str().map(str::to_owned);
                        break;
                    }
                }
            }
            ensure!(
                found.as_deref() == Some(desired),
                "Font adoption keys are shadowed"
            );
        }
        next.merged = next.baseline.clone();
        next.dirty = true;
        next.draft_counter = self.draft_counter.wrapping_add(1);
        next.verify_revision(&next.revision())?;
        *self = next;
        Ok(())
    }

    /// Undo is restricted by the caller to the single most recent exact
    /// post-adoption revision. The old in-memory draft is restored without
    /// resurrecting an old revision or writing/reading unrelated source data.
    pub(crate) fn undo_font_doctor_face(
        &mut self,
        expected: &GraphRevision,
        mut before: Self,
    ) -> Result<()> {
        self.verify_revision(expected)?;
        before.verify_revision(&before.revision())?;
        ensure!(
            self.root_identity == before.root_identity && self.epoch == before.epoch,
            "Font undo belongs to a different graph"
        );
        ensure!(
            self.originals == before.originals && self.identities == before.identities,
            "Font undo source snapshots differ"
        );
        before.draft_counter = self.draft_counter.wrapping_add(1);
        *self = before;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn selected_style_is_made_explicit_and_undo_restores_omission() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("root.toml");
        let raw = "[font.normal]\nfamily = \"DejaVu Sans Mono\"\n# untouched\n[font.bold]\nunknown = true\n";
        fs::write(&root, raw).unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let before = graph.clone();
        let revision = graph.revision();
        graph
            .stage_font_doctor_face(&revision, FontRole::Bold, "DejaVu Sans Mono", "Bold")
            .unwrap();
        assert!(graph.dirty);
        let snapshot = graph.snapshot().unwrap();
        let staged = snapshot
            .documents
            .iter()
            .find(|d| d.path == root)
            .unwrap()
            .raw
            .as_ref()
            .unwrap();
        assert!(
            staged.contains("style = \"Bold\"")
                && staged.contains("unknown = true")
                && staged.contains("# untouched")
        );
        assert_eq!(fs::read_to_string(&root).unwrap(), raw);
        let adopted = graph.revision();
        graph.undo_font_doctor_face(&adopted, before).unwrap();
        assert!(!graph.dirty);
        assert_ne!(graph.revision(), revision);
        let restored = graph.snapshot().unwrap();
        assert_eq!(
            restored
                .documents
                .iter()
                .find(|d| d.path == root)
                .unwrap()
                .raw
                .as_deref(),
            Some(raw)
        );
        assert_eq!(fs::read_to_string(&root).unwrap(), raw);
    }
    #[test]
    fn normal_family_cannot_silently_change_inherited_roles() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("root.toml");
        fs::write(&root, "[font.normal]\nfamily=\"A\"\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let revision = graph.revision();
        assert!(
            graph
                .stage_font_doctor_face(&revision, FontRole::Normal, "B", "Book")
                .is_err()
        );
        assert_eq!(graph.revision(), revision);
        assert!(!graph.dirty);
    }
    #[test]
    fn preserves_prior_draft_and_refuses_stale_undo() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("root.toml");
        fs::write(
            &root,
            "[font.normal]\nfamily=\"A\"\n[font.bold]\nfamily=\"B\"\nstyle=\"Bold\"\n",
        )
        .unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let mut draft = graph.merged.clone();
        draft.window.opacity = 0.7;
        graph.update(draft).unwrap();
        let before = graph.clone();
        let rev = graph.revision();
        graph
            .stage_font_doctor_face(&rev, FontRole::Bold, "C", "Book")
            .unwrap();
        assert_eq!(graph.merged.window.opacity, 0.7);
        let adopted = graph.revision();
        let mut edit = graph.merged.clone();
        edit.font.size = 13.0;
        graph.update(edit).unwrap();
        assert!(graph.undo_font_doctor_face(&adopted, before).is_err());
        assert_eq!(graph.merged.font.size, 13.0);
    }

    #[test]
    fn new_face_fields_never_modify_color_only_theme() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("root.toml");
        let theme = directory.path().join("theme.toml");
        let theme_raw = "[colors.primary]\nbackground='#122334'\nforeground='#abcdef'\n";
        fs::write(&theme, theme_raw).unwrap();
        fs::write(
            &root,
            "[general]\nimport=['theme.toml']\n[font.normal]\nfamily='DejaVu Sans Mono'\n",
        )
        .unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let revision = graph.revision();
        graph
            .stage_font_doctor_face(&revision, FontRole::Italic, "DejaVu Sans Mono", "Oblique")
            .unwrap();
        let snapshot = graph.snapshot().unwrap();
        assert_eq!(
            snapshot
                .documents
                .iter()
                .find(|d| d.path == theme)
                .unwrap()
                .raw
                .as_deref(),
            Some(theme_raw)
        );
        let root_draft = snapshot
            .documents
            .iter()
            .find(|d| d.path == root)
            .unwrap()
            .raw
            .as_ref()
            .unwrap();
        assert!(root_draft.contains("Oblique"));
        assert_eq!(fs::read_to_string(&theme).unwrap(), theme_raw);
        graph.save().unwrap();
        assert_eq!(fs::read_to_string(&theme).unwrap(), theme_raw);
        let reloaded = ConfigGraph::load(&root).unwrap();
        assert_eq!(reloaded.merged.font.italic.style, "Oblique");
        assert_eq!(reloaded.merged.font.bold.family, "DejaVu Sans Mono");
    }

    #[test]
    fn protected_font_owner_remains_unchanged_after_explicit_save() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("root.toml");
        let shared = directory.path().join("base.toml");
        let raw = "[font.bold]\nfamily='Old'\nstyle='Bold'\n";
        fs::write(&shared, raw).unwrap();
        fs::write(&root, "[general]\nimport=['base.toml']\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        graph.protected.insert(shared.clone());
        let rev = graph.revision();
        graph
            .stage_font_doctor_face(&rev, FontRole::Bold, "DejaVu Sans Mono", "Book")
            .unwrap();
        assert_eq!(fs::read_to_string(&shared).unwrap(), raw);
        graph.save().unwrap();
        assert_eq!(fs::read_to_string(&shared).unwrap(), raw);
        let restored = ConfigGraph::load(&root).unwrap();
        assert_eq!(restored.merged.font.bold.family, "DejaVu Sans Mono");
        assert_eq!(restored.merged.font.bold.style, "Book");
    }
}
