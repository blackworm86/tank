//! The Horde's vehicles fire (P15 (c); js/systems/unitstep.js `fire`, js/content/base/enemies.js `molotovFire`,
//! `howitzerFire`, js/systems/tank.js `launch`, js/systems/combat.js `updateProjectiles`/`explode` @35266ce).
//!
//! - Each vehicle with a weapon (`unit.<id>.weapon`, `weapon.<id>` in data/) picks the nearest foe it sees within its
//!   weapon's reach (our tank, our men; the self-propelled gun the point its band knows), turns its turret to it at
//!   its turret speed and fires when within 0.2 rad, every `interval_s` (±15 %), unless its gun is jammed or wrecked.
//! - The turret machine gun (`bullet`): a round with the raiders' odds, landed by the fight (`Battle::foreign`), so it
//!   pins and hurts as theirs do.
//! - The gun (`shell`): a round at 60 m/s, scattered 3.5 % of the range, bursting where it meets the ground, a wall,
//!   our tank or one of our men; the howitzer (`howitzer`) lobs one from far off, scattered `spg_scatter`, a red ring
//!   where it will fall and the radio's warning; the bike's rider throws a bottle (`molotov`) `rider_throw_delay` after
//!   his arm starts, which bursts into flames and sets alight what burns.
//! - A burst digs its crater, hurts our men round it (`Battle::blast_side`), our tank by the face it took, and the
//!   obstacles near (a [`Burst`] of its own damage); the Horde's own vehicles are not hurt by it (no friendly fire).

use bevy::prelude::*;

use super::{Fleet, rule};
use crate::presentation::sound::{Sfx, SfxKind};
use crate::{
    config::GameConfig,
    content::data::Content,
    systems::{
        ai::BandState,
        combat::{Battle, ForeignRound, Target, high_aim, hit_chance, plunge, sees},
        debris::Debris,
        fire::{Fires, burn_tables},
        fx::Fx,
        gunnery::blast_crater,
        hittable::{Burst, Hulls, PROP_BASE},
        infantry::{Infantry, Side},
        mission::{Mission, Outcome},
        tank::Tank,
    },
    world::VoxelMap,
};

/// How a weapon fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WKind {
    /// A machine gun's rounds.
    Bullet,
    /// A gun's round, flat.
    Shell,
    /// A howitzer's round, lobbed from far off.
    Howitzer,
    /// A thrown bottle of fuel.
    Molotov,
    /// A rocket from a man's shoulder, flat and slow; a kamikaze's charge going off (P15, crate::horde::trades).
    Rocket,
    /// A mortar's bomb, lobbed (crate::horde::trades).
    Mortar,
}

/// A vehicle's weapon (`weapon.<id>`).
#[derive(Clone, Debug, PartialEq)]
pub struct Weapon {
    /// How it fires.
    pub kind: WKind,
    /// Reach and the least range, metres.
    pub range: f32,
    /// See `range`.
    pub min: f32,
    /// Damage of a round, seconds between rounds, its blast, metres.
    pub damage: f32,
    /// See `damage`.
    pub interval: f32,
    /// See `damage`.
    pub blast: f32,
    /// A machine gun's accuracy.
    pub acc: f32,
}

impl Weapon {
    /// `weapon.<id>`; `None` for none (`horde_none`) or a kind it does not know.
    pub fn of(c: &Content, id: &str) -> Option<Self> {
        let e = c.entry("weapon", id)?;
        let kind = match e.text("kind")? {
            "bullet" => WKind::Bullet,
            // the tank destroyer's armour-piercing round flies as a shell does (data/base/weapons.toml tdgun)
            "shell" | "ap" => WKind::Shell,
            "howitzer" => WKind::Howitzer,
            "molotov" => WKind::Molotov,
            "rpg" => WKind::Rocket,
            "mortar" => WKind::Mortar,
            _ => return None,
        };
        let n = |k: &str| e.num(k).unwrap_or(0.0) as f32;
        Some(Self { kind, range: n("range_m"), min: n("min_range_m"), damage: n("damage"), interval: n("interval_s").max(0.1), blast: n("blast_m"), acc: n("accuracy") })
    }
}

/// What a vehicle fires at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Foe {
    /// The command tank.
    Tank,
    /// One of our men: squad, man.
    Man(usize, usize),
    /// A point its band knows (the howitzer's).
    Point(Vec2),
    /// One of our transports, by its hull's id (`Battle::carriers`).
    Hull(u32),
}

/// How near the middle of one of our transports a round meets its hull, metres (a jeep's or a half-track's half
/// length, about).
const CARRIER_R: f32 = 1.8;

/// A round of the Horde in the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    /// Its id, for the drawing.
    pub id: u32,
    /// Where, its velocity, its fall (m/s²).
    pub pos: Vec3,
    /// See `pos`.
    pub vel: Vec3,
    /// See `pos`.
    pub g: f32,
    /// What it is, its damage, its blast (m).
    pub kind: WKind,
    /// See `kind`.
    pub damage: f32,
    /// See `kind`.
    pub blast: f32,
    /// Where it left from, and seconds it has left.
    pub origin: Vec3,
    /// See `origin`.
    pub life: f32,
}

/// A bottle still in the rider's hand: thrown at `at` (fight seconds) toward `to`, unless he dies first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throw {
    /// The vehicle's id.
    pub by: u32,
    /// When it leaves the hand.
    pub at: f32,
    /// Where it is thrown.
    pub to: Vec2,
}

/// The Horde's rounds in the air, the bottles in hand, the rings where the howitzer's rounds will fall.
#[derive(Resource, Clone, Debug, Default)]
pub struct Volley {
    /// The rounds.
    pub rounds: Vec<Round>,
    /// The bottles.
    pub throws: Vec<Throw>,
    /// Where a lobbed round will fall, and until when (fight seconds).
    pub rings: Vec<(Vec3, f32, f32)>,
    /// The fight's clock at the last step.
    pub now: f32,
    /// When the radio last warned of the artillery.
    pub art_said: f32,
    /// The fuel depots that went up, by their vehicle's id ([`burst_inert`]).
    pub gone_up: Vec<u32>,
    /// The rounds of hulls on our side (an allied Rats hull's, src/horde/rats.rs), by id: they burst on the raiders
    /// and the Horde's hulls, not on us.
    pub ours: Vec<u32>,
    /// The rounds a man fired since the drawing last looked, by id: who (squad, man) and what at (the drawing takes
    /// them: it turns him to it and lets the round leave his weapon's muzzle, src/presentation/soldier_model.rs).
    pub by_man: Vec<(u32, (usize, usize), Vec3)>,
    /// How such a round is drawn while it leaves his hands, by id ([`Show`]).
    pub show: std::collections::HashMap<u32, Show>,
    next: u32,
}

/// How a round a man fired is drawn while it leaves his hands (the director, 2026-12-19: «i proiettili non partono
/// dalla loro arma»): `held` till his fire frame comes, not drawn and leaving no trail; then drawn `off` away from
/// where it flies (out of his weapon's muzzle), the gap closing in [`SHOW_CLOSE_S`]. Only the drawing: the round flies
/// and strikes where the rules say.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Show {
    /// Not yet out of his weapon.
    pub held: bool,
    /// Where it is drawn minus where it is, metres.
    pub off: Vec3,
}

/// Seconds the gap between a round drawn out of a man's muzzle and its flight takes to close (about 1/e of it each).
pub const SHOW_CLOSE_S: f32 = 0.12;

impl Volley {
    /// A round into the air, with its id.
    pub fn shoot(&mut self, mut r: Round) {
        self.next += 1;
        r.id = self.next;
        self.rounds.push(r);
    }

    /// A round a man fired at `to`: held in his hands till the drawing lets it out of his muzzle ([`Show`]).
    pub fn shoot_by(&mut self, r: Round, by: (usize, usize), to: Vec3) {
        self.shoot(r);
        let id = self.next;
        self.by_man.push((id, by, to));
        self.show.insert(id, Show { held: true, off: Vec3::ZERO });
    }

    /// Where round `r` is drawn: off its flight while it leaves a man's hands, `None` while still in them.
    pub fn drawn_at(&self, r: &Round) -> Option<Vec3> {
        match self.show.get(&r.id) {
            Some(s) if s.held => None,
            Some(s) => Some(r.pos + s.off),
            None => Some(r.pos),
        }
    }
}

/// A round from `from` to `to` at `speed` m/s across, falling `g` (`launch`).
pub fn launch(from: Vec3, to: Vec3, speed: f32, g: f32) -> (Vec3, f32) {
    let d = (to - from).xz();
    let t = d.length().max(0.5) / speed;
    (Vec3::new(d.x / t, (to.y - from.y + 0.5 * g * t * t) / t, d.y / t), t)
}

/// The rules the fire reads.
struct Rules {
    acc: f32,
    spg_scatter: f32,
    /// A cannon's round scatters within this share of the range (`horde.shell_scatter`).
    shell_scatter: f32,
    throw_delay: f32,
    fire_inc_r: f32,
    splash_veh: f32,
}

/// Each frame: every armed vehicle looks for its foe, turns its turret, fires; the bottles leave the hands.
#[allow(clippy::too_many_arguments)]
pub fn aim_fire(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    mut fleet: ResMut<Fleet>,
    mut volley: ResMut<Volley>,
    battle: Option<ResMut<Battle>>,
    inf: Option<Res<Infantry>>,
    mission: Option<Res<Mission>>,
    (tanks, mut sfx): (Query<&Tank>, Option<ResMut<Messages<Sfx>>>),
) {
    let (Some(c), Some(mut b), Some(inf)) = (content, battle, inf) else { return };
    if fleet.vehs.is_empty() || mission.is_some_and(|m| m.outcome != Outcome::Playing) {
        return;
    }
    if fleet.weapons.len() != fleet.defs.len() {
        // a Rats module's gun is the player's system's (src/horde/rats.rs)
        fleet.weapons = fleet.defs.iter().map(|d| Weapon::of(&c, &d.weapon).or_else(|| super::rats::module_weapon(&c, d))).collect();
    }
    // the racks' weapons (the Rats' modular tank, src/horde/rats.rs)
    // and the right arms' (the Rats' mech)
    let racked: Vec<String> = fleet.defs.iter().flat_map(|d| d.rack.iter().chain(d.arm_weapon.iter())).filter(|id| !fleet.rack_weapons.contains_key(*id)).cloned().collect();
    for id in racked {
        let w = Weapon::of(&c, &id);
        fleet.rack_weapons.insert(id, w);
    }
    let rr = Rules { acc: rule(&c, "horde", "raider_acc"), spg_scatter: rule(&c, "horde", "spg_scatter"), shell_scatter: rule(&c, "horde", "shell_scatter"), throw_delay: rule(&c, "horde", "rider_throw_delay"), fire_inc_r: 0.0, splash_veh: 0.0 };
    let dt = time.delta_secs();
    let now = b.t;
    volley.now = now;
    let tank = tanks.single().ok().filter(|_| b.tank_hp > 0.0);
    let cc = &cfg.combat;
    let hull_turn = rule(&c, "ai", "hull_turn_enemy").to_radians();
    let fleet = &mut *fleet;
    let mut dice = fleet.dice;
    let mut roll = || crate::systems::hittable::next(&mut dice);
    // the bottles thrown now
    let mut out = Vec::new();
    // which of the rounds fired now are an allied hull's (src/horde/rats.rs)
    let mut out_ours: Vec<bool> = Vec::new();
    volley.throws.retain(|t| {
        if now < t.at {
            return true;
        }
        if let Some(v) = fleet.vehs.iter().find(|v| v.d.id == t.by && v.hit.alive())
            && let Some(w) = fleet.weapons.get(v.kind).and_then(Option::as_ref)
        {
            // from his left hand, over his shoulder (the bike's frame: 0.24 m left, 1.62 m up, 0.55 m ahead)
            let h = v.d.heading;
            let from = Vec3::new(v.d.pos.x + h.cos() * 0.24 + h.sin() * 0.55, v.y + 1.62, v.d.pos.y - h.sin() * 0.24 + h.cos() * 0.55);
            let to = Vec3::new(t.to.x, inf.nav.cell_at(t.to).map_or(v.y, |q| inf.nav.top[q.x as usize + inf.nav.n[0] * q.y as usize]), t.to.y);
            let dd = (to - from).xz().length();
            let (vel, tt) = launch(from, to, dd / (1.2 + dd / 22.0), 14.0);
            out.push(Round { id: 0, pos: from, vel, g: 14.0, kind: WKind::Molotov, damage: w.damage, blast: w.blast, origin: from, life: tt + 2.0 });
        }
        false
    });
    out_ours.resize(out.len(), false);
    let rats_ally = fleet.rats_ally;
    for v in fleet.vehs.iter_mut().filter(|v| v.hit.alive()) {
        let def = &fleet.defs[v.kind];
        // a hull with a robot arm fires its rack's weapon in use (src/horde/rats.rs)
        let cur = fleet.racks.get(&v.d.id).map_or(0, |r| r.cur);
        let Some(w) = def.rack.get(cur).and_then(|id| fleet.rack_weapons.get(id)).or(fleet.weapons.get(v.kind)).and_then(Option::as_ref) else { continue };
        // one of the Rats' hulls beside us (src/horde/rats.rs): its foes are the raiders and the Horde's hulls
        let ally = rats_ally && def.team == super::rats::TEAM;
        v.cool -= dt;
        if let Some(c) = fleet.arm_cool.get_mut(&v.d.id) {
            *c -= dt;
        }
        let eye = Vec3::new(v.d.pos.x, v.y + 1.8, v.d.pos.y);
        // its foe: the nearest it sees within reach; the howitzer, the point its band (or itself) knows
        let mut best: Option<(f32, Foe, Vec3)> = None;
        let take = |d: f32, f: Foe, at: Vec3, best: &mut Option<(f32, Foe, Vec3)>| {
            if d <= w.range && d >= w.min && best.is_none_or(|b| d < b.0) {
                *best = Some((d, f, at));
            }
        };
        if w.kind == WKind::Howitzer {
            let known = match v.band.and_then(|bi| b.bands.get(bi)) {
                Some(band) if band.state != BandState::Calm => band.contact.map(|c| c.at),
                _ => v.alert,
            };
            if let Some(p) = known {
                let y = inf.nav.cell_at(p).map_or(v.y, |q| inf.nav.top[q.x as usize + inf.nav.n[0] * q.y as usize]);
                take(p.distance(v.d.pos), Foe::Point(p), Vec3::new(p.x, y, p.y), &mut best);
            }
        } else if ally {
            for h in &b.hulls {
                if sees(&inf.nav, eye, h.at) {
                    take(h.at.xz().distance(v.d.pos), Foe::Hull(h.id), h.at, &mut best);
                }
            }
            for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider) {
                // (not one in his optical camouflage no eye of ours sees: the Rats' hostile covert operative)
                for (i, m) in q.soldiers.iter().enumerate().filter(|&(i, m)| m.on_field() && !b.veiled.contains(&(s, i))) {
                    let at = Vec3::new(m.pos.x, m.y + cc.eye_m, m.pos.y);
                    if sees(&inf.nav, eye, at) {
                        take(m.pos.distance(v.d.pos), Foe::Man(s, i), at, &mut best);
                    }
                }
            }
        } else {
            if let Some(t) = tank {
                let at = Vec3::new(t.pos.x, t.y + 1.0, t.pos.y);
                if sees(&inf.nav, eye, at) {
                    take(t.pos.distance(v.d.pos), Foe::Tank, at, &mut best);
                }
            }
            // our transports, the jeep and the half-track (phase 6, slice 4)
            for h in &b.carriers {
                if sees(&inf.nav, eye, h.at) {
                    take(h.at.xz().distance(v.d.pos), Foe::Hull(h.id), h.at, &mut best);
                }
            }
            for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player) {
                for (i, m) in q.soldiers.iter().enumerate().filter(|(_, m)| m.on_field()) {
                    let at = Vec3::new(m.pos.x, m.y + cc.eye_m, m.pos.y);
                    let d = m.pos.distance(v.d.pos);
                    // one in his optical camouflage only within its reach (design/ratti-nuove-unita.md §2)
                    if d <= w.range && !b.hides((s, i), d) && sees(&inf.nav, eye, at) {
                        take(d, Foe::Man(s, i), at, &mut best);
                    }
                }
            }
        }
        v.foe = best.map(|b| b.1);
        let Some((d, foe, at)) = best else { continue };
        if !matches!(foe, Foe::Point(_)) {
            v.alert = Some(at.xz());
        }
        // the turret turns to it; a still hull turns its front too (js unitstep.js:56, `hullTurn`), and the gunner
        // keeps watching that way after it is gone (`lastFoe`). A casemate's gun turns only within its arc of the
        // hull's front (`gun_arc_deg`): the hull brings it round, at its own turn
        let want = (at.x - v.d.pos.x).atan2(at.z - v.d.pos.y);
        v.last_foe = Some((want, now));
        if !v.d.moving {
            let turn = def.gun_arc.and(def.hull_turn_aim).unwrap_or(hull_turn);
            v.d.heading = crate::systems::tank::turn_toward(v.d.heading, want, turn * dt);
        }
        v.turret_yaw = aim_within(v.turret_yaw, want, v.d.heading, def.gun_arc, def.turret_dps.to_radians() * dt);
        let aligned = crate::systems::tank::ang_diff(v.turret_yaw, want).abs() < def.aim_tol;
        // and its gun rises or dips only so far (`gun_elev_deg`, `gun_depr_deg`), the hull's own pitch aside
        let rise = (at.y - (v.y + def.gun_h.unwrap_or(1.75))).atan2(d.max(0.1));
        let in_reach = def.gun_elev.is_none_or(|u| rise <= u) && def.gun_depr.is_none_or(|l| rise >= -l);
        // a hull with a robot arm: the arm swaps to the rack's weapon for this foe (the cannon on a hull, the
        // autocannon on a man in the open, the grenades on one behind cover), the gun silent meanwhile, by the player's
        // arm's rules (src/horde/rats.rs, crate::systems::arsenal)
        let k = match foe {
            Foe::Man(s, i) => {
                let m = &inf.squads[s].soldiers[i];
                let cover = inf.nav.cell_at(m.pos).map_or(0, |cell| inf.nav.cover_at(cell, Some((v.d.pos - m.pos).normalize_or_zero()), &cfg.pathing));
                if cover > 0 { super::rats::FoeKind::Cover } else { super::rats::FoeKind::Men }
            }
            _ => super::rats::FoeKind::Hull,
        };
        if !def.rack.is_empty() {
            let want = super::rats::rack_slot(&def.rack_for, k);
            if let Some(r) = def.hull.as_deref().and_then(|h| crate::systems::arsenal::SwapRules::from_content(&c, h))
                && !fleet.racks.entry(v.d.id).or_default().step(want, &r, now, dt)
            {
                continue;
            }
        }
        // a hull with two arms (the Rats' mech): each arm fires its own weapon, on its own reload, at the foes its
        // `arm_for` names, from its own side of the torso (hull.mech `arm_x_m`); every other hull its one gun
        let arms = if def.arm_weapon.is_some() { 2 } else { 1 };
        let arm_x = if arms > 1 { def.hull.as_deref().and_then(|h| crate::systems::mech::MechRules::from_content(&c, h)).map_or(0.0, |r| r.arm_x_m) } else { 0.0 };
        let main = w;
        for arm in 0..arms {
        let w = if arm == 0 { main } else {
            match def.arm_weapon.as_deref().and_then(|id| fleet.rack_weapons.get(id)).and_then(Option::as_ref) {
                Some(x) => x,
                None => continue,
            }
        };
        if arms > 1 && !super::rats::arm_fires(&def.arm_for, arm, k) {
            continue;
        }
        let cool_now = if arm == 0 { v.cool } else { fleet.arm_cool.get(&v.d.id).copied().unwrap_or(0.0) };
        if cool_now > 0.0 || !aligned || !in_reach || v.hit.comps.gun_down(now) || d > w.range {
            continue;
        }
        let next = w.interval * (0.85 + roll() * 0.3);
        if arm == 0 {
            v.cool = next;
        } else {
            fleet.arm_cool.insert(v.d.id, next);
        }
        if w.kind != WKind::Bullet {
            println!("rustline orda: {} spara ({:?}) a {:?}, {:.0} m", def.id, w.kind, foe, d);
        }
        let off = Vec2::new(v.turret_yaw.sin(), v.turret_yaw.cos());
        // an arm's side: the left (-) or the right (+) of the torso's line; facing +z the right is -x
        let side = Vec3::new(-off.y, 0.0, off.x) * if arms > 1 { if arm == 0 { -arm_x } else { arm_x } } else { 0.0 };
        // a hull with its player hull's recoil table (the Rats' hovertank) backs against its shot, as the player's
        // does (crate::systems::recoil); the drive spends the push (super::drive_all)
        if let (Some(hull), Some(gun)) = (def.hull.as_deref(), def.gun.as_deref()) {
            let rc = fleet.recoil.entry(v.d.id).or_insert_with(|| crate::systems::recoil::Recoil { table: crate::systems::recoil::RecoilTable::from_content(&c, hull), hull: hull.to_owned(), ..Default::default() });
            let m = rc.fired(gun, now);
            rc.push(off, m);
        }
        match w.kind {
            WKind::Bullet => {
                let mut from = eye + Vec3::new(off.x, 0.0, off.y) * 1.6 - Vec3::Y * 0.2 + side;
                // a hull whose player hull says where its guns are (the Rats' mech): from there
                if let Some(h) = def.gun_h {
                    from.y = v.y + h;
                }
                let (target, t_moving, cover, vehicle) = match foe {
                    Foe::Tank => (Target::Tank, tank.is_some_and(|t| t.speed.abs() > 0.5), 0, true),
                    Foe::Man(s, i) => {
                        let m = &inf.squads[s].soldiers[i];
                        let cover = inf.nav.cell_at(m.pos).map_or(0, |cell| inf.nav.cover_at(cell, Some((v.d.pos - m.pos).normalize_or_zero()), &cfg.pathing));
                        (Target::Man(s, i), m.moving(), cover, false)
                    }
                    Foe::Hull(id) => (Target::Hull(id), (if ally { &b.hulls } else { &b.carriers }).iter().any(|h| h.id == id && h.moving), 0, true),
                    Foe::Point(_) => continue,
                };
                // S2: from above it aims better and fires over low cover
                let dh = from.y - at.y;
                let mut p = (hit_chance(cc, w.acc.max(rr.acc * 0.75), d, w.range, v.d.moving, t_moving, plunge(cc, dh, cover), vehicle) * high_aim(cc, dh)).min(1.0);
                // the APC's Veicolo di Comando on one of our men near it (hull_ability.rs)
                if matches!(target, Target::Man(..)) {
                    p *= b.hull_aid.guard_cover(at.xz(), crate::systems::combat::cover_k(cc, plunge(cc, dh, cover)));
                }
                let round = ForeignRound { from, target, to: at, hit: roll() < p, damage: w.damage, sup: cfg.ai.sup.mg, faction: ally };
                // an ally's on our side, among our transports' rounds (src/horde/rats.rs)
                if ally { b.carried.push(round) } else { b.foreign.push(round) }
            }
            WKind::Shell => {
                // its cannon heard (js enemies.js:89, unitstep.js:738)
                if let Some(out) = sfx.as_deref_mut() {
                    out.write(Sfx::at(SfxKind::Cannon, v.d.pos));
                }
                let from = Vec3::new(v.d.pos.x + off.x * v.d.rad * 1.1, v.y + def.gun_h.unwrap_or(1.75), v.d.pos.y + off.y * v.d.rad * 1.1) + side;
                let (a, r) = (roll() * std::f32::consts::TAU, roll().sqrt() * rr.shell_scatter * d);
                let to = at + Vec3::new(a.cos() * r, 0.0, a.sin() * r);
                let (vel, tt) = launch(from, to, 60.0, 10.0);
                out.push(Round { id: 0, pos: from, vel, g: 10.0, kind: WKind::Shell, damage: w.damage, blast: w.blast, origin: from, life: tt + 2.0 });
                out_ours.resize(out.len() - 1, false);
                out_ours.push(ally);
            }
            WKind::Howitzer => {
                if let Some(out) = sfx.as_deref_mut() {
                    out.write(Sfx::at(SfxKind::Cannon, v.d.pos));
                }
                let sc = rr.spg_scatter;
                let to = at + Vec3::new((roll() - 0.5) * 2.0 * sc, 0.0, (roll() - 0.5) * 2.0 * sc);
                let from = Vec3::new(v.d.pos.x + off.x * 3.0, v.y + 2.4, v.d.pos.y + off.y * 3.0);
                let dd = (to - from).xz().length();
                let (vel, tt) = launch(from, to, dd / (3.0 + dd / 25.0), 14.0);
                out.push(Round { id: 0, pos: from, vel, g: 14.0, kind: WKind::Howitzer, damage: w.damage, blast: w.blast, origin: from, life: tt + 2.0 });
                volley.rings.push((to, now, now + tt + 0.4));
                if now - volley.art_said > 20.0 && tank.is_some_and(|t| t.pos.distance(to.xz()) < 30.0) {
                    volley.art_said = now;
                    b.say("Radio", "Artiglieria! Il cerchio rosso è dove cade: muoviti.");
                }
            }
            WKind::Molotov => {
                let to = at.xz() + Vec2::new((roll() - 0.5) * 3.0, (roll() - 0.5) * 3.0);
                volley.throws.push(Throw { by: v.d.id, at: now + rr.throw_delay, to });
            }
            WKind::Rocket | WKind::Mortar => {} // men's weapons (crate::horde::trades), no vehicle's
        }
        }
    }
    fleet.dice = dice;
    out_ours.resize(out.len(), false);
    for (mut r, ours) in out.into_iter().zip(out_ours) {
        volley.next += 1;
        r.id = volley.next;
        if ours {
            volley.ours.push(r.id);
        }
        volley.rounds.push(r);
    }
    volley.rings.retain(|r| r.2 > now);
}

/// A turret's bearing `yaw` turned toward `want` by at most `step` radians; a casemate's (`arc`: radians either side
/// of the hull's `heading`) held within its arc, so its gun never leaves the casemate.
pub fn aim_within(yaw: f32, want: f32, heading: f32, arc: Option<f32>, step: f32) -> f32 {
    use crate::systems::tank::{ang_diff, turn_toward};
    let Some(arc) = arc else { return turn_toward(yaw, want, step) };
    let rel = ang_diff(heading, yaw).clamp(-arc, arc);
    let goal = ang_diff(heading, want).clamp(-arc, arc);
    heading + turn_toward(rel, goal, step)
}

/// Each fixed step: the Horde's rounds fly; one that meets the ground, a wall, the water, our tank, one of our men or
/// an obstacle bursts there.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn fly_rounds(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    mut volley: ResMut<Volley>,
    map: Option<ResMut<VoxelMap>>,
    battle: Option<ResMut<Battle>>,
    inf: Option<ResMut<Infantry>>,
    (hulls, debris, fires, fx, trees): (Option<ResMut<Hulls>>, Option<ResMut<Debris>>, Option<ResMut<Fires>>, Option<ResMut<Fx>>, Option<ResMut<crate::systems::trees::Trees>>),
    (tanks, mut crest, mut own): (Query<&Tank>, Option<ResMut<crate::systems::hulldown::TankCrest>>, Option<ResMut<crate::systems::own_damage::OwnDamage>>),
) {
    if volley.rounds.is_empty() {
        return;
    }
    let (Some(c), Some(mut map), Some(mut b), Some(mut inf)) = (content, map, battle, inf) else { return };
    let (mut hulls, mut debris, mut fires, mut fx, mut trees) = (hulls, debris, fires, fx, trees);
    let rr = Rules { acc: 0.0, spg_scatter: 0.0, shell_scatter: 0.0, throw_delay: 0.0, fire_inc_r: rule(&c, "fire", "fire_inc_r"), splash_veh: rule(&c, "damage", "splash_veh") };
    let dt = time.delta_secs();
    let tank = tanks.single().ok();
    let tank_rad = cfg.tank.half_length_m;
    let side = map.side_m();
    // where, the round, the hull it struck, on our tank, the man of ours it struck (B5)
    let mut bursts: Vec<(Vec3, Round, Option<u32>, bool, Option<(usize, usize)>)> = Vec::new();
    let carriers = b.carriers.clone();
    // a round leaving a man's hands: the gap to its flight closes (the drawing's, [`Show`])
    let close = (dt / SHOW_CLOSE_S).min(1.0);
    for s in volley.show.values_mut().filter(|s| !s.held) {
        s.off *= 1.0 - close;
    }
    let Volley { rounds, show, by_man, ours, .. } = &mut *volley;
    // an allied hull's rounds (src/horde/rats.rs): they pass our tank, our transports and our men, and burst on the
    // raiders and the Horde's hulls
    let ours_now: Vec<u32> = ours.clone();
    rounds.retain_mut(|r| {
        let mine = ours_now.contains(&r.id);
        // what it leaves in flight (js combat.js projTrail): a rocket's thick trail, a mortar's or a howitzer's wisp;
        // none while it is still in a man's hands, from where it is drawn once out
        let trail = match r.kind {
            WKind::Rocket => Some(crate::systems::fx::Trail::Rocket),
            WKind::Mortar | WKind::Howitzer => Some(crate::systems::fx::Trail::Howitzer),
            _ => None,
        };
        let drawn = match show.get(&r.id) {
            Some(s) if s.held => None,
            Some(s) => Some(r.pos + s.off),
            None => Some(r.pos),
        };
        if let (Some(tr), Some(f), Some(at)) = (trail, fx.as_deref_mut(), drawn) {
            f.trail(&cfg.fx, at, tr, false, false);
        }
        let sp = r.vel.length();
        let n = (sp * dt / 0.2).ceil().max(1.0) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            let was = r.pos;
            r.vel.y -= r.g * h;
            r.pos += r.vel * h;
            let p = r.pos;
            // the Rats' pulse shield over our tank (crate::systems::shield): it stops on the skin, no burst
            if b.dome_cut(was, p) {
                return false;
            }
            if p.x < 0.0 || p.z < 0.0 || p.x > side || p.z > side || p.y < -2.0 {
                return false;
            }
            let v = (p / map.voxel_m).floor().as_ivec3();
            // a solid voxel, or a standing trunk (crate::systems::trees)
            if map.world.get(v.x, v.y, v.z).0 != 0 || trees.as_deref().is_some_and(|t| t.stands(p)) {
                bursts.push((p - r.vel * h * 0.5, *r, None, false, None));
                return false;
            }
            // a lobbed round meets nobody on its way up
            if matches!(r.kind, WKind::Howitzer | WKind::Molotov | WKind::Mortar) && r.vel.y > 0.0 {
                continue;
            }
            if mine {
                if let Some((ms, mi)) = inf.struck_at_but(p, &cfg.infantry, Some(Side::Player)) {
                    bursts.push((p, *r, None, false, Some((ms, mi))));
                    return false;
                }
                if let Some(hl) = hulls.as_deref()
                    && let Some(m) = hl.marks.iter().find(|m| m.pos.distance_squared(p.xz()) < m.rad * m.rad && p.y > m.y - 0.2 && p.y < m.y + m.top)
                {
                    bursts.push((p, *r, Some(m.id), false, None));
                    return false;
                }
                continue;
            }
            if let Some(t) = tank
                && b.tank_hp > 0.0
                && t.pos.distance_squared(p.xz()) < tank_rad * tank_rad
                && p.y > t.y - 0.2
                && p.y < t.y + 2.8
            {
                bursts.push((p, *r, None, true, None));
                return false;
            }
            // one of our transports: on its hull (transport.rs takes the burst)
            if let Some(h) = carriers.iter().find(|h| h.at.xz().distance_squared(p.xz()) < CARRIER_R * CARRIER_R && (p.y - h.at.y).abs() < 1.3) {
                bursts.push((p, *r, Some(h.id), false, None));
                return false;
            }
            // one of our men: his body, as every round's (B5)
            if let Some((ms, mi)) = inf.struck_at_but(p, &cfg.infantry, Some(Side::Raider)) {
                bursts.push((p, *r, None, false, Some((ms, mi))));
                return false;
            }
            if let Some(hl) = hulls.as_deref()
                && let Some(m) = hl.marks.iter().find(|m| m.id >= PROP_BASE && m.pos.distance_squared(p.xz()) < m.rad * m.rad && p.y > m.y - 0.2 && p.y < m.y + m.top)
            {
                bursts.push((p, *r, Some(m.id), false, None));
                return false;
            }
        }
        r.life -= dt;
        r.life > 0.0
    });
    // the drawing's marks of the rounds gone
    show.retain(|id, _| rounds.iter().any(|r| r.id == *id));
    ours.retain(|id| rounds.iter().any(|r| r.id == *id));
    by_man.retain(|(id, ..)| show.contains_key(id));
    for (at, r, on, on_tank, man) in bursts {
        // a man struck takes the round itself, before its burst (B5: as the tank's rounds do)
        if let Some((ms, mi)) = man {
            b.strike_man(&cfg.ai, &mut inf, ms, mi, r.damage, r.origin.xz());
        }
        // its blast fells the trees round it (js trees.js treeBlast: HE and HEAT); a bullet only stops
        if let Some(t) = trees.as_deref_mut()
            && r.blast > 0.0
            && r.kind != WKind::Molotov
        {
            t.blasts.push((at, r.blast, false));
        }
        let fire = r.kind == WKind::Molotov;
        println!("rustline orda: scoppio ({:?}) a {:.0} {:.0}{}", r.kind, at.x, at.z, if on_tank { ", sul carro" } else { "" });
        if !fire {
            let mut gone = Vec::new();
            // its charge the one that digs its crater of today (production/piano-armi.md C2, until step E-H)
            blast_crater(&mut map, &cfg.damage, at, crate::world::damage::kg_for_ground_r(&cfg.damage, r.blast), &mut gone);
            if let Some(d) = debris.as_deref_mut() {
                d.spawn(&cfg.debris, &gone, at, map.voxel_m);
            }
        } else if let Some(f) = fires.as_deref_mut() {
            let (burn, _) = burn_tables(&map);
            f.ignite(&map, &burn, &cfg.fire, at, r.blast * rr.fire_inc_r);
        }
        map.world.commit(cfg.world.skip_boxes_per_commit);
        if let Some(f) = fx.as_deref_mut() {
            f.blast(&cfg.fx, at, if fire { 1.0 } else { r.blast });
            // a rocket's shaped charge throws its jet forward; a lobbed round of 2 m or more a column of dust from
            // above (js combat.js impactFx)
            match r.kind {
                WKind::Rocket => f.impact(&cfg.fx, at, r.vel.xz().normalize_or(Vec2::Y), crate::systems::fx::Round::Heat, r.blast, 0),
                WKind::Mortar | WKind::Howitzer if r.blast >= 2.0 => f.column(&cfg.fx, at),
                _ => {}
            }
        }
        let cc = &cfg.combat;
        let reach = r.blast * cc.blast_k;
        // an allied hull's round bursts on the raiders, never on us (src/horde/rats.rs)
        let mine = ours_now.contains(&r.id);
        b.blast_side(&cfg.ai, &mut inf, if mine { Side::Raider } else { Side::Player }, at, reach, r.damage * if fire { 1.0 } else { cc.he_inf_k }, r.origin.xz());
        // our tank: the face it took; a burst near it, its share
        if let Some(t) = tank
            && b.tank_hp > 0.0
            && !mine
        {
            // the one simple model on our plates (production/piano-armi.md step B): a direct hit by its own type and
            // penetration, a burst near the hull by its blast
            use crate::systems::armour::{ArmRules, DType};
            let ar = ArmRules::from_content(&c);
            let (dt, pen) = match r.kind {
                WKind::Molotov => (DType::Fire, 0.0),
                _ if !on_tank => (DType::He, ar.pen_he),
                WKind::Bullet => (DType::Bullet, ar.pen_bullet),
                WKind::Shell => (DType::Ap, rule(&c, "damage", "pen_ap")),
                WKind::Rocket => (DType::Heat, ar.pen_heat),
                WKind::Mortar | WKind::Howitzer => (DType::He, ar.pen_he),
            };
            let k = crate::systems::combat::own_take(cc, &ar, t.pos, t.heading, r.origin.xz(), dt, pen);
            let dk = ar.dk(dt);
            // standing hull-down toward the shooter, a direct hit takes `hd_taken` (js/systems/hulldown.js; the
            // director, P15 (d): "A, sì"); the first time the radio says what it gains
            let hd = on_tank
                && r.vel.y > -0.5 * r.vel.length()
                && crest.as_deref().is_some_and(|tc| tc.crest.covers(r.origin.xz() - t.pos));
            if hd && let Some(tc) = crest.as_deref_mut()
                && !tc.told
            {
                tc.told = true;
                b.say("Radio", "Scafo coperto: dietro una cresta il carro mostra solo la torretta e prende meno colpi.");
            }
            // a cannon's round is made to kill tanks: its direct hit counts `shell_hull_k` times on our hull
            let shell_k = if r.kind == WKind::Shell { rule(&c, "horde", "shell_hull_k") } else { 1.0 };
            let lost = if on_tank {
                r.damage * shell_k * k * dk * if hd { rule(&c, "tactics", "hd_taken") } else { 1.0 }
            } else {
                let (dd, rr2) = (Vec3::new(t.pos.x, t.y + 0.9, t.pos.y).distance(at), reach + tank_rad * 0.6);
                if dd < rr2 { r.damage * (1.0 - dd / rr2) * rr.splash_veh * k * dk } else { 0.0 }
            };
            // the cage on our tank stops part of a rocket (`mod_cage`; active.rs)
            let lost = if on_tank && r.kind == WKind::Rocket { lost * (1.0 - own.as_deref().map_or(0.0, |o| o.cage)) } else { lost };
            let lost = b.hurt_tank(lost);
            b.hit_tank_from(r.origin.xz(), lost);
            // a direct hit may break a part or hurt the crew for a while (own_damage.rs)
            if on_tank
                && !fire
                && let Some(o) = own.as_deref_mut()
            {
                let y = ((at.y - t.y) / (2.0 * cc.tank_mid_m)).clamp(0.0, 1.0);
                o.struck.push(crate::systems::own_damage::Struck { face: crate::systems::own_damage::face_of(cc, t.pos, t.heading, r.origin.xz()), turret: at.y - t.y > cc.tank_mid_m * 1.4, y });
            }
        }
        if let Some(hl) = hulls.as_deref_mut() {
            hl.bursts.push(Burst { at, on, vel: r.vel, range: (at - r.origin).xz().length(), pierce: false, dmg: Some(r.damage), blast: Some(r.blast), horde: !mine, shot: None, shock: None, own: None });
        }
    }
}

/// A fuel depot burst (js enemies.js `enemyOnKill`, `depot`): once a vehicle with the trait `inert` is destroyed, four
/// blasts of `depot_burst_damage` and `depot_burst_blast` go off 2.5 m round it, our men and our tank hurt as by any of
/// the Horde's bursts.
pub fn burst_inert(fleet: Res<Fleet>, content: Option<Res<Content>>, mut volley: ResMut<Volley>, battle: Option<ResMut<Battle>>) {
    let Some(c) = content else { return };
    if fleet.vehs.is_empty() {
        volley.gone_up.clear();
        return;
    }
    let (dmg, blast) = (rule(&c, "horde", "depot_burst_damage"), rule(&c, "horde", "depot_burst_blast"));
    let mut b = battle;
    for v in fleet.vehs.iter().filter(|v| !v.hit.alive() && fleet.defs.get(v.kind).is_some_and(|d| d.has("inert"))) {
        if volley.gone_up.contains(&v.d.id) {
            continue;
        }
        volley.gone_up.push(v.d.id);
        for k in 0..4 {
            let a = k as f32 * 1.57 + 0.4;
            let at = Vec3::new(v.d.pos.x + a.sin() * 2.5, v.y + 1.0, v.d.pos.y + a.cos() * 2.5);
            volley.shoot(Round { id: 0, pos: at, vel: Vec3::new(0.0, -30.0, 0.0), g: 0.0, kind: WKind::Shell, damage: dmg, blast, origin: at, life: 0.5 });
        }
        if let Some(b) = b.as_deref_mut() {
            b.say("Radio", "Il deposito di carburante salta in aria!");
        }
        println!("rustline orda: un deposito salta in aria a {:.0} {:.0}", v.d.pos.x, v.d.pos.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vehicles_weapons_are_read_from_the_data() {
        let c = crate::content::data::load("data".as_ref()).unwrap().0;
        let m = Weapon::of(&c, "horde_r_mount").unwrap();
        assert_eq!((m.kind, m.range, m.damage), (WKind::Bullet, 27.0, 13.3));
        let h = Weapon::of(&c, "horde_howitzer").unwrap();
        assert_eq!((h.kind, h.min, h.range), (WKind::Howitzer, 22.0, 95.0));
        assert_eq!(Weapon::of(&c, "horde_molotov").unwrap().kind, WKind::Molotov);
        assert_eq!(Weapon::of(&c, "horde_r_gun").unwrap().kind, WKind::Shell);
        assert!(Weapon::of(&c, "horde_none").is_none());
    }

    #[test]
    fn a_round_launched_lands_where_it_was_aimed() {
        let (from, to) = (Vec3::new(0.0, 2.0, 0.0), Vec3::new(30.0, 0.0, 40.0));
        let (vel, t) = launch(from, to, 12.0, 14.0);
        let at = from + vel * t + Vec3::NEG_Y * 0.5 * 14.0 * t * t;
        assert!(at.distance(to) < 1e-3, "{at}");
        assert!((t - 50.0 / 12.0).abs() < 1e-4);
    }
}
