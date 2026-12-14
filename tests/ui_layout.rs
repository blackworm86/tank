//! The interface's layout file (config/interfaccia.json, tools/ui-editor): the shipped one reads, a saved change is
//! taken, a broken save keeps the layout in use.

use std::{
    fs,
    time::{Duration, SystemTime},
};

use rustline::presentation::ui_layout::{DEFAULT_JSON, Layout, UiLayout};

/// Writes `text` to `path` with a modification time `secs` after the epoch's 2026, so each write is seen as new.
fn write(path: &std::path::Path, text: &str, secs: u64) {
    fs::write(path, text).unwrap();
    let f = fs::File::options().write(true).open(path).unwrap();
    f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_790_000_000 + secs)).unwrap();
}

#[test]
fn the_shipped_layout_reads() {
    let l = Layout::parse(DEFAULT_JSON).unwrap();
    assert_eq!(l.tank.integrity.n, 25.0, "the director's drawing: 25 segments");
    assert!(l.cards_y(true) > l.cards_y(false));
    assert_eq!(l.colors.squads.len(), 4, "four squads at most");
    assert_eq!(l.colors.forms.len(), 6, "a colour for each formation");
}

#[test]
fn a_saved_change_is_taken_and_a_broken_one_is_not() {
    let path = std::env::temp_dir().join(format!("rustline-ui-layout-{}.json", std::process::id()));
    write(&path, DEFAULT_JSON, 1);
    let mut lay = UiLayout::watch(&path);
    let k = lay.l.tank.options.x;
    assert!(!lay.reload(), "nothing changed");
    write(&path, &DEFAULT_JSON.replacen("\"options\": { \"x\": 394", "\"options\": { \"x\": 300", 1), 2);
    assert!(lay.reload());
    assert_eq!(lay.l.tank.options.x, 300.0);
    assert_ne!(k, 300.0);
    write(&path, "{ \"tank\": ", 3);
    assert!(!lay.reload(), "a broken file is not taken");
    assert_eq!(lay.l.tank.options.x, 300.0);
    fs::remove_file(&path).ok();
}

/// The raiders' cones' button (design/percezione-informazione.md §7, P5): in the file, on the tank's top row beside the
/// options, overlapping none of that row's boxes, and its colours parsed (none magenta).
#[test]
fn the_cones_button_sits_beside_the_options_and_its_colours_read() {
    // Arrange
    let l = Layout::parse(DEFAULT_JSON).unwrap();
    let t = &l.tank;
    // Act
    let (c, o) = (t.cones, t.options);
    // Assert
    assert!(c.w > 0.0 && c.h > 0.0, "in the file: {c:?}");
    assert_eq!(c.y, o.y, "on the options' row");
    assert!(c.x >= o.x + o.w, "right of the options");
    let apart = |a: rustline::presentation::ui_layout::Bx, b: rustline::presentation::ui_layout::Bx| a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
    for b in [t.integrity, t.scrap, t.options, t.reload, t.rounds, t.speed, t.formation] {
        assert!(apart(c, b), "{c:?} over {b:?}");
    }
    let pal = l.pal();
    let magenta = bevy::color::Color::srgb(1.0, 0.0, 1.0);
    for col in [pal.notice, pal.spotted, pal.cone, pal.ghost, pal.noise] {
        assert_ne!(bevy::color::Alpha::with_alpha(&col, 1.0), magenta, "a colour missing");
    }
}
