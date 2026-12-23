//! The fog holds for the local factions too (design/fazioni.md §4.4 rule 5: «una fazione si vede solo quando uno dei
//! nostri la vede»): their men and vehicles lend us no eyes, and are shown only while one of ours sees them; what we
//! have seen of the ground stays known, and the Merchants' open market is marked on the minimap wherever it is. The
//! shipped sights, on flat ground.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::caravan::{self, Caravan, MERCHANTS, Phase, TRAILER, TRUCK},
    config::GameConfig,
    content::data::{Content, load},
    presentation::{
        interface::{SeenVehs, fog_cfg, fog_eyes, hide_unseen_vehicles, seen_men},
        minimap::MiniMark,
        transport_view::TransportModel,
    },
    systems::{
        combat::{Rules, field_eyes},
        fog::Fog,
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::{Ground, Tank},
        transport::Transports,
    },
};

/// The tank and our man; a settlement's man beside them, and another at the settlement, out of everybody's sight.
const OURS: Vec2 = Vec2::new(20.0, 20.0);
const NEAR: Vec2 = Vec2::new(26.0, 20.0);
const FAR: Vec2 = Vec2::new(180.0, 180.0);

/// Flat ground 200 m square.
struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
}

/// Our squad (0) at [`OURS`]; the Merchants' friendly men (1), one at [`NEAR`] and one at [`FAR`]; the tank by ours.
fn field(cfg: &GameConfig) -> (Infantry, Tank) {
    let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, cfg.infantry.hp);
    let mut theirs = Squad::new(Side::Player, vec![man(NEAR), man(FAR)]);
    (theirs.faction, theirs.ward, theirs.ally) = (Some(MERCHANTS.into()), true, true);
    let inf = Infantry { squads: vec![Squad::new(Side::Player, vec![man(OURS)]), theirs], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = OURS;
    (inf, tank)
}

/// The Merchants' road-train: its tractor at `truck`, its trailer at `trailer`.
fn road_train(cfg: &GameConfig, content: &Content, truck: Vec2, trailer: Vec2) -> (Transports, u32, u32) {
    let mut tr = Transports::default();
    tr.read(content, &cfg.infantry.ride);
    let mut put = |id: &str, at: Vec2| {
        let k = tr.defs.iter().position(|d| d.id == id).expect("a kind of the Merchants'");
        let id = tr.place(k, usize::MAX, at, 0.0, 1.0);
        tr.list.last_mut().expect("just placed").faction = Some(MERCHANTS.into());
        id
    };
    let (a, b) = (put(TRUCK, truck), put(TRAILER, trailer));
    (tr, a, b)
}

#[test]
fn a_factions_men_lend_us_no_eyes() {
    // Arrange: every man in the tank's radio (no tank for the fog's list: all are heard)
    let (cfg, content) = shipped();
    let fc = fog_cfg(&content, None, None);
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let (mut inf, tank) = field(&cfg);
    let whose = |inf: &Infantry| {
        let squads = |e: Vec<rustline::systems::fog::Eye>| e.iter().filter_map(|e| e.by).map(|(s, _)| s).collect::<Vec<_>>();
        (squads(fog_eyes(&cfg, &fc, inf, None, &[])), squads(field_eyes(&r, inf, &tank, true)))
    };

    // Act, assert: our man alone, in the fog and in the fight; the same two men of ours would both see
    assert_eq!(whose(&inf), (vec![0], vec![0]));
    inf.squads[1].faction = None;
    assert_eq!(whose(&inf), (vec![0, 1, 1], vec![0, 1, 1]));
}

#[test]
fn a_factions_man_is_shown_only_while_one_of_ours_sees_him() {
    let (cfg, content) = shipped();
    let (inf, mut tank) = field(&cfg);
    let fog = Fog::new(200.0);
    let seen = |tank: &Tank, fog: Option<&Fog>| {
        let mut out = Vec::new();
        seen_men(&cfg, Some(&content), None, None, &inf, fog, Some(tank), &mut out);
        out
    };

    // Act, assert: the one near us, not the one at his settlement; the tank there, both (our man near the other)
    assert_eq!(seen(&tank, Some(&fog)), vec![vec![true], vec![true, false]]);
    tank.pos = FAR - Vec2::new(12.0, 0.0);
    assert!(seen(&tank, Some(&fog))[1][1]);
    // with no fog everybody is shown
    tank.pos = OURS;
    assert_eq!(seen(&tank, None), vec![vec![true], vec![true, true]]);
}

#[test]
fn a_settlement_once_seen_stays_known_though_its_men_go_out_of_sight() {
    // Arrange: the tank by the settlement, a look; then back with ours, another
    let (cfg, content) = shipped();
    let fc = fog_cfg(&content, None, None);
    let (inf, mut tank) = field(&cfg);
    let mut fog = Fog::new(200.0);
    let look = |fog: &mut Fog, tank: &Tank| fog.look(&fog_eyes(&cfg, &fc, &inf, Some(tank), &[]), true);
    look(&mut fog, &tank);
    assert!(!fog.explored(FAR), "its own men do not show us the settlement");

    // Act
    tank.pos = FAR - Vec2::new(12.0, 0.0);
    look(&mut fog, &tank);
    assert!(fog.seen_at(FAR));
    tank.pos = OURS;
    look(&mut fog, &tank);

    // Assert: known, not in sight; so on the minimap and in the fog's picture as any ground once seen
    assert!(fog.explored(FAR) && !fog.seen_at(FAR));
}

#[test]
fn the_road_train_is_drawn_and_marked_only_while_seen_its_wreck_where_we_have_been() {
    // Arrange: the tractor near us, the trailer far (each asked on its own), a jeep of ours far
    let (cfg, content) = shipped();
    let (inf, tank) = field(&cfg);
    let (mut tr, truck, trailer) = road_train(&cfg, &content, NEAR, FAR);
    let jeep = tr.place(0, 0, FAR + Vec2::new(8.0, 0.0), 0.0, 1.0);
    let mut fog = Fog::new(200.0);
    let fc = fog_cfg(&content, None, None);
    fog.look(&fog_eyes(&cfg, &fc, &inf, Some(&tank), &[]), true);
    let mut app = App::new();
    app.insert_resource(cfg).insert_resource(content).insert_resource(inf).insert_resource(fog).insert_resource(tr).init_resource::<SeenVehs>().add_systems(Update, hide_unseen_vehicles);
    app.world_mut().spawn(tank);
    let model = |app: &mut App, id: u32| {
        app.world_mut().spawn((TransportModel { id, turret: Entity::PLACEHOLDER, tyres: Vec::new(), rolled: 0.0, last: Vec2::ZERO, charred: false, key: String::new(), tongue: None }, Visibility::Inherited)).id()
    };
    let drawn = [truck, trailer, jeep].map(|id| model(&mut app, id));
    let hidden = |app: &App| drawn.map(|e| *app.world().get::<Visibility>(e).expect("a model") == Visibility::Hidden);

    // Act, assert: the trailer alone is hidden; its dot is not on the minimap
    app.update();
    assert_eq!(hidden(&app), [false, true, false]);
    let c = Caravan { truck, trailer, way: vec![OURS, FAR], i: 1, stop: 1, phase: Phase::Going, ..Default::default() };
    let marks = |app: &App, c: &Caravan| caravan::marks(c, app.world().resource::<Transports>(), app.world().get_resource::<SeenVehs>(), Color::WHITE);
    let dots = |v: &[MiniMark]| v.iter().filter_map(|m| if let MiniMark::Dot { at, .. } = m { Some(*at) } else { None }).collect::<Vec<_>>();
    assert_eq!(dots(&marks(&app, &c)), vec![NEAR]);

    // Act, assert: both destroyed, the wreck where we have never been is still hidden
    for t in app.world_mut().resource_mut::<Transports>().list.iter_mut().filter(|t| t.d.id != jeep) {
        t.hit.hp = 0.0;
    }
    app.update();
    let s = app.world().resource::<SeenVehs>();
    assert!(s.theirs.contains(&truck) && !s.theirs.contains(&trailer));
}

#[test]
fn the_open_market_is_marked_wherever_it_is_and_only_while_open() {
    // Arrange: the road-train at its stop, far from everybody of ours
    let (cfg, content) = shipped();
    let (tr, truck, trailer) = road_train(&cfg, &content, FAR, FAR - Vec2::new(0.0, 7.0));
    let unseen = SeenVehs { fog: true, ..Default::default() };
    let at = |phase: Phase| {
        let c = Caravan { truck, trailer, way: vec![OURS, FAR], i: 1, stop: 1, phase, ..Default::default() };
        caravan::marks(&c, &tr, Some(&unseen), Color::WHITE)
    };

    // Act, assert
    assert!(matches!(at(Phase::Market(150.0))[..], [MiniMark::Far { at, .. }] if at == FAR), "told on the radio: its place alone");
    for p in [Phase::Waiting, Phase::Going, Phase::Leaving, Phase::Gone, Phase::Lost] {
        assert!(at(p).is_empty(), "{p:?}");
    }
}
