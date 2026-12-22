//! The flags of a settlement on its stage (design/fazioni.md §3.1 and §5, models 5, 11b and 11c): a pole by its
//! people's place flying the cloth of who holds it, and, where the Horde does ([`ops::horde_holds`]), its red drapes
//! on the fronts of the houses round it. A settlement that falls while its stage is played changes its cloth.
//!
//! Each is an obstacle of the map, polygonal and hit whole ([`crate::systems::obstacles`]: `obstacle.flag` and
//! `obstacle.drape` in the data), in no one's way; destroyed it stays in its second state (the pole fallen, the drape
//! burnt), drawn by [`crate::presentation::banners_view`]. How many and how far: `factions.flag_*`, `factions.drape_*`.

use bevy::prelude::*;

use super::{CampaignRun, catalog::Catalog, encounters::Encounters, ops, region::Camp};
use crate::{
    config::GameConfig,
    content::data::Content,
    horde::sapper::LateProps,
    presentation::props_view::PropPart,
    systems::{
        infantry::Infantry,
        obstacles::obstacle_for,
        pathing::{NavGrid, PathCfg, TOP_GROUND},
    },
    world::{
        MapLand, VoxelMap,
        fine::fm,
        plot::{Building, Prop, PropKind},
    },
};

/// The Horde's cloth on the pole (`TELO.orda` in the model), beside the factions' ids.
pub const HORDE: &str = "orda";

/// The drape's model: its width with the pipe, how far it hangs under its origin and stands over it, and how far it
/// comes out of the wall, metres (tools/asset-pipeline/modelli/mano_src/bandiere.py).
pub const DRAPE_M: [f32; 4] = [1.64, 2.52, 0.29, 0.34];

/// The pole's model: its drum across and its height, how far its cloth reaches to its side (+x), and how far it lies
/// that way once fallen, metres.
pub const FLAG_M: [f32; 4] = [0.9, 6.0, 2.5, 5.9];

/// What the drape's origin is over its obstacle's foot, metres.
pub const DRAPE_FOOT_M: f32 = DRAPE_M[1];

/// A flag or a drape on the stage, beside its `Hittable` and `Obstacle`.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Banner {
    /// The pole with its cloth, or the Horde's drape.
    pub drape: bool,
    /// Whose cloth it flies: a faction's id or [`HORDE`].
    pub cloth: String,
}

/// Whose flag flies over the settlement of sector `n`: [`HORDE`] where the Horde holds it, else its faction's id.
/// `None` with no settlement there, one destroyed, or at the last stand.
pub fn holder(c: &Camp, n: usize) -> Option<String> {
    let x = c.nodes.get(n).filter(|x| !x.fin && x.st.as_deref() != Some("distrutto"))?;
    let f = x.faction.clone()?;
    Some(if ops::horde_holds(c, n) { HORDE.to_owned() } else { f })
}

/// The bearing that turns a model's front (+z) toward `d` (x, z).
fn facing(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}

/// A flat bit of open ground at `p`, at height `y`: natural, dry, no higher or lower than half a metre.
fn open(nav: &NavGrid, path: &PathCfg, p: Vec2, y: f32) -> bool {
    nav.cell_at(p).is_some_and(|c| {
        let i = nav.idx_of(c);
        nav.standable(c, path) && nav.water[i] <= 0.0 && nav.made[i] == TOP_GROUND && nav.bld_at(c) == 0 && (nav.top[i] - y).abs() <= 0.5
    })
}

/// Where the pole stands by the settlement's place `at`, and its bearing: the nearest open ground from `from` to `to`
/// metres off it, its cloth's face toward bearing `face` (where the camera looks from as a stage begins) or its back,
/// with room for it to fall, else for its cloth alone. `None` with no such ground.
pub fn flag_spot(nav: &NavGrid, path: &PathCfg, at: Vec2, face: f32, from: f32, to: f32) -> Option<(Vec3, f32)> {
    let mut close: Option<(Vec3, f32)> = None;
    let mut r = from;
    while r <= to {
        for k in 0..16 {
            let p = at + Vec2::from_angle(k as f32 / 16.0 * std::f32::consts::TAU) * r;
            let Some(c) = nav.cell_at(p) else { continue };
            let y = nav.top[nav.idx_of(c)];
            let half = FLAG_M[0] * 0.5;
            if ![(0.0, 0.0), (half, half), (-half, half), (half, -half), (-half, -half)].iter().all(|&(x, z)| open(nav, path, p + Vec2::new(x, z), y)) {
                continue;
            }
            for yaw in [face, face + std::f32::consts::PI] {
                let side = Vec2::new(yaw.cos(), -yaw.sin());
                let room = |l: f32| (1..=(l * 2.0).ceil() as i32).all(|i| open(nav, path, p + side * i as f32 * 0.5, y));
                let spot = (Vec3::new(p.x, y, p.y), yaw);
                if room(FLAG_M[3]) {
                    return Some(spot);
                }
                if close.is_none() && room(FLAG_M[2]) {
                    close = Some(spot);
                }
            }
        }
        r += 1.0;
    }
    close
}

/// A place for a drape: its origin on the wall's face and the wall's outward side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Front {
    /// The middle of its pipe, on the wall's face, metres.
    pub at: Vec3,
    /// Out of the wall (x, z).
    pub out: Vec2,
}

/// How high a drape's pipe hangs over the ground floor, metres: from `min` to `max`, as near `at` as a wall allows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hang {
    /// See the type.
    pub at: f32,
    /// See the type.
    pub min: f32,
    /// See the type.
    pub max: f32,
}

/// The least share of the cloth with a wall behind it: a house's front has windows, and a drape may hang before one.
const WALL_SHARE: f32 = 0.6;

/// The place for a drape on side `out` of building `b`: the height nearest `up.at`, then the most central one, where
/// both ends of the pipe rest on the wall, the wall stands behind [`WALL_SHARE`] of the cloth and nothing else is in
/// its way. A front's string courses and corner stones stand a voxel out of it: the drape hangs from the outermost.
fn front(map: &VoxelMap, b: &Building, out: IVec2, up: Hang) -> Option<Front> {
    let vm = map.voxel_m;
    let o = Vec3::new(out.x as f32, 0.0, out.y as f32);
    let along = Vec3::new(o.z, 0.0, -o.x);
    let (len, deep) = if out.x != 0 { (b.d as f32, b.w as f32) } else { (b.w as f32, b.d as f32) };
    let foot = Vec3::new(b.x0 as f32 + b.w as f32 * 0.5, b.g as f32, b.z0 as f32 + b.d as f32 * 0.5) + o * (deep * 0.5) - along * (len * 0.5);
    let voxels = |m: f32| (m / vm).round() as i32;
    let (wide, tall) = (voxels(len), voxels(up.max + DRAPE_M[2]));
    // how far out of the footprint's side the front is at each of its voxels (in voxels, from two metres out inward)
    let far = voxels(2.0);
    let depth: Vec<Option<i32>> = (0..tall)
        .flat_map(|j| (0..wide).map(move |i| (i, j)))
        .map(|(i, j)| {
            let p = foot + along * ((i as f32 + 0.5) * vm) + Vec3::Y * ((j as f32 + 0.5) * vm);
            (-voxels(1.0)..far).rev().find(|&d| {
                let q = ((p + o * ((d as f32 + 0.5) * vm)) / vm).floor().as_ivec3();
                map.world.is_built(map.world.get(q.x, q.y, q.z).0)
            })
        })
        .collect();
    let at = |i: i32, j: i32| depth[(i + wide * j) as usize];
    let cols = (DRAPE_M[0] / vm).ceil() as i32;
    let under = (DRAPE_M[1] / vm).ceil() as i32;
    let mut rows: Vec<i32> = (0..tall).filter(|&j| ((j as f32 + 0.5) * vm >= up.min) && ((j as f32 + 0.5) * vm <= up.max)).collect();
    let height = |j: i32| (j as f32 + 0.5) * vm;
    rows.sort_by(|&p, &q| (height(p) - up.at).abs().total_cmp(&(height(q) - up.at).abs()));
    let mut lefts: Vec<i32> = (0..=wide - cols).collect();
    lefts.sort_by_key(|&i| (2 * i + cols - wide).abs());
    for &j in &rows {
        for &i0 in &lefts {
            // (the cloth's lower end may reach the ground)
            let cells: Vec<Option<i32>> = ((j - under).max(0)..=(j + 1).min(tall - 1)).flat_map(|y| (i0..i0 + cols).map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect();
            let Some(face) = cells.iter().flatten().max().copied() else { continue };
            let wall = cells.iter().flatten().filter(|&&d| d >= face - 1).count();
            if at(i0, j) == Some(face) && at(i0 + cols - 1, j) == Some(face) && wall as f32 >= WALL_SHARE * cells.len() as f32 {
                let p = foot + along * ((i0 as f32 + cols as f32 * 0.5) * vm) + Vec3::Y * height(j) + o * ((face + 1) as f32 * vm);
                return Some(Front { at: p, out: out.as_vec2() });
            }
        }
    }
    None
}

/// Where the Horde's drapes hang round the settlement's place `at`: at most `most`, one a building, the buildings
/// within `reach` metres nearest first, each on the side that looks at the place most of those with room, at the
/// height `up` says.
pub fn fronts(map: &VoxelMap, buildings: &[Building], at: Vec2, reach: f32, up: Hang, most: usize) -> Vec<Front> {
    let mid = |b: &Building| Vec2::new(b.x0 as f32 + b.w as f32 * 0.5, b.z0 as f32 + b.d as f32 * 0.5);
    let mut near: Vec<&Building> = buildings.iter().filter(|b| mid(b).distance(at) <= reach).collect();
    near.sort_by(|a, b| mid(a).distance(at).total_cmp(&mid(b).distance(at)));
    near.into_iter()
        .filter_map(|b| {
            let to = at - mid(b);
            let mut sides = [IVec2::X, -IVec2::X, IVec2::Y, -IVec2::Y];
            sides.sort_by(|p, q| q.as_vec2().dot(to).total_cmp(&p.as_vec2().dot(to)));
            // (never on its back: the two sides that look at the place)
            sides[..2].iter().find_map(|&s| front(map, b, s, up))
        })
        .take(most)
        .collect()
}

/// The pole as a prop of the map.
pub fn flag_prop(at: Vec3, yaw: f32) -> Prop {
    let mut p = Prop::new(PropKind::Flag, f64::from(at.x), f64::from(at.y), f64::from(at.z));
    p.yaw = f64::from(yaw);
    p.anchor = [at.x.floor() as i32, (at.y - 0.1).floor() as i32, at.z.floor() as i32];
    p.size = [FLAG_M[0], FLAG_M[1], FLAG_M[0]].map(f64::from);
    p
}

/// A drape as a prop of the map: its foot at the cloth's lower end, half its depth off the wall; it hangs from the
/// voxel behind its pipe.
pub fn drape_prop(f: &Front) -> Prop {
    let o = Vec3::new(f.out.x, 0.0, f.out.y);
    let at = f.at + o * DRAPE_M[3] * 0.5 - Vec3::Y * DRAPE_FOOT_M;
    let mut p = Prop::new(PropKind::Drape, f64::from(at.x), f64::from(at.y), f64::from(at.z));
    p.yaw = f64::from(facing(f.out));
    p.anchor = (f.at - o * 0.1).floor().as_ivec3().to_array();
    p.size = [DRAPE_M[0], DRAPE_M[1] + DRAPE_M[2], DRAPE_M[3]].map(f64::from);
    p.fm = fm::CLOTH;
    p
}

/// A whole number of the factions' rules.
fn count(cat: &Catalog, k: &str) -> usize {
    cat.r(k).round().max(0.0) as usize
}

/// Each frame of a stage: once its people are down, the settlement's flag goes up; when its holder changes (a siege won
/// by the Horde on the stage) the pole flies the new one's cloth, and the Horde's drapes go up or come down.
#[allow(clippy::too_many_arguments)]
pub fn step(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    mut enc: ResMut<Encounters>,
    content: Option<Res<Content>>,
    (map, land, inf): (Option<Res<VoxelMap>>, Option<Res<MapLand>>, Option<Res<Infantry>>),
    late: Option<ResMut<LateProps>>,
    mut up: Query<(Entity, &mut Banner)>,
) {
    let (Some(content), Some(map), Some(land), Some(inf), Some(mut late)) = (content, map, land, inf, late) else { return };
    if !enc.ready {
        return;
    }
    let (Some(place), Some(who)) = (land.made.settle, holder(run.camp(), run.save.node)) else { return };
    if enc.flown.as_ref() == Some(&who) {
        return;
    }
    let first = enc.flown.is_none();
    enc.flown = Some(who.clone());
    let cat = &run.cat;
    let r = |k: &str| cat.r(&format!("factions.{k}")) as f32;
    let at = Vec2::new(place.at[0] as f32, place.at[1] as f32) / 10.0;
    let mut props: Vec<Prop> = Vec::new();
    if first {
        // (the camera stands off its focus by its own bearing)
        match flag_spot(&inf.nav, &cfg.pathing, at, cfg.camera.start_yaw_deg.to_radians(), r("flag_from_m"), r("flag_to_m")) {
            Some((p, yaw)) => props.push(flag_prop(p, yaw)),
            None => println!("rustline campagna: nessun posto per la bandiera del borgo"),
        }
    }
    for (e, mut b) in &mut up {
        if b.drape {
            if who != HORDE {
                commands.entity(e).despawn();
            }
        } else {
            b.cloth.clone_from(&who);
        }
    }
    let flags = props.len();
    if who == HORDE {
        let up = Hang { at: r("drape_up_m"), min: r("drape_up_min_m"), max: r("drape_up_max_m") };
        props.extend(fronts(&map, &land.buildings, at, r("drape_reach_m"), up, count(cat, "factions.drape_max")).iter().map(drape_prop));
    }
    println!("rustline campagna: sul borgo il telo «{who}» ({} bandiere nuove, {} drappi)", flags, props.len() - flags);
    for p in props {
        let i = land.props.len() + late.made;
        let Some((h, o)) = obstacle_for(&content, &p, i, p.yaw as f32) else { continue };
        late.made += 1;
        let tf = Transform::from_translation(o.at).with_rotation(Quat::from_rotation_y(o.yaw));
        commands.spawn((h, o, tf, Visibility::default(), PropPart { anchor: p.anchor }, Banner { drape: p.kind == PropKind::Drape, cloth: who.clone() }));
    }
}
