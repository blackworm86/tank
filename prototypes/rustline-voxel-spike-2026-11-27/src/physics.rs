// PROTOTYPE - NOT FOR PRODUCTION
// S4.3, the physics world of the collapses (S4-SOLVER.md sections 7, 8 and 10): Rapier (rapier3d 0.36.1, through
// bevy_rapier3d 0.37.0) stepped by the spike itself at a fixed 60 Hz, at most 2 steps a frame (a slow frame slows
// the pieces down instead of piling up steps), with soft CCD on every piece.
//
// The world is never one collider. It becomes physics only where an awake piece passes: cubic tiles of 8 m (32^3
// voxels), each a parry `Voxels` shape holding only the surface voxels of its cube. A tile is copied on the main
// thread (34^3 materials with a one-voxel border, so the surface is right at the cube's faces) and shaped on a
// worker thread; at most 4 start a frame, 128 live, and one with no awake piece near for 2 s is dropped. A tile
// joining a live neighbour merges the voxel states across the face they share (`combine_voxel_states`), so nothing
// sliding over the seam meets an inner edge. A change to the world inside a live tile queues it again; until the new
// one is in, the old one stays.
//
// The two hand-over rules: a piece born from the world ignores contacts with a tile built before it was born (the
// tile still holds the piece's own voxels; the new one comes in 1-3 frames); a piece set down stays fixed until a
// tile built after it holds it (S4.6). S4.5: the first rule holds only for the tiles that overlap the box the piece
// was born in (a tile elsewhere, however old, does not hold the piece's voxels and must hold the piece).
//
// S4.5: a piece born from the world is one compound collider of its recipe's boxes (at most 12), with the mass of
// its voxels; its body's origin is the centre of its volume.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::Instant;

use bevy::math::{IVec3, Quat, Vec3};
use bevy::prelude::{Entity, Resource};
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use bevy_rapier3d::rapier::prelude as rp;
use serde::Deserialize;

use crate::voxel::{VoxelWorld, solid};

/// spike.toml `[physics]` (S4-SOLVER.md section 15).
#[derive(Deserialize, Clone, Debug)]
pub struct PhysCfg {
    pub enabled: bool,
    /// m/s^2 (`collapse_g`).
    pub gravity: f32,
    /// Fixed step rate and the most steps a frame.
    pub hz: f32,
    pub max_steps: u32,
    /// Tile side in voxels, tiles alive at most, tiles started a frame, seconds a tile lives with no awake piece near.
    pub tile_vox: i32,
    pub tile_max_live: usize,
    pub tile_per_frame: usize,
    pub tile_idle_s: f32,
    /// A piece wants the tiles under its box grown by `tile_lead_s` of its speed plus `tile_margin_m`.
    pub tile_lead_s: f32,
    pub tile_margin_m: f32,
    /// Merge the voxel states across the faces of neighbouring tiles.
    pub tile_combine: bool,
    /// The reserve of S4-SOLVER.md section 7: a tile is a compound of greedy boxes over its solid voxels instead of a
    /// `Voxels` shape.
    #[serde(default)]
    pub tile_boxes: bool,
    /// Sleep: m/s, rad/s, and seconds under both.
    pub sleep_lin: f32,
    pub sleep_ang: f32,
    pub sleep_s: f32,
    /// Mass of one voxel of weight 1 (a 25 cm concrete voxel), kg.
    pub kg_per_weight: f32,
    pub friction: f32,
    pub restitution: f32,
    /// Soft CCD distance, m.
    pub soft_ccd_m: f32,
    /// S4.4: the pieces are drawn as voxels (their own volume, ray marched); off = Bevy cubes (S4.3).
    #[serde(default)]
    pub draw_voxels: bool,
    /// A piece touching only tiles that moves up faster than this (m/s) counts as a jump (S4.3 evidence).
    pub jump_vy: f32,
}

/// A tile's collider has this bit in its user data; the low 64 bits are the step it was built on.
const TILE: u128 = 1 << 127;
/// A piece born from the world has this bit; the low 64 bits are its birth step.
const FROM_WORLD: u128 = 1 << 126;
const STEP_MASK: u128 = u64::MAX as u128;

#[inline]
fn rv(v: Vec3) -> rp::Vector {
    rp::Vector::new(v.x, v.y, v.z)
}
#[inline]
fn bv(v: rp::Vector) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// Which voxels of a box tile's copy (34^3, from one voxel before the tile's corner) are solid: the ghost-contact
/// filter reads it.
pub struct SolidMap {
    origin: Vec3,
    n: usize,
    bits: Vec<u64>,
}

impl SolidMap {
    fn new(mats: &[u8], n: usize, origin: Vec3) -> Self {
        let mut bits = vec![0u64; mats.len().div_ceil(64)];
        for (i, &m) in mats.iter().enumerate() {
            if solid(m) {
                bits[i / 64] |= 1 << (i % 64);
            }
        }
        Self { origin, n, bits }
    }
    fn solid_at(&self, p: Vec3, vm: f32) -> bool {
        let l = ((p - self.origin) / vm).floor();
        let n = self.n as f32;
        if l.x < 0.0 || l.y < 0.0 || l.z < 0.0 || l.x >= n || l.y >= n || l.z >= n {
            return false;
        }
        let i = l.x as usize + self.n * (l.y as usize + self.n * l.z as usize);
        self.bits[i / 64] & (1 << (i % 64)) != 0
    }
}

/// The contact filter of the first hand-over rule, and the ghost-contact filter of the box tiles: a contact whose
/// normal leaves a box through a face that has a solid voxel behind it (an inner face between two boxes of the
/// greedy split, or a tile's face against the next tile) is dropped.
struct Hooks<'a> {
    solid: &'a HashMap<rp::ColliderHandle, Arc<SolidMap>>,
    born: &'a HashMap<rp::ColliderHandle, Birth>,
    /// S4.6: the blocks of one break and what is left of the piece (one family) ignore each other until a step.
    kin: &'a HashMap<rp::ColliderHandle, (u32, u64)>,
    step: u64,
    /// A tile's side, metres.
    tile_m: f32,
    vm: f32,
}

/// S4.5: where and when a piece was born from the world (its box in metres, grown by a voxel; the step).
#[derive(Clone, Copy, Debug)]
pub struct Birth {
    pub step: u64,
    pub lo: Vec3,
    pub hi: Vec3,
}

impl rp::PhysicsHooks for Hooks<'_> {
    fn modify_solver_contacts(&self, ctx: &mut rp::ContactModificationContext) {
        let (tile1, map) = match (self.solid.get(&ctx.collider1), self.solid.get(&ctx.collider2)) {
            (Some(m), _) => (true, m.clone()),
            (None, Some(m)) => (false, m.clone()),
            _ => return,
        };
        let vm = self.vm;
        let tile = if tile1 { ctx.collider1 } else { ctx.collider2 };
        let tc = &ctx.colliders[tile];
        let origin = bv(tc.translation());
        let boxes = tc.shape().as_compound().map(|c| c.shapes());
        let Some(r) = ctx.rigid_mut() else { return };
        // The manifold normal points from collider 1 to collider 2: out of the tile when the tile is collider 1.
        let out = if tile1 { bv(*r.normal) } else { -bv(*r.normal) };
        // The centre of the box touched: the sample point moves 2 cm towards it, off the boundaries a point on an
        // edge sits on.
        let sub = if tile1 { r.manifold.subshape1 } else { r.manifold.subshape2 } as usize;
        let centre = boxes.and_then(|b| b.get(sub)).map(|(pose, _)| origin + bv(pose.translation));
        // Every axis the normal leans along (a face, an edge, a corner) must lead to air half a voxel off the point:
        // a real face or a convex edge of the world does, a face or edge between two boxes does not.
        let axes: Vec<Vec3> = [Vec3::X * out.x, Vec3::Y * out.y, Vec3::Z * out.z]
            .into_iter()
            .filter(|a| a.length() > 0.3)
            .map(|a| a.signum() * Vec3::new((a.x != 0.0) as u8 as f32, (a.y != 0.0) as u8 as f32, (a.z != 0.0) as u8 as f32))
            .collect();
        let ghost = |p: Vec3| {
            let p = centre.map(|c| p + (c - p).normalize_or_zero() * 0.02).unwrap_or(p);
            axes.iter().any(|a| map.solid_at(p + *a * (vm * 0.5), vm))
        };
        r.solver_contacts.retain(|c| !ghost(bv(if tile1 { c.anchor1 } else { c.anchor2 })));
    }

    fn filter_contact_pair(&self, c: &rp::PairFilterContext) -> Option<rp::SolverFlags> {
        if let (Some(a), Some(b)) = (self.kin.get(&c.collider1), self.kin.get(&c.collider2))
            && a.0 == b.0
            && self.step < a.1.max(b.1)
        {
            return None;
        }
        let (a, b) = (c.colliders[c.collider1].user_data, c.colliders[c.collider2].user_data);
        let (tile, tile_h, piece_h) = if a & TILE != 0 {
            (a, c.collider1, c.collider2)
        } else if b & TILE != 0 {
            (b, c.collider2, c.collider1)
        } else {
            return Some(rp::SolverFlags::COMPUTE_RIGID_IMPULSES);
        };
        let Some(birth) = self.born.get(&piece_h) else { return Some(rp::SolverFlags::COMPUTE_RIGID_IMPULSES) };
        let lo = bv(c.colliders[tile_h].translation());
        let hi = lo + Vec3::splat(self.tile_m);
        let overlaps = lo.cmplt(birth.hi).all() && hi.cmpgt(birth.lo).all();
        if overlaps && (tile & STEP_MASK) < birth.step as u128 {
            None
        } else {
            Some(rp::SolverFlags::COMPUTE_RIGID_IMPULSES)
        }
    }
}

struct Tile {
    col: Option<rp::ColliderHandle>,
    /// App seconds an awake piece last wanted it.
    used: f32,
    /// S4.6: the serial of the copy it was built from (the second hand-over rule).
    serial: u64,
}

/// What a worker returns for a tile.
pub struct Built {
    key: IVec3,
    col: Option<rp::Collider>,
    surface: usize,
    solid: Option<Arc<SolidMap>>,
    ms: f64,
    serial: u64,
}

/// S4.6: a piece hit something (S4-SOLVER.md section 8): the jump of its velocity at the deepest contact point in one
/// step, m/s; that point, metres; whether it hit the world (a tile) or another piece.
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub h: rp::RigidBodyHandle,
    pub v: f32,
    pub at: Vec3,
    pub on_tile: bool,
}

/// A rigid piece. S4.3: one box (the blocks of the rain); S4.5 gives the pieces born from the world their boxes.
pub struct Piece {
    pub h: rp::RigidBodyHandle,
    pub half: Vec3,
    pub mat: u8,
    pub entity: Option<Entity>,
    /// S4.4: the slot of its volume in the pieces' atlas, when it is drawn as voxels.
    pub draw: Option<u32>,
    /// Touched a tile once; was thrown up (see `after_step`); its vertical speed after the last step.
    pub landed: bool,
    pub jumped: bool,
    pub vy: f32,
    /// S4.5: the volume of a piece born from the world ((material, damage) a voxel, size = half * 2 / vm), until the
    /// drawing takes it.
    pub vol: Option<Vec<u8>>,
    /// S4.6: born from the world (or broken from such a piece): it breaks, digs and is set down; the rain's blocks not.
    pub world: bool,
    /// S4.6: the step it was born on, seconds awake, its velocity, spin and centre of mass after the last step, the
    /// side of the blocks it was broken with (0: not from a break), set down (fixed), the step of its last impact.
    pub born_step: u64,
    pub awake_s: f32,
    pub prev: (Vec3, Vec3, Vec3),
    pub broken: i32,
    pub fixed: bool,
    pub last_hit: u64,
}

/// One frame of the physics, for the measurement.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameRec {
    pub steps: u32,
    pub step_ms: f64,
    pub awake: usize,
    pub live_tiles: usize,
    /// Main thread: tile copies started, and ms of copying and of putting the finished ones in (with the merge).
    pub tiles_started: usize,
    pub copy_ms: f64,
    pub insert_ms: f64,
    pub tiles_in: usize,
    /// Tiles wanted but over the cap of live ones; tiles with a surface wanted this frame; tiles dropped for room.
    pub over_cap: usize,
    pub wanted: usize,
    pub evicted: usize,
    /// Rapier's own split of the steps (ms): collision detection, solver, CCD; contact pairs and contacts.
    pub cd_ms: f64,
    pub solver_ms: f64,
    pub ccd_ms: f64,
    pub pairs: usize,
    pub contacts: usize,
    /// Rapier: whole step, user changes (tiles in and out), islands; and the spike's own check after each step.
    pub rapier_ms: f64,
    pub user_ms: f64,
    pub island_ms: f64,
    pub after_ms: f64,
}

#[derive(Resource)]
pub struct Phys {
    pub cfg: PhysCfg,
    pub w: rp::PhysicsWorld,
    vm: f32,
    acc: f32,
    pub step: u64,
    tiles: HashMap<IVec3, Tile>,
    queue: VecDeque<IVec3>,
    queued: HashSet<IVec3>,
    jobs: Vec<Task<Built>>,
    /// The solid maps of the live box tiles, by collider.
    solid: HashMap<rp::ColliderHandle, Arc<SolidMap>>,
    pub pieces: Vec<Piece>,
    /// Entities and atlas slots of pieces taken out by the physics itself (the safety net), for the caller to free.
    pub gone: Vec<(Option<Entity>, Option<u32>)>,
    /// Worker ms of every tile shaped, and its surface voxels.
    pub tile_ms: Vec<(f64, usize)>,
    pub jumps: usize,
    /// Pieces that went more than 1 m under the height map (the safety net takes them out).
    pub fell_through: usize,
    /// S4.7: pieces taken out for a speed not finite or over 150 m/s.
    pub wild: usize,
    /// S4.5: the births of the pieces from the world (first hand-over rule), by collider.
    born: HashMap<rp::ColliderHandle, Birth>,
    /// S4.5: boxes (metres) whose tiles are wanted at once this frame (births waiting for their floor).
    pub want_boxes: Vec<(Vec3, Vec3)>,
    /// S4.5: tiles changed while their copy was already on a worker: built again as soon as that one is in.
    redo: HashSet<IVec3>,
    /// S4.6: the impacts of the frame's steps, for the caller; the least jump of velocity that is one (m/s, infinite:
    /// none) and the steps a piece waits after its birth or its last impact before another.
    pub impacts: Vec<Impact>,
    pub impact_v: f32,
    pub impact_cooldown: u64,
    /// S4.6: the families of the breaks, by collider (family, until step); tile copies started (their serials).
    kin: HashMap<rp::ColliderHandle, (u32, u64)>,
    copies: u64,
}

impl Phys {
    pub fn new(cfg: PhysCfg, vm: f32) -> Self {
        let mut w = rp::PhysicsWorld::new();
        w.gravity = rp::Vector::new(0.0, -cfg.gravity, 0.0);
        w.integration_parameters.dt = 1.0 / cfg.hz;
        w.physics_pipeline.counters.enable();
        Self {
            cfg,
            w,
            vm,
            acc: 0.0,
            step: 0,
            tiles: HashMap::new(),
            queue: VecDeque::new(),
            queued: HashSet::new(),
            jobs: Vec::new(),
            solid: HashMap::new(),
            pieces: Vec::new(),
            gone: Vec::new(),
            tile_ms: Vec::new(),
            jumps: 0,
            fell_through: 0,
            wild: 0,
            born: HashMap::new(),
            want_boxes: Vec::new(),
            redo: HashSet::new(),
            impacts: Vec::new(),
            impact_v: f32::INFINITY,
            impact_cooldown: 15,
            kin: HashMap::new(),
            copies: 0,
        }
    }

    /// A box piece of `half` metres a side, material `mat` of `weight`, at `pos`; `from_world` sets the first
    /// hand-over rule.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_box(&mut self, pos: Vec3, rot: Quat, half: Vec3, mat: u8, weight: f32, vel: Vec3, from_world: bool) -> usize {
        let kg = weight.max(0.05) * self.cfg.kg_per_weight * (half * 2.0 / self.vm).element_product();
        let r = Vec3::splat(half.length());
        let birth = from_world.then_some((pos - r, pos + r));
        self.spawn_piece(pos, rot, &[(Vec3::ZERO, half)], half, kg, mat, vel, birth)
    }

    /// S4.5: a piece of boxes (centre in the piece's frame and half sides, metres) whose volume is `half` a side, of
    /// `kg`, at `pos` (the centre of its volume). `birth` (metres) sets the first hand-over rule for the tiles that
    /// overlap that box.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_piece(&mut self, pos: Vec3, rot: Quat, boxes: &[(Vec3, Vec3)], half: Vec3, kg: f32, mat: u8, vel: Vec3, birth: Option<(Vec3, Vec3)>) -> usize {
        let c = &self.cfg;
        let mut body = rp::RigidBodyBuilder::dynamic()
            .pose(rp::Pose::from_parts(rv(pos), rp::Rotation::from_xyzw(rot.x, rot.y, rot.z, rot.w)))
            .linvel(rv(vel))
            .soft_ccd_prediction(c.soft_ccd_m)
            .build();
        let act = body.activation_mut();
        act.normalized_linear_threshold = c.sleep_lin;
        act.angular_threshold = c.sleep_ang;
        act.time_until_sleep = c.sleep_s;
        let h = self.w.insert_body(body);
        let shape = if boxes.len() == 1 && boxes[0].0 == Vec3::ZERO {
            rp::SharedShape::cuboid(boxes[0].1.x, boxes[0].1.y, boxes[0].1.z)
        } else {
            rp::SharedShape::compound(boxes.iter().map(|(o, hb)| (rp::Pose::from_translation(rv(*o)), rp::SharedShape::cuboid(hb.x, hb.y, hb.z))).collect())
        };
        let mut col = rp::ColliderBuilder::new(shape).mass(kg.max(1.0)).friction(c.friction).restitution(c.restitution);
        if birth.is_some() {
            col = col.user_data(FROM_WORLD | self.step as u128).active_hooks(rp::ActiveHooks::FILTER_CONTACT_PAIRS);
        }
        let ch = self.w.insert_collider(col, Some(h));
        if let Some((lo, hi)) = birth {
            let g = Vec3::splat(self.vm);
            self.born.insert(ch, Birth { step: self.step, lo: lo - g, hi: hi + g });
        }
        let com = bv(self.w.bodies[h].center_of_mass());
        self.pieces.push(Piece {
            h,
            half,
            mat,
            entity: None,
            draw: None,
            landed: false,
            jumped: false,
            vy: vel.y,
            vol: None,
            world: birth.is_some(),
            born_step: self.step,
            awake_s: 0.0,
            prev: (vel, Vec3::ZERO, com),
            broken: 0,
            fixed: false,
            last_hit: 0,
        });
        self.pieces.len() - 1
    }

    /// S4.6: piece i joins a family (the blocks of one break and what is left): its members ignore each other for
    /// `steps` steps, so boxes that overlap a little at birth do not throw them apart.
    pub fn set_kin(&mut self, i: usize, family: u32, steps: u64) {
        let until = self.step + steps;
        let cols: Vec<rp::ColliderHandle> = self.w.bodies[self.pieces[i].h].colliders().to_vec();
        for ch in cols {
            self.kin.insert(ch, (family, until));
            let c = &mut self.w.colliders[ch];
            c.set_active_hooks(c.active_hooks() | rp::ActiveHooks::FILTER_CONTACT_PAIRS);
        }
    }

    /// S4.6: sets piece i down: its body becomes fixed (it still holds what lies on it) while its voxels go back into
    /// the world.
    pub fn set_fixed(&mut self, i: usize) {
        let p = &mut self.pieces[i];
        p.fixed = true;
        self.w.bodies[p.h].set_body_type(rp::RigidBodyType::Fixed, true);
    }

    /// S4.6: piece i's velocity, spin and centre of mass (world).
    pub fn motion(&self, i: usize) -> (Vec3, Vec3, Vec3) {
        let b = &self.w.bodies[self.pieces[i].h];
        (bv(b.linvel()), bv(b.angvel()), bv(b.center_of_mass()))
    }

    /// S4.6: sets piece i spinning.
    pub fn set_angvel(&mut self, i: usize, w: Vec3) {
        let h = self.pieces[i].h;
        self.w.bodies[h].set_angvel(rv(w), true);
    }

    /// S4.6: the index of the piece with body h.
    pub fn index_of(&self, h: rp::RigidBodyHandle) -> Option<usize> {
        self.pieces.iter().position(|p| p.h == h)
    }

    /// S4.6: the serial of the last tile copy started; a tile from a later copy holds what was written before.
    pub fn copy_mark(&self) -> u64 {
        self.copies
    }

    /// S4.6, the second hand-over rule: whether every live tile over the box (metres, grown by a voxel) was built from
    /// a copy after `mark` and none is waiting to be built again (a tile not live holds nothing, and nothing awake
    /// wants it).
    pub fn held(&self, lo: Vec3, hi: Vec3, mark: u64) -> bool {
        let g = Vec3::splat(self.vm);
        let (a, b) = (self.tile_of(((lo - g) / self.vm).floor().as_ivec3()), self.tile_of(((hi + g) / self.vm).floor().as_ivec3()));
        for kz in a.z..=b.z {
            for ky in a.y.max(0)..=b.y {
                for kx in a.x..=b.x {
                    let k = IVec3::new(kx, ky, kz);
                    if self.queued.contains(&k) {
                        return false;
                    }
                    if let Some(t) = self.tiles.get(&k)
                        && t.col.is_some()
                        && t.serial <= mark
                    {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// S4.5: whether every tile over the box (metres, grown by the margin) is live (with a collider or all air).
    pub fn tiles_ready(&self, lo: Vec3, hi: Vec3) -> bool {
        let m = Vec3::splat(self.cfg.tile_margin_m);
        let (a, b) = (self.tile_of(((lo - m) / self.vm).floor().as_ivec3()), self.tile_of(((hi + m) / self.vm).floor().as_ivec3()));
        for kz in a.z..=b.z {
            for ky in a.y.max(0)..=b.y {
                for kx in a.x..=b.x {
                    if !self.tiles.contains_key(&IVec3::new(kx, ky, kz)) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// S4.5: queues again every live tile whose copy (one voxel of border) overlaps the world box [lo, hi) in voxels:
    /// the births and the dust are taken out with tracking off, so their edits are not in `world.edits`.
    pub fn note_box(&mut self, lo: IVec3, hi: IVec3) {
        let (a, b) = (self.tile_of(lo - IVec3::ONE), self.tile_of(hi));
        let keys: Vec<IVec3> = self.tiles.keys().chain(self.queued.iter()).copied().filter(|k| k.cmpge(a).all() && k.cmple(b).all()).collect();
        for k in keys {
            self.requeue(k);
        }
    }

    /// Takes piece i out (swap-remove: the last piece takes its index).
    pub fn remove_piece(&mut self, i: usize) -> Piece {
        let p = self.pieces.swap_remove(i);
        for ch in self.w.bodies[p.h].colliders() {
            self.born.remove(ch);
            self.kin.remove(ch);
        }
        let w = &mut self.w;
        w.bodies.remove(p.h, &mut w.islands, &mut w.colliders, &mut w.impulse_joints, &mut w.multibody_joints, &mut w.soft_bodies, true);
        p
    }

    pub fn pose(&self, i: usize) -> (Vec3, Quat) {
        let b = &self.w.bodies[self.pieces[i].h];
        let r = b.rotation();
        (bv(b.translation()), Quat::from_xyzw(r.x, r.y, r.z, r.w))
    }

    pub fn awake(&self) -> usize {
        self.pieces.iter().filter(|p| !p.fixed && !self.w.bodies[p.h].is_sleeping()).count()
    }

    /// Live tiles with a collider (the ones the cap counts).
    pub fn solid_tiles(&self) -> usize {
        self.tiles.values().filter(|t| t.col.is_some()).count()
    }

    /// Queues tile k again after a change. S4.5: one whose copy is already on a worker (queued, but not in the
    /// queue) is marked to be built once more when it comes in: its copy was taken before the change.
    fn requeue(&mut self, k: IVec3) {
        if self.queued.insert(k) {
            self.queue.push_back(k);
        } else if !self.queue.contains(&k) {
            self.redo.insert(k);
        }
    }

    fn tile_of(&self, v: IVec3) -> IVec3 {
        v.div_euclid(IVec3::splat(self.cfg.tile_vox))
    }

    /// Queues again every live tile over the world columns changed by the edits from index `from` on (`world.edits`,
    /// read and left for the collapse solver).
    pub fn note_edits(&mut self, world: &VoxelWorld, from: usize) {
        let t = self.cfg.tile_vox;
        let mut cols: HashSet<(i32, i32)> = HashSet::new();
        for &e in &world.edits[from.min(world.edits.len())..] {
            let c = (e & crate::voxel::EDIT_COL) as usize;
            cols.insert(((c % world.dims[0]) as i32 / t, (c / world.dims[0]) as i32 / t));
        }
        if cols.is_empty() {
            return;
        }
        let keys: Vec<IVec3> = self.tiles.keys().chain(self.queued.iter()).copied().filter(|k| cols.contains(&(k.x, k.z))).collect();
        for k in keys {
            self.requeue(k);
        }
    }

    /// One frame: wants the tiles under the awake pieces, starts up to `tile_per_frame` tile copies, puts in the tiles
    /// that are done, drops idle tiles, then steps (fixed rate, `max_steps` at most). `t` is app seconds; `ground_m`
    /// gives the height-map top at (x, z) metres, for the safety net.
    pub fn update(&mut self, world: &VoxelWorld, dt: f32, t: f32, ground_m: &dyn Fn(f32, f32) -> f32) -> FrameRec {
        let mut rec = FrameRec::default();
        let (vm, tv) = (self.vm, self.cfg.tile_vox);
        // Tiles wanted: those under a piece's box now come first (`urgent`), those its speed will reach after.
        let mut want: Vec<(IVec3, bool)> = Vec::new();
        for p in &self.pieces {
            let b = &self.w.bodies[p.h];
            if b.is_sleeping() || p.fixed {
                continue;
            }
            // S4.7: the lead is capped (a piece thrown absurdly fast wanted billions of tiles and hung the frame).
            let (pos, vel) = (bv(b.translation()), bv(b.linvel()).clamp_length_max(30.0));
            let r = p.half.length() + self.cfg.tile_margin_m;
            let lead = vel * self.cfg.tile_lead_s;
            let lo = pos.min(pos + lead) - Vec3::splat(r);
            let hi = pos.max(pos + lead) + Vec3::splat(r);
            let (a, z) = (self.tile_of((lo / vm).floor().as_ivec3()), self.tile_of((hi / vm).floor().as_ivec3()));
            let (na, nz) = (self.tile_of(((pos - Vec3::splat(r)) / vm).floor().as_ivec3()), self.tile_of(((pos + Vec3::splat(r)) / vm).floor().as_ivec3()));
            // Only the tiles of the map (a huge piece far off would loop over tiles that do not exist).
            let top = IVec3::new(world.dims[0] as i32, world.dims[1] as i32, world.dims[2] as i32) / tv - IVec3::ONE;
            let (a, z) = (a.clamp(IVec3::ZERO, top), z.clamp(IVec3::ZERO, top));
            for kz in a.z..=z.z {
                for ky in a.y.max(0)..=z.y {
                    for kx in a.x..=z.x {
                        let k = IVec3::new(kx, ky, kz);
                        want.push((k, k.cmpge(na).all() && k.cmple(nz).all()));
                    }
                }
            }
        }
        // S4.5: the floors the births wait for, urgent.
        for (lo, hi) in std::mem::take(&mut self.want_boxes) {
            let m = Vec3::splat(self.cfg.tile_margin_m);
            let (a, z) = (self.tile_of(((lo - m) / vm).floor().as_ivec3()), self.tile_of(((hi + m) / vm).floor().as_ivec3()));
            for kz in a.z..=z.z {
                for ky in a.y.max(0)..=z.y {
                    for kx in a.x..=z.x {
                        want.push((IVec3::new(kx, ky, kz), true));
                    }
                }
            }
        }
        let wd = world.dims.map(|d| d as i32 / tv);
        // One entry a tile, urgent if any piece needs it now.
        want.sort_unstable_by_key(|(k, u)| (k.x, k.y, k.z, !u));
        want.dedup_by_key(|(k, _)| *k);
        for (k, urgent) in want {
            if k.x < 0 || k.z < 0 || k.x >= wd[0] || k.y >= wd[1] || k.z >= wd[2] {
                continue;
            }
            if let Some(tile) = self.tiles.get_mut(&k) {
                tile.used = t;
                rec.wanted += tile.col.is_some() as usize;
            } else if self.queued.contains(&k) {
                // Already queued: an urgent one moves to the front.
                if urgent && let Some(i) = self.queue.iter().position(|q| *q == k) && i > 0 {
                    self.queue.remove(i);
                    self.queue.push_front(k);
                }
            } else {
                // A tile of air (its 64 cells empty) holds nothing: it is live at once, with no collider, and is not
                // counted in the cap.
                if tile_is_air(world, k, tv) {
                    self.tiles.insert(k, Tile { col: None, used: t, serial: 0 });
                    continue;
                }
                rec.wanted += 1;
                if self.solid_tiles() + self.queued.len() >= self.cfg.tile_max_live {
                    // Room is made by dropping the tile with a surface that was wanted longest ago (not this frame).
                    let lru = self.tiles.iter().filter(|(_, tl)| tl.col.is_some() && tl.used < t).min_by(|a, b| a.1.used.total_cmp(&b.1.used)).map(|(k, _)| *k);
                    match lru {
                        Some(old) => {
                            if let Some(Tile { col: Some(h), .. }) = self.tiles.remove(&old) {
                                self.drop_collider(h);
                            }
                            rec.evicted += 1;
                        }
                        None => {
                            rec.over_cap += 1;
                            continue;
                        }
                    }
                }
                self.queued.insert(k);
                if urgent {
                    self.queue.push_front(k);
                } else {
                    self.queue.push_back(k);
                }
            }
        }
        // Start copies.
        let n = (tv + 2) as usize;
        let t0 = Instant::now();
        while rec.tiles_started < self.cfg.tile_per_frame {
            let Some(k) = self.queue.pop_front() else { break };
            let lo = k * tv - IVec3::ONE;
            let mats = world.copy_mats(lo.to_array(), [n, n, n]);
            let cfg = self.cfg.clone();
            let step = self.step;
            self.copies += 1;
            let serial = self.copies;
            self.jobs.push(AsyncComputeTaskPool::get().spawn(async move {
                let mut b = build_tile(k, &mats, &cfg, vm, step);
                b.serial = serial;
                b
            }));
            rec.tiles_started += 1;
        }
        rec.copy_ms = t0.elapsed().as_secs_f64() * 1000.0;
        // Put in the tiles that are done, drop the idle ones (not those queued again).
        let t0 = Instant::now();
        let mut i = 0;
        while i < self.jobs.len() {
            if let Some(b) = check_ready(&mut self.jobs[i]) {
                drop(self.jobs.swap_remove(i));
                self.queued.remove(&b.key);
                self.tile_ms.push((b.ms, b.surface));
                let again = self.redo.remove(&b.key).then_some(b.key);
                self.put_tile(b, t);
                rec.tiles_in += 1;
                if let Some(k) = again {
                    self.queued.insert(k);
                    self.queue.push_front(k);
                }
            } else {
                i += 1;
            }
        }
        let idle: Vec<IVec3> = self
            .tiles
            .iter()
            .filter(|(k, tl)| t - tl.used > self.cfg.tile_idle_s && !self.queued.contains(*k))
            .map(|(k, _)| *k)
            .collect();
        for k in idle {
            if let Some(Tile { col: Some(h), .. }) = self.tiles.remove(&k) {
                self.drop_collider(h);
            }
        }
        rec.insert_ms = t0.elapsed().as_secs_f64() * 1000.0;
        // Steps.
        let h = 1.0 / self.cfg.hz;
        self.acc = (self.acc + dt).min(h * self.cfg.max_steps as f32);
        let t0 = Instant::now();
        while self.acc >= h && rec.steps < self.cfg.max_steps {
            self.acc -= h;
            self.step += 1;
            self.w.step_with_events(&Hooks { solid: &self.solid, born: &self.born, kin: &self.kin, step: self.step, tile_m: tv as f32 * vm, vm }, &());
            rec.steps += 1;
            let c = &self.w.physics_pipeline.counters;
            rec.cd_ms += c.stages.collision_detection_time.time_ms();
            rec.solver_ms += c.stages.solver_time.time_ms();
            rec.ccd_ms += c.stages.ccd_time.time_ms();
            rec.pairs = c.cd.ncontact_pairs;
            rec.contacts = c.solver.ncontacts;
            rec.rapier_ms += c.step_time_ms();
            rec.user_ms += c.stages.user_changes.time_ms();
            rec.island_ms += c.stages.island_construction_time.time_ms();
            let ta = Instant::now();
            self.after_step(ground_m);
            rec.after_ms += ta.elapsed().as_secs_f64() * 1000.0;
        }
        rec.step_ms = t0.elapsed().as_secs_f64() * 1000.0;
        rec.awake = self.awake();
        rec.live_tiles = self.solid_tiles();
        rec
    }

    /// Jumps, the safety net and (S4.6) the impacts, after each step.
    fn after_step(&mut self, ground_m: &dyn Fn(f32, f32) -> f32) {
        let mut out = Vec::new();
        let h = 1.0 / self.cfg.hz;
        for (i, p) in self.pieces.iter_mut().enumerate() {
            let b = &self.w.bodies[p.h];
            let (v, w, com) = (bv(b.linvel()), bv(b.angvel()), bv(b.center_of_mass()));
            let prev = std::mem::replace(&mut p.prev, (v, w, com));
            if b.is_sleeping() || p.fixed {
                continue;
            }
            p.awake_s += h;
            let pos = bv(b.translation());
            // S4.7, the safety net's second half: a piece with a speed that is not finite or over 150 m/s is taken out.
            if !v.is_finite() || !pos.is_finite() || v.length() > 150.0 {
                eprintln!("pezzo fuori controllo tolto: pos {pos:?} vel {v:?} half {:?} step {}", p.half, self.step);
                self.wild += 1;
                out.push(i);
                continue;
            }
            if pos.y < ground_m(pos.x, pos.z) - 1.0 - p.half.length() {
                if std::env::var("FALL_LOG").is_ok() {
                    eprintln!("fell: pos {pos:?} vel {:?} half {:?} ground {} step {}", bv(b.linvel()), p.half, ground_m(pos.x, pos.z), self.step);
                }
                out.push(i);
                continue;
            }
            let Some(&ch) = b.colliders().first() else { continue };
            let (mut tile, mut other) = (false, false);
            // S4.6: the deepest contact point (distance, world point, on a tile).
            let mut deep: Option<(f32, Vec3, bool)> = None;
            let pose = *self.w.colliders[ch].position();
            for pair in self.w.narrow_phase.contact_pairs_with(ch) {
                if !pair.has_any_active_contact() {
                    continue;
                }
                let me1 = pair.collider1 == ch;
                let o = if me1 { pair.collider2 } else { pair.collider1 };
                let on_tile = self.w.colliders[o].user_data & TILE != 0;
                if on_tile {
                    tile = true
                } else {
                    other = true
                }
                if !p.world {
                    continue;
                }
                for m in pair.manifolds() {
                    let sub = m.subshape_poses.as_ref().and_then(|s| if me1 { s.pos1 } else { s.pos2 });
                    for pt in &m.points {
                        if deep.is_none_or(|d| pt.dist < d.0) {
                            let lp = if me1 { pt.local_p1 } else { pt.local_p2 };
                            let lp = match sub {
                                Some(s) => s.transform_point(lp),
                                None => lp,
                            };
                            deep = Some((pt.dist, bv(pose.transform_point(lp)), on_tile));
                        }
                    }
                }
            }
            // S4.6, an impact (S4-SOLVER.md section 8): the velocity of the deepest contact point jumps by impact_v or
            // more in one step. One a piece at most every impact_cooldown steps, and none so soon after its birth.
            if let Some((_, at, on_tile)) = deep
                && self.step >= p.last_hit + self.impact_cooldown
                && self.step >= p.born_step + self.impact_cooldown
            {
                let before = prev.0 + prev.1.cross(at - prev.2);
                let after = v + w.cross(at - com);
                let dv = (after - before).length();
                if dv >= self.impact_v {
                    p.last_hit = self.step;
                    self.impacts.push(Impact { h: p.h, v: dv, at, on_tile });
                }
            }
            // A jump: a piece resting or sliding on the tiles alone (not falling onto them: its vertical speed was
            // above -1 m/s) whose vertical speed grows by more than `jump_vy` in one step.
            let vy = b.linvel().y;
            if tile && !other && p.landed && p.vy > -1.0 && vy - p.vy > self.cfg.jump_vy && !p.jumped {
                p.jumped = true;
                self.jumps += 1;
            }
            p.vy = vy;
            if tile {
                p.landed = true;
            }
        }
        for &i in out.iter().rev() {
            self.fell_through += 1;
            let p = self.remove_piece(i);
            self.gone.push((p.entity, p.draw));
        }
    }

    /// Puts a shaped tile in (replacing the old one), merging the voxel states with the live face neighbours.
    fn put_tile(&mut self, mut b: Built, t: f32) {
        let old = self.tiles.remove(&b.key);
        let used = old.as_ref().map(|o| o.used).unwrap_or(t);
        if let Some(h) = old.and_then(|o| o.col) {
            self.drop_collider(h);
        }
        let Some(mut col) = b.col.take() else {
            self.tiles.insert(b.key, Tile { col: None, used, serial: b.serial });
            return;
        };
        if self.cfg.tile_combine {
            let tv = self.cfg.tile_vox;
            for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
                let Some(nh) = self.tiles.get(&(b.key + d)).and_then(|n| n.col) else { continue };
                let shift = d * tv;
                let nb = self.w.colliders.get_mut(nh).expect("tile collider");
                let (Some(me), Some(other)) = (col.shape_mut().as_voxels_mut(), nb.shape_mut().as_voxels_mut()) else { continue };
                me.combine_voxel_states(other, rp::IVector::new(shift.x, shift.y, shift.z));
            }
        }
        let h = self.w.insert_collider(col, None);
        if let Some(m) = b.solid {
            self.solid.insert(h, m);
        }
        self.tiles.insert(b.key, Tile { col: Some(h), used, serial: b.serial });
    }

    /// Takes a tile's collider out (without waking what rests on it) with its solid map.
    fn drop_collider(&mut self, h: rp::ColliderHandle) {
        let w = &mut self.w;
        w.colliders.remove(h, &mut w.islands, &mut w.bodies, &mut w.soft_bodies, false);
        self.solid.remove(&h);
    }

    /// Builds a tile now, on this thread (tests).
    #[cfg(test)]
    pub fn put_tile_now(&mut self, world: &VoxelWorld, k: IVec3) {
        let tv = self.cfg.tile_vox;
        let n = (tv + 2) as usize;
        let mats = world.copy_mats((k * tv - IVec3::ONE).to_array(), [n, n, n]);
        let b = build_tile(k, &mats, &self.cfg, self.vm, self.step);
        self.put_tile(b, 0.0);
    }

    /// Steps once, ignoring the frame clock (tests).
    #[cfg(test)]
    pub fn step_once(&mut self) {
        self.step += 1;
        self.w.step_with_events(
            &Hooks { solid: &self.solid, born: &self.born, kin: &self.kin, step: self.step, tile_m: self.cfg.tile_vox as f32 * self.vm, vm: self.vm },
            &(),
        );
        self.after_step(&|_, _| f32::MIN);
    }
}

/// Whether every cell of tile k is air (the tile cannot hold a surface voxel).
fn tile_is_air(world: &VoxelWorld, k: IVec3, tv: i32) -> bool {
    let c = tv / crate::voxel::B as i32;
    for cz in k.z * c..k.z * c + c {
        for cy in k.y * c..k.y * c + c {
            for cx in k.x * c..k.x * c + c {
                if !world.cell(world.cell_index(cx as usize, cy as usize, cz as usize)).is_empty() {
                    return false;
                }
            }
        }
    }
    true
}

/// On a worker: the surface voxels of the tile's 32^3 core (solid with a face on air or water, read in the 34^3 copy),
/// as a fixed `Voxels` collider placed at the tile's corner. None when the core holds no surface.
pub fn build_tile(key: IVec3, mats: &[u8], cfg: &PhysCfg, vm: f32, step: u64) -> Built {
    let t0 = Instant::now();
    let tv = cfg.tile_vox;
    let n = (tv + 2) as usize;
    let at = |x: usize, y: usize, z: usize| mats[x + n * (y + n * z)];
    let mut coords = Vec::new();
    for z in 1..n - 1 {
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                if !solid(at(x, y, z)) {
                    continue;
                }
                let face = !solid(at(x - 1, y, z))
                    || !solid(at(x + 1, y, z))
                    || !solid(at(x, y - 1, z))
                    || !solid(at(x, y + 1, z))
                    || !solid(at(x, y, z - 1))
                    || !solid(at(x, y, z + 1));
                if face {
                    coords.push(rp::IVector::new(x as i32 - 1, y as i32 - 1, z as i32 - 1));
                }
            }
        }
    }
    let surface = coords.len();
    if cfg.tile_boxes && !coords.is_empty() {
        let o = (key * tv).as_vec3() * vm;
        let map = Arc::new(SolidMap::new(mats, n, o - Vec3::splat(vm)));
        let boxes = greedy_boxes(mats, n);
        let shapes: Vec<(rp::Pose, rp::SharedShape)> = boxes
            .iter()
            .map(|&(lo, hi)| {
                let h = (hi - lo).as_vec3() * vm * 0.5;
                let c = (lo.as_vec3() * vm) + h;
                (rp::Pose::from_translation(rv(c)), rp::SharedShape::cuboid(h.x, h.y, h.z))
            })
            .collect();
        let col = rp::ColliderBuilder::compound(shapes)
            .translation(rv(o))
            .friction(cfg.friction)
            .restitution(cfg.restitution)
            .user_data(TILE | step as u128)
            .active_hooks(rp::ActiveHooks::MODIFY_SOLVER_CONTACTS)
            .build();
        return Built { key, col: Some(col), surface: boxes.len(), solid: Some(map), ms: t0.elapsed().as_secs_f64() * 1000.0, serial: 0 };
    }
    let col = (!coords.is_empty()).then(|| {
        let o = (key * tv).as_vec3() * vm;
        rp::ColliderBuilder::voxels(rp::Vector::splat(vm), &coords)
            .translation(rv(o))
            .friction(cfg.friction)
            .restitution(cfg.restitution)
            .user_data(TILE | step as u128)
            .build()
    });
    Built { key, col, surface, solid: None, ms: t0.elapsed().as_secs_f64() * 1000.0, serial: 0 }
}

/// Greedy boxes over the solid voxels of the copy's core (x runs, grown along z, then along y), in core voxel
/// coordinates [lo, hi).
fn greedy_boxes(mats: &[u8], n: usize) -> Vec<(IVec3, IVec3)> {
    let m = n - 2;
    let at = |x: usize, y: usize, z: usize| solid(mats[(x + 1) + n * ((y + 1) + n * (z + 1))]);
    let mut used = vec![false; m * m * m];
    let idx = |x: usize, y: usize, z: usize| x + m * (y + m * z);
    let mut out = Vec::new();
    for y in 0..m {
        for z in 0..m {
            for x in 0..m {
                if used[idx(x, y, z)] || !at(x, y, z) {
                    continue;
                }
                let free = |x: usize, y: usize, z: usize, used: &Vec<bool>| at(x, y, z) && !used[idx(x, y, z)];
                let mut x1 = x + 1;
                while x1 < m && free(x1, y, z, &used) {
                    x1 += 1;
                }
                let mut z1 = z + 1;
                while z1 < m && (x..x1).all(|xx| free(xx, y, z1, &used)) {
                    z1 += 1;
                }
                let mut y1 = y + 1;
                while y1 < m && (z..z1).all(|zz| (x..x1).all(|xx| free(xx, y1, zz, &used))) {
                    y1 += 1;
                }
                for yy in y..y1 {
                    for zz in z..z1 {
                        for xx in x..x1 {
                            used[idx(xx, yy, zz)] = true;
                        }
                    }
                }
                out.push((IVec3::new(x as i32, y as i32, z as i32), IVec3::new(x1 as i32, y1 as i32, z1 as i32)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> PhysCfg {
        PhysCfg {
            enabled: true,
            gravity: 12.0,
            hz: 60.0,
            max_steps: 2,
            tile_vox: 32,
            tile_max_live: 128,
            tile_per_frame: 4,
            tile_idle_s: 2.0,
            tile_lead_s: 0.25,
            tile_margin_m: 1.0,
            tile_combine: true,
            tile_boxes: false,
            sleep_lin: 0.4,
            sleep_ang: 0.5,
            sleep_s: 0.5,
            kg_per_weight: 37.5,
            friction: 0.7,
            restitution: 0.0,
            soft_ccd_m: 0.5,
            draw_voxels: false,
            jump_vy: 1.5,
        }
    }

    /// A 64 x 64 x 64 world with a flat floor of rock 8 voxels (2 m) thick.
    fn floor() -> VoxelWorld {
        let mut w = VoxelWorld::new([64, 64, 64], 4096, 64);
        w.fill_box([0, 0, 0], [64, 8, 64], 4);
        w.commit();
        w
    }

    #[test]
    fn a_piece_from_the_world_landing_fast_is_an_impact_where_it_touches() {
        let w = floor();
        let mut p = Phys::new(cfg(), 0.25);
        p.impact_v = 3.0;
        p.put_tile_now(&w, IVec3::ZERO);
        // A 1 m block 2.5 m over the floor (top at 2 m): it lands at sqrt(2 x 12 x 2.5) = 7.7 m/s; the contact point's
        // jump adds what the bounce and the spin take (restitution).
        let i = p.spawn_box(Vec3::new(4.0, 5.0, 4.0), Quat::IDENTITY, Vec3::splat(0.5), 17, 1.0, Vec3::ZERO, false);
        p.pieces[i].world = true;
        let mut hits = Vec::new();
        for _ in 0..120 {
            p.step_once();
            hits.append(&mut p.impacts);
        }
        assert_eq!(hits.len(), 1, "one impact: {hits:?}");
        let h = hits[0];
        assert!(h.on_tile);
        assert!(h.v > 7.0 && h.v < 10.0, "the jump is about the landing speed: {}", h.v);
        assert!((h.at.y - 2.0).abs() < 0.1 && (h.at.x - 4.0).abs() <= 0.55 && (h.at.z - 4.0).abs() <= 0.55, "at the floor under it: {}", h.at);
        // A rain block (not from the world) never has one.
        let j = p.spawn_box(Vec3::new(6.0, 5.0, 6.0), Quat::IDENTITY, Vec3::splat(0.5), 17, 1.0, Vec3::ZERO, false);
        for _ in 0..120 {
            p.step_once();
        }
        assert!(p.impacts.iter().all(|k| k.h != p.pieces[j].h));
    }

    #[test]
    fn a_set_down_piece_waits_for_a_tile_built_after_it() {
        let w = floor();
        let mut p = Phys::new(cfg(), 0.25);
        p.put_tile_now(&w, IVec3::ZERO);
        let mark = p.copy_mark();
        // The live tile was built from a copy before the mark: it does not hold what was written after.
        assert!(!p.held(Vec3::splat(1.0), Vec3::splat(2.0), mark));
        // Where no tile is live, nothing waits.
        assert!(p.held(Vec3::splat(20.0), Vec3::splat(21.0), mark));
        // A tile from a later copy holds it.
        p.copies += 1;
        let mut b = build_tile(IVec3::ZERO, &w.copy_mats([-1, -1, -1], [34, 34, 34]), &p.cfg.clone(), 0.25, p.step);
        b.serial = p.copies;
        p.put_tile(b, 0.0);
        assert!(p.held(Vec3::splat(1.0), Vec3::splat(2.0), mark));
    }

    #[test]
    fn a_block_lands_on_a_tile_and_sleeps() {
        let w = floor();
        let mut p = Phys::new(cfg(), 0.25);
        p.put_tile_now(&w, IVec3::ZERO);
        p.spawn_box(Vec3::new(4.0, 6.0, 4.0), Quat::IDENTITY, Vec3::splat(0.5), 17, 1.0, Vec3::ZERO, false);
        for _ in 0..240 {
            p.step_once();
        }
        let (pos, _) = p.pose(0);
        assert!((pos.y - 2.5).abs() < 0.05, "the block rests on the floor's top (2 m) at 2.5 m, it is at {}", pos.y);
        assert!(p.w.bodies[p.pieces[0].h].is_sleeping(), "the block sleeps");
    }

    /// A block sliding at 6 m/s across the seam of two tiles (x = 8 m): returns where it ends and how fast it ever rose.
    fn slide(combine: bool) -> (f32, f32) {
        let w = floor();
        let mut c = cfg();
        c.tile_combine = combine;
        c.friction = 0.05;
        let mut p = Phys::new(c, 0.25);
        p.put_tile_now(&w, IVec3::ZERO);
        p.put_tile_now(&w, IVec3::new(1, 0, 0));
        p.spawn_box(Vec3::new(5.0, 2.26, 4.0), Quat::IDENTITY, Vec3::new(0.5, 0.25, 0.5), 17, 1.0, Vec3::new(6.0, 0.0, 0.0), false);
        let mut vy_max: f32 = 0.0;
        for _ in 0..90 {
            p.step_once();
            vy_max = vy_max.max(p.w.bodies[p.pieces[0].h].linvel().y);
        }
        (p.pose(0).0.x, vy_max)
    }

    #[test]
    fn sliding_over_a_seam_does_not_jump() {
        let (x, vy) = slide(true);
        let (x_apart, vy_apart) = slide(false);
        eprintln!("merged: ends at x {x:.2} m, rose at most {vy:.3} m/s; not merged: x {x_apart:.2} m, {vy_apart:.3} m/s");
        assert!(x > 12.0 && vy < 0.05, "merged tiles: the block slides on (x {x}) and never rises ({vy} m/s)");
        // Why the merge is on: without it the block catches the inner edge at the seam and is thrown up.
        assert!(x_apart < 8.0 && vy_apart > 1.0, "not merged: it catches the seam (x {x_apart}, {vy_apart} m/s)");
    }

    #[test]
    fn box_tiles_hold_a_block_and_let_it_slide_over_their_seams() {
        // A floor with a 1-voxel pit, so the greedy boxes split along lines across the slide, then the tile seam.
        let mut w = floor();
        w.set(20, 7, 5, 0, 0);
        w.set(5, 7, 40, 0, 0);
        w.commit();
        let mut c = cfg();
        c.tile_boxes = true;
        c.friction = 0.05;
        let mut p = Phys::new(c, 0.25);
        p.put_tile_now(&w, IVec3::ZERO);
        p.put_tile_now(&w, IVec3::new(1, 0, 0));
        p.spawn_box(Vec3::new(2.0, 2.26, 4.0), Quat::IDENTITY, Vec3::new(0.5, 0.25, 0.5), 17, 1.0, Vec3::new(6.0, 0.0, 0.0), false);
        let mut vy_max: f32 = 0.0;
        for _ in 0..120 {
            p.step_once();
            vy_max = vy_max.max(p.w.bodies[p.pieces[0].h].linvel().y);
        }
        let (pos, _) = p.pose(0);
        assert!(pos.x > 10.0 && vy_max < 0.05, "it slides on past the seams (x {}) and never rises ({vy_max} m/s)", pos.x);
        assert!((pos.y - 2.25).abs() < 0.03, "it rests on the floor (y {})", pos.y);
    }

    #[test]
    fn a_piece_born_from_the_world_ignores_the_older_tile() {
        let w = floor();
        let mut p = Phys::new(cfg(), 0.25);
        p.put_tile_now(&w, IVec3::ZERO);
        p.step_once();
        // A piece born inside the floor (its voxels are still in the old tile): it is not shot out of it.
        p.spawn_box(Vec3::new(4.0, 1.5, 4.0), Quat::IDENTITY, Vec3::splat(0.5), 17, 1.0, Vec3::ZERO, true);
        for _ in 0..3 {
            p.step_once();
        }
        let b = &p.w.bodies[p.pieces[0].h];
        assert!(b.linvel().y < 0.0 && b.translation().y < 1.5, "it falls freely through the old tile, vy {}", b.linvel().y);
        // A tile built after its birth holds it.
        let mut p2 = Phys::new(cfg(), 0.25);
        p2.spawn_box(Vec3::new(4.0, 2.6, 4.0), Quat::IDENTITY, Vec3::splat(0.5), 17, 1.0, Vec3::ZERO, true);
        p2.step_once();
        p2.put_tile_now(&w, IVec3::ZERO);
        for _ in 0..120 {
            p2.step_once();
        }
        let (pos, _) = p2.pose(0);
        assert!((pos.y - 2.5).abs() < 0.05, "the new tile holds it at 2.5 m, it is at {}", pos.y);
    }

    /// S4.5: the first hand-over rule holds only where the piece was born: an old tile below, away from the birth
    /// box, holds a piece of two boxes, which keeps the mass it was given.
    #[test]
    fn an_older_tile_away_from_the_birth_still_holds_the_piece() {
        let w = floor();
        let mut p = Phys::new(cfg(), 0.25);
        p.put_tile_now(&w, IVec3::new(1, 0, 0));
        for _ in 0..5 {
            p.step_once();
        }
        // An L of two boxes, 1 x 0.5 x 0.5 m and 0.5 x 0.5 x 0.5 m on top of one end, born at 9 m (the tile is 0-8 m).
        let boxes = [(Vec3::new(0.0, -0.25, 0.0), Vec3::new(0.5, 0.25, 0.25)), (Vec3::new(-0.25, 0.25, 0.0), Vec3::splat(0.25))];
        let pos = Vec3::new(12.0, 9.0, 4.0);
        let half = Vec3::new(0.5, 0.5, 0.25);
        p.spawn_piece(pos, Quat::IDENTITY, &boxes, half, 300.0, 17, Vec3::ZERO, Some((pos - half, pos + half)));
        assert!((p.w.bodies[p.pieces[0].h].mass() - 300.0).abs() < 0.5, "mass {}", p.w.bodies[p.pieces[0].h].mass());
        for _ in 0..240 {
            p.step_once();
        }
        let (at, _) = p.pose(0);
        // The lower box's bottom is 0.5 m under the origin: resting on the floor's top at 2 m puts it at 2.5 m.
        assert!((at.y - 2.5).abs() < 0.05, "held by the old tile at 2.5 m, it is at {}", at.y);
    }

    #[test]
    fn a_tile_holds_only_the_surface() {
        // Tile (1, 0, 1) of a floor 96 voxels wide: its sides go on into the next tiles, so only the top layer and the
        // bottom one (on the world's edge, air below) are surface; the six layers between are not.
        let mut w = VoxelWorld::new([96, 64, 96], 4096, 64);
        w.fill_box([0, 0, 0], [96, 8, 96], 4);
        w.commit();
        let mats = w.copy_mats([31, -1, 31], [34, 34, 34]);
        let b = build_tile(IVec3::new(1, 0, 1), &mats, &cfg(), 0.25, 0);
        assert_eq!(b.surface, 32 * 32 * 2, "top and bottom layers of the 8-voxel floor");
    }
}
