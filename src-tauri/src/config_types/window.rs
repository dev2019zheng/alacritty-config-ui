use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Padding {
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub dimensions: Dimensions,
    pub startup_mode: StartupMode,
    pub level: WindowLevel,
    pub resize_increments: bool,
    pub title: String,
    pub padding: Padding,
    pub dynamic_padding: bool,
    pub decorations: Decorations,
    pub opacity: f32,
    pub blur: bool,
    pub option_as_alt: OptionAsAlt,
    pub dynamic_title: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            dimensions: Dimensions::default(),
            startup_mode: StartupMode::default(),
            level: WindowLevel::default(),
            resize_increments: false,
            title: "Alacritty".to_owned(),
            padding: Padding::default(),
            dynamic_padding: false,
            decorations: Decorations::default(),
            opacity: 1.0,
            blur: false,
            option_as_alt: OptionAsAlt::default(),
            dynamic_title: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decorations {
    #[default]
    Full,
    Transparent,
    Buttonless,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OptionAsAlt {
    OnlyLeft,
    OnlyRight,
    Both,
    #[default]
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dimensions {
    pub columns: u32,
    pub lines: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupMode {
    #[default]
    Windowed,
    Maximized,
    Fullscreen,
    SimpleFullscreen,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowLevel {
    #[default]
    Normal,
    AlwaysOnTop,
}
