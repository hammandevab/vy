//! Figures and things an artist has drawn, brought in with `vy-dev import`
//! ([`crate::asset`]) and drawn as a game needs them: one figure with its
//! own pose ([`Figure`]), many of the same ([`Crowd`]) and things that
//! stand still ([`Things`]).
//!
//! - A figure keeps the pose it had, and each frame goes part of the way to
//!   the one it should have, so that a run goes over into a strike without
//!   a jump.
//! - A crowd shares poses: the skeleton is worked out once a pose, however
//!   many have it. What is left to pay for each is its triangles, eight
//!   fuel each (SPEC-9.3.4); `vy-dev import --triangles` makes the coarser
//!   model that a crowd and the far off need.
//! - Each is uploaded a part a frame, so that no frame goes past its budget
//!   (SPEC-5.3.3).
//!
//! Things are drawn in ABI 1.1 with [`Things::meshes`] and in fewer calls
//! in ABI 1.9 with [`Things::draw`] (`MANY`); figures and crowds need ABI
//! 1.9 for their bent skin (`BEND`, SPEC appendix L).

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::asset::{mul, Asset, Part, Pose, IDENTITY, M34};
use crate::error::VyError;
use crate::frame::Frame;
use crate::gait::{Feet, On};
use crate::m3::{self, Instance, Many, Mesh, ModelId};
use crate::prelude::ResourceId;
use crate::sight::{moved, Sight};
use crate::space::{apply, V3};

/// An asset, its parts uploaded so far and its painted image: what a
/// [`Figure`], a [`Crowd`] and [`Things`] are drawn from. A copy is of the
/// same: what one uploads the others have, and what one lets go of the
/// others draw no more until it is uploaded again. [`crate::store`] keeps
/// them for a page that has more of them than there is room for at once.
#[derive(Clone)]
pub struct Body<'a> {
    asset: Rc<Asset<'a>>,
    ids: Rc<RefCell<Vec<ModelId>>>,
    image: ResourceId,
    /// Its images in the file's order, when it has several.
    images: Rc<[ResourceId]>,
}

impl<'a> Body<'a> {
    /// About how much fuel it costs to draw it once: its triangles and its
    /// joints, as [`crate::thrift`] counts them.
    pub fn fuel(&self) -> f32 {
        use crate::thrift::{JOINT, THING, TRIANGLE};
        let part = |p: &Part<'_>| {
            let turns = p.model.get(4..8).and_then(|b| b.first_chunk::<4>());
            let turns = turns.map_or(0, |b| u32::from_le_bytes(*b));
            let skin = p.skin.and_then(|k| self.asset.skins.get(usize::from(k)));
            let joints = skin.map_or(0, |s| s.joints.len());
            THING + TRIANGLE * (turns / 3) as f32 + JOINT * joints as f32
        };
        self.asset.parts.iter().map(part).sum()
    }

    /// Reads an asset `vy-dev import` made, whose painted image is `image`:
    /// `Arg` when the bytes are not one. For a large one a frame of its own.
    pub fn new(bytes: &'a [u8], image: ResourceId) -> Result<Self, VyError> {
        Ok(Body {
            asset: Rc::new(Asset::parse(bytes).map_err(|_| VyError::Arg)?),
            ids: Rc::default(),
            image,
            images: Rc::from([]),
        })
    }

    /// The same painted with several images, in the order the file names
    /// them ([`Asset::images`](crate::asset::Asset::images)): a figure whose
    /// skin and armour are one and whose clothes are another has twice the
    /// room for them. A part of an image that is not here has the first.
    pub fn painted(mut self, images: &[ResourceId]) -> Self {
        self.images = Rc::from(images);
        self
    }

    /// The image `part` is painted with.
    fn image_of(&self, part: &Part<'_>) -> Option<ResourceId> {
        let own = |k: u16| self.images.get(usize::from(k)).copied();
        part.image.map(|k| own(k).unwrap_or(self.image))
    }

    /// What was read.
    pub fn asset(&self) -> &Asset<'a> {
        &self.asset
    }

    /// Every part is uploaded.
    pub fn ready(&self) -> bool {
        self.ids.borrow().len() == self.asset.parts.len()
    }

    /// Uploads the next part; true while there are more. One a frame.
    pub fn upload_next(&self) -> Result<bool, VyError> {
        self.asset.upload_next(&mut self.ids.borrow_mut())
    }

    /// The bytes the next part takes with the client (SPEC-D.4.4), and
    /// whether it is a skin; 0 when every one is uploaded.
    pub fn next_bytes(&self) -> (usize, bool) {
        let next = self.asset.parts.get(self.ids.borrow().len());
        next.map_or((0, false), |p| (p.bytes(), p.skin.is_some()))
    }

    /// The bytes all its parts take with the client.
    pub fn bytes(&self) -> usize {
        self.asset.parts.iter().map(Part::bytes).sum()
    }

    /// The bytes the client holds of it now.
    pub fn held(&self) -> usize {
        let there = self.ids.borrow().len();
        self.asset.parts.iter().take(there).map(Part::bytes).sum()
    }

    /// How much of it the client has, 0 to 1.
    pub fn share(&self) -> f32 {
        match self.bytes() {
            0 => 1.0,
            all => self.held() as f32 / all as f32,
        }
    }

    /// Lets go of its models (SPEC-D.5.2), for this and all its copies:
    /// they draw nothing until it is uploaded again. A list that was laid
    /// before is drawn with them.
    pub fn drop_models(&self) -> Result<(), VyError> {
        self.ids.take().into_iter().try_for_each(m3::drop_model)
    }

    /// Draws it bent, for the nodes at `world` ([`Asset::world`]) placed by
    /// `at`: for a page that poses it itself, or several shapes as one. `how`
    /// may change the mesh of each part.
    pub fn bends_at(
        &self,
        f: &mut Frame,
        at: &M34,
        world: &[M34],
        how: impl Fn(usize, &mut Mesh),
    ) -> Result<(), VyError> {
        let ids = self.ids.borrow();
        self.asset.bends(f, &ids, at, world, |k, part, m| {
            let mut mesh = self.mesh(part, m, [1.0; 3]);
            how(k, &mut mesh);
            mesh
        })
    }

    /// The part's mesh at `m`, `tint` times its own colour.
    fn mesh(&self, part: &Part<'_>, m: M34, tint: V3) -> Mesh {
        let mut mesh = Mesh::new(m);
        mesh.tint = core::array::from_fn(|k| part.tint[k] * tint[k]);
        mesh.gloss = part.gloss;
        mesh.unlit = part.unlit;
        mesh.image = self.image_of(part);
        mesh
    }
}

/// The pose of `asset` at `t` seconds into the clip `clip`; `None` when it
/// has no such clip. With `root` named, that joint's way over the ground
/// since the clip's first moment is kept and where it began is not: the
/// page says where the figure stands, and a clip drawn a little to the side
/// does not move it.
fn pose_of(asset: &Asset<'_>, clip: &str, t: f32, root: Option<&str>) -> Option<Pose> {
    let clip = asset.clip(clip)?;
    let mut pose = asset.rest();
    asset.sample(clip, t, &mut pose);
    if let Some(root) = root.and_then(|r| asset.node(r)) {
        let began = asset.place_at(clip, root, 0.0);
        for k in [0, 2] {
            pose.local[root].t[k] -= began[k];
        }
    }
    Some(pose)
}

/// One figure: its skeleton posed and moved by the page, bent by the
/// client.
pub struct Figure<'a> {
    body: Body<'a>,
    pose: Option<Pose>,
    world: Vec<M34>,
    at: M34,
}

impl<'a> Figure<'a> {
    /// About how much fuel it costs to pose it and draw it, once.
    pub fn fuel(&self) -> f32 {
        crate::thrift::POSE + self.body.fuel()
    }

    /// Reads an asset `vy-dev import` made, whose painted image is `image`:
    /// `Arg` when the bytes are not one. For a large one a frame of its own.
    pub fn new(bytes: &'a [u8], image: ResourceId) -> Result<Self, VyError> {
        Ok(Self::of(Body::new(bytes, image)?))
    }

    /// One of `body`, which others may be of too.
    pub fn of(body: Body<'a>) -> Self {
        Figure {
            body,
            pose: None,
            world: Vec::new(),
            at: IDENTITY,
        }
    }

    /// Another of the same, with a pose of its own: it shares what was read
    /// and what is uploaded, so that a second player in the same body costs
    /// neither memory nor a frame of reading.
    pub fn again(&self) -> Self {
        Self::of(self.body.clone())
    }

    /// What was read: its clips, its nodes and their rest.
    pub fn asset(&self) -> &Asset<'a> {
        &self.body.asset
    }

    /// Every part is uploaded.
    pub fn ready(&self) -> bool {
        self.body.ready()
    }

    /// Uploads the next part; true while there are more. One a frame.
    pub fn upload_next(&mut self) -> Result<bool, VyError> {
        self.body.upload_next()
    }

    /// Its pose `t` seconds into the clip `clip`, which is held at its
    /// ends; `Arg` when it has none of that name. The joint `root` (most
    /// often `Hips`) is held over where it began ([`Figure::go`] says where
    /// the figure stands), and its way from there is kept.
    pub fn clip(&self, clip: &str, t: f32, root: Option<&str>) -> Result<Pose, VyError> {
        pose_of(&self.body.asset, clip, t, root).ok_or(VyError::Arg)
    }

    /// Goes `w` (0–1) of the way from the pose it has to `pose`, and stands
    /// at `at`. With `w` as `1 − e^(−rate · dt)` ([`crate::math::exp`]) a
    /// `rate` of 24 is quick and 10 is heavy, at any number of frames a
    /// second.
    pub fn go(&mut self, pose: Pose, w: f32, at: M34) {
        let now = match self.pose.take() {
            Some(mut was) if w < 1.0 => {
                was.blend(&pose, w.max(0.0));
                was
            }
            _ => pose,
        };
        self.world = self.body.asset.world(&now);
        self.pose = Some(now);
        self.at = at;
    }

    /// The same on its own feet ([`Feet`]): its legs are bent last, after the
    /// pose is mixed with the one before, so that a foot that bears does not
    /// drift.
    ///
    /// ```ignore
    /// let at = place([p[0], height(p), p[1]], yaw);
    /// figure.stands(pose, w, at, &mut self.feet, &On { at: p, yaw, goes, turns, stands }, &height, dt);
    /// ```
    #[allow(clippy::too_many_arguments)]
    pub fn stands(
        &mut self,
        pose: Pose,
        w: f32,
        at: M34,
        feet: &mut Feet,
        on: &On,
        ground: &dyn Fn([f32; 2]) -> f32,
        dt: f32,
    ) {
        let mut now = match self.pose.take() {
            Some(mut was) if w < 1.0 => {
                was.blend(&pose, w.max(0.0));
                was
            }
            _ => pose,
        };
        // What the next is mixed with is the clips', without the ground.
        self.pose = Some(now.clone());
        feet.stand(&self.body.asset, &mut now, on, ground, dt);
        self.world = self.body.asset.world(&now);
        self.at = at;
    }

    /// Moves it whole to `at`, in the pose it has: for one so far off that a
    /// pose every other frame is as good as one in each.
    pub fn moves_to(&mut self, at: M34) {
        self.at = at;
    }

    /// Forgets the pose it had: the next [`Figure::go`] goes all the way.
    pub fn forget(&mut self) {
        self.pose = None;
    }

    /// Where it stands.
    pub fn at(&self) -> &M34 {
        &self.at
    }

    /// The point `p` of node `name`'s own space, in the world, as it is
    /// posed now: a sword's tip, a hand. A name it does not have is the
    /// figure itself.
    pub fn point(&self, name: &str, p: V3) -> V3 {
        match self.asset().node(name).and_then(|n| self.world.get(n)) {
            Some(m) => apply(&self.at, apply(m, p)),
            None => apply(&self.at, p),
        }
    }

    /// Where in the world a thing is that goes with the joint `name` and was
    /// put at `m` on the figure as its skin was bound: a hat measured
    /// against the head it is drawn with. `None` for what is no joint, or
    /// before the first [`Figure::go`]. In a figure of several skins it is
    /// the first that has the joint.
    pub fn worn(&self, name: &str, m: &M34) -> Option<M34> {
        let asset = self.asset();
        let node = asset.node(name)?;
        let world = self.world.get(node)?;
        let bound = asset.skins.iter().find_map(|s| {
            let k = s.joints.iter().position(|&j| usize::from(j) == node)?;
            s.inverse_binds.get(k)
        })?;
        Some(mul(&self.at, &mul(&mul(world, bound), m)))
    }

    /// Draws its rigid parts, what it holds: among the frame's meshes,
    /// before [`Frame::look`] (SPEC-D.4.2).
    pub fn meshes(&self, f: &mut Frame) -> Result<(), VyError> {
        let b = &self.body;
        if self.world.is_empty() {
            return Ok(());
        }
        b.asset
            .meshes(f, &b.ids.borrow(), &self.at, &self.world, |_, part, m| {
                b.mesh(part, m, [1.0; 3])
            })
    }

    /// Draws its skin, bent, `tint` times its own colours: after the
    /// layer's settings and before its glass (SPEC-L.2.3).
    pub fn bends(&self, f: &mut Frame, tint: V3) -> Result<(), VyError> {
        self.bends_by(f, |_, _| tint)
    }

    /// Draws `other` in its place, bent as this one is: a simpler shape of
    /// the same figure for when it is far off. Both files are to have the
    /// same nodes in the same order, as two made from one skeleton have; one
    /// that has not is not drawn and is `Arg`.
    pub fn bends_as(&self, f: &mut Frame, other: &Body<'_>, tint: V3) -> Result<(), VyError> {
        let (mine, its) = (&self.body.asset.nodes, &other.asset.nodes);
        if self.world.is_empty() {
            return Ok(());
        }
        let joints = other.asset.skins.iter().flat_map(|s| &s.joints);
        let same = |&n: &u16| {
            let n = usize::from(n);
            matches!((mine.get(n), its.get(n)), (Some(a), Some(b)) if a.name == b.name)
        };
        if !joints.into_iter().all(same) {
            return Err(VyError::Arg);
        }
        let ids = other.ids.borrow();
        other
            .asset
            .bends(f, &ids, &self.at, &self.world, |_, part, m| {
                other.mesh(part, m, tint)
            })
    }

    /// The same with a tint for each part the skin has: a figure whose
    /// skin, hair and clothes are parts of their own, painted grey, is drawn
    /// in the colours the player chose. `tint` is told the part and its
    /// place in [`Asset::parts`]. Go by the part (the name of its node, its
    /// image, its own colour) where the file comes from `vy-dev import`: it
    /// splits a large mesh, so a place is not the same in the next import.
    /// What hangs stiff on a joint is drawn by [`Figure::meshes`], in its
    /// own colour.
    pub fn bends_by(
        &self,
        f: &mut Frame,
        tint: impl Fn(usize, &Part<'_>) -> V3,
    ) -> Result<(), VyError> {
        let b = &self.body;
        if self.world.is_empty() {
            return Ok(());
        }
        b.asset
            .bends(f, &b.ids.borrow(), &self.at, &self.world, |k, part, m| {
                b.mesh(part, m, tint(k, part))
            })
    }
}

/// Many of one figure, in a few poses they share.
pub struct Crowd<'a> {
    body: Body<'a>,
    /// Each pose's joint matrices, a list a skin.
    poses: Vec<Vec<Vec<M34>>>,
}

impl<'a> Crowd<'a> {
    /// Reads an asset, as [`Figure::new`].
    pub fn new(bytes: &'a [u8], image: ResourceId) -> Result<Self, VyError> {
        Ok(Self::of(Body::new(bytes, image)?))
    }

    /// Many of `body`, which others may be of too.
    pub fn of(body: Body<'a>) -> Self {
        Crowd {
            body,
            poses: Vec::new(),
        }
    }

    /// What was read.
    pub fn asset(&self) -> &Asset<'a> {
        &self.body.asset
    }

    /// Every part is uploaded.
    pub fn ready(&self) -> bool {
        self.body.ready()
    }

    /// Uploads the next part; true while there are more. One a frame.
    pub fn upload_next(&mut self) -> Result<bool, VyError> {
        self.body.upload_next()
    }

    /// Lets go of its models: for a body that is read again if it is needed,
    /// in a page with more of them than there is room for at once
    /// (SPEC-D.5.2). A list that was laid before is drawn with them.
    pub fn drop_models(self) -> Result<(), VyError> {
        self.body.drop_models()
    }

    /// A pose of a clip, as [`Figure::clip`].
    pub fn clip(&self, clip: &str, t: f32, root: Option<&str>) -> Result<Pose, VyError> {
        pose_of(&self.body.asset, clip, t, root).ok_or(VyError::Arg)
    }

    /// The frame's poses begin anew.
    pub fn clear(&mut self) {
        self.poses.clear();
    }

    /// Adds a pose for this frame and gives its number, for
    /// [`Crowd::draw`].
    pub fn pose(&mut self, pose: &Pose) -> usize {
        let a = &self.body.asset;
        let world = a.world(pose);
        // Not of a skin that no part hangs on.
        let hangs = |s: usize| a.parts.iter().any(|p| p.skin == Some(s as u16));
        let joints = |s: usize| {
            if hangs(s) {
                a.joints(s, &world)
            } else {
                Vec::new()
            }
        };
        self.poses.push((0..a.skins.len()).map(joints).collect());
        self.poses.len() - 1
    }

    /// Draws one of them at `at` in pose `pose`, `tint` times its own
    /// colours; `Arg` for a pose this frame does not have. Where
    /// [`Figure::bends`] may stand. A rigid part, a sword of its own, is
    /// not drawn: it would stand among the meshes.
    pub fn draw(&self, f: &mut Frame, pose: usize, at: &M34, tint: V3) -> Result<(), VyError> {
        self.draw_as(f, pose, at, tint, self.body.image)
    }

    /// As [`Crowd::draw`], with another image in place of the painted one:
    /// the same body in another coat, for no more than the image.
    pub fn draw_as(
        &self,
        f: &mut Frame,
        pose: usize,
        at: &M34,
        tint: V3,
        image: ResourceId,
    ) -> Result<(), VyError> {
        let b = &self.body;
        let joints = self.poses.get(pose).ok_or(VyError::Arg)?;
        for (part, &id) in b.asset.parts.iter().zip(b.ids.borrow().iter()) {
            if let Some(skin) = part.skin {
                let mut mesh = b.mesh(part, *at, tint);
                mesh.image = mesh.image.map(|_| image);
                f.bend(id, &mesh, &joints[skin as usize])?;
            }
        }
        Ok(())
    }
}

/// Things that stand still: one asset at rest in many places, each part
/// drawn once with all of them (`MANY`, SPEC-L.16).
pub struct Things<'a> {
    body: Body<'a>,
    at: Vec<(M34, V3)>,
    /// They cast shadows; true from the start.
    pub casts: bool,
    /// Their gloss, in place of the asset's own.
    pub gloss: f32,
    /// They have lines of their own under a `Toon`; true from the start.
    pub lined: bool,
    laid: Vec<Laid>,
}

/// A part at all its places.
struct Laid {
    image: Option<ResourceId>,
    unlit: bool,
    instances: Vec<Instance>,
    /// The ball round each of them, for [`Things::draw_seen`].
    balls: Vec<(V3, f32)>,
}

impl<'a> Things<'a> {
    /// About how much fuel it costs to draw them.
    pub fn fuel(&self) -> f32 {
        self.body.fuel() * self.at.len() as f32
    }

    /// Reads an asset, as [`Figure::new`], to stand at each of `at`, with
    /// a tint each.
    pub fn new(bytes: &'a [u8], image: ResourceId, at: Vec<(M34, V3)>) -> Result<Self, VyError> {
        Ok(Self::bare(Body::new(bytes, image)?, at))
    }

    /// Of `body`, which others may be of too, at each of `at`: where every
    /// part is, in every place, is worked out here and now.
    pub fn of(body: Body<'a>, at: Vec<(M34, V3)>) -> Self {
        let mut things = Self::bare(body, at);
        things.lays();
        things
    }

    fn bare(body: Body<'a>, at: Vec<(M34, V3)>) -> Self {
        Things {
            body,
            at,
            casts: true,
            gloss: 0.0,
            lined: true,
            laid: Vec::new(),
        }
    }

    /// Every part is uploaded.
    pub fn ready(&self) -> bool {
        self.body.ready()
    }

    /// Uploads the next part; true while there are more. One a frame.
    /// With the last, every part's place in every thing is worked out, once
    /// for all.
    pub fn upload_next(&mut self) -> Result<bool, VyError> {
        let more = self.body.upload_next()?;
        if !more {
            self.lays();
        }
        Ok(more)
    }

    /// Each part's place in every thing, once for all.
    fn lays(&mut self) {
        if !self.laid.is_empty() {
            return;
        }
        let b = &self.body;
        let world = b.asset.world(&b.asset.rest());
        let laid = b.asset.parts.iter().map(|part| {
            let instances: Vec<Instance> = self
                .at
                .iter()
                .map(|(at, tint)| Instance {
                    matrix: mul(at, &world[part.node as usize]),
                    tint: core::array::from_fn(|k| part.tint[k] * tint[k]),
                })
                .collect();
            let ball = part.ball();
            Laid {
                image: b.image_of(part),
                unlit: part.unlit,
                balls: instances.iter().map(|i| moved(&i.matrix, ball)).collect(),
                instances,
            }
        });
        self.laid = laid.collect();
    }

    /// The parts that are uploaded, each with its model: all of them or, for
    /// a body that was let go of, none.
    fn parts(&self) -> impl Iterator<Item = (ModelId, &Laid)> {
        let ids: Vec<ModelId> = self.body.ids.borrow().clone();
        ids.into_iter().zip(&self.laid)
    }

    /// Draws them all as a mesh each, among the frame's meshes, right after
    /// [`Frame::scene`]: for a page of ABI 1.1, which every client since
    /// 0.4.0 shows. A list has at most 4 096 meshes (SPEC-D.4.3).
    pub fn meshes(&self, f: &mut Frame) -> Result<(), VyError> {
        self.meshes_at(f, &IDENTITY)
    }

    /// [`Things::meshes`] with every place moved by `at`: one thing that
    /// moves whole, a boat or a cart, or a group that keeps together.
    pub fn meshes_at(&self, f: &mut Frame, at: &M34) -> Result<(), VyError> {
        for (id, part) in self.parts() {
            for one in &part.instances {
                let mut mesh = Mesh::new(mul(at, &one.matrix));
                mesh.image = part.image;
                mesh.tint = one.tint;
                mesh.gloss = self.gloss;
                mesh.unlit = part.unlit;
                mesh.casts = self.casts;
                mesh.receives = !part.unlit;
                f.mesh(id, &mesh)?;
            }
        }
        Ok(())
    }

    /// Draws them all, a call a part, once they are uploaded: where
    /// [`Frame::many`] may stand. None is nothing drawn. ABI 1.9.
    pub fn draw(&self, f: &mut Frame) -> Result<(), VyError> {
        for (id, part) in self.parts() {
            self.lay(f, id, part, &part.instances)?;
        }
        Ok(())
    }

    /// [`Things::draw`] of those `sight` sees, or whose shadow it sees: the
    /// others would cost the frame their triangles for nothing.
    pub fn draw_seen(&self, f: &mut Frame, sight: &Sight) -> Result<(), VyError> {
        let mut here = Vec::new();
        for (id, part) in self.parts() {
            here.clear();
            for (one, &(at, r)) in part.instances.iter().zip(&part.balls) {
                if sight.sees(at, r) || self.casts && sight.sees_shadow(at, r) {
                    here.push(*one);
                }
            }
            self.lay(f, id, part, &here)?;
        }
        Ok(())
    }

    fn lay(
        &self,
        f: &mut Frame,
        id: ModelId,
        part: &Laid,
        instances: &[Instance],
    ) -> Result<(), VyError> {
        if instances.is_empty() {
            return Ok(());
        }
        f.many(
            id,
            &Many {
                image: part.image,
                gloss: self.gloss,
                unlit: part.unlit,
                casts: self.casts,
                receives: !part.unlit,
                lined: self.lined,
                instances,
            },
        )
    }
}
