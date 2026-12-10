//! The charge model (production/piano-armi.md step C2, the director 2026-12-10: damage and blast radii coherent with
//! the round, the gun and the material): the rules no tuning may break. Each test bursts a Colpo of the shipped data
//! inside a block of one material and counts the voxels it removes.

use std::path::PathBuf;

use bevy::math::Vec3;
use rustline::{
    config::GameConfig,
    content::{data::load, shells::ShellDef},
    world::{
        brickmap::VoxelWorld,
        damage::{DamageProps, charge_sphere, hole_r_m},
        materials::MaterialTable,
    },
};

/// The config with data/ as the game loads it.
fn shipped() -> GameConfig {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join("config/game.toml")).unwrap().replace("\r\n", "\n");
    let (c, _) = load(&root.join("data")).expect("data/ loads");
    GameConfig::from_toml_str(&text, "game.toml", &c).expect("the config with data/")
}

/// The voxels `kg` of explosive removes in the middle of a 16 m block of material `name`.
fn gone(cfg: &GameConfig, name: &str, kg: f32) -> usize {
    let mats = MaterialTable::new(&cfg.material).unwrap();
    let m = mats.id_of(name).unwrap();
    let mut w = VoxelWorld::new([64, 64, 64], 4096).unwrap();
    for z in 0..64 {
        for y in 0..64 {
            for x in 0..64 {
                w.set(x, y, z, m, 0).unwrap();
            }
        }
    }
    w.commit(0);
    charge_sphere(&mut w, &DamageProps::new(&mats), &cfg.damage, Vec3::splat(32.0), kg, cfg.world.voxel_m, &mut Vec::new()).gone
}

/// The Colpo `id` of the rack.
fn colpo<'a>(cfg: &'a GameConfig, id: &str) -> &'a ShellDef {
    cfg.shell.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("no Colpo {id}"))
}

#[test]
fn on_brick_the_frag_removes_most_then_the_heat_then_the_ap() {
    // Arrange: the 105 mm gun's three Colpi.
    let cfg = shipped();
    let kg = |id: &str| colpo(&cfg, id).kg(105.0, cfg.damage.charge_shell_k);
    // Act
    let [frag, heat, ap] = ["frag", "heat", "ap"].map(|id| gone(&cfg, "BRICK", kg(id)));
    // Assert
    assert!(frag > heat && heat > ap, "brick voxels gone: FRAG {frag}, HEAT {heat}, AP {ap}");
    assert!(frag as f32 > 2.0 * heat as f32, "the FRAG takes much more than the HEAT: {frag} vs {heat}");
}

#[test]
fn a_bigger_calibre_digs_more_with_the_same_colpo() {
    // Arrange
    let cfg = shipped();
    let frag = colpo(&cfg, "frag");
    // Act
    let [c25, c75, c105] = [25.0, 75.0, 105.0].map(|cal| gone(&cfg, "BRICK", frag.kg(cal, cfg.damage.charge_shell_k)));
    // Assert
    assert!(c105 > c75 && c75 > c25, "FRAG on brick: 105 mm {c105}, 75 mm {c75}, 25 mm {c25}");
}

#[test]
fn dirt_gives_more_than_brick_and_brick_more_than_concrete() {
    // Arrange: the 105 mm's FRAG.
    let cfg = shipped();
    let kg = colpo(&cfg, "frag").kg(105.0, cfg.damage.charge_shell_k);
    // Act
    let [dirt, brick, conc] = ["DIRT", "BRICK", "CONC"].map(|m| gone(&cfg, m, kg));
    // Assert
    assert!(dirt > brick && brick > conc, "voxels gone: dirt {dirt}, brick {brick}, concrete {conc}");
}

#[test]
fn the_hole_follows_the_cube_root_of_charge_over_integrity() {
    // Arrange: the plan's table (piano-armi.md C2), the 105 mm's FRAG in dirt and brick.
    let cfg = shipped();
    let kg = colpo(&cfg, "frag").kg(105.0, cfg.damage.charge_shell_k);
    // Act
    let (dirt, brick) = (hole_r_m(&cfg.damage, kg, 6.0), hole_r_m(&cfg.damage, kg, 40.0));
    // Assert: 2.2 m and 1.2 m, and the voxels removed in dirt fill about that ball
    assert!((dirt - 2.2).abs() < 0.05 && (brick - 1.17).abs() < 0.05, "dirt {dirt} m, brick {brick} m");
    let vox = cfg.world.voxel_m;
    let ball = 4.0 / 3.0 * std::f32::consts::PI * (dirt / vox).powi(3);
    let n = gone(&cfg, "DIRT", kg) as f32;
    assert!((n / ball - 1.0).abs() < 0.2, "{n} voxels gone in dirt, the ball holds {ball:.0}");
}
