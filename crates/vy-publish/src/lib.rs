//! `vy-publish`: turn a draft manifest, a module and resources into a signed
//! package (SPEC-4.4.1), make keys, and inspect packages.
//!
//! The library part is what `vy-serve`'s end-to-end test and future tooling
//! call; `main.rs` is the command line over it.
#![deny(missing_docs)]

mod room;
pub use room::{room_left, said as room_said, Limit, WARN_AT};

use std::fmt;
use std::path::{Path, PathBuf};
use vy_manifest::{
    key_file, mime_for_path, Draft, Error as ManifestError, Hash, Package, PackageError, Problem,
    PublicKey, ResourceInput, SigningKey,
};

/// Why a package could not be built.
#[derive(Debug)]
pub enum BuildError {
    /// The manifest does not describe the inputs; nothing was written.
    Invalid(Vec<Problem>),
    /// Encoding failed.
    Manifest(ManifestError),
    /// A file could not be read or written.
    Io {
        /// The path.
        path: PathBuf,
        /// The error.
        error: std::io::Error,
    },
    /// The package does not read back.
    Package(PackageError),
    /// Entropy was not available.
    Entropy(String),
    /// A frame of the publish-time run used more than the 8 ms budget
    /// (SPEC-13.4.1); `vy-publish build --allow-slow` publishes anyway.
    OverBudget {
        /// Which frame ([`FrameCost::frame`]).
        frame: String,
        /// Fuel it used.
        fuel: u64,
        /// The budget, `vy_runtime::FRAME_BUDGET_FUEL`.
        budget: u64,
    },
    /// The module could not be loaded or started for the publish-time run.
    Run(String),
    /// The page cannot be given the origin of its site ([`set_origin`]).
    Origin(String),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(problems) => {
                write!(f, "manifest does not describe the package:")?;
                for p in problems {
                    write!(f, "\n  {p}")?;
                }
                Ok(())
            }
            Self::Manifest(e) => write!(f, "{e}"),
            Self::Io { path, error } => write!(f, "{}: {error}", path.display()),
            Self::Package(e) => write!(f, "{e}"),
            Self::Entropy(e) => write!(f, "no entropy for key generation: {e}"),
            Self::OverBudget {
                frame,
                fuel,
                budget,
            } => write!(
                f,
                "{frame} used {fuel} fuel ({:.1} ms of logical time), over the budget of {budget} ({} ms, SPEC-13.4.1); --allow-slow publishes it anyway",
                *fuel as f64 / vy_runtime::FUEL_PER_MS as f64,
                budget / vy_runtime::FUEL_PER_MS
            ),
            Self::Run(e) => write!(f, "the module does not run: {e}"),
            Self::Origin(e) => write!(f, "--origin: {e}"),
        }
    }
}

impl std::error::Error for BuildError {}

impl From<ManifestError> for BuildError {
    fn from(e: ManifestError) -> Self {
        Self::Manifest(e)
    }
}

fn io_err(path: &Path, error: std::io::Error) -> BuildError {
    BuildError::Io {
        path: path.to_path_buf(),
        error,
    }
}

/// What starts the block a page keeps the origin of its site in.
pub const ORIGIN_MARKER: &[u8] = b"VY-SITE-ORIGIN ";
/// Length of the block, marker included.
pub const ORIGIN_LEN: usize = 128;

/// Fit a page to the site it is published on. A page is not told where it
/// was fetched from, and may only reach the origins its manifest names
/// (SPEC-5.2.8), so a page that talks to its own server carries its
/// site's origin with it: in a block of [`ORIGIN_LEN`] bytes in its
/// module that starts with [`ORIGIN_MARKER`], and as the one origin of
/// its `net` request, which a client then grants without asking
/// (SPEC-8.2.3).
///
/// `origin` is written over what follows the marker, padded with spaces,
/// so the module keeps its size and layout, and replaces whatever origins
/// the draft named. The block must be in the module exactly once and the
/// draft must ask for `net`: a page without them is not one that talks to
/// its server, and giving it an origin is a mistake.
pub fn set_origin(draft: &mut Draft, module: &mut [u8], origin: &str) -> Result<(), BuildError> {
    let Some(net) = draft.capabilities.net.as_mut() else {
        return Err(BuildError::Origin(
            "the manifest does not ask for net".into(),
        ));
    };
    write_origin(module, origin)?;
    net.origins = vec![origin.to_string()];
    Ok(())
}

/// Whether the module keeps its site's origin in a block ([`set_origin`]).
pub fn has_origin_block(module: &[u8]) -> bool {
    module
        .windows(ORIGIN_MARKER.len())
        .any(|w| w == ORIGIN_MARKER)
}

/// An origin a page may be given while it is made: what the manifest of one
/// that talks to its server says.
const ANY_ORIGIN: &str = "http://localhost:8080";

/// Whether the server the page is published on can write its own address in
/// it ([`set_origin`]), as `vy-dev host` does when it starts: `Err`,
/// with what to change, when it cannot. The page would build and run on this
/// computer without, and only that server would refuse it. A page without
/// the block does not talk to its server, and there is nothing to ask of it.
pub fn asks_its_server(draft: &Draft, module: &[u8]) -> Result<(), String> {
    if !has_origin_block(module) {
        return Ok(());
    }
    let marker = String::from_utf8_lossy(ORIGIN_MARKER);
    let marker = marker.trim();
    if draft.capabilities.net.is_none() {
        return Err(format!(
            "the page keeps its server's address ({marker}) and manifest.json does not ask for \
             net; add \"net\": {{\"origins\": [\"{ANY_ORIGIN}\"]}} to its capabilities, and the \
             server writes its own address there"
        ));
    }
    let told = |why: String| {
        format!(
            "the page keeps its server's address ({marker}), and a server could not write its \
             own there: {why}. The block is {marker}, a space, an address and spaces, {} bytes \
             in all, once in the page",
            ORIGIN_LEN
        )
    };
    set_origin(&mut draft.clone(), &mut module.to_vec(), ANY_ORIGIN)
        .map_err(|e| told(e.to_string()))
}

/// `origin` into the module's one block.
fn write_origin(module: &mut [u8], origin: &str) -> Result<(), BuildError> {
    let bad = |why: String| Err(BuildError::Origin(why));
    if vy_runtime::origin_of(origin).as_deref() != Some(origin) {
        return bad(format!(
            "{origin:?} is not an origin: https://<host>[:port], or http:// to localhost, in lower case and with nothing after it"
        ));
    }
    let room = ORIGIN_LEN - ORIGIN_MARKER.len();
    if origin.len() > room || origin.bytes().any(|b| !(0x21..0x7f).contains(&b)) {
        return bad(format!("{origin:?} does not fit the origin block"));
    }
    let at: Vec<usize> = module
        .windows(ORIGIN_MARKER.len())
        .enumerate()
        .filter(|(_, w)| *w == ORIGIN_MARKER)
        .map(|(i, _)| i)
        .collect();
    let [start] = at[..] else {
        return bad(format!(
            "the module's origin block occurs {} times, not once",
            at.len()
        ));
    };
    let block = start + ORIGIN_MARKER.len();
    let Some(bytes) = module.get_mut(block..block + room) else {
        return bad("the module's origin block is cut short".into());
    };
    // An address and spaces, or it is a text that only names the marker, and
    // what comes after it would be written over.
    let address = bytes.iter().take_while(|&&b| b != b' ').count();
    if !bytes[..address].is_ascii() || bytes[address..].iter().any(|&b| b != b' ') {
        return bad(format!(
            "other text stands in the module's origin block, which is {ORIGIN_LEN} bytes: the \
             marker, an address and spaces"
        ));
    }
    bytes.fill(b' ');
    bytes[..origin.len()].copy_from_slice(origin.as_bytes());
    Ok(())
}

/// A package that is built already, signed anew with `key` for the site it
/// is served from: a page that talks to its own server is fitted to
/// `origin` as [`set_origin`] does it, any other is as it was. For a server
/// whose address and key are known only where it runs (`vy-dev host`).
pub fn sign_again(
    mut package: Package,
    origin: &str,
    key: &SigningKey,
) -> Result<Package, BuildError> {
    if has_origin_block(&package.module) {
        let Some(net) = package.manifest.capabilities.net.as_mut() else {
            return Err(BuildError::Origin(
                "the manifest does not ask for net".into(),
            ));
        };
        write_origin(&mut package.module, origin)?;
        net.origins = vec![origin.to_string()];
        package.manifest.module.hash = Hash::of(&package.module);
    }
    package.manifest.sign(key);
    let problems = package.validate();
    if !problems.is_empty() {
        return Err(BuildError::Invalid(problems));
    }
    Ok(package)
}

/// Fill the draft, sign it with `key` and check the result against the
/// bytes. The package is returned only when [`Package::validate`] has
/// nothing to say.
pub fn build(
    draft: &Draft,
    module: Vec<u8>,
    resources: Vec<ResourceInput>,
    key: &SigningKey,
) -> Result<Package, BuildError> {
    let mut manifest = draft.finish(&module, &resources);
    manifest.sign(key);
    let package = Package {
        manifest,
        module,
        resources: resources.into_iter().map(|r| r.bytes).collect(),
    };
    let problems = package.validate();
    if !problems.is_empty() {
        return Err(BuildError::Invalid(problems));
    }
    Ok(package)
}

/// Read the resources a draft names, relative to the draft file's
/// directory ([`Draft::load_resources`]), followed by `extra` paths taken
/// as they are.
pub fn load_resources(
    draft_path: &Path,
    draft: &Draft,
    extra: &[PathBuf],
) -> Result<Vec<ResourceInput>, BuildError> {
    let base = draft_path.parent().unwrap_or(Path::new("."));
    let mut out = draft.load_resources(base)?;
    for path in extra {
        let bytes = std::fs::read(path).map_err(|e| io_err(path, e))?;
        out.push(ResourceInput {
            mime: mime_for_path(&path.to_string_lossy()).to_string(),
            bytes,
            size_hint: None,
        });
    }
    Ok(out)
}

/// A fresh Ed25519 key from OS entropy.
pub fn keygen() -> Result<SigningKey, BuildError> {
    let mut seed = [0u8; 32];
    getrandom::getrandom(&mut seed).map_err(|e| BuildError::Entropy(e.to_string()))?;
    Ok(SigningKey::from_seed(&seed))
}

/// Write the 32-byte seed to `path` (owner-only on Unix) and the public key
/// in `vy-key` text form to `<path>.pub`. Refuses to overwrite.
pub fn write_key(path: &Path, key: &SigningKey) -> Result<PathBuf, BuildError> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(path).map_err(|e| io_err(path, e))?;
    f.write_all(&key.seed()).map_err(|e| io_err(path, e))?;
    let pub_path = public_key_path(path);
    std::fs::write(&pub_path, key_file(&[key.public()])).map_err(|e| io_err(&pub_path, e))?;
    Ok(pub_path)
}

/// `<path>.pub`.
pub fn public_key_path(key_path: &Path) -> PathBuf {
    let mut s = key_path.as_os_str().to_os_string();
    s.push(".pub");
    PathBuf::from(s)
}

/// Read a seed file written by [`write_key`].
pub fn read_key(path: &Path) -> Result<SigningKey, BuildError> {
    let bytes = std::fs::read(path).map_err(|e| io_err(path, e))?;
    let seed: [u8; 32] = bytes.as_slice().try_into().map_err(|_| {
        io_err(
            path,
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("expected a 32-byte seed, found {} bytes", bytes.len()),
            ),
        )
    })?;
    Ok(SigningKey::from_seed(&seed))
}

/// What `inspect` found.
#[derive(Debug)]
pub struct Inspection {
    /// The package, hashes verified.
    pub package: Package,
    /// Compressed size.
    pub compressed_bytes: usize,
    /// Signature status against the key given, if any.
    pub signature: SignatureStatus,
}

/// Signature status of an inspected package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureStatus {
    /// No public key was given; the signature could not be checked.
    NotChecked,
    /// Verifies with the key given.
    Valid,
    /// Does not verify with the key given.
    Invalid,
}

/// Unpack and validate; verify the signature when a key is given.
pub fn inspect(bytes: &[u8], public_key: Option<&PublicKey>) -> Result<Inspection, BuildError> {
    let package = Package::unpack(bytes).map_err(BuildError::Package)?;
    let signature = match public_key {
        None => SignatureStatus::NotChecked,
        Some(k) if package.manifest.verify(k).is_some() => SignatureStatus::Valid,
        Some(_) => SignatureStatus::Invalid,
    };
    Ok(Inspection {
        package,
        compressed_bytes: bytes.len(),
        signature,
    })
}

/// One frame of the publish-time run and what it cost (SPEC-13.4.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameCost {
    /// Which frame: its number and what came before it.
    pub frame: String,
    /// Fuel it consumed, host work included (`vy_runtime::FrameStats::fuel`).
    pub fuel: u64,
    /// The page's memory after it, in wasm pages of 64 KiB.
    pub memory_pages: u64,
    /// Its living models after it.
    pub models: u32,
    /// Their bytes, as SPEC-D.4.4 counts them.
    pub model_bytes: u64,
}

/// The most lines [`try_frames`] gives of what went wrong.
pub const MOST_SAID: usize = 8;

/// The window of the publish-time run, then the one it is resized to.
const CHECK_WINDOW: (u32, u32, f32) = (800, 600, 1.0);
const CHECK_RESIZE: (u32, u32, f32) = (1280, 800, 2.0);
/// Frames an animating page gets after the scripted steps.
const CHECK_EXTRA_FRAMES: usize = 5;

/// Run the package's module headless the way a client starts it, and
/// return what each frame cost (SPEC-13.4.1): `vy_init` at 800 × 600, the
/// first frame, a resize to 1280 × 800 at scale 2, a pointer move, press
/// and release at (400, 300), Enter pressed and released and a scroll of
/// 120 px, each followed by the
/// frame it asks for, and up to five more frames while the page animates.
/// Fuel is machine-independent (`vy_runtime::FUEL_PER_MS`), so the
/// verdict is the same on every machine. Returns
/// [`BuildError::OverBudget`] for the first frame over
/// `vy_runtime::FRAME_BUDGET_FUEL` (8 ms of logical time), and
/// [`BuildError::Run`] when the module does not load or start.
pub fn check_frames(package: &Package) -> Result<Vec<FrameCost>, BuildError> {
    try_frames(package).map(|(costs, _)| costs)
}

/// [`check_frames`], and what went wrong while the page drew: each error
/// the page logged, and each drawing the host refused, once, in their
/// order and at most [`MOST_SAID`] of them. The SDK ends a frame at its
/// first error, so a picture that looks whole can lack all that comes
/// after it. What the page logged before its first frame is not among
/// them, nor what it was denied for want of a capability: this run grants
/// none.
pub fn try_frames(package: &Package) -> Result<(Vec<FrameCost>, Vec<String>), BuildError> {
    use vy_abi::{event, key};
    let manifest = &package.manifest;
    let resources = package
        .resources
        .iter()
        .zip(&manifest.resources)
        .map(|(bytes, r)| vy_runtime::Resource {
            bytes: bytes.clone(),
            pixels: vy_runtime::Resource::declared(&r.mime, r.w, r.h),
        })
        .collect();
    let options = vy_runtime::Options {
        // The module is held to the version its draft declares
        // (SPEC-4.3.4): a page that draws a sprite says "1.1".
        abi_minor: manifest.abi.minor,
        memory_max_pages: manifest.memory_max,
        resources,
        ..vy_runtime::Options::default()
    };
    let run = |e: vy_runtime::Error| BuildError::Run(e.to_string());
    let mut rt = vy_runtime::Runtime::load(&package.module, &manifest.module.hash.0, options)
        .map_err(run)?;
    let (w, h, s) = CHECK_WINDOW;
    rt.init(w, h, s).map_err(run)?;
    let before = rt.logs().len();
    let mut costs: Vec<FrameCost> = Vec::new();
    let mut frame = |rt: &mut vy_runtime::Runtime, after: &str| -> Result<bool, BuildError> {
        if !rt.wants_frame() {
            return Ok(false);
        }
        let n = costs.len() + 1;
        let fuel = match rt.frame() {
            Ok(_) => rt.last_frame().fuel,
            // Stopped at the hard limit: at least that much.
            Err(vy_runtime::Error::OverBudget { .. }) => vy_runtime::CALL_HARD_LIMIT_FUEL,
            Err(e) => return Err(run(e)),
        };
        let cost = FrameCost {
            frame: format!("frame {n} ({after})"),
            fuel,
            memory_pages: rt.memory_pages(),
            models: rt.models().0,
            model_bytes: rt.models().1,
        };
        if fuel > vy_runtime::FRAME_BUDGET_FUEL {
            return Err(BuildError::OverBudget {
                frame: cost.frame,
                fuel,
                budget: vy_runtime::FRAME_BUDGET_FUEL,
            });
        }
        costs.push(cost);
        Ok(true)
    };
    frame(&mut rt, &format!("first, {w} × {h} at scale {s}"))?;
    let (w, h, s) = CHECK_RESIZE;
    rt.resize(w, h, s).map_err(run)?;
    frame(
        &mut rt,
        &format!("after a resize to {w} × {h} at scale {s}"),
    )?;
    // SPEC-A.2.1: coordinates × 100, the primary button, no modifiers.
    let steps = [
        ("a pointer move", event::POINTER_MOVE, 40_000, 30_000, 0),
        ("a pointer press", event::POINTER_DOWN, 40_000, 30_000, 1),
        ("a pointer release", event::POINTER_UP, 40_000, 30_000, 1),
        ("a key press", event::KEY_DOWN, key::ENTER, 0, 0),
        ("a key release", event::KEY_UP, key::ENTER, 0, 0),
        ("a scroll", event::SCROLL, 0, 12_000, 0),
    ];
    for (what, kind, a, b, c) in steps {
        rt.event(kind, a, b, c, 0).map_err(run)?;
        frame(&mut rt, &format!("after {what}"))?;
    }
    for _ in 0..CHECK_EXTRA_FRAMES {
        if !frame(&mut rt, "animating")? {
            break;
        }
    }
    let mut said: Vec<String> = Vec::new();
    for entry in rt.logs().iter().skip(before) {
        let wrong = match entry.source {
            vy_runtime::LogSource::Module => {
                entry.level >= vy_abi::level::ERROR && entry.message != "E_DENIED"
            }
            vy_runtime::LogSource::Host => {
                entry.level >= vy_abi::level::WARN
                    && ["dl_", "m3_"].iter().any(|p| entry.message.starts_with(p))
            }
        };
        // Its own words, on one line of the terminal and no more.
        let line: String = entry
            .message
            .chars()
            .filter(|c| !c.is_control())
            .take(160)
            .collect();
        if wrong && said.len() < MOST_SAID && !said.contains(&line) {
            said.push(line);
        }
    }
    Ok((costs, said))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vy_manifest::Hash;

    const SEED: [u8; 32] = [
        0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c,
        0xc4, 0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae,
        0x7f, 0x60,
    ];

    fn module() -> Vec<u8> {
        wat::parse_str(
            r#"(module (memory (export "memory") 2)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap()
    }

    fn draft() -> Draft {
        Draft::from_json(include_str!("../../../conformance/manifests/hello.json")).unwrap()
    }

    /// SPEC-4.4.1, SPEC-7.4.1: build fills hashes, signs, and the package
    /// reads back with a valid signature.
    #[test]
    fn build_signs_and_roundtrips() {
        let key = SigningKey::from_seed(&SEED);
        let wasm = module();
        let p = build(&draft(), wasm.clone(), vec![], &key).unwrap();
        assert_eq!(p.manifest.module.hash, Hash::of(&wasm));
        assert!(p.manifest.verify(&key.public()).is_some());
        let bytes = p.pack().unwrap();
        let i = inspect(&bytes, Some(&key.public())).unwrap();
        assert_eq!(i.signature, SignatureStatus::Valid);
        assert_eq!(i.package, p);
        let other = SigningKey::from_seed(&[1u8; 32]);
        assert_eq!(
            inspect(&bytes, Some(&other.public())).unwrap().signature,
            SignatureStatus::Invalid
        );
        assert_eq!(
            inspect(&bytes, None).unwrap().signature,
            SignatureStatus::NotChecked
        );
    }

    /// A draft whose memory_max cannot hold the module is refused before
    /// anything is written (SPEC-8.1.3).
    #[test]
    fn build_refuses_inconsistent_input() {
        let key = SigningKey::from_seed(&SEED);
        let mut d = draft();
        d.memory_max = 1;
        assert!(matches!(
            build(&d, module(), vec![], &key),
            Err(BuildError::Invalid(p)) if p.iter().any(|p| matches!(p, Problem::MemoryMaxBelowInitial { .. }))
        ));
    }

    /// Keys: seed file round-trips, the .pub file is the vy-key text form.
    #[test]
    fn key_files_roundtrip() {
        let dir = std::env::temp_dir().join(format!("vy-publish-key-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dev.key");
        let key = keygen().unwrap();
        let pub_path = write_key(&path, &key).unwrap();
        assert_eq!(pub_path, dir.join("dev.key.pub"));
        assert_eq!(read_key(&path).unwrap().seed(), key.seed());
        let text = std::fs::read_to_string(&pub_path).unwrap();
        assert_eq!(
            vy_manifest::parse_key_file(&text).unwrap(),
            vec![key.public()]
        );
        assert!(write_key(&path, &key).is_err(), "never overwrites a key");
        assert_ne!(keygen().unwrap().seed(), key.seed());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A module whose frames cost almost nothing until the window is wider
    /// than 1 000 px, when each frame loops `iterations` times.
    fn slow_after_resize(iterations: u32) -> Vec<u8> {
        wat::parse_str(format!(
            r#"(module (memory (export "memory") 2)
                (global $w (mut i32) (i32.const 0))
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                    (global.set $w (local.get 1)) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32)
                    (local $i i32)
                    (if (i32.gt_s (global.get $w) (i32.const 1000)) (then
                        (loop $spin
                            (local.set $i (i32.add (local.get $i) (i32.const 1)))
                            (br_if $spin (i32.lt_u (local.get $i) (i32.const {iterations}))))))
                    i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32) (global.set $w (local.get 0)))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
        ))
        .unwrap()
    }

    /// SPEC-13.4.1: the publish-time run measures every frame in fuel; a
    /// module under the budget passes with the cost of each frame, one over
    /// it is refused with the frame named and its fuel.
    #[test]
    fn check_frames_names_the_slow_frame() {
        let key = SigningKey::from_seed(&SEED);
        let fast = build(&draft(), module(), vec![], &key).unwrap();
        let costs = check_frames(&fast).unwrap();
        assert_eq!(costs.len(), 2, "first frame and the resize: {costs:?}");
        assert!(costs.iter().all(|c| c.fuel < vy_runtime::FRAME_BUDGET_FUEL));

        let slow = build(&draft(), slow_after_resize(5_000_000), vec![], &key).unwrap();
        match check_frames(&slow) {
            Err(BuildError::OverBudget {
                frame,
                fuel,
                budget,
            }) => {
                assert_eq!(frame, "frame 2 (after a resize to 1280 × 800 at scale 2)");
                assert!(fuel > budget && budget == vy_runtime::FRAME_BUDGET_FUEL);
            }
            other => panic!("{other:?}"),
        }
        // Under the budget after the resize too: passes.
        let mild = build(&draft(), slow_after_resize(1_000), vec![], &key).unwrap();
        assert_eq!(check_frames(&mild).unwrap().len(), 2);
    }

    /// What the page logged as an error and what the host refused to draw
    /// come with the costs, each once; a warning of the page's own does not.
    #[test]
    fn the_trial_run_tells_what_went_wrong() {
        let key = SigningKey::from_seed(&SEED);
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
                (import "vy" "dl_clip_pop" (func $pop (result i32)))
                (import "vy" "dl_begin" (func $begin (result i32)))
                (import "vy" "dl_end" (func $end (result i32)))
                (memory (export "memory") 2)
                (data (i32.const 0) "it\0abroke")
                (data (i32.const 16) "only a warning")
                (data (i32.const 32) "E_DENIED")
                (data (i32.const 48) "at start")
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                    (drop (call $log (i32.const 3) (i32.const 48) (i32.const 8)))
                    i32.const 0)
                (func (export "vy_frame") (param i32) (result i32)
                    (drop (call $begin))
                    (drop (call $pop))
                    (drop (call $log (i32.const 2) (i32.const 16) (i32.const 14)))
                    (drop (call $log (i32.const 3) (i32.const 0) (i32.const 8)))
                    (drop (call $log (i32.const 3) (i32.const 32) (i32.const 8)))
                    (call $end))
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        let broken = build(&draft(), wasm, vec![], &key).unwrap();
        let (costs, said) = try_frames(&broken).unwrap();
        assert_eq!(costs.len(), 2);
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].starts_with("dl_clip_pop: "), "{said:?}");
        assert_eq!(said[1], "itbroke");
        let fine = build(&draft(), module(), vec![], &key).unwrap();
        assert!(try_frames(&fine).unwrap().1.is_empty());
    }

    /// SPEC-9.3.9: a module just under the client's limit is warned of with
    /// the functions to blame, and the numbers are those the client counts.
    #[test]
    fn room_left_is_what_the_client_counts() {
        let key = SigningKey::from_seed(&SEED);
        let branchy = |n: usize| {
            wat::parse_str(format!(
                r#"(module (memory (export "memory") 2)
                (func $many (param i32) {})
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
                "(if (local.get 0) (then nop))".repeat(n)
            ))
            .unwrap()
        };
        let most = vy_runtime::compile_limit::MAX_FUNCTION_BRANCHES as usize;
        let near = build(&draft(), branchy(most), vec![], &key).unwrap();
        let (costs, _) = try_frames(&near).unwrap();
        let limits = room_left(&near, &costs);
        let of = |what: &str| limits.iter().find(|l| l.what == what).unwrap();
        assert_eq!(of("branches in one function").used, most as u64);
        assert_eq!(of("branches").used, most as u64);
        assert_eq!(of("module").used, near.module.len() as u64);
        assert_eq!(of("memory").used, 2);
        assert_eq!(
            of("frame").used,
            costs.iter().map(|c| c.fuel).max().unwrap()
        );
        assert!(!limits.iter().any(|l| l.what.contains("models")));
        let said = room_said(&limits);
        let warned: Vec<&String> = said.iter().filter(|l| l.starts_with("warning: ")).collect();
        assert_eq!(warned.len(), 1, "{said:?}");
        assert!(warned[0].contains("branches in one function 4096 of 4096 (100 %)"));
        assert!(warned[0].contains("many 4096"), "{warned:?}");
        // One more, and the client refuses the page.
        let over = build(&draft(), branchy(most + 1), vec![], &key).unwrap();
        assert!(matches!(try_frames(&over), Err(BuildError::Run(_))));
        assert!(room_left(&over, &[])
            .iter()
            .any(|l| l.what == "branches in one function" && l.percent() == 101));
    }

    /// SPEC-4.3.4: the build's check refuses a package whose module
    /// imports what a later minor version added than its draft declares,
    /// and names the import and both versions, so the author knows what to
    /// write in the draft; with `"abi": "1.1"` the same module builds and
    /// runs, and a module of 1.0 imports does under either.
    #[test]
    fn spec_4_3_4_build_refuses_a_module_newer_than_its_draft() {
        let key = SigningKey::from_seed(&SEED);
        let sprite = wat::parse_str(
            r#"(module
                (import "vy" "dl_sprite"
                    (func (param f32 f32 f32 f32 i32 i32 i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 2)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        let declaring = |abi: &str| {
            let json = include_str!("../../../conformance/manifests/hello.json");
            assert!(json.contains(r#""abi": "1.0""#));
            Draft::from_json(&json.replace(r#""abi": "1.0""#, &format!(r#""abi": "{abi}""#)))
                .unwrap()
        };
        // The package itself is well formed either way: it is what the
        // module does that the draft has wrong.
        let old = build(&declaring("1.0"), sprite.clone(), vec![], &key).unwrap();
        match check_frames(&old) {
            Err(BuildError::Run(why)) => assert!(
                why.contains(
                    "import vy::dl_sprite is ABI 1.1 but the manifest declares 1.0 (SPEC-4.3.4)"
                ),
                "{why}"
            ),
            other => panic!("{other:?}"),
        }
        let new = build(&declaring("1.1"), sprite, vec![], &key).unwrap();
        assert_eq!(new.manifest.abi.to_string(), "1.1");
        assert!(check_frames(&new).is_ok());
        for abi in ["1.0", "1.1"] {
            let plain = build(&declaring(abi), module(), vec![], &key).unwrap();
            assert!(check_frames(&plain).is_ok(), "{abi}");
        }
    }

    /// What stands before the first origin block in [`with_block`].
    const LEAD: &[u8] = b"\0asm....";

    /// The origin block as a page has it, somewhere in a module's bytes.
    fn with_block(times: usize) -> Vec<u8> {
        let mut block = [b' '; ORIGIN_LEN];
        let written = b"VY-SITE-ORIGIN http://localhost:8080";
        block[..written.len()].copy_from_slice(written);
        let mut bytes = LEAD.to_vec();
        for _ in 0..times {
            bytes.extend_from_slice(&block);
            bytes.extend_from_slice(b"code");
        }
        bytes
    }

    fn net_draft() -> Draft {
        Draft::from_json(
            r#"{"abi": "1.0", "name": "n", "summary": "s", "lang": "sv", "memory_max": 16,
                "published": "2026-12-05",
                "capabilities": {"net": {"origins": ["http://localhost:8080", "https://old.example"]}}}"#,
        )
        .unwrap()
    }

    #[test]
    fn a_page_is_fitted_to_its_site_by_its_origin_block_and_its_net_request() {
        let mut module = with_block(1);
        let before = module.clone();
        let mut d = net_draft();
        set_origin(&mut d, &mut module, "https://vy.example").unwrap();
        // The module is as long as it was and differs only in the block.
        assert_eq!(module.len(), before.len());
        let lead = LEAD.len();
        let at = lead + ORIGIN_MARKER.len();
        assert_eq!(&module[..at], &before[..at]);
        assert_eq!(&module[lead + ORIGIN_LEN..], &before[lead + ORIGIN_LEN..]);
        let block = std::str::from_utf8(&module[lead..lead + ORIGIN_LEN]).unwrap();
        assert_eq!(block.trim_end(), "VY-SITE-ORIGIN https://vy.example");
        assert_eq!(block.len(), ORIGIN_LEN);
        // The one origin the page may reach is its own, so it is granted
        // without asking (SPEC-8.2.3).
        assert_eq!(
            d.capabilities.net.as_ref().unwrap().origins,
            ["https://vy.example"]
        );
        // A shorter origin over a longer one leaves nothing of the longer.
        set_origin(&mut d, &mut module, "http://localhost:9").unwrap();
        let block = std::str::from_utf8(&module[lead..lead + ORIGIN_LEN]).unwrap();
        assert_eq!(block.trim_end(), "VY-SITE-ORIGIN http://localhost:9");
    }

    /// A text that names the marker, or a block that is shorter than it
    /// says, is left as it is: what stands after it is the page's own.
    #[test]
    fn no_origin_is_written_over_other_text() {
        let room = ORIGIN_LEN - ORIGIN_MARKER.len();
        for after in [
            "is where the site is written",
            "http://localhost:8080   code",
        ] {
            let mut module = format!("\0asm VY-SITE-ORIGIN {after:<room$}").into_bytes();
            let before = module.clone();
            let why = set_origin(&mut net_draft(), &mut module, "https://vy.example").unwrap_err();
            assert!(why.to_string().contains("other text"), "{why}");
            assert_eq!(module, before);
        }
    }

    /// What the server a page is published on would refuse, the build does.
    #[test]
    fn a_page_that_keeps_its_servers_address_asks_for_net() {
        let draft = |capabilities: &str| {
            Draft::from_json(&format!(
                r#"{{"abi": "1.9", "name": "Prov", "summary": "", "lang": "sv", "memory_max": 16,
                    "published": "2026-12-24", "capabilities": {{{capabilities}}}}}"#
            ))
            .unwrap()
        };
        let net = r#""net": {"origins": ["http://localhost:8080"]}"#;
        let block = |site: &str| format!("VY-SITE-ORIGIN {site:<113}").into_bytes();
        let keeps = [b"\0asm", &block("http://localhost:8080")[..]].concat();
        let why = asks_its_server(&draft(""), &keeps).unwrap_err();
        assert!(why.contains(net), "says what to write: {why}");
        assert_eq!(asks_its_server(&draft(net), &keeps), Ok(()));
        // Two of them, one cut short, and a help text that only names it.
        let twice = [&keeps[..], &block("")].concat();
        let short = &keeps[..keeps.len() - 1];
        let named = block("is where the site is written");
        for (module, says) in [
            (&twice[..], "2 times"),
            (short, "cut short"),
            (&named[..], "other text"),
        ] {
            let why = asks_its_server(&draft(net), module).unwrap_err();
            assert!(why.contains(says) && why.contains("128 bytes"), "{why}");
        }
        assert_eq!(asks_its_server(&draft(""), b"\0asm"), Ok(()));
    }

    /// `vy-dev host`: a package signed with one key is signed with another,
    /// and only a page that talks to its server has its bytes changed.
    #[test]
    fn a_built_package_is_signed_again_for_its_site() {
        let (first, own) = (keygen().unwrap(), keygen().unwrap());
        // A module a client would take, with the block among its data or not.
        let wasm = |data: &str| {
            wat::parse_str(format!(
                r#"(module (memory (export "memory") 1) (data (i32.const 64) "{data:<128}"))"#
            ))
            .unwrap()
        };
        let mut module = wasm("VY-SITE-ORIGIN ");
        let mut d = net_draft();
        set_origin(&mut d, &mut module, "http://localhost:8080").unwrap();
        let built = build(&d, module, Vec::new(), &first).unwrap();
        let site = "https://sida.example";
        let fitted = sign_again(built.clone(), site, &own).unwrap();
        assert!(fitted.manifest.verify(&own.public()).is_some());
        assert!(fitted.manifest.verify(&first.public()).is_none());
        assert_eq!(fitted.validate(), []);
        let net = fitted.manifest.capabilities.net.as_ref().unwrap();
        assert_eq!(net.origins, [site]);
        let text = format!("VY-SITE-ORIGIN {site} ");
        assert!(fitted
            .module
            .windows(text.len())
            .any(|w| w == text.as_bytes()));

        // One without a block is the same bytes, whatever it may reach.
        let plain = build(&net_draft(), wasm(""), Vec::new(), &first).unwrap();
        let again = sign_again(plain.clone(), site, &own).unwrap();
        assert_eq!(again.module, plain.module);
        assert_eq!(
            again.manifest.capabilities.net,
            plain.manifest.capabilities.net
        );
        assert!(again.manifest.verify(&own.public()).is_some());
        // What is no origin is not written into anything.
        assert!(sign_again(built, "https://sida.example/x", &own).is_err());
    }

    #[test]
    fn only_a_page_that_talks_to_its_server_is_given_an_origin() {
        let why = |draft: &mut Draft, module: &mut [u8], origin: &str| -> String {
            match set_origin(draft, module, origin) {
                Err(BuildError::Origin(why)) => why,
                other => panic!("{other:?}"),
            }
        };
        let mut d = net_draft();
        for (times, word) in [(0, "occurs 0 times"), (2, "occurs 2 times")] {
            let mut module = with_block(times);
            let before = module.clone();
            assert!(why(&mut d, &mut module, "https://vy.example").contains(word));
            assert_eq!(module, before);
        }
        assert_eq!(d, net_draft());
        // What is not an origin, or would not fit, or is not all there.
        let mut module = with_block(1);
        for bad in [
            "vy.example",
            "https://vy.example/",
            "https://vy.example/path",
            "https://VY.example",
            "http://vy.example",
            "ftp://vy.example",
            "https://",
            "",
        ] {
            assert!(
                why(&mut d, &mut module, bad).contains("is not an origin"),
                "{bad}"
            );
        }
        let long = format!("https://{}.example", "a".repeat(120));
        assert!(why(&mut d, &mut module, &long).contains("does not fit"));
        let mut cut = with_block(1);
        cut.truncate(LEAD.len() + 40);
        assert!(why(&mut d, &mut cut, "https://vy.example").contains("cut short"));
        assert_eq!(module, with_block(1));
        // A page that asks for no net has no server to talk to.
        let mut no_net = draft();
        assert!(
            why(&mut no_net, &mut module, "https://vy.example").contains("does not ask for net")
        );
        assert_eq!(module, with_block(1));
    }

    /// Arena is such a page: its module, as `tools/build_modules.sh`
    /// builds it, has the block once and is still a page's module when
    /// the origin has been written.
    #[test]
    fn arena_is_fitted_to_a_site() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = root.join("target/wasm/arena.wasm");
        let mut module = std::fs::read(&path)
            .unwrap_or_else(|e| panic!("{}: {e} (run tools/build_modules.sh)", path.display()));
        let json = std::fs::read_to_string(root.join("conformance/manifests/arena.json")).unwrap();
        let mut d = Draft::from_json(&json).unwrap();
        assert_eq!(
            d.capabilities.net.as_ref().unwrap().origins,
            ["http://localhost:8080"],
            "the draft is for a server on this machine until it is published"
        );
        let built = module.clone();
        let origin = "https://vy-production-d83b.up.railway.app";
        set_origin(&mut d, &mut module, origin).unwrap();
        // Nothing but the block has changed.
        let block = built
            .windows(ORIGIN_MARKER.len())
            .position(|w| w == ORIGIN_MARKER)
            .unwrap();
        let inside = block + ORIGIN_MARKER.len()..block + ORIGIN_LEN;
        let differ: Vec<usize> = (0..built.len())
            .filter(|&i| built[i] != module[i])
            .collect();
        assert!(!differ.is_empty() && differ.iter().all(|i| inside.contains(i)));
        let key = SigningKey::from_seed(&SEED);
        // Its files are not what is tried here, nor which of them come later.
        d.later = None;
        let package = build(&d, module, Vec::new(), &key).unwrap();
        assert_eq!(
            package.manifest.capabilities.net.as_ref().unwrap().origins,
            [origin]
        );
        let text = String::from_utf8_lossy(&package.module);
        assert!(text.contains("VY-SITE-ORIGIN https://vy-production-d83b.up.railway.app "));
        assert!(!text.contains("VY-SITE-ORIGIN http://localhost"));
    }
}
