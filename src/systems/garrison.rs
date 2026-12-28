//! Buildings held and stormed (js/systems/garrison.js and squads.js `orderGarrison`, `enterBuilding`, `exitBuilding`,
//! `leaveBuilding`, `checkBuildings`; tactics.js `raiderRole` for the raiders; world.js `registerBuilding`,
//! `buildingWalls`, at commit 35266ce).
//!
//! - **The buildings** ([`Buildings`]): the houses the map registered (`MapLand::buildings`), each with its door, the
//!   spot one steps in from outside (`out`, 1.6 m out of the door), its places (every cell inside its walls), how many
//!   it holds (`garrison_cap`) and its standing walls at the start. The walkable grid knows which cells are whose
//!   (`NavGrid::bld`), so a man inside sees and fires through its walls, as from its windows.
//! - **Our squads** go in on an order ([`order_garrison`]): to the door, and in one by one, each to the best place
//!   against the enemy: toward it, with a line of fire, at his trade's height (the sniper high, the machine gun low;
//!   the floors and a flat roof count). Inside they aim better (`bld_acc`), are harder to hit (`bld_cover`) and take
//!   less of a bullet (`bld_taken`); every `bld_repos` s they move to better places. They come out on any other order
//!   or "Esci dall'edificio" ([`leave`]).
//! - **They leave on their own** when it burns (`bld_fire_leave` fires), when its walls fall under `bld_leave` with
//!   the enemy firing on it, and a building that loses most of its walls (`garrison_ruin`) throws them out, hurt.
//! - **The storm** ([`order_storm`]): a building the enemy holds is stormed: to the door, a flashbang in (stunned,
//!   they cannot fire and lose morale), then in; inside, the two sides fight at close quarters until one is gone.
//! - **The raiders**: a trained raider (quality > 1) pinning or flanking, with his target over 9 m off, takes a free
//!   building within `foe_bld_range` whose door is within his reach of the target, and fires from its windows; he
//!   gives up a door he cannot reach after `foe_bld_give` s, and leaves when the target goes past 1.4 × his reach
//!   (a camp's and a fort's stay).
//!
//! - **Their own sense** ([`sense`]): a squad of ours fighting on its own (holding, or arrived), trained enough
//!   (`ai_bld_level`), with raiders within 30 m, takes a free building within `ai_bld_range` by itself, at most every
//!   `ai_sense_cd` s.
//! - **An attack clicked** on a raider while inside ([`fire_from_building`]): they stay in and hit him from the
//!   windows when one of them can; dragged onto a building, its sector starts from that side of it ([`facade`]).
//! - **A rocket man** inside wants a window his rocket goes out of (`rocket_window`), and holds a rocket that would
//!   strike a wall on its way ([`rocket_clear`]; the raiders' in crate::horde::trades).

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    PlaySet,
    ai::{BandState, Part, Post},
    combat::{Battle, sees},
    fire::Fires,
    infantry::{Held, Infantry, InfantryCfg, OrderKind, Side, Soldier},
    jobs::{JobRules, Jobs},
    orders::{self, Sector, StormPhase, Task},
    pathing::{NavGrid, PathCfg},
};
use crate::{
    config::GameConfig,
    world::{MapLand, VoxelMap, brickmap::VoxelKind, plot},
};

/// The rules of the buildings (`[infantry.garrison]`, from `data/` rules `squads.*`, `jobs.*`, `tactics.*`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GarrisonCfg {
    /// Seconds between checks of every held building (`bld_tick`).
    pub tick_s: f32,
    /// How far the men inside look for the enemy to face (`bld_look`).
    pub look_m: f32,
    /// Seconds between their moves to better places (`bld_repos`).
    pub repos_s: f32,
    /// Share of its walls below which, under fire, they leave (`bld_leave`).
    pub leave: f32,
    /// Fires in it that make them leave (`bld_fire_leave`), and the morale they lose leaving (`bld_fire_mor`).
    pub fire_leave: u32,
    /// See `fire_leave`.
    pub fire_mor: f32,
    /// Close quarters: the chance a man inside hits an enemy inside each tick, × against a stunned one, the damage.
    pub cqb_hit: f32,
    /// See `cqb_hit`.
    pub cqb_stun_k: f32,
    /// See `cqb_hit`.
    pub cqb_dmg: f32,
    /// Flashbangs a squad has (`squad_flashes`), from how near the door one is thrown, its fuse, how long it stuns,
    /// the reach outside, the morale it takes.
    pub flashes: u32,
    /// See `flashes`.
    pub flash_throw_m: f32,
    /// See `flashes`.
    pub flash_fuse_s: f32,
    /// See `flashes`.
    pub flash_time_s: f32,
    /// See `flashes`.
    pub flash_r_m: f32,
    /// See `flashes`.
    pub flash_mor: f32,
    /// Grenades a squad has (`squad_nades`), thrown in a storm, one by each of its riflemen from his level 3
    /// (design/soldati.md §5, [`crate::systems::jobs::Power::Grenades`]): from the door's sill at the enemy inside, a
    /// burst of `nade_dmg` at its middle reaching `nade_blast` metres, `nade_bld` × a shell's harm to the building's
    /// voxels; the squad waits `nade_wait` seconds at the door for them before it goes in.
    pub nades: u32,
    /// See `nades`.
    pub nade_dmg: f32,
    /// See `nades`.
    pub nade_blast_m: f32,
    /// See `nades`.
    pub nade_bld: f32,
    /// See `nades`.
    pub nade_wait_s: f32,
    /// Seconds a storm may take before it is called off (`storm_time`).
    pub storm_s: f32,
    /// The most men one building takes (`garrison_cap`).
    pub cap: usize,
    /// Share of its walls left below which it throws its men out (`garrison_ruin`), and their damage (`garrison_hurt`).
    pub ruin: f32,
    /// See `ruin`.
    pub hurt: f32,
    /// Aim from a window (`bld_acc`), aim at a man behind one (`bld_cover`), what of a bullet gets through (`bld_taken`).
    pub acc: f32,
    /// See `acc`.
    pub cover: f32,
    /// See `acc`.
    pub taken: f32,
    /// A raider gives up a door after this many seconds (`foe_bld_give`), and takes a building this close (`foe_bld_range`).
    pub foe_give_s: f32,
    /// See `foe_give_s`.
    pub foe_range_m: f32,
    /// The height (m) each trade wants inside (`hpref_*`): the sniper, the anti-tank, the machine gun, the rest, the
    /// medic and the engineer.
    pub hpref: HashMap<String, f32>,
    /// Score lost a metre off that height (`h_off`), and never higher than `h_steep` × the distance to the enemy.
    pub h_off: f32,
    /// See `h_off`.
    pub h_steep: f32,
    /// Seconds a squad walks to the door before it gives up (`order_walk_max`).
    pub walk_max_s: f32,
    /// A rocket is launched only when its path is clear to within this of the target, metres (`rocket_clear_end`).
    pub rocket_clear_end: f32,
    /// Inside, the score of a window a rocket goes out of (`rocket_window`).
    pub rocket_window: f32,
    /// How far outside its wall a building's sector starts, metres (`bld_facade_out`).
    pub facade_out_m: f32,
    /// A squad of ours this trained (its men's average level, 0-9) takes a building on its own (`ai_bld_level`),
    /// one this near (`ai_bld_range`), at most every `ai_sense_cd` seconds.
    pub ai_level: f32,
    /// See `ai_level`.
    pub ai_range_m: f32,
    /// See `ai_level`.
    pub ai_sense_s: f32,
}

impl GarrisonCfg {
    /// The JS's values at 35266ce (data/base/rules), for the unit tests.
    pub fn js() -> Self {
        Self {
            tick_s: 1.0,
            look_m: 60.0,
            repos_s: 3.0,
            leave: 0.7,
            fire_leave: 2,
            fire_mor: 10.0,
            cqb_hit: 0.45,
            cqb_stun_k: 1.8,
            cqb_dmg: 30.0,
            flashes: 2,
            flash_throw_m: 4.0,
            flash_fuse_s: 1.2,
            flash_time_s: 4.0,
            flash_r_m: 4.0,
            flash_mor: 25.0,
            nades: 3,
            nade_dmg: 133.0,
            nade_blast_m: 2.0,
            nade_bld: 1.0,
            nade_wait_s: 2.0,
            storm_s: 40.0,
            cap: 6,
            ruin: 0.45,
            hurt: 12.0,
            acc: 1.2,
            cover: 0.55,
            taken: 0.7,
            foe_give_s: 20.0,
            foe_range_m: 18.0,
            hpref: [("sniper", 30.0), ("at", 4.5), ("mg", 1.5), ("rifle", 3.0), ("medic", 0.0), ("eng", 0.0)].into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
            h_off: 0.5,
            h_steep: 0.5,
            walk_max_s: 40.0,
            rocket_clear_end: 2.0,
            rocket_window: 6.0,
            facade_out_m: 0.6,
            ai_level: 4.0,
            ai_range_m: 14.0,
            ai_sense_s: 20.0,
        }
    }

    /// The height trade `role` wants (js `heightScore`: `hpref_<kind>`, the heavy machine gun as the machine gun, the
    /// rest as the rifle).
    pub fn pref(&self, role: &str) -> f32 {
        let k = if role == "hmg" { "mg" } else { role };
        self.hpref.get(k).or_else(|| self.hpref.get("rifle")).copied().unwrap_or(3.0)
    }
}

/// The height of a storey, metres (js garrison.js `bldLevels`: 3 m apart).
const STOREY_M: f32 = 3.0;
/// Seconds the floors read stay good (js `bldLevels`: kept 5 s).
const LEVELS_S: f32 = 5.0;
/// How near the spot outside the door, or the door, a man steps in (js squadUpkeep 'garrison': 1.8 m, 1.4 m).
const IN_OUT_M: f32 = 1.8;
/// See `IN_OUT_M`.
const IN_DOOR_M: f32 = 1.4;
/// Seconds after his last shot a man counts as under fire (js garrisonStep: 6 s).
const SHOT_S: f32 = 6.0;
/// How near the raiders a squad of ours takes a building on its own (js `squadSense`: 30 m).
const SENSE_FOES_M: f32 = 30.0;

/// A building soldiers can enter (js world.js `registerBuilding`).
#[derive(Clone, Debug, PartialEq)]
pub struct Bld {
    /// Its footprint's corner and sides, metres.
    pub x0: i32,
    /// See `x0`.
    pub z0: i32,
    /// See `x0`.
    pub w: i32,
    /// See `x0`.
    pub d: i32,
    /// Its ground floor's height and its walls' height, metres.
    pub g: f32,
    /// See `g`.
    pub h: f32,
    /// The door's centre, and the spot one steps in from, 1.6 m out of it.
    pub door: Vec2,
    /// See `door`.
    pub out: Vec2,
    /// The places inside: every cell within its walls, at its centre.
    pub slots: Vec<Vec2>,
    /// How many it takes.
    pub cap: usize,
    /// Its standing wall voxels at the start.
    pub walls0: u32,
    /// It lost most of its walls: nobody goes in.
    pub ruined: bool,
    /// The men inside (squad, man).
    pub occ: Vec<(usize, usize)>,
    levels: Vec<f32>,
    levels_t: f32,
    repos_t: f32,
}

impl Bld {
    /// The building of the map's record `b` (js `registerBuilding`): none under 3 × 3 m.
    pub fn new(b: &plot::Building, cap: usize) -> Option<Self> {
        if b.w < 3 || b.d < 3 {
            return None;
        }
        let [dx, dz] = b.door;
        let nx = if dx == 0 { -1.0 } else if dx == b.w - 1 { 1.0 } else { 0.0 };
        let nz = if nx != 0.0 { 0.0 } else if dz == 0 { -1.0 } else { 1.0 };
        let door = Vec2::new((b.x0 + dx) as f32 + 0.5, (b.z0 + dz) as f32 + 0.5);
        let slots: Vec<Vec2> = (1..b.d - 1).flat_map(|z| (1..b.w - 1).map(move |x| Vec2::new((b.x0 + x) as f32 + 0.5, (b.z0 + z) as f32 + 0.5))).collect();
        Some(Self {
            x0: b.x0,
            z0: b.z0,
            w: b.w,
            d: b.d,
            g: b.g as f32,
            h: b.floors.max(1) as f32 * STOREY_M,
            door,
            out: door + Vec2::new(nx, nz) * 1.6,
            cap: cap.min(slots.len()),
            slots,
            walls0: 0,
            ruined: false,
            occ: Vec::new(),
            levels: Vec::new(),
            levels_t: f32::NEG_INFINITY,
            repos_t: f32::NEG_INFINITY,
        })
    }

    /// Its centre, metres.
    pub fn centre(&self) -> Vec2 {
        Vec2::new(self.x0 as f32 + self.w as f32 / 2.0, self.z0 as f32 + self.d as f32 / 2.0)
    }

    /// Its standing wall voxels (js `buildingWalls`): the built voxels (not the ground's) of its outer ring of cells,
    /// from its ground floor to its walls' top.
    pub fn walls(&self, map: &VoxelMap) -> u32 {
        let k = (1.0 / map.voxel_m).round().max(1.0) as i32;
        let (y0, y1) = ((self.g / map.voxel_m).round() as i32, ((self.g + self.h) / map.voxel_m).round() as i32);
        let mut n = 0;
        for dz in 0..self.d {
            for dx in 0..self.w {
                if dx > 0 && dz > 0 && dx < self.w - 1 && dz < self.d - 1 {
                    continue;
                }
                for vz in 0..k {
                    for vx in 0..k {
                        let (x, z) = ((self.x0 + dx) * k + vx, (self.z0 + dz) * k + vz);
                        n += (y0..y1).filter(|&y| map.world.kind(map.world.get(x, y, z).0) == VoxelKind::Built).count() as u32;
                    }
                }
            }
        }
        n
    }

    /// Whether it has lost most of its walls (`ruin` of them left), and marks it ruined if so.
    pub fn check_ruin(&mut self, map: &VoxelMap, ruin: f32) -> bool {
        if !self.ruined && (self.walls(map) as f32) < self.walls0 as f32 * ruin {
            self.ruined = true;
        }
        self.ruined
    }
}

/// Whether the voxel at (x, y, z) metres is built (not air, not water).
fn solid(map: &VoxelMap, x: f32, y: f32, z: f32) -> bool {
    let v = map.voxel_m;
    matches!(map.world.get((x / v).floor() as i32, (y / v).floor() as i32, (z / v).floor() as i32).0, id if id != 0 && id != map.ids.water)
}

/// Where a man at `pos`, feet at `y`, launches a rocket at `t` (js unitstep.js `blastMuzzle`): 0.6 m toward it, risen
/// over his cover, a standing muzzle.
pub fn rocket_muzzle(pos: Vec2, y: f32, eye_m: f32, t: Vec2) -> Vec3 {
    let d = (t - pos).normalize_or(Vec2::Y) * 0.6;
    Vec3::new(pos.x + d.x, y + eye_m.max(1.5) - 0.2, pos.y + d.y)
}

/// Whether a rocket's straight path from `a` to `b` strikes nothing before the last `end_m` of it (js
/// `blastLineClear`, 10 cm steps: a wall is 25 cm thick). A man inside sees through his building's walls (the windows,
/// [`crate::systems::combat::sees`]), his rocket does not.
pub fn rocket_clear(map: &VoxelMap, a: Vec3, b: Vec3, end_m: f32) -> bool {
    let l = a.distance(b);
    let stop = l - end_m;
    let n = (stop / 0.1).ceil() as i32;
    (1..=n).all(|i| {
        let p = a.lerp(b, (i as f32 * 0.1).min(stop) / l);
        !solid(map, p.x, p.y, p.z)
    })
}

/// Whether a man can stand at spot `s` of `b`, `y` over its ground floor: a slab under his feet, room over it (js
/// `bldStand`).
pub fn stand(map: &VoxelMap, b: &Bld, s: Vec2, y: f32) -> bool {
    y == 0.0 || (solid(map, s.x, b.g + y - 0.2, s.y) && !solid(map, s.x, b.g + y + 0.6, s.y) && !solid(map, s.x, b.g + y + 1.4, s.y))
}

/// How much trade `role` likes standing `y` m up, facing `t` from `s` (js `heightScore`): its height, and never so
/// high the enemy is under his feet.
pub fn height_score(c: &GarrisonCfg, role: &str, y: f32, t: Option<Vec2>, s: Vec2) -> f32 {
    let mut sc = -(y - c.pref(role)).abs() * c.h_off;
    if let Some(t) = t {
        let top = t.distance(s) * c.h_steep;
        if y > top {
            sc -= (y - top) * c.h_off * 2.0;
        }
    }
    sc
}

/// The buildings of the map, the flashbangs on their fuses, the squads' flashbangs thrown.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Buildings {
    /// The buildings.
    pub list: Vec<Bld>,
    /// Which building each metre of the map stands in, its index + 1 (0 none), `x + n * z`.
    cells: Vec<u16>,
    n: [i32; 2],
    /// Flashbangs thrown: the building, where, and the fight second they go off.
    pub flashes: Vec<(usize, Vec2, f32)>,
    /// Flashbangs each squad has thrown.
    pub thrown: HashMap<usize, u32>,
    /// Flashbangs thrown (false) and gone off (true) since the sound last heard them, where.
    pub bangs: Vec<(Vec2, bool)>,
    /// Grenades each squad has thrown in its storms.
    pub nades: HashMap<usize, u32>,
    /// Grenades thrown this step, from where to where: the fixed step's system makes them rounds in flight.
    pub lobs: Vec<(Vec3, Vec3)>,
    /// When each squad of ours last took a building on its own (js `senseT`).
    pub sensed: HashMap<usize, f32>,
    /// The squads of ours on their way into a building by themselves ([`sense`]): each with its [`super::infantry::Squad::orders_n`]
    /// then, so any order after it makes the way the order's own.
    pub own: HashMap<usize, u32>,
    /// A door a raider gave up, and when (js `bldNo`, `bldNoT`).
    refused: HashMap<(usize, usize), (usize, f32)>,
    tick: f32,
}

impl Buildings {
    /// The buildings of the map's records, with their walls counted.
    pub fn new(map: &VoxelMap, recs: &[plot::Building], cfg: &GarrisonCfg) -> Self {
        let [nx, _, nz] = map.world.dims();
        let n = [(nx as f32 * map.voxel_m) as i32, (nz as f32 * map.voxel_m) as i32];
        let mut bl = Self { cells: vec![0; (n[0] * n[1]).max(0) as usize], n, ..Default::default() };
        for r in recs {
            let Some(mut b) = Bld::new(r, cfg.cap) else { continue };
            b.walls0 = b.walls(map).max(1);
            let id = bl.list.len() as u16 + 1;
            for z in b.z0.max(0)..(b.z0 + b.d).min(n[1]) {
                for x in b.x0.max(0)..(b.x0 + b.w).min(n[0]) {
                    bl.cells[(x + n[0] * z) as usize] = id;
                }
            }
            bl.list.push(b);
        }
        bl
    }

    /// Man `j` of squad `s` changed places with a man of another squad ([`crate::systems::solo::swap_men`]): what the
    /// buildings held of that place goes; the men after him keep theirs.
    pub fn forget(&mut self, s: usize, j: usize) {
        for b in &mut self.list {
            b.occ.retain(|&o| o != (s, j));
        }
        self.refused.remove(&(s, j));
    }

    /// Man `j` of squad `s` left it ([`crate::systems::solo`]): the men after him in it are one place lower.
    pub fn shift_out(&mut self, s: usize, j: usize) {
        for b in &mut self.list {
            b.occ.retain(|&o| o != (s, j));
            for o in b.occ.iter_mut().filter(|o| o.0 == s && o.1 > j) {
                o.1 -= 1;
            }
        }
        self.refused = std::mem::take(&mut self.refused).into_iter().filter(|(k, _)| *k != (s, j)).map(|((a, i), v)| ((a, if a == s && i > j { i - 1 } else { i }), v)).collect();
    }

    /// The building whose footprint holds `p` (metres), if any (js `buildingAt`).
    pub fn at(&self, p: Vec2) -> Option<usize> {
        let (x, z) = (p.x.floor() as i32, p.y.floor() as i32);
        if x < 0 || z < 0 || x >= self.n[0] || z >= self.n[1] {
            return None;
        }
        let k = self.cells[(x + self.n[0] * z) as usize];
        (k > 0).then(|| k as usize - 1)
    }

    /// The building under a point the pointer picked on it (js `buildingAt` on the voxel hit): the one whose footprint
    /// holds `p`, else the nearest whose footprint is within `pad` metres of it. The pointer's ray stops on the face of
    /// the voxel it meets, so a click on a wall facing +x or +z, or on the eaves past the walls, lands just outside the
    /// footprint.
    pub fn near(&self, p: Vec2, pad: f32) -> Option<usize> {
        if let Some(b) = self.at(p) {
            return Some(b);
        }
        let gap = |b: &Bld| {
            let lo = Vec2::new(b.x0 as f32, b.z0 as f32);
            let hi = lo + Vec2::new(b.w as f32, b.d as f32);
            (p - p.clamp(lo, hi)).length()
        };
        (0..self.list.len()).filter(|&b| gap(&self.list[b]) <= pad).min_by(|&a, &b| gap(&self.list[a]).total_cmp(&gap(&self.list[b])))
    }

    /// Marks each cell of the walkable grid with the building it stands in (`NavGrid::bld`).
    pub fn mark(&self, nav: &mut NavGrid) {
        let (w, d) = (nav.n[0], nav.n[1]);
        nav.bld = (0..w * d).map(|i| self.at(nav.centre(IVec2::new((i % w) as i32, (i / w) as i32))).map_or(0, |b| b as u16 + 1)).collect();
    }

    /// The heights over `b`'s ground floor a man can stand at (js `bldLevels`): the ground floor, each storey whose
    /// slab is there under 30 % of its places at least, and a flat roof; read from the voxels, kept `LEVELS_S`.
    pub fn levels(&mut self, map: &VoxelMap, b: usize, now: f32) -> Vec<f32> {
        let bb = &self.list[b];
        if !bb.levels.is_empty() && now - bb.levels_t < LEVELS_S {
            return bb.levels.clone();
        }
        let mut out = vec![0.0];
        let mut y = STOREY_M;
        while y <= bb.h + 0.01 {
            let ok = bb.slots.iter().filter(|&&s| stand(map, bb, s, y)).count();
            if ok as f32 >= bb.slots.len() as f32 * 0.3 {
                out.push(y);
            }
            y += STOREY_M;
        }
        let bb = &mut self.list[b];
        (bb.levels, bb.levels_t) = (out.clone(), now);
        out
    }
}

/// The best free place in building `b` for man `m` of trade `role` facing `t` (js `bldSlotFor`): toward `t`, at the
/// wall that faces it, at his trade's height, not across the house for a little better; among the best six of each
/// height, one with a line of fire to `t` wins. `used` are the places taken (spot, height).
#[allow(clippy::too_many_arguments)]
pub fn slot_for(bl: &mut Buildings, map: &VoxelMap, nav: &NavGrid, c: &GarrisonCfg, b: usize, m: &Soldier, role: &str, seed: usize, t: Option<Vec3>, used: &[(Vec2, f32)], now: f32) -> (Vec2, f32) {
    let levels = bl.levels(map, b, now);
    let bb = &bl.list[b];
    let (cx, r) = (bb.centre(), bb.w.max(bb.d) as f32 / 2.0);
    let my = m.held.map_or(0.0, |h| h.y - bb.g);
    let dir = t.map(|t| t.xz() - cx);
    let len = dir.map_or(1.0, |d| d.length().max(1e-3));
    let mut cand: Vec<(Vec2, f32, f32)> = Vec::new();
    for &s in &bb.slots {
        for &y in &levels {
            if used.iter().any(|&(us, uy)| us == s && uy == y) || !stand(map, bb, s, y) {
                continue;
            }
            let mut sc = height_score(c, role, y, t.map(|t| t.xz()), s) - s.distance(m.pos) * 0.15 - (y - my).abs() * 0.05;
            match dir {
                Some(d) => sc += (s - cx).dot(d) / len / r * 3.0,
                None => sc += (((seed * 7) as f32 + s.x * 13.0 + s.y * 31.0).rem_euclid(17.0) / 17.0) * 0.5,
            }
            cand.push((s, y, sc));
        }
    }
    if cand.is_empty() {
        return m.held.map_or((bb.slots[0], 0.0), |h| (h.spot, h.y - bb.g));
    }
    cand.sort_by(|a, b| b.2.total_cmp(&a.2));
    if let Some(t) = t {
        // a rocket man wants a window his rocket goes out of, not one he only sees from (js iteration 170)
        let rk = matches!(role, "at" | "r_rpg");
        let mut seen: HashMap<i32, u32> = HashMap::new();
        for cnd in &mut cand {
            let k = seen.entry((cnd.1 * 10.0) as i32).or_default();
            *k += 1;
            if *k > if rk { 12 } else { 6 } {
                continue;
            }
            if !sees(nav, Vec3::new(cnd.0.x, bb.g + cnd.1 + 1.5, cnd.0.y), t) {
                continue;
            }
            cnd.2 += 4.0;
            if rk && rocket_clear(map, rocket_muzzle(cnd.0, bb.g + cnd.1, 1.5, t.xz()), t, c.rocket_clear_end) {
                cnd.2 += c.rocket_window;
            }
        }
        cand.sort_by(|a, b| b.2.total_cmp(&a.2));
    }
    (cand[0].0, cand[0].1)
}

/// The enemy of `side` that matters for building `b` (js `bldThreat`): for ours, the nearest raider within `look_m`
/// one of the men inside sees; for the raiders, where their band last knew a foe, within `look_m`. At chest height.
pub fn threat(bl: &Buildings, inf: &Infantry, battle: &Battle, c: &GarrisonCfg, b: usize, side: Side) -> Option<Vec3> {
    let bb = &bl.list[b];
    let cx = bb.centre();
    match side {
        Side::Player => {
            let eyes: Vec<Vec3> = bb.occ.iter().filter_map(|&(s, i)| inf.squads.get(s)?.soldiers.get(i)).map(|m| Vec3::new(m.pos.x, m.y + 1.5, m.pos.y)).collect();
            inf.squads
                .iter()
                .filter(|q| q.side == Side::Raider)
                .flat_map(|q| q.soldiers.iter().filter(|m| m.on_field() && m.held.is_none_or(|h| h.b != b)))
                .map(|m| Vec3::new(m.pos.x, m.y + 1.15, m.pos.y))
                .filter(|p| p.xz().distance(cx) < c.look_m && eyes.iter().any(|&e| sees(&inf.nav, e, *p)))
                .min_by(|a, b| a.xz().distance(cx).total_cmp(&b.xz().distance(cx)))
        }
        Side::Raider => {
            let s = bb.occ.first()?.0;
            let band = battle.bands.iter().find(|x| x.squad == s)?;
            let at = band.contact?.at;
            (at.distance(cx) < c.look_m).then(|| Vec3::new(at.x, inf.nav.cell_at(at).map_or(bb.g, |q| inf.nav.top[q.x as usize + inf.nav.n[0] * q.y as usize]) + 1.15, at.y))
        }
    }
}

/// Where a man of squad `s` in building `b` should face (js sectors.js `bldAim`): the threat, unless his squad holds
/// a sector the threat is not in; then a point `look_m` / 2 along the sector.
fn aim(inf: &Infantry, bl: &Buildings, c: &GarrisonCfg, b: usize, s: usize, t: Option<Vec3>) -> Option<Vec3> {
    // an attack from the windows: the raider clicked (js iteration 124)
    if let Task::Garrison { focus: Some((fs, fi)), .. } | Task::Garrisoned { focus: Some((fs, fi)), .. } = inf.squads[s].task
        && let Some(f) = inf.squads.get(fs).and_then(|q| q.soldiers.get(fi)).filter(|f| f.on_field())
    {
        return Some(Vec3::new(f.pos.x, f.y + 1.15, f.pos.y));
    }
    let Some(w) = inf.squads[s].sector.filter(|_| matches!(inf.squads[s].task, Task::Garrison { .. } | Task::Garrisoned { .. })) else { return t };
    if t.is_some_and(|t| w.holds(t.xz())) {
        return t;
    }
    let p = w.at + Vec2::new(w.face.sin(), w.face.cos()) * c.look_m * 0.5;
    Some(Vec3::new(p.x, bl.list[b].g + 1.15, p.y))
}

/// The places taken in building `b`, but man `skip`'s.
fn used(inf: &Infantry, bl: &Buildings, b: usize, skip: (usize, usize)) -> Vec<(Vec2, f32)> {
    let g = bl.list[b].g;
    bl.list[b].occ.iter().filter(|&&k| k != skip).filter_map(|&(s, i)| inf.squads.get(s)?.soldiers.get(i)?.held).map(|h| (h.spot, h.y - g)).collect()
}

/// Whether a man of `role` goes into building `b`: any man any building but the powered armour, 1.8 m wide, only one
/// whose both sides are his `house_min_m` (design/ratti-nuove-unita.md §2, a proposal).
pub fn fits(role: Option<&super::infantry::RoleDef>, b: &Bld) -> bool {
    role.is_none_or(|r| b.w.min(b.d) as f32 >= r.house_min_m)
}

/// The places above building `b`'s ground floor, as taken for a man who keeps to it (the powered armour: no stairs,
/// no roof), none for anyone else.
fn upstairs(bl: &mut Buildings, map: &VoxelMap, b: usize, role: Option<&super::infantry::RoleDef>, now: f32) -> Vec<(Vec2, f32)> {
    if role.is_none_or(|r| r.house_min_m <= 0.0) {
        return Vec::new();
    }
    let levels = bl.levels(map, b, now);
    let ground = levels.iter().copied().fold(f32::INFINITY, f32::min);
    bl.list[b].slots.iter().flat_map(|&s| levels.iter().filter(|&&y| y > ground).map(move |&y| (s, y))).collect()
}

/// Man (s, i) goes into building `b`, at the best place against the enemy his side faces (js `enterBuilding`); not
/// one it does not fit ([`fits`]).
pub fn enter(inf: &mut Infantry, bl: &mut Buildings, map: &VoxelMap, cfg: &GameConfig, battle: &Battle, b: usize, (s, i): (usize, usize)) {
    let c = &cfg.infantry.garrison;
    let side = inf.squads[s].side;
    let me = cfg.role.get(inf.squads[s].soldiers[i].role);
    if !fits(me, &bl.list[b]) {
        return;
    }
    let t = aim(inf, bl, c, b, s, threat(bl, inf, battle, c, b, side));
    let mut taken = used(inf, bl, b, (s, i));
    taken.extend(upstairs(bl, map, b, me, battle.t));
    let m = &inf.squads[s].soldiers[i];
    let role = cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str()).to_owned();
    let (spot, y) = slot_for(bl, map, &inf.nav, c, b, m, &role, s * 16 + i, t, &taken, battle.t);
    let g = bl.list[b].g;
    let m = &mut inf.squads[s].soldiers[i];
    m.held = Some(Held { b, spot, y: g + y, go: None });
    (m.pos, m.prev, m.y, m.dest, m.to_bld) = (spot, spot, g + y, None, None);
    m.path.clear();
    bl.list[b].occ.push((s, i));
}

/// Man (s, i) comes out by the door of the building he holds, the `k`-th of those coming out (js `exitBuilding`).
pub fn exit(inf: &mut Infantry, bl: &mut Buildings, pc: &PathCfg, ic: &InfantryCfg, (s, i): (usize, usize), k: usize) {
    let Some(h) = inf.squads[s].soldiers[i].held else { return };
    let b = &mut bl.list[h.b];
    b.occ.retain(|&o| o != (s, i));
    let a = k as f32 * std::f32::consts::TAU / 6.0;
    let want = b.out + Vec2::new(a.cos(), a.sin()) * if k == 0 { 0.0 } else { 0.9 };
    let taken: Vec<Vec2> = inf.squads.iter().flat_map(|q| q.soldiers.iter().filter(|m| m.afoot() && m.held.is_none()).map(|m| m.pos)).collect();
    let p = super::infantry::claim_spot(&inf.nav, pc, want, &taken, ic).unwrap_or(b.out);
    let m = &mut inf.squads[s].soldiers[i];
    m.held = None;
    (m.pos, m.prev, m.dest) = (p, p, None);
    m.path.clear();
}

/// Everyone of squad `s` inside a building comes out by its door (js `leaveBuilding`). Returns how many.
pub fn leave(inf: &mut Infantry, bl: &mut Buildings, pc: &PathCfg, ic: &InfantryCfg, s: usize) -> usize {
    let ins: Vec<usize> = (0..inf.squads[s].soldiers.len()).filter(|&i| inf.squads[s].soldiers[i].alive() && inf.squads[s].soldiers[i].held.is_some()).collect();
    for (k, &i) in ins.iter().enumerate() {
        exit(inf, bl, pc, ic, (s, i), k);
    }
    if matches!(inf.squads[s].task, Task::Garrison { .. } | Task::Garrisoned { .. } | Task::Storm { .. }) {
        inf.squads[s].task = Task::Free;
    }
    ins.len()
}

/// The enemies of `side` in building `b`, alive (js `bldFoes`).
pub fn foes_in(inf: &Infantry, bl: &Buildings, b: usize, side: Side) -> usize {
    bl.list[b].occ.iter().filter(|&&(s, i)| inf.squads[s].side != side && inf.squads[s].soldiers[i].alive()).count()
}

/// Sends squad `s` into building `b` (js `orderGarrison`): to its door, and in. Its men already in another building
/// come out first; those already in this one stay at their windows. Returns the radio's line.
pub fn order_garrison(inf: &mut Infantry, bl: &mut Buildings, map: &VoxelMap, cfg: &GameConfig, s: usize, b: usize) -> Option<String> {
    let (ic, pc, c) = (&cfg.infantry, &cfg.pathing, &cfg.infantry.garrison);
    if bl.list.get_mut(b)?.check_ruin(map, c.ruin) {
        return Some("È crollato, lì dentro non si entra.".into());
    }
    bl.own.remove(&s);
    let men: Vec<usize> = (0..inf.squads[s].soldiers.len()).filter(|&i| inf.squads[s].soldiers[i].afoot()).collect();
    if men.is_empty() {
        return Some("Non possiamo entrare.".into());
    }
    if men.iter().all(|&i| inf.squads[s].soldiers[i].held.is_some_and(|h| h.b == b)) {
        return Some("Siamo già dentro.".into());
    }
    for (k, &i) in men.iter().enumerate() {
        if inf.squads[s].soldiers[i].held.is_some_and(|h| h.b != b) {
            exit(inf, bl, pc, ic, (s, i), k);
        }
    }
    let out = bl.list[b].out;
    for &i in &men {
        let nav = &inf.nav;
        let m = &mut inf.squads[s].soldiers[i];
        if m.held.is_none() {
            m.go_to(nav, pc, out);
        }
    }
    inf.squads[s].task = Task::Garrison { b, walked_s: 0.0, focus: None };
    inf.squads[s].tick = 0.0;
    Some("Entriamo nell'edificio!".into())
}

/// The middle of building `b`'s side that faces along `face`, `out` m outside its wall (js sectors.js `bldFacade`):
/// where its men fire from on that side. One of four points, so the sector's apex moves only when the bearing swings
/// round to another side.
pub fn facade(b: &Bld, face: f32, out: f32) -> Vec2 {
    let (s, c) = face.sin_cos();
    let (hx, hz) = (b.w as f32 / 2.0, b.d as f32 / 2.0);
    let m = b.centre();
    if s.abs() * hz > c.abs() * hx { Vec2::new(m.x + s.signum() * (hx + out), m.y) } else { Vec2::new(m.x, m.y + c.signum() * (hz + out)) }
}

/// Squad `s` sent into building `b` from the order menu or a right click (js issueOrder `bAt`, `holdInPlace`): with a
/// dragged bearing `face`, the sector to hold from that side of it ([`facade`]); dragged onto the building it already
/// holds, those inside stay at their windows and take that side, the rest go in. Returns the radio's line.
#[allow(clippy::too_many_arguments)]
pub fn order_garrison_facing(inf: &mut Infantry, bl: &mut Buildings, map: &VoxelMap, cfg: &GameConfig, s: usize, b: usize, face: Option<f32>) -> Option<String> {
    let c = &cfg.infantry.garrison;
    let men = inf.squads[s].soldiers.iter().filter(|m| m.afoot()).count();
    let inside = inf.squads[s].soldiers.iter().filter(|m| m.afoot() && m.held.is_some_and(|h| h.b == b)).count();
    let line = match face {
        Some(_) if inside > 0 && !bl.list.get(b)?.ruined => {
            if inside == men {
                inf.squads[s].task = Task::Garrisoned { b, focus: None };
            } else {
                order_garrison(inf, bl, map, cfg, s, b);
            }
            Some("Ricevuto, teniamo quel lato.".into())
        }
        _ => order_garrison(inf, bl, map, cfg, s, b),
    };
    if matches!(inf.squads[s].task, Task::Garrison { b: tb, .. } | Task::Garrisoned { b: tb, .. } if tb == b) {
        // as wide and deep as the squad's narrowest role says (the orders' table, design/orders.md section 4)
        let t = &cfg.infantry.orders;
        let roles = inf.squads[s].soldiers.iter().filter(|m| m.alive()).filter_map(|m| cfg.role.get(m.role)).map(|d| d.id.as_str());
        let (arc, depth) = t.sector_for(t.row("enter_watch"), roles);
        inf.squads[s].sector = face.map(|f| Sector { at: facade(&bl.list[b], f, c.facade_out_m), face: f, arc, depth });
        if face.is_some() {
            bl.list[b].repos_t = f32::NEG_INFINITY;
        }
    }
    line
}

/// An attack on raider `foe` given to squad `s` inside a building (js squads.js `fireFromBuilding`): when one of them
/// can hit him from a window of it (within his weapon's reach, a clear line from where he is or from a place of his
/// floor) they stay in and turn to him. The radio's line when so; none: out they go.
pub fn fire_from_building(inf: &mut Infantry, bl: &mut Buildings, cfg: &GameConfig, s: usize, foe: (usize, usize)) -> Option<String> {
    let held: Vec<(Vec2, f32, f32, usize)> = inf.squads[s]
        .soldiers
        .iter()
        .filter(|m| m.alive())
        .filter_map(|m| m.held.map(|h| (m.pos, h.y, cfg.role.get(m.role).map_or(0.0, |r| r.range_m), h.b)))
        .collect();
    let b = held.first()?.3;
    let f = inf.squads.get(foe.0)?.soldiers.get(foe.1).filter(|f| f.on_field())?;
    let t = Vec3::new(f.pos.x, f.y + cfg.combat.eye_m, f.pos.y);
    let bb = bl.list.get(b)?;
    let can = held.iter().any(|&(p, y, range, _)| {
        p.distance(f.pos) <= range && (sees(&inf.nav, Vec3::new(p.x, y + cfg.combat.eye_m, p.y), t) || bb.slots.iter().any(|sl| sees(&inf.nav, Vec3::new(sl.x, y + 1.5, sl.y), t)))
    });
    if !can {
        return None;
    }
    inf.squads[s].task = match inf.squads[s].task {
        Task::Garrison { b, walked_s, .. } => Task::Garrison { b, walked_s, focus: Some(foe) },
        _ => Task::Garrisoned { b, focus: Some(foe) },
    };
    bl.list[b].repos_t = f32::NEG_INFINITY;
    Some("Bersaglio ricevuto: lo colpiamo da qui.".into())
}

/// Whether squad `s` is on its way into a building by itself ([`sense`]), nobody having ordered it.
pub fn going_alone(inf: &Infantry, bl: &Buildings, s: usize) -> bool {
    inf.squads.get(s).is_some_and(|q| matches!(q.task, Task::Garrison { .. }) && bl.own.get(&s) == Some(&q.orders_n))
}

/// The player's order to one man comes before what his squad chose by itself (the coordinator, 2026-12-28): squad `s`
/// on its way into a building of its own choice ([`going_alone`]) gives it up, those in already out again, and holds
/// where it is. Returns whether it did.
pub fn give_way(inf: &mut Infantry, bl: &mut Buildings, cfg: &GameConfig, s: usize) -> bool {
    if !going_alone(inf, bl, s) {
        return false;
    }
    leave(inf, bl, &cfg.pathing, &cfg.infantry, s);
    orders::clear(inf, s);
    true
}

/// A squad of ours fighting on its own (holding, or arrived; not following the tank, no sector), trained enough
/// (`ai_level`), with raiders within 30 m, takes the nearest free building with room for all its men whose door is
/// within `ai_range_m` (js tactics.js `squadSense`), at most every `ai_sense_s` seconds; never with a man
/// on the player's order ([`orders::on_order`]) or a power of his waiting for its point (`waits`: the squad's).
/// `jobs`: the soldiers' ladder.
pub fn sense(inf: &mut Infantry, bl: &mut Buildings, map: &VoxelMap, cfg: &GameConfig, battle: &mut Battle, jobs: &JobRules, waits: Option<usize>) {
    let c = &cfg.infantry.garrison;
    let now = battle.t;
    if battle.tank_hp <= 0.0 {
        return;
    }
    for s in 0..inf.squads.len() {
        let q = &inf.squads[s];
        if q.side != Side::Player || q.ward || q.follows || q.sector.is_some() || q.task != Task::Free || !q.stops.is_empty() || !orders::arrived(q) {
            continue;
        }
        if waits == Some(s) || q.soldiers.iter().any(orders::on_order) {
            continue;
        }
        if bl.sensed.get(&s).is_some_and(|&t| now - t < c.ai_sense_s) || !battle.fighting(s, SHOT_S) {
            continue;
        }
        let men: Vec<&Soldier> = q.soldiers.iter().filter(|m| m.afoot()).collect();
        if men.is_empty() {
            continue;
        }
        let level = men.iter().map(|m| jobs.soldier_level(cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str()), m.job.rank) as f32).sum::<f32>() / men.len() as f32;
        if level < c.ai_level {
            continue;
        }
        let mid = men.iter().map(|m| m.pos).sum::<Vec2>() / men.len() as f32;
        let foes = inf.squads.iter().filter(|o| o.side == Side::Raider).flat_map(|o| o.soldiers.iter()).any(|f| f.on_field() && f.pos.distance(mid) < SENSE_FOES_M);
        if !foes {
            continue;
        }
        let n = men.len();
        let best = (0..bl.list.len())
            .filter(|&b| !bl.list[b].ruined && bl.list[b].cap.saturating_sub(bl.list[b].occ.len()) >= n && bl.list[b].out.distance(mid) < c.ai_range_m)
            .min_by(|&a, &b| bl.list[a].out.distance(mid).total_cmp(&bl.list[b].out.distance(mid)));
        if let Some(b) = best {
            bl.sensed.insert(s, now);
            order_garrison(inf, bl, map, cfg, s, b);
            bl.own.insert(s, inf.squads[s].orders_n);
            let name = inf.squads[s].name.clone();
            battle.say(&name, "Prendiamo quell'edificio!");
        }
    }
}

/// Squad `s` storms building `b` (js `orderStorm`): to the door, a flashbang in, then in. Returns the radio's line.
pub fn order_storm(inf: &mut Infantry, bl: &mut Buildings, cfg: &GameConfig, s: usize, b: usize, now: f32) -> Option<String> {
    let (ic, pc, c) = (&cfg.infantry, &cfg.pathing, &cfg.infantry.garrison);
    if !inf.squads[s].soldiers.iter().any(|m| m.afoot()) {
        return None;
    }
    leave(inf, bl, pc, ic, s);
    let out = bl.list.get(b)?.out;
    let nav = &inf.nav;
    for m in inf.squads[s].soldiers.iter_mut().filter(|m| m.afoot()) {
        m.go_to(nav, pc, out);
    }
    inf.squads[s].task = Task::Storm { b, phase: StormPhase::Go, t0: now, tf: now };
    inf.squads[s].tick = 0.0;
    Some(if flashes_left(bl, c, s) > 0 && can_flash(inf, s) { "Assaltiamo l'edificio! Flashbang pronto." } else { "Assaltiamo l'edificio! Niente flashbang: entriamo e basta." }.into())
}

/// The flashbangs squad `s` has left.
pub fn flashes_left(bl: &Buildings, c: &GarrisonCfg, s: usize) -> u32 {
    c.flashes.saturating_sub(bl.thrown.get(&s).copied().unwrap_or(0))
}

/// The grenades squad `s` has left.
pub fn nades_left(bl: &Buildings, c: &GarrisonCfg, s: usize) -> u32 {
    c.nades.saturating_sub(bl.nades.get(&s).copied().unwrap_or(0))
}

/// The men of squad `s` who throw grenades in a storm: those alive on their feet whose level opened them (a rifleman
/// from his level 3, design/soldati.md §5; `holds`: none before the levels gate the powers, and never a raider).
pub fn grenadiers(inf: &Infantry, s: usize) -> Vec<usize> {
    inf.squads.get(s).map_or(Vec::new(), |q| (0..q.soldiers.len()).filter(|&i| q.soldiers[i].afoot() && q.soldiers[i].job.holds(crate::systems::jobs::Power::Grenades)).collect())
}

/// Squad `s` at the door of building `b` throws its grenades in: one by each of its [`grenadiers`] while it has any
/// left, from the door's sill at an enemy inside in turn (the building's middle with none seen), into `bl.lobs`.
/// How many it threw.
pub fn throw_nades(inf: &Infantry, bl: &mut Buildings, c: &GarrisonCfg, s: usize, b: usize) -> u32 {
    let n = (grenadiers(inf, s).len() as u32).min(nades_left(bl, c, s));
    if n == 0 {
        return 0;
    }
    let (door, mid) = (bl.list[b].door, bl.list[b].centre());
    let sill = door + (mid - door).normalize_or_zero() * 0.6;
    let inside: Vec<Vec3> = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive() && m.held.is_some_and(|h| h.b == b)).map(|m| Vec3::new(m.pos.x, m.y, m.pos.y)).collect();
    let men = grenadiers(inf, s);
    for k in 0..n as usize {
        let m = &inf.squads[s].soldiers[men[k]];
        let to = inside.get(k % inside.len().max(1)).copied().unwrap_or(Vec3::new(mid.x, m.y, mid.y));
        bl.lobs.push((Vec3::new(sill.x, m.y + 1.0, sill.y), to));
    }
    *bl.nades.entry(s).or_default() += n;
    n
}

/// A grenade thrown from `from` to `to` as a round in flight (as the engineer's, jobs.rs): a short lob that bursts on
/// what it strikes inside, the men round it and the building's voxels hurt.
pub fn nade_round(c: &GarrisonCfg, from: Vec3, to: Vec3) -> super::heavy::HeavyRound {
    let flight = 0.4 + from.distance(to) / 16.0;
    super::heavy::HeavyRound {
        cloud: None,
        wire: false,
        lay: None,
        pos: from,
        vel: super::heavy::lob(from, to, flight, 14.0),
        g: 14.0,
        dmg: c.nade_dmg,
        blast: c.nade_blast_m,
        bld_k: c.nade_bld,
        from,
        to,
        life: flight + 2.0,
        ground_k: 0.5,
        column: false,
        home: None,
        turn: 0.0,
        shot: None,
    }
}

/// Whether squad `s` may throw a flashbang: one of its men alive has the power (a rifleman from his level 2,
/// design/soldati.md §5; [`crate::systems::jobs::Power::Flash`]).
pub fn can_flash(inf: &Infantry, s: usize) -> bool {
    inf.squads.get(s).is_some_and(|q| q.soldiers.iter().any(|m| m.alive() && m.job.has(crate::systems::jobs::Power::Flash)))
}

/// Our squads on their way in, or storming, each 0.3 s (js squadUpkeep 'garrison', `stormUpkeep`).
fn squads_upkeep(inf: &mut Infantry, bl: &mut Buildings, map: &VoxelMap, cfg: &GameConfig, battle: &mut Battle, dt: f32) {
    let (pc, c) = (&cfg.pathing, &cfg.infantry.garrison);
    let now = battle.t;
    for s in 0..inf.squads.len() {
        if inf.squads[s].side != Side::Player || !matches!(inf.squads[s].task, Task::Garrison { .. } | Task::Storm { .. }) {
            continue;
        }
        if let Task::Garrison { b, walked_s, focus } = inf.squads[s].task {
            inf.squads[s].task = Task::Garrison { b, walked_s: walked_s + dt, focus };
        }
        inf.squads[s].tick -= dt;
        if inf.squads[s].tick > 0.0 {
            continue;
        }
        inf.squads[s].tick = 0.3;
        let name = inf.squads[s].name.clone();
        let men: Vec<usize> = (0..inf.squads[s].soldiers.len()).filter(|&i| inf.squads[s].soldiers[i].afoot()).collect();
        if men.is_empty() {
            inf.squads[s].task = Task::Free;
            continue;
        }
        match inf.squads[s].task {
            Task::Garrison { b, walked_s, focus } => {
                if walked_s > c.walk_max_s {
                    inf.squads[s].task = Task::Free;
                    battle.say(&name, "Non riusciamo a entrare: ci fermiamo qui.");
                    continue;
                }
                let (out, door) = (bl.list[b].out, bl.list[b].door);
                let mut left = 0;
                let mut full = false;
                for &i in &men {
                    let m = &inf.squads[s].soldiers[i];
                    if m.held.is_some() {
                        continue;
                    }
                    // too wide for its door (the powered armour in a small house): he waits by it, his mates go in
                    if !fits(cfg.role.get(m.role), &bl.list[b]) {
                        if m.pos.distance(out) > 3.0 && !m.moving() {
                            let nav = &inf.nav;
                            inf.squads[s].soldiers[i].go_to(nav, pc, out);
                        }
                        continue;
                    }
                    if m.pos.distance(out) < IN_OUT_M || m.pos.distance(door) < IN_DOOR_M {
                        if bl.list[b].occ.len() < bl.list[b].cap && !bl.list[b].check_ruin(map, c.ruin) {
                            enter(inf, bl, map, cfg, battle, b, (s, i));
                            continue;
                        }
                        full = true;
                        break;
                    }
                    left += 1;
                    if !m.moving() {
                        let nav = &inf.nav;
                        inf.squads[s].soldiers[i].go_to(nav, pc, out);
                    }
                }
                if full {
                    inf.squads[s].task = Task::Free;
                    battle.say(&name, "Dentro non c'è più posto.");
                } else if left == 0 {
                    inf.squads[s].task = Task::Garrisoned { b, focus };
                    battle.say(&name, "Dentro! Teniamo l'edificio.");
                }
            }
            Task::Storm { b, phase, t0, tf } => {
                if bl.list[b].check_ruin(map, c.ruin) {
                    inf.squads[s].task = Task::Free;
                    battle.say(&name, "È crollato: niente da assaltare.");
                    continue;
                }
                if now - t0 > c.storm_s {
                    inf.squads[s].task = Task::Free;
                    battle.say(&name, "Non riusciamo a entrare, assalto annullato.");
                    continue;
                }
                let foes = foes_in(inf, bl, b, Side::Player);
                let (out, door) = (bl.list[b].out, bl.list[b].door);
                if foes == 0 && phase != StormPhase::Go {
                    for &i in &men {
                        if inf.squads[s].soldiers[i].held.is_none() && inf.squads[s].soldiers[i].pos.distance(out) < 2.5 {
                            enter(inf, bl, map, cfg, battle, b, (s, i));
                        }
                    }
                    inf.squads[s].task = if inf.squads[s].soldiers.iter().any(|m| m.alive() && m.held.is_some_and(|h| h.b == b)) { Task::Garrisoned { b, focus: None } } else { Task::Free };
                    battle.say(&name, "Edificio preso!");
                    continue;
                }
                let near = men.iter().any(|&i| inf.squads[s].soldiers[i].pos.distance(out) < c.flash_throw_m);
                match phase {
                    StormPhase::Go => {
                        for &i in &men {
                            let m = &inf.squads[s].soldiers[i];
                            if m.held.is_none() && !m.moving() && m.pos.distance(out) > 1.0 {
                                let nav = &inf.nav;
                                inf.squads[s].soldiers[i].go_to(nav, pc, out);
                            }
                        }
                        if !near {
                            continue;
                        }
                        // the flashbang and the grenades go in by themselves: equipment, no order of its own
                        let flash = flashes_left(bl, c, s) > 0 && foes > 0 && can_flash(inf, s);
                        let nades = if foes > 0 { throw_nades(inf, bl, c, s, b) } else { 0 };
                        if flash {
                            *bl.thrown.entry(s).or_default() += 1;
                            let at = door + (bl.list[b].centre() - door) * 0.5;
                            bl.flashes.push((b, at, now + c.flash_fuse_s));
                            bl.bangs.push((out, false));
                        }
                        if flash || nades > 0 {
                            battle.say(&name, match (flash, nades) {
                                (true, 0) => "Flashbang!",
                                (false, _) => "Granate!",
                                _ => "Flashbang e granate!",
                            });
                            // the wait at the door: the flashbang's fuse, longer for the grenades (`tf` set later by
                            // what they need more)
                            let more = if nades > 0 { (c.nade_wait_s - c.flash_fuse_s - 0.3).max(0.0) } else { 0.0 };
                            inf.squads[s].task = Task::Storm { b, phase: StormPhase::Wait, t0, tf: now + more };
                        } else {
                            inf.squads[s].task = Task::Storm { b, phase: StormPhase::In, t0, tf: now };
                        }
                    }
                    StormPhase::Wait => {
                        if now - tf > c.flash_fuse_s + 0.3 {
                            inf.squads[s].task = Task::Storm { b, phase: StormPhase::In, t0, tf };
                            battle.say(&name, "Dentro, dentro!");
                        }
                    }
                    StormPhase::In => {
                        for &i in &men {
                            let m = &inf.squads[s].soldiers[i];
                            if m.held.is_some_and(|h| h.b == b) {
                                continue;
                            }
                            if m.pos.distance(out) < 1.9 || m.pos.distance(door) < 1.5 {
                                enter(inf, bl, map, cfg, battle, b, (s, i));
                            } else if !m.moving() {
                                let nav = &inf.nav;
                                inf.squads[s].soldiers[i].go_to(nav, pc, out);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// The flashbangs whose fuse ran out go off (js `flashAt`): every raider inside, and any within `flash_r_m` outside,
/// is stunned for `flash_time_s` (he does not fire) and loses `flash_mor` morale.
fn flashes(inf: &mut Infantry, bl: &mut Buildings, c: &GarrisonCfg, now: f32) {
    let (gone, kept): (Vec<_>, Vec<_>) = bl.flashes.drain(..).partition(|f| now >= f.2);
    bl.flashes = kept;
    for (b, at, _) in gone {
        bl.bangs.push((at, true));
        for q in inf.squads.iter_mut().filter(|q| q.side == Side::Raider) {
            for m in q.soldiers.iter_mut().filter(|m| m.on_field() && (m.held.is_some_and(|h| h.b == b) || m.pos.distance(at) < c.flash_r_m)) {
                m.stun_t = now + c.flash_time_s;
                m.cool = m.cool.max(c.flash_time_s);
                m.morale -= c.flash_mor;
                m.calm = 0.0;
            }
        }
    }
}

/// Everyone in building `b` comes out (js `bldAbandon`); ours then get clear of the enemy into cover, saying `why`.
fn abandon(inf: &mut Infantry, bl: &mut Buildings, cfg: &GameConfig, battle: &mut Battle, b: usize, t: Option<Vec3>, why: &str) {
    let (ic, pc) = (&cfg.infantry, &cfg.pathing);
    let occ = bl.list[b].occ.clone();
    let out = bl.list[b].out;
    let mut ours: Vec<usize> = Vec::new();
    for (k, &(s, i)) in occ.iter().enumerate() {
        exit(inf, bl, pc, ic, (s, i), k);
        if inf.squads[s].side == Side::Player {
            if !ours.contains(&s) {
                ours.push(s);
            }
        } else {
            inf.squads[s].soldiers[i].to_bld = None;
            bl.refused.insert((s, i), (b, battle.t));
        }
    }
    for s in ours {
        let away = t.map_or(Vec2::Y, |t| (out - t.xz()).normalize_or(Vec2::Y));
        inf.squads[s].task = Task::Free;
        inf.order_on_grid(s, OrderKind::Cover, out + away * 7.0, t.map(|t| (t.xz() - out).normalize_or_zero()), ic, pc);
        let name = inf.squads[s].name.clone();
        battle.say(&name, why);
    }
}

/// Close quarters (js `closeQuarters`): each man inside not stunned fires at an enemy inside; a stunned one is easier
/// to hit, a hit takes `cqb_dmg` × what gets through the walls.
fn close_quarters(inf: &mut Infantry, bl: &mut Buildings, cfg: &GameConfig, battle: &mut Battle, b: usize) {
    let c = &cfg.infantry.garrison;
    let now = battle.t;
    let occ = bl.list[b].occ.clone();
    for &(s, i) in &occ {
        let m = &inf.squads[s].soldiers[i];
        if !m.alive() || m.stun_t > now {
            continue;
        }
        let side = inf.squads[s].side;
        let foes: Vec<(usize, usize)> = occ.iter().copied().filter(|&(fs, fi)| inf.squads[fs].side != side && inf.squads[fs].soldiers[fi].alive()).collect();
        if foes.is_empty() {
            continue;
        }
        let (k, j) = (battle.roll(), battle.roll());
        let (fs, fi) = foes[((k * foes.len() as f32) as usize).min(foes.len() - 1)];
        let p = c.cqb_hit * if inf.squads[fs].soldiers[fi].stun_t > now { c.cqb_stun_k } else { 1.0 };
        battle.fired.insert((s, i), now);
        if j >= p {
            continue;
        }
        let f = &mut inf.squads[fs].soldiers[fi];
        f.hp -= c.cqb_dmg * c.taken;
        f.calm = 0.0;
        if !f.alive() {
            f.path.clear();
            battle.fallen(&cfg.ai, inf, fs, fi);
            match inf.squads[fs].side {
                Side::Raider => battle.kills += 1,
                Side::Player => battle.losses += 1,
            }
        }
    }
    let left: Vec<(usize, Side)> = occ.iter().filter(|&&(s, i)| inf.squads[s].soldiers[i].alive()).map(|&(s, _)| (s, inf.squads[s].side)).collect();
    if let Some(&(s, Side::Player)) = left.first()
        && left.iter().all(|x| x.1 == Side::Player)
    {
        let name = inf.squads[s].name.clone();
        battle.say(&name, "Edificio ripulito!");
    }
}

/// Every `tick_s`, every building with men inside (js `garrisonStep`, `checkBuildings`): one that lost most of its
/// walls throws them out, hurt; burning, or its walls under `leave` with them under fire, they leave; the two sides
/// inside fight; otherwise every `repos_s` each takes the best place against the enemy his side sees.
fn buildings_tick(inf: &mut Infantry, bl: &mut Buildings, map: &VoxelMap, fires: Option<&Fires>, cfg: &GameConfig, battle: &mut Battle) {
    let (ic, pc, c) = (&cfg.infantry, &cfg.pathing, &cfg.infantry.garrison);
    let now = battle.t;
    for b in 0..bl.list.len() {
        bl.list[b].occ.retain(|&(s, i)| inf.squads[s].soldiers[i].alive() && inf.squads[s].soldiers[i].held.is_some_and(|h| h.b == b));
        if bl.list[b].occ.is_empty() {
            continue;
        }
        let walls = bl.list[b].walls(map) as f32;
        let walls0 = bl.list[b].walls0 as f32;
        if walls < walls0 * c.ruin {
            bl.list[b].ruined = true;
            let occ = bl.list[b].occ.clone();
            for (k, &(s, i)) in occ.iter().enumerate() {
                exit(inf, bl, pc, ic, (s, i), k);
                let m = &mut inf.squads[s].soldiers[i];
                m.hp -= c.hurt;
                if !m.alive() {
                    m.path.clear();
                    battle.fallen(&cfg.ai, inf, s, i);
                }
            }
            let mut ours: Vec<usize> = occ.iter().map(|o| o.0).filter(|&s| inf.squads[s].side == Side::Player).collect();
            ours.dedup();
            for s in ours {
                inf.squads[s].task = Task::Free;
                let name = inf.squads[s].name.clone();
                battle.say(&name, "L'edificio crolla! Fuori!");
            }
            continue;
        }
        let side = inf.squads[bl.list[b].occ[0].0].side;
        let t = threat(bl, inf, battle, c, b, side);
        let bb = &bl.list[b];
        let burning = fires.map_or(0, |f| {
            f.list
                .iter()
                .filter(|f| {
                    let p = f.at;
                    p.x >= (bb.x0 - 1) as f32 && p.x <= (bb.x0 + bb.w + 1) as f32 && p.z >= (bb.z0 - 1) as f32 && p.z <= (bb.z0 + bb.d + 1) as f32 && p.y >= bb.g - 1.0 && p.y <= bb.g + bb.h + 2.0
                })
                .count()
        });
        if burning as u32 >= c.fire_leave {
            for &(s, i) in &bl.list[b].occ {
                inf.squads[s].soldiers[i].morale -= c.fire_mor;
            }
            abandon(inf, bl, cfg, battle, b, t, "L'edificio brucia! Fuori!");
            continue;
        }
        let shot = bl.list[b].occ.iter().any(|k| battle.fired.get(k).is_some_and(|&ft| now - ft < SHOT_S));
        if shot && walls < walls0 * c.leave {
            abandon(inf, bl, cfg, battle, b, t, "Non regge, crolla tutto! Fuori!");
            continue;
        }
        let sides: Vec<Side> = bl.list[b].occ.iter().map(|&(s, _)| inf.squads[s].side).collect();
        if sides.iter().any(|&x| x != sides[0]) {
            close_quarters(inf, bl, cfg, battle, b);
            continue;
        }
        if now - bl.list[b].repos_t < c.repos_s {
            continue;
        }
        bl.list[b].repos_t = now;
        for (s, i) in bl.list[b].occ.clone() {
            let tt = aim(inf, bl, c, b, s, t);
            let mut taken = used(inf, bl, b, (s, i));
            taken.extend(upstairs(bl, map, b, cfg.role.get(inf.squads[s].soldiers[i].role), now));
            let m = &inf.squads[s].soldiers[i];
            let role = cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str()).to_owned();
            let (spot, y) = slot_for(bl, map, &inf.nav, c, b, m, &role, s * 16 + i, tt, &taken, now);
            let g = bl.list[b].g;
            if let Some(h) = inf.squads[s].soldiers[i].held.as_mut()
                && (h.spot != spot || h.y != g + y)
            {
                (h.spot, h.y, h.go) = (spot, g + y, Some(spot));
            }
        }
    }
}

/// The raiders and the buildings (js tactics.js `raiderRole`): a trained raider pinning or flanking, his target over
/// 9 m off, makes for a free building near him whose door is within his reach of the target, and goes in at its door;
/// he gives up a door after `foe_give_s`; inside, he leaves when the target goes past 1.4 × his reach (a camp's and a
/// fort's stay) or his band falls back.
fn raiders(inf: &mut Infantry, bl: &mut Buildings, map: &VoxelMap, cfg: &GameConfig, battle: &Battle) {
    let (ic, pc, c, ai) = (&cfg.infantry, &cfg.pathing, &cfg.infantry.garrison, &cfg.ai);
    let now = battle.t;
    for band in &battle.bands {
        let s = band.squad;
        if inf.squads.get(s).is_none_or(|q| q.side != Side::Raider) {
            continue;
        }
        let known = band.contact.map(|k| k.at);
        let leaving = band.routed || band.state == BandState::Retreating;
        // the general sent the band elsewhere (design/ia-generale.md §2.1): calm, on a round or at a post away from
        // here, nobody stays behind in the house it was lodged in
        let sent_to = (band.state == BandState::Calm).then(|| band.wps.get(band.wp).copied()).flatten();
        for i in 0..inf.squads[s].soldiers.len() {
            let m = &inf.squads[s].soldiers[i];
            if !m.afoot() {
                continue;
            }
            let range = cfg.role.get(m.role).map_or(20.0, |r| r.range_m);
            if m.held.is_some() {
                let far = known.is_some_and(|k| k.distance(m.pos) > range * 1.4) && !matches!(band.post, Post::Camp | Post::Fort);
                let sent = sent_to.is_some_and(|w| band.post == Post::Patrol && band.wps.len() > 1 || w.distance(m.pos) > ai.command.rest_gap_m);
                if leaving || far || sent {
                    exit(inf, bl, pc, ic, (s, i), i % 6);
                }
                continue;
            }
            if let Some((b, t0)) = m.to_bld {
                let bb = &bl.list[b];
                if now - t0 > c.foe_give_s || bb.ruined || bb.occ.len() >= bb.cap || leaving {
                    bl.refused.insert((s, i), (b, now));
                    let m = &mut inf.squads[s].soldiers[i];
                    m.to_bld = None;
                    m.path.clear();
                } else if m.pos.distance(bb.out) < IN_OUT_M {
                    enter(inf, bl, map, cfg, battle, b, (s, i));
                } else if !m.moving() {
                    let (nav, out) = (&inf.nav, bb.out);
                    inf.squads[s].soldiers[i].go_to(nav, pc, out);
                }
                continue;
            }
            let part = band.parts.get(i).copied().unwrap_or(Part::Pin);
            let Some(t) = known else { continue };
            if band.state != BandState::Engaged || band.quality <= 1 || !matches!(part, Part::Pin | Part::Flank) || t.distance(m.pos) <= 9.0 || leaving {
                continue;
            }
            let leash = band.post.leash(ai).zip(band.wps.first().copied());
            let pos = m.pos;
            let pick = bl.list.iter().enumerate().find(|(b, bb)| {
                !bb.ruined
                    && bb.occ.len() < bb.cap
                    && bl.refused.get(&(s, i)).is_none_or(|&(rb, rt)| rb != *b || now - rt >= 60.0)
                    && bb.door.distance(pos) < c.foe_range_m
                    && bb.door.distance(t) > 8.0
                    && bb.door.distance(t) < range * 1.05
                    && leash.is_none_or(|(r, home)| bb.door.distance(home) < r)
                    && bb.occ.iter().all(|&(os, _)| inf.squads[os].side == Side::Raider)
            });
            let Some((b, bb)) = pick else { continue };
            let out = bb.out;
            if pos.distance(out) < IN_OUT_M {
                enter(inf, bl, map, cfg, battle, b, (s, i));
            } else {
                let nav = &inf.nav;
                let m = &mut inf.squads[s].soldiers[i];
                m.to_bld = Some((b, now));
                m.go_to(nav, pc, out);
            }
        }
    }
}

/// The buildings of the map once it is there; the walkable grid told which cells are whose once the infantry is.
fn setup(cfg: Res<GameConfig>, map: Option<Res<VoxelMap>>, land: Option<Res<MapLand>>, mut bl: ResMut<Buildings>, inf: Option<ResMut<Infantry>>) {
    let (Some(map), Some(land)) = (map, land) else { return };
    if land.is_added() || map.is_added() || (bl.list.is_empty() && !land.buildings.is_empty()) {
        *bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    }
    if let Some(mut inf) = inf
        && (inf.nav.bld.is_empty() || inf.is_added())
        && !bl.list.is_empty()
    {
        bl.mark(&mut inf.nav);
    }
}

/// Each fixed step: the flashbangs, our squads going in or storming (their grenades thrown made rounds in flight), and
/// every `tick_s` the raiders taking buildings and the buildings held.
#[allow(clippy::too_many_arguments)]
fn step(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    time: Res<Time>,
    map: Option<Res<VoxelMap>>,
    fires: Option<Res<Fires>>,
    mut bl: ResMut<Buildings>,
    inf: Option<ResMut<Infantry>>,
    battle: Option<ResMut<Battle>>,
    jobs: Option<Res<Jobs>>,
    (waits, tasks): (Option<Res<orders::PowerWaits>>, Option<Res<orders::ManTasks>>),
) {
    let (Some(map), Some(mut inf), Some(mut battle)) = (map, inf, battle) else { return };
    tick(&mut inf, &mut bl, &map, fires.as_deref(), &cfg, &mut battle, time.delta_secs());
    let c = &cfg.infantry.garrison;
    for (from, to) in bl.lobs.drain(..) {
        commands.spawn(nade_round(c, from, to));
    }
    if let Some(j) = jobs.filter(|j| j.ready)
        && !bl.list.is_empty()
    {
        // a power waiting for its point, or its point given and not yet the man's order
        let waits = waits.and_then(|w| w.0).or(tasks.and_then(|t| t.0.first().map(|t| t.squad)));
        sense(&mut inf, &mut bl, &map, &cfg, &mut battle, &j.rules, waits);
    }
}

/// One step of `dt` seconds of the buildings (the fixed step's [`GarrisonPlugin`] system, callable alone): the
/// flashbangs, our squads going in or storming, and every `tick_s` the raiders taking buildings and the buildings held.
pub fn tick(inf: &mut Infantry, bl: &mut Buildings, map: &VoxelMap, fires: Option<&Fires>, cfg: &GameConfig, battle: &mut Battle, dt: f32) {
    if bl.list.is_empty() {
        return;
    }
    house_ambushes(inf, bl, map, cfg, battle);
    flashes(inf, bl, &cfg.infantry.garrison, battle.t);
    squads_upkeep(inf, bl, map, cfg, battle, dt);
    bl.tick -= dt;
    if bl.tick > 0.0 {
        return;
    }
    bl.tick = cfg.infantry.garrison.tick_s;
    raiders(inf, bl, map, cfg, battle);
    buildings_tick(inf, bl, map, fires, cfg, battle);
}

/// U-S1 (design/citta.md): a raider band lying in wait at a post in a building (a palazzo on the avenue) goes in at
/// once, before the fight, as many as the building takes; once per band. A band the general gave another task before
/// its first step (design/ia-generale.md §1.2) is no longer in wait, but its men born inside a building's walls are
/// in it all the same, and come out by its door when the band is sent on ([`raiders`]): nobody is left walled in.
pub fn house_ambushes(inf: &mut Infantry, bl: &mut Buildings, map: &VoxelMap, cfg: &GameConfig, battle: &mut Battle) {
    for k in 0..battle.bands.len() {
        let band = &battle.bands[k];
        if band.housed {
            continue;
        }
        let (s, post) = (band.squad, (band.post == Post::Ambush).then(|| band.wps.first().copied()).flatten());
        battle.bands[k].housed = true;
        if inf.squads.get(s).is_none_or(|q| q.side != Side::Raider) {
            continue;
        }
        let lodge = post.and_then(|p| bl.near(p, 3.0));
        for i in 0..inf.squads[s].soldiers.len() {
            let m = &inf.squads[s].soldiers[i];
            if !m.afoot() || m.held.is_some() {
                continue;
            }
            let Some(b) = lodge.or_else(|| bl.at(m.pos)) else { continue };
            if !bl.list[b].ruined && bl.list[b].occ.len() < bl.list[b].cap {
                enter(inf, bl, map, cfg, battle, b, (s, i));
            }
        }
    }
}

/// The buildings held and stormed.
pub struct GarrisonPlugin;

impl Plugin for GarrisonPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Buildings>()
            .add_systems(Update, setup)
            .add_systems(FixedUpdate, step.in_set(PlaySet::Combat).run_if(resource_exists::<Infantry>));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(w: i32, d: i32, door: [i32; 2]) -> plot::Building {
        plot::Building { x0: 10, z0: 20, w, d, g: 2, floors: 2, door }
    }

    #[test]
    fn in_a_storm_each_rifleman_of_level_3_throws_a_grenade_from_the_sill_at_an_enemy_inside_while_the_squad_has_any() {
        use crate::systems::{infantry::Squad, jobs::Power};
        // Arrange: a house a raider holds; our squad of three at its door: two riflemen whose level opened the
        // grenades, one whose level did not (design/soldati.md §5: the grenades at the rifleman's level 3)
        let c = GarrisonCfg::js();
        let mut bl = Buildings::default();
        bl.list.push(Bld::new(&rec(6, 6, [0, 3]), c.cap).expect("a house"));
        let (door, mid) = (bl.list[0].door, bl.list[0].centre());
        let man = |open: u32| {
            let mut m = Soldier::new(0, bl.list[0].out, 1.0, 0.0, 100.0);
            (m.job.open, m.job.gated) = (open, true);
            m
        };
        let mut foe = Soldier::new(0, mid + Vec2::new(1.0, 0.0), 3.0, 0.0, 100.0);
        foe.held = Some(Held { b: 0, spot: foe.pos, y: 3.0, go: None });
        let nades = Power::Grenades.bit() | Power::Flash.bit();
        let mut inf = Infantry {
            squads: vec![Squad::new(Side::Player, vec![man(nades), man(Power::Flash.bit()), man(nades)]), Squad::new(Side::Raider, vec![foe])],
            nav: NavGrid::flat(40, 1.0),
            selected: None,
            links: Default::default(),
        };
        // Act: the squad throws at the door, twice
        let first = throw_nades(&inf, &mut bl, &c, 0, 0);
        let lobs = std::mem::take(&mut bl.lobs);
        let second = throw_nades(&inf, &mut bl, &c, 0, 0);
        // Assert: one grenade each by the two riflemen of level 3, from the sill inside the door at the raider's feet
        assert_eq!(first, 2);
        let sill = door + (mid - door).normalize() * 0.6;
        assert!(lobs.iter().all(|&(from, to)| from == Vec3::new(sill.x, 2.0, sill.y) && to == Vec3::new(mid.x + 1.0, 3.0, mid.y)), "{lobs:?}");
        // then the one of the three the squad has left; then none
        assert_eq!((second, bl.lobs.len(), nades_left(&bl, &c, 0)), (1, 1, 0));
        assert_eq!(throw_nades(&inf, &mut bl, &c, 0, 0), 0);
        // a squad whose levels are not yet gated (before the first step), or a raider, never throws one
        inf.squads[0].soldiers.iter_mut().for_each(|m| m.job.gated = false);
        assert!(grenadiers(&inf, 0).is_empty() && grenadiers(&inf, 1).is_empty());
        // the round: a short lob of the grenade's damage, blast and harm to the walls
        let r = nade_round(&c, lobs[0].0, lobs[0].1);
        assert_eq!((r.dmg, r.blast, r.bld_k, r.shot), (c.nade_dmg, c.nade_blast_m, c.nade_bld, None));
    }

    #[test]
    fn a_sector_dragged_on_a_building_starts_from_the_side_its_bearing_crosses() {
        // Arrange: a house 6 m along x, 4 m along z, its corner at (10, 20): its centre (13, 22)
        let b = Bld::new(&rec(6, 4, [0, 1]), 6).expect("a building");
        // Act / Assert: north (+z), east (+x), a bearing nearer the long side's corner, south-west (js bldFacade)
        assert_eq!(facade(&b, 0.0, 0.6), Vec2::new(13.0, 24.6));
        assert_eq!(facade(&b, std::f32::consts::FRAC_PI_2, 0.6), Vec2::new(16.6, 22.0));
        assert_eq!(facade(&b, 0.9, 0.6), Vec2::new(13.0, 24.6), "past 3 : 2 the long side faces it");
        assert_eq!(facade(&b, -2.5, 0.6), Vec2::new(13.0, 19.4));
    }

    #[test]
    fn a_building_has_its_places_inside_its_walls_and_its_spot_outside_the_door() {
        // Arrange: 6 x 5 m, its door on the west wall
        let b = Bld::new(&rec(6, 5, [0, 2]), 6).expect("a building");
        // Assert: 4 x 3 places, six of them taken at most, out 1.6 m west of the door
        assert_eq!(b.slots.len(), 12);
        assert_eq!(b.cap, 6);
        assert_eq!(b.door, Vec2::new(10.5, 22.5));
        assert!((b.out - Vec2::new(8.9, 22.5)).length() < 1e-4, "{}", b.out);
        assert_eq!(b.h, 6.0);
        assert!(Bld::new(&rec(2, 5, [0, 2]), 6).is_none(), "under 3 m: no building");
        assert_eq!(Bld::new(&rec(3, 3, [1, 0]), 6).expect("small").cap, 1, "a 3 x 3 m hut holds one");
    }

    #[test]
    fn each_trade_wants_its_height_and_never_over_the_enemy() {
        let c = GarrisonCfg::js();
        let s = Vec2::ZERO;
        // a far enemy: the sniper likes the roof, the machine gunner the ground floor
        let far = Some(Vec2::new(100.0, 0.0));
        assert!(height_score(&c, "sniper", 6.0, far, s) > height_score(&c, "sniper", 0.0, far, s));
        assert!(height_score(&c, "mg", 0.0, far, s) > height_score(&c, "mg", 6.0, far, s));
        assert_eq!(c.pref("hmg"), c.pref("mg"));
        assert_eq!(c.pref("scout"), c.pref("rifle"));
        // an enemy 6 m off: 3 m up at most (h_steep 0.5), higher loses twice as fast
        let near = Some(Vec2::new(6.0, 0.0));
        assert!(height_score(&c, "sniper", 3.0, near, s) > height_score(&c, "sniper", 6.0, near, s));
    }
}
