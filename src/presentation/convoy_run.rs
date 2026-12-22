//! The convoy's proof (`RUSTLINE_CONVOY=<prefix>`, a campaign stage with a convoy of the Horde's, design/ia-generale.md
//! §3.1, step G6c): the convoy set off 5 s into the fight (the automatic run leaves the stage soon); once its truck is
//! on the road, from above, `<prefix>-camion.png`, the truck with its name
//! and its bikes; then, the truck made unaware of us, its bikes put out of the fight (the first blow, so its escort is
//! taken by surprise), our first squad set by the truck and the Horde's men and vehicles by it out of the fight too; once it ends, `<prefix>-preso.png`, and the verdict in the log: taken by surprise, the
//! prisoners a squad of ours (a convoy of supplies: its cargo paid in scrap). The exit code 1 if it is not. Our men and the tank are kept alive and hold their fire.

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    campaign::{
        convoy::{End, TRUCK_TITLE},
        sector::SectorPlay,
        squads::SquadLink,
    },
    horde::Fleet,
    presentation::command_run::P10Look,
    systems::{
        combat::Battle,
        infantry::{Infantry, Posture, Side},
    },
};

/// The proof's prefix (`RUSTLINE_CONVOY`), if it runs.
pub fn prefix() -> Option<String> {
    std::env::var("RUSTLINE_CONVOY").ok().filter(|s| !s.is_empty())
}

/// Where the convoy's proof is.
#[derive(Default)]
pub struct ConvoyRun {
    step: u8,
    /// Real seconds when the step began.
    t: f32,
    /// Where the truck was taken.
    at: Vec2,
    /// The squads of ours that joined before the truck was taken.
    joined0: usize,
    /// The verdict.
    ok: bool,
    /// The scrap before the truck was taken.
    scrap0: i32,
}

/// The convoy's proof, in Last (see the module).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_convoy_run(
    real: Res<Time<Real>>,
    (inf, battle, fleet, play, link): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<ResMut<Fleet>>, Option<ResMut<SectorPlay>>, Option<Res<SquadLink>>),
    scrap: Option<Res<crate::campaign::economy::Scrap>>,
    mut held: ResMut<P10Look>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<ConvoyRun>,
) {
    let Some(prefix) = prefix() else { return };
    if st.step == 9 {
        return;
    }
    let (Some(mut inf), Some(mut b), Some(mut fleet), Some(mut play), Some(link)) = (inf, battle, fleet, play, link) else { return };
    let now = real.elapsed_secs();
    // the convoy sets off at once, before the automatic run leaves the stage
    if let Some(cv) = play.convoy.as_mut().filter(|c| !c.set_off) {
        cv.start_t = cv.start_t.min(5.0);
    }
    let shot = |commands: &mut Commands, name: String| {
        if let Some(d) = name.rsplit_once(['/', '\\']).map(|x| x.0) {
            let _ = std::fs::create_dir_all(d);
        }
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(name.clone()));
        println!("rustline convoglio: foto {name}");
    };
    // our side kept alive and silent
    for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player) {
        q.posture = Posture::Hold;
        q.soldiers.iter_mut().filter(|m| m.alive()).for_each(|m| m.hp = m.max_hp);
    }
    b.tank_hp = b.tank_hp.max(1.0);
    let truck = fleet.vehs.iter().find(|v| v.title.as_deref() == Some(TRUCK_TITLE) && v.hit.alive()).map(|v| (v.d.pos, v.wps.clone()));
    match st.step {
        // the truck on the road, from above
        0 => {
            if let Some((at, _)) = truck {
                held.0 = Some((at, 70.0));
                println!("rustline convoglio: il camion sulla strada a {at:.0}");
                (st.step, st.t) = (1, now);
            } else if play.convoy.is_none() && now > 30.0 {
                eprintln!("rustline convoglio: nessun convoglio su questa tappa");
                st.step = 9;
                exit.write(AppExit::from_code(1));
            }
        }
        1 => {
            if let Some((at, _)) = truck {
                held.0 = Some((at, 70.0));
            }
            if now - st.t > 4.0 {
                shot(&mut commands, format!("{prefix}-camion.png"));
                (st.step, st.t) = (6, now);
            }
        }
        // the truck unaware of us: what it may have heard of the fight before is forgotten, a second ahead of the blow
        6 => {
            for v in fleet.vehs.iter_mut().filter(|v| v.title.as_deref() == Some(TRUCK_TITLE)) {
                (v.alert, v.foe, v.notice) = (None, None, 0.0);
            }
            if now - st.t > 1.0 {
                (st.step, st.t) = (2, now);
            }
        }
        // the ambush: its bikes out of the fight while the truck knows nothing, our first squad by it
        2 => {
            let Some((at, wps)) = truck else {
                eprintln!("rustline convoglio: il camion non c'è più prima della presa");
                st.step = 9;
                exit.write(AppExit::from_code(1));
                return;
            };
            let t = fleet.now;
            for v in fleet.vehs.iter_mut().filter(|v| v.title.is_none() && v.wps == wps) {
                (v.hit.hp, v.hit.dead_t) = (0.0, Some(t));
            }
            let ours = inf.squads.iter().position(|q| q.side == Side::Player && !q.ward && q.soldiers.iter().any(|m| m.alive()));
            if let Some(s) = ours {
                for (i, m) in inf.squads[s].soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
                    let p = at + Vec2::new(5.0 + i as f32 * 0.8, 3.0);
                    (m.pos, m.prev, m.dest) = (p, p, None);
                    m.path.clear();
                }
            }
            st.joined0 = link.joined.len();
            st.scrap0 = scrap.as_ref().map_or(0, |s| s.0);
            st.at = at;
            println!("rustline convoglio: moto di scorta fuori combattimento, la squadra {ours:?} accanto al camion a {at:.0}");
            (st.step, st.t) = (3, now);
        }
        // the escort that got down out of the fight too, till the truck is taken
        3 => {
            held.0 = Some((st.at, 50.0));
            let guard = 30.0;
            let by = truck.map_or(st.at, |t| t.0);
            for m in inf.squads.iter_mut().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter_mut()).filter(|m| m.alive() && m.pos.distance(by) <= guard) {
                m.hp = 0.0;
            }
            let t = fleet.now;
            for v in fleet.vehs.iter_mut().filter(|v| v.title.as_deref() != Some(TRUCK_TITLE) && v.hit.alive() && v.d.pos.distance(by) <= guard) {
                (v.hit.hp, v.hit.dead_t) = (0.0, Some(t));
            }
            // our first squad stays by the truck, which may still roll on after it unloads
            if let Some(s) = inf.squads.iter().position(|q| q.side == Side::Player && !q.ward && q.soldiers.iter().any(|m| m.alive())) {
                for (i, m) in inf.squads[s].soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive() && m.pos.distance(by) > 6.0) {
                    let p = by + Vec2::new(4.0 + i as f32 * 0.8, 3.0);
                    (m.pos, m.prev, m.dest) = (p, p, None);
                    m.path.clear();
                }
            }
            let end = play.convoy.as_ref().and_then(|c| c.end);
            if end.is_none() && now - st.t > 20.0 {
                let men = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive() && m.on_field() && m.pos.distance(by) <= guard).count();
                let vehs: Vec<_> = fleet.vehs.iter().filter(|v| v.title.as_deref() != Some(TRUCK_TITLE) && v.hit.alive() && v.d.pos.distance(by) <= guard).map(|v| (v.title.clone(), v.d.pos)).collect();
                println!("rustline convoglio: non preso, camion a {by:.0}, uomini dell'Orda vicini {men}, mezzi vicini {vehs:?}");
            }
            if end.is_some() || now - st.t > 20.0 {
                (st.step, st.t) = (4, now);
            }
        }
        4 if now - st.t > 2.5 => {
            shot(&mut commands, format!("{prefix}-preso.png"));
            let end = play.convoy.as_ref().and_then(|c| c.end);
            let joined = link.joined.len() > st.joined0;
            let paid = scrap.as_ref().map_or(0, |s| s.0) - st.scrap0;
            // a convoy of prisoners frees them; one of supplies pays its cargo
            let supply = play.convoy.as_ref().and_then(|c| c.kind) == Some(crate::campaign::ops::OpKind::Supply);
            let ok = end == Some(End::Taken { surprised: true }) && if supply { paid > 0 } else { joined };
            println!("rustline convoglio: verdetto {ok} (fine {end:?}, rifornimenti {supply}, rottami +{paid}, una squadra di ex prigionieri {joined}: {:?})", link.joined.last());
            (st.step, st.t, st.ok) = (5, now, ok);
        }
        // the photo saved, the game shuts
        5 if now - st.t > 2.0 => {
            st.step = 9;
            exit.write(if st.ok { AppExit::Success } else { AppExit::from_code(1) });
        }
        _ => {}
    }
}
