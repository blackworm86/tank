//! A house's elements on the sandbox's map (production/piano-correzioni-collaudo.md A3): a wall stretch cut through
//! at its foot gives way in the analysis, and what gave way comes off as loose parts (the pieces that fall). And the
//! houses stand on the ground, not on a levelled mound up to the generator's sea level. Fixed seed.

use std::path::PathBuf;

use rustline::{
    config::GameConfig,
    content::data::load,
    world::{
        collapse::{Zones, analyse, copy_zone},
        gis::{GisPack, generate},
        statics::StaticsParams,
    },
};

/// The config with data/ as the game loads it.
fn shipped() -> GameConfig {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join("config/game.toml")).unwrap().replace("\r\n", "\n");
    let (c, _) = load(&root.join("data")).expect("data/ loads");
    GameConfig::from_toml_str(&text, "game.toml", &c).expect("the config with data/")
}

fn sandbox() -> GisPack {
    GisPack::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("maps/sandbox")).expect("the sandbox's pack")
}

#[test]
fn a_masonry_wall_cut_at_its_foot_gives_way_and_comes_off_as_loose_parts() {
    // Arrange: the sandbox's map, its zones with their bills measured intact
    let cfg = shipped();
    let (mut map, _) = generate(&cfg, &sandbox(), 7, &mut |_| {}).expect("the map is made");
    let p = StaticsParams::new(&map.materials, &cfg.collapse.statics_rules(), map.voxel_m).with_storeys(&cfg.storeys);
    let [nx, _, nz] = map.world.dims();
    let mut zs = Zones::new(nx, nz);
    for z in &map.zones {
        zs.add(z.clone()).expect("the zone fits");
    }
    zs.record_c0(&map.world, &p);
    let (i, plan) = map
        .zones
        .iter()
        .enumerate()
        .find_map(|(i, z)| z.plan.as_ref().filter(|pl| !pl.frame && pl.fl >= 2 && pl.w >= 8).map(|pl| (i, pl.as_ref().clone())))
        .expect("a masonry house of two storeys");

    // Act: the foot of its front wall (z low) taken out three cells wide, through the wall, half a storey high
    let [ox, _, oz] = plan.org;
    let f = plan.f;
    let x0 = ox + plan.off + f;
    let (y0, y1) = (plan.gy, plan.gy + plan.sh / 2);
    let (z0, z1) = (oz + plan.off - 1, oz + plan.off + plan.t + 1);
    map.world.fill_box([x0, y0, z0], [x0 + 3 * f, y1, z1], 0).expect("the cut");
    let a = analyse(&copy_zone(&map.world, &zs, i), &p, &cfg.collapse.recipe());

    // Assert
    let off: u32 = a.components.iter().map(|c| c.count).sum();
    eprintln!("fail {:?} components {} voxels {off}", a.elem_fail, a.components.len());
    assert!(!a.elem_fail.is_empty(), "an element gives way");
    assert!(off > 0, "and comes off: {:?}", a.elem_fail);

    // Act again: what came off taken out of the world, the zone checked again
    for c in &a.components {
        for &v in &c.voxels {
            let w = a.world_of(v);
            map.world.fill_box(w.to_array(), (w + 1).to_array(), 0).expect("the piece goes");
        }
    }
    let b = analyse(&copy_zone(&map.world, &zs, i), &p, &cfg.collapse.recipe());
    let np = rustline::world::elements::Reader::new(&plan).pil.len();
    let kinds: Vec<_> = b.elem_fail.iter().map(|&e| plan.kind(e, np)).collect();
    eprintln!("then {kinds:?}");
    // Assert: both stretches (the cut one and the one above it) went in the first check: nothing is left failing
    assert!(kinds.is_empty(), "nothing left failing once the pieces are off: {kinds:?}");
}

#[test]
fn every_house_owns_the_columns_of_its_footprint() {
    // Arrange, act: the sandbox's map and its zones
    let cfg = shipped();
    let (map, _) = generate(&cfg, &sandbox(), 7, &mut |_| {}).expect("the map is made");
    let [nx, _, nz] = map.world.dims();
    let mut zs = Zones::new(nx, nz);
    for z in &map.zones {
        zs.add(z.clone()).expect("the zone fits");
    }
    // Assert: a house's walls stand in columns the house owns (a column another zone owns holds them up as ground)
    for (i, z) in map.zones.iter().enumerate() {
        let Some(pl) = z.plan.as_deref() else { continue };
        let (mut other, mut all) = (0, 0);
        for cz in 0..pl.d {
            for cx in 0..pl.w {
                if !pl.fp[(cx + pl.w * cz) as usize] {
                    continue;
                }
                for k in 0..pl.f {
                    let (x, zz) = (pl.org[0] + pl.off + cx * pl.f + k, pl.org[2] + pl.off + cz * pl.f + k);
                    all += 1;
                    if zs.at(x, zz) != Some(i) {
                        other += 1;
                        eprintln!("«{}» column ({x}, {zz}) belongs to {:?}", z.name, zs.at(x, zz).map(|o| map.zones[o].name.clone()));
                    }
                }
            }
        }
        assert_eq!(other, 0, "«{}»: {other} of {all} columns owned by another zone", z.name);
    }
}

#[test]
fn the_sandboxs_houses_stand_on_the_ground_not_on_a_mound() {
    // Arrange, act: the sandbox's map
    let cfg = shipped();
    let pack = sandbox();
    let (map, _) = generate(&cfg, &pack, 7, &mut |_| {}).expect("the map is made");

    // Assert: each house's ground floor at most a metre and a half over the ground four metres round it
    for b in &pack.vectors.buildings {
        let [w, n, e, s] = b.bbox.map(|v| v as f32);
        let round = [(w - 4.0, n - 4.0), (e + 4.0, s + 4.0), (w - 4.0, s + 4.0), (e + 4.0, n - 4.0)].iter().map(|&(x, z)| map.height_at(x, z)).fold(f32::MAX, f32::min);
        let zone = map.zones.iter().find(|z| {
            let c = [((w + e) * 0.5 / map.voxel_m) as i32, ((n + s) * 0.5 / map.voxel_m) as i32];
            z.plan.is_some() && (z.lo[0]..z.hi[0]).contains(&c[0]) && (z.lo[2]..z.hi[2]).contains(&c[1])
        });
        let Some(z) = zone else { continue };
        let floor = z.base as f32 * map.voxel_m;
        assert!(floor - round <= 1.5, "«{}» stands {:.1} m over the ground round it", b.kind, floor - round);
    }
}
