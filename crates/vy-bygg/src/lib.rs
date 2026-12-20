//! `vy-bygg`: the build service (`docs/bygg/README.md`, steg 2), so that a
//! page is built without Rust on the computer of the one who writes it.
//!
//! A page's own files come in ([`files::Files`]: the sources under `src/`,
//! the manifest draft, its resources and the data under `res/`, nothing
//! else), and the service writes the crate around them itself, with
//! `vy-sdk` as its one dependency. It builds the crate for wasm32 with the
//! toolchain and the SDK in its image, offline, in a sandbox of layers
//! ([`sandbox`]), checks the module against the ABI and the draft against
//! the module, and draws a picture of the page, each in a child process in
//! the same sandbox. What goes out ([`wire::Built`]) is cargo's output, the
//! checks, the module and the picture.
//!
//! The service has no secret of any kind: no key, no volume, no account.
//! The site (`vy-serve`, `/_vy/bygg/`) holds the accounts, the queue, the
//! limits, the signing and the publishing, and is the only one that
//! reaches the service, over a private network.
//!
//! Without the `service` feature the crate is what the site and `vy-dev`
//! share with it: the rules for a page's files ([`files`]) and what goes on
//! the wire ([`wire`]).
#![deny(missing_docs)]

pub mod files;
pub mod wire;

#[cfg(all(feature = "service", target_os = "linux"))]
pub mod builder;
#[cfg(feature = "service")]
pub mod sandbox;
#[cfg(all(feature = "service", target_os = "linux"))]
pub mod server;

/// The most bytes of cargo's output that go back: the first half and the
/// last half of it, when there is more.
pub const MAX_LOG_BYTES: usize = 64 * 1024;

/// The version of this crate, and so of the SDK it was built with: the
/// workspace's.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The commit this service was built from, when its build said so
/// (`VY_BUILD_COMMIT`, as `vy-dev`'s): the SDK in its image is that
/// commit's.
pub const BUILD_COMMIT: Option<&str> = option_env!("VY_BUILD_COMMIT");

/// What the service says of the SDK it builds against: the commit when it
/// knows it, else the version.
pub fn sdk_name() -> String {
    match BUILD_COMMIT.filter(|c| !c.is_empty()) {
        Some(c) => c.to_string(),
        None => format!("v{VERSION}"),
    }
}

/// Reference page 0 (`modules/hello`) as a page's files, with its draft
/// (`conformance/manifests/hello.json`): what `vy-bygg selftest` builds.
pub fn hello() -> wire::Request {
    wire::Request {
        files: files::Files::new(vec![
            (
                files::LIB_RS.into(),
                include_str!("../../../modules/hello/src/lib.rs").into(),
            ),
            (
                files::MANIFEST.into(),
                include_str!("../../../conformance/manifests/hello.json").into(),
            ),
        ])
        .expect("modules/hello is a page"),
        preview: wire::Preview::default(),
    }
}
