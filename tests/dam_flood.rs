//! «Gola e diga» (design/montagna.md M7) in the game's water (src/world/flood.rs): a demolition charge in the niche
//! of the dam's sluice gate opens it, the lake runs down the chute into the gorge and stands over the raiders' camp,
//! and the start stays dry. The generator's own test of it (`flood_pour`) is a reckoning on the ground; this one runs
//! the water the game runs.

use std::path::PathBuf;

use bevy::math::Vec3;
use rustline::{
    config::GameConfig,
    systems::{destruction::Destruction, gunnery},
    world::{
        collapse::Exec,
        modular::{self, ModCfg},
        mountain,
    },
};

const DT: f32 = 1.0 / 30.0;

#[test]
fn the_gate_blown_the_lake_floods_the_camp_and_leaves_the_start_dry() {
    // Arrange: a stage of the dam, its water awake to the world's edits
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config");
    let mut mc: ModCfg = toml::from_str(&std::fs::read_to_string(root.join("config/modules.toml")).expect("modules.toml")).expect("parses");
    mc.force_look = Some("montagna".into());
    mc.mountain.as_mut().expect("the mountain").force_layout = Some(mountain::DAM);
    let seed = 1;
    let (mut map, land) = modular::build(&cfg, &mc, seed, &mut |_| {}).expect("the stage generates");
    let dam = land.dam.clone().expect("a dam on the stage");
    let mut d = Destruction::new(&map, &cfg.collapse, &cfg.storeys, &cfg.physics, &cfg.damage, cfg.gun.damage, 60.0, Exec::Inline)
        .expect("destruction")
        .with_water(&map, &cfg.water)
        .without_wall_clock();
    let vm = map.voxel_m;
    let depth_at = |d: &Destruction, map: &rustline::world::VoxelMap, p: [f32; 2]| {
        let (ix, iz) = ((p[0] / vm) as usize, (p[1] / vm) as usize);
        let ground = f32::from(map.column(ix, iz).0) * vm;
        d.flood.level_at(ix, iz).map_or(0.0, |l| (l - ground).max(0.0))
    };
    // the water over the camp: its depth on the open ground of the camp's tile (the containers and sandbags aside),
    // averaged, metres
    let n = land.land.n;
    let camp_cells: Vec<[f32; 2]> = (-14..14)
        .flat_map(|dz| (-14..14).map(move |dx| [dam.camp[0] + dx as f32, dam.camp[1] + dz as f32]))
        .filter(|p| {
            let (x, z) = (p[0] as usize, p[1] as usize);
            let top = f32::from(map.column(x * 4 + 2, z * 4 + 2).0) * vm;
            (top - land.land.hf[x + n * z]).abs() < 0.6
        })
        .collect();
    let camp_depth = |d: &Destruction, map: &rustline::world::VoxelMap| camp_cells.iter().map(|p| depth_at(d, map, *p)).sum::<f32>() / camp_cells.len().max(1) as f32;
    let start = land.sites.iter().find(|s| s.kind == rustline::world::plot::SiteKind::Start).map(|s| [s.x as f32 + 0.5, s.z as f32 + 0.5]).expect("a start");
    let lake0 = d.flood.volume();
    // Act: the charge in the gate's niche, then the water run for two minutes
    let mut gone = Vec::new();
    let before = mountain::gate_voxels(&map.world, vm, &dam);
    gunnery::blast_crater(&mut map, &cfg.damage, Vec3::from(dam.niche), cfg.charge.kg, &mut gone);
    let after = mountain::gate_voxels(&map.world, vm, &dam);
    println!("carica: {} voxel via, paratoia {before} -> {after}", gone.len());
    // the gate gives way as the game's rule has it (S4)
    assert!(dam.gives_way(before, after), "la carica toglie {} di {before} voxel della paratoia", before - after);
    mountain::open_gate(&mut map.world, vm, &dam);
    let (mut t, mut camp_max, mut start_max, mut first) = (0.0f32, 0.0f32, 0.0f32, None);
    while t < 120.0 {
        d.step(&mut map, DT, cfg.world.skip_boxes_per_commit);
        t += DT;
        let c = camp_depth(&d, &map);
        camp_max = camp_max.max(c);
        start_max = start_max.max(depth_at(&d, &map, start));
        if (t * 30.0).round() as i32 % 300 == 0 {
            println!("t {t:.0} s: campo {c:.2} m");
        }
        if first.is_none() && c >= 0.6 {
            first = Some(t);
        }
    }
    println!("lago {lake0:.0} m3; campo ({} celle): {camp_max:.2} m al massimo, 0,6 m dopo {first:?} s; partenza {start_max:.2} m", camp_cells.len());
    // Assert
    assert!(camp_max >= 0.6, "il campo sotto {camp_max:.2} m d'acqua");
    assert!(start_max < 0.05, "la partenza sotto {start_max:.2} m d'acqua");
}
