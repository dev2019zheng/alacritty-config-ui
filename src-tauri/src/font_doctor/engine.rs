//! Local, bounded font-file diagnostics. OS font discovery identifies installed
//! handles; ttf-parser examines the selected file/collection face, not the
//! rendered terminal or its fallback chain.
use crate::preview_source::{FamilyOrigin, FontRequest, FontRole, StyleOrigin};
use font_kit::{handle::Handle, source::SystemSource};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{File, Metadata, OpenOptions},
    io::Read,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use ttf_parser::{Face, cmap::Format, name::name_id};
use unicode_general_category::{GeneralCategory, get_general_category};

const MAX_FONT_BYTES: usize = 64 * 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 256 * 1024 * 1024;
const MAX_HANDLES_PER_FAMILY: usize = 64;
const MAX_FAMILIES: usize = 8192;
#[cfg(any(target_os = "linux", windows))]
const MAX_INVENTORY_HANDLES: usize = 16384;
const MAX_NAME_BYTES: usize = 512;
const MAX_NAMES: usize = 1024;
const TIME_LIMIT: Duration = Duration::from_secs(20);
const SAMPLES: &[u32] = &[
    0x41, 0x30, 0xe0b0, 0xe0b1, 0xe0b2, 0xe0b3, 0xf015, 0xf013, 0x4e2d, 0x6587, 0x1f600, 0x2500,
    0x2502, 0x2588,
];
const WIDTH_SAMPLES: &[char] = &['i', 'm', 'W', '0', '@'];
const TOLERANCE_EM: f32 = 0.001;
pub const FORMAT_VERSION: &str = "FD sample set 1";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceIdentity {
    pub id: String,
    pub family: String,
    pub style: Option<String>,
    pub postscript_name: Option<String>,
    pub full_name: String,
    pub index: u32,
    pub variable: Option<bool>,
    pub adoptable: bool,
    /// Only a content fingerprint is visible; actual system paths stay native-only.
    pub fingerprint: String,
    pub content_sha256: String,
    pub evidence: &'static str,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub scalar: u32,
    pub state: &'static str,
    pub glyph_id: Option<u16>,
    pub builtin_eligibility: &'static str,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Advance {
    pub scalar: u32,
    pub em: Option<f32>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonoEvidence {
    pub metadata: Option<bool>,
    pub units_per_em: Option<u16>,
    pub advances: Vec<Advance>,
    pub tolerance_em: f32,
    pub state: &'static str,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceReport {
    pub requested: FontRequest,
    pub status: &'static str,
    pub reason: &'static str,
    pub selected: Option<FaceIdentity>,
    pub candidates: Vec<FaceIdentity>,
    pub coverage: Vec<Coverage>,
    pub covered: usize,
    pub checked: usize,
    pub unknown: usize,
    pub mono: MonoEvidence,
    pub fallback: &'static str,
}
pub(crate) struct Inspection {
    pub faces: Vec<FaceReport>,
    pub fingerprint: String,
    pub inventory_evidence: &'static str,
}

pub(crate) fn custom_scalar(value: Option<u32>) -> Result<Option<char>, String> {
    let Some(value) = value else { return Ok(None) };
    let ch = char::from_u32(value).ok_or("Invalid Unicode scalar")?;
    if (0xfdd0..=0xfdef).contains(&value)
        || (0x2060..=0x206f).contains(&value)
        || value & 0xffff >= 0xfffe
    {
        return Err("Unsafe Unicode scalar".to_owned());
    }
    if matches!(
        get_general_category(ch),
        GeneralCategory::Control
            | GeneralCategory::Format
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator
    ) {
        return Err("Unsafe Unicode scalar".to_owned());
    }
    Ok(Some(ch))
}
fn sample_set(custom: Option<char>) -> Vec<u32> {
    let mut values = SAMPLES.to_vec();
    if let Some(ch) = custom
        && !values.contains(&(ch as u32))
    {
        values.push(ch as u32);
    }
    values
}
/// The ranges common to the exact 0.15.1, 0.16.1 & 0.17.0 tags are
/// source-verified, not a proof that the installed or rendered version agrees.
/// 0.17-only U+1FB82..U+1FB8B are unknown without real version confirmation.
fn builtin_eligibility(scalar: u32, enabled: bool) -> &'static str {
    match scalar {
        0x2500..=0x259f | 0xe0b0..=0xe0b3 | 0x1fb00..=0x1fb3b => {
            if enabled {
                "eligible"
            } else {
                "disabled"
            }
        }
        0x1fb82..=0x1fb8b => {
            if enabled {
                "unknown"
            } else {
                "disabled"
            }
        }
        _ => "notApplicable",
    }
}

fn unknown_coverage(samples: &[u32], builtin: bool) -> Vec<Coverage> {
    samples
        .iter()
        .map(|&scalar| Coverage {
            scalar,
            state: "unknown",
            glyph_id: None,
            builtin_eligibility: builtin_eligibility(scalar, builtin),
        })
        .collect()
}
fn unknown_mono() -> MonoEvidence {
    MonoEvidence {
        metadata: None,
        units_per_em: None,
        advances: WIDTH_SAMPLES
            .iter()
            .map(|&ch| Advance {
                scalar: ch as u32,
                em: None,
            })
            .collect(),
        tolerance_em: TOLERANCE_EM,
        state: "unknown",
    }
}
fn glyph(face: &Face<'_>, scalar: u32) -> (&'static str, Option<u16>) {
    let Some(ch) = char::from_u32(scalar) else {
        return ("unknown", None);
    };
    let Some(cmap) = face.tables().cmap else {
        return ("unknown", None);
    };
    let mut supported = false;
    let mut unsupported = false;
    let mut found = BTreeSet::new();
    for sub in cmap.subtables.into_iter().filter(|sub| sub.is_unicode()) {
        match sub.format {
            Format::MixedCoverage => {
                unsupported = true;
                continue;
            }
            Format::UnicodeVariationSequences(_) => continue,
            _ => supported = true,
        }
        if let Some(id) = sub.glyph_index(ch as u32) {
            // Reject .notdef and corrupted out-of-bounds glyph indexes.
            if id.0 == 0 || id.0 >= face.number_of_glyphs() {
                return ("unknown", None);
            }
            found.insert(id.0);
        }
    }
    match found.len() {
        1 => ("present", found.into_iter().next()),
        0 if supported && !unsupported => ("missing", None),
        _ => ("unknown", None),
    }
}
fn coverage_for(face: &Face<'_>, samples: &[u32], builtin: bool) -> Vec<Coverage> {
    samples
        .iter()
        .map(|&scalar| {
            let (state, glyph_id) = glyph(face, scalar);
            Coverage {
                scalar,
                state,
                glyph_id,
                builtin_eligibility: builtin_eligibility(scalar, builtin),
            }
        })
        .collect()
}
fn mono_for(face: &Face<'_>) -> MonoEvidence {
    let units = face.units_per_em();
    let mut widths = unknown_mono();
    widths.metadata = face.tables().post.map(|_| face.is_monospaced());
    widths.units_per_em = Some(units);
    // Unset variation axes do not prove an actual variable-font instance.
    if units == 0 || face.is_variable() {
        return widths;
    }
    let advances = WIDTH_SAMPLES
        .iter()
        .map(|&ch| {
            let em = glyph(face, ch as u32)
                .1
                .and_then(|id| face.glyph_hor_advance(ttf_parser::GlyphId(id)))
                .map(|value| f32::from(value) / f32::from(units));
            Advance {
                scalar: ch as u32,
                em,
            }
        })
        .collect::<Vec<_>>();
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for advance in advances.iter().filter_map(|advance| advance.em) {
        min = min.min(advance);
        max = max.max(advance);
    }
    widths.state = if advances.iter().any(|advance| advance.em.is_none()) || min <= 0.0 {
        "unknown"
    } else if max - min <= TOLERANCE_EM {
        "monospaced"
    } else {
        "proportional"
    };
    widths.advances = advances;
    widths
}

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_BYTES
        && !name.chars().any(|ch| {
            matches!(
                get_general_category(ch),
                GeneralCategory::Control
                    | GeneralCategory::Format
                    | GeneralCategory::LineSeparator
                    | GeneralCategory::ParagraphSeparator
            )
        })
}
fn eq_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
#[derive(Clone)]
struct Name {
    name: String,
    id: u16,
    locale: (u8, u16, u16),
    rank: u8,
}
fn names(face: &Face<'_>) -> Vec<Name> {
    face.names()
        .into_iter()
        .take(MAX_NAMES)
        .filter_map(|record| {
            if !matches!(record.name_id, 1 | 2 | 4 | 6 | 16 | 17 | 21 | 22)
                || record.name.len() > MAX_NAME_BYTES * 2
            {
                return None;
            }
            let name = record.to_string().or_else(|| {
                // Mac Roman ASCII is identical. No guess for unsupported encodings.
                if record.platform_id == ttf_parser::PlatformId::Macintosh
                    && record.encoding_id == 0
                    && record.name.is_ascii()
                {
                    std::str::from_utf8(record.name).ok().map(str::to_owned)
                } else {
                    None
                }
            })?;
            let name = name.trim().to_owned();
            if !safe_name(&name) {
                return None;
            }
            let platform = match record.platform_id {
                ttf_parser::PlatformId::Unicode => 0,
                ttf_parser::PlatformId::Macintosh => 1,
                ttf_parser::PlatformId::Iso => 2,
                ttf_parser::PlatformId::Windows => 3,
                ttf_parser::PlatformId::Custom => 4,
            };
            let rank = match (platform, record.language_id) {
                (3, 0x409) => 0,
                (3, language) if language & 0x3ff == 9 => 1,
                (1, 0) => 2,
                (0, _) => 3,
                _ => 4,
            };
            Some(Name {
                name,
                id: record.name_id,
                locale: (platform, record.encoding_id, record.language_id),
                rank,
            })
        })
        .collect()
}
fn preferred(names: &[Name], id: u16) -> Option<String> {
    names
        .iter()
        .filter(|name| name.id == id)
        .min_by_key(|name| name.rank)
        .map(|name| name.name.clone())
}
fn family_style_pairs(names: &[Name]) -> Vec<(String, String, u8)> {
    let mut result = Vec::new();
    for family in names.iter().filter(|n| matches!(n.id, 1 | 16 | 21)) {
        let style_id = match family.id {
            1 => 2,
            16 => 17,
            _ => 22,
        };
        for style in names
            .iter()
            .filter(|style| style.id == style_id && style.locale == family.locale)
        {
            let rank = family.rank.saturating_mul(3)
                + match family.id {
                    16 => 0,
                    1 => 1,
                    _ => 2,
                };
            result.push((family.name.clone(), style.name.clone(), rank));
        }
    }
    result.sort_by(|a, b| (a.2, &a.0, &a.1).cmp(&(b.2, &b.0, &b.1)));
    result.dedup();
    result
}

#[derive(Clone)]
struct MeasuredFace {
    id: String, // Stable path/handle fingerprint + collection index.
    content_sha256: String,
    index: u32,
    family_style: Vec<(String, String, u8)>,
    names: Vec<Name>,
    full_name: String,
    ps: Option<String>,
    variable: bool,
    weight: u16,
    slanted: bool,
    coverage: Vec<Coverage>,
    mono: MonoEvidence,
    evidence: &'static str,
}
#[derive(Clone, Default)]
struct FamilyScan {
    faces: Vec<MeasuredFace>,
    failures: usize,
    limited: bool,
}
struct Budget<'a> {
    cancel: &'a AtomicBool,
    start: Instant,
    bytes: usize,
}
impl Budget<'_> {
    fn check(&self) -> Result<(), String> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err("Font diagnosis cancelled".into());
        }
        if self.start.elapsed() > TIME_LIMIT {
            return Err("Font diagnosis timed out".into());
        }
        Ok(())
    }
    fn take(&mut self, size: usize) -> Result<(), ()> {
        if size > MAX_FONT_BYTES || self.bytes.saturating_add(size) > MAX_TOTAL_BYTES {
            return Err(());
        }
        self.bytes += size;
        Ok(())
    }
}
fn identity(meta: &Metadata, _file: &File) -> Option<String> {
    if !meta.is_file() {
        return None;
    }
    #[cfg(unix)]
    let id = {
        use std::os::unix::fs::MetadataExt;
        format!("{}:{}", meta.dev(), meta.ino())
    };
    #[cfg(windows)]
    let id = {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
        };
        let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::zeroed();
        // The open file owns this handle; the OS initializes info only on success.
        if unsafe { GetFileInformationByHandle(_file.as_raw_handle(), info.as_mut_ptr()) } == 0 {
            return None;
        }
        let info = unsafe { info.assume_init() };
        format!(
            "{}:{}:{}",
            info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
        )
    };
    #[cfg(not(any(unix, windows)))]
    let id = return None;
    Some(format!("{}:{}:{:?}", id, meta.len(), meta.modified().ok()?))
}
fn open_font(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Never block on a FIFO or follow a replacement final symlink.
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    options.open(path)
}
fn hash_path(path: &Path) -> String {
    // Only the opaque digest is exposed; avoids leaking paths in reports.
    format!("{:x}", Sha256::digest(path.as_os_str().as_encoded_bytes()))
}
fn read_handle(
    handle: &Handle,
    budget: &mut Budget<'_>,
) -> Result<(Vec<u8>, u32, String, &'static str), ()> {
    match handle {
        Handle::Path { path, font_index } => {
            if !path.is_absolute() {
                return Err(());
            }
            let real = path.canonicalize().map_err(|_| ())?;
            if !real.is_file() {
                return Err(());
            }
            let mut file = open_font(&real).map_err(|_| ())?;
            let before = file.metadata().map_err(|_| ())?;
            let signature = identity(&before, &file).ok_or(())?;
            let size = usize::try_from(before.len()).map_err(|_| ())?;
            budget.take(size)?;
            let mut bytes = Vec::with_capacity(size);
            let mut chunk = [0u8; 64 * 1024];
            loop {
                budget.check().map_err(|_| ())?;
                let n = file.read(&mut chunk).map_err(|_| ())?;
                if n == 0 {
                    break;
                }
                if bytes.len().saturating_add(n) > size {
                    return Err(());
                }
                bytes.extend_from_slice(&chunk[..n]);
            }
            let after = file.metadata().map_err(|_| ())?;
            if bytes.len() != size
                || identity(&after, &file).as_deref() != Some(&signature)
                || path.canonicalize().map_err(|_| ())? != real
            {
                return Err(());
            }
            let reopened = open_font(&real).map_err(|_| ())?;
            if identity(&reopened.metadata().map_err(|_| ())?, &reopened).as_deref()
                != Some(&signature)
            {
                return Err(());
            }
            let fingerprint = format!(
                "{:x}",
                Sha256::digest(format!(
                    "{}:{}:{}:{:x}",
                    hash_path(path),
                    hash_path(&real),
                    signature,
                    Sha256::digest(&bytes)
                ))
            );
            Ok((bytes, *font_index, fingerprint, "systemDiscoveredFile"))
        }
        Handle::Memory { bytes, font_index } => {
            budget.take(bytes.len())?;
            let fingerprint = format!("{:x}", Sha256::digest(bytes.as_slice()));
            Ok((
                bytes.as_ref().clone(),
                *font_index,
                fingerprint,
                "systemDiscoveredMemory",
            ))
        }
    }
}
fn scan_family(
    source: &SystemSource,
    query: &str,
    samples: &[u32],
    builtin: bool,
    budget: &mut Budget<'_>,
) -> Result<FamilyScan, String> {
    budget.check()?;
    let family = match source.select_family_by_name(query) {
        Ok(family) => family,
        Err(_) => return Ok(FamilyScan::default()),
    };
    budget.check()?;
    let mut scan = FamilyScan::default();
    if family.fonts().len() > MAX_HANDLES_PER_FAMILY {
        scan.limited = true;
        return Ok(scan);
    }
    let mut seen = BTreeSet::new();
    for handle in family.fonts() {
        budget.check()?;
        let Ok((bytes, index, fingerprint, evidence)) = read_handle(handle, budget) else {
            scan.failures += 1;
            continue;
        };
        let id = format!("{fingerprint}:{index}");
        if !seen.insert(id.clone()) {
            continue;
        }
        let Ok(face) = Face::parse(&bytes, index) else {
            scan.failures += 1;
            continue;
        };
        let face_names = names(&face);
        let full_name = preferred(&face_names, name_id::FULL_NAME).unwrap_or_default();
        let ps = preferred(&face_names, name_id::POST_SCRIPT_NAME);
        let pairs = family_style_pairs(&face_names);
        // Installed handles may expose a format/name we can't prove. Show unknown,
        // never guess a family or style from filename or synthesize fake names.
        if full_name.is_empty() || pairs.is_empty() {
            scan.failures += 1;
            continue;
        }
        scan.faces.push(MeasuredFace {
            id,
            content_sha256: format!("{:x}", Sha256::digest(&bytes)),
            index,
            family_style: pairs,
            names: face_names,
            full_name,
            ps,
            variable: face.is_variable(),
            weight: face.weight().to_number(),
            slanted: face.is_italic() || face.is_oblique(),
            coverage: coverage_for(&face, samples, builtin),
            mono: mono_for(&face),
            evidence,
        });
    }
    budget.check()?;
    scan.faces.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(scan)
}

const GENERICS: &[&str] = &["serif", "sans-serif", "monospace", "cursive", "fantasy"];
fn generic(query: &str) -> bool {
    GENERICS.iter().any(|name| eq_name(name, query))
}
fn generic_query(name: &str) -> Option<String> {
    let generic = GENERICS.iter().copied().find(|n| eq_name(n, name))?;
    // Fontconfig knows these literal aliases. On other platforms the native
    // source may return none, and no invented fallback is presented.
    Some(generic.to_owned())
}
fn preferred_query(name: &str, families: &BTreeSet<String>) -> Option<String> {
    if let Some(name) = generic_query(name) {
        return Some(name);
    }
    let mut matches = families.iter().filter(|family| eq_name(family, name));
    let first = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    // Only already enumerated family strings are passed to platform discovery.
    Some(first.clone())
}
fn role_rank(role: &FontRole, face: &MeasuredFace) -> (bool, u16) {
    let (slanted, weight): (bool, u16) = match role {
        FontRole::Normal => (false, 400),
        FontRole::Bold => (false, 700),
        FontRole::Italic => (true, 400),
        FontRole::BoldItalic => (true, 700),
    };
    (face.slanted != slanted, weight.abs_diff(face.weight))
}
fn allows_candidate(request: &FontRequest, family: &str, requests: &[FontRequest]) -> bool {
    !(request.role == FontRole::Normal
        && family != request.family
        && requests
            .iter()
            .any(|r| r.role != FontRole::Normal && r.family_origin == FamilyOrigin::Inherited))
}

fn candidates<'a>(
    scan: &'a FamilyScan,
    request: &FontRequest,
    families: &BTreeSet<String>,
    requests: &[FontRequest],
) -> Vec<(FaceIdentity, &'a MeasuredFace, bool)> {
    let mut result = Vec::new();
    for face in &scan.faces {
        let pairs = &face.family_style;
        // Exact named style has first priority under matching explicit family.
        let pair = pairs
            .iter()
            .find(|(f, s, _)| {
                eq_name(f, &request.family)
                    && request
                        .style
                        .as_ref()
                        .is_some_and(|style| eq_name(s, style))
            })
            .or_else(|| pairs.iter().find(|(f, _, _)| eq_name(f, &request.family)))
            .or_else(|| {
                pairs
                    .iter()
                    .find(|(f, _, _)| families.iter().any(|listed| eq_name(f, listed)))
            });
        let Some((family, style, _)) = pair else {
            continue;
        };
        let family_proven = face
            .names
            .iter()
            .any(|n| matches!(n.id, 1 | 16 | 21) && n.name == request.family);
        let exact = family_proven
            && request.style.as_ref().is_some_and(|s| s == style)
            && request.style_origin == StyleOrigin::Explicit
            && !face.variable;
        let installed = families
            .iter()
            .filter(|listed| eq_name(family, listed))
            .count()
            == 1;
        let same_values = request.family_origin == FamilyOrigin::Explicit
            && request.style_origin == StyleOrigin::Explicit
            && eq_name(&request.family, family)
            && request.style.as_ref().is_some_and(|s| eq_name(s, style));
        let id = format!(
            "{:x}",
            Sha256::digest(format!(
                "{:?}:{}:{}:{}",
                request.role, face.id, family, style
            ))
        );
        result.push((
            FaceIdentity {
                id,
                family: family.clone(),
                style: Some(style.clone()),
                postscript_name: face.ps.clone(),
                full_name: face.full_name.clone(),
                index: face.index,
                variable: Some(face.variable),
                adoptable: installed
                    && !same_values
                    && !face.variable
                    && allows_candidate(request, family, requests)
                    && scan.failures == 0
                    && !scan.limited,
                fingerprint: face.id.clone(),
                content_sha256: face.content_sha256.clone(),
                evidence: face.evidence,
            },
            face,
            exact,
        ));
    }
    // Config format accepts family/style names rather than unique index. Don't
    // offer a seemingly exact face that cannot actually be selected unambiguously.
    let mut counts = BTreeMap::<(String, Option<String>), usize>::new();
    for (identity, _, _) in &result {
        *counts
            .entry((
                identity.family.to_lowercase(),
                identity.style.as_ref().map(|s| s.to_lowercase()),
            ))
            .or_default() += 1
    }
    for (identity, _, _) in &mut result {
        if counts[&(
            identity.family.to_lowercase(),
            identity.style.as_ref().map(|s| s.to_lowercase()),
        )] > 1
        {
            identity.adoptable = false;
        }
    }
    result.sort_by(|a, b| {
        (
            !a.2,
            role_rank(&request.role, a.1),
            &a.0.family,
            &a.0.style,
            &a.0.id,
        )
            .cmp(&(
                !b.2,
                role_rank(&request.role, b.1),
                &b.0.family,
                &b.0.style,
                &b.0.id,
            ))
    });
    result
}
fn report(
    request: &FontRequest,
    scan: Option<&FamilyScan>,
    families: &BTreeSet<String>,
    requests: &[FontRequest],
    samples: &[u32],
    builtin: bool,
) -> FaceReport {
    let empty = FamilyScan::default();
    let scan = scan.unwrap_or(&empty);
    let options = candidates(scan, request, families, requests);
    let exact_count = options.iter().filter(|o| o.2).count();
    let named_count = options
        .iter()
        .filter(|option| {
            eq_name(&option.0.family, &request.family)
                && request.style.as_ref().is_some_and(|style| {
                    option
                        .0
                        .style
                        .as_ref()
                        .is_some_and(|name| eq_name(style, name))
                })
        })
        .count();
    let best = options.first();
    let (status, reason, select) = if scan.limited {
        ("unknown", "inventoryLimit", false)
    } else if options.is_empty() {
        if scan.failures > 0 {
            ("unknown", "fontReadFailed", false)
        } else if generic(&request.family) {
            ("unknown", "fontUnavailable", false)
        } else if !families.iter().any(|name| eq_name(name, &request.family)) {
            ("notInstalled", "familyUnavailable", false)
        } else {
            ("unknown", "fontUnavailable", false)
        }
    } else if exact_count > 1 || named_count > 1 {
        ("ambiguous", "duplicateFaces", false)
    } else if exact_count == 1 && scan.failures == 0 {
        ("exact", "uniqueNamedFace", true)
    } else if scan.failures > 0 {
        ("unknown", "fontReadFailed", false)
    } else if best.is_some_and(|o| o.1.variable) {
        ("candidate", "variableInstanceUnknown", true)
    } else if options.len() > 1
        && role_rank(&request.role, options[0].1) == role_rank(&request.role, options[1].1)
    {
        ("ambiguous", "duplicateFaces", false)
    } else if generic(&request.family) {
        ("candidate", "genericAlias", true)
    } else if best.is_some_and(|o| !eq_name(&o.0.family, &request.family)) {
        ("candidate", "localizedOrAlias", true)
    } else if request.style_origin == StyleOrigin::Automatic {
        ("candidate", "automaticStyle", true)
    } else {
        ("candidate", "styleUnavailable", true)
    };
    let selected = if select {
        best.map(|o| o.0.clone())
    } else {
        None
    };
    let (coverage, mono) = if select {
        best.map(|o| (o.1.coverage.clone(), o.1.mono.clone()))
            .unwrap_or_else(|| (unknown_coverage(samples, builtin), unknown_mono()))
    } else {
        (unknown_coverage(samples, builtin), unknown_mono())
    };
    let covered = coverage.iter().filter(|v| v.state == "present").count();
    let unknown = coverage.iter().filter(|v| v.state == "unknown").count();
    FaceReport {
        requested: request.clone(),
        status,
        reason,
        selected,
        candidates: options.into_iter().map(|v| v.0).collect(),
        checked: coverage.len() - unknown,
        covered,
        unknown,
        coverage,
        mono,
        fallback: "unknown",
    }
}

#[cfg(any(target_os = "linux", windows))]
fn hash_inventory(
    source: &SystemSource,
    budget: &Budget<'_>,
    digest: &mut Sha256,
) -> Result<&'static str, String> {
    budget.check()?;
    let handles = source
        .all_fonts()
        .map_err(|_| "System font inventory unavailable")?;
    budget.check()?;
    if handles.len() > MAX_INVENTORY_HANDLES {
        return Err("System font inventory exceeds scan limit".into());
    }
    let mut identities = BTreeSet::new();
    for handle in handles {
        budget.check()?;
        match handle {
            Handle::Path { path, font_index } => {
                let descriptor = (|| {
                    let canonical = path.canonicalize().ok()?;
                    let file = open_font(&canonical).ok()?;
                    let meta = file.metadata().ok()?;
                    identity(&meta, &file)
                        .map(|signature| format!("{}:{signature}", hash_path(&canonical)))
                })()
                .unwrap_or_else(|| "unknownIdentity".into());
                identities.insert(format!("{}:{}:{descriptor}", hash_path(&path), font_index));
            }
            // Current Fontconfig/DirectWrite backends return paths. A future
            // platform memory handle is represented by a bounded content stamp.
            Handle::Memory { bytes, font_index } => {
                let descriptor = if bytes.len() <= MAX_FONT_BYTES {
                    format!("{:x}", Sha256::digest(bytes.as_slice()))
                } else {
                    "unknownIdentity".into()
                };
                identities.insert(format!("{descriptor}:{font_index}"));
            }
        }
    }
    for identity in identities {
        digest.update((identity.len() as u64).to_le_bytes());
        digest.update(identity);
    }
    Ok("familyNamesAndSystemHandleMetadata")
}
#[cfg(not(any(target_os = "linux", windows)))]
fn hash_inventory(
    _source: &SystemSource,
    _budget: &Budget<'_>,
    _digest: &mut Sha256,
) -> Result<&'static str, String> {
    // CoreText's font-kit all_fonts implementation eagerly slurps each
    // installed file, including collections. Avoid that unbounded bulk read.
    // The selected families' immutable content/face identities are still hashed.
    Ok("familyNamesAndQueriedHandles")
}

pub(crate) fn inspect(
    requests: &[FontRequest],
    scalar: Option<u32>,
    builtin: bool,
    cancel: &AtomicBool,
) -> Result<Inspection, String> {
    if requests.len() != 4 {
        return Err("Invalid four-face source".into());
    }
    let samples = sample_set(custom_scalar(scalar)?);
    let mut budget = Budget {
        cancel,
        start: Instant::now(),
        bytes: 0,
    };
    budget.check()?;
    let source = SystemSource::new();
    let families = source
        .all_families()
        .map_err(|_| "System font inventory unavailable")?;
    budget.check()?;
    if families.len() > MAX_FAMILIES {
        return Err("System font inventory exceeds scan limit".into());
    }
    let families = families
        .into_iter()
        .filter(|name| safe_name(name))
        .collect::<BTreeSet<_>>();
    if families.is_empty() {
        return Err("System font inventory unavailable".into());
    }
    let mut scans = BTreeMap::<String, FamilyScan>::new();
    let mut faces = Vec::new();
    for request in requests {
        budget.check()?;
        let query = preferred_query(&request.family, &families);
        if let Some(query) = &query
            && !scans.contains_key(query)
        {
            scans.insert(
                query.clone(),
                scan_family(&source, query, &samples, builtin, &mut budget)?,
            );
        }
        let mut face_report = report(
            request,
            query.as_ref().and_then(|query| scans.get(query)),
            &families,
            requests,
            &samples,
            builtin,
        );
        if face_report.candidates.is_empty() {
            // An unavailable configured face remains unknown/uninstalled. Offer
            // a bounded concrete installed alternative, NEVER label its file
            // coverage as the missing face or a runtime fallback resolution.
            let choices = [
                "DejaVu Sans Mono",
                "Liberation Mono",
                "Menlo",
                "Monaco",
                "Consolas",
                "Courier New",
            ];
            let fallback_query = choices
                .iter()
                .find_map(|name| preferred_query(name, &families))
                .unwrap_or_else(|| "monospace".to_owned());
            if !scans.contains_key(&fallback_query) {
                scans.insert(
                    fallback_query.clone(),
                    scan_family(&source, &fallback_query, &samples, builtin, &mut budget)?,
                );
            }
            if let Some(alternative) = scans.get(&fallback_query) {
                face_report.candidates = candidates(alternative, request, &families, requests)
                    .into_iter()
                    .filter(|(candidate, _, _)| !eq_name(&candidate.family, &request.family))
                    .map(|v| v.0)
                    .collect();
            }
        }
        faces.push(face_report);
    }
    // Hash the sorted installed family set plus actual queried handles, including
    // failed/limited observations. No raw bytes, machine paths or custom text cached.
    let mut digest = Sha256::new();
    for family in &families {
        digest.update((family.len() as u64).to_le_bytes());
        digest.update(family);
    }
    let inventory_evidence = hash_inventory(&source, &budget, &mut digest)?;
    for (query, scan) in &scans {
        digest.update((query.len() as u64).to_le_bytes());
        digest.update(query);
        digest.update(scan.failures.to_le_bytes());
        digest.update([u8::from(scan.limited)]);
        for face in &scan.faces {
            digest.update((face.id.len() as u64).to_le_bytes());
            digest.update(&face.id);
        }
    }
    budget.check()?;
    Ok(Inspection {
        faces,
        fingerprint: format!("{:x}", digest.finalize()),
        inventory_evidence,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requests(family: &str, style: Option<&str>) -> Vec<FontRequest> {
        [
            FontRole::Normal,
            FontRole::Bold,
            FontRole::Italic,
            FontRole::BoldItalic,
        ]
        .into_iter()
        .map(|role| FontRequest {
            role,
            family: family.to_owned(),
            style: if role == FontRole::Normal {
                style.map(str::to_owned)
            } else {
                None
            },
            family_origin: FamilyOrigin::Explicit,
            style_origin: if role == FontRole::Normal && style.is_some() {
                StyleOrigin::Explicit
            } else {
                StyleOrigin::Automatic
            },
        })
        .collect()
    }
    #[test]
    fn rejects_unsafe_controls_surrogates_separators_noncharacters() {
        for value in [
            0, 0x1b, 0x7f, 0x80, 0x9f, 0x2028, 0x2029, 0x202e, 0x2065, 0x200d, 0xd800, 0xdfff,
            0xfdd0, 0x10ffff, 0x110000,
        ] {
            assert!(custom_scalar(Some(value)).is_err(), "{value:X}");
        }
        assert_eq!(custom_scalar(Some(0x1f600)).unwrap(), Some('😀'));
        assert_eq!(custom_scalar(Some(0xe0b0)).unwrap(), Some('\u{e0b0}'));
        for value in 0xe0b0..=0xe0b3 {
            assert_eq!(builtin_eligibility(value, true), "eligible");
            assert_eq!(builtin_eligibility(value, false), "disabled");
        }
        assert_eq!(builtin_eligibility(0xf013, true), "notApplicable");
        assert_eq!(builtin_eligibility(0x1fb82, true), "unknown");
    }
    #[test]
    fn pre_cancelled_worker_never_starts_system_query() {
        let cancelled = AtomicBool::new(true);
        assert!(
            inspect(
                &requests("DejaVu Sans Mono", Some("Book")),
                None,
                true,
                &cancelled
            )
            .is_err()
        );
    }
    #[test]
    fn actual_installed_mono_and_proportional_file_evidence() {
        let listed = match SystemSource::new().all_families() {
            Ok(f) => f,
            Err(_) => return,
        };
        let cancel = AtomicBool::new(false);
        // The CI fixture can install licensed DejaVu fonts. If that exact
        // family is absent, this is an environment-specific Not run branch.
        for (name, expected) in [
            ("DejaVu Sans Mono", "monospaced"),
            ("DejaVu Sans", "proportional"),
        ] {
            if !listed.iter().any(|n| n == name) {
                eprintln!("Native font fixture unavailable: {name}");
                continue;
            }
            let report = inspect(&requests(name, Some("Book")), Some(0x1f600), true, &cancel)
                .expect("installed DejaVu");
            assert_eq!(report.faces.len(), 4);
            let normal = &report.faces[0];
            assert_eq!(normal.status, "exact");
            assert_eq!(normal.mono.state, expected);
            assert_eq!(
                normal
                    .coverage
                    .iter()
                    .find(|item| item.scalar == 0x41)
                    .unwrap()
                    .state,
                "present"
            );
            assert_eq!(
                normal.covered
                    + normal.unknown
                    + normal
                        .coverage
                        .iter()
                        .filter(|item| item.state == "missing")
                        .count(),
                normal.coverage.len()
            );
            assert_eq!(normal.checked, normal.coverage.len() - normal.unknown);
            for code in 0xe0b0..=0xe0b3 {
                assert_eq!(
                    normal
                        .coverage
                        .iter()
                        .find(|item| item.scalar == code)
                        .unwrap()
                        .builtin_eligibility,
                    "eligible"
                );
            }
            println!(
                "real {name}: state={}, {} known points, {} present, actual ASCII advance {:?}",
                normal.mono.state, normal.checked, normal.covered, normal.mono.advances
            );
        }
    }
    #[test]
    fn missing_family_is_not_replaced_by_alternative_coverage() {
        let listed = match SystemSource::new().all_families() {
            Ok(f) => f,
            Err(_) => return,
        };
        if !listed.iter().any(|f| f == "DejaVu Sans Mono") {
            return;
        }
        let cancel = AtomicBool::new(false);
        let requested = requests(
            "__Font_Doctor_nonexistent_fixture_0b470f__",
            Some("Impossible"),
        );
        let r = inspect(&requested, None, true, &cancel).unwrap();
        for row in r.faces {
            assert_eq!(row.status, "notInstalled");
            assert!(row.selected.is_none());
            assert_eq!(row.checked, 0);
            assert!(row.coverage.iter().all(|v| v.state == "unknown"));
            assert!(
                row.candidates
                    .iter()
                    .any(|v| v.family == "DejaVu Sans Mono" && v.adoptable)
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn installed_collection_indexes_and_replaced_file_identity() {
        let cancel = AtomicBool::new(false);
        let source = SystemSource::new();
        let handles = match source.all_fonts() {
            Ok(v) => v,
            Err(_) => return,
        };
        let mut groups = BTreeMap::<std::path::PathBuf, BTreeSet<u32>>::new();
        for handle in &handles {
            if let Handle::Path { path, font_index } = handle
                && path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("ttc"))
            {
                groups.entry(path.clone()).or_default().insert(*font_index);
            }
        }
        let Some((path, indexes)) = groups.iter().find(|(path, indexes)| {
            indexes.len() > 1
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("NotoSansCJK"))
        }) else {
            eprintln!("Native TTC fixture unavailable");
            return;
        };
        let mut indexes = indexes.iter().copied();
        let first = indexes.next().unwrap();
        let second = indexes.next().unwrap();
        let mut budget = Budget {
            cancel: &cancel,
            start: Instant::now(),
            bytes: 0,
        };
        let (bytes, index, _, _) =
            read_handle(&Handle::from_path(path.clone(), first), &mut budget).unwrap();
        let one = Face::parse(&bytes, index).unwrap();
        let two = Face::parse(&bytes, second).unwrap();
        let one = preferred(&names(&one), name_id::POST_SCRIPT_NAME);
        let two = preferred(&names(&two), name_id::POST_SCRIPT_NAME);
        assert!(one.is_some() && two.is_some());
        assert_ne!(one, two);
        println!("actual system TTC index {first}={one:?}, {second}={two:?}");
        // Same bytes at same scratch path, replaced inode, must change stamp.
        // All content comes from genuine installed licensed Noto system handle.
        let directory = tempfile::tempdir().unwrap();
        let fixture = directory.path().join("fixture.ttc");
        let replacement = directory.path().join("replacement.ttc");
        std::fs::write(&fixture, &bytes).unwrap();
        std::fs::write(&replacement, &bytes).unwrap();
        let handle = Handle::from_path(fixture.clone(), first);
        let (_, _, before, _) = read_handle(&handle, &mut budget).unwrap();
        std::fs::rename(replacement, &fixture).unwrap();
        let (_, _, after, _) = read_handle(&handle, &mut budget).unwrap();
        assert_ne!(
            before, after,
            "replaced exact-byte file identity must expire"
        );
    }
}
