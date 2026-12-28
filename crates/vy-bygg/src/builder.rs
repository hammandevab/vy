//! One build: a page's files into a crate the service writes itself, cargo
//! for wasm32 offline in the sandbox, then the check and the picture in
//! the sandbox too, and nothing left behind.

use crate::sandbox::{self, Layers, Limits, Run, Sandbox};
use crate::wire::{Built, Request, MAX_PREVIEW_BYTES};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Instant;

/// The target pages are built for.
pub const TARGET: &str = "wasm32-unknown-unknown";
pub use crate::CRATE;
/// The largest module that goes back: a package's limit on the site.
pub const MAX_MODULE_BYTES: usize = 8 * 1024 * 1024;

/// The Rust toolchain builds run with: its own `cargo` and `rustc`, called
/// by their paths, so that no `rustup` and no `rust-toolchain` of anyone's
/// decides anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toolchain {
    /// The toolchain's root (`rustc --print sysroot`).
    pub sysroot: PathBuf,
}

impl Toolchain {
    /// The toolchain at `sysroot`, or the one `rustc` on `PATH` names:
    /// it must have `cargo`, `rustc` and the wasm32 target.
    pub fn find(sysroot: Option<PathBuf>) -> Result<Toolchain, String> {
        let sysroot = match sysroot {
            Some(s) => s,
            None => {
                let out = Command::new("rustc")
                    .args(["--print", "sysroot"])
                    .output()
                    .map_err(|e| format!("rustc --print sysroot: {e}"))?;
                if !out.status.success() {
                    return Err("rustc --print sysroot failed".into());
                }
                PathBuf::from(String::from_utf8_lossy(&out.stdout).trim())
            }
        };
        let t = Toolchain { sysroot };
        for need in [t.cargo(), t.rustc()] {
            if !need.is_file() {
                return Err(format!("the toolchain has no {}", need.display()));
            }
        }
        let wasm = t.sysroot.join("lib/rustlib").join(TARGET);
        if !wasm.is_dir() {
            return Err(format!(
                "the toolchain at {} has no {TARGET} (rustup target add {TARGET})",
                t.sysroot.display()
            ));
        }
        Ok(t)
    }

    /// Its `cargo`.
    pub fn cargo(&self) -> PathBuf {
        self.sysroot.join("bin").join("cargo")
    }

    /// Its `rustc`.
    pub fn rustc(&self) -> PathBuf {
        self.sysroot.join("bin").join("rustc")
    }
}

/// How the service builds.
#[derive(Clone, Debug)]
pub struct Config {
    /// The toolchain.
    pub toolchain: Toolchain,
    /// The SDK: a directory with the workspace's `Cargo.toml` and
    /// `crates/vy-sdk`, `crates/vy-rules` and `crates/vy-abi`, read only.
    pub sdk: PathBuf,
    /// Where each build's directory is made and removed again.
    pub work: PathBuf,
    /// This service's own executable, run as `vy-bygg check` and
    /// `vy-bygg probe` in the sandbox.
    pub helper: PathBuf,
    /// The uid and gid builds run as; the service must be root to give it.
    pub uid: Option<(u32, u32)>,
    /// The limits of cargo and rustc.
    pub compile: Limits,
    /// The limits of the check and the picture.
    pub check: Limits,
    /// Refuse to build without a uid of the build's own (the service's
    /// default; off for a test or a developer's computer).
    pub require_uid: bool,
    /// Refuse to build without landlock.
    pub require_landlock: bool,
}

/// The service is building another page.
#[derive(Debug, PartialEq, Eq)]
pub struct Busy;

/// The build service's builder: one build at a time.
pub struct Builder {
    config: Config,
    sandbox: Sandbox,
    layers: Layers,
    busy: Mutex<()>,
}

/// The file in `out/` where `vy-bygg check` writes its verdict, as JSON.
pub const VERDICT: &str = "verdict.json";

/// What `vy-bygg check` wrote in [`VERDICT`].
#[derive(Debug, Default)]
struct Checked {
    abi_ok: bool,
    abi: String,
    draft_ok: bool,
    frames: String,
}

impl Builder {
    /// A builder after proving each layer of the sandbox on this machine
    /// ([`Layers`]). Refused when seccomp does not hold, and when a uid of
    /// the build's own or landlock is required and does not.
    pub fn new(config: Config) -> Result<Builder, String> {
        std::fs::create_dir_all(&config.work)
            .map_err(|e| format!("{}: {e}", config.work.display()))?;
        let work = config
            .work
            .canonicalize()
            .map_err(|e| format!("{}: {e}", config.work.display()))?;
        // cargo reads `.cargo/config.toml` in every directory above the one
        // it builds in.
        for d in work.ancestors() {
            if d.join(".cargo").exists() {
                return Err(format!(
                    "{} has a .cargo directory above it, which cargo would read: put the work elsewhere",
                    work.display()
                ));
            }
        }
        let config = Config { work, ..config };
        let mut sandbox = Sandbox {
            uid: None,
            landlock: None,
            read_dirs: Vec::new(),
            read_files: vec![config.helper.clone()],
            devices: Vec::new(),
            no_seccomp: false,
        };
        let layers = prove(&config, &mut sandbox);
        if let Err(e) = &layers.seccomp {
            return Err(format!(
                "seccomp does not hold here, and the service does not build without it: {e}"
            ));
        }
        if config.require_uid {
            if let Err(e) = &layers.uid {
                return Err(format!("builds have no uid of their own here, and the service does not build without one: {e}"));
            }
        }
        if config.require_landlock {
            if let Err(e) = &layers.landlock {
                return Err(format!("landlock does not hold here: {e}"));
            }
        }
        sandbox.uid = layers.uid.clone().ok();
        sandbox.landlock = layers.landlock.clone().ok();
        sandbox.read_dirs = sandbox::system_dirs();
        sandbox.read_dirs.push(config.toolchain.sysroot.clone());
        sandbox.read_dirs.push(config.sdk.clone());
        sandbox.read_files = sandbox::system_files();
        sandbox.read_files.push(config.helper.clone());
        sandbox.devices = vec![PathBuf::from("/dev/null")];
        Ok(Builder {
            config,
            sandbox,
            layers,
            busy: Mutex::new(()),
        })
    }

    /// What the sandbox has here.
    pub fn layers(&self) -> &Layers {
        &self.layers
    }

    /// The configuration, with the work directory as it is on disk.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Build `request`, unless another build is under way.
    pub fn build(&self, request: &Request) -> Result<Built, Busy> {
        let _turn = self.busy.try_lock().map_err(|_| Busy)?;
        let started = Instant::now();
        let mut name = [0u8; 8];
        let _ = getrandom::getrandom(&mut name);
        let job = self
            .config
            .work
            .join(format!("b-{}", vy_manifest::hex(&name)));
        let mut built = match self.build_in(&job, request) {
            Ok(b) => b,
            Err(why) => Built {
                log: format!("error: {why}\n"),
                ..Built::default()
            },
        };
        self.sandbox.kill_all();
        let _ = std::fs::remove_dir_all(&job);
        built.sdk = crate::sdk_name();
        built.seconds = started.elapsed().as_secs_f64();
        built.log = self.unpath(&job, &built.log);
        built.abi = self.unpath(&job, &built.abi);
        built.frames = self.unpath(&job, &built.frames);
        Ok(built)
    }

    /// `text` without the service's own paths.
    fn unpath(&self, job: &Path, text: &str) -> String {
        let mut text = text.to_string();
        for (from, to) in [
            (job.join("page"), "/page"),
            (job.join("target"), "/target"),
            (job.to_path_buf(), "/build"),
            (self.config.sdk.clone(), "/vy-sdk"),
            (self.config.toolchain.sysroot.clone(), "/rust"),
            (self.config.work.clone(), "/work"),
        ] {
            text = text.replace(&*from.to_string_lossy(), to);
        }
        text
    }

    fn build_in(&self, job: &Path, request: &Request) -> Result<Built, String> {
        let files = &request.files;
        let page = job.join("page");
        for d in ["page/src", "target", "home", "tmp", "out"] {
            std::fs::create_dir_all(job.join(d)).map_err(|e| format!("making the build: {e}"))?;
        }
        crate::write_crate(&page, files, &self.config.sdk)
            .map_err(|e| format!("making the build: {e}"))?;
        if let Some((uid, gid)) = self.sandbox.uid {
            chown_all(job, uid, gid)?;
        }

        let mut flags = Vec::new();
        for (from, to) in [
            (page.clone(), "/page"),
            (self.config.sdk.clone(), "/vy-sdk"),
            (self.config.toolchain.sysroot.clone(), "/rust"),
            (job.join("home"), "/home"),
        ] {
            flags.push(format!("--remap-path-prefix={}={to}", from.display()));
        }
        let mut cargo = Command::new(self.config.toolchain.cargo());
        cargo
            .args([
                "build",
                "--release",
                "--offline",
                "--frozen",
                "--target",
                TARGET,
            ])
            .current_dir(&page)
            .env_clear()
            .env(
                "PATH",
                format!(
                    "{}:/usr/bin:/bin",
                    self.config.toolchain.sysroot.join("bin").display()
                ),
            )
            .env("HOME", job.join("home"))
            .env("CARGO_HOME", job.join("home"))
            .env("CARGO_TARGET_DIR", job.join("target"))
            .env("TMPDIR", job.join("tmp"))
            .env("RUSTC", self.config.toolchain.rustc())
            .env("CARGO_TERM_COLOR", "never")
            .env("CARGO_INCREMENTAL", "0")
            .env("CARGO_BUILD_JOBS", "2")
            .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\u{1f}"));
        let run = self.sandbox.run(cargo, job, &self.config.compile)?;
        let mut log = run.output.clone();
        if let Some(why) = &run.stopped {
            log.push_str(&format!("{why}\n"));
        }
        // cargo names the signal that stopped rustc by its number alone.
        let limits = &self.config.compile;
        for (signal, why) in [
            (
                libc::SIGXCPU,
                format!("the processor time limit ({} s)", limits.cpu_seconds),
            ),
            (
                libc::SIGXFSZ,
                format!("the file size limit ({} MiB)", limits.file_size >> 20),
            ),
        ] {
            if log.contains(&format!("(signal: {signal})")) {
                log.push_str(&format!("stopped: the compiler reached {why}\n"));
            }
        }
        if !run.ok() {
            log.push_str(&format!("error: the build failed ({})\n", status_of(&run)));
            return Ok(Built {
                log,
                ..Built::default()
            });
        }
        self.sandbox.kill_all();
        let wasm = job
            .join("target")
            .join(TARGET)
            .join("release")
            .join(format!("{CRATE}.wasm"));
        let module = read_output(job, &wasm, MAX_MODULE_BYTES)?;
        log.push_str(&format!("module: {} bytes\n", module.len()));

        let p = &request.preview;
        let mut check = Command::new(&self.config.helper);
        check
            .arg("check")
            .arg(&page)
            .arg(&wasm)
            .arg(job.join("out"))
            .args(["--size", &format!("{}x{}", p.width, p.height)])
            .args(["--frames", &p.frames.to_string()])
            .args(["--grant", &p.grant.join(",")])
            .current_dir(job)
            .env_clear()
            .env("HOME", job.join("home"))
            .env("TMPDIR", job.join("tmp"));
        // Nothing the compiler left can stand for the check's verdict.
        let _ = std::fs::remove_file(job.join("out").join(VERDICT));
        let run = self.sandbox.run(check, job, &self.config.check)?;
        self.sandbox.kill_all();
        // The verdict is a file of its own in `out/`, read as every output
        // is, never a line picked out of what the check printed.
        let checked = read_output(job, &job.join("out").join(VERDICT), 64 * 1024)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .map(|v| Checked {
                abi_ok: v["abi_ok"] == true,
                abi: v["abi"].as_str().unwrap_or_default().to_string(),
                draft_ok: v["draft_ok"] == true,
                frames: v["frames"].as_str().unwrap_or_default().to_string(),
            });
        let checked = match checked {
            Some(c) => c,
            None => {
                let why = run
                    .stopped
                    .clone()
                    .unwrap_or_else(|| format!("it ended with {}", status_of(&run)));
                log.push_str(&format!(
                    "error: the check did not finish: {why}\n{}",
                    tail(&run.output, 4096)
                ));
                return Ok(Built {
                    log,
                    module: Some(module),
                    ..Built::default()
                });
            }
        };
        let preview =
            read_output(job, &job.join("out").join("preview.png"), MAX_PREVIEW_BYTES).ok();
        Ok(Built {
            ok: checked.abi_ok && checked.draft_ok,
            log,
            abi: checked.abi,
            frames: checked.frames,
            module: Some(module),
            preview,
            ..Built::default()
        })
    }
}

/// The last `most` bytes of `text`, on a character's boundary.
fn tail(text: &str, most: usize) -> &str {
    let mut cut = text.len().saturating_sub(most);
    while !text.is_char_boundary(cut) {
        cut += 1;
    }
    &text[cut..]
}

/// How a run ended, in words.
fn status_of(run: &Run) -> String {
    use std::os::unix::process::ExitStatusExt;
    match run.status {
        Some(s) => match (s.code(), s.signal()) {
            (Some(c), _) => format!("exit code {c}"),
            (None, Some(libc::SIGXCPU)) => "stopped: the processor time limit".into(),
            (None, Some(libc::SIGXFSZ)) => "stopped: the file size limit".into(),
            (None, Some(sig)) => format!("signal {sig}"),
            (None, None) => "no exit code".into(),
        },
        None => "not waited for".into(),
    }
}

/// Give `dir` and everything under it to `uid`, without following a link.
fn chown_all(dir: &Path, uid: u32, gid: u32) -> Result<(), String> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        std::os::unix::fs::lchown(&d, Some(uid), Some(gid))
            .map_err(|e| format!("{}: {e}", d.display()))?;
        if std::fs::symlink_metadata(&d).is_ok_and(|m| m.is_dir()) {
            for e in std::fs::read_dir(&d).map_err(|e| e.to_string())?.flatten() {
                stack.push(e.path());
            }
        }
    }
    Ok(())
}

/// The bytes of `path`, a file a build wrote in `job`, at most `most`:
/// after every process of the build is gone, so nothing changes under it;
/// a link is not followed, and a path that leads out of `job` is refused.
fn read_output(job: &Path, path: &Path, most: usize) -> Result<Vec<u8>, String> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let no = |why: &str| {
        format!(
            "{}: {why}",
            path.file_name().unwrap_or_default().to_string_lossy()
        )
    };
    let real = path.canonicalize().map_err(|_| no("not there"))?;
    let job = job.canonicalize().map_err(|_| no("not there"))?;
    if !real.starts_with(&job) {
        return Err(no("not the build's own"));
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&real)
        .map_err(|_| no("not a file"))?;
    let meta = file.metadata().map_err(|_| no("not a file"))?;
    if !meta.is_file() {
        return Err(no("not a file"));
    }
    if meta.len() > most as u64 {
        return Err(no(&format!("{} bytes, more than {most}", meta.len())));
    }
    let mut bytes = Vec::new();
    file.take(most as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| no("could not be read"))?;
    Ok(bytes)
}

/// Prove each layer of the sandbox with `vy-bygg probe` in a child that
/// has it.
fn prove(config: &Config, sandbox: &mut Sandbox) -> Layers {
    let dir = config.work.join("probe");
    let _ = std::fs::remove_dir_all(&dir);
    let made = std::fs::create_dir_all(&dir);
    let probe =
        |sandbox: &Sandbox, read: &[PathBuf], write: &[PathBuf]| -> Result<String, String> {
            let mut c = Command::new(&config.helper);
            c.arg("probe").env_clear().current_dir(&dir);
            for r in read {
                c.arg("--read").arg(r);
            }
            for w in write {
                c.arg("--write").arg(w);
            }
            let run = sandbox.run(c, &dir, &Limits::check())?;
            if !run.ok() {
                return Err(format!("the probe failed: {}", tail(&run.output, 512)));
            }
            Ok(run.output)
        };
    let seccomp = made
        .map_err(|e| e.to_string())
        .and_then(|()| probe(sandbox, &[], &[]))
        .and_then(|out| {
            if out.contains("socket inet: denied (1)\n")
                && out.contains("socket inet6: denied (1)\n")
            {
                Ok(())
            } else {
                Err(format!("a socket was not refused: {out}"))
            }
        });
    // landlock: a file outside the rules cannot be read, one inside can be
    // written, one outside cannot.
    let landlock = sandbox::landlock_abi().and_then(|abi| {
        let outside = config.work.join("outside");
        std::fs::write(&outside, b"x").map_err(|e| e.to_string())?;
        let mut s = sandbox.clone();
        s.landlock = Some(abi);
        s.read_dirs = sandbox::system_dirs();
        s.read_files = sandbox::system_files();
        s.read_files.push(config.helper.clone());
        let out = probe(
            &s,
            std::slice::from_ref(&outside),
            &[dir.join("inside"), config.work.join("outside2")],
        )?;
        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_file(config.work.join("outside2"));
        let want = [
            format!("read {}: denied (13)\n", outside.display()),
            format!("write {}: allowed\n", dir.join("inside").display()),
            format!(
                "write {}: denied (13)\n",
                config.work.join("outside2").display()
            ),
        ];
        if want.iter().all(|w| out.contains(w.as_str())) {
            Ok(abi)
        } else {
            Err(format!("landlock {abi} did not hold: {out}"))
        }
    });
    // A uid of the build's own: the child has it, and cannot read what
    // only the service may.
    let uid = match config.uid {
        None => Err("none was given".to_string()),
        Some(_) if sandbox::euid() != 0 => {
            Err("the service is not root, and cannot give builds a uid of their own".to_string())
        }
        Some((u, g)) => (|| {
            let secret = config.work.join("secret");
            let _ = std::fs::remove_file(&secret);
            {
                use std::os::unix::fs::OpenOptionsExt;
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&secret)
                    .map_err(|e| e.to_string())?;
                std::io::Write::write_all(&mut f, b"x").map_err(|e| e.to_string())?;
            }
            chown_all(&dir, u, g)?;
            let mut s = sandbox.clone();
            s.uid = Some((u, g));
            let out = probe(&s, std::slice::from_ref(&secret), &[])?;
            let _ = std::fs::remove_file(&secret);
            s.kill_all();
            if out.contains(&format!("uid: {u}\n"))
                && out.contains(&format!("read {}: denied (13)\n", secret.display()))
            {
                Ok((u, g))
            } else {
                Err(format!("the uid did not hold: {out}"))
            }
        })(),
    };
    let _ = std::fs::remove_dir_all(&dir);
    Layers {
        seccomp,
        landlock,
        uid,
    }
}
