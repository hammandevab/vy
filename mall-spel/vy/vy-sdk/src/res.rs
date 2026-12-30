//! The package's own files (SPEC appendix L.32), ABI 1.9: raw data beside
//! the module, as figures and levels are, read when the page needs it. A
//! module is at most 8 MB and is compiled whole before its first frame; a
//! package's files are 192 MB together, 32 MB each at most, and one that is
//! not read costs nothing.
//!
//! A file is a resource of the manifest whose name has no image's or font's
//! ending (`.vyt`, `.bin`), and its [`ResourceId`] is its place in the list.
//! Each byte read is paid for (SPEC-L.32.3), so a large file is read over a
//! few frames:
//!
//! ```ignore
//! // Once: let mut file = File::open(BEAR)?;
//! if !file.ready() {
//!     file.read_next(File::A_FRAME)?;
//!     return Ok(()); // the next frame goes on
//! }
//! let bear = Figure::new(file.keep(), BEAR_IMAGE)?;
//! ```

use alloc::vec::Vec;

use crate::error::{check, VyError};
use crate::prelude::ResourceId;
use crate::raw;

/// A file being read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    id: ResourceId,
    size: usize,
    bytes: Vec<u8>,
}

impl File {
    /// What one frame can read beside its other work: a megabyte, an eighth
    /// of its budget in Vy's own client (SPEC-L.32.3).
    pub const A_FRAME: usize = 1 << 20;

    /// The file `id` and how large it is, with nothing read. `Resource`
    /// when the package has no raw data by that id.
    pub fn open(id: ResourceId) -> Result<File, VyError> {
        // SAFETY: with `max` 0 nothing is written at `dst_ptr`.
        let size = check(unsafe { raw::res_read(i32::from(id.0), 0, core::ptr::null_mut(), 0) })?;
        Ok(File {
            id,
            size: size as usize,
            bytes: Vec::new(),
        })
    }

    /// The file's size in bytes.
    pub fn size(&self) -> usize {
        self.size
    }

    /// How many of its bytes have been read.
    pub fn done(&self) -> usize {
        self.bytes.len()
    }

    /// The whole file is read.
    pub fn ready(&self) -> bool {
        self.bytes.len() == self.size
    }

    /// Reads on, `most` bytes at most; true when the whole file is read.
    pub fn read_next(&mut self, most: usize) -> Result<bool, VyError> {
        let at = self.bytes.len();
        let n = most.min(self.size - at);
        if n > 0 {
            self.bytes.reserve_exact(self.size - at);
            let (from, len) = (at as i32, n as i32);
            // SAFETY: the vector has room for `n` bytes after the `at` it
            // holds, and the host writes them when it answers `n`.
            let got = check(unsafe {
                let dst = self.bytes.as_mut_ptr().add(at);
                raw::res_read(i32::from(self.id.0), from, dst, len)
            })?;
            // SAFETY: as above; never more than was asked for.
            unsafe { self.bytes.set_len(at + n.min(got as usize)) };
        }
        Ok(self.ready())
    }

    /// What has been read, the whole file when [`File::ready`].
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// What has been read, kept for as long as the page lives: what a
    /// [`crate::figure::Figure`] or an [`crate::asset::Asset`] reads from.
    pub fn keep(self) -> &'static [u8] {
        self.bytes.leak()
    }
}

/// Whether resource `id`, a file or an image, is here (SPEC-M.4.1). One
/// from the manifest's `later` on may still be on its way when the page
/// starts: until this says true it can be neither read, drawn nor played,
/// each of which is `Resource`. The page asks again in a later frame, so
/// one that waits for a level keeps asking for frames:
///
/// ```ignore
/// if !res::all_ready(CAVE)? {
///     vy_sdk::request_frame();
///     return self.draw_loading();
/// }
/// ```
///
/// Any other resource is here from the start.
pub fn ready(id: ResourceId) -> Result<bool, VyError> {
    // SAFETY: nothing but a number is passed.
    Ok(check(unsafe { raw::res_ready(i32::from(id.0)) })? != 0)
}

/// Whether all of `ids` are here. Each is asked about, so that a client
/// that fetches first what the page waits for knows of them all.
pub fn all_ready(ids: impl IntoIterator<Item = ResourceId>) -> Result<bool, VyError> {
    let mut all = true;
    for id in ids {
        all &= ready(id)?;
    }
    Ok(all)
}

/// The whole file `id` at once: for a small one.
pub fn read(id: ResourceId) -> Result<Vec<u8>, VyError> {
    let mut file = File::open(id)?;
    file.read_next(usize::MAX)?;
    Ok(file.into_bytes())
}

/// The bytes of file `id` from byte `at` on, as many as `to` holds and
/// the file has: how many that was.
pub fn read_at(id: ResourceId, at: usize, to: &mut [u8]) -> Result<usize, VyError> {
    let at = i32::try_from(at).map_err(|_| VyError::Arg)?;
    let len = i32::try_from(to.len()).map_err(|_| VyError::Arg)?;
    if len == 0 {
        return Ok(0);
    }
    // SAFETY: `to` has room for `len` bytes, the most that are written.
    let got = check(unsafe { raw::res_read(i32::from(id.0), at, to.as_mut_ptr(), len) })?;
    Ok(got as usize)
}
