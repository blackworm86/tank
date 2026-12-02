//! Step A1 of design/enemy-ai.md (§12): a band notices a man at its sight and not a metre beyond, hears the gun at its
//! range at a point off by its error, searches the last point known after `lose_s` and goes back, all of it, after
//! `search_s`; a shell's blast no longer tells it where the tank is. On a flat grid with the men set by hand, so each
//! test sees only what it sets up; the shipped `[ai]` values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{BandState, NoiseKind},
        combat::{Battle, Rules},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The raider band's three men, side by side, facing +z.
const BAND: [Vec2; 3] = [Vec2::new(100.0, 100.0), Vec2::new(101.0, 100.0), Vec2::new(99.0, 100.0)];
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

/// One man of ours at `ours` (standing), the band at [`BAND`], the tank parked at [`AWAY`]; nobody fires.
fn setup(cfg: &GameConfig, ours: Vec2) -> (Infantry, Battle, Tank) {
    let hp = cfg.infantry.hp;
    let man = |p: Vec2| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, hp);
        m.cool = 1e9;
        m
    };
    let inf = Infantry {
        squads: vec![
            Squad { side: Side::Player, soldiers: vec![man(ours)], order: None },
            Squad { side: Side::Raider, soldiers: BAND.iter().map(|&p| man(p)).collect(), order: None },
        ],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(1, BAND.len(), vec![BAND[0]]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// `secs` seconds of the fight (the men think and pick their spots; nobody walks).
fn run(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32) {
    let r = rules(cfg);
    let mut t = 0.0;
    while t < secs {
        b.step(&r, inf, tank, None, DT);
        t += DT;
    }
}

#[test]
fn the_band_notices_a_man_at_32_m_and_not_at_33() {
    let cfg = shipped_config();
    assert_eq!(cfg.ai.sight_m, 32.0, "design §4.2");
    let (mut inf, mut b, tank) = setup(&cfg, BAND[0] + Vec2::new(0.0, 32.0));
    run(&cfg, &mut inf, &mut b, &tank, 1.0);
    assert_eq!(b.bands[0].state, BandState::Engaged, "a man standing at 32 m ahead");
    let c = b.bands[0].contact.expect("a contact");
    assert!(c.seen && c.at.distance(BAND[0] + Vec2::new(0.0, 32.0)) < 1e-3, "seen where he stands: {c:?}");
    assert_eq!(b.board.len(), 1, "on the Horde's board");

    let (mut inf, mut b, tank) = setup(&cfg, BAND[0] + Vec2::new(0.0, 33.0));
    run(&cfg, &mut inf, &mut b, &tank, 1.0);
    assert_eq!(b.bands[0].state, BandState::Calm, "a man at 33 m is not seen, whatever the rifles reach");
}

#[test]
fn at_ease_the_band_does_not_see_behind_it_and_a_quiet_man_far_is_only_suspected() {
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = setup(&cfg, BAND[0] - Vec2::new(0.0, 20.0));
    run(&cfg, &mut inf, &mut b, &tank, 1.0);
    assert_eq!(b.bands[0].state, BandState::Calm, "behind the band's cone");

    let far = cfg.ai.notice_k * cfg.ai.sight_m + 3.0;
    let (mut inf, mut b, tank) = setup(&cfg, BAND[0] + Vec2::new(0.0, far));
    inf.squads[0].soldiers[0].crouch = true;
    run(&cfg, &mut inf, &mut b, &tank, 1.0);
    assert_eq!(b.bands[0].state, BandState::Suspicious, "a man crouched and still at {far} m: a glimpse");
}

#[test]
fn the_gun_is_heard_at_90_m_at_a_point_off_by_up_to_12_m() {
    let cfg = shipped_config();
    let (reach, err) = (cfg.ai.hear_gun_m, cfg.ai.hear_gun_err_m);
    assert_eq!((reach, err), (90.0, 12.0), "design §4.2");
    // The nearest of the band is BAND[1], at x = 101.
    let gun = Vec2::new(101.0 + reach - 0.5, 100.0);
    let (mut inf, mut b, tank) = setup(&cfg, AWAY);
    let mut offs = Vec::new();
    for _ in 0..5 {
        b.hear(NoiseKind::Gun, gun);
        run(&cfg, &mut inf, &mut b, &tank, 0.1);
        assert_eq!(b.bands[0].state, BandState::Suspicious, "heard at {} m: a suspicion, not a contact", reach - 0.5);
        let c = b.bands[0].contact.expect("a point heard");
        assert!(!c.seen && c.err_m == err);
        assert!(c.at.distance(gun) <= err + 1e-3, "off by at most {err} m: {}", c.at.distance(gun));
        offs.push(c.at.distance(gun));
    }
    assert!(offs.iter().any(|&d| d > 0.5), "the point heard is not the gun's: {offs:?}");

    let (mut inf, mut b, tank) = setup(&cfg, AWAY);
    b.hear(NoiseKind::Gun, Vec2::new(101.0 + reach + 0.5, 100.0));
    run(&cfg, &mut inf, &mut b, &tank, 0.5);
    assert_eq!(b.bands[0].state, BandState::Calm, "out of earshot");
}

#[test]
fn a_foe_lost_is_searched_for_lose_s_then_the_whole_band_goes_back_after_search_s() {
    let cfg = shipped_config();
    let (lose, search) = (cfg.ai.lose_s, cfg.ai.search_s);
    let at = BAND[0] + Vec2::new(0.0, 20.0);
    let (mut inf, mut b, tank) = setup(&cfg, at);
    run(&cfg, &mut inf, &mut b, &tank, 0.6);
    assert_eq!(b.bands[0].state, BandState::Engaged);
    // He slips away.
    inf.squads[0].soldiers[0].pos = AWAY;
    run(&cfg, &mut inf, &mut b, &tank, lose - 1.0);
    assert_eq!(b.bands[0].state, BandState::Engaged, "it still fights where he was");
    run(&cfg, &mut inf, &mut b, &tank, 1.5);
    assert_eq!(b.bands[0].state, BandState::Searching, "nobody seen for {lose} s");
    run(&cfg, &mut inf, &mut b, &tank, 0.6);
    for m in &inf.squads[1].soldiers {
        let d = m.dest.expect("each man sent to search");
        assert!(d.distance(at) < cfg.infantry.ring_m + 1.5, "to the last point known: {d} vs {at}");
    }
    run(&cfg, &mut inf, &mut b, &tank, search - 1.6);
    assert_eq!(b.bands[0].state, BandState::Searching);
    run(&cfg, &mut inf, &mut b, &tank, 1.5);
    assert_eq!(b.bands[0].state, BandState::Calm, "after {search} s of search");
    assert!(b.bands[0].contact.is_none(), "the band forgot him");
    run(&cfg, &mut inf, &mut b, &tank, 0.6);
    for m in &inf.squads[1].soldiers {
        let d = m.dest.expect("each man sent back");
        assert!(d.distance(BAND[0]) < cfg.infantry.ring_m + 1.5, "all the band back to its round: {d}");
    }
}

#[test]
fn a_blast_engages_the_band_toward_the_gun_heard_not_the_tank_itself() {
    let cfg = shipped_config();
    let (mut inf, mut b, _) = setup(&cfg, AWAY);
    let tank_at = Vec2::new(60.0, 60.0);
    let mut offs = Vec::new();
    for _ in 0..5 {
        b.blast(&cfg.ai, &mut inf, Vec3::new(BAND[0].x, 1.5, BAND[0].y + 3.0), 4.0, 1.0, tank_at);
        assert_eq!(b.bands[0].state, BandState::Engaged, "a man hurt engages the band");
        let c = b.bands[0].contact.expect("a contact");
        assert!(c.at.distance(tank_at) <= cfg.ai.hear_gun_err_m + 1e-3);
        offs.push(c.at.distance(tank_at));
    }
    assert!(offs.iter().any(|&d| d > 0.5), "not the tank's own spot: {offs:?}");
}
