//! Sight painted on the world at every moment (the director, 17 December 2026: the cones drawn "on the ground and the
//! things they touch", their blind spots and the cover showing, with a coloured overlay for the reach of our men's
//! weapons).
//!
//! The same rays as a held sector's ([`super::aids::sight_cells`], js `sightGeom`): from a man's eye over the grid's
//! tops, a square seen while no ground or wall on the way rises over the line to it, and the faces of the walls turned
//! to the eye. What a house, a wall, a hill hides stays bare: the blind spots.
//!
//! - **Our squads**: the squad chosen while driving, every squad while orders are given (a picked squad holding a
//!   sector apart, whose sector [`super::aids::paint_sights`] paints). Each man paints from his own eye (the fog's,
//!   [`crate::systems::combat::Battle::eyes`]: where he looks and how wide) in his squad's colour, stronger within his
//!   weapon's reach (`range_m` of data/base/weapons.toml), fainter past it out to where he sees. A man out of the
//!   radio's reach has no eye in the fog and is not painted; nothing is painted where the fog was never explored.
//! - **The raiders' cones**: a seen raider's, while he notices one of ours (yellow), or every seen raider's while the
//!   cones are on (white, key T): the cones the JS drew as lines in the air, now on the ground (`view_max_foes` at
//!   most, the nearest to ours).

use std::collections::HashMap;

use bevy::{
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};

use super::{
    ai_view::AiDebug,
    aids::sight_cells,
    interface::{Screen, SeenMen},
    notice_view::{NoticeWatch, ShowCones, band_seen, cone_alpha, man_cone},
    squad_view::CommandView,
    ui_layout::UiLayout,
};
use crate::{
    config::GameConfig,
    systems::{
        ai::{fov, gaze, look_of},
        combat::Battle,
        infantry::{Infantry, Side},
        mission::Mission,
    },
};

/// One eye to paint from: where it is (its height in y), where it looks, how wide, how far it sees, and its weapon's
/// reach (what lies within it is painted stronger).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintEye {
    /// The eye, metres (x, height, z).
    pub at: Vec3,
    /// Where it looks, radians (0 toward +z, as `Soldier::heading`).
    pub face: f32,
    /// How wide, radians (TAU all round).
    pub arc: f32,
    /// How far it sees, metres.
    pub reach: f32,
    /// Its weapon's reach, metres.
    pub weapon: f32,
}

/// A wall's face seen, on the line between two cells (the voxels' own faces, not a slab across each ray): the cell
/// the face belongs to (the one rising), whether it faces along x (a face at a constant x) or along z, the line's
/// coordinate, its bottom and top, the distance from the nearest eye seeing it, whether within that eye's weapon reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// See [`Face`].
    pub cell: IVec2,
    /// See [`Face`].
    pub x_side: bool,
    /// See [`Face`].
    pub at: f32,
    /// See [`Face`].
    pub lo: f32,
    /// See [`Face`].
    pub hi: f32,
    /// See [`Face`].
    pub d: f32,
    /// See [`Face`].
    pub near: bool,
}

/// A painted sight: the squares seen (the cell, its top, the distance from the nearest eye seeing it, whether within
/// a seeing eye's weapon reach) and the faces of the walls turned to an eye.
#[derive(Default, Debug)]
pub struct Sight {
    /// See [`Sight`].
    pub cells: Vec<(IVec2, f32, f32, bool)>,
    /// See [`Sight`].
    pub walls: Vec<Face>,
}

/// What `eyes` see together over the grid's tops (`top` the height of a cell's surface, `None` off the map), only
/// where `known` (the fog explored): each eye's own rays ([`sight_cells`]), a square seen by several kept once,
/// nearest and within reach if it is so for any of them; a wall struck by a ray turned into the face of the cell it
/// rises in, toward the cell the ray came from, each face once.
pub fn sight_of(eyes: &[PaintEye], cell: f32, step: f32, rays: usize, top: impl Fn(Vec2) -> Option<f32>, known: impl Fn(Vec2) -> bool) -> Sight {
    let mut cells: HashMap<IVec2, (f32, f32, bool)> = HashMap::new();
    let mut walls: HashMap<(IVec2, bool, i32), Face> = HashMap::new();
    for e in eyes {
        let (cs, ws) = sight_cells(&[e.at], e.face, e.arc, e.reach, cell, step, rays, &top);
        for (c, h, d) in cs {
            if !known((c.as_vec2() + 0.5) * cell) {
                continue;
            }
            let near = d <= e.weapon;
            let v = cells.entry(c).or_insert((h, d, near));
            v.1 = v.1.min(d);
            v.2 |= near;
        }
        for (p, lo, hi, ang, _, d) in ws {
            let dir = Vec2::new(ang.sin(), ang.cos());
            let (c_in, c_out) = ((p + dir * step * 0.5) / cell, (p - dir * step * 0.5) / cell);
            let (c_in, c_out) = (c_in.floor().as_ivec2(), c_out.floor().as_ivec2());
            if c_in == c_out || !known((c_in.as_vec2() + 0.5) * cell) {
                continue;
            }
            // the line crossed: along x when the cells differ in x (the larger step of the ray when both do)
            let x_side = c_in.x != c_out.x && (c_in.y == c_out.y || dir.x.abs() >= dir.y.abs());
            let at = if x_side { c_in.x.max(c_out.x) as f32 * cell } else { c_in.y.max(c_out.y) as f32 * cell };
            let near = d <= e.weapon;
            let v = walls.entry((c_in, x_side, (at * 4.0).round() as i32)).or_insert(Face { cell: c_in, x_side, at, lo, hi, d, near });
            v.lo = v.lo.min(lo);
            v.hi = v.hi.max(hi);
            v.d = v.d.min(d);
            v.near |= near;
        }
    }
    let mut cells: Vec<_> = cells.into_iter().map(|(c, (h, d, n))| (c, h, d, n)).collect();
    cells.sort_by_key(|c| (c.0.y, c.0.x));
    let mut walls: Vec<_> = walls.into_values().collect();
    walls.sort_by_key(|w| (w.cell.y, w.cell.x, w.x_side));
    Sight { cells, walls }
}

/// A square's or a wall's paint: `near` (within the weapon's reach) or `far` alpha, fading to half at the reach.
pub fn paint_alpha(near: bool, d: f32, reach: f32, near_a: f32, far_a: f32) -> f32 {
    let a = if near { near_a } else { far_a };
    a * (1.0 - 0.5 * (d / reach.max(1e-3)).min(1.0))
}

/// One painted sight on the world: its mesh, what it was worked out from and when.
pub struct Painted {
    entity: Entity,
    mesh: Handle<Mesh>,
    key: String,
    t: f32,
}

/// One sight wanted this frame: its name, its eyes, its colour, its two alphas.
struct Want {
    id: String,
    eyes: Vec<PaintEye>,
    col: LinearRgba,
    near_a: f32,
    far_a: f32,
}

/// The painted sight drawn a little over the ground it lies on (as a held sector's).
const DEPTH_BIAS: f32 = 4.0;
/// A painted square lies this far over its ground, metres (as a held sector's).
const LIFT_M: f32 = 0.06;

/// Our squads' sight and the raiders' cones painted on the world (see the module's notes). Each sight is worked out
/// again when its eyes move or turn (at most every `view_redraw_s`) and each second (the world breaks).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn paint_views(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    (vt, real, screen, mission): (Res<Time<Virtual>>, Res<Time<Real>>, Option<Res<Screen>>, Option<Res<Mission>>),
    (battle, inf, seen): (Option<Res<Battle>>, Res<Infantry>, Res<SeenMen>),
    (show, debug, watch): (Res<ShowCones>, Res<AiDebug>, Res<NoticeWatch>),
    (view, menu, fog): (Res<CommandView>, Res<super::ordermenu::OrderMenu>, Option<Res<crate::systems::fog::Fog>>),
    lay: Res<UiLayout>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut vis: Query<&mut Visibility>,
    (mut made, mut mat): (Local<HashMap<String, Painted>>, Local<Option<Handle<StandardMaterial>>>),
    ramps: Option<Res<super::ramps::RampField>>,
) {
    let a = &cfg.aids;
    let flat = super::ramps::RampField::default();
    let ramps = ramps.as_deref().unwrap_or(&flat);
    let play = screen.as_deref().is_none_or(|s| *s == Screen::Play);
    let mut want: Vec<Want> = Vec::new();
    if let (true, true, Some(b)) = (a.view_paint, play, battle.as_deref()) {
        let cmd = super::hud::command_mode(&vt, screen.as_deref().copied().unwrap_or(Screen::Play), mission.as_deref());
        let picked = inf.picked();
        let dragging = view.arrow.is_some() && menu.hold.is_some();
        // our squads
        for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player && !q.ward) {
            if !(cmd || inf.selected == Some(s)) {
                continue;
            }
            // a picked squad's sector, or the bearing dragged for it, is painted by the sector's own aid
            if cmd && picked.contains(&s) && (q.sector.is_some() || dragging) {
                continue;
            }
            // each man from the fog's eye for him: a man out of the radio's reach has none, and is not painted (what he
            // sees is not known); with no fog eyes at all (before the fog's first look), all round at a man's sight
            let eyes: Vec<PaintEye> = q
                .soldiers
                .iter()
                .enumerate()
                .filter(|(_, m)| m.on_field())
                .filter_map(|(i, m)| {
                    let weapon = cfg.role.get(m.role).map_or(0.0, |d| d.range_m);
                    match b.eyes.iter().find(|e| e.by == Some((s, i))) {
                        Some(e) => Some(PaintEye { at: Vec3::new(e.pos.x, e.y, e.pos.y), face: e.face, arc: e.arc, reach: e.r, weapon }),
                        None if b.eyes.is_empty() => Some(PaintEye { at: Vec3::new(m.pos.x, m.y + a.eye_h_m, m.pos.y), face: 0.0, arc: std::f32::consts::TAU, reach: cfg.ai.sight_m, weapon }),
                        None => None,
                    }
                })
                .collect();
            if !eyes.is_empty() {
                let col = super::hud::sq_color(inf.number(s) - 1).to_linear();
                want.push(Want { id: format!("sq{s}"), eyes, col, near_a: a.view_near_alpha, far_a: a.view_far_alpha });
            }
        }
        // the raiders' cones
        let ours: Vec<Vec2> = inf.squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter()).filter(|m| m.on_field()).map(|m| m.pos).collect();
        let (ai, v, pal) = (&cfg.ai, &cfg.ai_view, &lay.pal);
        let mut foes: Vec<(f32, Want)> = Vec::new();
        for (k, band) in b.bands.iter().enumerate() {
            let shown = band_seen(b, &inf, &seen, k);
            let Some(q) = inf.squads.get(band.squad) else { continue };
            let n = q.soldiers.len().max(1);
            for (i, m) in q.soldiers.iter().enumerate() {
                let noticing = watch.0.contains(&(band.squad, i));
                if !m.alive() || !seen.sees(band.squad, i) || !man_cone(shown, show.0, noticing, debug.0) {
                    continue;
                }
                let look = look_of(band.state, band.post, m.moving());
                let face = gaze(ai, look, m.heading, band.contact.map(|c| c.at - m.pos), b.t, i as f32 / n as f32);
                let near = ours.iter().map(|o| o.distance(m.pos)).fold(f32::INFINITY, f32::min);
                let c = if noticing { pal.notice } else { pal.cone };
                let k = a.view_foe_alpha * cone_alpha(near, ai.sight_m, v.cone_full_k, v.cone_dim);
                let eye = PaintEye { at: Vec3::new(m.pos.x, m.y + a.eye_h_m, m.pos.y), face, arc: fov(ai, look), reach: ai.sight_m, weapon: ai.sight_m };
                foes.push((near, Want { id: format!("f{}_{i}", band.squad), eyes: vec![eye], col: c.with_alpha(1.0).to_linear(), near_a: k, far_a: k }));
            }
        }
        foes.sort_by(|x, y| x.0.total_cmp(&y.0));
        want.extend(foes.into_iter().take(a.view_max_foes).map(|f| f.1));
    }
    // the sights not wanted this frame hide
    for (id, p) in made.iter() {
        if !want.iter().any(|w| &w.id == id)
            && let Ok(mut v) = vis.get_mut(p.entity)
        {
            *v = Visibility::Hidden;
        }
    }
    if want.is_empty() {
        return;
    }
    let mat = mat
        .get_or_insert_with(|| {
            mats.add(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                double_sided: true,
                cull_mode: None,
                fog_enabled: false,
                depth_bias: DEPTH_BIAS,
                ..default()
            })
        })
        .clone();
    let nav = &inf.nav;
    let top = |p: Vec2| nav.cell_at(p).map(|c| nav.top_at(c));
    let now = real.elapsed_secs();
    for w in want {
        let key = format!(
            "{}|{}",
            w.eyes.iter().map(|e| format!("{:.1},{:.1},{:.1},{:.2},{:.2},{:.0}", e.at.x, e.at.z, e.at.y, e.face, e.arc, e.reach)).collect::<Vec<_>>().join(";"),
            now.floor()
        );
        let p = made.entry(w.id.clone()).or_insert_with(|| {
            let mesh = meshes.add(Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default()));
            let entity = commands
                .spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster, NotShadowReceiver, NoFrustumCulling))
                .id();
            Painted { entity, mesh, key: String::new(), t: f32::NEG_INFINITY }
        });
        if let Ok(mut v) = vis.get_mut(p.entity) {
            *v = Visibility::Inherited;
        }
        if p.key == key || now - p.t < a.view_redraw_s {
            continue;
        }
        p.key = key;
        p.t = now;
        let cell = nav.cell_m;
        let reach = w.eyes.iter().map(|e| e.reach).fold(0.0, f32::max);
        let sight = sight_of(&w.eyes, cell, a.sight_step_m, a.sight_rays, top, |p| fog.as_deref().is_none_or(|f| f.explored(p)));
        let (mut pos, mut cols): (Vec<[f32; 3]>, Vec<[f32; 4]>) = (Vec::new(), Vec::new());
        let col = w.col;
        let mut quad = |v: [Vec3; 4], al: f32| {
            for k in [0, 1, 2, 0, 2, 3] {
                pos.push(v[k].to_array());
                cols.push([col.red, col.green, col.blue, al]);
            }
        };
        // the squares on the drawn ground: on the slope where it ramps (super::ramps)
        for (c, h, d, near) in sight.cells {
            let al = paint_alpha(near, d, reach, w.near_a, w.far_a);
            ramps.cell_quads(c.x as f32 * cell, c.y as f32 * cell, cell, h, LIFT_M, |v| quad(v, al));
        }
        for f in sight.walls {
            let (lo, hi) = (f.lo, f.hi);
            let mid = if f.x_side { Vec2::new(f.at, (f.cell.y as f32 + 0.5) * cell) } else { Vec2::new((f.cell.x as f32 + 0.5) * cell, f.at) };
            if ramps.step_drawn_as_slope(lo, hi, mid) {
                continue;
            }
            let v = if f.x_side {
                let z = f.cell.y as f32 * cell;
                [Vec3::new(f.at, lo, z), Vec3::new(f.at, lo, z + cell), Vec3::new(f.at, hi, z + cell), Vec3::new(f.at, hi, z)]
            } else {
                let x = f.cell.x as f32 * cell;
                [Vec3::new(x, lo, f.at), Vec3::new(x + cell, lo, f.at), Vec3::new(x + cell, hi, f.at), Vec3::new(x, hi, f.at)]
            };
            quad(v, (paint_alpha(f.near, f.d, reach, w.near_a, w.far_a) * 1.2).min(1.0));
        }
        if let Some(mut m) = meshes.get_mut(&p.mesh) {
            m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, cols);
        }
    }
}
