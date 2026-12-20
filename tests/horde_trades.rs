//! P15, the Horde's trades (js/content/base/enemies.js HORDE_SPECIAL, enemyThink, bombFire, flameFire, biteFire,
//! enemyOnKill; js/systems/doctrine.js squadKinds; js/content/base/enemies.js campExtras, waveKinds @35266ce): each
//! trade's weapon and moves read from data/, a band given its trades, and in a fight on flat ground the kamikaze, the
//! rocket man, the mortar, the flamethrower and the dog doing what theirs do. The shipped values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    presentation::sound::SfxKind,
    config::GameConfig,
    content::data::{Content, load},
    horde::{
        TRUCK_MEN,
        fire::{Volley, WKind},
        trades::{self, Arm, Ctx, Trade, Trades, assign, camp_extras, squad_kinds, wave_kinds},
    },
    systems::{
        ai::{BandState, Contact},
        combat::{Battle, HullMark, Rules},
        infantry::{Core, Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        tank::Tank,
    },
    world::{
        VoxelMap,
        brickmap::VoxelWorld,
        damage::DamageProps,
        materials::{GroundIds, MaterialTable},
    },
};

const DT: f32 = 1.0 / 60.0;
/// Steps for a man to turn his weapon on anything and raise it before he fires (the director's «A», `aim_max_s` 0.4 s
/// and a margin): the tests about what he fires at let him aim first.
const AIM_STEPS: usize = 30;
const GROUND: f32 = 4.0;

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
}

/// 96 m square of flat dirt 4 m deep.
fn map(cfg: &GameConfig) -> VoxelMap {
    map_walled(cfg, None)
}

/// The same, with a wall `GROUND`+4 m high across the map at z = `wall` (one voxel thick), if any.
fn map_walled(cfg: &GameConfig, wall: Option<f32>) -> VoxelMap {
    let materials = MaterialTable::new(&cfg.material).unwrap();
    let ids = GroundIds::resolve(&materials).unwrap();
    let vm = cfg.world.voxel_m;
    let n = (96.0 / vm) as i32;
    let mut world = VoxelWorld::new([n as usize, 64, n as usize], 40_000).unwrap();
    for z in 0..n {
        for x in 0..n {
            for y in 0..(GROUND / vm) as i32 {
                world.set(x, y, z, ids.dirt, 0).unwrap();
            }
            if wall.is_some_and(|w| z == (w / vm) as i32) {
                for y in (GROUND / vm) as i32..((GROUND + 4.0) / vm) as i32 {
                    world.set(x, y, z, ids.dirt, 0).unwrap();
                }
            }
        }
    }
    world.commit(0);
    world.flush_skip();
    world.take_changed();
    let props = DamageProps::new(&materials);
    VoxelMap { world, voxel_m: vm, materials, ids, props, zones: Vec::new(), missing: Vec::new(), seed: 0, gen_ms: 0.0 }
}

fn role(cfg: &GameConfig, id: &str) -> usize {
    cfg.role.iter().position(|r| r.id == id).unwrap_or_else(|| panic!("the role {id} in config/game.toml"))
}

/// A fight on the flat: our men at `ours` (squad 0), a raider band of the trades of `theirs` (squad 1), engaged on
/// the first of ours (or on our tank), our tank standing at `tank_at`.
struct Fight {
    cfg: GameConfig,
    tr: Trades,
    b: Battle,
    inf: Infantry,
    tank: Tank,
    volley: Volley,
    map: VoxelMap,
}

impl Fight {
    fn new(ours: &[Vec2], theirs: &[(Vec2, &str)], tank_at: Vec2) -> Self {
        Self::walled(ours, theirs, tank_at, None)
    }

    /// The same, with a wall across at z = `wall`, if any.
    fn walled(ours: &[Vec2], theirs: &[(Vec2, &str)], tank_at: Vec2, wall: Option<f32>) -> Self {
        let (cfg, c) = shipped();
        let m = map_walled(&cfg, wall);
        let nav = NavGrid::from_map(&m, &cfg.pathing);
        let men = ours.iter().map(|&p| Soldier::new(0, p, GROUND, 0.0, cfg.infantry.hp)).collect();
        let foes = theirs.iter().map(|&(p, _)| Soldier::new(role(&cfg, "r_rifle"), p, GROUND, 0.0, cfg.enemy.hp)).collect();
        let mut inf = Infantry { squads: vec![Squad::new(Side::Player, men), Squad::new(Side::Raider, foes)], nav, selected: None, links: Default::default() };
        let kinds: Vec<&str> = theirs.iter().map(|t| t.1).collect();
        assign(&cfg.role, &mut inf, 1, &kinds);
        let mut b = Battle::new(&cfg.combat, 3);
        b.add_band(&cfg.ai, 1, kinds.len(), 3, vec![theirs[0].0]);
        let at = ours.first().copied().unwrap_or(tank_at);
        b.bands[0].state = BandState::Engaged;
        b.bands[0].contact = Some(Contact { at, err_m: 0.0, t: 0.0, seen: true, why: rustline::systems::ai::Why::Order });
        let mut tank = Tank::spawn(&cfg.tank, &m, m.side_m()).expect("the tank on the map");
        (tank.pos, tank.y, tank.speed, tank.heading) = (tank_at, GROUND, 0.0, 0.0);
        let tr = Trades::new(&c, &cfg.role);
        Self { cfg, tr, b, inf, tank, volley: Volley::default(), map: m }
    }

    /// `n` steps: the trades, the weapons' count down (the fight's), the march.
    fn run(&mut self, n: usize) {
        for _ in 0..n {
            let ctx = Ctx { ai: &self.cfg.ai, pc: &self.cfg.pathing, fx: &self.cfg.fx, eye_m: self.cfg.combat.eye_m, tank_half_w: self.cfg.tank.half_width_m, map: Some(&self.map), clear_end: self.cfg.infantry.garrison.rocket_clear_end, combat: &self.cfg.combat };
            trades::step(&mut self.tr, &ctx, &mut self.b, &mut self.inf, Some(&self.tank), &mut self.volley, None, DT);
            for m in self.inf.squads.iter_mut().flat_map(|q| q.soldiers.iter_mut()) {
                m.cool -= DT;
            }
            self.inf.walk_all(&self.cfg.infantry, &self.cfg.role, &self.cfg.pathing, |_| GROUND, DT);
        }
    }

    fn raider(&self, i: usize) -> &Soldier {
        &self.inf.squads[1].soldiers[i]
    }
}

#[test]
fn each_trade_reads_its_weapon_and_moves_from_data_and_only_the_guns_are_left_to_the_fight() {
    let (cfg, c) = shipped();
    let t = |id: &str| Trade::of(&c, id).unwrap_or_else(|| panic!("unit.{id} in data/"));
    let (rpg, mortar, bomb, flame, dog, sniper, mg) = (t("r_rpg"), t("r_mortar"), t("r_bomber"), t("r_flame"), t("dog"), t("r_sniper"), t("r_mg"));
    assert_eq!((rpg.arm, rpg.range, rpg.damage, rpg.own_moves()), (Arm::Rocket, 24.0, 233.3, false));
    assert_eq!((mortar.arm, mortar.min, mortar.range, mortar.stay), (Arm::Mortar, 8.0, 44.0, true));
    assert_eq!((bomb.arm, bomb.range, bomb.damage, bomb.charge, bomb.fires_moving), (Arm::Bomb, 2.4, 400.0, true, true));
    assert_eq!((flame.arm, flame.close), (Arm::Flame, Some(6.5)));
    assert_eq!((dog.arm, dog.charge, dog.beast, dog.no_vehicles), (Arm::Bite, true, true, true));
    assert_eq!((sniper.arm, sniper.perch), (Arm::Gun, true));
    assert_eq!((mg.arm, mg.own_moves()), (Arm::Gun, false));
    let r = |id: &str| &cfg.role[role(&cfg, id)];
    assert!(r("r_rpg").special && r("r_bomber").special && r("dog").special && !r("r_mg").special && !r("r_sniper").special && !r("r_rifle").special);
    assert!(r("dog").own_moves && r("r_flame").own_moves && r("r_mortar").own_moves && r("r_sniper").own_moves && !r("r_rpg").own_moves);
    assert!((r("r_bomber").hp_k - 0.6).abs() < 1e-4, "a kamikaze has 0.6 of a rifleman: {}", r("r_bomber").hp_k);
    assert_eq!((r("rifle").hp_k, r("r_rifle").hp_k), (1.0, 1.0));
    assert!(cfg.ai.sup.mg_roles.iter().any(|m| m == "r_mg"), "the raiders' machine gun pins as ours does");
}

#[test]
fn a_band_takes_its_trades_in_order_with_their_share_of_a_riflemans_integrity() {
    let f = Fight::new(&[Vec2::new(20.0, 20.0)], &[(Vec2::new(60.0, 60.0), "r_rifle"), (Vec2::new(61.0, 60.0), "r_bomber"), (Vec2::new(62.0, 60.0), "dog")], Vec2::new(10.0, 10.0));
    let ids: Vec<&str> = f.inf.squads[1].soldiers.iter().map(|m| f.cfg.role[m.role].id.as_str()).collect();
    assert_eq!(ids, ["r_rifle", "r_bomber", "dog"]);
    let hp = f.cfg.enemy.hp;
    assert_eq!(f.raider(0).max_hp, hp);
    assert!((f.raider(1).max_hp - hp * 0.6).abs() < 1e-3 && (f.raider(2).max_hp - hp * 0.5).abs() < 1e-3);
    assert_eq!(TRUCK_MEN, ["r_rifle", "r_rifle", "r_rpg", "r_rifle", "r_mg", "r_bomber"], "the armoured truck's six (unloadTruck)");
}

#[test]
fn the_squads_are_made_as_the_doctrine_says_and_the_camps_and_waves_add_their_trades() {
    let mut never = || 0.99_f32;
    assert_eq!(squad_kinds(2, "orda", 5, &mut never), ["r_rifle", "r_mg", "r_rifle", "r_rpg", "r_rifle"]);
    assert_eq!(squad_kinds(1, "orda", 4, &mut never), ["r_rifle", "r_rabble", "r_rifle", "r_rabble"]);
    assert_eq!(squad_kinds(5, "orda", 3, &mut never), ["r_rifle", "r_mg", "r_flame"]);
    let mut always = || 0.0_f32;
    assert_eq!(squad_kinds(2, "culto", 3, &mut always), ["r_rifle", "r_mg", "r_bomber"], "the Cult's kamikazes");
    assert_eq!(squad_kinds(2, "ratti", 3, &mut always), ["r_rifle", "r_mg", "r_rabble", "dog", "dog"], "the Rats' rabble and dogs");
    assert_eq!(camp_extras(1, &mut always), ["dog", "dog", "dog", "r_bomber", "r_sniper"]);
    assert_eq!(camp_extras(2, &mut never), ["r_mortar"]);
    assert_eq!(camp_extras(3, &mut always).last(), Some(&"r_flame"));
    let w = |wave_n, r| wave_kinds(2, "orda", 2, wave_n, 2, r, &mut || 0.99_f32);
    assert_eq!(w(0, 0.0), ["r_rifle", "r_mg", "dog", "dog", "dog", "dog", "dog"], "flavour 0: a pack of dogs");
    assert_eq!(w(2, 0.0).len(), 2 + 8, "flavour 2: a mob of rabble");
    assert_eq!(w(4, 0.0).last(), Some(&"r_flame"), "flavour 4: a flamer with the armour");
    assert_eq!(w(1, 0.0), ["r_rifle", "r_mg"], "flavour 1: bikes, no men more");
}

#[test]
fn a_kamikaze_runs_at_our_tank_and_goes_off_by_its_hull_and_one_killed_still_goes_off() {
    let mut f = Fight::new(&[], &[(Vec2::new(48.0, 30.0), "r_bomber"), (Vec2::new(70.0, 70.0), "r_bomber")], Vec2::new(48.0, 52.0));
    f.run(1);
    assert!(f.raider(0).moving(), "he runs");
    f.run(60 * 6);
    assert!(f.tr.fired[0] >= 1, "a charge went off");
    assert!(!f.raider(0).alive(), "on him");
    let r = f.volley.rounds.iter().find(|r| r.damage == 400.0).expect("the charge's blast, bomb_damage");
    assert!(r.pos.xz().distance(f.tank.pos) < 2.4 + f.cfg.tank.half_width_m + 0.5, "by the hull: {}", r.pos);
    assert_eq!((r.kind, r.blast), (WKind::Rocket, 2.3));
    // the other one is shot dead where he stands: his charge still goes off, 0.6 of it in 1.8 m
    let gone = f.tr.fired[0];
    if f.raider(1).alive() {
        f.inf.squads[1].soldiers[1].hp = 0.0;
        f.run(1);
        let r = f.volley.rounds.iter().find(|r| (r.damage - 72.0).abs() < 1e-3).expect("the dead man's charge");
        assert_eq!(r.blast, 1.8);
        f.run(5);
        assert_eq!(f.tr.fired[0], gone + 1, "once only");
    }
}

#[test]
fn a_rocket_man_standing_fires_at_our_tank_before_a_nearer_man_and_not_on_the_move() {
    let mut f = Fight::new(&[Vec2::new(48.0, 38.0)], &[(Vec2::new(48.0, 30.0), "r_rpg")], Vec2::new(60.0, 44.0));
    f.inf.squads[1].soldiers[0].path.push_back(Vec2::new(48.0, 20.0));
    f.run(1);
    assert!(f.volley.rounds.is_empty(), "walking he does not fire");
    f.inf.squads[1].soldiers[0].path.clear();
    // he turns his tube on the tank and raises it first (the director's «A»): not a step sooner than the turn
    let d = f.tank.pos - f.raider(0).pos;
    let turn = rustline::systems::infantry::aim_time(&f.cfg.combat, rustline::systems::tank::ang_diff(f.raider(0).aim, d.x.atan2(d.y)));
    let mut steps = 0;
    while f.volley.rounds.is_empty() && steps < AIM_STEPS {
        f.run(1);
        steps += 1;
    }
    assert!(steps as f32 * DT >= turn - DT, "his rocket after {:.3} s, before his turn of {turn:.3} s", steps as f32 * DT);
    let r = f.volley.rounds.first().expect("a rocket");
    assert_eq!((r.kind, r.damage, r.blast), (WKind::Rocket, 233.3, 1.5));
    let to = r.vel.xz().normalize();
    let tank_dir = (f.tank.pos - f.raider(0).pos).normalize();
    assert!(to.dot(tank_dir) > 0.97, "at the tank (18 m) before the man (8 m): {to} vs {tank_dir}");
    // heard where he stands (js unitstep.js:728)
    assert!(f.tr.sounds.iter().any(|(k, at)| *k == SfxKind::Rpg && at.distance(f.raider(0).pos) < 0.5), "the rocket heard: {:?}", f.tr.sounds);
    f.run(60);
    assert_eq!(f.tr.fired[1], 1, "rpg_rate between rockets");
}

#[test]
fn a_mortar_stays_home_and_lobs_on_a_foe_its_band_sees_never_within_its_least_range() {
    let mut f = Fight::new(&[Vec2::new(48.0, 60.0)], &[(Vec2::new(48.0, 30.0), "r_mortar")], Vec2::new(10.0, 90.0));
    f.run(AIM_STEPS);
    let r = f.volley.rounds.first().expect("a bomb");
    assert_eq!((r.kind, r.g, r.damage), (WKind::Mortar, 14.0, 120.0));
    assert!(r.vel.y > 0.0, "lobbed");
    assert!(f.tr.sounds.iter().any(|(k, _)| *k == SfxKind::Mortar), "the mortar heard (js unitstep.js:733)");
    assert!(!f.raider(0).moving(), "he stays");
    // our man within 8 m: none
    let mut f = Fight::new(&[Vec2::new(48.0, 36.0)], &[(Vec2::new(48.0, 30.0), "r_mortar")], Vec2::new(10.0, 90.0));
    f.run(60);
    assert!(f.volley.rounds.is_empty(), "within mortar_min");
    // pushed off home, he walks back
    f.inf.squads[1].soldiers[0].pos = Vec2::new(48.0, 22.0);
    f.run(1);
    assert!(f.raider(0).moving(), "back to his home, 8 m off");
}

#[test]
fn a_flamethrower_closes_to_his_range_and_burns_whoever_is_in_his_cone_and_scorches_the_hull() {
    let mut f = Fight::new(&[Vec2::new(48.0, 50.0), Vec2::new(20.0, 30.0)], &[(Vec2::new(48.0, 30.0), "r_flame")], Vec2::new(80.0, 80.0));
    f.run(1);
    assert!(f.raider(0).moving(), "20 m off, he closes");
    let hp0 = f.inf.squads[0].soldiers[1].hp;
    // till the first falls (then he goes for the other, as the JS's)
    for _ in 0..60 * 8 {
        f.run(1);
        if !f.inf.squads[0].soldiers[0].alive() {
            break;
        }
    }
    let me = f.raider(0).pos;
    assert!(me.distance(Vec2::new(48.0, 50.0)) <= 7.5, "within his reach: {me}");
    assert!(f.tr.fired[3] > 3, "he burns, {} times", f.tr.fired[3]);
    let burnt = &f.inf.squads[0].soldiers[0];
    assert!(!burnt.alive() || burnt.hp < f.cfg.infantry.hp * 0.5, "the man in his cone burns: {}", burnt.hp);
    assert_eq!(f.inf.squads[0].soldiers[1].hp, hp0, "the one off his cone does not");
    // a hull in the cone takes flame_veh_k of it
    let mut f = Fight::new(&[], &[(Vec2::new(48.0, 30.0), "r_flame")], Vec2::new(48.0, 35.0));
    let hp = f.b.tank_hp;
    // his nozzle turned on it first (the director's «A»), then one burst
    for _ in 0..AIM_STEPS {
        f.run(1);
        if f.b.tank_hp < hp {
            break;
        }
    }
    let lost = hp - f.b.tank_hp;
    let dmg = 36.7 * (1.0 - 5.0 / 7.5 * 0.4) * 0.3;
    assert!((lost - dmg).abs() < 0.05, "{lost} vs {dmg}");
}

#[test]
fn a_dog_hunts_our_men_and_bites_them_never_the_hull_and_with_only_hulls_about_keeps_off() {
    let mut f = Fight::new(&[Vec2::new(48.0, 60.0)], &[(Vec2::new(48.0, 30.0), "dog")], Vec2::new(80.0, 80.0));
    f.run(60 * 6);
    assert!(f.tr.fired[4] > 0, "it reached him and bit");
    assert!(f.inf.squads[0].soldiers[0].hp < f.cfg.infantry.hp);
    // the tank alone, 6 m off: it keeps dog_keep (8 m) off it and never bites it
    let mut f = Fight::new(&[], &[(Vec2::new(48.0, 30.0), "dog")], Vec2::new(48.0, 36.0));
    let hp = f.b.tank_hp;
    f.run(60 * 4);
    assert_eq!(f.tr.fired[4], 0);
    assert_eq!(f.b.tank_hp, hp);
    assert!(f.raider(0).pos.distance(f.tank.pos) > 8.0, "kept off: {}", f.raider(0).pos.distance(f.tank.pos));
}

#[test]
fn each_trade_has_its_core_of_the_doctrine_from_its_traits_and_weapon() {
    // Arrange
    let (cfg, _) = shipped();
    let core = |id: &str| cfg.role[role(&cfg, id)].core;
    // Assert: the sniper's perch and the mortar in the fire base, the rocket, the flame, the dog and the kamikaze in the
    // manoeuvre, the rifles either (design/enemy-ai.md §5.3, js bandai.js bandBaseKind, bandManKind).
    for (id, want) in [
        ("r_sniper", Core::Base),
        ("r_mortar", Core::Base),
        ("r_rpg", Core::Manoeuvre),
        ("r_flame", Core::Manoeuvre),
        ("dog", Core::Manoeuvre),
        ("r_bomber", Core::Manoeuvre),
        ("r_rifle", Core::Either),
        ("r_mg", Core::Either),
    ] {
        assert_eq!(core(id), want, "{id}");
    }
}

#[test]
fn a_band_splits_its_trades_as_the_doctrine_says_and_its_rifles_by_turns() {
    // Arrange: a band of quality 3 in a row 30 m from our man, engaged on him: rifle, rocket, rifle, machine gun,
    // rifle, sniper.
    let kinds = ["r_rifle", "r_rpg", "r_rifle", "r_mg", "r_rifle", "r_sniper"];
    let theirs: Vec<(Vec2, &str)> = kinds.iter().enumerate().map(|(i, k)| (Vec2::new(38.0 + 4.0 * i as f32, 30.0), *k)).collect();
    let mut f = Fight::new(&[Vec2::new(48.0, 60.0)], &theirs, Vec2::new(10.0, 90.0));
    for m in f.inf.squads.iter_mut().flat_map(|q| q.soldiers.iter_mut()) {
        m.cool = 1e9;
    }
    let r = Rules { combat: &f.cfg.combat, enemy: &f.cfg.enemy, ai: &f.cfg.ai, inf: &f.cfg.infantry, roles: &f.cfg.role, pc: &f.cfg.pathing, tank: &f.cfg.tank };
    // Act: a second of the fight
    for _ in 0..60 {
        f.b.step(&r, &mut f.inf, &f.tank, None, DT);
    }
    // Assert: the machine gun and the sniper in the fire base with the 1st and 3rd rifles; the rocket in the manoeuvre
    // with the 2nd (js bandai.js bandDoctrine).
    let p = f.b.bands[0].plan.as_ref().expect("the band has a plan");
    let (mut base, mut man) = (p.base.clone(), p.man.clone());
    base.sort_unstable();
    man.sort_unstable();
    assert_eq!(base, vec![0, 3, 4, 5], "the fire base");
    assert_eq!(man, vec![1, 2], "the manoeuvre");
}

#[test]
fn a_mortar_fires_only_on_a_foe_a_man_of_its_band_sees() {
    // Arrange: a mortar behind a wall 4 m high, our man 30 m off beyond it, the band knowing where he is.
    let wall = Some(45.0);
    let mut f = Fight::walled(&[Vec2::new(48.0, 60.0)], &[(Vec2::new(48.0, 30.0), "r_mortar")], Vec2::new(10.0, 90.0), wall);
    // Act
    f.run(60);
    // Assert: nobody of his band sees our man: no call, no bomb (design/enemy-ai.md §5.3, js unitstep.js:480).
    assert!(f.volley.rounds.is_empty(), "a mortar without a call");

    // Arrange: the same, with a rifleman of his band past the wall, 10 m from our man.
    let mut f = Fight::walled(&[Vec2::new(48.0, 60.0)], &[(Vec2::new(48.0, 30.0), "r_mortar"), (Vec2::new(48.0, 50.0), "r_rifle")], Vec2::new(10.0, 90.0), wall);
    // Act
    f.run(AIM_STEPS);
    // Assert: the rifleman sees him: the mortar fires on him.
    assert!(f.volley.rounds.iter().any(|r| r.kind == WKind::Mortar), "a mortar on call");
}

#[test]
fn a_mortar_told_to_support_fires_on_the_point_given_without_seeing_it_while_the_task_lasts() {
    // Arrange: a mortar behind a wall 4 m high, our man 30 m off beyond it; the general gives its band his point
    // (design/ia-generale.md §2.1, «Appoggia»)
    let wall = Some(45.0);
    let ours = Vec2::new(48.0, 60.0);
    let mut f = Fight::walled(&[ours], &[(Vec2::new(48.0, 30.0), "r_mortar")], Vec2::new(10.0, 90.0), wall);
    f.b.bands[0].support = Some((ours, f.b.t + 1e6));
    // Act
    f.run(AIM_STEPS);
    // Assert: nobody sees our man, the bomb goes all the same
    assert!(f.volley.rounds.iter().any(|r| r.kind == WKind::Mortar), "a mortar in support");

    // Arrange: the same, the task's time up
    let mut f = Fight::walled(&[ours], &[(Vec2::new(48.0, 30.0), "r_mortar")], Vec2::new(10.0, 90.0), wall);
    f.b.t = 100.0;
    f.b.bands[0].support = Some((ours, 50.0));
    // Act
    f.run(AIM_STEPS);
    // Assert
    assert!(f.volley.rounds.is_empty(), "the support is over");

    // Arrange: a point within the mortar's least range
    let mut f = Fight::walled(&[ours], &[(Vec2::new(48.0, 30.0), "r_mortar")], Vec2::new(10.0, 90.0), wall);
    f.b.bands[0].support = Some((Vec2::new(48.0, 34.0), f.b.t + 1e6));
    // Act
    f.run(AIM_STEPS);
    // Assert
    assert!(f.volley.rounds.is_empty(), "never within its least range");
}

#[test]
fn a_rocket_man_fires_at_one_of_our_transports_when_it_is_the_hull_in_reach() {
    // Arrange: a rocket man, our tank far out of his reach, one of our transports 15 m off in the open, our man 30 m
    // off beyond his reach.
    let mut f = Fight::new(&[Vec2::new(10.0, 60.0)], &[(Vec2::new(48.0, 30.0), "r_rpg")], Vec2::new(90.0, 90.0));
    let carrier = Vec3::new(48.0, GROUND + 1.0, 45.0);
    f.b.carriers = vec![HullMark { id: 7, at: carrier, moving: false }];
    // Act
    f.run(AIM_STEPS);
    // Assert: a rocket toward the transport (js: a rocket man's target is the nearest vehicle of ours).
    let r = f.volley.rounds.iter().find(|r| r.kind == WKind::Rocket).expect("a rocket");
    let to = r.vel.xz().normalize();
    let dir = (carrier.xz() - f.raider(0).pos).normalize();
    assert!(to.dot(dir) > 0.97, "at the transport: {to} vs {dir}");
}

#[test]
fn a_rocket_man_inside_a_wall_he_sees_through_holds_the_rocket_that_would_strike_it() {
    // Arrange: a rocket man 1 m behind a wall 4 m high, our man 15 m beyond it and our tank far out of his reach; the wall's cells
    // and his are one building (crate::systems::garrison: from inside he sees through its walls, as from its windows)
    let wall = 40.0;
    let mut f = Fight::walled(&[Vec2::new(48.0, wall + 15.0)], &[(Vec2::new(48.0, wall - 1.0), "r_rpg")], Vec2::new(48.0, wall + 50.0), Some(wall));
    let nav = &mut f.inf.nav;
    nav.bld = vec![0; nav.n[0] * nav.n[1]];
    let row = |z: f32| (z / nav.cell_m) as usize;
    for x in 0..nav.n[0] {
        for z in [row(wall - 1.0), row(wall)] {
            nav.bld[x + nav.n[0] * z] = 1;
        }
    }
    let eye = Vec3::new(48.0, GROUND + f.cfg.combat.eye_m, wall - 1.0);
    assert!(rustline::systems::combat::sees(&f.inf.nav, eye, Vec3::new(48.0, GROUND + 1.1, wall + 15.0)), "he sees out through the wall");
    // Act: two seconds, his weapon ready
    f.run(120);
    // Assert: no rocket into his own wall
    assert!(f.volley.rounds.iter().all(|r| r.kind != WKind::Rocket), "a rocket held: {:?}", f.volley.rounds.first().map(|r| r.pos));
    assert_eq!(f.tr.fired[1], 0);
}

/// F5 (design/percezione-informazione.md §6.3): a kamikaze whose band knows only of our man far off does not home on our
/// tank behind a wall he cannot see through; with no wall he sees it and runs at it.
#[test]
fn a_bomber_does_not_home_on_a_hull_it_never_saw() {
    // Arrange: the bomber at (48, 30), our tank at (48, 52), our man (the band's contact) far off at (10, 85)
    let ours = Vec2::new(10.0, 85.0);
    let tank_at = Vec2::new(48.0, 52.0);
    let way = |f: &Fight| {
        let m = f.raider(0);
        m.path.back().copied().or(m.dest).unwrap_or(m.pos)
    };
    // Act
    let mut walled = Fight::walled(&[ours], &[(Vec2::new(48.0, 30.0), "r_bomber")], tank_at, Some(41.0));
    walled.run(2);
    let mut open = Fight::new(&[ours], &[(Vec2::new(48.0, 30.0), "r_bomber")], tank_at);
    open.run(2);
    // Assert
    let (w, o) = (way(&walled), way(&open));
    // the wall runs the map's width: he heads west, the contact's way, as near to it as the wall lets him
    assert!(w.x < 30.0, "behind the wall: the contact's way, not the hull he never saw: {w}");
    assert!(o.distance(tank_at) < 10.0, "in the open: at the hull he sees: {o}");
}

#[test]
fn a_rocket_man_never_fires_on_a_man_within_his_least_range_and_does_beyond_it() {
    // Arrange: our tank far off, one of our men 8 m from a rocket man (design/bilanciamento.md R16: the blast is his
    // too), then one 16 m off
    let mut close = Fight::new(&[Vec2::new(48.0, 38.0)], &[(Vec2::new(48.0, 30.0), "r_rpg")], Vec2::new(10.0, 90.0));
    let mut far = Fight::new(&[Vec2::new(48.0, 46.0)], &[(Vec2::new(48.0, 30.0), "r_rpg")], Vec2::new(10.0, 90.0));
    // Act
    close.run(60);
    far.run(60);
    // Assert
    assert_eq!(close.tr.fired[1], 0, "no rocket on a man 8 m off");
    assert_eq!(far.tr.fired[1], 1, "a rocket on a man 16 m off");
}

#[test]
fn a_flamethrower_burns_a_man_crouched_behind_a_low_wall_his_chest_cannot_be_seen_over() {
    // Arrange: our man crouched 6 m from a flamethrower, a 1.2 m wall a metre in front of him: from the flamer's eyes
    // (1.5 m) his chest (1.1 m) is behind it, his head-high (design/bilanciamento.md R14) over it
    let setup = |over: Option<f32>| {
        let mut f = Fight::new(&[Vec2::new(48.0, 36.0)], &[(Vec2::new(48.0, 30.0), "r_flame")], Vec2::new(10.0, 90.0));
        for k in 0..80 {
            if let Some(c) = f.inf.nav.cell_at(Vec2::new(40.0 + k as f32 * 0.2, 35.0)) {
                let i = c.x as usize + f.inf.nav.n[0] * c.y as usize;
                f.inf.nav.top[i] = GROUND + 1.2;
            }
        }
        f.inf.squads[0].soldiers[0].crouch = true;
        if let Some(o) = over {
            f.tr.rules.flame_over_m = o;
        }
        f
    };
    let (mut shipped, mut chest_high) = (setup(None), setup(Some(0.0)));
    // Act
    shipped.run(120);
    chest_high.run(120);
    // Assert
    assert_eq!(chest_high.tr.fired[3], 0, "aimed at his chest, the wall hides him");
    assert!(shipped.tr.fired[3] > 0, "thrown over the wall, the flame reaches him");
    let man = &shipped.inf.squads[0].soldiers[0];
    assert!(man.hp < shipped.cfg.infantry.hp, "and burns him: {}", man.hp);
}
