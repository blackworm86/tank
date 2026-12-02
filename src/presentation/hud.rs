//! The fight and the mission on screen (P5): the tank's integrity, the objective, the exit, the rounds, the men's
//! wounds, the end screen and its restart.
//!
//! The JS at commit 2d9cd4d (js/hud.js, js/campaign.js): the tank's bar turns red at 35 %, a unit shows its bar once
//! hurt, the exit site carries "USCITA" and the objective line its distance; the end screen shows the fight's numbers
//! and R or Enter starts again. The overlay's font has no accented letters: the words are plain.

use bevy::{math::Isometry3d, prelude::*, text::FontSize};
use serde::Deserialize;

use super::camera::RtsCamera;
use crate::{
    config::GameConfig,
    core::RunMode,
    systems::{
        PlayerControls, TankPrev,
        combat::Battle,
        infantry::{Infantry, OrderKind, OrderRequest, Side, SquadOrders},
        mission::{Mission, Outcome},
        tank::Tank,
    },
    world::VoxelMap,
};

/// The HUD's values, `[hud]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HudCfg {
    /// The tank's bar: width and height, pixels; at or under `low_k` of its integrity it turns red.
    pub bar_w_px: f32,
    /// See `bar_w_px`.
    pub bar_h_px: f32,
    /// See `bar_w_px`.
    pub low_k: f32,
    /// A hurt man's bar: its length and its height over his feet, metres.
    pub unit_bar_m: f32,
    /// See `unit_bar_m`.
    pub unit_bar_y_m: f32,
    /// The exit's pole, metres.
    pub exit_pole_m: f32,
}

/// The automatic mission run, `[mission_run]` in config/game.toml (`--mission <folder>`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MissionRunCfg {
    /// Real seconds after the start before the first screenshot and the order.
    pub start_after_s: f32,
    /// The squad is sent to cover this many metres short of the patrol, on the tank's side.
    pub order_short_m: f32,
    /// The fight's screenshot comes once this many rounds have hit.
    pub fight_shot_hits: u32,
    /// Game seconds the fight may last before the run moves on.
    pub fight_s: f32,
    /// Real seconds between an end screen showing and its screenshot.
    pub end_shot_s: f32,
    /// The camera: distance and yaw (degrees) while it follows the fight.
    pub cam_dist_m: f32,
    /// See `cam_dist_m`.
    pub cam_yaw_deg: f32,
}

/// Marks the tank's bar's fill.
#[derive(Component)]
pub struct TankBar;

/// Marks the HUD's lines.
#[derive(Component)]
pub struct HudLines;

/// Marks the end screen, its title and its numbers.
#[derive(Component)]
pub struct EndScreen;

/// See [`EndScreen`].
#[derive(Component)]
pub struct EndTitle;

/// See [`EndScreen`].
#[derive(Component)]
pub struct EndNumbers;

/// The HUD at the top right and the end screen, hidden until the mission ends.
pub fn spawn_hud(mut commands: Commands, cfg: Res<GameConfig>) {
    let h = &cfg.hud;
    let font = |k: f32| TextFont { font_size: FontSize::Px(cfg.overlay.font_size * k), ..default() };
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            right: Val::Px(14.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|p| {
            p.spawn((Text::new("CARRO COMANDO"), font(1.0), TextColor(Color::srgb(0.95, 0.95, 0.85))));
            p.spawn((
                Node { width: Val::Px(h.bar_w_px), height: Val::Px(h.bar_h_px), border: UiRect::all(Val::Px(1.0)), ..default() },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.5)),
            ))
            .with_children(|b| {
                b.spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(Color::srgb(0.45, 0.8, 0.35)), TankBar));
            });
            p.spawn((Text::new(""), font(1.0), TextColor(Color::srgb(0.95, 0.95, 0.85)), HudLines));
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(18.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
            Visibility::Hidden,
            GlobalZIndex(10),
            EndScreen,
        ))
        .with_children(|p| {
            p.spawn((Text::new(""), font(2.6), TextColor(Color::WHITE), EndTitle));
            p.spawn((Text::new(""), font(1.2), TextColor(Color::srgb(0.95, 0.95, 0.85)), EndNumbers));
            p.spawn((Text::new("R o Invio: ricomincia"), font(1.2), TextColor(Color::srgb(1.0, 0.85, 0.2))));
        });
}

/// The tank's bar and the lines: the objective, the raiders, the squad.
#[allow(clippy::type_complexity)]
pub fn update_hud(
    cfg: Res<GameConfig>,
    battle: Option<Res<Battle>>,
    mission: Option<Res<Mission>>,
    inf: Option<Res<Infantry>>,
    tanks: Query<&Tank>,
    mut bars: Query<(&mut Node, &mut BackgroundColor), With<TankBar>>,
    mut lines: Query<&mut Text, With<HudLines>>,
) {
    let (Some(b), Some(m)) = (battle, mission) else { return };
    let k = (b.tank_hp / b.tank_max).clamp(0.0, 1.0);
    for (mut n, mut c) in &mut bars {
        n.width = Val::Percent(k * 100.0);
        c.0 = if k <= cfg.hud.low_k { Color::srgb(0.9, 0.25, 0.2) } else { Color::srgb(0.45, 0.8, 0.35) };
    }
    let Ok(mut text) = lines.single_mut() else { return };
    let t = &mut text.0;
    t.clear();
    t.push_str(&format!("{:.0} / {:.0}\n", b.tank_hp, b.tank_max));
    if let Ok(tank) = tanks.single() {
        if m.at_exit(tank.pos) {
            t.push_str("USCITA - Invio: lascia il settore\n");
        } else {
            t.push_str(&format!("Uscita: {:.0} m\n", tank.pos.distance(m.exit)));
        }
    }
    if let Some(inf) = inf {
        let count = |side: Side| -> (usize, usize) {
            inf.squads.iter().filter(|s| s.side == side).fold((0, 0), |(a, n), s| (a + s.soldiers.iter().filter(|x| x.alive()).count(), n + s.soldiers.len()))
        };
        let (ra, _) = count(Side::Raider);
        let (pa, pn) = count(Side::Player);
        t.push_str(&format!("Predoni: {ra}\nSquadra: {pa}/{pn}"));
    }
}

/// The rounds, the exit and the hurt men's bars.
pub fn draw_battle(
    cfg: Res<GameConfig>,
    battle: Option<Res<Battle>>,
    mission: Option<Res<Mission>>,
    inf: Option<Res<Infantry>>,
    map: Res<VoxelMap>,
    tanks: Query<&Tank>,
    mut gizmos: Gizmos,
) {
    if let Some(b) = &battle {
        for tr in &b.tracers {
            let col = match tr.side {
                Side::Player => Color::srgb(1.0, 0.88, 0.45),
                Side::Raider => Color::srgb(1.0, 0.45, 0.25),
            };
            gizmos.line(tr.from, tr.to, col);
        }
    }
    if let Some(m) = &mission {
        let y = crate::systems::infantry::ground_y(&map, m.exit) + 0.15;
        let at = tanks.single().is_ok_and(|t| m.at_exit(t.pos));
        let col = if at { Color::srgb(0.5, 1.0, 0.5) } else { Color::srgb(0.3, 0.85, 0.4) };
        let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let c = Vec3::new(m.exit.x, y, m.exit.y);
        gizmos.circle(Isometry3d::new(c, flat), m.exit_r, col);
        gizmos.line(c, c + Vec3::Y * cfg.hud.exit_pole_m, col);
        gizmos.line(c + Vec3::Y * cfg.hud.exit_pole_m, c + Vec3::new(1.6, cfg.hud.exit_pole_m - 0.5, 0.0), col);
    }
    if let Some(inf) = &inf {
        let h = &cfg.hud;
        for m in inf.squads.iter().flat_map(|s| s.soldiers.iter()).filter(|m| m.alive() && m.hp < m.max_hp) {
            let k = (m.hp / m.max_hp).clamp(0.0, 1.0);
            let a = Vec3::new(m.pos.x, m.y + h.unit_bar_y_m, m.pos.y) - Vec3::X * h.unit_bar_m * 0.5;
            gizmos.line(a, a + Vec3::X * h.unit_bar_m, Color::srgba(0.0, 0.0, 0.0, 0.7));
            let col = if k <= h.low_k { Color::srgb(0.95, 0.3, 0.2) } else { Color::srgb(0.45, 0.85, 0.35) };
            gizmos.line(a + Vec3::Y * 0.02, a + Vec3::new(h.unit_bar_m * k, 0.02, 0.0), col);
        }
    }
}

/// The end screen: shown, time stopped, the numbers; R or Enter starts the game again (a new process with the same
/// arguments, in play only).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn end_of_mission(
    mode: Res<RunMode>,
    keys: Res<ButtonInput<KeyCode>>,
    battle: Option<Res<Battle>>,
    mission: Option<Res<Mission>>,
    mut vt: ResMut<Time<Virtual>>,
    mut screens: Query<&mut Visibility, With<EndScreen>>,
    mut titles: Query<(&mut Text, &mut TextColor), (With<EndTitle>, Without<EndNumbers>)>,
    mut numbers: Query<&mut Text, (With<EndNumbers>, Without<EndTitle>)>,
    mut exit: MessageWriter<AppExit>,
) {
    let (Some(b), Some(m)) = (battle, mission) else { return };
    let ended = m.outcome != Outcome::Playing;
    for mut v in &mut screens {
        *v = if ended { Visibility::Inherited } else { Visibility::Hidden };
    }
    if !ended {
        return;
    }
    if !vt.is_paused() {
        vt.pause();
    }
    if let Ok((mut t, mut c)) = titles.single_mut() {
        let (s, col) = match m.outcome {
            Outcome::Won => ("MISSIONE COMPIUTA", Color::srgb(0.5, 1.0, 0.5)),
            _ => ("CARRO COMANDO PERDUTO", Color::srgb(1.0, 0.4, 0.3)),
        };
        t.0 = s.into();
        c.0 = col;
    }
    if let Ok(mut t) = numbers.single_mut() {
        let secs = m.t as u32;
        t.0 = format!(
            "Tempo {}:{:02}   Predoni uccisi {}   Perdite {}   Carro {:.0}/{:.0}   Colpi {} (a segno {})",
            secs / 60,
            secs % 60,
            b.kills,
            b.losses,
            b.tank_hp,
            b.tank_max,
            b.shots,
            b.hits
        );
    }
    if matches!(*mode, RunMode::Play) && keys.any_just_pressed([KeyCode::KeyR, KeyCode::Enter, KeyCode::NumpadEnter]) {
        match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(std::env::args_os().skip(1)).spawn()) {
            Ok(_) => {
                exit.write(AppExit::Success);
            }
            Err(e) => eprintln!("rustline: non riparte, {e}"),
        }
    }
}

/// Where the mission run is.
#[derive(Default)]
pub struct MissionRun {
    phase: u8,
    t0: f32,
    g0: f32,
    fight_shot: bool,
    exit_at: u32,
    won: bool,
}

/// `--mission`: the start on screen, the squad sent at the patrol with the coax firing at the nearest raider, the
/// fight on screen, then the tank set down at the exit and Enter (the victory screen), then the defeat screen; prints
/// the fight's numbers and exits (an error if no round hit or the victory did not come).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_mission_run(
    (mode, cfg, real, frames, stats): (Res<RunMode>, Res<GameConfig>, Res<Time<Real>>, Res<bevy::diagnostic::FrameCount>, Res<crate::core::FrameStats>),
    vt: Res<Time<Virtual>>,
    map: Option<Res<VoxelMap>>,
    (inf, battle, mission): (Option<Res<Infantry>>, Option<ResMut<Battle>>, Option<ResMut<Mission>>),
    (mut orders, mut controls): (ResMut<SquadOrders>, ResMut<PlayerControls>),
    mut tanks: Query<(&mut Tank, &mut TankPrev)>,
    mut rigs: Query<&mut RtsCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<MissionRun>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let RunMode::Mission { dir, exit_after } = &*mode else { return };
    let (Some(map), Some(inf), Some(mut battle), Some(mut mission)) = (map, inf, battle, mission) else { return };
    let Ok((mut tank, mut prev)) = tanks.single_mut() else { return };
    let r = &cfg.mission_run;
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    let centre = |side: Side| -> Option<Vec2> {
        let alive: Vec<Vec2> = inf.squads.iter().filter(|s| s.side == side).flat_map(|s| s.soldiers.iter()).filter(|m| m.alive()).map(|m| m.pos).collect();
        (!alive.is_empty()).then(|| alive.iter().copied().sum::<Vec2>() / alive.len() as f32)
    };
    let mut frame = |focus: Vec2, dist: f32| {
        for mut rig in &mut rigs {
            rig.focus = focus;
            rig.focus_y = crate::systems::infantry::ground_y(&map, focus);
            rig.dist = dist;
            rig.yaw = r.cam_yaw_deg.to_radians();
            rig.yaw_target = rig.yaw;
        }
    };
    let t = real.elapsed_secs();
    match st.phase {
        0 => {
            frame(mission.patrol, r.cam_dist_m);
            if t >= r.start_after_s {
                shot(&mut commands, "porting-p5-start.png");
                let toward = (tank.pos - mission.patrol).normalize_or(Vec2::Y);
                orders.0.push(OrderRequest { squad: 0, kind: OrderKind::Cover, at: mission.patrol + toward * r.order_short_m });
                st.g0 = vt.elapsed_secs();
                st.phase = 1;
            }
        }
        1 => {
            let ours = centre(Side::Player).unwrap_or(tank.pos);
            let theirs = centre(Side::Raider);
            frame(theirs.map_or(ours, |p| ours.lerp(p, 0.5)), r.cam_dist_m);
            // The coax at the nearest raider in its range.
            let near = inf
                .squads
                .iter()
                .filter(|s| s.side == Side::Raider)
                .flat_map(|s| s.soldiers.iter())
                .filter(|m| m.alive() && m.pos.distance(tank.pos) <= cfg.combat.coax_range_m)
                .min_by(|a, b| a.pos.distance(tank.pos).total_cmp(&b.pos.distance(tank.pos)));
            controls.coax = near.is_some();
            controls.mouse = near.map(|m| Vec3::new(m.pos.x, m.y + cfg.combat.eye_m, m.pos.y));
            if !st.fight_shot && battle.hits >= r.fight_shot_hits {
                shot(&mut commands, "porting-p5-fight.png");
                st.fight_shot = true;
            }
            let g = vt.elapsed_secs() - st.g0;
            if theirs.is_none() || g > r.fight_s {
                if !st.fight_shot {
                    shot(&mut commands, "porting-p5-fight.png");
                    st.fight_shot = true;
                }
                println!(
                    "rustline missione: scontro finito dopo {g:.1} s; {} predoni uccisi, {} perdite, colpi {} (a segno {}), carro {:.0}/{:.0}",
                    battle.kills, battle.losses, battle.shots, battle.hits, battle.tank_hp, battle.tank_max
                );
                controls.coax = false;
                // The tank set down at the exit, as if driven there.
                let mut tc = cfg.tank.clone();
                tc.spawn_at = (mission.exit / map.side_m()).into();
                if let Some(at) = Tank::spawn(&tc, &*map, map.side_m()) {
                    *tank = at;
                    prev.0.clone_from(&tank);
                }
                frame(mission.exit, r.cam_dist_m * 1.3);
                st.phase = 2;
                st.t0 = t;
            }
        }
        2 => {
            frame(mission.exit, r.cam_dist_m * 1.3);
            if mission.outcome == Outcome::Playing {
                controls.leaves += 1;
                if t - st.t0 > 5.0 {
                    eprintln!("rustline missione: Invio all'uscita non ha chiuso la missione");
                    st.phase = 4;
                    st.exit_at = frames.0 + exit_after;
                }
            } else if st.won || mission.outcome == Outcome::Won {
                if !st.won {
                    st.won = true;
                    st.t0 = t;
                }
                if t - st.t0 >= r.end_shot_s {
                    shot(&mut commands, "porting-p5-won.png");
                    println!("rustline missione: vittoria dopo {:.1} s di gioco", mission.t);
                    // The defeat screen, shown by hand: the tank destroyed.
                    battle.tank_hp = 0.0;
                    mission.outcome = Outcome::Lost;
                    st.t0 = t;
                    st.phase = 3;
                }
            }
        }
        3 if t - st.t0 >= r.end_shot_s => {
            shot(&mut commands, "porting-p5-lost.png");
            println!("{}", crate::core::summary_line("mission", &stats.summary(), cfg.measure.budget_ms));
            st.exit_at = frames.0 + exit_after;
            st.phase = 4;
        }
        4 if frames.0 >= st.exit_at => {
            let pass = st.won && battle.hits > 0;
            exit.write(if pass { AppExit::Success } else { AppExit::error() });
        }
        _ => {}
    }
}
