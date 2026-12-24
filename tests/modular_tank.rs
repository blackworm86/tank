//! The Rats' modular tank (design/ratti-nuove-unita.md §1.3): up to three main weapons, one in use; the Sistema d'arma
//! robotizzato passes to the next one in battle too, back in 10 s; each weapon keeps its own rounds and state. And the
//! rule for the three Rats' hulls: every one of the 21 main weapons mounts on each of them.

use std::path::PathBuf;

use rustline::{
    config::GameConfig,
    content::data::{self, Content},
    systems::{
        arsenal::{self, Stash, Swap, SwapRules},
        gunnery::Gun,
        hull,
        loadout::{Base, Catalog, Loadout},
        mech,
    },
};

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
    (cfg, content)
}

fn modular() -> (Content, Catalog) {
    let (_, content) = shipped();
    let cat = Catalog::from_content(&content, "carro_modulare", hull::CONFIG_WEAPON).unwrap();
    (content, cat)
}

#[test]
fn the_modular_tank_carries_two_reserves_and_its_robot_arm_is_its_own() {
    let (content, cat) = modular();
    assert_eq!(cat.extra_max, 2, "three weapons in all");
    let arm = cat.system("robot_arm").expect("its Sistema d'arma robotizzato");
    assert!(arm.active && (arm.cd - 10.0).abs() < 1e-6, "a key, back in 10 s");
    assert_eq!(Loadout::factory(&cat, "c75").systems, ["robot_arm"], "mounted at the start");
    let r = SwapRules::from_content(&content, "carro_modulare").expect("its swap");
    assert!(r.swap_s > 0.0 && r.swap_s <= arm.cd);
    for id in ["apc", "light", "mbt", "mech", "hovertank"] {
        let c = Catalog::from_content(&content, id, hull::CONFIG_WEAPON).unwrap();
        assert!(c.system("robot_arm").is_none(), "{id} has no robot arm");
        assert!(SwapRules::from_content(&content, id).is_none());
    }
}

#[test]
fn three_weapons_picked_in_the_workshop_one_in_use_two_in_reserve() {
    let (_, cat) = modular();
    let mut lo = Loadout::factory(&cat, "c75");
    let mut scrap = 100_000;
    for w in ["c105", "hv"] {
        lo.equip_weapon(&cat, w, &mut scrap).unwrap();
    }
    assert_eq!((lo.weapon.as_str(), lo.extra.clone()), ("hv", vec!["c105".to_string(), "c75".to_string()]));
    lo.equip_weapon(&cat, "c120", &mut scrap).unwrap();
    assert_eq!((lo.weapon.as_str(), lo.extra.clone()), ("c120", vec!["hv".to_string(), "c105".to_string()]), "three at most");
    assert!(lo.weapons_owned.iter().any(|w| w == "c75"), "the one left off stays owned");
    // the heavy ones too: the modular tank has no arms
    lo.equip_weapon(&cat, "railgun", &mut scrap).unwrap();
    lo.equip_weapon(&cat, "howitzer", &mut scrap).unwrap();
    assert_eq!((lo.weapon.as_str(), lo.extra.clone()), ("howitzer", vec!["railgun".to_string(), "c120".to_string()]));
}

#[test]
fn the_robot_arm_passes_to_the_next_weapon_round_the_three_with_its_state() {
    let (content, cat) = modular();
    let r = SwapRules::from_content(&content, "carro_modulare").unwrap();
    let mut lo = Loadout::factory(&cat, "c75");
    lo.weapons_owned.extend(["c105".to_string(), "hv".to_string()]);
    lo.extra = vec!["c105".into(), "hv".into()];
    let mut s = Swap::start(&lo, &r).expect("a reserve to pass to");
    assert_eq!((s.state().from.as_str(), s.state().to.as_str(), s.state().frac), ("c75", "c105", 0.0));
    let mut done = false;
    let mut t = 0.0;
    while !done {
        done = s.tick(1.0 / 60.0);
        t += 1.0 / 60.0;
        assert!((0.0..=1.0).contains(&s.state().frac));
    }
    assert!((t - r.swap_s).abs() < 0.05, "{t} s");
    arsenal::rotate(&mut lo, &s.to);
    assert_eq!((lo.weapon.as_str(), lo.extra.clone()), ("c105", vec!["hv".to_string(), "c75".to_string()]), "the next, the old one last");
    arsenal::rotate(&mut lo, "hv");
    arsenal::rotate(&mut lo, "c75");
    assert_eq!((lo.weapon.as_str(), lo.extra.clone()), ("c75", vec!["c105".to_string(), "hv".to_string()]), "round the three");
    let lone = Loadout::factory(&cat, "c75");
    assert!(Swap::start(&lone, &r).is_none(), "one weapon: nothing to pass to");
}

#[test]
fn each_weapon_keeps_its_own_rounds_and_reload_while_in_reserve() {
    let (cfg, _) = shipped();
    let mut stash = Stash::default();
    let mut g = Gun::new(&cfg.gun, &cfg.shell, 1);
    g.ammo.iter_mut().for_each(|a| *a = 3);
    g.reload = 1.5;
    g.shots = 9;
    stash.put("c75", g.clone());
    assert!(stash.take("c105").is_none(), "a weapon never used: new racks");
    let back = stash.take("c75").expect("the 75's own");
    assert_eq!((back.ammo.clone(), back.reload, back.shots), (g.ammo, 1.5, 9));
    assert!(stash.take("c75").is_none(), "taken once");
}

#[test]
fn every_main_weapon_mounts_on_each_of_the_rats_hulls() {
    let (mut cfg, content) = shipped();
    for h in ["mech", "hovertank", "carro_modulare"] {
        hull::apply(&mut cfg, &content, h).unwrap();
        let cat = Catalog::from_content(&content, h, hull::CONFIG_WEAPON).unwrap();
        let base = Base::from_config(&cfg);
        let ids: Vec<String> = cat.weapons.iter().map(|w| w.id.clone()).collect();
        assert_eq!(ids.len(), 21, "the 21 main weapons");
        for w in &ids {
            let mut lo = Loadout::factory(&cat, "c75");
            let mut scrap = 100_000;
            if w != "c75" {
                lo.equip_weapon(&cat, w, &mut scrap).unwrap_or_else(|e| panic!("{h} {w}: {e}"));
            }
            assert_eq!(&lo.weapon, w, "{h}: {w} in use");
            let st = lo.stats(&base, &cat);
            assert!(st.live.hp > 0.0, "{h} {w}");
            // the mech's right arm takes every weapon the gun fires
            if h == "mech" && !mech::is_heavy(&cat, w) {
                let g = mech::arm_cfg(&cfg, &base, &cat, &lo, w);
                assert!(g.reload_s > 0.0, "{h}: {w} on the right arm");
            }
        }
    }
}
