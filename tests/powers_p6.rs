//! P6 of the powers' plan (design/soldati.md §5): the anti-tank's Mine (a hidden field round the point, then back;
//! given to the squad, each of its anti-tank men), the scout's full Ricognizione (at a run whatever his squad's pace,
//! half as easy to notice, into an empty building holding his fire; the squad's into it with its fire held) and his
//! thermal sight (a hidden raider seen as far as he sees).

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::load,
    systems::{
        combat::{Battle, Rules, TargetId, field_eyes},
        garrison::{self, Buildings},
        infantry::{Infantry, OrderKind, Pace, Posture, Side, Soldier, Squad},
        jobs::{self, JobState, Power, TradeRules},
        minefield::Mines,
        orders::{self, Command, Field, Solo, Task},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
    world::{VoxelMap, generate_map_with, geography::MapPick},
};

const DT: f32 = 1.0 / 60.0;

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

fn role(cfg: &GameConfig, id: &str) -> usize {
    cfg.role.iter().position(|d| d.id == id).expect("a role of the game")
}

/// The shipped trades' numbers (data/base/rules/jobs.toml).
fn trade() -> TradeRules {
    TradeRules::from_content(&load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0)
}

/// A man of ours of role `id` at `at` with the powers `open` of his trade, his level read; tough.
fn man(cfg: &GameConfig, id: &str, at: Vec2, open: &[Power]) -> Soldier {
    let mut m = Soldier::new(role(cfg, id), at, 1.0, 0.0, 1e6);
    m.job = JobState { rank: 3, gated: true, open: open.iter().fold(0, |b, p| b | p.bit()), ..Default::default() };
    m
}

/// Our squad `men` on a flat grid 200 m square.
fn flat(men: Vec<Soldier>) -> Infantry {
    let mut q = Squad::new(Side::Player, men);
    (q.name, q.num) = ("Squadra 1".into(), 1);
    Infantry { squads: vec![q], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

/// Steps of the orders and the walk till `done`, at most `secs`; whether it came.
fn walk(cfg: &GameConfig, inf: &mut Infantry, secs: f32, mut done: impl FnMut(&Infantry) -> bool) -> bool {
    let r = rules(cfg);
    for _ in 0..(secs / DT) as usize {
        orders::upkeep(inf, &r, DT);
        orders::solo_upkeep(inf, &r, &[]);
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        if done(inf) {
            return true;
        }
    }
    false
}

#[test]
fn the_anti_tank_sent_to_mine_a_point_lays_a_hidden_field_round_it_and_goes_back() {
    // Arrange
    let cfg = cfg();
    let tr = trade();
    let mut inf = flat(vec![man(&cfg, "at", Vec2::new(50.0, 50.0), &[Power::Rpg, Power::Mines]), man(&cfg, "rifle", Vec2::new(48.0, 50.0), &[])]);
    let mate = inf.squads[0].soldiers[1].pos;
    let at = Vec2::new(50.0, 70.0);
    let said = orders::give_man(&mut inf, (0, 0), Command::Mines { at }, &rules(&cfg), &mut Field::tank(None));
    assert_eq!(said.as_deref(), Some("Vado a minare il punto."));
    assert!(walk(&cfg, &mut inf, 30.0, |i| !i.squads[0].soldiers[0].moving()), "never there");
    let spot = inf.squads[0].soldiers[0].pos;
    assert!(spot.distance(at) < 2.0, "at the point: {spot}");
    // Act
    let mut ms = Mines::default();
    assert!(jobs::lay_field(&cfg, &tr, &mut inf, &mut ms, -1.0).is_empty() && ms.mines.is_empty(), "his field's wait not over");
    let lines = jobs::lay_field(&cfg, &tr, &mut inf, &mut ms, 4.0);
    let again = jobs::lay_field(&cfg, &tr, &mut inf, &mut ms, 4.0);
    // Assert
    assert_eq!(ms.mines.len(), tr.mines_n as usize, "his field, once");
    assert!(ms.mines.iter().all(|m| m.ours && m.dmg == tr.mines_dmg && m.pen == tr.mines_pen), "ours: the raiders set them off, we never");
    let far = ms.mines.iter().map(|m| m.at.distance(spot)).fold(0.0, f32::max);
    assert!(far <= tr.mines_r_m + 1e-3 && far >= tr.mines_r_m * 0.8, "the field reaches {far} m of his {} m", tr.mines_r_m);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].1.starts_with("Campo minato pronto"), "{lines:?}");
    assert!(again.is_empty());
    let m = &inf.squads[0].soldiers[0];
    assert!(matches!(m.solo, Some(Solo::Rejoin { .. })), "back to his squad: {:?}", m.solo);
    assert_eq!(m.job.mines_t, 4.0 + tr.mines_cd, "his next field waits");
    assert_eq!(inf.squads[0].soldiers[1].pos, mate, "his mate did not move");
}

#[test]
fn mines_given_to_the_squad_go_to_each_of_its_anti_tank_men_who_has_them() {
    // Arrange: two anti-tank men, one without the power, a rifleman
    let cfg = cfg();
    let mut inf = flat(vec![man(&cfg, "at", Vec2::new(50.0, 50.0), &[Power::Mines]), man(&cfg, "at", Vec2::new(52.0, 50.0), &[Power::Rpg]), man(&cfg, "rifle", Vec2::new(48.0, 50.0), &[])]);
    // Act
    orders::give(&mut inf, 0, Command::Mines { at: Vec2::new(50.0, 70.0) }, &rules(&cfg), &mut Field::tank(None)).expect("taken");
    // Assert
    let solos: Vec<_> = inf.squads[0].soldiers.iter().map(|m| m.solo).collect();
    assert_eq!(solos, [Some(Solo::Mines { at: Vec2::new(50.0, 70.0) }), None, None]);
    assert_eq!(inf.squads[0].task, Task::Free, "the squad's own order is untouched");
}

/// Seconds the scout of a squad at pace `pace` takes to his Ricognizione's point 30 m off, on his card (`alone`) or
/// given to the squad.
fn recon_time(cfg: &GameConfig, pace: Pace, alone: bool) -> f32 {
    let mut inf = flat(vec![man(cfg, "scout", Vec2::new(50.0, 50.0), &[Power::Recon])]);
    inf.squads[0].pace = pace;
    let cmd = Command::Recon { at: Vec2::new(50.0, 80.0) };
    if alone {
        orders::give_man(&mut inf, (0, 0), cmd, &rules(cfg), &mut Field::tank(None)).expect("taken");
    } else {
        orders::give(&mut inf, 0, cmd, &rules(cfg), &mut Field::tank(None)).expect("taken");
    }
    let mut t = 0.0;
    assert!(
        walk(cfg, &mut inf, 60.0, |i| {
            t += DT;
            i.squads[0].soldiers[0].pos.distance(Vec2::new(50.0, 80.0)) < 1.5
        }),
        "never there"
    );
    t
}

#[test]
fn a_scout_on_his_ricognizione_runs_whatever_his_squads_pace() {
    // Arrange
    let cfg = cfg();
    // Act
    let (run, slow) = (recon_time(&cfg, Pace::Run, true), recon_time(&cfg, Pace::Slow, true));
    let (squad_run, squad_slow) = (recon_time(&cfg, Pace::Run, false), recon_time(&cfg, Pace::Slow, false));
    // Assert
    assert!((slow - run).abs() < 0.2, "alone: {slow} s at the slow pace, {run} s at the run");
    assert!((squad_slow - squad_run).abs() < 0.2, "the squad's: {squad_slow} s at the slow pace, {squad_run} s at the run");
}

/// The rate a calm band 16 m off fills its counter on our scout at, after 0.6 s of looking: on the move, his squad at
/// pace `pace`, on his Ricognizione (`recon`) or not, the fight's powers on.
fn notice(cfg: &GameConfig, recon: bool, pace: Pace) -> f32 {
    let r = rules(cfg);
    let lead = Vec2::new(100.0, 100.0);
    let mut me = man(cfg, "scout", lead + Vec2::new(0.0, 16.0), &[Power::Recon]);
    me.cool = 1e9;
    let mut raider = Soldier::new(role(cfg, "r_rifle"), lead, 1.0, 0.0, 1e6);
    raider.cool = 1e9;
    let mut inf = flat(vec![me]);
    inf.squads.push(Squad::new(Side::Raider, vec![raider]));
    (inf.squads[0].pace, inf.squads[0].posture) = (pace, Posture::Hold);
    {
        let Infantry { squads, nav, .. } = &mut inf;
        let to = squads[0].soldiers[0].pos + Vec2::new(40.0, 0.0);
        squads[0].soldiers[0].go_to(nav, &cfg.pathing, to);
        if recon {
            squads[0].soldiers[0].solo = Some(Solo::Recon { at: to, house: None });
        }
    }
    let mut b = Battle::new(&cfg.combat, 7);
    b.fx = Some(trade().fx);
    b.add_band(&cfg.ai, 1, 1, 2, vec![lead]);
    b.tank_hp = 0.0;
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
    tank.pos = Vec2::new(195.0, 5.0);
    for _ in 0..(0.6 / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    b.bands[0].notice.iter().find(|n| n.target == TargetId::Squad(0)).map_or(0.0, |n| n.rate)
}

#[test]
fn the_raiders_notice_a_scout_on_his_ricognizione_as_one_at_the_slow_advance_at_half_the_pace() {
    // Arrange
    let cfg = cfg();
    // Act
    let (plain, recon) = (notice(&cfg, false, Pace::Slow), notice(&cfg, true, Pace::Run));
    let recon_slow = notice(&cfg, true, Pace::Slow);
    // Assert
    assert!(plain > 0.0, "the band looks at him: {plain}");
    assert!((recon / plain - trade().fx.recon_seen).abs() < 0.01, "on recon {recon}, at the slow advance {plain}");
    assert!((recon_slow - recon).abs() < 1e-4, "on recon he runs, whatever his squad's pace: {recon_slow} against {recon}");
}

#[test]
fn a_scout_watching_from_a_building_holds_his_fire() {
    // Arrange: a raider in his reach, in the open; the same scout watching or not
    let cfg = cfg();
    let r = rules(&cfg);
    let fired = |watch: bool| {
        let mut me = man(&cfg, "scout", Vec2::new(50.0, 50.0), &[Power::Recon]);
        me.cool = 0.0;
        if watch {
            me.solo = Some(Solo::Watch { b: 0 });
        }
        let mut raider = Soldier::new(role(&cfg, "r_rifle"), Vec2::new(50.0, 62.0), 1.0, 0.0, 1e6);
        raider.cool = 1e9;
        let mut inf = flat(vec![me]);
        inf.squads.push(Squad::new(Side::Raider, vec![raider]));
        let mut b = Battle::new(&cfg.combat, 7);
        let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
        tank.pos = Vec2::new(190.0, 190.0);
        let mut n = 0;
        for _ in 0..(5.0 / DT) as usize {
            let k = b.tracers.len();
            b.step(&r, &mut inf, &tank, None, DT);
            n += b.tracers[k.min(b.tracers.len())..].iter().filter(|t| t.side == Side::Player).count();
        }
        n
    };
    // Act / Assert
    assert!(fired(false) > 0, "in the open he fires at will");
    assert_eq!(fired(true), 0, "watching, never");
}

/// A real map with houses, its buildings, the tank's squad set down 6 m out of the door of a house that takes three
/// men or more, its first man a scout of level 1, and that house.
fn by_a_house() -> (GameConfig, VoxelMap, Buildings, Infantry, usize) {
    let cfg = cfg();
    let pick = MapPick::from_ids(Some("forest"), Some("villages"), Some("river"), Some("open"), None).expect("pick");
    let (map, land) = generate_map_with(&cfg, 1955, &pick).expect("the map generates");
    let bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let nav = NavGrid::from_map(&map, &cfg.pathing);
    let b = (0..bl.list.len()).find(|&b| bl.list[b].cap >= 3 && nav.cell_at(bl.list[b].out).is_some_and(|c| nav.standable(c, &cfg.pathing))).expect("a house to go into");
    let out = bl.list[b].out;
    let away = (out - bl.list[b].centre()).normalize_or(Vec2::Y);
    let tank = out + away * (6.0 + cfg.infantry.spawn_behind_m);
    let mut inf = Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, tank, away.x.atan2(away.y)).expect("the squad");
    bl.mark(&mut inf.nav);
    let scout = role(&cfg, "scout");
    let m = &mut inf.squads[0].soldiers[0];
    m.role = scout;
    m.job = JobState { rank: 1, gated: true, open: Power::Recon.bit(), ..Default::default() };
    (cfg, map, bl, inf, b)
}

#[test]
fn a_scout_sent_to_recon_an_empty_house_goes_in_and_watches_till_his_squads_next_order() {
    // Arrange
    let (cfg, map, mut bl, mut inf, b) = by_a_house();
    let r = rules(&cfg);
    let centre = bl.list[b].centre();
    let said = {
        let mut f = Field { bl: Some(&mut bl), map: Some(&map), cfg: Some(&cfg), ..Field::default() };
        orders::give_man(&mut inf, (0, 0), Command::Recon { at: centre }, &r, &mut f)
    };
    assert_eq!(said.as_deref(), Some("In ricognizione all'edificio, in silenzio."));
    let battle = Battle::new(&cfg.combat, 7);
    // Act: the walk, the orders and the going in, till he is in
    let mut inside = false;
    for _ in 0..(40.0 / DT) as usize {
        inf.step(&map, &cfg.infantry, &cfg.role, &cfg.pathing, DT);
        orders::solo_upkeep(&mut inf, &r, &[]);
        orders::enter_watchers(&mut inf, &mut bl, &map, &cfg, &battle);
        if inf.squads[0].soldiers[0].held.is_some() {
            inside = true;
            break;
        }
    }
    // Assert
    assert!(inside, "never in: {:?}", inf.squads[0].soldiers[0].solo);
    assert_eq!(inf.squads[0].soldiers[0].held.map(|h| h.b), Some(b));
    assert_eq!(inf.squads[0].soldiers[0].solo, Some(Solo::Watch { b }));
    assert!(inf.squads[0].soldiers[1..].iter().all(|m| m.held.is_none()), "his mates stay out");
    for _ in 0..(3.0 / DT) as usize {
        orders::solo_upkeep(&mut inf, &r, &[]);
        orders::enter_watchers(&mut inf, &mut bl, &map, &cfg, &battle);
    }
    assert_eq!(inf.squads[0].soldiers[0].solo, Some(Solo::Watch { b }), "he stays");
    // the squad's next order brings him out and back to it
    let to = inf.squads[0].soldiers[1].pos;
    let mut f = Field { bl: Some(&mut bl), map: Some(&map), cfg: Some(&cfg), ..Field::default() };
    orders::give(&mut inf, 0, Command::Ground { kind: OrderKind::Move, at: to, face: None, quiet: false, append: false }, &r, &mut f).expect("taken");
    assert!(inf.squads[0].soldiers[0].held.is_none() && inf.squads[0].soldiers[0].solo.is_none());
    assert!(garrison::foes_in(&inf, &bl, b, Side::Raider) == 0 && !bl.list[b].occ.contains(&(0, 0)), "out of the house");
}

#[test]
fn the_squads_recon_on_an_empty_house_takes_it_with_its_fire_held() {
    // Arrange
    let (cfg, map, mut bl, mut inf, b) = by_a_house();
    let centre = bl.list[b].centre();
    // Act
    let said = {
        let mut f = Field { bl: Some(&mut bl), map: Some(&map), cfg: Some(&cfg), ..Field::default() };
        orders::give(&mut inf, 0, Command::Recon { at: centre }, &rules(&cfg), &mut f)
    };
    // Assert
    assert_eq!(said.as_deref(), Some("Edificio vuoto: entriamo e osserviamo, senza sparare."));
    assert!(matches!(inf.squads[0].task, Task::Garrison { b: x, .. } if x == b), "{:?}", inf.squads[0].task);
    assert_eq!(inf.squads[0].posture, Posture::Hold);
}

#[test]
fn a_scouts_thermal_sight_sees_a_hidden_raider_as_far_as_he_sees() {
    // Arrange: a scout without his level 3, one with it, a rifleman
    let cfg = cfg();
    let r = rules(&cfg);
    let inf = flat(vec![man(&cfg, "scout", Vec2::new(50.0, 50.0), &[Power::Recon, Power::Binoculars]), man(&cfg, "scout", Vec2::new(52.0, 50.0), &[Power::Recon, Power::Binoculars, Power::Thermal]), man(&cfg, "rifle", Vec2::new(48.0, 50.0), &[])]);
    let tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
    // Act
    let eyes = field_eyes(&r, &inf, &tank, false);
    // Assert
    let p = &cfg.ai.perception;
    assert_eq!(eyes.iter().map(|e| e.hide_k).collect::<Vec<_>>(), [p.hide_see_scout_k, 1.0, p.hide_see_k]);
}
