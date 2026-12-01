//! `scen.bin`, as `tools/koncept3d/scen.py` writes it: the models, images,
//! draws and cameras of the facit, little-endian.

/// A camera as Hopp has one: an eye, a tilt down given by its sine and
/// cosine, and a turn about the vertical.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: [f32; 3],
    pub tilt: [f32; 2],
    pub yaw: f32,
}

/// An image of the page's package: square, RGB.
pub struct Image {
    pub name: String,
    pub side: u32,
    pub rgb: Vec<u8>,
}

/// One draw: a model, its matrix and its material.
pub struct Draw {
    pub name: String,
    /// Twelve floats a vertex: position, normal, image coordinate, colour.
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
    /// 3 x 4, row by row.
    pub matrix: [f32; 12],
    pub image: Option<usize>,
    pub tint: [f32; 3],
    pub gloss: f32,
    pub flags: u32,
}

pub const UNLIT: u32 = 1;
pub const CASTS: u32 = 2;
pub const RECEIVES: u32 = 4;
pub const FIGURE: u32 = 8;

pub struct Scene {
    pub size: (u32, u32),
    pub focal: f32,
    pub centre: [f32; 2],
    /// Hopp's camera and the close view.
    pub cameras: [Camera; 2],
    pub sun_dir: [f32; 3],
    pub sun: [f32; 3],
    pub sky: [f32; 3],
    pub ground: [f32; 3],
    pub fog_colour: [f32; 3],
    /// Where the fog starts, where it is full, and how much full is.
    pub fog: [f32; 3],
    pub shadow_centre: [f32; 3],
    pub shadow_radius: f32,
    pub clear: [f32; 3],
    /// The figure's foot: its parts turn about it in the close view.
    pub figure: [f32; 3],
    pub images: Vec<Image>,
    pub draws: Vec<Draw>,
}

impl Scene {
    pub fn triangles(&self) -> usize {
        self.draws.iter().map(|d| d.indices.len() / 3).sum()
    }
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(n)
            .filter(|&e| e <= self.bytes.len())
            .ok_or_else(|| format!("scene file ends at byte {}", self.bytes.len()))?;
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn f32s<const N: usize>(&mut self) -> Result<[f32; N], String> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = self.f32()?;
        }
        Ok(out)
    }

    fn string(&mut self, len: usize) -> Result<String, String> {
        String::from_utf8(self.take(len)?.to_vec()).map_err(|e| e.to_string())
    }

    fn camera(&mut self) -> Result<Camera, String> {
        Ok(Camera {
            eye: self.f32s()?,
            tilt: self.f32s()?,
            yaw: self.f32()?,
        })
    }
}

pub fn parse(bytes: &[u8]) -> Result<Scene, String> {
    let mut c = Cursor { bytes, at: 0 };
    if c.take(8)? != b"VY3DSCEN" || c.u32()? != 1 {
        return Err("not a scene file of version 1 (scen.py writes them)".into());
    }
    let size = (c.u32()?, c.u32()?);
    let focal = c.f32()?;
    let centre = c.f32s()?;
    let cameras = [c.camera()?, c.camera()?];
    let sun_dir = c.f32s()?;
    let sun = c.f32s()?;
    let sky = c.f32s()?;
    let ground = c.f32s()?;
    let fog_colour = c.f32s()?;
    let fog = c.f32s()?;
    let shadow_centre = c.f32s()?;
    let shadow_radius = c.f32()?;
    let clear = c.f32s()?;
    let figure = c.f32s()?;
    let mut images = Vec::new();
    for _ in 0..c.u32()? {
        let len = c.u8()? as usize;
        let name = c.string(len)?;
        let side = c.u32()?;
        if side == 0 || side > 1024 || !side.is_power_of_two() {
            return Err(format!(
                "image {name}: side {side} is not a power of two up to 1024"
            ));
        }
        let rgb = c.take((side * side * 3) as usize)?.to_vec();
        images.push(Image { name, side, rgb });
    }
    let mut draws = Vec::new();
    for _ in 0..c.u32()? {
        let len = c.u16()? as usize;
        let name = c.string(len)?;
        let (nv, ni) = (c.u32()? as usize, c.u32()? as usize);
        if nv > 65_536 || ni % 3 != 0 {
            return Err(format!("{name}: {nv} vertices, {ni} indices"));
        }
        let matrix = c.f32s()?;
        let image = match c.i32()? {
            -1 => None,
            i if (i as usize) < images.len() => Some(i as usize),
            i => return Err(format!("{name}: image {i}")),
        };
        let tint = c.f32s()?;
        let gloss = c.f32()?;
        let flags = c.u32()?;
        let vertices = c
            .take(nv * 48)?
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        let indices: Vec<u32> = c
            .take(ni * 4)?
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        if indices.iter().any(|&i| i as usize >= nv) {
            return Err(format!("{name}: an index past its vertices"));
        }
        draws.push(Draw {
            name,
            vertices,
            indices,
            matrix,
            image,
            tint,
            gloss,
            flags,
        });
    }
    if c.at != bytes.len() {
        return Err(format!("{} bytes after the last draw", bytes.len() - c.at));
    }
    Ok(Scene {
        size,
        focal,
        centre,
        cameras,
        sun_dir,
        sun,
        sky,
        ground,
        fog_colour,
        fog,
        shadow_centre,
        shadow_radius,
        clear,
        figure,
        images,
        draws,
    })
}
