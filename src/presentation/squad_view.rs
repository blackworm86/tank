//! The infantry on screen and under the player's hand (P4): the soldiers, the tactical pause, selection and orders.
//!
//! The JS at commit 2d9cd4d (js/systems/play.js, ordermenu.js, hud.js):
//!
//! - Space stops time and starts the command mode ("PAUSA TATTICA", a blue tint and a yellow frame); WASD pans the
//!   camera meanwhile; Space again lets time run and the men set off;
//! - a squad is picked only in the pause, with a left click on one of its men or the key 1, and only if it hears the
//!   radio (a man within `radio_range_m` of the tank);
//! - in the pause a right click sends the picked squad to cover there (the JS's quick right click, "Vai qui, al
//!   riparo"); with Shift it just goes there (the JS's path stop "vai"). Outside the pause the right button is the
//!   tank's coax (P5);
//! - the picked squad has yellow rings, its paths are drawn as lines with a diamond at each man's spot, an order
//!   leaves a marker that fades in 0.9 s.
//!
//! Holding the right button on the tank opens the order menu (ordermenu.rs, the minimal one: follow, recon, hold);
//! the full menu, the dragged facing and the queued stops are not ported yet.

use std::collections::HashMap;

use bevy::{
    input::mouse::MouseButton,
    math::Isometry3d,
    prelude::*,
    text::FontSize,
};
use serde::Deserialize;

use super::{
    camera::RtsCamera,
    ordermenu::{OrderAct, OrderItem},
    paint::hex,
};
use crate::{
    campaign::{encounters::Encounters, recon::Recon},
    config::GameConfig,
    core::RunMode,
    systems::{
        PlayerControls,
        combat::Battle,
        formation::{self, Formation, TankAt, TankFormation},
        garrison::{self, Buildings},
        infantry::{Fell, Infantry, OrderKind, OrderRequest, Pace, Posture, Side, SquadOrders},
        order_table::{Gesture, OrderRow, OrderTable, Target},
        orders::{Command, SquadTasks, TaskRequest},
        tank::Tank,
        transport::{self, Transports},
    },
    world::VoxelMap,
};

/// The command mode's values, `[command]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CommandCfg {
    /// Camera pan in the pause, metres a second (config.js `pause_pan`).
    pub pause_pan: f32,
    /// A left click picks a man within this many metres of the point under the mouse.
    pub select_m: f32,
    /// Seconds an order's marker lasts, and a status line.
    pub marker_s: f32,
    /// See `marker_s`.
    pub status_s: f32,
    /// The boxes a man is drawn with until his model is read: body width, height, depth and the head's side (metres),
    /// stretched to the height of the body that is struck ([`crate::systems::infantry::InfantryCfg::figure`]).
    pub body_m: [f32; 3],
    /// See `body_m`.
    pub head_m: f32,
    /// The order menu: seconds the right button is held on the tank to open it, and how far off the hull (metres)
    /// the click still counts as on the tank (js `menu_hold`, `onTank`).
    pub menu_hold_s: f32,
    /// See `menu_hold_s`.
    pub menu_on_tank_m: f32,
    /// The right button held and moved this many metres from where it went down drags a bearing (js `drag_px`).
    pub drag_m: f32,
    /// A raider within this many metres of the point under the mouse is the one an order is about (js
    /// `enemyUnderMouse`).
    pub pick_foe_m: f32,
    /// A post round the tank within this many metres of the point under the mouse is the one an order is about (js
    /// `escortPostAt`, 30 px; the ring is 1.3 m).
    pub post_pick_m: f32,
}

/// What the command mode shows: an order's marker, a status line.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct CommandView {
    /// Where the last order went (metres), its kind, and the real seconds since.
    pub marker: Option<(Vec3, OrderKind, f32)>,
    /// A line for the player and the real seconds it has been shown.
    pub status: Option<(String, f32)>,
    /// The bearing being dragged with the right button: from where it went down to the mouse (metres).
    pub arrow: Option<(Vec2, Vec2)>,
    /// The marker is a plan's, laid with V held: grey (js `mark` keeps its grey, iteration 184).
    pub plan: bool,
    /// The order a right click would give where the pointer is, shown by the cursor before the click (design/orders.md
    /// section 1): set each frame while orders are given with a squad picked.
    pub aim: Option<Command>,
    /// A role's special armed with E (design/orders.md table 3): the table row the next right click or drag gives.
    pub armed: Option<String>,
    /// Our vehicles picked (design/orders.md section 6), by id: ordered as the squads are, with the orders the table
    /// admits for vehicles.
    pub vehicles: Vec<u32>,
    /// `aim` is the order for our vehicles alone (the cursor says it as theirs).
    pub aim_vehicles: bool,
}

/// The squad run's orders shot: the camera this many times farther than `cam_dist_m`.
const ORDERS_SHOT_ZOOM: f32 = 1.8;

/// The stops, sectors and the dragged arrow are drawn this far above the ground, metres (over the voxels' bumps).
const ORDER_LIFT_M: f32 = 0.35;

/// The squad run's game seconds on "Seguimi" before each formation's shot, the march's length ahead of the tank and
/// its seconds before the march's shot (phase 6, slice 3).
const FORM_RUN_S: f32 = 8.0;
/// See `FORM_RUN_S`.
const FORM_MARCH_M: f32 = 30.0;
/// See `FORM_RUN_S`.
const FORM_MARCH_S: f32 = 2.5;
/// The squad run's transports (phase 6, slice 4): game seconds at most for the squads to climb on and in; how far the
/// jeep is sent with its riders and for how long it is watched; seconds after "Scendi".
const RIDE_BOARD_S: f32 = 14.0;
/// See [`RIDE_BOARD_S`].
const RIDE_DRIVE_M: f32 = 35.0;
/// See [`RIDE_BOARD_S`].
const RIDE_DRIVE_S: f32 = 4.0;
/// See [`RIDE_BOARD_S`].
const RIDE_OFF_S: f32 = 1.5;
/// P2's pace run: four squads set this far behind the tank, side by side this far apart, each sent this far on away from
/// it, the play running this long before the shots (metres, metres, metres, game seconds).
const PACE_AHEAD_M: f32 = 14.0;
const PACE_LANE_M: f32 = 5.0;
const PACE_GO_M: f32 = 40.0;
const PACE_RUN_S: f32 = 4.0;
/// The camera's distance for the pace shots, as a share of the run's.
const PACE_SHOT_ZOOM: f32 = 0.7;
/// The pace shots' file names, by pace (Corsa, Passo, Avanzata lenta, Furtiva).
const PACE_SHOTS: [&str; 4] = ["p2-andatura-corsa.png", "p2-andatura-passo.png", "p2-andatura-lenta.png", "p2-andatura-furtiva.png"];
/// The camera's distance for the transports' shots, of the run's.
const RIDE_SHOT_ZOOM: f32 = 0.45;
/// The ring of a post round the tank, metres (js drawEscortPosts 1.3).
const POST_RING_M: f32 = 1.3;

/// The squads' keys (interface v03): F1-F4, one a block.
pub(crate) const SQUAD_KEYS: [KeyCode; 4] = [KeyCode::F1, KeyCode::F2, KeyCode::F3, KeyCode::F4];

/// The number keys: Alt with one regroups the men picked into that squad (cards.rs), the order menu's rows.
pub(crate) const DIGITS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// Who a quick order (Z, X) goes to (js squads.js `quickSquads`): with `picked` the squads picked, if any, else every
/// squad of ours with men alive; of those, the ones `heard` on the radio. `None` when there were some and none hears.
/// Interface v03 passes `picked` in both modes.
pub fn quick_squads(inf: &Infantry, picked: bool, heard: impl Fn(usize) -> bool) -> Option<Vec<usize>> {
    let mut ts = if picked { inf.picked() } else { Vec::new() };
    if ts.is_empty() {
        ts = inf.ours().into_iter().filter(|&s| inf.squads[s].soldiers.iter().any(|m| m.alive())).collect();
    }
    let on: Vec<usize> = ts.iter().copied().filter(|&s| heard(s)).collect();
    (ts.is_empty() || !on.is_empty()).then_some(on)
}

/// Whether the letters give orders (design/orders.md section 5): the orders are on (the pause, F held) and a squad
/// is picked. Otherwise G opens the maps and E turns the camera, as ever.
pub fn orders_keys(orders_on: bool, inf: &Infantry) -> bool {
    orders_on && inf.squads.iter().any(|q| q.picked)
}

/// [`orders_keys`], or our vehicles picked (`view`): the letters give orders (design/orders.md section 6).
pub fn letters_order(orders_on: bool, inf: Option<&Infantry>, view: Option<&CommandView>) -> bool {
    inf.is_some_and(|i| orders_keys(orders_on, i)) || (orders_on && view.is_some_and(|v| !v.vehicles.is_empty()))
}

/// The key a letter of the orders' table names.
pub fn key_code(k: &str) -> Option<KeyCode> {
    use KeyCode::*;
    const LETTERS: [KeyCode; 26] = [KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ];
    let [c] = k.as_bytes() else { return None };
    c.is_ascii_uppercase().then(|| LETTERS[(c - b'A') as usize])
}

/// The table's order on a key `pressed` says is down for a squad with the roles `roles`, if any (E: the special of
/// its role).
pub fn keyed<'a>(t: &'a OrderTable, pressed: impl Fn(KeyCode) -> bool, roles: &[&str]) -> Option<&'a OrderRow> {
    t.rows.iter().find(|r| key_code(&r.key).is_some_and(&pressed) && r.for_roles(roles.iter().copied()))
}

/// The role ids of squad `s`'s living men, and the trades a super specialist among them joins (design/
/// ratti-nuove-unita.md §2: the powered armour's squad has a rifleman's and a machine gunner's specials).
pub fn squad_roles<'a>(cfg: &'a GameConfig, inf: &Infantry, s: usize) -> Vec<&'a str> {
    inf.squads
        .get(s)
        .into_iter()
        .flat_map(|q| q.soldiers.iter())
        .filter(|m| m.alive())
        .filter_map(|m| cfg.role.get(m.role))
        .flat_map(|d| std::iter::once(d.id.as_str()).chain(d.joins.iter().map(String::as_str)))
        .collect()
}

/// A role's special `id` (the table's rows for some roles only) given on `what` at `at`: with `face` and `tip` the drag's bearing and
/// end. None where it does not fit (design/orders.md table 3).
pub fn special_command(id: &str, inf: &Infantry, what: Under, at: Vec2, face: Option<f32>, tip: Option<Vec2>, picked: &[usize]) -> Option<Command> {
    match id {
        "supp_area" => Some(Command::SuppArea { at, tip: tip?, face: face? }),
        // on a building too: a squad inside holds the sector from its windows (orders::give)
        "overwatch" if matches!(what, Under::Ground | Under::Friend(_) | Under::Building { .. }) => Some(Command::Overwatch { at, face: face? }),
        "ambush_vehicles" if matches!(what, Under::Ground | Under::Friend(_)) => Some(Command::AmbushVehicles { at, face: face? }),
        _ => command(id, inf, what, at, face, picked),
    }
}

/// The order a key gives squad `s` where it stands (design/orders.md section 2, "Ordini senza bersaglio"): "Seguimi",
/// hold, an ambush or into cover on its spot; B gets on (the tank's bay, else its own transport with seats) or, with
/// anyone aboard or inside, off. None when it cannot.
pub fn key_command(id: &str, inf: &Infantry, s: usize, tr: &Transports) -> Option<Command> {
    let q = inf.squads.get(s)?;
    let men: Vec<Vec2> = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
    let at = men.iter().copied().sum::<Vec2>() / men.len().max(1) as f32;
    Some(match id {
        "follow" => Command::Follow,
        "hold" => Command::Hold,
        "ambush" => Command::Ambush { at, face: None },
        "move_cover" => Command::Ground { kind: OrderKind::Cover, at, face: None, quiet: false, append: false },
        "board" if q.soldiers.iter().any(|m| m.alive() && !m.afoot()) => Command::Unload,
        "board" if tr.bay > 0 && tr.bay_left(inf) > 0 => Command::Board,
        "board" => Command::Ride(tr.of_squad(s).filter(|t| tr.free(inf, t.d.id) > 0)?.d.id),
        _ => return None,
    })
}

/// The radio's line for X (js `quickPosture`): "Tutte le squadre: non sparare." or "Squadra 1: non sparare.".
pub fn posture_line(first: &str, n: usize, p: Posture) -> String {
    let who = if n > 1 { "Tutte le squadre".to_string() } else { first.to_string() };
    format!("{who}: {}.", p.names().0.to_lowercase())
}

/// The radio's line for N: "Tutte le squadre: andatura furtiva." or "Squadra 1: andatura furtiva.".
pub fn pace_line(first: &str, n: usize, p: Pace) -> String {
    let who = if n > 1 { "Tutte le squadre".to_string() } else { first.to_string() };
    format!("{who}: andatura {}.", p.name().to_lowercase())
}

/// What lies under the point of an order gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    /// A raider (squad, man).
    Foe((usize, usize)),
    /// A man of a squad of ours that is not picked.
    Friend(usize),
    /// The tank.
    Tank,
    /// Post `j` of the tank's formation `form`, which has `n` posts (phase 6, slice 3).
    Post {
        /// The post.
        j: usize,
        /// How many posts.
        n: usize,
        /// The tank's formation.
        form: Formation,
    },
    /// One of our transports, by id (phase 6, slice 4).
    Transport(u32),
    /// A building standing, by index (js `buildingAt`): `occ` men in it of `cap`, `foes` of them the enemy's, the
    /// picked squads' flashbangs and grenades left.
    Building {
        /// The building.
        b: usize,
        /// The men in it.
        occ: usize,
        /// How many it takes.
        cap: usize,
        /// The enemy's men in it.
        foes: usize,
        /// The picked squads' flashbangs left.
        flashes: u32,
        /// The picked squads' grenades left (only of squads with a man who throws them).
        nades: u32,
    },
    /// The ground.
    Ground,
    /// A raiders' vehicle, by id ([`hull_under`]): for the anti-tank's rocket from his card (design/soldati.md §5); the
    /// menu's pick ([`what_under`]) gives none.
    Hull(u32),
}

/// The raiders' vehicle nearest `p` within `pick_m` metres of the middle of its hull, of `hulls` (the fight's,
/// [`crate::systems::combat::Battle::hulls`]): what the anti-tank's «RPG» on his card is pressed on.
pub fn hull_under(hulls: &[crate::systems::combat::HullMark], p: Vec2, pick_m: f32) -> Option<u32> {
    hulls.iter().map(|h| (h.at.xz().distance(p), h.id)).filter(|(d, _)| *d <= pick_m).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id)
}

/// How far outside a building's footprint the pointer's point still picks it, metres: the eaves (two fine cells) and
/// the face of a wall the ray stops on.
pub const PICK_PAD_M: f32 = 0.75;

/// A building standing at `at` for the picked squads with men on their feet, else `what` as it is (js
/// ordermenu.js `buildingAt`, checked after the raiders, the tank, the posts and the transports).
pub fn on_building(inf: &Infantry, bl: &Buildings, c: &garrison::GarrisonCfg, what: Under, at: Vec2, picked: &[usize]) -> Under {
    if !matches!(what, Under::Friend(_) | Under::Ground) || !picked.iter().any(|&s| inf.squads[s].soldiers.iter().any(|m| m.afoot())) {
        return what;
    }
    // the pointer's point on a wall facing away or on the eaves lies a little outside the footprint (garrison.rs `near`)
    let Some(b) = bl.near(at, PICK_PAD_M).filter(|&b| !bl.list[b].ruined) else { return what };
    // (only a squad with a man who may throw one: a rifleman from his level 2, design/soldati.md §5)
    let flashes = picked.iter().filter(|&&s| garrison::can_flash(inf, s)).map(|&s| garrison::flashes_left(bl, c, s)).sum();
    // (and grenades: a rifleman from his level 3)
    let nades = picked.iter().filter(|&&s| !garrison::grenadiers(inf, s).is_empty()).map(|&s| garrison::nades_left(bl, c, s)).sum();
    Under::Building { b, occ: bl.list[b].occ.len(), cap: bl.list[b].cap, foes: garrison::foes_in(inf, bl, b, Side::Player), flashes, nades }
}

/// What is under `at` (metres): the nearest living raider within `pick_foe_m`, a post of the tank's formation within
/// `post_pick_m` (`posts`: where each is, and the formation), the tank, a man of ours not in `picked` within
/// `select_m`, or the ground (js `enemyUnderMouse`, `escortPostAt`, `friendlyUnderMouse`, `onTank`).
pub fn under(inf: &Infantry, at: Vec2, tank: Option<Vec2>, c: &CommandCfg, tank_r: f32, picked: &[usize], posts: (&[Vec2], Formation)) -> Under {
    let mut best: Option<(f32, (usize, usize))> = None;
    for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider) {
        for (i, m) in q.soldiers.iter().enumerate().filter(|(_, m)| m.alive()) {
            let d = m.pos.distance(at);
            if d <= c.pick_foe_m && best.is_none_or(|b| d < b.0) {
                best = Some((d, (s, i)));
            }
        }
    }
    if let Some((_, foe)) = best {
        return Under::Foe(foe);
    }
    let (spots, form) = posts;
    if let Some(j) = (0..spots.len()).filter(|&j| spots[j].distance(at) <= c.post_pick_m).min_by(|&a, &b| spots[a].distance(at).total_cmp(&spots[b].distance(at))) {
        return Under::Post { j, n: spots.len(), form };
    }
    if tank.is_some_and(|t| t.distance(at) <= tank_r + c.menu_on_tank_m) {
        return Under::Tank;
    }
    inf.ours()
        .into_iter()
        .filter(|s| !picked.contains(s))
        .find(|&s| inf.squads[s].soldiers.iter().any(|m| m.alive() && m.pos.distance(at) <= c.select_m))
        .map_or(Under::Ground, Under::Friend)
}

/// What lies under point `p` for the squads `picked`: [`under`] (a raider, a post, the tank, a man of ours), then one of
/// our transports (js `rideAt`), then a building standing (js `buildingAt`).
#[allow(clippy::too_many_arguments)]
pub fn what_under(cfg: &GameConfig, inf: &Infantry, p: Vec2, tank: Option<&Tank>, tr: &Transports, bl: Option<&Buildings>, form: Formation, picked: &[usize]) -> Under {
    let spots = post_spots(cfg, form, inf, tank);
    let mut what = under(inf, p, tank.map(|t| t.pos), &cfg.command, cfg.tank.half_length_m, picked, (&spots, form));
    if matches!(what, Under::Friend(_) | Under::Ground)
        && let Some(t) = tr.at_point(p, cfg.infantry.ride.pick_m)
    {
        what = Under::Transport(t.d.id);
    }
    if let Some(bl) = bl {
        what = on_building(inf, bl, &cfg.infantry.garrison, what, p, picked);
    }
    what
}

/// What the orders' table (config/orders.toml) calls what is under the cursor.
pub fn target(what: Under) -> Target {
    match what {
        Under::Foe(_) => Target::Enemy,
        Under::Friend(_) => Target::Mate,
        Under::Tank => Target::Tank,
        Under::Post { .. } => Target::Post,
        Under::Transport(_) => Target::Transport,
        Under::Building { foes, .. } if foes > 0 => Target::EnemyBuilding,
        Under::Building { .. } => Target::Building,
        Under::Ground => Target::Ground,
        Under::Hull(_) => Target::EnemyVehicle,
    }
}

/// The table's order `id` on `what` at `at`, `face` the dragged bearing, for the squads `picked`: none where it does
/// not fit (getting off a transport they do not ride, a sector with no bearing, an order the menu's vehicle rows give).
pub fn command(id: &str, inf: &Infantry, what: Under, at: Vec2, face: Option<f32>, picked: &[usize]) -> Option<Command> {
    if let Some(c) = ground_order(id, at, face) {
        return Some(c);
    }
    let rides = |id: u32| picked.iter().any(|&s| inf.squads[s].soldiers.iter().any(|m| m.riding() == Some(id)));
    Some(match (id, what) {
        ("ambush", _) => Command::Ambush { at, face },
        ("escort", Under::Friend(f)) => Command::Escort(f),
        ("attack", Under::Foe(f)) => Command::Attack(f),
        ("suppress", Under::Foe(f)) => Command::Suppress(f),
        ("enter", Under::Building { b, foes: 0, .. }) => Command::Garrison(b, None),
        ("enter_watch", Under::Building { b, foes: 0, .. }) => Command::Garrison(b, Some(face?)),
        ("storm", Under::Building { b, .. }) => Command::Storm(b),
        ("follow", _) => Command::Follow,
        ("storm_flash" | "storm_nades", Under::Building { b, foes, .. }) if foes > 0 => Command::Storm(b),
        ("recon", Under::Ground | Under::Friend(_)) => Command::Recon { at },
        ("charge" | "charge_shaped", Under::Ground | Under::Building { .. }) => Command::Charge { at },
        ("mines", Under::Ground) => Command::Mines { at },
        ("heal", Under::Ground | Under::Friend(_)) => Command::Heal { at },
        ("stims", Under::Ground | Under::Friend(_)) => Command::Stims,
        ("post", Under::Post { j, n, form }) => Command::Post { j, n, form },
        ("ride", Under::Transport(id)) if !rides(id) => Command::Ride(id),
        ("get_off", Under::Transport(id)) if rides(id) => Command::Unload,
        ("retreat", _) => Command::Retreat,
        ("hold", _) => Command::Hold,
        ("rpg", Under::Hull(id)) => Command::Rpg(id),
        ("anti_mat", Under::Hull(id)) => Command::AntiMat(id),
        _ => return None,
    })
}

/// The table's orders that only go somewhere, `id` at `at` with `face` the dragged bearing: into cover, the sector
/// (none with no bearing), the assault, and a path's stops.
pub fn ground_order(id: &str, at: Vec2, face: Option<f32>) -> Option<Command> {
    let ground = |kind, face, quiet, append| Command::Ground { kind, at, face, quiet, append };
    Some(match id {
        "move_cover" => ground(OrderKind::Cover, None, false, false),
        "move_watch" => ground(OrderKind::Cover, Some(face?), false, false),
        "assault" => ground(OrderKind::Assault, None, false, false),
        "stop_move" => ground(OrderKind::Move, face, false, true),
        "stop_cover" => ground(OrderKind::Cover, face, false, true),
        "stop_assault" => ground(OrderKind::Assault, face, false, true),
        _ => return None,
    })
}

/// The obvious order for what is under the gesture (js `primaryOrder`), from the orders' table `t`: the first row
/// given with that gesture (a drag, else a click) on what is there that fits it, the click's when no drag fits. A
/// plain click does not change a squad's pace: the order menu does (design/percezione-informazione.md §4.1).
pub fn primary(t: &OrderTable, inf: &Infantry, what: Under, at: Vec2, face: Option<f32>, picked: &[usize]) -> Option<Command> {
    let tg = target(what);
    let fit = |g| t.rows_on(tg, g).find_map(|r| command(&r.id, inf, what, at, face, picked));
    face.and_then(|_| fit(Gesture::Drag)).or_else(|| fit(Gesture::Click))
}

/// The order a right click on `what` at `at` gives our vehicles picked, `face` the dragged bearing (design/orders.md
/// section 6): on a raider attack him, on the tank follow it, on a transport nothing, elsewhere drive there (and with a
/// bearing watch the sector); only what the table's `vehicles` column admits.
pub fn vehicle_command(t: &OrderTable, what: Under, at: Vec2, face: Option<f32>) -> Option<Command> {
    let cmd = match what {
        Under::Foe(f) => Command::Attack(f),
        Under::Tank | Under::Post { .. } => Command::Follow,
        Under::Transport(_) | Under::Hull(_) => return None,
        Under::Friend(_) | Under::Building { .. } | Under::Ground => Command::Ground { kind: OrderKind::Cover, at, face, quiet: false, append: false },
    };
    t.row(cmd.id()).vehicles.then_some(cmd)
}

/// The order of key `id` (the table's row on a key) to our vehicles: hold, follow the tank; none for the others.
pub fn vehicle_key(t: &OrderTable, id: &str) -> Option<Command> {
    let cmd = match id {
        "hold" => Command::Hold,
        "follow" => Command::Follow,
        _ => return None,
    };
    t.row(id).vehicles.then_some(cmd)
}

/// A menu row from the table's row `r`: its name with the detail `x`, its colour, what it does, the order.
pub fn item(r: &OrderRow, x: &str, cmd: Command) -> OrderItem {
    OrderItem { key: String::new(), label: r.label(x), col: hex(&r.color), desc: r.desc.clone(), act: OrderAct::Task(cmd) }
}

/// The numbers a row's description fills in: a building's stun seconds `{s}` and flashbangs `{n}`, a sector's reach
/// `{r}`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fill {
    /// The roles of the squads picked: their specials join the menu where they fit (design/orders.md table 3).
    pub roles: Vec<String>,
    /// The flashbang's stun, seconds (`[infantry.garrison] flash_time_s`).
    pub flash_s: f32,
    /// Flashbangs a squad has a sector (`[infantry.garrison] flashes`).
    pub flashes: u32,
    /// The sector's suppression reach, metres (`[ai.doctrine] area_r_m`).
    pub area_r: f32,
}

/// The specials of table `t` whose power ([`crate::systems::jobs::PowerDef::order`]) none of the picked squads' men
/// of its Job has yet (design/soldati.md §5: a level opens it), with that level. A special no power opens, or whose
/// Job no picked man has (the menu leaves it out), is never locked.
pub fn locked_orders(t: &OrderTable, cfg: &GameConfig, rules: &crate::systems::jobs::JobRules, inf: &Infantry, picked: &[usize]) -> Vec<(String, u32)> {
    t.rows
        .iter()
        .filter(|r| r.is_special())
        .filter_map(|r| {
            let d = rules.order_power(&r.id)?;
            let p = crate::systems::jobs::Power::of_id(rules.powers.iter().find(|(_, x)| *x == d)?.0)?;
            let men = picked.iter().filter_map(|&s| inf.squads.get(s)).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive() && cfg.role.get(m.role).is_some_and(|x| x.is(&d.job)));
            let mut men = men.peekable();
            (men.peek().is_some() && !men.any(|m| m.job.has(p))).then(|| (r.id.clone(), d.level))
        })
        .collect()
}

/// What the storm's row says the squads carry: « (flashbang 2)», « (granate 3)», « (flashbang 2, granate 3)».
fn storm_kit(flashes: u32, nades: u32) -> String {
    let kit: Vec<String> = [("flashbang", flashes), ("granate", nades)].iter().filter(|x| x.1 > 0).map(|(k, n)| format!("{k} {n}")).collect();
    format!(" ({})", kit.join(", "))
}

/// The level that opens special `id` among the `locked` ones ([`locked_orders`]).
fn locked_at(locked: &[(String, u32)], id: &str) -> Option<u32> {
    locked.iter().find(|(k, _)| k == id).map(|(_, l)| *l)
}

impl Fill {
    /// The description `d` with the numbers in.
    pub fn desc(&self, d: &str) -> String {
        d.replace("{s}", &format!("{}", self.flash_s.round())).replace("{n}", &self.flashes.to_string()).replace("{r}", &format!("{}", self.area_r))
    }
}

/// The rows for getting on and off (js ordermenu.js `quickMenuItems`, phase 6, slice 4), for the picked squads with
/// `what` under the mouse: on a transport, "Sali su Jeep (n posti)" or "Scendi dal mezzo"; elsewhere "Sali sul carro"
/// with seats in the tank's bay (`bay`; on the tank itself "Sali a bordo"), "Sali su" their own transport with seats
/// free, "Scendi dal mezzo" for riders, "Scendi dal carro" for men in the bay. Numbered from 1.
pub fn carry_rows(t: &OrderTable, inf: &Infantry, tr: &Transports, what: Under, picked: &[usize], bay: u32) -> Vec<OrderItem> {
    let row = |id: &str, x: String, cmd: Command| item(t.row(id), &x, cmd);
    let men = || picked.iter().flat_map(|&s| inf.squads[s].soldiers.iter());
    let afoot = men().any(|m| m.afoot());
    let mut rows = Vec::new();
    if let Under::Transport(id) = what {
        let Some(tv) = tr.by_id(id) else { return rows };
        if men().any(|m| m.riding() == Some(id)) {
            rows.push(row("get_off", String::new(), Command::Unload));
        } else if afoot || men().any(|m| m.inside()) {
            rows.push(row("ride", format!("{} ({} posti)", tr.def(tv).name, tr.free(inf, id).max(0)), Command::Ride(id)));
        }
        return rows;
    }
    if afoot && bay > 0 {
        // the seats its men take (the powered armour two) out of the bay's `bay`
        let taken = tr.bay as i32 - tr.bay_left(inf);
        rows.push(row("board", (bay as i32 - taken).max(0).to_string(), Command::Board));
    }
    if afoot && let [s] = picked
        && let Some(tv) = tr.of_squad(*s).filter(|tv| tr.free(inf, tv.d.id) > 0)
    {
        rows.push(row("ride", format!("{} ({} posti)", tr.def(tv).name, tr.free(inf, tv.d.id)), Command::Ride(tv.d.id)));
    }
    // out of a building, and off a vehicle with it (js quickMenuItems: "Esci e scendi")
    let in_bld = men().any(|m| m.alive() && m.held.is_some());
    let on_veh = men().any(|m| m.riding().is_some());
    if in_bld {
        rows.push(row(if on_veh { "leave_and_off" } else { "leave" }, String::new(), Command::Unload));
    } else if on_veh {
        rows.push(row("get_off", String::new(), Command::Unload));
    }
    if men().any(|m| m.inside()) {
        rows.push(row("out_of_tank", String::new(), Command::Unload));
    }
    renumber(rows)
}

/// The rows numbered 1 to 9, top to bottom.
pub fn renumber(mut rows: Vec<OrderItem>) -> Vec<OrderItem> {
    for (i, r) in rows.iter_mut().enumerate() {
        r.key = if i < 9 { (i + 1).to_string() } else { String::new() };
    }
    rows
}

/// The rows of the menu held open on a raider, a man of ours, a building or the ground (js `quickMenuItems`), from the
/// orders' table `t`: the obvious order, then the table's rows held open on what is there that fit it, in the table's
/// order ("Ripiega sul carro" last). `name` gives a raider's role name.
pub fn menu_rows(t: &OrderTable, inf: &Infantry, what: Under, at: Vec2, face: Option<f32>, picked: &[usize], name: impl Fn((usize, usize)) -> String) -> Vec<OrderItem> {
    menu_rows_fill(t, inf, what, at, face, picked, name, Fill { flash_s: 4.0, flashes: 2, area_r: 12.0, roles: Vec::new() })
}

/// [`menu_rows`] with the numbers its descriptions fill in.
#[allow(clippy::too_many_arguments)]
pub fn menu_rows_fill(t: &OrderTable, inf: &Infantry, what: Under, at: Vec2, face: Option<f32>, picked: &[usize], name: impl Fn((usize, usize)) -> String, fill: Fill) -> Vec<OrderItem> {
    menu_rows_locked(t, inf, what, at, face, picked, name, fill, &[])
}

/// [`menu_rows_fill`] with the specials the men have not the level for yet (`locked`, [`locked_orders`]): grey, the
/// level that opens each, nothing done (design/soldati.md §5).
#[allow(clippy::too_many_arguments)]
pub fn menu_rows_locked(t: &OrderTable, inf: &Infantry, what: Under, at: Vec2, face: Option<f32>, picked: &[usize], name: impl Fn((usize, usize)) -> String, fill: Fill, locked: &[(String, u32)]) -> Vec<OrderItem> {
    let detail = |cmd: Command| match (cmd, what) {
        (Command::Attack(f) | Command::Suppress(f), _) => name(f),
        (Command::Garrison(..), Under::Building { occ, cap, .. }) => format!("{occ}/{cap}"),
        (Command::Storm(_), Under::Building { flashes, nades, .. }) if flashes + nades > 0 => storm_kit(flashes, nades),
        // the engineer's level 3: his charge is a shaped one by itself (design/soldati.md §5)
        (Command::Charge { .. }, _) if picked.iter().any(|&s| crate::systems::charges::sets_shaped(inf, s)) => " (cava)".into(),
        (Command::Escort(f), _) => inf.squads[f].name.clone(),
        (Command::Post { j, form, .. }, _) => formation::post_name(j, form).to_string(),
        _ => String::new(),
    };
    let first = primary(t, inf, what, at, face, picked);
    let tg = target(what);
    // the picked squads' specials that fit there, after the obvious order (they have no key: the director,
    // 2026-12-12); a sector's special not dragged looks from the squads toward the point, as deep as its row says
    let from = {
        let cs: Vec<Vec2> = picked.iter().filter_map(|&q| inf.squads.get(q).and_then(centre_of)).collect();
        (!cs.is_empty()).then(|| cs.iter().copied().sum::<Vec2>() / cs.len() as f32)
    };
    let specials = t
        .rows
        .iter()
        .filter(|r| r.is_special() && matches!(r.gesture, Gesture::Click | Gesture::Drag) && r.on(tg) && r.for_roles(fill.roles.iter().map(String::as_str)))
        // an equipment works by itself: its row only says, grey, what a level brings
        .filter(|r| !r.equip || locked_at(locked, &r.id).is_some())
        .filter_map(|r| {
            let dir = from.map_or(Vec2::Y, |f| (at - f).normalize_or(Vec2::Y));
            let face = face.or_else(|| (r.gesture == Gesture::Drag).then(|| dir.x.atan2(dir.y)));
            let tip = face.map(|f| at + Vec2::new(f.sin(), f.cos()) * r.depth_m.max(10.0));
            special_command(&r.id, inf, what, at, face, tip, picked).map(|c| (r.id.as_str(), c))
        });
    let held = t.rows_on(tg, Gesture::Hold).filter_map(|r| command(&r.id, inf, what, at, face, picked).map(|c| (c.id(), c)));
    let mut cmds: Vec<(&str, Command)> = Vec::new();
    for (id, c) in first.map(|c| (c.id(), c)).into_iter().chain(specials).chain(held) {
        if !cmds.iter().any(|x| x.1 == c && x.0 == id) && !(id == "storm" && cmds.iter().any(|x| x.1 == c)) {
            cmds.push((id, c));
        }
    }
    let rows = cmds
        .into_iter()
        .map(|(id, c)| {
            let mut it = item(t.row(id), &detail(c), c);
            it.desc = fill.desc(&it.desc);
            // a special the men have not the level for: grey, the level that opens it, nothing done
            if let Some(l) = locked_at(locked, id) {
                let name = crate::systems::jobs::JOB_LEVELS[l.min(3) as usize];
                (it.col, it.act) = (Color::srgb(0.45, 0.42, 0.38), OrderAct::Locked);
                it.label = format!("Liv.{l} · {}", t.row(id).short);
                it.desc = format!("Si apre al livello {l} ({name}) del mestiere. {}", it.desc);
            }
            it
        })
        .collect();
    renumber(rows)
}

/// The rows of a path's stop (js `menuItems` with append), from the orders' table `t`: stop `n` reached plainly,
/// without firing, into cover, or as an assault (the rows given with Shift).
pub fn stop_rows(t: &OrderTable, n: usize, at: Vec2, face: Option<f32>) -> Vec<OrderItem> {
    let rows = t.rows.iter().filter(|r| r.gesture == Gesture::Queue).filter_map(|r| ground_order(&r.id, at, face).map(|c| item(r, &n.to_string(), c))).collect();
    renumber(rows)
}

/// Marks a soldier's model: squad, man.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SoldierModel(pub usize, pub usize);

/// Marks the pause's frame and its banner.
#[derive(Component)]
pub struct PauseFrame;

/// Space: the tactical pause on and off (in play only; the automatic runs drive it themselves).
pub fn toggle_pause(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<RunMode>,
    mut vt: ResMut<Time<Virtual>>,
    mut view: ResMut<CommandView>,
    inf: Option<Res<Infantry>>,
    mission: Option<Res<crate::systems::mission::Mission>>,
    menu: Res<super::ordermenu::OrderMenu>,
    ui: Option<ResMut<super::interface::UiState>>,
) {
    // Space, or the tactical pause's button (interface v03)
    let clicked = ui.is_some_and(|mut u| std::mem::take(&mut u.want_tactical));
    if !matches!(*mode, RunMode::Play) || !(keys.just_pressed(KeyCode::Space) || clicked) {
        return;
    }
    // An open order menu takes Space (it sends the highlighted row).
    if menu.open.is_some() {
        return;
    }
    // The end screen keeps time stopped.
    if mission.is_some_and(|m| m.outcome != crate::systems::mission::Outcome::Playing) {
        return;
    }
    if vt.is_paused() {
        vt.unpause();
        let moving = inf.is_some_and(|i| i.squads.iter().any(|s| s.soldiers.iter().any(|m| !m.path.is_empty())));
        if moving {
            view.status = Some(("Ordini ricevuti".into(), 0.0));
        }
    } else {
        vt.pause();
    }
}

/// In the pause, WASD pans the camera (the tank does not drive while time is still).
pub fn pause_pan(cfg: Res<GameConfig>, keys: Res<ButtonInput<KeyCode>>, vt: Res<Time<Virtual>>, real: Res<Time<Real>>, mut rigs: Query<&mut RtsCamera>) {
    if !vt.is_paused() {
        return;
    }
    let axis = |p: KeyCode, n: KeyCode| f32::from(u8::from(keys.pressed(p))) - f32::from(u8::from(keys.pressed(n)));
    let (fwd, right) = (axis(KeyCode::KeyW, KeyCode::KeyS), axis(KeyCode::KeyD, KeyCode::KeyA));
    if fwd == 0.0 && right == 0.0 {
        return;
    }
    for mut rig in &mut rigs {
        let f = Vec2::new(-rig.yaw.sin(), -rig.yaw.cos());
        let r = Vec2::new(rig.yaw.cos(), -rig.yaw.sin());
        rig.focus += (f * fwd + r * right).normalize_or_zero() * cfg.command.pause_pan * real.delta_secs();
    }
}

/// Where each post of the tank's formation is (phase 6, slice 3; js `escortPoint` for the first squad on each): none
/// when the posts are off or there is no tank.
pub fn post_spots(cfg: &GameConfig, form: Formation, inf: &Infantry, tank: Option<&Tank>) -> Vec<Vec2> {
    let (Some(t), true) = (tank, cfg.infantry.form.posts > 0) else { return Vec::new() };
    let at = TankAt { pos: t.pos, heading: t.heading, half: cfg.tank.half_length_m, gun: t.turret_yaw };
    let n = formation::post_count(form, inf.ours().len());
    (0..n).map(|j| formation::escort_point(j, 0, at, form, n, cfg.infantry.radio_range_m, &cfg.infantry.form).at).collect()
}

/// The orders of the squads' card buttons (hud.rs [`super::hud::CardAsk`], the director's prototype of
/// 2026-12-07): ▲/▼ as B, ▶ as G, through the same way the keys give them (`key_command`, `aids::send`).
#[allow(clippy::too_many_arguments)]
pub fn card_orders(
    mut ask: ResMut<super::hud::CardAsk>,
    inf: Res<Infantry>,
    tr: Option<Res<Transports>>,
    mut tasks: ResMut<SquadTasks>,
    mut radio: ResMut<super::aids::RadioHold>,
    mut follow: ResMut<super::ordermenu::Following>,
    mut view: ResMut<CommandView>,
) {
    if ask.0.is_empty() {
        return;
    }
    let none = Transports::default();
    let tr = tr.as_deref().unwrap_or(&none);
    for (s, id) in std::mem::take(&mut ask.0) {
        let Some(cmd) = key_command(id, &inf, s, tr) else {
            view.status = Some((format!("{}: non può", inf.squads.get(s).map_or("Squadra", |q| q.name.as_str())), 0.0));
            continue;
        };
        if super::aids::send(&mut tasks, &mut radio, s, cmd) {
            follow.set(s, cmd == Command::Follow);
        }
    }
}

/// Selection and orders from the mouse and the keys, in play.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn squad_input(
    cfg: Res<GameConfig>,
    mode: Res<RunMode>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    vt: Res<Time<Virtual>>,
    controls: Res<PlayerControls>,
    tanks: Query<&Tank>,
    mut inf: ResMut<Infantry>,
    mut view: ResMut<CommandView>,
    (real, mut menu, mut follow): (Res<Time<Real>>, ResMut<super::ordermenu::OrderMenu>, ResMut<super::ordermenu::Following>),
    (mut battle, mut recon, enc, bl, jobs): (Option<ResMut<Battle>>, Option<ResMut<Recon>>, Option<Res<Encounters>>, Option<Res<Buildings>>, Option<Res<crate::systems::jobs::Jobs>>),
    (mut tasks, form, paint, tr, run, mut radio, mut vtasks): (
        ResMut<SquadTasks>,
        Res<TankFormation>,
        Res<super::paint::Paint>,
        Option<Res<Transports>>,
        Option<Res<crate::campaign::CampaignRun>>,
        ResMut<super::aids::RadioHold>,
        ResMut<transport::VehTasks>,
    ),
) {
    if !matches!(*mode, RunMode::Play) {
        return;
    }
    let none = Transports::default();
    let tr = tr.as_deref().unwrap_or(&none);
    // A people's window has the number keys.
    if enc.is_some_and(|e| e.open.is_some()) {
        return;
    }
    view.aim = None;
    view.aim_vehicles = false;
    // The order menu has the mouse and the keys while open, and until the buttons that worked it are up.
    if menu.busy() {
        if menu.swallow && !buttons.pressed(MouseButton::Left) && !buttons.pressed(MouseButton::Right) {
            menu.swallow = false;
        }
        return;
    }
    let tank_pos = tanks.single().map(|t| t.pos).ok();
    // orders are given in the pause and with the radio (F) held (js `ordersOn`)
    let paused = super::aids::orders_on(&vt);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let heard = |inf: &Infantry, s: usize| tank_pos.is_some_and(|p| inf.in_radio(s, p, &cfg.infantry));
    // A row of the full menu was sent: to every squad picked (js `issueOrder` to `selectedSquads`).
    if let Some((s, cmd)) = menu.sent.take() {
        let mut to = inf.picked();
        if to.is_empty() {
            to.push(s);
        }
        for q in to {
            if !heard(&inf, q) {
                if let Some(b) = battle.as_mut() {
                    b.say(&inf.squads[q].name, "Fuori portata radio: non vi sentiamo.");
                }
                continue;
            }
            // With V held the order waits for the go (aids.rs `send`).
            if !super::aids::send(&mut tasks, &mut radio, q, cmd) {
                continue;
            }
            // A post round the tank is "Seguimi" on that post; any other order ends it.
            follow.set(q, matches!(cmd, Command::Post { .. } | Command::Follow));
            if let Some(o) = recon.as_mut().and_then(|r| r.on.get_mut(q)) {
                *o = None;
            }
        }
    }
    // A squad picked, alone or with Shift beside the others (js ordermenu.js `selectSquad`).
    let pick = |inf: &mut Infantry, view: &mut CommandView, s: usize, add: bool| {
        let name = inf.squads[s].name.clone();
        if !inf.squads[s].soldiers.iter().any(|m| m.alive()) {
            view.status = Some((format!("{name}: nessuno risponde"), 0.0));
        } else if heard(inf, s) {
            inf.pick(Some(s), add);
            if !add {
                view.vehicles.clear();
            }
            view.status = Some((format!("{name} ai tuoi ordini"), 0.0));
        } else {
            inf.squads[s].picked = false;
            view.status = Some((format!("{name} fuori portata radio"), 0.0));
        }
    };
    // F1-F4 pick the squad of that block (Shift adds), H picks them all: in both modes (interface v03,
    // design/interfaccia-v01.md section 6)
    {
        let ours = inf.ours();
        // the key of the squad's own number (Infantry::number), the one on its block
        for (k, key) in SQUAD_KEYS.iter().enumerate() {
            if keys.just_pressed(*key)
                && let Some(s) = inf.by_number(k + 1)
            {
                pick(&mut inf, &mut view, s, shift);
            }
        }
        if keys.just_pressed(KeyCode::KeyH) {
            inf.pick(None, false);
            for &s in &ours {
                if heard(&inf, s) && inf.squads[s].soldiers.iter().any(|m| m.alive()) {
                    inf.pick(Some(s), true);
                }
            }
        }
    }
    // X in both modes, to the picked squads in the pause and to every squad else, those in radio reach (js squads.js
    // `quickSquads`, `quickPosture`, iteration 120).
    let tank_alive = tank_pos.is_some() && battle.as_ref().is_none_or(|b| b.tank_hp > 0.0);
    // The orders' keys (config/orders.toml; interface v03: C follow, or stop when they all follow; V get on or off):
    // in both modes, to the squads picked in radio reach, through `orders::give` like every order (with Ctrl held they
    // wait for the go).
    if tank_alive && orders_keys(true, &inf) {
        let roles = inf.selected.map(|s| squad_roles(&cfg, &inf, s)).unwrap_or_default();
        let mut row = keyed(&cfg.infantry.orders, |k| keys.just_pressed(k), &roles);
        let to: Vec<usize> = inf.picked().into_iter().filter(|&q| heard(&inf, q)).collect();
        if row.is_some_and(|r| r.id == "follow") && !to.is_empty() && to.iter().all(|&q| follow.on(q)) {
            row = cfg.infantry.orders.rows.iter().find(|r| r.id == "hold");
        }
        if let Some(row) = row.filter(|r| matches!(r.gesture, Gesture::Click | Gesture::Drag)) {
            // a role's special: armed, the next right click or drag gives it (the cursor shows it)
            let how = if row.gesture == Gesture::Drag { "trascina il settore" } else { "clicca dove" };
            view.status = Some((format!("{}: {how} (Esc annulla)", row.short), 0.0));
            view.armed = Some(row.id.clone());
        } else if let Some(row) = row {
            let (id, short) = (row.id.clone(), row.short.clone());
            let mut who = Vec::new();
            for q in inf.picked().into_iter().filter(|&q| heard(&inf, q)) {
                if let Some(cmd) = key_command(&id, &inf, q, tr)
                    && super::aids::send(&mut tasks, &mut radio, q, cmd)
                {
                    follow.set(q, cmd == Command::Follow);
                    who.push(inf.squads[q].name.clone());
                }
            }
            let line = if who.is_empty() { format!("{short}: nessuna squadra scelta può") } else { format!("{short}: {}", who.join(", ")) };
            view.status = Some((line, 0.0));
        }
    }
    let x = keys.just_pressed(KeyCode::KeyX);
    if tank_alive && x {
        match quick_squads(&inf, true, |s| heard(&inf, s)) {
            None => view.status = Some(("Nessuna squadra in portata radio".into(), 0.0)),
            Some(ts) => {
                if let Some(&first) = ts.first() {
                    let next = inf.squads[first].posture.next();
                    for &s in &ts {
                        inf.squads[s].posture = next;
                    }
                    let line = posture_line(&inf.squads[first].name, ts.len(), next);
                    if let Some(b) = battle.as_mut() {
                        b.say("Radio", &line);
                    }
                    view.status = Some((line, 0.0));
                }
            }
        }
    }
    // Z turns the pace of the same squads (design/percezione-informazione.md §4.1; interface v03), X their fire rule.
    if tank_alive && keys.just_pressed(KeyCode::KeyZ) {
        match quick_squads(&inf, true, |s| heard(&inf, s)) {
            None => view.status = Some(("Nessuna squadra in portata radio".into(), 0.0)),
            Some(ts) => {
                if let Some(&first) = ts.first() {
                    let next = inf.squads[first].pace.next();
                    for &s in &ts {
                        inf.squads[s].pace = next;
                    }
                    let line = pace_line(&inf.squads[first].name, ts.len(), next);
                    if let Some(b) = battle.as_mut() {
                        b.say("Radio", &line);
                    }
                    view.status = Some((line, 0.0));
                }
            }
        }
    }
    // with the radio on, the tank's own pointer holds the turret: the orders go where the radio's points
    let Some(mouse) = (if radio.on { radio.mouse } else { controls.mouse }) else { return };
    let at = mouse.xz();
    // A click on the tank formation's button over the cards is the button's (hud.rs).
    let on_button = form.button.is_some_and(|r| r.contains(paint.mouse)) || paint.over_ui();
    view.vehicles.retain(|&id| tr.by_id(id).is_some_and(|t| t.hit.alive()));
    if paused && buttons.just_pressed(MouseButton::Left) && !on_button {
        let hit = inf.squads.iter().enumerate().find_map(|(si, s)| {
            (s.side == Side::Player && s.soldiers.iter().any(|m| m.alive() && m.pos.distance(at) <= cfg.command.select_m)).then_some(si)
        });
        // one of our vehicles (design/orders.md section 6): on its body before the men riding it, then near it
        let body = tr.at_point(at, 0.0).map(|t| t.d.id);
        let veh = body.or_else(|| hit.is_none().then(|| tr.at_point(at, cfg.infantry.ride.pick_m).map(|t| t.d.id)).flatten());
        match (hit, veh) {
            (_, Some(id)) if body.is_some() || hit.is_none() => {
                if !shift {
                    inf.pick(None, false);
                    view.vehicles.clear();
                }
                if !view.vehicles.contains(&id) {
                    view.vehicles.push(id);
                }
                view.status = Some((format!("{} ai tuoi ordini", transport::call_sign(tr, &inf, id)), 0.0));
            }
            (Some(s), _) => pick(&mut inf, &mut view, s, shift),
            (None, _) if !shift => {
                inf.pick(None, false);
                view.vehicles.clear();
            }
            (None, _) => {}
        }
    }
    // Our vehicles picked alone: the right click, or the drag, gives them the order there; Z holds, G follows the
    // tank (design/orders.md section 6). With squads picked too they take the squads' order where it fits theirs.
    if paused && inf.selected.is_none() && !view.vehicles.is_empty() {
        let t = &cfg.infantry.orders;
        let key = keyed(t, |k| keys.just_pressed(k), &[]).and_then(|r| vehicle_key(t, &r.id));
        if let Some(cmd) = key {
            vtasks.0.extend(view.vehicles.iter().map(|&id| (id, cmd)));
        }
        if buttons.just_pressed(MouseButton::Right) {
            menu.hold = Some((real.elapsed_secs(), at));
            view.arrow = None;
        }
        let pt = menu.hold.map_or(at, |(_, p)| p);
        if menu.hold.is_some() && at.distance(pt) > cfg.command.drag_m {
            view.arrow = Some((pt, at));
        }
        let face = view.arrow.map(|(a, b)| (b - a).x.atan2((b - a).y));
        let what = what_under(&cfg, &inf, pt, tanks.single().ok(), tr, bl.as_deref(), form.form, &[]);
        view.aim = vehicle_command(t, what, pt, face);
        view.aim_vehicles = true;
        if menu.hold.is_some() && !buttons.pressed(MouseButton::Right) {
            menu.hold = None;
            view.arrow = None;
            if let Some(cmd) = view.aim {
                vtasks.0.extend(view.vehicles.iter().map(|&id| (id, cmd)));
                view.marker = Some((Vec3::new(pt.x, mouse.y, pt.y), OrderKind::Move, 0.0));
            }
        }
        return;
    }
    let Some(s) = inf.selected.filter(|_| paused) else {
        menu.hold = None;
        view.arrow = None;
        view.armed = None;
        return;
    };
    // what a right click would give here, for the cursor (aids.rs `draw_order_aids`): at the point held, or the pointer's
    {
        let pt = menu.hold.map_or(at, |(_, p)| p);
        let face = view.arrow.map(|(a, b)| (b - a).x.atan2((b - a).y));
        let picked = inf.picked();
        let what = what_under(&cfg, &inf, pt, tanks.single().ok(), tr, bl.as_deref(), form.form, &picked);
        let tip = view.arrow.map(|(_, b)| b);
        view.aim = match &view.armed {
            Some(id) => special_command(id, &inf, what, pt, face, tip, &picked).or(match id.as_str() {
                // a sector special before the drag: shown as it will be
                "supp_area" => Some(Command::SuppArea { at: pt, tip: pt, face: 0.0 }),
                "overwatch" => Some(Command::Overwatch { at: pt, face: 0.0 }),
                "ambush_vehicles" => Some(Command::AmbushVehicles { at: pt, face: 0.0 }),
                _ => None,
            }),
            None => primary(&cfg.infantry.orders, &inf, what, pt, face, &picked),
        };
    }
    if keys.just_pressed(KeyCode::Escape) && view.armed.take().is_some() {
        view.status = Some(("Speciale annullato".into(), 0.0));
    }
    // The order gesture (js play.js): the right button down on a point; dragged past `drag_m`, a bearing; held still
    // `menu_hold_s`, the menu for what is there; let go, the obvious order (with Shift, the menu of a path's stop).
    if buttons.just_pressed(MouseButton::Right) && !paint.over_ui() {
        menu.hold = Some((real.elapsed_secs(), at));
        view.arrow = None;
    }
    let Some((t0, p)) = menu.hold else { return };
    if at.distance(p) > cfg.command.drag_m {
        view.arrow = Some((p, at));
    }
    let face = view.arrow.map(|(a, b)| (b - a).x.atan2((b - a).y));
    let picked = inf.picked();
    let what = what_under(&cfg, &inf, p, tanks.single().ok(), tr, bl.as_deref(), form.form, &picked);
    let held = buttons.pressed(MouseButton::Right);
    let ground = Vec3::new(p.x, mouse.y, p.y);
    if held && face.is_none() && real.elapsed_secs() - t0 >= cfg.command.menu_hold_s {
        menu.hold = None;
        // the rows for getting on and off first (phase 6, slice 4), then the rest
        let table = &cfg.infantry.orders;
        let carry = carry_rows(table, &inf, tr, what, &picked, tr.bay);
        if what != Under::Tank {
            let roles = &cfg.role;
            let name = |(fs, fi): (usize, usize)| {
                let r = inf.squads.get(fs).and_then(|q| q.soldiers.get(fi)).map_or(0, |m| m.role);
                roles.get(r).map_or_else(|| "nemico".to_string(), |d| d.name.to_lowercase())
            };
            let gc = &cfg.infantry.garrison;
            let roles = picked.iter().flat_map(|&q| squad_roles(&cfg, &inf, q)).map(str::to_owned).collect();
            let locked = jobs.as_deref().filter(|j| j.ready).map_or(Vec::new(), |j| locked_orders(table, &cfg, &j.rules, &inf, &picked));
            let fill = Fill { flash_s: gc.flash_time_s, flashes: gc.flashes, area_r: cfg.ai.doctrine.area_r_m, roles };
            let mut rows = menu_rows_locked(table, &inf, what, p, None, &picked, name, fill, &locked);
            let last = rows.pop();
            rows.extend(carry);
            rows.extend(last);
            menu.want_items = Some(renumber(rows));
        } else if !carry.is_empty() {
            let ahead = recon.is_some().then(|| run.as_ref().map(|r| r.cat.r("tactics.recon_ahead") as f32)).flatten();
            menu.want_items = Some(renumber(carry.into_iter().chain(super::ordermenu::tank_items(table, ahead)).collect()));
        }
        menu.want = Some(s);
        return;
    }
    if held {
        return;
    }
    // Let go.
    menu.hold = None;
    let tip = view.arrow.take().map(|(_, b)| b);
    if shift {
        let n = picked.iter().map(|&q| inf.squads[q].stops.len() + 2).max().unwrap_or(2);
        menu.want_items = Some(stop_rows(&cfg.infantry.orders, n, p, face));
        menu.want = Some(s);
        return;
    }
    // A role's special armed with E: given here, on what is there, or said not to fit.
    if let Some(id) = view.armed.take() {
        let row = cfg.infantry.orders.row(&id);
        match special_command(&id, &inf, what, p, face, tip, &picked) {
            Some(cmd) => {
                for &q in picked.iter().filter(|&&q| heard(&inf, q)) {
                    if super::aids::send(&mut tasks, &mut radio, q, cmd) {
                        follow.set(q, false);
                    }
                }
                view.marker = Some((ground, OrderKind::Cover, 0.0));
                view.plan = radio.go.is_some();
            }
            None => {
                let how = if row.gesture == Gesture::Drag { "va trascinato un settore" } else { "non qui" };
                view.status = Some((format!("{}: {how}", row.short), 0.0));
            }
        }
        return;
    }
    // A sector dragged on open ground with a machine gunner among the squads picked: hold it, or keep it under fire
    // (js sectors.js `sectorMenuFor`, `sectorItems`; porting-gaps/ui-comandi.md row 19).
    let gunner = |q: usize| inf.squads[q].soldiers.iter().any(|m| m.alive() && cfg.role.get(m.role).is_some_and(|r| cfg.ai.sup.mg_roles.contains(&r.id)));
    if let (Some(f), Some(tip), Under::Ground) = (face, tip, what)
        && picked.iter().any(|&q| heard(&inf, q) && gunner(q))
        && let Some(hold) = primary(&cfg.infantry.orders, &inf, what, p, face, &picked)
    {
        let t = &cfg.infantry.orders;
        let fill = Fill { flash_s: 0.0, flashes: 0, area_r: cfg.ai.doctrine.area_r_m, roles: Vec::new() };
        let mut supp = item(t.row("supp_area"), "", Command::SuppArea { at: p, tip, face: f });
        supp.desc = fill.desc(&supp.desc);
        menu.want_items = Some(renumber(vec![item(t.row(hold.id()), "", hold), supp]));
        menu.want = Some(s);
        return;
    }
    match primary(&cfg.infantry.orders, &inf, what, p, face, &picked) {
        Some(cmd) => {
            for &q in picked.iter().filter(|&&q| heard(&inf, q)) {
                if super::aids::send(&mut tasks, &mut radio, q, cmd) {
                    follow.set(q, matches!(cmd, Command::Post { .. } | Command::Follow));
                }
            }
            // our vehicles picked beside the squads: theirs where it is (design/orders.md section 6)
            if let Some(vc) = vehicle_command(&cfg.infantry.orders, what, p, face) {
                vtasks.0.extend(view.vehicles.iter().map(|&id| (id, vc)));
            }
            let kind = match cmd {
                Command::Ground { kind, .. } => kind,
                _ => OrderKind::Move,
            };
            view.marker = Some((ground, kind, 0.0));
            view.plan = radio.go.is_some();
        }
        // no order of the table fits there
        None => {}
    }
}

/// The men: a model each (body and head in the role's colour), posed between the fixed steps, lower when they crouch,
/// hidden when dead. A man whose role changed (the sandbox's squads, src/systems/sandbox.rs) gets his model again.
#[allow(clippy::too_many_arguments)]
pub fn draw_soldiers(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    inf: Res<Infantry>,
    fixed: Res<Time<Fixed>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut made: Local<HashMap<SoldierModel, (Entity, usize)>>,
    mut q: Query<(&mut Transform, &mut Visibility, Option<&super::soldier_model::SoldierFitted>), With<SoldierModel>>,
    ramps: Option<Res<super::ramps::RampField>>,
) {
    let c = &cfg.command;
    let a = fixed.overstep_fraction();
    // a man stands on his column's top; where the ground is drawn as a ramp he is drawn on it (super::ramps)
    let drop = |p: Vec2| ramps.as_deref().map_or(0.0, |f| f.drop_m(p));
    for (si, squad) in inf.squads.iter().enumerate() {
        for (mi, m) in squad.soldiers.iter().enumerate() {
            let key = SoldierModel(si, mi);
            if let Some(&(old, role)) = made.get(&key)
                && role != m.role
            {
                commands.entity(old).despawn();
                made.remove(&key);
            }
            let (e, _) = *made.entry(key).or_insert_with(|| {
                let col = cfg.role.get(m.role).map_or(0x5b6b3a, |r| r.color);
                let mat = materials.add(StandardMaterial { base_color: super::tank_view::rgb(col), perceptual_roughness: 0.9, ..default() });
                let skin = materials.add(StandardMaterial { base_color: Color::srgb(0.78, 0.62, 0.48), perceptual_roughness: 0.9, ..default() });
                let [w, h, d] = c.body_m;
                let id = commands
                    .spawn((Transform::default(), Visibility::default(), key))
                    .with_children(|p| {
                        p.spawn((super::tank_view::StandIn, Mesh3d(meshes.add(Cuboid::new(w, h, d))), MeshMaterial3d(mat), Transform::from_xyz(0.0, h * 0.5, 0.0)));
                        p.spawn((
                            super::tank_view::StandIn,
                            Mesh3d(meshes.add(Cuboid::new(c.head_m, c.head_m, c.head_m))),
                            MeshMaterial3d(skin),
                            Transform::from_xyz(0.0, h + c.head_m * 0.5, 0.0),
                        ));
                    })
                    .id();
                (id, m.role)
            });
            let Ok((mut t, mut vis, fitted)) = q.get_mut(e) else { continue };
            // A man drawn from his model lies where he fell, his death played (src/presentation/soldier_model.rs);
            // the boxes vanish. One in the tank's bay is not seen.
            // A body past `corpse_stay_s` sinks into the ground, then is drawn no more (the director, 2026-12-20);
            // one torn apart by a blast is gone at once, one run over lies flattened (super::soldier_model::death_looks)
            let dead = !m.alive();
            let sink = if dead { corpse_sink(&cfg.infantry, m.dead_s) } else { Some(0.0) };
            let torn = dead && matches!(m.fell, Fell::Blast(k) if k >= cfg.soldier_model.blown_share);
            *vis = if m.inside() || !(m.alive() || fitted.is_some()) || sink.is_none() || torn { Visibility::Hidden } else { Visibility::Inherited };
            let p = m.prev.lerp(m.pos, a);
            t.translation = Vec3::new(p.x, m.y - drop(p) - sink.unwrap_or(0.0), p.y);
            t.rotation = Quat::from_rotation_y(m.heading);
            let flat = if dead && m.fell == Fell::Crushed { cfg.soldier_model.crush_flat_k } else { 1.0 };
            // the boxes stand as tall as the body that is struck; a model in the metres of its file (the director, 2026-12-28)
            t.scale = Vec3::new(1.0, if fitted.is_none() { cfg.infantry.figure(m).0 / (c.body_m[1] + c.head_m).max(0.1) } else { flat }, 1.0);
        }
    }
    // a place no man holds any more (one left his squad for his own, crate::systems::solo): its model is not seen
    for (key, &(e, _)) in made.iter() {
        if inf.squads.get(key.0).is_none_or(|q| q.soldiers.get(key.1).is_none())
            && let Ok((_, mut vis, _)) = q.get_mut(e)
        {
            *vis = Visibility::Hidden;
        }
    }
}

/// How far a body has sunk into the ground `dead_s` seconds after he fell, metres: none for `corpse_stay_s`, then down
/// to `corpse_sink_m` over `corpse_sink_s`; `None` once it is gone (no longer drawn).
pub fn corpse_sink(c: &crate::systems::infantry::InfantryCfg, dead_s: f32) -> Option<f32> {
    let t = dead_s - c.corpse_stay_s;
    if t >= c.corpse_sink_s {
        return None;
    }
    Some((t / c.corpse_sink_s.max(1e-3)).clamp(0.0, 1.0) * c.corpse_sink_m)
}

/// The picked squad's rings, paths and spots; the last order's marker; in the pause, Seguimi's posts round the tank.
#[allow(clippy::too_many_arguments)]
pub fn draw_squad_gizmos(
    cfg: Res<GameConfig>,
    inf: Res<Infantry>,
    map: Res<VoxelMap>,
    real: Res<Time<Real>>,
    mut view: ResMut<CommandView>,
    mut gizmos: Gizmos,
    (vt, tanks, form, tr): (Res<Time<Virtual>>, Query<&Tank>, Option<Res<TankFormation>>, Option<Res<Transports>>),
    ramps: Option<Res<super::ramps::RampField>>,
) {
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let drop = |p: Vec2| ramps.as_deref().map_or(0.0, |f| f.drop_m(p));
    let lift = Vec3::Y * 0.08;
    let y_at = |p: Vec2| rustline_ground(&map, p) - drop(p) + 0.08;
    // our vehicles picked: a ring round each, and the point it drives to (design/orders.md section 6)
    if let Some(tr) = tr.as_deref() {
        let ring = Color::srgb(1.0, 0.85, 0.2);
        for t in view.vehicles.iter().filter_map(|&id| tr.by_id(id)) {
            let at = Vec3::new(t.d.pos.x, y_at(t.d.pos), t.d.pos.y) + lift;
            gizmos.circle(Isometry3d::new(at, flat), t.d.rad + 0.6, ring);
            if let Some(g) = t.goal.filter(|g| g.distance(t.d.pos) > t.d.rad) {
                gizmos.line(at, Vec3::new(g.x, y_at(g), g.y) + lift, Color::srgba(1.0, 1.0, 1.0, 0.7));
            }
            // the sector it watches: its two edges and its far arc
            if let Some(transport::VehOrder::Move { sector: Some(s), .. }) = t.order {
                let p3 = |a: f32, r: f32| {
                    let p = s.at + Vec2::new(a.sin(), a.cos()) * r;
                    Vec3::new(p.x, y_at(p) + ORDER_LIFT_M, p.y)
                };
                let col = Color::srgba(1.0, 0.85, 0.2, 0.8);
                let (a0, a1) = (s.face - s.arc / 2.0, s.face + s.arc / 2.0);
                gizmos.line(p3(0.0, 0.0), p3(a0, s.depth), col);
                gizmos.line(p3(0.0, 0.0), p3(a1, s.depth), col);
                gizmos.linestrip((0..=16).map(|k| p3(a0 + (a1 - a0) * k as f32 / 16.0, s.depth)), col);
            }
        }
    }
    if let Some(s) = inf.selected.and_then(|s| inf.squads.get(s)) {
        let ring = Color::srgb(1.0, 0.85, 0.2);
        for m in s.soldiers.iter().filter(|m| m.alive()) {
            let at = Vec3::new(m.pos.x, m.y - drop(m.pos), m.pos.y) + lift;
            gizmos.circle(Isometry3d::new(at, flat), 0.55, ring);
            let mut from = at;
            for p in &m.path {
                let to = Vec3::new(p.x, y_at(*p), p.y);
                gizmos.line(from, to, Color::srgba(1.0, 1.0, 1.0, 0.7));
                from = to;
            }
            if let Some(d) = m.dest {
                // Under an eave the column's top is the roof: keep the diamond near the man's own height.
                let y = y_at(d);
                let c = Vec3::new(d.x, if (y - m.y).abs() > 1.5 { m.y + 0.08 } else { y }, d.y);
                let r = 0.35;
                gizmos.linestrip([c + Vec3::X * r, c + Vec3::Z * r, c - Vec3::X * r, c - Vec3::Z * r, c + Vec3::X * r], ring);
            }
        }
    }
    // Phase 6, slice 2: each picked squad's stops (a dashed way after the move under way) and the sector it holds;
    // the bearing being dragged.
    let at3 = |p: Vec2| Vec3::new(p.x, y_at(p) + ORDER_LIFT_M, p.y);
    for q in inf.picked().into_iter().filter_map(|s| inf.squads.get(s)) {
        let blue = Color::srgba(0.62, 0.85, 1.0, 0.9);
        let mut from = q.soldiers.iter().find(|m| m.alive()).and_then(|m| m.dest);
        for stop in &q.stops {
            if let Some(f) = from {
                gizmos.line(at3(f), at3(stop.at), blue);
            }
            gizmos.circle(Isometry3d::new(at3(stop.at), flat), 0.6, blue);
            from = Some(stop.at);
        }
        // the sector it holds is painted from its men's eyes (aids.rs `paint_sights`)
    }
    // Each order's mark on the ground while it lasts (design/orders.md section 1, the table's `mark`), in its squad's
    // colour: a point, an arrow to whom it is about, or the sector's fan; only for the squads picked, so the field is
    // not covered with every squad's marks (production/stato-gioco-2026-12-06.md problem 1).
    for s in inf.ours() {
        let q = &inf.squads[s];
        if !q.picked {
            continue;
        }
        let (Some(mark), Some(c)) = (q.mark, centre_of(q)) else { continue };
        let col = super::hud::sq_color(inf.number(s) - 1).with_alpha(0.95);
        draw_mark(&mut gizmos, &inf, mark, c, col, &at3);
    }
    // Phase 6, slice 3 (js hud.js drawEscortPosts): while orders are given every post of the tank's formation shows, an
    // empty one grey, each squad on a post in its colour, a second one further out.
    if let (true, Some(form), Ok(t)) = (super::aids::orders_on(&vt), form.as_deref(), tanks.single()) {
        let spots = post_spots(&cfg, form.form, &inf, Some(t));
        let at = TankAt { pos: t.pos, heading: t.heading, half: cfg.tank.half_length_m, gun: t.turret_yaw };
        let assign = formation::escort_assign(&inf, spots.len());
        for (j, p) in spots.iter().enumerate() {
            if !assign.iter().any(|a| a.1 == j) {
                gizmos.circle(Isometry3d::new(at3(*p), flat), POST_RING_M, Color::srgba(0.72, 0.7, 0.65, 0.55));
            }
        }
        for (s, j, k) in assign {
            let p = formation::escort_point(j, k, at, form.form, spots.len(), cfg.infantry.radio_range_m, &cfg.infantry.form).at;
            let col = super::hud::sq_color(inf.number(s) - 1);
            gizmos.circle(Isometry3d::new(at3(p), flat), POST_RING_M, col);
            gizmos.circle(Isometry3d::new(at3(p), flat), POST_RING_M * 0.8, col);
        }
    }
    if let Some((a, b)) = view.arrow {
        let gold = Color::srgb(1.0, 0.85, 0.2);
        gizmos.arrow(at3(a) + lift, at3(b) + lift, gold);
        // the sector being dragged (design/orders.md section 4): from where they will go, along the drag, as wide and
        // deep as the first squad picked holds it
        if let Some(s) = inf.selected {
            let (arc, depth) = drag_sector(&cfg, &inf, s);
            let face = (b - a).x.atan2((b - a).y);
            draw_mark(&mut gizmos, &inf, crate::systems::infantry::OrderMark::Sector { at: a, face, arc, depth }, a, gold.with_alpha(0.8), &at3);
        }
    }
    let dt = real.delta_secs();
    let plan = view.plan;
    if let Some((at, kind, t)) = view.marker.as_mut() {
        *t += dt;
        let k = 1.0 - *t / cfg.command.marker_s;
        if k <= 0.0 {
            view.marker = None;
        } else {
            let col = if plan {
                Color::srgba(0.6, 0.59, 0.56, k)
            } else if *kind == OrderKind::Cover {
                Color::srgba(0.4, 0.9, 1.0, k)
            } else {
                Color::srgba(1.0, 1.0, 1.0, k)
            };
            // on the drawn ground where it ramps, not the column's top it was picked on (src/presentation/ramps.rs)
            gizmos.circle(Isometry3d::new(*at + lift - Vec3::Y * drop(Vec2::new(at.x, at.z)), flat), 0.6 + (1.0 - k) * 1.6, col);
        }
    }
    if let Some((_, t)) = view.status.as_mut() {
        *t += dt;
        if *t > cfg.command.status_s {
            view.status = None;
        }
    }
}

/// The width (radians) and depth (metres) of the sector squad `s` would hold if dragged: its narrowest role's in the
/// orders' table, else "Presidia il settore"'s own (design/orders.md section 4).
pub fn drag_sector(cfg: &GameConfig, inf: &Infantry, s: usize) -> (f32, f32) {
    let t = &cfg.infantry.orders;
    let roles = inf.squads.get(s).into_iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.alive()).filter_map(|m| cfg.role.get(m.role)).map(|d| d.id.as_str());
    t.sector_for(t.row("move_watch"), roles)
}

/// Where squad `q`'s living men are, on average.
fn centre_of(q: &crate::systems::infantry::Squad) -> Option<Vec2> {
    let men: Vec<Vec2> = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
    (!men.is_empty()).then(|| men.iter().copied().sum::<Vec2>() / men.len() as f32)
}

/// Sector fans are drawn with this many segments along their arc.
const FAN_SEGS: usize = 16;

/// An order's mark (design/orders.md section 1) for a squad standing at `from`, in `col`; `at3` lifts a point of the
/// ground to where the marks are drawn.
fn draw_mark(gizmos: &mut Gizmos, inf: &Infantry, mark: crate::systems::infantry::OrderMark, from: Vec2, col: Color, at3: &impl Fn(Vec2) -> Vec3) {
    use crate::systems::infantry::{MarkTo, OrderMark};
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    match mark {
        OrderMark::Point(p) => {
            gizmos.circle(Isometry3d::new(at3(p), flat), 1.0, col);
            gizmos.circle(Isometry3d::new(at3(p), flat), 0.45, col);
            gizmos.line(at3(from), at3(p), col.with_alpha(col.alpha() * 0.35));
        }
        OrderMark::Arrow(to) => {
            let to = match to {
                MarkTo::Foe((s, i)) => inf.squads.get(s).and_then(|q| q.soldiers.get(i)).filter(|m| m.alive()).map(|m| m.pos),
                MarkTo::Squad(o) => inf.squads.get(o).and_then(centre_of),
            };
            if let Some(to) = to {
                gizmos.arrow(at3(from), at3(to), col);
            }
        }
        OrderMark::Sector { at, face, arc, depth } => {
            let dir = |a: f32| Vec2::new(a.sin(), a.cos());
            let (a0, a1) = (face - arc / 2.0, face + arc / 2.0);
            gizmos.line(at3(at), at3(at + dir(a0) * depth), col);
            gizmos.line(at3(at), at3(at + dir(a1) * depth), col);
            for ring in [depth, depth * 0.5] {
                let pts: Vec<Vec3> = (0..=FAN_SEGS).map(|i| at3(at + dir(a0 + arc * i as f32 / FAN_SEGS as f32) * ring)).collect();
                gizmos.linestrip(pts, if ring < depth { col.with_alpha(col.alpha() * 0.5) } else { col });
            }
            gizmos.circle(Isometry3d::new(at3(at), flat), 0.6, col);
        }
    }
}

fn rustline_ground(map: &VoxelMap, p: Vec2) -> f32 {
    crate::systems::infantry::ground_y(map, p)
}

/// The pause's frame: a blue tint, a yellow border, the banner; and the squad's line at the bottom.
pub fn spawn_pause_frame(mut commands: Commands, cfg: Res<GameConfig>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                border: UiRect::all(Val::Px(4.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BorderColor::all(Color::srgb(1.0, 0.85, 0.2)),
            BackgroundColor(Color::srgba(0.2, 0.35, 0.9, 0.08)),
            Visibility::Hidden,
            PauseFrame,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("PAUSA TATTICA"),
                TextFont { font_size: FontSize::Px(cfg.overlay.font_size * 1.6), ..default() },
                TextColor(Color::srgb(1.0, 0.85, 0.2)),
                Node { margin: UiRect::top(Val::Px(14.0)), ..default() },
            ));
        });
    commands.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(cfg.overlay.font_size), ..default() },
        TextColor(Color::srgb(0.95, 0.95, 0.85)),
        Node { position_type: PositionType::Absolute, bottom: Val::Px(10.0), left: Val::Px(12.0), ..default() },
        SquadLine,
    ));
}

/// Marks the squad's line.
#[derive(Component)]
pub struct SquadLine;

/// Shows the frame while paused; writes the squad's line.
pub fn show_pause_frame(
    cfg: Res<crate::config::GameConfig>,
    vt: Res<Time<Virtual>>,
    view: Res<CommandView>,
    inf: Option<Res<Infantry>>,
    mission: Option<Res<crate::systems::mission::Mission>>,
    mut frames: Query<&mut Visibility, With<PauseFrame>>,
    mut lines: Query<&mut Text, With<SquadLine>>,
) {
    let ended = mission.is_some_and(|m| m.outcome != crate::systems::mission::Outcome::Playing);
    for mut v in &mut frames {
        *v = if vt.is_paused() && !ended { Visibility::Inherited } else { Visibility::Hidden };
    }
    let Ok(mut text) = lines.single_mut() else { return };
    let t = &mut text.0;
    t.clear();
    if let Some(inf) = inf.as_deref() {
        for (i, s) in inf.squads.iter().enumerate() {
            let alive = s.soldiers.iter().filter(|m| m.alive()).count();
            let covered = s.soldiers.iter().filter(|m| m.alive() && m.crouch).count();
            if s.side != crate::systems::infantry::Side::Player {
                continue;
            }
            let order = match s.order {
                None => "in attesa",
                Some((OrderKind::Cover, _)) => "al riparo",
                Some((OrderKind::Move, _)) => "in marcia",
                Some((OrderKind::Assault, _)) => "all'assalto",
            };
            let pick = if inf.selected == Some(i) { " (selezionata)" } else { "" };
            // Its suppression (design/enemy-ai.md §7.4): the mean of the living, and the word when it counts.
            let sup = s.soldiers.iter().filter(|m| m.alive()).map(|m| m.sup).sum::<f32>() / alive.max(1) as f32;
            let word = match cfg.ai.sup.level(sup) {
                crate::systems::ai::SupLevel::Pinned => ", INCHIODATA",
                crate::systems::ai::SupLevel::Suppressed => ", soppressa",
                crate::systems::ai::SupLevel::Normal => "",
            };
            t.push_str(&format!("{}{pick}: {alive}/{} vivi, {order}, {covered} al coperto, soppressione {sup:.0}{word}\n", s.name, s.soldiers.len()));
        }
    }
    if let Some((s, _)) = &view.status {
        t.push_str(s);
        t.push('\n');
    }
    t.push_str("Spazio pausa tattica, F tenuto radio; F1-F4 o clic sinistro sceglie la squadra, H tutte, clic destro ordina, Maiusc aggiunge, Ctrl tenuto al mio via; Z andatura, X regola, C seguitemi, V sali o scendi; fuori pausa clic destro coassiale, Invio all'uscita");
}

/// The automatic squad run, `[squad_run]` in config/game.toml (`--squad <folder>`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SquadRunCfg {
    /// Real seconds after the start before the pause and the order (the map drawn, the camera settled).
    pub order_after_s: f32,
    /// Real seconds the pause lasts with the order on screen.
    pub resume_after_s: f32,
    /// Game seconds the men have to reach their spots.
    pub timeout_s: f32,
    /// The building the order goes to (a zone of the map's test row).
    pub focus_zone: String,
    /// The order's point: this many metres off the middle of the building's north wall.
    pub off_wall_m: f32,
    /// The camera's distance to the building and its yaw.
    pub cam_dist_m: f32,
    /// See `cam_dist_m`.
    pub cam_yaw_deg: f32,
    /// The world the run plays on, so it plays the same every time (0: a fresh one, as `[sim] seed`); its checks
    /// (men in cover by the house, the paces in their order, the rides) were set on this world's ground. A values file
    /// without it plays a fresh world.
    #[serde(default)]
    pub seed: u64,
}

/// Where the squad run is.
#[derive(Default)]
pub struct SquadRun {
    phase: u8,
    t0: f32,
    g0: f32,
    at: Vec2,
    exit_at: u32,
    pass: bool,
    /// The camera's point from phase 6, slice 3 (the tank, then the marching squad).
    focus: Option<Vec2>,
    /// P2: the four squads of the pace run, each with where it started, and the one being shot.
    paces: Vec<(usize, Vec2)>,
    shot_of: usize,
    n_before: usize,
    /// The clock starts again on the next frame, once the orders given in the pause are in (the fixed steps run before
    /// `Update` reads them, so a start in the same frame would give some runs a step without them).
    go: bool,
    /// The fixed clock when every man of the first squad had stood still: the clock stops there and runs one step
    /// more, then the cover is read, once the march has given each his cover where he stands (the soldiers' sense may
    /// stop a man after the march's step).
    arrived: Option<std::time::Duration>,
}

/// `--squad`: pause, pick the squad, order it to cover by the house, screenshot the orders, let time run, screenshot
/// the men at rest, print where they ended; then two more squads beside it, Prudente and Non sparare, the first and
/// the third picked (Shift), and a screenshot of the cards (phase 6); the order menu, a sector and a path of stops
/// (slice 2); every squad on "Seguimi" round the tank, Protezione then Colonna, and a squad marching as one body (slice
/// 3); the first squad given a jeep and the second a half-track, the first climbing on its jeep and the third into the
/// tank, the jeep driving its riders off, then all getting off (slice 4); exit (an error if fewer than two crouch in
/// cover, or nobody rode). Game time is counted in fixed steps and stands still until the order, so the run plays the
/// same on its world (`[squad_run] seed`) whatever the frame rate, while frames come at least as often as steps.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_squad_run(
    mode: Res<RunMode>,
    cfg: Res<GameConfig>,
    real: Res<Time<Real>>,
    mut vt: ResMut<Time<Virtual>>,
    frames: Res<bevy::diagnostic::FrameCount>,
    stats: Res<crate::core::FrameStats>,
    map: Option<Res<VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    mut orders: ResMut<SquadOrders>,
    mut view: ResMut<CommandView>,
    mut rigs: Query<&mut RtsCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<SquadRun>,
    (mut menu, mut tasks, mut follow, mut form, tanks, mut trs, mut fixed): (
        ResMut<super::ordermenu::OrderMenu>,
        ResMut<SquadTasks>,
        ResMut<super::ordermenu::Following>,
        ResMut<TankFormation>,
        Query<&Tank>,
        Option<ResMut<Transports>>,
        ResMut<Time<Fixed>>,
    ),
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let RunMode::Squad { dir, exit_after } = &*mode else { return };
    // The game's clock stands still until the order: the steps run while the window starts would hang on how fast
    // its first frames draw, and the patrols would stand elsewhere at the order each time.
    if st.phase == 0 && !vt.is_paused() {
        vt.pause();
    }
    let (Some(map), Some(mut inf)) = (map, inf) else { return };
    if std::mem::take(&mut st.go) {
        vt.unpause();
        st.g0 = fixed.elapsed_secs();
    }
    let r = &cfg.squad_run;
    let Some(z) = map.zones.iter().find(|z| z.name == r.focus_zone) else {
        eprintln!("rustline squadra: manca la zona {:?}", r.focus_zone);
        exit.write(AppExit::error());
        return;
    };
    let vm = map.voxel_m;
    let mid = Vec2::new((z.lo[0] + z.hi[0]) as f32, (z.lo[2] + z.hi[2]) as f32) * 0.5 * vm;
    for mut rig in &mut rigs {
        rig.focus = st.focus.unwrap_or(mid);
        rig.focus_y = z.base as f32 * vm;
        // The orders' shot (phase 6, slice 2) from higher up, so the sector and the stops read on the ground.
        rig.dist = r.cam_dist_m * if (30..40).contains(&st.phase) { PACE_SHOT_ZOOM } else if st.phase >= 21 { RIDE_SHOT_ZOOM } else if st.phase >= 9 { ORDERS_SHOT_ZOOM } else { 1.0 };
        rig.yaw = r.cam_yaw_deg.to_radians();
        rig.yaw_target = rig.yaw;
    }
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    let t = real.elapsed_secs();
    match st.phase {
        0 if t >= r.order_after_s => {
            vt.pause();
            st.at = Vec2::new(mid.x, z.lo[2] as f32 * vm - r.off_wall_m);
            inf.selected = Some(0);
            // the run's times were set with the squad at the run, the pace Normale had until P2
            inf.squads[0].pace = Pace::Run;
            orders.0.push(OrderRequest { squad: 0, kind: OrderKind::Cover, at: st.at });
            let y = crate::systems::infantry::ground_y(&map, st.at);
            view.marker = Some((Vec3::new(st.at.x, y, st.at.y), OrderKind::Cover, 0.0));
            st.t0 = t;
            st.phase = 1;
        }
        1 if t >= st.t0 + r.resume_after_s * 0.5 => {
            shot(&mut commands, "porting-p4-orders.png");
            st.phase = 2;
        }
        2 if t >= st.t0 + r.resume_after_s => {
            st.go = true;
            st.phase = 3;
        }
        3 => {
            let men = &inf.squads[0].soldiers;
            let g = fixed.elapsed_secs() - st.g0;
            if st.arrived.is_none() && (men.iter().all(|m| m.path.is_empty()) || g > r.timeout_s) {
                // exactly one step more, the game's clock stopped: the next frame runs it whatever its length
                st.arrived = Some(fixed.elapsed());
                vt.pause();
                let step = fixed.timestep();
                fixed.accumulate_overstep(step);
            }
            if st.arrived.is_some_and(|at| fixed.elapsed() > at) {
                shot(&mut commands, "porting-p4-cover.png");
                let crouched = men.iter().filter(|m| m.alive() && m.crouch && m.cover > 0).count();
                for (i, m) in men.iter().enumerate() {
                    println!(
                        "rustline squadra: uomo {} ({}) a ({:.1}, {:.1}), {:.1} m dall'ordine, riparo {}, {}",
                        i + 1,
                        cfg.role.get(m.role).map_or("?", |r| r.id.as_str()),
                        m.pos.x,
                        m.pos.y,
                        m.pos.distance(st.at),
                        m.cover,
                        if m.crouch { "accovacciato" } else { "in piedi" }
                    );
                }
                println!("rustline squadra: arrivati in {g:.1} s, {crouched} al coperto");
                println!("{}", crate::core::summary_line("squad", &stats.summary(), cfg.measure.budget_ms));
                st.pass = crouched >= 2;
                // the clock stays stopped while the pace squads are made and sent
                st.phase = 30;
            }
        }
        5 => {
            // Phase 6 of the port: more squads, each with its pace and fire rule, two of them picked.
            let near = inf.squads[0].soldiers.iter().find(|m| m.alive()).map_or(st.at, |m| m.pos);
            for (k, (role, n, posture)) in [("rifle", 3, (Pace::Crawl, Posture::Return)), ("mg", 2, (Pace::Slow, Posture::Hold))].into_iter().enumerate() {
                let at = near + Vec2::new(-4.0 - 4.0 * k as f32, 0.0);
                match inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, at, role, n, cfg.infantry.hp, crate::systems::infantry::Side::Player) {
                    Ok(s) => (inf.squads[s].pace, inf.squads[s].posture) = posture,
                    Err(e) => eprintln!("rustline squadra: {e}"),
                }
            }
            let ours = inf.ours();
            inf.pick(ours.first().copied(), false);
            inf.pick(ours.get(2).copied(), true);
            vt.pause();
            st.t0 = t;
            st.phase = 6;
        }
        6 if t >= st.t0 + 1.0 => {
            shot(&mut commands, "porting-fase6-squadre.png");
            for s in inf.ours() {
                let q = &inf.squads[s];
                println!("rustline squadra: {} · {} · {}{}", q.name, q.posture.names().0, q.pace.tag().0, if q.picked { " · scelta" } else { "" });
            }
            st.t0 = t;
            st.phase = 7;
        }
        // Phase 6, slice 2: two raiders ahead, the menu held open on one of them; then a sector for squad 1 and a path
        // of stops for squad 3, on screen in the pause.
        7 if t >= st.t0 + 0.5 => {
            let ours = inf.ours();
            let near = inf.squads[0].soldiers.iter().find(|m| m.alive()).map_or(st.at, |m| m.pos);
            let foe_at = near + Vec2::new(0.0, -14.0);
            match inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, foe_at, "r_rifle", 2, cfg.infantry.hp, crate::systems::infantry::Side::Raider) {
                Ok(b) => {
                    for m in &mut inf.squads[b].soldiers {
                        m.cool = f32::INFINITY;
                    }
                    inf.pick(ours.first().copied(), false);
                    let picked = inf.picked();
                    let what = Under::Foe((b, 0));
                    menu.want_items = Some(menu_rows(&cfg.infantry.orders, &inf, what, foe_at, None, &picked, |_| "predone".into()));
                    menu.want = ours.first().copied();
                }
                Err(e) => eprintln!("rustline squadra: {e}"),
            }
            st.t0 = t;
            st.phase = 8;
        }
        8 if t >= st.t0 + 1.0 => {
            shot(&mut commands, "porting-fase6-ordini-menu.png");
            st.t0 = t;
            st.phase = 9;
        }
        9 if t >= st.t0 + 0.5 => {
            menu.open = None;
            let ours = inf.ours();
            let near = inf.squads[0].soldiers.iter().find(|m| m.alive()).map_or(st.at, |m| m.pos);
            if let (Some(&a), Some(&c)) = (ours.first(), ours.get(2)) {
                // Toward the top of the screen (the camera looks along -z... the shot reads +z as up): a sector facing +z.
                tasks.0.push(TaskRequest { squad: a, cmd: Command::Ground { kind: OrderKind::Cover, at: near + Vec2::new(3.0, 5.0), face: Some(0.5), quiet: false, append: false } });
                for (k, (dx, dz)) in [(-5.0, 4.0), (-9.0, 9.0), (-6.0, 15.0)].into_iter().enumerate() {
                    let kind = if k == 2 { OrderKind::Assault } else { OrderKind::Move };
                    tasks.0.push(TaskRequest { squad: c, cmd: Command::Ground { kind, at: near + Vec2::new(dx, dz), face: None, quiet: k == 1, append: k > 0 } });
                }
                inf.pick(Some(a), false);
                inf.pick(Some(c), true);
            }
            st.t0 = t;
            st.phase = 10;
        }
        10 if t >= st.t0 + 1.0 => {
            shot(&mut commands, "porting-fase6-ordini-percorso.png");
            for s in inf.ours() {
                let q = &inf.squads[s];
                println!("rustline squadra: {} · {:?} · {} tappe · settore {}", q.name, q.task, q.stops.len(), q.sector.is_some());
            }
            st.t0 = t;
            st.phase = 11;
        }
        // Phase 6, slice 3: every squad on "Seguimi", the tank's formation Protezione: 8 s of play, then the posts in
        // the pause; then Colonna; then squad 1 sent 30 m off, caught on the way.
        11 if t >= st.t0 + 0.5 => {
            let tank = tanks.single().ok().map(|t| t.pos);
            st.focus = tank;
            for s in inf.ours() {
                follow.set(s, true);
                tasks.0.push(TaskRequest { squad: s, cmd: Command::Follow });
            }
            st.go = true;
            st.phase = 12;
        }
        12 | 15 if fixed.elapsed_secs() - st.g0 >= FORM_RUN_S => {
            vt.pause();
            st.t0 = t;
            st.phase += 1;
        }
        13 | 16 if t >= st.t0 + 0.5 => {
            let name = if st.phase == 13 { "porting-fase6-formazioni-protezione.png" } else { "porting-fase6-formazioni-colonna.png" };
            shot(&mut commands, name);
            if let Ok(tk) = tanks.single() {
                let spots = post_spots(&cfg, form.form, &inf, Some(tk));
                for (s, j, k) in crate::systems::formation::escort_assign(&inf, spots.len()) {
                    let q = &inf.squads[s];
                    let d = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos.distance(spots[j])).fold(0.0f32, f32::max);
                    println!("rustline squadra: {} · {} · posto {} ({}) · uomini entro {d:.1} m", q.name, form.name(cfg.infantry.form.posts > 0), crate::systems::formation::post_name(j, form.form), k);
                }
            }
            st.t0 = t;
            st.phase += 1;
        }
        14 if t >= st.t0 + 0.5 => {
            form.cycle();
            st.go = true;
            st.phase = 15;
        }
        17 if t >= st.t0 + 0.5 => {
            if let (Some(&a), Ok(tk)) = (inf.ours().first(), tanks.single()) {
                follow.set(a, false);
                let ahead = Vec2::new(tk.heading.sin(), tk.heading.cos());
                tasks.0.push(TaskRequest { squad: a, cmd: Command::Ground { kind: OrderKind::Move, at: tk.pos + ahead * FORM_MARCH_M, face: None, quiet: false, append: false } });
                inf.pick(Some(a), false);
            }
            st.go = true;
            st.phase = 18;
        }
        18 => {
            if let Some(p) = inf.ours().first().and_then(|&a| inf.squads[a].soldiers.iter().find(|m| m.alive())).map(|m| m.pos) {
                st.focus = Some(p);
            }
            if fixed.elapsed_secs() - st.g0 >= FORM_MARCH_S {
                vt.pause();
                st.t0 = t;
                st.phase = 19;
            }
        }
        19 if t >= st.t0 + 0.5 => {
            shot(&mut commands, "porting-fase6-formazioni-marcia.png");
            if let Some(&a) = inf.ours().first() {
                let men: Vec<String> = inf.squads[a].soldiers.iter().filter(|m| m.alive()).map(|m| format!("({:.1}, {:.1}) ×{:.2}", m.pos.x, m.pos.y, m.march_k)).collect();
                println!("rustline squadra: in marcia {}", men.join(" "));
            }
            st.t0 = t;
            st.phase = 20;
        }
        // Phase 6, slice 4: a jeep for the first squad, a half-track for the second; every squad off "Seguimi".
        20 if t >= st.t0 + 0.5 => {
            let ours = inf.ours();
            if let Some(tr) = trs.as_mut() {
                for (k, &s) in ours.iter().take(2).enumerate() {
                    tr.ask(s, if k == 0 { "jeep" } else { "htrack" });
                }
            }
            for &s in &ours {
                follow.set(s, false);
                crate::systems::formation::set_follow(&mut inf, s, false);
                inf.squads[s].pace = Pace::Run; // boarding is timed at the run
            }
            st.phase = 21;
        }
        // the first squad on its jeep, the third into the tank
        21 => {
            let ours = inf.ours();
            let jeep = ours.first().and_then(|&a| trs.as_ref().and_then(|tr| tr.of_squad(a)).map(|t| (a, t.d.id, t.d.pos)));
            if let Some((a, id, at)) = jeep {
                tasks.0.push(TaskRequest { squad: a, cmd: Command::Ride(id) });
                if let Some(&c) = ours.get(2) {
                    tasks.0.push(TaskRequest { squad: c, cmd: Command::Board });
                }
                inf.pick(Some(a), false);
                st.focus = Some(at);
                st.go = true;
                st.phase = 22;
            }
        }
        22 => {
            let ours = inf.ours();
            let on = |s: usize| matches!(inf.squads[s].task, crate::systems::orders::Task::Ride { done: true, .. });
            let inside = |s: usize| matches!(inf.squads[s].task, crate::systems::orders::Task::Inside | crate::systems::orders::Task::Free);
            let done = ours.first().is_some_and(|&a| on(a)) && ours.get(2).is_none_or(|&c| inside(c) && !inf.squads[c].soldiers.iter().any(|m| m.afoot() && m.moving()));
            if done || fixed.elapsed_secs() - st.g0 >= RIDE_BOARD_S {
                vt.pause();
                st.t0 = t;
                st.phase = 23;
            }
        }
        23 if t >= st.t0 + 0.5 => {
            shot(&mut commands, "porting-fase6-trasporti-a-bordo.png");
            let riders: usize = inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.riding().is_some()).count();
            let inside = crate::systems::transport::inside(&inf);
            let bay = trs.as_ref().map_or(0, |tr| tr.bay);
            println!("rustline squadra: trasporti · {riders} sui mezzi · {inside} nel carro (posti {bay})");
            st.pass &= riders > 0 && (bay == 0 || inside > 0);
            // the jeep drives its riders off, ahead of the tank
            let ours = inf.ours();
            if let (Some(&a), Ok(tk)) = (ours.first(), tanks.single()) {
                let to = tk.pos + Vec2::new(tk.heading.sin(), tk.heading.cos()) * RIDE_DRIVE_M;
                tasks.0.push(TaskRequest { squad: a, cmd: Command::Ground { kind: OrderKind::Move, at: to, face: None, quiet: false, append: false } });
            }
            st.go = true;
            st.phase = 24;
        }
        24 => {
            if let Some(p) = inf.ours().first().and_then(|&a| trs.as_ref().and_then(|tr| tr.of_squad(a))).map(|t| t.d.pos) {
                st.focus = Some(p);
            }
            if fixed.elapsed_secs() - st.g0 >= RIDE_DRIVE_S {
                vt.pause();
                st.t0 = t;
                st.phase = 25;
            }
        }
        25 if t >= st.t0 + 0.5 => {
            shot(&mut commands, "porting-fase6-trasporti-in-marcia.png");
            if let Some(tr) = trs.as_ref() {
                for v in &tr.list {
                    let on = crate::systems::transport::riders(&inf, v.d.id);
                    println!("rustline squadra: {} della {} a ({:.1}, {:.1}), {:.1} m/s, {on} a bordo", tr.def(v).name, inf.squads[v.squad].name, v.d.pos.x, v.d.pos.y, v.d.vs);
                }
            }
            for s in inf.ours() {
                tasks.0.push(TaskRequest { squad: s, cmd: Command::Unload });
            }
            st.go = true;
            st.phase = 26;
        }
        26 if fixed.elapsed_secs() - st.g0 >= RIDE_OFF_S => {
            // the shot looks at squad 1's men on the ground
            if let Some(p) = inf.ours().first().and_then(|&a| inf.squads[a].soldiers.iter().find(|m| m.alive()).map(|m| m.pos)) {
                st.focus = Some(p);
            }
            vt.pause();
            st.t0 = t;
            st.phase = 27;
        }
        27 if t >= st.t0 + 0.5 => {
            shot(&mut commands, "porting-fase6-trasporti-scesi.png");
            let aboard = inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.alive() && !m.afoot()).count();
            println!("rustline squadra: scesi · {aboard} ancora a bordo");
            st.pass &= aboard == 0;
            st.exit_at = frames.0 + exit_after;
            st.phase = 4;
        }
        // P2 (design/percezione-informazione.md §4.1), after the first order while the scene is quiet: four squads, one for
        // each pace, sent the same way; the play runs a few seconds, then a shot of each where it stands, and where each
        // got to is printed; then the four are taken away.
        30 => {
            st.n_before = inf.squads.len();
            if let Ok(tk) = tanks.single() {
                // behind the tank, away from where the raiders are
                let ahead = -Vec2::new(tk.heading.sin(), tk.heading.cos());
                let across = Vec2::new(ahead.y, -ahead.x);
                for (k, pace) in Pace::ALL.into_iter().enumerate() {
                    let at = tk.pos + ahead * PACE_AHEAD_M + across * (k as f32 - 1.5) * PACE_LANE_M;
                    match inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, at, "rifle", 2, cfg.infantry.hp, crate::systems::infantry::Side::Player) {
                        Ok(s) => {
                            inf.squads[s].pace = pace;
                            tasks.0.push(TaskRequest { squad: s, cmd: Command::Ground { kind: OrderKind::Move, at: at + ahead * PACE_GO_M, face: None, quiet: false, append: false } });
                            st.paces.push((s, at));
                        }
                        Err(e) => eprintln!("rustline squadra: {e}"),
                    }
                }
                st.go = true;
                st.phase = 31;
            }
        }
        31 if fixed.elapsed_secs() - st.g0 >= PACE_RUN_S => {
            vt.pause();
            st.shot_of = 0;
            st.phase = 32;
        }
        32 => {
            if let Some(&(s, _)) = st.paces.get(st.shot_of) {
                let men: Vec<Vec2> = inf.squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
                if !men.is_empty() {
                    st.focus = Some(men.iter().copied().sum::<Vec2>() / men.len() as f32);
                }
            }
            st.t0 = t;
            st.phase = 33;
        }
        33 if t >= st.t0 + 1.2 => {
            if let Some(name) = PACE_SHOTS.get(st.shot_of) {
                shot(&mut commands, name);
            }
            st.shot_of += 1;
            st.phase = if st.shot_of < st.paces.len() { 32 } else { 34 };
        }
        34 => {
            let mut went = Vec::new();
            for &(s, from) in &st.paces {
                let q = &inf.squads[s];
                let d = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos.distance(from)).sum::<f32>() / q.soldiers.iter().filter(|m| m.alive()).count().max(1) as f32;
                println!("rustline squadra: andatura {} · {d:.1} m in {PACE_RUN_S:.0} s", q.pace.name());
                went.push(d);
            }
            // each pace slower than the one before, the run first
            st.pass &= went.len() == Pace::ALL.len() && went.windows(2).all(|w| w[0] > w[1]);
            // the four squads go: the run goes on with the squads it had
            inf.squads.truncate(st.n_before);
            inf.pick(None, false);
            st.paces.clear();
            st.focus = None;
            vt.pause();
            st.phase = 5;
        }
        4 if frames.0 >= st.exit_at => {
            exit.write(if st.pass { AppExit::Success } else { AppExit::error() });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::{
        infantry::{Soldier, Squad},
        pathing::NavGrid,
    };

    /// Squads of ours at x = 1.5, 3.5, 5.5 and a raider band at 9.5.
    fn three() -> Infantry {
        let man = |x: f32| Soldier::new(0, Vec2::new(x, 2.5), 1.0, 0.0, 30.0);
        Infantry {
            squads: vec![
                Squad::new(Side::Player, vec![man(1.5)]),
                Squad::new(Side::Player, vec![man(3.5)]),
                Squad::new(Side::Raider, vec![man(9.5)]),
                Squad::new(Side::Player, vec![man(5.5)]),
            ],
            nav: NavGrid::flat(12, 1.0),
            selected: None,
            links: Default::default(),
        }
    }

    #[test]
    fn z_and_x_go_to_the_picked_squads_in_the_pause_and_to_all_in_radio_else() {
        // Arrange: squad 1 picked; squad 3 out of radio reach.
        let mut inf = three();
        inf.pick(Some(1), false);
        let heard = |s: usize| s != 3;
        // Act, assert: the pause, the picked one; driving, every living squad of ours that hears.
        assert_eq!(quick_squads(&inf, true, heard), Some(vec![1]));
        assert_eq!(quick_squads(&inf, false, heard), Some(vec![0, 1]));
        // The pause with none picked: all of them.
        inf.pick(None, false);
        assert_eq!(quick_squads(&inf, true, heard), Some(vec![0, 1]));
        // Only the deaf one picked: nobody hears it (js "Nessuna squadra in portata radio").
        inf.pick(Some(3), false);
        assert_eq!(quick_squads(&inf, true, heard), None);
    }

    #[test]
    fn x_says_the_new_posture_for_one_squad_or_for_all() {
        assert_eq!(posture_line("Fucilieri", 1, Posture::Hold), "Fucilieri: non sparare.");
        assert_eq!(posture_line("Fucilieri", 3, Posture::Return), "Tutte le squadre: rispondi al fuoco.");
        assert_eq!(pace_line("Fucilieri", 1, Pace::Crawl), "Fucilieri: andatura furtiva.");
    }

    fn cmd_cfg() -> CommandCfg {
        CommandCfg {
            pause_pan: 40.0,
            select_m: 1.5,
            marker_s: 0.9,
            status_s: 2.0,
            body_m: [0.5, 1.6, 0.3],
            head_m: 0.3,
            menu_hold_s: 0.35,
            menu_on_tank_m: 0.9,
            drag_m: 1.5,
            pick_foe_m: 2.0,
            post_pick_m: 1.6,
        }
    }

    #[test]
    fn the_menu_on_a_raider_attacks_suppresses_or_falls_back() {
        let t = OrderTable::builtin();
        // Arrange: squad 1 picked; the raider of squad 2 at (9.5, 2.5).
        let mut inf = three();
        inf.pick(Some(1), false);
        let picked = inf.picked();
        // Act
        let what = under(&inf, Vec2::new(9.0, 3.0), None, &cmd_cfg(), 2.0, &picked, (&[], Formation::Free));
        let rows = menu_rows(&t, &inf, what, Vec2::new(9.0, 3.0), None, &picked, |_| "predone".into());
        // Assert (js quickMenuItems on an enemy): attack first, the quick click's order too.
        assert_eq!(what, Under::Foe((2, 0)));
        assert_eq!(primary(&t, &inf, what, Vec2::ZERO, None, &picked), Some(Command::Attack((2, 0))));
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["Attacca: predone", "Soppressione su: predone", "Ripiega sul carro"]);
        assert_eq!(rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["1", "2", "3"]);
    }

    #[test]
    fn on_the_ground_a_plain_click_goes_into_cover_a_dragged_bearing_holds_a_sector_and_a_friend_can_be_escorted() {
        let t = OrderTable::builtin();
        // Arrange: squad 0 picked, whatever its pace; squad 3's man at (5.5, 2.5) is not picked.
        let mut inf = three();
        inf.pick(Some(0), false);
        inf.squads[0].pace = crate::systems::infantry::Pace::Run;
        let picked = inf.picked();
        let c = cmd_cfg();
        // Act, assert: open ground, a plain click goes into cover and the squad keeps its pace.
        let ground = Vec2::new(4.0, 9.0);
        let what = under(&inf, ground, Some(Vec2::new(11.0, 11.0)), &c, 2.0, &picked, (&[], Formation::Free));
        assert_eq!(what, Under::Ground);
        assert_eq!(primary(&t, &inf, what, ground, None, &picked), Some(Command::Ground { kind: OrderKind::Cover, at: ground, face: None, quiet: false, append: false }));
        assert_eq!(inf.squads[0].pace, crate::systems::infantry::Pace::Run);
        let rows = menu_rows(&t, &inf, what, ground, None, &picked, |_| String::new());
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["Vai qui, al riparo", "Assalto fin qui", "Imboscata qui", "Ripiega sul carro"], "the table's rows held open on the ground");
        // A bearing dragged: the sector there, into cover.
        let face = Some(1.0);
        assert_eq!(primary(&t, &inf, what, ground, face, &picked), Some(Command::Ground { kind: OrderKind::Cover, at: ground, face, quiet: false, append: false }));
        // On squad 3's man: the escort row; on the tank: the tank's own menu.
        let what = under(&inf, Vec2::new(5.5, 2.7), None, &c, 2.0, &picked, (&[], Formation::Free));
        assert_eq!(what, Under::Friend(3));
        assert!(menu_rows(&t, &inf, what, Vec2::new(5.5, 2.7), None, &picked, |_| String::new()).iter().any(|r| r.act == OrderAct::Task(Command::Escort(3))));
        assert_eq!(under(&inf, Vec2::new(11.0, 10.0), Some(Vec2::new(11.0, 11.0)), &c, 2.0, &picked, (&[], Formation::Free)), Under::Tank);
    }

    /// The director, 2026-12-12: the roles' specials have no key for now, the order menu gives them, the sectors'
    /// ones too (looking from the squad toward the point when nothing was dragged).
    #[test]
    fn the_roles_specials_come_from_the_menu_and_from_no_key() {
        // Arrange: squad 0 picked, the menu held on open ground north of it
        let t = OrderTable::builtin();
        let mut inf = three();
        inf.pick(Some(0), false);
        let picked = inf.picked();
        let ground = Vec2::new(4.0, 9.0);
        let fill = |role: &str| Fill { flash_s: 4.0, flashes: 2, area_r: 12.0, roles: vec![role.to_string()] };
        let acts = |role: &str| menu_rows_fill(&t, &inf, Under::Ground, ground, None, &picked, |_| String::new(), fill(role)).into_iter().map(|r| r.act).collect::<Vec<_>>();
        // Act
        let sniper = acts("sniper");
        let mg = acts("mg");
        let rifle = acts("rifle");
        // Assert: the sniper's overwatch and the gunner's fire on a sector, facing away from the squad
        let from = centre_of(&inf.squads[0]).expect("squad 0 stands");
        let away = (ground - from).normalize();
        let watch = sniper.iter().find_map(|a| match a {
            OrderAct::Task(Command::Overwatch { at, face }) => Some((*at, *face)),
            _ => None,
        });
        let (at, face) = watch.expect("the sniper's special in the menu");
        assert_eq!(at, ground);
        assert!((Vec2::new(face.sin(), face.cos()) - away).length() < 1e-3, "the sector looks from the squad toward the point");
        assert!(mg.iter().any(|a| matches!(a, OrderAct::Task(Command::SuppArea { .. }))), "the gunner's special in the menu");
        assert!(!rifle.iter().any(|a| matches!(a, OrderAct::Task(Command::Overwatch { .. } | Command::SuppArea { .. }))), "no one else's special");
        // no key gives a special
        for k in [KeyCode::KeyE, KeyCode::KeyT, KeyCode::KeyQ] {
            assert!(keyed(&t, |p| p == k, &["sniper", "mg", "rifle", "at", "medic", "scout"]).is_none_or(|r| !r.is_special()), "{k:?}");
        }
    }

    #[test]
    fn a_rifleman_storms_with_one_row_and_grey_rows_say_the_flashbangs_come_at_level_2_and_the_grenades_at_3() {
        // Arrange: the shipped orders, roles and powers (design/soldati.md §5: the flashbang at the rifleman's level 2,
        // the grenades at his level 3)
        let t = OrderTable::builtin();
        let cfg = GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).expect("the shipped config");
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).expect("the base data load");
        let rules = crate::systems::jobs::JobRules::from_content(&content);
        let mut inf = three();
        inf.squads[0].soldiers[0].role = cfg.role.iter().position(|r| r.id == "rifle").expect("a rifleman");
        let set = |inf: &mut Infantry, rank: u32| {
            let j = &mut inf.squads[0].soldiers[0].job;
            (j.rank, j.open, j.gated) = (rank, rules.open_mask("rifle", rank), true);
        };
        let fill = Fill { flash_s: 4.0, flashes: 2, area_r: 12.0, roles: vec!["rifle".into()] };
        // a house one raider holds, with the flashbangs and grenades the squad can throw (on_building: none before
        // their levels)
        let rows = |inf: &Infantry| {
            let flashes = if crate::systems::garrison::can_flash(inf, 0) { 2 } else { 0 };
            let nades = if crate::systems::garrison::grenadiers(inf, 0).is_empty() { 0 } else { 3 };
            let held = Under::Building { b: 0, occ: 1, cap: 6, foes: 1, flashes, nades };
            let locked = locked_orders(&t, &cfg, &rules, inf, &[0]);
            (locked.clone(), menu_rows_locked(&t, inf, held, Vec2::new(5.0, 5.0), None, &[0], |_| String::new(), fill.clone(), &locked))
        };
        // Act: a rifleman at level 1, 2, 3
        set(&mut inf, 1);
        let (locked1, rows1) = rows(&inf);
        let flash1 = crate::systems::garrison::can_flash(&inf, 0);
        set(&mut inf, 2);
        let (locked2, rows2) = rows(&inf);
        let flash2 = crate::systems::garrison::can_flash(&inf, 0);
        let nades2 = crate::systems::garrison::grenadiers(&inf, 0);
        set(&mut inf, 3);
        let (locked3, rows3) = rows(&inf);
        let nades3 = crate::systems::garrison::grenadiers(&inf, 0);
        // Assert: one storm row; at level 1 grey rows under it say the flashbangs come at level 2, the grenades at 3,
        // and do nothing
        let labels = |rows: &[OrderItem]| rows.iter().map(|r| r.label.clone()).collect::<Vec<_>>();
        let storms = |rows: &[OrderItem]| rows.iter().filter(|r| r.act == OrderAct::Task(Command::Storm(0))).count();
        assert_eq!(locked1, vec![("storm_flash".to_owned(), 2), ("storm_nades".to_owned(), 3)]);
        assert_eq!(labels(&rows1)[..3], ["Assalta l'edificio", "Liv.2 · Flashbang", "Liv.3 · Granate"], "{:?}", labels(&rows1));
        assert_eq!((rows1[1].act, rows1[2].act, storms(&rows1)), (OrderAct::Locked, OrderAct::Locked, 1));
        assert!(!flash1, "no flashbang thrown at the door");
        // at level 2 the flashbangs' grey row is gone: the storm throws them by itself, its row counts those left
        assert_eq!(locked2, vec![("storm_nades".to_owned(), 3)]);
        assert!(flash2 && nades2.is_empty(), "the flashbangs, no grenades yet");
        assert_eq!(labels(&rows2)[..2], ["Assalta l'edificio (flashbang 2)", "Liv.3 · Granate"], "{:?}", labels(&rows2));
        assert_eq!(storms(&rows2), 1);
        // at level 3 the grenades too: no grey row, the storm's row counts both
        assert!(locked3.is_empty() && rows3.iter().all(|r| r.act != OrderAct::Locked) && nades3 == [0]);
        assert_eq!((labels(&rows3)[0].as_str(), storms(&rows3)), ("Assalta l'edificio (flashbang 2, granate 3)", 1), "{:?}", labels(&rows3));
    }

    #[test]
    fn an_engineers_charge_is_a_shaped_one_from_his_level_3_and_before_a_grey_row_says_it_comes() {
        // Arrange: the shipped orders, roles and powers (design/soldati.md §5: the shaped charges at the engineer's
        // level 3, an equipment: no order of their own)
        let t = OrderTable::builtin();
        let cfg = GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).expect("the shipped config");
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).expect("the base data load");
        let rules = crate::systems::jobs::JobRules::from_content(&content);
        let mut inf = three();
        inf.squads[0].soldiers[0].role = cfg.role.iter().position(|r| r.id == "eng").expect("an engineer");
        let fill = Fill { flash_s: 4.0, flashes: 2, area_r: 12.0, roles: vec!["eng".into()] };
        let rows = |inf: &Infantry, rank: u32| {
            let mut inf = inf.clone();
            let j = &mut inf.squads[0].soldiers[0].job;
            (j.rank, j.open, j.gated) = (rank, rules.open_mask("eng", rank), true);
            let locked = locked_orders(&t, &cfg, &rules, &inf, &[0]);
            menu_rows_locked(&t, &inf, Under::Ground, Vec2::new(8.0, 8.0), None, &[0], |_| String::new(), fill.clone(), &locked)
        };
        let labels = |rows: &[OrderItem]| rows.iter().filter(|r| r.act == OrderAct::Locked || matches!(r.act, OrderAct::Task(Command::Charge { .. }))).map(|r| r.label.clone()).collect::<Vec<_>>();
        // Act
        let (l2, l3) = (rows(&inf, 2), rows(&inf, 3));
        // Assert: at level 2 the charge, and grey under it the shaped charges to come; at level 3 the charge is a
        // shaped one, no grey row
        assert_eq!(labels(&l2), ["Carica da demolizione", "Liv.3 · Cariche cave"], "{:?}", labels(&l2));
        assert_eq!(labels(&l3), ["Carica da demolizione (cava)"], "{:?}", labels(&l3));
    }

    #[test]
    fn a_house_under_the_point_is_entered_or_stormed_and_those_inside_can_come_out() {
        let t = OrderTable::builtin();
        // Arrange: a 6 x 6 m house at (2, 2) on a 12 m grid, squad 0 picked
        let mut inf = three();
        let c = crate::systems::garrison::GarrisonCfg::js();
        let rec = crate::world::plot::Building { x0: 2, z0: 2, w: 6, d: 6, g: 1, floors: 1, door: [0, 3] };
        let mut bl = Buildings::default();
        bl.list.push(crate::systems::garrison::Bld::new(&rec, c.cap).expect("a house"));
        let at = Vec2::new(5.0, 5.0);
        let what = Under::Building { b: 0, occ: 0, cap: 6, foes: 0, flashes: 2, nades: 0 };
        // Act / Assert: a free house is entered, its row says how full it is
        assert_eq!(primary(&t, &inf, what, at, None, &[0]), Some(Command::Garrison(0, None)));
        let rows = menu_rows(&t, &inf, what, at, None, &[0], |_| String::new());
        assert_eq!(rows[0].label, "Entra nell'edificio (0/6)");
        assert_eq!(rows.last().map(|r| r.label.as_str()), Some("Ripiega sul carro"));
        // a house the enemy holds is stormed, with the flashbangs left in the row
        let held = Under::Building { b: 0, occ: 1, cap: 6, foes: 1, flashes: 2, nades: 0 };
        assert_eq!(primary(&t, &inf, held, at, None, &[0]), Some(Command::Storm(0)));
        assert_eq!(menu_rows(&t, &inf, held, at, None, &[0], |_| String::new())[0].label, "Assalta l'edificio (flashbang 2)");
        // a man inside: "Esci dall'edificio" among the rows for getting out
        inf.squads[0].soldiers[0].held = Some(crate::systems::infantry::Held { b: 0, spot: at, y: 1.0, go: None });
        let out = carry_rows(&t, &inf, &Transports::default(), Under::Ground, &[0], 0);
        assert!(out.iter().any(|r| r.label == "Esci dall'edificio" && r.act == OrderAct::Task(Command::Unload)), "{:?}", out.iter().map(|r| &r.label).collect::<Vec<_>>());
        // the ground under a picked squad on its feet is not a house when no house is there
        assert_eq!(on_building(&inf, &bl, &c, Under::Ground, Vec2::new(11.0, 11.0), &[1]), Under::Ground);
    }

    #[test]
    fn the_keys_give_the_tables_orders_c_and_v_only() {
        // Arrange: the shipped table (design/orders.md section 5)
        let t = OrderTable::builtin();
        let on = |k: KeyCode| keyed(&t, |p| p == k, &["rifle"]).map(|r| r.id.as_str());
        // Act / Assert
        // interface v03 (design/interfaccia-v01.md section 6): C follows, V gets on or off; cover, ambush and hold
        // only in the menu
        assert_eq!(on(KeyCode::KeyC), Some("follow"));
        assert_eq!(on(KeyCode::KeyV), Some("board"));
        for free in [KeyCode::KeyG, KeyCode::KeyZ, KeyCode::KeyR, KeyCode::KeyB, KeyCode::KeyU, KeyCode::Backspace, KeyCode::KeyF, KeyCode::KeyX] {
            assert_eq!(on(free), None, "{free:?} gives no order of the table");
        }
    }

    #[test]
    fn a_key_order_goes_where_the_squad_stands() {
        // Arrange: squad 0, its men round (1.5, 1); no vehicle
        let inf = three();
        let tr = Transports::default();
        let at = {
            let men: Vec<Vec2> = inf.squads[0].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
            men.iter().copied().sum::<Vec2>() / men.len() as f32
        };
        // Act / Assert
        assert_eq!(key_command("follow", &inf, 0, &tr), Some(Command::Follow));
        assert_eq!(key_command("hold", &inf, 0, &tr), Some(Command::Hold));
        assert_eq!(key_command("ambush", &inf, 0, &tr), Some(Command::Ambush { at, face: None }));
        assert_eq!(key_command("move_cover", &inf, 0, &tr), Some(Command::Ground { kind: OrderKind::Cover, at, face: None, quiet: false, append: false }));
        assert_eq!(key_command("board", &inf, 0, &tr), None, "no seat in the tank and no transport");
        let mut bay = Transports::default();
        bay.bay = 4;
        assert_eq!(key_command("board", &inf, 0, &bay), Some(Command::Board));
        // the letters give orders only in the pause (or with F) and with a squad picked
        let mut picked = three();
        assert!(!orders_keys(true, &picked));
        picked.pick(Some(0), false);
        assert!(orders_keys(true, &picked) && !orders_keys(false, &picked));
    }

    #[test]
    fn a_stop_menu_offers_the_three_ways_to_get_there_each_appended() {
        let t = OrderTable::builtin();
        let rows = stop_rows(&t, 3, Vec2::new(1.0, 2.0), None);
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["Tappa 3: vai", "Tappa 3: vai al riparo", "Tappa 3: assalto"]);
        assert!(rows.iter().all(|r| matches!(r.act, OrderAct::Task(Command::Ground { append: true, .. }))), "all appended");
    }
}
