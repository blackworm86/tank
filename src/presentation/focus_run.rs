//! P9's proof (`--ai` with `RUSTLINE_AI_P9=1`, design/percezione-informazione.md §12 «P9 · Il bersaglio di banda»):
//! the band's target, filmed. On the showcase's open level spot ([`super::vetrina::open_spot`]) a band of four rifles
//! stands still; squad A of ours stands still 12-13 m from it, squad C walks to and fro in the open 13-15 m from it,
//! on the other side; the band has seen both (its counters held at 100) and is engaged. At its thought the band picks
//! C, the one moving in the open, though A is nearer, and every man of it who sees C fires on C. From that pick the run
//! watches three seconds of fire: the band keeps C, C's men are suppressed and A's never; then `p9.png` (the tracers
//! on C) and the verdict in the log. Nobody dies (their health is put back each frame) and our squads hold their fire.
//! With `RUSTLINE_FOG=0` the band shows in the photo. While this runs `drive_ai_run` does nothing.

use std::collections::VecDeque;

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    config::GameConfig,
    core::RunMode,
    presentation::{ai_view::AiDebug, camera::RtsCamera},
    systems::{
        ai::{BandState, Contact, Why},
        combat::{Battle, Notice, TargetId},
        infantry::{Infantry, Posture, Side, ground_y},
        tank::Tank,
    },
    world::VoxelMap,
};

/// Whether P9's proof runs (`RUSTLINE_AI_P9` set, with `--ai`).
pub fn on() -> bool {
    std::env::var_os("RUSTLINE_AI_P9").is_some()
}

/// Where P9's proof is.
#[derive(Default)]
pub struct FocusRun {
    step: u8,
    /// Real seconds when the step began.
    t: f32,
    /// The band, squads A and C of ours.
    band: usize,
    a: usize,
    c: usize,
    /// Where each raider stands, and the two ends of C's walk.
    home: Vec<Vec2>,
    walk: (Vec2, Vec2),
    /// The most suppression A and C showed under the band's fire, whether the band kept C all along, and the verdict.
    most: (f32, f32),
    kept: bool,
    fail: bool,
}

/// P9's proof, in Last (see the module).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_focus_run(
    (mode, cfg, real): (Res<RunMode>, Res<GameConfig>, Res<Time<Real>>),
    (map, inf, battle): (
        Option<Res<VoxelMap>>,
        Option<ResMut<Infantry>>,
        Option<ResMut<Battle>>,
    ),
    mut debug: ResMut<AiDebug>,
    tanks: Query<&Tank>,
    mut rigs: Query<&mut RtsCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<FocusRun>,
) {
    if !on() || st.step == 9 {
        return;
    }
    let RunMode::Ai { dir, .. } = &*mode else {
        return;
    };
    let (Some(map), Some(mut inf), Some(mut b)) = (map, inf, battle) else {
        return;
    };
    let Ok(tank) = tanks.single() else { return };
    let now = real.elapsed_secs();
    debug.0 = false;
    let gy = |p: Vec2| ground_y(&map, p);
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(dir.join(name)));
        println!("rustline ia: bersaglio, {}", dir.join(name).display());
    };
    if st.step == 0 {
        if now < cfg.ai_run.start_s {
            return;
        }
        let Some((at, fwd)) = super::vetrina::open_spot(&map, &inf, &cfg.pathing) else {
            eprintln!("rustline ia: bersaglio, nessun posto piano e libero");
            exit.write(AppExit::from_code(1));
            st.step = 9;
            return;
        };
        let side = Vec2::new(-fwd.y, fwd.x);
        let face = fwd.x.atan2(fwd.y);
        // the other raiders out of it
        for q in inf.squads.iter_mut().filter(|q| q.side == Side::Raider) {
            q.soldiers.iter_mut().for_each(|m| m.hp = 0.0);
        }
        // the band: four rifles 12 m on, facing us
        let centre = at + fwd * 12.0;
        let Ok(s) = inf.spawn_band(
            &map,
            &cfg.infantry,
            &cfg.role,
            &cfg.pathing,
            centre,
            &cfg.enemy.role,
            4,
            cfg.enemy.hp,
            Side::Raider,
        ) else {
            eprintln!("rustline ia: bersaglio, la banda non si posa");
            exit.write(AppExit::from_code(1));
            st.step = 9;
            return;
        };
        b.add_band(&cfg.ai, s, 4, 3, vec![centre]);
        st.band = b.bands.len() - 1;
        st.home = (0..4)
            .map(|i| centre + side * (i as f32 * 1.6 - 2.4))
            .collect();
        for (m, &p) in inf.squads[s].soldiers.iter_mut().zip(&st.home) {
            (m.pos, m.prev, m.y, m.heading) = (p, p, gy(p), face + std::f32::consts::PI);
            m.path.clear();
        }
        // A, our first squad, still on the right; C, a second one like it, walking on the left
        let Some(a) = inf
            .squads
            .iter()
            .position(|q| q.side == Side::Player && !q.ward)
        else {
            return;
        };
        let role = inf.squads[a]
            .soldiers
            .first()
            .and_then(|m| cfg.role.get(m.role))
            .map_or("rifle".to_string(), |r| r.id.clone());
        let n = inf.squads[a].soldiers.len().max(3);
        let Ok(c) = inf.spawn_band(
            &map,
            &cfg.infantry,
            &cfg.role,
            &cfg.pathing,
            at - side * 6.0,
            &role,
            n,
            100.0,
            Side::Player,
        ) else {
            eprintln!("rustline ia: bersaglio, la seconda squadra non si posa");
            exit.write(AppExit::from_code(1));
            st.step = 9;
            return;
        };
        (st.a, st.c) = (a, c);
        st.walk = (at - side * 4.0 - fwd * 0.5, at - side * 8.0 - fwd * 0.5);
        for (s, centre) in [(a, at + side * 4.0), (c, st.walk.0)] {
            let q = &mut inf.squads[s];
            q.posture = Posture::Hold;
            let k = q.soldiers.len();
            for (i, m) in q.soldiers.iter_mut().enumerate() {
                let p = centre + side * (i as f32 * 1.4 - k as f32 * 0.7) - fwd * (i % 2) as f32;
                (m.pos, m.prev, m.y, m.dest, m.heading) = (p, p, gy(p), None, face);
                m.path.clear();
            }
        }
        for mut rig in &mut rigs {
            let look = fwd;
            let f = at + fwd * 2.0;
            (rig.focus, rig.dist) = (f, 40.0);
            rig.focus_y = gy(f);
            rig.yaw = (-look).x.atan2((-look).y);
            rig.yaw_target = rig.yaw;
        }
        println!(
            "rustline ia: bersaglio, la banda a 12 m da A e a 13-15 m da C, il carro a {:.0} m",
            at.distance(tank.pos)
        );
        (st.t, st.step, st.kept) = (now, 1, true);
        return;
    }
    // every frame: the band engaged, both squads seen, nobody hurt, the raiders where they stand, A still, C walking
    let t = b.t;
    let (a, c) = (st.a, st.c);
    {
        let band = &mut b.bands[st.band];
        if band.state != BandState::Engaged {
            (band.state, band.since) = (BandState::Engaged, t);
        }
        let watch = inf.squads[c].soldiers.first().map_or(Vec2::ZERO, |m| m.pos);
        band.contact = Some(Contact {
            at: watch,
            err_m: 0.0,
            t,
            seen: true,
            why: Why::Seen,
        });
        band.seen_t = t;
        band.notice
            .retain(|n| matches!(n.target, TargetId::Squad(s) if s == a || s == c));
        for s in [a, c] {
            let at = inf.squads[s].soldiers.first().map_or(Vec2::ZERO, |m| m.pos);
            match band
                .notice
                .iter_mut()
                .find(|n| n.target == TargetId::Squad(s))
            {
                Some(n) => (n.m, n.at, n.rate_t) = (100.0, at, t),
                None => band.notice.push(Notice {
                    target: TargetId::Squad(s),
                    m: 100.0,
                    rate: 0.0,
                    rate_t: t,
                    from: Some(0),
                    at,
                }),
            }
        }
    }
    let squad = b.bands[st.band].squad;
    for (m, &p) in inf.squads[squad].soldiers.iter_mut().zip(&st.home) {
        (m.pos, m.dest, m.hp) = (p, None, m.max_hp);
        m.path.clear();
    }
    for m in inf.squads[a].soldiers.iter_mut() {
        (m.dest, m.hp) = (None, m.max_hp);
        m.path.clear();
    }
    let (w0, w1) = st.walk;
    for m in inf.squads[c].soldiers.iter_mut() {
        m.hp = m.max_hp;
        // turned back a metre before each end, so he never stands still between two thoughts of the band
        if m.path.len() <= 1 && m.path.back().is_none_or(|e| e.distance(m.pos) < 1.0) {
            let to = if m.pos.distance(w0) < m.pos.distance(w1) {
                w1
            } else {
                w0
            };
            m.dest = Some(to);
            m.path = VecDeque::from(vec![to]);
        }
    }
    let sup = |inf: &Infantry, s: usize| inf.squads[s].soldiers.iter().map(|m| m.sup).sum::<f32>();
    let since = now - st.t;
    let focus = b.bands[st.band].focus;
    match st.step {
        // the band's first thought: C picked, the suppression from before it (the first rounds at whoever was nearest) wiped
        1 if focus == Some(TargetId::Squad(c)) => {
            println!("rustline ia: bersaglio, la banda sceglie C dopo {since:.1} s");
            for s in [a, c] {
                inf.squads[s].soldiers.iter_mut().for_each(|m| m.sup = 0.0);
            }
            (st.t, st.step) = (now, 2);
        }
        1 if since > 10.0 => {
            println!("rustline ia: bersaglio, la banda non sceglie C in 10 s: {focus:?} SBAGLIATO");
            exit.write(AppExit::from_code(1));
            st.step = 9;
        }
        // three seconds of fire: the most suppression each squad shows, and the photo with the tracers
        2 => {
            st.most = (st.most.0.max(sup(&inf, a)), st.most.1.max(sup(&inf, c)));
            st.kept &= focus == Some(TargetId::Squad(c));
            if since >= 3.0 {
                let men = |s: usize| {
                    inf.squads[s]
                        .soldiers
                        .iter()
                        .map(|m| {
                            (
                                m.cover,
                                m.moving(),
                                (m.pos.distance(st.home[0].lerp(st.home[3], 0.5)) * 10.0).round()
                                    / 10.0,
                            )
                        })
                        .collect::<Vec<_>>()
                };
                println!(
                    "rustline ia: bersaglio, A (copertura, in moto, distanza) {:?}, C {:?}",
                    men(a),
                    men(c)
                );
                shot(&mut commands, "p9.png");
                let ok = st.kept && st.most.1 > 0.0 && st.most.0 == 0.0;
                println!(
                    "rustline ia: bersaglio, 3 s di fuoco: bersaglio sempre C {}, soppressione massima A {:.0}, C {:.0}: {}",
                    st.kept,
                    st.most.0,
                    st.most.1,
                    if ok { "giusto" } else { "SBAGLIATO" }
                );
                st.fail = !ok;
                (st.t, st.step) = (now, 3);
            }
        }
        3 if since >= 1.0 => {
            exit.write(if st.fail {
                AppExit::from_code(1)
            } else {
                AppExit::Success
            });
            st.step = 9;
        }
        _ => {}
    }
}
