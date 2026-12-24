//! Paths on the height map (P4): A* over a grid of cells read from the voxel columns, for the infantry's orders.
//!
//! The JS `findPath` (js/world.js:1352-1424 @2d9cd4d, called for soldiers at js/systems/squads.js:139-141): 1 m
//! cells, 8 neighbours without cutting corners, a step up of more than `max_step_m` or down of more than
//! `max_drop_m` is a wall; a ford costs `ford_cost` more, a jump down (more than a step) `jump_cost` more; deep
//! water cannot be walked. A goal nobody can stand in moves to the nearest cell within `goal_search` cells; a goal
//! never reached gives the path to the closest cell found. A cell's height is the highest column top inside it (a
//! wall, a building, rubble), its water the deepest over the ground there.
//!
//! The path found is pulled straight wherever the straight line between two of its points crosses only allowed steps,
//! so soldiers do not walk the grid's zigzag (the JS skips a middle node within 0.6 m instead).

use std::{cell::RefCell, cmp::Ordering, collections::BinaryHeap};

use bevy::prelude::*;
use serde::Deserialize;

use crate::world::{VoxelMap, brickmap::VoxelKind};

/// The pather's rules, `[pathing]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PathCfg {
    /// Side of a cell, metres (a whole number of voxels).
    pub cell_m: f32,
    /// The most a soldier climbs from one cell to the next, and the most he drops, metres.
    pub max_step_m: f32,
    /// See `max_step_m`.
    pub max_drop_m: f32,
    /// Water deeper than this is a ford, metres.
    pub ford_m: f32,
    /// Water this deep or deeper cannot be walked, metres.
    pub deep_water_m: f32,
    /// Extra cost of a step into a ford and of a jump down, metres of walking.
    pub ford_cost: f32,
    /// See `ford_cost`.
    pub jump_cost: f32,
    /// The most cells a search opens.
    pub max_nodes: usize,
    /// The most cells the search for a player's order opens (the squad's first man; the others share his way,
    /// `share_m`): a whole kilometre map's worth, so a goal far round a river is found and not given up halfway.
    pub order_max_nodes: usize,
    /// A man within this many metres of the squad's first man walks his way to his own spot instead of searching
    /// his own (one search a squad, as the Horde's bands, design/enemy-ai.md §5.2).
    pub share_m: f32,
    /// How many cells round a goal nobody can stand in the search looks for one.
    pub goal_search: i32,
    /// Cover (`coverQuality`, js/world.js:1430 @2d9cd4d): a neighbouring cell from `cover_min_m` to `cover_max_m`
    /// higher than the soldier's covers him; bare ground only when it rises `cliff_m` or more (config.js
    /// `map_cliff`).
    pub cover_min_m: f32,
    /// See `cover_min_m`.
    pub cover_max_m: f32,
    /// See `cover_min_m`.
    pub cliff_m: f32,
    /// A built material at least this soft (`soft` of its `[[material]]`) is light cover, not heavy.
    pub soft_min: f32,
    /// Against a known threat the cover must face it: the cosine between the cover's side and the threat's direction
    /// above this (`findCoverSpots`, js/world.js:1442).
    pub cover_face: f32,
    /// A spot's score is its distance from where it was asked for less this many metres per point of cover.
    pub cover_score_k: f32,
    /// A goal a search could not reach (an island, a tank in the river) is not searched for again for `fail_wait_s`
    /// seconds while the goal asked for stays within `fail_r_m` metres of it, or 0.3 of the way to it if farther
    /// (iteration 191, js/systems/squads.js setDest @3061b22): each failed search opens `max_nodes` cells, and a
    /// soldier stopped at the end of his short way asked again at every think.
    pub fail_wait_s: f32,
    /// See `fail_wait_s`.
    pub fail_r_m: f32,
    /// A climber (a trade with the `climb` trait, js entities.js `climber`) goes straight up or down a natural rock
    /// face (bare ground above and below) as tall as `climb_max_m`, at `climb_cost` metres of walking a metre climbed
    /// (js world.js findPath `PF.climb`, `climb_cost`).
    pub climb_max_m: f32,
    /// See `climb_max_m`.
    pub climb_cost: f32,
    /// A man shut in a hole always climbs out of it (the director, 2026-12-23: a crater, a trench): a search whose every
    /// way stays inside `pit_max_cells` cells or fewer walked without a climb is searched again, its man going up with
    /// his hands any straight face of natural ground no taller than `scramble_max_m` (a crater dug twice in the same
    /// spot rises 3.5-5.5 m a cell), at `scramble_cost` metres of walking a metre climbed, from a cell of the hole or within `pit_grow` cells of
    /// it ([`NavGrid::scramble_face`]). Nowhere else: a bank or a rock face on open ground, a wall, a building stay
    /// what they were.
    pub pit_max_cells: usize,
    /// See `pit_max_cells`.
    pub scramble_max_m: f32,
    /// See `pit_max_cells`.
    pub scramble_cost: f32,
    /// See `pit_max_cells`.
    pub pit_grow: i32,
}

/// What a cell's top is made of, for cover.
pub const TOP_GROUND: u8 = 0;
/// See [`TOP_GROUND`]: a soft built material (wood, rubble).
pub const TOP_SOFT: u8 = 1;
/// See [`TOP_GROUND`]: a hard built material (concrete, brick).
pub const TOP_HARD: u8 = 2;

/// The walkable surface of the map: per cell the height of its top, the water over its ground and what its top is.
#[derive(Clone, Debug, PartialEq)]
pub struct NavGrid {
    /// Cells along x and z.
    pub n: [usize; 2],
    /// Side of a cell, metres.
    pub cell_m: f32,
    /// Height of each cell's top, metres, `x + n[0] * z`.
    pub top: Vec<f32>,
    /// Water over each cell's ground, metres.
    pub water: Vec<f32>,
    /// What each cell's top is made of: [`TOP_GROUND`], [`TOP_SOFT`] or [`TOP_HARD`].
    pub made: Vec<u8>,
    /// design/deserto.md D1: the cells whose top is a dune's soft sand (empty: none read yet).
    pub dune: Vec<bool>,
    /// Voxels a cell, and the world's column counts the grid was read at (see [`crate::world::brickmap::VoxelWorld::col_gen`]).
    k: usize,
    gens: Vec<u32>,
    /// Smoke clouds nobody sees through, centre and radius, metres ([`crate::systems::active`]; js `smokeBlocks`).
    pub smokes: Vec<(Vec2, f32)>,
    /// The building each cell stands in, its index + 1 (0 none; empty until [`crate::systems::garrison`] sets it): a
    /// line of sight from inside one goes through its walls, as from its windows (js entities.js `lineClearPast`).
    pub bld: Vec<u16>,
    /// The cells an obstacle stands on ([`Self::stamp`]), each with how many stand there: a tree or a wreck is no rock
    /// face a climber scales (js world.js `natTop`, ground voxels only).
    pub props: std::collections::HashMap<usize, u16>,
    /// The hulls on the field, ours, the Horde's and the wrecks ([`crate::systems::tactics`] sets them each step): a
    /// man with one between him and the shooter is in heavy cover, and an order into cover finds spots behind the
    /// standing ones of ours and the wrecks (js squads.js `coverFrom`, `coverSpotsAt`).
    pub hulls: Vec<HullCover>,
    /// A man within this many metres past a hull's radius, with it between him and the shooter, is in heavy cover (js
    /// `veh_cover_reach`).
    pub hull_reach_m: f32,
    /// The bushes' height over each cell's top, metres (empty: no bushes; [`crate::systems::bushes`] sets it): a
    /// bush hides what stands in it or behind it from an eye farther than [`Self::veil_see_m`], stops no bullet and
    /// no man, and a hull crushes it.
    pub veil: Vec<f32>,
    /// Within this many metres an eye sees through the bushes.
    pub veil_see_m: f32,
    /// How many times the grid has changed (cells read again after a commit, an obstacle stamped or lifted): a man
    /// whose way fell short searches again once it has (crate::systems::infantry, the director 2026-12-23).
    pub edits: u32,
}

/// A hull on the field, for cover (see [`NavGrid::hulls`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HullCover {
    /// Where, metres.
    pub pos: Vec2,
    /// Its radius, metres.
    pub rad: f32,
    /// One of ours standing still, or a wreck: a spot behind it is a spot an order into cover may take.
    pub shelter: bool,
}

impl NavGrid {
    /// The grid of `map` at `cfg.cell_m` metres a cell.
    pub fn from_map(map: &VoxelMap, cfg: &PathCfg) -> Self {
        let [nx, _, nz] = map.world.dims();
        let k = (cfg.cell_m / map.voxel_m).round().max(1.0) as usize;
        let n = [nx.div_ceil(k), nz.div_ceil(k)];
        let len = n[0] * n[1];
        let mut g = Self {
            n,
            cell_m: k as f32 * map.voxel_m,
            top: vec![0.0; len],
            water: vec![0.0; len],
            made: vec![TOP_GROUND; len],
            dune: vec![false; len],
            k,
            gens: map.world.col_gen().to_vec(),
            smokes: Vec::new(),
            bld: Vec::new(),
            props: Default::default(),
            hulls: Vec::new(),
            hull_reach_m: 0.0,
            veil: Vec::new(),
            veil_see_m: 0.0,
            edits: 0,
        };
        g.read(map, cfg, [0, 0], n);
        g
    }

    /// A flat, dry grid of `n` x `n` cells of `cell_m` metres, 1 m high, bare ground: for tests and tools. It follows
    /// no map ([`Self::refresh`] does nothing).
    pub fn flat(n: usize, cell_m: f32) -> Self {
        Self { n: [n, n], cell_m, top: vec![1.0; n * n], water: vec![0.0; n * n], made: vec![TOP_GROUND; n * n], dune: Vec::new(), k: 1, gens: Vec::new(), smokes: Vec::new(), bld: Vec::new(), props: Default::default(), hulls: Vec::new(), hull_reach_m: 0.0, veil: Vec::new(), veil_see_m: 0.0, edits: 0 }
    }

    /// Reads the cells [lo, hi) from the map.
    fn read(&mut self, map: &VoxelMap, cfg: &PathCfg, lo: [usize; 2], hi: [usize; 2]) {
        let [nx, _, nz] = map.world.dims();
        let k = self.k;
        for cz in lo[1]..hi[1].min(self.n[1]) {
            for cx in lo[0]..hi[0].min(self.n[0]) {
                let (mut t, mut w, mut at) = (0u16, 0u16, (0, 0));
                for z in cz * k..((cz + 1) * k).min(nz) {
                    for x in cx * k..((cx + 1) * k).min(nx) {
                        let (ground, col_top) = map.column(x, z);
                        if col_top > t {
                            (t, at) = (col_top, (x, z));
                        }
                        w = w.max(col_top - ground);
                    }
                }
                let i = cx + self.n[0] * cz;
                self.top[i] = f32::from(t) * map.voxel_m;
                self.water[i] = f32::from(w) * map.voxel_m;
                let m = map.world.get(at.0 as i32, i32::from(t) - 1, at.1 as i32).0;
                if let Some(d) = self.dune.get_mut(i) {
                    *d = m == map.ids.dune && map.ids.dune != map.ids.sand;
                }
                self.made[i] = if !map.world.is_built(m) { TOP_GROUND } else { Self::standing_cover(map, cfg, at, t, m) };
            }
        }
    }

    /// What a built column covers as, [`TOP_SOFT`] or [`TOP_HARD`]: what rises from the natural ground under it to
    /// `cover_min_m` over that ground, the part a man crouches behind (design/regolamento.md: a material of hardness
    /// 0.5 or less is light cover), hard when its hard voxels outnumber the soft ones: a brick wall under a tiled roof
    /// is hard, a wooden shed on its slab soft. A column with nothing built in that band (a deck over a river) covers as
    /// its top voxel `top_mat` (`top` the column's height in voxels).
    fn standing_cover(map: &VoxelMap, cfg: &PathCfg, (x, z): (usize, usize), top: u16, top_mat: u8) -> u8 {
        let soft = |m: u8| map.materials.get(m).is_some_and(|d| d.soft >= cfg.soft_min);
        let (x, z) = (x as i32, z as i32);
        let mut y = i32::from(top) - 1;
        while y >= 0 && map.world.kind(map.world.get(x, y, z).0) != VoxelKind::Natural {
            y -= 1;
        }
        let band = (cfg.cover_min_m / map.voxel_m).round().max(1.0) as i32;
        let (mut hard_n, mut soft_n) = (0, 0);
        for yy in y + 1..=(y + band).min(i32::from(top) - 1) {
            let m = map.world.get(x, yy, z).0;
            if map.world.is_built(m) {
                if soft(m) {
                    soft_n += 1;
                } else {
                    hard_n += 1;
                }
            }
        }
        let soft_col = if hard_n + soft_n == 0 { soft(top_mat) } else { soft_n >= hard_n };
        if soft_col { TOP_SOFT } else { TOP_HARD }
    }

    /// Reads again the cells over every column of the world's cells a commit changed since the grid last looked;
    /// returns how many columns of cells that was.
    pub fn refresh(&mut self, map: &VoxelMap, cfg: &PathCfg) -> usize {
        let b = crate::world::brickmap::B;
        let cdx = map.world.dims()[0].div_ceil(b);
        let mut redone = 0;
        if self.gens.len() != map.world.col_gen().len() {
            return 0;
        }
        for (i, &now) in map.world.col_gen().iter().enumerate() {
            if self.gens[i] == now {
                continue;
            }
            self.gens[i] = now;
            redone += 1;
            let (bx, bz) = (i % cdx, i / cdx);
            let lo = [bx * b / self.k, bz * b / self.k];
            let hi = [(bx * b + b).div_ceil(self.k), (bz * b + b).div_ceil(self.k)];
            self.read(map, cfg, lo, hi);
        }
        if redone > 0 {
            self.edits = self.edits.wrapping_add(1);
        }
        redone
    }

    /// The cover a soldier standing in cell `c` has, 0 none, 1 light, 2 heavy: the best of its eight neighbours that
    /// rises `cover_min_m` to `cover_max_m` over it (bare ground only from `cliff_m`), facing `threat` (a direction)
    /// when there is one. A built neighbour covers however high it rises over `cover_min_m`: the brick house stands up
    /// to 9.25 m over the ground before its wall, the JS's houses never reached `cover_max_m` (phase 6).
    pub fn cover_at(&self, c: IVec2, threat: Option<Vec2>, cfg: &PathCfg) -> u8 {
        if !self.inside(c) {
            return 0;
        }
        let h = self.top[self.idx(c)];
        let mut best = 0;
        for d in NEIGHBOURS {
            let q = c + d;
            if !self.inside(q) {
                continue;
            }
            if let Some(t) = threat
                && d.as_vec2().normalize().dot(t.normalize_or_zero()) <= cfg.cover_face
            {
                continue;
            }
            best = best.max(self.cover_quality(q, h, cfg));
        }
        best
    }

    /// [`Self::cover_at`] for a man a cover hides only if it rises `min_m` over his feet (the powered armour, 2.7 m
    /// tall, design/ratti-nuove-unita.md §2); `min_m` 0 the cover's own rule.
    pub fn cover_at_min(&self, c: IVec2, threat: Option<Vec2>, cfg: &PathCfg, min_m: f32) -> u8 {
        if min_m <= 0.0 || !self.inside(c) {
            return self.cover_at(c, threat, cfg);
        }
        let h = self.top[self.idx(c)];
        let mut best = 0;
        for d in NEIGHBOURS {
            let q = c + d;
            if !self.inside(q) || self.top[self.idx(q)] - h < min_m {
                continue;
            }
            if let Some(t) = threat
                && d.as_vec2().normalize().dot(t.normalize_or_zero()) <= cfg.cover_face
            {
                continue;
            }
            best = best.max(self.cover_quality(q, h, cfg));
        }
        best
    }

    /// The cell beside `c` that gives it its cover against `threat` ([`Self::cover_at`]): the best of them; none where it
    /// has no cover.
    pub fn cover_cell(&self, c: IVec2, threat: Option<Vec2>, cfg: &PathCfg) -> Option<IVec2> {
        if !self.inside(c) {
            return None;
        }
        let h = self.top[self.idx(c)];
        NEIGHBOURS
            .iter()
            .filter(|d| threat.is_none_or(|t| d.as_vec2().normalize().dot(t.normalize_or_zero()) > cfg.cover_face))
            .map(|d| c + *d)
            .filter(|q| self.inside(*q))
            .map(|q| (self.cover_quality(q, h, cfg), q))
            .filter(|(k, _)| *k > 0)
            .max_by_key(|(k, _)| *k)
            .map(|(_, q)| q)
    }

    /// The cover cell `q` gives a man whose feet are at `h` (js world.js `coverQuality`): 0 none, 1 light (soft built),
    /// 2 heavy; a top `cover_min_m` over his feet at least, bare ground only from `cliff_m` and to `cover_max_m` (a
    /// built top however high, see [`Self::cover_at`]).
    pub fn cover_quality(&self, q: IVec2, h: f32, cfg: &PathCfg) -> u8 {
        if !self.inside(q) {
            return 0;
        }
        let iq = self.idx(q);
        let dh = self.top[iq] - h;
        if dh < cfg.cover_min_m || (dh > cfg.cover_max_m && self.made[iq] == TOP_GROUND) {
            return 0;
        }
        match self.made[iq] {
            TOP_HARD => 2,
            TOP_SOFT => 1,
            _ if dh >= cfg.cliff_m => 2,
            _ => 0,
        }
    }

    /// The cover a man at `p` has against fire from `from` (js squads.js `coverFrom`): the best of three cells 1.1 m
    /// toward the shooter, straight and 0.7 rad either side; short of heavy, heavy when a hull ([`Self::hulls`]) stands
    /// between them within `hull_reach_m` past its radius.
    pub fn cover_from(&self, p: Vec2, from: Vec2, cfg: &PathCfg) -> u8 {
        let Some(c) = self.cell_at(p) else { return 0 };
        let h = self.top[self.idx(c)];
        let u = (from - p).normalize_or(Vec2::Y);
        let mut q = 0;
        for a in [0.0_f32, 0.7, -0.7] {
            let r = Vec2::from_angle(a).rotate(u);
            if let Some(cell) = self.cell_at(p + r * 1.1) {
                q = q.max(self.cover_quality(cell, h, cfg));
            }
        }
        if q < 2 {
            for v in &self.hulls {
                let to = v.pos - p;
                let d = to.length();
                if d < v.rad + self.hull_reach_m && d > 0.01 && to.dot(u) / d > 0.45 {
                    return 2;
                }
            }
        }
        q
    }

    /// Whether cell `c` is a perch (js world.js `perch`): five of its eight neighbours a metre or more below it, the
    /// top of a wall or a rock, no place to post a man.
    pub fn perch(&self, c: IVec2) -> bool {
        if !self.inside(c) {
            return false;
        }
        let h = self.top[self.idx(c)];
        NEIGHBOURS.iter().filter(|d| self.inside(c + **d) && self.top[self.idx(c + **d)] <= h - 1.0).count() >= 5
    }

    /// Up to `count` spots with cover within `radius` cells of `at` (metres), best first by distance less
    /// `cover_score_k` a point of cover, at least `gap_m` apart: the cell's centre and its cover. Only spots a man at
    /// `at` walks to (the steps of [`Self::find_path`], within the square searched): never the roof of the house the
    /// cover is by.
    pub fn cover_spots(&self, at: Vec2, threat: Option<Vec2>, radius: i32, gap_m: f32, count: usize, cfg: &PathCfg) -> Vec<(Vec2, u8)> {
        let Some(c) = self.cell_at(at) else { return Vec::new() };
        // the square walked over: the radius, and with a hull to shelter behind within 8 m the spots behind it (its
        // radius and the spots' 2.2 m beside it past that)
        let shelter = self.hulls.iter().any(|v| v.shelter && v.pos.distance(at) <= 8.0);
        let rw = if shelter { radius.max((12.0 / self.cell_m).ceil() as i32) } else { radius };
        let start = if self.standable(c, cfg) { Some(c) } else { self.nearest_standable(c, radius, cfg) };
        let reach = start.map_or_else(Vec::new, |s| self.walked_within(s, c, rw, cfg));
        let walked = |q: IVec2| {
            let d = q - c;
            d.x.abs() <= rw && d.y.abs() <= rw && reach.get((d.x + rw) as usize + (2 * rw + 1) as usize * (d.y + rw) as usize).copied().unwrap_or(false)
        };
        let mut all: Vec<(f32, Vec2, u8)> = Vec::new();
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let q = c + IVec2::new(dx, dz);
                if !self.standable(q, cfg) || !walked(q) {
                    continue;
                }
                let cover = self.cover_at(q, threat, cfg);
                if cover == 0 {
                    continue;
                }
                let p = self.centre(q);
                all.push((p.distance(at) - f32::from(cover) * cfg.cover_score_k, p, cover));
            }
        }
        // behind the hulls of ours standing still and the wrecks within 8 m, away from the threat (or on the point's
        // side): five spots along each, a hull right beside the point the cover meant (js squads.js coverSpotsAt)
        let ground = |p: Vec2| self.cell_at(p).map(|q| self.top[self.idx(q)]);
        for v in self.hulls.iter().filter(|v| v.shelter && v.pos.distance(at) <= 8.0) {
            let b = match threat {
                Some(t) => -t,
                None => at - v.pos,
            }
            .normalize_or(Vec2::Y);
            let side = Vec2::new(-b.y, b.x);
            let r = v.rad + 0.8;
            for o in [0.0, 1.1, -1.1, 2.2, -2.2] {
                let s = v.pos + b * r + side * o;
                let Some(q) = self.cell_at(s) else { continue };
                if !self.standable(q, cfg) || !walked(q) || self.perch(q) || self.water[self.idx(q)] > cfg.ford_m {
                    continue;
                }
                if ground(v.pos).is_none_or(|g| (self.top[self.idx(q)] - g).abs() > 1.0) {
                    continue;
                }
                let near = if v.pos.distance(at) < v.rad + 3.2 { 5.0 } else { 1.8 };
                all.push((s.distance(at) - near, s, 2));
            }
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out: Vec<(Vec2, u8)> = Vec::new();
        for (_, p, q) in all {
            if out.len() >= count {
                break;
            }
            if out.iter().all(|(o, _)| o.distance(p) >= gap_m) {
                out.push((p, q));
            }
        }
        out
    }

    /// The cells within `r` cells of `c` a man standing in `start` walks to without leaving that square (the steps
    /// of [`Self::find_path`], no climbing): true at `(dx + r) + (2r + 1)(dz + r)`, `dx`, `dz` from `c`.
    fn walked_within(&self, start: IVec2, c: IVec2, r: i32, cfg: &PathCfg) -> Vec<bool> {
        let w = (2 * r + 1) as usize;
        let at = |q: IVec2| {
            let d = q - c;
            (d.x.abs() <= r && d.y.abs() <= r).then(|| (d.x + r) as usize + w * (d.y + r) as usize)
        };
        let mut seen = vec![false; w * w];
        let Some(k) = at(start) else { return seen };
        seen[k] = true;
        let mut todo = vec![start];
        while let Some(a) = todo.pop() {
            for d in NEIGHBOURS {
                let b = a + d;
                let Some(k) = at(b) else { continue };
                if seen[k] || self.step(a, b, cfg).is_none() || !self.diagonal_ok(a, d, cfg) {
                    continue;
                }
                seen[k] = true;
                todo.push(b);
            }
        }
        seen
    }

    /// The cell under (x, z) metres, `None` off the grid.
    /// The building cell `c` stands in, its index + 1 (0 none).
    pub fn bld_at(&self, c: IVec2) -> u16 {
        self.bld.get(c.x as usize + self.n[0] * c.y as usize).copied().unwrap_or(0)
    }

    pub fn cell_at(&self, p: Vec2) -> Option<IVec2> {
        let c = (p / self.cell_m).floor().as_ivec2();
        self.inside(c).then_some(c)
    }

    /// The centre of cell `c`, metres.
    pub fn centre(&self, c: IVec2) -> Vec2 {
        (c.as_vec2() + Vec2::splat(0.5)) * self.cell_m
    }

    fn inside(&self, c: IVec2) -> bool {
        c.x >= 0 && c.y >= 0 && (c.x as usize) < self.n[0] && (c.y as usize) < self.n[1]
    }

    fn idx(&self, c: IVec2) -> usize {
        c.x as usize + self.n[0] * c.y as usize
    }

    /// Whether a soldier stands in cell `c` (dry enough).
    pub fn standable(&self, c: IVec2, cfg: &PathCfg) -> bool {
        self.inside(c) && self.water[self.idx(c)] < cfg.deep_water_m
    }

    /// The cost of stepping from `a` to its neighbour `b`, `None` when the step is not allowed.
    fn step(&self, a: IVec2, b: IVec2, cfg: &PathCfg) -> Option<f32> {
        self.step_climbing(a, b, cfg, false)
    }

    /// [`Self::step`] for a climber when `climb`: a straight step up or down a natural face no taller than
    /// `climb_max_m` is allowed too, at `climb_cost` a metre (js world.js findPath, iteration 56).
    fn step_climbing(&self, a: IVec2, b: IVec2, cfg: &PathCfg, climb: bool) -> Option<f32> {
        if !self.standable(b, cfg) {
            return None;
        }
        let (ia, ib) = (self.idx(a), self.idx(b));
        let dh = self.top[ib] - self.top[ia];
        let len = (b - a).as_vec2().length() * self.cell_m;
        let ford = if self.water[ib] > cfg.ford_m { cfg.ford_cost } else { 0.0 };
        if dh > cfg.max_step_m || -dh > cfg.max_drop_m {
            let face = climb
                && (a.x == b.x || a.y == b.y)
                && dh.abs() <= cfg.climb_max_m
                && self.made[ia] == TOP_GROUND
                && self.made[ib] == TOP_GROUND
                && !self.props.contains_key(&ia)
                && !self.props.contains_key(&ib);
            return face.then_some(len + ford + dh.abs() * cfg.climb_cost);
        }
        let jump = if -dh > cfg.max_step_m { cfg.jump_cost } else { 0.0 };
        Some(len + ford + jump)
    }

    /// Whether a man climbs with his hands from cell `a` up to its neighbour `b` when shut in a hole (see
    /// [`PathCfg::pit_max_cells`]): a straight step up of more than a step and at most `scramble_max_m`, natural ground
    /// at both ends, no obstacle on either, `b` dry enough to stand in.
    pub fn scramble_face(&self, a: IVec2, b: IVec2, cfg: &PathCfg) -> bool {
        self.inside(a) && self.standable(b, cfg) && (b - a).abs().element_sum() == 1 && {
            let (ia, ib) = (self.idx(a), self.idx(b));
            let dh = self.top[ib] - self.top[ia];
            dh > cfg.max_step_m
                && dh <= cfg.scramble_max_m
                && self.made[ia] == TOP_GROUND
                && self.made[ib] == TOP_GROUND
                && !self.props.contains_key(&ia)
                && !self.props.contains_key(&ib)
        }
    }

    /// [`Self::step_climbing`], and from a cell inside `pit` (the box round a hole, its corners) a climb out with the
    /// hands ([`Self::scramble_face`]) at `scramble_cost` a metre.
    fn step_out(&self, a: IVec2, b: IVec2, cfg: &PathCfg, climb: bool, pit: Option<[IVec2; 2]>) -> Option<f32> {
        self.step_climbing(a, b, cfg, climb).or_else(|| {
            let [lo, hi] = pit?;
            (a.cmpge(lo).all() && a.cmple(hi).all() && self.scramble_face(a, b, cfg))
                .then(|| (b - a).as_vec2().length() * self.cell_m + (self.top_at(b) - self.top_at(a)) * cfg.scramble_cost)
        })
    }

    /// The index of cell `c` in [`Self::top`], [`Self::water`], [`Self::made`] (`c` on the grid).
    pub fn idx_of(&self, c: IVec2) -> usize {
        self.idx(c)
    }

    /// The bushes' height over cell `c`'s top, metres (0 none or outside; see [`Self::veil`]).
    pub fn veil_at(&self, c: IVec2) -> f32 {
        if self.veil.is_empty() || !self.inside(c) {
            return 0.0;
        }
        self.veil[self.idx(c)]
    }

    /// The height of cell `c`'s top, metres (0 off the grid).
    pub fn top_at(&self, c: IVec2) -> f32 {
        if self.inside(c) { self.top[self.idx(c)] } else { 0.0 }
    }

    /// Whether the step from cell `a` to its neighbour `b` is a climb (more than a step up or a drop down).
    pub fn is_climb(&self, a: IVec2, b: IVec2, cfg: &PathCfg) -> bool {
        self.inside(a) && self.inside(b) && {
            let dh = self.top[self.idx(b)] - self.top[self.idx(a)];
            dh > cfg.max_step_m || -dh > cfg.max_drop_m
        }
    }

    /// A diagonal step must not cut a corner: both cells beside it must be steps too.
    fn diagonal_ok(&self, a: IVec2, d: IVec2, cfg: &PathCfg) -> bool {
        d.x == 0 || d.y == 0 || (self.step(a, a + IVec2::new(d.x, 0), cfg).is_some() && self.step(a, a + IVec2::new(0, d.y), cfg).is_some())
    }

    /// The nearest standable cell to `c` within `r` cells (a target on a wall or in a river moves to its edge).
    pub fn nearest_standable(&self, c: IVec2, r: i32, cfg: &PathCfg) -> Option<IVec2> {
        let mut best: Option<(i32, IVec2)> = None;
        for dz in -r..=r {
            for dx in -r..=r {
                let q = c + IVec2::new(dx, dz);
                let d = dx * dx + dz * dz;
                if self.standable(q, cfg) && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, q));
                }
            }
        }
        best.map(|(_, q)| q)
    }

    /// The first cell a soldier can stand in on the line from `c` back to `start`, if any.
    pub fn standable_toward(&self, c: IVec2, start: IVec2, cfg: &PathCfg) -> Option<IVec2> {
        let (a, b) = (c.as_vec2(), start.as_vec2());
        let n = (b - a).abs().max_element().ceil() as i32;
        (1..=n).map(|k| a.lerp(b, k as f32 / n as f32).round().as_ivec2()).find(|&q| self.standable(q, cfg))
    }

    /// A path from `from` to `to` (metres): the corners to walk through, `to` (or the cell nearest it a soldier can
    /// stand in) last; a goal never reached gives the path to the closest cell found. `None` when the start or the goal
    /// is off the grid, or no cell round the goal can be stood in.
    pub fn find_path(&self, from: Vec2, to: Vec2, cfg: &PathCfg) -> Option<Vec<Vec2>> {
        self.search(from, to, cfg).map(|(p, _)| p)
    }

    /// [`find_path`](Self::find_path), and whether the search reached the goal: false when it ran out of cells and
    /// the path ends at the cell nearest the goal. No search at all (`None`) costs nothing to try again.
    pub fn search(&self, from: Vec2, to: Vec2, cfg: &PathCfg) -> Option<(Vec<Vec2>, bool)> {
        self.search_climbing(from, to, cfg, false)
    }

    /// [`Self::search`] for a climber when `climb` (rock faces up to `climb_max_m` are ways too). The path keeps a
    /// corner at the foot and at the lip of each face it climbs: the string pull never crosses one.
    ///
    /// A man shut in a hole (the search ran out of cells to open before `pit_max_cells`, the goal not among them: a
    /// crater, a trench, craters one in another) is searched for again, the faces of natural ground up to
    /// `scramble_max_m` round the hole climbable with his hands ([`PathCfg::pit_max_cells`]): he climbs out instead of
    /// standing at its bottom. A search with a way out on foot never takes one.
    pub fn search_climbing(&self, from: Vec2, to: Vec2, cfg: &PathCfg, climb: bool) -> Option<(Vec<Vec2>, bool)> {
        let start = self.cell_at(from)?;
        // A goal with no cell to stand in near it (the middle of a river, a lake): the first one on the line back from
        // it to the start, the bank on his side, so a man sent there walks to it instead of standing still.
        let goal = self.nearest_standable(self.cell_at(to)?, cfg.goal_search, cfg).or_else(|| self.standable_toward(self.cell_at(to)?, start, cfg))?;
        let goal_p = if self.cell_at(to) == Some(goal) { to } else { self.centre(goal) };
        if start == goal {
            return Some((vec![goal_p], true));
        }
        let len = self.n[0] * self.n[1];
        // A7: the costs and parents of every cell are kept from search to search (a kilometre map has a million
        // cells), and only the cells this search touched are reset after it.
        SCRATCH.with_borrow_mut(|(g, from_of, touched)| {
            if g.len() != len {
                *g = vec![f32::INFINITY; len];
                *from_of = vec![u32::MAX; len];
                touched.clear();
            }
            let mut shut = false;
            let mut out = self.search_in(start, goal, goal_p, cfg, climb, None, g, from_of, touched, &mut shut);
            // shut in a hole: the box round the cells it reached, grown by `pit_grow`, and the search again; cells
            // shut against the map's edge are no hole (the map's end is no wall to climb)
            let pit = (shut && matches!(out, Some((_, false))) && touched.len() <= cfg.pit_max_cells)
                .then(|| {
                    let (mut lo, mut hi) = (start, start);
                    for &i in touched.iter() {
                        let c = IVec2::new(i as i32 % self.n[0] as i32, i as i32 / self.n[0] as i32);
                        (lo, hi) = (lo.min(c), hi.max(c));
                    }
                    [lo, hi]
                })
                .filter(|[lo, hi]| lo.min_element() > 0 && hi.x < self.n[0] as i32 - 1 && hi.y < self.n[1] as i32 - 1)
                .map(|[lo, hi]| [lo - IVec2::splat(cfg.pit_grow), hi + IVec2::splat(cfg.pit_grow)]);
            Self::reset(g, from_of, touched);
            if pit.is_some() {
                out = self.search_in(start, goal, goal_p, cfg, climb, pit, g, from_of, touched, &mut shut);
                Self::reset(g, from_of, touched);
            }
            out
        })
    }

    /// The scratch back to unset after a search: the cells it touched.
    fn reset(g: &mut [f32], from_of: &mut [u32], touched: &mut Vec<u32>) {
        for &i in touched.iter() {
            g[i as usize] = f32::INFINITY;
            from_of[i as usize] = u32::MAX;
        }
        touched.clear();
    }

    /// [`Self::search`] from `start` to `goal` with the scratch `g`, `from_of` (all unset) and `touched` (empty), the
    /// climbs out of the box `pit` allowed when there is one ([`Self::step_out`]). `shut` is set when it ran out of
    /// cells to open (every cell it reached opened, the goal not among them).
    #[allow(clippy::too_many_arguments)]
    fn search_in(
        &self,
        start: IVec2,
        goal: IVec2,
        goal_p: Vec2,
        cfg: &PathCfg,
        climb: bool,
        pit: Option<[IVec2; 2]>,
        g: &mut [f32],
        from_of: &mut [u32],
        touched: &mut Vec<u32>,
        shut: &mut bool,
    ) -> Option<(Vec<Vec2>, bool)> {
        *shut = false;
        let mut heap = BinaryHeap::new();
        let h = |c: IVec2| (c - goal).as_vec2().length() * self.cell_m;
        g[self.idx(start)] = 0.0;
        touched.push(self.idx(start) as u32);
        heap.push(Open { f: h(start), c: start });
        let mut opened = 0;
        let (mut found, mut ran_out) = (false, false);
        let mut closest = (h(start), start);
        while let Some(Open { f, c }) = heap.pop() {
            if c == goal {
                found = true;
                break;
            }
            // A7: an entry left behind by a cheaper way to the same cell opens nothing new.
            if f > g[self.idx(c)] + h(c) + 1e-3 {
                continue;
            }
            if h(c) < closest.0 {
                closest = (h(c), c);
            }
            opened += 1;
            if opened > cfg.max_nodes {
                ran_out = true;
                break;
            }
            let gc = g[self.idx(c)];
            // A7: the four straight steps first, kept for the diagonals' corner test (`diagonal_ok`), in the same order.
            let mut straight = [None; 4];
            for (k, d) in NEIGHBOURS.into_iter().enumerate() {
                let q = c + d;
                let step = if k < 4 {
                    straight[k] = self.step_out(c, q, cfg, climb, pit);
                    straight[k]
                } else if if climb || pit.is_some() {
                    // a climb goes straight at its face: a diagonal needs both its corners walkable
                    self.step(c, c + IVec2::new(d.x, 0), cfg).is_some() && self.step(c, c + IVec2::new(0, d.y), cfg).is_some()
                } else {
                    straight[if d.x > 0 { 0 } else { 1 }].is_some() && straight[if d.y > 0 { 2 } else { 3 }].is_some()
                } {
                    self.step(c, q, cfg)
                } else {
                    None
                };
                let Some(cost) = step else { continue };
                let iq = self.idx(q);
                if gc + cost < g[iq] {
                    if g[iq] == f32::INFINITY {
                        touched.push(iq as u32);
                    }
                    g[iq] = gc + cost;
                    from_of[iq] = self.idx(c) as u32;
                    heap.push(Open { f: g[iq] + h(q), c: q });
                }
            }
        }
        *shut = !found && !ran_out;
        let (end, end_p) = if found { (goal, goal_p) } else { (closest.1, self.centre(closest.1)) };
        if end == start {
            return Some((vec![end_p], found));
        }
        let mut cells = vec![end];
        let mut i = self.idx(end);
        while from_of[i] != u32::MAX {
            i = from_of[i] as usize;
            cells.push(IVec2::new((i % self.n[0]) as i32, (i / self.n[0]) as i32));
        }
        cells.reverse();
        let mut out = self.pull(&cells, cfg);
        if let Some(last) = out.last_mut() {
            *last = end_p;
        }
        Some((out, found))
    }

    /// The string pull: from each corner kept, the farthest later cell whose straight line is all allowed steps.
    fn pull(&self, cells: &[IVec2], cfg: &PathCfg) -> Vec<Vec2> {
        let mut out = Vec::new();
        let mut i = 0;
        while i + 1 < cells.len() {
            let mut j = cells.len() - 1;
            while j > i + 1 && !self.line_ok(cells[i], cells[j], cfg) {
                j -= 1;
            }
            out.push(self.centre(cells[j]));
            i = j;
        }
        out
    }

    /// Whether the straight line between two cells' centres crosses only allowed steps (sampled at a third of a cell).
    pub fn line_ok(&self, a: IVec2, b: IVec2, cfg: &PathCfg) -> bool {
        let (pa, pb) = (self.centre(a), self.centre(b));
        let n = ((pb - pa).length() / (self.cell_m / 3.0)).ceil().max(1.0) as i32;
        let mut prev = a;
        for k in 1..=n {
            let p = pa.lerp(pb, k as f32 / n as f32);
            let Some(c) = self.cell_at(p) else { return false };
            if c != prev {
                let d = c - prev;
                if d.x.abs() > 1 || d.y.abs() > 1 || !self.diagonal_ok(prev, d, cfg) || self.step(prev, c, cfg).is_none() {
                    return false;
                }
                prev = c;
            }
        }
        true
    }
}

const NEIGHBOURS: [IVec2; 8] = [
    IVec2::new(1, 0),
    IVec2::new(-1, 0),
    IVec2::new(0, 1),
    IVec2::new(0, -1),
    IVec2::new(1, 1),
    IVec2::new(1, -1),
    IVec2::new(-1, 1),
    IVec2::new(-1, -1),
];

thread_local! {
    /// [`NavGrid::search`]'s scratch: each cell's best cost and parent, and the cells a search set.
    static SCRATCH: RefCell<(Vec<f32>, Vec<u32>, Vec<u32>)> = RefCell::new(Default::default());
}

/// A cell in the open list, cheapest first.
#[derive(Clone, Copy, PartialEq)]
struct Open {
    f: f32,
    c: IVec2,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.total_cmp(&self.f).then_with(|| (self.c.x, self.c.y).cmp(&(o.c.x, o.c.y)))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> PathCfg {
        PathCfg {
            order_max_nodes: 250_000,
            share_m: 8.0,
            cell_m: 1.0,
            max_step_m: 1.0,
            max_drop_m: 3.0,
            ford_m: 0.12,
            deep_water_m: 1.3,
            ford_cost: 1.5,
            jump_cost: 2.0,
            max_nodes: 12_000,
            goal_search: 4,
            cover_min_m: 1.0,
            cover_max_m: 8.0,
            cliff_m: 3.0,
            soft_min: 0.5,
            cover_face: 0.3,
            cover_score_k: 0.8,
            fail_wait_s: 4.0,
            fail_r_m: 8.0,
            climb_max_m: 12.0,
            climb_cost: 1.2,
            pit_max_cells: 600,
            scramble_max_m: 8.0,
            scramble_cost: 3.0,
            pit_grow: 2,
        }
    }

    /// A flat 20 x 20 grid of 1 m cells.
    fn flat() -> NavGrid {
        NavGrid::flat(20, 1.0)
    }

    #[test]
    fn a_wall_covers_the_cells_beside_it_a_low_bank_does_not() {
        let mut g = flat();
        wall(&mut g, 10, 5, 8, 2.5);
        for z in 5..8 {
            g.made[(10 + 20 * z) as usize] = TOP_HARD;
        }
        assert_eq!(g.cover_at(IVec2::new(9, 6), None, &cfg()), 2, "beside a concrete wall: heavy");
        assert_eq!(g.cover_at(IVec2::new(5, 6), None, &cfg()), 0, "in the open: none");
        assert_eq!(g.cover_at(IVec2::new(9, 6), Some(Vec2::new(1.0, 0.0)), &cfg()), 2, "the wall faces a threat east");
        assert_eq!(g.cover_at(IVec2::new(9, 6), Some(Vec2::new(-1.0, 0.0)), &cfg()), 0, "not one west");
        // A natural bank 2 m high is not cover; 3 m is.
        let mut b = flat();
        wall(&mut b, 4, 0, 20, 3.0);
        assert_eq!(b.cover_at(IVec2::new(3, 6), None, &cfg()), 0, "2 m of ground");
        wall(&mut b, 4, 0, 20, 4.0);
        assert_eq!(b.cover_at(IVec2::new(3, 6), None, &cfg()), 2, "3 m of ground");
    }

    /// S3 (design/montagna.md): with the game's values a bank of a metre and a half covers the men under it (a step of
    /// the mountain's slope, a gully's wall, a switchback's cut); with the old 3 m it did not.
    #[test]
    fn with_the_games_values_a_bank_of_a_metre_and_a_half_covers_the_men_under_it() {
        // Arrange
        let game = crate::config::GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).expect("game.toml");
        let mut b = flat();
        wall(&mut b, 4, 0, 20, 2.5);
        let old = PathCfg { cliff_m: 3.0, ..game.pathing.clone() };
        // Act
        let (now, before) = (b.cover_at(IVec2::new(3, 6), None, &game.pathing), b.cover_at(IVec2::new(3, 6), None, &old));
        // Assert
        assert_eq!(now, 2, "1.5 m of ground: heavy cover");
        assert_eq!(before, 0, "with the old 3 m: none");
    }

    #[test]
    fn a_building_taller_than_cover_max_still_covers_a_cliff_that_tall_does_not() {
        // Phase 6: the brick house's roof stands up to 9.25 m over the ground before its wall (the JS's houses stayed
        // under 8 m): a built neighbour covers at any height from cover_min_m; bare ground only up to cover_max_m.
        let mut g = flat();
        wall(&mut g, 10, 5, 8, 11.0);
        for z in 5..8 {
            g.made[(10 + 20 * z) as usize] = TOP_HARD;
        }
        assert_eq!(g.cover_at(IVec2::new(9, 6), None, &cfg()), 2, "beside a wall 10 m high: heavy");
        let mut c = flat();
        wall(&mut c, 10, 5, 8, 11.0);
        assert_eq!(c.cover_at(IVec2::new(9, 6), None, &cfg()), 0, "beside a rock face 10 m high: none, as the JS");
    }

    #[test]
    fn cover_spots_are_never_on_a_roof_no_man_walks_up_to() {
        // a house 8 m over the ground, light along its eaves; its roof rises a metre to a ridge, so the roof cells
        // beside the ridge have heavy cover a man could only have up there
        let mut g = flat();
        for z in 9..14 {
            for x in 6..15 {
                let i = (x + 20 * z) as usize;
                (g.top[i], g.made[i]) = (if z == 11 { 10.0 } else { 9.0 }, if z == 11 { TOP_HARD } else { TOP_SOFT });
            }
        }
        let at = Vec2::new(10.5, 7.0);

        let spots = g.cover_spots(at, None, 5, 1.4, 8, &cfg());

        assert!(!spots.is_empty(), "the ground at the eaves' foot covers");
        for (p, _) in &spots {
            assert!(g.top_at(g.cell_at(*p).unwrap()) < 2.0, "a spot on the roof, out of reach: {p}");
            assert!(g.search(at, *p, &cfg()).is_some_and(|(_, reached)| reached), "walked to: {p}");
        }
    }

    #[test]
    fn cover_spots_are_the_nearest_covered_cells_apart() {
        let mut g = flat();
        wall(&mut g, 10, 2, 12, 2.5);
        for z in 2..12 {
            g.made[(10 + 20 * z) as usize] = TOP_SOFT;
        }
        let spots = g.cover_spots(Vec2::new(8.0, 7.0), None, 5, 1.4, 3, &cfg());
        assert_eq!(spots.len(), 3);
        for (p, q) in &spots {
            assert_eq!(*q, 1, "wood is light cover");
            assert!((p.x - 9.5).abs() < 0.01 || (p.x - 11.5).abs() < 0.01, "beside the wall: {p}");
        }
        for (i, (a, _)) in spots.iter().enumerate() {
            for (b, _) in &spots[i + 1..] {
                assert!(a.distance(*b) >= 1.4, "apart");
            }
        }
    }

    fn wall(g: &mut NavGrid, x: i32, z0: i32, z1: i32, h: f32) {
        for z in z0..z1 {
            g.top[(x + 20 * z) as usize] = h;
        }
    }

    #[test]
    fn on_flat_ground_the_path_is_the_straight_line() {
        let g = flat();
        let p = g.find_path(Vec2::new(1.5, 1.5), Vec2::new(17.2, 12.4), &cfg()).unwrap();
        assert_eq!(p, vec![Vec2::new(17.2, 12.4)], "one leg, straight to the target");
    }

    #[test]
    fn a_wall_is_walked_round_through_its_gap() {
        let mut g = flat();
        // A wall 3 m high across x = 10, with a gap at z 15-16.
        wall(&mut g, 10, 0, 15, 4.0);
        wall(&mut g, 10, 17, 20, 4.0);
        let p = g.find_path(Vec2::new(5.5, 5.5), Vec2::new(15.5, 5.5), &cfg()).unwrap();
        assert!(p.len() >= 2, "it turns: {p:?}");
        assert!(p.iter().any(|q| q.y > 14.0), "it goes through the gap: {p:?}");
        for w in p.windows(2) {
            let (a, b) = (g.cell_at(w[0]).unwrap(), g.cell_at(w[1]).unwrap());
            assert!(g.line_ok(a, b, &cfg()), "each leg is walkable");
        }
    }

    #[test]
    fn a_closed_wall_and_deep_water_stop_it_at_the_nearest_cell() {
        let mut g = flat();
        wall(&mut g, 10, 0, 20, 4.0);
        let p = g.find_path(Vec2::new(5.5, 5.5), Vec2::new(15.5, 5.5), &cfg()).unwrap();
        assert_eq!(*p.last().unwrap(), Vec2::new(9.5, 5.5), "it stops at the wall");
        let mut r = flat();
        for z in 0..20 {
            r.water[(10 + 20 * z) as usize] = 1.5;
        }
        let p = r.find_path(Vec2::new(5.5, 5.5), Vec2::new(15.5, 5.5), &cfg()).unwrap();
        assert_eq!(*p.last().unwrap(), Vec2::new(9.5, 5.5), "the river is too deep: it stops on the bank");
        for z in 0..20 {
            r.water[(10 + 20 * z) as usize] = 0.5;
        }
        let p = r.find_path(Vec2::new(5.5, 5.5), Vec2::new(15.5, 5.5), &cfg()).unwrap();
        assert_eq!(*p.last().unwrap(), Vec2::new(15.5, 5.5), "a ford is waded");
    }

    #[test]
    fn a_ramp_is_climbed_a_cliff_is_not() {
        let mut g = flat();
        // Terraces: x >= 10 is 3 m higher; a ramp of 0.5 m steps at z 0-2.
        for z in 0..20 {
            for x in 10..20 {
                g.top[(x + 20 * z) as usize] = 4.0;
            }
        }
        let p = g.find_path(Vec2::new(5.5, 10.5), Vec2::new(15.5, 10.5), &cfg()).unwrap();
        assert!(p.last().unwrap().x < 10.0, "the cliff stops it: {p:?}");
        let down = g.find_path(Vec2::new(15.5, 10.5), Vec2::new(5.5, 10.5), &cfg()).unwrap();
        assert_eq!(*down.last().unwrap(), Vec2::new(5.5, 10.5), "a 3 m drop is jumped");
        for (k, x) in (4..10).enumerate() {
            for z in 0..3 {
                g.top[(x + 20 * z) as usize] = 1.0 + 0.5 * (k + 1) as f32;
            }
        }
        let p = g.find_path(Vec2::new(5.5, 10.5), Vec2::new(15.5, 10.5), &cfg()).expect("the ramp");
        assert!(p.iter().any(|q| q.y < 3.0), "it goes by the ramp: {p:?}");
    }

    #[test]
    fn a_target_in_deep_water_moves_to_the_nearest_bank() {
        let mut g = flat();
        for z in 0..20 {
            g.water[(12 + 20 * z) as usize] = 3.0;
        }
        let p = g.find_path(Vec2::new(2.5, 2.5), Vec2::new(12.5, 2.5), &cfg()).unwrap();
        let end = *p.last().unwrap();
        assert!((end.x - 11.5).abs() < 0.01 || (end.x - 13.5).abs() < 0.01, "the bank: {end}");
    }
}

/// An obstacle stamped into the grid (porting-mappe, the obstacles out of the voxels, 2026-12-04): the cells it raised
/// and what they were, to put back when it goes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NavStamp {
    /// Each cell's index, and its top and make before the stamp.
    pub cells: Vec<(usize, f32, u8)>,
    /// How far it raised them, metres.
    pub height: f32,
}

impl NavGrid {
    /// Stamps an obstacle drawn as a model (a wreck, a hedgehog, a hay bale, a dumpster): the cells whose middle lies
    /// in its footprint, `size` metres along its own x and z round `at`, turned `yaw` radians about y as the model is,
    /// rise `height` metres over their top (so they block what a step cannot climb) and are made hard (`cover` 2) or
    /// soft (1), so [`Self::cover_at`] gives a soldier beside it that cover. Returns what to give [`Self::unstamp`].
    ///
    /// [`Self::refresh`] reads the cells again from the voxels: after a refresh that redid any
    /// ([`Self::stamp_holds`] false), stamp the live obstacles again.
    ///
    /// ```
    /// use bevy::math::{IVec2, Vec2};
    /// use rustline::systems::pathing::{NavGrid, TOP_HARD};
    /// let mut g = NavGrid::flat(10, 1.0);
    /// let s = g.stamp(Vec2::new(5.0, 5.0), Vec2::new(4.0, 2.0), 0.0, 1.75, 2);
    /// assert_eq!(s.cells.len(), 8);
    /// assert_eq!((g.top[5 + 10 * 5], g.made[5 + 10 * 5]), (2.75, TOP_HARD));
    /// assert!(g.stamp_holds(&s));
    /// g.unstamp(&s);
    /// assert_eq!(g, NavGrid::flat(10, 1.0));
    /// ```
    pub fn stamp(&mut self, at: Vec2, size: Vec2, yaw: f32, height: f32, cover: u8) -> NavStamp {
        let mut out = NavStamp { cells: Vec::new(), height };
        let half = size / 2.0;
        // the model's x runs along (cos yaw, -sin yaw) in x, z (a turn about y)
        let (ax, az) = (Vec2::new(yaw.cos(), -yaw.sin()), Vec2::new(yaw.sin(), yaw.cos()));
        let r = half.length() / self.cell_m;
        let Some(c) = self.cell_at(at) else { return out };
        let reach = r.ceil() as i32 + 1;
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let q = c + IVec2::new(dx, dz);
                if !self.inside(q) {
                    continue;
                }
                let d = self.centre(q) - at;
                if d.dot(ax).abs() > half.x || d.dot(az).abs() > half.y {
                    continue;
                }
                let i = self.idx(q);
                out.cells.push((i, self.top[i], self.made[i]));
                *self.props.entry(i).or_default() += 1;
                self.top[i] += height;
                self.made[i] = match cover {
                    2 => TOP_HARD,
                    1 => TOP_SOFT,
                    _ => self.made[i],
                };
            }
        }
        out
    }

    /// Whether the cells a stamp raised are still as it left them: false once [`Self::refresh`] read any again
    /// from the voxels (then stamp it anew, without unstamping).
    pub fn stamp_holds(&self, s: &NavStamp) -> bool {
        s.cells.iter().all(|&(i, top, _)| self.top.get(i).is_some_and(|&t| t == top + s.height))
    }

    /// Puts back the cells an obstacle raised ([`Self::stamp`]): it was destroyed, or is stamped again. A cell read
    /// again since ([`Self::stamp_holds`]) keeps what it read.
    pub fn unstamp(&mut self, s: &NavStamp) {
        for &(i, top, made) in s.cells.iter().rev() {
            if self.top.get(i).is_some_and(|&t| t == top + s.height) {
                self.top[i] = top;
                self.made[i] = made;
            }
            if let Some(n) = self.props.get_mut(&i) {
                *n -= 1;
                if *n == 0 {
                    self.props.remove(&i);
                }
            }
        }
    }
}
