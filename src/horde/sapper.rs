//! The Horde's engineers at work (design/ia-generale.md §2.9, step G2b, its first part: the mine and the barrier).
//! A band of engineers (its role [`BandRole::Engineers`], its engineer the `r_eng`) takes a work by the stage's alert
//! ([`next_work`]): at quiet a mine on the main road on the way the player comes; in alarm and later its barrier
//! first, then its mines, up the main road from the player's latest report toward the exit (`eng_ahead_m`). The spot
//! ([`road_spot`]) is never within `eng_mine_clear_m` of one of ours known nor `eng_gap_m` of another of their works.
//! The band walks there and the engineer steps onto the spot (from `eng_step_m` off); kneeling and still within
//! `eng_work_m` of it, he works `eng_mine_s` for a mine (the Horde's anti-tank mine, [`Mine::laid`]) or
//! `eng_barrier_s` for a barrier (two hedgehogs across the road, [`LateProps`]); his riflemen cover him, and only his
//! band falling back stops the work. Each engineer carries `eng_mines_carried` mines and makes one barrier; a stage
//! has `eng_mines_max` of their mines at most. The engineer down, the work in hand is lost and the band fights on as
//! riflemen.
//!
//! Before the road's works come two others ([`first_work`]): from `eng_breach_level`, in battle or a crisis, a charge
//! set `eng_breach_off_m` short of ours in cover where they are reported ([`breach_spot`]), going off after
//! `eng_breach_fuse_s`; in a crisis the bridge of the player's way wired ([`bridge_spot`]), blown when ours are reported
//! within `eng_bridge_blow_m` and never with the tank on it ([`bridge_blows`]), its nearest span cut ([`cut_span`]).
//! At quiet with nothing else left, their nest of sandbags at their post ([`nest_due`]). The narrows come first on the
//! road ([`work_spot`]); in a crisis the way into the last structure ([`work_from`]); past the quiet each work is an
//! order our radio may catch, and one of ours seeing the engineer at a mine lays it marked.
//!
//! The rules are pure ([`next_work`], [`first_work`], [`nest_due`], [`road_spot`], [`work_spot`], [`work_from`],
//! [`breach_spot`], [`bridge_spot`], [`bridge_blows`], [`barrier_props`]): tests/general_sapper.rs.

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    systems::{
        ai::{BandState, Post},
        charges::{Charge, Charges},
        combat::{Battle, Rules, seen_by_player},
        command::{Alert, BandRole, PlaceKind},
        infantry::{Infantry, Side, ground_y},
        jobs::{Jobs, place_bags},
        minefield::{Mine, Mines},
        mission::Mission,
    },
    world::{
        MapLand, VoxelMap,
        plot::{Prop, PropKind, SiteKind},
    },
};

/// A work of the engineers'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// An anti-tank mine on the road.
    Mine,
    /// Two hedgehogs across the road: the tank does not pass, men do.
    Barrier,
    /// A nest of sandbags at their post, at quiet with no mine left to lay.
    Nest,
    /// From `eng_breach_level`, in battle: a charge against the cover where ours stand; it goes off `eng_breach_fuse_s`
    /// after it is set.
    Breach,
    /// In a crisis: a charge on the bridge of the player's way, blown when ours are reported near it.
    Bridge,
}

/// The engineers' works that come before the road's (§2.9): from `breach_level` in battle or a crisis the charge on
/// the cover where ours stand, at `breach` when one is found (and theirs not spent); in a crisis the bridge of the
/// player's way, at `bridge` (theirs not spent). Else `None`, and [`next_work`] says.
pub fn first_work(alert: Alert, level: u8, breach_level: u8, breach: Option<Vec2>, bridge: Option<Vec2>) -> Option<(Work, Vec2)> {
    match (alert, breach, bridge) {
        (Alert::Battle | Alert::Crisis, Some(at), _) if level >= breach_level => Some((Work::Breach, at)),
        (Alert::Crisis, _, Some(at)) => Some((Work::Bridge, at)),
        _ => None,
    }
}

/// At quiet, with nothing of [`next_work`] left, their nest at their post, once.
pub fn nest_due(alert: Alert, road_work: Option<Work>, nest_made: bool) -> bool {
    alert == Alert::Quiet && road_work.is_none() && !nest_made
}

/// Where an engineer at `eng` sets his charge on the cover where ours stand: of `known` (where ours are reported) the
/// one nearest him with one of ours in cover (`in_cover`) within `near_m` of it; the charge `off_m` short of that man,
/// on his side. `None` without one.
pub fn breach_spot(eng: Vec2, known: &[Vec2], in_cover: &[Vec2], near_m: f32, off_m: f32) -> Option<Vec2> {
    known
        .iter()
        .filter_map(|&k| in_cover.iter().copied().filter(|m| m.distance(k) <= near_m).min_by(|a, b| a.distance(k).total_cmp(&b.distance(k))))
        .min_by(|a, b| a.distance(eng).total_cmp(&b.distance(eng)))
        .map(|m| m + (eng - m).normalize_or(Vec2::X) * off_m)
}

/// The bridge of the player's way (§2.9): walking the main road `road` from his latest report `from` toward the
/// `exit`, the middle of the first bridge (of `bridges`, their middles) within `near_m` of it. `None` without one.
pub fn bridge_spot(road: &[Vec2], from: Vec2, exit: Vec2, bridges: &[Vec2], near_m: f32) -> Option<Vec2> {
    road_walk(road, from, exit).into_iter().find_map(|(_, p)| bridges.iter().copied().find(|b| b.distance(p) <= near_m))
}

/// The Horde's bridge charge cuts the span of `map` nearest `at` (a zone «ponte»): its built voxels cleared, committed
/// with `skip` boxes; the bridges' watch ([`crate::world::bridges::Spans`]) then lays its rubble in the river, a ford
/// of wreckage. A blast alone does not bring a concrete span down (its toughness), the cut does. How many voxels went.
pub fn cut_span(map: &mut VoxelMap, at: Vec2, skip: usize) -> usize {
    let vm = map.voxel_m;
    let mid = |z: &crate::world::collapse::Zone| Vec2::new((z.lo[0] + z.hi[0]) as f32 * 0.5 * vm, (z.lo[2] + z.hi[2]) as f32 * 0.5 * vm);
    let Some(z) = map.zones.iter().filter(|z| z.name == "ponte").min_by(|a, b| mid(a).distance(at).total_cmp(&mid(b).distance(at))).cloned() else {
        return 0;
    };
    let mut n = 0;
    for zz in z.lo[2]..z.hi[2] {
        for y in z.lo[1]..z.hi[1] {
            for x in z.lo[0]..z.hi[0] {
                if map.world.is_built(map.world.get(x, y, zz).0) && map.world.set(x, y, zz, 0, 0).is_ok() {
                    n += 1;
                }
            }
        }
    }
    map.world.commit(skip);
    n
}

/// A charge wired on a bridge at `at` (its deck `half_m` long each side) goes off when one of ours is reported within
/// `blow_m` of it (`ours`), never with our tank (at `tank`) on the deck.
pub fn bridge_blows(at: Vec2, half_m: f32, ours: &[Vec2], tank: Vec2, blow_m: f32) -> bool {
    tank.distance(at) > half_m + 2.0 && ours.iter().any(|o| o.distance(at) <= blow_m)
}

/// The engineers' next work at `alert`: `carried` mines still on them, `laid` on the stage of `max`, their barrier
/// made or not. At quiet only mines; from the alarm on the barrier first. `None`: nothing left to do.
pub fn next_work(alert: Alert, carried: u32, laid: u32, max: u32, barrier_made: bool) -> Option<Work> {
    let mine = (carried > 0 && laid < max).then_some(Work::Mine);
    match alert {
        Alert::Quiet => mine,
        _ if !barrier_made => Some(Work::Barrier),
        _ => mine,
    }
}

/// Where on the main road `road` (its points in order) a work goes: from the point nearest `from`, along the road
/// toward its end nearer `toward`, the first point at least `ahead_m` on that is `clear_m` or more from each of `ours`
/// and `gap_m` or more from each of `taken`. `None` past the road's end.
#[allow(clippy::too_many_arguments)]
pub fn road_spot(road: &[Vec2], from: Vec2, toward: Vec2, ahead_m: f32, ours: &[Vec2], clear_m: f32, taken: &[Vec2], gap_m: f32) -> Option<Vec2> {
    let free = |p: Vec2| ours.iter().all(|o| o.distance(p) >= clear_m) && taken.iter().all(|t| t.distance(p) >= gap_m);
    road_walk(road, from, toward).into_iter().find(|&(gone, p)| gone >= ahead_m && free(p)).map(|x| x.1)
}

/// The main road's points from the one nearest `from` toward its end nearer `toward`, each with the metres walked to
/// it along the road.
fn road_walk(road: &[Vec2], from: Vec2, toward: Vec2) -> Vec<(f32, Vec2)> {
    let (Some(i0), Some(last), Some(first)) = ((0..road.len()).min_by(|&a, &b| road[a].distance(from).total_cmp(&road[b].distance(from))), road.last(), road.first()) else {
        return Vec::new();
    };
    let order: Vec<usize> = if last.distance(toward) <= first.distance(toward) { (i0..road.len()).collect() } else { (0..=i0).rev().collect() };
    let mut gone = 0.0;
    let mut prev = road[i0];
    order
        .into_iter()
        .map(|i| {
            gone += road[i].distance(prev);
            prev = road[i];
            (gone, road[i])
        })
        .collect()
}

/// Where a work goes, a narrow first (§2.9: «sulle strettoie della strada»): as [`road_spot`], but the first point that
/// lies within `choke_m` of one of `chokes` (a bridge, a ford of the main road) and no more than `reach_m` past
/// `ahead_m`, when there is one; else [`road_spot`]'s.
#[allow(clippy::too_many_arguments)]
pub fn work_spot(road: &[Vec2], from: Vec2, toward: Vec2, ahead_m: f32, ours: &[Vec2], clear_m: f32, taken: &[Vec2], gap_m: f32, chokes: &[Vec2], choke_m: f32, reach_m: f32) -> Option<Vec2> {
    let free = |p: Vec2| ours.iter().all(|o| o.distance(p) >= clear_m) && taken.iter().all(|t| t.distance(p) >= gap_m);
    road_walk(road, from, toward)
        .into_iter()
        .find(|&(gone, p)| gone >= ahead_m && gone <= ahead_m + reach_m && chokes.iter().any(|c| c.distance(p) <= choke_m) && free(p))
        .map(|x| x.1)
        .or_else(|| road_spot(road, from, toward, ahead_m, ours, clear_m, taken, gap_m))
}

/// Where the engineers' search on the road starts, which way it goes and how far on (§2.9): at quiet (or with no
/// report) from their post `home` toward the player's `start`, on the spot; in a crisis from the last structure `post`
/// (the exit with none) toward the player's `latest` report, on the spot, the way into it; else from his latest report
/// toward the `exit`, `ahead_m` on.
pub fn work_from(alert: Alert, latest: Option<Vec2>, home: Vec2, start: Vec2, post: Option<Vec2>, exit: Vec2, ahead_m: f32) -> (Vec2, Vec2, f32) {
    match (alert, latest) {
        (Alert::Quiet, _) | (_, None) => (home, start, 0.0),
        (Alert::Crisis, Some(at)) => (post.unwrap_or(exit), at, 0.0),
        (_, Some(at)) => (at, exit, ahead_m),
    }
}

/// The two hedgehogs of a barrier at `at` on a road running along `dir`: across it, 1.6 m either side, on the ground
/// at height `y`.
pub fn barrier_props(at: Vec2, dir: Vec2, y: f32) -> [Prop; 2] {
    let across = dir.normalize_or(Vec2::X).perp();
    [-1.6, 1.6].map(|k| {
        let p = at + across * k;
        let mut prop = Prop::new(PropKind::Hedgehog, f64::from(p.x), f64::from(y), f64::from(p.y));
        prop.yaw = f64::from(dir.x.atan2(dir.y));
        // rusted iron
        prop.col = Some(0x4b3a2e);
        prop
    })
}

/// Props set down while the stage is played (an engineers' barrier): the presentation makes each an obstacle as the
/// map's own are, once, and counts them so their ids stay apart from the map's.
#[derive(Resource, Clone, Debug, Default)]
pub struct LateProps {
    /// Waiting to be set down.
    pub props: Vec<Prop>,
    /// Set down already.
    pub made: usize,
}

/// A band of engineers' work in hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// What.
    pub work: Work,
    /// Where, metres.
    pub at: Vec2,
    /// Seconds of work left.
    pub left_s: f32,
    /// One of ours has seen the engineer at it: the mine is laid marked (§2.9).
    pub seen: bool,
}

/// A band of engineers: what it has left and its work in hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Crew {
    /// The band ([`Battle::bands`]).
    pub band: usize,
    /// Its post of rest, where it goes back with nothing left to do.
    pub home: Vec2,
    /// Mines still on its engineer.
    pub carried: u32,
    /// Its barrier made (or given up, with nowhere to make it).
    pub barrier: bool,
    /// Its nest made, its charge on our cover set, its bridge wired: one each.
    pub nest: bool,
    /// See `nest`.
    pub breach: bool,
    /// See `nest`.
    pub bridge: bool,
    /// Its work in hand.
    pub job: Option<Job>,
    /// Its engineer down: no more work.
    pub lost: bool,
}

/// The engineers of the stage at work.
#[derive(Resource, Clone, Debug, Default)]
pub struct Sappers {
    /// Each band of engineers.
    pub crews: Vec<Crew>,
    /// Their mines laid on the stage.
    pub laid: u32,
    /// Their works done, where.
    pub done: Vec<(Work, Vec2)>,
    /// Bridges wired and not blown yet: the deck's middle, half its length.
    pub wired: Vec<(Vec2, f32)>,
}

/// Each fixed step of a fight, right after the fight's own (whose band moves must not carry the engineer off his
/// spot): the bands of engineers take their works, walk there, and work as [`Sappers`] says (see the module).
#[allow(clippy::too_many_arguments)]
pub fn engineers_work(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    (land, map, jobs): (Option<Res<MapLand>>, Option<ResMut<VoxelMap>>, Option<Res<Jobs>>),
    tanks: Query<&crate::systems::tank::Tank>,
    mut charges: ResMut<Charges>,
    mission: Option<Res<Mission>>,
    (battle, inf): (Option<ResMut<Battle>>, Option<ResMut<Infantry>>),
    (mut mines, mut late, mut st): (ResMut<Mines>, ResMut<LateProps>, ResMut<Sappers>),
) {
    let (Some(land), Some(mut map), Some(m), Some(mut b), Some(mut inf)) = (land, map, mission, battle, inf) else { return };
    let c = &cfg.ai.command;
    let dt = time.delta_secs();
    let road: Vec<Vec2> = land.roads.main.iter().map(|p| Vec2::new(p[0] as f32 + 0.5, p[1] as f32 + 0.5)).collect();
    if road.len() < 2 {
        return;
    }
    let start = land.sites.iter().find(|s| s.kind == SiteKind::Start).map_or(road[0], |s| Vec2::new(s.x as f32 + 0.5, s.z as f32 + 0.5));
    let eng = cfg.role.iter().position(|r| r.id == "r_eng");
    // the bands of engineers as they come (the stage's, a wave's)
    for (bi, band) in b.bands.iter().enumerate() {
        if band.role == BandRole::Engineers && !st.crews.iter().any(|k| k.band == bi) {
            let home = band.wps.first().copied().or_else(|| inf.squads.get(band.squad).and_then(|q| q.soldiers.first()).map(|x| x.pos)).unwrap_or(start);
            st.crews.push(Crew { band: bi, home, carried: c.eng_mines_carried, barrier: false, nest: false, breach: false, bridge: false, job: None, lost: false });
        }
    }
    let alert = b.command.as_ref().map_or(Alert::Quiet, |k| k.picture.alert);
    // ours known: the board's reports
    let ours: Vec<Vec2> = b.board.iter().chain(b.hull_board.iter()).map(|k| k.at).collect();
    let latest = b.board.iter().chain(b.hull_board.iter()).max_by(|a, z| a.t.total_cmp(&z.t)).map(|k| k.at);
    // the narrows of the stage (its bridges, the fords of the main road) and its last structure: the radio post standing
    let chokes: Vec<Vec2> = b.command.as_ref().map(|k| k.places.iter().filter(|p| p.kind == PlaceKind::Choke).map(|p| p.at).collect()).unwrap_or_default();
    let post = b.command.as_ref().filter(|k| !k.cut).and_then(|k| k.radio_post.and_then(|p| k.places.get(p))).map(|p| p.at);
    let rules = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let level = b.command.as_ref().map_or(1, |k| k.level);
    let tank_at = tanks.iter().next().map(|t| t.pos);
    // the bridges (their decks' middles and half lengths) and ours in cover (a wall, a nest, a building)
    let bridges: Vec<(Vec2, f32)> = land.bridges.iter().map(|br| ((Vec2::from(br.a) + Vec2::from(br.b)) * 0.5, br.len_m() * 0.5)).collect();
    let mids: Vec<Vec2> = bridges.iter().map(|x| x.0).collect();
    let in_cover: Vec<Vec2> = inf.squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter()).filter(|x| x.alive() && (x.cover > 0 || x.held.is_some())).map(|x| x.pos).collect();
    let known: Vec<Vec2> = b.board.iter().map(|k| k.at).collect();
    // a wired bridge blows when ours are reported near it, never with our tank on it
    let mut i = 0;
    while i < st.wired.len() {
        let (at, half) = st.wired[i];
        if bridge_blows(at, half, &ours, tank_at.unwrap_or(Vec2::splat(f32::MAX)), c.eng_bridge_blow_m) {
            // the span cut, and the blast on the men about it
            cut_span(&mut map, at, cfg.world.skip_boxes_per_commit);
            charges.0.push(Charge { at: Vec3::new(at.x, ground_y(&map, at) + 0.5, at.y), left_s: 0.0, kg: Some(c.eng_bridge_kg) });
            b.say("Radio", "Il ponte salta!");
            println!("rustline orda: il ponte cablato salta a {at:.0}");
            st.wired.remove(i);
        } else {
            i += 1;
        }
    }
    for k in 0..st.crews.len() {
        let crew = st.crews[k].clone();
        if crew.lost {
            continue;
        }
        let Some(squad) = b.bands.get(crew.band).map(|bd| bd.squad) else { continue };
        let Some(man) = inf.squads.get(squad).and_then(|q| q.soldiers.iter().position(|x| x.alive() && Some(x.role) == eng)) else {
            // the engineer down: the work in hand is lost, the band fights on as riflemen
            st.crews[k].lost = true;
            st.crews[k].job = None;
            continue;
        };
        match crew.job {
            None => {
                // the charge on our cover and the bridge first; then the road's works; at quiet with none left, the nest
                let me = inf.squads[squad].soldiers[man].pos;
                let breach = if crew.breach { None } else { breach_spot(me, &known, &in_cover, c.eng_breach_near_m, c.eng_breach_off_m) };
                let bridge = if crew.bridge { None } else { latest.and_then(|f| bridge_spot(&road, f, m.exit, &mids, c.eng_choke_m)) };
                let road_work = next_work(alert, crew.carried, st.laid, c.eng_mines_max, crew.barrier);
                let fixed = first_work(alert, level, c.eng_breach_level, breach, bridge).or_else(|| nest_due(alert, road_work, crew.nest).then_some((Work::Nest, crew.home)));
                if let Some((work, at)) = fixed {
                    let left_s = match work {
                        Work::Breach => c.eng_breach_s,
                        Work::Bridge => c.eng_bridge_s,
                        _ => c.eng_nest_s,
                    };
                    st.crews[k].job = Some(Job { work, at, left_s, seen: false });
                    let bd = &mut b.bands[crew.band];
                    (bd.wps, bd.wp, bd.target) = (vec![at], 0, None);
                    println!("rustline orda: genieri della banda {}: {work:?} a {at:.0}", crew.band);
                    continue;
                }
                let Some(work) = road_work else {
                    let bd = &mut b.bands[crew.band];
                    if bd.wps != [crew.home] {
                        (bd.wps, bd.wp, bd.target) = (vec![crew.home], 0, None);
                    }
                    continue;
                };
                let (from, toward, ahead) = work_from(alert, latest, crew.home, start, post, m.exit, c.eng_ahead_m);
                let taken: Vec<Vec2> = st.done.iter().map(|d| d.1).chain(st.crews.iter().filter_map(|x| x.job.as_ref().map(|j| j.at))).collect();
                let Some(at) = work_spot(&road, from, toward, ahead, &ours, c.eng_mine_clear_m, &taken, c.eng_gap_m, &chokes, c.eng_choke_m, c.eng_choke_reach_m) else {
                    // nowhere to work: the work is given up
                    if work == Work::Barrier {
                        st.crews[k].barrier = true;
                    } else {
                        st.crews[k].carried = 0;
                    }
                    continue;
                };
                let left_s = if work == Work::Mine { c.eng_mine_s } else { c.eng_barrier_s };
                st.crews[k].job = Some(Job { work, at, left_s, seen: false });
                let bd = &mut b.bands[crew.band];
                (bd.wps, bd.wp, bd.target) = (vec![at], 0, None);
                // past the quiet the work is the commander's order, over the Horde's radio: our radio may catch it
                if alert != Alert::Quiet {
                    let wet = map.ground_at(at.x, at.y).is_some_and(|g| g.water_m > c.ford_m);
                    let place = match (chokes.iter().any(|q| q.distance(at) <= c.eng_choke_m), wet) {
                        (true, true) => "il guado",
                        (true, false) => "la strettoia",
                        _ => "la strada",
                    };
                    let what = if work == Work::Mine { format!("genieri: minate {place}") } else { format!("genieri: sbarrate {place}") };
                    let who = b.command.as_ref().and_then(|k| k.group_of(crew.band)).map_or("banda".to_owned(), |g| format!("Gruppo {}", g.name));
                    let me = b.rep(&inf, crew.band).unwrap_or(at);
                    b.intercept(&rules, post.unwrap_or(me), Some(me), me, &who, &what);
                }
                println!("rustline orda: genieri della banda {}: {} a {at:.0}", crew.band, if work == Work::Mine { "una mina" } else { "uno sbarramento" });
            }
            Some(job) => {
                // the commander's tasks send a reserve to its post of rest: the work in hand comes first
                let bd = &mut b.bands[crew.band];
                if bd.wps != [job.at] {
                    (bd.wps, bd.wp, bd.target, bd.post) = (vec![job.at], 0, None, Post::Fort);
                }
                // the riflemen cover him while he works (§2.9): only a band falling back leaves its work
                let calm = b.bands[crew.band].state != BandState::Retreating;
                // one of ours sees him at a mine (what the fog shows, as the radio's lines): once he works, its spot marked
                let in_sight = job.work == Work::Mine && !job.seen && {
                    let x = &inf.squads[squad].soldiers[man];
                    tanks.iter().next().is_some_and(|t| seen_by_player(&rules, &inf, t, b.tank_hp > 0.0, &b.eyes, x.pos, x.y + 1.0, false))
                };
                let Infantry { squads, nav, .. } = &mut *inf;
                let Some(x) = squads.get_mut(squad).and_then(|q| q.soldiers.get_mut(man)) else { continue };
                let d = x.pos.distance(job.at);
                // near enough, the engineer steps out of his band's line onto the spot itself, and stays on it: the
                // band's fight (which runs just before, crate::systems::PlaySet::Combat) moves its riflemen, not him
                if calm && d <= c.eng_work_m {
                    x.path.clear();
                } else if calm && d <= c.eng_step_m && (x.dest != Some(job.at) || !x.moving()) {
                    x.go_to(nav, &cfg.pathing, job.at);
                }
                let there = d <= c.eng_work_m && !x.moving();
                if !(there && calm) {
                    x.crouch = false;
                    continue;
                }
                // kneeling and still at his spot; one of ours seeing him at it marks the spot of his mine
                x.crouch = true;
                let seen = job.seen || in_sight;
                if seen && !job.seen {
                    b.say("Radio", "Un geniere dell'Orda mina la strada: il punto è segnato.");
                }
                let left_s = job.left_s - dt;
                if left_s > 0.0 {
                    st.crews[k].job = Some(Job { left_s, seen, ..job });
                    continue;
                }
                x.crouch = false;
                st.crews[k].job = None;
                st.done.push((job.work, job.at));
                match job.work {
                    Work::Mine => {
                        let mut mine = Mine::laid(job.at);
                        mine.seen = seen;
                        mines.mines.push(mine);
                        st.laid += 1;
                        st.crews[k].carried = st.crews[k].carried.saturating_sub(1);
                        println!("rustline orda: mina posata a {:.0} ({} sulla tappa)", job.at, st.laid);
                    }
                    Work::Barrier => {
                        let i = (0..road.len()).min_by(|&a, &z| road[a].distance(job.at).total_cmp(&road[z].distance(job.at))).unwrap_or(0);
                        let dir = road[(i + 1).min(road.len() - 1)] - road[i.saturating_sub(1)];
                        late.props.extend(barrier_props(job.at, dir, ground_y(&map, job.at)));
                        st.crews[k].barrier = true;
                        println!("rustline orda: sbarramento sulla strada a {:.0}", job.at);
                    }
                    Work::Nest => {
                        // a crescent of sandbags facing the way the player comes, as our machine gunner's nest
                        st.crews[k].nest = true;
                        let (arc, r) = jobs.as_ref().map_or((60.0, 1.5), |j| (j.trade.nest_arc, j.trade.nest_radius));
                        let face = (start - job.at).normalize_or(Vec2::Y);
                        let men: Vec<Vec2> = squads.iter().flat_map(|q| q.soldiers.iter()).filter(|x| x.alive()).map(|x| x.pos).collect();
                        if let Some(bag) = map.materials.id_of("BAG") {
                            let n = place_bags(&mut map, bag, job.at, face.x.atan2(face.y), Some((arc, r)), &men, cfg.world.skip_boxes_per_commit);
                            println!("rustline orda: nido di sacchi a {:.0} ({n} sacchi)", job.at);
                        }
                    }
                    Work::Breach => {
                        // the charge set; ours near hear its fuse; he and his band get clear of it
                        st.crews[k].breach = true;
                        charges.0.push(Charge { at: Vec3::new(job.at.x, ground_y(&map, job.at) + 0.5, job.at.y), left_s: c.eng_breach_fuse_s, kg: None });
                        if squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter()).any(|x| x.alive() && x.pos.distance(job.at) <= c.eng_fuse_hear_m) {
                            b.say("Radio", "Carica sul muro!");
                        }
                        println!("rustline orda: carica sui ripari a {:.0}", job.at);
                        if let Some(x) = squads.get_mut(squad).and_then(|q| q.soldiers.get_mut(man)) {
                            x.go_to(nav, &cfg.pathing, crew.home);
                        }
                        let bd = &mut b.bands[crew.band];
                        (bd.wps, bd.wp, bd.target) = (vec![crew.home], 0, None);
                    }
                    Work::Bridge => {
                        st.crews[k].bridge = true;
                        let half = bridges.iter().find(|x| x.0 == job.at).map_or(5.0, |x| x.1);
                        st.wired.push((job.at, half));
                        println!("rustline orda: ponte cablato a {:.0}", job.at);
                    }
                }
            }
        }
    }
}
