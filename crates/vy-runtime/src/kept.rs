//! A page's storage as bytes, to be kept somewhere else and given to the
//! next instance at the same origin (SPEC-5.1.5, SPEC-9.5.1): the client's
//! file (`vy-shell`) and the web view's hand between the core and the
//! browser (`tools/webb-prov`). The entries in order: `u32` key length,
//! key, `u32` value length, value, little-endian.
//!
//! Bytes that do not parse are no storage; nothing is guessed.

use vy_abi::limits;

/// The most a storage holds, keys and values together (SPEC-5.2.9).
pub const MAX_STORAGE_BYTES: usize = 16 << 20;

/// A key and its value.
pub type Entry = (Vec<u8>, Vec<u8>);

/// `entries` as bytes.
pub fn encode<'a>(entries: impl IntoIterator<Item = (&'a Vec<u8>, &'a Vec<u8>)>) -> Vec<u8> {
    let mut out = Vec::new();
    for (k, v) in entries {
        out.extend_from_slice(&(k.len() as u32).to_le_bytes());
        out.extend_from_slice(k);
        out.extend_from_slice(&(v.len() as u32).to_le_bytes());
        out.extend_from_slice(v);
    }
    out
}

/// Read back; `None` when the bytes are not well formed or hold more than a
/// page could have saved (SPEC-9.3.2: key 256 bytes, value 1 MB;
/// [`MAX_STORAGE_BYTES`] in all), which no runtime wrote.
pub fn decode(bytes: &[u8]) -> Option<Vec<Entry>> {
    let mut out = Vec::new();
    let mut pos = 0;
    let mut total = 0usize;
    let take = |pos: &mut usize, n: usize| -> Option<&[u8]> {
        let s = bytes.get(*pos..pos.checked_add(n)?)?;
        *pos += n;
        Some(s)
    };
    let len = |pos: &mut usize, max: u32| -> Option<usize> {
        let b = take(pos, 4)?;
        let n = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        (n <= max).then_some(n as usize)
    };
    while pos < bytes.len() {
        let kl = len(&mut pos, limits::MAX_STATE_KEY_BYTES)?;
        let k = take(&mut pos, kl)?.to_vec();
        let vl = len(&mut pos, limits::MAX_STATE_VALUE_BYTES)?;
        let v = take(&mut pos, vl)?.to_vec();
        total += kl + vl;
        if total > MAX_STORAGE_BYTES {
            return None;
        }
        out.push((k, v));
    }
    Some(out)
}
