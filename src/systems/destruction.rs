//! Destruction (P3): the collapse solver, the pieces' physics, their breaks and their set-downs, in one step.
//!
//! The voxel spike's S4 (its main.rs `collapse_update`, `physics_update`, `settle_update` and `commit_world`; ADR-0001),
//! rewritten as one struct the game and the tests drive the same way. Its order in a fixed step, after the shells
//! (S4-SOLVER.md sections 6 to 10):
//!
//! 1. the creaks that are over fall; the analyses that finished are applied (what the damage cut off at once, what the
//!    statics failed after its creak); half of what the statics crushed is poured as rubble;
//! 2. the parts waiting are born as pieces, oldest first, inside the step's edit cap, each waiting a few steps for the
//!    physics tiles under it;
//! 3. the physics steps;
//! 4. the impacts dig craters and break the pieces near the point; pieces asleep, awake too long or picked by the
//!    regulator are set down into the world in slices, and taken out once the tiles under them hold what they wrote;
//! 5. after the world's commit: the physics re-reads the tiles the step's edits touched, and the solver marks the zones
//!    and starts the analyses due.
//!
//! [`Destruction::pre_commit`] does 1 to 4, [`Destruction::post_commit`] does 5; [`Destruction::step`] does both round
//! the commit, for the tests and the automatic runs.

use std::{
    collections::{HashSet, VecDeque},
    time::Instant,
};

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    falling::{self, Falling},
    physics::{Phys, PhysCfg, StepRec},
};
use crate::world::{
    VoxelMap,
    brickmap::{VoxelKind, VoxelWorld},
    collapse::{self, Analysis, Collapse, CollapseCfg, Due, Exec, Next, Part, Queued, Zones},
    damage::{DamageCfg, he_sphere, strength},
    flood::{Flood, WaterCfg},
    settle::{self, BreakCfg, SetDown},
    statics::StaticsParams,
    storeys::{BlockEnd, BlockRules, Crush, StoreyFail, StoreysCfg},
};

/// A falling block's record, for the run's checks (design/collapse-progressive.md section 8.2).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlockRec {
    /// The zone, the storey that gave way, how the fall ended.
    pub zone: usize,
    /// See `zone`.
    pub fail: usize,
    /// See `zone`.
    pub end: Option<BlockEnd>,
    /// When it started to move and when it stopped (the destruction's clock).
    pub t0: f32,
    /// See `t0`.
    pub t1: f32,
    /// The top's height before and after, metres.
    pub top0: f32,
    /// See `top0`.
    pub top1: f32,
    /// The storeys crushed: seconds after the start, the storey, which way.
    pub crushed: Vec<(f32, usize, Crush)>,
    /// The most lean, degrees, and the farthest the top went sideways, metres.
    pub theta_deg: f32,
    /// See `theta_deg`.
    pub drift_m: f32,
    /// Chips thrown, skirt and heap voxels poured.
    pub spalls: u32,
    /// See `spalls`.
    pub skirt: usize,
    /// See `spalls`.
    pub heap: usize,
    /// Rapier pieces born from the zone taller than a storey while it fell (the "no pivot" check): 0.
    pub tall_pieces: u32,
}

/// What destruction did since the start: the overlay's line and the automatic checks read it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DestructionStats {
    /// Zones that creaked, and that fell.
    pub creaks: u32,
    /// See `creaks`.
    pub falls: u32,
    /// Voxels taken out as dust or crushed by the statics.
    pub dust: usize,
    /// Pieces born from the world.
    pub births: u32,
    /// Impacts seen, and those left out for the step's cap.
    pub impacts: u32,
    /// See `impacts`.
    pub dropped: u32,
    /// Breaks and craters.
    pub breaks: u32,
    /// See `breaks`.
    pub craters: u32,
    /// Blocks turned to rubble by the awake cap.
    pub capped: usize,
    /// Set-downs done, those forced, those taken out before the tiles held them, tiny pieces poured as rubble.
    pub set_downs: u32,
    /// See `set_downs`.
    pub forced: u32,
    /// See `set_downs`.
    pub held_late: u32,
    /// See `set_downs`.
    pub tiny: u32,
    /// Rubble voxels poured.
    pub poured: usize,
    /// Times the regulator doubled the rubble threshold.
    pub regulated: u32,
    /// Clock (seconds) of the last impact and of the last piece taken out.
    pub last_impact_t: Option<f32>,
    /// See `last_impact_t`.
    pub last_down_t: Option<f32>,
    /// Falling blocks started, storeys crushed, impact loads left on zones with storeys.
    pub blocks: u32,
    /// See `blocks`.
    pub impact_loads: u32,
    /// See `blocks`.
    pub storeys_crushed: u32,
    /// The slowest step's edits, ms (births, breaks, craters, set-downs, rubble), and the slowest physics step, ms.
    pub worst_edit_ms: f64,
    /// See `worst_edit_ms`.
    pub worst_phys_ms: f64,
}

/// The falls' places kept for the sound when nothing drains them (a run without the presentation).
pub const THUDS_KEPT: usize = 64;

/// The destruction of the world: the solver, the physics, the set-downs under way, and the regulator.
#[derive(Resource)]
pub struct Destruction {
    /// Where the falls of the last steps struck, metres (the step's dust puffs), for the sound (the presentation
    /// drains them; at most [`THUDS_KEPT`]).
    pub thuds: Vec<Vec3>,
    /// The collapse solver.
    pub col: Collapse,
    /// The pieces' physics.
    pub phys: Phys,
    /// The set-downs under way, oldest first.
    pub downs: Vec<SetDown>,
    /// What it did.
    pub stats: DestructionStats,
    /// Dust puffs of the step, metres, for the presentation (it drains them).
    pub puffs: Vec<Vec3>,
    /// The last physics step's numbers.
    pub last_step: StepRec,
    /// The falling blocks (design/collapse-progressive.md section 4).
    pub falling: Vec<Falling>,
    /// The blocks' records, oldest first.
    pub block_log: Vec<BlockRec>,
    /// Blocks creaking before they start: when, the analysis's zone and the storey that gives way.
    block_wait: Vec<(f32, usize, StoreyFail)>,
    /// Rubble the blocks pour, oldest first: where (voxels), what, how wide, the block's zone.
    pours: VecDeque<(IVec3, Vec<u8>, i32, usize)>,
    storeys: StoreysCfg,
    /// The water running into the holes (P6); inert until [`Destruction::with_water`].
    pub flood: Flood,
    water: Option<WaterCfg>,
    next_view: u64,
    vm: f32,
    solid: [bool; 256],
    bend: [bool; 256],
    rubble: [u8; 256],
    damage: DamageCfg,
    crater_k: f32,
    crater_gone: Vec<(IVec3, u8)>,
    family: u32,
    seed: u64,
    min_block: u32,
    step_ms: VecDeque<f64>,
    last_reg: f32,
    now: f32,
    edit_ms: f64,
    wall_clock: bool,
}

impl Destruction {
    /// The destruction of `map`'s buildings. `crater_dmg` is the damage an impact's crater digs with (the gun's HE),
    /// `hz` the fixed steps a second; `exec` runs the analyses and the tile builds on the workers or inline.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        map: &VoxelMap,
        cc: &CollapseCfg,
        sc: &StoreysCfg,
        pc: &PhysCfg,
        damage: &DamageCfg,
        crater_dmg: f32,
        hz: f32,
        exec: Exec,
    ) -> Result<Self, String> {
        let [nx, _, nz] = map.world.dims();
        let mut zones = Zones::new(nx, nz);
        for z in &map.zones {
            zones.add(z.clone()).ok_or_else(|| format!("la zona {} non entra nella mappa", z.name))?;
        }
        let vm = map.voxel_m;
        let mut params = StaticsParams::new(&map.materials, &cc.statics_rules(), vm).with_storeys(sc);
        params.storey_mode = cc.storey_cut;
        zones.record_c0(&map.world, &params);
        let solid: [bool; 256] = std::array::from_fn(|m| map.world.is_solid(m as u8));
        let mut phys = Phys::new(pc.clone(), vm, hz, solid, exec);
        phys.impact_v = cc.break_v;
        phys.impact_cooldown = cc.impact_cooldown;
        Ok(Self {
            col: Collapse::new(cc.clone(), zones, params, exec),
            phys,
            downs: Vec::new(),
            stats: DestructionStats::default(),
            puffs: Vec::new(),
            thuds: Vec::new(),
            last_step: StepRec::default(),
            falling: Vec::new(),
            block_log: Vec::new(),
            block_wait: Vec::new(),
            pours: VecDeque::new(),
            storeys: sc.clone(),
            flood: Flood::default(),
            water: None,
            next_view: 1 << 62,
            vm,
            solid,
            bend: map.materials.bends(),
            rubble: map.materials.rubble_ids()?,
            damage: damage.clone(),
            crater_k: strength(damage, crater_dmg),
            crater_gone: Vec::new(),
            family: 0,
            seed: 0,
            min_block: cc.collapse_block,
            step_ms: VecDeque::new(),
            last_reg: 0.0,
            now: 0.0,
            edit_ms: 0.0,
            wall_clock: true,
        })
    }

    /// Lets the water run (src/world/flood.rs: js/water.js's shallow-water simulation over the voxels).
    pub fn with_water(mut self, map: &VoxelMap, wc: &WaterCfg) -> Self {
        self.flood = Flood::new(&map.world, map.ids.water, map.voxel_m);
        self.water = Some(wc.clone());
        self
    }

    /// Takes the step's budgets off the wall clock: the edit cap (`edit_cap_ms`) and the regulator (`regulator_ms`)
    /// never bind, so a run gives the same fall on an idle machine and a loaded one (the tests). The game keeps the
    /// wall clock, which guards its frame; the measured ms still go to the stats.
    pub fn without_wall_clock(mut self) -> Self {
        self.wall_clock = false;
        self
    }

    /// The step's edits so far against the cap, ms: 0 off the wall clock.
    fn spent_ms(&self) -> f64 {
        if self.wall_clock { self.edit_ms } else { 0.0 }
    }

    /// The destruction's clock, seconds.
    pub fn now(&self) -> f32 {
        self.now
    }

    /// Pieces alive, births waiting and set-downs under way: 0 when everything came to rest.
    pub fn live(&self) -> usize {
        self.phys.pieces.len() + self.col.births.len() + self.downs.len() + self.falling.len() + self.block_wait.len() + self.pours.len()
    }

    /// Whether anything still moves: pieces, births, set-downs, or the solver's analyses and creaks.
    pub fn busy(&self) -> bool {
        self.live() > 0 || self.col.busy()
    }

    /// One fixed step round the world's commit: [`Self::pre_commit`], the commit, [`Self::post_commit`].
    pub fn step(&mut self, map: &mut VoxelMap, dt: f32, skip_boxes: usize) {
        self.pre_commit(map, dt);
        map.world.commit(skip_boxes);
        self.post_commit(map, dt);
    }

    /// Steps 1 to 4 of the module's order: falls, births, physics, impacts and set-downs.
    pub fn pre_commit(&mut self, map: &mut VoxelMap, dt: f32) {
        self.now += dt;
        self.edit_ms = 0.0;
        self.update_collapses(map);
        if let Some(wc) = &self.water {
            let t0 = Instant::now();
            self.flood.step(&mut map.world, wc, dt);
            self.edit_ms += t0.elapsed().as_secs_f64() * 1000.0;
        }
        self.step_falling(map, dt);
        self.give_births(map);
        let rec = self.step_physics(&map.world, dt);
        self.settle(map, &rec);
        self.stats.worst_edit_ms = self.stats.worst_edit_ms.max(self.edit_ms);
        self.last_step = rec;
    }

    /// Step 5, after the commit: the physics re-reads the tiles the step's edits touched, then the solver takes the
    /// edits, marks the zones and starts the analyses due. The impact loads past their time go.
    pub fn post_commit(&mut self, map: &mut VoxelMap, dt: f32) {
        let t = self.col.t;
        for s in &mut self.col.zones.list {
            s.impact.retain(|l| l.2 > t);
        }
        let nx = map.world.dims()[0];
        if self.water.is_some() {
            self.flood.wake(&map.world, map.world.edits());
        }
        self.phys.note_edits(map.world.edits(), nx);
        self.col.dispatch(&mut map.world, dt.min(0.1));
    }

    /// The rubble a material turns into.
    fn rubble_of(&self, m: u8) -> u8 {
        self.rubble[m as usize]
    }

    /// Side of a rubble zone, voxels.
    fn tile(&self) -> i32 {
        (self.col.cfg.rubble_tile_m / self.vm).round().max(1.0) as i32
    }

    /// Pours `mats` as a heap from column (x, z) at height y, claiming a rubble zone where none is.
    fn pour(&mut self, world: &mut VoxelWorld, c: IVec3, mats: &[u8]) {
        let r = self.col.cfg.heap_r;
        self.pour_r(world, c, mats, r);
    }

    /// [`Self::pour`] spreading at most `r` columns.
    fn pour_r(&mut self, world: &mut VoxelWorld, c: IVec3, mats: &[u8], r: i32) {
        let tile = self.tile();
        let rr = IVec3::new(r, 0, r);
        self.col.zones.claim(c - rr - IVec3::Y * 64, c + rr + IVec3::ONE);
        let w = settle::pour(world, &mut self.col.zones, tile, c.x, c.y, c.z, mats, r);
        self.stats.poured += w.placed;
    }

    /// Takes out a part of an analysis (dust, the statics' failures), queues its births and pours half of what the
    /// statics crushed as rubble under where it was.
    fn take(&mut self, map: &mut VoxelMap, a: &Analysis, part: Part) {
        let t0 = Instant::now();
        let out = collapse::apply(&mut map.world, &mut self.col.zones, a, &self.col.cfg, part, self.col.t);
        if !out.crushed.is_empty() {
            let n = out.crushed.len() as i32;
            let c = out.crushed.iter().fold(IVec3::ZERO, |s, (p, _)| s + *p) / n;
            let top = out.crushed.iter().map(|(p, _)| p.y).max().unwrap_or(c.y);
            let mats: Vec<u8> = out.crushed.iter().map(|&(_, m)| self.rubble_of(m)).collect();
            self.pour(&mut map.world, IVec3::new(c.x, top, c.z), &mats);
        }
        let since = self.col.t;
        self.col.births.extend(out.births.into_iter().map(|recipe| Queued { recipe, since, waited: 0 }));
        if out.removed > 0 {
            self.phys.note_box(out.lo, out.hi);
            self.stats.dust += out.removed;
            self.puffs.extend(out.puffs.iter().map(|p| *p * self.vm));
        }
        self.edit_ms += t0.elapsed().as_secs_f64() * 1000.0;
    }

    /// Step 1: the creaks that are over fall, the analyses that finished are applied; a storey that gives way starts
    /// a falling block instead (design/collapse-progressive.md section 3.4).
    fn update_collapses(&mut self, map: &mut VoxelMap) {
        for a in self.col.ripe() {
            if self.col.zones.list[a.zone].held || self.block_start(map, &a) {
                continue;
            }
            self.stats.falls += 1;
            self.take(map, &a, Part::Statics);
        }
        for a in self.col.collect() {
            if self.col.zones.list[a.zone].held || self.block_start(map, &a) {
                continue;
            }
            self.take(map, &a, Part::Loose);
            match self.col.statics_step(a) {
                Next::Stands | Next::Wait => {}
                Next::Creak(puffs) => {
                    self.stats.creaks += 1;
                    self.puffs.extend(puffs.iter().map(|p| (p.as_vec3() + Vec3::splat(0.5)) * self.vm));
                }
                Next::Fall(a) => {
                    self.stats.falls += 1;
                    self.take(map, &a, Part::Statics);
                }
            }
        }
    }

    /// The lowest storey of the analysis's zone that gives way with storeys above it, if storeys are on.
    fn block_fail(&self, a: &Analysis) -> Option<StoreyFail> {
        let zs = &self.col.zones.list[a.zone];
        if !self.col.cfg.storey_cut || zs.rubble || zs.held {
            return None;
        }
        let n = zs.zone.slabs.len().saturating_sub(1);
        a.storeys.iter().find(|f| f.k + 1 < n).copied()
    }

    /// Starts a falling block for the analysis if a storey gives way: at once when its columns are gone, after a creak
    /// of `collapse_delay` when they are only overloaded (section 3.4). The zone is held meanwhile. Whether it did.
    fn block_start(&mut self, map: &mut VoxelMap, a: &Analysis) -> bool {
        let Some(f) = self.block_fail(a) else { return false };
        let zi = a.zone;
        {
            let s = &mut self.col.zones.list[zi];
            s.held = true;
            s.creak_until = None;
            s.pending = None;
        }
        // Overloaded columns creak first; gone ones, or a give-way under an impact load (section 5), do not.
        let creak = f.cap > 0.0 && self.col.cfg.collapse_delay > 0.0 && (!a.impact || self.col.cfg.impact_creak);
        if creak {
            self.block_wait.push((self.now + self.col.cfg.collapse_delay, zi, f));
            self.stats.creaks += 1;
            let z = self.col.zones.list[zi].zone.clone();
            let c = Vec3::new((z.lo[0] + z.hi[0]) as f32, z.base as f32 * 2.0 + 2.0, (z.lo[2] + z.hi[2]) as f32) * 0.5 * self.vm;
            self.puffs.push(c);
            return true;
        }
        self.block_go(map, zi, &f);
        true
    }

    /// The block of zone `zi` starts: read from the world as it stands now.
    fn block_go(&mut self, map: &mut VoxelMap, zi: usize, f: &StoreyFail) {
        let zone = self.col.zones.list[zi].zone.clone();
        let rules = BlockRules::new(&self.storeys, self.phys.cfg.gravity, self.phys.cfg.kg_per_weight);
        let kg = self.phys.cfg.kg_per_weight;
        let falling = Falling::new(&map.world, zi, &zone, f, &self.col.params, &self.storeys, rules, kg, self.vm, &mut self.next_view);
        match falling {
            Some(b) => {
                self.stats.falls += 1;
                self.stats.blocks += 1;
                self.block_log.push(BlockRec { zone: zi, fail: f.k, top0: b.top0, ..Default::default() });
                self.falling.push(b);
            }
            None => self.release(zi),
        }
    }

    /// Zone `zi` is no longer held: it is analysed again at once.
    fn release(&mut self, zi: usize) {
        let t = self.col.t;
        let s = &mut self.col.zones.list[zi];
        s.held = false;
        s.due = Due::Now;
        s.marked_at = t;
    }

    /// The falling blocks' step (sections 4.2-4.5): the creaks that are over start, the storeys are born, the blocks
    /// fall and crush, the skirts and the heaps are poured, the blocks that ended hand over.
    fn step_falling(&mut self, map: &mut VoxelMap, dt: f32) {
        let now = self.now;
        let mut k = 0;
        while k < self.block_wait.len() {
            if self.block_wait[k].0 <= now {
                let (_, zi, f) = self.block_wait.swap_remove(k);
                self.block_go(map, zi, &f);
            } else {
                k += 1;
            }
        }
        let births = self.storeys.block_births;
        for bi in 0..self.falling.len() {
            let work = self.falling[bi].step(dt, births, now);
            for k in work.births {
                let t0 = Instant::now();
                let zi = self.falling[bi].zone;
                let p = &mut self.falling[bi].parts[k];
                falling::take_out(&mut map.world, &mut self.col.zones, zi, p, self.col.t);
                let (lo, hi) = (p.lo, p.lo + p.size);
                self.phys.note_box(lo, hi);
                self.edit_ms += t0.elapsed().as_secs_f64() * 1000.0;
            }
            for (k, way) in work.crushed {
                self.crushed_storey(map, bi, k);
                let f = &self.falling[bi];
                let t = f.t0.map_or(0.0, |t0| now - t0);
                if let Some(r) = self.block_log.iter_mut().rev().find(|r| r.zone == f.zone) {
                    r.crushed.push((t, k, way));
                }
                self.stats.storeys_crushed += 1;
            }
            let vm = self.vm;
            self.falling[bi].pose(vm);
        }
        // The blocks that ended.
        let mut bi = 0;
        while bi < self.falling.len() {
            if self.falling[bi].ended().is_some() && !self.falling[bi].closing {
                self.block_close(map, bi);
            }
            let zi = self.falling[bi].zone;
            if self.falling[bi].closing && !self.pours.iter().any(|p| p.3 == zi) {
                self.block_hand_over(map, bi);
                continue;
            }
            bi += 1;
        }
        // The storeys of the blocks on the move push the pieces they meet (section 4.1).
        let vm = self.vm;
        let live: Vec<(u64, Vec3, Quat, Vec3)> = self
            .falling
            .iter()
            .filter(|f| f.moving && f.ended().is_none())
            .flat_map(|f| f.parts.iter().filter(|p| p.born && !p.gone))
            .map(|p| (p.view, p.pos, p.rot, p.size.as_vec3() * vm * 0.5 * Vec3::new(1.0, p.scale_y, 1.0)))
            .collect();
        self.phys.block_bodies(&live);
        self.pour_some(map);
    }

    /// A storey crushed (section 4.3): its skirt on the ground round the footprint, its dust, its chips.
    fn crushed_storey(&mut self, map: &mut VoxelMap, bi: usize, k: usize) {
        let c = self.storeys.clone();
        let vm = self.vm;
        let (cols, at_y, zi, (centre, half)) = {
            let f = &self.falling[bi];
            (f.parts[k].mats(&self.solid, true), f.parts[k].pos.y, f.zone, f.footprint())
        };
        let n = cols.len();
        let eject = ((n as f32 * c.eject_frac).round() as usize).min(n);
        let dust = ((n as f32 * c.dust_frac).round() as usize).min(n - eject);
        self.stats.dust += dust;
        let room = self.col.cfg.awake_cap.saturating_sub(self.phys.awake());
        let chips = (((eject as f32 * c.spall_frac) / 8.0).round() as usize).min(c.spall_max as usize).min(room);
        let sides = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
        // The chips: 2 x 2 x 2 voxels from the edges, outwards at spall_v.
        for i in 0..chips {
            let s = sides[i % 4];
            let along = ((i / 4) as f32 * 0.37).fract() * 2.0 - 1.0;
            let e = centre + s * (half + Vec2::splat(0.5)) + Vec2::new(-s.y, s.x) * along * half * 0.8;
            let m = cols[(i * 97) % n.max(1)];
            let pos = Vec3::new(e.x, at_y, e.y);
            let vel = Vec3::new(s.x, 0.4, s.y) * c.spall_v;
            let vol: Vec<u8> = (0..8).flat_map(|_| [m, 0]).collect();
            let half_m = Vec3::splat(vm);
            let kg = 8.0 * self.col.params.weight[m as usize].max(0.05) * self.phys.cfg.kg_per_weight;
            let j = self.phys.spawn_piece(pos, Quat::IDENTITY, &[(Vec3::ZERO, half_m)], half_m, kg, m, vel, None);
            let p = &mut self.phys.pieces[j];
            p.vol = Some(vol);
            p.world = true;
        }
        if let Some(r) = self.block_log.iter_mut().rev().find(|r| r.zone == zi) {
            r.spalls += chips as u32;
        }
        // The skirt: what is left of the eject, on the ground beside each side.
        let skirt: Vec<u8> = cols.iter().take(eject.saturating_sub(chips * 8)).map(|&m| self.rubble_of(m)).collect();
        let [nx, _, _] = map.world.dims();
        let q = skirt.len().div_ceil(4).max(1);
        for (i, part) in skirt.chunks(q).enumerate() {
            let s = sides[i % 4];
            let e = (centre + s * (half + Vec2::splat(vm))) / vm;
            let (x, z) = (e.x.floor() as i32, e.y.floor() as i32);
            let y = if x >= 0 && z >= 0 && (x as usize) < nx { i32::from(map.world.heights()[x as usize + nx * z as usize]) + 1 } else { 0 };
            self.pours.push_back((IVec3::new(x, y, z), part.to_vec(), self.col.cfg.heap_r, zi));
            if let Some(r) = self.block_log.iter_mut().rev().find(|r| r.zone == zi) {
                r.skirt += part.len();
            }
            self.puffs.push(Vec3::new(e.x * vm, at_y, e.y * vm));
        }
    }

    /// A block ended (section 4.5): the packed storeys' slabs and the rubble kept under them are queued as one heap on
    /// the footprint; a storey born and never crushed below goes back; past the lean limit the storeys above go to
    /// Rapier as one body now.
    fn block_close(&mut self, map: &mut VoxelMap, bi: usize) {
        let keep = (1.0 - self.storeys.eject_frac - self.storeys.dust_frac).max(0.0);
        let vm = self.vm;
        let now = self.now;
        let end = self.falling[bi].ended();
        let zi = self.falling[bi].zone;
        let mut heap = Vec::new();
        for k in self.falling[bi].packed() {
            let p = &self.falling[bi].parts[k];
            heap.extend(p.mats(&self.solid, false));
            let cols = p.mats(&self.solid, true);
            heap.extend(cols.iter().take((cols.len() as f32 * keep).round() as usize));
            self.falling[bi].parts[k].gone = true;
        }
        for k in self.falling[bi].untouched() {
            let p = &mut self.falling[bi].parts[k];
            falling::put_back(&mut map.world, p);
            let (lo, hi) = (p.lo, p.lo + p.size);
            self.phys.note_box(lo, hi);
        }
        let (centre, half) = self.falling[bi].footprint();
        let top = (self.falling[bi].top / vm).ceil() as i32;
        let heap: Vec<u8> = heap.iter().map(|&m| self.rubble_of(m)).collect();
        let r = self.storeys.block_heap_r;
        // The heap is poured over the whole footprint, a point every `heap_r` columns (the reach of one ordinary pour),
        // so it rises as the frustum of section 4.5, flat on the footprint and at 45 degrees round it; from the centre
        // alone it would be a cone of the same slope, near twice as high.
        let step = self.col.cfg.heap_r.max(1) as f32 * vm;
        let (nx, nz) = ((2.0 * half.x / step).ceil().max(1.0) as i32, (2.0 * half.y / step).ceil().max(1.0) as i32);
        let mut points = Vec::with_capacity((nx * nz) as usize);
        for j in 0..nz {
            for i in 0..nx {
                let p = centre - half + 2.0 * half * Vec2::new((i as f32 + 0.5) / nx as f32, (j as f32 + 0.5) / nz as f32);
                points.push(IVec3::new((p.x / vm).floor() as i32, top, (p.y / vm).floor() as i32));
            }
        }
        let f = &self.falling[bi];
        if let Some(rec) = self.block_log.iter_mut().rev().find(|r| r.zone == zi) {
            rec.end = end;
            rec.t0 = f.t0.unwrap_or(now);
            rec.t1 = now;
            rec.theta_deg = f.block.theta_max.to_degrees();
            rec.drift_m = f.drift;
            rec.top1 = f.top;
            rec.heap = heap.len();
        }
        // Poured in slices of at most half a step's budget, so the skirt keeps pace, a few rounds over the points so the
        // heap rises evenly.
        let rounds = 4;
        let slice = (heap.len() / (points.len() * rounds)).clamp(1, (self.storeys.pour_per_step / 2).max(1));
        for (i, part) in heap.chunks(slice).enumerate() {
            self.pours.push_back((points[i % points.len()], part.to_vec(), r, zi));
        }
        if end == Some(BlockEnd::Topple) {
            self.topple(bi);
        }
        self.falling[bi].closing = true;
    }

    /// The storeys above the front of block `bi` go to Rapier as one body, with the block's speed and spin.
    fn topple(&mut self, bi: usize) {
        let vm = self.vm;
        let ks = self.falling[bi].intact_above();
        if ks.is_empty() {
            return;
        }
        let f = &self.falling[bi];
        let first = &f.parts[ks[0]];
        let (sx, sz) = (first.size.x, first.size.z);
        let sy: i32 = ks.iter().map(|&k| f.parts[k].size.y).sum();
        let mut vol = vec![0u8; 2 * (sx * sy * sz) as usize];
        let mut y0 = 0;
        for &k in &ks {
            let p = &f.parts[k];
            for z in 0..sz {
                for y in 0..p.size.y {
                    for x in 0..sx {
                        let i = 2 * (x + sx * (y + p.size.y * z)) as usize;
                        let o = 2 * (x + sx * (y0 + y + sy * z)) as usize;
                        vol[o] = p.vol[i];
                        vol[o + 1] = p.vol[i + 1];
                    }
                }
            }
            y0 += p.size.y;
        }
        // The body's centre: the lowest storey's centre moved up by half the stack less half its own height, turned.
        let (pos, rot) = (first.pos, first.rot);
        let up = rot * Vec3::Y * ((sy - first.size.y) as f32 * 0.5 * vm);
        let at = pos + up;
        let (vel, ang) = f.velocity_at(at);
        self.spawn_vol(vol, IVec3::new(sx, sy, sz), at, rot, vel, ang);
        for &k in &ks {
            self.falling[bi].parts[k].gone = true;
        }
    }

    /// A volume of `size` voxels as a Rapier piece set down and broken by the rules of P3.
    fn spawn_vol(&mut self, vol: Vec<u8>, size: IVec3, pos: Vec3, rot: Quat, vel: Vec3, ang: Vec3) -> Option<usize> {
        let vm = self.vm;
        let occ: Vec<bool> = vol.chunks_exact(2).map(|q| self.solid[q[0] as usize]).collect();
        if !occ.iter().any(|&o| o) {
            return None;
        }
        let (boxes, _) = collapse::part_boxes(&occ, size, self.col.cfg.max_boxes);
        let sv = size.as_vec3();
        let boxes: Vec<(Vec3, Vec3)> = boxes.iter().map(|&(a, c)| (((a + c).as_vec3() * 0.5 - sv * 0.5) * vm, (c - a).as_vec3() * 0.5 * vm)).collect();
        let mut seen = [0u32; 256];
        let mut wt = 0.0;
        for q in vol.chunks_exact(2) {
            if self.solid[q[0] as usize] {
                seen[q[0] as usize] += 1;
                wt += self.col.params.weight[q[0] as usize];
            }
        }
        let mat = (0..256).max_by_key(|&m| seen[m]).unwrap_or(0) as u8;
        let kg = wt * self.phys.cfg.kg_per_weight;
        let i = self.phys.spawn_piece(pos, rot, &boxes, sv * 0.5 * vm, kg, mat, vel, None);
        self.phys.set_angvel(i, ang);
        let p = &mut self.phys.pieces[i];
        p.vol = Some(vol);
        p.world = true;
        self.stats.births += 1;
        Some(i)
    }

    /// The heap of block `bi` is in: the intact storeys on top go to Rapier as pieces, the block goes, its zone is
    /// analysed again.
    fn block_hand_over(&mut self, _map: &mut VoxelMap, bi: usize) {
        for k in self.falling[bi].intact_above() {
            let f = &self.falling[bi];
            let p = &f.parts[k];
            let (vel, ang) = f.velocity_at(p.pos);
            let (vol, size, pos, rot) = (p.vol.clone(), p.size, p.pos, p.rot);
            self.spawn_vol(vol, size, pos, rot, vel, ang);
            self.falling[bi].parts[k].gone = true;
        }
        let f = self.falling.swap_remove(bi);
        // The zone keeps the storeys still standing; the rest of it is rubble now, with no storeys of its own.
        let m = f.standing();
        let s = &mut self.col.zones.list[f.zone];
        if m >= 1 {
            s.zone.slabs.truncate(m + 1);
            s.c0.truncate(m);
        } else {
            // Nothing of it stands: what is there is rubble, its analysis is the flood alone (as the heaps of P3).
            s.zone.slabs.clear();
            s.c0.clear();
            s.rubble = true;
        }
        self.release(f.zone);
    }

    /// Pours the blocks' rubble, oldest first, at most `pour_per_step` voxels a step.
    fn pour_some(&mut self, map: &mut VoxelMap) {
        let mut budget = self.storeys.pour_per_step;
        while budget > 0 {
            let Some((c, mut mats, r, zi)) = self.pours.pop_front() else { break };
            if mats.len() > budget {
                let rest = mats.split_off(budget);
                self.pours.push_front((c, rest, r, zi));
            }
            budget -= mats.len();
            let t0 = Instant::now();
            self.pour_r(&mut map.world, c, &mats, r);
            self.edit_ms += t0.elapsed().as_secs_f64() * 1000.0;
        }
    }

    /// Step 2: the births, oldest first, while the step's edits stay `commit_reserve_ms` under the cap; one that waited
    /// `birth_late_s` goes anyway (one a step). Each waits up to `birth_wait_steps` for the tiles under its box.
    fn give_births(&mut self, map: &mut VoxelMap) {
        let vm = self.vm;
        let (room, late_s, wait) = {
            let c = &self.col.cfg;
            (f64::from(c.edit_cap_ms - c.commit_reserve_ms), c.birth_late_s, c.birth_wait_steps)
        };
        let mut born = 0;
        while let Some(q) = self.col.births.front_mut() {
            let late = self.col.t - q.since > late_s;
            if (if self.wall_clock { self.edit_ms } else { 0.0 }) >= room && !(late && born == 0) {
                break;
            }
            let (lo_m, hi_m) = (q.recipe.lo.as_vec3() * vm, (q.recipe.lo + q.recipe.size).as_vec3() * vm);
            if q.waited < wait && !self.phys.tiles_ready(lo_m, hi_m) {
                self.phys.want_box(lo_m, hi_m);
                q.waited += 1;
                break;
            }
            let Some(Queued { recipe: r, .. }) = self.col.births.pop_front() else { break };
            let t0 = Instant::now();
            let b = collapse::take_piece(&mut map.world, &mut self.col.zones, &r, &self.col.params.weight, self.col.t);
            if b.count == 0 {
                continue;
            }
            self.phys.note_box(b.lo, b.hi);
            let size = r.size.as_vec3();
            let boxes: Vec<(Vec3, Vec3)> =
                r.boxes.iter().map(|&(a, c)| (((a + c).as_vec3() * 0.5 - size * 0.5) * vm, (c - a).as_vec3() * 0.5 * vm)).collect();
            let pos = (r.lo.as_vec3() + size * 0.5) * vm;
            let kg = b.weight * self.phys.cfg.kg_per_weight;
            let birth = Some((b.lo.as_vec3() * vm, b.hi.as_vec3() * vm));
            let i = self.phys.spawn_piece(pos, Quat::IDENTITY, &boxes, size * 0.5 * vm, kg, b.mat, Vec3::ZERO, birth);
            self.phys.pieces[i].vol = Some(b.bytes);
            self.edit_ms += t0.elapsed().as_secs_f64() * 1000.0;
            self.stats.births += 1;
            born += 1;
        }
    }

    /// Step 3: the physics, with the natural ground's top as its safety net.
    fn step_physics(&mut self, world: &VoxelWorld, dt: f32) -> StepRec {
        let vm = self.vm;
        let [nx, _, nz] = world.dims();
        let ground = |x: f32, z: f32| {
            let (ix, iz) = ((x / vm).floor() as i64, (z / vm).floor() as i64);
            if ix < 0 || iz < 0 || ix >= nx as i64 || iz >= nz as i64 {
                return f32::MAX;
            }
            natural_top(world, ix as usize, iz as usize) as f32 * vm
        };
        let rec = self.phys.update(world, dt.min(0.1), self.now, &ground);
        if rec.steps > 0 {
            self.stats.worst_phys_ms = self.stats.worst_phys_ms.max(rec.step_ms / f64::from(rec.steps));
        }
        rec
    }

    /// Step 4: the regulator, the impacts (craters and breaks), the set-downs and their hand-over.
    fn settle(&mut self, map: &mut VoxelMap, rec: &StepRec) {
        let cc = self.col.cfg.clone();
        let now = self.now;
        let room = f64::from(cc.edit_cap_ms - cc.commit_reserve_ms);
        // The regulator (section 10): the mean ms of the last 10 physics steps.
        let stepped = rec.steps > 0;
        if stepped {
            self.step_ms.push_back(rec.step_ms / f64::from(rec.steps));
            if self.step_ms.len() > 10 {
                self.step_ms.pop_front();
            }
        }
        let mean = if self.wall_clock { self.step_ms.iter().sum::<f64>() / self.step_ms.len().max(1) as f64 } else { 0.0 };
        let mut force = 0;
        if mean > cc.regulator_ms && stepped {
            force = cc.regulator_set_downs;
            if now - self.last_reg > 1.0 {
                self.min_block = (self.min_block * 2).min(cc.collapse_block * 16);
                self.last_reg = now;
                self.stats.regulated += 1;
            }
        } else if mean < cc.regulator_ms * 0.5 && self.min_block > cc.collapse_block && now - self.last_reg > 2.0 {
            self.min_block = (self.min_block / 2).max(cc.collapse_block);
            self.last_reg = now;
        }
        self.impacts(map, &cc, room);
        self.start_set_downs(map, &cc, force);
        self.write_set_downs(map, &cc, room);
        self.hand_over(&cc);
    }

    /// The impacts (section 8): a crater where a heavy piece hits the world, then the break near the point.
    fn impacts(&mut self, map: &mut VoxelMap, cc: &CollapseCfg, room: f64) {
        let vm = self.vm;
        let mut seen = HashSet::new();
        for imp in std::mem::take(&mut self.phys.impacts) {
            if !seen.insert(imp.id) {
                continue;
            }
            self.stats.impacts += 1;
            self.stats.last_impact_t = Some(self.now);
            let Some(i) = self.phys.index_of(imp.id) else { continue };
            if imp.on_tile {
                self.impact_load(&imp, i);
            }
            if self.phys.pieces[i].fixed {
                continue;
            }
            if self.spent_ms() >= room {
                self.stats.dropped += 1;
                continue;
            }
            let Some(vol) = self.phys.pieces[i].vol.clone() else { continue };
            let t0 = Instant::now();
            let n = settle::count(&vol, &self.solid);
            if imp.on_tile && n >= cc.crater_min && imp.v > cc.crater_v {
                let r_m = (cc.collapse_impact * (n as f32 * vm.powi(3)).cbrt() * imp.v / 7.0).min(cc.crater_max_m);
                let c = imp.at / vm;
                he_sphere(&mut map.world, &map.props, &self.damage, c, r_m / vm, self.crater_k, &mut self.crater_gone);
                self.crater_gone.clear();
                let r = Vec3::splat(r_m / vm + 1.0);
                self.phys.note_box((c - r).floor().as_ivec3(), (c + r).ceil().as_ivec3());
                self.puffs.push(imp.at);
                self.stats.craters += 1;
            }
            let p = &self.phys.pieces[i];
            let size = (p.half * 2.0 / vm).round().as_ivec3().max(IVec3::ONE);
            let mut side = settle::block_side(cc.collapse_chunk, imp.v, cc.break_side_min, cc.break_side_max);
            if self.bend[p.mat as usize] {
                side *= 2;
            }
            // A block of a break breaks again only if it is more than twice the side it was broken with.
            if p.broken == 0 || size.max_element() > 2 * p.broken {
                self.break_piece(map, cc, i, &vol, size, side, imp.at, imp.v);
            }
            self.edit_ms += t0.elapsed().as_secs_f64() * 1000.0;
        }
    }

    /// An impact of piece i on the world over a zone with storeys leaves a load on it for `impact_load_s`, and the zone
    /// is analysed at once (design/collapse-progressive.md section 5).
    fn impact_load(&mut self, imp: &super::physics::Impact, i: usize) {
        let vm = self.vm;
        let at = (imp.at / vm).floor().as_ivec3();
        let Some(zi) = self.col.zones.at(at.x, at.z) else { return };
        let t = self.col.t;
        let s = &self.col.zones.list[zi];
        if !self.col.cfg.storey_cut || s.held || s.rubble || s.zone.slabs.len() < 3 {
            return;
        }
        let Some(vol) = self.phys.pieces[i].vol.as_ref() else { return };
        let wt: f32 = vol.chunks_exact(2).map(|q| self.col.params.weight[q[0] as usize]).sum();
        let pc = &self.phys.cfg;
        let w = crate::world::storeys::impact_weight(wt * pc.kg_per_weight, imp.v, self.storeys.impact_tc_s, pc.gravity, pc.kg_per_weight);
        let until = t + self.storeys.impact_load_s;
        let s = &mut self.col.zones.list[zi];
        s.impact.retain(|l| l.2 > t);
        s.impact.push((at, w, until));
        s.due = Due::Now;
        s.marked_at = t;
        self.stats.impact_loads += 1;
    }

    /// Breaks piece i, hit at `at_m` (metres) at `v` m/s, into blocks of `side` voxels near the point, the rest whole,
    /// and rubble.
    #[allow(clippy::too_many_arguments)]
    fn break_piece(&mut self, map: &mut VoxelMap, cc: &CollapseCfg, i: usize, vol: &[u8], size: IVec3, side: i32, at_m: Vec3, v: f32) {
        let vm = self.vm;
        let (pos, rot) = self.phys.pose(i);
        let at = rot.inverse() * (at_m - pos) / vm + size.as_vec3() * 0.5;
        self.seed += 1;
        let bc = BreakCfg {
            side,
            radius: (cc.break_r_s * v).max(cc.break_r_min_m) / vm,
            max_blocks: cc.break_blocks,
            frac: cc.collapse_frac,
            min_block: self.min_block,
            seed: cc.creak_seed ^ self.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        };
        let b = settle::break_at(vol, size, at, &bc, &self.col.params.weight, &self.solid);
        if b.blocks.is_empty() && b.rubble.is_empty() {
            return;
        }
        let motion = self.phys.motion(i);
        let parent = self.phys.pieces[i].broken;
        self.phys.remove_piece(i);
        self.family += 1;
        let fam = self.family;
        // The awake cap: beyond it a block is rubble.
        let room_pieces = cc.awake_cap.saturating_sub(self.phys.awake());
        let mut rubble = b.rubble;
        for (k, blk) in b.blocks.into_iter().enumerate() {
            if k >= room_pieces {
                self.stats.capped += 1;
                rubble.extend(blk.bytes.chunks_exact(2).filter(|q| self.solid[q[0] as usize]).map(|q| q[0]));
                continue;
            }
            let j = self.spawn_block(blk, size, pos, rot, motion, cc.max_boxes);
            self.phys.pieces[j].broken = side;
            self.phys.set_kin(j, fam, cc.kin_steps);
        }
        if let Some(r) = b.rest {
            let j = self.spawn_block(r, size, pos, rot, motion, cc.max_boxes);
            self.phys.pieces[j].broken = parent;
            self.phys.set_kin(j, fam, cc.kin_steps);
        }
        let rm: Vec<u8> = rubble.iter().map(|&m| self.rubble_of(m)).collect();
        self.pour(&mut map.world, (at_m / vm).floor().as_ivec3(), &rm);
        self.puffs.push(at_m);
        self.stats.breaks += 1;
    }

    /// A block of a broken piece as a piece of its own: its boxes, the parent's pose moved to the block's centre, the
    /// velocity of that point and the parent's spin.
    fn spawn_block(&mut self, blk: settle::Block, psize: IVec3, pos: Vec3, rot: Quat, motion: (Vec3, Vec3, Vec3), max_boxes: usize) -> usize {
        let vm = self.vm;
        let occ: Vec<bool> = blk.bytes.chunks_exact(2).map(|q| self.solid[q[0] as usize]).collect();
        let (boxes, _) = collapse::part_boxes(&occ, blk.size, max_boxes);
        let size = blk.size.as_vec3();
        let boxes: Vec<(Vec3, Vec3)> = boxes.iter().map(|&(a, c)| (((a + c).as_vec3() * 0.5 - size * 0.5) * vm, (c - a).as_vec3() * 0.5 * vm)).collect();
        let local = blk.lo.as_vec3() + size * 0.5 - psize.as_vec3() * 0.5;
        let at = pos + rot * (local * vm);
        let (lin, ang, com) = motion;
        let kg = blk.weight * self.phys.cfg.kg_per_weight;
        let i = self.phys.spawn_piece(at, rot, &boxes, size * 0.5 * vm, kg, blk.mat, lin + ang.cross(at - com), None);
        self.phys.set_angvel(i, ang);
        let p = &mut self.phys.pieces[i];
        p.vol = Some(blk.bytes);
        p.world = true;
        i
    }

    /// The set-downs to start (section 9): asleep, awake longer than `max_life_s`, or the oldest awake for the
    /// regulator. A tiny piece is poured as rubble where it lies instead.
    fn start_set_downs(&mut self, map: &mut VoxelMap, cc: &CollapseCfg, force: usize) {
        let vm = self.vm;
        let mut start: Vec<(usize, bool)> = Vec::new();
        for (i, p) in self.phys.pieces.iter().enumerate() {
            if !p.world || p.fixed || p.vol.is_none() {
                continue;
            }
            let asleep = self.phys.sleeping(i);
            if asleep || p.awake_s > cc.max_life_s {
                start.push((i, !asleep));
            }
        }
        if force > 0 {
            let mut awake: Vec<(usize, f32)> = self
                .phys
                .pieces
                .iter()
                .enumerate()
                .filter(|(i, p)| p.world && !p.fixed && p.vol.is_some() && !start.iter().any(|s| s.0 == *i))
                .map(|(i, p)| (i, p.awake_s))
                .collect();
            awake.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (i, _) in awake.into_iter().take(force) {
                start.push((i, true));
            }
        }
        // Highest index first, so a swap-remove only moves a piece already passed.
        start.sort_by_key(|s| std::cmp::Reverse(s.0));
        let mut tiny = Vec::new();
        start.retain(|&(i, _)| {
            let small = self.phys.pieces[i].vol.as_ref().is_some_and(|v| settle::count(v, &self.solid) < cc.pour_below);
            if small {
                tiny.push(i);
            }
            !small
        });
        for i in tiny {
            let t0 = Instant::now();
            let (pos, _) = self.phys.pose(i);
            let p = self.phys.remove_piece(i);
            // The last piece took index i.
            let moved = self.phys.pieces.len();
            for s in start.iter_mut() {
                if s.0 == moved {
                    s.0 = i;
                }
            }
            let rm: Vec<u8> =
                p.vol.unwrap_or_default().chunks_exact(2).filter(|q| self.solid[q[0] as usize]).map(|q| self.rubble_of(q[0])).collect();
            self.pour(&mut map.world, (pos / vm).floor().as_ivec3() + IVec3::Y * 2, &rm);
            self.stats.tiny += 1;
            self.stats.last_down_t = Some(self.now);
            self.edit_ms += t0.elapsed().as_secs_f64() * 1000.0;
        }
        for (i, forced) in start {
            let (pos, rot) = self.phys.pose(i);
            let p = &self.phys.pieces[i];
            let size = (p.half * 2.0 / vm).round().as_ivec3().max(IVec3::ONE);
            let sd = SetDown::new(p.id, pos, rot, size, p.vol.clone().unwrap_or_default(), vm, self.now, forced);
            self.col.zones.claim(sd.lo, sd.hi);
            self.phys.set_fixed(i);
            self.stats.forced += u32::from(forced);
            self.downs.push(sd);
        }
    }

    /// The slices, oldest first, `set_down_samples` a step, under the cap (one that waited `birth_late_s` goes
    /// anyway). A set-down written whole pours what it crushed and takes the tiles' copy mark.
    fn write_set_downs(&mut self, map: &mut VoxelMap, cc: &CollapseCfg, room: f64) {
        let vm = self.vm;
        let tile = self.tile();
        let mut budget = cc.set_down_samples;
        for k in 0..self.downs.len() {
            if budget == 0 {
                break;
            }
            if self.downs[k].written_whole() {
                continue;
            }
            if self.spent_ms() >= room && self.now - self.downs[k].t0 <= cc.birth_late_s {
                break;
            }
            let t0 = Instant::now();
            let (used, _) = settle::set_down_slice(&mut map.world, &mut self.downs[k], vm, budget, &mut self.col.zones, tile);
            budget = budget.saturating_sub(used.max(1));
            if self.downs[k].written_whole() {
                // The crushed voxels are poured as rubble from the piece's centre.
                let rm: Vec<u8> = self.downs[k].crushed.iter().map(|&m| self.rubble_of(m)).collect();
                let (c, top) = {
                    let s = &self.downs[k];
                    ((s.pos / vm).floor().as_ivec3(), s.hi.y)
                };
                self.pour(&mut map.world, IVec3::new(c.x, top, c.z), &rm);
                self.downs[k].mark = Some((self.phys.copy_mark(), self.now));
            }
            self.edit_ms += t0.elapsed().as_secs_f64() * 1000.0;
        }
    }

    /// A piece written whole goes once the tiles over its box are built from copies taken after (the second hand-over
    /// rule), or after `hold_wait_s`.
    fn hand_over(&mut self, cc: &CollapseCfg) {
        let vm = self.vm;
        let mut k = 0;
        while k < self.downs.len() {
            let s = &self.downs[k];
            if let Some((mark, t)) = s.mark {
                let held = self.phys.held((s.lo - IVec3::Y * s.drop).as_vec3() * vm, s.hi.as_vec3() * vm, mark);
                if held || self.now - t > cc.hold_wait_s {
                    self.stats.held_late += u32::from(!held);
                    let s = self.downs.swap_remove(k);
                    if let Some(i) = self.phys.index_of(s.piece) {
                        self.phys.remove_piece(i);
                    }
                    self.stats.set_downs += 1;
                    self.stats.last_down_t = Some(self.now);
                    continue;
                }
            }
            k += 1;
        }
    }
}

/// The top of column (x, z)'s natural voxels (ground, rock; not water, not buildings or rubble), voxels: the physics'
/// safety net is under it.
pub fn natural_top(world: &VoxelWorld, x: usize, z: usize) -> i32 {
    let nx = world.dims()[0];
    let top = i32::from(world.heights()[x + nx * z]);
    (0..top).rev().find(|&y| world.kind(world.get(x as i32, y, z as i32).0) == VoxelKind::Natural).map_or(0, |y| y + 1)
}

// ---- The scripted cuts and the automatic checks (S4-SOLVER.md section 11) ----------------------------------------------

/// The automatic collapse run, `[collapse_run]` (`--collapse <folder>`): the cuts, when, the camera, the screenshots.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CollapseRunCfg {
    /// Seconds after the start the cuts are made (the screenshot before is half a second earlier).
    pub cut_after_s: f32,
    /// Seconds after the falling block starts of the screenshot of the fall (the block halfway), and the most it waits
    /// for a block after the cuts before taking it anyway.
    pub fall_shot_s: f32,
    /// See `fall_shot_s`.
    pub fall_wait_s: f32,
    /// Seconds with nothing moving before the run counts as over, and the most it waits after the cuts.
    pub quiet_s: f32,
    /// See `quiet_s`.
    pub timeout_s: f32,
    /// The zone the camera looks at, its distance (metres) and its yaw (degrees).
    pub focus_zone: String,
    /// See `focus_zone`.
    pub cam_dist_m: f32,
    /// See `focus_zone`.
    pub cam_yaw_deg: f32,
    /// The fall checks' bounds (design/collapse-progressive.md section 8.2), in heights H of the focus zone: the
    /// rubble within `spread_k` H of its footprint, at least `spread_share` of it ...
    pub spread_k: f32,
    /// See `spread_k`.
    pub spread_share: f32,
    /// ... the rubble's centroid within `offset_k` H of the footprint's centre (`offset_side_k` H and toward the cut for
    /// a case cut on one side), and the top's drift within the same ...
    pub offset_k: f32,
    /// See `offset_k`.
    pub offset_side_k: f32,
    /// ... the heap on the footprint between `heap_min_k` and `heap_max_k` H high ...
    pub heap_min_k: f32,
    /// See `heap_min_k`.
    pub heap_max_k: f32,
    /// ... and the fall's time between `fall_t_min` and `fall_t_max` times the free fall of its top through its drop.
    pub fall_t_min: f32,
    /// See `fall_t_min`.
    pub fall_t_max: f32,
    /// The cases (section 8.1), each on a fresh map: `--collapse` runs them one after the other, `--case` one.
    pub case: Vec<RunCase>,
}

/// The effects run, `[fx_run]` (`--fx <folder>`, P6): when it starts, the camera, the shells, the screenshots.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FxRunCfg {
    /// Seconds after the start it looks for the bank (the map drawn, the camera settled).
    pub start_s: f32,
    /// The camera's distance (metres) and yaw (degrees).
    pub cam_dist_m: f32,
    /// See `cam_dist_m`.
    pub cam_yaw_deg: f32,
    /// The zone whose first leg takes the incendiaries, and how far apart (metres) the two land.
    pub tower_zone: String,
    /// See `tower_zone`.
    pub second_m: f32,
    /// The shells' speed, m/s.
    pub shell_speed: f32,
    /// Seconds after the shell of the screenshot of its blast, and of the crater flooded.
    pub blast_shot_s: f32,
    /// See `blast_shot_s`.
    pub water_shot_s: f32,
    /// Seconds after the shell of the screenshot of the high explosive's dust ring (V4c).
    pub ring_shot_s: f32,
    /// Seconds after the shell into the river: its column of spray up (js waterSplash).
    pub splash_shot_s: f32,
    /// Seconds after the incendiaries of the screenshot of the fire, and of what it burnt.
    pub fire_shot_s: f32,
    /// See `fire_shot_s`.
    pub burnt_shot_s: f32,
    /// The world it plays on, so its checks never depend on chance (0: the usual one, a new one each run).
    pub seed: u64,
}

/// A case of the collapse run (design/collapse-progressive.md section 8.1): its cuts, all at once, and whether the focus
/// zone is cut on one side only (its rubble then lies toward the cut).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RunCase {
    /// Its name (`--case <name>`, the screenshots' names).
    pub name: String,
    /// See the struct.
    #[serde(default)]
    pub side: bool,
    /// The cuts.
    pub cut: Vec<Cut>,
}

/// A scripted cut: every voxel of a band `band_m` (metres above the zone's base) of the zone named `zone` is taken
/// out, in the whole footprint or in `xz_m` (x0, z0, x1, z1 metres from the zone's corner). The spike's `[[cuts.cut]]`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Cut {
    /// The zone's name.
    pub zone: String,
    /// From and to, metres above the zone's base.
    pub band_m: [f32; 2],
    /// The part of the footprint, metres from the zone's low corner; `None` for all of it.
    #[serde(default)]
    pub xz_m: Option<[f32; 4]>,
}

/// Applies a cut (the edits are logged, so the solver sees them); returns the solid voxels it took out, `None` when no
/// zone has that name.
pub fn cut(map: &mut VoxelMap, c: &Cut) -> Option<usize> {
    let vm = map.voxel_m;
    let z = map.zones.iter().find(|z| z.name == c.zone)?.clone();
    let v = |m: f32| (m / vm).round() as i32;
    let (y0, y1) = (z.base + v(c.band_m[0]), z.base + v(c.band_m[1]));
    let (lo, hi) = match c.xz_m {
        Some([x0, z0, x1, z1]) => ([z.lo[0] + v(x0), y0, z.lo[2] + v(z0)], [z.lo[0] + v(x1), y1, z.lo[2] + v(z1)]),
        None => ([z.lo[0], y0, z.lo[2]], [z.hi[0], y1, z.hi[2]]),
    };
    let mut n = 0;
    for zz in lo[2]..hi[2] {
        for yy in lo[1]..hi[1] {
            for xx in lo[0]..hi[0] {
                n += usize::from(map.world.is_solid(map.world.get(xx, yy, zz).0));
            }
        }
    }
    map.world.fill_box(lo, hi, 0).ok()?;
    Some(n)
}

/// What a collapse run is measured against, taken before its cuts and shots.
#[derive(Clone, Debug, PartialEq)]
pub struct Before {
    /// The box counted (voxels): the hit zones grown by `margin`.
    pub lo: IVec3,
    /// See `lo`.
    pub hi: IVec3,
    /// Built voxels in the box.
    pub all: usize,
    /// Built voxels of the hit zones (in their own columns).
    pub zones: usize,
    /// Built voxels in each column of the box, x first: the fall checks tell the rubble from what was there.
    pub cols: Vec<u16>,
}

/// Counts the built voxels of the zones named in `hit` before a run; the box round them is grown by `margin_m`.
pub fn before(map: &VoxelMap, hit: &[&str], margin_m: f32) -> Before {
    let w = &map.world;
    let [nx, ny, nz] = w.dims().map(|d| d as i32);
    let g = (margin_m / map.voxel_m).round() as i32;
    let (mut lo, mut hi) = (IVec3::MAX, IVec3::MIN);
    let mut zones = 0;
    for z in map.zones.iter().filter(|z| hit.contains(&z.name.as_str())) {
        lo = lo.min(IVec3::new(z.lo[0] - g, 0, z.lo[2] - g));
        hi = hi.max(IVec3::new(z.hi[0] + g, ny, z.hi[2] + g));
        zones += built_in(w, IVec3::from(z.lo), IVec3::from(z.hi));
    }
    let (lo, hi) = (lo.max(IVec3::ZERO), hi.min(IVec3::new(nx, ny, nz)));
    let sx = (hi.x - lo.x).max(0) as usize;
    let mut cols = vec![0u16; sx * (hi.z - lo.z).max(0) as usize];
    for z in lo.z..hi.z {
        for x in lo.x..hi.x {
            let n = (lo.y..hi.y).filter(|&y| w.is_built(w.get(x, y, z).0)).count();
            cols[(x - lo.x) as usize + sx * (z - lo.z) as usize] = n as u16;
        }
    }
    let all = cols.iter().map(|&n| usize::from(n)).sum();
    Before { lo, hi, all, zones, cols }
}

/// Built voxels in [lo, hi).
pub fn built_in(w: &VoxelWorld, lo: IVec3, hi: IVec3) -> usize {
    let mut n = 0;
    for z in lo.z..hi.z {
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                n += usize::from(w.is_built(w.get(x, y, z).0));
            }
        }
    }
    n
}

/// The checks of S4-SOLVER.md section 11 at the end of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct Checks {
    /// Zones touched (voxels taken out or added), and those with voxels left floating, with how many.
    pub touched: usize,
    /// See `touched`.
    pub floating: Vec<(String, u32)>,
    /// Built voxels of the hit zones still in the world (where they were or as rubble near), share of those not cut.
    pub kept: f64,
    /// Built voxels lost from the box.
    pub lost: usize,
    /// Pieces, births and set-downs alive.
    pub live: usize,
    /// Seconds from the last impact to the last piece taken out (0 with none).
    pub after_s: f32,
}

impl Checks {
    /// The run passes: nothing floating, at least 70 % conserved, nothing alive, the last set-down within 20 s.
    pub fn pass(&self) -> bool {
        self.floating.is_empty() && self.kept >= 0.7 && self.live == 0 && self.after_s <= 20.0
    }

    /// One line in Italian for the console and the plan's Stato.
    pub fn line(&self) -> String {
        let ok = |b: bool| if b { "sì" } else { "NO" };
        format!(
            "voxel sospesi in {} zone su {} toccate {:?} -> {}; conservazione {:.1} % ({} voxel costruiti persi) -> {}; pezzi vivi {} -> {}; ultima posa {:.1} s dopo l'ultimo urto -> {}",
            self.floating.len(),
            self.touched,
            self.floating,
            ok(self.floating.is_empty()),
            self.kept * 100.0,
            self.lost,
            ok(self.kept >= 0.7),
            self.live,
            ok(self.live == 0),
            self.after_s,
            ok(self.after_s <= 20.0)
        )
    }
}

/// The fall checks of design/collapse-progressive.md section 8.2 on one zone at the end of a case of the run.
#[derive(Clone, Debug, PartialEq)]
pub struct FallChecks {
    /// The zone's height before its cut, metres: the checks' bounds are shares of it.
    pub h_m: f32,
    /// Share of the zone's built voxels still in the world that lie within `spread_k` H of its footprint, and the
    /// least it may be.
    pub spread: f32,
    /// See `spread`.
    pub spread_min: f32,
    /// The horizontal distance of their centroid from the footprint's centre, metres, and the most it may be.
    pub offset_m: f32,
    /// See `offset_m`.
    pub offset_max_m: f32,
    /// The centroid lies toward the cut (a case cut on one side; within the straight bound any way will do).
    pub toward_cut: bool,
    /// The highest built column on the footprint above the zone's base, metres, and its bounds.
    pub heap_m: f32,
    /// See `heap_m`.
    pub heap_lim_m: [f32; 2],
    /// The zone's falling blocks; the most lean, degrees, and its bound; one toppled.
    pub blocks: usize,
    /// See `blocks`.
    pub theta_deg: f32,
    /// See `blocks`.
    pub theta_max_deg: f32,
    /// See `blocks`.
    pub toppled: bool,
    /// The farthest the top went sideways, metres (its bound is `offset_max_m`).
    pub drift_m: f32,
    /// The first block's storeys crushed in time order (`3v 2v 1^`), and whether they went down from the top then up
    /// from the bottom with none skipped ([`crush_order_ok`]).
    pub order: String,
    /// See `order`.
    pub order_ok: bool,
    /// The first block's time over the free fall of its top through its drop, and its bounds.
    pub time_k: f32,
    /// See `time_k`.
    pub time_lim: [f32; 2],
    /// Rapier pieces taller than a storey born from the zone while it fell.
    pub tall_pieces: u32,
}

impl FallChecks {
    /// Every check passes, and a block fell.
    pub fn pass(&self) -> bool {
        let within = |v: f32, l: [f32; 2]| v >= l[0] && v <= l[1];
        self.blocks > 0
            && self.spread >= self.spread_min
            && self.offset_m <= self.offset_max_m
            && self.toward_cut
            && within(self.heap_m, self.heap_lim_m)
            && self.theta_deg <= self.theta_max_deg
            && !self.toppled
            && self.drift_m <= self.offset_max_m
            && self.order_ok
            && within(self.time_k, self.time_lim)
            && self.tall_pieces == 0
    }

    /// One line in Italian for the console and the plan's Stato.
    pub fn line(&self) -> String {
        let ok = |b: bool| if b { "sì" } else { "NO" };
        let within = |v: f32, l: [f32; 2]| v >= l[0] && v <= l[1];
        format!(
            "H {:.1} m, blocchi {}; dispersione {:.0} % (min {:.0} %) -> {}; baricentro a {:.1} m (max {:.1}){} -> {}; cumulo {:.1} m ({:.1}-{:.1}) -> {}; inclinazione {:.1} gradi (max {:.0}){} -> {}; cima spostata {:.1} m -> {}; ordine [{}] -> {}; tempo {:.2} volte la caduta libera ({:.1}-{:.1}) -> {}; pezzi alti {} -> {}",
            self.h_m,
            self.blocks,
            self.spread * 100.0,
            self.spread_min * 100.0,
            ok(self.spread >= self.spread_min),
            self.offset_m,
            self.offset_max_m,
            if self.toward_cut { "" } else { ", non verso il taglio" },
            ok(self.offset_m <= self.offset_max_m && self.toward_cut),
            self.heap_m,
            self.heap_lim_m[0],
            self.heap_lim_m[1],
            ok(within(self.heap_m, self.heap_lim_m)),
            self.theta_deg,
            self.theta_max_deg,
            if self.toppled { ", ribaltato" } else { "" },
            ok(self.theta_deg <= self.theta_max_deg && !self.toppled),
            self.drift_m,
            ok(self.drift_m <= self.offset_max_m),
            self.order,
            ok(self.order_ok),
            self.time_k,
            self.time_lim[0],
            self.time_lim[1],
            ok(within(self.time_k, self.time_lim)),
            self.tall_pieces,
            ok(self.tall_pieces == 0)
        )
    }
}

/// The storeys a block crushed, in time order, went down from the top then up from the bottom, none skipped
/// (design/collapse-progressive.md section 8.2, «ordine»).
///
/// ```
/// use rustline::{systems::destruction::crush_order_ok, world::storeys::Crush::{Down, Up}};
/// assert!(crush_order_ok(&[(0.1, 5, Down), (0.3, 4, Down), (0.6, 7, Up), (0.8, 8, Up)]));
/// assert!(!crush_order_ok(&[(0.1, 5, Down), (0.3, 3, Down)]), "storey 4 skipped");
/// assert!(!crush_order_ok(&[(0.1, 7, Up), (0.3, 4, Down)]), "down after up");
/// ```
pub fn crush_order_ok(crushed: &[(f32, usize, Crush)]) -> bool {
    let downs = crushed.iter().position(|c| c.2 == Crush::Up).unwrap_or(crushed.len());
    let (d, u) = crushed.split_at(downs);
    !u.iter().any(|c| c.2 == Crush::Down) && d.windows(2).all(|p| p[1].1 + 1 == p[0].1) && u.windows(2).all(|p| p[0].1 + 1 == p[1].1)
}

/// The fall checks of the zone named `zone` after the case `case` of the run, against `b` taken before its cuts. The
/// zone's rubble is what its own columns hold, plus what the columns round it gained, in the columns nearer to it
/// than to any other zone (a neighbour's own fall is not counted).
pub fn fall_checks(map: &VoxelMap, d: &Destruction, b: &Before, case: &RunCase, r: &CollapseRunCfg, zone: &str) -> Option<FallChecks> {
    let (w, vm) = (&map.world, map.voxel_m);
    let z = map.zones.iter().find(|z| z.name == zone)?;
    let h = (z.hi[1] - z.base) as f32 * vm;
    let dist = |lo: [i32; 3], hi: [i32; 3], x: i32, y: i32| {
        let dx = (lo[0] - x).max(x - (hi[0] - 1)).max(0);
        let dz = (lo[2] - y).max(y - (hi[2] - 1)).max(0);
        dx.max(dz)
    };
    let others: Vec<([i32; 3], [i32; 3])> = map.zones.iter().filter(|o| o.name != zone).map(|o| (o.lo, o.hi)).collect();
    let sp = (r.spread_k * h / vm).round() as i32;
    let sx = (b.hi.x - b.lo.x) as usize;
    let (mut total, mut inside, mut cx, mut cz) = (0f64, 0f64, 0f64, 0f64);
    let mut top = z.base;
    for zz in b.lo.z..b.hi.z {
        for x in b.lo.x..b.hi.x {
            let own = dist(z.lo, z.hi, x, zz);
            if others.iter().any(|&(lo, hi)| dist(lo, hi, x, zz) < own) {
                continue;
            }
            let (mut n, mut ytop) = (0u32, None);
            for y in b.lo.y..b.hi.y {
                if w.is_built(w.get(x, y, zz).0) {
                    n += 1;
                    ytop = Some(y);
                }
            }
            let was = u32::from(b.cols[(x - b.lo.x) as usize + sx * (zz - b.lo.z) as usize]);
            let m = if own == 0 {
                top = top.max(ytop.map_or(z.base, |y| y + 1));
                n
            } else {
                n.saturating_sub(was)
            };
            let m = f64::from(m);
            total += m;
            cx += m * (f64::from(x) + 0.5);
            cz += m * (f64::from(zz) + 0.5);
            if own <= sp {
                inside += m;
            }
        }
    }
    let total = total.max(1.0);
    let c = Vec2::new((z.lo[0] + z.hi[0]) as f32, (z.lo[2] + z.hi[2]) as f32) * 0.5;
    let o = (Vec2::new((cx / total) as f32, (cz / total) as f32) - c) * vm;
    let straight = r.offset_k * h;
    let offset_max_m = if case.side { r.offset_side_k * h } else { straight };
    let cuts: Vec<Vec2> = case
        .cut
        .iter()
        .filter(|k| k.zone == zone)
        .map(|k| match k.xz_m {
            Some([x0, z0, x1, z1]) => Vec2::new(z.lo[0] as f32 * vm + (x0 + x1) * 0.5, z.lo[2] as f32 * vm + (z0 + z1) * 0.5),
            None => c * vm,
        })
        .collect();
    let toward = if case.side && !cuts.is_empty() {
        let at = cuts.iter().copied().sum::<Vec2>() / cuts.len() as f32;
        o.length() <= straight || o.dot(at - c * vm) > 0.0
    } else {
        true
    };
    let recs: Vec<&BlockRec> = d.block_log.iter().filter(|b| d.col.zones.list[b.zone].zone.name == zone).collect();
    let first = recs.first();
    let order = first.map_or(String::new(), |b| {
        let v: Vec<String> = b.crushed.iter().map(|c| format!("{}{}", c.1, if c.2 == Crush::Down { "v" } else { "^" })).collect();
        v.join(" ")
    });
    let g = d.phys.cfg.gravity;
    let time_k = first.map_or(0.0, |b| (b.t1 - b.t0) / (2.0 * (b.top0 - b.top1).max(vm) / g).sqrt());
    Some(FallChecks {
        h_m: h,
        spread: (inside / total) as f32,
        spread_min: r.spread_share,
        offset_m: o.length(),
        offset_max_m,
        toward_cut: toward,
        heap_m: (top - z.base) as f32 * vm,
        heap_lim_m: [r.heap_min_k * h, r.heap_max_k * h],
        blocks: recs.len(),
        theta_deg: recs.iter().map(|b| b.theta_deg).fold(0.0, f32::max),
        theta_max_deg: d.storeys.tilt_max_deg,
        toppled: recs.iter().any(|b| b.end == Some(BlockEnd::Topple)),
        drift_m: recs.iter().map(|b| b.drift_m).fold(0.0, f32::max),
        order_ok: first.is_some_and(|b| crush_order_ok(&b.crushed)),
        order,
        time_k,
        time_lim: [r.fall_t_min, r.fall_t_max],
        tall_pieces: recs.iter().map(|b| b.tall_pieces).sum(),
    })
}

/// The checks after a run that cut `cut` voxels, against `b` taken before it.
pub fn checks(map: &VoxelMap, d: &Destruction, b: &Before, cut: usize) -> Checks {
    let w = &map.world;
    let lost = b.all.saturating_sub(built_in(w, b.lo, b.hi));
    let kept = (b.zones as f64 - lost as f64) / (b.zones as f64 - cut as f64).max(1.0);
    let mut floating = Vec::new();
    let mut touched = 0;
    for (zi, z) in d.col.zones.list.iter().enumerate() {
        if z.removed > 0 || z.added > 0 {
            touched += 1;
            let f = collapse::floating(w, &d.col.zones, zi);
            if f > 0 {
                floating.push((z.zone.name.clone(), f));
            }
        }
    }
    let s = &d.stats;
    let after_s = match (s.last_down_t, s.last_impact_t) {
        (Some(down), Some(imp)) => down - imp,
        _ => 0.0,
    };
    Checks { touched, floating, kept, lost, live: d.live(), after_s }
}
