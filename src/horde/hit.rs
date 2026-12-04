//! The Horde's vehicles hit (P15 (b); js/systems/combat.js `explode`, `dmgTo`, `kill`, js/armour.js @35266ce).
//!
//! - The tank's rounds: a round whose flight passes through a vehicle's body (its radius, from 0.2 m under its ground
//!   to 2.8 m over it, as `updateProjectiles`) bursts on it, a direct hit on the plate it meets; every burst splashes
//!   the vehicles near it (`blast x blast_k` plus 0.6 of their radius, `splash_veh`, less for a piercing round).
//!   [`shell_meets`] is called once by the gun's flight (`fly_shells`) and queues them in [`Hulls`].
//! - The player's men and the coax fire at the vehicles they see (`Battle::hulls`, the hook in combat.rs); their hits
//!   come back in `Battle::hull_hits` as bullets on a point of the silhouette.
//! - Each hit goes through the plates ([`super::armour`]): its type's share on vehicles (`dk_<type>_veh`) times what
//!   gets through; a component may break (a track stops it, an engine slows it, fuel burns it, the ammunition may
//!   blow it up).
//! - A burning vehicle loses `arm_burn_dps`; a vehicle with no hit points left is a wreck: a burst, a kill, the
//!   Chief's tank's radio line (`unit.boss.death_say`), and it smokes where it stands for `wreck_s`, a hull the others
//!   drive round, then is gone.

use bevy::prelude::*;

use super::{
    Fleet, rule,
    armour::{ArmRules, Body, DType, Plates, Res as Hit, comp_name, geom, strike},
};
use crate::{
    config::GameConfig,
    content::data::Content,
    systems::{
        combat::{Battle, HullMark},
        fx::Fx,
        gunnery::{Flight, Shell},
        mission::{Mission, Outcome},
    },
};

/// A vehicle's body as the gun's flight sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// Its id.
    pub id: u32,
    /// Where it stands (x, z) and its ground's height, metres.
    pub pos: Vec2,
    /// See `pos`.
    pub y: f32,
    /// Body radius, metres.
    pub rad: f32,
}

/// One of the tank's rounds bursting: on a vehicle (a direct hit) or anywhere (its splash).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    /// Where, metres.
    pub at: Vec3,
    /// The vehicle it struck, if it struck one.
    pub on: Option<u32>,
    /// Its flight's velocity, m/s.
    pub vel: Vec3,
    /// How far it flew (x, z), metres: a piercing round's bite falls with it.
    pub range: f32,
    /// A piercing round.
    pub pierce: bool,
}

/// The vehicles' bodies for the gun, and the bursts the gun's flight has queued for them.
#[derive(Resource, Clone, Debug, Default)]
pub struct Hulls {
    /// The live vehicles, set each frame.
    pub marks: Vec<Mark>,
    /// Bursts not yet taken.
    pub bursts: Vec<Burst>,
}

/// After a round's flight step from `from`: if it passed through a vehicle's body before its end, it bursts there
/// (a direct hit). Every burst is queued in `hulls`. Returns the flight as it ends: `Hit` at the vehicle, or as it was.
pub fn shell_meets(hulls: Option<&mut Hulls>, cfg: &GameConfig, from: Vec3, shell: &Shell, flight: Flight) -> Flight {
    let Some(h) = hulls else { return flight };
    let end = match flight {
        Flight::Hit(p) => p,
        _ => shell.pos,
    };
    let pierce = cfg.shell.get(shell.kind).is_some_and(|d| d.pierce);
    let range = |p: Vec3| (p.xz() - shell.origin).length();
    let n = ((end - from).length() / 0.25).ceil().max(1.0) as usize;
    for i in 1..=n {
        let p = from.lerp(end, i as f32 / n as f32);
        if let Some(m) = h.marks.iter().find(|m| m.pos.distance_squared(p.xz()) < m.rad * m.rad && p.y > m.y - 0.2 && p.y < m.y + 2.8) {
            h.bursts.push(Burst { at: p, on: Some(m.id), vel: shell.vel, range: range(p), pierce });
            return Flight::Hit(p);
        }
    }
    if let Flight::Hit(p) = flight {
        if std::env::var_os("RUSTLINE_ORDA_COLPI").is_some() {
            let near = h.marks.iter().map(|m| (m.pos.distance(p.xz()), m.y)).min_by(|a, b| a.0.total_cmp(&b.0));
            println!("rustline orda: scoppio a {:.1} {:.1} {:.1}, da {:.1} {:.1} {:.1}, mezzo piu' vicino {:?}", p.x, p.y, p.z, from.x, from.y, from.z, near);
        }
        h.bursts.push(Burst { at: p, on: None, vel: shell.vel, range: range(p), pierce });
    }
    flight
}

/// A number in 0..1 from the fleet's dice.
fn next(x: &mut u32) -> f32 {
    let mut v = (*x).max(1);
    v ^= v << 13;
    v ^= v >> 17;
    v ^= v << 5;
    *x = v;
    (v >> 8) as f32 / (1u32 << 24) as f32
}

/// Each frame: the bursts and the rounds that hit go through the vehicles' plates, the burning ones burn, the dead
/// become wrecks; the live ones are marked for the gun and the men's fire.
#[allow(clippy::too_many_arguments)]
pub fn take_hits(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    mut fleet: ResMut<Fleet>,
    hulls: Option<ResMut<Hulls>>,
    battle: Option<ResMut<Battle>>,
    mission: Option<Res<Mission>>,
    content: Option<Res<Content>>,
    fx: Option<ResMut<Fx>>,
) {
    let (Some(mut hulls), Some(mut b), Some(c)) = (hulls, battle, content) else { return };
    if fleet.vehs.is_empty() {
        hulls.marks.clear();
        b.hulls.clear();
        return;
    }
    if fleet.arm.is_none() {
        fleet.arm = Some(ArmRules::from_content(&c));
        fleet.plates = fleet.defs.iter().map(|d| Plates::of(&c, &d.id, d.tracked())).collect();
        fleet.wreck_s = rule(&c, "horde", "wreck_s");
    }
    let playing = mission.is_none_or(|m| m.outcome == Outcome::Playing);
    let (dt, now) = (time.delta_secs(), b.t);
    fleet.now = now;
    let Some(r) = fleet.arm.clone() else { return };
    let mut dice = fleet.rng;
    let mut roll = || next(&mut dice);
    let (gun, cb) = (&cfg.gun, &cfg.combat);
    let fleet = &mut *fleet;
    let (defs, plates) = (&fleet.defs, &fleet.plates);
    let mut lines: Vec<String> = Vec::new();
    // what a hit does to vehicle v: through its plates, then its components
    let mut hit = |v: &mut super::Veh, aim: Vec3, d: Vec3, dt_: DType, pen: f32, cal: f32, dmg: f32, from: Option<Vec2>, roll: &mut dyn FnMut() -> f32| {
        let Some(pl) = plates.get(v.kind) else { return };
        let body = Body { at: Vec3::new(v.d.pos.x, v.y, v.d.pos.y), heading: v.d.heading, turret_yaw: v.turret_yaw, rad: v.d.rad, plates: pl };
        let g = geom(&body, aim, d, r.scale);
        let mut rl = || roll();
        let s = strike(&r, &g, dt_, pen, cal, &mut rl);
        let amt = dmg * r.dk(dt_) * s.k;
        v.hp -= amt;
        if let Some(cp) = s.comp
            && v.hp > 0.0
        {
            if v.comps.hit(&r, cp, now, &mut rl) {
                v.hp = 0.0;
                lines.push(format!("{}: SANTABARBARA!", defs[v.kind].id));
            } else {
                lines.push(format!("{}: {}", defs[v.kind].id, comp_name(cp)));
            }
        }
        if (dt_ != DType::Bullet || s.res == Hit::Pen) && amt >= 0.5 {
            lines.push(format!("{} colpito ({:?} {:?} {:.0} mm, {:?}): -{:.0}, {:.0} pv", defs[v.kind].id, dt_, g.face, s.eff, s.res, amt, v.hp.max(0.0)));
        }
        if let Some(f) = from {
            v.alert = Some(f);
        }
    };
    // the tank's rounds
    for burst in std::mem::take(&mut hulls.bursts) {
        if let Some(id) = burst.on
            && let Some(v) = fleet.vehs.iter_mut().find(|v| v.d.id == id && v.hp > 0.0)
        {
            let (dt_, pen) = if burst.pierce { (DType::Ap, gun.pen_mm * (1.0 - burst.range / gun.ap_falloff_m.max(1.0)).max(gun.ap_falloff_min)) } else { (DType::He, r.pen_he) };
            let from = burst.at.xz() - burst.vel.xz().normalize_or_zero() * burst.range;
            hit(v, burst.at, burst.vel, dt_, pen, 75.0, gun.damage, Some(from), &mut roll);
        }
        let reach = gun.blast_m * cb.blast_k * if burst.pierce { cb.ap_blast_k } else { 1.0 };
        for v in fleet.vehs.iter_mut().filter(|v| v.hp > 0.0 && Some(v.d.id) != burst.on) {
            let centre = Vec3::new(v.d.pos.x, v.y + 0.9, v.d.pos.y);
            let (dd, rr) = (centre.distance(burst.at), reach + v.d.rad * 0.6);
            if dd >= rr {
                continue;
            }
            let a = gun.damage * (1.0 - dd / rr) * r.splash_veh * if burst.pierce { r.splash_pierce } else { 1.0 };
            hit(v, centre, centre - burst.at, DType::He, r.pen_he, 75.0, a, None, &mut roll);
        }
    }
    // the men's and the coax's rounds
    for h in std::mem::take(&mut b.hull_hits) {
        let Some(v) = fleet.vehs.iter_mut().find(|v| v.d.id == h.id && v.hp > 0.0) else { continue };
        let Some(pl) = plates.get(v.kind) else { continue };
        let body = Body { at: Vec3::new(v.d.pos.x, v.y, v.d.pos.y), heading: v.d.heading, turret_yaw: v.turret_yaw, rad: v.d.rad, plates: pl };
        let aim = body.silhouette([roll(), roll(), roll()]);
        hit(v, aim, aim - h.from, DType::Bullet, r.pen_bullet, 8.0, h.damage, Some(h.from.xz()), &mut roll);
    }
    // fire, tracks mended, deaths
    let mut fx = fx;
    let burning = fleet.vehs.iter().filter(|v| v.hp > 0.0 && v.comps.burning(now)).count() + fleet.vehs.iter().filter(|v| v.wreck(now, fleet.wreck_s)).count();
    for v in fleet.vehs.iter_mut() {
        let at = Vec3::new(v.d.pos.x, v.y + 1.2, v.d.pos.y);
        if v.hp > 0.0 {
            v.comps.mend(now);
            if v.comps.burning(now) && playing {
                v.hp -= r.burn_dps * dt;
                if let Some(f) = fx.as_deref_mut() {
                    f.fire_tick(&cfg.fx, at, burning);
                }
            }
        }
        if v.hp <= 0.0 && v.dead_t.is_none() {
            v.hp = 0.0;
            v.dead_t = Some(now);
            v.d.path.clear();
            v.d.moving = false;
            v.d.vs = 0.0;
            b.kills += 1;
            let id = &defs[v.kind].id;
            lines.push(format!("{id} distrutto"));
            if let Some(f) = fx.as_deref_mut() {
                f.blast(&cfg.fx, at, 2.2);
            }
            if let Some(say) = c.text(&format!("unit.{id}.death_say")) {
                b.say("Radio", say);
            }
        } else if v.wreck(now, fleet.wreck_s)
            && let Some(f) = fx.as_deref_mut()
        {
            f.fire_tick(&cfg.fx, at, burning);
        }
    }
    fleet.rng = dice;
    for l in lines {
        println!("rustline orda: {l}");
    }
    // the live ones, for the gun and the men
    hulls.marks = fleet.vehs.iter().filter(|v| v.hp > 0.0).map(|v| Mark { id: v.d.id, pos: v.d.pos, y: v.y, rad: v.d.rad }).collect();
    b.hulls = fleet
        .vehs
        .iter()
        .filter(|v| v.hp > 0.0)
        .map(|v| HullMark { id: v.d.id, at: Vec3::new(v.d.pos.x, v.y + plates.get(v.kind).map_or(1.0, |p| p.height * 0.6), v.d.pos.y), moving: v.d.moving && v.d.vs.abs() > 0.5 })
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_flying_through_a_body_bursts_on_it_and_one_on_the_ground_only_splashes() {
        let cfg = crate::config::GameConfig::load("config/game.toml".as_ref()).unwrap();
        let mut h = Hulls { marks: vec![Mark { id: 7, pos: Vec2::new(10.0, 0.0), y: 0.0, rad: 2.0 }], bursts: Vec::new() };
        let shell = Shell { pos: Vec3::new(14.0, 1.0, 0.0), vel: Vec3::new(400.0, 0.0, 0.0), origin: Vec2::ZERO, end_d: 500.0, overflown: false, life: 3.0, kind: 0 };
        let f = shell_meets(Some(&mut h), &cfg, Vec3::new(4.0, 1.0, 0.0), &shell, Flight::Flying);
        let Flight::Hit(p) = f else { panic!("no burst: {f:?}") };
        assert!((p.x - 8.0).abs() < 0.3, "at the body's near edge: {p}");
        assert_eq!(h.bursts[0].on, Some(7));
        // over it (3 m above its ground): it flies on
        let high = Shell { pos: Vec3::new(14.0, 3.5, 0.0), ..shell.clone() };
        assert_eq!(shell_meets(Some(&mut h), &cfg, Vec3::new(4.0, 3.5, 0.0), &high, Flight::Flying), Flight::Flying);
        // a burst on the ground near it: queued for the splash, on nobody
        let g = shell_meets(Some(&mut h), &cfg, Vec3::new(0.0, 1.0, 5.0), &shell, Flight::Hit(Vec3::new(1.0, 0.0, 5.0)));
        assert_eq!(g, Flight::Hit(Vec3::new(1.0, 0.0, 5.0)));
        assert_eq!(h.bursts.last().unwrap().on, None);
    }
}
