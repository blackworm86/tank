//! The Horde's commander on the stage (design/percezione-informazione.md §8, step P10): the places marked on the map,
//! read from the [`MapLand`] every mode has (the camps, the ambush posts, the bridges and the fords of the main road,
//! the old raider wall, the dam, the villages, the heights); the deployment once the mission's bands stand (after the
//! campaign's sector is set up, in a campaign); the radio post, a structure of the Horde with its title, whose fall
//! cuts the commander off. The rules are in [`crate::systems::command`], the orders travel in
//! [`crate::systems::combat::Battle`].

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    systems::{
        StartPos,
        combat::Battle,
        command::{Command, Place, PlaceKind, worth},
        infantry::Infantry,
        mission::Mission,
        pathing::{NavGrid, TOP_GROUND},
    },
    world::{MapLand, VoxelMap, plot::SiteKind},
};

use super::{Fleet, Spawn};

/// A camp this near a camp site is that site's camp, metres.
pub const CAMP_SAME_M: f32 = 12.0;

/// The radio post's title: what the stage's Horde structure is called, and how its fall is told.
pub const RADIO_TITLE: &str = "POSTO RADIO";
/// The radio post's title on the stage of a radio relay of the Horde's (design/ia-generale.md §3.1, step G6c): the
/// relay is that stage's radio post.
pub const RELAY_TITLE: &str = "PONTE RADIO";

/// Whether a vehicle's `title` is the radio post's, a relay's too.
pub fn is_radio(title: Option<&str>) -> bool {
    matches!(title, Some(RADIO_TITLE | RELAY_TITLE))
}

/// What the radio post of a stage is called, by what the map made: a relay's where the stage has one.
pub fn radio_title(made: &crate::world::kit::Made) -> &'static str {
    if made.relay.is_some() { RELAY_TITLE } else { RADIO_TITLE }
}

/// The places marked on a stage (§8.2), each worth more the nearer it lies to the road from `start` to `exit`, each
/// looking toward the start (an ambush, along its own bearing). `camps` are the camps the stage really has, those
/// born by the way too (design/ia-generale.md §2.1: every camp is a place); the villages, `town_max` of them at most,
/// those worth most.
pub fn places(cfg: &GameConfig, land: &MapLand, map: &VoxelMap, nav: &NavGrid, start: Vec2, exit: Vec2, camps: &[Vec2]) -> Vec<Place> {
    let k = &cfg.ai.command;
    let mut out: Vec<(PlaceKind, Vec2, Option<f32>)> = Vec::new();
    let centre = |x: i32, z: i32| Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
    for s in &land.sites {
        // a raider camp; a friendly outpost is no place of the Horde's (design/ia-generale.md §1.2)
        if s.kind == SiteKind::Camp {
            out.push((PlaceKind::Camp, centre(s.x, s.z), None));
        }
    }
    for &c in camps {
        if !out.iter().any(|o| o.0 == PlaceKind::Camp && o.1.distance(c) < CAMP_SAME_M) {
            out.push((PlaceKind::Camp, c, None));
        }
    }
    for a in &land.ambushes {
        out.push((PlaceKind::Ambush, Vec2::new(a[0], a[1]), Some(a[2])));
    }
    for br in &land.bridges {
        out.push((PlaceKind::Choke, (Vec2::from(br.a) + Vec2::from(br.b)) * 0.5, None));
    }
    // the fords of the main road: each run of its cells under water, at its middle
    let mut run: Vec<Vec2> = Vec::new();
    for c in land.roads.main.iter().map(Some).chain(std::iter::once(None)) {
        let p = c.map(|c| centre(c[0], c[1]));
        let wet = p.is_some_and(|p| map.ground_at(p.x, p.y).is_some_and(|g| g.water_m > k.ford_m));
        if let (true, Some(p)) = (wet, p) {
            run.push(p);
        } else if !run.is_empty() {
            out.push((PlaceKind::Choke, run[run.len() / 2], None));
            run.clear();
        }
    }
    if let Some(w) = &land.first_wall {
        out.push((PlaceKind::Checkpoint, centre(w.at[0], w.at[1]), None));
    }
    if let Some(d) = &land.dam {
        out.push((PlaceKind::Dam, Vec2::new(d.gate[0], d.gate[2]), None));
    }
    // the villages: `town_min` buildings or more within `town_r_m` of one
    let blds: Vec<Vec2> = land.buildings.iter().map(|b| Vec2::new(b.x0 as f32 + b.w as f32 * 0.5, b.z0 as f32 + b.d as f32 * 0.5)).collect();
    let mut taken = vec![false; blds.len()];
    let mut towns: Vec<Vec2> = Vec::new();
    for i in 0..blds.len() {
        if taken[i] {
            continue;
        }
        let near: Vec<usize> = (0..blds.len()).filter(|&j| !taken[j] && blds[j].distance(blds[i]) <= k.town_r_m).collect();
        if near.len() >= k.town_min as usize {
            near.iter().for_each(|&j| taken[j] = true);
            towns.push(near.iter().map(|&j| blds[j]).sum::<Vec2>() / near.len() as f32);
        }
    }
    // a city is all blocks: only those worth most are places, the blocks by the road
    towns.sort_by(|a, b| worth(*b, start, exit, k.value_m).total_cmp(&worth(*a, start, exit, k.value_m)));
    towns.truncate(k.town_max as usize);
    out.extend(towns.into_iter().map(|p| (PlaceKind::Town, p, None)));
    // the heights: open ground `rise_m` over the ring `rise_ring_m` round it, the highest first, `rises_max` of them
    let ground = |p: Vec2| nav.cell_at(p).filter(|&c| nav.made[nav.idx_of(c)] == TOP_GROUND && nav.bld_at(c) == 0).map(|c| nav.top_at(c));
    let step = k.rise_ring_m * 0.5;
    let n = (map.side_m() / step) as i32;
    let mut rises: Vec<(f32, Vec2)> = Vec::new();
    for i in 1..n {
        for j in 1..n {
            let p = Vec2::new(i as f32 * step, j as f32 * step);
            let Some(h) = ground(p) else { continue };
            let ring: Vec<f32> = (0..8).filter_map(|a| ground(p + Vec2::from_angle(a as f32 * std::f32::consts::FRAC_PI_4) * k.rise_ring_m)).collect();
            if ring.len() < 6 {
                continue;
            }
            let prom = h - ring.iter().sum::<f32>() / ring.len() as f32;
            if prom >= k.rise_m {
                rises.push((prom, p));
            }
        }
    }
    rises.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut kept: Vec<Vec2> = Vec::new();
    for (_, p) in rises {
        if kept.len() >= k.rises_max as usize {
            break;
        }
        if kept.iter().all(|q| q.distance(p) >= k.rise_ring_m * 2.0) {
            kept.push(p);
        }
    }
    out.extend(kept.into_iter().map(|p| (PlaceKind::Rise, p, None)));
    out.into_iter()
        .map(|(kind, at, face)| Place { kind, at, face: face.unwrap_or_else(|| (start - at).x.atan2((start - at).y)), value: worth(at, start, exit, k.value_m) })
        .collect()
}

/// The commander of the stage takes its bands (§8.4): its level from the battle's, its places, the deployment applied.
/// Returns where its radio post stands, for the Horde's structure.
pub fn take_command(cfg: &GameConfig, b: &mut Battle, inf: &mut Infantry, places: Vec<Place>, start: Vec2, exit: Vec2) -> Option<Vec2> {
    take_command_at(cfg, b, inf, places, start, exit, None)
}

/// [`take_command`] on a stage where the Horde has a base at `base` (design/ia-generale.md §4, step G5c): the camp
/// there ([`base_place`]) is the place worth most, so the reserve waits by it, and the radio post stands in it. The
/// places nearer the place the Horde keeps off ([`Battle::keep_off`]) than its clearance are no places of the
/// general's, its camps and depots apart.
pub fn take_command_at(cfg: &GameConfig, b: &mut Battle, inf: &mut Infantry, places: Vec<Place>, start: Vec2, exit: Vec2, base: Option<Vec2>) -> Option<Vec2> {
    take_command_sited(cfg, b, inf, places, start, exit, base, None)
}

/// [`take_command_at`], on a stage with a radio relay by the camp at `relay` (step G6c): with no base, the radio post
/// is the camp there, which is no base for that (worth what it was, no reserve by it).
#[allow(clippy::too_many_arguments)]
pub fn take_command_sited(cfg: &GameConfig, b: &mut Battle, inf: &mut Infantry, mut places: Vec<Place>, start: Vec2, exit: Vec2, base: Option<Vec2>, relay: Option<Vec2>) -> Option<Vec2> {
    let r = crate::systems::combat::Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    if let Some((off, clear)) = b.keep_off {
        places.retain(|p| matches!(p.kind, PlaceKind::Camp | PlaceKind::Depot) || p.at.distance(off) >= clear);
    }
    let fob = base.and_then(|at| base_place(&mut places, at));
    let post = fob.or_else(|| relay.and_then(|at| camp_at(&places, at)));
    let cmd = Command { level: b.cmd_level.max(1), pressure: b.cmd_pressure, places, start, exit, fob, radio_post: post, ..Default::default() };
    b.deploy_command(&r, inf, cmd);
    let c = b.command.as_ref()?;
    println!(
        "rustline comandante: livello {}, {} luoghi, {} bande schierate, posto radio {:?}",
        c.level,
        c.places.len(),
        c.tasks.iter().filter(|t| t.is_some()).count(),
        c.radio_post.map(|p| c.places[p].at)
    );
    c.radio_post.map(|p| c.places[p].at)
}

/// The place of the Horde's base at `at` among `places`: the camp nearest it within [`CAMP_SAME_M`], made the place
/// worth most (just over the best of the others). `None`: no camp stands there.
pub fn base_place(places: &mut [Place], at: Vec2) -> Option<usize> {
    let p = camp_at(places, at)?;
    let top = places.iter().map(|x| x.value).fold(0.0, f32::max);
    places[p].value = top + BASE_WORTH;
    Some(p)
}

/// The camp among `places` that stands at `at`: the nearest within [`CAMP_SAME_M`].
pub fn camp_at(places: &[Place], at: Vec2) -> Option<usize> {
    (0..places.len()).filter(|&p| places[p].kind == PlaceKind::Camp && places[p].at.distance(at) <= CAMP_SAME_M).min_by(|&a, &b| places[a].at.distance(at).total_cmp(&places[b].at.distance(at)))
}

/// How much more than the best of the other places the Horde's base is worth to its general.
const BASE_WORTH: f32 = 0.1;

/// Once the mission's bands stand (and, in a campaign, once its sector is set up): the commander deploys and its radio
/// post is set down. Once a stage. Not in the `--ai` laboratory, whose runs move their bands by hand.
#[allow(clippy::type_complexity)]
pub fn deploy_commander(
    cfg: Res<GameConfig>,
    (map, land, start): (Option<Res<VoxelMap>>, Option<Res<MapLand>>, Option<Res<StartPos>>),
    (inf, battle, mission): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<Res<Mission>>),
    (campaign, play): (Option<Res<crate::campaign::CampaignRun>>, Option<Res<crate::campaign::sector::SectorPlay>>),
    mut fleet: ResMut<Fleet>,
    mode: Option<Res<crate::core::RunMode>>,
) {
    if mode.is_some_and(|m| matches!(*m, crate::core::RunMode::Ai { .. })) {
        return;
    }
    let (Some(map), Some(mut inf), Some(mut b), Some(m)) = (map, inf, battle, mission) else { return };
    if b.command.is_some() || (campaign.is_some() && !play.as_ref().is_some_and(|p| p.ready)) {
        return;
    }
    let site = |l: &MapLand| l.sites.iter().find(|s| s.kind == SiteKind::Start).map(|s| Vec2::new(s.x as f32 + 0.5, s.z as f32 + 0.5));
    let start = start.map(|s| s.0).or_else(|| land.as_deref().and_then(site)).unwrap_or(m.patrol);
    let camps: Vec<Vec2> = play.as_ref().map_or(Vec::new(), |p| p.camps.iter().map(|c| c.at).collect());
    let places = land.as_deref().map_or(Vec::new(), |l| places(&cfg, l, &map, &inf.nav, start, m.exit, &camps));
    // the Horde's base, on a stage that has one: the middle of its yard on the map
    let cell = |c: [i32; 2]| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5);
    let base = land.as_deref().and_then(|l| l.made.base).map(cell);
    // its radio relay, on a stage that has one: the radio post stands by its antenna and carries its name (§3.1)
    let relay = land.as_deref().and_then(|l| l.made.relay).map(cell);
    let title = land.as_deref().map_or(RADIO_TITLE, |l| radio_title(&l.made));
    if let Some(at) = take_command_sited(&cfg, &mut b, &mut inf, places, start, m.exit, base, relay) {
        let at = land.as_deref().map_or(at, |l| radio_spot(&l.made, at));
        let tier = b.cmd_level.max(1);
        fleet.ask(Spawn { kind: "depot".into(), at, spread: 0.0, tier, band: None, wps: vec![at], alert: None, hp_k: 1.0, title: Some(title.into()) });
    }
}

/// Where the radio post of the place at `at` is set down: on the spot the map keeps for it by its camp
/// (crate::world::sites::post_pads) the nearest within [`CAMP_SAME_M`], else at `at` itself. The place stays the camp's.
pub fn radio_spot(made: &crate::world::kit::Made, at: Vec2) -> Vec2 {
    let cell = |c: [i32; 2]| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5);
    made.posts.iter().flatten().map(|&c| cell(c)).filter(|p| p.distance(at) <= CAMP_SAME_M).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))).unwrap_or(at)
}

/// The radio post fallen: the commander is cut off (no order more, §8.4), said once. Not once the post is ours,
/// taken whole (design/ia-generale.md Q15).
pub fn cut_commander(fleet: Res<Fleet>, battle: Option<ResMut<Battle>>) {
    let Some(mut b) = battle else { return };
    let Some(c) = b.command.as_ref() else { return };
    if c.cut || c.radio_taken() || c.radio_post.is_none() || !fleet.fallen(RADIO_TITLE) || !fleet.fallen(RELAY_TITLE) {
        return;
    }
    if b.radio_down() {
        println!("rustline comandante: posto radio distrutto");
    }
}

/// A depot of the Horde's stands at `at` and the general has no place for it: none of its depots' places within
/// [`CAMP_SAME_M`] (one depot a place).
fn unmarked(c: &Command, at: Vec2) -> bool {
    !c.places.iter().any(|p| p.kind == PlaceKind::Depot && p.at.distance(at) <= CAMP_SAME_M)
}

/// The general's depots still its own with none of the depots `alive` standing by them any more: blown up.
fn blown(c: &Command, alive: &[Vec2]) -> Vec<usize> {
    (0..c.places.len()).filter(|&p| c.places[p].kind == PlaceKind::Depot && !c.lost(p) && !alive.iter().any(|a| a.distance(c.places[p].at) <= CAMP_SAME_M)).collect()
}

/// The Horde's depots as the general's structures (design/ia-generale.md §4, §4.1): each of those standing on the
/// field at `alive` is a place of its own, marked the first time it is seen there; a depot's place with none standing
/// by it any more has been blown up ([`Battle::depot_down`]).
pub fn watch_depots(cfg: &GameConfig, b: &mut Battle, alive: &[Vec2]) {
    let Some(c) = b.command.as_mut() else { return };
    for &at in alive {
        if unmarked(c, at) {
            let face = (c.start - at).x.atan2((c.start - at).y);
            c.places.push(Place { kind: PlaceKind::Depot, at, face, value: worth(at, c.start, c.exit, cfg.ai.command.value_m) });
        }
    }
    for p in blown(c, alive) {
        println!("rustline comandante: deposito distrutto (luogo {p})");
        b.depot_down(p);
    }
}

/// Each frame, once the commander has deployed: its depots from the fleet ([`watch_depots`]), every vehicle of the
/// kind `depot` alive on the field but the radio post's. The battle is touched only when one is new or gone.
pub fn depots(cfg: Res<GameConfig>, fleet: Res<Fleet>, battle: Option<ResMut<Battle>>) {
    let Some(mut b) = battle else { return };
    let (Some(c), Some(kind)) = (b.command.as_ref(), fleet.def("depot")) else { return };
    let alive: Vec<Vec2> = fleet.vehs.iter().filter(|v| v.kind == kind && v.hit.alive() && !is_radio(v.title.as_deref())).map(|v| v.d.pos).collect();
    if alive.iter().any(|&a| unmarked(c, a)) || !blown(c, &alive).is_empty() {
        watch_depots(&cfg, &mut b, &alive);
    }
}
