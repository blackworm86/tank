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
fn the_closed_radio_always_shows_between_the_top_blocks() {
    // Arrange: the shipped layout (the director, 2026-12-17: the radio always between the two top blocks)
    let l = Layout::parse(DEFAULT_JSON).unwrap();
    // Act
    let none_yet = l.radio_shown(false, None, 30.0);
    let long_after = l.radio_shown(false, Some(5.0), 600.0);
    let open = l.radio_shown(true, None, 30.0);
    // Assert
    assert_eq!(none_yet, 1.0, "closed, before any message: the box with its tab");
    assert_eq!(long_after, 1.0, "closed, ten minutes after the last message");
    assert_eq!(open, 1.0);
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

/// The cones' button (interface v03, design/interfaccia-v01.md section 6): the director's CONES button, as the import
/// measured it, overlapping neither the minimap, the radio, the workshop, the game menu nor the view's turning buttons,
/// and the cones' colours parsed (none magenta).
#[test]
fn the_cones_button_sits_clear_of_the_drawing_and_its_colours_read() {
    // Arrange
    let l = Layout::parse(DEFAULT_JSON).unwrap();
    let v = rustline::presentation::v01::layout();
    let bx = |r: [f32; 4]| rustline::presentation::ui_layout::Bx { x: r[0], y: r[1], w: r[2], h: r[3], ..Default::default() };
    let apart = |a: rustline::presentation::ui_layout::Bx, b: rustline::presentation::ui_layout::Bx| a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
    // Act
    let c = bx(v.buttons["CONES_0"]);
    // Assert
    assert!(c.w > 0.0 && c.h > 0.0, "in the file: {c:?}");
    for (name, b) in [
        ("minimap", bx(v.slots.minimap.panel)),
        ("radio", bx(v.slots.radio.panel)),
        ("workshop", bx(v.slots.workshop.scrap)),
        ("game menu", bx(v.slots.workshop.menu)),
        ("turn right", bx(v.buttons["ROT_CW"])),
        ("turn left", bx(v.buttons["ROT_CCW"])),
    ] {
        assert!(apart(c, b), "{c:?} over the {name} {b:?}");
    }
    let pal = l.pal();
    let magenta = bevy::color::Color::srgb(1.0, 0.0, 1.0);
    for col in [pal.notice, pal.spotted, pal.cone, pal.ghost, pal.noise] {
        assert_ne!(bevy::color::Alpha::with_alpha(&col, 1.0), magenta, "a colour missing");
    }
}

/// A PNG's width and height, from its header.
fn png_size(path: &std::path::Path) -> (u32, u32) {
    let b = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(&b[1..4], b"PNG", "{} is not a PNG", path.display());
    let n = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    (n(16), n(20))
}

#[test]
fn every_v01_sprite_has_its_picture_and_the_cover_shields_are_the_directors_16_by_16() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ui/v01");
    for name in rustline::presentation::v01::SPRITES {
        assert!(dir.join(format!("{name}.png")).is_file(), "{name}.png missing");
    }
    for q in 0..3 {
        assert_eq!(png_size(&dir.join(format!("COVER_{q}.png"))), (16, 16), "COVER_{q}");
    }
}

#[test]
fn the_radios_columns_drawn_longer_are_all_alike_in_the_directors_drawing() {
    use bevy::{
        asset::RenderAssetUsages,
        image::{CompressedImageFormats, Image, ImageSampler, ImageType},
    };
    let (a, b) = rustline::presentation::hud::RADIO_ALIKE;
    for name in ["RADIO", "RADIO_EXP"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/ui/v01/{name}.png"));
        let bytes = std::fs::read(&path).expect("the radio's picture");
        let img = Image::from_buffer(&bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::Default, RenderAssetUsages::default()).expect("a PNG");
        let (w, h) = (img.width() as usize, img.height() as usize);
        let data = img.data.as_ref().expect("its pixels");
        let px = |x: usize, y: usize| &data[(y * w + x) * 4..(y * w + x) * 4 + 4];
        for x in a as usize..b as usize {
            for y in 0..h {
                assert_eq!(px(x, y), px(a as usize, y), "{name}: column {x} differs at row {y}: the radio would stretch out of shape");
            }
        }
    }
}
