//! The systems layer (sistemi): the tank (P2), then destruction and collapses (P3), the infantry (P4).
//!
//! P2 (production/porting-plan.md): the player's tank is spawned on the map; every fixed step it drives with the
//! player's keys ([`PlayerControls`]), its turret follows the mouse, its gun aims, fires, and its shells fly and dig
//! the voxels. The presentation layer writes the controls and draws the results; it never changes the rules.

pub mod destruction;
pub mod gunnery;
pub mod infantry;
pub mod pathing;
pub mod physics;
pub mod tank;

use std::time::Instant;

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    core::GameSeed,
    world::{VoxelMap, WorldSet, map_seed},
};
use destruction::Destruction;
use infantry::{Infantry, SquadOrders};
use gunnery::{Flight, Gun, Shell, Sight, explode};
use tank::{DriveInput, Tank};

/// What the player asks for, written by the presentation layer from the keys and the mouse, read each fixed step.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PlayerControls {
    /// W/S, A/D and the pace (Caps Lock).
    pub drive: DriveInput,
    /// The point under the mouse on the ground or water, metres; `None` before the mouse is over the map.
    pub mouse: Option<Vec3>,
    /// The left mouse button is held.
    pub trigger: bool,
    /// Tab presses not yet handled.
    pub cycles: u32,
}

/// The pose of the tank at the start of the last fixed step, so the drawn model can be placed between steps.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct TankPrev(pub Tank);

/// A shell's blast this frame, for the presentation's flash.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    /// Where, metres.
    pub at: Vec3,
    /// How big the flash is, metres (the round's crater radius).
    pub radius_m: f32,
    /// An AP round.
    pub pierce: bool,
}

/// The shots' numbers for the overlay and the automatic runs.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct ShotStats {
    /// Rounds that burst.
    pub blasts: u32,
    /// Voxels the rounds removed.
    pub voxels_gone: usize,
    /// Voxels left alone because the brick store was full (should stay 0).
    pub refused: usize,
    /// The slowest blast and commit, ms (voxel edits, heights, skip distances).
    pub worst_edit_ms: f64,
}

/// Ordering of the systems layer's fixed step.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlaySet {
    /// Hull, turret and gun.
    Tank,
    /// The infantry's march (P4).
    Infantry,
    /// Shells in flight and their blasts.
    Shells,
    /// Collapses, pieces, breaks and set-downs (P3), before the world's commit.
    Destruction,
}

/// The systems layer. Needs [`crate::core::CorePlugin`] and [`crate::world::WorldPlugin`].
///
/// ```
/// let mut app = bevy::prelude::App::new();
/// app.add_plugins(rustline::systems::SystemsPlugin);
/// ```
pub struct SystemsPlugin;

impl Plugin for SystemsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerControls>()
            .init_resource::<ShotStats>()
            .init_resource::<SquadOrders>()
            .add_message::<Blast>()
            .add_systems(Startup, (spawn_tank, start_destruction).after(WorldSet::Generate))
            .configure_sets(FixedUpdate, (PlaySet::Tank, PlaySet::Infantry, PlaySet::Shells, PlaySet::Destruction).chain().before(WorldSet::Commit))
            .add_systems(Update, spawn_squad.run_if(resource_exists::<VoxelMap>).run_if(not(resource_exists::<Infantry>)))
            .add_systems(Update, apply_orders.run_if(resource_exists::<Infantry>))
            .add_systems(FixedUpdate, march.in_set(PlaySet::Infantry).run_if(resource_exists::<Infantry>))
            .add_systems(FixedUpdate, destruction_pre.in_set(PlaySet::Destruction).run_if(resource_exists::<Destruction>))
            .add_systems(FixedUpdate, destruction_post.after(WorldSet::Commit).run_if(resource_exists::<Destruction>))
            .add_systems(FixedUpdate, drive_tank.in_set(PlaySet::Tank).run_if(resource_exists::<VoxelMap>))
            .add_systems(FixedUpdate, fly_shells.in_set(PlaySet::Shells).run_if(resource_exists::<VoxelMap>));
    }
}

/// Startup, after the map: the tank on the first pose that fits near its spawn point.
fn spawn_tank(mut commands: Commands, cfg: Res<GameConfig>, seed: Res<GameSeed>, map: Option<Res<VoxelMap>>) {
    let Some(map) = map else { return };
    let Some(tank) = Tank::spawn(&cfg.tank, &*map, map.side_m()) else {
        eprintln!("rustline carro: nessun punto asciutto e piano entro {} m dal centro", cfg.tank.spawn_search_m);
        return;
    };
    // The gun's scatter draws from the run's seed, apart from the map's.
    let gun = Gun::new(&cfg.gun, &cfg.shell, map_seed(seed.0).rotate_left(16) ^ 0x5eed);
    commands.spawn((TankPrev(tank.clone()), tank, gun, Sight::default()));
}

/// Once the tank stands on the map: its squad behind it (P4). A squad that cannot be made (a role missing, which the
/// values file's check refuses first) leaves the game without infantry, said once.
fn spawn_squad(mut commands: Commands, cfg: Res<GameConfig>, map: Res<VoxelMap>, tanks: Query<&tank::Tank>, mut said: Local<bool>) {
    let Ok(t) = tanks.single() else { return };
    match Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, t.pos, t.heading) {
        Ok(inf) => commands.insert_resource(inf),
        Err(e) if !*said => {
            *said = true;
            eprintln!("rustline fanteria: nessuna squadra, {e}");
        }
        Err(_) => {}
    }
}

/// Every frame, paused or not: the orders the player gave are turned into spots and paths (in the tactical pause the
/// men set off when time runs again).
fn apply_orders(cfg: Res<GameConfig>, map: Res<VoxelMap>, mut orders: ResMut<SquadOrders>, mut inf: ResMut<Infantry>) {
    for o in std::mem::take(&mut orders.0) {
        inf.order(&map, o.squad, o.kind, o.at, None, &cfg.infantry, &cfg.pathing);
    }
}

/// One fixed step of the infantry's march.
fn march(cfg: Res<GameConfig>, map: Res<VoxelMap>, time: Res<Time>, mut inf: ResMut<Infantry>) {
    inf.step(&map, &cfg.infantry, &cfg.role, &cfg.pathing, time.delta_secs());
}

/// Startup, after the map: the destruction of its buildings. Without it nothing reads the world's change log, so a
/// failure turns the log off.
fn start_destruction(mut commands: Commands, cfg: Res<GameConfig>, map: Option<ResMut<VoxelMap>>) {
    let Some(mut map) = map else { return };
    let hz = cfg.sim.fixed_hz as f32;
    match Destruction::new(&map, &cfg.collapse, &cfg.physics, &cfg.damage, cfg.gun.damage, hz, crate::world::collapse::Exec::Pool) {
        Ok(d) => {
            if !map.missing.is_empty() {
                eprintln!("rustline crolli: nessun posto per {:?}", map.missing);
            }
            commands.insert_resource(d);
        }
        Err(e) => {
            eprintln!("rustline crolli: spenti, {e}");
            map.world.set_tracking(false);
        }
    }
}

/// Each fixed step after the shells, before the commit: falls, births, physics, impacts and set-downs.
fn destruction_pre(mut map: ResMut<VoxelMap>, time: Res<Time>, mut d: ResMut<Destruction>) {
    d.pre_commit(&mut map, time.delta_secs());
}

/// Each fixed step after the commit: the physics' tiles and the solver see the step's edits.
fn destruction_post(mut map: ResMut<VoxelMap>, time: Res<Time>, mut d: ResMut<Destruction>) {
    d.post_commit(&mut map, time.delta_secs());
}

/// One fixed step of the tank: drive, turret, gun (aim, line of fire, Tab, trigger).
fn drive_tank(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    map: Res<VoxelMap>,
    time: Res<Time>,
    mut controls: ResMut<PlayerControls>,
    mut q: Query<(&mut Tank, &mut TankPrev, &mut Gun, &mut Sight)>,
) {
    let dt = time.delta_secs();
    let Ok((mut tank, mut prev, mut gun, mut sight)) = q.single_mut() else { return };
    prev.0.clone_from(&tank);
    tank.drive(&cfg.tank, &*map, controls.drive, dt);
    tank.aim_turret(&cfg.tank, controls.mouse, dt);
    gun.tick(&cfg.gun, &cfg.tank, &tank, dt);
    gun.sight(&cfg.gun, &map, &tank, controls.mouse, dt, &mut sight);
    for _ in 0..std::mem::take(&mut controls.cycles) {
        gun.cycle(&cfg.gun);
    }
    if controls.trigger
        && let Some(aim) = sight.aim
        && let Some(shell) = gun.try_fire(&cfg.gun, &map, &tank, &aim)
    {
        commands.spawn(shell);
    }
}

/// One fixed step of every shell; a shell that meets the ground bursts there and the voxels are dug.
fn fly_shells(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    mut map: ResMut<VoxelMap>,
    time: Res<Time>,
    mut stats: ResMut<ShotStats>,
    mut blasts: MessageWriter<Blast>,
    mut q: Query<(Entity, &mut Shell)>,
) {
    let dt = time.delta_secs();
    for (e, mut shell) in &mut q {
        match shell.fly(&cfg.gun, &map, dt) {
            Flight::Flying => {}
            Flight::Gone => commands.entity(e).despawn(),
            Flight::Hit(at) => {
                commands.entity(e).despawn();
                let Some(def) = cfg.shell.get(shell.kind) else { continue };
                let t0 = Instant::now();
                let range = (at.xz() - shell.origin).length();
                let out = explode(&mut map, &cfg.damage, &cfg.gun, def, at, shell.vel, range);
                map.world.commit(cfg.world.skip_boxes_per_commit);
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                stats.blasts += 1;
                stats.voxels_gone += out.gone;
                stats.refused += out.refused;
                stats.worst_edit_ms = stats.worst_edit_ms.max(ms);
                blasts.write(Blast { at, radius_m: cfg.gun.blast_m * def.ground_k, pierce: def.pierce });
            }
        }
    }
}
