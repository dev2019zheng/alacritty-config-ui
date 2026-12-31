mod color;
mod cursor;
mod font;
mod general;
mod rgb;
mod scrolling;
mod selection;
mod window;

pub use color::{CellColor, Colors, NamedColors};
pub use cursor::{CursorBlinking, CursorConfig, CursorShape, CursorStyleConfig, ViModeStyle};
pub use font::{FontConfig, FontFace, Offset};
pub use general::GeneralConfig;
pub use rgb::Rgb;
pub use scrolling::ScrollingConfig;
pub use selection::SelectionConfig;
pub use window::{
    Decorations, Dimensions, OptionAsAlt, Padding, StartupMode, WindowConfig, WindowLevel,
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorConfig {
    pub mouse: MouseConfig,
    pub keyboard: KeyboardConfig,
    pub general: GeneralConfig,
    pub scrolling: ScrollingConfig,
    pub cursor: CursorConfig,
    pub selection: SelectionConfig,
    pub font: FontConfig,
    pub window: WindowConfig,
    pub colors: Colors,
}

// Keep arbitrary binding keys/values from the input. The editor only authors
// simple native action and chars rows; unsupported command rows are read-only.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseConfig {
    pub hide_when_typing: bool,
    pub bindings: Vec<serde_json::Map<String, serde_json::Value>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardConfig {
    pub bindings: Vec<serde_json::Map<String, serde_json::Value>>,
}
