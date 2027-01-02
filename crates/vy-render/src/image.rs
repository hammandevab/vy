//! Straight-alpha RGBA8 image, PNG encoding, PNG and WebP decoding, and the
//! per-package image cache behind `IMAGE` (SPEC-6.5.1).

use crate::raster::MAX_CANVAS_SIDE_PX;
use std::fmt;
use vy_abi::limits;

/// Largest decoded image memory one package may hold in the host: one
/// maximal image (8192 × 8192 × 4 bytes, SPEC-6.5.1). A decode that would
/// push the cache past it has the images not drawn for the longest let go,
/// and fails with `E_RESOURCE` when the frame draws too much for that, so a
/// package cannot make the host hold more than this however many resources
/// it ships (SPEC-9.3.1, SPEC-9.3.11). Host policy, not ABI.
pub const MAX_IMAGE_CACHE_BYTES: usize =
    limits::MAX_IMAGE_SIDE_PX as usize * limits::MAX_IMAGE_SIDE_PX as usize * 4;

/// An 8-bit RGBA image with straight (non-premultiplied) alpha, rows top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbaImage {
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
    /// `width * height * 4` bytes, `RGBA` per pixel.
    pub data: Vec<u8>,
}

/// PNG encode or decode failure.
#[derive(Debug)]
pub struct PngError(String);

impl fmt::Display for PngError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PngError {}

/// What a WebP may have beside its picture's own pixels, at most: headers,
/// a colour profile, what a camera writes.
const WEBP_SPARE_BYTES: usize = 256 * 1024;

impl RgbaImage {
    /// Transparent black image.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![0; (width as usize) * (height as usize) * 4],
        }
    }

    /// Pixel at `(x, y)` as `[r, g, b, a]`, or `None` outside the image.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        Some([
            self.data[i],
            self.data[i + 1],
            self.data[i + 2],
            self.data[i + 3],
        ])
    }

    /// Encode as 8-bit RGBA PNG. Same image, same bytes (SPEC-11.3.1).
    pub fn encode_png(&self) -> Result<Vec<u8>, PngError> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, self.width, self.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_compression(png::Compression::Balanced);
            let mut w = enc.write_header().map_err(|e| PngError(e.to_string()))?;
            w.write_image_data(&self.data)
                .map_err(|e| PngError(e.to_string()))?;
            w.finish().map_err(|e| PngError(e.to_string()))?;
        }
        Ok(out)
    }

    /// Decode a PNG of any colour type into straight-alpha RGBA8.
    ///
    /// A header declaring a side above [`MAX_CANVAS_SIDE_PX`] (what `render`
    /// can have written) is refused before any pixel buffer is allocated, so
    /// a crafted 16-byte header cannot make the host allocate gigabytes.
    /// Package resources go through [`ImageCache`] and the stricter limit of
    /// SPEC-6.5.1.
    pub fn decode_png(bytes: &[u8]) -> Result<Self, PngError> {
        Self::decode_png_within(bytes, Some(MAX_CANVAS_SIDE_PX)).map_err(|e| match e {
            ImageError::Decode(s) => PngError(s),
            other => PngError(format!("{other}")),
        })
    }

    /// Decode a resource's image, a PNG or a WebP by what its first bytes
    /// say (SPEC-4.1.5), refusing one whose header declares a side above
    /// `max_side` before any pixel buffer is allocated (SPEC-6.5.1). The
    /// media type in the manifest is checked against the header where the
    /// package is read (`vy_manifest::Manifest::resource_problems`).
    fn decode_within(bytes: &[u8], max_side: u32) -> Result<Self, ImageError> {
        if bytes.starts_with(b"RIFF") {
            Self::decode_webp_within(bytes, max_side)
        } else {
            Self::decode_png_within(bytes, Some(max_side))
        }
    }

    /// Decode a WebP into straight-alpha RGBA8: lossy or lossless, with or
    /// without alpha. An animated one is refused: an image has one picture.
    ///
    /// The same file gives the same pixels everywhere (SPEC-11.3.1): both
    /// kinds are decoded in integers, and the lossy one's colours at half
    /// the size are brought up as the format's own library does it.
    pub fn decode_webp(bytes: &[u8]) -> Result<Self, ImageError> {
        Self::decode_webp_within(bytes, MAX_CANVAS_SIDE_PX)
    }

    /// As [`RgbaImage::decode_webp`], with a panic in the decoder turned
    /// into a refusal as for a PNG.
    fn decode_webp_within(bytes: &[u8], max_side: u32) -> Result<Self, ImageError> {
        std::panic::catch_unwind(|| Self::decode_webp_unguarded(bytes, max_side)).unwrap_or_else(
            |_| {
                Err(ImageError::Decode(
                    "the WebP decoder failed on this file".to_string(),
                ))
            },
        )
    }

    fn decode_webp_unguarded(bytes: &[u8], max_side: u32) -> Result<Self, ImageError> {
        let bad = |what: String| ImageError::Decode(format!("WebP: {what}"));
        let failed = |e: image_webp::DecodingError| bad(e.to_string());
        let mut dec = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).map_err(failed)?;
        let (width, height) = dec.dimensions();
        if width > max_side || height > max_side {
            return Err(ImageError::TooLarge {
                width,
                height,
                max_side,
            });
        }
        if dec.is_animated() {
            return Err(bad("animated".to_string()));
        }
        // The decoder makes room for a lossy frame of the size the frame
        // says it has, and only then looks at whether that is the image's.
        if webp_frame(bytes).is_some_and(|frame| frame != (width, height)) {
            return Err(bad("the frame is not of the image's size".to_string()));
        }
        // What the file carries beside its picture is not read, and what it
        // says of its own size is not allocated on its word.
        dec.set_memory_limit(bytes.len());
        let pixels = width as usize * height as usize;
        // A lossless file may carry tables of codes for every four pixels
        // by four, and says how many itself: one of 1 x 1 pixels made the
        // decoder take a gigabyte. No picture needs more bytes than its own
        // pixels and a little (granskning 0200, fynd 4).
        if bytes.len() > WEBP_SPARE_BYTES + 5 * pixels {
            return Err(bad("larger than its picture can be".to_string()));
        }
        let alpha = dec.has_alpha();
        let mut data = vec![0; pixels * if alpha { 4 } else { 3 }];
        dec.read_image(&mut data).map_err(failed)?;
        if !alpha {
            data = data
                .chunks_exact(3)
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect();
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    /// Decode a PNG, refusing one whose header declares a side above
    /// `max_side` before any pixel buffer is allocated (SPEC-6.5.1).
    fn decode_png_within(bytes: &[u8], max_side: Option<u32>) -> Result<Self, ImageError> {
        check_png_chunks(bytes)?;
        Self::decode_png_guarded(bytes, max_side)
    }

    /// The decoder itself, with a panic in it turned into a refusal: the
    /// bytes are a page's, decoded where the page runs (its tab process in
    /// the client, the process itself in `vy-cli`), and a panic there ends
    /// the page over one bad image instead of refusing the image
    /// (SPEC-6.5.1). [`check_png_chunks`] refuses the input known to make
    /// `png` 0.18 panic; this catches what is not known yet.
    fn decode_png_guarded(bytes: &[u8], max_side: Option<u32>) -> Result<Self, ImageError> {
        std::panic::catch_unwind(|| Self::decode_png_unguarded(bytes, max_side)).unwrap_or_else(
            |_| {
                Err(ImageError::Decode(
                    "the PNG decoder failed on this file".to_string(),
                ))
            },
        )
    }

    fn decode_png_unguarded(bytes: &[u8], max_side: Option<u32>) -> Result<Self, ImageError> {
        let decode_err = |e: png::DecodingError| ImageError::Decode(e.to_string());
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(png::Transformations::normalize_to_color8());
        let header = dec.read_header_info().map_err(decode_err)?;
        let (width, height) = (header.width, header.height);
        if let Some(max) = max_side {
            if width > max || height > max {
                return Err(ImageError::TooLarge {
                    width,
                    height,
                    max_side: max,
                });
            }
        }
        let mut reader = dec.read_info().map_err(decode_err)?;
        let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
        let info = reader.next_frame(&mut buf).map_err(decode_err)?;
        buf.truncate(info.buffer_size());
        let data = match info.color_type {
            png::ColorType::Rgba => buf,
            png::ColorType::Rgb => buf
                .chunks_exact(3)
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect(),
            png::ColorType::GrayscaleAlpha => buf
                .chunks_exact(2)
                .flat_map(|p| [p[0], p[0], p[0], p[1]])
                .collect(),
            png::ColorType::Grayscale => buf.iter().flat_map(|&v| [v, v, v, 255]).collect(),
            other => {
                return Err(ImageError::Decode(format!(
                    "unsupported PNG colour type {other:?}"
                )))
            }
        };
        Ok(Self {
            width: info.width,
            height: info.height,
            data,
        })
    }
}

/// The size a WebP's lossy frame says it has in its own header, the first
/// one in the file; `None` for a file without one.
fn webp_frame(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut rest = bytes.get(12..)?;
    loop {
        let head = rest.get(..8)?;
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        if &head[..4] == b"VP8 " {
            let b = rest.get(8 + 6..8 + 10)?;
            let side = |i: usize| u32::from(u16::from_le_bytes([b[i], b[i + 1]]) & 0x3fff);
            return Some((side(0), side(2)));
        }
        // A chunk of an odd length has a byte after it.
        rest = rest.get(8usize.checked_add(len)?.checked_add(len & 1)?..)?;
    }
}

/// Refuse a PNG whose chunks before the image data are malformed in a way
/// the decoder does not refuse itself. `png` 0.18.1 expands a palette three
/// bytes at a time and panics on a `PLTE` chunk that is not whole RGB
/// entries (found by the nightly fuzz run, `fuzz/artifacts/png/`). A
/// truncated file is left to the decoder, which reports it.
fn check_png_chunks(bytes: &[u8]) -> Result<(), ImageError> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    const INDEXED: u8 = 3;
    let bad = |what: &str| ImageError::Decode(format!("PNG: {what}"));
    let Some(mut rest) = bytes.strip_prefix(&SIGNATURE) else {
        return Err(bad("not a PNG file"));
    };
    let mut colour_type = None;
    let mut palette_entries = None;
    while let Some(head) = rest.get(..8) {
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let Some(body) = rest.get(8..).and_then(|r| r.get(..len)) else {
            break;
        };
        match &head[4..8] {
            b"IHDR" => {
                if len != 13 {
                    return Err(bad("IHDR is not 13 bytes"));
                }
                colour_type = Some(body[9]);
            }
            b"PLTE" => {
                if len == 0 || !len.is_multiple_of(3) || len > 256 * 3 {
                    return Err(bad("PLTE is not 1 to 256 whole RGB entries"));
                }
                palette_entries = Some(len / 3);
            }
            b"tRNS" if colour_type == Some(INDEXED) => match palette_entries {
                Some(entries) if len <= entries => {}
                _ => return Err(bad("tRNS does not fit the palette")),
            },
            b"IDAT" | b"IEND" => break,
            _ => {}
        }
        // Length, type, body and CRC.
        rest = rest.get(len + 12..).unwrap_or(&[]);
    }
    Ok(())
}

/// One package resource as the host holds it before decoding: the bytes and,
/// for an image, the size the manifest declares for it (SPEC-8.1.2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resource {
    /// The file's bytes.
    pub bytes: Vec<u8>,
    /// `(w, h)` from the manifest, checked against the decoded image
    /// (SPEC-6.5.1); `None` when the caller did not state one.
    pub pixels: Option<(u32, u32)>,
}

impl Resource {
    /// A resource with no declared size.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            pixels: None,
        }
    }

    /// The size that says a resource is raw data and no image: no image is
    /// 0 pixels wide.
    pub const DATA: (u32, u32) = (0, 0);

    /// The size to give a resource of media type `mime` that the manifest
    /// declares `w` and `h` for: [`Resource::DATA`] for raw data, which a
    /// page reads (SPEC-L.32.1) and nothing draws.
    pub fn declared(mime: &str, w: Option<u32>, h: Option<u32>) -> Option<(u32, u32)> {
        if mime == "application/octet-stream" {
            Some(Self::DATA)
        } else {
            w.zip(h)
        }
    }

    /// Raw data with none of its bytes: what an [`ImageCache`] has of it.
    pub fn data() -> Self {
        Self::with_size(Vec::new(), Self::DATA.0, Self::DATA.1)
    }

    /// True for raw data ([`Resource::declared`]).
    pub fn is_data(&self) -> bool {
        self.pixels == Some(Self::DATA)
    }

    /// A resource the manifest says is `w` × `h` pixels.
    pub fn with_size(bytes: Vec<u8>, w: u32, h: u32) -> Self {
        Self {
            bytes,
            pixels: Some((w, h)),
        }
    }
}

/// Why an image resource cannot be drawn. Every variant is `E_RESOURCE` on
/// the ABI (SPEC-A.1.1: "unknown resource id or wrong type").
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageError {
    /// Resource id 0 (the module itself, SPEC-4.5.1) or past the last resource.
    Unknown,
    /// Width or height above the side limit (`MAX_IMAGE_SIDE_PX` for a
    /// resource, SPEC-6.5.1; `MAX_CANVAS_SIDE_PX` for `decode_png`);
    /// nothing was decoded.
    TooLarge {
        /// Declared width.
        width: u32,
        /// Declared height.
        height: u32,
        /// The limit that was exceeded.
        max_side: u32,
    },
    /// Still on its way (SPEC-M.4.2).
    Coming,
    /// Neither a PNG nor a WebP, or one that does not decode. AVIF
    /// (SPEC-4.1.5) is not decoded and lands here.
    Decode(String),
    /// Decoding would push the package past [`MAX_IMAGE_CACHE_BYTES`].
    CacheFull,
    /// The decoded size is not what the manifest declared (SPEC-8.1.2,
    /// SPEC-6.5.1); nothing is kept.
    SizeMismatch {
        /// Decoded width and height.
        actual: (u32, u32),
        /// Declared width and height.
        declared: (u32, u32),
    },
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => f.write_str("unknown resource id"),
            Self::Coming => f.write_str("still on its way (SPEC-M.4.2)"),
            Self::TooLarge {
                width,
                height,
                max_side,
            } => {
                write!(f, "{width}x{height} px exceeds {max_side} px per side")?;
                if *max_side == limits::MAX_IMAGE_SIDE_PX {
                    f.write_str(" (SPEC-6.5.1)")?;
                }
                Ok(())
            }
            Self::Decode(s) => write!(f, "cannot decode image: {s}"),
            Self::CacheFull => write!(
                f,
                "decoded images would exceed {} bytes",
                MAX_IMAGE_CACHE_BYTES
            ),
            Self::SizeMismatch { actual, declared } => write!(
                f,
                "{}x{} px but the manifest says {}x{} (SPEC-8.1.2)",
                actual.0, actual.1, declared.0, declared.1
            ),
        }
    }
}

impl ImageError {
    /// The ABI status code every image refusal maps to.
    pub fn code(&self) -> i32 {
        vy_abi::err::E_RESOURCE
    }
}

impl std::error::Error for ImageError {}

enum Slot {
    /// Raw resource bytes, not yet touched by `dl_image`.
    Raw(Resource),
    /// Decoded on first use.
    Ready(RgbaImage),
    /// Refused on first use; the raw length is kept for accounting.
    Failed(ImageError),
    /// No room for it beside what the frame draws. It is tried again the
    /// next time it is drawn, when the page may have moved on. (One whose
    /// size the manifest does not say has failed for good: it would be
    /// decoded in vain, and that is not charged.)
    Full(Resource),
}

/// The frames in which at most a cache's worth is decoded again: two
/// seconds, of a page that is drawn sixty times in each.
const AGAIN_FRAMES: u64 = 120;

/// The bytes an image of `w` by `h` pixels is decoded to.
fn decoded_len(w: u32, h: u32) -> usize {
    (w as usize).saturating_mul(h as usize).saturating_mul(4)
}

/// Image resources of one package, decoded lazily at the first `dl_image`
/// that names them and cached while there is room (SPEC-6.5.1, SPEC-9.3.11).
///
/// `resources[i]` is resource id `i + 1`; id 0 is the module itself
/// (SPEC-4.5.1) and never an image. A failed decode is cached too, so a bad
/// resource costs the host one attempt, not one per frame.
pub struct ImageCache {
    slots: Vec<Slot>,
    /// The bytes of what is decoded, to decode it again from: an image that
    /// is not drawn gives up its room to one that is (SPEC-9.3.11).
    packed: Vec<Option<Resource>>,
    /// The frame each was last drawn in, by [`ImageCache::begin_frame`], and
    /// those that have been decoded before.
    used: Vec<u64>,
    before: Vec<bool>,
    frame: u64,
    /// What has been decoded again, and since which frame it is counted.
    again: (u64, usize),
    /// Let go since [`ImageCache::take_dropped`].
    dropped: Vec<bool>,
    /// Those a copy is to let go of at its next frame, and their bytes.
    going: Vec<bool>,
    going_bytes: usize,
    /// The most bytes of decoded pixels it holds.
    most: usize,
    pub(crate) decoded_bytes: usize,
    decodes: u32,
    generation: u64,
    id: u64,
    /// The page's 3D models (SPEC-D.4.4), held with its images: both are
    /// what whoever draws the page's lists has of it.
    pub models: crate::Models,
    /// Each image's smaller sizes for the 3D layer (SPEC-D.7.3), made the
    /// first time a mesh draws it and kept with it. They are not counted
    /// in [`MAX_IMAGE_CACHE_BYTES`]: at most a third of the image's
    /// decoded bytes (four bytes a texel, a third of its pixels), so a
    /// page's images with all their smaller sizes stay under 1.34 times
    /// the limit.
    mips: Vec<std::sync::OnceLock<crate::scene3d::Mips>>,
    /// The page's sealed text as the window's process drew it (SPEC
    /// appendix K): never set from what a page gives.
    pub sealed: crate::sealed::Sealed,
    /// The images' parts as `PICTURE` draws them, filtered to the sizes
    /// they are drawn at (SPEC-L.35), outside [`MAX_IMAGE_CACHE_BYTES`]:
    /// at most [`crate::picture::MAX_PICTURE_BYTES`] and one canvas.
    pub(crate) pictures: crate::picture::Pictures,
}

/// The source of [`ImageCache::generation`]: unique across every cache
/// of the process.
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub(crate) fn next_generation() -> u64 {
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl ImageCache {
    /// Cache over the package's resources, nothing decoded yet.
    pub fn new(resources: Vec<Resource>) -> Self {
        Self {
            mips: (0..resources.len())
                .map(|_| std::sync::OnceLock::new())
                .collect(),
            packed: (0..resources.len()).map(|_| None).collect(),
            used: vec![0; resources.len()],
            before: vec![false; resources.len()],
            frame: 0,
            again: (0, 0),
            dropped: vec![false; resources.len()],
            going: vec![false; resources.len()],
            going_bytes: 0,
            most: MAX_IMAGE_CACHE_BYTES,
            slots: resources.into_iter().map(Slot::Raw).collect(),
            decoded_bytes: 0,
            decodes: 0,
            generation: next_generation(),
            id: next_generation(),
            models: crate::Models::default(),
            sealed: crate::sealed::Sealed::default(),
            pictures: crate::picture::Pictures::default(),
        }
    }

    /// Cache over resources with no declared sizes.
    pub fn from_bytes(resources: Vec<Vec<u8>>) -> Self {
        Self::new(resources.into_iter().map(Resource::new).collect())
    }

    /// A cache of `count` resources with no bytes at all: every id draws
    /// the placeholder until [`ImageCache::set_decoded`] fills it. The
    /// main process holds one per tab, filled with the pixels the tab
    /// process decoded (SPEC-9.1.2: it rasterizes, the tab decodes).
    pub fn empty(count: usize) -> Self {
        Self {
            slots: (0..count)
                .map(|_| Slot::Failed(ImageError::Unknown))
                .collect(),
            packed: (0..count).map(|_| None).collect(),
            used: vec![0; count],
            before: vec![false; count],
            frame: 0,
            again: (0, 0),
            dropped: vec![false; count],
            going: vec![false; count],
            going_bytes: 0,
            most: MAX_IMAGE_CACHE_BYTES,
            decoded_bytes: 0,
            decodes: 0,
            generation: next_generation(),
            id: next_generation(),
            models: crate::Models::default(),
            mips: (0..count).map(|_| std::sync::OnceLock::new()).collect(),
            sealed: crate::sealed::Sealed::default(),
            pictures: crate::picture::Pictures::default(),
        }
    }

    /// Resource `id` is on its way (SPEC-M.4.1): nothing is drawn with it
    /// before [`ImageCache::set_raw`].
    pub fn set_coming(&mut self, id: u16) {
        self.set(id, Slot::Failed(ImageError::Coming));
    }

    /// Resource `id` is here, to be decoded when it is first drawn.
    pub fn set_raw(&mut self, id: u16, resource: Resource) {
        self.set(id, Slot::Raw(resource));
    }

    fn set(&mut self, id: u16, slot: Slot) {
        if let Some(at) = Self::index(id).and_then(|i| self.slots.get_mut(i)) {
            *at = slot;
        }
    }

    /// What the window's process drew for the page's sealed text (SPEC
    /// appendix K): a new generation, so that whoever keeps a drawn frame
    /// draws the next one again.
    pub fn set_sealed(&mut self, sealed: crate::sealed::Sealed) {
        self.sealed = sealed;
        self.generation = next_generation();
    }

    /// Put an already decoded image behind resource `id`. False, and
    /// nothing kept, for an id outside the package, for an image already
    /// in place, or when the pixels would push the cache past what it may
    /// hold (SPEC-9.3.11: the limit is the same whoever decoded).
    pub fn set_decoded(&mut self, id: u16, image: RgbaImage) -> bool {
        let Some(i) = Self::index(id).filter(|&i| i < self.slots.len()) else {
            return false;
        };
        if self.going[i] {
            // It was to go, and is drawn again after all.
            self.drop_decoded(id);
        }
        if matches!(self.slots[i], Slot::Ready(_)) {
            return false;
        }
        let expected = (image.width as usize) * (image.height as usize) * 4;
        if image.data.len() != expected
            || image.width > limits::MAX_IMAGE_SIDE_PX
            || image.height > limits::MAX_IMAGE_SIDE_PX
            || image.data.len() > self.most.saturating_sub(self.decoded_bytes)
        {
            return false;
        }
        self.decoded_bytes += image.data.len();
        self.slots[i] = Slot::Ready(image);
        self.generation = next_generation();
        true
    }

    /// A number that is the same for two calls exactly when nothing
    /// [`ImageCache::get`] answers changed in between and the cache is
    /// the same one: unique per cache, and new after every decode or
    /// [`ImageCache::set_decoded`]. The damage tracking of
    /// [`crate::Renderer`] repaints everything when it moves.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// A number unique to this cache in the process. A decoded image never
    /// changes behind its id ([`ImageCache::set_decoded`] refuses a second
    /// one while the first is held), so (cache id, resource id) names its
    /// pixels for as long as [`ImageCache::get`] has them: what the GL path
    /// keys its textures on, and lets go of them by.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Number of resources in the package (ids `1..=count`).
    pub fn resource_count(&self) -> usize {
        self.slots.len()
    }

    /// Decode attempts made so far; a cache hit makes none.
    pub fn decodes(&self) -> u32 {
        self.decodes
    }

    /// Bytes of decoded pixels held.
    pub fn decoded_bytes(&self) -> usize {
        self.decoded_bytes
    }

    fn index(id: u16) -> Option<usize> {
        usize::from(id).checked_sub(1)
    }

    /// Hold at most `bytes` of decoded pixels, for a host with less than
    /// [`MAX_IMAGE_CACHE_BYTES`] to give.
    pub fn hold_at_most(&mut self, bytes: usize) {
        self.most = bytes.min(MAX_IMAGE_CACHE_BYTES);
    }

    /// A new frame: what the last ones drew and this one does not may give
    /// up its room (SPEC-9.3.11). By the frame and not by the list: a page
    /// has as many lists a frame as it likes, and decoding is not charged.
    pub fn begin_frame(&mut self) {
        self.frame += 1;
        for i in 0..self.going.len() {
            if self.going[i] {
                self.drop_decoded(i as u16 + 1);
            }
        }
    }

    /// The images let go since the last call, for whoever holds copies.
    pub fn take_dropped(&mut self) -> Vec<u16> {
        let gone = |(i, d): (usize, &mut bool)| std::mem::take(d).then_some(i as u16 + 1);
        self.dropped
            .iter_mut()
            .enumerate()
            .filter_map(gone)
            .collect()
    }

    /// In a copy: the image behind `id` is let go at the next
    /// [`ImageCache::begin_frame`], for the list that is shown until then
    /// may draw it. Its room is free at once; at most one cache's worth is
    /// held like this.
    pub fn let_go(&mut self, id: u16) {
        let Some(i) = Self::index(id).filter(|&i| i < self.slots.len()) else {
            return;
        };
        let Slot::Ready(img) = &self.slots[i] else {
            return;
        };
        let len = img.data.len();
        if self.going[i] {
            return;
        }
        if self.going_bytes + len > self.most {
            self.drop_decoded(id);
            return;
        }
        self.going[i] = true;
        self.going_bytes += len;
        self.decoded_bytes = self.decoded_bytes.saturating_sub(len);
    }

    /// Let go of the decoded image behind `id`; its resource, where the
    /// cache has it, is decoded again when it is drawn.
    fn drop_decoded(&mut self, id: u16) {
        let i = usize::from(id) - 1;
        let Slot::Ready(img) = &self.slots[i] else {
            return;
        };
        let held = if std::mem::take(&mut self.going[i]) {
            &mut self.going_bytes
        } else {
            &mut self.decoded_bytes
        };
        *held = held.saturating_sub(img.data.len());
        self.slots[i] = match self.packed[i].take() {
            Some(resource) => Slot::Raw(resource),
            None => Slot::Failed(ImageError::Unknown),
        };
        self.mips[i] = std::sync::OnceLock::new();
        self.generation = next_generation();
    }

    /// The room there is for `len` more bytes, made where it can be: the
    /// images not drawn for the longest go first, and none that this frame
    /// has drawn.
    fn room_for(&mut self, len: usize) -> usize {
        let room = |c: &Self| c.most.saturating_sub(c.decoded_bytes);
        if room(self) >= len {
            return room(self);
        }
        let mut idle: Vec<(u64, usize, usize)> = (0..self.slots.len())
            .filter(|&i| self.used[i] < self.frame && self.packed[i].is_some())
            .filter_map(|i| match &self.slots[i] {
                Slot::Ready(img) => Some((self.used[i], i, img.data.len())),
                _ => None,
            })
            .collect();
        if room(self) + idle.iter().map(|x| x.2).sum::<usize>() < len {
            return room(self);
        }
        idle.sort_unstable();
        for (_, i, _) in idle {
            if room(self) >= len {
                break;
            }
            self.drop_decoded(i as u16 + 1);
            self.dropped[i] = true;
        }
        room(self)
    }

    /// Whether `len` bytes may be decoded again now. Decoding is not
    /// charged, so what a page has decoded over and over has a pace of its
    /// own: a cache's worth in [`AGAIN_FRAMES`].
    fn may_again(&mut self, len: usize) -> bool {
        if self.frame - self.again.0 >= AGAIN_FRAMES {
            self.again = (self.frame, 0);
        }
        let fits = self.again.1 + len <= self.most;
        if fits {
            self.again.1 += len;
        }
        fits
    }

    /// Make sure resource `id` is decoded or marked failed. Returns the number
    /// of resource bytes the host read to do so: the whole resource on a
    /// decode attempt, 0 on a cache hit or when only the header was read.
    pub fn ensure(&mut self, id: u16) -> usize {
        let Some(i) = Self::index(id).filter(|&i| i < self.slots.len()) else {
            return 0;
        };
        self.used[i] = self.frame;
        let (Slot::Raw(raw) | Slot::Full(raw)) = &mut self.slots[i] else {
            return 0;
        };
        let resource = std::mem::take(raw);
        // What the manifest says of its size is enough to know that there
        // is no room: it is not decoded in vain, frame after frame.
        let says = resource.pixels.map_or(0, |(w, h)| decoded_len(w, h));
        let paced = !self.before[i] || self.may_again(says);
        let mut room = if paced { self.room_for(says) } else { 0 };
        if says > room {
            self.slots[i] = Slot::Full(resource);
            return 0;
        }
        self.decodes += 1;
        let Resource { bytes: raw, pixels } = &resource;
        let pixels = *pixels;
        let decoded = RgbaImage::decode_within(raw, limits::MAX_IMAGE_SIDE_PX);
        if let Ok(img) = &decoded {
            room = self.room_for(img.data.len());
        }
        let (outcome, cost) = match decoded {
            Err(e @ ImageError::TooLarge { .. }) => (Slot::Failed(e), 0),
            Err(e) => (Slot::Failed(e), raw.len()),
            Ok(img) if pixels.is_some_and(|p| p != (img.width, img.height)) => (
                Slot::Failed(ImageError::SizeMismatch {
                    actual: (img.width, img.height),
                    declared: pixels.unwrap_or_default(),
                }),
                raw.len(),
            ),
            Ok(img) if img.data.len() > room => (Slot::Failed(ImageError::CacheFull), raw.len()),
            Ok(img) => {
                self.decoded_bytes += img.data.len();
                (Slot::Ready(img), raw.len())
            }
        };
        if let Slot::Ready(img) = &outcome {
            self.before[i] = true;
            self.packed[i] = Some(Resource {
                pixels: Some((img.width, img.height)),
                ..resource
            });
        }
        self.slots[i] = outcome;
        self.generation = next_generation();
        cost
    }

    /// The decoded image, or why it is not available. A resource that has not
    /// been through [`ImageCache::ensure`] is reported as `Unknown` to the
    /// rasterizer, which then draws nothing for it.
    pub fn get(&self, id: u16) -> Result<&RgbaImage, ImageError> {
        match Self::index(id).and_then(|i| self.slots.get(i)) {
            Some(Slot::Ready(img)) => Ok(img),
            Some(Slot::Failed(e)) => Err(e.clone()),
            Some(Slot::Full(_)) => Err(ImageError::CacheFull),
            Some(Slot::Raw(_)) | None => Err(ImageError::Unknown),
        }
    }

    /// Resource `id`'s smaller sizes for the 3D layer (SPEC-D.7.3), made
    /// the first time they are asked for; `None` when it is not decoded.
    pub(crate) fn mips(&self, id: u16) -> Option<crate::scene3d::Texels<'_>> {
        let i = Self::index(id)?;
        let Some(Slot::Ready(img)) = self.slots.get(i) else {
            return None;
        };
        Some(crate::scene3d::Texels {
            base: img,
            mips: self
                .mips
                .get(i)?
                .get_or_init(|| crate::scene3d::Mips::new(img)),
        })
    }

    /// The images whose size is known and that nobody has drawn, as they lie in
    /// the package: for somebody else to decode, and [`ImageCache::give`].
    pub fn undrawn(&self) -> impl Iterator<Item = (u16, &[u8])> {
        (1..).zip(&self.slots).filter_map(|(id, s)| match s {
            Slot::Raw(r) if r.pixels.is_some() => Some((id, &r.bytes[..])),
            _ => None,
        })
    }

    /// The smaller sizes of a decoded square image, one after the other.
    pub fn smaller(&self, id: u16) -> Vec<u8> {
        let all = self
            .get(id)
            .ok()
            .filter(|i| i.width == i.height && i.width.is_power_of_two());
        let all = all.and_then(|_| self.mips(id));
        all.map_or(Vec::new(), |t| {
            t.mips
                .smaller
                .iter()
                .flat_map(|s| s.1.as_flattened())
                .copied()
                .collect()
        })
    }

    /// What `id` and its [`ImageCache::smaller`] were made to elsewhere, as
    /// [`ImageCache::ensure`] would have done at its first drawing: not when
    /// that has been, and not when another image would have to go for it.
    pub fn give(&mut self, id: u16, img: RgbaImage, smaller: &[u8]) {
        let Some(i) = Self::index(id).filter(|&i| i < self.slots.len()) else {
            return;
        };
        let size = (img.width, img.height);
        let room = self.most.saturating_sub(self.decoded_bytes);
        let as_said = matches!(&self.slots[i], Slot::Raw(r) if r.pixels == Some(size));
        if !as_said || img.data.len() > room {
            return;
        }
        self.decoded_bytes += img.data.len();
        if let Slot::Raw(r) = std::mem::replace(&mut self.slots[i], Slot::Ready(img)) {
            self.packed[i] = Some(r);
        }
        self.before[i] = true;
        self.generation = next_generation();
        if let Some(mips) = crate::scene3d::Mips::from_bytes(size.0, smaller) {
            self.mips[i] = mips.into();
        }
    }

    /// Decode on first use and return the image (SPEC-6.5.1): `ensure` then `get`.
    pub fn decode(&mut self, id: u16) -> Result<&RgbaImage, ImageError> {
        self.ensure(id);
        self.get(id)
    }
}

/// Fraction of pixels (0.0..=1.0) that differ in any channel between two images.
///
/// Images of different sizes differ completely (1.0).
pub fn diff_ratio(a: &RgbaImage, b: &RgbaImage) -> f64 {
    if a.width != b.width || a.height != b.height {
        return 1.0;
    }
    let total = (a.width as usize) * (a.height as usize);
    if total == 0 {
        return 0.0;
    }
    let differing = a
        .data
        .chunks_exact(4)
        .zip(b.data.chunks_exact(4))
        .filter(|(p, q)| p != q)
        .count();
    differing as f64 / total as f64
}

#[cfg(test)]
mod png_guard_tests {
    use super::*;

    /// The file the nightly fuzz run found: an indexed PNG whose `PLTE`
    /// chunk is 256 bytes, which is not whole RGB entries.
    const CRASH: &[u8] = include_bytes!("../../../fuzz/artifacts/png/palette-not-whole-entries");

    /// SPEC-6.5.1: a page's image that is not a well-formed PNG is refused,
    /// not decoded. `png` 0.18.1 panics on this palette; the chunk check
    /// refuses the file before the decoder sees it, by name.
    #[test]
    fn spec_6_5_1_a_palette_that_is_not_whole_entries_is_refused() {
        let err = RgbaImage::decode_png(CRASH).unwrap_err();
        assert!(err.to_string().contains("PLTE"), "{err}");
        // The same through the cache a page's IMAGE op uses.
        let mut cache = ImageCache::new(vec![Resource {
            bytes: CRASH.to_vec(),
            pixels: None,
        }]);
        assert!(matches!(cache.decode(1), Err(ImageError::Decode(_))));
    }

    /// An indexed 2 × 1 PNG with this palette and transparency, written by
    /// the encoder (which does not check them), so its checksums are right.
    fn indexed(palette: &[u8], trns: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, 2, 1);
        enc.set_color(png::ColorType::Indexed);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_palette(palette.to_vec());
        if !trns.is_empty() {
            enc.set_trns(trns.to_vec());
        }
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[0, 1]).unwrap();
        w.finish().unwrap();
        out
    }

    /// SPEC-11.2.2: images are decoded in the main process, so a panic in
    /// the decoder must not leave it. The fuzzer's file has a wrong
    /// checksum, which only a fuzzing build of `png` ignores; a page would
    /// send the same palette with the right one, as here. Past the chunk
    /// check the decoder panics on it (if this first assertion fails, `png`
    /// has fixed it: keep the guard and drop the assertion); the guard turns
    /// the panic into a refusal.
    #[test]
    fn spec_11_2_2_a_panic_in_the_png_decoder_is_a_refusal() {
        let bytes = indexed(&[255, 0, 0, 0], &[]);
        let unguarded =
            std::panic::catch_unwind(|| RgbaImage::decode_png_unguarded(&bytes, None).is_ok());
        assert!(unguarded.is_err(), "png 0.18.1 panics on this palette");
        let err = RgbaImage::decode_png_guarded(&bytes, None).unwrap_err();
        assert!(matches!(err, ImageError::Decode(_)), "{err}");
        // And the whole way in, the chunk check names the fault.
        let err = RgbaImage::decode_png(&bytes).unwrap_err();
        assert!(err.to_string().contains("PLTE"), "{err}");
    }

    /// SPEC-6.5.1: the chunk check refuses only what is malformed. What the
    /// encoder writes and a valid indexed image with transparency decode as
    /// before; a palette of the wrong length, an empty one, one over 256
    /// entries and a `tRNS` longer than the palette are refused.
    #[test]
    fn spec_6_5_1_chunk_check_refuses_only_malformed_palettes() {
        let mut plain = RgbaImage::new(3, 2);
        plain.data[0..4].copy_from_slice(&[10, 20, 30, 255]);
        let bytes = plain.encode_png().unwrap();
        assert_eq!(RgbaImage::decode_png(&bytes).unwrap(), plain);

        let good = indexed(&[255, 0, 0, 0, 255, 0], &[128]);
        let image = RgbaImage::decode_png(&good).unwrap();
        assert_eq!(image.pixel(0, 0), Some([255, 0, 0, 128]));
        assert_eq!(image.pixel(1, 0), Some([0, 255, 0, 255]));

        for (palette, trns, what) in [
            (&[255u8, 0, 0, 0][..], &[][..], "PLTE"),
            (&[][..], &[][..], "PLTE"),
            (&[0u8; 257 * 3][..], &[][..], "PLTE"),
            (&[255u8, 0, 0][..], &[1u8, 2][..], "tRNS"),
        ] {
            let err = check_png_chunks(&indexed(palette, trns)).unwrap_err();
            assert!(err.to_string().contains(what), "{what}: {err}");
        }
        assert!(check_png_chunks(b"not a png").is_err());
    }
}
