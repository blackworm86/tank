//! The water that runs into a crater on a real map (P6, src/world/flood.rs): a hole dug in the bank of the map's
//! water, deeper than the water, fills up to the water's surface within a few seconds; above it the hole stays dry. The
//! water keeps its volume and sloshes as the JS's (js/water.js, damping 0.985 a step), so it comes to rest later.

use std::path::PathBuf;

use rustline::{
    config::GameConfig,
    systems::destruction::Destruction,
    world::{collapse::Exec, generate_map},
};

const DT: f32 = 1.0 / 60.0;

#[test]
fn a_crater_dug_in_the_bank_fills_with_water_up_to_its_surface() {
    // Arrange: the map, and a dry column of the bank beside a water column, a little away from the map's edge.
    let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config");
    let mut map = generate_map(&cfg, 1955).expect("the map generates");
    let mut d = Destruction::new(&map, &cfg.collapse, &cfg.storeys, &cfg.physics, &cfg.damage, cfg.gun.damage, 60.0, Exec::Inline)
        .expect("destruction")
        .with_water(&map, &cfg.water);
    let [nx, _, nz] = map.world.dims();
    let bank = (16..nz - 16)
        .flat_map(|z| (16..nx - 16).map(move |x| (x, z)))
        .find(|&(x, z)| {
            let (g, top) = map.column(x, z);
            let (gw, topw) = map.column(x + 1, z);
            g == top && topw >= gw + 2 && top <= topw + 8
        })
        .expect("a bank on the map");
    let (x, z) = (bank.0 as i32, bank.1 as i32);
    let surface = i32::from(map.column(bank.0 + 1, bank.1).1); // one over the water's top voxel
    let floor = surface - 8;
    // Act: a 2 m crater from 2 m under the water's surface up to the open air, its far side on the water.
    let top = i32::from(map.column(bank.0, bank.1).1) + 2;
    map.world.fill_box([x - 7, floor, z - 4], [x + 1, top, z + 4], 0).expect("the crater");
    for _ in 0..(5.0 / DT) as usize {
        d.step(&mut map, DT, cfg.world.skip_boxes_per_commit);
    }
    // Assert: water to the surface, and dry above it.
    let water = map.ids.water;
    for y in floor..surface {
        assert_eq!(map.world.get(x - 6, y, z).0, water, "voxel y {y} of the crater (surface {surface})");
    }
    assert_eq!(map.world.get(x - 6, surface, z).0, 0, "nothing over the surface");
    let mut t = 5.0;
    while d.flood.busy() && t < 30.0 {
        d.step(&mut map, DT, cfg.world.skip_boxes_per_commit);
        t += DT;
    }
    assert!(!d.flood.busy(), "the water came to rest within 30 s ({} voxels)", d.flood.filled);
    println!("riva {bank:?}: {} voxel d'acqua entrati", d.flood.filled);
}
