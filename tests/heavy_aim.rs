//! Where the heavy weapons that shoot straight really go (the director, 2026-12-28: every weapon strikes the point under
//! the player's cross): with the hull across the line, its turret's ring off the hull's middle, and on each of the mech's
//! arms, the flamethrower's stream comes down where the sight's ring lies, and the rail gun's and the laser's beams start
//! on the turret's line. Without a window: the layers under the presentation.

use std::{path::PathBuf, time::Duration};

use bevy::{prelude::*, time::TimeUpdateStrategy};
use rustline::{
    config::GameConfig,
    content::data,
    core::{GameSeed, RunMode},
    headless_app,
    systems::{
        PlayerControls,
        fx::Fx,
        gunnery::Sight,
        heavy::Heavy,
        hull::{self, HullPick},
        loadout::{Catalog, Loadout},
        mech::MechArms,
        tank::Tank,
    },
};

/// The turret's ring behind the hull's middle, metres, as the larger hulls' models have it.
const RING_BACK_M: f32 = 1.2;
/// How far off the point aimed at, metres: within the flamethrower's range.
const AHEAD_M: f32 = 20.0;

/// The game on hull `hull` with `weapon` in use (and `extra` on the right arm), a few frames run.
fn play(hull: &str, weapon: &str, extra: &[&str]) -> App {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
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

fn tank(app: &mut App) -> Tank {
    app.world_mut().query::<&Tank>().iter(app.world()).next().expect("our tank").clone()
}

/// `n` frames with a button held (`right`: the right arm's), the turret laid across the hull, `turn` radians off it, on a
/// point [`AHEAD_M`] from its ring.
fn hold(app: &mut App, right: bool, held: bool, n: usize, turn: f32, ring_back: f32) {
    for _ in 0..n {
        let mut q = app.world_mut().query::<&mut Tank>();
        let mut t = q.iter_mut(app.world_mut()).next().expect("our tank");
        t.turret_at = Vec2::new(0.0, -ring_back);
        t.turret_yaw = t.heading + turn;
        let (pv, yaw, y) = (t.pivot(), t.turret_yaw, t.vy);
        let mut c = app.world_mut().resource_mut::<PlayerControls>();
        (c.trigger, c.coax) = (held && !right, held && right);
        c.mouse = Some(Vec3::new(pv.x + yaw.sin() * AHEAD_M, y, pv.y + yaw.cos() * AHEAD_M));
        app.update();
    }
}

#[test]
fn the_flamethrowers_stream_comes_down_where_the_ring_lies() {
    for (hull, right, ring) in [("mbt", false, RING_BACK_M), ("mech", false, 0.0), ("mech", true, 0.0)] {
        for turn in [0.0, 1.3, -2.0] {
            // Arrange
            let mut app = play(hull, "flamer", if right { &["flamer"] } else { &[] });
            // Act
            hold(&mut app, right, true, 20, turn, ring);
            // Assert
            let sight = if right { app.world().resource::<MechArms>().sight.clone() } else { app.world_mut().query_filtered::<&Sight, With<Tank>>().iter(app.world()).next().unwrap().clone() };
            // (on a wall in the way the stream is followed in steps of half a metre)
            let (ring, most) = (sight.surface.expect("the ring's place").c, if sight.line.obstructed().is_some() { 0.6 } else { 0.05 });
            let fx = app.world().resource::<Fx>();
            let jet = fx.jets.last().unwrap_or_else(|| panic!("{hull} right {right}: no stream"));
            let off = jet.to.xz().distance(ring.xz());
            assert!(off < most, "{hull}, right arm {right}, the turret {turn} rad off the hull: the stream comes down {off:.2} m from the ring");
        }
    }
}

#[test]
fn the_beams_start_on_the_turrets_line() {
    for weapon in ["laser", "railgun"] {
        // Arrange
        let mut app = play("mbt", weapon, &[]);
        // Act: held, then let go (the rail gun fires on the release)
        hold(&mut app, false, true, 150, 1.3, RING_BACK_M);
        if weapon == "railgun" {
            hold(&mut app, false, false, 2, 1.3, RING_BACK_M);
        }
        // Assert
        let t = tank(&mut app);
        let h = app.world().resource::<Heavy>();
        let b = h.beams.iter().rfind(|b| b.rod.is_some() && b.a.distance(b.b) > 4.0).unwrap_or_else(|| panic!("{weapon}: no beam"));
        let side = Vec2::new(t.turret_yaw.cos(), -t.turret_yaw.sin());
        let off = (b.a.xz() - t.pivot()).dot(side).abs();
        assert!(off < 0.05, "{weapon}: the beam starts {off:.2} m beside the turret's line");
    }
}
