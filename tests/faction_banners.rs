//! The settlements' flags and the Horde's drapes on their stage (design/fazioni.md §3.1 and §5, `campaign::banners`):
//! whose cloth flies, the pole on open ground by the people's place, the drapes flat on the fronts of the houses round
//! it, and the cloth changed when the settlement falls while its stage is played. On the village of the Free Peoples'
//! of a shipped campaign; the amounts are the shipped `factions.flag_*` and `factions.drape_*`.

use std::path::{Path, PathBuf};

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use rustline::{
    campaign::{
        CampaignRun, ScreenMode,
        banners::{self, Banner, HORDE, Hang, holder},
        catalog::Catalog,
        encounters::Encounters,
        new_save,
        region::Camp,
        runsave::{SaveAt, sector_seed},
        sector_stage,
    },
    config::GameConfig,
    content::data::{Content, load},
    horde::sapper::LateProps,
    systems::{
        hittable::{Hittable, PROP_BASE},
        infantry::Infantry,
        obstacles::{Dies, Obstacle, ObstacleDef},
        pathing::NavGrid,
    },
    world::{MapLand, VoxelMap, geography::MapPick, modular},
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn shipped() -> (GameConfig, Content, Catalog) {
    let c = load(&root().join("data")).expect("data/ loads").0;
    let cat = Catalog::from_content(&c);
    (GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads"), c, cat)
}

/// Sector 1 of a campaign held by `f` in state `st`; `orig` whose it was at first.
fn held(cat: &Catalog, f: &str, st: &str, orig: &str) -> Camp {
    let mut c = Camp::new(cat, 7);
    (c.nodes[1].faction, c.nodes[1].st, c.nodes[1].orig) = (Some(f.into()), Some(st.into()), Some(orig.into()));
    c.nodes[1].fin = false;
    c
}

#[test]
fn a_settlement_flies_the_cloth_of_who_holds_it() {
    let (_, _, cat) = shipped();
    assert_eq!(holder(&held(&cat, "coloni", "fiorente", "coloni"), 1).as_deref(), Some("coloni"));
    assert_eq!(holder(&held(&cat, "coloni", "occupato", "coloni"), 1).as_deref(), Some(HORDE), "taken by a siege: the Horde's");
    assert_eq!(holder(&held(&cat, "mercanti", "occupato", "coloni"), 1).as_deref(), Some("mercanti"), "taken by another faction: the taker's");
    assert_eq!(holder(&held(&cat, "coloni", "distrutto", "coloni"), 1), None, "ruins fly nothing");
    let mut none = held(&cat, "coloni", "fiorente", "coloni");
    none.nodes[1].faction = None;
    assert_eq!(holder(&none, 1), None);
    let mut last = held(&cat, "coloni", "fiorente", "coloni");
    last.nodes[1].fin = true;
    assert_eq!(holder(&last, 1), None, "no settlement at the last stand");
}

/// The nodes' names of a model in assets/.
fn nodes(path: &str) -> Vec<String> {
    let b = std::fs::read(root().join("assets").join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let n = u32::from_le_bytes([b[12], b[13], b[14], b[15]]) as usize;
    let j: serde_json::Value = serde_json::from_slice(&b[20..20 + n]).expect("the glb's json");
    j["nodes"].as_array().expect("nodes").iter().filter_map(|x| x["name"].as_str().map(str::to_owned)).collect()
}

#[test]
fn every_faction_and_the_horde_have_their_cloth_on_the_pole_standing_and_fallen() {
    let (cfg, content, cat) = shipped();
    for key in ["bandiera", "bandiera_abbattuta"] {
        let names = nodes(&cfg.tank_model.banners[key]);
        for f in cat.militia.keys().map(String::as_str).chain([HORDE]) {
            assert!(names.iter().any(|n| n == &format!("TELO.{f}")), "{key}: no cloth for {f} in {names:?}");
        }
    }
    for key in ["drappo", "drappo_bruciato"] {
        assert!(!nodes(&cfg.tank_model.banners[key]).is_empty());
    }
    // destroyed whole, each stays in its second state, in no one's way
    for id in ["flag", "drape"] {
        let d = ObstacleDef::of(&content, id).unwrap_or_else(|| panic!("obstacle.{id} in the data"));
        assert!(d.dies == Dies::Wreck && !d.blocks && d.cover == 0, "{id}: {d:?}");
    }
}

/// The first village of the Free Peoples' built on a stage of the shipped campaigns: its campaign, sector, map.
fn village(cfg: &GameConfig, cat: &Catalog) -> (Camp, usize, VoxelMap, MapLand) {
    for seed in 1..=10u32 {
        let camp = Camp::new(cat, seed * 7919 | 1);
        for n in (0..camp.nodes.len()).filter(|&n| camp.nodes[n].faction.as_deref() == Some("coloni") && !camp.nodes[n].fin) {
            let Some(c) = sector_stage(Path::new(&root()), cat, &camp, n).unwrap().filter(|c| c.settle.is_some()) else { continue };
            let (map, land) = modular::generate(cfg, &c, sector_seed(camp.seed, n) as u32, &mut |_| {}).unwrap();
            if land.made.settle.is_some() {
                return (camp, n, map, land);
            }
        }
    }
    panic!("no village in ten campaigns");
}

#[test]
fn a_village_that_falls_on_its_stage_changes_its_cloth_and_the_hordes_drapes_go_up() {
    // Arrange: the village's stage, its people down
    let (cfg, content, cat) = shipped();
    let (mut camp, n, map, land) = village(&cfg, &cat);
    camp.nodes[n].st = Some("fiorente".into());
    camp.nodes[n].orig = Some("coloni".into());
    let place = land.made.settle.map(|s| Vec2::new(s.at[0] as f32, s.at[1] as f32) / 10.0).unwrap();
    let nav = NavGrid::from_map(&map, &cfg.pathing);
    let first_id = PROP_BASE + land.props.len() as u32;
    let run = CampaignRun {
        save: new_save(&cat, camp, None, SaveAt::Sector, n, "light"),
        cat: cat.clone(),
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
    w.insert_resource(cfg.clone());
    w.insert_resource(content);
    w.insert_resource(run);
    w.insert_resource(map);
    w.insert_resource(land);
    w.insert_resource(Infantry { squads: Vec::new(), nav, selected: None, links: Default::default() });
    w.insert_resource(LateProps::default());
    w.insert_resource(Encounters::default());
    let banners = |w: &mut World| -> Vec<(Banner, Obstacle, u32)> { w.query::<(&Banner, &Obstacle, &Hittable)>().iter(w).map(|(b, o, h)| (b.clone(), o.clone(), h.id)).collect() };

    // Act, assert: nothing before the people are down
    w.run_system_once(banners::step).unwrap();
    assert!(banners(&mut w).is_empty());

    // one pole, the Free Peoples' cloth, by their place on the ground, and no drape
    w.resource_mut::<Encounters>().ready = true;
    for _ in 0..3 {
        w.run_system_once(banners::step).unwrap();
    }
    let up = banners(&mut w);
    assert_eq!(up.len(), 1, "{up:?}");
    let (flag, pole, id) = up[0].clone();
    assert_eq!((flag.drape, flag.cloth.as_str(), id), (false, "coloni", first_id));
    let r = |k: &str| cat.r(&format!("factions.{k}")) as f32;
    let far = pole.at.xz().distance(place);
    assert!((r("flag_from_m") - 0.01..=r("flag_to_m") + 0.01).contains(&far), "the pole {far} m off the place");
    let ground = w.resource::<VoxelMap>().ground_at(pole.at.x, pole.at.z).unwrap().ground_m;
    assert!((ground - pole.at.y).abs() <= 0.5, "the pole at {} on ground at {ground}", pole.at.y);

    // the village falls: the same pole flies the Horde's cloth, its drapes on the houses' fronts
    w.resource_mut::<CampaignRun>().save.camp.nodes[n].st = Some("occupato".into());
    for _ in 0..3 {
        w.run_system_once(banners::step).unwrap();
    }
    let now = banners(&mut w);
    let flags: Vec<_> = now.iter().filter(|b| !b.0.drape).collect();
    assert_eq!(flags.len(), 1);
    assert_eq!((flags[0].0.cloth.as_str(), flags[0].1.at), (HORDE, pole.at));
    let drapes: Vec<_> = now.iter().filter(|b| b.0.drape).collect();
    println!("drappi: {}", drapes.len());
    assert!((2..=cat.r("factions.drape_max") as usize).contains(&drapes.len()), "{} drapes", drapes.len());
    let mut ids: Vec<u32> = now.iter().map(|b| b.2).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), now.len(), "each its own id");
    // freed: the drapes come down, the pole flies the Free Peoples' cloth again
    w.resource_mut::<CampaignRun>().save.camp.nodes[n].st = Some("tranquillo".into());
    w.run_system_once(banners::step).unwrap();
    let after = banners(&mut w);
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].0.cloth, "coloni");
}

#[test]
fn the_drapes_hang_on_the_walls_that_look_at_the_place_and_nothing_goes_through_them() {
    let (cfg, _, cat) = shipped();
    let (_, _, map, land) = village(&cfg, &cat);
    let place = land.made.settle.map(|s| Vec2::new(s.at[0] as f32, s.at[1] as f32) / 10.0).unwrap();
    let r = |k: &str| cat.r(&format!("factions.{k}")) as f32;
    let hang = Hang { at: r("drape_up_m"), min: r("drape_up_min_m"), max: r("drape_up_max_m") };

    let found = banners::fronts(&map, &land.buildings, place, r("drape_reach_m"), hang, 9);

    assert!(!found.is_empty());
    assert_eq!(banners::fronts(&map, &land.buildings, place, r("drape_reach_m"), hang, 1).len(), 1, "no more than asked");
    assert!(banners::fronts(&map, &land.buildings, place, 1.0, hang, 9).is_empty(), "only the buildings in reach");
    let solid = |p: Vec3| map.world.get((p.x / map.voxel_m).floor() as i32, (p.y / map.voxel_m).floor() as i32, (p.z / map.voxel_m).floor() as i32).0 != 0;
    for f in &found {
        let out = Vec3::new(f.out.x, 0.0, f.out.y);
        let side = Vec3::new(out.z, 0.0, -out.x) * 0.7;
        for end in [f.at + side, f.at - side] {
            assert!(solid(end - out * 0.1), "the pipe's end on the wall at {end}");
        }
        for y in 0..5 {
            let p = f.at - Vec3::Y * y as f32 * 0.5 + out * 0.2;
            assert!([p + side * 0.8, p, p - side * 0.8].iter().all(|&q| !solid(q)), "nothing through the cloth at {p}");
        }
        let near = land.buildings.iter().find(|b| (b.x0 - 1..=b.x0 + b.w + 1).contains(&(f.at.x as i32)) && (b.z0 - 1..=b.z0 + b.d + 1).contains(&(f.at.z as i32))).expect("on a building");
        let mid = Vec2::new(near.x0 as f32 + near.w as f32 * 0.5, near.z0 as f32 + near.d as f32 * 0.5);
        assert!((place - mid).dot(f.out) > 0.0, "never on the back of a house: {f:?}");
        let up = f.at.y - near.g as f32;
        assert!((hang.min - 0.01..=hang.max + 0.01).contains(&up), "{up} m up");
        // the prop hangs from the wall, its foot at the cloth's lower end
        let p = banners::drape_prop(f);
        assert!(solid(Vec3::from(p.anchor.map(|v| v as f32)) + Vec3::splat(0.5)) || rustline::presentation::props_view::anchor_stands(&map, p.anchor));
        assert!((p.at[1] as f32 + banners::DRAPE_FOOT_M - f.at.y).abs() < 1e-3);
    }
}

#[test]
fn the_pole_stands_on_open_ground_with_room_to_fall() {
    let (cfg, _, _) = shipped();
    let at = Vec2::new(30.0, 30.0);
    let mut nav = NavGrid::flat(60, 1.0);
    // open ground: at the least distance, its cloth's face to the camera
    let face = cfg.camera.start_yaw_deg.to_radians();
    let (p, yaw) = banners::flag_spot(&nav, &cfg.pathing, at, face, 3.0, 14.0).expect("open ground");
    assert!((p.xz().distance(at) - 3.0).abs() < 1e-3);
    assert!((yaw - face).cos().abs() > 0.99, "its cloth broadside to the camera, not edge on");

    // paved all round for eight metres: past it
    for i in 0..nav.made.len() {
        let c = Vec2::new((i % 60) as f32 + 0.5, (i / 60) as f32 + 0.5);
        if c.distance(at) < 8.0 {
            nav.made[i] = 2;
        }
    }
    let (p, yaw) = banners::flag_spot(&nav, &cfg.pathing, at, face, 3.0, 14.0).expect("past the paving");
    assert!(p.xz().distance(at) >= 8.0);
    let side = Vec2::new(yaw.cos(), -yaw.sin());
    for i in 1..=11 {
        let q = p.xz() + side * i as f32 * 0.5;
        assert!(q.distance(at) >= 7.0, "it falls on open ground, not on the paving at {q}");
    }

    // under water: nowhere
    nav.water.fill(1.0);
    assert_eq!(banners::flag_spot(&nav, &cfg.pathing, at, face, 3.0, 14.0), None);
}
