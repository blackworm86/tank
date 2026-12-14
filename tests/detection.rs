//! Step P3 of design/percezione-informazione.md (§12): the sighting counter. Each band keeps a counter from 0 to 100 on
//! each of our squads and on the tank; what its men see fills it at the rate of §3.2, its fastest eye counting, and it
//! empties once nobody looks. At `notice_sus` the band is suspicious of a point off by `notice_sus_err_m`, at 100 it has
//! seen. A shot fired in its cone and a man within `touch_m` fill it at once; a squad in ambush is noticed only within
//! `ambush_reveal_m`. On a flat grid with the men set by hand (the harness never walks them), the shipped values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{BandState, TargetKind, notice_rate},
        combat::{Battle, Rules, TargetId},
        infantry::{Infantry, Pace, Side, Soldier, Squad},
        orders::Task,
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The band's leader; the band faces +z, so +z is ahead of it.
const LEAD: Vec2 = Vec2::new(100.0, 100.0);
/// Far from everything: where a man or the tank stands when he must not count.
const AWAY: Vec2 = Vec2::new(195.0, 5.0);

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

/// Flat ground 200 m square.
struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// One man of ours at `ours` at `pace` (on the move when `moving`: a path he never walks), a band of `men` raiders side
/// by side a metre apart round [`LEAD`] facing +z, the tank parked [`AWAY`]; nobody fires.
fn setup(cfg: &GameConfig, ours: Vec2, pace: Pace, moving: bool, men: usize) -> (Infantry, Battle, Tank) {
    let man = |p: Vec2| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, 1e6);
        m.cool = 1e9;
        m
    };
    let band: Vec<Soldier> = (0..men).map(|k| man(LEAD + Vec2::new(k as f32 - (men - 1) as f32 * 0.5, 0.0))).collect();
    let mut inf = Infantry {
        squads: vec![Squad::new(Side::Player, vec![man(ours)]), Squad::new(Side::Raider, band)],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    inf.squads[0].pace = pace;
    if moving {
        let Infantry { squads, nav, .. } = &mut inf;
        squads[0].soldiers[0].go_to(nav, &cfg.pathing, Vec2::new(ours.x + 40.0, ours.y));
        assert!(squads[0].soldiers[0].moving(), "he is on the move");
    }
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, men, 2, vec![LEAD]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

/// The band's counter on our squad.
fn meter(b: &Battle) -> f32 {
    b.notice_m(0, TargetId::Squad(0))
}

/// Steps until `done` holds or `secs` pass; the seconds it took, if it held.
fn until(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32, done: impl Fn(&Battle) -> bool) -> Option<f32> {
    let r = rules(cfg);
    let mut t = 0.0;
    while t < secs {
        b.step(&r, inf, tank, None, DT);
        t += DT;
        if done(b) {
            return Some(t);
        }
    }
    None
}

#[test]
fn the_notice_times_match_the_design_table() {
    // Arrange: the shipped counter, a calm band, its 32 m sight (design/percezione-informazione.md §3.2).
    let cfg = shipped_config();
    let p = &cfg.ai.perception;
    let reach = cfg.ai.sight_m;
    assert_eq!(reach, 32.0);
    let time = |d: f32, pace: Pace, veiled: bool, kind: TargetKind| {
        let r = notice_rate(p, d, reach, pace, true, 0, veiled, kind, BandState::Calm, false);
        (r > 0.0).then(|| 100.0 / r)
    };
    // Act, assert: the seven rows of the table, at the edge and at half the sight, within 10 %.
    let rows: [(&str, Pace, bool, TargetKind, Option<f32>, f32); 7] = [
        ("Corsa allo scoperto", Pace::Run, false, TargetKind::Man, Some(3.0), 0.9),
        ("Passo allo scoperto", Pace::Walk, false, TargetKind::Man, Some(6.0), 1.7),
        ("Avanzata lenta allo scoperto", Pace::Slow, false, TargetKind::Man, Some(12.0), 3.4),
        ("Furtiva allo scoperto", Pace::Crawl, false, TargetKind::Man, Some(24.0), 6.9),
        ("Furtiva dentro una siepe", Pace::Crawl, true, TargetKind::Man, None, 23.0),
        ("Esploratore furtivo dentro una siepe", Pace::Crawl, true, TargetKind::Scout, None, 46.0),
        ("Carro al passo della fanteria", Pace::Walk, false, TargetKind::Tank, Some(1.5), 0.4),
    ];
    for (what, pace, veiled, kind, edge, half) in rows {
        let (e, h) = (time(reach, pace, veiled, kind), time(reach * 0.5, pace, veiled, kind));
        match (edge, e) {
            (Some(want), Some(got)) => assert!((got / want - 1.0).abs() <= 0.1, "{what} at the edge: {got:.2} s, the table {want} s"),
            (None, None) => {}
            _ => panic!("{what} at the edge: {e:?}, the table {edge:?}"),
        }
        let h = h.unwrap_or_else(|| panic!("{what} at half the sight: never"));
        assert!((h / half - 1.0).abs() <= 0.1, "{what} at half the sight: {h:.2} s, the table {half} s");
    }
}

#[test]
fn a_man_crawling_in_a_hedge_at_the_edge_is_never_noticed() {
    // Arrange: our man crawling inside a hedge just within the band's sight, ahead of it.
    let cfg = shipped_config();
    let at = LEAD + Vec2::new(0.0, cfg.ai.sight_m - 0.5);
    let hedge = |inf: &mut Infantry| {
        let n = inf.nav.n[0] * inf.nav.n[1];
        inf.nav.veil = vec![0.0; n];
        let c = inf.nav.cell_at(at).expect("on the grid");
        let k = inf.nav.idx_of(c);
        inf.nav.veil[k] = 1.5;
    };
    let (mut inf, mut b, tank) = setup(&cfg, at, Pace::Crawl, true, 3);
    hedge(&mut inf);
    // Act: 30 s.
    let noticed = until(&cfg, &mut inf, &mut b, &tank, 30.0, |b| meter(b) > 0.0);
    // Assert: the counter never moves, the band stays at ease.
    assert_eq!(noticed, None, "crawling in a hedge at the edge: never");
    assert_eq!(b.bands[0].state, BandState::Calm);

    // Arrange: the same hedge, our man walking in it: the hedge slows the counter, it does not blind the band.
    let (mut inf, mut b, tank) = setup(&cfg, at, Pace::Walk, true, 3);
    hedge(&mut inf);
    // Act, assert: noticed as the formula says, to notice_sus at a calm band's rate and on at a suspicious one's,
    // within 10 % (a thought's delay).
    let p = &cfg.ai.perception;
    let d = at.distance(LEAD);
    let rate = |alert| notice_rate(p, d, cfg.ai.sight_m, Pace::Walk, true, 0, true, TargetKind::Man, alert, false);
    let want = p.notice_sus / rate(BandState::Calm) + (100.0 - p.notice_sus) / rate(BandState::Suspicious);
    let t = until(&cfg, &mut inf, &mut b, &tank, 30.0, |b| meter(b) >= 100.0).expect("walking in the hedge: noticed");
    assert!((t / want - 1.0).abs() <= 0.1, "walking in the hedge at the edge: {t:.1} s, the formula {want:.1} s");
}

#[test]
fn the_meter_falls_once_nobody_looks() {
    // Arrange: our man walking 28 m ahead of the band until its counter passes 30.
    let cfg = shipped_config();
    let p = &cfg.ai.perception;
    let (mut inf, mut b, tank) = setup(&cfg, LEAD + Vec2::new(0.0, 28.0), Pace::Walk, true, 3);
    until(&cfg, &mut inf, &mut b, &tank, 10.0, |b| meter(b) >= 30.0).expect("the counter rises");
    // Act: he is gone (out of every sight); past the last look's freshness and the hold, two seconds.
    inf.squads[0].soldiers[0].pos = AWAY;
    inf.squads[0].soldiers[0].path.clear();
    until(&cfg, &mut inf, &mut b, &tank, p.notice_fresh_s + p.notice_hold_s + 0.1, |_| false);
    let m1 = meter(&b);
    until(&cfg, &mut inf, &mut b, &tank, 2.0, |_| false);
    let m2 = meter(&b);
    // Assert: it falls at notice_decay a second.
    assert!(m1 > 2.0 * p.notice_decay, "still high when the fall starts: {m1}");
    assert!((m1 - m2 - 2.0 * p.notice_decay).abs() < 0.5, "from {m1} to {m2} in 2 s");
}

#[test]
fn at_35_the_band_is_suspicious_with_an_error_and_at_100_engaged() {
    // Arrange: our man walking 30 m ahead of the band.
    let cfg = shipped_config();
    let p = &cfg.ai.perception;
    let ours = LEAD + Vec2::new(0.0, 30.0);
    let (mut inf, mut b, tank) = setup(&cfg, ours, Pace::Walk, true, 3);
    // Act: until the counter reaches notice_sus.
    until(&cfg, &mut inf, &mut b, &tank, 10.0, |b| meter(b) >= p.notice_sus).expect("it reaches notice_sus");
    // Assert: suspicious of a point off by up to notice_sus_err, not a contact.
    assert_eq!(b.bands[0].state, BandState::Suspicious);
    let c = b.bands[0].contact.expect("a contact");
    assert!(!c.seen && c.err_m == p.notice_sus_err_m && c.at.distance(ours) <= p.notice_sus_err_m + 1e-3, "{c:?}");
    // Act: on to 100.
    until(&cfg, &mut inf, &mut b, &tank, 10.0, |b| meter(b) >= 100.0).expect("it reaches 100");
    // Assert: engaged, the contact where he is.
    assert_eq!(b.bands[0].state, BandState::Engaged);
    let c = b.bands[0].contact.expect("a contact");
    assert!(c.seen && c.at.distance(ours) < 1e-3, "{c:?}");
}

#[test]
fn a_shot_is_seen_at_once_inside_the_cone() {
    // Arrange: our man crawling still 20 m ahead of the band (17 s to fill), his rifle ready.
    let cfg = shipped_config();
    let ours = LEAD + Vec2::new(0.0, 20.0);
    assert!(cfg.role[0].range_m > 20.0, "his rifle reaches the band");
    let (mut inf, mut b, tank) = setup(&cfg, ours, Pace::Crawl, false, 3);
    inf.squads[0].soldiers[0].cool = 0.0;
    // Act: until his first round.
    let shot = until(&cfg, &mut inf, &mut b, &tank, 3.0, |b| b.tracers.iter().any(|t| t.side == Side::Player)).expect("he fires");
    let before = meter(&b);
    let seen = until(&cfg, &mut inf, &mut b, &tank, 1.0, |b| b.bands[0].state == BandState::Engaged);
    // Assert: unnoticed before it, seen within a thought of it.
    assert!(before < 100.0, "not seen before his shot ({shot:.2} s): {before}");
    assert!(seen.is_some(), "seen within a second of his shot");
    assert_eq!(meter(&b), 100.0);
}

#[test]
fn six_men_looking_fill_the_meter_no_faster_than_one() {
    // Arrange, act: our man walking 30 m ahead of a band of one, then of six.
    let cfg = shipped_config();
    let ours = LEAD + Vec2::new(0.0, 30.0);
    let time = |men: usize| {
        let (mut inf, mut b, tank) = setup(&cfg, ours, Pace::Walk, true, men);
        until(&cfg, &mut inf, &mut b, &tank, 20.0, |b| meter(b) >= 100.0).expect("noticed")
    };
    let (one, six) = (time(1), time(6));
    // Assert: the band keeps its fastest eye, not the sum of them.
    assert!(six >= one * 0.85, "one man {one:.2} s, six men {six:.2} s");
}

#[test]
fn a_squad_in_ambush_is_noticed_only_within_ambush_reveal() {
    // Arrange: our man standing still in ambush 2 m beyond ambush_reveal, ahead of the band.
    let cfg = shipped_config();
    let reveal = cfg.infantry.ambush_reveal_m;
    let ambush = |d: f32| {
        let (mut inf, b, tank) = setup(&cfg, LEAD + Vec2::new(0.0, d), Pace::Walk, false, 3);
        inf.squads[0].task = Task::Ambush { set: true, sprung: None };
        (inf, b, tank)
    };
    let (mut inf, mut b, tank) = ambush(reveal + 2.0);
    // Act, assert: 10 s, never.
    assert_eq!(until(&cfg, &mut inf, &mut b, &tank, 10.0, |b| meter(b) > 0.0), None, "beyond ambush_reveal: unseen");
    // Arrange: 2 m within it.
    let (mut inf, mut b, tank) = ambush(reveal - 2.0);
    // Act, assert: noticed.
    assert!(until(&cfg, &mut inf, &mut b, &tank, 10.0, |b| meter(b) >= 100.0).is_some(), "within ambush_reveal: noticed");
}
