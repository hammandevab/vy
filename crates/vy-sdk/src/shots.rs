//! What a page is told by the one who takes pictures of it: which place to
//! stand in, which hour it is.
//!
//! `vy-cli shots` runs a page many times out of one build. Without this a
//! picture of the last room is a list of keys that plays all the way there.
//!
//! ```ignore
//! // Cargo.toml: [features] shots = ["vy-sdk/shots"]
//! if let Some(place) = vy_sdk::shots::said("place") { self.stands_in(place); }
//! ```
//!
//! ```text
//! cave   1280x800   place=cave hour=3   until:Paus wait60
//! ```
//!
//! Only in a build with the feature `shots`. In the one that is published
//! [`said`] is always `None`, and the module has nothing left of it.

/// What `key` was said to be, in a page that is looked at.
#[inline]
pub fn said(key: &str) -> Option<&'static str> {
    #[cfg(feature = "shots")]
    {
        of(block(), key)
    }
    #[cfg(not(feature = "shots"))]
    {
        let _ = key;
        None
    }
}

/// The block's length, marker included: `vy-cli` writes over the rest of it.
#[cfg(feature = "shots")]
const LEN: usize = 512;
#[cfg(any(feature = "shots", test))]
const MARKER: &[u8] = b"VY-SHOTS-SAID ";

#[cfg(feature = "shots")]
static SAID: [u8; LEN] = {
    let mut out = [b' '; LEN];
    let mut i = 0;
    while i < MARKER.len() {
        out[i] = MARKER[i];
        i += 1;
    }
    out
};

/// The block as it is in the module that runs: read so that what the compiler
/// knows of it from the build is not taken for what it says.
#[cfg(feature = "shots")]
fn block() -> &'static [u8] {
    // SAFETY: a pointer to a `static` of its own type; the bytes are never
    // written while the module runs.
    let at = unsafe { core::ptr::read_volatile(&&SAID) };
    core::hint::black_box(&at[..])
}

/// `key` in `key=value|key=value`.
#[cfg(any(feature = "shots", test))]
fn of<'a>(block: &'a [u8], key: &str) -> Option<&'a str> {
    let text = core::str::from_utf8(block.strip_prefix(MARKER)?).ok()?;
    text.trim_end()
        .split('|')
        .filter_map(|part| part.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn a_page_reads_what_it_is_told() {
        let block = b"VY-SHOTS-SAID place=the old cave|hour=3       ";
        assert_eq!(of(block, "place"), Some("the old cave"));
        assert_eq!(of(block, "hour"), Some("3"));
        assert_eq!(of(block, "cave"), None);
        assert_eq!(of(b"VY-SHOTS-SAID      ", "place"), None);
        assert_eq!(of(b"something else", "place"), None);
        #[cfg(not(feature = "shots"))]
        assert_eq!(said("place"), None);
    }
}
