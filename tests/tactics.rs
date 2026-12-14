//! The infantry and vehicle AI gaps closed after the director's playtest (production/porting-gaps/ia-fanteria.md,
//! ia-mezzi.md), against the JS at 35266ce: cover against a foe and behind a hull, the soldiers' positions by role,
//! the raiders' gait, a crowded corner passed by, and the command tank stopped by another hull.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        infantry::{Infantry, Pace, Side, Soldier, Squad},
        pathing::{HullCover, NavGrid, TOP_HARD},
        tactics::{Field, Opts, Threat, best_spot, role_opts, score_spot},
        tank::{DriveInput, Tank},
    },
    world::generate_map,
};

const DT: f32 = 1.0 / 60.0;

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// A flat grid 60 m a side, 1 m high, with a brick wall 2 m tall on the cells `walls`.
fn grid(walls: &[IVec2]) -> NavGrid {
    let mut nav = NavGrid::flat(60, 1.0);
    for &c in walls {
        let i = nav.idx_of(c);
        (nav.top[i], nav.made[i]) = (3.0, TOP_HARD);
    }
    nav
}

#[test]
fn a_man_behind_a_wall_is_covered_only_against_fire_from_its_side() {
    // js squads.js coverFrom: three cells 1.1 m toward the shooter
    let cfg = shipped_config();
    let nav = grid(&[IVec2::new(30, 31)]);
    let man = Vec2::new(30.5, 30.5);
    assert_eq!(nav.cover_from(man, Vec2::new(30.5, 50.0), &cfg.pathing), 2, "the wall between them: heavy");
    assert_eq!(nav.cover_from(man, Vec2::new(30.5, 10.0), &cfg.pathing), 0, "the wall at his back: none");
}

#[test]
fn a_hull_between_a_man_and_the_shooter_is_heavy_cover() {
    // js squads.js coverFrom: a vehicle within veh_cover_reach past its radius, toward the shooter
    let cfg = shipped_config();
    let mut nav = grid(&[]);
    nav.hull_reach_m = 2.2;
    nav.hulls = vec![HullCover { pos: Vec2::new(30.0, 33.0), rad: 1.5, shelter: true }];
    let man = Vec2::new(30.0, 30.5);
    assert_eq!(nav.cover_from(man, Vec2::new(30.0, 50.0), &cfg.pathing), 2);
    assert_eq!(nav.cover_from(man, Vec2::new(30.0, 10.0), &cfg.pathing), 0, "the hull behind him");
}

#[test]
fn an_order_into_cover_finds_the_spots_behind_a_hull_of_ours_away_from_the_threat() {
    // js squads.js coverSpotsAt: no voxel cover near, a jeep standing at the point
    let cfg = shipped_config();
    let mut nav = grid(&[]);
    nav.hulls = vec![HullCover { pos: Vec2::new(30.0, 30.0), rad: 1.5, shelter: true }];
    let threat = Vec2::new(0.0, 1.0);
    let spots = nav.cover_spots(Vec2::new(30.0, 30.0), Some(threat), 5, 1.4, 3, &cfg.pathing);
    assert!(!spots.is_empty(), "spots behind the hull");
    assert!(spots.iter().all(|(p, q)| *q == 2 && p.y < 30.0), "on the side away from the threat: {spots:?}");
    // a moving one of ours shelters nobody
    nav.hulls[0].shelter = false;
    assert!(nav.cover_spots(Vec2::new(30.0, 30.0), Some(threat), 5, 1.4, 3, &cfg.pathing).is_empty());
}

#[test]
fn a_soldier_under_fire_prefers_the_spot_behind_the_wall_to_the_open() {
    // js tactics.js scoreSpot, bestSpot: cover toward the threat wins over a short walk
    let cfg = shipped_config();
    let nav = grid(&[IVec2::new(32, 31), IVec2::new(33, 31)]);
    let me = Vec2::new(30.5, 30.5);
    let threats = [Threat { at: Vec2::new(32.5, 50.5), y: 1.0, veh: false, heading: 0.0 }];
    let f = Field { nav: &nav, pc: &cfg.pathing, eye_m: cfg.combat.eye_m, mates: &[] };
    let o = role_opts("rifle", 30.0, None, &threats);
    let (sp, s) = best_spot(&f, me, 1.0, me, o.r, &threats, &o).expect("a spot");
    let here = score_spot(&f, me, 1.0, me, &threats, &o).unwrap();
    assert!(s > here, "better than where he stands");
    assert!(nav.cover_from(sp, threats[0].at, &cfg.pathing) == 2 && sp.y < 31.0, "behind the wall: {sp}");
    // a comrade already there costs it
    let mates = [sp];
    let f = Field { mates: &mates, ..f };
    assert!(score_spot(&f, me, 1.0, sp, &threats, &o).unwrap() < s - 8.0);
}

#[test]
fn the_machine_gun_goes_to_a_side_and_the_anti_tank_man_round_a_hull() {
    // js tactics.js roleOpts
    let v = Threat { at: Vec2::new(30.0, 50.0), y: 1.0, veh: true, heading: std::f32::consts::PI };
    let mg = role_opts("mg", 40.0, Some(Vec2::new(30.0, 30.0)), &[v]);
    let (_, perp, off) = mg.side.expect("a side across the line of fire");
    assert!(perp.dot(Vec2::Y).abs() < 1e-3 && off == 5.0 && mg.need_line);
    let at = role_opts("at", 40.0, None, &[v]);
    assert_eq!(at.flank, Some(v));
    // its front (facing -z, toward the man) scores less than its flank
    let cfg = shipped_config();
    let nav = grid(&[]);
    let f = Field { nav: &nav, pc: &cfg.pathing, eye_m: cfg.combat.eye_m, mates: &[] };
    let me = Vec2::new(30.0, 30.0);
    let o = Opts { walk_k: 0.0, ..at };
    let front = score_spot(&f, me, 1.0, Vec2::new(30.5, 40.5), &[v], &o).unwrap();
    let flank = score_spot(&f, me, 1.0, Vec2::new(40.5, 50.5), &[v], &o).unwrap();
    assert!(flank > front + 10.0, "flank {flank} front {front}");
}

/// Two squads of one rifleman each, ours and a raider, side by side, both walking 20 m up the grid.
fn walkers(cfg: &GameConfig) -> Infantry {
    let hp = cfg.infantry.hp;
    let mut ours = Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(10.5, 10.5), 1.0, 0.0, hp)]);
    ours.pace = Pace::Run;
    let theirs = Squad::new(Side::Raider, vec![Soldier::new(0, Vec2::new(20.5, 10.5), 1.0, 0.0, hp)]);
    let mut inf = Infantry { squads: vec![ours, theirs], nav: NavGrid::flat(60, 1.0), selected: None, links: Default::default() };
    let Infantry { squads, nav, .. } = &mut inf;
    for q in squads.iter_mut() {
        let p = q.soldiers[0].pos;
        q.soldiers[0].go_to(nav, &cfg.pathing, p + Vec2::new(0.0, 20.0));
    }
    inf
}

#[test]
fn a_raider_walks_without_our_run_gait() {
    // js entities.js:69 unitSpeed: the gait only for our men
    let cfg = shipped_config();
    let mut inf = walkers(&cfg);
    for _ in 0..60 {
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
    }
    let ours = inf.squads[0].soldiers[0].pos.y - 10.5;
    let theirs = inf.squads[1].soldiers[0].pos.y - 10.5;
    let v = cfg.infantry.speed * cfg.role[0].speed_k;
    assert!((theirs - v).abs() < 0.1, "the raider at his pace: {theirs} m in 1 s, want {v}");
    assert!((ours - v * cfg.infantry.run_k).abs() < 0.1, "ours at the run: {ours} m");
}

#[test]
fn a_crowded_corner_is_passed_by_not_reached() {
    // js unitstep.js moveAlong: a middle point within 0.6 m is close enough, he walks on to the next
    let cfg = shipped_config();
    let mut inf = walkers(&cfg);
    let m = &mut inf.squads[0].soldiers[0];
    m.path = [Vec2::new(10.5, 11.0), Vec2::new(10.5, 25.0)].into_iter().collect();
    inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
    let m = &inf.squads[0].soldiers[0];
    assert_eq!(m.path.len(), 1, "the corner 0.5 m off is passed by");
    assert_eq!(m.pos, Vec2::new(10.5, 10.5), "without a step to it");
}

#[test]
fn the_command_tank_stops_against_another_hull_and_backs_away_freely() {
    // js tank.js vehicleBlocked
    let cfg = shipped_config();
    let m = generate_map(&cfg, 7).expect("the map generates");
    let mut t = Tank::spawn(&cfg.tank, &m, m.side_m()).expect("a dry spot");
    let ahead = Vec2::new(t.heading.sin(), t.heading.cos());
    let other = (t.pos + ahead * (cfg.tank.half_length_m + 2.5), 1.5);
    t.hulls = vec![other];
    for _ in 0..(3.0 / DT) as usize {
        t.drive(&cfg.tank, &m, DriveInput { fwd: 1.0, turn: 0.0, fast: true }, DT);
    }
    let gap = t.pos.distance(other.0);
    assert!(gap >= other.1 + cfg.tank.half_length_m - 0.05, "it does not drive into it: {gap:.2} m");
    let before = t.pos;
    for _ in 0..30 {
        t.drive(&cfg.tank, &m, DriveInput { fwd: -1.0, turn: 0.0, fast: true }, DT);
    }
    assert!(t.pos.distance(other.0) > gap && t.pos.distance(before) > 0.05, "backing away is free");
}
