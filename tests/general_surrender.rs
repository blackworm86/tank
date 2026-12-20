//! Step G3c of design/ia-generale.md (§2.5): the surrender. A band that must fall back with no structure of the Horde
//! standing gives up, and so does a routed one that our men catch up with; its men stop, fire on nobody and are no
//! longer our targets; taken by one of ours it pays and walks off the map, ignored it runs off with nothing given;
//! shot at, no band surrenders again on that stage. Waves, the élite and the packs never do. The shipped `[ai]`
//! values; a band on a flat grid.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::{catalog::Catalog, economy::surrender_scrap},
    config::GameConfig,
    content::data::load,
    systems::{
        ai::{BandState, Contact, Why},
        combat::{Battle, Rules, Taken},
        command::{BandRole, Command, Place, PlaceKind},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
const START: Vec2 = Vec2::new(5.0, 100.0);
const EXIT: Vec2 = Vec2::new(195.0, 100.0);
/// The men of the band.
const BAND: usize = 4;
/// Where the band stands, 12 m from the map's south edge; the Horde's only camp; far from everything.
const HERE: Vec2 = Vec2::new(100.0, 12.0);
const CAMP: Vec2 = Vec2::new(100.0, 90.0);
const AWAY: Vec2 = Vec2::new(195.0, 195.0);

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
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

/// One man of ours at `ours` who holds his fire (squad 0), a band of four of quality 2 at [`HERE`] that has seen a
/// foe to its north and holds its fire too (squad 1, band 0), the tank parked at [`AWAY`], and a general over one
/// camp at [`CAMP`], taken already unless `camp_stands`.
fn field(cfg: &GameConfig, ours: Vec2, camp_stands: bool) -> (Infantry, Battle, Tank) {
    let hp = cfg.infantry.hp;
    let quiet = |p: Vec2| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, hp);
        m.cool = 1e9;
        m
    };
    let inf = Infantry {
        squads: vec![Squad::new(Side::Player, vec![quiet(ours)]), Squad::new(Side::Raider, (0..BAND).map(|i| quiet(HERE + Vec2::new(i as f32 * 0.3, 0.0))).collect())],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, BAND, 2, vec![HERE]);
    b.bands[0].contact = Some(Contact { at: HERE + Vec2::new(0.0, 30.0), err_m: 0.0, t: 0.0, seen: true, why: Why::Seen });
    b.command = Some(Command { level: 1, places: vec![Place { kind: PlaceKind::Camp, at: CAMP, face: 0.0, value: 0.5 }], start: START, exit: EXIT, ..Default::default() });
    if !camp_stands {
        b.structure_down(CAMP, 12.0);
    }
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = AWAY;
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

/// The band's morale falls to `under` − 5: under the retreat's mark it falls back, under the rout's it runs.
fn lose_heart(inf: &mut Infantry, under: f32) {
    for m in &mut inf.squads[1].soldiers {
        m.morale = under - 5.0;
    }
}

/// The band loses heart with no structure of the Horde standing, and gives up: the field after it has.
fn a_band_with_its_hands_up(cfg: &GameConfig, ours: Vec2) -> (Infantry, Battle, Tank) {
    let (mut inf, mut b, tank) = field(cfg, ours, false);
    walk(cfg, &mut inf, &mut b, &tank, 0.2);
    lose_heart(&mut inf, cfg.ai.morale.band_retreat);
    walk(cfg, &mut inf, &mut b, &tank, 0.5);
    assert!(b.bands[0].yielded.is_some(), "it gives up: {:?}", b.bands[0].state);
    (inf, b, tank)
}

/// Our man keeps `off` metres behind the last man of the band, which runs north routed, for `secs` seconds.
fn chase(cfg: &GameConfig, inf: &mut Infantry, b: &mut Battle, tank: &Tank, off: f32, secs: f32) {
    let mut t = 0.0;
    while t < secs {
        let last = inf.squads[1].soldiers.iter().map(|m| m.pos).min_by(|a, c| a.y.total_cmp(&c.y)).expect("a man");
        inf.squads[0].soldiers[0].pos = last - Vec2::new(0.0, off);
        lose_heart(inf, cfg.ai.morale.band_rout);
        walk(cfg, inf, b, tank, 0.1);
        t += 0.1;
    }
}

fn said(b: &Battle, text: &str) -> bool {
    b.radio.iter().any(|l| l.text.contains(text))
}

#[test]
fn a_band_that_must_fall_back_with_no_structure_standing_gives_up_where_it_stands() {
    // Arrange / Act
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = a_band_with_its_hands_up(&cfg, AWAY);
    let at: Vec<Vec2> = inf.squads[1].soldiers.iter().map(|m| m.pos).collect();

    // Assert: hands up, said on the radio, and it stays there
    assert!(inf.squads[1].soldiers.iter().all(|m| m.yielded && !m.moving()), "every man has his hands up and stands");
    assert!(said(&b, "Si arrendono!"), "{:?}", b.radio);
    walk(&cfg, &mut inf, &mut b, &tank, 5.0);
    assert!(inf.squads[1].soldiers.iter().zip(&at).all(|(m, p)| m.pos.distance(*p) < 0.5), "they do not move");
    assert_eq!(b.bands[0].task, "si arrende");
}

#[test]
fn a_band_with_a_structure_to_fall_back_on_does_not_give_up() {
    // Arrange
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = field(&cfg, AWAY, true);
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);

    // Act
    lose_heart(&mut inf, cfg.ai.morale.band_retreat);
    walk(&cfg, &mut inf, &mut b, &tank, 2.0);

    // Assert: it falls back on the camp
    assert_eq!(b.bands[0].state, BandState::Retreating);
    assert!(b.bands[0].yielded.is_none() && inf.squads[1].soldiers.iter().all(|m| !m.yielded));
}

#[test]
fn a_routed_band_our_men_stay_upon_gives_up_though_a_structure_stands() {
    // Arrange: routed, running for its camp
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, AWAY, true);
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);
    lose_heart(&mut inf, cfg.ai.morale.band_rout);
    walk(&cfg, &mut inf, &mut b, &tank, 0.5);
    assert!(b.bands[0].routed, "it runs");

    // Act: our man keeps just outside surrender_near_m of its last man for longer than surrender_near_s
    chase(&cfg, &mut inf, &mut b, &tank, k.surrender_near_m + 2.0, k.surrender_near_s + 2.0);

    // Assert
    assert!(b.bands[0].yielded.is_none(), "nobody is upon it");

    // Act: within it, just short of the time, then past it
    chase(&cfg, &mut inf, &mut b, &tank, k.surrender_near_m - 2.0, k.surrender_near_s - 1.0);
    let before = b.bands[0].yielded.is_some();
    chase(&cfg, &mut inf, &mut b, &tank, k.surrender_near_m - 2.0, 2.0);

    // Assert
    assert!(!before, "not before surrender_near_s");
    assert!(b.bands[0].yielded.is_some(), "caught up with, it gives up");
}

#[test]
fn one_of_ours_by_it_for_the_taking_time_takes_the_band_and_it_walks_off_the_map() {
    // Arrange: hands up, our man far
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = a_band_with_its_hands_up(&cfg, AWAY);

    // Act: he comes within surrender_take_m, just short of the time
    inf.squads[0].soldiers[0].pos = HERE + Vec2::new(0.0, k.surrender_take_m - 1.0);
    walk(&cfg, &mut inf, &mut b, &tank, k.surrender_take_s - 0.5);

    // Assert
    assert!(b.taken.is_empty() && b.bands[0].yielded.is_some_and(|y| y.leaving.is_none()), "not yet");

    // Act: past the time
    walk(&cfg, &mut inf, &mut b, &tank, 1.0);

    // Assert: taken; the campaign has four men to pay for, the man who took them the experience of four kills
    assert_eq!(b.taken, vec![Taken { men: BAND as u32, specialists: 0 }]);
    assert_eq!(b.xp.iter().filter(|h| h.kill && h.by == (0, 0)).count(), BAND);
    assert_eq!(b.bands[0].yielded.and_then(|y| y.leaving), Some(true));
    assert!(said(&b, "Presi in consegna: 4 predoni"), "{:?}", b.radio);
    assert!(b.intercepts.is_empty() && !said(&b, "Un prigioniero parla"), "the Horde has nothing standing: nothing to tell");

    // Act: they walk to the edge, 12 m south
    walk(&cfg, &mut inf, &mut b, &tank, 20.0);

    // Assert: gone, and no kills
    assert!(inf.squads[1].soldiers.iter().all(|m| !m.alive()), "off the map");
    assert_eq!(b.kills, 0, "prisoners are not kills");
}

#[test]
fn a_band_left_alone_for_the_waiting_time_runs_off_the_map_and_gives_nothing() {
    // Arrange: hands up; one of ours watches from within surrender_watch_m, too far to take it
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = a_band_with_its_hands_up(&cfg, HERE + Vec2::new(0.0, k.surrender_watch_m - 5.0));

    // Act: the waiting time and more
    walk(&cfg, &mut inf, &mut b, &tank, k.surrender_wait_s + 3.0);

    // Assert: watched, it stays
    assert!(b.bands[0].yielded.is_some_and(|y| y.leaving.is_none()), "one of ours is in sight: it waits");

    // Act: he walks away
    inf.squads[0].soldiers[0].pos = AWAY;
    walk(&cfg, &mut inf, &mut b, &tank, 1.0);

    // Assert
    assert_eq!(b.bands[0].yielded.and_then(|y| y.leaving), Some(false), "nobody came for them: they run");
    walk(&cfg, &mut inf, &mut b, &tank, 20.0);
    assert!(inf.squads[1].soldiers.iter().all(|m| !m.alive()), "off the map");
    assert!(b.taken.is_empty() && b.xp.is_empty() && b.kills == 0, "nothing given");
}

#[test]
fn shooting_at_men_with_their_hands_up_ends_every_surrender_on_the_stage() {
    // Arrange: hands up for longer than a round's flight
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = a_band_with_its_hands_up(&cfg, AWAY);
    walk(&cfg, &mut inf, &mut b, &tank, 3.0);

    // Act: one of them is hit
    inf.squads[1].soldiers[0].hp -= 1.0;
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);

    // Assert: they run, and nobody gives up again
    assert!(b.no_quarter);
    assert!(b.bands[0].yielded.is_none() && inf.squads[1].soldiers.iter().all(|m| !m.yielded));
    assert!(said(&b, "nessun predone si arrenderà più"), "{:?}", b.radio);
    lose_heart(&mut inf, cfg.ai.morale.band_retreat);
    walk(&cfg, &mut inf, &mut b, &tank, 3.0);
    assert!(b.bands[0].yielded.is_none(), "no band surrenders for the rest of the stage");
}

#[test]
fn a_wave_of_the_clock_the_elite_and_a_pack_never_give_up() {
    let cfg = shipped_config();
    for case in ["wave", "elite", "pack"] {
        // Arrange: the band that would give up, but for what it is
        let (mut inf, mut b, tank) = field(&cfg, AWAY, false);
        match case {
            "wave" => b.bands[0].wave = true,
            "elite" => b.bands[0].quality = 5,
            _ => {
                let dog = cfg.role.iter().position(|r| BandRole::Pack.specialists().contains(&r.id.as_str())).expect("a role of the pack");
                inf.squads[1].soldiers[0].role = dog;
            }
        }
        walk(&cfg, &mut inf, &mut b, &tank, 0.2);

        // Act
        lose_heart(&mut inf, cfg.ai.morale.band_retreat);
        walk(&cfg, &mut inf, &mut b, &tank, 3.0);

        // Assert
        assert!(b.bands[0].yielded.is_none(), "{case}: it never surrenders");
    }
}

#[test]
fn a_prisoner_tells_where_a_structure_of_the_horde_stands_once() {
    // Arrange: routed and caught up with, its camp standing, it gives up
    let cfg = shipped_config();
    let k = &cfg.ai.command;
    let (mut inf, mut b, tank) = field(&cfg, AWAY, true);
    walk(&cfg, &mut inf, &mut b, &tank, 0.2);
    chase(&cfg, &mut inf, &mut b, &tank, k.surrender_near_m - 2.0, k.surrender_near_s + 2.0);
    assert!(b.bands[0].yielded.is_some(), "it gives up");

    // Act: our man stays by it for the taking time
    walk(&cfg, &mut inf, &mut b, &tank, k.surrender_take_s + 1.0);

    // Assert: the camp is marked, exactly
    assert_eq!(b.taken.len(), 1);
    assert_eq!(b.intercepts.iter().map(|i| (i.at, i.err_m)).collect::<Vec<_>>(), vec![(CAMP, 0.0)]);
    assert!(said(&b, "Un prigioniero parla"), "{:?}", b.radio);
}

#[test]
fn nobody_fires_on_men_with_their_hands_up_and_they_fire_on_nobody() {
    // Arrange: hands up; our man 20 m away in the open, both sides with a round ready
    let cfg = shipped_config();
    let (mut inf, mut b, tank) = a_band_with_its_hands_up(&cfg, HERE + Vec2::new(0.0, 20.0));
    for m in inf.squads.iter_mut().flat_map(|q| &mut q.soldiers) {
        m.cool = 0.0;
    }
    let hp = |inf: &Infantry| inf.squads.iter().flat_map(|q| &q.soldiers).map(|m| m.hp).sum::<f32>();
    let before = hp(&inf);

    // Act
    walk(&cfg, &mut inf, &mut b, &tank, 8.0);

    // Assert: not a round either way
    assert_eq!(hp(&inf), before, "nobody is hit");
    assert!(!b.no_quarter && b.bands[0].yielded.is_some(), "the surrender holds");
}

#[test]
fn a_band_taken_pays_scrap_by_the_man_and_more_by_the_specialist() {
    // Arrange
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    let cat = Catalog::from_content(&content);
    let (man, spec) = (cat.r("economy.scrap_surrender").round() as i32, cat.r("economy.scrap_surrender_spec").round() as i32);

    // Act / Assert
    assert!(man > 0 && spec > man, "a specialist is worth more than a man: {man}, {spec}");
    assert_eq!(surrender_scrap(&cat, 4, 0), 4 * man);
    assert_eq!(surrender_scrap(&cat, 4, 1), 3 * man + spec);
    assert_eq!(surrender_scrap(&cat, 0, 0), 0);
}
