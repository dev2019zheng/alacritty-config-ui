//! Fixed, standalone preview child; no Tauri, shell, runtime dependencies,
//! stdin reader, command interpreter, subprocess, network, or OSC sequences.
//! Input is a session nonce, fixed scene, and at most one approved scalar.
mod scalar;
use std::{
    env, fs,
    io::{Read, Write},
    path::Path,
    thread,
    time::{Duration, Instant},
};

const TTL: Duration = Duration::from_secs(300);
const HEARTBEAT_LIMIT: Duration = Duration::from_secs(15);
const MAX_SAMPLE: usize = 16 * 1024;

fn nonce_ok(nonce: &str) -> bool {
    nonce.len() == 32
        && nonce
            .bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
}

#[cfg(unix)]
fn parent_pid() -> u32 {
    unsafe extern "C" {
        fn getppid() -> i32;
    }
    // SAFETY: getppid has no arguments and returns the caller's process parent.
    unsafe { getppid().max(0) as u32 }
}

#[cfg(windows)]
fn parent_pid() -> u32 {
    // Process ownership is checked by the parent's Windows Job Object.
    0
}

// Do not echo input or let tty control characters suspend this fixed
// helper. Use the native libc raw-mode API, not hardcoded termios offsets.
// The opaque aligned buffer is deliberately larger than target termios
// (Linux/macOS x86_64 and aarch64); only libc reads or writes its contents.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn silence_input() -> bool {
    #[repr(C, align(16))]
    struct Termios([u8; 256]);
    unsafe extern "C" {
        fn tcgetattr(fd: i32, data: *mut Termios) -> i32;
        fn tcsetattr(fd: i32, action: i32, data: *const Termios) -> i32;
        fn cfmakeraw(data: *mut Termios);
    }
    if !cfg!(any(target_arch = "x86_64", target_arch = "aarch64")) {
        return false;
    }
    let mut termios = Termios([0; 256]);
    // SAFETY: pointer is aligned and accommodates the target's libc termios.
    // tcgetattr initializes it, cfmakeraw changes only native tty fields,
    // tcsetattr updates the private stdin PTY. The caller prints fixed CRLF.
    unsafe {
        if tcgetattr(0, &mut termios) != 0 {
            return false;
        }
        cfmakeraw(&mut termios);
        tcsetattr(0, 0, &termios) == 0 // TCSANOW
    }
}

#[cfg(windows)]
fn silence_input() -> bool {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
    }
    // SAFETY: the handle belongs to our own stdin ConPTY; no global console.
    unsafe {
        let h = GetStdHandle((-10i32) as u32);
        let mut mode = 0;
        GetConsoleMode(h, &mut mode) != 0 && SetConsoleMode(h, mode & !(0x4 | 0x2 | 0x1)) != 0 // ECHO_INPUT | LINE_INPUT | PROCESSED_INPUT
    }
}

fn scene_sample(scene: &str, extra: Option<char>) -> Option<String> {
    let mut out = String::from(
        "\r\n  Alacritty Preview Lab · fixed local sample\r\n  No shell. Close to return.\r\n\r\n",
    );
    match scene {
        "colors" => {
            for (name, base, mode) in [("Normal", 40, 0), ("Bright", 100, 0), ("Dim", 40, 2)] {
                out.push_str(&format!("  {name:6} "));
                for i in 0..8 {
                    if mode == 2 {
                        out.push_str(&format!("\x1b[2;{}m {:02} \x1b[0m", 30 + i, i));
                    } else {
                        out.push_str(&format!("\x1b[{}m    \x1b[0m", base + i));
                    }
                }
                out.push_str("\r\n");
            }
            out.push_str(
                "  Indexed 16 / 255: \x1b[48;5;16m      \x1b[0m \x1b[48;5;255m      \x1b[0m\r\n",
            );
            out.push_str("  Inert example: https://example.invalid/npl-fixture\r\n");
        }
        "font" => {
            let text = "A0 i m W @  中文 😀  \u{E0B0}\u{E0B1}\u{E0B2}\u{E0B3}\u{F015}\u{F013}  ─│█";
            out.push_str(&format!("  Normal      {text}\r\n  \x1b[1mBold        {text}\x1b[0m\r\n  \x1b[3mItalic      {text}\x1b[0m\r\n  \x1b[1;3mBold italic {text}\x1b[0m\r\n"));
            out.push_str(
                "  Combining: e\u{301} | Emoji sequence: 👩\u{200D}💻 | VS: ✈\u{FE0F}\r\n",
            );
        }
        "grid" => {
            out.push_str("  0123456789012345678901234567890123456789\r\n  ┌──────────────────────────────────────┐\r\n");
            for i in 0..16 {
                out.push_str(&format!(
                    "  │{i:02} A0  Wmii  中文  😀  \u{E0B0}   ░▒▓█        │\r\n"
                ));
            }
            out.push_str("  └──────────────────────────────────────┘\r\n");
        }
        "cursor" => {
            out.push_str("  Cursor and Vi mode sample\r\n  Choose Vi mode using the native terminal's safe shortcut.\r\n  This text is inert and fixed.\r\n");
        }
        "search" => {
            out.push_str("  Fixed search sample (try 'preview' in native search)\r\n");
            for i in 0..40 {
                out.push_str(&format!("  {i:02}  preview | fixed-match | no command\r\n"));
            }
            out.push_str("  Inert example: https://example.invalid/npl-fixture\r\n");
        }
        _ => return None,
    }
    if let Some(ch) = extra {
        out.push_str(&format!("  U+{:04X} |{ch}|\r\n", u32::from(ch)));
    }
    out.push_str("\r\n  preview@local:~/sample  git: main  $ ");
    (out.len() <= MAX_SAMPLE).then_some(out)
}

fn heartbeat(nonce: &str) -> Option<String> {
    let path = Path::new("alive");
    let md = fs::symlink_metadata(path).ok()?;
    if !md.is_file() || md.file_type().is_symlink() || md.len() > 64 {
        return None;
    }
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(0x20000 | 0x800); // O_NOFOLLOW
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(0x100 | 0x4); // O_NOFOLLOW
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = opts.open(path).ok()?;
    let opened = file.metadata().ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if opened.dev() != md.dev() || opened.ino() != md.ino() || opened.nlink() != 1 {
            return None;
        }
    }
    if !opened.is_file() {
        return None;
    }
    let mut data = String::new();
    file.take(65).read_to_string(&mut data).ok()?;
    let (given, counter) = data.trim_end().split_once(' ')?;
    if given != nonce || counter.len() > 20 || counter.parse::<u64>().is_err() {
        return None;
    }
    Some(data)
}

fn run() -> Option<()> {
    let args: Vec<_> = env::args().skip(1).take(5).collect();
    let [flag, nonce, scene, scalar] = args.as_slice() else {
        return None;
    };
    if flag != "--preview-v1" || !nonce_ok(nonce) {
        return None;
    }
    let extra = if scalar == "-" {
        None
    } else {
        if scalar.len() > 6 || scalar.is_empty() || !scalar.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        Some(scalar::allowed_scalar(
            u32::from_str_radix(scalar, 16).ok()?,
        )?)
    };
    let cwd = env::current_dir().ok()?;
    if !cwd.file_name()?.to_str()?.starts_with("alacritty-preview-") {
        return None;
    }
    let mut last = heartbeat(nonce)?;
    let data = scene_sample(scene, extra)?;
    if !silence_input() {
        return None;
    }
    let parent = parent_pid();
    #[cfg(unix)]
    if parent <= 1 {
        return None;
    }
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(data.as_bytes()).ok()?;
    stdout.flush().ok()?;
    drop(stdout);
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut marker = options.open("ready").ok()?;
    writeln!(marker, "NPL1 {nonce} {} {parent}", std::process::id()).ok()?;
    marker.flush().ok()?;
    drop(marker);
    let start = Instant::now();
    let mut last_change = start;
    while start.elapsed() < TTL && last_change.elapsed() < HEARTBEAT_LIMIT {
        thread::sleep(Duration::from_millis(200));
        #[cfg(unix)]
        if parent_pid() != parent {
            break;
        }
        if let Some(next) = heartbeat(nonce) {
            if next != last {
                last = next;
                last_change = Instant::now();
            }
        } else if !Path::new("alive").exists() {
            break;
        }
    }
    Some(())
}

fn main() {
    if run().is_none() {
        std::process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scalar_and_scene_allowlist() {
        for bad in [
            0, 7, 27, 0x7f, 0x85, 0x200D, 0x202E, 0x2028, 0x2066, 0xD800, 0x110000,
        ] {
            assert!(scalar::allowed_scalar(bad).is_none());
        }
        assert_eq!(scalar::allowed_scalar(0x1f600), Some('😀'));
        for scene in ["colors", "font", "grid", "cursor", "search"] {
            let data = scene_sample(scene, Some('😀')).unwrap();
            assert!(data.len() <= MAX_SAMPLE);
            assert!(!data.contains("\x1b]")); // no OSC
        }
        assert!(scene_sample("arbitrary-command", None).is_none());
    }
}
