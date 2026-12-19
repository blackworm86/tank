//! The Horde's vehicles from the prototype's Blender models (assets/models/raider_*.glb, js/assets.js RAIDER_ROLE and
//! makeAssetVehicle; `[tank_model] units`), put together as our transports are (src/presentation/vehicle_model.rs
//! `spawn_unit`). A kind without a model, or whose model cannot be read, is drawn as boxes: a hull the length and
//! width of the vehicle's body, a turret box on the armed ones, in a colour by kind (the JS's raider palette: rust
//! red, sand, scrap grey). Only the look: the boxes' sizes and colours are no rule of the game.

use bevy::prelude::*;

use super::Fleet;

/// The box drawn for vehicle `id` (its [`super::drive::Drive::id`]).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct VehBox(pub u32);

/// A painted part of vehicle `id`: charred when it is a wreck.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct VehPaint(pub u32);

/// The turret of a [`VehBox`].
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct VehTurret(pub u32);

/// A kind's stand-in look: hull height (m), width as a share of its radius, colour, and a turret (its size, m).
fn look(kind: &str) -> (f32, f32, Color, Option<f32>) {
    match kind {
        "bike" => (1.1, 0.55, Color::srgb(0.55, 0.16, 0.13), None),
        "buggy" => (1.2, 1.1, Color::srgb(0.72, 0.55, 0.32), Some(0.6)),
        "technical" => (1.6, 1.0, Color::srgb(0.62, 0.5, 0.36), Some(0.7)),
        "truck" => (2.4, 1.0, Color::srgb(0.4, 0.38, 0.34), Some(0.8)),
        "r_tank" => (1.6, 1.15, Color::srgb(0.45, 0.3, 0.22), Some(1.3)),
        "r_spg" => (1.8, 1.1, Color::srgb(0.5, 0.42, 0.3), Some(1.4)),
        _ => (2.2, 1.2, Color::srgb(0.3, 0.12, 0.1), Some(1.8)),
    }
}

/// Each frame: a box for each new vehicle, the boxes set where the vehicles stand, tilted with the ground, the turret
/// on its bearing; a wreck charred black, sunk a little and listing; a box whose vehicle is gone hidden.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn sync(
    mut commands: Commands,
    fleet: Res<Fleet>,
    (cfg, server, models, mut charred_mat): (Option<Res<crate::config::GameConfig>>, Option<Res<AssetServer>>, Option<ResMut<crate::presentation::vehicle_model::VehicleModels>>, Local<Option<Handle<StandardMaterial>>>),
    meshes: Option<ResMut<Assets<Mesh>>>,
    mats: Option<ResMut<Assets<StandardMaterial>>>,
    mut boxes: Query<(&VehBox, &mut Transform, &mut Visibility), Without<VehTurret>>,
    mut turrets: Query<(&VehTurret, &mut Transform), Without<VehBox>>,
    paints: Query<(Entity, &VehPaint, &MeshMaterial3d<StandardMaterial>)>,
    fixed: Option<Res<Time<Fixed>>>,
) {
    // between the last two fixed steps (the hulls drive in the fixed step)
    let a = fixed.map_or(1.0, |f| f.overstep_fraction());
    let pose = |v: &super::Veh| -> (Vec2, f32, f32) {
        match fleet.prev.get(&v.d.id) {
            Some(&(p, h, y)) if p.distance(v.d.pos) < 3.0 => (p.lerp(v.d.pos, a), h + crate::systems::tank::ang_diff(h, v.d.heading) * a, y + (v.vy - y) * a),
            _ => (v.d.pos, v.d.heading, v.vy),
        }
    };
    let (Some(mut meshes), Some(mut mats)) = (meshes, mats) else { return };
    let mut models = models;
    let drawn: Vec<u32> = boxes.iter().map(|b| b.0.0).collect();
    for v in fleet.vehs.iter().filter(|v| !drawn.contains(&v.d.id)) {
        let Some(def) = fleet.defs.get(v.kind) else { continue };
        // its Blender model: asked for once, waited for, put together when read; a model that cannot be read leaves the boxes
        let path = cfg.as_ref().and_then(|c| c.tank_model.units.get(&def.id)).cloned();
        if let (Some(path), Some(m)) = (path, models.as_deref_mut()) {
            if !m.asked.contains_key(&path)
                && let Some(srv) = server.as_ref()
            {
                m.asked.insert(path.clone(), srv.load(path.clone()));
            }
            if let (Some(p), Some(mat)) = (m.built.get(&path), m.material.clone()) {
                let id = v.d.id;
                let root = commands.spawn((VehBox(id), Transform::from_xyz(v.d.pos.x, v.vy, v.d.pos.y), Visibility::default())).id();
                let (turret, _) = crate::presentation::vehicle_model::spawn_unit(&mut commands, root, p, &mat, VehPaint(id));
                commands.entity(turret).insert(VehTurret(id));
                continue;
            }
            if m.asked.contains_key(&path) && !m.failed.contains(&path) && server.is_some() {
                continue; // still loading
            }
        }
        let (h, wk, col, turret) = look(&def.id);
        let (len, wid) = (def.rad * 1.9, def.rad * wk);
        let mat = mats.add(StandardMaterial { base_color: col, perceptual_roughness: 0.9, ..default() });
        let id = v.d.id;
        commands.spawn((VehBox(id), Transform::from_xyz(v.d.pos.x, v.vy, v.d.pos.y), Visibility::default())).with_children(|p| {
            p.spawn((VehPaint(id), Mesh3d(meshes.add(Cuboid::new(wid, h * 0.6, len))), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, h * 0.3 + 0.25, 0.0)));
            if let Some(s) = turret {
                let tmat = mats.add(StandardMaterial { base_color: col.darker(0.12), perceptual_roughness: 0.9, ..default() });
                p.spawn((VehTurret(id), Transform::from_xyz(0.0, h * 0.6 + 0.25, 0.0), Visibility::default())).with_children(|t| {
                    t.spawn((VehPaint(id), Mesh3d(meshes.add(Cuboid::new(s, s * 0.45, s))), MeshMaterial3d(tmat.clone()), Transform::from_xyz(0.0, s * 0.22, 0.0)));
                    t.spawn((Mesh3d(meshes.add(Cuboid::new(0.14, 0.14, s * 1.4))), MeshMaterial3d(tmat), Transform::from_xyz(0.0, s * 0.25, s * 0.9)));
                });
            }
        });
    }
    for (b, mut tr, mut vis) in &mut boxes {
        match fleet.vehs.iter().find(|v| v.d.id == b.0) {
            Some(v) if v.hit.alive() => {
                let (p, h, y) = pose(v);
                tr.translation = Vec3::new(p.x, y, p.y);
                tr.rotation = Quat::from_rotation_y(h) * Quat::from_rotation_x(v.pitch) * Quat::from_rotation_z(v.roll);
                *vis = Visibility::Inherited;
            }
            Some(v) if v.hit.wreck(fleet.now, fleet.wreck_s) => {
                let list = if v.d.id % 2 == 0 { 0.12 } else { -0.12 };
                tr.translation = Vec3::new(v.d.pos.x, v.vy - 0.15, v.d.pos.y);
                tr.rotation = Quat::from_rotation_y(v.d.heading) * Quat::from_rotation_x(v.pitch) * Quat::from_rotation_z(v.roll + list);
                *vis = Visibility::Inherited;
            }
            _ => *vis = Visibility::Hidden,
        }
    }
    // a wreck charred black: its parts take the one charred material (a model's parts share the vehicles' material)
    let charred = charred_mat.get_or_insert_with(|| mats.add(StandardMaterial { base_color: Color::srgb(0.09, 0.08, 0.07), perceptual_roughness: 1.0, ..default() })).clone();
    for (e, p, m) in &paints {
        if m.0 != charred && fleet.vehs.iter().any(|v| v.d.id == p.0 && v.hit.dead_t.is_some()) {
            commands.entity(e).insert(MeshMaterial3d(charred.clone()));
        }
    }
    for (t, mut tr) in &mut turrets {
        if let Some(v) = fleet.vehs.iter().find(|v| v.d.id == t.0) {
            tr.rotation = Quat::from_rotation_y(v.turret_yaw - v.d.heading);
        }
    }
}

/// The Horde's rounds in the air (a glowing dot and a short streak behind it; a bottle orange) and, where a lobbed
/// round will fall, a red ring that closes as it comes (js/systems/tank.js `launch` marks, iteration 110).
pub fn rounds(volley: Res<super::fire::Volley>, mut gizmos: Gizmos) {
    use super::fire::WKind;
    for r in &volley.rounds {
        // a man's round from his weapon's muzzle, once out of his hands (super::fire::Show)
        let Some(at) = volley.drawn_at(r) else { continue };
        let col = if r.kind == WKind::Molotov { Color::srgb(1.0, 0.55, 0.15) } else { Color::srgb(1.0, 0.3, 0.2) };
        let back = at - r.vel.normalize_or_zero() * 1.2;
        gizmos.line(back, at, col);
        gizmos.sphere(Isometry3d::from_translation(at), 0.12, col);
    }
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for &(at, t0, t1) in &volley.rings {
        let k = ((t1 - volley.now) / (t1 - t0).max(0.1)).clamp(0.0, 1.0);
        let iso = Isometry3d::new(at + Vec3::Y * 0.3, flat);
        gizmos.circle(iso, 1.0 + 4.0 * k, Color::srgb(1.0, 0.16, 0.09));
        gizmos.circle(iso, 1.0, Color::srgb(1.0, 0.16, 0.09));
    }
}
