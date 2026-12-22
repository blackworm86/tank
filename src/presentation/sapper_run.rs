//! The engineers' proof (`RUSTLINE_SAPPER=<prefix>`, a stage with a band of the Horde's engineers, design/ia-generale.md
//! §2.9, step G2b). Once a band has taken its first work (at quiet, a mine on the main road), its men are set by the
//! spot so the run does not wait for their walk; the engineer kneeling at work, from above, `<prefix>-mina.png`. The
//! mine laid, the tank reported on the Horde's board brings the alarm: the band takes its barrier up the road; its men
//! set by that spot too, the two hedgehogs up, `<prefix>-sbarramento.png`. Last, the tank stopped 4 m from the mine
//! must see its stirred earth. The verdict in the log: a mine laid, two hedgehogs standing as obstacles, the mine seen.
//! The exit code 1 if not. Our men and the tank hold their fire and are kept alive.

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    horde::sapper::{Sappers, Work},
    presentation::command_run::P10Look,
    systems::{
        ai::{Contact, Why},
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
}

/// The engineers' proof, in Last (see the module).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_sapper_run(
    (real, mut vt): (Res<Time<Real>>, ResMut<Time<Virtual>>),
    (inf, battle, st, mines, enc): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<Res<Sappers>>, Option<ResMut<Mines>>, Option<ResMut<crate::campaign::encounters::Encounters>>),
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
    let (Some(mut inf), Some(mut b), Some(st), Some(mines)) = (inf, battle, st, mines) else { return };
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
    match run.step {
        // the first work taken: the band by its spot
        0 => {
            if let Some(k) = st.crews.iter().find(|k| k.job.as_ref().is_some_and(|j| j.work == Work::Mine)) {
                let at = k.job.as_ref().map(|j| j.at).unwrap_or_default();
                run.band = k.band;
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
                (run.step, run.t) = (5, now);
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
        // the tank at a stop 4 m from the mine
        5 => {
            if let (Some(mine), Ok(mut t)) = (st.done.iter().find(|d| d.0 == Work::Mine).map(|d| d.1), tanks.single_mut()) {
                let p = mine + Vec2::new(4.0, 0.0);
                (t.pos, t.speed) = (p, 0.0);
                held.0 = Some((mine, 30.0));
            }
            if now - run.t > 3.0 {
                let laid = st.done.iter().find(|d| d.0 == Work::Mine).map(|d| d.1);
                let seen = laid.is_some_and(|at| mines.mines.iter().any(|m| m.at == at && m.seen && !m.dead));
                let ok = st.laid > 0 && hedgehogs >= run.h0 + 2 && seen;
                shot(&mut commands, format!("{prefix}-terra.png"));
                println!("rustline genieri: verdetto {ok} (mine posate {}, ricci in piedi {hedgehogs} (prima {}), mina vista dal carro fermo {seen})", st.laid, run.h0);
                (run.step, run.t, run.ok) = (6, now, ok);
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
