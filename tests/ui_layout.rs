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

/// The raiders' cones' button (design/percezione-informazione.md §7, P5): in the file, moved out of the director's
/// drawing (design/interfaccia-v01.md §5) beside the workshop's row, overlapping none of the tank's boxes nor the
/// director's pieces, and its colours parsed (none magenta).
#[test]
fn the_cones_button_sits_clear_of_the_drawing_and_its_colours_read() {
    // Arrange
    let l = Layout::parse(DEFAULT_JSON).unwrap();
    let t = &l.tank;
    // Act
    let (c, o) = (t.cones, t.options);
    // Assert
    assert!(c.w > 0.0 && c.h > 0.0, "in the file: {c:?}");
    let apart = |a: rustline::presentation::ui_layout::Bx, b: rustline::presentation::ui_layout::Bx| a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
    for b in [t.integrity, t.scrap, o, t.reload, t.rounds, t.speed, t.formation] {
        assert!(apart(c, b), "{c:?} over {b:?}");
    }
    // The director's pieces, as the import measured them, with the workshop's row where the game draws it.
    let v = rustline::presentation::v01::layout();
    let (dx, dy) = rustline::presentation::v01::WORKSHOP_SHIFT;
    let bx = |r: [f32; 4], dx: f32, dy: f32| rustline::presentation::ui_layout::Bx { x: r[0] + dx, y: r[1] + dy, w: r[2], h: r[3], ..Default::default() };
    for (name, b) in [
        ("minimap", bx(v.slots.minimap.panel, 0.0, 0.0)),
        ("minimap tab", bx(v.slots.minimap.tab, 0.0, 0.0)),
        ("radio", bx(v.slots.radio.panel, 0.0, 0.0)),
        ("workshop", bx(v.slots.workshop.scrap, dx, dy)),
        ("game menu", bx(v.slots.workshop.menu, dx, dy)),
    ] {
        assert!(apart(c, b), "{c:?} over the {name} {b:?}");
    }
    let pal = l.pal();
    let magenta = bevy::color::Color::srgb(1.0, 0.0, 1.0);
    for col in [pal.notice, pal.spotted, pal.cone, pal.ghost, pal.noise] {
        assert_ne!(bevy::color::Alpha::with_alpha(&col, 1.0), magenta, "a colour missing");
    }
}
