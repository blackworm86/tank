//! The Rats' hulls on the field (design/ratti-nuove-unita.md §4; the coordinator, 2026-12-24: «mezzi che i Ratti
//! possono schierare in combattimento»). They are the Horde's vehicles in all but the side: the same drive, aim, fire,
//! plates, wrecks and radio ([`super::Fleet`]), with their unit's `team = "ratti"`. Against us when the Rats are
//! hostile; beside us when they are our allies ([`super::Fleet::rats_ally`]): then they fire at the raiders and the
//! Horde's hulls, the raiders fire at them as at our transports ([`mark_allies`]), and our men leave them be.
//!
//! Each fights in its own way, from its unit's traits and the player's hull it is (`unit.<id>.hull`):
//! - the hovertank (`hover` on its hull) rides over deep water as over the ground; it goes round its foe to a flank,
//!   by the water when there is some (`flank_water`, [`flank_spot`]), and backs at each shot as the player's does
//!   (its hull's recoil table, [`crate::systems::recoil`]);
//! - the modular tank keeps its distance, hull-down when it can (the Horde's `standoff`), and its robot arm swaps its
//!   three weapons by its foe ([`Rack`], [`rack_slot`]): the cannon on hulls, the autocannon on men in the open, the
//!   grenade launcher on men behind cover, by the player's arm's rules (`system.robot_arm`).
//!
//! Rare and known by sight: one at a time, in the late stages or in the Rats' own sectors ([`pick`]), drawn in their
//! colours, pink with the crescent (the models as built, [`crate::presentation::vehicle_model::VehicleModels`]).

use std::collections::HashMap;

use bevy::prelude::*;

use super::{Fleet, Mind, Spawn, Veh, VehDef, Ways, drive::DriveRules, send};
use crate::{
    content::data::Content,
    systems::{
        combat::{Battle, HullMark, sees},
        infantry::{Infantry, Side},
        pathing::NavGrid,
        shield::Dome,
        tank::{Ground, Tank},
    },
};

/// The Rats' team in their units' entries.
pub const TEAM: &str = "ratti";

/// The rules of the Rats' hulls (`rules.ratti_mezzi`).
#[derive(Clone, Debug, PartialEq)]
pub struct RatsRules {
    /// The hulls they field, one drawn at random.
    pub kinds: Vec<String>,
    /// From this stage of the route they may field one in any sector.
    pub stage_min: u32,
    /// The chance a sector from `stage_min` fields one.
    pub chance: f32,
    /// The chance a sector of the Rats' own fields one, at any stage.
    pub chance_rats: f32,
    /// The hovertank's flank: this far off the line from its foe to it, radians.
    pub flank: f32,
    /// A flank spot on water counts as this many metres nearer.
    pub flank_water_m: f32,
    /// Seconds between two looks for its flank spot.
    pub flank_rethink_s: f32,
    /// An allied hull with no foe keeps this near our tank, metres ...
    pub ally_near_m: f32,
    /// ... and drives back to it past this.
    pub ally_far_m: f32,
}

impl RatsRules {
    /// The rules from the content.
    pub fn from_content(c: &Content) -> Self {
        let n = |k: &str| super::rule(c, "ratti_mezzi", k);
        let kinds = c.rule("ratti_mezzi", "kinds").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
        Self {
            kinds,
            stage_min: n("stage_min") as u32,
            chance: n("chance"),
            chance_rats: n("chance_rats"),
            flank: n("flank_deg").to_radians(),
            flank_water_m: n("flank_water_m"),
            flank_rethink_s: n("flank_rethink_s").max(0.5),
            ally_near_m: n("ally_near_m"),
            ally_far_m: n("ally_far_m"),
        }
    }
}

/// Whether a sector fields one of the Rats' hulls, and which: in a sector of theirs at `chance_rats`, else from
/// `stage_min` on at `chance`; one drawn from `kinds`. `roll` gives 0-1.
pub fn pick(r: &RatsRules, stage: u32, rats_sector: bool, roll: &mut impl FnMut() -> f32) -> Option<String> {
    let p = if rats_sector {
        r.chance_rats
    } else if stage >= r.stage_min {
        r.chance
    } else {
        0.0
    };
    if r.kinds.is_empty() || roll() >= p {
        return None;
    }
    let i = ((roll() * r.kinds.len() as f32) as usize).min(r.kinds.len() - 1);
    Some(r.kinds[i].clone())
}

/// What a foe is, for a hull that picks its weapon by it ([`rack_slot`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoeKind {
    /// A hull: our tank, a transport, a vehicle of the Horde's.
    Hull,
    /// A man in the open.
    Men,
    /// A man behind cover.
    Cover,
}

impl FoeKind {
    /// Its name in a unit's `rack_for`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Hull => "hull",
            Self::Men => "men",
            Self::Cover => "cover",
        }
    }
}

/// The weapon of the rack for a foe of kind `k`: the one `rack_for` names for it; a man behind cover with none for
/// cover, the one for men; `None` when the rack has none for it (it keeps the one in use).
pub fn rack_slot(rack_for: &[String], k: FoeKind) -> Option<usize> {
    let find = |key: &str| rack_for.iter().position(|f| f == key);
    find(k.key()).or_else(|| (k == FoeKind::Cover).then(|| find("men")).flatten())
}

/// Whether arm `arm` of a hull with two arms (the Rats' mech) fires on a foe of kind `k`: the arm whose `arm_for`
/// names it; a man behind cover with no arm for cover, the arm for hulls (its cannon digs him out).
pub fn arm_fires(arm_for: &[String], arm: usize, k: FoeKind) -> bool {
    let named = |key: &str| arm_for.iter().any(|f| f == key);
    let key = if k == FoeKind::Cover && !named("cover") { "hull" } else { k.key() };
    arm_for.get(arm).is_some_and(|f| f == key)
}

/// The weapons of a hull with a robot arm on the field (the Rats' modular tank): the one in use, the swap under way
/// (the weapon put on, and the arm's own [`Swap`](crate::systems::arsenal::Swap)), when the next may start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rack {
    /// The rack's weapon in use.
    pub cur: usize,
    /// The swap under way: the weapon put on and the arm's swap.
    pub swap: Option<(usize, crate::systems::arsenal::Swap)>,
    /// Fight seconds from which a new swap may start (the arm's cooldown).
    pub ready_t: f32,
}

impl Rack {
    /// One step of the rack toward weapon `want` (`None`: any) by the arm's rules (`system.robot_arm`, as the
    /// player's: [`crate::systems::arsenal::SwapRules`]), at `now` after `dt` s: a swap under way goes on, and when it is
    /// done the weapon is in use; a weapon wanted that is not the one in use starts a swap once the arm is ready. True
    /// when the weapon in use may fire (no swap under way, none started now).
    pub fn step(&mut self, want: Option<usize>, r: &crate::systems::arsenal::SwapRules, now: f32, dt: f32) -> bool {
        if let Some((to, s)) = self.swap.as_mut() {
            if s.tick(dt) {
                self.cur = *to;
                self.swap = None;
                self.ready_t = now + r.cd;
            }
            return false;
        }
        match want {
            Some(w) if w != self.cur && now >= self.ready_t => {
                self.swap = Some((w, crate::systems::arsenal::Swap { from: String::new(), to: String::new(), t: 0.0, dur: r.swap_s }));
                false
            }
            _ => true,
        }
    }
}

/// The drive's rules for a hull that hovers: no water stops it, nor slows it.
pub fn hover_rules(r: &DriveRules) -> DriveRules {
    DriveRules { deep: f32::INFINITY, shallow: f32::INFINITY, ..r.clone() }
}

/// The ground as a hovering hull meets it: the water's top where there is water, and no water (it rides on it); a
/// bank is a step from the water's top, not from the riverbed.
pub struct OnWater<'a, G: Ground>(pub &'a G);

impl<G: Ground> Ground for OnWater<'_, G> {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        self.0.sample(x, z).map(|(h, w)| (h + w, 0.0))
    }

    fn top(&self, x: f32, z: f32) -> Option<f32> {
        let t = self.0.top(x, z)?;
        Some(self.0.sample(x, z).map_or(t, |(h, w)| t.max(h + w)))
    }

    fn built_top(&self, x: f32, z: f32) -> bool {
        self.0.built_top(x, z)
    }

    fn soft(&self, x: f32, z: f32) -> bool {
        self.0.soft(x, z)
    }
}

/// The height a hovering hull rides at: its ground's, or the water's top where it is over water.
pub fn hover_y(g: &impl Ground, pos: Vec2, heading: f32, rad: f32) -> Option<f32> {
    super::drive::ride_height(&OnWater(g), pos, heading, rad)
}

/// Whether there is water over the ground at `p`.
pub fn wet(nav: &NavGrid, p: Vec2) -> bool {
    nav.cell_at(p).is_some_and(|c| nav.water[c.x as usize + nav.n[0] * c.y as usize] > 0.05)
}

/// The hovertank's flank spot (`flank_water`): `standoff` from its foe at `foe`, `flank` off the line from the foe to
/// it (`from`) on either side, a little nearer and farther round too; of the spots its hull `fits` on, the nearest to
/// it, a spot on water counting `water_m` metres nearer. `None` when none fits.
pub fn flank_spot(nav: &NavGrid, from: Vec2, foe: Vec2, standoff: f32, flank: f32, water_m: f32, fits: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    let back = from - foe;
    let b0 = back.x.atan2(back.y);
    let mut best: Option<(f32, Vec2)> = None;
    for side in [-1.0f32, 1.0] {
        for k in [0.7f32, 1.0, 1.3] {
            let b = b0 + side * flank * k;
            let p = foe + Vec2::new(b.sin(), b.cos()) * standoff;
            if nav.cell_at(p).is_none() || !fits(p) {
                continue;
            }
            let cost = p.distance(from) - if wet(nav, p) { water_m } else { 0.0 };
            if best.is_none_or(|x| cost < x.0) {
                best = Some((cost, p));
            }
        }
    }
    best.map(|x| x.1)
}

/// The ways a hull's search takes: over deep water for one that hovers.
pub fn ways_for(def: &VehDef, w: &Ways) -> Ways {
    if def.hover { Ways { deep: f32::INFINITY, ..w.clone() } } else { w.clone() }
}

/// How one of the Rats' hulls fights its foe at `tgt` in its own way, on either side: false when it has no way of
/// its own (then the Horde's ways). The hovertank (`flank_water`): to its flank spot ([`flank_spot`], at its
/// standoff), and there it holds and fires, backing at each shot ([`super::fire::aim_fire`]); it looks again every
/// `flank_rethink_s`.
pub(super) fn tactic(v: &mut Veh, def: &VehDef, tgt: Vec2, r: &RatsRules, m: &Mind<impl Ground>) -> bool {
    if def.team != TEAM || !def.has("flank_water") {
        return false;
    }
    let standoff = def.standoff.max(10.0);
    // on its way to a spot still on its foe's flank: it goes on there
    let going = v.d.pi < v.d.path.len() && v.dest.is_some_and(|d| (d.distance(tgt) - standoff).abs() < 6.0);
    if m.now - v.path_t < r.flank_rethink_s || going {
        return true;
    }
    let rad = v.d.rad;
    let fits = |p: Vec2| if def.hover { super::drive::fits(&OnWater(m.ground), &hover_rules(m.r), p, p, 0.0, rad) } else { super::drive::fits(m.ground, m.r, p, p, 0.0, rad) };
    let spot = flank_spot(m.nav, v.d.pos, tgt, standoff, r.flank, r.flank_water_m, fits);
    match spot {
        Some(p) if p.distance(v.d.pos) > 3.0 => send(v, m.nav, &ways_for(def, m.w), p, m.now),
        _ => {
            v.d.path.clear();
            v.path_t = m.now;
        }
    }
    true
}

/// The nearest foe an allied Rats hull at `at` (its eye at `eye`) sees within `sight`: a raider afoot (his chest
/// `eye_m` up; not one of the `veiled`, [`Battle::veiled`]), or one of the Horde's hulls (`hulls`, [`Battle::hulls`]).
pub(super) fn foe_seen(at: Vec2, eye: Vec3, sight: f32, inf: &Infantry, veiled: &std::collections::HashSet<(usize, usize)>, hulls: &[HullMark], eye_m: f32) -> Option<Vec2> {
    let raiders = inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider).flat_map(|(s, q)| q.soldiers.iter().enumerate().map(move |(i, m)| ((s, i), m)));
    let men = raiders.filter(|(k, m)| m.on_field() && !veiled.contains(k)).map(|(_, m)| (m.pos, Vec3::new(m.pos.x, m.y + eye_m, m.pos.y)));
    let hulls = hulls.iter().map(|h| (h.at.xz(), h.at));
    men.chain(hulls).filter(|(p, _)| p.distance(at) <= sight).filter(|(_, p3)| sees(&inf.nav, eye, *p3)).min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at))).map(|x| x.0)
}

/// An allied Rats hull with no foe keeps by our tank: past `ally_far_m` it drives back to `ally_near_m` of it, behind
/// one of its flanks (by its id).
pub(super) fn follow(v: &mut Veh, def: &VehDef, tank: Option<&Tank>, r: &RatsRules, m: &Mind<impl Ground>) {
    let Some(t) = tank else { return };
    if v.d.pos.distance(t.pos) <= r.ally_far_m || (v.d.pi < v.d.path.len() && m.now - v.path_t < 3.0) {
        return;
    }
    let side = if v.d.id % 2 == 1 { 1.0 } else { -1.0 };
    let (s, c) = t.heading.sin_cos();
    let to = t.pos + (Vec2::new(-s, -c) + Vec2::new(c, -s) * side).normalize() * r.ally_near_m;
    send(v, m.nav, &ways_for(def, m.w), to, m.now);
}

/// Each fixed step, after our transports marked themselves for the raiders ([`crate::systems::transport::fire_all`]):
/// the allied Rats hulls join them among the raiders' targets, so the raiders and the Horde's hulls fire at them.
pub fn mark_allies(fleet: Res<Fleet>, battle: Option<ResMut<Battle>>) {
    let Some(mut b) = battle else { return };
    if !fleet.rats_ally {
        return;
    }
    let marks: Vec<HullMark> = fleet
        .vehs
        .iter()
        .filter(|v| v.hit.alive() && fleet.ally(v))
        .map(|v| HullMark { id: v.d.id, at: Vec3::new(v.d.pos.x, v.y + 1.0, v.d.pos.y), moving: v.d.moving && v.d.vs.abs() > 0.5 })
        .collect();
    b.carriers.extend(marks);
}

/// Each frame: the radio once for each of the Rats' hulls that comes on the field, a foe's or an ally's
/// (`unit.<id>.foe_say`, `unit.<id>.ally_say`).
pub fn announce(fleet: Res<Fleet>, content: Option<Res<Content>>, battle: Option<ResMut<Battle>>, mut said: Local<Vec<u32>>) {
    let (Some(c), Some(mut b)) = (content, battle) else { return };
    if fleet.vehs.is_empty() {
        said.clear();
        return;
    }
    for v in fleet.vehs.iter().filter(|v| v.hit.alive() && fleet.defs.get(v.kind).is_some_and(|d| d.team == TEAM)) {
        if said.contains(&v.d.id) {
            continue;
        }
        said.push(v.d.id);
        let id = &fleet.defs[v.kind].id;
        let key = if fleet.ally(v) { "ally_say" } else { "foe_say" };
        if let Some(line) = c.text(&format!("unit.{id}.{key}")) {
            b.say("Radio", line);
        }
        println!("rustline ratti: {id} in campo, {}", if fleet.ally(v) { "alleato" } else { "nemico" });
    }
}

/// Fields one of the Rats' hulls in a sector when [`pick`] says so: a foe's toward the exit, where the Horde's camps
/// are; an ally's by our tank. `ally` is the Rats' stance toward us: friends (`Some(true)`) field an ally, foes
/// (`Some(false)`) a foe, the neutral (`None`) none. Its own dice from `seed`, so the sector's other rolls stay as they
/// were.
#[allow(clippy::too_many_arguments)]
pub fn field_in_sector(c: &Content, fleet: &mut Fleet, stage: u32, rats_sector: bool, ally: Option<bool>, seed: u32, tank: Vec2, exit: Vec2, tier: u8) {
    let Some(ally) = ally else { return };
    let r = RatsRules::from_content(c);
    let mut x = (seed ^ 0x7a77_1e55).max(1);
    let mut roll = || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        (x >> 8) as f32 / (1u32 << 24) as f32
    };
    let Some(kind) = pick(&r, stage, rats_sector, &mut roll) else { return };
    let at = if ally { tank - (exit - tank).normalize_or_zero() * 8.0 } else { tank.lerp(exit, 0.75) };
    fleet.rats_ally = ally;
    println!("rustline ratti: la tappa {stage} schiera {kind} ({})", if ally { "alleato" } else { "nemico" });
    fleet.ask(Spawn { kind, at, spread: 12.0, tier, band: None, wps: vec![at], alert: None, hp_k: 1.0, title: None });
}

/// Each frame: the allied Rats hulls on the minimap while one of ours sees them, a dot in the Rats' colour, as the
/// Merchants' caravan's (campaign::caravan::marks); our side's green outside a campaign. A hostile one, as the Horde's
/// vehicles, none.
pub fn minimap_marks(fleet: Res<Fleet>, run: Option<Res<crate::campaign::CampaignRun>>, seen: Option<Res<crate::presentation::interface::SeenVehs>>, out: Option<ResMut<crate::presentation::minimap::MiniMarks>>) {
    let Some(mut out) = out else { return };
    if !fleet.rats_ally {
        return;
    }
    let hex = run.as_deref().map_or_else(|| crate::presentation::unit_marks::BAR_OURS.to_owned(), |r| crate::campaign::territory::fac_col(&r.cat, TEAM));
    let col = crate::presentation::paint::hex(&hex);
    for v in fleet.vehs.iter().filter(|v| v.hit.alive() && fleet.ally(v) && seen.as_deref().is_none_or(|s| s.shows(v.d.id))) {
        out.next.push(crate::presentation::minimap::MiniMark::Dot { at: v.d.pos, r: 3.0, col });
    }
}

/// What the sandbox's scene puts down next ([`sandbox_scene`]): each kind of `kinds` as a foe, then as an ally, then
/// none; `n` is the scene's count so far.
pub fn scene_pick(kinds: &[String], n: usize) -> Option<(String, bool)> {
    let i = n % (kinds.len() * 2 + 1);
    kinds.get(i / 2).map(|k| (k.clone(), i % 2 == 1))
}

/// How far ahead of our tank the proof's wall stands ([`proof_wall`]), metres: between it and a foe's hull put down
/// 45 m ahead, and between an ally's beside it and the range's raiders from 30 m on.
pub const WALL_AHEAD_M: f32 = 26.0;
/// The proof's wall: its width across our tank's front, its height, its thickness, metres.
pub const WALL_M: [f32; 3] = [90.0, 4.0, 1.0];
/// Frames of the scene before the proof's wall goes up: the drawing's first fill of the map done.
const WALL_AFTER: u32 = 90;

/// A concrete wall [`WALL_M`] across the way at `at`, square to `heading`, on the ground where it stands: no way round
/// near it, for the mech to jump. Returns the voxels laid.
pub fn proof_wall(map: &mut crate::world::VoxelMap, at: Vec2, heading: f32) -> usize {
    let Some(conc) = map.materials.id_of("CONC") else { return 0 };
    let vm = map.voxel_m;
    let fwd = Vec2::new(heading.sin(), heading.cos());
    let side = Vec2::new(fwd.y, -fwd.x);
    let [nx, _, nz] = map.world.dims();
    let n = |m: f32| (m / vm).round() as i32;
    let mut laid = 0;
    // a cell a quarter of a voxel apart, so a slanted wall leaves no gap
    for a in 0..n(WALL_M[2]) * 2 {
        for d in -n(WALL_M[0] / 2.0) * 2..n(WALL_M[0] / 2.0) * 2 {
            let p = at + fwd * (a as f32 * vm * 0.5) + side * (d as f32 * vm * 0.5);
            let (ix, iz) = ((p.x / vm) as i32, (p.y / vm) as i32);
            if ix < 0 || iz < 0 || ix >= nx as i32 || iz >= nz as i32 {
                continue;
            }
            let g = i32::from(map.column(ix as usize, iz as usize).0);
            for y in g..g + n(WALL_M[1]) {
                if map.world.set(ix, y, iz, conc, 0).is_ok() {
                    laid += 1;
                }
            }
        }
    }
    map.world.commit(usize::MAX);
    laid
}

/// The sandbox's scene of the Rats' hulls (the coordinator, 2026-12-24: «una scena nella sandbox in cui se ne sceglie
/// uno come nemico o alleato»): J takes away the one on the field and puts down the next ([`scene_pick`]): a foe's 45 m
/// ahead of our tank, an ally's 10 m beside it, or none. `RUSTLINE_RATTI_MEZZO=<kind>[:alleato]` puts one down at the
/// start (the proofs); with `RUSTLINE_RATTI_MURO=1` a wall across the way first ([`proof_wall`]). F5 lets them act,
/// as the range's enemies.
#[allow(clippy::too_many_arguments)]
pub fn sandbox_scene(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    content: Option<Res<Content>>,
    mut fleet: ResMut<Fleet>,
    battle: Option<ResMut<Battle>>,
    tanks: Query<&Tank>,
    (map, inf, cfg): (Option<ResMut<crate::world::VoxelMap>>, Option<ResMut<Infantry>>, Option<Res<crate::config::GameConfig>>),
    (mut n, mut started, mut walled, mut frames): (Local<usize>, Local<bool>, Local<bool>, Local<u32>),
) {
    let (Some(c), Ok(t)) = (content, tanks.single()) else { return };
    let mut b = battle;
    // `RUSTLINE_RATTI_MURO=1`: a wall across the way, for the mech to jump (the coordinator, 2026-12-25), once the
    // drawing has the map (WALL_AFTER frames: a change in the first frames is lost to it); the hull after it
    let wall = std::env::var("RUSTLINE_RATTI_MURO").is_ok_and(|v| v == "1");
    *frames += 1;
    if wall && !*walled && *frames < WALL_AFTER {
        return;
    }
    if wall
        && !*walled
        && let (Some(mut map), Some(mut inf), Some(cfg)) = (map, inf, cfg)
    {
        *walled = true;
        let (s, co) = t.heading.sin_cos();
        let laid = proof_wall(&mut map, t.pos + Vec2::new(s, co) * WALL_AHEAD_M, t.heading);
        inf.nav.refresh(&map, &cfg.pathing);
        println!("rustline ratti: muro di prova a {WALL_AHEAD_M:.0} m davanti al carro, {laid} voxel");
    }
    let env = std::env::var("RUSTLINE_RATTI_MEZZO").ok().filter(|s| !s.is_empty());
    let pick = if !*started {
        *started = true;
        if let Some(b) = b.as_deref_mut() {
            b.say("Prova", "J: mezzo dei Ratti nemico, poi alleato, poi nessuno (F5 li fa muovere)");
        }
        env.map(|s| match s.split_once(':') {
            Some((k, side)) => (k.to_owned(), side == "alleato"),
            None => (s, false),
        })
    } else if keys.is_some_and(|k| k.just_pressed(KeyCode::KeyJ)) {
        *n += 1;
        match scene_pick(&RatsRules::from_content(&c).kinds, *n - 1) {
            Some(p) => Some(p),
            None => {
                let fl = &mut *fleet;
                fl.vehs.retain(|v| fl.defs.get(v.kind).is_none_or(|d| d.team != TEAM));
                if let Some(b) = b.as_deref_mut() {
                    b.say("Prova", "Nessun mezzo dei Ratti.");
                }
                None
            }
        }
    } else {
        None
    };
    let Some((kind, ally)) = pick else { return };
    let defs = fleet.defs.clone();
    fleet.vehs.retain(|v| defs.get(v.kind).is_none_or(|d| d.team != TEAM));
    let (s, co) = t.heading.sin_cos();
    let (fwd, right) = (Vec2::new(s, co), Vec2::new(co, -s));
    fleet.rats_ally = ally;
    // `RUSTLINE_RATTI_QUANTI=<n>`: n of them side by side, 12 m apart (the measure with more hulls; at the start only)
    let many = if *n == 0 { std::env::var("RUSTLINE_RATTI_QUANTI").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, 6) } else { 1 };
    for k in 0..many {
        let across = right * (k as f32 - (many - 1) as f32 / 2.0) * 12.0;
        let at = if ally { t.pos + right * 10.0 - fwd * 2.0 + across + right * (many - 1) as f32 * 6.0 } else { t.pos + fwd * 45.0 + across };
        // a foe knows our tank's place; an ally behind the proof's wall the range's hulls' 75 m ahead (its radio): its
        // goal, its standoff short of them, well past the wall
        let alert = if ally { (wall && *walled).then_some(t.pos + fwd * 75.0) } else { Some(t.pos) };
        fleet.ask(Spawn { kind: kind.clone(), at, spread: 4.0, tier: 1, band: None, wps: vec![at], alert, hp_k: 1.0, title: None });
        println!("rustline ratti: prova, {kind} {} a {:.0} {:.0}", if ally { "alleato" } else { "nemico" }, at.x, at.y);
    }
}

/// The Rats' hulls: their marks among the raiders' targets when allies, the radio as they come, the sandbox's scene.
pub struct RatsPlugin;

/// The player's pulse shield, as a Rats hull's system id (data/base/upgrades.toml `system.pulse_shield`).
pub const SHIELD: &str = "pulse_shield";
/// The player's automatic turret, as a Rats hull's system id and a module's (`system.auto_turret`).
pub const TURRET: &str = "auto_turret";
/// The Rats' turret on the field: the unit a hull carrying [`TURRET`] sets down.
pub const TURRET_UNIT: &str = "ratti_torretta";
/// The player's scout drone, as a Rats hull's system id (`system.scout_drone`).
pub const DRONE: &str = "scout_drone";
/// The player's Jump Jets, as a Rats hull's system id (the mech's own, `system.jump_jets`).
pub const JUMP: &str = crate::systems::mech::JUMP_ID;

/// A Rats module's gun, the player's system's: the automatic turret's machine gun (`rules.upgrades.turret_*`).
pub fn module_weapon(c: &Content, d: &VehDef) -> Option<super::fire::Weapon> {
    (d.module.as_deref() == Some(TURRET)).then(|| {
        let t = crate::systems::auto_turret::TurretRules::from_content(c);
        super::fire::Weapon { kind: super::fire::WKind::Bullet, range: t.range_m, min: 0.0, damage: t.damage, interval: t.rate_s, blast: 0.0, acc: t.acc }
    })
}

/// The numbers of the Rats hulls' modules: the player's own (`rules.upgrades.shield_*`, `system.pulse_shield`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KitRules {
    /// The pulse shield: seconds its dome stands, its radius (metres), seconds it waits after use.
    pub shield_s: f32,
    /// See `shield_s`.
    pub shield_r: f32,
    /// See `shield_s`.
    pub shield_cool: f32,
    /// The automatic turret: seconds it stands, how far from its hull it is set down, its gun's reach (metres),
    /// seconds the hull waits after setting one down.
    pub turret_s: f32,
    /// See `turret_s`.
    pub turret_reach: f32,
    /// See `turret_s`.
    pub turret_range: f32,
    /// See `turret_s`.
    pub turret_cool: f32,
    /// The scout drone: the player's numbers, and the seconds the hull waits after launching one.
    pub drone: Option<crate::systems::drone::DroneRules>,
    /// See `drone`.
    pub drone_cool: f32,
    /// The Jump Jets, the player's: reach, damage, the hull's share, cooldown (`system.jump_jets`).
    pub jump_cool: f32,
}

impl KitRules {
    /// From the data, as the player's.
    pub fn from_content(c: &Content) -> Self {
        let rule = |k: &str| c.rule("upgrades", k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32;
        let cool = |id: &str| c.entry("system", id).and_then(|e| e.num("cooldown_s")).unwrap_or(0.0) as f32;
        Self {
            shield_s: rule("shield_s"),
            shield_r: rule("shield_r_m"),
            shield_cool: cool(SHIELD),
            turret_s: rule("turret_s"),
            turret_reach: rule("turret_reach_m"),
            turret_range: rule("turret_range_m"),
            turret_cool: cool(TURRET),
            drone: Some(crate::systems::drone::DroneRules::from_content(c)),
            drone_cool: cool(DRONE),
            jump_cool: cool(JUMP),
        }
    }
}

/// What each Rats hull's modules are doing, by vehicle id: the hit points it had at the last step, until when its
/// dome stands, from when its shield is ready again.
#[derive(Clone, Debug, Default)]
pub struct Kit {
    /// Read at the first step.
    pub rules: Option<KitRules>,
    hp: HashMap<u32, f32>,
    shield_until: HashMap<u32, f32>,
    shield_ready: HashMap<u32, f32>,
    turret_ready: HashMap<u32, f32>,
    /// When each Rats turret on the field was first seen: it stands `turret_s` from then.
    born: HashMap<u32, f32>,
    /// Each hull's scout drone and its wreck (the player's, `crate::systems::drone`), by the hull's id.
    drones: HashMap<u32, crate::systems::drone::Drones>,
    drone_ready: HashMap<u32, f32>,
    drone_goal: HashMap<u32, Vec2>,
    /// When a foe's drone first found us this fight (the radio said so then; a fight's clock gone back is a new one).
    found_said: Option<f32>,
    /// Each hull's jump under way (the mech's Jump Jets, the player's `crate::systems::mech::Jump`), by id.
    jumps: HashMap<u32, crate::systems::mech::Jump>,
    jump_ready: HashMap<u32, f32>,
}

impl Kit {
    /// The drone hull `id` has in the air.
    pub fn drone_of(&self, id: u32) -> Option<&crate::systems::drone::Drone> {
        self.drones.get(&id).and_then(|d| d.drone.as_ref())
    }

    /// Where hull `id`'s jump is, for the drawing (the mech's legs: crouch, flight, landing, how far into each).
    pub fn jump_of(&self, id: u32) -> Option<crate::systems::mech::JumpState> {
        self.jumps.get(&id).map(|j| j.state())
    }

    /// Hull `id` sets off on jump `j` (its waiting time starts now as the system's).
    pub fn start_jump(&mut self, id: u32, j: crate::systems::mech::Jump) {
        self.jumps.insert(id, j);
    }

    /// Every Rats hull's drone and wreck, by the hull's id.
    pub fn drones(&self) -> impl Iterator<Item = (u32, &crate::systems::drone::Drones)> {
        self.drones.iter().map(|(id, d)| (*id, d))
    }

    /// Whether it keeps anything for hull `id`: its hit points seen, its dome or its wait, its turret's wait or a turret's
    /// birth, its drone, its wait or its goal, its jump or its wait.
    pub fn holds(&self, id: u32) -> bool {
        self.hp.contains_key(&id)
            || self.shield_until.contains_key(&id)
            || self.shield_ready.contains_key(&id)
            || self.turret_ready.contains_key(&id)
            || self.born.contains_key(&id)
            || self.drones.contains_key(&id)
            || self.drone_ready.contains_key(&id)
            || self.drone_goal.contains_key(&id)
            || self.jumps.contains_key(&id)
            || self.jump_ready.contains_key(&id)
    }

    /// Forgets every hull `on_field` says is no longer on it: its dome, its turret's wait, its drone (no longer drawn,
    /// no longer an eye), its jump, its waits. A destroyed hull is still on the field (its wreck): it keeps its own.
    pub fn forget(&mut self, on_field: impl Fn(u32) -> bool) {
        self.hp.retain(|id, _| on_field(*id));
        self.shield_until.retain(|id, _| on_field(*id));
        self.shield_ready.retain(|id, _| on_field(*id));
        self.turret_ready.retain(|id, _| on_field(*id));
        self.born.retain(|id, _| on_field(*id));
        self.drones.retain(|id, _| on_field(*id));
        self.drone_ready.retain(|id, _| on_field(*id));
        self.drone_goal.retain(|id, _| on_field(*id));
        self.jumps.retain(|id, _| on_field(*id));
        self.jump_ready.retain(|id, _| on_field(*id));
    }
}

/// Each fixed step, the Rats hulls' systems, the player's, ally or foe alike ([`VehDef::systems`]):
/// - the pulse shield: raised the moment the hull is hit, when it is ready, as the player would; its dome stands
///   `shield_s` over it, moving with it, and stops what is fired from outside ([`Battle::domes`]); then it waits
///   `cooldown_s` from the moment it rose;
/// - the automatic turret: with a foe within the turret's reach and its gun's, when ready, the hull asks for one
///   ([`TURRET_UNIT`], a Rats hull that does not move) on the way to the foe, within `turret_reach_m` of itself; the
///   turret stands `turret_s` from when it is first seen, faces where its gun aims (its model turns whole), then goes;
/// - the scout drone, the player's numbers: with no foe in sight, when ready, the hull launches it over itself. A foe
///   hull only when it searches for us or lost us (it knows a place, `alert`, and sees nothing): the drone flies
///   there and circles it; an ally's flies to the nearest raider on the field, else the nearest Horde vehicle, and
///   follows him. Its time up it blows up in the air for the scene. An ally's eye opens our fog as the player's
///   drone's does ([`Drones::others`]); a foe's tells every hostile hull where the nearest of ours its eye sees is
///   (their `alert`, aging as theirs do), and the radio warns us the first time. Nobody fires at it.
///
/// [`Drones::others`]: crate::systems::drone::Drones::others
#[allow(clippy::too_many_arguments)]
pub fn modules(
    content: Option<Res<Content>>,
    time: Res<Time>,
    mut fleet: ResMut<Fleet>,
    battle: Option<ResMut<Battle>>,
    mut inf: Option<ResMut<Infantry>>,
    tanks: Query<&Tank>,
    ours: Option<ResMut<crate::systems::drone::Drones>>,
    (cfg, mut fx): (Option<Res<crate::config::GameConfig>>, Option<ResMut<crate::systems::fx::Fx>>),
    (map, blockers, mut hulls): (Option<Res<crate::world::VoxelMap>>, Option<Res<crate::systems::obstacles::Blockers>>, Option<ResMut<crate::systems::hittable::Hulls>>),
) {
    let (Some(c), Some(mut b)) = (content, battle) else { return };
    let fleet = &mut *fleet;
    // a hull taken off the field (the sandbox's J, a turret whose time is up, a convoy's truck gone): nothing of it kept
    // (the coordinator, 2026-12-25: its drone stayed over the road)
    let on_field: std::collections::HashSet<u32> = fleet.vehs.iter().map(|v| v.d.id).collect();
    fleet.kit.forget(|id| on_field.contains(&id));
    let r = fleet.kit.rules.get_or_insert_with(|| KitRules::from_content(&c)).clone();
    let now = b.t;
    let tank = tanks.single().ok().map(|t| (t.pos, t.y));
    b.domes.clear();
    let ally_side = fleet.rats_ally;
    // the nearest foe of the Rats' side to `p`: ours (the tank) for a foe hull; the raiders, else the Horde's hulls,
    // for an ally's
    let horde_at: Vec<Vec2> = if ally_side { fleet.vehs.iter().filter(|o| o.hit.alive() && fleet.defs.get(o.kind).is_some_and(|d| d.team != TEAM)).map(|o| o.d.pos).collect() } else { Vec::new() };
    let nearest = |p: Vec2| -> Option<Vec2> {
        if !ally_side {
            return tank.map(|t| t.0);
        }
        let raiders = inf.as_deref().into_iter().flat_map(|i| i.squads.iter().filter(|q| q.side == Side::Raider)).flat_map(|q| q.soldiers.iter().filter(|m| m.on_field()).map(|m| m.pos));
        let near = |it: &mut dyn Iterator<Item = Vec2>| it.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));
        near(&mut raiders.into_iter()).or_else(|| near(&mut horde_at.iter().copied()))
    };
    let mut launch: Vec<(u32, Vec2, f32, Vec2)> = Vec::new();
    let mut asks = Vec::new();
    let mut gone = Vec::new();
    for v in fleet.vehs.iter_mut() {
        let Some(d) = fleet.defs.get(v.kind).filter(|d| d.team == TEAM) else { continue };
        let id = v.d.id;
        let was = fleet.kit.hp.insert(id, v.hit.hp);
        if !v.hit.alive() {
            continue;
        }
        // a turret on the field: its time, and its body faced where its gun aims
        if d.module.as_deref() == Some(TURRET) {
            let born = *fleet.kit.born.entry(id).or_insert(now);
            if now - born >= r.turret_s {
                gone.push(id);
            }
            v.d.heading = v.turret_yaw;
            continue;
        }
        let has = |s: &str| d.systems.iter().any(|x| x == s);
        if has(SHIELD) {
            if was.is_some_and(|h| v.hit.hp < h) && fleet.kit.shield_ready.get(&id).is_none_or(|&t| now >= t) {
                fleet.kit.shield_until.insert(id, now + r.shield_s);
                fleet.kit.shield_ready.insert(id, now + r.shield_cool);
            }
            if let Some(&until) = fleet.kit.shield_until.get(&id)
                && now < until
            {
                b.domes.push((Dome { at: Vec3::new(v.d.pos.x, v.y, v.d.pos.y), r: r.shield_r }, until - now));
            }
        }
        if has(TURRET) && fleet.kit.turret_ready.get(&id).is_none_or(|&t| now >= t) {
            // where its foe is
            let foe = match v.foe {
                Some(super::fire::Foe::Tank) => tank.map(|t| t.0),
                Some(super::fire::Foe::Man(s, m)) => inf.as_deref().and_then(|i| i.squads.get(s)).and_then(|q| q.soldiers.get(m)).map(|m| m.pos),
                Some(super::fire::Foe::Hull(h)) => b.carriers.iter().chain(b.hulls.iter()).find(|x| x.id == h).map(|x| x.at.xz()),
                Some(super::fire::Foe::Point(p)) => Some(p),
                None => None,
            };
            if let Some(f) = foe.filter(|f| f.distance(v.d.pos) <= r.turret_reach + r.turret_range) {
                let dist = f.distance(v.d.pos);
                let at = v.d.pos + (f - v.d.pos).normalize_or_zero() * (dist * 0.5).min(r.turret_reach);
                asks.push(super::Spawn { kind: TURRET_UNIT.into(), at, spread: 2.0, tier: 1, band: None, wps: vec![at], alert: Some(f), hp_k: 1.0, title: None });
                fleet.kit.turret_ready.insert(id, now + r.turret_cool);
            }
        }
        if has(DRONE) {
            // where it sends its drone: a foe's, where it last knew us to be (it searches for us or lost us: never at
            // the fight's start, never where it does not know); an ally's, the nearest raider or Horde vehicle
            let goal = if ally_side { nearest(v.d.pos) } else { v.alert };
            if let Some(to) = goal {
                if let Some(d) = fleet.kit.drones.get_mut(&id).filter(|d| d.drone.is_some()) {
                    // a new goal: straight there; reached, a round of four stops about it
                    let fresh = fleet.kit.drone_goal.get(&id).is_none_or(|g| g.distance(to) > 3.0);
                    if fresh {
                        d.order(to, false);
                        fleet.kit.drone_goal.insert(id, to);
                    } else if d.drone.as_ref().is_some_and(|x| x.path.is_empty()) {
                        for k in 0..4 {
                            d.order(to + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_2) * r.drone.as_ref().map_or(20.0, |x| x.sight_m * 0.7), true);
                        }
                    }
                } else if v.foe.is_none() && fleet.kit.drone_ready.get(&id).is_none_or(|&t| now >= t) {
                    launch.push((id, v.d.pos, v.y, to));
                    fleet.kit.drone_ready.insert(id, now + r.drone_cool);
                    fleet.kit.drone_goal.insert(id, to);
                }
            }
        }
    }
    // the drones: launched, flown over the tops of the infantry's grid, their eyes ours (an ally's) or the Horde's
    if let Some(dr) = r.drone.as_ref() {
        for (id, at, y, to) in launch {
            let d = fleet.kit.drones.entry(id).or_default();
            d.launch(at, y, now, dr);
            d.said.clear();
            d.order(to, false);
            if ally_side && let Some(line) = c.text(&format!("system.{DRONE}.rats_ally_say")) {
                b.say("Radio", line);
            }
        }
        let dt = time.delta_secs();
        let ground = |p: Vec2| inf.as_deref().map_or(0.0, |i| i.nav.cell_at(p).map_or(0.0, |q| i.nav.top_at(q)));
        for d in fleet.kit.drones.values_mut() {
            d.step(dr, now, dt, ground);
            // its time up it blows up in the air, for the scene only, as the player's
            for news in std::mem::take(&mut d.said) {
                if let (crate::systems::drone::DroneNews::Blown(p), Some(f), Some(g)) = (news, fx.as_deref_mut(), cfg.as_deref()) {
                    f.blast(&g.fx, p, 0.8);
                }
            }
        }
        fleet.kit.drones.retain(|_, d| d.drone.is_some() || d.wreck.is_some());
        let eyes: Vec<crate::systems::fog::Eye> = fleet.kit.drones.values().filter_map(|d| d.eye(dr)).collect();
        if ally_side {
            if let Some(mut o) = ours
                && o.others != eyes
            {
                o.others = eyes;
            }
        } else if let Some(i) = inf.as_deref() {
            // a foe's drone: what its eye truly sees within its reach, the nearest of ours (our tank, a man of ours on
            // the field), told to every hostile hull as a sighting that ages as theirs do (`alert_t`); the first time
            // it finds us, the radio says so, once a fight
            let ours_at: Vec<(Vec2, f32)> = tank
                .map(|(p, y)| (p, y + 1.5))
                .into_iter()
                .chain(i.squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter().filter(|m| m.on_field()).map(|m| (m.pos, m.y + 1.5))))
                .collect();
            let seen = eyes.iter().find_map(|e| {
                let from = Vec3::new(e.pos.x, e.y, e.pos.y);
                ours_at.iter().filter(|(p, y)| p.distance(e.pos) <= e.r && sees(&i.nav, from, Vec3::new(p.x, *y, p.y))).min_by(|a, b| a.0.distance(e.pos).total_cmp(&b.0.distance(e.pos))).map(|x| x.0)
            });
            if let Some(p) = seen {
                for o in fleet.vehs.iter_mut().filter(|o| o.hit.alive()) {
                    (o.alert, o.alert_t) = (Some(p), now);
                }
                if fleet.kit.found_said.is_none_or(|t| t > now) {
                    fleet.kit.found_said = Some(now);
                    if let Some(line) = c.text(&format!("system.{DRONE}.rats_found_say")) {
                        b.say("Radio", line);
                    }
                }
            }
        }
    }
    // the Jump Jets (the mech): a jump under way rides its arc; one to start when the way to its foe is barred
    if let (Some(m), Some(g)) = (map.as_deref(), cfg.as_deref()) {
        let ground = crate::systems::obstacles::Over(m, blockers.as_deref());
        jumps(fleet, &mut b, inf.as_deref_mut(), hulls.as_deref_mut(), &ground, g, &c, &r, tank.map(|t| t.0), now, time.delta_secs());
    }
    for s in asks {
        fleet.ask(s);
    }
    if !gone.is_empty() {
        fleet.vehs.retain(|v| !gone.contains(&v.d.id));
        fleet.kit.born.retain(|id, _| !gone.contains(id));
    }
}

/// The Rats hulls' Jump Jets (the mech's, [`JUMP`]), the player's rules (`crate::systems::mech`): each jump under way
/// ticks and carries its hull along its arc; landed, it strikes as the player's does: the men of its foes under it
/// crushed, our tank (a foe's) or the Horde's hulls (an ally's) within reach struck, its own share of it taken. A
/// hull not jumping, ready, that knows its foe more than 12 m off with the straight way there barred (a wall, a
/// building, a crest, at a man's chest), jumps toward it: within the Jump Jets' reach, short of its standoff, on the nearest free ground on that line
/// the player's landing rules allow.
#[allow(clippy::too_many_arguments)]
fn jumps(fleet: &mut Fleet, b: &mut Battle, mut inf: Option<&mut Infantry>, mut hulls: Option<&mut crate::systems::hittable::Hulls>, ground: &impl Ground, cfg: &crate::config::GameConfig, c: &Content, r: &KitRules, tank_at: Option<Vec2>, now: f32, dt: f32) {
    use crate::systems::mech::{Jump, JumpPhase, MechRules, crushed, jump_target, landing_ok, self_damage, struck};
    let ally = fleet.rats_ally;
    for v in fleet.vehs.iter_mut().filter(|v| v.hit.alive()) {
        let Some(d) = fleet.defs.get(v.kind).filter(|d| d.team == TEAM && d.systems.iter().any(|s| s == JUMP)) else { continue };
        let Some(mr) = d.hull.as_deref().and_then(|h| MechRules::from_content(c, h)) else { continue };
        let id = v.d.id;
        if let Some(mut j) = fleet.kit.jumps.remove(&id) {
            // the pose it had, for the drawing to fly it between the two (src/horde/view.rs `sync`): the Horde's drive
            // keeps the poses only when it runs, and in the sandbox it is still till F5 (the jump drawn in jerks of a
            // fixed step, the mech session's measures, 2026-12-25)
            if let Some((p, y)) = j.pose() {
                fleet.prev.insert(id, (p, v.d.heading, y));
            }
            j.tick(&mr, dt);
            if let Some((p, y)) = j.pose() {
                (v.d.pos, v.y, v.vy) = (p, y, y);
                v.d.path.clear();
            }
            if std::mem::take(&mut j.touched) {
                // the landing's blows: the foe side's men crushed, the foe's hulls struck, its share taken
                let side = if ally { Side::Raider } else { Side::Player };
                let mut men = 0;
                if let Some(i) = inf.as_deref_mut() {
                    let all: Vec<(usize, usize, Vec2)> = i.squads.iter().enumerate().filter(|(_, q)| q.side == side).flat_map(|(s, q)| q.soldiers.iter().enumerate().filter(|(_, m)| m.afoot()).map(move |(k, m)| (s, k, m.pos))).collect();
                    let under = crushed(&mr, j.to, all.iter().map(|m| m.2));
                    men = under.len();
                    for k in under {
                        let (s, m, _) = all[k];
                        b.strike_man(&cfg.ai, i, s, m, mr.crush_damage, j.from);
                    }
                }
                let mut hit = 0;
                if ally {
                    if let Some(h) = hulls.as_deref_mut() {
                        let ids = struck(&mr, j.to, h.marks.iter().filter(|m| m.id < crate::systems::transport::TRANSPORT_BASE && m.id != id).map(|m| (m.id, m.pos, m.rad)));
                        hit = ids.len();
                        for on in ids {
                            let own = crate::systems::hittable::OwnHit { damage: mr.jump_damage, pen: mr.jump_pen_mm, dtype: crate::systems::armour::DType::He, stun_s: 0.0 };
                            h.bursts.push(crate::systems::hittable::Burst { at: Vec3::new(j.to.x, j.y_to + 1.0, j.to.y), on: Some(on), vel: Vec3::NEG_Y * 10.0, range: 0.0, pierce: false, dmg: None, blast: Some(0.0), horde: false, shot: None, shock: None, own: Some(own) });
                        }
                    }
                } else if let Some(t) = tank_at
                    && !struck(&mr, j.to, [(0, t, cfg.tank.half_length_m)]).is_empty()
                {
                    b.hurt_tank(mr.jump_damage);
                    hit = 1;
                }
                v.hit.hp -= self_damage(&mr, hit);
                println!("rustline ratti: {} atterra a ({:.1}, {:.1}), {men} schiacciati, {hit} mezzi colpiti", d.id, j.to.x, j.to.y);
            }
            if j.phase != JumpPhase::Idle {
                fleet.kit.jumps.insert(id, j);
            }
            continue;
        }
        if fleet.kit.jump_ready.get(&id).is_some_and(|&t| now < t) {
            continue;
        }
        // its foe, as it knows him; the way there barred
        let Some(foe) = v.alert else { continue };
        let standoff = d.standoff.max(8.0);
        let goal = foe + (v.d.pos - foe).normalize_or_zero() * standoff;
        let gap = goal.distance(v.d.pos);
        if gap < 12.0 || v.d.pos.distance(foe) <= standoff + 2.0 {
            continue;
        }
        let low = |p: Vec2| Vec3::new(p.x, ground.top(p.x, p.y).unwrap_or(v.y) + 1.2, p.y);
        if line_clear(ground, low(v.d.pos), low(goal)) {
            continue;
        }
        // the farthest free landing on the line, within reach
        let far = jump_target(&mr, v.d.pos, goal);
        let step = far.distance(v.d.pos);
        let Some(to) = (0..=(step / 2.0) as usize).map(|k| far + (v.d.pos - far).normalize_or_zero() * (k as f32 * 2.0)).find(|p| p.distance(v.d.pos) > 6.0 && landing_ok(&cfg.tank, &mr, ground, *p)) else { continue };
        let heading = (to - v.d.pos).to_angle();
        let heading = std::f32::consts::FRAC_PI_2 - heading;
        let j = Jump::start(&mr, ground, v.d.pos, v.y, to, heading);
        println!("rustline ratti: {} salta da ({:.1}, {:.1}) a ({:.1}, {:.1}), {:.0} m", d.id, v.d.pos.x, v.d.pos.y, to.x, to.y, to.distance(v.d.pos));
        v.d.heading = heading;
        v.d.path.clear();
        fleet.kit.jumps.insert(id, j);
        fleet.kit.jump_ready.insert(id, now + r.jump_cool);
    }
}

/// Whether the straight line from `a` to `b` stays over the ground's tops (nothing standing in the way), in half-metre
/// steps.
fn line_clear(ground: &impl Ground, a: Vec3, b: Vec3) -> bool {
    let n = (a.distance(b) / 0.5).ceil().max(1.0) as usize;
    (1..n).all(|k| {
        let p = a.lerp(b, k as f32 / n as f32);
        ground.top(p.x, p.z).is_none_or(|t| t < p.y)
    })
}

impl Plugin for RatsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, (mark_allies, modules.after(super::drive_all)).after(crate::systems::transport::fire_all).before(super::fire::aim_fire).run_if(crate::core::battle_runs))
            .add_systems(Update, (announce, minimap_marks).run_if(crate::core::battle_runs))
            .add_systems(Update, sandbox_scene.run_if(resource_exists::<crate::systems::sandbox::Sandbox>).run_if(crate::core::battle_runs));
    }
}
