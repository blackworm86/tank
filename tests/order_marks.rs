//! An order's mark on the ground (design/orders.md section 1, schema step c): a point where they go, the fan of a
//! sector of the table's width and depth, an arrow to the raider attacked; it lasts while the order does and goes with
//! it (a new order, "Seguimi", the raider down).

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::Rules,
        infantry::{Infantry, MarkTo, OrderKind, OrderMark, Side, Soldier, Squad},
        order_table::{OrderTable, SHIPPED},
        orders::{self, Command, Field},
        pathing::NavGrid,
    },
};

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// Our squad of two at (50, 50), a raider at (80, 50).
fn field() -> Infantry {
    let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, 30.0);
    let mut ours = Squad::new(Side::Player, vec![man(Vec2::new(50.0, 50.0)), man(Vec2::new(51.0, 50.0))]);
    (ours.name, ours.num) = ("Squadra 1".into(), 1);
    let foes = Squad::new(Side::Raider, vec![man(Vec2::new(80.0, 50.0))]);
    Infantry { squads: vec![ours, foes], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

fn give(cfg: &GameConfig, inf: &mut Infantry, cmd: Command) {
    orders::give(inf, 0, cmd, &rules(cfg), &mut Field::tank(None)).expect("the order is taken");
}

fn ground(at: Vec2, face: Option<f32>, append: bool) -> Command {
    Command::Ground { kind: OrderKind::Cover, at, face, quiet: false, append }
}

#[test]
fn a_move_leaves_a_point_and_a_dragged_one_the_tables_sector() {
    // Arrange
    let mut cfg = cfg();
    let mut inf = field();
    // Act / Assert: into cover there, a point
    give(&cfg, &mut inf, ground(Vec2::new(60.0, 60.0), None, false));
    assert_eq!(inf.squads[0].mark, Some(OrderMark::Point(Vec2::new(60.0, 60.0))));
    // a bearing dragged: the fan of the riflemen's sector (the squad's role)
    give(&cfg, &mut inf, ground(Vec2::new(60.0, 60.0), Some(0.5), false));
    assert_eq!(inf.squads[0].mark, Some(OrderMark::Sector { at: Vec2::new(60.0, 60.0), face: 0.5, arc: 90f32.to_radians(), depth: 50.0 }));
    // the table says how deep: 25 m in the table, 25 m on the ground
    let at = SHIPPED.find("role = \"rifle\"").expect("the riflemen's sector");
    let text = format!("{}{}", &SHIPPED[..at], SHIPPED[at..].replacen("depth_m = 50.0", "depth_m = 25.0", 1));
    cfg.infantry.orders = OrderTable::parse(&text, &[]).expect("valid");
    give(&cfg, &mut inf, ground(Vec2::new(60.0, 60.0), Some(0.5), false));
    assert!(matches!(inf.squads[0].mark, Some(OrderMark::Sector { depth: 25.0, .. })), "{:?}", inf.squads[0].mark);
}

#[test]
fn the_mark_stays_through_a_stop_and_goes_with_a_new_order() {
    // Arrange: a point given
    let cfg = cfg();
    let mut inf = field();
    give(&cfg, &mut inf, ground(Vec2::new(60.0, 60.0), None, false));
    // Act / Assert: a stop after it keeps the order's mark
    give(&cfg, &mut inf, ground(Vec2::new(70.0, 70.0), None, true));
    assert_eq!(inf.squads[0].mark, Some(OrderMark::Point(Vec2::new(60.0, 60.0))));
    // "Fermi qui" leaves none; "Seguimi" neither
    give(&cfg, &mut inf, Command::Hold);
    assert_eq!(inf.squads[0].mark, None);
    give(&cfg, &mut inf, ground(Vec2::new(60.0, 60.0), None, false));
    give(&cfg, &mut inf, Command::Follow);
    assert_eq!(inf.squads[0].mark, None);
}

#[test]
fn an_attack_points_at_the_raider_until_he_is_down() {
    // Arrange
    let cfg = cfg();
    let mut inf = field();
    give(&cfg, &mut inf, Command::Attack((1, 0)));
    assert_eq!(inf.squads[0].mark, Some(OrderMark::Arrow(MarkTo::Foe((1, 0)))));
    // Act: the raider down, a few upkeeps
    inf.squads[1].soldiers[0].hp = 0.0;
    for _ in 0..240 {
        orders::upkeep(&mut inf, &rules(&cfg), 1.0 / 60.0);
    }
    // Assert: the attack over, its arrow gone
    assert_eq!(inf.squads[0].mark, None);
}
