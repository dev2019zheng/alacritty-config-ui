// Desktop-independent fixture harness for the actual native graph and DTOs.
// Full Tauri/Alacritty integration still requires the normal platform toolchain.
#[path = "../../../src-tauri/src/config_graph/mod.rs"]
pub mod config_graph;
#[path = "../../../src-tauri/src/config_types/mod.rs"]
pub mod config_types;
#[path = "../../../src-tauri/src/dto.rs"]
pub mod dto;
#[path = "../../../src-tauri/src/state.rs"]
pub mod state;
#[path = "../../../src-tauri/src/theme_catalog/mod.rs"]
pub mod theme_catalog;

#[path = "../../../src-tauri/src/preview_source.rs"]
pub mod preview_source;
