//! The sandbox (src/systems/sandbox.rs, the director 2026-12-10): its keys on a real app, on the test map. F5 lets
//! the still enemies act, F7 puts the tank back whole at its start, F8 changes its hull with the tank put back.

use std::path::PathBuf;

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    config::GameConfig,
    content::data::{Content, load},
    presentation::interface::UiState,
    systems::{
        StartPos,
        combat::{Battle, Rules},
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::Ground,
        hull::HullPick,
        sandbox::{Sandbox, SandboxPlugin, enemies_act},
        tank::Tank,
    },
    world::generate_map,
};

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
}

/// An app with the sandbox on the test map, the light hull's tank at its start, hurt, 30 m from where it began.
fn sandbox_app() -> (App, Vec2) {
    let (cfg, content) = shipped();
    let map = generate_map(&cfg, 1955).expect("the test map generates");
    let side = map.side_m();
    let start = Vec2::from(cfg.tank.spawn_at) * side;
    let tank = Tank::spawn_near(&cfg.tank, &map, start, cfg.tank.spawn_heading_deg.to_radians()).expect("the tank at its start");
    let start = tank.pos;
    let mut moved = tank.clone();
    moved.pos += Vec2::new(0.0, 30.0);
    let mut b = Battle::new(&cfg.combat, 7);
    b.tank_hp = 10.0;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(SandboxPlugin)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<UiState>()
        .insert_resource(Sandbox::new(cfg.clone()))
        .insert_resource(HullPick("light".into()))
        .insert_resource(StartPos(start))
        .insert_resource(b)
        .insert_resource(map)
        .insert_resource(content)
        .insert_resource(cfg);
    app.world_mut().spawn(moved);
    app.update();
    (app, start)
}

fn press(app: &mut App, k: KeyCode) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.clear();
    keys.release_all();
    keys.press(k);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
}

fn tanks(app: &mut App) -> Vec<Tank> {
    app.world_mut().run_system_once(|q: Query<&Tank>| q.iter().cloned().collect::<Vec<_>>()).expect("the query runs")
}

#[test]
fn the_sandbox_frees_the_workshop_and_holds_the_enemies_till_f5() {
    let (mut app, _) = sandbox_app();
    assert!(app.world().resource::<UiState>().sandbox, "the workshop free");
    let act = |app: &mut App| app.world_mut().run_system_once(enemies_act).expect("the condition runs");
    assert!(!act(&mut app), "still at the start");
    press(&mut app, KeyCode::F5);
    assert!(act(&mut app), "F5: they act");
    press(&mut app, KeyCode::F5);
    assert!(!act(&mut app), "F5 again: still");
}

#[test]
fn f7_puts_the_tank_back_whole_at_its_start_and_f8_changes_the_hull() {
    // Arrange
    let (mut app, start) = sandbox_app();
    assert!(tanks(&mut app)[0].pos.distance(start) > 20.0, "the tank away from its start");
    // Act: F7
    press(&mut app, KeyCode::F7);
    // Assert: one tank, at its start, whole
    let t = tanks(&mut app);
    assert_eq!(t.len(), 1, "one tank, never two");
    assert!(t[0].pos.distance(start) < 3.0, "back at its start: {}", t[0].pos);
    let b = app.world().resource::<Battle>();
    assert_eq!(b.tank_hp, b.tank_max, "whole");
    // Act: F8, light -> battle tank
    press(&mut app, KeyCode::F8);
    // Assert: the hull, its plates, one tank
    assert_eq!(app.world().resource::<HullPick>().0, "mbt");
    assert_eq!(app.world().resource::<GameConfig>().combat.own_mm, [160.0, 90.0, 40.0], "the battle tank's plates");
    assert_eq!(tanks(&mut app).len(), 1);
    // F8 on through the Rats' three hulls (design/ratti-nuove-unita.md §1), then round to the light hull
    for id in ["mech", "hovertank", "carro_modulare"] {
        press(&mut app, KeyCode::F8);
        assert_eq!(app.world().resource::<HullPick>().0, id);
        assert_eq!(tanks(&mut app).len(), 1, "{id}: one tank");
    }
    press(&mut app, KeyCode::F8);
    assert_eq!(app.world().resource::<HullPick>().0, "apc");
    press(&mut app, KeyCode::F8);
    assert_eq!(app.world().resource::<HullPick>().0, "light");
    assert_eq!(app.world().resource::<GameConfig>().combat.own_mm, [60.0, 30.0, 20.0]);
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

/// Four seconds of a raider rifleman 15 m from our tank, facing it (he fires only on what his band's counter has seen,
/// design/percezione-informazione.md §3), held still or not: the shots fired.
fn raider_shots(still: bool) -> u32 {
    let (cfg, _) = shipped();
    let role = cfg.role.iter().position(|r| r.id == "r_rifle").expect("r_rifle");
    let mut inf = Infantry {
        squads: vec![Squad::new(Side::Player, Vec::new()), Squad::new(Side::Raider, vec![Soldier::new(role, Vec2::new(100.0, 115.0), 1.0, std::f32::consts::PI, cfg.enemy.hp)])],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, 1, 1, vec![Vec2::new(100.0, 115.0)]);
    b.raiders_still = still;
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = Vec2::new(100.0, 100.0);
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    for _ in 0..240 {
        b.step(&r, &mut inf, &tank, None, 1.0 / 60.0);
    }
    b.shots
}

#[test]
fn still_raiders_hold_their_fire_and_acting_ones_fire_at_the_tank() {
    assert_eq!(raider_shots(true), 0, "still: not a shot");
    assert!(raider_shots(false) > 0, "acting: he fires at the tank 15 m off");
}

#[test]
fn the_panel_adds_squads_up_to_four_changes_trades_and_sends_men_and_squads_away() {
    use rustline::systems::sandbox::{MAX_SQUADS, SquadEdit, edit_squads};
    // Arrange: the test map, our first squad by the tank
    let (cfg, _) = shipped();
    let map = generate_map(&cfg, 1955).expect("the test map generates");
    let at = Vec2::from(cfg.tank.spawn_at) * map.side_m();
    let mut inf = Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, at, 0.0).expect("our first squad");
    let ed = |inf: &mut Infantry, e| edit_squads(inf, &cfg, &map, e, at, 0.0);
    // Act, assert: new squads up to the limit, then a refusal
    while inf.ours().len() < MAX_SQUADS {
        ed(&mut inf, SquadEdit::NewSquad).expect("a new squad");
    }
    assert!(ed(&mut inf, SquadEdit::NewSquad).is_err(), "never a fifth");
    let s = *inf.ours().last().unwrap();
    assert_eq!(inf.squads[s].soldiers.len(), 4);
    // a click on a man: rifleman -> machine gunner, whole
    let role = |inf: &Infantry| cfg.role[inf.squads[s].soldiers[0].role].id.clone();
    assert_eq!(role(&inf), "rifle");
    ed(&mut inf, SquadEdit::Trade(s, 0)).unwrap();
    assert_eq!(role(&inf), "mg");
    // a man less, a man more, never past four
    ed(&mut inf, SquadEdit::DropMan(s)).unwrap();
    assert_eq!(inf.squads[s].soldiers.len(), 3);
    ed(&mut inf, SquadEdit::AddMan(s)).unwrap();
    assert!(ed(&mut inf, SquadEdit::AddMan(s)).is_err());
    // the squad sent away: emptied in its place, no longer ours
    let n = inf.squads.len();
    ed(&mut inf, SquadEdit::Remove(s)).unwrap();
    assert_eq!((inf.squads.len(), inf.ours().len()), (n, MAX_SQUADS - 1));
}
