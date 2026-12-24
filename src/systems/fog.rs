//! The fog of war (porting phase 4, js/systems/fog.js `updateFog`, `updateVision`, `hiddenFoe` and js/loadout.js
//! `exploreUpdate`, `explored`, `sightOf` at commit 35266ce).
//!
//! Every `every_s` (0.2 s, js/systems/unitstep.js) rays go out from the eyes of the tank and of each of our men inside
//! the radio ring; a 1 m cell is seen while no ground on the way rises over the line to it. What is seen eases into
//! [`Fog::vis`]; a cell seen once is explored for good ([`Fog::exp`]), and a pocket with 6 of its 8 neighbours
//! explored counts as explored (iteration 154). A raider is drawn only while an eye sees him.
//!
//! The JS measures in 1 m map units; the port's map is in metres too, its heights read once a second on a 1 m grid
//! from the voxel columns.

use bevy::prelude::*;

/// The fog's rules (`rules/sight.toml`, `rules/jobs.toml`, `rules/tactics.toml`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogCfg {
    /// `fog`: off, everything is seen and explored.
    pub on: bool,
    /// How far the tank's crew, a soldier and a scout spot enemies (`tank_sight`, `sight_range`, `scout_sight`).
    pub tank_sight: f32,
    /// See `tank_sight`.
    pub sight: f32,
    /// See `tank_sight`.
    pub scout_sight: f32,
    /// How far a sniper spots (`soldiers.sniper_sight`).
    pub sniper_sight: f32,
    /// A radio operator's own ring (`jobs.radio_op_range`): the men inside a linked one's are heard too.
    pub radio_op_range: f32,
    /// A man's eye over the ground (`eye_h`); the tank's crew sits 2.4 m up (js/view.js `eyeH`).
    pub eye_h: f32,
    /// See `eye_h`.
    pub tank_eye_h: f32,
    /// Seconds between two looks (js/systems/unitstep.js: 0.2).
    pub every_s: f32,
    /// The tank bears the thermal sight (`mod_thermal`): its crew sees a raider hidden in a veil as far as any
    /// (design/percezione-informazione.md §2.3, P8).
    pub thermal: bool,
}

/// One pair of eyes: where, how high, how far, and the cone it looks in (design/percezione-informazione.md §2.1): the
/// cone decides who is spotted ([`Fog::sees`]), not the ground ([`Fog::look`] stays all round).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// Where it stands, metres.
    pub pos: Vec2,
    /// The eye's height, metres.
    pub y: f32,
    /// How far it sees, metres.
    pub r: f32,
    /// Where its cone points, radians (0 toward +z, as `Soldier::heading`).
    pub face: f32,
    /// Its cone's width, radians: TAU all round (the tank, the vehicles).
    pub arc: f32,
    /// A raider hidden in a veil (still and silent, [`crate::systems::ai::hidden`]) shows to it only within this share
    /// of its reach (design/percezione-informazione.md §2.3: `hide_see_k`, a scout's `hide_see_scout_k`; 1 none).
    pub hide_k: f32,
    /// Whose eye it is, squad and man: one of our men's (a scout's watch, a sniper's marks: design/percezione-
    /// informazione.md §5, P8); `None` the tank's or a vehicle's.
    pub by: Option<(usize, usize)>,
}

impl Eye {
    /// An eye that looks all round: the tank's crew, a vehicle's; a hidden man's reach not cut (`hide_k` 1: set it).
    pub fn all_round(pos: Vec2, y: f32, r: f32) -> Self {
        Self { pos, y, r, face: 0.0, arc: std::f32::consts::TAU, hide_k: 1.0, by: None }
    }

    /// Whether a man at `p` with his head at `y`, `hidden` or not, is within its reach and its cone (design/
    /// percezione-informazione.md §2.1, §2.3): its reach, longer from above (`high_per_m` a metre over him, at most
    /// `high_max` times), cut to `hide_k` of it for a hidden man; in its cone, or within `touch_m`. The line of view is
    /// the caller's: the fog's ([`Fog::sees`]) and the fight's ([`crate::systems::combat::seen_by_player`]) ask this
    /// first, so the two agree.
    ///
    /// ```
    /// use bevy::math::Vec2;
    /// use rustline::systems::fog::Eye;
    /// let e = Eye { hide_k: 0.33, ..Eye::all_round(Vec2::ZERO, 1.5, 30.0) };
    /// assert!(e.reaches(Vec2::new(0.0, 20.0), 1.8, false, 4.0, 0.0, 1.0));
    /// assert!(!e.reaches(Vec2::new(0.0, 20.0), 1.8, true, 4.0, 0.0, 1.0), "hidden: within 9.9 m only");
    /// ```
    pub fn reaches(&self, p: Vec2, y: f32, hidden: bool, touch_m: f32, high_per_m: f32, high_max: f32) -> bool {
        let d = self.pos.distance(p);
        let reach = self.r * (1.0 + high_per_m * (self.y - y).max(0.0)).min(high_max.max(1.0)) * if hidden { self.hide_k } else { 1.0 };
        d <= reach && (d <= touch_m || self.faces(p))
    }

    /// Whether `p` lies in its cone (always, all round).
    pub fn faces(&self, p: Vec2) -> bool {
        if self.arc >= std::f32::consts::TAU - 1e-4 {
            return true;
        }
        let off = p - self.pos;
        let d = off.length();
        d < 1e-3 || off.dot(Vec2::new(self.face.sin(), self.face.cos())) / d >= (self.arc * 0.5).cos() - 1e-6
    }
}

/// The fog on a square map.
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::systems::fog::{Eye, Fog};
/// let mut f = Fog::new(64.0);
/// f.set_heights(|_, _| 0.0);
/// f.look(&[Eye::all_round(Vec2::new(32.0, 32.0), 2.0, 10.0)], true);
/// assert!(f.seen_at(Vec2::new(36.0, 32.0)));
/// assert!(!f.seen_at(Vec2::new(50.0, 32.0)));
/// ```
#[derive(Resource, Clone, Debug)]
pub struct Fog {
    /// Cells a side ([`CELL_M`] each).
    pub g: usize,
    /// The map's side, metres.
    pub side_m: f32,
    /// Seen now (0-1, eased) and this look (0/1), by cell.
    pub vis: Vec<f32>,
    /// See `vis`.
    pub vis_t: Vec<u8>,
    /// Explored (0-1, eased) and for good (0/1), by cell.
    pub exp: Vec<f32>,
    /// See `exp`.
    pub exp_t: Vec<u8>,
    /// Looks taken: the minimap redraws its fog when it changes.
    pub looks: u32,
    /// The box round every explored cell, metres (x0, z0, x1, z1), from the last look: the maps frame it.
    pub explored: Option<[f32; 4]>,
    /// The ground's height on a 1 m grid, metres.
    heights: Vec<f32>,
    /// The building standing on each metre (0 none): a man inside sees and is seen through its walls' windows, as
    /// in the raiders' sight ([`crate::systems::combat::sees`]).
    blds: Vec<u16>,
    n: usize,
    /// Seconds to the next look and to the next reading of the heights.
    pub wait_s: f32,
    /// See `wait_s`.
    pub heights_wait_s: f32,
    /// Where a radar ping shows every raider for a while, centre and reach, metres ([`crate::systems::active`]).
    pub pinged: Vec<(Vec2, f32)>,
    /// The eyes of what flies for us (the Rats' scout drone, [`crate::systems::drone`]): they look and see with the
    /// eyes each look is given, set each step by their owner.
    pub extra: Vec<Eye>,
    /// The radar's bubble, centre and reach: explored without a line of view (js loadout.js `exploreUpdate`).
    pub sensor: Option<(Vec2, f32)>,
    /// The smoke screens standing, centre and reach, metres: nobody sees a man through one (js entities.js `canSee`,
    /// loadout.js `smokeBlocks`).
    pub smokes: Vec<(Vec2, f32)>,
    /// The bushes' height over the ground at every metre (0 none; empty before they are read): a man in a bush or
    /// behind one is hidden from an eye farther than `veil_see_m`, as in the raiders' sight. The ground's own look
    /// ignores them.
    veils: Vec<f32>,
    /// See `veils`.
    pub veil_see_m: f32,
    /// S2 (design/montagna.md): an eye sees this much farther a metre it stands over what it looks at ...
    pub high_per_m: f32,
    /// ... up to this factor of its reach (1: no gain).
    pub high_max: f32,
    /// A man this close to an eye is seen whatever its cone, metres (`[ai.perception] touch_m`, §2.1).
    pub touch_m: f32,
    /// Our men's cones at the last look, by squad and man: where each points and how wide, radians (§2.1; set by the
    /// interface, which knows who fights). A man not in it looks all round.
    pub cones: Vec<Vec<(f32, f32)>>,
    /// The raiders hidden in a veil at the last look, by squad and man (§2.3, [`crate::systems::ai::hidden`]; set by the
    /// interface, which knows who fired). A man not in it is not hidden.
    pub hidden: Vec<Vec<bool>>,
}

/// The fog's cell, metres: one column of the world's 1 m grid, so the edge of what is seen steps as the voxels do
/// (design/fog-of-war.md; the JS had 2 m).
pub const CELL_M: f32 = 1.0;
/// The arc between two of an eye's rays at the end of its reach, metres: under a cell, so no cell at the edge is
/// missed between two rays (the JS's 1.3 m went with its 2 m cells).
const RAY_ARC_M: f32 = 0.8;

impl Fog {
    /// A fog over a map `side_m` metres a side, all unexplored.
    pub fn new(side_m: f32) -> Self {
        let n = side_m.ceil().max(1.0) as usize;
        let g = (n as f32 / CELL_M).ceil() as usize;
        Self {
            g,
            side_m,
            vis: vec![0.0; g * g],
            vis_t: vec![0; g * g],
            exp: vec![0.0; g * g],
            exp_t: vec![0; g * g],
            looks: 0,
            explored: None,
            heights: vec![0.0; n * n],
            blds: vec![0; n * n],
            n,
            wait_s: 0.0,
            heights_wait_s: 0.0,
            pinged: Vec::new(),
            extra: Vec::new(),
            sensor: None,
            smokes: Vec::new(),
            veils: Vec::new(),
            veil_see_m: 0.0,
            high_per_m: 0.0,
            high_max: 1.0,
            touch_m: 0.0,
            cones: Vec::new(),
            hidden: Vec::new(),
        }
    }

    /// Reads the ground's height at every metre (x + 0.5, z + 0.5).
    pub fn set_heights(&mut self, h: impl Fn(f32, f32) -> f32) {
        for z in 0..self.n {
            for x in 0..self.n {
                self.heights[x + self.n * z] = h(x as f32 + 0.5, z as f32 + 0.5);
            }
        }
    }

    /// Reads the building standing at every metre (x + 0.5, z + 0.5), 0 for none.
    pub fn set_blds(&mut self, b: impl Fn(f32, f32) -> u16) {
        for z in 0..self.n {
            for x in 0..self.n {
                self.blds[x + self.n * z] = b(x as f32 + 0.5, z as f32 + 0.5);
            }
        }
    }

    /// Reads the bushes' height at every metre (x + 0.5, z + 0.5), 0 for none (see `veils`).
    pub fn set_veils(&mut self, v: impl Fn(f32, f32) -> f32) {
        self.veils.resize(self.n * self.n, 0.0);
        for z in 0..self.n {
            for x in 0..self.n {
                self.veils[x + self.n * z] = v(x as f32 + 0.5, z as f32 + 0.5);
            }
        }
    }

    fn veil(&self, x: i32, z: i32) -> f32 {
        if !self.veils.is_empty() && x >= 0 && z >= 0 && (x as usize) < self.n && (z as usize) < self.n { self.veils[x as usize + self.n * z as usize] } else { 0.0 }
    }

    fn bld(&self, x: i32, z: i32) -> u16 {
        if x >= 0 && z >= 0 && (x as usize) < self.n && (z as usize) < self.n { self.blds[x as usize + self.n * z as usize] } else { 0 }
    }

    fn h(&self, x: i32, z: i32) -> Option<f32> {
        (x >= 0 && z >= 0 && (x as usize) < self.n && (z as usize) < self.n).then(|| self.heights[x as usize + self.n * z as usize])
    }

    /// The cell under `p` (clamped to the map).
    pub fn cell(&self, p: Vec2) -> usize {
        let cx = ((p.x / CELL_M) as isize).clamp(0, self.g as isize - 1) as usize;
        let cz = ((p.y / CELL_M) as isize).clamp(0, self.g as isize - 1) as usize;
        cx + self.g * cz
    }

    /// One look (`updateVision` and `exploreUpdate`): the cells the eyes see; `on` false sees everything.
    pub fn look(&mut self, eyes: &[Eye], on: bool) {
        let g = self.g;
        self.vis_t.fill(u8::from(!on));
        if on {
            let extra = self.extra.clone();
            for f in eyes.iter().chain(&extra) {
                let r = f.r.round().max(1.0) as i32;
                let nr = (std::f32::consts::TAU * r as f32 / RAY_ARC_M).ceil() as usize;
                let c = self.cell(f.pos);
                self.vis_t[c] = 1;
                for a in 0..nr {
                    let t = a as f32 / nr as f32 * std::f32::consts::TAU;
                    let (dx, dz) = (t.sin(), t.cos());
                    let mut max_a = -1e9f32;
                    for s in 1..=r {
                        let ix = (f.pos.x + dx * s as f32).floor() as i32;
                        let iz = (f.pos.y + dz * s as f32).floor() as i32;
                        let Some(h) = self.h(ix, iz) else { break };
                        let ang = (h - f.y) / s as f32;
                        if ang >= max_a - 0.05 {
                            let c = self.cell(Vec2::new(ix as f32 + 0.5, iz as f32 + 0.5));
                            self.vis_t[c] = 1;
                        }
                        max_a = max_a.max(ang);
                    }
                }
            }
        }
        // exploreUpdate: what was seen is known for good, and what the radar's bubble covers; a pocket mostly known
        // is known.
        for i in 0..g * g {
            if !on || self.vis_t[i] == 1 {
                self.exp_t[i] = 1;
            }
        }
        if let Some((c, r)) = self.sensor {
            let cell = CELL_M;
            let (lo_x, hi_x) = (((c.x - r) / cell).floor().max(0.0) as usize, (((c.x + r) / cell).ceil() as usize).min(g));
            let (lo_z, hi_z) = (((c.y - r) / cell).floor().max(0.0) as usize, (((c.y + r) / cell).ceil() as usize).min(g));
            for z in lo_z..hi_z {
                for x in lo_x..hi_x {
                    let mid = Vec2::new((x as f32 + 0.5) * cell, (z as f32 + 0.5) * cell);
                    if mid.distance_squared(c) <= r * r {
                        self.exp_t[x + g * z] = 1;
                    }
                }
            }
        }
        for z in 1..g.saturating_sub(1) {
            for x in 1..g - 1 {
                let i = x + g * z;
                if self.exp_t[i] == 1 {
                    continue;
                }
                let e = &self.exp_t;
                let k = e[i - 1] + e[i + 1] + e[i - g] + e[i + g] + e[i - g - 1] + e[i - g + 1] + e[i + g - 1] + e[i + g + 1];
                if k >= 6 {
                    self.exp_t[i] = 1;
                }
            }
        }
        let (mut lo, mut hi) = ((usize::MAX, usize::MAX), (0, 0));
        for i in 0..g * g {
            self.exp[i] += (f32::from(self.exp_t[i]) - self.exp[i]) * 0.5;
            self.vis[i] += (f32::from(self.vis_t[i]) - self.vis[i]) * 0.6;
            if self.exp_t[i] == 1 {
                let (x, z) = (i % g, i / g);
                lo = (lo.0.min(x), lo.1.min(z));
                hi = (hi.0.max(x), hi.1.max(z));
            }
        }
        self.explored = (lo.0 <= hi.0).then(|| [lo.0 as f32 * CELL_M, lo.1 as f32 * CELL_M, (hi.0 + 1) as f32 * CELL_M, (hi.1 + 1) as f32 * CELL_M]);
        self.looks = self.looks.wrapping_add(1);
    }

    /// True when the cell under `p` is seen this look.
    pub fn seen_at(&self, p: Vec2) -> bool {
        self.vis_t[self.cell(p)] == 1
    }

    /// True when the cell under `p` was ever explored (`explored`).
    pub fn explored(&self, p: Vec2) -> bool {
        self.exp_t[self.cell(p)] == 1
    }

    /// Whether an eye sees a man standing at `p` whose head is at `y`, `hidden` in a veil or not (`updateFog`:
    /// [`Eye::reaches`], and with the line to his head over the ground; js `canSee`). The bushes between them hide him
    /// from an eye farther than `veil_see_m`; the one he stands in only by [`Eye::reaches`] (§2.3). The line is measured as the raiders' sight measures it
    /// ([`crate::systems::combat::sees`]): every half metre, the two ends' own cells and the buildings they stand in
    /// apart, so a man is seen by us exactly when we would be seen by him.
    pub fn sees(&self, eyes: &[Eye], p: Vec2, y: f32, hidden: bool) -> bool {
        if self.pinged.iter().any(|&(c, r)| c.distance_squared(p) < r * r) {
            return true;
        }
        eyes.iter().chain(&self.extra).any(|f| {
            let d = f.pos.distance(p);
            if !f.reaches(p, y, hidden, self.touch_m, self.high_per_m, self.high_max) || self.smokes.iter().any(|&(c, r)| seg_dist(f.pos, p, c) < r) {
                return false;
            }
            let cell = |v: Vec2| (v.x.floor() as i32, v.y.floor() as i32);
            let (ca, cb) = (cell(f.pos), cell(p));
            let (ba, bb) = (self.bld(ca.0, ca.1), self.bld(cb.0, cb.1));
            let veiled = d > self.veil_see_m;
            let n = (d / 0.5).ceil() as i32;
            (1..n).all(|k| {
                let t = k as f32 / n as f32;
                let q = f.pos.lerp(p, t);
                let c = cell(q);
                if c == ca || c == cb {
                    return true;
                }
                let bc = self.bld(c.0, c.1);
                if bc != 0 && (bc == ba || bc == bb) {
                    return true;
                }
                let ly = f.y + (y - f.y) * t;
                let v = if veiled { self.veil(c.0, c.1) } else { 0.0 };
                self.h(c.0, c.1).is_none_or(|h| h + v <= ly)
            })
        })
    }
}

/// The distance from `p` to the segment from `a` to `b`, metres.
fn seg_dist(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + d * t).distance(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(side: f32) -> Fog {
        let mut f = Fog::new(side);
        f.set_heights(|_, _| 0.0);
        f
    }

    #[test]
    fn an_eye_sees_its_circle_on_flat_ground_and_no_farther() {
        let mut f = flat(100.0);
        let e = Eye::all_round(Vec2::new(50.0, 50.0), 1.5, 20.0);
        f.look(&[e], true);
        assert!(f.seen_at(Vec2::new(69.0, 50.0)) && f.seen_at(Vec2::new(50.0, 31.5)));
        assert!(!f.seen_at(Vec2::new(73.0, 50.0)) && !f.seen_at(Vec2::new(50.0, 90.0)));
        assert!(f.explored(Vec2::new(69.0, 50.0)) && !f.explored(Vec2::new(90.0, 90.0)));
    }

    /// S2 (design/montagna.md): an eye 20 m over a man sees him half as far again as its reach; level, no farther.
    #[test]
    fn an_eye_high_over_a_man_sees_him_farther() {
        // Arrange
        let mut f = flat(100.0);
        (f.high_per_m, f.high_max) = (0.03, 1.5);
        let (low, high) = (Eye::all_round(Vec2::new(50.0, 50.0), 1.5, 20.0), Eye::all_round(Vec2::new(50.0, 50.0), 21.5, 20.0));
        // Act
        let (low_far, high_far, high_beyond) = (f.sees(&[low], Vec2::new(78.0, 50.0), 1.8, false), f.sees(&[high], Vec2::new(78.0, 50.0), 1.8, false), f.sees(&[high], Vec2::new(82.0, 50.0), 1.8, false));
        // Assert
        assert!(!low_far, "level: 28 m is past its 20 m");
        assert!(high_far, "20 m over him: 28 m is within its 30 m");
        assert!(!high_beyond, "but not 32 m");
    }

    #[test]
    fn a_smoke_screen_hides_a_man_behind_it_but_not_one_beside_it() {
        let mut f = flat(100.0);
        let e = Eye::all_round(Vec2::new(50.0, 50.0), 1.5, 40.0);
        f.smokes = vec![(Vec2::new(60.0, 50.0), 4.0)];
        assert!(!f.sees(&[e], Vec2::new(70.0, 50.0), 1.8, false), "behind the cloud");
        assert!(f.sees(&[e], Vec2::new(50.0, 70.0), 1.8, false), "off to the side");
        f.smokes.clear();
        assert!(f.sees(&[e], Vec2::new(70.0, 50.0), 1.8, false), "the cloud gone");
    }

    #[test]
    fn a_wall_hides_what_is_behind_it_and_what_was_seen_stays_explored() {
        let mut f = Fog::new(100.0);
        // A 6 m wall across x = 60.
        f.set_heights(|x, _| if (60.0..61.0).contains(&x) { 6.0 } else { 0.0 });
        let e = Eye::all_round(Vec2::new(50.0, 50.0), 1.5, 30.0);
        f.look(&[e], true);
        assert!(f.seen_at(Vec2::new(58.0, 50.0)));
        assert!(!f.seen_at(Vec2::new(70.0, 50.0)), "behind the wall");
        assert!(f.sees(&[e], Vec2::new(55.0, 50.0), 1.8, false));
        assert!(!f.sees(&[e], Vec2::new(70.0, 50.0), 1.8, false), "the man behind the wall");
        // The eye walks away: the cells stay explored but are no longer seen.
        f.look(&[Eye::all_round(Vec2::new(10.0, 10.0), 1.5, 5.0)], true);
        assert!(!f.seen_at(Vec2::new(58.0, 50.0)) && f.explored(Vec2::new(58.0, 50.0)));
    }

    #[test]
    fn the_fog_off_sees_and_knows_everything() {
        let mut f = flat(40.0);
        f.look(&[], false);
        assert!(f.seen_at(Vec2::new(39.0, 39.0)) && f.explored(Vec2::new(1.0, 39.0)));
    }

    #[test]
    fn a_pocket_mostly_known_counts_as_known() {
        let mut f = flat(20.0);
        let g = f.g;
        for i in 0..g * g {
            f.exp_t[i] = 1;
        }
        let hole = 5 + g * 5;
        f.exp_t[hole] = 0;
        f.look(&[], true);
        assert_eq!(f.exp_t[hole], 1);
    }

    #[test]
    fn vis_eases_toward_what_is_seen() {
        let mut f = flat(40.0);
        let e = Eye::all_round(Vec2::new(20.0, 20.0), 1.5, 8.0);
        f.look(&[e], true);
        let c = f.cell(Vec2::new(20.0, 20.0));
        assert!((f.vis[c] - 0.6).abs() < 1e-6);
        f.look(&[e], true);
        assert!((f.vis[c] - 0.84).abs() < 1e-6);
    }
}
