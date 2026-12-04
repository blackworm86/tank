//! Hull-down (js/systems/hulldown.js @35266ce, iteration 152): a vehicle standing still behind a crest, a bank of
//! rock or a low wall shows only its turret to the shooter on the other side. A hit on its hull from that side meets
//! the turret when it has one, else it takes `hd_taken` of the hit. The Horde's armour looks for such a spot at its
//! distance (P15 (d)); the command tank has it wherever the player stops it.
//!
//! One thing other than the JS: the crest is read once per stop for 16 bearings ([`Crest`]), and a hit's direction
//! takes the nearest of them; the JS reads the ground along the shooter's exact bearing at each hit.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::content::data::Content;
use crate::systems::{
    combat::sees,
    pathing::{NavGrid, TOP_HARD},
};

/// The bearings a [`Crest`] is read for.
pub const BEARINGS: usize = 16;

/// Hull-down's rules (`rules.tactics.hd_*`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HdRules {
    /// `hd_on`: vehicles look for hull-down spots.
    pub on: bool,
    /// `hd_taken`: the share of a hit a hull-down vehicle with no turret takes from the covered side.
    pub taken: f32,
    /// `hd_min`, `hd_max`: how high the crest in front rises over the hull's ground, metres.
    pub min: f32,
    /// See `min`.
    pub max: f32,
    /// `hd_gun_h`: the gun's height for the check that it still sees its target, metres.
    pub gun_h: f32,
    /// `hd_seek`: how far a vehicle looks for a spot, metres.
    pub seek: f32,
    /// `hd_rethink`: seconds between its looks.
    pub rethink: f32,
}

impl HdRules {
    /// Read from `rules.tactics`.
    pub fn from_content(c: &Content) -> Self {
        let t = |k: &str| c.rule("tactics", k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32;
        Self { on: t("hd_on") > 0.0, taken: t("hd_taken"), min: t("hd_min"), max: t("hd_max"), gun_h: t("hd_gun_h"), seek: t("hd_seek"), rethink: t("hd_rethink") }
    }
}

/// The bearings a hull standing still is hull-down toward, one bit each (bit k: the bearing k x 22.5 degrees from +z
/// toward +x). Empty while it moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Crest(pub u16);

impl Crest {
    /// The crest round a hull standing at `p` on ground `y` (`hullDownAt` for each bearing).
    pub fn at(nav: &NavGrid, p: Vec2, y: f32, r: &HdRules) -> Self {
        let mut bits = 0u16;
        for k in 0..BEARINGS {
            let a = k as f32 * TAU / BEARINGS as f32;
            if crest_toward(nav, p, y, Vec2::new(a.sin(), a.cos()), r) {
                bits |= 1 << k;
            }
        }
        Self(bits)
    }

    /// Whether a shot coming from direction `to_shooter` (from the hull toward the shooter) meets the crest.
    pub fn covers(self, to_shooter: Vec2) -> bool {
        if self.0 == 0 || to_shooter.length_squared() < 1e-4 {
            return false;
        }
        let a = to_shooter.x.atan2(to_shooter.y).rem_euclid(TAU);
        let k = (a / (TAU / BEARINGS as f32)).round() as usize % BEARINGS;
        self.0 & (1 << k) != 0
    }
}

fn height(nav: &NavGrid, p: Vec2) -> Option<f32> {
    nav.cell_at(p).map(|c| nav.top[c.x as usize + nav.n[0] * c.y as usize])
}

/// Whether, seen from direction `toward`, the ground 2.5-4.5 m ahead of `p` rises `hd_min`-`hd_max` above `y`: a crest
/// the gun clears (`hullDownAt`).
pub fn crest_toward(nav: &NavGrid, p: Vec2, y: f32, toward: Vec2, r: &HdRules) -> bool {
    let u = toward.normalize_or_zero();
    if u == Vec2::ZERO {
        return false;
    }
    [2.5, 3.5, 4.5].iter().any(|&d| height(nav, p + u * d).is_some_and(|h| (r.min..=r.max).contains(&(h - y))))
}

/// The nearest spot within `hd_seek` of a hull at `from` (ground `y`) where it is hull-down toward `target`, its gun
/// (`hd_gun_h` up) still sees it, no built top or water above `shallow` is near and `fits` says the hull fits
/// (`hullDownSpot`). Scored by how far it drives plus 0.3 of how much nearer or farther it stands from the target.
pub fn spot(nav: &NavGrid, from: Vec2, y: f32, target: Vec3, shallow: f32, r: &HdRules, fits: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    let d0 = target.xz().distance(from);
    let mut best = None;
    let mut bs = f32::INFINITY;
    let n = (r.seek / 1.5).floor() as i32;
    for iz in -n..=n {
        for ix in -n..=n {
            let o = Vec2::new(ix as f32, iz as f32) * 1.5;
            let d = o.length();
            if d > r.seek {
                continue;
            }
            let p = from + o;
            let Some(c) = nav.cell_at(p) else { continue };
            let i = c.x as usize + nav.n[0] * c.y as usize;
            if nav.water[i] > shallow || hard_near(nav, c) {
                continue;
            }
            let gy = nav.top[i];
            if (gy - y).abs() > 3.0 || target.xz().distance(p) < 10.0 || !crest_toward(nav, p, gy, target.xz() - p, r) {
                continue;
            }
            if !fits(p) || !sees(nav, Vec3::new(p.x, gy + r.gun_h, p.y), target + Vec3::Y * 1.2) {
                continue;
            }
            let s = d + (target.xz().distance(p) - d0).abs() * 0.3;
            if s < bs {
                bs = s;
                best = Some(p);
            }
        }
    }
    best
}

/// Whether a built hard top (a wall, a roof) stands in the cell `c` or next to it (`hardNear`).
pub fn hard_near(nav: &NavGrid, c: IVec2) -> bool {
    (-1..=1).any(|dz| {
        (-1..=1).any(|dx| {
            let (x, z) = (c.x + dx, c.y + dz);
            x >= 0 && z >= 0 && (x as usize) < nav.n[0] && (z as usize) < nav.n[1] && nav.made[x as usize + nav.n[0] * z as usize] == TOP_HARD
        })
    })
}

/// Our tank's hull-down: its crest while it stands still, where it stood when it was read, and whether the radio has
/// told what it gains ("Scafo coperto", once a run).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct TankCrest {
    /// Its crest (empty while it moves).
    pub crest: Crest,
    /// Where it stood when the crest was read.
    pub at: Vec2,
    /// The radio has told what it gains.
    pub told: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> HdRules {
        HdRules { on: true, taken: 0.5, min: 0.8, max: 2.2, gun_h: 2.6, seek: 14.0, rethink: 4.0 }
    }

    /// Flat ground 60 m square at 1 m, a bank 1.5 m higher across z = 33..35.
    fn bank(h: f32) -> NavGrid {
        let mut nav = NavGrid::flat(60, 1.0);
        for z in 33..35 {
            for x in 0..60 {
                nav.top[x + 60 * z] = 1.0 + h;
            }
        }
        nav
    }

    #[test]
    fn a_bank_in_front_covers_the_hull_toward_it_and_not_from_the_side_or_behind() {
        let (nav, r) = (bank(1.5), rules());
        let c = Crest::at(&nav, Vec2::new(30.0, 30.5), 1.0, &r);
        assert!(c.covers(Vec2::new(0.0, 40.0)), "a shooter beyond the bank: {:016b}", c.0);
        assert!(c.covers(Vec2::new(5.0, 40.0)), "a little to the side, still over the bank");
        assert!(!c.covers(Vec2::new(40.0, 0.0)), "from the side, the flat");
        assert!(!c.covers(Vec2::new(0.0, -40.0)), "from behind");
        assert_eq!(Crest::at(&nav, Vec2::new(30.0, 10.0), 1.0, &r), Crest(0), "out in the flat no crest");
        assert!(!Crest::at(&bank(3.5), Vec2::new(30.0, 30.5), 1.0, &r).covers(Vec2::new(0.0, 40.0)), "a wall the gun cannot clear is no crest");
    }

    #[test]
    fn a_hull_in_the_flat_finds_the_spot_behind_the_bank_that_still_sees_its_target() {
        let (nav, r) = (bank(1.5), rules());
        let target = Vec3::new(30.0, 1.0, 55.0);
        let s = spot(&nav, Vec2::new(30.0, 22.0), 1.0, target, 0.4, &r, |_| true).expect("a spot");
        assert!(s.y > 28.0 && s.y < 31.0, "under the bank, on the near side: {s}");
        assert!(crest_toward(&nav, s, 1.0, target.xz() - s, &r));
        assert!(spot(&nav, Vec2::new(30.0, 22.0), 1.0, target, 0.4, &r, |_| false).is_none(), "nowhere the hull fits");
        assert!(spot(&nav, Vec2::new(30.0, 5.0), 1.0, target, 0.4, &r, |_| true).is_none(), "the bank out of reach");
    }
}
