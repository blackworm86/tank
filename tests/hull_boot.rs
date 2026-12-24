//! The game starts with each of the six hulls (2026-12-24: a query conflict, Bevy's B0001, made the game panic at
//! its start when a system's two queries asked for the same component, one mutably). Without a window: the layers
//! under the presentation run some frames with the fixed step turning at each one, and then every schedule is built,
//! which is where Bevy checks each system's queries.

use std::{path::PathBuf, time::Duration};

use bevy::{ecs::schedule::Schedules, prelude::*, time::TimeUpdateStrategy};
use rustline::{
    config::GameConfig,
    content::data,
    core::{GameSeed, RunMode},
    headless_app,
    systems::hull::{HULL_IDS, HullPick},
};

fn shipped() -> (GameConfig, data::Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
    (cfg, content)
}

/// Every schedule of `app` built: each system's queries checked against each other.
fn build_all(app: &mut App) {
    app.world_mut().resource_scope(|world, mut schedules: Mut<Schedules>| {
        for (label, schedule) in schedules.iter_mut() {
            if let Err(e) = schedule.initialize(world) {
                panic!("{label:?}: {e:?}");
            }
        }
    });
}

#[test]
fn the_simulation_runs_with_each_of_the_six_hulls() {
    let (cfg, content) = shipped();
    for hull in HULL_IDS {
        let mut app = headless_app(cfg.clone(), RunMode::Play, GameSeed(7));
        app.insert_resource(HullPick(hull.to_string()));
        app.insert_resource(content.clone());
        // a fixed step at each frame: the fixed schedule is built and run
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / cfg.sim.fixed_hz)));
        for _ in 0..30 {
            app.update();
        }
        build_all(&mut app);
        assert_eq!(app.world().resource::<HullPick>().0, hull);
    }
}
