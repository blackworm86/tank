// PROTOTYPE - NOT FOR PRODUCTION
// Question: does the frame hold with 50 units in the field (PLAN.md, S5)?
// Date: 2026-12-01
//
// S5.1 (PLAN.md, DESIGN.md sections 3, 6 and 7): fifty units, ten tanks and forty soldiers, as plain Bevy meshes drawn
// after the voxel pass (the depth test puts them in the world). They need no physics: each walks to a random point of
// the area following the height map, as in the JS, and turns back where the ground rises more than `max_step_m` in a
// step (a wall, a building). Each has a simple analytic shadow, a dark disc on the ground pushed away from the sun
// (DESIGN.md section 3: units are not in the brickmap, so the voxel pass cannot shade them or with them). A falling
// piece whose box reaches a unit hurts it once: collapse_dmg a cubic metre of the piece (config.js); a unit at 0 is a
// wreck, dark and still. The units' main-thread ms a frame are kept for the rows (DESIGN.md section 7: "Scenario e 50
// unita" <= 0.5 ms).

use bevy::prelude::*;
use serde::Deserialize;
use std::collections::HashSet;
use std::time::Instant;

use crate::camera::HeightMap;
use crate::physics::Phys;

/// `[units]` in spike.toml.
#[derive(Deserialize, Clone, Debug)]
pub struct UnitsCfg {
    pub enabled: bool,
    pub tanks: usize,
    pub soldiers: usize,
    /// m/s (config.js tank_speed, inf_speed).
    pub tank_speed: f32,
    pub inf_speed: f32,
    /// The most the ground may rise in one step before a unit turns (metres).
    pub max_step_m: f32,
    /// Where they walk: x, z in metres.
    pub area_lo_m: [f32; 2],
    pub area_hi_m: [f32; 2],
    pub seed: u64,
    /// config.js: damage a falling piece does a cubic metre to whoever is under it; the units' integrity.
    pub collapse_dmg: f32,
    pub tank_hp: f32,
    pub inf_hp: f32,
    /// The piece must fall at least this fast (m/s down) to hurt.
    pub crush_vy: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Tank,
    Soldier,
}

impl Kind {
    /// Half size (metres): width, height, length.
    fn half(self) -> Vec3 {
        match self {
            Kind::Tank => Vec3::new(1.7, 1.2, 3.1),
            Kind::Soldier => Vec3::new(0.3, 0.9, 0.3),
        }
    }
}

pub struct Unit {
    pub kind: Kind,
    pub pos: Vec3,
    pub yaw: f32,
    pub target: Vec2,
    pub hp: f32,
    pub entity: Entity,
    pub shadow: Entity,
}

/// The units, their materials and what they did.
#[derive(Resource)]
pub struct Units {
    pub list: Vec<Unit>,
    rng: u64,
    pub ms: Vec<f64>,
    pub crushed: u32,
    pub hits: u32,
    pub turns: u32,
    pub dist_m: f32,
    hit: HashSet<(Entity, usize)>,
    dead_tank: Handle<StandardMaterial>,
    dead_soldier: Handle<StandardMaterial>,
}

impl Units {
    fn new(seed: u64, dead_tank: Handle<StandardMaterial>, dead_soldier: Handle<StandardMaterial>) -> Self {
        Self {
            list: Vec::new(),
            rng: seed.max(1),
            ms: Vec::new(),
            crushed: 0,
            hits: 0,
            turns: 0,
            dist_m: 0.0,
            hit: HashSet::new(),
            dead_tank,
            dead_soldier,
        }
    }

    fn next(&mut self) -> f32 {
        // xorshift64*: the units' own seeded stream.
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        (self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn point(&mut self, c: &UnitsCfg) -> Vec2 {
        let (a, b) = (Vec2::from(c.area_lo_m), Vec2::from(c.area_hi_m));
        a + (b - a) * Vec2::new(self.next(), self.next())
    }

    /// For the rows: units alive, wrecks, hits, turns, metres walked, ms a frame.
    pub fn summary(&self) -> String {
        let mut v = self.ms.clone();
        v.sort_by(f64::total_cmp);
        let n = v.len().max(1);
        let avg = v.iter().sum::<f64>() / n as f64;
        let p99 = v.get(((n as f64 * 0.99) as usize).min(n - 1)).copied().unwrap_or(0.0);
        let max = v.last().copied().unwrap_or(0.0);
        let alive = self.list.iter().filter(|u| u.hp > 0.0).count();
        format!(
            "S5 unità {} ({} carri, {} soldati): {} vive, {} distrutte da pezzi in caduta ({} colpi), {} svolte davanti a un dislivello, {:.0} m percorsi; ms sul thread principale per frame media {avg:.3}, p99 {p99:.3}, peggiore {max:.3} (budget 0,5)",
            self.list.len(),
            self.list.iter().filter(|u| u.kind == Kind::Tank).count(),
            self.list.iter().filter(|u| u.kind == Kind::Soldier).count(),
            alive,
            self.crushed,
            self.hits,
            self.turns,
            self.dist_m
        )
    }
}

#[derive(Component)]
pub struct UnitTag;

/// The config, as a resource (main.rs inserts it from spike.toml).
#[derive(Resource)]
pub struct UnitsCfgRes(pub UnitsCfg);

/// The sun direction (towards the sun) for the shadows' push.
#[derive(Resource)]
pub struct UnitSun(pub Vec3);

/// The voxel side in metres, for the pieces' volume.
#[derive(Resource)]
pub struct UnitVoxelM(pub f32);

/// The shadow's push from the unit: away from the sun, by half the unit's height over the sun's elevation.
fn shadow_push(sun: Vec3, half: Vec3) -> Vec2 {
    -Vec2::new(sun.x, sun.z) / sun.y.max(0.2) * half.y
}

/// Spawns the units once the height map is there.
#[allow(clippy::too_many_arguments)]
pub fn spawn_units(
    mut commands: Commands,
    cfg: Option<Res<UnitsCfgRes>>,
    hm: Option<Res<HeightMap>>,
    have: Option<Res<Units>>,
    sun: Option<Res<UnitSun>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(cfg), Some(hm), None) = (cfg, hm, have) else { return };
    let c = &cfg.0;
    if !c.enabled {
        return;
    }
    let sun = sun.map(|s| s.0).unwrap_or(Vec3::Y);
    let hull = meshes.add(Cuboid::new(3.4, 1.1, 6.2));
    let turret = meshes.add(Cuboid::new(2.0, 0.7, 2.4));
    let barrel = meshes.add(Cuboid::new(0.25, 0.25, 3.2));
    let body = meshes.add(Capsule3d::new(0.25, 1.3));
    let disc = meshes.add(Circle::new(1.0));
    let olive = mats.add(StandardMaterial { base_color: Color::srgb(0.33, 0.37, 0.22), perceptual_roughness: 0.8, ..default() });
    let khaki = mats.add(StandardMaterial { base_color: Color::srgb(0.45, 0.42, 0.30), perceptual_roughness: 0.9, ..default() });
    let dead_tank = mats.add(StandardMaterial { base_color: Color::srgb(0.08, 0.08, 0.07), perceptual_roughness: 1.0, ..default() });
    let dead_soldier = mats.add(StandardMaterial { base_color: Color::srgb(0.25, 0.05, 0.04), perceptual_roughness: 1.0, ..default() });
    let shade = mats.add(StandardMaterial {
        base_color: Color::srgba(0.0, 0.0, 0.0, 0.4),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let mut u = Units::new(c.seed, dead_tank, dead_soldier);
    let kinds: Vec<Kind> = std::iter::repeat_n(Kind::Tank, c.tanks).chain(std::iter::repeat_n(Kind::Soldier, c.soldiers)).collect();
    for kind in kinds {
        let p = u.point(c);
        let pos = Vec3::new(p.x, hm.at(p.x, p.y), p.y);
        let target = u.point(c);
        let half = kind.half();
        let e = match kind {
            Kind::Tank => commands
                .spawn((Mesh3d(hull.clone()), MeshMaterial3d(olive.clone()), Transform::from_translation(pos), UnitTag))
                .with_children(|ch| {
                    ch.spawn((Mesh3d(turret.clone()), MeshMaterial3d(olive.clone()), Transform::from_xyz(0.0, 0.9, -0.3)));
                    ch.spawn((Mesh3d(barrel.clone()), MeshMaterial3d(olive.clone()), Transform::from_xyz(0.0, 0.9, -2.6)));
                })
                .id(),
            Kind::Soldier => commands.spawn((Mesh3d(body.clone()), MeshMaterial3d(khaki.clone()), Transform::from_translation(pos), UnitTag)).id(),
        };
        // The shadow: a disc as wide as the unit, pushed away from the sun.
        let push = shadow_push(sun, half);
        let shadow = commands
            .spawn((
                Mesh3d(disc.clone()),
                MeshMaterial3d(shade.clone()),
                Transform::from_translation(pos + Vec3::new(push.x, 0.05, push.y))
                    .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                    .with_scale(Vec3::new(half.x * 1.1, half.z * 1.1, 1.0)),
                bevy::light::NotShadowCaster,
            ))
            .id();
        let hp = if kind == Kind::Tank { c.tank_hp } else { c.inf_hp };
        u.list.push(Unit { kind, pos, yaw: 0.0, target, hp, entity: e, shadow });
    }
    info!("S5: {} unità in campo ({} carri, {} soldati)", u.list.len(), c.tanks, c.soldiers);
    commands.insert_resource(u);
}

/// Every frame: the units walk, the falling pieces hurt them, the meshes and shadows follow.
#[allow(clippy::too_many_arguments)]
pub fn update_units(
    cfg: Option<Res<UnitsCfgRes>>,
    time: Res<Time>,
    hm: Option<Res<HeightMap>>,
    phys: Option<Res<Phys>>,
    units: Option<ResMut<Units>>,
    sun: Option<Res<UnitSun>>,
    voxel_m: Option<Res<UnitVoxelM>>,
    mut tf: Query<&mut Transform>,
    mut mat: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    let (Some(cfg), Some(hm), Some(mut u)) = (cfg, hm, units) else { return };
    let c = &cfg.0;
    let t0 = Instant::now();
    let dt = time.delta_secs().min(0.1);
    let sun = sun.map(|s| s.0).unwrap_or(Vec3::Y);
    let u = &mut *u;
    // The walk.
    for k in 0..u.list.len() {
        if u.list[k].hp <= 0.0 {
            continue;
        }
        let (kind, pos, target) = (u.list[k].kind, u.list[k].pos, u.list[k].target);
        let speed = if kind == Kind::Tank { c.tank_speed } else { c.inf_speed };
        let to = target - Vec2::new(pos.x, pos.z);
        if to.length() < 2.0 {
            u.list[k].target = u.point(c);
            continue;
        }
        let dir = to.normalize();
        let step = dir * speed * dt;
        let next = Vec2::new(pos.x, pos.z) + step;
        let h = hm.at(next.x, next.y);
        // A wall or a building ahead (the height map is the top of the column): turn to a new point.
        if h - pos.y > c.max_step_m {
            u.list[k].target = u.point(c);
            u.turns += 1;
            continue;
        }
        let unit = &mut u.list[k];
        unit.pos = Vec3::new(next.x, h, next.y);
        unit.yaw = (-dir.x).atan2(-dir.y);
        u.dist_m += step.length();
    }
    // The falling pieces: a piece coming down faster than crush_vy whose box reaches a unit hurts it once.
    if let Some(ph) = phys.as_ref() {
        let vm3 = voxel_m.map(|v| v.0).unwrap_or(0.25).powi(3);
        for i in 0..ph.pieces.len() {
            let p = &ph.pieces[i];
            let Some(e) = p.entity else { continue };
            if p.fixed {
                continue;
            }
            let (v, _, _) = ph.motion(i);
            if v.y > -c.crush_vy {
                continue;
            }
            let (pp, rot) = ph.pose(i);
            let reach = p.half.length() + 3.5;
            let inv = rot.inverse();
            for k in 0..u.list.len() {
                let unit = &u.list[k];
                if unit.hp <= 0.0 || (unit.pos - pp).length_squared() > reach * reach {
                    continue;
                }
                let half = unit.kind.half();
                let l = inv * (unit.pos + Vec3::Y * half.y - pp);
                let r = Vec3::new(half.x.max(half.z), half.y, half.x.max(half.z));
                if (l.abs() - p.half - r).max_element() > 0.0 || !u.hit.insert((e, k)) {
                    continue;
                }
                let n = p.vol.as_ref().map(|v| v.chunks_exact(2).filter(|q| crate::voxel::solid(q[0])).count()).unwrap_or(0);
                let dmg = c.collapse_dmg * n as f32 * vm3;
                u.hits += 1;
                u.list[k].hp -= dmg;
                if u.list[k].hp <= 0.0 {
                    u.crushed += 1;
                    let (ent, kind) = (u.list[k].entity, u.list[k].kind);
                    if let Ok(mut m) = mat.get_mut(ent) {
                        m.0 = if kind == Kind::Tank { u.dead_tank.clone() } else { u.dead_soldier.clone() };
                    }
                }
            }
        }
    }
    // Meshes and shadows follow; a soldier who is a wreck lies down.
    for unit in &u.list {
        let half = unit.kind.half();
        let lie = unit.kind == Kind::Soldier && unit.hp <= 0.0;
        if let Ok(mut t) = tf.get_mut(unit.entity) {
            let lift = if lie { 0.3 } else if unit.kind == Kind::Tank { 0.55 } else { 0.9 };
            t.translation = unit.pos + Vec3::Y * lift;
            t.rotation = Quat::from_rotation_y(unit.yaw) * if lie { Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY };
        }
        if let Ok(mut t) = tf.get_mut(unit.shadow) {
            let push = shadow_push(sun, half);
            t.translation = unit.pos + Vec3::new(push.x, 0.05, push.y);
            t.rotation = Quat::from_rotation_y(unit.yaw) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        }
    }
    u.ms.push(t0.elapsed().as_secs_f64() * 1000.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> UnitsCfg {
        UnitsCfg {
            enabled: true,
            tanks: 1,
            soldiers: 1,
            tank_speed: 7.0,
            inf_speed: 4.2,
            max_step_m: 1.0,
            area_lo_m: [10.0, 20.0],
            area_hi_m: [30.0, 60.0],
            seed: 7,
            collapse_dmg: 80.0,
            tank_hp: 300.0,
            inf_hp: 30.0,
            crush_vy: 1.0,
        }
    }

    #[test]
    fn the_targets_stay_in_the_area_and_repeat_with_the_seed() {
        let c = cfg();
        let (mut a, mut b) = (Units::new(c.seed, Handle::default(), Handle::default()), Units::new(c.seed, Handle::default(), Handle::default()));
        for _ in 0..1000 {
            let (p, q) = (a.point(&c), b.point(&c));
            assert_eq!(p, q);
            assert!(p.x >= 10.0 && p.x <= 30.0 && p.y >= 20.0 && p.y <= 60.0, "{p}");
        }
    }

    #[test]
    fn a_cubic_metre_falling_kills_a_soldier_not_a_tank() {
        // config.js: collapse_dmg 80 a cubic metre, inf_hp 30, tank_hp 300; a cubic metre is 64 voxels of 25 cm.
        let c = cfg();
        let dmg = c.collapse_dmg * 64.0 * 0.25f32.powi(3);
        assert!(dmg >= c.inf_hp && dmg < c.tank_hp, "{dmg}");
    }

    #[test]
    fn the_shadow_falls_away_from_the_sun() {
        let p = shadow_push(Vec3::new(-0.45, 0.8, -0.4).normalize(), Kind::Tank.half());
        assert!(p.x > 0.0 && p.y > 0.0, "{p}");
    }
}
