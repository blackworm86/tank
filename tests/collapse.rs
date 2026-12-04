//! P3 on a real map (production/porting-plan.md): the 12-storey tower and the brick house of the test row collapse
//! after scripted cuts at their base, and the run passes the spike's automatic checks (S4-SOLVER.md section 11):
//! nothing left floating in the touched zones, at least 70 % of the built voxels kept (where they were or as rubble
//! and set-down pieces), no live pieces at the end, the last set-down within 20 s of the last impact.
//!
//! The analyses and the tile builds run inline (`Exec::Inline`) and the step's budgets are off the wall clock
//! (`without_wall_clock`), so the run does not depend on timing nor on the machine's load.

use std::path::PathBuf;

use bevy::math::IVec3;

use rustline::{
    config::GameConfig,
    systems::destruction::{Cut, Destruction, before, built_in, checks, cut, fall_checks},
    world::{VoxelMap, collapse::Exec, generate_map},
};

const DT: f32 = 1.0 / 60.0;
const SEED: u32 = 1955;

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

/// The zones still at work: analysis running, result waiting or creaking, due.
fn busy_zones(d: &Destruction) -> String {
    let mut out = format!(
        "t {:.1} s, pieces {} (awake {}), births {}, set-downs {}, solver {}; ",
        d.now(),
        d.phys.pieces.len(),
        d.phys.awake(),
        d.col.births.len(),
        d.downs.len(),
        d.col.busy()
    );
    for z in &d.col.zones.list {
        if z.busy || z.pending.is_some() || z.due != rustline::world::collapse::Due::No || z.creak_until.is_some() {
            let p = z.pending.as_ref().map(|a| (a.failed.len(), a.fallen.len(), a.util.worst()));
            out += &format!(
                "[{}: busy {} due {:?} creak {:?} (fail, fallen, worst) {:?} removed {} added {}] ",
                z.zone.name, z.busy, z.due, z.creak_until, p, z.removed, z.added
            );
        }
    }
    out
}

/// Cuts, then steps until nothing moves (at most `max_s`); returns the destruction and the voxels cut.
fn run(cfg: &GameConfig, map: &mut VoxelMap, cuts: &[Cut], max_s: f32) -> (Destruction, usize) {
    let mut d = Destruction::new(map, &cfg.collapse, &cfg.storeys, &cfg.physics, &cfg.damage, cfg.gun.damage, 60.0, Exec::Inline).expect("destruction").without_wall_clock();
    let mut n = 0;
    for c in cuts {
        n += cut(map, c).unwrap_or_else(|| panic!("zone {} on the map", c.zone));
    }
    // Quiet for 2 s (the creak lasts up to 1 s, an analysis waits struct_settle) before it counts as over.
    let mut quiet = 0.0;
    while d.now() < max_s && quiet < 2.0 {
        d.step(map, DT, cfg.world.skip_boxes_per_commit);
        quiet = if d.busy() { 0.0 } else { quiet + DT };
    }
    (d, n)
}

#[test]
fn the_tower_falls_when_its_south_pillars_are_cut_and_comes_to_rest() {
    let cfg = shipped_config();
    let mut map = generate_map(&cfg, SEED).expect("the map generates");
    assert!(map.missing.is_empty(), "test row placed: {:?}", map.missing);
    let b = before(&map, &["torre 12 piani"], 40.0);
    // The ground floor of the south row of pillars, the whole width: the spike's nine HE rounds at the base, as a cut.
    let cuts = [Cut { zone: "torre 12 piani".into(), band_m: [0.5, 3.0], xz_m: Some([0.0, 0.0, 10.0, 2.5]) }];
    let (d, n) = run(&cfg, &mut map, &cuts, 150.0);
    let c = checks(&map, &d, &b, n);
    println!("torre: {:?}\n{}", d.stats, c.line());
    for r in &d.block_log {
        println!("blocco: {r:?}");
    }
    assert!(d.stats.births > 0, "the tower came down in pieces");
    assert!(!d.busy(), "the solver came to rest: {}", busy_zones(&d));
    assert!(d.stats.set_downs + d.stats.tiny > 0, "the pieces were set down");
    assert!(c.pass(), "{}", c.line());
}

#[test]
fn the_house_corner_comes_off_after_an_l_cut_and_comes_to_rest() {
    let cfg = shipped_config();
    let mut map = generate_map(&cfg, SEED).expect("the map generates");
    let b = before(&map, &["casa di mattoni"], 40.0);
    // The spike's s4/brick-house.toml: the corner's ground-floor walls and a slit from the ground floor to the ridge.
    let z = "casa di mattoni";
    let cuts = [
        Cut { zone: z.into(), band_m: [0.5, 3.0], xz_m: Some([0.0, 0.0, 4.0, 4.0]) },
        Cut { zone: z.into(), band_m: [0.5, 12.0], xz_m: Some([4.0, 0.0, 4.5, 4.5]) },
        Cut { zone: z.into(), band_m: [0.5, 12.0], xz_m: Some([0.0, 4.0, 4.5, 4.5]) },
    ];
    let house = map.zones.iter().find(|zz| zz.name == z).expect("the house").clone();
    let (lo, hi) = (IVec3::from(house.lo), IVec3::from(house.hi));
    let whole = built_in(&map.world, lo, hi);
    let (d, n) = run(&cfg, &mut map, &cuts, 150.0);
    let c = checks(&map, &d, &b, n);
    let left = built_in(&map.world, lo, hi) as f32 / whole.max(1) as f32;
    println!("casa: {:?}\n{}\nin piedi {:.0} %, blocchi {:?}", d.stats, c.line(), left * 100.0, d.block_log);
    assert!(d.stats.falls + d.stats.births > 0, "the corner gave way");
    // design/collapse-progressive.md section 6 (S4-SOLVER.md section 11): the corner comes off, the rest stands.
    assert!(left >= 0.4, "at least 40 % of the house stands where it was: {:.0} %", left * 100.0);
    assert!(left < 1.0, "the corner came off");
    assert!(!d.busy(), "the solver came to rest: {}", busy_zones(&d));
    assert!(c.pass(), "{}", c.line());
}

/// The automatic run's cuts (`[collapse_run]`, the tower and the house at once) on the map where the house once
/// creaked without end (a voxel failing alone, poured back as rubble where it failed: see the unit test
/// `a_fall_pours_back_half_of_what_it_crushed_rounded_down`): everything, the solver included, comes to rest.
#[test]
fn the_automatic_runs_cuts_come_to_rest_with_the_solver_quiet() {
    let cfg = shipped_config();
    let mut map = generate_map(&cfg, 3_610_694_171).expect("the map generates");
    let cuts = &cfg.collapse_run.case[0].cut;
    let names: Vec<&str> = cuts.iter().map(|c| c.zone.as_str()).collect();
    let b = before(&map, &names, 40.0);
    let (d, n) = run(&cfg, &mut map, cuts, 150.0);
    let c = checks(&map, &d, &b, n);
    println!("corsa: {:?}", d.stats);
    println!("{}", c.line());
    assert!(!d.busy(), "the solver came to rest within 40 s ({} creaks)", d.stats.creaks);
    assert!(c.pass(), "{}", c.line());
}

/// The three cases of `[collapse_run]` (design/collapse-progressive.md section 8.1) on three maps: each passes the
/// checks of P3 and the fall checks of section 8.2 on the tower.
#[test]
fn the_three_cases_pass_the_fall_checks_on_three_maps() {
    let cfg = shipped_config();
    let r = &cfg.collapse_run;
    let mut failed = Vec::new();
    for seed in [SEED, 3_610_694_171, 7] {
        for case in &r.case {
            let mut map = generate_map(&cfg, seed).expect("the map generates");
            let names: Vec<&str> = case.cut.iter().map(|c| c.zone.as_str()).collect();
            let b = before(&map, &names, 40.0);
            let (d, n) = run(&cfg, &mut map, &case.cut, 150.0);
            let c = checks(&map, &d, &b, n);
            let f = fall_checks(&map, &d, &b, case, r, &r.focus_zone).expect("the tower is on the map");
            println!("seme {seed}, caso {}: {}
  {}
  edit {:.2} ms, fisica {:.2} ms, schegge {:?}", case.name, c.line(), f.line(), d.stats.worst_edit_ms, d.stats.worst_phys_ms, d.block_log.iter().map(|b| b.spalls).collect::<Vec<_>>());
            if !(c.pass() && f.pass()) {
                failed.push(format!("{seed} {}", case.name));
            }
        }
    }
    assert!(failed.is_empty(), "cases failed: {failed:?}");
}

/// Diagnosis (run by hand): `COLLAPSE_SEED=<seed> cargo test --release --test collapse -- --ignored --nocapture`.
/// Cuts as the automatic run does and prints the zones still busy at the end.
#[test]
#[ignore]
fn diagnose_a_seed_by_hand() {
    let cfg = shipped_config();
    let seed = std::env::var("COLLAPSE_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(SEED);
    let mut map = generate_map(&cfg, seed).expect("the map generates");
    let (d, _) = run(&cfg, &mut map, &cfg.collapse_run.case[0].cut, 40.0);
    println!("{:?}", d.stats);
    for z in &d.col.zones.list {
        if z.busy || z.pending.is_some() || z.due != rustline::world::collapse::Due::No || z.creak_until.is_some() {
            let failed = z.pending.as_ref().map(|a| (a.failed.len(), a.fallen.len(), a.util.worst()));
            println!("{}: busy {} due {:?} creak {:?} pending {:?} removed {} added {} lo {:?} hi {:?}", z.zone.name, z.busy, z.due, z.creak_until, failed, z.removed, z.added, z.zone.lo, z.zone.hi);
        }
    }
}
