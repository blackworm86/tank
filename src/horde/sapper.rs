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
//! The rules are pure ([`next_work`], [`road_spot`], [`barrier_props`]): tests/general_sapper.rs.

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    systems::{
        ai::{BandState, Post},
        combat::{Battle, Rules, seen_by_player},
        command::{Alert, BandRole, PlaceKind},
        infantry::{Infantry, ground_y},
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
}

/// Each fixed step of a fight, right after the fight's own (whose band moves must not carry the engineer off his
/// spot): the bands of engineers take their works, walk there, and work as [`Sappers`] says (see the module).
#[allow(clippy::too_many_arguments)]
pub fn engineers_work(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    (land, map): (Option<Res<MapLand>>, Option<Res<VoxelMap>>),
    tanks: Query<&crate::systems::tank::Tank>,
    mission: Option<Res<Mission>>,
    (battle, inf): (Option<ResMut<Battle>>, Option<ResMut<Infantry>>),
    (mut mines, mut late, mut st): (ResMut<Mines>, ResMut<LateProps>, ResMut<Sappers>),
) {
    let (Some(land), Some(map), Some(m), Some(mut b), Some(mut inf)) = (land, map, mission, battle, inf) else { return };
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
            st.crews.push(Crew { band: bi, home, carried: c.eng_mines_carried, barrier: false, job: None, lost: false });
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
                let Some(work) = next_work(alert, crew.carried, st.laid, c.eng_mines_max, crew.barrier) else {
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
                }
            }
        }
    }
}
