//! Fire, damage and the raiders' minds (P5, production/porting-plan.md).
//!
//! The rules are the JS's at commit 2d9cd4d (the values in `[combat]` and `[enemy]` of config/game.toml cite their
//! config.js keys):
//!
//! - every soldier fires at the nearest foe he sees within his weapon's range, every `rate_s` (×0.85-1.15). The hit
//!   chance is `acc × clamp(1.25 − 0.6·d/range, 0.35, 1)`, ×0.5 if he walks, ×0.8 if the target walks, ×0.35 behind
//!   heavy cover and ×0.65 behind light cover, ×1.7 against a vehicle (unitstep.js:681-698);
//! - a rifle round that hits the command tank does 0.12 of its damage, times the face it strikes: front 0.5, side 1,
//!   rear 1.7, the front and rear faces 45° either side of the hull's axis (combat.js:26-32, `armorSide`);
//! - the tank's coax (the right button while driving) fires at the raider nearest the line to the mouse
//!   (loadout.js:175-176);
//! - a shell's blast hurts raiders within the round's blast radius × 1.8, linearly less to its edge; the player's own
//!   men are spared (no friendly fire since the JS's iteration 170);
//! - the tank above `crush_speed` runs over the raiders under its hull's box (unitstep.js:129-141);
//! - a raider band patrols its waypoints. What its men see and hear moves it between the states of design/enemy-ai.md
//!   §4.1 (A1, the rules in `ai.rs`): a noise or a quiet foe glimpsed far makes it suspicious (it stops, takes cover
//!   and sends two men to look); a foe noticed, or a man hit, engages it. Engaged, each man keeps to 0.75 of his
//!   range from where the foe was last known, held on the band's leash, closing in beyond it and backing off under
//!   0.6 of it, and looks for cover near there every few seconds. Nobody seen for `lose_s`: it searches the last
//!   point it knew, then goes back to its round. It dives aside from a hull driving at it and runs off once it has
//!   lost 0.6 of its men.
//!
//! Not ported yet: morale (shaken, broken), suppression, chipped cover, stray rounds, the rounds that strike walls,
//! the raiders' other weapons.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    gunnery::{DrawnMan, figure_under_ray},
    armour,
    command::{self as cmdr, BandRole, BandView, Command, Order, OrderVia},
    ai::{AiCfg, BandState, Contact, Errand, Report, TargetKind, Via, Why, FlankPoint, Noise, NoiseKind, Part, Phase, Post, SupLevel, band_morale, cores, flank_bearings, flank_score, gaze, in_view, lead_wait, leashed, look_of, notice_rate, notice_step, timed, to_world, wedge_slot},
    infantry::{Core, Fell, FireOnly, Infantry, InfantryCfg, Pace, Posture, RoleDef, Roe, Side, claim_spot},
    orders::{self, Task},
    fog::Eye,
    pathing::{NavGrid, PathCfg},
    tactics::{Field, Opts, Threat, best_spot, score_spot},
    tank::{Tank, TankCfg, ang_diff},
};

/// Fire and damage, `[combat]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CombatCfg {
    /// The hit chance's range factor: `clamp(near_k − range_k·d/range, min_k, 1)`.
    pub near_k: f32,
    /// See `near_k`.
    pub range_k: f32,
    /// See `near_k`.
    pub min_k: f32,
    /// Hit chance factors: the shooter walks, the target walks.
    pub shooter_moving_k: f32,
    /// See `shooter_moving_k`.
    pub target_moving_k: f32,
    /// Hit chance factors behind heavy and light cover (config.js `cover_factor`, `cover_light`).
    pub cover_heavy_k: f32,
    /// See `cover_heavy_k`.
    pub cover_light_k: f32,
    /// S2 (design/montagna.md), the high ground: a shooter's aim gains this much a metre he stands over his target ...
    #[serde(default)]
    pub high_aim_per_m: f32,
    /// ... up to this factor (0 or 1: no gain) ...
    #[serde(default)]
    pub high_aim_max: f32,
    /// ... and from this many metres over it he fires over low cover: its cover one level less (0: never).
    #[serde(default)]
    pub plunge_m: f32,
    /// S2: an eye sees this much farther a metre it stands over what it looks at ...
    #[serde(default)]
    pub high_sight_per_m: f32,
    /// ... up to this factor of its sight (0 or 1: no gain).
    #[serde(default)]
    pub high_sight_max: f32,
    /// Hit chance factor against a vehicle (at most 1).
    pub vs_vehicle_k: f32,
    /// A weapon's time between rounds varies by up to this share either way.
    pub rate_jitter: f32,
    /// Our men weigh a raider a pinned squad called fire on as this much nearer: × its squared distance (data/
    /// tactics.callfire_k, js/systems/unitstep.js targetK).
    pub callfire_k: f32,
    /// A man who fired within this many seconds is seen at the bands' full sight, quiet or not (js/systems/bandai.js
    /// bandQuietK, js squads.js stealthy: 3 s).
    pub fired_seen_s: f32,
    /// A soldier's eyes and muzzle above his feet, metres.
    pub eye_m: f32,
    /// The aim (the director, 2026-12-19, «A»; design/regolamento.md): a man fires only once his weapon points at what
    /// he fires at, within `aim_ready_deg`, and is raised. It turns half a turn in `aim_max_s` (less as there is less to
    /// turn) and rises in `aim_raise_s`, both at once; it stays raised `aim_hold_s` after he last aimed. Held on the
    /// same target, his rate is his weapon's (crate::systems::infantry::Soldier::take_aim).
    pub aim_max_s: f32,
    /// See `aim_max_s`.
    pub aim_raise_s: f32,
    /// See `aim_max_s`.
    pub aim_ready_deg: f32,
    /// See `aim_max_s`.
    pub aim_hold_s: f32,
    /// The tank: its integrity (config.js `tank_hp`), the height of its hull's middle and coax, metres.
    pub tank_hp: f32,
    /// See `tank_hp`.
    pub tank_mid_m: f32,
    /// Our hull's plates, front, side, rear, mm (`armour.<hull>`, written by [`crate::systems::hull::apply`]).
    pub own_mm: [f32; 3],
    /// A bullet's penetration, mm, and the least share any hit does (`rules.damage.pen_bullet`, `arm_graze`).
    pub pen_bullet: f32,
    /// See `pen_bullet`.
    pub arm_graze: f32,
    /// A man's round takes at most this share of our whole tank (`rules.damage.man_shot_max_k`; only the hostile
    /// specialists' come near it).
    pub man_shot_max_k: f32,
    /// The tank's faces: damage factors (the modules and levels) and the half-angles of the front and rear faces,
    /// degrees.
    pub armor_front: f32,
    /// See `armor_front`.
    pub armor_side: f32,
    /// See `armor_front`.
    pub armor_rear: f32,
    /// See `armor_front`.
    pub armor_front_arc_deg: f32,
    /// See `armor_front`.
    pub armor_rear_arc_deg: f32,
    /// Above this speed (m/s) the tank runs over the raiders under its hull's box, widened by `crush_pad_m`.
    pub crush_speed: f32,
    /// See `crush_speed`.
    pub crush_pad_m: f32,
    /// The coax (production/piano-correzioni-collaudo.md B3, a machine gun beside the cannon): damage a round, seconds
    /// between rounds, its useful range (past it the damage falls to half at `coax_max_m`), base hit chance (the
    /// gunner's own fire), its cone (milliradians, wider on the move by `coax_move_k`, hotter by `mg_heat_spread`),
    /// how far a round flies, how near a vehicle's middle it strikes the hull (metres).
    pub coax_damage: f32,
    /// See `coax_damage`.
    pub coax_rate_s: f32,
    /// See `coax_damage`.
    pub coax_range_m: f32,
    /// See `coax_damage`.
    pub coax_acc: f32,
    /// See `coax_damage`.
    pub coax_spread_mrad: f32,
    /// See `coax_damage`.
    pub coax_move_k: f32,
    /// See `coax_damage`.
    pub coax_max_m: f32,
    /// See `coax_damage`.
    pub coax_hull_r_m: f32,
    /// A man's bullet flies this far past the man it was aimed at (B4), metres.
    pub bullet_past_m: f32,
    /// A shot at a man flies to this share of his height as he is, standing or crouched: aimed at his eyes, a good
    /// roll passed over a crouched man's head (design/bilanciamento.md, the cover defect).
    pub aim_body_k: f32,
    /// A bullet aimed at a man is not stopped by a wall or bank within this of him, metres: the cover he has was
    /// weighed by the hit roll already (`cover_light_k`, `cover_heavy_k`).
    pub cover_pass_m: f32,
    /// A bullet's wound on a man varies by ± this share of the weapon's damage: with every wound the same, a man's
    /// health counted only in whole rounds (100 hp, 20 a round: 5 rounds; 101-120 hp: 6).
    pub dmg_spread: f32,
    /// A bullet within this of our tank's middle strikes its hull (B4), metres.
    pub tank_body_r_m: f32,
    /// The coax's heat (js/loadout.js `tankSystems`): seconds of steady fire from cold to locked, heat shed a second
    /// once it has rested `mg_cool_wait`, the heat a locked coax must cool to before it fires again, the extra
    /// scatter at full heat.
    pub mg_heat_time: f32,
    /// See `mg_heat_time`.
    pub mg_cool: f32,
    /// See `mg_heat_time`.
    pub mg_cool_wait: f32,
    /// See `mg_heat_time`.
    pub mg_unjam: f32,
    /// See `mg_heat_time`.
    pub mg_heat_spread: f32,
    /// The gunner fires the coax on his own at men near the gun's line while the player drives with the right button
    /// free, from this level of the Coassiale up (js loadout.js `tankSystems`, `coax_auto_level`; 4: never), at most
    /// this far off the line, degrees (`coax_auto_deg`).
    pub coax_auto_level: u32,
    /// See `coax_auto_level`.
    pub coax_auto_deg: f32,
    /// A shell's blast on infantry: its radius is the round's blast × `blast_k` (× `ap_blast_k` for AP), its damage the
    /// gun's × `he_inf_k` at the middle, less to nothing at the edge.
    pub blast_k: f32,
    /// See `blast_k`.
    pub he_inf_k: f32,
    /// See `blast_k`.
    pub ap_blast_k: f32,
    /// A tracer stays on screen this long, seconds.
    pub tracer_s: f32,
}

/// The raiders, `[enemy]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EnemyCfg {
    /// The raider's role in `[[role]]` (his speed and rifle) and his integrity (config.js `raider_hp`).
    pub role: String,
    /// See `role`.
    pub hp: f32,
    /// A raider thinks again every `think_s[0]` to `think_s[1]` seconds.
    pub think_s: [f32; 2],
    /// The distance an alert raider keeps from the foe, as a share of his range; he closes in beyond it plus
    /// `close_extra_m` and backs off under it × `back_k`.
    pub band_k: f32,
    /// See `band_k`.
    pub close_extra_m: f32,
    /// See `band_k`.
    pub back_k: f32,
    /// An alert raider at rest without cover looks for it within this many cells, every `rethink_s`, and takes a spot
    /// at most his range less `cover_margin_m` from the foe.
    pub cover_cells: i32,
    /// See `cover_cells`.
    pub rethink_s: f32,
    /// See `cover_cells`.
    pub cover_margin_m: f32,
    /// An alert raider on foot looks for the best spot within this many metres of where his role sends him (js
    /// tactics.js `raiderRole`, `foe_cover_r`), scored as [`crate::systems::tactics::score_spot`] scores it ...
    pub cover_r_m: f32,
    /// ... a metre of height worth this (`foe_high_k`) ...
    pub high_k: f32,
    /// ... and moves only to one this much better than where he stands (`cover_margin`), unless it takes him on.
    pub spot_margin: f32,
    /// The elite's fighting distance, times the others' (`q5_band`; the rabble's is 0.55).
    pub q5_band: f32,
    /// A camp's riflemen hold their own posts, cover within `guard_r_m` of them, while the enemy stays farther than
    /// `guard_counter_m` from the camp's middle (js tactics.js `guard`, iteration 151).
    pub guard_counter_m: f32,
    /// See `guard_counter_m`.
    pub guard_r_m: f32,
    /// A hull driving at a raider within `flee_m` + its speed × `flee_v_k`, its nose within `acos(flee_cos)` of him,
    /// makes him dive `flee_side_m` aside (config.js `raider_flee`).
    pub flee_m: f32,
    /// See `flee_m`.
    pub flee_v_k: f32,
    /// See `flee_m`.
    pub flee_cos: f32,
    /// See `flee_m`.
    pub flee_side_m: f32,
    /// A band that has lost this share of its men runs `retreat_m` away from the tank.
    pub retreat_losses: f32,
    /// See `retreat_losses`.
    pub retreat_m: f32,
}

/// The values the combat rules read.
#[derive(Clone, Copy, Debug)]
pub struct Rules<'a> {
    /// `[combat]`.
    pub combat: &'a CombatCfg,
    /// `[enemy]`.
    pub enemy: &'a EnemyCfg,
    /// `[ai]`: what the raiders see and hear.
    pub ai: &'a AiCfg,
    /// `[infantry]`.
    pub inf: &'a InfantryCfg,
    /// `[[role]]`.
    pub roles: &'a [RoleDef],
    /// `[pathing]`.
    pub pc: &'a PathCfg,
    /// `[tank]`.
    pub tank: &'a TankCfg,
}

/// The best aim a man can have (js unitstep.js `Math.min(0.97, ...)`).
const MAX_AIM: f32 = 0.97;

/// A band hears each kind of noise at most this often, seconds (js bandai.js `bandNoise`).
const HEAR_EVERY_S: f32 = 0.5;

/// Our men on the move make a noise this often, seconds.
const STEP_NOISE_S: f32 = 0.25;

/// How far a raider minds foes, metres, and how many of them, the nearest (js tactics.js `threatsFor(e, 50)`).
const THREAT_M: f32 = 50.0;
/// See [`THREAT_M`].
const THREATS: usize = 4;

/// The squad of ours a band aims its doctrine at (design/percezione-informazione.md §6.3 F9): of those its counter has
/// seen (at 100), the nearest `at` (the band's target), and its suppression, its living men's mean; none while it has
/// seen none.
pub fn target_squad(inf: &Infantry, band: &Band, at: Vec2) -> Option<(usize, f32)> {
    let seen = |s: usize| band.notice.iter().any(|n| n.target == TargetId::Squad(s) && n.m >= 100.0);
    inf.squads
        .iter()
        .enumerate()
        .filter(|(s, q)| q.side == Side::Player && seen(*s))
        .filter_map(|(s, q)| {
            let alive: Vec<_> = q.soldiers.iter().filter(|m| m.alive()).collect();
            let d = alive.iter().map(|m| m.pos.distance(at)).fold(f32::INFINITY, f32::min);
            (!alive.is_empty()).then(|| (d, s, alive.iter().map(|m| m.sup).sum::<f32>() / alive.len() as f32))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, s, sup)| (s, sup))
}

/// The target band `band` fights for (design/enemy-ai.md §4.3, design/percezione-informazione.md P9), of the foes its
/// counter has seen (at 100): the one with the lowest score, its distance from the band's task (a camp's or an
/// ambush's post, else where the band stands) times `tgt_open_k` for a squad mostly moving in the open, times
/// `tgt_alone_k` for one wholly out of the tank's radio range, and the tank's times `tgt_hull_k` for a band with none
/// of `tgt_hull_roles`. None while it has seen nobody.
pub fn band_focus(r: &Rules, inf: &Infantry, tank: &Tank, tank_alive: bool, band: &Band) -> Option<TargetId> {
    let k = &r.ai.command;
    let q = inf.squads.get(band.squad)?;
    let alive: Vec<&crate::systems::infantry::Soldier> = q.soldiers.iter().filter(|m| m.alive()).collect();
    if alive.is_empty() {
        return None;
    }
    let from = match band.post {
        Post::Camp | Post::Ambush => band.wps.first().copied(),
        _ => None,
    }
    .unwrap_or(alive.iter().map(|m| m.pos).sum::<Vec2>() / alive.len() as f32);
    let seen = |t: TargetId| band.notice.iter().any(|n| n.target == t && n.m >= 100.0);
    let mut best: Option<(f32, TargetId)> = None;
    for (s, sq) in inf.squads.iter().enumerate().filter(|(s, sq)| sq.side == Side::Player && seen(TargetId::Squad(*s))) {
        let men: Vec<&crate::systems::infantry::Soldier> = sq.soldiers.iter().filter(|m| m.alive() && m.afoot()).collect();
        if men.is_empty() {
            continue;
        }
        let d = men.iter().map(|m| m.pos.distance(from)).fold(f32::INFINITY, f32::min);
        let open = men.iter().filter(|m| m.cover == 0 && m.moving()).count() * 2 > men.len();
        let alone = tank_alive && men.iter().all(|m| m.pos.distance(tank.pos) > r.inf.radio_range_m);
        let score = d * if open { k.tgt_open_k } else { 1.0 } * if alone { k.tgt_alone_k } else { 1.0 };
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, TargetId::Squad(s)));
        }
    }
    if tank_alive && seen(TargetId::Tank) {
        let can = alive.iter().any(|m| r.roles.get(m.role).is_some_and(|d| k.tgt_hull_roles.iter().any(|h| *h == d.id)));
        let score = tank.pos.distance(from) * if can { 1.0 } else { k.tgt_hull_k };
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, TargetId::Tank));
        }
    }
    best.map(|b| b.1)
}

/// The foes a raider at `pos` minds (js tactics.js `threatsFor`): those of `foes` within [`THREAT_M`] and their own
/// reach that he sees himself from `eye` (design/percezione-informazione.md §6.3 F4), nearest first, at most
/// [`THREATS`]; the tank a hull. With none seen, his band's contact `known`, if any, is the one he minds.
#[allow(clippy::too_many_arguments)]
fn threats_of(r: &Rules, nav: &NavGrid, eye: Vec3, foes: &[Foe], tank: &Tank, tank_alive: bool, pos: Vec2, known: Option<Contact>) -> Vec<Threat> {
    let mut near: Vec<(f32, Threat)> = foes
        .iter()
        .filter(|foe| sees_into(nav, eye, foe.at))
        .filter_map(|foe| {
            let (f, reach) = (foe.at, foe.reach);
            let d = f.xz().distance(pos);
            let veh = tank_alive && foe.target == TargetId::Tank;
            let y = if veh { tank.y } else { f.y - r.combat.eye_m };
            (d <= THREAT_M && d <= reach).then_some((d, Threat { at: f.xz(), y, veh, heading: if veh { tank.heading } else { 0.0 } }))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    if near.is_empty()
        && let Some(c) = known.filter(|c| c.at.distance(pos) <= THREAT_M)
    {
        let y = nav.cell_at(c.at).map_or(0.0, |k| nav.top_at(k));
        near.push((c.at.distance(pos), Threat { at: c.at, y, veh: false, heading: 0.0 }));
    }
    near.into_iter().take(THREATS).map(|x| x.1).collect()
}

/// Where an alert raider on foot at `pos` (his feet at `me_h`) moves against the foe at `tp` (js tactics.js
/// `raiderRole`, a pinner's part): the best spot by [`score_spot`] within `cover_r_m` of a point a bound toward his
/// fighting distance (his `range` × `band_k`, the rabble's 0.55 of it, the elite's `q5_band`), or back from it when too
/// close; on guard (`guard`: his own post and the camp's middle) within `guard_r_m` of his post. A spot only when it
/// beats where he stands by `spot_margin`, or takes him on; suppressed, the nearest cover will do. `ring` keeps every
/// spot within the band's leash.
#[allow(clippy::too_many_arguments)]
fn raider_spot(e: &EnemyCfg, f: &Field, pos: Vec2, me_h: f32, tp: Vec2, range: f32, q: u8, fix: Option<f32>, guard: Option<(Vec2, Vec2)>, ring: Option<(Vec2, f32)>, suppressed: bool, threats: &[Threat]) -> Option<Vec2> {
    // a band that fixes for the general stands off at `fix` of its range (design/ia-generale.md §2.4)
    let band = range * fix.unwrap_or(e.band_k * if q <= 1 { 0.55 } else if q >= 5 { e.q5_band } else { 1.0 });
    let mut o = Opts { range: range * 0.85, min_d: band * 0.7, walk_k: 0.2, high_k: e.high_k, leash: ring, ..Default::default() };
    let l = pos.distance(tp);
    let u = (tp - pos).normalize_or(Vec2::Y);
    let (mut c, mut rr) = (pos, e.cover_r_m);
    if let Some((home, mid)) = guard {
        (c, rr) = (home, e.guard_r_m);
        o.min_d = 0.0;
        o.leash = Some((mid, e.guard_r_m + 6.0));
    } else if l > band + 3.0 {
        c += u * (l - band).min(9.0);
        o.toward = Some(tp - u * band);
        o.prog_k = 0.5;
    } else if l < band * 0.6 {
        c -= u * (band - l).min(6.0);
    }
    if suppressed {
        (o.prog_k, o.walk_k, o.toward) = (0.0, 0.6, None);
    }
    let here = score_spot(f, pos, me_h, pos, threats, &o).unwrap_or(f32::NEG_INFINITY);
    let (sp, s) = best_spot(f, pos, me_h, c, rr, threats, &o)?;
    ((s > here + e.spot_margin || o.toward.is_some()) && sp.distance(pos) > 1.0).then_some(sp)
}

/// What a round is fired at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Squad, man.
    Man(usize, usize),
    /// The command tank.
    Tank,
    /// Nobody: a blind round on an area, to keep heads down there (§7.2).
    Area,
    /// One of the Horde's vehicles, by its id (P15, [`HullMark`]).
    Hull(u32),
}

/// Who fired a coax round ([`Tracer::by`]): the tank's coax, apart from a vehicle's gunner and the men aboard.
pub const COAX_BY: (usize, usize) = (usize::MAX, 1);

/// Who fired a round of a local faction's vehicle (the Merchants' road-train, design/fazioni.md §6.1): not ours, so the
/// band it hits reports nobody of ours there, and the Horde's sappers do not work round it.
pub const FACTION_BY: (usize, usize) = (usize::MAX, 2);

/// A round's track for the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracer {
    /// From the muzzle to where it ended, metres.
    pub from: Vec3,
    /// See `from`.
    pub to: Vec3,
    /// Who fired.
    pub side: Side,
    /// Who fired it: (squad, man) in [`Infantry::squads`]; `usize::MAX` for the tank's coax, a vehicle's gunner or
    /// the men aboard a transport. Its sound is his weapon's (src/presentation/sound.rs).
    pub by: (usize, usize),
    /// Seconds since it was fired.
    pub age: f32,
}

/// The men of band `b` carrying one of the commander's orders to another band (§8.4, P10): out of its moves.
fn couriers(cmd: Option<&Command>, b: usize) -> Vec<usize> {
    cmd.map(|c| c.orders.iter().filter_map(|o| matches!(o.via, OrderVia::Runner(rb, _) if rb == b).then_some(o.via)).filter_map(|v| if let OrderVia::Runner(_, m) = v { Some(m) } else { None }).collect()).unwrap_or_default()
}

impl Band {
    /// How far it follows a foe from its anchor (its post's leash; a camp's or a patrol's band engaged, `hunt_k`
    /// times that; C3). `None`: anywhere. A band the general gave a task keeps to its post's leash: the long chase is
    /// left to the groups sent to hunt, which have none (design/ia-generale.md §2.3).
    pub fn leash(&self, ai: &AiCfg) -> Option<f32> {
        let l = self.post.leash(ai)?;
        let hunting = self.state == BandState::Engaged && matches!(self.post, Post::Patrol | Post::Camp) && !self.ordered;
        Some(if hunting { l * ai.leash_m.hunt_k } else { l })
    }
}

/// Whom a band's sighting counter is on (design/percezione-informazione.md §3.1): one of our squads (its index in
/// [`Infantry::squads`]) or the tank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetId {
    /// A squad of ours.
    Squad(usize),
    /// The command tank.
    Tank,
}

/// A band's sighting counter on one foe (design/percezione-informazione.md §3.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Notice {
    /// Whom it is on.
    pub target: TargetId,
    /// The counter, 0 to 100: suspicious at `notice_sus`, seen at 100.
    pub m: f32,
    /// The fastest rate a man of the band last gave it, points a second, and when (it fills while fresh).
    pub rate: f32,
    /// See `rate`.
    pub rate_t: f32,
    /// The man who gave it (his index in the band's squad), or `None`: one of its vehicles' crews (for the arc of §7).
    pub from: Option<usize>,
    /// Where that man saw the foe: the most visible of the squad (design §10).
    pub at: Vec2,
}

/// A foe a band's men look for (design/percezione-informazione.md §3.2): where, who, how he moves and hides.
#[derive(Clone, Copy, Debug)]
struct Foe {
    at: Vec3,
    target: TargetId,
    kind: TargetKind,
    pace: Pace,
    moving: bool,
    veiled: bool,
    /// He fired within `fired_seen_s`: seen at once in a cone.
    fired: bool,
    /// Beyond this he is not noticed at all (a squad in ambush, `ambush_reveal_m`).
    reach: f32,
    /// His notice's pace × this (a man on the scout's Ricognizione: `PowerFx::recon_seen`).
    seen_k: f32,
}

/// Whether the `k`-th band, of squad `squad` and `men` men, has a radio under a commander of `level` (§8.5, P7): its
/// own dice (the fight's are left as they were), at the level's share; the radio man its second man, its leader
/// alone.
fn radio_of(ai: &AiCfg, level: u8, k: usize, squad: usize, men: usize) -> Option<usize> {
    let mut x = ((k as u64) << 32 | squad as u64).wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    let roll = (x >> 40) as f32 / (1u64 << 24) as f32;
    let share = ai.command.radio_share[usize::from(level.clamp(1, 5)) - 1];
    (men > 0 && roll < share).then_some(usize::from(men >= 2))
}

/// A raider band's mind.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    /// Its squad in [`Infantry::squads`].
    pub squad: usize,
    /// What it is doing (design/enemy-ai.md §4.1) and since when, game seconds.
    pub state: BandState,
    /// See `state`.
    pub since: f32,
    /// When one of its men last saw a foe.
    pub seen_t: f32,
    /// The foe it knows of: where, give or take how much, since when.
    pub contact: Option<Contact>,
    /// Where it belongs, which sets its leash.
    pub post: Post,
    /// Its patrol's waypoints (its route, for the leash) and the one it walks to.
    pub wps: Vec<Vec2>,
    /// See `wps`.
    pub wp: usize,
    /// Its leader (a man's index), and since when it has had none (he died; another takes over after
    /// [`lead_wait`]).
    pub leader: usize,
    /// See `leader`.
    pub leaderless: Option<f32>,
    /// Its quality, 1 (rabble) to 5 (élite): what it knows how to do (§5.2).
    pub quality: u8,
    /// Its cores, as man indices: the fire base first, then the manoeuvre (§5.2).
    pub cores: Vec<Vec<usize>>,
    /// The spot each man was given: no two men take the same (§5.2).
    pub spots: Vec<Option<Vec2>>,
    /// Where the band was last sent as a whole.
    pub target: Option<Vec2>,
    /// Its morale (§8), the point it falls back to, whether it is in rout, when a round last fell on it, when a rout
    /// near it last took its heart.
    pub morale: f32,
    /// See `morale`.
    pub rally: Option<Vec2>,
    /// See `morale`.
    pub routed: bool,
    /// See `morale`.
    pub hit_t: f32,
    /// See `morale`.
    pub chain_t: f32,
    /// Its plan while it fights (A4, §6.1): the fire base, the manoeuvre, the flank point, the phase.
    pub plan: Option<Plan>,
    /// Each man's part in the fight.
    pub parts: Vec<Part>,
    /// What it is doing, in words (F3).
    pub task: &'static str,
    /// The area its fire base fires on blind, and when it last did (the fan on screen).
    pub fan: Option<(Vec2, f32)>,
    /// Each man's own post (js `homeSpot`): where he was set down; a camp's men hold it on guard and go back to it at
    /// ease. Empty: the band's first waypoint.
    pub homes: Vec<Vec2>,
    /// U-S1 (design/citta.md): a band in wait whose post lies in a building has gone in (or found it can't).
    pub housed: bool,
    /// Its sighting counter on each foe it has looked at (design/percezione-informazione.md §3.1).
    pub notice: Vec<Notice>,
    /// Its radio man, a man's index in its squad (design/percezione-informazione.md §6.2, P7): a share of the bands by
    /// the commander's level ([`Battle::set_level`]), every camp. Dead, the band has none.
    pub radio: Option<usize>,
    /// Its runner on his way to a radio, when it has none (§6.2).
    pub runner: Option<Errand>,
    /// The band's target (design/enemy-ai.md §4.3, design/percezione-informazione.md P9): picked by its leader at each
    /// of the doctrine's thoughts ([`band_focus`]); its men fire on it when they see it.
    pub focus: Option<TargetId>,
    /// How much heart its men lose when one of theirs falls, × (1 all of it): a hunter wave sent after our tank
    /// takes its losses (`horde.hunter_steady`; the director, 2026-12-17: the tank alone must fear them).
    pub steady: f32,
    /// The role it was made with (design/ia-generale.md §2.1); [`Battle::band_role`] says what is left of it.
    pub role: BandRole,
    /// When fewer than half its men last stood by the waypoint it walks to: once half of them have stood there
    /// `round_wait_s`, the band walks on without the men who have not come (design/ia-generale.md §1.2: a patrol stood
    /// six minutes on one spot).
    wp_t: f32,
    /// The general gave it a task (design/ia-generale.md §2.3): it no longer follows a foe on its own past its post's
    /// leash; it reports and waits for the order.
    pub ordered: bool,
    /// With a general, in a fight where it is not this band's turn to charge (§2.4): it fixes, from `fix_range_k` of
    /// its weapons' range.
    pub fix: bool,
    /// When the general's last task reached it (fight seconds).
    task_t: f32,
    /// It came in with the Horde's clock (a wave of hunters): it never surrenders (§2.5).
    pub wave: bool,
    /// Where a wave's band came in, on the map's edge ([`Battle::wave_enters`]).
    pub entry: Option<Vec2>,
    /// A wave's band beaten with no structure of the Horde to fall back on (§2.5): it walks to this point on the
    /// map's edge and leaves the map; since when (fight seconds).
    pub leaving: Option<(Vec2, f32)>,
    /// It has surrendered (§2.5).
    pub yielded: Option<Yielded>,
    /// How long one of ours has been upon it while it runs routed, seconds: at `surrender_near_s` it gives up.
    reached_s: f32,
    /// *Appoggia* (§2.1): the point its mortar fires on from where it stands, and until when (fight seconds).
    pub support: Option<(Vec2, f32)>,
    /// It sent a runner since it was last at ease: one an alarm.
    sent: bool,
    /// The men it had lost when it last regrouped: its losses toward `retreat_losses` count from the men it regrouped
    /// with (a band past them fell back again the moment it regrouped, and again, for ever).
    lost_before: usize,
    /// When it last regrouped (fight seconds): the general sends it out again only `rally_s` after (design/
    /// ia-generale.md §2.4).
    regroup_t: f32,
    /// The commander's place it falls back on, when that is a structure of the Horde or the place it was ordered
    /// back to (§2.4): fallen on its way, the band takes the next one standing.
    rally_at: Option<usize>,
    /// When the band last heard each kind of noise (gun, coax, engine): at most once every half second (js bandai.js
    /// `bandNoise`, `heardT`).
    heard_t: [f32; NoiseKind::SLOTS],
    charge_said: bool,
    doctrine_t: f32,
    think: Vec<f32>,
    rethink: Vec<f32>,
    /// When each man last ran for cover on being fired on in the open: once in each of the band's states (`since`).
    ducked: Vec<f32>,
}

/// A trained band's plan (§6.1, bandai.js bandDoctrine).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// Fix, flank, finish.
    pub phase: Phase,
    /// When it began, and when the manoeuvre left.
    pub t0: f32,
    /// See `t0`.
    pub t1: f32,
    /// Where the target was when it began.
    pub at0: Vec2,
    /// The fire base's men and the manoeuvre's.
    pub base: Vec<usize>,
    /// See `base`.
    pub man: Vec<usize>,
    /// The flank point, if one scored enough.
    pub pt: Option<FlankPoint>,
    /// The manoeuvre's men who reached it.
    pub arrived: Vec<usize>,
    /// The target's squad heard "they flank us".
    pub said: bool,
}

/// A place an intercepted message gave (design/percezione-informazione.md §8.6, P11): where it is thought to be, off by
/// up to `err_m`, and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Intercept {
    /// Where, metres.
    pub at: Vec2,
    /// How far off, metres.
    pub err_m: f32,
    /// The fight's seconds.
    pub t: f32,
}

/// The Horde's prison on a stage (design/ia-generale.md §4, step G5d): a cage by a camp or in the base, the prisoners
/// a squad of ours held in it ([`Battle::set_prison`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Prison {
    /// The cage's middle, metres.
    pub at: Vec2,
    /// The prisoners' squad.
    pub squad: usize,
    /// It is the base's: a specialist is among them.
    pub base: bool,
    /// How long the cage has been in the opening, seconds ([`cmdr::take_step`]).
    pub take_s: f32,
    /// How long the alarm has been on for them, seconds ([`cmdr::prison_clock`]), and whether the radio has warned.
    pub alarm_s: f32,
    /// See `alarm_s`.
    pub warned: bool,
    /// How it ended, once it has.
    pub end: Option<PrisonEnd>,
}

/// How a [`Prison`] ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrisonEnd {
    /// The cage opened: the prisoners are free men of ours.
    Freed,
    /// The Horde took them away.
    Moved,
    /// All dead in the cage.
    Dead,
}

/// What became of a structure of the Horde's other than a camp (design/ia-generale.md §4.1, Q15): a depot or the radio
/// post, taken whole by our men or destroyed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StructEvent {
    /// Its place among the commander's.
    pub place: usize,
    /// Where, metres.
    pub at: Vec2,
    /// The radio post; else a depot.
    pub radio: bool,
    /// Taken whole; else destroyed.
    pub taken: bool,
}

/// A band that has surrendered (design/ia-generale.md §2.5): hands up where it stands until one of ours takes it, or
/// until it is left alone long enough to run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Yielded {
    /// Since when (fight seconds); once it leaves, since it left.
    pub since: f32,
    /// How long one of ours has stood by it without a break, seconds: at `surrender_take_s` it is taken.
    pub held_s: f32,
    /// It walks off the map: taken (`true`), or run off after being ignored (`false`).
    pub leaving: Option<bool>,
    /// The health of its men at the last step: less of it, and somebody shot at men with their hands up.
    hp: f32,
}

impl Yielded {
    /// A band that gave up at `since`, its men's health then `hp`, none of ours by it yet and not leaving (the
    /// showcase stages one: presentation/vetrina.rs).
    pub fn new(since: f32, hp: f32) -> Self {
        Self { since, held_s: 0.0, leaving: None, hp }
    }
}

/// A band of ours' taking (§2.5): how many men gave themselves up, and how many of them were specialists. The
/// campaign pays for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    /// Its men alive when it was taken.
    pub men: u32,
    /// Those of them who were the band's specialists.
    pub specialists: u32,
}

/// A man who leaves the map stops this far inside its edge, metres; he is gone within `LEAVE_REACH_M` of that point,
/// or `LEAVE_MAX_S` after he set off if he cannot get there.
const LEAVE_IN_M: f32 = 1.5;
const LEAVE_REACH_M: f32 = 3.0;
const LEAVE_MAX_S: f32 = 120.0;
/// A wave's way out is the ground a man can stand on within this many cells of the point on the edge.
const LEAVE_SNAP_CELLS: i32 = 10;
/// A round that lands on a man this soon after he raised his hands was in the air already, seconds: it does not count
/// as shooting at men who had surrendered.
const YIELD_GRACE_S: f32 = 1.5;

/// A line on the radio (§9): who speaks, what, when.
#[derive(Clone, Debug, PartialEq)]
pub struct Radio {
    /// Game seconds.
    pub t: f32,
    /// Who speaks ("Radio", "Squadra 1").
    pub who: String,
    /// What.
    pub text: String,
}

/// One of our men's hits on a raider, for his experience.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XpHit {
    /// Who fired: his squad and his place in it.
    pub by: (usize, usize),
    /// The raider's health at the full.
    pub foe_hp: f32,
    /// He fell.
    pub kill: bool,
}

/// The fight: the tank's integrity, the raider bands' minds, the rounds in the air, the score.
#[derive(Resource, Clone, Debug)]
pub struct Battle {
    /// The command tank's integrity left and at the start.
    pub tank_hp: f32,
    /// See `tank_hp`.
    pub tank_max: f32,
    /// Where the last round that hurt the tank came from, and the fight's second it struck (the interface's wedge on the
    /// screen's edge toward the shooter; the director, 2026-12-17).
    pub tank_hit_from: Option<(Vec2, f32)>,
    /// The raider bands.
    pub bands: Vec<Band>,
    /// The sandbox's still enemies (src/systems/sandbox.rs): the raiders neither think nor fire, and they still take
    /// hits and die.
    pub raiders_still: bool,
    /// The level of the tank's radio system (`Loadout::lvl("radio")`), set by the interface: above 0 an intercepted
    /// message gives its place too (design/percezione-informazione.md §8.6, P11).
    pub radio_level: u32,
    /// The places intercepted messages gave, newest last: drawn as a circle on the map for `keep_s` seconds.
    pub intercepts: Vec<Intercept>,
    /// Who listens to the Horde's radio this step: where, how far (the tank, our scouts), set in [`Self::step`].
    ears: Vec<(Vec2, f32)>,
    /// By squad: whether it moves quietly, a squad on recon (js/systems/squads.js `stealthy`), set by the campaign
    /// (`campaign::recon`): the bands' counters take its pace as the slow advance at the most (design/percezione-
    /// informazione.md §3.2, §15).
    pub quiet_squads: Vec<bool>,
    /// Where and when the last gun or coax was heard: the tank, if it was there, fired (seen at once in a cone).
    gun_t: Option<(Vec2, f32)>,
    /// Our eyes at the fog's last look (design/percezione-informazione.md §2.3, set by the interface): what the radio
    /// and the arrows say is seen is what the fog shows ([`seen_by_player`]).
    pub eyes: Vec<Eye>,
    /// The raiders a pinned squad called fire on, while marked (squad, man), set by the campaign: our men weigh them
    /// nearer (`callfire_k`).
    pub called: Vec<(usize, usize)>,
    /// Fight seconds each of our men last fired (squad, man): firing, he is seen (`fired_seen_s`).
    pub(crate) fired: HashMap<(usize, usize), f32>,
    /// Fight seconds a man of each squad of ours was last hit by the foe: a squad Prudente answers the fire for
    /// `posture_memory_s` after it (js combat.js `attackedT`).
    attacked: HashMap<usize, f32>,
    /// The rounds of the last `tracer_s`.
    pub tracers: Vec<Tracer>,
    /// Game seconds since the fight began.
    pub t: f32,
    /// Raiders killed, the player's men lost.
    pub kills: u32,
    /// The Horde's technicals destroyed (the «Sfasciatecniche» achievement, `hull::earned`).
    pub techs: u32,
    /// Raiders the tank ran over (for the sound, js unitstep.js:141 `crunch`).
    pub crushed: u32,
    /// See `kills`.
    pub losses: u32,
    /// Our men's hits on raiders since [`crate::systems::jobs`] last took them: who fired, the raider's health at the
    /// full, whether he fell (js combat.js:53 and :77, `giveXp` for a hit and a kill).
    pub xp: Vec<XpHit>,
    /// The bands taken since the campaign last looked (§2.5): it pays for them and empties the list.
    pub taken: Vec<Taken>,
    /// Somebody shot at men who had surrendered: for the rest of the stage no band surrenders.
    pub no_quarter: bool,
    /// The vehicles of the clock's waves destroyed: counted in `kills`, and paying nothing (§4.3).
    pub veh_free: u32,
    /// The first wave of the clock has been told of on the radio.
    hunters_said: bool,
    /// The commander's places a prisoner has told us of.
    told: Vec<usize>,
    /// The Horde's depots and radio post taken or destroyed since the campaign last looked (§4.1): it pays for them,
    /// remembers them and empties the list.
    pub struct_events: Vec<StructEvent>,
    /// The Horde's depots blown up on this stage: each costs its later waves vehicles (§4).
    pub fuel_lost: u32,
    /// How long each structure has been in the taking, seconds, by place index (§4.1).
    pub take_t: Vec<f32>,
    /// The Horde's prison on the stage, if it has one (design/ia-generale.md §4, step G5d).
    pub prison: Option<Prison>,
    /// A place the Horde keeps off, and by how many metres (a cult's shrine, the rats' enclave: `settle_clear_m`,
    /// design/ia-generale.md §2.1): no band has its post of rest nearer it, and the general takes no place nearer it
    /// but its camps and depots, which the map keeps off already.
    pub keep_off: Option<(Vec2, f32)>,
    /// The medics' save from death ([`crate::systems::jobs`] sets it each step; js loadout.js `medicSave`).
    pub medic: Option<crate::systems::jobs::MedicRule>,
    /// The trades' powers on our men's fire ([`crate::systems::jobs`] sets it each step, design/soldati.md §5): the
    /// machine gunner's suppression cone, the sniper's .50 rounds.
    pub fx: Option<crate::systems::jobs::PowerFx>,
    /// The covers our .50 rounds struck since the trades last looked: where the man behind it stood, where the shooter
    /// did (crate::systems::jobs `chip_cover`).
    pub chips: Vec<(Vec2, Vec2)>,
    /// Where our plasma bolts struck a wall or a building since the trades last looked, and how wide a ball of it each
    /// eats, metres (crate::systems::jobs `eat_wall`; design/ratti-nuove-unita.md §2).
    pub digs: Vec<(Vec3, f32)>,
    /// Our heavy small arms' rounds on a vehicle or a structure since the bodies last looked: the hit (its damage × the
    /// weapon's `hull_k`), the armour it goes through and its calibre, mm (crate::systems::hittable `relay`).
    pub hull_bolts: Vec<(HullHit, f32, f32)>,
    /// Our men in their optical camouflage this step, each with how near the foe must be to see him, metres: the foot
    /// raider's sight × his role's `cloak_k` ([`Battle::hides`]; design/ratti-nuove-unita.md §2).
    pub cloaked: HashMap<(usize, usize), f32>,
    /// The raiders' side's men in their optical camouflage no eye of ours sees this step: nobody of ours fires at them
    /// by himself (the Rats' hostile covert operative, design/ratti-nuove-unita.md §2).
    pub veiled: HashSet<(usize, usize)>,
    /// Our men a medic saved since the trades last looked: the medic, the man.
    pub saves: Vec<((usize, usize), (usize, usize))>,
    /// Rounds fired and rounds that hit, all sides.
    pub shots: u32,
    /// See `shots`.
    pub hits: u32,
    /// The Horde's board of contacts: what its bands have seen or heard, with how sure and how old (D1: no band knows
    /// more than the board).
    pub board: Vec<Contact>,
    /// The radio's lines, newest last (§9).
    pub radio: Vec<Radio>,
    /// The reports on their way to the board (design/percezione-informazione.md §6.2, P7).
    pub reports: Vec<Report>,
    /// The Horde's commander's level, 1 to 5 (§8.5): the share of its bands with a radio. Set by the campaign from
    /// the sector's tier; 1 elsewhere.
    pub cmd_level: u8,
    /// The Horde's pressure on the campaign, 0 to 5 (design/ia-generale.md §3.2): the general's cap rises by it.
    /// Set by the campaign; 0 elsewhere.
    pub cmd_pressure: u8,
    /// The board's reports on the tank (a part of `board`, P10): what the commander's rule 2 reads.
    pub hull_board: Vec<Contact>,
    /// The Horde's commander of this stage (design/percezione-informazione.md §8, P10), once it has deployed.
    pub command: Option<Command>,
    /// What the bands learnt this step, for the reports and the shouts: the band, the contact, whether it was at ease.
    learnt: Vec<(usize, Contact, bool)>,
    /// Blind rounds the fire bases fired on an area (§7.2).
    pub blind_shots: u32,
    /// Rounds a manoeuvre hit the player's men with from its flank point, and when the first did (A4).
    pub flank_hits: u32,
    /// See `flank_hits`.
    pub flank_hit_t: Option<f32>,
    /// Lines said on the radio since the battle began (the HUD passes on the ones it has not: `radio` keeps the last
    /// 32 only).
    pub radio_said: u64,
    /// This battle's number in the run, from 1: a new battle is told from the old one by it.
    pub serial: u64,
    /// The bodies of the Horde's vehicles by their ids, as the cannon's rounds meet them, for the player's coax
    /// ([`player_flight`]); set each frame with `hulls`.
    pub bodies: Vec<(u32, DrawnMan)>,
    /// The Horde's vehicles the player's men and the coax may fire at, set each frame by `crate::horde` (P15).
    pub hulls: Vec<HullMark>,
    /// The rounds that hit one of them, for `crate::horde` to take off its plates and empty (P15).
    pub hull_hits: Vec<HullHit>,
    /// Rounds the Horde's vehicles fired this step (their turret machine guns), landed with the men's (P15 (c)).
    pub foreign: Vec<ForeignRound>,
    /// Our transports the raiders may fire at, set each frame by `transport.rs` (phase 6, slice 4): a round that hits
    /// one goes to [`Battle::hull_hits`] for its plates.
    pub carriers: Vec<HullMark>,
    /// Rounds our transports' mounted guns fired this step, landed with our men's (phase 6, slice 4).
    pub carried: Vec<ForeignRound>,
    /// The Rats' pulse shield over the tank while it stands (design/ratti-nuove-unita.md §3, `crate::systems::shield`),
    /// set each step by the active systems: what is fired from outside stops on its skin.
    pub dome: Option<crate::systems::shield::Dome>,
    /// Where rounds stopped on the dome since the drawing last took them (it flashes there).
    pub dome_stops: Vec<Vec3>,
    /// How many rounds stopped on the dome this fight (the proofs count them; the drawing empties `dome_stops`).
    pub dome_hits: u32,
    /// The domes of the Rats' hulls on the field (their hull's own pulse shield, `crate::horde::rats::modules`), set
    /// each step, each with its seconds left: they stop what is fired from outside as [`Self::dome`] does.
    pub domes: Vec<(crate::systems::shield::Dome, f32)>,
    pinned_said: Vec<bool>,
    noises: Vec<Noise>,
    /// The noises of the last seconds, with when (fight seconds): the Horde's vehicles on their own hear them too (C3).
    pub heard: Vec<(Noise, f32)>,
    coax_cool: f32,
    /// What the command vehicle's own ability does this step: the damage it takes, its turret, our men near it
    /// ([`crate::systems::hull_ability`]).
    pub hull_aid: crate::systems::hull_ability::HullAid,
    /// How far every eye sees and how often a shot beyond `aim_near_m` hits, as shares: 1 but in a sandstorm
    /// ([`crate::systems::storm`]).
    pub sight_k: f32,
    /// See `sight_k`.
    pub aim_k: f32,
    /// See `sight_k`, metres.
    pub aim_near_m: f32,
    /// The coax's heat, 0 cold to 1 locked, and whether it is locked until it cools to `mg_unjam`.
    pub coax_heat: f32,
    /// See `coax_heat`.
    pub coax_jam: bool,
    /// The heat the coax bears and how fast it cools, as factors (the Coassiale's level, `TankStats`).
    pub coax_bear: f32,
    /// See `coax_bear`.
    pub coax_cool_k: f32,
    coax_idle: f32,
    coax_said: f32,
    /// The man the gunner fires the coax at on his own (js `state.coaxAuto`): the sight marks him.
    pub coax_auto: Option<Vec3>,
    /// The coax's muzzle beside the gun, set each step by the fight (`None`: the hull's middle).
    pub coax_from: Option<Vec3>,
    rng: u64,
}

/// Whether the player sees a raider at `pos` standing on `y`, `hidden` in a veil or not (design/percezione-
/// informazione.md §2.3): one of our `eyes` (the fog's, [`Battle::eyes`]) reaches him ([`Eye::reaches`], the fog's own
/// rule) with a clear line to his head, the bush he stands in apart (as [`crate::systems::fog::Fog::sees`]). With no
/// eyes yet (before the fog's first look, or a fight without one), our men on the field and the tank, each all round
/// at a raider's sight.
#[allow(clippy::too_many_arguments)]
pub fn seen_by_player(r: &Rules, inf: &Infantry, tank: &Tank, tank_alive: bool, eyes: &[Eye], pos: Vec2, y: f32, hidden: bool) -> bool {
    let all_round;
    let eyes = if eyes.is_empty() {
        all_round = field_eyes(r, inf, tank, tank_alive);
        &all_round[..]
    } else {
        eyes
    };
    eyes.iter().any(|e| eye_sees(r, inf, e, pos, y, hidden))
}

/// Our eyes when the fog has given none (before its first look, or a fight without one): our men on the field and the
/// tank, each all round at a raider's sight, a scout's seeing a hidden man farther (`hide_see_scout_k`); each of our
/// men's knows whose it is (`Eye::by`).
pub fn field_eyes(r: &Rules, inf: &Infantry, tank: &Tank, tank_alive: bool) -> Vec<Eye> {
    let p = &r.ai.perception;
    let mut v: Vec<Eye> = Vec::new();
    for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.our_eyes()) {
        // (not the Horde's prisoners held in its cage, `yielded`: no lookouts of ours)
        for (i, m) in q.soldiers.iter().enumerate().filter(|(_, m)| m.on_field() && !m.yielded) {
            // a scout sees a hidden man farther than any man, as far as he sees with his thermal sight (his level 3,
            // design/soldati.md §5)
            let scout = r.roles.get(m.role).is_some_and(|d| d.is("scout"));
            let hide_k = match (scout, m.job.has(crate::systems::jobs::Power::Thermal)) {
                (true, true) => 1.0,
                (true, false) => p.hide_see_scout_k,
                _ => p.hide_see_k,
            };
            v.push(Eye { hide_k, by: Some((s, i)), ..Eye::all_round(m.pos, m.y + r.combat.eye_m, r.ai.sight_m) });
        }
    }
    if tank_alive {
        v.push(Eye { hide_k: p.hide_see_k, ..Eye::all_round(tank.pos, tank.y + r.combat.tank_mid_m, r.ai.sight_m) });
    }
    v
}

/// Whether eye `e` sees a raider at `pos` standing on `y`, `hidden` in a veil or not: its reach and cone
/// ([`Eye::reaches`]) and a clear line to his head, the bush he stands in apart.
pub fn eye_sees(r: &Rules, inf: &Infantry, e: &Eye, pos: Vec2, y: f32, hidden: bool) -> bool {
    let head = y + MAN_HEAD_M;
    e.reaches(pos, head, hidden, r.ai.perception.touch_m, r.combat.high_sight_per_m, r.combat.high_sight_max) && sees_into(&inf.nav, Vec3::new(e.pos.x, e.y, e.pos.y), Vec3::new(pos.x, head, pos.y))
}

/// A man's head over his feet, metres: where an eye looks to see him (the fog's `seen_men` and [`seen_by_player`]).
pub const MAN_HEAD_M: f32 = 1.8;

/// One round a step decided: who fired, at whom, the damage if it hit.
struct Round {
    side: Side,
    by: (usize, usize),
    from: Vec3,
    target: Target,
    to: Vec3,
    hit: bool,
    damage: f32,
    sup: f32,
    /// A bullet really flown (B3-B4): a miss ends where it stopped, not scattered round the target.
    exact: bool,
}

/// The chance a rifle round hits: `acc` the weapon's, `d` metres to the target of a weapon of `range` metres; whether
/// the shooter and the target walk; the target's cover (0, 1 light, 2 heavy); whether the target is a vehicle.
#[allow(clippy::too_many_arguments)]
pub fn hit_chance(c: &CombatCfg, acc: f32, d: f32, range: f32, shooter_moving: bool, target_moving: bool, cover: u8, vehicle: bool) -> f32 {
    let mut a = acc * (c.near_k - d / range.max(1e-3) * c.range_k).clamp(c.min_k, 1.0);
    if shooter_moving {
        a *= c.shooter_moving_k;
    }
    if target_moving {
        a *= c.target_moving_k;
    }
    a *= cover_k(c, cover);
    if vehicle {
        a = (a * c.vs_vehicle_k).min(1.0);
    }
    a
}

/// The cover a man of `role` at `at` has against a shooter at `from`: the ground's ([`NavGrid::cover_at`]), only a
/// cover that rises the role's `cover_min_m` over his feet for the powered armour (design/ratti-nuove-unita.md §2).
pub fn man_cover(nav: &NavGrid, role: &RoleDef, at: Vec2, from: Vec2, pc: &PathCfg) -> u8 {
    nav.cell_at(at).map_or(0, |cell| nav.cover_at_min(cell, Some((from - at).normalize_or_zero()), pc, role.cover_min_m))
}

/// The factor cover `cover` (0, 1 light, 2 heavy) puts on the chance of being hit.
pub fn cover_k(c: &CombatCfg, cover: u8) -> f32 {
    match cover {
        2 => c.cover_heavy_k,
        1 => c.cover_light_k,
        _ => 1.0,
    }
}

/// S2 (design/montagna.md): a shooter's aim `dh` metres over his target (negative: under it), a factor of his hit
/// chance; under or level, none.
///
/// ```
/// let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
/// let c = rustline::config::GameConfig::load(&path).unwrap().combat;
/// assert_eq!(rustline::systems::combat::high_aim(&c, -5.0), 1.0);
/// assert!(rustline::systems::combat::high_aim(&c, 10.0) > 1.2);
/// ```
pub fn high_aim(c: &CombatCfg, dh: f32) -> f32 {
    (1.0 + c.high_aim_per_m * dh.max(0.0)).min(c.high_aim_max.max(1.0))
}

/// S2: a target's cover against a shooter `dh` metres over it: one level less from `plunge_m` up (fire over low
/// cover from above).
pub fn plunge(c: &CombatCfg, dh: f32, cover: u8) -> u8 {
    if c.plunge_m > 0.0 && dh >= c.plunge_m { cover.saturating_sub(1) } else { cover }
}

/// S2: an eye's sight `dh` metres over what it looks at, a factor of its sight.
pub fn high_sight(c: &CombatCfg, dh: f32) -> f32 {
    (1.0 + c.high_sight_per_m * dh.max(0.0)).min(c.high_sight_max.max(1.0))
}

/// The damage factor of the tank's face a round from `from` (metres) strikes: front, side or rear of a hull at `pos`
/// heading `heading`.
pub fn armour_k(c: &CombatCfg, pos: Vec2, heading: f32, from: Vec2) -> f32 {
    [c.armor_front, c.armor_side, c.armor_rear][own_face(c, pos, heading, from)]
}

/// The face of our hull at `pos` heading `heading` a round from `from` meets: 0 front, 1 side, 2 rear.
pub fn own_face(c: &CombatCfg, pos: Vec2, heading: f32, from: Vec2) -> usize {
    let to = from - pos;
    let rel = ang_diff(heading, to.x.atan2(to.y)).abs();
    if rel < c.armor_front_arc_deg.to_radians() {
        0
    } else if rel > std::f32::consts::PI - c.armor_rear_arc_deg.to_radians() {
        2
    } else {
        1
    }
}

/// The share of a round's damage our tank takes, by the one simple model every vehicle takes: the plate of the face
/// it meets ([`own_face`], `own_mm`) against its penetration `pen` ([`armour::pass_k`]), times that face's modules
/// and levels ([`armour_k`]). The damage type's share on a vehicle (`dk_*_veh`) is the caller's.
pub fn own_take(c: &CombatCfg, r: &armour::ArmRules, pos: Vec2, heading: f32, from: Vec2, dt: armour::DType, pen: f32) -> f32 {
    let f = own_face(c, pos, heading, from);
    armour::pass_k(r, dt, pen, c.own_mm[f]) * [c.armor_front, c.armor_side, c.armor_rear][f]
}

/// The distance from `p` to the segment `a`-`b`, metres.
pub fn seg_dist(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + d * t).distance(p)
}

/// Whether the line from `a` to `b` (metres) clears the walkable surface's tops: every cell between them, theirs
/// apart, lower than the line where it crosses. The cells of a building either end stands in do not block it: a man
/// inside sees and fires from its windows (js entities.js `canSee`, `lineClearPast`).
pub fn sees(nav: &NavGrid, a: Vec3, b: Vec3) -> bool {
    line_clear(nav, a, b, true)
}

/// Whether the line from `a` to `b` is clear as [`sees`], save that the bush `b` stands in does not hide him: a man
/// inside a veil is seen, slowly (design/percezione-informazione.md §2.3, §3.2, the veil's `k_riparo`); the bushes
/// between still hide him.
pub fn sees_into(nav: &NavGrid, a: Vec3, b: Vec3) -> bool {
    line_clear(nav, a, b, false)
}

/// [`sees`] and [`sees_into`]: `own_bush` whether the bush `b` stands in hides him.
fn line_clear(nav: &NavGrid, a: Vec3, b: Vec3, own_bush: bool) -> bool {
    // nobody sees through a smoke screen (js entities.js `canSee`, `smokeBlocks`)
    if nav.smokes.iter().any(|&(c, r)| seg_dist(a.xz(), b.xz(), c) < r) {
        return false;
    }
    let (ca, cb) = (nav.cell_at(a.xz()), nav.cell_at(b.xz()));
    let (ba, bb) = (ca.map_or(0, |c| nav.bld_at(c)), cb.map_or(0, |c| nav.bld_at(c)));
    let len = (b - a).xz().length();
    // a bush hides the man in it, and what is behind it, from an eye beyond `veil_see_m` (the eye's own bush apart)
    let veiled = len > nav.veil_see_m;
    if own_bush && veiled && cb.is_some_and(|c| Some(c) != ca && nav.veil_at(c) > 0.0 && nav.top_at(c) + nav.veil_at(c) > b.y) {
        return false;
    }
    let n = (len / (nav.cell_m * 0.5)).ceil() as i32;
    for k in 1..n {
        let p = a.lerp(b, k as f32 / n as f32);
        let Some(c) = nav.cell_at(p.xz()) else { return false };
        if Some(c) == ca || Some(c) == cb {
            continue;
        }
        if veiled && nav.veil_at(c) > 0.0 && nav.top[c.x as usize + nav.n[0] * c.y as usize] + nav.veil_at(c) > p.y {
            return false;
        }
        let bc = nav.bld_at(c);
        if bc != 0 && (bc == ba || bc == bb) {
            continue;
        }
        if nav.top[c.x as usize + nav.n[0] * c.y as usize] > p.y {
            return false;
        }
    }
    true
}

impl Battle {
    /// A round from `from` took `lost` from the tank: kept as [`Battle::tank_hit_from`] when it took anything.
    pub fn hit_tank_from(&mut self, from: Vec2, lost: f32) {
        if lost > 0.0 {
            self.tank_hit_from = Some((from, self.t));
        }
    }

    /// Our tank loses `lost` integrity, less what its hull's ability stops (the MBT's Torretta Fortificata,
    /// [`Self::hull_aid`]); what it really lost.
    pub fn hurt_tank(&mut self, lost: f32) -> f32 {
        let lost = (lost * self.hull_aid.taken_k).max(0.0);
        self.tank_hp = (self.tank_hp - lost).max(0.0);
        lost
    }

    /// A fight with the tank whole, no bands yet, its dice seeded with `seed`.
    pub fn new(c: &CombatCfg, seed: u64) -> Self {
        Self {
            tank_hp: c.tank_hp,
            tank_max: c.tank_hp,
            tank_hit_from: None,
            bands: Vec::new(),
            raiders_still: false,
            radio_level: 0,
            intercepts: Vec::new(),
            ears: Vec::new(),
            quiet_squads: Vec::new(),
            gun_t: None,
            eyes: Vec::new(),
            called: Vec::new(),
            fired: HashMap::new(),
            attacked: HashMap::new(),
            tracers: Vec::new(),
            t: 0.0,
            kills: 0,
            techs: 0,
            crushed: 0,
            losses: 0,
            xp: Vec::new(),
            taken: Vec::new(),
            no_quarter: false,
            veh_free: 0,
            hunters_said: false,
            told: Vec::new(),
            struct_events: Vec::new(),
            fuel_lost: 0,
            take_t: Vec::new(),
            keep_off: None,
            prison: None,
            medic: None,
            fx: None,
            chips: Vec::new(),
            digs: Vec::new(),
            hull_bolts: Vec::new(),
            cloaked: HashMap::new(),
            veiled: HashSet::new(),
            saves: Vec::new(),
            shots: 0,
            hits: 0,
            board: Vec::new(),
            radio: Vec::new(),
            reports: Vec::new(),
            cmd_level: 1,
            cmd_pressure: 0,
            hull_board: Vec::new(),
            command: None,
            learnt: Vec::new(),
            blind_shots: 0,
            flank_hits: 0,
            flank_hit_t: None,
            radio_said: 0,
            serial: {
                static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            },
            pinned_said: Vec::new(),
            noises: Vec::new(),
            heard: Vec::new(),
            coax_cool: 0.0,
            hull_aid: Default::default(),
            sight_k: 1.0,
            aim_k: 1.0,
            aim_near_m: 0.0,
            coax_heat: 0.0,
            coax_jam: false,
            coax_bear: 1.0,
            coax_cool_k: 1.0,
            coax_idle: 0.0,
            coax_said: -99.0,
            coax_auto: None,
            coax_from: None,
            rng: seed | 1,
            hulls: Vec::new(),
            bodies: Vec::new(),
            hull_hits: Vec::new(),
            foreign: Vec::new(),
            carriers: Vec::new(),
            carried: Vec::new(),
            dome: None,
            dome_stops: Vec::new(),
            dome_hits: 0,
            domes: Vec::new(),
        }
    }

    /// A step of a round flying from `a` to `b`: true when it crosses the pulse shield's skin inward, where it stops
    /// (the point kept for the drawing's flash); a round fired from inside, or already inside, goes on.
    pub fn dome_cut(&mut self, a: Vec3, b: Vec3) -> bool {
        let Some(p) = self.all_domes().find_map(|d| d.entry(a, b)) else { return false };
        self.dome_stops.push(p);
        self.dome_hits += 1;
        true
    }

    /// Every dome standing: the one over our tank, then the Rats' hulls'.
    pub fn all_domes(&self) -> impl Iterator<Item = crate::systems::shield::Dome> + '_ {
        self.dome.into_iter().chain(self.domes.iter().map(|d| d.0))
    }

    /// Whether `p` is under a dome that `from` is outside of: a burst or a flame from there does not reach it.
    pub fn spared(&self, p: Vec3, from: Vec3) -> bool {
        self.all_domes().any(|d| d.inside(p) && !d.inside(from))
    }

    /// The mind of the raider squad `squad` of `men` men of `quality` (1-5), patrolling `wps`.
    pub fn add_band(&mut self, ai: &AiCfg, squad: usize, men: usize, quality: u8, wps: Vec<Vec2>) {
        let think = (0..men).map(|i| i as f32 * 0.1).collect();
        self.bands.push(Band {
            squad,
            state: BandState::Calm,
            since: 0.0,
            seen_t: 0.0,
            contact: None,
            post: Post::Patrol,
            wps,
            wp: 0,
            leader: 0,
            leaderless: None,
            quality,
            cores: cores(men, ai.core_min),
            spots: vec![None; men],
            target: None,
            morale: 0.0,
            rally: None,
            routed: false,
            hit_t: 0.0,
            chain_t: f32::NEG_INFINITY,
            plan: None,
            parts: vec![Part::Pin; men],
            task: "",
            fan: None,
            homes: Vec::new(),
            housed: false,
            notice: Vec::new(),
            radio: None,
            runner: None,
            focus: None,
            role: BandRole::default(),
            wp_t: 0.0,
            ordered: false,
            fix: false,
            task_t: f32::NEG_INFINITY,
            wave: false,
            entry: None,
            leaving: None,
            yielded: None,
            reached_s: 0.0,
            support: None,
            sent: false,
            steady: 1.0,
            lost_before: 0,
            regroup_t: f32::NEG_INFINITY,
            rally_at: None,
            heard_t: [f32::NEG_INFINITY; NoiseKind::SLOTS],
            charge_said: false,
            doctrine_t: 0.0,
            think,
            rethink: vec![0.0; men],
            ducked: vec![f32::NEG_INFINITY; men],
        });
        let k = self.bands.len() - 1;
        self.bands[k].radio = radio_of(ai, self.cmd_level, k, squad, men);
    }

    /// The Horde's commander at `level` (1-5, §8.5): the bands already down roll their radio again by its share; the
    /// camps keep theirs.
    pub fn set_level(&mut self, ai: &AiCfg, inf: &Infantry, level: u8) {
        self.cmd_level = level.clamp(1, 5);
        for k in 0..self.bands.len() {
            let band = &self.bands[k];
            if band.post == Post::Camp {
                continue;
            }
            let men = inf.squads.get(band.squad).map_or(0, |q| q.soldiers.len());
            self.bands[k].radio = radio_of(ai, self.cmd_level, k, band.squad, men);
        }
    }

    /// A number in [0, 1) from the fight's dice (xorshift64*).
    pub(crate) fn roll(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A noise made at `at`: the bands that hear it learn of it at their next step.
    pub fn hear(&mut self, kind: NoiseKind, at: Vec2) {
        if matches!(kind, NoiseKind::Gun | NoiseKind::Mg) {
            self.gun_t = Some((at, self.t));
        }
        self.noises.push(Noise { at, kind });
    }

    /// Band `b`'s sighting counter on `target`, 0 to 100 (0 when it has never looked at it).
    pub fn notice_m(&self, b: usize, target: TargetId) -> f32 {
        self.bands.get(b).and_then(|band| band.notice.iter().find(|n| n.target == target)).map_or(0.0, |n| n.m)
    }

    /// A look of band `b`'s man `from` (or of a crew, `None`) at `target` seen at `at`, filling at `rate` (infinite: at
    /// once, design/percezione-informazione.md §3.2): the band keeps its fastest fresh eye. At 100 it is a contact seen.
    pub(crate) fn look_at(&mut self, ai: &AiCfg, b: usize, from: Option<usize>, target: TargetId, rate: f32, at: Vec2) {
        let t = self.t;
        let p = &ai.perception;
        let band = &mut self.bands[b];
        let k = match band.notice.iter().position(|n| n.target == target) {
            Some(k) => k,
            None => {
                band.notice.push(Notice { target, m: 0.0, rate: 0.0, rate_t: f32::NEG_INFINITY, from, at });
                band.notice.len() - 1
            }
        };
        let n = &mut band.notice[k];
        if t - n.rate_t >= p.notice_fresh_s || n.from == from || rate >= n.rate {
            (n.rate, n.rate_t, n.from, n.at) = (rate, t, from, at);
        }
        if rate.is_infinite() {
            n.m = 100.0;
        }
        if n.m >= 100.0 {
            let at = n.at;
            self.sense(ai, b, Contact { at, err_m: 0.0, t, seen: true, why: Why::Seen });
        }
    }

    /// Every band's counters a step on (design/percezione-informazione.md §3.1): filled while a look is fresh, held,
    /// then emptied. Crossing `notice_sus` the band is suspicious of a point off by `notice_sus_err_m`; reaching 100 it
    /// has seen.
    fn notice_tick(&mut self, ai: &AiCfg, dt: f32) {
        let p = &ai.perception;
        let t = self.t;
        let mut events = Vec::new();
        for (b, band) in self.bands.iter_mut().enumerate() {
            for n in &mut band.notice {
                let prev = n.m;
                let since = t - n.rate_t;
                n.m = notice_step(p, n.m, (since < p.notice_fresh_s).then_some(n.rate), since, dt);
                if prev < 100.0 && n.m >= 100.0 {
                    events.push((b, n.at, true));
                } else if prev < p.notice_sus && n.m >= p.notice_sus {
                    events.push((b, n.at, false));
                }
            }
        }
        for (b, at, seen) in events {
            let c = if seen {
                Contact { at, err_m: 0.0, t, seen, why: Why::Seen }
            } else {
                Contact { at: at + self.scatter(p.notice_sus_err_m), err_m: p.notice_sus_err_m, t, seen, why: Why::Seen }
            };
            self.sense(ai, b, c);
        }
    }

    /// A point up to `err_m` from the true one, uniform on the disc (the dice).
    fn scatter(&mut self, err_m: f32) -> Vec2 {
        let (a, k) = (self.roll() * std::f32::consts::TAU, self.roll().sqrt());
        Vec2::new(a.sin(), a.cos()) * err_m * k
    }

    /// What a man at `from` learns of a sniper's shot fired at `to` (design/percezione-informazione.md §5, P8): the
    /// direction, turned by up to `sniper_dir_err_deg` either way, and nothing of how far; the guess is set
    /// `sniper_quiet_m` along it (he is quiet beyond), off by as much. Not seen.
    fn bearing(&mut self, p: &crate::systems::ai::PerceptionCfg, from: Vec2, to: Vec2) -> Contact {
        let turn = (self.roll() * 2.0 - 1.0) * p.sniper_dir_err_deg.to_radians();
        let at = crate::systems::ai::bearing_point(from, to, turn, p.sniper_quiet_m);
        Contact { at, err_m: p.sniper_quiet_m, t: self.t, seen: false, why: Why::Bearing }
    }

    /// Band `b` learns of a foe: a contact seen engages it; a noise or a glimpse makes a band at ease suspicious (and
    /// moves a search). A retreating band does not turn back. What it learnt itself (not a shout, not an order) goes
    /// toward the board as a report, and a band at ease shouts it (design/percezione-informazione.md §6.2, P7).
    pub(crate) fn sense(&mut self, _ai: &AiCfg, b: usize, c: Contact) {
        let t = self.t;
        let band = &mut self.bands[b];
        if !matches!(c.why, Why::Shout | Why::Order) {
            self.learnt.push((b, c, band.state == BandState::Calm));
        }
        match (band.state, c.seen) {
            (BandState::Retreating, _) | (BandState::Engaged, false) => {}
            (state, true) => {
                if state != BandState::Engaged {
                    band.state = BandState::Engaged;
                    band.since = t;
                }
                band.seen_t = t;
                band.contact = Some(c);
            }
            (BandState::Calm | BandState::Suspicious | BandState::Searching, false) => {
                if band.state == BandState::Calm {
                    band.state = BandState::Suspicious;
                    band.rethink.iter_mut().for_each(|r| *r = 0.0);
                }
                band.since = t;
                band.contact = Some(c);
            }
        }
    }

    /// Where band `b` is heard from and hears: its leader, else its first living man.
    pub fn rep(&self, inf: &Infantry, b: usize) -> Option<Vec2> {
        let band = &self.bands[b];
        let q = inf.squads.get(band.squad)?;
        q.soldiers.get(band.leader).filter(|m| m.alive()).or_else(|| q.soldiers.iter().find(|m| m.alive())).map(|m| m.pos)
    }

    /// Band `b`'s radio man, alive: his index and where he is.
    fn radio_man(&self, inf: &Infantry, b: usize) -> Option<(usize, Vec2)> {
        let band = self.bands.get(b)?;
        let i = band.radio?;
        inf.squads.get(band.squad)?.soldiers.get(i).filter(|m| m.alive()).map(|m| (i, m.pos))
    }

    /// The band with a living radio man nearest `pos`, `b` apart.
    fn nearest_radio(&self, inf: &Infantry, b: usize, pos: Vec2) -> Option<usize> {
        (0..self.bands.len()).filter(|&o| o != b).filter_map(|o| self.radio_man(inf, o).map(|(_, p)| (o, p.distance(pos)))).min_by(|x, y| x.1.total_cmp(&y.1)).map(|x| x.0)
    }

    /// The reports a step on (design/percezione-informazione.md §6.2, P7): what the bands learnt is shouted to the bands
    /// within `hear_voice_m` (a band at ease, at its first contact) and goes on its way: by the band's radio, or by a
    /// runner to the nearest one; the runners run; a radio man speaks for `report_s` (not while pinned), then the board
    /// has it, off by the report's error. A dead radio man or runner loses it.
    fn reports_step(&mut self, r: &Rules, inf: &mut Infantry, dt: f32) {
        let p = &r.ai.perception;
        let t = self.t;
        for band in &mut self.bands {
            if band.post == Post::Camp && band.radio.is_none() {
                let men = inf.squads.get(band.squad).map_or(0, |q| q.soldiers.len());
                band.radio = Some(usize::from(men >= 2));
            }
            if band.state == BandState::Calm {
                band.sent = false;
            }
        }
        for (b, c, at_ease) in std::mem::take(&mut self.learnt) {
            if at_ease && let Some(me) = self.rep(inf, b) {
                // heard by the bands at ease within the voice's reach: the others know already
                for o in 0..self.bands.len() {
                    if o != b && self.bands[o].state == BandState::Calm && self.rep(inf, o).is_some_and(|q| q.distance(me) <= p.hear_voice_m) {
                        self.sense(r.ai, o, Contact { seen: false, why: Why::Shout, ..c });
                    }
                }
            }
            self.open_report(r, inf, b, c);
        }
        // the runners
        for b in 0..self.bands.len() {
            let Some(mut e) = self.bands[b].runner.clone() else { continue };
            let s = self.bands[b].squad;
            let Some(m) = inf.squads.get(s).and_then(|q| q.soldiers.get(e.man)).filter(|m| m.alive()) else {
                self.bands[b].runner = None;
                continue;
            };
            let (pos, pinned) = (m.pos, m.sup >= r.ai.sup.pinned);
            e.pinned_s = if pinned { e.pinned_s + dt } else { 0.0 };
            let to = if self.radio_man(inf, e.to).is_some() { Some(e.to) } else { self.nearest_radio(inf, b, pos) };
            let Some((to, (_, rp))) = to.and_then(|o| self.radio_man(inf, o).map(|x| (o, x))).filter(|_| e.pinned_s <= p.runner_pin_s) else {
                self.bands[b].runner = None;
                continue;
            };
            e.to = to;
            if pos.distance(rp) <= p.touch_m {
                self.reports.push(Report { band: to, from: b, contact: e.contact, due_t: t + p.report_s, via: Via::Runner, err_m: p.runner_err_m, hull: e.hull });
                let post = self.command.as_ref().and_then(|cm| cm.radio_post.and_then(|p| cm.places.get(p))).map(|p| p.at);
                self.intercept(r, rp, post, rp, "banda", "rapporto");
                self.bands[b].runner = None;
                continue;
            }
            // he runs on his turns to think (`think_one`), so many runners sent at once search their ways in turn (A7)
            inf.squads[s].soldiers[e.man].hold = false;
            self.bands[b].runner = Some(e);
        }
        // the radios
        let mut k = 0;
        while k < self.reports.len() {
            let rp = self.reports[k];
            let Some((i, _)) = self.radio_man(inf, rp.band) else {
                self.reports.remove(k);
                continue;
            };
            if inf.squads[self.bands[rp.band].squad].soldiers[i].sup >= r.ai.sup.pinned {
                self.reports[k].due_t += dt;
            }
            if t < self.reports[k].due_t {
                k += 1;
                continue;
            }
            self.reports.remove(k);
            let c = rp.contact;
            let at = c.at + self.scatter(rp.err_m);
            let c = Contact { at, err_m: c.err_m + rp.err_m, t, ..c };
            match self.board.iter_mut().find(|o| o.at.distance(c.at) <= o.err_m + c.err_m + r.ai.board_merge_m) {
                Some(o) => *o = c,
                None => self.board.push(c),
            }
            if rp.hull {
                match self.hull_board.iter_mut().find(|o| o.at.distance(c.at) <= o.err_m + c.err_m + r.ai.board_merge_m) {
                    Some(o) => *o = c,
                    None => self.hull_board.push(c),
                }
            }
        }
        self.board.retain(|c| t - c.t <= p.report_keep_s);
        self.hull_board.retain(|c| t - c.t <= p.report_keep_s);
    }

    /// A message goes over the Horde's radio between `tx` and `rx` (the second, when there is one), about the band at
    /// `about` (design/percezione-informazione.md §8.6, P11): if the tank, or a scout of ours, is within its reach of
    /// either end, a line goes to our radio, `what`, with the wind the band lies in from the tank (else from the scout),
    /// the band named `who`: «banda», or its group when the order is for a group (design/ia-generale.md §2.8);
    /// with the radio upgraded (`radio_level` above 0) the place too, a circle off by `intercept_err_m`. With the radio
    /// post destroyed nothing is heard.
    pub(crate) fn intercept(&mut self, r: &Rules, tx: Vec2, rx: Option<Vec2>, about: Vec2, who: &str, what: &str) {
        if self.command.as_ref().is_some_and(|c| c.cut) {
            return;
        }
        let k = &r.ai.command;
        let Some(&(ear, _)) = self.ears.iter().find(|(p, reach)| p.distance(tx) <= *reach || rx.is_some_and(|x| p.distance(x) <= *reach)) else { return };
        let wind = cmdr::wind(ear, about);
        if self.radio_level == 0 {
            self.say("Radio", &format!("Intercettato: {who} a {wind}, {what}"));
            return;
        }
        let at = about + self.scatter(k.intercept_err_m);
        let t = self.t;
        self.intercepts.push(Intercept { at, err_m: k.intercept_err_m, t });
        let m = ((ear.distance(at) / 5.0).round() * 5.0) as i32;
        self.say("Radio", &format!("Intercettato: {who} a {wind}, {m} m, {what}"));
    }

    /// Band `b` tells what it learnt, `c` (§6.2): the report it is sending, or its runner's, takes the news; else its
    /// radio man starts one; else, with three men or more and a radio somewhere, its last man (never the leader, nor a
    /// man of a trade that moves him, nor one in a building) runs with it, once an alarm.
    fn open_report(&mut self, r: &Rules, inf: &mut Infantry, b: usize, c: Contact) {
        let p = &r.ai.perception;
        if let Some(rp) = self.reports.iter_mut().find(|x| x.from == b) {
            rp.contact = c;
            rp.hull = self.bands[b].notice.iter().any(|n| n.target == TargetId::Tank && n.m >= 100.0 && n.at.distance(c.at) <= r.ai.board_merge_m);
            return;
        }
        // about the tank: the band's counter on it full where it saw it (the commander's rule 2, P10)
        let hull = self.bands[b].notice.iter().any(|n| n.target == TargetId::Tank && n.m >= 100.0 && n.at.distance(c.at) <= r.ai.board_merge_m);
        if let Some(e) = self.bands[b].runner.as_mut() {
            (e.contact, e.hull) = (c, hull);
            return;
        }
        if self.radio_man(inf, b).is_some() {
            self.reports.push(Report { band: b, from: b, contact: c, due_t: self.t + p.report_s, via: Via::Radio, err_m: p.report_err_m, hull });
            if let Some((_, me)) = self.radio_man(inf, b) {
                let post = self.command.as_ref().and_then(|cm| cm.radio_post.and_then(|p| cm.places.get(p))).map(|p| p.at);
                self.intercept(r, me, post, me, "banda", "rapporto");
            }
            return;
        }
        let band = &self.bands[b];
        let Some(q) = inf.squads.get(band.squad) else { return };
        if band.sent || q.soldiers.iter().filter(|m| m.alive()).count() < 3 {
            return;
        }
        let free = |i: usize, m: &crate::systems::infantry::Soldier| {
            m.alive() && i != band.leader && m.held.is_none() && m.to_bld.is_none() && !r.roles.get(m.role).is_some_and(|d| d.own_moves)
        };
        let Some(man) = (0..q.soldiers.len()).rev().find(|&i| free(i, &q.soldiers[i])) else { return };
        let Some(to) = self.nearest_radio(inf, b, q.soldiers[man].pos) else { return };
        let band = &mut self.bands[b];
        band.runner = Some(Errand { man, to, contact: c, pinned_s: 0.0, hull });
        band.sent = true;
    }

    /// The commander deploys (design/percezione-informazione.md §8.4, P10): the radio post on its place (unless one is
    /// given), each band its task by [`cmdr::deploy`], applied at once (the bands know their places before the stage
    /// begins); what calm sends them back to; the men it starts with.
    pub fn deploy_command(&mut self, r: &Rules, inf: &mut Infantry, mut cmd: Command) {
        let n = self.bands.len();
        cmd.tasks = vec![None; n];
        let views: Vec<BandView> = (0..n).map(|b| self.band_view(r, inf, b, &cmd)).collect();
        if cmd.radio_post.is_none() {
            cmd.radio_post = cmdr::radio_place(&cmd.places, cmd.start, cmd.exit);
        }
        let tasks = cmdr::deploy(&r.ai.command, cmd.level, &cmd.places, cmd.radio_post, &views);
        cmd.men0 = views.iter().map(|v| v.alive).sum();
        if cmd.think_t <= 0.0 {
            cmd.think_t = r.ai.command.think_s[cmdr::lv(cmd.level)];
        }
        for (b, task) in tasks.into_iter().enumerate() {
            if let Some(task) = task {
                self.apply_with(r, inf, b, task, &mut cmd);
            }
        }
        cmd.base = cmd.tasks.clone();
        self.command = Some(cmd);
    }

    /// Band `b` takes `task` now (an order arrived, or a test sets it): its post, its way, its anchor (§8.3).
    pub fn apply_task(&mut self, r: &Rules, inf: &mut Infantry, b: usize, task: cmdr::Task) {
        let Some(mut cmd) = self.command.take() else { return };
        self.apply_with(r, inf, b, task, &mut cmd);
        self.command = Some(cmd);
    }

    /// See [`Self::apply_task`], the commander apart. A place held is a fort's post on it (a camp's band on its own camp
    /// keeps its camp and its men's posts); an ambush, an ambush's; a patrol walks between its two places; a
    /// reinforcement, a hunt and a flank have no leash, and a hunt is the report's point, known as an order; a fall back
    /// is a retreat to its place, where the band regroups on a fort's post.
    fn apply_with(&mut self, r: &Rules, inf: &Infantry, b: usize, task: cmdr::Task, cmd: &mut Command) {
        use cmdr::Task as T;
        if b >= self.bands.len() {
            return;
        }
        if cmd.tasks.len() <= b {
            cmd.tasks.resize(b + 1, None);
        }
        cmd.tasks[b] = Some(task);
        let t = self.t;
        let k = &r.ai.command;
        let at = |p: usize| cmd.places.get(p).map(|x| x.at);
        let from = self.rep(inf, b);
        // its own post of rest by the place, clear of the other bands' (design/ia-generale.md §2.1)
        let rest = match task {
            T::Hold(p) | T::Guard(p) | T::Block(p) | T::Watch(p) | T::Reserve(p) | T::Reinforce(p) => at(p).map(|at| self.rest_post(r, inf, b, at)),
            // told back: on the side of the place away from the foe it knows of
            T::FallBack(p) => at(p).map(|at| self.rest_post_clear(r, inf, b, at, self.bands[b].contact.map(|c| (c.at, k.rally_clear_m)))),
            _ => None,
        };
        let band = &mut self.bands[b];
        band.ordered = true;
        band.task_t = t;
        if let T::Support(c) = task {
            // it stays where it is, on the task it had there: its mortar fires on the point for `support_s`
            band.support = Some((c, t + k.support_s));
            band.task = task.name();
            return;
        }
        band.support = None;
        band.target = None;
        band.wp = 0;
        band.task = task.name();
        let mut hunt = None;
        match task {
            T::Support(_) => {}
            T::Hold(p) | T::Guard(p) | T::Block(p) | T::Watch(p) | T::Reserve(p) => {
                let Some(at) = at(p) else { return };
                // a camp's band keeps its camp and its post there, the garrison on the ring and the others round it
                let own_camp = band.post == Post::Camp && band.wps.first().is_some_and(|w| w.distance(at) <= k.break_m * 2.0);
                if !own_camp {
                    (band.post, band.wps) = (Post::Fort, vec![rest.unwrap_or(at)]);
                }
            }
            T::Ambush(p) => {
                let Some(at) = at(p) else { return };
                (band.post, band.wps) = (Post::Ambush, vec![at]);
            }
            T::Patrol(a, c) => {
                let (Some(a), Some(c)) = (at(a), at(c)) else { return };
                (band.post, band.wps) = (Post::Patrol, vec![a, c]);
            }
            T::Reinforce(p) => {
                let Some(at) = at(p) else { return };
                (band.post, band.wps) = (Post::Free, vec![rest.unwrap_or(at)]);
            }
            T::Hunt(c) => {
                (band.post, band.wps) = (Post::Free, vec![c]);
                hunt = Some(c);
            }
            T::Flank(c, side) => {
                let way = (c - from.unwrap_or(c)).normalize_or(Vec2::Y);
                (band.post, band.wps) = (Post::Free, vec![c + Vec2::new(-way.y, way.x) * side * k.flank_m]);
            }
            T::FallBack(p) => {
                let Some(at) = at(p) else { return };
                // its own post by the place, as for a rest: the bands told back to one place do not stand in a heap
                let at = rest.unwrap_or(at);
                (band.post, band.wps, band.rally, band.rally_at) = (Post::Fort, vec![at], Some(at), Some(p));
                if band.state != BandState::Retreating {
                    (band.state, band.since, band.plan) = (BandState::Retreating, t, None);
                }
            }
        }
        if let Some(c) = hunt {
            self.sense(r.ai, b, Contact { at: c, err_m: k.hunt_err_m, t, seen: false, why: Why::Order });
        }
    }

    /// What is left of band `b`'s role (design/ia-generale.md §2.1): the role it was made with while one of its
    /// specialists lives; a band of riflemen after.
    pub fn band_role(&self, roles: &[crate::systems::infantry::RoleDef], inf: &Infantry, b: usize) -> BandRole {
        let Some(band) = self.bands.get(b) else { return BandRole::Rifles };
        let spec = band.role.specialists();
        let lives = inf.squads.get(band.squad).is_some_and(|q| q.soldiers.iter().any(|m| m.alive() && roles.get(m.role).is_some_and(|d| spec.contains(&d.id.as_str()))));
        if lives { band.role } else { BandRole::Rifles }
    }

    /// A post of rest for band `b` by `at` (§2.1): `at` itself, else the nearest point of the rings round it
    /// (`rest_gap_m` apart) a man can stand on, `rest_gap_m` or more from every other band's post of rest and off the
    /// place the Horde keeps off ([`Battle::keep_off`]). Never two bands on one spot.
    pub fn rest_post(&self, r: &Rules, inf: &Infantry, b: usize, at: Vec2) -> Vec2 {
        self.rest_post_clear(r, inf, b, at, None)
    }

    /// [`Battle::rest_post`], on a point farther than `avoid.1` metres from `avoid.0` (the foe a band falls back
    /// from, design/ia-generale.md §2.4); with no such point free, `at` itself.
    fn rest_post_clear(&self, r: &Rules, inf: &Infantry, b: usize, at: Vec2, avoid: Option<(Vec2, f32)>) -> Vec2 {
        let gap = r.ai.command.rest_gap_m;
        if gap <= 0.0 {
            return at;
        }
        let taken: Vec<Vec2> = self
            .bands
            .iter()
            .enumerate()
            .filter(|(o, band)| {
                *o != b
                    && (band.state == BandState::Retreating || matches!(band.post, Post::Fort | Post::Camp | Post::Ambush | Post::Free))
                    && inf.squads.get(band.squad).is_some_and(|q| q.soldiers.iter().any(|m| m.alive()))
            })
            // a band falling back will stand on its rally point
            .filter_map(|(_, band)| if band.state == BandState::Retreating { band.rally } else { band.wps.first().copied() })
            .collect();
        let nav = &inf.nav;
        let off = self.keep_off;
        let ok = |p: Vec2| taken.iter().all(|t| t.distance(p) >= gap) && avoid.is_none_or(|(f, d)| p.distance(f) > d) && off.is_none_or(|(f, d)| p.distance(f) >= d) && nav.cell_at(p).is_some_and(|c| nav.standable(c, r.pc));
        if ok(at) {
            return at;
        }
        (1..=3)
            .flat_map(|ring| (0..ring * 8).map(move |i| (ring, i)))
            .map(|(ring, i)| at + Vec2::from_angle(i as f32 * std::f32::consts::TAU / (ring * 8) as f32) * gap * ring as f32)
            .find(|p| ok(*p))
            .unwrap_or(at)
    }

    /// Whether band `b` may surrender at all (design/ia-generale.md §2.5): on a stage with a general, while nobody has
    /// shot at men with their hands up; never a wave of the clock, a band of a quality past `surrender_q_max`, nor
    /// one with a bomber or a dog.
    /// Band `b` comes in with a wave of the Horde's clock (design/ia-generale.md §2.6): marked a wave's (it never
    /// surrenders, §2.5), where it stands remembered as its way out, and with a commander on the stage it has its
    /// task from him at once ([`cmdr::wave_task`]; `hunt` is where its hunt would take it), under the cap and the
    /// assault's turn like the stage's bands; the calm brings it back in reserve ([`cmdr::wave_base`]). With no
    /// commander it keeps the way it was made with. Its men carry the hunters' mark from here on (§4.3), and the
    /// first wave of the stage is told of on the radio.
    pub fn wave_enters(&mut self, r: &Rules, inf: &mut Infantry, b: usize, hunt: Vec2) {
        if b >= self.bands.len() {
            return;
        }
        let entry = self.rep(inf, b);
        (self.bands[b].wave, self.bands[b].entry) = (true, entry);
        // the hunters' mark, on each man (§4.3): his for the stage, whatever becomes of his band
        if let Some(q) = inf.squads.get_mut(self.bands[b].squad) {
            q.soldiers.iter_mut().for_each(|m| m.hunter = true);
        }
        if !self.hunters_said {
            self.hunters_said = true;
            self.say("Radio", "Cacciatori dell'Orda: da loro non si ricava niente. Verso l'uscita.");
        }
        let inf = &*inf;
        let Some(mut cmd) = self.command.take() else { return };
        let n = self.bands.len();
        if cmd.tasks.len() < n {
            cmd.tasks.resize(n, None);
        }
        if cmd.base.len() < n {
            cmd.base.resize(n, None);
        }
        let views: Vec<cmdr::BandView> = (0..n).map(|k| self.band_view(r, inf, k, &cmd)).collect();
        let task = cmdr::wave_task(&r.ai.command, &cmd, &self.board, &self.hull_board, &views, b, hunt, self.t);
        self.apply_with(r, inf, b, task, &mut cmd);
        cmd.base[b] = Some(cmdr::wave_base(&cmd, views[b].at));
        match task {
            cmdr::Task::Hunt(at) => cmd.join(&r.ai.command, b, at, views[b].alive),
            cmdr::Task::Reinforce(p) => {
                if let Some(at) = cmd.places.get(p).map(|x| x.at) {
                    cmd.join(&r.ai.command, b, at, views[b].alive);
                }
            }
            _ => {}
        }
        self.command = Some(cmd);
    }

    /// Where band `b`, a wave's, leaves the map (design/ia-generale.md §2.5): the point it came in by; with one of
    /// ours (or the tank at `tank`) within `wave_exit_clear_m` of that way, the nearest edge whose way is free of
    /// them; with none free, the edge farthest from them.
    fn way_out(&self, r: &Rules, inf: &Infantry, tank: Option<Vec2>, b: usize) -> Vec2 {
        let side = inf.nav.n[0] as f32 * inf.nav.cell_m;
        let from = self.rep(inf, b).unwrap_or(Vec2::splat(side * 0.5));
        let clear = r.ai.command.wave_exit_clear_m;
        let ours: Vec<Vec2> = inf.squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| &q.soldiers).filter(|m| m.alive() && m.on_field()).map(|m| m.pos).chain(tank).collect();
        // one of ours on the way: ahead of the band and within `clear` of its line
        let barred = |to: Vec2| ours.iter().any(|o| (*o - from).dot(to - from) > 0.0 && seg_dist(from, to, *o) <= clear);
        if let Some(e) = self.bands[b].entry.filter(|e| !barred(*e)) {
            return e;
        }
        let edges = [Vec2::new(LEAVE_IN_M, from.y), Vec2::new(side - LEAVE_IN_M, from.y), Vec2::new(from.x, LEAVE_IN_M), Vec2::new(from.x, side - LEAVE_IN_M)];
        let far = |p: Vec2| ours.iter().map(|o| o.distance(p)).fold(f32::INFINITY, f32::min);
        let out = edges
            .iter()
            .copied()
            .filter(|e| !barred(*e))
            .min_by(|x, y| x.distance(from).total_cmp(&y.distance(from)))
            .or_else(|| edges.iter().copied().max_by(|x, y| far(*x).total_cmp(&far(*y))))
            .unwrap_or(from);
        // ground a man can stand on by that point of the edge
        crate::systems::mission::standable_near(&inf.nav, r.pc, out, LEAVE_SNAP_CELLS).unwrap_or(out)
    }

    /// A wave's band that leaves the map, a step on (§2.5); `true` while it does, and then it does nothing else. Its
    /// men walk to the point on the edge; one who is there, or who has not made it in `LEAVE_MAX_S`, is gone: no
    /// body, no kill, and he does not come back.
    fn leave_step(&mut self, r: &Rules, inf: &mut Infantry, b: usize) -> bool {
        let Some((out, since)) = self.bands[b].leaving else { return false };
        let late = self.t - since > LEAVE_MAX_S;
        let s = self.bands[b].squad;
        let Infantry { squads, nav, .. } = &mut *inf;
        let side = nav.n[0] as f32 * nav.cell_m;
        let Some(q) = squads.get_mut(s) else { return true };
        for m in q.soldiers.iter_mut().filter(|m| m.alive()) {
            // at the point, or at the map's edge anywhere
            let rim = m.pos.x.min(m.pos.y).min(side - m.pos.x).min(side - m.pos.y);
            if m.pos.distance(out) <= LEAVE_REACH_M || rim <= LEAVE_IN_M + LEAVE_REACH_M || late {
                (m.hp, m.dead_s, m.dest) = (0.0, f32::MAX, None);
                m.path.clear();
            } else if m.dest.is_none_or(|d| d.distance(out) > LEAVE_REACH_M) {
                m.go_to(nav, r.pc, out);
            }
        }
        true
    }

    /// The kills that count for a reward or a job (design/ia-generale.md §4.3): all of them but the men and the
    /// vehicles of the clock's waves, from whom nothing is had. A hunter who left the map is no kill at all.
    pub fn kills_counted(&self, inf: &Infantry) -> u32 {
        let hunters = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| &q.soldiers).filter(|m| m.hunter && !m.alive() && m.dead_s < f32::MAX).count() as u32;
        self.kills.saturating_sub(hunters + self.veh_free)
    }

    /// Whether the vehicle that rides with band `band` came in with a wave of the clock (§4.3).
    pub fn hunter_vehicle(&self, band: Option<usize>) -> bool {
        band.and_then(|k| self.bands.get(k)).is_some_and(|x| x.wave)
    }

    fn may_yield(&self, r: &Rules, inf: &Infantry, b: usize) -> bool {
        let band = &self.bands[b];
        let never = BandRole::Pack.specialists();
        self.command.is_some()
            && !self.no_quarter
            && !band.wave
            && band.quality <= r.ai.command.surrender_q_max
            && inf.squads.get(band.squad).is_some_and(|q| !q.soldiers.iter().any(|m| m.alive() && r.roles.get(m.role).is_some_and(|d| never.contains(&d.id.as_str()))))
    }

    /// The surrender of band `b`, a step on (design/ia-generale.md §2.5); `true` while it has surrendered, and then
    /// it does nothing else.
    ///
    /// It gives up when it must fall back and no structure of the Horde stands, or when it runs routed and one of
    /// ours stays within `surrender_near_m` of it for `surrender_near_s`. Its men stop, hands up; ours fire on them
    /// no more. One of our men or the tank within `surrender_take_m` for `surrender_take_s` takes it: the campaign
    /// pays ([`Battle::taken`]), the man who took it has the experience of as many kills, a prisoner tells of a
    /// place, and the men walk off the map. Left alone for `surrender_wait_s` with none of ours within
    /// `surrender_watch_m`, they run off it with nothing given. Shot at, no band surrenders again on this stage
    /// ([`Battle::no_quarter`]).
    fn yield_step(&mut self, r: &Rules, inf: &mut Infantry, tank: &Tank, tank_alive: bool, b: usize, dt: f32) -> bool {
        let k = &r.ai.command;
        let s = self.bands[b].squad;
        let Some(q) = inf.squads.get(s) else { return false };
        let men: Vec<usize> = (0..q.soldiers.len()).filter(|&i| q.soldiers[i].alive()).collect();
        if men.is_empty() {
            self.bands[b].yielded = None;
            return false;
        }
        let at: Vec<Vec2> = men.iter().map(|&i| q.soldiers[i].pos).collect();
        let middle = at.iter().sum::<Vec2>() / at.len() as f32;
        // our men on the field, each with his squad and place, and the tank
        let ours: Vec<(Vec2, Option<(usize, usize)>)> = inf
            .squads
            .iter()
            .enumerate()
            .filter(|(_, o)| o.side == Side::Player)
            .flat_map(|(os, o)| o.soldiers.iter().enumerate().filter(|(_, m)| m.on_field()).map(move |(oi, m)| (m.pos, Some((os, oi)))))
            .chain(tank_alive.then_some((tank.pos, None)))
            .collect();
        let by = |d: f32| ours.iter().filter(|o| at.iter().any(|p| p.distance(o.0) <= d)).min_by(|x, y| x.0.distance(middle).total_cmp(&y.0.distance(middle))).copied();
        let t = self.t;
        let Some(mut y) = self.bands[b].yielded else {
            let band = &self.bands[b];
            let reached = band.state == BandState::Retreating && band.routed && by(k.surrender_near_m).is_some();
            let reached_s = if reached { band.reached_s + dt } else { 0.0 };
            let no_structure = self.command.as_ref().is_some_and(|c| (0..c.places.len()).all(|p| !c.standing(p)));
            let gives_up = band.state == BandState::Retreating && (no_structure || reached_s >= k.surrender_near_s) && self.may_yield(r, inf, b);
            let band = &mut self.bands[b];
            band.reached_s = reached_s;
            if !gives_up {
                return false;
            }
            let hp = men.iter().map(|&i| inf.squads[s].soldiers[i].hp).sum();
            band.yielded = Some(Yielded { since: t, held_s: 0.0, leaving: None, hp });
            (band.routed, band.target, band.plan, band.task) = (false, None, None, "si arrende");
            band.parts.iter_mut().for_each(|p| *p = Part::Pin);
            for &i in &men {
                let m = &mut inf.squads[s].soldiers[i];
                (m.yielded, m.dest, m.crouch) = (true, None, false);
                m.path.clear();
            }
            // out of the commander's hands: no order stands for it, and it is of no group
            if let Some(c) = self.command.as_mut() {
                if let Some(task) = c.tasks.get_mut(b) {
                    *task = None;
                }
                c.leave(b);
            }
            self.say("Radio", "Si arrendono!");
            return true;
        };
        // shot at with their hands up: nobody surrenders again on this stage, and those who had run
        let hp: f32 = men.iter().map(|&i| inf.squads[s].soldiers[i].hp).sum();
        if hp < y.hp - 1e-3 && t - y.since > YIELD_GRACE_S {
            self.no_quarter = true;
            self.say("Radio", "Hanno sparato su chi si arrendeva: nessun predone si arrenderà più.");
            for o in 0..self.bands.len() {
                if self.bands[o].yielded.take().is_some() {
                    let band = &mut self.bands[o];
                    (band.state, band.since, band.routed, band.task) = (BandState::Retreating, t, true, "");
                    for m in inf.squads.get_mut(band.squad).into_iter().flat_map(|q| q.soldiers.iter_mut()) {
                        m.yielded = false;
                    }
                }
            }
            return false;
        }
        if y.leaving.is_some() {
            // off the map by its nearest edge; a man there, or one who has not made it in a long while, is gone
            let side = inf.nav.n[0] as f32 * inf.nav.cell_m;
            let d = [(middle.x, Vec2::new(LEAVE_IN_M, middle.y)), (side - middle.x, Vec2::new(side - LEAVE_IN_M, middle.y)), (middle.y, Vec2::new(middle.x, LEAVE_IN_M)), (side - middle.y, Vec2::new(middle.x, side - LEAVE_IN_M))];
            let out = d.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map_or(middle, |x| x.1);
            let late = t - y.since > LEAVE_MAX_S;
            let Infantry { squads, nav, .. } = &mut *inf;
            for &i in &men {
                let m = &mut squads[s].soldiers[i];
                if m.pos.distance(out) <= LEAVE_REACH_M || late {
                    // gone, and no body left behind: not a kill
                    (m.hp, m.dead_s, m.yielded, m.dest) = (0.0, f32::MAX, false, None);
                    m.path.clear();
                } else if m.dest.is_none_or(|d| d.distance(out) > 1.0) {
                    m.go_to(nav, r.pc, out);
                }
            }
            y.hp = men.iter().map(|&i| squads[s].soldiers[i].hp).sum();
            self.bands[b].yielded = Some(y);
            return true;
        }
        y.hp = hp;
        // one of ours by it: taken once he has stood there `surrender_take_s`
        let taker = by(k.surrender_take_m);
        y.held_s = if taker.is_some() { y.held_s + dt } else { 0.0 };
        if y.held_s >= k.surrender_take_s {
            let spec = self.bands[b].role.specialists();
            let specialists = men.iter().filter(|&&i| r.roles.get(inf.squads[s].soldiers[i].role).is_some_and(|d| spec.contains(&d.id.as_str()))).count();
            self.taken.push(Taken { men: men.len() as u32, specialists: specialists as u32 });
            // the experience of as many kills, to the man who took them (none when it was the tank)
            if let Some((_, Some(who))) = taker {
                for &i in &men {
                    self.xp.push(XpHit { by: who, foe_hp: inf.squads[s].soldiers[i].max_hp, kill: true });
                }
            }
            self.say("Radio", &format!("Presi in consegna: {} predoni. Lasciano la mappa.", men.len()));
            self.prisoner_tells();
            (y.leaving, y.since) = (Some(true), t);
        } else if t - y.since >= k.surrender_wait_s && by(k.surrender_watch_m).is_none() {
            // nobody came for them: they run, and give nothing
            (y.leaving, y.since) = (Some(false), t);
        }
        self.bands[b].yielded = Some(y);
        true
    }

    /// A prisoner tells of the first thing we may not know (§2.5): where the Horde's radio post is, then its
    /// structures standing, one a band taken. It is marked on the map as an intercept is.
    fn prisoner_tells(&mut self) {
        let Some(cmd) = self.command.as_ref() else { return };
        let radio = cmd.radio_post.filter(|&p| !cmd.cut && !self.told.contains(&p));
        let Some(p) = radio.or_else(|| (0..cmd.places.len()).find(|&p| cmd.standing(p) && !self.told.contains(&p))) else { return };
        let at = cmd.places[p].at;
        self.told.push(p);
        self.intercepts.push(Intercept { at, err_m: 0.0, t: self.t });
        self.say("Radio", if radio.is_some() { "Un prigioniero parla: il posto radio dell'Orda è segnato sulla mappa." } else { "Un prigioniero parla: una posizione dell'Orda è segnata sulla mappa." });
    }

    /// Where band `b` falls back (design/ia-generale.md §2.4): the Horde's nearest structure standing, first those
    /// with none of our men known within `rally_clear_m` ([`Command::rally_place`]), and the band's own post of rest
    /// by it; never a structure within `rally_clear_m` of the foe it runs from. `None` with no commander, with no
    /// structure left for it, and for a camp's own band while its camp stands (it falls back into its camp, as it
    /// always did).
    fn structure_rally(&self, r: &Rules, inf: &Infantry, b: usize) -> Option<(usize, Vec2)> {
        let cmd = self.command.as_ref()?;
        let band = self.bands.get(b)?;
        let k = &r.ai.command;
        let home = band.post == Post::Camp && band.wps.first().is_some_and(|w| (0..cmd.places.len()).any(|p| cmd.standing(p) && cmd.places[p].at.distance(*w) <= k.break_m * 2.0));
        if home {
            return None;
        }
        let from = self.rep(inf, b)?;
        // what the commander knows of, and what the band itself is running from
        let threats: Vec<Vec2> = self.board.iter().chain(&self.hull_board).filter(|c| self.t - c.t <= k.known_s).map(|c| c.at).collect();
        let foe = band.contact.map(|c| c.at);
        // the first structure with a post of rest for it clear of the foe it runs from
        cmd.rally_places(k, from, &threats, foe).into_iter().find_map(|p| {
            let at = self.rest_post_clear(r, inf, b, cmd.places[p].at, foe.map(|f| (f, k.rally_clear_m)));
            foe.is_none_or(|f| at.distance(f) > k.rally_clear_m).then_some((p, at))
        })
    }

    /// The depots and the radio post in the taking (design/ia-generale.md §4.1, Q15): one is ours once none of its
    /// defenders is left within `struct_guard_m` of it (a raider alive, in heart, who has not surrendered) and one of
    /// our men afoot has stood within `struct_take_m` of it for `struct_take_s`. A depot destroyed or taken already
    /// and the radio post once it is cut are out of it; the radio post on a camp fallen is not.
    fn structures_step(&mut self, r: &Rules, inf: &Infantry, dt: f32) {
        let k = &r.ai.command;
        let Some(cmd) = self.command.as_ref() else { return };
        if self.take_t.len() < cmd.places.len() {
            self.take_t.resize(cmd.places.len(), 0.0);
        }
        let mut won: Vec<usize> = Vec::new();
        for p in 0..cmd.places.len() {
            let open = if Some(p) == cmd.radio_post { !cmd.cut && !cmd.taken(p) } else { cmd.places[p].kind == cmdr::PlaceKind::Depot && !cmd.lost(p) };
            if !open {
                self.take_t[p] = 0.0;
                continue;
            }
            let at = cmd.places[p].at;
            let men = |side: Side| inf.squads.iter().filter(move |q| q.side == side && !q.ward).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive() && !m.yielded);
            let guards = men(Side::Raider).filter(|m| m.morale > 0.0 && m.pos.distance(at) <= k.struct_guard_m).count();
            let ours = men(Side::Player).filter(|m| m.afoot() && m.pos.distance(at) <= k.struct_take_m).count();
            self.take_t[p] = cmdr::take_step(k, self.take_t[p], ours, guards, dt);
            if self.take_t[p] >= k.struct_take_s {
                won.push(p);
            }
        }
        for p in won {
            self.structure_taken(p);
        }
    }

    /// The prisoners of squad `squad` are held in the Horde's cage at `at` (§4, step G5d): ours but not ours to
    /// command (a ward), unarmed and still where they stand, no target to anybody and seen by nobody.
    pub fn set_prison(&mut self, inf: &mut Infantry, at: Vec2, squad: usize, base: bool) {
        let Some(q) = inf.squads.get_mut(squad) else { return };
        (q.ward, q.num, q.posture) = (true, 0, Posture::Hold);
        for m in &mut q.soldiers {
            (m.yielded, m.hold, m.dest) = (true, true, None);
            m.path.clear();
        }
        self.prison = Some(Prison { at, squad, base, take_s: 0.0, alarm_s: 0.0, warned: false, end: None });
    }

    /// The cage is opened (§4): the prisoners are free men of ours, a squad to command. Once.
    pub fn prison_open(&mut self, inf: &mut Infantry) {
        let Some(pr) = self.prison.as_mut().filter(|p| p.end.is_none()) else { return };
        (pr.end, pr.take_s) = (Some(PrisonEnd::Freed), 0.0);
        if let Some(q) = inf.squads.get_mut(pr.squad) {
            (q.ward, q.posture) = (false, Posture::Free);
            for m in &mut q.soldiers {
                (m.yielded, m.hold) = (false, false);
            }
        }
        self.say("Radio", "Gabbia aperta: i prigionieri dell'Orda sono liberi.");
    }

    /// The Horde's prison, a step on (§4, step G5d). The cage opens as a depot is taken: no defender left within
    /// `struct_guard_m` of it and one of our men afoot within `struct_take_m` for `struct_take_s`. While the stage's
    /// alarm is on, the general in touch and a defender by the cage, the clock of their move runs
    /// ([`cmdr::prison_clock`]): at its half the radio warns, at `prison_move_s` the prisoners are taken away, gone
    /// from the map. All of them dead, the prison is over too.
    fn prison_step(&mut self, r: &Rules, inf: &mut Infantry, dt: f32) {
        let k = &r.ai.command;
        let Some(mut pr) = self.prison.clone().filter(|p| p.end.is_none()) else { return };
        if !inf.squads.get(pr.squad).is_some_and(|q| q.soldiers.iter().any(|m| m.alive())) {
            pr.end = Some(PrisonEnd::Dead);
            self.prison = Some(pr);
            self.say("Radio", "I prigionieri dell'Orda sono morti.");
            return;
        }
        let men = |side: Side| inf.squads.iter().filter(move |q| q.side == side && !q.ward).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive() && !m.yielded);
        let guards = men(Side::Raider).filter(|m| m.morale > 0.0 && m.pos.distance(pr.at) <= k.struct_guard_m).count();
        let ours = men(Side::Player).filter(|m| m.afoot() && m.pos.distance(pr.at) <= k.struct_take_m).count();
        pr.take_s = cmdr::take_step(k, pr.take_s, ours, guards, dt);
        if pr.take_s >= k.struct_take_s {
            self.prison = Some(pr);
            self.prison_open(inf);
            return;
        }
        let (alert, talks) = self.command.as_ref().map_or((cmdr::Alert::Quiet, false), |c| (c.picture.alert, !c.cut));
        pr.alarm_s = cmdr::prison_clock(k, pr.alarm_s, alert, talks, guards, dt);
        if pr.alarm_s <= 0.0 {
            pr.warned = false;
        }
        if !pr.warned && pr.alarm_s >= k.prison_move_s * 0.5 {
            pr.warned = true;
            self.say("Radio", &format!("L'Orda si prepara a portare via i prigionieri: restano {:.0} s.", (k.prison_move_s - pr.alarm_s).max(0.0)));
        }
        if pr.alarm_s >= k.prison_move_s {
            // taken away: gone, and no body left behind
            if let Some(q) = inf.squads.get_mut(pr.squad) {
                for m in q.soldiers.iter_mut().filter(|m| m.alive()) {
                    (m.hp, m.dead_s, m.yielded, m.dest) = (0.0, f32::MAX, false, None);
                }
            }
            pr.end = Some(PrisonEnd::Moved);
            self.say("Radio", "L'Orda ha portato via i prigionieri.");
        }
        self.prison = Some(pr);
    }

    /// The structure at place `p` is ours, taken whole (§4.1): nobody falls back on it, and the campaign is told. The
    /// radio post (Q15): every structure of the Horde still standing is marked on the map as an intercept is, and
    /// the general goes on talking.
    fn structure_taken(&mut self, p: usize) {
        let t = self.t;
        let Some(cmd) = self.command.as_mut() else { return };
        let Some(at) = cmd.places.get(p).map(|x| x.at) else { return };
        let radio = Some(p) == cmd.radio_post;
        cmd.take(p);
        let marks: Vec<(usize, Vec2)> = if radio { (0..cmd.places.len()).filter(|&q| cmd.standing(q)).map(|q| (q, cmd.places[q].at)).collect() } else { Vec::new() };
        if let Some(s) = self.take_t.get_mut(p) {
            *s = 0.0;
        }
        self.struct_events.push(StructEvent { place: p, at, radio, taken: true });
        for (q, at) in marks {
            if !self.told.contains(&q) {
                self.told.push(q);
            }
            self.intercepts.push(Intercept { at, err_m: 0.0, t });
        }
        if radio {
            self.say("Radio", "Posto radio dell'Orda preso intatto: le loro strutture sono segnate sulla mappa. Il loro generale trasmette ancora.");
        } else {
            self.say("Radio", "Il deposito dell'Orda è nostro.");
        }
    }

    /// The radio post's set is destroyed (§8.4, Q15): the general is cut off, with no order more and nothing more to
    /// intercept, said once; `true` when this is the cut. Not once the post is ours: the general has gone over to
    /// another set, and ours blown up changes nothing.
    pub fn radio_down(&mut self) -> bool {
        let Some(c) = self.command.as_mut() else { return false };
        let Some(p) = c.radio_post else { return false };
        if c.cut || c.taken(p) {
            return false;
        }
        c.cut = true;
        let at = c.places.get(p).map_or(Vec2::ZERO, |x| x.at);
        self.struct_events.push(StructEvent { place: p, at, radio: true, taken: false });
        self.say("Radio", "Il posto radio dell'Orda è distrutto: i predoni non ricevono più ordini.");
        true
    }

    /// The depot at place `p` is blown up (§4): nobody falls back on it, and every later wave of the stage has fewer
    /// vehicles (`depot_wave_veh`). Not one taken or down already: its stores were ours, or gone.
    pub fn depot_down(&mut self, p: usize) {
        let Some(c) = self.command.as_mut() else { return };
        let Some(at) = c.places.get(p).filter(|x| x.kind == cmdr::PlaceKind::Depot).map(|x| x.at) else { return };
        if c.lost(p) {
            return;
        }
        c.fall(p);
        self.fuel_lost += 1;
        self.struct_events.push(StructEvent { place: p, at, radio: false, taken: false });
        self.say("Radio", "Deposito dell'Orda distrutto: i loro cacciatori avranno meno mezzi.");
    }

    /// The Horde's structure at `at` is taken or destroyed (a camp fallen, design/ia-generale.md §4.1): nobody falls
    /// back on it any more, and who was on his way there takes the next one standing.
    pub fn structure_down(&mut self, at: Vec2, within_m: f32) {
        if let Some(cmd) = self.command.as_mut() {
            cmd.structure_down(at, within_m);
        }
    }

    /// What the commander knows of band `b` (§8.1): where it is, how many, whether it can beat a hull, whether it
    /// fights, falls back (or regrouped less than `rally_s` ago, §2.4), or waits for an order.
    pub fn band_view(&self, r: &Rules, inf: &Infantry, b: usize, cmd: &Command) -> BandView {
        let band = &self.bands[b];
        // the men of a band that has surrendered are no longer the general's
        let men: Vec<&crate::systems::infantry::Soldier> = inf.squads.get(band.squad).filter(|_| band.yielded.is_none()).map(|q| q.soldiers.iter().filter(|m| m.alive()).collect()).unwrap_or_default();
        let at = if men.is_empty() { band.wps.first().copied().unwrap_or_default() } else { men.iter().map(|m| m.pos).sum::<Vec2>() / men.len() as f32 };
        BandView {
            at,
            alive: men.len(),
            anti_tank: men.iter().any(|m| r.roles.get(m.role).is_some_and(|d| r.ai.command.tgt_hull_roles.iter().any(|h| *h == d.id))),
            engaged: (band.state == BandState::Engaged).then_some(band.since),
            broken: band.state == BandState::Retreating || band.routed || self.t - band.regroup_t < r.ai.command.rally_s,
            waiting: cmd.orders.iter().any(|o| o.band == b),
            role: self.band_role(r.roles, inf, b),
            bound: band.post == Post::Camp,
        }
    }

    /// The commander's order to band `b` sets off (§8.4): by its own radio in `order_s`; by voice in `order_s` when a
    /// band with a radio stands within `hear_voice_m` of it; else a runner of the band with a radio nearest walks it
    /// there (his last free man, never its leader nor its radio man). With none of them the band keeps its task.
    fn send(&mut self, r: &Rules, inf: &Infantry, cmd: &mut Command, b: usize, task: cmdr::Task) {
        let p = &r.ai.perception;
        let t = self.t;
        let Some(me) = self.rep(inf, b) else { return };
        let voice = (0..self.bands.len()).any(|o| o != b && self.radio_man(inf, o).is_some() && self.rep(inf, o).is_some_and(|q| q.distance(me) <= p.hear_voice_m));
        let via = if self.radio_man(inf, b).is_some() {
            Some((OrderVia::Radio, t + p.order_s))
        } else if voice {
            Some((OrderVia::Voice, t + p.order_s))
        } else {
            self.nearest_radio(inf, b, me).and_then(|rb| {
                let band = &self.bands[rb];
                let q = inf.squads.get(band.squad)?;
                let busy = couriers(Some(cmd), rb);
                let man = (0..q.soldiers.len()).rev().find(|&i| {
                    let m = &q.soldiers[i];
                    m.alive() && i != band.leader && Some(i) != band.radio && !busy.contains(&i) && band.runner.as_ref().is_none_or(|e| e.man != i) && m.held.is_none() && m.to_bld.is_none()
                })?;
                Some((OrderVia::Runner(rb, man), f32::INFINITY))
            })
        };
        if let Some((via, due_t)) = via {
            if via == OrderVia::Radio {
                let post = cmd.radio_post.and_then(|p| cmd.places.get(p)).map_or(me, |p| p.at);
                // the plan, by group (§2.8): «Gruppo Corvo a nord, ordine: dare la caccia»
                let who = cmd.group_of(b).map_or("banda".to_owned(), |g| format!("Gruppo {}", g.name));
                self.intercept(r, post, Some(me), me, &who, &format!("ordine: {}", task.verb()));
            }
            cmd.orders.push(Order { band: b, task, due_t, via });
        }
    }

    /// The commander a step on (§8.4, P10): the orders on their way arrive (a radio order is lost with its band's
    /// radio man, a runner's with the runner); at each `think_s` of its level it reads the board ([`cmdr::decide`]) and
    /// sends what it decides. With its radio post destroyed (`cut`) it decides nothing.
    fn command_step(&mut self, r: &Rules, inf: &mut Infantry, dt: f32) {
        let Some(mut cmd) = self.command.take() else { return };
        let n = self.bands.len();
        if cmd.tasks.len() < n {
            cmd.tasks.resize(n, None);
        }
        if cmd.base.len() < n {
            cmd.base.resize(n, None);
        }
        let t = self.t;
        let touch = r.ai.perception.touch_m;
        let mut arrived = Vec::new();
        let mut k = 0;
        while k < cmd.orders.len() {
            let o = cmd.orders[k];
            let keep = match o.via {
                OrderVia::Radio | OrderVia::Voice if t >= o.due_t => {
                    if o.via == OrderVia::Voice || self.radio_man(inf, o.band).is_some() {
                        arrived.push(o);
                    }
                    false
                }
                OrderVia::Radio | OrderVia::Voice => true,
                OrderVia::Runner(rb, m) => {
                    let runner = self.bands.get(rb).and_then(|band| inf.squads.get(band.squad)).and_then(|q| q.soldiers.get(m)).filter(|x| x.alive()).map(|x| x.pos);
                    match (runner, self.rep(inf, o.band)) {
                        (Some(pos), Some(to)) if pos.distance(to) <= touch => {
                            arrived.push(o);
                            false
                        }
                        (Some(_), Some(_)) => true,
                        _ => false,
                    }
                }
            };
            if keep {
                k += 1;
            } else {
                cmd.orders.remove(k);
            }
        }
        for o in arrived {
            self.apply_with(r, inf, o.band, o.task, &mut cmd);
        }
        cmd.think_t -= dt;
        if cmd.think_t <= 0.0 {
            cmd.think_t = r.ai.command.think_s[cmdr::lv(cmd.level)];
            let views: Vec<BandView> = (0..n).map(|b| self.band_view(r, inf, b, &cmd)).collect();
            let men = views.iter().map(|v| v.alive).sum();
            let board = std::mem::take(&mut self.board);
            let hulls = std::mem::take(&mut self.hull_board);
            let orders = cmdr::decide(&r.ai.command, &mut cmd, &board, &hulls, &views, men, t);
            (self.board, self.hull_board) = (board, hulls);
            let own = std::mem::take(&mut cmd.own);
            for (b, task) in orders {
                if own.contains(&b) {
                    // its task done, it goes back on its own: no order to wait for (§2.4)
                    self.apply_with(r, inf, b, task, &mut cmd);
                } else {
                    self.send(r, inf, &mut cmd, b, task);
                }
            }
        }
        self.command = Some(cmd);
    }

    /// What a round, a shell or a fire adds to the meters of `side`'s men within `r_m` of `at`: `base`, times how near
    /// if `falloff`, less behind cover (§7.1). The bands it falls on note the time.
    #[allow(clippy::too_many_arguments)]
    fn suppress(&mut self, ai: &AiCfg, inf: &mut Infantry, side: Side, at: Vec2, base: f32, r_m: f32, falloff: bool) {
        // the Rats' pulse shield: what goes off outside its dome frightens no one under it (by the ground's plan: the
        // source as high as the dome's middle)
        let dome: Vec<_> = self.all_domes().filter(|d| !d.inside(Vec3::new(at.x, d.at.y, at.y))).collect();
        for s in 0..inf.squads.len() {
            if inf.squads[s].side != side {
                continue;
            }
            let mut any = false;
            // (a man on the medic's Stimolanti takes none: design/soldati.md §5)
            for m in inf.squads[s].soldiers.iter_mut().filter(|m| m.alive() && m.stims <= 0.0) {
                let d = m.pos.distance(at);
                if d > r_m || dome.iter().any(|x| x.inside(Vec3::new(m.pos.x, m.y + 0.9, m.pos.y))) {
                    continue;
                }
                let k = if falloff { 1.0 - d / r_m.max(1e-3) } else { 1.0 };
                m.sup = (m.sup + ai.sup.gain(base * k, m.cover)).min(100.0);
                m.sup_quiet = 0.0;
                any = true;
            }
            if any && let Some(b) = self.band_of(s) {
                self.bands[b].hit_t = self.t;
            }
        }
    }

    /// Man `i` of squad `s` fell: his comrades near lose heart, the foes near take it; his band's men lose more if he
    /// led it (§8, config.js `mor_death`, `mor_kill`, `lead_mor`).
    pub(crate) fn fallen(&mut self, ai: &AiCfg, inf: &mut Infantry, s: usize, i: usize) {
        let mc = &ai.morale;
        let (at, side) = (inf.squads[s].soldiers[i].pos, inf.squads[s].side);
        let lead = self.band_of(s).filter(|&b| self.bands[b].leader == i).map(|b| mc.lead * mc.lead_k[usize::from(self.bands[b].quality.clamp(1, 5)) - 1]);
        let steady: Vec<f32> = (0..inf.squads.len()).map(|qs| self.band_of(qs).map_or(1.0, |b| self.bands[b].steady)).collect();
        for (qs, q) in inf.squads.iter_mut().enumerate() {
            for m in q.soldiers.iter_mut().filter(|m| m.alive() && m.morale_max > 0.0) {
                if q.side == side {
                    if m.pos.distance(at) <= mc.near_r_m {
                        m.morale -= mc.death * steady[qs];
                        m.calm = 0.0;
                    }
                    if qs == s && let Some(l) = lead {
                        m.morale -= l * steady[qs];
                        m.calm = 0.0;
                    }
                } else if m.pos.distance(at) <= mc.near_r_m {
                    m.morale = (m.morale + mc.kill).min(m.morale_max);
                }
            }
        }
    }

    /// Each step, every living man's nerves (§7-§8): his meter recovers after a pause, his pace follows it; pinned he
    /// is down and loses heart; calm he regains it, faster in cover. A man's morale starts at his side's or his band's.
    /// The medic's powers (design/soldati.md §5): on his Stimolanti the men have no meter, and lose `stims_after` when
    /// they wear off; with his Sangue freddo his squad regains morale `cold_regen_k` as fast and keeps `1 - cold_loss_k`
    /// of whatever it lost since the last step.
    fn nerves(&mut self, ai: &AiCfg, inf: &mut Infantry, dt: f32) {
        // Our squads: "pinned" on the radio once, when a squad's mean crosses the mark (§9, bandai.js supSquads).
        self.pinned_said.resize(inf.squads.len(), false);
        for s in 0..inf.squads.len() {
            let q = &inf.squads[s];
            let alive: Vec<_> = q.soldiers.iter().filter(|m| m.alive()).collect();
            // (a ward, the refugees or a settlement's men, is not on our radio: design/fazioni.md 4.4)
            if q.side != Side::Player || q.ward || alive.is_empty() {
                continue;
            }
            let mean = alive.iter().map(|m| m.sup).sum::<f32>() / alive.len() as f32;
            if mean >= ai.sup.pinned && !self.pinned_said[s] {
                self.pinned_said[s] = true;
                // By its name: with the raiders' bands in the list its place is not its number.
                let who = q.name.clone();
                self.say(&who, "Siamo inchiodati!");
            } else if mean < ai.sup.suppressed {
                self.pinned_said[s] = false;
            }
        }
        let (sc, mc) = (&ai.sup, &ai.morale);
        for s in 0..inf.squads.len() {
            let start = match self.band_of(s) {
                Some(b) => mc.start[usize::from(self.bands[b].quality.clamp(1, 5)) - 1],
                None => mc.ours,
            };
            let cold = inf.squads[s].soldiers.iter().any(|m| m.alive() && m.job.holds(crate::systems::jobs::Power::ColdBlood));
            for m in inf.squads[s].soldiers.iter_mut().filter(|m| m.alive()) {
                if m.morale_max <= 0.0 {
                    (m.morale, m.morale_max, m.morale_was) = (start, start, start);
                }
                m.stims_cd = (m.stims_cd - dt).max(0.0);
                if m.stims > 0.0 {
                    m.sup = 0.0;
                    m.stims -= dt;
                    if m.stims <= 0.0 {
                        m.stims = 0.0;
                        m.morale -= mc.stims_after;
                        m.calm = 0.0;
                    }
                }
                m.sup_quiet += dt;
                m.sup = sc.recover(m.sup, m.sup_quiet, dt);
                let lvl = sc.level(m.sup);
                m.pace = match lvl {
                    SupLevel::Normal => 1.0,
                    SupLevel::Suppressed => sc.pace_k,
                    SupLevel::Pinned if m.cover == 0 => sc.crawl_k,
                    SupLevel::Pinned => 0.0,
                };
                m.calm += dt;
                if lvl == SupLevel::Pinned {
                    m.crouch = true;
                    m.morale -= sc.pin_morale * dt;
                    m.calm = 0.0;
                } else if m.calm > mc.calm_s && lvl == SupLevel::Normal {
                    let k = if m.cover > 0 { mc.cover_k } else { 1.0 } * if cold { mc.cold_regen_k } else { 1.0 };
                    m.morale = (m.morale + mc.regen * k * dt).min(m.morale_max);
                }
                if cold && m.morale < m.morale_was {
                    m.morale = m.morale_was - (m.morale_was - m.morale) * mc.cold_loss_k;
                }
                m.morale = m.morale.max(0.0);
                m.morale_was = m.morale;
            }
        }
        // A band in rout takes heart from the bands near it, at most every `chain_cd_s` a band.
        let routs: Vec<Vec2> = self
            .bands
            .iter()
            .filter(|b| b.routed)
            .filter_map(|b| inf.squads.get(b.squad).and_then(|q| q.soldiers.iter().find(|m| m.alive())).map(|m| m.pos))
            .collect();
        let t = self.t;
        for b in 0..self.bands.len() {
            let band = &mut self.bands[b];
            if band.routed || t - band.chain_t < mc.chain_cd_s {
                continue;
            }
            let Some(q) = inf.squads.get_mut(band.squad) else { continue };
            let near = q.soldiers.iter().filter(|m| m.alive()).any(|m| routs.iter().any(|p| p.distance(m.pos) <= mc.chain_r_m));
            if near {
                band.chain_t = t;
                for m in q.soldiers.iter_mut().filter(|m| m.alive()) {
                    m.morale -= mc.chain;
                    m.calm = 0.0;
                }
            }
        }
    }

    /// The band of raider squad `s`, if it has one.
    fn band_of(&self, s: usize) -> Option<usize> {
        self.bands.iter().position(|b| b.squad == s)
    }

    /// The spots band `b`'s living men other than `except` hold.
    fn taken(&self, inf: &Infantry, b: usize, except: usize) -> Vec<Vec2> {
        let band = &self.bands[b];
        let men = &inf.squads[band.squad].soldiers;
        band.spots.iter().enumerate().filter(|&(i, p)| i != except && p.is_some() && men.get(i).is_some_and(|m| m.alive())).filter_map(|(_, p)| *p).collect()
    }

    /// Band `b` sent as a whole to `target` (§5.2): each core's head searches a way to his spot (the manoeuvre's
    /// beside the fire base's), and his men follow that way to their slots of his wedge. One search per core; no two
    /// spots the same.
    fn move_band(&mut self, r: &Rules, inf: &mut Infantry, b: usize, target: Vec2) {
        let s = self.bands[b].squad;
        let leader = self.bands[b].leader;
        let runner = self.bands[b].runner.as_ref().map(|e| e.man);
        let away = couriers(self.command.as_ref(), b);
        let alive = |inf: &Infantry, i: usize| Some(i) != runner && !away.contains(&i) && inf.squads[s].soldiers.get(i).is_some_and(|m| m.alive());
        let Some(first) = (0..inf.squads[s].soldiers.len()).find(|&i| alive(inf, i)) else { return };
        let from = inf.squads[s].soldiers[if alive(inf, leader) { leader } else { first }].pos;
        let dir = (target - from).normalize_or(Vec2::Y);
        self.bands[b].spots.iter_mut().for_each(|p| *p = None);
        let cores = self.bands[b].cores.clone();
        for (ci, core) in cores.iter().enumerate() {
            let mut men: Vec<usize> = core.iter().copied().filter(|&i| alive(inf, i)).collect();
            if men.is_empty() {
                continue;
            }
            if let Some(k) = men.iter().position(|&i| i == leader) {
                men.swap(0, k);
            }
            let head = men[0];
            // The manoeuvre walks beside the fire base, to its right.
            let off = if ci == 0 { Vec2::ZERO } else { to_world(Vec2::new(r.ai.slot_m * 3.0, 0.0), dir) };
            let taken = self.taken(inf, b, usize::MAX);
            let Some(spot) = claim_spot(&inf.nav, r.pc, target + off, &taken, r.inf) else { continue };
            self.bands[b].spots[head] = Some(spot);
            let Infantry { squads, nav, .. } = &mut *inf;
            squads[s].soldiers[head].go_to(nav, r.pc, spot);
            let way = squads[s].soldiers[head].path.clone();
            for (k, &f) in men.iter().enumerate().skip(1) {
                let taken = self.taken(inf, b, usize::MAX);
                let want = spot + to_world(wedge_slot(k, r.ai.slot_m), dir);
                // His slot must be walkable straight from the head's spot (not a roof beside it); else the nearest spot
                // that is, else a way of his own.
                let nav = &inf.nav;
                let straight = |p: &Vec2| nav.cell_at(spot).zip(nav.cell_at(*p)).is_some_and(|(a, c)| nav.line_ok(a, c, r.pc));
                let p = claim_spot(nav, r.pc, want, &taken, r.inf).filter(straight).or_else(|| claim_spot(nav, r.pc, spot, &taken, r.inf).filter(straight));
                match p {
                    Some(p) => {
                        self.bands[b].spots[f] = Some(p);
                        inf.squads[s].soldiers[f].follow(&way, p);
                    }
                    None => {
                        let Some(p) = claim_spot(nav, r.pc, want, &taken, r.inf) else { continue };
                        self.bands[b].spots[f] = Some(p);
                        let Infantry { squads, nav, .. } = &mut *inf;
                        squads[s].soldiers[f].go_to(nav, r.pc, p);
                    }
                }
            }
        }
        self.bands[b].target = Some(target);
    }

    /// While band `b` travels, each core's head waits for a man more than `compact_m` behind his slot.
    fn keep_compact(&mut self, r: &Rules, inf: &mut Infantry, b: usize) {
        let away = couriers(self.command.as_ref(), b);
        let band = &self.bands[b];
        let s = band.squad;
        let travel = matches!(band.state, BandState::Calm | BandState::Searching) && band.leaderless.is_none();
        for core in &band.cores {
            let runner = band.runner.as_ref().map(|e| e.man);
            let men: Vec<usize> = core.iter().copied().filter(|&i| Some(i) != runner && !away.contains(&i) && inf.squads[s].soldiers[i].alive()).collect();
            let Some(&head) = men.iter().find(|&&i| i == band.leader).or(men.first()) else { continue };
            let hp = inf.squads[s].soldiers[head].pos;
            let behind = men.iter().filter(|&&i| i != head).map(|&i| {
                let m = &inf.squads[s].soldiers[i];
                let slot = m.dest.zip(band.spots[head]).map_or(0.0, |(d, h)| d.distance(h));
                if m.moving() { m.pos.distance(hp) - slot } else { 0.0 }
            });
            let wait = travel && inf.squads[s].soldiers[head].moving() && behind.fold(0.0f32, f32::max) > r.ai.compact_m;
            inf.squads[s].soldiers[head].hold = wait;
            for &i in men.iter().filter(|&&i| i != head) {
                inf.squads[s].soldiers[i].hold = false;
            }
        }
    }

    /// One fixed step: the raiders think, everyone fires, the coax fires at `coax_at` (the mouse, while the right
    /// button is held), the tank runs over who is under it.
    pub fn step(&mut self, r: &Rules, inf: &mut Infantry, tank: &Tank, coax_at: Option<Vec3>, dt: f32) {
        self.t += dt;
        self.tracers.retain_mut(|t| {
            t.age += dt;
            t.age < r.combat.tracer_s
        });
        let tank_alive = self.tank_hp > 0.0;
        if tank_alive && tank.speed.abs() > r.tank.march_m_s {
            self.hear(NoiseKind::Engine, tank.pos);
        }
        self.nerves(r.ai, inf, dt);
        self.cloak_step(r, inf, tank, tank_alive);
        if !self.raiders_still {
            self.think(r, inf, tank, tank_alive, dt);
        }
        self.structures_step(r, inf, dt);
        self.prison_step(r, inf, dt);
        self.ears.clear();
        if tank_alive {
            self.ears.push((tank.pos, r.ai.command.intercept_m));
        }
        for q in inf.squads.iter().filter(|q| q.side == Side::Player) {
            for m in q.soldiers.iter().filter(|m| m.afoot() && r.roles.get(m.role).is_some_and(|d| d.is("scout"))) {
                self.ears.push((m.pos, r.ai.command.intercept_scout_m));
            }
        }
        self.intercepts.retain(|i| self.t - i.t <= r.ai.perception.report_keep_s);
        self.reports_step(r, inf, dt);
        self.command_step(r, inf, dt);
        let mut rounds = self.aim(r, inf, tank, tank_alive, dt);
        if tank_alive {
            self.coax(r, inf, tank, coax_at, dt, &mut rounds);
        }
        self.take_foreign(&mut rounds);
        for round in rounds {
            self.land(r, inf, tank, round);
        }
        if tank_alive {
            self.crush(r, inf, tank);
        }
    }

    /// A round that struck man `i` of squad `s` square (production/piano-correzioni-collaudo.md B1): `damage` on him,
    /// whatever his side; a raider's band hears the gun as from a blast.
    pub fn strike_man(&mut self, ai: &AiCfg, inf: &mut Infantry, s: usize, i: usize, damage: f32, tank_pos: Vec2) {
        let Some(m) = inf.squads.get_mut(s).and_then(|q| q.soldiers.get_mut(i)) else { return };
        if !m.alive() {
            return;
        }
        m.hp -= damage;
        m.morale -= ai.morale.hit * (damage / m.max_hp.max(1.0));
        m.calm = 0.0;
        let ours = inf.squads[s].side == Side::Player;
        if ours {
            self.attacked.insert(s, self.t);
        }
        if !inf.squads[s].soldiers[i].alive() {
            inf.squads[s].soldiers[i].path.clear();
            if ours {
                self.losses += 1;
            } else {
                self.kills += 1;
            }
            self.fallen(ai, inf, s, i);
        }
        if inf.squads[s].side == Side::Raider
            && let Some(b) = self.band_of(s)
        {
            let at = tank_pos + self.scatter(ai.hear_gun_err_m);
            let t = self.t;
            self.sense(ai, b, Contact { at, err_m: ai.hear_gun_err_m, t, seen: true, why: Why::Heard });
        }
    }

    /// A shell's blast at `at` (metres) of radius `radius_m`, `damage` at its middle: the raiders within it are hurt,
    /// and their band engaged — toward where it heard the gun, `tank_pos` give or take `hear_gun_err_m`, not the
    /// tank's own spot (design/enemy-ai.md §1.2).
    pub fn blast(&mut self, ai: &AiCfg, inf: &mut Infantry, at: Vec3, radius_m: f32, damage: f32, tank_pos: Vec2) {
        self.suppress(ai, inf, Side::Raider, at.xz(), ai.sup.cannon, radius_m * ai.sup.cannon_r_k, true);
        let dome: Vec<_> = self.all_domes().collect();
        for s in 0..inf.squads.len() {
            if inf.squads[s].side != Side::Raider {
                continue;
            }
            let mut hurt = false;
            for i in 0..inf.squads[s].soldiers.len() {
                let m = &mut inf.squads[s].soldiers[i];
                if !m.alive() {
                    continue;
                }
                let chest = Vec3::new(m.pos.x, m.y + 0.9, m.pos.y);
                let d = chest.distance(at);
                // under the pulse shield a burst outside it hurts nobody
                if d < radius_m && !dome.iter().any(|x| x.inside(chest) && !x.inside(at)) {
                    let lost = damage * (1.0 - d / radius_m);
                    m.hp -= lost;
                    m.morale -= ai.morale.hit * (lost / m.max_hp.max(1.0));
                    m.calm = 0.0;
                    hurt = true;
                    if !m.alive() {
                        m.fell = Fell::Blast(lost / m.max_hp.max(1.0));
                        m.path.clear();
                        self.kills += 1;
                        self.fallen(ai, inf, s, i);
                    }
                }
            }
            if hurt && let Some(b) = self.band_of(s) {
                let at = tank_pos + self.scatter(ai.hear_gun_err_m);
                let t = self.t;
                self.sense(ai, b, Contact { at, err_m: ai.hear_gun_err_m, t, seen: true, why: Why::Heard });
            }
        }
    }

    /// The raiders in the gas cannon's cloud at `at`, `r_m` wide, this step (production/piano-armi.md H): `sup` of
    /// suppression and `damage` hit points each, whatever their cover.
    pub fn gassed(&mut self, ai: &AiCfg, inf: &mut Infantry, at: Vec2, r_m: f32, sup: f32, damage: f32) {
        for s in 0..inf.squads.len() {
            if inf.squads[s].side != Side::Raider {
                continue;
            }
            let mut any = false;
            for i in 0..inf.squads[s].soldiers.len() {
                let m = &mut inf.squads[s].soldiers[i];
                if !m.alive() || m.pos.distance(at) > r_m {
                    continue;
                }
                m.sup = (m.sup + sup).min(100.0);
                m.sup_quiet = 0.0;
                m.hp -= damage;
                any = true;
                if !m.alive() {
                    m.path.clear();
                    self.kills += 1;
                    self.fallen(ai, inf, s, i);
                }
            }
            if any && let Some(b) = self.band_of(s) {
                self.bands[b].hit_t = self.t;
            }
        }
    }

    /// The raiders' minds, each man every `think_s`.
    fn think(&mut self, r: &Rules, inf: &mut Infantry, tank: &Tank, tank_alive: bool, dt: f32) {
        let e = r.enemy;
        // The counters a step on (design/percezione-informazione.md §3.1).
        self.notice_tick(r.ai, dt);
        // The foes they can look for (§3.2): our men afoot, each with his squad's pace (a squad on recon at the slow
        // advance at the most), his role, whether he is inside a bush and whether he fired within `fired_seen_s`; a
        // squad in ambush set and not sprung only within ambush_reveal (js bandai.js lurking). The men aboard the tank
        // or a transport have no counter of their own: the hull counts (§10). The tank at its pace: beyond the
        // infantry's the run, else the walk, seen at once when its gun or coax spoke within `fired_seen_s`.
        let mut foes: Vec<Foe> = Vec::new();
        for (si, s) in inf.squads.iter().enumerate().filter(|(_, s)| s.side == Side::Player) {
            let recon = self.quiet_squads.get(si).copied().unwrap_or(false);
            // the scout's Ricognizione (design/soldati.md §5): at a run, yet seen as the slow advance (§3.2, §15) and
            // half as easy to notice
            let hush = self.fx.map_or(1.0, |f| f.recon_seen);
            let reach = if orders::lurking(s) { r.inf.ambush_reveal_m } else { f32::INFINITY };
            for (mi, m) in s.soldiers.iter().enumerate().filter(|(_, m)| m.afoot()) {
                let fired = self.fired.get(&(si, mi)).is_some_and(|&ft| self.t - ft < r.combat.fired_seen_s);
                let kind = match r.roles.get(m.role).map(|d| d.id.as_str()) {
                    Some("scout") => TargetKind::Scout,
                    Some("sniper") => TargetKind::Sniper,
                    _ => TargetKind::Man,
                };
                let veiled = inf.nav.cell_at(m.pos).is_some_and(|c| inf.nav.veil_at(c) > 0.0);
                let at = Vec3::new(m.pos.x, m.y + r.combat.eye_m, m.pos.y);
                let on_recon = recon || matches!(m.solo, Some(orders::Solo::Recon { .. }));
                let (pace, seen_k) = if on_recon { (Pace::Slow, hush) } else { (s.pace, 1.0) };
                // in his optical camouflage, noticed only within its reach (design/ratti-nuove-unita.md §2)
                let reach = self.cloaked.get(&(si, mi)).map_or(reach, |&m| reach.min(m));
                foes.push(Foe { at, target: TargetId::Squad(si), kind, pace, moving: m.moving(), veiled, fired, reach, seen_k });
            }
        }
        if tank_alive {
            let speed = tank.speed.abs();
            let pace = if speed > r.tank.march_m_s { Pace::Run } else { Pace::Walk };
            let fired = self.gun_t.is_some_and(|(at, t)| self.t - t < r.combat.fired_seen_s && at.distance(tank.pos) < r.tank.half_length_m.max(1.0) * 2.0);
            let at = Vec3::new(tank.pos.x, tank.y + r.combat.tank_mid_m, tank.pos.y);
            foes.push(Foe { at, target: TargetId::Tank, kind: TargetKind::Tank, pace, moving: speed > 0.5, veiled: false, fired, reach: f32::INFINITY, seen_k: 1.0 });
        }
        // What was heard since the last step: a point off by the noise's error, for each band whose representative (its
        // leader, else its first living man) is in earshot, each kind at most every half second (js bandai.js
        // `bandNoise`, `bandRep`).
        // Our squads on the move are heard by pace, four times a second, each man where he is (design/percezione-
        // informazione.md §2.4, §4.1).
        if (self.t / STEP_NOISE_S).floor() != ((self.t - dt) / STEP_NOISE_S).floor() {
            for q in inf.squads.iter().filter(|q| q.side == Side::Player) {
                for m in q.soldiers.iter().filter(|m| m.afoot() && m.moving()) {
                    // on the scout's Ricognizione he runs, yet is heard as the slow advance (design/soldati.md §5)
                    let recon = matches!(q.task, Task::Recon { .. }) || matches!(m.solo, Some(orders::Solo::Recon { .. }));
                    self.noises.push(Noise { at: m.pos, kind: NoiseKind::Steps(if recon { Pace::Slow } else { q.pace }) });
                }
            }
        }
        let now_t = self.t;
        self.heard.retain(|h| now_t - h.1 < 2.0);
        for noise in std::mem::take(&mut self.noises) {
            self.heard.push((noise, now_t));
            let (reach, err) = r.ai.hearing(noise.kind);
            let k = noise.kind.slot();
            for b in 0..self.bands.len() {
                let band = &self.bands[b];
                let rep = inf.squads.get(band.squad).and_then(|q| q.soldiers.get(band.leader).filter(|m| m.alive()).or_else(|| q.soldiers.iter().find(|m| m.alive())));
                let near = rep.is_some_and(|m| m.pos.distance(noise.at) <= reach) && self.t - band.heard_t[k] >= HEAR_EVERY_S;
                if near {
                    self.bands[b].heard_t[k] = self.t;
                    let c = if noise.kind == NoiseKind::Sniper {
                        // a sniper's shot: its direction only (§5, P8)
                        let from = rep.map_or(noise.at, |m| m.pos);
                        self.bearing(&r.ai.perception, from, noise.at)
                    } else {
                        Contact { at: noise.at + self.scatter(err), err_m: err, t: self.t, seen: false, why: Why::Heard }
                    };
                    self.sense(r.ai, b, c);
                }
            }
        }
        // A7 (§10): at most `thinks` men think in one step; one whose turn came waits for the next (the men of every
        // band would otherwise think in the same steps, their first turns being 0.1 s apart within each band).
        // A7 (§10): `thinks` raiders think in a step, the ones longest overdue whichever their band, so the bands set
        // down last (an ambush, a wave) wait their turn and are not starved by the first ones on a crowded map
        let mut due: Vec<(f32, usize, usize)> = Vec::new();
        for (b, band) in self.bands.iter().enumerate() {
            let Some(q) = inf.squads.get(band.squad) else { continue };
            for (i, m) in q.soldiers.iter().enumerate() {
                if let Some(&t) = band.think.get(i)
                    && m.alive()
                    && t - dt <= 0.0
                {
                    due.push((t - dt, b, i));
                }
            }
        }
        due.sort_by(|a, c| a.0.total_cmp(&c.0).then(a.1.cmp(&c.1)).then(a.2.cmp(&c.2)));
        due.truncate(r.ai.thinks);
        for b in 0..self.bands.len() {
            // a band that has surrendered does nothing else (design/ia-generale.md §2.5)
            if self.yield_step(r, inf, tank, tank_alive, b, dt) || self.leave_step(r, inf, b) {
                continue;
            }
            let s = self.bands[b].squad;
            let Some(squad) = inf.squads.get(s) else { continue };
            let n = squad.soldiers.len();
            let alive = squad.soldiers.iter().filter(|m| m.alive()).count();
            // Morale (§8): the band's, the leader counting twice. Under `band_retreat`, or with `retreat_losses` of its
            // men lost, it falls back to its rally point (the waypoint farthest from the threat); under `band_rout` it
            // runs and does not fire.
            let mc = &r.ai.morale;
            let band = &mut self.bands[b];
            let bm = band_morale(squad.soldiers.iter().enumerate().filter(|(_, m)| m.alive()).map(|(k, m)| (m.morale, k == band.leader))).unwrap_or(0.0);
            band.morale = bm;
            // its losses since it last regrouped, of the men it regrouped with
            let before = band.lost_before.min(n - alive);
            // a steady band (a hunter wave) takes more losses before it falls back: retreat_losses over its `steady`
            let lost = alive > 0 && (n - alive - before) as f32 >= (e.retreat_losses / band.steady.max(1e-3)).min(1.0) * (n - before) as f32;
            let mut fell_back = false;
            if band.state != BandState::Retreating && alive > 0 && (bm < mc.band_retreat || lost) && squad.soldiers.iter().any(|m| m.morale_max > 0.0) {
                fell_back = true;
                band.state = BandState::Retreating;
                band.since = self.t;
                band.routed = bm < mc.band_rout;
                band.target = None;
                let centre = squad.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).sum::<Vec2>() / alive as f32;
                band.rally = match band.contact {
                    // away from what it knows: the waypoint farthest from the contact, or straight away from it
                    Some(c) => band.wps.iter().copied().max_by(|x, y| x.distance(c.at).total_cmp(&y.distance(c.at))).or(Some(centre + (centre - c.at).normalize_or(Vec2::X) * e.retreat_m)),
                    // F7 (design/percezione-informazione.md §6.3): knowing nothing, never from the tank's true spot: to
                    // its waypoint nearest the map's edge, or `retreat_m` toward the nearest edge
                    None => {
                        let side = inf.nav.n[0] as f32 * inf.nav.cell_m;
                        let edge = |p: Vec2| p.x.min(p.y).min(side - p.x).min(side - p.y);
                        let toward = [(centre.x, Vec2::NEG_X), (side - centre.x, Vec2::X), (centre.y, Vec2::NEG_Y), (side - centre.y, Vec2::Y)].into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map_or(Vec2::X, |x| x.1);
                        band.wps.iter().copied().min_by(|x, y| edge(*x).total_cmp(&edge(*y))).filter(|w| edge(*w) < edge(centre)).or(Some(centre + toward * e.retreat_m))
                    }
                };
            }
            band.routed &= band.state == BandState::Retreating;
            // §2.4: it falls back on the Horde's nearest structure standing, and on the next one if that one falls on
            // its way; with none left it keeps the rally point above
            let seek = self.bands[b].state == BandState::Retreating && self.command.as_ref().is_some_and(|c| self.bands[b].rally_at.is_none_or(|p| c.lost(p)));
            if fell_back || seek {
                let to = self.structure_rally(r, inf, b);
                let band = &mut self.bands[b];
                band.rally_at = to.map(|x| x.0);
                if let Some((_, at)) = to {
                    band.rally = Some(at);
                }
            }
            // §2.5: a wave with no structure of the Horde to fall back on goes back to the edge it came in by and
            // leaves the map
            if self.bands[b].wave && self.bands[b].state == BandState::Retreating && self.bands[b].rally_at.is_none() && self.command.is_some() {
                let out = self.way_out(r, inf, tank_alive.then_some(tank.pos), b);
                let t = self.t;
                let band = &mut self.bands[b];
                (band.leaving, band.target, band.plan, band.task) = (Some((out, t)), None, None, "lascia la mappa");
                if let Some(c) = self.command.as_mut() {
                    if let Some(task) = c.tasks.get_mut(b) {
                        *task = None;
                    }
                    c.leave(b);
                }
                if self.band_seen(r, inf, tank, tank_alive, b) {
                    self.say("Radio", "I cacciatori lasciano il campo.");
                }
                continue;
            }
            if fell_back && self.band_seen(r, inf, tank, tank_alive, b) {
                let text = if self.bands[b].routed { "Sono in rotta!" } else { "Ripiegano!" };
                self.say("Radio", text);
            }
            // The clock: a foe lost is searched for, a search or a suspicion ends; a band at ease walks on once every
            // man stands at its waypoint.
            let fired = self.fired.iter().filter(|((q, _), _)| *q == s).map(|(_, &t)| t).fold(f32::NEG_INFINITY, f32::max);
            let band = &mut self.bands[b];
            let idle = band.state == BandState::Engaged && self.t - fired.max(band.hit_t).max(band.since) > r.ai.idle_s;
            if let Some(next) = timed(r.ai, band.state, band.since, band.seen_t, self.t).or(idle.then_some(BandState::Searching)) {
                band.state = next;
                band.since = self.t;
                if next == BandState::Calm {
                    band.contact = None;
                }
            }
            if !matches!(band.state, BandState::Calm | BandState::Searching | BandState::Retreating) {
                band.target = None;
            }
            // The leader: dead, the band holds for its quality's wait, then the first living man takes over.
            let leader_alive = inf.squads[s].soldiers.get(band.leader).is_some_and(|m| m.alive());
            if !leader_alive {
                let since = *band.leaderless.get_or_insert(self.t);
                if self.t - since >= lead_wait(r.ai, band.quality) {
                    if let Some(i) = inf.squads[s].soldiers.iter().position(|m| m.alive()) {
                        band.leader = i;
                    }
                    band.leaderless = None;
                    band.target = None;
                }
            }
            let holding = band.leaderless.is_some();
            // At ease it walks its round, a waypoint at a time once all stand there; searching, to the point last known.
            let reach = r.ai.slot_m * (n.div_ceil(2) as f32 + 3.0) + r.inf.ring_m;
            let mut goal = None;
            let mut regrouped = false;
            if band.state == BandState::Calm && band.post == Post::Camp && !band.homes.is_empty() {
                // A camp at ease: each man on his own post, back to it after a fight (js bandai.js:127).
                if band.target.is_none() {
                    band.target = band.wps.first().copied();
                    for (k, &h) in band.homes.iter().enumerate() {
                        let Some(m) = inf.squads[s].soldiers.get_mut(k).filter(|m| m.alive()) else { continue };
                        if m.pos.distance(h) > r.inf.ring_m {
                            band.spots[k] = Some(h);
                            let Infantry { squads, nav, .. } = &mut *inf;
                            squads[s].soldiers[k].go_to(nav, r.pc, h);
                        }
                    }
                }
            } else if band.state == BandState::Calm && !band.wps.is_empty() {
                let wp = band.wps[band.wp];
                let men = || inf.squads[s].soldiers.iter().filter(|m| m.alive());
                let still = men().all(|m| !m.moving());
                // half its men or more on the waypoint for `round_wait_s`: the band walks on, whoever has not come
                if men().filter(|m| m.pos.distance(wp) < reach).count() * 2 < men().count() {
                    band.wp_t = self.t;
                }
                let waited = band.wps.len() > 1 && self.t - band.wp_t.max(band.since) >= r.ai.command.round_wait_s;
                if (waited || still && men().all(|m| m.pos.distance(wp) < reach)) && band.target.is_some() {
                    band.wp = (band.wp + 1) % band.wps.len();
                    band.wp_t = self.t;
                    if waited {
                        band.target = None;
                    }
                } else if still && band.target.is_some_and(|t| t.distance(wp) < 1.0) {
                    // Someone left his place (a dive): the band is sent again.
                    band.target = None;
                }
                goal = Some(band.wps[band.wp]);
            } else if band.state == BandState::Searching {
                // a camp searches only a point within `guard_counter_m` of its middle: farther, its men keep their
                // posts (js tactics.js `guard`: "non escono tutti di corsa")
                let leash = band.leash(r.ai);
                let guard = band.post == Post::Camp && band.contact.zip(band.wps.first()).is_some_and(|(c, m)| c.at.distance(*m) > e.guard_counter_m);
                goal = band.contact.filter(|_| !guard).map(|c| leashed(&band.wps, leash, c.at));
            } else if band.state == BandState::Retreating {
                // The retreat ends (§8): at the rally point, `regroup_s` without a round, the band regroups and defends
                // it, on a fort's leash (js bandai.js bandTick 'rally': `g.defend`, `bandLeash`); a foe seen within
                // `lose_s` it fights at once, else it is at ease there.
                goal = band.rally;
                let men = || inf.squads[s].soldiers.iter().filter(|m| m.alive());
                if let Some(rp) = band.rally
                    && men().all(|m| !m.moving() && m.pos.distance(rp) < reach)
                    && self.t - band.hit_t >= r.ai.morale.regroup_s
                    && self.t - band.since >= r.ai.morale.regroup_s
                {
                    let fresh = band.contact.is_some() && self.t - band.seen_t < r.ai.lose_s;
                    band.state = if fresh { BandState::Engaged } else { BandState::Calm };
                    band.since = self.t;
                    if !fresh {
                        band.contact = None;
                    }
                    band.routed = false;
                    band.lost_before = inf.squads[s].soldiers.iter().filter(|m| !m.alive()).count();
                    band.regroup_t = self.t;
                    band.post = Post::Fort;
                    band.wps = vec![rp];
                    band.wp = 0;
                    band.target = None;
                    goal = None;
                    regrouped = true;
                }
            }
            if regrouped
                && let Some(p) = self.bands[b].rally_at.take()
                && let Some(cmd) = self.command.as_mut()
                && cmd.standing(p)
            {
                // it joins the structure's defenders (§2.4): that is its task now, and where the calm brings it back
                if cmd.tasks.len() <= b {
                    cmd.tasks.resize(b + 1, None);
                }
                if cmd.base.len() <= b {
                    cmd.base.resize(b + 1, None);
                }
                (cmd.tasks[b], cmd.base[b]) = (Some(cmdr::Task::Hold(p)), Some(cmdr::Task::Hold(p)));
                cmd.leave(b);
                self.bands[b].task = cmdr::Task::Hold(p).name();
            }
            if regrouped && self.band_seen(r, inf, tank, tank_alive, b) {
                self.say("Radio", "I predoni si riorganizzano e tengono la posizione.");
            }
            if let Some(g) = goal.filter(|_| !holding || self.bands[b].state == BandState::Retreating)
                && self.bands[b].target.is_none_or(|t| t.distance(g) > 1.5)
            {
                self.move_band(r, inf, b, g);
            }
            self.keep_compact(r, inf, b);
            // The fight (A4): fix and flank for the trained, pin and charge for the rabble, every `think_s`.
            if self.bands[b].state == BandState::Engaged && self.bands[b].contact.is_some() {
                self.bands[b].doctrine_t -= dt;
                if self.bands[b].doctrine_t <= 0.0 {
                    self.bands[b].doctrine_t = r.ai.doctrine.think_s;
                    self.doctrine(r, inf, tank, tank_alive, b);
                }
            } else if self.bands[b].plan.is_some() || self.bands[b].parts.iter().any(|p| *p != Part::Pin) || self.bands[b].focus.is_some() {
                let band = &mut self.bands[b];
                band.focus = None;
                band.plan = None;
                band.parts.iter_mut().for_each(|p| *p = Part::Pin);
                band.task = "";
                band.charge_said = false;
            }
            for i in 0..n {
                if i >= self.bands[b].think.len() || !inf.squads[s].soldiers[i].alive() {
                    continue;
                }
                self.bands[b].rethink[i] -= dt;
                self.bands[b].think[i] -= dt;
                if self.bands[b].think[i] > 0.0 || !due.iter().any(|d| (d.1, d.2) == (b, i)) {
                    continue;
                }
                let k = self.roll();
                self.bands[b].think[i] = e.think_s[0] + (e.think_s[1] - e.think_s[0]) * k;
                self.think_one(r, inf, tank, tank_alive, &foes, b, i);
            }
        }
    }

    /// One raider's thought: what he sees, then where he goes.
    #[allow(clippy::too_many_arguments)]
    fn think_one(&mut self, r: &Rules, inf: &mut Infantry, tank: &Tank, tank_alive: bool, foes: &[Foe], b: usize, i: usize) {
        let e = r.enemy;
        let s = self.bands[b].squad;
        let man = &inf.squads[s].soldiers[i];
        let (pos, moving, dest, heading) = (man.pos, man.moving(), man.dest, man.heading);
        let eye = Vec3::new(pos.x, man.y + r.combat.eye_m, pos.y);
        let range = r.roles.get(man.role).map_or(20.0, |d| d.range_m);
        // Every foe in view (his sight, the cone of his band's state, design/percezione-informazione.md §2.1) and in
        // line, the bush he is in apart: each fills the band's counter on him at the rate of §3.2 (the most visible man
        // of a squad counting), at once when he fired or is within touch.
        let band = &self.bands[b];
        let (state, look) = (band.state, look_of(band.state, band.post, moving));
        let n = inf.squads[s].soldiers.len().max(1);
        let gaze = gaze(r.ai, look, heading, band.contact.map(|c| c.at - pos), self.t, i as f32 / n as f32);
        let storm = self.sight_k < 1.0;
        let mut best: Vec<(TargetId, f32, Vec2)> = Vec::new();
        for f in foes {
            // S2: from above he sees farther
            let k = high_sight(r.combat, eye.y - f.at.y) * self.sight_k;
            let (at, d) = (f.at.xz(), f.at.xz().distance(pos));
            if d > f.reach || !in_view(r.ai, look, gaze, (at - pos) / k) || !sees_into(&inf.nav, eye, f.at) {
                continue;
            }
            // a sniper's shot shows him only within sniper_quiet_m (§5, P8)
            let shows = f.fired && (f.kind != TargetKind::Sniper || d <= r.ai.perception.sniper_quiet_m);
            let rate = if shows || d <= r.ai.perception.touch_m {
                f32::INFINITY
            } else {
                let cover = if f.kind == TargetKind::Tank { 0 } else { inf.nav.cell_at(at).map_or(0, |c| inf.nav.cover_at(c, Some((pos - at).normalize_or_zero()), r.pc)) };
                notice_rate(&r.ai.perception, d, r.ai.sight_m * k, f.pace, f.moving, cover, f.veiled, f.kind, state, storm) * f.seen_k
            };
            if rate <= 0.0 {
                continue;
            }
            match best.iter_mut().find(|x| x.0 == f.target) {
                Some(x) if rate > x.1 => (x.1, x.2) = (rate, at),
                Some(_) => {}
                None => best.push((f.target, rate, at)),
            }
        }
        for (target, rate, at) in best {
            self.look_at(r.ai, b, Some(i), target, rate, at);
        }
        // A runner of the commander's order (§8.4, P10): out of the doctrine, on his turn he sets off toward the band he
        // carries it to, or keeps to it (`command_step` hands it over there).
        let carries = self.command.as_ref().and_then(|c| c.orders.iter().find_map(|o| matches!(o.via, OrderVia::Runner(rb, m) if rb == b && m == i).then_some(o.band)));
        if let Some(to) = carries {
            if let Some(at) = self.rep(inf, to)
                && inf.squads[s].soldiers[i].dest.is_none_or(|d| d.distance(at) > 2.0)
            {
                let Infantry { squads, nav, .. } = &mut *inf;
                squads[s].soldiers[i].hold = false;
                squads[s].soldiers[i].go_to(nav, r.pc, at);
            }
            return;
        }
        // A runner (design/percezione-informazione.md §6.2): out of the doctrine, on his turn he sets off toward his
        // radio man, or keeps to him (`reports_step` takes his report there).
        if let Some(to) = self.bands[b].runner.as_ref().filter(|e| e.man == i).map(|e| e.to) {
            if let Some((_, rp)) = self.radio_man(inf, to)
                && inf.squads[s].soldiers[i].dest.is_none_or(|d| d.distance(rp) > 2.0)
            {
                let Infantry { squads, nav, .. } = &mut *inf;
                squads[s].soldiers[i].hold = false;
                squads[s].soldiers[i].go_to(nav, r.pc, rp);
            }
            return;
        }
        // In a building, or on his way to its door, garrison.rs moves him (js tactics.js `raiderRole`).
        if inf.squads[s].soldiers[i].held.is_some() || inf.squads[s].soldiers[i].to_bld.is_some() {
            return;
        }
        let band = &self.bands[b];
        let leash = band.leash(r.ai);
        let known = band.contact.map(|c| leashed(&band.wps, leash, c.at));
        // His rank among the living men: the first `scouts` go to look. A band without a leader holds.
        let rank = inf.squads[s].soldiers[..i].iter().filter(|m| m.alive()).count();
        let holding = band.leaderless.is_some();
        let taken = self.taken(inf, b, i);
        let nav = &inf.nav;
        let go = |p: Vec2| claim_spot(nav, r.pc, p, &taken, r.inf);
        let free = |p: &Vec2| taken.iter().all(|t| t.distance(*p) >= r.inf.claim_gap_m);
        let mut to: Option<Vec2> = None;
        let mut stop = false;
        // Fired on in the open, alert: he looks for cover now, not at his next look; once in the band's state, so that a
        // man who left cover to fire or to flank is not sent back to it at every round (production/
        // piano-ia-bilanciamento.md, «IA»: a band fired on in the open is in cover within 3 s).
        let band = &self.bands[b];
        let duck = matches!(band.state, BandState::Suspicious | BandState::Engaged)
            && inf.squads[s].soldiers[i].cover == 0
            && band.hit_t > band.since
            && band.ducked.get(i).is_some_and(|&d| d < band.since);
        if duck {
            self.bands[b].ducked[i] = self.t;
            self.bands[b].rethink[i] = 0.0;
        }
        // A hull driving at him: a dive aside.
        let fwd = Vec2::new(tank.heading.sin(), tank.heading.cos()) * tank.speed.signum();
        let off = pos - tank.pos;
        let near = e.flee_m + tank.speed.abs() * e.flee_v_k;
        if tank_alive && tank.speed.abs() > 0.5 && off.length() < near && off.normalize_or_zero().dot(fwd) > e.flee_cos {
            let side = if fwd.perp_dot(off) > 0.0 { fwd.perp() } else { -fwd.perp() };
            to = go(pos + side * e.flee_side_m);
        } else if self.bands[b].state == BandState::Retreating || holding {
            // Running away, or waiting for a new leader: on he goes, or he stays.
        } else if self.bands[b].state == BandState::Suspicious {
            if let Some(k) = known {
                if rank < r.ai.scouts {
                    // A scout walks to look at the point.
                    if dest.is_none_or(|d| d.distance(k) > r.inf.ring_m + 1.0) {
                        to = go(k);
                    }
                } else if moving && self.bands[b].rethink[i] <= 0.0 {
                    // The others stop where they are, and take cover facing the point.
                    stop = true;
                } else if !moving && inf.squads[s].soldiers[i].cover == 0 && self.bands[b].rethink[i] <= 0.0 {
                    self.bands[b].rethink[i] = e.rethink_s;
                    let dir = (k - pos).normalize_or(Vec2::X);
                    let spots = nav.cover_spots(pos, Some(dir), e.cover_cells, r.inf.cover_gap_m, 4, r.pc);
                    to = spots.iter().map(|s| s.0).find(free);
                }
            }
        } else if matches!(self.bands[b].state, BandState::Searching | BandState::Calm) {
            // The band moves as a whole (`move_band`).
        } else if known.is_some() && r.roles.get(inf.squads[s].soldiers[i].role).is_some_and(|d| d.own_moves) {
            // His trade moves him in the fight (crate::horde::trades: he charges, closes, perches or stays).
        } else if let Some(tp) = known {
            let dir = (pos - tp).normalize_or(Vec2::X);
            let sup = r.ai.sup.level(inf.squads[s].soldiers[i].sup);
            let doc = &r.ai.doctrine;
            let part = self.bands[b].parts.get(i).copied().unwrap_or(Part::Pin);
            let goal = match part {
                Part::Charge => Some(tp),
                Part::Flank => self.bands[b].plan.as_ref().and_then(|p| p.pt).map(|f| f.at),
                _ => None,
            };
            if let (SupLevel::Normal, Some(gp)) = (sup, goal) {
                // Flanking or charging: a bound of at most `bound_m` toward the goal, to cover near its end.
                let gd = pos.distance(gp);
                let reach = if part == Part::Flank { doc.there_m } else { r.inf.ring_m + 1.0 };
                if gd <= reach {
                    if part == Part::Flank
                        && let Some(p) = self.bands[b].plan.as_mut()
                        && !p.arrived.contains(&i)
                    {
                        p.arrived.push(i);
                    }
                } else if !moving || self.bands[b].rethink[i] <= 0.0 {
                    self.bands[b].rethink[i] = e.rethink_s;
                    let step = pos + (gp - pos) / gd * gd.min(doc.bound_m);
                    let spots = nav.cover_spots(step, Some(tp - step), 2, r.inf.cover_gap_m, 4, r.pc);
                    to = spots.iter().map(|s| s.0).find(free).or_else(|| go(step));
                }
            } else if part == Part::Wait && sup == SupLevel::Normal {
                // The manoeuvre waits in cover near where it is (bandai.js 'wait').
                if inf.squads[s].soldiers[i].cover == 0 && self.bands[b].rethink[i] <= 0.0 {
                    self.bands[b].rethink[i] = e.rethink_s;
                    let spots = nav.cover_spots(pos, Some(-dir), doc.wait_cells, r.inf.cover_gap_m, 4, r.pc);
                    to = spots.iter().map(|s| s.0).find(free);
                } else if moving && dest.is_some_and(|p| p.distance(pos) > doc.wait_cells as f32 + 1.0) {
                    stop = true;
                }
            } else if self.bands[b].rethink[i] <= 0.0 || (!moving && sup > SupLevel::Normal && inf.squads[s].soldiers[i].cover == 0) {
                // From cover to cover, every `rethink_s` (js tactics.js `raiderRole`): the spot that scores best
                // against the foes he knows of, near where his part sends him, no comrade's spot within 1.4 m.
                self.bands[b].rethink[i] = e.rethink_s;
                let mut mates: Vec<Vec2> = taken.clone();
                mates.extend(inf.squads[s].soldiers.iter().enumerate().filter(|&(k, m)| k != i && m.alive()).map(|(_, m)| m.dest.unwrap_or(m.pos)));
                let threats = threats_of(r, &inf.nav, eye, foes, tank, tank_alive, pos, self.bands[b].contact);
                let band = &self.bands[b];
                let home = band.homes.get(i).copied().or(band.wps.first().copied()).unwrap_or(pos);
                let centre = band.wps.first().copied().unwrap_or(pos);
                let guard = (band.post == Post::Camp && part == Part::Pin && tp.distance(centre) > e.guard_counter_m).then_some((home, centre));
                let ring = match band.post {
                    Post::Free => None,
                    p => p.leash(r.ai).map(|l| (leashed(&band.wps, Some(0.0), pos), l)),
                };
                let me_h = inf.squads[s].soldiers[i].y;
                let f = Field { nav, pc: r.pc, eye_m: r.combat.eye_m, mates: &mates };
                // fired on in the open he runs to the nearest cover facing the foe within `cover_cells`, as an alert raider
                // at rest does; with none near he goes on as he was
                let near = if duck { nav.cover_spots(pos, Some(tp - pos), e.cover_cells, r.inf.cover_gap_m, 4, r.pc).into_iter().map(|c| c.0).find(free) } else { None };
                to = near.or_else(|| raider_spot(e, &f, pos, me_h, tp, range, band.quality, band.fix.then_some(r.ai.command.fix_range_k), guard, ring, sup > SupLevel::Normal, &threats).filter(free));
            }
        }
        if stop {
            inf.squads[s].soldiers[i].path.clear();
        }
        if let Some(p) = to {
            self.bands[b].spots[i] = Some(p);
            inf.squads[s].soldiers[i].hold = false;
            let Infantry { squads, nav, .. } = &mut *inf;
            squads[s].soldiers[i].go_to(nav, r.pc, p);
        }
    }

    /// Whether squad `s` of ours fired or was hit within `within` seconds (js `combatT`, phase 6, slice 3: a squad on
    /// "Seguimi" that fought keeps its cover till the tank stands).
    pub fn fighting(&self, s: usize, within: f32) -> bool {
        let recent = |t: f32| self.t - t < within;
        self.attacked.get(&s).is_some_and(|&t| recent(t)) || self.fired.iter().any(|(&(q, _), &t)| q == s && recent(t))
    }

    /// A line on the radio (§9); the last `radio_keep` stay.
    pub fn say(&mut self, who: &str, text: &str) {
        self.radio.push(Radio { t: self.t, who: who.to_owned(), text: text.to_owned() });
        self.radio_said += 1;
        if self.radio.len() > 32 {
            self.radio.remove(0);
        }
    }

    /// Whether the player sees a man of band `b`: one of his men or the tank within a raider's sight with a clear
    /// line (the radio and the arrows speak only of what is seen, D3).
    fn band_seen(&self, r: &Rules, inf: &Infantry, tank: &Tank, tank_alive: bool, b: usize) -> bool {
        let s = self.bands[b].squad;
        let Some(q) = inf.squads.get(s) else { return false };
        q.soldiers.iter().enumerate().filter(|(_, m)| m.alive()).any(|(i, m)| seen_by_player(r, inf, tank, tank_alive, &self.eyes, m.pos, m.y, self.hidden(r, inf, s, i)))
    }

    /// Seconds since man `i` of squad `s` last fired, ours or a raider (infinite: never).
    pub fn fired_ago(&self, s: usize, i: usize) -> f32 {
        self.fired.get(&(s, i)).map_or(f32::INFINITY, |&t| self.t - t)
    }

    /// Whether man `i` of squad `s` is hidden to our eyes ([`crate::systems::ai::hidden`]): in a veil, still and silent;
    /// or in his optical camouflage, wherever he stands ([`Battle::cloaked`]).
    pub fn hidden(&self, r: &Rules, inf: &Infantry, s: usize, i: usize) -> bool {
        if self.cloaked.contains_key(&(s, i)) {
            return true;
        }
        let Some(m) = inf.squads.get(s).and_then(|q| q.soldiers.get(i)) else { return false };
        let veiled = inf.nav.cell_at(m.pos).is_some_and(|c| inf.nav.veil_at(c) > 0.0);
        crate::systems::ai::hidden(&r.ai.perception, veiled, m.still_s, self.fired_ago(s, i), r.combat.fired_seen_s)
    }

    /// The leader's flank point (§6.3, bandai.js bandFlankPoint): `flank_tries` bearings a side on `flank_arc_deg`
    /// off the line from the target `tp` to the fire base, at the manoeuvre's fighting distance, each on a cell a man
    /// stands in and within the leash; the best score, if it reaches `flank_min`.
    fn flank_point(&self, r: &Rules, inf: &Infantry, b: usize, tp: Vec2, base: &[usize], man: &[usize]) -> Option<FlankPoint> {
        let d = &r.ai.doctrine;
        let band = &self.bands[b];
        let men = &inf.squads[band.squad].soldiers;
        let centre = |ix: &[usize]| ix.iter().map(|&i| men[i].pos).sum::<Vec2>() / ix.len().max(1) as f32;
        let bc = if base.is_empty() { centre(man) } else { centre(base) };
        let mc = centre(man);
        let front = (bc.x - tp.x).atan2(bc.y - tp.y);
        let range = man.first().and_then(|&i| r.roles.get(men[i].role)).map_or(20.0, |w| w.range_m);
        let dist = (range * r.enemy.band_k).clamp(d.flank_r_m[0], d.flank_r_m[1]);
        let leash = band.leash(r.ai);
        let nav = &inf.nav;
        let mut best: Option<FlankPoint> = None;
        for (ang, left) in flank_bearings(d, front) {
            let want = tp + Vec2::new(ang.sin(), ang.cos()) * dist;
            let Some(cell) = nav.cell_at(want).and_then(|c| nav.nearest_standable(c, 2, r.pc)) else { continue };
            let p = nav.centre(cell);
            if leashed(&band.wps, leash, p).distance(p) > 0.5 {
                continue;
            }
            // From there it must see the target: a point behind a wall flanks nobody (not in the JS, where such a
            // manoeuvre arrives and never fires).
            let eye = |q: Vec2| {
                let y = nav.cell_at(q).map_or(0.0, |c| nav.top[c.x as usize + nav.n[0] * c.y as usize]);
                Vec3::new(q.x, y + r.combat.eye_m, q.y)
            };
            if !sees(nav, eye(p), eye(tp)) {
                continue;
            }
            let cover = nav.cover_at(cell, Some(tp - p), r.pc);
            let ally = self.bands.iter().enumerate().any(|(o, ob)| o != b && ob.plan.as_ref().and_then(|pl| pl.pt).is_some_and(|f| f.at.distance(p) < d.ally_m));
            let score = flank_score(d, cover, p.distance(mc), ang_diff(front, ang), ally);
            if best.is_none_or(|bp| score > bp.score) {
                best = Some(FlankPoint { at: p, score, left });
            }
        }
        best.filter(|bp| bp.score >= d.flank_min)
    }

    /// Whose turn it is to charge in band `b`'s fight (design/ia-generale.md §2.4): with a general, one band at a time
    /// of the rabble engaged within `fight_m` of its contact. The assault is the flanker's: while a band sent round
    /// that foe is on its way the others fix (for `assault_s` + `stall_s` at most, then they stop waiting for it), and
    /// it charges once it fights there; with nobody sent round, the band engaged longest. A charge under way is not
    /// called back: the band keeps the turn while it fights. Never a camp's own band, which holds its camp. `None` without a general or a contact, and for a band the general
    /// did not deploy (a wave of the clock, until the general commands the waves): each on its own, as before. Else
    /// whether the turn is `b`'s, and when the fight began.
    fn assault_turn(&self, r: &Rules, inf: &Infantry, b: usize) -> Option<(bool, f32)> {
        let cmd = self.command.as_ref()?;
        let at = self.bands[b].contact?.at;
        let k = &r.ai.command;
        let deployed = |x: usize| cmd.base.get(x).copied().flatten().is_some();
        if !deployed(b) {
            return None;
        }
        let alive = |x: usize| inf.squads.get(self.bands[x].squad).is_some_and(|q| q.soldiers.iter().any(|m| m.alive()));
        let fight: Vec<usize> = (0..self.bands.len())
            .filter(|&x| self.bands[x].state == BandState::Engaged && alive(x) && self.bands[x].contact.is_some_and(|c| c.at.distance(at) <= k.fight_m))
            .collect();
        let began = fight.iter().map(|&x| self.bands[x].since).fold(self.bands[b].since, f32::min);
        let flanker = |x: usize| matches!(cmd.tasks.get(x).copied().flatten(), Some(cmdr::Task::Flank(p, _)) if p.distance(at) <= k.fight_m);
        // a band sent round this foe, alive and not beaten: the others wait for it
        let wait = k.assault_s + k.stall_s;
        let round = (0..self.bands.len()).any(|x| flanker(x) && alive(x) && self.bands[x].state != BandState::Retreating && (fight.contains(&x) || self.t - self.bands[x].task_t <= wait));
        let may = |x: usize| deployed(x) && self.bands[x].post != Post::Camp && self.bands[x].quality <= 2;
        // a charge under way is not called back: that band keeps the turn while it fights
        let charging = |x: usize| inf.squads.get(self.bands[x].squad).is_some_and(|q| self.bands[x].parts.iter().enumerate().any(|(i, p)| *p == Part::Charge && q.soldiers.get(i).is_some_and(|m| m.alive())));
        let chosen = fight
            .iter()
            .copied()
            .find(|&x| may(x) && charging(x))
            .or_else(|| fight.iter().copied().filter(|&x| may(x) && (!round || flanker(x))).min_by(|&x, &y| self.bands[x].since.total_cmp(&self.bands[y].since).then(x.cmp(&y))));
        Some((chosen == Some(b), began))
    }

    /// An engaged band's fight (§6.1, bandai.js bandDoctrine): the rabble pins, then charges once the target is
    /// suppressed or after `fix_wait_s` × `charge_k`; a trained band of `core_min` men or more, with its leader and not
    /// shaken, fixes with its fire base, sends its manoeuvre to the flank point once the target is suppressed or after
    /// `fix_wait_s`, and finishes from there.
    fn doctrine(&mut self, r: &Rules, inf: &Infantry, tank: &Tank, tank_alive: bool, b: usize) {
        let d = &r.ai.doctrine;
        let sc = &r.ai.sup;
        // P9: the band's target, the leader's pick at each thought (design/enemy-ai.md §4.3)
        let focus = band_focus(r, inf, tank, tank_alive, &self.bands[b]);
        self.bands[b].focus = focus;
        let band = &self.bands[b];
        let Some(c) = band.contact else { return };
        let tp = leashed(&band.wps, band.leash(r.ai), c.at);
        let s = band.squad;
        let alive: Vec<usize> = inf.squads[s].soldiers.iter().enumerate().filter(|(_, m)| m.alive()).map(|(i, _)| i).collect();
        // the squad its doctrine fixes and flanks: its target when that is a squad, else the nearest seen
        let target = match focus {
            Some(TargetId::Squad(q)) => inf.squads.get(q).map(|sq| {
                let men: Vec<f32> = sq.soldiers.iter().filter(|m| m.alive()).map(|m| m.sup).collect();
                (q, men.iter().sum::<f32>() / men.len().max(1) as f32)
            }),
            _ => target_squad(inf, &self.bands[b], c.at),
        };
        let tgt_sup = target.map_or(0.0, |t| t.1);
        let now = self.t;
        if band.quality <= 2 {
            // with a general one band of a fight charges at a time, the others fix (design/ia-generale.md §2.4)
            let turn = self.assault_turn(r, inf, b);
            let go = match turn {
                None => tgt_sup >= sc.suppressed || now - band.since > d.fix_wait_s * d.charge_k,
                Some((mine, began)) => mine && (tgt_sup >= sc.suppressed || now - began > r.ai.command.assault_s),
            };
            let band = &mut self.bands[b];
            band.fix = turn.is_some() && !go;
            band.task = if go {
                "carica"
            } else if turn.is_some_and(|t| !t.0) {
                "fissa"
            } else {
                "inchioda e carica"
            };
            band.plan = None;
            for &i in &alive {
                band.parts[i] = if go { Part::Charge } else { Part::Pin };
            }
            if go && !band.charge_said && self.band_seen(r, inf, tank, tank_alive, b) {
                self.bands[b].charge_said = true;
                self.say("Radio", "Caricano!");
            }
            return;
        }
        if alive.len() < r.ai.core_min || band.morale < d.shaken || band.leaderless.is_some() {
            let band = &mut self.bands[b];
            band.task = if band.leaderless.is_some() { "senza capo: tiene" } else if band.morale < d.shaken { "scossa: inchioda" } else { "inchioda" };
            band.plan = None;
            band.parts.iter_mut().for_each(|p| *p = Part::Pin);
            return;
        }
        let stale = band.plan.as_ref().is_none_or(|p| p.phase != Phase::Fix && tp.distance(p.at0) > d.replan_m && now - p.t0 > d.replan_s);
        if stale {
            // The fire base and the manoeuvre (design/enemy-ai.md §5.2-5.3, js bandai.js bandDoctrine): the machine
            // gun, the sniper and the mortar in the base; the rocket, the flame, the dogs and the kamikazes in the
            // manoeuvre; the rifles by turns, the first to the base.
            let men: Vec<usize> = band.cores.iter().flatten().copied().filter(|i| alive.contains(i)).collect();
            let (mut base, mut man) = (Vec::new(), Vec::new());
            let mut rifles = 0;
            for i in men {
                let role = r.roles.get(inf.squads[s].soldiers[i].role);
                let core = if role.is_some_and(|w| sc.mg_roles.contains(&w.id)) { Core::Base } else { role.map_or(Core::Either, |w| w.core) };
                match core {
                    Core::Base => base.push(i),
                    Core::Manoeuvre => man.push(i),
                    Core::Either => {
                        if rifles % 2 == 0 { base.push(i) } else { man.push(i) }
                        rifles += 1;
                    }
                }
            }
            if man.is_empty() && base.len() > 2 {
                man.push(base.pop().unwrap_or_default());
            }
            let pt = if man.is_empty() { None } else { self.flank_point(r, inf, b, tp, &base, &man) };
            self.bands[b].plan = Some(Plan { phase: Phase::Fix, t0: now, t1: now, at0: tp, base, man, pt, arrived: Vec::new(), said: false });
        }
        let seen_man = {
            let p = self.bands[b].plan.as_ref().expect("a plan");
            p.man.iter().any(|&i| inf.squads[s].soldiers.get(i).is_some_and(|m| m.alive() && seen_by_player(r, inf, tank, tank_alive, &self.eyes, m.pos, m.y, self.hidden(r, inf, s, i))))
        };
        let band = &mut self.bands[b];
        let p = band.plan.as_mut().expect("a plan");
        match p.phase {
            Phase::Fix => {
                band.task = if p.pt.is_some() { "inchioda, la manovra aspetta" } else { "inchioda (nessun aggiramento)" };
                if p.pt.is_some() && (tgt_sup >= sc.suppressed || now - p.t0 > d.fix_wait_s) {
                    p.phase = Phase::Flank;
                    p.t1 = now;
                }
            }
            Phase::Flank => {
                let left = p.pt.is_some_and(|f| f.left);
                band.task = if left { "aggira a sinistra" } else { "aggira a destra" };
                let men = &inf.squads[s].soldiers;
                let there = p.man.iter().filter(|&&i| p.arrived.contains(&i) || p.pt.is_some_and(|f| men[i].pos.distance(f.at) < d.there_m)).count();
                if there * 2 >= p.man.len() || now - p.t1 > d.flank_go_s {
                    p.phase = Phase::Finish;
                }
            }
            Phase::Finish => band.task = "finisce dal fianco",
        }
        for &i in &alive {
            band.parts[i] = if !p.man.contains(&i) || p.pt.is_none() || p.arrived.contains(&i) || p.phase == Phase::Finish {
                Part::Pin
            } else if p.phase == Phase::Fix {
                Part::Wait
            } else {
                Part::Flank
            };
        }
        // The radio: the target's squad hears it only when a man of the manoeuvre is seen on the move.
        if p.phase == Phase::Flank && !p.said && seen_man {
            p.said = true;
            let left = p.pt.is_some_and(|f| f.left);
            // By its name: with the raiders' bands in the list its place is not its number.
            let who = target.and_then(|t| inf.squads.get(t.0)).map_or("Radio".to_owned(), |q| q.name.clone());
            self.say(&who, if left { "Ci aggirano a sinistra!" } else { "Ci aggirano a destra!" });
        }
    }

    /// Where man `i` of squad `s` fires blind (§7.2, bandai.js bandAreaFire): he is of a fire base whose plan is not
    /// finished nor older than `suppress_s`, standing, not pinned, the last known point within his weapon's `range`,
    /// and the target not yet pinned.
    fn blind_at(&self, r: &Rules, inf: &Infantry, s: usize, i: usize, range: f32) -> Option<Vec2> {
        let b = self.band_of(s)?;
        let band = &self.bands[b];
        let p = band.plan.as_ref()?;
        let c = band.contact?;
        let m = inf.squads[s].soldiers.get(i)?;
        let ok = band.state == BandState::Engaged
            && p.phase != Phase::Finish
            && self.t - p.t0 <= r.ai.doctrine.suppress_s
            && p.base.contains(&i)
            && !m.moving()
            && r.ai.sup.level(m.sup) < SupLevel::Pinned
            && m.pos.distance(c.at) <= range
            && target_squad(inf, band, c.at).is_none_or(|t| t.1 < r.ai.sup.pinned);
        ok.then_some(c.at)
    }

    /// How far the men of raider squad `s` fire: an ambush band not yet fighting only at `ambush_kill_m` (js
    /// unitstep.js, iteration 151); any other, as far as its weapons reach.
    pub fn ambush_hold(&self, r: &Rules, s: usize) -> f32 {
        match self.bands.iter().find(|b| b.squad == s) {
            Some(b) if b.post == Post::Ambush && matches!(b.state, BandState::Calm | BandState::Suspicious) => r.ai.ambush_kill_m,
            _ => f32::INFINITY,
        }
    }

    /// Every living soldier whose weapon is ready fires at the nearest foe he sees within its range.
    fn aim(&mut self, r: &Rules, inf: &mut Infantry, tank: &Tank, tank_alive: bool, dt: f32) -> Vec<Round> {
        let c = r.combat;
        let sc = &r.ai.sup;
        let routed: Vec<usize> = self.bands.iter().filter(|b| b.routed).map(|b| b.squad).collect();
        let mut rounds = Vec::new();
        for s in 0..inf.squads.len() {
            let side = inf.squads[s].side;
            // the sandbox's still enemies hold their fire
            if self.raiders_still && side == Side::Raider {
                continue;
            }
            // The squad's order (phase 6, slice 2, orders.rs): the raider it was told to fire on, a retreat or a leg
            // without firing, its sector once set, an ambush waiting.
            let q = &inf.squads[s];
            let ours = side == Side::Player;
            let (task, ordered) = (q.task, q.task.foe().filter(|_| ours));
            let set = q.stops.is_empty();
            let sector = q.sector.filter(|_| ours && set);
            let lurk = ours && orders::lurking(q);
            // a role's special narrows what they fire at by themselves (design/orders.md table 3)
            let only = if ours { q.only } else { FireOnly::Any };
            // an ambush of the Horde not yet fighting holds its fire till a foe is ambush_kill close, then all fire
            // (js unitstep.js, iteration 151)
            let hold_m = if ours { f32::INFINITY } else { self.ambush_hold(r, s) };
            // A raider of a band not yet fighting fires only on what his band's counter has seen (design/percezione-
            // informazione.md §3, §15): the counter is what hides a quiet man, not a fixed reach.
            let unseen = |b: &Self, target: TargetId| {
                !ours && b.band_of(s).is_some_and(|k| b.bands[k].state != BandState::Engaged && b.notice_m(k, target) < 100.0)
            };
            for i in 0..inf.squads[s].soldiers.len() {
                // A man of ours on an order of his own (orders::Solo, given him alone from his card): it, not his
                // squad's, says what he fires at.
                let (task, ordered, sector, lurk, only, set, quiet) = match inf.squads[s].soldiers[i].solo.filter(|_| ours) {
                    Some(o) => {
                        let (t, sec, q) = o.fire();
                        (t, None, sec, false, FireOnly::Any, true, q)
                    }
                    None => (task, ordered, sector, lurk, only, set, inf.squads[s].quiet_leg),
                };
                let m = &mut inf.squads[s].soldiers[i];
                // in the tank's bay he does not fire; on a transport's seat he does, worse while it drives; nor does a
                // man who has surrendered
                if !m.on_field() || m.yielded {
                    continue;
                }
                m.cool -= dt;
                m.aim_rest(c, dt);
                // stunned by a flashbang he does not fire (js unitstep.js:71)
                if m.cool > 0.0 || m.stun_t > self.t {
                    continue;
                }
                let Some(w) = r.roles.get(m.role).filter(|w| !w.special) else { continue }; // a trade's weapon: crate::horde::trades
                let (pos, moving) = (m.pos, m.moving() || m.rolling);
                let eye = Vec3::new(pos.x, m.y + c.eye_m, pos.y);
                // the trades' powers on his fire (design/soldati.md §5): the machine gunner's suppression cone (his
                // level 1) and anti-infantry rounds (2), the sniper's .50 rounds (2); ours only
                let job = &inf.squads[s].soldiers[i].job;
                let fx = self.fx.filter(|_| ours);
                let supp = fx.filter(|_| sc.mg_roles.iter().any(|id| *id == w.id) && job.holds(crate::systems::jobs::Power::Suppress));
                let fifty = fx.filter(|_| w.is("sniper") && job.holds(crate::systems::jobs::Power::Fifty));
                let anti_inf = job.holds(crate::systems::jobs::Power::AntiInf);
                // his round on the suppressed sector, aimed at a raider seen there
                let mut cone = false;
                // Falling back, or on a leg told not to fire: no shot (js orderRetreat, unitstep.js leg fire 'none'); nor
                // the sniper sent at a vehicle, his weapon kept for the anti-materiel shot (crate::systems::jobs); the scout
                // watching from the empty building his Ricognizione took him into.
                let keep = ours && matches!(inf.squads[s].soldiers[i].solo, Some(orders::Solo::AntiMat { .. } | orders::Solo::Watch { .. }));
                if ours && (task == Task::Retreat || (quiet && moving) || keep) {
                    continue;
                }
                // Set in a sector, he fires only on who is in it or close (js `inWatch`); covering it (the sniper's
                // special), on his way to his spot too.
                let watching = sector.filter(|_| !moving || only == FireOnly::Sector);
                // The nearest foe in range and in sight; ours weigh a raider called for fire nearer: his squared
                // distance × callfire_k (js unitstep.js targetK).
                let mut best: Option<(f32, Target, Vec3, bool, u8, bool)> = None;
                let mut key = f32::INFINITY;
                for (fs, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side != side && only != FireOnly::Vehicles) {
                    for (fi, f) in q.soldiers.iter().enumerate().filter(|(_, f)| f.on_field() && !f.yielded) {
                        let at = Vec3::new(f.pos.x, f.y + c.eye_m, f.pos.y);
                        let d = f.pos.distance(pos);
                        let k = if side == Side::Player && self.called.contains(&(fs, fi)) { c.callfire_k } else { 1.0 };
                        // covering a sector (the sniper's special) he answers no one out of it, however close
                        let out = watching.is_some_and(|sec| !sec.holds(f.pos) && (d >= r.inf.sector_close_m || only == FireOnly::Sector));
                        // a raider does not see our man of an ambush set beyond ambush_reveal (js unitstep.js:466), nor
                        // one his band has not noticed
                        // nor one in his optical camouflage beyond its reach (design/ratti-nuove-unita.md §2)
                        // (nor do ours see a raider's in his)
                        let hid = self.veiled.contains(&(fs, fi)) || side == Side::Raider && ((d > r.inf.ambush_reveal_m && orders::lurking(q)) || unseen(self, TargetId::Squad(fs)) || self.hides((fs, fi), d));
                        if d <= w.range_m.min(hold_m) && !hid && d * d * k < key && !out && sees(&inf.nav, eye, at) {
                            key = d * d * k;
                            // a rider sits in the open (js unitstep.js:706); a man behind a window is `bld_cover`
                            let cover = if f.afoot() && f.held.is_none() { r.roles.get(f.role).map_or(0, |role| man_cover(&inf.nav, role, f.pos, pos, r.pc)) } else { 0 };
                            best = Some((d, Target::Man(fs, fi), at, f.moving() || f.rolling, cover, false));
                        }
                    }
                }
                if side == Side::Raider && tank_alive && !unseen(self, TargetId::Tank) {
                    let at = Vec3::new(tank.pos.x, tank.y + c.tank_mid_m, tank.pos.y);
                    let d = tank.pos.distance(pos);
                    if d <= w.range_m.min(hold_m) && best.is_none_or(|b| d < b.0) && sees(&inf.nav, eye, at) {
                        best = Some((d, Target::Tank, at, tank.speed.abs() > 0.5, 0, true));
                    }
                }
                if side == Side::Player
                    && let Some((d, id, at, moving)) = self.hull_in_sight(&inf.nav, eye, w.range_m, best.map(|b| b.0))
                    && (only == FireOnly::Any || sector.is_none_or(|sec| sec.holds(at.xz())))
                {
                    best = Some((d, Target::Hull(id), at, moving, 0, true));
                }
                // the raiders fire at our transports too (phase 6, slice 4)
                if side == Side::Raider
                    && let Some((d, h)) = self
                        .carriers
                        .iter()
                        .map(|h| (h.at.xz().distance(pos), h))
                        .filter(|(d, h)| *d <= w.range_m.min(hold_m) && best.is_none_or(|b| *d < b.0) && sees(&inf.nav, eye, h.at))
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                {
                    best = Some((d, Target::Hull(h.id), h.at, h.moving, 0, true));
                }
                // P9 (design/enemy-ai.md §4.3): a raider fires on his band's target when he sees it, the nearest of its
                // men in reach; else on what he sees
                if side == Side::Raider
                    && let Some(focus) = self.band_of(s).and_then(|k| self.bands[k].focus)
                {
                    let reach = w.range_m.min(hold_m);
                    match focus {
                        TargetId::Squad(fs) => {
                            let on = inf.squads.get(fs).into_iter().flat_map(|q| q.soldiers.iter().enumerate()).filter(|(fi, f)| f.on_field() && f.pos.distance(pos) <= reach && !self.hides((fs, *fi), f.pos.distance(pos))).map(|(fi, f)| (fi, f, Vec3::new(f.pos.x, f.y + c.eye_m, f.pos.y))).filter(|x| sees(&inf.nav, eye, x.2)).min_by(|a, b| a.1.pos.distance(pos).total_cmp(&b.1.pos.distance(pos)));
                            if let Some((fi, f, at)) = on {
                                let cover = if f.afoot() && f.held.is_none() { r.roles.get(f.role).map_or(0, |role| man_cover(&inf.nav, role, f.pos, pos, r.pc)) } else { 0 };
                                best = Some((f.pos.distance(pos), Target::Man(fs, fi), at, f.moving() || f.rolling, cover, false));
                            }
                        }
                        TargetId::Tank => {
                            let at = Vec3::new(tank.pos.x, tank.y + c.tank_mid_m, tank.pos.y);
                            let d = tank.pos.distance(pos);
                            if tank_alive && d <= reach && sees(&inf.nav, eye, at) {
                                best = Some((d, Target::Tank, at, tank.speed.abs() > 0.5, 0, true));
                            }
                        }
                    }
                }
                // The raider ordered: him first, in reach and seen, whatever the posture says (js `orderAttack`,
                // `orderSuppress`); suppressed and out of sight, a blind round on where he is.
                let mut told = false;
                if let Some((fs, fi)) = ordered
                    && let Some((fp, fy, fmoving)) =
                        inf.squads.get(fs).and_then(|q| q.soldiers.get(fi)).filter(|f| f.alive() && f.pos.distance(pos) <= w.range_m && !self.veiled.contains(&(fs, fi))).map(|f| (f.pos, f.y, f.moving()))
                {
                    let at = Vec3::new(fp.x, fy + c.eye_m, fp.y);
                    if sees(&inf.nav, eye, at) {
                        let held = inf.squads[fs].soldiers[fi].held.is_some();
                        let cover = if held { 0 } else { r.roles.get(inf.squads[fs].soldiers[fi].role).map_or(0, |role| man_cover(&inf.nav, role, fp, pos, r.pc)) };
                        best = Some((fp.distance(pos), Target::Man(fs, fi), at, fmoving, cover, false));
                        told = true;
                    } else if matches!(task, Task::Suppress { .. }) {
                        // he fires once his weapon is on where the man was and raised (Soldier::take_aim)
                        if !inf.squads[s].soldiers[i].take_aim(fp, c, dt) {
                            continue;
                        }
                        let j = self.roll();
                        inf.squads[s].soldiers[i].cool = w.rate_s * (1.0 + c.rate_jitter * (2.0 * j - 1.0)) * (1.0 - inf.squads[s].soldiers[i].job.rate_b);
                        let sup = if sc.mg_roles.contains(&w.id) { sc.mg } else { sc.rifle };
                        rounds.push(Round { side, by: (s, i), from: eye, target: Target::Area, to: Vec3::new(fp.x, fy + 0.3, fp.y), hit: false, damage: 0.0, sup, exact: false });
                        self.fired.insert((s, i), self.t);
                        continue;
                    }
                }
                // Set on a suppressed sector (js sectors.js `areaFireStep`, ui-comandi.md row 19): the raider nearest the
                // arrow's tip within `area_r_m` is the target, seen or not; with nobody there a blind round round the
                // tip. Only once there, standing, the tip within reach.
                // on foot (`Task::Area`), or from the windows of the building it holds (`Squad::area`)
                let area = match task {
                    Task::Area { tip } => Some(tip),
                    Task::Garrisoned { .. } if inf.squads[s].soldiers[i].held.is_some() => inf.squads[s].area,
                    _ => None,
                };
                if let Some(tip) = area
                    && ours
                    && set
                    && !moving
                    && pos.distance(tip) <= w.range_m
                {
                    let rr = r.ai.doctrine.area_r_m;
                    // the suppression cone: the raiders in his sector (round the tip from a window) lose heart, down
                    // to `supp_morale` of theirs, `anti_inf_morale` with his anti-infantry rounds
                    if let Some(fx) = supp {
                        let k = if anti_inf { fx.anti_inf_morale } else { fx.supp_morale };
                        for q in inf.squads.iter_mut().filter(|q| q.side != side) {
                            for f in q.soldiers.iter_mut().filter(|f| f.alive() && f.on_field() && f.morale_max > 0.0) {
                                if sector.map_or(f.pos.distance(tip) <= rr, |sec| sec.holds(f.pos)) {
                                    f.morale = f.morale.min(f.morale_max * k);
                                }
                            }
                        }
                    }
                    let foe = inf
                        .squads
                        .iter()
                        .enumerate()
                        .filter(|(_, q)| q.side != side)
                        .flat_map(|(fs, q)| q.soldiers.iter().enumerate().filter(|(_, f)| f.on_field() && f.afoot() && !f.yielded).map(move |(fi, f)| (fs, fi, f.pos, f.y, f.moving())))
                        .filter(|f| f.2.distance(tip) <= rr)
                        .min_by(|a, b| a.2.distance(tip).total_cmp(&b.2.distance(tip)));
                    let seen = foe.map(|(fs, fi, fp, fy, fm)| (fs, fi, fp, fm, Vec3::new(fp.x, fy + c.eye_m, fp.y))).filter(|f| sees(&inf.nav, eye, f.4));
                    if let Some((fs, fi, fp, fm, at)) = seen {
                        let cover = r.roles.get(inf.squads[fs].soldiers[fi].role).map_or(0, |role| man_cover(&inf.nav, role, fp, pos, r.pc));
                        best = Some((fp.distance(pos), Target::Man(fs, fi), at, fm, cover, false));
                        told = true;
                        cone = true;
                    } else {
                        let d = &r.ai.doctrine;
                        let centre = foe.map_or(tip, |f| f.2);
                        if !inf.squads[s].soldiers[i].take_aim(centre, c, dt) {
                            continue;
                        }
                        let (j, k1, k2) = (self.roll(), self.roll(), self.roll());
                        let spread = rr * 1.2;
                        let to = centre + Vec2::new((k1 - 0.5) * spread, (k2 - 0.5) * spread);
                        let y = inf.nav.cell_at(to).map_or(eye.y - c.eye_m, |q| inf.nav.top[q.x as usize + inf.nav.n[0] * q.y as usize]) + 0.3;
                        inf.squads[s].soldiers[i].cool = w.rate_s * (d.blind_k[0] + (d.blind_k[1] - d.blind_k[0]) * j) * (1.0 - inf.squads[s].soldiers[i].job.rate_b);
                        let sup = if sc.mg_roles.iter().any(|id| *id == w.id) { sc.mg } else { sc.rifle };
                        rounds.push(Round { side, by: (s, i), from: eye, target: Target::Area, to: Vec3::new(to.x, y, to.y), hit: false, damage: 0.0, sup, exact: false });
                        self.fired.insert((s, i), self.t);
                        continue;
                    }
                }
                let Some((d, target, at, t_moving, cover, vehicle)) = best else {
                    // Nobody seen: a man of a fire base fires blind on the area it fixes (§7.2).
                    if side == Side::Raider && let Some(to) = self.blind_at(r, inf, s, i, w.range_m) {
                        if !inf.squads[s].soldiers[i].take_aim(to, c, dt) {
                            continue;
                        }
                        let (j, k1, k2) = (self.roll(), self.roll(), self.roll());
                        let d = &r.ai.doctrine;
                        let spread = d.area_r_m * 1.2;
                        let at = to + Vec2::new((k1 - 0.5) * spread, (k2 - 0.5) * spread);
                        let y = inf.nav.cell_at(at).map_or(eye.y - c.eye_m, |q| inf.nav.top[q.x as usize + inf.nav.n[0] * q.y as usize]) + 0.3;
                        inf.squads[s].soldiers[i].cool = w.rate_s * (d.blind_k[0] + (d.blind_k[1] - d.blind_k[0]) * j) * (1.0 - inf.squads[s].soldiers[i].job.rate_b);
                        let sup = if sc.mg_roles.iter().any(|id| *id == w.id) { sc.mg } else { sc.rifle };
                        self.blind_shots += 1;
                        if let Some(b) = self.band_of(s) {
                            self.bands[b].fan = Some((to, self.t));
                        }
                        rounds.push(Round { side, by: (s, i), from: eye, target: Target::Area, to: Vec3::new(at.x, y, at.y), hit: false, damage: 0.0, sup, exact: false });
                    }
                    continue;
                };
                // the .50 rounds: light cover as none; the railgun: every cover (design/ratti-nuove-unita.md §2)
                let covered = cover;
                let cover = if fifty.is_some_and(|fx| cover <= fx.fifty_cover) { 0 } else { cover_seen(w, cover) };
                // Suppressed he aims worse, shaken worse still; pinned he fires only close; in rout not at all.
                let (lvl, shaken) = (sc.level(inf.squads[s].soldiers[i].sup), inf.squads[s].soldiers[i].morale < r.ai.morale.shaken && inf.squads[s].soldiers[i].morale_max > 0.0);
                if (lvl == SupLevel::Pinned && d > sc.pin_fire_m) || routed.contains(&s) {
                    continue;
                }
                // Ours open fire as their posture's rules say (js unitstep.js:66-68, squads.js ROES): Non sparare
                // never on its own, Prudente only within posture_memory of a hit taken.
                let posture = inf.squads[s].posture;
                let hit = |within: f32| self.attacked.get(&s).is_some_and(|&t| self.t - t < within);
                if side == Side::Player && !told {
                    match posture.roe() {
                        Roe::Hold => continue,
                        Roe::Return if !hit(r.inf.posture_memory_s) => continue,
                        _ => {}
                    }
                }
                // An ambush holds its fire till a foe is within ambush_trigger of its reach or one of its men is hit,
                // then springs, all together (js unitstep.js lurking, `springAmbush`).
                if lurk {
                    if d > w.range_m * r.inf.ambush_trigger && !hit(1.0) {
                        continue;
                    }
                    if let Task::Ambush { set, sprung: None } = inf.squads[s].task {
                        inf.squads[s].task = Task::Ambush { set, sprung: Some(self.t) };
                        let who = inf.squads[s].name.clone();
                        self.say(&who, "Fuoco! Imboscata!");
                    }
                }
                // a level's better aim (js unitstep.js:701, `rankK(e, 'rank_acc')`, at most 0.97)
                let acc_b = inf.squads[s].soldiers[i].job.acc_b;
                let acc = if acc_b > 0.0 { (w.acc * (1.0 + acc_b)).min(0.97) } else { w.acc };
                // S2: from above he aims better and fires over low cover
                let dh = eye.y - at.y;
                let mut p = (hit_chance(c, acc, d, w.range_m, moving, t_moving, plunge(c, dh, cover), vehicle) * high_aim(c, dh)).min(1.0);
                // the APC's Veicolo di Comando: one of our men near it is at least as covered as its guard (hull_ability.rs)
                if side == Side::Raider && matches!(target, Target::Man(..)) {
                    p *= self.hull_aid.guard_cover(at.xz(), cover_k(c, plunge(c, dh, cover)));
                }
                // a scoped weapon close in: × the distance over its `near_m` (the sniper's weakness, design/
                // bilanciamento.md R11-R12)
                if w.near_m > 0.0 && d < w.near_m {
                    p *= d / w.near_m;
                }
                // D4: in a sandstorm a far shot hits less often
                if d > self.aim_near_m {
                    p *= self.aim_k;
                }
                // at a window, braced; a man behind a window is a small target (js unitstep.js:697, 700)
                if inf.squads[s].soldiers[i].held.is_some() {
                    p *= r.inf.garrison.acc;
                }
                if let Target::Man(fs, fi) = target
                    && inf.squads[fs].soldiers[fi].held.is_some()
                    && !w.cover_free
                {
                    p *= r.inf.garrison.cover;
                }
                if side == Side::Player && moving && inf.squads[s].pace == Pace::Run {
                    p *= r.inf.run_acc; // running, a worse aim (js unitstep.js:704)
                }
                if watching.is_some() {
                    p *= r.inf.watch_acc; // set in his sector, waiting (js `watch_acc`)
                }
                if let Task::Ambush { sprung: Some(t0), .. } = inf.squads[s].task
                    && ours
                    && self.t - t0 < r.inf.ambush_bonus_s
                {
                    p = (p * r.inf.ambush_bonus).min(MAX_AIM); // the ambush's first volleys (js `ambush_bonus`, 4 s)
                }
                if lvl > SupLevel::Normal {
                    p *= sc.aim_k;
                }
                if shaken {
                    p *= r.ai.morale.shaken_aim;
                }
                // the suppression cone: a steady fire on the sector, not an aimed one
                if cone && let Some(fx) = supp {
                    p *= fx.supp_acc;
                }
                // the aim (the director, 2026-12-19, «A»): his weapon turned on him and raised first, then the shot
                if !inf.squads[s].soldiers[i].take_aim(at.xz(), c, dt) {
                    continue;
                }
                let (k, j) = (self.roll(), self.roll());
                inf.squads[s].soldiers[i].cool = w.rate_s * (1.0 + c.rate_jitter * (2.0 * j - 1.0)) * (1.0 - inf.squads[s].soldiers[i].job.rate_b);
                let sup = if sc.mg_roles.iter().any(|id| *id == w.id) { sc.mg } else { sc.rifle };
                // the bullet flies (B4): aimed at him on a good roll, off him by a metre or two on a bad one, it stops
                // on the first wall, man of the other side, hull or tank in its way
                // a man is aimed at his body as he is, standing or crouched: at his eyes a good roll passed over a
                // crouched man's head (design/bilanciamento.md); the low cover at his feet does not stop it, the roll
                // weighed it
                // a .50 round chips the cover the man is behind, hit or not
                if fifty.is_some()
                    && covered > 0
                    && let Target::Man(fs, fi) = target
                {
                    self.chips.push((inf.squads[fs].soldiers[fi].pos, pos));
                }
                let (at, pass) = match target {
                    Target::Man(fs, fi) => {
                        let f = &inf.squads[fs].soldiers[fi];
                        let h = r.inf.body_h_m * if f.crouch { r.inf.crouch_k } else { 1.0 };
                        (Vec3::new(at.x, f.y + h * c.aim_body_k, at.z), Some((f.pos, f.y + c.eye_m)))
                    }
                    _ => (at, None),
                };
                let off = if k < p {
                    Vec3::ZERO
                } else {
                    let (a, b) = (self.roll() * 2.0 - 1.0, self.roll() - 0.5);
                    let along = (at - eye).normalize_or_zero();
                    let across = Vec3::new(along.z, 0.0, -along.x).normalize_or_zero();
                    across * a.signum() * (0.7 + a.abs() * 1.3) + Vec3::Y * b * 1.2
                };
                let dir = (at + off - eye).normalize_or_zero();
                let tank_body = (side == Side::Raider && tank_alive).then_some((tank.pos, tank.y));
                // ours strike the Horde's hulls, theirs our transports
                let hulls: &[HullMark] = if side == Side::Player { &self.hulls } else { &self.carriers };
                let fly = Flight { spare: Some(side), through: Some(at), tank: tank_body, max_m: eye.distance(at) + c.bullet_past_m, pass, laid: None };
                let (target, to, hit) = match bullet_flight(c, r.inf, inf, hulls, &fly, eye, dir) {
                    CoaxHit::Man(fs, fi, q) => (Target::Man(fs, fi), q, true),
                    CoaxHit::Hull(id, q) => (Target::Hull(id), q, true),
                    CoaxHit::Tank(q) => (Target::Tank, q, true),
                    CoaxHit::Wall(q) => {
                        // a plasma bolt eats a ball of the wall it struck (design/ratti-nuove-unita.md §2)
                        if w.dig_m > 0.0 {
                            self.digs.push((q, w.dig_m));
                        }
                        (target, q, false)
                    }
                    CoaxHit::Nothing(q) => (target, q, false),
                };
                // a wound is not always the same wound: ± dmg_spread of the weapon's damage on a man, so a level's
                // extra health counts in shares, not only in whole rounds (design/bilanciamento.md, U3-U6)
                let damage = if hit && matches!(target, Target::Man(..)) { w.damage * (1.0 + c.dmg_spread * (2.0 * self.roll() - 1.0)) } else { w.damage };
                rounds.push(Round { side, by: (s, i), from: eye, target, to, hit, damage, sup, exact: true });
                // who fired, ours or a raider: seen at once by the other side (design/percezione-informazione.md §2.3,
                // §3.2)
                self.fired.insert((s, i), self.t);
                if side == Side::Player {
                    // the shot is heard (design/percezione-informazione.md §2.4); a sniper's only as a direction (§5)
                    let at = inf.squads[s].soldiers[i].pos;
                    self.hear(if w.is("sniper") { NoiseKind::Sniper } else { NoiseKind::Rifle }, at);
                }
            }
        }
        rounds
    }

    /// The raider the gunner would fire the coax at on his own (js loadout.js `coaxTarget`): alive, out in the open,
    /// within the coax's range and at least 3 m off, within `deg` degrees of the gun's line, with a clear line from
    /// the coax; the one nearest the line first. His chest, metres.
    pub fn coax_target(&self, r: &Rules, inf: &Infantry, tank: &Tank, deg: f32) -> Option<Vec3> {
        let c = r.combat;
        let from = self.coax_from.unwrap_or(Vec3::new(tank.pos.x, tank.y + c.tank_mid_m, tank.pos.y));
        let lim = deg.to_radians();
        let mut best: Option<(f32, Vec3)> = None;
        let raiders = inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider).flat_map(|(s, q)| q.soldiers.iter().enumerate().map(move |(i, m)| ((s, i), m)));
        for (_, m) in raiders.filter(|(k, m)| m.alive() && !m.inside() && !m.yielded && !self.veiled.contains(k)) {
            let off = m.pos - tank.pos;
            let d = off.length();
            if !(3.0..=c.coax_range_m).contains(&d) {
                continue;
            }
            let a = super::tank::ang_diff(tank.turret_yaw, off.x.atan2(off.y)).abs();
            let to = Vec3::new(m.pos.x, m.y + c.eye_m, m.pos.y);
            let score = a * 20.0 + d;
            if a <= lim && best.is_none_or(|b| score < b.0) && sees(&inf.nav, from, to) {
                best = Some((score, to));
            }
        }
        best.map(|b| b.1)
    }

    /// The coax's heat each step (js/loadout.js `tankSystems`): it cools once it has rested, and a locked coax
    /// fires again when cooled to `mg_unjam`.
    fn coax_rest(&mut self, c: &CombatCfg, dt: f32) {
        self.coax_idle += dt;
        if self.coax_idle > c.mg_cool_wait || self.coax_jam {
            self.coax_heat = (self.coax_heat - dt * c.mg_cool * self.coax_cool_k).max(0.0);
        }
        if self.coax_jam && self.coax_heat <= c.mg_unjam {
            self.coax_jam = false;
        }
    }

    /// A round heats the coax by its share of `mg_heat_time`; full heat locks it.
    fn coax_shot(&mut self, c: &CombatCfg) {
        self.coax_idle = 0.0;
        self.coax_heat = (self.coax_heat + c.coax_rate_s / (c.mg_heat_time * self.coax_bear).max(1e-3)).min(1.0);
        if self.coax_heat >= 1.0 {
            self.coax_jam = true;
        }
    }

    /// The coax (production/piano-correzioni-collaudo.md B3): a round every `coax_rate_s` from its muzzle beside the
    /// gun, **along the gun's line** (it is coaxial: where the turret points, at the distance of `at`), scattered in
    /// its cone; the round flies and stops on the first wall, man (of either side) or hull it meets; past its useful
    /// range its damage falls, at `coax_max_m` it drops unseen. Each round heats it; full heat locks it till it cools.
    fn coax(&mut self, r: &Rules, inf: &Infantry, tank: &Tank, at: Option<Vec3>, dt: f32, rounds: &mut Vec<Round>) {
        let c = r.combat;
        self.coax_cool -= dt;
        self.coax_rest(c, dt);
        let Some(at) = at else { return };
        if self.coax_cool > 0.0 {
            return;
        }
        if self.coax_jam {
            if self.t - self.coax_said > 4.0 {
                self.coax_said = self.t;
                self.say("Equipaggio", "Coassiale surriscaldata! Lasciala raffreddare.");
            }
            return;
        }
        // the step's remainder kept (a step at most): a round every coax_rate_s on average, not rounded up to whole
        // fixed steps (at 1/64 s, 0.09 s was fired as 0.094 and levels 2 and 3 as one rate)
        self.coax_cool = c.coax_rate_s + self.coax_cool.max(-dt);
        let hot = 1.0 + self.coax_heat * c.mg_heat_spread;
        self.coax_shot(c);
        self.hear(NoiseKind::Mg, tank.pos);
        let from = self.coax_from.unwrap_or(Vec3::new(tank.pos.x, tank.y + c.tank_mid_m, tank.pos.y));
        let cone = c.coax_spread_mrad * 0.001 * hot * if tank.speed.abs() > 0.5 { c.coax_move_k } else { 1.0 };
        let dir = coax_dir(from, tank.pivot(), at, tank.turret_yaw, cone, (self.roll(), self.roll(), self.roll(), self.roll()));
        let range = |p: Vec3| {
            let d = (p - from).length();
            if d <= c.coax_range_m { 1.0 } else { 1.0 - 0.5 * ((d - c.coax_range_m) / (c.coax_max_m - c.coax_range_m).max(1.0)).min(1.0) }
        };
        match player_flight(c, r.inf, inf, &self.hulls, &self.bodies, Some(at), from, dir) {
            CoaxHit::Man(s, i, p) => {
                rounds.push(Round { side: Side::Player, by: COAX_BY, from, target: Target::Man(s, i), to: p, hit: true, damage: c.coax_damage * range(p), sup: r.ai.sup.mg, exact: true });
            }
            CoaxHit::Hull(id, p) => {
                rounds.push(Round { side: Side::Player, by: COAX_BY, from, target: Target::Hull(id), to: p, hit: true, damage: c.coax_damage * range(p), sup: r.ai.sup.mg, exact: true });
            }
            CoaxHit::Wall(p) | CoaxHit::Nothing(p) | CoaxHit::Tank(p) => {
                self.shots += 1;
                self.tracers.push(Tracer { from, to: p, side: Side::Player, by: COAX_BY, age: 0.0 });
            }
        }
    }

    /// A round lands: the tracer, and the damage if it hit.
    fn land(&mut self, r: &Rules, inf: &mut Infantry, tank: &Tank, round: Round) {
        let c = r.combat;
        self.shots += 1;
        let miss = |k: f32| Vec3::new((k - 0.5) * 3.0, (k - 0.5) * 1.2, (0.5 - k) * 3.0);
        let k = self.roll();
        let end = if round.hit || round.exact { round.to } else { round.to + miss(k) };
        // the pulse shield: fired from outside, it stops on the skin, hurting and pinning nobody
        let stop = self.all_domes().find_map(|d| d.entry(round.from, end));
        if let Some(p) = stop {
            self.tracers.push(Tracer { from: round.from, to: p, side: round.side, by: round.by, age: 0.0 });
            self.dome_stops.push(p);
            self.dome_hits += 1;
            return;
        }
        self.tracers.push(Tracer { from: round.from, to: end, side: round.side, by: round.by, age: 0.0 });
        // Hit or not, it suppresses whoever it passes near (§7.1): where it passed nearest the man it was fired at
        if let Target::Man(s, i) = round.target {
            let side = inf.squads[s].side;
            let near = inf.squads[s].soldiers.get(i).map_or(end, |m| {
                let p = Vec3::new(m.pos.x, m.y + 1.0, m.pos.y);
                let (a, ab) = (round.from, end - round.from);
                a + ab * ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0)
            });
            self.suppress(r.ai, inf, side, near.xz(), round.sup, r.ai.sup.near_m, false);
        }
        if round.target == Target::Area {
            let foe = if round.side == Side::Raider { Side::Player } else { Side::Raider };
            self.suppress(r.ai, inf, foe, end.xz(), round.sup, r.ai.doctrine.area_r_m, false);
        }
        if !round.hit {
            return;
        }
        self.hits += 1;
        if round.side == Side::Raider
            && let Some(b) = self.band_of(round.by.0)
            && self.bands[b].plan.as_ref().is_some_and(|p| p.man.contains(&round.by.1) && (p.arrived.contains(&round.by.1) || p.phase == Phase::Finish))
        {
            self.flank_hits += 1;
            self.flank_hit_t.get_or_insert(self.t);
        }
        match round.target {
            Target::Area => {}
            Target::Hull(id) => {
                let hit = HullHit { id, from: round.from, to: round.to, damage: round.damage };
                // our heavy small arms (the plasma, the railgun): through more armour, harder on hulls (design/
                // ratti-nuove-unita.md §2)
                let heavy = heavy_arm(r, inf, round.by);
                match heavy {
                    Some(w) => self.hull_bolts.push((HullHit { damage: round.damage * w.hull_k, ..hit }, w.pen_mm, w.cal_mm)),
                    None => self.hull_hits.push(hit),
                }
            }
            Target::Tank => {
                if self.tank_hp > 0.0 {
                    // a bullet on our plates: the one simple model (production/piano-armi.md step B)
                    let ar = armour::ArmRules { graze: c.arm_graze, ..Default::default() };
                    // (the hostile specialists' heavy small arms by their own penetration, never more of our whole tank in
                    // a round than `man_shot_max_k`: the coordinator, 2026-12-24)
                    let pen = heavy_arm(r, inf, round.by).map_or(c.pen_bullet, |w| w.pen_mm.max(c.pen_bullet));
                    let k = own_take(c, &ar, tank.pos, tank.heading, round.from.xz(), armour::DType::Bullet, pen);
                    let lost = self.hurt_tank((round.damage * k).min(self.tank_max * c.man_shot_max_k));
                    self.hit_tank_from(round.from.xz(), lost);
                }
            }
            Target::Man(s, i) => {
                let Some(m) = inf.squads.get_mut(s).and_then(|q| q.soldiers.get_mut(i)) else { return };
                if !m.on_field() {
                    return;
                }
                // the walls round a man inside take part of a bullet (js combat.js dmgTo, `bld_taken`)
                m.hp -= round.damage * if m.held.is_some() { r.inf.garrison.taken } else { 1.0 };
                let max_hp = m.max_hp;
                m.morale -= r.ai.morale.hit * (round.damage / m.max_hp.max(1.0));
                m.calm = 0.0;
                let mut dead = !m.alive();
                // one of ours who would fall with a medic close by may be saved (js `medicSave`)
                if dead
                    && inf.squads[s].side == Side::Player
                    && let Some(rule) = self.medic
                {
                    let roll = self.roll();
                    if let Some(by) = crate::systems::jobs::medic_save(inf, (s, i), &rule, roll) {
                        self.saves.push((by, (s, i)));
                        dead = false;
                    }
                }
                let Some(m) = inf.squads.get_mut(s).and_then(|q| q.soldiers.get_mut(i)) else { return };
                if dead {
                    m.path.clear();
                    m.crouch = false;
                    self.fallen(r.ai, inf, s, i);
                }
                let side = inf.squads[s].side;
                // nothing is learnt from a wave's man (§4.3)
                if side == Side::Raider && round.side == Side::Player && !inf.squads[s].soldiers[i].hunter {
                    self.xp.push(XpHit { by: round.by, foe_hp: max_hp, kill: dead });
                }
                match side {
                    Side::Raider => {
                        if dead {
                            self.kills += 1;
                        }
                        // F3 (design/percezione-informazione.md §6.3): the band knows where the shot came from only when it
                        // has seen the one who fired (its counter on him at 100); else it guesses the direction, off by
                        // up to `hit_err_m`, not seen
                        if let Some(b) = self.band_of(s).filter(|_| round.by != FACTION_BY) {
                            let t = self.t;
                            let shooter = if round.by == COAX_BY {
                                Some(TargetId::Tank)
                            } else {
                                inf.squads.get(round.by.0).filter(|q| q.side == Side::Player).map(|_| TargetId::Squad(round.by.0))
                            };
                            // a sniper of ours (§5, P8): only the direction he fired from, off by up to
                            // sniper_dir_err_deg, never where he is
                            let sniper = round.by != COAX_BY
                                && inf.squads.get(round.by.0).filter(|q| q.side == Side::Player).and_then(|q| q.soldiers.get(round.by.1)).and_then(|m| r.roles.get(m.role)).is_some_and(|d| d.is("sniper"));
                            let me = inf.squads[s].soldiers.get(i).map_or(end.xz(), |m| m.pos);
                            let c = if shooter.is_some_and(|w| self.notice_m(b, w) >= 100.0) {
                                Contact { at: round.from.xz(), err_m: 0.0, t, seen: true, why: Why::Seen }
                            } else if sniper {
                                self.bearing(&r.ai.perception, me, round.from.xz())
                            } else {
                                let e = r.ai.perception.hit_err_m;
                                Contact { at: round.from.xz() + self.scatter(e), err_m: e, t, seen: false, why: Why::Hit }
                            };
                            self.sense(r.ai, b, c);
                        }
                    }
                    Side::Player => {
                        if dead {
                            self.losses += 1;
                        }
                        if round.side == Side::Raider {
                            self.attacked.insert(s, self.t);
                        }
                    }
                }
            }
        }
    }

    /// The tank above `crush_speed` runs over the raiders under its hull's box.
    fn crush(&mut self, r: &Rules, inf: &mut Infantry, tank: &Tank) {
        let c = r.combat;
        if tank.speed.abs() <= c.crush_speed {
            return;
        }
        let (sn, cs) = tank.heading.sin_cos();
        let hw = r.tank.half_width_m + c.crush_pad_m;
        let hl = r.tank.half_length_m + c.crush_pad_m;
        for q in inf.squads.iter_mut().filter(|q| q.side == Side::Raider) {
            for m in q.soldiers.iter_mut().filter(|m| m.alive()) {
                let d = m.pos - tank.pos;
                // Across and along the hull (along +heading).
                let across = d.x * cs - d.y * sn;
                let along = d.x * sn + d.y * cs;
                if across.abs() < hw && along.abs() < hl {
                    m.hp = 0.0;
                    m.fell = Fell::Crushed;
                    m.path.clear();
                    self.kills += 1;
                    self.crushed += 1;
                }
            }
        }
    }
}

/// One of the Horde's vehicles as the player's fire sees it (P15, set by `crate::horde` each frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HullMark {
    /// Its id.
    pub id: u32,
    /// The point aimed at: the middle of its hull, metres.
    pub at: Vec3,
    /// Whether it drives.
    pub moving: bool,
}

/// A round of the player's side that hit a vehicle: for `crate::horde` to take off its plates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HullHit {
    /// The vehicle's id.
    pub id: u32,
    /// From the muzzle to the point aimed at, metres.
    pub from: Vec3,
    /// See `from`.
    pub to: Vec3,
    /// The round's damage before the plates.
    pub damage: f32,
}

/// The cover a round of weapon `w` meets where its target has `cover` (0 none, 1 light, 2 heavy): none for one that
/// no cover stops (the railgun, design/ratti-nuove-unita.md §2), else the cover.
pub fn cover_seen(w: &RoleDef, cover: u8) -> u8 {
    if w.cover_free { 0 } else { cover }
}

/// The weapon of the man `by` (his squad and his place in it) when it is a heavy one, through armour a bullet does not
/// pass or harder on hulls (the plasma, the railgun: design/ratti-nuove-unita.md §2).
fn heavy_arm<'a>(r: &Rules<'a>, inf: &Infantry, by: (usize, usize)) -> Option<&'a RoleDef> {
    let m = inf.squads.get(by.0)?.soldiers.get(by.1)?;
    r.roles.get(m.role).filter(|w| w.pen_mm > 0.0 || w.hull_k != 1.0)
}

impl Battle {
    /// Whether our man `man`, `d` metres from a foe's eye, is hidden from him by his optical camouflage
    /// ([`Battle::cloaked`]).
    pub fn hides(&self, man: (usize, usize), d: f32) -> bool {
        self.cloaked.get(&man).is_some_and(|&m| d > m)
    }

    /// The men in their optical camouflage this step ([`Battle::cloaked`]), of either side: on the field, of a role with
    /// one, not fired within its `cloak_s` (design/ratti-nuove-unita.md §2); and the raiders' among them no eye of ours
    /// sees ([`Battle::veiled`]).
    fn cloak_step(&mut self, r: &Rules, inf: &Infantry, tank: &Tank, tank_alive: bool) {
        self.cloaked.clear();
        self.veiled.clear();
        for (s, q) in inf.squads.iter().enumerate() {
            // one who gave himself up hides no more (a proposal, design/ratti-nuove-unita.md §2)
            for (i, m) in q.soldiers.iter().enumerate().filter(|(_, m)| m.on_field() && !m.yielded) {
                let Some(w) = r.roles.get(m.role).filter(|w| w.cloak_k < 1.0) else { continue };
                if w.cloaked(self.fired.get(&(s, i)).map(|&t| self.t - t)) {
                    self.cloaked.insert((s, i), r.ai.sight_m * w.cloak_k);
                    if q.side == Side::Raider && !seen_by_player(r, inf, tank, tank_alive, &self.eyes, m.pos, m.y, true) {
                        self.veiled.insert((s, i));
                    }
                }
            }
        }
    }

    /// The nearest vehicle within `range` of a man's `eye` with a clear line to it, if nearer than `nearer` (the foe he
    /// has): distance, id, the point aimed at, whether it drives.
    fn hull_in_sight(&self, nav: &NavGrid, eye: Vec3, range: f32, nearer: Option<f32>) -> Option<(f32, u32, Vec3, bool)> {
        self.hulls
            .iter()
            .map(|h| (h.at.xz().distance(eye.xz()), h))
            .filter(|(d, _)| *d <= range && nearer.is_none_or(|n| *d < n))
            .filter(|(_, h)| sees(nav, eye, h.at))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(d, h)| (d, h.id, h.at, h.moving))
    }
}

/// What a coax round met (production/piano-correzioni-collaudo.md B3): a man (squad, index), a hull (its id), a wall
/// or the ground, or nothing within its flight; and where, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CoaxHit {
    /// A man's body.
    Man(usize, usize, Vec3),
    /// A vehicle's hull.
    Hull(u32, Vec3),
    /// A wall, a roof or the ground.
    Wall(Vec3),
    /// Nothing: where it ends, at its longest flight.
    Nothing(Vec3),
    /// Our tank's hull.
    Tank(Vec3),
}

/// How a bullet flies (B4): the side whose men it passes, the point it was aimed through (the walls of the building
/// there, and of the one it leaves, do not stop it: a man at a window fires out and is fired at), our tank's body if
/// it can strike it (where it stands, its ground), how far it flies, metres, and the low cover it passes: within
/// `cover_pass_m` of the man it was aimed at (`.0`), a top lower than `.1` does not stop it (his cover was weighed by
/// the hit roll; design/bilanciamento.md, the cover defect).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    /// See the type.
    pub spare: Option<Side>,
    /// See the type.
    pub through: Option<Vec3>,
    /// See the type.
    pub tank: Option<(Vec2, f32)>,
    /// See the type.
    pub max_m: f32,
    /// See the type.
    pub pass: Option<(Vec2, f32)>,
    /// The point the player's coax is laid at: a step of the ground on the way up to it does not stop the round
    /// ([`crate::systems::gunnery::grazes`]).
    pub laid: Option<Vec3>,
}

/// A bullet's flight from `from` along `dir` (pure over the soldiers' grid): the first wall or ground (a cell's top
/// over it), man's body, hull or our tank it meets, out to `fly.max_m` (B3-B4).
pub fn bullet_flight(c: &CombatCfg, ic: &InfantryCfg, inf: &Infantry, hulls: &[HullMark], fly: &Flight, from: Vec3, dir: Vec3) -> CoaxHit {
    let nav = &inf.nav;
    let step = (nav.cell_m * 0.25).max(0.1);
    let n = (fly.max_m / step).ceil() as i32;
    let home = nav.cell_at(from.xz()).map_or(0, |q| nav.bld_at(q));
    let there = fly.through.and_then(|p| nav.cell_at(p.xz())).map_or(0, |q| nav.bld_at(q));
    for k in 1..=n {
        let p = from + dir * (k as f32 * step);
        let Some(cell) = nav.cell_at(p.xz()) else { return CoaxHit::Nothing(p) };
        let b = nav.bld_at(cell);
        let passes = b != 0 && (b == home || b == there);
        let top = nav.top[cell.x as usize + nav.n[0] * cell.y as usize];
        let low = fly.pass.is_some_and(|(at, below)| top < below && at.distance_squared(p.xz()) <= c.cover_pass_m * c.cover_pass_m);
        // clear of the shooter first
        let step_up = fly.laid.is_some_and(|at| crate::systems::gunnery::grazes(top, from, at, p));
        if k as f32 * step > 1.0 && !passes && !low && !step_up && top > p.y {
            return CoaxHit::Wall(p);
        }
        if k as f32 * step > 0.6
            && let Some((s, i)) = inf.struck_at_but(p, ic, fly.spare)
        {
            return CoaxHit::Man(s, i, p);
        }
        if let Some(h) = hulls.iter().find(|h| h.at.xz().distance_squared(p.xz()) < c.coax_hull_r_m * c.coax_hull_r_m && (p.y - h.at.y).abs() < 1.2) {
            return CoaxHit::Hull(h.id, p);
        }
        if let Some((tp, ty)) = fly.tank
            && tp.distance_squared(p.xz()) < c.tank_body_r_m * c.tank_body_r_m
            && p.y >= ty
            && p.y <= ty + c.tank_mid_m * 1.6
        {
            return CoaxHit::Tank(p);
        }
    }
    CoaxHit::Nothing(from + dir * fly.max_m)
}

/// The direction a coax round leaves its muzzle `from` (pure): to the point on the gun's line (`turret_yaw` from the
/// turret's ring `pivot`) at `at`'s distance and height, the coax laid on the gun's aim; scattered round that point
/// within its cone (`cone`, radians: the half-width across, wider on the move and hot; [`COAX_RANGE_SCATTER`] of it
/// along the range). `rolls` are four uniform draws 0-1 (two each way, a
/// triangle's spread).
///
/// ```
/// use bevy::math::{Vec2, Vec3};
/// use rustline::systems::combat::coax_dir;
/// // the mouse 30 m east, the turret still pointing north (+z): the round goes north, 30 m out
/// let d = coax_dir(Vec3::new(0.0, 2.0, 0.0), Vec2::ZERO, Vec3::new(30.0, 2.0, 0.0), 0.0, 0.0, (0.5, 0.5, 0.5, 0.5));
/// assert!(d.z > 0.99 && d.x.abs() < 1e-3);
/// // the muzzle 0.4 m right of the ring, the turret on the mouse 30 m north: the round meets the gun's line there
/// let d = coax_dir(Vec3::new(0.4, 2.0, 1.5), Vec2::ZERO, Vec3::new(0.0, 0.0, 30.0), 0.0, 0.0, (0.5, 0.5, 0.5, 0.5));
/// let at = Vec3::new(0.4, 2.0, 1.5) + d * ((30.0 - 1.5) / d.z);
/// assert!(at.x.abs() < 1e-3 && at.y.abs() < 1e-3);
/// ```
pub fn coax_dir(from: Vec3, pivot: Vec2, at: Vec3, turret_yaw: f32, cone: f32, rolls: (f32, f32, f32, f32)) -> Vec3 {
    let d_xz = (at.xz() - pivot).length().max(3.0);
    let line = Vec2::new(turret_yaw.sin(), turret_yaw.cos());
    let aim = Vec3::new(pivot.x + line.x * d_xz, at.y, pivot.y + line.y * d_xz);
    let (a, b) = (rolls.0 + rolls.1 - 1.0, rolls.2 + rolls.3 - 1.0);
    // the scatter is a patch round the laid point, not an angle up or down: at a grazing shot a few milliradians of
    // pitch threw the round metres long or short of the mouse (the director, 2026-12-17: «il punto di impatto è
    // ancora impreciso»)
    let spread = cone * (aim - from).length();
    let side = Vec2::new(line.y, -line.x);
    let p = aim.xz() + side * a * spread + line * b * spread * COAX_RANGE_SCATTER;
    (Vec3::new(p.x, aim.y, p.y) - from).normalize_or_zero()
}

/// The coax's scatter along the range, a share of the one across it.
pub const COAX_RANGE_SCATTER: f32 = 0.6;

/// A coax round's flight from `from` along `dir` (pure over the world as the soldiers' grid holds it): the first wall
/// or ground (a cell's top over the round), man's body or hull it meets, out to `coax_max_m`.
pub fn coax_flight(c: &CombatCfg, ic: &InfantryCfg, inf: &Infantry, hulls: &[HullMark], from: Vec3, dir: Vec3) -> CoaxHit {
    player_flight(c, ic, inf, hulls, &[], None, from, dir)
}

/// [`coax_flight`] of a round of the player's own, laid at `laid`: it meets the raiders by their figures as drawn
/// ([`InfantryCfg::figure`]) and the vehicles by their whole bodies `bodies` (id, body), the cylinders the cannon's
/// rounds burst on, so what the cross covers is what the round strikes (the director, 2026-12-28).
#[allow(clippy::too_many_arguments)]
pub fn player_flight(c: &CombatCfg, ic: &InfantryCfg, inf: &Infantry, hulls: &[HullMark], bodies: &[(u32, DrawnMan)], laid: Option<Vec3>, from: Vec3, dir: Vec3) -> CoaxHit {
    // the raiders by their figures alone (below): a dog's is lower than a man's body
    let end = bullet_flight(c, ic, inf, hulls, &Flight { spare: Some(Side::Raider), through: None, tank: None, max_m: c.coax_max_m, pass: None, laid }, from, dir);
    let (CoaxHit::Man(_, _, p) | CoaxHit::Hull(_, p) | CoaxHit::Wall(p) | CoaxHit::Nothing(p) | CoaxHit::Tank(p)) = end;
    let mut until = (p - from).length();
    let mut met = end;
    // the first figure on the way there, if any (clear of the muzzle)
    for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider) {
        for (i, m) in q.soldiers.iter().enumerate().filter(|(_, m)| m.afoot()) {
            if let Some((_, t, _)) = figure_under_ray(from, dir, until, &[DrawnMan::of(ic, m)]).filter(|f| f.1 > 0.6) {
                (until, met) = (t, CoaxHit::Man(s, i, from + dir * t));
            }
        }
    }
    for (id, b) in bodies {
        if let Some((_, t, _)) = figure_under_ray(from, dir, until, std::slice::from_ref(b)).filter(|f| f.1 > 0.6) {
            (until, met) = (t, CoaxHit::Hull(*id, from + dir * t));
        }
    }
    met
}

/// A round one of the Horde's vehicles fired (P15 (c), its turret machine gun): from its muzzle at one of the player's
/// men or the tank, hit or not as the vehicle rolled it, landed as a raider's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForeignRound {
    /// From the muzzle to the point aimed at, metres.
    pub from: Vec3,
    /// See `from`.
    pub to: Vec3,
    /// Whom.
    pub target: Target,
    /// Whether it hit, its damage, what it adds to the meters near it.
    pub hit: bool,
    /// See `hit`.
    pub damage: f32,
    /// See `hit`.
    pub sup: f32,
    /// Fired by a local faction's vehicle ([`FACTION_BY`]).
    pub faction: bool,
}

impl Battle {
    /// The vehicles' rounds of this step join the men's, as a raider's from no man of a band; our transports' as ours.
    fn take_foreign(&mut self, rounds: &mut Vec<Round>) {
        rounds.extend(self.foreign.drain(..).map(|f| Round { side: Side::Raider, by: (usize::MAX, 0), from: f.from, target: f.target, to: f.to, hit: f.hit, damage: f.damage, sup: f.sup, exact: false }));
        rounds.extend(self.carried.drain(..).map(|f| Round { side: Side::Player, by: if f.faction { FACTION_BY } else { (usize::MAX, 0) }, from: f.from, target: f.target, to: f.to, hit: f.hit, damage: f.damage, sup: f.sup, exact: false }));
    }

    /// Whether a man of squad `s` of ours was hit by the foe within `within` seconds (js `attackedT`).
    pub fn attacked_within(&self, s: usize, within: f32) -> bool {
        self.attacked.get(&s).is_some_and(|&t| self.t - t < within)
    }

    /// A blast of the Horde's (a vehicle's gun, a howitzer, a bottle; P15 (c)) on `side`'s men: [`Battle::blast`] for
    /// the raiders; for the player's men the same hurt and meters, and a man killed is a loss.
    #[allow(clippy::too_many_arguments)]
    pub fn blast_side(&mut self, ai: &AiCfg, inf: &mut Infantry, side: Side, at: Vec3, radius_m: f32, damage: f32, from: Vec2) {
        if side == Side::Raider {
            self.blast(ai, inf, at, radius_m, damage, from);
            return;
        }
        self.suppress(ai, inf, Side::Player, at.xz(), ai.sup.cannon, radius_m * ai.sup.cannon_r_k, true);
        let dome: Vec<_> = self.all_domes().collect();
        let by = Vec3::new(from.x, at.y, from.y);
        let spares = |p: Vec3| dome.iter().any(|x| x.inside(p) && (!x.inside(at) || !x.inside(by)));
        for s in 0..inf.squads.len() {
            if inf.squads[s].side != Side::Player {
                continue;
            }
            for i in 0..inf.squads[s].soldiers.len() {
                let m = &mut inf.squads[s].soldiers[i];
                // the men in the tank's bay are out of it (js explode: `!e.inside`)
                if !m.on_field() {
                    continue;
                }
                let chest = Vec3::new(m.pos.x, m.y + 0.9, m.pos.y);
                let d = chest.distance(at);
                // under the pulse shield a burst outside it, or a flame thrown from outside, hurts nobody
                if d < radius_m && !spares(chest) {
                    let lost = damage * (1.0 - d / radius_m);
                    m.hp -= lost;
                    m.morale -= ai.morale.hit * (lost / m.max_hp.max(1.0));
                    m.calm = 0.0;
                    self.attacked.insert(s, self.t); // hit: a squad Prudente answers the fire (js combat.js attackedT)
                    if !m.alive() {
                        m.fell = Fell::Blast(lost / m.max_hp.max(1.0));
                        m.path.clear();
                        m.crouch = false;
                        self.losses += 1;
                        self.fallen(ai, inf, s, i);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::infantry::Squad;

    /// S2 (design/montagna.md): from above a shooter aims better (at most 30 %), fires over low cover from 4 m up and
    /// sees farther (at most half again); from below or level nothing changes. A man behind heavy cover 20 m off is
    /// hit more than twice as often from 6 m over him.
    #[test]
    fn the_high_ground_aims_better_fires_over_low_cover_and_sees_farther() {
        // Arrange
        let c = crate::config::GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).expect("game.toml").combat;
        // Act
        let level = hit_chance(&c, 0.5, 20.0, 22.0, false, false, 2, false);
        let above = hit_chance(&c, 0.5, 20.0, 22.0, false, false, plunge(&c, 6.0, 2), false) * high_aim(&c, 6.0);
        // Assert
        assert_eq!((high_aim(&c, 0.0), high_aim(&c, -8.0)), (1.0, 1.0));
        assert!((high_aim(&c, 5.0) - 1.15).abs() < 1e-5);
        assert_eq!(high_aim(&c, 30.0), 1.3);
        assert_eq!([plunge(&c, 3.9, 2), plunge(&c, 4.0, 2), plunge(&c, 6.0, 1), plunge(&c, 6.0, 0)], [2, 1, 0, 0]);
        assert_eq!((high_sight(&c, -3.0), high_sight(&c, 30.0)), (1.0, 1.5));
        assert!(above > level * 2.0, "da 6 m sopra {above:.3}, in piano {level:.3}");
    }

    fn cc() -> CombatCfg {
        CombatCfg {
            near_k: 1.25,
            range_k: 0.6,
            min_k: 0.35,
            shooter_moving_k: 0.5,
            target_moving_k: 0.8,
            cover_heavy_k: 0.35,
            cover_light_k: 0.65,
            high_aim_per_m: 0.0,
            high_aim_max: 0.0,
            plunge_m: 0.0,
            high_sight_per_m: 0.0,
            high_sight_max: 0.0,
            vs_vehicle_k: 1.7,
            rate_jitter: 0.15,
            callfire_k: 0.4,
            fired_seen_s: 3.0,
            eye_m: 1.5,
            aim_max_s: 0.4,
            aim_raise_s: 0.2,
            aim_ready_deg: 6.0,
            aim_hold_s: 1.5,
            tank_hp: 300.0,
            tank_mid_m: 1.6,
            own_mm: [60.0, 30.0, 20.0],
            pen_bullet: 4.0,
            arm_graze: 0.05,
            man_shot_max_k: 0.25,
            armor_front: 1.0,
            armor_side: 1.0,
            armor_rear: 1.0,
            armor_front_arc_deg: 45.0,
            armor_rear_arc_deg: 45.0,
            crush_speed: 2.0,
            crush_pad_m: 0.35,
            coax_damage: 5.0,
            coax_rate_s: 0.09,
            coax_range_m: 46.0,
            coax_acc: 0.3,
            coax_spread_mrad: 15.0,
            coax_move_k: 2.0,
            coax_max_m: 150.0,
            coax_hull_r_m: 1.6,
            bullet_past_m: 30.0,
            aim_body_k: 0.75,
            cover_pass_m: 1.5,
            dmg_spread: 0.0,
            tank_body_r_m: 2.2,
            mg_heat_time: 3.2,
            mg_cool: 0.28,
            mg_cool_wait: 0.35,
            mg_unjam: 0.3,
            mg_heat_spread: 0.7,
            coax_auto_level: 2,
            coax_auto_deg: 15.0,
            blast_k: 1.8,
            he_inf_k: 1.1,
            ap_blast_k: 0.4,
            tracer_s: 0.12,
        }
    }

    #[test]
    fn the_hit_chance_falls_with_distance_motion_and_cover() {
        let c = cc();
        // Close: the range factor is capped at 1.
        assert!((hit_chance(&c, 0.5, 2.0, 22.0, false, false, 0, false) - 0.5).abs() < 1e-6);
        // At full range: 1.25 - 0.6 = 0.65.
        assert!((hit_chance(&c, 0.5, 22.0, 22.0, false, false, 0, false) - 0.325).abs() < 1e-6);
        // Far beyond: the floor of 0.35.
        assert!((hit_chance(&c, 0.5, 80.0, 22.0, false, false, 0, false) - 0.175).abs() < 1e-6);
        // Walking shooter, walking target, heavy cover.
        let p = hit_chance(&c, 0.5, 2.0, 22.0, true, true, 2, false);
        assert!((p - 0.5 * 0.5 * 0.8 * 0.35).abs() < 1e-6, "{p}");
        // A vehicle is a big target, never above 1.
        assert!((hit_chance(&c, 0.9, 2.0, 22.0, false, false, 0, true) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_tank_takes_least_on_its_front_and_most_on_its_rear() {
        let c = cc();
        let r = armour::ArmRules { graze: 0.05, nopen_ap: 0.05, he_k: 0.3, ..Default::default() };
        let pos = Vec2::new(10.0, 10.0);
        // Heading 0 looks toward +z: the front faces +z, the rear -z.
        let (front, side, rear) = (pos + Vec2::new(0.0, 20.0), pos + Vec2::new(20.0, 0.0), pos + Vec2::new(-3.0, -20.0));
        assert_eq!([front, side, rear].map(|f| own_face(&c, pos, 0.0, f)), [0, 1, 2]);
        // a 25 mm AP round (pen 35) stops on the 60 mm front, gets through the 30 mm side and the 20 mm rear
        let ap = |f| own_take(&c, &r, pos, 0.0, f, armour::DType::Ap, 35.0);
        assert_eq!((ap(front), ap(side), ap(rear)), (0.05, 1.0, 1.0));
        // a bullet (pen 4) only scratches every plate: the graze
        let b = |f| own_take(&c, &r, pos, 0.0, f, armour::DType::Bullet, 4.0);
        assert_eq!((b(front), b(side), b(rear)), (0.05, 0.05, 0.05));
    }

    #[test]
    fn a_wall_between_two_men_hides_them_from_each_other() {
        let mut nav = NavGrid::flat(20, 1.0);
        let (a, b) = (Vec3::new(2.5, 1.5, 10.5), Vec3::new(17.5, 1.5, 10.5));
        assert!(sees(&nav, a, b), "open ground");
        for z in 0..20 {
            nav.top[10 + 20 * z] = 3.0;
        }
        assert!(!sees(&nav, a, b), "a 3 m wall in between");
    }

    /// P3 (design/soldati.md §5): on the medic's Stimolanti a round's suppression does not take, each man loses
    /// `stims_after` when they wear off and the medic gives them again only after `stims_cd_s`; with his Sangue freddo
    /// his squad loses `cold_loss_k` of a loss and regains morale `cold_regen_k` as fast. A man the Jobs never read (a
    /// raider) has neither, whatever his mask.
    #[test]
    fn the_medics_stims_hold_off_suppression_then_cost_morale_and_his_cold_blood_steadies_the_squad() {
        // Arrange: the shipped values; two men a squad, the medic's powers open or not
        use crate::systems::{infantry::Soldier, jobs::Power};
        let cfg = crate::config::GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).expect("game.toml");
        let (ai, mc) = (&cfg.ai, &cfg.ai.morale);
        let at = Vec2::new(30.0, 30.0);
        let squad = |open: u32, gated: bool| {
            let mut m = Soldier::new(0, at, 0.0, 0.0, 100.0);
            (m.job.open, m.job.gated) = (open, gated);
            Squad::new(Side::Player, vec![m.clone(), m])
        };
        let mut inf = coax_field(None);
        inf.squads = vec![squad(Power::Stims.bit(), true), squad(0, true), squad(Power::ColdBlood.bit(), true), squad(u32::MAX, false)];
        let mut b = Battle::new(&cfg.combat, 1);
        b.nerves(ai, &mut inf, 0.1);
        let start = inf.squads[0].soldiers[0].morale;
        // Act / Assert: the stims, then a round over both squads
        assert_eq!(crate::systems::orders::stims(&mut inf, 1, mc), None, "no stims without the power");
        assert!(crate::systems::orders::stims(&mut inf, 0, mc).is_some());
        assert!(crate::systems::orders::stims(&mut inf, 0, mc).is_some_and(|l| l.starts_with("Stimolanti non")), "not again at once");
        b.suppress(ai, &mut inf, Side::Player, at, 80.0, 10.0, false);
        assert_eq!(inf.squads[0].soldiers[0].sup, 0.0, "on the stims");
        assert!(inf.squads[1].soldiers[0].sup > 0.0, "without them");
        for _ in 0..(mc.stims_s / 0.1) as usize + 2 {
            b.nerves(ai, &mut inf, 0.1);
        }
        let m = &inf.squads[0].soldiers[0];
        assert!((m.stims, m.morale) == (0.0, start - mc.stims_after), "worn off: morale {} from {start}", m.morale);
        b.suppress(ai, &mut inf, Side::Player, at, 80.0, 10.0, false);
        assert!(inf.squads[0].soldiers[0].sup > 0.0, "worn off, the rounds take again");
        for _ in 0..(mc.stims_cd_s / 0.5) as usize {
            b.nerves(ai, &mut inf, 0.5);
        }
        assert_eq!(crate::systems::orders::stims(&mut inf, 0, mc).as_deref(), Some("Stimolanti! Teniamo duro."), "ready again");
        // Act / Assert: the same loss to the cold-blooded squad, to one with no medic, to a raider-like squad
        for q in &mut inf.squads[1..] {
            for m in &mut q.soldiers {
                (m.morale, m.morale_was, m.sup, m.calm) = (start, start, 0.0, 0.0);
                m.morale -= 20.0;
            }
        }
        b.nerves(ai, &mut inf, 0.01);
        let lost = |s: usize| start - inf.squads[s].soldiers[0].morale;
        assert!((lost(2) - 20.0 * mc.cold_loss_k).abs() < 1e-3, "cold blood lost {}", lost(2));
        assert!((lost(1) - 20.0).abs() < 1e-3 && (lost(3) - 20.0).abs() < 1e-3, "{} {}", lost(1), lost(3));
        for q in &mut inf.squads[1..] {
            for m in &mut q.soldiers {
                (m.morale, m.morale_was, m.calm) = (start - 30.0, start - 30.0, mc.calm_s + 1.0);
            }
        }
        b.nerves(ai, &mut inf, 1.0);
        let gained = |s: usize| inf.squads[s].soldiers[0].morale - (start - 30.0);
        assert!((gained(2) - gained(1) * mc.cold_regen_k).abs() < 1e-3 && gained(1) > 0.0, "{} against {}", gained(2), gained(1));
        assert_eq!(gained(3), gained(1));
    }

    /// A 60 x 60 m flat field (ground at 0) with one raider standing at `man`, for the coax's flight.
    fn coax_field(man: Option<Vec2>) -> Infantry {
        let mut inf = Infantry { squads: vec![], nav: NavGrid::flat(240, 0.5), selected: None, links: Default::default() };
        inf.nav.top.iter_mut().for_each(|t| *t = 0.0);
        if let Some(p) = man {
            inf.squads.push(Squad::new(Side::Raider, vec![crate::systems::infantry::Soldier::new(0, p, 0.0, 0.0, 100.0)]));
        }
        inf
    }

    #[test]
    fn the_coax_laid_on_the_mouse_strikes_the_ground_by_it_from_a_muzzle_off_the_hulls_middle() {
        // the director, 2026-12-11: the rounds left the hull's middle and fell far past the mouse
        let (c, ic) = (cc(), crate::systems::infantry::tests::shipped_cfg());
        let inf = coax_field(None);
        // the turret's ring 1.2 m behind the middle of a hull at (40, 40) facing north, the coax 0.3 m right of the
        // gun and 1.6 m ahead of the ring, 2.1 m up; the turret laid on the mouse, 25 m north-east on the ground
        let pivot = Vec2::new(40.0, 40.0) + crate::systems::tank::turn(Vec2::new(0.0, -1.2), 0.0);
        let mouse = Vec3::new(57.0, 0.0, 58.0);
        let yaw = (mouse.x - pivot.x).atan2(mouse.z - pivot.y);
        let m = pivot + crate::systems::tank::turn(Vec2::new(0.3, 1.6), yaw);
        let from = Vec3::new(m.x, 2.1, m.y);
        let dir = coax_dir(from, pivot, mouse, yaw, 0.0, (0.5, 0.5, 0.5, 0.5));
        let p = match coax_flight(&c, &ic, &inf, &[], from, dir) {
            CoaxHit::Wall(p) | CoaxHit::Nothing(p) => p,
            h => panic!("nothing but the ground there, got {h:?}"),
        };
        assert!(p.xz().distance(mouse.xz()) < 1.0, "the round struck {p}, the mouse at {mouse}");
    }

    #[test]
    fn a_coax_round_stops_on_a_wall_in_its_way_not_on_the_man_behind_it() {
        let (c, ic) = (cc(), crate::systems::infantry::tests::shipped_cfg());
        let mut inf = coax_field(Some(Vec2::new(60.0, 40.0)));
        for z in 0..240 {
            inf.nav.top[60 + 240 * z] = 3.0; // a 3 m wall at x = 30 m
        }
        let from = Vec3::new(10.0, 2.0, 40.0);
        let dir = coax_dir(from, from.xz(), Vec3::new(60.0, 1.0, 40.0), std::f32::consts::FRAC_PI_2, 0.0, (0.5, 0.5, 0.5, 0.5));
        match coax_flight(&c, &ic, &inf, &[], from, dir) {
            CoaxHit::Wall(p) => assert!((p.x - 30.0).abs() < 0.5, "stops at the wall, at {p}"),
            h => panic!("the wall stops it, got {h:?}"),
        }
        // the wall away, the man takes it
        inf.nav.top.iter_mut().for_each(|t| *t = 0.0);
        assert!(matches!(coax_flight(&c, &ic, &inf, &[], from, dir), CoaxHit::Man(0, 0, _)));
    }

    #[test]
    fn coax_rounds_fall_in_a_circle_about_3_m_wide_at_100_m_and_never_stop_in_the_air() {
        let c = cc();
        let cone = c.coax_spread_mrad * 0.001;
        let from = Vec3::new(0.0, 2.0, 0.0);
        let at = Vec3::new(0.0, 2.0, 100.0);
        let mut b = Battle::new(&c, 11);
        let mut widest: f32 = 0.0;
        for _ in 0..400 {
            let d = coax_dir(from, from.xz(), at, 0.0, cone, (b.roll(), b.roll(), b.roll(), b.roll()));
            let p = from + d * (100.0 / d.z);
            widest = widest.max(p.x.abs()).max((p.y - 2.0).abs());
        }
        assert!((1.0..=1.6).contains(&widest), "half-width at 100 m: {widest}");
        // with nobody and nothing on the field, a round flat at 2 m flies its whole way, then drops out of sight
        let ic = crate::systems::infantry::tests::shipped_cfg();
        let inf = coax_field(None);
        let from = Vec3::new(5.0, 2.0, 5.0);
        let dir = Vec3::new(1.0, 0.0, 1.0).normalize();
        match coax_flight(&c, &ic, &inf, &[], from, dir) {
            CoaxHit::Nothing(p) | CoaxHit::Wall(p) => assert!(p.distance(from) > 70.0, "it flies on to the field's edge, stopped at {p}"),
            h => panic!("nothing there to hit, got {h:?}"),
        }
    }

    #[test]
    fn a_raider_behind_a_wall_is_not_hit_by_a_rifle_fired_straight_at_him_and_a_squad_fires_past_its_own_men() {
        let (c, ic) = (cc(), crate::systems::infantry::tests::shipped_cfg());
        let mut inf = coax_field(Some(Vec2::new(40.0, 30.0)));
        let (from, at) = (Vec3::new(10.0, 1.5, 30.0), Vec3::new(40.0, 1.2, 30.0));
        let fly = Flight { spare: Some(Side::Player), through: Some(at), tank: None, max_m: 60.0, pass: Some((at.xz(), 1.5)), laid: None };
        let dir = (at - from).normalize();
        assert!(matches!(bullet_flight(&c, &ic, &inf, &[], &fly, from, dir), CoaxHit::Man(0, 0, _)), "in the open he is hit");
        for z in 0..240 {
            inf.nav.top[78 + 240 * z] = 1.8; // a 1.8 m wall a metre in front of him (x 39-39.5)
        }
        assert!(matches!(bullet_flight(&c, &ic, &inf, &[], &fly, from, dir), CoaxHit::Wall(p) if (p.x - 39.0).abs() < 0.5));
        // his own side's bullets pass him
        let own = Flight { spare: Some(Side::Raider), ..fly };
        inf.nav.top.iter_mut().for_each(|t| *t = 0.0);
        assert!(!matches!(bullet_flight(&c, &ic, &inf, &[], &own, from, dir), CoaxHit::Man(..)));
    }

    #[test]
    fn a_man_crouched_behind_low_cover_is_struck_by_a_good_roll_and_a_wall_over_him_still_stops_it() {
        // design/bilanciamento.md, the cover defect: aimed at a crouched man's eyes the round passed over his head
        let (c, ic) = (cc(), crate::systems::infantry::tests::shipped_cfg());
        let mut inf = coax_field(Some(Vec2::new(40.0, 30.0)));
        inf.squads[0].soldiers[0].crouch = true;
        let from = Vec3::new(10.0, 1.5, 30.0);
        let at = Vec3::new(40.0, ic.body_h_m * ic.crouch_k * c.aim_body_k, 30.0);
        let fly = Flight { spare: Some(Side::Player), through: Some(at), tank: None, max_m: 60.0, pass: Some((at.xz(), c.eye_m)), laid: None };
        let dir = (at - from).normalize();
        for z in 0..240 {
            inf.nav.top[78 + 240 * z] = 1.0; // sandbags, a metre high, a metre in front of him
        }
        assert!(matches!(bullet_flight(&c, &ic, &inf, &[], &fly, from, dir), CoaxHit::Man(0, 0, _)), "over the sandbags he is struck");
        let high = (Vec3::new(40.0, c.eye_m, 30.0) - from).normalize();
        assert!(!matches!(bullet_flight(&c, &ic, &inf, &[], &fly, from, high), CoaxHit::Man(..)), "at his eyes it passes over him");
        for z in 0..240 {
            inf.nav.top[78 + 240 * z] = 1.8; // a wall over his head
        }
        assert!(matches!(bullet_flight(&c, &ic, &inf, &[], &fly, from, dir), CoaxHit::Wall(_)), "a wall taller than his eyes stops it");
    }

    #[test]
    fn a_coax_round_strikes_a_hull_in_its_way() {
        let (c, ic) = (cc(), crate::systems::infantry::tests::shipped_cfg());
        let inf = coax_field(None);
        let hulls = [HullMark { id: 9, at: Vec3::new(40.0, 1.5, 30.0), moving: false }];
        let from = Vec3::new(10.0, 2.0, 30.0);
        let dir = coax_dir(from, from.xz(), hulls[0].at, std::f32::consts::FRAC_PI_2, 0.0, (0.5, 0.5, 0.5, 0.5));
        assert!(matches!(coax_flight(&c, &ic, &inf, &hulls, from, dir), CoaxHit::Hull(9, _)));
    }

    #[test]
    fn the_dice_are_the_same_for_the_same_seed_and_stay_in_range() {
        let (mut a, mut b) = (Battle::new(&cc(), 7), Battle::new(&cc(), 7));
        for _ in 0..1000 {
            let (x, y) = (a.roll(), b.roll());
            assert_eq!(x, y);
            assert!((0.0..1.0).contains(&x));
        }
    }

    #[test]
    fn steady_coax_fire_locks_it_and_it_fires_again_once_cooled_to_mg_unjam() {
        let c = cc();
        let mut b = Battle::new(&c, 7);
        let shots = (c.mg_heat_time / c.coax_rate_s).ceil() as usize;
        for _ in 0..shots - 1 {
            b.coax_shot(&c);
        }
        assert!(!b.coax_jam, "not yet: heat {}", b.coax_heat);
        b.coax_shot(&c);
        assert!(b.coax_jam && b.coax_heat >= 1.0);
        // locked, it cools at once; it fires again at mg_unjam
        let mut t = 0.0;
        while b.coax_jam {
            b.coax_rest(&c, 0.05);
            t += 0.05;
        }
        assert!(b.coax_heat <= c.mg_unjam + 1e-4);
        assert!((t - (1.0 - c.mg_unjam) / c.mg_cool).abs() < 0.1, "unlocked after {t} s");
        // a Coassiale that bears twice the heat takes twice the rounds
        let mut hard = Battle::new(&c, 7);
        hard.coax_bear = 2.0;
        for _ in 0..shots {
            hard.coax_shot(&c);
        }
        assert!(!hard.coax_jam && (hard.coax_heat - 0.5).abs() < 0.1);
    }
}
