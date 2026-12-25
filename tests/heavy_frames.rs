//! A heavy weapon held across frames that run more than one fixed step (the coordinator, 2026-12-25: the left arm's
//! rail gun «lampo alla culatta quando preme, poi niente»): the controls are read once a frame, the heavy weapons step
//! at 60 Hz, so a frame drawn under 60 fps, or a hitch above it, runs two steps on one reading. The button held must
//! stay held for both: the rail gun charges and fires on its release, the laser heats as fast as at one step a frame,
//! and the gun stays silent while a heavy weapon is mounted. Without a window: the layers under the presentation.

use std::{path::PathBuf, time::Duration};

use bevy::{prelude::*, time::TimeUpdateStrategy};
use rustline::{
    config::GameConfig,
    content::data,
    core::{GameSeed, RunMode},
    headless_app,
    systems::{
        PlayerControls,
        gunnery::{Gun, Shell},
        heavy::Heavy,
        hull::{self, HullPick},
        loadout::{Catalog, Loadout},
        tank::Tank,
    },
};

fn shipped() -> (GameConfig, data::Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
    (cfg, content)
}

/// The game on hull `hull` with `weapon` in use, `steps` fixed steps run at each frame, some frames run so the map,
/// the tank and the numbers are in.
fn play(hull: &str, weapon: &str, steps: u32) -> App {
    let (cfg, content) = shipped();
    let cat = Catalog::from_content(&content, hull, hull::CONFIG_WEAPON).unwrap();
    let mut lo = Loadout::factory(&cat, weapon);
    lo.weapon = weapon.to_string();
    let mut app = headless_app(cfg.clone(), RunMode::Play, GameSeed(7));
    app.insert_resource(HullPick(hull.to_string()));
    app.insert_resource(content);
    app.insert_resource(cat);
    app.insert_resource(lo);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(f64::from(steps) / cfg.sim.fixed_hz)));
    for _ in 0..10 {
        app.update();
    }
    app
}

/// Seconds of game time `s` in frames of `steps` fixed steps.
fn frames(app: &App, s: f32, steps: u32) -> usize {
    (s * app.world().resource::<GameConfig>().sim.fixed_hz as f32 / steps as f32).round() as usize
}

/// `n` frames with the left button held or not, the mouse 30 m ahead of the tank, as the window's controls write them
/// once a frame.
fn hold(app: &mut App, held: bool, n: usize) {
    for _ in 0..n {
        let t = {
            let mut q = app.world_mut().query::<&Tank>();
            q.iter(app.world()).next().expect("our tank").clone()
        };
        let mut c = app.world_mut().resource_mut::<PlayerControls>();
        c.trigger = held;
        c.mouse = Some(Vec3::new(t.pos.x + t.turret_yaw.sin() * 30.0, t.vy, t.pos.y + t.turret_yaw.cos() * 30.0));
        app.update();
    }
}

/// The rail gun's slugs laid (long beams with their rod).
fn slugs(app: &App) -> usize {
    app.world().resource::<Heavy>().beams.iter().filter(|b| b.rod.is_some() && b.a.distance(b.b) > 4.0).count()
}

/// Two steps a frame, the rail gun held 2.5 s then let go, on the battle tank and on the mech's left arm: it charges
/// past half and lays its slug on the release; no gun round leaves meanwhile.
#[test]
fn at_two_steps_a_frame_the_rail_gun_held_charges_and_fires_on_release() {
    for hull in ["mbt", "mech"] {
        // Arrange
        let mut app = play(hull, "railgun", 2);
        hold(&mut app, false, 2);
        // Act: held 2.5 s
        let mut most = 0.0f32;
        for _ in 0..frames(&app, 2.5, 2) {
            hold(&mut app, true, 1);
            most = most.max(app.world().resource::<Heavy>().charge);
        }
        let rounds = app.world_mut().query::<&Shell>().iter(app.world()).count();
        hold(&mut app, false, 2);
        // Assert
        assert!(most > 0.5, "{hull}: the rail gun held 2.5 s charged only to {most:.2}");
        assert_eq!(rounds, 0, "{hull}: the gun fired rounds while the rail gun charged");
        assert_eq!(slugs(&app), 1, "{hull}: no slug laid on the release");
    }
}

/// The laser held 1 s heats as much at two steps a frame as at one.
#[test]
fn at_two_steps_a_frame_the_laser_held_heats_as_at_one() {
    // Arrange
    let heat = |steps: u32| {
        let mut app = play("mbt", "laser", steps);
        hold(&mut app, false, 2);
        // Act
        let n = frames(&app, 1.0, steps);
        hold(&mut app, true, n);
        app.world().resource::<Heavy>().heat
    };
    let (one, two) = (heat(1), heat(2));
    // Assert
    assert!(one > 0.05, "the laser held 1 s did not heat: {one:.3}");
    assert!((two - one).abs() < one * 0.15, "at two steps a frame the laser heats {two:.3}, at one {one:.3}");
}

/// Two steps a frame, the rail gun held 1 s charging: the gun beside it fires no round, its barrels do not heat and
/// the crew never calls it jammed.
#[test]
fn at_two_steps_a_frame_the_gun_stays_silent_and_cold_while_a_heavy_weapon_is_held() {
    // Arrange
    let mut app = play("mbt", "railgun", 2);
    hold(&mut app, false, 2);
    // Act
    let n = frames(&app, 1.0, 2);
    hold(&mut app, true, n);
    // Assert
    let rounds = app.world_mut().query::<&Shell>().iter(app.world()).count();
    let gun = app.world_mut().query::<&Gun>().iter(app.world()).next().expect("our gun").clone();
    assert!(app.world().resource::<Heavy>().charge > 0.0, "the rail gun did not charge");
    assert_eq!(rounds, 0, "the gun fired {rounds} rounds while the rail gun was held");
    assert_eq!(gun.heat, 0.0, "the gun's barrels heated while the rail gun was held");
}

/// One step a frame and two: the rail gun charged and truly let go lays one slug, and no other while the button stays
/// up.
#[test]
fn the_rail_gun_let_go_lays_one_slug_only() {
    for steps in [1, 2] {
        // Arrange
        let mut app = play("mbt", "railgun", steps);
        hold(&mut app, false, 2);
        // Act: held 2 s, let go, then 2 s with the button up
        let n = frames(&app, 2.0, steps);
        hold(&mut app, true, n);
        hold(&mut app, false, 1);
        let first = slugs(&app);
        let n = frames(&app, 2.0, steps);
        hold(&mut app, false, n);
        // Assert
        assert_eq!(first, 1, "{steps} steps a frame: {first} slugs on the release");
        let fired = app.world().resource::<Heavy>().beams.iter().filter(|b| b.rod.is_some()).count();
        assert!(fired <= 1, "{steps} steps a frame: {fired} slugs after the release");
    }
}
