//! The big maps' props drawn as the prototype draws them (porting phase 9e; js/biomes.js `propModels`, `partsGeo`,
//! `signTex`, `buildPropsView`, `updatePropsView` at commit 35266ce): light models over the voxels, never voxels. Each
//! kind is one mesh of boxes, cylinders, cones and rings with its colours in the vertices; a barrel takes its own
//! colour, a barrel or crate a bearing from the hash of its place. A sign is a dark back and its painted board on both
//! faces: the painting's ground, its border and its word in the JS's colours, the letters from a small pixel font.
//!
//! The wires between the power poles and the pylons (js `wiresView`): each a line of ten pieces sagging between its two
//! ends, gone when the cell of either support that holds it is.
//!
//! A prop goes when the 1 m voxel it stands on or hangs from is blown away (checked every 0.4 s, as the JS), a wreck
//! blackens when destroyed; where nobody looks, both wait until the prop's cell is seen (the fog of war's memory,
//! design/fog-of-war.md; the fog's look is painted on the props by fog_view.rs). Left out for their systems: the tank
//! crushing what it drives over, the props' weathering (js `propWeatherShader`, with the voxels' own).

use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    image::Image,
    mesh::{CylinderMeshBuilder, Indices, MeshBuilder, PrimitiveTopology, TorusMeshBuilder, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use super::{
    fog_view::{FogMat, FogView, SEEN},
    tank_view::rgb,
};
use crate::{
    content::data::Content,
    systems::{
        hittable::{Destroyed, Hittable, PROP_BASE},
        obstacles::{Dies, Obstacle, ObstaclesPlugin, end_now, obstacle_for},
    },
    world::{
        MapLand, MapReady, VoxelMap,
        fine::FineIds,
        noise::hash2,
        plot::{Prop, PropKind, Wire},
    },
};

/// One part of a model (js `partsGeo`'s `[kind, sx, sy, sz, x, y, z, hex]`): a shape and its size.
#[derive(Clone, Copy, Debug)]
enum Part {
    /// A box sx × sy × sz.
    Cuboid([f32; 3]),
    /// An upright cylinder sx across, sy tall.
    Cyl([f32; 2]),
    /// A ring sx across of a tube sz thick, lying flat.
    Ring([f32; 2]),
    /// A square beam `t` thick from one point to another (its foot field is the first point).
    Beam([f32; 3], f32),
    /// A wheel sx across of a tube sz thick, standing upright along x.
    Wheel([f32; 2]),
}

/// The parts of a kind and variant (js `propModels`; the obstacles out of the voxels after the JS's fine shapes): each
/// a shape, the middle of its foot and its colour (white where the prop's own colour paints it).
fn parts(k: PropKind, variant: u8) -> Vec<(Part, [f32; 3], u32)> {
    use Part::*;
    match k {
        PropKind::Barrel | PropKind::FuelDrum => vec![
            (Cyl([0.62, 0.86]), [0.0, 0.0, 0.0], 0xffffff),
            (Cyl([0.66, 0.06]), [0.0, 0.2, 0.0], 0xcccccc),
            (Cyl([0.66, 0.06]), [0.0, 0.62, 0.0], 0xcccccc),
        ],
        PropKind::Crate => vec![
            (Cuboid([0.8, 0.7, 0.8]), [0.0, 0.0, 0.0], 0x8a6a3c),
            (Cuboid([0.84, 0.08, 0.84]), [0.0, 0.32, 0.0], 0x6a4e2a),
            (Cuboid([0.1, 0.72, 0.84]), [0.0, 0.0, 0.0], 0x6a4e2a),
        ],
        PropKind::Tyres => vec![
            (Ring([0.8, 0.16]), [0.0, 0.16, 0.0], 0x2a2828),
            (Ring([0.8, 0.16]), [0.0, 0.46, 0.0], 0x2e2c2c),
            (Ring([0.8, 0.16]), [0.0, 0.76, 0.0], 0x2a2828),
        ],
        PropKind::Pump => vec![
            (Cuboid([0.6, 0.15, 0.5]), [0.0, 0.0, 0.0], 0x8a8a84),
            (Cuboid([0.46, 1.3, 0.36]), [0.0, 0.15, 0.0], 0x8e3a2c),
            (Cuboid([0.36, 0.3, 0.38]), [0.0, 1.0, 0.0], 0xe8e0cc),
            (Cuboid([0.08, 0.5, 0.08]), [0.28, 0.55, 0.0], 0x222222),
        ],
        PropKind::Lamp => vec![
            (Cyl([0.14, 4.2]), [0.0, 0.0, 0.0], 0x4a4e52),
            (Cuboid([1.1, 0.1, 0.12]), [0.5, 4.1, 0.0], 0x4a4e52),
            (Cuboid([0.36, 0.14, 0.24]), [1.0, 3.98, 0.0], 0xe8e4c0),
        ],
        PropKind::Well => vec![
            (Cuboid([0.1, 1.6, 0.1]), [-1.0, 0.0, 0.0], 0x5e4a38),
            (Cuboid([0.1, 1.6, 0.1]), [1.0, 0.0, 0.0], 0x5e4a38),
            (Cuboid([2.4, 0.5, 0.9]), [0.0, 1.6, 0.0], 0x8f3b26),
            (Cyl([0.12, 1.9]), [0.0, 1.2, 0.0], 0x3a3a3a),
        ],
        // (a flag and a drape are models of their own, banners_view.rs; the Horde's structures too,
        // horde_structures_view.rs)
        PropKind::Sign | PropKind::Flag | PropKind::Drape => Vec::new(),
        PropKind::HordeMast | PropKind::HordeRelay | PropKind::HordeCage | PropKind::HordeTent | PropKind::HordeScaffold => Vec::new(),
        // js/structs.js `fineCar`: a body 4 × 2 m and 0.75 tall over the hubs, a cab of four pillars and a roof, no
        // glass, no wheels (along x)
        PropKind::Wreck => vec![
            (Cuboid([4.0, 0.75, 2.0]), [0.0, 0.25, 0.0], 0xffffff),
            (Cuboid([0.35, 0.25, 0.3]), [-1.3, 0.0, -0.85], 0x3a2a22),
            (Cuboid([0.35, 0.25, 0.3]), [-1.3, 0.0, 0.85], 0x3a2a22),
            (Cuboid([0.35, 0.25, 0.3]), [1.3, 0.0, -0.85], 0x3a2a22),
            (Cuboid([0.35, 0.25, 0.3]), [1.3, 0.0, 0.85], 0x3a2a22),
            (Cuboid([0.25, 0.75, 0.25]), [-0.7, 1.0, -0.75], 0xffffff),
            (Cuboid([0.25, 0.75, 0.25]), [-0.7, 1.0, 0.75], 0xffffff),
            (Cuboid([0.25, 0.75, 0.25]), [0.85, 1.0, -0.75], 0xffffff),
            (Cuboid([0.25, 0.75, 0.25]), [0.85, 1.0, 0.75], 0xffffff),
            (Cuboid([1.8, 0.2, 1.75]), [0.05, 1.55, 0.0], 0xffffff),
        ],
        // js/biomes.js `hedgehog`: three beams half a metre thick crossed at the middle
        PropKind::Hedgehog => vec![
            (Beam([0.9, 1.35, 0.9], 0.4), [-0.9, 0.25, -0.9], 0xffffff),
            (Beam([-0.9, 1.35, 0.9], 0.4), [0.9, 0.25, -0.9], 0xffffff),
            (Beam([0.0, 1.35, -1.1], 0.4), [0.0, 0.25, 1.1], 0xffffff),
            (Cuboid([0.7, 0.9, 0.7]), [0.0, 0.0, 0.0], 0xffffff),
        ],
        PropKind::Hay => vec![(Cuboid([1.0, 1.0, 1.0]), [0.0, 0.0, 0.0], 0xffffff), (Cuboid([1.02, 0.06, 1.02]), [0.0, 0.3, 0.0], 0xb89a4a), (Cuboid([1.02, 0.06, 1.02]), [0.0, 0.65, 0.0], 0xb89a4a)],
        // js/biomes.js `dumpster`: the bin 1.75 × 1 m and 1.25 tall in its paint, its lid down, up or gone, rusty handles
        PropKind::Dumpster => {
            let mut v = vec![
                (Cuboid([1.75, 1.25, 1.0]), [0.0, 0.0, 0.0], 0xffffff),
                (Cuboid([0.125, 0.25, 0.5]), [-0.94, 0.75, 0.0], 0x7a4a2e),
                (Cuboid([0.125, 0.25, 0.5]), [0.94, 0.75, 0.0], 0x7a4a2e),
            ];
            match variant {
                0 => v.push((Cuboid([0.875, 0.25, 1.0]), [-0.44, 1.25, 0.0], 0xffffff)),
                1 => v.push((Cuboid([1.75, 0.75, 0.25]), [0.0, 1.25, 0.375], 0xffffff)),
                _ => {}
            }
            v
        }
        // js/biomes.js propModels `fire`: a drum; its flames and smoke are a plume over it (plumes.rs, [`FireDrum`])
        PropKind::Fire => vec![(Cyl([0.62, 0.86]), [0.0, 0.0, 0.0], 0x5a3a2a)],
        PropKind::Beacon => vec![(Cyl([0.5, 0.4]), [0.0, 0.0, 0.0], 0x8cff6a)],
        // `bike`: two wheels, the frame in its paint, the bars
        PropKind::Bike => vec![
            (Wheel([0.6, 0.08]), [-0.55, 0.3, 0.0], 0x1a1a1a),
            (Wheel([0.6, 0.08]), [0.55, 0.3, 0.0], 0x1a1a1a),
            (Cuboid([1.1, 0.3, 0.22]), [0.0, 0.45, 0.0], 0xffffff),
            (Cuboid([0.06, 0.4, 0.5]), [0.5, 0.7, 0.0], 0x777777),
        ],
        // `barrier`: its post, then twelve pieces of the pole, red and white
        PropKind::Barrier => {
            let mut v = vec![(Cuboid([0.3, 1.1, 0.3]), [0.0, 0.0, 0.0], 0x5a5a5a)];
            v.extend((0..12).map(|i| (Cuboid([1.0, 0.18, 0.18]), [i as f32 - 5.5, 0.9, 0.0], if i % 2 == 1 { 0xe8e0cc } else { 0xc8302a })));
            v
        }
        PropKind::Paint => vec![(Cuboid([1.0, 0.03, 1.0]), [0.0, 0.0, 0.0], 0xe8c83a)],
    }
}

/// Whether a kind glows (js `propGlow`: the beacons, drawn unlit; a fire drum's glow is its plume's).
pub fn glows(k: PropKind) -> bool {
    matches!(k, PropKind::Beacon)
}

/// The JS's colour as three.js gives it to a vertex (its sRGB hex, in linear light).
fn lin(hex: u32) -> [f32; 4] {
    let c = rgb(hex).to_linear();
    [c.red, c.green, c.blue, 1.0]
}

/// A kind's model: its parts in one mesh of separate corners, the colours in them (js `partsGeo`).
pub fn model(k: PropKind, variant: u8) -> Mesh {
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut nor: Vec<[f32; 3]> = Vec::new();
    let mut col: Vec<[f32; 4]> = Vec::new();
    for (part, at, hex) in parts(k, variant) {
        let (m, lift) = match part {
            Part::Cuboid([x, y, z]) => (Cuboid::new(x, y, z).mesh().build(), y / 2.0),
            Part::Cyl([d, h]) => (CylinderMeshBuilder::new(d / 2.0, h, 10).build(), h / 2.0),
            Part::Ring([d, t]) => (TorusMeshBuilder::new(d / 2.0 - t, d / 2.0 + t).minor_resolution(6).major_resolution(12).build(), 0.0),
            Part::Wheel([d, t]) => (
                TorusMeshBuilder::new(d / 2.0 - t, d / 2.0 + t).minor_resolution(6).major_resolution(12).build().rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                0.0,
            ),
            Part::Beam(to, t) => {
                // a box along y, turned to run from the foot to `to` and moved to its middle
                let (from, to) = (Vec3::from(at), Vec3::from(to));
                let d = to - from;
                let m = Cuboid::new(t, d.length(), t).mesh().build().rotated_by(Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)));
                (m.translated_by((from + to) / 2.0 - from), 0.0)
            }
        };
        let m = m.translated_by(Vec3::new(at[0], at[1] + lift, at[2])).with_duplicated_vertices();
        let (Some(VertexAttributeValues::Float32x3(p)), Some(VertexAttributeValues::Float32x3(n))) =
            (m.attribute(Mesh::ATTRIBUTE_POSITION), m.attribute(Mesh::ATTRIBUTE_NORMAL))
        else {
            continue;
        };
        if k == PropKind::Wreck && hex == 0xffffff {
            // A7 (js structs.js meshStruct): each face blackened by burnt × (0.35 + 0.65 × its hash)
            let b = crate::world::kit::wreck_burnt(variant);
            let part = col.len() as i32;
            col.extend((0..p.len()).map(|i| {
                let f = 1.0 - b * (0.35 + 0.65 * hash2(part * 5 + (i / 6) as i32, part * 3, 31) as f32);
                let c = lin(hex);
                [c[0] * f, c[1] * f, c[2] * f, 1.0]
            }));
        } else {
            col.extend(std::iter::repeat_n(lin(hex), p.len()));
        }
        pos.extend_from_slice(p);
        nor.extend_from_slice(n);
    }
    let n = pos.len() as u32;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32((0..n).collect()))
}

/// A painting's ground, its ink and its word (js `signTex`'s table: the paintings the map's props use).
pub fn painting(tex: &str) -> (u32, u32, &'static str) {
    match tex {
        "garage" => (0x26211c, 0xffc93c, "OFFICINA"),
        "fuel" => (0xe8e0cc, 0xa62f28, "BENZINA"),
        "bar" => (0x3a2418, 0xffd36a, "BAR"),
        "farmacia" => (0xe8e0cc, 0x2f7a3a, "FARMACIA"),
        "alimentari" => (0x2a3a5a, 0xe8e0cc, "ALIMENTARI"),
        "tabacchi" => (0x1e2a3a, 0xe8e0cc, "TABACCHI"),
        "ferramenta" => (0x5a2a18, 0xffd36a, "FERRAMENTA"),
        "hotel" => (0x3a1e2a, 0xffd8a0, "HOTEL"),
        "market" => (0x2a1e10, 0xffd36a, "MERCATO"),
        "toll" => (0xe8e0cc, 0xa62f28, "ALT 4"),
        // the Desert Rats' board in their palette (design/fazioni.md 2, F1): grey sheet metal, pink letters
        "ratti" => (0x7c7f84, 0xd47fa3, "RATTI"),
        "village" => (0xe8e0cc, 0x3a5a2a, "I POZZI"),
        // F0 (design/fazioni.md 3.1): the Free Peoples' well-village, its board in their blue (data/base/factions.toml)
        "borgo" => (0x2e63b8, 0xf3efe6, "POPOLI LIBERI"),
        "cult" => (0x2a1408, 0xe8905a, "RUGGINE"),
        "mines" => (0xb8281e, 0xf2ece0, "MINE"),
        _ => (0x3a2c22, 0xe8e0cc, ""),
    }
}

/// The letters of the boards' words, 5 × 7 pixels, a row a string top to bottom (blank for any other).
pub fn glyph(c: char) -> [&'static str; 7] {
    match c {
        'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'B' => ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
        'C' => [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
        'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
        'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
        'H' => ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'I' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "#####"],
        'L' => ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
        'M' => ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
        'N' => ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"],
        'O' => [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'R' => ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
        'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
        'Z' => ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
        'G' => [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".###."],
        'P' => ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
        'U' => ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        '4' => ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
        _ => ["....."; 7],
    }
}

/// A board's painting, 256 × 96 as the JS's canvas, RGBA: the ground, a border 8 px wide 6 px in, the word in the
/// middle as large as the board lets it be (at most 46 px tall and 224 wide, the JS's font).
pub fn sign_pixels(tex: &str) -> (usize, usize, Vec<u8>) {
    let (w, h) = (256usize, 96usize);
    let (bg, ink, word) = painting(tex);
    let px = |hex: u32| [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255];
    let mut data: Vec<u8> = std::iter::repeat_n(px(bg), w * h).flatten().collect();
    let mut set = |x: usize, y: usize| {
        if x < w && y < h {
            data[(x + w * y) * 4..(x + w * y) * 4 + 4].copy_from_slice(&px(ink));
        }
    };
    let band = |v: usize, n: usize| (2..10).contains(&v) || (n - 10..n - 2).contains(&v);
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            if band(x, w) || band(y, h) {
                set(x, y);
            }
        }
    }
    let n = word.chars().count();
    if n > 0 {
        let cols = 6 * n - 1;
        let s = (224 / cols).clamp(1, 46 / 7);
        let (x0, y0) = ((w - cols * s) / 2, (h - 7 * s) / 2);
        for (i, c) in word.chars().enumerate() {
            for (r, row) in glyph(c).iter().enumerate() {
                for (k, b) in row.bytes().enumerate() {
                    if b != b'#' {
                        continue;
                    }
                    for dy in 0..s {
                        for dx in 0..s {
                            set(x0 + (i * 6 + k) * s + dx, y0 + r * s + dy);
                        }
                    }
                }
            }
        }
    }
    (w, h, data)
}

/// A drum with a fire in it: the plumes burn a small fire over its top while it stands (plumes.rs).
#[derive(Component, Clone, Copy, Debug)]
pub struct FireDrum;

/// The deserters' barrier pole: it lifts once the toll is paid.
#[derive(Component, Clone, Copy, Debug)]
pub struct BarrierPole;

/// The toll paid: the barrier pole turns up on its post (js: the prop lifts).
fn lift_barrier(enc: Option<Res<crate::campaign::encounters::Encounters>>, mut poles: Query<&mut Transform, With<BarrierPole>>) {
    let Some(enc) = enc else { return };
    if !enc.barrier_up {
        return;
    }
    for mut tf in &mut poles {
        // up about its own forward axis, once
        if tf.rotation.to_euler(EulerRot::YXZ).2.abs() < 0.1 {
            tf.rotate_local_z(std::f32::consts::FRAC_PI_2 * 0.9);
        }
    }
}

/// One drawn prop: the 1 m voxel it stands on or hangs from, metres.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropPart {
    /// The voxel, metres.
    pub anchor: [i32; 3],
}

/// Draws the map's props once the map is made, and takes away those whose voxel went.
pub struct PropsViewPlugin;

impl Plugin for PropsViewPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<ObstaclesPlugin>() {
            app.add_plugins(ObstaclesPlugin);
        }
        app.add_systems(MapReady, (spawn_props, spawn_wires).after(super::ramps::build_field)).add_systems(Update, (drop_props, burn_wrecks, lift_barrier, spawn_late_props));
    }
}

/// The bearing a prop is drawn at: its own, a barrel or crate turned by the hash of its place (js `updatePropsView`).
pub fn drawn_yaw(p: &Prop) -> f32 {
    let turn = if matches!(p.kind, PropKind::Barrel | PropKind::FuelDrum | PropKind::Crate) {
        #[allow(clippy::approx_constant)] // the JS's own 6.28, not TAU
        let full = 6.28;
        hash2((p.at[0] * 9.0) as i32, (p.at[2] * 9.0) as i32, 3) * full
    } else {
        0.0
    };
    (p.yaw + turn) as f32
}

/// Startup, after the map: an entity a prop, a mesh a kind, a material a colour, a painting a sign kind.
pub fn spawn_props(
    mut commands: Commands,
    land: Option<Res<MapLand>>,
    map: Option<Res<VoxelMap>>,
    content: Option<Res<Content>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(land) = land else { return };
    if land.props.is_empty() {
        return;
    }
    let mut models: HashMap<(PropKind, u8), Handle<Mesh>> = HashMap::new();
    let mut mats: HashMap<u32, Handle<StandardMaterial>> = HashMap::new();
    let mut boards: HashMap<&'static str, Handle<StandardMaterial>> = HashMap::new();
    let back = materials.add(StandardMaterial { base_color: rgb(0x3a2c22), perceptual_roughness: 0.95, ..default() });
    let fine = map.as_ref().and_then(|m| FineIds::resolve(&m.materials).ok());
    let fine = fine.as_ref();
    for (i, p) in land.props.iter().enumerate() {
        let at = Vec3::new(p.at[0] as f32, p.at[1] as f32, p.at[2] as f32);
        let tf = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(drawn_yaw(p)));
        let tag = PropPart { anchor: p.anchor };
        // an obstacle: hit and destroyed whole
        let obstacle = content.as_ref().and_then(|c| obstacle_for(c, p, i, drawn_yaw(p)));
        // a structure of the Horde's: no mesh here, its model by hand drawn by horde_structures_view.rs
        if let Some(piece) = super::horde_structures_view::HordePiece::of(p.kind) {
            let mut e = commands.spawn((tf, Visibility::default(), tag, piece));
            if let Some((h, o)) = obstacle {
                e.insert((h, o));
            }
            continue;
        }
        if let Some(s) = p.sign {
            let (w, h) = (s.w as f32, s.h as f32);
            let board = boards
                .entry(s.tex)
                .or_insert_with(|| {
                    let (iw, ih, data) = sign_pixels(s.tex);
                    let img = Image::new(
                        Extent3d { width: iw as u32, height: ih as u32, depth_or_array_layers: 1 },
                        TextureDimension::D2,
                        data,
                        TextureFormat::Rgba8UnormSrgb,
                        RenderAssetUsages::RENDER_WORLD,
                    );
                    materials.add(StandardMaterial { base_color_texture: Some(images.add(img)), perceptual_roughness: 0.9, ..default() })
                })
                .clone();
            let face = meshes.add(Rectangle::new(w, h));
            let slab = meshes.add(Cuboid::new(w + 0.14, h + 0.14, 0.08));
            let mut e = commands.spawn((tf, Visibility::default(), tag));
            if let Some((h, o)) = obstacle.clone() {
                e.insert((h, o));
            }
            e.with_children(|c| {
                c.spawn((Mesh3d(slab), MeshMaterial3d(back.clone())));
                c.spawn((Mesh3d(face.clone()), MeshMaterial3d(board.clone()), Transform::from_xyz(0.0, 0.0, 0.05)));
                c.spawn((
                    Mesh3d(face),
                    MeshMaterial3d(board),
                    Transform::from_xyz(0.0, 0.0, -0.05).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
                ));
            });
            continue;
        }
        let mesh = models.entry((p.kind, p.variant)).or_insert_with(|| meshes.add(model(p.kind, p.variant))).clone();
        // its colour: its own (a barrel's, a dumpster's paint), else its material's (a wreck's body, rust, hay)
        let of_fm = (p.fm != 0).then(|| fine.map(|f| map.as_ref().and_then(|m| m.materials.get(f.0[p.fm as usize])).map(|d| d.color))).flatten().flatten();
        let col = p.col.or(of_fm).unwrap_or(0xffffff);
        let glow = glows(p.kind);
        let mat = mats
            .entry(if glow { col | 0x0100_0000 } else { col })
            .or_insert_with(|| materials.add(StandardMaterial { base_color: rgb(col), perceptual_roughness: 0.9, unlit: glow, ..default() }))
            .clone();
        let mut e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), tf, tag));
        if let Some((h, o)) = obstacle {
            e.insert((h, o));
        }
        if p.kind == PropKind::Fire {
            e.insert(FireDrum);
        }
        if p.kind == PropKind::Barrier {
            e.insert(BarrierPole);
        }
    }
}

/// The props set down while the stage is played (the Horde engineers' barrier, design/ia-generale.md §2.9, step
/// G2b): each made as [`spawn_props`] makes the map's, its obstacle's id after the map's props.
pub fn spawn_late_props(
    mut commands: Commands,
    land: Option<Res<MapLand>>,
    content: Option<Res<Content>>,
    late: Option<ResMut<crate::horde::sapper::LateProps>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(land), Some(mut late)) = (land, late) else { return };
    if late.props.is_empty() {
        return;
    }
    for p in std::mem::take(&mut late.props) {
        let i = land.props.len() + late.made;
        late.made += 1;
        let at = Vec3::new(p.at[0] as f32, p.at[1] as f32, p.at[2] as f32);
        let tf = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(drawn_yaw(&p)));
        let col = p.col.unwrap_or(0xffffff);
        let mat = materials.add(StandardMaterial { base_color: rgb(col), perceptual_roughness: 0.9, ..default() });
        let mut e = commands.spawn((Mesh3d(meshes.add(model(p.kind, p.variant))), MeshMaterial3d(mat), tf, PropPart { anchor: p.anchor }));
        if let Some((h, o)) = content.as_ref().and_then(|c| obstacle_for(c, &p, i, drawn_yaw(&p))) {
            e.insert((h, o));
        }
    }
}

/// A destroyed obstacle that leaves a wreck (js: none; the director's rule): blackened and sunk to two thirds, once
/// its cell is seen (until then the memory keeps it whole).
fn burn_wrecks(
    mut dead: MessageReader<Destroyed>,
    mut waiting: Local<Vec<u32>>,
    view: Option<Res<FogView>>,
    mut materials: ResMut<Assets<FogMat>>,
    mut q: Query<(&Hittable, &Obstacle, &mut Transform, &mut MeshMaterial3d<FogMat>)>,
) {
    waiting.extend(dead.read().filter(|d| d.id >= PROP_BASE).map(|d| d.id));
    if waiting.is_empty() {
        return;
    }
    let mut done = Vec::new();
    for (h, o, mut tf, mut mat) in &mut q {
        if !waiting.contains(&h.id) {
            continue;
        }
        if o.def.dies != Dies::Wreck {
            done.push(h.id);
            continue;
        }
        if view.as_ref().is_some_and(|v| v.at(o.at.xz()) != SEEN) {
            continue;
        }
        done.push(h.id);
        let Some(old) = materials.get(&mat.0).cloned() else { continue };
        let was = old.base.base_color.to_linear();
        let burnt = Color::LinearRgba(LinearRgba::rgb(was.red * 0.12 + 0.01, was.green * 0.1 + 0.008, was.blue * 0.09 + 0.006));
        mat.0 = materials.add(FogMat { base: StandardMaterial { base_color: burnt, perceptual_roughness: 1.0, ..default() }, extension: old.extension });
        tf.scale.y = 0.66;
    }
    // what is gone or burnt waits no more
    let alive: Vec<u32> = q.iter().map(|(h, ..)| h.id).collect();
    waiting.retain(|id| !done.contains(id) && alive.contains(id));
}

/// One drawn wire: the support cells that hold it, metres.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct WirePart {
    /// The cells, metres.
    pub held: [[f64; 3]; 2],
}

/// A wire's line: ten pieces from end to end, `4 sag span t (1 - t)` under the straight line (js `wiresView`).
pub fn wire_points(w: &Wire) -> Vec<[f32; 3]> {
    const SEG: usize = 10;
    let (a, b) = (w.a.p, w.b.p);
    let s = w.sag * (b[0] - a[0]).hypot(b[2] - a[2]);
    let at = |t: f64| [(a[0] + (b[0] - a[0]) * t) as f32, (a[1] + (b[1] - a[1]) * t - 4.0 * s * t * (1.0 - t)) as f32, (a[2] + (b[2] - a[2]) * t) as f32];
    (0..SEG).flat_map(|k| [at(k as f64 / SEG as f64), at((k + 1) as f64 / SEG as f64)]).collect()
}

/// Startup, after the map: a line a wire, in the JS's near-black, unlit.
pub fn spawn_wires(mut commands: Commands, land: Option<Res<MapLand>>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(land) = land else { return };
    if land.wires.is_empty() {
        return;
    }
    let mat = materials.add(StandardMaterial { base_color: rgb(0x1c1915), unlit: true, ..default() });
    for w in &land.wires {
        let line = Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, wire_points(w));
        commands.spawn((Mesh3d(meshes.add(line)), MeshMaterial3d(mat.clone()), Transform::default(), WirePart { held: [w.a.at, w.b.at] }));
    }
}

/// Whether the fine voxel at `p` (metres) is solid (js `structSolidAt`).
pub fn solid_at(map: &VoxelMap, p: [f64; 3]) -> bool {
    let v = f64::from(map.voxel_m);
    map.world.get((p[0] / v).floor() as i32, (p[1] / v).floor() as i32, (p[2] / v).floor() as i32).0 != 0
}

/// Whether anything is left of the 1 m voxel at `a` (metres): any of its fine voxels not air. One under the world
/// (a prop with no voxel of its own) always stands.
pub fn anchor_stands(map: &VoxelMap, a: [i32; 3]) -> bool {
    if a[1] < 0 {
        return true;
    }
    let f = (1.0 / map.voxel_m).round() as i32;
    (0..f).any(|y| (0..f).any(|z| (0..f).any(|x| map.world.get(a[0] * f + x, a[1] * f + y, a[2] * f + z).0 != 0)))
}

/// An obstacle's hit points and data, to change.
type ObstacleMut<'a> = (&'a mut Hittable, &'a mut Obstacle);

/// Every 0.4 s: a prop whose voxel was blown away goes, and a wire whose support was (js `updatePropsView`).
fn drop_props(
    mut commands: Commands,
    map: Option<Res<VoxelMap>>,
    time: Res<Time>,
    mut next: Local<f32>,
    mut props: Query<(Entity, &PropPart, Option<ObstacleMut>)>,
    mut dead: MessageWriter<Destroyed>,
    wires: Query<(Entity, &WirePart)>,
    view: Option<Res<FogView>>,
) {
    // a drawn prop or wire goes only where its cell is seen: the memory keeps it (design/fog-of-war.md)
    let seen = |p: [f64; 3]| view.as_ref().is_none_or(|v| v.at(Vec2::new(p[0] as f32, p[2] as f32)) == SEEN);
    let Some(map) = map else { return };
    if time.elapsed_secs() < *next {
        return;
    }
    *next = time.elapsed_secs() + 0.4;
    for (e, p, ob) in &mut props {
        if anchor_stands(&map, p.anchor) {
            continue;
        }
        // an obstacle falls as destroyed (its stamp off the grid), and leaves no wreck in the air
        match ob {
            Some((mut h, mut o)) => {
                if h.alive() {
                    o.def.dies = Dies::Debris;
                    end_now(&mut h, o.at, time.elapsed_secs(), &mut dead);
                }
            }
            None => {
                if seen([f64::from(p.anchor[0]) + 0.5, 0.0, f64::from(p.anchor[2]) + 0.5]) {
                    commands.entity(e).despawn();
                }
            }
        }
    }    // a support shot away: its wires go
    for (e, w) in &wires {
        if !w.held.iter().all(|&h| solid_at(&map, h)) && w.held.iter().any(|&h| seen(h)) {
            commands.entity(e).despawn();
        }
    }
}
