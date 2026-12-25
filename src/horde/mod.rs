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
//! destroyed one is a burning wreck for `wreck_s`.
//!
//! Sub-phase (c): they fire ([`fire`]). Sub-phase (d): their ways ([`think`]): the bikes and buggies circle, the
//! armoured truck lets its men down near the fight, the scrap tank and the self-propelled gun keep their standoff
//! and take a hull-down spot behind a crest ([`crate::systems::hulldown`]).

pub mod bands;
pub mod command;
pub mod drive;
pub mod fire;
pub mod fortress;
pub mod trades;
pub mod hit;
pub mod path;
pub mod rats;
pub mod sapper;
pub mod view;

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    content::data::Content,
    systems::{
        ai::{BandState, TargetKind, notice_rate, notice_step},
        combat::{Battle, TargetId, sees},
        infantry::Pace,
        infantry::Infantry,
        mission::{Mission, Outcome},
        pathing::NavGrid,
        tank::Tank,
    },
    world::VoxelMap,
};
use crate::systems::{
    hittable::{HitSet, Hittable, HittablePlugin},
    hulldown::{Crest, HdRules, TankCrest},
    obstacles::{Blockers, Over},
};
use drive::{Ask, Drive, DriveRules, Hull, Other};

/// The Horde's vehicle kinds, in the JS's order (`GAL_VEH`).
pub const KINDS: [&str; 8] = ["bike", "buggy", "technical", "truck", "r_tank", "r_spg", "boss", "depot"];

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
    /// A gun in a casemate: how far it turns either side of the hull's front, radians (`gun_arc_deg`); past it the
    /// still hull turns to its foe, a moving one does not fire. `None`: a turret all round.
    pub gun_arc: Option<f32>,
    /// How far its gun rises above and dips below the hull's level, radians (`gun_elev_deg`, `gun_depr_deg`); a foe
    /// past them it does not fire at. `None`: no limit.
    pub gun_elev: Option<f32>,
    /// See `gun_elev`.
    pub gun_depr: Option<f32>,
    /// Its guns' muzzles over its feet, metres: its player hull's (`hull.<hull> gun_h_m`, the Rats' mech, where its
    /// model's guns are); `None`: the Horde's, 1.6 m for its bullets, 1.75 m for its shells.
    pub gun_h: Option<f32>,
    /// How far off its foe its gun may point and still fire, radians (`aim_tol_deg`, else 0.2).
    pub aim_tol: f32,
    /// A casemate's still hull turning to its foe, radians a second (`ai.hull_turn_<id>`, else the Horde's
    /// `hull_turn_enemy`).
    pub hull_turn_aim: Option<f32>,
    /// Its side's team (`team`): the Horde's, or the Rats' ([`rats::TEAM`]).
    pub team: String,
    /// The player's hull a Rats hull is (`hull`): its recoil table, its hover; `None` for the others.
    pub hull: Option<String>,
    /// The player's weapon it carries (`gun`): its row of that hull's recoil table, its model on the mount.
    pub gun: Option<String>,
    /// It hovers (its hull's `hover`): deep water neither stops nor slows it, it rides on it.
    pub hover: bool,
    /// A hull with a robot arm (the Rats' modular tank): its weapons (`rack`), the first in use, and for each the
    /// player's weapon it is (`rack_guns`, its model) and what it is for (`rack_for`: hull, men, cover).
    pub rack: Vec<String>,
    /// See `rack`.
    pub rack_guns: Vec<String>,
    /// See `rack`.
    pub rack_for: Vec<String>,
    /// The player's systems it carries (a Rats hull): its unit's `systems`, else its hull's own (`start`), as the
    /// hovertank's pulse shield.
    pub systems: Vec<String>,
    /// A Rats module on the field as a hull of its own (`module`: `auto_turret`, the player's automatic turret):
    /// its hit points, gun and turn are the player's system's ([`rats::module_weapon`]).
    pub module: Option<String>,
    /// A hull with two arms (the Rats' mech): its right arm's weapon (`arm_weapon`; the left's is `weapon`), the
    /// player's weapon it is (`arm_gun`, its model), and what each arm fires at (`arm_for`: hull, men).
    pub arm_weapon: Option<String>,
    /// See `arm_weapon`.
    pub arm_gun: Option<String>,
    /// See `arm_weapon`.
    pub arm_for: Vec<String>,
}

impl VehDef {
    /// The entry of `id` in the content, when it is a vehicle.
    pub fn from_content(c: &Content, id: &str) -> Option<Self> {
        let e = c.entry("unit", id)?;
        let num = |k: &str| e.num(k).map(|v| v as f32);
        let list = |k: &str| -> Vec<String> { e.fields.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_owned)).collect()).unwrap_or_default() };
        let traits = list("traits");
        // a Rats module (the automatic turret): the player's system's numbers
        let module = e.text("module").map(str::to_owned);
        let turret = (module.as_deref() == Some(rats::TURRET)).then(|| crate::systems::auto_turret::TurretRules::from_content(c));
        Some(Self {
            id: id.to_owned(),
            rad: num("radius_m")?,
            hp: num("hp").or(turret.as_ref().map(|t| t.hp))?,
            speed: num("speed_mps")?,
            traits,
            turret_dps: num("turret_dps").or(turret.as_ref().map(|t| t.turn.to_degrees())).unwrap_or(160.0),
            standoff: num("standoff_m").unwrap_or(0.0),
            hull_turn_move: num("hull_turn_move_deg"),
            weapon: e.text("weapon").unwrap_or("").to_owned(),
            gun_arc: num("gun_arc_deg").map(f32::to_radians),
            gun_elev: num("gun_elev_deg").map(f32::to_radians),
            gun_depr: num("gun_depr_deg").map(f32::to_radians),
            gun_h: e.text("hull").and_then(|h| c.entry("hull", h)).and_then(|h| h.num("gun_h_m")).map(|v| v as f32),
            aim_tol: num("aim_tol_deg").map_or(0.2, f32::to_radians),
            hull_turn_aim: c.rule("ai", &format!("hull_turn_{id}")).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).map(|v| (v as f32).to_radians()),
            team: e.text("team").unwrap_or("horde").to_owned(),
            hull: e.text("hull").map(str::to_owned),
            gun: e.text("gun").map(str::to_owned),
            hover: e.text("hull").and_then(|h| c.entry("hull", h)).and_then(|h| h.fields.get("hover")).and_then(|v| v.as_bool()).unwrap_or(false),
            rack: list("rack"),
            rack_guns: list("rack_guns"),
            rack_for: list("rack_for"),
            module,
            arm_weapon: e.text("arm_weapon").map(str::to_owned),
            arm_gun: e.text("arm_gun").map(str::to_owned),
            arm_for: list("arm_for"),
            systems: e.fields.get("systems").or_else(|| e.text("hull").and_then(|h| c.entry("hull", h)).and_then(|h| h.fields.get("start"))).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_owned)).collect()).unwrap_or_default(),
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
    /// Its hit points times this (a warlord's `warlord_hp`; 1 for the others).
    pub hp_k: f32,
    /// Its name, for a warlord ("Il Rasoio"); the mission looks for it by its name.
    pub title: Option<String>,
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
    /// When it last learned of that foe, seen or heard (fight seconds): with nothing new for `lose_s` + `search_s`
    /// it forgets it and goes back to its patrol (C3).
    pub alert_t: f32,
    /// A vehicle without a band: its own sighting counter on the tank, 0 to 100 (design/percezione-informazione.md
    /// §3, F8), the rate its crew last gave it and when (a band's vehicle fills its band's counter instead).
    pub notice: f32,
    /// See `notice`.
    pub notice_rate: f32,
    /// See `notice`.
    pub notice_t: f32,
    /// Where it was sent.
    pub dest: Option<Vec2>,
    /// When it was sent (fight seconds).
    pub path_t: f32,
    /// Seconds to its next thought.
    pub think: f32,
    /// An armoured truck that has let its men down (`unloaded`).
    pub unloaded: bool,
    /// When it last looked for a hull-down spot, and whether it drives to one (`hdT`, `hdGo`).
    pub hd_t: f32,
    /// See `hd_t`.
    pub hd_go: bool,
    /// Where it stood when its crest ([`Hittable::crest`]) was read; `None` while it moves.
    pub crest_at: Option<Vec2>,
    /// A warlord's name.
    pub title: Option<String>,
    /// The bearing of the last foe its gunner held and when (`lastFoe`): the turret keeps watching that way for a while
    /// after it is gone.
    pub last_foe: Option<(f32, f32)>,
}

/// An armoured truck's men to set down (`unloadTruck`): where, the foe they go for, their tier, their band's quality.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unload {
    /// Behind the truck, metres.
    pub at: Vec2,
    /// What the truck went for.
    pub foe: Vec2,
    /// The truck's tier.
    pub tier: u8,
    /// Its band's quality (1-5).
    pub quality: u8,
    /// The truck's place, for the radio.
    pub truck: Vec2,
    /// Its crew had seen our tank (its counter, or its band's, at 100): its men know where it is (design/
    /// percezione-informazione.md §6.3 F1); else they are only sent where the truck went.
    pub seen: bool,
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
    /// Trucks' men to set down at the next step.
    pub unload: Vec<Unload>,
    /// Hull-down's rules, read at the first thought.
    pub hd: Option<HdRules>,
    /// Each vehicle's pose at the fixed step before the last (id: position, heading, drawn height), for the drawing to
    /// ease between the two ([`view::sync`]).
    pub prev: std::collections::HashMap<u32, (Vec2, f32, f32)>,
    /// What the crews of the bands' vehicles saw at their last thought: the band, the tank's place and the rate their
    /// look fills the band's counter at, told to the band at the next step ([`crews_report`]).
    pub spotted: Vec<(usize, Vec2, f32)>,
    /// The Rats are our allies in this fight: their hulls ([`rats::TEAM`]) fight beside us (src/horde/rats.rs); else
    /// against us.
    pub rats_ally: bool,
    /// The recoil of each hull that has one (a Rats hull, with its player hull's table), by id.
    pub recoil: std::collections::HashMap<u32, crate::systems::recoil::Recoil>,
    /// The weapons of each hull with a robot arm (the Rats' modular tank), by id: the one in use, the swap.
    pub racks: std::collections::HashMap<u32, rats::Rack>,
    /// The rack's weapons by id, read at the first shot's step (`None`: unknown).
    pub rack_weapons: std::collections::HashMap<String, Option<fire::Weapon>>,
    /// What the Rats hulls' modules are doing (their pulse shield), by id.
    pub kit: rats::Kit,
    /// The right arm's reload of each hull with two arms (the Rats' mech), by id: seconds till it fires again.
    pub arm_cool: std::collections::HashMap<u32, f32>,
    rng: u32,
    /// The last id given: a hull taken off the field leaves its id unused, so the next one set down is never drawn nor
    /// read as it (the drawing and the modules keep their state by id).
    last_id: u32,
}

impl Fleet {
    /// Asks for a vehicle (set down at the next step).
    pub fn ask(&mut self, s: Spawn) {
        self.asked.push(s);
    }

    /// Whether the vehicle named `title` is down: none of that name waits to be set down and none on the field is
    /// alive (one that found no place to stand counts as down, so no mission waits on it for ever).
    pub fn fallen(&self, title: &str) -> bool {
        let named = |t: &Option<String>| t.as_deref() == Some(title);
        !self.asked.iter().any(|s| named(&s.title)) && !self.vehs.iter().any(|v| named(&v.title) && v.hit.alive())
    }

    /// How many of the vehicles of the bands `bands` are alive or wait to be set down.
    pub fn left_in(&self, bands: &[usize]) -> usize {
        let of = |b: Option<usize>| b.is_some_and(|b| bands.contains(&b));
        self.asked.iter().filter(|s| of(s.band)).count() + self.vehs.iter().filter(|v| of(v.band) && v.hit.alive()).count()
    }

    fn roll(&mut self) -> f32 {
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    /// The player's weapon on `v`'s mount now (its model): the rack's in use, else its own `gun`.
    pub fn gun_of(&self, v: &Veh) -> Option<&str> {
        let def = self.defs.get(v.kind)?;
        let cur = self.racks.get(&v.d.id).map_or(0, |r| r.cur);
        def.rack_guns.get(cur).or(def.gun.as_ref()).map(String::as_str)
    }

    /// A swap of `v`'s weapons under way, for the drawing of its robot arm: the weapon taken off, the one put on (the
    /// player's weapons they are) and how far it is.
    pub fn swap_state(&self, v: &Veh) -> Option<crate::systems::arsenal::SwapState> {
        let def = self.defs.get(v.kind)?;
        let (to, s) = self.racks.get(&v.d.id)?.swap.as_ref()?;
        let mut st = s.state();
        let cur = self.racks.get(&v.d.id).map_or(0, |r| r.cur);
        (st.from, st.to) = (def.rack_guns.get(cur)?.clone(), def.rack_guns.get(*to)?.clone());
        Some(st)
    }

    /// Whether `v` fights beside us: one of the Rats' hulls while the Rats are our allies.
    pub fn ally(&self, v: &Veh) -> bool {
        self.rats_ally && self.defs.get(v.kind).is_some_and(|d| d.team == rats::TEAM)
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
        // a kind the Horde does not field (our light tank and tank destroyer, set down by the sandbox's script
        // «mezzi-nostri») is read from its unit entry when asked
        let Some(k) = fleet.def(&s.kind).or_else(|| {
            let d = VehDef::from_content(&c, &s.kind)?;
            fleet.defs.push(d);
            Some(fleet.defs.len() - 1)
        }) else {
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
        // never one taken before, even by a hull since taken off the field (the sandbox's J, a Rats turret whose time
        // is up, a convoy's truck gone): its drawing would be the new one's
        let id = fleet.vehs.iter().map(|v| v.d.id).max().unwrap_or(0).max(fleet.last_id) + 1;
        fleet.last_id = id;
        let hp = tier_hp(def.hp, s.tier, tier_scale) * if s.hp_k > 0.0 { s.hp_k } else { 1.0 };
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
            unloaded: false,
            hd_t: -99.0,
            hd_go: false,
            crest_at: None,
            title: s.title.clone(),
            last_foe: None,
            alert_t: 0.0,
            notice: 0.0,
            notice_rate: 0.0,
            notice_t: f32::NEG_INFINITY,
        });
    }
}

/// Where a vehicle's foe stands now: the tank, one of our men or our transports (`carriers`), or the point its band
/// knows.
fn foe_at(f: &fire::Foe, tank: Option<&Tank>, inf: &Infantry, carriers: &[crate::systems::combat::HullMark]) -> Option<Vec2> {
    match *f {
        fire::Foe::Hull(id) => carriers.iter().find(|h| h.id == id).map(|h| h.at.xz()),
        fire::Foe::Tank => tank.map(|t| t.pos),
        fire::Foe::Man(s, i) => inf.squads.get(s).and_then(|q| q.soldiers.get(i)).filter(|m| m.on_field()).map(|m| m.pos),
        fire::Foe::Point(p) => Some(p),
    }
}

fn ground(nav: &NavGrid, p: Vec2) -> f32 {
    nav.cell_at(p).map_or(0.0, |c| nav.top[c.x as usize + nav.n[0] * c.y as usize])
}

/// What a thought reads besides the vehicle: the grid, the ground with the map's obstacles, the drive's and the
/// search's rules, hull-down's, the clock.
struct Mind<'a, G: crate::systems::tank::Ground> {
    nav: &'a NavGrid,
    ground: &'a G,
    r: &'a DriveRules,
    w: &'a Ways,
    hd: &'a HdRules,
    now: f32,
}

/// A vehicle that circles keeps moving round its target at `circle_radius`, to one side by its id, firing on the move
/// (`circleTarget`): a new point every 3 s, the first of four tries on open ground. True when it set the move.
fn circle(v: &mut Veh, tgt: Vec2, radius: f32, m: &Mind<impl crate::systems::tank::Ground>) -> bool {
    if v.d.pi + 1 < v.d.path.len() && m.now - v.path_t < 3.0 {
        return true;
    }
    let side = if v.d.id % 2 == 1 { 1.0 } else { -1.0 };
    let a = (v.d.pos.x - tgt.x).atan2(v.d.pos.y - tgt.y) + 0.8 * side;
    let edge = Vec2::new(m.nav.n[0] as f32, m.nav.n[1] as f32) * m.nav.cell_m - 6.0;
    for k in 0..4 {
        let aa = a + k as f32 * 0.35 * side;
        let p = tgt + Vec2::new(aa.sin(), aa.cos()) * radius;
        if p.x <= 6.0 || p.y <= 6.0 || p.x >= edge.x || p.y >= edge.y {
            continue;
        }
        let Some(c) = m.nav.cell_at(p) else { continue };
        if m.nav.water[c.x as usize + m.nav.n[0] * c.y as usize] > m.r.shallow || crate::systems::hulldown::hard_near(m.nav, c) {
            continue;
        }
        send(v, m.nav, m.w, p, m.now);
        return true;
    }
    false
}

/// A vehicle fighting from where it stands drives to a hull-down spot toward `tgt` when it is not in one, looking at
/// most every `hd_rethink` seconds (`seekHullDown`). True while it drives there.
fn seek_hull_down(v: &mut Veh, tgt: Vec3, m: &Mind<impl crate::systems::tank::Ground>) -> bool {
    if !m.hd.on || (!v.d.moving && v.hit.crest.covers(tgt.xz() - v.d.pos)) {
        return false;
    }
    if v.hd_go && v.d.moving && m.now - v.hd_t < 8.0 {
        return true;
    }
    if m.now - v.hd_t < m.hd.rethink {
        return false;
    }
    v.hd_t = m.now;
    v.hd_go = false;
    let to = tgt.xz() - v.d.pos;
    let hd = to.x.atan2(to.y);
    let (rad, from) = (v.d.rad, v.d.pos);
    let sp = crate::systems::hulldown::spot(m.nav, from, v.y, tgt, m.r.shallow, m.hd, |p| drive::fits(m.ground, m.r, p, p, hd, rad));
    match sp {
        Some(p) if p.distance(from) >= 1.2 => {
            send(v, m.nav, m.w, p, m.now);
            v.hd_go = true;
            true
        }
        _ => false,
    }
}

/// A vehicle with a `standoff` (the scrap tank, the self-propelled gun, the Rats' modular tank) keeps it from its foe
/// at `tgt`: the gun backs off from a foe under half of it and does not move while it has a target; past it the
/// vehicle drives in to it; at it, it looks for a hull-down spot ([`seek_hull_down`]), else stands.
fn keep_standoff(v: &mut Veh, def: &VehDef, tgt: Vec2, m: &Mind<impl crate::systems::tank::Ground>) {
    let (pos, now) = (v.d.pos, m.now);
    let d = tgt.distance(pos).max(0.01);
    let tgt3 = Vec3::new(tgt.x, ground(m.nav, tgt), tgt.y);
    let repath = |v: &Veh, s: f32| v.d.pi >= v.d.path.len() || now - v.path_t > s;
    let spg = def.id == "r_spg";
    if spg && d < def.standoff * 0.5 {
        // too close for a gun: it backs off
        if repath(v, 2.0) {
            send(v, m.nav, m.w, pos + (pos - tgt) / d * 20.0, now);
        }
    } else if d > def.standoff && !(spg && v.foe.is_some()) {
        if repath(v, 2.0) {
            send(v, m.nav, m.w, pos + (tgt - pos) * ((d - def.standoff * 0.85) / d), now);
        }
    } else if !seek_hull_down(v, tgt3, m) {
        v.d.path.clear();
    }
}

/// Two or three times a second each vehicle thinks (enemyThink, unitstep.js raiderThink for a hull). Its band's foe
/// (or the tank it sees itself) is what it goes for, the one its gunner holds first:
/// - a bike or a buggy circles it, a technical too when the raiders fight smart (`circle`, `circle_smart`);
/// - an armoured truck drives at it and, at `truck_unload` or half its hit points, stops and lets its men down, then
///   stands and fires (`carry`);
/// - the scrap tank and the self-propelled gun keep their `standoff` (the gun backs off from a foe under half of it and
///   does not move while it has a target), and there look for a hull-down spot;
/// - any other with its gun on a foe within `foe_veh_band` of its reach holds, hull-down when a crest is near;
/// - else it drives toward the foe to 12 m.
///
/// With no foe it goes on along its patrol. Each one standing still reads its crest (the hits it is hull-down from).
#[allow(clippy::too_many_arguments)]
pub fn think(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    mut fleet: ResMut<Fleet>,
    battle: Option<Res<Battle>>,
    inf: Option<Res<Infantry>>,
    mission: Option<Res<Mission>>,
    content: Option<Res<Content>>,
    (tanks, map, blockers): (Query<&Tank>, Option<Res<VoxelMap>>, Option<Res<Blockers>>),
) {
    let (Some(b), Some(inf), Some(m), Some(c), Some(map)) = (battle, inf, mission, content, map) else { return };
    if fleet.vehs.is_empty() || m.outcome != Outcome::Playing {
        return;
    }
    let dt = time.delta_secs();
    let tank = tanks.single().ok();
    let now = b.t;
    // a crew's sight (js bandai.js bandSight: `e.veh ? tune.ai_veh_sight`)
    let (sight, eye) = (rule(&c, "ai", "ai_veh_sight") * b.sight_k, cfg.combat.eye_m);
    let w = ways(&c, &others(&fleet.vehs, tank.map(|t| (t, cfg.tank.half_length_m)), now, fleet.wreck_s));
    let hd = fleet.hd.get_or_insert_with(|| HdRules::from_content(&c)).clone();
    let Some(r) = fleet.rules.clone() else { return };
    let retarget_s = rule(&c, "vehicles", "veh_retarget_s");
    let (circle_r, unload_d, band_k, smart) = (rule(&c, "tactics", "circle_radius"), rule(&c, "horde", "truck_unload"), rule(&c, "tactics", "foe_veh_band"), rule(&c, "tactics", "smart_raiders") > 0.0);
    let og = Over(&*map, blockers.as_deref());
    let mind = Mind { nav: &inf.nav, ground: &og, r: &r, w: &w, hd: &hd, now };
    let defs = fleet.defs.clone();
    let reach: Vec<f32> = (0..defs.len()).map(|k| fleet.weapons.get(k).and_then(|x| x.as_ref()).map_or(0.0, |x| x.range)).collect();
    let rolls: Vec<f32> = (0..fleet.vehs.len() * 2).map(|_| fleet.roll()).collect();
    // the Rats' hulls (src/horde/rats.rs): which fight beside us, and their rules
    let allies: Vec<bool> = fleet.vehs.iter().map(|v| fleet.ally(v)).collect();
    let rats_r = defs.iter().any(|d| d.team == rats::TEAM).then(|| rats::RatsRules::from_content(&c));
    let mut unload = Vec::new();
    let mut fleet_spotted = Vec::new();
    for (i, v) in fleet.vehs.iter_mut().enumerate() {
        if !v.hit.alive() {
            continue;
        }
        // its crest, read once where it stops (js hullDown: only standing still)
        if v.d.moving {
            v.crest_at = None;
            v.hit.crest = Crest(0);
        } else if v.crest_at.is_none_or(|p| p.distance(v.d.pos) > 0.3) {
            v.crest_at = Some(v.d.pos);
            v.hit.crest = Crest::at(&inf.nav, v.d.pos, v.y, &hd);
        }
        // its own counter on the tank, when it has no band (design/percezione-informazione.md §3.1, F8)
        if v.band.is_none() {
            let since = now - v.notice_t;
            v.notice = notice_step(&cfg.ai.perception, v.notice, (since < cfg.ai.perception.notice_fresh_s).then_some(v.notice_rate), since, dt);
        }
        v.think -= dt;
        if v.think > 0.0 {
            continue;
        }
        v.think = 0.35 + rolls[i * 2] * 0.15;
        let def = &defs[v.kind];
        let pos3 = Vec3::new(v.d.pos.x, v.y + eye, v.d.pos.y);
        // one of the Rats' hulls beside us: it goes for the raiders and the Horde's hulls it sees, in its own way, and
        // with none keeps by our tank (src/horde/rats.rs)
        if allies[i]
            && let Some(rr) = rats_r.as_ref()
        {
            let held = v.foe.as_ref().and_then(|f| foe_at(f, tank, &inf, &b.hulls));
            match held.or_else(|| rats::foe_seen(v.d.pos, pos3, sight, &inf, &b.veiled, &b.hulls, eye)) {
                Some(tgt) => {
                    (v.alert, v.alert_t) = (Some(tgt), now);
                    // its own way, else the Horde's standoff, else it holds
                    if !rats::tactic(v, def, tgt, rr, &mind) {
                        if def.standoff > 0.0 {
                            keep_standoff(v, def, tgt, &mind);
                        } else {
                            v.d.path.clear();
                        }
                    }
                }
                None => rats::follow(v, def, tank, rr, &mind),
            }
            continue;
        }
        let in_sight = tank.filter(|t| t.pos.distance(v.d.pos) < sight && sees(&inf.nav, pos3, Vec3::new(t.pos.x, t.y + 1.5, t.pos.y)));
        // what its look fills a counter at (design/percezione-informazione.md §3.2, F8): the tank at its pace, at once
        // within touch; the alert its band's, or its own
        let alert = match v.band.and_then(|bi| b.bands.get(bi)) {
            Some(band) => band.state,
            None if v.alert.is_some() => BandState::Engaged,
            None => BandState::Calm,
        };
        let rate = in_sight.map(|t| {
            let d = t.pos.distance(v.d.pos);
            if d <= cfg.ai.perception.touch_m {
                return f32::INFINITY;
            }
            let pace = if t.speed.abs() > cfg.tank.march_m_s { Pace::Run } else { Pace::Walk };
            notice_rate(&cfg.ai.perception, d, sight, pace, t.speed.abs() > 0.5, 0, false, TargetKind::Tank, alert, b.sight_k < 1.0)
        });
        // a band's crew looks too, and tells its band (js bandai.js bandLook: every member, a crew at its sight)
        if let (Some(bi), Some(t), Some(r)) = (v.band, in_sight, rate.filter(|r| *r > 0.0)) {
            fleet_spotted.push((bi, t.pos, r));
        }
        // one on its own fills its own counter, and has seen the tank at 100
        if v.band.is_none()
            && let Some(r) = rate.filter(|r| *r > 0.0)
        {
            (v.notice_rate, v.notice_t) = (r, now);
            if r.is_infinite() {
                v.notice = 100.0;
            }
        }
        let seen_tank = in_sight.filter(|_| v.band.is_some() || v.notice >= 100.0);
        // what its band knows; a vehicle on its own looks for itself (enemySpot)
        let known = match v.band.and_then(|bi| b.bands.get(bi)) {
            Some(band) if band.state != BandState::Calm => band.contact.map(|c| c.at),
            Some(_) => None,
            None => {
                if let Some(t) = seen_tank {
                    v.alert = Some(t.pos);
                    v.alert_t = now;
                } else if let Some((n, _)) = b.heard.iter().rev().find(|(n, t)| *t >= v.alert_t.max(now - 1.0) && n.at.distance(v.d.pos) <= cfg.ai.hearing(n.kind).0) {
                    // it heard a gun or an engine (C3): it goes to see, the point off by the noise's error
                    let err = cfg.ai.hearing(n.kind).1;
                    let k = rolls[i * 2 + 1] * std::f32::consts::TAU;
                    v.alert = Some(n.at + Vec2::new(k.sin(), k.cos()) * err * 0.5);
                    v.alert_t = now;
                } else if v.alert.is_some() && now - v.alert_t > cfg.ai.lose_s + cfg.ai.search_s {
                    // nothing new for long: it forgets and goes back to its patrol
                    v.alert = None;
                    if matches!(v.foe, Some(fire::Foe::Point(_))) {
                        v.foe = None;
                    }
                }
                v.alert
            }
        };
        // the one its gunner holds, else the one its band knows (`e.target || g.known`)
        let held = v.foe.as_ref().and_then(|f| foe_at(f, tank, &inf, &b.carriers));
        if let Some(tgt) = held.or(known) {
            let pos = v.d.pos;
            let d = tgt.distance(pos).max(0.01);
            let tgt3 = Vec3::new(tgt.x, ground(&inf.nav, tgt), tgt.y);
            let repath = |v: &Veh, s: f32| v.d.pi >= v.d.path.len() || now - v.path_t > s;
            // one of the Rats' hulls fights in its own way (src/horde/rats.rs)
            if let Some(rr) = rats_r.as_ref()
                && rats::tactic(v, def, tgt, rr, &mind)
            {
                continue;
            }
            if (def.has("circle") || (smart && def.has("circle_smart"))) && circle(v, tgt, circle_r, &mind) {
                continue;
            }
            if def.has("carry") && !v.unloaded {
                if d < unload_d || v.hit.hp < v.hit.max_hp * 0.5 {
                    v.unloaded = true;
                    v.d.path.clear();
                    let q = v.band.and_then(|bi| b.bands.get(bi)).map_or(v.tier.clamp(1, 5), |bd| bd.quality);
                    let band_saw = v.band.and_then(|bi| b.bands.get(bi)).is_some_and(|bd| bd.notice.iter().any(|n| n.target == crate::systems::combat::TargetId::Tank && n.m >= 100.0));
                    let seen = v.notice >= 100.0 || band_saw;
                    unload.push(Unload { at: pos - Vec2::new(v.d.heading.sin(), v.d.heading.cos()) * 3.5, foe: tgt, tier: v.tier, quality: q, truck: pos, seen });
                } else if repath(v, 2.0) {
                    send(v, &inf.nav, &w, tgt, now);
                }
                continue;
            }
            if def.standoff > 0.0 {
                keep_standoff(v, def, tgt, &mind);
                continue;
            }
            if v.unloaded {
                // an emptied truck stays and fires its gun
                if v.foe.is_some() {
                    v.d.path.clear();
                }
                continue;
            }
            if held.is_some() && d < reach[v.kind] * band_k {
                // a hull holds at its gun's range, behind a crest when one is near
                if !seek_hull_down(v, tgt3, &mind) {
                    v.d.path.clear();
                }
                continue;
            }
            // to the point its band knows, held on the band's leash from its route, a spot of its own by its id, every
            // `veh_retarget_s` or when there (js unitstep.js:522-528, `bandLeash`, `bandAnchor`)
            if repath(v, retarget_s) {
                let (route, leash) = match v.band.and_then(|bi| b.bands.get(bi)) {
                    Some(band) => (band.wps.as_slice(), band.leash(&cfg.ai)),
                    None => (&[][..], None),
                };
                let id = v.d.id as i64;
                let at = crate::systems::ai::leashed(route, leash, tgt) + Vec2::new((id % 5 - 2) as f32, (id % 3 - 1) as f32) * 1.4;
                if at.distance(pos) > 2.0 {
                    send(v, &inf.nav, &w, at, now);
                }
            }
            continue;
        }
        // on along its patrol
        if v.d.pi >= v.d.path.len() && v.d.back_t <= 0.0 {
            if v.wps.len() > 1 {
                v.wp_i = (v.wp_i + 1) % v.wps.len();
                // a spot of its own by its id round the waypoint (js unitstep.js raiderThink, patrol)
                let id = v.d.id as i64;
                let wp = v.wps[v.wp_i] + Vec2::new((id % 3 - 1) as f32, (id % 2) as f32) * 1.5;
                send(v, &inf.nav, &w, wp, now);
            } else if v.wps[0].distance(v.d.pos) > 12.0 {
                let wp = v.wps[0];
                send(v, &inf.nav, &w, wp, now);
            }
        }
    }
    fleet.unload.extend(unload);
    fleet.spotted.extend(fleet_spotted);
}

/// The bands learn what their vehicles' crews saw at their last thought (js bandai.js bandLook, a crew one of the
/// band's eyes): their look fills the band's counter on the tank (design/percezione-informazione.md §3, F8).
pub fn crews_report(cfg: Res<GameConfig>, mut fleet: ResMut<Fleet>, battle: Option<ResMut<Battle>>) {
    if fleet.spotted.is_empty() {
        return;
    }
    let Some(mut b) = battle else { return };
    for (bi, at, rate) in std::mem::take(&mut fleet.spotted) {
        if bi < b.bands.len() {
            b.look_at(&cfg.ai, bi, None, TargetId::Tank, rate, at);
        }
    }
}

/// Where a vehicle's gunner looks with no foe (js unitstep.js `watchYaw`): the last foe's bearing for 12 s, else along
/// the way it drives, swept `scan` radians either side (less on the move, less still on the last foe's bearing).
pub fn watch_yaw(v: &Veh, now: f32, scan: f32) -> f32 {
    let sweep = (now * 0.45 + v.d.id as f32 * 1.7).sin() * scan;
    match v.last_foe {
        Some((a, t)) if now - t < 12.0 => a + sweep * 0.4,
        _ if v.d.moving => v.d.heading + sweep * 0.6,
        _ => v.d.heading + sweep,
    }
}

/// The trades of an armoured truck's men, in order (js enemies.js `unloadTruck`; from tier 2 the machine gunner is a
/// flamer).
pub const TRUCK_MEN: [&str; 6] = ["r_rifle", "r_rifle", "r_rpg", "r_rifle", "r_mg", "r_bomber"];

/// The armoured trucks' men jump down behind them (`unloadTruck`): a band of `truck_men` already fighting, going for
/// what the truck went for; the radio says so when the tank is within 80 m. Their trades as the JS's: rifles, a rocket
/// man, a machine gunner (a flamer from tier 2) and a kamikaze ([`TRUCK_MEN`], `crate::horde::trades`).
pub fn unload_trucks(cfg: Res<GameConfig>, mut fleet: ResMut<Fleet>, map: Option<Res<VoxelMap>>, inf: Option<ResMut<Infantry>>, battle: Option<ResMut<Battle>>, content: Option<Res<Content>>, tanks: Query<&Tank>) {
    if fleet.unload.is_empty() {
        return;
    }
    let (Some(map), Some(mut inf), Some(mut b), Some(c)) = (map, inf, battle, content) else { return };
    let men = rule(&c, "horde", "truck_men").max(1.0) as usize;
    let tank = tanks.single().ok().map(|t| t.pos);
    for u in std::mem::take(&mut fleet.unload) {
        let s = match inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, u.at, &cfg.enemy.role, men, cfg.enemy.hp, crate::systems::infantry::Side::Raider) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("rustline orda: gli uomini del camion non scendono, {e}");
                continue;
            }
        };
        let mut kinds = TRUCK_MEN;
        if u.tier >= 2 {
            kinds[4] = "r_flame";
        }
        trades::assign(&cfg.role, &mut inf, s, &kinds);
        b.add_band(&cfg.ai, s, men, u.quality, vec![u.at, u.foe]);
        let now = b.t;
        // told by their crew, if it had seen our tank; else calm, walking where the truck went
        if let Some(band) = b.bands.last_mut().filter(|_| u.seen) {
            band.state = BandState::Engaged;
            band.contact = Some(crate::systems::ai::Contact { at: u.foe, err_m: 0.0, t: now, seen: true, why: crate::systems::ai::Why::Shout });
        }
        println!("rustline orda: un camion (tier {}) scarica {men} uomini a {:.0} {:.0}", u.tier, u.at.x, u.at.y);
        if tank.is_some_and(|t| t.distance(u.truck) < 80.0) {
            b.say("Radio", "Un camion blindato scarica fanti!");
        }
    }
}

/// Our tank's hull-down (js/systems/hulldown.js, the director's "A, sì"): standing still (under 0.5 m/s) it reads the
/// crest round it once where it stops; moving, it has none.
pub fn tank_crest(content: Option<Res<Content>>, inf: Option<Res<Infantry>>, mut tc: ResMut<TankCrest>, tanks: Query<&Tank>) {
    let (Some(c), Some(inf), Ok(t)) = (content, inf, tanks.single()) else { return };
    let hd = &HdRules::from_content(&c);
    if t.speed.abs() > 0.5 || !hd.on {
        tc.crest = Crest(0);
        tc.at = Vec2::NAN;
    } else if tc.at.is_nan() || tc.at.distance(t.pos) >= 0.3 {
        tc.at = t.pos;
        tc.crest = Crest::at(&inf.nav, t.pos, t.y, hd);
    }
}

/// Each fixed step, the enemies acting or not: a wreck goes down with the ground under it (the crater of its own
/// blast, a slab under it that gave way), as the dead do ([`crate::systems::infantry::InfantryCfg::corpse_fall_m_s`]).
pub fn settle_wrecks(time: Res<Time>, cfg: Res<GameConfig>, mut fleet: ResMut<Fleet>, map: Option<Res<VoxelMap>>) {
    let Some(map) = map else { return };
    let dt = time.delta_secs();
    for v in fleet.vehs.iter_mut().filter(|v| !v.hit.alive()) {
        if let Some(g) = drive::ride_height(&*map, v.d.pos, v.d.heading, v.d.rad) {
            v.y = if g < v.y { (v.y - cfg.infantry.corpse_fall_m_s * dt).max(g) } else { g };
            v.vy += (v.y - v.vy) * (dt * 12.0).min(1.0);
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
    // the pose before this step, for the drawing
    let prev: std::collections::HashMap<u32, (Vec2, f32, f32)> = fleet.vehs.iter().map(|v| (v.d.id, (v.d.pos, v.d.heading, v.vy))).collect();
    fleet.prev = prev;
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
    let (t_return, t_scan) = (rule(&c, "soldiers", "turret_return"), rule(&c, "vehicles", "turret_scan"));
    let now = b.t;
    let defs = fleet.defs.clone();
    let n = fleet.vehs.len();
    let mut backs = Vec::new();
    // a hull that hovers (the Rats' hovertank, src/horde/rats.rs): no water stops it nor slows it
    let hover_r = rats::hover_rules(&r);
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
        // one that hovers meets the water's top as its ground (src/horde/rats.rs)
        let og = Over(&*map, blockers.as_deref());
        let (ask, back) = if def.hover { drive::drive_along(&rats::OnWater(&og), &hover_r, &mut v.d, hull, &all, dt) } else { drive::drive_along(&og, &r, &mut v.d, hull, &all, dt) };
        let w = if ask == Ask::Repath || ask == Ask::RepathNear { rats::ways_for(def, &ways(&c, &all)) } else { Ways::default() };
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
        // with no foe its gunner watches (js unitstep.js:81 `watchYaw`), a casemate's within its arc; with one he keeps
        // it on him (fire.rs)
        if v.foe.is_none() {
            let want = watch_yaw(v, now, t_scan);
            v.turret_yaw = fire::aim_within(v.turret_yaw, want, v.d.heading, def.gun_arc, def.turret_dps.to_radians().min(t_return * 2.0) * dt);
        }
        v.y = if def.hover { rats::hover_y(&*map, v.d.pos, v.d.heading, v.d.rad) } else { drive::ride_height(&*map, v.d.pos, v.d.heading, v.d.rad) }.unwrap_or(v.y);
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
    // a hull with a recoil (the Rats' hovertank) backs at each shot (fire.rs pushes it), as far as it fits
    if !fleet.recoil.is_empty() {
        let fl = &mut *fleet;
        let og = Over(&*map, blockers.as_deref());
        for v in fl.vehs.iter_mut().filter(|v| v.hit.alive() && defs.get(v.kind).is_some_and(|d| d.hull.is_some())) {
            let Some(rc) = fl.recoil.get_mut(&v.d.id) else { continue };
            let hover = defs[v.kind].hover;
            let (hd, rad) = (v.d.heading, v.d.rad);
            let pos = &mut v.d.pos;
            rc.step_with(dt, |d| {
                let np = *pos + d;
                let ok = if hover { drive::fits(&rats::OnWater(&og), &hover_r, *pos, np, hd, rad) } else { drive::fits(&og, &r, *pos, np, hd, rad) };
                if ok {
                    *pos = np;
                }
                ok
            });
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
                // what it makes next step is measured from here: a hull its drive pushes into another and the push
                // takes back makes no headway, and asks for another way
                if let Some((pi, _)) = a.d.last
                    && let Some(w) = a.d.path.get(pi)
                {
                    a.d.last = Some((pi, w.distance(a.d.pos)));
                }
            }
        }
    }
    // and the men out from under the hulls (a man walking to a point clear of it is passing by)
    for q in inf.squads.iter_mut() {
        for x in q.soldiers.iter_mut().filter(|x| x.afoot()) {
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

use crate::systems::sandbox::enemies_act;

/// The Horde's vehicles: their spawn, thought and drive, each frame of play, and their drawing.
pub struct HordePlugin;

impl Plugin for HordePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<HittablePlugin>() {
            app.add_plugins(HittablePlugin);
        }
        app.init_resource::<Fleet>()
            // the engineers at work (design/ia-generale.md §2.9, step G2b): their mines and barriers
            .init_resource::<sapper::Sappers>()
            .init_resource::<sapper::LateProps>()
            .add_systems(FixedUpdate, sapper::engineers_work.after(crate::systems::PlaySet::Combat).before(crate::systems::PlaySet::Shells).run_if(crate::core::battle_runs))
            // «Scappano da soli» (§2.9): ours run from their charge on our cover
            .add_systems(FixedUpdate, sapper::flee_charges.after(sapper::engineers_work).before(crate::systems::PlaySet::Shells).run_if(crate::core::battle_runs))
            // the Horde's commander (design/percezione-informazione.md §8, P10): it deploys once the bands stand, and
            // its radio post's fall cuts it off
            .add_systems(Update, (command::deploy_commander, command::cut_commander, command::depots).chain().run_if(crate::core::battle_runs))
            .init_resource::<fire::Volley>()
            .init_resource::<TankCrest>()
            .init_resource::<trades::Trades>()
            // the Horde's hulls think, drive and fire in the fixed step, as the command tank and the men (ia-mezzi.md:
            // in Update a low frame rate slowed them); after the men's trades, before the rounds fly
            .add_systems(
                FixedUpdate,
                // the sandbox's still enemies (systems/sandbox.rs): no thought, drive or fire till F5; spawned and hit as ever
                (
                    fortress::garrison,
                    spawn_asked,
                    think.run_if(enemies_act),
                    crews_report.run_if(enemies_act),
                    unload_trucks.run_if(enemies_act),
                    drive_all.run_if(enemies_act),
                    settle_wrecks,
                    tank_crest,
                    fire::aim_fire.run_if(enemies_act),
                )
                    .chain()
                    .run_if(crate::core::battle_runs)
                    .after(trades::work)
                    .before(fire::burst_inert),
            )
            .add_systems(FixedUpdate, (fire::burst_inert, fire::fly_rounds).chain().run_if(crate::core::battle_runs))
            .add_systems(FixedUpdate, trades::work.run_if(crate::core::battle_runs).run_if(enemies_act).after(crate::systems::PlaySet::Combat).before(fire::burst_inert))
            .add_systems(Update, fortress::auto_fort.after(fortress::garrison))
            .add_systems(Update, (trades::auto_trades, trades::auto_climb))
            .add_systems(Update, (hit::take_hits.in_set(HitSet::Take), hit::crush_props, view::sync, view::hide_sheet_guns, view::structures, view::rounds).chain())
            // the Rats' hulls on the field (src/horde/rats.rs)
            .add_plugins(rats::RatsPlugin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawn(kind: &str, band: Option<usize>, title: Option<&str>) -> Spawn {
        Spawn { kind: kind.into(), at: Vec2::ZERO, spread: 1.0, tier: 3, band, wps: Vec::new(), alert: None, hp_k: 1.0, title: title.map(str::to_owned) }
    }

    fn veh(id: u32, band: Option<usize>, title: Option<&str>, hp: f32) -> Veh {
        let mut hit = Hittable::new(id, "boss", true, 100.0, 2.8, 2.8);
        hit.hp = hp;
        Veh {
            kind: 0, d: Drive { id, ..Default::default() }, y: 0.0, vy: 0.0, pitch: 0.0, roll: 0.0, turret_yaw: 0.0, hit, cool: 0.0, foe: None, tier: 3, band,
            wps: Vec::new(), wp_i: 0, alert: None, dest: None, path_t: 0.0, think: 0.0, unloaded: false, hd_t: 0.0, hd_go: false, crest_at: None, title: title.map(str::to_owned), last_foe: None, alert_t: 0.0, notice: 0.0, notice_rate: 0.0, notice_t: f32::NEG_INFINITY,
        }
    }

    #[test]
    fn a_warlord_is_down_only_once_his_vehicle_burns_and_a_wave_is_beaten_only_with_its_vehicles() {
        let mut f = Fleet::default();
        f.ask(spawn("r_tank", Some(2), Some("Il Rasoio")));
        assert!(!f.fallen("Il Rasoio"), "waiting to be set down");
        assert_eq!(f.left_in(&[2]), 1);
        f.asked.clear();
        f.vehs = vec![veh(1, Some(2), Some("Il Rasoio"), 50.0), veh(2, Some(5), None, 80.0)];
        assert!(!f.fallen("Il Rasoio"));
        assert_eq!((f.left_in(&[2]), f.left_in(&[2, 5]), f.left_in(&[7])), (1, 2, 0));
        f.vehs[0].hit.hp = 0.0;
        assert!(f.fallen("Il Rasoio"), "his vehicle burns");
        assert_eq!(f.left_in(&[2]), 0, "the wave's vehicle down");
        assert!(f.fallen("Il Macellaio"), "one never set down counts as down");
    }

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
        assert_eq!(defs.len(), 8, "{defs:?}");
        let bike = &defs[0];
        assert_eq!((bike.rad, bike.hp, bike.speed), (1.25, 150.0, 11.0));
        assert!(bike.has("circle") && !bike.tracked());
        assert!(defs[4].tracked() && defs[4].standoff == 26.0, "the scrap tank");
        let r = drive_rules(&c);
        assert!(r.lookahead > 0.0 && r.step_max > 0.0 && r.deep > 0.0 && r.unstick > 0.0, "{r:?}");
    }
}
