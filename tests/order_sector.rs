//! The sector by click, drag, release (design/orders.md section 4, schema step d): where the button went down is where
//! the squad goes, the drag's bearing its axis, and its width and depth the squad's narrowest role's in the orders'
//! table (riflemen 90 degrees, a machine gunner 45, a sniper 30 and deep); the fan held and marked on the ground is
//! that one, and beyond its depth is out of it.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::Rules,
        infantry::{Infantry, OrderKind, OrderMark, Side, Soldier, Squad},
        orders::{self, Command, Field, Sector},
        pathing::NavGrid,
    },
};

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// Our squad of the roles `roles` at (50, 50).
fn squad_of(cfg: &GameConfig, roles: &[&str]) -> Infantry {
    let men = roles
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let r = cfg.role.iter().position(|d| d.id == *id).expect("a role of the game");
            Soldier::new(r, Vec2::new(50.0 + i as f32, 50.0), 1.0, 0.0, 30.0)
        })
        .collect();
    let mut q = Squad::new(Side::Player, men);
    (q.name, q.num) = ("Squadra 1".into(), 1);
    Infantry { squads: vec![q], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

/// The sector squad `roles` holds after a drag from (60, 60) along bearing 0.5: width in whole degrees, depth, the
/// sector, the mark on the ground.
fn dragged(roles: &[&str]) -> (f32, f32, Sector, Option<OrderMark>) {
    let cfg = cfg();
    let mut inf = squad_of(&cfg, roles);
    let at = Vec2::new(60.0, 60.0);
    orders::give(&mut inf, 0, Command::Ground { kind: OrderKind::Cover, at, face: Some(0.5), quiet: false, append: false }, &rules(&cfg), &mut Field::tank(None)).expect("taken");
    let sec = inf.squads[0].sector.expect("a sector held");
    (sec.arc.to_degrees().round(), sec.depth, sec, inf.squads[0].mark)
}

#[test]
fn riflemen_hold_90_degrees_a_machine_gunner_45_a_sniper_30_and_deep() {
    // Arrange / Act
    let rifle = dragged(&["rifle", "rifle", "rifle"]);
    let mg = dragged(&["rifle", "mg", "scout"]);
    let sniper = dragged(&["sniper", "scout"]);
    // Assert: the table's widths and depths, from where the button went down along the drag
    assert_eq!((rifle.0, rifle.1), (90.0, 50.0));
    assert_eq!((mg.0, mg.1), (45.0, 80.0), "the narrowest role leads the sector");
    assert_eq!((sniper.0, sniper.1), (30.0, 150.0));
    assert_eq!((rifle.2.at, rifle.2.face), (Vec2::new(60.0, 60.0), 0.5));
    // the mark on the ground is the sector held
    assert_eq!(mg.3, Some(OrderMark::Sector { at: Vec2::new(60.0, 60.0), face: 0.5, arc: mg.2.arc, depth: 80.0 }));
}

#[test]
fn beyond_its_depth_is_out_of_the_sector() {
    // Arrange: the riflemen's 50 m sector along bearing 0.5
    let (_, _, sec, _) = dragged(&["rifle"]);
    let ahead = Vec2::new(0.5f32.sin(), 0.5f32.cos());
    // Act / Assert
    assert!(sec.holds(sec.at + ahead * 49.0));
    assert!(!sec.holds(sec.at + ahead * 51.0), "51 m out along its axis is past its depth");
    assert!(!sec.holds(sec.at - ahead * 10.0), "behind it");
}
