//! The Lama apripista, the MBT's first system (the director, 2026-12-18; design/regolamento.md §4.10): worked with its
//! key, for `blade_s` s the hull breaks through what stands before it. Every `blade_every_s` s, in a band
//! `blade_reach_m` deep ahead of its nose and a little wider than the hull:
//! - the built voxels from a step over the hull's tracks up to `blade_height_m` go, as a charge takes them (the
//!   building's statics then do the rest, [`crate::systems::destruction`]); the natural ground stays;
//! - the obstacles standing there are destroyed whole ([`super::obstacles::end_now`]);
//! - the trees standing there fall forward ([`super::trees::Trees::blasts`]).
//!
//! The cut is taken in steps, not every frame, so the mesh is built again a few times a second at most: the
//! director plays on an Intel UHD 770 too.

use bevy::prelude::*;

use super::{
    GameConfig,
    active::Actives,
    combat::Battle,
    debris::Debris,
    hittable::{Destroyed, HitSet, Hittable},
    obstacles::{Obstacle, end_now},
    tank::Tank,
    trees::Trees,
};
use crate::{content::data::Content, world::VoxelMap};

/// The blade's numbers (`rules.upgrades.blade_*`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BladeRules {
    /// Seconds it works once its key is pressed.
    pub s: f32,
    /// Seconds between two cuts.
    pub every_s: f32,
    /// How deep the band ahead of the nose, how high over the hull's tracks it cuts, metres.
    pub reach_m: f32,
    /// See `reach_m`.
    pub height_m: f32,
}

impl BladeRules {
    /// Read from `rules.upgrades`.
    pub fn from_content(c: &Content) -> Self {
        let n = |k: &str| c.rule("upgrades", k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32;
        Self { s: n("blade_s"), every_s: n("blade_every_s"), reach_m: n("blade_reach_m"), height_m: n("blade_height_m") }
    }
}

/// The points, `step` metres apart, of the band `reach` metres deep ahead of the nose of a hull at `pos` facing
/// `heading` (radians, 0 toward +z), `half_l` long and `half_w` wide each side of its middle, a step wider each side.
pub fn front_band(pos: Vec2, heading: f32, half_l: f32, half_w: f32, reach: f32, step: f32) -> Vec<Vec2> {
    let (fwd, side) = (Vec2::new(heading.sin(), heading.cos()), Vec2::new(heading.cos(), -heading.sin()));
    let step = step.max(0.05);
    let w = half_w + step;
    let (nl, nw) = ((reach / step).ceil() as i32, (2.0 * w / step).ceil() as i32);
    let mut out = Vec::with_capacity(((nl + 1) * (nw + 1)) as usize);
    for i in 0..=nl {
        for j in 0..=nw {
            out.push(pos + fwd * (half_l - step + i as f32 * step) + side * (-w + j as f32 * step));
        }
    }
    out
}

/// Takes out the built voxels over the points `pts` (metres) between the heights `y0` and `y1` metres, each into
/// `gone`; the natural ground stays. How many went.
pub fn cut_built(map: &mut VoxelMap, pts: &[Vec2], y0: f32, y1: f32, gone: &mut Vec<(IVec3, u8)>) -> usize {
    let vm = map.voxel_m;
    let [nx, ny, nz] = map.world.dims();
    let (lo, hi) = (((y0 / vm).floor() as i32).max(0), ((y1 / vm).ceil() as i32).min(ny as i32 - 1));
    let mut cols: Vec<(i32, i32)> = pts.iter().map(|p| ((p.x / vm).floor() as i32, (p.y / vm).floor() as i32)).filter(|&(x, z)| x >= 0 && z >= 0 && (x as usize) < nx && (z as usize) < nz).collect();
    cols.sort_unstable();
    cols.dedup();
    let before = gone.len();
    for (x, z) in cols {
        for y in lo..=hi {
            let m = map.world.get(x, y, z).0;
            if m != 0 && map.world.is_built(m) && map.world.set(x, y, z, 0, 0).is_ok() {
                gone.push((IVec3::new(x, y, z), m));
            }
        }
    }
    gone.len() - before
}

/// When the blade cut last (fight seconds) and the rules, read when the data are.
#[derive(Resource, Clone, Debug, Default)]
pub struct Blade {
    /// The rules.
    pub rules: Option<BladeRules>,
    /// When it cut last.
    pub last: f32,
}

/// Each frame while the blade works: the band ahead of the hull cleared of buildings, obstacles and trees.
#[allow(clippy::too_many_arguments)]
fn blade_step(
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    a: Res<Actives>,
    mut st: ResMut<Blade>,
    (map, trees, debris, battle): (Option<ResMut<VoxelMap>>, Option<ResMut<Trees>>, Option<ResMut<Debris>>, Option<Res<Battle>>),
    tank: Query<&Tank>,
    mut obstacles: Query<(&mut Hittable, &Obstacle)>,
    mut dead: MessageWriter<Destroyed>,
    mut gone: Local<Vec<(IVec3, u8)>>,
) {
    if st.rules.is_none()
        && let Some(c) = content.as_deref()
    {
        st.rules = Some(BladeRules::from_content(c));
    }
    let (Some(r), Ok(tk)) = (st.rules, tank.single()) else { return };
    if a.t >= a.blade_until || (a.t - st.last < r.every_s && a.t >= st.last) {
        return;
    }
    st.last = a.t;
    let vm = map.as_deref().map_or(0.5, |m| m.voxel_m);
    let t = &cfg.tank;
    let band = front_band(tk.pos, tk.heading, t.half_length_m, t.half_width_m, r.reach_m, vm);
    // the buildings: a step over the tracks, up to the blade's height
    if let Some(mut map) = map {
        gone.clear();
        let y0 = tk.y + t.step_max_m.min(0.6);
        if cut_built(&mut map, &band, y0, tk.y + r.height_m, &mut gone) > 0 {
            map.world.commit(cfg.world.skip_boxes_per_commit);
            if let Some(mut d) = debris {
                let fwd = Vec2::new(tk.heading.sin(), tk.heading.cos()) * (t.half_length_m + r.reach_m * 0.5);
                d.spawn(&cfg.debris, &gone, Vec3::new(tk.pos.x + fwd.x, tk.y + 1.0, tk.pos.y + fwd.y), vm);
            }
        }
    }
    // the obstacles there, whole
    let now = battle.map_or(a.t, |b| b.t);
    for (mut h, o) in &mut obstacles {
        if h.alive() && o.at.xz().distance(tk.pos) < t.half_length_m + r.reach_m + o.size.length() && band.iter().any(|p| o.covers(*p)) {
            end_now(&mut h, o.at, now, &mut dead);
        }
    }
    // the trees there fall forward: a push a little behind each
    if let Some(mut tr) = trees {
        let fwd = Vec2::new(tk.heading.sin(), tk.heading.cos());
        let mut cells: Vec<[i32; 2]> = band.iter().map(|p| Trees::cell(*p)).filter(|k| tr.standing.contains_key(k)).collect();
        cells.sort_unstable();
        cells.dedup();
        for k in cells {
            let g = tr.standing.get(&k).map_or(tk.y, |t| t.ground);
            let at = Vec2::new(k[0] as f32 + 0.5, k[1] as f32 + 0.5) - fwd * 0.6;
            tr.blasts.push((Vec3::new(at.x, g + 1.0, at.y), 0.3, false));
        }
    }
}

/// The blade at work.
pub struct BladePlugin;

impl Plugin for BladePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Blade>().add_systems(Update, blade_step.in_set(HitSet::Take).run_if(crate::core::battle_runs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_lies_ahead_of_the_nose_a_step_wider_than_the_hull() {
        let band = front_band(Vec2::ZERO, 0.0, 3.0, 1.5, 1.0, 0.5);
        assert!(band.iter().all(|p| (2.5 - 1e-4..=4.0 + 1e-4).contains(&p.y)), "from just behind the nose to a metre past it");
        let (lo, hi) = band.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
        assert!((lo + 2.0).abs() < 1e-4 && (hi - 2.0).abs() < 1e-4, "{lo} {hi}");
        let east = front_band(Vec2::ZERO, std::f32::consts::FRAC_PI_2, 3.0, 1.5, 1.0, 0.5);
        assert!(east.iter().all(|p| p.x > 2.4), "turned with the hull");
    }
}
