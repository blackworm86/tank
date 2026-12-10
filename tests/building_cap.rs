//! The storeys' cap (the director, 2026-12-10: "imponi massimo 5 piani fuori terra, con i grattacieli tagliati dalla
//! guerra atomica"; production/piano-correzioni-collaudo.md step A0): a footprint the data ask 12 storeys of is built as
//! a stump of 5, its top broken unevenly.

use std::path::PathBuf;

use rustline::{
    config::GameConfig,
    content::data::load,
    world::gis::{GisPack, generate},
};

/// The config with data/ as the game loads it.
fn shipped() -> GameConfig {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join("config/game.toml")).unwrap().replace("\r\n", "\n");
    let (c, _) = load(&root.join("data")).expect("data/ loads");
    GameConfig::from_toml_str(&text, "game.toml", &c).expect("the config with data/")
}

#[test]
fn a_twelve_storey_footprint_stands_as_a_broken_five_storey_stump() {
    // Arrange: the sandbox's map with its tower (index 6) asked at 12 storeys
    let cfg = shipped();
    assert_eq!(cfg.build.max_floors as i32, 5, "the cap the director set");
    let mut pack = GisPack::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("maps/sandbox")).expect("the sandbox's pack");
    let b = &mut pack.vectors.buildings[6];
    b.levels = Some(12);
    b.height_m = Some(36.0);
    let bbox = b.bbox.map(|v| v as f32);

    // Act
    let (map, _) = generate(&cfg, &pack, 7, &mut |_| {}).expect("the map is made");

    // Assert: its highest column at most 5 storeys of 3 m over the ground round it, with the stubs and bars on top;
    // and its top uneven (a cut, not a roof)
    let ground = [(bbox[0] - 3.0, bbox[1] - 3.0), (bbox[2] + 3.0, bbox[3] + 3.0), (bbox[0] - 3.0, bbox[3] + 3.0), (bbox[2] + 3.0, bbox[1] - 3.0)]
        .iter()
        .map(|&(x, z)| map.height_at(x, z))
        .fold(f32::MAX, f32::min);
    let mut tops = Vec::new();
    let mut z = bbox[1] + 0.6;
    while z < bbox[3] - 0.6 {
        let mut x = bbox[0] + 0.6;
        while x < bbox[2] - 0.6 {
            tops.push(map.height_at(x, z) - ground);
            x += 0.5;
        }
        z += 0.5;
    }
    let max = tops.iter().copied().fold(0.0, f32::max);
    // 5 storeys of 3 m, the levelled ground and the door step over the ground round it, the stubs and their bars
    assert!(max <= 5.0 * 3.0 + 6.0, "the stump stands {max:.1} m, more than 5 storeys and its stubs");
    assert!(max >= 4.0 * 3.0, "the stump stands only {max:.1} m");
    let mut levels: Vec<i32> = tops.iter().map(|t| (t * 2.0).round() as i32).collect();
    levels.sort_unstable();
    levels.dedup();
    assert!(levels.len() >= 6, "its top is broken unevenly, not one flat roof: {} heights", levels.len());
}
