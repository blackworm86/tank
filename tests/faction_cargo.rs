//! «Il carico rubato» (design/fazioni.md §4.1, thread 5 of step F3): the cargo of the Horde's convoy of supplies is
//! the merchants'. Its truck taken on the stage, their friends give it back (50 scrap of ransom, +15 with them), the
//! others keep it (70 scrap, a crate of rounds when rounds are counted, -10 with them), and the Free Peoples, the
//! merchants' foes, take a third of the change the other way. The convoy's own system run for several steps on a small
//! flat map, the truck stopped by the tank with nobody left to guard it: paid once. The values are the design's.

use std::path::PathBuf;

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    campaign::{
        CampaignRun, ScreenMode,
        catalog::Catalog,
        convoy::{self, Convoy, End, TRUCK_TITLE},
        economy::{Scrap, depot_loot},
        factions::rep,
        intel::Intel,
        new_save,
        ops::{Op, OpKind},
        region::Camp,
        runsave::SaveAt,
        sector::SectorPlay,
        squads::SquadLink,
    },
    config::GameConfig,
    content::data::{Content, load},
    horde::{Fleet, Veh, VehDef, drive::Drive},
    systems::{
        combat::Battle,
        hittable::Hittable,
        infantry::{Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::Tank,
    },
    world::{
        VoxelMap,
        brickmap::VoxelWorld,
        damage::DamageProps,
        geography::MapPick,
        materials::{GroundIds, MaterialTable},
    },
};

/// The tests' campaign.
const SEED: u32 = 20_261_222;
/// The ground's height, metres.
const GROUND: f32 = 4.0;
/// The merchants, and their foes.
const MERCHANTS: &str = "mercanti";
const FOES: &str = "coloni";
/// Where the truck stands, half way along its road.
const TRUCK: Vec2 = Vec2::new(32.0, 32.0);

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
}

/// 64 m square of flat dirt.
fn map(cfg: &GameConfig) -> VoxelMap {
    let materials = MaterialTable::new(&cfg.material).expect("the materials");
    let ids = GroundIds::resolve(&materials).expect("the ground's materials");
    let vm = cfg.world.voxel_m;
    let n = (64.0 / vm) as i32;
    let mut world = VoxelWorld::new([n as usize, 64, n as usize], 40_000).expect("the voxels");
    for z in 0..n {
        for x in 0..n {
            for y in 0..(GROUND / vm) as i32 {
                world.set(x, y, z, ids.dirt, 0).expect("a voxel on the map");
            }
        }
    }
    world.commit(0);
    world.flush_skip();
    world.take_changed();
    let props = DamageProps::new(&materials);
    VoxelMap { world, voxel_m: vm, materials, ids, props, zones: Vec::new(), missing: Vec::new(), seed: 0, gen_ms: 0.0 }
}

/// The convoy's truck, whole, standing at [`TRUCK`].
fn truck(c: &Content) -> (VehDef, Veh) {
    let def = VehDef::from_content(c, "truck").expect("the truck in data/");
    let v = Veh {
        kind: 0,
        d: Drive { id: 4, pos: TRUCK, heading: 0.0, rad: def.rad, ..Default::default() },
        y: GROUND,
        vy: GROUND,
        pitch: 0.0,
        roll: 0.0,
        turret_yaw: 0.0,
        hit: Hittable::new(4, &def.id, def.tracked(), def.hp, def.rad, 2.8),
        tier: 2,
        band: None,
        wps: vec![TRUCK],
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
        title: Some(TRUCK_TITLE.into()),
        last_foe: None,
        alert_t: 0.0,
        notice: 0.0,
        notice_rate: 0.0,
        notice_t: 0.0,
    };
    (def, v)
}

/// A stage with the convoy of supplies on its road, its truck unguarded and the tank 5 m from it; the merchants think
/// `standing` of us, everyone else nothing.
fn stage(standing: i32) -> World {
    let (cfg, content) = shipped();
    let cat = Catalog::from_content(&content);
    let mut camp = Camp::new(&cat, SEED);
    camp.rep.clear();
    camp.rep.insert(MERCHANTS.into(), standing);
    let node = camp.cur;
    camp.ops = vec![Op { kind: OpKind::Supply, node, left: 1, known: true, up: false }];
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
    let way = vec![Vec2::new(60.0, 32.0), Vec2::new(4.0, 32.0)];
    let mut play = SectorPlay::default();
    play.convoy = Some(Convoy { kind: Some(OpKind::Supply), way, set_off: true, calm: true, ..Default::default() });
    let (def, v) = truck(&content);
    let mut fleet = Fleet::default();
    (fleet.defs, fleet.vehs) = (vec![def], vec![v]);
    let m = map(&cfg);
    let nav = NavGrid::from_map(&m, &cfg.pathing);
    let man = Soldier::new(0, Vec2::new(5.0, 5.0), GROUND, 0.0, cfg.infantry.hp);
    let inf = Infantry { squads: vec![Squad::new(Side::Player, vec![man])], nav, selected: None, links: Default::default() };
    let mut tank = Tank::spawn(&cfg.tank, &m, m.side_m()).expect("the tank on the map");
    (tank.pos, tank.y, tank.speed) = (TRUCK + Vec2::new(0.0, 5.0), GROUND, 0.0);
    let mut w = World::new();
    w.insert_resource(Battle::new(&cfg.combat, 3));
    w.insert_resource(cfg);
    w.insert_resource(run);
    w.insert_resource(play);
    w.insert_resource(fleet);
    w.insert_resource(inf);
    w.insert_resource(m);
    w.init_resource::<SquadLink>();
    w.init_resource::<Scrap>();
    w.init_resource::<Intel>();
    w.spawn(tank);
    w
}

/// The convoy's system run `n` times.
fn steps(w: &mut World, n: usize) {
    for _ in 0..n {
        w.run_system_once(convoy::step).expect("the convoy's step runs");
    }
}

/// The scrap in hand, and the standing with the merchants and with their foes.
fn told(w: &World) -> (i32, i32, i32) {
    let c = w.resource::<CampaignRun>().camp();
    (w.resource::<Scrap>().0, rep(c, MERCHANTS), rep(c, FOES))
}

/// The merchants' lines on the radio.
fn merchants_lines(w: &World) -> usize {
    let who = w.resource::<CampaignRun>().cat.t("faction.mercanti.short");
    w.resource::<Battle>().radio.iter().filter(|r| r.who == who).count()
}

#[test]
fn the_merchants_friends_are_paid_the_ransom_once_and_their_foes_lose_a_third() {
    // Arrange: just friends enough
    let mut w = stage(30);

    // Act: the truck taken, and the stage goes on
    steps(&mut w, 5);

    // Assert: 50 of ransom, +15, and a third of it off with the Free Peoples
    assert!(matches!(w.resource::<SectorPlay>().convoy.as_ref().and_then(|c| c.end), Some(End::Taken { .. })), "the truck is taken");
    assert_eq!(told(&w), (50, 45, -5), "scrap, the merchants, the Free Peoples");
    assert!(w.resource::<Intel>().wrecks.is_empty(), "given back: no crate of rounds left by it");
    assert_eq!(merchants_lines(&w), 1, "said once");
    assert!(w.resource::<CampaignRun>().camp().ops.is_empty(), "the convoy off the list");
}

#[test]
fn the_others_keep_the_cargo_once_and_the_merchants_foes_gain_a_third() {
    // Arrange: a point short of friends, and hostile
    for standing in [29, -40] {
        let mut w = stage(standing);
        let crates = usize::from(depot_loot(&w.resource::<CampaignRun>().cat).1 > 0);

        // Act
        steps(&mut w, 5);

        // Assert: 70 of scrap, -10, and a third of it to the Free Peoples
        assert_eq!(told(&w), (70, standing - 10, 3), "scrap, the merchants, the Free Peoples, from {standing}");
        assert_eq!(w.resource::<Intel>().wrecks.len(), crates, "a crate of rounds only when rounds are counted");
        assert_eq!(merchants_lines(&w), 1, "said once");
    }
}

#[test]
fn the_cargo_of_a_truck_destroyed_is_nobodys() {
    // Arrange
    let mut w = stage(30);
    w.resource_mut::<Fleet>().vehs[0].hit.hp = 0.0;

    // Act
    steps(&mut w, 5);

    // Assert
    assert_eq!(w.resource::<SectorPlay>().convoy.as_ref().and_then(|c| c.end), Some(End::Destroyed));
    assert_eq!(told(&w), (0, 30, 0), "burnt with it: no scrap, nobody's standing moved");
}
