//! The buildings (P3; the voxel spike's worldgen.rs, S4-SOLVER.md section 14 point 1): written into the generated map
//! after the columns, each with its zone for the collapse solver.
//!
//! - **The test row** (the spike's S4 structures): the 12-storey tower (a concrete frame of 2 m pillars every 4 m with
//!   brick infill and ribbon windows), the brick house (two storeys, wooden floors, a stepped tiled gable roof) and the
//!   wooden water tower (four legs with rings and braces, a deck, a round tank). Each goes on the nearest flat, dry
//!   footprint to its place in `[structures]`.
//! - **Box buildings**: random footprints on flat dry ground, apart from each other and from the middle of the map
//!   (where the tank starts), 1-4 storeys of brick, plaster or concrete walls with windows, a door and concrete slabs.
//!
//! The geometry is the spike's after its S4.2 decision (the generator's geometry changes, the JS rules stay): pillars
//! of 2 m in the tower, a row of inner pillars in buildings longer than 12 m, no sliver of wall beside a door, wooden
//! braces whose steps share a face.

use serde::Deserialize;

use super::{
    brickmap::{BrickmapError, VoxelWorld},
    collapse::{Zone, splitmix},
    materials::{GroundIds, MaterialTable},
};

/// `[structures]` of config/game.toml: the spike's `[map]` building values (spike.toml, S4.2), in metres.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StructuresCfg {
    /// Box buildings to place, and the tries at most.
    pub buildings: u32,
    /// See `buildings`.
    pub place_tries: u32,
    /// Side of a box building, metres: between these.
    pub building_min_m: f32,
    /// See `building_min_m`.
    pub building_max_m: f32,
    /// Storeys of a box building: between these.
    pub floors_min: u32,
    /// See `floors_min`.
    pub floors_max: u32,
    /// Storey height, wall and slab thickness.
    pub storey_m: f32,
    /// See `storey_m`.
    pub wall_m: f32,
    /// See `storey_m`.
    pub slab_m: f32,
    /// Windows: width, height, sill, spacing.
    pub window_w_m: f32,
    /// See `window_w_m`.
    pub window_h_m: f32,
    /// See `window_w_m`.
    pub window_sill_m: f32,
    /// See `window_w_m`.
    pub window_step_m: f32,
    /// The door: width, height, and the least wall kept beside it on the ground floor.
    pub door_w_m: f32,
    /// See `door_w_m`.
    pub door_h_m: f32,
    /// See `door_w_m`.
    pub door_clear_m: f32,
    /// A footprint is flat when its ground varies by no more than this.
    pub flat_tol_m: f32,
    /// Gap between buildings, margin from the map's edge, and ground over the water a footprint needs.
    pub building_gap_m: f32,
    /// See `building_gap_m`.
    pub edge_margin_m: f32,
    /// See `building_gap_m`.
    pub shore_m: f32,
    /// No box building within this of the map's middle (the tank's start).
    pub clear_middle_m: f32,
    /// Where the test row stands (fractions of the map, x and z), the gap between its structures, and how far each
    /// looks for flat ground.
    pub test_row: [f32; 2],
    /// See `test_row`.
    pub test_gap_m: f32,
    /// See `test_row`.
    pub search_m: f32,
    /// The tower: side, storeys, pillar side and spacing, infill thickness.
    pub tower_size_m: f32,
    /// See `tower_size_m`.
    pub tower_floors: u32,
    /// See `tower_size_m`.
    pub pillar_m: f32,
    /// See `tower_size_m`.
    pub pillar_step_m: f32,
    /// See `tower_size_m`.
    pub infill_m: f32,
    /// A box building with a side over this gets a row of inner pillars of `inner_pillar_m`.
    pub inner_pillar_over_m: f32,
    /// See `inner_pillar_over_m`.
    pub inner_pillar_m: f32,
    /// The house: width, depth, storeys.
    pub house_w_m: f32,
    /// See `house_w_m`.
    pub house_d_m: f32,
    /// See `house_w_m`.
    pub house_floors: u32,
    /// The water tower: leg side, span, height, ring spacing, deck side, tank radius and height.
    pub wt_leg_m: f32,
    /// See `wt_leg_m`.
    pub wt_span_m: f32,
    /// See `wt_leg_m`.
    pub wt_height_m: f32,
    /// See `wt_leg_m`.
    pub wt_ring_m: f32,
    /// See `wt_leg_m`.
    pub wt_deck_m: f32,
    /// See `wt_leg_m`.
    pub wt_tank_r_m: f32,
    /// See `wt_leg_m`.
    pub wt_tank_h_m: f32,
}

/// The built materials the generator writes, resolved by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltIds {
    /// Concrete, brick, plaster, wood, beams, roof tiles, a deck.
    pub conc: u8,
    /// See `conc`.
    pub brick: u8,
    /// See `conc`.
    pub plast: u8,
    /// See `conc`.
    pub wood: u8,
    /// See `conc`.
    pub beam: u8,
    /// See `conc`.
    pub tile: u8,
    /// See `conc`.
    pub deck: u8,
}

impl BuiltIds {
    /// Looks every name up; the error names the first one missing.
    pub fn resolve(t: &MaterialTable) -> Result<Self, String> {
        let id = |name: &str| t.id_of(name).ok_or_else(|| format!("no material named {name}"));
        Ok(Self {
            conc: id("CONC")?,
            brick: id("BRICK")?,
            plast: id("PLAST")?,
            wood: id("WOOD")?,
            beam: id("BEAM")?,
            tile: id("TILE")?,
            deck: id("DECK")?,
        })
    }
}

/// The ground of every column: the top of its ground under any water (voxels, top + 1) and whether water is over it.
struct Ground {
    nx: usize,
    h: Vec<i32>,
    wet: Vec<bool>,
}

impl Ground {
    fn read(w: &VoxelWorld, water: u8) -> Self {
        let [nx, _, nz] = w.dims();
        let mut h = vec![0; nx * nz];
        let mut wet = vec![false; nx * nz];
        for z in 0..nz {
            for x in 0..nx {
                let i = x + nx * z;
                let mut g = i32::from(w.heights()[i]);
                while g > 0 && w.get(x as i32, g - 1, z as i32).0 == water {
                    g -= 1;
                    wet[i] = true;
                }
                h[i] = g;
            }
        }
        Self { nx, h, wet }
    }

    /// Lowest and highest ground under [x0, x1) × [z0, z1), and whether any of it is under water.
    fn range(&self, x0: i32, z0: i32, x1: i32, z1: i32) -> (i32, i32, bool) {
        let (mut lo, mut hi, mut wet) = (i32::MAX, i32::MIN, false);
        for z in z0..z1 {
            for x in x0..x1 {
                let i = x as usize + self.nx * z as usize;
                lo = lo.min(self.h[i]);
                hi = hi.max(self.h[i]);
                wet |= self.wet[i];
            }
        }
        (lo, hi, wet)
    }
}

/// Voxels of `m` metres.
fn v(m: f32, vm: f32) -> i32 {
    (m / vm).round() as i32
}

/// The generator: the world, the rules, the materials, the ground, and the zones made so far.
struct Builder<'a> {
    w: &'a mut VoxelWorld,
    c: &'a StructuresCfg,
    id: BuiltIds,
    vm: f32,
    g: Ground,
    water_v: i32,
    zones: Vec<Zone>,
}

impl Builder<'_> {
    fn fill(&mut self, lo: [i32; 3], hi: [i32; 3], m: u8) -> Result<(), BrickmapError> {
        self.w.fill_box(lo, hi, m)
    }

    /// Whether a footprint (voxels) is flat and dry, inside the map, and `gap` away from every zone; and its ground.
    fn fits(&self, (x0, z0, x1, z1): (i32, i32, i32, i32), gap: i32, top_m: f32) -> Option<(i32, i32)> {
        let [nx, ny, nz] = self.w.dims().map(|d| d as i32);
        let margin = v(self.c.edge_margin_m, self.vm);
        if x0 < margin || z0 < margin || x1 > nx - margin || z1 > nz - margin {
            return None;
        }
        if self.zones.iter().any(|q| x0 - gap < q.hi[0] && q.lo[0] < x1 + gap && z0 - gap < q.hi[2] && q.lo[2] < z1 + gap) {
            return None;
        }
        let (lo, hi, wet) = self.g.range(x0, z0, x1, z1);
        let fits = hi - lo <= v(self.c.flat_tol_m, self.vm)
            && !wet
            && lo > self.water_v + v(self.c.shore_m, self.vm)
            && hi + v(top_m, self.vm) < ny;
        fits.then_some((lo, hi))
    }

    /// The nearest flat, dry footprint of `w` × `d` voxels to (cx, cz) voxels, looking out `search_m`.
    fn place(&self, cx: i32, cz: i32, w: i32, d: i32, top_m: f32) -> Option<((i32, i32, i32, i32), (i32, i32))> {
        let reach = v(self.c.search_m, self.vm);
        let step = v(1.0, self.vm).max(1);
        let gap = v(self.c.building_gap_m, self.vm);
        let mut best: Option<(i32, (i32, i32, i32, i32), (i32, i32))> = None;
        for dz in (-reach..=reach).step_by(step as usize) {
            for dx in (-reach..=reach).step_by(step as usize) {
                let d2 = dx * dx + dz * dz;
                if d2 > reach * reach || best.as_ref().is_some_and(|b| b.0 <= d2) {
                    continue;
                }
                let (x0, z0) = (cx + dx - w / 2, cz + dz - d / 2);
                let fp = (x0, z0, x0 + w, z0 + d);
                if let Some(g) = self.fits(fp, gap, top_m) {
                    best = Some((d2, fp, g));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// A box building: a concrete foundation up to the highest ground under it, then storeys of walls with windows,
    /// a slab under each and one on top; a door on side `door` (0 -z, 1 +x, 2 +z, 3 -x).
    #[allow(clippy::too_many_arguments)]
    fn box_building(
        &mut self, name: String, (x0, z0, x1, z1): (i32, i32, i32, i32), (lo, g): (i32, i32), floors: u32, wall_mat: u8,
        slab_mat: u8, door: u32,
    ) -> Result<Zone, BrickmapError> {
        let (c, vm, conc) = (self.c.clone(), self.vm, self.id.conc);
        let (st, wl, sl) = (v(c.storey_m, vm), v(c.wall_m, vm).max(1), v(c.slab_m, vm).max(1));
        let (ww, wh, sill, step) = (v(c.window_w_m, vm), v(c.window_h_m, vm), v(c.window_sill_m, vm), v(c.window_step_m, vm).max(1));
        let (dw, clear, dh) = (v(c.door_w_m, vm), v(c.door_clear_m, vm), v(c.door_h_m, vm));
        let (mx, mz) = ((x0 + x1) / 2, (z0 + z1) / 2);
        self.fill([x0, lo, z0], [x1, g, z1], conc)?;
        let mut slabs = Vec::with_capacity(floors as usize + 1);
        for f in 0..floors as i32 {
            let y = g + f * st;
            self.fill([x0, y, z0], [x1, y + sl, z1], slab_mat)?;
            slabs.push([y, y + sl]);
            let (ya, yb) = (y + sl, y + st);
            self.fill([x0, ya, z0], [x1, yb, z0 + wl], wall_mat)?;
            self.fill([x0, ya, z1 - wl], [x1, yb, z1], wall_mat)?;
            self.fill([x0, ya, z0], [x0 + wl, yb, z1], wall_mat)?;
            self.fill([x1 - wl, ya, z0], [x1, yb, z1], wall_mat)?;
            // The row of inner concrete pillars, so no slab reaches past the concrete's overhang.
            let (lx, lz) = (x1 - x0, z1 - z0);
            if lx.max(lz) as f32 * vm > c.inner_pillar_over_m {
                let ip = v(c.inner_pillar_m, vm).max(1);
                let len = lx.max(lz);
                let n = (len as f32 * vm / c.pillar_step_m).round().max(2.0) as i32;
                for k in 1..n {
                    let at = len * k / n - ip / 2;
                    let (px, pz) = if lx >= lz { (x0 + at, mz - ip / 2) } else { (mx - ip / 2, z0 + at) };
                    self.fill([px, ya, pz], [px + ip, yb, pz + ip], conc)?;
                }
            }
            // Windows every window_step, the corners kept; on the ground floor none that would leave less than
            // door_clear of wall beside the door (a sliver one voxel wide was crushed at rest by the lintel).
            let (wy0, wy1) = (ya + sill, (ya + sill + wh).min(yb - 1));
            let by_door = |side: u32, a: i32| {
                let centre = if side % 2 == 0 { mx } else { mz };
                f == 0 && door % 4 == side && a < centre + dw / 2 + clear && a + ww > centre - dw / 2 - clear
            };
            let mut x = x0 + wl + step / 2;
            while x + ww <= x1 - wl {
                if !by_door(0, x) {
                    self.fill([x, wy0, z0], [x + ww, wy1, z0 + wl], 0)?;
                }
                if !by_door(2, x) {
                    self.fill([x, wy0, z1 - wl], [x + ww, wy1, z1], 0)?;
                }
                x += step;
            }
            let mut z = z0 + wl + step / 2;
            while z + ww <= z1 - wl {
                if !by_door(3, z) {
                    self.fill([x0, wy0, z], [x0 + wl, wy1, z + ww], 0)?;
                }
                if !by_door(1, z) {
                    self.fill([x1 - wl, wy0, z], [x1, wy1, z + ww], 0)?;
                }
                z += step;
            }
            if f == 0 {
                let (a, b) = match door % 4 {
                    0 => ([mx - dw / 2, ya, z0], [mx + dw / 2, ya + dh, z0 + wl]),
                    1 => ([x1 - wl, ya, mz - dw / 2], [x1, ya + dh, mz + dw / 2]),
                    2 => ([mx - dw / 2, ya, z1 - wl], [mx + dw / 2, ya + dh, z1]),
                    _ => ([x0, ya, mz - dw / 2], [x0 + wl, ya + dh, mz + dw / 2]),
                };
                self.fill(a, b, 0)?;
            }
        }
        let top = g + floors as i32 * st;
        self.fill([x0, top, z0], [x1, top + sl, z1], slab_mat)?;
        slabs.push([top, top + sl]);
        Ok(Zone { name, lo: [x0, lo, z0], hi: [x1, top + sl, z1], base: g, slabs, plan: None })
    }

    /// The 12-storey tower of S4: a concrete frame (pillars and slabs) with brick infill and ribbon windows.
    fn tower(&mut self, (x0, z0, x1, z1): (i32, i32, i32, i32), (lo, g): (i32, i32)) -> Result<Zone, BrickmapError> {
        let (c, vm, id) = (self.c.clone(), self.vm, self.id);
        let s = x1 - x0;
        let (st, sl, p, inf) = (v(c.storey_m, vm), v(c.slab_m, vm).max(1), v(c.pillar_m, vm), v(c.infill_m, vm).max(1));
        let (sill, wh) = (v(c.window_sill_m, vm), v(c.window_h_m, vm));
        let n = ((c.tower_size_m - c.pillar_m) / c.pillar_step_m).round().max(1.0) as i32;
        let pos: Vec<i32> = (0..=n).map(|k| (s - p) * k / n).collect();
        self.fill([x0, lo, z0], [x1, g, z1], id.conc)?;
        let mut slabs = Vec::with_capacity(c.tower_floors as usize + 1);
        for f in 0..c.tower_floors as i32 {
            let y = g + f * st;
            self.fill([x0, y, z0], [x1, y + sl, z1], id.conc)?;
            slabs.push([y, y + sl]);
            let (ya, yb) = (y + sl, y + st);
            for (lo_y, hi_y) in [(ya, ya + sill), (ya + sill + wh, yb)] {
                self.fill([x0, lo_y, z0], [x1, hi_y, z0 + inf], id.brick)?;
                self.fill([x0, lo_y, z1 - inf], [x1, hi_y, z1], id.brick)?;
                self.fill([x0, lo_y, z0], [x0 + inf, hi_y, z1], id.brick)?;
                self.fill([x1 - inf, lo_y, z0], [x1, hi_y, z1], id.brick)?;
            }
            for &px in &pos {
                for &pz in &pos {
                    self.fill([x0 + px, ya, z0 + pz], [x0 + px + p, yb, z0 + pz + p], id.conc)?;
                }
            }
        }
        let top = g + c.tower_floors as i32 * st;
        self.fill([x0, top, z0], [x1, top + sl, z1], id.conc)?;
        slabs.push([top, top + sl]);
        Ok(Zone { name: "torre 12 piani".into(), lo: [x0, lo, z0], hi: [x1, top + sl, z1], base: g, slabs, plan: None })
    }

    /// The brick house of S4: two storeys, wooden floors, a stepped tiled gable roof on brick gable ends.
    fn house(&mut self, fp: (i32, i32, i32, i32), ground: (i32, i32)) -> Result<Zone, BrickmapError> {
        let (x0, z0, x1, z1) = fp;
        let (floors, id) = (self.c.house_floors, self.id);
        let mut zone = self.box_building("casa di mattoni".into(), fp, ground, floors, id.brick, id.beam, 0)?;
        // Roof: layer k is a voxel higher and a voxel in from each eave, two voxels deep, so it rests on the one below.
        let wl = v(self.c.wall_m, self.vm).max(1);
        let mut y = zone.hi[1];
        let mut k = 0;
        while z0 + k + 2 <= z1 - k - 2 {
            let (a, b) = (z0 + k, z1 - k);
            if b - a <= 4 {
                self.fill([x0, y, a], [x1, y + 1, b], id.tile)?;
            } else {
                self.fill([x0, y, a], [x1, y + 1, a + 2], id.tile)?;
                self.fill([x0, y, b - 2], [x1, y + 1, b], id.tile)?;
                self.fill([x0, y, a + 2], [x0 + wl, y + 1, b - 2], id.brick)?;
                self.fill([x1 - wl, y, a + 2], [x1, y + 1, b - 2], id.brick)?;
            }
            y += 1;
            k += 1;
        }
        zone.hi[1] = y;
        Ok(zone)
    }

    /// The wooden water tower of S4: four legs with rings and one brace a face, a deck, a round tank with a lid.
    fn water_tower(&mut self, (x0, z0, x1, z1): (i32, i32, i32, i32), (lo, g): (i32, i32)) -> Result<Zone, BrickmapError> {
        let (c, vm, id) = (self.c.clone(), self.vm, self.id);
        let (leg, span, hgt) = (v(c.wt_leg_m, vm).max(1), x1 - x0, v(c.wt_height_m, vm));
        let (cx, cz) = ((x0 + x1) / 2, (z0 + z1) / 2);
        for (lx, lz) in [(x0, z0), (x1 - leg, z0), (x0, z1 - leg), (x1 - leg, z1 - leg)] {
            self.fill([lx, lo, lz], [lx + leg, g, lz + leg], id.conc)?;
            self.fill([lx, g, lz], [lx + leg, g + hgt, lz + leg], id.beam)?;
        }
        // Rings every wt_ring_m, and a diagonal brace on each face between them; each step starts at the height of the
        // one before, so the steps share a face (one that rose 2 voxels touched the one before only at an edge).
        let ring = v(c.wt_ring_m, vm).max(leg + 1);
        let (mut y, mut prev) = (g + ring, g);
        while y < g + hgt {
            self.fill([x0, y, z0], [x1, y + leg, z0 + 1], id.beam)?;
            self.fill([x0, y, z1 - 1], [x1, y + leg, z1], id.beam)?;
            self.fill([x0, y, z0], [x0 + 1, y + leg, z1], id.beam)?;
            self.fill([x1 - 1, y, z0], [x1, y + leg, z1], id.beam)?;
            let n = span - leg;
            let mut last = prev;
            for t in 0..=n {
                let yy = prev + (y - prev) * t / n.max(1);
                let y0 = last.min(yy);
                last = yy;
                self.fill([x0 + leg / 2 + t, y0, z0], [x0 + leg / 2 + t + 1, yy + leg, z0 + 1], id.beam)?;
                self.fill([x1 - leg / 2 - t - 1, y0, z1 - 1], [x1 - leg / 2 - t, yy + leg, z1], id.beam)?;
                self.fill([x0, y0, z1 - leg / 2 - t - 1], [x0 + 1, yy + leg, z1 - leg / 2 - t], id.beam)?;
                self.fill([x1 - 1, y0, z0 + leg / 2 + t], [x1, yy + leg, z0 + leg / 2 + t + 1], id.beam)?;
            }
            prev = y;
            y += ring;
        }
        let top = g + hgt;
        let dk = v(c.wt_deck_m, vm);
        self.fill([cx - dk / 2, top, cz - dk / 2], [cx + dk / 2, top + 1, cz + dk / 2], id.deck)?;
        let (r, th) = (c.wt_tank_r_m / vm, v(c.wt_tank_h_m, vm));
        let ri = r.ceil() as i32;
        for dz in -ri..=ri {
            for dx in -ri..=ri {
                let d = ((dx as f32 + 0.5).powi(2) + (dz as f32 + 0.5).powi(2)).sqrt();
                if d <= r && d > r - 1.0 {
                    self.fill([cx + dx, top + 1, cz + dz], [cx + dx + 1, top + 1 + th, cz + dz + 1], id.wood)?;
                } else if d <= r - 1.0 {
                    self.w.set(cx + dx, top + th, cz + dz, id.wood, 0)?;
                }
            }
        }
        let e = ri.max(dk / 2);
        Ok(Zone { name: "torre dell'acqua".into(), lo: [cx - e, lo, cz - e], hi: [cx + e + 1, top + 1 + th, cz + e + 1], base: g, slabs: Vec::new(), plan: None })
    }
}

/// What the generator built: the zones, oldest first, and the test structures it could not place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Built {
    /// The zones: the test row first, then the box buildings.
    pub zones: Vec<Zone>,
    /// Names of the test structures that found no flat, dry footprint.
    pub missing: Vec<&'static str>,
}

/// Writes the buildings into a generated world (tracking off) and returns their zones; the caller commits and rebuilds
/// the world after. `seed` draws the box buildings.
pub fn build(world: &mut VoxelWorld, ground: GroundIds, ids: BuiltIds, c: &StructuresCfg, vm: f32, water_level_m: f32, seed: u32) -> Result<Built, BrickmapError> {
    let g = Ground::read(world, ground.water);
    let [nx, _, nz] = world.dims().map(|d| d as i32);
    let mut b = Builder { w: world, c, id: ids, vm, g, water_v: v(water_level_m, vm), zones: Vec::new() };
    let mut out = Built::default();
    // The test row, west to east from its place.
    let (rx, rz) = ((c.test_row[0] * nx as f32) as i32, (c.test_row[1] * nz as f32) as i32);
    let gap = v(c.test_gap_m, vm);
    let tower_s = v(c.tower_size_m, vm);
    let (hw, hd) = (v(c.house_w_m, vm), v(c.house_d_m, vm));
    let wt = v(c.wt_span_m, vm);
    let tower_top = c.tower_floors as f32 * c.storey_m + 2.0 * c.slab_m;
    let house_top = c.house_floors as f32 * c.storey_m + c.slab_m + c.house_d_m / 2.0;
    let wt_top = c.wt_height_m + c.wt_tank_h_m + 1.0;
    let x_house = rx + tower_s / 2 + gap + hw / 2;
    let x_wt = x_house + hw / 2 + gap + wt / 2;
    let row: [(&'static str, i32, i32, i32, f32); 3] =
        [("torre 12 piani", rx, tower_s, tower_s, tower_top), ("casa di mattoni", x_house, hw, hd, house_top), ("torre dell'acqua", x_wt, wt, wt, wt_top)];
    for (name, cx, w, d, top) in row {
        let Some((fp, (lo, hi))) = b.place(cx, rz, w, d, top) else {
            out.missing.push(name);
            continue;
        };
        let zone = match name {
            "torre 12 piani" => b.tower(fp, (lo, hi))?,
            "casa di mattoni" => b.house(fp, (lo, hi))?,
            _ => b.water_tower(fp, (lo, hi))?,
        };
        b.zones.push(zone);
    }
    // Box buildings: random footprints on flat dry ground, apart from each other, the test row and the middle.
    let mut rng = u64::from(seed) ^ 0xb01d;
    let mut draw = |n: u32| (splitmix(&mut rng) % u64::from(n.max(1))) as u32;
    let (bgap, margin) = (v(c.building_gap_m, vm), v(c.edge_margin_m, vm));
    let (side_lo, side_hi) = (v(c.building_min_m, vm), v(c.building_max_m, vm).max(v(c.building_min_m, vm) + 1));
    let clear = v(c.clear_middle_m, vm);
    let (mx, mz) = (nx / 2, nz / 2);
    let mut placed = 0;
    for _ in 0..c.place_tries {
        if placed >= c.buildings {
            break;
        }
        let bw = side_lo + draw((side_hi - side_lo) as u32) as i32;
        let bd = side_lo + draw((side_hi - side_lo) as u32) as i32;
        let x0 = margin + draw((nx - 2 * margin - bw).max(1) as u32) as i32;
        let z0 = margin + draw((nz - 2 * margin - bd).max(1) as u32) as i32;
        let fp = (x0, z0, x0 + bw, z0 + bd);
        let floors = c.floors_min + draw(c.floors_max - c.floors_min + 1);
        let wall = [ids.brick, ids.plast, ids.conc][draw(3) as usize];
        let door = draw(4);
        let near_middle = x0 - clear < mx && mx < x0 + bw + clear && z0 - clear < mz && mz < z0 + bd + clear;
        let top = floors as f32 * c.storey_m + c.slab_m;
        if near_middle {
            continue;
        }
        let Some(ground) = b.fits(fp, bgap, top) else { continue };
        let zone = b.box_building(format!("edificio {}", placed + 1), fp, ground, floors, wall, ids.conc, door)?;
        b.zones.push(zone);
        placed += 1;
    }
    out.zones = b.zones;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{
        brickmap::VoxelKind,
        collapse::{Zones, floating},
    };

    const DIRT: u8 = 3;
    const WATER: u8 = 7;

    fn ids() -> BuiltIds {
        BuiltIds { conc: 17, brick: 18, plast: 19, wood: 21, beam: 26, tile: 27, deck: 36 }
    }

    fn ground_ids() -> GroundIds {
        GroundIds { bed: 1, sand: 2, dirt: DIRT, rock: 4, red: 5, water: WATER, dune: 2 }
    }

    /// The shipped `[structures]` values (config/game.toml), with fewer and smaller box buildings.
    fn cfg() -> StructuresCfg {
        StructuresCfg {
            buildings: 3,
            place_tries: 2000,
            building_min_m: 8.0,
            building_max_m: 12.0,
            floors_min: 1,
            floors_max: 3,
            storey_m: 3.0,
            wall_m: 0.5,
            slab_m: 0.5,
            window_w_m: 1.0,
            window_h_m: 1.25,
            window_sill_m: 1.0,
            window_step_m: 3.0,
            door_w_m: 1.5,
            door_h_m: 2.25,
            door_clear_m: 1.0,
            flat_tol_m: 1.5,
            building_gap_m: 3.0,
            edge_margin_m: 2.0,
            shore_m: 0.6,
            clear_middle_m: 4.0,
            test_row: [0.2, 0.3],
            test_gap_m: 6.0,
            search_m: 8.0,
            tower_size_m: 10.0,
            tower_floors: 12,
            pillar_m: 2.0,
            pillar_step_m: 4.0,
            infill_m: 0.25,
            inner_pillar_over_m: 12.0,
            inner_pillar_m: 1.0,
            house_w_m: 10.0,
            house_d_m: 8.0,
            house_floors: 2,
            wt_leg_m: 0.5,
            wt_span_m: 4.0,
            wt_height_m: 12.0,
            wt_ring_m: 4.0,
            wt_deck_m: 5.0,
            wt_tank_r_m: 2.5,
            wt_tank_h_m: 4.0,
        }
    }

    /// A flat world of 96 m × 64 m high × 96 m at 25 cm, dirt 2 m deep.
    fn flat() -> VoxelWorld {
        let mut w = VoxelWorld::new([384, 256, 384], 60_000).unwrap();
        let mut kinds = [VoxelKind::Natural; 256];
        for b in [17, 18, 19, 21, 26, 27, 36] {
            kinds[b] = VoxelKind::Built;
        }
        kinds[WATER as usize] = VoxelKind::Empty;
        w.set_kinds(kinds);
        w.fill_box([0, 0, 0], [384, 8, 384], DIRT).unwrap();
        w.commit(1);
        w.rebuild();
        w
    }

    #[test]
    fn the_test_row_and_the_buildings_stand_whole_on_flat_ground() {
        let mut w = flat();
        let out = build(&mut w, ground_ids(), ids(), &cfg(), 0.25, 0.5, 1955).unwrap();
        assert!(out.missing.is_empty(), "every test structure placed: {:?}", out.missing);
        assert_eq!(out.zones.len(), 3 + 3);
        w.commit(1);
        let mut zones = Zones::new(384, 384);
        for z in &out.zones {
            zones.add(z.clone()).unwrap();
        }
        for (i, z) in out.zones.iter().enumerate() {
            assert_eq!(floating(&w, &zones, i), 0, "{} has nothing detached", z.name);
            assert!(z.hi[0] <= 384 && z.hi[2] <= 384);
        }
        // The tower is 12 storeys of 3 m and its top slab: 12 x 12 + 2 voxels over its base.
        let tower = &out.zones[0];
        assert_eq!(tower.hi[1] - tower.base, 12 * 12 + 2);
        assert_eq!(w.get(tower.lo[0], tower.base + 3, tower.lo[2]).0, ids().conc, "a corner pillar");
    }

    #[test]
    fn nothing_is_built_on_water() {
        let mut w = flat();
        // Water over all the ground: nowhere is dry.
        w.fill_box([0, 8, 0], [384, 9, 384], WATER).unwrap();
        w.commit(1);
        w.rebuild();
        let out = build(&mut w, ground_ids(), ids(), &cfg(), 0.25, 0.5, 1955).unwrap();
        assert!(out.zones.is_empty());
        assert_eq!(out.missing.len(), 3);
    }
}
