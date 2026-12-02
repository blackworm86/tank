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
    /// The crater's radius as a share of the gun's blast (config.js shell_<kind>_ground).
    pub ground_k: f32,
    /// The strength on voxels as a share of the gun's damage (config.js shell_<kind>_bld).
    pub bld_k: f32,
    /// An armour-piercing round: it tunnels with the gun's penetration instead of bursting.
    pub pierce: bool,
    /// Its share of a full rack (js/loadout.js: 60 % HE, 40 % AP).
    pub rack_share: f32,
    /// An incendiary (P6): its flames reach this share of the gun's blast radius (config.js fire_inc_r); 0 for a
    /// round that lights nothing.
    #[serde(default)]
    pub fire_k: f32,
}

/// How many of each kind a full rack of `ammo` rounds holds: each kind its share, rounded down, the rest to the first.
///
/// ```
/// use rustline::content::shells::{rack, ShellDef};
/// let k = |s: f32| ShellDef { id: "x".into(), short: "X".into(), name: "x".into(), ground_k: 1.0, bld_k: 1.0, pierce: false, rack_share: s, fire_k: 0.0 };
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
