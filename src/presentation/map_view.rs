//! The map run (`--map <folder>`, porting phase 9): the generated map from high up and from the start's corner, a
//! screenshot of each, the map's line and the frame numbers, then a clean exit. The views are set on the camera's
//! transform after the rig has set it (PostUpdate, before the transforms propagate), so the rig and the tank's follow
//! are left as they are.
//!
//! With `RUSTLINE_CLOSEUPS="fattoria,chiesa,..."` the run then frames, one shot each, the first building zone of each
//! name close up (porting phase 9e: the building-by-building comparison with the JS). A name `ostacolo:<id>` frames
//! the first obstacle of that kind (`wreck`, `hay`, `dumpster`... as in data/base/obstacles.toml) from 10 m, and
//! `ostacolo:<id>!` first destroys every obstacle within 20 m of it, so the shot shows what they leave. A zone name
//! ending in `*` (`fattoria*`) first sets off blasts along the zone's south-east foot, so the shot shows the scorched
//! ground and the soot on its walls (A4); `ostacolo:<id>~` first lights an incendiary's fire beside the obstacle.
//! `punto:x/z/r` frames any point (metres) from r metres. `sito:uscita` and `sito:insediamento` frame the exit's site and the faction's settlement, `sito:affluente` the
//! middle of the longest stream (map redesign, phase 1), `sito:ponte` the river's first bridge; with
//! `RUSTLINE_SECTOR=<faction>` (`nessuna` for none) the map is a campaign sector of that faction, so they stand on it.
//!
//! The terrain rules' approval set (design/terrain-rules.md T12): `t12:alto` frames the whole map straight down;
//! `t12:attraversamento`, `t12:abitato` and `t12:pendio` frame a crossing (the first bridge, else the road's ford
//! nearest the middle, else a stream's shallow stretch; `t12:guado` a road's ford nearest the middle, else a natural
//! one), a settled place (the faction's settlement, else the thickest
//! cluster of buildings) and the steepest natural slope, and `t12:partenza` the start's place (T8, its pad), each as
//! the game's camera starts (`[camera] start_dist_m`,
//! `start_yaw_deg`, the game's lens). `RUSTLINE_NO_UI=1` hides the interface and the gizmos for the whole run.

use std::fs;

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    config::GameConfig,
    core::{FrameStats, RunMode},
    systems::{
        combat::Battle,
        garrison::{self, Buildings},
        hittable::{Destroyed, Hittable},
        infantry::Infantry,
        obstacles::{Obstacle, end_now, kind_id},
        orders::Task,
    },
    world::{MapLand, VoxelMap},
};

/// The values the map run changes before the app is built: the fog pushed past the map and a wide lens, so the whole
/// of it shows.
pub fn overview_config(cfg: &mut GameConfig) {
    let _ = GAME_FOV_DEG.set(cfg.camera.fov_deg);
    cfg.render.fog_start_m = 2000.0;
    cfg.render.fog_end_m = 4000.0;
    cfg.render.max_cell_steps = cfg.render.max_cell_steps.max(1024);
    // a wide lens, so the camera sees the whole map from under 300 m (the ray marcher's far rays lose precision)
    cfg.camera.fov_deg = 60.0;
}

/// The game's own lens, degrees, kept before the map run widens it: the T12 views at the game's distance use it.
static GAME_FOV_DEG: std::sync::OnceLock<f32> = std::sync::OnceLock::new();

/// Whether the run hides its interface (`RUSTLINE_NO_UI=1`, T12: the approval set has none).
fn no_ui() -> bool {
    std::env::var("RUSTLINE_NO_UI").is_ok_and(|v| v == "1")
}

/// The map run with `RUSTLINE_NO_UI=1`: every root of the interface hidden and the gizmos off, each frame after the
/// game's own systems have set them (the HUD builds its panels as the map comes in; the screens' keys show the
/// development overlay in this run).
pub fn hide_ui_for_t12(
    mode: Res<RunMode>,
    mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>)>,
    gizmos: Option<ResMut<bevy::gizmos::config::GizmoConfigStore>>,
) {
    let RunMode::Map { .. } = &*mode else { return };
    if !no_ui() {
        return;
    }
    for mut v in &mut roots {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
    if let Some(mut g) = gizmos {
        for (_, c, _) in g.iter_mut() {
            c.enabled = false;
        }
    }
}

/// The ground point a T12 view frames (`t12:attraversamento`, `t12:guado`, `t12:abitato`, `t12:pendio`,
/// `t12:partenza`), map metres.
fn t12_spot(land: &MapLand, which: &str) -> Option<Vec2> {
    let l = &land.land;
    let n = l.n;
    let mid = Vec2::splat(n as f32 / 2.0);
    let wet = |i: usize| l.wt[i] >= 0.0 && l.wt[i] > l.hf[i] + 0.05;
    let cell = |i: usize| Vec2::new((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
    match which {
        "attraversamento" => {
            if let Some(b) = land.bridges.first() {
                return Some(Vec2::from(b.mid()));
            }
            let road = &land.roads.mask;
            (0..road.len().min(n * n))
                .filter(|&i| road[i] != 0 && wet(i))
                .map(cell)
                .min_by(|a, b| a.distance(mid).total_cmp(&b.distance(mid)))
                .or_else(|| l.crossings.first().map(|c| Vec2::from(c.at)))
        }
        // a road's ford nearest the middle (T5), else a natural one
        "guado" => land
            .roads
            .fords
            .iter()
            .map(|f| Vec2::new((f.a[0] + f.b[0]) / 2.0, (f.a[1] + f.b[1]) / 2.0))
            .min_by(|a, b| a.distance(mid).total_cmp(&b.distance(mid)))
            .or_else(|| l.crossings.iter().find(|c| !c.bridge).map(|c| Vec2::from(c.at))),
        // T4 (road revision): the main road's sharpest bend, its heading turning most over 15 m either way (at least 100
        // degrees: a hairpin)
        "tornante" => {
            const ARM: usize = 15;
            let mut best: Option<(f32, Vec2)> = None;
            for l in land.roads.lines.iter().filter(|l| l.class == crate::world::roads::MAIN && l.pts.len() > 2 * ARM) {
                for k in ARM..l.pts.len() - ARM {
                    let (a, b, c) = (Vec2::from(l.pts[k - ARM]), Vec2::from(l.pts[k]), Vec2::from(l.pts[k + ARM]));
                    let turn = (b - a).angle_to(c - b).abs().to_degrees();
                    if turn >= 100.0 && best.is_none_or(|x| turn > x.0) {
                        best = Some((turn, b));
                    }
                }
            }
            best.map(|x| x.1)
        }
        // T4 (road revision): where a secondary road meets the main road (the minor joining the major), else any junction
        "incrocio" => {
            let lines = &land.roads.lines;
            let at = |l: &crate::world::roads::Line| l.join.and_then(|(h, k)| lines.get(h).and_then(|hl| hl.pts.get(k)).map(|p| (Vec2::new(p[0], p[1]), lines[h].class)));
            lines.iter().filter_map(at).max_by_key(|x| x.1).map(|x| x.0)
        }
        // T4 (road revision): a village's grid of streets, the middle of the lots round the one with most lots near it
        "borgo" => {
            let c: Vec<Vec2> = land.village_lots.iter().map(|r| Vec2::new((r[0] + r[2]) as f32 / 2.0, (r[1] + r[3]) as f32 / 2.0)).collect();
            let near = |a: Vec2| c.iter().filter(|b| a.distance(**b) < 50.0).copied().collect::<Vec<_>>();
            c.iter().copied().max_by_key(|a| near(*a).len()).map(|a| {
                let v = near(a);
                v.iter().fold(Vec2::ZERO, |s, b| s + *b) / v.len() as f32
            })
        }
        // T8 (phase 9): the start's pad, the fixed case of the foundations
        "partenza" => land.sites.iter().find(|s| matches!(s.kind, crate::world::plot::SiteKind::Start)).map(|s| Vec2::new(s.x as f32 + 0.5, s.z as f32 + 0.5)),
        "abitato" => land.made.settle.map(|s| Vec2::new(s.at[0] as f32, s.at[1] as f32) / 10.0).or_else(|| {
            let c = |b: &crate::world::plot::Building| Vec2::new(b.x0 as f32 + b.w as f32 / 2.0, b.z0 as f32 + b.d as f32 / 2.0);
            land.buildings.iter().max_by_key(|a| land.buildings.iter().filter(|b| c(a).distance(c(b)) < 30.0).count()).map(c)
        }),
        "pendio" => {
            let nat = crate::world::quality::natural(land);
            let (k, edge) = (3, 30);
            let mut best: Option<(f32, usize)> = None;
            for z in edge..n.saturating_sub(edge) {
                for x in edge..n.saturating_sub(edge) {
                    let i = x + n * z;
                    if !nat[i] || wet(i) {
                        continue;
                    }
                    let g = (l.hf[i + k] - l.hf[i - k]).hypot(l.hf[i + n * k] - l.hf[i - n * k]) / (2 * k) as f32;
                    if best.is_none_or(|b| g > b.0) {
                        best = Some((g, i));
                    }
                }
            }
            best.map(|b| cell(b.1))
        }
        _ => None,
    }
}

/// Where the map run is.
#[derive(Resource, Default)]
pub struct MapRun {
    /// 0 waiting for the map to upload, 1 high shot taken, 2 corner shot taken.
    phase: u8,
    exit_at: f32,
    /// When the map came in (km-2: a big one after its loading screen), seconds since the start.
    t0: f32,
}

/// The seconds the run waits for the map to reach the GPU before the first shot, then between the shots.
const SETTLE_S: f32 = 4.0;
const BETWEEN_S: f32 = 1.5;

/// The zone names to frame close up, from `RUSTLINE_CLOSEUPS` (comma-separated; none when unset).
fn closeup_names() -> Vec<String> {
    std::env::var("RUSTLINE_CLOSEUPS").map_or(Vec::new(), |v| v.split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect())
}

/// The map run's shot of the loading screen (km-2): once, two seconds into a big map's background generation.
pub fn shoot_loading(
    mode: Res<RunMode>,
    time: Res<Time>,
    gen_: Option<Res<crate::world::Generating>>,
    mut commands: Commands,
    mut shot: Local<bool>,
) {
    let RunMode::Map { dir, .. } = &*mode else { return };
    let Some(g) = gen_ else { return };
    if *shot || g.now().started.elapsed().as_secs_f32() < 2.0 || time.elapsed_secs() < 1.0 {
        return;
    }
    *shot = true;
    let _ = fs::create_dir_all(dir);
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join("porting-mappe-caricamento.png")));
}

/// A close-up name's obstacle: its kind's data id, and whether to destroy those round it first.
fn obstacle_target(name: &str) -> Option<(&str, bool)> {
    let id = name.strip_prefix("ostacolo:")?.trim_end_matches('~');
    Some(id.strip_suffix('!').map_or((id, false), |id| (id, true)))
}

/// The map run's `ostacolo:<id>~` close-ups: an incendiary's patch of fire beside the first obstacle of that kind,
/// once, as the close-up begins, so the shot shows it catching (`obstacles_catch_fire`).
pub fn fire_for_closeup(
    mode: Res<RunMode>,
    st: Option<Res<MapRun>>,
    cfg: Res<GameConfig>,
    map: Option<Res<VoxelMap>>,
    fires: Option<ResMut<crate::systems::fire::Fires>>,
    mut done: Local<Vec<u8>>,
    obs: Query<(&Hittable, &Obstacle)>,
) {
    let RunMode::Map { .. } = &*mode else { return };
    let (Some(st), Some(map), Some(mut fires)) = (st, map, fires) else { return };
    if st.phase < 2 || done.contains(&st.phase) {
        return;
    }
    done.push(st.phase);
    let names = closeup_names();
    let Some(name) = names.get(st.phase as usize - 2).filter(|n| n.ends_with('~')) else { return };
    let Some((id, _)) = obstacle_target(name) else { return };
    let Some(at) = first_obstacle(obs.iter(), id) else { return };
    fires.ground(&map, &cfg.fire, at.x + 0.5, at.z + 0.5, 0);
}

/// The close-up that shows a building held: the tank's squad put inside the house nearest it.
const GARRISON_SHOT: &str = "presidio";

/// The house the `presidio` close-up frames: the one nearest the tank's squad that takes three men or more.
fn garrison_house(bl: &Buildings, inf: &Infantry) -> Option<usize> {
    let c = inf.squads.first()?.soldiers.iter().map(|m| m.pos).sum::<Vec2>() / inf.squads.first()?.soldiers.len().max(1) as f32;
    (0..bl.list.len()).filter(|&b| bl.list[b].cap >= 3).min_by(|&a, &b| bl.list[a].centre().distance(c).total_cmp(&bl.list[b].centre().distance(c)))
}

/// The map run's `presidio` close-up (the garrison's evidence): the tank's squad put inside the house nearest it,
/// each at his place, the squad picked so its card says so; once, as the close-up begins.
#[allow(clippy::too_many_arguments)]
pub fn garrison_for_closeup(
    mode: Res<RunMode>,
    st: Option<Res<MapRun>>,
    cfg: Res<GameConfig>,
    map: Option<Res<VoxelMap>>,
    bl: Option<ResMut<Buildings>>,
    inf: Option<ResMut<Infantry>>,
    battle: Option<Res<Battle>>,
    mut done: Local<Vec<u8>>,
) {
    let RunMode::Map { .. } = &*mode else { return };
    let (Some(st), Some(map), Some(mut bl), Some(mut inf)) = (st, map, bl, inf) else { return };
    if st.phase < 2 || done.contains(&st.phase) || closeup_names().get(st.phase as usize - 2).is_none_or(|n| n != GARRISON_SHOT) {
        return;
    }
    done.push(st.phase);
    let Some(b) = garrison_house(&bl, &inf).filter(|_| !matches!(inf.squads[0].task, Task::Garrisoned { .. })) else { return };
    let none = Battle::new(&cfg.combat, 1);
    let battle = battle.as_deref().unwrap_or(&none);
    let hp: Vec<f32> = inf.squads[0].soldiers.iter().map(|m| m.hp).collect();
    for i in 0..inf.squads[0].soldiers.len() {
        if inf.squads[0].soldiers[i].afoot() {
            garrison::enter(&mut inf, &mut bl, &map, &cfg, battle, b, (0, i));
        }
    }
    inf.squads[0].task = Task::Garrisoned { b, focus: None };
    inf.pick(Some(0), false);
    println!("rustline presidio: integrità prima {hp:?}");
    let h = &bl.list[b];
    println!(
        "rustline presidio: {} dentro l'edificio {b} ({}x{} m da {} {}, {}/{}), ai piani {:?}, a {:?}",
        h.occ.len(),
        h.w,
        h.d,
        h.x0,
        h.z0,
        h.occ.len(),
        h.cap,
        inf.squads[0].soldiers.iter().map(|m| m.y - h.g).collect::<Vec<_>>(),
        inf.squads[0].soldiers.iter().map(|m| m.pos).collect::<Vec<_>>()
    );
}

/// The close view of the house the `presidio` close-up frames: from the south-east, 40 degrees down.
fn garrison_view(bl: &Buildings, inf: &Infantry, fov: f32) -> Option<Transform> {
    let h = &bl.list[garrison_house(bl, inf)?];
    let lo = Vec3::new(h.x0 as f32, h.g, h.z0 as f32);
    let hi = Vec3::new((h.x0 + h.w) as f32, h.g + h.h, (h.z0 + h.d) as f32);
    let (c, r) = ((lo + hi) * 0.5, (hi - lo).length() * 0.5 + 3.0);
    let d = r / (fov / 2.0).tan() + 4.0;
    let pitch = 40f32.to_radians();
    let dir = Vec3::new(pitch.cos() * std::f32::consts::FRAC_1_SQRT_2, pitch.sin(), pitch.cos() * std::f32::consts::FRAC_1_SQRT_2);
    Some(Transform::from_translation(c + dir * d).looking_at(c, Vec3::Y))
}

/// A close-up name's zone, and whether to scorch round it first (`*` at its end).
fn zone_target(name: &str) -> (&str, bool) {
    name.strip_suffix('*').map_or((name, false), |z| (z, true))
}

/// The blasts round a zone's south-east foot (its x and z high sides, metres `lo`..`hi`, ground `base`): one at each
/// end and the middle of each side, 1.5 m out.
fn scorch_points(lo: Vec3, hi: Vec3, base: f32) -> Vec<Vec3> {
    let out = 1.5;
    let mid = (lo + hi) * 0.5;
    [Vec2::new(hi.x + out, lo.z), Vec2::new(hi.x + out, mid.z), Vec2::new(hi.x + out, hi.z + out), Vec2::new(mid.x, hi.z + out), Vec2::new(lo.x, hi.z + out)]
        .into_iter()
        .map(|p| Vec3::new(p.x, base, p.y))
        .collect()
}

/// The map run's `<zone>*` close-ups: two blasts of 3 m on each of five points along the zone's south-east foot, once,
/// as the close-up begins. A shot is taken as the next frame is drawn, so the close-up before this one may already show
/// the burn: frame the clean view two close-ups earlier (`fattoria,chiesa,fattoria*`).
pub fn scorch_for_closeup(
    mode: Res<RunMode>,
    st: Option<Res<MapRun>>,
    map: Option<Res<VoxelMap>>,
    mut done: Local<Vec<u8>>,
    mut blasts: MessageWriter<crate::systems::Blast>,
) {
    let RunMode::Map { .. } = &*mode else { return };
    let (Some(st), Some(map)) = (st, map) else { return };
    if st.phase < 2 || done.contains(&st.phase) {
        return;
    }
    done.push(st.phase);
    let names = closeup_names();
    let Some((zone, true)) = names.get(st.phase as usize - 2).map(|n| zone_target(n)) else { return };
    let Some(z) = map.zones.iter().find(|z| z.name == zone) else { return };
    let vm = map.voxel_m;
    let v = |a: [i32; 3]| Vec3::new(a[0] as f32, a[1] as f32, a[2] as f32) * vm;
    for at in scorch_points(v(z.lo), v(z.hi), z.base as f32 * vm) {
        // two rounds on each point, as a short fight leaves it
        for _ in 0..2 {
            blasts.write(crate::systems::Blast { at, radius_m: 3.0, pierce: false });
        }
    }
}

/// The first obstacle of the kind `id`, in the order they were spawned (their ids).
fn first_obstacle<'a>(obs: impl Iterator<Item = (&'a Hittable, &'a Obstacle)>, id: &str) -> Option<Vec3> {
    obs.filter(|(_, o)| kind_id(o.kind) == Some(id)).min_by_key(|(h, _)| h.id).map(|(_, o)| o.at)
}

/// A close view of an obstacle's foot at `at`: from the south-east, 35 degrees down, 10 m off.
fn obstacle_view(at: Vec3) -> Transform {
    let pitch = 35f32.to_radians();
    let dir = Vec3::new(pitch.cos() * std::f32::consts::FRAC_1_SQRT_2, pitch.sin(), pitch.cos() * std::f32::consts::FRAC_1_SQRT_2);
    let c = at + Vec3::Y * 0.8;
    Transform::from_translation(c + dir * 10.0).looking_at(c, Vec3::Y)
}

/// The map run's `sito:ponte!` close-up (design/bridge-rules.md P6): the river's first bridge's middle span blown
/// out whole, once, as the close-up begins, and its rubble laid in the river as the game lays it (a ford of wreckage).
pub fn blow_span_for_closeup(
    mode: Res<RunMode>,
    cfg: Res<GameConfig>,
    st: Option<Res<MapRun>>,
    land: Option<Res<MapLand>>,
    map: Option<ResMut<VoxelMap>>,
    mut done: Local<Vec<u8>>,
) {
    let RunMode::Map { .. } = &*mode else { return };
    let (Some(st), Some(land), Some(mut map)) = (st, land, map) else { return };
    if st.phase < 2 || done.contains(&st.phase) {
        return;
    }
    done.push(st.phase);
    if closeup_names().get(st.phase as usize - 2).map(String::as_str) != Some("sito:ponte!") {
        return;
    }
    let Some(b) = land.bridges.first() else { return };
    let mut spans = crate::world::bridges::Spans::default();
    spans.check(&mut map, 0.0, cfg.build.bridge_rubble as f32);
    let vm = map.voxel_m;
    let (mx, mz) = ((b.mid()[0] / vm) as i32, (b.mid()[1] / vm) as i32);
    let Some(z) = map.zones.iter().filter(|z| z.name == "ponte").find(|z| (z.lo[0]..z.hi[0]).contains(&mx) && (z.lo[2]..z.hi[2]).contains(&mz)).cloned() else { return };
    for zz in z.lo[2]..z.hi[2] {
        for y in z.lo[1]..z.hi[1] {
            for x in z.lo[0]..z.hi[0] {
                if map.world.is_built(map.world.get(x, y, zz).0) {
                    let _ = map.world.set(x, y, zz, 0, 0);
                }
            }
        }
    }
    spans.check(&mut map, cfg.build.bridge_down as f32, cfg.build.bridge_rubble as f32);
}

/// The map run's `ostacolo:<id>!` close-ups: the obstacles within 20 m of the first of that kind destroyed, once, as
/// the close-up begins.
pub fn destroy_for_closeup(
    mode: Res<RunMode>,
    time: Res<Time>,
    st: Option<Res<MapRun>>,
    mut done: Local<Vec<u8>>,
    mut dead: MessageWriter<Destroyed>,
    mut obs: Query<(&mut Hittable, &Obstacle)>,
) {
    let RunMode::Map { .. } = &*mode else { return };
    let Some(st) = st else { return };
    if st.phase < 2 || done.contains(&st.phase) {
        return;
    }
    done.push(st.phase);
    let names = closeup_names();
    let Some((id, true)) = names.get(st.phase as usize - 2).and_then(|n| obstacle_target(n)) else { return };
    let Some(at) = first_obstacle(obs.iter(), id) else { return };
    for (mut h, o) in &mut obs {
        if o.at.distance(at) < 20.0 {
            end_now(&mut h, o.at, time.elapsed_secs(), &mut dead);
        }
    }
}

/// A close view of the first zone named `name`: from the south-east, 40 degrees down, the whole zone in the frame.
fn closeup_view(map: &VoxelMap, name: &str, fov: f32) -> Option<Transform> {
    let z = map.zones.iter().find(|z| z.name == name)?;
    let vm = map.voxel_m;
    let lo = Vec3::new(z.lo[0] as f32, z.lo[1] as f32, z.lo[2] as f32) * vm;
    let hi = Vec3::new(z.hi[0] as f32, z.hi[1] as f32, z.hi[2] as f32) * vm;
    let c = (lo + hi) * 0.5;
    let r = (hi - lo).length() * 0.5;
    let d = r / (fov / 2.0).tan() + 4.0;
    let pitch = 40f32.to_radians();
    let dir = Vec3::new(pitch.cos() * std::f32::consts::FRAC_1_SQRT_2, pitch.sin(), pitch.cos() * std::f32::consts::FRAC_1_SQRT_2);
    Some(Transform::from_translation(c + dir * d).looking_at(c, Vec3::Y))
}

/// A close-up of a place on the ground (`sito:uscita`, `sito:insediamento`): `r` metres round it framed from the
/// south-east, 40 degrees down.
fn point_view(map: &VoxelMap, at: Vec2, r: f32, fov: f32) -> Transform {
    let c = Vec3::new(at.x, map.height_at(at.x, at.y), at.y);
    let d = r / (fov / 2.0).tan() + 4.0;
    let pitch = 40f32.to_radians();
    let dir = Vec3::new(pitch.cos() * std::f32::consts::FRAC_1_SQRT_2, pitch.sin(), pitch.cos() * std::f32::consts::FRAC_1_SQRT_2);
    Transform::from_translation(c + dir * d).looking_at(c, Vec3::Y)
}

/// The map run's view on the camera (PostUpdate, before the transforms propagate).
#[allow(clippy::too_many_arguments)]
pub fn place_map_camera(
    mode: Res<RunMode>,
    cfg: Res<GameConfig>,
    st: Option<Res<MapRun>>,
    map: Option<Res<VoxelMap>>,
    land: Option<Res<MapLand>>,
    obs: Query<(&Hittable, &Obstacle)>,
    mut cams: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
    (bl, inf): (Option<Res<Buildings>>, Option<Res<Infantry>>),
) {
    let RunMode::Map { .. } = &*mode else { return };
    let (Some(map), Some(land)) = (map, land) else { return };
    let phase = st.map_or(0, |s| s.phase);
    let side = map.side_m();
    // The view: from high up over the middle in the first phase, from the start's corner after.
    let fov = cfg.camera.fov_deg.to_radians();
    let mid = Vec3::new(side / 2.0, 0.0, side / 2.0);
    let names = closeup_names();
    let near = |n: &String| match obstacle_target(n) {
        Some((id, _)) => first_obstacle(obs.iter(), id).map(obstacle_view),
        None if n == GARRISON_SHOT => garrison_view(bl.as_deref()?, inf.as_deref()?, fov),
        None if n == "sito:uscita" => {
            let e = land.sites.iter().find(|s| matches!(s.kind, crate::world::plot::SiteKind::Exit | crate::world::plot::SiteKind::Fortress))?;
            Some(point_view(&map, Vec2::new(e.x as f32 + 0.5, e.z as f32 + 0.5), 11.0, fov))
        }
        None if n == "sito:insediamento" => land.made.settle.map(|s| point_view(&map, Vec2::new(s.at[0] as f32, s.at[1] as f32) / 10.0, 11.0, fov)),
        // map redesign, phase 1: the middle of the longest stream
        None if n == "sito:affluente" => {
            let s = land.land.streams.iter().max_by_key(|s| s.cells.len())?;
            let c = s.cells[s.cells.len() / 2];
            Some(point_view(&map, Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5), 14.0, fov))
        }
        // any point: `punto:x/z/r`, metres, framed from r metres
        None if n.starts_with("punto:") => {
            let v: Vec<f32> = n["punto:".len()..].split('/').filter_map(|t| t.trim().parse().ok()).collect();
            (v.len() == 3).then(|| point_view(&map, Vec2::new(v[0], v[1]), v[2], fov))
        }
        // the bridge over the river (rule B8 v2), its approaches round it
        None if n.trim_end_matches('!') == "sito:ponte" => land.bridges.first().map(|b| point_view(&map, Vec2::from(b.mid()), b.len_m() / 2.0 + 8.0, fov)),
        None => closeup_view(&map, zone_target(n).0, cfg.camera.fov_deg.to_radians()),
    };
    // T12: the whole map straight down at the wide lens, the rest as the game's camera starts, with the game's lens
    let t12 = |n: &String| -> Option<(Transform, f32)> {
        let which = n.strip_prefix("t12:")?;
        if which == "alto" {
            let d = side * 0.55 / (fov / 2.0).tan();
            let top = Transform::from_translation(mid + Vec3::Y * (d + map.height_at(mid.x, mid.z))).looking_at(mid, Vec3::NEG_Z);
            return Some((top, fov));
        }
        let at = t12_spot(&land, which)?;
        let c = &cfg.camera;
        let rig = super::camera::RtsCamera { focus: at, focus_y: map.height_at(at.x, at.y), yaw: c.start_yaw_deg.to_radians(), yaw_target: c.start_yaw_deg.to_radians(), dist: c.start_dist_m };
        Some((super::camera::rig_transform(c, &rig), GAME_FOV_DEG.get().copied().unwrap_or(c.fov_deg).to_radians()))
    };
    let lens = |p: &mut Projection, f: f32| {
        if let Projection::Perspective(pp) = p
            && pp.fov != f
        {
            pp.fov = f;
        }
    };
    if phase >= 2 && let Some((v, f)) = names.get(phase as usize - 2).and_then(t12) {
        for (mut c, mut p) in &mut cams {
            *c = v;
            lens(&mut p, f);
        }
        return;
    }
    if phase >= 2 && let Some(v) = names.get(phase as usize - 2).and_then(near) {
        for (mut c, mut p) in &mut cams {
            *c = v;
            lens(&mut p, fov);
        }
        return;
    }
    let view = if phase == 0 {
        // 55 degrees down, far enough that the whole side fits the frame's height
        let d = side * 0.7 / (fov / 2.0).tan();
        let pitch = 55f32.to_radians();
        Transform::from_translation(mid + Vec3::new(0.0, pitch.sin(), pitch.cos()) * d).looking_at(mid, Vec3::Y)
    } else {
        let (sx, sz) = land.land.frame.real(land.land.frame.sc[0], land.land.frame.sc[1]);
        let start = Vec3::new(sx as f32, map.height_at(sx as f32, sz as f32), sz as f32);
        let back = (start - mid).with_y(0.0).normalize_or_zero();
        Transform::from_translation(start + back * side * 0.15 + Vec3::Y * side * 0.35).looking_at(mid.lerp(start, 0.3), Vec3::Y)
    };
    for (mut c, mut p) in &mut cams {
        *c = view;
        lens(&mut p, fov);
    }
}

/// The map run: the shots, the lines, the exit.
#[allow(clippy::too_many_arguments)]
pub fn drive_map_run(
    mode: Res<RunMode>,
    time: Res<Time>,
    stats: Res<FrameStats>,
    map: Option<Res<VoxelMap>>,
    land: Option<Res<MapLand>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    st: Option<ResMut<MapRun>>,
) {
    let RunMode::Map { dir, .. } = &*mode else { return };
    let (Some(map), Some(land)) = (map, land) else { return };
    let Some(mut st) = st else {
        commands.insert_resource(MapRun { t0: time.elapsed_secs(), ..default() });
        return;
    };
    // the times count from the map's coming in, so a big map's atlas has its seconds to go up after the loading
    let t = time.elapsed_secs() - st.t0;
    let spec = &land.land.spec;
    let tag = format!(
        "{}-{}-{}-{}",
        spec.biome.as_ref().map_or("prova", |b| b.id.as_str()),
        spec.geos.iter().map(|g| g.id()).collect::<Vec<_>>().join("+"),
        spec.shape.id(),
        map.seed
    );
    let shot = |commands: &mut Commands, name: &str| {
        let _ = fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    match st.phase {
        0 if t >= SETTLE_S => {
            println!("{}", land.summary_line());
            println!("{}", map.summary_line());
            shot(&mut commands, &format!("porting-mappe-{tag}-alto.png"));
            st.phase = 1;
            st.exit_at = t + BETWEEN_S;
        }
        1 if t >= st.exit_at => {
            shot(&mut commands, &format!("porting-mappe-{tag}-angolo.png"));
            let s = stats.summary();
            println!("rustline mappa: frame medio {:.2} ms, peggiore {:.2} ms", s.mean_ms, s.worst_ms);
            st.phase = 2;
            st.exit_at = t + BETWEEN_S;
        }
        p if p >= 2 && t >= st.exit_at => {
            let names = closeup_names();
            let k = p as usize - 2;
            if k < names.len() {
                if map.zones.iter().any(|z| z.name == zone_target(&names[k]).0) || obstacle_target(&names[k]).is_some() || names[k] == GARRISON_SHOT || names[k].starts_with("sito:") || names[k].starts_with("punto:") || names[k].starts_with("t12:") {
                    let file = names[k].replace(' ', "_").replace(':', "-").replace('/', "_").replace('!', "-distrutto").replace('*', "-bruciato").replace('~', "-in-fiamme");
                    shot(&mut commands, &format!("porting-mappe-{tag}-{file}.png"));
                } else {
                    println!("rustline mappa: nessuna zona «{}»", names[k]);
                }
                st.phase += 1;
                st.exit_at = t + BETWEEN_S;
            } else {
                exit.write(AppExit::Success);
            }
        }
        _ => {}
    }
}
