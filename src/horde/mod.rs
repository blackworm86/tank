//! The Horde's vehicles (porting P15; js/content/base/enemies.js, raiders.js, js/systems/horde.js @35266ce): the bike,
//! the buggy, the technical, the armoured truck, the scrap tank, the self-propelled gun and the Chief's tank.
//!
//! - Their numbers are the units' entries in data/ (`unit.bike` ... `unit.boss`: radius, hp, speed, traits, turret,
//!   standoff), read into [`VehDef`]s; a vehicle's hit points are its own times the square root of its tier's
//!   (`enemyHp`, `tier_scale`).
//! - They are set down by the campaign as the JS sets them ([`camp_vehicles`] for `campExtras`, [`patrol_vehicles`]
//!   for `patrolKinds`, [`wave_vehicles`] for `waveKinds`), each with its band or, a bike gang, on its own.
//! - They drive as the JS's vehicles ([`drive`]) on a way searched on the infantry's grid with a hull's step (a wall of
//!   1 m, `findPath` maxStep 1 for vehicles).
//!
//! Sub-phase (a): they exist and drive. They patrol their band's waypoints and, once their band knows of the enemy (or
//! one on its own sees the tank, `enemySpot`), drive toward it and stop at their standoff.
//!
//! Sub-phase (b): they are hit ([`hit`]) through their plates ([`crate::systems::armour`]): the tank's rounds directly and by their
//! splash, our men's rifles and the coax; a broken track stops them, a damaged engine slows them, they burn, and a
//! destroyed one is a burning wreck for `wreck_s`. They do not shoot yet and have no ways of their own (circling,
//! unloading, the hull-down post): (c) and (d).

pub mod drive;
pub mod fire;
pub mod hit;
pub mod path;
pub mod view;

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    content::data::Content,
    systems::{
        ai::BandState,
        combat::{Battle, sees},
        infantry::Infantry,
        mission::{Mission, Outcome},
        pathing::NavGrid,
        tank::Tank,
    },
    world::VoxelMap,
};
use crate::systems::{
    hittable::{HitSet, Hittable, HittablePlugin},
    obstacles::{Blockers, Over},
};
use drive::{Ask, Drive, DriveRules, Hull, Other};

/// The Horde's vehicle kinds, in the JS's order (`GAL_VEH`).
pub const KINDS: [&str; 7] = ["bike", "buggy", "technical", "truck", "r_tank", "r_spg", "boss"];

/// One kind of vehicle, from its `unit.<id>` entry.
#[derive(Clone, Debug, PartialEq)]
pub struct VehDef {
    /// Its id (`bike`).
    pub id: String,
    /// Body radius, metres.
    pub rad: f32,
    /// Hit points before the tier.
    pub hp: f32,
    /// Top speed, m/s.
    pub speed: f32,
    /// Its traits (`circle`, `circle_smart`, `carry`, `heavy`, `big_bar`).
    pub traits: Vec<String>,
    /// Turret speed, degrees a second.
    pub turret_dps: f32,
    /// The distance it keeps from its target, metres (0: none).
    pub standoff: f32,
    /// Its hull's turn while driving, degrees a second (`hullTurnMove`), when it has its own.
    pub hull_turn_move: Option<f32>,
    /// Its weapon's id.
    pub weapon: String,
}

impl VehDef {
    /// The entry of `id` in the content, when it is a vehicle.
    pub fn from_content(c: &Content, id: &str) -> Option<Self> {
        let e = c.entry("unit", id)?;
        let num = |k: &str| e.num(k).map(|v| v as f32);
        let traits = e.fields.get("traits").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_owned)).collect()).unwrap_or_default();
        Some(Self {
            id: id.to_owned(),
            rad: num("radius_m")?,
            hp: num("hp")?,
            speed: num("speed_mps")?,
            traits,
            turret_dps: num("turret_dps").unwrap_or(160.0),
            standoff: num("standoff_m").unwrap_or(0.0),
            hull_turn_move: num("hull_turn_move_deg"),
            weapon: e.text("weapon").unwrap_or("").to_owned(),
        })
    }

    /// Whether it has trait `t`.
    pub fn has(&self, t: &str) -> bool {
        self.traits.iter().any(|x| x == t)
    }

    /// Tracks (a heavy hull: the scrap tank, the Chief's), else wheels (`tracked`).
    pub fn tracked(&self) -> bool {
        self.has("heavy")
    }
}

/// A vehicle's hit points at tier `tier`: its own times the square root of the tier's (`enemyHp`).
pub fn tier_hp(hp: f32, tier: u8, tier_scale: f32) -> f32 {
    hp * (1.0 + f32::from(tier.max(1) - 1) * tier_scale).sqrt()
}

/// A camp's vehicles (`campExtras`, the vehicles only): from tier 2 two bikes (half the time) or a buggy (0.4 of the
/// rest); from tier 3 a scrap tank or a truck, and a self-propelled gun 0.4 of the time. With each one the spread it is
/// set down in round the camp (m).
pub fn camp_vehicles(tier: u8, mut roll: impl FnMut() -> f64) -> Vec<(&'static str, f32)> {
    let mut out = Vec::new();
    if tier >= 2 {
        if roll() < 0.5 {
            out.extend([("bike", 16.0), ("bike", 16.0)]);
        } else if roll() < 0.4 {
            out.push(("buggy", 16.0));
        }
    }
    if tier >= 3 {
        out.push((if roll() < 0.5 { "r_tank" } else { "truck" }, 18.0));
        if roll() < 0.4 {
            out.push(("r_spg", 12.0));
        }
    }
    out
}

/// A roaming patrol's vehicles (`patrolKinds`, roll `r`): a bike gang (0.18: two bikes, a buggy from tier 2), which goes
/// without men; or, from tier 3, a scrap tank with two riflemen (0.62 to 0.7). The second says whether the men stay.
pub fn patrol_vehicles(tier: u8, r: f64, first: bool) -> (Vec<&'static str>, bool) {
    if first {
        return (Vec::new(), true);
    }
    if r < 0.18 {
        let mut v = vec!["bike", "bike"];
        if tier >= 2 {
            v.push("buggy");
        }
        return (v, false);
    }
    if (0.62..0.7).contains(&r) && tier >= 3 {
        return (vec!["r_tank"], true);
    }
    (Vec::new(), true)
}

/// A hunter wave's vehicles (`waveKinds`): its flavour `(wave + floor(r x 3)) mod 5`, 1 two bikes, 3 a truck (tier 2+),
/// 4 a buggy (tier 2) or a scrap tank (tier 3+).
pub fn wave_vehicles(wave_n: u32, tier: u8, r: f64) -> Vec<&'static str> {
    match (wave_n + (r * 3.0).floor() as u32) % 5 {
        1 => vec!["bike", "bike"],
        3 if tier >= 2 => vec!["truck"],
        4 if tier >= 2 => vec![if tier >= 3 { "r_tank" } else { "buggy" }],
        _ => Vec::new(),
    }
}

/// A vehicle to set down: its kind, near where, its tier, its band (none: a gang on its own), its waypoints, and the
/// foe its band already knows of.
#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
    /// The kind (`bike`).
    pub kind: String,
    /// Near where, metres.
    pub at: Vec2,
    /// How widely spread round `at`, metres.
    pub spread: f32,
    /// Its tier.
    pub tier: u8,
    /// Its band in [`Battle::bands`].
    pub band: Option<usize>,
    /// Its patrol.
    pub wps: Vec<Vec2>,
    /// The foe it already knows of.
    pub alert: Option<Vec2>,
}

/// One of the Horde's vehicles.
#[derive(Clone, Debug, PartialEq)]
pub struct Veh {
    /// Its kind in [`Fleet::defs`].
    pub kind: usize,
    /// How it drives: where, heading, speed, its way.
    pub d: Drive,
    /// Height of the ground under it, and its eased value for the drawing, metres.
    pub y: f32,
    /// See `y`.
    pub vy: f32,
    /// Pitch and roll, radians.
    pub pitch: f32,
    /// See `pitch`.
    pub roll: f32,
    /// The turret's bearing in the world, radians.
    pub turret_yaw: f32,
    /// Its hit points, plates' entry, components and death (the shared "hit and destroyed"; its id is `d.id`).
    pub hit: Hittable,
    /// Seconds until its weapon is ready, and what it fires at (P15 (c)).
    pub cool: f32,
    /// See `cool`.
    pub foe: Option<fire::Foe>,
    /// Its tier.
    pub tier: u8,
    /// Its band.
    pub band: Option<usize>,
    /// Its patrol.
    pub wps: Vec<Vec2>,
    /// The waypoint it goes to.
    pub wp_i: usize,
    /// The foe it knows of (its own sighting, for a gang).
    pub alert: Option<Vec2>,
    /// Where it was sent.
    pub dest: Option<Vec2>,
    /// When it was sent (fight seconds).
    pub path_t: f32,
    /// Seconds to its next thought.
    pub think: f32,
}

/// The Horde's vehicles in the fight.
#[derive(Resource, Default, Clone, Debug)]
pub struct Fleet {
    /// The kinds, read from the content at the first spawn.
    pub defs: Vec<VehDef>,
    /// The vehicles.
    pub vehs: Vec<Veh>,
    /// Vehicles to set down at the next step.
    pub asked: Vec<Spawn>,
    /// The drive's rules.
    pub rules: Option<DriveRules>,
    /// The armour's rules and each kind's plates, read at the first hit's step.
    pub arm: Option<crate::systems::armour::ArmRules>,
    /// See `arm`.
    pub plates: Vec<crate::systems::armour::Plates>,
    /// Seconds a wreck stays (`horde.wreck_s`).
    pub wreck_s: f32,
    /// The fight's clock at the last step, seconds.
    pub now: f32,
    /// Each kind's weapon (`None`: unarmed), read at the first shot's step.
    pub weapons: Vec<Option<fire::Weapon>>,
    /// The fire's dice.
    pub dice: u32,
    rng: u32,
}

impl Fleet {
    /// Asks for a vehicle (set down at the next step).
    pub fn ask(&mut self, s: Spawn) {
        self.asked.push(s);
    }

    fn roll(&mut self) -> f32 {
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    /// The kind called `id`.
    pub fn def(&self, id: &str) -> Option<usize> {
        self.defs.iter().position(|d| d.id == id)
    }
}

pub(crate) fn rule(c: &Content, area: &str, key: &str) -> f32 {
    c.rule(area, key).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32
}

/// The drive's rules from the content.
pub fn drive_rules(c: &Content) -> DriveRules {
    DriveRules {
        lookahead: rule(c, "vehicles", "veh_lookahead"),
        accel: rule(c, "vehicles", "veh_accel"),
        wheel_turn: rule(c, "vehicles", "veh_wheel_turn"),
        gap: rule(c, "vehicles", "veh_gap"),
        yield_max: rule(c, "vehicles", "veh_yield_max"),
        exact_time: rule(c, "vehicles", "veh_exact_time"),
        unwedge: rule(c, "tactics", "veh_unwedge"),
        pivot_wait: rule(c, "tactics", "veh_pivot_wait"),
        unstick: rule(c, "soldiers", "unstick_time"),
        step_max: rule(c, "tank", "tank_step_max"),
        deep: rule(c, "world", "water_deep"),
        shallow: rule(c, "world", "ford_depth"),
    }
}

/// What a hull's search reads besides the grid: the rules (`tank_step_max`, `water_deep`, the cells searched and the
/// wider search's, `veh_corner_r`) and the hulls standing still (where, radius).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ways {
    /// `tank_step_max`, metres.
    pub step_max: f32,
    /// `water_deep`, metres.
    pub deep: f32,
    /// Cells a search opens (`setDest`: 9000 for a vehicle) and the wider one's (`path_nodes_far`).
    pub nodes: usize,
    /// See `nodes`.
    pub nodes_far: usize,
    /// `veh_corner_r`, metres.
    pub corner_r: f32,
    /// The hulls standing still: where, radius.
    pub standing: Vec<(Vec2, f32)>,
}

/// A way for `v` to `to` (`setDest` for a vehicle): round the standing hulls and the corners it could not turn at; a
/// way that stops more than 6 m short is searched again without them, then wider (`path_nodes_far`).
fn send(v: &mut Veh, nav: &NavGrid, w: &Ways, to: Vec2, now: f32) {
    let mut avoid: Vec<(Vec2, f32)> = w
        .standing
        .iter()
        .filter(|(p, _)| p.distance(v.d.pos) < 60.0 && p.distance(v.d.pos) > 0.5)
        .map(|&(p, r)| (p, (r + v.d.rad + 0.6).min(p.distance(v.d.pos) - 0.4)))
        .collect();
    avoid.extend(v.d.avoid.iter().map(|&p| (p, w.corner_r)));
    let mut s = path::HullSearch { rad: v.d.rad, step_max: w.step_max, deep: w.deep, max_nodes: w.nodes, avoid };
    let short = |r: &Option<(Vec<Vec2>, bool)>| r.as_ref().and_then(|(p, _)| p.last()).map_or(f32::INFINITY, |q| q.distance(to));
    let mut found = path::hull_path(nav, v.d.pos, to, &s);
    if short(&found) > 6.0 && v.d.pos.distance(to) > 6.0 {
        if !s.avoid.is_empty() {
            s.avoid.clear();
            let again = path::hull_path(nav, v.d.pos, to, &s);
            if short(&again) < short(&found) - 1.0 {
                found = again;
            }
        }
        if short(&found) > 6.0 {
            s.max_nodes = w.nodes_far;
            let far = path::hull_path(nav, v.d.pos, to, &s);
            if short(&far) < short(&found) {
                found = far;
            }
        }
    }
    if std::env::var_os("RUSTLINE_ORDA_VIE").is_some() {
        let (n, ok, end) = found.as_ref().map_or((0, false, v.d.pos), |(p, ok)| (p.len(), *ok, *p.last().unwrap_or(&v.d.pos)));
        println!("rustline orda: via del mezzo {} da {:.0},{:.0} a {:.0},{:.0}: {n} punti, arriva {ok}, finisce a {:.0},{:.0}", v.d.id, v.d.pos.x, v.d.pos.y, to.x, to.y, end.x, end.y);
    }
    v.d.path = found.map(|(p, _)| p).unwrap_or_default();
    v.d.pi = 0;
    v.d.stuck_t = 0.0;
    v.d.last = None;
    v.dest = Some(to);
    v.path_t = now;
}

/// The search's rules from the content, with the hulls standing still now.
fn ways(c: &Content, all: &[Other]) -> Ways {
    Ways {
        step_max: rule(c, "tank", "tank_step_max"),
        deep: rule(c, "world", "water_deep"),
        nodes: 9000,
        nodes_far: rule(c, "vehicles", "path_nodes_far").max(9000.0) as usize,
        corner_r: rule(c, "tactics", "veh_corner_r"),
        standing: all.iter().filter(|o| !o.going).map(|o| (o.pos, o.rad)).collect(),
    }
}

/// The drive's view of every hull: the vehicles and the command tank (id 0).
fn others(vehs: &[Veh], tank: Option<(&Tank, f32)>, now: f32, wreck_s: f32) -> Vec<Other> {
    let mut out: Vec<Other> = vehs
        .iter()
        .filter(|v| v.hit.alive() || v.hit.wreck(now, wreck_s))
        .map(|v| Other { id: v.d.id, pos: v.d.pos, rad: v.d.rad, going: v.d.moving && v.d.vs.abs() > 0.2, underway: v.d.pi < v.d.path.len(), tank: false })
        .collect();
    if let Some((t, rad)) = tank {
        out.push(Other { id: 0, pos: t.pos, rad, going: t.speed.abs() > 0.3, underway: t.speed.abs() > 0.3, tank: true });
    }
    out
}

/// Whether the hull at `p` (radius `rad`) stands on the ground: no built hard top (a roof, a wall's top) under its
/// centre or round it. The JS sets its vehicles on `spotNear`'s open ground; the port's height alone takes a flat roof
/// for ground.
fn on_ground(nav: &NavGrid, p: Vec2, rad: f32) -> bool {
    use crate::systems::pathing::TOP_HARD;
    [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|o| nav.cell_at(p + *o * rad * 0.8).is_some_and(|c| nav.made[(c.x as usize) + nav.n[0] * (c.y as usize)] != TOP_HARD))
}

/// The vehicles asked for are set down: each on a spot near its point where its whole hull fits, facing its first
/// waypoint, on the ground and not on a roof.
pub fn spawn_asked(content: Option<Res<Content>>, map: Option<Res<VoxelMap>>, mut fleet: ResMut<Fleet>, battle: Option<Res<Battle>>, inf: Option<Res<Infantry>>, blockers: Option<Res<Blockers>>) {
    if fleet.asked.is_empty() {
        return;
    }
    let (Some(c), Some(map), Some(inf)) = (content, map, inf) else { return };
    if fleet.defs.is_empty() {
        fleet.defs = KINDS.iter().filter_map(|k| VehDef::from_content(&c, k)).collect();
        fleet.rules = Some(drive_rules(&c));
        fleet.rng = 0x9e37_79b9;
    }
    let r = fleet.rules.clone().unwrap_or_else(|| drive_rules(&c));
    let tier_scale = rule(&c, "horde", "tier_scale");
    let now = battle.map_or(0.0, |b| b.t);
    for s in std::mem::take(&mut fleet.asked) {
        let Some(k) = fleet.def(&s.kind) else {
            eprintln!("rustline orda: nessun mezzo {} nei dati", s.kind);
            continue;
        };
        let def = fleet.defs[k].clone();
        let taken = others(&fleet.vehs, None, now, fleet.wreck_s);
        let mut spot = None;
        for i in 0..40 {
            let a = fleet.roll() * std::f32::consts::TAU;
            let rr = s.spread * 0.5 * fleet.roll() + i as f32 * 0.4;
            let p = s.at + Vec2::new(a.sin(), a.cos()) * rr;
            if drive::fits(&Over(&*map, blockers.as_deref()), &r, p, p, 0.0, def.rad) && on_ground(&inf.nav, p, def.rad) && taken.iter().all(|o| o.pos.distance(p) > o.rad + def.rad + 0.5) {
                spot = Some(p);
                break;
            }
        }
        let Some(p) = spot else {
            eprintln!("rustline orda: nessun posto per {} vicino a {:?}", def.id, s.at);
            continue;
        };
        let face = match s.wps.iter().find(|w| w.distance(p) > 2.0) {
            Some(w) => (w.x - p.x).atan2(w.y - p.y),
            None => fleet.roll() * std::f32::consts::TAU,
        };
        let id = fleet.vehs.iter().map(|v| v.d.id).max().unwrap_or(0) + 1;
        let hp = tier_hp(def.hp, s.tier, tier_scale);
        let y = map.ground_at(p.x, p.y).map_or(0.0, |g| g.ground_m);
        let think = 0.3 + fleet.roll() * 0.3;
        let cool = 1.0 + fleet.roll() * 2.0;
        println!("rustline orda: {} (tier {}, {:.0} pv) a {:.0} {:.0}", def.id, s.tier, hp, p.x, p.y);
        fleet.vehs.push(Veh {
            kind: k,
            d: Drive { id, pos: p, heading: face, rad: def.rad, ..Default::default() },
            y,
            vy: y,
            pitch: 0.0,
            roll: 0.0,
            turret_yaw: face,
            hit: Hittable::new(id, &def.id, def.tracked(), hp, def.rad, 2.8),
            cool,
            foe: None,
            tier: s.tier,
            band: s.band,
            wps: if s.wps.is_empty() { vec![p] } else { s.wps },
            wp_i: 0,
            alert: s.alert,
            dest: None,
            path_t: now - 9.0,
            think,
        });
    }
}

/// Two or three times a second each vehicle thinks: where its band's foe is (or the tank it sees itself), and goes
/// there to its standoff; else on along its patrol.
#[allow(clippy::too_many_arguments)]
pub fn think(time: Res<Time>, cfg: Res<GameConfig>, mut fleet: ResMut<Fleet>, battle: Option<Res<Battle>>, inf: Option<Res<Infantry>>, mission: Option<Res<Mission>>, content: Option<Res<Content>>, tanks: Query<&Tank>) {
    let (Some(b), Some(inf), Some(m), Some(c)) = (battle, inf, mission, content) else { return };
    if fleet.vehs.is_empty() || m.outcome != Outcome::Playing {
        return;
    }
    let dt = time.delta_secs();
    let tank = tanks.single().ok();
    let now = b.t;
    let (sight, eye) = (cfg.ai.sight_m, cfg.combat.eye_m);
    let w = ways(&c, &others(&fleet.vehs, tank.map(|t| (t, cfg.tank.half_length_m)), now, fleet.wreck_s));
    let defs = fleet.defs.clone();
    let rolls: Vec<f32> = (0..fleet.vehs.len() * 2).map(|_| fleet.roll()).collect();
    for (i, v) in fleet.vehs.iter_mut().enumerate() {
        if !v.hit.alive() {
            continue;
        }
        v.think -= dt;
        if v.think > 0.0 {
            continue;
        }
        v.think = 0.35 + rolls[i * 2] * 0.15;
        let def = &defs[v.kind];
        // what its band knows; a vehicle on its own looks for itself (enemySpot)
        let foe = match v.band.and_then(|bi| b.bands.get(bi)) {
            Some(band) if band.state != BandState::Calm => band.contact.map(|c| c.at),
            Some(_) => None,
            None => {
                let seen = tank.filter(|t| t.pos.distance(v.d.pos) < sight && sees(&inf.nav, Vec3::new(v.d.pos.x, v.y + eye, v.d.pos.y), Vec3::new(t.pos.x, t.y + 1.5, t.pos.y)));
                if let Some(t) = seen {
                    v.alert = Some(t.pos);
                }
                v.alert
            }
        };
        if let Some(f) = foe {
            let keep = if def.standoff > 0.0 { def.standoff } else { 12.0 };
            let d = f.distance(v.d.pos);
            if d > keep + 4.0 {
                if v.d.pi >= v.d.path.len() || now - v.path_t > 2.0 {
                    let to = v.d.pos + (f - v.d.pos) * ((d - keep * 0.85) / d);
                    send(v, &inf.nav, &w, to, now);
                }
            } else if v.d.pi < v.d.path.len() && v.dest.is_some_and(|x| x.distance(f) > keep + 6.0) {
                v.d.path.clear();
            }
            continue;
        }
        // on along its patrol
        if v.d.pi >= v.d.path.len() && v.d.back_t <= 0.0 {
            if v.wps.len() > 1 {
                v.wp_i = (v.wp_i + 1) % v.wps.len();
                let wp = v.wps[v.wp_i] + Vec2::new(rolls[i * 2 + 1] - 0.5, rolls[i * 2] - 0.5) * 6.0;
                send(v, &inf.nav, &w, wp, now);
            } else if v.wps[0].distance(v.d.pos) > 12.0 {
                let wp = v.wps[0];
                send(v, &inf.nav, &w, wp, now);
            }
        }
    }
}

/// Each frame the vehicles drive, push apart where their hulls overlap, and shove the men out from under them.
#[allow(clippy::too_many_arguments)]
pub fn drive_all(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    mut fleet: ResMut<Fleet>,
    (map, blockers): (Option<Res<VoxelMap>>, Option<Res<Blockers>>),
    battle: Option<Res<Battle>>,
    inf: Option<ResMut<Infantry>>,
    mission: Option<Res<Mission>>,
    content: Option<Res<Content>>,
    tanks: Query<&Tank>,
) {
    let (Some(map), Some(b), Some(mut inf), Some(m), Some(c)) = (map, battle, inf, mission, content) else { return };
    if fleet.vehs.is_empty() || m.outcome != Outcome::Playing {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    let Some(r) = fleet.rules.clone() else { return };
    let tank = tanks.single().ok();
    let tank_rad = cfg.tank.half_length_m;
    let hull_turn = rule(&c, "ai", "hull_turn_enemy");
    let now = b.t;
    let defs = fleet.defs.clone();
    let n = fleet.vehs.len();
    let mut backs = Vec::new();
    for i in 0..n {
        if !fleet.vehs[i].hit.alive() {
            continue;
        }
        let all = others(&fleet.vehs, tank.map(|t| (t, tank_rad)), now, fleet.wreck_s);
        let def = &defs[fleet.vehs[i].kind];
        let slow = fleet.arm.as_ref().map_or(1.0, |a| fleet.vehs[i].hit.comps.speed_k(a, now));
        let hull = Hull { top: def.speed * slow, turn: def.hull_turn_move.unwrap_or((hull_turn * 1.4).max(60.0)).to_radians(), tracked: def.tracked() };
        let v = &mut fleet.vehs[i];
        // the map's obstacles that block stand on the ground as walls (porting-mappe, src/systems/obstacles.rs)
        let (ask, back) = drive::drive_along(&Over(&*map, blockers.as_deref()), &r, &mut v.d, hull, &all, dt);
        let w = if ask == Ask::Repath || ask == Ask::RepathNear { ways(&c, &all) } else { Ways::default() };
        if let Some(id) = back {
            backs.push(id);
        }
        match ask {
            Ask::Repath => {
                if let Some(to) = v.dest {
                    send(v, &inf.nav, &w, to, now);
                    v.d.exact_t = r.exact_time;
                }
            }
            Ask::RepathNear => {
                if let Some(to) = v.dest {
                    let k = (v.d.id as f32 * 1.7 + now).sin();
                    send(v, &inf.nav, &w, to + Vec2::new(k, -k) * 0.75, now);
                }
            }
            Ask::Stop | Ask::None => {}
        }
        // the turret turns with the hull; with a foe its gunner keeps it on him (js unitstep.js)
        if v.foe.is_none() {
            v.turret_yaw = crate::systems::tank::turn_toward(v.turret_yaw, v.d.heading, def.turret_dps.to_radians() * dt);
        }
        v.y = map.ground_at(v.d.pos.x, v.d.pos.y).map_or(v.y, |g| g.ground_m);
        v.vy += (v.y - v.vy) * (dt * 12.0).min(1.0);
        let (mut p, mut ro) = (v.pitch, v.roll);
        drive::tilt(&*map, v.d.pos, v.d.heading, v.d.rad, &mut p, &mut ro, dt);
        (v.pitch, v.roll) = (p, ro);
    }
    for id in backs {
        if let Some(v) = fleet.vehs.iter_mut().find(|v| v.d.id == id && v.d.back_t <= 0.0) {
            v.d.back_t = 0.6;
        }
    }
    // hulls never sit inside one another: overlapping ones push apart (the command tank stands firm)
    for i in 0..n {
        if !fleet.vehs[i].hit.alive() {
            continue;
        }
        let all = others(&fleet.vehs, tank.map(|t| (t, tank_rad)), now, fleet.wreck_s);
        let a = &mut fleet.vehs[i];
        for o in all.iter().filter(|o| o.id != a.d.id) {
            let dv = a.d.pos - o.pos;
            let d = dv.length();
            let ov = a.d.rad + o.rad - d;
            if ov <= 0.0 {
                continue;
            }
            let u = if d > 0.01 { dv / d } else { Vec2::new((a.d.id as f32).sin(), (a.d.id as f32).cos()) };
            let share = if o.tank { 1.0 } else { 0.5 };
            let np = a.d.pos + u * (ov * share).min(0.15);
            if drive::can_go(&Over(&*map, blockers.as_deref()), &r, a.d.pos, np) {
                a.d.pos = np;
            }
        }
    }
    // and the men out from under the hulls (a man walking to a point clear of it is passing by)
    for q in inf.squads.iter_mut() {
        for x in q.soldiers.iter_mut().filter(|x| x.alive()) {
            for v in fleet.vehs.iter().filter(|v| v.hit.alive() || v.hit.wreck(now, fleet.wreck_s)) {
                let dv = x.pos - v.d.pos;
                let rr = v.d.rad + 0.4;
                let d2 = dv.length_squared();
                if d2 >= rr * rr || d2 < 1e-4 || (x.dest.is_some_and(|w| w.distance_squared(v.d.pos) >= rr * rr) && !x.path.is_empty()) {
                    continue;
                }
                let d = d2.sqrt();
                x.pos += dv / d * (rr - d);
            }
        }
    }
}

/// The Horde's vehicles: their spawn, thought and drive, each frame of play, and their drawing.
pub struct HordePlugin;

impl Plugin for HordePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<HittablePlugin>() {
            app.add_plugins(HittablePlugin);
        }
        app.init_resource::<Fleet>()
            .init_resource::<fire::Volley>()
            .add_systems(Update, (spawn_asked, think, drive_all, fire::aim_fire).chain().before(HitSet::Relay))
            .add_systems(FixedUpdate, fire::fly_rounds)
            .add_systems(Update, (hit::take_hits.in_set(HitSet::Take), hit::crush_props, view::sync, view::rounds).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vehicle_is_tougher_by_the_root_of_its_tier() {
        assert_eq!(tier_hp(80.0, 1, 0.25), 80.0);
        assert!((tier_hp(80.0, 3, 0.25) - 80.0 * 1.5f32.sqrt()).abs() < 1e-3);
    }

    #[test]
    fn camps_patrols_and_waves_bring_the_vehicles_the_js_brings() {
        let seq = |v: Vec<f64>| {
            let mut i = 0;
            move || {
                i += 1;
                v[(i - 1) % v.len()]
            }
        };
        assert!(camp_vehicles(1, seq(vec![0.1])).is_empty(), "a tier 1 camp has none");
        assert_eq!(camp_vehicles(2, seq(vec![0.1])), vec![("bike", 16.0), ("bike", 16.0)]);
        assert_eq!(camp_vehicles(2, seq(vec![0.7, 0.2])), vec![("buggy", 16.0)]);
        assert_eq!(camp_vehicles(3, seq(vec![0.9, 0.9, 0.3, 0.2])), vec![("r_tank", 18.0), ("r_spg", 12.0)]);
        assert_eq!(patrol_vehicles(1, 0.1, false), (vec!["bike", "bike"], false), "a gang without men");
        assert_eq!(patrol_vehicles(2, 0.1, false).0.len(), 3);
        assert_eq!(patrol_vehicles(3, 0.65, false), (vec!["r_tank"], true));
        assert_eq!(patrol_vehicles(3, 0.1, true), (vec![], true), "the first patrol is plain men");
        assert_eq!(wave_vehicles(1, 1, 0.0), vec!["bike", "bike"]);
        assert_eq!(wave_vehicles(3, 1, 0.0), Vec::<&str>::new(), "no truck at tier 1");
        assert_eq!(wave_vehicles(3, 2, 0.0), vec!["truck"]);
        assert_eq!(wave_vehicles(4, 3, 0.0), vec!["r_tank"]);
    }

    #[test]
    fn the_vehicles_are_read_from_the_data() {
        let (c, _) = crate::content::data::load("data".as_ref()).expect("data/");
        let defs: Vec<VehDef> = KINDS.iter().filter_map(|k| VehDef::from_content(&c, k)).collect();
        assert_eq!(defs.len(), 7, "{defs:?}");
        let bike = &defs[0];
        assert_eq!((bike.rad, bike.hp, bike.speed), (1.25, 50.0, 11.0));
        assert!(bike.has("circle") && !bike.tracked());
        assert!(defs[4].tracked() && defs[4].standoff == 26.0, "the scrap tank");
        let r = drive_rules(&c);
        assert!(r.lookahead > 0.0 && r.step_max > 0.0 && r.deep > 0.0 && r.unstick > 0.0, "{r:?}");
    }
}
