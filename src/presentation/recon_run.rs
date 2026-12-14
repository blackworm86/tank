//! P8's proof (`RUSTLINE_P8=<prefix>`, any run that plays a stage, design/percezione-informazione.md §12 «P8 · I
//! ricognitori»): the band nearest our first squad with two men or more, held still (`Battle::raiders_still`), its
//! second man its radio man; our first squad made scouts, set 14 m from it on open ground with a clear line, watching it
//! (a sector toward it) and holding their fire. Once its card opens (`scout_watch_s`), and a second after,
//! `<prefix>-scheda.png`; then our men made snipers, and once its radio man is marked, `<prefix>-radiofonista.png`. The
//! verdict in the log, the exit code 1 if a step failed. Our men and the tank are kept alive.

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    campaign::recon::Recon,
    config::GameConfig,
    presentation::{ai_view::AiDebug, command_run::P10Look},
    systems::{
        combat::{Battle, sees_into},
        infantry::{Infantry, Posture, Side},
        orders::Sector,
    },
};

/// The proof's prefix (`RUSTLINE_P8`), if it runs.
pub fn prefix() -> Option<String> {
    std::env::var("RUSTLINE_P8").ok().filter(|s| !s.is_empty())
}

/// How far from the band our scouts stand, metres: well inside their sight, past touch.
const WATCH_M: f32 = 14.0;

/// Where P8's proof is.
#[derive(Default)]
pub struct ReconRun {
    step: u8,
    /// Real seconds when the step began, and when the awaited thing was first seen.
    t: f32,
    seen: Option<f32>,
    /// The band watched, and its squad.
    band: usize,
    squad: usize,
    /// The verdict of each step: the card, the mark.
    ok: [bool; 2],
    /// Where our men stand, man, spot and height: held there (a sniper would move off to his own distance).
    spots: Vec<(usize, Vec2, f32)>,
}

/// P8's proof, in Last (see the module).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_recon_run(
    (cfg, real): (Res<GameConfig>, Res<Time<Real>>),
    (inf, battle, recon): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<Res<Recon>>),
    mut debug: ResMut<AiDebug>,
    mut held: ResMut<P10Look>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<ReconRun>,
) {
    let Some(prefix) = prefix() else { return };
    if st.step == 9 {
        return;
    }
    let (Some(mut inf), Some(mut b), Some(recon)) = (inf, battle, recon) else { return };
    if b.bands.is_empty() {
        return;
    }
    let now = real.elapsed_secs();
    debug.0 = false;
    let shot = |commands: &mut Commands, name: String| {
        if let Some(d) = name.rsplit_once(['/', '\\']).map(|x| x.0) {
            let _ = std::fs::create_dir_all(d);
        }
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(name.clone()));
        println!("rustline p8: foto {name}");
    };
    // our side kept alive and silent, the raiders still
    for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player) {
        q.posture = Posture::Hold;
        q.soldiers.iter_mut().filter(|m| m.alive()).for_each(|m| m.hp = m.max_hp);
    }
    b.tank_hp = b.tank_hp.max(1.0);
    b.raiders_still = true;
    let Some(ours) = inf.squads.iter().position(|q| q.side == Side::Player && q.soldiers.iter().any(|m| m.alive())) else { return };
    let role = |id: &str| cfg.role.iter().position(|d| d.id == id);
    for &(i, p, y) in &st.spots {
        if let Some(m) = inf.squads[ours].soldiers.get_mut(i) {
            (m.pos, m.prev, m.y, m.dest) = (p, p, y, None);
            m.path.clear();
        }
    }
    match st.step {
        // the band, and our scouts by it
        0 => {
            let Some(scout) = role("scout") else { return };
            let home = inf.squads[ours].soldiers.iter().find(|m| m.alive()).map_or(Vec2::ZERO, |m| m.pos);
            let far = |k: usize| b.rep(&inf, k).map_or(f32::INFINITY, |p| p.distance(home));
            let mut order: Vec<usize> = (0..b.bands.len()).filter(|&k| inf.squads.get(b.bands[k].squad).is_some_and(|q| q.soldiers.iter().filter(|m| m.alive()).count() >= 2)).collect();
            order.sort_by(|&x, &y| far(x).total_cmp(&far(y)));
            let eye_m = cfg.combat.eye_m;
            let mut found = None;
            'band: for k in order {
                let Some(rep) = b.rep(&inf, k) else { continue };
                let s = b.bands[k].squad;
                let men: Vec<(Vec2, f32)> = inf.squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| (m.pos, m.y)).collect();
                for j in 0..16 {
                    let a = j as f32 * std::f32::consts::TAU / 16.0;
                    let p = rep + Vec2::new(a.sin(), a.cos()) * WATCH_M;
                    let Some(c) = inf.nav.cell_at(p).filter(|&c| inf.nav.standable(c, &cfg.pathing) && inf.nav.veil_at(c) == 0.0) else { continue };
                    let eye = Vec3::new(p.x, inf.nav.top_at(c) + eye_m, p.y);
                    if men.iter().all(|&(m, y)| sees_into(&inf.nav, eye, Vec3::new(m.x, y + 1.8, m.y))) {
                        found = Some((k, s, p, inf.nav.top_at(c), rep));
                        break 'band;
                    }
                }
            }
            let Some((k, s, p, y, rep)) = found else {
                eprintln!("rustline p8: nessuna banda con un posto aperto a {WATCH_M} m");
                st.step = 9;
                exit.write(AppExit::from_code(1));
                return;
            };
            let alive: Vec<usize> = inf.squads[s].soldiers.iter().enumerate().filter(|(_, m)| m.alive()).map(|(i, _)| i).collect();
            b.bands[k].radio = alive.get(1).copied();
            let to = rep - p;
            let face = to.x.atan2(to.y);
            let side = Vec2::new(to.y, -to.x).normalize_or_zero();
            let q = &mut inf.squads[ours];
            q.sector = Some(Sector { at: p, face, arc: std::f32::consts::FRAC_PI_2, depth: 60.0 });
            let n = q.soldiers.len();
            st.spots.clear();
            for (i, m) in q.soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
                let at = p + side * (i as f32 - n as f32 * 0.5) * 0.8;
                (m.role, m.pos, m.prev, m.y, m.heading, m.dest) = (scout, at, at, y, face, None);
                m.path.clear();
                st.spots.push((i, at, y));
            }
            println!("rustline p8: la banda {k} ({} uomini, radio uomo {:?}), i nostri esploratori a {WATCH_M} m", alive.len(), b.bands[k].radio);
            let radio_at = b.bands[k].radio.and_then(|i| inf.squads[s].soldiers.get(i)).map_or(rep, |m| m.pos);
            held.0 = Some((radio_at, 22.0));
            (st.step, st.t, st.seen, st.band, st.squad) = (1, now, None, k, s);
        }
        // the card
        1 => {
            if st.seen.is_none() && recon.card_open(st.band) {
                st.seen = Some(now);
                println!("rustline p8: la scheda si apre dopo {:.1} s: {:?}", now - st.t, crate::presentation::cards::band_card(&cfg.role, &b, &inf, st.band));
            }
            if st.seen.is_some_and(|s| now - s > 1.0) || now - st.t > 15.0 {
                st.ok[0] = st.seen.is_some();
                shot(&mut commands, format!("{prefix}-scheda.png"));
                // a sniper would move off to his own distance ("troppo vicini"): they stay held, and the photo is taken
                // as soon as the mark is
                if let Some(sniper) = role("sniper") {
                    for m in inf.squads[ours].soldiers.iter_mut().filter(|m| m.alive()) {
                        m.role = sniper;
                    }
                }
                (st.step, st.t, st.seen) = (2, now, None);
            }
        }
        // the radio man marked
        2 => {
            let radio = b.bands[st.band].radio.map(|i| (st.squad, i));
            if st.seen.is_none() && radio.is_some_and(|r| recon.marked.contains(&r)) {
                st.seen = Some(now);
                println!("rustline p8: il radiofonista marcato dopo {:.1} s", now - st.t);
            }
            if st.seen.is_some_and(|s| now - s > 0.4) || now - st.t > 10.0 {
                st.ok[1] = st.seen.is_some();
                shot(&mut commands, format!("{prefix}-radiofonista.png"));
                println!("rustline p8: verdetto scheda {}, radiofonista {}", st.ok[0], st.ok[1]);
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
