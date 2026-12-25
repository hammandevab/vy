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

use std::collections::{BTreeSet, HashSet};
use vy_manifest::{
    parse_key_file, Hash, Manifest, Package, PackageError, Problem, PublicKey, MAX_MANIFEST_BYTES,
};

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
    /// The resources that are still on their way (SPEC-M.4.1), with no
    /// bytes in `package`: none for a page read from a whole package.
    pub coming: BTreeSet<u16>,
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
        coming: BTreeSet::new(),
    })
}

/// A page put together from its bare manifest and its parts by hash
/// (SPEC-7.2.1, SPEC-7.3.1), as the client's `Fetcher::fetch` puts one
/// together: what the manifest declares is held to the caps before a part
/// is asked for (SPEC-4.1.4, SPEC-4.1.5), and a part is taken only with the
/// hash and the length the manifest says (SPEC-9.4.1). The glue asks this
/// site for each at `/_vy/<hash>`, whatever `url` the manifest has: the web
/// view reaches no other (SPEC-7.2.6).
pub struct Parts {
    manifest: Manifest,
    module: Option<Vec<u8>>,
    resources: Vec<Option<Vec<u8>>>,
}

/// One part to fetch: a hash the manifest names, once however many times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub hash: Hash,
    pub size: u64,
    /// The page starts without it: every resource it is comes from the
    /// manifest's `later` on (SPEC-7.3.3).
    pub later: bool,
}

impl Parts {
    /// Read a manifest as the site served it: over the client's cap, not a
    /// manifest or declaring more than a page may be is refused, with the
    /// client's text.
    pub fn open(bytes: &[u8]) -> Result<Parts, String> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(format!("body over {MAX_MANIFEST_BYTES} bytes"));
        }
        let manifest = Manifest::decode(bytes).map_err(|e| format!("manifest: {e}"))?;
        let declared = manifest.declared_size_problems();
        if !declared.is_empty() {
            return Err(invalid(&declared));
        }
        Ok(Parts {
            module: None,
            resources: vec![None; manifest.resources.len()],
            manifest,
        })
    }

    /// What is still to be fetched, the module first and then the
    /// resources in the manifest's order.
    pub fn missing(&self) -> Vec<Part> {
        let module = &self.manifest.module;
        let first = (0, module.hash, module.size, self.module.is_none());
        let rest = (1..).zip(self.manifest.resources.iter().zip(&self.resources));
        let mut seen = HashSet::new();
        std::iter::once(first)
            .chain(rest.map(|(id, (r, have))| (id, r.hash, r.size, have.is_none())))
            .filter(|&(_, hash, _, wanted)| wanted && seen.insert(hash.0))
            .map(|(id, hash, size, _)| Part {
                hash,
                size,
                later: self.may_wait(id),
            })
            .collect()
    }

    /// Resource `id` (0 the module) may come when the page has started.
    fn may_wait(&self, id: u32) -> bool {
        id > 0 && self.manifest.later.is_some_and(|later| id >= later)
    }

    /// Take the bytes the site gave for `hash`, everywhere the manifest
    /// names it. Refused, and nothing taken, when they are not that.
    pub fn give(&mut self, hash: &Hash, bytes: Vec<u8>) -> Result<(), String> {
        let actual = bytes.len() as u64;
        // The client reads a part to the length the manifest says and no
        // further; the glue to a byte past it.
        let m = &self.manifest;
        let mut declared = std::iter::once((m.module.hash, m.module.size))
            .chain(m.resources.iter().map(|r| (r.hash, r.size)));
        match declared.find(|(named, _)| named == hash) {
            Some((_, size)) if actual > size => return Err(format!("body over {size} bytes")),
            Some(_) => {}
            None => return Err(format!("{hash} is no part of the page")),
        }
        if Hash::of(&bytes) != *hash {
            return Err(format!("bytes do not hash to {hash} (SPEC-9.4.1)"));
        }
        let module = &self.manifest.module;
        let slots = self.manifest.resources.iter().zip(&mut self.resources);
        let named = std::iter::once((module.hash, module.size, &mut self.module))
            .chain(slots.map(|(r, slot)| (r.hash, r.size, slot)))
            .filter(|(named, ..)| named == hash);
        for (_, declared, slot) in named {
            if declared != actual {
                return Err(format!(
                    "it is {actual} bytes, and the manifest says {declared} (SPEC-9.4.1)"
                ));
            }
            *slot = Some(bytes.clone());
        }
        Ok(())
    }

    /// The page, when every part it starts with is here: held to its
    /// manifest and its signature judged, as [`open`] does for a package.
    pub fn finish(self, key_file: Result<&[u8], String>) -> Result<Opened, String> {
        let missing = self.missing().iter().filter(|p| !p.later).count();
        let Some(module) = self.module.filter(|_| missing == 0) else {
            return Err(format!("{missing} parts of the page are not here"));
        };
        let held: Vec<Option<&[u8]>> = self.resources.iter().map(Option::as_deref).collect();
        let problems = self.manifest.validate_held(&module, &held);
        if !problems.is_empty() {
            return Err(invalid(&problems));
        }
        let absent = (1..=u16::MAX).zip(&self.resources);
        let coming = absent.filter(|(_, r)| r.is_none()).map(|(id, _)| id);
        let coming = coming.collect();
        let package = Package {
            manifest: self.manifest,
            module,
            resources: self
                .resources
                .into_iter()
                .map(Option::unwrap_or_default)
                .collect(),
        };
        let restriction = judge(&package, key_file);
        Ok(Opened {
            package,
            restriction,
            coming,
        })
    }
}

/// What a running page still waits for (SPEC-M.4.1): the resources on their
/// way, and the manifest they are held to when they come (SPEC-M.4.4).
pub struct Late {
    pub manifest: Manifest,
    pub coming: BTreeSet<u16>,
}

impl Late {
    /// The bytes the site gave for `hash`: the resources on their way that
    /// they are, none when all of them are here already. Refused when they
    /// are not what the manifest says, and then the site may be asked again
    /// for the right ones. When they are the file the manifest names and it
    /// says something else of that file (its length, an image's size), no
    /// other bytes will do: it stays on its way for ever, and is not asked
    /// for again (SPEC-7.3.1, SPEC-M.4.4; granskning 0200, fynd 6).
    pub fn take(&mut self, hash: &Hash, bytes: &[u8]) -> Result<Vec<u16>, String> {
        let all = &self.manifest.resources;
        let named = |id: &u16| all.get(usize::from(*id) - 1).map(|r| r.hash) == Some(*hash);
        let ids: Vec<u16> = self.coming.iter().copied().filter(named).collect();
        for &id in &ids {
            let problems = self.manifest.resource_problems(u32::from(id), bytes);
            if !problems.is_empty() {
                return if Hash::of(bytes) == *hash {
                    Ok(Vec::new())
                } else {
                    Err(invalid(&problems))
                };
            }
        }
        self.coming.retain(|id| !ids.contains(id));
        Ok(ids)
    }
}

/// `vy_proto::fetch::Error::Invalid`'s text.
fn invalid(problems: &[Problem]) -> String {
    let lines: Vec<String> = problems.iter().map(|p| format!("\n  {p}")).collect();
    format!("manifest does not describe the page:{}", lines.concat())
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
