//! Protocol (SPEC §7): `vy://` addresses, fetching over HTTPS, the
//! content-addressed cache, ordinary HTTP caching of manifests, and trust
//! in publisher keys.
//!
//! Signatures themselves live in `vy-manifest`; this crate decides which
//! key to believe for an origin (SPEC-7.4.2, SPEC-7.4.4) and reports a
//! page that fails as untrusted so the shell runs it in restricted mode
//! (SPEC-7.4.3).
#![deny(missing_docs)]

mod address;
mod cache;
pub mod dns;
mod fetch;
mod files;
mod keys;
mod net;
#[cfg(any(test, feature = "test-net"))]
pub mod test_net;
mod url;

#[cfg(test)]
mod review_0091;
#[cfg(test)]
mod test_server;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod webb_package;

pub use address::{to_https, Address, AddressError, DEFAULT_PORT};
pub use cache::{
    BlobCache, HttpCache, HttpRecord, DEFAULT_CACHE_CAP_BYTES, DEFAULT_HTTP_CACHE_CAP_BYTES,
};
pub use dns::{DnsError, SystemResolver, TxtResolver};
pub use fetch::{
    transport_allowed, Error, Fetched, Fetcher, Form, Options, Requester, Restriction, ACCEPT,
    BLOB_PATH_PREFIX, MAX_BLOB_BYTES, MAX_KEY_FILE_BYTES, MAX_REDIRECTS, WELL_KNOWN_KEY_PATH,
    WELL_KNOWN_LOG_PATH,
};
pub use keys::{KeyStore, LogHead, OriginKeys};
pub use net::NetClass;
pub use url::{accepts, cache_control, media_type, resolve, CacheControl, HttpUrl};
pub use vy_manifest::{MEDIA_MANIFEST, MEDIA_PACKAGE};
