//! The Rats' mech (design/ratti-nuove-unita.md §1.1): two main weapons, one an arm, both laid on the one point; the
//! left button fires the left arm's, the right button the right arm's (with squads picked the right button stays the
//! order); no coax, no troops; each weapon its own reload, heat, rounds and sight. The Jump Jets: a point within 50 m,
//! on free ground wide enough, never a building; over walls and buildings; it crushes the men it lands on, strikes the
//! vehicles there for 300 and takes half of it; back in a minute. The numbers are the shipped ones.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::{self, Content},
    systems::{
        PlayerControls,
        gunnery::Gun,
        hull,
        loadout::{Base, Catalog, Loadout},
        mech::{self, Jump, JumpPhase, MechRules},
        tank::{Ground, Tank},
    },
};

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
    (cfg, content)
}

fn rules() -> MechRules {
    let (_, content) = shipped();
    MechRules::from_content(&content, "mech").expect("the mech's rules")
}

/// A flat field 200 m square, a building's roof (built, 12 m up) on x 120-130, water 3 m deep on z over 170.
struct Field;

impl Ground for Field {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        if !((0.0..=200.0).contains(&x) && (0.0..=200.0).contains(&z)) {
            return None;
        }
        if (120.0..130.0).contains(&x) {
            return Some((12.0, 0.0));
        }
        Some(if z > 170.0 { (-3.0, 3.0) } else { (0.0, 0.0) })
    }
    fn built_top(&self, x: f32, _z: f32) -> bool {
        (120.0..130.0).contains(&x)
    }
}

#[test]
fn the_mech_has_two_arms_no_coax_no_troops_and_its_own_jump_jets() {
    let (_, content) = shipped();
    let r = rules();
    assert!(!r.coax, "no coax");
    assert!((r.jump_range_m - 50.0).abs() < 1e-6 && (r.jump_damage - 300.0).abs() < 1e-6 && (r.jump_self_k - 0.5).abs() < 1e-6);
    for id in ["apc", "light", "mbt", "hovertank", "carro_modulare"] {
        assert!(MechRules::from_content(&content, id).is_none(), "{id} is no mech");
        let cat = Catalog::from_content(&content, id, hull::CONFIG_WEAPON).unwrap();
        assert!(cat.system("jump_jets").is_none(), "{id} cannot mount the Jump Jets");
    }
    let cat = Catalog::from_content(&content, "mech", hull::CONFIG_WEAPON).unwrap();
    let jj = cat.system("jump_jets").expect("the mech mounts them");
    assert!(jj.active && jj.aim_click && jj.aim_n == 1 && (jj.cd - 60.0).abs() < 1e-6, "a click within reach, back in a minute");
    let lo = Loadout::factory(&cat, "c75");
    assert_eq!(lo.systems, ["jump_jets"], "mounted at the start");
    assert_eq!(lo.extra, ["c75"], "a 75 mm on the right arm too");
}

#[test]
fn an_old_loadout_without_a_second_weapon_still_opens() {
    // a loadout saved before the Rats' hulls: no `extra`
    let old = "lv = [0, 0, 0, 0, 0, 0, 0, 1, 0]\nweapon = \"c105\"\nweapons_owned = [\"c75\", \"c105\"]\nsystems = [\"blade\"]\nowned = [\"blade\"]\n";
    let lo: Loadout = toml::from_str(old).expect("it opens");
    assert_eq!((lo.weapon.as_str(), lo.extra.len()), ("c105", 0));
}

#[test]
fn each_arm_has_its_own_weapons_numbers_and_its_own_reload() {
    let (mut cfg, content) = shipped();
    hull::apply(&mut cfg, &content, "mech").unwrap();
    let cat = Catalog::from_content(&content, "mech", hull::CONFIG_WEAPON).unwrap();
    let base = Base::from_config(&cfg);
    let mut lo = Loadout::factory(&cat, "c75");
    lo.weapons_owned.push("c105".into());
    lo.extra = vec!["c105".into()];
    let left = mech::arm_cfg(&cfg, &base, &cat, &lo, &lo.weapon);
    let right = mech::arm_cfg(&cfg, &base, &cat, &lo, &lo.extra[0]);
    assert!(right.damage > left.damage && right.reload_s > left.reload_s, "the 105 on the right, the 75 on the left");
    let (mut gl, mut gr) = (Gun::new(&left, &cfg.shell, 1), Gun::new(&right, &cfg.shell, 2));
    gr.reload = right.reload_s;
    assert_eq!(gl.reload, 0.0, "the left arm's reload is its own");
    gl.reload = 0.5;
    assert!((gr.reload - right.reload_s).abs() < 1e-6, "and the right's its own");
}

#[test]
fn the_right_button_fires_the_right_arm_and_never_the_coax() {
    let mut c = PlayerControls { coax: true, trigger: true, ..default() };
    assert!(mech::take_right(&mut c, true), "the mech: the right button is its right arm");
    assert!(!c.coax && c.trigger, "no coax; the left button still the left arm");
    let mut c = PlayerControls { coax: true, ..default() };
    assert!(!mech::take_right(&mut c, false), "another hull keeps its coax");
    assert!(c.coax);
}

#[test]
fn the_two_arms_fire_from_their_own_sides_at_the_one_point() {
    let (cfg, _) = shipped();
    let r = rules();
    let mut t = Tank::new(&cfg.tank, &Field, Vec2::new(50.0, 50.0), 0.0);
    t.turret_yaw = 0.0;
    let (l, rr) = (mech::arm_tank(&t, &r, -1.0), mech::arm_tank(&t, &r, 1.0));
    let (pl, pr) = (l.pivot(), rr.pivot());
    assert!((pl.distance(pr) - 2.0 * r.arm_x_m).abs() < 1e-4, "the arms {} m apart", 2.0 * r.arm_x_m);
    assert!((pl.y - pr.y).abs() < 1e-4, "side by side across the turret's line");
    assert!(pl.x > pr.x, "facing +z the left arm is at +x");
    assert_eq!((l.turret_yaw, rr.turret_yaw), (t.turret_yaw, t.turret_yaw), "both laid as the turret");
}

#[test]
fn a_jump_lands_only_on_free_wide_ground_within_its_reach() {
    let (cfg, _) = shipped();
    let r = rules();
    let from = Vec2::new(50.0, 50.0);
    assert!(mech::landing_ok(&cfg.tank, &r, &Field, Vec2::new(80.0, 60.0)), "open ground");
    assert!(!mech::landing_ok(&cfg.tank, &r, &Field, Vec2::new(125.0, 60.0)), "never a building");
    assert!(!mech::landing_ok(&cfg.tank, &r, &Field, Vec2::new(119.0, 60.0)), "not wide enough beside the building");
    assert!(!mech::landing_ok(&cfg.tank, &r, &Field, Vec2::new(60.0, 185.0)), "not in deep water");
    assert!(!mech::landing_ok(&cfg.tank, &r, &Field, Vec2::new(199.5, 60.0)), "not off the field");
    assert_eq!(mech::jump_target(&r, from, Vec2::new(50.0, 80.0)), Vec2::new(50.0, 80.0));
    let far = mech::jump_target(&r, from, Vec2::new(50.0, 150.0));
    assert!((far.distance(from) - 50.0).abs() < 1e-4, "a point too far is brought to 50 m");
}

#[test]
fn a_jump_crouches_flies_over_a_building_and_lands_with_its_state_for_the_drawing() {
    let r = rules();
    let (from, to) = (Vec2::new(110.0, 60.0), Vec2::new(140.0, 60.0));
    let mut j = Jump::start(&r, &Field, from, 0.0, to, 0.0);
    assert_eq!(j.phase, JumpPhase::Crouch);
    let mut highest = f32::NEG_INFINITY;
    let mut phases = vec![j.phase];
    let mut t = 0.0;
    while j.phase != JumpPhase::Idle && t < 10.0 {
        let s = j.state();
        assert!((0.0..=1.0).contains(&s.frac), "frac {}", s.frac);
        if let Some((p, y)) = j.pose()
            && (120.0..130.0).contains(&p.x)
        {
            highest = highest.max(y);
        }
        j.tick(&r, 1.0 / 60.0);
        t += 1.0 / 60.0;
        if phases.last() != Some(&j.phase) {
            phases.push(j.phase);
        }
    }
    assert_eq!(phases, [JumpPhase::Crouch, JumpPhase::Flight, JumpPhase::Land, JumpPhase::Idle]);
    assert!(highest > 12.0 + 1.0, "over the 12 m roof: {highest}");
    assert!(t < r.crouch_s + r.flight_s + r.land_s + 0.1);
}

#[test]
fn landing_crushes_the_men_strikes_the_vehicles_and_hurts_the_mech_by_half() {
    let r = rules();
    let at = Vec2::new(100.0, 100.0);
    let men = [Vec2::new(100.5, 100.0), Vec2::new(101.0, 101.0), Vec2::new(110.0, 100.0)];
    assert_eq!(mech::crushed(&r, at, men.iter().copied()), [0, 1], "the men under it, not the one 10 m off");
    let vehicles = [(7u32, Vec2::new(102.0, 100.0), 2.0), (8, Vec2::new(120.0, 100.0), 2.0)];
    let hit = mech::struck(&r, at, vehicles.iter().copied());
    assert_eq!(hit, [7]);
    assert!((mech::self_damage(&r, hit.len()) - 150.0).abs() < 1e-6, "half of 300");
    assert_eq!(mech::self_damage(&r, 0), 0.0, "landing on nobody costs nothing");
}

#[test]
fn picking_a_weapon_in_the_workshop_puts_the_old_one_on_the_right_arm() {
    let (_, content) = shipped();
    let cat = Catalog::from_content(&content, "mech", hull::CONFIG_WEAPON).unwrap();
    let mut lo = Loadout::factory(&cat, "c75");
    let mut scrap = 100_000;
    lo.equip_weapon(&cat, "c105", &mut scrap).unwrap();
    assert_eq!((lo.weapon.as_str(), lo.extra.as_slice()), ("c105", &["c75".to_string()][..]), "the 105 on the left, the 75 on the right");
    lo.equip_weapon(&cat, "c75", &mut scrap).unwrap();
    assert_eq!((lo.weapon.as_str(), lo.extra.as_slice()), ("c75", &["c105".to_string()][..]), "the arms change sides");
    // any of the weapons on either arm, two heavy ones too (§1: «due, anche diverse, una per braccio»)
    lo.equip_weapon(&cat, "railgun", &mut scrap).unwrap();
    assert_eq!((lo.weapon.as_str(), lo.extra.as_slice()), ("railgun", &["c75".to_string()][..]));
    lo.equip_weapon(&cat, "howitzer", &mut scrap).unwrap();
    assert_eq!((lo.weapon.as_str(), lo.extra.as_slice()), ("howitzer", &["railgun".to_string()][..]), "two heavy ones, one on each arm");
    assert!(lo.weapons_owned.iter().any(|w| w == "railgun"), "the railgun stays owned");
    // the hulls of before: one weapon, nothing else carried
    let cat = Catalog::from_content(&content, "light", hull::CONFIG_WEAPON).unwrap();
    let mut lo = Loadout::factory(&cat, "c75");
    lo.equip_weapon(&cat, "c105", &mut scrap).unwrap();
    assert!(lo.extra.is_empty());
}
