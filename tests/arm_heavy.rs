//! Two heavy weapons at once (design/ratti-nuove-unita.md §1: «il mech ne deve montare due, anche diverse, una per
//! braccio»): each arm's heavy weapon with its own state, the left button the left arm's and the right button the
//! right's, the marks of one never the other's; the modular tank's reserves keeping theirs; the hulls without arms
//! firing their heavy weapon as before. Without a window: the layers under the presentation, the fixed step turning at
//! each frame.

use std::{path::PathBuf, time::Duration};

use bevy::{prelude::*, time::TimeUpdateStrategy};
use rustline::{
    config::GameConfig,
    content::data,
    core::{GameSeed, RunMode},
    headless_app,
    presentation::tracer_view,
    systems::{
        PlaySet, PlayerControls, arm_heavy,
        fx::{Fx, Kind},
        gunnery,
        heavy::{FxPoints, Heavy},
        hull::{self, HullPick},
        loadout::{Catalog, Loadout},
        mech::{self, MechArms},
        tank::Tank,
    },
};

fn shipped() -> (GameConfig, data::Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
    (cfg, content)
}

/// The game on hull `hull` with `weapon` in use and `extra` carried, a fixed step at each frame, some frames run so the
/// map, the tank and the numbers are in.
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

/// Our tank, as it stands.
fn tank(app: &mut App) -> Tank {
    let mut q = app.world_mut().query::<&Tank>();
    q.iter(app.world()).next().expect("our tank").clone()
}

/// `n` frames with the left button held (`left`), the right one (`right`), the mouse 30 m ahead of the tank.
fn hold(app: &mut App, left: bool, right: bool, n: usize) {
    for _ in 0..n {
        let t = tank(app);
        let mut c = app.world_mut().resource_mut::<PlayerControls>();
        c.trigger = left;
        c.coax = right;
        c.mouse = Some(Vec3::new(t.pos.x + t.turret_yaw.sin() * 30.0, t.vy, t.pos.y + t.turret_yaw.cos() * 30.0));
        app.update();
    }
}

/// The left arm's heavy state and the right arm's.
fn states(app: &App) -> (Heavy, Heavy) {
    (app.world().resource::<Heavy>().clone(), app.world().resource::<MechArms>().heavy.clone())
}

#[test]
fn the_mechs_two_heavy_weapons_charge_and_heat_each_on_its_own_trigger() {
    // Arrange: the rail gun on the left arm, the laser on the right
    let mut app = play("mech", "railgun", &["laser"]);
    assert_eq!(app.world().resource::<MechArms>().kind, Some("laser"), "the right arm's laser is a heavy weapon of its own");
    // Act: the left button alone
    hold(&mut app, true, false, 20);
    let (main, right) = states(&app);
    // Assert: the rail gun charges, the laser stays cold
    assert_eq!(main.kind, Some("rail"));
    assert!(main.charge > 0.0, "the left arm's rail gun charges");
    assert_eq!(right.heat, 0.0, "the right arm's laser is not fired by the left button");
    // Act: both at once
    let charged = main.charge;
    hold(&mut app, true, true, 10);
    let (main, right) = states(&app);
    // Assert: the laser heats on its own state while the rail gun goes on charging on its
    assert_eq!(right.kind, Some("laser"));
    assert!(right.heat > 0.0, "the right arm's laser heats");
    assert!(main.charge > charged || main.charge >= 1.0, "the rail gun still charges: {charged} -> {}", main.charge);
    assert_eq!(main.heat, 0.0, "the left arm's state has no heat");
    assert_eq!(right.charge, 0.0, "the right arm's state has no charge");
    // Act: the right button alone; the rail gun lets go and fires
    let warm = right.heat;
    hold(&mut app, false, true, 5);
    let (main, right) = states(&app);
    // Assert
    assert_eq!(main.charge, 0.0, "the rail gun let go");
    assert!(right.heat > warm || right.lock, "the laser goes on heating: {warm} -> {}", right.heat);
}

#[test]
fn two_salvos_lay_their_marks_each_on_its_own_arm() {
    // Arrange: a rocket salvo on each arm, Shift held for both
    let mut app = play("mech", "mlrs", &["mlrs"]);
    hold(&mut app, false, false, 2);
    let t = tank(&mut app);
    let at = |d: f32, side: f32| Vec3::new(t.pos.x + side * 4.0, t.vy, t.pos.y + d);
    // Act: two points laid with the left button, one with the right
    app.world_mut().resource_mut::<Heavy>().clicks = vec![at(40.0, -1.0), at(50.0, -1.0)];
    app.world_mut().resource_mut::<MechArms>().heavy.clicks = vec![at(45.0, 1.0)];
    for _ in 0..2 {
        app.world_mut().resource_mut::<Heavy>().shift = true;
        app.world_mut().resource_mut::<MechArms>().heavy.shift = true;
        app.update();
    }
    // Assert: each arm's pod has its own marks
    let (main, right) = states(&app);
    assert_eq!(main.marks.len(), 2, "the left arm's two marks: {:?}", main.marks);
    assert_eq!(right.marks.len(), 1, "the right arm's one mark: {:?}", right.marks);
    assert!(main.marks.iter().all(|m| m.x < t.pos.x) && right.marks.iter().all(|m| m.x > t.pos.x), "none taken by the other arm");
}

#[test]
fn the_right_arms_heavy_weapon_fires_from_the_barrel_its_model_names_r() {
    // Arrange: the rail gun on the left arm, the laser on the right; the drawn effect points as the presentation writes
    // them, the right arm's barrel named `.R` somewhere no fixed point would be
    let mut app = play("mech", "railgun", &["laser"]);
    hold(&mut app, false, false, 2);
    let t = tank(&mut app);
    let barrel = Vec3::new(t.pos.x + 7.0, t.vy + 3.0, t.pos.y + 1.0);
    let way = Vec3::new(t.turret_yaw.sin(), 0.0, t.turret_yaw.cos());
    app.world_mut().resource_mut::<Heavy>().fx_points = FxPoints { weapon: "railgun".into(), at: vec![("FX.muzzle.R".into(), barrel, way)] };
    // Act: the right button until the laser lays its beam
    hold(&mut app, false, true, 10);
    // Assert: the beam leaves that barrel; the left arm's points stay the main weapon's
    let right = app.world().resource::<MechArms>().heavy.clone();
    let a = right.beams.last().expect("the right arm's laser beam").a;
    assert!(a.distance(barrel) < 0.05, "the laser starts at the right arm's drawn barrel {barrel}, not at {a}");
    assert_eq!(app.world().resource::<Heavy>().fx_points.weapon, "railgun", "the main weapon's points come back to the left arm");
    // and with no `.R` point the right arm keeps its pivot and barrel's length
    assert!(arm_heavy::right_points(&FxPoints { weapon: "railgun".into(), at: vec![("FX.muzzle".into(), barrel, way)] }, "laser").at.is_empty());
}

#[test]
fn a_hull_without_arms_fires_its_heavy_weapon_as_before() {
    // Arrange: the battle tank with the rail gun
    let mut app = play("mbt", "railgun", &[]);
    assert!(app.world().resource::<MechArms>().rules.is_none());
    assert!(!app.world_mut().run_system_cached(arm_heavy::has_arms).unwrap(), "the heavy step runs from the tank as before");
    // Act
    hold(&mut app, true, true, 20);
    // Assert: the one heavy step charges the gun, nothing else is fired
    let (main, right) = states(&app);
    assert_eq!(main.kind, Some("rail"));
    assert!(main.charge > 0.0, "the rail gun charges from the tank");
    assert!(right.kind.is_none());
}

#[test]
fn a_heavy_weapon_put_in_reserve_keeps_its_own_state_and_finds_it_again() {
    // Arrange: a rail gun half charged, a salvo's pod with marks, the laser warm
    let mut h = Heavy::default();
    (h.charge, h.hold_t, h.pod, h.marks, h.heat, h.t) = (0.5, 0.2, Some(3), vec![Vec3::ONE], 0.4, 9.0);
    h.missile_racks.push(("seeker".into(), 2));
    // Act: into reserve
    let k = arm_heavy::keep(&mut h);
    // Assert: the next weapon finds a fresh state, the tank's parts stay
    assert_eq!((h.charge, h.pod, h.marks.len(), h.heat), (0.0, None, 0, 0.0));
    assert_eq!((h.t, h.missile_racks.len()), (9.0, 1), "the clock and the missiles by weapon are the tank's");
    // Act: back in play
    arm_heavy::put_back(&mut h, k);
    // Assert
    assert_eq!((h.charge, h.hold_t, h.pod, h.marks.len(), h.heat), (0.5, 0.2, Some(3), 1, 0.4));
}

/// [`play`] with the presentation's catch of the rounds fired (tracer_view.rs: the gun's flash and smoke) running as
/// in the game.
fn play_seen(hull: &str, weapon: &str, extra: &[&str]) -> App {
    let mut app = play(hull, weapon, extra);
    app.init_resource::<tracer_view::Streaks>();
    app.add_systems(FixedUpdate, tracer_view::catch_rounds.run_if(rustline::core::battle_runs).after(PlaySet::Combat).before(PlaySet::Shells));
    app
}

/// The right arm's muzzle as the game puts it with no drawn model: that arm's pivot and its gun's barrel.
fn right_muzzle(app: &mut App) -> Vec3 {
    let t = tank(app);
    let arms = app.world().resource::<MechArms>();
    let (r, g) = (arms.rules.clone().expect("the mech's rules"), arms.cfg.clone().expect("the right arm's numbers"));
    gunnery::muzzle(&g.gun, &mech::arm_tank(&t, &r, 1.0))
}

/// The puffs of `kind` within `r` metres of `at`.
fn puffs_near(app: &App, kind: Kind, at: Vec3, r: f32) -> usize {
    app.world().resource::<Fx>().puffs.iter().filter(|p| p.kind == kind && p.at.distance(at) < r).count()
}

/// Frames with the right button held until the right arm's gun has fired once more (at most `n`).
fn fire_right_once(app: &mut App, n: usize) {
    let shots = |app: &App| app.world().resource::<MechArms>().gun.as_ref().map_or(0, |g| g.shots);
    let before = shots(app);
    for _ in 0..n {
        hold(app, false, true, 1);
        if shots(app) > before {
            return;
        }
    }
    panic!("the right arm's gun never fired in {n} frames");
}

/// Each single-shot gun on the right arm flashes and smokes at that arm's muzzle as the left's does at its own.
#[test]
fn every_single_shot_gun_on_the_right_arm_flashes_and_smokes_at_its_muzzle() {
    for w in ["c105", "c75", "c120", "hv"] {
        // Arrange: the same gun on both arms
        let mut app = play_seen("mech", w, &[w]);
        hold(&mut app, false, false, 2);
        // Act: the right button until it fires
        fire_right_once(&mut app, 200);
        let at = right_muzzle(&mut app);
        // Assert
        assert!(puffs_near(&app, Kind::Flash, at, 1.5) > 0, "{w}: no flash at the right arm's muzzle {at}");
        assert!(puffs_near(&app, Kind::Smoke, at, 2.0) > 0, "{w}: no smoke at the right arm's muzzle {at}");
    }
}

/// The rocket launcher on the right arm: a blast of exhaust at its tube as it fires and a trail behind the rocket.
#[test]
fn the_right_arms_rocket_launcher_blasts_at_its_tube_and_its_rocket_trails_smoke() {
    // Arrange
    let mut app = play_seen("mech", "rl", &["rl"]);
    hold(&mut app, false, false, 2);
    // Act
    fire_right_once(&mut app, 200);
    let at = right_muzzle(&mut app);
    let blast = puffs_near(&app, Kind::Flash, at, 1.5) + puffs_near(&app, Kind::Smoke, at, 2.0);
    hold(&mut app, false, false, 12);
    // Assert: the exhaust at the tube, then smoke along the rocket's way, past the tube
    assert!(blast > 0, "no exhaust at the right arm's tube {at}");
    let trail = app.world().resource::<Fx>().puffs.iter().filter(|p| p.kind == Kind::Smoke && p.at.distance(at) > 4.0).count();
    assert!(trail > 0, "no trail behind the right arm's rocket");
}

/// The rail gun on the left arm, a rail gun on the right too: charged and let go it lays its slug (a long beam with its
/// rod) from the left arm, and each charge starts at the same barrel, not further back each shot.
#[test]
fn the_left_arms_rail_gun_lays_its_slug_with_a_rail_gun_on_the_right_too() {
    // Arrange
    let mut app = play("mech", "railgun", &["railgun"]);
    hold(&mut app, false, false, 2);
    for shot in 0..3 {
        // Act: charged full, then let go
        for _ in 0..600 {
            hold(&mut app, true, false, 1);
            if app.world().resource::<Heavy>().charge >= 1.0 {
                break;
            }
        }
        assert!(app.world().resource::<Heavy>().charge >= 1.0, "shot {shot}: the left arm's rail gun never charged full");
        hold(&mut app, false, false, 2);
        // Assert
        let main = app.world().resource::<Heavy>().clone();
        let slug = main.beams.iter().filter(|b| b.rod.is_some() && b.a.distance(b.b) > 4.0).last();
        let Some(slug) = slug else { panic!("shot {shot}: no slug laid by the left arm (beams {:?})", main.beams.len()) };
        let t = tank(&mut app);
        let r = app.world().resource::<MechArms>().rules.clone().unwrap();
        let pivot = mech::arm_tank(&t, &r, -1.0).pivot();
        let d = slug.a.xz().distance(pivot);
        assert!(d > 2.0, "shot {shot}: the slug starts {d:.2} m from the left pivot, behind the barrel");
        hold(&mut app, false, false, 120);
    }
}

/// A missile launcher on the right arm: as a missile leaves, smoke at that arm. The wire-guided one (heavy.rs fires it
/// and the seeker in one block, flash and exhaust alike; the seeker only once it has locked a hull).
#[test]
fn the_right_arms_missile_launcher_smokes_at_its_arm_as_a_missile_leaves() {
    // Arrange: wire-guided missiles on both arms
    let mut app = play("mech", "atgm", &["atgm"]);
    hold(&mut app, false, false, 2);
    let rounds = |app: &mut App| app.world_mut().query::<&rustline::systems::heavy::HeavyRound>().iter(app.world()).count();
    let before = rounds(&mut app);
    // Act: the right button until a missile is in the air
    let mut fired = false;
    for _ in 0..400 {
        hold(&mut app, false, true, 1);
        if rounds(&mut app) > before {
            fired = true;
            break;
        }
    }
    assert!(fired, "the right arm's missile launcher never fired");
    // Assert: smoke within 4 m of the right arm's pivot
    let t = tank(&mut app);
    let r = app.world().resource::<MechArms>().rules.clone().unwrap();
    let p = mech::arm_tank(&t, &r, 1.0).pivot();
    let at = Vec3::new(p.x, t.vy + 2.0, p.y);
    let smoke = app.world().resource::<Fx>().puffs.iter().filter(|q| q.kind == Kind::Smoke && q.at.xz().distance(at.xz()) < 4.0).count();
    assert!(smoke > 0, "no smoke at the right arm as its missile leaves");
}
