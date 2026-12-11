//! The bridges under fire (design/bridge-rules.md P3, P6, P8; src/world/bridges.rs): each kind stands hits by its own
//! toughness, the carriageway follows the road's class, a wooden bridge set alight burns from span to span and a span
//! burnt through comes down, and a fallen span leaves a ford of wreckage in the river that a man and every hull wades.
//!
//! The fire and the destruction step together as in the game (`systems::burn`, then the destruction's step); the
//! analyses run inline and off the wall clock, so the run does not depend on the machine's load.

use std::path::PathBuf;

use bevy::math::{Vec2, Vec3};
use rustline::{
    config::GameConfig,
    systems::{
        destruction::Destruction,
        fire::{Fires, burn_tables},
        pathing::NavGrid,
    },
    world::{
        MapLand, VoxelMap,
        bridges::{Bridge, Kind, Spans, kind_for},
        collapse::{Exec, Zone},
        generate_map_with,
        geography::MapPick,
    },
};

const DT: f32 = 1.0 / 60.0;

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
}

/// The map of a biome, layout, geography and map type (design/terrain-rules.md T2): a slow river across a plain is
/// narrow (wooden bridges), a valley's river wide (concrete ones).
fn map(cfg: &GameConfig, biome: &str, layout: &str, geo: &str, kind: &str, seed: u32) -> (VoxelMap, MapLand) {
    let pick = MapPick { kind: Some(kind.into()), ..MapPick::from_ids(Some(biome), Some(layout), Some(geo), Some("open"), None).expect("pick") };
    generate_map_with(cfg, seed, &pick).expect("the map generates")
}

/// The bridge's own voxels in a zone's box: its kind's tough materials (rubble and ground left out).
fn own(m: &VoxelMap, z: &Zone) -> usize {
    let w = &m.world;
    let mut n = 0;
    for zz in z.lo[2]..z.hi[2] {
        for y in z.lo[1]..z.hi[1] {
            for x in z.lo[0]..z.hi[0] {
                let id = w.get(x, y, zz).0;
                n += usize::from(w.is_built(id) && m.materials.get(id).is_some_and(|d| d.name.contains('*')));
            }
        }
    }
    n
}

/// The spans of a bridge in order from its end `a`, by the distance of their boxes' middles from it.
fn spans(m: &VoxelMap, b: &Bridge) -> Vec<usize> {
    let vm = m.voxel_m;
    let mut s: Vec<(f32, usize)> = m
        .zones
        .iter()
        .enumerate()
        .filter(|(_, z)| z.name == "ponte")
        .map(|(i, z)| {
            let c = Vec2::new((z.lo[0] + z.hi[0]) as f32, (z.lo[2] + z.hi[2]) as f32) * 0.5 * vm;
            (c.distance(Vec2::from(b.a)), i)
        })
        .collect();
    s.sort_by(|p, q| p.0.total_cmp(&q.0));
    s.into_iter().map(|(_, i)| i).collect()
}

#[test]
fn each_kind_of_bridge_stands_hits_by_its_own_toughness() {
    // Arrange: a wooden and a concrete bridge
    let cfg = cfg();
    let b = &cfg.build;
    assert!(b.bridge_tough_wood < b.bridge_tough_conc && b.bridge_tough_conc < b.bridge_tough_steel, "wood gives first, steel last");
    for ((biome, layout, geo, ty, seed), kind, k) in [
        (("desert", "rural", "plateau", "plain_river", 1), Kind::Wood, b.bridge_tough_wood),
        (("forest", "rural", "river", "valley_river", 4), Kind::Conc, b.bridge_tough_conc),
    ] {
        // Act
        let (m, land) = map(&cfg, biome, layout, geo, ty, seed);
        let br = land.bridges.first().expect("a bridge");
        assert_eq!(br.kind, kind);
        // Assert: every built voxel of its spans is a variant of its material, as tough as the kind
        let mut seen = 0;
        for z in m.zones.iter().filter(|z| z.name == "ponte" || z.name == "spalla") {
            for zz in z.lo[2]..z.hi[2] {
                for y in z.lo[1]..z.hi[1] {
                    for x in z.lo[0]..z.hi[0] {
                        let id = m.world.get(x, y, zz).0;
                        let Some(d) = m.materials.get(id).filter(|_| m.world.is_built(id)) else { continue };
                        let Some((base, _)) = d.name.split_once('*') else { continue };
                        let base = m.materials.get(m.materials.id_of(base).expect("the base material")).expect("defined");
                        assert!((d.hp - base.hp * k as f32).abs() < 1e-3, "{}: {} for {} x {k}", d.name, d.hp, base.hp);
                        seen += 1;
                    }
                }
            }
        }
        assert!(seen > 1000, "{biome} {seed}: the bridge's voxels are its kind's ({seen})");
    }
}

#[test]
fn the_carriageway_and_the_kind_follow_the_roads_class() {
    // Arrange: the rule's spans and classes
    let cfg = cfg();
    let (w, s) = (cfg.build.bridge_wood_len as f32, cfg.build.bridge_steel_len as f32);
    // Act, assert: a main road never crosses on wood, a track and a road do
    assert_eq!(kind_for(10.0, 0, w, s), Kind::Wood);
    assert_eq!(kind_for(10.0, 1, w, s), Kind::Wood);
    assert_eq!(kind_for(10.0, 2, w, s), Kind::Conc);
    assert_eq!(kind_for(30.0, 0, w, s), Kind::Conc);
    assert_eq!(kind_for(50.0, 2, w, s), Kind::Steel);
    // the wild's track narrows a wooden bridge, the rural road keeps the road's width
    let (_, wild) = map(&cfg, "desert", "wild", "plateau", "plain_river", 1);
    let (_, rural) = map(&cfg, "desert", "rural", "plateau", "plain_river", 1);
    for (land, class, w) in [(&wild, 0, cfg.build.bridge_w_track_wood), (&rural, 1, cfg.build.bridge_w_wood)] {
        for b in land.bridges.iter().filter(|b| b.kind == Kind::Wood) {
            assert_eq!(b.class, class);
            assert!((b.half_road * 2.0 - w as f32).abs() < 1e-3, "class {class}: a carriageway of {}", b.half_road * 2.0);
        }
    }
    assert!(wild.bridges.iter().chain(&rural.bridges).any(|b| b.kind == Kind::Wood), "a wooden bridge was seen");
}

#[test]
fn a_wooden_bridge_set_alight_burns_from_span_to_span_and_a_burnt_span_comes_down() {
    // Arrange: a wooden bridge of three spans, its first span lit by an incendiary on its deck (seed 11 since the bridges
    // reach past a river crossed askew across the whole carriageway, 2026-12-11; seed 2 since phase 7
    // laid the main road's ramps to the deck from the first: seed 1's middle span stands on taller trestles and does
    // not catch)
    let cfg = cfg();
    let (mut m, land) = map(&cfg, "desert", "rural", "plateau", "plain_river", 11);
    let b = *land.bridges.first().expect("a bridge");
    assert_eq!(b.kind, Kind::Wood);
    let order = spans(&m, &b);
    assert!(order.len() >= 2, "spans: {}", order.len());
    let before: Vec<usize> = order.iter().map(|&i| own(&m, &m.zones[i])).collect();
    let mut watch = Spans::default();
    watch.check(&mut m, 0.0, cfg.build.bridge_rubble as f32);
    let mut d = Destruction::new(&m, &cfg.collapse, &cfg.storeys, &cfg.physics, &cfg.damage, cfg.gun.damage, 60.0, Exec::Inline)
        .expect("destruction")
        .without_wall_clock();
    let mut fires = Fires::new(9);
    let (burn, fuel) = burn_tables(&m);
    let a = Vec2::from(b.a);
    let dir = (Vec2::from(b.b) - a).normalize();
    let at = a + dir * b.module_m * 0.5;
    fires.ignite(&m, &burn, &cfg.fire, Vec3::new(at.x, b.deck_m - 0.1, at.y), 2.5);
    // Act: the fire and the destruction a step each, until the fire is out and the solver quiet (at most 300 s)
    let mut quiet = 0.0;
    let mut fell = 0;
    let mut t = 0.0;
    while d.now() < 300.0 && quiet < 2.0 {
        fires.step(&mut m, &burn, &fuel, &cfg.fire, DT);
        d.step(&mut m, DT, cfg.world.skip_boxes_per_commit);
        t += DT;
        if t >= 1.0 {
            t = 0.0;
            fell += watch.check(&mut m, cfg.build.bridge_down as f32, cfg.build.bridge_rubble as f32);
        }
        quiet = if d.busy() || !fires.list.is_empty() { 0.0 } else { quiet + DT };
    }
    let after: Vec<usize> = order.iter().map(|&i| own(&m, &m.zones[i])).collect();
    println!("bruciati {}, campate {before:?} -> {after:?}, cadute {fell}, {:?}", fires.burnt_out, d.stats);
    // Assert: the fire burnt the first span and passed to the next, and a span burnt through came down
    assert!(fires.burnt_out > 0, "the wood burnt");
    let burnt = |k: usize| (after[k] as f32) < 0.9 * before[k] as f32;
    assert!(burnt(0) && burnt(1), "the fire went from the first span to the second: {before:?} -> {after:?}");
    assert!(fell > 0, "a span burnt through came down: {before:?} -> {after:?}");
}

#[test]
fn a_fallen_span_leaves_a_ford_of_wreckage_a_man_and_every_hull_wades() {
    // Arrange: a concrete bridge, its spans counted, then its middle span blown out whole
    let cfg = cfg();
    let (mut m, land) = map(&cfg, "forest", "rural", "river", "valley_river", 4);
    let b = *land.bridges.first().expect("a bridge");
    let mut watch = Spans::default();
    watch.check(&mut m, 0.0, cfg.build.bridge_rubble as f32);
    let vm = m.voxel_m;
    let mid = Vec2::from(b.mid());
    let (mx, mz) = ((mid.x / vm) as i32, (mid.y / vm) as i32);
    let z = m.zones.iter().filter(|z| z.name == "ponte").find(|z| (z.lo[0]..z.hi[0]).contains(&mx) && (z.lo[2]..z.hi[2]).contains(&mz)).cloned().expect("the middle span");
    for zz in z.lo[2]..z.hi[2] {
        for y in z.lo[1]..z.hi[1] {
            for x in z.lo[0]..z.hi[0] {
                if m.world.is_built(m.world.get(x, y, zz).0) {
                    m.world.set(x, y, zz, 0, 0).expect("in the world");
                }
            }
        }
    }
    m.world.commit(cfg.world.skip_boxes_per_commit);
    // the water under it, before the rubble
    let grid0 = NavGrid::from_map(&m, &cfg.pathing);
    let deep0 = grid0.water[grid0.idx_of(grid0.cell_at(mid).expect("on the map"))];
    // Act: the spans checked as the game checks them
    let fell = watch.check(&mut m, cfg.build.bridge_down as f32, cfg.build.bridge_rubble as f32);
    m.world.commit(cfg.world.skip_boxes_per_commit);
    // Assert: the span is down, and across its place the water stands no deeper than the rubble's depth
    assert_eq!(fell, 1, "the middle span is down");
    let grid = NavGrid::from_map(&m, &cfg.pathing);
    let u = Vec2::new(-(b.b[1] - b.a[1]), b.b[0] - b.a[0]).normalize();
    // across the middle of the span blown out (the bridge's own middle is a joint when it has an even count of spans)
    let at = Vec2::new((z.lo[0] + z.hi[0]) as f32 / 2.0 * vm, (z.lo[2] + z.hi[2]) as f32 / 2.0 * vm);
    let mut wet = 0;
    for k in -6..=6 {
        let q = at + u * (k as f32 * 0.5);
        let i = grid.idx_of(grid.cell_at(q).expect("on the map"));
        assert!(grid.water[i] <= cfg.build.bridge_rubble as f32 + 0.3, "{} m of water over the rubble at {q} (was {deep0})", grid.water[i]);
        wet += usize::from(grid.water[i] > 0.0);
    }
    assert!(wet > 0 && deep0 > cfg.build.bridge_rubble as f32 + 0.3, "the river ran deep there ({deep0} m) and the rubble lies under its water");
    // every hull wades it: the MBT's ford is the shallowest
    let content = rustline::content::data::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    for h in rustline::world::quality::hulls(&cfg, &content) {
        assert!(h.swims || (cfg.build.bridge_rubble as f32) < h.deep_m, "{} does not wade {} m", h.id, cfg.build.bridge_rubble);
    }
}

