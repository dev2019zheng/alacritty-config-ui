use serde::{Deserialize, Serialize};

use crate::{
    config_graph::{ConfigGraph, GraphRevision, ThemeDocumentConfig},
    config_types::EditorConfig,
    theme_catalog::{ThemeEntry, ThemeSource},
};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigStateDto {
    pub merged: EditorConfig,
    pub revision: GraphRevision,
    pub root_path: String,
    pub base_path: Option<String>,
    pub active_theme_path: Option<String>,
    pub dirty: bool,
    pub read_only: bool,
    pub backups: Vec<String>,
    pub warnings: Vec<String>,
    pub files: ConfigFilesDto,
}

impl ConfigStateDto {
    pub fn from_graph(graph: &ConfigGraph) -> Self {
        Self {
            merged: graph.merged.clone(),
            revision: graph.revision(),
            root_path: graph.root_path.to_string_lossy().into_owned(),
            base_path: graph
                .base_path
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
            active_theme_path: graph
                .active_theme_path
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
            dirty: graph.dirty,
            read_only: graph.read_only,
            backups: graph.backups(),
            warnings: graph.warnings.clone(),
            files: ConfigFilesDto {
                root: FileStatusDto::from_graph(graph, &graph.root_path),
                base: graph
                    .base_path
                    .as_ref()
                    .map(|path| FileStatusDto::from_graph(graph, path)),
                theme: graph
                    .active_theme_path
                    .as_ref()
                    .map(|path| FileStatusDto::from_graph(graph, path)),
            },
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ConfigFilesDto {
    pub root: FileStatusDto,
    pub base: Option<FileStatusDto>,
    pub theme: Option<FileStatusDto>,
}
#[derive(Clone, Debug, Serialize)]
pub struct FileStatusDto {
    pub exists: bool,
    pub writable: bool,
    pub staged: bool,
}
impl FileStatusDto {
    fn from_graph(graph: &ConfigGraph, path: &std::path::Path) -> Self {
        let (exists, writable, staged) = graph.file_status(path);
        Self {
            exists,
            writable,
            staged,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ThemeSourceDto {
    BundledPreset,
    LocalPreset,
    LocalTheme,
    CustomTheme,
}

impl ThemeSourceDto {
    pub fn is_preset(&self) -> bool {
        matches!(self, Self::BundledPreset | Self::LocalPreset)
    }
}

impl From<&ThemeSource> for ThemeSourceDto {
    fn from(value: &ThemeSource) -> Self {
        match value {
            ThemeSource::BundledPreset => Self::BundledPreset,
            ThemeSource::LocalPreset => Self::LocalPreset,
            ThemeSource::LocalTheme => Self::LocalTheme,
            ThemeSource::CustomTheme => Self::CustomTheme,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeEntryDto {
    pub name: String,
    pub path: String,
    pub source: ThemeSourceDto,
    pub fragment: ThemeDocumentConfig,
    #[serde(default)]
    pub explicit_fields: Vec<String>,
}

impl From<&ThemeEntry> for ThemeEntryDto {
    fn from(value: &ThemeEntry) -> Self {
        Self {
            name: value.name.clone(),
            path: value.path.to_string_lossy().into_owned(),
            source: ThemeSourceDto::from(&value.source),
            fragment: value.fragment.clone(),
            explicit_fields: value.explicit_fields.clone(),
        }
    }
}
