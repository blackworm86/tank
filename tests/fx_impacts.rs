//! Visual parity V4c (js/systems/combat.js impactFx, bulletPuff, projTrail @35266ce): where a bullet strikes it throws
//! a puff of what it struck, a high-explosive burst throws a ring of dust of the ground's colour, an AP round a white
//! flash and sparks, a rocket leaves a lasting trail. On a small map of the shipped materials and the shipped config.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::fx::{self, Fx, Kind, Round, SPRAY_COL, Struck, Trail},
    world::{
        VoxelMap,
        brickmap::VoxelWorld,
        damage::DamageProps,
        materials::{GroundIds, MaterialTable},
    },
};

/// The ground's top, metres.
const GROUND: f32 = 4.0;

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// A map 16 m square of dirt 4 m deep; on it a block of rock (x 2-4 m), a block of wood (x 6-8 m), both 2 m high
/// from z 2 to 4 m, and a pool of water 1 m deep at x 10-12 m.
fn map(cfg: &GameConfig) -> VoxelMap {
    let materials = MaterialTable::new(&cfg.material).unwrap();
    let ids = GroundIds::resolve(&materials).unwrap();
    let wood = materials.id_of("WOOD").expect("WOOD");
    let vm = cfg.world.voxel_m;
    let n = (16.0 / vm) as i32;
    let mut world = VoxelWorld::new([n as usize, 64, n as usize], 20_000).unwrap();
    let at = |i: i32| i as f32 * vm;
    for z in 0..n {
        for x in 0..n {
            let pool = (10.0..12.0).contains(&at(x));
            let ground = if pool { GROUND - 1.0 } else { GROUND };
            for y in 0..(ground / vm) as i32 {
                world.set(x, y, z, ids.dirt, 0).unwrap();
            }
            if pool {
                for y in ((GROUND - 1.0) / vm) as i32..(GROUND / vm) as i32 {
                    world.set(x, y, z, ids.water, 0).unwrap();
                }
            }
            let block = (2.0..4.0).contains(&at(z));
            let on = if block && (2.0..4.0).contains(&at(x)) {
                Some(ids.rock)
            } else if block && (6.0..8.0).contains(&at(x)) {
                Some(wood)
            } else {
                None
            };
            if let Some(m) = on {
                for y in (GROUND / vm) as i32..((GROUND + 2.0) / vm) as i32 {
                    world.set(x, y, z, m, 0).unwrap();
                }
            }
        }
    }
    world.commit(0);
    world.flush_skip();
    world.take_changed();
    let props = DamageProps::new(&materials);
    VoxelMap { world, voxel_m: vm, materials, ids, props, zones: Vec::new(), missing: Vec::new(), seed: 0, gen_ms: 0.0 }
}

fn colour(m: &VoxelMap, name: &str) -> u32 {
    m.materials.get(m.materials.id_of(name).unwrap()).unwrap().color
}

#[test]
fn a_bullet_strikes_sparks_off_rock_splinters_wood_and_kicks_up_earth_of_its_colour_but_nothing_in_air_or_water() {
    // Arrange
    let cfg = shipped_config();
    let m = map(&cfg);
    let down = -Vec3::Y;
    let east = Vec3::X;
    // Act and assert: on the dirt, against the rock's and the wood's west faces, in the air, on the pool.
    assert_eq!(fx::struck_at(&m, &cfg.fx, Vec3::new(14.5, GROUND, 8.0), down), Some(Struck::Ground(colour(&m, "DIRT"))));
    assert_eq!(fx::struck_at(&m, &cfg.fx, Vec3::new(2.0, GROUND + 1.0, 3.0), east), Some(Struck::Hard));
    assert_eq!(fx::struck_at(&m, &cfg.fx, Vec3::new(6.0, GROUND + 1.0, 3.0), east), Some(Struck::Soft(colour(&m, "WOOD"))));
    assert_eq!(fx::struck_at(&m, &cfg.fx, Vec3::new(8.0, GROUND + 5.0, 8.0), down), None);
    assert_eq!(fx::struck_at(&m, &cfg.fx, Vec3::new(11.0, GROUND, 8.0), down), None, "in the water: no puff");
}

#[test]
fn a_puff_of_grit_and_two_sparks_off_stone_a_puff_of_its_own_colour_off_earth() {
    // Arrange
    let mut cfg = shipped_config();
    cfg.fx.bullet_puff = 1.0;
    let mut fx = Fx::new(5);
    // Act
    fx.bullet_puff(&cfg.fx, Vec3::ZERO, Struck::Hard);
    // Assert: two pale sparks and a grey puff.
    let sparks: Vec<_> = fx.puffs.iter().filter(|p| p.kind == Kind::Ember).collect();
    assert_eq!(sparks.len(), 2);
    assert!(sparks.iter().all(|p| p.col == 0xffe8b0));
    assert_eq!(fx.puffs.iter().filter(|p| p.kind == Kind::Smoke && p.col == 0x9a948a).count(), 1);
    // Act: earth.
    let mut fx = Fx::new(5);
    fx.bullet_puff(&cfg.fx, Vec3::ZERO, Struck::Ground(0x9e6c47));
    // Assert
    assert_eq!(fx.puffs.len(), 1);
    assert_eq!((fx.puffs[0].kind, fx.puffs[0].col), (Kind::Smoke, 0x9e6c47));
    // Act: with no chance, nothing.
    cfg.fx.bullet_puff = 0.0;
    let mut fx = Fx::new(5);
    fx.bullet_puff(&cfg.fx, Vec3::ZERO, Struck::Hard);
    assert!(fx.puffs.is_empty());
}

#[test]
fn high_explosive_throws_a_ring_of_dust_of_the_grounds_colour_round_the_burst() {
    // Arrange
    let cfg = shipped_config();
    let m = map(&cfg);
    let at = Vec3::new(12.0, GROUND, 12.0);
    let ground = fx::ground_col(&m, at);
    assert_eq!(ground, colour(&m, "DIRT"));
    assert_eq!(fx::ground_col(&m, at + Vec3::Y * 10.0), fx::GROUND_COL, "high in the air: the JS's brown");
    let mut fx = Fx::new(7);
    // Act
    fx.impact(&cfg.fx, at, Vec2::X, Round::He, 2.0, ground);
    // Assert: ten puffs of dirt between 0.9 and 1.5 radii, and a flash in the HE's colour; the rest of the smoke is
    // the burst's black column and its crater's smoke (the Studio's sheets m32-m44), and nothing else.
    let smoke: Vec<_> = fx.puffs.iter().filter(|p| p.kind == Kind::Smoke).collect();
    let ring: Vec<_> = smoke.iter().filter(|p| p.col == ground).collect();
    assert_eq!(ring.len(), (10.0 * cfg.fx.he_ring).round() as usize);
    for p in &ring {
        let d = (p.at - at).xz().length();
        assert!(d >= 2.0 * 0.9 * cfg.fx.he_ring - 1e-4 && d <= 2.0 * 1.5 * cfg.fx.he_ring + 1e-4, "{p:?}");
    }
    let column = smoke.iter().filter(|p| p.col == fx::HE_BLACK_COL).count();
    let crater: Vec<_> = smoke.iter().filter(|p| p.col == fx::HE_CRATER_COL).collect();
    assert_eq!(column, fx::HE_BLACK_PUFFS, "the black column");
    assert_eq!(crater.len(), fx::HE_CRATER_PUFFS, "the crater's smoke");
    assert!(crater.iter().all(|p| p.t <= -1.0), "the crater smokes after the burst: {crater:?}");
    assert_eq!(smoke.len(), ring.len() + column + crater.len(), "no other smoke");
    assert_eq!(fx.puffs.iter().filter(|p| p.kind == Kind::Flash && p.col == 0xffa040).count(), 1);
    // Act: a small burst, and the AP and incendiary rounds, throw no ring.
    for (round, r) in [(Round::He, 0.5), (Round::Ap, 2.0), (Round::Fire, 2.0)] {
        let mut fx = Fx::new(7);
        fx.impact(&cfg.fx, at, Vec2::X, round, r, ground);
        assert!(fx.puffs.iter().all(|p| p.kind != Kind::Smoke), "{round:?} {r}");
    }
}

#[test]
fn an_ap_round_flashes_white_and_throws_blue_white_sparks_that_keep_their_colour() {
    // Arrange
    let cfg = shipped_config();
    let mut fx = Fx::new(3);
    // Act
    fx.impact(&cfg.fx, Vec3::ZERO, Vec2::X, Round::Ap, 1.0, 0);
    fx.step(0.05);
    let mut sprites = Vec::new();
    fx.sprites(&cfg.fx, &mut sprites);
    // Assert: a flash in the AP's colour, nine sparks, and their sprites blue-white (more blue than red).
    assert_eq!(fx.puffs.iter().filter(|p| p.kind == Kind::Flash && p.col == 0xcfe8ff).count(), 1);
    let sparks = fx.puffs.iter().filter(|p| p.kind == Kind::Ember && p.col == 0xe8f4ff).count();
    assert_eq!(sparks, 9);
    let small: Vec<_> = sprites.iter().filter(|s| s.size < 0.2).collect();
    assert_eq!(small.len(), 9);
    assert!(small.iter().all(|s| s.rgba[2] >= s.rgba[0] * 0.9), "not flame-coloured: {:?}", small[0]);
}

#[test]
fn a_rocket_leaves_a_lasting_trail_and_an_incendiary_shell_only_sparks() {
    // Arrange
    let cfg = shipped_config();
    let mut fx = Fx::new(11);
    // Act
    for i in 0..20 {
        fx.trail(&cfg.fx, Vec3::X * i as f32, Trail::Rocket, false, false);
    }
    // Assert: a puff a step, lasting fx_rocket_smoke.
    let smoke: Vec<_> = fx.puffs.iter().filter(|p| p.kind == Kind::Smoke).collect();
    assert_eq!(smoke.len(), 20);
    assert!(smoke.iter().all(|p| p.life == cfg.fx.rocket_smoke));
    assert!(fx.puffs.iter().filter(|p| p.kind == Kind::Ember).all(|p| p.col == 0xffb050), "only the motor's sparks");
    // Act: the 75 mm incendiary.
    let mut fx = Fx::new(11);
    for i in 0..20 {
        fx.trail(&cfg.fx, Vec3::X * i as f32, Trail::Shell, false, true);
    }
    // Assert: sparks, about half the steps, and no smoke.
    let n = fx.puffs.len();
    assert!(fx.puffs.iter().all(|p| p.kind == Kind::Ember) && (4..=16).contains(&n), "{n}");
}

#[test]
fn a_round_in_the_pool_finds_the_waters_surface_one_on_land_or_in_the_air_none() {
    // Arrange
    let cfg = shipped_config();
    let m = map(&cfg);
    // Act and assert: under the pool's surface, on it, on the dirt beside it, over it in the air.
    assert_eq!(fx::water_at(&m, Vec3::new(11.0, GROUND - 0.6, 8.0)), Some(GROUND));
    assert_eq!(fx::water_at(&m, Vec3::new(11.0, GROUND, 8.0)), Some(GROUND), "a bullet ending on the surface");
    assert_eq!(fx::water_at(&m, Vec3::new(14.5, GROUND, 8.0)), None);
    assert_eq!(fx::water_at(&m, Vec3::new(11.0, GROUND + 2.0, 8.0)), None);
}

#[test]
fn a_shell_in_the_water_throws_a_column_of_drops_that_rise_and_fall_and_white_mist() {
    // Arrange
    let cfg = shipped_config();
    let mut fx = Fx::new(13);
    let at = Vec3::new(11.0, GROUND, 8.0);
    let p = 1.2;
    // Act
    fx.water_splash(&cfg.fx, at, p);
    // Assert: the JS's counts, the drops white and thrown up, no fireball.
    let drops: Vec<_> = fx.puffs.iter().filter(|f| f.kind == Kind::Spray).cloned().collect();
    assert_eq!(drops.len(), (6.0 + p * 60.0 * cfg.fx.water).round() as usize);
    assert!(drops.iter().all(|d| d.col == SPRAY_COL && d.rise > 4.0));
    let mist = fx.puffs.iter().filter(|f| f.kind == Kind::Smoke).count();
    assert_eq!(mist, (4.0 + p * 4.0).ceil() as usize + (3.0 + p * 3.0).ceil() as usize);
    assert!(fx.puffs.iter().all(|f| f.kind != Kind::Flash));
    // Act: the drops' sprites after 0.4 s and after 4.5 s (the longest life: 0.3 + 1.8 x 19.9 / 9.8, just before the strongest falls back).
    let tops = |fx: &Fx| {
        let mut s = Vec::new();
        fx.sprites(&cfg.fx, &mut s);
        let white = [(SPRAY_COL >> 16 & 255) as f32 / 255.0, (SPRAY_COL >> 8 & 255) as f32 / 255.0, (SPRAY_COL & 255) as f32 / 255.0];
        s.into_iter().filter(|s| s.rgba[..3] == white).map(|s| s.at.y).collect::<Vec<_>>()
    };
    fx.step(0.4);
    let mid = tops(&fx);
    fx.step(1.6);
    let at2 = tops(&fx).into_iter().fold(f32::MIN, f32::max);
    fx.step(1.0);
    let at3 = tops(&fx).into_iter().fold(f32::MIN, f32::max);
    fx.step(1.5);
    let late = tops(&fx);
    // Assert: up in the air at first, all fallen back into the water later.
    let highest = mid.iter().copied().fold(f32::MIN, f32::max);
    assert!(highest > GROUND + 2.0, "{highest}");
    assert!(at3 < at2, "past their top they fall: {at2} at 2 s, {at3} at 3 s");
    assert!(late.is_empty(), "drops still up: {late:?}");
}

#[test]
fn a_bullet_in_the_water_splashes_it_six_times_in_ten() {
    // Arrange
    let cfg = shipped_config();
    let mut fx = Fx::new(17);
    let drops_each = (6.0 + 0.1 * 60.0 * cfg.fx.water).round() as usize;
    // Act
    for _ in 0..200 {
        fx.bullet_splash(&cfg.fx, Vec3::new(11.0, GROUND, 8.0));
    }
    // Assert
    let splashes = fx.puffs.iter().filter(|f| f.kind == Kind::Spray).count() / drops_each;
    assert!((100..=140).contains(&splashes), "{splashes} splashes in 200");
}
