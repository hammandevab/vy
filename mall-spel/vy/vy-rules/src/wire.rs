//! A world as bytes, and bytes as a world.
//!
//! What goes between a page and its room is written and read by hand in
//! most games, once each way, and the field that was added on one side alone
//! is the bug one looks for longest. Here a struct says once what it holds,
//! with [`wire!`](crate::wire!), and one that forgets a field does not
//! build.
//!
//! Every number is little-endian. What is read is never trusted: a number
//! that is not finite, a list longer than what is left, an enum without
//! that kind are all `None`, and nothing panics.
//!
//! ```
//! use vy_rules::{wire, wire::{Reader, Wire}};
//!
//! #[derive(Clone, Debug, PartialEq)]
//! struct Hero { at: [f32; 2], life: u8, name: String }
//! wire!(struct Hero { at, life, name });
//!
//! #[derive(Clone, Debug, PartialEq)]
//! enum Order { Begin, Trade { with: u8, what: u16 }, Say(String) }
//! wire!(enum Order { 0 => Begin, 1 => Trade { with, what }, 2 => Say(words) });
//!
//! let order = Order::Trade { with: 3, what: 700 };
//! let bytes = order.to_bytes();
//! assert_eq!(bytes, [1, 3, 188, 2]);
//! assert_eq!(Order::from_bytes(&bytes), Some(order));
//! assert_eq!(Order::from_bytes(&[9]), None);
//! ```

use alloc::string::String;
use alloc::vec::Vec;

/// What is left to read.
#[derive(Clone, Debug)]
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    /// The next `n` bytes; `None`, and nothing is read, when there are
    /// fewer.
    pub fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    /// The next value.
    pub fn read<T: Wire>(&mut self) -> Option<T> {
        T::get(self)
    }

    /// A length of `least` bytes each or more, that what is left can hold.
    fn count(&mut self, least: usize) -> Option<usize> {
        let n = usize::from(self.read::<u16>()?);
        (n * least.max(1) <= self.0.len()).then_some(n)
    }
}

/// Something that goes over the wire.
pub trait Wire: Sized {
    /// Writes it after what is in `out`.
    fn put(&self, out: &mut Vec<u8>);
    /// Reads one, or `None` for bytes that are none.
    fn get(from: &mut Reader<'_>) -> Option<Self>;

    /// It alone, as bytes.
    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.put(&mut out);
        out
    }

    /// One that is all of `bytes`; `None` when something is left over too.
    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut from = Reader(bytes);
        let all = Self::get(&mut from)?;
        from.0.is_empty().then_some(all)
    }
}

macro_rules! numbers {
    ($($t:ty),*) => {$(
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }
            fn get(from: &mut Reader<'_>) -> Option<Self> {
                const N: usize = core::mem::size_of::<$t>();
                Some(<$t>::from_le_bytes(*from.bytes(N)?.first_chunk::<N>()?))
            }
        }
    )*};
}
numbers!(u8, i8, u16, i16, u32, i32, u64, i64, u128);

/// Finite: a number that is none spreads to all it touches, and the other
/// end chose it.
impl Wire for f32 {
    fn put(&self, out: &mut Vec<u8>) {
        self.to_bits().put(out);
    }
    fn get(from: &mut Reader<'_>) -> Option<Self> {
        from.read().map(f32::from_bits).filter(|v| v.is_finite())
    }
}

impl Wire for bool {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }
    fn get(from: &mut Reader<'_>) -> Option<Self> {
        match from.read::<u8>()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

impl Wire for () {
    fn put(&self, _: &mut Vec<u8>) {}
    fn get(_: &mut Reader<'_>) -> Option<Self> {
        Some(())
    }
}

impl<A: Wire, B: Wire> Wire for (A, B) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
    }
    fn get(from: &mut Reader<'_>) -> Option<Self> {
        Some((from.read()?, from.read()?))
    }
}

impl<A: Wire, B: Wire, C: Wire> Wire for (A, B, C) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
        self.2.put(out);
    }
    fn get(from: &mut Reader<'_>) -> Option<Self> {
        Some((from.read()?, from.read()?, from.read()?))
    }
}

impl<T: Wire, const N: usize> Wire for [T; N] {
    fn put(&self, out: &mut Vec<u8>) {
        self.iter().for_each(|v| v.put(out));
    }
    fn get(from: &mut Reader<'_>) -> Option<Self> {
        // As many as there are, or none: `from_fn` cannot stop half way.
        let mut bad = false;
        let all: [Option<T>; N] = core::array::from_fn(|_| {
            let one = if bad { None } else { from.read() };
            bad |= one.is_none();
            one
        });
        if bad {
            return None;
        }
        Some(all.map(|v| v.expect("each was read")))
    }
}

/// A byte that says whether there is one, and it.
impl<T: Wire> Wire for Option<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.is_some().put(out);
        if let Some(v) = self {
            v.put(out);
        }
    }
    fn get(from: &mut Reader<'_>) -> Option<Self> {
        Some(if from.read()? {
            Some(from.read()?)
        } else {
            None
        })
    }
}

/// How many, 65 535 at most, and each. A longer list is cut there: what is
/// meant to go over the wire is far shorter.
impl<T: Wire> Wire for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        let n = self.len().min(usize::from(u16::MAX));
        (n as u16).put(out);
        self.iter().take(n).for_each(|v| v.put(out));
    }
    fn get(from: &mut Reader<'_>) -> Option<Self> {
        // Room is made only for as many as the bytes can hold, whatever
        // number the other end wrote.
        let n = from.count(1)?;
        let mut all = Vec::with_capacity(n);
        for _ in 0..n {
            all.push(from.read()?);
        }
        Some(all)
    }
}

/// Its bytes in UTF-8, 65 535 at most, cut between two characters.
impl Wire for String {
    fn put(&self, out: &mut Vec<u8>) {
        let mut n = self.len().min(usize::from(u16::MAX));
        while !self.is_char_boundary(n) {
            n -= 1;
        }
        (n as u16).put(out);
        out.extend_from_slice(&self.as_bytes()[..n]);
    }
    fn get(from: &mut Reader<'_>) -> Option<Self> {
        let n = from.count(1)?;
        core::str::from_utf8(from.bytes(n)?).ok().map(String::from)
    }
}

/// Says how a struct or an enum goes over the wire: its fields in this
/// order, or its kinds with a number each. A field or a kind that is left
/// out does not build. A number that has been in use is never given to
/// another kind: an older page would take the one for the other.
///
/// ```
/// use vy_rules::wire;
/// struct Shot { from: [f32; 3], fast: f32 }
/// wire!(struct Shot { from, fast });
/// enum Kind { Bow, Staff(u8) }
/// wire!(enum Kind { 0 => Bow, 1 => Staff(level) });
/// ```
///
/// One that forgets a field:
///
/// ```compile_fail
/// use vy_rules::wire;
/// struct Shot { from: [f32; 3], fast: f32 }
/// wire!(struct Shot { from });
/// ```
#[macro_export]
macro_rules! wire {
    (struct $name:ident { $($field:ident),* $(,)? }) => {
        impl $crate::wire::Wire for $name {
            fn put(&self, _out: &mut $crate::wire::Bytes) {
                let Self { $($field),* } = self;
                $($crate::wire::Wire::put($field, _out);)*
            }
            fn get(_from: &mut $crate::wire::Reader<'_>) -> Option<Self> {
                $(let $field = _from.read()?;)*
                Some(Self { $($field),* })
            }
        }
    };
    (enum $name:ident { $(
        $n:literal => $kind:ident
        $({ $($field:ident),* $(,)? })?
        $(( $($part:ident),* $(,)? ))?
    ),* $(,)? }) => {
        impl $crate::wire::Wire for $name {
            fn put(&self, _out: &mut $crate::wire::Bytes) {
                match self {
                    $(Self::$kind $({ $($field),* })? $(( $($part),* ))? => {
                        _out.push($n);
                        $($($crate::wire::Wire::put($field, _out);)*)?
                        $($($crate::wire::Wire::put($part, _out);)*)?
                    })*
                }
            }
            fn get(_from: &mut $crate::wire::Reader<'_>) -> Option<Self> {
                match _from.read::<u8>()? {
                    $($n => {
                        $($(let $field = _from.read()?;)*)?
                        $($(let $part = _from.read()?;)*)?
                        Some(Self::$kind $({ $($field),* })? $(( $($part),* ))?)
                    })*
                    _ => None,
                }
            }
        }
    };
}

/// The list [`wire!`](crate::wire!) writes to, under a name that a crate
/// without `alloc` in scope can say.
#[doc(hidden)]
pub type Bytes = Vec<u8>;

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Default)]
    struct World {
        t: u32,
        at: [[f32; 3]; 2],
        name: Option<String>,
        shots: Vec<(u8, f32)>,
        quiet: bool,
    }
    wire!(struct World { t, at, name, shots, quiet });

    #[derive(Clone, Debug, PartialEq)]
    enum Order {
        Rest,
        Go { to: u8, fast: bool },
        Say(String, u16),
    }
    wire!(enum Order { 0 => Rest, 2 => Go { to, fast }, 7 => Say(words, to) });

    #[derive(Debug, PartialEq)]
    struct Nothing {}
    wire!(
        struct Nothing {}
    );

    fn world() -> World {
        World {
            t: 70_000,
            at: [[1.5, -2.0, 0.0], [f32::MIN_POSITIVE, 9e9, -0.0]],
            name: Some("Åsa".into()),
            shots: vec![(1, 0.5), (255, -3.25)],
            quiet: true,
        }
    }

    #[test]
    fn what_is_written_is_read() {
        let w = world();
        assert_eq!(World::from_bytes(&w.to_bytes()), Some(w));
        for order in [
            Order::Rest,
            Order::Go { to: 4, fast: true },
            Order::Say(String::new(), 9),
        ] {
            assert_eq!(Order::from_bytes(&order.to_bytes()), Some(order));
        }
        assert_eq!(Order::Go { to: 4, fast: true }.to_bytes(), [2, 4, 1]);
        assert_eq!(Nothing::from_bytes(&[]), Some(Nothing {}));
        assert_eq!((-5i16, 7u64).to_bytes().len(), 10);
    }

    /// Whatever the other end sends is read or refused, and no list makes
    /// room for more than there are bytes.
    #[test]
    fn anything_is_read_without_a_panic() {
        let whole = world().to_bytes();
        for n in 0..whole.len() {
            assert_eq!(World::from_bytes(&whole[..n]), None, "{n} bytes");
        }
        let mut more = whole.clone();
        more.push(0);
        assert_eq!(World::from_bytes(&more), None, "a byte too many");
        let mut seed = 3u32;
        for _ in 0..20_000 {
            let mut bytes = whole.clone();
            for _ in 0..3 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let at = (seed >> 8) as usize % bytes.len();
                bytes[at] = seed as u8;
            }
            if let Some(w) = World::from_bytes(&bytes) {
                assert!(w.at.iter().flatten().all(|v| v.is_finite()));
            }
        }
        assert_eq!(f32::from_bytes(&f32::NAN.to_bytes()), None);
        assert_eq!(bool::from_bytes(&[2]), None);
        assert_eq!(<Vec<()>>::from_bytes(&[255, 255]), None);
        assert_eq!(Order::from_bytes(&[1]), None);
        assert_eq!(String::from_bytes(&[2, 0, 0xC3, 0x28]), None);
    }

    #[test]
    fn what_is_too_long_is_cut_whole() {
        let long = "å".repeat(40_000);
        let read = String::from_bytes(&long.to_bytes()).unwrap();
        assert_eq!(read.len(), 65_534);
        assert!(long.starts_with(&read));
        let many = vec![7u8; 70_000];
        assert_eq!(
            <Vec<u8>>::from_bytes(&many.to_bytes()).unwrap().len(),
            65_535
        );
    }
}
