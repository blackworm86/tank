//! A hull's id is its own for the whole fight (the coordinator, 2026-12-25): a hull taken off the field (the sandbox's
//! J for the Rats' hulls, a Rats turret whose time is up, a convoy's truck gone) leaves its id unused, so the next one
//! set down is never drawn as it (horde/view.rs keeps one drawing per id) nor read as it by what is kept by id.

use std::path::PathBuf;

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    config::GameConfig,
    content::data::load,
    horde::{Fleet, Spawn, spawn_asked},
    systems::infantry::Infantry,
    world::generate_map,
};

/// A Rats' hull of `kind` asked for at `at`.
fn ask(kind: &str, at: Vec2) -> Spawn {
    Spawn { kind: kind.into(), at, spread: 4.0, tier: 1, band: None, wps: vec![at], alert: None, hp_k: 1.0, title: None }
}

#[test]
fn a_hull_set_down_after_one_taken_off_gets_a_new_id_not_the_one_gone() {
    // Arrange: the shipped map and data, our squad, an empty fleet.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = load(&root.join("data")).expect("data/ loads").0;
    let map = generate_map(&cfg, 1).expect("the map generates");
    let mid = Vec2::splat(map.side_m() * 0.5);
    let inf = Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, mid, 0.0).expect("our squad");
    let mut w = World::new();
    w.insert_resource(content);
    w.insert_resource(map);
    w.insert_resource(inf);
    w.insert_resource(Fleet::default());
    // Act: the Rats' hovertank set down and taken off, as the sandbox's J does, then their mech set down
    w.resource_mut::<Fleet>().ask(ask("ratti_hovertank", mid + Vec2::Y * 30.0));
    w.run_system_once(spawn_asked).unwrap();
    let first = w.resource::<Fleet>().vehs.first().map(|v| v.d.id).expect("the hovertank set down");
    w.resource_mut::<Fleet>().vehs.clear();
    w.resource_mut::<Fleet>().ask(ask("ratti_mech", mid + Vec2::Y * 30.0));
    w.run_system_once(spawn_asked).unwrap();
    // Assert: the mech's id is a new one
    let second = w.resource::<Fleet>().vehs.first().map(|v| v.d.id).expect("the mech set down");
    assert_ne!(second, first, "the mech took the hovertank's id {first}: it would be drawn as the hovertank");
    assert!(second > first);
}
