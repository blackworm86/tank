//! The thin walls against a whole hull (production/porting-gaps/ia-mezzi.md, "Muri di voxel e prova dello scafo
//! intero"): the port's ground is the voxel columns read bilinearly (`VoxelMap::ground_at`), its voxels a quarter metre,
//! so a wall one or two voxels thick lies between the points a hull samples. The JS (1 m voxels, a hull's points read
//! whole columns) never lets a hull over a wall taller than its step; nor may the port, whatever the wall's thickness.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    content::data::{Content, load},
    horde::{
        drive::{Drive, Hull, drive_along},
        drive_rules,
    },
    systems::tank::{DriveInput, Ground, Tank},
};

const DT: f32 = 1.0 / 60.0;
/// The port's voxel, metres.
const VOX: f32 = 0.25;

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
}

/// A flat field 100 m a side, 1 m of ground, and a wall `thick` voxels thick and `tall` metres over it, its near face
/// on the line through (50, 50) at right angles to `bearing` (radians, 0 toward +z): read as `VoxelMap::ground_at`
/// reads the columns.
struct Wall {
    thick: i32,
    tall: f32,
    bearing: f32,
}

impl Wall {
    /// The column (ix, iz)'s ground, metres.
    fn column(&self, ix: i32, iz: i32) -> f32 {
        let c = Vec2::new((ix as f32 + 0.5) * VOX, (iz as f32 + 0.5) * VOX);
        let d = (c - Vec2::splat(50.0)).dot(Vec2::new(self.bearing.sin(), self.bearing.cos()));
        if d >= 0.0 && d < self.thick as f32 * VOX { 1.0 + self.tall } else { 1.0 }
    }

    /// How far past the wall's near face (x, z) is, metres.
    fn past(&self, p: Vec2) -> f32 {
        (p - Vec2::splat(50.0)).dot(Vec2::new(self.bearing.sin(), self.bearing.cos()))
    }
}

impl Ground for Wall {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        if !(0.0..=100.0).contains(&x) || !(0.0..=100.0).contains(&z) {
            return None;
        }
        let (fx, fz) = (x / VOX - 0.5, z / VOX - 0.5);
        let (x0, z0) = (fx.floor() as i32, fz.floor() as i32);
        let (tx, tz) = (fx - x0 as f32, fz - z0 as f32);
        let g = self.column(x0, z0) * (1.0 - tx) * (1.0 - tz) + self.column(x0 + 1, z0) * tx * (1.0 - tz) + self.column(x0, z0 + 1) * (1.0 - tx) * tz + self.column(x0 + 1, z0 + 1) * tx * tz;
        Some((g, 0.0))
    }

    /// The tallest of the four columns round the point, as `VoxelMap` gives it.
    fn top(&self, x: f32, z: f32) -> Option<f32> {
        if !(0.0..=100.0).contains(&x) || !(0.0..=100.0).contains(&z) {
            return None;
        }
        let (x0, z0) = ((x / VOX - 0.5).floor() as i32, (z / VOX - 0.5).floor() as i32);
        Some([(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|&(dx, dz)| self.column(x0 + dx, z0 + dz)).fold(f32::NEG_INFINITY, f32::max))
    }
}

/// The walls tried: one and two voxels thick, 2 and 3 m tall (taller than any hull's step, 1.5 m), met square and at
/// 30 degrees.
fn walls(step: f32) -> Vec<Wall> {
    let mut out = Vec::new();
    for thick in [1, 2] {
        for tall in [step + 0.5, step + 1.5] {
            for bearing in [0.0, 30f32.to_radians()] {
                out.push(Wall { thick, tall, bearing });
            }
        }
    }
    out
}

#[test]
fn the_command_tank_never_drives_over_a_thin_wall_taller_than_its_step() {
    let (cfg, _) = shipped();
    for w in walls(cfg.tank.step_max_m) {
        // 12 m short of the wall, heading straight at it, full speed for 6 s
        let start = Vec2::splat(50.0) - Vec2::new(w.bearing.sin(), w.bearing.cos()) * 12.0;
        let mut t = Tank::new(&cfg.tank, &w, start, w.bearing);
        let mut most = f32::NEG_INFINITY;
        for _ in 0..(6.0 / DT) as usize {
            t.drive(&cfg.tank, &w, DriveInput { fwd: 1.0, turn: 0.0, fast: true }, DT);
            most = most.max(w.past(t.pos));
        }
        assert!(most < 0.0, "a wall {} voxel(s) thick, {} m tall, at {:.0} degrees: the tank's centre {most:.2} m past it", w.thick, w.tall, w.bearing.to_degrees());
    }
}

#[test]
fn a_raider_hull_never_drives_over_a_thin_wall_taller_than_its_step() {
    let (cfg, c) = shipped();
    let r = drive_rules(&c);
    for w in walls(cfg.tank.step_max_m) {
        let dir = Vec2::new(w.bearing.sin(), w.bearing.cos());
        // a buggy and a truck, 12 m short of the wall, driving to a point 20 m beyond it
        for (rad, hull) in [(1.6, Hull { top: 8.0, turn: 1.5, tracked: false }), (2.6, Hull { top: 6.0, turn: 1.0, tracked: true })] {
            let start = Vec2::splat(50.0) - dir * 12.0;
            let mut d = Drive { id: 4, pos: start, heading: w.bearing, rad, path: vec![Vec2::splat(50.0) + dir * 20.0], moving: true, ..Default::default() };
            let mut most = f32::NEG_INFINITY;
            for _ in 0..(8.0 / DT) as usize {
                drive_along(&w, &r, &mut d, hull, &[], DT);
                most = most.max(w.past(d.pos));
            }
            assert!(
                most < 0.0,
                "a wall {} voxel(s) thick, {} m tall, at {:.0} degrees: a hull of {rad} m, its centre {most:.2} m past it",
                w.thick,
                w.tall,
                w.bearing.to_degrees()
            );
        }
    }
}

/// A wall `thick` voxels thick, 2.5 m over the ground, 8 m long, built of rock into a real map with its near face
/// `ahead` metres in front of `from` along `dir`, at right angles to it turned by `slant` (radians): laid voxel by voxel
/// along its line, so a slanted one touches its neighbours only at the corners, as a drawn wall does.
fn build_wall(m: &mut rustline::world::VoxelMap, from: Vec2, dir: Vec2, ahead: f32, slant: f32, thick: i32) -> (Vec2, Vec2) {
    let n = Vec2::from_angle(slant).rotate(dir);
    let along = Vec2::new(-n.y, n.x);
    let face = from + dir * ahead;
    let vm = m.voxel_m;
    let rise = (2.5 / vm) as i32;
    let mut k = -4.0;
    while k <= 4.0 {
        for t in 0..thick {
            let p = face + along * k + n * (t as f32 * vm);
            let (ix, iz) = ((p.x / vm) as i32, (p.y / vm) as i32);
            let g = i32::from(m.column(ix as usize, iz as usize).0);
            for y in g..g + rise {
                m.world.set(ix, y, iz, m.ids.rock, 0).expect("in the map");
            }
        }
        k += vm * 0.5;
    }
    m.world.commit(usize::MAX);
    (face, n)
}

#[test]
fn on_a_real_map_the_tank_stops_at_a_thin_wall_square_or_slanted() {
    let (cfg, _) = shipped();
    for (slant, thick) in [(0.0, 1), (30f32.to_radians(), 1), (0.0, 2), (45f32.to_radians(), 2)] {
        let mut m = rustline::world::generate_map(&cfg, 7).expect("the map generates");
        let t0 = Tank::spawn(&cfg.tank, &m, m.side_m()).expect("a dry spot");
        let dir = Vec2::new(t0.heading.sin(), t0.heading.cos());
        let (face, n) = build_wall(&mut m, t0.pos, dir, cfg.tank.half_length_m + 5.0, slant, thick);
        let mut t = Tank::new(&cfg.tank, &m, t0.pos, t0.heading);
        let mut most = f32::NEG_INFINITY;
        for _ in 0..(5.0 / DT) as usize {
            t.drive(&cfg.tank, &m, DriveInput { fwd: 1.0, turn: 0.0, fast: true }, DT);
            most = most.max((t.pos - face).dot(n));
        }
        assert!(most < 0.0, "slant {:.0}, {thick} voxel(s): the tank's centre {most:.2} m past the wall's face", slant.to_degrees());
        assert!(most > -(cfg.tank.half_length_m + 2.0), "slant {:.0}: it drove up to the wall ({most:.2} m)", slant.to_degrees());
    }
}
