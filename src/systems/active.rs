//! The tank's active systems on keys 1-6 (js/loadout.js `activateSystem`, `sysAiming`, `tankSystems`;
//! js/content/base/arsenal.js), in the order they sit in their slots (passive ones take no key):
//! - smoke (Lanciafumogeni): armed with its key, then a left click throws a grenade there (the right button calls it
//!   off), within `smoke_launch_range`: a cloud `smoke_radius` wide for `smoke_time` s that nobody sees through
//!   ([`crate::systems::combat::sees`]); a system without `aim.click` lays its points with Shift held instead;
//! - turbo (Iniettore NOS): speed `turbo_speed_k` and acceleration `turbo_accel_k` for `turbo_s` s;
//! - medbay (Unità medica): its key switches it on and off; while on, each of our men within `medbay_radius_m` of the
//!   hull gets `mod_medbay` hp a second, drawn from a charge of `medbay_charge` hp; spent, it switches off and waits
//!   its `cooldown_s`, then comes back full;
//! - blade (Lama apripista): for `blade_s` s the hull breaks through what stands before it ([`crate::systems::blade`]);
//! - repair (Saldatrice automatica): 35 % of the hull back over 4 s;
//! - ping (Impulso radar): every raider within 140 m shows through the fog for 6 s;
//! - salvo (Lanciarazzi a salve): armed like the smoke, up to 4 points; its 4 rockets (`mod_rocket_damage`) fly a
//!   quarter second apart, shared among the points, each within `sys_rocket_scatter` of it, up to `sys_rocket_range`;
//! - pulse_shield (Scudo a impulsi, the Rats', design/ratti-nuove-unita.md §3): a dome `shield_r_m` round the tank for
//!   `shield_s` s that stops what is fired from outside ([`crate::systems::shield`], [`Battle::dome`]);
//! - auto_turret (Torretta automatica, the Rats'): armed like the smoke, a click on free ground within `turret_reach_m`
//!   sets it down for `turret_s` s, firing on every foe it sees ([`crate::systems::auto_turret`]).
//! - scout_drone (Drone esploratore, the Rats'): launched over the tank for `drone_s` s, steered with the movement
//!   orders; its key while it flies picks it ([`crate::systems::drone`]).
//!
//! A system waits its `cooldown_s` after use; pressed while it waits the crew says how long. Armed again, it is
//! called off; let go with no point laid, it is called off and does not wait.

use bevy::prelude::*;

use super::{
    GameConfig, PlaySet,
    combat::Battle,
    fog::Fog,
    fx::{Fx, Kind, Puff},
    heavy::{HeavyRound, lob},
    infantry::Infantry,
    loadout::{Catalog, Loadout},
    tank::{Tank, TankCfg},
};
use crate::{content::data::Content, world::VoxelMap};

/// The numbers the systems read (`rules.upgrades`, `rules.horde.rpg_speed`); the fixed ones are the prototype's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActiveRules {
    /// The smoke launcher's cloud: radius, seconds, how far it throws.
    pub smoke_r: f32,
    /// See `smoke_r`.
    pub smoke_s: f32,
    /// See `smoke_r`.
    pub smoke_range: f32,
    /// The rocket salvo: reach, scatter, damage; a rocket's speed (`rpg_speed` x 1.2).
    pub rocket_range: f32,
    /// See `rocket_range`.
    pub rocket_scatter: f32,
    /// See `rocket_range`.
    pub rocket_dmg: f32,
    /// See `rocket_range`.
    pub rocket_speed: f32,
    /// The NOS injector: speed and acceleration factors, seconds.
    pub turbo_speed: f32,
    /// See `turbo_speed`.
    pub turbo_accel: f32,
    /// See `turbo_speed`.
    pub turbo_s: f32,
    /// The Unità medica: hp a second to each man, how near the hull, the hp of a full charge.
    pub medbay_hp_s: f32,
    /// See `medbay_hp_s`.
    pub medbay_r: f32,
    /// See `medbay_hp_s`.
    pub medbay_charge: f32,
    /// The dozer blade: seconds it works.
    pub blade_s: f32,
    /// The Rats' pulse shield (design/ratti-nuove-unita.md §3): seconds it stands, its radius round the tank, metres.
    pub shield_s: f32,
    /// See `shield_s`.
    pub shield_r: f32,
    /// The Rats' automatic turret (§3): how near the tank its click sets it down, metres.
    pub turret_reach: f32,
    /// The mech's Jump Jets (§1.1): how far its landing point may be, metres (`system.jump_jets.range_m`, 50 when
    /// unset); its jump is `crate::systems::mech`'s.
    pub jump_range: f32,
}

impl ActiveRules {
    /// Read from the data.
    pub fn from_content(c: &Content) -> Self {
        let n = |a: &str, k: &str| c.rule(a, k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32;
        Self {
            smoke_r: n("upgrades", "smoke_radius"),
            smoke_s: n("upgrades", "smoke_time"),
            smoke_range: n("upgrades", "smoke_launch_range"),
            rocket_range: n("upgrades", "sys_rocket_range"),
            rocket_scatter: n("upgrades", "sys_rocket_scatter"),
            rocket_dmg: n("upgrades", "mod_rocket_damage"),
            rocket_speed: n("horde", "rpg_speed") * 1.2,
            turbo_speed: n("upgrades", "turbo_speed_k"),
            turbo_accel: n("upgrades", "turbo_accel_k"),
            turbo_s: n("upgrades", "turbo_s"),
            medbay_hp_s: n("upgrades", "mod_medbay"),
            medbay_r: n("upgrades", "medbay_radius_m"),
            medbay_charge: n("upgrades", "medbay_charge"),
            blade_s: n("upgrades", "blade_s"),
            shield_s: n("upgrades", "shield_s"),
            shield_r: n("upgrades", "shield_r_m"),
            turret_reach: n("upgrades", "turret_reach_m"),
            jump_range: c.entry("system", "jump_jets").and_then(|e| e.num("range_m")).map_or(50.0, |v| v as f32),
        }
    }

    /// How far the system `id` reaches with its points.
    pub fn reach(&self, id: &str) -> f32 {
        match id {
            "smoke" => self.smoke_range,
            "auto_turret" => self.turret_reach,
            "jump_jets" => self.jump_range,
            _ => self.rocket_range,
        }
    }
}

/// Repair: the hull's share and the seconds it takes.
pub const REPAIR: (f32, f32) = (0.35, 4.0);
/// Ping: reach and seconds.
pub const PING: (f32, f32) = (140.0, 6.0);
/// The salvo: rockets, seconds between two, its blast.
pub const SALVO: (u32, f32, f32) = (4, 0.25, 1.5);

/// A smoke cloud: where, how wide, until when (fight seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloud {
    /// See the type.
    pub at: Vec2,
    /// See the type.
    pub r: f32,
    /// See the type.
    pub until: f32,
}

/// The salvo's rockets still to go: the points, how many left, the next one's time, which point.
pub type SalvoQueue = (Vec<Vec3>, u32, f32, usize);

/// The systems' state: the fight clock, when each is ready, the armed one and its points, what is running.
#[derive(Resource, Clone, Debug, Default)]
pub struct Actives {
    /// Fight seconds.
    pub t: f32,
    /// When each system is ready again, by id.
    pub ready: Vec<(String, f32)>,
    /// The system armed for aiming and its most points.
    pub armed: Option<(String, usize)>,
    /// The points laid for it.
    pub pts: Vec<Vec3>,
    /// Keys pressed (the system's id), for the next step.
    pub press: Vec<String>,
    /// Aimed systems let go (id, points), for the next step.
    pub fire: Vec<(String, Vec<Vec3>)>,
    /// Until when the turbo, the repair, the ping last.
    pub turbo_until: f32,
    /// See `turbo_until`.
    pub repair_until: f32,
    /// See `turbo_until`.
    pub ping_until: f32,
    /// Until when the dozer blade breaks through.
    pub blade_until: f32,
    /// Until when the pulse shield stands over the tank.
    pub shield_until: f32,
    /// Where the ping was sent from.
    pub ping_at: Vec2,
    /// The salvo's rockets still to go.
    pub salvo: Option<SalvoQueue>,
    /// The smoke clouds.
    pub clouds: Vec<Cloud>,
    /// Whether the Unità medica is on, and the hp of its charge given since it was last full.
    pub medbay_on: bool,
    /// See `medbay_on`.
    pub medbay_used: f32,
    /// The rules, read when the data are.
    pub rules: ActiveRules,
    /// See `rules`.
    pub ready_rules: bool,
    dice: u32,
}

/// A smoke grenade in flight; where it lands the cloud rises.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct SmokeNade {
    /// Position, velocity, gravity.
    pub pos: Vec3,
    /// See `pos`.
    pub vel: Vec3,
    /// See `pos`.
    pub g: f32,
    /// Seconds left before it bursts wherever it is.
    pub life: f32,
}

impl SmokeNade {
    /// A canister thrown from over the turret of a tank at `from`, its hull at `y`, to `to` (arsenal.js smoke `useAt`).
    pub fn thrown(from: Vec2, y: f32, to: Vec3) -> Self {
        let m = Vec3::new(from.x, y + 2.2, from.y);
        // js `launch` takes a speed: d / (1 + d/30) m/s, so the flight is 1 + d/30 s
        let flight = 1.0 + (to - m).xz().length() / 30.0;
        Self { pos: m, vel: lob(m, to + Vec3::Y * 0.3, flight, 14.0), g: 14.0, life: flight + 1.0 }
    }

    /// One step of `dt` s over ground as high as `height` (x, z); false when it has come down or its time is up.
    pub fn fly(&mut self, dt: f32, height: impl Fn(f32, f32) -> f32) -> bool {
        self.vel.y -= self.g * dt;
        self.pos += self.vel * dt;
        self.life -= dt;
        self.pos.y > height(self.pos.x, self.pos.z) && self.life > 0.0
    }
}

/// The way of a canister thrown, step by step of `dt` s: the last point is where its cloud rises.
pub fn smoke_flight(mut n: SmokeNade, dt: f32, height: impl Fn(f32, f32) -> f32) -> Vec<Vec3> {
    let mut path = vec![n.pos];
    while n.fly(dt, &height) {
        path.push(n.pos);
    }
    path.push(n.pos);
    path
}

impl Actives {
    /// Seconds until `id` is ready again (`sysWait`; 0: ready).
    pub fn wait(&self, id: &str) -> f32 {
        self.ready.iter().find(|r| r.0 == id).map_or(0.0, |r| (r.1 - self.t).max(0.0))
    }

    /// `id` used now: it waits `cd` s.
    pub fn used(&mut self, id: &str, cd: f32) {
        let at = self.t + cd;
        match self.ready.iter_mut().find(|r| r.0 == id) {
            Some(r) => r.1 = at,
            None => self.ready.push((id.to_owned(), at)),
        }
    }

    /// The share of the Unità medica's charge left (1: full).
    pub fn medbay_left(&self) -> f32 {
        if self.rules.medbay_charge <= 0.0 { 0.0 } else { (1.0 - self.medbay_used / self.rules.medbay_charge).clamp(0.0, 1.0) }
    }

    /// One step of `dt` s of the Unità medica on the men at `men` (position, hp, most hp) round the hull at `at`: those
    /// hurt within reach heal while the charge lasts; spent, it switches off and waits `cd` s, then is full again.
    /// True when this step spent it.
    pub fn medbay_step(&mut self, at: Vec2, men: &mut [(Vec2, &mut f32, f32)], dt: f32, cd: f32) -> bool {
        if !self.medbay_on {
            return false;
        }
        let r = &self.rules;
        let reach = r.medbay_r * r.medbay_r;
        for (p, hp, max) in men.iter_mut() {
            let left = r.medbay_charge - self.medbay_used;
            if left <= 0.0 {
                break;
            }
            if **hp > 0.0 && **hp < *max && p.distance_squared(at) < reach {
                let give = (r.medbay_hp_s * dt).min(*max - **hp).min(left);
                **hp += give;
                self.medbay_used += give;
            }
        }
        if self.medbay_used >= r.medbay_charge - 1e-3 {
            self.medbay_on = false;
            self.medbay_used = 0.0;
            self.used("medbay", cd);
            return true;
        }
        false
    }

    /// Whether the turbo runs.
    pub fn turbo(&self) -> bool {
        self.t < self.turbo_until
    }

    /// The tank's numbers with the turbo in (`tankStats`).
    pub fn boost(&self, tc: &TankCfg) -> TankCfg {
        let mut out = tc.clone();
        out.speed_m_s *= self.rules.turbo_speed;
        out.accel_m_s2 *= self.rules.turbo_accel;
        out
    }

    /// Whether a live smoke cloud covers `p`.
    pub fn smoke_at(&self, p: Vec2) -> bool {
        self.clouds.iter().any(|c| self.t < c.until && c.at.distance_squared(p) < c.r * c.r)
    }
}

/// The point `p` brought within `r` metres of `from` (`sysPoint`).
pub fn within(from: Vec2, p: Vec2, r: f32) -> Vec2 {
    let d = p - from;
    if d.length() > r { from + d.normalize_or_zero() * r } else { p }
}

/// The resources [`active_step`] changes besides [`Actives`].
type Touched<'w> = (Option<ResMut<'w, Battle>>, Option<ResMut<'w, Infantry>>, Option<ResMut<'w, Fog>>, Option<ResMut<'w, Fx>>);

/// Each fixed step before the tank drives: keys pressed, aimed systems let go, the turbo, the repair, the ping, the
/// salvo's rockets, the clouds into the grid of sight.
#[allow(clippy::too_many_arguments)]
/// The active systems each fixed step (see the module); public so a hull's own system can be ordered after it (the
/// mech's Jump Jets, `crate::systems::mech`).
pub fn active_step(
    mut commands: Commands,
    time: Res<Time>,
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    (cat, lo): (Option<Res<Catalog>>, Option<Res<Loadout>>),
    mut a: ResMut<Actives>,
    (battle, inf, fog, mut fx): Touched,
    map: Option<Res<VoxelMap>>,
    fresh: Query<(), Added<Tank>>,
    tank: Query<&Tank>,
    mut sfx: Option<ResMut<Messages<crate::presentation::sound::Sfx>>>,
    (mut turrets, mut drones): (Option<ResMut<super::auto_turret::Turrets>>, Option<ResMut<super::drone::Drones>>),
) {
    use crate::presentation::sound::{Sfx, SfxKind};
    // the systems' sounds (arsenal.js: the turbo's roar `cannon`, the ping's `radio`, a rocket's or a grenade's `rpg`)
    let mut hear = |s: Sfx| {
        if let Some(o) = sfx.as_deref_mut() {
            o.write(s);
        }
    };
    if !a.ready_rules
        && let Some(c) = content.as_deref()
    {
        (a.rules, a.ready_rules) = (ActiveRules::from_content(c), true);
    }
    if !fresh.is_empty() {
        // a new sector: every system ready, nothing running
        let (rules, ready_rules, dice) = (std::mem::take(&mut a.rules), a.ready_rules, a.dice);
        *a = Actives { rules, ready_rules, dice, ..Default::default() };
    }
    let dt = time.delta_secs();
    a.t += dt;
    let (Some(cat), Some(lo), Ok(tk), Some(mut b)) = (cat, lo, tank.single(), battle) else {
        a.press.clear();
        a.fire.clear();
        return;
    };
    let alive = b.tank_hp > 0.0;
    for id in std::mem::take(&mut a.press) {
        let Some(sd) = cat.system(&id).filter(|s| s.active && alive && lo.systems.contains(&id)) else { continue };
        // the drone's key while it flies picks it (its orders: presentation::drone_view)
        if id == "scout_drone"
            && let Some(d) = drones.as_deref_mut().and_then(|d| d.drone.as_mut())
        {
            d.picked = true;
            continue;
        }
        let w = a.wait(&id);
        if w > 0.0 {
            b.say("Equipaggio", &format!("{}: pronto tra {} s.", sd.name, w.ceil()));
            continue;
        }
        if id == "medbay" {
            a.medbay_on = !a.medbay_on;
            let left = (a.medbay_left() * 100.0).round();
            b.say("Equipaggio", &if a.medbay_on { format!("{}: accesa, carica {left}%.", sd.name) } else { format!("{}: spenta, carica {left}%.", sd.name) });
            continue;
        }
        if sd.aim_n > 0 {
            if a.armed.as_ref().is_some_and(|x| x.0 == id) {
                a.armed = None;
                // its key again with points given (the module's salvo): it goes with those
                if !a.pts.is_empty() {
                    let pts = std::mem::take(&mut a.pts);
                    a.fire.push((id, pts));
                    continue;
                }
                b.say("Equipaggio", &format!("{}: annullato.", sd.name));
                continue;
            }
            (a.armed, a.pts) = (Some((id.clone(), sd.aim_n)), Vec::new());
            let reach = a.rules.reach(&id);
            let how = if sd.aim_n > 1 {
                format!("fino a {} punti entro {reach:.0} m, poi il suo tasto", sd.aim_n)
            } else {
                format!("clicca entro {reach:.0} m")
            };
            b.say("Equipaggio", &format!("{}: {how}.", sd.name));
            continue;
        }
        a.used(&id, sd.cd);
        match id.as_str() {
            "turbo" => {
                a.turbo_until = a.t + a.rules.turbo_s;
                hear(Sfx::at(SfxKind::Cannon, tk.pos));
            }
            "repair" => a.repair_until = a.t + REPAIR.1,
            "blade" => a.blade_until = a.t + a.rules.blade_s,
            "pulse_shield" => {
                a.shield_until = a.t + a.rules.shield_s;
                hear(Sfx::ui(SfxKind::Radio));
            }
            "scout_drone" => {
                if let Some(d) = drones.as_deref_mut()
                    && let Some(dr) = d.rules.clone()
                {
                    d.launch(tk.pos, tk.y + 2.0, b.t, &dr);
                    hear(Sfx::ui(SfxKind::Radio));
                }
            }
            "ping" => {
                (a.ping_until, a.ping_at) = (a.t + PING.1, tk.pos);
                hear(Sfx::ui(SfxKind::Radio));
            }
            _ => {}
        }
        b.say("Equipaggio", &format!("{}!", sd.name));
    }
    let r = a.rules.clone();
    for (id, pts) in std::mem::take(&mut a.fire) {
        let Some(sd) = cat.system(&id).filter(|s| s.active && alive) else { continue };
        if pts.is_empty() {
            b.say("Equipaggio", &format!("{}: nessun punto scelto, annullato.", sd.name));
            continue;
        }
        // the automatic turret: on free ground near the click, or refused without waiting
        let mut spot = None;
        if id == "auto_turret" {
            let (Some(tr), Some(i)) = (turrets.as_deref(), inf.as_deref()) else { continue };
            let free = tr.rules.as_ref().map_or(0.0, |r| r.free_m);
            spot = super::auto_turret::free_spot(&i.nav, &cfg.pathing, within(tk.pos, pts[0].xz(), r.turret_reach), free);
            if spot.is_none() {
                b.say("Equipaggio", &format!("{}: lì non c'è terreno libero, scegli un altro punto.", sd.name));
                continue;
            }
        }
        a.used(&id, sd.cd);
        b.say("Equipaggio", &format!("{}!", sd.name));
        match id.as_str() {
            "smoke" => {
                // the grenade from over the turret (arsenal.js smoke `useAt`)
                commands.spawn(SmokeNade::thrown(tk.pos, tk.y, pts[0]));
                hear(Sfx::at(SfxKind::Rpg, tk.pos));
            }
            "salvo" => a.salvo = Some((pts, SALVO.0, a.t, 0)),
            "auto_turret" => {
                if let (Some(p), Some(tr)) = (spot, turrets.as_deref_mut())
                    && let Some(tr_rules) = tr.rules.clone()
                {
                    let y = map.as_deref().map_or(tk.y, |m| super::infantry::ground_y(m, p));
                    tr.deploy(p, y, b.t, &tr_rules);
                    println!("rustline sistemi: torretta automatica a {:.0} {:.0}", p.x, p.y);
                }
            }
            _ => {}
        }
    }
    // the salvo's rockets, a quarter second apart, the points in turn (`tankSystems`, `fireRocket`)
    if let Some((pts, left, next, i)) = a.salvo.clone()
        && a.t >= next
    {
        let mut dice = a.dice.max(0x5a1f0);
        let mut roll = || super::hittable::next(&mut dice);
        let p = pts[i % pts.len()];
        let (an, rr) = (roll() * std::f32::consts::TAU, roll().sqrt() * r.rocket_scatter);
        let (tx, tz) = (p.x + an.cos() * rr, p.z + an.sin() * rr);
        let ty = map.as_deref().map_or(p.y, |m| m.height_at(tx, tz)) + 0.8;
        let to = Vec3::new(tx, ty, tz);
        let side = Vec2::new(tk.turret_yaw.cos(), -tk.turret_yaw.sin()) * 0.9;
        let ahead = Vec2::new(tk.turret_yaw.sin(), tk.turret_yaw.cos()) * 1.4;
        let mz = Vec3::new(tk.pos.x + ahead.x + side.x, tk.y + 2.3, tk.pos.y + ahead.y + side.y);
        let flight = (to - mz).length() / r.rocket_speed.max(1.0);
        commands.spawn(HeavyRound { cloud: None, wire: false, lay: None, pos: mz, vel: lob(mz, to, flight, 3.0), g: 3.0, dmg: r.rocket_dmg, blast: SALVO.2, bld_k: 1.0, from: mz, to, life: flight + 2.0, ground_k: 1.0, column: false, home: None, turn: 0.0, shot: None });
        if let Some(f) = fx.as_deref_mut() {
            f.muzzle(&cfg.fx, mz, 0.6);
        }
        b.hear(super::ai::NoiseKind::Gun, tk.pos);
        hear(Sfx::at(SfxKind::Rpg, tk.pos));
        a.dice = dice;
        a.salvo = (left > 1).then(|| (pts, left - 1, a.t + SALVO.1, i + 1));
    }
    // the pulse shield over the tank while it stands, moving with it; gone with the tank
    let dome = (a.t < a.shield_until && alive).then(|| super::shield::Dome { at: Vec3::new(tk.pos.x, tk.y, tk.pos.y), r: a.rules.shield_r });
    if b.dome.is_some() && dome.is_none() {
        let name = cat.system("pulse_shield").map_or("Scudo", |s| s.name.as_str());
        b.say("Equipaggio", &format!("{name}: spento."));
    }
    b.dome = dome;
    if a.t < a.repair_until && alive {
        b.tank_hp = (b.tank_hp + b.tank_max * REPAIR.0 / REPAIR.1 * dt).min(b.tank_max);
    }
    // the clouds into the grid of sight; the ping into the fog
    let now = a.t;
    a.clouds.retain(|c| now < c.until);
    if let Some(mut i) = inf {
        // the Unità medica on our men near the hull
        if a.medbay_on {
            let alive_on = alive && lo.mod_on("medbay");
            if !alive_on {
                a.medbay_on = false;
            } else if let Some(sd) = cat.system("medbay") {
                let mut men: Vec<(Vec2, &mut f32, f32)> = i.squads.iter_mut().filter(|q| q.side == super::infantry::Side::Player).flat_map(|q| q.soldiers.iter_mut()).map(|m| (m.pos, &mut m.hp, m.max_hp)).collect();
                if a.medbay_step(tk.pos, &mut men, dt, sd.cd) {
                    b.say("Equipaggio", &format!("{}: carica esaurita, pronta tra {:.0} s.", sd.name, sd.cd));
                }
            }
        }
        let want: Vec<(Vec2, f32)> = a.clouds.iter().map(|c| (c.at, c.r)).collect();
        if i.nav.smokes != want {
            i.nav.smokes = want;
        }
    }
    if let Some(mut f) = fog {
        let smokes: Vec<(Vec2, f32)> = a.clouds.iter().map(|c| (c.at, c.r)).collect();
        if f.smokes != smokes {
            f.smokes = smokes;
        }
        let want = if now < a.ping_until { vec![(a.ping_at, PING.0)] } else { Vec::new() };
        if f.pinged != want {
            f.pinged = want;
        }
    }
}

/// Each fixed step: the smoke grenades fly; one that meets the ground, or runs out of time, rises as a cloud
/// (`smokeAt`: puffs at several heights, born in waves so the cloud stays thick to its end).
fn fly_nades(mut commands: Commands, time: Res<Time>, cfg: Res<GameConfig>, map: Option<Res<VoxelMap>>, mut a: ResMut<Actives>, mut fx: Option<ResMut<Fx>>, mut q: Query<(Entity, &mut SmokeNade)>) {
    let dt = time.delta_secs();
    for (e, mut n) in &mut q {
        let height = |x: f32, z: f32| map.as_deref().map_or(f32::MIN, |m| m.height_at(x, z));
        let ground = height(n.pos.x + n.vel.x * dt, n.pos.z + n.vel.z * dt);
        if n.fly(dt, height) {
            // the canister's pale trail (js projTrail `smoke`)
            if let Some(f) = fx.as_deref_mut() {
                f.trail(&cfg.fx, n.pos, super::fx::Trail::Canister, false, false);
            }
            continue;
        }
        commands.entity(e).despawn();
        let (r, life) = (a.rules.smoke_r, a.rules.smoke_s);
        let at = n.pos.xz();
        let until = a.t + life;
        a.clouds.push(Cloud { at, r, until });
        println!("rustline sistemi: cortina di fumo a {:.0} {:.0}, raggio {r:.0} m, {life:.0} s", at.x, at.y);
        if let Some(f) = fx.as_deref_mut() {
            let mut dice = a.dice.max(0x5e0c);
            let mut roll = || super::hittable::next(&mut dice);
            let k = (22.0 * (r / 4.5).powf(1.4)).round() as usize;
            let g = ground.max(0.0);
            for _ in 0..k {
                let (an, q2, hh) = (roll() * std::f32::consts::TAU, roll().sqrt() * r * 0.9, roll() * r * 0.35);
                let p = Vec3::new(at.x + an.cos() * q2, g + 0.6 + hh, at.y + an.sin() * q2);
                f.puffs.push(Puff { kind: Kind::Smoke, at: p, t: -roll() * life * 0.4, life: life * 0.6, s: 1.9 + r * 0.17, rise: 0.4 + r * 0.08, col: 0xcfc8bd, heat: 0.0, v: Vec2::ZERO });
            }
            a.dice = dice;
        }
    }
}

/// The passive systems' numbers (`rules.upgrades.mod_*`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PassiveRules {
    /// The radar: the map explored this far, blips this far, seconds between sweeps.
    pub radar_map: f32,
    /// See `radar_map`.
    pub radar_blip: f32,
    /// See `radar_map`.
    pub radar_every: f32,
    /// The self-repair kit: hp a second once `autorep_wait` s have passed since the last hit.
    pub autorep: f32,
    /// See `autorep`.
    pub autorep_wait: f32,
    /// The share of a rocket's damage the cage stops.
    pub cage: f32,
}

impl PassiveRules {
    /// Read from `rules.upgrades`.
    pub fn from_content(c: &Content) -> Self {
        let n = |k: &str| c.rule("upgrades", k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32;
        Self { radar_map: n("mod_radar_map"), radar_blip: n("mod_radar_blip"), radar_every: n("mod_radar_every"), autorep: n("mod_autorep"), autorep_wait: n("mod_autorep_wait"), cage: n("mod_cage") }
    }
}

/// The passive systems' state: the radar's blips and when they were taken, the hull's last hit.
#[derive(Resource, Clone, Debug, Default)]
pub struct Passives {
    /// The rules, read when the data are.
    pub rules: Option<PassiveRules>,
    /// Where the unseen raiders stood at the last sweep (`state.blips`), and when (fight seconds).
    pub blips: Vec<Vec2>,
    /// See `blips`.
    pub swept_at: f32,
    /// The radar's reach while it is mounted (0: none), and how old its sweep is (0-1 of its period), for the drawing.
    pub radar: f32,
    /// See `radar`.
    pub age: f32,
    /// Seconds to the next sweep.
    pub next: f32,
    /// The hull's integrity last step and when it last dropped (fight seconds).
    pub last_hp: f32,
    /// See `last_hp`.
    pub hurt_t: f32,
}

/// The resources [`passive_step`] changes.
type PassiveTouched<'w> = (Option<ResMut<'w, Battle>>, Option<ResMut<'w, Infantry>>, Option<ResMut<'w, Fog>>, Option<ResMut<'w, super::own_damage::OwnDamage>>);

/// Each fixed step (loadout.js `tankSystems`, `radarUpdate`, `exploreUpdate`): the radar's sweep and the map it
/// explores, the self-repair kit, the cage put on our tank's damage.
#[allow(clippy::too_many_arguments)]
fn passive_step(
    time: Res<Time>,
    content: Option<Res<Content>>,
    lo: Option<Res<Loadout>>,
    a: Res<Actives>,
    mut p: ResMut<Passives>,
    (battle, inf, fog, own): PassiveTouched,
    tank: Query<&Tank>,
) {
    if p.rules.is_none()
        && let Some(c) = content.as_deref()
    {
        p.rules = Some(PassiveRules::from_content(c));
    }
    let (Some(r), Some(lo), Ok(tk)) = (p.rules.clone(), lo, tank.single()) else { return };
    let dt = time.delta_secs();
    let now = a.t;
    let on = |id: &str| lo.mod_on(id);
    if let Some(mut o) = own {
        let cage = if on("cage") { r.cage } else { 0.0 };
        if o.cage != cage {
            o.cage = cage;
        }
    }
    // the radar: the map it explores round the tank, the unseen raiders it marks every few seconds
    p.radar = if on("radar") { r.radar_blip } else { 0.0 };
    if let Some(mut f) = fog {
        let want = on("radar").then_some((tk.pos, r.radar_map));
        if f.sensor != want {
            f.sensor = want;
        }
        if on("radar") {
            p.next -= dt;
            if p.next <= 0.0 {
                p.next = r.radar_every;
                p.swept_at = now;
                let reach = r.radar_blip * r.radar_blip;
                p.blips = inf
                    .as_deref()
                    .map(|i| i.squads.iter().filter(|q| q.side == super::infantry::Side::Raider).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive() && m.pos.distance_squared(tk.pos) <= reach && !f.seen_at(m.pos)).map(|m| m.pos).collect())
                    .unwrap_or_default();
            }
        } else {
            p.blips.clear();
        }
        p.age = ((now - p.swept_at) / r.radar_every.max(0.5)).clamp(0.0, 1.0);
    }
    let Some(mut b) = battle else { return };
    if b.tank_hp < p.last_hp - 1e-3 {
        p.hurt_t = now;
    }
    // the self-repair kit, once out of fire
    if on("autorep") && b.tank_hp > 0.0 && b.tank_hp < b.tank_max && now - p.hurt_t > r.autorep_wait {
        b.tank_hp = (b.tank_hp + r.autorep * dt).min(b.tank_max);
    }
    p.last_hp = b.tank_hp;
}

/// The active systems: keys, aim, effects (keys and aim read in `presentation::heavy_view::active_input`); the
/// passive ones' effects.
pub struct ActivePlugin;

impl Plugin for ActivePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Actives>().init_resource::<Passives>().add_systems(FixedUpdate, (active_step, fly_nades, passive_step).chain().before(PlaySet::Tank).run_if(crate::core::battle_runs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_waits_its_cooldown_after_use() {
        let mut a = Actives::default();
        assert_eq!(a.wait("turbo"), 0.0);
        a.used("turbo", 25.0);
        a.t += 10.0;
        assert!((a.wait("turbo") - 15.0).abs() < 1e-4);
        a.t += 20.0;
        assert_eq!(a.wait("turbo"), 0.0);
    }

    #[test]
    fn a_canisters_way_ends_where_it_comes_down() {
        let flat = smoke_flight(SmokeNade::thrown(Vec2::ZERO, 0.0, Vec3::new(20.0, 0.0, 0.0)), 1.0 / 60.0, |_, _| 0.0);
        let end = *flat.last().unwrap();
        assert!((end.x - 20.0).abs() < 0.6 && end.y < 0.1, "on open ground, at the point: {end}");
        // a wall 8 m high at 12 m, over its arc: the cloud rises there, not at the point
        let wall = smoke_flight(SmokeNade::thrown(Vec2::ZERO, 0.0, Vec3::new(20.0, 0.0, 0.0)), 1.0 / 60.0, |x, _| if x > 12.0 { 8.0 } else { 0.0 });
        assert!((wall.last().unwrap().x - 12.0).abs() < 0.6, "against the wall: {:?}", wall.last());
    }

    #[test]
    fn a_point_past_the_reach_is_brought_back_to_it() {
        let p = within(Vec2::ZERO, Vec2::new(100.0, 0.0), 40.0);
        assert!((p - Vec2::new(40.0, 0.0)).length() < 1e-4);
        assert_eq!(within(Vec2::ZERO, Vec2::new(10.0, 0.0), 40.0), Vec2::new(10.0, 0.0));
    }

    #[test]
    fn the_turbo_speeds_the_tank_up() {
        let tc = crate::config::GameConfig::load("config/game.toml".as_ref()).unwrap().tank;
        let c = crate::content::data::load("data".as_ref()).unwrap().0;
        let a = Actives { turbo_until: 5.0, rules: ActiveRules::from_content(&c), ..Default::default() };
        assert!(a.turbo());
        let s = a.boost(&tc);
        // the director, 2026-12-18: x1.5 for 10 s
        assert!((s.speed_m_s - tc.speed_m_s * 1.5).abs() < 1e-4 && (s.accel_m_s2 - tc.accel_m_s2 * 2.0).abs() < 1e-4);
        assert_eq!(a.rules.turbo_s, 10.0);
    }

    #[test]
    fn the_passive_systems_read_their_numbers_from_the_data() {
        let c = crate::content::data::load("data".as_ref()).unwrap().0;
        let r = PassiveRules::from_content(&c);
        assert!(r.radar_map > r.radar_blip && r.radar_every > 0.0 && r.autorep > 0.0 && r.cage > 0.0 && r.cage < 1.0, "{r:?}");
    }

    #[test]
    fn the_medbay_heals_the_hurt_within_reach_till_its_charge_is_spent_then_waits() {
        let rules = ActiveRules { medbay_hp_s: 5.0, medbay_r: 15.0, medbay_charge: 20.0, ..Default::default() };
        let mut a = Actives { rules, medbay_on: true, ..Default::default() };
        let (mut near, mut far, mut whole) = (50.0_f32, 50.0_f32, 100.0_f32);
        {
            let mut men = [(Vec2::new(10.0, 0.0), &mut near, 100.0), (Vec2::new(20.0, 0.0), &mut far, 100.0), (Vec2::new(1.0, 0.0), &mut whole, 100.0)];
            for _ in 0..3 {
                assert!(!a.medbay_step(Vec2::ZERO, &mut men, 1.0, 120.0));
            }
        }
        assert_eq!((near, far, whole), (65.0, 50.0, 100.0), "5 hp a second within 15 m, none past it, none to the unhurt");
        assert!((a.medbay_left() - 0.25).abs() < 1e-4);
        {
            let mut men = [(Vec2::new(10.0, 0.0), &mut near, 100.0)];
            assert!(a.medbay_step(Vec2::ZERO, &mut men, 1.0, 120.0), "the last 5 hp spend it");
        }
        assert_eq!(near, 70.0);
        assert!(!a.medbay_on && a.medbay_left() == 1.0, "off, full again for after its wait");
        assert!((a.wait("medbay") - 120.0).abs() < 1e-4);
        {
            let mut men = [(Vec2::new(10.0, 0.0), &mut near, 100.0)];
            assert!(!a.medbay_step(Vec2::ZERO, &mut men, 1.0, 120.0), "off: it heals nobody");
        }
        assert_eq!(near, 70.0);
    }

    #[test]
    fn the_systems_read_their_numbers_from_the_data() {
        let c = crate::content::data::load("data".as_ref()).unwrap().0;
        let r = ActiveRules::from_content(&c);
        assert!(r.smoke_r > 0.0 && r.smoke_s > 0.0 && r.smoke_range > 0.0 && r.rocket_range > 0.0 && r.rocket_dmg > 0.0 && r.rocket_speed > 0.0, "{r:?}");
        // the director, 2026-12-18
        assert_eq!((r.smoke_r, r.smoke_s, r.smoke_range), (10.0, 15.0, 20.0));
        assert_eq!((r.medbay_hp_s, r.medbay_r), (5.0, 15.0));
        assert!(r.medbay_charge > 0.0);
    }
}
