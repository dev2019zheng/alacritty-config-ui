use font_kit::source::SystemSource;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize)]
pub struct FontFamilyInfo {
    family: String,
    styles: Vec<String>,
}

#[tauri::command]
pub fn list_system_fonts() -> Vec<String> {
    let mut families = SystemSource::new().all_families().unwrap_or_default();
    families.sort();
    families.dedup();
    families
}

/// Discover installed faces instead of presenting a fixed list of Regular/Bold/etc.
/// OpenType subfamily names provide the actual style labels for a named font family.
/// Do not invent fallback labels when the installed font doesn't expose a name.
#[tauri::command]
pub async fn list_system_font_faces() -> Result<Vec<FontFamilyInfo>, String> {
    tauri::async_runtime::spawn_blocking(discover_font_faces)
        .await
        .map_err(|e| format!("Font discovery failed: {e}"))?
}

fn discover_font_faces() -> Result<Vec<FontFamilyInfo>, String> {
    let source = SystemSource::new();
    let families = source
        .all_families()
        .map_err(|e| format!("Cannot enumerate system fonts: {e}"))?;
    let mut result = Vec::new();
    let mut loaded_fonts = 0;
    for family in families.into_iter().collect::<BTreeSet<_>>() {
        let mut styles = BTreeSet::new();
        if let Ok(faces) = source.select_family_by_name(&family) {
            for handle in faces.fonts() {
                if let Ok(font) = handle.load() {
                    loaded_fonts += 1;
                    if let Some(names) = font.load_font_table(u32::from_be_bytes(*b"name"))
                        && let Some(style) = font_subfamily(&names, &family)
                    {
                        styles.insert(style);
                        continue;
                    }
                    // Some non-SFNT fonts expose only full and family names.
                    // A nonempty style suffix is an observed name, not a guessed style.
                    let full = font.full_name();
                    let native_family = font.family_name();
                    if let Some(style) = full
                        .strip_prefix(&native_family)
                        .or_else(|| full.strip_prefix(&family))
                    {
                        let style = style.trim();
                        if !style.is_empty() {
                            styles.insert(style.to_owned());
                        }
                    }
                }
            }
        }
        result.push(FontFamilyInfo {
            family,
            styles: styles.into_iter().collect(),
        });
    }
    if result.is_empty() || loaded_fonts == 0 {
        return Err(
            "No installed font faces could be loaded. Existing font settings are preserved.".into(),
        );
    }
    Ok(result)
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        bytes.get(offset..offset.checked_add(2)?)?.try_into().ok()?,
    ))
}

#[derive(Debug)]
struct NameRecord {
    name: String,
    id: u16,
    platform: u16,
    language: u16,
    encoding: u16,
}

/// Read a bounded OpenType `name` table. English Unicode records are preferred;
/// other valid Unicode/localized names can be used if English is absent.
fn name_records(table: &[u8]) -> Vec<NameRecord> {
    let Some(count) = read_u16(table, 2).map(usize::from) else {
        return Vec::new();
    };
    let Some(storage) = read_u16(table, 4).map(usize::from) else {
        return Vec::new();
    };
    let mut records = Vec::new();
    for i in 0..count {
        let offset = 6 + i * 12;
        let Some((platform, encoding, language, id, length, start)) = (|| {
            Some((
                read_u16(table, offset)?,
                read_u16(table, offset + 2)?,
                read_u16(table, offset + 4)?,
                read_u16(table, offset + 6)?,
                read_u16(table, offset + 8)? as usize,
                storage.checked_add(read_u16(table, offset + 10)? as usize)?,
            ))
        })() else {
            break;
        };
        if !matches!(id, 1 | 2 | 16 | 17) {
            continue;
        }
        let Some(end) = start.checked_add(length) else {
            continue;
        };
        let Some(bytes) = table.get(start..end) else {
            continue;
        };
        let name = if matches!(platform, 0 | 3) && length % 2 == 0 {
            String::from_utf16(
                &bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_be_bytes(*c))
                    .collect::<Vec<_>>(),
            )
            .ok()
        } else if platform == 1 && encoding == 0 && bytes.is_ascii() {
            // Mac Roman ASCII subset is identical. Don't guess non-ASCII encodings.
            String::from_utf8(bytes.to_vec()).ok()
        } else {
            None
        };
        if let Some(name) = name
            .map(|n| n.trim().to_owned())
            .filter(|n| !n.is_empty() && !n.contains('\0'))
        {
            records.push(NameRecord {
                name,
                id,
                platform,
                language,
                encoding,
            });
        }
    }
    records
}

fn record_rank(record: &NameRecord) -> u8 {
    match (record.platform, record.language) {
        (3, 0x0409) => 0, // Windows English (United States)
        (3, lang) if lang & 0x3ff == 9 => 1,
        (1, 0) => 2, // Macintosh English
        (0, _) => 3, // Unicode
        (3, _) => 4,
        _ => 5,
    }
}

fn font_subfamily(table: &[u8], family: &str) -> Option<String> {
    let records = name_records(table);
    // Match style name to the family's actual naming convention. A typographic
    // family can group weights that are separate legacy font families.
    let candidates = records.iter().filter_map(|style| {
        let family_id = match style.id {
            2 => 1,
            17 => 16,
            _ => return None,
        };
        let matched = records.iter().any(|candidate| {
            candidate.id == family_id
                && candidate.name.eq_ignore_ascii_case(family)
                && candidate.platform == style.platform
                && candidate.encoding == style.encoding
                && candidate.language == style.language
        });
        let rank = (
            if matched { 0 } else { 1 },
            record_rank(style),
            if style.id == 17 { 0 } else { 1 },
        );
        Some((rank, style.name.clone()))
    });
    candidates
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(entries: &[(u16, &str)]) -> Vec<u8> {
        let mut table = Vec::new();
        let mut strings = Vec::new();
        for value in [0, entries.len() as u16, (6 + 12 * entries.len()) as u16] {
            table.extend(value.to_be_bytes());
        }
        for (id, name) in entries {
            let encoded: Vec<u8> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
            for value in [
                3u16,
                1,
                0x0409,
                *id,
                encoded.len() as u16,
                strings.len() as u16,
            ] {
                table.extend(value.to_be_bytes());
            }
            strings.extend(encoded);
        }
        table.extend(strings);
        table
    }

    #[test]
    fn actual_subfamily_names_match_family_conventions() {
        let names = table(&[
            (1, "Fixture Light"),
            (2, "Italic"),
            (16, "Fixture"),
            (17, "Light Italic"),
        ]);
        assert_eq!(
            font_subfamily(&names, "Fixture Light").as_deref(),
            Some("Italic")
        );
        assert_eq!(
            font_subfamily(&names, "Fixture").as_deref(),
            Some("Light Italic")
        );
        assert!(font_subfamily(&[0, 0, 0, 1], "Fixture").is_none());
        assert!(font_subfamily(&table(&[(1, "Fixture")]), "Fixture").is_none());
    }

    #[test]
    fn actual_font_discovery_where_fonts_installed() {
        // CI minimal hosts can legitimately lack fonts. If the host has readable
        // faces, check sorted unique lists; never assert a made-up inventory.
        let installed = SystemSource::new().all_families().unwrap_or_default();
        if !installed.is_empty() {
            let families = discover_font_faces().expect("enumeration should load installed faces");
            assert!(!families.is_empty());
            assert!(families.iter().any(|family| !family.styles.is_empty()));
            let style_count: usize = families.iter().map(|family| family.styles.len()).sum();
            eprintln!(
                "font discovery: {} installed families, {} actual style names",
                families.len(),
                style_count
            );
            assert!(
                families
                    .windows(2)
                    .all(|pair| pair[0].family < pair[1].family)
            );
            assert!(
                families
                    .iter()
                    .all(|family| family.styles.windows(2).all(|pair| pair[0] < pair[1]))
            );
        }
    }
}
