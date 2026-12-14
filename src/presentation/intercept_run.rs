//! P11's proof (`RUSTLINE_P11=<prefix>`, any run that plays a stage, design/percezione-informazione.md §12 «P11 · Le
//! intercettazioni»): the band nearest the tank with two men or more is set 45 m from the tank on open ground, its second
//! man its radio man, our first squad (no scouts) by it within touch, so the band sees us and sends a report by radio.
//! With the tank's radio as it is, the line on our radio (open, its last lines): `<prefix>-base.png`; then the radio
//! upgraded (`Battle::radio_level` 1), the band made to notice us again: the line with the place and the circle on the
//! map, `<prefix>-potenziata.png`. The verdict in the log, the exit code 1 if a step failed.

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    config::GameConfig,
    presentation::{ai_view::AiDebug, command_run::P10Look, interface::UiState},
    systems::{
        ai::BandState,
        combat::{Battle, sees_into},
        infantry::{Infantry, Posture, Side},
        tank::Tank,
    },
};

/// The proof's prefix (`RUSTLINE_P11`), if it runs.
pub fn prefix() -> Option<String> {
    std::env::var("RUSTLINE_P11").ok().filter(|s| !s.is_empty())
}

/// How far from the tank the band is set, metres.
const BAND_M: f32 = 45.0;

/// Where P11's proof is.
#[derive(Default)]
pub struct InterceptRun {
    step: u8,
    /// Real seconds when the step began, and when the line was heard.
    t: f32,
    seen: Option<f32>,
    band: usize,
    /// The lines heard so far, to tell the new one.
    heard: usize,
    /// The verdict: base line, line with a place.
    ok: [bool; 2],
}

/// The intercepted lines on the battle's radio.
fn heard(b: &Battle) -> Vec<String> {
    b.radio.iter().filter(|l| l.text.starts_with("Intercettato")).map(|l| l.text.clone()).collect()
}

/// P11's proof, in Last (see the module).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_intercept_run(
    (cfg, real): (Res<GameConfig>, Res<Time<Real>>),
    (inf, battle, ui): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<ResMut<UiState>>),
    tanks: Query<&Tank>,
    mut debug: ResMut<AiDebug>,
    mut held: ResMut<P10Look>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<InterceptRun>,
) {
    let Some(prefix) = prefix() else { return };
    if st.step == 9 {
        return;
    }
    let (Some(mut inf), Some(mut b), Some(mut ui), Ok(tank)) = (inf, battle, ui, tanks.single()) else { return };
    if b.bands.is_empty() {
        return;
    }
    let now = real.elapsed_secs();
    debug.0 = false;
    ui.radio_open = true;
    let shot = |commands: &mut Commands, name: String| {
        if let Some(d) = name.rsplit_once(['/', '\\']).map(|x| x.0) {
            let _ = std::fs::create_dir_all(d);
        }
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(name.clone()));
        println!("rustline p11: foto {name}");
    };
    // our side kept alive and silent
    for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player) {
        q.posture = Posture::Hold;
        q.soldiers.iter_mut().filter(|m| m.alive()).for_each(|m| m.hp = m.max_hp);
    }
    b.tank_hp = b.tank_hp.max(1.0);
    let Some(ours) = inf.squads.iter().position(|q| q.side == Side::Player && q.soldiers.iter().any(|m| m.alive())) else { return };
    match st.step {
        // the band by the tank, our men by the band
        0 => {
            let rifle = cfg.role.iter().position(|d| d.id == "rifle").unwrap_or(0);
            let order: Vec<usize> = (0..b.bands.len()).filter(|&k| inf.squads.get(b.bands[k].squad).is_some_and(|q| q.soldiers.iter().filter(|m| m.alive()).count() >= 2)).collect();
            let eye_m = cfg.combat.eye_m;
            let tank_at = tank.pos;
            let mut spot = None;
            for j in 0..32 {
                let a = j as f32 * std::f32::consts::TAU / 32.0;
                let p = tank_at + Vec2::new(a.sin(), a.cos()) * BAND_M;
                let q = p + Vec2::new(a.sin(), a.cos()) * 3.0;
                let ok = |p: Vec2| inf.nav.cell_at(p).filter(|&c| inf.nav.standable(c, &cfg.pathing) && inf.nav.veil_at(c) == 0.0);
                if let (Some(c), Some(d)) = (ok(p), ok(q))
                    && sees_into(&inf.nav, Vec3::new(p.x, inf.nav.top_at(c) + eye_m, p.y), Vec3::new(q.x, inf.nav.top_at(d) + eye_m, q.y))
                {
                    spot = Some((p, inf.nav.top_at(c), q, inf.nav.top_at(d)));
                    break;
                }
            }
            let (Some(&k), Some((p, py, q, qy))) = (order.first(), spot) else {
                eprintln!("rustline p11: nessuna banda o nessun posto aperto a {BAND_M} m dal carro");
                st.step = 9;
                exit.write(AppExit::from_code(1));
                return;
            };
            let s = b.bands[k].squad;
            for (i, m) in inf.squads[s].soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
                let at = p + Vec2::new(i as f32 * 0.5, 0.0);
                (m.pos, m.prev, m.y, m.dest) = (at, at, py, None);
                m.path.clear();
            }
            let alive: Vec<usize> = inf.squads[s].soldiers.iter().enumerate().filter(|(_, m)| m.alive()).map(|(i, _)| i).collect();
            b.bands[k].radio = alive.get(1).copied();
            for (i, m) in inf.squads[ours].soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
                let at = q + Vec2::new(i as f32 * 0.6, 0.0);
                (m.role, m.pos, m.prev, m.y, m.dest) = (rifle, at, at, qy, None);
                m.path.clear();
            }
            b.raiders_still = false;
            b.radio_level = 0;
            b.radio.clear();
            println!("rustline p11: la banda {k} a {BAND_M} m dal carro, i nostri a un passo, radio di base");
            held.0 = Some((tank_at.lerp(p, 1.0), 40.0));
            (st.step, st.t, st.seen, st.band, st.heard) = (1, now, None, k, 0);
        }
        // the base radio: the line without a place
        1 => {
            let h = heard(&b);
            if st.seen.is_none() && !h.is_empty() {
                st.seen = Some(now);
                println!("rustline p11: base, alla radio: {h:?}");
            }
            if st.seen.is_some_and(|s| now - s > 1.0) || now - st.t > 20.0 {
                st.ok[0] = st.seen.is_some() && b.intercepts.is_empty();
                shot(&mut commands, format!("{prefix}-base.png"));
                // the radio upgraded, the band made to notice us again
                st.heard = h.len();
                b.radio_level = 1;
                let band = &mut b.bands[st.band];
                (band.state, band.contact, band.notice) = (BandState::Calm, None, Vec::new());
                b.reports.clear();
                b.board.clear();
                (st.step, st.t, st.seen) = (2, now, None);
            }
        }
        // the upgraded radio: the line with the place, and its circle
        2 => {
            let h = heard(&b);
            if st.seen.is_none() && h.len() > st.heard {
                st.seen = Some(now);
                println!("rustline p11: potenziata, alla radio: {:?}, cerchi {:?}", h.last(), b.intercepts);
            }
            if st.seen.is_some_and(|s| now - s > 1.0) || now - st.t > 20.0 {
                st.ok[1] = st.seen.is_some() && !b.intercepts.is_empty() && h.last().is_some_and(|l| l.contains(" m, "));
                shot(&mut commands, format!("{prefix}-potenziata.png"));
                println!("rustline p11: verdetto base {}, potenziata {}", st.ok[0], st.ok[1]);
                (st.step, st.t) = (3, now);
            }
        }
        3 if now - st.t > 1.5 => {
            st.step = 9;
            exit.write(if st.ok.iter().all(|&k| k) { AppExit::Success } else { AppExit::from_code(1) });
        }
        _ => {}
    }
}
