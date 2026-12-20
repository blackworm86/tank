//! Step G1 of design/ia-generale.md (§2.1): the Horde's small bands. The men of a camp or a wave are parted into
//! bands of `band_max` at most, each with a leader and the specialist of its role; the same men come out as went in,
//! but for the fillers who took a trade; a band whose specialist falls is a band of riflemen; no two bands rest on
//! one spot; a camp's bands hold their camp. The shipped `[ai]` values; a flat grid with the bands set by hand.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    horde::{
        bands::{Formed, Group, form, wanted},
        trades::{camp_extras, hunters, squad_kinds, wave_kinds},
    },
    systems::{
        ai::Post,
        combat::{Battle, Rules},
        command::{BandRole, BandView, Command, Place, PlaceKind, Task, deploy},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
    },
};

/// The dice's seeds the camps and the waves are rolled on.
const SEEDS: std::ops::Range<u64> = 1..40;
/// A camp's and a wave's men before its extras, as the first sectors and the last have them.
const MEN: [usize; 3] = [9, 11, 14];
/// The player comes in on the west, the exit is on the east.
const START: Vec2 = Vec2::new(5.0, 100.0);
const EXIT: Vec2 = Vec2::new(195.0, 100.0);
/// The camp of the hand-made world.
const CAMP: Vec2 = Vec2::new(100.0, 100.0);

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// A die in [0, 1) from `seed`.
fn dice(seed: u64) -> impl FnMut() -> f32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn is_filler(k: &str) -> bool {
    k == "r_rifle" || k == "r_rabble"
}

/// Every camp of every tier and quality on [`SEEDS`], its men and the bands they make.
fn camps(cfg: &GameConfig) -> Vec<(u8, Vec<&'static str>, Vec<BandRole>, Vec<Formed>)> {
    let k = &cfg.ai.command;
    let mut out = Vec::new();
    for seed in SEEDS {
        for tier in 1..=3u8 {
            for q in 1..=5u8 {
                let mut roll = dice(seed * 31 + u64::from(tier) * 7 + u64::from(q));
                let mut men = squad_kinds(q, "orda", MEN[usize::from(tier) - 1], &mut roll);
                men.extend(camp_extras(tier, &mut roll));
                let want = wanted(Group::Camp, tier, roll());
                let bands = form(&men, &want, k.band_max as usize, k.at_per_band as usize);
                out.push((tier, men, want, bands));
            }
        }
    }
    out
}

#[test]
fn a_camp_parts_into_bands_of_band_max_at_most_each_led_and_none_empty() {
    // Arrange
    let cfg = shipped_config();
    let max = cfg.ai.command.band_max as usize;

    // Act
    let all = camps(&cfg);

    // Assert
    for (tier, men, _, bands) in &all {
        assert_eq!(bands.len(), men.len().div_ceil(max), "as few bands as hold the {} men of a camp of tier {tier}", men.len());
        for b in bands {
            assert!((1..=max).contains(&b.kinds.len()), "a band of {} men: {b:?}", b.kinds.len());
            assert!(is_filler(b.kinds[0]) || b.kinds.iter().all(|k| !is_filler(k)), "a rifleman or one of the rabble leads where there is one: {b:?}");
        }
    }
}

#[test]
fn a_camp_has_the_roles_its_tier_asks_for_each_with_its_specialist() {
    // Arrange
    let cfg = shipped_config();

    // Act
    let all = camps(&cfg);

    // Assert
    for (tier, men, want, bands) in &all {
        for (i, role) in want.iter().take(bands.len()).enumerate() {
            assert_eq!(bands[i].role, *role, "band {i} of a camp of tier {tier} of {men:?}");
            assert!(bands[i].kinds.iter().any(|k| role.specialists().contains(k)), "the {} band has its specialist: {:?}", role.name(), bands[i]);
        }
        for b in bands {
            assert!(b.role == BandRole::Rifles || b.kinds.iter().any(|k| b.role.specialists().contains(k)), "no role without its specialist: {b:?}");
        }
    }
}

#[test]
fn the_same_men_come_out_but_for_the_fillers_who_took_a_trade() {
    // Arrange
    let cfg = shipped_config();

    // Act
    let all = camps(&cfg);

    // Assert
    for (_, men, _, bands) in &all {
        let out: Vec<&str> = bands.iter().flat_map(|b| b.kinds.iter().copied()).collect();
        assert_eq!(out.len(), men.len(), "as many men out as in");
        // every specialist who went in comes out; the men who came out as specialists and did not go in were fillers
        let count = |v: &[&str], k: &str| v.iter().filter(|x| **x == k).count();
        let mut kinds: Vec<&str> = men.iter().chain(&out).copied().filter(|k| !is_filler(k)).collect();
        kinds.sort_unstable();
        kinds.dedup();
        let made: usize = kinds
            .iter()
            .map(|k| {
                assert!(count(&out, k) >= count(men, k), "no {k} is lost: {men:?} -> {out:?}");
                count(&out, k) - count(men, k)
            })
            .sum();
        let fillers_in = men.iter().filter(|k| is_filler(k)).count();
        let fillers_out = out.iter().filter(|k| is_filler(k)).count();
        assert_eq!(fillers_in - fillers_out, made, "each new specialist was a filler: {men:?} -> {out:?}");
    }
}

#[test]
fn a_wave_of_hunters_leads_with_an_anti_tank_band_of_two_rockets_or_more() {
    // Arrange
    let cfg = shipped_config();
    let k = &cfg.ai.command;

    for seed in SEEDS {
        for tier in 1..=3u8 {
            let mut roll = dice(seed * 17 + u64::from(tier));
            let mut men = wave_kinds(tier, "orda", MEN[usize::from(tier) - 1], seed as u32, tier, f64::from(roll()), &mut roll);
            hunters(&mut men, 0.6);

            // Act
            let bands = form(&men, &wanted(Group::Wave, tier, roll()), k.band_max as usize, k.at_per_wave_band as usize);

            // Assert
            assert_eq!(bands[0].role, BandRole::AntiTank);
            assert!(bands[0].kinds.iter().filter(|x| **x == "r_rpg").count() >= k.at_per_wave_band as usize, "{:?}", bands[0]);
            assert!(bands.iter().all(|b| b.kinds.len() <= k.band_max as usize));
            assert_eq!(bands.iter().map(|b| b.kinds.len()).sum::<usize>(), men.len());
        }
    }
}

/// A flat world: a band of `kinds` round each of `at`, made with the role its men give it.
fn world(cfg: &GameConfig, bands: &[(Vec2, &[&'static str], BandRole)]) -> (Infantry, Battle) {
    let role = |id: &str| cfg.role.iter().position(|r| r.id == id).unwrap_or_else(|| panic!("the role {id} is shipped"));
    let man = |p: Vec2, id: &str| Soldier::new(role(id), p, 1.0, 0.0, cfg.infantry.hp);
    let mut squads = vec![Squad::new(Side::Player, vec![man(Vec2::new(195.0, 195.0), "rifle")])];
    for &(at, kinds, _) in bands {
        squads.push(Squad::new(Side::Raider, kinds.iter().enumerate().map(|(i, k)| man(at + Vec2::new(i as f32, 0.0), k)).collect()));
    }
    let inf = Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut b = Battle::new(&cfg.combat, 7);
    for (k, &(at, kinds, role)) in bands.iter().enumerate() {
        b.add_band(&cfg.ai, k + 1, kinds.len(), 3, vec![at]);
        b.bands[k].role = role;
    }
    (inf, b)
}

#[test]
fn a_band_whose_specialist_falls_is_a_band_of_riflemen() {
    // Arrange
    let cfg = shipped_config();
    let (mut inf, b) = world(&cfg, &[(CAMP, &["r_rifle", "r_rifle", "r_rpg", "r_rifle"], BandRole::AntiTank)]);
    let before = b.band_role(&cfg.role, &inf, 0);

    // Act: the rocket man falls
    inf.squads[1].soldiers[2].hp = 0.0;

    // Assert
    assert_eq!(before, BandRole::AntiTank);
    assert_eq!(b.band_role(&cfg.role, &inf, 0), BandRole::Rifles);
    assert_eq!(b.bands[0].role, BandRole::AntiTank, "the role it was made with stays written");
}

#[test]
fn bands_sent_to_wait_at_one_place_rest_on_posts_of_their_own() {
    // Arrange
    let cfg = shipped_config();
    let gap = cfg.ai.command.rest_gap_m;
    let rifles: &[&'static str] = &["r_rifle", "r_rifle", "r_rifle", "r_rifle"];
    let far = |i: usize| Vec2::new(20.0 + 40.0 * i as f32, 30.0);
    let (mut inf, mut b) = world(&cfg, &[(far(0), rifles, BandRole::Rifles), (far(1), rifles, BandRole::Rifles), (far(2), rifles, BandRole::Rifles), (far(3), rifles, BandRole::Rifles)]);
    b.command = Some(Command { level: 2, places: vec![Place { kind: PlaceKind::Depot, at: CAMP, face: 0.0, value: 1.0 }], start: START, exit: EXIT, ..Default::default() });

    // Act: all four are sent to the same place
    let r = rules(&cfg);
    for k in 0..4 {
        b.apply_task(&r, &mut inf, k, Task::Reserve(0));
    }

    // Assert
    let posts: Vec<Vec2> = b.bands.iter().map(|band| band.wps[0]).collect();
    assert_eq!(posts[0], CAMP, "the first takes the place itself");
    for i in 0..4 {
        assert!(posts[i].distance(CAMP) <= gap * 3.0 + 0.01, "band {i} rests by the place: {posts:?}");
        for j in 0..i {
            assert!(posts[i].distance(posts[j]) >= gap - 0.01, "bands {j} and {i} rest {gap} m apart or more: {posts:?}");
        }
    }
}

#[test]
fn a_camps_bands_hold_their_camp_at_the_deployment_and_keep_their_posts() {
    // Arrange: a garrison on the camp, a band of the camp 20 m from it, a free band; a camp and a height to deploy on
    let cfg = shipped_config();
    let rifles: &[&'static str] = &["r_rifle", "r_rifle", "r_rifle", "r_rifle"];
    let outer = CAMP + Vec2::new(20.0, 0.0);
    let (mut inf, mut b) = world(&cfg, &[(CAMP, rifles, BandRole::Rifles), (outer, rifles, BandRole::Rifles), (Vec2::new(40.0, 100.0), rifles, BandRole::Rifles)]);
    (b.bands[0].post, b.bands[1].post) = (Post::Camp, Post::Camp);
    let places = vec![Place { kind: PlaceKind::Camp, at: CAMP, face: 0.0, value: 1.0 }, Place { kind: PlaceKind::Rise, at: Vec2::new(60.0, 60.0), face: 0.0, value: 0.5 }];

    // Act
    b.deploy_command(&rules(&cfg), &mut inf, Command { level: 1, places, start: START, exit: EXIT, radio_post: Some(0), ..Default::default() });

    // Assert
    let tasks = &b.command.as_ref().expect("the commander").tasks;
    assert_eq!((tasks[0], tasks[1]), (Some(Task::Hold(0)), Some(Task::Hold(0))), "both bands of the camp hold it");
    assert_eq!((b.bands[0].post, b.bands[0].wps[0]), (Post::Camp, CAMP));
    assert_eq!((b.bands[1].post, b.bands[1].wps[0]), (Post::Camp, outer), "the band round the camp keeps its own post");
    assert_eq!(tasks[2], Some(Task::Watch(1)), "the free band is dealt the next place, not the camp's guard");
}

#[test]
fn a_patrols_round_never_runs_between_two_places_on_one_spot() {
    // Arrange: two places 4 m apart worth most (a camp's site and its centre), two more far off; bands to spare
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let place = |kind, x: f32, z: f32, value| Place { kind, at: Vec2::new(x, z), face: 0.0, value };
    let places = vec![place(PlaceKind::Town, 100.0, 100.0, 0.9), place(PlaceKind::Town, 104.0, 100.0, 0.8), place(PlaceKind::Rise, 60.0, 60.0, 0.5), place(PlaceKind::Rise, 150.0, 150.0, 0.4)];
    let bands: Vec<BandView> = (0..12).map(|i| BandView { at: Vec2::new(20.0 + 10.0 * i as f32, 100.0), alive: 4, anti_tank: false, engaged: None, broken: false, waiting: false, role: BandRole::Rifles, bound: false }).collect();

    // Act
    let tasks = deploy(k, 1, &places, None, &bands);

    // Assert: some bands patrol, each between two places a round's length apart
    let rounds: Vec<(usize, usize)> = tasks.iter().filter_map(|t| if let Some(Task::Patrol(a, c)) = t { Some((*a, *c)) } else { None }).collect();
    assert!(!rounds.is_empty(), "bands to spare patrol: {tasks:?}");
    for (a, c) in rounds {
        assert!(places[a].at.distance(places[c].at) >= k.rest_gap_m, "a round between places {a} and {c}, {} m apart", places[a].at.distance(places[c].at));
    }
}
