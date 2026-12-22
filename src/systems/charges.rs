//! The engineers' demolition charge (S5, design/montagna.md): the role's special from the order menu
//! ([`crate::systems::orders::Command::Charge`]). The squad goes to the point; there (or as near as it got, within
//! `reach_m`) the charge is set half a metre over its feet, the squad heads back where it set out from, and after
//! `fuse_s` the charge goes off: a crater in the voxels as a shell's of its mass (so it opens a wall, a pillar, the
//! sluice gate of a dam), the blast on the men of both sides and on the bodies round it.

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    combat::Battle,
    debris::Debris,
    fx::Fx,
    hittable::{Burst, Hulls},
    infantry::{Infantry, OrderKind, Side, Soldier},
    orders::{Task, arrived},
};
use crate::{config::GameConfig, world::VoxelMap};

/// `[charge]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct ChargeCfg {
    /// The charge's explosive, kg (the crater as a shell's of this mass: 8 kg opens the dam's gate in its niche).
    pub kg: f32,
    /// Seconds from set to blast.
    pub fuse_s: f32,
    /// The squad sets it at the point if a man of it got this near, metres; else where the nearest of them stands.
    pub reach_m: f32,
    /// The blast's damage to a man at its middle (less with the distance, none past its reach).
    pub men_dmg: f32,
    /// The blast's damage to a body (a vehicle, an obstacle) at its middle.
    pub hull_dmg: f32,
}

/// A charge set: where, the seconds left on its fuse, its explosive.
#[derive(Clone, Debug, PartialEq)]
pub struct Charge {
    /// Where, metres.
    pub at: Vec3,
    /// Seconds to the blast.
    pub left_s: f32,
    /// Its explosive, kg; `None` the engineers' charge of `[charge]` (the Horde's bridge charge has its own,
    /// design/ia-generale.md §2.9).
    pub kg: Option<f32>,
}

/// The charges set and not gone off.
#[derive(Resource, Clone, Debug, Default)]
pub struct Charges(pub Vec<Charge>);

/// Where a squad of `men` sets its charge for `at`: the point if one of them is within `reach` of it, else the spot of
/// the man nearest it; half a metre over that man's feet. None with nobody alive.
pub fn charge_spot(men: &[Soldier], at: Vec2, reach: f32) -> Option<Vec3> {
    let (pos, y) = men.iter().filter(|m| m.alive()).map(|m| (m.pos, m.y)).min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)))?;
    let spot = if pos.distance(at) <= reach { at } else { pos };
    Some(Vec3::new(spot.x, y + 0.5, spot.y))
}

/// The engineers there set their charges and head back (fixed step, after the orders' upkeep).
pub fn set_charges(cfg: Res<GameConfig>, mut inf: ResMut<Infantry>, mut charges: ResMut<Charges>, mut battle: Option<ResMut<Battle>>) {
    for s in 0..inf.squads.len() {
        let Task::Charge { at, from, set: false } = inf.squads[s].task else { continue };
        if inf.squads[s].side != Side::Player || !arrived(&inf.squads[s]) {
            continue;
        }
        let Some(spot) = charge_spot(&inf.squads[s].soldiers, at, cfg.charge.reach_m) else { continue };
        charges.0.push(Charge { at: spot, left_s: cfg.charge.fuse_s, kg: None });
        inf.order_on_grid(s, OrderKind::Move, from, None, &cfg.infantry, &cfg.pathing);
        inf.squads[s].task = Task::Charge { at, from, set: true };
        let name = inf.squads[s].name.clone();
        if let Some(b) = battle.as_mut() {
            b.say(&name, &format!("Carica piazzata: {:.0} secondi! Via, via!", cfg.charge.fuse_s));
        }
    }
}

/// The charges' fuses burn down; those at their end go off: the crater, the debris, the fireball, the blast on the men
/// of both sides and on the bodies round it.
#[allow(clippy::too_many_arguments)]
pub fn blow_charges(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    mut charges: ResMut<Charges>,
    map: Option<ResMut<VoxelMap>>,
    mut parts: (Option<ResMut<Debris>>, Option<ResMut<Fx>>, MessageWriter<super::Blast>),
    mut foes: (Option<ResMut<Battle>>, Option<ResMut<Infantry>>, Option<ResMut<Hulls>>),
    mut gone: Local<Vec<(IVec3, u8)>>,
) {
    if charges.0.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    for c in &mut charges.0 {
        c.left_s -= dt;
    }
    let Some(mut map) = map else { return };
    let (debris, fx, blasts) = &mut parts;
    let (battle, inf, hulls) = &mut foes;
    let c = &cfg.charge;
    let due: Vec<Charge> = charges.0.iter().filter(|ch| ch.left_s <= 0.0).cloned().collect();
    charges.0.retain(|ch| ch.left_s > 0.0);
    for ch in &due {
        let kg = ch.kg.unwrap_or(c.kg);
        let r = crate::world::damage::men_reach_m(&cfg.damage, kg, 0.0);
        gone.clear();
        super::gunnery::blast_crater(&mut map, &cfg.damage, ch.at, kg, &mut gone);
        if let Some(d) = debris.as_mut() {
            d.spawn(&cfg.debris, &gone, ch.at, map.voxel_m);
        }
        if let Some(f) = fx.as_mut() {
            f.blast(&cfg.fx, ch.at, r * 0.6);
        }
        blasts.write(super::Blast { at: ch.at, radius_m: r, pierce: false });
        if let Some(h) = hulls.as_mut() {
            h.bursts.push(Burst { at: ch.at, on: None, vel: Vec3::ZERO, range: 0.0, pierce: false, dmg: Some(c.hull_dmg), blast: Some(r), horde: false, shot: None, shock: None, own: None });
        }
        if let (Some(b), Some(i)) = (battle.as_mut(), inf.as_mut()) {
            for side in [Side::Raider, Side::Player] {
                b.blast_side(&cfg.ai, i, side, ch.at, r, c.men_dmg, ch.at.xz());
            }
        }
    }
    if !due.is_empty() {
        map.world.commit(cfg.world.skip_boxes_per_commit);
    }
}

/// The engineers' charges: set in the infantry's fixed step, blown in `Update` with the other blasts.
pub struct ChargesPlugin;

impl Plugin for ChargesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Charges>()
            .add_systems(FixedUpdate, set_charges.after(super::orders::keep_orders).in_set(super::PlaySet::Infantry).run_if(resource_exists::<Infantry>))
            .add_systems(Update, blow_charges.after(super::hittable::HitSet::Take));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_charge_goes_at_the_point_when_a_man_got_there_and_where_the_nearest_stands_when_not() {
        // Arrange: two men a metre and ten metres off the point, their feet 2 m up
        let men = [Soldier::new(0, Vec2::new(1.0, 0.0), 2.0, 0.0, 100.0), Soldier::new(0, Vec2::new(10.0, 0.0), 2.0, 0.0, 100.0)];
        // Act
        let near = charge_spot(&men, Vec2::ZERO, 3.0);
        let far = charge_spot(&men, Vec2::new(-20.0, 0.0), 3.0);
        // Assert: at the point, half a metre over the feet; else on the nearest man
        assert_eq!(near, Some(Vec3::new(0.0, 2.5, 0.0)));
        assert_eq!(far, Some(Vec3::new(1.0, 2.5, 0.0)));
    }
}
