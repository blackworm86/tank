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

use super::physics::{Phys, PhysCfg, StepRec};
use crate::world::{
    VoxelMap,
    brickmap::{VoxelKind, VoxelWorld},
    collapse::{self, Analysis, Collapse, CollapseCfg, Exec, Next, Part, Queued, Zones},
    damage::{DamageCfg, he_sphere, strength},
    settle::{self, BreakCfg, SetDown},
    statics::StaticsParams,
    storeys::StoreysCfg,
};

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
    /// The slowest step's edits, ms (births, breaks, craters, set-downs, rubble), and the slowest physics step, ms.
    pub worst_edit_ms: f64,
    /// See `worst_edit_ms`.
    pub worst_phys_ms: f64,
}

/// The destruction of the world: the solver, the physics, the set-downs under way, and the regulator.
#[derive(Resource)]
pub struct Destruction {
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
        let params = StaticsParams::new(&map.materials, &cc.statics_rules(), vm).with_storeys(sc);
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
            last_step: StepRec::default(),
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
        })
    }

    /// The destruction's clock, seconds.
    pub fn now(&self) -> f32 {
        self.now
    }

    /// Pieces alive, births waiting and set-downs under way: 0 when everything came to rest.
    pub fn live(&self) -> usize {
        self.phys.pieces.len() + self.col.births.len() + self.downs.len()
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
        self.give_births(map);
        let rec = self.step_physics(&map.world, dt);
        self.settle(map, &rec);
        self.stats.worst_edit_ms = self.stats.worst_edit_ms.max(self.edit_ms);
        self.last_step = rec;
    }

    /// Step 5, after the commit: the physics re-reads the tiles the step's edits touched, then the solver takes the
    /// edits, marks the zones and starts the analyses due.
    pub fn post_commit(&mut self, map: &mut VoxelMap, dt: f32) {
        let nx = map.world.dims()[0];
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

    /// Step 1: the creaks that are over fall, the analyses that finished are applied.
    fn update_collapses(&mut self, map: &mut VoxelMap) {
        for a in self.col.ripe() {
            self.stats.falls += 1;
            self.take(map, &a, Part::Statics);
        }
        for a in self.col.collect() {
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
            if self.edit_ms >= room && !(late && born == 0) {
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
        let mean = self.step_ms.iter().sum::<f64>() / self.step_ms.len().max(1) as f64;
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
            if self.phys.pieces[i].fixed {
                continue;
            }
            if self.edit_ms >= room {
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
            if self.edit_ms >= room && self.now - self.downs[k].t0 <= cc.birth_late_s {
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
    /// Seconds after the cuts of the screenshot of the fall.
    pub fall_shot_s: f32,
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
    /// The cuts, all at once.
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
    Before { lo, hi, all: built_in(w, lo, hi), zones }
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
