//! Phase 6, slice 2: the squads' orders (src/systems/orders.rs, the fire gates in combat.rs `aim`), from the JS at
//! commit 35266ce (js/systems/squads.js orderAttack, orderSuppress, orderRetreat, orderAmbush, orderEscort, the stops
//! of a path; sectors.js). On a flat grid with the men set by hand; the shipped values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        ai::BandState,
        combat::{Battle, Rules},
        infantry::{Infantry, OrderKind, Posture, Side, Soldier, Squad},
        orders::{self, Command, Task},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The raider band's three men, side by side.
const BAND: [Vec2; 3] = [Vec2::new(100.0, 100.0), Vec2::new(101.0, 100.0), Vec2::new(99.0, 100.0)];
/// Far from everything.
const AWAY: Vec2 = Vec2::new(195.0, 5.0);

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// Our squad (`ours`, weapons ready, tough) and the band at [`BAND`] that does not fire; the tank at `tank_at`.
fn setup(cfg: &GameConfig, ours: &[Vec2], tank_at: Vec2) -> (Infantry, Battle, Tank) {
    let man = |p: Vec2, cool: f32, hp: f32| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, hp);
        m.cool = cool;
        m
    };
    let mut ourselves = Squad::new(Side::Player, ours.iter().map(|&p| man(p, 0.0, 1e6)).collect());
    ourselves.name = "Squadra 1".into();
    let inf = Infantry {
        squads: vec![ourselves, Squad::new(Side::Raider, BAND.iter().map(|&p| man(p, 1e9, cfg.infantry.hp)).collect())],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, BAND.len(), 2, vec![BAND[0]]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = tank_at;
    (inf, b, tank)
}

/// Our side's rounds fired in the last step (a tracer lives tracer_s: caught as fired).
/// How near a round's line (from, to) passes `p`, metres: a bullet flies on past a man it misses (B4), so whom it was
/// fired at is told by its line, not by where it stopped.
fn passes(line: (Vec2, Vec2), p: Vec2) -> f32 {
    let (a, ab) = (line.0, line.1 - line.0);
    p.distance(a + ab * ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0))
}

/// Our side's rounds fired since `before`, their lines.
fn ours_lines(b: &Battle, before: usize) -> Vec<(Vec2, Vec2)> {
    b.tracers[before.min(b.tracers.len())..].iter().filter(|t| t.side == Side::Player).map(|t| (t.from.xz(), t.to.xz())).collect()
}

fn ours_fired(b: &Battle, before: usize) -> Vec<Vec2> {
    b.tracers[before.min(b.tracers.len())..].iter().filter(|t| t.side == Side::Player).map(|t| t.to.xz()).collect()
}

/// `secs` of play: the orders' upkeep, the men walk, the fight; where our side's rounds ended, in order.
fn play(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, secs: f32) -> Vec<Vec2> {
    let r = rules(cfg);
    let mut shots = Vec::new();
    for _ in 0..(secs / DT) as usize {
        for (who, line) in orders::upkeep(inf, &r, DT) {
            b.say(&who, &line);
        }
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        let before = b.tracers.len();
        b.step(&r, inf, tank, None, DT);
        shots.extend(ours_fired(b, before));
    }
    shots
}

fn give(cfg: &GameConfig, inf: &mut Infantry, tank: &Tank, cmd: Command) -> Option<String> {
    orders::give(inf, 0, cmd, &rules(cfg), &mut orders::Field::tank(Some((tank.pos, tank.heading, cfg.tank.half_length_m))))
}

#[test]
fn an_attack_fires_on_its_raider_even_from_a_squad_told_not_to_fire() {
    // Arrange: our man 15 m from the band, Non sparare; raider 2, moved 10 m aside, is the one ordered.
    let cfg = shipped_config();
    let ours = BAND[0] + Vec2::new(0.0, 15.0);
    let (mut inf, mut b, tank) = setup(&cfg, &[ours], AWAY);
    inf.squads[1].soldiers[2].pos = BAND[0] + Vec2::new(-10.0, -1.0);
    inf.squads[0].posture = Posture::Silent;
    // Act: 2 s, the raiders held where they stand.
    let said = give(&cfg, &mut inf, &tank, Command::Attack((1, 2)));
    let r = rules(&cfg);
    let mut shots = Vec::new();
    for _ in 0..(2.0 / DT) as usize {
        orders::upkeep(&mut inf, &r, DT);
        let before = b.tracers.len();
        b.step(&r, &mut inf, &tank, None, DT);
        shots.extend(ours_lines(&b, before));
        for m in &mut inf.squads[1].soldiers {
            m.path.clear();
        }
    }
    // Assert: he fires, at the raider ordered (a miss lands within 2.2 m), not at the nearer one.
    assert!(said.is_some_and(|l| l.starts_with("Bersaglio ricevuto")));
    assert!(!shots.is_empty(), "the attack overrides Non sparare");
    let to = inf.squads[1].soldiers[2].pos;
    assert!(shots.iter().all(|&s| passes(s, to) < 3.0), "all on the raider ordered: {shots:?}");
}

#[test]
fn suppression_keeps_firing_on_its_raider_behind_a_wall_where_an_attack_cannot() {
    // Arrange: a wall 3 m high between our man and the band, our man Non sparare.
    let cfg = shipped_config();
    let ours = BAND[0] + Vec2::new(0.0, 15.0);
    for (cmd, fires) in [(Command::Suppress((1, 0)), true), (Command::Attack((1, 0)), false)] {
        let (mut inf, mut b, tank) = setup(&cfg, &[ours], AWAY);
        for x in 80..120 {
            inf.nav.top[x + 200 * 107] = 4.0;
        }
        inf.squads[0].posture = Posture::Silent;
        give(&cfg, &mut inf, &tank, cmd);
        // Act: 2 s of the fight, nobody walking.
        let r = rules(&cfg);
        let mut shots = 0;
        for _ in 0..(2.0 / DT) as usize {
            let before = b.tracers.len();
            b.step(&r, &mut inf, &tank, None, DT);
            shots += ours_fired(&b, before).len();
        }
        // Assert: suppression fires blind on where he is (js orderSuppress "anche senza vederlo"); an attack needs him
        // seen.
        assert_eq!(shots > 0, fires, "{cmd:?}: {shots} rounds");
    }
}

#[test]
fn a_retreat_runs_to_the_tanks_far_side_without_firing() {
    // Arrange: our man 15 m from the band, the tank 30 m behind him.
    let cfg = shipped_config();
    let ours = BAND[0] + Vec2::new(0.0, 15.0);
    let tank_at = BAND[0] + Vec2::new(0.0, 45.0);
    let (mut inf, mut b, tank) = setup(&cfg, &[ours], tank_at);
    // Act
    give(&cfg, &mut inf, &tank, Command::Retreat);
    let r = rules(&cfg);
    let mut shots = Vec::new();
    for _ in 0..(12.0 / DT) as usize {
        orders::upkeep(&mut inf, &r, DT);
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        let before = b.tracers.len();
        b.step(&r, &mut inf, &tank, None, DT);
        if inf.squads[0].task == Task::Retreat {
            shots.extend(ours_fired(&b, before));
        }
    }
    // Assert: no round on the way (there, the posture's rules again), and he ends past the tank, away from the band.
    assert!(shots.is_empty(), "no firing while falling back: {shots:?}");
    let m = inf.squads[0].soldiers[0].pos;
    assert!(m.y > tank_at.y + cfg.tank.half_length_m, "behind the hull from the band: {m}");
    assert_eq!(inf.squads[0].task, Task::Free, "there: the retreat is over");
}

#[test]
fn a_path_of_stops_is_walked_in_order_and_a_quiet_leg_holds_its_fire() {
    // Arrange: our man out of the band's reach; a move, then two stops, the last toward the band without firing.
    let cfg = shipped_config();
    let ours = Vec2::new(100.0, 160.0);
    let (mut inf, mut b, tank) = setup(&cfg, &[ours], AWAY);
    let (a, mid, c) = (Vec2::new(100.0, 150.0), Vec2::new(110.0, 140.0), Vec2::new(100.0, 112.0));
    let ground = |at: Vec2, quiet: bool, append: bool| Command::Ground { kind: OrderKind::Move, at, face: None, quiet, append };
    give(&cfg, &mut inf, &tank, ground(a, false, false));
    let said = give(&cfg, &mut inf, &tank, ground(mid, false, true));
    give(&cfg, &mut inf, &tank, ground(c, true, true));
    assert_eq!(inf.squads[0].stops.len(), 2);
    // Act
    let r = rules(&cfg);
    let (mut passed, mut shots) = (false, 0);
    for _ in 0..(40.0 / DT) as usize {
        orders::upkeep(&mut inf, &r, DT);
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        let before = b.tracers.len();
        b.step(&r, &mut inf, &tank, None, DT);
        let m = &inf.squads[0].soldiers[0];
        passed |= m.pos.distance(mid) < 2.0;
        if m.moving() && inf.squads[0].quiet_leg {
            shots += ours_fired(&b, before).len();
        }
    }
    // Assert: through the middle stop to the last; on the quiet leg, within reach of the band, not a round.
    assert!(said.is_some_and(|l| l.starts_with("Tappa")));
    assert!(passed, "he passed the middle stop");
    assert!(inf.squads[0].soldiers[0].pos.distance(c) < 2.5, "at the last stop: {}", inf.squads[0].soldiers[0].pos);
    assert_eq!(shots, 0, "the leg without firing");
}

#[test]
fn a_squad_set_in_its_sector_fires_only_on_what_comes_into_it() {
    // Arrange: our man 15 m from the band (beyond sector_close), set where he stands, the sector facing the band or
    // away from it.
    let cfg = shipped_config();
    let ours = BAND[0] + Vec2::new(0.0, 15.0);
    assert!(15.0 > cfg.infantry.sector_close_m);
    for (face, fires) in [(std::f32::consts::PI, true), (0.0, false)] {
        let (mut inf, mut b, tank) = setup(&cfg, &[ours], AWAY);
        give(&cfg, &mut inf, &tank, Command::Ground { kind: OrderKind::Move, at: ours, face: Some(face), quiet: false, append: false });
        // Act
        let shots = play(&cfg, &mut inf, &mut b, &tank, 2.0);
        // Assert (js inWatch): the band in the sector, fired on; behind his back, let be.
        assert_eq!(!shots.is_empty(), fires, "sector facing {face}: {} rounds", shots.len());
    }
}

#[test]
fn an_ambush_is_unseen_till_close_holds_its_fire_and_springs_when_they_come_within_its_trigger() {
    // Arrange: our man 20 m ahead of the band, standing (not quiet), in ambush where he stands.
    let cfg = shipped_config();
    let ours = BAND[0] + Vec2::new(0.0, 20.0);
    let (mut inf, mut b, tank) = setup(&cfg, &[ours], AWAY);
    give(&cfg, &mut inf, &tank, Command::Ambush { at: ours, face: None });
    // Act: the ambush set while the band is far, then the band back, a few seconds go by.
    for m in &mut inf.squads[1].soldiers {
        m.pos = AWAY;
    }
    play(&cfg, &mut inf, &mut b, &tank, 3.0);
    for (m, &p) in inf.squads[1].soldiers.iter_mut().zip(&BAND) {
        (m.pos, m.prev) = (p, p);
        m.path.clear();
    }
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, BAND.len(), 2, vec![BAND[0]]);
    let shots = play(&cfg, &mut inf, &mut b, &tank, 3.0);
    // Assert: set, unseen beyond ambush_reveal (a man standing there would be seen), holding fire beyond the trigger.
    assert!(orders::lurking(&inf.squads[0]), "set and waiting: {:?}", inf.squads[0].task);
    assert!(20.0 > cfg.role[0].range_m * cfg.infantry.ambush_trigger, "the band is beyond the trigger");
    assert_ne!(b.bands[0].state, BandState::Engaged, "unseen");
    assert!(shots.is_empty(), "holding fire");

    // Act: a raider walks to within the trigger.
    inf.squads[1].soldiers[0].pos = ours - Vec2::new(0.0, cfg.role[0].range_m * cfg.infantry.ambush_trigger - 1.0);
    let shots = play(&cfg, &mut inf, &mut b, &tank, 1.0);
    // Assert: sprung, firing, on the radio.
    assert!(!shots.is_empty(), "it springs");
    assert!(matches!(inf.squads[0].task, Task::Ambush { sprung: Some(_), .. }));
    assert!(b.radio.iter().any(|l| l.text == "Fuoco! Imboscata!"), "{:?}", b.radio);
}

#[test]
fn an_escort_keeps_behind_the_squad_it_escorts() {
    // Arrange: squad 0 (one man) escorts squad 2 (one man walking north); the band far away.
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = setup(&cfg, &[Vec2::new(40.0, 40.0)], AWAY);
    for m in &mut inf.squads[1].soldiers {
        m.pos = AWAY;
    }
    let mut lead = Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(60.0, 60.0), 1.0, 0.0, cfg.infantry.hp)]);
    lead.name = "Squadra 2".into();
    inf.squads.push(lead);
    let said = give(&cfg, &mut inf, &tank, Command::Escort(2));
    {
        let Infantry { squads, nav, .. } = &mut inf;
        squads[2].soldiers[0].go_to(nav, &cfg.pathing, Vec2::new(60.0, 80.0));
    }
    // Act
    play(&cfg, &mut inf, &mut b, &tank, 15.0);
    // Assert: behind the escorted man's back, about escort_back_m off.
    let lp = inf.squads[2].soldiers[0].pos;
    let me = inf.squads[0].soldiers[0].pos;
    assert_eq!(said.as_deref(), Some("Ricevuto, scortiamo Squadra 2."));
    assert!(me.y < lp.y, "behind him: {me} vs {lp}");
    assert!((me.distance(lp) - cfg.infantry.escort_back_m).abs() < 3.0, "about escort_back_m behind: {}", me.distance(lp));
}


#[test]
fn a_squad_we_escort_has_no_card_no_pick_and_takes_no_orders() {
    // Arrange: our squad, and the refugees beside it marked as a ward (js missions.js escort: civs nobody commands).
    let cfg = shipped_config();
    let (mut inf, _b, tank) = setup(&cfg, &[Vec2::new(50.0, 40.0)], Vec2::new(60.0, 40.0));
    let mut civs = Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(52.0, 40.0), 1.0, 0.0, cfg.infantry.hp)]);
    civs.ward = true;
    inf.squads.push(civs);
    let ward = inf.squads.len() - 1;
    // Act + Assert: not among the cards and number keys.
    assert_eq!(inf.ours(), vec![0], "the cards and keys: our squad only");
    // Act + Assert: a click on them picks nobody.
    inf.pick(Some(ward), false);
    assert!(inf.picked().is_empty(), "the refugees cannot be picked");
    // Act + Assert: an order to them is not taken.
    let r = rules(&cfg);
    let said = orders::give(&mut inf, ward, Command::Ground { kind: OrderKind::Move, at: Vec2::new(80.0, 80.0), face: None, quiet: false, append: false }, &r, &mut orders::Field::tank(Some((tank.pos, tank.heading, cfg.tank.half_length_m))));
    assert_eq!(said, None, "no answer: no order");
    assert!(inf.squads[ward].order.is_none(), "no order set");
}
