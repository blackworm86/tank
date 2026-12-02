//! The Horde's perception on screen (design/enemy-ai.md A1, §9): the symbol over each band's leader — a yellow `?`
//! suspicious, a red `!` engaged, a red `?` searching, a white arrow falling back — and, with F3 (a development
//! panel), each band's spheres: its sight and the cone of each man at ease, the quiet foe's notice ring, the reach of
//! the gun, the coax and the engine, its leash round its route, the contact it knows with its error, the Horde's
//! board. Then `--ai <folder>`: the run that walks a band through its states and keeps a screenshot of each.

use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    config::GameConfig,
    core::RunMode,
    presentation::camera::RtsCamera,
    systems::{
        ai::{BandState, NoiseKind},
        combat::Battle,
        infantry::{Infantry, OrderKind, OrderRequest, Side, SquadOrders},
        mission::Mission,
        tank::Tank,
    },
    world::VoxelMap,
};

/// How the symbols and spheres are drawn, `[ai_view]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AiViewCfg {
    /// The symbol's height over the leader's feet and its size, metres.
    pub symbol_y_m: f32,
    /// See `symbol_y_m`.
    pub symbol_m: f32,
    /// A man's suppression bar: its height over his feet and its length at 100, metres.
    pub bar_y_m: f32,
    /// See `bar_y_m`.
    pub bar_m: f32,
}

/// The automatic run of A1 (`--ai <folder>`), `[ai_run]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AiRunCfg {
    /// Real seconds before it starts (the map drawn, the camera settled).
    pub start_s: f32,
    /// The gun is fired this far from the band, metres (within `[ai] hear_gun_m`).
    pub noise_m: f32,
    /// The camera's distance and yaw, metres and degrees.
    pub cam_dist_m: f32,
    /// See `cam_dist_m`.
    pub cam_yaw_deg: f32,
    /// Game seconds after a state is reached that its screenshot is taken.
    pub shot_s: f32,
    /// Game seconds a state may take to come before the run fails.
    pub timeout_s: f32,
    /// A3: the camera's distance for the suppression, the retreat and the regroup, metres (close, to read the bars).
    pub a3_cam_dist_m: f32,
    /// A3: how many shells the tank fires at the band, `sup_shot_s` apart ...
    pub blasts: u32,
    /// ... each landing this far from the band's centre, toward the tank, metres ...
    pub blast_m: f32,
    /// ... with this radius, metres, and no damage.
    pub blast_r_m: f32,
    /// A3: game seconds between the shells, and from the last one to the screenshot (before the meters recover).
    pub sup_shot_s: f32,
}

/// The F3 panel is on.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiDebug(pub bool);

/// F3 turns the spheres on and off.
pub fn toggle_ai_debug(keys: Res<ButtonInput<KeyCode>>, mut debug: ResMut<AiDebug>) {
    if keys.just_pressed(KeyCode::F3) {
        debug.0 = !debug.0;
    }
}

/// The symbol of a band's state at `at`, in the plane facing the camera (`right`, `up`), `s` metres high.
fn symbol(gizmos: &mut Gizmos, state: BandState, at: Vec3, right: Vec3, up: Vec3, s: f32) {
    let red = Color::srgb(1.0, 0.25, 0.2);
    let p = |x: f32, y: f32| at + right * x * s + up * y * s;
    let question = |g: &mut Gizmos, col: Color| {
        let arc: Vec<Vec3> = (0..=8)
            .map(|k| {
                let a = std::f32::consts::PI * (1.0 - k as f32 / 8.0 * 1.3);
                p(a.cos() * 0.3, 0.75 + a.sin() * 0.25)
            })
            .collect();
        g.linestrip(arc, col);
        g.line(p(0.0, 0.5), p(0.0, 0.3), col);
        g.line(p(0.0, 0.12), p(0.0, 0.0), col);
    };
    match state {
        BandState::Calm => {}
        BandState::Suspicious => question(gizmos, Color::srgb(1.0, 0.85, 0.15)),
        BandState::Searching => question(gizmos, red),
        BandState::Engaged => {
            gizmos.line(p(0.0, 1.0), p(0.0, 0.3), red);
            gizmos.line(p(0.06, 1.0), p(0.06, 0.3), red);
            gizmos.line(p(0.0, 0.12), p(0.0, 0.0), red);
        }
        BandState::Retreating => {
            let w = Color::WHITE;
            gizmos.line(p(0.4, 0.5), p(-0.4, 0.5), w);
            gizmos.line(p(-0.4, 0.5), p(-0.15, 0.75), w);
            gizmos.line(p(-0.4, 0.5), p(-0.15, 0.25), w);
        }
    }
}

/// Each band's symbol over its leader (its first living man), always; with F3, its spheres.
#[allow(clippy::too_many_arguments)]
pub fn draw_ai(
    cfg: Res<GameConfig>,
    debug: Res<AiDebug>,
    battle: Option<Res<Battle>>,
    inf: Option<Res<Infantry>>,
    map: Res<VoxelMap>,
    tanks: Query<&Tank>,
    cams: Query<&GlobalTransform, With<Camera3d>>,
    mut gizmos: Gizmos,
) {
    let (Some(b), Some(inf)) = (battle, inf) else { return };
    let Ok(cam) = cams.single() else { return };
    let (right, up) = (cam.right().as_vec3(), cam.up().as_vec3());
    // Over every man under fire, ours and theirs (§9): his meter, yellow suppressed, red pinned.
    let sc = &cfg.ai.sup;
    for m in inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.alive() && m.sup > 1.0) {
        let a = Vec3::new(m.pos.x, m.y + cfg.ai_view.bar_y_m, m.pos.y) - right * cfg.ai_view.bar_m * 0.5;
        let col = match sc.level(m.sup) {
            crate::systems::ai::SupLevel::Pinned => Color::srgb(1.0, 0.2, 0.15),
            crate::systems::ai::SupLevel::Suppressed => Color::srgb(1.0, 0.8, 0.1),
            crate::systems::ai::SupLevel::Normal => Color::srgba(0.9, 0.9, 0.9, 0.6),
        };
        gizmos.line(a, a + right * cfg.ai_view.bar_m * (m.sup / 100.0), col);
        gizmos.line(a + up * 0.03, a + up * 0.03 + right * cfg.ai_view.bar_m * (m.sup / 100.0), col);
    }
    let (v, ai) = (&cfg.ai_view, &cfg.ai);
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let ground = |p: Vec2| crate::systems::infantry::ground_y(&map, p) + 0.12;
    let ring = |g: &mut Gizmos, c: Vec2, y: f32, r: f32, col: Color| {
        g.circle(Isometry3d::new(Vec3::new(c.x, y, c.y), flat), r, col);
    };
    for band in &b.bands {
        let Some(squad) = inf.squads.get(band.squad) else { continue };
        let Some(lead) = squad.soldiers.get(band.leader).filter(|m| m.alive()).or_else(|| squad.soldiers.iter().find(|m| m.alive())) else { continue };
        let top = Vec3::new(lead.pos.x, lead.y + v.symbol_y_m, lead.pos.y);
        symbol(&mut gizmos, band.state, top, right, up, v.symbol_m);
        if !debug.0 {
            continue;
        }
        let y = lead.y + 0.12;
        ring(&mut gizmos, lead.pos, y, ai.sight_m, Color::srgba(1.0, 1.0, 1.0, 0.8));
        ring(&mut gizmos, lead.pos, y, ai.notice_k * ai.sight_m, Color::srgba(1.0, 0.85, 0.2, 0.8));
        for (kind, col) in [
            (NoiseKind::Gun, Color::srgba(1.0, 0.5, 0.1, 0.6)),
            (NoiseKind::Mg, Color::srgba(1.0, 0.7, 0.4, 0.6)),
            (NoiseKind::Engine, Color::srgba(0.7, 0.7, 0.7, 0.6)),
        ] {
            ring(&mut gizmos, lead.pos, y, ai.hearing(kind).0, col);
        }
        // Each man's cone at ease.
        if !band.state.all_round() {
            for m in squad.soldiers.iter().filter(|m| m.alive()) {
                let eye = Vec3::new(m.pos.x, m.y + 0.3, m.pos.y);
                for side in [-0.5f32, 0.5] {
                    let a = m.heading + ai.fov_deg.to_radians() * side;
                    gizmos.line(eye, eye + Vec3::new(a.sin(), 0.0, a.cos()) * ai.sight_m, Color::srgba(1.0, 1.0, 1.0, 0.35));
                }
            }
        }
        // The route and its leash.
        if let Some(l) = band.post.leash(ai) {
            let col = Color::srgba(0.4, 0.8, 1.0, 0.7);
            for (k, wp) in band.wps.iter().enumerate() {
                ring(&mut gizmos, *wp, ground(*wp), l, col);
                if let Some(next) = band.wps.get((k + 1) % band.wps.len()).filter(|_| band.wps.len() > 1) {
                    gizmos.line(Vec3::new(wp.x, ground(*wp), wp.y), Vec3::new(next.x, ground(*next), next.y), col);
                }
            }
        }
        // The contact, with its error.
        if let Some(c) = band.contact {
            let col = if c.seen { Color::srgb(1.0, 0.2, 0.2) } else { Color::srgb(1.0, 0.85, 0.15) };
            let at = Vec3::new(c.at.x, ground(c.at), c.at.y);
            gizmos.line(at - Vec3::X, at + Vec3::X, col);
            gizmos.line(at - Vec3::Z, at + Vec3::Z, col);
            ring(&mut gizmos, c.at, at.y, c.err_m.max(0.6), col);
            gizmos.line(Vec3::new(lead.pos.x, y, lead.pos.y), at, col.with_alpha(0.5));
        }
    }
    if debug.0 {
        for c in &b.board {
            let at = Vec3::new(c.at.x, ground(c.at) + 0.2, c.at.y);
            gizmos.circle(Isometry3d::new(at, flat), 1.2, Color::srgb(0.8, 0.4, 1.0));
        }
        // Where the tank really is, to compare with what the bands believe.
        if let Ok(t) = tanks.single() {
            gizmos.circle(Isometry3d::new(Vec3::new(t.pos.x, t.y + 0.15, t.pos.y), flat), 2.5, Color::srgb(0.3, 1.0, 0.4));
        }
    }
}

/// Where the A1 run is.
#[derive(Default)]
pub struct AiRun {
    phase: u8,
    t0: f32,
    shot: bool,
    exit_at: u32,
    pass: bool,
    times: Vec<f32>,
    wedge_done: bool,
    shells: u32,
}

/// `--ai <folder>`: the patrol band at ease (a screenshot with F3 on), then the gun fired `noise_m` from it (it is
/// suspicious), then the squad sent at it (engaged), then the squad taken away out of sight (it searches, then goes
/// back); a screenshot of each state. Then A3: a shell beside the band (its men suppressed, their bars up), the band's
/// morale set under `band_retreat` (it falls back to its rally point), and the regroup there (calm, holding it). It
/// exits with an error if a state does not come within `timeout_s`.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_ai_run(
    (mode, cfg, vt, frames, stats): (Res<RunMode>, Res<GameConfig>, Res<Time<Virtual>>, Res<bevy::diagnostic::FrameCount>, Res<crate::core::FrameStats>),
    real: Res<Time<Real>>,
    map: Option<Res<VoxelMap>>,
    (inf, battle, mission): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<Res<Mission>>),
    mut orders: ResMut<SquadOrders>,
    mut debug: ResMut<AiDebug>,
    tanks: Query<&Tank>,
    mut rigs: Query<&mut RtsCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<AiRun>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let RunMode::Ai { dir, exit_after } = &*mode else { return };
    let (Some(map), Some(mut inf), Some(mut battle), Some(mission)) = (map, inf, battle, mission) else { return };
    let Ok(tank) = tanks.single() else { return };
    let r = &cfg.ai_run;
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    let Some(band) = battle.bands.first().cloned() else { return };
    let lead = inf.squads.get(band.squad).and_then(|s| s.soldiers.iter().find(|m| m.alive())).map(|m| m.pos);
    let mut focus = lead.unwrap_or(mission.patrol);
    // A2 first: the second band on its round, its two cores in their wedges (when the mission has one).
    let wedge = battle.bands.get(1).filter(|_| !st.wedge_done).and_then(|b| inf.squads.get(b.squad)).map(|q| {
        let alive: Vec<_> = q.soldiers.iter().filter(|m| m.alive()).collect();
        let c = alive.iter().map(|m| m.pos).sum::<Vec2>() / alive.len().max(1) as f32;
        (c, alive.iter().all(|m| m.moving()))
    });
    if let Some((c, _)) = wedge {
        focus = c;
    }
    // A3: close on the band's centre for the shells and the retreat, so each man's bar reads (the regroup, wide).
    let a3 = (5..8).contains(&st.phase);
    let mut look = focus;
    if a3 && let Some(q) = inf.squads.get(band.squad) {
        let alive: Vec<Vec2> = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
        if !alive.is_empty() {
            look = alive.iter().sum::<Vec2>() / alive.len() as f32;
        }
    }
    for mut rig in &mut rigs {
        rig.focus = look;
        rig.focus_y = crate::systems::infantry::ground_y(&map, look);
        rig.dist = if a3 { r.a3_cam_dist_m } else { r.cam_dist_m };
        rig.yaw = r.cam_yaw_deg.to_radians();
        rig.yaw_target = rig.yaw;
    }
    let g = vt.elapsed_secs();
    let (shot_s, timeout_s) = (r.shot_s, r.timeout_s);
    let state = band.state;
    let exit_after = *exit_after;
    let now_frame = frames.0;
    // Waits for `want`, then a screenshot `shot_s` later; true once taken.
    let reach = |st: &mut AiRun, commands: &mut Commands, want: BandState, name: &str| -> bool {
        if state == want && !st.shot {
            st.shot = true;
            st.times.push(g - st.t0);
            st.t0 = g;
        }
        if st.shot && g - st.t0 >= shot_s {
            shot(commands, name);
            st.shot = false;
            st.t0 = g;
            return true;
        }
        if !st.shot && g - st.t0 > timeout_s {
            eprintln!("rustline ia: lo stato {want:?} non è arrivato in {timeout_s:.0} s (la banda è {state:?})");
            st.phase = 9;
            st.exit_at = now_frame + exit_after;
        }
        false
    };
    if let Some((_, all_moving)) = wedge {
        debug.0 = true;
        if real.elapsed_secs() >= r.start_s && all_moving {
            shot(&mut commands, "porting-a2-wedge.png");
            st.wedge_done = true;
        } else if real.elapsed_secs() >= r.start_s + r.timeout_s {
            st.wedge_done = true;
        }
        return;
    }
    match st.phase {
        0 if real.elapsed_secs() >= r.start_s => {
            debug.0 = true;
            shot(&mut commands, "porting-a1-calm.png");
            // The gun, fired from the side away from the tank, inside earshot.
            let away = (focus - tank.pos).normalize_or(Vec2::X);
            battle.hear(NoiseKind::Gun, focus + away * r.noise_m);
            st.t0 = g;
            st.phase = 1;
        }
        1 => {
            if reach(&mut st, &mut commands, BandState::Suspicious, "porting-a1-suspicious.png") {
                let toward = (tank.pos - focus).normalize_or(Vec2::Y);
                orders.0.push(OrderRequest { squad: 0, kind: OrderKind::Cover, at: focus + toward * cfg.mission_run.order_short_m });
                st.phase = 2;
            }
        }
        2 => {
            if reach(&mut st, &mut commands, BandState::Engaged, "porting-a1-engaged.png") {
                // The squad taken away, behind the tank and out of every raider's sight.
                let back = tank.pos + (tank.pos - focus).normalize_or(Vec2::Y) * 6.0;
                for m in inf.squads.iter_mut().filter(|s| s.side == Side::Player).flat_map(|s| s.soldiers.iter_mut()) {
                    m.pos = back;
                    m.prev = back;
                    m.y = crate::systems::infantry::ground_y(&map, back);
                    m.path.clear();
                    m.dest = None;
                }
                st.phase = 3;
            }
        }
        3 => {
            if reach(&mut st, &mut commands, BandState::Searching, "porting-a1-search.png") {
                st.phase = 4;
            }
        }
        4 if band.state == BandState::Calm || g - st.t0 > r.timeout_s => {
            let calm = band.state == BandState::Calm;
            let dt = g - st.t0;
            st.times.push(dt);
            println!(
                "rustline ia: sospetto dopo {:.1} s, ingaggio {:.1} s, ricerca {:.1} s, di nuovo tranquilla {:.1} s; lavagna {} contatti; {}",
                st.times.first().copied().unwrap_or(0.0),
                st.times.get(1).copied().unwrap_or(0.0),
                st.times.get(2).copied().unwrap_or(0.0),
                st.times.get(3).copied().unwrap_or(0.0) + r.shot_s,
                battle.board.len(),
                if calm { "tutti gli stati" } else { "non è tornata tranquilla" }
            );
            st.t0 = g;
            if calm {
                st.phase = 5;
            } else {
                st.exit_at = frames.0 + exit_after;
                st.phase = 9;
            }
        }
        5 if st.shells == 0 || g - st.t0 >= r.sup_shot_s => {
            // A3: shells beside the band, toward the tank, that hurt nobody: its men are suppressed.
            let alive: Vec<Vec2> = inf.squads[band.squad].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
            let c = alive.iter().sum::<Vec2>() / alive.len().max(1) as f32;
            let at = c + (tank.pos - c).normalize_or(Vec2::Y) * r.blast_m;
            let y = crate::systems::infantry::ground_y(&map, at);
            battle.blast(&cfg.ai, &mut inf, Vec3::new(at.x, y, at.y), r.blast_r_m, 0.0, tank.pos);
            st.shells += 1;
            st.t0 = g;
            if st.shells >= r.blasts {
                st.phase = 6;
            }
        }
        6 if g - st.t0 >= r.sup_shot_s => {
            shot(&mut commands, "porting-a3-suppressed.png");
            let sups: Vec<String> = inf.squads[band.squad].soldiers.iter().filter(|m| m.alive()).map(|m| format!("{:.0}", m.sup)).collect();
            println!("rustline ia: dopo {} colpi la soppressione nella banda è [{}]", st.shells, sups.join(", "));
            // The band's heart broken by hand, under `band_retreat` and over `band_rout`: it falls back.
            let low = (cfg.ai.morale.band_retreat + cfg.ai.morale.band_rout) * 0.5;
            for m in inf.squads[band.squad].soldiers.iter_mut().filter(|m| m.alive()) {
                m.morale = m.morale.min(low);
            }
            st.t0 = g;
            st.phase = 7;
        }
        7 => {
            if reach(&mut st, &mut commands, BandState::Retreating, "porting-a3-retreat.png") {
                st.phase = 8;
            }
        }
        8 if (band.state == BandState::Calm && band.post == crate::systems::ai::Post::Camp) || g - st.t0 > r.timeout_s => {
            st.pass = band.state == BandState::Calm;
            if st.pass {
                shot(&mut commands, "porting-a3-regroup.png");
            }
            println!(
                "rustline ia: ripiegata, {} dopo {:.1} s al punto di raccolta {:?}",
                if st.pass { "riorganizzata" } else { "NON riorganizzata" },
                g - st.t0,
                band.rally
            );
            println!("{}", crate::core::summary_line("ai", &stats.summary(), cfg.measure.budget_ms));
            st.exit_at = frames.0 + exit_after;
            st.phase = 9;
        }
        9 if frames.0 >= st.exit_at => {
            exit.write(if st.pass { AppExit::Success } else { AppExit::error() });
        }
        _ => {}
    }
}
