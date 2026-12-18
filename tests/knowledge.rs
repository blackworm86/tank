//! The holes of omniscience closed (design/percezione-informazione.md §6.3, step P6): a wave enters calm from the map's
//! edge on the road and goes only where a report sends it; a raider hit from the dark guesses the direction, not the
//! muzzle; a band aims only at a squad it has seen; and no band acts on what it never learnt (100 seeds: every contact
//! has its origin, `Contact::why`). The kamikaze's own test is in tests/horde_trades.rs, beside its harness.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::{
        catalog::Catalog,
        sector::{horde_band, wave_start},
    },
    config::GameConfig,
    content::data::load,
    systems::{
        ai::{BandState, Contact, Why},
        combat::{Battle, Notice, Rules, TargetId, target_squad},
        infantry::{Infantry, Posture, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
    world::{MapLand, VoxelMap, generate_map_with, geography::MapPick},
};

const DT: f32 = 1.0 / 60.0;

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// A sector's map, its land, its main road as points.
fn sector(cfg: &GameConfig) -> (VoxelMap, MapLand, Vec<Vec2>) {
    let pick = MapPick::from_ids(Some("forest"), Some("villages"), Some("river"), Some("open"), None).expect("pick");
    let (map, land) = generate_map_with(cfg, 1955, &pick).expect("the map generates");
    let road: Vec<Vec2> = land.roads.main.iter().map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5)).collect();
    (map, land, road)
}

#[test]
fn a_wave_enters_calm_from_the_map_edge_on_the_road() {
    // Arrange
    let cfg = shipped_config();
    let (map, _, road) = sector(&cfg);
    let side = map.side_m();
    let exit = *road.last().expect("a road");
    let tank_at = road[road.len() / 2];
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    let cat = Catalog::from_content(&content);
    // Act
    let (at, wps) = wave_start(side, &road, exit, &[], 0.0, &cfg.ai.perception, &[]);
    let mut inf = Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, tank_at, 0.0).expect("our squads");
    let mut b = Battle::new(&cfg.combat, 7);
    let (bi, _) = horde_band(&cfg, &cat, &map, &mut inf, &mut b, at, &["r_rifle", "r_rifle"], 2, 1, wps).expect("the band comes down");
    // Assert: at the edge, on the road, calm, knowing nothing
    let edge = at.x.min(at.y).min(side - at.x).min(side - at.y);
    assert!(edge <= 12.0, "at the map's edge: {at}, {edge:.1} m in");
    // on the road, or at the edge's point nearest its end when it stops short of the edge
    let r0 = road.iter().copied().min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))).expect("a road");
    let r0_edge = r0.x.min(r0.y).min(side - r0.x).min(side - r0.y);
    assert!(at.distance(r0) <= 2.0 || at.distance(r0) <= r0_edge + 1.0, "on the road or at the edge before it: {at}, road {r0}");
    assert_eq!(b.bands[bi].state, BandState::Calm);
    assert!(b.bands[bi].contact.is_none(), "it knows nothing");
}

#[test]
fn a_wave_with_no_report_walks_the_road_and_one_with_a_report_goes_to_it() {
    // Arrange
    let cfg = shipped_config();
    let (map, _, road) = sector(&cfg);
    let side = map.side_m();
    let exit = *road.last().expect("a road");
    let keep = cfg.ai.perception.report_keep_s;
    let report = Contact { at: Vec2::new(90.0, 140.0), err_m: 6.0, t: 100.0, seen: true, why: Why::Seen };
    // Act
    let (at, blind) = wave_start(side, &road, exit, &[], 110.0, &cfg.ai.perception, &[]);
    let (_, told) = wave_start(side, &road, exit, &[report], 110.0, &cfg.ai.perception, &[]);
    let (_, stale) = wave_start(side, &road, exit, &[report], 100.0 + keep + 1.0, &cfg.ai.perception, &[]);
    // Assert: no report, the road from where it entered on; a fresh one, to it; a stale one, the road again
    assert!(blind.len() >= 3, "the road's points: {blind:?}");
    for w in &blind[1..] {
        assert!(road.iter().any(|p| p.distance(*w) <= 2.0), "on the road: {w}");
    }
    assert!(blind.last().is_some_and(|l| l.distance(at) > side * 0.4), "along it, far from the edge it came in by");
    assert_eq!(told.last(), Some(&report.at), "to the report: {told:?}");
    assert_eq!(stale, blind, "a stale report sends it nowhere");
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

/// Our men (squad 0, riflemen facing `ours_face`) and raider bands (each man where and which way) on flat ground; our
/// tank far off at (20, 20), out of the fight.
fn flat(cfg: &GameConfig, ours: &[Vec2], ours_face: f32, bands: &[&[(Vec2, f32)]]) -> (Infantry, Battle, Tank) {
    let rifle = cfg.role.iter().position(|r| r.id == "rifle").expect("rifle");
    let r_rifle = cfg.role.iter().position(|r| r.id == "r_rifle").expect("r_rifle");
    let mut squads = vec![Squad::new(Side::Player, ours.iter().map(|&p| Soldier::new(rifle, p, 1.0, ours_face, cfg.infantry.hp)).collect())];
    for men in bands {
        squads.push(Squad::new(Side::Raider, men.iter().map(|&(p, h)| Soldier::new(r_rifle, p, 1.0, h, cfg.enemy.hp)).collect()));
    }
    let inf = Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut b = Battle::new(&cfg.combat, 7);
    for (k, men) in bands.iter().enumerate() {
        b.add_band(&cfg.ai, k + 1, men.len(), 3, vec![men[0].0]);
    }
    b.tank_hp = 0.0;
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = Vec2::new(20.0, 20.0);
    (inf, b, tank)
}

#[test]
fn a_raider_hit_from_the_dark_guesses_the_direction_not_the_muzzle() {
    // Arrange: a raider at (100, 120) facing north; our tank 50 m behind him (beyond his sight, his back to it), its
    // turret on him; our man far off, holding his fire
    let cfg = shipped_config();
    let r = rules(&cfg);
    let (mut inf, mut b, mut tank) = flat(&cfg, &[Vec2::new(190.0, 190.0)], 0.0, &[&[(Vec2::new(100.0, 120.0), 0.0)]]);
    inf.squads[0].posture = Posture::Hold;
    b.tank_hp = b.tank_max;
    tank.pos = Vec2::new(100.0, 70.0);
    tank.turret_yaw = 0.0;
    let muzzle = tank.pos;
    let hp0 = inf.squads[1].soldiers[0].hp;
    // Act: the coax on him till he is first hit
    let mut hit = false;
    for _ in 0..60 * 10 {
        let m = &mut inf.squads[1].soldiers[0];
        m.heading = 0.0;
        let chest = Vec3::new(m.pos.x, m.y + 1.2, m.pos.y);
        b.step(&r, &mut inf, &tank, Some(chest), DT);
        if inf.squads[1].soldiers[0].hp < hp0 {
            hit = true;
            break;
        }
    }
    assert!(hit, "the coax hit him");
    // Assert: his band never saw the tank, so it guesses where from: off by up to hit_err_m, not seen
    assert!(b.notice_m(0, TargetId::Tank) < 100.0, "the band had not seen the tank");
    let c = b.bands[0].contact.expect("a contact from the hit");
    let err = cfg.ai.perception.hit_err_m;
    assert_eq!(c.why, Why::Hit, "{c:?}");
    assert!(!c.seen && c.err_m == err, "{c:?}");
    assert!(c.at.distance(muzzle) <= err * 1.5 + 3.0, "the direction, give or take: {c:?}");
}

#[test]
fn a_band_aims_its_doctrine_only_at_a_squad_it_has_seen() {
    // Arrange: two squads of ours, the nearer only half noticed, the farther seen
    let cfg = shipped_config();
    let (inf, mut b, _) = flat(&cfg, &[Vec2::new(105.0, 100.0)], 0.0, &[&[(Vec2::new(60.0, 100.0), 0.0)]]);
    let mut inf = inf;
    let mut far = inf.squads[0].soldiers[0].clone();
    far.pos = Vec2::new(140.0, 100.0);
    inf.squads.push(Squad::new(Side::Player, vec![far]));
    let at = Vec2::new(100.0, 100.0);
    // Act / Assert: nobody seen, no target
    assert_eq!(target_squad(&inf, &b.bands[0], at), None);
    b.bands[0].notice.push(Notice { target: TargetId::Squad(0), m: 50.0, rate: 0.0, rate_t: 0.0, from: Some(0), at });
    b.bands[0].notice.push(Notice { target: TargetId::Squad(2), m: 100.0, rate: 0.0, rate_t: 0.0, from: Some(0), at });
    assert_eq!(target_squad(&inf, &b.bands[0], at).map(|t| t.0), Some(2), "the seen squad, not the nearer one");
}

/// One seed's fight on flat ground: our squad of four holding still, two bands about, the tank off; each band's contact
/// checked against its origin as it is made. Returns how many were made.
fn check_origins(cfg: &GameConfig, seed: u64) -> usize {
    let mut k = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    let mut roll = move || {
        k = k.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((k >> 33) as f32) / (1u64 << 31) as f32
    };
    let ours: Vec<Vec2> = (0..4).map(|i| Vec2::new(100.0 + i as f32, 100.0)).collect();
    let mut band = || -> Vec<(Vec2, f32)> {
        let a = roll() * std::f32::consts::TAU;
        let d = 15.0 + roll() * 40.0;
        let c = Vec2::new(100.0, 100.0) + Vec2::new(a.sin(), a.cos()) * d;
        (0..3).map(|i| (c + Vec2::new(i as f32 * 1.5, 0.0), roll() * std::f32::consts::TAU)).collect()
    };
    let (b1, b2) = (band(), band());
    let face = (seed as f32 * 0.7).rem_euclid(std::f32::consts::TAU);
    let (mut inf, mut b, tank) = flat(cfg, &ours, face, &[&b1, &b2]);
    let r = rules(cfg);
    let p = &cfg.ai.perception;
    let mut made = 0;
    let mut last: Vec<Option<(f32, Vec2)>> = vec![None; b.bands.len()];
    for _ in 0..60 * 12 {
        b.step(&r, &mut inf, &tank, None, DT);
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        for (bi, band) in b.bands.iter().enumerate() {
            let Some(c) = band.contact else { continue };
            if last[bi] == Some((c.t, c.at)) {
                continue;
            }
            last[bi] = Some((c.t, c.at));
            made += 1;
            match c.why {
                // seen: the band's counter on one of ours reached 100 (a man within touch, a shot in view fill it at once),
                // or a glimpse at notice_sus, not seen and off by its error
                Why::Seen => assert!(band.notice.iter().any(|n| n.m >= 100.0) || (!c.seen && c.err_m > 0.0), "seed {seed}: band {bi} sees with no counter at 100: {c:?}"),
                Why::Heard => assert!(c.err_m > 0.0, "seed {seed}: a noise has its error: {c:?}"),
                Why::Hit => assert!(!c.seen && (c.err_m - p.hit_err_m).abs() < 1e-4, "seed {seed}: a hit from the dark: {c:?}"),
                Why::Bearing => assert!(!c.seen && c.err_m > 0.0, "a sniper's shot: a direction only: {c:?}"),
                Why::Shout | Why::Order => {}
            }
        }
    }
    made
}

#[test]
fn no_band_acts_on_what_it_never_learnt() {
    // Arrange
    let cfg = shipped_config();
    // Act / Assert: 100 seeds, every contact checked as it is made
    let made: usize = (0..100).map(|s| check_origins(&cfg, s)).sum();
    assert!(made > 50, "the seeds made contacts to check: {made}");
}

#[test]
fn a_wave_never_comes_in_within_wave_clear_m_of_our_tank_or_our_men() {
    // production/piano-ia-bilanciamento.md, «IA»: a wave entering beside the tank still at the road's end
    // Arrange: our tank on the road's end behind us, a squad of ours on its other end
    let cfg = shipped_config();
    let (map, _, road) = sector(&cfg);
    let side = map.side_m();
    let exit = *road.last().expect("a road");
    let (first, _) = wave_start(side, &road, exit, &[], 0.0, &cfg.ai.perception, &[]);
    let ours = [first, exit];
    // Act
    let (at, wps) = wave_start(side, &road, exit, &[], 0.0, &cfg.ai.perception, &ours);
    // Assert: far from every one of us, still on the map's edge, and its way set
    // the plan's number (the boundary is the point): the shipped value must keep to it
    let clear = 60.0_f32;
    for o in ours {
        assert!(at.distance(o) >= clear, "the wave comes in {:.0} m from {o}, under {clear} m", at.distance(o));
    }
    let edge = at.x.min(at.y).min(side - at.x).min(side - at.y);
    assert!(edge <= cfg.ai.perception.wave_edge_m, "at the map's edge: {at}, {edge:.1} m in");
    assert!(wps.len() >= 2, "a way to walk: {wps:?}");
}
