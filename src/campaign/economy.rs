//! The run's economy (js/systems/economy.js @35266ce): the scrap the tank carries, read and spent by the workshop and
//! the HUD, filled by the campaign (the run's start, kills, camps, missions) and saved with the run.

use bevy::prelude::*;

use super::catalog::Catalog;

/// The run's scrap (`state.scrap`). The campaign owns it; the workshop (porting: interfaccia e officina) reads it and
/// spends it only when `0 >= cost`.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scrap(pub i32);

/// Scrap for a raider killed (`scrap_infantry`; a vehicle: `scrap_vehicle`).
pub fn kill_scrap(cat: &Catalog, vehicle: bool) -> i32 {
    cat.r(if vehicle { "economy.scrap_vehicle" } else { "economy.scrap_infantry" }).round() as i32
}

/// Scrap for a band that surrendered and was taken (design/ia-generale.md §2.5): `scrap_surrender` a man,
/// `scrap_surrender_spec` a specialist, `specialists` of its `men`.
pub fn surrender_scrap(cat: &Catalog, men: u32, specialists: u32) -> i32 {
    let plain = men.saturating_sub(specialists) as f64;
    (plain * cat.r("economy.scrap_surrender") + specialists as f64 * cat.r("economy.scrap_surrender_spec")).round() as i32
}

/// The bonus for a camp of tier `tier` that falls (`campNeutralize`): captured pays `camp_cap_k`, destroyed
/// `camp_destroy_k`, cleared plain.
pub fn camp_bonus(cat: &Catalog, tier: u8, how: &str) -> i32 {
    let k = match how {
        "captured" => cat.r("horde.camp_cap_k"),
        "destroyed" => cat.r("horde.camp_destroy_k"),
        _ => 1.0,
    };
    (cat.r("economy.scrap_camp") * f64::from(tier) * k).round() as i32
}

/// The rounds a camp that falls leaves by its middle (js camps.js `campNeutralize`: `dropAmmo` of six at
/// `ammo_drop_camp`, twice the chance when captured), for the roll `r` in [0, 1): `ammo_camp_rounds` or none.
pub fn camp_rounds(cat: &Catalog, how: &str, r: f64) -> u32 {
    // the director's trial (no round limit): no crate of rounds to leave
    if !cat.counted() {
        return 0;
    }
    let p = cat.r("tank_weapons.ammo_drop_camp") * if how == "captured" { 2.0 } else { 1.0 };
    if r < p.min(1.0) { cat.r("tank_weapons.ammo_camp_rounds").round().max(0.0) as u32 } else { 0 }
}

/// What a depot of the Horde's taken with its stores gives (design/ia-generale.md §4): `scrap_depot` of scrap and a
/// crate of `ammo_camp_rounds` rounds (none in the director's trial, with no round limit).
pub fn depot_loot(cat: &Catalog) -> (i32, u32) {
    let rounds = if cat.counted() { cat.r("tank_weapons.ammo_camp_rounds").round().max(0.0) as u32 } else { 0 };
    (cat.r("economy.scrap_depot").round() as i32, rounds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::catalog::tests::base;

    #[test]
    fn a_depot_taken_pays_its_scrap_and_a_crate_of_rounds() {
        let mut c = base();
        for (k, v) in [("economy.scrap_depot", 20.0), ("tank_weapons.ammo_camp_rounds", 6.0)] {
            c.rules.insert(k.into(), v);
        }

        let (scrap, rounds) = depot_loot(&c);

        assert_eq!(scrap, 20);
        // the director's trial (no round limit) leaves no crate
        assert_eq!(rounds, if c.counted() { 6 } else { 0 });
    }

    #[test]
    fn kills_and_camps_pay_as_the_js() {
        let mut c = base();
        for (k, v) in [("economy.scrap_infantry", 1.0), ("economy.scrap_vehicle", 8.0), ("economy.scrap_camp", 15.0), ("horde.camp_cap_k", 1.5), ("horde.camp_destroy_k", 0.6)] {
            c.rules.insert(k.into(), v);
        }
        assert_eq!((kill_scrap(&c, false), kill_scrap(&c, true)), (1, 8));
        assert_eq!(camp_bonus(&c, 2, "cleared"), 30);
        assert_eq!(camp_bonus(&c, 2, "captured"), 45);
        assert_eq!(camp_bonus(&c, 2, "destroyed"), 18);
    }

    #[test]
    fn a_fallen_camp_leaves_rounds_as_the_js() {
        let mut c = base();
        for (k, v) in [("tank_weapons.ammo_drop_camp", 0.35), ("tank_weapons.ammo_camp_rounds", 6.0)] {
            c.rules.insert(k.into(), v);
        }
        // cleared or destroyed: six rounds under the chance, none over it; captured: twice the chance
        assert_eq!((camp_rounds(&c, "cleared", 0.34), camp_rounds(&c, "cleared", 0.36)), (6, 0));
        assert_eq!((camp_rounds(&c, "destroyed", 0.34), camp_rounds(&c, "destroyed", 0.36)), (6, 0));
        assert_eq!((camp_rounds(&c, "captured", 0.69), camp_rounds(&c, "captured", 0.71)), (6, 0));
    }
}
