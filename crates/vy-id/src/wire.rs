//! The bytes of Vy-ID's messages: numbers little-endian, a short text or
//! byte string with its length in one byte before it, a longer one with
//! two. One way to write each thing, and a reader that never reads past
//! what it was given.

/// Writes a message.
#[derive(Default)]
pub(crate) struct W(pub Vec<u8>);

impl W {
    pub fn new() -> W {
        W(Vec::with_capacity(256))
    }

    pub fn put(&mut self, bytes: &[u8]) -> &mut W {
        self.0.extend_from_slice(bytes);
        self
    }

    pub fn u8(&mut self, v: u8) -> &mut W {
        self.0.push(v);
        self
    }

    pub fn u32(&mut self, v: u32) -> &mut W {
        self.put(&v.to_le_bytes())
    }

    pub fn u64(&mut self, v: u64) -> &mut W {
        self.put(&v.to_le_bytes())
    }

    /// At most 255 bytes, their number in one byte first. Longer is cut:
    /// callers hold what they write under the limit.
    pub fn str8(&mut self, bytes: &[u8]) -> &mut W {
        let n = bytes.len().min(255);
        self.u8(n as u8).put(&bytes[..n])
    }

    /// At most 65 535 bytes, their number in two bytes first.
    pub fn bytes16(&mut self, bytes: &[u8]) -> &mut W {
        let n = bytes.len().min(65_535);
        self.put(&(n as u16).to_le_bytes()).put(&bytes[..n])
    }
}

/// Reads a message.
pub(crate) struct R<'a>(pub &'a [u8]);

impl<'a> R<'a> {
    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Some(head)
    }

    pub fn arr<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N).map(|b| {
            let mut out = [0u8; N];
            out.copy_from_slice(b);
            out
        })
    }

    pub fn u8(&mut self) -> Option<u8> {
        self.arr::<1>().map(|b| b[0])
    }

    pub fn u16(&mut self) -> Option<u16> {
        self.arr().map(u16::from_le_bytes)
    }

    pub fn u32(&mut self) -> Option<u32> {
        self.arr().map(u32::from_le_bytes)
    }

    pub fn u64(&mut self) -> Option<u64> {
        self.arr().map(u64::from_le_bytes)
    }

    pub fn str8(&mut self) -> Option<&'a [u8]> {
        let n = self.u8()?;
        self.take(usize::from(n))
    }

    pub fn bytes16(&mut self) -> Option<&'a [u8]> {
        let n = self.u16()?;
        self.take(usize::from(n))
    }

    /// Nothing is left.
    pub fn done(&self) -> bool {
        self.0.is_empty()
    }
}
