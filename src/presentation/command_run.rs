//! P10's proof (`RUSTLINE_P10=<prefix>`, any run that plays a stage, design/percezione-informazione.md §12 «P10 · Il
//! comandante dell'Orda»): the commander filmed on the stage, F3 on. Once it has deployed, it deploys again at level 4
//! on the same places and radio post (a reserve needs 2, rules 4 and 5 need 3), and from above: `<prefix>-schieramento.png`, the bands on the places of the stage; on a stage with a
//! base of the Horde's (`RUSTLINE_BASE=1`), the base from above, `-base.png`, with the radio post in it and a band of
//! the reserve by it (design/ia-generale.md §4.1, step G5c); on a stage with the Horde's radio relay and no base
//! (`RUSTLINE_RELAY=1`, `--relay`), the relay from above, `-ponte-radio.png`, its radio post in the camp by the high
//! antenna (§3.1, step G6c); on a stage with the building site of the Horde's outpost (`--cantiere`), the site
//! from above, `-cantiere.png`; a report on the
//! board beside the place held nearest a reserve, and once that reserve has its order and walks, `-riserva.png`; three
//! men in five of every band killed, and once a band falls back, `-seconda-linea.png`; the radio post destroyed and a
//! report more on the board, and if no order leaves, `-posto-radio.png`; every structure of the Horde taken, a band
//! that loses heart with one of ours beside it, and once it has its hands up, `-resa.png`, then the band taken
//! (design/ia-generale.md §2.5, step G3c); a band that comes in by the road's far end with a wave of the clock, has its
//! task from the general, loses heart with no structure to fall back on and goes back to the edge, `-ondata-esce.png`,
//! then gone from the map and no kill (§2.5, §2.6, step G4a); a depot of the Horde's set down clear of every raider,
//! one of ours beside it, and with the take's bar half full, `-deposito.png`, then the depot ours (§4.1, step G5a);
//! on a stage with the Horde's cage (`RUSTLINE_BASE=1`), two prisoners in it, its defenders dead, one of ours beside
//! it, and with the bar half full, `-gabbia.png`, then the prisoners a squad of ours (§4, step G5d).
//! A frame every half second goes to
//! `<prefix>-fotogrammi/` (the minute's film). The verdict in the log, the exit code 1 if a step failed. Our men and
//! the tank are kept alive and our squads hold their fire.

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    config::GameConfig,
    horde::{Fleet, command::is_radio},
    presentation::{ai_view::AiDebug, camera::RtsCamera},
    systems::{
        ai::{Contact, Why},
        combat::Battle,
        command::{PlaceKind, Task},
        infantry::{Infantry, Posture, Side, ground_y},
    },
    world::VoxelMap,
};

/// The proof's prefix (`RUSTLINE_P10`), if it runs.
pub fn prefix() -> Option<String> {
    std::env::var("RUSTLINE_P10").ok().filter(|s| !s.is_empty())
}

/// Where P10's proof holds the camera: its focus and its distance (the tank's follow undone each frame).
#[derive(Resource, Default)]
pub struct P10Look(pub Option<(Vec2, f32)>);

/// P10's proof holds the camera where [`drive_command_run`] put it, after the tank's follow and before the rig is
/// applied.
pub fn hold_camera(look: Res<P10Look>, map: Option<Res<VoxelMap>>, mut rigs: Query<&mut RtsCamera>) {
    let (Some((at, dist)), Some(map)) = (look.0, map) else { return };
    for mut rig in &mut rigs {
        (rig.focus, rig.dist, rig.focus_y) = (at, dist, ground_y(&map, at));
    }
}

/// Where P10's proof is.
#[derive(Default)]
pub struct CommandRun {
    step: u8,
    /// Real seconds when the step began, when the awaited thing was first seen, and of the last frame of the film.
    t: f32,
    seen: Option<f32>,
    frame_t: f32,
    frames: u32,
    /// The verdict of each step: deployed, the reserve sent, the fallback, the post cut and silent, the surrender,
    /// the wave that leaves, the depot taken.
    ok: [bool; 7],
    /// The base's verdict, on a stage that has one: the radio post in it and a band of the reserve by it.
    base: Option<bool>,
    /// The relay's verdict, on a stage that has one and no base: the radio post a relay's, in the camp by the antenna.
    relay: Option<bool>,
    /// The cage's verdict, on a stage that has one: opened by one of ours, the prisoners a squad of ours.
    cage: Option<bool>,
    /// Where the depot of the last scene is asked for.
    depot: Option<Vec2>,
    /// The band of the wave's scene, the kills counted when it came in, and whether its entry is photographed.
    wave: Option<usize>,
    kills0: u32,
    shot_in: bool,
    /// The band of the surrender's scene, and whether its photo is taken.
    band: Option<usize>,
    shot: bool,
}

/// The next scene after the base's or the relay's: the building site from above where the stage has one (step 16),
/// else the reserve's (step 12).
fn site_or(held: &mut P10Look, land: Option<&crate::world::MapLand>, st: &mut CommandRun, now: f32) {
    match land.and_then(|l| l.made.site) {
        Some(c) => {
            held.0 = Some((Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5), 64.0));
            println!("rustline p10: il cantiere dell'Orda a {c:?}");
            (st.step, st.t) = (16, now);
        }
        None => (st.step, st.t) = (12, now),
    }
}

/// P10's proof, in Last (see the module).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_command_run(
    (cfg, real): (Res<GameConfig>, Res<Time<Real>>),
    (map, inf, battle, fleet, land): (Option<Res<VoxelMap>>, Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<ResMut<Fleet>>, Option<Res<crate::world::MapLand>>),
    mut debug: ResMut<AiDebug>,
    mut held: ResMut<P10Look>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<CommandRun>,
) {
    let Some(prefix) = prefix() else { return };
    if st.step == 9 {
        return;
    }
    let (Some(map), Some(mut inf), Some(mut b)) = (map, inf, battle) else { return };
    if b.command.is_none() {
        return;
    }
    let now = real.elapsed_secs();
    let side = map.side_m();
    // the commander's signs only (command_view draws them in the proof without F3), not every band's cones
    debug.0 = false;
    let path = std::path::PathBuf::from(&prefix);
    let shot = |commands: &mut Commands, name: String| {
        if let Some(d) = name.rsplit_once(['/', '\\']).map(|x| x.0) {
            let _ = std::fs::create_dir_all(d);
        }
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(name.clone()));
        println!("rustline p10: foto {name}");
    };
    // our side kept alive and silent
    for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player) {
        q.posture = Posture::Hold;
        q.soldiers.iter_mut().filter(|m| m.alive()).for_each(|m| m.hp = m.max_hp);
    }
    b.tank_hp = b.tank_hp.max(1.0);
    // the film
    if now - st.frame_t >= 0.5 && st.step >= 1 {
        st.frame_t = now;
        st.frames += 1;
        let dir = format!("{}-fotogrammi", path.display());
        let _ = std::fs::create_dir_all(&dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/{:04}.png", st.frames)));
    }
    let look = |held: &mut P10Look, at: Vec2, dist: f32| held.0 = Some((at, dist));
    let tasks = |b: &Battle| b.command.as_ref().map(|c| c.tasks.clone()).unwrap_or_default();
    let names = |b: &Battle| tasks(b).iter().map(|t| t.map_or("-", |t| t.name())).collect::<Vec<_>>().join(", ");
    match st.step {
        // the deployment, from above
        0 => {
            // the same places and radio post, deployed again at level 4
            b.set_level(&cfg.ai, &inf, 4);
            let old = b.command.take().expect("the commander");
            let r = crate::systems::combat::Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
            let again = crate::systems::command::Command { level: 4, places: old.places, radio_post: old.radio_post, fob: old.fob, start: old.start, exit: old.exit, ..Default::default() };
            b.deploy_command(&r, &mut inf, again);
            let alive = |bi: usize| b.bands.get(bi).and_then(|band| inf.squads.get(band.squad)).is_some_and(|q| q.soldiers.iter().any(|m| m.alive()));
            let c = b.command.as_ref().expect("the commander");
            st.ok[0] = c.radio_post.is_some() && (0..b.bands.len()).filter(|&bi| alive(bi)).all(|bi| c.tasks.get(bi).copied().flatten().is_some());
            let centre = c.places.iter().map(|p| p.at).sum::<Vec2>() / c.places.len().max(1) as f32;
            println!("rustline p10: schierate {} bande su {} luoghi: {}", b.bands.len(), c.places.len(), names(&b));
            look(&mut held, centre, side * 0.85);
            (st.step, st.t) = (1, now);
        }
        1 if now - st.t > 3.0 => {
            shot(&mut commands, format!("{}-schieramento.png", path.display()));
            // the Horde's base, on a stage that has one (`RUSTLINE_BASE=1`): from above, close (64 m, or
            // `RUSTLINE_P10_QUOTA` metres)
            match b.command.as_ref().and_then(|c| c.fob.map(|p| c.places[p].at)) {
                Some(at) => {
                    look(&mut held, at, std::env::var("RUSTLINE_P10_QUOTA").ok().and_then(|v| v.parse().ok()).unwrap_or(64.0));
                    (st.step, st.t) = (11, now);
                }
                // its radio relay, on a stage that has one and no base (`RUSTLINE_RELAY=1`): from above, close
                None => match land.as_deref().and_then(|l| l.made.relay) {
                    Some(c) => {
                        look(&mut held, Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5), 64.0);
                        (st.step, st.t) = (15, now);
                    }
                    None => site_or(&mut held, land.as_deref(), &mut st, now),
                },
            }
        }
        15 if now - st.t > 2.5 => {
            shot(&mut commands, format!("{}-ponte-radio.png", path.display()));
            let c = b.command.as_ref().expect("the commander");
            let camp = land.as_deref().and_then(|l| l.made.relay).map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5));
            let post = c.radio_post.map(|p| c.places[p].at);
            let in_camp = post.zip(camp).is_some_and(|(p, k)| p.distance(k) <= crate::horde::command::CAMP_SAME_M);
            let named = fleet.as_deref().is_some_and(|f| f.vehs.iter().any(|v| v.title.as_deref() == Some(crate::horde::command::RELAY_TITLE) && v.hit.alive()));
            st.relay = Some(in_camp && named && c.fob.is_none());
            println!("rustline p10: verdetto ponte radio {:?} (campo dell'antenna {camp:?}, posto radio {post:?}, nome sul posto {named})", st.relay);
            site_or(&mut held, land.as_deref(), &mut st, now);
        }
        16 if now - st.t > 2.5 => {
            shot(&mut commands, format!("{}-cantiere.png", path.display()));
            (st.step, st.t) = (12, now);
        }
        11 if now - st.t > 2.5 => {
            shot(&mut commands, format!("{}-base.png", path.display()));
            let c = b.command.as_ref().expect("the commander");
            let by = c.fob.is_some_and(|p| c.tasks.iter().flatten().any(|t| *t == Task::Reserve(p)));
            st.base = Some(c.fob.is_some() && c.radio_post == c.fob && by);
            println!("rustline p10: verdetto base {:?} (luogo {:?}, posto radio {:?}, riserva accanto {by})", st.base, c.fob, c.radio_post);
            (st.step, st.t) = (12, now);
        }
        12 => {
            // the place held nearest a reserve, a report beside it
            let c = b.command.as_ref().expect("the commander");
            let reps: Vec<Option<Vec2>> = (0..b.bands.len()).map(|bi| b.rep(&inf, bi)).collect();
            let pick = c
                .tasks
                .iter()
                .enumerate()
                .filter(|(_, t)| matches!(t, Some(Task::Reserve(_))))
                .filter_map(|(bi, _)| reps[bi])
                .flat_map(|r| c.tasks.iter().flatten().filter(|t| t.holds()).filter_map(|t| t.place()).map(move |p| (r, p)))
                .filter(|&(r, p)| c.places[p].at.distance(r) > 15.0)
                .min_by(|x, y| c.places[x.1].at.distance(x.0).total_cmp(&c.places[y.1].at.distance(y.0)));
            match pick {
                Some((r, p)) => {
                    let at = c.places[p].at;
                    println!("rustline p10: rapporto accanto a {} ({:.0} m dalla riserva)", p, at.distance(r));
                    let t = b.t;
                    b.board.push(Contact { at: at + Vec2::new(5.0, 0.0), err_m: 0.0, t, seen: true, why: Why::Seen });
                    look(&mut held, (at + r) * 0.5, (at.distance(r) * 1.3).max(60.0));
                }
                None => println!("rustline p10: nessuna riserva lontana da un luogo tenuto"),
            }
            (st.step, st.t, st.seen) = (2, now, None);
        }
        // the reserve on its way
        2 => {
            let sent = tasks(&b).iter().position(|t| matches!(t, Some(Task::Reinforce(_))));
            if sent.is_some() && st.seen.is_none() {
                st.seen = Some(now);
                println!("rustline p10: la riserva ha l'ordine dopo {:.1} s: {}", now - st.t, names(&b));
            }
            if st.seen.is_some_and(|s| now - s > 6.0) || now - st.t > 30.0 {
                st.ok[1] = st.seen.is_some();
                shot(&mut commands, format!("{}-riserva.png", path.display()));
                // the losses: three men in five of every band
                let mut killed = 0;
                for band in &b.bands {
                    let Some(q) = inf.squads.get_mut(band.squad) else { continue };
                    let n = q.soldiers.len();
                    for m in q.soldiers.iter_mut().skip(n - (n * 3).div_ceil(5)) {
                        if m.alive() {
                            m.hp = 0.0;
                            killed += 1;
                        }
                    }
                }
                println!("rustline p10: uccisi {killed} predoni");
                let c = b.command.as_ref().expect("the commander");
                look(&mut held, (c.start + c.exit) * 0.5, side * 0.85);
                (st.step, st.t, st.seen) = (3, now, None);
            }
        }
        // the fallback to the second line
        3 => {
            if st.seen.is_none() && tasks(&b).iter().any(|t| matches!(t, Some(Task::FallBack(_)))) {
                st.seen = Some(now);
                println!("rustline p10: ripiegano dopo {:.1} s: {}", now - st.t, names(&b));
            }
            if st.seen.is_some_and(|s| now - s > 6.0) || now - st.t > 30.0 {
                st.ok[2] = st.seen.is_some();
                shot(&mut commands, format!("{}-seconda-linea.png", path.display()));
                // the radio post destroyed
                let mut at = None;
                if let Some(mut f) = fleet {
                    for v in f.vehs.iter_mut().filter(|v| is_radio(v.title.as_deref())) {
                        v.hit.hp = 0.0;
                        at = Some(v.d.pos);
                    }
                }
                println!("rustline p10: posto radio colpito a {at:?}");
                if let Some(at) = at {
                    look(&mut held, at, 45.0);
                }
                (st.step, st.t, st.seen) = (4, now, None);
            }
        }
        // cut off: a report, no order
        4 if now - st.t > 2.0 && st.seen.is_none() => {
            let t = b.t;
            let at = b.command.as_ref().map_or(Vec2::ZERO, |c| c.start);
            b.board.push(Contact { at, err_m: 0.0, t, seen: true, why: Why::Seen });
            st.seen = Some(now);
        }
        4 if st.seen.is_some_and(|s| now - s > 8.0) => {
            let c = b.command.as_ref().expect("the commander");
            st.ok[3] = c.cut && c.orders.is_empty();
            shot(&mut commands, format!("{}-posto-radio.png", path.display()));
            println!("rustline p10: posto radio tagliato {}, ordini {}", c.cut, c.orders.len());
            // the surrender: every structure of the Horde taken, and a band that may give up (not of a wave, not the
            // élite, no bomber nor dog), the one with the most men left, then the nearest to our men; a man alone
            // gives up too, as the rule has it (a small band of a low general keeps one in five after the losses)
            let never = crate::systems::command::BandRole::Pack.specialists();
            let places: Vec<Vec2> = c.places.iter().map(|p| p.at).collect();
            for at in places {
                b.structure_down(at, 1.0);
            }
            let ours = inf.squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| &q.soldiers).find(|m| m.alive()).map(|m| m.pos);
            st.band = (0..b.bands.len())
                .filter(|&bi| {
                    let band = &b.bands[bi];
                    let men = inf.squads.get(band.squad).map(|q| q.soldiers.iter().filter(|m| m.alive()).collect::<Vec<_>>()).unwrap_or_default();
                    !band.wave && band.quality <= cfg.ai.command.surrender_q_max && !men.is_empty() && !men.iter().any(|m| cfg.role.get(m.role).is_some_and(|d| never.contains(&d.id.as_str())))
                })
                .filter_map(|bi| Some((bi, b.rep(&inf, bi)?, inf.squads[b.bands[bi].squad].soldiers.iter().filter(|m| m.alive()).count())))
                .min_by(|x, y| y.2.cmp(&x.2).then(x.1.distance(ours.unwrap_or(x.1)).total_cmp(&y.1.distance(ours.unwrap_or(y.1)))))
                .map(|x| x.0);
            println!("rustline p10: strutture dell'Orda tolte; la banda della resa: {:?}", st.band);
            (st.step, st.t, st.seen, st.shot) = (5, now, None, false);
        }
        // the surrender: one of ours beside the band, which loses heart; hands up, then taken
        5 => {
            let lead = st.band.and_then(|bi| b.rep(&inf, bi));
            if let (Some(bi), Some(lead)) = (st.band, lead) {
                look(&mut held, lead, 26.0);
                let squad = b.bands[bi].squad;
                let given = b.bands[bi].yielded;
                if given.is_none() {
                    inf.squads[squad].soldiers.iter_mut().for_each(|m| m.morale = m.morale.min(cfg.ai.morale.band_retreat - 5.0));
                }
                // our man walks up once they have their hands up and the photo is taken: the taking's bar fills after
                let beside = lead + Vec2::new(if st.shot { 3.5 } else { 10.0 }, 0.0);
                if let Some(m) = inf.squads.iter_mut().filter(|q| q.side == Side::Player).flat_map(|q| &mut q.soldiers).find(|m| m.alive()) {
                    (m.pos, m.dest) = (beside, None);
                    m.path.clear();
                }
                if given.is_some() && st.seen.is_none() {
                    st.seen = Some(now);
                    println!("rustline p10: la banda {bi} si arrende dopo {:.1} s", now - st.t);
                }
                if !st.shot && st.seen.is_some_and(|s| now - s > 2.5) {
                    st.shot = true;
                    shot(&mut commands, format!("{}-resa.png", path.display()));
                }
            }
            let taken = st.shot && st.band.is_some_and(|bi| b.bands[bi].yielded.is_some_and(|y| y.leaving == Some(true)));
            if taken || now - st.t > 40.0 || st.band.is_none() || lead.is_none() {
                st.ok[4] = taken && !b.no_quarter;
                println!(
                    "rustline p10: verdetto schieramento {}, riserva {}, seconda linea {}, posto radio {}, resa {} (arresa {}, presi {:?}); fotogrammi {}",
                    st.ok[0],
                    st.ok[1],
                    st.ok[2],
                    st.ok[3],
                    st.ok[4],
                    st.seen.is_some(),
                    b.taken,
                    st.frames
                );
                // the wave: four men come in by the road's far end (our men are at its start), sent up the road
                let r = crate::systems::combat::Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
                let (start, up) = b.command.as_ref().map_or((Vec2::ZERO, Vec2::ZERO), |c| (c.exit, c.exit + (c.start - c.exit).normalize_or_zero() * 40.0));
                st.wave = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, start, &cfg.enemy.role, 4, cfg.enemy.hp, Side::Raider).ok().map(|s| {
                    b.add_band(&cfg.ai, s, 4, 2, vec![start]);
                    let bi = b.bands.len() - 1;
                    b.wave_enters(&r, &mut inf, bi, up);
                    bi
                });
                st.kills0 = b.kills;
                println!("rustline p10: entra un'ondata: banda {:?}, compito {:?}", st.wave, st.wave.map(|bi| b.bands[bi].task));
                (st.step, st.t, st.seen, st.shot) = (6, now, None, false);
            }
        }
        // the wave: it walks in, loses heart with no structure of the Horde standing, goes back to the edge and is gone
        6 => {
            let lead = st.wave.and_then(|bi| b.rep(&inf, bi));
            if let (Some(bi), Some(at)) = (st.wave, lead) {
                look(&mut held, at, 30.0);
                let squad = b.bands[bi].squad;
                // as it comes in: the radio tells of the hunters (design/ia-generale.md §4.3, step G4b)
                if !st.shot_in && now - st.t > 1.5 {
                    st.shot_in = true;
                    shot(&mut commands, format!("{}-ondata-entra.png", path.display()));
                }
                if now - st.t > 6.0 && b.bands[bi].leaving.is_none() {
                    inf.squads[squad].soldiers.iter_mut().for_each(|m| m.morale = m.morale.min(cfg.ai.morale.band_retreat - 5.0));
                }
                if let Some((out, _)) = b.bands[bi].leaving
                    && st.seen.is_none()
                {
                    st.seen = Some(now);
                    println!("rustline p10: l'ondata lascia la mappa da {out:?} dopo {:.1} s", now - st.t);
                }
                if !st.shot && st.seen.is_some_and(|s| now - s > 1.5) {
                    st.shot = true;
                    shot(&mut commands, format!("{}-ondata-esce.png", path.display()));
                }
            }
            let gone = st.seen.is_some() && st.wave.is_some_and(|bi| inf.squads[b.bands[bi].squad].soldiers.iter().all(|m| !m.alive()));
            if gone || now - st.t > 90.0 || st.wave.is_none() {
                let told = b.radio.iter().any(|l| l.text.starts_with("Cacciatori dell'Orda"));
                let marked = st.wave.is_some_and(|bi| inf.squads[b.bands[bi].squad].soldiers.iter().all(|m| m.hunter));
                st.ok[5] = gone && st.shot && b.kills == st.kills0 && marked;
                println!("rustline p10: cacciatori segnati {marked}, detti alla radio {told}");
                println!("rustline p10: verdetto ondata {} (lascia {}, sparita {gone}, uccisioni {} da {})", st.ok[5], st.seen.is_some(), b.kills, st.kills0);
                (st.step, st.t, st.seen, st.shot) = (7, now, None, false);
            }
        }
        // the depot: set down on the way from the start, the first spot with no raider alive within 30 m
        7 if now - st.t > 1.0 => {
            let (start, exit) = b.command.as_ref().map_or((Vec2::ZERO, Vec2::ZERO), |c| (c.start, c.exit));
            let foes: Vec<Vec2> = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| &q.soldiers).filter(|m| m.alive()).map(|m| m.pos).collect();
            let way = (exit - start).normalize_or_zero();
            let spot = (1..12).map(|k| start + way * (k as f32 * 12.0)).find(|p| foes.iter().all(|f| f.distance(*p) > 30.0) && inf.nav.cell_at(*p).is_some_and(|c| inf.nav.standable(c, &cfg.pathing)));
            if let (Some(at), Some(mut f)) = (spot, fleet) {
                f.ask(crate::horde::Spawn { kind: "depot".into(), at, spread: 3.0, tier: 1, band: None, wps: vec![at], alert: None, hp_k: 1.0, title: Some("DEPOSITO".into()) });
                st.depot = Some(at);
            }
            println!("rustline p10: un deposito dell'Orda chiesto a {:?}", st.depot);
            (st.step, st.t) = (8, now);
        }
        // one of ours beside it: the bar fills, and it is ours
        8 => {
            let c = b.command.as_ref().expect("the commander");
            let place = st.depot.and_then(|d| (0..c.places.len()).find(|&p| c.places[p].kind == PlaceKind::Depot && c.places[p].at.distance(d) <= 12.0));
            let mut done = false;
            if let Some(p) = place {
                let at = c.places[p].at;
                look(&mut held, at, 26.0);
                if let Some(m) = inf.squads.iter_mut().filter(|q| q.side == Side::Player).flat_map(|q| &mut q.soldiers).find(|m| m.alive()) {
                    (m.pos, m.dest) = (at + Vec2::new(-3.4, 3.4), None);
                    m.path.clear();
                }
                let held_s = b.take_t.get(p).copied().unwrap_or(0.0);
                if !st.shot && held_s >= cfg.ai.command.struct_take_s * 0.5 {
                    st.shot = true;
                    shot(&mut commands, format!("{}-deposito.png", path.display()));
                }
                done = c.taken(p);
            }
            if done || now - st.t > 30.0 {
                st.ok[6] = done && st.shot && b.fuel_lost == 0;
                println!("rustline p10: verdetto deposito {} (luogo {place:?}, preso {done}, eventi {:?})", st.ok[6], b.struct_events);
                (st.step, st.t, st.shot) = (13, now, false);
            }
        }
        // the Horde's cage, on a stage that has one (`RUSTLINE_BASE=1`): two prisoners in it, its defenders dead
        13 => {
            let cage = land.as_deref().and_then(|l| l.made.prison).map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5));
            let held_in = cage.and_then(|at| inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, at, "rifle", 2, cfg.infantry.hp, Side::Player).ok().map(|s| (at, s)));
            match held_in {
                Some((at, s)) => {
                    for m in inf.squads.iter_mut().filter(|q| q.side == Side::Raider).flat_map(|q| &mut q.soldiers).filter(|m| m.alive() && m.pos.distance(at) <= cfg.ai.command.struct_guard_m + 4.0) {
                        m.hp = 0.0;
                    }
                    b.set_prison(&mut inf, at, s, true);
                    println!("rustline p10: due prigionieri nella gabbia a {at}");
                    (st.step, st.t) = (14, now);
                }
                None => (st.step, st.t) = (10, now),
            }
        }
        // one of ours beside it: the bar fills, the cage opens and they are a squad of ours
        14 => {
            let pr = b.prison.clone().expect("the prison");
            look(&mut held, pr.at, 26.0);
            if let Some(m) = inf.squads.iter_mut().filter(|q| q.side == Side::Player && !q.ward).flat_map(|q| &mut q.soldiers).find(|m| m.alive()) {
                (m.pos, m.dest) = (pr.at + Vec2::new(-4.2, 0.0), None);
                m.path.clear();
            }
            if !st.shot && pr.take_s >= cfg.ai.command.struct_take_s * 0.5 {
                st.shot = true;
                shot(&mut commands, format!("{}-gabbia.png", path.display()));
            }
            let freed = pr.end == Some(crate::systems::combat::PrisonEnd::Freed);
            if pr.end.is_some() || now - st.t > 30.0 {
                st.cage = Some(freed && st.shot && inf.squads.get(pr.squad).is_some_and(|q| !q.ward && q.soldiers.iter().all(|m| m.alive() && !m.yielded)));
                println!("rustline p10: verdetto gabbia {:?} (fine {:?})", st.cage, pr.end);
                (st.step, st.t) = (10, now);
            }
        }
        10 if now - st.t > 1.5 => {
            st.step = 9;
            exit.write(if st.ok.iter().all(|&k| k) && st.base != Some(false) && st.relay != Some(false) && st.cage != Some(false) { AppExit::Success } else { AppExit::from_code(1) });
        }
        _ => {}
    }
}
