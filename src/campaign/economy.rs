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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::catalog::tests::base;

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
}
