//! A raider who has surrendered shows it (the director 2026-12-21 «resa», for the bands that give up, G3c; the rule is
//! the general's, `Soldier::yielded`): his model plays its hand-made clip `resa` (his hands raised over his head) and
//! his weapon is out of his hands, while the man beside him who has not surrendered keeps his gun and his idle. The
//! shipped Horde rifleman's model is read from its real `.glb` in a window-less app with the soldiers' own systems
//! (src/presentation/soldier_model.rs).

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{
    animation::AnimationPlugin, asset::AssetPlugin, gltf::GltfPlugin, mesh::MeshPlugin, prelude::*,
    time::TimeUpdateStrategy, world_serialization::WorldSerializationPlugin,
};
use rustline::{
    config::GameConfig,
    presentation::{
        soldier_model::{SoldierModelPlugin, SoldierRig},
        squad_view::SoldierModel,
        tank_view::StandIn,
        tracer_view::Streaks,
    },
    systems::{
        fx::Fx,
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
    },
};

const FRAME_S: f32 = 1.0 / 60.0;
/// The Horde's rifleman, whose model has the hand-made `resa` and its weapon a node of its own.
const ROLE: &str = "r_rifle";
/// How long, in real time, the two models may take to be read from disk and rigged.
const LOAD_LIMIT: Duration = Duration::from_secs(180);

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// The app with two raiders 6 m apart, the first one surrendered.
fn app(cfg: &GameConfig) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").to_string_lossy().into_owned(), ..default() },
        TransformPlugin,
        WorldSerializationPlugin,
        MeshPlugin,
        GltfPlugin::default(),
        AnimationPlugin,
    ));
    app.init_asset::<StandardMaterial>().init_asset::<Image>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME_S)));
    app.insert_resource(cfg.clone());
    app.init_resource::<Streaks>().init_resource::<Fx>();
    let role = cfg.role.iter().position(|r| r.id == ROLE).expect("the Horde rifleman's role");
    let mut men: Vec<Soldier> = (0..2).map(|k| Soldier::new(role, Vec2::new(10.0 + k as f32 * 6.0, 20.0), 0.0, 0.0, 100.0)).collect();
    men[0].yielded = true;
    app.insert_resource(Infantry { squads: vec![Squad::new(Side::Raider, men)], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() });
    app.add_plugins(SoldierModelPlugin);
    app.finish();
    app.cleanup();
    for i in 0..2 {
        let e = app.world_mut().spawn((SoldierModel(0, i), Transform::from_xyz(10.0 + i as f32 * 6.0, 0.0, 20.0), Visibility::default())).id();
        let box_ = app.world_mut().spawn((StandIn, Transform::default(), Visibility::default())).id();
        app.world_mut().entity_mut(e).add_child(box_);
    }
    app
}

#[test]
fn a_raider_who_surrendered_raises_his_hands_and_his_weapon_is_gone_the_other_keeps_his() {
    let cfg = shipped_config();
    let mut app = app(&cfg);
    // both models read from disk and rigged, however many frames it takes: the frames carry a fixed game time, so on
    // a loaded machine the asset tasks lag behind any count of frames; only the real clock bounds them
    let start = Instant::now();
    while app.world_mut().query::<&SoldierRig>().iter(app.world()).count() < 2 {
        assert!(start.elapsed() < LOAD_LIMIT, "the two raiders were not rigged in {LOAD_LIMIT:?}");
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    for _ in 0..30 {
        app.update();
    }
    let w = app.world_mut();
    let rigs: Vec<(usize, &'static str, &'static str, [Option<Entity>; 3])> =
        w.query::<(&SoldierModel, &SoldierRig)>().iter(w).map(|(k, r)| (k.1, r.lo, r.up, r.arms)).collect();
    assert_eq!(rigs.len(), 2, "both men rigged");
    for (i, lo, up, arms) in rigs {
        let gun = arms[0].unwrap_or_else(|| panic!("man {i}: the model's weapon is no node of its own (ARMA)"));
        let shown = *w.get::<Visibility>(gun).expect("the weapon's visibility") != Visibility::Hidden;
        if i == 0 {
            assert_eq!((lo, up), ("resa", "resa"), "the man who surrendered raises his hands");
            assert!(!shown, "his weapon out of his hands");
        } else {
            assert_eq!((lo, up), ("idle", "idle"), "the other one stands as before");
            assert!(shown, "and keeps his weapon");
        }
    }
}
