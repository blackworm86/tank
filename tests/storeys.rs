//! The storeys of the generated buildings (design/collapse-progressive.md, step 1 of section 10): every building with
//! slabs has its storeys, the tower's columns are its pillars, and every storey of every building stands at rest under
//! the lever rule as it stands under the JS statics (no regression). Real map, fixed seed.

use std::path::PathBuf;

use rustline::{
    config::GameConfig,
    world::{VoxelMap, generate_map, statics::StaticsParams, storeys, structures::BuiltIds},
};

const SEEDS: [u32; 3] = [1955, 3_610_694_171, 7];

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

fn params(cfg: &GameConfig, map: &VoxelMap) -> StaticsParams {
    StaticsParams::new(&map.materials, &cfg.collapse.statics_rules(), map.voxel_m)
}

#[test]
fn the_tower_has_twelve_storeys_borne_by_its_pillars() {
    let cfg = shipped_config();
    let map = generate_map(&cfg, SEEDS[0]).expect("the map generates");
    let p = params(&cfg, &map);
    let tower = map.zones.iter().find(|z| z.name == "torre 12 piani").expect("the tower");
    let s = storeys::read(&map.world, tower, &p);
    let c = &cfg.structures;
    assert_eq!(s.len(), c.tower_floors as usize);
    // The weakest layer is the window band, where only the pillars stand: (n + 1)² pillars of pillar_m² each.
    let n = ((c.tower_size_m - c.pillar_m) / c.pillar_step_m).round() as usize + 1;
    let side = (c.pillar_m / map.voxel_m).round();
    let conc = BuiltIds::resolve(&map.materials).expect("the built materials").conc;
    let c0 = (n * n) as f32 * side * side * p.load[conc as usize] * p.load_k;
    for st in &s {
        assert_eq!(st.sections.len(), n * n, "storey {}: one section a pillar", st.k);
        assert!((st.c0 - c0).abs() < 1e-2 * c0, "storey {}: C0 {} vs {c0}", st.k, st.c0);
    }
    // The ground storey bears the whole tower above its window band, the top one its own storey and the roof.
    assert!(s.windows(2).all(|w| w[0].w > w[1].w), "the weight falls storey by storey");
    // Section 3.2: intact, the ground storey works at about 0.48.
    let u = s[0].lever_util();
    eprintln!("torre: C0 {c0}, peso sul piano terra {}, utilizzo con la leva {u:.3}", s[0].w);
    assert!((0.3..0.7).contains(&u), "the ground storey's pillars at about half their load: {u}");
}

#[test]
fn every_storey_of_every_building_stands_at_rest_under_the_lever_rule() {
    let cfg = shipped_config();
    for seed in SEEDS {
        let map = generate_map(&cfg, seed).expect("the map generates");
        let p = params(&cfg, &map);
        let mut with = 0;
        for z in &map.zones {
            let s = storeys::read(&map.world, z, &p);
            if z.slabs.len() >= 2 {
                with += 1;
                assert_eq!(s.len(), z.slabs.len() - 1, "{}: a storey a slab but the roof", z.name);
            } else {
                assert!(s.is_empty(), "{}: no slabs, no storeys", z.name);
            }
            for st in &s {
                assert!(st.c0 > 0.0, "seed {seed}, {} storey {}: it has columns", z.name, st.k);
                let u = st.lever_util();
                assert!(u <= 1.0, "seed {seed}, {} storey {}: stands at rest, utilisation {u}", z.name, st.k);
            }
        }
        assert!(with >= 2, "seed {seed}: the tower, the house and the box buildings have storeys ({with})");
        let water = map.zones.iter().find(|z| z.name == "torre dell'acqua").expect("the water tower");
        assert!(water.slabs.is_empty(), "the water tower has no storeys");
    }
}
