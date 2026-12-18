//! The cannon's rounds: one entry per kind in `[[shell]]` of config/game.toml (js/loadout.js SHELLS and config.js
//! shell_<kind>_* @2d9cd4d). A round changes what the gun's blast does to the ground and whether it pierces; the gun
//! (src/systems/gunnery.rs) never names a kind.

use serde::Deserialize;

/// One kind of round.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ShellDef {
    /// Its id in `data/` (`round.<id>`).
    pub id: String,
    /// The HUD's label (locale `round.<id>.short`).
    pub short: String,
    /// The name the HUD shows (locale `round.<id>.name`).
    pub name: String,
    /// The share of the gun's shell that is explosive: its charge, kg, which digs its holes by the material's
    /// integrity and reaches men and vehicles (production/piano-armi.md C2).
    #[serde(default)]
    pub fill: f32,
    /// Its fragments: its reach on men times `1 + frag`.
    #[serde(default)]
    pub frag: f32,
    /// An armour-piercing round: it tunnels with the gun's penetration instead of bursting.
    pub pierce: bool,
    /// Its share of a full rack (js/loadout.js: 60 % HE, 40 % AP).
    pub rack_share: f32,
    /// An incendiary (P6): its flames reach this share of the gun's blast radius (config.js fire_inc_r); 0 for a
    /// round that lights nothing.
    #[serde(default)]
    pub fire_k: f32,
    /// Its damage type (`round.<id>.damage_type`: he, ap, heat, frag, fire).
    #[serde(default = "he")]
    pub dtype: String,
    /// The COLPI sheet's multipliers on the gun's numbers (production/piano-armi.md step C): its damage, its
    /// penetration, its blast's reach, its damage on men (times its damage).
    #[serde(default = "one")]
    pub damage_k: f32,
    /// See `damage_k`.
    #[serde(default = "one")]
    pub pen_k: f32,
    /// See `damage_k`.
    #[serde(default = "one")]
    pub inf_k: f32,
    /// Its fuze (B2, production/piano-correzioni-collaudo.md): `impact` bursts where it strikes, `delay` bursts at the
    /// end of the tunnel an armour-piercing round digs (inside the wall it broke through), `none` never bursts.
    #[serde(default = "impact")]
    pub fuze: String,
    /// The share of its penetration it loses every 100 m (an AP round's; never under the gun's `ap_falloff_min`).
    #[serde(default)]
    pub pen_drop_k: f32,
    /// Kept for the weapons that name it in their `rounds` (the gas cannon's smoke and gas: production/piano-armi.md
    /// H); the others never load it.
    #[serde(default)]
    pub only: bool,
}

/// The usual fuze.
fn impact() -> String {
    "impact".into()
}

fn one() -> f32 {
    1.0
}

fn he() -> String {
    "he".to_owned()
}

impl ShellDef {
    /// Its penetration, mm, from the gun's `gun_pen` at `range` metres: times `pen_k`, less `pen_drop_k` a 100 m,
    /// never under `floor` of it.
    ///
    /// ```
    /// use rustline::content::shells::ShellDef;
    /// let ap = ShellDef { id: "ap".into(), short: "AP".into(), name: "ap".into(), fill: 0.01, frag: 0.0, pierce: true, rack_share: 0.3, fire_k: 0.0, dtype: "ap".into(), damage_k: 1.0, pen_k: 1.0, inf_k: 0.5, pen_drop_k: 0.1, fuze: "impact".into(), only: false };
    /// assert_eq!(ap.pen(90.0, 0.0, 0.4), 90.0);
    /// assert!((ap.pen(90.0, 200.0, 0.4) - 72.0).abs() < 1e-3, "-10 % a 100 m");
    /// assert!((ap.pen(90.0, 900.0, 0.4) - 36.0).abs() < 1e-3, "never under 40 %");
    /// ```
    pub fn pen(&self, gun_pen: f32, range: f32, floor: f32) -> f32 {
        gun_pen * self.pen_k * (1.0 - self.pen_drop_k * range / 100.0).max(floor)
    }

    /// Its charge, kg, from a gun of `calibre_mm`: the shell's `shell_k x (calibre / 100)^3` kg times `fill`
    /// (production/piano-armi.md C2).
    ///
    /// ```
    /// use rustline::content::shells::ShellDef;
    /// let frag = ShellDef { id: "frag".into(), short: "FR".into(), name: "frag".into(), fill: 0.15, frag: 1.0, pierce: false, rack_share: 0.2, fire_k: 0.0, dtype: "frag".into(), damage_k: 1.0, pen_k: 0.25, inf_k: 1.5, pen_drop_k: 0.0, fuze: "impact".into(), only: false };
    /// assert!((frag.kg(105.0, 15.0) - 2.6).abs() < 0.01, "the 105's FRAG: 2.6 kg");
    /// ```
    pub fn kg(&self, calibre_mm: f32, shell_k: f32) -> f32 {
        shell_k * (calibre_mm / 100.0).powi(3) * self.fill
    }
}

/// How many of each kind a full rack of `ammo` rounds holds: each kind its share, rounded down, the rest to the first.
///
/// ```
/// use rustline::content::shells::{rack, ShellDef};
/// let k = |s: f32| ShellDef { id: "x".into(), short: "X".into(), name: "x".into(), fill: 0.15, frag: 0.0, pierce: false, rack_share: s, fire_k: 0.0, dtype: "he".into(), damage_k: 1.0, pen_k: 1.0, inf_k: 1.0, pen_drop_k: 0.0, fuze: "impact".into(), only: false };
/// assert_eq!(rack(&[k(0.6), k(0.4)], 30), vec![18, 12]);
/// assert_eq!(rack(&[k(0.6), k(0.4)], 31), vec![19, 12]);
/// ```
pub fn rack(shells: &[ShellDef], ammo: u32) -> Vec<u32> {
    let mut out: Vec<u32> = shells.iter().map(|s| (s.rack_share * ammo as f32).floor() as u32).collect();
    let rest = ammo.saturating_sub(out.iter().sum());
    if let Some(first) = out.first_mut() {
        *first += rest;
    }
    out
}
