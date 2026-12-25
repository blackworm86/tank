//! The hulls that fly or walk leave no tread marks (the coordinator, 2026-12-24: «Un mezzo che vola non le lascia: né
//! il nostro, né quello dei Ratti, né quando frena o arretra … il mech: due strisce di cingoli dietro due gambe sono
//! sbagliate allo stesso modo»; src/systems/treads.rs, `[treads] unmarked_hulls`). The modular tank keeps its wheels'
//! marks, the Horde's hulls their treads. The shipped values; a small flat map of dirt.

use std::path::PathBuf;

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    config::GameConfig,
    content::data::{Content, load},
    horde::{Fleet, Veh, VehDef, drive::Drive},
    systems::{
        hittable::Hittable,
        hull::HullPick,
        tank::Tank,
        treads::{Treads, treads_step},
    },
    world::{
        VoxelMap,
        brickmap::VoxelWorld,
        damage::DamageProps,
        materials::{GroundIds, MaterialTable},
    },
};

const DT: f32 = 1.0 / 30.0;
const GROUND: f32 = 4.0;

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
        d: Drive { id: 4, pos: at, heading: 0.0, rad: def.rad, ..Default::default() },
        y: GROUND,
        vy: GROUND,
        pitch: 0.0,
        roll: 0.0,
        turret_yaw: 0.0,
        hit: Hittable::new(4, &def.id, def.tracked(), def.hp, def.rad, 2.8),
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
        notice: 100.0,
        notice_rate: 0.0,
        notice_t: 0.0,
    }
}

/// Our tank on hull `hull` at x 20 and a vehicle of `kind` at x 70 both drive 8 m along +z, forward then back;
/// whether a tread mark lies beside each one's line (our tank's, the vehicle's).
fn marks_after_a_drive(hull: &str, kind: &str) -> (bool, bool) {
    // Arrange
    let (cfg, c) = shipped();
    let m = map(&cfg);
    let def = VehDef::from_content(&c, kind).expect("the kind in data/");
    let mut fleet = Fleet::default();
    (fleet.defs, fleet.vehs) = (vec![def.clone()], vec![veh(&def, Vec2::new(70.0, 30.0))]);
    let mut tank = Tank::spawn(&cfg.tank, &m, m.side_m()).expect("the tank on the map");
    (tank.pos, tank.y, tank.heading) = (Vec2::new(20.0, 30.0), GROUND, 0.0);
    let half = cfg.treads.half_gauge_m;
    let mut w = World::new();
    w.insert_resource(m);
    w.insert_resource(fleet);
    w.insert_resource(HullPick(hull.to_string()));
    w.insert_resource(cfg);
    w.insert_resource(Time::<Virtual>::default());
    w.init_resource::<Treads>();
    let tank = w.spawn(tank).id();
    // Act: 8 m forward, then 4 m back, at 3 m/s
    let step = 3.0 * DT;
    for i in 0..((12.0 / step) as usize) {
        let dz = if (i as f32) * step < 8.0 { step } else { -step };
        w.resource_mut::<Time<Virtual>>().advance_by(std::time::Duration::from_secs_f32(DT));
        w.get_mut::<Tank>(tank).unwrap().pos.y += dz;
        w.resource_mut::<Fleet>().vehs[0].d.pos.y += dz;
        w.run_system_once(treads_step).unwrap();
    }
    // Assert (by the caller): the ground beside each line, halfway along
    let treads = w.resource::<Treads>();
    let marked = |x: f32| treads.at(Vec2::new(x + half, 34.0)).expect("on the map")[0] > 0.0;
    (marked(20.0), marked(70.0))
}

/// The hovertank flies: neither ours nor the Rats' lays a mark, forward or backing; the Horde's scrap tank does.
#[test]
fn the_hovertank_ours_or_the_rats_leaves_no_treads_the_hordes_tank_does() {
    let (ours, rats) = marks_after_a_drive("hovertank", "ratti_hovertank");
    assert!(!ours, "our hovertank left treads");
    assert!(!rats, "the Rats' hovertank left treads");
    let (_, horde) = marks_after_a_drive("hovertank", "r_tank");
    assert!(horde, "the Horde's scrap tank left no treads");
}

/// The mech walks: no treads behind its legs; the modular tank keeps its wheels' marks, the MBT its treads.
#[test]
fn the_mech_leaves_no_treads_the_modular_tank_and_the_mbt_do() {
    assert!(!marks_after_a_drive("mech", "r_tank").0, "the mech left treads");
    assert!(marks_after_a_drive("carro_modulare", "r_tank").0, "the modular tank left no marks");
    assert!(marks_after_a_drive("mbt", "r_tank").0, "the MBT left no treads");
}
