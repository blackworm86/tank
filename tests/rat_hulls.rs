//! The Rats' three hulls beside the three of before (design/ratti-nuove-unita.md §1 and §5; src/systems/hull.rs): all
//! six picked at a campaign's start, each with its Italian name, slots, troops by bay level, plates, model and wreck;
//! the three hulls of before not changed by a single number.

use std::path::PathBuf;

use rustline::{
    campaign::{catalog::Catalog as CampCat, region::Camp, runsave},
    config::GameConfig,
    content::data::{self, Content},
    systems::{
        hull::{self, HULL_IDS, HullDef},
        loadout::{Base, Catalog, Loadout, std_index},
    },
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn shipped() -> (GameConfig, Content) {
    let cfg = GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root().join("data")).expect("data/ loads").0;
    (cfg, content)
}

const RATS: [&str; 3] = ["mech", "hovertank", "carro_modulare"];

/// The seats with the bay at level 0, 1, 2 and 3, on the hull's first vehicle.
fn seats_by_bay(cfg: &GameConfig, content: &Content, id: &str) -> Vec<u32> {
    let mut c = cfg.clone();
    let h = hull::apply(&mut c, content, id).unwrap();
    let cat = Catalog::from_content(content, id, hull::CONFIG_WEAPON).unwrap();
    let base = Base::from_config(&c);
    (0..=3)
        .map(|n| {
            let mut l = Loadout::factory(&cat, &h.weapon);
            l.lv[std_index("bay").unwrap()] = n;
            l.stats(&base, &cat).seats
        })
        .collect()
}

#[test]
fn six_hulls_in_the_title_order_the_rats_after_the_three_of_before() {
    assert_eq!(HULL_IDS, ["apc", "light", "mbt", "mech", "hovertank", "carro_modulare"]);
    let (_, content) = shipped();
    assert_eq!(HullDef::all(&content).len(), 6, "every hull reads from the data");
    let open = content.rule("campaign", "all_hulls_open").and_then(|v| v.as_integer().or_else(|| v.as_float().map(|f| f as i64)));
    assert_eq!(open, Some(1), "all of them open at the start (the director, 2026-12-23)");
}

#[test]
fn each_rat_hull_has_its_italian_name_slots_troops_and_plates() {
    let (cfg, content) = shipped();
    let want = [("mech", "Mech bipede", 4, vec![0, 0, 0, 0]), ("hovertank", "Hovertank d'assalto", 4, vec![0, 2, 4, 6]), ("carro_modulare", "Carro modulare", 6, vec![2, 4, 6, 8])];
    for (id, name, slots, seats) in want {
        let h = HullDef::from_content(&content, id).unwrap();
        assert_eq!(h.name, name, "{id}");
        assert_eq!(hull::hull_name(id), name, "{id}: the save's line names it too");
        assert!(!h.short.starts_with("hull.") && !h.desc.is_empty() && !h.desc[0].starts_with("hull."), "{id}: short name and description in the locale");
        let cat = Catalog::from_content(&content, id, hull::CONFIG_WEAPON).unwrap();
        assert_eq!(cat.slots, slots, "{id}: slots");
        assert_eq!(seats_by_bay(&cfg, &content, id), seats, "{id}: troops by bay level 0-3");
        assert!(content.entry("armour", &h.armour).is_some(), "{id}: its plates");
    }
    // the mech's bay cannot be raised: it carries no one
    let cat = Catalog::from_content(&content, "mech", hull::CONFIG_WEAPON).unwrap();
    assert_eq!(Loadout::factory(&cat, "c75").std_cost(&cat, "bay"), None, "the mech's bay is not for sale");
    let cat = Catalog::from_content(&content, "hovertank", hull::CONFIG_WEAPON).unwrap();
    assert!(Loadout::factory(&cat, "c75").std_cost(&cat, "bay").is_some(), "the hovertank's is");
    // «poco corazzato»: the modular tank's front is thinner than every tank's, the APC aside
    let front = |id: &str| {
        let mut c = cfg.clone();
        hull::apply(&mut c, &content, id).unwrap();
        c.combat.own_mm[0]
    };
    for other in ["light", "mbt", "mech", "hovertank"] {
        assert!(front("carro_modulare") < front(other), "the modular tank's front under the {other}'s");
    }
}

#[test]
fn each_rat_hull_draws_its_own_model_and_leaves_its_own_wreck() {
    let (cfg, content) = shipped();
    for id in RATS {
        let mut c = cfg.clone();
        hull::apply(&mut c, &content, id).unwrap();
        assert_eq!(c.tank_model.model, format!("models/ratti_{id}.glb"), "{id}: its model");
        let wreck = format!("models/ratti_{id}_distrutto.glb");
        assert_eq!(c.tank_model.wrecks.get(id), Some(&wreck), "{id}: its wreck");
        for p in [&c.tank_model.model, &wreck] {
            assert!(root().join("assets").join(p).is_file(), "{p} on disk");
        }
    }
    for id in ["apc", "light", "mbt"] {
        assert!(!cfg.tank_model.wrecks.contains_key(id), "{id} keeps its blast");
    }
}

#[test]
fn a_rat_hull_whose_starting_module_is_not_made_yet_leaves_its_slot_empty() {
    let (_, content) = shipped();
    for id in RATS {
        let cat = Catalog::from_content(&content, id, hull::CONFIG_WEAPON).unwrap();
        let l = Loadout::factory(&cat, "c75");
        assert!(l.systems.iter().all(|s| cat.system(s).is_some()), "{id}: only systems that exist are mounted");
        assert_eq!(cat.hull_start.len(), 1, "{id}: its one starting module is named in the data");
    }
}

/// What a hull puts on the tank and its loadout, written out: the numbers the three hulls of before must keep.
fn snapshot(cfg: &GameConfig, content: &Content, id: &str) -> String {
    let mut c = cfg.clone();
    let h = hull::apply(&mut c, content, id).unwrap();
    let t = &c.tank;
    let cat = Catalog::from_content(content, id, hull::CONFIG_WEAPON).unwrap();
    let l = Loadout::factory(&cat, &h.weapon);
    let s = l.stats(&Base::from_config(&c), &cat);
    format!(
        "{id}: {h:?}\n  tank {:.4} {:.4} {:.4} ford {:.3} {:.3} {:.3} {} {:.3} {:.3}\n  hp {:.3} own_mm {:?} model {} tag {} aim {:.4} notice {:?}\n  cat slots {} weight {:.3} seats {} start {:?} name {} short {}\n  stats seats {} slots {} sight {:.2} hp {:.3} speed {:.4} turn {:.4} armor {:?} systems {:?} seats_by_bay {:?}",
        t.speed_m_s,
        t.reverse_m_s,
        t.turn_deg_s,
        t.ford_depth_m,
        t.ford_slow,
        t.deep_water_m,
        t.swims,
        t.swim_slow,
        t.swim_draft_m,
        c.combat.tank_hp,
        c.combat.own_mm,
        c.tank_model.model,
        c.tank_model.weapon_tag,
        c.gun.aim_time_s,
        c.ai.perception.notice_target_k.last(),
        cat.slots,
        cat.hull_weight_k,
        cat.hull_seats,
        cat.hull_start,
        cat.hull_name,
        cat.hull_short,
        s.seats,
        s.slots,
        s.sight,
        s.live.hp,
        s.live.speed,
        s.live.turn,
        s.live.armor,
        l.systems,
        seats_by_bay(cfg, content, id),
    )
}

#[test]
fn the_three_hulls_of_before_keep_every_number() {
    let (cfg, content) = shipped();
    let got: String = ["apc", "light", "mbt"].iter().map(|id| snapshot(&cfg, &content, id) + "\n").collect();
    let path = root().join("tests/fixtures/old_hulls.txt");
    if std::env::var_os("RUSTLINE_WRITE_FIXTURE").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &got).unwrap();
    }
    let want = std::fs::read_to_string(&path).expect("tests/fixtures/old_hulls.txt, written on the code before the Rats' hulls");
    assert_eq!(got.replace("\r\n", "\n"), want.replace("\r\n", "\n"));
}

#[test]
fn a_run_saved_on_a_rat_hull_opens_again_on_it() {
    let (_, content) = shipped();
    let cat = CampCat::from_content(&content);
    let camp = Camp::new(&cat, 7);
    let save = rustline::campaign::new_save(&cat, camp, None, runsave::SaveAt::Sector, 0, "carro_modulare");
    let dir = std::env::temp_dir().join(format!("rustline-rat-save-{}", std::process::id()));
    let path = dir.join("run.toml");
    runsave::write_save(&path, &save).unwrap();
    let back = runsave::load_save(&path);
    let _ = std::fs::remove_dir_all(&dir);
    let back = back.expect("it opens");
    assert_eq!(back.hull, "carro_modulare");
    assert_eq!(back.sum.hull, "Carro modulare");
}
