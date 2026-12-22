//! The engineers' proof (`RUSTLINE_SAPPER=<prefix>`, a stage with a band of the Horde's engineers, design/ia-generale.md
//! §2.9, step G2b). Once a band has taken its first work (at quiet, a mine on the main road), its men are set by the
//! spot so the run does not wait for their walk; the engineer kneeling at work, from above, `<prefix>-mina.png`. The
//! mine laid, the tank reported on the Horde's board brings the alarm: the band takes its barrier up the road; its men
//! set by that spot too, the two hedgehogs up, `<prefix>-sbarramento.png`; the tank brought 70 m from it hears the
//! band's next order. Then its next mine: our first squad set 25 m down the road watching the engineer at it, the mine
//! is laid marked, `<prefix>-segnata.png`. Last, the tank stopped 4 m from
//! the first mine must see its stirred earth. The verdict in the log: a mine laid, two hedgehogs standing as obstacles,
//! the engineers' order caught by our radio, the watched mine marked, the first mine seen by the tank. The exit code 1
//! if not. Our men and the tank hold their fire and are kept alive.
//!
//! With `RUSTLINE_SAPPER_CARICA` set the run proves the nest and the charge on our cover instead: the band's mines taken
//! from it, at quiet it builds its nest of sandbags at its post, `<prefix>-nido.png`; then the general at level 3, our
//! first squad set behind the bags and reported, the tank reported (the battle), and the band 35 m off: its engineer
//! sets a charge 2 m short of ours, `<prefix>-carica.png`, the radio warns, and it goes off, `<prefix>-scoppio.png`.
//! The verdict: the nest made, the charge set and gone off, the warning said.

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    horde::sapper::{Sappers, Work},
    presentation::command_run::P10Look,
    systems::{
        ai::{Contact, Why},
        charges::Charges,
        combat::Battle,
        infantry::{Infantry, Posture, Side},
        minefield::Mines,
        obstacles::Obstacle,
        tank::Tank,
    },
    world::plot::PropKind,
};

/// The proof's prefix (`RUSTLINE_SAPPER`), if it runs.
pub fn prefix() -> Option<String> {
    std::env::var("RUSTLINE_SAPPER").ok().filter(|s| !s.is_empty())
}

/// Where the engineers' proof is.
#[derive(Default)]
pub struct SapperRun {
    step: u8,
    /// Real seconds when the step began.
    t: f32,
    /// The verdict.
    ok: bool,
    /// The band at work.
    band: usize,
    /// The hedgehogs standing before the barrier (the map's own).
    h0: usize,
    /// The band set by its second mine.
    placed: bool,
    /// The first mine's spot.
    first: Vec2,
    /// Our radio caught an order of the engineers'.
    heard: bool,
    /// The mine our squad watched being laid is marked.
    watched: bool,
}

/// The engineers' proof, in Last (see the module).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_sapper_run(
    (real, mut vt): (Res<Time<Real>>, ResMut<Time<Virtual>>),
    (inf, battle, st, mines, enc): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<ResMut<Sappers>>, Option<ResMut<Mines>>, Option<ResMut<crate::campaign::encounters::Encounters>>),
    charges: Res<Charges>,
    obstacles: Query<&Obstacle>,
    mut tanks: Query<&mut Tank>,
    mut held: ResMut<P10Look>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut run: Local<SapperRun>,
) {
    let Some(prefix) = prefix() else { return };
    if run.step == 9 {
        return;
    }
    let (Some(mut inf), Some(mut b), Some(mut st), Some(mines)) = (inf, battle, st, mines) else { return };
    // the charge's run: no mine for the band, so its first work at quiet is its nest
    let carica = std::env::var_os("RUSTLINE_SAPPER_CARICA").is_some();
    if carica && run.step == 0 {
        run.step = 20;
    }
    if carica && run.step == 20 {
        for k in st.crews.iter_mut() {
            k.carried = 0;
            if k.job.as_ref().is_some_and(|j| j.work == Work::Mine) {
                k.job = None;
            }
        }
    }
    let now = real.elapsed_secs();
    let shot = |commands: &mut Commands, name: String| {
        if let Some(d) = name.rsplit_once(['/', '\\']).map(|x| x.0) {
            let _ = std::fs::create_dir_all(d);
        }
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(name.clone()));
        println!("rustline genieri: foto {name}");
    };
    // our side kept alive and silent
    for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player) {
        q.posture = Posture::Hold;
        q.soldiers.iter_mut().filter(|m| m.alive()).for_each(|m| m.hp = m.max_hp);
    }
    b.tank_hp = b.tank_hp.max(1.0);
    // a meeting on the way is not this proof's: its card closed, so the photos show the work
    if let Some(mut enc) = enc
        && enc.open.is_some()
    {
        crate::campaign::encounters::close(&mut enc, &mut vt);
    }
    let job = |band: usize| st.crews.iter().find(|k| k.band == band).and_then(|k| k.job.clone());
    // the band's men set by its spot, a step short of it
    let set_by = |inf: &mut Infantry, b: &Battle, band: usize, at: Vec2| {
        let Some(s) = b.bands.get(band).map(|bd| bd.squad) else { return };
        for (i, m) in inf.squads[s].soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
            let p = at + Vec2::new(1.0 + i as f32 * 0.9, 1.5);
            (m.pos, m.prev, m.dest) = (p, p, None);
            m.path.clear();
        }
    };
    let hedgehogs = obstacles.iter().filter(|o| o.kind == PropKind::Hedgehog).count();
    if !run.heard && let Some(r) = b.radio.iter().find(|r| r.text.contains("genieri:")) {
        println!("rustline genieri: la radio ha sentito «{}»", r.text);
        run.heard = true;
    }
    match run.step {
        // the first work taken: the band by its spot
        0 => {
            if let Some(k) = st.crews.iter().find(|k| k.job.as_ref().is_some_and(|j| j.work == Work::Mine)) {
                let at = k.job.as_ref().map(|j| j.at).unwrap_or_default();
                run.band = k.band;
                run.first = at;
                set_by(&mut inf, &b, k.band, at);
                held.0 = Some((at, 40.0));
                println!("rustline genieri: la banda {} accanto alla sua mina a {at:.0}", k.band);
                (run.step, run.t) = (1, now);
            } else if now > 90.0 {
                eprintln!("rustline genieri: nessun geniere al lavoro su questa tappa");
                run.step = 9;
                exit.write(AppExit::from_code(1));
            }
        }
        // the engineer at work, kneeling
        1 => {
            let kneel = b.bands.get(run.band).and_then(|bd| inf.squads.get(bd.squad)).is_some_and(|q| q.soldiers.iter().any(|m| m.alive() && m.crouch));
            if kneel && now - run.t > 4.0 {
                shot(&mut commands, format!("{prefix}-mina.png"));
                (run.step, run.t) = (2, now);
            } else if now - run.t > 40.0 {
                eprintln!("rustline genieri: il geniere non lavora");
                run.step = 9;
                exit.write(AppExit::from_code(1));
            }
        }
        // the mine laid: the tank reported, the alarm
        2 => {
            if st.laid > 0 {
                let tank = tanks.iter().next().map(|t| t.pos).unwrap_or_default();
                let t = b.t;
                b.hull_board.push(Contact { at: tank, err_m: 5.0, t, seen: true, why: Why::Seen });
                println!("rustline genieri: mina posata; il carro segnalato all'Orda a {tank:.0}");
                (run.step, run.t) = (3, now);
            } else if now - run.t > 30.0 {
                let k = st.crews.iter().find(|k| k.band == run.band);
                let bd = b.bands.get(run.band);
                let men: Vec<String> = bd.and_then(|bd| inf.squads.get(bd.squad)).map(|q| q.soldiers.iter().map(|m| format!("{:.0}{}{}", m.pos.distance(k.and_then(|k| k.job.as_ref()).map_or(Vec2::ZERO, |j| j.at)), if m.crouch { "g" } else { "" }, if m.moving() { "m" } else { "" })).collect()).unwrap_or_default();
                eprintln!("rustline genieri: la mina non è stata posata (lavoro {:?}, banda {:?}, uomini a {men:?})", k.map(|k| (&k.job, k.lost)), bd.map(|bd| bd.state));
                run.step = 9;
                exit.write(AppExit::from_code(1));
            }
        }
        // the barrier taken: the band by its spot
        3 => {
            if let Some(j) = job(run.band).filter(|j| j.work == Work::Barrier) {
                set_by(&mut inf, &b, run.band, j.at);
                held.0 = Some((j.at, 40.0));
                run.h0 = hedgehogs;
                // the tank brought within our radio's reach of the band, 70 m down the road, to catch its next order
                if let Ok(mut t) = tanks.single_mut() {
                    let back = if run.first.y > j.at.y { 70.0 } else { -70.0 };
                    (t.pos, t.speed) = (j.at - Vec2::new(0.0, back), 0.0);
                }
                println!("rustline genieri: la banda allo sbarramento a {:.0}", j.at);
                (run.step, run.t) = (4, now);
            } else if now - run.t > 30.0 {
                eprintln!("rustline genieri: nessuno sbarramento in allarme");
                run.step = 9;
                exit.write(AppExit::from_code(1));
            }
        }
        // the hedgehogs up
        4 => {
            if hedgehogs >= run.h0 + 2 && st.done.iter().any(|d| d.0 == Work::Barrier) && now - run.t > 2.0 {
                shot(&mut commands, format!("{prefix}-sbarramento.png"));
                (run.step, run.t) = (7, now);
            } else if now - run.t > 45.0 {
                let k = st.crews.iter().find(|k| k.band == run.band);
                let bd = b.bands.get(run.band);
                let at = k.and_then(|k| k.job.as_ref()).map_or(Vec2::ZERO, |j| j.at);
                let men: Vec<String> = bd.and_then(|bd| inf.squads.get(bd.squad)).map(|q| q.soldiers.iter().filter(|m| m.alive()).map(|m| format!("{:.0}{}{}", m.pos.distance(at), if m.crouch { "g" } else { "" }, if m.moving() { "m" } else { "" })).collect()).unwrap_or_default();
                eprintln!("rustline genieri: lo sbarramento non è stato fatto (lavoro {:?}, banda {:?}, uomini a {men:?}, ricci {hedgehogs} da {})", k.map(|k| (&k.job, k.lost, k.barrier)), bd.map(|bd| bd.state), run.h0);
                run.step = 9;
                exit.write(AppExit::from_code(1));
            }
        }
        // its next mine, watched by our first squad 25 m off: laid marked
        7 => {
            if let Some(j) = job(run.band).filter(|j| j.work == Work::Mine) {
                // the band set by it once; our squad held watching it
                if !run.placed {
                    set_by(&mut inf, &b, run.band, j.at);
                    run.placed = true;
                }
                held.0 = Some((j.at, 45.0));
                if let Some(q) = inf.squads.iter_mut().find(|q| q.side == Side::Player) {
                    for (i, m) in q.soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
                        // on the road, 25 m short of him on the side away from his first mine
                        let side = if run.first.y > j.at.y { -1.0 } else { 1.0 };
                        let p = j.at + Vec2::new(i as f32 * 1.5 - 2.0, side * 25.0);
                        (m.pos, m.prev, m.dest) = (p, p, None);
                        m.path.clear();
                        let d = j.at - p;
                        m.heading = d.x.atan2(d.y);
                    }
                }
            }
            if st.laid >= 2 {
                let at = st.done.iter().rev().find(|d| d.0 == Work::Mine).map(|d| d.1);
                run.watched = at.is_some_and(|at| mines.mines.iter().any(|m| m.at == at && m.seen));
                shot(&mut commands, format!("{prefix}-segnata.png"));
                println!("rustline genieri: la seconda mina posata sotto i nostri occhi, segnata {}", run.watched);
                (run.step, run.t) = (5, now);
            } else if now - run.t > 60.0 {
                let k = st.crews.iter().find(|k| k.band == run.band);
                let bd = b.bands.get(run.band);
                let at = k.and_then(|k| k.job.as_ref()).map_or(Vec2::ZERO, |j| j.at);
                let men: Vec<String> = bd.and_then(|bd| inf.squads.get(bd.squad)).map(|q| q.soldiers.iter().map(|m| format!("{:.0}{}{}{}", m.pos.distance(at), if m.crouch { "g" } else { "" }, if m.moving() { "m" } else { "" }, if m.alive() { "" } else { "x" })).collect()).unwrap_or_default();
                eprintln!("rustline genieri: la seconda mina non è stata posata (lavoro {:?}, banda {:?}, uomini a {men:?})", k.map(|k| (&k.job, k.lost, k.carried)), bd.map(|bd| bd.state));
                run.step = 9;
                exit.write(AppExit::from_code(1));
            }
        }
        // the tank at a stop 4 m from the first mine
        5 => {
            if let (Some(mine), Ok(mut t)) = (st.done.iter().find(|d| d.0 == Work::Mine).map(|d| d.1), tanks.single_mut()) {
                let p = mine + Vec2::new(4.0, 0.0);
                (t.pos, t.speed) = (p, 0.0);
                held.0 = Some((mine, 30.0));
            }
            if now - run.t > 3.0 {
                let laid = st.done.iter().find(|d| d.0 == Work::Mine).map(|d| d.1);
                let seen = laid.is_some_and(|at| mines.mines.iter().any(|m| m.at == at && m.seen && !m.dead));
                let ok = st.laid > 0 && hedgehogs >= run.h0 + 2 && seen && run.heard && run.watched;
                shot(&mut commands, format!("{prefix}-terra.png"));
                println!(
                    "rustline genieri: verdetto {ok} (mine posate {}, ricci in piedi {hedgehogs} (prima {}), mina vista dal carro fermo {seen}, ordine intercettato {}, mina segnata vedendo il geniere {})",
                    st.laid, run.h0, run.heard, run.watched
                );
                (run.step, run.t, run.ok) = (6, now, ok);
            }
        }
        // the charge's run: the nest taken, the band by it
        20 => {
            if let Some(k) = st.crews.iter().find(|k| k.job.as_ref().is_some_and(|j| j.work == Work::Nest)) {
                let at = k.job.as_ref().map(|j| j.at).unwrap_or_default();
                run.band = k.band;
                run.first = at;
                set_by(&mut inf, &b, k.band, at);
                held.0 = Some((at, 30.0));
                println!("rustline genieri: la banda {} al suo nido a {at:.0}", k.band);
                (run.step, run.t) = (21, now);
            } else if now > 90.0 {
                eprintln!("rustline genieri: nessun nido in quiete");
                run.step = 9;
                exit.write(AppExit::from_code(1));
            }
        }
        // the nest made: the battle at level 3, ours behind the bags, the band off
        21 => {
            if st.crews.iter().any(|k| k.band == run.band && k.nest) && now - run.t > 2.0 {
                shot(&mut commands, format!("{prefix}-nido.png"));
                let nest = run.first;
                if let Some(c) = b.command.as_mut() {
                    c.level = 3;
                }
                let away = (nest - tanks.iter().next().map_or(Vec2::ZERO, |t| t.pos)).normalize_or(Vec2::Y) * 35.0;
                set_by(&mut inf, &b, run.band, nest + away);
                if let Some(q) = inf.squads.iter_mut().find(|q| q.side == Side::Player) {
                    for (i, m) in q.soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
                        let p = nest + Vec2::new(i as f32 * 0.6 - 0.6, 0.0);
                        (m.pos, m.prev, m.dest) = (p, p, None);
                        m.path.clear();
                    }
                }
                let t = b.t;
                let tank = tanks.iter().next().map(|t| t.pos).unwrap_or_default();
                b.board.push(Contact { at: nest, err_m: 3.0, t, seen: true, why: Why::Seen });
                b.hull_board.push(Contact { at: tank, err_m: 5.0, t, seen: true, why: Why::Seen });
                held.0 = Some((nest, 40.0));
                println!("rustline genieri: nido fatto; i nostri dietro i sacchi a {nest:.0}, livello 3, carro segnalato");
                (run.step, run.t) = (22, now);
            } else if now - run.t > 40.0 {
                eprintln!("rustline genieri: il nido non è stato fatto");
                run.step = 9;
                exit.write(AppExit::from_code(1));
            }
        }
        // the charge set by our cover
        22 => {
            if let Some(ch) = charges.0.iter().find(|ch| ch.kg.is_none() && ch.at.xz().distance(run.first) < 6.0) {
                println!("rustline genieri: carica posata a {:.0}, {:.0} s di miccia", ch.at.xz(), ch.left_s);
                shot(&mut commands, format!("{prefix}-carica.png"));
                (run.step, run.t) = (23, now);
            } else if now - run.t > 90.0 {
                let k = st.crews.iter().find(|k| k.band == run.band);
                eprintln!("rustline genieri: nessuna carica sui ripari (lavoro {:?}, allerta {:?})", k.map(|k| (&k.job, k.breach)), b.command.as_ref().map(|c| c.picture.alert));
                run.step = 9;
                exit.write(AppExit::from_code(1));
            }
        }
        // its blast
        23 => {
            if !charges.0.iter().any(|ch| ch.kg.is_none() && ch.at.xz().distance(run.first) < 6.0) {
                shot(&mut commands, format!("{prefix}-scoppio.png"));
                let warned = b.radio.iter().any(|r| r.text.contains("Carica sul muro!"));
                let nest = st.crews.iter().any(|k| k.nest);
                let breach = st.crews.iter().any(|k| k.breach);
                run.ok = nest && breach && warned;
                println!("rustline genieri: verdetto {} (nido {nest}, carica posata e scoppiata {breach}, avviso alla radio {warned})", run.ok);
                (run.step, run.t) = (6, now);
            } else if now - run.t > 20.0 {
                eprintln!("rustline genieri: la carica non è scoppiata");
                run.step = 9;
                exit.write(AppExit::from_code(1));
            }
        }
        // the photo saved, the game shuts
        6 if now - run.t > 2.0 => {
            run.step = 9;
            exit.write(if run.ok { AppExit::Success } else { AppExit::from_code(1) });
        }
        _ => {}
    }
}
