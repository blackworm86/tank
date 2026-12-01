// PROTOTYPE - NOT FOR PRODUCTION
// Rustline Commander voxel spike. Three modes, chosen by spike.toml [run] mode:
// - "window" (S0): a window that shows frame time and records one measurement row;
// - "worldgen" (S2.1): builds the test map in memory, saves its top view and one measurement row;
// - "voxel" (S2.2-S2.3): builds the map, uploads it to the GPU and draws it with the voxel pass, with the RTS
//   camera, sun shadows, water and a Bevy cube half buried in the ground. With [[view]]s in spike.toml it measures
//   each view in turn (frame time, GPU time of the pass, VRAM) and exits; without, the camera is free.
// - "mesh" (S2.5): builds the map and measures the greedy-mesh fallback on the CPU (quads, remesh ms), no window.
// From S3.1 the voxel mode keeps the world: a left click fires a cannon shell (HE sphere) where the cursor points, and
// [shots] fires a scripted series from a fixed view, times the change and the GPU upload, and saves the crater.

mod camera;
mod damage;
mod materials;
mod mesher;
mod render;
mod voxel;
mod worldgen;

use std::{fs, io::Write as _, path::PathBuf, time::{Duration, Instant}};

use bevy::{
    camera::{Projection, PerspectiveProjection},
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    light::{NotShadowCaster, NotShadowReceiver},
    pbr::MaterialPlugin,
    prelude::*,
    render::{diagnostic::RenderDiagnosticsPlugin, view::Msaa},
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{PresentMode, WindowResolution},
};
use serde::Deserialize;

/// All tunable values of the spike, read from spike.toml (never hardcoded).
#[derive(Resource, Deserialize, Clone, Debug)]
struct SpikeConfig {
    run: RunCfg,
    window: WindowCfg,
    overlay: OverlayCfg,
    measure: MeasureCfg,
    world: voxel::WorldCfg,
    map: worldgen::MapCfg,
    render: render::RenderCfg,
    camera: camera::CameraCfg,
    scene: SceneCfg,
    /// Views measured in turn (voxel mode); none = free camera.
    #[serde(default)]
    view: Vec<camera::ViewCfg>,
    /// The measured flight of S2.4; when enabled it replaces the views.
    #[serde(default)]
    flight: Option<camera::FlightCfg>,
    /// The greedy-mesh measurement of S2.5 (mode "mesh").
    #[serde(default)]
    mesh: Option<mesher::MeshCfg>,
    /// Damage rules and the round a click fires (S3.1).
    #[serde(default)]
    damage: Option<damage::DamageCfg>,
    #[serde(default)]
    shell: Option<damage::ShellCfg>,
    /// The scripted shots of S3.1.
    #[serde(default)]
    shots: Option<ShotsCfg>,
    material: Vec<materials::MaterialDef>,
}

/// S3.1: shots fired from a fixed view at points of the screen, one every `every_frames` after the warm-up; then
/// `settle_frames`, the screenshot of the view's `screenshot`, a row in perf.tsv.
#[derive(Deserialize, Clone, Debug)]
struct ShotsCfg {
    enabled: bool,
    view: camera::ViewCfg,
    /// Screen points, as shares of the width and height (0,0 top left).
    screen: Vec<[f32; 2]>,
    every_frames: u32,
    settle_frames: u32,
}

/// The voxel world kept after start-up (S3.1): the one writer is the main thread.
#[derive(Resource)]
struct Voxels {
    world: voxel::VoxelWorld,
    hp: [f32; 256],
    atlas: UVec3,
}

/// One shot's cost and effect.
#[derive(Clone, Debug)]
struct ShotRec {
    blast_ms: f64,
    commit_ms: f64,
    queue_ms: f64,
    touched: usize,
    gone: usize,
    cells: usize,
}

#[derive(Resource, Default)]
struct ShotLog {
    shots: Vec<ShotRec>,
}

/// Where the scripted shots are.
#[derive(Resource, Default)]
struct ShotRun {
    frame: u32,
    fired: usize,
    /// Frame time from the first shot to the screenshot.
    samples: Vec<f64>,
    exit_at: Option<u32>,
    done: bool,
}

#[derive(Deserialize, Clone, Debug)]
struct RunCfg {
    /// "window", "worldgen" or "voxel".
    mode: String,
}

/// The Bevy mesh that checks the voxels and the meshes hide each other right (S2.2).
#[derive(Deserialize, Clone, Debug)]
struct SceneCfg {
    /// Where the cube stands (x, z in metres); its centre sits on the ground there, so half of it is buried.
    cube_xz_m: [f32; 2],
    cube_size_m: f32,
    cube_color: u32,
    /// Sunlight on the cube (lux) and the direction it comes from (towards the sun, as render.sun_dir).
    sun_lux: f32,
    /// Opacity of the water plane (its colour and height come from [map]).
    water_alpha: f32,
}

#[derive(Deserialize, Clone, Debug)]
struct WindowCfg {
    title: String,
    width: u32,
    height: u32,
    vsync: bool,
}

#[derive(Deserialize, Clone, Debug)]
struct OverlayCfg {
    font_size: f32,
}

#[derive(Deserialize, Clone, Debug)]
struct MeasureCfg {
    /// Frames skipped before measuring (shader compile, first uploads).
    warmup_frames: u32,
    /// Frames skipped after each change of view, before measuring it.
    #[serde(default)]
    view_warmup_frames: u32,
    /// Frames measured after the warm-up; 0 disables the measurement.
    measure_frames: u32,
    /// Screenshot taken when the measurement ends ("" = none).
    screenshot: String,
    /// TSV file that gets one row per measurement.
    perf_tsv: String,
    phase: String,
    scenario: String,
    exit_when_done: bool,
}

fn load_config() -> SpikeConfig {
    let path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("spike.toml"));
    load_config_from(&path)
}

/// Reads and parses a parameter file (also used by the tests, with the spike.toml next to Cargo.toml).
fn load_config_from(path: &PathBuf) -> SpikeConfig {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    toml::from_str(&text).unwrap_or_else(|e| panic!("bad {}: {e}", path.display()))
}

/// Frame times of the measured window, in milliseconds.
#[derive(Resource, Default)]
struct Measure {
    frame: u32,
    /// Which run (view) is being measured, and its frame count.
    run: usize,
    run_frame: u32,
    /// Waiting until this frame for a screenshot to reach the disk before the next view.
    shot_until: Option<u32>,
    samples: Vec<f64>,
    /// GPU time of the main opaque pass per measured frame (when the GPU reports it).
    gpu: Vec<f64>,
    /// Flight: when it started (seconds of app time), screenshots taken, one row per frame.
    flight_t0: Option<f64>,
    shots_done: usize,
    flight_rows: Vec<String>,
    /// Milliseconds from process start to the first frame with the voxel pass drawing.
    startup_ms: Option<f64>,
    done: bool,
    exit_at: Option<u32>,
}

#[derive(Component)]
struct OverlayText;

/// When the process started, for the start-up time (PLAN.md budget: map on screen within 5 s).
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

impl SpikeConfig {
    /// The flight, if there is one and it is on.
    fn flight(&self) -> Option<&camera::FlightCfg> {
        self.flight.as_ref().filter(|f| f.enabled)
    }
}

fn main() {
    START.get_or_init(Instant::now);
    let cfg = load_config();
    match cfg.run.mode.as_str() {
        "worldgen" => run_worldgen(&cfg),
        "mesh" => run_mesh(&cfg),
        "window" | "voxel" => run_window(cfg),
        other => panic!("unknown [run] mode {other:?}: use \"window\", \"worldgen\", \"voxel\" or \"mesh\""),
    }
}

/// What the voxel mode built before the window opened, taken by `setup_voxel` (the images move to the assets).
#[derive(Resource)]
struct VoxelInit {
    grid: Option<Image>,
    atlas: Option<Image>,
    params: Option<render::VoxelParams>,
    /// Ground height (m) under the cube.
    cube_ground_m: f32,
    heights: Option<camera::HeightMap>,
    world_m: Vec3,
    gpu_mib: f64,
    bricks: usize,
    /// The world itself, moved into `Voxels` at start-up.
    world: Option<voxel::VoxelWorld>,
    hp: [f32; 256],
    atlas_dims: UVec3,
}

/// GPU memory in use before the window opened (MB, from nvidia-smi), for the VRAM delta.
#[derive(Resource, Default)]
struct VramBase(Option<u32>);

/// Memory used on the first GPU in MB, from nvidia-smi (None if it is not there).
fn vram_used_mb() -> Option<u32> {
    let out = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=memory.used", "--format=csv,noheader,nounits"])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).lines().next()?.trim().parse().ok()
}

/// Builds the world and its GPU data for the voxel mode.
fn build_voxel_init(cfg: &SpikeConfig) -> VoxelInit {
    let mats = materials::MaterialTable::from_list(&cfg.material).unwrap_or_else(|e| panic!("materials: {e}"));
    let t0 = Instant::now();
    let mut world = voxel::VoxelWorld::from_cfg(&cfg.world);
    worldgen::generate(&mut world, &cfg.map, cfg.world.voxel_m, &mats);
    world.rebuild();
    let t_world = t0.elapsed();
    let t1 = Instant::now();
    let (grid, atlas, params, bytes) = render::build_gpu_data(&world, &mats, &cfg.render, cfg.world.brick_capacity, cfg.world.voxel_m);
    let t_gpu = t1.elapsed();
    let vm = cfg.world.voxel_m;
    let (cx, cz) = ((cfg.scene.cube_xz_m[0] / vm) as usize, (cfg.scene.cube_xz_m[1] / vm) as usize);
    let cube_ground_m = world.heights[cx.min(world.dims[0] - 1) + world.dims[0] * cz.min(world.dims[2] - 1)] as f32 * vm;
    let s = world.stats();
    info!(
        "voxel world ready: {} bricks, world {:.0} ms, GPU data {:.0} ms, {:.1} MiB of textures",
        s.bricks_live, t_world.as_secs_f64() * 1000.0, t_gpu.as_secs_f64() * 1000.0, bytes as f64 / 1048576.0
    );
    VoxelInit {
        grid: Some(grid),
        atlas: Some(atlas),
        params: Some(params),
        cube_ground_m,
        heights: Some(camera::HeightMap { nx: world.dims[0], nz: world.dims[2], voxel_m: vm, h: world.heights.clone() }),
        world_m: Vec3::new(world.dims[0] as f32, world.dims[1] as f32, world.dims[2] as f32) * vm,
        gpu_mib: bytes as f64 / 1048576.0,
        bricks: s.bricks_live,
        hp: damage::hp_table(&mats),
        atlas_dims: render::atlas_dims(&cfg.render, cfg.world.brick_capacity),
        world: Some({
            // The textures were built whole: nothing is waiting for the GPU.
            world.changed.clear();
            world
        }),
    }
}

/// S2.2 scene: the world's box with the voxel material, a fixed camera, the sun, and the test cube.
fn setup_voxel(
    mut commands: Commands,
    cfg: Res<SpikeConfig>,
    mut init: ResMut<VoxelInit>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut vmats: ResMut<Assets<render::VoxelMaterial>>,
    mut smats: ResMut<Assets<StandardMaterial>>,
    uploads: Res<render::UploadQueue>,
) {
    let grid = images.add(init.grid.take().expect("voxel grid"));
    let atlas = images.add(init.atlas.take().expect("voxel atlas"));
    uploads.0.lock().unwrap().ids = Some((grid.id(), atlas.id()));
    commands.insert_resource(Voxels { world: init.world.take().expect("voxel world"), hp: init.hp, atlas: init.atlas_dims });
    let params = init.params.take().expect("voxel params");
    let wm = init.world_m;
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(wm.x, wm.y, wm.z))),
        MeshMaterial3d(vmats.add(render::VoxelMaterial { grid, atlas, params })),
        Transform::from_translation(wm * 0.5),
        NotShadowCaster,
        NotShadowReceiver,
    ));
    let c = &cfg.camera;
    let hm = init.heights.take().expect("height map");
    let rig = match cfg.view.first() {
        Some(v) => camera::RtsCamera::from_view(v),
        None => camera::RtsCamera { focus: Vec2::from(c.start_focus_m), yaw: c.start_yaw_deg.to_radians(), dist: c.start_dist_m },
    };
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: c.fov_deg.to_radians(), ..default() }),
        Msaa::Off,
        camera::rig_transform(c, &rig, &hm),
        rig,
    ));
    commands.insert_resource(hm);
    // Water: one transparent plane at the water level over the whole map, drawn after the voxels (depth-tested).
    let wc = cfg.map.water_color;
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(wm.x, wm.z))),
        MeshMaterial3d(smats.add(StandardMaterial {
            base_color: Color::srgba_u8((wc >> 16) as u8, (wc >> 8) as u8, wc as u8, (cfg.scene.water_alpha * 255.0) as u8),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })),
        Transform::from_xyz(wm.x * 0.5, cfg.map.water_m, wm.z * 0.5),
        NotShadowCaster,
    ));
    commands.insert_resource(ClearColor(Color::srgb_u8(
        (cfg.render.sky_color >> 16) as u8,
        (cfg.render.sky_color >> 8) as u8,
        cfg.render.sky_color as u8,
    )));
    let sun = Vec3::from(cfg.render.sun_dir).normalize();
    commands.spawn((
        DirectionalLight { illuminance: cfg.scene.sun_lux, shadow_maps_enabled: false, ..default() },
        Transform::from_translation(sun).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let s = cfg.scene.cube_size_m;
    let col = cfg.scene.cube_color;
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(s, s, s))),
        MeshMaterial3d(smats.add(Color::srgb_u8((col >> 16) as u8, (col >> 8) as u8, col as u8))),
        Transform::from_xyz(cfg.scene.cube_xz_m[0], init.cube_ground_m, cfg.scene.cube_xz_m[1]),
    ));
    spawn_overlay(&mut commands, &cfg);
}

fn spawn_overlay(commands: &mut Commands, cfg: &SpikeConfig) {
    commands.spawn((
        Text::new("..."),
        TextFont {
            font_size: bevy::text::FontSize::Px(cfg.overlay.font_size),
            ..default()
        },
        TextColor(Color::srgb(0.95, 0.95, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(10.0),
            left: Val::Px(12.0),
            ..default()
        },
        OverlayText,
    ));
}

/// The GPU time (ms) of the main opaque pass, where the voxel pass draws, if the GPU reports timestamps.
fn opaque_gpu_ms(d: &DiagnosticsStore) -> Option<f64> {
    d.iter()
        .find(|x| {
            let p = x.path().as_str();
            p.contains("main_opaque_pass_3d") && p.ends_with("elapsed_gpu")
        })
        .and_then(|x| x.value())
}

/// S2.1: builds the test map, checks it against the budget of DESIGN.md section 2, saves the top view and a row.
fn run_worldgen(cfg: &SpikeConfig) {
    let mats = materials::MaterialTable::from_list(&cfg.material).unwrap_or_else(|e| panic!("materials: {e}"));
    let t0 = Instant::now();
    let mut world = voxel::VoxelWorld::from_cfg(&cfg.world);
    let out = worldgen::generate(&mut world, &cfg.map, cfg.world.voxel_m, &mats);
    let t_gen = t0.elapsed();
    let t1 = Instant::now();
    world.rebuild();
    let t_rebuild = t1.elapsed();
    let total_ms = (t_gen + t_rebuild).as_secs_f64() * 1000.0;
    let s = world.stats();
    let hash = world.content_hash();
    let ram_mb = peak_ram_bytes() as f64 / (1024.0 * 1024.0);
    let world_mib = s.bytes as f64 / (1024.0 * 1024.0);
    println!(
        "S2.1 worldgen: {} x {} x {} voxels, {} materials\n\
         cells {} (empty {}, uniform {}, bricks {}), brick slots {} / {}\n\
         world memory {world_mib:.1} MiB, peak RAM {ram_mb:.0} MB\n\
         generation {:.0} ms + rebuild {:.0} ms = {total_ms:.0} ms\n\
         buildings {} / {}, zones {}, water at {} voxels, content hash {hash:016x}",
        world.dims[0], world.dims[1], world.dims[2], mats.count(),
        s.cells, s.empty, s.uniform, s.bricks_live, s.bricks_slots, cfg.world.brick_capacity,
        t_gen.as_secs_f64() * 1000.0, t_rebuild.as_secs_f64() * 1000.0,
        out.buildings, cfg.map.buildings, out.zones.len(), out.water_v,
    );
    for z in &out.zones {
        println!("  zone {:<22} {:?} .. {:?}", z.name, z.lo, z.hi);
    }

    let mc = &cfg.measure;
    if !mc.screenshot.is_empty() {
        save_top_view(&world, &mats, out.water_v, cfg.map.water_color, &mc.screenshot);
        println!("top view saved to {}", mc.screenshot);
    }
    let note = format!(
        "solo CPU, nessuna finestra; brick {} su {}, mondo {world_mib:.1} MiB, generazione {:.0} ms + ricostruzione {:.0} ms = {total_ms:.0} ms, edifici {} + 3 di prova, hash {hash:016x}; ram = working set di picco",
        s.bricks_live, cfg.world.brick_capacity, t_gen.as_secs_f64() * 1000.0, t_rebuild.as_secs_f64() * 1000.0, out.buildings,
    );
    let row = format!("{}\t{}\t{}\t-\t-\t-\t-\t{ram_mb:.0}\t{note}\n", today(), mc.phase, mc.scenario);
    append_perf_row(&mc.perf_tsv, &row);
}

/// S2.5: the greedy-mesh fallback measured on the CPU only (DESIGN.md section 3): quads of the whole map, ms to remesh
/// each chunk an explosion touches, triangles and memory estimated. One row in perf.tsv, no window.
fn run_mesh(cfg: &SpikeConfig) {
    let mc = cfg.mesh.as_ref().expect("mode \"mesh\" needs a [mesh] section");
    let mats = materials::MaterialTable::from_list(&cfg.material).unwrap_or_else(|e| panic!("materials: {e}"));
    let mut world = voxel::VoxelWorld::from_cfg(&cfg.world);
    worldgen::generate(&mut world, &cfg.map, cfg.world.voxel_m, &mats);
    world.rebuild();
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;

    // The whole map, chunk by chunk, on one thread.
    let n = mc.chunk;
    let cd = mesher::chunk_dims(&world, n);
    let mut pad = mesher::Padded::new(n);
    let (mut mask, mut quads) = (Vec::new(), Vec::new());
    let (mut total, mut max_q) = (0usize, 0usize);
    let mut chunk_ms = Vec::new();
    let t0 = Instant::now();
    for cz in 0..cd[2] {
        for cy in 0..cd[1] {
            for cx in 0..cd[0] {
                let tc = Instant::now();
                if !mesher::extract(&world, n, cx, cy, cz, &mut pad) {
                    continue;
                }
                quads.clear();
                mesher::mesh_chunk(&pad, &mut mask, &mut quads);
                chunk_ms.push(ms(tc));
                total += quads.len();
                max_q = max_q.max(quads.len());
            }
        }
    }
    let whole_ms = ms(t0);
    let chunks_all = cd[0] * cd[1] * cd[2];
    chunk_ms.sort_by(f64::total_cmp);
    let pct = |v: &[f64], p: f64| if v.is_empty() { 0.0 } else { v[((v.len() - 1) as f64 * p).round() as usize] };
    let chunk_mean = chunk_ms.iter().sum::<f64>() / chunk_ms.len().max(1) as f64;

    // Explosions: a sphere of air at each site, then every chunk it touches is remeshed `repeats` times.
    let vm = cfg.world.voxel_m;
    let r = (mc.blast_radius_m / vm).round() as i32;
    let mut remesh = Vec::new();
    let mut per_blast = Vec::new();
    let mut carved = 0usize;
    for xz in &mc.blast_xz_m {
        let (x, z) = ((xz[0] / vm) as i32, (xz[1] / vm) as i32);
        let top = world.heights[x as usize + world.dims[0] * z as usize] as i32;
        let y = top - r / 2;
        for dz in -r..=r {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx * dx + dy * dy + dz * dz <= r * r {
                        if world.get(x + dx, y + dy, z + dz).0 != 0 {
                            carved += 1;
                        }
                        world.set(x + dx, y + dy, z + dz, 0, 0);
                    }
                }
            }
        }
        world.commit();
        let c_of = |v: i32, k: usize| ((v.max(0) as usize) / n).min(cd[k] - 1);
        let lo = [c_of(x - r - 1, 0), c_of(y - r - 1, 1), c_of(z - r - 1, 2)];
        let hi = [c_of(x + r + 1, 0), c_of(y + r + 1, 1), c_of(z + r + 1, 2)];
        let mut sum = 0.0;
        for cz in lo[2]..=hi[2] {
            for cy in lo[1]..=hi[1] {
                for cx in lo[0]..=hi[0] {
                    let mut t = Vec::with_capacity(mc.repeats);
                    for _ in 0..mc.repeats.max(1) {
                        let tc = Instant::now();
                        quads.clear();
                        if mesher::extract(&world, n, cx, cy, cz, &mut pad) {
                            mesher::mesh_chunk(&pad, &mut mask, &mut quads);
                        }
                        t.push(ms(tc));
                    }
                    t.sort_by(f64::total_cmp);
                    let med = t[t.len() / 2];
                    remesh.push(med);
                    sum += med;
                }
            }
        }
        per_blast.push(sum);
    }
    remesh.sort_by(f64::total_cmp);
    let remesh_med = pct(&remesh, 0.5);
    let remesh_max = remesh.last().copied().unwrap_or(0.0);
    let blast_max = per_blast.iter().copied().fold(0.0, f64::max);

    let tris = 2 * total;
    let mesh_mib = (total * 4 * mc.vertex_bytes + total * 6 * 4) as f64 / 1048576.0;
    let ram_mb = peak_ram_bytes() as f64 / (1024.0 * 1024.0);
    println!(
        "S2.5 greedy mesh, chunks of {n}^3: {} meshed of {chunks_all}\n\
         whole map: {total} quads = {tris} triangles, most in one chunk {max_q}, mesh ~{mesh_mib:.0} MiB \
         ({} B a vertex + u32 indices)\n\
         whole map on one thread {whole_ms:.0} ms; a chunk: mean {chunk_mean:.3} ms, p99 {:.3} ms, worst {:.3} ms\n\
         {} blasts of {} m ({carved} voxels removed): {} chunk remeshes, median {remesh_med:.3} ms, worst {remesh_max:.3} ms, \
         worst blast {blast_max:.3} ms in all\n\
         peak RAM {ram_mb:.0} MB",
        chunk_ms.len(), mc.vertex_bytes, pct(&chunk_ms, 0.99), pct(&chunk_ms, 1.0),
        mc.blast_xz_m.len(), mc.blast_radius_m, remesh.len(),
    );
    let note = format!(
        "solo CPU, un thread, nessuna finestra; chunk {n}^3: {} con facce su {chunks_all}; mappa intera {total} quad = {tris} triangoli \
         (massimo {max_q} in un chunk), mesh stimata {mesh_mib:.0} MiB a {} B per vertice + indici u32; tutta la mappa in {whole_ms:.0} ms, \
         un chunk medio {chunk_mean:.3} ms, p99 {:.3} ms; {} esplosioni di raggio {} m ({carved} voxel tolti): {} chunk rifatti, \
         mediana {remesh_med:.3} ms, peggiore {remesh_max:.3} ms, esplosione peggiore {blast_max:.3} ms in tutto; \
         ms_peggiore = chunk rifatto più lento; ram = working set di picco",
        chunk_ms.len(), mc.vertex_bytes, pct(&chunk_ms, 0.99), mc.blast_xz_m.len(), mc.blast_radius_m, remesh.len(),
    );
    let m = &cfg.measure;
    let row = format!("{}\t{}\t{}\t-\t{remesh_max:.3}\t-\t-\t{ram_mb:.0}\t{note}\n", today(), m.phase, m.scenario);
    append_perf_row(&m.perf_tsv, &row);
}

/// Saves the top view as a PNG through Bevy's own image support (no extra crate).
fn save_top_view(world: &voxel::VoxelWorld, mats: &materials::MaterialTable, water_v: i32, water_color: u32, path: &str) {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let px = worldgen::top_view(world, mats, water_v, water_color);
    let img = Image::new(
        Extent3d { width: world.dims[0] as u32, height: world.dims[2] as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        px,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    );
    if let Some(dir) = std::path::Path::new(path).parent() {
        let _ = fs::create_dir_all(dir);
    }
    img.try_into_dynamic()
        .unwrap_or_else(|e| panic!("top view: {e:?}"))
        .save(path)
        .unwrap_or_else(|e| panic!("cannot save {path}: {e}"));
}

/// Appends one row to the measurement TSV, writing the header first if the file is new.
fn append_perf_row(path: &str, row: &str) {
    let new_file = !std::path::Path::new(path).exists();
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        if new_file {
            let _ = f.write_all(
                b"data_utc\tfase\tscenario\tfps_medio\tms_peggiore\tms_p99\tvram_mb\tram_mb\tnote\n",
            );
        }
        let _ = f.write_all(row.as_bytes());
    }
}

/// Peak working set of this process in bytes (Windows; 0 elsewhere).
#[cfg(windows)]
fn peak_ram_bytes() -> usize {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct ProcessMemoryCounters {
        cb: u32,
        PageFaultCount: u32,
        PeakWorkingSetSize: usize,
        WorkingSetSize: usize,
        QuotaPeakPagedPoolUsage: usize,
        QuotaPagedPoolUsage: usize,
        QuotaPeakNonPagedPoolUsage: usize,
        QuotaNonPagedPoolUsage: usize,
        PagefileUsage: usize,
        PeakPagefileUsage: usize,
    }
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn K32GetProcessMemoryInfo(process: *mut core::ffi::c_void, counters: *mut ProcessMemoryCounters, cb: u32) -> i32;
    }
    let mut c: ProcessMemoryCounters = unsafe { std::mem::zeroed() };
    c.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
    // SAFETY: plain Win32 calls on this process with a correctly sized, zeroed struct.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    if ok != 0 { c.PeakWorkingSetSize } else { 0 }
}

#[cfg(not(windows))]
fn peak_ram_bytes() -> usize {
    0
}

/// S0 ("window") and S2.2 ("voxel"): the 1080p window with frame time and one measurement row.
fn run_window(cfg: SpikeConfig) {
    let present_mode = if cfg.window.vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    let voxel_mode = cfg.run.mode == "voxel";
    let vram_base = VramBase(vram_used_mb());
    // Assets next to spike.toml (the folder the spike runs from), also when the exe is started directly.
    let assets = std::env::current_dir().map(|d| d.join("assets")).unwrap_or_else(|_| PathBuf::from("assets"));
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: cfg.window.title.clone(),
                    resolution: WindowResolution::new(cfg.window.width, cfg.window.height),
                    present_mode,
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin { file_path: assets.to_string_lossy().into_owned(), ..default() }),
    )
    .add_plugins((FrameTimeDiagnosticsPlugin::default(), RenderDiagnosticsPlugin))
    .insert_resource(vram_base)
    .init_resource::<Measure>()
    .add_systems(Update, (update_overlay, measure));
    if voxel_mode {
        render::set_shader_path(&cfg.render.shader);
        let init = build_voxel_init(&cfg);
        let uploads = render::UploadQueue::default();
        app.add_plugins(MaterialPlugin::<render::VoxelMaterial>::default())
            .insert_resource(init)
            .insert_resource(uploads.clone())
            .init_resource::<ShotLog>()
            .init_resource::<ShotRun>()
            .add_systems(Startup, setup_voxel)
            .add_systems(
                Update,
                (scripted_shots, fire_on_click, camera::rts_control.run_if(free_camera), camera::rts_apply)
                    .chain()
                    .after(measure),
            );
        app.sub_app_mut(bevy::render::RenderApp)
            .insert_resource(uploads)
            .add_systems(bevy::render::Render, render::upload_voxels.in_set(bevy::render::RenderSystems::PrepareResources));
    } else {
        app.add_systems(Startup, setup).add_systems(Update, spin);
    }
    app.insert_resource(cfg).run();
}

#[derive(Component)]
struct Spin;

fn setup(
    mut commands: Commands,
    cfg: Res<SpikeConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Placeholder scene: the voxel renderer replaces it in S2.
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(4.0, 3.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(3.0, 8.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(12.0, 12.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.32, 0.30, 0.24))),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.55, 0.36, 0.20))),
        Transform::from_xyz(0.0, 0.8, 0.0),
        Spin,
    ));
    spawn_overlay(&mut commands, &cfg);
}

fn spin(time: Res<Time>, mut q: Query<&mut Transform, With<Spin>>) {
    for mut t in &mut q {
        t.rotate_y(time.delta_secs() * 0.8);
    }
}

fn update_overlay(
    diagnostics: Res<DiagnosticsStore>,
    measure: Res<Measure>,
    cfg: Res<SpikeConfig>,
    log: Option<Res<ShotLog>>,
    mut q: Query<&mut Text, With<OverlayText>>,
) {
    let shots = match log.as_deref().and_then(|l| l.shots.last().map(|r| (l.shots.len(), r))) {
        Some((n, r)) => format!(
            "\ncolpi {n}: ultimo {} voxel tolti, modifica {:.2} ms (sfera {:.2}, commit {:.2}, coda {:.2})",
            r.gone, r.blast_ms + r.commit_ms + r.queue_ms, r.blast_ms, r.commit_ms, r.queue_ms
        ),
        None if cfg.shell.is_some() => "\nclic sinistro = colpo di cannone".to_string(),
        None => String::new(),
    };
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    let ms = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    let worst = measure.samples.iter().cloned().fold(0.0, f64::max);
    let gpu = opaque_gpu_ms(&diagnostics).map(|g| format!("   GPU passo opaco {g:.2} ms")).unwrap_or_default();
    let view = if cfg.flight().is_some() {
        String::new()
    } else {
        cfg.view.get(measure.run).map(|v| format!(" - vista {}", v.name)).unwrap_or_default()
    };
    let warm = if measure.run == 0 { cfg.measure.warmup_frames } else { cfg.measure.view_warmup_frames };
    let state = if measure.done {
        "misura salvata".to_string()
    } else if let Some(f) = cfg.flight() {
        if measure.run_frame < cfg.measure.warmup_frames {
            format!("riscaldamento {}/{}", measure.run_frame, cfg.measure.warmup_frames)
        } else {
            format!("volo {} frame su {:.0} s", measure.samples.len(), f.duration_s)
        }
    } else if cfg.measure.measure_frames == 0 {
        "camera libera: WASD/frecce, rotella, Q/E o tasto destro".to_string()
    } else if measure.run_frame < warm {
        format!("riscaldamento {}/{warm}", measure.run_frame)
    } else {
        format!("misura {}/{}", measure.samples.len(), cfg.measure.measure_frames)
    };
    for mut text in &mut q {
        text.0 = format!(
            "Rustline voxel spike - {} - {}{view}\nfps {fps:.0}   frame {ms:.2} ms   peggiore {worst:.2} ms{gpu}\n{state}{shots}",
            cfg.measure.phase, cfg.measure.scenario
        );
    }
}

/// The camera is the player's when no measured view is running.
fn free_camera(cfg: Res<SpikeConfig>, m: Res<Measure>) -> bool {
    m.done || (cfg.flight().is_none() && (cfg.view.is_empty() || cfg.measure.measure_frames == 0))
}

/// GPU time above which the voxel pass is taken to be drawing (an empty opaque pass costs about 0.01 ms).
const VOXEL_PASS_DRAWING_MS: f64 = 0.2;

/// S2.4: the measured flight. Warm-up at the first key, then the rig follows the keys for duration_s, every frame
/// recorded; screenshots on the way; one summary row in perf.tsv and the frames in their own TSV.
#[allow(clippy::too_many_arguments)]
fn measure_flight(
    commands: &mut Commands,
    cfg: &SpikeConfig,
    f: &camera::FlightCfg,
    now_s: f64,
    dt_ms: f64,
    gpu_now: Option<f64>,
    vram_base: &VramBase,
    init: Option<&VoxelInit>,
    rigs: &mut Query<&mut camera::RtsCamera>,
    m: &mut Measure,
) {
    let mc = &cfg.measure;
    m.run_frame += 1;
    if m.run_frame <= mc.warmup_frames {
        for mut rig in rigs.iter_mut() {
            *rig = camera::flight_at(&f.key, 0.0);
        }
        return;
    }
    let t0 = *m.flight_t0.get_or_insert(now_s);
    let t = (now_s - t0) as f32;
    let rig = camera::flight_at(&f.key, t);
    for mut r in rigs.iter_mut() {
        *r = rig.clone();
    }
    m.samples.push(dt_ms);
    if let Some(g) = gpu_now {
        m.gpu.push(g);
    }
    m.flight_rows.push(format!(
        "{t:.3}\t{dt_ms:.3}\t{}\t{:.1}\t{:.1}\t{:.1}\n",
        gpu_now.map(|g| format!("{g:.3}")).unwrap_or_else(|| "-".into()),
        rig.focus.x, rig.focus.y, rig.dist
    ));
    while let Some(s) = f.shot.get(m.shots_done) {
        if t < s.t_s {
            break;
        }
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(s.path.clone()));
        m.shots_done += 1;
    }
    if t < f.duration_s {
        return;
    }
    m.done = true;
    let stat = |v: &[f64]| -> (f64, f64, f64) {
        let mut s = v.to_vec();
        s.sort_by(|a, b| a.total_cmp(b));
        let avg = s.iter().sum::<f64>() / s.len().max(1) as f64;
        let p99 = s[((s.len() as f64 * 0.99).ceil() as usize).saturating_sub(1).min(s.len() - 1)];
        (avg, p99, *s.last().unwrap())
    };
    let (avg, p99, worst) = stat(&m.samples);
    let fps = 1000.0 / avg;
    let gpu = if m.gpu.is_empty() {
        "GPU passo opaco non disponibile".to_string()
    } else {
        let (ga, gp, gw) = stat(&m.gpu);
        format!("GPU passo opaco medio {ga:.2} ms, p99 {gp:.2} ms, peggiore {gw:.2} ms")
    };
    let over = m.samples.iter().filter(|&&x| x > 16.6).count();
    let vram = match (vram_base.0, vram_used_mb()) {
        (Some(a), Some(b)) => format!("{}", b.saturating_sub(a)),
        _ => "-".into(),
    };
    let ram = format!("{:.0}", peak_ram_bytes() as f64 / 1048576.0);
    let startup = m.startup_ms.map(|s| format!("{:.2} s", s / 1000.0)).unwrap_or_else(|| "-".into());
    let world = init.map(|i| format!(", {} brick, texture voxel {:.1} MiB", i.bricks, i.gpu_mib)).unwrap_or_default();
    info!("{} flight: fps {fps:.1}, worst {worst:.2} ms, p99 {p99:.2} ms, frames over 16.6 ms {over}, {gpu}, VRAM +{vram} MB, RAM {ram} MB, start-up {startup}", mc.phase);
    let row = format!(
        "{}\t{}\t{}\t{fps:.1}\t{worst:.2}\t{p99:.2}\t{vram}\t{ram}\t{}x{} vsync={} frames={} in {:.0} s, sopra 16,6 ms: {over}; {gpu}; avvio fino al passo voxel {startup}{world}; frame per frame in {}; vram = delta GPU totale (nvidia-smi), ram = working set di picco\n",
        today(), mc.phase, mc.scenario, cfg.window.width, cfg.window.height, cfg.window.vsync, m.samples.len(), f.duration_s, f.frames_tsv
    );
    append_perf_row(&mc.perf_tsv, &row);
    let mut tsv = String::from("t_s\tframe_ms\tgpu_opaco_ms\tfuoco_x_m\tfuoco_z_m\tdistanza_m\n");
    for r in &m.flight_rows {
        tsv.push_str(r);
    }
    if let Err(e) = fs::write(&f.frames_tsv, tsv) {
        warn!("cannot write {}: {e}", f.frames_tsv);
    }
    m.exit_at = Some(m.frame + 30);
}

fn measure(
    mut commands: Commands,
    time: Res<Time>,
    cfg: Res<SpikeConfig>,
    diagnostics: Res<DiagnosticsStore>,
    vram_base: Res<VramBase>,
    init: Option<Res<VoxelInit>>,
    mut rigs: Query<&mut camera::RtsCamera>,
    mut m: ResMut<Measure>,
    mut exit: MessageWriter<AppExit>,
) {
    m.frame += 1;
    if let Some(at) = m.exit_at {
        if m.frame >= at {
            exit.write(AppExit::Success);
        }
        return;
    }
    let mc = &cfg.measure;
    let gpu_now = opaque_gpu_ms(&diagnostics);
    if m.startup_ms.is_none() && gpu_now.is_some_and(|g| g > VOXEL_PASS_DRAWING_MS) {
        m.startup_ms = START.get().map(|s| s.elapsed().as_secs_f64() * 1000.0);
    }
    if m.done {
        return;
    }
    if let Some(f) = cfg.flight() {
        let now = time.elapsed_secs_f64();
        let dt = time.delta().as_secs_f64() * 1000.0;
        measure_flight(&mut commands, &cfg, f, now, dt, gpu_now, &vram_base, init.as_deref(), &mut rigs, &mut m);
        return;
    }
    if mc.measure_frames == 0 {
        return;
    }
    // After a view's screenshot: wait for it to reach the disk, then the next view (or the end).
    if let Some(until) = m.shot_until {
        if m.frame < until {
            return;
        }
        m.shot_until = None;
        m.run += 1;
        m.run_frame = 0;
        m.samples.clear();
        m.gpu.clear();
        if m.run >= cfg.view.len().max(1) {
            m.done = true;
            if mc.exit_when_done {
                m.exit_at = Some(m.frame + 5);
            }
            return;
        }
    }
    if m.run_frame == 0 {
        if let Some(v) = cfg.view.get(m.run) {
            for mut rig in &mut rigs {
                *rig = camera::RtsCamera::from_view(v);
            }
        }
    }
    m.run_frame += 1;
    let warm = if m.run == 0 { mc.warmup_frames } else { mc.view_warmup_frames };
    if m.run_frame <= warm {
        return;
    }
    m.samples.push(time.delta().as_secs_f64() * 1000.0);
    if let Some(g) = opaque_gpu_ms(&diagnostics) {
        m.gpu.push(g);
    }
    if (m.samples.len() as u32) < mc.measure_frames {
        return;
    }
    let view = cfg.view.get(m.run);
    let scenario = match view {
        Some(v) => format!("{}, vista {}", mc.scenario, v.name),
        None => mc.scenario.clone(),
    };
    let shot = view.map(|v| v.screenshot.clone()).unwrap_or_else(|| mc.screenshot.clone());

    let mut sorted = m.samples.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let avg_ms = sorted.iter().sum::<f64>() / sorted.len() as f64;
    let worst = *sorted.last().unwrap();
    let p99 = sorted[((sorted.len() as f64 * 0.99).ceil() as usize - 1).min(sorted.len() - 1)];
    let fps = 1000.0 / avg_ms;
    let gpu = if m.gpu.is_empty() {
        "GPU passo opaco non disponibile".to_string()
    } else {
        let mut g = m.gpu.clone();
        g.sort_by(|a, b| a.total_cmp(b));
        let avg = g.iter().sum::<f64>() / g.len() as f64;
        let p99 = g[((g.len() as f64 * 0.99).ceil() as usize - 1).min(g.len() - 1)];
        format!("GPU passo opaco (voxel + cubo) medio {avg:.2} ms, p99 {p99:.2} ms, peggiore {:.2} ms", g.last().unwrap())
    };
    let vram = match (vram_base.0, vram_used_mb()) {
        (Some(a), Some(b)) => format!("{}", b.saturating_sub(a)),
        _ => "-".into(),
    };
    let ram = format!("{:.0}", peak_ram_bytes() as f64 / 1048576.0);
    let world = init
        .map(|i| format!("; {} brick, texture voxel {:.1} MiB", i.bricks, i.gpu_mib))
        .unwrap_or_default();
    info!("{} {scenario}: fps {fps:.1}, worst {worst:.2} ms, p99 {p99:.2} ms, {gpu}, VRAM +{vram} MB, RAM {ram} MB", mc.phase);

    let date = today();
    let shadows = if cfg.run.mode == "voxel" { format!(", ombre {}", if cfg.render.shadows { "sì" } else { "no" }) } else { String::new() };
    let row = format!(
        "{date}\t{}\t{scenario}\t{fps:.1}\t{worst:.2}\t{p99:.2}\t{vram}\t{ram}\t{}x{} vsync={} frames={}{shadows}; {gpu}{world}; vram = delta GPU totale (nvidia-smi), ram = working set di picco\n",
        mc.phase, cfg.window.width, cfg.window.height, cfg.window.vsync, sorted.len()
    );
    append_perf_row(&mc.perf_tsv, &row);

    if !shot.is_empty() {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(shot));
    }
    // Leave a few frames for the screenshot to reach the disk before the camera moves.
    m.shot_until = Some(m.frame + 30);
}

// ---- S3.1: cannon shots ------------------------------------------------------------------------------------------------

/// Fires the configured shell along a ray (metres): the HE sphere where it first meets a solid voxel, then the commit
/// (heights, skip distances), the changed cells queued for the GPU and the camera's height map refreshed round it.
fn fire(cfg: &SpikeConfig, vox: &mut Voxels, q: &render::UploadQueue, hm: &mut camera::HeightMap, ray: Ray3d, log: &mut ShotLog) -> bool {
    let (Some(dc), Some(shell)) = (cfg.damage.as_ref(), cfg.shell.as_ref()) else { return false };
    let vm = cfg.world.voxel_m;
    let reach = (cfg.world.size_m[0].max(cfg.world.size_m[2]) * 2.0) / vm;
    let Some((_, centre)) = damage::ray_hit(&vox.world, ray.origin / vm, *ray.direction, reach) else { return false };
    let rad = shell.blast_r_m * dc.struct_he_r / vm;
    let t0 = Instant::now();
    let out = damage::he_sphere(&mut vox.world, &vox.hp, dc, centre, rad, damage::strength(dc, shell.dmg));
    let t1 = Instant::now();
    let cells = vox.world.commit();
    let t2 = Instant::now();
    render::queue_changed(&mut vox.world, vox.atlas, q);
    let t3 = Instant::now();
    let w = &vox.world;
    let (x0, x1) = (((centre.x - rad).floor().max(0.0)) as usize, ((centre.x + rad).ceil() as usize).min(w.dims[0] - 1));
    let (z0, z1) = (((centre.z - rad).floor().max(0.0)) as usize, ((centre.z + rad).ceil() as usize).min(w.dims[2] - 1));
    for z in z0..=z1 {
        for x in x0..=x1 {
            hm.h[x + hm.nx * z] = w.heights[x + w.dims[0] * z];
        }
    }
    let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1000.0;
    let rec = ShotRec { blast_ms: ms(t0, t1), commit_ms: ms(t1, t2), queue_ms: ms(t2, t3), touched: out.touched, gone: out.gone, cells };
    info!(
        "{} at {:.1?} m: {} voxels touched, {} removed, {} cells; blast {:.3} ms, commit {:.3} ms, queue {:.3} ms",
        shell.name, (centre * vm).to_array(), rec.touched, rec.gone, rec.cells, rec.blast_ms, rec.commit_ms, rec.queue_ms
    );
    log.shots.push(rec);
    true
}

/// A left click fires where the cursor points.
#[allow(clippy::too_many_arguments)]
fn fire_on_click(
    cfg: Res<SpikeConfig>,
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform)>,
    vox: Option<ResMut<Voxels>>,
    q: Res<render::UploadQueue>,
    hm: Option<ResMut<camera::HeightMap>>,
    mut log: ResMut<ShotLog>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let (Some(mut vox), Some(mut hm)) = (vox, hm) else { return };
    let Ok(win) = windows.single() else { return };
    let Some(cursor) = win.cursor_position() else { return };
    let Ok((cam, gt)) = cams.single() else { return };
    if let Ok(ray) = cam.viewport_to_world(gt, cursor) {
        fire(&cfg, &mut vox, &q, &mut hm, ray, &mut log);
    }
}

/// S3.1 evidence: the scripted shots from a fixed view, then the screenshot and one row in perf.tsv.
#[allow(clippy::too_many_arguments)]
fn scripted_shots(
    mut commands: Commands,
    cfg: Res<SpikeConfig>,
    time: Res<Time>,
    vram_base: Res<VramBase>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform)>,
    mut rigs: Query<&mut camera::RtsCamera>,
    vox: Option<ResMut<Voxels>>,
    q: Res<render::UploadQueue>,
    hm: Option<ResMut<camera::HeightMap>>,
    mut log: ResMut<ShotLog>,
    mut run: ResMut<ShotRun>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(s) = cfg.shots.as_ref().filter(|s| s.enabled) else { return };
    let (Some(mut vox), Some(mut hm)) = (vox, hm) else { return };
    run.frame += 1;
    if let Some(at) = run.exit_at {
        if run.frame >= at && cfg.measure.exit_when_done {
            exit.write(AppExit::Success);
        }
        return;
    }
    if run.done {
        return;
    }
    if run.frame == 1 {
        for mut rig in &mut rigs {
            *rig = camera::RtsCamera::from_view(&s.view);
        }
    }
    let warm = cfg.measure.warmup_frames;
    if run.frame <= warm {
        return;
    }
    run.samples.push(time.delta().as_secs_f64() * 1000.0);
    let since = run.frame - warm - 1;
    if run.fired < s.screen.len() {
        if since % s.every_frames.max(1) == 0 {
            let p = s.screen[run.fired];
            if let (Ok(win), Ok((cam, gt))) = (windows.single(), cams.single()) {
                let px = Vec2::new(p[0] * win.width(), p[1] * win.height());
                if let Ok(ray) = cam.viewport_to_world(gt, px) {
                    if !fire(&cfg, &mut vox, &q, &mut hm, ray, &mut log) {
                        warn!("shot {} at screen {p:?} hit nothing", run.fired);
                    }
                }
            }
            run.fired += 1;
        }
        return;
    }
    if since < s.every_frames * s.screen.len() as u32 + s.settle_frames {
        return;
    }
    run.done = true;
    if !s.view.screenshot.is_empty() {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(s.view.screenshot.clone()));
    }
    run.exit_at = Some(run.frame + 30);

    // The row: frame times over the shots, the cost of a change on the main thread, the uploads on the render thread.
    let stat = |v: &[f64]| -> (f64, f64, f64) {
        if v.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let mut s = v.to_vec();
        s.sort_by(f64::total_cmp);
        let p99 = s[((s.len() as f64 * 0.99).ceil() as usize).saturating_sub(1).min(s.len() - 1)];
        (s.iter().sum::<f64>() / s.len() as f64, p99, *s.last().unwrap())
    };
    let (avg, p99, worst) = stat(&run.samples);
    let shots = &log.shots;
    let modify: Vec<f64> = shots.iter().map(|r| r.blast_ms + r.commit_ms + r.queue_ms).collect();
    let (m_avg, _, m_max) = stat(&modify);
    let (b_avg, _, b_max) = stat(&shots.iter().map(|r| r.blast_ms).collect::<Vec<_>>());
    let (c_avg, _, c_max) = stat(&shots.iter().map(|r| r.commit_ms).collect::<Vec<_>>());
    let (q_avg, _, q_max) = stat(&shots.iter().map(|r| r.queue_ms).collect::<Vec<_>>());
    let (up, bricks_up) = {
        let u = q.0.lock().unwrap();
        (u.frame_ms.clone(), u.bricks_written)
    };
    let (u_avg, _, u_max) = stat(&up);
    let gone: usize = shots.iter().map(|r| r.gone).sum();
    let touched: usize = shots.iter().map(|r| r.touched).sum();
    let cells: usize = shots.iter().map(|r| r.cells).sum();
    let st = vox.world.stats();
    let vram = match (vram_base.0, vram_used_mb()) {
        (Some(a), Some(b)) => format!("{}", b.saturating_sub(a)),
        _ => "-".into(),
    };
    let ram = format!("{:.0}", peak_ram_bytes() as f64 / 1048576.0);
    let shell = cfg.shell.as_ref().map(|s| s.name.as_str()).unwrap_or("?");
    let note = format!(
        "{}x{} vsync={}; {} colpi di {shell} su {} punti dalla vista {}: {touched} voxel toccati, {gone} tolti, {cells} celle; \
         modifica sul thread principale (sfera + commit + coda) media {m_avg:.3} ms, peggiore {m_max:.3} ms \
         (sfera {b_avg:.3}/{b_max:.3}, commit {c_avg:.3}/{c_max:.3}, coda {q_avg:.3}/{q_max:.3}); \
         caricamento sul thread di rendering {} frame, medio {u_avg:.3} ms, peggiore {u_max:.3} ms, {bricks_up} brick scritti; \
         brick vivi {} su {}; fps e ms sui {} frame dal primo colpo allo screenshot; vram = delta GPU totale (nvidia-smi), ram = working set di picco",
        cfg.window.width, cfg.window.height, cfg.window.vsync, shots.len(), s.screen.len(), s.view.name,
        up.len(), st.bricks_live, cfg.world.brick_capacity, run.samples.len()
    );
    info!("{} {}: {note}", cfg.measure.phase, cfg.measure.scenario);
    let row = format!(
        "{}\t{}\t{}\t{:.1}\t{worst:.2}\t{p99:.2}\t{vram}\t{ram}\t{note}\n",
        today(), cfg.measure.phase, cfg.measure.scenario, 1000.0 / avg.max(1e-6)
    );
    append_perf_row(&cfg.measure.perf_tsv, &row);
}

/// UTC date as YYYY-MM-DD without extra crates (the TSV column is data_utc).
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs() as i64;
    let days = secs.div_euclid(86_400);
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}
