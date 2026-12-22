//! The siege's proof (`RUSTLINE_SIEGE=<prefix>`, a campaign stage with a siege of the Horde's on its settlement,
//! design/ia-generale.md §3.1, step G6d). Our first squad goes by the settlement, which sends the attack in at once;
//! once its two bands are close, from above, `<prefix>-assalto.png`. Then, by default, the attack's men are put out of
//! the fight with ours there (the siege broken, `<prefix>-rotto.png`); with `RUSTLINE_SIEGE_FALL=1`, the militia is,
//! with ours kept away (the settlement fallen, `<prefix>-caduto.png`). The verdict in the log: how it ended and what
//! the map holds after it (the siege off the list, the settlement quiet or occupied). The exit code 1 if it is not
//! as expected. Our men and the tank are kept alive and hold their fire; the militia too, until it is to fall.

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    campaign::{
        CampaignRun,
        encounters::Encounters,
        ops::OpKind,
        sector::SectorPlay,
        siege::End,
    },
    presentation::command_run::P10Look,
    systems::{
        combat::Battle,
        infantry::{Infantry, Posture, Side},
    },
};

/// The proof's prefix (`RUSTLINE_SIEGE`), if it runs.
pub fn prefix() -> Option<String> {
    std::env::var("RUSTLINE_SIEGE").ok().filter(|s| !s.is_empty())
}

/// Where the siege's proof is.
#[derive(Default)]
pub struct SiegeRun {
    step: u8,
    /// Real seconds when the step began.
    t: f32,
    /// The verdict.
    ok: bool,
}

/// The siege's proof, in Last (see the module).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_siege_run(
    real: Res<Time<Real>>,
    (inf, battle, play, run, enc): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<Res<SectorPlay>>, Option<Res<CampaignRun>>, Option<Res<Encounters>>),
    mut held: ResMut<P10Look>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<SiegeRun>,
) {
    let Some(prefix) = prefix() else { return };
    if st.step == 9 {
        return;
    }
    let (Some(mut inf), Some(mut b), Some(play), Some(run), Some(enc)) = (inf, battle, play, run, enc) else { return };
    let now = real.elapsed_secs();
    let fall = std::env::var_os("RUSTLINE_SIEGE_FALL").is_some();
    let shot = |commands: &mut Commands, name: String| {
        if let Some(d) = name.rsplit_once(['/', '\\']).map(|x| x.0) {
            let _ = std::fs::create_dir_all(d);
        }
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(name.clone()));
        println!("rustline assedio: foto {name}");
    };
    // our side kept alive and silent; the militia too, unless it is to fall
    let militia: Vec<usize> = enc.militia.iter().map(|m| m.0).collect();
    for (s, q) in inf.squads.iter_mut().enumerate().filter(|(_, q)| q.side == Side::Player) {
        let theirs = militia.contains(&s);
        if !theirs {
            q.posture = Posture::Hold;
        }
        if !theirs || !fall {
            q.soldiers.iter_mut().filter(|m| m.alive()).for_each(|m| m.hp = m.max_hp);
        }
    }
    b.tank_hp = b.tank_hp.max(1.0);
    let Some(sg) = play.siege.clone() else {
        if now > 40.0 {
            eprintln!("rustline assedio: nessun assedio su questa tappa");
            st.step = 9;
            exit.write(AppExit::from_code(1));
        }
        return;
    };
    if !sg.played {
        eprintln!("rustline assedio: l'assedio non si gioca su questa tappa");
        st.step = 9;
        exit.write(AppExit::from_code(1));
        return;
    }
    let attackers: Vec<usize> = sg.bands.iter().filter_map(|&bi| b.bands.get(bi)).map(|bd| bd.squad).collect();
    // the camera between the settlement and the attack's men still standing
    let theirs: Vec<Vec2> = attackers.iter().filter_map(|&s| inf.squads.get(s)).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive()).map(|m| m.pos).collect();
    let mid = if theirs.is_empty() { sg.at } else { (sg.at + theirs.iter().copied().sum::<Vec2>() / theirs.len() as f32) * 0.5 };
    held.0 = Some((mid, 100.0));
    match st.step {
        // ours by the settlement (the attack goes in), or kept away for the fall: the attack at its time
        0 => {
            if !fall && let Some(s) = inf.squads.iter().position(|q| q.side == Side::Player && !q.ward && q.faction.is_none() && q.soldiers.iter().any(|m| m.alive())) {
                for (i, m) in inf.squads[s].soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
                    let p = sg.at + Vec2::new(-12.0 + i as f32 * 0.8, 10.0);
                    (m.pos, m.prev, m.dest) = (p, p, None);
                    m.path.clear();
                }
                println!("rustline assedio: la squadra {s} accanto al borgo a {:.0}", sg.at);
            }
            (st.step, st.t) = (1, now);
        }
        // the attack close to the settlement, from above
        1 => {
            let close = attackers.iter().filter_map(|&s| inf.squads.get(s)).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive() && m.pos.distance(sg.at) <= 40.0).count();
            if sg.t0.is_some() && (close >= 5 || now - st.t > 45.0) {
                shot(&mut commands, format!("{prefix}-assalto.png"));
                println!("rustline assedio: {close} uomini dell'Orda entro 40 m dal borgo");
                (st.step, st.t) = (2, now);
            }
        }
        // the blow: the attack down (broken), or the militia (fallen)
        2 if now - st.t > 2.0 => {
            let down: Vec<usize> = if fall { militia.clone() } else { attackers.clone() };
            for s in down {
                if let Some(q) = inf.squads.get_mut(s) {
                    q.soldiers.iter_mut().filter(|m| m.alive()).for_each(|m| m.hp = 0.0);
                }
            }
            println!("rustline assedio: fuori combattimento {}", if fall { "la milizia" } else { "le bande dell'assedio" });
            (st.step, st.t) = (3, now);
        }
        3 if sg.end.is_some() || now - st.t > 15.0 => {
            shot(&mut commands, format!("{prefix}-{}.png", if fall { "caduto" } else { "rotto" }));
            let c = &run.save.camp;
            let node = run.save.node;
            let gone = !c.ops.iter().any(|o| o.node == node && o.kind == OpKind::Siege);
            let state = c.nodes[node].st.clone().unwrap_or_default();
            let want = if fall { (End::Fallen, "occupato") } else { (End::Broken, "tranquillo") };
            let ok = sg.end == Some(want.0) && gone && state == want.1;
            println!("rustline assedio: verdetto {ok} (fine {:?}, assedio tolto dalla lista {gone}, borgo {state}, pressione {}, reputazione dei {} {})", sg.end, c.pressure, sg.fac, c.rep.get(&sg.fac).copied().unwrap_or(0));
            (st.step, st.t, st.ok) = (4, now, ok);
        }
        // the photo saved, the game shuts
        4 if now - st.t > 2.0 => {
            st.step = 9;
            exit.write(if st.ok { AppExit::Success } else { AppExit::from_code(1) });
        }
        _ => {}
    }
}
