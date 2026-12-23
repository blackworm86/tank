//! The engineers' proof (`RUSTLINE_SAPPER=<prefix>`, a stage with a band of the Horde's engineers, design/ia-generale.md
//! §2.9, step G2b). Once a band has taken its first work (at quiet, a mine on the main road), its men are set by the
//! spot so the run does not wait for their walk; the engineer kneeling at work, from above, `<prefix>-mina.png`. The
//! mine laid, the tank reported on the Horde's board brings the alarm: the band takes its barrier up the road; its men
//! set by that spot too, the two hedgehogs up, `<prefix>-sbarramento.png`; the tank brought 70 m from it hears the
//! band's next order. Then its next mine: our first squad set 25 m down the road watching the engineer at it, the mine
//! is laid marked, `<prefix>-segnata.png`. Last, the tank stopped 4 m from
//! the first mine must see its stirred earth. Then the tank is driven straight at the barrier from 25 m, at the middle of
//! the road, `<prefix>-carro.png`, and 5 m to its side. The verdict in the log: a mine laid, two hedgehogs standing as
//! obstacles, the engineers' order caught by our radio, the watched mine marked, the first mine seen by the tank, the
//! tank stopped at the middle of the road (driven round at the side is told, not judged). The exit code 1 if not. Our
//! men and the tank hold their fire and are kept alive.
//!
//! With `RUSTLINE_SAPPER_CARICA` set the run proves the nest and the charge on our cover instead: the band's mines taken
//! from it, at quiet it builds its nest of sandbags at its post, `<prefix>-nido.png`; then the general at level 3, our
//! first squad set behind the bags and reported, the tank reported (the battle), and the band 35 m off: its engineer
//! sets a charge 2 m short of ours, `<prefix>-carica.png`, the radio warns, ours run from it by themselves («Scappano
//! da soli», `<prefix>-fuga.png`), and it goes off, `<prefix>-scoppio.png`. The verdict: the nest made, the charge set
//! and gone off, the warning said, ours out of its blast's reach as it goes.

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
        PlayerControls,
        obstacles::Obstacle,
        tank::{DriveInput, Tank},
    },
    world::plot::PropKind,
};

/// The proof's prefix (`RUSTLINE_SAPPER`), if it runs.
pub fn prefix() -> Option<String> {
    std::env::var("RUSTLINE_SAPPER").ok().filter(|s| !s.is_empty())
}

/// The tank's drive the proof asks for, put into [`PlayerControls`] after the keys are read ([`push_drive`]); `None`:
/// the keys'.
#[derive(Resource, Default)]
pub struct SapperDrive(pub Option<DriveInput>);

/// The proof's drive into the controls, before the fixed steps read them and after the keys wrote theirs.
pub fn push_drive(drive: Res<SapperDrive>, mut controls: ResMut<PlayerControls>) {
    if let Some(d) = drive.0 {
        controls.drive = d;
    }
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
    /// The barrier's spot and the way along the road the tank drives at it (away from the mines laid).
    bar: Vec2,
    /// See [`Self::bar`].
    along: Vec2,
    /// The tank set at its start for the drive at the barrier.
    set: bool,
    /// The farthest the tank got past the hedgehogs' line on this drive, metres (negative short of it).
    gone: f32,
    /// Whether it got past, driving 5 m to the road's one side, 5 m to its other, and at its middle.
    passed: [Option<bool>; 3],
    /// The tank's top speed on this drive, m/s.
    top: f32,
    /// The band gave its barrier up: no narrow within reach where the tank cannot pass beside it (§2.9, provisional).
    no_bar: bool,
    /// The charge on our cover: our first squad's men nearest it as it goes off, metres («Scappano da soli»).
    near_m: f32,
    /// The photo of their run taken.
    ran_shot: bool,
    /// Our first squad's suppression as the charge was set, the highest: under fire a pinned man crawls instead of
    /// running (the rules as they are); the proof clears it during the fuse, to see the run itself.
    sup0: Option<f32>,
    /// The men's line as it goes said.
    told: bool,
}

/// The engineers' proof, in Last (see the module).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_sapper_run(
    (real, mut vt): (Res<Time<Real>>, ResMut<Time<Virtual>>),
    (inf, battle, st, mines, enc): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<ResMut<Sappers>>, Option<ResMut<Mines>>, Option<ResMut<crate::campaign::encounters::Encounters>>),
    charges: Res<Charges>,
    obstacles: Query<&Obstacle>,
    mut tanks: Query<&mut Tank>,
    mut drive: ResMut<SapperDrive>,
    cfg: Res<crate::config::GameConfig>,
    mut debug: ResMut<crate::presentation::ai_view::AiDebug>,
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
    // the photos without the debug view's lines (F3)
    debug.0 = false;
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
        // (a mortar or a molotov kills in one go: the proof's men cannot die, so where they stand can be measured)
        q.soldiers.iter_mut().filter(|m| m.alive()).for_each(|m| (m.max_hp, m.hp) = (m.max_hp.max(1.0e6), m.max_hp.max(1.0e6)));
    }
    b.tank_hp = b.tank_max;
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
            } else if st.crews.iter().any(|k| k.band == run.band && k.barrier) && !st.done.iter().any(|d| d.0 == Work::Barrier) {
                // no narrow where the tank cannot pass beside it: no barrier in the open, its next work
                println!("rustline genieri: nessuno sbarramento, nessuna strettoia chiusa ai lati entro la portata: la banda passa alla mina");
                run.no_bar = true;
                // the tank 70 m off the band, within our radio's reach of its next order
                let band_at = b.bands.get(run.band).and_then(|bd| inf.squads.get(bd.squad)).and_then(|q| q.soldiers.iter().find(|m| m.alive())).map_or(run.first, |m| m.pos);
                if let Ok(mut t) = tanks.single_mut() {
                    (t.pos, t.speed) = (band_at - Vec2::new(0.0, 70.0), 0.0);
                }
                (run.step, run.t) = (7, now);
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
                let ok = st.laid > 0 && (run.no_bar || hedgehogs >= run.h0 + 2) && seen && run.heard && run.watched;
                shot(&mut commands, format!("{prefix}-terra.png"));
                println!(
                    "rustline genieri: verdetto {ok} (mine posate {}, ricci in piedi {hedgehogs} (prima {}), mina vista dal carro fermo {seen}, ordine intercettato {}, mina segnata vedendo il geniere {})",
                    st.laid, run.h0, run.heard, run.watched
                );
                // then the tank driven at the barrier: its two hedgehogs, which way the road runs through them
                let at = st.done.iter().rev().find(|d| d.0 == Work::Barrier).map_or(run.bar, |d| d.1);
                let mut hh: Vec<Vec2> = obstacles.iter().filter(|o| o.kind == PropKind::Hedgehog).map(|o| o.at.xz()).collect();
                hh.sort_by(|a, z| a.distance(at).total_cmp(&z.distance(at)));
                let along = if hh.len() >= 2 { (hh[1] - hh[0]).normalize_or(Vec2::X).perp() } else { Vec2::Y };
                // from the side whose 25 m of road before the barrier has no mine on it
                let clear = |w: Vec2| !mines.mines.iter().any(|m| !m.dead && (0.0..=27.0).contains(&(at - m.at).dot(w)) && (m.at - at).perp_dot(w).abs() < 8.0);
                run.along = if clear(along) || !clear(-along) { along } else { -along };
                run.bar = at;
                if hh.len() >= 2 && !run.no_bar {
                    println!(
                        "rustline genieri: sbarramento a {at:.1}: ricci a {:.1} e {:.1}, a {:.1} e {:.1} m dal punto del lavoro, {:.1} m fra i centri",
                        hh[0],
                        hh[1],
                        hh[0].distance(at),
                        hh[1].distance(at),
                        hh[0].distance(hh[1])
                    );
                }
                (run.step, run.t, run.ok) = (if run.no_bar { 6 } else { 10 }, now, ok);
            }
        }
        // the tank driven straight at the barrier from 25 m, 5 m to the road's one side (10), 5 m to its other (11), at
        // its middle (12): the middle must be stopped by the hedgehogs; the sides say whether it is driven round easily
        10..=12 => {
            const SIDE: [f32; 3] = [5.0, -5.0, 0.0];
            let k = usize::from(run.step - 10);
            let Ok(mut t) = tanks.single_mut() else { return };
            if !run.set {
                (t.pos, t.speed, t.heading) = (run.bar - run.along * 25.0 + run.along.perp() * SIDE[k], 0.0, run.along.x.atan2(run.along.y));
                held.0 = Some((run.bar, 35.0));
                (run.set, run.t, run.gone, run.top) = (true, now, f32::MIN, 0.0);
            }
            b.tank_hp = b.tank_max;
            drive.0 = Some(DriveInput { fwd: 1.0, turn: 0.0, fast: true });
            let gone = (t.pos - run.bar).dot(run.along);
            run.gone = run.gone.max(gone);
            run.top = run.top.max(t.speed.abs());
            // past the hedgehogs' line by 3 m: alongside them and through
            if gone > 3.0 || now - run.t > 14.0 {
                let passed = gone > 3.0;
                println!(
                    "rustline genieri: il carro guidato dritto contro lo sbarramento, {}: {} (al massimo {:.1} m oltre la linea dei ricci, {:.1} m di lato, velocità massima {:.1} m/s)",
                    if SIDE[k] == 0.0 { "al centro della strada".to_owned() } else { format!("{:+.0} m di lato", SIDE[k]) },
                    if passed { "passa" } else if run.top < 0.5 { "non è partito" } else { "fermato" },
                    run.gone,
                    (t.pos - run.bar).perp_dot(run.along),
                    run.top
                );
                if SIDE[k] == 0.0 {
                    shot(&mut commands, format!("{prefix}-carro.png"));
                }
                run.passed[k] = Some(passed);
                drive.0 = None;
                run.set = false;
                if k < 2 {
                    (run.step, run.t) = (run.step + 1, now);
                } else {
                    // the barrier must stop a tank on the road; round its sides is the map's (open ground or not)
                    run.ok &= run.passed[2] == Some(false);
                    println!("rustline genieri: verdetto con il carro {} (al centro passa {:?}, di lato passa {:?} e {:?})", run.ok, run.passed[2], run.passed[0], run.passed[1]);
                    (run.step, run.t) = (6, now);
                }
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
        // the charge set by our cover; till then our first squad kept behind the bags, no order of its own to walk to
        22 => {
            if let Some(q) = inf.squads.iter_mut().find(|q| q.side == Side::Player)
                && !charges.0.iter().any(|ch| ch.kg.is_none() && ch.at.xz().distance(run.first) < 6.0)
            {
                (q.order, q.sector) = (None, None);
                for (i, m) in q.soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
                    let p = run.first + Vec2::new(i as f32 * 0.6 - 0.6, 0.0);
                    (m.pos, m.prev, m.dest) = (p, p, None);
                    m.path.clear();
                }
            }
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
        // its blast; meanwhile ours run from it by themselves («Scappano da soli»): how near they are as it goes
        23 => {
            if let Some(ch) = charges.0.iter().find(|ch| ch.kg.is_none() && ch.at.xz().distance(run.first) < 6.0) {
                let at = ch.at.xz();
                if let Some(q) = inf.squads.iter_mut().find(|q| q.side == Side::Player) {
                    run.sup0.get_or_insert(q.soldiers.iter().filter(|m| m.alive()).map(|m| m.sup).fold(0.0, f32::max));
                    q.soldiers.iter_mut().for_each(|m| m.sup = 0.0);
                }
                if ch.left_s < 0.3 && run.ran_shot && !run.told {
                    run.told = true;
                    // each of our first squad's men as it goes: how far, his suppression, his way left (the run's why)
                    let men: Vec<String> = inf.squads.iter().find(|q| q.side == Side::Player).map(|q| q.soldiers.iter().filter(|m| m.alive()).map(|m| format!("{:.1} m sop {:.0} via {} ordine {:?}", m.pos.distance(at), m.sup, m.path.len(), q.order)).collect()).unwrap_or_default();
                    println!("rustline genieri: allo scoppio i nostri: {men:?}");
                }
                run.near_m = inf.squads.iter().find(|q| q.side == Side::Player).map_or(f32::MAX, |q| q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos.distance(at)).fold(f32::MAX, f32::min));
                if !run.ran_shot && ch.left_s < 3.0 {
                    shot(&mut commands, format!("{prefix}-fuga.png"));
                    run.ran_shot = true;
                }
                if now - run.t > 20.0 {
                    eprintln!("rustline genieri: la carica non è scoppiata");
                    run.step = 9;
                    exit.write(AppExit::from_code(1));
                }
            } else {
                shot(&mut commands, format!("{prefix}-scoppio.png"));
                let warned = b.radio.iter().any(|r| r.text.contains("Carica sul muro!"));
                let nest = st.crews.iter().any(|k| k.nest);
                let breach = st.crews.iter().any(|k| k.breach);
                let reach = crate::world::damage::men_reach_m(&cfg.damage, cfg.charge.kg, 0.0);
                // nobody of ours left to measure is no proof
                let ran = run.near_m < f32::MAX && run.near_m > reach;
                let fled = b.radio.iter().any(|r| r.text.contains("via dalla carica"));
                run.ok = nest && breach && warned && ran && fled;
                println!(
                    "rustline genieri: verdetto {} (nido {nest}, carica posata e scoppiata {breach}, avviso alla radio {warned}, i nostri scappati da soli {fled}, il più vicino a {:.1} m allo scoppio, raggio {reach:.1} m; soppressione dei nostri alla carica {:.0}, tolta per la prova)",
                    run.ok, run.near_m, run.sup0.unwrap_or(0.0)
                );
                (run.step, run.t) = (6, now);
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
