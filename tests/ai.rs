//! Step A1 of design/enemy-ai.md (§12): a band notices a man at its sight and not a metre beyond, hears the gun at its
//! range at a point off by its error, searches the last point known after `lose_s` and goes back, all of it, after
//! `search_s`; a shell's blast no longer tells it where the tank is. Step A2: a band on the move runs one path search
//! per core and arrives together, no two men take the same spot, a dead leader is replaced after the wait of the
//! band's quality. Step A3: a machine gun pins a squad in the open in under 4 s, heavy cover halves what a round adds,
//! a band that loses heart falls back to its rally point and regroups there. Step A4: a trained band fixes our squad,
//! sends its manoeuvre to a flank point on our side and hits us from there; its fire base fires blind on the point it
//! knows; the rabble pins, then charges. On a flat grid with the men set by hand, so each test sees only what it sets up; the shipped `[ai]`
//! values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::{BandState, Contact, NoiseKind, Part, Phase},
        combat::{Battle, Notice, Rules, TargetId},
        infantry::{Infantry, Pace, Posture, Side, Soldier, Squad},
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
            Squad::new(Side::Player, vec![man(ours)]),
            Squad::new(Side::Raider, BAND.iter().map(|&p| man(p)).collect()),
        ],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, BAND.len(), 2, vec![BAND[0]]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
    (inf, b, tank)
}

/// The band has already seen our squad `s`, its counter full (design/percezione-informazione.md §3): what the test is
/// about comes after the sighting.
fn seen_already(b: &mut Battle, s: usize) {
    let t = b.t;
    b.bands[0].notice.push(Notice { target: TargetId::Squad(s), m: 100.0, rate: 0.0, rate_t: t, from: None, at: Vec2::ZERO });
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


/// How near a round's line (from, to) passes `p`, metres: a bullet flies on past a man it misses (B4), so whom it was
/// fired at is told by its line, not by where it stopped.
fn passes(line: (Vec2, Vec2), p: Vec2) -> f32 {
    let (a, ab) = (line.0, line.1 - line.0);
    p.distance(a + ab * ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0))
}

#[test]
fn the_band_notices_a_man_at_32_m_and_not_at_33() {
    // a man standing still at the edge of the sight fills the counter in about notice_base_s / 0.6 (design/percezione-
    // informazione.md §3.2): 20 s are enough
    let cfg = shipped_config();
    assert_eq!(cfg.ai.sight_m, 32.0, "design §4.2");
    let (mut inf, mut b, tank) = setup(&cfg, BAND[0] + Vec2::new(0.0, 32.0));
    b.bands[0].radio = Some(1);
    run(&cfg, &mut inf, &mut b, &tank, 20.0);
    assert_eq!(b.bands[0].state, BandState::Engaged, "a man standing at 32 m ahead");
    let c = b.bands[0].contact.expect("a contact");
    assert!(c.seen && c.at.distance(BAND[0] + Vec2::new(0.0, 32.0)) < 1e-3, "seen where he stands: {c:?}");
    // its radio man tells the Horde's board (design/percezione-informazione.md P7: tests/reports.rs)
    assert!(!b.board.is_empty() || b.reports.iter().any(|x| x.from == 0), "on the Horde's board, or on its way");

    let (mut inf, mut b, tank) = setup(&cfg, BAND[0] + Vec2::new(0.0, 33.0));
    run(&cfg, &mut inf, &mut b, &tank, 20.0);
    assert_eq!(b.bands[0].state, BandState::Calm, "a man at 33 m is not seen, whatever the rifles reach");
}

#[test]
fn at_rest_the_band_sees_behind_it_within_one_scan() {
    // design/percezione-informazione.md §2.1: at rest each man's 120 degrees turn all round in scan_rest_s, the men at
    // their own phases (the narrow cone ahead of the old rule is gone); once the cone is on him, the counter's few
    // seconds (§3.2; a quiet man far off, a suspicion first: tests/detection.rs)
    let cfg = shipped_config();
    // the harness never walks, so the men stand where they are: their paths cleared, they are at rest, not marching
    let (mut inf, mut b, tank) = setup(&cfg, BAND[0] - Vec2::new(0.0, 20.0));
    let r = rules(&cfg);
    let mut t = 0.0;
    while t < cfg.ai.perception.scan_rest_s + 5.0 && b.bands[0].state != BandState::Engaged {
        inf.squads[1].soldiers.iter_mut().for_each(|m| m.path.clear());
        b.step(&r, &mut inf, &tank, None, DT);
        t += DT;
    }
    assert_eq!(b.bands[0].state, BandState::Engaged, "behind the band at rest: seen within a scan");
}

#[test]
fn an_ambush_watches_its_chokepoint_and_holds_its_fire_till_a_foe_is_close() {
    // js unitstep.js and fog.js, iteration 151 (production/porting-gaps/mappe-avvio.md); its cone, 180 degrees toward
    // the chokepoint, design/percezione-informazione.md §2.1
    use rustline::systems::ai::Post;
    let cfg = shipped_config();
    let r = rules(&cfg);
    // at ease, nobody about: it holds its fire beyond ambush_kill (how close it shows is each man's: in a veil, still and
    // silent, design/percezione-informazione.md §2.3, tests/perception.rs)
    let (mut inf, mut b, tank) = setup(&cfg, AWAY);
    b.bands[0].post = Post::Ambush;
    run(&cfg, &mut inf, &mut b, &tank, 0.5);
    assert_eq!(b.bands[0].state, BandState::Calm);
    assert_eq!(b.ambush_hold(&r, 1), cfg.ai.ambush_kill_m, "at ease it holds its fire beyond ambush_kill");
    // behind it: its back is not watched (6 s: twice what the counter takes for him ahead)
    inf.squads[0].soldiers[0].pos = BAND[0] - Vec2::new(0.0, 20.0);
    run(&cfg, &mut inf, &mut b, &tank, 6.0);
    assert_eq!(b.bands[0].state, BandState::Calm, "behind it, unseen");
    // before it, toward the chokepoint: seen
    inf.squads[0].soldiers[0].pos = BAND[0] + Vec2::new(0.0, 20.0);
    run(&cfg, &mut inf, &mut b, &tank, 6.0);
    assert_eq!(b.bands[0].state, BandState::Engaged, "before it, seen");
    assert_eq!(b.ambush_hold(&r, 1), f32::INFINITY, "fighting, all fire at their reach");
    // any other band fires at its reach
    let (_, b, _) = setup(&cfg, AWAY);
    assert_eq!(b.ambush_hold(&r, 1), f32::INFINITY);
}

#[test]
fn the_gun_is_heard_at_90_m_at_a_point_off_by_up_to_12_m() {
    let cfg = shipped_config();
    let (reach, err) = (cfg.ai.hear_gun_m, cfg.ai.hear_gun_err_m);
    assert_eq!((reach, err), (90.0, 12.0), "design §4.2");
    // The band hears through its representative, its leader at BAND[0] (js bandai.js `bandRep`), not its nearest man:
    // a gun within reach of BAND[1] (x = 101) but not of the leader is not heard.
    let (mut inf, mut b, tank) = setup(&cfg, AWAY);
    b.hear(NoiseKind::Gun, Vec2::new(101.0 + reach - 0.5, 100.0));
    run(&cfg, &mut inf, &mut b, &tank, 0.5);
    assert_eq!(b.bands[0].state, BandState::Calm, "out of the leader's earshot");
    let gun = Vec2::new(100.0 + reach - 0.5, 100.0);
    let (mut inf, mut b, tank) = setup(&cfg, AWAY);
    let mut offs = Vec::new();
    for _ in 0..5 {
        b.hear(NoiseKind::Gun, gun);
        // a band hears each kind at most every half second
        run(&cfg, &mut inf, &mut b, &tank, 0.5);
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
    seen_already(&mut b, 0);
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
        assert!(d.distance(at) < cfg.ai.slot_m * 2.5 + cfg.infantry.ring_m, "to the last point known: {d} vs {at}");
    }
    run(&cfg, &mut inf, &mut b, &tank, search - 1.6);
    assert_eq!(b.bands[0].state, BandState::Searching);
    run(&cfg, &mut inf, &mut b, &tank, 1.5);
    assert_eq!(b.bands[0].state, BandState::Calm, "after {search} s of search");
    assert!(b.bands[0].contact.is_none(), "the band forgot him");
    run(&cfg, &mut inf, &mut b, &tank, 0.6);
    for m in &inf.squads[1].soldiers {
        let d = m.dest.expect("each man sent back");
        assert!(d.distance(BAND[0]) < cfg.ai.slot_m * 2.5 + cfg.infantry.ring_m, "all the band back to its round: {d}");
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

/// A band of `n` men packed round `at` (a fifth of a metre apart, facing +z), patrolling `wps`, of `quality`; our one
/// man at `ours`; nobody fires.
fn band(cfg: &GameConfig, n: usize, at: Vec2, wps: Vec<Vec2>, quality: u8, ours: Vec2) -> (Infantry, Battle, Tank) {
    let (mut inf, _, tank) = setup(cfg, ours);
    let hp = cfg.infantry.hp;
    inf.squads[1].soldiers = (0..n)
        .map(|i| {
            let mut m = Soldier::new(0, at + Vec2::new(i as f32 * 0.2, 0.0), 1.0, 0.0, hp);
            m.cool = 1e9;
            m
        })
        .collect();
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, n, quality, wps);
    (inf, b, tank)
}

/// `secs` seconds of the fight with the men walking.
fn walk(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32) {
    let r = rules(cfg);
    let mut t = 0.0;
    while t < secs {
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        b.step(&r, inf, tank, None, DT);
        t += DT;
    }
}

fn searches(inf: &Infantry) -> u32 {
    inf.squads[1].soldiers.iter().map(|m| m.searches).sum()
}

#[test]
fn a_band_on_the_move_runs_one_search_per_core_and_arrives_together() {
    let cfg = shipped_config();
    let goal = Vec2::new(150.0, 100.0);
    let (mut inf, mut b, tank) = band(&cfg, 6, Vec2::new(40.0, 100.0), vec![goal], 2, AWAY);
    assert_eq!(b.bands[0].cores.len(), 2, "6 men: a fire base and a manoeuvre");
    walk(&cfg, &mut inf, &mut b, &tank, 1.0);
    assert_eq!(searches(&inf), 2, "one path search per core, not one per man");
    // On the way the men keep near their heads; at the end all stand round the goal within the wedge.
    let mut worst_gap = 0.0f32;
    let mut arrived: Vec<Option<f32>> = vec![None; 6];
    let mut t = 1.0;
    while t < 60.0 && inf.squads[1].soldiers.iter().any(|m| m.moving()) {
        walk(&cfg, &mut inf, &mut b, &tank, 0.25);
        t += 0.25;
        let men = &inf.squads[1].soldiers;
        for core in &b.bands[0].cores {
            let head = men[core[0]].pos;
            for &i in &core[1..] {
                worst_gap = worst_gap.max(men[i].pos.distance(head));
            }
        }
        for (i, m) in men.iter().enumerate() {
            if arrived[i].is_none() && !m.moving() {
                arrived[i] = Some(t);
            }
        }
    }
    assert!(inf.squads[1].soldiers.iter().all(|m| !m.moving()), "all arrived within 60 s");
    let reach = cfg.ai.slot_m * 5.0 + cfg.infantry.ring_m;
    for m in &inf.squads[1].soldiers {
        assert!(m.pos.distance(goal) < reach, "together at the goal: {} from it", m.pos.distance(goal));
    }
    let times: Vec<f32> = arrived.iter().map(|a| a.expect("each arrived")).collect();
    let spread = times.iter().cloned().fold(0.0f32, f32::max) - times.iter().cloned().fold(f32::INFINITY, f32::min);
    assert!(spread < 4.0, "they arrive within 4 s of each other: {times:?}");
    assert!(worst_gap < cfg.ai.compact_m + cfg.ai.slot_m * 3.0, "nobody strays from his head on the way: {worst_gap} m");
    assert_eq!(searches(&inf), 2, "no more searches on the way");
}

#[test]
fn no_two_men_take_the_same_spot() {
    let cfg = shipped_config();
    let at = Vec2::new(100.0, 100.0);
    // Six men packed on one point, a foe standing 25 m ahead: each picks where to fight from.
    let (mut inf, mut b, tank) = band(&cfg, 6, at, vec![at], 2, at + Vec2::new(0.0, 25.0));
    seen_already(&mut b, 0);
    walk(&cfg, &mut inf, &mut b, &tank, 0.1);
    run(&cfg, &mut inf, &mut b, &tank, 3.0);
    assert_eq!(b.bands[0].state, BandState::Engaged);
    let dests: Vec<Vec2> = inf.squads[1].soldiers.iter().filter_map(|m| m.dest).collect();
    assert_eq!(dests.len(), 6, "each man has a spot");
    for (i, a) in dests.iter().enumerate() {
        for c in &dests[i + 1..] {
            assert!(a.distance(*c) >= cfg.infantry.claim_gap_m - 1e-3, "two spots {} m apart: {a} {c}", a.distance(*c));
        }
    }
}

#[test]
fn a_dead_leader_is_replaced_after_the_wait_of_the_bands_quality() {
    let cfg = shipped_config();
    for quality in [1u8, 5] {
        let wait = rustline::systems::ai::lead_wait(&cfg.ai, quality);
        let at = Vec2::new(100.0, 100.0);
        let (mut inf, mut b, tank) = band(&cfg, 4, at, vec![at], quality, AWAY);
        walk(&cfg, &mut inf, &mut b, &tank, 0.5);
        assert_eq!(b.bands[0].leader, 0);
        inf.squads[1].soldiers[0].hp = 0.0;
        walk(&cfg, &mut inf, &mut b, &tank, wait - 0.3);
        assert!(b.bands[0].leaderless.is_some() && b.bands[0].leader == 0, "quality {quality}: still waiting at {} s", wait - 0.3);
        walk(&cfg, &mut inf, &mut b, &tank, 0.6);
        assert!(b.bands[0].leaderless.is_none(), "quality {quality}: a new leader after {wait} s");
        assert!(b.bands[0].leader != 0 && inf.squads[1].soldiers[b.bands[0].leader].alive());
    }
}

/// The index of a role in `[[role]]`.
fn role(cfg: &GameConfig, id: &str) -> usize {
    cfg.role.iter().position(|r| r.id == id).expect("the role")
}

/// Our three men standing in the open 18 m ahead of one raider with a machine gun; only he fires.
fn under_the_gun(cfg: &GameConfig) -> (Infantry, Battle, Tank) {
    let gun = Vec2::new(100.0, 100.0);
    let (mut inf, mut b, tank) = band(cfg, 1, gun, vec![gun], 2, AWAY);
    inf.squads[1].soldiers[0].role = role(cfg, "mg");
    inf.squads[1].soldiers[0].cool = 0.0;
    let hp = cfg.infantry.hp;
    inf.squads[0].soldiers = (0..3)
        .map(|k| {
            let mut m = Soldier::new(0, gun + Vec2::new(k as f32 * 0.8 - 0.8, 18.0), 1.0, std::f32::consts::PI, hp * 100.0);
            m.cool = 1e9;
            m
        })
        .collect();
    b.bands[0].leader = 0;
    seen_already(&mut b, 0);
    (inf, b, tank)
}

#[test]
fn a_machine_gun_pins_a_squad_in_the_open_in_under_4_s() {
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = under_the_gun(&cfg);
    let r = rules(&cfg);
    let mut t = 0.0;
    let mean = |inf: &Infantry| inf.squads[0].soldiers.iter().map(|m| m.sup).sum::<f32>() / 3.0;
    while t < 6.0 && mean(&inf) < cfg.ai.sup.pinned {
        b.step(&r, &mut inf, &tank, None, DT);
        t += DT;
    }
    assert!(mean(&inf) >= cfg.ai.sup.pinned, "the squad pinned: mean {:.0} after {t:.1} s", mean(&inf));
    assert!(t < 4.0, "pinned in {t:.2} s (design §12: under 4 s)");
    // The nerves of each man follow his meter at the start of the next step.
    b.step(&r, &mut inf, &tank, None, DT);
    for m in &inf.squads[0].soldiers {
        assert!(m.sup >= cfg.ai.sup.suppressed && m.pace < 1.0, "each man at least suppressed and slowed: sup {:.0} pace {}", m.sup, m.pace);
        if m.sup >= cfg.ai.sup.pinned {
            assert!(m.crouch && m.pace <= cfg.ai.sup.crawl_k, "a pinned man is down and crawls: pace {}", m.pace);
        }
    }
}

#[test]
fn heavy_cover_halves_what_the_gun_adds() {
    let cfg = shipped_config();
    let mut got = Vec::new();
    for cover in [0u8, 2] {
        let (mut inf, mut b, tank) = under_the_gun(&cfg);
        for m in &mut inf.squads[0].soldiers {
            m.cover = cover;
        }
        run(&cfg, &mut inf, &mut b, &tank, 0.5);
        got.push(inf.squads[0].soldiers.iter().map(|m| m.sup).sum::<f32>());
    }
    assert!(got[0] > 0.0);
    assert!((got[1] / got[0] - cfg.ai.sup.heavy_k).abs() < 1e-3, "heavy cover keeps {} of it: {got:?}", cfg.ai.sup.heavy_k);
}

#[test]
fn a_band_that_loses_heart_knowing_nothing_falls_back_toward_the_map_edge_not_from_the_tank() {
    // F7 (design/percezione-informazione.md §6.3): no contact, so the tank's true spot must not steer the retreat.
    let cfg = shipped_config();
    let (here, inner) = (Vec2::new(130.0, 100.0), Vec2::new(100.0, 100.0));
    let (mut inf, mut b, mut tank) = band(&cfg, 4, here, vec![here, inner], 2, AWAY);
    tank.pos = Vec2::new(165.0, 100.0);
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);
    b.bands[0].contact = None;
    for m in &mut inf.squads[1].soldiers {
        m.morale = cfg.ai.morale.band_retreat - 5.0;
    }
    walk(&cfg, &mut inf, &mut b, &tank, 0.5);
    assert_eq!(b.bands[0].state, BandState::Retreating);
    let side = inf.nav.n[0] as f32 * inf.nav.cell_m;
    let edge = |p: Vec2| p.x.min(p.y).min(side - p.x).min(side - p.y);
    let rally = b.bands[0].rally.expect("a rally point");
    assert!(edge(rally) < edge(here), "toward the edge: rally {rally} ({:.0} m from it), the band at {here} ({:.0} m)", edge(rally), edge(here));
}

#[test]
fn a_band_that_loses_heart_falls_back_to_its_rally_point_and_regroups_there() {
    let cfg = shipped_config();
    let (here, rally) = (Vec2::new(130.0, 100.0), Vec2::new(100.0, 100.0));
    let (mut inf, mut b, mut tank) = band(&cfg, 4, here, vec![here, rally], 2, AWAY);
    // The tank close on the far side, and the band has seen it: the rally point is the waypoint away from it.
    tank.pos = Vec2::new(165.0, 100.0);
    b.bands[0].contact = Some(Contact { at: tank.pos, err_m: 0.0, t: 0.0, seen: true, why: rustline::systems::ai::Why::Seen });
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);
    for m in &mut inf.squads[1].soldiers {
        m.morale = cfg.ai.morale.band_retreat - 5.0;
    }
    walk(&cfg, &mut inf, &mut b, &tank, 0.5);
    assert_eq!(b.bands[0].state, BandState::Retreating, "band morale {:.0}", b.bands[0].morale);
    assert_eq!(b.bands[0].rally, Some(rally), "back to the waypoint away from the threat");
    assert!(!b.bands[0].routed, "{} is over the rout's {}", cfg.ai.morale.band_retreat - 5.0, cfg.ai.morale.band_rout);
    let mut t = 0.7;
    while t < 60.0 && b.bands[0].state == BandState::Retreating {
        walk(&cfg, &mut inf, &mut b, &tank, 0.25);
        t += 0.25;
    }
    assert_eq!(b.bands[0].state, BandState::Calm, "the retreat ends");
    assert!(t >= cfg.ai.morale.regroup_s, "not before regroup_s: {t:.1} s");
    assert_eq!(b.bands[0].post, rustline::systems::ai::Post::Fort, "it defends the rally point on a fort's leash (js bandai.js `g.defend`)");
    assert_eq!(b.bands[0].wps, vec![rally]);
    for m in &inf.squads[1].soldiers {
        assert!(m.pos.distance(rally) < cfg.ai.slot_m * 5.0 + cfg.infantry.ring_m, "at the rally point: {}", m.pos);
    }
}

/// Our three men, unhurt by anything (hp × 100) and holding their fire, 20 m ahead of a band of `n` at (100, 100)
/// whose men fire; the band of `quality`.
fn facing_a_band(cfg: &GameConfig, n: usize, quality: u8) -> (Infantry, Battle, Tank) {
    let at = Vec2::new(100.0, 100.0);
    let (mut inf, mut b, tank) = band(cfg, n, at, vec![at], quality, AWAY);
    for m in &mut inf.squads[1].soldiers {
        m.cool = 0.0;
    }
    let hp = cfg.infantry.hp;
    inf.squads[0].soldiers = (0..3)
        .map(|k| {
            let mut m = Soldier::new(0, at + Vec2::new(k as f32 * 1.5 - 1.5, 20.0), 1.0, std::f32::consts::PI, hp * 100.0);
            m.cool = 1e9;
            m
        })
        .collect();
    b.bands[0].leader = 0;
    seen_already(&mut b, 0);
    (inf, b, tank)
}

fn centre(inf: &Infantry, s: usize, ix: &[usize]) -> Vec2 {
    ix.iter().map(|&i| inf.squads[s].soldiers[i].pos).sum::<Vec2>() / ix.len().max(1) as f32
}

#[test]
fn a_trained_band_fixes_us_then_its_manoeuvre_hits_us_from_the_side_within_40_s() {
    let cfg = shipped_config();
    let d = &cfg.ai.doctrine;
    let (mut inf, mut b, tank) = facing_a_band(&cfg, 6, 3);
    let ours = centre(&inf, 0, &[0, 1, 2]);
    let (mut t, mut fix_t, mut flank_t) = (0.0f32, None, None);
    while t < 60.0 && b.flank_hits == 0 {
        walk(&cfg, &mut inf, &mut b, &tank, 0.25);
        t += 0.25;
        match b.bands[0].plan.as_ref().map(|p| p.phase) {
            Some(Phase::Fix) => _ = fix_t.get_or_insert(t),
            Some(Phase::Flank | Phase::Finish) => _ = flank_t.get_or_insert(t),
            None => {}
        }
    }
    let fix_t = fix_t.expect("a plan: the fire base fixes first");
    let flank_t = flank_t.expect("the manoeuvre left");
    assert!(flank_t - fix_t <= d.fix_wait_s + 1.0, "it leaves once we are suppressed or after fix_wait_s: {:.1} s", flank_t - fix_t);
    let p = b.bands[0].plan.clone().expect("the plan");
    assert!(!p.base.is_empty() && !p.man.is_empty(), "a fire base and a manoeuvre: {:?} / {:?}", p.base, p.man);
    let pt = p.pt.expect("a flank point");
    // The flank point lies off the line from us to the fire base, on our side.
    let front = (centre(&inf, 1, &p.base) - ours).normalize();
    let off = (pt.at - ours).normalize().dot(front).clamp(-1.0, 1.0).acos().to_degrees();
    assert!(off >= d.flank_arc_deg[0] - 15.0 && off <= d.flank_arc_deg[1] + 15.0, "the flank point {off:.0} degrees off our front");
    let hit_t = b.flank_hit_t.expect("a hit from the flank");
    assert!(hit_t - fix_t <= 40.0, "hit from the flank {:.1} s after the fix (design §12: within 40 s)", hit_t - fix_t);
    let there = p.man.iter().filter(|&&i| inf.squads[1].soldiers[i].pos.distance(pt.at) < d.there_m + 2.0).count();
    assert!(there * 2 >= p.man.len(), "half the manoeuvre at the flank point: {there} of {}", p.man.len());
    assert!(b.radio.iter().any(|l| l.text.starts_with("Ci aggirano")), "the radio says it: {:?}", b.radio);
}

#[test]
fn the_fire_base_fires_blind_on_the_point_it_knows_and_keeps_heads_down_there() {
    let cfg = shipped_config();
    let at = Vec2::new(100.0, 104.0);
    let (mut inf, mut b, tank) = band(&cfg, 6, at, vec![at], 3, AWAY);
    for m in &mut inf.squads[1].soldiers {
        m.cool = 0.0;
    }
    // Our man behind a wall 4 m high, 16 m from the band; the band knows where he is.
    let foe = Vec2::new(100.0, 120.0);
    inf.squads[0].soldiers[0].pos = foe;
    inf.squads[0].soldiers[0].hp *= 100.0;
    let n = inf.nav.n[0];
    for z in 111..113 {
        for x in 80..120 {
            inf.nav.top[x + n * z] = 5.0;
        }
    }
    b.bands[0].state = BandState::Engaged;
    b.bands[0].contact = Some(Contact { at: foe, err_m: 0.0, t: 0.0, seen: true, why: rustline::systems::ai::Why::Order });
    let hp = inf.squads[0].soldiers[0].hp;
    let mut sup = 0.0f32;
    let mut t = 0.0;
    while t < 3.0 {
        walk(&cfg, &mut inf, &mut b, &tank, 0.25);
        t += 0.25;
        sup = sup.max(inf.squads[0].soldiers[0].sup);
    }
    assert!(b.blind_shots > 0, "blind rounds on the point");
    assert!(sup > 0.0, "they keep his head down");
    assert_eq!(inf.squads[0].soldiers[0].hp, hp, "a blind round never hits");
    assert!(b.bands[0].fan.is_some_and(|(p, _)| p == foe), "the fan on screen points at the area");
}

#[test]
fn the_rabble_pins_then_charges() {
    let cfg = shipped_config();
    let d = &cfg.ai.doctrine;
    let (mut inf, mut b, tank) = facing_a_band(&cfg, 4, 1);
    let ours = centre(&inf, 0, &[0, 1, 2]);
    walk(&cfg, &mut inf, &mut b, &tank, 1.0);
    assert_eq!(b.bands[0].state, BandState::Engaged);
    assert!(b.bands[0].plan.is_none(), "the rabble makes no plan");
    let mut t = 1.0;
    let mut charged = None;
    while t < 30.0 {
        walk(&cfg, &mut inf, &mut b, &tank, 0.25);
        t += 0.25;
        if charged.is_none() && b.bands[0].parts.iter().any(|p| *p == Part::Charge) {
            charged = Some(t);
        }
    }
    let charged = charged.expect("it charges");
    let alive: Vec<usize> = (0..4).filter(|&i| inf.squads[1].soldiers[i].alive()).collect();
    assert!(charged <= d.fix_wait_s * d.charge_k + 2.0, "once we are suppressed or after fix_wait_s × charge_k: {charged:.1} s");
    assert!(centre(&inf, 1, &alive).distance(ours) < 8.0, "on top of us: {:.1} m", centre(&inf, 1, &alive).distance(ours));
    assert!(b.radio.iter().any(|l| l.text == "Caricano!"), "{:?}", b.radio);
}

/// Seconds until band 0 engages, stepping up to `secs`.
fn engaged_after(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32) -> Option<f32> {
    let r = rules(cfg);
    (1..=(secs / DT) as usize).find_map(|k| {
        b.step(&r, inf, tank, None, DT);
        (b.bands[0].state == BandState::Engaged).then_some(k as f32 * DT)
    })
}

#[test]
fn a_squad_on_recon_is_noticed_later_and_at_once_once_it_fires() {
    // Arrange: our man standing 20 m ahead of the band, within a rifle's reach, his squad on recon or not.
    let cfg = shipped_config();
    let far = 20.0;
    let noticed = |recon: bool, fires: bool| {
        let (mut inf, mut b, tank) = setup(&cfg, BAND[0] + Vec2::new(0.0, far));
        b.quiet_squads = vec![recon, false];
        if fires {
            inf.squads[0].soldiers[0].cool = 0.0;
        }
        engaged_after(&cfg, &mut inf, &mut b, &tank, 30.0).expect("noticed")
    };
    // Act
    let (plain, recon, firing) = (noticed(false, false), noticed(true, false), noticed(true, true));
    // Assert: on recon he counts as the slow advance at the most (design/percezione-informazione.md §3.2, §15), half
    // the walk's rate still; firing he is seen at once (js bandai.js bandQuietK, §3.2).
    assert!(cfg.role[0].range_m > far, "his rifle reaches the band");
    assert!(recon > plain * 1.5, "on recon {recon:.1} s, not {plain:.1} s");
    assert!(firing < 2.0, "on recon but firing: {firing:.1} s");
}

#[test]
fn our_men_fire_on_the_raider_called_for_fire_before_a_nearer_one() {
    // Arrange: our man 18 m from raider 0; raider 2, called for fire by a pinned squad, 20.6 m away and 10 m to the
    // side of raider 0 (a miss lands within 1.5 m); raider 1 out of reach.
    let cfg = shipped_config();
    let ours = Vec2::new(100.0, 118.0);
    let (mut inf, mut b, tank) = setup(&cfg, ours);
    let called = Vec2::new(110.0, 100.0);
    inf.squads[1].soldiers[1].pos = AWAY;
    inf.squads[1].soldiers[2].pos = called;
    inf.squads[0].soldiers[0].cool = 0.0;
    assert!(cfg.role[0].range_m > ours.distance(called), "his rifle reaches both");
    // Where our side's first round ends, within a second (a tracer lives tracer_s: caught as it is fired).
    let first_shot = |inf: &mut Infantry, b: &mut Battle, tank: &Tank| {
        let r = rules(&cfg);
        (0..60).find_map(|_| {
            b.step(&r, inf, tank, None, DT);
            b.tracers.iter().find(|t| t.side == Side::Player).map(|t| (t.from.xz(), t.to.xz()))
        })
    };

    // Act: nobody called.
    let to = first_shot(&mut inf, &mut b, &tank).expect("he fires");
    // Assert: he fires on the nearest.
    assert!(passes(to, BAND[0]) < 3.0, "the nearest first: {to:?}");

    // Arrange: raider 2 called.
    let (mut inf, mut b, tank) = setup(&cfg, ours);
    inf.squads[1].soldiers[1].pos = AWAY;
    inf.squads[1].soldiers[2].pos = called;
    inf.squads[0].soldiers[0].cool = 0.0;
    b.called = vec![(1, 2)];
    // Act
    let to = first_shot(&mut inf, &mut b, &tank).expect("he fires");
    // Assert: weighed nearer by callfire_k on his squared distance, he goes first (js unitstep.js targetK).
    assert!(
        ours.distance(called).powi(2) * cfg.combat.callfire_k < ours.distance(BAND[0]).powi(2),
        "the shipped callfire_k makes him the nearer"
    );
    assert!(passes(to, called) < 3.0, "the called raider first: {to:?}");
}

/// Seconds into the fight of our side's first round, stepping up to `secs` (a tracer lives tracer_s: caught as fired).
fn our_first_shot(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32) -> Option<f32> {
    let r = rules(cfg);
    (1..=(secs / DT) as usize).find_map(|k| {
        b.step(&r, inf, tank, None, DT);
        b.tracers.iter().any(|t| t.side == Side::Player).then_some(k as f32 * DT)
    })
}

#[test]
fn a_squad_told_not_to_fire_never_fires_and_a_normal_one_does() {
    // Arrange: our man 15 m from the band, his weapon ready; the band does not fire.
    let cfg = shipped_config();
    let ours = BAND[0] + Vec2::new(0.0, 15.0);
    assert!(cfg.role[0].range_m > 15.0, "his rifle reaches the band");
    for (posture, fires) in [(Posture::Hold, false), (Posture::Free, true)] {
        let (mut inf, mut b, tank) = setup(&cfg, ours);
        inf.squads[0].posture = posture;
        inf.squads[0].soldiers[0].cool = 0.0;
        // Act
        let shot = our_first_shot(&cfg, &mut inf, &mut b, &tank, 3.0);
        // Assert: Non sparare holds its fire (js squads.js ROES hold), the others fire at will.
        assert_eq!(shot.is_some(), fires, "{posture:?}: {shot:?}");
    }
}

#[test]
fn a_cautious_squad_answers_only_for_posture_memory_after_it_is_hit() {
    // Arrange: our man within ambush_reveal of the band, his weapon ready, tough enough to live through a few hits.
    let cfg = shipped_config();
    let ours = BAND[0] + Vec2::new(0.0, cfg.infantry.ambush_reveal_m - 1.0);
    let (mut inf, mut b, tank) = setup(&cfg, ours);
    inf.squads[0].posture = Posture::Return;
    let me = &mut inf.squads[0].soldiers[0];
    (me.cool, me.hp, me.max_hp) = (0.0, 1e6, 1e6);
    // Act: 3 s with nobody firing at him.
    let unprovoked = our_first_shot(&cfg, &mut inf, &mut b, &tank, 3.0);
    // Assert: not shot at, he holds (js ROES return).
    assert_eq!(unprovoked, None, "Prudente, not shot at");

    // Arrange: one raider fires on him till a round hits; then the band falls silent again.
    let r = rules(&cfg);
    inf.squads[1].soldiers[0].cool = 0.0;
    let mut hit = false;
    for _ in 0..(20.0 / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
        assert!(!b.tracers.iter().any(|t| t.side == Side::Player) || hit, "he fires only once he is hit");
        hit |= inf.squads[0].soldiers[0].hp < 1e6;
        if hit {
            break;
        }
    }
    assert!(hit, "a raider's round hits him within 20 s");
    for m in &mut inf.squads[1].soldiers {
        m.cool = 1e9;
    }
    inf.squads[0].soldiers[0].sup = 0.0;
    // Act
    let answer = our_first_shot(&cfg, &mut inf, &mut b, &tank, cfg.infantry.posture_memory_s * 0.5);
    // Assert: hit, he answers.
    assert!(answer.is_some(), "Prudente answers the fire within posture_memory");

    // Arrange: his weapon kept from firing past posture_memory with no new hit.
    inf.squads[0].soldiers[0].cool = 1e9;
    run(&cfg, &mut inf, &mut b, &tank, cfg.infantry.posture_memory_s);
    inf.squads[0].soldiers[0].cool = 0.0;
    inf.squads[0].soldiers[0].sup = 0.0;
    // Act
    let later = our_first_shot(&cfg, &mut inf, &mut b, &tank, 2.0);
    // Assert: the memory over, he holds again.
    assert_eq!(later, None, "posture_memory past: Prudente holds again");
}

#[test]
fn a_crawling_squad_is_noticed_far_later_than_one_at_the_walk() {
    // Arrange, act: our man standing 22 m ahead of the band, his squad crawling (Furtiva), then at the walk.
    let cfg = shipped_config();
    let at = |pace: Pace| {
        let (mut inf, mut b, tank) = setup(&cfg, BAND[0] + Vec2::new(0.0, 22.0));
        inf.squads[0].pace = pace;
        engaged_after(&cfg, &mut inf, &mut b, &tank, 60.0).expect("noticed")
    };
    let (crawl, walk) = (at(Pace::Crawl), at(Pace::Walk));
    // Assert: still, the crawl's 0.12 against the walk's 0.6 (design/percezione-informazione.md §3.2).
    assert!(crawl > walk * 3.0, "crawling {crawl:.1} s, at the walk {walk:.1} s");
}

#[test]
fn a_cautious_squad_answers_after_a_vehicles_blast_hurts_one_of_its_men() {
    // Arrange: our man 15 m from the band, told to return fire, his weapon ready; nobody has hurt him.
    let cfg = shipped_config();
    let ours = BAND[0] + Vec2::new(0.0, 15.0);
    let (mut inf, mut b, tank) = setup(&cfg, ours);
    inf.squads[0].posture = Posture::Return;
    let me = &mut inf.squads[0].soldiers[0];
    (me.cool, me.hp, me.max_hp) = (0.0, 1e6, 1e6);
    // Act: a shell of the Horde's bursts beside him (P15 (c), Battle::blast_side).
    b.blast_side(&cfg.ai, &mut inf, Side::Player, Vec3::new(ours.x + 1.0, 1.5, ours.y), 4.0, 50.0, BAND[0]);
    inf.squads[0].soldiers[0].sup = 0.0;
    let answer = our_first_shot(&cfg, &mut inf, &mut b, &tank, 2.0);
    // Assert: hurt, he answers (js combat.js attackedT).
    assert!(inf.squads[0].soldiers[0].hp < 1e6, "the blast hurt him");
    assert!(answer.is_some(), "Prudente answers a blast as a round");
}

#[test]
fn a_raider_does_not_fire_on_a_man_his_band_has_not_noticed() {
    // Arrange: our man 15 m from the band, within a rifle's reach, his squad on recon or not, his own weapon ready or
    // kept cold; the raiders' weapons ready.
    let cfg = shipped_config();
    let d = 15.0;
    assert!(d < cfg.role[0].range_m, "in reach");
    let raider_fires = |recon: bool, fires: bool, secs: f32| {
        let (mut inf, mut b, tank) = setup(&cfg, BAND[0] + Vec2::new(0.0, d));
        b.quiet_squads = vec![recon, false];
        let me = &mut inf.squads[0].soldiers[0];
        (me.cool, me.hp, me.max_hp) = (if fires { 0.0 } else { 1e9 }, 1e6, 1e6);
        for m in &mut inf.squads[1].soldiers {
            m.cool = 0.0;
        }
        let r = rules(&cfg);
        (0..(secs / DT) as usize).any(|_| {
            b.step(&r, &mut inf, &tank, None, DT);
            b.tracers.iter().any(|t| t.side == Side::Raider)
        })
    };
    // Act + Assert: on recon and silent, not yet noticed in a second: not fired on (design/percezione-informazione.md
    // §3, §15).
    assert!(!raider_fires(true, false, 1.0), "a man on recon at {d} m is not fired on before he is noticed");
    // Act + Assert: noticed, he is fired on.
    assert!(raider_fires(false, false, 6.0), "a man at {d} m is fired on once noticed");
    // Act + Assert: on recon but firing, he is seen at once and fired on.
    assert!(raider_fires(true, true, 1.5), "a man on recon who fires is fired on");
}

// ---- Step P9 of design/percezione-informazione.md (§12; design/enemy-ai.md §4.3): the band's target ----

/// Our squads at `ours` (three men each, standing, holding their fire), the raider band of three of `roles` at
/// [`BAND`], the tank at `tank_at`; the band has seen each of ours and the tank (its counters at 100) and fights.
fn focus_world(cfg: &GameConfig, ours: &[Vec2], roles: [&str; 3], tank_at: Vec2) -> (Infantry, Battle, Tank) {
    let hp = cfg.infantry.hp;
    let man = |p: Vec2, role: usize| {
        let mut m = Soldier::new(role, p, 1.0, 0.0, hp);
        m.cool = 1e9;
        m
    };
    let role = |id: &str| cfg.role.iter().position(|r| r.id == id).expect("the role");
    let mut squads: Vec<Squad> = ours.iter().map(|&c| Squad::new(Side::Player, (0..3).map(|k| man(c + Vec2::new(k as f32 - 1.0, 0.0), 0)).collect())).collect();
    squads.push(Squad::new(Side::Raider, BAND.iter().zip(roles).map(|(&p, id)| man(p, role(id))).collect()));
    let band_squad = squads.len() - 1;
    let inf = Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, band_squad, 3, 3, vec![BAND[0]]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = tank_at;
    let band = &mut b.bands[0];
    for s in 0..ours.len() {
        band.notice.push(Notice { target: TargetId::Squad(s), m: 100.0, rate: 0.0, rate_t: 0.0, from: None, at: ours[s] });
    }
    band.notice.push(Notice { target: TargetId::Tank, m: 100.0, rate: 0.0, rate_t: 0.0, from: None, at: tank_at });
    band.state = BandState::Engaged;
    band.contact = Some(Contact { at: ours[0], err_m: 0.0, t: 0.0, seen: true, why: rustline::systems::ai::Why::Seen });
    (inf, b, tank)
}

/// The counters kept full while the test runs (they hold `notice_hold_s`, then empty, design §3).
fn keep_seen(b: &mut Battle) {
    let t = b.t;
    for n in &mut b.bands[0].notice {
        (n.m, n.rate_t) = (100.0, t);
    }
}

#[test]
fn a_band_without_rockets_does_not_pick_the_tank() {
    // Arrange: the tank 15 m before the band, our squad 25 m
    let cfg = shipped_config();
    let r = rules(&cfg);
    let (squad_at, tank_at) = (BAND[0] + Vec2::new(0.0, 25.0), BAND[0] + Vec2::new(8.0, 13.0));
    for (roles, want) in [(["r_rifle", "r_rifle", "r_mg"], TargetId::Squad(0)), (["r_rifle", "r_rpg", "r_rifle"], TargetId::Tank)] {
        let (mut inf, mut b, tank) = focus_world(&cfg, &[squad_at], roles, tank_at);
        // Act: a few of the doctrine's thoughts
        for _ in 0..60 {
            keep_seen(&mut b);
            b.step(&r, &mut inf, &tank, None, DT);
        }
        // Assert
        assert_eq!(b.bands[0].focus, Some(want), "the band of {roles:?}: what it can beat");
    }
}

#[test]
fn the_band_fires_on_the_squad_in_the_open_before_the_nearer_one_in_cover() {
    // Arrange: squad 0 still in heavy cover 12 m north of the band, squad 1 on the move in the open 16 m south (within
    // the rifles' reach)
    let cfg = shipped_config();
    let r = rules(&cfg);
    let (a, c) = (BAND[0] + Vec2::new(0.0, 12.0), BAND[0] - Vec2::new(0.0, 16.0));
    let (mut inf, mut b, tank) = focus_world(&cfg, &[a, c], ["r_rifle", "r_rifle", "r_rifle"], AWAY);
    b.bands[0].notice.retain(|n| n.target != TargetId::Tank);
    for m in &mut inf.squads[2].soldiers {
        m.cool = 0.0;
    }
    // Act: 3 s of the fight, squad 0 in its cover, squad 1 walking on the spot in the open
    for _ in 0..180 {
        keep_seen(&mut b);
        for m in &mut inf.squads[0].soldiers {
            m.cover = 2;
        }
        for m in &mut inf.squads[1].soldiers {
            m.cover = 0;
            m.path = vec![m.pos + Vec2::new(3.0, 0.0)].into();
        }
        b.step(&r, &mut inf, &tank, None, DT);
    }
    // Assert: the band's target the squad in the open; its rounds went there, none toward the nearer one
    assert_eq!(b.bands[0].focus, Some(TargetId::Squad(1)), "exposed and moving beats nearer in cover");
    let sup = |s: usize| inf.squads[s].soldiers.iter().map(|m| m.sup).sum::<f32>();
    assert!(sup(1) > 0.0, "squad 1 under fire");
    assert_eq!(sup(0), 0.0, "squad 0 untouched");
}

#[test]
fn a_man_who_cannot_see_the_focus_fires_on_what_he_sees() {
    // Arrange: as above, and a wall between the band's first man and squad 1 (the focus)
    let cfg = shipped_config();
    let r = rules(&cfg);
    let (a, c) = (BAND[0] + Vec2::new(0.0, 12.0), BAND[0] - Vec2::new(0.0, 16.0));
    let (mut inf, mut b, tank) = focus_world(&cfg, &[a, c], ["r_rifle", "r_rifle", "r_rifle"], AWAY);
    b.bands[0].notice.retain(|n| n.target != TargetId::Tank);
    // the band's men 2 m apart, the first one a wall of 4 m south of him
    for (k, m) in inf.squads[2].soldiers.iter_mut().enumerate() {
        m.pos = BAND[0] + Vec2::new(k as f32 * 4.0 - 4.0, 0.0);
        m.cool = 0.0;
    }
    let first = inf.squads[2].soldiers[0].pos;
    inf.nav.stamp(first - Vec2::new(0.0, 2.5), Vec2::new(3.0, 1.0), 0.0, 4.0, 2);
    // Act
    let mut by_first = Vec::new();
    for _ in 0..180 {
        keep_seen(&mut b);
        for m in &mut inf.squads[0].soldiers {
            m.cover = 2;
        }
        for m in &mut inf.squads[1].soldiers {
            m.cover = 0;
            m.path = vec![m.pos + Vec2::new(3.0, 0.0)].into();
        }
        b.step(&r, &mut inf, &tank, None, DT);
        by_first.extend(b.tracers.iter().filter(|t| t.by == (2, 0) && t.age == 0.0).map(|t| (t.from.xz(), t.to.xz())));
    }
    // Assert: the focus squad 1; the first man, blind to it, fired on squad 0, which he sees
    assert_eq!(b.bands[0].focus, Some(TargetId::Squad(1)));
    assert!(!by_first.is_empty(), "the first man fired");
    assert!(by_first.iter().all(|&(f, t)| passes((f, t), a) < 3.0), "at squad 0, the one he sees: {by_first:?}");
    let sup = |s: usize| inf.squads[s].soldiers.iter().map(|m| m.sup).sum::<f32>();
    assert!(sup(1) > 0.0, "the others fired on the focus");
}
