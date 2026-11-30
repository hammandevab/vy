//! Display list buffer (SPEC appendix C).
//!
//! The module describes, the host draws (SPEC-6.1.1). A `DisplayList` is the
//! byte buffer handed from the tab process to the main process: a flat sequence
//! of opcodes, each with fixed little-endian fields. This crate owns encoding,
//! validation of the limits in SPEC §6 and decoding for the rasterizer.
#![deny(missing_docs)]

use vy_abi::{err, limits, op};

/// One path command (SPEC-C.1.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathCmd {
    /// Start a new subpath.
    MoveTo(f32, f32),
    /// Straight segment.
    LineTo(f32, f32),
    /// Quadratic segment with a control point.
    QuadTo {
        /// Control point.
        ctrl: (f32, f32),
        /// End point.
        to: (f32, f32),
    },
    /// Close the current subpath.
    Close,
}

/// Image fit mode for `IMAGE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Fit {
    /// Scale to cover the rectangle, cropping.
    Cover = 0,
    /// Scale to fit inside the rectangle, letterboxing.
    Contain = 1,
    /// Stretch to the rectangle.
    Stretch = 2,
}

/// A decoded opcode.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// Rounded rectangle.
    Rect {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// Corner radius.
        radius: f32,
        /// `0xRRGGBBAA`.
        color: u32,
    },
    /// Text run laid out by the host.
    Text {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Wrap width.
        max_w: f32,
        /// Style id from `text_style`.
        style_id: u16,
        /// UTF-8 bytes.
        text: Vec<u8>,
    },
    /// Image resource.
    Image {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// Resource index.
        resource_id: u16,
        /// Fit mode.
        fit: u8,
    },
    /// Filled or stroked path.
    Path {
        /// `0xRRGGBBAA`.
        color: u32,
        /// 0 = fill, otherwise stroke width.
        stroke_w: f32,
        /// Commands.
        cmds: Vec<PathCmd>,
    },
    /// Push a clip rectangle with rounded corners.
    ClipPush {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// Corner radius; 0 is a plain rectangle.
        radius: f32,
    },
    /// Pop the last clip rectangle.
    ClipPop,
    /// Part of an image resource, since ABI 1.1 (SPEC-D.3.1). The fields
    /// are what the list holds: whoever draws checks them against the
    /// image it has (SPEC-D.3.4).
    Sprite {
        /// Left of the destination.
        x: f32,
        /// Top of the destination.
        y: f32,
        /// Width of the destination.
        w: f32,
        /// Height of the destination.
        h: f32,
        /// Resource index.
        resource_id: u16,
        /// The source rectangle in the image's own pixels: left, top,
        /// width, height.
        src: [u16; 4],
        /// Bit 0 mirrors horizontally, bit 1 vertically (SPEC-D.3.3).
        flags: u8,
    },
}

/// Encoder with the validation rules of SPEC §5.3 and §6.1.
///
/// Every method that can fail returns the ABI status code from `vy_abi::err`.
#[derive(Clone, Debug, Default)]
pub struct DisplayList {
    buf: Vec<u8>,
    ops: u32,
    clip_depth: u32,
    text_bytes: usize,
    open: bool,
}

impl DisplayList {
    /// Empty, closed list.
    pub fn new() -> Self {
        Self::default()
    }

    /// `dl_begin`: discard the previous frame and start a new list (SPEC-6.1.2).
    ///
    /// Returns `E_DL_STATE` when a list is already open; that list is left
    /// as it is (SPEC-5.3.2).
    pub fn begin(&mut self) -> Result<(), i32> {
        if self.open {
            return Err(err::E_DL_STATE);
        }
        self.buf.clear();
        self.ops = 0;
        self.clip_depth = 0;
        self.text_bytes = 0;
        self.open = true;
        Ok(())
    }

    /// `dl_end`: write `END` and close the list.
    ///
    /// Returns `E_DL_STATE` if no list is open and `E_DL_CLIP` if clip pushes
    /// are unbalanced (the list is still closed in that case).
    pub fn end(&mut self) -> Result<(), i32> {
        if !self.open {
            return Err(err::E_DL_STATE);
        }
        self.buf.push(op::END);
        self.open = false;
        if self.clip_depth != 0 {
            return Err(err::E_DL_CLIP);
        }
        Ok(())
    }

    /// True between `begin` and `end`.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Number of opcodes written in the current list (excluding `END`).
    pub fn op_count(&self) -> u32 {
        self.ops
    }

    /// Encoded bytes of the last completed or current list.
    pub fn bytes(&self) -> &[u8] {
        &self.buf
    }

    /// UTF-8 payload bytes of every `TEXT` op in the current list; the host
    /// counts them against `vy_abi::limits::MAX_FRAME_TEXT_BYTES`.
    pub fn text_bytes(&self) -> usize {
        self.text_bytes
    }

    /// True when the list has room for one more op of `size` bytes: it
    /// holds fewer than 65 536 ops (SPEC-6.1.6), and that op and the `END`
    /// after it fit in 32 MB (SPEC-9.3.2). `dl_sprite` asks before it
    /// looks at the resource, in the order SPEC-D.2.2 gives.
    pub fn has_room(&self, size: usize) -> bool {
        self.ops < limits::MAX_OPS_PER_FRAME
            && self.buf.len().saturating_add(size).saturating_add(1) <= MAX_LIST_BYTES
    }

    /// An op of `size` bytes may be written: the list is open and has room
    /// for it.
    fn gate(&mut self, size: usize) -> Result<(), i32> {
        if !self.open {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(size) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    fn f(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    /// `RECT`.
    pub fn rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: u32,
    ) -> Result<(), i32> {
        self.gate(25)?;
        self.buf.push(op::RECT);
        for v in [x, y, w, h, radius] {
            self.f(v);
        }
        self.u32(color);
        self.ops += 1;
        Ok(())
    }

    /// `TEXT`. Text longer than 65 535 bytes is `E_ARG`.
    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        max_w: f32,
        style_id: u16,
        text: &[u8],
    ) -> Result<(), i32> {
        self.gate(17 + text.len())?;
        let len = u16::try_from(text.len()).map_err(|_| err::E_ARG)?;
        self.buf.push(op::TEXT);
        for v in [x, y, max_w] {
            self.f(v);
        }
        self.u16(style_id);
        self.u16(len);
        self.buf.extend_from_slice(text);
        self.text_bytes += text.len();
        self.ops += 1;
        Ok(())
    }

    /// `IMAGE`.
    pub fn image(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: u16,
        fit: Fit,
    ) -> Result<(), i32> {
        self.gate(20)?;
        self.buf.push(op::IMAGE);
        for v in [x, y, w, h] {
            self.f(v);
        }
        self.u16(resource_id);
        self.buf.push(fit as u8);
        self.ops += 1;
        Ok(())
    }

    /// `SPRITE` (SPEC-D.3.1): the source rectangle `src` (left, top, width,
    /// height in the image's own pixels) of `resource_id` over the
    /// destination. Written as given; `dl_sprite` is what refuses a
    /// rectangle outside the image and unknown flags (SPEC-D.2.2).
    #[allow(clippy::too_many_arguments)]
    pub fn sprite(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: u16,
        src: [u16; 4],
        flags: u8,
    ) -> Result<(), i32> {
        self.gate(SPRITE_BYTES)?;
        self.buf.push(op::SPRITE);
        for v in [x, y, w, h] {
            self.f(v);
        }
        self.u16(resource_id);
        for v in src {
            self.u16(v);
        }
        self.buf.push(flags);
        self.ops += 1;
        Ok(())
    }

    /// `PATH`. `QuadTo` occupies two commands on the wire (SPEC-C.1.2).
    pub fn path(&mut self, color: u32, stroke_w: f32, cmds: &[PathCmd]) -> Result<(), i32> {
        let wire_count: usize = cmds
            .iter()
            .map(|c| {
                if matches!(c, PathCmd::QuadTo { .. }) {
                    2
                } else {
                    1
                }
            })
            .sum();
        self.gate(11 + PATH_CMD_BYTES * wire_count)?;
        let n = u16::try_from(wire_count).map_err(|_| err::E_ARG)?;
        self.buf.push(op::PATH);
        self.u32(color);
        self.f(stroke_w);
        self.u16(n);
        for c in cmds {
            match *c {
                PathCmd::MoveTo(x, y) => {
                    self.buf.push(0);
                    self.f(x);
                    self.f(y);
                }
                PathCmd::LineTo(x, y) => {
                    self.buf.push(1);
                    self.f(x);
                    self.f(y);
                }
                PathCmd::QuadTo { ctrl, to } => {
                    self.buf.push(2);
                    self.f(to.0);
                    self.f(to.1);
                    self.buf.push(2);
                    self.f(ctrl.0);
                    self.f(ctrl.1);
                }
                PathCmd::Close => {
                    self.buf.push(3);
                    self.f(0.0);
                    self.f(0.0);
                }
            }
        }
        self.ops += 1;
        Ok(())
    }

    /// `CLIP_PUSH` with corner `radius` (SPEC-5.2.3). Depth above 32 is
    /// `E_DL_CLIP` (SPEC-6.1.4).
    pub fn clip_push(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32) -> Result<(), i32> {
        self.gate(21)?;
        if self.clip_depth >= limits::MAX_CLIP_DEPTH {
            return Err(err::E_DL_CLIP);
        }
        self.buf.push(op::CLIP_PUSH);
        for v in [x, y, w, h, radius] {
            self.f(v);
        }
        self.clip_depth += 1;
        self.ops += 1;
        Ok(())
    }

    /// `CLIP_POP`. Pop without push is `E_DL_CLIP` (SPEC-6.1.4).
    pub fn clip_pop(&mut self) -> Result<(), i32> {
        self.gate(1)?;
        if self.clip_depth == 0 {
            return Err(err::E_DL_CLIP);
        }
        self.buf.push(op::CLIP_POP);
        self.clip_depth -= 1;
        self.ops += 1;
        Ok(())
    }
}

/// Why a buffer failed to decode.
#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// Buffer ended inside an opcode.
    Truncated,
    /// Unknown opcode byte at the given offset.
    UnknownOp(usize, u8),
    /// No `END` marker.
    MissingEnd,
}

struct Cursor<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Cursor<'a> {
    fn u8(&mut self) -> Result<u8, DecodeError> {
        let v = *self.b.get(self.i).ok_or(DecodeError::Truncated)?;
        self.i += 1;
        Ok(v)
    }
    fn u16(&mut self) -> Result<u16, DecodeError> {
        let s = self
            .b
            .get(self.i..self.i + 2)
            .ok_or(DecodeError::Truncated)?;
        self.i += 2;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        let s = self
            .b
            .get(self.i..self.i + 4)
            .ok_or(DecodeError::Truncated)?;
        self.i += 4;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn f32(&mut self) -> Result<f32, DecodeError> {
        Ok(f32::from_le_bytes(self.u32()?.to_le_bytes()))
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let s = self
            .b
            .get(self.i..self.i + n)
            .ok_or(DecodeError::Truncated)?;
        self.i += n;
        Ok(s)
    }
}

/// Size of one path command on the wire (SPEC-C.1.2).
pub const PATH_CMD_BYTES: usize = 9;

/// The most bytes a frame's display list holds, its `END` included
/// (SPEC-9.3.2): an op that would take it past this is `E_DL_FULL` and
/// writes nothing. Fuel bounds what one call writes, not a frame: a list
/// opened in `vy_event` stays open across calls, each with its own fuel.
/// This bounds what the main process decodes for a frame without a budget
/// of its own (granskning 0031:2). A page within its budget writes about
/// a megabyte at most.
pub const MAX_LIST_BYTES: usize = 32 << 20;

/// Bytes of a `SPRITE` op on the wire (SPEC-D.3.1).
pub const SPRITE_BYTES: usize = 28;

/// Decode a sequence of 9-byte path commands (SPEC-C.1.2): the payload of a
/// `PATH` op and also the buffer a module hands to `dl_path`.
///
/// `UnknownOp(offset, byte)` reports a bad command type; `Truncated` a length
/// that is not a multiple of 9 or a `quadTo` without its control point.
pub fn decode_path_cmds(bytes: &[u8]) -> Result<Vec<PathCmd>, DecodeError> {
    if !bytes.len().is_multiple_of(PATH_CMD_BYTES) {
        return Err(DecodeError::Truncated);
    }
    let mut c = Cursor { b: bytes, i: 0 };
    let mut cmds = Vec::with_capacity(bytes.len() / PATH_CMD_BYTES);
    while c.i < bytes.len() {
        let at = c.i;
        let t = c.u8()?;
        let a = c.f32()?;
        let b = c.f32()?;
        cmds.push(match t {
            0 => PathCmd::MoveTo(a, b),
            1 => PathCmd::LineTo(a, b),
            2 => {
                // control point follows as a second command
                let _t2 = c.u8()?;
                let cx = c.f32()?;
                let cy = c.f32()?;
                PathCmd::QuadTo {
                    ctrl: (cx, cy),
                    to: (a, b),
                }
            }
            3 => PathCmd::Close,
            other => return Err(DecodeError::UnknownOp(at, other)),
        });
    }
    Ok(cmds)
}

/// Decode a buffer produced by [`DisplayList`] into opcodes, in order (SPEC-6.1.3).
pub fn decode(bytes: &[u8]) -> Result<Vec<Op>, DecodeError> {
    let mut c = Cursor { b: bytes, i: 0 };
    let mut out = Vec::new();
    loop {
        let at = c.i;
        let code = c.u8()?;
        match code {
            op::END => return Ok(out),
            op::RECT => out.push(Op::Rect {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                radius: c.f32()?,
                color: c.u32()?,
            }),
            op::TEXT => {
                let x = c.f32()?;
                let y = c.f32()?;
                let max_w = c.f32()?;
                let style_id = c.u16()?;
                let len = c.u16()? as usize;
                let text = c.bytes(len)?.to_vec();
                out.push(Op::Text {
                    x,
                    y,
                    max_w,
                    style_id,
                    text,
                });
            }
            op::IMAGE => out.push(Op::Image {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                resource_id: c.u16()?,
                fit: c.u8()?,
            }),
            op::SPRITE => out.push(Op::Sprite {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                resource_id: c.u16()?,
                src: [c.u16()?, c.u16()?, c.u16()?, c.u16()?],
                flags: c.u8()?,
            }),
            op::PATH => {
                let color = c.u32()?;
                let stroke_w = c.f32()?;
                let n = c.u16()? as usize;
                let raw = c.bytes(n * PATH_CMD_BYTES)?;
                let cmds = decode_path_cmds(raw).map_err(|e| match e {
                    DecodeError::UnknownOp(at, t) => {
                        DecodeError::UnknownOp(at + c.i - raw.len(), t)
                    }
                    other => other,
                })?;
                out.push(Op::Path {
                    color,
                    stroke_w,
                    cmds,
                });
            }
            op::CLIP_PUSH => out.push(Op::ClipPush {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                radius: c.f32()?,
            }),
            op::CLIP_POP => out.push(Op::ClipPop),
            // 0x07 and 0x08 are reserved (SPEC-C.1.3) and decode as unknown.
            other => return Err(DecodeError::UnknownOp(at, other)),
        }
        if c.i >= bytes.len() {
            return Err(DecodeError::MissingEnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> DisplayList {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl
    }

    /// SPEC-C.1.1, SPEC-5.2.3: RECT is 25 bytes, CLIP_PUSH 21 (with its
    /// radius), CLIP_POP 1, END 1; the radius round-trips.
    #[test]
    fn spec_c_1_1_fixed_sizes() {
        let mut dl = open();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0xFF00_00FF).unwrap();
        assert_eq!(dl.bytes().len(), 25);
        dl.clip_push(0.0, 0.0, 1.0, 1.0, 2.5).unwrap();
        assert_eq!(dl.bytes().len(), 25 + 21);
        dl.clip_pop().unwrap();
        assert_eq!(dl.bytes().len(), 25 + 21 + 1);
        dl.end().unwrap();
        assert_eq!(dl.bytes().len(), 25 + 21 + 1 + 1);
        assert_eq!(*dl.bytes().last().unwrap(), op::END);
        let ops = decode(dl.bytes()).unwrap();
        assert!(matches!(ops[1], Op::ClipPush { radius, .. } if radius == 2.5));
    }

    /// SPEC-C.1.3, SPEC-C.1.1: the withdrawn `LINE` (0x07) and `SHADOW`
    /// (0x08) opcodes are reserved; the encoder has no way to write them and
    /// the decoder rejects them like any unknown byte.
    #[test]
    fn spec_c_1_3_line_and_shadow_withdrawn() {
        for reserved in [0x07u8, 0x08] {
            let mut bytes = vec![reserved];
            bytes.extend_from_slice(&[0; 28]);
            bytes.push(op::END);
            assert_eq!(decode(&bytes), Err(DecodeError::UnknownOp(0, reserved)));
        }
    }

    /// SPEC-C.1.1: TEXT is 17 + len and IMAGE is 20.
    #[test]
    fn spec_c_1_1_text_and_image_sizes() {
        let mut dl = open();
        dl.text(0.0, 0.0, 100.0, 7, b"hej").unwrap();
        assert_eq!(dl.bytes().len(), 17 + 3);
        dl.image(0.0, 0.0, 1.0, 1.0, 2, Fit::Contain).unwrap();
        assert_eq!(dl.bytes().len(), 17 + 3 + 20);
    }

    /// SPEC-C.1.2: path commands are 9 bytes and quadTo takes two.
    #[test]
    fn spec_c_1_2_path_encoding_roundtrip() {
        let mut dl = open();
        let cmds = [
            PathCmd::MoveTo(0.0, 0.0),
            PathCmd::LineTo(10.0, 0.0),
            PathCmd::QuadTo {
                ctrl: (10.0, 10.0),
                to: (0.0, 10.0),
            },
            PathCmd::Close,
        ];
        dl.path(0x1122_33FF, 0.0, &cmds).unwrap();
        // 1 + 4 + 4 + 2 header, 5 wire commands * 9
        assert_eq!(dl.bytes().len(), 11 + 9 * 5);
        dl.end().unwrap();
        let ops = decode(dl.bytes()).unwrap();
        assert_eq!(
            ops,
            vec![Op::Path {
                color: 0x1122_33FF,
                stroke_w: 0.0,
                cmds: cmds.to_vec()
            }]
        );
        // The same 9-byte encoding is what a module hands to dl_path.
        let raw = &dl.bytes()[11..11 + 9 * 5];
        assert_eq!(decode_path_cmds(raw).unwrap(), cmds.to_vec());
        assert_eq!(decode_path_cmds(&raw[..10]), Err(DecodeError::Truncated));
        let mut bad = raw.to_vec();
        bad[0] = 7;
        assert_eq!(decode_path_cmds(&bad), Err(DecodeError::UnknownOp(0, 7)));
    }

    /// SPEC-5.3.2: dl_* outside begin/end is E_DL_STATE and ignored; a second
    /// begin inside an open list is E_DL_STATE too and leaves the list alone.
    #[test]
    fn spec_5_3_2_calls_outside_begin_end() {
        let mut dl = DisplayList::new();
        assert_eq!(dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0), Err(err::E_DL_STATE));
        assert_eq!(dl.end(), Err(err::E_DL_STATE));
        assert!(dl.bytes().is_empty());
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        assert_eq!(dl.begin(), Err(err::E_DL_STATE));
        assert_eq!(dl.op_count(), 1, "the open list is kept");
        dl.end().unwrap();
        assert_eq!(dl.clip_pop(), Err(err::E_DL_STATE));
    }

    /// SPEC-6.1.2: begin discards the previous frame.
    #[test]
    fn spec_6_1_2_begin_resets() {
        let mut dl = open();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        dl.end().unwrap();
        dl.begin().unwrap();
        assert!(dl.bytes().is_empty());
        assert_eq!(dl.op_count(), 0);
    }

    /// SPEC-6.1.3: ops decode in the order they were written.
    #[test]
    fn spec_6_1_3_order_preserved() {
        let mut dl = open();
        dl.rect(1.0, 2.0, 3.0, 4.0, 5.0, 6).unwrap();
        dl.text(1.0, 2.0, 3.0, 4, b"ab").unwrap();
        dl.path(
            7,
            2.0,
            &[PathCmd::MoveTo(0.0, 0.0), PathCmd::LineTo(1.0, 1.0)],
        )
        .unwrap();
        dl.end().unwrap();
        let ops = decode(dl.bytes()).unwrap();
        assert!(matches!(ops[0], Op::Rect { .. }));
        assert!(matches!(ops[1], Op::Text { .. }));
        assert!(matches!(ops[2], Op::Path { .. }));
        assert_eq!(ops.len(), 3);
    }

    /// SPEC-6.1.4: clip depth is at most 32; pop without push is E_DL_CLIP.
    #[test]
    fn spec_6_1_4_clip_depth() {
        let mut dl = open();
        assert_eq!(dl.clip_pop(), Err(err::E_DL_CLIP));
        for _ in 0..32 {
            dl.clip_push(0.0, 0.0, 1.0, 1.0, 0.0).unwrap();
        }
        assert_eq!(dl.clip_push(0.0, 0.0, 1.0, 1.0, 0.0), Err(err::E_DL_CLIP));
        for _ in 0..32 {
            dl.clip_pop().unwrap();
        }
        dl.end().unwrap();
    }

    /// SPEC-6.1.4: unbalanced clips at end are reported.
    #[test]
    fn spec_6_1_4_unbalanced_at_end() {
        let mut dl = open();
        dl.clip_push(0.0, 0.0, 1.0, 1.0, 0.0).unwrap();
        assert_eq!(dl.end(), Err(err::E_DL_CLIP));
        assert!(!dl.is_open());
    }

    /// SPEC-6.1.5: color is passed through as 0xRRGGBBAA.
    #[test]
    fn spec_6_1_5_color_passthrough() {
        let mut dl = open();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0x1234_56FF).unwrap();
        dl.end().unwrap();
        match &decode(dl.bytes()).unwrap()[0] {
            Op::Rect { color, .. } => assert_eq!(*color, 0x1234_56FF),
            other => panic!("{other:?}"),
        }
    }

    /// SPEC-6.1.6: at most 65 536 ops per frame; the 65 537th is E_DL_FULL.
    #[test]
    fn spec_6_1_6_op_limit() {
        let mut dl = open();
        for _ in 0..65_536 {
            dl.clip_pop().err(); // cheap failing call must not count
            dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        }
        assert_eq!(dl.op_count(), 65_536);
        assert_eq!(dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0), Err(err::E_DL_FULL));
    }

    /// SPEC-9.3.2: a list holds at most 32 MB, its `END` included. The op
    /// that would take it past is `E_DL_FULL` and writes nothing, a smaller
    /// one that fits is written, and every op's size is the one `gate` is
    /// told: each kind fills the list to the last byte it may.
    #[test]
    fn spec_9_3_2_list_bytes_limit() {
        let longest: Vec<PathCmd> = vec![PathCmd::MoveTo(0.0, 0.0); u16::MAX as usize];
        let path_bytes = 11 + PATH_CMD_BYTES * longest.len();
        let mut dl = open();
        let fit = (MAX_LIST_BYTES - 1) / path_bytes;
        for _ in 0..fit {
            dl.path(0, 0.0, &longest).unwrap();
        }
        assert_eq!(dl.bytes().len(), fit * path_bytes);
        let before = dl.bytes().len();
        assert_eq!(dl.path(0, 0.0, &longest), Err(err::E_DL_FULL));
        assert_eq!(dl.bytes().len(), before, "nothing written");
        assert_eq!(dl.op_count() as usize, fit);
        // Each kind of op exactly at the edge: with as much room as it
        // takes it is written and the END still fits, the list then
        // holding 32 MB to the byte; with one byte less it is E_DL_FULL
        // and nothing is written. Text runs bring the room to the edge.
        let room = |dl: &DisplayList| MAX_LIST_BYTES - 1 - dl.bytes().len();
        let to_room = |dl: &mut DisplayList, t: usize| loop {
            let over = room(dl) - t;
            if over == 0 {
                break;
            }
            assert!(over >= 17, "{over}");
            let mut len = (over - 17).min(usize::from(u16::MAX));
            if (1..17).contains(&(over - 17 - len)) {
                len -= 17;
            }
            dl.text(0.0, 0.0, 1.0, 1, &vec![b'x'; len]).unwrap();
        };
        // One clip pushed, so that a pop has one to pop.
        dl.clip_push(0.0, 0.0, 1.0, 1.0, 0.0).unwrap();
        type Write = fn(&mut DisplayList) -> Result<(), i32>;
        let kinds: [(usize, Write); 7] = [
            (25, |d| d.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0)),
            (17 + 3, |d| d.text(0.0, 0.0, 1.0, 1, b"hej")),
            (20, |d| d.image(0.0, 0.0, 1.0, 1.0, 1, Fit::Cover)),
            (SPRITE_BYTES, |d| {
                d.sprite(0.0, 0.0, 1.0, 1.0, 1, [0, 0, 1, 1], 0)
            }),
            (21, |d| d.clip_push(0.0, 0.0, 1.0, 1.0, 0.0)),
            (1, |d| d.clip_pop()),
            // A quadTo is two commands on the wire: 11 + 3 · 9.
            (11 + 27, |d| {
                d.path(
                    0,
                    0.0,
                    &[
                        PathCmd::MoveTo(0.0, 0.0),
                        PathCmd::QuadTo {
                            ctrl: (1.0, 0.0),
                            to: (1.0, 1.0),
                        },
                    ],
                )
            }),
        ];
        for (size, write) in kinds {
            let mut fits = dl.clone();
            to_room(&mut fits, size);
            write(&mut fits).unwrap();
            assert_eq!(room(&fits), 0, "{size}");
            fits.end().ok();
            assert_eq!(fits.bytes().len(), MAX_LIST_BYTES, "{size}");

            let mut over = dl.clone();
            to_room(&mut over, size - 1);
            assert!(!over.has_room(size) && over.has_room(size - 1), "{size}");
            let before = over.bytes().len();
            assert_eq!(write(&mut over), Err(err::E_DL_FULL), "{size}");
            assert_eq!(over.bytes().len(), before, "{size}: nothing written");
        }
    }

    /// SPEC-9.3.1, SPEC-C.1.1: a text run longer than the `len: u16` field is
    /// E_ARG and writes nothing; the list counts the text bytes it holds and
    /// forgets them at the next `begin`.
    #[test]
    fn spec_9_3_1_text_bytes_counted() {
        let mut dl = open();
        assert_eq!(dl.text_bytes(), 0);
        dl.text(0.0, 0.0, 1.0, 1, b"hej").unwrap();
        dl.text(0.0, 0.0, 1.0, 1, b"och hopp").unwrap();
        assert_eq!(dl.text_bytes(), 3 + 8);
        let before = dl.bytes().len();
        let too_long = vec![b'x'; usize::from(u16::MAX) + 1];
        assert_eq!(dl.text(0.0, 0.0, 1.0, 1, &too_long), Err(err::E_ARG));
        assert_eq!(dl.bytes().len(), before, "nothing written");
        assert_eq!(dl.text_bytes(), 3 + 8);
        assert_eq!(dl.op_count(), 2);
        let max = vec![b'x'; usize::from(u16::MAX)];
        dl.text(0.0, 0.0, 1.0, 1, &max).unwrap();
        assert_eq!(dl.text_bytes(), 3 + 8 + usize::from(u16::MAX));
        dl.end().unwrap();
        dl.begin().unwrap();
        assert_eq!(dl.text_bytes(), 0);
    }

    /// SPEC-C.1.1: a truncated or unterminated buffer is rejected.
    #[test]
    fn spec_c_1_1_decode_rejects_truncated() {
        let mut dl = open();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        assert_eq!(decode(dl.bytes()), Err(DecodeError::MissingEnd));
        assert_eq!(decode(&dl.bytes()[..10]), Err(DecodeError::Truncated));
        assert_eq!(decode(&[0x42, 0xFF]), Err(DecodeError::UnknownOp(0, 0x42)));
    }

    /// SPEC-D.3.1: SPRITE is opcode 0x09, 28 bytes with its fields in
    /// order, little-endian, and round-trips through the decoder, whatever
    /// the fields hold; cut short it is refused, and 0x07 and 0x08 are
    /// still unknown opcodes.
    #[test]
    fn spec_d_3_1_sprite_on_the_wire() {
        let mut dl = open();
        dl.sprite(1.5, -2.0, 64.0, 32.0, 0x0102, [3, 4, 0x2000, 0x1FFF], 0b11)
            .unwrap();
        assert_eq!(dl.op_count(), 1);
        let bytes = dl.bytes().to_vec();
        assert_eq!(bytes.len(), 28);
        let mut want = vec![0x09];
        for v in [1.5f32, -2.0, 64.0, 32.0] {
            want.extend_from_slice(&v.to_le_bytes());
        }
        want.extend_from_slice(&[0x02, 0x01]);
        for v in [3u16, 4, 0x2000, 0x1FFF] {
            want.extend_from_slice(&v.to_le_bytes());
        }
        want.push(0b11);
        assert_eq!(bytes, want);
        dl.end().unwrap();
        let sprite = Op::Sprite {
            x: 1.5,
            y: -2.0,
            w: 64.0,
            h: 32.0,
            resource_id: 0x0102,
            src: [3, 4, 0x2000, 0x1FFF],
            flags: 0b11,
        };
        assert_eq!(decode(dl.bytes()), Ok(vec![sprite]));
        // Every field value decodes: the decoder judges nothing
        // (SPEC-D.3.4 is the renderer's).
        let mut wild = vec![0x09];
        wild.extend_from_slice(&[0xFF; 27]);
        wild.push(vy_abi::op::END);
        assert!(matches!(
            decode(&wild).as_deref(),
            Ok([Op::Sprite {
                resource_id: 0xFFFF,
                src: [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF],
                flags: 0xFF,
                ..
            }])
        ));
        for cut in 1..28 {
            assert_eq!(decode(&bytes[..cut]), Err(DecodeError::Truncated), "{cut}");
        }
        for reserved in vy_abi::op::RESERVED {
            assert_eq!(
                decode(&[reserved, vy_abi::op::END]),
                Err(DecodeError::UnknownOp(0, reserved))
            );
        }
    }
}
