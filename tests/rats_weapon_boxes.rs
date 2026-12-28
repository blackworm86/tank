//! The tank screen's weapon boxes for the Desert Rats' hulls carrying more main weapons (design/ratti-nuove-unita.md
//! §1.1, §1.3; the coordinator's task of 2026-12-24, «il menu K per gli scafi con più armi»): the mech's two arms, the
//! modular tank's weapon in use and two reserves; the boxes' rules, the workshop's clicks on the real panel and the
//! choices kept across the save.

use std::path::PathBuf;

use bevy::math::Vec2;
use rustline::{
    campaign::{catalog::Catalog as RunCatalog, run::Carry},
    config::GameConfig,
    content::data::{self, Content},
    presentation::{
        interface::{Pick, UiState},
        paint::Paint,
        tankscreen::{PanelCtx, STD_LEFT, cadence, clear_slot, draw_tank_panel, put_in_slot, slot_label, slot_refuses, slot_weapon, swap_slots, weapon_numbers, weapon_slots},
    },
    systems::{
        hull,
        loadout::{Base, Catalog, Loadout},
    },
};

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
    (cfg, content)
}

fn hull_cat(content: &Content, hull: &str) -> Catalog {
    Catalog::from_content(content, hull, hull::CONFIG_WEAPON).unwrap()
}

#[test]
fn the_mech_has_a_box_for_each_arm_and_either_arm_takes_a_heavy_weapon() {
    // Arrange
    let (_, content) = shipped();
    let cat = hull_cat(&content, "mech");
    let mut lo = Loadout::factory(&cat, hull::CONFIG_WEAPON);
    let mut scrap = 10_000;
    // Act / Assert: two boxes, named by their arm and button
    assert_eq!(weapon_slots(&cat), 2);
    assert_eq!(slot_label(&cat, 0), "Braccio sinistro (clic sinistro)");
    assert_eq!(slot_label(&cat, 1), "Braccio destro (clic destro)");
    // a weapon bought for the right arm goes there, the left keeps its own
    put_in_slot(&mut lo, &cat, 1, "c105", &mut scrap).unwrap();
    assert_eq!((slot_weapon(&lo, 0), slot_weapon(&lo, 1)), (Some("c75"), Some("c105")));
    assert!(scrap < 10_000, "bought");
    // the two arms change places
    swap_slots(&mut lo, &cat, 0, 1).unwrap();
    assert_eq!((lo.weapon.as_str(), lo.extra.as_slice()), ("c105", &["c75".to_string()][..]));
    // a heavy weapon on each arm, two different ones (25421e7e: each arm fires its own)
    let heavy: Vec<&str> = cat.weapons.iter().filter(|w| w.heavy() && w.ported()).map(|w| w.id.as_str()).take(2).collect();
    assert_eq!(heavy.len(), 2, "two heavy weapons in the game");
    assert_eq!(slot_refuses(&cat, 1, cat.weapon(heavy[1]).unwrap()), None, "the right arm takes a heavy one");
    put_in_slot(&mut lo, &cat, 0, heavy[0], &mut scrap).unwrap();
    put_in_slot(&mut lo, &cat, 1, heavy[1], &mut scrap).unwrap();
    assert_eq!((slot_weapon(&lo, 0), slot_weapon(&lo, 1)), (Some(heavy[0]), Some(heavy[1])));
    // and they change arms
    swap_slots(&mut lo, &cat, 0, 1).unwrap();
    assert_eq!((slot_weapon(&lo, 0), slot_weapon(&lo, 1)), (Some(heavy[1]), Some(heavy[0])));
    // a weapon not in the game yet goes nowhere, with the reason the box gives
    if let Some(w) = cat.weapons.iter().find(|w| !w.ported()) {
        assert!(slot_refuses(&cat, 1, w).is_some());
        assert!(put_in_slot(&mut lo, &cat, 1, &w.id, &mut scrap).is_err());
    }
    // the arms never empty
    assert!(clear_slot(&mut lo, &cat, 1).is_err());
}

/// The director, 2026-12-28: «non è possibile installare due armi principali dello stesso tipo sul Mech». Any weapon,
/// a heavy one too, on both arms, bought once.
#[test]
fn the_mech_mounts_the_same_weapon_on_both_arms_bought_once_and_keeps_them_across_the_save() {
    let (_, content) = shipped();
    let cat = hull_cat(&content, "mech");
    for w in cat.weapons.iter().filter(|w| w.ported()) {
        // Arrange: another weapon on both arms, this one not owned
        let mut lo = Loadout::factory(&cat, hull::CONFIG_WEAPON);
        let other = if w.id == "c75" { "c105" } else { "c75" };
        (lo.weapon, lo.extra, lo.weapons_owned) = (other.into(), vec![other.into()], vec![other.into()]);
        let mut scrap = 10_000;
        // Act: on the left arm, then on the right one as well
        put_in_slot(&mut lo, &cat, 0, &w.id, &mut scrap).unwrap();
        let paid = 10_000 - scrap;
        put_in_slot(&mut lo, &cat, 1, &w.id, &mut scrap).unwrap();
        // Assert
        assert_eq!((slot_weapon(&lo, 0), slot_weapon(&lo, 1)), (Some(w.id.as_str()), Some(w.id.as_str())), "{}", w.id);
        assert_eq!((paid, 10_000 - scrap), (w.cost, w.cost), "{}: bought once", w.id);
        assert_eq!(lo.weapons_owned.iter().filter(|o| **o == w.id).count(), 1, "{}: owned once", w.id);
        // two alike do not change places
        let was = lo.clone();
        assert!(swap_slots(&mut lo, &cat, 0, 1).is_err());
        assert_eq!(lo, was);
        // kept across the save (toml, campaign/runsave.rs)
        let carry = Carry { loadout: Some(lo.clone()), ..Carry::fresh(&RunCatalog::from_content(&content)) };
        let back: Carry = toml::from_str(&toml::to_string(&carry).expect("the carry is written")).expect("and read back");
        assert_eq!(back.loadout.as_ref(), Some(&lo), "{}: two alike across the save", w.id);
        // another weapon goes on one arm alone
        put_in_slot(&mut lo, &cat, 1, other, &mut scrap).unwrap();
        assert_eq!((slot_weapon(&lo, 0), slot_weapon(&lo, 1)), (Some(w.id.as_str()), Some(other)), "{}", w.id);
    }
}

#[test]
fn the_left_arms_weapon_clicked_for_the_right_arm_goes_on_both() {
    // Arrange: a 105 on the left arm, a 75 on the right, the choice for the right arm open
    let (cfg, content) = shipped();
    let cat = hull_cat(&content, "mech");
    let mut lo = Loadout::factory(&cat, hull::CONFIG_WEAPON);
    let mut scrap = 10_000;
    put_in_slot(&mut lo, &cat, 0, "c105", &mut scrap).unwrap();
    let mut ui = UiState { pick: Some(Pick::Slot(1)), ..Default::default() };
    // Act
    let at = find(&cfg, &content, &cat, &lo, &ui, "mech", "w:c105");
    frame(&cfg, &content, &cat, &mut lo, &mut ui, &mut scrap, "mech", at, true);
    // Assert
    assert_eq!((slot_weapon(&lo, 0), slot_weapon(&lo, 1)), (Some("c105"), Some("c105")), "{}", ui.msg);
}

#[test]
fn the_modular_tanks_three_boxes_fill_in_order_move_and_empty() {
    // Arrange
    let (_, content) = shipped();
    let cat = hull_cat(&content, "carro_modulare");
    let mut lo = Loadout::factory(&cat, hull::CONFIG_WEAPON);
    let mut scrap = 10_000;
    assert_eq!(weapon_slots(&cat), 3);
    assert_eq!([slot_label(&cat, 0), slot_label(&cat, 1), slot_label(&cat, 2)], ["In tiro", "Riserva 1", "Riserva 2"]);
    assert_eq!(slot_weapon(&lo, 1), None, "no reserve at first");
    // Act: a weapon put in the second reserve while the first is empty lands first in the round
    put_in_slot(&mut lo, &cat, 2, "c105", &mut scrap).unwrap();
    put_in_slot(&mut lo, &cat, 2, "hv", &mut scrap).unwrap();
    // Assert
    assert_eq!(lo.extra, ["c105", "hv"]);
    // moved down (later in the round) and up
    swap_slots(&mut lo, &cat, 1, 2).unwrap();
    assert_eq!(lo.extra, ["hv", "c105"]);
    swap_slots(&mut lo, &cat, 0, 1).unwrap();
    assert_eq!((lo.weapon.as_str(), lo.extra.as_slice()), ("hv", &["c75".to_string(), "c105".to_string()][..]));
    // a weapon chosen for a box while it sits in another changes place with that box's
    put_in_slot(&mut lo, &cat, 2, "hv", &mut scrap).unwrap();
    assert_eq!((lo.weapon.as_str(), lo.extra.as_slice()), ("c105", &["c75".to_string(), "hv".to_string()][..]));
    // a reserve empties, the weapon stays owned; the weapon in use never empties
    clear_slot(&mut lo, &cat, 1).unwrap();
    assert_eq!(lo.extra, ["hv"]);
    assert!(lo.weapons_owned.iter().any(|w| w == "c75"));
    assert!(clear_slot(&mut lo, &cat, 0).is_err());
    assert!(swap_slots(&mut lo, &cat, 0, 2).is_err(), "the weapon in use does not move to an empty reserve");
}

/// The workshop's panel as the game draws it (workshop.rs: the tab "Mezzo" of a 1280 x 720 window), one frame with the
/// mouse at `at` and the left button down there or not; returns the zone under the mouse.
#[allow(clippy::too_many_arguments)]
fn frame(cfg: &GameConfig, content: &Content, cat: &Catalog, lo: &mut Loadout, ui: &mut UiState, scrap: &mut i32, hull: &str, at: Vec2, click: bool) -> Option<String> {
    let mut p = Paint::default();
    p.begin(1280.0, 720.0, Some(at), click);
    let mut ammo = vec![10; cfg.shell.len()];
    let mut c = PanelCtx {
        cat,
        lo,
        base: Base::from_config(cfg),
        scrap,
        ammo: &mut ammo,
        loaded: 0,
        shells: &cfg.shell,
        content: Some(content),
        hp: None,
        ui,
        live: true,
        stock: Vec::new(),
        charge: (&cfg.damage, [1.0, 1.0, 1.0]),
        hull: hull.to_string(),
    };
    let (x0, y0, pw, ph) = (30.0, 24.0, p.w - 60.0, p.h - 48.0);
    draw_tank_panel(&mut p, &mut c, x0, pw, y0 + 92.0, y0 + ph - 44.0);
    c.ui.hot.clone()
}

/// Where on the panel the mouse finds zone `zone` (the panel's own hover zones), scanning it.
fn find(cfg: &GameConfig, content: &Content, cat: &Catalog, lo: &Loadout, ui: &UiState, hull: &str, zone: &str) -> Vec2 {
    for y in (100..560).step_by(6) {
        for x in (30..1250).step_by(8) {
            let at = Vec2::new(x as f32, y as f32);
            let (mut lo, mut ui, mut scrap) = (lo.clone(), ui.clone(), 0);
            if frame(cfg, content, cat, &mut lo, &mut ui, &mut scrap, hull, at, false).as_deref() == Some(zone) {
                return at + Vec2::new(4.0, 3.0);
            }
        }
    }
    panic!("{zone} is nowhere on the panel");
}

#[test]
fn a_click_on_the_right_arms_box_then_on_a_weapon_mounts_it_there() {
    // Arrange
    let (cfg, content) = shipped();
    let cat = hull_cat(&content, "mech");
    let mut lo = Loadout::factory(&cat, hull::CONFIG_WEAPON);
    let mut ui = UiState::default();
    let mut scrap = 10_000;
    // Act: the right arm's box clicked opens its choice
    let at = find(&cfg, &content, &cat, &lo, &ui, "mech", "slot:1");
    frame(&cfg, &content, &cat, &mut lo, &mut ui, &mut scrap, "mech", at, true);
    // Assert
    assert_eq!(ui.pick, Some(Pick::Slot(1)), "the choice for the right arm open");
    // Act: the 105 clicked in the choice
    let at = find(&cfg, &content, &cat, &lo, &ui, "mech", "w:c105");
    frame(&cfg, &content, &cat, &mut lo, &mut ui, &mut scrap, "mech", at, true);
    // Assert: on the right arm, the left unchanged, the choice shut
    assert_eq!((slot_weapon(&lo, 0), slot_weapon(&lo, 1)), (Some("c75"), Some("c105")), "{}", ui.msg);
    assert_eq!(ui.pick, None);
}

#[test]
fn a_heavy_weapon_clicked_for_the_right_arm_goes_there_and_the_left_keeps_its_own() {
    // Arrange: the choice for the right arm open
    let (cfg, content) = shipped();
    let cat = hull_cat(&content, "mech");
    let mut lo = Loadout::factory(&cat, hull::CONFIG_WEAPON);
    let mut ui = UiState { pick: Some(Pick::Slot(1)), ..Default::default() };
    let mut scrap = 10_000;
    let heavy = cat.weapons.iter().find(|w| w.heavy() && w.ported()).expect("a heavy weapon in the game").id.clone();
    // Act
    let at = find(&cfg, &content, &cat, &lo, &ui, "mech", &format!("w:{heavy}"));
    frame(&cfg, &content, &cat, &mut lo, &mut ui, &mut scrap, "mech", at, true);
    // Assert
    assert_eq!((slot_weapon(&lo, 0), slot_weapon(&lo, 1)), (Some("c75"), Some(heavy.as_str())), "{}", ui.msg);
}

#[test]
fn the_modular_tanks_down_key_moves_its_first_reserve_later() {
    // Arrange: two reserves
    let (cfg, content) = shipped();
    let cat = hull_cat(&content, "carro_modulare");
    let mut lo = Loadout::factory(&cat, hull::CONFIG_WEAPON);
    let mut scrap = 10_000;
    put_in_slot(&mut lo, &cat, 1, "c105", &mut scrap).unwrap();
    put_in_slot(&mut lo, &cat, 2, "hv", &mut scrap).unwrap();
    let mut ui = UiState::default();
    // Act: the first reserve's box found (its top left corner: the scan goes down from the top), then its "↓" key on
    // the box's top line, right of its name
    let at = find(&cfg, &content, &cat, &lo, &ui, "carro_modulare", "slot:1");
    let mut hit = false;
    for dx in (0..240).step_by(4) {
        let mut l2 = lo.clone();
        let mut u2 = ui.clone();
        let key = Vec2::new(at.x + dx as f32, at.y + 6.0);
        frame(&cfg, &content, &cat, &mut l2, &mut u2, &mut scrap, "carro_modulare", key, true);
        if l2.extra == ["hv", "c105"] {
            (lo, ui, hit) = (l2, u2, true);
            break;
        }
    }
    // Assert
    assert!(hit, "a key on the first reserve's box moves it after the second: {:?} ({})", lo.extra, ui.msg);
    assert_eq!(lo.weapon, "c75", "the weapon in use unchanged");
}

#[test]
fn the_weapons_in_the_boxes_are_kept_across_the_save() {
    // Arrange: the modular tank with its order of three, as the run carries it from sector to sector
    let (_, content) = shipped();
    let cat = hull_cat(&content, "carro_modulare");
    let mut lo = Loadout::factory(&cat, hull::CONFIG_WEAPON);
    let mut scrap = 10_000;
    put_in_slot(&mut lo, &cat, 1, "hv", &mut scrap).unwrap();
    put_in_slot(&mut lo, &cat, 2, "c105", &mut scrap).unwrap();
    let carry = Carry { loadout: Some(lo.clone()), ..Carry::fresh(&RunCatalog::from_content(&content)) };
    // Act: written and read back as the save does (toml, campaign/runsave.rs)
    let back: Carry = toml::from_str(&toml::to_string(&carry).expect("the carry is written")).expect("and read back");
    // Assert: the weapon in use and the reserves, in their order
    let got = back.loadout.expect("the loadout kept");
    assert_eq!((got.weapon.as_str(), got.extra.as_slice()), ("c75", &["hv".to_string(), "c105".to_string()][..]));
    assert_eq!(got, lo);
}

#[test]
fn every_weapon_boxs_words_fit_the_box() {
    // Arrange: the left column is 226 wide (tankscreen.rs), a box's words start 8 in and keep 8 off the right edge
    let (_, content) = shipped();
    let room = 226.0 - 16.0;
    for hull in ["mech", "carro_modulare"] {
        let cat = hull_cat(&content, hull);
        for i in 0..weapon_slots(&cat) {
            // Act / Assert: the box's name at 13 px
            let l = slot_label(&cat, i);
            assert!(Paint::measure(&l, 13.0, false) <= room, "{hull} box {i}: «{l}» is {:.0} px", Paint::measure(&l, 13.0, false));
        }
        // and every weapon's numbers line under its name
        for w in &cat.weapons {
            let n = weapon_numbers(&cat, w);
            assert!(Paint::measure(&n, 13.0, false) <= room, "{hull} {}: «{n}» is {:.0} px", w.id, Paint::measure(&n, 13.0, false));
        }
    }
}

#[test]
fn the_mech_has_no_coax_to_raise_and_walks_on_legs_the_hovertank_on_its_cushion() {
    // Arrange / Act: the coordinator, 2026-12-24 («il mech ha due armi principali al posto di principale e coassiale»;
    // «Cingoli e ruote su un mezzo con le gambe»)
    let (cfg, content) = shipped();
    let mech = hull_cat(&content, "mech");
    let hover = hull_cat(&content, "hovertank");
    let light = hull_cat(&content, "light");
    // Assert: the catalogue
    assert!(mech.std_def("coax").is_none(), "the mech has no Coassiale in its workshop");
    assert_eq!(mech.std_def("tracks").map(|s| s.short.as_str()), Some("Gambe"));
    assert_eq!(hover.std_def("tracks").map(|s| s.short.as_str()), Some("Cuscino d'aria"));
    assert!(hover.std_def("coax").is_some(), "the hovertank keeps its coax");
    assert_eq!(light.std_def("tracks").map(|s| s.short.as_str()), Some("Cingoli e ruote"));
    // Assert: the panel, where the left column holds one box fewer and none is the coax's
    let lo = Loadout::factory(&mech, hull::CONFIG_WEAPON);
    let ui = UiState::default();
    let mut zones = Vec::new();
    for y in (100..560).step_by(6) {
        for x in (30..1250).step_by(8) {
            let (mut lo, mut ui, mut scrap) = (lo.clone(), ui.clone(), 0);
            if let Some(z) = frame(&cfg, &content, &mech, &mut lo, &mut ui, &mut scrap, "mech", Vec2::new(x as f32, y as f32), false) {
                if z.starts_with("std:") && !zones.contains(&z) {
                    zones.push(z);
                }
            }
        }
    }
    assert!(!zones.iter().any(|z| z == "std:coax"), "no Coassiale box on the mech's panel: {zones:?}");
    let shown = STD_LEFT.iter().filter(|id| zones.iter().any(|z| z == &format!("std:{id}"))).count();
    assert_eq!(shown, STD_LEFT.len() - 1, "the other left boxes stay: {zones:?}");
}

#[test]
fn a_weapon_that_fires_while_held_says_continuo_not_a_reload_of_nothing() {
    // Arrange: the shipped laser (reload 0) and flamethrower (reload 0.08)
    let (_, content) = shipped();
    let cat = hull_cat(&content, "light");
    let laser = cat.weapon("laser").expect("the laser is in the data");
    let flamer = cat.weapon("flamer").expect("the flamethrower is in the data");
    let c75 = cat.weapon("c75").expect("the 75 is in the data");
    // Act
    let (box_laser, box_c75) = (weapon_numbers(&cat, laser), weapon_numbers(&cat, c75));
    let (det_laser, det_flamer) = (cadence(&cat, &laser.kind, laser.reload_s, true), cadence(&cat, &flamer.kind, flamer.reload_s, true));
    // Assert
    assert!(box_laser.contains("continuo") && !box_laser.contains("ricarica"), "{box_laser}");
    assert!(box_c75.contains("ricarica 3.0 s"), "{box_c75}");
    assert!(det_laser.starts_with("continuo, si scalda in ") && det_laser.ends_with(" s"), "{det_laser}");
    assert!(det_flamer.starts_with("continuo, fiamma per "), "{det_flamer}");
}
