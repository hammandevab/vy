//! Capability policy (SPEC-8.2.*).
//!
//! A [`Grant`] other than `Denied` exists only for a page whose signature
//! verified, under a key the client trusts (SPEC-7.4.3) or under a key its
//! origin serves that DNS is silent about (SPEC-7.4.7). The proof of the
//! verification is a [`Trust`], which only [`crate::Manifest::verify`]
//! produces, and two functions turn requests into grants:
//! [`CapabilityRequests::default_grants`] for a trusted page (without a
//! `Trust` it answers `Denied` for every request), and
//! [`CapabilityRequests::unconfirmed_grants`] for a page SPEC-7.4.7 covers,
//! which asks about `net` to its own origin at most. Which of the two
//! applies is the protocol layer's to decide. A shell that holds the
//! manifest's requests cannot compute grants past those decisions, whatever
//! it reads out of them.

use crate::manifest::{CapabilityRequests, NetRequest, StorageRequest};
use crate::validate::AUTO_STORAGE_QUOTA_KB;

/// What the client does with a requested capability before the user says
/// anything (SPEC-8.2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grant {
    /// Granted without asking.
    Auto,
    /// Granted only after the user agrees.
    Ask,
    /// Not granted unless the user turns it on explicitly; for a page in
    /// restricted mode, not granted at all (SPEC-7.4.3).
    Denied,
}

/// Proof that a manifest's signature verified under a given key
/// (SPEC-7.4.1): only [`crate::Manifest::verify`] makes one. Which key to
/// believe for an origin is the protocol layer's decision (SPEC-7.4.2); it
/// keeps the token for a page it trusts and drops it for one it does not,
/// and only a kept token turns requests into grants (SPEC-7.4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trust(pub(crate) ());

/// One capability request as it stands in the manifest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Requested<'a> {
    /// `net` with its origins.
    Net(&'a NetRequest),
    /// `storage` with its quota.
    Storage(&'a StorageRequest),
    /// `clipboard`.
    Clipboard,
    /// `hires_time`.
    HiresTime,
    /// `ime`.
    Ime,
    /// `persist_frame`.
    PersistFrame,
    /// `identity`, from ABI 1.4 (SPEC-8.2.5).
    Identity,
    /// `messaging`, from ABI 1.7 (SPEC-8.2.6).
    Messaging,
}

impl Requested<'_> {
    /// Canonical name (`vy_abi::cap::NAMES`).
    pub fn name(&self) -> &'static str {
        match self {
            Self::Net(_) => "net",
            Self::Storage(_) => "storage",
            Self::Clipboard => "clipboard",
            Self::HiresTime => "hires_time",
            Self::Ime => "ime",
            Self::PersistFrame => "persist_frame",
            Self::Identity => "identity",
            Self::Messaging => "messaging",
        }
    }

    /// Capability id (`vy_abi::cap`).
    pub fn id(&self) -> i32 {
        vy_abi::cap::id_any(self.name()).expect("known capability")
    }
}

impl CapabilityRequests {
    /// The requests in id order.
    pub fn iter(&self) -> impl Iterator<Item = Requested<'_>> {
        let mut out = Vec::with_capacity(8);
        if let Some(n) = &self.net {
            out.push(Requested::Net(n));
        }
        if let Some(s) = &self.storage {
            out.push(Requested::Storage(s));
        }
        if self.clipboard.is_some() {
            out.push(Requested::Clipboard);
        }
        if self.hires_time.is_some() {
            out.push(Requested::HiresTime);
        }
        if self.ime.is_some() {
            out.push(Requested::Ime);
        }
        if self.persist_frame.is_some() {
            out.push(Requested::PersistFrame);
        }
        if self.identity.is_some() {
            out.push(Requested::Identity);
        }
        if self.messaging.is_some() {
            out.push(Requested::Messaging);
        }
        out.into_iter()
    }

    /// True when the manifest requests the capability with this name.
    pub fn requests(&self, name: &str) -> bool {
        self.iter().any(|r| r.name() == name)
    }

    /// Names of the capabilities to grant given a decision per request. A
    /// name the manifest does not request is never in the result, whatever
    /// the decision (SPEC-8.2.2).
    pub fn grants(&self, mut decide: impl FnMut(&Requested<'_>) -> bool) -> Vec<&'static str> {
        self.iter()
            .filter(|r| decide(r))
            .map(|r| r.name())
            .collect()
    }

    /// The default policy's verdict on every request (SPEC-8.2.3), in id
    /// order: [`Grant::Denied`] for all of them without a [`Trust`]
    /// (SPEC-7.4.3). `net_is_own` says whether a `net` request names only
    /// the page's own origin (SPEC-9.5.1). With
    /// [`CapabilityRequests::unconfirmed_grants`], the only way to a grant.
    pub fn default_grants(
        &self,
        trust: Option<&Trust>,
        mut net_is_own: impl FnMut(&NetRequest) -> bool,
    ) -> Vec<(&'static str, Grant)> {
        self.iter()
            .map(|r| {
                let grant = match trust {
                    None => Grant::Denied,
                    Some(_) => {
                        let own = match r {
                            Requested::Net(n) => net_is_own(n),
                            _ => true,
                        };
                        default_grant(&r, own)
                    }
                };
                (r.name(), grant)
            })
            .collect()
    }

    /// The verdicts for a page in restricted mode whose key its origin
    /// serves but DNS does not confirm (SPEC-7.4.7): `net` is a question
    /// when it names the page's own origin and nothing else, `identity`
    /// is the question it always is (SPEC-G.2.7), so is `messaging`
    /// (SPEC-J.2.1, beslut 36 in docs/brev/README.md), and every other request
    /// is [`Grant::Denied`], to stay so whatever the user has decided
    /// before. The [`Trust`] is the signature's verification
    /// under the key the origin serves; which key that is, and why DNS
    /// does not confirm it (no record, or a lookup that failed, which asks
    /// about `net` alone: SPEC-7.4.8), is the protocol layer's to know.
    pub fn unconfirmed_grants(
        &self,
        trust: &Trust,
        mut net_is_own: impl FnMut(&NetRequest) -> bool,
    ) -> Vec<(&'static str, Grant)> {
        let _ = trust;
        self.iter()
            .map(|r| {
                let grant = match r {
                    Requested::Net(n) if !n.origins.is_empty() && net_is_own(n) => Grant::Ask,
                    Requested::Identity => Grant::Ask,
                    // Asked as `identity` is, the publisher said to be
                    // unconfirmed (SPEC-J.2.1); after a lookup that failed
                    // the protocol layer denies it (SPEC-7.4.8).
                    Requested::Messaging => Grant::Ask,
                    _ => Grant::Denied,
                };
                (r.name(), grant)
            })
            .collect()
    }
}

/// The default policy (SPEC-8.2.3): `net` for the page's own origin,
/// `storage` up to 1 MB and `ime` are granted automatically; `clipboard`
/// and `persist_frame` after asking; `hires_time` is denied by default.
/// `identity` (SPEC-8.2.5) is never granted without asking, and the
/// question comes when the page first asks for an assertion (SPEC-G.2.1);
/// so is `messaging` (SPEC-8.2.6), whose question comes at its first
/// `msg_device` (SPEC-J.2.1).
/// `net` with foreign origins and `storage` over 1 MB are not covered by
/// the sentence and are treated as "ask". `net` with no origin at all
/// names nothing the page could reach (neither the tab nor the main
/// process lets a request through for it), so there is nothing to grant
/// and nothing to ask: denied, and the address field shows no grant (spec
/// question 63).
///
/// `origin_is_own` says whether every origin in a `net` request is the
/// page's own (SPEC-9.5.1); it is ignored for other capabilities. Crate
/// private: callers go through [`CapabilityRequests::default_grants`],
/// which asks for the [`Trust`] first.
pub(crate) fn default_grant(request: &Requested<'_>, origin_is_own: bool) -> Grant {
    match request {
        Requested::Net(n) if n.origins.is_empty() => Grant::Denied,
        Requested::Net(_) => {
            if origin_is_own {
                Grant::Auto
            } else {
                Grant::Ask
            }
        }
        Requested::Storage(s) => {
            if s.quota_kb <= AUTO_STORAGE_QUOTA_KB {
                Grant::Auto
            } else {
                Grant::Ask
            }
        }
        Requested::Ime => Grant::Auto,
        Requested::Clipboard
        | Requested::PersistFrame
        | Requested::Identity
        | Requested::Messaging => Grant::Ask,
        Requested::HiresTime => Grant::Denied,
    }
}
