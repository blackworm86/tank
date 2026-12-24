//! A dead man's weapon leaves his hand and lies on the ground (the director, 2026-12-23: «quando un soldato muore,
//! lascia cadere l'arma. L'arma rimbalza leggermente e poi si ferma sul terreno, senza penetrarlo»).
//!
//! The weapon is a box in its own frame ([`Shape`]: the model's `ARMA` node, measured once). It falls with gravity
//! and part of the hand's speed, turns little, lands, makes one light bounce, slides a hand's breadth and lies on a
//! side, its whole box always over the ground: every edge of it is cut in short pieces, and each piece stays over the
//! highest ground under it ([`Floor::max_on`]), so no muzzle, stock or side ever enters it, on a slope, a step, a
//! crater's rim or a roof alike. At rest it lies as low as the ground lets it ([`rest_rot`]): on a step, tilted on two
//! points. Presentation only: the simulation never reads it.

use bevy::prelude::*;

/// The drop's numbers (data/base/rules/effects.toml `drop_*`).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct DropCfg {
    /// Seconds after he fell that his hand lets go (the death clip's grip loosening).
    pub after_s: f32,
    /// Gravity, metres a second squared.
    pub gravity_mps2: f32,
    /// The share of the hand's speed the weapon keeps as it leaves it.
    pub hand_k: f32,
    /// The share of its landing speed a landing throws back up.
    pub bounce_k: f32,
    /// The highest it bounces, metres.
    pub bounce_max_m: f32,
    /// A landing slower than this, metres a second, does not bounce.
    pub bounce_min_mps: f32,
    /// The share of its speed along the ground it keeps on landing.
    pub slide_k: f32,
    /// How fast the ground stops it sliding, metres a second squared.
    pub stop_mps2: f32,
    /// How fast it turns toward lying flat, in the air and on the ground (a share a second, as 1 - e^-k dt).
    pub turn_air: f32,
    /// See `turn_air`.
    pub turn_ground: f32,
    /// At the latest it rests this long after it left the hand, seconds.
    pub settle_s: f32,
    /// A blast's death throws it this fast away from the man and up, metres a second.
    pub blast_mps: f32,
    /// See `blast_mps`.
    pub blast_up_mps: f32,
    /// Its middle lands this far from the line the body falls along, to the side of the hand that held it (so the body
    /// lying down does not cover it), metres ([`side_push`]); it goes sideways at most `side_max_mps` to get there.
    pub side_m: f32,
    /// See `side_m`, metres a second.
    pub side_max_mps: f32,
    /// A man who surrenders lets go of his weapon this long after his hands went up (the clip's fade into his hands
    /// up, `soldier_model.fade_s`), seconds.
    pub yield_after_s: f32,
    /// What it would have to climb past this in one step, metres, is a wall: it stops going that way and goes down
    /// along it (it never climbs a wall or a house onto its roof).
    pub climb_m: f32,
    /// The length of the pieces its edges are cut in against the ground, metres.
    pub step_m: f32,
    /// Water deeper than this swallows it, metres; it goes under in `sink_s` seconds.
    pub sink_depth_m: f32,
    /// See `sink_depth_m`.
    pub sink_s: f32,
}

impl Default for DropCfg {
    fn default() -> Self {
        Self {
            after_s: 0.45,
            gravity_mps2: 9.8,
            hand_k: 0.6,
            bounce_k: 0.22,
            bounce_max_m: 0.04,
            bounce_min_mps: 0.6,
            slide_k: 0.3,
            stop_mps2: 6.0,
            turn_air: 2.5,
            turn_ground: 14.0,
            settle_s: 1.4,
            blast_mps: 2.8,
            blast_up_mps: 2.2,
            side_m: 0.6,
            side_max_mps: 2.0,
            climb_m: 0.15,
            yield_after_s: 0.3,
            step_m: 0.01,
            sink_depth_m: 0.5,
            sink_s: 1.0,
        }
    }
}

/// The ground the weapon lies on.
pub trait Floor {
    /// The highest ground under the straight piece from `a` to `b` (metres, x and z), the piece's lowest point at
    /// `near_y` (the ground taken is the highest at or under it: a floor under a roof, not the roof).
    fn max_on(&self, a: Vec2, b: Vec2, near_y: f32) -> f32;
}

/// A weapon's box in its own frame, metres: its centre and half sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub centre: Vec3,
    pub half: Vec3,
}

impl Shape {
    /// Its long axis (barrel to stock) and its thin one (the side it lies on), as indices of x, y, z.
    pub fn axes(&self) -> (usize, usize) {
        let h = self.half.to_array();
        let long = (0..3).max_by(|a, b| h[*a].total_cmp(&h[*b])).unwrap_or(0);
        let thin = (0..3).filter(|i| *i != long).min_by(|a, b| h[*a].total_cmp(&h[*b])).unwrap_or(1);
        (long, thin)
    }

    /// The box's 8 corners, in its frame.
    pub fn corners(&self) -> [Vec3; 8] {
        let (c, h) = (self.centre, self.half);
        std::array::from_fn(|i| c + Vec3::new(if i & 1 == 0 { -h.x } else { h.x }, if i & 2 == 0 { -h.y } else { h.y }, if i & 4 == 0 { -h.z } else { h.z }))
    }
}

/// The 12 edges of a box, as pairs of [`Shape::corners`].
pub const EDGES: [(usize, usize); 12] = [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];

/// How far the weapon at `pos`, turned `rot`, must rise so every piece of its box's edges is over the ground under
/// it (negative: how far it floats over the ground).
pub fn lift(shape: &Shape, pos: Vec3, rot: Quat, floor: &impl Floor, step_m: f32) -> f32 {
    fit(shape, pos, rot, floor, step_m, f32::INFINITY).0
}

/// [`lift`] for a weapon that left the hand stuck in a wall (the clip's hand through it): the pieces of its edges deep
/// in the wall, more than `cap` under the floor over them, left out; 0 when every piece is.
pub fn lift_below(shape: &Shape, pos: Vec3, rot: Quat, floor: &impl Floor, step_m: f32, cap: f32) -> f32 {
    let l = fit(shape, pos, rot, floor, step_m, cap).0;
    if l.is_finite() { l } else { 0.0 }
}

/// [`lift`], and the mean gap left under the pieces of its edges once risen that much (a pose that leaves less
/// space under it lies on more of the ground).
fn fit(shape: &Shape, pos: Vec3, rot: Quat, floor: &impl Floor, step_m: f32, cap: f32) -> (f32, f32) {
    let c = shape.corners().map(|p| pos + rot * p);
    let (mut need, mut sum, mut n_all) = (f32::NEG_INFINITY, 0.0, 0);
    for (a, b) in EDGES {
        let (pa, pb) = (c[a], c[b]);
        let n = ((pa.distance(pb) / step_m.max(0.002)).ceil() as usize).max(1);
        let mut p0 = pa;
        for k in 1..=n {
            let p1 = pa.lerp(pb, k as f32 / n as f32);
            let low = p0.y.min(p1.y);
            let d = floor.max_on(p0.xz(), p1.xz(), low) - low;
            if d > cap {
                p0 = p1;
                continue;
            }
            need = need.max(d);
            sum += d;
            n_all += 1;
            p0 = p1;
        }
    }
    (need, need - sum / n_all.max(1) as f32)
}

/// How much a metre of mean gap under a resting pose counts against it, beside the height of its middle: only a
/// tie-break, so a weapon balanced on a step's edge tips onto the ground below instead of hanging level.
const GAP_K: f32 = 0.02;

/// The weapon's frame turned so it lies flat on its thin side with its long axis along `yaw` (radians round the
/// vertical, 0 along +z), pitched `pitch` along it and rolled `roll` round it; `up` picks which flat side faces up.
fn lying(shape: &Shape, yaw: f32, pitch: f32, roll: f32, up: bool) -> Quat {
    let (long, thin) = shape.axes();
    let (l, t) = (Vec3::AXES[long], Vec3::AXES[thin] * if up { 1.0 } else { -1.0 });
    // the frame's long axis to +z and its thin axis to +y: the rows of the turn are where each world axis comes from
    let base = Quat::from_mat3(&Mat3::from_cols(t.cross(l), t, l).transpose());
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch) * Quat::from_rotation_z(roll) * base
}

/// The yaw of the weapon's long axis turned `rot` and whether its thin axis faces up, to lay it down from there.
fn heading(shape: &Shape, rot: Quat) -> (f32, bool) {
    let (long, thin) = shape.axes();
    let l = rot * Vec3::AXES[long];
    let t = rot * Vec3::AXES[thin];
    let flat = if l.xz().length() > 0.2 { l.xz() } else { (rot * Vec3::AXES[3 - long - thin]).xz() };
    (flat.x.atan2(flat.y), t.y >= 0.0)
}

/// How the weapon whose box's middle is at `mid` lies at rest there, from `rot`: flat on the side that faces up, its
/// long axis where it points, pitched and rolled to lie as low as the ground lets it (on a step it tilts onto the edge
/// and the ground below), turned round its middle. The turn and where its frame then is, resting on the ground.
pub fn rest_rot(shape: &Shape, mid: Vec3, rot: Quat, floor: &impl Floor, step_m: f32) -> (Quat, Vec3) {
    let (yaw, up) = heading(shape, rot);
    // the poses compared with pieces four times as long, the one taken laid with the fine ones
    let coarse = step_m.max(0.01) * 4.0;
    let pose = |pitch: f32, roll: f32, step: f32| {
        let q = lying(shape, yaw, pitch, roll, up);
        let pos = mid - q * shape.centre;
        let (l, gap) = fit(shape, pos, q, floor, step, f32::INFINITY);
        (mid.y + l + gap * GAP_K, q, pos + Vec3::Y * l)
    };
    let at = |pitch: f32, roll: f32| pose(pitch, roll, coarse);
    let best = |cands: &mut dyn Iterator<Item = (f32, f32)>| {
        cands.map(|(p, r)| (at(p, r).0, p, r)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or((0.0, 0.0), |(_, p, r)| (p, r))
    };
    let deg = |d: f32| d.to_radians();
    let (p, _) = best(&mut (-20..=20).map(|i| (deg(i as f32 * 2.0), 0.0)));
    let (_, r) = best(&mut (-20..=20).map(|i| (p, deg(i as f32 * 2.0))));
    let (p, _) = best(&mut (-8..=8).map(|i| (p + deg(i as f32 * 0.25), r)));
    let (_, r) = best(&mut (-8..=8).map(|i| (p, r + deg(i as f32 * 0.25))));
    let (_, q, pos) = pose(p, r, step_m);
    (q, pos)
}

/// The push sideways a dropped weapon gets so the body lying down does not cover it (the coordinator, 2026-12-24: the
/// weapon stopped under the right boot): across the line the body falls along, from his feet `feet` (metres, at his
/// feet's height) toward `chest` (x z metres: a point the body lies toward; his heading `heading` when it is at his
/// feet), toward the side
/// his hand `hand` is on; as fast as takes the weapon's middle `mid`, going at `vel` already, to `side_m` from that
/// line by the time it falls to his feet's height, `side_max_mps` at most, none if it gets there by itself. Level: the
/// fall stays gravity's.
pub fn side_push(feet: Vec3, chest: Vec2, hand: Vec2, heading: f32, mid: Vec3, vel: Vec3, c: &DropCfg) -> Vec3 {
    let along = fall_line(feet.xz(), chest, heading);
    let side = Vec2::new(along.y, -along.x);
    let side = if side.dot(hand - feet.xz()) < 0.0 { -side } else { side };
    let off = side.dot(mid.xz() - feet.xz());
    let h = (mid.y - feet.y).max(0.05);
    let g = c.gravity_mps2.max(0.1);
    let t = (vel.y + (vel.y * vel.y + 2.0 * g * h).sqrt()) / g;
    let v = ((c.side_m - off) / t.max(0.05) - side.dot(vel.xz())).clamp(0.0, c.side_max_mps);
    Vec3::new(side.x * v, 0.0, side.y * v)
}

/// The speed a weapon leaving a hand moving at `hand_v` keeps: a share `hand_k` of it from a dying man's hand, none
/// from a hull's (`crushed`), none from the open hands of one who surrenders (`yields`): it drops from them, not thrown
/// on with their swing (thrown on, it went ahead of him, where his body lies if he is shot after: the sandbox's
/// armi-resa, 2026-12-24).
pub fn carried(hand_v: Vec3, crushed: bool, yields: bool, c: &DropCfg) -> Vec3 {
    if crushed || yields { Vec3::ZERO } else { hand_v * c.hand_k }
}

/// The way a dying man falls (x z, unit): from his feet `feet` toward `chest`, a point he lies toward, or his heading
/// `heading` when that point is at his feet.
pub fn fall_line(feet: Vec2, chest: Vec2, heading: f32) -> Vec2 {
    /// A point nearer his feet than this, metres, says nothing of where he falls: his heading does.
    const LEAN_M: f32 = 0.1;
    let lean = chest - feet;
    if lean.length() > LEAN_M { lean.normalize() } else { Vec2::new(heading.sin(), heading.cos()) }
}

/// A weapon falling or lying: where its frame is and how it is turned, its speed, and how far along.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    /// Seconds since it left the hand.
    pub t: f32,
    /// Its bounces so far (one at most).
    pub bounces: u32,
    /// It has touched the ground.
    pub landed: bool,
    /// It lies still.
    pub rest: bool,
    /// How it will lie, once it landed.
    target: Option<Quat>,
    /// Clear of any wall (false: it left the hand stuck in one, and goes on out of it without climbing it).
    pub free: bool,
}

impl Drop {
    /// A weapon leaving the hand at `pos`, turned `rot`, at `vel`.
    pub fn new(pos: Vec3, rot: Quat, vel: Vec3) -> Self {
        Self { pos, rot, vel, t: 0.0, bounces: 0, landed: false, rest: false, target: None, free: true }
    }

    /// This drop, the weapon stuck in a wall as it leaves the hand: what of it is deep in the wall is left out of its
    /// ground (it never climbs onto the wall) till it is clear of it.
    pub fn stuck(mut self) -> Self {
        self.free = false;
        self
    }

    /// How far it must rise over the ground: [`lift`]; stuck in a wall, [`lift_below`].
    fn rise(&self, cfg: &DropCfg, shape: &Shape, floor: &impl Floor, pos: Vec3, rot: Quat) -> f32 {
        if self.free { lift(shape, pos, rot, floor, cfg.step_m) } else { lift_below(shape, pos, rot, floor, cfg.step_m, cfg.climb_m) }
    }

    /// One step of `dt` seconds (pure: the same start gives the same fall).
    pub fn step(&mut self, cfg: &DropCfg, shape: &Shape, floor: &impl Floor, dt: f32) {
        if self.rest {
            // the ground under it fell away (a blast, a collapse): it falls again, without bouncing; risen: it rises
            let l = self.rise(cfg, shape, floor, self.pos, self.rot);
            if l > 0.0 {
                self.pos.y += l;
            } else if l < -cfg.step_m * 0.25 {
                (self.rest, self.landed, self.target) = (false, false, None);
                (self.vel, self.bounces, self.t) = (Vec3::ZERO, 1, 0.0);
            }
            return;
        }
        self.t += dt;
        self.vel.y -= cfg.gravity_mps2 * dt;
        // stuck in a wall it slides on out of it; clear, the ground holds it back
        if self.landed && self.free {
            let h = self.vel.xz();
            let s = h.length();
            let k = if s > 1e-6 { (s - cfg.stop_mps2 * dt).max(0.0) / s } else { 0.0 };
            (self.vel.x, self.vel.z) = (h.x * k, h.y * k);
        }
        let before = self.pos;
        self.pos += self.vel * dt;
        // a wall: a way it would have to climb more than `climb_m` to go on stops it (it goes down along the wall)
        let blocked = |p: Vec3, r: Quat| lift(shape, p, r, floor, cfg.step_m) > cfg.climb_m;
        if !self.free && !blocked(self.pos, self.rot) {
            self.free = true;
            if self.landed {
                self.target = Some(rest_rot(shape, self.pos + self.rot * shape.centre, self.rot, floor, cfg.step_m).0);
            }
        }
        if self.free && blocked(self.pos, self.rot) {
            let back = Vec3::new(before.x, self.pos.y, before.z);
            if !blocked(back, self.rot) {
                (self.pos, self.vel.x, self.vel.z) = (back, 0.0, 0.0);
            }
        }
        // it turns toward lying flat as it falls, toward how it will lie once down
        let (want, rate) = match self.target {
            Some(q) => (q, cfg.turn_ground),
            None => {
                let (yaw, up) = heading(shape, self.rot);
                (lying(shape, yaw, 0.0, 0.0, up), cfg.turn_air)
            }
        };
        // turned round its middle, as a body turns, not round the grip (that would swing an end into the ground)
        let mid = self.pos + self.rot * shape.centre;
        let turned = self.rot.slerp(want, 1.0 - (-rate * dt).exp()).normalize();
        // not an end swung into a wall
        if !self.free || !blocked(mid - turned * shape.centre, turned) || blocked(self.pos, self.rot) {
            self.rot = turned;
            self.pos = mid - self.rot * shape.centre;
        }
        let l = self.rise(cfg, shape, floor, self.pos, self.rot);
        if l > 0.0 {
            self.pos.y += l;
            if self.vel.y < 0.0 {
                if !self.landed {
                    self.landed = true;
                    self.target = self.free.then(|| rest_rot(shape, self.pos + self.rot * shape.centre, self.rot, floor, cfg.step_m).0);
                    if self.free {
                        (self.vel.x, self.vel.z) = (self.vel.x * cfg.slide_k, self.vel.z * cfg.slide_k);
                    }
                }
                let v = -self.vel.y;
                self.vel.y = if self.bounces == 0 && v > cfg.bounce_min_mps {
                    self.bounces += 1;
                    (v * cfg.bounce_k).min((2.0 * cfg.gravity_mps2 * cfg.bounce_max_m).sqrt())
                } else {
                    0.0
                };
            }
        }
        let still = self.landed && self.vel.length() < 0.05 && self.target.is_some_and(|q| self.rot.angle_between(q) < 0.03);
        // (stuck in a wall it goes on out of it, a while longer at most)
        if still || self.t >= cfg.settle_s && (self.free || self.t >= 2.0 * cfg.settle_s) {
            self.settle(cfg, shape, floor);
        }
    }

    /// It lies still, as low as the ground lets it; against a wall, where every way of lying would take it up the wall
    /// (more than `climb_m`), as it came to rest, on what is under it.
    fn settle(&mut self, cfg: &DropCfg, shape: &Shape, floor: &impl Floor) {
        let mid = self.pos + self.rot * shape.centre;
        let (q, pos) = rest_rot(shape, mid, self.rot, floor, cfg.step_m);
        if !self.free || (pos + q * shape.centre).y - mid.y > cfg.climb_m {
            self.pos.y += self.rise(cfg, shape, floor, self.pos, self.rot);
        } else {
            (self.rot, self.pos) = (q, pos);
        }
        (self.vel, self.rest) = (Vec3::ZERO, true);
    }
}

/// What a man's hands do with his weapon this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands {
    /// They hold it (a weapon of his lying about goes: back to fighting, his hands have it again).
    Hold,
    /// They let it go now: it drops.
    LetGo,
    /// It lies where it fell already: never a second one.
    Dropped,
}

/// What the hands of a man do with his weapon (the director, 2026-12-23 and 2026-12-24: a man who dies drops it,
/// «Sì, la lascia cadere» one who surrenders): `alive`, `yielded` (his hands up), `ward` (a prisoner held from the
/// stage's start, who never had it), how he fell `fell`, seconds dead `dead_s`, seconds since his hands went up
/// `yielded_s`, whether his weapon lies about already `dropped`. A dead man lets go `after_s` after he fell, at once
/// when a blast or a hull took him; one who surrenders, `yield_after_s` after his hands went up.
#[allow(clippy::too_many_arguments)]
pub fn hands(alive: bool, yielded: bool, ward: bool, fell: Fell, dead_s: f32, yielded_s: Option<f32>, dropped: bool, c: &DropCfg) -> Hands {
    let yields = alive && yielded && !ward;
    if alive && !yields {
        return Hands::Hold;
    }
    if dropped {
        return Hands::Dropped;
    }
    let due = if yields { yielded_s.is_some_and(|s| s >= c.yield_after_s) } else { matches!(fell, Fell::Blast(_) | Fell::Crushed) || dead_s >= c.after_s };
    if due { Hands::LetGo } else { Hands::Hold }
}

// ---- In the game: the weapon of a dead man's model leaves his hand, falls and lies ----

use std::collections::{HashMap, HashSet};

use bevy::mesh::{VertexAttributeValues, skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}};

use super::squad_view::SoldierModel;
use crate::config::GameConfig;
use crate::systems::infantry::{Fell, Infantry};
use crate::world::VoxelMap;

/// The ground of the map as a weapon lies on it: the highest floor at or under a piece (the voxels' tops, a roof or
/// a heap of rubble, not a roof over a floor), lowered where it is drawn as a ramp (super::ramps::RampField::sit_m).
pub struct MapFloor<'a> {
    pub map: &'a VoxelMap,
    pub ramps: Option<&'a super::ramps::RampField>,
}

impl MapFloor<'_> {
    /// The floor of column (`ix`, `iz`) at or under `y`, metres: the top of its highest solid voxel there, none under
    /// the water; the column's ground at most 3 m under `y`.
    fn floor(&self, ix: i32, iz: i32, y: f32) -> f32 {
        let vm = self.map.voxel_m;
        let w = &self.map.world;
        let water = self.map.ids.water;
        let start = ((y / vm).floor() as i32 + 1).max(0);
        for iy in (0..=start).rev().take(12) {
            let m = w.get(ix, iy, iz).0;
            if m != 0 && m != water {
                return (iy + 1) as f32 * vm;
            }
        }
        let [nx, _, nz] = w.dims();
        let (cx, cz) = (ix.clamp(0, nx as i32 - 1) as usize, iz.clamp(0, nz as i32 - 1) as usize);
        f32::from(self.map.column(cx, cz).0) * vm
    }
}

impl Floor for MapFloor<'_> {
    fn max_on(&self, a: Vec2, b: Vec2, near_y: f32) -> f32 {
        let vm = self.map.voxel_m;
        let cell = |p: Vec2| ((p.x / vm).floor() as i32, (p.y / vm).floor() as i32);
        let (ca, cb) = (cell(a), cell(b));
        let mut cells = [ca, cb, (ca.0, cb.1), (cb.0, ca.1)];
        if ca == cb {
            cells = [ca; 4];
        }
        let mut top = f32::NEG_INFINITY;
        for (ix, iz) in cells {
            top = top.max(self.floor(ix, iz, near_y));
        }
        // a ramp lowers the drawn ground under the column's top: the least lowering of the piece's ends (the higher)
        let drop = self.ramps.map_or(0.0, |r| r.drop_m(a).min(r.drop_m(b)));
        let ground = |c: (i32, i32)| {
            let [nx, _, nz] = self.map.world.dims();
            f32::from(self.map.column(c.0.clamp(0, nx as i32 - 1) as usize, c.1.clamp(0, nz as i32 - 1) as usize).0) * vm
        };
        if drop > 0.0 && (top - ground(ca)).abs() < 1e-3 && (top - ground(cb)).abs() < 1e-3 { top - drop } else { top }
    }
}

/// A weapon's mesh laid in its bone's frame, no longer skinned, and its box there.
struct Baked {
    mesh: Handle<Mesh>,
    /// The bone it follows: an index in its skin's joints.
    joint: usize,
    min: Vec3,
    max: Vec3,
}

/// The weapons' meshes baked once each (by the skinned mesh's id); `None` for one that cannot be baked.
#[derive(Resource, Default)]
pub struct DropMeshes {
    baked: HashMap<AssetId<Mesh>, Option<Baked>>,
}

/// The men whose weapon has left the hand (their model's entity) and the weapon now; and, while the hand still holds
/// it, where the hand was last frame (for its speed).
#[derive(Resource, Default)]
pub struct Dropped {
    weapons: HashMap<Entity, Entity>,
    hand: HashMap<Entity, (Vec3, f32)>,
    /// When each man who surrendered put his hands up, game seconds.
    up: HashMap<Entity, f32>,
    /// The models seen dead with no weapon of their own (`ARMA`), by path: theirs stays in the body's hand.
    pub without: HashSet<String>,
}

/// A dead man's weapon out of his hand.
#[derive(Component)]
pub struct DroppedWeapon {
    /// The man's place in the squads.
    key: (usize, usize),
    drop: Drop,
    shape: Shape,
    /// Seconds since the water took it (none yet: on dry ground or shallow water).
    sunk: Option<f32>,
    /// Seconds to its next look at the ground under it, at rest.
    look: f32,
    /// Where the man stood and the way he fell ([`fall_line`]), for the QA log of how far aside it lay.
    line: (Vec2, Vec2),
    /// Dropped by a man who surrendered: seconds since, its own clock (he may walk off, be taken off the map, die), on
    /// which it lies and goes as a dead man's body would ([`super::squad_view::corpse_sink`]). None: it goes with its
    /// dead man's body.
    age: Option<f32>,
}

/// Bakes the skinned mesh `src` into its main bone's frame (the bone with the most weight), unskinned.
fn bake(src: &Mesh, binds: &[Mat4]) -> Option<(Mesh, usize, Vec3, Vec3)> {
    let Some(VertexAttributeValues::Float32x3(pos)) = src.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    let idx: Vec<[u16; 4]> = match src.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)? {
        VertexAttributeValues::Uint16x4(v) => v.clone(),
        VertexAttributeValues::Uint8x4(v) => v.iter().map(|a| a.map(u16::from)).collect(),
        _ => return None,
    };
    let Some(VertexAttributeValues::Float32x4(wt)) = src.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT) else { return None };
    let mut sum = vec![0.0_f32; binds.len()];
    for (i, w) in idx.iter().zip(wt) {
        for k in 0..4 {
            if let Some(s) = sum.get_mut(usize::from(i[k])) {
                *s += w[k];
            }
        }
    }
    let joint = (0..sum.len()).max_by(|a, b| sum[*a].total_cmp(&sum[*b]))?;
    let m = binds.get(joint)?;
    let n = Mat3::from_mat4(*m).inverse().transpose();
    let ps: Vec<[f32; 3]> = pos.iter().map(|p| m.transform_point3(Vec3::from(*p)).to_array()).collect();
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for p in &ps {
        (lo, hi) = (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p)));
    }
    let mut out = src.clone();
    out.remove_attribute(Mesh::ATTRIBUTE_JOINT_INDEX);
    out.remove_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT);
    out.remove_attribute(Mesh::ATTRIBUTE_TANGENT);
    out.insert_attribute(Mesh::ATTRIBUTE_POSITION, ps);
    if let Some(VertexAttributeValues::Float32x3(ns)) = src.attribute(Mesh::ATTRIBUTE_NORMAL) {
        let ns: Vec<[f32; 3]> = ns.iter().map(|v| (n * Vec3::from(*v)).normalize_or_zero().to_array()).collect();
        out.insert_attribute(Mesh::ATTRIBUTE_NORMAL, ns);
    }
    Some((out, joint, lo, hi))
}

/// After the transforms, before what is seen is worked out: a dead man's hand lets go of his weapon
/// (`DropCfg::after_s` after he fell; at once if a blast or a hull took him), his model's `ARMA` nodes hidden and
/// a free weapon in its place, turned as it was, with part of the hand's speed and a push to his hand's side, off the
/// line he falls along ([`side_push`]; a blast's push instead).
#[allow(clippy::too_many_arguments)]
pub fn release_weapons(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    inf: Option<Res<Infantry>>,
    time: Res<Time>,
    mut dropped: ResMut<Dropped>,
    mut baked: ResMut<DropMeshes>,
    mut meshes: ResMut<Assets<Mesh>>,
    binds: Res<Assets<SkinnedMeshInverseBindposes>>,
    map: Option<Res<VoxelMap>>,
    ramps: Option<Res<super::ramps::RampField>>,
    men: Query<(Entity, &SoldierModel, &super::soldier_model::SoldierRig, &super::soldier_model::SoldierFitted)>,
    kids: Query<&Children>,
    prims: Query<(&Mesh3d, &SkinnedMesh, &MeshMaterial3d<StandardMaterial>)>,
    globals: Query<&GlobalTransform>,
    mut vis: Query<&mut Visibility>,
    lying: Query<&DroppedWeapon>,
) {
    let Some(inf) = inf else { return };
    let c = &cfg.fx.drop;
    let now = time.elapsed_secs();
    let present: HashSet<Entity> = men.iter().map(|(e, ..)| e).collect();
    let man_of = |e: Entity| men.get(e).ok().and_then(|(_, k, ..)| inf.squads.get(k.0).map(|q| (q, k.1))).and_then(|(q, i)| q.soldiers.get(i).map(|m| (m, q.ward)));
    // a man back on his feet and armed (the sandbox brings men back; a surrender gone back on): his weapon lying about
    // goes, his hands have it again; a man gone: his body's weapon goes with him, one he let go surrendering stays
    let Dropped { weapons, hand, up, .. } = &mut *dropped;
    weapons.retain(|man, w| {
        let back = man_of(*man).is_some_and(|(m, ward)| m.alive() && !(m.yielded && !ward));
        let own = lying.get(*w).is_ok_and(|d| d.age.is_some());
        if back || (!present.contains(man) && !own) {
            if let Ok(mut ec) = commands.get_entity(*w) {
                ec.despawn();
            }
        }
        !back && present.contains(man)
    });
    hand.retain(|man, _| present.contains(man));
    up.retain(|man, _| present.contains(man));
    for (e, key, rig, fitted) in &men {
        let Some(q) = inf.squads.get(key.0) else { continue };
        let Some(m) = q.soldiers.get(key.1) else { continue };
        let yields = m.alive() && m.yielded && !q.ward;
        if yields {
            dropped.up.entry(e).or_insert(now);
        } else {
            dropped.up.remove(&e);
        }
        let held = hands(m.alive(), m.yielded, q.ward, m.fell, m.dead_s, dropped.up.get(&e).map(|t| now - t), dropped.weapons.contains_key(&e), c);
        if m.alive() && !yields {
            dropped.hand.remove(&e);
            continue;
        }
        if held == Hands::Dropped {
            // out of his hand: his body's weapon stays hidden (animate_soldiers shows it with his body each frame)
            for a in rig.arms.iter().flatten() {
                if let Ok(mut v) = vis.get_mut(*a) {
                    *v = Visibility::Hidden;
                }
            }
            continue;
        }
        if !yields && super::squad_view::corpse_sink(&cfg.infantry, m.dead_s).is_none() {
            continue;
        }
        let Some(arm) = rig.arms[0] else {
            dropped.without.insert(fitted.path.clone());
            continue;
        };
        // the weapon's pieces (a primitive each), baked once per mesh
        let mut parts = Vec::new();
        for d in std::iter::once(arm).chain(kids.iter_descendants(arm)) {
            let Ok((mesh, skin, mat)) = prims.get(d) else { continue };
            let id = mesh.0.id();
            if !baked.baked.contains_key(&id) {
                let b = meshes.get(id).zip(binds.get(&skin.inverse_bindposes)).and_then(|(src, ib)| bake(src, ib));
                let b = b.map(|(out, joint, min, max)| Baked { mesh: meshes.add(out), joint, min, max });
                baked.baked.insert(id, b);
            }
            if let Some(Some(b)) = baked.baked.get(&id) {
                parts.push((b.mesh.clone(), mat.0.clone(), skin.joints.get(b.joint).copied(), b.min, b.max));
            }
        }
        let Some(bone) = parts.first().and_then(|p| p.2) else { continue };
        let Ok(g) = globals.get(bone) else { continue };
        let (scale, rot, at) = g.to_scale_rotation_translation();
        // the hand's speed from last frame's place
        let hand_v = dropped.hand.get(&e).map_or(Vec3::ZERO, |(p, t)| (at - *p) / (now - *t).max(1e-3));
        dropped.hand.insert(e, (at, now));
        let crushed = !yields && m.fell == Fell::Crushed;
        let blast = !yields && matches!(m.fell, Fell::Blast(_));
        if held != Hands::LetGo {
            // his hands up and still on it (animate_soldiers hides it the moment he surrenders): up with them
            if yields {
                for (i, a) in rig.arms.iter().enumerate() {
                    let Some(a) = *a else { continue };
                    if let Ok(mut v) = vis.get_mut(a) {
                        *v = if i == rig.lod { Visibility::Inherited } else { Visibility::Hidden };
                    }
                }
            }
            continue;
        }
        let k = scale.max_element();
        let (lo, hi) = parts.iter().fold((Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)), |(l, h), p| (l.min(p.3), h.max(p.4)));
        let shape = Shape { centre: (lo + hi) * 0.5 * k, half: ((hi - lo) * 0.5 * k).max(Vec3::splat(0.005)) };
        let back = -Vec3::new(m.heading.sin(), 0.0, m.heading.cos());
        // off the body that will lie there: across the line he falls along, to his hand's side. The death clips
        // (death_1, death_2, the same in every model) lay him down ahead of where his figure faces, some 1.8 m from
        // his feet; his chest at the moment says nothing yet of where he will lie.
        let facing = rig.fig.and_then(|f| globals.get(f).ok()).map_or(Vec2::ZERO, |g| (g.rotation() * Vec3::Z).xz());
        let chest = m.pos + facing;
        if std::env::var_os("RUSTLINE_DROP_LOG").is_some() {
            let d = crate::systems::tank::ang_diff(m.heading, facing.x.atan2(facing.y)).to_degrees();
            println!("rustline arma: lascia la mano, la figura guarda a {d:+.0}° dalla sua direzione (lunga {:.2})", facing.length());
        }
        let mid = at + rot * shape.centre;
        let feet = Vec3::new(m.pos.x, m.y, m.pos.y);
        let carried = carried(hand_v, crushed, yields, c);
        let aside = side_push(feet, chest, at.xz(), m.heading, mid, carried, c);
        let line = (m.pos, fall_line(m.pos, chest, m.heading));
        // the clip's hand through a wall: the weapon leaves it stuck there, and goes out of it toward his feet
        let stuck = map.as_deref().is_some_and(|map| lift(&shape, at, rot, &MapFloor { map, ramps: ramps.as_deref() }, c.step_m) > c.climb_m);
        let out = if stuck { (feet - mid).with_y(0.0).normalize_or_zero() * c.side_max_mps } else { aside };
        let vel = if blast { hand_v * c.hand_k + back * c.blast_mps + Vec3::Y * c.blast_up_mps } else { carried + out };
        let drop = if stuck { Drop::new(at, rot, vel).stuck() } else { Drop::new(at, rot, vel) };
        let t = Transform { translation: at, rotation: rot, scale: Vec3::splat(k) };
        let w = commands
            .spawn((
                t,
                GlobalTransform::from(t),
                Visibility::Inherited,
                DroppedWeapon { key: (key.0, key.1), drop, shape, sunk: None, look: 0.0, line, age: yields.then_some(0.0) },
            ))
            .with_children(|p| {
                for (mesh, mat, ..) in &parts {
                    p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::IDENTITY));
                }
            })
            .id();
        dropped.weapons.insert(e, w);
        dropped.hand.remove(&e);
        for a in rig.arms.iter().flatten() {
            if let Ok(mut v) = vis.get_mut(*a) {
                *v = Visibility::Hidden;
            }
        }
    }
}

/// Each frame: the dropped weapons fall and lie ([`Drop::step`]) on the map's ground ([`MapFloor`]); at rest each
/// looks at the ground under it a few times a second (a blast or a collapse under it: it falls again). The water
/// takes one where it is deep; each goes into the ground with its man's body and is gone with it.
pub fn fall_weapons(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    time: Res<Time>,
    inf: Option<Res<Infantry>>,
    map: Option<Res<VoxelMap>>,
    ramps: Option<Res<super::ramps::RampField>>,
    mut weapons: Query<(Entity, &mut DroppedWeapon, &mut Transform)>,
) {
    /// Seconds between the looks at the ground of a weapon at rest.
    const LOOK_S: f32 = 0.25;
    let (Some(inf), Some(map)) = (inf, map) else { return };
    let c = &cfg.fx.drop;
    let floor = MapFloor { map: &map, ramps: ramps.as_deref() };
    let dt = time.delta_secs().min(0.05);
    for (e, mut w, mut t) in &mut weapons {
        let w = &mut *w;
        let man = inf.squads.get(w.key.0).and_then(|q| q.soldiers.get(w.key.1));
        // with its dead man's body; one a man let go surrendering, on its own clock, as long as a body lies
        let sink = match w.age.as_mut() {
            Some(age) => {
                *age += dt;
                super::squad_view::corpse_sink(&cfg.infantry, *age)
            }
            None => man.and_then(|m| super::squad_view::corpse_sink(&cfg.infantry, m.dead_s)),
        };
        let Some(sink) = sink else {
            commands.entity(e).despawn();
            continue;
        };
        if !w.drop.rest {
            w.drop.step(c, &w.shape, &floor, dt);
            if w.drop.rest && std::env::var_os("RUSTLINE_DROP_LOG").is_some() {
                // QA: where it lay down, how far from its man, how high over the ground (never under)
                let gap = -lift(&w.shape, w.drop.pos, w.drop.rot, &floor, c.step_m);
                let mut along = Vec3::ZERO;
                along[w.shape.axes().0] = 1.0;
                let long = w.drop.rot * along;
                let mid = (w.drop.pos + w.drop.rot * w.shape.centre).xz() - w.line.0;
                let aside = (mid - w.line.1 * mid.dot(w.line.1)).length();
                println!(
                    "rustline arma: ferma in {:.2} s a {:.2} m dal suo uomo ({:.2} di lato alla linea in cui cade), {:+.3} m sul terreno, rimbalzi {}, pendenza {:.0}°",
                    w.drop.t,
                    man.map_or(f32::NAN, |m| w.drop.pos.xz().distance(m.pos)),
                    aside,
                    gap,
                    w.drop.bounces,
                    long.y.abs().asin().to_degrees()
                );
            }
        } else {
            w.look -= dt;
            if w.look <= 0.0 {
                w.look = LOOK_S;
                w.drop.step(c, &w.shape, &floor, dt);
            }
        }
        // deep water: it goes under and is gone
        let mid = w.drop.pos + w.drop.rot * w.shape.centre;
        let [nx, _, nz] = map.world.dims();
        let (ix, iz) = (((mid.x / map.voxel_m) as usize).min(nx - 1), ((mid.z / map.voxel_m) as usize).min(nz - 1));
        let (g, top) = map.column(ix, iz);
        let depth = f32::from(top - g) * map.voxel_m;
        if w.sunk.is_none() && depth > c.sink_depth_m && mid.y <= f32::from(top) * map.voxel_m + w.shape.half.max_element() {
            w.sunk = Some(0.0);
        }
        let under = match w.sunk.as_mut() {
            Some(s) => {
                *s += dt;
                if *s >= c.sink_s {
                    commands.entity(e).despawn();
                    continue;
                }
                *s / c.sink_s.max(1e-3) * (w.shape.half.max_element() * 2.0 + 0.3)
            }
            None => 0.0,
        };
        t.translation = w.drop.pos - Vec3::Y * (sink + under);
        t.rotation = w.drop.rot;
    }
}

/// The dropped weapons: released after the transforms, falling each frame. `RUSTLINE_DROP=0` leaves them in the
/// dead men's hands, as before (only to measure the frame times without them).
pub struct DroppedWeaponPlugin;

impl Plugin for DroppedWeaponPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("RUSTLINE_DROP").is_ok_and(|v| v == "0") {
            return;
        }
        app.init_resource::<DropMeshes>()
            .init_resource::<Dropped>()
            .add_systems(Update, fall_weapons.run_if(resource_exists::<Infantry>))
            .add_systems(
                PostUpdate,
                release_weapons
                    .run_if(resource_exists::<Infantry>)
                    .after(bevy::transform::TransformSystems::Propagate)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            );
    }
}
