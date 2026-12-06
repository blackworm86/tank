//! The orders' table (design/orders.md, schema v1, step a): config/orders.toml is read beside game.toml, the right
//! click's order and the menu's rows come from it, and one `orders::give` applies every order, "Seguimi" too, refusing
//! a squad whose roles the order's row does not admit.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::squad_view::{Under, menu_rows, primary},
    systems::{
        combat::Rules,
        infantry::{Infantry, Side, Soldier, Squad},
        order_table::{IDS, OrderTable, SHIPPED},
        orders::{self, Command, Field, Task},
        pathing::NavGrid,
    },
};

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// Our squad of two of role 0 at (50, 50), a raider of role 0 at (80, 50).
fn field() -> Infantry {
    let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, 30.0);
    let mut ours = Squad::new(Side::Player, vec![man(Vec2::new(50.0, 50.0)), man(Vec2::new(51.0, 50.0))]);
    (ours.name, ours.num) = ("Squadra 1".into(), 1);
    let foes = Squad::new(Side::Raider, vec![man(Vec2::new(80.0, 50.0))]);
    Infantry { squads: vec![ours, foes], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

/// The table `text` with `old` made `new` in the row `id` (the first time it appears after the row's id).
fn edited(text: &str, id: &str, old: &str, new: &str) -> String {
    let at = text.find(&format!("id = \"{id}\"")).expect("the row");
    let (head, tail) = text.split_at(at);
    format!("{head}{}", tail.replacen(old, new, 1))
}

/// A folder of its own for test `name`, with `text` as its orders.toml.
fn folder(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustline-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    std::fs::write(dir.join("orders.toml"), text).expect("written");
    dir
}

#[test]
fn the_game_reads_config_orders_toml_beside_game_toml() {
    // Arrange: a folder with an orders.toml whose "Seguimi" is called otherwise
    let dir = folder("orders", &edited(SHIPPED, "follow", "name = \"Seguimi\"", "name = \"Dietro al carro\""));
    // Act
    let shipped = cfg();
    let read = cfg().with_orders(&dir.join("game.toml")).expect("the table reads");
    // Assert: the shipped game reads the shipped file, the folder's its own name
    assert_eq!(shipped.infantry.orders.row("follow").name, "Seguimi");
    assert_eq!(shipped.infantry.orders.rows.len(), IDS.len());
    assert_eq!(read.infantry.orders.row("follow").name, "Dietro al carro");
    std::fs::remove_file(dir.join("orders.toml")).ok();
}

#[test]
fn a_bad_orders_toml_stops_the_game_with_its_name() {
    // Arrange: a role the game does not have
    let dir = folder("orders-bad", &edited(SHIPPED, "attack", "roles = [\"all\"]", "roles = [\"pilota\"]"));
    // Act
    let err = cfg().with_orders(&dir.join("game.toml")).expect_err("refused");
    // Assert
    assert!(err.to_string().contains("orders.toml") && err.to_string().contains("pilota"), "{err}");
    std::fs::remove_file(dir.join("orders.toml")).ok();
}

#[test]
fn the_right_click_and_the_menu_follow_the_table() {
    // Arrange: the shipped table, and one where a click on an enemy suppresses and attacking is in the menu
    let inf = field();
    let shipped = OrderTable::builtin();
    let text = edited(SHIPPED, "attack", "gesture = \"click\"", "gesture = \"hold\"");
    let swapped = OrderTable::parse(&edited(&text, "suppress", "gesture = \"hold\"", "gesture = \"click\""), &[]).expect("valid");
    let (foe, at) = (Under::Foe((1, 0)), Vec2::new(80.0, 50.0));
    // Act
    let a = primary(&shipped, &inf, foe, at, None, &[0]);
    let b = primary(&swapped, &inf, foe, at, None, &[0]);
    let rows = menu_rows(&swapped, &inf, foe, at, None, &[0], |_| "predone".into());
    // Assert
    assert_eq!(a, Some(Command::Attack((1, 0))));
    assert_eq!(b, Some(Command::Suppress((1, 0))), "the table says a click on an enemy suppresses");
    let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["Soppressione su: predone", "Attacca: predone", "Ripiega sul carro"]);
    // a click on the tank is "Seguimi" (design/orders.md table 2)
    assert_eq!(primary(&shipped, &inf, Under::Tank, Vec2::ZERO, None, &[0]), Some(Command::Follow));
}

#[test]
fn one_give_applies_seguimi_like_any_order() {
    // Arrange: the squad sent at the raider
    let cfg = cfg();
    let r = rules(&cfg);
    let mut inf = field();
    orders::give(&mut inf, 0, Command::Attack((1, 0)), &r, &mut Field::tank(None));
    assert!(matches!(inf.squads[0].task, Task::Attack { .. }));
    // Act
    let mut f = Field::tank(None);
    let said = orders::give(&mut inf, 0, Command::Follow, &r, &mut f);
    // Assert: the old order wiped, the squad on "Seguimi", its answer on the radio
    assert!(inf.squads[0].follows, "not following");
    assert_eq!(inf.squads[0].task, Task::Free);
    assert_eq!(said.as_deref(), Some("Ricevuto, vi seguiamo."));
    assert_eq!(f.radio.last().map(|l| l.1.as_str()), Some("Ricevuto, vi seguiamo."));
}

#[test]
fn give_refuses_an_order_the_table_keeps_from_the_squads_roles() {
    // Arrange: "attack" only for a role the squad (all role 0) does not have
    let shipped = cfg();
    let mut cfg = cfg();
    let other = cfg.role[1].id.clone();
    let roles: Vec<&str> = cfg.role.iter().map(|d| d.id.as_str()).collect();
    cfg.infantry.orders = OrderTable::parse(&edited(SHIPPED, "attack", "roles = [\"all\"]", &format!("roles = [\"{other}\"]")), &roles).expect("valid");
    let mut inf = field();
    // Act
    let said = orders::give(&mut inf, 0, Command::Attack((1, 0)), &rules(&cfg), &mut Field::tank(None));
    // Assert: nothing given, the squad as it was; the shipped table gives it
    assert_eq!(said, None);
    assert_eq!(inf.squads[0].task, Task::Free);
    assert!(orders::give(&mut inf, 0, Command::Attack((1, 0)), &rules(&shipped), &mut Field::tank(None)).is_some());
    assert!(matches!(inf.squads[0].task, Task::Attack { .. }));
}
