//! The minimap and the sector map (porting phase 4, sub-phase b): js/hud.js `minimapImage`, `drawMinimap`,
//! `drawSectorMap`, `objective` at commit 35266ce.
//!
//! The map's image is made from the voxel columns, one pixel a metre: the top material's colour lit by its height,
//! fords and deep water in their own colours. It is made a few rows a frame (`ui.minimap_rows` in data/), never whole at
//! once: a blast sweeps the rows round it, and while the map changes a whole sweep runs every `minimap_full_s` (the
//! JS's `world.mapDirty`, made cheap enough for a 1 km map).
//!
//! On a map bigger than `minimap_span_m` the minimap shows that many metres round the tank, not the whole map (at
//! 1 km the whole would leave the explored part a few pixels wide); the sector map (G) opens on the whole map and the
//! mouse wheel zooms it in on the tank.
//! Over it the fog of war ([`Fog`]) by the 3D view's rule (design/fog-of-war.md): a pixel a 1 m cell, nearest, the
//! never seen solid black, the known but unseen under a grey veil, the edges stepped as the voxels'.
//! The map turns with the view, its top where the camera looks.

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use super::{
    hud::sq_color,
    interface::{Screen, seen_men},
    paint::{Align, Paint, hc, hex, rgba},
};
use crate::{
    config::GameConfig,
    content::data::Content,
    systems::{
        fog::Fog,
        infantry::{Infantry, Side},
        loadout::{Catalog, Loadout},
        mission::Mission,
        tank::Tank,
    },
    world::VoxelMap,
};

/// The minimap's images: the map and the fog, and when each was last made.
/// A mark the campaign puts on the minimap, in world metres (js/campaign.js `minimapMarks`, js/systems/intel.js
/// `intelMinimap`, js/systems/recon.js `callFireMinimap`, the trail of js/content/base/missions.js): what the JS showed
/// there and not on the ground.
#[derive(Clone, Debug)]
pub enum MiniMark {
    /// A ring of `r` metres.
    Ring { at: Vec2, r: f32, col: Color },
    /// A filled zone of `r` metres with its rim (a rumour's, design/ia-generale.md §4.2).
    Zone { at: Vec2, r: f32, col: Color },
    /// A filled dot of `r` metres (at least a pixel and a half).
    Dot { at: Vec2, r: f32, col: Color },
    /// A square flag in a dark frame, 4 m a half side (a camp found).
    Flag { at: Vec2, col: Color },
    /// A letter, upright (the "?" of what was heard, of a cache near).
    Tag { at: Vec2, text: &'static str, col: Color },
    /// An overlook: a small triangle.
    Tri { at: Vec2, col: Color },
    /// A cache found: a small diamond.
    Diamond { at: Vec2, col: Color },
    /// A mine seen: a small cross.
    Cross { at: Vec2, col: Color },
    /// A ring of `r` metres; out of what the map shows, an arrow on its rim toward it ([`on_rim`]): what must be known
    /// however far (where the hunt's leader comes in from, design/fazioni.md §4.2).
    Far { at: Vec2, r: f32, col: Color },
}

/// The minimap's marks: the campaign's systems fill `next` during a frame, and at the start of the next frame they
/// become `shown`, the ones the maps draw (a frame late, so no system has to run before the maps).
#[derive(Resource, Default)]
pub struct MiniMarks {
    /// Filled this frame.
    pub next: Vec<MiniMark>,
    /// Drawn this frame (last frame's).
    pub shown: Vec<MiniMark>,
}

/// The frame's start: last frame's marks are shown, the new ones begin empty.
pub fn clear_marks(mut marks: ResMut<MiniMarks>) {
    let m = &mut *marks;
    std::mem::swap(&mut m.next, &mut m.shown);
    m.next.clear();
}

#[derive(Resource, Default)]
pub struct MinimapImages {
    /// The map, a pixel a metre.
    pub map: Option<Handle<Image>>,
    /// The fog, a pixel a fog cell.
    pub fog: Option<Handle<Image>>,
    /// The fog's look the image shows.
    pub fog_looks: u32,
    /// Real seconds since the map's image was last swept whole.
    pub map_age_s: f32,
    /// The rows being made again: the next and the end (exclusive), metres.
    pub sweep: Option<(u32, u32)>,
    /// Rows blasts touched since, not yet swept: the first and the last, metres.
    pub dirty: Option<(u32, u32)>,
}

impl MinimapImages {
    /// Rows `z0..=z1` (metres, clamped to `n`) must be made again: they join the dirty band.
    pub fn touch(&mut self, z0: f32, z1: f32, n: u32) {
        let (a, b) = (z0.max(0.0) as u32, (z1.max(0.0) as u32).min(n.saturating_sub(1)));
        if a > b {
            return;
        }
        self.dirty = Some(self.dirty.map_or((a, b), |(x, y)| (x.min(a), y.max(b))));
    }

    /// The rows to make this frame, at most `per`, and the sweep moved on (`None` when done). A sweep not running
    /// starts on the dirty band, or on the whole map when `whole`.
    pub fn next_rows(&mut self, per: u32, n: u32, whole: bool) -> std::ops::Range<u32> {
        if self.sweep.is_none() {
            if whole {
                self.sweep = Some((0, n));
                self.dirty = None;
            } else if let Some((a, b)) = self.dirty.take() {
                self.sweep = Some((a, b + 1));
            }
        }
        let Some((r, end)) = self.sweep else { return 0..0 };
        let to = (r + per.max(1)).min(end);
        self.sweep = (to < end).then_some((to, end));
        r..to
    }
}

/// The map's colour at a metre: the top voxel's material lit by the height, water by its depth (`minimapImage`).
pub fn map_pixel(map: &VoxelMap, colors: &[u32; 256], x: f32, z: f32) -> [u8; 4] {
    let [nx, _, nz] = map.world.dims();
    let ix = ((x / map.voxel_m) as usize).min(nx - 1);
    let iz = ((z / map.voxel_m) as usize).min(nz - 1);
    let (ground, top) = map.column(ix, iz);
    let depth = f32::from(top - ground) * map.voxel_m;
    let (col, k) = if depth > 0.05 {
        (if depth >= 1.3 { 0x3e6470 } else { 0x6c8f86 }, 1.0)
    } else {
        let id = if top > 0 { map.world.get(ix as i32, i32::from(top) - 1, iz as i32).0 } else { 0 };
        let h = f32::from(top) * map.voxel_m;
        (colors[id as usize], 0.72 + (h / 22.0).min(1.0) * 0.45)
    };
    let ch = |s: u32| ((((col >> s) & 255) as f32) * k).min(255.0) as u8;
    [ch(16), ch(8), ch(0), 255]
}

fn new_image(n: u32, nearest: bool) -> Image {
    let mut img = Image::new_fill(Extent3d { width: n, height: n, depth_or_array_layers: 1 }, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    img.sampler = if nearest { ImageSampler::nearest() } else { ImageSampler::linear() };
    img
}

/// The map's image, a few rows a frame (`rows`): all of it at first, then the rows blasts touched and, while the map
/// changes, a whole sweep every `full_s` seconds; the fog's on each new look.
#[allow(clippy::too_many_arguments)]
pub fn refresh_images(map: &VoxelMap, map_changed: bool, fog: Option<&Fog>, mi: &mut MinimapImages, images: &mut Assets<Image>, dt: f32, rows: u32, full_s: f32) {
    mi.map_age_s += dt;
    let n = map.side_m().round() as u32;
    let fresh = match &mi.map {
        Some(h) => images.get(h).is_none_or(|img| img.width() != n),
        None => true,
    };
    if fresh {
        let img = new_image(n, true);
        match &mi.map {
            Some(h) => {
                if let Some(mut old) = images.get_mut(h) {
                    *old = img;
                }
            }
            None => mi.map = Some(images.add(img)),
        }
        mi.sweep = None;
    }
    let whole = fresh || (map_changed && mi.map_age_s > full_s);
    if whole {
        mi.map_age_s = 0.0;
    }
    let band = mi.next_rows(rows, n, whole);
    if !band.is_empty()
        && let Some(h) = &mi.map
        && let Some(mut img) = images.get_mut(h)
        && let Some(d) = img.data.as_mut()
    {
        let colors = map.materials.colors();
        for z in band {
            for x in 0..n {
                let i = (x + n * z) as usize * 4;
                d[i..i + 4].copy_from_slice(&map_pixel(map, &colors, x as f32 + 0.5, z as f32 + 0.5));
            }
        }
    }
    let Some(fog) = fog else { return };
    if mi.fog.is_some() && mi.fog_looks == fog.looks {
        return;
    }
    mi.fog_looks = fog.looks;
    let g = fog.g as u32;
    let mut img = new_image(g, true);
    let states = super::fog_view::view_states(&fog.vis_t, &fog.exp_t, fog.g);
    if let Some(d) = img.data.as_mut() {
        for (i, s) in states.iter().enumerate() {
            let px: [u8; 4] = match *s {
                super::fog_view::NEVER => [0, 0, 0, 255],
                super::fog_view::MEMORY => [70, 70, 76, 150],
                _ => [0, 0, 0, 0],
            };
            d[i * 4..i * 4 + 4].copy_from_slice(&px);
        }
    }
    match &mi.fog {
        Some(h) => {
            if let Some(mut old) = images.get_mut(h) {
                *old = img;
            }
        }
        None => mi.fog = Some(images.add(img)),
    }
}

/// The ground plane's mapping: camera right and forward on the ground (the view's real bearing).
fn ground_axes(gt: &GlobalTransform) -> (Vec2, Vec2) {
    let f = gt.forward().as_vec3().xz().normalize_or(Vec2::new(0.0, -1.0));
    (Vec2::new(-f.y, f.x), f)
}

/// Everything the minimap draws, gathered by the systems.
pub struct MiniView<'a> {
    /// The map, its images, the fog.
    pub map: &'a VoxelMap,
    /// See `map`.
    pub mi: &'a MinimapImages,
    /// See `map`.
    pub fog: Option<&'a Fog>,
    /// The men and who of them is seen.
    pub inf: Option<&'a Infantry>,
    /// See `inf`.
    pub seen: &'a [Vec<bool>],
    /// The tank, the mission, the radio's reach.
    pub tank: Option<&'a Tank>,
    /// See `tank`.
    pub mission: Option<&'a Mission>,
    /// See `tank`.
    pub radio: f32,
    /// Where the run started (the tank's spawn), metres.
    pub start: Vec2,
    /// The camera.
    pub cam: (&'a Camera, &'a GlobalTransform),
    /// What the map shows: its centre and the metres across (the whole map: its middle and its side times 1.05).
    pub centre: Vec2,
    /// See `centre`.
    pub span: f32,
    /// The radar's blips (where unseen raiders stood at its last sweep), how old the sweep is (0-1 of its period),
    /// its reach round the tank (0: none).
    pub blips: Vec<Vec2>,
    /// See `blips`.
    pub blip_age: f32,
    /// See `blips`.
    pub radar: f32,
    /// The campaign's marks.
    pub marks: &'a [MiniMark],
}

/// Where a point `d` pixels from a map's middle shows on its rim, `half` pixels from the middle to a side: the point of
/// the rim on the way to it, `None` when it is on the map itself.
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::presentation::minimap::on_rim;
/// assert_eq!(on_rim(Vec2::new(30.0, -90.0), 100.0), None, "on the map");
/// assert_eq!(on_rim(Vec2::new(100.0, -400.0), 100.0), Some(Vec2::new(25.0, -100.0)), "out by the top, on the way");
/// assert_eq!(on_rim(Vec2::new(-200.0, 100.0), 100.0), Some(Vec2::new(-100.0, 50.0)), "out by the left");
/// ```
pub fn on_rim(d: Vec2, half: f32) -> Option<Vec2> {
    let far = d.abs().max_element();
    (far > half).then(|| d * (half / far))
}

/// One campaign mark on the minimap, `k` pixels a metre; the map's middle at `c`, `half` pixels from it to a side.
fn draw_mark(p: &mut Paint, m: &MiniMark, to_mini: &dyn Fn(Vec2) -> Vec2, k: f32, c: Vec2, half: f32) {
    const S: f32 = 4.5; // the symbols' half size, pixels (the JS's 13 px letters)
    match *m {
        MiniMark::Ring { at, r, col } => {
            let q = to_mini(at);
            p.circle(q.x, q.y, r * k, None, Some((col, 2.0)));
        }
        MiniMark::Far { at, r, col } => {
            let q = to_mini(at);
            match on_rim(q - c, half - 2.0 * S) {
                None => p.circle(q.x, q.y, r * k, None, Some((col, 2.0))),
                Some(d) => {
                    let (at, to) = (c + d, d.normalize_or_zero());
                    p.triangle(at + to * 2.0 * S, at - to * S + to.perp() * 1.5 * S, at - to * S - to.perp() * 1.5 * S, col);
                }
            }
        }
        MiniMark::Zone { at, r, col } => {
            let q = to_mini(at);
            p.circle(q.x, q.y, (r * k).max(3.0), Some(col), Some((col.with_alpha(0.8), 1.0)));
        }
        MiniMark::Dot { at, r, col } => {
            let q = to_mini(at);
            p.circle(q.x, q.y, (r * k).max(1.5), Some(col), None);
        }
        MiniMark::Flag { at, col } => {
            let (q, s2) = (to_mini(at), 4.0 * k);
            p.fill_rect(q.x - s2 - 1.0, q.y - s2 - 1.0, s2 * 2.0 + 2.0, s2 * 2.0 + 2.0, hex("#1d1b1a"));
            p.fill_rect(q.x - s2, q.y - s2, s2 * 2.0, s2 * 2.0, col);
        }
        MiniMark::Tag { at, text, col } => {
            let q = to_mini(at);
            p.text_b(text, q.x, q.y, 13.0, col, Align::Center);
        }
        MiniMark::Tri { at, col } => {
            let q = to_mini(at);
            p.triangle(q + Vec2::new(0.0, -S), q + Vec2::new(S, S * 0.8), q + Vec2::new(-S, S * 0.8), col);
        }
        MiniMark::Diamond { at, col } => {
            let q = to_mini(at);
            p.triangle(q + Vec2::new(0.0, -S), q + Vec2::new(S * 0.8, 0.0), q + Vec2::new(-S * 0.8, 0.0), col);
            p.triangle(q + Vec2::new(0.0, S), q + Vec2::new(S * 0.8, 0.0), q + Vec2::new(-S * 0.8, 0.0), col);
        }
        MiniMark::Cross { at, col } => {
            let q = to_mini(at);
            p.line(q.x - S, q.y - S, q.x + S, q.y + S, col, 2.0);
            p.line(q.x - S, q.y + S, q.x + S, q.y - S, col, 2.0);
        }
    }
}

/// What a map of side `n` shows in a window of `span` metres (js `drawMinimap` shows the whole: `n * 1.05`): the whole
/// map round its middle when it fits, else `span` round `focus` (the tank).
pub fn view_of(n: f32, span: f32, focus: Option<Vec2>) -> (Vec2, f32) {
    let whole = n * 1.05;
    match focus {
        Some(f) if span < whole => (f, span),
        _ => (Vec2::splat(n / 2.0), whole),
    }
}

/// The view that frames what is known: the explored box and the tank, a tenth more and 16 m round it, at least `min`
/// and at most the whole map (legibility test of 2026-12-15: the maps showed the whole sector, two thirds of it black
/// fog). None before the first look.
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::presentation::minimap::explored_fit;
/// let (c, span) = explored_fit(300.0, Some(Vec2::new(100.0, 100.0)), Some([60.0, 80.0, 140.0, 120.0]), 60.0).unwrap();
/// assert_eq!((c, span), (Vec2::new(100.0, 100.0), 80.0 * 1.1 + 16.0), "the box and the tank, with the margin");
/// assert_eq!(explored_fit(300.0, None, Some([0.0, 0.0, 10.0, 10.0]), 60.0).unwrap().1, 60.0, "never closer than min");
/// assert_eq!(explored_fit(300.0, None, Some([0.0, 0.0, 300.0, 300.0]), 60.0).unwrap().1, 315.0, "the whole at most");
/// assert!(explored_fit(300.0, None, None, 60.0).is_none());
/// ```
pub fn explored_fit(side: f32, focus: Option<Vec2>, explored: Option<[f32; 4]>, min: f32) -> Option<(Vec2, f32)> {
    let [x0, z0, x1, z1] = explored?;
    let whole = side * 1.05;
    let (mut lo, mut hi) = (Vec2::new(x0, z0), Vec2::new(x1, z1));
    if let Some(f) = focus {
        (lo, hi) = (lo.min(f), hi.max(f));
    }
    Some(((lo + hi) / 2.0, ((hi - lo).max_element() * 1.1 + 16.0).clamp(min.min(whole), whole)))
}

/// js/hud.js `drawMinimap`: the map at (x0, y0), S pixels a side, turned with the view, on its own panel.
pub fn draw_minimap(p: &mut Paint, v: &MiniView, x0: f32, y0: f32, sz: f32) {
    p.panel(x0 - 6.0, y0 - 6.0, sz + 12.0, sz + 12.0);
    draw_minimap_bare(p, v, x0, y0, sz, hex("#2a1e18"));
}

/// The map alone at (x0, y0), S pixels a side, on `ground` where it has none: the director's minimap draws it in
/// its black square (interface v01).
pub fn draw_minimap_bare(p: &mut Paint, v: &MiniView, x0: f32, y0: f32, sz: f32, ground: Color) {
    let n = v.map.side_m();
    p.clip(x0, y0, sz, sz);
    p.fill_rect(x0, y0, sz, sz, ground);
    let (r, f) = ground_axes(v.cam.1);
    let k = sz / v.span;
    let c = Vec2::new(x0 + sz / 2.0, y0 + sz / 2.0);
    let to_mini = |w: Vec2| -> Vec2 {
        let d = w - v.centre;
        c + Vec2::new(r.dot(d), -f.dot(d)) * k
    };
    let rot = (-f.x).atan2(-f.y);
    let side = n * k;
    if let Some(h) = &v.mi.map {
        let mc = to_mini(Vec2::splat(n / 2.0));
        p.image(h, mc.x - side / 2.0, mc.y - side / 2.0, side, side, Color::WHITE, rot);
    }
    if let (Some(h), Some(fog)) = (&v.mi.fog, v.fog) {
        let fs = fog.g as f32 * crate::systems::fog::CELL_M * k;
        let off = (fs - side) / 2.0;
        // The fog's image covers g cells from the corner: its centre is off the map's by half the extra.
        let fc = to_mini(Vec2::splat(fog.g as f32 * crate::systems::fog::CELL_M / 2.0));
        let _ = off;
        p.image(h, fc.x - fs / 2.0, fc.y - fs / 2.0, fs, fs, Color::WHITE, rot);
    }
    // The start: a green flag with a cross.
    let flag = |p: &mut Paint, at: Vec2, col: Color, s2: f32| {
        let q = to_mini(at);
        let s2 = s2 * k;
        p.fill_rect(q.x - s2 - 1.0, q.y - s2 - 1.0, s2 * 2.0 + 2.0, s2 * 2.0 + 2.0, hex("#1d1b1a"));
        p.fill_rect(q.x - s2, q.y - s2, s2 * 2.0, s2 * 2.0, col);
        q
    };
    let q = flag(p, v.start, hex("#7fc85a"), 4.0);
    p.fill_rect(q.x - k, q.y - 2.5 * k, 2.0 * k, 5.0 * k, hex("#1d1b1a"));
    p.fill_rect(q.x - 2.5 * k, q.y - k, 5.0 * k, 2.0 * k, hex("#1d1b1a"));
    // The exit (the fortress' kind 'exit'): a gold square in a gold frame.
    if let Some(m) = v.mission {
        let q = to_mini(m.exit);
        p.stroke_rect(q.x - 7.0 * k, q.y - 7.0 * k, 14.0 * k, 14.0 * k, hc::GOLD, 2.4);
        p.fill_rect(q.x - 3.0 * k, q.y - 3.0 * k, 6.0 * k, 6.0 * k, hc::GOLD);
    }
    // The campaign's marks (the people, the jobs, the camps, what intel found, the trail, the calls for fire).
    for m in v.marks {
        draw_mark(p, m, &to_mini, k, c, sz / 2.0);
    }
    // The radio ring, dashed.
    if let Some(t) = v.tank {
        let steps = 64;
        for i in (0..steps).step_by(2) {
            let a0 = i as f32 / steps as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / steps as f32 * std::f32::consts::TAU;
            let p0 = to_mini(t.pos + Vec2::new(a0.cos(), a0.sin()) * v.radio);
            let p1 = to_mini(t.pos + Vec2::new(a1.cos(), a1.sin()) * v.radio);
            p.line(p0.x, p0.y, p1.x, p1.y, rgba(79, 227, 224, 0.85), 1.2);
        }
    }
    // The radar's blips, fading before the next sweep, and its reach dashed (js `minimapBlips`).
    if let Some(t) = v.tank
        && v.radar > 0.0
    {
        let a = (1.0 - v.blip_age * 0.7).max(0.25);
        for &b in &v.blips {
            let q = to_mini(b);
            p.circle(q.x, q.y, (3.0 + (v.blip_age * 3.0) % 3.0) * k.max(0.6), None, Some((rgba(255, 106, 74, a), 1.6)));
        }
        let steps = 48;
        for i in (0..steps).step_by(2) {
            let (a0, a1) = (i as f32 / steps as f32 * std::f32::consts::TAU, (i + 1) as f32 / steps as f32 * std::f32::consts::TAU);
            let (p0, p1) = (to_mini(t.pos + Vec2::new(a0.cos(), a0.sin()) * v.radar), to_mini(t.pos + Vec2::new(a1.cos(), a1.sin()) * v.radar));
            p.line(p0.x, p0.y, p1.x, p1.y, rgba(255, 106, 74, 0.35), 1.0);
        }
    }
    // The player's view: the screen's corners carried down to the ground.
    let (cam, gt) = v.cam;
    if let Some(vp) = cam.logical_viewport_size() {
        let ground_y = v.tank.map_or(0.0, |t| t.y);
        let pts: Vec<Vec2> = [Vec2::ZERO, Vec2::new(vp.x, 0.0), vp, Vec2::new(0.0, vp.y)]
            .iter()
            .filter_map(|&s| {
                let ray = cam.viewport_to_world(gt, s).ok()?;
                let d = ray.direction.as_vec3();
                let t = if d.y < -0.02 { ((ground_y - ray.origin.y) / d.y).min(600.0) } else { 600.0 };
                let w = ray.origin + d * t;
                Some(to_mini(w.xz()))
            })
            .collect();
        if pts.len() == 4 {
            let mut closed = pts.clone();
            closed.push(pts[0]);
            p.polyline(&closed, rgba(255, 240, 200, 0.9), 1.3);
        }
    }
    // The men: ours in their squad's colour, the raiders red while seen.
    if let Some(inf) = v.inf {
        for (si, sq) in inf.squads.iter().enumerate() {
            let col = if sq.side == Side::Player {
                sq_color(inf.number(si) - 1)
            } else {
                hex("#ff5a40")
            };
            for (mi, m) in sq.soldiers.iter().enumerate() {
                if !m.alive() || !v.seen.get(si).and_then(|s| s.get(mi)).copied().unwrap_or(true) {
                    continue;
                }
                let q = to_mini(m.pos);
                let s = (1.6 * k).max(2.0);
                p.fill_rect(q.x - s / 2.0, q.y - s / 2.0, s, s, col);
            }
        }
    }
    // The tank: a cyan arrow along its heading.
    if let Some(t) = v.tank {
        let q = to_mini(t.pos);
        let fwd = Vec2::new(t.heading.sin(), t.heading.cos());
        let side = Vec2::new(fwd.y, -fwd.x);
        let m = |a: f32, b: f32| -> Vec2 {
            let w = t.pos + side * a + fwd * b;
            let d = to_mini(w) - q;
            q + d / k * (sz / 180.0).max(0.6)
        };
        let (tip, l, r2, back) = (m(0.0, 6.0), m(4.0, -4.0), m(-4.0, -4.0), m(0.0, -2.0));
        p.triangle(tip, l, back, hc::CYAN);
        p.triangle(tip, r2, back, hc::CYAN);
    }
    p.unclip();
    // Each squad's number where it stands, upright.
    if let Some(inf) = v.inf {
        for (si, sq) in inf.squads.iter().enumerate() {
            // a ward has no number (the refugees we escort)
            if sq.side != Side::Player || sq.ward {
                continue;
            }
            let ours = inf.number(si);
            let alive: Vec<Vec2> = sq.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
            if alive.is_empty() {
                continue;
            }
            let q = to_mini(alive.iter().copied().sum::<Vec2>() / alive.len() as f32);
            if q.x < x0 || q.y < y0 || q.x > x0 + sz || q.y > y0 + sz {
                continue;
            }
            let col = sq_color(ours - 1);
            let sel = inf.selected == Some(si);
            p.rrect(q.x - 7.0, q.y - 16.0, 14.0, 13.0, 3.0, Some(if sel { col } else { rgba(20, 24, 20, 0.85) }), Some(col));
            p.text(ours.to_string(), q.x, q.y - 9.0, 10.0, if sel { hex("#101010") } else { col }, Align::Center);
        }
    }
}

/// The data both maps need, read from the world.
#[allow(clippy::too_many_arguments)]
fn gather<'a>(
    cfg: &GameConfig,
    content: Option<&Content>,
    cat: Option<&Catalog>,
    lo: Option<&Loadout>,
    map: &'a VoxelMap,
    mi: &'a MinimapImages,
    fog: Option<&'a Fog>,
    inf: Option<&'a Infantry>,
    tank: Option<&'a Tank>,
    mission: Option<&'a Mission>,
    cam: (&'a Camera, &'a GlobalTransform),
    seen: &'a mut Vec<Vec<bool>>,
    span: f32,
    start: Option<Vec2>,
    tight: bool,
) -> MiniView<'a> {
    if let Some(inf) = inf {
        seen_men(cfg, content, cat, lo, inf, fog, tank, seen);
    }
    let side = map.side_m();
    // what is known, framed, when it fits in `span`: `tight` (the minimap) just round it, else (the big map, `span`
    // its zoom) at `span` round its middle; closer than the known part, or before the first look, as before
    let focus = tank.map(|t| t.pos);
    let (centre, span) = match explored_fit(side, focus, fog.and_then(|f| f.explored), cfg.hud.sector_zoom_min_m) {
        Some((c, fit)) if fit <= span + 0.5 => (c, if tight { fit } else { span }),
        _ => view_of(side, span, focus),
    };
    MiniView {
        map,
        mi,
        fog,
        inf,
        seen,
        tank,
        mission,
        radio: cfg.infantry.radio_range_m,
        start: start.unwrap_or(Vec2::new(cfg.tank.spawn_at[0], cfg.tank.spawn_at[1]) * side),
        cam,
        centre,
        span,
        blips: Vec::new(),
        blip_age: 0.0,
        radar: 0.0,
        marks: &[],
    }
}

/// The sector's lines under the minimap (a campaign's `sector_line` writes them; the director, 2026-12-17: the
/// objective out of the radio's corner): `short` in play, `full` in the tactical pause; both empty off a campaign.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjectiveLines {
    /// The Horde's clock and the mission's progress.
    pub short: Vec<String>,
    /// Every line: the stage, the land, the mission, its progress, the trail, the jobs.
    pub full: Vec<String>,
}

/// `s` cut into lines no wider than `max_w` in the pixel letters of `size`, at the spaces (a word wider than that
/// stands alone on its line).
pub fn wrap_px(s: &str, size: f32, max_w: f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let next = if cur.is_empty() { word.to_owned() } else { format!("{cur} {word}") };
        if !cur.is_empty() && Paint::measure_px(&next, size) > max_w {
            out.push(std::mem::replace(&mut cur, word.to_owned()));
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The sector's lines under the minimap's tab, right-aligned to its frame, on a dark ground: the first (the Horde's
/// clock) in the notice's yellow, the others white.
fn draw_objective(p: &mut Paint, lines: &[String], b: &super::ui_layout::Bx, mm: &super::v01::Minimap, pal: &super::ui_layout::Pal) {
    let rows: Vec<(String, bool)> = lines.iter().enumerate().flat_map(|(i, l)| wrap_px(l, b.size, b.w).into_iter().map(move |r| (r, i == 0))).collect();
    if rows.is_empty() {
        return;
    }
    let right = mm.panel[0] + mm.panel[2];
    let top = mm.tab[1] + mm.tab[3] + b.gap;
    let w = rows.iter().map(|r| Paint::measure_px(&r.0, b.size)).fold(0.0, f32::max);
    p.fill_rect(right - w - 2.0 * b.pad, top, w + 2.0 * b.pad, b.step * rows.len() as f32 + 2.0 * b.pad, rgba(0, 0, 0, 0.75));
    for (j, (r, first)) in rows.iter().enumerate() {
        p.text_px(r.clone(), right - b.pad, top + b.pad + b.step * (j as f32 + 0.5), b.size, if *first { pal.notice } else { pal.text }, Align::Right);
    }
}

/// The minimap at the top right and the sector's lines under it (js/hud.js `drawHUD`, "minimap and objective").
#[allow(clippy::too_many_arguments)]
pub fn draw_minimap_hud(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
    real: Res<Time<Real>>,
    (content, cat, lo): (Option<Res<Content>>, Option<Res<Catalog>>, Option<Res<Loadout>>),
    (map, fog, inf, mission): (Option<Res<VoxelMap>>, Option<Res<Fog>>, Option<Res<Infantry>>, Option<Res<Mission>>),
    mut mi: ResMut<MinimapImages>,
    mut images: ResMut<Assets<Image>>,
    tanks: Query<&Tank>,
    cams: Query<(&Camera, &GlobalTransform), With<super::camera::RtsCamera>>,
    mut seen: Local<Vec<Vec<bool>>>,
    (_play, radar, start, marks): (Option<Res<crate::campaign::sector::SectorPlay>>, Option<Res<crate::systems::active::Passives>>, Option<Res<crate::systems::StartPos>>, Option<Res<MiniMarks>>),
    mut blasts: MessageReader<crate::systems::Blast>,
    mut ui: ResMut<super::interface::UiState>,
    (vt, lines, lay): (Res<Time<Virtual>>, Option<Res<ObjectiveLines>>, Res<super::ui_layout::UiLayout>),
) -> Result<(), String> {
    let Some(map) = map else { return Ok(()) };
    let n = map.side_m().round() as u32;
    for b in blasts.read() {
        // the crater and what falls round it (a collapse reaches a few metres past the blast)
        let r = b.radius_m + 8.0;
        mi.touch(b.at.z - r, b.at.z + r, n);
    }
    refresh_images(&map, map.is_changed(), fog.as_deref(), &mut mi, &mut images, real.delta_secs(), cfg.hud.minimap_rows, cfg.hud.minimap_full_s);
    if *screen != Screen::Play {
        return Ok(());
    }
    let Some(cam) = cams.iter().next() else { return Ok(()) };
    let tank = tanks.single().ok();
    let mut v = gather(&cfg, content.as_deref(), cat.as_deref(), lo.as_deref(), &map, &mi, fog.as_deref(), inf.as_deref(), tank, mission.as_deref(), cam, &mut seen, cfg.hud.minimap_span_m, start.map(|s| s.0), true);
    if let Some(r) = radar.as_deref() {
        (v.blips, v.blip_age, v.radar) = (r.blips.clone(), r.age, r.radar);
    }
    if let Some(m) = marks.as_deref() {
        v.marks = &m.shown;
    }
    // the director's panel (interface v01, design/interfaccia-v01.md): the map in its black square, the tab under its
    // right end opens the big map (as G)
    // the view's block, top right (paint.rs `Zone`)
    paint.zone(super::paint::Zone::View);
    let mm = &super::v01::layout().slots.minimap;
    paint.piece("MAP_MINI", Color::WHITE);
    let [px, py, pw, ph] = mm.panel;
    paint.solid(px, py, pw, ph);
    let [ix, iy, isz, _] = mm.inner;
    draw_minimap_bare(&mut paint, &v, ix, iy, isz, Color::BLACK);
    let [tx, ty, tw, th] = Paint::tab_zone(mm.tab, super::hud::TAB_PAD);
    paint.solid(tx, ty, tw, th);
    paint.command(tx, ty, tw, th, "Mappa del settore (M)");
    if paint.hover(tx, ty, tw, th) && paint.click {
        paint.click = false;
        ui.want_map = true;
    }
    // the sector's lines under it: short in play, whole in the tactical pause; none once the fight is over (the end
    // panel holds the screen)
    let over = mission.as_deref().is_some_and(|m| m.outcome != crate::systems::mission::Outcome::Playing);
    if let Some(l) = lines.as_deref().filter(|_| !over) {
        let pause = super::hud::command_mode(&vt, *screen, mission.as_deref());
        draw_objective(&mut paint, if pause { &l.full } else { &l.short }, &lay.l.objective, mm, &lay.pal);
    }
    paint.zone(super::paint::Zone::Screen);
    Ok(())
}

/// The line under the minimap: how far the exit is, or, in the last stand (`SectorPlay.last`), how far the Horde's
/// gate the waves come from (nobody leaves by it).
pub fn objective_line(at_exit: bool, dist: f32, last_stand: bool) -> String {
    if last_stand {
        format!("Cancello dell'Orda · {dist:.0} m")
    } else if at_exit {
        "USCITA · Invio: lascia il settore".to_string()
    } else {
        format!("Uscita · {dist:.0} m")
    }
}

/// The sector map's span after a wheel turn of `dy` notches: each notch in a fifth closer, out a fifth further, within
/// `min` and `whole` metres.
pub fn sector_zoom(span: f32, dy: f32, min: f32, whole: f32) -> f32 {
    (span * 0.8_f32.powf(dy)).clamp(min.min(whole), whole)
}

/// Iteration 161: the sector seen from above, full size (G); the game waits.
#[allow(clippy::too_many_arguments)]
pub fn draw_sector_map(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
    (content, cat, lo): (Option<Res<Content>>, Option<Res<Catalog>>, Option<Res<Loadout>>),
    (map, fog, inf, mission): (Option<Res<VoxelMap>>, Option<Res<Fog>>, Option<Res<Infantry>>, Option<Res<Mission>>),
    mi: Res<MinimapImages>,
    tanks: Query<&Tank>,
    cams: Query<(&Camera, &GlobalTransform), With<super::camera::RtsCamera>>,
    mut seen: Local<Vec<Vec<bool>>>,
    (scroll, mut zoom): (Res<bevy::input::mouse::AccumulatedMouseScroll>, Local<Option<f32>>),
    (campaign, start, marks): (Option<Res<crate::campaign::CampaignRun>>, Option<Res<crate::systems::StartPos>>, Option<Res<MiniMarks>>),
    mut ui: ResMut<super::interface::UiState>,
) -> Result<(), String> {
    if *screen != Screen::SectorMap {
        *zoom = None;
        return Ok(());
    }
    let Some(map) = map else { return Ok(()) };
    let Some(cam) = cams.iter().next() else { return Err(crate::hud_err!("nessuna camera per la mappa del settore")) };
    // the director's big map (MAP_EXPANDED, design/interfaccia-v01.md, answer R17): the frame over the paused game,
    // the map in its black square, the tab (▲) on its corner closes it as G and Esc do
    // in the middle of the screen (paint.rs `Zone`)
    paint.zone(super::paint::Zone::Middle);
    let bm = &super::v01::layout().slots.bigmap;
    paint.piece("MAP_EXPANDED", Color::WHITE);
    let [px, py, pw, ph] = bm.panel;
    paint.solid(px, py, pw, ph);
    let [x0, y0, sz, _] = bm.inner;
    // The wheel zooms on the tank, from the whole map down to `sector_zoom_min_m` across; it opens on what is known.
    let whole = map.side_m() * 1.05;
    let fit = explored_fit(map.side_m(), tanks.single().ok().map(|t| t.pos), fog.as_deref().and_then(|f| f.explored), cfg.hud.sector_zoom_min_m).map_or(whole, |(_, f)| f);
    let span = zoom.get_or_insert(fit);
    *span = sector_zoom(*span, scroll.delta.y, cfg.hud.sector_zoom_min_m, whole);
    let span = *span;
    let mut v = gather(&cfg, content.as_deref(), cat.as_deref(), lo.as_deref(), &map, &mi, fog.as_deref(), inf.as_deref(), tanks.single().ok(), mission.as_deref(), cam, &mut seen, span, start.map(|s| s.0), false);
    if let Some(m) = marks.as_deref() {
        v.marks = &m.shown;
    }
    draw_minimap_bare(&mut paint, &v, x0, y0, sz, Color::BLACK);
    // the tab over the map: its own pixels cut from the frame
    let [tx, ty, tw, th] = bm.tab;
    paint.v01_sprite("MAP_EXPANDED", Some(Rect::new(tx - px, ty - py, tx - px + tw, ty - py + th)), tx, ty, tw, th, Color::WHITE);
    let zoom_hint = if whole > cfg.hud.sector_zoom_min_m * 1.5 { format!(". Rotella: zoom sul carro, {span:.0} m") } else { String::new() };
    let keys = if campaign.is_some() { "Chiudi la mappa (M: la regione, Esc: il gioco)" } else { "Chiudi la mappa (M o Esc)" };
    paint.command(px, py, pw, ph, format!("Gioco in pausa{zoom_hint}"));
    let [tx, ty, tw, th] = Paint::tab_zone([tx, ty, tw, th], super::hud::TAB_PAD);
    paint.command(tx, ty, tw, th, keys);
    if paint.hover(tx, ty, tw, th) && paint.click {
        paint.click = false;
        ui.want_map = true;
    }
    paint.zone(super::paint::Zone::Screen);
    Ok(())
}

/// The automatic run's look at the big maps (`RUSTLINE_AUTO_BIGMAP=1`, with `--campaign`): 2 s into the sector G is
/// pressed (the sector map, saved as `porting-interfaccia-g-settore.png`), G again (the region,
/// `porting-interfaccia-g-regione.png`), G once more (back to play); the run says where each press left the game.
#[allow(clippy::too_many_arguments)]
pub fn auto_bigmap(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Option<Res<crate::campaign::CampaignRun>>,
    play: Option<Res<crate::campaign::sector::SectorPlay>>,
    screen: Res<Screen>,
    vt: Res<Time<Virtual>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut st: Local<(u8, f32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.as_ref().and_then(|r| r.auto.clone()) else { return };
    if std::env::var_os("RUSTLINE_AUTO_BIGMAP").is_none() || !play.is_some_and(|p| p.ready) || st.0 >= 7 {
        return;
    }
    let now = real.elapsed_secs();
    let region = run.as_ref().map(|r| r.screen);
    let wait = |s: &(u8, f32), t: f32| now - s.1 > t;
    match st.0 {
        0 => *st = (1, now),
        1 | 3 | 5 if wait(&st, if st.0 == 1 { 2.0 } else { 1.0 }) => {
            if st.0 == 1 {
                eprintln!("rustline mappe: prima di M, tempo fermo {}", vt.is_paused());
            }
            keys.press(KeyCode::KeyM);
            *st = (st.0 + 1, now);
        }
        2 | 4 if wait(&st, 0.8) => {
            let name = if st.0 == 2 { "porting-interfaccia-g-settore.png" } else { "porting-interfaccia-g-regione.png" };
            let path = std::path::Path::new(&dir).join(name);
            eprintln!("rustline mappe: M -> schermo {:?}, regione {region:?}, tempo fermo {}, screenshot {}", *screen, vt.is_paused(), path.display());
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            *st = (st.0 + 1, now);
        }
        6 if wait(&st, 0.5) => {
            eprintln!("rustline mappe: M -> schermo {:?}, regione {region:?}, tempo fermo {}", *screen, vt.is_paused());
            *st = (7, now);
        }
        _ => {}
    }
    if st.0.is_multiple_of(2) && keys.just_pressed(KeyCode::KeyM) {
        // a press lasts one frame: let it go so the next one is a fresh press
        keys.release(KeyCode::KeyM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_map_shows_the_ground_round_the_tank_and_a_small_one_whole() {
        let t = Vec2::new(700.0, 300.0);
        assert_eq!(view_of(1024.0, 200.0, Some(t)), (t, 200.0));
        let (c, s) = view_of(160.0, 200.0, Some(t));
        assert_eq!((c, s), (Vec2::splat(80.0), 168.0), "the whole small map, as the JS");
        assert_eq!(view_of(1024.0, 200.0, None).1, 1024.0 * 1.05);
        assert!((sector_zoom(1075.0, 1.0, 120.0, 1075.0) - 860.0).abs() < 0.1);
        assert_eq!(sector_zoom(130.0, 3.0, 120.0, 1075.0), 120.0);
        assert_eq!(sector_zoom(1075.0, -2.0, 120.0, 1075.0), 1075.0);
    }

    #[test]
    fn the_map_image_is_made_a_few_rows_a_frame_and_a_blast_sweeps_its_own_rows() {
        let mut mi = MinimapImages::default();
        let n = 1024;
        // the first: the whole map, 16 rows a frame
        assert_eq!(mi.next_rows(16, n, true), 0..16);
        let mut frames = 1;
        while !mi.next_rows(16, n, false).is_empty() {
            frames += 1;
        }
        assert_eq!(frames, 64);
        // a blast at z 500, 4 m round: its rows only
        mi.touch(500.0 - 12.0, 500.0 + 12.0, n);
        assert_eq!(mi.next_rows(16, n, false), 488..504);
        assert_eq!(mi.next_rows(16, n, false), 504..513);
        assert!(mi.next_rows(16, n, false).is_empty());
        // two blasts join one band; one off the map's edge is clamped
        mi.touch(-5.0, 10.0, n);
        mi.touch(1000.0, 1100.0, n);
        assert_eq!(mi.dirty, Some((0, 1023)));
    }

    #[test]
    fn the_last_stand_names_the_horde_gate() {
        assert_eq!(objective_line(false, 93.2, false), "Uscita · 93 m");
        assert_eq!(objective_line(true, 2.0, false), "USCITA · Invio: lascia il settore");
        assert_eq!(objective_line(false, 93.2, true), "Cancello dell'Orda · 93 m");
    }

    #[test]
    fn the_ground_axes_put_where_the_camera_looks_at_the_top() {
        // A camera looking north (-z): right is +x, forward -z.
        let gt = GlobalTransform::from(Transform::from_xyz(0.0, 10.0, 0.0).looking_at(Vec3::new(0.0, 0.0, -10.0), Vec3::Y));
        let (r, f) = ground_axes(&gt);
        assert!((r - Vec2::X).length() < 1e-4, "right {r}");
        assert!((f - Vec2::new(0.0, -1.0)).length() < 1e-4, "forward {f}");
    }
}
