//! The sandbox a build and its checks run in, in layers
//! (`docs/reviews/hotanalys-byggserver.md`, "Hur begränsas det"):
//!
//! 1. **A uid of its own**, when the service runs as root: the build owns
//!    its directory and nothing else, and cannot read the service's files
//!    or `/proc` of the service's processes. Supplementary groups are
//!    dropped. Every process of the uid is killed after each run.
//! 2. **`no_new_privs`**: nothing the build starts gains what the build
//!    has not.
//! 3. **seccomp**: `socket` for anything but `AF_UNIX` fails with `EPERM`,
//!    and so do `ptrace`, `process_vm_*`, `io_uring_*`, `bpf`, mounting,
//!    namespaces, keyrings and modules; another architecture's calls kill
//!    the process. Required: without it the service does not build.
//! 4. **landlock**, where the kernel has it: reading only the toolchain,
//!    the SDK, the system's libraries and the run's own directory, writing
//!    only that directory (no symbolic links in it), no TCP at all (ABI 4)
//!    and no signals out of the sandbox (ABI 6).
//! 5. **Limits**: processor time, address space or data, file size,
//!    processes, open files; and, watched from outside, the wall clock
//!    (the whole process group is killed) and the size of the directory.
//!    The output kept is its head and its tail.
//!
//! Everything a child does between `fork` and `exec` is a system call:
//! nothing there allocates or takes a lock.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What a run may use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Processor seconds per process (`RLIMIT_CPU`).
    pub cpu_seconds: u64,
    /// The wall clock for the whole run, after which its process group is
    /// killed.
    pub wall: Duration,
    /// Address space per process (`RLIMIT_AS`).
    pub address_space: Option<u64>,
    /// Data per process (`RLIMIT_DATA`): what a process writes to, not the
    /// address space it reserves, as wasmtime reserves gigabytes it never
    /// touches for a page's memory.
    pub data: Option<u64>,
    /// The largest file (`RLIMIT_FSIZE`).
    pub file_size: u64,
    /// Processes of the build's uid (`RLIMIT_NPROC`), with a uid of its own.
    pub processes: u64,
    /// Open files per process (`RLIMIT_NOFILE`).
    pub open_files: u64,
    /// The most bytes in the run's directory, all files together.
    pub dir_bytes: u64,
    /// The most entries in the run's directory.
    pub dir_entries: u64,
    /// The most bytes of output kept.
    pub output: usize,
}

impl Limits {
    /// For cargo and rustc: the plan's.
    pub fn compile() -> Limits {
        Limits {
            cpu_seconds: crate::CPU_SECONDS,
            wall: Duration::from_secs(crate::WALL_SECONDS),
            address_space: Some(3 << 30),
            data: None,
            file_size: 256 << 20,
            processes: 64,
            open_files: 1024,
            dir_bytes: 1 << 30,
            dir_entries: 50_000,
            output: crate::MAX_LOG_BYTES,
        }
    }

    /// For the check and the picture (`vy-bygg check`): the module runs in
    /// `vy-runtime` with its own budget and memory cap (a page has at most
    /// 4096 wasm pages, 256 MiB); this is the process's.
    pub fn check() -> Limits {
        Limits {
            cpu_seconds: 60,
            wall: Duration::from_secs(90),
            address_space: None,
            data: Some(1 << 30),
            file_size: 16 << 20,
            processes: 16,
            open_files: 256,
            dir_bytes: 1 << 30,
            dir_entries: 50_000,
            output: 32 * 1024,
        }
    }
}

/// What came of a run.
#[derive(Debug)]
pub struct Run {
    /// How the process ended; `None` when it could not be waited for.
    pub status: Option<ExitStatus>,
    /// Its output, standard error and standard output as they came, at
    /// most [`Limits::output`] bytes: the head and the tail.
    pub output: String,
    /// Why the service stopped it, when it did.
    pub stopped: Option<String>,
    /// How long it ran.
    pub elapsed: Duration,
}

impl Run {
    /// It ended by itself, with 0.
    pub fn ok(&self) -> bool {
        self.stopped.is_none() && self.status.is_some_and(|s| s.success())
    }
}

/// What this machine gives a sandbox, as the service found it when it
/// started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layers {
    /// seccomp's filter, proven by a child that could not open a socket.
    pub seccomp: Result<(), String>,
    /// landlock's ABI version, proven by a child that could not read a
    /// file outside its rules.
    pub landlock: Result<u32, String>,
    /// The uid and gid builds run as, proven by a child that had them.
    pub uid: Result<(u32, u32), String>,
}

impl Layers {
    /// One line per layer, for the log and `/health`.
    pub fn describe(&self) -> String {
        let say = |r: &Result<String, String>| match r {
            Ok(s) => format!("on ({s})"),
            Err(e) => format!("OFF: {e}"),
        };
        format!(
            "seccomp: {}\nlandlock: {}\nuid: {}",
            say(&self
                .seccomp
                .clone()
                .map(|()| "no sockets but AF_UNIX".to_string())),
            say(&self.landlock.clone().map(|v| format!("ABI {v}"))),
            say(&self.uid.clone().map(|(u, g)| format!("{u}:{g}"))),
        )
    }
}

/// The sandbox: who a run is, and what it may read.
#[derive(Clone, Debug, Default)]
pub struct Sandbox {
    /// The uid and gid a run has, when the service may give it one.
    pub uid: Option<(u32, u32)>,
    /// The landlock ABI to use, when the kernel has one.
    pub landlock: Option<u32>,
    /// Directories a run may read and execute from: the toolchain, the SDK,
    /// the system's libraries.
    pub read_dirs: Vec<PathBuf>,
    /// Single files a run may read and execute: the service's own binary
    /// for the check, the loader's cache.
    pub read_files: Vec<PathBuf>,
    /// Devices a run may read and write (`/dev/null`).
    pub devices: Vec<PathBuf>,
    /// Without seccomp's filter: only for [`Layers`]' own proof that it is
    /// needed, never for a build.
    pub no_seccomp: bool,
}

/// Directories of the system's libraries a dynamically linked toolchain
/// needs, of those that exist.
pub fn system_dirs() -> Vec<PathBuf> {
    ["/lib", "/lib64", "/usr/lib", "/usr/lib64"]
        .iter()
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .collect()
}

/// Files of the system a run reads: the loader's cache.
pub fn system_files() -> Vec<PathBuf> {
    ["/etc/ld.so.cache"]
        .iter()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect()
}

/// The head and the tail of what a run writes.
struct Capture {
    head: Vec<u8>,
    tail: std::collections::VecDeque<u8>,
    total: usize,
    half: usize,
}

impl Capture {
    fn push(&mut self, bytes: &[u8]) {
        self.total += bytes.len();
        let room = self.half.saturating_sub(self.head.len());
        let (h, t) = bytes.split_at(room.min(bytes.len()));
        self.head.extend_from_slice(h);
        self.tail.extend(t);
        while self.tail.len() > self.half {
            self.tail.pop_front();
        }
    }

    fn text(&self) -> String {
        let mut out = String::from_utf8_lossy(&self.head).into_owned();
        let left_out = self.total - self.head.len() - self.tail.len();
        if left_out > 0 {
            out.push_str(&format!(
                "\n[... {left_out} bytes of output left out ...]\n"
            ));
        }
        let tail: Vec<u8> = self.tail.iter().copied().collect();
        out.push_str(&String::from_utf8_lossy(&tail));
        out
    }
}

/// The bytes and entries under `dir`, without following a link, up to
/// where either passes its limit.
pub fn dir_usage(dir: &Path, limits: &Limits) -> (u64, u64) {
    let mut bytes = 0u64;
    let mut entries = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in read.flatten() {
            entries += 1;
            if let Ok(m) = std::fs::symlink_metadata(e.path()) {
                if m.is_dir() {
                    stack.push(e.path());
                } else {
                    bytes += m.len();
                }
            }
            if bytes > limits.dir_bytes || entries > limits.dir_entries {
                return (bytes, entries);
            }
        }
    }
    (bytes, entries)
}

impl Sandbox {
    /// Run `command` in the sandbox, with `dir` its only directory to write
    /// in, within `limits`. Its standard input is empty; its output is
    /// kept. `Err` when it could not be started (a layer that could not be
    /// put on stops it before `exec`).
    pub fn run(&self, command: Command, dir: &Path, limits: &Limits) -> Result<Run, String> {
        imp::run(self, command, dir, limits)
    }

    /// Kill every process of the build's uid, when runs have one.
    pub fn kill_all(&self) {
        if let Some((uid, _)) = self.uid {
            imp::kill_uid(uid);
        }
    }
}

/// Why `dir` is over its limits, when it is.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn too_large(dir: &Path, limits: &Limits) -> Option<String> {
    let (bytes, entries) = dir_usage(dir, limits);
    if bytes > limits.dir_bytes {
        Some(format!(
            "stopped: its directory passed {} MiB",
            limits.dir_bytes >> 20
        ))
    } else if entries > limits.dir_entries {
        Some(format!(
            "stopped: its directory passed {} files",
            limits.dir_entries
        ))
    } else {
        None
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
/// Watch `child` until it ends, the wall clock passes or `dir` grows past
/// its limits; read its output meanwhile.
fn watch(mut child: std::process::Child, dir: &Path, limits: &Limits, kill: &dyn Fn(u32)) -> Run {
    let started = Instant::now();
    let capture = Arc::new(Mutex::new(Capture {
        head: Vec::new(),
        tail: std::collections::VecDeque::new(),
        total: 0,
        half: limits.output / 2,
    }));
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    let mut readers = 0;
    let pipes: Vec<Box<dyn std::io::Read + Send>> = [
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    .collect();
    for mut pipe in pipes {
        readers += 1;
        let capture = Arc::clone(&capture);
        let done = done_tx.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 16 * 1024];
            loop {
                match pipe.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => capture
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(&buf[..n]),
                }
            }
            let _ = done.send(());
        });
    }
    drop(done_tx);
    let pid = child.id();
    let mut stopped = None;
    let mut last_look = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(_) => break None,
        }
        if stopped.is_none() {
            if started.elapsed() > limits.wall {
                stopped = Some(format!(
                    "stopped: it ran for more than {} s (the wall clock)",
                    limits.wall.as_secs()
                ));
                kill(pid);
            } else if last_look.elapsed() > Duration::from_millis(200) {
                last_look = Instant::now();
                stopped = too_large(dir, limits);
                if stopped.is_some() {
                    kill(pid);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // What is left of the group goes with it.
    kill(pid);
    // A run that filled its directory between two looks is no better than
    // one that was stopped doing it.
    if stopped.is_none() {
        stopped = too_large(dir, limits);
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    for _ in 0..readers {
        let left = deadline.saturating_duration_since(Instant::now());
        if done_rx.recv_timeout(left).is_err() {
            break;
        }
    }
    let output = capture.lock().unwrap_or_else(|e| e.into_inner()).text();
    Run {
        status,
        output,
        stopped,
        elapsed: started.elapsed(),
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{watch, Limits, Run, Sandbox};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    /// `struct seccomp_data`'s architecture of this build, and whether the
    /// x32 calls (numbers from `0x4000_0000`) are to be refused.
    #[cfg(target_arch = "x86_64")]
    const ARCH: Option<(u32, bool)> = Some((0xC000_003E, true));
    #[cfg(target_arch = "aarch64")]
    const ARCH: Option<(u32, bool)> = Some((0xC000_00B7, false));
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    const ARCH: Option<(u32, bool)> = None;

    /// The calls a build never needs and that reach past it: tracing and
    /// reading other processes, io_uring (which opens sockets of its own),
    /// BPF, performance counters, userfaultfd, keyrings, namespaces,
    /// mounting, modules and the machine itself.
    const DENIED: &[libc::c_long] = &[
        libc::SYS_ptrace,
        libc::SYS_process_vm_readv,
        libc::SYS_process_vm_writev,
        libc::SYS_io_uring_setup,
        libc::SYS_io_uring_enter,
        libc::SYS_io_uring_register,
        libc::SYS_bpf,
        libc::SYS_perf_event_open,
        libc::SYS_userfaultfd,
        libc::SYS_keyctl,
        libc::SYS_add_key,
        libc::SYS_request_key,
        libc::SYS_unshare,
        libc::SYS_setns,
        libc::SYS_mount,
        libc::SYS_umount2,
        libc::SYS_pivot_root,
        libc::SYS_chroot,
        libc::SYS_open_tree,
        libc::SYS_move_mount,
        libc::SYS_fsopen,
        libc::SYS_fsconfig,
        libc::SYS_fsmount,
        libc::SYS_fspick,
        libc::SYS_mount_setattr,
        libc::SYS_kexec_load,
        libc::SYS_kexec_file_load,
        libc::SYS_init_module,
        libc::SYS_finit_module,
        libc::SYS_delete_module,
        libc::SYS_reboot,
        libc::SYS_swapon,
        libc::SYS_swapoff,
    ];

    fn stmt(code: u32, k: u32) -> libc::sock_filter {
        libc::sock_filter {
            code: code as u16,
            jt: 0,
            jf: 0,
            k,
        }
    }

    fn jump(code: u32, k: u32, jt: usize, jf: usize) -> libc::sock_filter {
        libc::sock_filter {
            code: code as u16,
            jt: u8::try_from(jt).expect("a short filter"),
            jf: u8::try_from(jf).expect("a short filter"),
            k,
        }
    }

    /// The seccomp filter (classic BPF over `struct seccomp_data`).
    pub(super) fn filter() -> Option<Vec<libc::sock_filter>> {
        let (arch, x32) = ARCH?;
        const LD: u32 = libc::BPF_LD | libc::BPF_W | libc::BPF_ABS;
        const JEQ: u32 = libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K;
        const JGE: u32 = libc::BPF_JMP | libc::BPF_JGE | libc::BPF_K;
        const RET: u32 = libc::BPF_RET | libc::BPF_K;
        let allow = libc::SECCOMP_RET_ALLOW;
        let deny = libc::SECCOMP_RET_ERRNO | libc::EPERM as u32;
        let mut p = vec![
            stmt(LD, 4),
            jump(JEQ, arch, 1, 0),
            stmt(RET, libc::SECCOMP_RET_KILL_PROCESS),
            stmt(LD, 0),
        ];
        // After the checks: allow; then the socket's family; then deny.
        let checks = usize::from(x32) + DENIED.len() + 1;
        let first = p.len();
        let allow_at = first + checks;
        let socket_at = allow_at + 1;
        let deny_at = socket_at + 3;
        let to = |from: usize, at: usize| at - from - 1;
        if x32 {
            p.push(jump(JGE, 0x4000_0000, to(p.len(), deny_at), 0));
        }
        for &nr in DENIED {
            p.push(jump(JEQ, nr as u32, to(p.len(), deny_at), 0));
        }
        p.push(jump(
            JEQ,
            libc::SYS_socket as u32,
            to(p.len(), socket_at),
            0,
        ));
        debug_assert_eq!(p.len(), allow_at);
        p.push(stmt(RET, allow));
        // `args[0]`, the family: its low 32 bits, little-endian.
        p.push(stmt(LD, 16));
        p.push(jump(JEQ, libc::AF_UNIX as u32, 0, 1));
        p.push(stmt(RET, allow));
        debug_assert_eq!(p.len(), deny_at);
        p.push(stmt(RET, deny));
        Some(p)
    }

    // Landlock (Documentation/userspace-api/landlock.rst). The calls have
    // the same numbers on every architecture.
    const LANDLOCK_CREATE_RULESET: libc::c_long = 444;
    const LANDLOCK_ADD_RULE: libc::c_long = 445;
    const LANDLOCK_RESTRICT_SELF: libc::c_long = 446;
    const LANDLOCK_CREATE_RULESET_VERSION: u32 = 1;
    const LANDLOCK_RULE_PATH_BENEATH: u32 = 1;
    const EXECUTE: u64 = 1 << 0;
    const WRITE_FILE: u64 = 1 << 1;
    const READ_FILE: u64 = 1 << 2;
    const READ_DIR: u64 = 1 << 3;
    const MAKE_CHAR: u64 = 1 << 6;
    const MAKE_BLOCK: u64 = 1 << 11;
    const MAKE_SYM: u64 = 1 << 12;
    const REFER: u64 = 1 << 13;
    const TRUNCATE: u64 = 1 << 14;
    const IOCTL_DEV: u64 = 1 << 15;
    const NET_BIND_TCP: u64 = 1 << 0;
    const NET_CONNECT_TCP: u64 = 1 << 1;
    const SCOPE_ABSTRACT_UNIX_SOCKET: u64 = 1 << 0;
    const SCOPE_SIGNAL: u64 = 1 << 1;

    #[repr(C)]
    struct RulesetAttr {
        handled_access_fs: u64,
        handled_access_net: u64,
        scoped: u64,
    }

    #[repr(C, packed)]
    struct PathBeneath {
        allowed_access: u64,
        parent_fd: i32,
    }

    /// The landlock ABI the kernel has.
    pub(super) fn landlock_abi() -> Result<u32, String> {
        // SAFETY: the version query takes no attribute.
        let v = unsafe {
            libc::syscall(
                LANDLOCK_CREATE_RULESET,
                std::ptr::null::<RulesetAttr>(),
                0usize,
                LANDLOCK_CREATE_RULESET_VERSION,
            )
        };
        if v < 1 {
            return Err(format!(
                "the kernel has no landlock ({})",
                std::io::Error::last_os_error()
            ));
        }
        Ok(v as u32)
    }

    fn handled_fs(abi: u32) -> u64 {
        let mut fs = (1u64 << 13) - 1;
        if abi >= 2 {
            fs |= REFER;
        }
        if abi >= 3 {
            fs |= TRUNCATE;
        }
        if abi >= 5 {
            fs |= IOCTL_DEV;
        }
        fs
    }

    /// A ruleset for a run: `read` directories and files read and
    /// executed, devices read and written, `dir` everything but devices
    /// and links; no TCP (ABI 4) and no signal or abstract socket out of
    /// the sandbox (ABI 6). Its descriptor closes when a child execs.
    fn ruleset(sandbox: &Sandbox, abi: u32, dir: &Path) -> Result<OwnedFd, String> {
        let fs = handled_fs(abi);
        let attr = RulesetAttr {
            handled_access_fs: fs,
            handled_access_net: if abi >= 4 {
                NET_BIND_TCP | NET_CONNECT_TCP
            } else {
                0
            },
            scoped: if abi >= 6 {
                SCOPE_ABSTRACT_UNIX_SOCKET | SCOPE_SIGNAL
            } else {
                0
            },
        };
        let size = if abi >= 6 {
            24
        } else if abi >= 4 {
            16
        } else {
            8
        };
        // SAFETY: `attr` is a ruleset attribute of `size` bytes or more.
        let fd = unsafe {
            libc::syscall(
                LANDLOCK_CREATE_RULESET,
                &attr as *const RulesetAttr,
                size as usize,
                0u32,
            )
        };
        if fd < 0 {
            return Err(format!(
                "landlock: no ruleset: {}",
                std::io::Error::last_os_error()
            ));
        }
        // SAFETY: a new descriptor the call gave, with O_CLOEXEC.
        let ruleset = unsafe { OwnedFd::from_raw_fd(fd as i32) };
        let file_bits = EXECUTE | WRITE_FILE | READ_FILE | TRUNCATE | IOCTL_DEV;
        let mut rules: Vec<(PathBuf, u64)> = Vec::new();
        for d in &sandbox.read_dirs {
            rules.push((d.clone(), EXECUTE | READ_FILE | READ_DIR));
        }
        for f in &sandbox.read_files {
            rules.push((f.clone(), EXECUTE | READ_FILE));
        }
        for f in &sandbox.devices {
            rules.push((f.clone(), READ_FILE | WRITE_FILE | TRUNCATE | IOCTL_DEV));
        }
        rules.push((dir.to_path_buf(), fs & !(MAKE_CHAR | MAKE_BLOCK | MAKE_SYM)));
        for (path, mut access) in rules {
            let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())
                .map_err(|_| format!("{}: a NUL in the path", path.display()))?;
            // SAFETY: a NUL-terminated path.
            let fd = unsafe { libc::open(c.as_ptr(), libc::O_PATH | libc::O_CLOEXEC) };
            if fd < 0 {
                return Err(format!(
                    "landlock: {}: {}",
                    path.display(),
                    std::io::Error::last_os_error()
                ));
            }
            // SAFETY: the descriptor just opened.
            let parent = unsafe { OwnedFd::from_raw_fd(fd) };
            if !path.is_dir() {
                access &= file_bits;
            }
            let rule = PathBeneath {
                allowed_access: access & fs,
                parent_fd: parent.as_raw_fd(),
            };
            // SAFETY: the ruleset and a path-beneath rule over an open
            // descriptor.
            let r = unsafe {
                libc::syscall(
                    LANDLOCK_ADD_RULE,
                    ruleset.as_raw_fd(),
                    LANDLOCK_RULE_PATH_BENEATH,
                    &rule as *const PathBeneath,
                    0u32,
                )
            };
            if r != 0 {
                return Err(format!(
                    "landlock: a rule for {}: {}",
                    path.display(),
                    std::io::Error::last_os_error()
                ));
            }
        }
        Ok(ruleset)
    }

    fn limit(resource: libc::__rlimit_resource_t, value: u64) -> std::io::Result<()> {
        let r = libc::rlimit {
            rlim_cur: value as libc::rlim_t,
            rlim_max: value as libc::rlim_t,
        };
        // SAFETY: a limit to set.
        if unsafe { libc::setrlimit(resource, &r) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }

    pub(super) fn run(
        sandbox: &Sandbox,
        mut command: Command,
        dir: &Path,
        limits: &Limits,
    ) -> Result<Run, String> {
        let ruleset = match sandbox.landlock {
            Some(abi) => Some(ruleset(sandbox, abi, dir)?),
            None => None,
        };
        let ruleset_fd = ruleset.as_ref().map_or(-1, |f| f.as_raw_fd());
        let filter = if sandbox.no_seccomp {
            None
        } else {
            Some(filter().ok_or("seccomp: no filter for this architecture")?)
        };
        // The filter's address and length: the closure must be `Send`, and
        // the vector outlives the spawn.
        let prog = filter
            .as_ref()
            .map(|f| (f.as_ptr() as usize, f.len() as u16));
        let own_uid = sandbox.uid.is_some();
        let limits_in = limits.clone();
        if let Some((uid, gid)) = sandbox.uid {
            // std drops the supplementary groups too, as root.
            command.uid(uid).gid(gid);
        }
        // SAFETY: what the closure does between fork and exec are system
        // calls on values made before the fork; nothing is allocated.
        unsafe {
            command.pre_exec(move || {
                let fail = || Err(std::io::Error::last_os_error());
                if libc::setsid() < 0 {
                    return fail();
                }
                if libc::prctl(
                    libc::PR_SET_PDEATHSIG,
                    libc::SIGKILL as libc::c_ulong,
                    0,
                    0,
                    0,
                ) != 0
                {
                    return fail();
                }
                let l = &limits_in;
                // A soft processor limit a second under the hard one: the
                // process gets SIGXCPU, which says why.
                let r = libc::rlimit {
                    rlim_cur: l.cpu_seconds as libc::rlim_t,
                    rlim_max: (l.cpu_seconds + 1) as libc::rlim_t,
                };
                if libc::setrlimit(libc::RLIMIT_CPU, &r) != 0 {
                    return fail();
                }
                limit(libc::RLIMIT_FSIZE, l.file_size)?;
                limit(libc::RLIMIT_NOFILE, l.open_files)?;
                limit(libc::RLIMIT_CORE, 0)?;
                if let Some(a) = l.address_space {
                    limit(libc::RLIMIT_AS, a)?;
                }
                if let Some(d) = l.data {
                    limit(libc::RLIMIT_DATA, d)?;
                }
                // Counted per uid: only a uid of the build's own is fair
                // to count.
                if own_uid {
                    limit(libc::RLIMIT_NPROC, l.processes)?;
                }
                if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
                    return fail();
                }
                if ruleset_fd >= 0 && libc::syscall(LANDLOCK_RESTRICT_SELF, ruleset_fd, 0u32) != 0 {
                    return fail();
                }
                if let Some((at, len)) = prog {
                    let prog = libc::sock_fprog {
                        len,
                        filter: at as *mut libc::sock_filter,
                    };
                    if libc::prctl(
                        libc::PR_SET_SECCOMP,
                        libc::SECCOMP_MODE_FILTER as libc::c_ulong,
                        &prog as *const libc::sock_fprog,
                        0,
                        0,
                    ) != 0
                    {
                        return fail();
                    }
                }
                Ok(())
            });
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let child = command
            .spawn()
            .map_err(|e| format!("could not start it in the sandbox: {e}"))?;
        drop(ruleset);
        let uid = sandbox.uid.map(|(u, _)| u);
        let kill = move |pid: u32| {
            // The child is its own process group (setsid).
            // SAFETY: a signal to a process group of ours.
            unsafe {
                libc::kill(-(pid as libc::pid_t), libc::SIGKILL);
            }
            if let Some(u) = uid {
                kill_uid(u);
            }
        };
        let run = watch(child, dir, limits, &kill);
        drop(filter);
        Ok(run)
    }

    /// Kill every process of `uid`: a child that becomes `uid` and sends
    /// SIGKILL to every process it may (`kill(-1)`), which are those of
    /// `uid`, whatever group or session they put themselves in.
    pub(super) fn kill_uid(uid: u32) {
        // SAFETY: the child makes three system calls and exits; the raw
        // calls change only its own thread, the one it has.
        unsafe {
            let pid = libc::fork();
            if pid == 0 {
                if libc::syscall(libc::SYS_setgroups, 0usize, std::ptr::null::<libc::gid_t>()) == 0
                    && libc::syscall(libc::SYS_setresuid, uid, uid, uid) == 0
                {
                    libc::kill(-1, libc::SIGKILL);
                }
                libc::_exit(0);
            }
            if pid > 0 {
                let mut status = 0;
                libc::waitpid(pid, &mut status, 0);
            }
        }
    }

    /// The effective uid of this process.
    pub(super) fn euid() -> u32 {
        // SAFETY: no arguments.
        unsafe { libc::geteuid() }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::{Limits, Run, Sandbox};
    use std::path::Path;
    use std::process::Command;

    pub(super) fn run(_: &Sandbox, _: Command, _: &Path, _: &Limits) -> Result<Run, String> {
        Err("the build service's sandbox is Linux's (seccomp, landlock)".into())
    }

    pub(super) fn kill_uid(_: u32) {}

    pub(super) fn landlock_abi() -> Result<u32, String> {
        Err("not Linux".into())
    }

    pub(super) fn filter() -> Option<Vec<()>> {
        None
    }

    pub(super) fn euid() -> u32 {
        u32::MAX
    }
}

/// The landlock ABI of this kernel.
pub fn landlock_abi() -> Result<u32, String> {
    imp::landlock_abi()
}

/// Whether there is a seccomp filter for this architecture.
pub fn has_filter() -> bool {
    imp::filter().is_some()
}

/// The effective uid of this process (`u32::MAX` off Linux).
pub fn euid() -> u32 {
    imp::euid()
}

/// What `vy-bygg probe` reports, one line per try, run inside the
/// sandbox: `socket inet`, `socket inet6`, `socket netlink`, `socket
/// unix`, `tcp connect`, `ptrace`, `read <path>` and `write <path>` for
/// the paths it was given, and `uid`. A try is `allowed` or `denied`
/// with the error.
pub fn probe(read: &[PathBuf], write: &[PathBuf]) -> String {
    fn say(out: &mut String, what: &str, r: std::io::Result<()>) {
        out.push_str(&match r {
            Ok(()) => format!("{what}: allowed\n"),
            Err(e) => format!("{what}: denied ({})\n", e.raw_os_error().unwrap_or(0)),
        });
    }
    let mut out = String::new();
    #[cfg(target_os = "linux")]
    {
        let socket = |family: libc::c_int, kind: libc::c_int| -> std::io::Result<libc::c_int> {
            // SAFETY: a socket, which the caller closes.
            let fd = unsafe { libc::socket(family, kind | libc::SOCK_CLOEXEC, 0) };
            if fd < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(fd)
        };
        let close = |fd: libc::c_int| {
            // SAFETY: a descriptor made here.
            unsafe { libc::close(fd) };
        };
        for (what, family, kind) in [
            ("socket inet", libc::AF_INET, libc::SOCK_STREAM),
            ("socket inet6", libc::AF_INET6, libc::SOCK_STREAM),
            ("socket netlink", libc::AF_NETLINK, libc::SOCK_RAW),
            ("socket unix", libc::AF_UNIX, libc::SOCK_STREAM),
        ] {
            let r = socket(family, kind).map(close);
            say(&mut out, what, r);
        }
        // A connection to a closed port of this machine: refused by the
        // other end is reaching the network; refused here is not.
        let tcp = socket(libc::AF_INET, libc::SOCK_STREAM).and_then(|fd| {
            let addr = libc::sockaddr_in {
                sin_family: libc::AF_INET as libc::sa_family_t,
                sin_port: 9u16.to_be(),
                sin_addr: libc::in_addr {
                    s_addr: u32::from_be_bytes([127, 0, 0, 1]).to_be(),
                },
                sin_zero: [0; 8],
            };
            // SAFETY: an IPv4 address of its own size.
            let r = unsafe {
                libc::connect(
                    fd,
                    &addr as *const libc::sockaddr_in as *const libc::sockaddr,
                    std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
                )
            };
            let e = std::io::Error::last_os_error();
            close(fd);
            match (r, e.raw_os_error()) {
                (0, _) | (_, Some(libc::ECONNREFUSED)) => Ok(()),
                _ => Err(e),
            }
        });
        say(&mut out, "tcp connect", tcp);
        // SAFETY: a request about this process alone.
        let traced = unsafe { libc::ptrace(libc::PTRACE_TRACEME, 0, 0, 0) };
        let r = if traced < 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        };
        say(&mut out, "ptrace", r);
        // SAFETY: no arguments.
        let uid = unsafe { libc::getuid() };
        out.push_str(&format!("uid: {uid}\n"));
    }
    for p in read {
        let r = std::fs::File::open(p).and_then(|mut f| {
            let mut b = [0u8; 1];
            std::io::Read::read(&mut f, &mut b).map(|_| ())
        });
        say(&mut out, &format!("read {}", p.display()), r);
    }
    for p in write {
        let r = std::fs::write(p, b"probe");
        say(&mut out, &format!("write {}", p.display()), r);
    }
    out
}
