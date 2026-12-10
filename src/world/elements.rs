//! Buildings as buildings (production/piano-correzioni-collaudo.md A1-A3): a house is a bill of elements, its
//! foundation, its walls (bearing in masonry, infill in a frame), its pillars, its slabs cut into bays and its roof,
//! each standing on others. Which element a voxel belongs to is read from the house's [`Plan`] (its storeys, its
//! footprint and its 4 m grid of bays), not stored per voxel.
//!
//! When it is measured ([`Bill::measure`]) every element gets its weight, the load it carries down to the
//! foundation, and its capacity: `margin` times that load (a building is sized for twice what it carries, so an
//! intact one is never at its limit). A shot takes voxels out; [`check`] measures again: an element whose weakest
//! row of voxels has lost so much that its capacity falls under its load gives way, an element whose supports are
//! gone hangs on its fallbacks (a pillar on the slabs round its foot) or gives way, a slab bay that loses an end wall
//! (or two corner pillars) gives way, an infill wall left with less than `keep` of itself crumbles; and what gave way
//! no longer carries, so the check goes round till nothing more gives way.

use bevy::math::IVec3;

/// Cells (metres) a side of a bay: a slab bay, a stretch of wall, the frame's grid of pillars.
pub const BAY: i32 = 4;

/// What an element is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The foundation: never gives way.
    Foundation,
    /// A bearing wall's stretch along one side of one bay, one storey (masonry), the slab's edge through it included.
    Wall,
    /// An infill wall's stretch between a frame's pillars, one storey: it bears nothing.
    Infill,
    /// One bay of a storey's slab.
    Slab,
    /// A pillar, one storey (with the slab through it).
    Pillar,
    /// The roof over one bay (all above the top slab).
    Roof,
}

/// The layout of a house as its generator made it ([`crate::world::house::build`]), in world voxels once stamped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The world voxel of the structure's fine cell (0, 0, 0).
    pub org: [i32; 3],
    /// Fine cells (voxels) a metre.
    pub f: i32,
    /// The footprint's first fine cell from the structure's corner, x and z.
    pub off: i32,
    /// The foundation's top, fine cells over the structure's bottom.
    pub gy: i32,
    /// A storey's height and a slab's thickness, fine cells.
    pub sh: i32,
    /// See `sh`.
    pub sl: i32,
    /// Storeys.
    pub fl: i32,
    /// The footprint, cells (metres).
    pub w: i32,
    /// See `w`.
    pub d: i32,
    /// The walls' thickness, fine cells.
    pub t: i32,
    /// Which cells of the `w` × `d` footprint are inside it.
    pub fp: Vec<bool>,
    /// A concrete frame: pillars bear, walls are infill.
    pub frame: bool,
    /// Which storeys have their slab (a hall has its top one only).
    pub slab_at: Vec<bool>,
}

/// The element of the voxels nobody counts: inside rooms (partitions, stairs, furniture) and outside the footprint.
pub const NONE: u32 = u32::MAX;

impl Plan {
    /// Bays along x and z.
    pub fn bays(&self) -> (i32, i32) {
        ((self.w + BAY - 1) / BAY, (self.d + BAY - 1) / BAY)
    }

    fn inn(&self, mx: i32, mz: i32) -> bool {
        mx >= 0 && mz >= 0 && mx < self.w && mz < self.d && self.fp[(mx + self.w * mz) as usize]
    }

    /// Whether cell (mx, mz) holds a pillar (a frame's grid: every `BAY` cells and the last row).
    pub fn pillar_at(&self, mx: i32, mz: i32) -> bool {
        self.frame && self.inn(mx, mz) && (mx % BAY == 0 || mx == self.w - 1) && (mz % BAY == 0 || mz == self.d - 1)
    }

    /// The pillars' cells, in order.
    pub fn pillars(&self) -> Vec<[i32; 2]> {
        let mut v = Vec::new();
        for mz in 0..self.d {
            for mx in 0..self.w {
                if self.pillar_at(mx, mz) {
                    v.push([mx, mz]);
                }
            }
        }
        v
    }

    /// How many elements with `np` pillars: the foundation, a slab bay and four wall stretches (one a side) per bay
    /// and storey, a pillar per pillar cell and storey, a roof per bay.
    pub fn count(&self, np: usize) -> usize {
        let nb = self.nb() as usize;
        1 + 5 * nb * self.fl as usize + np * self.fl as usize + nb
    }

    fn nb(&self) -> u32 {
        let (bx, bz) = self.bays();
        (bx * bz) as u32
    }

    /// The id of slab bay `b` of storey `st`.
    pub fn slab(&self, st: i32, b: u32) -> u32 {
        1 + 5 * (st as u32 * self.nb() + b)
    }

    /// The id of the wall stretch along side `side` of bay `b`, storey `st` (bearing or infill as the house is):
    /// sides 0 and 1 face -z and +z, 2 and 3 face -x and +x.
    pub fn wall(&self, st: i32, b: u32, side: u32) -> u32 {
        self.slab(st, b) + 1 + side
    }

    /// The id of pillar `k` (its index in [`Self::pillars`]) at storey `st`, of `np`.
    pub fn pillar(&self, st: i32, k: usize, np: usize) -> u32 {
        1 + 5 * self.fl as u32 * self.nb() + (st as usize * np + k) as u32
    }

    /// The id of the roof over bay `b`.
    pub fn roof(&self, b: u32, np: usize) -> u32 {
        1 + 5 * self.fl as u32 * self.nb() + (self.fl as usize * np) as u32 + b
    }

    /// What element `id` is, with its storey and its bay or pillar index (a wall: bay × 4 + side).
    pub fn kind(&self, id: u32, np: usize) -> (Kind, i32, u32) {
        if id == 0 {
            return (Kind::Foundation, -1, 0);
        }
        let nb = self.nb();
        let a = id - 1;
        if a < 5 * self.fl as u32 * nb {
            let (q, r) = (a / 5, a % 5);
            let (st, b) = (q / nb, q % nb);
            return match r {
                0 => (Kind::Slab, st as i32, b),
                _ => (if self.frame { Kind::Infill } else { Kind::Wall }, st as i32, b * 4 + r - 1),
            };
        }
        let a = a - 5 * self.fl as u32 * nb;
        if a < self.fl as u32 * np as u32 {
            return (Kind::Pillar, (a / np as u32) as i32, a % np as u32);
        }
        (Kind::Roof, self.fl, a - self.fl as u32 * np as u32)
    }

    /// The side of the outer wall fine cell (ix, iz) of cell (mx, mz) is in (as the generator lays them), if any.
    fn wall_cell(&self, mx: i32, mz: i32, ix: i32, iz: i32) -> Option<u32> {
        let (f, t) = (self.f, self.t);
        let xm = ix < t && !self.inn(mx - 1, mz);
        let xp = ix >= f - t && !self.inn(mx + 1, mz);
        let zm = iz < t && !self.inn(mx, mz - 1);
        let zp = iz >= f - t && !self.inn(mx, mz + 1);
        let ic = |ax: i32, az: i32| self.inn(mx + ax, mz) && self.inn(mx, mz + az) && !self.inn(mx + ax, mz + az);
        if zm {
            return Some(0);
        }
        if zp {
            return Some(1);
        }
        if xm {
            return Some(2);
        }
        if xp {
            return Some(3);
        }
        // an inner corner: with the wall along x that meets it
        if iz < t && (ic(-1, -1) && ix < t || ic(1, -1) && ix >= f - t) {
            return Some(0);
        }
        if iz >= f - t && (ic(-1, 1) && ix < t || ic(1, 1) && ix >= f - t) {
            return Some(1);
        }
        None
    }

    /// The element world voxel (x, y, z) belongs to, or [`NONE`]. `pidx` maps a cell to its pillar's index (from
    /// [`Self::pillars`]; -1 none), of `np`.
    pub fn id_of(&self, x: i32, y: i32, z: i32, pidx: &[i32], np: usize) -> u32 {
        let (lx, ly, lz) = (x - self.org[0] - self.off, y - self.org[1], z - self.org[2] - self.off);
        if ly < 0 || lx < 0 || lz < 0 {
            return NONE;
        }
        let (mx, mz) = (lx / self.f, lz / self.f);
        if !self.inn(mx, mz) {
            return NONE;
        }
        if ly < self.gy {
            return 0;
        }
        let b = ((mx / BAY) + self.bays().0 * (mz / BAY)) as u32;
        let rel = ly - self.gy;
        if rel >= self.fl * self.sh {
            return self.roof(b, np);
        }
        let (st, sy) = (rel / self.sh, rel % self.sh);
        let slab_row = sy >= self.sh - self.sl && self.slab_at[st as usize];
        let k = pidx[(mx + self.w * mz) as usize];
        if k >= 0 {
            return self.pillar(st, k as usize, np);
        }
        if let Some(side) = self.wall_cell(mx, mz, lx % self.f, lz % self.f)
            && !(self.frame && slab_row)
        {
            return self.wall(st, b, side);
        }
        if slab_row {
            return self.slab(st, b);
        }
        NONE
    }

    /// What element `id` stands on: its supports, the fallbacks it hangs on when they are all gone, and how many of
    /// its supports it may lose and stand.
    pub fn supports(&self, id: u32, pil: &[[i32; 2]], pidx: &[i32]) -> (Vec<u32>, Vec<u32>, usize) {
        let np = pil.len();
        let (bx, bz) = self.bays();
        let (kind, st, i) = self.kind(id, np);
        match kind {
            Kind::Foundation => (Vec::new(), Vec::new(), 0),
            Kind::Wall => (vec![if st == 0 { 0 } else { self.wall(st - 1, i / 4, i % 4) }], Vec::new(), 0),
            Kind::Infill => (vec![if st == 0 { 0 } else { self.slab(st - 1, i / 4) }], Vec::new(), 0),
            Kind::Pillar => {
                let [mx, mz] = pil[i as usize];
                let alt = if st == 0 { Vec::new() } else { self.bays_round(mx, mz).into_iter().map(|b| self.slab(st - 1, b)).collect() };
                (vec![if st == 0 { 0 } else { self.pillar(st - 1, i as usize, np) }], alt, 0)
            }
            Kind::Slab => {
                let (cx, cz) = ((i as i32 % bx) * BAY, (i as i32 / bx) * BAY);
                if self.frame {
                    let xs = [cx, (cx + BAY).min(self.w - 1)];
                    let zs = [cz, (cz + BAY).min(self.d - 1)];
                    let mut on = Vec::new();
                    for &z in &zs {
                        for &x in &xs {
                            let k = if self.inn(x, z) { pidx[(x + self.w * z) as usize] } else { -1 };
                            let id = if k >= 0 { self.pillar(st, k as usize, np) } else { NONE };
                            if id != NONE && !on.contains(&id) {
                                on.push(id);
                            }
                        }
                    }
                    // the plan (A.2): "un pilastro perso fa cedere i campi intorno": no corner pillar may go (the walls of
                    // its bay are infill, they hold nothing)
                    let loss = 0;
                    (on, Vec::new(), loss)
                } else {
                    // a masonry slab spans the short way, from wall to wall: it stands on every stretch of the long walls
                    // across its strip of the building (those that are walls at all)
                    let along_x = self.w >= self.d;
                    let on: Vec<u32> = if along_x {
                        (0..bz).flat_map(|zb| [0, 1].map(|s| self.wall(st, (i as i32 % bx + bx * zb) as u32, s))).collect()
                    } else {
                        (0..bx).flat_map(|xb| [2, 3].map(|s| self.wall(st, (xb + bx * (i as i32 / bx)) as u32, s))).collect()
                    };
                    (on, Vec::new(), 0)
                }
            }
            Kind::Roof => {
                let top = self.fl - 1;
                let walls: Vec<u32> = (0..4).map(|s| self.wall(top, i, s)).collect();
                if self.slab_at[top as usize] { (vec![self.slab(top, i)], walls, 0) } else { (walls, Vec::new(), 0) }
            }
        }
    }

    /// The slab bays one of whose corners is pillar cell (mx, mz).
    fn bays_round(&self, mx: i32, mz: i32) -> Vec<u32> {
        let (bx, bz) = self.bays();
        let mut v = Vec::new();
        for zb in 0..bz {
            for xb in 0..bx {
                let (cx, cz) = (xb * BAY, zb * BAY);
                let xs = [cx, (cx + BAY).min(self.w - 1)];
                let zs = [cz, (cz + BAY).min(self.d - 1)];
                if xs.contains(&mx) && zs.contains(&mz) {
                    v.push((xb + bx * zb) as u32);
                }
            }
        }
        v
    }

    /// The elements from the top down: the roof, then each storey's slabs, then its walls and pillars (whatever an
    /// element carries comes before it).
    pub fn top_down(&self, np: usize) -> Vec<u32> {
        let nb = self.nb();
        let mut v: Vec<u32> = (0..nb).map(|b| self.roof(b, np)).collect();
        for st in (0..self.fl).rev() {
            v.extend((0..nb).map(|b| self.slab(st, b)));
            v.extend((0..nb).flat_map(|b| (0..4).map(move |s| (b, s))).map(|(b, s)| self.wall(st, b, s)));
            v.extend((0..np).map(|k| self.pillar(st, k, np)));
        }
        v.push(0);
        v
    }
}

/// What the voxels of a house hold, element by element: its voxels by row (from its lowest then), their count and
/// weight, and its box.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Per element: its lowest row, world voxels (`i32::MAX` with none).
    pub y0: Vec<i32>,
    /// Per element: its voxels in each row from `y0`.
    pub rows: Vec<Vec<u16>>,
    /// Per element: its voxels.
    pub n: Vec<u32>,
    /// Per element: its weight (its materials' weights).
    pub w: Vec<f32>,
    /// Per element: its box, world voxels (`hi` exclusive).
    pub lo: Vec<IVec3>,
    /// See `lo`.
    pub hi: Vec<IVec3>,
}

/// A plan with its pillars, ready to read voxels.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    /// The plan.
    pub plan: &'a Plan,
    /// Its pillars' cells.
    pub pil: Vec<[i32; 2]>,
    /// Cell to pillar index (-1 none).
    pub pidx: Vec<i32>,
}

impl<'a> Reader<'a> {
    /// The plan ready to read.
    pub fn new(plan: &'a Plan) -> Self {
        let pil = plan.pillars();
        let mut pidx = vec![-1; (plan.w * plan.d) as usize];
        for (k, c) in pil.iter().enumerate() {
            pidx[(c[0] + plan.w * c[1]) as usize] = k as i32;
        }
        Self { plan, pil, pidx }
    }

    /// Its elements.
    pub fn count(&self) -> usize {
        self.plan.count(self.pil.len())
    }

    /// Voxel (x, y, z)'s element.
    pub fn id_of(&self, x: i32, y: i32, z: i32) -> u32 {
        self.plan.id_of(x, y, z, &self.pidx, self.pil.len())
    }

    /// Counts the built voxels of box `lo..hi` (world voxels) by element: `get` gives a voxel's built material
    /// (`None`: air or not built), `weight` a material's weight. `rows_from` lines the rows up with an earlier tally's.
    pub fn tally(&self, lo: [i32; 3], hi: [i32; 3], get: impl Fn(i32, i32, i32) -> Option<u8>, weight: &[f32], rows_from: Option<&Tally>) -> Tally {
        let n = self.count();
        let mut t = Tally { y0: vec![i32::MAX; n], rows: vec![Vec::new(); n], n: vec![0; n], w: vec![0.0; n], lo: vec![IVec3::MAX; n], hi: vec![IVec3::MIN; n] };
        if let Some(r) = rows_from {
            t.y0.clone_from(&r.y0);
        }
        let mut cells: Vec<(u32, i32)> = Vec::new();
        for y in lo[1]..hi[1] {
            for z in lo[2]..hi[2] {
                for x in lo[0]..hi[0] {
                    let Some(m) = get(x, y, z) else { continue };
                    let id = self.id_of(x, y, z);
                    if id == NONE {
                        continue;
                    }
                    let e = id as usize;
                    t.n[e] += 1;
                    t.w[e] += weight.get(m as usize).copied().unwrap_or(1.0).max(0.05);
                    if rows_from.is_none() {
                        t.y0[e] = t.y0[e].min(y);
                    }
                    t.lo[e] = t.lo[e].min(IVec3::new(x, y, z));
                    t.hi[e] = t.hi[e].max(IVec3::new(x + 1, y + 1, z + 1));
                    cells.push((id, y));
                }
            }
        }
        for (id, y) in cells {
            let e = id as usize;
            if y < t.y0[e] {
                continue; // under what it was: not its section
            }
            let r = (y - t.y0[e]) as usize;
            if t.rows[e].len() <= r {
                t.rows[e].resize(r + 1, 0);
            }
            t.rows[e][r] = t.rows[e][r].saturating_add(1);
        }
        t
    }
}

/// The rules of the elements (`[storeys]` in config/game.toml).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElemRules {
    /// A bearing element's capacity, times the load it carries as built.
    pub margin: f32,
    /// An infill wall crumbles with less than this part of its weakest row left.
    pub keep: f32,
    /// An element with less than this part of its voxels left is gone (it carries nothing).
    pub gone: f32,
}

/// A house's bill as measured on the map once built and ruined: every element's voxels by row then, the load it
/// carried and its capacity.
#[derive(Clone, Debug, PartialEq)]
pub struct Bill {
    /// The tally then.
    pub at0: Tally,
    /// Per element: the load it carried then (its own weight and all it bore), weight units.
    pub l0: Vec<f32>,
    /// Per element: its capacity, `margin` × `l0`.
    pub cap: Vec<f32>,
}

/// Every element's supports, fallbacks and the supports it may lose.
type Supports = Vec<(Vec<u32>, Vec<u32>, usize)>;

/// The load every standing element carries (`dead` carry nothing): its own weight `w` and `extra`, with what the
/// elements it bears give it, shared among its standing supports (or, with none, its standing fallbacks); an element
/// with neither is `loose` (unless none of them ever had a voxel: it rests on what the bill does not count).
fn loads(n: usize, order: &[u32], w: &[f32], extra: &[f32], dead: &[bool], existed: &[bool], sup: &Supports) -> (Vec<f32>, Vec<bool>) {
    let mut l = vec![0.0f32; n];
    let mut loose = vec![false; n];
    for &id in order {
        let e = id as usize;
        if dead[e] {
            continue;
        }
        l[e] += w[e] + extra[e];
        let (on, alt, _) = &sup[e];
        if on.is_empty() && alt.is_empty() {
            continue; // the foundation
        }
        let standing = |v: &Vec<u32>| -> Vec<u32> { v.iter().copied().filter(|&s| s != NONE && !dead[s as usize]).collect() };
        let mut live = standing(on);
        if live.is_empty() {
            live = standing(alt);
        }
        if live.is_empty() {
            loose[e] = on.iter().chain(alt).any(|&s| s != NONE && existed[s as usize]);
            continue;
        }
        let share = l[e] / live.len() as f32;
        for s in live {
            l[s as usize] += share;
        }
    }
    (l, loose)
}

impl Bill {
    /// Measures a house as it stands: each element's load and capacity over tally `at0`.
    pub fn measure(r: &Reader, at0: Tally, rules: &ElemRules) -> Self {
        let n = r.count();
        let order = r.plan.top_down(r.pil.len());
        let sup: Supports = (0..n as u32).map(|id| r.plan.supports(id, &r.pil, &r.pidx)).collect();
        let dead: Vec<bool> = at0.n.iter().map(|&c| c == 0).collect();
        let existed: Vec<bool> = dead.iter().map(|d| !d).collect();
        let (l0, _) = loads(n, &order, &at0.w, &vec![0.0; n], &dead, &existed, &sup);
        let cap = l0.iter().map(|&l| l * rules.margin).collect();
        Self { at0, l0, cap }
    }
}

/// What the check found: the elements that give way now, and every element's use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Verdict {
    /// The elements that give way now (not those gone before).
    pub fail: Vec<u32>,
    /// Per element: its use, 1 at the limit (0 for the gone and the foundation).
    pub util: Vec<f32>,
}

/// An element's weakest row now, as a part of that row then (1 untouched).
fn section(at0: &Tally, now: &Tally, e: usize) -> f32 {
    let mut f = 1.0f32;
    for (k, &c0) in at0.rows[e].iter().enumerate() {
        if c0 < 2 {
            continue;
        }
        let c = now.rows[e].get(k).copied().unwrap_or(0);
        f = f.min(f32::from(c) / f32::from(c0));
    }
    f
}

/// The check of a house's elements over `now` (a fresh tally, rows lined up with the bill's): which give way, round
/// after round, as what gave way stops carrying. `extra` is a load put on an element (an impact), weight units.
pub fn check(r: &Reader, bill: &Bill, now: &Tally, extra: &[f32], rules: &ElemRules) -> Verdict {
    check_after(r, bill, now, extra, rules, &[])
}

/// [`check`] with the elements that gave way before (`failed`, by id; shorter: the rest stood): a failed element
/// never bears again, whatever of it is still there (a stub that fell on the spot and was set down where it stood
/// counted as the element again, and failed again at every check, the rest above it standing on it).
pub fn check_after(r: &Reader, bill: &Bill, now: &Tally, extra: &[f32], rules: &ElemRules, failed: &[bool]) -> Verdict {
    let n = r.count();
    let order = r.plan.top_down(r.pil.len());
    let sup: Supports = (0..n as u32).map(|id| r.plan.supports(id, &r.pil, &r.pidx)).collect();
    // gone already: not counted, it carries nothing
    let gone: Vec<bool> = (0..n)
        .map(|e| bill.at0.n[e] == 0 || (now.n[e] as f32) < rules.gone * bill.at0.n[e] as f32 || (e > 0 && failed.get(e).copied().unwrap_or(false)))
        .collect();
    let sec: Vec<f32> = (0..n).map(|e| if gone[e] { 0.0 } else { section(&bill.at0, now, e) }).collect();
    let existed: Vec<bool> = bill.at0.n.iter().map(|&c| c > 0).collect();
    let mut dead = gone.clone();
    dead[0] = false;
    let mut util = vec![0.0f32; n];
    for _ in 0..64 {
        let (l, loose) = loads(n, &order, &now.w, extra, &dead, &existed, &sup);
        let mut more = false;
        for e in 1..n {
            if dead[e] {
                continue;
            }
            let (kind, _, _) = r.plan.kind(e as u32, r.pil.len());
            let (on, _, loss) = &sup[e];
            let lost = on.iter().filter(|&&s| s == NONE || dead[s as usize]).count();
            let u = match kind {
                Kind::Infill => {
                    if sec[e] > 0.0 {
                        rules.keep / sec[e]
                    } else {
                        f32::INFINITY
                    }
                }
                _ => l[e] / (bill.cap[e] * sec[e]).max(1e-6),
            };
            util[e] = u;
            // a pillar above the ground storey with no slab left round its top nor round its foot stands free on the
            // pillar under it, two storeys and more of bare column: it buckles and falls (a ground-storey stump stands)
            let unbraced = kind == Kind::Pillar && {
                let (_, st, k) = r.plan.kind(e as u32, r.pil.len());
                let [mx, mz] = r.pil[k as usize];
                let bare = |st: i32| {
                    let ring: Vec<usize> = r.plan.bays_round(mx, mz).into_iter().map(|b| r.plan.slab(st, b) as usize).filter(|&b| bill.at0.n[b] > 0).collect();
                    !ring.is_empty() && ring.iter().all(|&b| dead[b])
                };
                st > 0 && bare(st) && bare(st - 1)
            };
            let masonry_slab_lost = kind == Kind::Slab && !r.plan.frame && on.iter().any(|&s| s != NONE && bill.at0.n[s as usize] > 0 && dead[s as usize]);
            let frame_slab_lost = kind == Kind::Slab && r.plan.frame && lost > *loss;
            if loose[e] || u > 1.0 || masonry_slab_lost || frame_slab_lost || unbraced {
                dead[e] = true;
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    for e in 0..n {
        if gone[e] {
            util[e] = 0.0;
        }
    }
    let fail = (1..n).filter(|&e| dead[e] && !gone[e]).map(|e| e as u32).collect();
    Verdict { fail, util }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: i32 = 4;

    /// A plain house of `fl` storeys, `w` × `d` metres, walls 2 voxels thick, its structure's box at the origin.
    fn plan(w: i32, d: i32, fl: i32, frame: bool) -> Plan {
        Plan { org: [0, 0, 0], f: F, off: F, gy: F, sh: 3 * F, sl: if frame { 1 } else { 2 }, fl, w, d, t: 2, fp: vec![true; (w * d) as usize], frame, slab_at: vec![true; fl as usize] }
    }

    fn box_hi(p: &Plan) -> [i32; 3] {
        [p.off + p.w * F, p.gy + p.fl * p.sh + 2, p.off + p.d * F]
    }

    /// The voxels of that house (all its elements' voxels, one material, a 2-voxel roof), `cut` taken out.
    fn built(p: &Plan, cut: &dyn Fn(i32, i32, i32) -> bool) -> impl Fn(i32, i32, i32) -> Option<u8> {
        let r = Reader::new(p);
        let hi = box_hi(p);
        let mut keep = std::collections::HashSet::new();
        for y in 0..hi[1] {
            for z in 0..hi[2] {
                for x in 0..hi[0] {
                    if r.id_of(x, y, z) != NONE && !cut(x, y, z) {
                        keep.insert((x, y, z));
                    }
                }
            }
        }
        move |x, y, z| keep.contains(&(x, y, z)).then_some(1)
    }

    const RULES: ElemRules = ElemRules { margin: 2.0, keep: 0.34, gone: 0.25 };

    fn run(p: &Plan, cut: &dyn Fn(i32, i32, i32) -> bool) -> Verdict {
        let r = Reader::new(p);
        let hi = box_hi(p);
        let w = vec![1.0; 256];
        let at0 = r.tally([0, 0, 0], hi, built(p, &|_, _, _| false), &w, None);
        let bill = Bill::measure(&r, at0, &RULES);
        let now = r.tally([0, 0, 0], hi, built(p, cut), &w, Some(&bill.at0));
        check(&r, &bill, &now, &vec![0.0; r.count()], &RULES)
    }

    #[test]
    fn an_intact_house_stands_with_every_element_at_half_its_capacity() {
        for frame in [false, true] {
            let v = run(&plan(9, 8, 3, frame), &|_, _, _| false);
            assert!(v.fail.is_empty(), "frame {frame}: {:?}", v.fail);
            let max = v.util.iter().copied().fold(0.0f32, f32::max);
            assert!(max <= 0.51, "frame {frame}: the most used element at {max}");
        }
    }

    #[test]
    fn one_hole_in_a_wall_stands_but_two_side_by_side_bring_down_its_stretch_what_stands_on_it_and_the_slab_strip() {
        let p = plan(8, 8, 2, false);
        // the south wall (z under off + 2), ground storey, its first bay (x 4..20)
        let y = p.gy + 4;
        let v = run(&p, &|x, yy, z| z < p.off + 2 && (8..12).contains(&x) && (y..y + 4).contains(&yy));
        assert!(v.fail.is_empty(), "a 1 m hole in a 4 m stretch: {:?}", v.fail);
        let v = run(&p, &|x, yy, z| z < p.off + 2 && (6..16).contains(&x) && (y..y + 4).contains(&yy));
        assert!(v.fail.contains(&p.wall(0, 0, 0)), "2.5 m out of 4: the stretch gives way: {:?}", v.fail);
        assert!(v.fail.contains(&p.wall(1, 0, 0)), "the wall over it hangs on nothing: {:?}", v.fail);
        assert!(v.fail.contains(&p.slab(0, 0)), "the slab strip it bore: {:?}", v.fail);
        assert!(!v.fail.contains(&p.wall(0, 1, 0)), "the stretch beside it stands");
        assert!(!v.fail.contains(&p.wall(0, 0, 2)), "nor the west wall of the same bay");
    }

    #[test]
    fn a_frame_loses_the_bays_round_a_cut_pillar_and_keeps_the_others() {
        let p = plan(9, 9, 3, true);
        let r = Reader::new(&p);
        let np = r.pil.len();
        let cut_cells = |cells: Vec<[i32; 2]>| {
            let p = p.clone();
            move |x: i32, y: i32, z: i32| y >= p.gy && y < p.gy + p.sh && cells.iter().any(|c| (x - p.off) / F == c[0] && (z - p.off) / F == c[1])
        };
        // the plan (A.2): "un pilastro perso fa cedere i campi intorno"
        let v = run(&p, &cut_cells(vec![[4, 4]]));
        for b in [0, 1, 3, 4] {
            assert!(v.fail.contains(&p.slab(0, b)), "bay {b} round the pillar gives way: {:?}", v.fail);
        }
        assert!(!v.fail.contains(&p.slab(0, 8)), "the far bay stands: {:?}", v.fail);
        // the pillars of the far bay stand (those beside the cut one may go, left bare of every slab round them)
        let far = r.pil.iter().position(|c| *c == [8, 8]).unwrap();
        assert!((0..p.fl).all(|st| !v.fail.contains(&p.pillar(st, far, np))), "the far pillar stands: {:?}", v.fail);
        let v = run(&p, &|_, _, _| false);
        assert!(v.fail.is_empty(), "intact: {:?} {:?}", v.fail, v.fail.iter().map(|&e| (p.kind(e, np), v.util[e as usize])).collect::<Vec<_>>());
    }

    #[test]
    fn a_pillar_left_with_no_slab_round_its_top_nor_its_foot_falls_and_the_ground_stump_stands() {
        let p = plan(9, 9, 3, true);
        let r = Reader::new(&p);
        let np = r.pil.len();
        // the slab bays round pillar (4, 4) at the first two storeys' tops taken out whole
        let v = run(&p, &|x, y, z| {
            let (cx, cz) = ((x - p.off) / F, (z - p.off) / F);
            let slab = (0..2).any(|st| {
                let top = p.gy + (st + 1) * p.sh - p.sl;
                (top..p.gy + (st + 1) * p.sh).contains(&y)
            });
            slab && (0..8).contains(&cx) && (0..8).contains(&cz) && r.pidx[(cx + p.w * cz) as usize] < 0
        });
        let k = r.pil.iter().position(|c| *c == [4, 4]).unwrap();
        assert!(v.fail.contains(&p.pillar(1, k, np)), "{:?}", v.fail);
        assert!(!v.fail.contains(&p.pillar(0, k, np)), "{:?}", v.fail);
    }

    #[test]
    fn a_one_storey_house_loses_its_slab_strip_when_the_wall_under_it_goes() {
        let p = plan(8, 6, 1, false);
        let v = run(&p, &|x, yy, z| z < p.off + 2 && (4..20).contains(&x) && (p.gy..p.gy + p.sh).contains(&yy));
        assert!(v.fail.contains(&p.slab(0, 0)), "{:?}", v.fail);
    }
}
