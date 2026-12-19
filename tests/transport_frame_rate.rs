//! Our transports drive the same at any frame rate: they drive in the fixed step, as the tank and the Horde's hulls
//! do. Driven each frame they drew their own path at 30 fps and another at 144, and the squad run's jeep stood
//! somewhere else every run. The app here runs the transports' systems on a real map at 30, 60 and 144 frames a
//! second of game time and keeps the jeep's place at every fixed step.

use std::{path::PathBuf, time::Duration};

use bevy::{prelude::*, time::TimeUpdateStrategy};
use rustline::{
    config::GameConfig,
    content::data::Content,
    systems::{
        infantry::{Infantry, OrderKind},
        start_pose,
        tank::Tank,
        transport::{TransportPlugin, Transports},
    },
    world::{VoxelMap, generate_map_with, geography::MapPick},
};

/// The squad run's world.
const SEED: u32 = 1163254693;
/// Fixed steps the jeep drives: three seconds.
const STEPS: usize = 180;

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

fn content() -> Content {
    rustline::content::data::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/").0
}

/// The jeep's place at each fixed step.
#[derive(Resource, Default)]
struct Track(Vec<Vec2>);

fn keep_track(tr: Res<Transports>, mut track: ResMut<Track>) {
    if let Some(t) = tr.list.first() {
        track.0.push(t.d.pos);
    }
}

/// The jeep's places over [`STEPS`] fixed steps, at `fps` frames a second: the squad of the tank behind it, ordered
/// 30 m ahead, its jeep set down beside its men.
fn drive_at(fps: f64, cfg: &GameConfig, map: &VoxelMap, content: &Content, tank: &Tank) -> Vec<Vec2> {
    let mut inf = Infantry::spawn(map, &cfg.infantry, &cfg.role, &cfg.pathing, tank.pos, tank.heading).expect("our squad");
    let ahead = Vec2::new(tank.heading.sin(), tank.heading.cos());
    inf.squads[0].order = Some((OrderKind::Move, tank.pos + ahead * 30.0));
    let mut tr = Transports::default();
    tr.read(content, &cfg.infantry.ride);
    let jeep = tr.defs.iter().position(|d| d.id == "jeep").expect("the jeep's kind");
    let side = Vec2::new(ahead.y, -ahead.x);
    tr.place(jeep, 0, tank.pos + side * 6.0, tank.heading, tank.y);

    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / fps)))
        .insert_resource(Time::<Fixed>::from_hz(cfg.sim.fixed_hz))
        .insert_resource(cfg.clone())
        .insert_resource(map.clone())
        .insert_resource(content.clone())
        .insert_resource(inf)
        .add_plugins(TransportPlugin)
        .insert_resource(tr)
        .init_resource::<Track>()
        .add_systems(FixedLast, keep_track);
    app.world_mut().spawn(tank.clone());
    while app.world().resource::<Track>().0.len() < STEPS {
        app.update();
    }
    app.world().resource::<Track>().0[..STEPS].to_vec()
}

#[test]
fn the_jeep_drives_the_same_way_at_30_60_and_144_frames_a_second() {
    let cfg = shipped_config();
    let (map, land) = generate_map_with(&cfg, SEED, &MapPick::test()).expect("the map generates");
    let content = content();
    let (centre, heading) = start_pose(&cfg.tank, Some(&land), map.side_m());
    let tank = Tank::spawn_near(&cfg.tank, &map, centre, heading).expect("the tank on the map");

    let runs: Vec<(f64, Vec<Vec2>)> = [30.0, 60.0, 144.0].into_iter().map(|fps| (fps, drive_at(fps, &cfg, &map, &content, &tank))).collect();

    let base = &runs[1].1;
    assert!(base[0].distance(base[STEPS - 1]) > 3.0, "the jeep drives: {:?} to {:?}", base[0], base[STEPS - 1]);
    for (fps, track) in &runs {
        let worst = track.iter().zip(base).map(|(a, b)| a.distance(*b)).fold(0.0f32, f32::max);
        assert!(worst < 1e-3, "at {fps} fps the jeep strays {worst:.3} m from its way at 60 fps (ends at {:?}, not {:?})", track[STEPS - 1], base[STEPS - 1]);
    }
}
