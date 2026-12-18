//! The balance bench (production/piano-ia-bilanciamento.md, step 1; src/bench.rs): the shipped bench file loads and
//! names only what the bench can play; a fight on a seed is the same fight every time; more raiders beat us more
//! often and cover of our own helps us, so the tables measure what they say; the Horde's rockets fly and hurt our
//! tank; the tables have a row for every fight; the targets of design/bilanciamento.md are read off the tables. And
//! a defect of the game the bench found, mended in step 3: a man crouched in cover was never hit.
//! The shipped values of the game, a small bench file of the test's own.

use std::path::PathBuf;

use rustline::{
    bench::{Bench, BenchCfg, FightDef, Mode},
    config::GameConfig,
    content::data::{Content, load},
};

/// Runs a row in these tests: enough to tell a fight won most times from one lost most times.
const RUNS: u32 = 40;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn shipped() -> (GameConfig, Content) {
    (GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads"), load(&root().join("data")).expect("data/ loads").0)
}

/// A bench file with one duel (a rifleman and a raider, 15 m, in the open) and no fights.
fn small(runs: u32) -> BenchCfg {
    let text = format!(
        "runs = {runs}\nseed = 7\nstep_hz = 60.0\nmax_s = 90.0\nfield_m = 160\ngap_m = 3.0\nrank_n = 5\ncover_h_m = 1.2\n\
         duel_m = [15.0]\nduel_cover = [0]\nduel_ranks = [0]\nduel_quality = 3\nours = [\"rifle\"]\nfoes = [\"r_rifle\"]\n"
    );
    BenchCfg::parse(&text).expect("the test's bench file")
}

/// Riflemen of ours (`ours` of them, Base, behind `cover`) against raider riflemen of a regular band, the two lines
/// standing `start_m` apart.
fn riflemen(id: &str, ours: usize, cover: u8, foes_n: &[usize], start_m: f32) -> FightDef {
    FightDef { id: id.into(), ours: vec!["rifle".into(); ours], rank: 0, cover, foe_cover: 0, foe: Some("r_rifle".into()), quality: 3, foes_n: foes_n.to_vec(), start_m, mode: Mode::Stand, tank: false, coax: true, hunters: false, scatter_m: 0.0, ..Default::default() }
}

#[test]
fn the_shipped_bench_file_loads_and_a_trade_the_bench_cannot_play_is_refused() {
    // Arrange
    let (cfg, content) = shipped();
    // Act
    let file = BenchCfg::load(&root().join("config/banco.toml")).expect("config/banco.toml loads");
    // Assert
    assert!(Bench::new(&cfg, &content, &file).is_ok(), "every role it names is one the bench plays");
    assert!(!file.fight.is_empty() && !file.duel_m.is_empty(), "duels and fights");
    let mut at = small(1);
    at.ours = vec!["at".into()];
    let e = Bench::new(&cfg, &content, &at).err().expect("our anti-tank man's rocket is his trade's, not played yet");
    assert!(e.contains("at"), "the error names him: {e}");
    let mut theirs = small(1);
    theirs.ours = vec!["r_rifle".into()];
    assert!(Bench::new(&cfg, &content, &theirs).is_err(), "a raider is not one of ours");
}

#[test]
fn a_target_must_read_a_fight_and_a_row_the_bench_plays() {
    // Arrange
    let (cfg, content) = shipped();
    let shipped_file = BenchCfg::load(&root().join("config/banco.toml")).expect("config/banco.toml loads");
    let base = |t: &str| {
        let mut f = small(1);
        f.fight = vec![riflemen("uno", 1, 0, &[1, 2], 15.0)];
        f.target = vec![toml::from_str(t).expect("a target")];
        f
    };
    // Act, Assert
    assert!(shipped_file.target.len() >= 30, "the shipped targets: {}", shipped_file.target.len());
    assert!(Bench::new(&cfg, &content, &base("id = \"A\"\nwhat = \"w\"\nmeasure = \"pareggio\"\nfight = \"uno\"\nmin = 1.0")).is_ok());
    let e = Bench::new(&cfg, &content, &base("id = \"A\"\nwhat = \"w\"\nmeasure = \"pareggio\"\nfight = \"due\"\nmin = 1.0")).err().expect("no such fight");
    assert!(e.contains("due"), "{e}");
    assert!(Bench::new(&cfg, &content, &base("id = \"A\"\nwhat = \"w\"\nmeasure = \"punteggio\"\nfight = \"uno\"\nfoes = 3\nmin = 0.5")).is_err(), "no row of 3");
    assert!(Bench::new(&cfg, &content, &base("id = \"A\"\nwhat = \"w\"\nmeasure = \"migliore\"\nfoe = \"r_mg\"\nmin = 0.5")).is_err(), "r_mg is not among the duels' foes");
    assert!(BenchCfg::parse("x").is_err());
}

#[test]
fn the_targets_are_read_off_the_tables_green_and_red() {
    // Arrange
    let (cfg, content) = shipped();
    let mut file = small(RUNS);
    file.fight = vec![riflemen("uno", 1, 0, &[1, 4], 15.0)];
    file.target = vec![
        toml::from_str("id = \"V\"\nwhat = \"vince contro uno\"\nmeasure = \"punteggio\"\nfight = \"uno\"\nfoes = 1\nmin = 0.5").expect("a target"),
        toml::from_str("id = \"R\"\nwhat = \"vince contro quattro\"\nmeasure = \"punteggio\"\nfight = \"uno\"\nfoes = 4\nmin = 0.5").expect("a target"),
        toml::from_str("id = \"D\"\nwhat = \"il fuciliere perde un duello\"\nmeasure = \"peggiore\"\nours = \"rifle\"\nmax = 1.0").expect("a target"),
    ];
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    // Act
    let rep = bench.run();
    let checks = bench.checks(&rep);
    let md = bench.targets_md(&rep);
    // Assert
    assert_eq!(checks.iter().map(|c| c.ok).collect::<Vec<_>>(), [true, false, true]);
    assert!(checks[2].note.contains("r_rifle"), "the duel it came from: {}", checks[2].note);
    assert!(md.contains("**2 verdi, 1 rossi su 3.**") && md.contains("| 🔴 | R |"), "{md}");
}

#[test]
fn the_same_seed_plays_the_same_fight_and_other_seeds_other_fights() {
    // Arrange
    let (cfg, content) = shipped();
    let file = small(1);
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    let f = riflemen("due fucilieri contro due", 2, 0, &[2], 15.0);
    // Act
    let (a, b) = (bench.play(&f, 2, 11), bench.play(&f, 2, 11));
    let others: Vec<f32> = (0..12).map(|s| bench.play(&f, 2, 100 + s).secs).collect();
    // Assert
    assert_eq!(a, b, "one seed, one fight");
    assert!(a.shots > 0 && a.secs > 0.0, "a fight was fought: {a:?}");
    assert!(others.iter().any(|s| (s - others[0]).abs() > 1e-3), "the seeds differ: {others:?}");
}

#[test]
fn the_tables_are_the_same_run_after_run() {
    // Arrange
    let (cfg, content) = shipped();
    let mut file = small(6);
    file.fight = vec![riflemen("due contro tre", 2, 0, &[3], 15.0)];
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    // Act
    let (a, b) = (bench.run(), bench.run());
    // Assert
    assert_eq!(a, b, "the same values and seed, the same rows");
    assert_eq!((bench.duels_md(&a), bench.fights_md(&a), bench.csv(&a)), (bench.duels_md(&b), bench.fights_md(&b), bench.csv(&b)));
    assert_eq!((a.duels.len(), a.fights.len()), (1, 1));
    assert_eq!(bench.csv(&a).lines().count(), 3, "a header and a line a row");
    assert!(bench.fights_md(&a).contains("## due contro tre") && bench.fights_md(&a).contains("Pareggio:"));
    assert_eq!(bench.duels_md(&a).lines().filter(|l| l.starts_with("| ")).count(), 2, "the header and a row for our one role");
}

#[test]
fn more_raiders_beat_a_rifleman_more_often() {
    // Arrange
    let (cfg, content) = shipped();
    let mut file = small(RUNS);
    file.fight = vec![riflemen("un fuciliere", 1, 0, &[1, 4], 15.0)];
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    // Act
    let rows = bench.cells(&file.fight);
    // Assert
    assert_eq!(rows.len(), 2);
    assert!(rows[0].score() > rows[1].score() + 0.2, "against one {:.2}, against four {:.2}", rows[0].score(), rows[1].score());
    assert!(rows[1].ours_lost > rows[0].ours_lost, "and he dies more often: {} vs {}", rows[1].ours_lost, rows[0].ours_lost);
}

#[test]
fn heavy_cover_of_our_own_helps_us() {
    // Arrange
    let (cfg, content) = shipped();
    let mut file = small(RUNS);
    file.fight = vec![riflemen("allo scoperto", 3, 0, &[4], 18.0), riflemen("al riparo pesante", 3, 2, &[4], 18.0)];
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    // Act
    let rows = bench.cells(&file.fight);
    // Assert
    assert!(rows[1].score() > rows[0].score(), "in the open {:.2}, in heavy cover {:.2}", rows[0].score(), rows[1].score());
    assert!(rows[1].ours_lost < rows[0].ours_lost, "and fewer of ours fall: {} vs {}", rows[1].ours_lost, rows[0].ours_lost);
}

#[test]
fn the_hordes_rockets_fly_and_wear_our_tank_down() {
    // Arrange: the tank alone and silent, a band of rocket men 20 m off, already on it
    let (cfg, content) = shipped();
    let file = small(1);
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    let f = FightDef { id: "razzi sul carro".into(), ours: Vec::new(), rank: 0, cover: 0, foe_cover: 0, foe: Some("r_rpg".into()), quality: 3, foes_n: vec![3], start_m: 20.0, mode: Mode::Stand, tank: true, coax: false, hunters: false, scatter_m: 0.0, ..Default::default() };
    // Act
    let lost: f32 = (0..6).map(|s| bench.play(&f, 3, 40 + s).tank_lost).sum::<f32>() / 6.0;
    // Assert
    assert!(lost > 0.0, "the rockets reach the tank: {lost}");
}

#[test]
fn a_kamikazes_charge_lands_before_the_fight_is_told() {
    // Arrange: a medic, whose pistol barely reaches, and a kamikaze running at him from 12 m
    let (cfg, content) = shipped();
    let file = small(1);
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    let f = FightDef { id: "kamikaze".into(), ours: vec!["medic".into()], rank: 0, cover: 0, foe_cover: 0, foe: Some("r_bomber".into()), quality: 3, foes_n: vec![1], start_m: 12.0, mode: Mode::Stand, tank: false, coax: true, hunters: false, scatter_m: 0.0, ..Default::default() };
    // Act
    let lost: u32 = (0..20).map(|s| bench.play(&f, 1, 70 + s).ours_lost).sum();
    // Assert: a charge that reaches him kills him (400 against his 100)
    assert!(lost > 0, "the medic never fell to a kamikaze in 20 fights");
}

#[test]
fn a_man_crouched_in_light_cover_is_still_hit_by_aimed_fire() {
    // Arrange: two of ours behind light cover, four raiders in the open 15 m off, both lines standing
    let (cfg, content) = shipped();
    let mut file = small(RUNS);
    file.fight = vec![riflemen("al riparo leggero", 2, 1, &[4], 15.0)];
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    // Act
    let rows = bench.cells(&file.fight);
    // Assert: light cover takes a third off the odds, not all of them
    assert!(rows[0].ours_lost > 0.2, "our men in light cover fall too: {} a fight", rows[0].ours_lost);
}

/// Not a test: prints the test's rows, to read the bench's numbers while it is being set up
/// (`cargo test --profile fast --test bench -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_a_few_rows() {
    let (cfg, content) = shipped();
    let mut file = small(RUNS);
    file.fight = vec![
        riflemen("un fuciliere", 1, 0, &[1, 2, 4], 15.0),
        riflemen("tre allo scoperto", 3, 0, &[4], 18.0),
        riflemen("tre al riparo pesante", 3, 2, &[4], 18.0),
    ];
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    let t = std::time::Instant::now();
    let rep = bench.run();
    println!("{}\n{}\n{:.1} s", bench.fights_md(&rep), bench.csv(&rep), t.elapsed().as_secs_f32());
}

#[test]
fn a_sniper_close_in_is_no_better_than_a_rifleman() {
    // Arrange: one of ours and a raider rifleman 10 m apart in the open, a sniper and then a rifleman
    // (design/bilanciamento.md R12: a scope close in aims worse, `weapon.sniper.near_m`)
    let (cfg, content) = shipped();
    let mut file = small(80);
    file.ours = vec!["rifle".into(), "sniper".into()];
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    let one = |id: &str| FightDef { id: id.into(), ours: vec![id.into()], rank: 0, cover: 0, foe_cover: 0, foe: Some("r_rifle".into()), quality: 3, foes_n: vec![1], start_m: 10.0, mode: Mode::Stand, tank: false, coax: true, hunters: false, scatter_m: 0.0, ..Default::default() };
    // Act
    let rows = bench.cells(&[one("sniper"), one("rifle")]);
    // Assert
    assert!(rows[0].score() < rows[1].score(), "the sniper {:.2}, the rifleman {:.2}", rows[0].score(), rows[1].score());
}

#[test]
fn hunters_sent_after_the_tank_hurt_it_far_more_than_a_band_of_the_same_size() {
    // Arrange: our tank alone, its coax on, against six raiders of a band of quality 2, 30 m off: a plain band, then
    // a hunter wave's (design/bilanciamento.md C1: more rocket men, steadier under losses; the director, 2026-12-17)
    let (cfg, content) = shipped();
    let file = small(RUNS);
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    let band = |hunters: bool| FightDef { id: format!("cacciatori {hunters}"), ours: Vec::new(), rank: 0, cover: 0, foe_cover: 0, foe: None, quality: 2, foes_n: vec![6], start_m: 30.0, mode: Mode::Stand, tank: true, coax: true, hunters, scatter_m: 0.0, ..Default::default() };
    // Act
    let rows = bench.cells(&[band(false), band(true)]);
    // Assert
    assert!(rows[1].tank_lost > rows[0].tank_lost + 0.2, "the tank's hull lost: a plain band {:.2}, hunters {:.2}", rows[0].tank_lost, rows[1].tank_lost);
}

/// Four riflemen of ours in light cover, holding, and a band of `quality` and `n` men walking at them from 45 m over a
/// field strewn with light cover, a block about every 8 m (production/piano-ia-bilanciamento.md, «IA»).
fn among_cover(quality: u8, n: usize) -> FightDef {
    FightDef { id: format!("tra ripari {quality} {n}"), ours: vec!["rifle".into(); 4], rank: 0, cover: 1, foe_cover: 0, foe: None, quality, foes_n: vec![n], start_m: 45.0, mode: Mode::Hold, tank: false, coax: true, hunters: false, scatter_m: 8.0, ..Default::default() }
}

#[test]
fn a_band_fired_on_in_the_open_runs_for_the_cover_round_it_within_three_seconds() {
    // Arrange: a regular band of eight, fired on as it comes on in the open
    let (cfg, content) = shipped();
    let file = small(RUNS);
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    // Act
    let rows = bench.cells(&[among_cover(3, 8)]);
    let row = &rows[0];
    // Assert: most of its men down, in cover or on their way to it within 3 s, nine times in ten
    let share = row.grounded as f32 / row.hit_open.max(1) as f32;
    assert!(row.hit_open * 2 > row.runs, "fired on in the open in {} of {} runs", row.hit_open, row.runs);
    assert!(share >= 0.9, "in cover in time in {:.0}% of the runs", share * 100.0);
}

#[test]
fn an_engaged_band_that_can_neither_hit_nor_be_hit_goes_looking_instead_of_standing() {
    // Arrange: a regular band of six among the blocks: its men and ours see each other's heads over them, not a body
    let (cfg, content) = shipped();
    let file = small(RUNS);
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    // Act
    let rows = bench.cells(&[among_cover(3, 6)]);
    let row = &rows[0];
    // Assert: engaged and idle, no man moving and no round fired, for more than 20 s in under 3 runs in 100
    let share = row.stalled as f32 / row.runs as f32;
    assert!(share < 0.03, "stalled in {:.0}% of the runs", share * 100.0);
}

/// The small bench file with a short run of `[run]`: `runs` runs of three sectors, the losses tried at the second.
fn small_run(runs: u32) -> BenchCfg {
    let duels = "runs = 1\nseed = 7\nstep_hz = 60.0\nmax_s = 90.0\nfield_m = 160\ngap_m = 3.0\nrank_n = 5\ncover_h_m = 1.2\n\
         duel_m = [15.0]\nduel_cover = [0]\nduel_ranks = [0]\nduel_quality = 3\nours = [\"rifle\"]\nfoes = [\"r_rifle\"]\n";
    let run = format!(
        "[run]\nruns = {runs}\nsectors = 3\nhull = \"light\"\nstart = [\"rifle\", \"mg\", \"scout\"]\nbuy = [\"rifle\", \"rifle\"]\n\
         recruit = \"recruit\"\nrounds = [\"frag\", \"heat\"]\nrestock = 3\nsector_s = 440.0\ncamps_k = 1.0\nassault_k = 1.5\n\
         worth = [2.0, 2.4, 2.9, 3.5]\nrack_worth = 0.5\npatrols_met = 0.5\npatrol_m = 30.0\nfinal_cover = 1\ncamp_m = 40.0\nambush_m = 20.0\nwave_m = 45.0\nloss_at = 2\n"
    );
    BenchCfg::parse(&format!("{duels}{run}")).expect("the test's bench file with a run")
}

#[test]
fn a_simulated_run_is_the_same_on_the_same_seed_and_an_army_lost_enters_the_sector_without_men() {
    let (cfg, content) = shipped();
    let file = small_run(4);
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    let r = bench.runs().expect("the run is played");
    assert_eq!(Some(&r), bench.runs().as_ref(), "the same seed plays the same runs");
    assert_eq!(r.base.entered[0], 4, "every run enters the first sector");
    // the losses come at the start of the second sector: all the squads lost, none of our men enters it
    let s = 1;
    assert!(r.base.entered[s] > 0 && r.base.ours_in[s] > 0.0, "as they come, our men enter the second sector");
    assert!(r.all.entered[s] > 0, "the tank reaches the second sector");
    assert_eq!(r.all.ours_in[s], 0.0, "with every squad lost, the tank enters alone");
}

#[test]
fn the_simulated_gunner_spends_the_rack_and_without_it_we_lose_more() {
    let (cfg, content) = shipped();
    let file = small_run(6);
    let bench = Bench::new(&cfg, &content, &file).expect("the bench");
    let r = bench.runs().expect("the run is played");
    // the gun on the Horde's men kills what would hurt the tank: with it silent, the first sector wears the tank more
    let worn = |x: &rustline::bench::run::RunReport| x.tank_by[0].iter().sum::<f32>();
    assert!(worn(&r.no_gun) > worn(&r.base), "the gun silent costs the tank: {} against {}", worn(&r.no_gun), worn(&r.base));
}

#[test]
fn the_middle_players_rate_is_the_mean_of_the_two_runs_and_blank_where_too_few_arrive() {
    use rustline::bench::run::{RunReport, Runs};
    let rep = |entered: [u32; 2], passed: [u32; 2]| RunReport { runs: 100, entered: entered.to_vec(), passed: passed.to_vec(), ..Default::default() };
    let r = Runs { base: rep([100, 90], [100, 45]), no_gun: rep([100, 9], [50, 9]), ..Default::default() };
    assert_eq!(r.middle(0), Some(0.75), "the mean of 100% and 50%");
    assert_eq!(r.middle(1), None, "9 runs of 100 with the gun silent: too few to read a share from");
    assert_eq!(r.middle(2), None, "no such sector");
}
