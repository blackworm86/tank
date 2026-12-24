//! The Horde's vehicles hit (P15 (b); js/systems/combat.js `explode`, `dmgTo`, `kill` @35266ce), on the shared
//! "hit and destroyed" ([`crate::systems::hittable`]): each vehicle holds a [`Hittable`].
//!
//! - The tank's rounds burst on a vehicle they fly through (a body of its radius, 2.8 m high, as
//!   `updateProjectiles`) and splash the others; the player's men and the coax fire at the vehicles they see. Each
//!   hit goes through the vehicle's plates ([`hit_body`]).
//! - A burning vehicle loses `arm_burn_dps`; one with no hit points left is a wreck: a burst, a kill, the Chief's
//!   tank's radio line (`unit.boss.death_say`), [`Destroyed`]; it smokes where it stands for `wreck_s`, a hull the
//!   others drive round, then is gone.

use bevy::prelude::*;

use super::{Fleet, rule};
use crate::{
    config::GameConfig,
    content::data::Content,
    systems::{
        armour::{Body, DType, Res as Got, comp_name},
        combat::Battle,
        fx::Fx,
        hittable::{Burst, Destroyed, HitCtx, HitIn, Hittable, Hulls, Mark, PROP_BASE, SmallHit, hit_body},
        mission::{Mission, Outcome},
    },
};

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
    (mut bursts, mut smalls, mut dead): (MessageReader<Burst>, MessageReader<SmallHit>, MessageWriter<Destroyed>),
) {
    let (Some(mut hulls), Some(mut b), Some(c)) = (hulls, battle, content) else { return };
    let bs: Vec<Burst> = bursts.read().copied().collect();
    let ss: Vec<SmallHit> = smalls.read().copied().filter(|s| s.id < PROP_BASE).collect();
    if fleet.vehs.is_empty() {
        hulls.set_marks(|id| id < PROP_BASE, []);
        return;
    }
    if fleet.plates.is_empty() {
        fleet.plates = fleet.defs.iter().map(|d| hulls.plates(&c, &d.id, d.tracked()).clone()).collect();
        fleet.wreck_s = rule(&c, "horde", "wreck_s");
    }
    let r = hulls.rules(&c);
    fleet.arm = Some(r.clone());
    let cx = HitCtx { r: &r, gun: &cfg.gun, combat: &cfg.combat };
    let playing = mission.is_none_or(|m| m.outcome == Outcome::Playing);
    let (dt, now) = (time.delta_secs(), b.t);
    fleet.now = now;
    let fleet = &mut *fleet;
    let (defs, plates, wreck_s) = (&fleet.defs, &fleet.plates, fleet.wreck_s);
    // the Rats' hulls beside us (src/horde/rats.rs): the Horde's rounds strike them, ours pass
    let ally = |kind: usize| fleet.rats_ally && defs.get(kind).is_some_and(|d| d.team == super::rats::TEAM);
    let mut lines: Vec<String> = Vec::new();
    let mut fx = fx;
    let burning = fleet.vehs.iter().filter(|v| (v.hit.alive() && v.hit.comps.burning(now)) || v.hit.wreck(now, wreck_s)).count();
    for v in fleet.vehs.iter_mut() {
        let Some(pl) = plates.get(v.kind) else { continue };
        let id = &defs[v.kind].id;
        let body = Body { at: Vec3::new(v.d.pos.x, v.y, v.d.pos.y), heading: v.d.heading, turret_yaw: v.turret_yaw, rad: v.d.rad, plates: pl };
        // the Horde's own rounds pass its vehicles (no friendly fire); an ally's take the Horde's, not ours
        let side = ally(v.kind);
        // under a pulse shield's dome a burst outside it does not reach the hull (crate::horde::rats::modules)
        let chest = Vec3::new(v.d.pos.x, v.y + 1.2, v.d.pos.y);
        let mut hits: Vec<HitIn> = bs.iter().filter(|u| u.horde == side && (u.on == Some(v.hit.id) || !b.spared(chest, u.at))).map(|u| HitIn::Burst(*u)).collect();
        for s in ss.iter().filter(|s| s.id == v.hit.id) {
            hits.push(HitIn::Bullet { from: s.from, damage: s.damage, k: [hulls.roll(), hulls.roll(), hulls.roll()], pen: s.pen, cal: s.cal });
        }
        for h in &hits {
            let mut roll = || hulls.roll();
            let Some(o) = hit_body(&cx, &mut v.hit, &body, h, now, &mut roll) else { continue };
            if let Some(cp) = o.comp {
                lines.push(format!("{id}: {}", if o.boom { "SANTABARBARA!" } else { comp_name(cp) }));
            }
            if (o.dtype != DType::Bullet || o.res == Got::Pen) && o.amt >= 0.5 {
                lines.push(format!("{id} colpito ({:?} {:?} {:.0} mm, {:?}): -{:.0}, {:.0} pv", o.dtype, o.face, o.eff, o.res, o.amt, v.hit.hp.max(0.0)));
            }
            if let Some(f) = o.from {
                v.alert = Some(f);
            }
        }
        let at = Vec3::new(v.d.pos.x, v.y + 1.2, v.d.pos.y);
        if playing && v.hit.tick(&r, now, dt)
            && let Some(f) = fx.as_deref_mut()
        {
            f.fire_tick(&cfg.fx, at, burning);
        }
        if v.hit.settle(now) {
            v.d.path.clear();
            v.d.moving = false;
            v.d.vs = 0.0;
            b.kills += 1;
            // a wave's vehicle: counted, and paying nothing (design/ia-generale.md §4.3)
            if b.hunter_vehicle(v.band) {
                b.veh_free += 1;
            }
            if id.as_str() == "technical" {
                b.techs += 1;
            }
            lines.push(format!("{id} distrutto"));
            dead.write(Destroyed { id: v.hit.id, at: at - Vec3::Y * 1.2, kind: id.clone() });
            if let Some(f) = fx.as_deref_mut() {
                f.blast(&cfg.fx, at, 2.2);
            }
            if let Some(say) = c.text(&format!("unit.{id}.{}", if side { "ally_death_say" } else { "death_say" })) {
                b.say("Radio", say);
            }
        } else if v.hit.wreck(now, wreck_s)
            && let Some(f) = fx.as_deref_mut()
        {
            f.fire_tick(&cfg.fx, at, burning);
        }
    }
    for l in lines {
        println!("rustline orda: {l}");
    }
    let marks: Vec<Mark> = fleet
        .vehs
        .iter()
        // an ally is no mark for our gun and men (src/horde/rats.rs)
        .filter(|v| v.hit.alive() && !fleet.ally(v))
        .map(|v| Mark { id: v.hit.id, pos: v.d.pos, y: v.y, rad: v.d.rad, top: v.hit.top, aim: plates.get(v.kind).map_or(1.0, |p| p.height * 0.6), moving: v.d.moving && v.d.vs.abs() > 0.5, mm: plates.get(v.kind).map_or([0.0; 3], |p| [p.hull[0][0], p.hull[1][0], p.hull[2][0]]), yaw: v.d.heading })
        .collect();
    hulls.set_marks(|id| id < PROP_BASE, marks);
}

/// Each frame: a live vehicle drives over the obstacles a hull crushes (a hay bale, a sign) and they are gone, as
/// under our tank (`obstacles::crush_obstacles`); the ones that block it stop it (`obstacles::Over` in its drive).
pub fn crush_props(
    fleet: Res<Fleet>,
    time: Res<Time>,
    battle: Option<Res<Battle>>,
    mut dead: MessageWriter<Destroyed>,
    mut q: Query<(&mut Hittable, &crate::systems::obstacles::Obstacle)>,
) {
    if fleet.vehs.is_empty() || q.is_empty() {
        return;
    }
    let now = battle.map_or(time.elapsed_secs(), |b| b.t);
    for v in fleet.vehs.iter().filter(|v| v.hit.alive()) {
        let fwd = Vec2::new(v.d.heading.sin(), v.d.heading.cos());
        // its body: the middle and points along it, out to 0.9 of its radius
        let pts: Vec<Vec2> = (-2..=2).flat_map(|k| [-0.5f32, 0.0, 0.5].map(move |s| (k, s))).map(|(k, s)| v.d.pos + fwd * (k as f32 * 0.45 * v.d.rad) + fwd.perp() * (s * v.d.rad)).collect();
        for (mut h, o) in &mut q {
            if h.alive() && o.def.crush && o.at.xz().distance(v.d.pos) < v.d.rad + o.size.length() * 0.5 && pts.iter().any(|p| o.covers(*p)) {
                crate::systems::obstacles::end_now(&mut h, o.at, now, &mut dead);
            }
        }
    }
}
