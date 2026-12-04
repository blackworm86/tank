//! The fog of war over the 3D view, as in a classic real-time strategy game (js/view.js `updateFogMesh`, iteration
//! 154; the director: "la mappa non ancora esplorata sia completamente nera, e quella esplorata ma non attualmente
//! visibile sia grigiata"): a sheet with one corner per 2 m fog cell. Land nobody has reached is solid black
//! (`sight.fog_unknown`), the sheet raised on a lid `sight.fog_lid` m over the highest top within 4 m (smoothed twice,
//! so it lies soft over trees and roofs); land seen before but watched by nobody now lies under a grey veil
//! (`sight.fog_dark`) just over its tops. The edges blend over a cell or two. The lid is made once a map; the corners
//! move and take their colours again after each of the fog's looks.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    content::data::Content,
    systems::fog::Fog,
    world::{MapLand, VoxelMap},
};

/// How high a tree's crown reaches over its ground, metres (the tallest conifer `trees_view` draws).
const TREE_TOP_M: f32 = 7.0;
/// The grey of the veil (js `uGrey`).
const GREY: [f32; 3] = [0.09, 0.092, 0.097];
/// The veil lies this far over the tops it covers, metres.
const VEIL_LIFT_M: f32 = 0.15;

/// The sheet: its mesh and entity, the lid's heights by corner, the tops on the 1 m grid, the fog's look it last took.
#[derive(Resource, Default)]
pub struct FogLid {
    mesh: Option<Handle<Mesh>>,
    entity: Option<Entity>,
    g: usize,
    lid: Vec<f32>,
    top: Vec<f32>,
    n: usize,
    looks: Option<u32>,
}

/// The tops on the 1 m grid: the voxels' column, and a tree's crown over its ground.
fn tops(map: &VoxelMap, land: Option<&MapLand>) -> (Vec<f32>, usize) {
    let n = map.side_m().ceil().max(1.0) as usize;
    let mut t = vec![0.0; n * n];
    for z in 0..n {
        for x in 0..n {
            t[x + n * z] = map.height_at(x as f32 + 0.5, z as f32 + 0.5);
        }
    }
    if let Some(l) = land {
        for &[x, z] in &l.trees {
            if x >= 0 && z >= 0 && (x as usize) < n && (z as usize) < n {
                let i = x as usize + n * z as usize;
                t[i] = t[i].max(map.height_at(x as f32 + 0.5, z as f32 + 0.5) + TREE_TOP_M);
            }
        }
    }
    (t, n)
}

/// The lid by corner (js `R3.fogLid`): over each of the `g + 1` x `g + 1` corners the highest of the 1 m `top`s
/// within 4 m, smoothed twice over 5 x 5 corners and never more than 1.5 m under the top it came from.
pub fn lid(top: &[f32], n: usize, g: usize) -> Vec<f32> {
    let c = g + 1;
    let at = |x: i32, z: i32| top[(x.clamp(0, n as i32 - 1)) as usize + n * (z.clamp(0, n as i32 - 1)) as usize];
    let mut l = vec![0.0f32; c * c];
    for z in 0..=g {
        for x in 0..=g {
            let mut m = f32::MIN;
            for dz in (-4..=4).step_by(2) {
                for dx in (-4..=4).step_by(2) {
                    m = m.max(at(x as i32 * 2 + dx, z as i32 * 2 + dz));
                }
            }
            l[x + c * z] = m;
        }
    }
    let mut t2 = vec![0.0f32; c * c];
    for _ in 0..2 {
        for z in 0..=g {
            for x in 0..=g {
                let (mut s, mut k) = (0.0, 0.0);
                for dz in -2i32..=2 {
                    for dx in -2i32..=2 {
                        let (xx, zz) = (x as i32 + dx, z as i32 + dz);
                        if xx < 0 || zz < 0 || xx > g as i32 || zz > g as i32 {
                            continue;
                        }
                        s += l[xx as usize + c * zz as usize];
                        k += 1.0;
                    }
                }
                t2[x + c * z] = (l[x + c * z] - 1.5).max(s / k);
            }
        }
        std::mem::swap(&mut l, &mut t2);
    }
    l
}

/// How much of a corner is the unexplored black, 0-1, from how explored it is (js `FOG_FS` `unk`).
pub fn unknown_share(e: f32) -> f32 {
    let s = ((e - 0.1) / 0.8).clamp(0.0, 1.0);
    1.0 - s * s * (3.0 - 2.0 * s)
}

/// A corner's colour (js `FOG_FS`): `e` how explored, `v` how seen, both 0-1 averaged over its four cells; `unknown`
/// the black's alpha, `dark` the veil's.
pub fn corner_colour(e: f32, v: f32, unknown: f32, dark: f32) -> [f32; 4] {
    let unk = unknown_share(e);
    let veil = (1.0 - v) * dark;
    [GREY[0] * (1.0 - unk), GREY[1] * (1.0 - unk), GREY[2] * (1.0 - unk), veil + (unknown - veil) * unk]
}

/// Each frame: the sheet made for a new map, its corners laid again after a look of the fog.
#[allow(clippy::too_many_arguments)]
fn fog_lid(
    mut commands: Commands,
    mut lidr: ResMut<FogLid>,
    fog: Option<Res<Fog>>,
    map: Option<Res<VoxelMap>>,
    land: Option<Res<MapLand>>,
    content: Option<Res<Content>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut vis: Query<&mut Visibility>,
) {
    let (Some(fog), Some(map), Some(c)) = (fog, map, content) else { return };
    let rule = |k: &str| c.rule("sight", k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32;
    let on = rule("fog") > 0.5;
    if let Some(e) = lidr.entity
        && let Ok(mut v) = vis.get_mut(e)
    {
        let want = if on { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if !on {
        return;
    }
    let g = fog.g;
    let new_land = land.as_ref().is_some_and(|l| l.is_changed());
    // a new map (a new sector, a reload): the tops, the lid and the mesh again
    if lidr.mesh.is_none() || lidr.g != g || new_land {
        if let Some(e) = lidr.entity.take() {
            commands.entity(e).despawn();
        }
        let (top, n) = tops(&map, land.as_deref());
        let l = lid(&top, n, g);
        let cn = g + 1;
        let mut idx = Vec::with_capacity(g * g * 6);
        for z in 0..g {
            for x in 0..g {
                let a = (x + cn * z) as u32;
                let (b, cc) = (a + 1, a + cn as u32);
                idx.extend_from_slice(&[a, cc, b, b, cc, cc + 1]);
            }
        }
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; cn * cn]);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; cn * cn]);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32, 0.0, 0.0, 1.0]; cn * cn]);
        m.insert_indices(Indices::U32(idx));
        let h = meshes.add(m);
        let mat = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            double_sided: true,
            fog_enabled: false,
            ..default()
        });
        let e = commands.spawn((Mesh3d(h.clone()), MeshMaterial3d(mat), Transform::default(), NotShadowCaster, NotShadowReceiver, NoFrustumCulling, Name::new("fog lid"))).id();
        *lidr = FogLid { mesh: Some(h), entity: Some(e), g, lid: l, top, n, looks: None };
    }
    if lidr.looks == Some(fog.looks) {
        return;
    }
    lidr.looks = Some(fog.looks);
    let (unknown, lift, dark) = (rule("fog_unknown"), rule("fog_lid"), rule("fog_dark"));
    let (cn, n) = (g + 1, lidr.n);
    let cell = |a: &[f32], x: i32, z: i32| a[(x.clamp(0, g as i32 - 1)) as usize + g * (z.clamp(0, g as i32 - 1)) as usize];
    let top = |x: i32, z: i32| lidr.top[(x.clamp(0, n as i32 - 1)) as usize + n * (z.clamp(0, n as i32 - 1)) as usize];
    let mut pos = Vec::with_capacity(cn * cn);
    let mut col = Vec::with_capacity(cn * cn);
    for z in 0..=g as i32 {
        for x in 0..=g as i32 {
            let v = (cell(&fog.vis, x - 1, z - 1) + cell(&fog.vis, x, z - 1) + cell(&fog.vis, x - 1, z) + cell(&fog.vis, x, z)) / 4.0;
            let e = (cell(&fog.exp, x - 1, z - 1) + cell(&fog.exp, x, z - 1) + cell(&fog.exp, x - 1, z) + cell(&fog.exp, x, z)) / 4.0;
            let (wx, wz) = (x * 2, z * 2);
            let h = top(wx - 1, wz - 1).max(top(wx, wz - 1)).max(top(wx - 1, wz)).max(top(wx, wz));
            // known land: the veil lies on it; unknown land: the sheet stands on its lid, so the black never slices
            // through a roof or a tree; between, it comes down as the black thins (the JS keeps the edge up on the lid
            // until the land is fully known, and from the slanted camera that floats a dark band over land already seen)
            let y = h + VEIL_LIFT_M + (lidr.lid[x as usize + cn * z as usize] + lift - h - VEIL_LIFT_M).max(0.0) * unknown_share(e);
            pos.push([wx as f32, y, wz as f32]);
            col.push(corner_colour(e, v, unknown, dark));
        }
    }
    let Some(mut m) = lidr.mesh.as_ref().and_then(|h| meshes.get_mut(h)) else { return };
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
}

/// The fog of war's sheet over the 3D view.
pub struct FogViewPlugin;

impl Plugin for FogViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FogLid>().add_systems(Update, fog_lid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unexplored_is_solid_black_seen_is_clear_and_known_unseen_is_veiled() {
        assert_eq!(corner_colour(0.0, 0.0, 1.0, 0.72), [0.0, 0.0, 0.0, 1.0]);
        assert!(corner_colour(1.0, 1.0, 1.0, 0.72)[3].abs() < 1e-6, "seen now: no veil");
        let veil = corner_colour(1.0, 0.0, 1.0, 0.72);
        assert!((veil[3] - 0.72).abs() < 1e-6 && (veil[0] - GREY[0]).abs() < 1e-6);
    }

    #[test]
    fn the_lid_stands_over_the_highest_top_near_and_is_smooth() {
        // 40 m of flat ground 1 m high with one 9 m tower at (20, 20)
        let n = 40;
        let mut top = vec![1.0; n * n];
        top[20 + n * 20] = 9.0;
        let l = lid(&top, n, n / 2);
        let c = n / 2 + 1;
        assert!(l[10 + c * 10] > 2.0, "{}", l[10 + c * 10]);
        assert!((l[0] - 1.0).abs() < 1e-4);
        assert!((l[10 + c * 10] - l[11 + c * 10]).abs() < 8.0);
    }
}
