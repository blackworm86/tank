//! The Horde's vehicles from the prototype's Blender models (assets/models/raider_*.glb, js/assets.js RAIDER_ROLE and
//! makeAssetVehicle; `[tank_model] units`), put together as our transports are (src/presentation/vehicle_model.rs
//! `spawn_unit`). A kind without a model, or whose model cannot be read, is drawn as boxes: a hull the length and
//! width of the vehicle's body, a turret box on the armed ones, in a colour by kind (the JS's raider palette: rust
//! red, sand, scrap grey). Only the look: the boxes' sizes and colours are no rule of the game.
//!
//! The Horde's buildings the fleet holds as vehicles (kind `depot`: the radio post, its relay's too, and a depot) are
//! drawn as their models by hand instead ([`VehStructure`], `[tank_model] structures`, mano_src/orda_strutture.py),
//! whole, then destroyed; their rules (life, plate, the take, the icons) are the vehicle's.

use std::collections::HashMap;

use bevy::{gltf::Gltf, prelude::*, world_serialization::WorldAssetRoot};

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

/// A piece of the weapon on vehicle `id`'s mount, and which weapon (a Rats hull's, src/horde/rats.rs): its robot arm
/// swaps it.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct VehGun(pub u32, pub String);

/// The weapon `gun` (its model `w`) on the standard mount of hull `p` under its `turret`: the plate (MANT) on the gun
/// socket, what elevates (GUN) on the gun's frame, as the workshop mounts it on the player's hull
/// (vehicle_model::mount_weapon); the gun stays level here.
fn mount_gun(commands: &mut Commands, turret: Entity, p: &crate::presentation::vehicle_model::VehicleParts, w: &crate::presentation::vehicle_model::VehicleParts, mat: &Handle<StandardMaterial>, id: u32, gun: &str) {
    let Some(sock) = p.sockets.iter().find(|k| k.kind == "gun") else { return };
    let gun_at = p.parts.get("GUN").map_or(Transform::IDENTITY, |g| Transform::from_translation(g.at.translation));
    for (name, at) in [("MANT", sock.at), ("GUN", gun_at)] {
        if let Some(mesh) = w.parts.get(name).and_then(|q| q.mesh.clone()) {
            let e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat.clone()), at, VehPaint(id), VehGun(id, gun.to_owned()))).id();
            commands.entity(turret).add_child(e);
        }
    }
}

/// Each frame: the weapon drawn on a Rats hull's sheet where its mounted weapon goes (vehicle_model::under_mounted_gun:
/// the modular tank's `WEAPON.1`) hidden once the hull is drawn with a weapon on its mount ([`VehGun`]), so one gun
/// shows, not two. A hull whose weapon's model cannot be read keeps the sheet's.
pub fn hide_sheet_guns(
    mut commands: Commands,
    new: Query<(Entity, &crate::presentation::vehicle_model::MovingPart), Added<crate::presentation::vehicle_model::MovingPart>>,
    up: Query<&ChildOf>,
    turrets: Query<&VehTurret>,
    guns: Query<&VehGun>,
) {
    for (e, part) in &new {
        if !crate::presentation::vehicle_model::under_mounted_gun(&part.name) {
            continue;
        }
        let Some(t) = up.iter_ancestors(e).find_map(|a| turrets.get(a).ok()) else { continue };
        if guns.iter().any(|g| g.0 == t.0) {
            commands.entity(e).insert(Visibility::Hidden);
        }
    }
}

/// A [`VehBox`] that is a building of the Horde's, drawn as its model ([`structures`]).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct VehStructure {
    /// Its vehicle's id.
    pub id: u32,
    /// Its model's key in `[tank_model] structures`, whole; destroyed, the key with `_distrutto`.
    pub key: &'static str,
}

/// What a [`VehStructure`] is drawn as now: its model's scene, and whether destroyed.
#[derive(Component, Clone, Copy, Debug)]
pub struct VehStructureDrawn {
    root: Entity,
    down: bool,
}

/// The model of vehicle kind `kind` titled `title` when it is a building of the Horde's: the radio post (a relay's
/// too), else a depot; `None` for the other kinds.
pub fn structure_key(kind: &str, title: Option<&str>) -> Option<&'static str> {
    match kind {
        "depot" => Some(if super::command::is_radio(title) { "posto_radio" } else { "deposito" }),
        // the Rats' automatic turret on the field (src/horde/rats.rs): its model is one piece, turned whole with the
        // hull's heading, which is where its gun aims
        super::rats::TURRET_UNIT => Some("ratti_torretta"),
        _ => None,
    }
}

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
    mut boxes: Query<(Entity, &VehBox, &mut Transform, &mut Visibility, Option<&VehStructure>), Without<VehTurret>>,
    mut turrets: Query<(&VehTurret, &mut Transform), Without<VehBox>>,
    paints: Query<(Entity, &VehPaint, &MeshMaterial3d<StandardMaterial>)>,
    fixed: Option<Res<Time<Fixed>>>,
    (tur_ents, guns): (Query<(Entity, &VehTurret)>, Query<(Entity, &VehGun)>),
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
    let drawn: Vec<u32> = boxes.iter().map(|b| b.1.0).collect();
    for v in fleet.vehs.iter().filter(|v| !drawn.contains(&v.d.id)) {
        let Some(def) = fleet.defs.get(v.kind) else { continue };
        // a building of the Horde's with its model: no boxes, its model by `structures`
        if let Some(key) = structure_key(&def.id, v.title.as_deref()).filter(|k| cfg.as_ref().is_some_and(|c| c.tank_model.structures.contains_key(*k))) {
            commands.spawn((VehBox(v.d.id), VehStructure { id: v.d.id, key }, Transform::from_xyz(v.d.pos.x, v.vy, v.d.pos.y), Visibility::default()));
            continue;
        }
        // its Blender model: asked for once, waited for, put together when read; a model that cannot be read leaves the boxes
        let path = cfg.as_ref().and_then(|c| c.tank_model.units.get(&def.id)).cloned();
        // a Rats hull's gun, the player's weapon it carries, on its standard mount (src/horde/rats.rs): its model too,
        // and its rack's others', for its robot arm's swaps
        let gun_id = fleet.gun_of(v).map(str::to_owned);
        let model_of = |g: &str| cfg.as_ref().and_then(|c| crate::presentation::vehicle_model::weapon_model(&c.tank_model, g)).cloned();
        let gun = gun_id.as_deref().and_then(model_of);
        let racked: Vec<String> = def.rack_guns.iter().filter_map(|g| model_of(g)).collect();
        if let (Some(path), Some(m)) = (path, models.as_deref_mut()) {
            for p in std::iter::once(&path).chain(gun.as_ref()).chain(racked.iter()) {
                if !m.asked.contains_key(p)
                    && let Some(srv) = server.as_ref()
                {
                    m.asked.insert(p.clone(), srv.load(p.clone()));
                }
            }
            let gun_ready = gun.as_ref().is_none_or(|g| m.built.contains_key(g) || m.failed.contains(g) || server.is_none());
            if let (Some(p), Some(mat), true) = (m.built.get(&path), m.material.clone(), gun_ready) {
                let id = v.d.id;
                let root = commands.spawn((VehBox(id), Transform::from_xyz(v.d.pos.x, v.vy, v.d.pos.y), Visibility::default())).id();
                let (turret, _) = crate::presentation::vehicle_model::spawn_unit(&mut commands, root, p, &mat, VehPaint(id));
                commands.entity(turret).insert(VehTurret(id));
                if let (Some(w), Some(g)) = (gun.as_ref().and_then(|g| m.built.get(g)), gun_id.as_deref()) {
                    mount_gun(&mut commands, turret, p, w, &mat, id, g);
                }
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
    // a hull that hovers flies its belly `hover.gap_m` over its ground, as the player's (the Rats' hovertank,
    // src/horde/rats.rs)
    let gap = |v: &super::Veh| if fleet.defs.get(v.kind).is_some_and(|d| d.hover) { cfg.as_ref().map_or(0.0, |c| c.tank_model.hover.gap_m) } else { 0.0 };
    for (e, b, mut tr, mut vis, building) in &mut boxes {
        match fleet.vehs.iter().find(|v| v.d.id == b.0) {
            Some(v) if v.hit.alive() => {
                let (p, h, y) = pose(v);
                tr.translation = Vec3::new(p.x, y + gap(v), p.y);
                tr.rotation = Quat::from_rotation_y(h) * Quat::from_rotation_x(v.pitch) * Quat::from_rotation_z(v.roll);
                *vis = Visibility::Inherited;
            }
            // a building's destroyed model stands where it stood: neither sunk nor listing
            Some(v) if building.is_some() && v.hit.wreck(fleet.now, fleet.wreck_s) => {
                tr.translation = Vec3::new(v.d.pos.x, v.vy, v.d.pos.y);
                tr.rotation = Quat::from_rotation_y(v.d.heading);
                *vis = Visibility::Inherited;
            }
            Some(v) if v.hit.wreck(fleet.now, fleet.wreck_s) => {
                let list = if v.d.id % 2 == 0 { 0.12 } else { -0.12 };
                tr.translation = Vec3::new(v.d.pos.x, v.vy - 0.15, v.d.pos.y);
                tr.rotation = Quat::from_rotation_y(v.d.heading) * Quat::from_rotation_x(v.pitch) * Quat::from_rotation_z(v.roll + list);
                *vis = Visibility::Inherited;
            }
            // a wreck past its time, still in the fleet: hidden
            Some(_) => *vis = Visibility::Hidden,
            // a hull taken off the field (a Rats turret whose time is up, a convoy's truck gone, the sandbox's J): its
            // drawing goes with it, turret, riders, legs and all (no id is given twice, so it would stay till the end)
            None => commands.entity(e).despawn(),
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
    // a robot arm's swap done (the Rats' modular tank, src/horde/rats.rs): the weapon now in use on the mount
    if let (Some(m), Some(c)) = (models.as_deref(), cfg.as_ref())
        && let Some(mat) = m.material.clone()
    {
        for (te, t) in &tur_ents {
            let Some(v) = fleet.vehs.iter().find(|v| v.d.id == t.0 && v.hit.alive()) else { continue };
            let Some(def) = fleet.defs.get(v.kind).filter(|d| !d.rack.is_empty()) else { continue };
            let Some(now_gun) = fleet.gun_of(v) else { continue };
            let drawn: Vec<(Entity, &VehGun)> = guns.iter().filter(|(_, g)| g.0 == t.0).collect();
            if drawn.iter().any(|(_, g)| g.1 == now_gun) {
                continue;
            }
            let hull = c.tank_model.units.get(&def.id).and_then(|p| m.built.get(p));
            let w = crate::presentation::vehicle_model::weapon_model(&c.tank_model, now_gun).and_then(|p| m.built.get(p));
            let (Some(hull), Some(w)) = (hull, w) else { continue };
            for (e, _) in drawn {
                commands.entity(e).despawn();
            }
            mount_gun(&mut commands, te, hull, w, &mat, t.0, now_gun);
        }
    }
}

/// Each frame: each building of the Horde's ([`VehStructure`]) gets its model once read, whole, and its destroyed one
/// once its vehicle is dead (or with `RUSTLINE_ORDA_GIU=1`, for the photos); the two asked for at once, so the second
/// is ready when it is needed.
pub fn structures(
    mut commands: Commands,
    fleet: Res<Fleet>,
    (cfg, server, gltfs): (Option<Res<crate::config::GameConfig>>, Option<Res<AssetServer>>, Option<Res<Assets<Gltf>>>),
    mut asked: Local<HashMap<String, Handle<Gltf>>>,
    q: Query<(Entity, &VehStructure, Option<&VehStructureDrawn>)>,
) {
    let (Some(cfg), Some(server), Some(gltfs)) = (cfg, server, gltfs) else { return };
    for (e, s, drawn) in &q {
        let keys = [s.key.to_string(), format!("{}_distrutto", s.key)];
        for k in &keys {
            if let (false, Some(p)) = (asked.contains_key(k), cfg.tank_model.structures.get(k)) {
                asked.insert(k.clone(), server.load(p.clone()));
            }
        }
        let down = fleet.vehs.iter().find(|v| v.d.id == s.id).is_some_and(|v| v.hit.dead_t.is_some()) || crate::presentation::horde_structures_view::all_down();
        if drawn.is_some_and(|d| d.down == down) {
            continue;
        }
        let Some(gltf) = asked.get(&keys[usize::from(down)]).filter(|h| server.is_loaded_with_dependencies(*h)).and_then(|h| gltfs.get(h)) else { continue };
        let Some(scene) = gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned()) else { continue };
        if let Some(d) = drawn {
            commands.entity(d.root).despawn();
        }
        let root = commands.spawn((WorldAssetRoot(scene), Transform::IDENTITY, Visibility::default())).id();
        commands.entity(e).add_child(root).insert(VehStructureDrawn { root, down });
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
