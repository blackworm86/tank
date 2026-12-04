//! The infantry on screen and under the player's hand (P4): the soldiers, the tactical pause, selection and orders.
//!
//! The JS at commit 2d9cd4d (js/systems/play.js, ordermenu.js, hud.js):
//!
//! - Space stops time and starts the command mode ("PAUSA TATTICA", a blue tint and a yellow frame); WASD pans the
//!   camera meanwhile; Space again lets time run and the men set off;
//! - a squad is picked only in the pause, with a left click on one of its men or the key 1, and only if it hears the
//!   radio (a man within `radio_range_m` of the tank);
//! - in the pause a right click sends the picked squad to cover there (the JS's quick right click, "Vai qui, al
//!   riparo"); with Shift it just goes there (the JS's path stop "vai"). Outside the pause the right button is the
//!   tank's coax (P5);
//! - the picked squad has yellow rings, its paths are drawn as lines with a diamond at each man's spot, an order
//!   leaves a marker that fades in 0.9 s.
//!
//! Holding the right button on the tank opens the order menu (ordermenu.rs, the minimal one: follow, recon, hold);
//! the full menu, the dragged facing and the queued stops are not ported yet.

use std::collections::HashMap;

use bevy::{
    input::mouse::MouseButton,
    math::Isometry3d,
    prelude::*,
    text::FontSize,
};
use serde::Deserialize;

use super::camera::RtsCamera;
use crate::{
    config::GameConfig,
    core::RunMode,
    systems::{
        PlayerControls,
        infantry::{Infantry, OrderKind, OrderRequest, SquadOrders},
        tank::Tank,
    },
    world::VoxelMap,
};

/// The command mode's values, `[command]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CommandCfg {
    /// Camera pan in the pause, metres a second (config.js `pause_pan`).
    pub pause_pan: f32,
    /// A left click picks a man within this many metres of the point under the mouse.
    pub select_m: f32,
    /// Seconds an order's marker lasts, and a status line.
    pub marker_s: f32,
    /// See `marker_s`.
    pub status_s: f32,
    /// The men's size on screen: body width, height, depth and the head's side (metres), and the height kept when they
    /// crouch.
    pub body_m: [f32; 3],
    /// See `body_m`.
    pub head_m: f32,
    /// See `body_m`.
    pub crouch_k: f32,
    /// The order menu: seconds the right button is held on the tank to open it, and how far off the hull (metres)
    /// the click still counts as on the tank (js `menu_hold`, `onTank`).
    pub menu_hold_s: f32,
    /// See `menu_hold_s`.
    pub menu_on_tank_m: f32,
    /// "Seguimi": the squad takes cover this many metres behind the tank's tail, sent again when the tank has gone
    /// `follow_repath_m` from that point.
    pub follow_behind_m: f32,
    /// See `follow_behind_m`.
    pub follow_repath_m: f32,
}

/// What the command mode shows: an order's marker, a status line.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct CommandView {
    /// Where the last order went (metres), its kind, and the real seconds since.
    pub marker: Option<(Vec3, OrderKind, f32)>,
    /// A line for the player and the real seconds it has been shown.
    pub status: Option<(String, f32)>,
}

/// Marks a soldier's model: squad, man.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SoldierModel(pub usize, pub usize);

/// Marks the pause's frame and its banner.
#[derive(Component)]
pub struct PauseFrame;

/// Space: the tactical pause on and off (in play only; the automatic runs drive it themselves).
pub fn toggle_pause(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<RunMode>,
    mut vt: ResMut<Time<Virtual>>,
    mut view: ResMut<CommandView>,
    inf: Option<Res<Infantry>>,
    mission: Option<Res<crate::systems::mission::Mission>>,
    menu: Res<super::ordermenu::OrderMenu>,
) {
    if !matches!(*mode, RunMode::Play) || !keys.just_pressed(KeyCode::Space) {
        return;
    }
    // An open order menu takes Space (it sends the highlighted row).
    if menu.open.is_some() {
        return;
    }
    // The end screen keeps time stopped.
    if mission.is_some_and(|m| m.outcome != crate::systems::mission::Outcome::Playing) {
        return;
    }
    if vt.is_paused() {
        vt.unpause();
        let moving = inf.is_some_and(|i| i.squads.iter().any(|s| s.soldiers.iter().any(|m| !m.path.is_empty())));
        if moving {
            view.status = Some(("Ordini ricevuti".into(), 0.0));
        }
    } else {
        vt.pause();
    }
}

/// In the pause, WASD pans the camera (the tank does not drive while time is still).
pub fn pause_pan(cfg: Res<GameConfig>, keys: Res<ButtonInput<KeyCode>>, vt: Res<Time<Virtual>>, real: Res<Time<Real>>, mut rigs: Query<&mut RtsCamera>) {
    if !vt.is_paused() {
        return;
    }
    let axis = |p: KeyCode, n: KeyCode| f32::from(u8::from(keys.pressed(p))) - f32::from(u8::from(keys.pressed(n)));
    let (fwd, right) = (axis(KeyCode::KeyW, KeyCode::KeyS), axis(KeyCode::KeyD, KeyCode::KeyA));
    if fwd == 0.0 && right == 0.0 {
        return;
    }
    for mut rig in &mut rigs {
        let f = Vec2::new(-rig.yaw.sin(), -rig.yaw.cos());
        let r = Vec2::new(rig.yaw.cos(), -rig.yaw.sin());
        rig.focus += (f * fwd + r * right).normalize_or_zero() * cfg.command.pause_pan * real.delta_secs();
    }
}

/// Selection and orders from the mouse and the keys, in play.
#[allow(clippy::too_many_arguments)]
pub fn squad_input(
    cfg: Res<GameConfig>,
    mode: Res<RunMode>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    vt: Res<Time<Virtual>>,
    controls: Res<PlayerControls>,
    tanks: Query<&Tank>,
    mut inf: ResMut<Infantry>,
    mut orders: ResMut<SquadOrders>,
    mut view: ResMut<CommandView>,
    (real, mut menu, mut follow): (Res<Time<Real>>, ResMut<super::ordermenu::OrderMenu>, ResMut<super::ordermenu::Following>),
) {
    if !matches!(*mode, RunMode::Play) {
        return;
    }
    // The order menu has the mouse and the keys while open, and until the buttons that worked it are up.
    if menu.busy() {
        if menu.swallow && !buttons.pressed(MouseButton::Left) && !buttons.pressed(MouseButton::Right) {
            menu.swallow = false;
        }
        return;
    }
    let tank_pos = tanks.single().map(|t| t.pos).ok();
    let paused = vt.is_paused();
    let pick = |inf: &mut Infantry, view: &mut CommandView, s: usize| {
        if tank_pos.is_some_and(|p| inf.in_radio(s, p, &cfg.infantry)) {
            inf.selected = Some(s);
            view.status = Some((format!("Squadra {} ai tuoi ordini", s + 1), 0.0));
        } else {
            view.status = Some((format!("Squadra {} fuori portata radio", s + 1), 0.0));
        }
    };
    if paused && keys.just_pressed(KeyCode::Digit1) && !inf.squads.is_empty() {
        pick(&mut inf, &mut view, 0);
    }
    let Some(mouse) = controls.mouse else { return };
    let at = mouse.xz();
    if paused && buttons.just_pressed(MouseButton::Left) {
        let hit = inf.squads.iter().enumerate().find_map(|(si, s)| {
            s.soldiers.iter().any(|m| m.alive() && m.pos.distance(at) <= cfg.command.select_m).then_some(si)
        });
        match hit {
            Some(s) => pick(&mut inf, &mut view, s),
            None => inf.selected = None,
        }
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let mut quick = |at: Vec2, ground: Vec3, s: usize, orders: &mut SquadOrders, view: &mut CommandView| {
        let kind = if shift { OrderKind::Move } else { OrderKind::Cover };
        orders.0.push(OrderRequest { squad: s, kind, at });
        view.marker = Some((ground, kind, 0.0));
        follow.set(s, false);
    };
    let Some(s) = inf.selected.filter(|_| paused) else {
        menu.hold = None;
        return;
    };
    // The right button: on the tank, held `menu_hold_s`, the order menu (ordermenu.rs); let go sooner, or anywhere
    // else, the quick order there (the JS's "Vai qui, al riparo"; with Shift, just there).
    if buttons.just_pressed(MouseButton::Right) {
        let on_tank = tanks.single().is_ok_and(|t| t.pos.distance(at) <= cfg.tank.half_length_m + cfg.command.menu_on_tank_m);
        if on_tank && !shift {
            menu.hold = Some((real.elapsed_secs(), at));
        } else {
            quick(at, mouse, s, &mut orders, &mut view);
        }
    }
    if let Some((t0, p)) = menu.hold {
        if !buttons.pressed(MouseButton::Right) {
            menu.hold = None;
            let ground = Vec3::new(p.x, mouse.y, p.y);
            quick(p, ground, s, &mut orders, &mut view);
        } else if real.elapsed_secs() - t0 >= cfg.command.menu_hold_s {
            menu.hold = None;
            menu.want = Some(s);
        }
    }
}

/// The men: a model each (body and head in the role's colour), posed between the fixed steps, lower when they crouch,
/// hidden when dead.
#[allow(clippy::too_many_arguments)]
pub fn draw_soldiers(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    inf: Res<Infantry>,
    fixed: Res<Time<Fixed>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut made: Local<HashMap<SoldierModel, Entity>>,
    mut q: Query<(&mut Transform, &mut Visibility, Option<&super::soldier_model::SoldierFitted>), With<SoldierModel>>,
) {
    let c = &cfg.command;
    let a = fixed.overstep_fraction();
    for (si, squad) in inf.squads.iter().enumerate() {
        for (mi, m) in squad.soldiers.iter().enumerate() {
            let key = SoldierModel(si, mi);
            let e = *made.entry(key).or_insert_with(|| {
                let col = cfg.role.get(m.role).map_or(0x5b6b3a, |r| r.color);
                let mat = materials.add(StandardMaterial { base_color: super::tank_view::rgb(col), perceptual_roughness: 0.9, ..default() });
                let skin = materials.add(StandardMaterial { base_color: Color::srgb(0.78, 0.62, 0.48), perceptual_roughness: 0.9, ..default() });
                let [w, h, d] = c.body_m;
                commands
                    .spawn((Transform::default(), Visibility::default(), key))
                    .with_children(|p| {
                        p.spawn((super::tank_view::StandIn, Mesh3d(meshes.add(Cuboid::new(w, h, d))), MeshMaterial3d(mat), Transform::from_xyz(0.0, h * 0.5, 0.0)));
                        p.spawn((
                            super::tank_view::StandIn,
                            Mesh3d(meshes.add(Cuboid::new(c.head_m, c.head_m, c.head_m))),
                            MeshMaterial3d(skin),
                            Transform::from_xyz(0.0, h + c.head_m * 0.5, 0.0),
                        ));
                    })
                    .id()
            });
            let Ok((mut t, mut vis, fitted)) = q.get_mut(e) else { continue };
            // A man drawn from his model lies where he fell, his death played (src/presentation/soldier_model.rs);
            // the boxes vanish.
            *vis = if m.alive() || fitted.is_some() { Visibility::Inherited } else { Visibility::Hidden };
            let p = m.prev.lerp(m.pos, a);
            t.translation = Vec3::new(p.x, m.y, p.y);
            t.rotation = Quat::from_rotation_y(m.heading);
            t.scale = Vec3::new(1.0, if m.crouch && fitted.is_none() { c.crouch_k } else { 1.0 }, 1.0);
        }
    }
}

/// The picked squad's rings, paths and spots; the last order's marker.
pub fn draw_squad_gizmos(
    cfg: Res<GameConfig>,
    inf: Res<Infantry>,
    map: Res<VoxelMap>,
    real: Res<Time<Real>>,
    mut view: ResMut<CommandView>,
    mut gizmos: Gizmos,
) {
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let lift = Vec3::Y * 0.08;
    let y_at = |p: Vec2| rustline_ground(&map, p) + 0.08;
    if let Some(s) = inf.selected.and_then(|s| inf.squads.get(s)) {
        let ring = Color::srgb(1.0, 0.85, 0.2);
        for m in s.soldiers.iter().filter(|m| m.alive()) {
            let at = Vec3::new(m.pos.x, m.y, m.pos.y) + lift;
            gizmos.circle(Isometry3d::new(at, flat), 0.55, ring);
            let mut from = at;
            for p in &m.path {
                let to = Vec3::new(p.x, y_at(*p), p.y);
                gizmos.line(from, to, Color::srgba(1.0, 1.0, 1.0, 0.7));
                from = to;
            }
            if let Some(d) = m.dest {
                // Under an eave the column's top is the roof: keep the diamond near the man's own height.
                let y = y_at(d);
                let c = Vec3::new(d.x, if (y - m.y).abs() > 1.5 { m.y + 0.08 } else { y }, d.y);
                let r = 0.35;
                gizmos.linestrip([c + Vec3::X * r, c + Vec3::Z * r, c - Vec3::X * r, c - Vec3::Z * r, c + Vec3::X * r], ring);
            }
        }
    }
    let dt = real.delta_secs();
    if let Some((at, kind, t)) = view.marker.as_mut() {
        *t += dt;
        let k = 1.0 - *t / cfg.command.marker_s;
        if k <= 0.0 {
            view.marker = None;
        } else {
            let col = if *kind == OrderKind::Cover { Color::srgba(0.4, 0.9, 1.0, k) } else { Color::srgba(1.0, 1.0, 1.0, k) };
            gizmos.circle(Isometry3d::new(*at + lift, flat), 0.6 + (1.0 - k) * 1.6, col);
        }
    }
    if let Some((_, t)) = view.status.as_mut() {
        *t += dt;
        if *t > cfg.command.status_s {
            view.status = None;
        }
    }
}

fn rustline_ground(map: &VoxelMap, p: Vec2) -> f32 {
    crate::systems::infantry::ground_y(map, p)
}

/// The pause's frame: a blue tint, a yellow border, the banner; and the squad's line at the bottom.
pub fn spawn_pause_frame(mut commands: Commands, cfg: Res<GameConfig>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                border: UiRect::all(Val::Px(4.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BorderColor::all(Color::srgb(1.0, 0.85, 0.2)),
            BackgroundColor(Color::srgba(0.2, 0.35, 0.9, 0.08)),
            Visibility::Hidden,
            PauseFrame,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("PAUSA TATTICA"),
                TextFont { font_size: FontSize::Px(cfg.overlay.font_size * 1.6), ..default() },
                TextColor(Color::srgb(1.0, 0.85, 0.2)),
                Node { margin: UiRect::top(Val::Px(14.0)), ..default() },
            ));
        });
    commands.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(cfg.overlay.font_size), ..default() },
        TextColor(Color::srgb(0.95, 0.95, 0.85)),
        Node { position_type: PositionType::Absolute, bottom: Val::Px(10.0), left: Val::Px(12.0), ..default() },
        SquadLine,
    ));
}

/// Marks the squad's line.
#[derive(Component)]
pub struct SquadLine;

/// Shows the frame while paused; writes the squad's line.
pub fn show_pause_frame(
    cfg: Res<crate::config::GameConfig>,
    vt: Res<Time<Virtual>>,
    view: Res<CommandView>,
    inf: Option<Res<Infantry>>,
    mission: Option<Res<crate::systems::mission::Mission>>,
    mut frames: Query<&mut Visibility, With<PauseFrame>>,
    mut lines: Query<&mut Text, With<SquadLine>>,
) {
    let ended = mission.is_some_and(|m| m.outcome != crate::systems::mission::Outcome::Playing);
    for mut v in &mut frames {
        *v = if vt.is_paused() && !ended { Visibility::Inherited } else { Visibility::Hidden };
    }
    let Ok(mut text) = lines.single_mut() else { return };
    let t = &mut text.0;
    t.clear();
    if let Some(inf) = inf.as_deref() {
        for (i, s) in inf.squads.iter().enumerate() {
            let alive = s.soldiers.iter().filter(|m| m.alive()).count();
            let covered = s.soldiers.iter().filter(|m| m.alive() && m.crouch).count();
            if s.side != crate::systems::infantry::Side::Player {
                continue;
            }
            let order = match s.order {
                None => "in attesa",
                Some((OrderKind::Cover, _)) => "al riparo",
                Some((OrderKind::Move, _)) => "in marcia",
            };
            let pick = if inf.selected == Some(i) { " (selezionata)" } else { "" };
            // Its suppression (design/enemy-ai.md §7.4): the mean of the living, and the word when it counts.
            let sup = s.soldiers.iter().filter(|m| m.alive()).map(|m| m.sup).sum::<f32>() / alive.max(1) as f32;
            let word = match cfg.ai.sup.level(sup) {
                crate::systems::ai::SupLevel::Pinned => ", INCHIODATA",
                crate::systems::ai::SupLevel::Suppressed => ", soppressa",
                crate::systems::ai::SupLevel::Normal => "",
            };
            t.push_str(&format!("Squadra {}{pick}: {alive}/{} vivi, {order}, {covered} al coperto, soppressione {sup:.0}{word}\n", i + 1, s.soldiers.len()));
        }
    }
    if let Some((s, _)) = &view.status {
        t.push_str(s);
        t.push('\n');
    }
    t.push_str("Spazio pausa tattica; in pausa 1 o clic sinistro sceglie la squadra, clic destro al riparo, Maiusc+clic destro vai; fuori pausa clic destro coassiale, Invio all'uscita");
}

/// The automatic squad run, `[squad_run]` in config/game.toml (`--squad <folder>`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SquadRunCfg {
    /// Real seconds after the start before the pause and the order (the map drawn, the camera settled).
    pub order_after_s: f32,
    /// Real seconds the pause lasts with the order on screen.
    pub resume_after_s: f32,
    /// Game seconds the men have to reach their spots.
    pub timeout_s: f32,
    /// The building the order goes to (a zone of the map's test row).
    pub focus_zone: String,
    /// The order's point: this many metres off the middle of the building's north wall.
    pub off_wall_m: f32,
    /// The camera's distance to the building and its yaw.
    pub cam_dist_m: f32,
    /// See `cam_dist_m`.
    pub cam_yaw_deg: f32,
}

/// Where the squad run is.
#[derive(Default)]
pub struct SquadRun {
    phase: u8,
    t0: f32,
    g0: f32,
    at: Vec2,
    exit_at: u32,
    pass: bool,
}

/// `--squad`: pause, pick the squad, order it to cover by the house, screenshot the orders, let time run, screenshot
/// the men at rest, print where they ended, exit (an error if fewer than two crouch in cover).
#[allow(clippy::too_many_arguments)]
pub fn drive_squad_run(
    mode: Res<RunMode>,
    cfg: Res<GameConfig>,
    real: Res<Time<Real>>,
    mut vt: ResMut<Time<Virtual>>,
    frames: Res<bevy::diagnostic::FrameCount>,
    stats: Res<crate::core::FrameStats>,
    map: Option<Res<VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    mut orders: ResMut<SquadOrders>,
    mut view: ResMut<CommandView>,
    mut rigs: Query<&mut RtsCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<SquadRun>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let RunMode::Squad { dir, exit_after } = &*mode else { return };
    let (Some(map), Some(mut inf)) = (map, inf) else { return };
    let r = &cfg.squad_run;
    let Some(z) = map.zones.iter().find(|z| z.name == r.focus_zone) else {
        eprintln!("rustline squadra: manca la zona {:?}", r.focus_zone);
        exit.write(AppExit::error());
        return;
    };
    let vm = map.voxel_m;
    let mid = Vec2::new((z.lo[0] + z.hi[0]) as f32, (z.lo[2] + z.hi[2]) as f32) * 0.5 * vm;
    for mut rig in &mut rigs {
        rig.focus = mid;
        rig.focus_y = z.base as f32 * vm;
        rig.dist = r.cam_dist_m;
        rig.yaw = r.cam_yaw_deg.to_radians();
        rig.yaw_target = rig.yaw;
    }
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    let t = real.elapsed_secs();
    match st.phase {
        0 if t >= r.order_after_s => {
            vt.pause();
            st.at = Vec2::new(mid.x, z.lo[2] as f32 * vm - r.off_wall_m);
            inf.selected = Some(0);
            orders.0.push(OrderRequest { squad: 0, kind: OrderKind::Cover, at: st.at });
            let y = crate::systems::infantry::ground_y(&map, st.at);
            view.marker = Some((Vec3::new(st.at.x, y, st.at.y), OrderKind::Cover, 0.0));
            st.t0 = t;
            st.phase = 1;
        }
        1 if t >= st.t0 + r.resume_after_s * 0.5 => {
            shot(&mut commands, "porting-p4-orders.png");
            st.phase = 2;
        }
        2 if t >= st.t0 + r.resume_after_s => {
            vt.unpause();
            st.g0 = vt.elapsed_secs();
            st.phase = 3;
        }
        3 => {
            let men = &inf.squads[0].soldiers;
            let g = vt.elapsed_secs() - st.g0;
            if men.iter().all(|m| m.path.is_empty()) || g > r.timeout_s {
                shot(&mut commands, "porting-p4-cover.png");
                let crouched = men.iter().filter(|m| m.alive() && m.crouch && m.cover > 0).count();
                for (i, m) in men.iter().enumerate() {
                    println!(
                        "rustline squadra: uomo {} ({}) a ({:.1}, {:.1}), {:.1} m dall'ordine, riparo {}, {}",
                        i + 1,
                        cfg.role.get(m.role).map_or("?", |r| r.id.as_str()),
                        m.pos.x,
                        m.pos.y,
                        m.pos.distance(st.at),
                        m.cover,
                        if m.crouch { "accovacciato" } else { "in piedi" }
                    );
                }
                println!("rustline squadra: arrivati in {g:.1} s, {crouched} al coperto");
                println!("{}", crate::core::summary_line("squad", &stats.summary(), cfg.measure.budget_ms));
                st.pass = crouched >= 2;
                st.exit_at = frames.0 + exit_after;
                st.phase = 4;
            }
        }
        4 if frames.0 >= st.exit_at => {
            exit.write(if st.pass { AppExit::Success } else { AppExit::error() });
        }
        _ => {}
    }
}
