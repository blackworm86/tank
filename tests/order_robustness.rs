//! The orders made robust after the director's play of 6 December 2026 (production/porting-gaps/ia-fanteria.md):
//! a squad's number is one, stable, the same on every display; a new order leaves nothing of the old ones; a man
//! sent where he cannot go walks to the nearest place he can reach; "Seguimi" wins over the men's own moves until
//! each is at his post.

use bevy::prelude::*;
use rustline::systems::{
    infantry::{Infantry, Side, Soldier, Squad},
    pathing::NavGrid,
};

/// Three squads of ours of two men each, numbered as they were made.
fn three_squads() -> Infantry {
    let man = |x: f32| Soldier::new(0, Vec2::new(x, 10.0), 1.0, 0.0, 30.0);
    let mut inf = Infantry {
        squads: (0..3).map(|k| Squad::new(Side::Player, vec![man(10.0 + 5.0 * k as f32), man(11.0 + 5.0 * k as f32)])).collect(),
        nav: NavGrid::flat(100, 1.0),
        selected: None,
        links: Default::default(),
    };
    for q in &mut inf.squads {
        q.name = "Squadra 1".into();
    }
    inf.number_squads();
    inf
}

#[test]
fn a_squad_keeps_its_number_when_the_one_before_it_is_wiped_out_or_emptied() {
    // Arrange
    let mut inf = three_squads();
    assert_eq!((inf.number(0), inf.number(1), inf.number(2)), (1, 2, 3));
    assert_eq!(inf.squads[2].name, "Squadra 3", "a plain name follows its number");
    // Act: squad 2 wiped out
    for m in &mut inf.squads[1].soldiers {
        m.hp = 0.0;
    }
    // Assert: 3 stays 3; its number key finds it, 2's finds nobody
    assert_eq!(inf.number(2), 3);
    assert_eq!(inf.by_number(3), Some(2));
    assert_eq!(inf.by_number(2), None);
    // Act: emptied by a regroup instead (its card goes; the old count by card gave the third squad a 2)
    inf.squads[1].soldiers.clear();
    assert_eq!(inf.ours().iter().position(|&s| s == 2).map(|k| k + 1), Some(2), "the cards' order shifts");
    // Assert: its number does not
    assert_eq!(inf.number(2), 3);
    assert_eq!(inf.squads[2].name, "Squadra 3");
    // Act: a new squad
    inf.squads.push(Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(40.0, 10.0), 1.0, 0.0, 30.0)]));
    inf.number_squads();
    // Assert: it takes the number freed, the others keep theirs
    assert_eq!((inf.number(0), inf.number(2), inf.number(3)), (1, 3, 2));
}

#[test]
fn a_squad_carried_into_a_new_sector_takes_its_own_number_back() {
    // Arrange: the new sector's squads made in order (1, 2), the second carried with number 3
    let mut inf = three_squads();
    inf.squads.truncate(2);
    // Act
    inf.set_number(1, 3);
    // Assert
    assert_eq!(inf.number(1), 3);
    assert_eq!(inf.squads[1].name, "Squadra 3");
    assert_eq!(inf.free_number(), 2);
}

/// The director's photo, 2026-12-22: a card's name read «Squadra» with no number. The campaign names a squad of mixed
/// Jobs plain «Squadra» (barracks::squad_name); like «Squadra N» it follows the squad's number. A name of its own (the
/// Jobs', or the player's) stays.
#[test]
fn a_squad_named_plain_squadra_takes_its_number_and_a_name_of_its_own_stays() {
    // Arrange: a mixed squad as the campaign names it, a squad of riflemen, one the player named «Squadra»
    let mut inf = three_squads();
    inf.squads[0].name = "Squadra".into();
    inf.squads[1].name = "Fucilieri".into();
    (inf.squads[2].name, inf.squads[2].named) = ("Squadra".into(), true);
    // Act: they take their numbers as a new sector gives them back
    for (s, n) in [(0, 3), (1, 1), (2, 2)] {
        inf.set_number(s, n);
    }
    // Assert
    assert_eq!(inf.squads[0].name, "Squadra 3");
    assert_eq!(inf.squads[1].name, "Fucilieri");
    assert_eq!(inf.squads[2].name, "Squadra", "the player's own name");
    // and a new squad numbered by number_squads
    inf.squads.push(Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(40.0, 10.0), 1.0, 0.0, 30.0)]));
    inf.squads[3].name = "Squadra".into();
    inf.number_squads();
    assert_eq!(inf.squads[3].name, "Squadra 4");
}

mod one_order {
    use std::path::PathBuf;

    use bevy::{ecs::system::RunSystemOnce, prelude::*};
    use rustline::{
        config::GameConfig,
        presentation::ordermenu::{Following, follow_tank},
        systems::{
            combat::Rules,
            formation,
            infantry::{Infantry, OrderKind, Side, Soldier, Squad},
            orders::{self, Command, Task},
            pathing::NavGrid,
        },
    };

    fn cfg() -> GameConfig {
        GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
    }

    fn rules(cfg: &GameConfig) -> Rules<'_> {
        Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
    }

    /// Our squad of three at (20, 20) and a raider at (80, 80), on flat ground.
    fn field() -> Infantry {
        let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, 100.0);
        let mut ours = Squad::new(Side::Player, vec![man(Vec2::new(20.0, 20.0)), man(Vec2::new(21.0, 20.0)), man(Vec2::new(22.0, 20.0))]);
        ours.num = 1;
        Infantry {
            squads: vec![ours, Squad::new(Side::Raider, vec![man(Vec2::new(80.0, 80.0))])],
            nav: NavGrid::flat(100, 1.0),
            selected: None,
            links: Default::default(),
        }
    }

    #[test]
    fn move_then_attack_then_move_leaves_nothing_of_the_first_two() {
        // Arrange
        let cfg = cfg();
        let r = rules(&cfg);
        let mut inf = field();
        // Act: a move with a dragged sector and a stop after it, then an attack, then a plain move elsewhere
        let ground = |at: Vec2, face: Option<f32>, append: bool| Command::Ground { kind: OrderKind::Move, at, face, quiet: true, append };
        orders::give(&mut inf, 0, ground(Vec2::new(40.0, 20.0), Some(0.5), false), &r, &mut orders::Field::tank(None));
        orders::give(&mut inf, 0, ground(Vec2::new(40.0, 40.0), None, true), &r, &mut orders::Field::tank(None));
        let n0 = inf.squads[0].orders_n;
        assert_eq!(inf.squads[0].stops.len(), 1, "the stop is queued");
        inf.squads[0].bounding = true;
        orders::give(&mut inf, 0, Command::Attack((1, 0)), &r, &mut orders::Field::tank(None));
        // Assert: the attack holds nothing of the move
        let q = &inf.squads[0];
        assert_eq!(q.task, Task::Attack { foe: (1, 0) });
        assert!(q.stops.is_empty() && q.sector.is_none() && q.order.is_none() && !q.quiet_leg && !q.bounding, "{q:?}");
        assert!(q.soldiers.iter().all(|m| m.dest.is_none() && m.fdest.is_none() && m.path.is_empty()), "every man's way dropped");
        assert!(q.orders_n != n0, "the order count moved on");
        // Act: a move elsewhere
        let c = Vec2::new(30.0, 60.0);
        orders::give(&mut inf, 0, Command::Ground { kind: OrderKind::Move, at: c, face: None, quiet: false, append: false }, &r, &mut orders::Field::tank(None));
        // Assert: only the last move is left
        let q = &inf.squads[0];
        assert_eq!(q.task, Task::Free);
        assert!(q.stops.is_empty() && q.sector.is_none() && !q.quiet_leg && !q.bounding);
        assert_eq!(q.order.map(|o| o.0), Some(OrderKind::Move));
        assert!(q.order.is_some_and(|o| o.1.distance(c) < 1.0), "the order is the last one: {:?}", q.order);
        assert!(q.soldiers.iter().all(|m| m.dest.is_some_and(|d| d.distance(c) < 8.0)), "every man makes for the last point");
    }

    #[test]
    fn hold_drops_every_man_s_way_and_spot() {
        // Arrange: a move under way
        let cfg = cfg();
        let r = rules(&cfg);
        let mut inf = field();
        orders::give(&mut inf, 0, Command::Ground { kind: OrderKind::Move, at: Vec2::new(60.0, 20.0), face: None, quiet: false, append: false }, &r, &mut orders::Field::tank(None));
        inf.squads[0].soldiers[0].fdest = Some(Vec2::new(61.0, 20.0));
        // Act
        orders::give(&mut inf, 0, Command::Hold, &r, &mut orders::Field::tank(None));
        // Assert: no way, no spot, no march slot left to walk to
        assert!(inf.squads[0].soldiers.iter().all(|m| m.path.is_empty() && m.dest.is_none() && m.fdest.is_none()));
        assert!(inf.squads[0].order.is_none());
    }

    #[test]
    fn seguimi_wipes_the_old_order_and_its_bounds() {
        // Arrange: a move with bounds under fire
        let cfg = cfg();
        let r = rules(&cfg);
        let mut inf = field();
        orders::give(&mut inf, 0, Command::Ground { kind: OrderKind::Assault, at: Vec2::new(60.0, 60.0), face: None, quiet: false, append: false }, &r, &mut orders::Field::tank(None));
        inf.squads[0].bounding = true;
        // Act
        formation::set_follow(&mut inf, 0, true);
        // Assert: nothing the bounds could start the old move again from
        let q = &inf.squads[0];
        assert!(q.follows && q.order.is_none() && !q.bounding && q.stops.is_empty());
    }

    #[test]
    fn an_order_the_game_gives_that_ends_seguimi_is_not_undone_by_the_interface() {
        // Arrange: the player put the squad on "Seguimi" through the interface
        let mut world = World::new();
        world.insert_resource(field());
        world.insert_resource(Following::default());
        world.resource_mut::<Following>().set(0, true);
        world.run_system_once(follow_tank).expect("runs");
        assert!(world.resource::<Infantry>().squads[0].follows);
        // Act: the game ends it (a fall back, going into a building: orders.rs), then a frame of the interface
        formation::set_follow(&mut world.resource_mut::<Infantry>(), 0, false);
        world.run_system_once(follow_tank).expect("runs");
        // Assert: it stays off, and the interface shows it off
        assert!(!world.resource::<Infantry>().squads[0].follows, "the interface put Seguimi back");
        assert!(!world.resource::<Following>().on(0));
    }
}

mod back_in_formation {
    use std::path::PathBuf;

    use bevy::prelude::*;
    use rustline::{
        config::GameConfig,
        systems::{
            formation::{self, Formation, TankAt},
            infantry::{Infantry, Side, Soldier, Squad},
            pathing::NavGrid,
        },
    };

    const DT: f32 = 1.0 / 60.0;

    /// Our squad of three standing 50 m off a tank that drives on at 0.5 m/s, for `secs`, the squad fighting all along;
    /// `seguimi`: the player sent it back to its place first. The men's distances to the post at the end.
    fn run(seguimi: bool, secs: f32) -> (Infantry, Vec<f32>) {
        let cfg = GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config");
        let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, 100.0);
        let mut inf = Infantry {
            squads: vec![Squad::new(Side::Player, vec![man(Vec2::new(60.0, 60.0)), man(Vec2::new(61.0, 60.0)), man(Vec2::new(62.0, 60.0))])],
            nav: NavGrid::flat(200, 1.0),
            selected: None,
            links: Default::default(),
        };
        inf.squads[0].follows = !seguimi;
        if seguimi {
            formation::set_follow(&mut inf, 0, true);
        }
        let mut tank = TankAt { pos: Vec2::new(100.0, 100.0), heading: 0.0, half: cfg.tank.half_length_m, gun: 0.0 };
        for k in 0..(secs / DT) as usize {
            tank.pos.y += 0.5 * DT;
            formation::escort_upkeep(&mut inf, Formation::Free, tank, k as f32 * DT, DT, |_| true, |_| false, &cfg.infantry, &cfg.pathing);
            inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        }
        let post = formation::escort_point(0, 0, tank, Formation::Free, 1, cfg.infantry.radio_range_m, &cfg.infantry.form).at;
        let d = inf.squads[0].soldiers.iter().map(|m| m.pos.distance(post)).collect();
        (inf, d)
    }

    #[test]
    fn seguimi_brings_a_fighting_squad_to_its_place_and_then_lets_it_be() {
        // Arrange / Act: "Seguimi" given while the squad fights and the tank drives on
        let (inf, d) = run(true, 40.0);
        // Assert: every man at the post (its wedge within a few metres), and his own again once there
        assert!(d.iter().all(|&x| x < 6.0), "at the post: {d:?}");
        assert!(inf.squads[0].soldiers.iter().all(|m| !m.rejoin), "there: his own moves again");
    }

    #[test]
    fn a_squad_fighting_on_its_post_without_a_new_seguimi_keeps_its_cover() {
        // Arrange / Act: already following, in a fight: the escort leaves it in its cover (the fight wins)
        let (_, d) = run(false, 5.0);
        // Assert: nobody walked off toward the post
        assert!(d.iter().all(|&x| x > 40.0), "kept their cover: {d:?}");
    }
}

mod ways {
    use std::path::PathBuf;

    use bevy::prelude::*;
    use rustline::{
        config::GameConfig,
        systems::{
            infantry::{Infantry, OrderKind, Pace, Side, Soldier, Squad},
            pathing::NavGrid,
        },
        world::{generate_map_with, geography::MapPick},
    };

    const DT: f32 = 1.0 / 60.0;

    fn cfg() -> GameConfig {
        GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
    }

    /// Our squad of three at `at` on `nav`.
    fn squad_on(nav: NavGrid, at: Vec2) -> Infantry {
        let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, 100.0);
        let mut q = Squad::new(Side::Player, vec![man(at), man(at + Vec2::X), man(at + Vec2::Y)]);
        q.pace = Pace::Run; // the long walks of these tests were timed at the run, the pace Normale had until P2
        Infantry { squads: vec![q], nav, selected: None, links: Default::default() }
    }

    fn walk(cfg: &GameConfig, inf: &mut Infantry, secs: f32) {
        for _ in 0..(secs / DT) as usize {
            inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
        }
    }

    #[test]
    fn on_the_seed_1001_map_a_far_goal_round_the_river_is_found_and_a_goal_in_the_wood_is_walked_to() {
        // Arrange: the 448 m map of seed 1001 with its river and woods, the trunks on the soldiers' grid (trees.rs)
        let cfg = cfg();
        let pick = MapPick::from_ids(Some("forest"), Some("villages"), Some("river"), Some("open"), Some(448)).expect("pick");
        let (map, land) = generate_map_with(&cfg, 1001, &pick).expect("the map generates");
        let mut nav = NavGrid::from_map(&map, &cfg.pathing);
        for &[x, z] in &land.trees {
            nav.stamp(Vec2::new(x as f32 + 0.5, z as f32 + 0.5), Vec2::splat(0.9), 0.0, 2.0, 2);
        }
        let pc = &cfg.pathing;
        let start = nav.centre(nav.nearest_standable(nav.cell_at(Vec2::splat(224.5)).expect("on the map"), 20, pc).expect("ground"));
        // a goal the old 12000-cell search gave up on halfway (found by the probe of 6 December)
        let far = Vec2::new(432.5, 349.5);
        let mut inf = squad_on(nav.clone(), start);
        // Act
        inf.order_on_grid(0, OrderKind::Move, far, None, &cfg.infantry, pc);
        // Assert: every man's way ends at his spot by the goal, not at the cell the search stopped at
        for m in &inf.squads[0].soldiers {
            let end = *m.path.back().expect("a way");
            assert!(end.distance(far) < 6.0, "his way ends {} m from the goal: {end}", end.distance(far));
        }
        // Arrange: a tree with trunks all round it, in a wood
        let wood = land
            .trees
            .iter()
            .map(|&[x, z]| Vec2::new(x as f32 + 0.5, z as f32 + 0.5))
            .filter(|p| p.distance(start) > 30.0 && p.distance(start) < 90.0)
            .max_by_key(|p| land.trees.iter().filter(|&&[x, z]| Vec2::new(x as f32 + 0.5, z as f32 + 0.5).distance(*p) < 4.0).count())
            .expect("a wood");
        let mut inf = squad_on(nav, start);
        // Act: sent into it, 70 s of walking
        inf.order_on_grid(0, OrderKind::Move, wood, None, &cfg.infantry, pc);
        walk(&cfg, &mut inf, 70.0);
        // Assert: they got among the trees
        let d: Vec<f32> = inf.squads[0].soldiers.iter().map(|m| m.pos.distance(wood)).collect();
        assert!(d.iter().all(|&x| x < 6.0), "in the wood: {d:?}");
    }

    #[test]
    fn a_goal_in_deep_water_sends_the_men_to_the_bank_on_their_side() {
        // Arrange: a lake 30 m wide, deep, across a flat field; the squad west of it
        let cfg = cfg();
        let mut nav = NavGrid::flat(100, 1.0);
        for z in 0..100 {
            for x in 40..70 {
                nav.water[x + 100 * z] = 3.0;
            }
        }
        let mut inf = squad_on(nav, Vec2::new(10.0, 50.0));
        // Act: sent to the middle of the lake, 20 s of walking
        inf.order_on_grid(0, OrderKind::Move, Vec2::new(55.0, 50.0), None, &cfg.infantry, &cfg.pathing);
        walk(&cfg, &mut inf, 20.0);
        // Assert: each walked to the west bank, none stood still
        for m in &inf.squads[0].soldiers {
            assert!(m.pos.x > 34.0 && m.pos.x < 40.0, "at the bank: {}", m.pos);
        }
    }

    #[test]
    fn a_way_blocked_on_the_walk_is_searched_again() {
        // Arrange: the squad sent 60 m east on a flat field
        let cfg = cfg();
        let mut inf = squad_on(NavGrid::flat(100, 1.0), Vec2::new(10.0, 50.0));
        let goal = Vec2::new(70.0, 50.0);
        inf.order_on_grid(0, OrderKind::Move, goal, None, &cfg.infantry, &cfg.pathing);
        walk(&cfg, &mut inf, 4.0);
        // Act: a wall across their way (a tank stopped there, a tree felled), open 20 m to the north
        inf.nav.stamp(Vec2::new(40.0, 45.0), Vec2::new(2.0, 50.0), 0.0, 3.0, 2);
        walk(&cfg, &mut inf, 60.0);
        // Assert: round it and there
        let d: Vec<f32> = inf.squads[0].soldiers.iter().map(|m| m.pos.distance(goal)).collect();
        assert!(d.iter().all(|&x| x < 4.0), "there: {d:?}");
    }
}
