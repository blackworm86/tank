//! The Rats' scout drone on screen and under the player's hand ([`crate::systems::drone`]).
//!
//! Drawn: `assets/models/ratti_drone.glb`, in the player's colours (`VehicleModels::for_player`), where it flies,
//! turned where it goes, its four rotors spinning round their own upright axes (the model's moving parts,
//! `vehicle_model::MovingPart`); a ring on the ground under it, so its place over the map reads from above; picked, the ring bright and a line along its path. Its wreck, `ratti_drone_distrutto.glb`,
//! lies on the ground while it lasts.
//!
//! The hand (orders are given as the squads' are, in the tactical pause or with the radio held): a left click on it or
//! on its ring picks it, alone, never with the squads or our vehicles (their pick drops it, its pick drops theirs); its
//! key while it flies picks it too. Picked, the right click sends it there, with Shift one more stop on its path. It
//! takes nothing else: no order to fire, no posture, no key of the squads'.

use bevy::prelude::*;

use super::{
    aids,
    paint::Paint,
    squad_view::CommandView,
    vehicle_model::{MovingPart, VehicleModels, build_vehicle_models, spawn_unit},
};
use crate::systems::{
    PlayerControls,
    drone::{Drones, picks},
    infantry::{Infantry, OrderKind},
};

/// The drone's model, and its wreck's.
const MODEL: &str = "models/ratti_drone.glb";
/// See [`MODEL`].
const WRECK: &str = "models/ratti_drone_distrutto.glb";
/// How fast its rotors turn, radians a second.
const SPIN: f32 = 40.0;

/// The drawn drone (`wreck` false) or its wreck.
#[derive(Component, Clone, Copy, Debug)]
pub struct DroneModel {
    /// See the type.
    pub wreck: bool,
}

/// The drone's models asked for once, with the vehicles' (`VehicleModels`).
fn ask_drone(dr: Res<Drones>, server: Option<Res<AssetServer>>, models: Option<ResMut<VehicleModels>>) {
    if dr.drone.is_none() && dr.wreck.is_none() {
        return;
    }
    let (Some(server), Some(mut models)) = (server, models) else { return };
    for path in [MODEL, WRECK] {
        if !models.asked.contains_key(path) {
            models.asked.insert(path.to_string(), server.load(path));
        }
    }
}

/// Each frame: the drone's model where it flies and its wreck where it lies, made once each and gone with them; the
/// rotors spun.
#[allow(clippy::type_complexity)]
fn draw_drone(
    mut commands: Commands,
    time: Res<Time>,
    dr: Res<Drones>,
    models: Option<Res<VehicleModels>>,
    mut made: Query<(Entity, &DroneModel, &mut Transform), Without<MovingPart>>,
    mut rotors: Query<(&MovingPart, &mut Transform), Without<DroneModel>>,
) {
    let want = |wreck: bool| -> Option<Transform> {
        if wreck {
            dr.wreck.as_ref().map(|w| Transform::from_xyz(w.at.x, w.y, w.at.y).with_rotation(Quat::from_rotation_y(w.yaw)))
        } else {
            dr.drone.as_ref().map(|d| Transform::from_xyz(d.at.x, d.y, d.at.y).with_rotation(Quat::from_rotation_y(d.yaw)))
        }
    };
    let mut have = [false, false];
    for (e, m, mut at) in &mut made {
        match want(m.wreck) {
            Some(t) => {
                *at = t;
                have[usize::from(m.wreck)] = true;
            }
            None => commands.entity(e).despawn(),
        }
    }
    if let Some(models) = models
        && let Some(mat) = models.material.clone()
    {
        for wreck in [false, true] {
            let (false, Some(at)) = (have[usize::from(wreck)], want(wreck)) else { continue };
            // the player's drone in the player's colours, not the Rats' (VehicleModels::for_player)
            let Some(parts) = models.for_player(if wreck { WRECK } else { MODEL }) else { continue };
            let root = commands.spawn((DroneModel { wreck }, at, Visibility::default())).id();
            spawn_unit(&mut commands, root, parts, &mat, ());
            if std::env::var("RUSTLINE_RATTI_DEBUG").is_ok() {
                println!("rustline drone: modello {} a {:.1} {:.1} {:.1}, {} parti", if wreck { "relitto" } else { "in volo" }, at.translation.x, at.translation.y, at.translation.z, parts.parts.len());
            }
        }
    }
    if dr.drone.is_some() {
        // each rotor round its own upright axis, the two of a diagonal one way and the other two the other
        let a = time.elapsed_secs() * SPIN;
        for (p, mut tf) in &mut rotors {
            if let Some(n) = p.name.strip_prefix("ROTOR.") {
                let k = if n == "L.1" || n == "R.2" { 1.0 } else { -1.0 };
                tf.rotation = p.rest.rotation * Quat::from_rotation_y(a * k);
            }
        }
    }
}

/// A Rats hull's drone drawn ([`crate::horde::rats::modules`]), or its wreck: the same model in the Rats' own colours.
#[derive(Component, Clone, Copy, Debug)]
pub struct RatsDroneModel {
    /// The hull it is of, by id.
    pub hull: u32,
    /// See [`DroneModel::wreck`].
    pub wreck: bool,
}

/// Each frame: each Rats hull's drone where it flies and its wreck where it lies, in the Rats' colours (pink, the
/// crescent), made once each and gone with them; their rotors spun as the player's. A foe's is seen only out of the
/// fog, as anything of theirs (the director, 2026-12-24: «Visibile, non colpibile»).
#[allow(clippy::type_complexity)]
fn draw_rats_drones(
    mut commands: Commands,
    time: Res<Time>,
    server: Option<Res<AssetServer>>,
    fleet: Option<Res<crate::horde::Fleet>>,
    fog: Option<Res<crate::systems::fog::Fog>>,
    mut models: Option<ResMut<VehicleModels>>,
    mut made: Query<(Entity, &RatsDroneModel, &mut Transform), Without<MovingPart>>,
    mut rotors: Query<(&MovingPart, &mut Transform), Without<RatsDroneModel>>,
) {
    let Some(fleet) = fleet.as_deref() else { return };
    let hidden = |p: Vec2| !fleet.rats_ally && fog.as_deref().is_some_and(|f| !f.seen_at(p));
    let want = |hull: u32, wreck: bool| -> Option<Transform> {
        let d = fleet.kit.drones().find(|(id, _)| *id == hull)?.1;
        if d.drone.as_ref().is_some_and(|x| !wreck && hidden(x.at)) || d.wreck.as_ref().is_some_and(|w| wreck && hidden(w.at)) {
            return None;
        }
        if wreck {
            d.wreck.as_ref().map(|w| Transform::from_xyz(w.at.x, w.y, w.at.y).with_rotation(Quat::from_rotation_y(w.yaw)))
        } else {
            d.drone.as_ref().map(|x| Transform::from_xyz(x.at.x, x.y, x.at.y).with_rotation(Quat::from_rotation_y(x.yaw)))
        }
    };
    let mut have: Vec<(u32, bool)> = Vec::new();
    for (e, m, mut at) in &mut made {
        match want(m.hull, m.wreck) {
            Some(t) => {
                *at = t;
                have.push((m.hull, m.wreck));
            }
            None => commands.entity(e).despawn(),
        }
    }
    let mut flying = false;
    for (hull, d) in fleet.kit.drones() {
        flying |= d.drone.is_some();
        for wreck in [false, true] {
            let (false, Some(at), Some(m)) = (have.contains(&(hull, wreck)), want(hull, wreck), models.as_deref_mut()) else { continue };
            let path = if wreck { WRECK } else { MODEL };
            if !m.asked.contains_key(path)
                && let Some(s) = server.as_deref()
            {
                m.asked.insert(path.to_string(), s.load(path));
            }
            let (Some(parts), Some(mat)) = (m.built.get(path), m.material.clone()) else { continue };
            let root = commands.spawn((RatsDroneModel { hull, wreck }, at, Visibility::default())).id();
            spawn_unit(&mut commands, root, parts, &mat, ());
        }
    }
    if flying {
        let a = time.elapsed_secs() * SPIN;
        for (p, mut tf) in &mut rotors {
            if let Some(n) = p.name.strip_prefix("ROTOR.") {
                let k = if n == "L.1" || n == "R.2" { 1.0 } else { -1.0 };
                tf.rotation = p.rest.rotation * Quat::from_rotation_y(a * k);
            }
        }
    }
}

/// The hand on the drone (see the module): its pick and its orders, after the squads' (`squad_view::squad_input`).
#[allow(clippy::too_many_arguments)]
pub fn drone_input(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    vt: Res<Time<Virtual>>,
    controls: Res<PlayerControls>,
    paint: Res<Paint>,
    mut dr: ResMut<Drones>,
    mut inf: ResMut<Infantry>,
    mut view: ResMut<CommandView>,
    cams: Query<&GlobalTransform, With<super::camera::RtsCamera>>,
    mut was: Local<bool>,
) {
    let pick_m = dr.rules.as_ref().map_or(0.0, |r| r.pick_m);
    let Some(d) = dr.drone.as_mut() else {
        *was = false;
        return;
    };
    // picked now (its key): alone; else a squad or a vehicle picked drops it
    if d.picked && !*was {
        inf.pick(None, false);
        view.vehicles.clear();
        view.status = Some(("Drone ai tuoi ordini".into(), 0.0));
    } else if d.picked && (inf.selected.is_some() || !view.vehicles.is_empty()) {
        d.picked = false;
    }
    let orders = aids::orders_on(&vt) && !paint.over_ui();
    if let (true, Some(mouse), Ok(cam)) = (orders, controls.mouse, cams.single()) {
        if buttons.just_pressed(MouseButton::Left) {
            let eye = cam.translation();
            let on = picks(eye, mouse - eye, Vec3::new(d.at.x, d.y, d.at.y), Vec3::new(d.at.x, mouse.y, d.at.y), pick_m);
            if on && !d.picked {
                inf.pick(None, false);
                view.vehicles.clear();
                view.status = Some(("Drone ai tuoi ordini".into(), 0.0));
            }
            d.picked = on;
        } else if d.picked && buttons.just_pressed(MouseButton::Right) {
            if !keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
                d.path.clear();
            }
            d.path.push(mouse.xz());
            view.marker = Some((mouse, OrderKind::Move, 0.0));
        }
    }
    *was = d.picked;
}

/// The ring under the drone, bright when it is picked, and its path.
fn draw_drone_marks(dr: Res<Drones>, inf: Res<Infantry>, mut gizmos: Gizmos) {
    let Some(d) = dr.drone.as_ref() else { return };
    let nav = &inf.nav;
    let ground = |p: Vec2| Vec3::new(p.x, nav.cell_at(p).map_or(0.0, |c| nav.top_at(c)) + 0.1, p.y);
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let r = dr.rules.as_ref().map_or(1.5, |r| r.pick_m);
    let col = if d.picked { Color::srgba(0.6, 0.95, 1.0, 0.9) } else { Color::srgba(0.6, 0.95, 1.0, 0.35) };
    gizmos.circle(Isometry3d::new(ground(d.at), flat), r, col);
    if d.picked {
        let mut from = ground(d.at);
        for &p in &d.path {
            let to = ground(p);
            gizmos.line(from, to, col);
            gizmos.circle(Isometry3d::new(to, flat), 0.6, col);
            from = to;
        }
    }
}

/// The drone drawn and steered.
pub struct DroneViewPlugin;

impl Plugin for DroneViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (ask_drone, draw_drone.after(build_vehicle_models), draw_drone_marks.run_if(resource_exists::<Infantry>)).run_if(resource_exists::<Drones>))
            .add_systems(Update, draw_rats_drones.after(build_vehicle_models))
            .add_systems(
                Update,
                drone_input.after(super::squad_view::squad_input).run_if(resource_exists::<Drones>).run_if(resource_exists::<Infantry>).run_if(resource_exists::<CommandView>),
            );
    }
}
