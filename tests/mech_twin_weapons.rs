//! The mech's right arm's rounds and two weapons alike (the director, 2026-12-28: «non è possibile selezionare il tipo di
//! proiettile per l'arma comandata dal tasto destro … con maiusc+tab, oppure cliccando»; «non è possibile installare due
//! armi principali dello stesso tipo sul Mech»; design/ratti-nuove-unita.md §1.1): Tab and the upper boxes are the left
//! arm's, Shift+Tab and the lower ones the right's, in the tactical pause too; the round fired is the one chosen; two
//! alike keep each its own reload, heat, charge, wire and choice. Without a window, the shipped data, a fixed step at
//! each frame.

use std::{path::PathBuf, time::Duration};

use bevy::{ecs::system::RunSystemOnce, prelude::*, time::TimeUpdateStrategy};
use rustline::{
    config::GameConfig,
    content::data,
    core::{GameSeed, RunMode},
    headless_app,
    presentation::{
        hud,
        interface::{Floats, RadioLog},
        paint::Paint,
        squad_view::CommandView,
        tank_view,
        ui_layout::UiLayout,
        v01,
    },
    systems::{
        PlayerControls,
        gunnery::{Gun, LineOfFire, Shell, Sight},
        heavy::{Heavy, HeavyRound},
        hull::{self, HullPick},
        loadout::{Catalog, Loadout, scale_ammo},
        mech::{ArmShell, MechArms},
        tank::Tank,
    },
};

fn shipped() -> (GameConfig, data::Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
    (cfg, content)
}

/// The game on hull `hull` with `weapon` in use and `extra` carried, some frames run so the map and the numbers are in.
fn play(hull: &str, weapon: &str, extra: &[&str]) -> App {
    let (cfg, content) = shipped();
    let cat = Catalog::from_content(&content, hull, hull::CONFIG_WEAPON).unwrap();
    let mut lo = Loadout::factory(&cat, weapon);
    lo.weapon = weapon.to_string();
    lo.extra = extra.iter().map(|w| w.to_string()).collect();
    let mut app = headless_app(cfg.clone(), RunMode::Play, GameSeed(7));
    app.insert_resource(HullPick(hull.to_string()));
    app.insert_resource(content);
    app.insert_resource(cat);
    app.insert_resource(lo);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / cfg.sim.fixed_hz)));
    for _ in 0..10 {
        app.update();
    }
    app
}

/// One frame with the left and the right button held or not, the mouse `ahead` metres before the turret.
fn frame(app: &mut App, left: bool, right: bool, ahead: f32) {
    let t = app.world_mut().query::<&Tank>().iter(app.world()).next().expect("our tank").clone();
    let mut c = app.world_mut().resource_mut::<PlayerControls>();
    (c.trigger, c.coax) = (left, right);
    c.mouse = Some(Vec3::new(t.pos.x + t.turret_yaw.sin() * ahead, t.vy, t.pos.y + t.turret_yaw.cos() * ahead));
    app.update();
}

fn hold(app: &mut App, left: bool, right: bool, n: usize) {
    for _ in 0..n {
        frame(app, left, right, 30.0);
    }
}

/// The left arm's gun (the tank's own) and the right arm's.
fn guns(app: &mut App) -> (Gun, Gun) {
    let l = app.world_mut().query::<&Gun>().iter(app.world()).next().expect("our gun").clone();
    (l, app.world().resource::<MechArms>().gun.clone().expect("the right arm's gun"))
}

/// The kinds loaded: the left arm's and the right arm's.
fn loaded(app: &mut App) -> (usize, usize) {
    let (l, r) = guns(app);
    (l.loaded, r.loaded)
}

/// `n` presses of Tab for the left arm, or of Shift+Tab for the right one, taken in one frame.
fn tab(app: &mut App, right: bool, n: u32) {
    let mut c = app.world_mut().resource_mut::<PlayerControls>();
    if right {
        c.cycles_right += n;
    } else {
        c.cycles += n;
    }
    app.update();
}

#[test]
fn shift_tab_is_read_for_the_right_arm_and_tab_for_the_left() {
    // Arrange
    let mut app = play("mech", "c75", &["c75"]);
    app.init_resource::<Paint>();
    app.init_resource::<ButtonInput<MouseButton>>();
    let press = |app: &mut App, shift: bool| {
        let mut k = ButtonInput::<KeyCode>::default();
        if shift {
            k.press(KeyCode::ShiftLeft);
        }
        k.press(KeyCode::Tab);
        app.insert_resource(k);
        app.world_mut().run_system_once(tank_view::read_controls).expect("the controls are read");
        let mut c = app.world_mut().resource_mut::<PlayerControls>();
        (std::mem::take(&mut c.cycles), std::mem::take(&mut c.cycles_right))
    };
    // Act / Assert
    assert_eq!(press(&mut app, false), (1, 0), "Tab: the left arm's");
    assert_eq!(press(&mut app, true), (0, 1), "Shift+Tab: the right arm's, the left untouched");
}

#[test]
fn each_arm_chooses_its_own_round_by_key_and_by_box_in_the_tactical_pause_too() {
    // Arrange: the same gun on both arms
    let mut app = play("mech", "c105", &["c105"]);
    let before = loaded(&mut app);
    // Act: Shift+Tab
    tab(&mut app, true, 1);
    // Assert
    let one = loaded(&mut app);
    assert_eq!(one.0, before.0, "the left arm keeps its round");
    assert_ne!(one.1, before.1, "the right arm takes the next");
    // Act: Tab
    tab(&mut app, false, 1);
    let two = loaded(&mut app);
    assert_eq!(two.1, one.1, "the right arm keeps its round");
    assert_ne!(two.0, one.0, "the left arm takes the next");
    // Act: the tactical pause (the fixed step stands still), a box of the lower row clicked, then Shift+Tab
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    app.world_mut().resource_mut::<PlayerControls>().pick_right = Some(0);
    app.update();
    assert_eq!(loaded(&mut app), (two.0, 0), "the box's kind at once, on the right arm alone");
    tab(&mut app, true, 1);
    let three = loaded(&mut app);
    assert!(three.0 == two.0 && three.1 != 0, "the key works in the pause: {three:?}");
}

#[test]
fn on_a_hull_without_arms_shift_tab_is_still_tab() {
    // Arrange
    let mut app = play("mbt", "c75", &[]);
    let kind = |app: &mut App| app.world_mut().query::<&Gun>().iter(app.world()).next().unwrap().loaded;
    let before = kind(&mut app);
    // Act
    tab(&mut app, true, 1);
    // Assert
    assert_ne!(kind(&mut app), before);
}

/// Every kind the 105 loads, chosen for the right arm by key and by box, is the kind that leaves it, with the right
/// arm's weapon's damage; the left arm's, a 75, stays on its own.
#[test]
fn the_round_the_right_arm_fires_is_the_one_chosen() {
    // Arrange
    let mut app = play("mech", "c75", &["c105"]);
    let g = guns(&mut app).1;
    let kinds: Vec<usize> = (0..g.ammo.len()).filter(|&i| g.ammo[i] > 0).collect();
    assert!(kinds.len() >= 3, "the 105 loads several kinds: {kinds:?}");
    let left = loaded(&mut app).0;
    for by_key in [true, false] {
        for &k in &kinds {
            // Act: the kind chosen, the reload waited, one round
            for _ in 0..kinds.len() {
                if loaded(&mut app).1 == k {
                    break;
                }
                if by_key {
                    tab(&mut app, true, 1);
                } else {
                    app.world_mut().resource_mut::<PlayerControls>().pick_right = Some(k);
                    app.update();
                }
            }
            let mut fired = None;
            for _ in 0..900 {
                frame(&mut app, false, true, 60.0);
                fired = app.world_mut().query_filtered::<&Shell, With<ArmShell>>().iter(app.world()).next().cloned();
                if fired.is_some() {
                    break;
                }
            }
            // Assert
            let s = fired.unwrap_or_else(|| panic!("kind {k}: the right arm never fired"));
            assert_eq!(s.kind, k, "chosen {k}, fired {} (by key {by_key})", s.kind);
            assert_eq!(loaded(&mut app).0, left, "the left arm's round is not moved");
            for _ in 0..400 {
                hold(&mut app, false, false, 1);
                if app.world_mut().query_filtered::<(), With<ArmShell>>().iter(app.world()).next().is_none() {
                    break;
                }
            }
        }
    }
    let (r, l) = (app.world().resource::<MechArms>().cfg.clone().unwrap().gun.damage, app.world().resource::<GameConfig>().gun.damage);
    assert!(r > l, "the right arm strikes with the 105's damage {r}, not the 75's {l}");
}

#[test]
fn the_right_arms_choice_outlives_a_change_of_weapon_and_starts_again_with_the_sector() {
    // Arrange: the third kind on the right arm
    let mut app = play("mech", "c75", &["c105"]);
    tab(&mut app, true, 2);
    let k = loaded(&mut app).1;
    assert_ne!(k, 0);
    // Act: another weapon on the left arm
    app.world_mut().resource_mut::<Loadout>().weapon = "c105".into();
    hold(&mut app, false, false, 3);
    assert_eq!(loaded(&mut app).1, k, "a change on the left arm leaves the right's round");
    // Act: another gun on the right arm that loads that kind too
    app.world_mut().resource_mut::<Loadout>().extra = vec!["c75".into()];
    hold(&mut app, false, false, 3);
    assert_eq!(loaded(&mut app).1, k, "kept by the arm, as the left's");
    // Act: a new sector (the tank set down again)
    let (e, t) = app.world_mut().query::<(Entity, &Tank)>().iter(app.world()).next().map(|(e, t)| (e, t.clone())).unwrap();
    app.world_mut().entity_mut(e).remove::<Tank>();
    app.world_mut().entity_mut(e).insert(t);
    hold(&mut app, false, false, 2);
    // Assert: the first kind, as a new gun's (systems/mod.rs `spawn_tank`)
    assert_eq!(loaded(&mut app).1, 0);
}

#[test]
fn two_gas_cannons_switch_gas_and_smoke_each_with_its_own_key() {
    // Arrange
    let mut app = play("mech", "gas", &["gas"]);
    hold(&mut app, false, false, 2);
    let gas = |app: &App| (app.world().resource::<Heavy>().gas_on, app.world().resource::<MechArms>().heavy.gas_on);
    let (l, r) = gas(&app);
    // Act / Assert
    tab(&mut app, true, 1);
    assert_eq!(gas(&app), (l, !r), "Shift+Tab: the right arm's alone");
    tab(&mut app, false, 1);
    assert_eq!(gas(&app), (!l, !r), "Tab: the left arm's alone");
}

#[test]
fn two_guns_alike_reload_each_on_its_own() {
    // Arrange: the factory gun on both (without a window nothing writes another gun's numbers for the left arm)
    let mut app = play("mech", "c75", &["c75"]);
    // Act: the right button alone until it fires
    for _ in 0..300 {
        hold(&mut app, false, true, 1);
        if guns(&mut app).1.reload > 0.0 {
            break;
        }
    }
    // Assert
    let (l, r) = guns(&mut app);
    assert!(l.reload == 0.0 && r.reload > 0.0, "the right arm reloads, the left stays loaded: {} {}", l.reload, r.reload);
    // Act: the left button now
    hold(&mut app, true, false, 3);
    let (l, r2) = guns(&mut app);
    assert!(l.reload > r2.reload && r2.reload < r.reload, "the left has just fired, the right goes on with its own: {} {}", l.reload, r2.reload);
}

#[test]
fn two_rail_guns_and_two_lasers_charge_and_heat_each_on_its_own() {
    // Arrange / Act: two rail guns, the right button
    let mut app = play("mech", "railgun", &["railgun"]);
    hold(&mut app, false, true, 20);
    // Assert
    let (l, r) = (app.world().resource::<Heavy>().charge, app.world().resource::<MechArms>().heavy.charge);
    assert!(l == 0.0 && r > 0.0, "the right rail gun alone charges: {l} {r}");
    hold(&mut app, true, true, 5);
    let (l, r2) = (app.world().resource::<Heavy>().charge, app.world().resource::<MechArms>().heavy.charge);
    assert!(l > 0.0 && l < r2 && r2 > r, "together, each from where it was: {l} {r2}");
    // two lasers
    let mut app = play("mech", "laser", &["laser"]);
    hold(&mut app, false, true, 20);
    let (l, r) = (app.world().resource::<Heavy>().heat, app.world().resource::<MechArms>().heavy.heat);
    assert!(l == 0.0 && r > 0.0, "the right laser alone heats: {l} {r}");
}

/// Two howitzers: the right arm's is laid over what stands between, as the left's, not along a straight line.
#[test]
fn two_howitzers_are_both_laid_on_a_lob() {
    // Arrange / Act
    let mut app = play("mech", "howitzer", &["howitzer"]);
    hold(&mut app, false, false, 5);
    // Assert: each line of fire rises well over the turret on its way
    let top = |l: &LineOfFire| l.pts.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let t = app.world_mut().query::<&Tank>().iter(app.world()).next().unwrap().clone();
    let left = top(&app.world_mut().query_filtered::<&Sight, With<Tank>>().iter(app.world()).next().unwrap().line);
    let right = top(&app.world().resource::<MechArms>().sight.line);
    assert!(left > t.vy + 6.0 && right > t.vy + 6.0, "over the ground at {}: left {left}, right {right}", t.vy);
}

/// The wire-guided missiles in the air.
fn missiles(app: &mut App) -> usize {
    app.world_mut().query::<&HeavyRound>().iter(app.world()).filter(|r| r.wire).count()
}

/// Two wire-guided launchers: a missile of one arm never holds the other's back, and each arm fires again once its own
/// has gone (the right arm used to fire one and no more: only the left's wire was ever let go).
#[test]
fn two_wire_guided_launchers_fire_each_its_own_missile_again_and_again() {
    // Arrange: a point far enough for a missile to stay in the air while the other arm fires
    let mut app = play("mech", "atgm", &["atgm"]);
    hold(&mut app, false, false, 2);
    let until = |app: &mut App, (left, right): (bool, bool), want: usize, most: usize, what: &str| {
        for _ in 0..most {
            frame(app, left, right, 70.0);
            if missiles(app) == want {
                return;
            }
        }
        panic!("{what}: not in {most} frames");
    };
    // Act / Assert
    until(&mut app, (false, true), 1, 600, "the right arm's first missile");
    until(&mut app, (true, false), 2, 20, "the left arm's while the right's flies");
    until(&mut app, (false, false), 0, 3000, "both gone");
    until(&mut app, (false, true), 1, 3000, "the right arm's second missile");
}

/// The lower row's boxes on the tank's bar: a click on one is that kind for the right arm, and the click goes no
/// further.
#[test]
fn a_click_on_a_box_of_the_lower_row_chooses_that_round() {
    // Arrange: the row drawn `dy` under the left arm's
    let (cfg, _) = shipped();
    let lay = UiLayout::default();
    let gun = Gun::new(&cfg.gun, &cfg.shell, 1);
    let dy = 32.0;
    let draw = |at: Vec2| {
        let mut p = Paint::default();
        p.begin(1280.0, 720.0, Some(at), true);
        let got = hud::rounds_row(&mut p, &lay.pal, &cfg.shell, &gun, false, dy, "Braccio destro, ", "Maiusc+Tab");
        (got, p.click)
    };
    for j in 1..3 {
        let [x, y, w, h] = v01::layout().slots.ammo[j].frame;
        // Act / Assert: on the lower box
        assert_eq!(draw(Vec2::new(x + w / 2.0, y + dy + h / 2.0)), (Some(j), false), "box {j}");
        // and the upper row's place is not this row's
        assert_eq!(draw(Vec2::new(x + w / 2.0, y + h / 2.0)), (None, true), "above box {j}");
    }
}

/// What the radio says at the bar's next look at the guns.
fn radio(app: &mut App) -> Vec<String> {
    app.world_mut().run_system_once(hud::watch_events).unwrap();
    std::mem::take(&mut app.world_mut().resource_mut::<RadioLog>().0).into_iter().map(|m| m.text).collect()
}

/// The left arm's rounds, all of the first kind.
fn rack(app: &mut App, n: u32) {
    let mut g = app.world_mut().query::<&mut Gun>().single_mut(app.world_mut()).expect("our gun");
    g.ammo.fill(0);
    (g.ammo[0], g.loaded) = (n, 0);
}

/// Two 105s on the mech, the racks counted or not, the bar watching.
fn watched(counted: bool) -> App {
    let mut app = play("mech", "c105", &["c105"]);
    app.world_mut().resource_mut::<GameConfig>().gun.ammo_limited = u32::from(counted);
    app.init_resource::<hud::HudWatch>();
    app.init_resource::<RadioLog>();
    app.init_resource::<Floats>();
    app.init_resource::<CommandView>();
    radio(&mut app);
    app
}

/// The coordinator, 2026-12-28, from the photos of two heavy weapons: «Colpi finiti! Cerca casse…» was said as the
/// workshop took the gun off, its racks scaled to the heavy weapon's none while the numbers were still the gun's.
#[test]
fn a_gun_changed_for_a_heavy_weapon_does_not_say_its_rounds_are_out() {
    for counted in [false, true] {
        // Arrange
        let mut app = watched(counted);
        let max = app.world().resource::<GameConfig>().gun.ammo;
        assert!(max > 0);
        // Act: as the workshop does on the click (tankscreen.rs `draw_slots`): the weapon and its racks at once
        app.world_mut().resource_mut::<Loadout>().weapon = "railgun".into();
        let mut g = app.world_mut().query::<&mut Gun>().single_mut(app.world_mut()).expect("our gun");
        scale_ammo(&mut g.ammo, max, 0);
        // Assert
        assert_eq!(radio(&mut app), Vec::<String>::new(), "counted {counted}");
        assert_eq!(radio(&mut app), Vec::<String>::new(), "counted {counted}, the look after");
    }
}

#[test]
fn rounds_not_counted_are_never_said_to_run_low_or_out_on_either_arm() {
    // Arrange
    let mut app = watched(false);
    let low = (app.world().resource::<GameConfig>().gun.ammo as f32 * 0.2).ceil() as u32;
    for n in [low, 0] {
        // Act: the same weapon's racks down on both arms
        rack(&mut app, n);
        let g = app.world_mut().resource_mut::<MechArms>().into_inner().gun.as_mut().expect("the right arm's gun");
        g.ammo.fill(0);
        g.ammo[g.loaded] = n;
        // Assert
        assert_eq!(radio(&mut app), Vec::<String>::new(), "{n} left");
    }
}

#[test]
fn counted_rounds_fired_away_are_still_said_low_then_out() {
    // Arrange
    let mut app = watched(true);
    let low = (app.world().resource::<GameConfig>().gun.ammo as f32 * 0.2).ceil() as u32;
    // Act
    rack(&mut app, low);
    let at_low = radio(&mut app);
    rack(&mut app, 0);
    let at_none = radio(&mut app);
    // Assert
    assert_eq!(at_low, [format!("Restano {low} colpi!")]);
    assert_eq!(at_none, ["Colpi finiti! Cerca casse di munizioni o comprale all'officina."]);
}
