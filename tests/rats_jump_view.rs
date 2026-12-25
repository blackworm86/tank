//! The Rats' mech drawn in its jump (the coordinator, 2026-12-25, from the mech session's measures in play:
//! production/qa/evidence/mech-nuovo/passi/muro/note.txt): between two fixed steps the drawing puts a Horde hull
//! between its last two poses (src/horde/view.rs `sync`, `Fleet::prev`), in its jump too, so at 144 frames a second
//! its body flies on every frame, never still for a frame and then 0.3-0.9 m at once. The same in the sandbox before
//! F5, where the Horde's drive (which keeps the poses) is still but the Rats' modules fly the jump.
//! The shipped values; a small flat voxel map; the game's own systems in a real app's fixed step at 60 a second.

use std::{path::PathBuf, time::Duration};

use bevy::{prelude::*, time::TimeUpdateStrategy};
use rustline::{
    config::GameConfig,
    content::data::{Content, load},
    horde::{
        Fleet, Veh, VehDef,
        drive::Drive,
        drive_all, drive_rules,
        fire::Volley,
        rats::modules,
        view::{VehBox, sync},
    },
    systems::{
        combat::Battle,
        hittable::Hittable,
        hulldown::TankCrest,
        infantry::{Infantry, Side, Soldier, Squad},
        mech::{Jump, JumpPhase, MechRules},
        mission::{Mission, Outcome},
        pathing::NavGrid,
        sandbox::{Sandbox, enemies_act},
        tank::Tank,
    },
    world::{
        VoxelMap,
        brickmap::VoxelWorld,
        damage::DamageProps,
        materials::{GroundIds, MaterialTable},
    },
};

const GROUND: f32 = 4.0;
/// The display's frames a second the jerks showed at.
const FPS: f64 = 144.0;
/// The mech's id.
const ID: u32 = 4;

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
}

/// 96 m square of flat dirt 4 m deep.
fn map(cfg: &GameConfig) -> VoxelMap {
    let materials = MaterialTable::new(&cfg.material).unwrap();
    let ids = GroundIds::resolve(&materials).unwrap();
    let vm = cfg.world.voxel_m;
    let n = (96.0 / vm) as i32;
    let mut world = VoxelWorld::new([n as usize, 64, n as usize], 60_000).unwrap();
    world.set_kinds(materials.kinds(ids.water));
    for z in 0..n {
        for x in 0..n {
            for y in 0..(GROUND / vm) as i32 {
                world.set(x, y, z, ids.dirt, 0).unwrap();
            }
        }
    }
    world.commit(0);
    world.flush_skip();
    world.take_changed();
    let props = DamageProps::new(&materials);
    VoxelMap { world, voxel_m: vm, materials, ids, props, zones: Vec::new(), missing: Vec::new(), seed: 0, gen_ms: 0.0 }
}

fn veh(def: &VehDef, at: Vec2) -> Veh {
    Veh {
        kind: 0,
        d: Drive { id: ID, pos: at, heading: 0.0, rad: def.rad, ..Default::default() },
        y: GROUND,
        vy: GROUND,
        pitch: 0.0,
        roll: 0.0,
        turret_yaw: 0.0,
        hit: Hittable::new(ID, &def.id, def.tracked(), def.hp, def.rad, 2.8),
        tier: 2,
        band: None,
        wps: vec![at],
        wp_i: 0,
        alert: None,
        dest: None,
        path_t: -9.0,
        think: 0.0,
        cool: 9.0,
        foe: None,
        unloaded: false,
        hd_t: -99.0,
        hd_go: false,
        crest_at: None,
        title: None,
        last_foe: None,
        alert_t: 0.0,
        notice: 0.0,
        notice_rate: 0.0,
        notice_t: 0.0,
    }
}

/// An app at `FPS` frames a second, its fixed step at the game's rate: the Horde's drive as the game runs it (still in
/// the sandbox till F5), then the Rats' modules; the drawing each frame. A Rats mech at (48, 30) jumping 30 m ahead;
/// with `still`, in the sandbox before F5.
fn app(still: bool) -> App {
    let (cfg, c) = shipped();
    let m = map(&cfg);
    let nav = NavGrid::from_map(&m, &cfg.pathing);
    let def = VehDef::from_content(&c, "ratti_mech").expect("the Rats' mech in data/");
    let at = Vec2::new(48.0, 30.0);
    let mech = veh(&def, at);
    let mut fleet = Fleet::default();
    (fleet.defs, fleet.vehs, fleet.rules) = (vec![def], vec![mech], Some(drive_rules(&c)));
    let r = MechRules::from_content(&c, "mech").expect("hull.mech");
    let jump = Jump::start(&r, &m, at, GROUND, at + Vec2::new(0.0, 30.0), 0.0);
    fleet.kit.start_jump(ID, jump);
    let mut tank = Tank::spawn(&cfg.tank, &m, m.side_m()).expect("the tank on the map");
    (tank.pos, tank.y, tank.speed, tank.heading) = (Vec2::new(48.0, 90.0), GROUND, 0.0, 0.0);
    let squads = vec![Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(5.0, 5.0), GROUND, 0.0, cfg.infantry.hp)])];
    let mut a = App::new();
    a.add_plugins(bevy::time::TimePlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / FPS)))
        .insert_resource(Time::<Fixed>::from_hz(f64::from(cfg.sim.fixed_hz)))
        .insert_resource(fleet)
        .insert_resource(Infantry { squads, nav, selected: None, links: Default::default() })
        .insert_resource(Battle::new(&cfg.combat, 3))
        .insert_resource(Mission { exit: Vec2::ZERO, exit_r: 1.0, patrol: Vec2::ZERO, outcome: Outcome::Playing, t: 0.0, vehicles: Vec::new() })
        .insert_resource(c)
        .insert_resource(Volley::default())
        .init_resource::<TankCrest>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(FixedUpdate, (drive_all.run_if(enemies_act), modules).chain())
        .add_systems(Update, sync);
    if still {
        a.insert_resource(Sandbox::new(cfg.clone()));
    }
    a.insert_resource(m).insert_resource(cfg);
    a.world_mut().spawn(tank);
    a
}

/// Frame by frame through the jump's flight: how far its drawn body moved in each frame, metres.
fn flight_steps(mut a: App) -> Vec<f32> {
    let mut last: Option<Vec3> = None;
    let mut steps = Vec::new();
    for _ in 0..(FPS * 4.0) as usize {
        a.update();
        let flying = a.world().resource::<Fleet>().kit.jump_of(ID).is_some_and(|j| j.phase == JumpPhase::Flight);
        let drawn = {
            let w = a.world_mut();
            let mut q = w.query::<(&VehBox, &Transform)>();
            q.iter(w).find(|(b, _)| b.0 == ID).map(|(_, t)| t.translation)
        };
        match (flying, drawn) {
            (true, Some(p)) => {
                if let Some(l) = last {
                    steps.push(p.distance(l));
                }
                last = Some(p);
            }
            _ => last = None,
        }
    }
    steps
}

/// The frames at each end of the flight left out of the check: leaving the crouch and reaching the landing the body
/// is drawn from where it stood for a fixed step (the jump's own pause there), not a jerk.
const ENDS: usize = 4;

/// The steps' check: some, none still and none more than twice the mean step.
fn smooth(steps: &[f32], what: &str) {
    assert!(steps.len() > 30, "{what}: {} frames of flight drawn", steps.len());
    let mid = &steps[ENDS..steps.len() - ENDS];
    let mean = mid.iter().sum::<f32>() / mid.len() as f32;
    let still = mid.iter().filter(|&&s| s < mean * 0.25).count();
    let leaps = mid.iter().filter(|&&s| s > mean * 2.0).count();
    assert!(
        still == 0 && leaps == 0,
        "{what}: of {} frames, {still} with the body still and {leaps} with it leaping (mean step {mean:.3} m, first steps {:?})",
        mid.len(),
        &mid[..mid.len().min(24)]
    );
}

#[test]
fn in_play_the_rats_mechs_body_flies_its_jump_on_every_frame_at_144_a_second() {
    // Arrange: the game, its enemies acting
    let a = app(false);

    // Act
    let steps = flight_steps(a);

    // Assert
    smooth(&steps, "in play");
}

#[test]
fn in_the_sandbox_before_f5_the_rats_mechs_body_flies_its_jump_on_every_frame_too() {
    // Arrange: the sandbox, its enemies still (the Horde's drive does not run; the Rats' modules fly the jump)
    let a = app(true);

    // Act
    let steps = flight_steps(a);

    // Assert
    smooth(&steps, "in the sandbox before F5");
}
