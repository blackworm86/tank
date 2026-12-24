//! Our soldiers' own sense in a fight, and a pinned man's crawl to cover.
//!
//! The rules are the JS's at commit 35266ce:
//! - js/tactics.js `scoreSpot`, `bestSpot`, `roleOpts`, `soldierPosition` (`smart_soldiers`): in a fight, out of a
//!   march, each of our men looks every `cover_rethink` seconds (sooner with his level) for the spot that scores best
//!   against the raiders he knows of, by his role (the machine gun to a side of the squad, across the line of fire;
//!   the anti-tank man round a hull to its flank, `at_flank_ang` off its front; the medic and the radio man back), and
//!   moves only when it is clearly better (`cover_margin`). Arrived where the player sent him, he looks only within
//!   `post_leash` of that spot (js squads.js `roleUpkeep`, iteration 133).
//! - js/tactics.js `boundStep` (`bounding`): a squad on a move under fire advances in bounds, half the men dashing to
//!   the next good cover toward the point while the other half stays and fires, then the halves swap.
//! - js/squads.js `sniperUpkeep`, `overwatchSpot`: the sniper keeps a high post with a clear line, beyond
//!   `sniper_standoff` of the enemy, and moves on when they come close: in a fight, and out of one too, near where the
//!   squad was sent, or 14 m behind the tank on "Seguimi" (the escort leaves him to it, js formation.js).
//! - js/bandai.js `pinnedHold`: a pinned man in the open crawls once to the nearest cover (both sides).
//! - js/unitstep.js (`e.cover = coverFrom(e, target)`) and js/squads.js `coverFrom`: a man at rest reads his cover
//!   against the nearest foe, a hull between them heavy cover; the grid knows the hulls for orders into cover too
//!   ([`NavGrid::hulls`], js `coverSpotsAt`).
//!
//! Not ported: the JS's older rule for `smart_soldiers = 0` (the `ROLE` table), off in the shipped data.

use std::collections::HashMap;

use bevy::prelude::*;

use super::{
    ai::SupLevel,
    combat::{Battle, sees},
    fog::Fog,
    infantry::{Infantry, OrderKind, Side},
    jobs::Jobs,
    orders::{self, Task},
    pathing::{HullCover, NavGrid, PathCfg},
    tank::{Tank, ang_diff},
    transport::Transports,
};
use crate::{
    config::GameConfig,
    content::data::Content,
    horde::{Fleet, rule},
};

/// The rules, from the content's `rules` (data/base/rules/*.toml).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TacRules {
    /// `squads.smart_soldiers`: our men take positions by role against every threat.
    pub smart: bool,
    /// `tactics.bounding`: our squads advance in bounds under fire.
    pub bounding: bool,
    /// `tactics.cover_rethink`: seconds between a man's looks for a better position.
    pub rethink_s: f32,
    /// `tactics.cover_margin`: how much better a spot must score before he moves to it.
    pub margin: f32,
    /// `tactics.ai_exp_k`: a level's share sooner and readier.
    pub exp_k: f32,
    /// `tactics.ai_high_k`: a level's wish for height.
    pub high_k: f32,
    /// `jobs.post_leash`: metres round the spot the player sent him to within which he looks for better cover.
    pub post_leash_m: f32,
    /// `tactics.at_flank_ang`: degrees off a hull's front our anti-tank man works round to.
    pub at_flank_deg: f32,
    /// `sight.sight_range`: how far any soldier spots enemies.
    pub sight_m: f32,
    /// `tactics.veh_cover_reach`: see [`NavGrid::hull_reach_m`].
    pub hull_reach_m: f32,
    /// `soldiers.sniper_standoff`: the sniper keeps this far from the enemy.
    pub sniper_standoff_m: f32,
    /// `soldiers.sniper_range`: his rifle's reach.
    pub sniper_range_m: f32,
    /// `soldiers.sniper_sight`: how far he spots enemies.
    pub sniper_sight_m: f32,
}

impl TacRules {
    /// The rules read from `c`.
    pub fn from_content(c: &Content) -> Self {
        Self {
            smart: rule(c, "squads", "smart_soldiers") > 0.0,
            bounding: rule(c, "tactics", "bounding") > 0.0,
            rethink_s: rule(c, "tactics", "cover_rethink"),
            margin: rule(c, "tactics", "cover_margin"),
            exp_k: rule(c, "tactics", "ai_exp_k"),
            high_k: rule(c, "tactics", "ai_high_k"),
            post_leash_m: rule(c, "jobs", "post_leash"),
            at_flank_deg: rule(c, "tactics", "at_flank_ang"),
            sight_m: rule(c, "sight", "sight_range"),
            hull_reach_m: rule(c, "tactics", "veh_cover_reach"),
            sniper_standoff_m: rule(c, "soldiers", "sniper_standoff"),
            sniper_range_m: rule(c, "soldiers", "sniper_range"),
            sniper_sight_m: rule(c, "soldiers", "sniper_sight"),
        }
    }
}

/// A foe one of our men minds: where he stands (metres, his feet's height), whether he is a hull and its heading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    /// Where, metres.
    pub at: Vec2,
    /// His feet's (or the hull's ground's) height, metres.
    pub y: f32,
    /// A vehicle: its threat counts more, and the anti-tank man goes for its flank.
    pub veh: bool,
    /// A vehicle's heading (0 toward +z).
    pub heading: f32,
}

/// How a role takes position (js tactics.js `roleOpts` and what `soldierPosition`, `boundStep` add).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Opts {
    /// His reach: farther from the nearest threat costs 0.7 a metre.
    pub range: f32,
    /// Nearer the nearest threat than this costs 1.6 a metre.
    pub min_d: f32,
    /// The search's radius, metres.
    pub r: f32,
    /// A metre's walk costs this.
    pub walk_k: f32,
    /// A line of fire counts double.
    pub need_line: bool,
    /// A metre higher than he stands is worth this.
    pub high_k: f32,
    /// A metre gained toward this point is worth `prog_k`.
    pub toward: Option<Vec2>,
    /// See `toward`.
    pub prog_k: f32,
    /// The machine gun's place: off the line through this point along this direction by this many metres.
    pub side: Option<(Vec2, Vec2, f32)>,
    /// The anti-tank man's hull: off its front, the rear best.
    pub flank: Option<Threat>,
    /// No spot farther than this many metres from this point (js tactics.js `bestSpot`, `o.leash`).
    pub leash: Option<(Vec2, f32)>,
}

/// What a spot is weighed on: the grid, the eye's height and where the other men of ours stand or go.
pub struct Field<'a> {
    /// The grid.
    pub nav: &'a NavGrid,
    /// The pathing rules (cover heights).
    pub pc: &'a PathCfg,
    /// A man's eye over his feet, metres (the chest the JS aims at).
    pub eye_m: f32,
    /// Where the others of ours stand, or go to.
    pub mates: &'a [Vec2],
}

/// How good spot `p` is for a man at `me` (his feet at `me_h`) against `threats`, nearest first (js tactics.js
/// `scoreSpot`): cover toward each (heavy 10, light 6, none -7, a vehicle's counting 1.5 times, the farther ones
/// less), a line of fire to the nearest two, the right distance for his weapon, a short walk, progress toward
/// `o.toward`, height, the machine gun's side, the anti-tank man's flank, no comrade within 1.4 m. `None` for a spot
/// he cannot stand on (deep or shallow water, a perch).
pub fn score_spot(f: &Field, me: Vec2, me_h: f32, p: Vec2, threats: &[Threat], o: &Opts) -> Option<f32> {
    let nav = f.nav;
    let c = nav.cell_at(p)?;
    if !nav.standable(c, f.pc) || nav.water[nav.idx_of(c)] > f.pc.ford_m || nav.perch(c) {
        return None;
    }
    let h = nav.top_at(c);
    let mut s = 0.0;
    for (i, t) in threats.iter().enumerate() {
        let wgt = if t.veh { 1.5 } else { 1.0 } / (1.0 + i as f32 * 0.6);
        let q = nav.cover_from(p, t.at, f.pc);
        s += wgt * match q {
            2 => 10.0,
            1 => 6.0,
            _ => -7.0,
        };
        if i < 2 && sees(nav, Vec3::new(p.x, h + if q > 0 { 1.15 } else { 1.5 }, p.y), Vec3::new(t.at.x, t.y + f.eye_m, t.at.y)) {
            s += wgt * if o.need_line { 6.0 } else { 3.0 };
        }
        let d = t.at.distance(p);
        if i == 0 {
            if d < o.min_d {
                s -= (o.min_d - d) * 1.6;
            }
            if d > o.range {
                s -= (d - o.range) * 0.7;
            }
        }
    }
    s -= p.distance(me) * o.walk_k;
    if let Some(to) = o.toward {
        s += (to.distance(me) - to.distance(p)) * o.prog_k;
    }
    s += (h - me_h) * o.high_k;
    if let Some((c0, perp, off)) = o.side {
        s -= ((p - c0).dot(perp).abs() - off).abs() * 0.6;
    }
    if let Some(v) = o.flank {
        let a = ang_diff(v.heading, (p.x - v.at.x).atan2(p.y - v.at.y)).abs();
        s += if a > 2.3 {
            12.0
        } else if a > 1.1 {
            8.0
        } else {
            -6.0
        };
    }
    s -= 9.0 * f.mates.iter().filter(|m| (m.x - p.x).abs() < 1.4 && (m.y - p.y).abs() < 1.4).count() as f32;
    Some(s)
}

/// The best spot within `r` metres of `centre` for a man at `me` (js tactics.js `bestSpot`): its centre and score.
pub fn best_spot(f: &Field, me: Vec2, me_h: f32, centre: Vec2, r: f32, threats: &[Threat], o: &Opts) -> Option<(Vec2, f32)> {
    let cm = f.nav.cell_m;
    let rc = (r / cm).round() as i32;
    let mut best: Option<(Vec2, f32)> = None;
    for dz in -rc..=rc {
        for dx in -rc..=rc {
            if dx * dx + dz * dz > rc * rc {
                continue;
            }
            let Some(c) = f.nav.cell_at(centre + Vec2::new(dx as f32, dz as f32) * cm) else { continue };
            let p = f.nav.centre(c);
            if o.leash.is_some_and(|(at, lr)| p.distance(at) > lr) {
                continue;
            }
            if let Some(s) = score_spot(f, me, me_h, p, threats, o)
                && best.is_none_or(|b| s > b.1)
            {
                best = Some((p, s));
            }
        }
    }
    best
}

/// A role's way of taking position (js tactics.js `roleOpts`): `kind` its id, `range` its weapon's reach, `centre` the
/// squad's men's middle, `threats` nearest first.
pub fn role_opts(kind: &str, range: f32, centre: Option<Vec2>, threats: &[Threat]) -> Opts {
    let mut o = Opts { range: range * 0.85, min_d: 6.0, r: 6.0, walk_k: 0.35, ..Default::default() };
    match kind {
        "mg" => {
            (o.r, o.high_k, o.need_line) = (8.0, 0.6, true);
            // to one side of the squad, across the line of fire
            if let (Some(c), Some(t)) = (centre, threats.first()) {
                let d = (t.at - c).normalize_or(Vec2::Y);
                o.side = Some((c, Vec2::new(-d.y, d.x), 5.0));
            }
        }
        "at" => {
            if let Some(v) = threats.iter().find(|t| t.veh) {
                (o.r, o.flank, o.range, o.need_line) = (9.0, Some(*v), range * 0.75, true);
            }
        }
        "medic" | "radio" => (o.min_d, o.r) = (14.0, 7.0),
        "scout" => (o.r, o.high_k) = (7.0, 0.3),
        _ => {}
    }
    o
}

/// The best sniper post within `r` of `anchor` (js squads.js `overwatchSpot`): high ground, a clear line to the enemy
/// `en`, cover toward him, beyond `standoff` and within `range`; away from the other men of ours.
pub fn overwatch_spot(f: &Field, anchor: Vec2, r: f32, en: Option<Threat>, standoff: f32, range: f32) -> Option<Vec2> {
    let nav = f.nav;
    let rc = (r / nav.cell_m).round() as i32;
    let mut best: Option<(Vec2, f32)> = None;
    for dz in -rc..=rc {
        for dx in -rc..=rc {
            if dx * dx + dz * dz > rc * rc {
                continue;
            }
            let off = Vec2::new(dx as f32, dz as f32) * nav.cell_m;
            let Some(c) = nav.cell_at(anchor + off) else { continue };
            if !nav.standable(c, f.pc) || nav.perch(c) || nav.water[nav.idx_of(c)] > f.pc.ford_m {
                continue;
            }
            let (p, h) = (nav.centre(c), nav.top_at(c));
            let mut s = h * 1.2 - off.length() * 0.12;
            if let Some(e) = en {
                let d = e.at.distance(p);
                if d < standoff {
                    s -= (standoff - d) * 2.0;
                }
                if d > range {
                    s -= d - range;
                }
                if sees(nav, Vec3::new(p.x, h + 1.15, p.y), Vec3::new(e.at.x, e.y + f.eye_m, e.at.y)) {
                    s += 20.0;
                }
                if nav.cover_from(p, e.at, f.pc) > 0 {
                    s += 3.0;
                }
            }
            if f.mates.iter().any(|m| (m.x - p.x).abs() < 1.0 && (m.y - p.y).abs() < 1.0) {
                s -= 4.0;
            }
            if best.is_none_or(|b| s > b.1) {
                best = Some((p, s));
            }
        }
    }
    best.map(|b| b.0)
}

/// What a man of ours remembers between looks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ManTac {
    /// When he last looked for a better spot (`coverT`).
    cover_t: Option<f32>,
    /// The order he arrived on and the spot he stood at then: his post (`ordSpot`).
    ord: Option<((OrderKind, Vec2), Vec2)>,
    /// The sniper's last look and his post (`snipeT`, `post`).
    snipe_t: Option<f32>,
    /// See `snipe_t`.
    post: Option<Vec2>,
    /// When a pinned man last crawled for cover (`crawl`).
    crawl_t: Option<f32>,
}

/// What a squad of ours remembers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct SquadTac {
    /// Its last "Al riparo!" on the radio (`coverMsgT`).
    msg_t: Option<f32>,
    /// Bounding: the half that moves (0 or 1) and when it set off.
    bound: Option<(usize, f32)>,
    /// The squad's [`crate::systems::infantry::Squad::orders_n`] this memory belongs to.
    orders_n: u32,
}

/// The soldiers' sense: the rules and what each man and squad remembers, by (squad, man) and squad.
#[derive(Resource, Clone, Debug, Default)]
pub struct Tactics {
    /// The rules, read at the first step.
    pub rules: Option<TacRules>,
    men: HashMap<(usize, usize), ManTac>,
    squads: HashMap<usize, SquadTac>,
}

impl Tactics {
    /// The sniper's post a man of ours (squad, man) keeps, if he took one.
    pub fn post_of(&self, man: (usize, usize)) -> Option<Vec2> {
        self.men.get(&man).and_then(|m| m.post)
    }
}

/// Each fixed step, after the men walked and the orders' upkeep: the hulls on the grid; every man at rest reads his
/// cover against the nearest foe; a pinned man in the open crawls to cover; our squads under fire bound; our men in a
/// fight take position by role, the sniper his post.
#[allow(clippy::too_many_arguments)]
pub fn soldier_sense(
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    inf: Option<ResMut<Infantry>>,
    battle: Option<ResMut<Battle>>,
    (fleet, tr, fog, jobs): (Option<Res<Fleet>>, Option<Res<Transports>>, Option<Res<Fog>>, Option<Res<Jobs>>),
    mut tac: ResMut<Tactics>,
    tanks: Query<&Tank>,
) {
    let (Some(c), Some(mut inf), Some(mut b)) = (content, inf, battle) else { return };
    let r = *tac.rules.get_or_insert_with(|| TacRules::from_content(&c));
    let now = b.t;
    let tank = tanks.single().ok().filter(|_| b.tank_hp > 0.0);
    let (pc, eye) = (&cfg.pathing, cfg.combat.eye_m);

    // The hulls on the field, for cover.
    let mut hulls = Vec::new();
    if let Some(t) = tank {
        hulls.push(HullCover { pos: t.pos, rad: cfg.tank.half_length_m, shelter: t.speed.abs() <= 0.5 });
    }
    if let Some(tr) = tr.as_deref() {
        hulls.extend(tr.list.iter().map(|t| HullCover { pos: t.d.pos, rad: t.d.rad, shelter: !t.d.moving || !t.hit.alive() }));
    }
    if let Some(f) = fleet.as_deref() {
        hulls.extend(f.vehs.iter().map(|v| HullCover { pos: v.d.pos, rad: v.d.rad, shelter: !v.hit.alive() }));
    }
    inf.nav.hulls = hulls;
    inf.nav.hull_reach_m = r.hull_reach_m;

    // A squad given an order since (or regrouped, a man gone solo: its men's places moved) forgets what it and its
    // men remembered of the old one: their posts, the order each arrived on, the bounds.
    for (s, q) in inf.squads.iter().enumerate() {
        if tac.squads.get(&s).is_none_or(|m| m.orders_n != q.orders_n) {
            tac.squads.insert(s, SquadTac { orders_n: q.orders_n, ..Default::default() });
            tac.men.retain(|k, _| k.0 != s);
        }
    }

    // The foes each side minds: the raiders and the Horde's hulls the player sees; our men and the tank.
    let seen = |p: Vec2| fog.as_deref().is_none_or(|f| f.seen_at(p));
    let mut raiders: Vec<Threat> = inf
        .squads
        .iter()
        .filter(|q| q.side == Side::Raider)
        .flat_map(|q| q.soldiers.iter().filter(|m| m.on_field() && m.afoot()))
        .filter(|m| seen(m.pos))
        .map(|m| Threat { at: m.pos, y: m.y, veh: false, heading: m.heading })
        .collect();
    if let Some(f) = fleet.as_deref() {
        raiders.extend(f.vehs.iter().filter(|v| v.hit.alive() && seen(v.d.pos)).map(|v| Threat { at: v.d.pos, y: v.y, veh: true, heading: v.d.heading }));
    }
    let mut ours: Vec<Vec2> = inf.squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter().filter(|m| m.on_field()).map(|m| m.pos)).collect();
    ours.extend(tank.map(|t| t.pos));
    let all_raiders: Vec<Vec2> = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter().filter(|m| m.on_field()).map(|m| m.pos)).collect();
    let nearest = |list: &[Vec2], p: Vec2, within: f32| list.iter().copied().filter(|q| q.distance(p) < within).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));

    // Every man at rest reads his cover against the nearest foe in sight (js unitstep.js, `coverFrom(e, e.target)`);
    // with none, the grid's best round him stays (`coverAround`). A pinned man in the open crawls once to the nearest
    // cover within 3 m (js bandai.js pinnedHold).
    let sup = &cfg.ai.sup;
    let Infantry { squads, nav, .. } = &mut *inf;
    for (s, q) in squads.iter_mut().enumerate() {
        let foes: Vec<Vec2> = if q.side == Side::Player { raiders.iter().map(|t| t.at).collect() } else { ours.clone() };
        let any_foe: &[Vec2] = if q.side == Side::Player { &all_raiders } else { &ours };
        for (i, m) in q.soldiers.iter_mut().enumerate() {
            if !m.afoot() || m.held.is_some() || m.climbing.is_some() {
                continue;
            }
            if m.path.is_empty()
                && let Some(f) = nearest(&foes, m.pos, r.sight_m)
            {
                m.cover = nav.cover_from(m.pos, f, pc);
                m.crouch = m.cover > 0;
            }
            // pinned, he crawls for cover; not one sent back to his place in the formation (he fires on the way)
            if sup.level(m.sup) != SupLevel::Pinned || (m.morale_max > 0.0 && m.morale <= 0.0) || m.rejoin || m.solo.is_some() {
                continue;
            }
            let st = tac.men.entry((s, i)).or_default();
            if st.crawl_t.is_some_and(|t| now - t < 4.0) && m.moving() {
                continue;
            }
            if m.cover == 0 && st.crawl_t.is_none_or(|t| now - t > 6.0) {
                st.crawl_t = Some(now);
                let dir = nearest(any_foe, m.pos, 40.0).map_or(Vec2::Y, |f| (f - m.pos).normalize_or(Vec2::Y));
                if let Some(&(p, _)) = nav.cover_spots(m.pos, Some(dir), 3, cfg.infantry.cover_gap_m, 1, pc).first() {
                    m.go_to(nav, pc, p);
                }
            }
        }
    }

    // Our squads.
    let mut lines: Vec<(String, String)> = Vec::new();
    for s in 0..inf.squads.len() {
        let q = &inf.squads[s];
        if q.side != Side::Player || q.ward || !q.soldiers.iter().any(|m| m.alive()) {
            continue;
        }
        if matches!(q.task, Task::Board { .. } | Task::Inside | Task::Ride { .. } | Task::Garrison { .. } | Task::Garrisoned { .. } | Task::Storm { .. }) {
            continue;
        }
        // In a fight within w seconds: he fired or hit (`combatT`), or was shot at (his meter rose, `shotT`).
        let fight_in = |w: f32| -> Vec<bool> {
            q.soldiers
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    let fired = b.fired.get(&(s, i)).copied().unwrap_or(f32::NEG_INFINITY);
                    let hit = if m.job.combat_t > 0.0 { m.job.combat_t } else { f32::NEG_INFINITY };
                    now - fired.max(hit) < w || (m.sup > 0.0 && m.sup_quiet < w)
                })
                .collect()
        };
        let (f5, f6) = (fight_in(5.0), fight_in(6.0));
        // (not one on an order of his own, orders::Solo: he goes his way, his squad's bounds and places leave him be)
        let men: Vec<usize> = (0..q.soldiers.len()).filter(|&i| q.soldiers[i].afoot() && q.soldiers[i].held.is_none() && q.soldiers[i].solo.is_none()).collect();
        let fight5 = men.iter().any(|&i| f5[i]);
        let settled = orders::arrived(q) && q.stops.is_empty() && !q.bounding;
        let centre = (!men.is_empty()).then(|| men.iter().map(|&i| q.soldiers[i].pos).sum::<Vec2>() / men.len() as f32);
        let mates_of = |inf: &Infantry, skip: (usize, usize)| -> Vec<Vec2> {
            inf.squads
                .iter()
                .enumerate()
                .filter(|(_, o)| o.side == Side::Player)
                .flat_map(|(os, o)| o.soldiers.iter().enumerate().filter(move |(oi, m)| m.on_field() && (os, *oi) != skip).map(|(_, m)| if m.moving() { m.dest.unwrap_or(m.pos) } else { m.pos }))
                .collect()
        };
        let threats_for = |p: Vec2, within: f32| -> Vec<Threat> {
            let mut t: Vec<Threat> = raiders.iter().copied().filter(|t| t.at.distance(p) < within).collect();
            t.sort_by(|a, b| a.at.distance(p).total_cmp(&b.at.distance(p)));
            t.truncate(4);
            t
        };

        // Bounding under fire (js tactics.js boundStep).
        if let (Task::Free, Some((kind, p)), true) = (q.task, q.order, r.bounding) {
            let eligible = kind != OrderKind::Assault && !q.quiet_leg && !q.follows && (!orders::arrived(q) || q.bounding);
            let left = centre.map_or(0.0, |c| c.distance(p));
            let st = tac.squads.entry(s).or_default();
            if !eligible || !fight5 || men.len() < 2 || left < 9.0 {
                if q.bounding {
                    st.bound = None;
                    inf.squads[s].bounding = false;
                    inf.order_on_grid(s, kind, p, None, &cfg.infantry, pc);
                }
            } else {
                if st.bound.is_none() {
                    st.bound = Some((1, f32::NEG_INFINITY));
                    lines.push((q.name.clone(), "Sotto tiro: avanziamo a sbalzi!".into()));
                }
                let (phase, t0) = st.bound.unwrap_or((1, 0.0));
                let movers_busy = men.iter().enumerate().filter(|(k, _)| k % 2 == phase).any(|(_, &i)| q.soldiers[i].moving());
                if !(movers_busy && now - t0 < 6.0) {
                    let phase = phase ^ 1;
                    st.bound = Some((phase, now));
                    for (k, &i) in men.iter().enumerate() {
                        let mates = mates_of(&inf, (s, i));
                        let m = &inf.squads[s].soldiers[i];
                        let (pos, y) = (m.pos, m.y);
                        let target = if k % 2 == phase {
                            let threats = threats_for(pos, r.sight_m + 12.0);
                            let d = p - pos;
                            let l = d.length().max(1e-3);
                            let step = l.min(7.0);
                            let f = Field { nav: &inf.nav, pc, eye_m: eye, mates: &mates };
                            let o = Opts { range: 99.0, min_d: 4.0, r: 4.0, walk_k: 0.1, toward: Some(p), prog_k: 1.2, ..Default::default() };
                            best_spot(&f, pos, y, pos + d / l * step, o.r, &threats, &o).map(|b| b.0)
                        } else {
                            None
                        };
                        let Infantry { squads, nav, .. } = &mut *inf;
                        let m = &mut squads[s].soldiers[i];
                        match target {
                            Some(sp) => m.go_to_anew(nav, pc, sp),
                            None => m.path.clear(),
                        }
                        m.march_k = 1.0;
                    }
                }
                inf.squads[s].bounding = true;
                continue;
            }
        }

        // Each man's own sense (js squads.js roleUpkeep).
        let q = &inf.squads[s];
        let marching = !settled && matches!(q.task, Task::Free | Task::Retreat) && !q.follows;
        let task = q.task;
        let order = q.order;
        let leash_on = task == Task::Free && settled && !q.follows && order.is_some();
        for i in men.clone() {
            let q = &inf.squads[s];
            let m = &q.soldiers[i];
            // one sent back to his place in the formation takes no place of his own till he is there
            if m.climbing.is_some() || (m.morale_max > 0.0 && m.morale <= 0.0) || m.job.med.is_some() || m.rejoin {
                continue;
            }
            let kind = cfg.role.get(m.role).map_or("", |d| d.id.as_str()).to_owned();
            let range = cfg.role.get(m.role).map_or(20.0, |d| d.range_m);
            let lv = jobs.as_deref().map_or(0, |j| j.rules.soldier_level(&kind, m.job.rank)) as f32;
            let (pos, y) = (m.pos, m.y);
            let st = *tac.men.entry((s, i)).or_default();

            // The sniper: a high post with a line of fire, in a fight or out of one (js squads.js sniperUpkeep); on the
            // way somewhere he marches with the squad. The covert operative too, whose trades are the sniper's and the
            // scout's (design/ratti-nuove-unita.md §2), but not on «Seguimi»: in the escort he keeps with his squad
            // (the coordinator, 2026-12-24), its post his till he is given an order.
            let sniper_like = cfg.role.get(m.role).is_some_and(|d| d.is("sniper")) && (kind == "sniper" || !q.follows);
            if sniper_like {
                let attack = match task {
                    Task::Attack { foe } => inf.squads.get(foe.0).and_then(|o| o.soldiers.get(foe.1)).filter(|f| f.alive()).map(|f| Threat { at: f.pos, y: f.y, veh: false, heading: 0.0 }),
                    _ => None,
                };
                if marching || (m.moving() && st.snipe_t.is_some_and(|t| now - t < 5.0)) {
                    continue;
                }
                let (mut anchor, mut rr) = (pos, 9.0);
                if q.follows
                    && let Some(t) = tank
                {
                    (anchor, rr) = (t.pos - Vec2::new(t.heading.sin(), t.heading.cos()) * 14.0, 12.0);
                } else if let Some(t) = attack {
                    let d = pos.distance(t.at).max(1.0);
                    let eye_at = |p: Vec2, h: f32| Vec3::new(p.x, h + eye, p.y);
                    if d <= r.sniper_range_m && sees(&inf.nav, eye_at(pos, y), eye_at(t.at, t.y)) {
                        inf.squads[s].soldiers[i].path.clear();
                        tac.men.entry((s, i)).or_default().post = Some(pos);
                        continue;
                    }
                    let keep = d.min(r.sniper_range_m * 0.8);
                    (anchor, rr) = (t.at + (pos - t.at) / d * keep, 12.0);
                } else if let Some((_, p)) = order {
                    (anchor, rr) = (p, if q.sector.is_some() { 1.5 } else { 10.0 });
                }
                let en = attack.or_else(|| threats_for(pos, r.sniper_sight_m).first().copied());
                let close = en.is_some_and(|e| e.at.distance(pos) < r.sniper_standoff_m * 0.6);
                if q.sector.is_some() && settled && !close {
                    tac.men.entry((s, i)).or_default().post.get_or_insert(pos);
                    continue;
                }
                let far = anchor.distance(pos) > rr;
                if !close && !far && st.post.is_some() && st.snipe_t.is_some_and(|t| now - t < 10.0) {
                    continue;
                }
                let mates = mates_of(&inf, (s, i));
                let f = Field { nav: &inf.nav, pc, eye_m: eye, mates: &mates };
                let sp = overwatch_spot(&f, anchor, rr, en, r.sniper_standoff_m, r.sniper_range_m);
                let name = q.name.clone();
                let stm = tac.men.entry((s, i)).or_default();
                stm.snipe_t = Some(now);
                match sp {
                    Some(sp) if sp.distance(pos) > 1.2 => {
                        stm.post = Some(sp);
                        let Infantry { squads, nav, .. } = &mut *inf;
                        let m = &mut squads[s].soldiers[i];
                        m.go_to_anew(nav, pc, sp);
                        // his place now: the squad's march, once there, sends no man back off it (formation.rs)
                        m.fdest = Some(sp);
                        if close {
                            lines.push((name, "Cecchino: troppo vicini, cambio posizione.".into()));
                        }
                    }
                    _ => stm.post = Some(sp.unwrap_or(pos)),
                }
                continue;
            }
            if !r.smart || marching || m.moving() || matches!(task, Task::Ambush { .. } | Task::Attack { .. } | Task::Suppress { .. } | Task::Retreat) {
                continue;
            }
            if !f6[i] || (kind == "mg" && m.job.nest) {
                continue;
            }
            // Arrived where the player sent him: that is his post, better cover only within post_leash of it.
            let leash = if leash_on {
                let key = order.unwrap_or((OrderKind::Move, Vec2::ZERO));
                let stm = tac.men.entry((s, i)).or_default();
                match stm.ord {
                    Some((k, spot)) if k == key => Some(spot),
                    _ => {
                        stm.ord = Some((key, pos));
                        Some(pos)
                    }
                }
            } else {
                None
            };

            // The best spot by role against every threat (js tactics.js soldierPosition).
            if st.cover_t.is_some_and(|t| now - t < r.rethink_s * (1.5 - lv * r.exp_k).max(0.5)) {
                continue;
            }
            if kind == "recruit" && !(m.sup > 0.0 && m.sup_quiet < 3.0) {
                continue;
            }
            let threats = threats_for(pos, r.sight_m + 12.0);
            let Some(&t) = threats.first() else { continue };
            tac.men.entry((s, i)).or_default().cover_t = Some(now);
            let mut o = role_opts(&kind, range, centre.filter(|_| men.len() > 1), &threats);
            o.r += (lv / 3.0).floor();
            o.high_k += lv * r.high_k;
            let mut c0 = pos;
            if let Some(v) = o.flank {
                let side = if ang_diff(v.heading, (pos.x - v.at.x).atan2(pos.y - v.at.y)) >= 0.0 { 1.0 } else { -1.0 };
                let a = v.heading + side * r.at_flank_deg.to_radians();
                let fpt = v.at + Vec2::new(a.sin(), a.cos()) * o.range * 0.7;
                let l = fpt.distance(pos);
                if l > 3.0 {
                    c0 = pos + (fpt - pos) / l * l.min(10.0);
                }
                o.high_k += 0.5;
            }
            if o.min_d > 10.0 {
                let d = t.at - pos;
                let l = d.length().max(1e-3);
                if l < o.min_d {
                    c0 -= d / l * (o.min_d - l);
                }
            }
            if let Some(spot) = leash {
                c0 = spot;
                o.r = o.r.min(r.post_leash_m);
            }
            let mates = mates_of(&inf, (s, i));
            let f = Field { nav: &inf.nav, pc, eye_m: eye, mates: &mates };
            let here = score_spot(&f, pos, y, pos, &threats, &o).unwrap_or(f32::NEG_INFINITY);
            let Some((sp, score)) = best_spot(&f, pos, y, c0, o.r, &threats, &o) else { continue };
            if score < here + r.margin * (1.4 - lv * r.exp_k).max(0.4) || sp.distance(pos) < 1.0 {
                continue;
            }
            let name = q.name.clone();
            let flanking = o.flank.is_some();
            let Infantry { squads, nav, .. } = &mut *inf;
            squads[s].soldiers[i].go_to_anew(nav, pc, sp);
            let sq = tac.squads.entry(s).or_default();
            if sq.msg_t.is_none_or(|t| now - t > 15.0) {
                sq.msg_t = Some(now);
                let line = match kind.as_str() {
                    "mg" => "Mitragliatrice in posizione sul fianco!",
                    "at" if flanking => "Anticarro: lo prendo di fianco!",
                    _ => "Al riparo!",
                };
                lines.push((name, line.into()));
            }
        }
    }
    for (who, line) in lines {
        b.say(&who, &line);
    }
}
