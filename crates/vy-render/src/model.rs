//! The 3D layer's models (SPEC-D.5.1): the format `m3_model` reads, its
//! checks, and the models an instance holds (SPEC-D.4.4). The runtime
//! checks what a page uploads with [`Model::parse`], and a model with a
//! skin (ABI 1.9, SPEC-L.2.1) with [`Model::parse_skin`]; the main process
//! checks what a tab sends it with [`Model::read`], which is one or the
//! other (SPEC-D.6.3, SPEC-L.2.5).

use std::collections::BTreeMap;
use std::sync::Arc;

use vy_abi::{err, m3};

/// A model as `m3_model` read it: `n` vertices and `k` indices.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    /// Positions in the model's own space.
    pub positions: Vec<[f32; 3]>,
    /// Normals, as given: the drawer normalises them (SPEC-D.7.4).
    pub normals: Vec<[f32; 3]>,
    /// Image coordinates.
    pub uvs: Vec<[f32; 2]>,
    /// Colours, 8 bits a channel.
    pub colors: Vec<[u8; 3]>,
    /// Three a triangle, each below `positions.len()`.
    pub indices: Vec<u16>,
    /// The `len` it was read from, which SPEC-D.4.4 counts.
    pub len: u64,
    /// Its skin, for a model `m3_skin` made (SPEC-L.2.1).
    pub skin: Option<Skin>,
}

/// A model's skin (SPEC-L.2.1): how many joints it has, and for each
/// vertex four joints and four weights that sum to 255.
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    /// The model's joints, 1–256: a `BEND` gives as many matrices.
    pub joints: u32,
    /// Per vertex: joints `a0..a3`, each below `joints`.
    pub of: Vec<[u8; 4]>,
    /// Per vertex: weights `b0..b3`, summing to 255.
    pub weights: Vec<[u8; 4]>,
}

fn within(v: f32) -> bool {
    v.is_finite() && v.abs() <= m3::MAX_MAGNITUDE
}

impl Model {
    /// Reads and checks a model as SPEC-D.5.1 says, after the caller has
    /// checked that `bytes` is within the largest `len`: `E_ARG` for
    /// anything that is not a model.
    pub fn parse(bytes: &[u8]) -> Result<Self, i32> {
        let len = bytes.len();
        if len < m3::MODEL_HEADER_BYTES as usize || len > m3::MAX_MODEL_BYTES as usize {
            return Err(err::E_ARG);
        }
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let (n, k) = (word(0) as usize, word(4) as usize);
        let header = m3::MODEL_HEADER_BYTES as usize;
        let vertex = m3::VERTEX_BYTES as usize;
        if !(1..=m3::MAX_VERTICES as usize).contains(&n)
            || !k.is_multiple_of(3)
            || !(3..=m3::MAX_INDICES as usize).contains(&k)
            || len != header + vertex * n + 2 * k
        {
            return Err(err::E_ARG);
        }
        let f = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let mut model = Model {
            positions: Vec::with_capacity(n),
            normals: Vec::with_capacity(n),
            uvs: Vec::with_capacity(n),
            colors: Vec::with_capacity(n),
            indices: Vec::with_capacity(k),
            len: len as u64,
            skin: None,
        };
        for i in 0..n {
            let at = header + i * vertex;
            let v: [f32; 8] = core::array::from_fn(|j| f(at + 4 * j));
            let c = &bytes[at + 32..at + 36];
            if !v.iter().all(|&x| within(x)) || c[3] != 0 {
                return Err(err::E_ARG);
            }
            model.positions.push([v[0], v[1], v[2]]);
            model.normals.push([v[3], v[4], v[5]]);
            model.uvs.push([v[6], v[7]]);
            model.colors.push([c[0], c[1], c[2]]);
        }
        let at = header + n * vertex;
        for i in 0..k {
            let index = u16::from_le_bytes([bytes[at + 2 * i], bytes[at + 2 * i + 1]]);
            if usize::from(index) >= n {
                return Err(err::E_ARG);
            }
            model.indices.push(index);
        }
        Ok(model)
    }

    /// Reads and checks a model with a skin as SPEC-L.2.1 says, after the
    /// caller has checked that `bytes` is within the largest `len`: the
    /// header `n, k, j`, vertices of 44 bytes (a model's 36, four joints,
    /// four weights) and the indices. `E_ARG` for anything that is not one.
    pub fn parse_skin(bytes: &[u8]) -> Result<Self, i32> {
        let len = bytes.len();
        let header = m3::SKIN_HEADER_BYTES as usize;
        if len < header || len > m3::MAX_SKIN_BYTES as usize {
            return Err(err::E_ARG);
        }
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let (n, k, j) = (word(0), word(4), word(8));
        let vertex = m3::SKIN_VERTEX_BYTES as usize;
        let plain = m3::VERTEX_BYTES as usize;
        if !(1..=m3::MAX_VERTICES as usize).contains(&n)
            || !k.is_multiple_of(3)
            || !(3..=m3::MAX_INDICES as usize).contains(&k)
            || len != header + vertex * n + 2 * k
            || !(1..=m3::MAX_JOINTS as usize).contains(&j)
        {
            return Err(err::E_ARG);
        }
        // The model's own bytes, as m3_model would read them, checked by
        // the same function, then the joints and weights.
        let mut flat = Vec::with_capacity(8 + plain * n + 2 * k);
        flat.extend_from_slice(&bytes[..8]);
        for i in 0..n {
            let at = header + i * vertex;
            flat.extend_from_slice(&bytes[at..at + plain]);
        }
        flat.extend_from_slice(&bytes[header + vertex * n..]);
        let mut model = Model::parse(&flat)?;
        let mut skin = Skin {
            joints: j as u32,
            of: Vec::with_capacity(n),
            weights: Vec::with_capacity(n),
        };
        for i in 0..n {
            let at = header + i * vertex + plain;
            let a: [u8; 4] = bytes[at..at + 4].try_into().unwrap();
            let b: [u8; 4] = bytes[at + 4..at + 8].try_into().unwrap();
            let sum: u32 = b.iter().map(|&w| u32::from(w)).sum();
            if a.iter().any(|&x| usize::from(x) >= j) || sum != m3::WEIGHT_SUM {
                return Err(err::E_ARG);
            }
            skin.of.push(a);
            skin.weights.push(b);
        }
        model.len = len as u64;
        model.skin = Some(skin);
        Ok(model)
    }

    /// A model as the main process reads what a tab sends it: as
    /// `m3_model` reads one, or as `m3_skin` reads one with a skin. The
    /// two cannot be the same bytes: for the same `n` and `k` their
    /// lengths differ.
    pub fn read(bytes: &[u8]) -> Result<Self, i32> {
        if bytes.len() >= 8 {
            let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as u64;
            let (n, k) = (word(0), word(4));
            if bytes.len() as u64 == 12 + 44 * n + 2 * k {
                return Self::parse_skin(bytes);
            }
        }
        Self::parse(bytes)
    }

    /// A model of nothing, for a `SPARKS` or `TRAIL` before the client
    /// makes its vertices (SPEC-L.5.3).
    pub(crate) fn empty() -> Self {
        Self::with_capacity(0, 0)
    }

    /// An empty model with room for `vertices` and `indices`, which the
    /// client fills: it was not read, so its `len` is 0.
    pub(crate) fn with_capacity(vertices: usize, indices: usize) -> Self {
        Self {
            positions: Vec::with_capacity(vertices),
            normals: Vec::new(),
            uvs: Vec::with_capacity(vertices),
            colors: Vec::with_capacity(vertices),
            indices: Vec::with_capacity(indices),
            len: 0,
            skin: None,
        }
    }

    /// Its triangles, as SPEC-D.4.3 and SPEC-9.3.4 count them.
    pub fn triangles(&self) -> u64 {
        self.indices.len() as u64 / 3
    }

    /// The model in the format `m3_model` reads, or with a skin the one
    /// `m3_skin` reads: what [`Model::read`] takes back.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.write(self.skin.as_ref())
    }

    /// The model without its skin, in the format `m3_model` reads: its
    /// vertices as they stand, which is what the GPU's buffers hold.
    pub fn plain_bytes(&self) -> Vec<u8> {
        self.write(None)
    }

    fn write(&self, skin: Option<&Skin>) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.len as usize);
        out.extend_from_slice(&(self.positions.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.indices.len() as u32).to_le_bytes());
        if let Some(skin) = skin {
            out.extend_from_slice(&skin.joints.to_le_bytes());
        }
        for i in 0..self.positions.len() {
            for v in self.positions[i]
                .iter()
                .chain(&self.normals[i])
                .chain(&self.uvs[i])
            {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&self.colors[i]);
            out.push(0);
            if let Some(skin) = skin {
                out.extend_from_slice(&skin.of[i]);
                out.extend_from_slice(&skin.weights[i]);
            }
        }
        for i in &self.indices {
            out.extend_from_slice(&i.to_le_bytes());
        }
        out
    }
}

/// The living models of an instance (SPEC-D.4.4), by id.
#[derive(Clone, Debug, Default)]
pub struct Models {
    live: BTreeMap<u32, Arc<Model>>,
    /// What each costs at the most, measured the first time it is asked
    /// for (`rough.rs`).
    #[cfg(any(feature = "gpu", test))]
    rough: BTreeMap<u32, std::sync::OnceLock<crate::rough::Rough>>,
    /// The last id given; ids are never given twice (SPEC-D.5.1).
    last: u32,
    bytes: u64,
}

impl Models {
    /// Makes `model` living with the next id, as `m3_model` does, or
    /// `E_QUOTA` when the instance would hold more than SPEC-D.4.4 allows
    /// or has been given its last id (SPEC-D.5.1).
    pub fn add(&mut self, model: Model) -> Result<u32, i32> {
        if self.live.len() as u32 >= m3::MAX_MODELS
            || self.bytes.saturating_add(model.len) > m3::MAX_MODELS_BYTES
            || self.last >= m3::LAST_MODEL_ID
        {
            return Err(err::E_QUOTA);
        }
        self.last += 1;
        self.bytes += model.len;
        self.live.insert(self.last, Arc::new(model));
        #[cfg(any(feature = "gpu", test))]
        self.rough.insert(self.last, Default::default());
        Ok(self.last)
    }

    /// Makes `model` living under `id`, as the main process does with a
    /// model a tab sends: refused when `id` is not new or the instance
    /// would hold more than SPEC-D.4.4 allows, so that a tab that is not
    /// what it should be cannot make the main process hold more.
    pub fn insert(&mut self, id: u32, model: Arc<Model>) -> Result<(), i32> {
        if id <= self.last
            || id > m3::LAST_MODEL_ID
            || self.live.len() as u32 >= m3::MAX_MODELS
            || self.bytes.saturating_add(model.len) > m3::MAX_MODELS_BYTES
        {
            return Err(err::E_QUOTA);
        }
        self.last = id;
        self.bytes += model.len;
        self.live.insert(id, model);
        #[cfg(any(feature = "gpu", test))]
        self.rough.insert(id, Default::default());
        Ok(())
    }

    /// `m3_drop`: true when `id` was living (SPEC-D.5.2).
    pub fn drop_model(&mut self, id: u32) -> bool {
        #[cfg(any(feature = "gpu", test))]
        self.rough.remove(&id);
        match self.live.remove(&id) {
            Some(m) => {
                self.bytes -= m.len;
                true
            }
            None => false,
        }
    }

    /// The living model `id`.
    pub fn get(&self, id: u32) -> Option<&Arc<Model>> {
        self.live.get(&id)
    }

    /// What the living model `id` costs at the most.
    #[cfg(any(feature = "gpu", test))]
    pub(crate) fn rough(&self, id: u32) -> Option<&crate::rough::Rough> {
        let model = self.live.get(&id)?;
        let rough = self.rough.get(&id)?;
        Some(rough.get_or_init(|| crate::rough::Rough::of(model)))
    }

    /// The ids of the living models, in order.
    pub fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.live.keys().copied()
    }

    /// Bytes of the living models, as SPEC-D.4.4 counts them.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Number of living models.
    pub fn len(&self) -> usize {
        self.live.len()
    }

    /// True when no model is living.
    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A triangle with the colours of Hopp's grass.
    pub(crate) fn triangle() -> Model {
        Model {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, -1.0]; 3],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            colors: vec![[0x6E, 0xD3, 0xA8]; 3],
            indices: vec![0, 1, 2],
            len: 8 + 3 * 36 + 6,
            skin: None,
        }
    }

    /// SPEC-D.5.1: the format reads back what was written, and what is not
    /// a model is `E_ARG`, one rule at a time.
    #[test]
    fn spec_d_5_1_m3_model_refuses_what_is_not_a_model() {
        let bytes = triangle().to_bytes();
        assert_eq!(bytes.len(), 122);
        assert_eq!(Model::parse(&bytes), Ok(triangle()));
        let set_u32 =
            |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        let set_f32 =
            |b: &mut Vec<u8>, at: usize, v: f32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        type Break = Box<dyn Fn(&mut Vec<u8>)>;
        let broken: Vec<Break> = vec![
            Box::new(|b| b.truncate(7)),
            Box::new(|b| b.push(0)),
            Box::new(move |b| set_u32(b, 0, 0)),
            Box::new(move |b| set_u32(b, 0, 65_537)),
            Box::new(move |b| set_u32(b, 4, 4)),
            Box::new(move |b| set_u32(b, 4, 0)),
            Box::new(|b| {
                let at = b.len() - 2;
                b[at] = 3;
            }),
            Box::new(move |b| set_f32(b, 8, f32::NAN)),
            Box::new(move |b| set_f32(b, 8 + 16, f32::INFINITY)),
            Box::new(move |b| set_f32(b, 8 + 28, 2.0e6)),
            Box::new(|b| b[8 + 35] = 1),
        ];
        for (i, br) in broken.iter().enumerate() {
            let mut b = bytes.clone();
            br(&mut b);
            assert_eq!(Model::parse(&b), Err(err::E_ARG), "rule {i}");
        }
        // The largest a model may be is a len the caller checks before it
        // copies; one byte more is refused here too.
        assert_eq!(
            Model::parse(&vec![0; m3::MAX_MODEL_BYTES as usize + 1]),
            Err(err::E_ARG)
        );
    }

    /// SPEC-D.4.4, SPEC-D.5.2: ids count up from 1 and are never given
    /// again; dropping frees the bytes; the main process takes only new ids.
    #[test]
    fn spec_d_5_2_a_dropped_id_never_comes_back() {
        let mut models = Models::default();
        assert_eq!(models.add(triangle()), Ok(1));
        assert_eq!(models.add(triangle()), Ok(2));
        assert_eq!(models.bytes(), 244);
        assert!(models.drop_model(1));
        assert!(!models.drop_model(1));
        assert_eq!((models.bytes(), models.len()), (122, 1));
        assert_eq!(models.add(triangle()), Ok(3));
        assert!(models.get(1).is_none() && models.get(3).is_some());
        let mut main = Models::default();
        main.insert(3, Arc::new(triangle())).unwrap();
        assert_eq!(main.insert(3, Arc::new(triangle())), Err(err::E_QUOTA));
        assert_eq!(main.insert(2, Arc::new(triangle())), Err(err::E_QUOTA));
    }

    /// SPEC-D.4.4: at most 4 096 living models and 64 MiB of them.
    #[test]
    fn spec_d_4_4_an_instance_holds_at_most_4096_models_and_64_mib() {
        let mut models = Models::default();
        for _ in 0..m3::MAX_MODELS {
            models.add(triangle()).unwrap();
        }
        assert_eq!(models.add(triangle()), Err(err::E_QUOTA));
        models.drop_model(7);
        assert!(models.add(triangle()).is_ok());
        let mut models = Models::default();
        let mut big = triangle();
        big.len = 30 << 20;
        models.add(big.clone()).unwrap();
        models.add(big.clone()).unwrap();
        assert_eq!(models.add(big), Err(err::E_QUOTA));
        let mut fits = triangle();
        fits.len = 4 << 20;
        assert!(models.add(fits).is_ok());
        assert_eq!(models.bytes(), 64 << 20);
    }

    /// SPEC-D.5.1: the last id is 2^31 - 1, so that no id reads as an
    /// error code when `m3_model` returns it as an `i32`; after it the
    /// instance gets `E_QUOTA`, whatever it has dropped. And the main
    /// process takes no id past it from a tab.
    #[test]
    fn spec_d_5_1_the_last_id_is_the_greatest_that_is_not_negative() {
        assert_eq!(m3::LAST_MODEL_ID, 2_147_483_647);
        let mut models = Models::default();
        // As far as an instance gets by uploading and dropping.
        models
            .insert(m3::LAST_MODEL_ID - 1, Arc::new(triangle()))
            .unwrap();
        let last = models.add(triangle()).unwrap();
        assert_eq!(last, m3::LAST_MODEL_ID);
        assert!(last as i32 > 0, "the id {last} reads as an error code");
        assert_eq!(
            models.add(triangle()),
            Err(err::E_QUOTA),
            "an id past 2^31 - 1 was given"
        );
        assert!(models.drop_model(last));
        assert_eq!(
            models.add(triangle()),
            Err(err::E_QUOTA),
            "ids are not given again after the last"
        );
        let mut main = Models::default();
        assert_eq!(
            main.insert(m3::LAST_MODEL_ID + 1, Arc::new(triangle())),
            Err(err::E_QUOTA),
            "the main process took an id no instance is given"
        );
        assert!(main.insert(m3::LAST_MODEL_ID, Arc::new(triangle())).is_ok());
    }

    /// A triangle with a skin of two joints: the first vertex on joint 0,
    /// the second on joint 1, the third half and half.
    pub(crate) fn skinned() -> Model {
        let mut m = triangle();
        m.skin = Some(Skin {
            joints: 2,
            of: vec![[0, 0, 0, 0], [1, 0, 0, 0], [0, 1, 0, 0]],
            weights: vec![[255, 0, 0, 0], [255, 0, 0, 0], [128, 127, 0, 0]],
        });
        m.len = 12 + 3 * 44 + 6;
        m
    }

    /// SPEC-L.2.1: a model with a skin reads back what was written, and
    /// what is not one is `E_ARG`, one rule at a time: the model's own
    /// rules (SPEC-D.5.1), the length, the joints 1–256, a joint of a
    /// vertex below them, and weights that sum to 255. The main process
    /// reads either kind with `read`, and the bytes of one are never the
    /// other.
    #[test]
    fn spec_l_2_1_m3_skin_refuses_what_is_not_a_skinned_model() {
        let bytes = skinned().to_bytes();
        assert_eq!(bytes.len(), 12 + 3 * 44 + 6);
        assert_eq!(Model::parse_skin(&bytes), Ok(skinned()));
        assert_eq!(Model::read(&bytes), Ok(skinned()));
        assert_eq!(Model::read(&triangle().to_bytes()), Ok(triangle()));
        assert_eq!(Model::parse(&bytes), Err(err::E_ARG));
        assert_eq!(Model::parse_skin(&triangle().to_bytes()), Err(err::E_ARG));
        let set_u32 =
            |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        type Break = Box<dyn Fn(&mut Vec<u8>)>;
        let vertex = |i: usize| 12 + 44 * i;
        let broken: Vec<Break> = vec![
            Box::new(|b| b.truncate(11)),
            Box::new(|b| b.push(0)),
            Box::new(move |b| set_u32(b, 0, 0)),
            Box::new(move |b| set_u32(b, 4, 4)),
            Box::new(move |b| set_u32(b, 8, 0)),
            Box::new(move |b| set_u32(b, 8, 257)),
            // An index past the vertices, a position not finite, a fourth
            // colour byte that is not 0: the model's own rules.
            Box::new(|b| {
                let at = b.len() - 2;
                b[at] = 3;
            }),
            Box::new(move |b| b[vertex(1)..vertex(1) + 4].copy_from_slice(&f32::NAN.to_le_bytes())),
            Box::new(move |b| b[vertex(0) + 35] = 1),
            // A joint of the model's two or more.
            Box::new(move |b| b[vertex(1) + 36] = 2),
            Box::new(move |b| b[vertex(2) + 39] = 200),
            // Weights summing to 254 and to 256.
            Box::new(move |b| b[vertex(2) + 41] = 126),
            Box::new(move |b| b[vertex(0) + 41] = 1),
        ];
        for (i, br) in broken.iter().enumerate() {
            let mut b = bytes.clone();
            br(&mut b);
            assert_eq!(Model::parse_skin(&b), Err(err::E_ARG), "rule {i}");
            assert!(Model::read(&b).is_err(), "rule {i}");
        }
        // A joint with no weight is still a joint of the model's.
        let mut b = bytes.clone();
        b[vertex(0) + 37] = 1;
        assert!(Model::parse_skin(&b).is_ok());
        assert_eq!(
            Model::parse_skin(&vec![0; m3::MAX_SKIN_BYTES as usize + 1]),
            Err(err::E_ARG)
        );
        // The skin's bytes count in the instance's quota (SPEC-D.4.4).
        let mut models = Models::default();
        models.add(skinned()).unwrap();
        assert_eq!(models.bytes(), 12 + 3 * 44 + 6);
    }
}
