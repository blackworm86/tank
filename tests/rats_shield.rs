//! The Rats' pulse shield for the tank (design/ratti-nuove-unita.md §3): a dome over the tank and every friend within
//! `shield_r_m` (15 m) for `shield_s` (10 s), back in 2 minutes. What is fired from outside stops on its skin, guns,
//! rockets, mortars and flames too; a man who walks in fights as ever; from inside one fires out; a round already
//! inside when the dome moves with the tank stays inside. The numbers are the shipped ones.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::{Content, load},
    systems::{
        active::ActiveRules,
        combat::{Battle, ForeignRound, Rules, Target},
        infantry::{Infantry, Side, Soldier, Squad},
        loadout::Catalog,
        pathing::NavGrid,
        shield::Dome,
        tank::{Ground, Tank},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The tank's spot, the dome's middle.
const MID: Vec2 = Vec2::new(100.0, 100.0);

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn shipped() -> (GameConfig, Content) {
    (GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads"), load(&root().join("data")).expect("data/ loads").0)
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// Flat ground 200 m square, 1 m up.
struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

/// The shipped dome over [`MID`], on the ground at 1 m.
fn dome(c: &Content) -> Dome {
    Dome { at: Vec3::new(MID.x, 1.0, MID.y), r: ActiveRules::from_content(c).shield_r }
}

/// One of ours `off` from the tank (squad 0), one raider far off (squad 1), the tank at [`MID`].
fn field(off: Vec2) -> (Infantry, Tank) {
    let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, 100.0);
    let inf = Infantry {
        squads: vec![Squad::new(Side::Player, vec![man(MID + off)]), Squad::new(Side::Raider, vec![man(MID + Vec2::new(60.0, 0.0))])],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let cfg = shipped().0;
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    (tank.pos, tank.speed) = (MID, 0.0);
    (inf, tank)
}

#[test]
fn the_shield_is_found_and_bought_as_the_other_systems_and_reads_its_numbers_from_the_data() {
    // Arrange
    let (_, c) = shipped();

    // Act
    let cat = Catalog::from_content(&c, "light", "c75").expect("the catalog");
    let r = ActiveRules::from_content(&c);

    // Assert: decided by the director, 2026-12-23: 15 m, 10 s, 2 minutes
    let s = cat.system("pulse_shield").expect("the pulse shield in the catalog");
    assert!(s.active && s.cost > 0, "{s:?}");
    assert_eq!(s.cd, 120.0);
    assert_eq!(s.name, "Scudo a impulsi");
    assert!(!s.desc.is_empty() && !s.short.is_empty());
    assert_eq!((r.shield_s, r.shield_r), (10.0, 15.0));
}

#[test]
fn a_round_from_outside_stops_on_the_skin_one_from_inside_flies_out_and_one_already_inside_stays() {
    // Arrange
    let (_, c) = shipped();
    let d = dome(&c);
    let out = Vec3::new(MID.x + 40.0, 2.0, MID.y);
    let near = Vec3::new(MID.x + 5.0, 2.0, MID.y);

    // Act
    let stop = d.entry(out, near);
    let leaving = d.entry(near, out);
    let inside = d.entry(Vec3::new(MID.x + 9.0, 2.0, MID.y), near);
    // a mortar's bomb falling on the tank from high over it
    let bomb = d.entry(Vec3::new(MID.x + 2.0, 30.0, MID.y), Vec3::new(MID.x + 2.0, 3.0, MID.y));

    // Assert
    let p = stop.expect("stopped on its way in");
    assert!((p.distance(d.at) - d.r).abs() < 0.2, "on the skin: {p}");
    assert_eq!(leaving, None, "from inside one fires out");
    assert_eq!(inside, None, "a round already inside stays inside");
    assert!(bomb.is_some_and(|b| b.y > 1.0 + d.r - 0.3), "a mortar's bomb stops over the dome: {bomb:?}");
    assert!(d.inside(Vec3::new(MID.x + 6.0, -2.0, MID.y)), "a man a little below the tank beside it is under the dome");
    assert!(!d.inside(Vec3::new(MID.x + 16.0, 1.5, MID.y)));
}

#[test]
fn a_raiders_round_from_outside_does_not_hurt_one_of_ours_under_the_dome_but_flashes_where_it_stopped() {
    // Arrange
    let (cfg, c) = shipped();
    let r = rules(&cfg);
    let hurt = |with: bool| {
        let (mut inf, tank) = field(Vec2::new(6.0, 0.0));
        let mut b = Battle::new(&cfg.combat, 3);
        b.dome = with.then(|| dome(&c));
        let to = Vec3::new(MID.x + 6.0, 2.0, MID.y);
        b.foreign.push(ForeignRound { from: Vec3::new(MID.x + 50.0, 2.5, MID.y), to, target: Target::Man(0, 0), hit: true, damage: 30.0, sup: 10.0, faction: false });
        b.step(&r, &mut inf, &tank, None, DT);
        (100.0 - inf.squads[0].soldiers[0].hp, b.dome_stops.clone())
    };

    // Act
    let (lost, stops) = hurt(true);
    let (lost_bare, stops_bare) = hurt(false);

    // Assert
    assert_eq!(lost, 0.0, "the dome stopped it");
    assert_eq!(stops.len(), 1, "it flashes where it stopped");
    assert!((stops[0].xz().distance(MID) - 15.0).abs() < 0.5, "on the skin: {:?}", stops[0]);
    assert!(lost_bare > 0.0 && stops_bare.is_empty(), "without the dome the same round hurts: {lost_bare}");
}

#[test]
fn a_raider_who_walked_under_the_dome_fights_as_ever() {
    // Arrange: the raider 4 m from our man, both under the dome
    let (cfg, c) = shipped();
    let r = rules(&cfg);
    let (mut inf, tank) = field(Vec2::new(6.0, 0.0));
    let mut b = Battle::new(&cfg.combat, 3);
    b.dome = Some(dome(&c));

    // Act
    b.foreign.push(ForeignRound { from: Vec3::new(MID.x + 10.0, 2.0, MID.y), to: Vec3::new(MID.x + 6.0, 2.0, MID.y), target: Target::Man(0, 0), hit: true, damage: 30.0, sup: 10.0, faction: false });
    b.step(&r, &mut inf, &tank, None, DT);

    // Assert
    assert!(inf.squads[0].soldiers[0].hp < 100.0, "fired from inside: it hurts");
    assert!(b.dome_stops.is_empty());
}

#[test]
fn a_blast_or_a_flame_from_outside_spares_ours_under_the_dome_and_hurts_who_is_outside_it() {
    // Arrange: a burst 16 m from the tank, 5 m wide: our man at 13 m (inside) and one at 19 m (outside) both in its
    // reach; then a flamer inside the dome
    let (cfg, c) = shipped();
    let (mut inf, _) = field(Vec2::new(13.0, 0.0));
    inf.squads[0].soldiers.push(Soldier::new(0, MID + Vec2::new(19.0, 0.0), 1.0, 0.0, 100.0));
    let mut b = Battle::new(&cfg.combat, 3);
    b.dome = Some(dome(&c));
    let burst = Vec3::new(MID.x + 16.0, 1.9, MID.y);

    // Act
    b.blast_side(&cfg.ai, &mut inf, Side::Player, burst, 5.0, 50.0, burst.xz());
    let (inside, outside) = (inf.squads[0].soldiers[0].hp, inf.squads[0].soldiers[1].hp);
    let chest = Vec3::new(MID.x + 13.0, 1.9, MID.y);
    b.blast_side(&cfg.ai, &mut inf, Side::Player, chest, 0.5, 20.0, MID + Vec2::new(11.0, 0.0));

    // Assert
    assert_eq!(inside, 100.0, "fired from outside: the dome takes it");
    assert!(outside < 100.0, "outside the dome it hurts");
    assert!(inf.squads[0].soldiers[0].hp < 100.0, "a flamer who walked in burns as ever");
}

#[test]
fn a_blast_outside_the_dome_frightens_no_one_under_it_and_suppresses_who_is_outside() {
    // Arrange: the same burst 16 m from the tank, 5 m wide; our man at 13 m (inside), one at 19 m (outside)
    let (cfg, c) = shipped();
    let (mut inf, _) = field(Vec2::new(13.0, 0.0));
    inf.squads[0].soldiers.push(Soldier::new(0, MID + Vec2::new(19.0, 0.0), 1.0, 0.0, 100.0));
    let mut b = Battle::new(&cfg.combat, 3);
    b.dome = Some(dome(&c));
    let burst = Vec3::new(MID.x + 16.0, 1.9, MID.y);

    // Act
    b.blast_side(&cfg.ai, &mut inf, Side::Player, burst, 5.0, 50.0, burst.xz());
    let (inside, outside) = (inf.squads[0].soldiers[0].sup, inf.squads[0].soldiers[1].sup);
    b.dome = None;
    b.blast_side(&cfg.ai, &mut inf, Side::Player, burst, 5.0, 50.0, burst.xz());

    // Assert: no damage, no splinter, no fear under the dome (the coordinator, 2026-12-24); with it down, the fear too
    assert_eq!(inside, 0.0, "under the dome: no suppression");
    assert!(outside > 0.0, "outside it: suppressed");
    assert!(inf.squads[0].soldiers[0].sup > 0.0, "the dome down: the same burst frightens him");
}

#[test]
fn a_round_of_the_horde_in_flight_is_cut_where_it_meets_the_dome_and_only_then() {
    // Arrange
    let (cfg, c) = shipped();
    let mut b = Battle::new(&cfg.combat, 3);
    b.dome = Some(dome(&c));

    // Act: a step of a shell coming in, then one of a shell fired by a raider inside, going out
    let cut = b.dome_cut(Vec3::new(MID.x + 15.5, 2.0, MID.y), Vec3::new(MID.x + 14.5, 2.0, MID.y));
    let free = b.dome_cut(Vec3::new(MID.x + 14.5, 2.0, MID.y), Vec3::new(MID.x + 15.5, 2.0, MID.y));
    b.dome = None;
    let down = b.dome_cut(Vec3::new(MID.x + 15.5, 2.0, MID.y), Vec3::new(MID.x + 14.5, 2.0, MID.y));

    // Assert
    assert!(cut && !free && !down);
    assert_eq!(b.dome_stops.len(), 1);
}
