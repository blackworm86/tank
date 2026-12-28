//! The squads' orders beyond going somewhere (phase 6, slice 2): attack a raider, suppress him, fall back on the tank,
//! escort another squad, lie in ambush, a path of stops (Shift), a sector held where a bearing was dragged, a leg walked
//! without firing, an assault.
//!
//! The rules are the JS's at commit 35266ce (js/systems/squads.js `orderMove`, `orderAttack`, `orderSuppress`,
//! `orderAmbush`, `springAmbush`, `orderRetreat`, `retreatSpot`, `orderWatch`, `orderEscort`, `escortUpkeep`,
//! `squadUpkeep`, `issueOrder`; sectors.js `setSector`, `inSector`; unitstep.js the fire gates). The presentation layer
//! asks for an order with a [`TaskRequest`]; [`give`] sets it and walks the men; [`upkeep`] looks after it every
//! `order_tick_s`; the fight (combat.rs `aim`) reads the task to choose whom to fire on and whether to fire at all.

use bevy::prelude::*;

use super::{
    PlaySet,
    combat::{Battle, HullMark, Rules, sees},
    formation::{self, Formation, TankAt, TankFormation},
    garrison::{self, Buildings},
    infantry::{FireOnly, Infantry, InfantryCfg, MarkTo, OrderKind, OrderMark, RoleDef, Side, Squad},
    jobs::Power,
    pathing::PathCfg,
    order_table::{MarkKind, OrderRow},
    tank::Tank,
    transport,
};
use crate::{config::GameConfig, world::VoxelMap};

/// What a squad is about beyond its last move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Task {
    /// A plain move, or nothing.
    #[default]
    Free,
    /// Close in on raider (squad, man) and fire on him whatever the posture says (js `orderAttack`).
    Attack {
        /// The raider.
        foe: (usize, usize),
    },
    /// The engineer's charge (S5): to `at`, the charge set there (crate::systems::charges), then (`set`) back to
    /// `from` before it goes off.
    Charge {
        /// Where the charge goes.
        at: Vec2,
        /// Where it set out from.
        from: Vec2,
        /// Set: on the way back.
        set: bool,
    },
    /// The scout's recon: to the point without firing, then (`back`) back to `from`.
    Recon {
        /// Where it set out from.
        from: Vec2,
        /// On the way back.
        back: bool,
    },
    /// Keep him under fire, seen or not, from just within reach (js `orderSuppress`).
    Suppress {
        /// The raider.
        foe: (usize, usize),
    },
    /// Once in the sector, a steady fire on its arrow's tip, seen or not (js sectors.js `orderSuppArea`): a raider
    /// near the tip is everybody's target, with nobody there the rounds go blind round it.
    Area {
        /// The arrow's tip, metres.
        tip: Vec2,
    },
    /// At a run to the tank's far side, no firing on the way (js `orderRetreat`).
    Retreat,
    /// Keep behind squad `squad`'s first man (js `orderEscort`).
    Escort {
        /// The squad escorted.
        squad: usize,
    },
    /// In cover at the spot, unseen until a foe comes within `ambush_trigger` of its reach (js `orderAmbush`).
    Ambush {
        /// It has reached its spot (said once).
        set: bool,
        /// The fight second it sprang.
        sprung: Option<f32>,
    },
    /// Walking to the command tank to climb into its bay (js `orderBoard`, phase 6, slice 4; transport.rs).
    Board {
        /// Seconds on the way (it gives up after `order_walk_max`).
        walked_s: f32,
    },
    /// In the tank's bay (js order 'inside').
    Inside,
    /// Walking to transport `veh` to climb on, or on it (js `orderRide`; transport.rs).
    Ride {
        /// The transport's id.
        veh: u32,
        /// Seconds on the way.
        walked_s: f32,
        /// All who could are on (said once).
        done: bool,
    },
    /// Walking to building `b`'s door to go in (js order 'garrison'; garrison.rs).
    Garrison {
        /// The building.
        b: usize,
        /// Seconds on the way (it gives up after `order_walk_max`).
        walked_s: f32,
        /// The raider (squad, man) told to be hit from the windows (js `order.focus`, `fireFromBuilding`).
        focus: Option<(usize, usize)>,
    },
    /// Holding building `b` from its windows (js order 'garrisoned').
    Garrisoned {
        /// The building.
        b: usize,
        /// See `Garrison::focus`.
        focus: Option<(usize, usize)>,
    },
    /// Storming building `b` the enemy holds (js order 'storm', garrison.js `stormUpkeep`).
    Storm {
        /// The building.
        b: usize,
        /// To the door, waiting for the flashbang, in.
        phase: StormPhase,
        /// The fight second it was ordered (it is called off after `storm_time`), and the flashbang's.
        t0: f32,
        /// See `t0`.
        tf: f32,
    },
}

/// The phases of a storm (js `stormUpkeep`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StormPhase {
    /// To the door.
    Go,
    /// A flashbang thrown in: waiting for it.
    Wait,
    /// Through the door.
    In,
}

impl Task {
    /// The raider it fires on whatever the posture says: the one attacked or suppressed.
    pub fn foe(self) -> Option<(usize, usize)> {
        match self {
            Task::Attack { foe } | Task::Suppress { foe } => Some(foe),
            Task::Garrison { focus, .. } | Task::Garrisoned { focus, .. } => focus,
            _ => None,
        }
    }
}

/// A stop of a squad's path, after the move under way (Shift + right click).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// How to get there.
    pub kind: OrderKind,
    /// Where, metres.
    pub at: Vec2,
    /// Without firing on the way.
    pub quiet: bool,
}

/// A sector a squad holds once there (js sectors.js `setSector`): from `at`, `arc` radians wide round `face`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sector {
    /// Its apex, metres.
    pub at: Vec2,
    /// Its bearing (0 toward +z, as the tank).
    pub face: f32,
    /// Its width, radians.
    pub arc: f32,
    /// Its depth, metres (design/orders.md section 4): beyond it is out of the sector.
    pub depth: f32,
}

impl Sector {
    /// Whether `p` lies in it (js `inSector`, and within its depth).
    pub fn holds(&self, p: Vec2) -> bool {
        let d = p - self.at;
        if d.length() > self.depth {
            return false;
        }
        let diff = (d.x.atan2(d.y) - self.face + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        diff.abs() <= self.arc / 2.0
    }
}

/// A man's own order (design/soldati.md §5, «Un uomo solo»), given to him alone from his card ([`give_man`]): he goes
/// and acts, his mates keep the order they had; done, he walks back to them ([`Solo::Rejoin`]). While he has one his
/// squad's moves leave him be (its march, its stops, its bounds, its posts) and [`arrived`] does not wait for him; any
/// order to the squad, the menu's too, goes through [`clear`] and ends it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Solo {
    /// The scout's Ricognizione: to `at` at a run, half as easy to notice, without firing, then back
    /// ([`solo_upkeep`]); at an empty building `house` (its door `at`) in it instead, holding his fire ([`Solo::Watch`]).
    Recon {
        /// Where, metres.
        at: Vec2,
        /// The empty building he goes into, if the point was one.
        house: Option<usize>,
    },
    /// The scout's Ricognizione ended in an empty building `b`: in it (crate::systems::orders `watch_enter`), he holds
    /// his fire and looks out, till his squad's next order.
    Watch {
        /// The building.
        b: usize,
    },
    /// The anti-tank's Mine: to `at`, a hidden minefield laid there (crate::systems::jobs `lay_field`), then back.
    Mines {
        /// Where, metres.
        at: Vec2,
    },
    /// The engineer's charge: to `at`, his charge set there (crate::systems::charges), then back.
    Charge {
        /// Where, metres.
        at: Vec2,
    },
    /// The medic's Cura qui: to `at`, tending whoever is there till nobody near needs him or his bag is empty
    /// (crate::systems::jobs), then back.
    Heal {
        /// Where, metres.
        at: Vec2,
    },
    /// The machine gunner's Sopprimi il settore: from the sector's apex a steady fire on `tip`, seen or not, till the
    /// squad's next order.
    Area {
        /// The arrow's tip, metres.
        tip: Vec2,
        /// The sector he holds, as wide and deep as his role's.
        sector: Sector,
    },
    /// The anti-tank's rocket on the raiders' vehicle `veh`: closer till he sees it in reach, one rocket
    /// (crate::systems::jobs `at_fire`), then back; the vehicle gone, back.
    Rpg {
        /// The vehicle's id.
        veh: u32,
    },
    /// The sniper's anti-materiel shot on the raiders' vehicle `veh`: closer till he sees it in reach, one shot
    /// (crate::systems::jobs `amat_fire`), then back; the vehicle gone, back.
    AntiMat {
        /// The vehicle's id.
        veh: u32,
    },
    /// Done: walking back to his squad, `quiet` without firing on the way; there, his squad's man again.
    Rejoin {
        /// Without firing on the way.
        quiet: bool,
    },
}

impl Solo {
    /// What he fires at on it, read as a squad's order is (crate::systems::combat): the task, his sector, without firing
    /// on the move. The scout holds his fire on the way, there and back; the machine gunner fires on his sector's tip.
    pub fn fire(self) -> (Task, Option<Sector>, bool) {
        match self {
            Solo::Recon { .. } | Solo::Watch { .. } => (Task::Free, None, true),
            Solo::Rejoin { quiet } => (Task::Free, None, quiet),
            Solo::Area { tip, sector } => (Task::Area { tip }, Some(sector), false),
            Solo::Charge { .. } | Solo::Heal { .. } | Solo::Rpg { .. } | Solo::AntiMat { .. } | Solo::Mines { .. } => (Task::Free, None, false),
        }
    }
}

/// An order the presentation layer asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// Go to `at` as `kind`; with `face` the sector to hold there; `quiet` without firing on the way; `append` as the
    /// next stop of the path under way.
    Ground {
        /// How.
        kind: OrderKind,
        /// Where, metres.
        at: Vec2,
        /// The dragged bearing.
        face: Option<f32>,
        /// Without firing on the way.
        quiet: bool,
        /// A stop after the move under way.
        append: bool,
    },
    /// Attack raider (squad, man).
    Attack((usize, usize)),
    /// Suppress raider (squad, man).
    Suppress((usize, usize)),
    /// Fall back on the tank.
    Retreat,
    /// Escort that squad.
    Escort(usize),
    /// Hold the sector dragged from `at` toward `tip` and keep a steady fire on its tip, seen or not (js
    /// `orderSuppArea`, the sector menu's "Soppressione sul settore").
    SuppArea {
        /// The sector's apex, where the squad goes, metres.
        at: Vec2,
        /// The arrow's tip, metres.
        tip: Vec2,
        /// The bearing.
        face: f32,
    },
    /// Lie in ambush at `at`, facing `face` if dragged.
    Ambush {
        /// Where, metres.
        at: Vec2,
        /// The dragged bearing.
        face: Option<f32>,
    },
    /// Stop where they are.
    Hold,
    /// Follow the tank on post `j` of its formation `form`, which has `n` posts (js `assignPost`, phase 6, slice 3).
    Post {
        /// The post.
        j: usize,
        /// How many posts the formation has.
        n: usize,
        /// The tank's formation.
        form: Formation,
    },
    /// Climb into the command tank's bay (js `orderBoard`, phase 6, slice 4). Given by transport.rs.
    Board,
    /// Climb on transport `id` (js `orderRide`). Given by transport.rs.
    Ride(u32),
    /// Get off: down from the transports, out of the tank, out of a building (js `quickOut`, `unloadSquad`, the U
    /// key). Given by transport.rs and garrison.rs.
    Unload,
    /// Go into building `b` and hold it (js `orderGarrison`); dragged, the bearing of the side to hold. Given by
    /// garrison.rs.
    Garrison(usize, Option<f32>),
    /// Storm building `b` the enemy holds (js `orderStorm`). Given by garrison.rs.
    Storm(usize),
    /// "Seguimi": back in the tank's formation, on the posts round it (formation.rs `set_follow`).
    Follow,
    /// The sniper's "Copri il settore": into cover at `at`, firing only into the sector along `face`.
    Overwatch {
        /// Where, metres.
        at: Vec2,
        /// The dragged bearing.
        face: f32,
    },
    /// The scout's "Ricognizione": to `at` without firing, then back.
    Recon {
        /// Where, metres.
        at: Vec2,
    },
    /// The engineer's "Carica da demolizione": to `at`, a charge set there, then back.
    Charge {
        /// Where, metres.
        at: Vec2,
    },
    /// The anti-tank's "Mine" (design/soldati.md §5, his level 2): to `at`, a hidden minefield laid round it, then back;
    /// given to a squad, each of its anti-tank men ([`Solo::Mines`]).
    Mines {
        /// Where, metres.
        at: Vec2,
    },
    /// The medic's "Cura qui": to `at` into cover, the medic tending whoever is there.
    Heal {
        /// Where, metres.
        at: Vec2,
    },
    /// The medic's "Stimolanti" (his level 2): where they are, the squad ignores suppression a while ([`stims`]).
    Stims,
    /// The anti-tank's "Agguato ai mezzi": in ambush at `at`, firing only at vehicles in the sector along `face`.
    AmbushVehicles {
        /// Where, metres.
        at: Vec2,
        /// The dragged bearing.
        face: f32,
    },
    /// The anti-tank's RPG on the raiders' vehicle of this id (design/soldati.md §5): pressed on his card, besides the
    /// rocket he fires by himself at the nearest one ([`Solo::Rpg`]); given to a squad, each of its anti-tank men.
    Rpg(u32),
    /// The sniper's anti-materiel shot on the raiders' vehicle of this id (design/soldati.md §5, his level 1): given to
    /// one man, the shot is his alone ([`Solo::AntiMat`]); given to a squad, each of its snipers.
    AntiMat(u32),
}

impl Command {
    /// Its row in the orders' table (config/orders.toml, [`crate::systems::order_table::IDS`]).
    pub fn id(&self) -> &'static str {
        match *self {
            // no row of its own for a leg that holds its fire: it was "Vai senza sparare", now the furtiva pace and
            // "Non sparare" (design/percezione-informazione.md §4.2)
            Command::Ground { append: true, kind, .. } => match kind {
                OrderKind::Assault => "stop_assault",
                OrderKind::Cover => "stop_cover",
                OrderKind::Move => "stop_move",
            },
            Command::Ground { kind, face, .. } => match (kind, face) {
                (OrderKind::Assault, _) => "assault",
                (_, Some(_)) => "move_watch",
                (OrderKind::Move, None) => "stop_move",
                (OrderKind::Cover, None) => "move_cover",
            },
            Command::Attack(_) => "attack",
            Command::Suppress(_) => "suppress",
            Command::Retreat => "retreat",
            Command::Escort(_) => "escort",
            Command::SuppArea { .. } => "supp_area",
            Command::Ambush { .. } => "ambush",
            Command::Hold => "hold",
            Command::Post { .. } => "post",
            Command::Board => "board",
            Command::Ride(_) => "ride",
            Command::Unload => "get_off",
            Command::Garrison(_, None) => "enter",
            Command::Garrison(_, Some(_)) => "enter_watch",
            Command::Storm(_) => "storm",
            Command::Follow => "follow",
            Command::Overwatch { .. } => "overwatch",
            Command::Recon { .. } => "recon",
            Command::Charge { .. } => "charge",
            Command::Mines { .. } => "mines",
            Command::Heal { .. } => "heal",
            Command::Stims => "stims",
            Command::AmbushVehicles { .. } => "ambush_vehicles",
            Command::Rpg(_) => "rpg",
            Command::AntiMat(_) => "anti_mat",
        }
    }
}

/// What an order may need beside the squads: the tank (position, heading, half length; and as the formation reads it,
/// when it is alive), our transports, the buildings and the map, the game's values, the fight's clock. The lines said
/// on the radio besides the squad's answer land in `radio`.
#[derive(Default)]
pub struct Field<'a> {
    /// The tank's position, heading and half length.
    pub tank: Option<(Vec2, f32, f32)>,
    /// The tank alive, as the formation reads it.
    pub at: Option<TankAt>,
    /// Our transports.
    pub tr: Option<&'a transport::Transports>,
    /// The buildings.
    pub bl: Option<&'a mut Buildings>,
    /// The map.
    pub map: Option<&'a VoxelMap>,
    /// The game's values (going into a building, storming it, firing from it).
    pub cfg: Option<&'a GameConfig>,
    /// The fight's clock, seconds.
    pub now: f32,
    /// The lines said on the radio (who, what), the squad's answer last.
    pub radio: Vec<(String, String)>,
}

impl Field<'_> {
    /// Only the tank: what the squad orders need.
    pub fn tank(tank: Option<(Vec2, f32, f32)>) -> Self {
        Self { tank, ..Self::default() }
    }
}

/// An order for a squad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TaskRequest {
    /// Index of the squad.
    pub squad: usize,
    /// What.
    pub cmd: Command,
}

/// The orders waiting to be given (written by the presentation layer, given in `Update`).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct SquadTasks(pub Vec<TaskRequest>);

/// An order for one man alone: a power pressed on his card (design/soldati.md §5, «Un uomo solo»; [`give_man`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ManTask {
    /// Index of his squad.
    pub squad: usize,
    /// His index in it.
    pub man: usize,
    /// What (crate::presentation::squad_view::command for the power's row of config/orders.toml).
    pub cmd: Command,
}

/// The men's own orders waiting to be given (written by the cards, given in `Update` after the squads').
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct ManTasks(pub Vec<ManTask>);

/// The squad of ours whose man has a power waiting for its point, or just given it (written by the cards each frame):
/// it decides nothing by itself meanwhile ([`garrison::sense`]).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct PowerWaits(pub Option<usize>);

/// Whether man `m` is on an order of his own from the player ([`Solo`]); done with it, on his way back, he is not.
pub fn on_order(m: &super::infantry::Soldier) -> bool {
    m.alive() && m.solo.is_some_and(|o| !matches!(o, Solo::Rejoin { .. }))
}

/// Whether every living man of the squad is at his spot (one on an order of his own, [`Solo`], is not waited for).
pub fn arrived(sq: &Squad) -> bool {
    sq.soldiers.iter().filter(|m| m.alive() && m.solo.is_none()).all(|m| !m.moving())
}

/// Whether the squad lies in ambush, set and not sprung (js `lurking`): the raiders see it only within
/// `ambush_reveal_m`, and it holds its fire.
pub fn lurking(sq: &Squad) -> bool {
    matches!(sq.task, Task::Ambush { set: true, sprung: None })
}

/// The radio name of raider `foe`'s role, lower case.
fn foe_name(inf: &Infantry, roles: &[RoleDef], foe: (usize, usize)) -> String {
    let role = inf.squads.get(foe.0).and_then(|q| q.soldiers.get(foe.1)).map_or(0, |m| m.role);
    roles.get(role).map_or_else(|| "il nemico".to_string(), |r| r.name.to_lowercase())
}

/// Where squad `s` falls back to (js `retreatSpot`): `retreat_off_m` off the tank's hull, `tank` being its position,
/// heading and half length, on the side away from the raiders within `retreat_foes_m` of the squad, or behind it.
pub fn retreat_spot(inf: &Infantry, s: usize, cfg: &InfantryCfg, tank: (Vec2, f32, f32)) -> Vec2 {
    let (tp, heading, half) = tank;
    let men: Vec<Vec2> = inf.squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
    let c = men.iter().copied().sum::<Vec2>() / men.len().max(1) as f32;
    let foes: Vec<Vec2> = inf
        .squads
        .iter()
        .filter(|q| q.side == Side::Raider)
        .flat_map(|q| q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos))
        .filter(|p| p.distance(c) < cfg.retreat_foes_m)
        .collect();
    let ahead = Vec2::new(heading.sin(), heading.cos());
    let f = if foes.is_empty() { tp + ahead } else { foes.iter().copied().sum::<Vec2>() / foes.len() as f32 };
    tp + (tp - f).normalize_or(-ahead) * (half + cfg.retreat_off_m)
}

/// The one place an order wipes what squad `s` was doing (every order goes through it: [`give`], going into a
/// building, the recon): its task, its stops, its sector, its last order and the walk without firing, its bounds,
/// each man's way and spot, a man's order of his own ([`Solo`]: the squad's new order is his too); and
/// [`Squad::orders_n`] moves on, so what remembers an order of the squad (the recon, the soldiers' sense,
/// crate::systems::tactics) drops it. "Seguimi" is the caller's (formation::set_follow).
pub fn clear(inf: &mut Infantry, s: usize) {
    let Some(q) = inf.squads.get_mut(s) else { return };
    (q.task, q.sector, q.order, q.quiet_leg, q.tick, q.bounding, q.mark, q.only, q.area) = (Task::Free, None, None, false, 0.0, false, None, FireOnly::Any, None);
    q.stops.clear();
    q.orders_n = q.orders_n.wrapping_add(1);
    for m in q.soldiers.iter_mut().filter(|m| m.alive()) {
        m.drop_way();
        m.solo = None;
    }
}

/// The sector order `id` holds for squad `s` (design/orders.md section 4): the width (radians) and depth (metres) of its
/// living men's narrowest role in the orders' table, else the order's row's own.
pub fn squad_sector(inf: &Infantry, s: usize, r: &Rules, id: &str) -> (f32, f32) {
    let t = &r.inf.orders;
    let roles = inf.squads.get(s).into_iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.alive()).filter_map(|m| r.roles.get(m.role)).map(|d| d.id.as_str());
    t.sector_for(t.row(id), roles)
}

/// The mark order `cmd` leaves on the ground, as its row `row` says (design/orders.md section 1): its point, the arrow
/// to whom it is about, or its sector of the row's width and depth; `centre` is the building's centre for an order on
/// one. None for an order that leaves none.
/// `sector` is the squad's width and depth for a sector ([`squad_sector`]).
pub fn mark_of(cmd: Command, row: &OrderRow, centre: Option<Vec2>, sector: (f32, f32)) -> Option<OrderMark> {
    let (at, face) = match cmd {
        Command::Ground { at, face, .. } | Command::Ambush { at, face } => (Some(at), face),
        Command::SuppArea { at, face, .. } | Command::Overwatch { at, face } | Command::AmbushVehicles { at, face } => (Some(at), Some(face)),
        Command::Recon { at } | Command::Heal { at } | Command::Charge { at } | Command::Mines { at } => (Some(at), None),
        Command::Garrison(_, face) => (centre, face),
        Command::Storm(_) => (centre, None),
        _ => (None, None),
    };
    match (row.mark, cmd) {
        (MarkKind::Point, _) => at.map(OrderMark::Point),
        (MarkKind::Sector, _) => match (at, face) {
            (Some(at), Some(face)) => Some(OrderMark::Sector { at, face, arc: sector.0, depth: sector.1 }),
            (at, _) => at.map(OrderMark::Point),
        },
        (MarkKind::Arrow, Command::Attack(foe) | Command::Suppress(foe)) => Some(OrderMark::Arrow(MarkTo::Foe(foe))),
        (MarkKind::Arrow, Command::Escort(o)) => Some(OrderMark::Arrow(MarkTo::Squad(o))),
        _ => None,
    }
}

/// The medic's Stimolanti for squad `s` (design/soldati.md §5): one of its men with the power (the medic at his
/// level 2) and none given within `stims_cd_s`: every living man has no suppression for `stims_s`, and loses
/// `stims_after` morale when it wears off (combat.rs `nerves`). None without the power; the wait on the radio while
/// they are not ready.
pub fn stims(inf: &mut Infantry, s: usize, mc: &crate::systems::ai::MoraleCfg) -> Option<String> {
    let q = inf.squads.get_mut(s)?;
    if !q.soldiers.iter().any(|m| m.alive() && m.job.has(crate::systems::jobs::Power::Stims)) {
        return None;
    }
    let wait = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.stims_cd).fold(0.0, f32::max);
    if wait > 0.0 {
        return Some(format!("Stimolanti non ancora pronti: {} s.", wait.ceil() as i32));
    }
    for m in q.soldiers.iter_mut().filter(|m| m.alive()) {
        (m.stims, m.stims_cd, m.sup) = (mc.stims_s, mc.stims_cd_s, 0.0);
    }
    Some("Stimolanti! Teniamo duro.".into())
}

/// Whether squad `s` takes orders: ours, not a ward, someone alive, and with a role the order's row admits (the
/// orders' table, `r.inf.orders`).
fn takes(inf: &Infantry, s: usize, cmd: Command, r: &Rules) -> bool {
    let Some(q) = inf.squads.get(s).filter(|q| q.side == Side::Player && !q.ward && q.soldiers.iter().any(|m| m.alive())) else { return false };
    let roles = q.soldiers.iter().filter(|m| m.alive()).filter_map(|m| r.roles.get(m.role)).map(|d| d.id.as_str());
    r.inf.orders.row(cmd.id()).for_roles(roles)
}

/// Gives order `cmd` to squad `s`: the one place an order is applied (design/orders.md; js `issueOrder` for one
/// squad). Out of a building first unless going into one or holding; into a building or storming it; on and off the
/// vehicles; "Seguimi"; the rest the squad's own ([`squad_order`]): the task, the men's ways, the stops, the sector.
/// What the order needs beside the squads is in `f`; the lines said land in `f.radio`. Returns the squad's answer.
pub fn give(inf: &mut Infantry, s: usize, cmd: Command, r: &Rules, f: &mut Field) -> Option<String> {
    if !takes(inf, s, cmd, r) {
        return None;
    }
    let name = inf.squads[s].name.clone();
    let said = |f: &mut Field, line: Option<String>| -> Option<String> {
        if let Some(l) = &line {
            f.radio.push((name.clone(), l.clone()));
        }
        line
    };
    // The anti-tank's rocket, the sniper's anti-materiel shot on a vehicle: each of its men of that trade as from his
    // own card; the squad's order goes on.
    if let Command::Rpg(_) | Command::AntiMat(_) | Command::Mines { .. } = cmd {
        let mut line = None;
        for j in 0..inf.squads[s].soldiers.len() {
            if let Some(l) = give_man(inf, (s, j), cmd, r, f) {
                line.get_or_insert(l);
            }
        }
        return line;
    }
    // The medic's Stimolanti: on the squad where it stands, in a building or not; its order goes on.
    if cmd == Command::Stims {
        let line = stims(inf, s, &r.ai.morale);
        return said(f, line);
    }
    // An attack given to a squad inside a building: hit him from the windows when one of them can (js
    // `fireFromBuilding`).
    if let (Command::Attack(foe), Some(bl), Some(cfg)) = (cmd, f.bl.as_deref_mut(), f.cfg)
        && let Some(line) = garrison::fire_from_building(inf, bl, cfg, s, foe)
    {
        formation::set_follow(inf, s, false);
        return said(f, Some(line));
    }
    // "Sopprimi settore" and "Copri settore" given to a squad inside a building: they stay in and hold that side from
    // the windows, suppressing the arrow's tip or firing only into the sector (the director, 2026-12-07).
    if let Command::SuppArea { face, .. } | Command::Overwatch { face, .. } = cmd
        && f.bl.is_some()
        && let Some(b) = inf.squads[s].soldiers.iter().filter(|m| m.alive()).find_map(|m| m.held.map(|h| h.b))
    {
        give(inf, s, Command::Garrison(b, Some(face)), r, f)?;
        let q = &mut inf.squads[s];
        let line = match cmd {
            Command::SuppArea { tip, .. } => {
                q.area = Some(tip);
                "Ricevuto: fuoco di soppressione sul settore dalle finestre."
            }
            _ => {
                q.only = FireOnly::Sector;
                "Copriamo il settore dalle finestre: tiriamo solo lì."
            }
        };
        let sector = squad_sector(inf, s, r, cmd.id());
        let row = r.inf.orders.row(cmd.id());
        let centre = inf.squads[s].sector.map(|w| w.at);
        inf.squads[s].mark = mark_of(cmd, row, None, sector).map(|m| match (m, centre) {
            (OrderMark::Sector { face, arc, depth, .. }, Some(at)) => OrderMark::Sector { at, face, arc, depth },
            (m, _) => m,
        });
        if let Some(radio) = f.radio.last_mut() {
            radio.1 = line.into();
        }
        return Some(line.into());
    }
    // Any order but going into a building or holding brings them out of the one they hold first (js `leaveBuilding`
    // in the orders, `orderHold` keeps them in); "Esci dall'edificio" is Unload's.
    if let Some(bl) = f.bl.as_deref_mut()
        && !matches!(cmd, Command::Garrison(..) | Command::Hold)
        && garrison::leave(inf, bl, r.pc, r.inf, s) > 0
    {
        said(f, Some("Usciamo!".into()));
    }
    // the scout's Ricognizione on an empty building (design/soldati.md §5): in, and the squad holds its fire there
    if let (Command::Recon { at }, Some(bl), Some(map), Some(cfg)) = (cmd, f.bl.as_deref_mut(), f.map, f.cfg)
        && let Some(b) = bl.at(at).filter(|&b| garrison::foes_in(inf, bl, b, Side::Player) == 0)
        && garrison::order_garrison(inf, bl, map, cfg, s, b).is_some()
    {
        inf.squads[s].posture = super::infantry::Posture::Hold;
        return said(f, Some("Edificio vuoto: entriamo e osserviamo, senza sparare.".into()));
    }
    if let (Command::Garrison(..) | Command::Storm(_), Some(bl), Some(map), Some(cfg)) = (cmd, f.bl.as_deref_mut(), f.map, f.cfg) {
        // going in or storming wipes the old order first, as every order does
        formation::set_follow(inf, s, false);
        clear(inf, s);
        let centre = match cmd {
            Command::Garrison(b, _) | Command::Storm(b) => bl.list.get(b).map(garrison::Bld::centre),
            _ => None,
        };
        let line = match cmd {
            Command::Garrison(b, face) => garrison::order_garrison_facing(inf, bl, map, cfg, s, b, face),
            Command::Storm(b) => garrison::order_storm(inf, bl, cfg, s, b, f.now),
            _ => None,
        };
        if line.is_some() {
            let sector = squad_sector(inf, s, r, cmd.id());
            inf.squads[s].mark = mark_of(cmd, r.inf.orders.row(cmd.id()), centre, sector);
        }
        return said(f, line);
    }
    let none = transport::Transports::default();
    let tr = f.tr.unwrap_or(&none);
    let (ic, pc) = (r.inf, r.pc);
    let lines = match cmd {
        Command::Board => {
            let mut l = transport::before_order(inf, tr, s, None, ic, pc);
            l.extend(transport::board(inf, s, tr.bay));
            l
        }
        Command::Ride(id) => transport::order_ride(inf, tr, s, id, f.at, ic, pc),
        Command::Unload => transport::get_off(inf, tr, s, f.at, ic, pc),
        _ => transport::before_order(inf, tr, s, f.at, ic, pc),
    };
    f.radio.extend(lines);
    if matches!(cmd, Command::Board | Command::Ride(_) | Command::Unload) {
        // getting on or off ends "Seguimi" and nothing else (the vehicles' own rules keep the rest)
        formation::set_follow(inf, s, false);
        return f.radio.last().map(|l| l.1.clone());
    }
    let held = inf.squads[s].soldiers.iter().find_map(|m| m.held.filter(|_| m.alive()).map(|h| h.b));
    let line = squad_order(inf, s, cmd, r, f.tank);
    // its mark on the ground while it lasts (a stop on the path keeps the order's own)
    if line.is_some() && !matches!(cmd, Command::Ground { append: true, .. }) {
        let sector = squad_sector(inf, s, r, cmd.id());
        inf.squads[s].mark = mark_of(cmd, r.inf.orders.row(cmd.id()), None, sector);
    }
    // "Fermi qui" inside a building: they hold it still.
    if let (Command::Hold, Some(b)) = (cmd, held) {
        inf.squads[s].task = Task::Garrisoned { b, focus: None };
    }
    said(f, line)
}

/// The squad's own part of an order (js `issueOrder` for one squad): the task, the men's ways, the stops, the sector.
/// `tank` is the tank's position, heading and half length. Returns the squad's answer on the radio.
fn squad_order(inf: &mut Infantry, s: usize, cmd: Command, r: &Rules, tank: Option<(Vec2, f32, f32)>) -> Option<String> {
    let (cfg, pc) = (r.inf, r.pc);
    // "Seguimi": the old order wiped, back on the posts round the tank.
    if cmd == Command::Follow {
        clear(inf, s);
        formation::set_follow(inf, s, true);
        return Some("Ricevuto, vi seguiamo.".into());
    }
    // Seguimi on a post: the others following keep the posts they hold (js assignPost).
    if let Command::Post { j, n, form } = cmd {
        for (o, oj, _) in formation::escort_assign(inf, n) {
            if o != s && inf.squads[o].post.is_none() {
                inf.squads[o].post = Some(oj);
            }
        }
        clear(inf, s);
        formation::set_follow(inf, s, true);
        let q = &mut inf.squads[s];
        (q.post, q.esc) = (Some(j % n.max(1)), None);
        return Some(format!("Ricevuto, scorta {}.", formation::post_name(j, form)));
    }
    // Any other order ends "Seguimi".
    formation::set_follow(inf, s, false);
    // Appended to a path under way: a stop, and nothing else changes.
    if let Command::Ground { kind, at, quiet, append: true, .. } = cmd {
        let q = &mut inf.squads[s];
        if !arrived(q) || !q.stops.is_empty() {
            q.stops.push_back(Stop { kind, at, quiet });
            return Some(format!("Tappa {} aggiunta al percorso.", q.stops.len() + 1));
        }
    }
    clear(inf, s);
    // a sector as wide and deep as the squad's narrowest role says (design/orders.md section 4)
    let (arc, depth) = squad_sector(inf, s, r, cmd.id());
    let ground = |inf: &mut Infantry, kind: OrderKind, at: Vec2, face: Option<f32>| {
        let n = inf.order_on_grid(s, kind, at, face.map(|f| Vec2::new(f.sin(), f.cos())), cfg, pc);
        inf.squads[s].sector = face.map(|face| Sector { at, face, arc, depth });
        n
    };
    let line = match cmd {
        Command::Ground { kind, at, face, quiet, .. } => {
            let n = ground(inf, kind, at, face);
            inf.squads[s].quiet_leg = quiet;
            match kind {
                OrderKind::Assault => "Avanziamo all'attacco!".to_string(),
                OrderKind::Cover if n > 0 => "Ricevuto, prendiamo copertura.".into(),
                OrderKind::Cover => "Nessuna copertura lì, ci andiamo comunque.".into(),
                OrderKind::Move if face.is_some() => "Sorvegliamo il settore: spariamo a chi ci entra.".into(),
                OrderKind::Move => "Ricevuto, in movimento.".into(),
            }
        }
        Command::Attack(foe) => {
            inf.squads[s].task = Task::Attack { foe };
            format!("Bersaglio ricevuto: {}.", foe_name(inf, r.roles, foe))
        }
        Command::Suppress(foe) => {
            inf.squads[s].task = Task::Suppress { foe };
            format!("Fuoco di soppressione su {}!", foe_name(inf, r.roles, foe))
        }
        Command::Retreat => {
            let at = retreat_spot(inf, s, cfg, tank?);
            inf.order_on_grid(s, OrderKind::Move, at, None, cfg, pc);
            inf.squads[s].task = Task::Retreat;
            inf.squads[s].quiet_leg = true;
            "Ripieghiamo sul carro!".into()
        }
        Command::Escort(other) => {
            if other == s || !inf.squads.get(other).is_some_and(|q| q.side == Side::Player) {
                return None;
            }
            inf.squads[s].task = Task::Escort { squad: other };
            format!("Ricevuto, scortiamo {}.", inf.squads[other].name)
        }
        Command::SuppArea { at, tip, face } => {
            ground(inf, OrderKind::Cover, at, Some(face));
            inf.squads[s].task = Task::Area { tip };
            "Ricevuto: fuoco di soppressione sul settore.".into()
        }
        Command::Ambush { at, face } => {
            ground(inf, OrderKind::Cover, at, face);
            inf.squads[s].task = Task::Ambush { set: false, sprung: None };
            "Ricevuto: ci appostiamo e aspettiamo.".into()
        }
        // they stand where they are: `clear` dropped every man's way and spot
        Command::Hold => "Teniamo la posizione.".into(),
        Command::Overwatch { at, face } => {
            ground(inf, OrderKind::Cover, at, Some(face));
            inf.squads[s].only = FireOnly::Sector;
            "Copriamo il settore: tiriamo solo lì.".into()
        }
        Command::Recon { at } => {
            let men: Vec<Vec2> = inf.squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
            let from = men.iter().copied().sum::<Vec2>() / men.len().max(1) as f32;
            ground(inf, OrderKind::Move, at, None);
            inf.squads[s].quiet_leg = true;
            inf.squads[s].task = Task::Recon { from, back: false };
            "In ricognizione, in silenzio.".into()
        }
        Command::Charge { at } => {
            let men: Vec<Vec2> = inf.squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
            let from = men.iter().copied().sum::<Vec2>() / men.len().max(1) as f32;
            ground(inf, OrderKind::Move, at, None);
            inf.squads[s].task = Task::Charge { at, from, set: false };
            "Andiamo a piazzare la carica.".into()
        }
        Command::Heal { at } => {
            ground(inf, OrderKind::Cover, at, None);
            "Arriviamo: curiamo chi è lì.".into()
        }
        Command::AmbushVehicles { at, face } => {
            ground(inf, OrderKind::Cover, at, Some(face));
            inf.squads[s].task = Task::Ambush { set: false, sprung: None };
            inf.squads[s].only = FireOnly::Vehicles;
            "Agguato ai mezzi: spariamo solo ai veicoli.".into()
        }
        Command::Post { .. } | Command::Board | Command::Ride(_) | Command::Unload | Command::Garrison(..) | Command::Storm(_) | Command::Follow | Command::Stims | Command::Rpg(_) | Command::AntiMat(_) | Command::Mines { .. } => return None,
    };
    Some(line)
}

/// The power order `cmd` asks of the man it is given to alone ([`give_man`]): the scout's Ricognizione, the engineer's
/// charge, the medic's Cura qui and Stimolanti, the machine gunner's suppressed sector, the anti-tank's rocket, the
/// storm. None for an order that is only the squad's.
pub fn power_of(cmd: Command) -> Option<Power> {
    Some(match cmd {
        Command::Recon { .. } => Power::Recon,
        Command::Charge { .. } => Power::Satchel,
        Command::Heal { .. } => Power::Heal,
        Command::Stims => Power::Stims,
        Command::SuppArea { .. } => Power::Suppress,
        Command::Rpg(_) => Power::Rpg,
        Command::AntiMat(_) => Power::AntiMat,
        Command::Mines { .. } => Power::Mines,
        Command::Storm(_) => Power::Storm,
        _ => return None,
    })
}

/// Why squad `q` keeps its men, so none of them takes an order of his own ([`give_man`]): it is getting on a vehicle,
/// aboard, or on its way into a building; `None`: each may.
pub fn keeps_men(q: &Squad) -> Option<&'static str> {
    match q.task {
        Task::Board { .. } | Task::Ride { done: false, .. } => Some("la squadra sta salendo a bordo"),
        Task::Inside => Some("la squadra è a bordo"),
        Task::Garrison { .. } | Task::Storm { .. } => Some("la squadra sta entrando in un edificio"),
        _ => None,
    }
}

/// Gives order `cmd` to man `j` of squad `s` alone (design/soldati.md §5, «Un uomo solo»: a power pressed on his
/// card): he goes and acts ([`Solo`]), his mates keep the order they had; done, he walks back to them. Today's checks
/// hold: ours and not a ward, alive and on his feet, his role one the order's row admits and his level the one that
/// opened the power, his squad not getting on a vehicle or into a building; the Stimolanti's wait ([`stims`], every
/// living man of his squad as from the squad's menu); the radio is the caller's, as for a squad's order. Out of the
/// building he holds first (`f.bl`). The storm alone is refused: one man at the door does not take a building held by
/// two (the close quarters of today, design/soldati.md §5). Returns his answer, said on the radio (`f.radio`).
pub fn give_man(inf: &mut Infantry, (s, j): (usize, usize), cmd: Command, r: &Rules, f: &mut Field) -> Option<String> {
    let p = power_of(cmd)?;
    let q = inf.squads.get(s).filter(|q| q.side == Side::Player && !q.ward)?;
    let m = q.soldiers.get(j).filter(|m| m.afoot())?;
    let role = r.roles.get(m.role)?;
    // a super specialist answers as the trades he joins too (design/ratti-nuove-unita.md §2)
    let roles = std::iter::once(role.id.as_str()).chain(role.joins.iter().map(String::as_str));
    if !r.inf.orders.row(cmd.id()).for_roles(roles) || !m.job.has(p) {
        return None;
    }
    // getting into the bay, onto a transport, into a building or storming one, the squad keeps him
    if keeps_men(q).is_some() {
        return None;
    }
    let name = q.name.clone();
    let sector = r.inf.orders.sector_for(r.inf.orders.row(cmd.id()), std::iter::once(role.id.as_str()).chain(role.joins.iter().map(String::as_str)));
    let held = m.held.is_some();
    let (solo, to, line) = match cmd {
        Command::Storm(_) => (None, None, "Da solo non entro: l'assalto è della squadra.".to_string()),
        Command::Stims => (None, None, stims(inf, s, &r.ai.morale)?),
        Command::Recon { at } => {
            // an empty building at the point: to its door, and in (design/soldati.md §5)
            match f.bl.as_deref().and_then(|bl| bl.at(at).filter(|&b| garrison::foes_in(inf, bl, b, Side::Player) == 0).map(|b| (b, bl.list[b].out))) {
                Some((b, door)) => (Some(Solo::Recon { at: door, house: Some(b) }), Some(door), "In ricognizione all'edificio, in silenzio.".into()),
                None => (Some(Solo::Recon { at, house: None }), Some(at), "In ricognizione, in silenzio.".into()),
            }
        }
        Command::Mines { at } => (Some(Solo::Mines { at }), Some(at), "Vado a minare il punto.".into()),
        Command::Charge { at } => (Some(Solo::Charge { at }), Some(at), "Vado a piazzare la carica.".into()),
        Command::Heal { at } => (Some(Solo::Heal { at }), Some(at), "Arrivo: curo chi è lì.".into()),
        Command::SuppArea { at, tip, face } => (Some(Solo::Area { tip, sector: Sector { at, face, arc: sector.0, depth: sector.1 } }), Some(at), "Fuoco di soppressione sul settore.".into()),
        Command::Rpg(veh) => (Some(Solo::Rpg { veh }), None, "Razzo sul mezzo!".into()),
        Command::AntiMat(veh) => (Some(Solo::AntiMat { veh }), None, "Colpo antimateriale sul mezzo.".into()),
        _ => return None,
    };
    if let Some(solo) = solo {
        // out of the building he holds, alone (garrison::exit), as the squad's order brings the squad out
        if held {
            let bl = f.bl.as_deref_mut()?;
            garrison::exit(inf, bl, r.pc, r.inf, (s, j), 0);
        }
        let Infantry { squads, nav, .. } = &mut *inf;
        let m = &mut squads[s].soldiers[j];
        m.drop_way();
        m.solo = Some(solo);
        if let Some(at) = to {
            m.go_to(nav, r.pc, at);
        }
    }
    f.radio.push((name, line.clone()));
    Some(line)
}

/// Man `(s, j)`, done with his own order, walks back to his squad ([`Solo::Rejoin`], `quiet` without firing on the
/// way): to a free spot by the middle of its living men on their feet with no order of their own. With none of them he
/// stays where he is, his order over.
pub fn send_back(inf: &mut Infantry, (s, j): (usize, usize), quiet: bool, ic: &InfantryCfg, pc: &PathCfg) {
    let Some(q) = inf.squads.get(s) else { return };
    let mates: Vec<Vec2> = q.soldiers.iter().enumerate().filter(|(k, m)| *k != j && m.afoot() && m.solo.is_none()).map(|(_, m)| m.pos).collect();
    let Infantry { squads, nav, .. } = &mut *inf;
    let Some(m) = squads.get_mut(s).and_then(|q| q.soldiers.get_mut(j)) else { return };
    m.drop_way();
    if mates.is_empty() {
        m.solo = None;
        return;
    }
    let c = mates.iter().copied().sum::<Vec2>() / mates.len() as f32;
    let to = super::infantry::claim_spot(nav, pc, c, &mates, ic).unwrap_or(c);
    m.solo = Some(Solo::Rejoin { quiet });
    m.go_to(nav, pc, to);
}

/// Each fixed step, our men on their own orders ([`Solo`]): the scout there turns back; the anti-tank closes on his
/// vehicle till he sees it within his reach and stands to fire (the rocket is crate::systems::jobs's), the vehicle gone
/// he comes back; one back by his squad is its man again, one fallen or aboard has no order. The charge and the medic's
/// tending end in crate::systems::charges and crate::systems::jobs. `hulls`: the raiders' vehicles. The radio's lines.
pub fn solo_upkeep(inf: &mut Infantry, r: &Rules, hulls: &[HullMark]) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    for s in 0..inf.squads.len() {
        if inf.squads[s].side != Side::Player {
            continue;
        }
        for j in 0..inf.squads[s].soldiers.len() {
            let m = &inf.squads[s].soldiers[j];
            let Some(o) = m.solo else { continue };
            if !m.afoot() {
                inf.squads[s].soldiers[j].solo = None;
                continue;
            }
            let name = inf.squads[s].name.clone();
            match o {
                Solo::Recon { house: Some(b), .. } if !m.moving() => {
                    inf.squads[s].soldiers[j].solo = Some(Solo::Watch { b });
                    lines.push((name, "Edificio vuoto: entro e osservo, senza sparare.".into()));
                }
                Solo::Recon { .. } if !m.moving() => {
                    send_back(inf, (s, j), true, r.inf, r.pc);
                    lines.push((name, "Ricognizione fatta: rientro.".into()));
                }
                Solo::Rejoin { .. } if !m.moving() => inf.squads[s].soldiers[j].solo = None,
                Solo::Rpg { veh } | Solo::AntiMat { veh } => {
                    let Some(h) = hulls.iter().find(|h| h.id == veh) else {
                        send_back(inf, (s, j), false, r.inf, r.pc);
                        lines.push((name, "Il mezzo non c'è più: rientro.".into()));
                        continue;
                    };
                    let reach = r.roles.get(m.role).map_or(0.0, |d| d.range_m) * r.inf.attack_reach_k.min(1.0);
                    let eye = Vec3::new(m.pos.x, m.y + r.combat.eye_m, m.pos.y);
                    let Infantry { squads, nav, .. } = &mut *inf;
                    let m = &mut squads[s].soldiers[j];
                    if m.pos.distance(h.at.xz()) <= reach && sees(nav, eye, h.at) {
                        m.path.clear();
                        let to = h.at.xz() - m.pos;
                        m.heading = to.x.atan2(to.y);
                    } else if !m.moving() || m.walked_s() > r.inf.repath_s {
                        m.go_to(nav, r.pc, h.at.xz());
                    }
                }
                _ => {}
            }
        }
    }
    lines
}

/// One upkeep of the orders, `dt` seconds on (js `squadUpkeep`, every `order_tick_s` a squad): the next stop once the
/// men are there, the attackers closer till they see their raider, the suppressors just within reach, the escort
/// behind its squad, an ambush set, a retreat over. Returns the radio's lines (who, what).
pub fn upkeep(inf: &mut Infantry, r: &Rules, dt: f32) -> Vec<(String, String)> {
    let (cfg, pc) = (r.inf, r.pc);
    let mut lines = Vec::new();
    for s in 0..inf.squads.len() {
        let q = &mut inf.squads[s];
        // an arrow lasts as long as what it is about: the attack, the suppression, the escort
        if matches!(q.mark, Some(OrderMark::Arrow(_))) && !matches!(q.task, Task::Attack { .. } | Task::Suppress { .. } | Task::Escort { .. }) {
            q.mark = None;
        }
        // On "Seguimi" the posts look after it (formation.rs); boarding the tank or a transport, or in the tank,
        // transport.rs.
        if q.side != Side::Player || q.ward || q.follows || !q.soldiers.iter().any(|m| m.alive()) || matches!(q.task, Task::Board { .. } | Task::Inside | Task::Ride { done: false, .. } | Task::Garrison { .. } | Task::Garrisoned { .. } | Task::Storm { .. }) {
            continue;
        }
        q.tick -= dt;
        if q.tick > 0.0 {
            continue;
        }
        q.tick = cfg.order_tick_s;
        // Bounding under fire, the bounds lead its men (crate::systems::tactics).
        if q.bounding {
            continue;
        }
        let name = q.name.clone();
        // The path: the next stop once every man is there.
        if arrived(&inf.squads[s]) {
            if let Some(stop) = inf.squads[s].stops.pop_front() {
                inf.order_on_grid(s, stop.kind, stop.at, None, cfg, pc);
                inf.squads[s].quiet_leg = stop.quiet;
                continue;
            }
            inf.squads[s].quiet_leg = false;
        }
        // On the way somewhere the squad marches as one body (formation.rs); otherwise every man at his own pace.
        let q = &mut inf.squads[s];
        if !arrived(q) && matches!(q.task, Task::Free | Task::Retreat | Task::Ambush { set: false, .. } | Task::Recon { .. } | Task::Charge { .. }) {
            formation::march(inf, s, cfg, pc);
        } else {
            for m in &mut q.soldiers {
                m.march_k = 1.0;
            }
        }
        match inf.squads[s].task {
            // the charge set there (crate::systems::charges), then back out of its blast
            Task::Free | Task::Ambush { set: true, .. } | Task::Area { .. } | Task::Board { .. } | Task::Inside | Task::Ride { .. } | Task::Garrison { .. } | Task::Garrisoned { .. } | Task::Storm { .. } | Task::Charge { set: false, .. } => {}
            Task::Charge { set: true, .. } => {
                if arrived(&inf.squads[s]) {
                    inf.squads[s].task = Task::Free;
                    inf.squads[s].mark = None;
                    lines.push((name, "Al riparo.".into()));
                }
            }
            Task::Retreat => {
                if arrived(&inf.squads[s]) {
                    inf.squads[s].task = Task::Free;
                }
            }
            // the scout's recon: there, a look round (its men see as they always do), then back where it set out from
            Task::Recon { from, back } => {
                if arrived(&inf.squads[s]) {
                    if back {
                        inf.squads[s].task = Task::Free;
                        inf.squads[s].mark = None;
                        lines.push((name, "Rientrati dalla ricognizione.".into()));
                    } else {
                        inf.order_on_grid(s, OrderKind::Move, from, None, cfg, pc);
                        inf.squads[s].quiet_leg = true;
                        inf.squads[s].task = Task::Recon { from, back: true };
                        lines.push((name, "Ricognizione fatta: rientriamo.".into()));
                    }
                }
            }
            Task::Ambush { set: false, sprung } => {
                if arrived(&inf.squads[s]) {
                    inf.squads[s].task = Task::Ambush { set: true, sprung };
                    lines.push((name, "In posizione. Aspettiamo che si avvicinino.".into()));
                }
            }
            Task::Attack { foe } | Task::Suppress { foe } => {
                let suppress = matches!(inf.squads[s].task, Task::Suppress { .. });
                let Some((fp, fy)) = inf.squads.get(foe.0).and_then(|q| q.soldiers.get(foe.1)).filter(|m| m.alive()).map(|m| (m.pos, m.y)) else {
                    inf.squads[s].task = Task::Free;
                    lines.push((name, if suppress { "Bersaglio abbattuto, cessiamo il fuoco." } else { "Bersaglio eliminato." }.into()));
                    continue;
                };
                let Infantry { squads, nav, .. } = inf;
                for m in squads[s].soldiers.iter_mut().filter(|m| m.alive() && m.solo.is_none()) {
                    let range = r.roles.get(m.role).map_or(0.0, |d| d.range_m);
                    let d = m.pos.distance(fp);
                    let reach = d <= range * cfg.attack_reach_k;
                    let eye = Vec3::new(m.pos.x, m.y + r.combat.eye_m, m.pos.y);
                    if reach && (suppress || sees(nav, eye, Vec3::new(fp.x, fy + r.combat.eye_m, fp.y))) {
                        m.path.clear();
                        let to = fp - m.pos;
                        m.heading = to.x.atan2(to.y);
                    } else if !m.moving() || m.walked_s() > cfg.repath_s {
                        let to = if suppress { m.pos + (fp - m.pos) * ((d - range * cfg.suppress_stand_k) / d.max(0.1)).max(0.0) } else { fp };
                        m.go_to(nav, pc, to);
                    }
                }
            }
            Task::Escort { squad } => {
                let Some((lp, lh)) = inf.squads.get(squad).and_then(|q| q.soldiers.iter().find(|m| m.alive())).map(|m| (m.pos, m.heading)) else {
                    inf.squads[s].task = Task::Free;
                    lines.push((name, "Non c'è più nessuno da scortare: teniamo la posizione.".into()));
                    continue;
                };
                let back = lp - Vec2::new(lh.sin(), lh.cos()) * cfg.escort_back_m;
                let across = Vec2::new(lh.cos(), -lh.sin());
                let Infantry { squads, nav, .. } = inf;
                let n = squads[s].soldiers.iter().filter(|m| m.alive() && m.solo.is_none()).count() as f32;
                for (i, m) in squads[s].soldiers.iter_mut().filter(|m| m.alive() && m.solo.is_none()).enumerate() {
                    let at = back + across * (i as f32 - (n - 1.0) / 2.0) * cfg.ring_m;
                    if m.pos.distance(at) > cfg.ring_m && (!m.moving() || m.walked_s() > cfg.repath_s) {
                        m.go_to(nav, pc, at);
                    }
                }
            }
        }
    }
    lines
}

/// Gives the orders asked for this frame, the grid read again first; the answers on the radio. Getting on and off the
/// tank and the transports is transport.rs's; before any other order the squad gets out of the tank and off another
/// squad's vehicle (js `issueOrder`).
#[allow(clippy::too_many_arguments)]
fn apply_tasks(
    cfg: Res<GameConfig>,
    map: Option<Res<VoxelMap>>,
    mut asks: ResMut<SquadTasks>,
    mut inf: ResMut<Infantry>,
    mut battle: Option<ResMut<Battle>>,
    mut tr: Option<ResMut<transport::Transports>>,
    mut bl: Option<ResMut<Buildings>>,
    tanks: Query<&Tank>,
) {
    if asks.0.is_empty() {
        return;
    }
    if let Some(map) = &map {
        inf.nav.refresh(map, &cfg.pathing);
    }
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let alive = battle.as_ref().is_none_or(|b| b.tank_hp > 0.0);
    let t = tanks.single().ok();
    let tank = t.map(|t| (t.pos, t.heading, cfg.tank.half_length_m));
    let at = t.filter(|_| alive).map(|t| TankAt { pos: t.pos, heading: t.heading, half: cfg.tank.half_length_m, gun: t.turret_yaw });
    let now = battle.as_ref().map_or(0.0, |b| b.t);
    for ask in std::mem::take(&mut asks.0) {
        let mut f = Field { tank, at, tr: tr.as_deref(), bl: bl.as_deref_mut(), map: map.as_deref(), cfg: Some(&cfg), now, radio: Vec::new() };
        let taken = give(&mut inf, ask.squad, ask.cmd, &r, &mut f).is_some();
        let said = std::mem::take(&mut f.radio);
        drop(f);
        // a squad riding its own vehicle ordered: the vehicle drops an order of its own and carries them
        if taken && let Some(tr) = tr.as_deref_mut() {
            transport::squad_ordered(tr, &inf, ask.squad);
        }
        if let Some(b) = battle.as_mut() {
            for (who, line) in said {
                b.say(&who, &line);
            }
        }
    }
}

/// Gives the men's own orders asked for this frame ([`ManTasks`], [`give_man`]), the grid read again first; the answers
/// on the radio.
fn apply_man_tasks(cfg: Res<GameConfig>, map: Option<Res<VoxelMap>>, mut asks: ResMut<ManTasks>, mut inf: ResMut<Infantry>, mut battle: Option<ResMut<Battle>>, mut bl: Option<ResMut<Buildings>>) {
    if asks.0.is_empty() {
        return;
    }
    if let Some(map) = &map {
        inf.nav.refresh(map, &cfg.pathing);
    }
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let now = battle.as_ref().map_or(0.0, |b| b.t);
    for ask in std::mem::take(&mut asks.0) {
        let mut f = Field { bl: bl.as_deref_mut(), map: map.as_deref(), cfg: Some(&cfg), now, ..Field::default() };
        if let Some(bl) = f.bl.as_deref_mut() {
            garrison::give_way(&mut inf, bl, &cfg, ask.squad);
        }
        give_man(&mut inf, (ask.squad, ask.man), ask.cmd, &r, &mut f);
        let said = std::mem::take(&mut f.radio);
        if let Some(b) = battle.as_mut() {
            for (who, line) in said {
                b.say(&who, &line);
            }
        }
    }
}

/// Our men whose Ricognizione ended at an empty building's door ([`Solo::Watch`]) go in, alone (garrison::enter); a
/// raider in it first, they come back to their squad instead.
pub fn enter_watchers(inf: &mut Infantry, bl: &mut Buildings, map: &VoxelMap, cfg: &GameConfig, battle: &Battle) {
    let going: Vec<(usize, usize, usize)> = inf
        .squads
        .iter()
        .enumerate()
        .filter(|(_, q)| q.side == Side::Player)
        .flat_map(|(s, q)| q.soldiers.iter().enumerate().filter_map(move |(j, m)| match m.solo {
            Some(Solo::Watch { b }) if m.afoot() && m.held.is_none() => Some((s, j, b)),
            _ => None,
        }))
        .collect();
    for (s, j, b) in going {
        if b < bl.list.len() && garrison::foes_in(inf, bl, b, Side::Player) == 0 {
            garrison::enter(inf, bl, map, cfg, battle, b, (s, j));
        } else {
            send_back(inf, (s, j), true, &cfg.infantry, &cfg.pathing);
        }
    }
}

/// [`enter_watchers`], each frame.
fn watch_enter(cfg: Res<GameConfig>, map: Option<Res<VoxelMap>>, mut inf: ResMut<Infantry>, battle: Option<Res<Battle>>, mut bl: Option<ResMut<Buildings>>) {
    let (Some(map), Some(battle), Some(bl)) = (map, battle, bl.as_deref_mut()) else { return };
    enter_watchers(&mut inf, bl, &map, &cfg, &battle);
}

/// The orders' upkeep, each fixed step: the orders, the men on orders of their own ([`solo_upkeep`]), then the squads
/// on "Seguimi" on their posts round the tank; a new formation of the tank's said on the radio (js `setTankForm`).
pub(crate) fn keep_orders(cfg: Res<GameConfig>, time: Res<Time>, mut inf: ResMut<Infantry>, mut battle: Option<ResMut<Battle>>, mut form: ResMut<TankFormation>, tanks: Query<&Tank>) {
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let hulls = battle.as_ref().map(|b| b.hulls.clone()).unwrap_or_default();
    let mut said = upkeep(&mut inf, &r, time.delta_secs());
    said.extend(solo_upkeep(&mut inf, &r, &hulls));
    for (who, line) in said {
        if let Some(b) = battle.as_mut() {
            b.say(&who, &line);
        }
    }
    if form.changed {
        form.changed = false;
        if let Some(b) = battle.as_mut() {
            b.say("Radio", &format!("Seguendo il carro: {}.", form.name(cfg.infantry.form.posts > 0).to_lowercase()));
        }
    }
    let Ok(t) = tanks.single() else { return };
    let tank = TankAt { pos: t.pos, heading: t.heading, half: cfg.tank.half_length_m, gun: t.turret_yaw };
    let now = battle.as_ref().map_or(time.elapsed_secs(), |b| b.t);
    let busy = cfg.infantry.form.busy_s;
    let sniper = cfg.role.iter().position(|d| d.id == "sniper");
    formation::escort_upkeep(&mut inf, form.form, tank, now, time.delta_secs(), |s| battle.as_ref().is_some_and(|b| b.fighting(s, busy)), |r| Some(r) == sniper, &cfg.infantry, &cfg.pathing);
}

/// Raiders within this of a squad count against it when it weighs falling back (js squadSense: 30 m).
const SENSE_FOES_M: f32 = 30.0;
/// A squad fired or was hit within this many seconds: it is in a fight (js squadSense: `combatT`, `shotT` 6 s).
const FIGHT_S: f32 = 6.0;
/// It falls back only when farther than this beyond the tank's half length (js squadSense: `tk.rad + 8`).
const RETREAT_BEYOND_M: f32 = 8.0;

/// The squads of ours on their own (holding, arrived, or following the tank) that cannot hold any more fall back on
/// the tank by themselves (js tactics.js `squadSense`, its first half; the second, a building, is
/// crate::systems::garrison::sense): in a fight (`fighting`), when no more than `retreat_alive` of the squad is left
/// and hurt (under 0.6 of its life on average), or when the raiders within 30 m (a vehicle in `hulls` three) are
/// `retreat_odds` to each of its men afoot; not when already within 8 m of the tank's hull; each at most every
/// `sense_s` seconds (`sensed`, shared with the building's sense). `tank`: its position, heading and half length.
/// A man on the player's order ([`on_order`]) stays on it. Returns the squads sent back.
#[allow(clippy::too_many_arguments)]
pub fn retreat_sense(
    inf: &mut Infantry,
    r: &Rules,
    hulls: &[crate::systems::combat::HullMark],
    tank: (Vec2, f32, f32),
    now: f32,
    sense_s: f32,
    sensed: &mut std::collections::HashMap<usize, f32>,
    fighting: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let mut sent = Vec::new();
    for s in 0..inf.squads.len() {
        let q = &inf.squads[s];
        let own = q.follows || (q.task == Task::Free && q.stops.is_empty() && arrived(q));
        if q.side != Side::Player || q.ward || !own || sensed.get(&s).is_some_and(|&t| now - t < sense_s) || !fighting(s) {
            continue;
        }
        let men: Vec<_> = q.soldiers.iter().filter(|m| m.afoot() && m.held.is_none()).collect();
        if men.is_empty() {
            continue;
        }
        let n = men.len() as f32;
        let c = men.iter().map(|m| m.pos).sum::<Vec2>() / n;
        let raiders = inf.squads.iter().filter(|o| o.side == Side::Raider).flat_map(|o| o.soldiers.iter()).filter(|f| f.on_field() && f.pos.distance(c) < SENSE_FOES_M).count();
        let vehicles = hulls.iter().filter(|h| h.at.xz().distance(c) < SENSE_FOES_M).count();
        let foes = (raiders + 3 * vehicles) as f32;
        let hp = men.iter().map(|m| m.hp / m.max_hp.max(1e-3)).sum::<f32>() / n;
        let left = n / q.soldiers.len().max(1) as f32;
        let lost = (left <= r.inf.retreat_alive && hp < 0.6) || foes >= n * r.inf.retreat_odds;
        if lost && c.distance(tank.0) > tank.2 + RETREAT_BEYOND_M {
            sensed.insert(s, now);
            // the squad's own choice does not end the player's order to one of its men: he stays on it
            let kept: Vec<(usize, super::infantry::Soldier)> = inf.squads[s].soldiers.iter().cloned().enumerate().filter(|(_, m)| on_order(m)).collect();
            give(inf, s, Command::Retreat, r, &mut Field::tank(Some(tank)));
            for (j, m) in kept {
                inf.squads[s].soldiers[j] = m;
            }
            sent.push(s);
        }
    }
    sent
}

/// Each fixed step: [`retreat_sense`] for our squads; a squad sent back says so on the radio.
fn sense_retreat(
    cfg: Res<GameConfig>,
    inf: Option<ResMut<Infantry>>,
    battle: Option<ResMut<Battle>>,
    bl: Option<ResMut<Buildings>>,
    tanks: Query<&Tank>,
    mut own: Local<std::collections::HashMap<usize, f32>>,
) {
    let (Some(mut inf), Some(mut battle), Ok(t)) = (inf, battle, tanks.single()) else { return };
    if battle.tank_hp <= 0.0 {
        return;
    }
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let mut bl = bl;
    let sensed = match bl.as_deref_mut() {
        Some(b) => &mut b.sensed,
        None => &mut *own,
    };
    let b = &*battle;
    let sent = retreat_sense(&mut inf, &r, &b.hulls, (t.pos, t.heading, cfg.tank.half_length_m), b.t, cfg.infantry.garrison.ai_sense_s, sensed, |s| b.fighting(s, FIGHT_S));
    for s in sent {
        let name = inf.squads[s].name.clone();
        battle.say(&name, "Non reggiamo! Ripieghiamo sul carro!");
    }
}

/// The squads' orders: [`SquadTasks`] given in `Update`, looked after in the infantry's fixed step.
pub struct OrdersPlugin;

impl Plugin for OrdersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SquadTasks>()
            .init_resource::<ManTasks>()
            .init_resource::<PowerWaits>()
            .init_resource::<TankFormation>()
            .add_systems(Update, (apply_tasks, apply_man_tasks, watch_enter).chain().run_if(resource_exists::<Infantry>))
            .add_systems(FixedUpdate, keep_orders.in_set(PlaySet::Infantry).run_if(resource_exists::<Infantry>))
            .add_systems(FixedUpdate, sense_retreat.after(keep_orders).in_set(PlaySet::Infantry).run_if(resource_exists::<Infantry>));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::{
        infantry::{Soldier, Squad},
        pathing::NavGrid,
    };

    #[test]
    fn a_sector_holds_what_lies_within_half_its_arc_of_its_bearing() {
        // A sector facing +z, 90° wide, from the origin (js inSector).
        let sec = Sector { at: Vec2::ZERO, face: 0.0, arc: 90f32.to_radians(), depth: f32::INFINITY };
        assert!(sec.holds(Vec2::new(0.0, 10.0)), "straight ahead");
        assert!(sec.holds(Vec2::new(9.9, 10.0)), "just inside 45°");
        assert!(!sec.holds(Vec2::new(10.1, 10.0)), "just outside");
        assert!(!sec.holds(Vec2::new(0.0, -10.0)), "behind");
        // Across the ±180° seam.
        let back = Sector { at: Vec2::ZERO, face: std::f32::consts::PI, arc: 90f32.to_radians(), depth: f32::INFINITY };
        assert!(back.holds(Vec2::new(-1.0, -10.0)) && back.holds(Vec2::new(1.0, -10.0)));
    }

    #[test]
    fn the_retreat_spot_is_on_the_tanks_side_away_from_the_raiders_near_the_squad() {
        // Arrange: our man at (50, 40), raiders at (50, 30), the tank at (50, 60) heading +x.
        let cfg = crate::systems::infantry::tests_cfg();
        let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, 30.0);
        let inf = Infantry {
            squads: vec![Squad::new(Side::Player, vec![man(Vec2::new(50.0, 40.0))]), Squad::new(Side::Raider, vec![man(Vec2::new(50.0, 30.0))])],
            nav: NavGrid::flat(100, 1.0),
            selected: None,
            links: Default::default(),
        };
        // Act
        let p = retreat_spot(&inf, 0, &cfg, (Vec2::new(50.0, 60.0), std::f32::consts::FRAC_PI_2, 3.0));
        // Assert: behind the hull from the raiders, half length + retreat_off_m off (js retreatSpot).
        assert!((p - Vec2::new(50.0, 60.0 + 3.0 + cfg.retreat_off_m)).length() < 1e-3, "{p}");
    }
}
