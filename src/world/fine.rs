//! The structures on their fine grid (porting phase 9c; js/structs.js @35266ce): each built thing of a big map (a
//! house, a silo, a pylon, a fence) is a dense box of fine cells, `F` a metre (4: 25 cm, the voxel's side), over the
//! 1 m columns it holds. It is built in its own box as the JS builds it (`newStruct`, `sset`, `fbox`, `fbeam`,
//! `fhole`, `carveSphere`, `fineCylinder`, `fineCar`), then written into the voxel world after the columns
//! ([`Fine::stamp`]): what hangs on nothing goes first (`dropLoose`), the rest is written whole and becomes a zone of
//! the collapses.
//!
//! The fine materials keep the JS's numbers (`FM`); the world's ids are `16 + FM` (config/game.toml), found by name.

use super::{
    brickmap::{BrickmapError, VoxelKind, VoxelWorld},
    collapse::Zone,
    materials::MaterialTable,
    noise::{LandRng, hash2},
};

/// The fine materials (js/structs.js `FM`): 0 is air.
pub mod fm {
    /// Concrete.
    pub const CONC: u8 = 1;
    /// Brick.
    pub const BRICK: u8 = 2;
    /// Plaster.
    pub const PLAST: u8 = 3;
    /// Mud brick.
    pub const ADOBE: u8 = 4;
    /// Wood, planks.
    pub const WOOD: u8 = 5;
    /// Sheet metal.
    pub const METAL: u8 = 6;
    /// Rusty metal.
    pub const RUST: u8 = 7;
    /// Concrete rubble.
    pub const RUBC: u8 = 8;
    /// Brick rubble.
    pub const RUBB: u8 = 9;
    /// Beams, boards.
    pub const BEAM: u8 = 10;
    /// Roof tiles.
    pub const TILE: u8 = 11;
    /// Sandbags.
    pub const BAG: u8 = 12;
    /// Hay.
    pub const HAY: u8 = 13;
    /// Canvas, tarps.
    pub const CLOTH: u8 = 14;
    /// Hazard stripes.
    pub const STRIPE: u8 = 15;
    /// Raider paint.
    pub const RAID: u8 = 16;
    /// Junk.
    pub const JUNK: u8 = 17;
    /// Glass, insulators.
    pub const GLASS: u8 = 18;
    /// Tyres.
    pub const TYRE: u8 = 19;
    /// A bridge's planks.
    pub const DECK: u8 = 20;
    /// Asphalt.
    pub const ASPH: u8 = 21;
    /// Riveted steel.
    pub const STEEL: u8 = 22;
    /// A sidewalk's slabs.
    pub const PAVE: u8 = 23;
}

/// The fine materials' names in config/game.toml, by FM index.
pub const FM_NAMES: [&str; 24] = [
    "", "CONC", "BRICK", "PLAST", "ADOBE", "WOOD", "METAL", "RUST", "RUBC", "RUBB", "BEAM", "TILE", "BAG", "HAY", "CLOTH", "STRIPE",
    "RAID", "JUNK", "GLASS", "TYRE", "DECK", "ASPH", "STEEL", "PAVE",
];

/// How hard each fine material is to blow away (js/structs.js `FMH`): `carveSphere` multiplies its radius.
pub const FMH: [f64; 24] =
    [0.0, 0.62, 0.72, 0.8, 0.9, 1.1, 0.75, 0.8, 1.05, 1.05, 0.55, 1.0, 1.15, 1.3, 1.4, 0.78, 0.78, 1.15, 1.5, 1.1, 1.0, 0.62, 0.7, 0.62];

/// The world's voxel id of each fine material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FineIds(pub [u8; 24]);

impl FineIds {
    /// Looks every name up; the error names the first one missing.
    pub fn resolve(t: &MaterialTable) -> Result<Self, String> {
        let mut ids = [0u8; 24];
        for (i, name) in FM_NAMES.iter().enumerate().skip(1) {
            ids[i] = t.id_of(name).ok_or_else(|| format!("no material named {name}"))?;
        }
        Ok(Self(ids))
    }
}

/// JS `Math.round`: halves go up.
pub fn jround(x: f64) -> i32 {
    (x + 0.5).floor() as i32
}

/// One structure on its fine grid (js/structs.js `newStruct`): the 1 m box from (x0, z0), `w` × `d` columns, its ground
/// floor at height `g` (metres) and its box from `yb` (`g` less the foundation).
#[derive(Clone, Debug)]
pub struct Fine {
    /// Shown in the log (the zone's name).
    pub name: String,
    /// The box's corner, metres (1 m cells).
    pub x0: i32,
    /// See `x0`.
    pub z0: i32,
    /// The box's side, 1 m cells.
    pub w: i32,
    /// See `w`.
    pub d: i32,
    /// The ground floor's height, metres.
    pub g: i32,
    /// The box's bottom, metres.
    pub yb: i32,
    /// Fine cells a metre.
    pub f: i32,
    /// The box in fine cells.
    pub sx: i32,
    /// See `sx`.
    pub sy: i32,
    /// See `sx`.
    pub sz: i32,
    /// The fine cells (FM), x fastest, then z, then y (as the JS).
    pub cells: Vec<u8>,
    /// The 1 m columns of the box it holds (the others another structure holds, or they are off the map).
    pub own: Vec<bool>,
    /// An object (a fence, a pylon, a wreck): no storeys.
    pub obj: bool,
    /// Its slabs as bands of fine heights in the box, bottom to top (a house's floors; empty for an object).
    pub slabs: Vec<[i32; 2]>,
    /// A house's plan of elements (production/piano-correzioni-collaudo.md A1), in its own fine cells (the stamp
    /// moves it into the world).
    pub plan: Option<crate::world::elements::Plan>,
    /// B6 (js/structs.js `S.tint`): the building's own shade of one material, its fine material and 0xRRGGBB; the
    /// cells of that material are stamped as that shade.
    pub tint: Option<(u8, u32)>,
    /// A bridge's kind (design/bridge-rules.md P8): its materials stand hits this many times their own integrity, each
    /// stamped as a variant of its own.
    pub tough: Option<f32>,
    /// T9 (phase 10): what ruined it, for a ruined house (None: whole, or no house).
    pub event: Option<RuinEvent>,
}

/// T9 (phase 10): the event that explains a ruin's damage (The Last of Us Part II: every ruin has its story).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuinEvent {
    /// Shelled: breaches and shell holes, worst on the side that faced the guns, the roof in from that end.
    Shelling,
    /// Burnt out: roof, timbers and shutters gone, the floors burnt through, the walls standing and blackened.
    Fire,
    /// Fallen in (a pillar or a footing gave way): a corner down, slabs sagging, no shell holes.
    Collapse,
    /// Abandoned to the weather: the roof in from the middle, the walls' tops worn down evenly, plaster spalled,
    /// timber rotted.
    Neglect,
}

impl Fine {
    /// Fine cell (x, y, z) of the box, 0 outside it.
    pub fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        if x < 0 || y < 0 || z < 0 || x >= self.sx || y >= self.sy || z >= self.sz {
            0
        } else {
            self.cells[(x + self.sx * (z + self.sz * y)) as usize]
        }
    }

    /// Sets a fine cell, inside the box and in a column the structure holds (js/structs.js `sset`).
    pub fn set(&mut self, x: i32, y: i32, z: i32, m: u8) {
        if x < 0 || y < 0 || z < 0 || x >= self.sx || y >= self.sy || z >= self.sz {
            return;
        }
        if !self.own[((x / self.f) + self.w * (z / self.f)) as usize] {
            return;
        }
        self.cells[(x + self.sx * (z + self.sz * y)) as usize] = m;
    }

    /// Fills the box between world points a and b (metres) with `m`: the fine cells whose centres fall inside
    /// (js/structs.js `fbox`).
    #[allow(clippy::too_many_arguments)]
    pub fn fbox(&mut self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64, m: u8) {
        let f = f64::from(self.f);
        let r = |v: f64| jround(v * f);
        let (y0, y1) = (r(ay - f64::from(self.yb)).max(0), r(by - f64::from(self.yb)).min(self.sy));
        let (z0, z1) = (r(az - f64::from(self.z0)).max(0), r(bz - f64::from(self.z0)).min(self.sz));
        let (x0, x1) = (r(ax - f64::from(self.x0)).max(0), r(bx - f64::from(self.x0)).min(self.sx));
        for fy in y0..y1 {
            for fz in z0..z1 {
                for fx in x0..x1 {
                    self.set(fx, fy, fz, m);
                }
            }
        }
    }

    /// A beam `s` metres thick from world point a to b, its cells joined face to face (js/structs.js `fbeam`).
    #[allow(clippy::too_many_arguments)]
    pub fn fbeam(&mut self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64, s: f64, m: u8) {
        let f = f64::from(self.f);
        let k = jround(s * f).max(1);
        let o = k >> 1;
        let n = ((bx - ax).hypot(by - ay).hypot(bz - az) * f * 3.0).ceil() as i32 + 1;
        let (x0, yb, z0) = (f64::from(self.x0), f64::from(self.yb), f64::from(self.z0));
        let cell = |t: f64| {
            [((ax + (bx - ax) * t - x0) * f).floor() as i32, ((ay + (by - ay) * t - yb) * f).floor() as i32, ((az + (bz - az) * t - z0) * f).floor() as i32]
        };
        let put = |s: &mut Self, c: [i32; 3]| {
            for dy in 0..k {
                for dz in 0..k {
                    for dx in 0..k {
                        s.set(c[0] + dx - o, c[1] + dy - o, c[2] + dz - o, m);
                    }
                }
            }
        };
        let mut p: Option<[i32; 3]> = None;
        for i in 0..=n {
            let c = cell(f64::from(i) / f64::from(n));
            match p {
                None => put(self, c),
                Some(mut q) => {
                    for a in 0..3 {
                        while q[a] != c[a] {
                            q[a] += (c[a] - q[a]).signum();
                            put(self, q);
                        }
                    }
                }
            }
            p = Some(c);
        }
    }

    /// A hole of radius `r` (metres) punched through around world point c, its ragged edge gone to rust
    /// (js/biomes.js `fhole`).
    pub fn fhole(&mut self, cx: f64, cy: f64, cz: f64, r: f64, rng: &mut LandRng) {
        let f = f64::from(self.f);
        let rr = ((r + 0.3) * f).ceil() as i32;
        let ix = ((cx - f64::from(self.x0)) * f).floor() as i32;
        let iy = ((cy - f64::from(self.yb)) * f).floor() as i32;
        let iz = ((cz - f64::from(self.z0)) * f).floor() as i32;
        let ns = (rng.next_f64() * 9999.0).floor() as i32;
        for dy in -rr..=rr {
            for dz in -rr..=rr {
                for dx in -rr..=rr {
                    let (x, y, z) = (ix + dx, iy + dy, iz + dz);
                    if self.get(x, y, z) == 0 {
                        continue;
                    }
                    let d = f64::from(dx).hypot(f64::from(dy)).hypot(f64::from(dz)) / f - (hash2(x * 7 + y, z, ns) - 0.5) * 0.3;
                    if d < r {
                        self.set(x, y, z, 0);
                    } else if d < r + 0.3 {
                        self.set(x, y, z, fm::RUST);
                    }
                }
            }
        }
    }

    /// Carves a sphere of radius `r` fine cells round fine point c, each material by its hardness (`FMH`), its edge
    /// ragged with `noisy` (js/structs.js `carveSphere`). Returns the cells gone.
    pub fn carve_sphere(&mut self, cx: f64, cy: f64, cz: f64, r: f64, noisy: bool) -> u32 {
        let rr = (r * 1.2).ceil();
        let mut n = 0;
        let (y0, y1) = ((cy - rr).floor().max(0.0) as i32, f64::from(self.sy - 1).min(cy + rr));
        let (z0, z1) = ((cz - rr).floor().max(0.0) as i32, f64::from(self.sz - 1).min(cz + rr));
        let (x0, x1) = ((cx - rr).floor().max(0.0) as i32, f64::from(self.sx - 1).min(cx + rr));
        let mut fy = y0;
        while f64::from(fy) <= y1 {
            let mut fz = z0;
            while f64::from(fz) <= z1 {
                let mut fx = x0;
                while f64::from(fx) <= x1 {
                    let l = (fx + self.sx * (fz + self.sz * fy)) as usize;
                    let m = self.cells[l];
                    if m != 0 {
                        let (dx, dy, dz) = (f64::from(fx) + 0.5 - cx, f64::from(fy) + 0.5 - cy, f64::from(fz) + 0.5 - cz);
                        let k = if noisy { 0.8 + hash2(fx * 3 + fy * 7, fz * 5 - fy, 41) * 0.4 } else { 1.0 };
                        let rm = r * FMH[m as usize] * k;
                        if dx * dx + dy * dy + dz * dz <= rm * rm {
                            self.cells[l] = 0;
                            n += 1;
                        }
                    }
                    fx += 1;
                }
                fz += 1;
            }
            fy += 1;
        }
        n
    }

    /// Writes the structure into the world (voxels of 1 / `f` m): first the cells that hang on nothing go (js/structs.js
    /// `dropLoose`: a cell stands on natural ground or on what is already built under or beside it, or through its six
    /// neighbours on one that does), then the rest is written over whatever is there. Returns its zone, `None` when
    /// nothing of it is left.
    pub fn stamp(&self, w: &mut VoxelWorld, ids: &FineIds) -> Result<Option<Zone>, BrickmapError> {
        let (sx, sy, sz) = (self.sx, self.sy, self.sz);
        let n = (sx * sy * sz) as usize;
        let sxz = (sx * sz) as usize;
        let (ox, oy, oz) = (self.x0 * self.f, self.yb * self.f, self.z0 * self.f);
        let mut seen = vec![false; n];
        let mut q: Vec<usize> = Vec::new();
        for fy in 0..sy {
            for fz in 0..sz {
                for fx in 0..sx {
                    let l = (fx + sx * (fz + sz * fy)) as usize;
                    if self.cells[l] == 0 {
                        continue;
                    }
                    let (x, y, z) = (ox + fx, oy + fy, oz + fz);
                    // on the ground or on something built under it (y 0 is the world's floor)
                    let free_below = fy == 0 || self.cells[l - sxz] == 0;
                    let mut anchored = free_below && (y == 0 || w.kind(w.get(x, y - 1, z).0) != VoxelKind::Empty);
                    // leaning on something built beside it, outside its own cells
                    if !anchored {
                        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            let (nx, nz) = (fx + dx, fz + dz);
                            let mine = nx >= 0 && nz >= 0 && nx < sx && nz < sz && self.cells[(nx + sx * (nz + sz * fy)) as usize] != 0;
                            if !mine && w.kind(w.get(x + dx, y, z + dz).0) == VoxelKind::Built {
                                anchored = true;
                                break;
                            }
                        }
                    }
                    if anchored {
                        seen[l] = true;
                        q.push(l);
                    }
                }
            }
        }
        let mut h = 0;
        while h < q.len() {
            let l = q[h];
            h += 1;
            let fx = (l % sx as usize) as i32;
            let fz = ((l / sx as usize) % sz as usize) as i32;
            let fy = (l / sxz) as i32;
            let mut next = [None; 6];
            if fx > 0 {
                next[0] = Some(l - 1);
            }
            if fx < sx - 1 {
                next[1] = Some(l + 1);
            }
            if fz > 0 {
                next[2] = Some(l - sx as usize);
            }
            if fz < sz - 1 {
                next[3] = Some(l + sx as usize);
            }
            if fy > 0 {
                next[4] = Some(l - sxz);
            }
            if fy < sy - 1 {
                next[5] = Some(l + sxz);
            }
            for k in next.into_iter().flatten() {
                if self.cells[k] != 0 && !seen[k] {
                    seen[k] = true;
                    q.push(k);
                }
            }
        }
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for (l, &m) in self.cells.iter().enumerate() {
            if m == 0 || !seen[l] {
                continue;
            }
            let fx = (l % sx as usize) as i32;
            let fz = ((l / sx as usize) % sz as usize) as i32;
            let fy = (l / sxz) as i32;
            let p = [ox + fx, oy + fy, oz + fz];
            w.set(p[0], p[1], p[2], ids.0[m as usize], 0)?;
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a] + 1);
            }
        }
        if lo[0] == i32::MAX {
            return Ok(None);
        }
        let slabs = self.slabs.iter().map(|s| [oy + s[0], oy + s[1]]).filter(|s| s[1] <= hi[1]).collect();
        // its ground floor, inside what was written (an object's lowest columns may be another structure's)
        let base = (self.g * self.f).clamp(lo[1], hi[1]);
        let plan = self.plan.clone().map(|mut p| {
            p.org = [ox, oy, oz];
            std::sync::Arc::new(p)
        });
        Ok(Some(Zone { name: self.name.clone(), lo, hi, base, slabs, plan }))
    }
}
