//! The engineers' demolition charge (S5, design/montagna.md): the role's special from the order menu
//! ([`crate::systems::orders::Command::Charge`]). The squad goes to the point; there (or as near as it got, within
//! `reach_m`) the charge is set half a metre over its feet, the squad heads back where it set out from, and after
//! `fuse_s` the charge goes off: a crater in the voxels as a shell's of its mass (so it opens a wall, a pillar, the
//! sluice gate of a dam), the blast on the men of both sides and on the bodies round it.
//!
//! - **The shaped charges** (design/soldati.md §5, the engineer's level 3, [`crate::systems::jobs::Power::Shaped`]):
//!   a squad with an engineer of that level sets a shaped charge ([`Shaped`]): its crater is `shaped_kg_k` × the
//!   charge's, a wider breach in a wall, and on the vehicles round it `shaped_hull_k` × the damage, through
//!   `shaped_pen_mm` of plate ([`blow_of`]).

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
    /// A shaped charge (the engineer's level 3): its crater × the charge's explosive, a wider breach.
    pub shaped_kg_k: f32,
    /// A shaped charge: its damage to a body × `hull_dmg`, anti-tank.
    pub shaped_hull_k: f32,
    /// A shaped charge: the plate it goes through on a vehicle near it, mm (a plain charge's blast only thin plate).
    pub shaped_pen_mm: f32,
}

/// What a charge of `kg` does when it goes off ([`blow_of`]): the explosive its crater is of, its damage to a body,
/// the plate it goes through on a vehicle (`None`: a blast's, `rules.damage.pen_he`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    /// See the type.
    pub crater_kg: f32,
    /// See the type.
    pub hull_dmg: f32,
    /// See the type.
    pub pen_mm: Option<f32>,
}

/// A charge of `kg` going off, `shaped` or not (design/soldati.md §5): a shaped one's crater is `shaped_kg_k` × its
/// explosive and it strikes a vehicle `shaped_hull_k` × as hard, through `shaped_pen_mm`.
pub fn blow_of(c: &ChargeCfg, kg: f32, shaped: bool) -> Blow {
    if shaped {
        Blow { crater_kg: kg * c.shaped_kg_k, hull_dmg: c.hull_dmg * c.shaped_hull_k, pen_mm: Some(c.shaped_pen_mm) }
    } else {
        Blow { crater_kg: kg, hull_dmg: c.hull_dmg, pen_mm: None }
    }
}

/// The spots of the shaped charges set and not gone off (a charge set there is one): the engineer's level 3.
#[derive(Resource, Clone, Debug, Default)]
pub struct Shaped(pub Vec<Vec3>);

/// Whether squad `s` sets shaped charges: one of its men alive holds the power (an engineer from his level 3; never
/// before the levels gate the powers, never a raider).
pub fn sets_shaped(inf: &Infantry, s: usize) -> bool {
    inf.squads.get(s).is_some_and(|q| q.soldiers.iter().any(|m| m.alive() && m.job.holds(crate::systems::jobs::Power::Shaped)))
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
pub fn set_charges(cfg: Res<GameConfig>, mut inf: ResMut<Infantry>, mut charges: ResMut<Charges>, mut battle: Option<ResMut<Battle>>, mut shaped: Option<ResMut<Shaped>>) {
    for s in 0..inf.squads.len() {
        let Task::Charge { at, from, set: false } = inf.squads[s].task else { continue };
        if inf.squads[s].side != Side::Player || !arrived(&inf.squads[s]) {
            continue;
        }
        let Some(spot) = charge_spot(&inf.squads[s].soldiers, at, cfg.charge.reach_m) else { continue };
        charges.0.push(Charge { at: spot, left_s: cfg.charge.fuse_s, kg: None });
        let cave = sets_shaped(&inf, s) && shaped.as_mut().is_some_and(|sh| {
            sh.0.push(spot);
            true
        });
        inf.order_on_grid(s, OrderKind::Move, from, None, &cfg.infantry, &cfg.pathing);
        inf.squads[s].task = Task::Charge { at, from, set: true };
        let name = inf.squads[s].name.clone();
        if let Some(b) = battle.as_mut() {
            let what = if cave { "Carica cava piazzata" } else { "Carica piazzata" };
            b.say(&name, &format!("{what}: {:.0} secondi! Via, via!", cfg.charge.fuse_s));
        }
    }
    // An engineer sent alone (orders::Solo::Charge, from his card): there (or as near as he got), his charge, a shaped
    // one if his level opened them, then back to his squad.
    for s in 0..inf.squads.len() {
        if inf.squads[s].side != Side::Player {
            continue;
        }
        for j in 0..inf.squads[s].soldiers.len() {
            let m = &inf.squads[s].soldiers[j];
            let Some(super::orders::Solo::Charge { at }) = m.solo else { continue };
            if !m.alive() || m.moving() {
                continue;
            }
            let Some(spot) = charge_spot(std::slice::from_ref(m), at, cfg.charge.reach_m) else { continue };
            charges.0.push(Charge { at: spot, left_s: cfg.charge.fuse_s, kg: None });
            let cave = m.job.holds(crate::systems::jobs::Power::Shaped) && shaped.as_mut().is_some_and(|sh| {
                sh.0.push(spot);
                true
            });
            super::orders::send_back(&mut inf, (s, j), false, &cfg.infantry, &cfg.pathing);
            let name = inf.squads[s].name.clone();
            if let Some(b) = battle.as_mut() {
                let what = if cave { "Carica cava piazzata" } else { "Carica piazzata" };
                b.say(&name, &format!("{what}: {:.0} secondi! Rientro.", cfg.charge.fuse_s));
            }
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
    mut shaped: Option<ResMut<Shaped>>,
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
        // a shaped charge's (the engineer's level 3): a wider breach, anti-tank on the vehicles round it
        let cave = shaped.as_mut().and_then(|sh| sh.0.iter().position(|p| *p == ch.at).map(|k| sh.0.swap_remove(k))).is_some();
        let blow = blow_of(c, kg, cave);
        gone.clear();
        super::gunnery::blast_crater(&mut map, &cfg.damage, ch.at, blow.crater_kg, &mut gone);
        if let Some(d) = debris.as_mut() {
            d.spawn(&cfg.debris, &gone, ch.at, map.voxel_m);
        }
        if let Some(f) = fx.as_mut() {
            f.blast(&cfg.fx, ch.at, r * 0.6);
        }
        blasts.write(super::Blast { at: ch.at, radius_m: r, pierce: false });
        if let Some(h) = hulls.as_mut() {
            h.bursts.push(Burst { at: ch.at, on: None, vel: Vec3::ZERO, range: 0.0, pierce: false, dmg: Some(blow.hull_dmg), blast: Some(r), horde: false, shot: None, shock: blow.pen_mm, own: None });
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
            .init_resource::<Shaped>()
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

    /// P4 (design/soldati.md §5): the engineer's shaped charges, at his level 3, open a wider breach and strike the
    /// vehicles round them through their plate; a plain charge's blast stays as it was.
    #[test]
    fn a_shaped_charge_opens_a_wider_breach_and_strikes_a_vehicle_through_its_plate() {
        // Arrange: the shipped charge, an engineer of level 3 and one of level 2 in two squads
        let cfg = GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).expect("the shipped config");
        let c = &cfg.charge;
        let man = |open: u32| {
            let mut m = Soldier::new(0, Vec2::ZERO, 0.0, 0.0, 100.0);
            (m.job.open, m.job.gated) = (open, true);
            m
        };
        let p = crate::systems::jobs::Power::Shaped.bit();
        let mut inf = Infantry {
            squads: vec![super::super::infantry::Squad::new(Side::Player, vec![man(0), man(p)]), super::super::infantry::Squad::new(Side::Player, vec![man(0)])],
            nav: super::super::pathing::NavGrid::flat(8, 1.0),
            selected: None,
            links: Default::default(),
        };
        // Act
        let (plain, cave) = (blow_of(c, c.kg, false), blow_of(c, c.kg, true));
        // Assert: the plain charge as before; the shaped one's crater bigger, harder on a vehicle, through more plate
        assert_eq!(plain, Blow { crater_kg: c.kg, hull_dmg: c.hull_dmg, pen_mm: None });
        assert!(cave.crater_kg > plain.crater_kg && cave.hull_dmg > plain.hull_dmg, "{cave:?}");
        assert!(cave.pen_mm.is_some_and(|mm| mm > 15.0), "through more than a blast's thin plate: {cave:?}");
        // only a squad with an engineer whose level opened them sets them; none before the levels gate the powers
        assert!(sets_shaped(&inf, 0) && !sets_shaped(&inf, 1));
        inf.squads[0].soldiers[1].hp = 0.0;
        assert!(!sets_shaped(&inf, 0), "the engineer of level 3 dead");
        inf.squads[1].soldiers[0].job.gated = false;
        assert!(!sets_shaped(&inf, 1), "ungated: not the new power");
    }
}
