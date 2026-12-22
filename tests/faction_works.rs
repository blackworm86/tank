//! What the tank does to the Horde's works, on its stage (design/fazioni.md §4.2, step F3): the building site of an
//! outpost stopped by a village of the Free Peoples' is thanked for by them, a radio relay taken whole by the army.
//! The operations' own systems run for several steps, on a stage with nothing else: thanked for once. The amounts are
//! the shipped `factions.*` values, a third of them lost with the foes of who thanks.

use std::path::PathBuf;

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    campaign::{
        CampaignRun, ScreenMode,
        catalog::Catalog,
        factions::rep,
        new_save,
        ops::{self, Op, OpKind},
        region::Camp,
        runsave::SaveAt,
        sector::SectorPlay,
    },
    config::GameConfig,
    content::data::load,
    systems::{
        combat::Battle,
        command::{Command, Place, PlaceKind},
        infantry::Infantry,
        pathing::NavGrid,
    },
    world::{generate_map_with, geography::MapPick},
};

/// The tests' campaign, and the seed of the relay's map.
const SEED: u32 = 20_261_222;

/// The stage of the tank's own sector, a village of the Free Peoples' on it, with operation `op` there.
fn stage(op: OpKind, up: bool) -> (World, GameConfig) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let cat = Catalog::from_content(&load(&root.join("data")).expect("data/ loads").0);
    let mut camp = Camp::new(&cat, SEED);
    camp.rep.clear();
    let node = camp.cur;
    for n in &mut camp.nodes {
        (n.faction, n.st, n.orig) = (None, None, None);
    }
    (camp.nodes[node].faction, camp.nodes[node].st, camp.nodes[node].orig) = (Some("coloni".into()), Some("tranquillo".into()), Some("coloni".into()));
    camp.ops = vec![Op { kind: op, node, left: u32::from(!up), known: true, up }];
    let run = CampaignRun {
        save: new_save(&cat, camp, None, SaveAt::Sector, node, "light"),
        cat,
        path: PathBuf::new(),
        auto: None,
        screen: ScreenMode::Shut,
        dirty: false,
        msg: String::new(),
        scrap: 0,
        kills_paid: 0,
        horde_t: 0.0,
        hp_set: true,
        departed: false,
        ended: false,
        enter: None,
        pick: MapPick::default(),
        modules: None,
        shop: false,
        shop_msg: String::new(),
        recruit_n: 0,
        tank_max: f64::from(cfg.combat.tank_hp),
        doc: String::new(),
        foes: Vec::new(),
        title: None,
    };
    let mut w = World::new();
    w.insert_resource(Battle::new(&cfg.combat, 3));
    w.insert_resource(run);
    (w, cfg)
}

/// The standing with `f`, and the lines of `f` on the radio.
fn thanks(w: &World, f: &str) -> (i32, usize) {
    let run = w.resource::<CampaignRun>();
    let who = run.cat.t(&format!("faction.{f}.short"));
    (rep(run.camp(), f), w.resource::<Battle>().radio.iter().filter(|r| r.who == who).count())
}

fn rule(w: &World, key: &str) -> i32 {
    w.resource::<CampaignRun>().cat.r(&format!("factions.{key}")).round() as i32
}

#[test]
fn a_building_site_stopped_on_the_stage_is_thanked_for_once_by_the_village() {
    // Arrange: the site's engineers, a band that is no more
    let (mut w, cfg) = stage(OpKind::Fob, false);
    let (map, _) = generate_map_with(&cfg, SEED, &MapPick::default()).expect("the map generates");
    let mut play = SectorPlay::default();
    play.site_band = Some(0);
    w.insert_resource(play);
    w.insert_resource(Infantry { squads: Vec::new(), nav: NavGrid::from_map(&map, &cfg.pathing), selected: None, links: Default::default() });
    let paid = rule(&w, "outpost_rep");

    // Act
    for _ in 0..5 {
        w.run_system_once(ops::site_step).expect("the site's step runs");
    }

    // Assert: their line and the standing's, once
    assert!(w.resource::<CampaignRun>().camp().ops.is_empty(), "the outpost off the list");
    assert_eq!(thanks(&w, "coloni"), (paid, 2));
    assert_eq!(thanks(&w, "mercanti").0, -paid / 3, "their foes");
}

#[test]
fn a_relay_taken_whole_is_thanked_for_once_by_the_army_one_destroyed_is_not() {
    let (_, cfg) = stage(OpKind::Relay, true);
    let (_, mut land) = generate_map_with(&cfg, SEED, &MapPick::default()).expect("the map generates");
    land.made.relay = Some([10, 10]);
    for whole in [true, false] {
        // Arrange: the radio post under the antenna, ours or blown up
        let (mut w, _) = stage(OpKind::Relay, true);
        let mut c = Command { level: 2, places: vec![Place { kind: PlaceKind::Depot, at: Vec2::splat(10.0), face: 0.0, value: 1.0 }], radio_post: Some(0), ..Default::default() };
        if whole {
            c.take(0);
        } else {
            c.fall(0);
            c.cut = true;
        }
        w.resource_mut::<Battle>().command = Some(c);
        w.insert_resource(land.clone());
        let paid = if whole { rule(&w, "relay_rep") } else { 0 };

        // Act
        for _ in 0..5 {
            w.run_system_once(ops::relay_step).expect("the relay's step runs");
        }

        // Assert
        assert!(w.resource::<CampaignRun>().camp().ops.is_empty(), "the relay is over either way");
        assert_eq!(thanks(&w, "esercito"), (paid, if whole { 2 } else { 0 }), "whole {whole}");
        assert_eq!(thanks(&w, "disertori").0, -paid / 3, "their foes, whole {whole}");
    }
}
