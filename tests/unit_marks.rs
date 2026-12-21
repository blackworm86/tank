//! The marks on each unit (the director, 2026-12-20: «le icone del tipo e di status … devono stare tutte SOPRA la testa
//! del soldato, in modo da mostrare completamente il modello; sposta invece la barra della vita SOTTO al modello»):
//! through the game's own camera at its nearest and farthest zoom, with and without «unità grandi», every icon stands
//! clear over the figure as drawn and every health bar under it, for a man, a Horde vehicle and the tank.

use std::path::PathBuf;

use bevy::camera::{CameraProjection, PerspectiveProjection, primitives::Aabb};
use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::{
        hud::sign_box,
        ui_layout::UiLayout,
        unit_marks::{Figure, Volume, figure_of, man_figure, man_k},
    },
    systems::infantry::Soldier,
};

fn cfg() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// The drawing the director plays on, 1920 x 1080 (a whole scale, paint.rs).
const SCREEN: Vec2 = Vec2::new(1920.0, 1080.0);

/// The play camera at one end of its zoom (config `[camera]`): `dist` metres back from `target` along its `pitch`,
/// its `fov`; a world point to the drawing's pixels as `Camera::world_to_viewport` gives them (y down).
fn camera(target: Vec3, dist: f32, pitch_deg: f32, fov_deg: f32) -> impl Fn(Vec3) -> Option<Vec2> {
    let p = pitch_deg.to_radians();
    let eye = target + Vec3::new(0.0, p.sin(), p.cos()) * dist;
    let view = Transform::from_translation(eye).looking_at(target, Vec3::Y).to_matrix().inverse();
    let proj = PerspectiveProjection { fov: fov_deg.to_radians(), aspect_ratio: SCREEN.x / SCREEN.y, ..default() }.get_clip_from_view();
    let m = proj * view;
    move |w: Vec3| {
        let c = m * w.extend(1.0);
        if c.w <= 0.0 {
            return None;
        }
        let n = c.truncate() / c.w;
        Some(Vec2::new((n.x + 1.0) * 0.5 * SCREEN.x, (1.0 - n.y) * 0.5 * SCREEN.y))
    }
}

/// Both ends of the zoom: near (dist_min at pitch_near) and far (dist_max at pitch_far).
fn zooms(c: &GameConfig) -> [(f32, f32, &'static str); 2] {
    [(c.camera.dist_min_m, c.camera.pitch_near_deg, "vicino"), (c.camera.dist_max_m, c.camera.pitch_far_deg, "lontano")]
}

/// Points all over an upright cylinder `h` tall and `r` round on `feet`: the man as he is drawn.
fn cylinder(feet: Vec3, h: f32, r: f32) -> Vec<Vec3> {
    let mut out = Vec::new();
    for i in 0..=12 {
        let y = h * i as f32 / 12.0;
        for k in 0..24 {
            let a = std::f32::consts::TAU * k as f32 / 24.0;
            out.push(feet + Vec3::new(a.cos() * r, y, a.sin() * r));
        }
    }
    out
}

/// The corners and the middles of the edges of a box `half` round, placed by `tr`: a part of a model, boxed as the
/// game measures it (unit_marks.rs `measure_volumes`).
fn part(tr: Transform, half: Vec3) -> (Vec<Vec3>, Volume) {
    let gt = GlobalTransform::from(tr);
    let mut pts = Vec::new();
    for x in [-1.0, 0.0, 1.0] {
        for y in [-1.0, 0.0, 1.0] {
            for z in [-1.0, 0.0, 1.0] {
                pts.push(gt.transform_point(Vec3::new(x, y, z) * half));
            }
        }
    }
    let v = Volume::of_mesh(&Aabb::from_min_max(-half, half), &gt);
    (pts, v)
}

/// A model of parts as the game measures it (unit_marks.rs `measure_volumes`): its points and its parts' boxes.
fn model(parts: &[(Transform, Vec3)]) -> (Vec<Vec3>, Vec<Volume>) {
    let mut pts = Vec::new();
    let mut vols = Vec::new();
    for &(tr, half) in parts {
        let (p, v) = part(tr, half);
        pts.extend(p);
        vols.push(v);
    }
    (pts, vols)
}

/// The highest and lowest rows the model's points reach on the screen, and the points there.
fn reach(pts: &[Vec3], project: &impl Fn(Vec3) -> Option<Vec2>) -> (f32, f32, Vec<Vec2>) {
    let on: Vec<Vec2> = pts.iter().map(|p| project(*p).expect("on screen")).collect();
    let top = on.iter().map(|q| q.y).fold(f32::INFINITY, f32::min);
    let foot = on.iter().map(|q| q.y).fold(f32::NEG_INFINITY, f32::max);
    (top, foot, on)
}

/// `icons` over the model and `bar` under it: none holds a point of the model, the icons wholly over its top and the
/// bar wholly under its foot.
fn assert_clear(what: &str, icons: &[Rect], bar: Rect, pts: &[Vec3], project: &impl Fn(Vec3) -> Option<Vec2>) {
    let (top, foot, on) = reach(pts, project);
    for r in icons {
        assert!(r.max.y <= top, "{what}: an icon's foot at {} is under the figure's top {top}", r.max.y);
        assert!(!on.iter().any(|q| r.contains(*q)), "{what}: an icon covers the figure");
    }
    assert!(bar.min.y >= foot, "{what}: the bar's top at {} is over the figure's foot {foot}", bar.min.y);
    assert!(!on.iter().any(|q| bar.contains(*q)), "{what}: the bar covers the figure");
}

/// Where on the field the units stand round the camera's target: the middle, the sides, near and far.
const SPOTS: [Vec2; 5] = [Vec2::new(0.0, 0.0), Vec2::new(-14.0, 0.0), Vec2::new(14.0, 0.0), Vec2::new(0.0, -10.0), Vec2::new(0.0, 8.0)];

#[test]
fn a_mans_icons_stand_over_his_figure_and_his_bar_under_it_at_both_zooms_and_sizes() {
    // Arrange
    let c = cfg();
    let lay = UiLayout::default();
    let (m, gap) = (&lay.l.marks, lay.l.marks.gap);
    let target = Vec3::new(50.0, 3.0, 50.0);
    for (dist, pitch, zoom) in zooms(&c) {
        let project = camera(target, dist, pitch, c.camera.fov_deg);
        for big in [false, true] {
            let k = man_k(&c, big);
            for crouch in [false, true] {
                for spot in SPOTS {
                    let mut man = Soldier::new(0, target.xz() + spot, target.y, 0.0, 100.0);
                    man.crouch = crouch;
                    let h = c.infantry.body_h_m * k * if crouch { c.infantry.crouch_k } else { 1.0 };
                    let pts = cylinder(Vec3::new(man.pos.x, man.y, man.pos.y), h, c.infantry.body_r_m * k);
                    // Act: his full row of 16 px icons, a band's row of 32 px signs (its state and the radio), his
                    // squad's sign over the row and alone; his health bar and the taking's under it
                    let f: Figure = man_figure(&c.infantry, k, &man, &project).expect("on screen");
                    let mut icons = f.row(gap, m.icon_gap, &vec![m.icon; m.row_max]);
                    icons.extend(f.row(gap, m.icon_gap, &[32.0, 32.0]));
                    icons.extend([sign_box(f.head(gap), &lay.l.sign, true), sign_box(f.head(gap), &lay.l.sign, false)]);
                    let bar = f.bar(gap, m.man_bar.w, m.man_bar.h);
                    let take = m.take_under(bar);
                    // Assert
                    let what = format!("uomo {zoom}, grandi {big}, accucciato {crouch}, a {spot}");
                    assert_clear(&what, &icons, bar, &pts, &project);
                    assert_clear(&what, &[], take, &pts, &project);
                    assert!(take.min.y > bar.max.y, "{what}: the taking's bar under the health bar");
                }
            }
        }
    }
}

#[test]
fn the_old_icon_at_two_and_a_half_metres_covered_a_large_man() {
    // Arrange: the rule before 2026-12-20, the icon's foot 2.5 m over the feet, with «unità grandi»
    let c = cfg();
    let target = Vec3::new(50.0, 3.0, 50.0);
    let (dist, pitch, _) = zooms(&c)[0];
    let project = camera(target, dist, pitch, c.camera.fov_deg);
    let k = man_k(&c, true);
    let pts = cylinder(target, c.infantry.body_h_m * k, c.infantry.body_r_m * k);
    // Act
    let foot = project(target + Vec3::Y * 2.5).expect("on screen");
    let old = Rect::new(foot.x - 8.0, foot.y - 16.0, foot.x + 8.0, foot.y);
    let (_, _, on) = reach(&pts, &project);
    // Assert: this fixture tells the two rules apart
    assert!(on.iter().any(|q| old.contains(*q)), "the old icon covered the large man's head");
}

#[test]
fn a_vehicles_and_the_tanks_marks_stand_clear_of_their_models_at_both_zooms() {
    // Arrange
    let c = cfg();
    let lay = UiLayout::default();
    let (m, gap) = (&lay.l.marks, lay.l.marks.gap);
    let target = Vec3::new(50.0, 3.0, 50.0);
    for (dist, pitch, zoom) in zooms(&c) {
        let project = camera(target, dist, pitch, c.camera.fov_deg);
        for spot in SPOTS {
            let feet = target + Vec3::new(spot.x, 0.0, spot.y);
            for heading in [0.0f32, 0.7, 2.3] {
                let turn = Quat::from_rotation_y(heading);
                // a truck: its cab and its bed, turned
                let truck = model(&[
                    (Transform::from_translation(feet + turn * Vec3::new(0.0, 1.3, 1.6)).with_rotation(turn), Vec3::new(1.1, 1.3, 0.9)),
                    (Transform::from_translation(feet + turn * Vec3::new(0.0, 1.0, -1.0)).with_rotation(turn), Vec3::new(1.2, 1.0, 1.8)),
                ]);
                // the Chief's big hull
                let chief = model(&[(Transform::from_translation(feet + Vec3::Y * 1.5).with_rotation(turn), Vec3::new(2.0, 1.5, 3.0))]);
                // the tank: its hull, its turret and its gun turned another way, a whip antenna
                let gun = Quat::from_rotation_y(heading + 1.1);
                let tank = model(&[
                    (Transform::from_translation(feet + Vec3::Y * 0.8).with_rotation(turn), Vec3::new(c.tank.half_width_m, 0.8, c.tank.half_length_m)),
                    (Transform::from_translation(feet + Vec3::Y * 1.9).with_rotation(gun), Vec3::new(1.0, 0.35, 1.2)),
                    (Transform::from_translation(feet + Vec3::Y * 1.9 + gun * Vec3::new(0.0, 0.0, 2.6)).with_rotation(gun), Vec3::new(0.1, 0.1, 1.6)),
                    (Transform::from_translation(feet + turn * Vec3::new(-0.8, 3.0, -1.4)), Vec3::new(0.03, 1.0, 0.03)),
                ]);
                for (what, (pts, parts), bar) in [("mezzo", truck, m.veh_bar), ("capo", chief, m.big_bar), ("carro", tank, m.tank_bar)] {
                    // Act: the eye's cell and a warlord's name's line over it, its bar under it
                    let f = figure_of(&parts, feet, &project).expect("on screen");
                    let icons = [f.over(gap, 32.0, 28.0, 0.0), f.over(gap, 120.0, 12.0, 0.0)];
                    let r = f.bar(gap, bar.w, bar.h);
                    // Assert
                    assert_clear(&format!("{what} {zoom}, a {spot}, rotta {heading}"), &icons, r, &pts, &project);
                }
            }
        }
    }
}

#[test]
fn a_row_starts_with_the_type_on_the_head_and_runs_right_one_step_apart() {
    // Arrange: the shipped row (the director, 2026-12-20: all icons 16 x 16, the states right of the type's)
    let m = UiLayout::default().l.marks;
    let f = Figure { x: 400.0, top: 300.0, foot: 380.0, half_w: 10.0 };
    // Act
    let row = f.row(m.gap, m.icon_gap, &vec![m.icon; m.row_max]);
    // Assert: the type's icon centred on the axis, the others at a fixed step to its right, all on one line
    assert_eq!(row.len(), m.row_max);
    assert_eq!(row[0].center().x, 400.0);
    for w in row.windows(2) {
        assert_eq!(w[1].min.x - w[0].min.x, m.icon + m.icon_gap);
        assert_eq!((w[1].max.y, w[1].height()), (w[0].max.y, m.icon));
    }
    assert_eq!((m.icon, m.row_max), (16.0, 4));
}

#[test]
fn the_shipped_bars_are_at_least_the_lines_four_pixels() {
    // Arrange
    let lay = UiLayout::default();
    let m = lay.l.marks;
    // Act
    let bars = [m.man_bar, m.veh_bar, m.big_bar, m.tank_bar, m.take_bar];
    // Assert: the director's least line (2026-12-16) and a gap that keeps them off the figure
    assert!(bars.iter().all(|b| b.h >= 4.0 && b.w > 0.0), "{bars:?}");
    assert!(m.gap >= 1.0);
}

#[test]
fn every_icon_the_game_loads_is_a_sixteen_pixel_png_on_disk() {
    // Arrange: the director's icons (5a6b7f91), by the names the game loads them
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/ui/v01/icone16");
    for name in rustline::presentation::v01::ICONS16 {
        // Act: the PNG's header, its width and height in the IHDR chunk
        let bytes = std::fs::read(dir.join(format!("{name}.png"))).unwrap_or_else(|e| panic!("{name}.png: {e}"));
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "{name}.png is a PNG");
        let wh = (u32::from_be_bytes(bytes[16..20].try_into().unwrap()), u32::from_be_bytes(bytes[20..24].try_into().unwrap()));
        // Assert
        assert_eq!(wh, (16, 16), "{name}.png");
    }
    // and every type icon named in the mapping is one of them
    for id in ["r_flame", "r_mortar", "r_bomber", "dog", "bike", "buggy", "technical", "truck", "r_tank", "r_spg", "boss", "jeep", "htrack"] {
        if let Some(rustline::presentation::unit_marks::TypeIcon::Icon(n)) = rustline::presentation::unit_marks::type_icon(id) {
            assert!(rustline::presentation::v01::ICONS16.contains(&n), "{id} → {n}");
        } else {
            panic!("{id} has no 16 px icon");
        }
    }
}

#[test]
fn the_crown_goes_over_a_warlords_vehicle_and_never_over_a_depot_or_the_radio_post() {
    use rustline::presentation::unit_marks::{TypeIcon, veh_icon};
    // Arrange/Act/Assert: the Horde's structures carry a title («POSTO RADIO») but no type icon (the director,
    // 2026-12-21: «Togli la corona»)
    assert_eq!(veh_icon("depot", true, true), None, "the radio post");
    assert_eq!(veh_icon("depot", false, true), None, "a depot");
    // a warlord's vehicle keeps the crown, the Chief his own tank, the others their kind's
    assert_eq!(veh_icon("technical", true, false), Some(TypeIcon::Icon("capo")));
    assert_eq!(veh_icon("boss", true, false), Some(TypeIcon::Icon("carro_capo")));
    assert_eq!(veh_icon("boss", false, false), Some(TypeIcon::Icon("carro_capo")));
    assert_eq!(veh_icon("buggy", false, false), Some(TypeIcon::Icon("buggy")));
}
