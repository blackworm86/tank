//! The command vehicles' own abilities (the director, 2026-12-18; design/regolamento.md §2.1 «Abilità degli scafi»),
//! read from `rules/tank.toml` as `hull_<id>_*`; a hull without a key has none of that ability:
//! - APC, Veicolo di Comando: our men within `command_m` of the hull walk `command_speed_k` faster
//!   ([`crate::systems::infantry::Soldier::hull_k`]) and count at least as under cover worth `command_cover_k`
//!   ([`HullAid::guard_cover`], the director's «riparo minimo»);
//! - light tank, Torretta Robotizzata: the gun's aim time x `aim_k` (its circle closes a quarter faster) and the
//!   Horde's spotting of it x `spotted_k`, both put on the values once with the hull ([`crate::systems::hull::apply`]);
//! - MBT, Torretta Fortificata: once it has stood still `still_s` s, the damage it takes x `still_taken_k` and its
//!   turret x `still_turret_k` ([`HullAid`]).
//!
//! [`hull_step`] puts each fixed step's [`HullAid`] on the fight ([`crate::systems::combat::Battle::hull_aid`]) before
//! the tank drives; the damage to our tank goes through [`crate::systems::combat::Battle::hurt_tank`].

use bevy::prelude::*;

use super::{PlaySet, combat::Battle, hull::HullPick, infantry::Infantry, tank::Tank};
use crate::content::data::Content;

/// A hull's own ability, as its numbers (a factor of 1, a reach of 0: none).
#[derive(Clone, Debug, PartialEq)]
pub struct HullAbility {
    /// Veicolo di Comando: how near the hull, how much faster our men walk, the factor on a hit's chance on them.
    pub command_m: f32,
    /// See `command_m`.
    pub command_speed_k: f32,
    /// See `command_m`.
    pub command_cover_k: f32,
    /// Torretta Robotizzata: the gun's aim time and the Horde's spotting of the hull, factors.
    pub aim_k: f32,
    /// See `aim_k`.
    pub spotted_k: f32,
    /// Torretta Fortificata: seconds standing still before it holds, the damage it takes then and its turret, factors.
    pub still_s: f32,
    /// See `still_s`.
    pub still_taken_k: f32,
    /// See `still_s`.
    pub still_turret_k: f32,
    /// Under this speed (m/s) a hull stands still (`hull_still_mps`).
    pub still_mps: f32,
}

impl Default for HullAbility {
    fn default() -> Self {
        Self { command_m: 0.0, command_speed_k: 1.0, command_cover_k: 1.0, aim_k: 1.0, spotted_k: 1.0, still_s: 0.0, still_taken_k: 1.0, still_turret_k: 1.0, still_mps: 0.2 }
    }
}

fn num(c: &Content, key: &str) -> Option<f32> {
    c.rule("tank", key).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).map(|v| v as f32)
}

impl HullAbility {
    /// Hull `id`'s ability from `rules.tank.hull_<id>_*`.
    pub fn from_content(c: &Content, id: &str) -> Self {
        let d = Self::default();
        let n = |k: &str, v: f32| num(c, &format!("hull_{id}_{k}")).unwrap_or(v);
        Self {
            command_m: n("command_m", d.command_m),
            command_speed_k: n("command_speed_k", d.command_speed_k),
            command_cover_k: n("command_cover_k", d.command_cover_k),
            aim_k: n("aim_k", d.aim_k),
            spotted_k: n("spotted_k", d.spotted_k),
            still_s: n("still_s", d.still_s),
            still_taken_k: n("still_taken_k", d.still_taken_k),
            still_turret_k: n("still_turret_k", d.still_turret_k),
            still_mps: num(c, "hull_still_mps").unwrap_or(d.still_mps),
        }
    }

    /// Whether, still for `still_t` s, the Torretta Fortificata holds.
    pub fn fortified(&self, still_t: f32) -> bool {
        self.still_s > 0.0 && still_t >= self.still_s
    }

    /// The fight's share of the ability with the hull at `at`, still for `still_t` s.
    pub fn aid(&self, at: Vec2, still_t: f32) -> HullAid {
        let fort = self.fortified(still_t);
        let command = self.command_m > 0.0;
        HullAid {
            taken_k: if fort { self.still_taken_k } else { 1.0 },
            turret_k: if fort { self.still_turret_k } else { 1.0 },
            guard: command.then_some((at, self.command_m, self.command_cover_k)),
            march: command.then_some((at, self.command_m, self.command_speed_k)),
        }
    }
}

/// What the hull's ability does to the fight this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HullAid {
    /// The damage our tank takes, and its turret's speed, factors.
    pub taken_k: f32,
    /// See `taken_k`.
    pub turret_k: f32,
    /// Veicolo di Comando: the hull's place, its reach, the factor on a hit's chance on our men within it.
    pub guard: Option<(Vec2, f32, f32)>,
    /// Veicolo di Comando: the hull's place, its reach, the factor on our men's speed within it.
    pub march: Option<(Vec2, f32, f32)>,
}

impl Default for HullAid {
    fn default() -> Self {
        Self { taken_k: 1.0, turret_k: 1.0, guard: None, march: None }
    }
}

/// The factor `aid` (centre, reach, factor) puts on something at `at`: its factor within the reach, else 1.
pub fn within_k(aid: Option<(Vec2, f32, f32)>, at: Vec2) -> f32 {
    aid.filter(|(c, r, _)| c.distance_squared(at) <= r * r).map_or(1.0, |g| g.2)
}

impl HullAid {
    /// The Veicolo di Comando's factor on the cover of one of our men at `at` (1 out of its reach).
    pub fn guard_k(&self, at: Vec2) -> f32 {
        within_k(self.guard, at)
    }

    /// The Veicolo di Comando's «riparo minimo» (the director, 2026-12-18): the factor that brings the chance of
    /// hitting one of our men at `at`, under cover worth `cover_k` (1 in the open), down to its guard's when that is
    /// lower; a man under better cover, or out of its reach, keeps his own (1).
    pub fn guard_cover(&self, at: Vec2, cover_k: f32) -> f32 {
        let g = self.guard_k(at);
        if g < cover_k && cover_k > 0.0 { g / cover_k } else { 1.0 }
    }

    /// The factor on the speed of one of our men at `at`.
    pub fn march_k(&self, at: Vec2) -> f32 {
        within_k(self.march, at)
    }
}

/// The ability of the hull this run plays and how long it has stood still.
#[derive(Resource, Clone, Debug, Default)]
pub struct HullState {
    /// The ability and the hull it is of.
    pub ability: Option<(String, HullAbility)>,
    /// Seconds the hull has stood still.
    pub still_t: f32,
    /// Whether the radio has told what the Torretta Fortificata does.
    pub told: bool,
}

/// Each fixed step before the tank drives: the hull's ability on the fight and on our men.
fn hull_step(time: Res<Time>, content: Option<Res<Content>>, pick: Option<Res<HullPick>>, mut st: ResMut<HullState>, tank: Query<&Tank>, battle: Option<ResMut<Battle>>, inf: Option<ResMut<Infantry>>) {
    let id = pick.map_or_else(|| super::hull::CONFIG_HULL.to_string(), |p| p.0.clone());
    if st.ability.as_ref().is_none_or(|a| a.0 != id)
        && let Some(c) = content.as_deref()
    {
        st.ability = Some((id.clone(), HullAbility::from_content(c, &id)));
    }
    let (Some((_, ab)), Ok(tk)) = (st.ability.clone(), tank.single()) else { return };
    st.still_t = if tk.speed.abs() < ab.still_mps { st.still_t + time.delta_secs() } else { 0.0 };
    let aid = ab.aid(tk.pos, st.still_t);
    if let Some(mut b) = battle {
        if ab.fortified(st.still_t) && !st.told {
            st.told = true;
            b.say("Equipaggio", "Torretta fortificata: da fermi prendiamo meno danni e la torretta gira più in fretta.");
        }
        if b.hull_aid != aid {
            b.hull_aid = aid;
        }
    }
    if let Some(mut i) = inf {
        for q in i.squads.iter_mut() {
            let ours = q.side == super::infantry::Side::Player;
            for m in q.soldiers.iter_mut() {
                let k = if ours { within_k(aid.march, m.pos) } else { 1.0 };
                if m.hull_k != k {
                    m.hull_k = k;
                }
            }
        }
    }
}

/// The hull's ability each fixed step.
pub struct HullAbilityPlugin;

impl Plugin for HullAbilityPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HullState>().add_systems(FixedUpdate, hull_step.before(PlaySet::Tank).run_if(crate::core::battle_runs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Content {
        crate::content::data::load("data".as_ref()).unwrap().0
    }

    #[test]
    fn each_hull_reads_the_directors_ability() {
        let c = data();
        let apc = HullAbility::from_content(&c, "apc");
        assert_eq!((apc.command_m, apc.command_speed_k, apc.command_cover_k), (15.0, 1.25, 0.5));
        assert_eq!((apc.aim_k, apc.still_s), (1.0, 0.0), "the APC has none of the others");
        let light = HullAbility::from_content(&c, "light");
        assert_eq!((light.aim_k, light.spotted_k, light.command_m), (0.75, 0.75, 0.0));
        let mbt = HullAbility::from_content(&c, "mbt");
        assert_eq!((mbt.still_s, mbt.still_taken_k, mbt.still_turret_k), (2.0, 0.75, 1.3));
    }

    #[test]
    fn the_fortified_turret_holds_only_after_two_seconds_still() {
        let mbt = HullAbility { still_s: 2.0, still_taken_k: 0.75, still_turret_k: 1.3, ..Default::default() };
        let moving = mbt.aid(Vec2::ZERO, 1.9);
        assert_eq!((moving.taken_k, moving.turret_k), (1.0, 1.0));
        let held = mbt.aid(Vec2::ZERO, 2.0);
        assert_eq!((held.taken_k, held.turret_k), (0.75, 1.3));
        assert!(held.guard.is_none() && held.march.is_none());
    }

    #[test]
    fn the_command_vehicle_helps_our_men_within_its_reach_only() {
        let apc = HullAbility { command_m: 15.0, command_speed_k: 1.25, command_cover_k: 0.5, ..Default::default() };
        let aid = apc.aid(Vec2::new(10.0, 0.0), 0.0);
        assert_eq!((aid.march_k(Vec2::new(24.0, 0.0)), aid.guard_k(Vec2::new(24.0, 0.0))), (1.25, 0.5));
        assert_eq!((aid.march_k(Vec2::new(26.0, 0.0)), aid.guard_k(Vec2::new(26.0, 0.0))), (1.0, 1.0));
        assert_eq!((aid.taken_k, aid.turret_k), (1.0, 1.0), "standing still does nothing for the APC");
        // riparo minimo: in the open, x0.5; under light cover (x0.65), brought to 0.5; under heavy (x0.35), his own
        let near = Vec2::new(20.0, 0.0);
        assert_eq!(aid.guard_cover(near, 1.0), 0.5);
        assert!((0.65 * aid.guard_cover(near, 0.65) - 0.5).abs() < 1e-6);
        assert_eq!(aid.guard_cover(near, 0.35), 1.0);
        assert_eq!(aid.guard_cover(Vec2::new(30.0, 0.0), 1.0), 1.0, "out of its reach");
    }
}
