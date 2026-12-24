//! The Desert Rats' two super specialists in our squads (design/ratti-nuove-unita.md §2, the director 2026-12-23,
//! «Includi subito i ratti» 2026-12-24): the soldier in powered armour (`exo`) and the covert operative (`cloak`).
//! Roles of ours with their approved models and weapons, in the sandbox's squads; the armour runs at 1.5 times our
//! troops' pace with 150% of a soldier's health, his plasma machine gun tears light vehicles and walls; the operative's
//! railgun goes through every cover and even a heavy tank's plates, and his optical camouflage keeps him unseen by the
//! foe beyond a short way until he fires, then seen as anyone for 5 s. A Rats' soldier formed, or one of ours trained,
//! comes at level 1.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::Content,
    systems::{
        armour::{ArmRules, Body, Plates},
        combat::{Battle, Rules, cover_seen},
        hittable::{HitCtx, HitIn, Hittable, hit_body},
        infantry::{Infantry, Side, Soldier, Squad},
        jobs::{JobRules, Power, base_hp, eat_wall, formed, special_training},
        pathing::NavGrid,
        sandbox::TRADES,
        tank::{Ground, Tank},
    },
    world::{VoxelMap, generate_map_with, geography::MapPick},
};

const DT: f32 = 1.0 / 60.0;
const BAND: [Vec2; 3] = [Vec2::new(100.0, 100.0), Vec2::new(101.0, 100.0), Vec2::new(99.0, 100.0)];

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let c = rustline::content::data::load(&root.join("data")).expect("data/ loads").0;
    (cfg, c)
}

fn role(cfg: &GameConfig, id: &str) -> usize {
    cfg.role.iter().position(|r| r.id == id).unwrap_or_else(|| panic!("the role {id}"))
}

#[test]
fn the_two_super_specialists_are_roles_of_ours_with_their_approved_models_in_the_sandbox_squads() {
    // Arrange
    let (cfg, _) = shipped();
    for (id, model) in [("exo", "models/ratti_armatura.glb"), ("cloak", "models/ratti_mimetico.glb")] {
        // Act
        let r = &cfg.role[role(&cfg, id)];
        let fig = cfg.soldier_model.figure(None, false, id);
        // Assert: a role with a rifle's kind of weapon (fired by the fight's rounds), his model, one of the sandbox's trades
        assert!(!r.special, "{id}: his weapon is fired by the fight's rounds");
        assert_eq!(fig.map(|f| f.path), Some(model), "{id}: the approved model");
        assert!(TRADES.iter().any(|(t, _)| *t == id), "{id}: chosen in the sandbox's squads");
    }
}

#[test]
fn the_powered_armour_runs_at_one_and_a_half_times_our_troops_pace_with_150_percent_of_their_health() {
    // Arrange
    let (cfg, c) = shipped();
    let jr = JobRules::from_content(&c);
    let (exo, rifle) = (role(&cfg, "exo"), role(&cfg, "rifle"));
    // Act
    let ours: Vec<&str> = ["rifle", "mg", "scout", "sniper", "medic", "eng", "at", "recruit", "cloak"].to_vec();
    let fastest = ours.iter().map(|id| cfg.role[role(&cfg, id)].speed_k).fold(0.0f32, f32::max);
    let man = formed(&cfg, &jr, "exo", Vec2::ZERO, 0.0, 0.0).expect("a powered armour formed");
    // Assert: 1.5 times the pace of our troops (4.2 m/s), past even the scout; 150% of a soldier's health, at level 1 too
    assert!((cfg.role[exo].speed_k - 1.5 * cfg.role[rifle].speed_k).abs() < 1e-3, "1.5 times a rifleman's pace: {}", cfg.role[exo].speed_k);
    assert!(cfg.role[exo].speed_k > fastest, "faster than any other of ours ({fastest})");
    assert!((base_hp(&cfg, exo) - 1.5 * base_hp(&cfg, rifle)).abs() < 1e-3, "150%: {} of {}", base_hp(&cfg, exo), base_hp(&cfg, rifle));
    for id in ours.iter().filter(|id| **id != "cloak") {
        assert_eq!(base_hp(&cfg, role(&cfg, id)), cfg.infantry.hp, "{id}: a soldier's health, as before");
    }
    let lvl1 = base_hp(&cfg, exo) * jr.rank_k("exo", 1, jr.rank_hp);
    assert!((man.max_hp - lvl1).abs() < 1e-3 && man.hp == man.max_hp, "formed at level 1 with its health: {}", man.max_hp);
}

#[test]
fn one_formed_or_one_of_ours_trained_comes_at_level_1_with_weapon_and_trait_at_once() {
    // Arrange
    let (cfg, c) = shipped();
    let jr = JobRules::from_content(&c);
    let mut ours = Soldier::new(role(&cfg, "rifle"), Vec2::ZERO, 0.0, 0.0, cfg.infantry.hp);
    ours.job.rank = 3;
    ours.hp = cfg.infantry.hp * 0.5;
    // Act
    let formed_op = formed(&cfg, &jr, "cloak", Vec2::ZERO, 0.0, 0.0).expect("an operative formed");
    let refused = special_training(&cfg, &jr, &mut ours.clone(), "rifle");
    let trained = special_training(&cfg, &jr, &mut ours, "exo");
    // Assert: level 1, his levels read; the trained man keeps his share of health; no trade of the tree is a training
    assert_eq!(formed_op.role, role(&cfg, "cloak"));
    assert_eq!((formed_op.job.rank, formed_op.job.gated), (1, true), "level 1, his powers read");
    assert!(trained, "one of ours trained");
    assert_eq!((ours.role, ours.job.rank, ours.job.gated), (role(&cfg, "exo"), 1, true), "now a powered armour at level 1");
    assert!((ours.hp / ours.max_hp - 0.5).abs() < 1e-3, "half his health still: {} of {}", ours.hp, ours.max_hp);
    assert!(!refused, "the special training gives only a super specialist");
}

#[test]
fn the_plasma_tears_a_light_vehicle_and_the_railgun_goes_through_a_heavy_tank() {
    // Arrange
    let (cfg, c) = shipped();
    let ar = ArmRules::from_content(&c);
    let cx = HitCtx { r: &ar, gun: &cfg.gun, combat: &cfg.combat };
    let (plasma, rail) = (&cfg.role[role(&cfg, "exo")], &cfg.role[role(&cfg, "cloak")]);
    // ahead of them (heading 0 faces +z): at their front plates
    let from = Vec3::new(0.0, 1.5, 20.0);
    let hit = |kind: &str, heavy: bool, turret: bool, pen: f32, cal: f32| {
        let pl = Plates::of(&c, kind, turret);
        let body = Body { at: Vec3::new(0.0, 0.0, 0.0), heading: 0.0, turret_yaw: 0.0, rad: 2.0, plates: &pl };
        let mut h = Hittable::new(1, kind, heavy, 1.0e6, 2.0, 2.5);
        hit_body(&cx, &mut h, &body, &HitIn::Bullet { from, damage: 100.0, k: [0.5, 0.5, 0.5], pen, cal }, 1.0, &mut || 0.5).map_or(0.0, |o| o.amt)
    };
    // Act: a rifle round, a plasma bolt and a railgun slug at the front of a buggy and of the Horde's heavy tank
    let (rifle_buggy, plasma_buggy) = (hit("buggy", false, false, 0.0, 0.0), hit("buggy", false, false, plasma.pen_mm, plasma.cal_mm));
    let (rifle_tank, plasma_tank, rail_tank) = (hit("r_tank", true, true, 0.0, 0.0), hit("r_tank", true, true, plasma.pen_mm, plasma.cal_mm), hit("r_tank", true, true, rail.pen_mm, rail.cal_mm));
    // Assert
    assert!(plasma_buggy > rifle_buggy, "the plasma goes through a light vehicle's plates: {plasma_buggy} against a rifle's {rifle_buggy}");
    assert!(plasma.hull_k > 1.0 && plasma.dig_m > 0.0, "heavy harm to vehicles and structures it goes through, and walls");
    assert!(rail_tank > 0.0 && rail_tank > rifle_tank && rail_tank > plasma_tank, "the railgun through a heavy tank's front: {rail_tank} (rifle {rifle_tank}, plasma {plasma_tank})");
}

#[test]
fn no_cover_stops_the_railgun_and_every_other_weapon_keeps_its_cover() {
    // Arrange
    let (cfg, _) = shipped();
    // Act, assert: light and heavy cover as none for the railgun, as they are for the rest
    for id in ["cloak", "exo", "rifle", "sniper", "mg"] {
        let r = &cfg.role[role(&cfg, id)];
        for cover in [0u8, 1, 2] {
            let want = if id == "cloak" { 0 } else { cover };
            assert_eq!(cover_seen(r, cover), want, "{id}, cover {cover}");
        }
    }
}

/// The map of seed 1001 (desert, city): the first built voxel above the ground, as a wall's.
fn a_wall() -> (VoxelMap, IVec3) {
    let (cfg, _) = shipped();
    let pick = MapPick::from_ids(Some("desert"), Some("city"), Some("hills"), Some("open"), None).expect("pick");
    let (map, _) = generate_map_with(&cfg, 1001, &pick).expect("the map generates");
    let [nx, ny, nz] = map.world.dims().map(|n| n as i32);
    let v = (8..ny.min(40))
        .flat_map(|y| (0..nz).step_by(3).flat_map(move |z| (0..nx).step_by(3).map(move |x| IVec3::new(x, y, z))))
        .find(|v| {
            let m = map.world.get(v.x, v.y, v.z).0;
            m != 0 && map.world.is_built(m)
        })
        .expect("a built voxel");
    (map, v)
}

#[test]
fn a_plasma_bolt_eats_a_ball_of_the_wall_it_strikes() {
    // Arrange
    let (cfg, _) = shipped();
    let (mut map, v) = a_wall();
    let r = cfg.role[role(&cfg, "exo")].dig_m;
    let at = (v.as_vec3() + Vec3::splat(0.5)) * map.voxel_m;
    // Act
    let gone = eat_wall(&mut map, at, r);
    // Assert: the voxel struck and some round it gone
    assert!(gone >= 1, "a ball of the wall gone: {gone} voxels");
    assert_eq!(map.world.get(v.x, v.y, v.z).0, 0, "the voxel struck is gone");
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

/// One man of ours of `id` `d` metres ahead of a band of three at rest, his weapon kept (`fires`: false) or not;
/// whether the band has a contact after `secs` seconds.
fn noticed(cfg: &GameConfig, id: &str, d: f32, fires: bool, secs: f32) -> bool {
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let raider = |p: Vec2| {
        let mut m = Soldier::new(0, p, 1.0, 0.0, 1e6);
        m.cool = 1e9;
        m
    };
    let mut ours = Soldier::new(role(cfg, id), BAND[0] + Vec2::new(0.0, d), 1.0, std::f32::consts::PI, 1e6);
    ours.cool = if fires { 0.0 } else { 1e9 };
    let mut inf = Infantry {
        squads: vec![Squad::new(Side::Player, vec![ours]), Squad::new(Side::Raider, BAND.iter().map(|&p| raider(p)).collect())],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, BAND.len(), 2, vec![BAND[0]]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = Vec2::new(195.0, 5.0);
    for _ in 0..(secs / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    b.bands[0].contact.is_some()
}

#[test]
fn the_operative_in_his_camouflage_goes_unseen_where_a_rifleman_is_seen_until_he_fires() {
    // Arrange
    let (cfg, _) = shipped();
    let op = &cfg.role[role(&cfg, "cloak")];
    let d = cfg.ai.sight_m * 0.5;
    assert!(d > cfg.ai.sight_m * op.cloak_k, "beyond his camouflage's reach, well within a raider's sight");
    // Act
    let rifleman = noticed(&cfg, "rifle", d, false, 6.0);
    let hidden = noticed(&cfg, "cloak", d, false, 6.0);
    let fired = noticed(&cfg, "cloak", d, true, 6.0);
    // Assert
    assert!(rifleman, "a rifleman {d} m ahead is seen");
    assert!(!hidden, "the operative in his camouflage {d} m ahead is not");
    assert!(fired, "once he fires he is seen as anyone");
}

#[test]
fn his_camouflage_comes_back_five_seconds_after_his_last_shot() {
    // Arrange
    let (cfg, _) = shipped();
    let (op, rifle) = (&cfg.role[role(&cfg, "cloak")], &cfg.role[role(&cfg, "rifle")]);
    // Act, assert
    assert!((op.cloak_s - 5.0).abs() < 1e-3, "5 s, as the sheet's proposal: {}", op.cloak_s);
    assert!(op.cloaked(None), "not fired yet: in his camouflage");
    assert!(!op.cloaked(Some(op.cloak_s - 0.1)), "just after his shot: seen");
    assert!(op.cloaked(Some(op.cloak_s)), "5 s after: in it again");
    assert!(!rifle.cloaked(None), "a rifleman has none");
}

#[test]
fn a_formed_man_has_no_power_past_level_1() {
    // Arrange
    let (cfg, c) = shipped();
    let jr = JobRules::from_content(&c);
    // Act
    let man = formed(&cfg, &jr, "exo", Vec2::ZERO, 0.0, 0.0).expect("formed");
    // Assert: no power of level 2 or 3 of the trades he joins yet
    assert!(!man.job.has(Power::Flash) && !man.job.has(Power::Grenades) && !man.job.has(Power::AntiInf), "nothing past level 1");
}

/// One man of ours of `id` `d` metres from a raider standing in the open, firing for `secs` seconds: the raider's
/// health left, and the shots our man fired.
fn duel(cfg: &GameConfig, id: &str, d: f32, secs: f32) -> f32 {
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let mut foe = Soldier::new(0, BAND[0], 1.0, 0.0, cfg.enemy.hp);
    foe.cool = 1e9;
    let ours = Soldier::new(role(cfg, id), BAND[0] + Vec2::new(0.0, d), 1.0, std::f32::consts::PI, 1e6);
    let mut inf = Infantry {
        squads: vec![Squad::new(Side::Player, vec![ours]), Squad::new(Side::Raider, vec![foe])],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let mut b = Battle::new(&cfg.combat, 7);
    b.add_band(&cfg.ai, 1, 1, 2, vec![BAND[0]]);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
    tank.pos = Vec2::new(195.0, 5.0);
    for _ in 0..(secs / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    inf.squads[1].soldiers[0].hp.max(0.0)
}

#[test]
fn the_powered_armour_and_the_operative_kill_a_raider_in_the_open() {
    // Arrange
    let (cfg, _) = shipped();
    // Act: the armour at 15 m with his plasma, the operative at 40 m with his railgun (one round in four seconds and
    // a half on a walking man: a few rolls)
    let plasma = duel(&cfg, "exo", 15.0, 8.0);
    let rail = duel(&cfg, "cloak", 40.0, 30.0);
    // Assert
    assert_eq!(plasma, 0.0, "the raider falls to the plasma at 15 m: {plasma} left");
    assert_eq!(rail, 0.0, "the raider falls to the railgun at 40 m: {rail} left");
}

// ---- Stage 2: their powers by level (design/ratti-nuove-unita.md §2 table, design/soldati.md §5) ----

/// The powers a man of `kind` at `level` has open, as names.
fn open(jr: &JobRules, kind: &str, level: u32) -> Vec<Power> {
    let mask = jr.open_mask(kind, level);
    Power::ALL.into_iter().filter(|p| mask & p.bit() != 0).collect()
}

#[test]
fn each_super_specialist_opens_the_powers_of_his_two_trades_each_at_its_own_level() {
    // Arrange
    let (_, c) = shipped();
    let jr = JobRules::from_content(&c);
    // Act + Assert: the §2 table, level by level
    assert_eq!(open(&jr, "exo", 1), [Power::Storm, Power::Suppress], "the armour at level 1");
    assert_eq!(open(&jr, "exo", 2), [Power::Storm, Power::Flash, Power::Suppress, Power::AntiInf], "at level 2");
    assert_eq!(open(&jr, "exo", 3), [Power::Storm, Power::Flash, Power::Grenades, Power::Suppress, Power::AntiInf], "at level 3");
    assert_eq!(open(&jr, "cloak", 1), [Power::Recon, Power::AntiMat], "the operative at level 1");
    assert_eq!(open(&jr, "cloak", 2), [Power::Recon, Power::Binoculars, Power::AntiMat, Power::Fifty], "at level 2");
    assert_eq!(open(&jr, "cloak", 3), [Power::Recon, Power::Binoculars, Power::Thermal, Power::AntiMat, Power::Fifty], "at level 3");
    // the trades they join keep theirs alone
    assert_eq!(open(&jr, "rifle", 3), [Power::Storm, Power::Flash, Power::Grenades]);
    assert_eq!(open(&jr, "sniper", 3), [Power::AntiMat, Power::Fifty]);
}

#[test]
fn his_card_shows_the_keys_of_both_his_trades_locked_until_their_level() {
    // Arrange
    let (cfg, c) = shipped();
    let rows = rustline::presentation::expanded_card::power_rows(&c, &cfg.infantry.orders);
    use rustline::presentation::expanded_card::{KeyState, keys_of};
    // Act
    let exo = keys_of(&rows, "exo", 1, true, |_| None);
    let cloak = keys_of(&rows, "cloak", 2, true, |_| None);
    // Assert
    let state = |keys: &[rustline::presentation::expanded_card::KeyView], id: &str| keys.iter().find(|k| k.id == id).map(|k| k.state);
    let ids = |keys: &[rustline::presentation::expanded_card::KeyView]| keys.iter().map(|k| k.id.clone()).collect::<Vec<String>>();
    assert_eq!(ids(&exo), ["suppress", "anti_inf", "storm", "flash", "grenades"], "the machine gunner's and the rifleman's");
    assert_eq!(ids(&cloak), ["recon", "binoculars", "thermal", "anti_mat", "fifty"], "the scout's and the sniper's");
    assert_eq!(state(&exo, "suppress"), Some(KeyState::Ready), "his suppression from level 1, pressed on his card");
    assert_eq!(state(&exo, "flash"), Some(KeyState::Locked(2)));
    assert_eq!(state(&exo, "grenades"), Some(KeyState::Locked(3)));
    assert_eq!(state(&cloak, "anti_mat"), Some(KeyState::Ready));
    assert_eq!(state(&cloak, "thermal"), Some(KeyState::Locked(3)));
}

/// Our squad at (50, 50): one man of `id` at `level`, his powers read; a raider far off.
fn squad_of(cfg: &GameConfig, jr: &JobRules, id: &str, level: u32) -> Infantry {
    let mut man = Soldier::new(role(cfg, id), Vec2::new(50.0, 50.0), 1.0, 0.0, 1e6);
    (man.job.rank, man.job.gated, man.job.open) = (level, true, jr.open_mask(id, level));
    let mut ours = Squad::new(Side::Player, vec![man]);
    (ours.name, ours.num) = ("Squadra 1".into(), 1);
    let foe = Soldier::new(role(cfg, "r_rifle"), Vec2::new(150.0, 150.0), 1.0, 0.0, 1e6);
    Infantry { squads: vec![ours, Squad::new(Side::Raider, vec![foe])], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

#[test]
fn the_right_click_menu_gives_his_squad_the_specials_of_his_trades_locked_until_their_level() {
    // Arrange
    let (cfg, c) = shipped();
    let jr = JobRules::from_content(&c);
    use rustline::presentation::squad_view::{locked_orders, squad_roles};
    let t = &cfg.infantry.orders;
    // Act
    let exo = squad_of(&cfg, &jr, "exo", 1);
    let cloak = squad_of(&cfg, &jr, "cloak", 1);
    let roles = squad_roles(&cfg, &exo, 0);
    let locked = locked_orders(t, &cfg, &jr, &exo, &[0]);
    let locked_cloak = locked_orders(t, &cfg, &jr, &cloak, &[0]);
    // Assert: the menu takes him for a rifleman and a machine gunner; the flashbang's storm waits for his level 2,
    // the suppression is his at once; the operative's anti-materiel shot too
    assert!(["exo", "rifle", "mg"].iter().all(|r| roles.contains(r)), "{roles:?}");
    assert!(t.rows.iter().any(|r| r.id == "supp_area" && r.for_roles(roles.iter().copied())), "the suppression in his squad's menu");
    assert!(locked.contains(&("storm_flash".to_owned(), 2)), "{locked:?}");
    assert!(!locked.iter().any(|(id, _)| id == "supp_area"), "{locked:?}");
    assert!(!locked_cloak.iter().any(|(id, _)| id == "anti_mat" || id == "recon"), "{locked_cloak:?}");
}

#[test]
fn he_alone_takes_a_power_of_his_trades_pressed_on_his_card_once_his_level_opened_it() {
    // Arrange
    use rustline::systems::orders::{Command, Field, give_man};
    let (cfg, c) = shipped();
    let jr = JobRules::from_content(&c);
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let supp = Command::SuppArea { at: Vec2::new(50.0, 53.0), tip: Vec2::new(50.0, 72.0), face: 0.0 };
    let recon = Command::Recon { at: Vec2::new(80.0, 80.0) };
    // Act
    let exo = give_man(&mut squad_of(&cfg, &jr, "exo", 1), (0, 0), supp, &r, &mut Field::tank(None));
    let cloak = give_man(&mut squad_of(&cfg, &jr, "cloak", 1), (0, 0), recon, &r, &mut Field::tank(None));
    let mut shut = squad_of(&cfg, &jr, "exo", 1);
    shut.squads[0].soldiers[0].job.open = 0;
    let closed = give_man(&mut shut, (0, 0), supp, &r, &mut Field::tank(None));
    let wrong = give_man(&mut squad_of(&cfg, &jr, "exo", 3), (0, 0), recon, &r, &mut Field::tank(None));
    // Assert
    assert!(exo.is_some(), "the armour suppresses a sector, alone");
    assert!(cloak.is_some(), "the operative goes on a reconnaissance, alone");
    assert!(closed.is_none(), "not before his level opens it");
    assert!(wrong.is_none(), "not a power of a trade he does not join");
}

/// The operative with powers `open` on a raider 50 m off behind light cover (a soft top over his feet, on the
/// operative's side); `secs` of his fire. The hit points the raider lost, the covers the rounds chipped.
fn rail_on_cover(open: &[Power], secs: f32) -> (f32, usize) {
    let (cfg, _) = shipped();
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let foe_at = Vec2::new(50.5, 100.5);
    let mut man = Soldier::new(role(&cfg, "cloak"), Vec2::new(50.0, 50.0), 1.0, 0.0, 1e6);
    man.cool = 0.0;
    (man.job.rank, man.job.gated, man.job.open) = (2, true, open.iter().fold(0, |b, p| b | p.bit()));
    let mut foe = Soldier::new(role(&cfg, "r_rifle"), foe_at, 1.0, 0.0, 1e6);
    foe.cool = 1e9;
    let mut inf = Infantry {
        squads: vec![Squad::new(Side::Player, vec![man]), Squad::new(Side::Raider, vec![foe])],
        nav: NavGrid::flat(200, 1.0),
        selected: None,
        links: Default::default(),
    };
    let cell = inf.nav.cell_at(foe_at - Vec2::Y).expect("on the grid");
    let i = inf.nav.idx_of(cell);
    (inf.nav.top[i], inf.nav.made[i]) = (2.0, rustline::systems::pathing::TOP_SOFT);
    let c = rustline::content::data::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    let mut b = Battle::new(&cfg.combat, 7);
    b.fx = Some(rustline::systems::jobs::TradeRules::from_content(&c).fx);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
    tank.pos = Vec2::new(190.0, 190.0);
    for _ in 0..(secs / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    (1e6 - inf.squads[1].soldiers[0].hp, b.chips.len())
}

#[test]
fn the_operatives_fifty_rounds_only_add_the_chipped_cover_to_his_railgun() {
    // Act
    let (with, chips) = rail_on_cover(&[Power::AntiMat, Power::Fifty], 40.0);
    let (without, none) = rail_on_cover(&[Power::AntiMat], 40.0);
    // Assert: the cover stops neither; only the .50 rounds chip it
    assert!(with > 0.0 && without > 0.0, "through the cover either way: {with}, {without}");
    assert!(chips >= 3, "a chip each shot with the .50 rounds: {chips}");
    assert_eq!(none, 0, "none without them");
}

#[test]
fn the_powered_armour_suppresses_a_sector_from_his_level_1() {
    // Arrange
    use rustline::systems::orders::{self, Command, Field};
    let (cfg, c) = shipped();
    let jr = JobRules::from_content(&c);
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let fx = rustline::systems::jobs::TradeRules::from_content(&c).fx;
    let tip = Vec2::new(50.0, 72.0);
    let mut inf = squad_of(&cfg, &jr, "exo", 1);
    let mut foe = Soldier::new(role(&cfg, "r_rifle"), tip, 1.0, 0.0, 1e6);
    (foe.cool, foe.morale, foe.morale_max) = (1e9, 100.0, 100.0);
    inf.squads[1].soldiers = vec![foe];
    orders::give_man(&mut inf, (0, 0), Command::SuppArea { at: Vec2::new(50.0, 53.0), tip, face: 0.0 }, &r, &mut Field::tank(None)).expect("taken");
    for _ in 0..(20.0 / DT) as usize {
        orders::solo_upkeep(&mut inf, &r, &[]);
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        if !inf.squads[0].soldiers[0].moving() {
            break;
        }
    }
    let mut b = Battle::new(&cfg.combat, 7);
    b.fx = Some(fx);
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
    tank.pos = Vec2::new(190.0, 190.0);
    // Act
    for _ in 0..(6.0 / DT) as usize {
        b.step(&r, &mut inf, &tank, None, DT);
    }
    // Assert: the raider in his cone down to the cone's share of his morale
    let f = &inf.squads[1].soldiers[0];
    assert!(f.morale / f.morale_max <= fx.supp_morale + 0.02, "in the cone: {}", f.morale / f.morale_max);
}

#[test]
fn the_operative_hears_the_tank_anywhere_and_sees_as_a_scout_and_a_sniper() {
    // Arrange
    let (cfg, c) = shipped();
    let jr = JobRules::from_content(&c);
    use rustline::systems::fog::FogCfg;
    let fc = FogCfg { on: true, tank_sight: 50.0, sight: 34.0, scout_sight: 54.0, sniper_sight: 60.0, radio_op_range: 18.0, eye_h: 1.5, tank_eye_h: 2.4, every_s: 0.2, thermal: false };
    let p = &cfg.ai.perception;
    let tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
    let eye = |id: &str, level: u32| {
        let inf = squad_of(&cfg, &jr, id, level);
        let e = rustline::presentation::interface::fog_eyes(&cfg, &fc, &inf, Some(&tank), &[]);
        e.iter().find(|e| e.by == Some((0, 0))).map(|e| (e.r, e.hide_k))
    };
    // Act + Assert: far from the tank (at 50, 50, the tank at its spawn) only he hears; his eye a sniper's reach, a
    // scout's for the hidden, his thermal sight from level 3
    assert!(rustline::systems::jobs::hears_far(&cfg.role[role(&cfg, "cloak")]), "the operative hears anywhere");
    assert!(!rustline::systems::jobs::hears_far(&cfg.role[role(&cfg, "exo")]), "the armour by the tank's ring");
    assert_eq!(eye("cloak", 1), Some((fc.sniper_sight, p.hide_see_scout_k)));
    assert_eq!(eye("cloak", 3), Some((fc.sniper_sight, 1.0)), "his thermal sight at level 3");
}

#[test]
fn his_five_keys_stay_inside_his_card_each_one_under_the_mouse() {
    // Arrange: the card's corner, five keys (a super specialist's two trades)
    use rustline::presentation::expanded_card::{H, Hot, KEY, W, hot_at};
    let at = Vec2::new(100.0, 200.0);
    let row = at.y + 88.0 + KEY / 2.0;
    // Act: the mouse along the keys' row, pixel by pixel
    let under: Vec<Option<Hot>> = (0..W as i32 + 40).map(|x| hot_at(at, Vec2::new(at.x + x as f32, row), 5, false)).collect();
    // Assert: all five found, the last one within the card, none past it; three keys as before
    for i in 0..5 {
        assert!(under.contains(&Some(Hot::Key(i))), "key {i} under the mouse somewhere");
    }
    let last = under.iter().rposition(|h| h.is_some()).expect("a key") as f32;
    assert!(last < W - 4.0, "the last key ends at {last} px of the card's {W}");
    assert_eq!(hot_at(at, at + Vec2::new(9.0 + 84.0 + 70.0, 100.0), 3, false), Some(Hot::Key(1)), "three keys and their words as before");
    let _ = H;
}

#[test]
fn the_super_specialists_names_fit_their_card() {
    // Arrange
    let (cfg, c) = shipped();
    use rustline::presentation::expanded_card::job_fits;
    // Act: the name the card shows, the short one where the whole does not fit
    let long: Vec<String> = cfg
        .role
        .iter()
        .filter(|r| r.id == "exo" || r.id == "cloak")
        .map(|r| if job_fits(&r.name) { r.name.clone() } else { c.text(&format!("unit.{}.short", r.id)).unwrap_or(&r.name).to_owned() })
        .filter(|n| !job_fits(n))
        .collect();
    // Assert
    assert!(long.is_empty(), "past the level's pips: {long:?}");
}

// ---- Stage 3: the powered armour's size (design/ratti-nuove-unita.md §2, Proposta: 2.7 m tall, 1.8 m wide) ----

/// Our squad of `roles` 15 m behind a tank at (100, 100) facing +z; the transports' kinds read and fitted to the roles.
fn by_the_tank(cfg: &GameConfig, roles: &[&str]) -> (Infantry, Tank, rustline::systems::transport::Transports) {
    let men = roles.iter().enumerate().map(|(k, id)| Soldier::new(role(cfg, id), Vec2::new(98.0 + k as f32, 85.0), 1.0, 0.0, 1e6)).collect();
    let mut ours = Squad::new(Side::Player, men);
    ours.name = "Squadra 1".into();
    let inf = Infantry { squads: vec![ours], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
    let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank");
    (tank.pos, tank.heading) = (Vec2::new(100.0, 100.0), 0.0);
    let (_, c) = shipped();
    let mut tr = rustline::systems::transport::Transports::default();
    tr.read(&c, &cfg.infantry.ride);
    tr.fit_roles(&cfg.role);
    (inf, tank, tr)
}

#[test]
fn the_powered_armour_takes_two_seats_in_the_tanks_bay() {
    // Arrange: the armour and two riflemen, three seats in the bay
    use rustline::systems::{formation::TankAt, infantry::Aboard, transport};
    let (cfg, _) = shipped();
    let (mut inf, tank, mut tr) = by_the_tank(&cfg, &["exo", "rifle", "rifle"]);
    tr.bay = 3;
    let at = TankAt { pos: tank.pos, heading: tank.heading, half: cfg.tank.half_length_m, gun: tank.turret_yaw };
    // Act
    transport::board(&mut inf, 0, tr.bay).expect("an answer");
    let mut said = Vec::new();
    for _ in 0..(20.0 / DT) as usize {
        said.extend(transport::upkeep(&mut inf, &tr, Some(at), &cfg.infantry, &cfg.pathing, DT).into_iter().map(|(_, l)| l));
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        transport::seat_all(&mut inf, &tr, Some((at, 1.0)), &cfg.infantry, &cfg.pathing);
    }
    // Assert: he and one rifleman fill the three seats (whoever comes first), the other stays out
    let inside: Vec<bool> = inf.squads[0].soldiers.iter().map(|m| m.aboard == Aboard::Tank).collect();
    assert!(inside[0], "the armour aboard: {inside:?}");
    assert_eq!(inside.iter().filter(|x| **x).count(), 2, "the armour two seats, a rifleman the third: {inside:?}");
    assert_eq!(tr.bay_left(&inf), 0, "no seat left");
    assert!(said.iter().any(|l| l == "Il mezzo è pieno!"), "{said:?}");
}

#[test]
fn a_jeep_counts_two_of_its_seats_for_the_powered_armour() {
    // Arrange: a jeep's four seats
    use rustline::systems::infantry::Aboard;
    let (cfg, _) = shipped();
    let (mut inf, _, mut tr) = by_the_tank(&cfg, &["exo", "rifle"]);
    let jeep = tr.defs.iter().position(|d| d.id == "jeep").expect("the jeep's kind");
    let seats = tr.defs[jeep].seats_at.len() as i32;
    let id = tr.place(jeep, 0, Vec2::new(100.0, 80.0), 0.0, 1.0);
    // Act: both of them on it
    for m in inf.squads[0].soldiers.iter_mut() {
        m.aboard = Aboard::Seat { veh: id, seat: 0 };
    }
    // Assert
    assert_eq!(tr.free(&inf, id), seats - 3, "the armour two seats, the rifleman one");
}

/// A man of `id` at (50.5, 50.5) on flat ground, a wall `h` metres high in the cell toward a shooter at (50.5, 80.5):
/// the cover he has against him.
fn cover_behind(cfg: &GameConfig, id: &str, h: f32) -> u8 {
    let mut nav = NavGrid::flat(100, 1.0);
    let at = Vec2::new(50.5, 50.5);
    let cell = nav.cell_at(at + Vec2::Y).expect("on the grid");
    let i = nav.idx_of(cell);
    let ground = nav.top[i];
    (nav.top[i], nav.made[i]) = (ground + h, rustline::systems::pathing::TOP_HARD);
    rustline::systems::combat::man_cover(&nav, &cfg.role[role(cfg, id)], at, Vec2::new(50.5, 80.5), &cfg.pathing)
}

#[test]
fn a_low_wall_covers_a_rifleman_but_not_the_powered_armour_a_high_one_covers_both() {
    // Arrange
    let (cfg, _) = shipped();
    // Act
    let (rifle_low, exo_low) = (cover_behind(&cfg, "rifle", 1.0), cover_behind(&cfg, "exo", 1.0));
    let (rifle_high, exo_high) = (cover_behind(&cfg, "rifle", 2.5), cover_behind(&cfg, "exo", 2.5));
    // Assert
    assert!(rifle_low > 0, "a 1 m wall covers a man of 1.8 m");
    assert_eq!(exo_low, 0, "not one of 2.7 m");
    assert!(rifle_high > 0 && exo_high > 0, "a 2.5 m wall covers both: {rifle_high}, {exo_high}");
}

/// A map, its buildings, and a building of ours to go into: the first whose smaller side is under
/// (`small`) or at least the powered armour's `house_min_m`, with a door on standable ground.
fn a_building(small: bool) -> (GameConfig, VoxelMap, rustline::systems::garrison::Buildings, usize) {
    use rustline::systems::garrison::Buildings;
    let (cfg, _) = shipped();
    // the villages' houses for a small one, the city's blocks for a big one
    let pick = if small {
        MapPick::from_ids(Some("forest"), Some("villages"), Some("river"), Some("open"), None)
    } else {
        MapPick::from_ids(Some("desert"), Some("city"), Some("hills"), Some("open"), None)
    }
    .expect("pick");
    let (map, land) = generate_map_with(&cfg, if small { 1955 } else { 1001 }, &pick).expect("the map generates");
    let bl = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    let nav = NavGrid::from_map(&map, &cfg.pathing);
    let min = cfg.role[role(&cfg, "exo")].house_min_m;
    let b = (0..bl.list.len())
        .find(|&b| {
            let h = &bl.list[b];
            ((h.w.min(h.d) as f32) < min) == small && h.cap >= 4 && nav.cell_at(h.out).is_some_and(|c| nav.standable(c, &cfg.pathing))
        })
        .expect("a building of that size");
    (cfg, map, bl, b)
}

/// Our squad 6 m out of building `b`'s door, its first man the powered armour, sent in; up to 30 s.
fn sent_in(cfg: &GameConfig, map: &VoxelMap, bl: &mut rustline::systems::garrison::Buildings, b: usize) -> Infantry {
    use rustline::systems::garrison;
    let out = bl.list[b].out;
    let away = (out - bl.list[b].centre()).normalize_or(Vec2::Y);
    let tank = out + away * (6.0 + cfg.infantry.spawn_behind_m);
    let mut inf = Infantry::spawn(map, &cfg.infantry, &cfg.role, &cfg.pathing, tank, away.x.atan2(away.y)).expect("the squad");
    bl.mark(&mut inf.nav);
    inf.squads[0].soldiers[0].role = role(cfg, "exo");
    let mut battle = Battle::new(&cfg.combat, 7);
    garrison::order_garrison(&mut inf, bl, map, cfg, 0, b);
    let mut t = 0.0;
    while t < 30.0 && !matches!(inf.squads[0].task, rustline::systems::orders::Task::Garrisoned { .. }) {
        inf.step(map, &cfg.infantry, &cfg.role, &cfg.pathing, DT);
        battle.t += DT;
        garrison::tick(&mut inf, bl, map, None, cfg, &mut battle, DT);
        t += DT;
    }
    inf
}

#[test]
fn the_powered_armour_waits_at_the_door_of_a_small_house_while_his_mates_hold_it() {
    // Arrange
    let (cfg, map, mut bl, b) = a_building(true);
    // Act
    let inf = sent_in(&cfg, &map, &mut bl, b);
    // Assert: his mates in, he out by the door
    let q = &inf.squads[0];
    assert!(matches!(q.task, rustline::systems::orders::Task::Garrisoned { .. }), "the squad holds it: {:?}", q.task);
    assert!(q.soldiers[1..].iter().all(|m| m.held.is_some()), "his mates inside");
    assert!(q.soldiers[0].held.is_none(), "too wide for a small house");
    assert!(q.soldiers[0].pos.distance(bl.list[b].out) < 6.0, "by its door: {} m", q.soldiers[0].pos.distance(bl.list[b].out));
}

#[test]
fn the_powered_armour_goes_into_a_big_building_and_keeps_to_its_ground_floor() {
    // Arrange
    let (cfg, map, mut bl, b) = a_building(false);
    // Act
    let inf = sent_in(&cfg, &map, &mut bl, b);
    // Assert: in, on the floor at the ground, never up the stairs or on the roof
    let exo = &inf.squads[0].soldiers[0];
    let held = exo.held.expect("inside the big building");
    assert_eq!(held.b, b);
    assert!(held.y - bl.list[b].g < 1.5, "on the ground floor: {} m over the ground", held.y - bl.list[b].g);
}

// ---- The operative on his own takes a high post as the sniper does, not in the escort (the coordinator, 2026-12-24) ----

/// One man of ours of `id` alone in his squad, on «Seguimi» (`follows`) or on his own, a raider `d` metres off: the
/// sniper's post he took after a few looks of the soldiers' sense (crate::systems::tactics::soldier_sense).
fn post_taken(id: &str, follows: bool, d: f32) -> Option<Vec2> {
    use rustline::systems::tactics::{Tactics, soldier_sense};
    let (cfg, content) = shipped();
    let mut ours = Squad::new(Side::Player, vec![Soldier::new(role(&cfg, id), BAND[0], 1.0, 0.0, 100.0)]);
    ours.follows = follows;
    let foe = Squad::new(Side::Raider, vec![Soldier::new(0, BAND[0] + Vec2::new(0.0, d), 1.0, std::f32::consts::PI, cfg.enemy.hp)]);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(Battle::new(&cfg.combat, 7)).insert_resource(content).insert_resource(cfg);
    app.insert_resource(Infantry { squads: vec![ours, foe], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() });
    app.init_resource::<Tactics>();
    app.add_systems(Update, soldier_sense);
    for _ in 0..5 {
        app.update();
    }
    app.world().resource::<Tactics>().post_of((0, 0))
}

#[test]
fn the_operative_on_his_own_takes_a_high_post_as_the_sniper_does_and_keeps_with_his_squad_on_seguimi() {
    // Arrange / Act: a raider 6 m off, too near for a marksman
    let (sniper, cloak, rifle) = (post_taken("sniper", false, 6.0), post_taken("cloak", false, 6.0), post_taken("rifle", false, 6.0));
    let (sniper_escort, cloak_escort) = (post_taken("sniper", true, 6.0), post_taken("cloak", true, 6.0));
    // Assert
    assert!(sniper.is_some() && sniper_escort.is_some(), "the sniper keeps a post of his own, on his own and on «Seguimi»");
    assert!(cloak.is_some(), "the operative on his own takes a post as the sniper does");
    assert!(cloak_escort.is_none(), "on «Seguimi» the operative keeps with his squad");
    assert!(rifle.is_none(), "a rifleman takes no sniper's post");
}
