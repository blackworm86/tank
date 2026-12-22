//! Our transports on screen (phase 6, slice 4): the jeep and the half-track from their Blender models of the prototype
//! (assets/models/unit_jeep.glb, unit_htrack.glb; js/assets.js makeAssetVehicle), put together as the tank is
//! (src/presentation/vehicle_model.rs): the hull with its tyres, wheels and loose pieces, the gun's post on its bearing,
//! the half-track's chains of shoes laid round its wheels. Each is set where it drives, tilted with the ground, its
//! tyres turning with the way it goes; a wreck is charred, sunk a little and listing, and gone after `wreck_s`.
//! In the pause a ring marks the picked squads' own transports, a dot for each seat free.
//!
//! Not yet: the steering tyres turning to the curve, the springs, the moving chains, the aerial's sway.

use bevy::{math::Isometry3d, prelude::*};

use super::vehicle_model::{Part, VehicleModels, lay_shoes, track_path};
use crate::{
    config::GameConfig,
    systems::{infantry::Infantry, transport::Transports},
};

/// The model drawn for transport `id`.
#[derive(Component, Clone, Debug)]
pub struct TransportModel {
    /// The transport's id.
    pub id: u32,
    /// The frame of its gun's post.
    pub turret: Entity,
    /// Its tyres and wheels: entity, place at rest, radius.
    pub tyres: Vec<(Entity, Transform, f32)>,
    /// The way it has gone, metres, and where it stood last frame.
    pub rolled: f32,
    /// See `rolled`.
    pub last: Vec2,
    /// Charred already.
    pub charred: bool,
    /// The key of the model drawn ([`look_key`]), and the frame of its drawbar (a trailer).
    pub key: String,
    /// See `key`.
    pub tongue: Option<Entity>,
}

/// The key of the model a transport of kind `id` is drawn with: its own wreck's (`<id>_wreck`) once destroyed, where it
/// has one, else its look of the moment, else its kind.
pub fn look_key(ride: &crate::systems::transport::RideCfg, id: &str, look: Option<&str>, alive: bool) -> String {
    let wreck = format!("{id}_wreck");
    if !alive && ride.faction_model.contains_key(&wreck) {
        return wreck;
    }
    look.unwrap_or(id).to_owned()
}

/// The model of `key`: one of ours (`[infantry.ride.model]`) or a faction's (`faction_model`, in `[tank_model]
/// merchants`).
pub fn model_of<'a>(cfg: &'a GameConfig, key: &str) -> Option<&'a String> {
    let ride = &cfg.infantry.ride;
    ride.model.get(key).or_else(|| cfg.tank_model.merchants.get(ride.faction_model.get(key)?))
}

/// A painted part of a transport's model (charred when it is a wreck).
#[derive(Component)]
pub struct TransportPaint;

/// Asks for the kinds' models once there is a transport.
pub fn load_models(cfg: Res<GameConfig>, server: Res<AssetServer>, mut models: ResMut<VehicleModels>, tr: Res<Transports>) {
    if tr.list.is_empty() {
        return;
    }
    // (a faction's only once one of its is on the stage)
    let theirs = tr.list.iter().any(|t| t.faction.is_some());
    let keys = cfg.infantry.ride.model.keys().chain(cfg.infantry.ride.faction_model.keys().filter(|_| theirs));
    for path in keys.filter_map(|k| model_of(&cfg, k)) {
        if !models.asked.contains_key(path) {
            models.asked.insert(path.clone(), server.load(path.clone()));
        }
    }
}

/// Whether a part of the model is drawn on the transport: not the frames drawn on their own (hull, turret, gun), not
/// the shoe (laid round the wheels), no kit and no upgrade but its first level.
fn shown(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix("UPG.") {
        return rest.ends_with(".0");
    }
    !(name.starts_with("KIT.") || name == "TRACK.SHOE" || name == "HULL" || name == "TURRET" || name == "GUN" || name == "MODULE")
}

/// A model for each transport whose kind's model is read: the hull, the parts on it, the gun's post on its frame, the
/// shoes round the half-track's wheels.
pub fn spawn_models(mut commands: Commands, cfg: Res<GameConfig>, tr: Res<Transports>, models: Res<VehicleModels>, made: Query<&TransportModel>) {
    let Some(mat) = models.material.clone() else { return };
    let have: Vec<u32> = made.iter().map(|m| m.id).collect();
    for t in tr.list.iter().filter(|t| !have.contains(&t.d.id)) {
        let key = look_key(&cfg.infantry.ride, &tr.def(t).id, t.look, t.hit.alive());
        let Some(p) = model_of(&cfg, &key).and_then(|path| models.built.get(path)) else { continue };
        let Some(hull_part) = p.parts.get("HULL") else { continue };
        // (a trailer has no gun: an empty frame)
        let tur_at = p.parts.get("TURRET").map_or(Vec3::ZERO, |t| t.at.translation);
        let mesh_of = |part: &Part, at: Transform| part.mesh.clone().map(|h| (Mesh3d(h), MeshMaterial3d(mat.clone()), at, TransportPaint));
        let root = commands.spawn((Transform::from_xyz(t.d.pos.x, t.vy, t.d.pos.y), Visibility::default())).id();
        let hull = commands.spawn((Transform::IDENTITY, Visibility::default())).id();
        commands.entity(root).add_child(hull);
        let turret = commands.spawn((Transform::from_translation(hull_part.at.transform_point(tur_at)), Visibility::default())).id();
        commands.entity(root).add_child(turret);
        let gun = commands.spawn((p.parts.get("GUN").map_or(Transform::IDENTITY, |g| Transform::from_translation(g.at.translation)), Visibility::default())).id();
        commands.entity(turret).add_child(gun);
        let frame = |name: &str| match name {
            "HULL" => Some(hull),
            "TURRET" => Some(turret),
            "GUN" => Some(gun),
            _ => None,
        };
        for name in ["HULL", "TURRET", "GUN"] {
            if let (Some(f), Some(b)) = (frame(name), p.parts.get(name).and_then(|part| mesh_of(part, Transform::IDENTITY))) {
                let e = commands.spawn(b).id();
                commands.entity(f).add_child(e);
            }
        }
        let mut tongue = None;
        let running = p.running.clone().unwrap_or_default();
        let mut tyres = Vec::new();
        for (name, part) in p.parts.iter().filter(|(n, _)| shown(n)) {
            let Some(f) = part.parent.as_deref().and_then(frame) else { continue };
            let Some(b) = mesh_of(part, part.at) else { continue };
            let e = commands.spawn(b).id();
            commands.entity(f).add_child(e);
            if name == "TIMONE" {
                tongue = Some(e);
            }
            if name.starts_with("TYRE.") || name.starts_with("WHEEL.") {
                let r = if name.starts_with("WHEEL.") { running.wheel_r } else { part.at.translation.y.max(0.3) };
                tyres.push((e, part.at, r));
            }
        }
        // the half-track's two chains of shoes, laid once round each side's wheels
        if let (Some(r), Some(shoe)) = (&p.running, p.parts.get("TRACK.SHOE").and_then(|s| s.mesh.clone())) {
            let th = (r.thick / 2.0).max(p.shoe_half);
            for (side, tag) in [(1.0, "WHEEL.L."), (-1.0, "WHEEL.R.")] {
                let wheels: Vec<Vec2> = p.parts.iter().filter(|(n, _)| n.starts_with(tag)).map(|(_, w)| Vec2::new(w.at.translation.z, w.at.translation.y)).collect();
                if wheels.is_empty() {
                    continue;
                }
                for (at, turn) in lay_shoes(&track_path(r, &wheels, th), r.shoe) {
                    let e = commands
                        .spawn((Mesh3d(shoe.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(side * r.track_x, at.y, at.x).with_rotation(Quat::from_rotation_x(turn)), TransportPaint))
                        .id();
                    commands.entity(hull).add_child(e);
                }
            }
        }
        commands.entity(root).insert(TransportModel { id: t.d.id, turret, tyres, rolled: 0.0, last: t.d.pos, charred: key.ends_with("_wreck"), key, tongue });
    }
}

/// Each frame: each model where its transport is between the last two fixed steps (it drives in the fixed step),
/// tilted, its gun's post on its bearing, its tyres rolled; a wreck charred, sunk and listing until it is gone.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn pose_models(
    mut commands: Commands,
    (tr, cfg): (Res<Transports>, Res<GameConfig>),
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut roots: Query<(Entity, &mut TransportModel, &mut Transform, &mut Visibility), Without<TransportPaint>>,
    mut frames: Query<&mut Transform, (Without<TransportModel>, Without<TransportPaint>)>,
    mut painted: Query<&mut Transform, (With<TransportPaint>, Without<TransportModel>)>,
    children: Query<&Children>,
    paints: Query<Entity, With<TransportPaint>>,
    (ramps, map): (Option<Res<super::ramps::RampField>>, Option<Res<crate::world::VoxelMap>>),
    fixed: Option<Res<Time<Fixed>>>,
) {
    let a = fixed.map_or(1.0, |f| f.overstep_fraction());
    for (root, mut m, mut at, mut vis) in &mut roots {
        let Some(t) = tr.by_id(m.id) else {
            *vis = Visibility::Hidden;
            continue;
        };
        let wreck = !t.hit.alive();
        if wreck && !t.hit.wreck(tr.now, tr.wreck_s) {
            *vis = Visibility::Hidden;
            continue;
        }
        // another look (a shop open, a wreck of its own): made anew
        if look_key(&cfg.infantry.ride, &tr.def(t).id, t.look, !wreck) != m.key {
            commands.entity(root).despawn();
            continue;
        }
        *vis = Visibility::Inherited;
        let list = match (wreck, t.d.id % 2 == 0) {
            (false, _) => 0.0,
            (true, true) => 0.12,
            (true, false) => -0.12,
        };
        let (pos, heading, vy) = match tr.prev.get(&t.d.id) {
            Some(&(p, h, y)) if p.distance(t.d.pos) < 3.0 => (p.lerp(t.d.pos, a), h + crate::systems::tank::ang_diff(h, t.d.heading) * a, y + (t.vy - y) * a),
            _ => (t.d.pos, t.d.heading, t.vy),
        };
        // it rides the blend of the columns' tops; drawn on the ramps where the ground is (super::ramps)
        let over = ramps.as_deref().zip(map.as_deref()).map_or(0.0, |(f, m)| f.over_blend_m(m, pos));
        at.translation = Vec3::new(pos.x, vy + over - if wreck { 0.15 } else { 0.0 }, pos.y);
        at.rotation = Quat::from_rotation_y(heading) * Quat::from_rotation_x(t.pitch) * Quat::from_rotation_z(t.roll + list);
        if let Ok(mut tt) = frames.get_mut(m.turret) {
            tt.rotation = Quat::from_rotation_y(t.turret_yaw - heading);
        }
        if let Some(mut tt) = m.tongue.and_then(|e| painted.get_mut(e).ok()) {
            tt.rotation = Quat::from_rotation_y(t.tongue);
        }
        // the tyres roll with the way it goes, backward when it backs
        let step = pos - m.last;
        let fwd = Vec2::new(heading.sin(), heading.cos());
        m.rolled += step.length() * step.dot(fwd).signum();
        m.last = pos;
        for &(e, rest, r) in &m.tyres {
            if let Ok(mut tt) = painted.get_mut(e) {
                tt.rotation = rest.rotation * Quat::from_rotation_x(m.rolled / r.max(0.1));
            }
        }
        if wreck && !m.charred {
            m.charred = true;
            let charred = mats.add(StandardMaterial { base_color: Color::srgb(0.09, 0.08, 0.07), perceptual_roughness: 1.0, ..default() });
            for e in children.iter_descendants(root).filter(|e| paints.contains(*e)) {
                commands.entity(e).insert(MeshMaterial3d(charred.clone()));
            }
        }
    }
}

/// In the pause: a ring round the picked squads' own transports, a dot for each seat free.
pub fn draw_rings(tr: Res<Transports>, inf: Option<Res<Infantry>>, vt: Res<Time<Virtual>>, mut gizmos: Gizmos) {
    let Some(inf) = inf else { return };
    if !vt.is_paused() {
        return;
    }
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let cyan = Color::srgb(0.31, 0.89, 0.88);
    for s in inf.picked() {
        let Some(t) = tr.of_squad(s) else { continue };
        let at = Vec3::new(t.d.pos.x, t.vy + 0.1, t.d.pos.y);
        gizmos.circle(Isometry3d::new(at, flat), t.d.rad + 0.4, cyan);
        for k in 0..tr.free(&inf, t.d.id).max(0) {
            let a = k as f32 * 0.35;
            gizmos.sphere(Isometry3d::from_translation(at + Vec3::new(a.sin(), 0.0, a.cos()) * (t.d.rad + 0.4)), 0.12, cyan);
        }
    }
}

/// Our transports on screen.
pub struct TransportViewPlugin;

impl Plugin for TransportViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (load_models, spawn_models, pose_models).chain().after(super::vehicle_model::build_vehicle_models).run_if(resource_exists::<Transports>))
            .add_systems(Update, draw_rings.run_if(resource_exists::<Transports>));
    }
}
