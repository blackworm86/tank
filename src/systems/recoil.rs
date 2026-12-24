//! The hovertank's recoil (design/ratti-nuove-unita.md §1.2): at each shot it goes back against the line of fire, as
//! far as its weapon's row of the table says (`hull.<id>.recoil_m`, metres a shot); a burst or a salvo is one push
//! (`recoil_burst`), a flamethrower or the Gatling push by the second of fire (`recoil_held`). The push is spread over
//! `recoil_push_s`; a wall, a tree or another hull behind it stops it there, without harm, and the rest of the push is
//! spent. A hull without a table does not recoil.

use std::collections::HashMap;

use bevy::prelude::*;

use super::{
    PlaySet,
    gunnery::{Shell, Tracer},
    hull::HullPick,
    obstacles::{Blockers, Over},
    tank::{Ground, Tank, TankCfg},
};
use crate::{config::GameConfig, content::data::Content, world::VoxelMap};

/// A hull's recoil, from its data (`hull.<id>.recoil_*`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecoilTable {
    /// Metres a shot by main weapon id (a burst's, a salvo's; a second's for the held weapons).
    pub per: HashMap<String, f32>,
    /// The weapons whose row is a second of fire (the flamethrower, the Gatling).
    pub held: Vec<String>,
    /// The weapons whose row is a burst or a salvo: its rounds closer than `group_s` push once.
    pub burst: Vec<String>,
    /// Seconds a push takes.
    pub push_s: f32,
    /// Rounds of a burst weapon closer than this, seconds, are one burst.
    pub group_s: f32,
    /// A held weapon's round counts the seconds since the last, at most this ...
    pub held_max_s: f32,
    /// ... and the first of a stream this many.
    pub held_first_s: f32,
}

impl RecoilTable {
    /// Hull `id`'s recoil, `None` for a hull without a `recoil_m` table.
    pub fn from_content(c: &Content, id: &str) -> Option<Self> {
        let e = c.entry("hull", id)?;
        let t = e.fields.get("recoil_m")?.as_table()?;
        let per = t.iter().filter_map(|(k, v)| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)).map(|m| (k.clone(), m as f32))).collect();
        let list = |f: &str| e.fields.get(f).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let n = |f: &str, d: f32| e.num(f).map_or(d, |v| v as f32);
        Some(Self {
            per,
            held: list("recoil_held"),
            burst: list("recoil_burst"),
            push_s: n("recoil_push_s", 0.25).max(1e-3),
            group_s: n("recoil_group_s", 0.6),
            held_max_s: n("recoil_held_max_s", 0.25),
            held_first_s: n("recoil_held_first_s", 0.1),
        })
    }
}

/// The recoil of the hull in play: its table, the last round and the push still to come.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Recoil {
    /// The hull's table; `None`: it does not recoil.
    pub table: Option<RecoilTable>,
    /// The hull the table is of.
    pub hull: String,
    /// The last round: its weapon and when, seconds.
    pub last: Option<(String, f32)>,
    /// The push still to come (x, z), metres, and how fast it goes, metres a second.
    pub left: Vec2,
    /// See `left`.
    pub speed: f32,
}

impl Recoil {
    /// The metres a round of `weapon` fired at `now` (seconds) pushes: its row; nothing for a burst's later rounds;
    /// a held weapon's row times the seconds since its last round.
    pub fn fired(&mut self, weapon: &str, now: f32) -> f32 {
        let Some(t) = &self.table else { return 0.0 };
        let row = t.per.get(weapon).copied().unwrap_or(0.0);
        let since = self.last.as_ref().filter(|(w, _)| w == weapon).map(|(_, at)| now - at);
        let m = if t.held.iter().any(|w| w == weapon) {
            row * since.map_or(t.held_first_s, |s| s.clamp(0.0, t.held_max_s))
        } else if t.burst.iter().any(|w| w == weapon) && since.is_some_and(|s| s < t.group_s) {
            0.0
        } else {
            row
        };
        self.last = Some((weapon.to_string(), now));
        m
    }

    /// A push of `m` metres against `fire` (the line of fire, x z), spread over the table's `push_s`.
    pub fn push(&mut self, fire: Vec2, m: f32) {
        let Some(t) = &self.table else { return };
        let Some(dir) = fire.try_normalize() else { return };
        if m <= 0.0 {
            return;
        }
        self.left -= dir * m;
        self.speed = self.speed.max(self.left.length() / t.push_s);
    }

    /// One step of the push: the hull moved back as far as it fits; a step that does not fit is tried shorter, and
    /// when nothing fits the rest is spent (a wall, a tree, a hull behind it: no harm). True when it moved.
    pub fn step(&mut self, tank: &mut Tank, cfg: &TankCfg, ground: &impl Ground, dt: f32) -> bool {
        self.step_with(dt, |d| tank.shove(cfg, ground, d))
    }

    /// [`Self::step`] for any hull: `shove` moves it by a step (x, z) when it fits there and says whether it did (the
    /// Rats' hulls on the field, src/horde/rats.rs).
    pub fn step_with(&mut self, dt: f32, mut shove: impl FnMut(Vec2) -> bool) -> bool {
        if self.left.length_squared() < 1e-8 {
            self.left = Vec2::ZERO;
            self.speed = 0.0;
            return false;
        }
        let mut d = self.left.clamp_length_max(self.speed * dt);
        for _ in 0..4 {
            if shove(d) {
                self.left -= d;
                return true;
            }
            d *= 0.5;
        }
        self.left = Vec2::ZERO;
        self.speed = 0.0;
        false
    }
}

/// The recoil's table read for the hull picked, and the main gun's rounds pushing the tank back.
pub struct RecoilPlugin;

impl Plugin for RecoilPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Recoil>().add_systems(FixedUpdate, recoil_step.after(PlaySet::Tank).before(PlaySet::Shells).run_if(resource_exists::<VoxelMap>));
    }
}

/// Each fixed step: the table of the hull picked; each new round of the main gun (a shell with its tracer, spawned by
/// the tank's step) a push against its flight; then the push goes on.
#[allow(clippy::too_many_arguments)]
fn recoil_step(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    map: Res<VoxelMap>,
    blockers: Option<Res<Blockers>>,
    content: Option<Res<Content>>,
    pick: Option<Res<HullPick>>,
    lo: Option<Res<super::loadout::Loadout>>,
    mut rec: ResMut<Recoil>,
    shells: Query<&Shell, (Added<Shell>, With<Tracer>)>,
    mut tanks: Query<&mut Tank>,
) {
    let hull = pick.as_deref().map_or(super::hull::CONFIG_HULL, |p| p.0.as_str());
    if rec.hull != hull {
        let table = content.as_deref().and_then(|c| RecoilTable::from_content(c, hull));
        *rec = Recoil { table, hull: hull.to_string(), ..default() };
    }
    if rec.table.is_none() {
        return;
    }
    let Ok(mut tank) = tanks.single_mut() else { return };
    let now = time.elapsed_secs();
    let weapon = lo.as_deref().map_or(super::hull::CONFIG_WEAPON, |l| l.weapon.as_str());
    for s in &shells {
        let m = rec.fired(weapon, now);
        if m > 0.0 {
            println!("rustline arretramento: {weapon}, {m:.2} m indietro da ({:.1}, {:.1})", tank.pos.x, tank.pos.y);
        }
        let fire = Vec2::new(s.vel.x, s.vel.z);
        let fire = if fire.length_squared() > 1e-6 { fire } else { Vec2::new(tank.turret_yaw.sin(), tank.turret_yaw.cos()) };
        rec.push(fire, m);
    }
    let ground = Over(&*map, blockers.as_deref());
    rec.step(&mut tank, &cfg.tank, &ground, time.delta_secs());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> RecoilTable {
        RecoilTable {
            per: [("c105".to_string(), 2.5), ("mlrs".to_string(), 0.4), ("flamer".to_string(), 0.2)].into_iter().collect(),
            held: vec!["flamer".into()],
            burst: vec!["mlrs".into()],
            push_s: 0.25,
            group_s: 0.6,
            held_max_s: 0.25,
            held_first_s: 0.1,
        }
    }

    #[test]
    fn a_salvo_pushes_once_a_held_flame_by_its_seconds_and_an_unknown_weapon_not_at_all() {
        let mut r = Recoil { table: Some(table()), ..default() };
        assert_eq!(r.fired("mlrs", 0.0), 0.4);
        assert_eq!(r.fired("mlrs", 0.16), 0.0, "the salvo's next rocket");
        assert_eq!(r.fired("mlrs", 5.0), 0.4, "a new salvo");
        assert!((r.fired("flamer", 6.0) - 0.02).abs() < 1e-6, "the first lick: 0.1 s of flame");
        assert!((r.fired("flamer", 6.08) - 0.016).abs() < 1e-5, "then the seconds since the last");
        assert!((r.fired("flamer", 9.0) - 0.05).abs() < 1e-6, "a pause counts at most 0.25 s");
        assert_eq!(r.fired("nothing", 10.0), 0.0);
        let mut none = Recoil::default();
        assert_eq!(none.fired("c105", 0.0), 0.0, "no table, no recoil");
        none.push(Vec2::X, 3.0);
        assert_eq!(none.left, Vec2::ZERO);
    }

    #[test]
    fn the_push_goes_against_the_fire_at_its_pace() {
        let mut r = Recoil { table: Some(table()), ..default() };
        r.push(Vec2::new(0.0, 2.0), 2.5);
        assert_eq!(r.left, Vec2::new(0.0, -2.5));
        assert!((r.speed - 10.0).abs() < 1e-5, "2.5 m in a quarter of a second");
    }
}
