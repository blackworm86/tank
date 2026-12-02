//! The falling block in the game (design/collapse-progressive.md section 4, steps 4 and 5 of section 10).
//!
//! When the storey check finds a storey that gives way, the storeys from it up leave the world one by one (at most
//! `block_births` a step) as volumes of their own, and fall as one block under [`storeys::Block`]: no grid of 8 m
//! blocks, no hinge on the stumps. A storey below the front leaves the world when the front reaches it. Each step:
//! - the integrator runs, and every storey is posed on the stack: intact, squashing (its mesh scaled down from 1 to
//!   `(slab + t) / h`, section 4.3) or packed; the storeys above the front lean by θ about the edge on the lean side;
//! - a storey crushed throws its skirt (`eject_frac` of its columns) on the ground round the footprint, leaves
//!   `dust_frac` as dust, and `spall_frac` of the skirt flies off as at most `spall_max` chips at `spall_v`;
//! - at the end (section 4.5) the packed storeys (slabs and the rubble kept under them) are poured as one heap on the
//!   footprint, `block_heap_r` columns wide; the intact storeys on top go back to Rapier as pieces with the block's
//!   speed and spin once the heap is in; a storey born below but never crushed goes back where it was; past
//!   `tilt_max_deg` the storeys above the front go to Rapier at once as one body (the topple).
//!
//! Departures from the design, noted in production/porting-plan.md: the block has no collider (it pushes nothing; it
//! is drawn only), and the packed slabs go into the heap instead of back to Rapier.

use bevy::prelude::*;

use crate::world::{
    brickmap::VoxelWorld,
    collapse::{Zone, Zones},
    statics::StaticsParams,
    storeys::{self, Block, BlockEnd, BlockRules, Crush, StoreyFail, StoreysCfg},
};

/// A storey of the block: its voxels, where they were, and how it is drawn now.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// The storey.
    pub k: usize,
    /// Its id for the presentation (never a piece's).
    pub view: u64,
    /// Its corner in the world and its size, voxels.
    pub lo: IVec3,
    /// See `lo`.
    pub size: IVec3,
    /// (material, damage) a voxel, laid out `x + sx * (y + sy * z)`.
    pub vol: Vec<u8>,
    /// Out of the world.
    pub born: bool,
    /// Gone back (to the world, to Rapier or into the heap): no longer drawn.
    pub gone: bool,
    /// Its pose: the centre of its volume, its turn, and its height over its height at rest.
    pub pos: Vec3,
    /// See `pos`.
    pub rot: Quat,
    /// See `pos`.
    pub scale_y: f32,
    /// Its slab's thickness, voxels (the layers under its columns).
    pub slab: i32,
}

impl Part {
    /// The solid voxels of its columns (above its slab, `true`) or of its slab (`false`), as materials.
    pub fn mats(&self, solid: &[bool; 256], columns: bool) -> Vec<u8> {
        let (sx, sy) = (self.size.x as usize, self.size.y as usize);
        self.vol
            .chunks_exact(2)
            .enumerate()
            .filter(|(i, q)| solid[q[0] as usize] && ((((i / sx) % sy) as i32) >= self.slab) == columns)
            .map(|(_, q)| q[0])
            .collect()
    }
}

/// What a step of a falling block asks the destruction to do in the world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Work {
    /// Storeys to take out of the world now.
    pub births: Vec<usize>,
    /// Storeys crushed this step, in order.
    pub crushed: Vec<(usize, Crush)>,
}

/// A falling block: its zone, the integrator, its storeys.
#[derive(Clone, Debug, PartialEq)]
pub struct Falling {
    /// The zone it came from.
    pub zone: usize,
    /// The integrator.
    pub block: Block,
    /// Every storey of the zone, bottom first (born or not).
    pub parts: Vec<Part>,
    /// The storey that gave way.
    pub fail: usize,
    /// When it started to move (the destruction's clock), and the top's height before (metres).
    pub t0: Option<f32>,
    /// See `t0`.
    pub top0: f32,
    /// The farthest the top went sideways from the footprint's centre, metres: the "verticality" check.
    pub drift: f32,
    /// The top of the stack now, metres.
    pub top: f32,
    hs: Vec<f32>,
    h: Vec<f32>,
    t: Vec<f32>,
    base: f32,
    centre: Vec2,
    half: Vec2,
    pivot: usize,
    edge: Vec3,
    seen: usize,
    /// Moving: every storey from the one that gave way up is born.
    pub moving: bool,
    /// Ended, its heap queued: the intact storeys on top wait for it.
    pub closing: bool,
}

impl Falling {
    /// The block of `zone` (index `zi`) whose storey `fail.k` gave way, read from the world as it stands (`p` the
    /// statics tables, `c` the `[storeys]` rules, `kg` a weight unit); `next_view` hands out the parts' presentation
    /// ids. `None` when the zone has no storey above the one that gave way.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        world: &VoxelWorld,
        zi: usize,
        zone: &Zone,
        fail: &StoreyFail,
        p: &StaticsParams,
        c: &StoreysCfg,
        rules: BlockRules,
        kg: f32,
        vm: f32,
        next_view: &mut u64,
    ) -> Option<Self> {
        let st = storeys::read(world, zone, p);
        if fail.k + 1 >= st.len() {
            return None;
        }
        let bs = storeys::block_storeys(&st, zone, vm, kg, c);
        let foot = Vec2::new((zone.hi[0] - zone.lo[0]) as f32, (zone.hi[2] - zone.lo[2]) as f32) * vm;
        let block = Block::new(&bs, fail, [foot.x, foot.y], vm, rules);
        let parts = st
            .iter()
            .map(|s| {
                *next_view += 1;
                let lo = IVec3::new(zone.lo[0], s.y0, zone.lo[2]);
                let size = IVec3::new(zone.hi[0] - zone.lo[0], s.y1 - s.y0, zone.hi[2] - zone.lo[2]);
                Part {
                    k: s.k,
                    view: *next_view,
                    lo,
                    size,
                    vol: Vec::new(),
                    born: false,
                    gone: false,
                    pos: (lo.as_vec3() + size.as_vec3() * 0.5) * vm,
                    rot: Quat::IDENTITY,
                    scale_y: 1.0,
                    slab: zone.slabs[s.k][1] - zone.slabs[s.k][0],
                }
            })
            .collect();
        let base = st[0].y0 as f32 * vm;
        Some(Self {
            zone: zi,
            block,
            parts,
            fail: fail.k,
            t0: None,
            top0: zone.hi[1] as f32 * vm,
            drift: 0.0,
            top: zone.hi[1] as f32 * vm,
            hs: bs.iter().map(|b| b.hs).collect(),
            h: bs.iter().map(|b| b.h).collect(),
            t: bs.iter().map(|b| b.t).collect(),
            base,
            centre: Vec2::new(zone.lo[0] as f32 + zone.hi[0] as f32, zone.lo[2] as f32 + zone.hi[2] as f32) * 0.5 * vm,
            half: foot * 0.5,
            pivot: fail.k,
            edge: Vec3::ZERO,
            seen: 0,
            moving: false,
            closing: false,
        })
    }

    /// One step at clock `now`: which storeys to take out now (`births` at most a step from the one that gave way up;
    /// below, the front's at once), the integrator once the block is whole, the storeys it crushed. The caller takes
    /// the births out and calls [`Self::pose`].
    pub fn step(&mut self, dt: f32, births: u32, now: f32) -> Work {
        let mut w = Work::default();
        if !self.moving {
            let left: Vec<usize> = (self.fail..self.parts.len()).filter(|&k| !self.parts[k].born).collect();
            w.births.extend(left.iter().take(births.max(1) as usize));
            if left.len() <= w.births.len() {
                self.moving = true;
                self.t0 = Some(now);
            }
            return w;
        }
        self.block.step(dt);
        if let Some((k, Crush::Down, _)) = self.block.front()
            && !self.parts[k].born
        {
            w.births.push(k);
        }
        for &(_, k, way) in &self.block.crushed[self.seen..] {
            w.crushed.push((k, way));
        }
        self.seen = self.block.crushed.len();
        w
    }

    /// The unit direction it leans to in the world (x, 0, z), and the axis it turns about.
    fn lean_axis(&self) -> (Vec3, Vec3) {
        let d = Vec3::new(self.block.dir[0], 0.0, self.block.dir[1]).normalize_or_zero();
        (d, Vec3::Y.cross(d).normalize_or_zero())
    }

    /// Poses every storey on the stack (section 4.3): heights from the integrator, the storeys above the pivot turned
    /// by θ about its top edge on the lean side.
    pub fn pose(&mut self, vm: f32) {
        let crushed: Vec<usize> = self.block.crushed.iter().map(|c| c.1).collect();
        let front = self.block.front();
        if let Some((k, _, _)) = front {
            self.pivot = k;
        }
        let (d, axis) = self.lean_axis();
        let rot = if axis == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_axis_angle(axis, self.block.theta) };
        let mut y = self.base;
        let mut pivot_y = self.base;
        let mut stack = Vec::with_capacity(self.parts.len());
        for k in 0..self.parts.len() {
            let slab = self.hs[k] - self.h[k];
            let vis = if crushed.contains(&k) {
                slab + self.t[k]
            } else if let Some((_, _, fp)) = front.filter(|f| f.0 == k) {
                self.hs[k] - fp * (self.h[k] - self.t[k])
            } else {
                self.hs[k]
            };
            stack.push((y, vis));
            y += vis;
            if k == self.pivot {
                pivot_y = y;
            }
        }
        self.edge = Vec3::new(self.centre.x + d.x * self.half.x, pivot_y, self.centre.y + d.z * self.half.y);
        let edge = self.edge;
        let mut top = self.base;
        for (k, p) in self.parts.iter_mut().enumerate() {
            let (b, vis) = stack[k];
            let c = Vec3::new((p.lo.x as f32 + p.size.x as f32 * 0.5) * vm, b + vis * 0.5, (p.lo.z as f32 + p.size.z as f32 * 0.5) * vm);
            p.scale_y = (vis / self.hs[k].max(1e-3)).max(0.02);
            if k > self.pivot {
                p.pos = edge + rot * (c - edge);
                p.rot = rot;
            } else {
                p.pos = c;
                p.rot = Quat::IDENTITY;
            }
            if !p.gone {
                top = top.max(b + vis);
            }
        }
        self.top = top;
        if let Some(t) = self.parts.last() {
            self.drift = self.drift.max((Vec2::new(t.pos.x, t.pos.z) - self.centre).length());
        }
    }

    /// The velocity and spin of the block at a point (metres): down at v, turning at ω about the pivot's edge.
    pub fn velocity_at(&self, at: Vec3) -> (Vec3, Vec3) {
        let (_, axis) = self.lean_axis();
        let w = axis * self.block.omega;
        (Vec3::NEG_Y * self.block.v + w.cross(at - self.edge), w)
    }

    fn crushed_set(&self) -> Vec<usize> {
        self.block.crushed.iter().map(|c| c.1).collect()
    }

    /// The storeys above the pivot, born and not crushed: what goes back to Rapier at the end.
    pub fn intact_above(&self) -> Vec<usize> {
        let c = self.crushed_set();
        (self.pivot + 1..self.parts.len()).filter(|&k| self.parts[k].born && !self.parts[k].gone && !c.contains(&k)).collect()
    }

    /// The storeys crushed, born and not gone: the heap's.
    pub fn packed(&self) -> Vec<usize> {
        let mut out: Vec<usize> = self.crushed_set().into_iter().filter(|&k| self.parts[k].born && !self.parts[k].gone).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The storeys born at or below the pivot and never crushed: back where they were.
    pub fn untouched(&self) -> Vec<usize> {
        let c = self.crushed_set();
        (0..=self.pivot.min(self.parts.len() - 1)).filter(|&k| self.parts[k].born && !self.parts[k].gone && !c.contains(&k)).collect()
    }

    /// The storeys still standing where they were at the end: those never born and those put back, from the bottom up
    /// to the first that left for good.
    pub fn standing(&self) -> usize {
        self.parts.iter().take_while(|p| !p.born || (p.gone && !self.crushed_set().contains(&p.k) && p.k <= self.pivot)).count()
    }

    /// How it ended, if it did.
    pub fn ended(&self) -> Option<BlockEnd> {
        self.block.end
    }

    /// The footprint's centre (metres, x and z) and half sides.
    pub fn footprint(&self) -> (Vec2, Vec2) {
        (self.centre, self.half)
    }
}

/// Takes storey part `p` of zone `zi` out of the world (tracking off: the zone's own removals; the zones beside are
/// marked), keeping its built voxels in its volume. Returns how many voxels it took.
pub fn take_out(world: &mut VoxelWorld, zones: &mut Zones, zi: usize, p: &mut Part, now: f32) -> u32 {
    let s = p.size.as_uvec3();
    p.vol = vec![0u8; 2 * (s.x * s.y * s.z) as usize];
    let track = world.set_tracking(false);
    let mut n = 0u32;
    for z in 0..p.size.z {
        for y in 0..p.size.y {
            for x in 0..p.size.x {
                let w = p.lo + IVec3::new(x, y, z);
                if zones.at(w.x, w.z) != Some(zi) {
                    continue;
                }
                let (m, d) = world.get(w.x, w.y, w.z);
                if !world.is_built(m) || world.set(w.x, w.y, w.z, 0, 0).is_err() {
                    continue;
                }
                let i = 2 * (x + p.size.x * (y + p.size.y * z)) as usize;
                p.vol[i] = m;
                p.vol[i + 1] = d;
                n += 1;
            }
        }
    }
    world.set_tracking(track);
    p.born = true;
    if n > 0 {
        zones.list[zi].removed += n;
        zones.mark_beside(p.lo, p.lo + p.size, zi, now);
    }
    n
}

/// Writes part `p` back where it was (a storey born and never crushed), tracking off, into air only.
pub fn put_back(world: &mut VoxelWorld, p: &mut Part) {
    let track = world.set_tracking(false);
    for z in 0..p.size.z {
        for y in 0..p.size.y {
            for x in 0..p.size.x {
                let i = 2 * (x + p.size.x * (y + p.size.y * z)) as usize;
                let m = p.vol[i];
                if m == 0 {
                    continue;
                }
                let w = p.lo + IVec3::new(x, y, z);
                if world.get(w.x, w.y, w.z).0 == 0 {
                    let _ = world.set(w.x, w.y, w.z, m, p.vol[i + 1]);
                }
            }
        }
    }
    world.set_tracking(track);
    p.gone = true;
}
