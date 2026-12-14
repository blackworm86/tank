//! Step P8 of design/percezione-informazione.md (§5, §12): the scouts. A scout fills a band's counter at half a
//! rifleman's rate, a still sniper at a quarter (`notice_target_k` by trade); a band a scout of ours watches for
//! `scout_watch_s` without a break shows its card (men, arms, radio, task); a sniper who sees a band's radio man or
//! runner marks him; a sniper's shot gives whoever it hits, or hears it, only a direction off by up to
//! `sniper_dir_err_deg`, and beyond `sniper_quiet_m` his firing does not show him. On a flat grid with the men set by
//! hand (the harness never walks them), the shipped values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::recon::Recon,
    config::GameConfig,
    presentation::cards::band_card,
    systems::{
        ai::Why,
        combat::{Battle, Rules, TargetId},
        infantry::{Infantry, Pace, Posture, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The band's leader; the band faces +z, so +z is ahead of it.
const LEAD: Vec2 = Vec2::new(100.0, 100.0);
/// Far from everything: where the tank stands out of it.
const AWAY: Vec2 = Vec2::new(195.0, 5.0);
/// An eye neither side ever loses: our men and the raiders live through anything.
const HP: f32 = 1e6;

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

fn role(cfg: &GameConfig, id: &str) -> usize {
    cfg.role.iter().position(|r| r.id == id).unwrap_or_else(|| panic!("the role {id}"))
}

/// One man of ours of trade `ours_role` at `ours` (on the move when `moving`: a path he never walks), holding his fire;
/// a band of `men` raider riflemen side by side a metre apart round [`LEAD`] facing +z, holding theirs; the tank
/// parked [`AWAY`], out of the fight. `seed` is the fight's.
fn setup(cfg: &GameConfig, ours_role: &str, ours: Vec2, moving: bool, men: usize, seed: u64) -> (Infantry, Battle, Tank) {
    let mut me = Soldier::new(role(cfg, ours_role), ours, 1.0, 0.0, HP);
    me.cool = 1e9;
    let r_rifle = role(cfg, "r_rifle");
    let band: Vec<Soldier> = (0..men)
        .map(|k| {
            let mut m = Soldier::new(r_rifle, LEAD + Vec2::new(k as f32 - (men - 1) as f32 * 0.5, 0.0), 1.0, 0.0, HP);
            m.cool = 1e9;
            m
        })
        .collect();
    let mut inf = Infantry { squads: vec![Squad::new(Side::Player, vec![me]), Squad::new(Side::Raider, band)], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    inf.squads[0].pace = Pace::Walk;
    inf.squads[0].posture = Posture::Hold;
    if moving {
        let Infantry { squads, nav, .. } = &mut inf;
        squads[0].soldiers[0].go_to(nav, &cfg.pathing, Vec2::new(ours.x + 40.0, ours.y));
        assert!(squads[0].soldiers[0].moving(), "he is on the move");
    }
    let mut b = Battle::new(&cfg.combat, seed);
    b.add_band(&cfg.ai, 1, men, 2, vec![LEAD]);
    b.tank_hp = 0.0;
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

/// The rate the band's counter on our squad fills at, after `secs` of looking.
fn rate_after(cfg: &GameConfig, ours_role: &str, moving: bool, secs: f32) -> f32 {
    let r = rules(cfg);
    let (mut inf, mut b, tank) = setup(cfg, ours_role, LEAD + Vec2::new(0.0, 16.0), moving, 1, 7);
    for _ in 0..(secs / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    b.bands[0].notice.iter().find(|n| n.target == TargetId::Squad(0)).map_or(0.0, |n| n.rate)
}

#[test]
fn a_scout_fills_the_meter_at_half_the_rate() {
    // Arrange, act: a rifleman, then a scout, walking in the open 16 m ahead of a calm band
    let cfg = shipped_config();
    let man = rate_after(&cfg, "rifle", true, 0.6);
    let scout = rate_after(&cfg, "scout", true, 0.6);
    // Assert
    assert!(man > 0.0, "the band looks at the rifleman: {man}");
    assert!((scout / man - 0.5).abs() < 0.01, "the scout at half the rate: {scout} against {man}");
}

#[test]
fn a_still_sniper_at_a_quarter() {
    // Arrange, act: a rifleman, then a sniper, standing still in the open 16 m ahead; then the sniper on the move
    let cfg = shipped_config();
    let man = rate_after(&cfg, "rifle", false, 0.6);
    let still = rate_after(&cfg, "sniper", false, 0.6);
    let walking_man = rate_after(&cfg, "rifle", true, 0.6);
    let walking = rate_after(&cfg, "sniper", true, 0.6);
    // Assert
    assert!(man > 0.0 && walking_man > 0.0, "the band looks at the rifleman: {man}, {walking_man}");
    assert!((still / man - 0.25).abs() < 0.01, "the still sniper at a quarter: {still} against {man}");
    assert!((walking / walking_man - 0.75).abs() < 0.01, "the moving sniper at three quarters: {walking} against {walking_man}");
}

#[test]
fn a_band_watched_3_s_by_a_scout_shows_its_card() {
    // Arrange: a band of three with its radio man, our scout 20 m behind it
    let cfg = shipped_config();
    let r = rules(&cfg);
    let need = cfg.ai.perception.scout_watch_s;
    assert_eq!(need, 3.0, "the shipped watch");
    let (mut inf, mut b, tank) = setup(&cfg, "scout", LEAD - Vec2::new(0.0, 20.0), false, 3, 7);
    b.bands[0].radio = Some(1);
    let mut recon = Recon::default();
    let watch = |inf: &mut Infantry, b: &mut Battle, recon: &mut Recon, secs: f32| {
        for _ in 0..(secs / DT).round() as usize {
            b.step(&r, inf, &tank, None, DT);
            recon.watched(&r, b, inf, &tank, false, DT);
        }
    };
    // Act, assert: watched short of the time, no card
    watch(&mut inf, &mut b, &mut recon, need - 0.2);
    assert!(!recon.card_open(0), "no card before {need} s");
    // a break: our scout away out of sight, then back for less than the time again
    let back = inf.squads[0].soldiers[0].pos;
    inf.squads[0].soldiers[0].pos = AWAY - Vec2::new(0.0, 60.0);
    watch(&mut inf, &mut b, &mut recon, 0.5);
    inf.squads[0].soldiers[0].pos = back;
    watch(&mut inf, &mut b, &mut recon, need - 0.2);
    assert!(!recon.card_open(0), "the watch starts again after a break");
    // the full time without a break: the card
    watch(&mut inf, &mut b, &mut recon, 0.4);
    assert!(recon.card_open(0), "the card after {need} s of watching");
    let card = band_card(&cfg.role, &b, &inf, 0);
    assert_eq!(card.men, 3, "{card:?}");
    assert_eq!(card.arms.iter().map(|a| a.1).sum::<usize>(), 3, "the arms of its three men: {card:?}");
    assert!(card.radio, "its radio man: {card:?}");
    assert!(!card.task.is_empty(), "its task: {card:?}");
    // a rifleman watching as long opens no card
    let (mut inf, mut b, tank) = setup(&cfg, "rifle", LEAD - Vec2::new(0.0, 20.0), false, 3, 7);
    let mut recon = Recon::default();
    for _ in 0..(2.0 * need / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
        recon.watched(&r, &b, &inf, &tank, false, DT);
    }
    assert!(!recon.card_open(0), "a rifleman opens no card");
}

#[test]
fn a_sniper_who_sees_a_radio_man_marks_him() {
    // Arrange: a band of three, its radio man the second; our sniper 20 m behind it
    let cfg = shipped_config();
    let r = rules(&cfg);
    let (mut inf, mut b, tank) = setup(&cfg, "sniper", LEAD - Vec2::new(0.0, 20.0), false, 3, 7);
    b.bands[0].radio = Some(1);
    let mut recon = Recon::default();
    // Act
    for _ in 0..10 {
        b.step(&r, &mut inf, &tank, None, DT);
        recon.watched(&r, &b, &inf, &tank, false, DT);
    }
    // Assert: the radio man marked, nobody else; no card (a sniper is no scout)
    assert_eq!(recon.marked, vec![(1, 1)], "the radio man marked");
    assert!(!recon.card_open(0), "no card from a sniper");
    // he falls: his mark goes
    inf.squads[1].soldiers[1].hp = 0.0;
    recon.watched(&r, &b, &inf, &tank, false, DT);
    assert!(recon.marked.is_empty(), "a dead man unmarked: {:?}", recon.marked);
}

/// Our sniper at `at`, firing freely, at a band of one at [`LEAD`] facing +z; the steps until the raider is hit, or
/// `secs` pass.
fn snipe(cfg: &GameConfig, at: Vec2, seed: u64, secs: f32) -> (Infantry, Battle, bool) {
    let r = rules(cfg);
    let (mut inf, mut b, tank) = setup(cfg, "sniper", at, false, 1, seed);
    inf.squads[0].posture = Posture::Free;
    inf.squads[0].soldiers[0].cool = 0.0;
    let mut hit = false;
    for _ in 0..(secs / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
        if inf.squads[1].soldiers[0].hp < HP {
            hit = true;
            break;
        }
    }
    (inf, b, hit)
}

#[test]
fn a_snipers_shot_from_50_m_gives_a_direction_within_20_degrees_and_does_not_reveal_him() {
    let cfg = shipped_config();
    let p = &cfg.ai.perception;
    let at = LEAD - Vec2::new(0.0, 50.0);
    for seed in 1..=8 {
        // Arrange, act: our sniper 50 m behind the band fires till he hits
        let (inf, b, hit) = snipe(&cfg, at, seed, 20.0);
        assert!(hit, "seed {seed}: the sniper hit him");
        // Assert: the band knows a direction, off by up to sniper_dir_err_deg, never where he is
        let c = b.bands[0].contact.unwrap_or_else(|| panic!("seed {seed}: a contact from the hit"));
        assert_eq!(c.why, Why::Bearing, "seed {seed}: {c:?}");
        assert!(!c.seen, "seed {seed}: not seen: {c:?}");
        let me = inf.squads[1].soldiers[0].pos;
        let (to_him, to_guess) = (at - me, c.at - me);
        let off = to_him.angle_to(to_guess).abs().to_degrees();
        assert!(off <= p.sniper_dir_err_deg + 0.01, "seed {seed}: the direction off by {off:.1} degrees");
        assert!(c.at.distance(at) > 10.0, "seed {seed}: the guess is not where he is: {c:?}");
        assert!(b.notice_m(0, TargetId::Squad(0)) < 100.0, "seed {seed}: the band has not seen him");
    }
}

#[test]
fn a_snipers_shot_shows_him_within_30_m_and_not_beyond() {
    // Arrange: the band 10 m up (it sees 1.3 times farther), facing our sniper; first 25 m off, then 38 m
    let cfg = shipped_config();
    let r = rules(&cfg);
    let quiet = cfg.ai.perception.sniper_quiet_m;
    for (d, shows) in [(25.0, true), (38.0, false)] {
        assert_eq!(d < quiet, shows);
        let at = LEAD + Vec2::new(0.0, d);
        let (mut inf, mut b, tank) = setup(&cfg, "sniper", at, false, 1, 7);
        inf.squads[0].posture = Posture::Free;
        inf.squads[0].soldiers[0].cool = 0.0;
        inf.squads[1].soldiers[0].y += 10.0;
        // Act: steps until his first shot, and a second after it (the raider thinks every 0.35-0.5 s)
        let mut fired = None;
        for k in 0..600 {
            b.step(&r, &mut inf, &tank, None, DT);
            if fired.is_none() && b.fired_ago(0, 0) < 1.0 {
                fired = Some(k);
            }
            if fired.is_some_and(|f| k >= f + 60) {
                break;
            }
        }
        assert!(fired.is_some(), "{d} m: he fired");
        // Assert
        let m = b.notice_m(0, TargetId::Squad(0));
        assert_eq!(m >= 100.0, shows, "{d} m: the counter on him after his shot, {m}");
    }
}
