//! `vy-bygg`: the build service (`docs/bygg/README.md`, steg 2).
//!
//! ```text
//! vy-bygg [serve]      the service: PORT (8080), VY_BYGG_BIND (::), VY_BYGG_SDK
//!                      (/opt/vy/sdk), VY_BYGG_WORK (/work), VY_BYGG_UID (61000, the
//!                      uid and gid builds run as), VY_BYGG_SYSROOT (the toolchain;
//!                      else `rustc --print sysroot`), VY_BYGG_DEV=1 (build as this
//!                      process's user, on a developer's computer; refused on
//!                      Railway). It builds reference page 0 when it starts, and
//!                      builds nothing if that fails
//! vy-bygg selftest     build reference page 0 once, as the service would, and say
//!                      what came of it and of each layer of the sandbox
//! vy-bygg hello <dir> [place]
//!                      write reference page 0 in <dir> as the service writes a page's
//!                      crate, with the SDK at VY_BYGG_SDK, to build it by hand; with
//!                      `place` a page that has vy-place too
//! vy-bygg check …      (the service's own child: the ABI, the draft, the picture)
//! vy-bygg probe …      (the service's own child: what the sandbox lets through)
//! ```

#[cfg(target_os = "linux")]
mod check;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("probe") => {
            let mut read = Vec::new();
            let mut write = Vec::new();
            let mut it = args[1..].iter();
            while let Some(a) = it.next() {
                match (a.as_str(), it.next()) {
                    ("--read", Some(p)) => read.push(p.into()),
                    ("--write", Some(p)) => write.push(p.into()),
                    _ => return ExitCode::from(2),
                }
            }
            print!("{}", vy_bygg::sandbox::probe(&read, &write));
            ExitCode::SUCCESS
        }
        Some("hello") if args.len() == 2 || (args.len() == 3 && args[2] == "place") => {
            let sdk = std::env::var("VY_BYGG_SDK").unwrap_or_else(|_| "/opt/vy/sdk".into());
            let page = match args.len() {
                2 => vy_bygg::hello(),
                _ => vy_bygg::hello_place(),
            };
            match vy_bygg::write_crate(
                std::path::Path::new(&args[1]),
                &page.files,
                std::path::Path::new(&sdk),
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("error: {}: {e}", args[1]);
                    ExitCode::FAILURE
                }
            }
        }
        #[cfg(target_os = "linux")]
        Some("check") => check::main(&args[1..]),
        #[cfg(target_os = "linux")]
        None | Some("serve") => linux::serve(),
        #[cfg(target_os = "linux")]
        Some("selftest") => linux::selftest(),
        #[cfg(not(target_os = "linux"))]
        None | Some("serve") | Some("selftest") | Some("check") => {
            eprintln!("error: the build service runs on Linux alone (seccomp, landlock)");
            ExitCode::FAILURE
        }
        _ => {
            eprintln!("usage: vy-bygg [serve | selftest | hello <dir> [place]]");
            ExitCode::from(2)
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::PathBuf;
    use std::process::ExitCode;
    use vy_bygg::builder::{Builder, Config, Toolchain};
    use vy_bygg::sandbox::Limits;

    fn env(name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|v| !v.is_empty())
    }

    /// Variables Railway sets in every deployment.
    const RAILWAY: [&str; 6] = [
        "RAILWAY_ENVIRONMENT",
        "RAILWAY_ENVIRONMENT_NAME",
        "RAILWAY_ENVIRONMENT_ID",
        "RAILWAY_PROJECT_ID",
        "RAILWAY_SERVICE_ID",
        "RAILWAY_PRIVATE_DOMAIN",
    ];

    /// The builder, once it has built reference page 0 as every page is
    /// built, as the uid builds have: what the log says of each layer is
    /// then proven by a whole build too.
    fn proven(b: Builder) -> Result<Builder, String> {
        let built = b.build(&vy_bygg::hello()).map_err(|_| "busy at start")?;
        if built.ok && built.preview.is_some() {
            eprintln!(
                "vy-bygg: selftest: reference page 0 built, checked and drawn in {:.1} s",
                built.seconds
            );
            Ok(b)
        } else {
            Err(format!(
                "the selftest did not build reference page 0:\n{}{}\n{}",
                built.log, built.abi, built.frames
            ))
        }
    }

    /// The builder the environment describes, or why there is none.
    fn builder() -> Result<Builder, String> {
        let toolchain = Toolchain::find(env("VY_BYGG_SYSROOT").map(PathBuf::from))?;
        let sdk = PathBuf::from(env("VY_BYGG_SDK").unwrap_or_else(|| "/opt/vy/sdk".into()));
        if !sdk.join("crates/vy-sdk/Cargo.toml").is_file() {
            return Err(format!("{} has no crates/vy-sdk", sdk.display()));
        }
        let uid: u32 = match env("VY_BYGG_UID") {
            Some(u) => u.parse().map_err(|_| "VY_BYGG_UID is not a number")?,
            None => 61000,
        };
        let dev = env("VY_BYGG_DEV").is_some_and(|v| v == "1");
        // On Railway builds run as a uid of their own, always: a setting
        // made by mistake must not let them run as root (granskning 0149,
        // fynd 8).
        if let Some(var) = RAILWAY.iter().find(|v| env(v).is_some()).filter(|_| dev) {
            return Err(format!(
                "VY_BYGG_DEV=1 is for a developer's computer, and this is Railway ({var} is set): remove the variable"
            ));
        }
        let helper = std::env::current_exe().map_err(|e| format!("this executable: {e}"))?;
        Builder::new(Config {
            toolchain,
            sdk: sdk
                .canonicalize()
                .map_err(|e| format!("{}: {e}", sdk.display()))?,
            work: PathBuf::from(env("VY_BYGG_WORK").unwrap_or_else(|| "/work".into())),
            helper,
            uid: (!dev).then_some((uid, uid)),
            compile: Limits::compile(),
            check: Limits::check(),
            require_uid: !dev,
            require_landlock: false,
        })
    }

    pub(super) fn serve() -> ExitCode {
        let port: u16 = match env("PORT").map(|p| p.parse()) {
            None => 8080,
            Some(Ok(p)) => p,
            Some(Err(_)) => {
                eprintln!("error: PORT is not a port");
                return ExitCode::from(2);
            }
        };
        let bind = env("VY_BYGG_BIND").unwrap_or_else(|| "::".into());
        let builder = builder();
        if let Ok(b) = &builder {
            for line in b.layers().describe().lines() {
                eprintln!("vy-bygg: {line}");
            }
        }
        let builder = builder.and_then(proven);
        match &builder {
            Ok(_) => eprintln!(
                "vy-bygg {}: builds against vy-sdk {}, one at a time",
                vy_bygg::VERSION,
                vy_bygg::sdk_name()
            ),
            Err(why) => eprintln!("vy-bygg: does NOT build: {why}"),
        }
        let handle = match vy_bygg::server::start(&bind, port, builder, true) {
            Ok(h) => h,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        };
        eprintln!("vy-bygg: listening on port {}", handle.port());
        loop {
            std::thread::park();
        }
    }

    pub(super) fn selftest() -> ExitCode {
        let b = match builder() {
            Ok(b) => b,
            Err(why) => {
                eprintln!("vy-bygg selftest: does NOT build: {why}");
                return ExitCode::FAILURE;
            }
        };
        println!("{}", b.layers().describe());
        let built = b.build(&vy_bygg::hello()).expect("nothing else builds");
        println!("{}", built.log.trim_end());
        println!("{}\n{}", built.abi, built.frames);
        println!(
            "selftest: {} in {:.1} s, module {} bytes, picture {} bytes",
            if built.ok { "built" } else { "FAILED" },
            built.seconds,
            built.module.as_ref().map_or(0, Vec::len),
            built.preview.as_ref().map_or(0, Vec::len)
        );
        if built.ok && built.preview.is_some() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}
