//! The systems layer (sistemi): the tank (P2), then destruction and collapses (P3), the infantry (P4), the fight and
//! the mission (P5).
//!
//! P2 (production/porting-plan.md): the player's tank is spawned on the map; every fixed step it drives with the
//! player's keys ([`PlayerControls`]), its turret follows the mouse, its gun aims, fires, and its shells fly and dig
//! the voxels. The presentation layer writes the controls and draws the results; it never changes the rules.

pub mod ai;
pub mod armour;
pub mod bushes;
pub mod charges;
pub mod combat;
pub mod command;
pub mod dam;
pub mod minefield;
pub mod storm;
pub mod slides;
pub mod shield;
pub mod auto_turret;
pub mod drone;
pub mod treads;
pub mod debris;
pub mod destruction;
pub mod fire;
pub mod fx;
pub mod falling;
pub mod gunnery;
pub mod hittable;
pub mod hulldown;
pub mod infantry;
pub mod mission;
pub mod names;
pub mod obstacles;
pub mod orders;
pub mod order_table;
pub mod pathing;
pub mod physics;
pub mod tank;
pub mod hull;
pub mod hull_ability;
pub mod recoil;
// rats3: mech
pub mod mech;
// rats3: mech end
// rats4: arsenal
pub mod arsenal;
// rats4: arsenal end
// rats5: arm heavy
pub mod arm_heavy;
// rats5: arm heavy end
pub mod fog;
pub mod loadout;
pub mod heavy;
pub mod formation;
pub mod garrison;
pub mod own_damage;
pub mod jobs;
pub mod active;
pub mod blade;
pub mod transport;
pub mod solo;
pub mod tactics;
pub mod trees;
pub mod sandbox;
mod sandbox_qa;

use std::time::Instant;

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    core::GameSeed,
    world::{MapChoice, MapLand, VoxelMap, WorldSet, map_seed, plot::SiteKind},
};
use combat::{Battle, Rules};
use destruction::Destruction;
use infantry::{Infantry, SquadOrders};
use mission::{Mission, Outcome};
use gunnery::{Flight, Gun, Shell, Sight, explode};
use tank::{DriveInput, Tank};

/// What the player asks for, written by the presentation layer from the keys and the mouse, read each fixed step.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PlayerControls {
    /// W/S, A/D and the pace (Caps Lock).
    pub drive: DriveInput,
    /// The point the player's cross covers ([`gunnery::cursor_aim`]), metres: on the ground, a wall, a roof or the
    /// water, or, off the ground, on a man's or a vehicle's figure; `None` before the mouse is over the map.
    pub mouse: Option<Vec3>,
    /// The ground, the roof or the wall under the mouse itself, never the man the guns lay on: where an ability that
    /// waits for a point goes (presentation/aim_preview.rs), with the radio held too.
    pub ground: Option<Vec3>,
    /// The left mouse button is held.
    pub trigger: bool,
    /// Tab presses not yet handled.
    pub cycles: u32,
    /// The right button is held while driving: the coax fires at the mouse (P5).
    pub coax: bool,
    /// Enter presses not yet handled: leave by the exit (P5).
    pub leaves: u32,
    /// A round's box clicked, not yet loaded: its kind (design/interfaccia-v01.md).
    pub pick: Option<usize>,
    /// Shift+Tab presses not yet handled: the mech's right arm's next round (on the other hulls, as Tab).
    pub cycles_right: u32,
    /// A box of the mech's right arm's rounds clicked, not yet loaded: its kind.
    pub pick_right: Option<usize>,
}

/// Where the tank started on this map (js `state.startPos`): the minimap's start flag.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct StartPos(pub Vec2);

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
    /// The fight and the mission (P5).
    Combat,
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
            .insert_resource(debris::Debris::new(0xdeb7_15))
            .insert_resource(fire::Fires::new(0xf12e))
            .insert_resource(fx::Fx::new(0xf00d))
            .init_resource::<SquadOrders>()
            .add_message::<Blast>()
            .add_systems(crate::world::MapReady, (spawn_tank, start_destruction))
            .configure_sets(FixedUpdate, (PlaySet::Tank, PlaySet::Infantry, PlaySet::Combat, PlaySet::Shells, PlaySet::Destruction).chain().before(WorldSet::Commit))
            // the battle runs only in play (index.html: the scene `play` alone steps the world)
            .configure_sets(FixedUpdate, (PlaySet::Tank.run_if(crate::core::battle_runs), PlaySet::Infantry.run_if(crate::core::battle_runs), PlaySet::Combat.run_if(crate::core::battle_runs), PlaySet::Shells.run_if(crate::core::battle_runs), PlaySet::Destruction.run_if(crate::core::battle_runs)))
            .add_systems(Update, spawn_squad.run_if(resource_exists::<VoxelMap>).run_if(not(resource_exists::<Infantry>)))
            .add_systems(Update, apply_orders.run_if(resource_exists::<Infantry>))
            .add_systems(Update, infantry::number_new_squads.run_if(resource_exists::<Infantry>))
            // our men named by their portraits (the expanded card, crate::systems::names)
            .add_systems(Update, names::name_our_men.run_if(resource_exists::<Infantry>))
            .add_systems(FixedUpdate, march.in_set(PlaySet::Infantry).run_if(resource_exists::<Infantry>))
            .add_systems(Update, start_mission.run_if(resource_exists::<Infantry>).run_if(not(resource_exists::<Mission>)))
            .add_systems(FixedUpdate, fight.in_set(PlaySet::Combat).run_if(resource_exists::<Battle>).run_if(resource_exists::<Mission>))
            .add_systems(FixedUpdate, destruction_pre.in_set(PlaySet::Destruction).run_if(resource_exists::<Destruction>))
            .add_systems(FixedUpdate, destruction_post.run_if(crate::core::battle_runs).after(WorldSet::Commit).run_if(resource_exists::<Destruction>))
            .add_systems(FixedUpdate, drive_tank.in_set(PlaySet::Tank).run_if(resource_exists::<VoxelMap>))
            .add_systems(Update, choose_round)
            .add_systems(FixedUpdate, fly_shells.in_set(PlaySet::Shells).run_if(resource_exists::<VoxelMap>))
            .add_systems(FixedUpdate, fly_debris.after(fly_shells).in_set(PlaySet::Shells).run_if(resource_exists::<VoxelMap>))
            .add_systems(FixedUpdate, burn.after(fly_shells).in_set(PlaySet::Shells).run_if(resource_exists::<VoxelMap>))
            .add_systems(FixedUpdate, bridge_spans.after(burn).in_set(PlaySet::Shells).run_if(resource_exists::<VoxelMap>))
            .add_systems(FixedUpdate, age_fx.run_if(crate::core::battle_runs).after(WorldSet::Commit))
            .add_plugins(heavy::HeavyPlugin)
            .add_plugins(own_damage::OwnDamagePlugin)
            .add_plugins(jobs::JobsPlugin)
            .add_plugins(active::ActivePlugin)
            .add_plugins(auto_turret::TurretPlugin)
            .add_plugins(drone::DronePlugin)
            .add_plugins(hull_ability::HullAbilityPlugin)
            .add_plugins(recoil::RecoilPlugin)
            // rats3: mech plugin
            .add_plugins(mech::MechPlugin)
            // rats3: mech plugin end
            // rats4: arsenal plugin
            .add_plugins(arsenal::ArsenalPlugin)
            // rats4: arsenal plugin end
            // rats5: arm heavy plugin
            .add_plugins(arm_heavy::ArmHeavyPlugin)
            // rats5: arm heavy plugin end
            .add_plugins(blade::BladePlugin)
            .init_resource::<tactics::Tactics>()
            .add_systems(FixedUpdate, tactics::soldier_sense.after(march).after(orders::keep_orders).in_set(PlaySet::Infantry).run_if(resource_exists::<Infantry>))
            .add_plugins(trees::TreesPlugin)
            .add_plugins(bushes::BushesPlugin)
            .add_plugins(orders::OrdersPlugin)
            .add_plugins(charges::ChargesPlugin)
            .add_plugins(slides::SlidesPlugin)
            .add_plugins(minefield::MinefieldPlugin)
            .add_plugins(storm::StormPlugin)
            .add_plugins(treads::TreadsPlugin)
            .init_resource::<dam::DamWatch>()
            .add_systems(FixedUpdate, dam::watch_dam.in_set(PlaySet::Destruction).before(destruction_pre).run_if(crate::core::battle_runs))
            .add_systems(FixedUpdate, dam::flood_men.after(march).in_set(PlaySet::Infantry).run_if(resource_exists::<Infantry>).run_if(resource_exists::<Destruction>))
            .add_plugins(transport::TransportPlugin)
            .add_plugins(garrison::GarrisonPlugin)
            .add_plugins(sandbox::SandboxPlugin);
    }
}

/// One fixed step of the fires (P6): they burn the world before its commit, and whoever stands by them.
/// The bridges' spans (design/bridge-rules.md P6): once a second, a span shot or burnt down lays its rubble in the
/// river, a ford of wreckage.
fn bridge_spans(cfg: Res<GameConfig>, time: Res<Time>, mut map: ResMut<VoxelMap>, mut st: Local<(f32, crate::world::bridges::Spans)>) {
    st.0 += time.delta_secs();
    if st.0 < 1.0 {
        return;
    }
    st.0 = 0.0;
    if st.1.check(map.bypass_change_detection(), cfg.build.bridge_down as f32, cfg.build.bridge_rubble as f32) > 0 {
        map.set_changed();
    }
}

fn burn(
    cfg: Res<GameConfig>,
    mut map: ResMut<VoxelMap>,
    time: Res<Time>,
    mut fires: ResMut<fire::Fires>,
    mut fx: ResMut<fx::Fx>,
    battle: Option<ResMut<Battle>>,
    inf: Option<ResMut<Infantry>>,
    tanks: Query<&tank::Tank>,
) {
    if fires.list.is_empty() {
        return;
    }
    let (burn, fuel) = fire::burn_tables(&map);
    let ticked = fires.step(&mut map, &burn, &fuel, &cfg.fire, time.delta_secs());
    let n = fires.list.len();
    for &at in &ticked {
        fx.fire_tick(&cfg.fx, at, n);
    }
    if let (Some(mut b), Some(mut i), Ok(t)) = (battle, inf, tanks.single()) {
        fires.burn_units(&cfg.fire, &cfg.pathing, &ticked, &mut i, &mut b, (t.pos, t.y));
    }
}

/// Startup, after the map: the tank on the first pose that fits near its spawn point: the map's start site, facing
/// down the main road (js/systems/run.js `newRun`), or `[tank] spawn_at` on a map with none (the test map).
fn spawn_tank(mut commands: Commands, cfg: Res<GameConfig>, seed: Res<GameSeed>, map: Option<Res<VoxelMap>>, land: Option<Res<MapLand>>) {
    let Some(map) = map else { return };
    let (centre, heading) = start_pose(&cfg.tank, land.as_deref(), map.side_m());
    let Some(tank) = Tank::spawn_near(&cfg.tank, &*map, centre, heading) else {
        eprintln!("rustline carro: nessun punto asciutto e piano entro {} m dalla partenza", cfg.tank.spawn_search_m);
        return;
    };
    // The gun's scatter draws from the run's seed, apart from the map's.
    let gun = Gun::new(&cfg.gun, &cfg.shell, map_seed(seed.0).rotate_left(16) ^ 0x5eed);
    commands.insert_resource(StartPos(tank.pos));
    commands.spawn((TankPrev(tank.clone()), tank, gun, Sight::default()));
}

/// Where the tank starts and its heading: the start site's centre, facing the main road's seventh cell (js run.js:
/// `atan2(rm[6] - rm[0])`), or toward the far end when the road is shorter; `spawn_at` and `spawn_heading_deg` on a
/// map with no sites.
pub fn start_pose(cfg: &tank::TankCfg, land: Option<&MapLand>, side_m: f32) -> (Vec2, f32) {
    let fallback = (Vec2::from(cfg.spawn_at) * side_m, cfg.spawn_heading_deg.to_radians());
    let Some(land) = land else { return fallback };
    let Some(s) = land.sites.iter().find(|s| s.kind == SiteKind::Start) else { return fallback };
    let at = Vec2::new(s.x as f32 + 0.5, s.z as f32 + 0.5);
    let rm = &land.roads.main;
    let to = if rm.len() > 6 {
        Vec2::new((rm[6][0] - rm[0][0]) as f32, (rm[6][1] - rm[0][1]) as f32)
    } else {
        land.sites.iter().find(|s| matches!(s.kind, SiteKind::Exit | SiteKind::Fortress)).map_or(Vec2::ZERO, |e| Vec2::new((e.x - s.x) as f32, (e.z - s.z) as f32))
    };
    (at, if to == Vec2::ZERO { fallback.1 } else { to.x.atan2(to.y) })
}

/// Where the map's sites put the mission: the exit (or the Horde's gate) on its site, the first patrol beyond the old
/// wall, the roaming patrols round the start site (`patrol_count`, times the campaign sector's share).
fn mission_places(cfg: &GameConfig, land: Option<&MapLand>, choice: Option<&MapChoice>) -> mission::Places {
    let Some(land) = land else { return mission::Places::default() };
    let centre = |s: &crate::world::plot::Site| Vec2::new(s.x as f32 + 0.5, s.z as f32 + 0.5);
    let start = land.sites.iter().find(|s| s.kind == SiteKind::Start).map(centre);
    let k = choice.and_then(|c| c.0.sector.as_ref()).map_or(1.0, |s| s.patrol_k);
    mission::Places {
        exit: land.sites.iter().find(|s| matches!(s.kind, SiteKind::Exit | SiteKind::Fortress)).map(centre),
        first: land.first_wall.map(|w| Vec2::from(w.patrol)),
        roam: start.map(|a| (a, (cfg.build.patrol_count * k).round().max(0.0) as u32)),
        ambush: land.ambushes.clone(),
    }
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

/// Once the squad stands on the map: the mission, its exit and its raider patrol (P5). A mission that cannot be
/// placed leaves the game without raiders, said once.
#[allow(clippy::too_many_arguments)]
fn start_mission(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    seed: Res<GameSeed>,
    map: Res<VoxelMap>,
    tanks: Query<&tank::Tank>,
    mut inf: ResMut<Infantry>,
    mut said: Local<bool>,
    land: Option<Res<MapLand>>,
    choice: Option<Res<MapChoice>>,
) {
    let Ok(t) = tanks.single() else { return };
    let places = mission_places(&cfg, land.as_deref(), choice.as_deref());
    let setup = mission::Setup {
        mission: &cfg.mission,
        enemy: &cfg.enemy,
        combat: &cfg.combat,
        inf: &cfg.infantry,
        roles: &cfg.role,
        pc: &cfg.pathing,
        ai: &cfg.ai,
    };
    // The fight's dice draw from the run's seed, apart from the map's and the gun's.
    match mission::start(&map, &mut inf, t.pos, &setup, u64::from(map_seed(seed.0)) ^ 0x00ba_771e, &places) {
        Ok((m, b)) => {
            commands.insert_resource(m);
            commands.insert_resource(b);
        }
        Err(e) if !*said => {
            *said = true;
            eprintln!("rustline missione: nessuna, {e}");
        }
        Err(_) => {}
    }
}

/// One fixed step of the fight: the raiders think, everyone fires, the coax, the tank's weight; then the mission.
fn fight(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    mut controls: ResMut<PlayerControls>,
    tanks: Query<(&tank::Tank, &Gun)>,
    mut inf: ResMut<Infantry>,
    mut battle: ResMut<Battle>,
    mut mission: ResMut<Mission>,
    mut gun_heard: Local<u32>,
) {
    let Ok((tank, gun)) = tanks.single() else { return };
    let dt = time.delta_secs();
    let leave = std::mem::take(&mut controls.leaves) > 0;
    if mission.outcome != Outcome::Playing {
        return;
    }
    let rules = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    // The gun fired since the last step: the bands within earshot hear it (A1).
    if gun.shots > *gun_heard {
        battle.hear(crate::systems::ai::NoiseKind::Gun, tank.pos);
    }
    *gun_heard = gun.shots;
    // the coax fires only while the right button is held (the director, 2026-12-11: no fire of its own at any level),
    // at once and on along the turret's line, turning or not, laid at the point under the cross (the director,
    // 2026-12-23: «non posso annaffiare i nemici»)
    battle.coax_auto = None;
    let coax = coax_target(&controls);
    battle.coax_from = Some(crate::systems::gunnery::coax_muzzle(&cfg.gun, tank));
    battle.step(&rules, &mut inf, tank, coax, dt);
    mission.update(&battle, tank.pos, leave, dt);
}

/// Where the coax fires this step: nowhere unless the right button is held (`coax`); else the point under the cross,
/// the cannon's own. Nothing waits for the turret: the rounds go along its line wherever it points (the director,
/// 2026-12-23: «spara solo quando è allineata»).
pub fn coax_target(c: &PlayerControls) -> Option<Vec3> {
    c.mouse.filter(|_| c.coax)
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
    match Destruction::new(&map, &cfg.collapse, &cfg.storeys, &cfg.physics, &cfg.damage, cfg.gun.damage, hz, crate::world::collapse::Exec::Pool) {
        Ok(d) => {
            let d = d.with_water(&map, &cfg.water);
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

/// Each fixed step after the shells: the chips fly, bounce and come to rest on the tops of the world (P6).
fn fly_debris(cfg: Res<GameConfig>, map: Res<VoxelMap>, time: Res<Time>, mut debris: ResMut<debris::Debris>) {
    if debris.chips.is_empty() {
        return;
    }
    debris.step(&cfg.debris, |x, z| map.height_at(x, z), time.delta_secs());
}

/// Each fixed step after the shells, before the commit: falls, births, physics, impacts and set-downs.
fn destruction_pre(mut map: ResMut<VoxelMap>, time: Res<Time>, mut d: ResMut<Destruction>) {
    d.pre_commit(&mut map, time.delta_secs());
}

/// Each fixed step after the commit: the physics' tiles and the solver see the step's edits.
fn destruction_post(cfg: Res<GameConfig>, mut map: ResMut<VoxelMap>, time: Res<Time>, mut d: ResMut<Destruction>, mut fx: ResMut<fx::Fx>) {
    d.post_commit(&mut map, time.delta_secs());
    // The dust of the step's falls rises as smoke (P6); the list is drained each step. The sound hears where.
    let puffs = std::mem::take(&mut d.puffs);
    d.thuds.extend_from_slice(&puffs);
    let over = d.thuds.len().saturating_sub(destruction::THUDS_KEPT);
    d.thuds.drain(..over);
    for at in puffs {
        fx.dust(&cfg.fx, at);
    }
}

/// Each fixed step: the smoke, flames and sparks age (P6).
fn age_fx(time: Res<Time>, mut fx: ResMut<fx::Fx>) {
    fx.step(time.delta_secs());
}

/// What the tank's step reads besides the tank: its damage, the battle (the gunner's word), the turbo.
type DriveExtras<'w> = (
    Option<ResMut<'w, own_damage::OwnDamage>>,
    Option<ResMut<'w, combat::Battle>>,
    Option<Res<'w, active::Actives>>,
    (Option<Res<'w, crate::horde::Fleet>>, Option<Res<'w, transport::Transports>>),
);
/// The heavy weapon mounted and its rules: how its round flies, for the line of fire.
type DriveHeavy<'w> = (Option<Res<'w, heavy::Heavy>>, Option<Res<'w, heavy::HeavyCfg>>, Option<ResMut<'w, crate::presentation::camera::CamShake>>);

/// How the main weapon's round flies (js lineOfFire): the howitzer's and the salvo's lob, a beam straight, a shell
/// otherwise.
pub fn weapon_path(h: Option<&heavy::Heavy>, hc: Option<&heavy::HeavyCfg>, dist: f32) -> gunnery::Path {
    match (h.and_then(|h| h.kind), hc) {
        (Some("howitzer"), Some(c)) => gunnery::Path::Lob { g: c.how_g, t: c.how_flight },
        (Some("salvo"), Some(c)) => {
            let (t, g) = c.salvo_arc(dist);
            gunnery::Path::Lob { g, t }
        }
        (Some("mortar"), Some(c)) => {
            let (t, g) = c.mortar_arc(dist);
            gunnery::Path::Lob { g, t }
        }
        (Some("mines"), Some(c)) => {
            let (t, g) = c.mines_arc(dist);
            gunnery::Path::Lob { g, t }
        }
        (Some("rail" | "laser" | "flame"), _) => gunnery::Path::Straight,
        _ => gunnery::Path::Shell,
    }
}

/// The round chosen with Tab or a click on its box goes into the gun at once, the game paused too (the tactical pause
/// stops the fixed step: the choice waited for the drive before, the director 2026-12-15).
///
/// On the mech Tab and the boxes of the upper row are the left arm's, Shift+Tab and those of the lower row the right
/// arm's ([`mech::MechArms::choose`]), neither moving the other's (the director, 2026-12-28); on the other hulls
/// Shift+Tab is Tab. With the gas cannon each press also switches gas and smoke, on its own arm.
fn choose_round(cfg: Res<GameConfig>, mut controls: ResMut<PlayerControls>, mut q: Query<&mut Gun>, heavy: Option<ResMut<heavy::Heavy>>, arms: Option<ResMut<mech::MechArms>>) {
    let Ok(mut gun) = q.single_mut() else { return };
    let (mut left, right) = (std::mem::take(&mut controls.cycles), std::mem::take(&mut controls.cycles_right));
    let pick_right = controls.pick_right.take();
    match arms.filter(|a| a.rules.is_some()) {
        Some(mut a) if right > 0 || pick_right.is_some() => a.choose(right, pick_right),
        Some(_) => {}
        None => left += right,
    }
    for _ in 0..left {
        gun.cycle(&cfg.gun);
    }
    if let Some(mut h) = heavy.filter(|h| h.kind == Some("gas") && left % 2 == 1) {
        h.gas_on = !h.gas_on;
    }
    if let Some(i) = controls.pick.take() {
        gun.pick(&cfg.gun, i);
    }
}

/// One fixed step of the tank: drive, turret, gun (aim, line of fire, trigger).
#[allow(clippy::too_many_arguments)]
fn drive_tank(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    map: Res<VoxelMap>,
    time: Res<Time>,
    controls: Res<PlayerControls>,
    mission: Option<Res<Mission>>,
    blockers: Option<Res<obstacles::Blockers>>,
    mut q: Query<(&mut Tank, &mut TankPrev, &mut Gun, &mut Sight)>,
    (mut own, mut battle, actives, (fleet, tr)): DriveExtras,
    (heavy, hcfg, mut shake): DriveHeavy,
    mut tut: Local<Tutorial>,
    // rats3: left arm param
    arms: Option<Res<mech::MechArms>>,
    // rats3: left arm param end
    trees: Option<Res<trees::Trees>>,
) {
    let dt = time.delta_secs();
    let ground = obstacles::Over(&*map, blockers.as_deref());
    let Ok((mut tank, mut prev, mut gun, mut sight)) = q.single_mut() else { return };
    prev.0.clone_from(&tank);
    // the other hulls alive stop it (js tank.js vehicleBlocked)
    tank.hulls.clear();
    if let Some(f) = fleet.as_deref() {
        tank.hulls.extend(f.vehs.iter().filter(|v| v.hit.alive()).map(|v| (v.d.pos, v.d.rad)));
    }
    if let Some(t) = tr.as_deref() {
        tank.hulls.extend(t.list.iter().filter(|v| v.hit.alive()).map(|v| (v.d.pos, v.d.rad)));
    }
    // A mission that has ended leaves the tank where it stands.
    if mission.is_some_and(|m| m.outcome != Outcome::Playing) {
        tank.drive(&cfg.tank, &ground, DriveInput::default(), dt);
        return;
    }
    // our tank's damaged parts and wounded crew slow it, its steering and its turret (own_damage.rs)
    // and the turbo speeds it up (active.rs)
    let turbo = actives.as_deref().filter(|a| a.turbo()).map(|a| a.boost(&cfg.tank));
    let base = turbo.as_ref().unwrap_or(&cfg.tank);
    let hurt = own.as_deref().filter(|o| o.any()).map(|o| o.scale(base));
    let tc = hurt.as_ref().unwrap_or(base);
    tank.drive(tc, &ground, controls.drive, dt);
    // the MBT's Torretta Fortificata: standing still, its turret turns faster (hull_ability.rs)
    let turret_k = battle.as_deref().map_or(1.0, |b| b.hull_aid.turret_k);
    let quick = (turret_k != 1.0).then(|| tank::TankCfg { turret_deg_s: tc.turret_deg_s * turret_k, ..tc.clone() });
    tank.aim_turret(quick.as_ref().unwrap_or(tc), controls.mouse, dt);
    gun.tick(&cfg.gun, &cfg.tank, &tank, dt);
    let dist = controls.mouse.map_or(0.0, |m| (m.xz() - tank.pivot()).length().clamp(cfg.gun.min_range_m, cfg.gun.range_m));
    let path = weapon_path(heavy.as_deref(), hcfg.as_deref(), dist);
    // rats3: left arm muzzle
    // the mech's gun is its left arm's: the round leaves from that side (mech.rs)
    let left = arms.as_deref().and_then(|a| a.rules.as_ref()).map(|r| mech::arm_tank(&tank, r, -1.0));
    // rats3: left arm muzzle end
    let trunks = trees.as_deref().map(|trees| gunnery::Trunks { trees, shell: heavy.as_deref().is_none_or(|h| h.kind.is_none()) });
    gun.sight_from(&cfg.gun, &map, &tank, left.as_ref().unwrap_or(&*tank), controls.mouse, dt, path, coax_target(&controls).map(|p| (p, cfg.combat.coax_max_m)), trunks, &mut sight);
    // the left button is the heavy weapon's while one is mounted (heavy.rs take_trigger)
    let trigger = controls.trigger && heavy.as_deref().is_none_or(|h| h.kind.is_none());
    let jammed = trigger && own.as_deref_mut().is_some_and(|o| o.gun_jam_say(battle.as_deref_mut()));
    let mut fired = false;
    // a spinning gun spins and heats while held (the Gatling, production/piano-armi.md E)
    if gun.hold(&cfg.gun, trigger && !jammed, dt)
        && let Some(b) = battle.as_deref_mut()
    {
        b.say("Equipaggio", "Canne surriscaldate: ferma per qualche secondo!");
    }
    // a burst, and a Colpo of several rounds, goes on by itself once begun (B6, E)
    if (trigger || gun.burst_left > 0)
        && !jammed
        && let Some(aim) = sight.aim
        && let Some(shell) = gun.try_fire(&cfg.gun, &map, left.as_ref().unwrap_or(&*tank), &aim)
    {
        let o = &cfg.gun.own;
        commands.spawn((shell, gunnery::Tracer { col: o.tracer, r_k: if o.tracer_r_k > 0.0 { o.tracer_r_k } else { 1.0 } }));
        // a recoil that shakes the tank (the 120's)
        if o.shake_k > 0.0
            && let Some(s) = shake.as_deref_mut()
        {
            s.kick(cfg.camera_shake.shake_m * o.shake_k);
        }
        fired = true;
    }
    if let Some(b) = battle.as_deref_mut() {
        tut.step(tank.pos, fired, b);
    }
}

/// The first radio tips of a run (js tank.js `state.tut`): once the tank has moved 6 m, how the gun and the turret
/// work; after the first shot, the tactical pause.
#[derive(Default)]
pub struct Tutorial {
    /// 0: nothing said yet; 1: the gun explained; 2: the pause explained.
    pub stage: u8,
    /// Where the tank started.
    pub start: Option<Vec2>,
}

impl Tutorial {
    /// One step: the tank at `pos`, a round `fired` this step.
    pub fn step(&mut self, pos: Vec2, fired: bool, b: &mut Battle) {
        let start = *self.start.get_or_insert(pos);
        if self.stage == 0 && pos.distance(start) > 6.0 {
            self.stage = 1;
            b.say("Radio", "Il mouse punta il cannone, ma la torretta gira lenta. Da fermo il cerchio si stringe. Click sinistro: cannone (colpi contati). Click destro: arma secondaria.");
        } else if self.stage == 1 && fired {
            self.stage = 2;
            b.say("Radio", "Bel colpo. Spazio: modo comando, in pausa. Lì scegli una squadra (click o F1-F4) e click destro: il menu degli ordini, che partono alla ripresa.");
        }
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
    mut battle: Option<ResMut<Battle>>,
    mut inf: Option<ResMut<Infantry>>,
    mut debris: ResMut<debris::Debris>,
    mut fires: ResMut<fire::Fires>,
    mut fx: ResMut<fx::Fx>,
    (mut gone, lo, trees): (Local<Vec<(IVec3, u8)>>, Option<Res<crate::systems::loadout::Loadout>>, Option<Res<trees::Trees>>),
    mut hulls: Option<ResMut<crate::systems::hittable::Hulls>>,
    (tanks, mut guns): (Query<&Tank>, Query<&mut Gun>),
    // rats3: arm shells param
    (mut q, mut arms): (Query<(Entity, &mut Shell, Has<mech::ArmShell>)>, Option<ResMut<mech::MechArms>>),
    // rats3: arm shells param end
) {
    let dt = time.delta_secs();
    // the rocket launcher's rounds are rockets (js loadout.js:185): a rocket's trail, a HEAT burst
    let rocket = lo.as_ref().is_some_and(|l| gunnery::fires_rockets(&l.weapon));
    // rats3: arm shells loop
    let main_rocket = rocket;
    for (e, mut shell, arm) in &mut q {
        // the mech's right arm's round flies and bursts with its weapon's numbers (mech.rs)
        let arm_cfg = arm.then(|| arms.as_deref().and_then(|a| a.cfg.clone())).flatten();
        let cfg: &GameConfig = arm_cfg.as_deref().unwrap_or(&cfg);
        let rocket = if arm { arms.as_deref().and_then(|a| a.weapon.as_deref()).is_some_and(gunnery::fires_rockets) } else { main_rocket };
        // rats3: arm shells loop end
        let from = shell.pos;
        // a trunk or a man stops it as a wall does (B1: what flies through the field stops on the first thing); a
        // raider by his figure as drawn
        let men = inf.as_deref();
        let flight = shell.fly_past(
            &cfg.gun,
            &map,
            |p| trees.as_deref().is_some_and(|t| t.stands(p)) || men.is_some_and(|m| m.struck_by_ours(p, &cfg.infantry).is_some()),
            dt,
        );
        // a pulse shield's dome (a Rats hull's, crate::horde::rats::modules): fired from outside it stops on the
        // skin, no burst
        let end = if let Flight::Hit(at) = flight { at } else { shell.pos };
        if battle.as_deref_mut().is_some_and(|b| b.dome_cut(from, end)) {
            commands.entity(e).despawn();
            continue;
        }
        // P15: a round passing through a vehicle or an obstacle bursts on it (crate::systems::hittable)
        let bursts0 = hulls.as_deref().map_or(0, |h| h.bursts.len());
        let met = crate::systems::hittable::shell_meets(hulls.as_deref_mut(), &cfg, from, &shell, flight);
        let on_hull = hulls.as_deref().is_some_and(|h| h.bursts.len() > bursts0 && h.bursts.last().is_some_and(|b| b.on.is_some()));
        match met {
            // An incendiary throws sparks behind it as it flies (V4c, js projTrail).
            Flight::Flying => {
                if rocket {
                    fx.trail(&cfg.fx, shell.pos, fx::Trail::Rocket, false, false);
                } else if cfg.shell.get(shell.kind).is_some_and(|d| d.fire_k > 0.0) {
                    fx.trail(&cfg.fx, shell.pos, fx::Trail::Shell, false, true);
                }
            }
            Flight::Gone => commands.entity(e).despawn(),
            Flight::Hit(at) => {
                let Some(def) = cfg.shell.get(shell.kind) else {
                    commands.entity(e).despawn();
                    continue;
                };
                // a man struck square takes the round itself, then its burst (B1)
                let mut man = false;
                let mut man_r = cfg.infantry.body_r_m;
                if let (Some(b), Some(i), Ok(t)) = (battle.as_deref_mut(), inf.as_deref_mut(), tanks.single()) {
                    let probe = at + shell.vel.normalize_or_zero() * cfg.infantry.body_r_m;
                    if let Some((s, m)) = i.struck_by_ours(probe, &cfg.infantry).or_else(|| i.struck_by_ours(at, &cfg.infantry)) {
                        man_r = i.squads[s].soldiers.get(m).map_or(man_r, |m| cfg.infantry.figure(m).1);
                        b.strike_man(&cfg.ai, i, s, m, cfg.gun.damage * def.damage_k * shell.dmg_k, t.pos);
                        man = true;
                    }
                }
                // a round on target: the crew's next one comes sooner (B6, the 75 mm's quick reload)
                // rats3: arm hit reload
                if (man || on_hull) && cfg.gun.hit_reload_s > 0.0 {
                    let g = if arm { arms.as_deref_mut().and_then(|a| a.gun.as_mut()) } else { guns.single_mut().ok().map(Mut::into_inner) };
                    if let Some(g) = g {
                        g.reload = g.reload.min(cfg.gun.hit_reload_s);
                    }
                }
                // rats3: arm hit reload end
                // an AP round goes through the man, or the vehicle whose plate it pierces, and flies on at half its
                // damage (B6 and the sheet, the 105's: «l'AP continua dopo il primo bersaglio con metà danno»)
                if def.pierce && cfg.gun.overpen_k > 0.0 && shell.dmg_k >= 1.0 {
                    let d = shell.vel.normalize_or_zero();
                    let range = (at.xz() - shell.origin).length();
                    let body = on_hull
                        .then(|| hulls.as_deref().and_then(|h| h.bursts.last().and_then(|b| b.on).and_then(|id| h.marks.iter().find(|m| m.id == id)).copied()))
                        .flatten()
                        .filter(|mk| crate::systems::hittable::goes_through(mk, def.pen(cfg.gun.pen_mm, range, cfg.gun.ap_falloff_min), shell.vel));
                    let past = if man { Some(man_r * 2.0 + 0.3) } else { body.map(|mk| mk.rad * 2.0 + 0.3) };
                    if let Some(past) = past {
                        shell.pos = at + d * past;
                        shell.dmg_k = cfg.gun.overpen_k;
                        continue;
                    }
                }
                commands.entity(e).despawn();
                let t0 = Instant::now();
                let range = (at.xz() - shell.origin).length();
                // the ground's colour before the crater takes it, for the high explosive's dust ring (V4c)
                let ground = fx::ground_col(&map, at);
                let wet = fx::water_at(&map, at);
                gone.clear();
                let out = explode(&mut map, &cfg.damage, &cfg.gun, def, at, shell.vel, range, &mut gone);
                // The surface it struck flies out of the crater as chips (P6).
                debris.spawn(&cfg.debris, &gone, at, map.voxel_m);
                // Its fireball, smoke and sparks (P6, js/systems/combat.js blastFx); in the water a column of spray
                // instead (js combat.js:95, fxplus.js waterSplash).
                // its charge (production/piano-armi.md C2): the fireball the size of the crater it digs in the ground
                let kg = def.kg(cfg.gun.calibre_mm, cfg.damage.charge_shell_k);
                let ground_r = crate::world::damage::hole_r_m(&cfg.damage, kg, cfg.damage.charge_ground_hp);
                let burst_r = ground_r.max(cfg.gun.blast_m * cfg.fx.blast_min_k);
                if let Some(wl) = wet {
                    fx.water_splash(&cfg.fx, Vec3::new(at.x, wl, at.z), (burst_r / 1.8).clamp(0.4, 2.5));
                } else {
                    fx.blast(&cfg.fx, at, burst_r);
                    // and its round's own: the AP's white flash and sparks, the HE's dust ring (V4c, js impactFx)
                    let round = if rocket {
                        fx::Round::Heat
                    } else if def.pierce {
                        fx::Round::Ap
                    } else if def.fire_k > 0.0 {
                        fx::Round::Fire
                    } else {
                        fx::Round::He
                    };
                    fx.impact(&cfg.fx, at, shell.vel.xz().normalize_or_zero(), round, burst_r, ground);
                }
                // An incendiary sets what burns round it alight (P6, js/fire.js igniteArea).
                if def.fire_k > 0.0 {
                    let (burn, _) = fire::burn_tables(&map);
                    fires.ignite(&map, &burn, &cfg.fire, at, cfg.gun.blast_m * def.fire_k);
                }
                map.world.commit(cfg.world.skip_boxes_per_commit);
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                stats.blasts += 1;
                stats.voxels_gone += out.gone;
                stats.refused += out.refused;
                stats.worst_edit_ms = stats.worst_edit_ms.max(ms);
                blasts.write(Blast { at, radius_m: ground_r, pierce: def.pierce });
                // The blast on the raiders (P5): its charge's reach, fragments and all, and the Colpo's damage on men
                // (production/piano-armi.md C, C2).
                if let (Some(b), Some(i), Ok(t)) = (battle.as_deref_mut(), inf.as_deref_mut(), tanks.single()) {
                    let r = crate::world::damage::men_reach_m(&cfg.damage, kg, def.frag);
                    b.blast(&cfg.ai, i, at, r, cfg.gun.damage * def.damage_k * def.inf_k, t.pos);
                }
            }
        }
    }
}
