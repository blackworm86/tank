//! The bench's stage (design/ia-generale.md §7, step G0; src/bench/stage.rs): the shipped bench file has its stages
//! and its targets, and names looks the modules have; a stage on a seed is the same stage every time; the table has a
//! row for each target and each stage; a stage the modules cannot build is named, not lost; a bad `[stage]` is
//! refused. The shipped values of the game; a short stage of the test's own, so the suite stays quick.

use std::path::PathBuf;

use rustline::{
    bench::{
        BenchCfg,
        stage::{StageCfg, checks, play_stage, play_stages, stage_md},
    },
    config::GameConfig,
    world::modular::{self, ModCfg},
};

/// The look and the seed of the test's stage.
const LOOK: &str = "verde";
const SEED: u32 = 3;
/// Seconds the test's stage is played: long enough for the first bands to meet the tank.
const SHORT_S: f32 = 90.0;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn game() -> (GameConfig, ModCfg) {
    (GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads"), modular::load_cfg(&root().join("config/modules.toml")).expect("config/modules.toml loads"))
}

/// The shipped `[stage]`.
fn shipped() -> StageCfg {
    BenchCfg::load(&root().join("config/banco.toml")).expect("config/banco.toml loads").stage.expect("config/banco.toml has its [stage]")
}

/// The shipped `[stage]` cut to one short stage: one look, one seed, level 1, no wave.
fn short() -> StageCfg {
    StageCfg { looks: vec![LOOK.into()], seeds: vec![SEED], levels: vec![1], run_s: SHORT_S, ..shipped() }
}

#[test]
fn the_shipped_stage_names_looks_the_modules_have_and_reads_the_generals_targets() {
    // Arrange
    let (_, mc) = game();

    // Act
    let sc = shipped();

    // Assert
    assert!(sc.check().is_ok());
    assert!(sc.looks.iter().all(|l| mc.looks.iter().any(|k| &k.id == l)), "every look of [stage] is one of config/modules.toml");
    assert_eq!(sc.stages().len(), sc.looks.len() * sc.seeds.len() * sc.levels.len());
    assert!(!sc.target.is_empty(), "the general's targets are in the file");
    let mut ids: Vec<&str> = sc.target.iter().map(|t| t.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), sc.target.len(), "no two targets share an id");
}

#[test]
fn a_stage_on_a_seed_is_the_same_stage_every_time() {
    // Arrange
    let (cfg, mc) = game();
    let sc = short();

    // Act
    let a = play_stage(&cfg, &mc, &sc, LOOK, SEED, 1).expect("the stage is born");
    let b = play_stage(&cfg, &mc, &sc, LOOK, SEED, 1).expect("the stage is born");

    // Assert
    assert_eq!(a, b);
    assert!(a.bands > 0 && a.men > 0 && a.band_max > 0 && a.places > 0, "the Horde is on the map: {a:?}");
    assert_eq!(a.waves, 0, "the Horde's clock has not run out in a short stage");
    assert!(a.alive <= a.men);
}

#[test]
fn the_table_has_a_row_for_each_target_and_each_stage() {
    // Arrange
    let (cfg, mc) = game();
    let sc = short();

    // Act
    let rep = play_stages(&cfg, &mc, &sc);
    let read = checks(&sc, &rep);
    let md = stage_md(&sc, &rep);

    // Assert
    assert_eq!((rep.plays.len(), rep.failed.len()), (1, 0));
    assert_eq!(read.len(), sc.target.len());
    for t in &sc.target {
        assert!(md.contains(&format!("| {} | {} |", t.id, t.what)), "the table names {}", t.id);
    }
    assert!(md.contains(&format!("| {LOOK} | {SEED} | 1 |")), "the table has the stage's row:\n{md}");
    assert_eq!(md, stage_md(&sc, &play_stages(&cfg, &mc, &sc)), "the same values give the same table");
}

#[test]
fn a_look_the_modules_do_not_have_is_named_as_a_stage_not_born() {
    // Arrange
    let (cfg, mc) = game();
    let sc = StageCfg { looks: vec!["nessuno".into()], ..short() };

    // Act
    let rep = play_stages(&cfg, &mc, &sc);

    // Assert
    assert!(rep.plays.is_empty());
    assert_eq!(rep.failed.len(), 1);
    assert!(stage_md(&sc, &rep).contains("Tappe non nate: nessuno"));
}

#[test]
fn a_stage_with_a_level_out_of_range_or_a_target_without_a_range_is_refused() {
    // Arrange
    let sc = shipped();
    let mut no_range = sc.clone();
    (no_range.target[0].min, no_range.target[0].max) = (None, None);
    let mut other_level = sc.clone();
    other_level.target[0].level = Some(2);
    other_level.levels = vec![1];

    // Act, Assert
    assert!(StageCfg { levels: vec![4], ..sc.clone() }.check().is_err());
    assert!(StageCfg { seeds: Vec::new(), ..sc }.check().is_err());
    assert!(no_range.check().is_err());
    assert!(other_level.check().is_err(), "a target cannot read a level the stages do not play");
}
