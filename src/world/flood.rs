//! The water (P6; js/water.js, iteration 80, at commit 35266ce): each 1 m cell holds a depth over its floor, and the
//! water moves between cells by a shallow-water simulation (virtual pipes: a flow along each side of a cell, pushed
//! by the difference in surface level, never taking more than the cell holds). So it runs downhill, fills a hollow up
//! to its rim and spills over it, and keeps its volume: blow a lake's bank and the lake drains into the land below,
//! blow a river's bank and the river floods the low ground beside it. A river's cells hold their level (it is fed from
//! upstream and drains downstream); the map's edge drains the rest.
//!
//! Here the water is voxels, so the simulation runs on the cells' volumes over them:
//! - a cell (`cell` × `cell` voxel columns, 1 m²) holds the volume of its water voxels;
//! - its level is where that volume stands over its columns' solid tops, the lowest filled first, so a crater dug in
//!   part of a cell takes water as soon as the water is over its floor (the JS's cell is one column of 1 m voxels:
//!   its floor and its level are one);
//! - the pipes push by the difference in level and move volume, as the JS's move depth over 1 m²;
//! - a cell whose level moves by a voxel's step has its water voxels rewritten, at most `write_m3_s` a second, so
//!   the drawn water follows the simulation a little behind it.
//!
//! **Which water is a river.** The JS knows its river cells from the plan of the map; the world here knows only its
//! voxels, so a body of water that touches the map's edge is held at its level (a river, or water fed from off the
//! map), and one inside the map (a lake, a pond) is not: it drains.
//!
//! **Work.** The simulation runs only in a box round the breaches a change opened next to water, which grows while the
//! water reaches its edge, and sleeps when the water not held is still: water at rest costs nothing.

use bevy::math::IVec2;
use serde::Deserialize;

use super::brickmap::{EditKind, VoxelWorld};

/// The water's values: `[water]` in config/game.toml, `hz`, `damp` and `pin` from the rules (`world.water_*`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WaterCfg {
    /// Cubic metres of water the voxels follow the simulation by, at most, a second (the rewrite's cap).
    pub write_m3_s: f32,
    /// Steps of the simulation a second (js `water_hz`).
    pub hz: f32,
    /// How long a flow keeps going, each step (js `water_damp`).
    pub damp: f32,
    /// How fast a river comes back to its level, a second (js `water_pin`).
    pub pin: f32,
}

/// js/water.js: g in the pipes, m/s².
const G: f32 = 9.81;
/// js/water.js: under this depth (m) a cell is dry.
const DRY: f32 = 0.02;
/// js/water.js: the share of its water a cell at the map's edge loses a second.
const EDGE_DRAIN: f32 = 0.6;
/// The box the simulation runs in reaches this many cells past a breach, and grows by as many.
const MARGIN: i32 = 8;
/// The water not held is still when no cell's water moves more than this in a step (m³ on 1 m²) ...
const STILL_M: f32 = 1e-4;
/// ... for this many steps.
const STILL_STEPS: u32 = 40;

/// The water: its cells' volumes, their flows, the box it runs in, and the voxels it still has to rewrite.
#[derive(Clone, Debug, Default)]
pub struct Flood {
    /// Cells a side, and voxel columns a cell a side.
    n: usize,
    cell: usize,
    /// Voxel side, metres.
    vm: f32,
    /// The water's material.
    water: u8,
    /// Per cell, its columns' solid tops (voxels), lowest first: `cell²` a cell.
    tops: Vec<u16>,
    /// Per cell: the water it holds (m³), the level a river's cell holds (m, -1 for the rest).
    vol: Vec<f32>,
    pin: Vec<f32>,
    /// Per cell, the flows out along +x, -x, +z, -z (m³/s over a 1 m side).
    flow: Vec<[f32; 4]>,
    /// Per cell, the top of its water as the voxels show it (voxels, exclusive; 0: none).
    drawn: Vec<i32>,
    /// The box the simulation runs in (cells, `lo` inclusive, `hi` exclusive); empty while asleep.
    lo: IVec2,
    hi: IVec2,
    /// Seconds not yet stepped, and the steps the water not held has been still.
    acc: f32,
    still: u32,
    /// Cells whose voxels are behind the simulation.
    behind: Vec<usize>,
    /// Water voxels written since the start (filled), and taken out.
    pub filled: usize,
    /// See `filled`.
    pub drained: usize,
}

impl Flood {
    /// The water of a world whose water is material `water` and whose voxels are `vm` metres: the cells' volumes from
    /// its water voxels, the bodies that touch the map's edge held at their level.
    pub fn new(world: &VoxelWorld, water: u8, vm: f32) -> Self {
        let [nx, _, nz] = world.dims();
        let cell = ((1.0 / vm).round() as usize).max(1);
        let n = (nx.min(nz) / cell).max(1);
        let mut f = Self { n, cell, vm, water, ..Default::default() };
        let m = cell * cell;
        f.tops = vec![0; n * n * m];
        f.vol = vec![0.0; n * n];
        f.pin = vec![-1.0; n * n];
        f.flow = vec![[0.0; 4]; n * n];
        f.drawn = vec![0; n * n];
        for i in 0..n * n {
            let (top, wet) = f.read_cell(world, i, false);
            f.drawn[i] = top;
            f.vol[i] = wet as f32 * vm.powi(3);
        }
        f.pin_edge_bodies();
        f
    }

    /// Reads cell `i`'s columns: their floors (kept, lowest first), and returns the top of its water (voxels, exclusive,
    /// the highest of its columns'; 0 for none) and its water voxels. A column's floor is its top solid voxel, as the
    /// JS's `hmap`; `from_below`, it is its lowest open voxel (a change dug a hollow under an overhang: the water runs
    /// into it). At the start a map has no hollows, and the top is quicker.
    fn read_cell(&mut self, world: &VoxelWorld, i: usize, from_below: bool) -> (i32, usize) {
        let nx = world.dims()[0];
        let m = self.cell * self.cell;
        let (cx, cz) = (i % self.n * self.cell, i / self.n * self.cell);
        let (mut top, mut wet, mut k) = (0, 0, 0);
        for z in cz..cz + self.cell {
            for x in cx..cx + self.cell {
                let (xi, zi) = (x as i32, z as i32);
                let h = i32::from(world.heights()[x + nx * z]);
                let mut g = h;
                if from_below {
                    g = 0;
                    while g < h && !matches!(world.get(xi, g, zi).0, 0) && world.get(xi, g, zi).0 != self.water {
                        g += 1;
                    }
                } else {
                    while g > 0 && world.get(xi, g - 1, zi).0 == self.water {
                        g -= 1;
                    }
                }
                let mut w = g;
                while w < h && world.get(xi, w, zi).0 == self.water {
                    w += 1;
                }
                if w > g {
                    top = top.max(w);
                    wet += (w - g) as usize;
                }
                self.tops[i * m + k] = g as u16;
                k += 1;
            }
        }
        self.tops[i * m..(i + 1) * m].sort_unstable();
        (top, wet)
    }

    /// The area of a column, m².
    fn col_a(&self) -> f32 {
        self.vm * self.vm
    }

    /// Where `vol` m³ stands over cell `i`'s columns, lowest filled first (metres); its lowest floor when dry.
    fn level_of(&self, i: usize, vol: f32) -> f32 {
        let m = self.cell * self.cell;
        let t = &self.tops[i * m..(i + 1) * m];
        let s = vol / self.col_a();
        let mut sum = 0.0;
        for k in 1..=m {
            sum += f32::from(t[k - 1]) * self.vm;
            let next = if k < m { f32::from(t[k]) * self.vm } else { f32::INFINITY };
            // filling the k lowest columns up to the next one's top takes k × next − sum
            if s <= k as f32 * next - sum {
                return (s + sum) / k as f32;
            }
        }
        (s + sum) / m as f32
    }

    /// The water cell `i` holds when it stands at `level` (m³).
    fn vol_at(&self, i: usize, level: f32) -> f32 {
        let m = self.cell * self.cell;
        self.tops[i * m..(i + 1) * m].iter().map(|&t| (level - f32::from(t) * self.vm).max(0.0)).sum::<f32>() * self.col_a()
    }

    /// Cell `i`'s level now.
    fn level(&self, i: usize) -> f32 {
        self.level_of(i, self.vol[i])
    }

    /// Whether cell `i` holds water (over `DRY` m on a 1 m² cell).
    fn wet(&self, i: usize) -> bool {
        self.vol[i] > DRY * self.col_a() * (self.cell * self.cell) as f32
    }

    /// Holds at its level each body of water (cells joined side by side) that touches the map's edge.
    fn pin_edge_bodies(&mut self) {
        let n = self.n as i32;
        let dry = DRY * self.col_a() * (self.cell * self.cell) as f32;
        let wet = |d: &[f32], i: usize| d[i] > dry;
        let mut seen = vec![false; self.n * self.n];
        for start in 0..self.n * self.n {
            if seen[start] || !wet(&self.vol, start) {
                continue;
            }
            let mut body = vec![start];
            seen[start] = true;
            let mut k = 0;
            let mut edge = false;
            while k < body.len() {
                let c = body[k];
                k += 1;
                let (x, z) = ((c % self.n) as i32, (c / self.n) as i32);
                edge |= x == 0 || z == 0 || x == n - 1 || z == n - 1;
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (xx, zz) = (x + dx, z + dz);
                    if xx < 0 || zz < 0 || xx >= n || zz >= n {
                        continue;
                    }
                    let j = (xx + n * zz) as usize;
                    if !seen[j] && wet(&self.vol, j) {
                        seen[j] = true;
                        body.push(j);
                    }
                }
            }
            if edge {
                for c in body {
                    self.pin[c] = self.level(c);
                }
            }
        }
    }

    /// Whether the water is moving or its voxels are behind it.
    pub fn busy(&self) -> bool {
        self.awake() || !self.behind.is_empty()
    }

    fn awake(&self) -> bool {
        self.hi.x > self.lo.x && self.hi.y > self.lo.y
    }

    /// The logged changes `edits`: the floors of the cells they touched are read again, and a change beside water
    /// (within a cell) wakes the simulation in a box round it.
    pub fn wake(&mut self, world: &VoxelWorld, edits: &[super::brickmap::Edit]) {
        if self.n == 0 {
            return;
        }
        let nx = world.dims()[0];
        let mut cells: Vec<usize> = edits
            .iter()
            .filter(|e| e.kind() == EditKind::Removed || e.kind() == EditKind::Added)
            .filter_map(|e| {
                let c = e.column();
                let (x, z) = (c % nx / self.cell, c / nx / self.cell);
                (x < self.n && z < self.n).then_some(x + self.n * z)
            })
            .collect();
        cells.sort_unstable();
        cells.dedup();
        let n = self.n as i32;
        for i in cells {
            self.read_cell(world, i, true);
            let (x, z) = ((i % self.n) as i32, (i / self.n) as i32);
            let near = (-1..=1).any(|dz| {
                (-1..=1).any(|dx| {
                    let (xx, zz) = (x + dx, z + dz);
                    xx >= 0 && zz >= 0 && xx < n && zz < n && self.wet((xx + n * zz) as usize)
                })
            });
            if near {
                let (a, b) = (IVec2::new(x - MARGIN, z - MARGIN).max(IVec2::ZERO), IVec2::new(x + MARGIN + 1, z + MARGIN + 1).min(IVec2::splat(n)));
                if self.awake() {
                    self.lo = self.lo.min(a);
                    self.hi = self.hi.max(b);
                } else {
                    (self.lo, self.hi) = (a, b);
                }
                self.still = 0;
            }
        }
    }

    /// Runs the simulation `dt` seconds (steps of 1 / `hz`), then rewrites at most `write_m3_s × dt` of the voxels
    /// behind it; returns the voxels written.
    pub fn step(&mut self, world: &mut VoxelWorld, cfg: &WaterCfg, dt: f32) -> usize {
        if self.awake() {
            let h = 1.0 / cfg.hz;
            self.acc = (self.acc + dt).min(h * 3.0);
            while self.acc >= h && self.awake() {
                self.acc -= h;
                self.sim(cfg, h);
            }
        }
        let budget = ((cfg.write_m3_s * dt / self.vm.powi(3)).round() as usize).max(1);
        self.write(world, budget)
    }

    /// One step of `dt` seconds in the box (js/water.js waterStep): the flows out of each wet cell, pushed by the
    /// difference in surface level and scaled down so no cell gives more than it holds; then the volumes, a river's
    /// cells pulled back to their level, the map's edge draining. The box grows where water reaches its edge.
    fn sim(&mut self, cfg: &WaterCfg, dt: f32) {
        let ni = self.n as i32;
        let (lo, hi) = (self.lo, self.hi);
        let inside = |x: i32, z: i32| x >= lo.x && z >= lo.y && x < hi.x && z < hi.y;
        let at = |x: i32, z: i32| (x + ni * z) as usize;
        for z in lo.y..hi.y {
            for x in lo.x..hi.x {
                let i = at(x, z);
                let d = self.vol[i];
                if d <= 1e-6 {
                    self.flow[i] = [0.0; 4];
                    continue;
                }
                let h = self.level(i);
                let mut f = [0.0f32; 4];
                for (k, (dx, dz)) in [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().enumerate() {
                    let (xx, zz) = (x + dx, z + dz);
                    if !inside(xx, zz) {
                        continue;
                    }
                    let j = at(xx, zz);
                    f[k] = (self.flow[i][k] * cfg.damp + dt * G * (h - self.level(j))).max(0.0);
                }
                let s = (f[0] + f[1] + f[2] + f[3]) * dt;
                if s > d {
                    let r = d / s;
                    f.iter_mut().for_each(|v| *v *= r);
                }
                self.flow[i] = f;
            }
        }
        let mut moved = 0.0f32;
        let mut grow = [false; 4];
        for z in lo.y..hi.y {
            for x in lo.x..hi.x {
                let i = at(x, z);
                let fl = |xx: i32, zz: i32, k: usize| if inside(xx, zz) { self.flow[at(xx, zz)][k] } else { 0.0 };
                let inn = fl(x - 1, z, 0) + fl(x + 1, z, 1) + fl(x, z - 1, 2) + fl(x, z + 1, 3);
                let out: f32 = self.flow[i].iter().sum();
                if out == 0.0 && inn == 0.0 && self.vol[i] <= 1e-6 && self.pin[i] < 0.0 {
                    continue;
                }
                let was = self.vol[i];
                let mut d = (was + dt * (inn - out)).max(0.0);
                if self.pin[i] >= 0.0 {
                    let td = self.vol_at(i, self.pin[i]);
                    d += (td - d) * (dt * cfg.pin).min(1.0);
                } else {
                    if x == 0 || z == 0 || x == ni - 1 || z == ni - 1 {
                        d *= 1.0 - (dt * EDGE_DRAIN).min(1.0);
                    }
                    moved = moved.max((d - was).abs());
                }
                self.vol[i] = d;
                if self.wet(i) && d != was {
                    grow[0] |= x == lo.x && lo.x > 0;
                    grow[1] |= x == hi.x - 1 && hi.x < ni;
                    grow[2] |= z == lo.y && lo.y > 0;
                    grow[3] |= z == hi.y - 1 && hi.y < ni;
                }
                let top = if self.wet(i) { (self.level(i) / self.vm).round() as i32 } else { 0 };
                if top != self.drawn[i] && !self.behind.contains(&i) {
                    self.behind.push(i);
                }
            }
        }
        if grow[0] {
            self.lo.x = (self.lo.x - MARGIN).max(0);
        }
        if grow[1] {
            self.hi.x = (self.hi.x + MARGIN).min(ni);
        }
        if grow[2] {
            self.lo.y = (self.lo.y - MARGIN).max(0);
        }
        if grow[3] {
            self.hi.y = (self.hi.y + MARGIN).min(ni);
        }
        self.still = if moved < STILL_M { self.still + 1 } else { 0 };
        if self.still >= STILL_STEPS {
            self.lo = IVec2::ZERO;
            self.hi = IVec2::ZERO;
            self.flow.iter_mut().for_each(|f| *f = [0.0; 4]);
        }
    }

    /// Rewrites the water voxels of the cells behind the simulation, at most `budget` voxels: in each column of a
    /// cell, water from its solid top up to the cell's surface, air above. Returns the voxels written.
    fn write(&mut self, world: &mut VoxelWorld, budget: usize) -> usize {
        let nx = world.dims()[0];
        let mut n = 0;
        while n < budget {
            let Some(&i) = self.behind.first() else { break };
            let top = if self.wet(i) { (self.level(i) / self.vm).round() as i32 } else { 0 };
            let (cx, cz) = (i % self.n * self.cell, i / self.n * self.cell);
            let mut done = true;
            'cols: for z in cz..cz + self.cell {
                for x in cx..cx + self.cell {
                    let (xi, zi) = (x as i32, z as i32);
                    let h = i32::from(world.heights()[x + nx * z]);
                    let mut g = h;
                    while g > 0 && world.get(xi, g - 1, zi).0 == self.water {
                        g -= 1;
                    }
                    // a hollow under an overhang: its open voxels from its bottom
                    let mut b = 0;
                    while b < g && world.get(xi, b, zi).0 != 0 && world.get(xi, b, zi).0 != self.water {
                        b += 1;
                    }
                    if b < g && b < top {
                        g = b;
                    }
                    // water up to the surface over this column's floor, none above it (solid voxels stay)
                    for y in g..top.max(h) {
                        let want = if y < top { self.water } else { 0 };
                        let (m, _) = world.get(xi, y, zi);
                        if m == want || (m != 0 && m != self.water) {
                            continue;
                        }
                        if n >= budget {
                            done = false;
                            break 'cols;
                        }
                        if world.set(xi, y, zi, want, 0).is_ok() {
                            n += 1;
                            if want == 0 {
                                self.drained += 1;
                            } else {
                                self.filled += 1;
                            }
                        }
                    }
                }
            }
            if !done {
                break;
            }
            self.drawn[i] = top;
            self.behind.remove(0);
        }
        n
    }

    /// The water the simulation holds, cubic metres.
    pub fn volume(&self) -> f32 {
        self.vol.iter().sum()
    }

    /// The surface of the water over the voxel column (x, z), metres, if wet.
    pub fn level_at(&self, x: usize, z: usize) -> Option<f32> {
        let (cx, cz) = (x / self.cell.max(1), z / self.cell.max(1));
        (cx < self.n && cz < self.n).then(|| cx + self.n * cz).filter(|&i| self.wet(i)).map(|i| self.level(i))
    }

    /// The current over the voxel column (x, z), metres a second along x and z, if wet: the flow through the cell's
    /// two sides each way (the mean of what leaves by one side and comes in by the other) over the depth it holds.
    pub fn current_at(&self, x: usize, z: usize) -> Option<bevy::math::Vec2> {
        let (cx, cz) = (x / self.cell.max(1), z / self.cell.max(1));
        let n = self.n;
        if cx >= n || cz >= n || self.flow.len() != n * n {
            return None;
        }
        let i = cx + n * cz;
        if !self.wet(i) {
            return None;
        }
        let f = &self.flow;
        let side = |k: usize, back: usize, j: Option<usize>, out: bool| match (j, out) {
            (Some(j), true) => f[i][k] - f[j][back],
            (Some(j), false) => f[j][k] - f[i][back],
            (None, true) => f[i][k],
            (None, false) => -f[i][back],
        };
        let qx = 0.5 * (side(0, 1, (cx + 1 < n).then(|| i + 1), true) + side(0, 1, (cx > 0).then(|| i - 1), false));
        let qz = 0.5 * (side(2, 3, (cz + 1 < n).then(|| i + n), true) + side(2, 3, (cz > 0).then(|| i - n), false));
        let depth = (self.vol[i] / self.col_a() / (self.cell * self.cell) as f32).max(0.05);
        Some(bevy::math::Vec2::new(qx, qz) / depth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::brickmap::VoxelKind;

    const DIRT: u8 = 1;
    const WATER: u8 = 7;
    const VM: f32 = 0.25;

    fn cfg() -> WaterCfg {
        WaterCfg { write_m3_s: 1000.0, hz: 20.0, damp: 0.985, pin: 3.0 }
    }

    /// 96 x 32 x 96 voxels (24 m): dirt up to y 16 (4 m); a pond 6 x 6 m, 1 m deep, in the middle of the west half;
    /// to its east, past a rim 1 m wide, a dry pit 4 x 4 m as deep.
    fn pond() -> VoxelWorld {
        let mut w = VoxelWorld::new([96, 32, 96], 2048).unwrap();
        let mut kinds = [VoxelKind::Empty; 256];
        kinds[DIRT as usize] = VoxelKind::Natural;
        w.set_kinds(kinds);
        w.fill_box([0, 0, 0], [96, 16, 96], DIRT).unwrap();
        w.fill_box([16, 12, 16], [40, 16, 40], WATER).unwrap();
        w.fill_box([44, 12, 20], [60, 16, 36], 0).unwrap();
        w.commit(1);
        w.set_tracking(true);
        w
    }

    fn water_voxels(w: &VoxelWorld) -> usize {
        let [nx, ny, nz] = w.dims();
        let mut n = 0;
        for z in 0..nz as i32 {
            for y in 0..ny as i32 {
                for x in 0..nx as i32 {
                    n += usize::from(w.get(x, y, z).0 == WATER);
                }
            }
        }
        n
    }

    /// Opens the rim between the pond and the pit, then runs the water until it rests (at most 60 s).
    fn breach(w: &mut VoxelWorld, f: &mut Flood) {
        w.fill_box([40, 12, 24], [44, 16, 32], 0).unwrap();
        w.commit(1);
        let mut edits = Vec::new();
        w.take_edits(&mut edits);
        f.wake(w, &edits);
        let mut t = 0.0;
        while f.busy() && t < 60.0 {
            f.step(w, &cfg(), 1.0 / 60.0);
            w.commit(1);
            w.take_edits(&mut edits);
            f.wake(w, &edits);
            t += 1.0 / 60.0;
        }
        assert!(!f.busy(), "at rest within 60 s");
    }

    #[test]
    fn a_ponds_bank_blown_lets_it_drain_into_the_pit_beside_and_its_volume_is_kept() {
        // Arrange
        let mut w = pond();
        let mut f = Flood::new(&w, WATER, VM);
        let (v0, n0) = (f.volume(), water_voxels(&w));
        assert!((v0 - 36.0).abs() < 0.5, "the pond holds 36 m³: {v0}");
        // Act
        breach(&mut w, &mut f);
        // Assert: the pit and the breach took water, the pond went down, the simulation kept its volume, and the
        // voxels follow it within a layer of the wet cells
        assert_eq!(w.get(52, 12, 28).0, WATER, "the pit took water");
        assert_eq!(w.get(28, 15, 28).0, 0, "the pond's top layer went");
        assert!((f.volume() - v0).abs() < 0.05 * v0, "volume kept: {} of {v0}", f.volume());
        let n1 = water_voxels(&w);
        assert!((n1 as f32 - n0 as f32).abs() < 0.15 * n0 as f32, "the voxels follow: {n1} of {n0}");
        let q = |l: Option<f32>| l.map(|l| (l * 4.0).round());
        assert_eq!(q(f.level_at(52, 28)), q(f.level_at(28, 28)), "one level");
    }

    #[test]
    fn a_body_of_water_at_the_maps_edge_holds_its_level_and_fills_the_pit() {
        // Arrange: the pond reaches the map's west edge: it is fed from off the map
        let mut w = pond();
        w.fill_box([0, 12, 16], [16, 16, 40], WATER).unwrap();
        w.commit(1);
        let mut f = Flood::new(&w, WATER, VM);
        // Act
        breach(&mut w, &mut f);
        // Assert: full to the old surface in the pit, the pond as it was
        for y in 12..16 {
            assert_eq!(w.get(52, y, 28).0, WATER, "the pit full at y {y}");
        }
        assert_eq!(w.get(28, 15, 28).0, WATER, "the river's level held");
        assert_eq!(w.get(52, 16, 28).0, 0, "nothing over the surface");
    }

    #[test]
    fn a_pit_no_water_reaches_stays_dry_and_the_water_sleeps() {
        let mut w = pond();
        let mut f = Flood::new(&w, WATER, VM);
        w.fill_box([80, 8, 80], [88, 16, 88], 0).unwrap();
        w.commit(1);
        let mut edits = Vec::new();
        w.take_edits(&mut edits);
        f.wake(&w, &edits);
        assert!(!f.busy(), "a change far from water wakes nothing");
        assert_eq!(f.step(&mut w, &cfg(), 1.0 / 60.0), 0);
        assert_eq!(w.get(84, 10, 84).0, 0);
    }
}
