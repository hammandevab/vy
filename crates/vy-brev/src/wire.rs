//! The bytes of Brev's formats: numbers little-endian, fixed-length
//! fields as they are, a byte string with its length in one or two bytes
//! first. One way to write each thing, and a reader that never reads past
//! what it was given.

/// Writes a message.
pub(crate) struct W(pub(crate) Vec<u8>);

impl W {
    pub(crate) fn with_capacity(n: usize) -> W {
        W(Vec::with_capacity(n))
    }

    pub(crate) fn put(&mut self, bytes: &[u8]) -> &mut W {
        self.0.extend_from_slice(bytes);
        self
    }

    pub(crate) fn u8(&mut self, v: u8) -> &mut W {
        self.0.push(v);
        self
    }

    pub(crate) fn u16(&mut self, v: u16) -> &mut W {
        self.put(&v.to_le_bytes())
    }

    pub(crate) fn u32(&mut self, v: u32) -> &mut W {
        self.put(&v.to_le_bytes())
    }

    pub(crate) fn u64(&mut self, v: u64) -> &mut W {
        self.put(&v.to_le_bytes())
    }

    /// At most 255 bytes, their number in one byte first. The caller has
    /// checked the length: nothing is cut here.
    pub(crate) fn bytes8(&mut self, bytes: &[u8]) -> &mut W {
        let n = u8::try_from(bytes.len()).expect("checked by the caller");
        self.u8(n).put(bytes)
    }

    /// At most 65 535 bytes, their number in two bytes first. The caller
    /// has checked the length.
    pub(crate) fn bytes16(&mut self, bytes: &[u8]) -> &mut W {
        let n = u16::try_from(bytes.len()).expect("checked by the caller");
        self.u16(n).put(bytes)
    }
}

/// Reads a message; every read is `None` past its end.
pub(crate) struct R<'a>(pub(crate) &'a [u8]);

impl<'a> R<'a> {
    pub(crate) fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Some(head)
    }

    pub(crate) fn arr<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    pub(crate) fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    pub(crate) fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.arr()?))
    }

    pub(crate) fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.arr()?))
    }

    pub(crate) fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.arr()?))
    }

    pub(crate) fn bytes16(&mut self) -> Option<&'a [u8]> {
        let n = self.u16()?;
        self.take(n.into())
    }

    /// How many bytes are left.
    pub(crate) fn left(&self) -> usize {
        self.0.len()
    }

    /// Nothing is left.
    pub(crate) fn done(&self) -> bool {
        self.0.is_empty()
    }
}

/// What a signature over a relay's words covers: `tag`, the origin with
/// its length in one byte, the challenge with its length in two, and then
/// `rest`. None for an origin or a challenge out of its limits.
pub(crate) fn bound(tag: &[u8], origin: &str, challenge: &[u8], rest: &[u8]) -> Option<Vec<u8>> {
    if origin.is_empty()
        || origin.len() > crate::MAX_ORIGIN
        || challenge.is_empty()
        || challenge.len() > crate::MAX_CHALLENGE
    {
        return None;
    }
    let mut w = W::with_capacity(tag.len() + 3 + origin.len() + challenge.len() + rest.len());
    w.put(tag)
        .bytes8(origin.as_bytes())
        .bytes16(challenge)
        .put(rest);
    Some(w.0)
}
