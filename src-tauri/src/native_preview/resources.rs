//! Private one-session resources; never recursively remove paths or follow
//! replaced links. The helper comes only from this app's compile-time bytes.
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

const HELPER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/preview-helper.bin"));
const MAX_EXECUTABLE: u64 = 256 * 1024 * 1024;

#[cfg(windows)]
pub const HELPER_NAME: &str = "sample.exe";
#[cfg(not(windows))]
pub const HELPER_NAME: &str = "sample";

pub const CONFIG_NAME: &str = "preview.toml";
pub const ALIVE_NAME: &str = "alive";
pub const READY_NAME: &str = "ready";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub file_id: String,
    pub links: u64,
}

#[cfg(unix)]
fn identity_meta(meta: &fs::Metadata) -> Identity {
    use std::os::unix::fs::MetadataExt;
    Identity {
        file_id: format!("{}:{}", meta.dev(), meta.ino()),
        links: meta.nlink(),
    }
}

#[cfg(unix)]
fn identity_handle(file: &File) -> Result<Identity> {
    Ok(identity_meta(&file.metadata()?))
}

#[cfg(windows)]
fn identity_handle(file: &File) -> Result<Identity> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::zeroed();
    // SAFETY: handle is owned by File and initialized output on success.
    ensure!(
        unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } != 0,
        "Cannot identify preview file."
    );
    let info = unsafe { info.assume_init() };
    Ok(Identity {
        file_id: format!(
            "{}:{}:{}",
            info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
        ),
        links: u64::from(info.nNumberOfLinks),
    })
}

#[cfg(unix)]
pub fn identity(path: &Path) -> Result<Identity> {
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        !meta.file_type().is_symlink(),
        "Preview path was replaced by a link."
    );
    Ok(identity_meta(&meta))
}

#[cfg(windows)]
pub fn identity(path: &Path) -> Result<Identity> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        meta.file_attributes() & 0x400 == 0,
        "Preview path is a reparse point."
    );
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(0x02000000 | 0x00200000)
        .open(path)?;
    identity_handle(&f)
}

fn open_nofollow(path: &Path) -> Result<File> {
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.custom_flags(0x00200000);
    }
    let f = opts.open(path)?;
    ensure!(
        f.metadata()?.is_file(),
        "Preview resource is not a regular file."
    );
    ensure!(
        identity(path)? == identity_handle(&f)?,
        "Preview resource changed identity."
    );
    Ok(f)
}

pub fn bounded_read(path: &Path, max: u64) -> Result<Vec<u8>> {
    let f = open_nofollow(path)?;
    ensure!(
        f.metadata()?.len() <= max,
        "Preview resource exceeds limit."
    );
    let mut bytes = Vec::new();
    f.take(max + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= max, "Preview resource exceeds limit.");
    Ok(bytes)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutableIdentity {
    pub identity: Identity,
    pub sha256: String,
    pub size: u64,
    pub modified: std::time::SystemTime,
}
pub fn executable_identity(path: &Path) -> Result<ExecutableIdentity> {
    ensure!(
        path.is_absolute() && fs::canonicalize(path)? == path,
        "Binary path is not stable/canonical."
    );
    let mut file = open_nofollow(path)?;
    let before = file.metadata()?;
    ensure!(
        before.len() > 4 && before.len() <= MAX_EXECUTABLE,
        "Executable exceeds supported size."
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            before.permissions().mode() & 0o111 != 0,
            "Binary is not executable."
        );
    }
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)?;
    // A script is not an acceptable selected Alacritty executable. This is
    // a format guard, not code signing or malware verification.
    #[cfg(target_os = "linux")]
    ensure!(
        magic == [0x7f, b'E', b'L', b'F'],
        "Selected program is not a native ELF executable."
    );
    #[cfg(target_os = "macos")]
    ensure!(
        matches!(
            magic,
            [0xfe, 0xed, 0xfa, 0xce]
                | [0xfe, 0xed, 0xfa, 0xcf]
                | [0xce, 0xfa, 0xed, 0xfe]
                | [0xcf, 0xfa, 0xed, 0xfe]
                | [0xca, 0xfe, 0xba, 0xbe]
                | [0xca, 0xfe, 0xba, 0xbf]
        ),
        "Selected program is not native Mach-O."
    );
    #[cfg(windows)]
    ensure!(
        magic.starts_with(b"MZ"),
        "Selected program is not native PE."
    );
    file.seek(SeekFrom::Start(0))?;
    let mut h = Sha256::new();
    let count = std::io::copy(&mut (&mut file).take(MAX_EXECUTABLE + 1), &mut h)?;
    let after = file.metadata()?;
    let id = identity_handle(&file)?;
    ensure!(
        count == before.len()
            && count == after.len()
            && before.modified()? == after.modified()?
            && id == identity(path)?,
        "Executable changed during verification."
    );
    Ok(ExecutableIdentity {
        identity: id,
        sha256: format!("{:x}", h.finalize()),
        size: count,
        modified: after.modified()?,
    })
}

#[cfg(unix)]
fn private_directory() -> Result<PathBuf> {
    let parent = fs::canonicalize(std::env::temp_dir())?;
    let dir = tempfile::Builder::new()
        .prefix("alacritty-preview-")
        .tempdir_in(parent)?;
    let path = fs::canonicalize(dir.path())?;
    ensure!(
        path == dir.path(),
        "Preview temporary directory parent must be canonical."
    );
    // Keep it: automatic recursive TempDir cleanup is inappropriate if the
    // path identity later changes. Our owned-entry cleanup is explicit.
    Ok(dir.keep())
}

#[cfg(windows)]
fn private_directory() -> Result<PathBuf> {
    use std::{ffi::c_void, os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, LocalFree},
        Security::Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            SDDL_REVISION_1,
        },
        Security::{GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser},
        Storage::FileSystem::CreateDirectoryW,
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    // Create the directory with a protected DACL for this process's user
    // and SYSTEM. Do not rely on arbitrary inherited TMP permissions.
    let mut token: HANDLE = ptr::null_mut();
    ensure!(
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } != 0,
        "Cannot read preview user identity."
    );
    let sid_result = (|| -> Result<String> {
        let mut required = 0u32;
        unsafe { GetTokenInformation(token, TokenUser, ptr::null_mut(), 0, &mut required) };
        ensure!(
            required > 0 && required < 65_536,
            "Cannot read preview user SID."
        );
        let mut buffer = vec![0usize; (required as usize).div_ceil(std::mem::size_of::<usize>())];
        ensure!(
            unsafe {
                GetTokenInformation(
                    token,
                    TokenUser,
                    buffer.as_mut_ptr().cast(),
                    required,
                    &mut required,
                )
            } != 0,
            "Cannot read preview user SID."
        );
        let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
        let mut sid = ptr::null_mut();
        ensure!(
            unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid) } != 0,
            "Cannot encode preview user SID."
        );
        let result = (|| -> Result<String> {
            let n = (0..184)
                .find(|x| unsafe { *sid.add(*x) } == 0)
                .context("Invalid preview user SID.")?;
            String::from_utf16(unsafe { std::slice::from_raw_parts(sid, n) })
                .context("Invalid preview user SID.")
        })();
        unsafe {
            LocalFree(sid.cast::<c_void>());
        };
        result
    })();
    unsafe { CloseHandle(token) };
    let sid = sid_result?;
    let sddl: Vec<u16> = format!("O:{sid}D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)")
        .encode_utf16()
        .chain([0])
        .collect();
    let mut descriptor = ptr::null_mut();
    ensure!(
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                ptr::null_mut(),
            )
        } != 0,
        "Cannot construct private preview ACL."
    );
    let result = (|| -> Result<PathBuf> {
        let path = fs::canonicalize(std::env::temp_dir())?.join(format!(
            "alacritty-preview-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let attrs = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        ensure!(
            unsafe { CreateDirectoryW(wide.as_ptr(), &attrs) } != 0,
            "Cannot create private preview directory."
        );
        Ok(path)
    })();
    unsafe {
        LocalFree(descriptor);
    };
    result
}

fn check_private(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        meta.is_dir() && !meta.file_type().is_symlink() && fs::canonicalize(path)? == path,
        "Preview directory changed."
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        ensure!(
            meta.uid() == unsafe { libc::geteuid() } && meta.permissions().mode() & 0o777 == 0o700,
            "Preview directory is not private."
        );
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            meta.file_attributes() & 0x400 == 0,
            "Preview directory became a reparse point."
        );
        // Initial directory ACL set atomically above; subsequent identity
        // checks detect path replacement. Same-user privilege remains outside
        // this non-sandbox threat model.
    }
    Ok(())
}

fn make_file(path: &Path, bytes: &[u8], executable: bool) -> Result<File> {
    let mut opts = OpenOptions::new();
    opts.create_new(true).write(true).read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(if executable { 0o700 } else { 0o600 })
            .custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    let _ = executable;
    let mut f = opts.open(path)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    ensure!(
        identity_handle(&f)?.links == 1,
        "Preview resource is unexpectedly aliased."
    );
    Ok(f)
}

pub struct SecureDir {
    pub path: PathBuf,
    id: Identity,
    entries: BTreeMap<String, Identity>,
    nonce: String,
    alive: Option<File>,
    sequence: u64,
}
impl SecureDir {
    pub fn new(nonce: String) -> Result<Self> {
        let path = private_directory()?;
        check_private(&path)?;
        let id = identity(&path)?;
        Ok(Self {
            path,
            id,
            entries: BTreeMap::new(),
            nonce,
            alive: None,
            sequence: 0,
        })
    }
    pub fn verify(&self) -> Result<()> {
        check_private(&self.path)?;
        ensure!(
            identity(&self.path)?.file_id == self.id.file_id,
            "Preview directory identity changed."
        );
        Ok(())
    }
    fn create(&mut self, name: &str, bytes: &[u8], executable: bool) -> Result<File> {
        self.verify()?;
        ensure!(
            matches!(name, HELPER_NAME | CONFIG_NAME | ALIVE_NAME),
            "Unexpected preview resource."
        );
        let f = make_file(&self.path.join(name), bytes, executable)?;
        self.entries.insert(name.into(), identity_handle(&f)?);
        Ok(f)
    }
    pub fn prepare_helper(&mut self) -> Result<PathBuf> {
        self.create(HELPER_NAME, HELPER, true)?;
        let path = self.path.join(HELPER_NAME);
        let read = bounded_read(&path, HELPER.len() as u64)?;
        ensure!(read == HELPER, "Bundled preview helper integrity mismatch.");
        Ok(path)
    }
    pub fn write_config(&mut self, text: &str) -> Result<PathBuf> {
        self.create(CONFIG_NAME, text.as_bytes(), false)?;
        let path = self.path.join(CONFIG_NAME);
        ensure!(
            bounded_read(&path, 64 * 1024)? == text.as_bytes(),
            "Preview configuration changed."
        );
        Ok(path)
    }
    pub fn heartbeat_start(&mut self) -> Result<()> {
        let data = format!("{} {:020}\n", self.nonce, self.sequence);
        self.alive = Some(self.create(ALIVE_NAME, data.as_bytes(), false)?);
        Ok(())
    }
    pub fn verify_inputs(&self, config: &str) -> Result<()> {
        self.verify()?;
        for name in [HELPER_NAME, CONFIG_NAME, ALIVE_NAME] {
            ensure!(
                self.entries.get(name) == Some(&identity(&self.path.join(name))?),
                "Preview input was replaced."
            );
        }
        ensure!(
            bounded_read(&self.path.join(HELPER_NAME), HELPER.len() as u64)? == HELPER
                && bounded_read(&self.path.join(CONFIG_NAME), 64 * 1024)? == config.as_bytes(),
            "Preview inputs changed."
        );
        Ok(())
    }
    pub fn heartbeat(&mut self) -> Result<()> {
        self.verify()?;
        let name = self.path.join(ALIVE_NAME);
        ensure!(
            self.entries.get(ALIVE_NAME) == Some(&identity(&name)?),
            "Preview heartbeat replaced."
        );
        self.sequence += 1;
        let file = self
            .alive
            .as_mut()
            .context("Preview heartbeat is closed.")?;
        file.seek(SeekFrom::Start(0))?;
        file.write_all(format!("{} {:020}\n", self.nonce, self.sequence).as_bytes())?;
        file.flush()?;
        Ok(())
    }
    pub fn marker(&mut self) -> Result<Option<(u32, u32)>> {
        self.verify()?;
        let path = self.path.join(READY_NAME);
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
            Ok(m) => ensure!(
                m.is_file() && !m.file_type().is_symlink(),
                "Preview helper marker replaced."
            ),
        }
        let bytes = bounded_read(&path, 128)?;
        let data = std::str::from_utf8(&bytes)?;
        let pieces: Vec<_> = data.split_whitespace().collect();
        // File may be between create and its one small write.
        if pieces.len() != 4 || !data.ends_with('\n') {
            return Ok(None);
        }
        ensure!(
            pieces[0] == "NPL1" && pieces[1] == self.nonce,
            "Preview helper nonce mismatch."
        );
        let child: u32 = pieces[2].parse()?;
        let parent: u32 = pieces[3].parse()?;
        ensure!(child > 1, "Invalid preview helper process.");
        let id = identity(&path)?;
        ensure!(id.links == 1, "Preview helper marker is aliased.");
        self.entries.insert(READY_NAME.into(), id);
        Ok(Some((child, parent)))
    }
    // Stop the helper by revoking the single private heartbeat, independently
    // of the terminal parent. The helper also stops on its own bounded TTL.
    pub fn stop_heartbeat(&mut self) -> Result<()> {
        self.alive.take();
        if self.entries.contains_key(ALIVE_NAME) {
            self.remove_owned(ALIVE_NAME)?;
        }
        Ok(())
    }
    fn remove_owned(&mut self, name: &str) -> Result<()> {
        self.verify()?;
        let path = self.path.join(name);
        let expected = self.entries.get(name).context("Unknown preview file.")?;
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.entries.remove(name);
                return Ok(());
            }
            Err(e) => return Err(e.into()),
            Ok(m) => ensure!(
                m.is_file() && !m.file_type().is_symlink(),
                "Preview resource replaced."
            ),
        }
        ensure!(
            &identity(&path)? == expected,
            "Preview file identity changed; not removed."
        );
        fs::remove_file(path)?;
        self.entries.remove(name);
        Ok(())
    }
    pub fn observe_log_identity(&mut self, pid: u32) -> Result<()> {
        self.verify()?;
        let name = format!("Alacritty-{pid}.log");
        let path = self.path.join(&name);
        match fs::symlink_metadata(&path) {
            Ok(m) => {
                ensure!(
                    m.is_file() && !m.file_type().is_symlink(),
                    "Preview diagnostic log replaced."
                );
                let id = identity(&path)?;
                ensure!(id.links == 1, "Preview diagnostic log is aliased.");
                if let Some(old) = self.entries.get(&name) {
                    ensure!(*old == id, "Preview diagnostic log changed identity.");
                } else {
                    self.entries.insert(name, id);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        Ok(())
    }
    pub fn cleanup(&mut self) -> Result<()> {
        self.stop_heartbeat()?;
        self.verify()?;
        let names: Vec<_> = self.entries.keys().cloned().collect();
        for name in names {
            self.remove_owned(&name)?;
        }
        // Remove only an empty, still-owned directory. Unknown files,
        // reparse points, or externally replaced entries remain untouched.
        self.verify()?;
        fs::remove_dir(&self.path)
            .context("Preview directory not empty or in use; safe cleanup pending.")?;
        Ok(())
    }
}
impl Drop for SecureDir {
    fn drop(&mut self) {
        // Explicit lifecycle reports cleanup errors. Drop is best effort,
        // still gated by identities and does not recurse.
        let _ = self.cleanup();
    }
}
