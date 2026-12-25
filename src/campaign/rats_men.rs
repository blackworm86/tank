//! The Desert Rats' super specialists on a stage (design/ratti-nuove-unita.md §2: «sono soldati dei Ratti, che li
//! schierano in battaglia»; the director, 2026-12-24, «Approvo»): the soldier in powered armour with two of their
//! technicians, or the covert operative alone. Friends, the Rats field him with us; hostile, against us; neutral,
//! nobody. As rare as their hulls and in their place, never beside one: of the stages the hulls' rule
//! ([`crate::horde::rats::pick`]) gives them, `factions.specialist_share` have a specialist ([`fields`]).
//!
//! - **Against us** they are a band of the raiders' side: the armour toward the exit, as a hull; the operative on the
//!   highest ground that sees the road ([`perch`]). The radio tells of either as the stage starts.
//! - **With us** they are a ward of ours, not under our orders: they come down by the tank and keep by it ([`follow`]).
//!
//! The Rats turned hostile during the stage, the man turns with them.
//!
//! The hostile operative is all but unseen till he fires (his optical camouflage, [`Battle::cloaked`]: seen as a man
//! still in a bush is, close or by a scout). It is a fair fight: the radio says he is about; every shot of his leaves
//! where it came from on the field and the minimap ([`shot`]), and the radio tells its hour and distance; and for
//! `cloak_shown_s` after it he is seen as anyone.

use bevy::prelude::*;

use super::{
    CampaignRun, ScreenMode,
    dice::Dice,
    encounters::{Stance, stance, take_stance},
    gifts::{KINDS, RATS},
    intel::clock_to,
    sector::SectorPlay,
};
use crate::{
    config::GameConfig,
    content::data::Content,
    horde::rats::{RatsRules, pick},
    presentation::{
        minimap::{MiniMark, MiniMarks},
        notice_view::{Ghost, Ghosts},
    },
    systems::{
        ai::Post,
        combat::{Battle, sees},
        infantry::{Infantry, OrderKind, Side, Squad},
        jobs::formed,
        mission::{Mission, Outcome},
        pathing::{NavGrid, PathCfg},
        tank::Tank,
    },
    world::VoxelMap,
};

/// The salt of the specialists' dice on a sector's seed.
const ROLL: u32 = 0x5bec_1a15;
/// The trade of the technicians who go with the armour, as the enclave's militia has them (`faction.ratti.militia`).
const TECHNICIAN: &str = "scout";

/// Who the Rats field on a stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fields {
    /// A hull, if its own rule gives one (`rats::field_in_sector`).
    Hull,
    /// This super specialist.
    Man(&'static str),
    /// Nobody: the stage was a specialist's, and his dice said no.
    Nobody,
}

/// Who the Rats field on the stage of seed `seed`, `share` of the time a specialist in a hull's place: the hulls' own
/// odds ([`pick`]), so that the Rats are met as often as before.
pub fn fields(r: &RatsRules, share: f64, stage: u32, rats_sector: bool, seed: u32) -> Fields {
    let mut d = Dice::new(seed ^ ROLL);
    if d.next() >= share {
        return Fields::Hull;
    }
    if pick(r, stage, rats_sector, &mut || d.next() as f32).is_none() {
        return Fields::Nobody;
    }
    Fields::Man(if d.next() < 0.5 { KINDS[0] } else { KINDS[1] })
}

/// Where the hostile operative waits: the highest ground a man stands on within `reach_m` of the road's stretch from
/// 45% to 80% of the way, that sees that stretch over a man's head; on ground all alike the farthest from the road. `None` where nobody
/// can stand.
pub fn perch(nav: &NavGrid, pc: &PathCfg, road: &[Vec2], eye_m: f32, reach_m: f32) -> Option<(Vec2, f32)> {
    let last = road.len().checked_sub(1)?;
    let mut best: Option<(f32, Vec2, f32)> = None;
    for k in 0..=7 {
        let on = road[((0.45 + 0.05 * k as f32) * last as f32) as usize];
        let Some(base) = nav.cell_at(on).map(|c| nav.top[nav.idx_of(c)]) else { continue };
        for a in 0..16 {
            for ring in 1..=4 {
                let far = reach_m * ring as f32 / 4.0;
                let p = on + Vec2::from_angle(a as f32 * std::f32::consts::TAU / 16.0) * far;
                let Some(c) = nav.cell_at(p).filter(|&c| nav.standable(c, pc)) else { continue };
                let (at, y) = (nav.centre(c), nav.top[nav.idx_of(c)]);
                if !sees(nav, Vec3::new(at.x, y + eye_m, at.y), Vec3::new(on.x, base + eye_m, on.y)) {
                    continue;
                }
                let score = y - base + far * 0.01;
                if best.is_none_or(|b| score > b.0 + 1e-4) {
                    best = Some((score, at, y));
                }
            }
        }
    }
    best.map(|b| (b.1, b.2))
}

/// A specialist of the Rats' on the stage.
#[derive(Clone, Debug, PartialEq)]
pub struct RatsMan {
    /// His squad on the field.
    pub squad: usize,
    /// Which of the two he is.
    pub kind: &'static str,
    /// The next look at where the tank is, fight seconds.
    pub next: f32,
    /// His last shot at us: from where, when (fight seconds).
    pub shot: Option<(Vec2, f32)>,
}

/// The specialist `kind` on the field at `at`, the armour with `mates` technicians: `st` friendly a ward of ours, hostile
/// a band of the raiders' side whose post it is. His squad; `None` when there is nowhere to stand or the settings have no such role.
#[allow(clippy::too_many_arguments)]
pub fn put(cfg: &GameConfig, cat: &super::catalog::Catalog, map: &VoxelMap, inf: &mut Infantry, b: &mut Battle, kind: &'static str, st: Stance, at: Vec2, mates: usize) -> Option<usize> {
    let n = if kind == KINDS[0] { 1 + mates } else { 1 };
    let s = inf.spawn_band(map, &cfg.infantry, &cfg.role, &cfg.pathing, at, TECHNICIAN, n, cfg.infantry.hp, Side::Player).ok()?;
    let man = &inf.squads[s].soldiers[0];
    let Some(mut him) = formed(cfg, &cat.jobs, kind, man.pos, man.y, 0.0) else {
        inf.squads.pop();
        return None;
    };
    him.face = man.face;
    let q: &mut Squad = &mut inf.squads[s];
    q.soldiers[0] = him;
    (q.name, q.named, q.faction, q.ward, q.num) = (cat.t(&format!("unit.{kind}.name")), true, Some(RATS.to_owned()), true, 0);
    if let Some(bi) = take_stance(&cfg.ai, inf, b, s, st) {
        // a post of their own, not a band for the Horde's general to send about; the operative does not leave his high
        // ground for a chase
        let band = &mut b.bands[bi];
        band.post = Post::Camp;
        band.homes = inf.squads[s].soldiers.iter().map(|m| m.pos).collect();
        band.ordered = kind == KINDS[1];
    }
    Some(s)
}

/// Where the ward at `at` goes to keep by our tank at `tank` facing `heading`: behind it by `near_m`, once it is more
/// than `far_m` away; `None` while it is near.
pub fn follow(at: Vec2, tank: Vec2, heading: f32, near_m: f32, far_m: f32) -> Option<Vec2> {
    (at.distance(tank) > far_m).then(|| tank - Vec2::new(heading.sin(), heading.cos()) * near_m * 0.6)
}

/// As the stage is set down ([`super::sector::setup`]): who the Rats field; a specialist put on the field and told on
/// the radio. `true` when the stage is still a hull's.
#[allow(clippy::too_many_arguments)]
pub fn set_down(cfg: &GameConfig, run: &CampaignRun, c: &Content, map: &VoxelMap, inf: &mut Infantry, b: &mut Battle, play: &mut SectorPlay, road: &[Vec2], tank: Vec2, exit: Vec2) -> bool {
    let (cat, node) = (&run.cat, &run.camp().nodes[run.save.node]);
    let who = match forced(run) {
        Some(k) => Fields::Man(k),
        None => fields(&RatsRules::from_content(c), cat.r("factions.specialist_share"), u32::from(node.col), node.faction.as_deref() == Some(RATS), run.save.sector_seed() as u32),
    };
    let kind = match who {
        Fields::Hull => return true,
        Fields::Nobody => return false,
        Fields::Man(k) => k,
    };
    let st = stance(cat, run.camp(), RATS);
    let at = match st {
        Stance::Neutral => return false,
        Stance::Friend => tank - (exit - tank).normalize_or_zero() * 8.0,
        Stance::Hostile if kind == KINDS[1] => {
            let straight: Vec<Vec2> = (0..=40).map(|k| tank.lerp(exit, k as f32 / 40.0)).collect();
            // (the road from our side on: its points run either way)
            let mut way = if road.len() > 20 { road.to_vec() } else { straight };
            if way.first().zip(way.last()).is_some_and(|(a, z)| a.distance(tank) > z.distance(tank)) {
                way.reverse();
            }
            perch(&inf.nav, &cfg.pathing, &way, cfg.combat.eye_m, cat.r("factions.operative_reach_m") as f32).map_or(tank.lerp(exit, 0.6), |p| p.0)
        }
        Stance::Hostile => tank.lerp(exit, 0.75),
    };
    let Some(squad) = put(cfg, cat, map, inf, b, kind, st, at, cat.r("factions.armour_mates").round().max(0.0) as usize) else { return false };
    let key = format!("unit.{kind}.{}", if st == Stance::Friend { "ally_say" } else { "foe_say" });
    b.say("Radio", &cat.t(&key));
    println!("rustline campagna: i Ratti schierano {kind} ({st:?}) a {:.0}", inf.squads[squad].soldiers[0].pos);
    play.rats_man = Some(RatsMan { squad, kind, next: 0.0, shot: None });
    false
}

/// A shot of the operative `man`'s not told yet at fight second `now`: the last of `fired_ago` seconds ago, newer than the
/// one known. When it was.
pub fn shot(man: &RatsMan, now: f32, fired_ago: f32) -> Option<f32> {
    let t = now - fired_ago;
    (fired_ago.is_finite() && man.shot.is_none_or(|s| t > s.1 + 0.05)).then_some(t)
}

/// Each frame of the stage: the hostile operative's shots, where each came from.
pub fn shots(run: Res<CampaignRun>, battle: Option<ResMut<Battle>>, inf: Option<Res<Infantry>>, mut play: ResMut<SectorPlay>, tanks: Query<&Tank>, ghosts: Option<ResMut<Ghosts>>, marks: Option<ResMut<MiniMarks>>) {
    let (Some(mut b), Some(inf), Ok(t)) = (battle, inf, tanks.single()) else { return };
    let Some(man) = play.rats_man.clone().filter(|x| x.kind == KINDS[1]) else { return };
    let Some(q) = inf.squads.get(man.squad).filter(|q| q.side == Side::Raider) else { return };
    let Some(him) = q.soldiers.first() else { return };
    if let Some(at) = shot(&man, b.t, b.fired_ago(man.squad, 0)) {
        if let Some(x) = play.rats_man.as_mut() {
            x.shot = Some((him.pos, at));
        }
        b.say("Radio", &format!("Colpo di railgun! A ore {}, {:.0} m.", clock_to(t.pos, t.heading, him.pos), him.pos.distance(t.pos)));
        if let Some(mut g) = ghosts {
            g.list.retain(|g| g.squad != man.squad);
            g.list.push(Ghost { squad: man.squad, man: 0, at: him.pos, y: him.y, t: b.t });
        }
    }
    // where his last shot came from, on the minimap while it is fresh
    if let (Some((at, when)), Some(mut marks)) = (man.shot, marks)
        && b.t - when < run.cat.r("factions.operative_mark_s") as f32
    {
        marks.next.push(MiniMark::Ring { at, r: 6.0, col: Color::srgb(1.0, 0.35, 0.25) });
    }
}

/// A look at one of them: `RUSTLINE_AUTO_RATS_MAN=<kind>` in an automatic run.
fn forced(run: &CampaignRun) -> Option<&'static str> {
    run.auto.as_ref()?;
    let v = std::env::var("RUSTLINE_AUTO_RATS_MAN").ok()?;
    KINDS.into_iter().find(|k| *k == v)
}

/// Each frame of the stage: an ally keeps by our tank, a look every two seconds; the Rats turned hostile, he turns on
/// us.
pub fn step(cfg: Res<GameConfig>, run: Res<CampaignRun>, content: Option<Res<Content>>, (map, mission, battle, inf): (Option<Res<VoxelMap>>, Option<Res<Mission>>, Option<ResMut<Battle>>, Option<ResMut<Infantry>>), mut play: ResMut<SectorPlay>, tanks: Query<&Tank>) {
    let (Some(map), Some(m), Some(mut b), Some(mut inf), Some(c)) = (map, mission, battle, inf, content) else { return };
    let Some(man) = play.rats_man.clone().filter(|x| b.t >= x.next) else { return };
    if run.screen != ScreenMode::Shut || m.outcome != Outcome::Playing || inf.squads.get(man.squad).is_none_or(|q| q.side != Side::Player) {
        return;
    }
    if let Some(x) = play.rats_man.as_mut() {
        x.next = b.t + 2.0;
    }
    if stance(&run.cat, run.camp(), RATS) == Stance::Hostile {
        take_stance(&cfg.ai, &mut inf, &mut b, man.squad, Stance::Hostile);
        b.say(&run.cat.t("faction.ratti.short"), "Fine dell'accordo. A terra!");
        return;
    }
    let Ok(t) = tanks.single() else { return };
    let Some(at) = inf.squads[man.squad].soldiers.iter().find(|x| x.alive()).map(|x| x.pos) else { return };
    let r = RatsRules::from_content(&c);
    if let Some(to) = follow(at, t.pos, t.heading, r.ally_near_m, r.ally_far_m) {
        inf.order(&map, man.squad, OrderKind::Move, to, None, &cfg.infantry, &cfg.pathing);
    }
}
