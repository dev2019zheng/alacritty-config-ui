//! Conservative single Unicode scalar policy for the fixed preview scene.
//! Format controls are excluded independently of printable glyph coverage.
//! Cf ranges follow Unicode 16.0 general category; separators/noncharacters
//! are also excluded. Shared by the native planner and standalone helper.
pub fn allowed_scalar(value: u32) -> Option<char> {
    let ch = char::from_u32(value)?;
    if ch.is_control()
        || matches!(
            value,
            0xAD | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F
            | 0x890..=0x891 | 0x8E2 | 0x180E | 0x200B..=0x200F
            | 0x2028..=0x202E | 0x2060..=0x206F | 0xFEFF | 0xFFF9..=0xFFFB
            | 0x110BD | 0x110CD | 0x13430..=0x1343F | 0x1BCA0..=0x1BCA3
            | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F
            | 0xFDD0..=0xFDEF
        )
        || value & 0xFFFF >= 0xFFFE
    {
        None
    } else {
        Some(ch)
    }
}
