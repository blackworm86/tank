//! Phase 6, slice 4: the transports (js/systems/ride.js, and squads.js `orderBoard`, `unloadSquad`, `quickOut` at
//! 35266ce).
//!
//! - **The command tank's troop bay** (js `m.inside`): a squad told "Sali a bordo" walks to the tank's tail and climbs
//!   in while seats are free ([`board`], [`upkeep`]); inside, its men are unseen, neither fire nor are hit, and go where
//!   the tank goes ([`seat_all`]). They get out behind the tank ([`unload_tank`]). The seats are the loadout's
//!   (`TankStats::seats`: the hull's and the bay's).
//! - **The squads' own transports**, the jeep and the half-track (js `TRANSPORTS`, a squad member with `veh`): bought
//!   in the campaign's field camp, set down beside their squad ([`Transports::ask`]). Each drives as the Horde's
//!   vehicles drive ([`crate::horde::drive`], [`crate::horde::path`]) to its squad's point ([`goal_of`]); its crew
//!   works the mounted gun (`jeepmg`, the half-track's `hmg`) at the raiders and the Horde's vehicles in reach.
//! - **Riders** (js `m.rideOn`): a squad told "Sali su Jeep" walks to it and climbs on while seats are free
//!   ([`order_ride`]); on its seat a rider is seen in the open, fires his own weapon (worse while it drives) and can be
//!   hit, with no cover; the vehicle takes him where its squad is sent. "Scendi dal mezzo" sets them down on their
//!   seat's side ([`get_off`]); a vehicle destroyed throws them off, hurt.
//! - A transport is hit through its plates (`armour.jeep`, `armour.htrack`) by the raiders' rounds
//!   ([`Battle::carriers`]) and every burst near it (the Horde's and the tank's own), and is a burning wreck when
//!   destroyed.
//!
//! - **A vehicle's own orders** (design/orders.md section 6, schema step f): a transport is picked and ordered as a
//!   squad is, with the orders of the table its `vehicles` column admits ([`give`]): move, move and watch a sector,
//!   attack a raider, follow the tank, hold. Its riders go with it. Without an order of its own, or once its squad
//!   riding it is ordered, it serves its squad as above.
//!
//! The numbers are the kinds' `unit.<id>`, `weapon.<id>` and rules entries in data/; what the JS writes in its code
//! (the seats' places, the floor, the offsets) is `[infantry.ride]`.

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    armour::{Body, Plates},
    combat::{Battle, ForeignRound, HullMark, Target, high_aim, hit_chance, plunge, sees},
    formation::{self, TankAt, TankFormation},
    fx::Fx,
    hittable::{Burst, HitCtx, HitIn, HitSet, Hittable, Hulls, SmallHit, hit_body},
    infantry::{Aboard, Infantry, InfantryCfg, Roe, Side},
    mission::{Mission, Outcome},
    obstacles::{Blockers, Over},
    orders::{Command, Sector, Task},
    pathing::{NavGrid, PathCfg, TOP_HARD},
    tank::Tank,
};
use crate::{
    config::GameConfig,
    content::data::Content,
    horde::{
        Fleet,
        drive::{self, Ask, Drive, DriveRules, Hull, Other},
        path::{self, HullSearch},
    },
    world::VoxelMap,
};

/// The first id of a transport: under [`super::hittable::PROP_BASE`], above the Horde's vehicles.
pub const TRANSPORT_BASE: u32 = 1 << 19;

/// What the JS writes in its code about the riders and the bay (`[infantry.ride]`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RideCfg {
    /// The kinds that carry riders (ride.js `RIDE_SEATS`'s keys, `TRANSPORTS`).
    pub kinds: Vec<String>,
    /// Each kind's open seats, metres right and forward of its centre (ride.js `RIDE_SEATS`).
    pub seats_at: HashMap<String, Vec<[f32; 2]>>,
    /// The floor each kind's riders sit on over its ground, metres (ride.js `RIDE_FLOOR`).
    pub floor_m: HashMap<String, f32>,
    /// Each kind's Blender model (view.js `modelFor`), an asset path.
    pub model: HashMap<String, String>,
    /// The local factions' kinds, after ours: they carry no riders of ours (the Merchants' road-train,
    /// design/fazioni.md §6.1).
    pub faction_kinds: Vec<String>,
    /// Their models, and their other looks (`<id>_shop`, `<id>_wreck`), by the key of `[tank_model] merchants`.
    pub faction_model: HashMap<String, String>,
    /// Men let out of the tank stand this far past its tail (squads.js `unloadSquad`: `tk.rad + 1.6`).
    pub unload_off_m: f32,
    /// Men boarding walk to this far past its tail (squads.js squadUpkeep 'board': `tk.rad + 1.2`).
    pub board_back_m: f32,
    /// A rider gets down this far past the vehicle's side (ride.js `dismount`: `v.rad + 1.1`).
    pub dismount_off_m: f32,
    /// A point this far past a transport's radius is on it (ride.js `rideAt`: `v.rad + 1.5`).
    pub pick_m: f32,
    /// A man walking to the tank looks for a new way after this many seconds (squads.js: `pathT > 2`).
    pub board_repath_s: f32,
    /// A man walking to a transport after this many (ride.js `rideUpkeep`: `pathT > 1.5`, it may be moving).
    pub ride_repath_s: f32,
    /// A rider's height on his seat, of his standing height (view.js: `scale.y 0.72` riding).
    pub low_k: f32,
    /// A transport whose men walk stops this far past its radius short of their point, on its own side.
    pub park_m: f32,
    /// Its squad's point moved this far: it is sent again.
    pub goal_move_m: f32,
    /// It is set down this far from its squad's men, metres.
    pub place_m: f32,
    /// Its gunner fires only within this many degrees of the turret's bearing.
    pub aim_tol_deg: f32,
    /// A transport destroyed hurts each of its riders by this much as they are thrown off.
    pub thrown_hurt: f32,
    /// A vehicle told to attack closes to this share of its gun's reach of the raider (design/orders.md section 6).
    pub attack_close: f32,
    /// A vehicle told to follow the tank keeps this far behind its tail, metres, and this far apart from the next one
    /// following, side to side.
    pub follow_back_m: f32,
    /// See `follow_back_m`.
    pub follow_side_m: f32,
}

/// One kind of transport, from its `unit.<id>`, `weapon.<id>` and rules entries.
#[derive(Clone, Debug, PartialEq)]
pub struct TDef {
    /// Its id (`jeep`).
    pub id: String,
    /// Its name (`unit.<id>.name`).
    pub name: String,
    /// Body radius, hit points, top speed (m/s).
    pub rad: f32,
    /// See `rad`.
    pub hp: f32,
    /// See `rad`.
    pub speed: f32,
    /// Its hull's turn while driving (`hull_turn_<id>`) and its turret's (`jeep_turret`), radians a second.
    pub turn: f32,
    /// See `turn`.
    pub turret: f32,
    /// The seats it carries (`<id>_seats`, at most its drawn seats): where they are.
    pub seats_at: Vec<Vec2>,
    /// The floor its riders sit on, metres.
    pub floor: f32,
    /// Its plates' entry.
    pub armour: String,
    /// Its gun: reach (m), damage, seconds between rounds, aim.
    pub range: f32,
    /// See `range`.
    pub damage: f32,
    /// See `range`.
    pub rate: f32,
    /// See `range`.
    pub acc: f32,
}

impl TDef {
    /// Kind `id` from the content and `cfg`; `None` when the content lacks it.
    pub fn from_content(c: &Content, cfg: &RideCfg, id: &str) -> Option<Self> {
        let u = c.entry("unit", id)?;
        let num = |k: &str| u.num(k).map(|v| v as f32);
        // (a kind with no weapon, a trailer: no reach, no fire)
        let w = match u.text("weapon") {
            Some(w) => Some(c.entry("weapon", w)?),
            None => None,
        };
        let wn = |k: &str| w.map_or(Some(0.0), |w| w.num(k).map(|v| v as f32));
        let rule = |area: &str, k: &str| c.rule(area, k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).map(|v| v as f32);
        let drawn: Vec<Vec2> = cfg.seats_at.get(id).map(|v| v.iter().map(|s| Vec2::new(s[0], s[1])).collect()).unwrap_or_default();
        let n = (rule("vehicles", &format!("{id}_seats")).unwrap_or(0.0).max(0.0) as usize).min(drawn.len());
        Some(Self {
            id: id.to_owned(),
            name: c.text(&format!("unit.{id}.name")).unwrap_or(id).to_owned(),
            rad: num("radius_m")?,
            hp: num("hp")?,
            speed: num("speed_mps")?,
            turn: rule("ai", &format!("hull_turn_{id}")).unwrap_or(90.0).to_radians(),
            turret: rule("vehicles", "jeep_turret").unwrap_or(160.0).to_radians(),
            seats_at: drawn[..n].to_vec(),
            floor: cfg.floor_m.get(id).copied().unwrap_or(0.45),
            armour: u.text("armour").unwrap_or(id).to_owned(),
            range: wn("range_m")?,
            damage: wn("damage")?,
            rate: wn("interval_s")?,
            acc: wn("accuracy").unwrap_or(0.5),
        })
    }
}

/// One of our transports in the fight.
#[derive(Clone, Debug, PartialEq)]
pub struct Transport {
    /// Its kind in [`Transports::defs`].
    pub kind: usize,
    /// Its squad.
    pub squad: usize,
    /// How it drives: where, heading, speed, its way (its id is `d.id`).
    pub d: Drive,
    /// Its ground's height and its eased value, metres; pitch and roll, radians.
    pub y: f32,
    /// See `y`.
    pub vy: f32,
    /// See `y`.
    pub pitch: f32,
    /// See `y`.
    pub roll: f32,
    /// Its gun's bearing in the world, radians.
    pub turret_yaw: f32,
    /// Its hit points, plates' entry, components and death.
    pub hit: Hittable,
    /// Seconds until its gun is ready.
    pub cool: f32,
    /// The point its gun aims at, while it has a foe.
    pub aim: Option<Vec3>,
    /// The point it was last sent to.
    pub goal: Option<Vec2>,
    /// Fight seconds it was last sent.
    pub path_t: f32,
    /// Fight seconds it waits for before it leaves: sent with others at the same step, each leaves `veh_convoy_gap`
    /// after the one before, the shortest way first (js squads.js issueOrder `departT`, iteration 144).
    pub depart_t: f32,
    /// Its own order, given to it picked (design/orders.md section 6); `None`: it serves its squad.
    pub order: Option<VehOrder>,
    /// A local faction's (the Merchants' caravan, design/fazioni.md §6.1), not ours to pick, to order or to board.
    pub faction: Option<String>,
    /// The one that draws it along (a trailer: it does not drive, and the two are no obstacle to each other).
    pub towed_by: Option<u32>,
    /// Another model than its kind's, by its key in `[infantry.ride] faction_model` (a trailer open as a shop).
    pub look: Option<&'static str>,
    /// Its drawbar's turn off its nose, radians (a trailer).
    pub tongue: f32,
}

/// An order given to one of our vehicles itself (design/orders.md section 6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VehOrder {
    /// Drive to `at`; with a sector, its gun fires only into it.
    Move {
        /// Where, metres.
        at: Vec2,
        /// The sector dragged, held there.
        sector: Option<Sector>,
    },
    /// Fire on raider (squad, man) first, closing to within reach of him.
    Attack((usize, usize)),
    /// Keep a post behind the tank: `at`, set each drive step from the tank's place.
    Follow {
        /// The post, metres.
        at: Option<Vec2>,
    },
    /// Stand at `at`.
    Hold {
        /// Where, metres.
        at: Vec2,
    },
}

/// The orders waiting to be given to our vehicles: (id, order), written by the presentation layer, given in `Update`
/// ([`give`]).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct VehTasks(pub Vec<(u32, Command)>);

/// Our transports, the kinds, the tank's bay.
#[derive(Resource, Clone, Debug, Default)]
pub struct Transports {
    /// The kinds, read from the content at the first set-down.
    pub defs: Vec<TDef>,
    /// The transports.
    pub list: Vec<Transport>,
    /// Transports to set down: (squad, kind id).
    pub asked: Vec<(usize, String)>,
    /// The tank's seats (the loadout's).
    pub bay: u32,
    /// The seats a man of each role takes aboard, by role ([`super::infantry::RoleDef::seats`]; none read: one each).
    pub bulk: Vec<u32>,
    /// `board_radius` (m) and `order_walk_max` (s).
    pub board_r: f32,
    /// See `board_r`.
    pub walk_max: f32,
    /// The drive's rules.
    pub rules: Option<DriveRules>,
    /// The kinds' plates, [`Self::defs`]' order; how long a wreck burns.
    pub plates: Vec<Plates>,
    /// See `plates`.
    pub wreck_s: f32,
    /// The armour's rules (a broken track or engine slows it), read with the first hits.
    pub arm: Option<super::armour::ArmRules>,
    /// The fight's seconds at the last drive (a wreck's age).
    pub now: f32,
    /// Each transport's pose before the last fixed step, by id: its place, heading and height, for the drawing between
    /// two steps (as the Horde's [`Fleet::prev`]).
    pub prev: HashMap<u32, (Vec2, f32, f32)>,
    next: u32,
    /// The content read ([`Transports::read`]): the rules of boarding the tank hold with no transport too.
    loaded: bool,
}

impl Transports {
    /// A transport of kind `kind` for squad `s`, to set down beside it.
    pub fn ask(&mut self, s: usize, kind: &str) {
        self.asked.push((s, kind.to_owned()));
    }

    /// Reads the kinds and the rules from the content (once).
    pub fn read(&mut self, c: &Content, cfg: &RideCfg) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.defs = cfg.kinds.iter().chain(&cfg.faction_kinds).filter_map(|k| TDef::from_content(c, cfg, k)).collect();
        self.plates = self.defs.iter().map(|d| Plates::of(c, &d.armour, false)).collect();
        self.rules = Some(crate::horde::drive_rules(c));
        self.board_r = crate::horde::rule(c, "tank", "board_radius");
        self.walk_max = crate::horde::rule(c, "tactics", "order_walk_max");
        self.wreck_s = crate::horde::rule(c, "horde", "wreck_s");
    }

    /// Sets a transport of kind `k` down for squad `s` at `at` facing `heading` (its ground `y`): its id.
    pub fn place(&mut self, k: usize, s: usize, at: Vec2, heading: f32, y: f32) -> u32 {
        self.next += 1;
        let id = TRANSPORT_BASE + self.next;
        let def = &self.defs[k];
        let top = self.plates.get(k).map_or(1.5, |p| p.height);
        let hit = Hittable::new(id, &def.armour, false, def.hp, def.rad, top);
        let d = Drive { id, pos: at, heading, rad: def.rad, ..Default::default() };
        self.list.push(Transport { kind: k, squad: s, d, y, vy: y, pitch: 0.0, roll: 0.0, turret_yaw: heading, hit, cool: 0.0, aim: None, goal: None, path_t: 0.0, depart_t: 0.0, order: None, faction: None, towed_by: None, look: None, tongue: 0.0 });
        id
    }

    /// The transport with id `id`.
    pub fn by_id(&self, id: u32) -> Option<&Transport> {
        self.list.iter().find(|t| t.d.id == id)
    }

    /// Squad `s`'s own transport, while it is whole.
    pub fn of_squad(&self, s: usize) -> Option<&Transport> {
        self.list.iter().find(|t| t.squad == s && t.hit.alive())
    }

    /// The kind of transport `t`.
    pub fn def(&self, t: &Transport) -> &TDef {
        &self.defs[t.kind]
    }

    /// Its seats free: its seats less those its riders take (the powered armour two, [`Self::bulk_of`]).
    pub fn free(&self, inf: &Infantry, id: u32) -> i32 {
        let taken: u32 = inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.riding() == Some(id)).map(|m| self.bulk_of(m.role)).sum();
        self.by_id(id).map_or(0, |t| self.def(t).seats_at.len() as i32 - taken as i32)
    }

    /// The tank's bay's seats free: its seats less those its men take.
    pub fn bay_left(&self, inf: &Infantry) -> i32 {
        let taken: u32 = inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.inside()).map(|m| self.bulk_of(m.role)).sum();
        self.bay as i32 - taken as i32
    }

    /// The seats a man of `role` takes aboard: one, the powered armour two (design/ratti-nuove-unita.md §2).
    pub fn bulk_of(&self, role: usize) -> u32 {
        self.bulk.get(role).copied().unwrap_or(1).max(1)
    }

    /// The seats each role takes, read from the roles (`unit.<id>.seats`).
    pub fn fit_roles(&mut self, roles: &[super::infantry::RoleDef]) {
        let bulk: Vec<u32> = roles.iter().map(|r| r.seats.max(1)).collect();
        if self.bulk != bulk {
            self.bulk = bulk;
        }
    }

    /// Where seat `seat` of `t` is in the world: under the rider (ride.js `seatPos`).
    pub fn seat_at(&self, t: &Transport, seat: usize) -> Vec3 {
        let def = self.def(t);
        let o = def.seats_at.get(seat).copied().unwrap_or_default();
        let p = formation::frame(t.d.pos, t.d.heading, o);
        Vec3::new(p.x, t.vy + def.floor, p.y)
    }

    /// Our live transport (never a faction's) whose body is within `pick_m` past its radius of `at` (ride.js `rideAt`).
    pub fn at_point(&self, at: Vec2, pick_m: f32) -> Option<&Transport> {
        self.list
            .iter()
            .filter(|t| t.hit.alive() && t.faction.is_none() && t.d.pos.distance(at) < t.d.rad + pick_m)
            .min_by(|a, b| a.d.pos.distance(at).total_cmp(&b.d.pos.distance(at)))
    }
}

/// Gives order `cmd` to our vehicle `id` (design/orders.md section 6): only an order whose table row admits vehicles
/// (move, move and watch, attack, follow, hold), the sector as wide and deep as the move-and-watch row says. Returns
/// its answer, or `None` when it does not take it (gone, or an order of the infantry's).
pub fn give(tr: &mut Transports, inf: &Infantry, id: u32, cmd: Command, table: &super::order_table::OrderTable) -> Option<String> {
    let row = table.row(cmd.id());
    if !row.vehicles {
        return None;
    }
    let t = tr.list.iter_mut().find(|t| t.d.id == id && t.hit.alive())?;
    let (order, line) = match cmd {
        Command::Ground { at, face, .. } => {
            let sector = face.map(|face| Sector { at, face, arc: row.arc_deg.to_radians(), depth: row.depth_m });
            (VehOrder::Move { at, sector }, if sector.is_some() { "In posizione, guardiamo il settore." } else { "Ricevuto, ci spostiamo." })
        }
        Command::Attack(f) if inf.squads.get(f.0).and_then(|q| q.soldiers.get(f.1)).is_some_and(|m| m.alive()) => (VehOrder::Attack(f), "Lo prendiamo di mira."),
        Command::Follow => (VehOrder::Follow { at: None }, "Seguiamo il carro."),
        Command::Hold => (VehOrder::Hold { at: t.d.pos }, "Fermi qui."),
        _ => return None,
    };
    t.order = Some(order);
    t.depart_t = 0.0;
    Some(line.to_owned())
}

/// The name a vehicle answers the radio with: its kind and its squad's ("Jeep (Squadra 1)").
pub fn call_sign(tr: &Transports, inf: &Infantry, id: u32) -> String {
    tr.by_id(id).map_or_else(String::new, |t| match inf.squads.get(t.squad) {
        Some(q) => format!("{} ({})", tr.def(t).name, q.name),
        None => tr.def(t).name.clone(),
    })
}

/// Squad `s` was given an order: its own vehicle, if the squad rides it, drops its own order and carries them.
pub fn squad_ordered(tr: &mut Transports, inf: &Infantry, s: usize) {
    for t in tr.list.iter_mut().filter(|t| t.squad == s && t.order.is_some()) {
        if inf.squads.get(s).is_some_and(|q| q.soldiers.iter().any(|m| m.alive() && m.riding() == Some(t.d.id))) {
            t.order = None;
        }
    }
}

/// How many men ride transport `id`.
pub fn riders(inf: &Infantry, id: u32) -> usize {
    inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.riding() == Some(id)).count()
}

/// How many men are in the tank's bay (js `passengers`).
pub fn inside(inf: &Infantry) -> usize {
    inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.inside()).count()
}

/// The tank's seats free (js `seatsFree`).
pub fn bay_free(inf: &Infantry, seats: u32) -> i32 {
    seats as i32 - inside(inf) as i32
}

/// A line on the radio: who, what.
pub type Line = (String, String);

/// Sets man `i` of squad `s` down on his feet at the first open cell of a spiral round `at` (the JS's `spotNear`, on
/// the grid: standable, out of the water, not a roof, clear of the other men), facing `heading`; `k` turns the spiral.
#[allow(clippy::too_many_arguments)]
pub fn put_down(inf: &mut Infantry, s: usize, i: usize, at: Vec2, k: usize, heading: f32, cfg: &InfantryCfg, pc: &PathCfg) {
    let nav = &inf.nav;
    let others: Vec<Vec2> = inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.afoot()).map(|m| m.pos).collect();
    let r = cfg.spawn_ring_m + k as f32 * cfg.spawn_ring_step_m;
    // within `spawn_max_dh_m` of the ground at `at` (spotNear's reference height): not up on a step beside it
    let ref_y = nav.cell_at(at).map(|c| nav.top[c.x as usize + nav.n[0] * c.y as usize]);
    let mut spot = None;
    for j in 0..96 {
        let a = k as f32 * 2.4 + j as f32 * 0.52;
        let p = at + Vec2::new(a.cos(), a.sin()) * (r + (j / 12) as f32 * cfg.spawn_ring_m);
        let Some(c) = nav.cell_at(p) else { continue };
        let ix = c.x as usize + nav.n[0] * c.y as usize;
        let level = ref_y.is_none_or(|y| (nav.top[ix] - y).abs() <= cfg.spawn_max_dh_m);
        if level && nav.standable(c, pc) && nav.water[ix] <= pc.ford_m && nav.made[ix] != TOP_HARD && others.iter().all(|o| o.distance(p) >= cfg.separation_m) {
            spot = Some((p, nav.top[ix]));
            break;
        }
    }
    let (p, y) = spot.unwrap_or_else(|| (at, nav.cell_at(at).map_or(0.0, |c| nav.top[c.x as usize + nav.n[0] * c.y as usize])));
    let m = &mut inf.squads[s].soldiers[i];
    (m.aboard, m.rolling, m.pos, m.prev, m.y, m.heading) = (Aboard::Foot, false, p, p, y, heading);
    (m.dest, m.fdest, m.crouch, m.cover) = (None, None, false, 0);
    m.path.clear();
}

/// "Sali a bordo" for squad `s` (js `orderBoard`): its men on their feet walk to the tank and climb in while `seats`
/// are free. The answer on the radio.
pub fn board(inf: &mut Infantry, s: usize, seats: u32) -> Option<Line> {
    let q = inf.squads.get_mut(s)?;
    if seats == 0 {
        return Some(("Radio".into(), "Il mezzo non ha posti: montali all'officina (Vano truppe).".into()));
    }
    if !q.soldiers.iter().any(|m| m.afoot()) {
        let line = if q.soldiers.iter().any(|m| m.inside()) { "Siamo già a bordo." } else { "Non possiamo salire." };
        return Some((q.name.clone(), line.into()));
    }
    // the order it had is over: its transport waits for a new one (goal_of)
    (q.task, q.sector, q.quiet_leg, q.tick, q.order) = (Task::Board { walked_s: 0.0 }, None, false, 0.0, None);
    q.stops.clear();
    Some((q.name.clone(), "Arriviamo, teneteci un posto!".into()))
}

/// "Sali su <mezzo>" for squad `s` (js `orderRide`): its men on their feet (those in the tank get out first) walk to
/// transport `id` and climb on while seats are free.
#[allow(clippy::too_many_arguments)]
pub fn order_ride(inf: &mut Infantry, tr: &Transports, s: usize, id: u32, tank: Option<TankAt>, cfg: &InfantryCfg, pc: &PathCfg) -> Vec<Line> {
    let mut lines = Vec::new();
    let Some(t) = tr.by_id(id).filter(|t| t.hit.alive()) else { return lines };
    let own = t.squad == s;
    let name = inf.squads[s].name.clone();
    if !inf.squads[s].soldiers.iter().any(|m| m.afoot() || m.inside()) {
        lines.push((name, "Non possiamo salire.".into()));
        return lines;
    }
    if tr.free(inf, id) <= 0 {
        lines.push((name, "Il mezzo è pieno.".into()));
        return lines;
    }
    if let Some(t) = tank {
        lines.extend(unload_tank(inf, s, t, cfg, pc));
    }
    let q = &mut inf.squads[s];
    // the order it had is over: on its own transport, the transport waits for a new one (goal_of)
    (q.task, q.sector, q.quiet_leg, q.tick, q.order) = (Task::Ride { veh: id, walked_s: 0.0, done: false }, None, false, 0.0, None);
    q.stops.clear();
    lines.push((name, if own { "A bordo!" } else { "Saliamo sul mezzo!" }.into()));
    lines
}

/// Squad `s`'s men in the tank get out behind it (js `unloadSquad`), facing away from it.
pub fn unload_tank(inf: &mut Infantry, s: usize, tank: TankAt, cfg: &InfantryCfg, pc: &PathCfg) -> Vec<Line> {
    let back = tank.pos - Vec2::new(tank.heading.sin(), tank.heading.cos()) * (tank.half + cfg.ride.unload_off_m);
    let mut n = 0;
    for i in 0..inf.squads[s].soldiers.len() {
        if inf.squads[s].soldiers[i].inside() {
            put_down(inf, s, i, back, i + n, tank.heading + std::f32::consts::PI, cfg, pc);
            n += 1;
        }
    }
    if n == 0 {
        return Vec::new();
    }
    if matches!(inf.squads[s].task, Task::Inside | Task::Board { .. }) {
        inf.squads[s].task = Task::Free;
    }
    vec![(inf.squads[s].name.clone(), format!("Fuori! Scesi in {n}."))]
}

/// Man `i` of squad `s` gets down from his seat on its side of the vehicle (js `dismount`).
pub fn dismount(inf: &mut Infantry, tr: &Transports, s: usize, i: usize, cfg: &InfantryCfg, pc: &PathCfg) {
    let Aboard::Seat { veh, seat } = inf.squads[s].soldiers[i].aboard else { return };
    let (at, heading) = match tr.by_id(veh) {
        Some(t) => {
            let side = if tr.def(t).seats_at.get(seat).is_some_and(|o| o.x < 0.0) { -1.0 } else { 1.0 };
            let (sn, cs) = t.d.heading.sin_cos();
            (t.d.pos + Vec2::new(cs, -sn) * side * (t.d.rad + cfg.ride.dismount_off_m), t.d.heading)
        }
        None => (inf.squads[s].soldiers[i].pos, inf.squads[s].soldiers[i].heading),
    };
    put_down(inf, s, i, at, seat, heading, cfg, pc);
}

/// Squad `s`'s riders get down (js `dismountSquad`): how many, and unless `quiet` the squad says so.
pub fn dismount_squad(inf: &mut Infantry, tr: &Transports, s: usize, quiet: bool, cfg: &InfantryCfg, pc: &PathCfg) -> (usize, Option<Line>) {
    let mut n = 0;
    for i in 0..inf.squads[s].soldiers.len() {
        if inf.squads[s].soldiers[i].riding().is_some() {
            dismount(inf, tr, s, i, cfg, pc);
            n += 1;
        }
    }
    if matches!(inf.squads[s].task, Task::Ride { .. }) {
        inf.squads[s].task = Task::Free;
    }
    (n, (n > 0 && !quiet).then(|| (inf.squads[s].name.clone(), "Giù dal mezzo!".into())))
}

/// "Scendi" for squad `s` (js `quickOut` and `unloadSquad`, the U key): its riders get down, everyone on its own
/// transport too, and its men in the tank get out.
pub fn get_off(inf: &mut Infantry, tr: &Transports, s: usize, tank: Option<TankAt>, cfg: &InfantryCfg, pc: &PathCfg) -> Vec<Line> {
    let mut lines = Vec::new();
    let (_, l) = dismount_squad(inf, tr, s, false, cfg, pc);
    lines.extend(l);
    if let Some(id) = tr.of_squad(s).map(|t| t.d.id) {
        let others: Vec<usize> = (0..inf.squads.len()).filter(|&o| o != s && inf.squads[o].soldiers.iter().any(|m| m.riding() == Some(id))).collect();
        for o in others {
            let (_, l) = dismount_squad(inf, tr, o, false, cfg, pc);
            lines.extend(l);
        }
    }
    if let Some(t) = tank {
        lines.extend(unload_tank(inf, s, t, cfg, pc));
    }
    lines
}

/// Before any other order to squad `s` (js `issueOrder`): its men in the tank get out, and its riders on another
/// squad's vehicle get down and go on foot (on their own, it takes them).
pub fn before_order(inf: &mut Infantry, tr: &Transports, s: usize, tank: Option<TankAt>, cfg: &InfantryCfg, pc: &PathCfg) -> Vec<Line> {
    let mut lines = Vec::new();
    if let Some(t) = tank {
        lines.extend(unload_tank(inf, s, t, cfg, pc));
    }
    let own = tr.of_squad(s).map(|t| t.d.id);
    let mut n = 0;
    for i in 0..inf.squads[s].soldiers.len() {
        if let Some(v) = inf.squads[s].soldiers[i].riding()
            && Some(v) != own
        {
            dismount(inf, tr, s, i, cfg, pc);
            n += 1;
        }
    }
    if n > 0 {
        lines.push((inf.squads[s].name.clone(), "Giù dal mezzo, ci andiamo a piedi.".into()));
    }
    lines
}

/// The upkeep of the squads boarding the tank or a transport, `dt` seconds on (js squadUpkeep 'board', 'inside',
/// `rideUpkeep`): the men walk to it and climb in while there are seats, the squad says when all are aboard, and
/// gives up after `order_walk_max` seconds or when the seats run out.
pub fn upkeep(inf: &mut Infantry, tr: &Transports, tank: Option<TankAt>, cfg: &InfantryCfg, pc: &PathCfg, dt: f32) -> Vec<Line> {
    let rc = &cfg.ride;
    let mut lines = Vec::new();
    for s in 0..inf.squads.len() {
        if inf.squads[s].side != Side::Player {
            continue;
        }
        let name = inf.squads[s].name.clone();
        match inf.squads[s].task {
            Task::Board { walked_s } => {
                let walked = walked_s + dt;
                let Some(t) = tank else {
                    inf.squads[s].task = Task::Free;
                    continue;
                };
                if walked > tr.walk_max {
                    inf.squads[s].task = Task::Free;
                    lines.push((name, "Non riusciamo a salire: ci fermiamo qui.".into()));
                    continue;
                }
                inf.squads[s].task = Task::Board { walked_s: walked };
                let back = t.pos - Vec2::new(t.heading.sin(), t.heading.cos()) * (t.half + rc.board_back_m);
                let (mut left, mut full) = (0, false);
                for i in 0..inf.squads[s].soldiers.len() {
                    if !inf.squads[s].soldiers[i].afoot() {
                        continue;
                    }
                    if inf.squads[s].soldiers[i].pos.distance(t.pos) < t.half + tr.board_r {
                        if tr.bay_left(inf) >= tr.bulk_of(inf.squads[s].soldiers[i].role) as i32 {
                            let m = &mut inf.squads[s].soldiers[i];
                            (m.aboard, m.crouch, m.cover, m.dest, m.fdest) = (Aboard::Tank, false, 0, None, None);
                            m.path.clear();
                            continue;
                        }
                        full = true;
                        break;
                    }
                    left += 1;
                    let Infantry { squads, nav, .. } = &mut *inf;
                    let m = &mut squads[s].soldiers[i];
                    if !m.moving() || m.walked_s() > rc.board_repath_s {
                        m.go_to_anew(nav, pc, back);
                    }
                }
                if full {
                    inf.squads[s].task = Task::Free;
                    for m in inf.squads[s].soldiers.iter_mut().filter(|m| m.afoot()) {
                        m.path.clear();
                    }
                    lines.push((name, "Il mezzo è pieno!".into()));
                } else if left == 0 {
                    inf.squads[s].task = Task::Inside;
                    lines.push((name, "A bordo!".into()));
                }
            }
            Task::Ride { veh, walked_s, done } => {
                let Some((vpos, rad)) = tr.by_id(veh).filter(|v| v.hit.alive()).map(|v| (v.d.pos, v.d.rad)) else {
                    dismount_squad(inf, tr, s, true, cfg, pc);
                    inf.squads[s].task = Task::Free;
                    continue;
                };
                let (mut walking, mut left) = (0, 0);
                for i in 0..inf.squads[s].soldiers.len() {
                    if !inf.squads[s].soldiers[i].afoot() {
                        continue;
                    }
                    if tr.free(inf, veh) < tr.bulk_of(inf.squads[s].soldiers[i].role) as i32 {
                        left += 1;
                        inf.squads[s].soldiers[i].path.clear();
                        continue;
                    }
                    if inf.squads[s].soldiers[i].pos.distance(vpos) < rad + tr.board_r {
                        let used: Vec<usize> = inf
                            .squads
                            .iter()
                            .flat_map(|q| q.soldiers.iter())
                            .filter(|m| m.alive())
                            .filter_map(|m| match m.aboard {
                                Aboard::Seat { veh: w, seat } if w == veh => Some(seat),
                                _ => None,
                            })
                            .collect();
                        let seat = (0..).find(|k| !used.contains(k)).unwrap_or(0);
                        let m = &mut inf.squads[s].soldiers[i];
                        (m.aboard, m.dest, m.fdest, m.cover) = (Aboard::Seat { veh, seat }, None, None, 0);
                        m.path.clear();
                        continue;
                    }
                    walking += 1;
                    let Infantry { squads, nav, .. } = &mut *inf;
                    let m = &mut squads[s].soldiers[i];
                    if !m.moving() || m.walked_s() > rc.ride_repath_s {
                        m.go_to_anew(nav, pc, vpos);
                    }
                }
                let walked = walked_s + dt;
                if walking == 0 && !done {
                    inf.squads[s].task = Task::Ride { veh, walked_s: walked, done: true };
                    lines.push((name, if left > 0 { format!("A bordo. Posti finiti: {left} a terra.") } else { "Tutti a bordo!".into() }));
                } else if walking > 0 && walked > tr.walk_max {
                    inf.squads[s].task = Task::Free;
                    for m in inf.squads[s].soldiers.iter_mut().filter(|m| m.afoot()) {
                        m.path.clear();
                    }
                    lines.push((name, "Non riusciamo a salire: ci fermiamo qui.".into()));
                } else {
                    inf.squads[s].task = Task::Ride { veh, walked_s: walked, done };
                }
            }
            _ => {}
        }
    }
    lines
}

/// The men aboard where they ride: in the tank at its place (`tank`, with its ground's height), on a seat at the
/// seat, low, with no cover, rolling while their vehicle drives (js unitstep.js: `inside`, `seatPos`). A rider whose
/// vehicle is gone gets down.
pub fn seat_all(inf: &mut Infantry, tr: &Transports, tank: Option<(TankAt, f32)>, cfg: &InfantryCfg, pc: &PathCfg) {
    let mut down = Vec::new();
    for (s, q) in inf.squads.iter_mut().enumerate() {
        for (i, m) in q.soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
            match m.aboard {
                Aboard::Foot => {}
                Aboard::Tank => {
                    if let Some((t, y)) = tank {
                        (m.prev, m.pos, m.y, m.heading) = (m.pos, t.pos, y, t.heading);
                    }
                }
                Aboard::Seat { veh, seat } => match tr.by_id(veh).filter(|v| v.hit.alive()) {
                    Some(v) => {
                        let at = tr.seat_at(v, seat);
                        m.prev = m.pos;
                        (m.pos, m.y, m.rolling, m.cover, m.crouch) = (at.xz(), at.y, v.d.moving && v.d.vs.abs() > 0.5, 0, true);
                        m.path.clear();
                    }
                    None => down.push((s, i)),
                },
            }
        }
    }
    for (s, i) in down {
        dismount(inf, tr, s, i, cfg, pc);
    }
}

/// Where transport `i` drives (a simplification of the JS's `goTo`, where the vehicle takes its own spot among its
/// squad's): its squad's point, its post round the tank on "Seguimi" (`posts`: squad, point) or its order's; with
/// riders on it, there; its men on foot, `park_m` past its radius short of the point, on its own side. `None`: the
/// squad has no point, or is boarding the tank, or is in it.
pub fn goal_of(inf: &Infantry, tr: &Transports, i: usize, posts: &[(usize, Vec2)], cfg: &RideCfg) -> Option<Vec2> {
    let t = &tr.list[i];
    // its own order first (design/orders.md section 6)
    match t.order {
        Some(VehOrder::Move { at, .. } | VehOrder::Hold { at } | VehOrder::Follow { at: Some(at) }) => return Some(at),
        Some(VehOrder::Follow { at: None }) => return None,
        Some(VehOrder::Attack((fs, fi))) => {
            let Some(p) = inf.squads.get(fs).and_then(|q| q.soldiers.get(fi)).filter(|m| m.alive()).map(|m| m.pos) else { return t.goal };
            let reach = tr.def(t).range;
            // within reach of him it stands; else it closes to `attack_close` of its reach
            if p.distance(t.d.pos) <= reach * cfg.attack_close {
                return Some(t.goal.unwrap_or(t.d.pos));
            }
            return Some(p + (t.d.pos - p).normalize_or(Vec2::Y) * reach * cfg.attack_close * 0.75);
        }
        None => {}
    }
    let q = inf.squads.get(t.squad)?;
    if matches!(q.task, Task::Board { .. } | Task::Inside) {
        return None;
    }
    let base = if q.follows { posts.iter().find(|(s, _)| *s == t.squad).map(|p| p.1)? } else { q.order.map(|o| o.1)? };
    if riders(inf, t.d.id) > 0 {
        return Some(base);
    }
    let away = (t.d.pos - base).normalize_or(Vec2::new(-t.d.heading.sin(), -t.d.heading.cos()));
    Some(base + away * (t.d.rad + cfg.park_m))
}

/// The posts of the vehicles told to follow the tank (design/orders.md section 6): in a row `follow_back_m` behind its
/// tail, the first on its axis, the next ones `follow_side_m` apart to either side, by id.
pub fn follow_posts(tr: &mut Transports, tank: TankAt, cfg: &RideCfg) {
    let fwd = Vec2::new(tank.heading.sin(), tank.heading.cos());
    let side = Vec2::new(fwd.y, -fwd.x);
    let mut ids: Vec<u32> = tr.list.iter().filter(|t| t.hit.alive() && matches!(t.order, Some(VehOrder::Follow { .. }))).map(|t| t.d.id).collect();
    ids.sort_unstable();
    for (k, id) in ids.into_iter().enumerate() {
        let Some(t) = tr.list.iter_mut().find(|t| t.d.id == id) else { continue };
        let lane = k.div_ceil(2) as f32 * if k % 2 == 1 { 1.0 } else { -1.0 };
        let at = tank.pos - fwd * (tank.half + t.d.rad + cfg.follow_back_m) + side * lane * cfg.follow_side_m;
        t.order = Some(VehOrder::Follow { at: Some(at) });
    }
}

/// The drive's view of every hull for transport `me`: our transports but the one it tows, the Horde's vehicles and the
/// command tank (id 0).
fn others(tr: &Transports, me: u32, fleet: Option<&Fleet>, tank: Option<(&Tank, f32)>) -> Vec<Other> {
    let hull = |d: &Drive| Other { id: d.id, pos: d.pos, rad: d.rad, going: d.moving && d.vs.abs() > 0.2, underway: d.pi < d.path.len(), tank: false };
    let mut out: Vec<Other> = tr.list.iter().filter(|t| t.hit.alive() && t.towed_by != Some(me)).map(|t| hull(&t.d)).collect();
    if let Some(f) = fleet {
        out.extend(f.vehs.iter().filter(|v| v.hit.alive()).map(|v| hull(&v.d)));
    }
    if let Some((t, rad)) = tank {
        out.push(Other { id: 0, pos: t.pos, rad, going: t.speed.abs() > 0.3, underway: t.speed.abs() > 0.3, tank: true });
    }
    out
}

/// A way for `t` to `to` round the hulls standing still (the Horde's `send`, its first two tries).
fn send(t: &mut Transport, nav: &NavGrid, c: &Content, all: &[Other], to: Vec2, now: f32) {
    let mut avoid: Vec<(Vec2, f32)> = all
        .iter()
        .filter(|o| !o.going && o.id != t.d.id && o.pos.distance(t.d.pos) < 60.0 && o.pos.distance(t.d.pos) > 0.5)
        .map(|o| (o.pos, (o.rad + t.d.rad + 0.6).min(o.pos.distance(t.d.pos) - 0.4)))
        .collect();
    let corner = crate::horde::rule(c, "tactics", "veh_corner_r");
    avoid.extend(t.d.avoid.iter().map(|&p| (p, corner)));
    let mut s = HullSearch { rad: t.d.rad, step_max: crate::horde::rule(c, "tank", "tank_step_max"), deep: crate::horde::rule(c, "world", "water_deep"), max_nodes: 9000, avoid };
    let short = |r: &Option<(Vec<Vec2>, bool)>| r.as_ref().and_then(|(p, _)| p.last()).map_or(f32::INFINITY, |q| q.distance(to));
    let mut found = path::hull_path(nav, t.d.pos, to, &s);
    if short(&found) > 6.0 && !s.avoid.is_empty() {
        s.avoid.clear();
        let again = path::hull_path(nav, t.d.pos, to, &s);
        if short(&again) < short(&found) - 1.0 {
            found = again;
        }
    }
    t.d.path = found.map(|(p, _)| p).unwrap_or_default();
    (t.d.pi, t.d.stuck_t, t.d.last) = (0, 0.0, None);
    (t.goal, t.path_t) = (Some(to), now);
}

/// Whether the hull at `p` (radius `rad`) stands on open ground, no roof under it (the Horde's `on_ground`).
fn on_ground(nav: &NavGrid, p: Vec2, rad: f32) -> bool {
    [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|o| nav.cell_at(p + *o * rad * 0.8).is_some_and(|c| nav.made[(c.x as usize) + nav.n[0] * (c.y as usize)] != TOP_HARD))
}

/// The transports asked for are set down, each beside its squad's men where its whole hull fits on open ground,
/// facing the way the tank faces; the kinds are read from the content at the first.
pub fn spawn_asked(cfg: Res<GameConfig>, content: Option<Res<Content>>, map: Option<Res<VoxelMap>>, mut tr: ResMut<Transports>, inf: Option<ResMut<Infantry>>, tanks: Query<&Tank>) {
    let (Some(c), Some(map), Some(mut inf)) = (content, map, inf) else { return };
    if tr.asked.is_empty() {
        return;
    }
    let rc = &cfg.infantry.ride;
    tr.read(&c, rc);
    let Some(r) = tr.rules.clone() else { return };
    let heading = tanks.single().map_or(0.0, |t| t.heading);
    let ground = Over(&*map, None);
    for (s, kind) in std::mem::take(&mut tr.asked) {
        let Some(k) = tr.defs.iter().position(|d| d.id == kind) else {
            eprintln!("rustline trasporti: tipo {kind:?} sconosciuto");
            continue;
        };
        let Some(q) = inf.squads.get(s) else { continue };
        let men: Vec<Vec2> = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
        if men.is_empty() {
            continue;
        }
        let centre = men.iter().copied().sum::<Vec2>() / men.len() as f32;
        let rad = tr.defs[k].rad;
        let spot = (0..64).find_map(|j| {
            let a = j as f32 * 0.7 + s as f32;
            let p = centre + Vec2::new(a.cos(), a.sin()) * (rc.place_m + (j / 8) as f32 * 2.0);
            // clear of the men and of the transports already set down (two asked for one squad)
            let clear = men.iter().all(|m| m.distance(p) > rad + 0.6) && tr.list.iter().all(|t| t.d.pos.distance(p) > rad + tr.defs[t.kind].rad + 0.6);
            (drive::fits(&ground, &r, p, p, heading, rad) && on_ground(&inf.nav, p, rad) && clear).then_some(p)
        });
        let Some(p) = spot else {
            eprintln!("rustline trasporti: il mezzo {kind} della squadra {} non trova posto", s + 1);
            continue;
        };
        let y = map.ground_at(p.x, p.y).map_or(0.0, |g| g.ground_m);
        let id = tr.place(k, s, p, heading, y);
        inf.squads[s].transport = Some(id);
        println!("rustline trasporti: {} della {} a ({:.1}, {:.1})", tr.defs[k].name, inf.squads[s].name, p.x, p.y);
    }
}

/// The tank's seats from the loadout (its hull's and its bay's), and the rules of boarding it from the content: read
/// here, not only at a transport's first set-down, or with no transport the squads give up boarding at once (the
/// director's playtest, 2026-12-07).
pub fn read_bay(cat: Option<Res<super::loadout::Catalog>>, lo: Option<Res<super::loadout::Loadout>>, cfg: Res<GameConfig>, content: Option<Res<Content>>, mut tr: ResMut<Transports>) {
    if let Some(c) = content
        && !tr.loaded
    {
        tr.read(&c, &cfg.infantry.ride);
    }
    tr.fit_roles(&cfg.role);
    if let (Some(cat), Some(lo)) = (cat, lo) {
        let seats = lo.stats(&super::loadout::Base::from_config(&cfg), &cat).seats;
        if tr.bay != seats {
            tr.bay = seats;
        }
    }
}

/// Each fixed step of play: each transport drives to its squad's point; overlapping hulls ease apart and the men on
/// foot get out from under them; the riders and the men in the tank are put where they ride. In the fixed step, as
/// the tank and the Horde's hulls: driven each frame they took another way at each frame rate.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_all(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    mut tr: ResMut<Transports>,
    (map, blockers, fleet): (Option<Res<VoxelMap>>, Option<Res<Blockers>>, Option<Res<Fleet>>),
    battle: Option<Res<Battle>>,
    inf: Option<ResMut<Infantry>>,
    content: Option<Res<Content>>,
    form: Option<Res<TankFormation>>,
    tanks: Query<&Tank>,
) {
    let (Some(map), Some(mut inf), Some(c)) = (map, inf, content) else { return };
    let tank = tanks.single().ok();
    // the pose before this step, for the drawing
    let prev = tr.list.iter().map(|t| (t.d.id, (t.d.pos, t.d.heading, t.vy))).collect();
    tr.prev = prev;
    if !tr.list.is_empty() {
        let w = World { map: &map, blockers: blockers.as_deref(), fleet: fleet.as_deref(), c: &c, form: form.as_deref(), tank };
        let now = battle.as_ref().map_or(time.elapsed_secs(), |b| b.t);
        tr.now = now;
        drive_step(&cfg, &mut tr, &w, &mut inf, now, time.delta_secs());
    }
    let tank_at = tank.map(|t| (TankAt { pos: t.pos, heading: t.heading, half: cfg.tank.half_length_m, gun: t.turret_yaw }, t.y));
    seat_all(&mut inf, &tr, tank_at, &cfg.infantry, &cfg.pathing);
}

/// What the drive reads of the world.
struct World<'a> {
    map: &'a VoxelMap,
    blockers: Option<&'a Blockers>,
    fleet: Option<&'a Fleet>,
    c: &'a Content,
    form: Option<&'a TankFormation>,
    tank: Option<&'a Tank>,
}

fn drive_step(cfg: &GameConfig, tr: &mut Transports, w: &World, inf: &mut Infantry, now: f32, dt: f32) {
    let dt = dt.min(0.05);
    let Some(r) = tr.rules.clone() else { return };
    if dt <= 0.0 {
        return;
    }
    let tank_rad = cfg.tank.half_length_m;
    let rc = &cfg.infantry.ride;
    // Seguimi's posts: where each following squad's is.
    let posts: Vec<(usize, Vec2)> = match (w.form, w.tank) {
        (Some(f), Some(t)) => {
            let at = TankAt { pos: t.pos, heading: t.heading, half: tank_rad, gun: t.turret_yaw };
            let n = formation::post_count(f.form, inf.ours().len());
            formation::escort_assign(inf, n)
                .into_iter()
                .map(|(s, j, k)| (s, formation::escort_point(j, k, at, f.form, n, cfg.infantry.radio_range_m, &cfg.infantry.form).at))
                .collect()
        }
        _ => Vec::new(),
    };
    if let Some(t) = w.tank {
        follow_posts(tr, TankAt { pos: t.pos, heading: t.heading, half: tank_rad, gun: t.turret_yaw }, rc);
    }
    let ground = Over(w.map, w.blockers);
    let mut backs = Vec::new();
    let mut sent = Vec::new();
    for i in 0..tr.list.len() {
        if !tr.list[i].hit.alive() || tr.list[i].towed_by.is_some() {
            continue;
        }
        let all = others(tr, tr.list[i].d.id, w.fleet, w.tank.map(|t| (t, tank_rad)));
        if let Some(to) = goal_of(inf, tr, i, &posts, rc)
            && tr.list[i].goal.is_none_or(|g| g.distance(to) > rc.goal_move_m)
        {
            let t = &mut tr.list[i];
            if t.d.pos.distance(to) > t.d.rad {
                send(t, &inf.nav, w.c, &all, to, now);
                sent.push(i);
            } else {
                t.goal = Some(to);
            }
        }
        let def = tr.defs[tr.list[i].kind].clone();
        let slow = tr.arm.as_ref().map_or(1.0, |a| tr.list[i].hit.comps.speed_k(a, now));
        let hull = Hull { top: def.speed * slow, turn: def.turn, tracked: false };
        let t = &mut tr.list[i];
        // its turn to leave not come yet: it stands (js unitstep.js driveAlong, `departT`)
        let waiting = t.depart_t > now;
        if waiting {
            (t.d.vs, t.d.moving, t.d.stuck_t) = (0.0, false, 0.0);
        }
        let (ask, back) = if waiting { (Ask::None, None) } else { drive::drive_along(&ground, &r, &mut t.d, hull, &all, dt) };
        if let Some(id) = back {
            backs.push(id);
        }
        if let (Ask::Repath | Ask::RepathNear, Some(to)) = (&ask, t.goal) {
            let k = (t.d.id as f32 * 1.7 + now).sin();
            let to = if ask == Ask::RepathNear { to + Vec2::new(k, -k) * 0.75 } else { to };
            send(t, &inf.nav, w.c, &all, to, now);
            if ask == Ask::Repath {
                t.d.exact_t = r.exact_time;
            }
        }
        if t.aim.is_none() {
            t.turret_yaw = super::tank::turn_toward(t.turret_yaw, t.d.heading, def.turret * dt);
        }
        t.y = drive::ride_height(w.map, t.d.pos, t.d.heading, t.d.rad).unwrap_or(t.y);
        t.vy += (t.y - t.vy) * (dt * 12.0).min(1.0);
        let (mut p, mut ro) = (t.pitch, t.roll);
        drive::tilt(w.map, t.d.pos, t.d.heading, t.d.rad, &mut p, &mut ro, dt);
        (t.pitch, t.roll) = (p, ro);
    }
    for id in backs {
        if let Some(t) = tr.list.iter_mut().find(|t| t.d.id == id && t.d.back_t <= 0.0) {
            t.d.back_t = 0.6;
        }
    }
    // Sent off together: one after another, the shortest way first (js squads.js issueOrder, iteration 144).
    if sent.len() > 1 {
        let gap = crate::horde::rule(w.c, "vehicles", "veh_convoy_gap");
        let left = |t: &Transport| t.d.path.len().saturating_sub(t.d.pi);
        sent.sort_by_key(|&i| left(&tr.list[i]));
        for (k, &i) in sent.iter().enumerate() {
            let t = &mut tr.list[i];
            (t.depart_t, t.d.yield_t) = (now + k as f32 * gap, 0.0);
        }
    }
    // Hulls never sit inside one another: an overlapping transport eases off (the others stand firm).
    for i in 0..tr.list.len() {
        if !tr.list[i].hit.alive() || tr.list[i].towed_by.is_some() {
            continue;
        }
        let all = others(tr, tr.list[i].d.id, w.fleet, w.tank.map(|t| (t, tank_rad)));
        let a = &mut tr.list[i];
        for o in all.iter().filter(|o| o.id != a.d.id) {
            let dv = a.d.pos - o.pos;
            let d = dv.length();
            let ov = a.d.rad + o.rad - d;
            if ov <= 0.0 {
                continue;
            }
            let u = if d > 0.01 { dv / d } else { Vec2::new((a.d.id as f32).sin(), (a.d.id as f32).cos()) };
            let np = a.d.pos + u * (ov * 0.5).min(0.15);
            if drive::can_go(&ground, &r, a.d.pos, np) {
                a.d.pos = np;
            }
        }
    }
    // The men on foot out from under the hulls (one walking to a point clear of it is passing by).
    for q in inf.squads.iter_mut() {
        for x in q.soldiers.iter_mut().filter(|x| x.afoot()) {
            for t in tr.list.iter().filter(|t| t.hit.alive() || t.hit.wreck(now, tr.wreck_s)) {
                let dv = x.pos - t.d.pos;
                let rr = t.d.rad + 0.4;
                let d2 = dv.length_squared();
                if d2 >= rr * rr || d2 < 1e-4 || (x.dest.is_some_and(|w| w.distance_squared(t.d.pos) >= rr * rr) && !x.path.is_empty()) {
                    continue;
                }
                let d = d2.sqrt();
                x.pos += dv / d * (rr - d);
            }
        }
    }
}

/// Each frame: the orders asked for our vehicles given ([`give`]), their answers on the radio.
pub fn give_vehicles(cfg: Res<GameConfig>, mut asks: ResMut<VehTasks>, mut tr: ResMut<Transports>, inf: Option<Res<Infantry>>, mut battle: Option<ResMut<Battle>>) {
    let Some(inf) = inf else { return };
    for (id, cmd) in std::mem::take(&mut asks.0) {
        if let Some(line) = give(&mut tr, &inf, id, cmd, &cfg.infantry.orders) {
            let who = call_sign(&tr, &inf, id);
            if let Some(b) = battle.as_mut() {
                b.say(&who, &line);
            }
        }
    }
}

/// Each frame: the bays' and the rides' upkeep, on the radio.
pub fn keep_rides(cfg: Res<GameConfig>, time: Res<Time>, tr: Res<Transports>, inf: Option<ResMut<Infantry>>, mut battle: Option<ResMut<Battle>>, tanks: Query<&Tank>) {
    let Some(mut inf) = inf else { return };
    let alive = battle.as_ref().is_none_or(|b| b.tank_hp > 0.0);
    let tank = tanks.single().ok().filter(|_| alive).map(|t| TankAt { pos: t.pos, heading: t.heading, half: cfg.tank.half_length_m, gun: t.turret_yaw });
    for (who, line) in upkeep(&mut inf, &tr, tank, &cfg.infantry, &cfg.pathing, time.delta_secs()) {
        if let Some(b) = battle.as_mut() {
            b.say(&who, &line);
        }
    }
}

/// Each frame: each transport's gunner turns the gun on the nearest raider or Horde vehicle he sees within its reach
/// and fires as its squad's posture allows; the rounds land with the men's ([`Battle::carried`]). Its live hulls are
/// given to the raiders' fire ([`Battle::carriers`]).
pub fn fire_all(time: Res<Time>, cfg: Res<GameConfig>, mut tr: ResMut<Transports>, inf: Option<Res<Infantry>>, battle: Option<ResMut<Battle>>, mut dice: Local<u32>) {
    let (Some(inf), Some(mut b)) = (inf, battle) else { return };
    let dt = time.delta_secs();
    let c = &cfg.combat;
    let tr = &mut *tr;
    b.carriers = tr
        .list
        .iter()
        .filter(|t| t.hit.alive())
        .map(|t| HullMark { id: t.d.id, at: Vec3::new(t.d.pos.x, t.vy + tr.plates.get(t.kind).map_or(1.0, |p| p.height * 0.6), t.d.pos.y), moving: t.d.moving && t.d.vs.abs() > 0.5 })
        .collect();
    for t in tr.list.iter_mut().filter(|t| t.hit.alive()) {
        let def = &tr.defs[t.kind];
        t.cool -= dt;
        // (a faction's gun fires at will on the Horde, the faction's own business)
        let roe = match inf.squads.get(t.squad) {
            Some(q) => q.posture.roe(),
            None if t.faction.is_some() && def.range > 0.0 => Roe::Free,
            None => continue,
        };
        let from = Vec3::new(t.d.pos.x, t.vy + def.floor + 1.2, t.d.pos.y);
        // told to watch a sector, it fires only into it; told to attack a raider, on him first (its own orders)
        let sector = match t.order {
            Some(VehOrder::Move { sector, .. }) => sector,
            _ => None,
        };
        let told = match t.order {
            Some(VehOrder::Attack(f)) => Some(f),
            _ => None,
        };
        // the nearest raider on the field or Horde vehicle in reach and in sight
        let mut best: Option<(f32, Target, Vec3, bool, u8, bool)> = None;
        for (fs, fq) in inf.squads.iter().enumerate().filter(|(_, fq)| fq.side == Side::Raider) {
            for (fi, f) in fq.soldiers.iter().enumerate().filter(|(_, f)| f.on_field()) {
                let d = f.pos.distance(t.d.pos);
                let at = Vec3::new(f.pos.x, f.y + c.eye_m, f.pos.y);
                let first = told == Some((fs, fi));
                if b.veiled.contains(&(fs, fi)) {
                    continue;
                }
                let locked = best.is_some_and(|bb| told.is_some_and(|tf| bb.1 == Target::Man(tf.0, tf.1)));
                if d <= def.range && !locked && (first || sector.is_none_or(|s| s.holds(f.pos))) && (first || best.is_none_or(|bb| d < bb.0)) && sees(&inf.nav, from, at) {
                    let cover = inf.nav.cell_at(f.pos).map_or(0, |cell| inf.nav.cover_at(cell, Some((t.d.pos - f.pos).normalize_or_zero()), &cfg.pathing));
                    best = Some((d, Target::Man(fs, fi), at, f.moving(), cover, false));
                }
            }
        }
        let on_told = told.is_some() && matches!(best, Some((_, Target::Man(fs, fi), ..)) if told == Some((fs, fi)));
        for h in b.hulls.iter().filter(|_| !on_told) {
            let d = h.at.xz().distance(t.d.pos);
            if d <= def.range && sector.is_none_or(|s| s.holds(h.at.xz())) && best.is_none_or(|bb| d < bb.0) && sees(&inf.nav, from, h.at) {
                best = Some((d, Target::Hull(h.id), h.at, h.moving, 0, true));
            }
        }
        let allowed = on_told || match roe {
            Roe::Free => true,
            Roe::Return => b.attacked_within(t.squad, cfg.infantry.posture_memory_s),
            Roe::Hold => false,
        };
        let Some((d, target, at, t_moving, cover, vehicle)) = best.filter(|_| allowed) else {
            t.aim = None;
            continue;
        };
        t.aim = Some(at);
        let want = (at.x - t.d.pos.x).atan2(at.z - t.d.pos.y);
        t.turret_yaw = super::tank::turn_toward(t.turret_yaw, want, def.turret * dt);
        if t.cool > 0.0 || super::tank::ang_diff(t.turret_yaw, want).abs() > cfg.infantry.ride.aim_tol_deg.to_radians() {
            continue;
        }
        // S2: from above it aims better and fires over low cover
        let dh = from.y - at.y;
        let p = (hit_chance(c, def.acc, d, def.range, t.d.moving && t.d.vs.abs() > 0.5, t_moving, plunge(c, dh, cover), vehicle) * high_aim(c, dh)).min(1.0);
        let (k, j) = (super::hittable::next(&mut dice), super::hittable::next(&mut dice));
        t.cool = def.rate * (1.0 + c.rate_jitter * (2.0 * j - 1.0));
        b.carried.push(ForeignRound { from, to: at, target, hit: k < p, damage: def.damage, sup: cfg.ai.sup.mg, faction: t.faction.is_some() });
    }
}

/// Each frame: the raiders' rounds that hit a transport and the bursts near one go through its plates; a destroyed
/// one throws its riders off, hurt, burns and is a wreck.
#[allow(clippy::too_many_arguments)]
pub fn take_hits(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    mut tr: ResMut<Transports>,
    hulls: Option<ResMut<Hulls>>,
    battle: Option<ResMut<Battle>>,
    mission: Option<Res<Mission>>,
    content: Option<Res<Content>>,
    inf: Option<ResMut<Infantry>>,
    mut fx: Option<ResMut<Fx>>,
    (mut bursts, mut smalls): (MessageReader<Burst>, MessageReader<SmallHit>),
) {
    let bs: Vec<Burst> = bursts.read().copied().collect();
    let ss: Vec<SmallHit> = smalls.read().copied().filter(|s| (TRANSPORT_BASE..super::hittable::PROP_BASE).contains(&s.id)).collect();
    let (Some(mut hulls), Some(mut b), Some(c), Some(mut inf)) = (hulls, battle, content, inf) else { return };
    if tr.list.is_empty() {
        return;
    }
    let r = hulls.rules(&c);
    tr.arm = Some(r.clone());
    let cx = HitCtx { r: &r, gun: &cfg.gun, combat: &cfg.combat };
    let playing = mission.is_none_or(|m| m.outcome == Outcome::Playing);
    let (dt, now) = (time.delta_secs(), b.t);
    let tr = &mut *tr;
    let mut dead = Vec::new();
    for t in tr.list.iter_mut() {
        let Some(pl) = tr.plates.get(t.kind) else { continue };
        let body = Body { at: Vec3::new(t.d.pos.x, t.y, t.d.pos.y), heading: t.d.heading, turret_yaw: t.turret_yaw, rad: t.d.rad, plates: pl };
        let mut hits: Vec<HitIn> = bs.iter().map(|b| HitIn::Burst(*b)).collect();
        for s in ss.iter().filter(|s| s.id == t.hit.id) {
            hits.push(HitIn::Bullet { from: s.from, damage: s.damage, k: [hulls.roll(), hulls.roll(), hulls.roll()], pen: s.pen, cal: s.cal });
        }
        for h in &hits {
            let mut roll = || hulls.roll();
            if let Some(o) = hit_body(&cx, &mut t.hit, &body, h, now, &mut roll)
                && o.amt >= 0.5
            {
                println!("rustline trasporti: {} colpito ({:?} {:?}): -{:.0}, {:.0} pv", tr.defs[t.kind].id, o.dtype, o.face, o.amt, t.hit.hp.max(0.0));
            }
        }
        let at = Vec3::new(t.d.pos.x, t.y + 1.2, t.d.pos.y);
        if playing
            && t.hit.tick(&r, now, dt)
            && let Some(f) = fx.as_deref_mut()
        {
            f.fire_tick(&cfg.fx, at, 1);
        }
        if t.hit.settle(now) {
            t.d.path.clear();
            (t.d.moving, t.d.vs, t.aim) = (false, 0.0, None);
            // (a faction's is its own loss, told by who minds it)
            if t.faction.is_none() {
                dead.push((t.squad, t.d.id, tr.defs[t.kind].name.clone()));
            }
            if let Some(f) = fx.as_deref_mut() {
                f.blast(&cfg.fx, at, 2.0);
            }
        } else if t.hit.wreck(now, tr.wreck_s)
            && let Some(f) = fx.as_deref_mut()
        {
            f.fire_tick(&cfg.fx, at, 1);
        }
    }
    for (s, id, name) in dead {
        let squad = inf.squads.get(s).map_or_else(String::new, |q| q.name.clone());
        b.say(&squad, "Abbiamo perso il mezzo!");
        println!("rustline trasporti: {name} della {squad} distrutto");
        // its riders are thrown off, hurt (seat_all sets them down)
        for m in inf.squads.iter_mut().flat_map(|q| q.soldiers.iter_mut()).filter(|m| m.riding() == Some(id)) {
            m.hp -= cfg.infantry.ride.thrown_hurt;
        }
    }
}

/// Our transports: set down, driven, their guns and their hits; the tank's bay and the rides.
pub struct TransportPlugin;

impl Plugin for TransportPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<super::hittable::HittablePlugin>() {
            app.add_plugins(super::hittable::HittablePlugin);
        }
        // the set-downs, the bay and the orders as they come (in the pause too); the drive, the rides and the guns in
        // the fixed step, as the tank and the Horde's hulls, after the fight (it marks the transports for the
        // raiders' fire next step), before the rounds fly
        app.init_resource::<Transports>()
            .init_resource::<VehTasks>()
            .add_systems(Update, ((read_bay, spawn_asked, give_vehicles).chain().before(HitSet::Relay), take_hits.in_set(HitSet::Take)).run_if(resource_exists::<Infantry>))
            .add_systems(FixedUpdate, (drive_all, keep_rides, fire_all).chain().after(super::PlaySet::Combat).before(super::PlaySet::Shells).run_if(resource_exists::<Infantry>));
    }
}
