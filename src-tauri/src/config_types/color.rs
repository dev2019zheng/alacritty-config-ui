use serde::de::Deserializer;
use serde::{Deserialize, Serialize, Serializer};

use super::Rgb;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub dim: Option<NamedColors>,
    pub transparent_background_colors: bool,
    pub vi_mode_cursor: CursorColors,
    pub search: SearchColors,
    pub draw_bold_text_with_bright_colors: bool,
    pub primary: PrimaryColors,
    pub cursor: CursorColors,
    pub selection: SelectionColors,
    pub normal: NamedColors,
    pub bright: NamedColors,
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            dim: None,
            transparent_background_colors: false,
            vi_mode_cursor: CursorColors::default(),
            search: SearchColors::default(),
            draw_bold_text_with_bright_colors: false,
            primary: PrimaryColors::default(),
            cursor: CursorColors::default(),
            selection: SelectionColors::default(),
            normal: NamedColors::default_normal(),
            bright: NamedColors::default_bright(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrimaryColors {
    pub background: Rgb,
    pub foreground: Rgb,
    pub dim_foreground: Option<Rgb>,
    pub bright_foreground: Option<Rgb>,
}

impl Default for PrimaryColors {
    fn default() -> Self {
        Self {
            background: Rgb::new(0x18, 0x18, 0x18),
            foreground: Rgb::new(0xD8, 0xD8, 0xD8),
            dim_foreground: None,
            bright_foreground: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CursorColors {
    #[serde(alias = "foreground")]
    pub text: CellColor,
    #[serde(alias = "background")]
    pub cursor: CellColor,
}

impl Default for CursorColors {
    fn default() -> Self {
        Self {
            text: CellColor::CellBackground,
            cursor: CellColor::CellForeground,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SelectionColors {
    #[serde(alias = "foreground")]
    pub text: CellColor,
    pub background: CellColor,
}

impl Default for SelectionColors {
    fn default() -> Self {
        Self {
            text: CellColor::CellBackground,
            background: CellColor::CellForeground,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NamedColors {
    pub black: Rgb,
    pub red: Rgb,
    pub green: Rgb,
    pub yellow: Rgb,
    pub blue: Rgb,
    pub magenta: Rgb,
    pub cyan: Rgb,
    pub white: Rgb,
}

impl NamedColors {
    pub fn default_normal() -> Self {
        Self {
            black: Rgb::new(0x18, 0x18, 0x18),
            red: Rgb::new(0xAC, 0x42, 0x42),
            green: Rgb::new(0x90, 0xA9, 0x59),
            yellow: Rgb::new(0xF4, 0xBF, 0x75),
            blue: Rgb::new(0x6A, 0x9F, 0xB5),
            magenta: Rgb::new(0xAA, 0x75, 0x9F),
            cyan: Rgb::new(0x75, 0xB5, 0xAA),
            white: Rgb::new(0xD8, 0xD8, 0xD8),
        }
    }

    pub fn default_dim() -> Self {
        Self {
            black: Rgb::new(0x0F, 0x0F, 0x0F),
            red: Rgb::new(0x71, 0x2B, 0x2B),
            green: Rgb::new(0x5F, 0x6F, 0x3A),
            yellow: Rgb::new(0xA1, 0x7E, 0x4D),
            blue: Rgb::new(0x45, 0x68, 0x77),
            magenta: Rgb::new(0x70, 0x4D, 0x68),
            cyan: Rgb::new(0x4D, 0x77, 0x70),
            white: Rgb::new(0x8E, 0x8E, 0x8E),
        }
    }

    pub fn default_bright() -> Self {
        Self {
            black: Rgb::new(0x6B, 0x6B, 0x6B),
            red: Rgb::new(0xC5, 0x55, 0x55),
            green: Rgb::new(0xAA, 0xC4, 0x74),
            yellow: Rgb::new(0xFE, 0xCA, 0x88),
            blue: Rgb::new(0x82, 0xB8, 0xC8),
            magenta: Rgb::new(0xC2, 0x8C, 0xB8),
            cyan: Rgb::new(0x93, 0xD3, 0xC3),
            white: Rgb::new(0xF8, 0xF8, 0xF8),
        }
    }
}

impl Default for NamedColors {
    fn default() -> Self {
        Self::default_normal()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellColor {
    CellBackground,
    #[default]
    CellForeground,
    Rgb(Rgb),
}

impl CellColor {
    pub fn as_display_string(self) -> String {
        match self {
            Self::CellBackground => "CellBackground".to_owned(),
            Self::CellForeground => "CellForeground".to_owned(),
            Self::Rgb(rgb) => rgb.to_hex(),
        }
    }
}

impl Serialize for CellColor {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.as_display_string())
    }
}

impl<'de> Deserialize<'de> for CellColor {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        match value.as_str() {
            "CellBackground" => Ok(Self::CellBackground),
            "CellForeground" => Ok(Self::CellForeground),
            _ => Ok(Self::Rgb(value.parse().map_err(serde::de::Error::custom)?)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchMatch {
    pub foreground: CellColor,
    pub background: CellColor,
}
impl Default for SearchMatch {
    fn default() -> Self {
        Self {
            foreground: CellColor::Rgb(Rgb::new(0x18, 0x18, 0x18)),
            background: CellColor::Rgb(Rgb::new(0xAC, 0x42, 0x42)),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchColors {
    pub matches: SearchMatch,
    pub focused_match: SearchMatch,
}
impl Default for SearchColors {
    fn default() -> Self {
        Self {
            matches: SearchMatch::default(),
            focused_match: SearchMatch {
                foreground: CellColor::Rgb(Rgb::new(0x18, 0x18, 0x18)),
                background: CellColor::Rgb(Rgb::new(0xF4, 0xBF, 0x75)),
            },
        }
    }
}
