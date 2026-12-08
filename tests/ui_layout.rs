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
