//! A hull taken off the field takes its drawing with it (the coordinator, 2026-12-25): a Rats turret whose time is up,
//! a convoy's truck gone, the sandbox's J. Since no id is given twice (tests/fleet_ids.rs) a drawing only hidden would
//! stay till the battle's end, one more for each; a wreck's and one the fog covers stay, their hulls being still in the
//! fleet.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::load,
    horde::{
        Fleet, Veh, VehDef,
        drive::Drive,
        view::{VehBox, VehPaint, sync},
    },
    systems::hittable::Hittable,
};

/// A hull of `def` (its kind 0) with id `id` at `at`.
fn veh(def: &VehDef, id: u32, at: Vec2) -> Veh {
    Veh {
        kind: 0,
        d: Drive { id, pos: at, heading: 0.0, rad: def.rad, ..Default::default() },
        y: 4.0,
        vy: 4.0,
        pitch: 0.0,
        roll: 0.0,
        turret_yaw: 0.0,
        hit: Hittable::new(id, &def.id, def.tracked(), def.hp, def.rad, 2.8),
        tier: 1,
        band: None,
        wps: vec![at],
        wp_i: 0,
        alert: None,
        dest: None,
        path_t: -9.0,
        think: 0.0,
        cool: 9.0,
        foe: None,
        unloaded: false,
        hd_t: -99.0,
        hd_go: false,
        crest_at: None,
        title: None,
        last_foe: None,
        alert_t: 0.0,
        notice: 100.0,
        notice_rate: 0.0,
        notice_t: 0.0,
    }
}

/// The drawings of the hulls (their roots) and their painted parts.
fn drawn(app: &mut App) -> (Vec<u32>, usize) {
    let w = app.world_mut();
    let mut ids: Vec<u32> = w.query::<&VehBox>().iter(w).map(|b| b.0).collect();
    ids.sort_unstable();
    let parts = w.query::<&VehPaint>().iter(w).count();
    (ids, parts)
}

#[test]
fn ten_hulls_set_down_and_taken_off_leave_no_drawing_a_wrecks_and_a_hidden_ones_stay() {
    // Arrange: the Horde's buggy drawn as boxes (no models read here); a wreck (id 1) and a live hull the fog may
    // cover (id 2), both in the fleet.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = load(&root.join("data")).expect("data/ loads").0;
    let def = VehDef::from_content(&content, "buggy").expect("the buggy in data/");
    let mut fleet = Fleet::default();
    fleet.defs.push(def.clone());
    fleet.wreck_s = 60.0;
    fleet.now = 10.0;
    let mut wreck = veh(&def, 1, Vec2::new(10.0, 10.0));
    (wreck.hit.hp, wreck.hit.dead_t) = (0.0, Some(5.0));
    fleet.vehs = vec![wreck, veh(&def, 2, Vec2::new(30.0, 10.0))];
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).insert_resource(cfg).insert_resource(fleet).insert_resource(Assets::<Mesh>::default()).insert_resource(Assets::<StandardMaterial>::default()).add_systems(Update, sync);
    app.update();
    let (before, parts_before) = drawn(&mut app);
    assert_eq!(before, vec![1, 2], "the wreck and the live hull drawn");
    // Act: ten hulls set down, drawn, then taken off the field
    for id in 10..20 {
        app.world_mut().resource_mut::<Fleet>().vehs.push(veh(&def, id, Vec2::new(5.0 * id as f32, 40.0)));
    }
    app.update();
    assert_eq!(drawn(&mut app).0.len(), 12, "the ten drawn");
    app.world_mut().resource_mut::<Fleet>().vehs.retain(|v| v.d.id < 10);
    app.update();
    app.update();
    // Assert: back to the two, their parts with them; the wreck's and the live one's still there
    let (after, parts_after) = drawn(&mut app);
    assert_eq!(after, before, "the ten hulls' drawings are gone, the wreck's and the live one's stay");
    assert_eq!(parts_after, parts_before, "their painted parts gone with them");
}
