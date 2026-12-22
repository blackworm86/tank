//! The gentle ground drawn as slopes joins its columns without a wall's piece where it steps by a voxel or less
//! (the director, 2026-12-22: «i voxel si raccordino con più precisione»; src/presentation/ramps.rs).

use std::{collections::HashMap, path::PathBuf};

use bevy::math::{Vec2, Vec3};
use rustline::{
    config::GameConfig,
    presentation::ramps::{RampField, SeamCause, seams},
    world::{
        brickmap::{VoxelKind, VoxelWorld},
        modular::{self, ModCfg},
    },
};

/// A voxel's side, metres, and the ramps' reach, columns (config/game.toml `[world] voxel_m`, `[render]
/// ramp_reach_cols`).
const VOXEL_M: f32 = 0.25;
const REACH: f32 = 4.0;
/// Natural ground and a built block, material ids.
const GROUND: u8 = 1;
const BUILT: u8 = 2;

/// A world of columns: `tops[z][x]` voxels of natural ground (negative: that many of built blocks).
fn world_of(tops: &[Vec<i32>]) -> VoxelWorld {
    let (d, w) = (tops.len(), tops[0].len());
    let mut world = VoxelWorld::new([w, 32, d], 4096).expect("the voxels");
    let mut kinds = [VoxelKind::Natural; 256];
    kinds[BUILT as usize] = VoxelKind::Built;
    world.set_kinds(kinds);
    for (z, row) in tops.iter().enumerate() {
        for (x, &t) in row.iter().enumerate() {
            let (n, m) = if t < 0 { (-t, BUILT) } else { (t, GROUND) };
            for y in 0..n {
                world.set(x as i32, y, z as i32, m, 0).expect("in the world");
            }
        }
    }
    world.commit(0);
    world
}

/// Grids of tops from a rule on (x, z).
fn grid(w: usize, d: usize, top: impl Fn(i32, i32) -> i32) -> Vec<Vec<i32>> {
    (0..d).map(|z| (0..w).map(|x| top(x as i32, z as i32)).collect()).collect()
}

/// Every gentle edge's two sides sampled along it, a hair apart: (point on the -side, point on the +side), metres.
fn gentle_edges(tops: &[Vec<i32>]) -> Vec<(Vec2, Vec2)> {
    let (d, w) = (tops.len() as i32, tops[0].len() as i32);
    let eps = VOXEL_M * 1e-3;
    let mut out = Vec::new();
    for z in 1..d - 1 {
        for x in 1..w - 1 {
            let t = tops[z as usize][x as usize];
            for (nx, nz) in [(x + 1, z), (x, z + 1)] {
                if nx >= w - 1 || nz >= d - 1 {
                    continue;
                }
                let n = tops[nz as usize][nx as usize];
                if t < 0 || n < 0 || (t - n).abs() > 1 {
                    continue;
                }
                // along the side, a hair inside its two ends (an end on the dot reads the next row)
                for k in [0.001, 0.25, 0.5, 0.75, 0.999] {
                    let (a, b) = if nx > x {
                        let e = Vec2::new(nx as f32, z as f32 + k) * VOXEL_M;
                        (e - Vec2::new(eps, 0.0), e + Vec2::new(eps, 0.0))
                    } else {
                        let e = Vec2::new(x as f32 + k, nz as f32) * VOXEL_M;
                        (e - Vec2::new(0.0, eps), e + Vec2::new(0.0, eps))
                    };
                    out.push((a, b));
                }
            }
        }
    }
    out
}

/// The gentle edges where the drawn surface is not one: (point, height on one side, on the other), metres.
fn breaks(f: &RampField, tops: &[Vec<i32>]) -> Vec<(Vec2, f32, f32)> {
    let top_m = |p: Vec2| tops[(p.y / VOXEL_M) as usize][(p.x / VOXEL_M) as usize] as f32 * VOXEL_M;
    gentle_edges(tops)
        .into_iter()
        .filter_map(|(a, b)| {
            let (sa, sb) = (f.surface_m(a).unwrap_or(top_m(a)), f.surface_m(b).unwrap_or(top_m(b)));
            ((sa - sb).abs() > VOXEL_M * 0.01).then_some((a, sa, sb))
        })
        .collect()
}

/// Every place on a wall's top edge where the drawn ground stands under its column's top: (column x, z, how far under,
/// voxels). A natural column over a side two voxels or more down keeps its top along that side (the director,
/// 2026-12-22: «Bordo dritto»), whatever the gentle ground behind it does.
fn crooked_rims(world: &VoxelWorld, f: &RampField, voxel_m: f32) -> Vec<(i32, i32, f32)> {
    let [nx, _, nz] = world.dims();
    let (nx, nz) = (nx as i32, nz as i32);
    let top = |x: i32, z: i32| (x >= 0 && z >= 0 && x < nx && z < nz).then(|| world.heights()[(x + nx * z) as usize] as i32);
    let eps = 1e-3;
    let mut out = Vec::new();
    for z in 0..nz {
        for x in 0..nx {
            let Some(h) = top(x, z) else { continue };
            if h == 0 || world.kind(world.get(x, h - 1, z).0) != VoxelKind::Natural {
                continue;
            }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if top(x + dx, z + dz).is_none_or(|q| h - q < 2) {
                    continue;
                }
                // a hair inside the column, along the side
                for k in [0.001f32, 0.5, 0.999] {
                    let (ox, oz) = if dx != 0 { (dx as f32 * (0.5 - eps), k - 0.5) } else { (k - 0.5, dz as f32 * (0.5 - eps)) };
                    let p = Vec2::new(x as f32 + 0.5 + ox, z as f32 + 0.5 + oz) * voxel_m;
                    let under = h as f32 - f.surface_m(p).unwrap_or(h as f32 * voxel_m) / voxel_m;
                    if under > 0.01 {
                        out.push((x, z, under));
                        break;
                    }
                }
            }
        }
    }
    out
}

/// The seams that are not the steps a straight rim leaves where gentle ground meets it, and the rim steps taller than a
/// voxel.
fn bad_seams(s: &[rustline::presentation::ramps::Seam]) -> Vec<rustline::presentation::ramps::Seam> {
    s.iter().filter(|s| s.cause != SeamCause::RimStep || s.gap > 1.0 + 1e-3).copied().collect()
}

#[test]
fn a_wall_keeps_a_straight_rim_where_a_gentle_slope_meets_it() {
    // Arrange: a terrace stepping down a voxel along its rim (12, then 11), its far end over a sunken road two voxels
    // down (built), over a row of level ground at 8; beyond it a slope across both axes ending on that row in a wall,
    // and on level ground at 4 in another
    let tops = grid(24, 24, |x, z| match (x, z) {
        (20.., 0..6) => -9,
        (_, 0..6) => if x < 10 { 12 } else { 11 },
        (_, 6..8) => 8,
        (_, 8..20) => 30 - (x + z) / 2,
        _ => 4,
    });
    let world = world_of(&tops);
    // Act
    let f = RampField::of(&world, VOXEL_M, REACH);
    let s = seams(&world, 0, 0, 24, 24, REACH);
    // Assert: every wall's rim at its column's top; where gentle ground meets a rim, a step of a voxel at most
    let r = crooked_rims(&world, &f, VOXEL_M);
    assert!(r.is_empty(), "{} crooked rims, the first {:?}", r.len(), r.first());
    let bad = bad_seams(&s);
    assert!(bad.is_empty(), "{} seams, the first {:?}", bad.len(), bad.first());
}

#[test]
fn a_slope_across_both_axes_is_drawn_as_one_surface() {
    // Arrange: a slope falling a voxel every two columns along x and along z (the scree, the dunes, the banks drawn
    // across the grid)
    let tops = grid(24, 24, |x, z| 28 - (x + z) / 2);
    let world = world_of(&tops);
    // Act
    let f = RampField::of(&world, VOXEL_M, REACH);
    let s = seams(&world, 0, 0, 24, 24, REACH);
    // Assert: no seam, no gap along any gentle edge
    assert!(s.is_empty(), "{} seams, the first {:?}", s.len(), s.first());
    let b = breaks(&f, &tops);
    assert!(b.is_empty(), "{} breaks, the first {:?}", b.len(), b.first());
}

#[test]
fn a_gentle_step_beside_a_bank_joins_its_columns_and_the_bank_stays_a_wall() {
    // Arrange: level ground at 10 stepping down to 9 along x; a bank of 13 in the corner where the step meets it
    let tops = grid(24, 24, |x, z| if x >= 10 && z >= 12 { 13 } else if x >= 12 { 9 } else { 10 });
    let world = world_of(&tops);
    // Act
    let f = RampField::of(&world, VOXEL_M, REACH);
    let s = seams(&world, 0, 0, 24, 24, REACH);
    // Assert: the gentle step joins; the bank's foot is still a wall (its top drawn at its top)
    assert!(s.is_empty(), "{} seams, the first {:?}", s.len(), s.first());
    let b = breaks(&f, &tops);
    assert!(b.is_empty(), "{} breaks, the first {:?}", b.len(), b.first());
    let on_bank = f.surface_m(Vec2::new(16.5, 18.5) * VOXEL_M).unwrap();
    assert!((on_bank - 13.0 * VOXEL_M).abs() < 1e-4, "the bank's top {on_bank}");
}

#[test]
fn a_group_that_goes_round_a_bank_three_voxels_deep_keeps_the_bank_straight() {
    // Arrange: the desert's dune of seed 3 (column 415, 136): the corner's four columns 37, 38, 39, 40 are joined round
    // three gentle sides while the fourth, 37 against 40, is a bank
    let rows: [[i32; 6]; 5] = [[35, 35, 35, 36, 36, 36], [37, 37, 37, 38, 38, 38], [40, 40, 40, 39, 39, 39], [42, 42, 42, 41, 41, 41], [43, 43, 43, 42, 42, 42]];
    let tops: Vec<Vec<i32>> = (0..16).map(|z| (0..16).map(|x| rows[(z as usize * 5 / 16).min(4)][(x as usize * 6 / 16).min(5)] - 20).collect()).collect();
    let world = world_of(&tops);
    // Act
    let f = RampField::of(&world, VOXEL_M, REACH);
    let s = seams(&world, 0, 0, 16, 16, REACH);
    // Assert: the bank's rim straight, the gentle sides joined but where they meet it, by a voxel at most
    let bad = bad_seams(&s);
    assert!(bad.is_empty(), "{} seams, the first {:?}", bad.len(), bad.first());
    let r = crooked_rims(&world, &f, VOXEL_M);
    assert!(r.is_empty(), "{} crooked rims, the first {:?}", r.len(), r.first());
}

#[test]
fn the_light_runs_on_across_the_columns_of_a_gentle_hill() {
    // Arrange: a round hill, a voxel lower every three columns out from its middle
    let tops = grid(40, 40, |x, z| 20 - ((((x - 20) * (x - 20) + (z - 20) * (z - 20)) as f32).sqrt() / 3.0) as i32);
    let world = world_of(&tops);
    let f = RampField::of(&world, VOXEL_M, REACH);
    // Act: the drawn normal on either side of every gentle edge
    let worst = gentle_edges(&tops)
        .into_iter()
        .map(|(a, b)| (a, f.normal_at(a).angle_between(f.normal_at(b)).to_degrees()))
        .fold((Vec2::ZERO, 0.0f32), |m, x| if x.1 > m.1 { x } else { m });
    // Assert: no jump in the light from one column to the next
    assert!(worst.1 < 1.0, "the normal jumps {:.1} degrees at {:?}", worst.1, worst.0);
}

#[test]
fn the_drawn_ground_never_rises_over_its_column_nor_sinks_past_the_deepest_cut() {
    // Arrange: the hill, the slope and the bank together
    for tops in [grid(24, 24, |x, z| 28 - (x + z) / 2), grid(24, 24, |x, z| if x >= 10 && z >= 12 { 13 } else if x >= 12 { 9 } else { 10 })] {
        let world = world_of(&tops);
        let f = RampField::of(&world, VOXEL_M, REACH);
        // Act and assert: nine points in each column
        for (z, row) in tops.iter().enumerate() {
            for (x, &t) in row.iter().enumerate() {
                for (i, j) in [(0.01, 0.01), (0.5, 0.01), (0.99, 0.01), (0.01, 0.5), (0.5, 0.5), (0.99, 0.5), (0.01, 0.99), (0.5, 0.99), (0.99, 0.99)] {
                    let p = Vec2::new(x as f32 + i, z as f32 + j) * VOXEL_M;
                    let s = f.surface_m(p).unwrap_or(t as f32 * VOXEL_M) / VOXEL_M;
                    assert!(s <= t as f32 + 1e-4 && s >= t as f32 - rustline::presentation::ramps::MAX_DROP as f32 - 1e-4, "column {x},{z} top {t}: drawn at {s}");
                }
            }
        }
    }
}

#[test]
fn a_crater_redone_in_its_box_is_the_field_made_whole() {
    // Arrange: level ground, then a crater dug in it as a blast does (the level corners round it round off toward its
    // rim, so what changes reaches past the crater)
    let mut tops = grid(48, 48, |_, _| 12);
    let mut world = world_of(&tops);
    let mut f = RampField::of(&world, VOXEL_M, REACH);
    for z in 20..26 {
        for x in 22..27 {
            let depth = 3 - ((x - 24i32).abs().max((z - 23i32).abs()));
            for y in (tops[z as usize][x as usize] - depth.max(0))..tops[z as usize][x as usize] {
                world.set(x, y, z, 0, 0).expect("in the world");
            }
            tops[z as usize][x as usize] -= depth.max(0);
        }
    }
    world.commit(0);
    // Act: the columns round the changed ones redone as the world's view redoes them after a blast
    let m = rustline::presentation::ramps::redo_margin(REACH);
    let (x0, z0, x1, z1) = (22 - m, 20 - m, 27 + m, 26 + m);
    let t = rustline::presentation::ramps::texels(&world, x0, z0, x1, z1, REACH);
    f.write_box(bevy::math::UVec2::new(x0 as u32, z0 as u32), bevy::math::UVec2::new((x1 - x0) as u32, (z1 - z0) as u32), &t);
    let whole = RampField::of(&world, VOXEL_M, REACH);
    // Assert: the same texels as the field made from scratch, and the crater's rim joined
    let diff = f.texels.iter().zip(&whole.texels).position(|(a, b)| a != b);
    assert_eq!(diff, None, "first texel that differs");
    assert!(breaks(&whole, &tops).is_empty());
    let _ = Vec3::ZERO;
}


/// A stage of modules of look `look` from seed `seed`, with the game's values.
fn stage(look: &str, seed: u32) -> (GameConfig, rustline::world::VoxelMap) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let mut mc: ModCfg = modular::load_cfg(&root.join("config/modules.toml")).expect("modules.toml");
    mc.force_look = Some(look.into());
    let (map, _) = modular::build(&cfg, &mc, seed, &mut |_| {}).expect("the stage");
    (cfg, map)
}

/// No seam between gentle columns on two stages of a look but a rim's step of a voxel at most, and every wall's rim
/// straight (the director, 2026-12-22: no wall's piece where the ground should bend gently; «Bordo dritto»).
fn stages_join(look: &str) {
    for seed in [3, 77] {
        // Arrange
        let (cfg, map) = stage(look, seed);
        let [nx, _, nz] = map.world.dims();
        // Act
        let s = seams(&map.world, 0, 0, nx as i32, nz as i32, cfg.render.ramp_reach_cols);
        let f = RampField::of(&map.world, map.voxel_m, cfg.render.ramp_reach_cols);
        // Assert
        let bad = bad_seams(&s);
        assert!(bad.is_empty(), "{look} seed {seed}: {} seams, the first {:?}", bad.len(), bad.first());
        let r = crooked_rims(&map.world, &f, map.voxel_m);
        assert!(r.is_empty(), "{look} seed {seed}: {} crooked rims, the first {:?}", r.len(), r.first());
    }
}

#[test]
fn every_gentle_side_of_the_green_stages_joins() {
    stages_join("verde");
}

#[test]
fn every_gentle_side_of_the_desert_stages_joins() {
    stages_join("deserto");
}

#[test]
fn every_gentle_side_of_the_flooded_stages_joins() {
    stages_join("allagato");
}

#[test]
fn every_gentle_side_of_the_mountain_stages_joins() {
    stages_join("montagna");
}

#[test]
fn a_blast_on_a_real_slope_leaves_its_crater_joined_and_the_field_redone() {
    // Arrange: a green stage, the first gentle slope well inside it
    let (cfg, mut map) = stage("verde", 3);
    let reach = cfg.render.ramp_reach_cols;
    let [nx, _, nz] = map.world.dims();
    let mut f = RampField::of(&map.world, map.voxel_m, reach);
    let at = (200..nz as i32 - 200)
        .flat_map(|z| (200..nx as i32 - 200).map(move |x| (x, z)))
        .find(|&(x, z)| f.drop_m(Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * map.voxel_m) > 0.3 * map.voxel_m)
        .expect("a slope");
    // Act: the blast, the world committed, the columns round the changed cells redone as the world's view does
    let vm = map.voxel_m;
    let c = Vec3::new(at.0 as f32 + 0.5, map.world.heights()[at.0 as usize + nx * at.1 as usize] as f32, at.1 as f32 + 0.5);
    let m = &mut map;
    let gone = rustline::world::damage::charge_sphere(&mut m.world, &m.props, &cfg.damage, c, 4.0, vm, &mut Vec::new()).gone;
    m.world.commit(cfg.world.skip_boxes_per_commit);
    let r = rustline::presentation::ramps::redo_margin(reach) + 8;
    let (x0, z0, x1, z1) = (at.0 - r - 8, at.1 - r - 8, at.0 + r + 8, at.1 + r + 8);
    let t = rustline::presentation::ramps::texels(&map.world, x0, z0, x1, z1, reach);
    f.write_box(bevy::math::UVec2::new(x0 as u32, z0 as u32), bevy::math::UVec2::new((x1 - x0) as u32, (z1 - z0) as u32), &t);
    // Assert: a crater, its gentle sides joined, the field as if made whole
    assert!(gone > 100, "the blast took {gone} voxels");
    let s = seams(&map.world, x0, z0, x1, z1, reach);
    let bad = bad_seams(&s);
    assert!(bad.is_empty(), "{} seams round the crater, the first {:?}", bad.len(), bad.first());
    let whole = RampField::of(&map.world, vm, reach);
    assert_eq!(f.texels.iter().zip(&whole.texels).position(|(a, b)| a != b), None);
}

/// The seams of real stages of modules, by look and cause: a probe, slow, run by hand
/// (`cargo test --test ramp_seams -- --ignored --nocapture`).
#[test]
#[ignore = "probe: builds whole stages"]
fn probe_the_seams_of_real_stages() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let mc0: ModCfg = modular::load_cfg(&root.join("config/modules.toml")).expect("modules.toml");
    let looks: Vec<String> = std::env::var("SONDA_ASPETTI").ok().map_or(vec!["verde".into(), "deserto".into(), "allagato".into(), "citta".into(), "montagna".into()], |s| s.split(',').map(str::to_owned).collect());
    let seeds: Vec<u32> = std::env::var("SONDA_SEMI").ok().map_or(vec![3, 77], |s| s.split(',').filter_map(|x| x.parse().ok()).collect());
    let reach = cfg.render.ramp_reach_cols;
    for look in &looks {
        let mut mc = mc0.clone();
        mc.force_look = Some(look.clone());
        for &seed in &seeds {
            let Ok((map, _)) = modular::build(&cfg, &mc, seed, &mut |_| {}) else {
                println!("SONDA {look} {seed}: la tappa non nasce");
                continue;
            };
            let [nx, _, nz] = map.world.dims();
            let s = seams(&map.world, 0, 0, nx as i32, nz as i32, reach);
            let mut by: HashMap<SeamCause, (usize, f32)> = HashMap::new();
            for x in &s {
                let e = by.entry(x.cause).or_default();
                e.0 += 1;
                e.1 = e.1.max(x.gap);
            }
            let ramping = rustline::presentation::ramps::texels(&map.world, 0, 0, nx as i32, nz as i32, reach).iter().filter(|t| t[0] & rustline::presentation::ramps::RAMPS_BIT != 0 && t[1] != 0).count();
            println!("SONDA {look} seme {seed}: {nx}x{nz} colonne, {ramping} in pendio, cuciture {by:?}");
            let tri = s.iter().filter(|s| s.low < 0.01).count();
            let whole = s.iter().filter(|s| s.low > s.gap - 0.01).count();
            println!("SONDA   a triangolo {tri}, gradini interi {whole}, a trapezio {}", s.len() - tri - whole);
            // the walls between natural columns two voxels or more apart: whole at both ends, tapering to nothing at one,
            // gone at both
            let t = rustline::presentation::ramps::texels(&map.world, 0, 0, nx as i32, nz as i32, reach);
            let h = |x: usize, z: usize, k: u32| (t[x + nx * z][0] & 0xffff) as f32 - ((t[x + nx * z][1] >> (8 * k)) & 255) as f32 / rustline::presentation::ramps::DROP_UNIT;
            let ramps = |x: usize, z: usize| t[x + nx * z][0] & rustline::presentation::ramps::RAMPS_BIT != 0;
            let (mut whole, mut taper, mut gone) = (0, 0, 0);
            for z in 0..nz - 1 {
                for x in 0..nx - 1 {
                    for (bx, bz, ka, kb) in [(x + 1, z, [1, 3], [0, 2]), (x, z + 1, [2, 3], [0, 1])] {
                        if !ramps(x, z) || !ramps(bx, bz) || ((t[x + nx * z][0] & 0xffff) as i32 - (t[bx + nx * bz][0] & 0xffff) as i32).abs() < 2 {
                            continue;
                        }
                        let w = [0, 1].map(|i| (h(x, z, ka[i]) - h(bx, bz, kb[i])).abs() > 0.01);
                        match w {
                            [true, true] => whole += 1,
                            [false, false] => gone += 1,
                            _ => taper += 1,
                        }
                    }
                }
            }
            println!("SONDA   pareti da 2 in su: intere {whole}, a punta {taper}, sparite {gone}");
            // how deep the drawn ground lies under the tops: at each ramping column's middle, voxels
            let f = RampField { reach, n: [nx, nz], voxel_m: map.voxel_m, texels: t.clone() };
            let mut hist = [0usize; 5];
            for z in 0..nz {
                for x in 0..nx {
                    if ramps(x, z) {
                        let d = f.drop_m(Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * map.voxel_m) / map.voxel_m;
                        hist[((d * 2.0) as usize).min(4)] += 1;
                    }
                }
            }
            println!("SONDA   calo al centro delle colonne, a mezzi voxel 0, 0.5, 1, 1.5, 2: {hist:?}");
            for c in [SeamCause::Steep, SeamCause::BesideWall, SeamCause::NotNatural] {
                let ex: Vec<_> = s.iter().filter(|x| x.cause == c).take(3).map(|x| (x.x, x.z, x.along_x, x.gap)).collect();
                println!("SONDA   {c:?} esempi {ex:?}");
                // the first one's columns round it: tops, negative where not natural ground
                if let Some(&(x, z, _, _)) = ex.first() {
                    for j in z - 2..z + 3 {
                        let row: Vec<String> = (x - 2..x + 4)
                            .map(|i| {
                                let h = map.world.heights()[i as usize + nx * j as usize] as i32;
                                let (m, _) = map.world.get(i, h - 1, j);
                                if map.world.kind(m) == rustline::world::brickmap::VoxelKind::Natural { format!("{h:4}") } else { format!("{:4}", -h) }
                            })
                            .collect();
                        println!("SONDA     z {j}: {}", row.join(""));
                    }
                }
            }
        }
    }
}


/// Every material a stage's ground is painted with is known to the world as the table knows it: the snow, the fields'
/// soil and wheat, the beds, shaded after the world took the table's kinds, were empty to it, so they never ramped
/// (the mountain's snow stayed in steps beside smooth ground, 2026-12-22).
fn kinds_known(look: &str) {
    // Arrange
    let (_cfg, map) = stage(look, 3);
    // Act
    let table = map.materials.kinds(map.ids.water);
    // Assert
    let wrong: Vec<(u8, String)> = (1..=255u8)
        .filter(|&i| map.materials.get(i).is_some() && map.world.kind(i) != table[i as usize])
        .map(|i| (i, map.materials.get(i).map(|m| m.name.clone()).unwrap_or_default()))
        .collect();
    assert!(wrong.is_empty(), "{look}: materials the world does not know as the table does: {wrong:?}");
}

#[test]
fn the_mountains_snow_is_ground_to_the_world() {
    kinds_known("montagna");
}

#[test]
fn the_greens_fields_are_ground_to_the_world() {
    kinds_known("verde");
}
