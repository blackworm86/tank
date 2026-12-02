//! The storeys of the generated buildings (design/collapse-progressive.md, step 1 of section 10): every building with
//! slabs has its storeys, the tower's columns are its pillars, and every storey of every building stands at rest under
//! the lever rule as it stands under the JS statics (no regression). Step 2: the storey check in the analysis holds
//! every intact building, and the tower cut gives way in full (section 3.2 by hand). Real map, fixed seed.

use std::path::PathBuf;

use rustline::{
    config::GameConfig,
    systems::destruction::{Cut, cut},
    world::{
        VoxelMap,
        collapse::{Analysis, Zones, analyse, copy_zone},
        generate_map,
        statics::StaticsParams,
        storeys::{self, Block, BlockEnd, BlockRules, Crush, StoreyKind},
        structures::BuiltIds,
    },
};

const SEEDS: [u32; 3] = [1955, 3_610_694_171, 7];

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

fn params(cfg: &GameConfig, map: &VoxelMap) -> StaticsParams {
    StaticsParams::new(&map.materials, &cfg.collapse.statics_rules(), map.voxel_m).with_storeys(&cfg.storeys)
}

/// The zones of `map` with C0 recorded on the intact map, as `Destruction::new` sets them up.
fn zones(map: &VoxelMap, p: &StaticsParams) -> Zones {
    let [nx, _, nz] = map.world.dims();
    let mut zs = Zones::new(nx, nz);
    for z in &map.zones {
        zs.add(z.clone()).expect("the zone fits");
    }
    zs.record_c0(&map.world, p);
    zs
}

/// The analysis of the tower after `band` (metres above its base) is taken out of `xz` (metres from its corner; all of
/// the footprint for `None`).
fn tower_cut(band: [f32; 2], xz: Option<[f32; 4]>) -> (GameConfig, Analysis) {
    let cfg = shipped_config();
    let mut map = generate_map(&cfg, SEEDS[0]).expect("the map generates");
    let p = params(&cfg, &map);
    let zs = zones(&map, &p);
    let ti = map.zones.iter().position(|z| z.name == TOWER).expect("the tower");
    cut(&mut map, &Cut { zone: TOWER.into(), band_m: band, xz_m: xz }).expect("the cut");
    let a = analyse(&copy_zone(&map.world, &zs, ti), &p, &cfg.collapse.recipe());
    (cfg, a)
}

const TOWER: &str = "torre 12 piani";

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

#[test]
fn the_storey_check_holds_every_intact_building() {
    let cfg = shipped_config();
    for seed in SEEDS {
        let map = generate_map(&cfg, seed).expect("the map generates");
        let p = params(&cfg, &map);
        let zs = zones(&map, &p);
        for (i, z) in map.zones.iter().enumerate() {
            let a = analyse(&copy_zone(&map.world, &zs, i), &p, &cfg.collapse.recipe());
            assert!(a.storeys.is_empty(), "seed {seed}, {}: intact it stands, {:?}", z.name, a.storeys);
        }
    }
}

#[test]
fn the_tower_with_its_south_row_cut_gives_way_in_full_leaning_south() {
    // Arrange, act: the cut of the --collapse run, the ground storey's south row of pillars (section 3.2 by hand).
    let (cfg, a) = tower_cut([0.5, 3.0], Some([0.0, 0.0, 10.0, 2.5]));
    // Assert: the middle row takes the whole load with the dynamic factor and crushes, the north row after it.
    let f = a.storeys.first().expect("a storey gives way");
    assert_eq!((f.k, f.kind), (0, StoreyKind::Full), "{:?}", a.storeys);
    // The load's centre lies half a pillar step from the two rows left, in a half side of half the tower: a = 0.4.
    let c = &cfg.structures;
    let want = (c.pillar_step_m / 2.0) / (c.tower_size_m / 2.0);
    assert!((f.a - want).abs() < 0.05, "asymmetry {} vs {want}", f.a);
    assert!(f.dir[1] < -0.99, "towards the cut (low z): {:?}", f.dir);
    eprintln!("torre tagliata a sud: {:?}", a.storeys);
}

#[test]
fn the_tower_with_every_ground_pillar_cut_gives_way_in_full_straight_down() {
    let (_, a) = tower_cut([0.5, 3.0], None);
    let f = a.storeys.first().expect("a storey gives way");
    assert_eq!((f.k, f.kind, f.a), (0, StoreyKind::Full, 0.0), "{:?}", a.storeys);
    assert_eq!(a.storeys.len(), 1, "only the ground storey: {:?}", a.storeys);
}

/// The tower's block after `band` / `xz` is cut, run to its end at the fixed step (section 4.5 by the model).
fn tower_block(band: [f32; 2], xz: Option<[f32; 4]>) -> (GameConfig, Block) {
    let cfg = shipped_config();
    let map = generate_map(&cfg, SEEDS[0]).expect("the map generates");
    let p = params(&cfg, &map);
    let tower = map.zones.iter().find(|z| z.name == TOWER).expect("the tower").clone();
    let st = storeys::read(&map.world, &tower, &p);
    let bs = storeys::block_storeys(&st, &tower, map.voxel_m, cfg.physics.kg_per_weight, &cfg.storeys);
    let (_, a) = tower_cut(band, xz);
    let f = a.storeys.first().copied().expect("a storey gives way");
    let foot = [(tower.hi[0] - tower.lo[0]) as f32 * map.voxel_m, (tower.hi[2] - tower.lo[2]) as f32 * map.voxel_m];
    let rules = BlockRules::new(&cfg.storeys, cfg.physics.gravity, cfg.physics.kg_per_weight);
    let mut b = Block::new(&bs, &f, foot, map.voxel_m, rules);
    b.run(1.0 / 60.0, 30.0);
    (cfg, b)
}

#[test]
fn the_tower_cut_at_the_south_row_crushes_storey_by_storey_as_section_4_5_says() {
    // Arrange, act
    let (cfg, b) = tower_block([0.5, 3.0], Some([0.0, 0.0, 10.0, 2.5]));
    let total = (cfg.structures.tower_floors - 1) as usize;
    let ups = b.crushed.iter().filter(|c| c.2 == Crush::Up).count();
    let free = (2.0 * b.y / cfg.physics.gravity).sqrt();
    eprintln!(
        "torre: fine {:?} a {:.2} s, discesa {:.1} m ({:.2} volte la caduta libera), {ups} piani su {total} schiacciati verso l'alto, theta {:.2} gradi, {:?}",
        b.end, b.t, b.y, b.t / free, b.theta_max.to_degrees(), b.crushed
    );
    // Assert: the cut storey first, downwards; then the block's storeys upwards from the bottom, none skipped.
    assert_eq!(b.crushed[0].1, 0, "the cut storey first: {:?}", b.crushed);
    for (i, c) in b.crushed.iter().skip(1).enumerate() {
        assert_eq!((c.1, c.2), (i + 1, Crush::Up), "in order: {:?}", b.crushed);
    }
    // With crush_energy_k tuned at step 8 (0.15): every storey but the top one crushed, and the block reaches the
    // ground with the top intact (section 4.5 point 3); with the proposed 0.2 it stopped with 2 storeys intact.
    assert_eq!(b.end, Some(BlockEnd::Ground));
    assert_eq!(ups, 10, "10 storeys of 11 crushed, the top one intact");
    // The first stroke by hand (section 4.3): 12 storeys of 346.8 t over s = 2.5 - 0.53 m against the cut storey's
    // 2/3 of C0: v^2 = 2 g s - 2 E / m' = 47.3 - 9.8 = 37.5 (crush_energy_k 0.15), so 2 s / v = 0.644 s.
    assert!((b.crushed[0].0 - 0.644).abs() < 0.01, "the first stroke: {}", b.crushed[0].0);
    // Section 4.5 estimates 2.3 s and 1.2 times free fall; tuned, 2.43 s and 1.28 times (real demolitions 1.2-1.6).
    assert!((2.0..2.8).contains(&b.t), "about 2.3-2.6 s: {}", b.t);
    assert!((1.0..2.5).contains(&(b.t / free)), "slower than free fall, within section 8: {}", b.t / free);
    let deg = b.theta_max.to_degrees();
    assert!((2.0..=4.0).contains(&deg), "leans about 3 degrees: {deg}");
}

#[test]
fn the_tower_with_every_ground_pillar_cut_falls_straight() {
    let (_, b) = tower_block([0.5, 3.0], None);
    assert_eq!(b.theta_max, 0.0, "no asymmetry, no lean");
    assert!(b.crushed.len() >= 2 && b.crushed[0].1 == 0, "{:?}", b.crushed);
    assert!(matches!(b.end, Some(BlockEnd::Rest | BlockEnd::Ground)));
}
