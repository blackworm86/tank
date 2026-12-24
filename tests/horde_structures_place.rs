//! The Horde's structures on the map (design/ia-generale.md §3.1 and §4; their models by hand,
//! src/presentation/horde_structures_view.rs): the base's mast, the relay's antenna, the cage, the raiders' tents and
//! the building site's scaffold stand clear of each other and of every building, rest on the ground, and the site
//! keeps its slab, walls and blocks as voxels (they are cover). Every look whose stages have the Horde's outposts, on
//! several seeds, with a base (its mast and cage) and with none (the relay's antenna and the building site).

use std::path::PathBuf;

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    config::GameConfig,
    content::data::load,
    horde::{
        Fleet, Spawn,
        command::{RADIO_TITLE, is_radio, radio_spot},
        spawn_asked,
    },
    systems::{infantry::Infantry, pathing::NavGrid},
    world::{
        MapLand, VoxelMap,
        modular::{self, ModCfg},
        plot::{Prop, PropKind},
    },
};

/// The looks whose stages have outposts, and the seeds tried on each.
const LOOKS: [&str; 3] = ["verde", "deserto", "montagna"];
const SEEDS: std::ops::RangeInclusive<u32> = 1..=6;
/// How far a piece may stand over or under the ground under it, metres (the coordinator, 2026-12-23).
const SEAT_M: f32 = 0.05;
/// How far in from a footprint's edge the ground is read, metres: inside the levelled cells, off their soft edge.
const INSET_M: f32 = 0.3;
/// The pieces, in the order [`pieces_met`] counts them.
const KINDS: [PropKind; 5] = [PropKind::HordeMast, PropKind::HordeRelay, PropKind::HordeCage, PropKind::HordeTent, PropKind::HordeScaffold];

fn is_horde(k: PropKind) -> bool {
    KINDS.contains(&k)
}

/// A piece's footprint on the ground, metres: (lowest x, lowest z, highest x, highest z), its model's body turned by
/// its yaw (a quarter turn or a half one).
fn rect(p: &Prop) -> [f32; 4] {
    let quarter = (p.yaw / std::f64::consts::FRAC_PI_2).round().rem_euclid(2.0) == 1.0;
    let (sx, sz) = if quarter { (p.size[2], p.size[0]) } else { (p.size[0], p.size[2]) };
    let (cx, cz) = (p.at[0] as f32, p.at[2] as f32);
    [cx - sx as f32 / 2.0, cz - sz as f32 / 2.0, cx + sx as f32 / 2.0, cz + sz as f32 / 2.0]
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The stages: each look and seed with a base (its mast and its cage) and with none (the relay's antenna, the
/// building site and the cage by the camps), handed to `f` one at a time and dropped after it: the 36 held together by
/// each of the five tests at once ran GitHub's machine out of memory («memory allocation of 536870912 bytes failed»).
fn each_stage(mut f: impl FnMut(String, VoxelMap, MapLand)) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let shipped: ModCfg = toml::from_str(&std::fs::read_to_string(root.join("config/modules.toml")).expect("modules.toml")).expect("parses");
    for look in LOOKS {
        let plain = ModCfg { force_look: Some(look.into()), ..shipped.clone() };
        let based = ModCfg { horde_base: true, prison: true, ..plain.clone() };
        let open = ModCfg { relay: true, site: true, prison: true, ..plain.clone() };
        for seed in SEEDS {
            for (tag, c) in [("base", &based), ("ponte e cantiere", &open)] {
                let (map, land) = modular::build(&cfg, c, seed, &mut |_| {}).expect("the stage generates");
                f(format!("{look}, seed {seed}, {tag}"), map, land);
            }
        }
    }
}

/// Adds to `seen` how many of each piece a stage has, in [`KINDS`]' order.
fn pieces_met(land: &MapLand, seen: &mut [usize; 5]) {
    for p in &land.props {
        if let Some(k) = KINDS.iter().position(|&q| q == p.kind) {
            seen[k] += 1;
        }
    }
}

/// No structure of the Horde's stands on another, on a building or on a tree, nor on anything of voxels but the
/// ground (a container, a wall, a rock): what it covers is its own.
#[test]
fn no_structure_of_the_hordes_stands_on_another_or_on_a_building() {
    // Arrange
    let mut seen = [0; 5];
    each_stage(|name, map, land| {
        pieces_met(&land, &mut seen);
        let pieces: Vec<&Prop> = land.props.iter().filter(|p| is_horde(p.kind)).collect();
        for (k, a) in pieces.iter().enumerate() {
            // Act
            let ra = rect(a);

            // Assert: clear of the other pieces, the buildings and the trees
            for b in &pieces[k + 1..] {
                assert!(!overlap(ra, rect(b)), "{name}: {:?} at {:?} overlaps {:?} at {:?}", a.kind, a.at, b.kind, b.at);
            }
            for b in &land.buildings {
                let rb = [b.x0 as f32, b.z0 as f32, (b.x0 + b.w) as f32, (b.z0 + b.d) as f32];
                assert!(!overlap(ra, rb), "{name}: {:?} at {:?} overlaps a building at ({}, {}) {} by {}", a.kind, a.at, b.x0, b.z0, b.w, b.d);
            }
            for t in &land.trees {
                let c = [t[0] as f32 + 0.5, t[1] as f32 + 0.5];
                assert!(!(ra[0]..ra[2]).contains(&c[0]) || !(ra[1]..ra[3]).contains(&c[1]), "{name}: a tree at {t:?} in {:?} at {:?}", a.kind, a.at);
            }
            // nothing of voxels stands in its footprint (the site's slab and walls are its own)
            if a.kind != PropKind::HordeScaffold {
                let y = a.at[1] as f32;
                let mut z = ra[1] + INSET_M;
                while z < ra[3] - INSET_M {
                    let mut x = ra[0] + INSET_M;
                    while x < ra[2] - INSET_M {
                        let top = map.height_at(x, z);
                        assert!(top <= y + 0.3, "{name}: {:?} at {:?}: something of voxels {:.2} m over its foot at ({x:.1}, {z:.1})", a.kind, a.at, top - y);
                        x += map.voxel_m;
                    }
                    z += map.voxel_m;
                }
            }
        }
    });
    assert!(seen.iter().all(|&n| n > 0), "pieces met (mast, antenna, cage, tent, scaffold): {seen:?}");
}

/// The building site keeps its slab, its two walls half raised and its blocks as voxels, under its scaffold.
#[test]
fn the_building_sites_slab_and_walls_are_voxels() {
    let mut sites = 0;
    each_stage(|name, map, land| {
        for s in land.props.iter().filter(|p| p.kind == PropKind::HordeScaffold) {
            sites += 1;
            // Arrange: the site's 8 by 6 m, its slab's top where the scaffold stands
            let (x0, z0) = (s.at[0] as f32 - 4.0, s.at[2] as f32 - 3.0);
            let slab = s.at[1] as f32;
            let (mut cols, mut on_slab, mut walls) = (0, 0, 0);
            // Act
            let mut z = z0 + map.voxel_m / 2.0;
            while z < z0 + 6.0 {
                let mut x = x0 + map.voxel_m / 2.0;
                while x < x0 + 8.0 {
                    let top = map.height_at(x, z);
                    cols += 1;
                    on_slab += usize::from(top >= slab - 0.01);
                    walls += usize::from(top >= slab + 1.0);
                    x += map.voxel_m;
                }
                z += map.voxel_m;
            }
            // Assert: the slab whole, the walls (the long one 5 m by 0.5 m and more) and the blocks
            assert!(on_slab * 100 >= cols * 95, "{name}: the site at ({x0}, {z0}): {on_slab} of {cols} columns up to its slab at {slab:.2}");
            assert!(walls >= 60, "{name}: the site at ({x0}, {z0}): {walls} columns a metre over its slab, its walls missing");
        }
    });
    assert!(sites > 0, "no building site on any stage");
}

/// Each piece rests on the ground: under its footprint's four corners the ground (the slab, under the scaffold) is
/// within [`SEAT_M`] of where its model's foot stands.
#[test]
fn every_structure_of_the_hordes_rests_on_the_ground() {
    let mut pieces = 0;
    each_stage(|name, map, land| {
        for p in land.props.iter().filter(|p| is_horde(p.kind)) {
            pieces += 1;
            // Arrange: the four corners; the scaffold's on its slab, clear of the walls along its -x and -z sides
            let r = rect(p);
            let corners = if p.kind == PropKind::HordeScaffold {
                let (x0, z0) = (r[0], r[1]);
                [(x0 + 0.8, z0 + 0.8), (x0 + 7.8, z0 + 0.8), (x0 + 0.8, z0 + 5.8), (x0 + 7.8, z0 + 5.8)]
            } else {
                [(r[0] + INSET_M, r[1] + INSET_M), (r[2] - INSET_M, r[1] + INSET_M), (r[0] + INSET_M, r[3] - INSET_M), (r[2] - INSET_M, r[3] - INSET_M)]
            };
            let y = p.at[1] as f32;
            for (x, z) in corners {
                // Act
                let g = map.ground_at(x, z).expect("on the map").ground_m;
                // Assert
                assert!((g - y).abs() <= SEAT_M, "{name}: {:?} at {:?} stands {:.2} m off the ground at ({x:.1}, {z:.1})", p.kind, p.at, y - g);
            }
        }
    });
    assert!(pieces > 0, "no structure of the Horde's on any stage");
}

/// How far a depot of the Horde's comes in play from its point of the map, metres: a vehicle 3.2 m round set down
/// within 2 m of it (src/campaign/sector.rs, `[unit.depot] radius_m`).
const DEPOT_REACH_M: f32 = 5.2;
/// The depot's model's half sides on the ground, metres (models/orda_deposito.glb, along its x and its z).
const DEPOT_HALF: [f32; 2] = [3.1, 1.9];

/// No structure of the Horde's stands where a depot will come in play: within [`DEPOT_REACH_M`] of its point, and a
/// metre more.
#[test]
fn no_structure_of_the_hordes_stands_where_a_depot_comes_in_play() {
    let mut depots = 0;
    each_stage(|name, _, land| {
        for d in &land.depots {
            depots += 1;
            for p in land.props.iter().filter(|p| is_horde(p.kind)) {
                // Act: the footprint's nearest point to the depot's
                let r = rect(p);
                let (nx, nz) = (d[0].clamp(r[0], r[2]), d[1].clamp(r[1], r[3]));
                // Assert
                assert!((d[0] - nx).hypot(d[1] - nz) >= DEPOT_REACH_M + 1.0, "{name}: {:?} at {:?} by the depot at {d:?}", p.kind, p.at);
            }
        }
    });
    assert!(depots > 0, "no depot on any stage");
}

/// The radio post's and the depot's models' half sides on the ground, metres (models/orda_posto_radio.glb,
/// orda_deposito.glb: along the vehicle's x and its heading).
const POST_HALF: [f32; 2] = [1.9, 2.6];

/// The radio post and the depots come in play as the game sets them down (src/horde/command.rs and
/// src/campaign/sector.rs: a vehicle of kind `depot`, the radio post on the spot the map keeps by its camp, else at
/// its camp's middle, a depot at its point of the map, through [`spawn_asked`]), after a few other vehicles or none
/// (each draws the fleet's dice): none stands on a structure of the Horde's men walk through (the cage, a tent, the
/// site's scaffold; the masts stop a vehicle's spot), each rests on the ground under its model's corners within
/// [`SEAT_M`] (the radio post on the spot its camp keeps; where it keeps none, the post set down as before is only
/// kept off those structures and counted; a depot is only counted, its walled yard narrower than the 2 m the game may
/// set it down from its point plus its model's 3.6 m corners, a matter of the rule that sets it down,
/// src/campaign/sector.rs), and the radio post on its spot stands 5 to 8 m from its camp's middle with the way out
/// from it open: 16 m of it with no structure of the Horde's, its first 8 m with nothing over 2 m above its foot (the
/// tank reaches it and hits it).
#[test]
fn the_radio_post_and_the_depots_come_in_play_clear_of_the_hordes_structures_and_on_the_ground() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = load(&root.join("data")).expect("data/ loads").0;
    let (mut posts, mut yard_off, mut unkept) = (0, 0, 0);
    each_stage(|name, map, land| {
        let nav = NavGrid::from_map(&map, &cfg.pathing);
        let mut w = World::new();
        w.insert_resource(content.clone());
        w.insert_resource(map);
        w.insert_resource(Infantry { squads: Vec::new(), nav, selected: None, links: Default::default() });
        let cell = |c: [i32; 2]| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5);
        let camp = land.made.base.or(land.made.relay).map(cell);
        let post = camp.map(|at| radio_spot(&land.made, at));
        // (a camp with no spot kept for it sets the post down as before, out from its middle: only kept off the Horde's
        // structures there, and counted)
        let kept = post.zip(camp).is_some_and(|(p, c)| p != c);
        unkept += usize::from(camp.is_some() && !kept);
        let walked: Vec<&Prop> = land.props.iter().filter(|p| matches!(p.kind, PropKind::HordeCage | PropKind::HordeTent | PropKind::HordeScaffold)).collect();
        for others in 0..4 {
            // Arrange: a few vehicles first, far off, then the radio post and the depots as the game asks for them
            let mut fleet = Fleet::default();
            for _ in 0..others {
                fleet.ask(Spawn { kind: "bike".into(), at: Vec2::new(30.0, 30.0), spread: 6.0, tier: 1, band: None, wps: Vec::new(), alert: None, hp_k: 1.0, title: None });
            }
            if let Some(at) = post {
                fleet.ask(Spawn { kind: "depot".into(), at, spread: 0.0, tier: 1, band: None, wps: vec![at], alert: None, hp_k: 1.0, title: Some(RADIO_TITLE.into()) });
            }
            for d in &land.depots {
                let at = Vec2::from(*d);
                fleet.ask(Spawn { kind: "depot".into(), at, spread: 4.0, tier: 1, band: None, wps: vec![at], alert: None, hp_k: 1.0, title: Some("DEPOSITO".into()) });
            }
            w.insert_resource(fleet);

            // Act
            w.run_system_once(spawn_asked).expect("the spawn runs");

            // Assert
            let fleet = w.resource::<Fleet>();
            let map = w.resource::<VoxelMap>();
            for v in fleet.vehs.iter().filter(|v| fleet.defs.get(v.kind).is_some_and(|d| d.id == "depot")) {
                posts += 1;
                let what = if is_radio(v.title.as_deref()) { "the radio post" } else { "a depot" };
                let half = if is_radio(v.title.as_deref()) { POST_HALF } else { DEPOT_HALF };
                for p in &walked {
                    let r = rect(p);
                    let (nx, nz) = (v.d.pos.x.clamp(r[0], r[2]), v.d.pos.y.clamp(r[1], r[3]));
                    assert!((v.d.pos.x - nx).hypot(v.d.pos.y - nz) >= v.d.rad, "{name}, {others} before: {what} at {} on {:?} at {:?}", v.d.pos, p.kind, p.at);
                }
                if let (true, true, Some(camp)) = (is_radio(v.title.as_deref()), kept, camp) {
                    let d = v.d.pos.distance(camp);
                    assert!((5.0..=8.0).contains(&d), "{name}, {others} before: the radio post {d:.1} m from its camp");
                    let out = (v.d.pos - camp).normalize();
                    for k in 4..=16 {
                        let q = v.d.pos + out * k as f32;
                        let top = map.height_at(q.x, q.y);
                        assert!(k > 8 || top <= v.y + 2.0, "{name}, {others} before: the way out from the radio post at {} shut {k} m out at {q}, {:.1} m high", v.d.pos, top - v.y);
                        for p in land.props.iter().filter(|p| is_horde(p.kind)) {
                            let r = rect(p);
                            assert!(!((r[0]..r[2]).contains(&q.x) && (r[1]..r[3]).contains(&q.y)), "{name}, {others} before: {:?} {k} m out from the radio post", p.kind);
                        }
                    }
                }
                let held = is_radio(v.title.as_deref()) && kept;
                let (s, c) = v.d.heading.sin_cos();
                for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let (lx, lz) = (a * half[0], b * half[1]);
                    let (x, z) = (v.d.pos.x + lx * c + lz * s, v.d.pos.y - lx * s + lz * c);
                    let g = map.ground_at(x, z).expect("on the map").ground_m;
                    if !held {
                        yard_off += usize::from((v.y - g).abs() > SEAT_M);
                        continue;
                    }
                    assert!((v.y - g).abs() <= SEAT_M, "{name}, {others} before: {what} at {} stands {:.2} m off the ground at ({x:.1}, {z:.1})", v.d.pos, v.y - g);
                }
            }
        }
    });
    assert!(posts > 0, "no radio post nor depot came in play");
    println!("radio posts and depots set down: {posts}; corners off the ground of depots and unkept radio posts: {yard_off}; stages whose camp kept no spot: {unkept}");
}
