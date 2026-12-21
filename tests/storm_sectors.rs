//! The sandstorm in the campaign (the director, 2026-12-21: «le tempeste di sabbia devono essere solo nel bioma
//! deserto, e non accadere sempre»): a sector's own biome decides, not its stage's look (the burnt lands wear the
//! desert's look), and only some desert sectors have storms. The shipped config and data, twenty campaigns.

use std::path::{Path, PathBuf};

use rustline::{
    campaign::{catalog::Catalog, region::Camp, runsave, sector_stage},
    config::GameConfig,
    content::data::load,
    systems::storm::{blows_in, stage_biome},
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn only_desert_sectors_have_storms_and_not_all_of_them() {
    // Arrange: the shipped campaign, its stages' looks and the storm's rules
    let content = load(&root().join("data")).expect("data/ loads").0;
    let cat = Catalog::from_content(&content);
    let storm = GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads").storm;
    let (mut ash_in_desert_look, mut desert, mut desert_storms) = (0, 0, 0);
    for seed in 1..=20u32 {
        let camp = Camp::new(&cat, seed * 7919 | 1);
        for n in (0..camp.nodes.len()).filter(|&n| !camp.nodes[n].fin) {
            // Act: the stage the sector is played on, and whether it has storms
            let Some(c) = sector_stage(Path::new(&root()), &cat, &camp, n).expect("the stage is set") else { continue };
            let look = c.looks.iter().find(|l| Some(&l.id) == c.force_look.as_ref()).expect("the forced look is one of the file's");
            let own = camp.nodes[n].biome.as_str();
            assert_eq!(c.sector_biome.as_deref(), Some(own), "the campaign hands the stage its sector's biome");
            let biome = stage_biome(Some(look.biome.as_str()), c.sector_biome.as_deref());
            let stormy = blows_in(&storm, biome, runsave::sector_seed(camp.seed, n) as u32);
            // Assert: never outside the desert
            assert!(own == "desert" || !stormy, "campaign {seed}, sector {n}: a sector of {own} (look {}) has storms", look.id);
            ash_in_desert_look += usize::from(own != "desert" && look.biome == "desert");
            if own == "desert" {
                desert += 1;
                desert_storms += usize::from(stormy);
            }
        }
    }
    assert!(ash_in_desert_look > 0, "no sector wore the desert's look without being desert: the case is not tried");
    assert!(desert > 10, "only {desert} desert sectors in twenty campaigns");
    assert!(desert_storms > 0 && desert_storms < desert, "{desert_storms} of {desert} desert sectors have storms: wanted some, not all");
}
