//! Process ownership and bounded diagnostic classification. Never handle a
//! user's preexisting PID/socket. No terminal data is read or retained.
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use super::{
    config::{
        Platform, Projection, Scenario, Scene, cli_args, command_program, config_text, helper_args,
    },
    resources::{self, ExecutableIdentity, HELPER_NAME, SecureDir},
};

const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const START_TIMEOUT: Duration = Duration::from_secs(15);
pub const SESSION_TTL: Duration = Duration::from_secs(300);
const MAX_DIAGNOSTIC: usize = 128 * 1024;

pub fn platform() -> Result<Platform> {
    #[cfg(target_os = "macos")]
    {
        Ok(Platform::MacOS)
    }
    #[cfg(windows)]
    {
        Ok(Platform::Windows)
    }
    #[cfg(target_os = "linux")]
    {
        // Do not accept a bare inherited WAYLAND_SOCKET descriptor from an
        // unrelated process. A named socket plus its runtime directory is
        // required; X11 may use authentication from XAUTHORITY.
        if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|x| !x.is_empty())
            && std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|x| Path::new(&x).is_absolute())
        {
            return Ok(Platform::LinuxWayland);
        }
        ensure!(
            std::env::var_os("DISPLAY").is_some_and(|x| !x.is_empty()),
            "No usable native Alacritty display."
        );
        Ok(Platform::LinuxX11)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        anyhow::bail!("Native preview is unavailable on this platform.")
    }
}
fn allow_env(name: &str) -> bool {
    matches!(
        name,
        "HOME"
            | "USER"
            | "LOGNAME"
            | "LANG"
            | "LANGUAGE"
            | "LC_ALL"
            | "LC_CTYPE"
            | "LC_MESSAGES"
            | "LC_COLLATE"
            | "LC_NUMERIC"
            | "LC_TIME"
            | "LC_MONETARY"
            | "DISPLAY"
            | "XAUTHORITY"
            | "WAYLAND_DISPLAY"
            | "XDG_RUNTIME_DIR"
            | "XDG_CONFIG_HOME"
            | "XDG_CONFIG_DIRS"
            | "XDG_DATA_HOME"
            | "XDG_DATA_DIRS"
            | "XDG_CACHE_HOME"
            | "LIBGL_ALWAYS_SOFTWARE"
    )
}
fn environment(platform: Platform, scratch: Option<&Path>) -> BTreeMap<OsString, OsString> {
    let mut env = BTreeMap::new();
    for (k, v) in std::env::vars_os() {
        let Some(key) = k.to_str() else { continue };
        let permitted = allow_env(key);
        #[cfg(windows)]
        let permitted = permitted
            || [
                "SystemRoot",
                "WINDIR",
                "USERPROFILE",
                "LOCALAPPDATA",
                "APPDATA",
                "ProgramFiles",
                "ProgramFiles(x86)",
                "SystemDrive",
                "USERNAME",
            ]
            .iter()
            .any(|x| x.eq_ignore_ascii_case(key));
        if permitted {
            env.insert(k, v);
        }
    }
    // Native launch uses fixed absolute binaries only. Keep PATH empty on
    // Unix, with no current-directory/relative fallback, and set only known
    // system directories on Windows for ConPTY's platform dependency lookup.
    // Dynamic-loader injection variables are never inherited.
    if platform == Platform::Windows {
        if let Some(root) = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            && let Ok(paths) = std::env::join_paths([root.join("System32"), root])
        {
            env.insert("PATH".into(), paths);
        }
    } else {
        env.insert(
            "PATH".into(),
            scratch
                .map(|p| p.as_os_str().to_owned())
                .unwrap_or_else(|| "/nonexistent/alacritty-preview".into()),
        );
    }
    if platform == Platform::LinuxWayland {
        env.remove(OsStr::new("DISPLAY"));
        env.remove(OsStr::new("XAUTHORITY"));
    } else if platform == Platform::LinuxX11 {
        env.remove(OsStr::new("WAYLAND_DISPLAY"));
    }
    if let Some(path) = scratch {
        for key in ["TMPDIR", "TMP", "TEMP"] {
            env.insert(key.into(), path.as_os_str().to_owned());
        }
    }
    env
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runtime {
    pub path: PathBuf,
    pub binary: ExecutableIdentity,
    pub version: String,
    pub platform: Platform,
}

fn exact_name(path: &Path) -> bool {
    path.file_name().and_then(OsStr::to_str).is_some_and(|s| {
        if cfg!(windows) {
            s.eq_ignore_ascii_case("alacritty.exe")
        } else {
            s == "alacritty"
        }
    })
}

fn read_probe(mut r: impl Read) -> Result<String> {
    let mut bytes = Vec::new();
    r.by_ref().take(8193).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 8192,
        "Alacritty version output exceeded its limit."
    );
    String::from_utf8(bytes).context("Alacritty version output was not UTF-8.")
}

fn probe_output(path: &Path, platform: Platform, argument: &str) -> Result<String> {
    let mut cmd = Command::new(path);
    cmd.arg(argument)
        .env_clear()
        .envs(environment(platform, None))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut process = OwnedProcess::spawn(&mut cmd)?;
    let out = process
        .child
        .stdout
        .take()
        .context("Diagnostic output unavailable.")?;
    let err = process
        .child
        .stderr
        .take()
        .context("Diagnostic output unavailable.")?;
    let (tx, rx) = mpsc::channel();
    let tx2 = tx.clone();
    thread::spawn(move || {
        let _ = tx.send((true, read_probe(out)));
    });
    thread::spawn(move || {
        let _ = tx2.send((false, read_probe(err)));
    });
    let deadline = Instant::now() + PROBE_TIMEOUT;
    loop {
        if let Some(status) = process.try_wait()? {
            ensure!(status.success(), "Alacritty capability probe failed.");
            break;
        }
        ensure!(
            Instant::now() < deadline,
            "Alacritty capability probe timed out."
        );
        thread::sleep(Duration::from_millis(10));
    }
    let mut stdout = None;
    for _ in 0..2 {
        let (is_stdout, value) = rx
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .context("Alacritty capability output timed out.")?;
        let val = value?;
        if is_stdout {
            stdout = Some(val);
        } else {
            ensure!(
                val.trim().is_empty(),
                "Unexpected Alacritty probe diagnostics."
            );
        }
    }
    stdout.context("Alacritty returned no capability output.")
}

pub fn probe(explicit: Option<&str>) -> Result<Runtime> {
    let platform = platform()?;
    let path =
        crate::commands::runtime::resolve_executable(explicit).map_err(anyhow::Error::msg)?;
    ensure!(
        exact_name(&path),
        "Selected native executable must be named Alacritty."
    );
    let binary = resources::executable_identity(&path)?;
    let version_output = probe_output(&path, platform, "--version")?;
    let mut parts = version_output.split_whitespace();
    ensure!(
        parts.next() == Some("alacritty"),
        "Unrecognized Alacritty version output."
    );
    let found = parts.next().context("Unknown Alacritty version.")?;
    ensure!(
        matches!(found, "0.15.1" | "0.16.1" | "0.17.0"),
        "This native Alacritty version is not in the audited preview set (0.15.1, 0.16.1, 0.17.0)."
    );
    ensure!(
        binary == resources::executable_identity(&path)?,
        "Selected Alacritty changed during probe."
    );
    let help = probe_output(&path, platform, "--help")?;
    ensure!(
        [
            "--config-file",
            "--working-directory",
            "--title",
            "--option",
            "--command"
        ]
        .iter()
        .all(|option| help.contains(option)),
        "Alacritty CLI capability mismatch; native preview unavailable."
    );
    ensure!(
        binary == resources::executable_identity(&path)?,
        "Selected Alacritty changed during probe."
    );
    Ok(Runtime {
        path,
        binary,
        version: found.to_owned(),
        platform,
    })
}

#[derive(Default)]
struct Diagnostic {
    bytes: AtomicUsize,
    bad: AtomicBool,
    overflow: AtomicBool,
    open: AtomicUsize,
}
impl Diagnostic {
    fn start(self: &Arc<Self>, mut read: impl Read + Send + 'static) {
        self.open.fetch_add(1, Ordering::Relaxed);
        let me = self.clone();
        thread::spawn(move || {
            // Scan a small bounded window for known loader/override errors.
            // Never store or expose complete logs or native stdout content.
            let mut tail = Vec::new();
            let mut buffer = [0u8; 4096];
            loop {
                match read.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(n) => {
                        let total = me.bytes.fetch_add(n, Ordering::Relaxed) + n;
                        if total > MAX_DIAGNOSTIC {
                            me.overflow.store(true, Ordering::Relaxed);
                            break;
                        }
                        tail.extend_from_slice(&buffer[..n]);
                        let raw = String::from_utf8_lossy(&tail);
                        if raw.contains("Unable to load config")
                            || raw.contains("Unable to override option")
                            || raw.contains("Ignoring invalid CLI option")
                            || raw.contains("Config error:")
                            || raw.contains("Unused config key")
                            || raw.contains("[ERROR]")
                        {
                            me.bad.store(true, Ordering::Relaxed);
                        }
                        let keep = tail.len().min(256);
                        tail.drain(..tail.len() - keep);
                    }
                    Err(_) => {
                        me.bad.store(true, Ordering::Relaxed);
                        break;
                    }
                }
            }
            me.open.fetch_sub(1, Ordering::Relaxed);
        });
    }
    fn check(&self) -> Result<()> {
        ensure!(
            !self.overflow.load(Ordering::Relaxed),
            "Native preview diagnostics exceeded the safety limit."
        );
        ensure!(
            !self.bad.load(Ordering::Relaxed),
            "Native Alacritty rejected preview configuration or failed to start."
        );
        Ok(())
    }
}

/// An unreaped child handle plus, on Windows, its kill-on-close Job. Unix
/// process-group signals are issued only while our exact leader is alive.
pub struct OwnedProcess {
    child: Child,
    exited: Option<ExitStatus>,
    #[cfg(windows)]
    job: win::Job,
}
impl OwnedProcess {
    fn spawn(cmd: &mut Command) -> Result<Self> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
            let child = cmd
                .spawn()
                .context("Cannot start owned native preview process.")?;
            Ok(Self {
                child,
                exited: None,
            })
        }
        #[cfg(windows)]
        {
            let (child, job) = win::spawn_in_job(cmd)?;
            Ok(Self {
                child,
                exited: None,
                job,
            })
        }
    }
    fn pid(&self) -> u32 {
        self.child.id()
    }
    fn try_wait(&mut self) -> Result<Option<ExitStatus>> {
        if self.exited.is_none() {
            self.exited = self.child.try_wait()?;
        }
        Ok(self.exited)
    }
    fn stop(&mut self) -> Result<()> {
        if self.try_wait()?.is_some() {
            #[cfg(windows)]
            self.job.terminate()?;
            return Ok(());
        }
        #[cfg(windows)]
        self.job.terminate()?;
        #[cfg(unix)]
        {
            let pid = self.pid() as i32;
            // SAFETY: child hasn't been reaped, getpgid verifies the group
            // leader created by CommandExt::process_group. No global lookup.
            unsafe {
                if libc::getpgid(pid) == pid {
                    let _ = libc::kill(-pid, libc::SIGTERM);
                }
            }
        }
        let deadline = Instant::now() + Duration::from_millis(500);
        while self.try_wait()?.is_none() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        if self.try_wait()?.is_none() {
            self.child.kill()?;
            let deadline = Instant::now() + Duration::from_secs(2);
            while self.try_wait()?.is_none() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(10));
            }
        }
        ensure!(
            self.exited.is_some(),
            "Owned native preview did not exit within timeout."
        );
        Ok(())
    }
}
impl Drop for OwnedProcess {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::{
        os::windows::{io::AsRawHandle, process::CommandExt},
        ptr,
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First,
                Thread32Next,
            },
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob,
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicAccountingInformation,
                JobObjectExtendedLimitInformation, QueryInformationJobObject,
                SetInformationJobObject, TerminateJobObject,
            },
            Threading::{
                CREATE_NO_WINDOW, CREATE_SUSPENDED, GetProcessIdOfThread, OpenProcess, OpenThread,
                PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, ResumeThread,
                THREAD_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME,
            },
        },
    };
    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    // Windows kernel handles are stable references and CloseHandle works on
    // any thread. They are only operated under the manager mutex.
    unsafe impl Send for Handle {}
    pub struct Job(Handle);
    impl Job {
        fn new() -> Result<Self> {
            let h = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
            ensure!(!h.is_null(), "Cannot create owned preview Job.");
            let job = Self(Handle(h));
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            ensure!(
                unsafe {
                    SetInformationJobObject(
                        h,
                        JobObjectExtendedLimitInformation,
                        (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                        std::mem::size_of_val(&info) as u32,
                    )
                } != 0,
                "Cannot constrain preview Job."
            );
            Ok(job)
        }
        pub fn terminate(&self) -> Result<()> {
            ensure!(
                unsafe { TerminateJobObject(self.0.0, 1) } != 0,
                "Could not terminate the owned preview Job."
            );
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                let mut info =
                    std::mem::MaybeUninit::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>::zeroed();
                ensure!(
                    unsafe {
                        QueryInformationJobObject(
                            self.0.0,
                            JobObjectBasicAccountingInformation,
                            info.as_mut_ptr().cast(),
                            std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                            ptr::null_mut(),
                        )
                    } != 0,
                    "Cannot confirm preview Job cleanup."
                );
                if unsafe { info.assume_init() }.ActiveProcesses == 0 {
                    return Ok(());
                }
                ensure!(
                    Instant::now() < deadline,
                    "Owned preview Job descendants still exiting."
                );
                thread::sleep(Duration::from_millis(20));
            }
        }
        pub fn verify_helper(&self, pid: u32, path: &Path) -> Result<()> {
            let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            ensure!(!h.is_null(), "Cannot identify helper process.");
            let h = Handle(h);
            let mut member = 0;
            ensure!(
                unsafe { IsProcessInJob(h.0, self.0.0, &mut member) } != 0 && member != 0,
                "Helper is outside preview Job."
            );
            let mut buf = vec![0u16; 32768];
            let mut len = buf.len() as u32;
            ensure!(
                unsafe { QueryFullProcessImageNameW(h.0, 0, buf.as_mut_ptr(), &mut len) } != 0,
                "Cannot identify helper executable."
            );
            let actual = PathBuf::from(String::from_utf16(&buf[..len as usize])?);
            ensure!(
                resources::identity(&fs::canonicalize(actual)?)? == resources::identity(path)?,
                "Helper executable identity mismatch."
            );
            Ok(())
        }
    }
    pub fn spawn_in_job(cmd: &mut Command) -> Result<(Child, Job)> {
        let job = Job::new()?;
        // Suspend before any user-mode Alacritty code executes. Rust's Child
        // handle is retained; enumerate only the suspended process's single
        // initial thread, verify exact owner, and resume only after Job assignment.
        cmd.creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW);
        let mut child = cmd
            .spawn()
            .context("Cannot create suspended native preview.")?;
        let result = (|| -> Result<()> {
            ensure!(
                unsafe { AssignProcessToJobObject(job.0.0, child.as_raw_handle()) } != 0,
                "Cannot assign native preview to its private Job."
            );
            let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
            ensure!(
                snapshot != INVALID_HANDLE_VALUE,
                "Cannot inspect initial preview thread."
            );
            let snapshot = Handle(snapshot);
            let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
            entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
            let mut thread_id = None;
            let mut ok = unsafe { Thread32First(snapshot.0, &mut entry) };
            while ok != 0 {
                if entry.th32OwnerProcessID == child.id() {
                    ensure!(
                        thread_id.is_none(),
                        "Suspended preview has unexpected additional threads."
                    );
                    thread_id = Some(entry.th32ThreadID);
                }
                ok = unsafe { Thread32Next(snapshot.0, &mut entry) };
            }
            let id = thread_id.context("Cannot find suspended preview thread.")?;
            let thread = unsafe {
                OpenThread(
                    THREAD_SUSPEND_RESUME | THREAD_QUERY_LIMITED_INFORMATION,
                    0,
                    id,
                )
            };
            ensure!(!thread.is_null(), "Cannot open suspended preview thread.");
            let thread = Handle(thread);
            ensure!(
                unsafe { GetProcessIdOfThread(thread.0) } == child.id(),
                "Initial preview thread identity changed."
            );
            ensure!(
                unsafe { ResumeThread(thread.0) } == 1,
                "Unexpected preview thread suspension count."
            );
            Ok(())
        })();
        if let Err(error) = result {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        Ok((child, job))
    }
}

#[cfg(target_os = "linux")]
struct HelperHandle(std::os::fd::OwnedFd);
#[cfg(target_os = "linux")]
impl HelperHandle {
    fn open(pid: u32, parent: u32, path: &Path) -> Result<Self> {
        use std::os::fd::FromRawFd;
        // Open stable pidfd before checking /proc, preventing PID reuse on
        // subsequent signaling. Fail closed on a kernel without pidfd support.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as i32, 0) } as i32;
        ensure!(fd >= 0, "Cannot obtain stable preview helper PID handle.");
        let handle = Self(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) });
        let proc = PathBuf::from(format!("/proc/{pid}"));
        let actual = fs::canonicalize(proc.join("exe"))?;
        ensure!(
            resources::identity(&actual)? == resources::identity(path)?,
            "Preview helper executable identity mismatch."
        );
        let stat = fs::read_to_string(proc.join("stat"))?;
        let fields = stat
            .rsplit_once(')')
            .context("Preview helper identity unavailable.")?
            .1
            .split_whitespace()
            .collect::<Vec<_>>();
        ensure!(
            fields.get(1).and_then(|p| p.parse::<u32>().ok()) == Some(parent),
            "Preview helper is not owned by launched terminal."
        );
        Ok(handle)
    }
    fn kill_and_wait(&self) -> Result<()> {
        use std::os::fd::AsRawFd;
        let fd = self.0.as_raw_fd();
        // SAFETY: pidfd remains a stable process reference even after exit.
        let result = unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                fd,
                libc::SIGKILL,
                std::ptr::null::<libc::siginfo_t>(),
                0,
            )
        };
        if result != 0 {
            ensure!(
                std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH),
                "Could not signal exact preview helper."
            );
        }
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        ensure!(
            unsafe { libc::poll(&mut pfd, 1, 1000) } > 0,
            "Exact preview helper exit still pending."
        );
        Ok(())
    }
}
#[cfg(target_os = "macos")]
fn verify_mac_helper(pid: u32, parent: u32, path: &Path) -> Result<MacHelper> {
    use std::os::unix::ffi::OsStrExt;
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let len = unsafe { libc::proc_pidpath(pid as i32, buf.as_mut_ptr().cast(), buf.len() as u32) };
    ensure!(len > 0, "Cannot inspect native preview helper executable.");
    let end = buf
        .iter()
        .position(|&b| b == 0)
        .context("Native helper path is invalid.")?;
    let actual = fs::canonicalize(Path::new(OsStr::from_bytes(&buf[..end])))?;
    ensure!(
        resources::identity(&actual)? == resources::identity(path)?,
        "Preview helper executable mismatch."
    );
    let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    let count = unsafe {
        libc::proc_pidinfo(
            pid as i32,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            std::mem::size_of::<libc::proc_bsdinfo>() as i32,
        )
    };
    ensure!(
        count == std::mem::size_of::<libc::proc_bsdinfo>() as i32,
        "Cannot inspect helper parent."
    );
    let info = unsafe { info.assume_init() };
    ensure!(
        info.pbi_ppid == parent,
        "Native preview helper is not terminal-owned."
    );
    Ok(MacHelper {
        pid,
        start: (info.pbi_start_tvsec, info.pbi_start_tvusec),
    })
}

#[cfg(target_os = "macos")]
struct MacHelper {
    pid: u32,
    start: (u64, u64),
}
#[cfg(target_os = "macos")]
impl MacHelper {
    fn wait_for_exit(&self) -> Result<()> {
        let end = Instant::now() + Duration::from_secs(1);
        loop {
            let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::zeroed();
            let count = unsafe {
                libc::proc_pidinfo(
                    self.pid as i32,
                    libc::PROC_PIDTBSDINFO,
                    0,
                    info.as_mut_ptr().cast(),
                    std::mem::size_of::<libc::proc_bsdinfo>() as i32,
                )
            };
            if count == std::mem::size_of::<libc::proc_bsdinfo>() as i32 {
                let info = unsafe { info.assume_init() };
                if (info.pbi_start_tvsec, info.pbi_start_tvusec) != self.start {
                    return Ok(());
                }
            } else {
                // Signal 0 only queries presence; never signal a numeric PID.
                if unsafe { libc::kill(self.pid as i32, 0) } != 0
                    && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
                {
                    return Ok(());
                }
            }
            ensure!(
                Instant::now() < end,
                "Original macOS preview helper exit not yet confirmed."
            );
            thread::sleep(Duration::from_millis(20));
        }
    }
}

pub struct LivePreview {
    pub process: OwnedProcess,
    pub dir: SecureDir,
    diagnostics: Arc<Diagnostic>,
    started: Instant,
    heartbeat: Instant,
    helper_pid: Option<u32>,
    stopped: bool,
    #[cfg(target_os = "linux")]
    helper: Option<HelperHandle>,
    #[cfg(target_os = "macos")]
    mac_helper: Option<MacHelper>,
}
impl LivePreview {
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        runtime: &Runtime,
        projection: &Projection,
        title: &str,
        nonce: String,
        scene: Scene,
        scalar: Option<u32>,
        _scenario: Scenario,
    ) -> Result<Self> {
        // Compare again after the potentially slow, side-effect-free planning
        // work and immediately before spawn; no fallback path/version.
        ensure!(
            runtime.binary == resources::executable_identity(&runtime.path)?,
            "Selected Alacritty binary changed."
        );
        let mut dir = SecureDir::new(nonce.clone())?;
        let helper = dir.prepare_helper()?;
        let program = command_program(&helper, runtime.platform)?;
        let args = helper_args(&nonce, scene, scalar);
        let cfg = config_text(projection, runtime.platform, &program, &args)?;
        let config = dir.write_config(&cfg)?;
        dir.heartbeat_start()?;
        let mut command = Command::new(&runtime.path);
        command
            .args(cli_args(
                &config,
                &dir.path,
                title,
                runtime.platform,
                &program,
                &args,
            ))
            .env_clear()
            .envs(environment(runtime.platform, Some(&dir.path)))
            .current_dir(&dir.path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        dir.verify_inputs(&cfg)?;
        ensure!(
            runtime.binary == resources::executable_identity(&runtime.path)?,
            "Selected Alacritty binary changed before spawn."
        );
        let mut process = OwnedProcess::spawn(&mut command)?;
        let diagnostics = Arc::new(Diagnostic::default());
        diagnostics.start(
            process
                .child
                .stdout
                .take()
                .context("Preview diagnostic stream unavailable.")?,
        );
        diagnostics.start(
            process
                .child
                .stderr
                .take()
                .context("Preview diagnostic stream unavailable.")?,
        );
        Ok(Self {
            process,
            dir,
            diagnostics,
            started: Instant::now(),
            heartbeat: Instant::now(),
            helper_pid: None,
            stopped: false,
            #[cfg(target_os = "linux")]
            helper: None,
            #[cfg(target_os = "macos")]
            mac_helper: None,
        })
    }
    pub fn pid(&self) -> u32 {
        self.process.pid()
    }
    pub fn helper_pid(&self) -> Option<u32> {
        self.helper_pid
    }
    pub fn expired(&self) -> bool {
        self.started.elapsed() >= SESSION_TTL
    }
    pub fn tick(&mut self) -> Result<bool> {
        self.diagnostics.check()?;
        self.dir.verify()?;
        let parent = self.pid();
        self.dir.observe_log_identity(parent)?;
        if let Some(status) = self.process.try_wait()? {
            self.diagnostics.check()?;
            ensure!(
                status.success() && self.helper_pid.is_some(),
                "Owned native preview closed before helper verification."
            );
            return Ok(false);
        }
        if self.heartbeat.elapsed() >= Duration::from_secs(2) {
            self.dir.heartbeat()?;
            self.heartbeat = Instant::now();
        }
        if self.helper_pid.is_none() {
            if let Some((pid, reported_parent)) = self.dir.marker()? {
                let helper_path = self.dir.path.join(HELPER_NAME);
                #[cfg(unix)]
                ensure!(
                    reported_parent == parent,
                    "Native preview helper parent mismatch."
                );
                #[cfg(windows)]
                ensure!(reported_parent == 0, "Unexpected Windows preview marker.");
                #[cfg(target_os = "linux")]
                {
                    self.helper = Some(HelperHandle::open(pid, parent, &helper_path)?);
                }
                #[cfg(target_os = "macos")]
                {
                    self.mac_helper = Some(verify_mac_helper(pid, parent, &helper_path)?);
                }
                #[cfg(windows)]
                self.process.job.verify_helper(pid, &helper_path)?;
                self.helper_pid = Some(pid);
            } else {
                ensure!(
                    self.started.elapsed() < START_TIMEOUT,
                    "Native preview helper startup timed out."
                );
            }
        }
        self.diagnostics.check()?;
        Ok(true)
    }
    pub fn stop(&mut self) -> Result<()> {
        if self.stopped {
            return Ok(());
        }
        // Revoke helper heartbeat even if process shutdown later needs retry.
        let heartbeat_error = self.dir.stop_heartbeat().err();
        let deadline = Instant::now() + Duration::from_millis(400);
        while Instant::now() < deadline {
            if self.process.try_wait().ok().flatten().is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        // Do not delete launch inputs while the owned parent may still live.
        self.process.stop()?;
        #[cfg(target_os = "linux")]
        if let Some(helper) = self.helper.as_ref() {
            helper.kill_and_wait()?;
            self.helper.take();
        }
        // macOS helper exits by heartbeat revocation/parent-liveness/TTL;
        // verify original start identity no longer active, but never kill by PID.
        #[cfg(target_os = "macos")]
        if let Some(helper) = self.mac_helper.as_ref() {
            helper.wait_for_exit()?;
            self.mac_helper.take();
        }
        let pid = self.pid();
        self.dir.observe_log_identity(pid)?;
        let _ = self.dir.marker()?; // can collect an exact nonce marker after fast shutdown
        if let Some(error) = heartbeat_error {
            return Err(error);
        }
        self.dir.cleanup()?;
        self.stopped = true;
        Ok(())
    }
}
impl Drop for LivePreview {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn env_rejects_sensitive_keys_and_preserves_backend() {
        for k in [
            "LD_PRELOAD",
            "DYLD_INSERT_LIBRARIES",
            "WAYLAND_SOCKET",
            "ALACRITTY_SOCKET",
            "PATH",
            "SHELL",
            "TOKEN",
        ] {
            assert!(!allow_env(k));
        }
        for k in [
            "DISPLAY",
            "XAUTHORITY",
            "WAYLAND_DISPLAY",
            "XDG_RUNTIME_DIR",
            "LANG",
        ] {
            assert!(allow_env(k));
        }
    }
    #[test]
    fn bounded_diagnostics_reject_config_failure_across_chunks() {
        let d = Arc::new(Diagnostic::default());
        let bytes = b"[ERROR] Unable to load config: invalid scratch".to_vec();
        d.start(std::io::Cursor::new(bytes));
        let end = Instant::now() + Duration::from_secs(1);
        while d.open.load(Ordering::Relaxed) > 0 && Instant::now() < end {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(d.check().is_err());
    }
}
