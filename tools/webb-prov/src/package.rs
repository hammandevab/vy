//! A signed package read in the web view as the client reads it (W1,
//! "läsa hela paketet"; docs/reviews/hotanalys-webbvisning.md).
//!
//! The package is read by `vy_manifest::Package::unpack`, the function the
//! client's `Fetcher::fetch` calls for a package: the same framing, caps,
//! hashes, sizes and capability names, and a refusal with the client's own
//! text (`package: …`, as `vy_proto::fetch::Error::Package` shows it). The
//! signature is checked by `Manifest::verify` against the keys of the
//! site's own `/.well-known/vy-key`, in the order the client checks a first
//! visit (`Fetcher::trust`, `Fetcher::unconfirmed`). What the client then
//! asks DNS (SPEC-7.4.2, SPEC-7.4.5), and what it keeps of a site (its
//! pinned keys, SPEC-7.4.4, and its key log, SPEC-7.6.2), a web page does
//! not have, so a page whose signature holds is still not confirmed, and
//! every page runs in restricted mode (SPEC-7.4.3): no capabilities.
//!
//! The package and the key file come as the bytes the site served, cut by
//! the glue at the client's cap plus one byte: over the cap is refused as
//! the client refuses it, before anything is unpacked or decoded
//! (granskning 0128, fynd 1).
//!
//! vy-proto does not build for wasm32 (its `getrandom`), so its `Fetcher`
//! is not here; `vy-proto`'s test `webb_package` runs this file against the
//! client's `Fetcher` on the same packages and compares what each says.

use vy_manifest::{parse_key_file, Package, PackageError, PublicKey};

/// The largest package the client downloads
/// (`vy_proto::fetch::MAX_PACKAGE_DOWNLOAD_BYTES`; the vy-proto test holds
/// the two equal).
pub const MAX_PACKAGE_DOWNLOAD_BYTES: u64 = vy_manifest::MAX_PACKAGE_BYTES;

/// The largest `/.well-known/vy-key` the client reads
/// (`vy_proto::fetch::MAX_KEY_FILE_BYTES`; the vy-proto test holds the two
/// equal).
pub const MAX_KEY_FILE_BYTES: u64 = 16 * 1024;

/// Why a page read here runs in restricted mode: the reasons the client
/// gives for a first visit (`vy_proto::fetch::Restriction`), and the one a
/// browser always has when the others do not apply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Restriction {
    /// The manifest has no signature.
    Unsigned,
    /// `/.well-known/vy-key` could not be had or read.
    KeyFileUnavailable(String),
    /// The signing key is not in the key file.
    KeyNotPublished { key_id: String },
    /// The signature does not hold under the published key.
    BadSignature,
    /// The signature holds under a key the site publishes, and nothing
    /// else confirms it: the web view asks no DNS (SPEC-7.4.5) and keeps no
    /// pinned keys (SPEC-7.4.4) or key log (SPEC-7.6.2), so it says the
    /// same where the client would trust the page and where it would say
    /// the key is unknown for the site or missing from the key log.
    NotConfirmed { key_id: String },
}

impl Restriction {
    /// A short name, the same for the client's reason of the same kind.
    pub fn code(&self) -> &'static str {
        match self {
            Restriction::Unsigned => "unsigned",
            Restriction::KeyFileUnavailable(_) => "key_file_unavailable",
            Restriction::KeyNotPublished { .. } => "key_not_published",
            Restriction::BadSignature => "bad_signature",
            Restriction::NotConfirmed { .. } => "not_confirmed",
        }
    }

    /// The reason in Swedish, as the client's chrome shows it after
    /// "begränsat läge: " (`vy-shell`'s `restriction_reason`), and for the
    /// web view's own reason the same way: that it cannot confirm the key,
    /// and what it does not check (granskning 0128, fynd 3).
    pub fn reason(&self) -> &'static str {
        match self {
            Restriction::Unsigned => "sidan är osignerad",
            Restriction::KeyFileUnavailable(_) => "nyckelfilen kunde inte hämtas",
            Restriction::KeyNotPublished { .. } => "nyckeln är inte publicerad",
            Restriction::BadSignature => "signaturen stämmer inte",
            Restriction::NotConfirmed { .. } => {
                "webbvisningen kan inte bekräfta nyckeln (nyckelloggen, sparade nycklar och DNS \
                 prövas inte här)"
            }
        }
    }
}

/// A package read and its signature judged.
pub struct Opened {
    pub package: Package,
    pub restriction: Restriction,
}

/// Read `bytes` as the client reads a package, and judge its signature
/// against `key_file`, the body of the site's `/.well-known/vy-key` as it
/// was served, or `Err` with why it could not be had. `Err` is a refusal,
/// with the client's text for it; a package over the client's cap with the
/// text the client gives after the address (`<url>: body over … bytes`).
pub fn open(bytes: &[u8], key_file: Result<&[u8], String>) -> Result<Opened, String> {
    if bytes.len() as u64 > MAX_PACKAGE_DOWNLOAD_BYTES {
        return Err(format!("body over {MAX_PACKAGE_DOWNLOAD_BYTES} bytes"));
    }
    let package = Package::unpack(bytes).map_err(refused)?;
    let restriction = judge(&package, key_file);
    Ok(Opened {
        package,
        restriction,
    })
}

/// `vy_proto::fetch::Error::Package`'s text.
fn refused(e: PackageError) -> String {
    format!("package: {e}")
}

/// The client's first visit (`Fetcher::trust`), without what it asks DNS
/// and the key log: unsigned, then the key file, then the key in it and
/// the signature under it (`Fetcher::unconfirmed`). The key file is held
/// to the client's cap in bytes as served, and read as the client's
/// `discover_keys` reads it: `from_utf8_lossy`, a byte order mark kept.
fn judge(package: &Package, key_file: Result<&[u8], String>) -> Restriction {
    let manifest = &package.manifest;
    let Some(sig) = &manifest.sig else {
        return Restriction::Unsigned;
    };
    let published: Vec<PublicKey> = match key_file.and_then(|bytes| {
        if bytes.len() as u64 > MAX_KEY_FILE_BYTES {
            return Err(format!("body over {MAX_KEY_FILE_BYTES} bytes"));
        }
        parse_key_file(&String::from_utf8_lossy(bytes)).map_err(|e| e.to_string())
    }) {
        Ok(keys) => keys,
        Err(why) => return Restriction::KeyFileUnavailable(why),
    };
    let Some(key) = published.into_iter().find(|k| k.key_id() == sig.key_id) else {
        return Restriction::KeyNotPublished {
            key_id: sig.key_id.clone(),
        };
    };
    if manifest.verify(&key).is_none() {
        return Restriction::BadSignature;
    }
    Restriction::NotConfirmed {
        key_id: sig.key_id.clone(),
    }
}
