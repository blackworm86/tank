//! A command that waits for a point on the ground takes the mouse from the guns (the director, 2026-12-28: «cliccando
//! il punto sul terreno dove saltare con il mech, prima parte un colpo dell'arma, poi il mech salta»): between the
//! ability's key, the click that gives or cancels its point and the button let go, the cannon, the coax and the mech's
//! arms are asked nothing, at one, two and six fixed steps a frame; the next click is the gun's again. The mouse's
//! buttons and the keys go through the game's own reading of the controls; without a window.

use std::{path::PathBuf, time::Duration};

use bevy::{
    app::{RunFixedMainLoop, RunFixedMainLoopSystems},
    prelude::*,
    time::TimeUpdateStrategy,
};
use rustline::{
    config::GameConfig,
    content::data,
    core::{GameSeed, RunMode},
    headless_app,
    presentation::{aids, expanded_card, interface::Screen, paint::Paint, point_gate::PointGatePlugin, tank_view},
    systems::{
        PlaySet, PlayerControls,
        active::Actives,
        heavy::Heavy,
        hull::{self, HullPick},
        loadout::{Catalog, Loadout},
        mech::MechArms,
        tank::Tank,
    },
};

/// Fixed steps a frame: at 60 fps, under it, and at 10 fps.
const STEPS: [u32; 3] = [1, 2, 6];
/// Every system that waits for a point (data/base/upgrades.toml `aim`).
const AIMED: [&str; 4] = ["smoke", "jump_jets", "auto_turret", "salvo"];

/// The fixed steps in which a gun was asked to fire: the cannon, the coax or the mech's right arm.
#[derive(Resource, Default)]
struct Asked {
    left: u32,
    right: u32,
}

fn watch(c: Res<PlayerControls>, arms: Option<Res<MechArms>>, mut n: ResMut<Asked>) {
    n.left += u32::from(c.trigger);
    n.right += u32::from(c.coax || arms.is_some_and(|a| a.right));
}

/// The game on `hull` with `weapon` and the one system `system`, `steps` fixed steps a frame, the player's controls
/// read as in the window.
fn play(hull: &str, weapon: &str, system: &str, steps: u32) -> App {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
    let cat = Catalog::from_content(&content, hull, hull::CONFIG_WEAPON).unwrap();
    let mut lo = Loadout::factory(&cat, weapon);
    lo.weapon = weapon.to_string();
    lo.systems = vec![system.to_string()];
    let mut app = headless_app(cfg.clone(), RunMode::Play, GameSeed(7));
    app.insert_resource(HullPick(hull.to_string()))
        .insert_resource(content)
        .insert_resource(cat)
        .insert_resource(lo)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(f64::from(steps) / cfg.sim.fixed_hz)))
        .init_resource::<Paint>()
        .init_resource::<Screen>()
        .init_resource::<Asked>()
        .init_resource::<aids::RadioHold>()
        .init_resource::<expanded_card::Expanded>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_systems(PreUpdate, expanded_card::drive_aim)
        .add_systems(RunFixedMainLoop, tank_view::read_controls.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop))
        .add_plugins(PointGatePlugin)
        .add_systems(FixedUpdate, watch.before(PlaySet::Tank));
    for _ in 0..10 {
        frame(&mut app);
    }
    let at = {
        let mut q = app.world_mut().query::<&Tank>();
        let t = q.iter(app.world()).next().expect("our tank");
        Vec3::new(t.pos.x + t.heading.sin() * 20.0, t.y, t.pos.y + t.heading.cos() * 20.0)
    };
    app.world_mut().resource_mut::<PlayerControls>().mouse = Some(at);
    app
}

/// One frame; then what went down and up in it is no longer new.
fn frame(app: &mut App) {
    app.update();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
}

fn frames(app: &mut App, n: usize) {
    for _ in 0..n {
        frame(app);
    }
}

fn key(app: &mut App, k: KeyCode, down: bool) {
    let mut i = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    if down { i.press(k) } else { i.release(k) }
}

fn button(app: &mut App, b: MouseButton, down: bool) {
    let mut i = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    if down { i.press(b) } else { i.release(b) }
}

/// A key down for a frame, then up.
fn tap(app: &mut App, k: KeyCode) {
    key(app, k, true);
    frame(app);
    key(app, k, false);
    frame(app);
}

/// A button down for three frames, then up for three.
fn click(app: &mut App, b: MouseButton) {
    button(app, b, true);
    frames(app, 3);
    button(app, b, false);
    frames(app, 3);
}

fn asked(app: &App) -> (u32, u32) {
    let n = app.world().resource::<Asked>();
    (n.left, n.right)
}

fn armed(app: &App) -> bool {
    app.world().resource::<Actives>().armed.is_some()
}

/// The guns were not asked yet; the next left and right click ask the cannon and the coax, or the mech's arms.
fn silent_then_loud(app: &mut App, what: &str) {
    assert_eq!(asked(app), (0, 0), "{what}: the guns kept still");
    click(app, MouseButton::Left);
    assert!(asked(app).0 > 0, "{what}: the cannon fires at the next click");
    click(app, MouseButton::Right);
    assert!(asked(app).1 > 0, "{what}: the right button is the gun's again");
}

#[test]
fn the_click_that_gives_the_point_is_never_a_shot() {
    for hull in ["mbt", "mech"] {
        for id in AIMED.iter().filter(|id| hull == "mech" || **id != "jump_jets") {
            for steps in STEPS {
                let what = format!("{hull} {id} at {steps} steps a frame");
                let mut app = play(hull, "c75", id, steps);
                tap(&mut app, KeyCode::Digit1);
                assert!(armed(&app), "{what}: it waits for its point");
                if *id == "salvo" {
                    // its points are laid with Shift, and it goes when Shift is let go: here with the button still down
                    key(&mut app, KeyCode::ShiftLeft, true);
                    button(&mut app, MouseButton::Left, true);
                    frames(&mut app, 2);
                    key(&mut app, KeyCode::ShiftLeft, false);
                    frames(&mut app, 2);
                    button(&mut app, MouseButton::Left, false);
                    frames(&mut app, 2);
                } else {
                    click(&mut app, MouseButton::Left);
                }
                assert!(!armed(&app), "{what}: the point is given");
                silent_then_loud(&mut app, &what);
            }
        }
    }
}

#[test]
fn a_click_as_soon_as_the_key_is_never_a_shot() {
    for steps in STEPS {
        let mut app = play("mech", "c75", "jump_jets", steps);
        // the key and the button in the same frame
        key(&mut app, KeyCode::Digit1, true);
        button(&mut app, MouseButton::Left, true);
        frames(&mut app, 3);
        button(&mut app, MouseButton::Left, false);
        key(&mut app, KeyCode::Digit1, false);
        frames(&mut app, 2);
        assert!(armed(&app), "the click came before the jump waited: it still waits");
        assert_eq!(asked(&app), (0, 0), "at {steps} steps a frame");
    }
}

#[test]
fn calling_an_ability_off_is_never_a_shot() {
    for hull in ["mbt", "mech"] {
        for id in AIMED.iter().filter(|id| **id != "salvo" && (hull == "mech" || **id != "jump_jets")) {
            for steps in STEPS {
                let what = format!("{hull} {id} called off at {steps} steps a frame");
                let mut app = play(hull, "c75", id, steps);
                tap(&mut app, KeyCode::Digit1);
                assert!(armed(&app), "{what}");
                click(&mut app, MouseButton::Right);
                assert!(!armed(&app), "{what}: called off");
                // and by its key again, the left button down over it
                tap(&mut app, KeyCode::Digit1);
                silent_by_key(&mut app, &what);
                silent_then_loud(&mut app, &what);
            }
        }
    }
}

/// The ability armed, called off with its key while the right button is down: nothing asked till the button is up.
fn silent_by_key(app: &mut App, what: &str) {
    assert!(armed(app), "{what}: armed again");
    // the point is on the interface's side: a click there gives nothing and is not a shot either
    let mouse = app.world_mut().resource_mut::<PlayerControls>().mouse.take();
    button(app, MouseButton::Left, true);
    frames(app, 2);
    tap(app, KeyCode::Digit1);
    frames(app, 2);
    assert!(!armed(app), "{what}: its key calls it off");
    button(app, MouseButton::Left, false);
    frames(app, 2);
    app.world_mut().resource_mut::<PlayerControls>().mouse = mouse;
}

#[test]
fn a_soldiers_power_waiting_for_its_point_takes_the_click() {
    for hull in ["mbt", "mech"] {
        for steps in STEPS {
            for b in [MouseButton::Left, MouseButton::Right] {
                let what = format!("{hull}, a power, {b:?} at {steps} steps a frame");
                let mut app = play(hull, "c75", "smoke", steps);
                app.world_mut().resource_mut::<expanded_card::Expanded>().aim =
                    Some(expanded_card::Aim { man: (0, 0), power: "granata".into(), order: "storm_nades".into() });
                frame(&mut app);
                // a left click where there is no ground gives nothing, and is not a shot either
                let mouse = app.world_mut().resource_mut::<PlayerControls>().mouse.take();
                click(&mut app, MouseButton::Left);
                assert!(app.world().resource::<expanded_card::Expanded>().aim.is_some(), "{what}: it still waits");
                app.world_mut().resource_mut::<PlayerControls>().mouse = mouse;
                click(&mut app, b);
                assert!(app.world().resource::<expanded_card::Expanded>().aim.is_none(), "{what}: given or called off");
                silent_then_loud(&mut app, &what);
            }
        }
    }
}

#[test]
fn a_salvo_marked_with_shift_leaves_no_shot_when_shift_goes_up_first() {
    for hull in ["mbt", "mech"] {
        for steps in STEPS {
            let what = format!("{hull}, the salvo's marks at {steps} steps a frame");
            let mut app = play(hull, "mlrs", "smoke", steps);
            assert_eq!(app.world().resource::<Heavy>().kind, Some("salvo"), "{what}: the salvo is mounted");
            for b in [MouseButton::Left, MouseButton::Right] {
                key(&mut app, KeyCode::ShiftLeft, true);
                button(&mut app, b, true);
                frames(&mut app, 2);
                key(&mut app, KeyCode::ShiftLeft, false);
                frames(&mut app, 2);
                button(&mut app, b, false);
                frames(&mut app, 2);
            }
            silent_then_loud(&mut app, &what);
        }
    }
}

#[test]
fn a_rail_gun_charging_when_an_ability_is_picked_lays_no_slug() {
    for hull in ["mbt", "mech"] {
        for steps in STEPS {
            let mut app = play(hull, "railgun", "smoke", steps);
            button(&mut app, MouseButton::Left, true);
            frames(&mut app, (120 / steps) as usize);
            assert!(app.world().resource::<Heavy>().charge > 0.3, "{hull}: it charges");
            tap(&mut app, KeyCode::Digit1);
            assert!(armed(&app), "{hull}: the smoke waits");
            frames(&mut app, 3);
            let h = app.world().resource::<Heavy>();
            let slug = h.beams.iter().any(|b| b.rod.is_some() && b.a.distance(b.b) > 4.0);
            assert!(!slug && h.charge == 0.0, "{hull} at {steps} steps a frame: the charge is lost, not fired");
        }
    }
}

#[test]
fn an_orders_click_held_past_the_radio_or_the_pause_is_not_a_shot() {
    for steps in STEPS {
        let mut app = play("mbt", "c75", "smoke", steps);
        // the radio (F): the guns are still already; the order's click outlives it
        app.world_mut().resource_mut::<aids::RadioHold>().on = true;
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        button(&mut app, MouseButton::Right, true);
        frames(&mut app, 2);
        app.world_mut().resource_mut::<aids::RadioHold>().on = false;
        app.world_mut().resource_mut::<Time<Virtual>>().unpause();
        frames(&mut app, 3);
        button(&mut app, MouseButton::Right, false);
        frames(&mut app, 2);
        silent_then_loud(&mut app, "an order's click");
    }
}
