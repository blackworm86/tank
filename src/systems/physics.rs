//! The physics of the collapses (P3; the voxel spike's S4.3-S4.8, S4-SOLVER.md sections 7, 8 and 10): Rapier
//! (rapier3d 0.36.1 through bevy_rapier3d =0.37.0, ADR-0001) stepped by the game itself at the fixed rate, with soft
//! CCD on every piece.
//!
//! **Tiles.** The world is never one collider. It becomes physics only where an awake piece passes: cubic tiles of
//! `tile_vox` voxels (8 m), each a compound of greedy boxes over its solid voxels with a ghost-contact filter (or a
//! parry `Voxels` shape of its surface voxels). A tile is copied on the main thread (with a one-voxel border, so the
//! surface is right at the cube's faces) and shaped on a worker thread; at most `tile_per_frame` start a step,
//! `tile_max_live` live, and one with no awake piece near for `tile_idle_s` is dropped. A change to the world inside a
//! live tile queues it again; until the new one is in, the old one stays.
//!
//! **The two hand-over rules.** A piece born from the world ignores contacts with a tile built before it was born that
//! overlaps the box it was born in (that tile still holds the piece's own voxels; the new one comes in a few steps). A
//! piece set down stays fixed until the tiles over it are built from copies taken after it was written.
//!
//! **Pieces.** A piece born from the world is one compound collider of its recipe's boxes, with the mass of its voxels;
//! its body's origin is the centre of its volume. After each step the deepest contact of every piece from the world is
//! checked: a jump of its velocity of `impact_v` or more is an impact, for the destruction systems to break and dig.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
    time::Instant,
};

use bevy::{
    math::{IVec3, Quat, Vec3},
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use bevy_rapier3d::rapier::prelude as rp;
use serde::Deserialize;

use crate::world::{
    brickmap::{B, Edit, VoxelWorld},
    collapse::Exec,
};

/// `[physics]` of config/game.toml (S4-SOLVER.md section 15).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PhysCfg {
    /// m/s² (`collapse_g`).
    pub gravity: f32,
    /// Most physics steps a fixed step (a slow frame slows the pieces down instead of piling up steps).
    pub max_steps: u32,
    /// Tile side in voxels, tiles alive at most, tiles started a step, seconds a tile lives with no awake piece near.
    pub tile_vox: i32,
    /// See `tile_vox`.
    pub tile_max_live: usize,
    /// See `tile_vox`.
    pub tile_per_frame: usize,
    /// See `tile_vox`.
    pub tile_idle_s: f32,
    /// A piece wants the tiles under its box grown by `tile_lead_s` of its speed plus `tile_margin_m`.
    pub tile_lead_s: f32,
    /// See `tile_lead_s`.
    pub tile_margin_m: f32,
    /// Merge the voxel states across the faces of neighbouring `Voxels` tiles.
    pub tile_combine: bool,
    /// A tile is a compound of greedy boxes with the ghost-contact filter instead of a `Voxels` shape (5× cheaper).
    pub tile_boxes: bool,
    /// Sleep under `sleep_lin` m/s and `sleep_ang` rad/s for `sleep_s`.
    pub sleep_lin: f32,
    /// See `sleep_lin`.
    pub sleep_ang: f32,
    /// See `sleep_lin`.
    pub sleep_s: f32,
    /// Mass of one voxel of weight 1 (a 25 cm concrete voxel), kg.
    pub kg_per_weight: f32,
    /// Rapier friction and restitution of pieces and tiles.
    pub friction: f32,
    /// See `friction`.
    pub restitution: f32,
    /// Soft CCD distance, m.
    pub soft_ccd_m: f32,
    /// A piece faster than this, m/s, is out of control and taken out (the spike's S4.7 safety net).
    pub wild_v: f32,
    /// A piece wants at most this speed's worth of tiles ahead, m/s.
    pub lead_v_max: f32,
}

/// A tile's collider has this bit in its user data; the low 64 bits are the step it was built on.
const TILE: u128 = 1 << 127;
/// A piece born from the world has this bit; the low 64 bits are its birth step.
const FROM_WORLD: u128 = 1 << 126;
const STEP_MASK: u128 = u64::MAX as u128;

fn rv(v: Vec3) -> rp::Vector {
    rp::Vector::new(v.x, v.y, v.z)
}

fn bv(v: rp::Vector) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// Which voxels of a box tile's copy (from one voxel before the tile's corner) are solid: the ghost-contact filter
/// reads it.
struct SolidMap {
    origin: Vec3,
    n: usize,
    bits: Vec<u64>,
}

impl SolidMap {
    fn new(mats: &[u8], n: usize, origin: Vec3, solid: &[bool; 256]) -> Self {
        let mut bits = vec![0u64; mats.len().div_ceil(64)];
        for (i, &m) in mats.iter().enumerate() {
            if solid[m as usize] {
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

/// Where and when a piece was born from the world (its box in metres, grown by a voxel; the step).
#[derive(Clone, Copy, Debug)]
struct Birth {
    step: u64,
    lo: Vec3,
    hi: Vec3,
}

/// The contact filter of the first hand-over rule and of the families of a break, and the ghost-contact filter of the
/// box tiles: a contact whose normal leaves a box through a face with a solid voxel behind it (an inner face between
/// two boxes of the greedy split, or a tile's face against the next tile) is dropped.
struct Hooks<'a> {
    solid: &'a HashMap<rp::ColliderHandle, Arc<SolidMap>>,
    born: &'a HashMap<rp::ColliderHandle, Birth>,
    kin: &'a HashMap<rp::ColliderHandle, (u32, u64)>,
    step: u64,
    tile_m: f32,
    vm: f32,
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
        // The centre of the box touched: the sample point moves 2 cm towards it, off the edges a point sits on.
        let sub = if tile1 { r.manifold.subshape1 } else { r.manifold.subshape2 } as usize;
        let centre = boxes.and_then(|b| b.get(sub)).map(|(pose, _)| origin + bv(pose.translation));
        // Every axis the normal leans along (a face, an edge, a corner) must lead to air half a voxel off the point:
        // a real face or a convex edge of the world does, a face or edge between two boxes does not.
        let mut axes = [Vec3::ZERO; 3];
        let mut na = 0;
        for a in [Vec3::X * out.x, Vec3::Y * out.y, Vec3::Z * out.z] {
            if a.length() > 0.3 {
                axes[na] = a.signum() * Vec3::new(f32::from(a.x != 0.0), f32::from(a.y != 0.0), f32::from(a.z != 0.0));
                na += 1;
            }
        }
        let ghost = |p: Vec3| {
            let p = centre.map(|c| p + (c - p).normalize_or_zero() * 0.02).unwrap_or(p);
            axes[..na].iter().any(|a| map.solid_at(p + *a * (vm * 0.5), vm))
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
        if overlaps && (tile & STEP_MASK) < u128::from(birth.step) { None } else { Some(rp::SolverFlags::COMPUTE_RIGID_IMPULSES) }
    }
}

struct Tile {
    col: Option<rp::ColliderHandle>,
    /// Seconds an awake piece last wanted it.
    used: f32,
    /// The serial of the copy it was built from (the second hand-over rule).
    serial: u64,
}

/// What a worker returns for a tile.
struct Built {
    key: IVec3,
    col: Option<rp::Collider>,
    solid: Option<Arc<SolidMap>>,
    serial: u64,
}

/// A piece hit something (S4-SOLVER.md section 8): the jump of its velocity at the deepest contact point in one step,
/// m/s; that point, metres; whether it hit the world (a tile) or another piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    /// The piece's id.
    pub id: u64,
    /// The jump, m/s.
    pub v: f32,
    /// Where, metres.
    pub at: Vec3,
    /// On the world rather than on another piece.
    pub on_tile: bool,
}

/// A rigid piece.
pub struct Piece {
    /// Its id, for the systems and the presentation (never reused).
    pub id: u64,
    h: rp::RigidBodyHandle,
    /// Half its volume's size, metres.
    pub half: Vec3,
    /// Its most common material.
    pub mat: u8,
    /// Its volume ((material, damage) a voxel, size = half × 2 / voxel_m): it breaks and is set down from it.
    pub vol: Option<Vec<u8>>,
    /// Born from the world (or broken from such a piece): it breaks, digs and is set down.
    pub world: bool,
    /// The step it was born on.
    born_step: u64,
    /// Seconds awake.
    pub awake_s: f32,
    /// Its velocity, spin and centre of mass after the last step.
    prev: (Vec3, Vec3, Vec3),
    /// The side of the blocks it was broken with (0: not from a break).
    pub broken: i32,
    /// Set down: fixed while its voxels go back into the world.
    pub fixed: bool,
    last_hit: u64,
}

/// One fixed step of the physics, for the measurement.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepRec {
    /// Rapier steps taken and their ms.
    pub steps: u32,
    /// See `steps`.
    pub step_ms: f64,
    /// Awake pieces and live tiles after them.
    pub awake: usize,
    /// See `awake`.
    pub live_tiles: usize,
    /// Tile copies started.
    pub tiles_started: usize,
}

/// The physics world of the collapses.
pub struct Phys {
    /// Its rules.
    pub cfg: PhysCfg,
    w: rp::PhysicsWorld,
    vm: f32,
    hz: f32,
    acc: f32,
    /// Steps taken since the start.
    pub step: u64,
    exec: Exec,
    solid_ids: Arc<[bool; 256]>,
    tiles: HashMap<IVec3, Tile>,
    queue: VecDeque<IVec3>,
    queued: HashSet<IVec3>,
    jobs: Vec<Task<Built>>,
    done: Vec<Built>,
    solid: HashMap<rp::ColliderHandle, Arc<SolidMap>>,
    /// The pieces.
    pub pieces: Vec<Piece>,
    /// Ids of pieces the physics took out itself (fell through the world, out of control), for the caller.
    pub gone: Vec<u64>,
    /// Pieces taken out for falling under the ground.
    pub fell_through: usize,
    /// Pieces taken out for going wild.
    pub wild: usize,
    born: HashMap<rp::ColliderHandle, Birth>,
    want_boxes: Vec<(Vec3, Vec3)>,
    redo: HashSet<IVec3>,
    /// The impacts of the step, for the caller.
    pub impacts: Vec<Impact>,
    /// The least jump of velocity that is an impact, m/s.
    pub impact_v: f32,
    /// The steps a piece waits after its birth or its last impact before another.
    pub impact_cooldown: u64,
    kin: HashMap<rp::ColliderHandle, (u32, u64)>,
    copies: u64,
    next_id: u64,
    /// The falling blocks' storeys as kinematic boxes, by the storey's view id ([`Phys::block_bodies`]).
    blocks: HashMap<u64, rp::RigidBodyHandle>,
}

impl Phys {
    /// A physics world at `hz` steps a second over a world of `vm`-metre voxels whose solid materials are `solid`.
    pub fn new(cfg: PhysCfg, vm: f32, hz: f32, solid: [bool; 256], exec: Exec) -> Self {
        let mut w = rp::PhysicsWorld::new();
        w.gravity = rp::Vector::new(0.0, -cfg.gravity, 0.0);
        w.integration_parameters.dt = 1.0 / hz;
        Self {
            cfg,
            w,
            vm,
            hz,
            acc: 0.0,
            step: 0,
            exec,
            solid_ids: Arc::new(solid),
            tiles: HashMap::new(),
            queue: VecDeque::new(),
            queued: HashSet::new(),
            jobs: Vec::new(),
            done: Vec::new(),
            solid: HashMap::new(),
            pieces: Vec::new(),
            gone: Vec::new(),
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
            next_id: 1,
            blocks: HashMap::new(),
        }
    }

    /// The falling blocks' storeys as kinematic boxes (design/collapse-progressive.md section 4.1): each `(id, centre,
    /// turn, half sides)` set where the block puts it this step, its box as short as its storey is crushed, so it
    /// pushes the pieces and the chips it meets. The world's tiles are fixed, and a kinematic body passes them. A
    /// storey no longer listed (the block ended, the storey gone) is taken out.
    pub fn block_bodies(&mut self, parts: &[(u64, Vec3, Quat, Vec3)]) {
        let keep: HashSet<u64> = parts.iter().map(|p| p.0).collect();
        let old: Vec<u64> = self.blocks.keys().copied().filter(|k| !keep.contains(k)).collect();
        for k in old {
            if let Some(h) = self.blocks.remove(&k) {
                let w = &mut self.w;
                w.bodies.remove(h, &mut w.islands, &mut w.colliders, &mut w.impulse_joints, &mut w.multibody_joints, &mut w.soft_bodies, true);
            }
        }
        for &(id, pos, rot, half) in parts {
            let pose = rp::Pose::from_parts(rv(pos), rp::Rotation::from_xyzw(rot.x, rot.y, rot.z, rot.w));
            let shape = rp::SharedShape::cuboid(half.x.max(0.01), half.y.max(0.01), half.z.max(0.01));
            if let Some(&h) = self.blocks.get(&id) {
                self.w.bodies[h].set_next_kinematic_position(pose);
                let cols: Vec<rp::ColliderHandle> = self.w.bodies[h].colliders().to_vec();
                for ch in cols {
                    self.w.colliders[ch].set_shape(shape.clone());
                }
            } else {
                let h = self.w.insert_body(rp::RigidBodyBuilder::kinematic_position_based().pose(pose).build());
                let col = rp::ColliderBuilder::new(shape).friction(self.cfg.friction).restitution(self.cfg.restitution);
                self.w.insert_collider(col, Some(h));
                self.blocks.insert(id, h);
            }
        }
    }

    /// The kinematic boxes of the falling blocks' storeys now in the physics ([`Phys::block_bodies`]).
    pub fn block_body_count(&self) -> usize {
        self.blocks.len()
    }

    /// A box piece of `half` metres a side, of `weight` per voxel, at `pos`; `from_world` sets the first hand-over
    /// rule over the box itself. Returns its index.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_box(&mut self, pos: Vec3, rot: Quat, half: Vec3, mat: u8, weight: f32, vel: Vec3, from_world: bool) -> usize {
        let kg = weight.max(0.05) * self.cfg.kg_per_weight * (half * 2.0 / self.vm).element_product();
        let r = Vec3::splat(half.length());
        let birth = from_world.then_some((pos - r, pos + r));
        self.spawn_piece(pos, rot, &[(Vec3::ZERO, half)], half, kg, mat, vel, birth)
    }

    /// A piece of boxes (centre in the piece's frame and half sides, metres) whose volume is `half` a side, of `kg`,
    /// at `pos` (the centre of its volume). `birth` (metres) sets the first hand-over rule for the tiles that overlap
    /// that box. Returns its index.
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
            col = col.user_data(FROM_WORLD | u128::from(self.step)).active_hooks(rp::ActiveHooks::FILTER_CONTACT_PAIRS);
        }
        let ch = self.w.insert_collider(col, Some(h));
        if let Some((lo, hi)) = birth {
            let g = Vec3::splat(self.vm);
            self.born.insert(ch, Birth { step: self.step, lo: lo - g, hi: hi + g });
        }
        let com = bv(self.w.bodies[h].center_of_mass());
        let id = self.next_id;
        self.next_id += 1;
        self.pieces.push(Piece {
            id,
            h,
            half,
            mat,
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

    /// Piece i joins a family (the blocks of one break and what is left): its members ignore each other for `steps`
    /// steps, so boxes that overlap a little at birth do not throw them apart.
    pub fn set_kin(&mut self, i: usize, family: u32, steps: u64) {
        let until = self.step + steps;
        let cols: Vec<rp::ColliderHandle> = self.w.bodies[self.pieces[i].h].colliders().to_vec();
        for ch in cols {
            self.kin.insert(ch, (family, until));
            let c = &mut self.w.colliders[ch];
            c.set_active_hooks(c.active_hooks() | rp::ActiveHooks::FILTER_CONTACT_PAIRS);
        }
    }

    /// Sets piece i down: its body becomes fixed (it still holds what lies on it) while its voxels go back into the
    /// world.
    pub fn set_fixed(&mut self, i: usize) {
        let p = &mut self.pieces[i];
        p.fixed = true;
        self.w.bodies[p.h].set_body_type(rp::RigidBodyType::Fixed, true);
    }

    /// Piece i's velocity, spin and centre of mass (world).
    pub fn motion(&self, i: usize) -> (Vec3, Vec3, Vec3) {
        let b = &self.w.bodies[self.pieces[i].h];
        (bv(b.linvel()), bv(b.angvel()), bv(b.center_of_mass()))
    }

    /// Sets piece i spinning.
    pub fn set_angvel(&mut self, i: usize, w: Vec3) {
        let h = self.pieces[i].h;
        self.w.bodies[h].set_angvel(rv(w), true);
    }

    /// Whether piece i sleeps.
    pub fn sleeping(&self, i: usize) -> bool {
        self.w.bodies[self.pieces[i].h].is_sleeping()
    }

    /// The index of the piece with this id.
    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.pieces.iter().position(|p| p.id == id)
    }

    /// The serial of the last tile copy started; a tile from a later copy holds what was written before.
    pub fn copy_mark(&self) -> u64 {
        self.copies
    }

    /// The second hand-over rule: whether every live tile over the box (metres, grown by a voxel) was built from a
    /// copy after `mark` and none is waiting to be built again (a tile not live holds nothing, and nothing awake wants
    /// it).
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
                    if self.tiles.get(&k).is_some_and(|t| t.col.is_some() && t.serial <= mark) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Whether every tile over the box (metres, grown by the margin) is live (with a collider or all air).
    pub fn tiles_ready(&self, lo: Vec3, hi: Vec3) -> bool {
        let m = Vec3::splat(self.cfg.tile_margin_m);
        let (a, b) = (self.tile_of(((lo - m) / self.vm).floor().as_ivec3()), self.tile_of(((hi + m) / self.vm).floor().as_ivec3()));
        (a.z..=b.z).all(|kz| (a.y.max(0)..=b.y).all(|ky| (a.x..=b.x).all(|kx| self.tiles.contains_key(&IVec3::new(kx, ky, kz)))))
    }

    /// Asks for the tiles over a box (metres) at once this step (a birth waiting for its floor).
    pub fn want_box(&mut self, lo: Vec3, hi: Vec3) {
        self.want_boxes.push((lo, hi));
    }

    /// Queues again every live tile whose copy (one voxel of border) overlaps the world box [lo, hi) in voxels: the
    /// births, the dust and the set-downs are written with tracking off, so their edits are not in the log.
    pub fn note_box(&mut self, lo: IVec3, hi: IVec3) {
        let (a, b) = (self.tile_of(lo - IVec3::ONE), self.tile_of(hi));
        let keys: Vec<IVec3> = self.tiles.keys().chain(self.queued.iter()).copied().filter(|k| k.cmpge(a).all() && k.cmple(b).all()).collect();
        for k in in_order(keys) {
            self.requeue(k);
        }
    }

    /// Queues again every live tile over the columns the logged edits changed.
    pub fn note_edits(&mut self, edits: &[Edit], nx: usize) {
        if edits.is_empty() {
            return;
        }
        let t = self.cfg.tile_vox;
        let cols: HashSet<(i32, i32)> = edits.iter().map(|e| ((e.column() % nx) as i32 / t, (e.column() / nx) as i32 / t)).collect();
        let keys: Vec<IVec3> = self.tiles.keys().chain(self.queued.iter()).copied().filter(|k| cols.contains(&(k.x, k.z))).collect();
        for k in in_order(keys) {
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

    /// Piece i's pose: the centre of its volume and its rotation.
    pub fn pose(&self, i: usize) -> (Vec3, Quat) {
        let b = &self.w.bodies[self.pieces[i].h];
        let r = b.rotation();
        (bv(b.translation()), Quat::from_xyzw(r.x, r.y, r.z, r.w))
    }

    /// Pieces awake.
    pub fn awake(&self) -> usize {
        self.pieces.iter().filter(|p| !p.fixed && !self.w.bodies[p.h].is_sleeping()).count()
    }

    /// Live tiles with a collider (the ones the cap counts).
    pub fn solid_tiles(&self) -> usize {
        self.tiles.values().filter(|t| t.col.is_some()).count()
    }

    fn requeue(&mut self, k: IVec3) {
        if self.queued.insert(k) {
            self.queue.push_back(k);
        } else if !self.queue.contains(&k) {
            // Its copy is already on a worker, taken before the change: built once more when it comes in.
            self.redo.insert(k);
        }
    }

    fn tile_of(&self, v: IVec3) -> IVec3 {
        v.div_euclid(IVec3::splat(self.cfg.tile_vox))
    }

    /// One fixed step of `dt`: wants the tiles under the awake pieces, starts tile copies, puts in the tiles that are
    /// done, drops idle tiles, then steps Rapier (at most `max_steps`). `t` is the clock in seconds; `ground_m` gives the
    /// natural ground's top at (x, z) metres, for the safety net.
    pub fn update(&mut self, world: &VoxelWorld, dt: f32, t: f32, ground_m: &dyn Fn(f32, f32) -> f32) -> StepRec {
        let mut rec = StepRec::default();
        let (vm, tv) = (self.vm, self.cfg.tile_vox);
        let dims = world.dims().map(|d| d as i32);
        let top = IVec3::new(dims[0], dims[1], dims[2]) / tv - IVec3::ONE;
        // Tiles wanted: those under a piece's box now come first (`urgent`), those its speed will reach after.
        let mut want: Vec<(IVec3, bool)> = Vec::new();
        for p in &self.pieces {
            let b = &self.w.bodies[p.h];
            if b.is_sleeping() || p.fixed {
                continue;
            }
            let (pos, vel) = (bv(b.translation()), bv(b.linvel()).clamp_length_max(self.cfg.lead_v_max));
            let r = p.half.length() + self.cfg.tile_margin_m;
            let lead = vel * self.cfg.tile_lead_s;
            let lo = pos.min(pos + lead) - Vec3::splat(r);
            let hi = pos.max(pos + lead) + Vec3::splat(r);
            let (a, z) = (self.tile_of((lo / vm).floor().as_ivec3()).clamp(IVec3::ZERO, top), self.tile_of((hi / vm).floor().as_ivec3()).clamp(IVec3::ZERO, top));
            let (na, nz) = (self.tile_of(((pos - Vec3::splat(r)) / vm).floor().as_ivec3()), self.tile_of(((pos + Vec3::splat(r)) / vm).floor().as_ivec3()));
            for kz in a.z..=z.z {
                for ky in a.y..=z.y {
                    for kx in a.x..=z.x {
                        let k = IVec3::new(kx, ky, kz);
                        want.push((k, k.cmpge(na).all() && k.cmple(nz).all()));
                    }
                }
            }
        }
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
        // One entry a tile, urgent if any piece needs it now.
        want.sort_unstable_by_key(|(k, u)| (k.x, k.y, k.z, !u));
        want.dedup_by_key(|(k, _)| *k);
        for (k, urgent) in want {
            if k.cmplt(IVec3::ZERO).any() || k.cmpgt(top).any() {
                continue;
            }
            if let Some(tile) = self.tiles.get_mut(&k) {
                tile.used = t;
            } else if self.queued.contains(&k) {
                if urgent && let Some(i) = self.queue.iter().position(|q| *q == k) && i > 0 {
                    self.queue.remove(i);
                    self.queue.push_front(k);
                }
            } else {
                // A tile of air holds nothing: it is live at once, with no collider, and not counted in the cap.
                if tile_is_air(world, k, tv) {
                    self.tiles.insert(k, Tile { col: None, used: t, serial: 0 });
                    continue;
                }
                if self.solid_tiles() + self.queued.len() >= self.cfg.tile_max_live {
                    // Room is made by dropping the tile with a surface that was wanted longest ago (not this step).
                    let lru = self.tiles.iter().filter(|(_, tl)| tl.col.is_some() && tl.used < t).min_by(|a, b| a.1.used.total_cmp(&b.1.used).then(a.0.to_array().cmp(&b.0.to_array()))).map(|(k, _)| *k);
                    let Some(old) = lru else { continue };
                    if let Some(Tile { col: Some(h), .. }) = self.tiles.remove(&old) {
                        self.drop_collider(h);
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
        while rec.tiles_started < self.cfg.tile_per_frame {
            let Some(k) = self.queue.pop_front() else { break };
            let mats = world.copy_mats((k * tv - IVec3::ONE).to_array(), [n, n, n]);
            let (cfg, step, solid) = (self.cfg.clone(), self.step, self.solid_ids.clone());
            self.copies += 1;
            let serial = self.copies;
            match self.exec {
                Exec::Inline => self.done.push(build_tile(k, &mats, &cfg, vm, step, serial, &solid)),
                Exec::Pool => self.jobs.push(AsyncComputeTaskPool::get_or_init(Default::default).spawn(async move { build_tile(k, &mats, &cfg, vm, step, serial, &solid) })),
            }
            rec.tiles_started += 1;
        }
        // Put in the tiles that are done, drop the idle ones (not those queued again).
        let mut finished = std::mem::take(&mut self.done);
        let mut i = 0;
        while i < self.jobs.len() {
            if let Some(b) = check_ready(&mut self.jobs[i]) {
                drop(self.jobs.swap_remove(i));
                finished.push(b);
            } else {
                i += 1;
            }
        }
        for b in finished {
            self.queued.remove(&b.key);
            let again = self.redo.remove(&b.key).then_some(b.key);
            self.put_tile(b, t);
            if let Some(k) = again {
                self.queued.insert(k);
                self.queue.push_front(k);
            }
        }
        let idle: Vec<IVec3> = self.tiles.iter().filter(|(k, tl)| t - tl.used > self.cfg.tile_idle_s && !self.queued.contains(*k)).map(|(k, _)| *k).collect();
        for k in in_order(idle) {
            if let Some(Tile { col: Some(h), .. }) = self.tiles.remove(&k) {
                self.drop_collider(h);
            }
        }
        // Steps.
        let h = 1.0 / self.hz;
        self.acc = (self.acc + dt).min(h * self.cfg.max_steps as f32);
        let t0 = Instant::now();
        while self.acc >= h * 0.999 && rec.steps < self.cfg.max_steps {
            self.acc = (self.acc - h).max(0.0);
            self.step_once(ground_m);
            rec.steps += 1;
        }
        rec.step_ms = t0.elapsed().as_secs_f64() * 1000.0;
        rec.awake = self.awake();
        rec.live_tiles = self.solid_tiles();
        rec
    }

    /// One Rapier step and the checks after it.
    fn step_once(&mut self, ground_m: &dyn Fn(f32, f32) -> f32) {
        self.step += 1;
        let hooks = Hooks { solid: &self.solid, born: &self.born, kin: &self.kin, step: self.step, tile_m: self.cfg.tile_vox as f32 * self.vm, vm: self.vm };
        self.w.step_with_events(&hooks, &());
        self.after_step(ground_m);
    }

    /// The safety net and the impacts, after each step.
    fn after_step(&mut self, ground_m: &dyn Fn(f32, f32) -> f32) {
        let mut out = Vec::new();
        let h = 1.0 / self.hz;
        for (i, p) in self.pieces.iter_mut().enumerate() {
            let b = &self.w.bodies[p.h];
            let (v, w, com) = (bv(b.linvel()), bv(b.angvel()), bv(b.center_of_mass()));
            let prev = std::mem::replace(&mut p.prev, (v, w, com));
            if b.is_sleeping() || p.fixed {
                continue;
            }
            p.awake_s += h;
            let pos = bv(b.translation());
            // A piece with a speed that is not finite or too high, or one fallen under the ground, is taken out.
            if !v.is_finite() || !pos.is_finite() || v.length() > self.cfg.wild_v {
                self.wild += 1;
                out.push(i);
                continue;
            }
            if pos.y < ground_m(pos.x, pos.z) - 1.0 - p.half.length() {
                self.fell_through += 1;
                out.push(i);
                continue;
            }
            if !p.world {
                continue;
            }
            let Some(&ch) = b.colliders().first() else { continue };
            // The deepest contact point (distance, world point, on a tile).
            let mut deep: Option<(f32, Vec3, bool)> = None;
            let pose = *self.w.colliders[ch].position();
            for pair in self.w.narrow_phase.contact_pairs_with(ch) {
                if !pair.has_any_active_contact() {
                    continue;
                }
                let me1 = pair.collider1 == ch;
                let o = if me1 { pair.collider2 } else { pair.collider1 };
                let on_tile = self.w.colliders[o].user_data & TILE != 0;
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
            // An impact: the velocity of the deepest contact point jumps by impact_v or more in one step. One a piece at
            // most every impact_cooldown steps, and none so soon after its birth.
            if let Some((_, at, on_tile)) = deep
                && self.step >= p.last_hit + self.impact_cooldown
                && self.step >= p.born_step + self.impact_cooldown
            {
                let before = prev.0 + prev.1.cross(at - prev.2);
                let after = v + w.cross(at - com);
                let dv = (after - before).length();
                if dv >= self.impact_v {
                    p.last_hit = self.step;
                    self.impacts.push(Impact { id: p.id, v: dv, at, on_tile });
                }
            }
        }
        for &i in out.iter().rev() {
            let p = self.remove_piece(i);
            self.gone.push(p.id);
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
                let Some(nb) = self.w.colliders.get_mut(nh) else { continue };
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
}

/// Whether every cell of tile k is air (the tile cannot hold a surface voxel).
fn tile_is_air(world: &VoxelWorld, k: IVec3, tv: i32) -> bool {
    let c = tv / B as i32;
    let cd = world.cdims().map(|d| d as i32);
    for cz in k.z * c..(k.z * c + c).min(cd[2]) {
        for cy in k.y * c..(k.y * c + c).min(cd[1]) {
            for cx in k.x * c..(k.x * c + c).min(cd[0]) {
                if !world.cell(world.cell_index(cx as usize, cy as usize, cz as usize)).is_empty() {
                    return false;
                }
            }
        }
    }
    true
}

/// On a worker: the tile's collider from its copy (`tile_vox + 2` a side, from a voxel before its corner). Box tiles:
/// the greedy boxes of its solid core with the solid map of the ghost-contact filter. `Voxels` tiles: its surface
/// voxels (solid with a face on air or water). `None` collider when the core holds nothing.
fn build_tile(key: IVec3, mats: &[u8], cfg: &PhysCfg, vm: f32, step: u64, serial: u64, solid: &[bool; 256]) -> Built {
    let tv = cfg.tile_vox;
    let n = (tv + 2) as usize;
    let at = |x: usize, y: usize, z: usize| solid[mats[x + n * (y + n * z)] as usize];
    let o = (key * tv).as_vec3() * vm;
    if cfg.tile_boxes {
        let boxes = greedy_core(mats, n, solid);
        if boxes.is_empty() {
            return Built { key, col: None, solid: None, serial };
        }
        let map = Arc::new(SolidMap::new(mats, n, o - Vec3::splat(vm), solid));
        let shapes: Vec<(rp::Pose, rp::SharedShape)> = boxes
            .iter()
            .map(|&(lo, hi)| {
                let h = (hi - lo).as_vec3() * vm * 0.5;
                (rp::Pose::from_translation(rv(lo.as_vec3() * vm + h)), rp::SharedShape::cuboid(h.x, h.y, h.z))
            })
            .collect();
        let col = rp::ColliderBuilder::compound(shapes)
            .translation(rv(o))
            .friction(cfg.friction)
            .restitution(cfg.restitution)
            .user_data(TILE | u128::from(step))
            .active_hooks(rp::ActiveHooks::MODIFY_SOLVER_CONTACTS)
            .build();
        return Built { key, col: Some(col), solid: Some(map), serial };
    }
    let mut coords = Vec::new();
    for z in 1..n - 1 {
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                if !at(x, y, z) {
                    continue;
                }
                let face = !at(x - 1, y, z) || !at(x + 1, y, z) || !at(x, y - 1, z) || !at(x, y + 1, z) || !at(x, y, z - 1) || !at(x, y, z + 1);
                if face {
                    coords.push(rp::IVector::new(x as i32 - 1, y as i32 - 1, z as i32 - 1));
                }
            }
        }
    }
    let col = (!coords.is_empty()).then(|| {
        rp::ColliderBuilder::voxels(rp::Vector::splat(vm), &coords)
            .translation(rv(o))
            .friction(cfg.friction)
            .restitution(cfg.restitution)
            .user_data(TILE | u128::from(step))
            .build()
    });
    Built { key, col, solid: None, serial }
}

/// Greedy boxes over the solid voxels of a copy's core (x runs, grown along z, then along y), in core voxels [lo, hi).
fn greedy_core(mats: &[u8], n: usize, solid: &[bool; 256]) -> Vec<(IVec3, IVec3)> {
    let m = n - 2;
    let mut g = vec![false; m * m * m];
    for z in 0..m {
        for y in 0..m {
            for x in 0..m {
                g[x + m * (y + m * z)] = solid[mats[(x + 1) + n * ((y + 1) + n * (z + 1))] as usize];
            }
        }
    }
    crate::world::collapse::greedy(&g, IVec3::splat(m as i32))
}

/// Tile keys in a fixed order (x, y, z): the hash maps' order changes from one run to the next, and the order tiles are
/// queued and dropped in decides the colliders' handles and so the contacts' order, hence the fall.
fn in_order(mut keys: Vec<IVec3>) -> Vec<IVec3> {
    keys.sort_unstable_by_key(|k| k.to_array());
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    const HZ: f32 = 60.0;

    /// The shipped `[physics]` values (config/game.toml), with `Voxels` tiles.
    fn cfg() -> PhysCfg {
        PhysCfg {
            gravity: 12.0,
            max_steps: 2,
            tile_vox: 32,
            tile_max_live: 256,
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
            wild_v: 150.0,
            lead_v_max: 30.0,
        }
    }

    fn solid() -> [bool; 256] {
        std::array::from_fn(|m| m != 0)
    }

    /// A 64 x 64 x 64 world with a flat floor of rock 8 voxels (2 m) thick.
    fn floor() -> VoxelWorld {
        let mut w = VoxelWorld::new([64, 64, 64], 4096).unwrap();
        w.fill_box([0, 0, 0], [64, 8, 64], 4).unwrap();
        w.commit(1);
        w
    }

    fn phys(c: PhysCfg) -> Phys {
        Phys::new(c, 0.25, HZ, solid(), Exec::Inline)
    }

    /// Builds tile k now and puts it in.
    fn put(p: &mut Phys, w: &VoxelWorld, k: IVec3) {
        let tv = p.cfg.tile_vox;
        let n = (tv + 2) as usize;
        let mats = w.copy_mats((k * tv - IVec3::ONE).to_array(), [n, n, n]);
        p.copies += 1;
        let b = build_tile(k, &mats, &p.cfg.clone(), 0.25, p.step, p.copies, &solid());
        p.put_tile(b, 0.0);
    }

    fn step(p: &mut Phys) {
        p.step_once(&|_, _| f32::MIN);
    }

    #[test]
    fn a_piece_from_the_world_landing_fast_is_an_impact_where_it_touches() {
        let w = floor();
        let mut p = phys(cfg());
        p.impact_v = 3.0;
        put(&mut p, &w, IVec3::ZERO);
        // A 1 m block 2.5 m over the floor (top at 2 m): it lands at √(2 × 12 × 2.5) = 7.7 m/s.
        let i = p.spawn_box(Vec3::new(4.0, 5.0, 4.0), Quat::IDENTITY, Vec3::splat(0.5), 17, 1.0, Vec3::ZERO, false);
        p.pieces[i].world = true;
        let mut hits = Vec::new();
        for _ in 0..120 {
            step(&mut p);
            hits.append(&mut p.impacts);
        }
        assert_eq!(hits.len(), 1, "one impact: {hits:?}");
        let h = hits[0];
        assert!(h.on_tile);
        assert!(h.v > 7.0 && h.v < 10.0, "the jump is about the landing speed: {}", h.v);
        assert!((h.at.y - 2.0).abs() < 0.1 && (h.at.x - 4.0).abs() <= 0.55, "at the floor under it: {}", h.at);
    }

    #[test]
    fn a_falling_storey_pushes_a_piece_resting_where_it_comes_down_and_goes_when_no_longer_listed() {
        // Arrange: a 1 m block resting on the floor (top 2 m); a storey 4 m wide coming down over it from 6 m
        let w = floor();
        let mut p = phys(cfg());
        put(&mut p, &w, IVec3::ZERO);
        let i = p.spawn_box(Vec3::new(4.0, 2.5, 4.0), Quat::IDENTITY, Vec3::splat(0.5), 17, 1.0, Vec3::ZERO, false);
        for _ in 0..60 {
            step(&mut p);
        }
        let half = Vec3::new(2.0, 1.0, 0.25);
        // Act: the storey's middle sinks 6 m a second past the block, its near side over the block's middle
        let mut y: f32 = 7.0;
        for _ in 0..40 {
            y -= 0.1;
            p.block_bodies(&[(9, Vec3::new(5.5, y.max(3.0), 4.0), Quat::IDENTITY, half)]);
            step(&mut p);
        }
        let (moved, _) = p.pose(i);
        // Assert: the block was pushed off where it lay; with no storey listed, the box goes
        assert!((moved - Vec3::new(4.0, 2.5, 4.0)).length() > 0.3, "the storey pushed the block: {moved}");
        assert_eq!(p.block_body_count(), 1);
        p.block_bodies(&[]);
        assert_eq!(p.block_body_count(), 0, "the storey's box went with it");
    }

    #[test]
    fn a_block_lands_on_a_tile_and_sleeps() {
        let w = floor();
        let mut p = phys(cfg());
        put(&mut p, &w, IVec3::ZERO);
        p.spawn_box(Vec3::new(4.0, 6.0, 4.0), Quat::IDENTITY, Vec3::splat(0.5), 17, 1.0, Vec3::ZERO, false);
        for _ in 0..240 {
            step(&mut p);
        }
        let (pos, _) = p.pose(0);
        assert!((pos.y - 2.5).abs() < 0.05, "the block rests on the floor's top (2 m) at 2.5 m, it is at {}", pos.y);
        assert!(p.sleeping(0), "the block sleeps");
    }

    #[test]
    fn box_tiles_hold_a_block_and_let_it_slide_over_their_seams() {
        // A floor with 1-voxel pits, so the greedy boxes split across the slide, then the tile seam at 8 m.
        let mut w = floor();
        w.set(20, 7, 5, 0, 0).unwrap();
        w.set(5, 7, 40, 0, 0).unwrap();
        w.commit(1);
        let mut c = cfg();
        (c.tile_boxes, c.friction) = (true, 0.05);
        let mut p = phys(c);
        put(&mut p, &w, IVec3::ZERO);
        put(&mut p, &w, IVec3::new(1, 0, 0));
        p.spawn_box(Vec3::new(2.0, 2.26, 4.0), Quat::IDENTITY, Vec3::new(0.5, 0.25, 0.5), 17, 1.0, Vec3::new(6.0, 0.0, 0.0), false);
        let mut vy_max: f32 = 0.0;
        for _ in 0..120 {
            step(&mut p);
            vy_max = vy_max.max(p.motion(0).0.y);
        }
        let (pos, _) = p.pose(0);
        assert!(pos.x > 10.0 && vy_max < 0.05, "it slides on past the seams (x {}) and never rises ({vy_max} m/s)", pos.x);
        assert!((pos.y - 2.25).abs() < 0.03, "it rests on the floor (y {})", pos.y);
    }

    #[test]
    fn a_piece_born_from_the_world_ignores_the_older_tile_only() {
        let w = floor();
        let mut p = phys(cfg());
        put(&mut p, &w, IVec3::ZERO);
        step(&mut p);
        // A piece born inside the floor (its voxels are still in the old tile): it is not shot out of it.
        p.spawn_box(Vec3::new(4.0, 1.5, 4.0), Quat::IDENTITY, Vec3::splat(0.5), 17, 1.0, Vec3::ZERO, true);
        for _ in 0..3 {
            step(&mut p);
        }
        let (pos, _) = p.pose(0);
        assert!(p.motion(0).0.y < 0.0 && pos.y < 1.5, "it falls freely through the old tile");
        // A tile built after its birth holds it.
        let mut p2 = phys(cfg());
        p2.spawn_box(Vec3::new(4.0, 2.6, 4.0), Quat::IDENTITY, Vec3::splat(0.5), 17, 1.0, Vec3::ZERO, true);
        step(&mut p2);
        put(&mut p2, &w, IVec3::ZERO);
        for _ in 0..120 {
            step(&mut p2);
        }
        let (pos, _) = p2.pose(0);
        assert!((pos.y - 2.5).abs() < 0.05, "the new tile holds it at 2.5 m, it is at {}", pos.y);
    }

    #[test]
    fn a_set_down_piece_waits_for_a_tile_built_after_it() {
        let w = floor();
        let mut p = phys(cfg());
        put(&mut p, &w, IVec3::ZERO);
        let mark = p.copy_mark();
        assert!(!p.held(Vec3::splat(1.0), Vec3::splat(2.0), mark), "the live tile was copied before the mark");
        assert!(p.held(Vec3::splat(20.0), Vec3::splat(21.0), mark), "where no tile is live, nothing waits");
        put(&mut p, &w, IVec3::ZERO);
        assert!(p.held(Vec3::splat(1.0), Vec3::splat(2.0), mark), "a tile from a later copy holds it");
    }

    #[test]
    fn the_update_builds_the_tiles_an_awake_piece_needs() {
        let w = floor();
        let mut p = phys(cfg());
        p.spawn_box(Vec3::new(4.0, 4.0, 4.0), Quat::IDENTITY, Vec3::splat(0.5), 17, 1.0, Vec3::ZERO, false);
        for k in 0..180 {
            p.update(&w, 1.0 / HZ, k as f32 / HZ, &|_, _| 0.0);
        }
        let (pos, _) = p.pose(0);
        assert!((pos.y - 2.5).abs() < 0.05, "the update brought in the floor's tile: at {}", pos.y);
    }
}
