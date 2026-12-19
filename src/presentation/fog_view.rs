//! The fog of war painted on the world itself (design/fog-of-war.md; the director, 2026-12-06: the old sheet over the
//! map was "molto brutta a vedersi e difficile da leggere"). Each 1 m cell of the fog ([`Fog`]) is in one of three
//! states, kept in [`FogView`] and in a texture of one texel a cell that the voxels' shader and the map's meshes read
//! nearest, so every edge steps along the grid:
//!
//! - **seen** now: full colour;
//! - **memory**, seen before and watched by nobody now: the same voxels and props desaturated, darker and a little cold
//!   (`sight.fog_mem_*`), and as they were when last seen: the voxels changed there wait to be drawn
//!   ([`HeldCells`], used by voxel_render.rs), a prop destroyed there stays drawn as a ghost ([`FogGhost`]), a wreck
//!   burns and a tree falls only when the cell is seen again. The Horde's units are not drawn there (the fog's own
//!   rule, systems/fog.rs);
//! - **never** seen: solid black (`sight.fog_unknown`), nothing of what stands there drawn, up to the stepped edge.
//!
//! The map's meshes (props, trees, grass and stones, wires) take a [`FogMat`] in place of their `StandardMaterial`:
//! the same material, with the fog's look applied after Bevy's lighting.

use std::collections::{HashMap, HashSet};

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat},
    shader::ShaderRef,
};

use crate::{
    content::data::Content,
    systems::{
        fog::{CELL_M, Fog},
        hittable::{Destroyed, HitSet, Hittable},
    },
};

/// A cell nobody has seen.
pub const NEVER: u8 = 0;
/// A cell seen before, watched by nobody now.
pub const MEMORY: u8 = 1;
/// A cell seen now.
pub const SEEN: u8 = 2;
/// The texture's byte for each state (R8 unorm: 0, one half, one).
const TEXEL: [u8; 3] = [0, 128, 255];

/// The map meshes' shader.
const FOG_MESH_SHADER: &str = "embedded://rustline/shaders/spatial_map_fog.wesl";

/// The fog's look (`rules/sight.toml`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogLook {
    /// How black the never seen ground is (1: solid).
    pub unknown: f32,
    /// Memory: the colour × this.
    pub dim: f32,
    /// Memory: this share of the colour goes to its grey.
    pub desat: f32,
    /// Memory: how cold (red × 1 − this, green × 1 − 0.4 this, blue as it is).
    pub cool: f32,
    /// The light line one voxel wide on the seen side of the edge with memory: how much it lightens (0: none).
    pub edge: f32,
}

impl FogLook {
    /// The look from the data, the shipped values where a rule is missing.
    pub fn from_content(c: Option<&Content>) -> Self {
        let rule = |k: &str, d: f32| {
            c.and_then(|c| c.rule("sight", k)).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).map_or(d, |v| v as f32)
        };
        Self { unknown: rule("fog_unknown", 1.0), dim: rule("fog_mem_dim", 0.55), desat: rule("fog_mem_desat", 0.7), cool: rule("fog_mem_cool", 0.12), edge: rule("fog_edge", 0.35) }
    }

    /// The memory's tint, a multiplier per channel.
    pub fn tint(&self) -> Vec3 {
        Vec3::new(1.0 - self.cool, 1.0 - 0.4 * self.cool, 1.0)
    }

    /// A colour in memory: towards its grey by `desat`, × `dim`, × the cold tint.
    ///
    /// ```
    /// use bevy::math::Vec3;
    /// use rustline::presentation::fog_view::FogLook;
    /// let l = FogLook { unknown: 1.0, dim: 0.5, desat: 1.0, cool: 0.0, edge: 0.0 };
    /// let c = l.remembered(Vec3::new(1.0, 0.0, 0.0));
    /// assert!((c.x - c.y).abs() < 1e-6 && c.x < 0.5);
    /// ```
    pub fn remembered(&self, c: Vec3) -> Vec3 {
        let grey = Vec3::splat(c.dot(Vec3::new(0.299, 0.587, 0.114)));
        c.lerp(grey, self.desat) * self.dim * self.tint()
    }

    /// The shaders' block: cell metres, dim, desat, unknown (x, y, z, w); the tint (rgb) and the edge (w).
    pub fn params(&self) -> FogParams {
        FogParams { a: Vec4::new(CELL_M, self.dim, self.desat, self.unknown), tint: self.tint().extend(self.edge), mesh: Vec4::ZERO }
    }
}

/// The fog block the voxels' shader and the meshes' shader read (same order as theirs).
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq, Reflect)]
pub struct FogParams {
    /// Cell metres (x), memory dim (y), memory desaturation (z), how black the never seen (w).
    pub a: Vec4,
    /// Memory tint (rgb), the edge line (w).
    pub tint: Vec4,
    /// The meshes' own (the voxels take only `a` and `tint`): 1 where the mesh lies on the ground and takes no outline
    /// in the pixel filter's blocks, the grass and the stones (x; spatial_map_fog.wesl writes it in the colour's
    /// alpha, post_fx_pixel_units.wesl reads it).
    pub mesh: Vec4,
}

/// The state of each fog cell as drawn, and its texture.
#[derive(Resource, Clone, Debug)]
pub struct FogView {
    /// Cells a side.
    pub g: usize,
    /// [`NEVER`], [`MEMORY`] or [`SEEN`] by cell.
    pub state: Vec<u8>,
    /// One texel a cell, R8 unorm, nearest.
    pub image: Handle<Image>,
    /// The fog's look last drawn; `None` before the first.
    looks: Option<u32>,
    /// Changed this frame (the held voxels and the ghosts look again).
    pub fresh: bool,
}

impl FogView {
    /// A view over a map `side_m` metres a side, all never seen, and its texture.
    pub fn new(side_m: f32, images: &mut Assets<Image>) -> Self {
        let g = (side_m.ceil().max(1.0) / CELL_M).ceil() as usize;
        let mut img = Image::new_fill(
            Extent3d { width: g as u32, height: g as u32, depth_or_array_layers: 1 },
            TextureDimension::D2,
            &[TEXEL[NEVER as usize]],
            TextureFormat::R8Unorm,
            RenderAssetUsages::default(),
        );
        img.sampler = ImageSampler::nearest();
        Self { g, state: vec![NEVER; g * g], image: images.add(img), looks: None, fresh: true }
    }

    /// The state of the cell under `p` (metres); outside the map, never seen.
    pub fn at(&self, p: Vec2) -> u8 {
        let (x, z) = ((p.x / CELL_M).floor(), (p.y / CELL_M).floor());
        if x < 0.0 || z < 0.0 || x as usize >= self.g || z as usize >= self.g {
            return NEVER;
        }
        self.state[x as usize + self.g * z as usize]
    }

    /// Whether any cell of the rectangle from `lo` to `hi` (metres) is seen now.
    pub fn any_seen(&self, lo: Vec2, hi: Vec2) -> bool {
        let g = self.g as i64;
        let (x0, z0) = (((lo.x / CELL_M).floor() as i64).clamp(0, g - 1), ((lo.y / CELL_M).floor() as i64).clamp(0, g - 1));
        let (x1, z1) = (((hi.x / CELL_M).ceil() as i64 - 1).clamp(0, g - 1), ((hi.y / CELL_M).ceil() as i64 - 1).clamp(0, g - 1));
        (z0..=z1).any(|z| (x0..=x1).any(|x| self.state[(x + g * z) as usize] == SEEN))
    }
}

/// The drawn states from the fog's last look: seen where an eye saw it, or where 6 of its 8 neighbours were seen (no
/// pinholes of memory inside what is seen, where two rays passed either side of a cell); memory where it was ever
/// explored; never elsewhere.
///
/// ```
/// use rustline::presentation::fog_view::{MEMORY, NEVER, SEEN, view_states};
/// let g = 3;
/// let mut vis = vec![1u8; 9];
/// vis[4] = 0;
/// let exp = vec![1u8; 9];
/// assert_eq!(view_states(&vis, &exp, g)[4], SEEN, "a pinhole is filled");
/// assert_eq!(view_states(&[0; 9], &exp, g)[0], MEMORY);
/// assert_eq!(view_states(&[0; 9], &[0; 9], g)[0], NEVER);
/// ```
pub fn view_states(vis_t: &[u8], exp_t: &[u8], g: usize) -> Vec<u8> {
    let mut s: Vec<u8> = (0..g * g).map(|i| if vis_t[i] == 1 { SEEN } else if exp_t[i] == 1 { MEMORY } else { NEVER }).collect();
    for z in 1..g.saturating_sub(1) {
        for x in 1..g - 1 {
            let i = x + g * z;
            if vis_t[i] == 1 {
                continue;
            }
            let k = [i - 1, i + 1, i - g, i + g, i - g - 1, i - g + 1, i + g - 1, i + g + 1].iter().filter(|&&j| vis_t[j] == 1).count();
            if k >= 6 {
                s[i] = SEEN;
            }
        }
    }
    s
}

/// A building is drawn by its walls (C2, production/piano-correzioni-collaudo.md): the fog's rays stop on its walls,
/// so the cells inside it (its roof from above) are never reached; each inside cell takes the state of the nearest
/// of the four wall cells straight across from it (the best of those as near), so a facade seen shows the roof's
/// half behind it, not the whole building from one corner. `boxes` are the buildings' footprints, metres.
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::presentation::fog_view::{MEMORY, NEVER, SEEN, whole_buildings};
/// // a 6 x 6 building on an 8 x 8 grid, its south wall (row 1) seen
/// let mut s = vec![NEVER; 64];
/// for x in 1..7 {
///     s[x + 8] = SEEN;
/// }
/// whole_buildings(&mut s, 8, &[[Vec2::new(1.0, 1.0), Vec2::new(7.0, 7.0)]]);
/// assert_eq!(s[3 + 8 * 2], SEEN, "the roof just behind the seen wall");
/// assert_eq!(s[3 + 8 * 5], NEVER, "the far half of the roof stays dark");
/// assert_eq!(s[0], NEVER, "outside it, as it was");
/// let _ = MEMORY;
/// ```
pub fn whole_buildings(s: &mut [u8], g: usize, boxes: &[[Vec2; 2]]) {
    for [lo, hi] in boxes {
        let (x0, z0) = ((lo.x / CELL_M).floor().max(0.0) as usize, (lo.y / CELL_M).floor().max(0.0) as usize);
        let (x1, z1) = (((hi.x / CELL_M).ceil() as usize).min(g), ((hi.y / CELL_M).ceil() as usize).min(g));
        if x1 <= x0 + 2 || z1 <= z0 + 2 {
            continue;
        }
        let edge = s.to_vec();
        for z in z0 + 1..z1 - 1 {
            for x in x0 + 1..x1 - 1 {
                let near = [(x - x0, x0 + g * z), (x1 - 1 - x, x1 - 1 + g * z), (z - z0, x + g * z0), (z1 - 1 - z, x + g * (z1 - 1))];
                let d = near.iter().map(|n| n.0).min().unwrap_or(0);
                let best = near.iter().filter(|n| n.0 == d).map(|n| edge[n.1]).max().unwrap_or(NEVER);
                s[x + g * z] = s[x + g * z].max(best);
            }
        }
    }
}

/// Each frame: the states and the texture again after each look of the fog; with no fog, all seen.
fn update_fog_view(fog: Option<Res<Fog>>, view: Option<ResMut<FogView>>, map: Option<Res<crate::world::VoxelMap>>, mut images: ResMut<Assets<Image>>) {
    let Some(mut view) = view else { return };
    view.fresh = false;
    let state = match fog.as_deref() {
        Some(f) if f.g == view.g => {
            if view.looks == Some(f.looks) {
                return;
            }
            view.looks = Some(f.looks);
            let mut s = view_states(&f.vis_t, &f.exp_t, f.g);
            if let Some(m) = map.as_deref() {
                let vm = m.voxel_m;
                let boxes: Vec<[Vec2; 2]> = m.zones.iter().map(|z| [Vec2::new(z.lo[0] as f32, z.lo[2] as f32) * vm, Vec2::new(z.hi[0] as f32, z.hi[2] as f32) * vm]).collect();
                whole_buildings(&mut s, f.g, &boxes);
            }
            s
        }
        _ => {
            if view.looks == Some(u32::MAX) {
                return;
            }
            view.looks = Some(u32::MAX);
            vec![SEEN; view.g * view.g]
        }
    };
    if state == view.state {
        return;
    }
    view.state = state;
    view.fresh = true;
    if let Some(mut img) = images.get_mut(&view.image)
        && let Some(d) = img.data.as_mut()
    {
        for (t, s) in d.iter_mut().zip(&view.state) {
            *t = TEXEL[*s as usize];
        }
    }
}

/// The voxels' grid cells changed where nobody looks: drawn as they were until a cell of their footprint is seen
/// (design/fog-of-war.md). The renderer asks [`HeldCells::sift`] which of the cells just changed go up now, and
/// [`HeldCells::release`] which of those held may go up.
#[derive(Resource, Clone, Debug, Default)]
pub struct HeldCells {
    /// The grid indices held back.
    pub cells: HashSet<u32>,
}

impl HeldCells {
    /// Of the cells just changed, those that go up now (`in_view` true for them); the others are held.
    pub fn sift(&mut self, changed: Vec<u32>, in_view: impl Fn(u32) -> bool) -> Vec<u32> {
        let mut now = Vec::with_capacity(changed.len());
        for c in changed {
            if in_view(c) {
                self.cells.remove(&c);
                now.push(c);
            } else {
                self.cells.insert(c);
            }
        }
        now
    }

    /// The held cells now in view, taken out to go up.
    pub fn release(&mut self, in_view: impl Fn(u32) -> bool) -> Vec<u32> {
        let out: Vec<u32> = self.cells.iter().copied().filter(|&c| in_view(c)).collect();
        for c in &out {
            self.cells.remove(c);
        }
        out
    }
}

/// The fog's extension of the map meshes' material: the fog texture and its look.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct FogExt {
    /// One texel a fog cell (NEVER 0, MEMORY one half, SEEN one).
    #[texture(100, sample_type = "float", filterable = false)]
    pub fog: Handle<Image>,
    /// The look.
    #[uniform(101)]
    pub look: FogParams,
}

impl MaterialExtension for FogExt {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(FOG_MESH_SHADER.into())
    }
}

/// A map mesh's material under the fog.
pub type FogMat = ExtendedMaterial<StandardMaterial, FogExt>;

/// The map's meshes that the fog paints (besides the props' [`super::props_view::PropPart`], the trees'
/// [`super::trees_view::TreePart`] and the wires' [`super::props_view::WirePart`]): the grass and the stones.
#[derive(Component, Clone, Copy, Debug)]
pub struct DecorPart;

/// Each map mesh gets the fog's material in place of its own, one for each material it had.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn paint_map_meshes(
    mut commands: Commands,
    view: Option<Res<FogView>>,
    content: Option<Res<Content>>,
    std: Res<Assets<StandardMaterial>>,
    mut fogmats: ResMut<Assets<FogMat>>,
    mut made: Local<HashMap<AssetId<StandardMaterial>, Handle<FogMat>>>,
    mut wait: Local<HashSet<Entity>>,
    meshes: Query<(Entity, Ref<MeshMaterial3d<StandardMaterial>>)>,
    parents: Query<&ChildOf>,
    marked: Query<(), Or<(With<super::props_view::PropPart>, With<super::trees_view::TreePart>, With<super::props_view::WirePart>, With<DecorPart>)>>,
    decor: Query<(), With<DecorPart>>,
) {
    let Some(view) = view else { return };
    if view.is_added() {
        made.clear();
    }
    let look = FogLook::from_content(content.as_deref()).params();
    let all = view.is_added();
    for (e, m) in &meshes {
        // a mesh looked at once, when it gets its material (or the view is new)
        if !(all || m.is_added() || wait.remove(&e)) || !std::iter::once(e).chain(parents.iter_ancestors(e)).any(|a| marked.contains(a)) {
            continue;
        }
        let id = m.0.id();
        let h = match made.get(&id) {
            Some(h) => h.clone(),
            None => {
                let Some(base) = std.get(id) else {
                    wait.insert(e); // its material not loaded yet: again next frame
                    continue;
                };
                // the grass and the stones lie on the ground: no outline round them in the pixel filter's blocks
                let look = FogParams { mesh: Vec4::new(f32::from(u8::from(decor.contains(e))), 0.0, 0.0, 0.0), ..look };
                let h = fogmats.add(FogMat { base: base.clone(), extension: FogExt { fog: view.image.clone(), look } });
                made.insert(id, h.clone());
                h
            }
        };
        commands.entity(e).try_remove::<MeshMaterial3d<StandardMaterial>>().try_insert(MeshMaterial3d(h));
    }
}

/// A destroyed prop still drawn where nobody saw it go: its cell, metres; it goes when the cell is seen.
#[derive(Component, Clone, Copy, Debug)]
pub struct FogGhost(pub Vec2);

/// A prop destroyed where nobody looks leaves a ghost of its meshes, so the memory keeps it whole until its cell is
/// seen (before the obstacles' own system takes the prop away).
#[allow(clippy::type_complexity)]
fn ghost_destroyed(
    mut commands: Commands,
    view: Option<Res<FogView>>,
    mut dead: MessageReader<Destroyed>,
    props: Query<(Entity, &Hittable, &GlobalTransform, Option<&crate::systems::obstacles::Obstacle>), With<super::props_view::PropPart>>,
    children: Query<&Children>,
    parts: Query<(&Mesh3d, &MeshMaterial3d<FogMat>, &GlobalTransform)>,
) {
    let ids: Vec<u32> = dead.read().map(|d| d.id).collect();
    let Some(view) = view else { return };
    if ids.is_empty() {
        return;
    }
    for (e, h, gt, o) in &props {
        let at = gt.translation().xz();
        // a wreck stays as it is, burnt only once seen (props_view.rs burn_wrecks)
        let stays = o.is_some_and(|o| o.def.dies == crate::systems::obstacles::Dies::Wreck);
        if stays || !ids.contains(&h.id) || view.at(at) == SEEN {
            continue;
        }
        for p in std::iter::once(e).chain(children.iter_descendants(e)) {
            if let Ok((m, mat, pgt)) = parts.get(p) {
                commands.spawn((Mesh3d(m.0.clone()), MeshMaterial3d(mat.0.clone()), pgt.compute_transform(), FogGhost(at)));
            }
        }
    }
}

/// The ghosts whose cell is seen again go.
fn clear_ghosts(mut commands: Commands, view: Option<Res<FogView>>, ghosts: Query<(Entity, &FogGhost)>) {
    let Some(view) = view else { return };
    if !view.fresh {
        return;
    }
    for (e, g) in &ghosts {
        if view.at(g.0) == SEEN {
            commands.entity(e).try_despawn();
        }
    }
}

/// The fog's proof (`RUSTLINE_FOG_SHOT` with `--shot`, the evidence of production/qa/evidence/nebbia-*.png): where the
/// camera looks, set once the fog has looked.
#[derive(Resource, Default)]
pub struct FogShot {
    /// The camera's focus, metres.
    pub focus: Option<Vec2>,
    stage: u8,
}

/// The fog's proof: `vista` the edge of what the tank sees, `ricordo` the edge of what it remembers, `crollo` a
/// building in memory emptied of its voxels, still drawn whole, `crollo-visto` the same with the tank then set 14 m
/// from it, so it is seen and drawn as it is. Once the fog has looked: a ring 40 m past the tank's
/// sight marked explored (memory between the sight and the ring, never seen beyond), then the focus.
pub fn fog_shot(
    mut shot: ResMut<FogShot>,
    fog: Option<ResMut<Fog>>,
    view: Option<Res<FogView>>,
    mut map: Option<ResMut<crate::world::VoxelMap>>,
    mut tanks: Query<(&mut crate::systems::tank::Tank, &mut crate::systems::TankPrev)>,
) {
    let Ok(which) = std::env::var("RUSTLINE_FOG_SHOT") else { return };
    let (Some(mut fog), Some(view), Ok((mut t, mut prev))) = (fog, view, tanks.single_mut()) else { return };
    if !view.state.contains(&SEEN) {
        return;
    }
    // towards the map's middle, so the ring stays on the map
    let d = (Vec2::splat(fog.side_m / 2.0) - t.pos).normalize_or(Vec2::new(t.heading.sin(), t.heading.cos()));
    let mut b = 0.0;
    while b < 400.0 && view.at(t.pos + d * b) == SEEN {
        b += 0.5;
    }
    // 40 m past the farthest cell seen
    let far = (0..view.g * view.g)
        .filter(|&i| view.state[i] == SEEN)
        .map(|i| (Vec2::new((i % view.g) as f32 + 0.5, (i / view.g) as f32 + 0.5) * CELL_M).distance(t.pos))
        .fold(b, f32::max);
    let ring = far + 40.0;
    if shot.stage == 0 {
        shot.stage = 1;
        let g = fog.g;
        for z in 0..g {
            for x in 0..g {
                let c = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * CELL_M;
                if c.distance(t.pos) < ring {
                    fog.exp_t[x + g * z] = 1;
                }
            }
        }
        fog.wait_s = 0.0;
        return;
    }
    match which.as_str() {
        "vista" => shot.focus = Some(t.pos + d * b),
        "ricordo" => shot.focus = Some(t.pos + d * ring),
        "crollo" | "crollo-visto" if shot.stage == 1 => {
            let Some(map) = map.as_deref_mut() else { return };
            let vm = map.voxel_m;
            let pick = map
                .zones
                .iter()
                .filter(|z| !z.slabs.is_empty())
                .map(|z| (z, Vec2::new(z.lo[0] as f32, z.lo[2] as f32) * vm, Vec2::new(z.hi[0] as f32, z.hi[2] as f32) * vm))
                .filter(|(_, lo, hi)| {
                    let r = ((*lo + *hi) / 2.0).distance(t.pos);
                    r < ring - 6.0 && !view.any_seen(*lo - 2.0, *hi + 2.0)
                })
                // the tallest, then the nearest
                .min_by(|a, b| b.0.slabs.len().cmp(&a.0.slabs.len()).then(((a.1 + a.2) / 2.0).distance(t.pos).total_cmp(&((b.1 + b.2) / 2.0).distance(t.pos))))
                .map(|(z, lo, hi)| (z.lo, z.hi, z.base, (lo + hi) / 2.0, z.name.clone()));
            let Some((lo, hi, base, c, name)) = pick else {
                if shot.focus.is_none() {
                    let near: Vec<String> = map.zones.iter().map(|z| format!("{} {:.0} m {}", z.name, (Vec2::new((z.lo[0] + z.hi[0]) as f32, (z.lo[2] + z.hi[2]) as f32) * vm / 2.0).distance(t.pos), z.slabs.len())).collect();
                    info!("fog shot: no building between {b} and {ring} m: {near:?}");
                    shot.focus = Some(t.pos);
                }
                return;
            };
            let _ = map.world.fill_box([lo[0], base, lo[2]], hi, 0);
            info!("fog shot: {name} emptied out of view at {c}");
            shot.focus = Some(c);
            shot.stage = 2;
        }
        // the control: the tank driven up to the emptied building, seen now, drawn as it is
        "crollo-visto" if (2..120).contains(&shot.stage) => {
            shot.stage += 1;
            if shot.stage == 120
                && let Some(c) = shot.focus
            {
                let to = (c - t.pos).normalize_or_zero();
                t.pos = c - to * 14.0;
                t.speed = 0.0;
                prev.0 = t.clone();
            }
        }
        _ => {}
    }
}

/// The fog's proof, the view: the camera at the game's distance on the focus.
pub fn fog_shot_view(shot: Res<FogShot>, cfg: Res<crate::config::GameConfig>, map: Option<Res<crate::world::VoxelMap>>, mut cams: Query<&mut super::camera::RtsCamera>) {
    let (Some(f), Some(map)) = (shot.focus, map) else { return };
    for mut c in &mut cams {
        c.dist = cfg.camera.start_dist_m;
        c.focus = f;
        c.focus_y = map.height_at(f.x, f.y);
    }
}

/// The fog painted on the world.
pub struct FogViewPlugin;

impl Plugin for FogViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<FogMat>::default())
            .init_resource::<HeldCells>()
            .init_resource::<FogShot>()
            .add_systems(Update, fog_shot.after(update_fog_view))
            .add_systems(Update, fog_shot_view.before(super::camera::rts_apply).after(super::camera::follow_tank))
            .add_systems(Update, (update_fog_view, clear_ghosts, paint_map_meshes).chain())
            .add_systems(Update, ghost_destroyed.after(HitSet::Take).before(crate::systems::obstacles::obstacles_destroyed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_in_memory_keeps_its_old_look_until_it_is_seen_again() {
        // cell 7 changes while nobody looks at it: it is held, and only goes up once it is seen
        let mut held = HeldCells::default();
        let mut seen: HashSet<u32> = [1, 2, 3].into_iter().collect();
        let up = held.sift(vec![2, 7], |c| seen.contains(&c));
        assert_eq!(up, vec![2], "the seen cell goes up at once");
        assert!(held.cells.contains(&7));
        assert!(held.release(|c| seen.contains(&c)).is_empty(), "still in memory: still drawn as it was");
        // changed again while held: still held, once
        assert!(held.sift(vec![7], |c| seen.contains(&c)).is_empty());
        seen.insert(7);
        assert_eq!(held.release(|c| seen.contains(&c)), vec![7], "seen again: drawn as it is now");
        assert!(held.cells.is_empty());
    }

    #[test]
    fn the_view_steps_along_the_cells_and_reads_outside_as_never() {
        let mut images = Assets::<Image>::default();
        let mut v = FogView::new(4.0, &mut images);
        v.state[1 + 4] = SEEN;
        assert_eq!(v.at(Vec2::new(1.5, 1.5)), SEEN);
        assert_eq!(v.at(Vec2::new(2.01, 1.5)), NEVER, "the next cell, a metre on");
        assert_eq!(v.at(Vec2::new(-1.0, 1.0)), NEVER);
        assert!(v.any_seen(Vec2::new(0.0, 0.0), Vec2::new(2.0, 2.0)));
        assert!(!v.any_seen(Vec2::new(2.0, 2.0), Vec2::new(4.0, 4.0)));
    }

    #[test]
    fn memory_is_grey_dark_and_cold() {
        let l = FogLook { unknown: 1.0, dim: 0.55, desat: 0.7, cool: 0.12, edge: 0.0 };
        let c = l.remembered(Vec3::new(0.8, 0.6, 0.3));
        assert!(c.x < 0.8 * 0.6, "darker");
        assert!(c.z / c.x > 0.3 / 0.8, "greyer and colder than it was");
    }
}
