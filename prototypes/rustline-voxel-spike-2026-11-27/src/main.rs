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
// From S4.1 ([collapse], src/collapse.rs) every change marks its zone; detached components are found on a worker
// thread and turn to dust. Mode "collapse" times the copy and the analysis of every zone, no window; [cuts] cuts a
// band out of a zone in the window and records what the solver did.
// From S4.3 ([physics], src/physics.rs) the pieces are Rapier bodies over tiles of the world; [rain] drops blocks on
// the map and records what the physics cost.

mod camera;
mod collapse;
mod damage;
mod fire;
mod materials;
mod mesher;
mod physics;
mod render;
mod settle;
mod smoke;
mod statics;
mod units;
mod voxel;
mod water;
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
    /// The AP round and the machine gun (S3.2).
    #[serde(default)]
    ap_shell: Option<damage::ShellCfg>,
    #[serde(default)]
    gun: Option<damage::GunCfg>,
    /// The scripted shots of S3.1-S3.2.
    #[serde(default)]
    shots: Option<ShotsCfg>,
    /// The load test of S3.3.
    #[serde(default)]
    load: Option<LoadCfg>,
    /// Fire and simple water (S3.6).
    #[serde(default)]
    fire: Option<fire::FireCfg>,
    #[serde(default)]
    water: Option<water::WaterCfg>,
    #[serde(default)]
    incendiary: Option<IncendiaryCfg>,
    #[serde(default)]
    smoke: Option<smoke::SmokeCfg>,
    /// The collapse solver (S4).
    #[serde(default)]
    collapse: Option<collapse::CollapseCfg>,
    /// The scripted cuts of S4.1.
    #[serde(default)]
    cuts: Option<CutsCfg>,
    /// S4.3: the physics world and the rain of blocks.
    #[serde(default)]
    physics: Option<physics::PhysCfg>,
    #[serde(default)]
    rain: Option<RainCfg>,
    /// S5.1: the fifty units.
    #[serde(default)]
    units: Option<units::UnitsCfg>,
    material: Vec<materials::MaterialDef>,
}

/// S4.1: bands cut out of zones from a fixed view; a screenshot before, one after `settle_frames`, a row in perf.tsv.
#[derive(Deserialize, Clone, Debug)]
struct CutsCfg {
    enabled: bool,
    view: camera::ViewCfg,
    before_screenshot: String,
    settle_frames: u32,
    /// S4.2: also wait this many seconds after the last cut or shell (a creak lasts up to 1 s a storey).
    #[serde(default)]
    settle_s: f32,
    #[serde(default)]
    cut: Vec<collapse::CutCfg>,
    /// S4.2: shells fired at a zone, and a screenshot the first frame a zone creaks ("" = none).
    #[serde(default)]
    shell: Vec<ShellShot>,
    #[serde(default)]
    creak_screenshot: String,
    /// S4.5: a screenshot `fall_after_s` seconds after the first piece is born ("" = none).
    #[serde(default)]
    fall_screenshot: String,
    #[serde(default)]
    fall_after_s: f32,
    /// S4.6: also wait until no piece is left (alive, waiting to be born or being set down), at most pieces_timeout_s
    /// after the last impact; then the checks of S4-SOLVER.md section 11 go in the row.
    #[serde(default)]
    wait_pieces: bool,
    /// S4.7, the fire collapse: after the last shell, wait up to this many seconds for the first birth (the fire
    /// takes its time to eat the legs); the row gives the seconds from the last shell to it. 0 = no wait.
    #[serde(default)]
    wait_birth_s: f32,
    /// The least voxels of the birth waited for (a crumb the fire lets go is not the tower falling).
    #[serde(default)]
    wait_birth_voxels: u32,
    #[serde(default)]
    pieces_timeout_s: f32,
}

/// S4.2: a round fired along `dir` at a point `at_m` metres from the zone's corner (x lo, base, z lo), from 6 m back.
#[derive(Deserialize, Clone, Debug)]
struct ShellShot {
    zone: String,
    at_m: [f32; 3],
    dir: [f32; 3],
    round: String,
    frame: u32,
}

/// S4.3, the rain of blocks (S4-SOLVER.md section 11): `count` box blocks (sides drawn in `size_vox`, materials from
/// `mats`) dropped over `spawn_s` seconds at random points of `area_m` (x0, z0, x1, z1), `drop_m` over the top there,
/// with up to `speed_m_s` across; no collapse. Measured from the first block until every block sleeps or `settle_s`
/// after the last; one row in perf.tsv, a screenshot when the last block is dropped and one at the end.
#[derive(Deserialize, Clone, Debug)]
struct RainCfg {
    enabled: bool,
    count: usize,
    spawn_s: f32,
    seed: u64,
    size_vox: [u32; 2],
    drop_m: [f32; 2],
    speed_m_s: f32,
    area_m: [f32; 4],
    mats: Vec<u8>,
    settle_s: f32,
    view: camera::ViewCfg,
    peak_screenshot: String,
    /// S4.4: frames whose opaque-pass GPU time is taken before the first block, as the baseline of the pieces' cost.
    #[serde(default)]
    gpu_pre_frames: u32,
}

#[derive(Resource, Default)]
struct RainRun {
    /// S4.4: opaque-pass GPU ms before the first block and while blocks are there.
    gpu_pre: Vec<f64>,
    gpu: Vec<f64>,
    frame: u32,
    spawned: usize,
    t0: Option<f32>,
    rng: u64,
    samples: Vec<f64>,
    recs: Vec<physics::FrameRec>,
    peak_shot: bool,
    /// Frames left out after the screenshot, and how many in all.
    skip: u32,
    skipped: u32,
    done: bool,
    exit_at: Option<u32>,
}

/// The physics of this frame, for the rain's measurement.
#[derive(Resource, Default)]
struct PhysFrame(physics::FrameRec);

/// What the pieces are drawn with: in S4.3 one unit cube, scaled, and one plain material per voxel material; from S4.4
/// (`[physics] draw_voxels`) their voxels, ray marched in a box (`vox`).
#[derive(Resource)]
struct PieceAssets {
    mesh: Handle<Mesh>,
    mats: Vec<Option<Handle<StandardMaterial>>>,
    vox: Option<PieceVox>,
}

/// S4.4: the one piece material, a unit box per atlas slot (its uv carries the slot number) and the free slots.
struct PieceVox {
    mat: Handle<render::PieceMaterial>,
    meshes: Vec<Option<Handle<Mesh>>>,
    atlas: render::PieceAtlas,
}

#[derive(Component)]
struct PieceMesh;

/// S4.4: the box that compiles the pieces' pipeline during the warm-up; gone with the first piece.
#[derive(Component)]
struct PieceWarm;

/// Where the scripted cuts are.
#[derive(Resource, Default)]
struct CutRun {
    frame: u32,
    next: usize,
    /// Frame ms from the first cut to the screenshot.
    samples: Vec<f64>,
    /// Collapse clock at the first cut; voxels cut.
    cut_t: Option<f32>,
    cut_voxels: usize,
    done: bool,
    exit_at: Option<u32>,
    /// S4.2: shells fired, seconds (app clock) of the last cut or shell, the creak screenshot taken.
    next_shell: usize,
    last_t: f32,
    creak_shot: bool,
    /// S4.5: from the first cut on: the physics ms a frame, the peak of awake pieces and of pieces, and where the
    /// birth log stood.
    phys_ms: Vec<f64>,
    awake_peak: usize,
    pieces_peak: usize,
    births_from: usize,
    edits_from: usize,
    /// S4.5: app seconds of the first birth, and the fall screenshot taken.
    first_birth: Option<f32>,
    /// S4.7: when the first birth of at least `wait_birth_voxels` came.
    big_birth: Option<f32>,
    fall_shot: bool,
    /// S4.5: frames still left out of the samples after a screenshot (its readback costs 18-20 ms a few frames
    /// later, S4.4), and how many were.
    skip: u32,
    skipped: u32,
    /// S4.6: before the first cut, the built voxels of the whole world and of the zones cut or shot, and those zones'
    /// built voxels one by one (where, what), for the checks at the end.
    built0: Option<(u64, u64)>,
    snap: Vec<(IVec3, u8)>,
}

/// S4.7: the top of a column's natural voxels (under 16), the safety net's ground. The height map's top was a
/// building's roof: a piece born inside the 12-storey tower, under its roof, was taken for one fallen through the
/// ground and removed, 48,896 voxels of it.
fn natural_top(w: &voxel::VoxelWorld, x: i32, z: i32) -> i32 {
    let mut y = w.heights[x as usize + w.dims[0] * z as usize] as i32;
    while y > 0 {
        let m = w.get(x, y - 1, z).0;
        if voxel::solid(m) && m < voxel::BUILT_MIN {
            break;
        }
        y -= 1;
    }
    y
}

/// S4.6: the built voxels (id 16 and up) in the world box [lo, hi).
fn built_in(world: &voxel::VoxelWorld, lo: IVec3, hi: IVec3) -> u64 {
    let b = voxel::B as i32;
    let d = IVec3::new(world.dims[0] as i32, world.dims[1] as i32, world.dims[2] as i32);
    let (lo, hi) = (lo.max(IVec3::ZERO), hi.min(d));
    if hi.cmple(lo).any() {
        return 0;
    }
    let mut n = 0u64;
    for cz in lo.z / b..=(hi.z - 1) / b {
        for cy in lo.y / b..=(hi.y - 1) / b {
            for cx in lo.x / b..=(hi.x - 1) / b {
                let o = IVec3::new(cx, cy, cz) * b;
                let (a, c) = (lo.max(o), hi.min(o + IVec3::splat(b)));
                match world.cell(world.cell_index(cx as usize, cy as usize, cz as usize)) {
                    voxel::Cell::Empty(_) => {}
                    voxel::Cell::Uniform(m) => {
                        if m >= voxel::BUILT_MIN {
                            let e = c - a;
                            n += (e.x * e.y * e.z) as u64;
                        }
                    }
                    voxel::Cell::Brick(_) => {
                        for z in a.z..c.z {
                            for y in a.y..c.y {
                                for x in a.x..c.x {
                                    n += (world.get(x, y, z).0 >= voxel::BUILT_MIN) as u64;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    n
}

/// S3.6: the incendiary round (key 4): sets fire round where it lands (fire.js igniteArea).
#[derive(Deserialize, Clone, Debug)]
struct IncendiaryCfg {
    name: String,
    radius_m: f32,
}

/// S3.6: fire and water, with what they cost per frame.
#[derive(Resource)]
struct Elements {
    fires: Option<fire::Fires>,
    water: Option<water::Water>,
    smoke: Option<smoke::Smoke>,
    /// Per frame: fire ms, water ms, commit + queue ms (0 when nothing changed), smoke ms (step + upload bytes).
    frame_ms: Vec<(f64, f64, f64, f64)>,
    burnt: usize,
}

/// The voxel material's handle, so the smoke box can be updated in its uniform block (S3.6).
#[derive(Resource)]
struct VoxelMatHandle(Handle<render::VoxelMaterial>);

/// S3.3 (DESIGN.md section 11): rate_hz shots a second for duration_s at a fixed seed, on buildings and ground in an
/// area, the camera orbiting; modify and upload per frame against the 2 ms budget, frames against 16.6 ms.
#[derive(Deserialize, Clone, Debug)]
struct LoadCfg {
    enabled: bool,
    duration_s: f32,
    rate_hz: f32,
    seed: u64,
    /// Share of HE shells; the rest are AP.
    he_share: f32,
    /// Targets: x, z in metres, uniform in this box; each shot comes from from_up_m above and from_out_m to one side.
    area_lo_m: [f32; 2],
    area_hi_m: [f32; 2],
    from_up_m: f32,
    from_out_m: f32,
    /// The camera orbits this focus at this distance, one turn over the test.
    focus_m: [f32; 2],
    dist_m: f32,
    frames_tsv: String,
    screenshot: String,
    /// S3.6: events fired on top of the shots at given seconds (incendiary, smoke, a shell on the river bank).
    #[serde(default)]
    event: Vec<LoadEvent>,
    /// S3.6: a line of sight (two points, metres) checked against the smoke at the end.
    #[serde(default)]
    los_m: Option<[[f32; 3]; 2]>,
}

/// S3.6: one scripted event of the load test: a round fired straight down at a point (metres). With `bank`, the
/// point moves east along x to the first water column and stops `bank_back_m` short of it.
#[derive(Deserialize, Clone, Debug)]
struct LoadEvent {
    at_s: f32,
    round: String,
    target_m: [f32; 3],
    #[serde(default)]
    bank: bool,
    #[serde(default)]
    bank_back_m: f32,
}

/// State of the load test.
#[derive(Resource, Default)]
struct LoadRun {
    /// S5.2: frames left out for the cuts' screenshots.
    shot_skipped: u32,
    frame: u32,
    t0: Option<f64>,
    shots: u32,
    misses: u32,
    rng: u64,
    /// Per measured frame: frame ms, main-thread change ms, shots fired.
    frames: Vec<(f64, f64, f64, u32)>,
    bricks_peak: usize,
    exit_at: Option<u32>,
    done: bool,
    /// S3.6: events fired so far, peak fires, peak smoke box (cells).
    events: usize,
    fires_peak: usize,
    smoke_peak: usize,
}

impl LoadRun {
    /// xorshift64*: a fixed seed gives the same shots every run.
    fn next(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32) / (1u64 << 24) as f32
    }
}

/// S3.1-S3.2: shots fired from a fixed view at points of the screen, one every `every_frames` after the warm-up;
/// then `settle_frames`, the screenshot of the view's `screenshot`, a row in perf.tsv.
#[derive(Deserialize, Clone, Debug)]
struct ShotsCfg {
    enabled: bool,
    view: camera::ViewCfg,
    shot: Vec<ShotPoint>,
    every_frames: u32,
    settle_frames: u32,
}

#[derive(Deserialize, Clone, Debug)]
struct ShotPoint {
    /// Screen point, as shares of the width and height (0,0 top left).
    at: [f32; 2],
    /// "he", "ap" or "mg".
    round: String,
}

/// The rounds a click can fire; keys 1, 2, 3 choose.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Round {
    #[default]
    He,
    Ap,
    Mg,
    Fire,
    Smoke,
}

impl Round {
    fn parse(s: &str) -> Round {
        match s {
            "ap" => Round::Ap,
            "mg" => Round::Mg,
            "fire" => Round::Fire,
            "smoke" => Round::Smoke,
            _ => Round::He,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Round::He => "HE",
            Round::Ap => "AP",
            Round::Mg => "mitragliatrice",
            Round::Fire => "incendiario",
            Round::Smoke => "fumogeno",
        }
    }
}

/// The voxel world kept after start-up (S3.1): the one writer is the main thread.
#[derive(Resource)]
struct Voxels {
    world: voxel::VoxelWorld,
    props: damage::Props,
    atlas: UVec3,
    /// S4.5, the frame's edits (S4-SOLVER.md section 10): ms spent on them so far this frame (the one cap is checked
    /// against it), whether anything changed (the frame's one commit), the boxes (voxels) whose height map follows the
    /// commit, the last shot logged this frame (it gets the commit's ms), and whether the elements changed voxels.
    edit_ms: f64,
    dirty: bool,
    boxes: Vec<(IVec3, IVec3)>,
    last_shot: Option<usize>,
    el_changed: bool,
}

/// S4.5: every birth (ms, voxels, volume size, boxes and their resolution) and, per frame with edits, the ms of all the
/// edits with the commit, of the commit alone, and the births done.
#[derive(Resource, Default)]
struct BirthLog {
    births: Vec<(f64, u32, IVec3, usize, i32)>,
    frames: Vec<(f64, f64, usize)>,
    this_frame: usize,
}

/// One shot's cost and effect.
#[derive(Clone, Debug)]
struct ShotRec {
    round: Round,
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

/// The parameter file, then any number of overlay files (S3.5): each overlay's tables replace those keys of the ones
/// before, table by table; arrays are replaced whole. `cargo run --release -- spike.toml big/1024-flight.toml`.
fn load_config() -> SpikeConfig {
    let mut paths: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    if paths.is_empty() {
        paths.push(PathBuf::from("spike.toml"));
    }
    if paths.len() == 1 {
        return load_config_from(&paths[0]);
    }
    let read = |p: &PathBuf| -> toml::Value {
        let text = fs::read_to_string(p).unwrap_or_else(|e| panic!("cannot read {}: {e}", p.display()));
        toml::from_str(&text).unwrap_or_else(|e| panic!("bad {}: {e}", p.display()))
    };
    let mut base = read(&paths[0]);
    for p in &paths[1..] {
        merge_toml(&mut base, read(p));
    }
    base.try_into().unwrap_or_else(|e| panic!("bad merged parameters: {e}"))
}

/// Overlays `top` on `base`: tables merge key by key, anything else is replaced.
fn merge_toml(base: &mut toml::Value, top: toml::Value) {
    match (base, top) {
        (toml::Value::Table(b), toml::Value::Table(t)) => {
            for (k, v) in t {
                match b.get_mut(&k) {
                    Some(old) => merge_toml(old, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (b, t) => *b = t,
    }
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
        "collapse" => run_collapse(&cfg),
        "rain" => run_rain(&cfg),
        "window" | "voxel" => run_window(cfg),
        other => panic!("unknown [run] mode {other:?}: use \"window\", \"worldgen\", \"voxel\", \"mesh\" or \"collapse\""),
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
    props: damage::Props,
    atlas_dims: UVec3,
    elements: Option<Elements>,
    /// Voxels of water filled at start-up (S3.6).
    #[allow(dead_code)]
    water_start: usize,
    /// The structures' zones, for the collapse solver (S4.1).
    zones: Vec<worldgen::Zone>,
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
    let gen_out = worldgen::generate(&mut world, &cfg.map, cfg.world.voxel_m, &mats);
    world.rebuild();
    // S3.6: the river and the ford as water voxels, then fire and water ready to run.
    let water_on = cfg.water.as_ref().is_some_and(|w| w.enabled) && cfg.render.water_voxels;
    let mut water_start = 0;
    let water = water_on.then(|| {
        let w = water::Water::new(gen_out.water_v);
        water_start = w.fill_initial(&mut world);
        world.rebuild();
        w
    });
    let fires = cfg.fire.as_ref().map(|f| fire::Fires::new(f, &mats));
    let world_m = Vec3::new(world.dims[0] as f32, world.dims[1] as f32, world.dims[2] as f32) * cfg.world.voxel_m;
    let smoke = cfg.smoke.as_ref().filter(|s| s.enabled).map(|s| smoke::Smoke::new(s, world_m));
    let elements = Elements { fires, water, smoke, frame_ms: Vec::new(), burnt: 0 };
    let t_world = t0.elapsed();
    let t1 = Instant::now();
    let (grid, atlas, params, bytes) = render::build_gpu_data(&world, &mats, &cfg.render, cfg.world.brick_capacity, cfg.world.voxel_m);
    let t_gpu = t1.elapsed();
    let vm = cfg.world.voxel_m;
    let (cx, cz) = ((cfg.scene.cube_xz_m[0] / vm) as usize, (cfg.scene.cube_xz_m[1] / vm) as usize);
    let cube_ground_m = world.heights[cx.min(world.dims[0] - 1) + world.dims[0] * cz.min(world.dims[2] - 1)] as f32 * vm;
    let s = world.stats();
    info!(
        "voxel world ready: {} bricks, world {:.0} ms, GPU data {:.0} ms, {:.1} MiB of textures, {water_start} water voxels",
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
        props: damage::props(&mats),
        atlas_dims: render::atlas_dims(&cfg.render, cfg.world.brick_capacity),
        elements: Some(elements),
        water_start,
        zones: gen_out.zones,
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
    mut pmats: ResMut<Assets<render::PieceMaterial>>,
    mut smats: ResMut<Assets<StandardMaterial>>,
    uploads: Res<render::UploadQueue>,
) {
    let mut piece_vox = None;
    let grid = images.add(init.grid.take().expect("voxel grid"));
    let atlas = images.add(init.atlas.take().expect("voxel atlas"));
    let (grid_h, atlas_h) = (grid.clone(), atlas.clone());
    uploads.0.lock().unwrap().ids = Some((grid.id(), atlas.id()));
    let mut world = init.world.take().expect("voxel world");
    // S4.1: with the solver on, every change from now on marks its zone.
    if let Some(cc) = cfg.collapse.as_ref().filter(|c| c.enabled) {
        world.track = true;
        let zones = collapse::Zones::from_gen(world.dims[0], world.dims[2], &init.zones);
        let mats = materials::MaterialTable::from_list(&cfg.material).unwrap_or_else(|e| panic!("materials: {e}"));
        let params = collapse::statics_params(cc, &mats, cfg.world.voxel_m);
        commands.insert_resource(collapse::Collapse::new(cc.clone(), zones, params));
    }
    // S4.3: the physics world, and what its pieces are drawn with.
    if let Some(pc) = cfg.physics.as_ref().filter(|p| p.enabled) {
        let mut phys = physics::Phys::new(pc.clone(), cfg.world.voxel_m);
        // S4.6: with the solver on, the pieces born from the world have impacts.
        if let Some(cc) = cfg.collapse.as_ref().filter(|c| c.enabled) {
            (phys.impact_v, phys.impact_cooldown) = (cc.break_v, cc.impact_cooldown);
            let mt = materials::MaterialTable::from_list(&cfg.material).unwrap_or_else(|e| panic!("materials: {e}"));
            let bend = (0..=255u8).map(|i| mt.get(i).is_some_and(|m| m.bend)).collect();
            commands.insert_resource(Settler { min_block: cc.collapse_block, bend, rubble: mt.rubble.to_vec(), ..default() });
        }
        commands.insert_resource(phys);
        let table = materials::MaterialTable::from_list(&cfg.material).unwrap_or_else(|e| panic!("materials: {e}"));
        let pm = (0..=255u8)
            .map(|i| {
                table.get(i).map(|_| {
                    let [r, g, b] = table.rgb(i);
                    smats.add(StandardMaterial { base_color: Color::srgb_u8(r, g, b), perceptual_roughness: 0.95, ..default() })
                })
            })
            .collect();
        commands.insert_resource(PieceAssets { mesh: meshes.add(Cuboid::new(1.0, 1.0, 1.0)), mats: pm, vox: None });
    }
    commands.insert_resource(Voxels { world, props: init.props.clone(), atlas: init.atlas_dims, edit_ms: 0.0, dirty: false, boxes: Vec::new(), last_shot: None, el_changed: false });
    let mut params = init.params.take().expect("voxel params");
    let wm = init.world_m;
    // S3.6: the smoke volume's texture (one texel when there is no smoke).
    let elements = init.elements.take().expect("elements");
    let smoke_dims = elements.smoke.as_ref().map(|s| s.dims).unwrap_or(UVec3::ONE);
    let smoke_tex = images.add(render::smoke_image(smoke_dims));
    uploads.0.lock().unwrap().smoke_id = Some(smoke_tex.id());
    if let (Some(s), Some(sc)) = (elements.smoke.as_ref(), cfg.smoke.as_ref()) {
        render::set_smoke_params(&mut params, sc, s, cfg.world.voxel_m);
    }
    // S4.4: the pieces' material, with the world's textures and parameters (no smoke over pieces).
    if cfg.physics.as_ref().is_some_and(|p| p.enabled && p.draw_voxels) {
        let (pa, pt) = render::piece_images();
        let (pa, pt) = (images.add(pa), images.add(pt));
        uploads.0.lock().unwrap().piece_ids = Some((pa.id(), pt.id()));
        let mut pp = params.clone();
        pp.smoke = Vec4::ZERO;
        let mat = pmats.add(render::PieceMaterial {
            grid: grid_h.clone(),
            atlas: atlas_h.clone(),
            params: pp,
            smoke: smoke_tex.clone(),
            piece_atlas: pa,
            piece_table: pt,
        });
        // A box over the whole world pointing at a row past the table (all zeros: an empty volume, every pixel
        // discarded), so the pieces' pipeline is compiled during the warm-up, not on the frame of the first piece.
        let mut warm = Mesh::from(Cuboid::new(1.0, 1.0, 1.0));
        let k = warm.count_vertices();
        warm.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[render::PIECE_SLOTS as f32, 0.0]; k]);
        commands.spawn((Mesh3d(meshes.add(warm)), MeshMaterial3d(mat.clone()), Transform::from_translation(wm * 0.5).with_scale(wm), NotShadowCaster, PieceWarm));
        piece_vox = Some(PieceVox { mat, meshes: vec![None; render::PIECE_SLOTS as usize], atlas: render::PieceAtlas::default() });
    }
    let vmat = vmats.add(render::VoxelMaterial { grid, atlas, params, smoke: smoke_tex });
    commands.insert_resource(VoxelMatHandle(vmat.clone()));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(wm.x, wm.y, wm.z))),
        MeshMaterial3d(vmat),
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
    commands.insert_resource(elements);
    // Flames (S3.6): one small glowing cube per fire, drawn by `draw_flames`.
    commands.insert_resource(FlameAssets {
        mesh: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        mat: smats.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.45, 0.08),
            emissive: LinearRgba::rgb(6.0, 2.0, 0.3),
            unlit: true,
            ..default()
        }),
    });
    // Water: before S3.6 one transparent plane at the water level over the whole map, drawn after the voxels
    // (depth-tested); with water voxels the voxel pass draws it instead.
    if !cfg.render.water_voxels {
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
    }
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
    if let Some(v) = piece_vox {
        commands.queue(move |w: &mut World| {
            if let Some(mut a) = w.get_resource_mut::<PieceAssets>() {
                a.vox = Some(v);
            }
        });
    }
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
        if let Some(u) = cfg.units.as_ref().filter(|u| u.enabled) {
            app.insert_resource(units::UnitsCfgRes(u.clone()))
                .insert_resource(units::UnitSun(Vec3::from(cfg.render.sun_dir).normalize()))
                .insert_resource(units::UnitVoxelM(cfg.world.voxel_m));
        }
        app.add_plugins((MaterialPlugin::<render::VoxelMaterial>::default(), MaterialPlugin::<render::PieceMaterial>::default()))
            .insert_resource(init)
            .insert_resource(uploads.clone())
            .init_resource::<ShotLog>()
            .init_resource::<ShotRun>()
            .init_resource::<Round>()
            .init_resource::<LoadRun>()
            .init_resource::<CutRun>()
            .init_resource::<RainRun>()
            .init_resource::<PhysFrame>()
            .init_resource::<BirthLog>()
            .add_systems(Startup, setup_voxel)
            .add_systems(
                Update,
                (
                    (mark::<0>, scripted_shots, load_test, scripted_cuts, choose_round, fire_on_click).chain(),
                    mark::<1>,
                    collapse_update,
                    mark::<2>,
                    physics_update,
                    mark::<3>,
                    settle_update,
                    rain_test,
                    (units::spawn_units, units::update_units).chain(),
                    mark::<4>,
                    elements_update,
                    commit_world,
                    mark::<5>,
                    draw_flames,
                    camera::rts_control.run_if(free_camera),
                    camera::rts_apply,
                    frame_split,
                )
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

/// S4.7, FRAME_LOG=1: when a frame runs over 16.6 ms, where the main thread's Update went (the spike's own systems,
/// split at the marks) and how much of the frame was outside it (render, extract, present, Bevy's own).
static MARKS: std::sync::Mutex<[Option<Instant>; 6]> = std::sync::Mutex::new([None; 6]);
static LAST_END: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
/// S5.2: frames the load test leaves out because the cuts' harness spent them (a screenshot's read-back, the row's
/// nvidia-smi call when the cuts finish): not the scene's.
static HARNESS_SKIP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// S5.2: the previous frame's split line: a frame's delta is mostly the frame before it.
static LAST_SPLIT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn mark<const N: usize>() {
    MARKS.lock().unwrap()[N] = Some(Instant::now());
}

fn frame_split(time: Res<Time>) {
    let end = Instant::now();
    let prev_end = LAST_END.lock().unwrap().replace(end);
    if std::env::var("FRAME_LOG").is_err() {
        return;
    }
    let m = *MARKS.lock().unwrap();
    let ms = |a: Option<Instant>, b: Option<Instant>| match (a, b) {
        (Some(a), Some(b)) => (b - a).as_secs_f64() * 1000.0,
        _ => -1.0,
    };
    let line = format!(
        "t {:.2} s, frame {:.1} ms; colpi e prove {:.2}, crolli {:.2}, fisica (tutta) {:.2}, pose {:.2}, elementi e commit {:.2}, resto dell'Update {:.2}; fuori dall'Update (dalla fine del precedente) {:.2} ms",
        time.elapsed_secs(), time.delta_secs() * 1000.0, ms(m[0], m[1]), ms(m[1], m[2]), ms(m[2], m[3]), ms(m[3], m[4]), ms(m[4], m[5]),
        ms(m[5], Some(end)), ms(prev_end, m[0])
    );
    let prev = std::mem::replace(&mut *LAST_SPLIT.lock().unwrap(), line.clone());
    if time.delta_secs() > 0.0166 {
        eprintln!("divisione: {line}
  il frame prima: {prev}");
    }
}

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
    round: Option<Res<Round>>,
    mut q: Query<&mut Text, With<OverlayText>>,
) {
    let arm = round.map(|r| format!("\nclic sinistro = {} (1 HE, 2 AP, 3 mitragliatrice, 4 incendiario, 5 fumogeno)", r.label())).unwrap_or_default();
    let shots = match log.as_deref().and_then(|l| l.shots.last().map(|r| (l.shots.len(), r))) {
        Some((n, r)) => format!(
            "{arm}\ncolpi {n}: ultimo {} {} voxel tolti, modifica {:.2} ms (colpo {:.2}, commit {:.2}, coda {:.2})",
            r.round.label(), r.gone, r.blast_ms + r.commit_ms + r.queue_ms, r.blast_ms, r.commit_ms, r.queue_ms
        ),
        None => arm,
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
    let view = if cfg.flight().is_some() || cfg.load.as_ref().is_some_and(|l| l.enabled) {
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

/// Fires a round along a ray (metres) at the first solid voxel it meets: the HE sphere, the AP tunnel or a machine-gun
/// burst; then the commit (heights, skip distances), the changed cells queued for the GPU and the camera's height map
/// refreshed round what was touched.
#[allow(clippy::too_many_arguments)]
fn fire(
    cfg: &SpikeConfig,
    vox: &mut Voxels,
    ray: Ray3d,
    round: Round,
    log: &mut ShotLog,
    el: &mut Elements,
) -> bool {
    let Some(dc) = cfg.damage.as_ref() else { return false };
    let vm = cfg.world.voxel_m;
    let reach = (cfg.world.size_m[0].max(cfg.world.size_m[2]) * 2.0) / vm;
    let dir = *ray.direction;
    let Some((hit_v, entry)) = damage::ray_hit(&vox.world, ray.origin / vm, dir, reach) else { return false };
    let t0 = Instant::now();
    // What it did, and the box (voxels) it may have touched, for the height map.
    let (out, lo, hi, name, extra) = match round {
        Round::He => {
            let Some(s) = cfg.shell.as_ref() else { return false };
            let rad = s.blast_r_m * dc.struct_he_r / vm;
            let o = damage::he_sphere(&mut vox.world, &vox.props, dc, entry, rad, damage::strength(dc, s.dmg));
            (o, entry - Vec3::splat(rad), entry + Vec3::splat(rad), s.name.clone(), String::new())
        }
        Round::Ap => {
            let Some(s) = cfg.ap_shell.as_ref() else { return false };
            let rad = s.blast_r_m / vm;
            // The JS starts half a metre short of the hit.
            let start = entry - dir * (0.5 / vm);
            let a = damage::ap_tunnel(&mut vox.world, &vox.props, dc, start, dir, s.pen_mm, rad, damage::strength(dc, s.dmg), vm);
            let r = (rad * dc.struct_he_r).max(rad * dc.struct_ap_hole) + 1.0;
            let extra = format!(", {} voxels crossed, {:.2} voxels deep, {:.0} mm left", a.crossed, a.depth, a.pen_left);
            (a.hit, start.min(a.end) - Vec3::splat(r), start.max(a.end) + Vec3::splat(r), s.name.clone(), extra)
        }
        Round::Mg => {
            let Some(g) = cfg.gun.as_ref() else { return false };
            let mut o = damage::BlastOut::default();
            let at = entry + dir * 1e-3;
            for _ in 0..g.burst {
                o += damage::chip(&mut vox.world, &vox.props, dc, hit_v, at, g.heavy, vm);
            }
            (o, at - Vec3::splat(3.0), at + Vec3::splat(3.0), format!("{} x{}", g.name, g.burst), String::new())
        }
        Round::Fire => {
            let (Some(inc), Some(fc), Some(fires)) = (cfg.incendiary.as_ref(), cfg.fire.as_ref(), el.fires.as_mut()) else { return false };
            let r = inc.radius_m / vm;
            let lit = fires.ignite_area(&vox.world, fc, entry, r, vm);
            let extra = format!(", {lit} fires lit");
            (damage::BlastOut::default(), entry - Vec3::splat(r), entry + Vec3::splat(r), inc.name.clone(), extra)
        }
        Round::Smoke => {
            let (Some(sc), Some(sm)) = (cfg.smoke.as_ref(), el.smoke.as_mut()) else { return false };
            // The cloud's heart a metre above where it lands.
            sm.grenade(sc, entry * vm + Vec3::Y);
            (damage::BlastOut::default(), entry, entry, "fumogeno".to_string(), String::new())
        }
    };
    if let Some(w) = el.water.as_mut() {
        w.touch(lo.floor().as_ivec3() - IVec3::ONE, hi.ceil().as_ivec3() + IVec3::ONE);
    }
    // S4.5: no commit here: the frame's one commit (`commit_world`) gives this shot its ms, the height map its box.
    let blast_ms = t0.elapsed().as_secs_f64() * 1000.0;
    vox.edit_ms += blast_ms;
    vox.dirty = true;
    vox.boxes.push((lo.floor().as_ivec3(), hi.ceil().as_ivec3() + IVec3::ONE));
    let rec = ShotRec { round, blast_ms, commit_ms: 0.0, queue_ms: 0.0, touched: out.touched, gone: out.gone, cells: 0 };
    // One line a shot, except in the load test (600 lines would cost the frames they measure).
    if !cfg.load.as_ref().is_some_and(|l| l.enabled) {
        info!("{name} at {:.1?} m: {} voxels touched, {} removed{extra}; hit {:.3} ms", (entry * vm).to_array(), rec.touched, rec.gone, rec.blast_ms);
    }
    log.shots.push(rec);
    vox.last_shot = Some(log.shots.len() - 1);
    true
}

/// Keys 1, 2, 3, 4 choose the round a click fires: HE, AP, machine gun, incendiary.
fn choose_round(keys: Res<ButtonInput<KeyCode>>, mut r: ResMut<Round>) {
    if keys.just_pressed(KeyCode::Digit1) {
        *r = Round::He;
    } else if keys.just_pressed(KeyCode::Digit2) {
        *r = Round::Ap;
    } else if keys.just_pressed(KeyCode::Digit3) {
        *r = Round::Mg;
    } else if keys.just_pressed(KeyCode::Digit4) {
        *r = Round::Fire;
    } else if keys.just_pressed(KeyCode::Digit5) {
        *r = Round::Smoke;
    }
}

// ---- S3.6: fire and water --------------------------------------------------------------------------------------------

/// The flames' mesh and material.
#[derive(Resource)]
struct FlameAssets {
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
}

#[derive(Component)]
struct Flame;

/// Every frame: the fires burn and spread, the water fills; when voxels changed, one commit and the upload queue.
/// The ms of each go to `Elements::frame_ms`.
fn elements_update(
    cfg: Res<SpikeConfig>,
    time: Res<Time>,
    vox: Option<ResMut<Voxels>>,
    q: Res<render::UploadQueue>,
    el: Option<ResMut<Elements>>,
    vmat: Option<Res<VoxelMatHandle>>,
    mut vmats: ResMut<Assets<render::VoxelMaterial>>,
) {
    let (Some(mut vox), Some(mut el)) = (vox, el) else { return };
    let dt = time.delta_secs().min(0.1);
    let vm = cfg.world.voxel_m;
    let el = &mut *el;
    let vox = &mut *vox;
    let t0 = Instant::now();
    let mut changed = 0;
    if let (Some(f), Some(fc)) = (el.fires.as_mut(), cfg.fire.as_ref()) {
        let s = f.update(&mut vox.world, &vox.props, fc, dt, vm);
        changed += s.hurt;
        el.burnt += s.burnt;
    }
    let t1 = Instant::now();
    if let (Some(w), Some(wc)) = (el.water.as_mut(), cfg.water.as_ref()) {
        changed += w.update(&mut vox.world, wc, dt);
    }
    let t2 = Instant::now();
    // S4.5: the frame's one commit (`commit_world`) writes its ms in the third column.
    vox.edit_ms += (t2 - t0).as_secs_f64() * 1000.0;
    if changed > 0 {
        vox.dirty = true;
        vox.el_changed = true;
    }
    let t3 = Instant::now();
    // Smoke (S3.6): every fire feeds it; after a step the changed box goes to the GPU and the box to the uniform.
    if let (Some(s), Some(sc)) = (el.smoke.as_mut(), cfg.smoke.as_ref()) {
        let pts: Vec<Vec3> = el.fires.as_ref().map(|f| f.list.iter().map(|f| f.at * vm).collect()).unwrap_or_default();
        if s.update(sc, dt, &pts) {
            let was_on = s.sent.is_some();
            if let Some(up) = s.take_upload() {
                q.0.lock().unwrap().smoke.push(up);
            }
            if (was_on || s.bx.is_some())
                && let Some(h) = vmat.as_ref()
                && let Some(mut m) = vmats.get_mut(&h.0)
            {
                render::set_smoke_params(&mut m.params, sc, s, vm);
            }
        }
    }
    let t4 = Instant::now();
    let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1000.0;
    el.frame_ms.push((ms(t0, t1), ms(t1, t2), ms(t2, t3), ms(t3, t4)));
}

/// One glowing cube per fire, flickering; a ground fire's is flatter and wider.
fn draw_flames(
    mut commands: Commands,
    cfg: Res<SpikeConfig>,
    time: Res<Time>,
    el: Option<Res<Elements>>,
    assets: Option<Res<FlameAssets>>,
    mut q: Query<(Entity, &mut Transform), With<Flame>>,
) {
    let (Some(el), Some(assets)) = (el, assets) else { return };
    let Some(fires) = el.fires.as_ref() else { return };
    let vm = cfg.world.voxel_m;
    let t = time.elapsed_secs();
    let mut existing: Vec<(Entity, Mut<Transform>)> = q.iter_mut().collect();
    for (i, f) in fires.list.iter().enumerate() {
        let flick = 0.75 + 0.25 * (t * 9.0 + i as f32 * 1.7).sin();
        let (pos, scale) = if f.ground {
            (f.at * vm + Vec3::Y * 0.15, Vec3::new(0.9, 0.3 * flick, 0.9))
        } else {
            (f.at * vm + Vec3::Y * 0.1, Vec3::splat(0.22 * flick))
        };
        let tf = Transform::from_translation(pos).with_scale(scale);
        match existing.get_mut(i) {
            Some((_, t)) => **t = tf,
            None => {
                commands.spawn((Mesh3d(assets.mesh.clone()), MeshMaterial3d(assets.mat.clone()), tf, NotShadowCaster, Flame));
            }
        }
    }
    for (e, _) in existing.into_iter().skip(fires.list.len()) {
        commands.entity(e).despawn();
    }
}

/// A left click fires where the cursor points.
#[allow(clippy::too_many_arguments)]
fn fire_on_click(
    cfg: Res<SpikeConfig>,
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform)>,
    vox: Option<ResMut<Voxels>>,
    round: Res<Round>,
    mut log: ResMut<ShotLog>,
    mut el: ResMut<Elements>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(mut vox) = vox else { return };
    let Ok(win) = windows.single() else { return };
    let Some(cursor) = win.cursor_position() else { return };
    let Ok((cam, gt)) = cams.single() else { return };
    if let Ok(ray) = cam.viewport_to_world(gt, cursor) {
        fire(&cfg, &mut vox, ray, *round, &mut log, &mut el);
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
    mut log: ResMut<ShotLog>,
    mut el: ResMut<Elements>,
    mut run: ResMut<ShotRun>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(s) = cfg.shots.as_ref().filter(|s| s.enabled) else { return };
    let Some(mut vox) = vox else { return };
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
    if run.fired < s.shot.len() {
        if since % s.every_frames.max(1) == 0 {
            let sp = &s.shot[run.fired];
            let p = sp.at;
            if let (Ok(win), Ok((cam, gt))) = (windows.single(), cams.single()) {
                let px = Vec2::new(p[0] * win.width(), p[1] * win.height());
                if let Ok(ray) = cam.viewport_to_world(gt, px) {
                    if !fire(&cfg, &mut vox, ray, Round::parse(&sp.round), &mut log, &mut el) {
                        warn!("shot {} at screen {p:?} hit nothing", run.fired);
                    }
                }
            }
            run.fired += 1;
        }
        return;
    }
    if since < s.every_frames * s.shot.len() as u32 + s.settle_frames {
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
    // Per round: shots, voxels removed, worst change.
    let per_round = [Round::He, Round::Ap, Round::Mg]
        .iter()
        .filter_map(|&r| {
            let v: Vec<&ShotRec> = shots.iter().filter(|x| x.round == r).collect();
            if v.is_empty() {
                return None;
            }
            let worst = v.iter().map(|x| x.blast_ms + x.commit_ms + x.queue_ms).fold(0.0, f64::max);
            Some(format!("{} {} colpi, {} voxel tolti, peggiore {worst:.3} ms", r.label(), v.len(), v.iter().map(|x| x.gone).sum::<usize>()))
        })
        .collect::<Vec<_>>()
        .join(", ");
    let note = format!(
        "{}x{} vsync={}; {} colpi dalla vista {} ({per_round}): {touched} voxel toccati, {gone} tolti, {cells} celle; \
         modifica sul thread principale (colpo + commit + coda) media {m_avg:.3} ms, peggiore {m_max:.3} ms \
         (colpo {b_avg:.3}/{b_max:.3}, commit {c_avg:.3}/{c_max:.3}, coda {q_avg:.3}/{q_max:.3}); \
         caricamento sul thread di rendering {} frame, medio {u_avg:.3} ms, peggiore {u_max:.3} ms, {bricks_up} brick scritti; \
         brick vivi {} su {}; fps e ms sui {} frame dal primo colpo allo screenshot; vram = delta GPU totale (nvidia-smi), ram = working set di picco",
        cfg.window.width, cfg.window.height, cfg.window.vsync, shots.len(), s.view.name,
        up.len(), st.bricks_live, cfg.world.brick_capacity, run.samples.len()
    );
    info!("{} {}: {note}", cfg.measure.phase, cfg.measure.scenario);
    let row = format!(
        "{}\t{}\t{}\t{:.1}\t{worst:.2}\t{p99:.2}\t{vram}\t{ram}\t{note}\n",
        today(), cfg.measure.phase, cfg.measure.scenario, 1000.0 / avg.max(1e-6)
    );
    append_perf_row(&cfg.measure.perf_tsv, &row);
}

// ---- S3.3: the load test ----------------------------------------------------------------------------------------------

/// S3.3: rate_hz shots a second for duration_s, the camera orbiting; one row in perf.tsv, every frame in frames_tsv.
#[allow(clippy::too_many_arguments)]
fn load_test(
    mut commands: Commands,
    cfg: Res<SpikeConfig>,
    time: Res<Time>,
    diagnostics: Res<DiagnosticsStore>,
    vram_base: Res<VramBase>,
    mut rigs: Query<&mut camera::RtsCamera>,
    vox: Option<ResMut<Voxels>>,
    q: Res<render::UploadQueue>,
    mut log: ResMut<ShotLog>,
    mut el: ResMut<Elements>,
    mut run: ResMut<LoadRun>,
    (cut, unit_log): (Res<CutRun>, Option<Res<units::Units>>),
    mut exit: MessageWriter<AppExit>,
) {
    let Some(l) = cfg.load.as_ref().filter(|l| l.enabled) else { return };
    let Some(mut vox) = vox else { return };
    run.frame += 1;
    if let Some(at) = run.exit_at {
        // S4.7, the load test with a collapse: the cuts' row too before the exit.
        let cuts_on = cfg.cuts.as_ref().is_some_and(|c| c.enabled);
        if run.frame >= at && cfg.measure.exit_when_done && (!cuts_on || cut.done) {
            exit.write(AppExit::Success);
        }
        return;
    }
    if run.done {
        return;
    }
    if run.frame == 1 {
        run.rng = l.seed.max(1);
        run.bricks_peak = vox.world.bricks_in_use();
        q.0.lock().unwrap().frame_ms.clear();
    }
    // The camera: one turn round the focus over the test (held at the start during the warm-up).
    let now = time.elapsed_secs_f64();
    let t = run.t0.map(|t0| (now - t0) as f32).unwrap_or(0.0);
    for mut rig in &mut rigs {
        *rig = camera::RtsCamera {
            focus: Vec2::from(l.focus_m),
            yaw: (t / l.duration_s) * std::f32::consts::TAU,
            dist: l.dist_m,
        };
    }
    if run.frame <= cfg.measure.warmup_frames {
        return;
    }
    if run.t0.is_none() {
        // The elements' costs from the first measured frame on.
        el.frame_ms.clear();
        q.0.lock().unwrap().smoke_ms.clear();
    }
    let t0 = *run.t0.get_or_insert(now);
    let t = (now - t0) as f32;
    // Every shot due by now, each from a random side above a random point of the area.
    let before = log.shots.len();
    let vm = cfg.world.voxel_m;
    while (run.shots as f32) < (t * l.rate_hz).min(l.duration_s * l.rate_hz) {
        let x = l.area_lo_m[0] + run.next() * (l.area_hi_m[0] - l.area_lo_m[0]);
        let z = l.area_lo_m[1] + run.next() * (l.area_hi_m[1] - l.area_lo_m[1]);
        let side = run.next() * std::f32::consts::TAU;
        let round = if run.next() < l.he_share { Round::He } else { Round::Ap };
        let (ix, iz) = ((x / vm) as usize, (z / vm) as usize);
        let top = vox.world.heights[ix.min(vox.world.dims[0] - 1) + vox.world.dims[0] * iz.min(vox.world.dims[2] - 1)] as f32 * vm;
        let target = Vec3::new(x, top - 0.5, z);
        let from = target + Vec3::new(side.cos() * l.from_out_m, l.from_up_m, side.sin() * l.from_out_m);
        let ray = Ray3d { origin: from, direction: Dir3::new(target - from).unwrap_or(Dir3::NEG_Y) };
        if !fire(&cfg, &mut vox, ray, round, &mut log, &mut el) {
            run.misses += 1;
        }
        run.shots += 1;
    }
    // S3.6: the scripted events due by now, each fired straight down at its point.
    while let Some(ev) = l.event.get(run.events).filter(|e| e.at_s <= t) {
        let mut p = Vec3::from(ev.target_m);
        let top_at = |w: &voxel::VoxelWorld, x: f32, z: f32| -> (f32, u8) {
            let (ix, iz) = (((x / vm) as usize).min(w.dims[0] - 1), ((z / vm) as usize).min(w.dims[2] - 1));
            let h = w.heights[ix + w.dims[0] * iz] as i32;
            (h as f32 * vm, w.get(ix as i32, h - 1, iz as i32).0)
        };
        if ev.bank {
            let mut x = p.x;
            while x < cfg.world.size_m[0] - 1.0 && top_at(&vox.world, x, p.z).1 != materials::id::WATER {
                x += vm;
            }
            p.x = x - ev.bank_back_m;
            p.y = top_at(&vox.world, p.x, p.z).0;
            info!("{} event: the river's west edge at z {:.1} m is x {x:.2} m; the shell lands at x {:.2} m", cfg.measure.phase, p.z, p.x);
        }
        let from = p + Vec3::new(0.05, 60.0, 0.05);
        let ray = Ray3d { origin: from, direction: Dir3::new(p - Vec3::Y * 0.5 - from).unwrap_or(Dir3::NEG_Y) };
        let ok = fire(&cfg, &mut vox, ray, Round::parse(&ev.round), &mut log, &mut el);
        info!("{} event at {:.1} s: {} at {:.1?} m{}", cfg.measure.phase, t, ev.round, p.to_array(), if ok { "" } else { " (missed)" });
        run.events += 1;
    }
    run.fires_peak = run.fires_peak.max(el.fires.as_ref().map(|f| f.list.len()).unwrap_or(0));
    run.smoke_peak = run.smoke_peak.max(el.smoke.as_ref().map(|s| s.box_cells()).unwrap_or(0));
    let change: f64 = log.shots[before..].iter().map(|r| r.blast_ms + r.commit_ms + r.queue_ms).sum();
    let fired = (log.shots.len() - before) as u32;
    let gpu = opaque_gpu_ms(&diagnostics).unwrap_or(-1.0);
    let dt = time.delta().as_secs_f64() * 1000.0;
    // S5.2: the frames of a screenshot the cuts take (the fall of the tower; a 1080p read-back, 18-40 ms) are not the
    // scene's: the cuts' row leaves out the 10 after it, and so does this one now.
    let _ = &cut;
    if HARNESS_SKIP.load(std::sync::atomic::Ordering::Relaxed) > 0 {
        HARNESS_SKIP.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        run.shot_skipped += 1;
    } else {
        run.frames.push((dt, change, gpu, fired));
    }
    let live = vox.world.bricks_in_use();
    run.bricks_peak = run.bricks_peak.max(live);
    if t < l.duration_s {
        return;
    }

    run.done = true;
    if !l.screenshot.is_empty() {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(l.screenshot.clone()));
    }
    run.exit_at = Some(run.frame + 30);
    let stat = |v: &[f64]| -> (f64, f64, f64) {
        if v.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let mut s = v.to_vec();
        s.sort_by(f64::total_cmp);
        let p99 = s[((s.len() as f64 * 0.99).ceil() as usize).saturating_sub(1).min(s.len() - 1)];
        (s.iter().sum::<f64>() / s.len() as f64, p99, *s.last().unwrap())
    };
    let frame_ms: Vec<f64> = run.frames.iter().map(|f| f.0).collect();
    let (avg, p99, worst) = stat(&frame_ms);
    let over = frame_ms.iter().filter(|&&x| x > 16.6).count();
    // The change only over the frames that fired (the others cost nothing), and the uploads per frame that wrote.
    let change: Vec<f64> = run.frames.iter().filter(|f| f.3 > 0).map(|f| f.1).collect();
    let (c_avg, c_p99, c_max) = stat(&change);
    let gpu: Vec<f64> = run.frames.iter().map(|f| f.2).filter(|&g| g >= 0.0).collect();
    let (g_avg, g_p99, g_max) = stat(&gpu);
    let (up, bricks_up) = {
        let u = q.0.lock().unwrap();
        (u.frame_ms.clone(), u.bricks_written)
    };
    let (u_avg, u_p99, u_max) = stat(&up);
    let shots = &log.shots;
    let he = shots.iter().filter(|r| r.round == Round::He).count();
    let ap = shots.iter().filter(|r| r.round == Round::Ap).count();
    let gone: usize = shots.iter().map(|r| r.gone).sum();
    let live = vox.world.bricks_in_use();
    let vram = match (vram_base.0, vram_used_mb()) {
        (Some(a), Some(b)) => format!("{}", b.saturating_sub(a)),
        _ => "-".into(),
    };
    let ram = format!("{:.0}", peak_ram_bytes() as f64 / 1048576.0);
    let budget = if c_max + u_max <= 2.0 { "dentro" } else { "fuori" };
    let note = format!(
        "{}x{} vsync={}; {} colpi in {:.0} s ({he} HE, {ap} AP, {} altri, {} a vuoto), {gone} voxel tolti, seme {}; \
         frame sopra 16,6 ms: {over}; modifica sul thread principale nei frame con colpi media {c_avg:.3} ms, p99 {c_p99:.3}, peggiore {c_max:.3}; \
         caricamento sul thread di rendering media {u_avg:.3} ms, p99 {u_p99:.3}, peggiore {u_max:.3} su {} frame, {bricks_up} brick scritti; \
         peggiore modifica + peggiore caricamento {:.3} ms: budget 2 ms {budget}; GPU passo opaco media {g_avg:.2} ms, p99 {g_p99:.2}, peggiore {g_max:.2}; \
         brick vivi {live} (picco {}) su {}; frame per frame in {}; vram = delta GPU totale (nvidia-smi), ram = working set di picco",
        cfg.window.width, cfg.window.height, cfg.window.vsync, run.shots, l.duration_s, shots.len() - he - ap, run.misses, l.seed,
        up.len(), c_max + u_max, run.bricks_peak, cfg.world.brick_capacity, l.frames_tsv
    );
    // S3.6: what fire, water and smoke cost per frame on the main thread, and the smoke's writes on the render thread.
    let note = if l.event.is_empty() && el.smoke.as_ref().is_none_or(|s| s.sources.is_empty() && s.bx.is_none()) {
        note
    } else {
        let col = |f: fn(&(f64, f64, f64, f64)) -> f64| -> Vec<f64> { el.frame_ms.iter().map(f).collect() };
        let (f_avg, f_p99, f_max) = stat(&col(|x| x.0));
        let (w_avg, w_p99, w_max) = stat(&col(|x| x.1));
        let (k_avg, k_p99, k_max) = stat(&col(|x| x.2));
        let (s_avg, s_p99, s_max) = stat(&col(|x| x.3));
        let (a_avg, a_p99, a_max) = stat(&col(|x| x.0 + x.1 + x.2 + x.3));
        let su = q.0.lock().unwrap().smoke_ms.clone();
        let (su_avg, su_p99, su_max) = stat(&su);
        let filled = el.water.as_ref().map(|w| w.filled).unwrap_or(0);
        let pending = el.water.as_ref().map(|w| w.pending()).unwrap_or(0);
        let los = match (l.los_m, el.smoke.as_ref(), cfg.smoke.as_ref()) {
            (Some([a, b]), Some(s), Some(sc)) => {
                // y is the height above the ground at each end.
                let ground = |p: [f32; 3]| {
                    let w = &vox.world;
                    let (ix, iz) = (((p[0] / vm) as usize).min(w.dims[0] - 1), ((p[2] / vm) as usize).min(w.dims[2] - 1));
                    [p[0], p[1] + w.heights[ix + w.dims[0] * iz] as f32 * vm, p[2]]
                };
                let (a, b) = (ground(a), ground(b));
                let od = s.optical_depth(Vec3::from(a), Vec3::from(b));
                format!("; linea di vista {:?}-{:?} m: {od:.1} densità x m, {}", a, b, if s.blocks(sc, Vec3::from(a), Vec3::from(b)) { "bloccata" } else { "libera" })
            }
            _ => String::new(),
        };
        let budget = if a_max <= 1.5 { "dentro" } else { "fuori" };
        format!(
            "{note}; S3.6 eventi {} di {}; fuoco media {f_avg:.3} ms, p99 {f_p99:.3}, peggiore {f_max:.3} (picco {} fuochi, {} voxel bruciati); \
             acqua media {w_avg:.3}, p99 {w_p99:.3}, peggiore {w_max:.3} ({filled} voxel riempiti, {pending} in attesa); \
             commit + coda degli elementi media {k_avg:.3}, p99 {k_p99:.3}, peggiore {k_max:.3}; \
             fumo media {s_avg:.3}, p99 {s_p99:.3}, peggiore {s_max:.3} (scatola di picco {} celle); \
             i tre insieme media {a_avg:.3}, p99 {a_p99:.3}, peggiore {a_max:.3}: budget 1,5 ms {budget}; \
             scrittura del fumo sul thread di rendering media {su_avg:.3}, p99 {su_p99:.3}, peggiore {su_max:.3} su {} frame{los}",
            run.events, l.event.len(), run.fires_peak, el.burnt, run.smoke_peak, su.len()
        )
    };
    // S5.1: what the units did and cost.
    let note = match unit_log.as_ref() {
        Some(u) => format!("{note}; {}", u.summary()),
        None => note,
    };
    let note = if run.shot_skipped > 0 { format!("{note}; {} frame tolti per gli screenshot e la chiusura della riga dei tagli (nvidia-smi)", run.shot_skipped) } else { note };
    info!("{} {}: fps {:.1}, worst {worst:.2} ms, p99 {p99:.2} ms; {note}", cfg.measure.phase, cfg.measure.scenario, 1000.0 / avg);
    let row = format!(
        "{}\t{}\t{}\t{:.1}\t{worst:.2}\t{p99:.2}\t{vram}\t{ram}\t{note}\n",
        today(), cfg.measure.phase, cfg.measure.scenario, 1000.0 / avg.max(1e-6)
    );
    append_perf_row(&cfg.measure.perf_tsv, &row);
    let mut tsv = String::from("frame\tframe_ms\tmodifica_ms\tgpu_opaco_ms\tcolpi\n");
    for (i, f) in run.frames.iter().enumerate() {
        tsv.push_str(&format!("{i}\t{:.3}\t{:.3}\t{:.3}\t{}\n", f.0, f.1, f.2, f.3));
    }
    if let Err(e) = fs::write(&l.frames_tsv, tsv) {
        warn!("cannot write {}: {e}", l.frames_tsv);
    }
}

/// UTC date as YYYY-MM-DD without extra crates (the TSV column is data_utc).
// ---- S4.1: the collapse solver ------------------------------------------------------------------------------------------

/// Mean, 99th percentile and worst of a list of ms (zeros for an empty list).
fn stats3(v: &[f64]) -> (f64, f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let p99 = s[((s.len() as f64 * 0.99).ceil() as usize).saturating_sub(1).min(s.len() - 1)];
    (s.iter().sum::<f64>() / s.len() as f64, p99, *s.last().unwrap())
}

/// Copies the world's height map into the camera's over the voxel box [lo, hi).
fn sync_heights(world: &voxel::VoxelWorld, hm: &mut camera::HeightMap, lo: IVec3, hi: IVec3) {
    let (x0, x1) = (lo.x.max(0) as usize, (hi.x.max(0) as usize).min(world.dims[0]));
    let (z0, z1) = (lo.z.max(0) as usize, (hi.z.max(0) as usize).min(world.dims[2]));
    for z in z0..z1 {
        for x in x0..x1 {
            hm.h[x + hm.nx * z] = world.heights[x + world.dims[0] * z];
        }
    }
}

/// Every frame, after the shots: applies the analyses that finished (dust for the crumbs; S4.5: the parts of a
/// detached component queued for birth), then gives birth to the parts waiting, from the bottom up, inside the one cap
/// of the frame's edits (S4-SOLVER.md sections 6 and 10). The commit and the next analyses are `commit_world`'s.
#[allow(clippy::too_many_arguments)]
fn collapse_update(
    cfg: Res<SpikeConfig>,
    vox: Option<ResMut<Voxels>>,
    col: Option<ResMut<collapse::Collapse>>,
    phys: Option<ResMut<physics::Phys>>,
    mut el: ResMut<Elements>,
    mut blog: ResMut<BirthLog>,
    settler: Option<Res<Settler>>,
) {
    let (Some(mut vox), Some(mut col)) = (vox, col) else { return };
    // S4.6: the rubble of each material, for half of what the statics fail.
    let rubble: Option<Vec<u8>> = settler.map(|s| s.rubble.clone());
    let (vox, col, el) = (&mut *vox, &mut *col, &mut *el);
    let mut phys = phys;
    let pieces = phys.is_some();
    let vm = cfg.world.voxel_m;
    // Takes a part out (dust) or queues its births, puffs the dust, marks the boxes; returns the voxels and ms.
    let take = |vox: &mut Voxels, col: &mut collapse::Collapse, el: &mut Elements, phys: &mut Option<ResMut<physics::Phys>>, a: &collapse::Analysis, part: collapse::Part| {
        let t0 = Instant::now();
        let out = collapse::apply(&mut vox.world, &mut col.zones, a, &col.cfg, part, pieces);
        // S4.6: half of what the statics failed is poured as rubble under where it was (S4-SOLVER.md section 5).
        if let (Some(rub), false) = (rubble.as_ref(), out.crushed.is_empty()) {
            let n = out.crushed.len() as i32;
            let c = out.crushed.iter().fold(IVec3::ZERO, |a, (p, _)| a + *p) / n;
            let top = out.crushed.iter().map(|(p, _)| p.y).max().unwrap_or(c.y);
            let mats: Vec<u8> = out.crushed.iter().map(|&(_, m)| if rub[m as usize] != 0 { rub[m as usize] } else { m }).collect();
            let r = col.cfg.heap_r;
            let tile = (col.cfg.rubble_tile_m / vm).round().max(1.0) as i32;
            settle::claim(&mut col.zones, IVec3::new(c.x - r, top - 64, c.z - r), IVec3::new(c.x + r + 1, top, c.z + r + 1));
            let (lo, hi, placed) = settle::pour(&mut vox.world, &mut col.zones, tile, c.x, top, c.z, &mats, r);
            if placed > 0 {
                vox.dirty = true;
                vox.boxes.push((lo, hi));
                if let Some(w) = el.water.as_mut() {
                    w.touch(lo - IVec3::ONE, hi + IVec3::ONE);
                }
            }
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        vox.edit_ms += ms;
        let queued = out.births.len();
        let t = col.t;
        col.births.extend(out.births.into_iter().map(|r| (r, t, 0)));
        if out.removed > 0 {
            vox.dirty = true;
            vox.boxes.push((out.lo, out.hi));
            if let Some(p) = phys.as_mut() {
                p.note_box(out.lo, out.hi);
            }
            if let Some(w) = el.water.as_mut() {
                w.touch(out.lo - IVec3::ONE, out.hi + IVec3::ONE);
            }
            if let Some(s) = el.smoke.as_mut() {
                for p in &out.puffs {
                    s.puff(*p * vm, col.cfg.dust_amount);
                }
            }
        }
        if out.removed > 0 || queued > 0 {
            let what = match part {
                collapse::Part::Loose => format!("{} componenti staccati dal danno ({} pezzi, {} briciole)", a.components.len(), out.pieces, out.dust),
                collapse::Part::Statics => format!("{} voxel cedono per la statica, {} componenti rimasti senza appoggio", out.failed, a.fallen.len()),
            };
            info!(
                "crollo in {}: {what}, {} voxel in polvere, {queued} pezzi in coda per nascere; copia {:.3} ms, analisi {:.3} ms (giri {:?}), applicazione {ms:.3} ms",
                col.zones.list[a.zone].zone.name, out.removed, a.copy_ms, a.analysis_ms, a.round_ms
            );
        }
        (out.removed, ms)
    };
    // The creaks that are over fall now.
    for a in col.ripe() {
        let (removed, ms) = take(vox, col, el, &mut phys, &a, collapse::Part::Statics);
        let mut rec = collapse::JobRec::of(&a, col.t, true);
        (rec.removed, rec.apply_ms, rec.what) = (removed, ms, "fell");
        col.log.push(rec);
    }
    for a in col.collect() {
        let (removed, ms) = take(vox, col, el, &mut phys, &a, collapse::Part::Loose);
        let mut rec = collapse::JobRec::of(&a, col.t, true);
        (rec.removed, rec.apply_ms) = (removed, ms);
        match col.statics_step(a) {
            collapse::Next::Stands | collapse::Next::Wait => {}
            collapse::Next::Creak(puffs) => {
                rec.what = "creak";
                info!("{} scricchiola: {} voxel stanno per cedere", col.zones.list[rec.zone].zone.name, rec.failed);
                if let Some(s) = el.smoke.as_mut() {
                    for p in puffs {
                        s.puff((p.as_vec3() + Vec3::splat(0.5)) * vm, col.cfg.dust_amount * 0.5);
                    }
                }
            }
            collapse::Next::Fall(a) => {
                let (r2, ms2) = take(vox, col, el, &mut phys, &a, collapse::Part::Statics);
                rec.removed += r2;
                rec.apply_ms += ms2;
                rec.what = "fell";
            }
        }
        col.log.push(rec);
    }
    // S4.5: the births, oldest first (a component's parts from the bottom up), while the frame's edits stay
    // commit_reserve_ms under the cap; one that waited birth_late_s goes anyway (one a frame). Each waits up to
    // birth_wait_frames for the physics tiles under its box.
    let Some(phys) = phys.as_mut() else { return };
    let cc = col.cfg.clone();
    let room = (cc.edit_cap_ms - cc.commit_reserve_ms) as f64;
    let mut born = 0;
    while let Some((r, tq, waited)) = col.births.front_mut() {
        let late = col.t - *tq > cc.birth_late_s;
        if vox.edit_ms >= room && !(late && born == 0) {
            break;
        }
        let (lo_m, hi_m) = (r.lo.as_vec3() * vm, (r.lo + r.size).as_vec3() * vm);
        if *waited < cc.birth_wait_frames && !phys.tiles_ready(lo_m, hi_m) {
            phys.want_boxes.push((lo_m, hi_m));
            *waited += 1;
            break;
        }
        let (r, _, _) = col.births.pop_front().unwrap();
        let t0 = Instant::now();
        let b = collapse::take_piece(&mut vox.world, &r, &col.params.w);
        if b.count == 0 {
            continue;
        }
        col.zones.list[r.zone].removed += b.count;
        vox.dirty = true;
        vox.boxes.push((b.lo, b.hi));
        phys.note_box(b.lo, b.hi);
        if let Some(w) = el.water.as_mut() {
            w.touch(b.lo - IVec3::ONE, b.hi + IVec3::ONE);
        }
        let size = r.size.as_vec3();
        let boxes: Vec<(Vec3, Vec3)> =
            r.boxes.iter().map(|&(a, c)| (((a + c).as_vec3() * 0.5 - size * 0.5) * vm, (c - a).as_vec3() * 0.5 * vm)).collect();
        let pos = (r.lo.as_vec3() + size * 0.5) * vm;
        let kg = b.weight * phys.cfg.kg_per_weight;
        let i = phys.spawn_piece(pos, Quat::IDENTITY, &boxes, size * 0.5 * vm, kg, b.mat, Vec3::ZERO, Some((b.lo.as_vec3() * vm, b.hi.as_vec3() * vm)));
        phys.pieces[i].vol = Some(b.bytes);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        vox.edit_ms += ms;
        blog.births.push((ms, b.count, r.size, r.boxes.len(), r.res));
        born += 1;
        info!(
            "nasce un pezzo in {}: {} voxel, volume {}, {} scatole (risoluzione {}), {:.0} kg, {ms:.3} ms",
            col.zones.list[r.zone].zone.name, b.count, r.size, r.boxes.len(), r.res, kg
        );
    }
    blog.this_frame += born;
}

/// S4.5: the frame's one commit and upload (S4-SOLVER.md section 10), after every edit of the frame: shots, births,
/// dust, fire and water. The height map follows the boxes; the commit's ms go to the frame's last shot, to the
/// elements' row and to the load test's row. Then the physics and the solver see the frame's edits: the live tiles
/// they touch are queued again, the zones are marked and the analyses due start.
#[allow(clippy::too_many_arguments)]
fn commit_world(
    time: Res<Time>,
    vox: Option<ResMut<Voxels>>,
    q: Res<render::UploadQueue>,
    hm: Option<ResMut<camera::HeightMap>>,
    col: Option<ResMut<collapse::Collapse>>,
    phys: Option<ResMut<physics::Phys>>,
    mut log: ResMut<ShotLog>,
    mut el: ResMut<Elements>,
    mut load: ResMut<LoadRun>,
    mut blog: ResMut<BirthLog>,
) {
    let (Some(mut vox), Some(mut hm)) = (vox, hm) else { return };
    let vox = &mut *vox;
    if vox.dirty {
        let t0 = Instant::now();
        let cells = vox.world.commit();
        let t1 = Instant::now();
        render::queue_changed(&mut vox.world, vox.atlas, &q);
        let t2 = Instant::now();
        for (lo, hi) in std::mem::take(&mut vox.boxes) {
            sync_heights(&vox.world, &mut hm, lo, hi);
        }
        let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1000.0;
        let (c_ms, q_ms) = (ms(t0, t1), ms(t1, t2));
        // S4.8: EDIT_LOG=1 prints every commit over 2 ms with what the frame did.
        if c_ms + q_ms > 2.0 && std::env::var("EDIT_LOG").is_ok() {
            eprintln!(
                "commit lento: commit {c_ms:.2} ms ({cells} celle), coda {q_ms:.2} ms, modifiche prima {:.2} ms, nascite {}, scatole {}",
                vox.edit_ms, blog.this_frame, vox.boxes.len()
            );
        }
        if let Some(i) = vox.last_shot {
            let r = &mut log.shots[i];
            (r.commit_ms, r.queue_ms, r.cells) = (c_ms, q_ms, cells);
            if let Some(f) = load.frames.last_mut()
                && f.3 > 0
            {
                f.1 += c_ms + q_ms;
            }
        }
        if vox.el_changed
            && let Some(f) = el.frame_ms.last_mut()
        {
            f.2 = c_ms + q_ms;
        }
        vox.edit_ms += ms(t0, Instant::now());
        let n = blog.this_frame;
        blog.frames.push((vox.edit_ms, c_ms + q_ms, n));
    }
    (vox.edit_ms, vox.dirty, vox.last_shot, vox.el_changed, blog.this_frame) = (0.0, false, None, false, 0);
    if let Some(mut p) = phys {
        p.note_edits(&vox.world, 0);
    }
    match col {
        Some(mut c) => {
            c.dispatch(&mut vox.world, time.delta_secs().min(0.1));
        }
        None => vox.world.edits.clear(),
    }
}

/// S4.3: every frame, before the collapse solver takes the frame's edits: queues again the live tiles they touch, steps
/// the physics (with its tiles), and moves the pieces' cubes (spawning the new ones, despawning those taken out).
#[allow(clippy::too_many_arguments)]
fn physics_update(
    mut commands: Commands,
    cfg: Res<SpikeConfig>,
    time: Res<Time>,
    vox: Option<Res<Voxels>>,
    phys: Option<ResMut<physics::Phys>>,
    assets: Option<ResMut<PieceAssets>>,
    mut cubes: Query<&mut Transform, With<PieceMesh>>,
    mut frame: ResMut<PhysFrame>,
    mut meshes: ResMut<Assets<Mesh>>,
    q: Res<render::UploadQueue>,
    warm: Query<Entity, With<PieceWarm>>,
) {
    let (Some(vox), Some(mut phys), Some(mut assets)) = (vox, phys, assets) else { return };
    if !phys.pieces.is_empty() {
        for e in &warm {
            commands.entity(e).despawn();
        }
    }
    let (phys, assets) = (&mut *phys, &mut *assets);
    let w = &vox.world;
    let vm = cfg.world.voxel_m;
    // The safety net's ground: the top of the column's natural voxels; off the map, everything is under it.
    let ground = |x: f32, z: f32| {
        let (ix, iz) = ((x / vm).floor() as i64, (z / vm).floor() as i64);
        if ix < 0 || iz < 0 || ix >= w.dims[0] as i64 || iz >= w.dims[2] as i64 {
            return f32::MAX;
        }
        natural_top(w, ix as i32, iz as i32) as f32 * vm
    };
    frame.0 = phys.update(w, time.delta_secs().min(0.1), time.elapsed_secs(), &ground);
    if std::env::var("PIECE_LOG").is_ok() && phys.step % 30 == 0 {
        for i in 0..phys.pieces.len() {
            let (pos, rot) = phys.pose(i);
            let b = &phys.w.bodies[phys.pieces[i].h];
            eprintln!("piece {i} step {} pos {pos:.2?} tilt {:.1} vel {:.2?} sleep {} mass {:.0} com {:.2?} tiles {}", phys.step, (rot * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees(), b.linvel(), b.is_sleeping(), b.mass(), b.center_of_mass(), phys.solid_tiles());
        }
    }
    for (e, slot) in phys.gone.drain(..) {
        if let Some(e) = e {
            commands.entity(e).despawn();
        }
        if let (Some(s), Some(v)) = (slot, assets.vox.as_mut()) {
            v.atlas.give(s);
        }
    }
    // S4.4: the table of the pieces drawn as voxels, rewritten whole every frame (1296 rows of 80 bytes).
    let mut table = assets.vox.as_ref().map(|_| vec![0u8; (render::PIECE_ROW * render::PIECE_SLOTS * 16) as usize]);
    let mut vols = Vec::new();
    for i in 0..phys.pieces.len() {
        let (pos, rot) = phys.pose(i);
        let p = &mut phys.pieces[i];
        let size = (p.half * 2.0 / vm).round().max(Vec3::ONE);
        if p.entity.is_none()
            && let Some(v) = assets.vox.as_mut()
        {
            // S4.4: a slot of the atlas, its volume (S4.4: the block's material, whole) and a box with its uv.
            let su = size.as_uvec3();
            let Some(s) = v.atlas.take(su.max_element()) else {
                warn!("pieces' atlas full: a piece of {su} is not drawn");
                p.entity = Some(commands.spawn_empty().id());
                continue;
            };
            p.draw = Some(s);
            // S4.5: a piece born from the world brings its own volume. The rain's blocks are whole boxes of one
            // material: a few voxels of the outer layer are chipped off and a few cracked, so the voxels show.
            // S4.6: the piece keeps its volume (it breaks and is set down from it).
            let own = p.vol.clone();
            let mut bytes = vec![0u8; 2 * (su.x * su.y * su.z) as usize];
            let mut h = 0x9E37_79B9u32 ^ s.wrapping_mul(2_654_435_761);
            for z in 0..su.z * own.is_none() as u32 {
                for y in 0..su.y {
                    for x in 0..su.x {
                        h ^= h << 13;
                        h ^= h >> 17;
                        h ^= h << 5;
                        let outer = x == 0 || y == 0 || z == 0 || x + 1 == su.x || y + 1 == su.y || z + 1 == su.z;
                        let i = 2 * (x + su.x * (y + su.y * z)) as usize;
                        if outer && su.min_element() > 2 && h % 100 < 18 {
                            continue;
                        }
                        bytes[i] = p.mat;
                        bytes[i + 1] = if h % 100 > 92 { 200 } else { 0 };
                    }
                }
            }
            vols.push((render::piece_slot(s).0, su, own.unwrap_or(bytes)));
            let mesh = v.meshes[s as usize]
                .get_or_insert_with(|| {
                    let mut m = Mesh::from(Cuboid::new(1.0, 1.0, 1.0));
                    let k = m.count_vertices();
                    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[s as f32, 0.0]; k]);
                    meshes.add(m)
                })
                .clone();
            p.entity = Some(
                commands
                    .spawn((
                        Mesh3d(mesh),
                        MeshMaterial3d(v.mat.clone()),
                        Transform { translation: pos, rotation: rot, scale: size * vm },
                        NotShadowCaster,
                        NotShadowReceiver,
                        PieceMesh,
                    ))
                    .id(),
            );
        }
        if let (Some(s), Some(t)) = (p.draw, table.as_mut()) {
            // local = R^T (world - pos) / vm + size / 2: row k is the piece's axis k over vm.
            let mut row = [0f32; 20];
            for (k, axis) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
                let r = rot * axis / vm;
                row[4 * k..4 * k + 4].copy_from_slice(&[r.x, r.y, r.z, -r.dot(pos) + size[k] * 0.5]);
            }
            let corner = render::piece_slot(s).0.as_vec3();
            row[12..16].copy_from_slice(&[corner.x, corner.y, corner.z, 0.0]);
            row[16..20].copy_from_slice(&[size.x, size.y, size.z, 0.0]);
            let o = (s * render::PIECE_ROW * 16) as usize;
            for (j, f) in row.iter().enumerate() {
                t[o + 4 * j..o + 4 * j + 4].copy_from_slice(&f.to_le_bytes());
            }
        }
        match p.entity {
            Some(e) => {
                if let Ok(mut t) = cubes.get_mut(e) {
                    t.translation = pos;
                    t.rotation = rot;
                }
            }
            None => {
                let mat = assets.mats[p.mat as usize].clone().unwrap_or_else(|| assets.mats[17].clone().expect("CONC"));
                p.entity = Some(
                    commands
                        .spawn((
                            Mesh3d(assets.mesh.clone()),
                            MeshMaterial3d(mat),
                            Transform { translation: pos, rotation: rot, scale: p.half * 2.0 },
                            NotShadowCaster,
                            PieceMesh,
                        ))
                        .id(),
                );
            }
        }
    }
    if let Some(t) = table {
        let mut u = q.0.lock().unwrap();
        u.piece_table = Some(t);
        u.piece_vols.extend(vols);
    }
}

/// S4.6: the pieces being set down, the regulator, and what the impacts, breaks, craters and set-downs did (the test's
/// row reads it).
#[derive(Resource, Default)]
struct Settler {
    downs: Vec<settle::SetDown>,
    /// Per material id: bends rather than shatters (FMBEND: blocks twice the side); its rubble (0: itself).
    bend: Vec<bool>,
    rubble: Vec<u8>,
    family: u32,
    seed: u64,
    /// The rubble threshold now (collapse_block, doubled by the regulator), the ms of the last 10 physics steps, when
    /// the regulator last moved, how many times it doubled, how many pieces it set down.
    min_block: u32,
    step_ms: std::collections::VecDeque<f64>,
    last_reg: f32,
    regulated: u32,
    forced_reg: u32,
    /// Impacts seen, left out for the cap, app seconds of the last one.
    impacts: u32,
    dropped: u32,
    last_impact_t: Option<f32>,
    /// Each break: ms, blocks, side, rubble voxels, speed. Each crater: ms, voxels gone, radius m. Each set-down: ms
    /// in all, voxels written, crushed, slices, forced, seconds from its start to the piece taken out.
    breaks: Vec<(f64, usize, i32, usize, f32)>,
    craters: Vec<(f64, u32, f32)>,
    set_downs: Vec<(f64, u32, usize, u32, bool, f32)>,
    slice_ms: Vec<f64>,
    /// Rubble voxels poured, blocks turned to rubble by the caps, set-down pieces taken out before the tiles held them
    /// (after hold_wait_s), app seconds of the last piece taken out, ms of this system a frame it worked.
    poured: usize,
    /// Tiny pieces poured as rubble when they came to rest.
    tiny: u32,
    capped: usize,
    held_late: u32,
    last_down_t: f32,
    frame_ms: Vec<f64>,
}

/// S4.6: a block of a broken piece as a piece of its own: its boxes, the parent's pose moved to the block's centre, the
/// velocity of that point and the parent's spin.
#[allow(clippy::too_many_arguments)]
fn spawn_block(phys: &mut physics::Phys, blk: settle::Block, psize: IVec3, pos: Vec3, rot: Quat, motion: (Vec3, Vec3, Vec3), vm: f32, max_boxes: usize) -> usize {
    let occ: Vec<bool> = blk.bytes.chunks_exact(2).map(|q| voxel::solid(q[0])).collect();
    let (boxes, _) = collapse::part_boxes(&occ, blk.size, max_boxes);
    let size = blk.size.as_vec3();
    let boxes: Vec<(Vec3, Vec3)> = boxes.iter().map(|&(a, c)| (((a + c).as_vec3() * 0.5 - size * 0.5) * vm, (c - a).as_vec3() * 0.5 * vm)).collect();
    let local = blk.lo.as_vec3() + size * 0.5 - psize.as_vec3() * 0.5;
    let at = pos + rot * (local * vm);
    let (lin, ang, com) = motion;
    let kg = blk.weight * phys.cfg.kg_per_weight;
    let i = phys.spawn_piece(at, rot, &boxes, size * 0.5 * vm, kg, blk.mat, lin + ang.cross(at - com), None);
    phys.set_angvel(i, ang);
    let p = &mut phys.pieces[i];
    p.vol = Some(blk.bytes);
    p.world = true;
    i
}

/// The rubble a material turns into (itself when it has none).
fn rubble_of(st: &Settler, m: u8) -> u8 {
    if st.rubble[m as usize] != 0 { st.rubble[m as usize] } else { m }
}

/// S4.6 (S4-SOLVER.md sections 8, 9 and 10), after the physics: the frame's impacts break the pieces near the point
/// and dig craters; the pieces asleep, awake longer than max_life_s or picked by the regulator are set down into the
/// world in slices; a piece set down is taken out once the tiles under it hold what it wrote. All under the frame's
/// one cap, after the shots and the births.
#[allow(clippy::too_many_arguments)]
fn settle_update(
    cfg: Res<SpikeConfig>,
    time: Res<Time>,
    vox: Option<ResMut<Voxels>>,
    col: Option<ResMut<collapse::Collapse>>,
    phys: Option<ResMut<physics::Phys>>,
    st: Option<ResMut<Settler>>,
    pf: Res<PhysFrame>,
    mut el: ResMut<Elements>,
) {
    let (Some(mut vox), Some(mut col), Some(mut phys), Some(mut st)) = (vox, col, phys, st) else { return };
    let (vox, col, phys, st, el) = (&mut *vox, &mut *col, &mut *phys, &mut *st, &mut *el);
    let cc = col.cfg.clone();
    let vm = cfg.world.voxel_m;
    let now = time.elapsed_secs();
    let room = (cc.edit_cap_ms - cc.commit_reserve_ms) as f64;
    let t_sys = Instant::now();
    let tile = (cc.rubble_tile_m / vm).round().max(1.0) as i32;
    // The regulator (section 10): the mean ms of the last 10 physics steps. S4.8: it was the mean of the last 30 frames,
    // and at 280 fps four frames in five run no step: the mean stayed under a third of a step and the regulator never
    // moved, with steps of 3-4.6 ms at 250 pieces awake. It acts on the frames that step.
    let stepped = pf.0.steps > 0;
    if stepped {
        st.step_ms.push_back(pf.0.step_ms / pf.0.steps as f64);
        if st.step_ms.len() > 10 {
            st.step_ms.pop_front();
        }
    }
    let mean = st.step_ms.iter().sum::<f64>() / st.step_ms.len().max(1) as f64;
    let mut force = 0;
    if mean > cc.regulator_ms && stepped {
        force = cc.regulator_set_downs;
        if now - st.last_reg > 1.0 {
            st.min_block = (st.min_block * 2).min(cc.collapse_block * 16);
            st.last_reg = now;
            st.regulated += 1;
        }
    } else if mean < cc.regulator_ms * 0.5 && st.min_block > cc.collapse_block && now - st.last_reg > 2.0 {
        st.min_block = (st.min_block / 2).max(cc.collapse_block);
        st.last_reg = now;
    }
    // The impacts (section 8): a crater where a heavy piece hits the world, then the break near the point.
    let mut seen = std::collections::HashSet::new();
    let impacts = std::mem::take(&mut phys.impacts);
    for imp in impacts {
        if !seen.insert(imp.h) {
            continue;
        }
        st.impacts += 1;
        st.last_impact_t = Some(now);
        let Some(i) = phys.index_of(imp.h) else { continue };
        if phys.pieces[i].fixed {
            continue;
        }
        if vox.edit_ms >= room {
            st.dropped += 1;
            continue;
        }
        let Some(vol) = phys.pieces[i].vol.clone() else { continue };
        let t0 = Instant::now();
        let n = settle::count(&vol);
        if imp.on_tile
            && n >= cc.crater_min
            && imp.v > cc.crater_v
            && let (Some(dc), Some(sh)) = (cfg.damage.as_ref(), cfg.shell.as_ref())
        {
            let r_m = (cc.collapse_impact * (n as f32 * vm.powi(3)).cbrt() * imp.v / 7.0).min(cc.crater_max_m);
            let c = imp.at / vm;
            let out = damage::he_sphere(&mut vox.world, &vox.props, dc, c, r_m / vm, damage::strength(dc, sh.dmg));
            let r = Vec3::splat(r_m / vm + 1.0);
            let (lo, hi) = ((c - r).floor().as_ivec3(), (c + r).ceil().as_ivec3());
            vox.dirty = true;
            vox.boxes.push((lo, hi));
            if let Some(w) = el.water.as_mut() {
                w.touch(lo, hi);
            }
            if let Some(s) = el.smoke.as_mut() {
                s.puff(imp.at, cc.dust_amount);
            }
            st.craters.push((t0.elapsed().as_secs_f64() * 1000.0, out.gone as u32, r_m));
            info!("cratere d'urto a {:.1?} m: {n} voxel a {:.1} m/s, raggio {r_m:.2} m, {} voxel tolti", imp.at.to_array(), imp.v, out.gone);
        }
        let p = &phys.pieces[i];
        let size = (p.half * 2.0 / vm).round().as_ivec3().max(IVec3::ONE);
        let mut side = settle::block_side(cc.collapse_chunk, imp.v, cc.break_side_min, cc.break_side_max);
        if st.bend[p.mat as usize] {
            side *= 2;
        }
        // A block of a break breaks again only if it is more than twice the side it was broken with.
        if p.broken == 0 || size.max_element() > 2 * p.broken {
            let (pos, rot) = phys.pose(i);
            let at = rot.inverse() * (imp.at - pos) / vm + size.as_vec3() * 0.5;
            st.seed += 1;
            let bc = settle::BreakCfg {
                side,
                radius: (cc.break_r_s * imp.v).max(cc.break_r_min_m) / vm,
                max_blocks: cc.break_blocks,
                frac: cc.collapse_frac,
                min_block: st.min_block,
                seed: cc.creak_seed ^ st.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            };
            let b = settle::break_at(&vol, size, at, &bc, &col.params.w);
            if !b.blocks.is_empty() || !b.rubble.is_empty() {
                let motion = phys.motion(i);
                let parent = phys.pieces[i].broken;
                let old = phys.remove_piece(i);
                phys.gone.push((old.entity, old.draw));
                st.family += 1;
                let fam = st.family;
                // The caps: awake pieces and the atlas's slots; beyond them a block is rubble.
                let room_pieces = cc.awake_cap.saturating_sub(phys.awake()).min((render::PIECE_SLOTS as usize).saturating_sub(phys.pieces.len() + 1));
                let mut rubble = b.rubble;
                let nb = b.blocks.len();
                for (k, blk) in b.blocks.into_iter().enumerate() {
                    if k >= room_pieces {
                        st.capped += 1;
                        rubble.extend(blk.bytes.chunks_exact(2).filter(|q| voxel::solid(q[0])).map(|q| q[0]));
                        continue;
                    }
                    let j = spawn_block(phys, blk, size, pos, rot, motion, vm, cc.max_boxes);
                    phys.pieces[j].broken = side;
                    phys.set_kin(j, fam, cc.kin_steps);
                }
                if let Some(r) = b.rest {
                    let j = spawn_block(phys, r, size, pos, rot, motion, vm, cc.max_boxes);
                    phys.pieces[j].broken = parent;
                    phys.set_kin(j, fam, cc.kin_steps);
                }
                let rm: Vec<u8> = rubble.iter().map(|&m| rubble_of(st, m)).collect();
                let c = (imp.at / vm).floor().as_ivec3();
                let r = IVec3::new(cc.heap_r, 0, cc.heap_r);
                settle::claim(&mut col.zones, c - r - IVec3::Y * 64, c + r + IVec3::ONE);
                let (lo, hi, placed) = settle::pour(&mut vox.world, &mut col.zones, tile, c.x, c.y, c.z, &rm, cc.heap_r);
                st.poured += placed;
                if placed > 0 {
                    vox.dirty = true;
                    vox.boxes.push((lo, hi));
                    if let Some(w) = el.water.as_mut() {
                        w.touch(lo - IVec3::ONE, hi + IVec3::ONE);
                    }
                }
                if let Some(s) = el.smoke.as_mut() {
                    s.puff(imp.at, cc.dust_amount * 0.5);
                }
                st.breaks.push((t0.elapsed().as_secs_f64() * 1000.0, nb, side, rm.len(), imp.v));
                info!(
                    "rottura a {:.1?} m, {:.1} m/s ({}): pezzo di {n} voxel, {nb} blocchi di lato {side}, {} voxel in macerie, {:.3} ms",
                    imp.at.to_array(), imp.v, if imp.on_tile { "sul mondo" } else { "su un pezzo" }, rm.len(), t0.elapsed().as_secs_f64() * 1000.0
                );
            }
        }
        vox.edit_ms += t0.elapsed().as_secs_f64() * 1000.0;
    }
    // The set-downs to start (section 9): asleep, awake longer than max_life_s, or the oldest awake for the regulator.
    let mut start: Vec<(usize, bool)> = Vec::new();
    for (i, p) in phys.pieces.iter().enumerate() {
        if !p.world || p.fixed || p.vol.is_none() {
            continue;
        }
        let asleep = phys.w.bodies[p.h].is_sleeping();
        if asleep || p.awake_s > cc.max_life_s {
            start.push((i, !asleep));
        }
    }
    if force > 0 {
        let mut awake: Vec<(usize, f32)> = phys
            .pieces
            .iter()
            .enumerate()
            .filter(|(i, p)| p.world && !p.fixed && p.vol.is_some() && !start.iter().any(|s| s.0 == *i))
            .map(|(i, p)| (i, p.awake_s))
            .collect();
        awake.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (i, _) in awake.into_iter().take(force) {
            start.push((i, true));
            st.forced_reg += 1;
        }
    }
    // A tiny piece is poured as rubble where it lies (section 9): set down on an edge it could be left floating.
    start.sort_by_key(|s| std::cmp::Reverse(s.0));
    let mut tiny = Vec::new();
    start.retain(|&(i, _)| {
        let small = phys.pieces[i].vol.as_ref().is_some_and(|v| settle::count(v) < cc.pour_below);
        if small {
            tiny.push(i);
        }
        !small
    });
    for i in tiny {
        let t0 = Instant::now();
        let (pos, _) = phys.pose(i);
        let p = phys.remove_piece(i);
        phys.gone.push((p.entity, p.draw));
        // The indices in `start` above i moved: the last piece took index i.
        let moved = phys.pieces.len();
        for s in start.iter_mut() {
            if s.0 == moved {
                s.0 = i;
            }
        }
        let rm: Vec<u8> = p.vol.unwrap_or_default().chunks_exact(2).filter(|q| voxel::solid(q[0])).map(|q| rubble_of(st, q[0])).collect();
        let c = (pos / vm).floor().as_ivec3();
        let r = IVec3::new(cc.heap_r, 0, cc.heap_r);
        settle::claim(&mut col.zones, c - r - IVec3::Y * 64, c + r + IVec3::ONE);
        let (lo, hi, n) = settle::pour(&mut vox.world, &mut col.zones, tile, c.x, c.y + 2, c.z, &rm, cc.heap_r);
        st.poured += n;
        st.tiny += 1;
        if n > 0 {
            vox.dirty = true;
            vox.boxes.push((lo, hi));
            if let Some(w) = el.water.as_mut() {
                w.touch(lo - IVec3::ONE, hi + IVec3::ONE);
            }
        }
        st.last_down_t = now;
        vox.edit_ms += t0.elapsed().as_secs_f64() * 1000.0;
    }
    for (i, forced) in start {
        let (pos, rot) = phys.pose(i);
        let p = &phys.pieces[i];
        let size = (p.half * 2.0 / vm).round().as_ivec3().max(IVec3::ONE);
        let sd = settle::SetDown::new(p.h, pos, rot, size, p.vol.clone().unwrap_or_default(), vm, now, forced);
        settle::claim(&mut col.zones, sd.lo, sd.hi);
        phys.set_fixed(i);
        st.downs.push(sd);
    }
    // The slices, oldest first, set_down_samples a frame, under the cap (one that waited birth_late_s goes anyway).
    let mut budget = cc.set_down_samples;
    for k in 0..st.downs.len() {
        if budget == 0 {
            break;
        }
        if st.downs[k].written_whole() {
            continue;
        }
        if vox.edit_ms >= room && now - st.downs[k].t0 <= cc.birth_late_s {
            break;
        }
        let t0 = Instant::now();
        budget -= settle::set_down_slice(&mut vox.world, &mut st.downs[k], vm, budget, &mut col.zones, tile);
        vox.dirty = true;
        let mut placed = 0;
        if st.downs[k].written_whole() {
            // The crushed voxels are poured as rubble from the piece's centre.
            let rm: Vec<u8> = st.downs[k].crushed.iter().map(|&m| rubble_of(st, m)).collect();
            let s = &mut st.downs[k];
            let c = (s.pos / vm).floor().as_ivec3();
            let r = IVec3::new(cc.heap_r, 0, cc.heap_r);
            settle::claim(&mut col.zones, IVec3::new(c.x, s.lo.y, c.z) - r, IVec3::new(c.x, s.hi.y, c.z) + r + IVec3::ONE);
            let (lo, hi, n) = settle::pour(&mut vox.world, &mut col.zones, tile, c.x, s.hi.y, c.z, &rm, cc.heap_r);
            placed = n;
            if n > 0 {
                vox.boxes.push((lo, hi));
            }
            let dy = IVec3::Y * s.drop;
            vox.boxes.push((s.lo - dy, s.hi));
            if let Some(w) = el.water.as_mut() {
                w.touch(s.lo - dy - IVec3::ONE, s.hi + IVec3::ONE);
            }
            s.mark = Some((phys.copy_mark(), now));
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        st.downs[k].ms += ms;
        st.poured += placed;
        st.slice_ms.push(ms);
        vox.edit_ms += ms;
    }
    // A piece written whole goes once the tiles over its box are built from copies taken after (the second hand-over
    // rule), or after hold_wait_s.
    let mut k = 0;
    while k < st.downs.len() {
        let s = &st.downs[k];
        if let Some((mark, t)) = s.mark {
            let held = phys.held((s.lo - IVec3::Y * s.drop).as_vec3() * vm, s.hi.as_vec3() * vm, mark);
            if held || now - t > cc.hold_wait_s {
                st.held_late += !held as u32;
                let s = st.downs.swap_remove(k);
                if let Some(i) = phys.index_of(s.h) {
                    let p = phys.remove_piece(i);
                    phys.gone.push((p.entity, p.draw));
                }
                st.set_downs.push((s.ms, s.written, s.crushed.len(), s.slices, s.forced, now - s.t0));
                info!(
                    "posa{}: {} voxel scritti ({} più in basso), {} schiacciati, {} fette, {:.3} ms, tolta dopo {:.2} s{}",
                    if s.forced { " forzata" } else { "" }, s.written, s.drop, s.crushed.len(), s.slices, s.ms, now - s.t0, if held { "" } else { " (piastrelle non ancora rifatte)" }
                );
                st.last_down_t = now;
                continue;
            }
        }
        k += 1;
    }
    let ms = t_sys.elapsed().as_secs_f64() * 1000.0;
    if !st.downs.is_empty() || ms > 0.05 {
        st.frame_ms.push(ms);
    }
}

/// splitmix64, for the rain's draws: a number in [0, 1).
fn rain_rand(s: &mut u64) -> f32 {
    *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Drops one block of the rain.
fn rain_spawn(rc: &RainCfg, cfg: &SpikeConfig, w: &voxel::VoxelWorld, phys: &mut physics::Phys, r: &mut u64) {
    let vm = cfg.world.voxel_m;
    let side = |r: &mut u64| (rc.size_vox[0] + (rain_rand(r) * (rc.size_vox[1] - rc.size_vox[0] + 1) as f32) as u32).min(rc.size_vox[1]);
    let half = Vec3::new(side(r) as f32, side(r) as f32, side(r) as f32) * vm * 0.5;
    let x = rc.area_m[0] + rain_rand(r) * (rc.area_m[2] - rc.area_m[0]);
    let z = rc.area_m[1] + rain_rand(r) * (rc.area_m[3] - rc.area_m[1]);
    // The highest top under the block's whole footprint (a block beside a tower must not be born in its wall).
    let r_m = half.x.max(half.z) * std::f32::consts::SQRT_2;
    let (x0, x1) = (((x - r_m) / vm).max(0.0) as usize, (((x + r_m) / vm) as usize).min(w.dims[0] - 1));
    let (z0, z1) = (((z - r_m) / vm).max(0.0) as usize, (((z + r_m) / vm) as usize).min(w.dims[2] - 1));
    let top = (z0..=z1).flat_map(|zz| (x0..=x1).map(move |xx| (xx, zz))).map(|(xx, zz)| w.heights[xx + w.dims[0] * zz]).max().unwrap_or(0) as f32 * vm;
    let y = top + rc.drop_m[0] + rain_rand(r) * (rc.drop_m[1] - rc.drop_m[0]) + half.length();
    let a = rain_rand(r) * std::f32::consts::TAU;
    let vel = Vec3::new(a.cos(), 0.0, a.sin()) * rc.speed_m_s * rain_rand(r);
    let rot = Quat::from_euler(EulerRot::XYZ, rain_rand(r) * 6.3, rain_rand(r) * 6.3, rain_rand(r) * 6.3);
    let mat = rc.mats[((rain_rand(r) * rc.mats.len() as f32) as usize).min(rc.mats.len() - 1)];
    let weight = cfg.material.iter().find(|m| m.id == mat).map(|m| m.weight).unwrap_or(1.0);
    phys.spawn_box(Vec3::new(x, y, z), rot, half, mat, weight, vel, false);
}

/// The physics part of a rain's row (both the window and the bench write it).
fn rain_note(rc: &RainCfg, phys: &physics::Phys, recs: &[physics::FrameRec]) -> String {
    let ph: Vec<f64> = recs.iter().filter(|r| r.steps > 0).map(|r| r.step_ms).collect();
    let (ph_avg, ph_p99, ph_max) = stats3(&ph);
    let busy: Vec<&physics::FrameRec> = recs.iter().filter(|r| r.awake >= 200 && r.steps > 0).collect();
    let (b_avg, b_p99, b_max) = stats3(&busy.iter().map(|r| r.step_ms).collect::<Vec<_>>());
    let split = |f: fn(&physics::FrameRec) -> f64| stats3(&busy.iter().map(|r| f(r)).collect::<Vec<_>>()).0;
    let (cd, sv, ccd) = (split(|r| r.cd_ms), split(|r| r.solver_ms), split(|r| r.ccd_ms));
    let (pairs, contacts) = (split(|r| r.pairs as f64), split(|r| r.contacts as f64));
    let (rap, user, isl, after) = (split(|r| r.rapier_ms), split(|r| r.user_ms), split(|r| r.island_ms), split(|r| r.after_ms));
    let peak = recs.iter().map(|r| r.awake).max().unwrap_or(0);
    let tiles: usize = recs.iter().map(|r| r.tiles_in).sum();
    let live = recs.iter().map(|r| r.live_tiles).max().unwrap_or(0);
    let wanted = recs.iter().map(|r| r.wanted).max().unwrap_or(0);
    let over_cap: usize = recs.iter().map(|r| r.over_cap).sum();
    let evicted: usize = recs.iter().map(|r| r.evicted).sum();
    let (_, _, copy_max) = stats3(&recs.iter().filter(|r| r.tiles_started > 0).map(|r| r.copy_ms).collect::<Vec<_>>());
    let (ins_avg, _, ins_max) = stats3(&recs.iter().filter(|r| r.tiles_in > 0).map(|r| r.insert_ms).collect::<Vec<_>>());
    let (tw_avg, _, tw_max) = stats3(&phys.tile_ms.iter().map(|t| t.0).collect::<Vec<_>>());
    let surf = phys.tile_ms.iter().map(|t| t.1).sum::<usize>() / phys.tile_ms.len().max(1);
    let asleep = phys.pieces.len() - phys.awake();
    let two_steps = recs.iter().filter(|r| r.steps >= 2).count();
    format!(
        "{} blocchi da {}-{} voxel per lato in {:.1} s, nessun crollo; picco di svegli {peak}; fisica per frame con passi media \
         {ph_avg:.2} ms, p99 {ph_p99:.2}, peggiore {ph_max:.2}; con almeno 200 svegli ({} frame) media {b_avg:.2} ms, p99 {b_p99:.2}, \
         peggiore {b_max:.2}, di cui Rapier {rap:.2} (collisioni {cd:.2}, risolutore {sv:.2}, CCD {ccd:.2}, modifiche {user:.2}, isole {isl:.2}) e controlli dello spike {after:.2} ms, {pairs:.0} coppie e {contacts:.0} \
         contatti in media; frame con 2 passi {two_steps}; piastrelle con superficie fatte {tiles} (thread di lavoro media {tw_avg:.2} \
         ms peggiore {tw_max:.2}, {surf} voxel di superficie o scatole in media), vive al massimo {live}, volute insieme al massimo {wanted}, \
         buttate per fare posto {evicted}, richieste oltre il tetto {over_cap}; copia sul thread principale peggiore {copy_max:.3} \
         ms per frame, inserimento delle piastrelle (con l'unione delle giunture per le forme Voxels) media {ins_avg:.3} peggiore {ins_max:.3} ms; salti sulle piastrelle \
         {}; caduti sotto la mappa {}; addormentati alla fine {asleep} su {}",
        rc.count, rc.size_vox[0], rc.size_vox[1], rc.spawn_s, busy.len(), phys.jumps, phys.fell_through, phys.pieces.len()
    )
}

/// S4.3, mode "rain": the rain of blocks without a window, on simulated time (one 60 Hz step a frame), with the
/// tiles built on the worker threads as in the window. One row in perf.tsv.
fn run_rain(cfg: &SpikeConfig) {
    let rc = cfg.rain.clone().expect("mode \"rain\" needs a [rain] section");
    let pc = cfg.physics.clone().expect("mode \"rain\" needs a [physics] section");
    let mats = materials::MaterialTable::from_list(&cfg.material).unwrap_or_else(|e| panic!("materials: {e}"));
    let vm = cfg.world.voxel_m;
    bevy::tasks::AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::new);
    let mut world = voxel::VoxelWorld::from_cfg(&cfg.world);
    worldgen::generate(&mut world, &cfg.map, vm, &mats);
    world.rebuild();
    let mut phys = physics::Phys::new(pc.clone(), vm);
    let mut rng = rc.seed;
    let mut recs = Vec::new();
    let h = 1.0 / pc.hz;
    let (mut spawned, mut t) = (0usize, 0.0f32);
    let w = &world;
    let ground = |x: f32, z: f32| {
        let (ix, iz) = ((x / vm).floor() as i64, (z / vm).floor() as i64);
        if ix < 0 || iz < 0 || ix >= w.dims[0] as i64 || iz >= w.dims[2] as i64 {
            return f32::MAX;
        }
        natural_top(w, ix as i32, iz as i32) as f32 * vm
    };
    loop {
        t += h;
        let due = ((t / rc.spawn_s.max(1e-6)) * rc.count as f32).ceil() as usize;
        while spawned < due.min(rc.count) {
            spawned += 1;
            rain_spawn(&rc, cfg, w, &mut phys, &mut rng);
        }
        let rec = phys.update(w, h, t, &ground);
        // The worker threads get the time a frame would give them.
        std::thread::sleep(Duration::from_micros(500));
        let awake = rec.awake;
        recs.push(rec);
        if spawned == rc.count && (awake == 0 || t - rc.spawn_s > rc.settle_s) {
            break;
        }
    }
    let note = format!("senza finestra, tempo simulato a {} Hz, {:.1} s; {}", pc.hz, t, rain_note(&rc, &phys, &recs));
    println!("{} {}: {note}", cfg.measure.phase, cfg.measure.scenario);
    let ph: Vec<f64> = recs.iter().map(|r| r.step_ms).collect();
    let (avg, p99, worst) = stats3(&ph);
    let row = format!(
        "{}\t{}\t{}\t-\t{worst:.2}\t{p99:.2}\t-\t{:.0}\tms = fisica per passo (media {avg:.2}), non frame; {note}\n",
        today(), cfg.measure.phase, cfg.measure.scenario, peak_ram_bytes() as f64 / 1048576.0
    );
    append_perf_row(&cfg.measure.perf_tsv, &row);
}

/// S4.3 evidence: the rain of blocks (`RainCfg`).
#[allow(clippy::too_many_arguments)]
fn rain_test(
    mut commands: Commands,
    cfg: Res<SpikeConfig>,
    time: Res<Time>,
    vram_base: Res<VramBase>,
    mut rigs: Query<&mut camera::RtsCamera>,
    vox: Option<Res<Voxels>>,
    phys: Option<ResMut<physics::Phys>>,
    frame: Res<PhysFrame>,
    mut run: ResMut<RainRun>,
    mut exit: MessageWriter<AppExit>,
    diag: Res<DiagnosticsStore>,
    q: Res<render::UploadQueue>,
) {
    let Some(rc) = cfg.rain.as_ref().filter(|r| r.enabled) else { return };
    let (Some(vox), Some(mut phys)) = (vox, phys) else { return };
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
            *rig = camera::RtsCamera::from_view(&rc.view);
        }
        run.rng = rc.seed;
    }
    if run.frame <= cfg.measure.warmup_frames {
        return;
    }
    // S4.4: the baseline of the opaque pass, before any block.
    if run.frame <= cfg.measure.warmup_frames + rc.gpu_pre_frames {
        if let Some(g) = opaque_gpu_ms(&diag) {
            run.gpu_pre.push(g);
        }
        return;
    }
    let now = time.elapsed_secs();
    let t0 = *run.t0.get_or_insert(now);
    if run.spawned > 0 && run.skip > 0 {
        // The frames of the screenshot's capture (a 1080p read-back, 18-20 ms, 5-8 frames after the request) are not the
        // scene's.
        run.skip -= 1;
    } else if run.spawned > 0 {
        run.samples.push(time.delta().as_secs_f64() * 1000.0);
        run.recs.push(frame.0);
        if let Some(g) = opaque_gpu_ms(&diag) {
            run.gpu.push(g);
        }
    }
    // The blocks due by now.
    let due = if rc.spawn_s <= 0.0 { rc.count } else { ((now - t0) / rc.spawn_s * rc.count as f32).ceil() as usize }.min(rc.count);
    let w = &vox.world;
    while run.spawned < due {
        run.spawned += 1;
        rain_spawn(rc, &cfg, w, &mut phys, &mut run.rng);
    }
    if run.spawned == rc.count && !run.peak_shot {
        run.peak_shot = true;
        if !rc.peak_screenshot.is_empty() {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(rc.peak_screenshot.clone()));
            run.skip = 10;
            run.skipped += 10;
        }
    }
    let t_last = t0 + rc.spawn_s;
    if run.spawned < rc.count || (frame.0.awake > 0 && now - t_last < rc.settle_s) || run.recs.len() < 10 {
        return;
    }
    run.done = true;
    if !rc.view.screenshot.is_empty() {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(rc.view.screenshot.clone()));
    }
    run.exit_at = Some(run.frame + 30);

    let (avg, p99, worst) = stats3(&run.samples);
    let over = run.samples.iter().filter(|&&v| v > 16.6).count();
    let vram = match (vram_base.0, vram_used_mb()) {
        (Some(a), Some(b)) => format!("{}", b.saturating_sub(a)),
        _ => "-".into(),
    };
    let ram = format!("{:.0}", peak_ram_bytes() as f64 / 1048576.0);
    // S4.4: the pieces' GPU cost as the opaque pass with blocks less the pass before them, from the same view.
    let gpu_note = if run.gpu_pre.is_empty() || run.gpu.is_empty() {
        String::new()
    } else {
        let (pre, _, _) = stats3(&run.gpu_pre);
        let (g_avg, g_p99, g_max) = stats3(&run.gpu);
        let pm = q.0.lock().unwrap().piece_ms.clone();
        let (pm_avg, _, pm_max) = stats3(&pm.iter().map(|x| x.0).collect::<Vec<_>>());
        let pbytes: usize = pm.iter().map(|x| x.1).sum();
        format!(
            "; GPU passo opaco prima dei blocchi {pre:.2} ms, con i blocchi media {g_avg:.2} p99 {g_p99:.2} peggiore {g_max:.2} \
             (i pezzi costano la differenza, {:.2} ms in media); volumi dei pezzi sul thread di rendering {:.0} KiB in tutto, \
             scrittura per frame media {pm_avg:.3} peggiore {pm_max:.3} ms (con la tabella)",
            g_avg - pre, pbytes as f64 / 1024.0
        )
    };
    let note = format!(
        "{}x{} vsync={}; {}{gpu_note}; frame sopra 16,6 ms: {over}; fps e ms sui {} frame dal primo blocco alla fine, tolti i {} della cattura dello screenshot a metà; vram = \
         delta GPU totale (nvidia-smi), ram = working set di picco",
        cfg.window.width, cfg.window.height, cfg.window.vsync, rain_note(rc, &phys, &run.recs), run.samples.len(), run.skipped
    );
    info!("{} {}: {note}", cfg.measure.phase, cfg.measure.scenario);
    let row = format!(
        "{}\t{}\t{}\t{:.1}\t{worst:.2}\t{p99:.2}\t{vram}\t{ram}\t{note}\n",
        today(), cfg.measure.phase, cfg.measure.scenario, 1000.0 / avg.max(1e-6)
    );
    append_perf_row(&cfg.measure.perf_tsv, &row);
}

/// S4.1 evidence: from a fixed view, a screenshot, then the scripted cuts; after settle_frames the second screenshot
/// and one row in perf.tsv with what the solver did.
#[allow(clippy::too_many_arguments)]
fn scripted_cuts(
    mut commands: Commands,
    cfg: Res<SpikeConfig>,
    time: Res<Time>,
    vram_base: Res<VramBase>,
    mut rigs: Query<&mut camera::RtsCamera>,
    vox: Option<ResMut<Voxels>>,
    col: Option<Res<collapse::Collapse>>,
    mut run: ResMut<CutRun>,
    mut log: ResMut<ShotLog>,
    mut el: ResMut<Elements>,
    phys: Option<Res<physics::Phys>>,
    pf: Res<PhysFrame>,
    blog: Res<BirthLog>,
    settler: Option<Res<Settler>>,
    (diag, load): (Res<DiagnosticsStore>, Res<LoadRun>),
    mut exit: MessageWriter<AppExit>,
) {
    let Some(c) = cfg.cuts.as_ref().filter(|c| c.enabled) else { return };
    let (Some(mut vox), Some(col)) = (vox, col) else { return };
    run.frame += 1;
    if let Some(at) = run.exit_at {
        let load_on = cfg.load.as_ref().is_some_and(|l| l.enabled);
        // S5.2: after the load test's own exit frame, so its last screenshot is saved first.
        let load_out = load.exit_at.is_some_and(|a| load.frame >= a);
        if run.frame >= at && cfg.measure.exit_when_done && (!load_on || load_out) {
            exit.write(AppExit::Success);
        }
        return;
    }
    if run.done {
        return;
    }
    if run.frame == 1 {
        for mut rig in &mut rigs {
            *rig = camera::RtsCamera::from_view(&c.view);
        }
    }
    let warm = cfg.measure.warmup_frames;
    if run.frame <= warm {
        return;
    }
    let since = run.frame - warm - 1;
    // S4.6: what the checks at the end compare with, taken before the first cut.
    if since == 0 && c.wait_pieces {
        let w = &vox.world;
        let all = built_in(w, IVec3::ZERO, IVec3::new(w.dims[0] as i32, w.dims[1] as i32, w.dims[2] as i32));
        let mut zs = 0;
        let names: Vec<&String> = c.cut.iter().map(|k| &k.zone).chain(c.shell.iter().map(|k| &k.zone)).collect();
        for (zi, z) in col.zones.list.iter().enumerate() {
            if !names.contains(&&z.zone.name) {
                continue;
            }
            let cp = collapse::copy_zone(w, &col.zones, zi);
            let [nx, ny, nz] = cp.n;
            for zz in 0..nz {
                for yy in 0..ny {
                    for xx in 0..nx {
                        let at = IVec3::new(cp.org[0] + xx as i32, cp.org[1] + yy as i32, cp.org[2] + zz as i32);
                        let m = cp.vox[2 * (xx + nx * (yy + ny * zz))];
                        if m >= voxel::BUILT_MIN && col.zones.at(at.x, at.z) == Some(zi) {
                            run.snap.push((at, m));
                            zs += 1;
                        }
                    }
                }
            }
        }
        run.built0 = Some((all, zs));
    }
    if since == 0 && !c.before_screenshot.is_empty() {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(c.before_screenshot.clone()));
    }
    if run.cut_t.is_some() && run.skip > 0 {
        run.skip -= 1;
        run.skipped += 1;
    } else if run.cut_t.is_some() {
        run.samples.push(time.delta().as_secs_f64() * 1000.0);
        // S4.7: FRAME_LOG=1 prints every frame over 16.6 ms with where its time went.
        if time.delta_secs() > 0.0166 && std::env::var("FRAME_LOG").is_ok() {
            eprintln!(
                "frame lento: t {:.2} s, {:.1} ms, gpu {:?} ms, fisica {:.2} ms ({} passi), svegli {}, pezzi {}, modifiche {:.2} ms, posa {:.2} ms",
                time.elapsed_secs(), time.delta_secs() * 1000.0, opaque_gpu_ms(&diag), pf.0.step_ms, pf.0.steps, pf.0.awake,
                phys.as_ref().map(|p| p.pieces.len()).unwrap_or(0), vox.edit_ms, settler.as_ref().and_then(|s| s.frame_ms.last().copied()).unwrap_or(0.0)
            );
        }
        // S4.8: PHYS_LOG=1 prints every frame whose physics went over 3 ms, with Rapier's split.
        if pf.0.step_ms > 3.0 && std::env::var("PHYS_LOG").is_ok() {
            eprintln!("fisica lenta: t {:.2} s, frame {:.1} ms, {:?}", time.elapsed_secs(), time.delta_secs() * 1000.0, pf.0);
        }
        run.phys_ms.push(pf.0.step_ms);
        run.awake_peak = run.awake_peak.max(pf.0.awake);
        run.pieces_peak = run.pieces_peak.max(phys.as_ref().map(|p| p.pieces.len()).unwrap_or(0));
    } else {
        (run.births_from, run.edits_from) = (blog.births.len(), blog.frames.len());
    }
    let vm = cfg.world.voxel_m;
    while run.next < c.cut.len() && c.cut[run.next].frame <= since {
        let k = &c.cut[run.next];
        run.next += 1;
        if !col.zones.list.iter().any(|s| s.zone.name == k.zone) {
            warn!("cut: no zone named {:?}", k.zone);
            continue;
        }
        let t0 = Instant::now();
        let vox = &mut *vox;
        let Some((lo, hi, n)) = collapse::cut(&mut vox.world, &col.zones, k, vm) else { continue };
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        vox.edit_ms += ms;
        vox.dirty = true;
        vox.boxes.push((lo, hi));
        info!("taglio in {}: banda {:?} m sopra la base{}, {n} voxel tolti in {ms:.3} ms", k.zone, k.band_m, k.xz_m.map(|b| format!(", riquadro {b:?} m")).unwrap_or_default());
        run.cut_voxels += n;
        if run.cut_t.is_none() {
            run.cut_t = Some(col.t);
        }
        run.last_t = time.elapsed_secs();
    }
    // S4.2: the shells, one each at its frame.
    while run.next_shell < c.shell.len() && c.shell[run.next_shell].frame <= since {
        let s = &c.shell[run.next_shell];
        run.next_shell += 1;
        let Some(z) = col.zones.list.iter().find(|q| q.zone.name == s.zone) else {
            warn!("shell: no zone named {:?}", s.zone);
            continue;
        };
        let target = Vec3::new(z.zone.lo[0] as f32 * vm, z.zone.base as f32 * vm, z.zone.lo[2] as f32 * vm) + Vec3::from(s.at_m);
        let Ok(dir) = Dir3::new(Vec3::from(s.dir)) else { continue };
        let ray = Ray3d::new(target - *dir * 6.0, dir);
        if !fire(&cfg, &mut vox, ray, Round::parse(&s.round), &mut log, &mut el) {
            warn!("shell {} at {:?} hit nothing", run.next_shell - 1, s.at_m);
        }
        if run.cut_t.is_none() {
            run.cut_t = Some(col.t);
        }
        run.last_t = time.elapsed_secs();
    }
    if run.cut_t.is_some() && run.first_birth.is_none() && blog.births.len() > run.births_from {
        run.first_birth = Some(time.elapsed_secs());
    }
    if !run.fall_shot && !c.fall_screenshot.is_empty() && run.first_birth.is_some_and(|t| time.elapsed_secs() - t >= c.fall_after_s) {
        run.fall_shot = true;
        run.skip = 10;
        HARNESS_SKIP.store(10, std::sync::atomic::Ordering::Relaxed);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(c.fall_screenshot.clone()));
    }
    if !run.creak_shot && !c.creak_screenshot.is_empty() && col.zones.list.iter().any(|z| z.creak_until.is_some()) {
        run.creak_shot = true;
        run.skip = 10;
        HARNESS_SKIP.store(10, std::sync::atomic::Ordering::Relaxed);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(c.creak_screenshot.clone()));
    }
    let last = c.cut.iter().map(|k| k.frame).chain(c.shell.iter().map(|s| s.frame)).max().unwrap_or(0);
    // S4.6: pieces still alive, waiting to be born or being set down keep the test going, up to pieces_timeout_s after
    // the last impact (or cut).
    if c.wait_birth_s > 0.0 && run.big_birth.is_none() && blog.births[run.births_from.min(blog.births.len())..].iter().any(|b| b.1 >= c.wait_birth_voxels) {
        run.big_birth = Some(time.elapsed_secs());
    }
    let waiting_birth = c.wait_birth_s > 0.0 && run.big_birth.is_none() && time.elapsed_secs() - run.last_t < c.wait_birth_s;
    let busy = c.wait_pieces
        && (phys.as_ref().is_some_and(|p| !p.pieces.is_empty())
            || !col.births.is_empty()
            || settler.as_ref().is_some_and(|s| !s.downs.is_empty())
            || col.zones.list.iter().any(|z| z.due != collapse::Due::No || z.busy || z.pending.is_some() || z.creak_until.is_some()))
        && time.elapsed_secs() - settler.as_ref().and_then(|s| s.last_impact_t).unwrap_or(0.0).max(run.last_t) < c.pieces_timeout_s;
    if run.next < c.cut.len()
        || run.next_shell < c.shell.len()
        || since < last + c.settle_frames
        || time.elapsed_secs() - run.last_t < c.settle_s
        || busy
        || waiting_birth
    {
        return;
    }
    run.done = true;
    let t_fin = Instant::now();
    HARNESS_SKIP.store(10, std::sync::atomic::Ordering::Relaxed);
    if !c.view.screenshot.is_empty() {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(c.view.screenshot.clone()));
    }
    run.exit_at = Some(run.frame + 30);

    let (avg, p99, worst) = stats3(&run.samples);
    let over = run.samples.iter().filter(|&&v| v > 16.6).count();
    let t_cut = run.cut_t.unwrap_or(0.0);
    let recs: Vec<&collapse::JobRec> = col.log.iter().filter(|r| r.t >= t_cut).collect();
    let (_, _, copy_max) = stats3(&recs.iter().map(|r| r.copy_ms).collect::<Vec<_>>());
    let (an_avg, _, an_max) = stats3(&recs.iter().map(|r| r.analysis_ms).collect::<Vec<_>>());
    let (_, _, ap_max) = stats3(&recs.iter().map(|r| r.apply_ms).collect::<Vec<_>>());
    let removed: usize = recs.iter().map(|r| r.removed).sum();
    let comps: usize = recs.iter().filter(|r| r.valid).map(|r| r.components).sum();
    let thrown = recs.iter().filter(|r| !r.valid).count();
    let latency = recs.iter().find(|r| r.removed > 0).map(|r| format!("{:.0} ms", (r.t - t_cut) * 1000.0)).unwrap_or_else(|| "-".into());
    let per_zone = recs
        .iter()
        .filter(|r| r.removed > 0 || !r.what.is_empty())
        .map(|r| {
            let rounds = r.round_ms.iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join("/");
            format!(
                "{:.2} s {} [{}] ({} celle, {} pieni, utilizzo {:.2}: copia {:.3} ms, analisi {:.3} ms con giri di statica {rounds} ms, \
                 applicazione + commit {:.3} ms, {} staccati, {} cedono, {} voxel tolti)",
                r.t - t_cut, col.zones.list[r.zone].zone.name, if r.what.is_empty() { "-" } else { r.what }, r.cells, r.members,
                r.worst, r.copy_ms, r.analysis_ms, r.apply_ms, r.components, r.failed, r.removed
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let creaks = recs.iter().filter(|r| r.what == "creak").count();
    let falls = recs.iter().filter(|r| r.what == "fell").count();
    let all_rounds: Vec<f64> = recs.iter().flat_map(|r| r.round_ms.iter().copied()).collect();
    let (rd_avg, _, rd_max) = stats3(&all_rounds);
    let vram = match (vram_base.0, vram_used_mb()) {
        (Some(a), Some(b)) => format!("{}", b.saturating_sub(a)),
        _ => "-".into(),
    };
    let ram = format!("{:.0}", peak_ram_bytes() as f64 / 1048576.0);
    let note = format!(
        "{}x{} vsync={}; {} tagli, {} voxel tagliati, {} colpi; {} analisi dal primo colpo ({thrown} buttate per un'aggiunta), \
         {comps} componenti staccati, {creaks} scricchiolii, {falls} cedimenti, {removed} voxel in polvere, dal primo colpo al primo crollo \
         {latency}; giro di statica medio {rd_avg:.2} ms, peggiore {rd_max:.2} ms (thread di lavoro); {per_zone}; copia peggiore \
         {copy_max:.3} ms, analisi media {an_avg:.3} peggiore {an_max:.3} ms (thread di lavoro), applicazione + commit peggiore \
         {ap_max:.3} ms; frame sopra 16,6 ms: {over}; fps e ms sui {} frame dal primo colpo allo screenshot (tolti i {} dopo gli screenshot intermedi); vram = delta GPU totale \
         (nvidia-smi), ram = working set di picco",
        cfg.window.width, cfg.window.height, cfg.window.vsync, c.cut.len(), run.cut_voxels, c.shell.len(), recs.len(), run.samples.len(),
        run.skipped
    );
    // S4.5: the births, the frame's edits under the one cap, the physics, and how the pieces lie at the end.
    let births = &blog.births[run.births_from.min(blog.births.len())..];
    let note = if births.is_empty() {
        note
    } else {
        let (b_avg, _, b_max) = stats3(&births.iter().map(|b| b.0).collect::<Vec<_>>());
        let voxels: u32 = births.iter().map(|b| b.1).sum();
        let big = births.iter().max_by_key(|b| b.1).unwrap();
        let frames = &blog.frames[run.edits_from.min(blog.frames.len())..];
        let (e_avg, e_p99, e_max) = stats3(&frames.iter().map(|f| f.0).collect::<Vec<_>>());
        let (_, _, k_max) = stats3(&frames.iter().map(|f| f.1).collect::<Vec<_>>());
        let cap = col.cfg.edit_cap_ms as f64;
        let over_cap = frames.iter().filter(|f| f.0 > cap).count();
        let (p_avg, p_p99, p_max) = stats3(&run.phys_ms);
        let lie = phys
            .as_ref()
            .map(|p| {
                let mut v: Vec<(f32, f32, f32, bool)> = (0..p.pieces.len())
                    .map(|i| {
                        let (pos, rot) = p.pose(i);
                        let tilt = (rot * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees();
                        (p.pieces[i].half.element_product(), tilt, pos.y, p.w.bodies[p.pieces[i].h].is_sleeping())
                    })
                    .collect();
                v.sort_by(|a, b| b.0.total_cmp(&a.0));
                let asleep = v.iter().filter(|x| x.3).count();
                v.first()
                    .map(|b| format!("il pezzo più grande è inclinato di {:.0}° col centro a {:.1} m; {asleep} pezzi su {} addormentati", b.1, b.2, v.len()))
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        format!(
            concat!(
                "{}; S4.5 nascite {} ({} voxel), ms per nascita media {:.3} peggiore {:.3}, la più grande {} voxel in un volume {} ",
                "con {} scatole a risoluzione {}; modifiche del frame (tetto {:.1} ms) media {:.3} p99 {:.3} peggiore {:.3} ms su {} ",
                "frame con modifiche, {} sopra il tetto, commit + coda peggiore {:.3} ms; fisica media {:.3} p99 {:.3} peggiore {:.3} ",
                "ms, picco {} svegli e {} pezzi; {}"
            ),
            note, births.len(), voxels, b_avg, b_max, big.1, big.2, big.3, big.4, cap, e_avg, e_p99, e_max, frames.len(), over_cap, k_max,
            p_avg, p_p99, p_max, run.awake_peak, run.pieces_peak, lie
        )
    };
    // S4.7, the fire collapse: the seconds from the last shell (the incendiary) to the first piece born.
    let note = if c.wait_birth_s > 0.0 {
        let f = |b: Option<f32>| b.map(|t| format!("{:.1} s", t - run.last_t)).unwrap_or_else(|| format!("nessuna in {:.0} s", c.wait_birth_s));
        format!(
            "{note}; S4.7 dall'accensione: prima nascita {}, prima nascita di almeno {} voxel {}, fuochi accesi alla fine {}, voxel bruciati {}",
            f(run.first_birth), c.wait_birth_voxels, f(run.big_birth), el.fires.as_ref().map(|f| f.list.len()).unwrap_or(0), el.burnt
        )
    } else {
        note
    };
    // S4.6: what the impacts, breaks, craters and set-downs did, and the checks of S4-SOLVER.md section 11.
    let note = match (settler.as_ref(), run.built0) {
        (Some(st), Some((all0, z0))) if c.wait_pieces => {
            let w = &vox.world;
            let all1 = built_in(w, IVec3::ZERO, IVec3::new(w.dims[0] as i32, w.dims[1] as i32, w.dims[2] as i32));
            let lost = all0.saturating_sub(all1);
            let kept = (z0 as f64 - lost as f64) / (z0 as f64 - run.cut_voxels as f64).max(1.0);
            let in_place = run.snap.iter().filter(|(p, m)| w.get(p.x, p.y, p.z).0 == *m).count();
            let placed = in_place as f64 / run.snap.len().max(1) as f64;
            let mut floating = Vec::new();
            for (zi, z) in col.zones.list.iter().enumerate() {
                if z.removed > 0 || z.added > 0 {
                    let f = collapse::floating(w, &col.zones, zi);
                    if f > 0 {
                        floating.push(format!("{} {f}", z.zone.name));
                    }
                }
            }
            let touched = col.zones.list.iter().filter(|z| z.removed > 0 || z.added > 0).count();
            let alive = phys.as_ref().map(|p| p.pieces.len()).unwrap_or(0) + col.births.len() + st.downs.len();
            // What is still alive, for the row: voxels, fixed, seconds awake, how far its set-down got.
            if let Some(ph) = phys.as_ref() {
                for (i, q) in ph.pieces.iter().enumerate() {
                    let n = q.vol.as_ref().map(|v| settle::count(v)).unwrap_or(0);
                    let d = st.downs.iter().find(|d| d.h == q.h).map(|d| format!("posa {}/{} campioni, scritta {}", d.cursor, d.samples(), d.mark.is_some()));
                    let (pos, _) = ph.pose(i);
                    warn!(
                        "pezzo vivo alla fine: {n} voxel, dal mondo {}, fisso {}, sveglio da {:.1} s, addormentato {}, a {:.1?} m, {}",
                        q.world, q.fixed, q.awake_s, ph.w.bodies[q.h].is_sleeping(), pos.to_array(), d.unwrap_or_else(|| "nessuna posa".into())
                    );
                }
            }
            let last_imp = st.last_impact_t.unwrap_or(run.last_t);
            // With no set-down at all, nothing was left alive after the last impact.
            let after = if st.set_downs.is_empty() && st.tiny == 0 { 0.0 } else { st.last_down_t - last_imp };
            let (bk_avg, _, bk_max) = stats3(&st.breaks.iter().map(|b| b.0).collect::<Vec<_>>());
            let blocks: usize = st.breaks.iter().map(|b| b.1).sum();
            let side = st.breaks.iter().map(|b| b.2 as f64).sum::<f64>() / st.breaks.len().max(1) as f64;
            let v_max = st.breaks.iter().map(|b| b.4).fold(0.0, f32::max);
            let (_, _, cr_max) = stats3(&st.craters.iter().map(|k| k.0).collect::<Vec<_>>());
            let cr_gone: u32 = st.craters.iter().map(|k| k.1).sum();
            let cr_r = st.craters.iter().map(|k| k.2).fold(0.0, f32::max);
            let (sd_avg, _, sd_max) = stats3(&st.set_downs.iter().map(|k| k.0).collect::<Vec<_>>());
            let written: u32 = st.set_downs.iter().map(|k| k.1).sum();
            let crushed: usize = st.set_downs.iter().map(|k| k.2).sum();
            let forced = st.set_downs.iter().filter(|k| k.4).count();
            let (_, sl_p99, sl_max) = stats3(&st.slice_ms);
            let (fm_avg, fm_p99, fm_max) = stats3(&st.frame_ms);
            let ok = |b: bool| if b { "sì" } else { "NO" };
            format!(
                concat!(
                    "{}; S4.6 urti {} ({} lasciati per il tetto), rotture {} ({} blocchi, lato medio {:.1} voxel, urto più forte {:.1} m/s, ",
                    "ms media {:.3} peggiore {:.3}), crateri {} ({} voxel, raggio massimo {:.2} m, ms peggiore {:.3}), pose {} ({} forzate ",
                    "a 8 s o dal regolatore; {} voxel scritti, {} schiacciati; ms per posa media {:.3} peggiore {:.3}; fetta p99 {:.3} ",
                    "peggiore {:.3}; {} tolte prima che le piastrelle le reggessero; {} pezzi minuscoli versati come macerie), macerie versate {} voxel, {} blocchi in macerie per i ",
                    "tetti, regolatore scattato {} volte ({} pezzi posati da lui); lavoro di urti e pose sul thread principale per frame ",
                    "media {:.3} p99 {:.3} peggiore {:.3} ms; CONTROLLI: voxel sospesi in {} zone su {} toccate [{}] -> {}; conservazione ",
                    "{:.1} % (voxel costruiti persi {} su {} delle zone colpite, {} tagliati) -> {}; voxel al loro posto {:.1} %; pezzi ",
                    "vivi alla fine {} -> {}; ultimo pezzo posato {:.1} s dopo l'ultimo urto -> {}"
                ),
                note, st.impacts, st.dropped, st.breaks.len(), blocks, side, v_max, bk_avg, bk_max, st.craters.len(), cr_gone, cr_r, cr_max,
                st.set_downs.len(), forced, written, crushed, sd_avg, sd_max, sl_p99, sl_max, st.held_late, st.tiny, st.poured, st.capped,
                st.regulated, st.forced_reg, fm_avg, fm_p99, fm_max, floating.len(), touched, floating.join(", "),
                ok(floating.is_empty()), kept * 100.0, lost, z0, run.cut_voxels, ok(kept >= 0.7), placed * 100.0, alive, ok(alive == 0),
                after, ok(after <= 20.0)
            )
        }
        _ => note,
    };
    info!("{} {}: {note}", cfg.measure.phase, cfg.measure.scenario);
    let row = format!(
        "{}\t{}\t{}\t{:.1}\t{worst:.2}\t{p99:.2}\t{vram}\t{ram}\t{note}\n",
        today(), cfg.measure.phase, cfg.measure.scenario, 1000.0 / avg.max(1e-6)
    );
    append_perf_row(&cfg.measure.perf_tsv, &row);
    if std::env::var("FRAME_LOG").is_ok() {
        eprintln!("chiusura della riga dei tagli: {:.1} ms (statistiche, nvidia-smi, riga)", t_fin.elapsed().as_secs_f64() * 1000.0);
    }
}

/// S4.1-S4.2, mode "collapse": builds the map, then for every zone times the copy and the analysis (median and worst of
/// 7, one thread), with the statics: the ratios at rest (the table of S4-SOLVER.md section 12, S4.2) and the ms of a
/// round. Then the [cuts] and their cascade, with no creak (each result falls at once, up to 20 checks a zone). One
/// row, no window.
fn run_collapse(cfg: &SpikeConfig) {
    use collapse::{Due, Part, analyse, apply, copy_zone};
    let cc = cfg.collapse.clone().expect("mode \"collapse\" needs a [collapse] section");
    let mats = materials::MaterialTable::from_list(&cfg.material).unwrap_or_else(|e| panic!("materials: {e}"));
    let vm = cfg.world.voxel_m;
    let params = collapse::statics_params(&cc, &mats, vm);
    let t0 = Instant::now();
    let mut world = voxel::VoxelWorld::from_cfg(&cfg.world);
    let out = worldgen::generate(&mut world, &cfg.map, vm, &mats);
    world.rebuild();
    if cfg.water.as_ref().is_some_and(|w| w.enabled) && cfg.render.water_voxels {
        water::Water::new(out.water_v).fill_initial(&mut world);
        world.rebuild();
    }
    println!("S4: map ready in {:.0} ms, {} zones, pillar_m {}", t0.elapsed().as_secs_f64() * 1000.0, out.zones.len(), cfg.map.pillar_m);
    let mut zones = collapse::Zones::from_gen(world.dims[0], world.dims[2], &out.zones);
    const REPS: usize = 7;
    struct Row {
        name: String,
        cells: usize,
        members: u32,
        loose: usize,
        failed: usize,
        util: statics::Util,
        copy: (f64, f64),
        analysis: (f64, f64),
        flood: f64,
        round: (f64, f64),
    }
    let med = |v: &mut Vec<f64>| -> (f64, f64) {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 2], *v.last().unwrap())
    };
    let mut rows = Vec::new();
    for i in 0..zones.list.len() {
        let (mut cp, mut an, mut fl, mut rd) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut last = None;
        for _ in 0..REPS {
            let c = copy_zone(&world, &zones, i);
            cp.push(c.copy_ms);
            let a = analyse(&c, &params);
            an.push(a.analysis_ms);
            fl.push(a.flood_ms);
            rd.push(a.round_ms.first().copied().unwrap_or(0.0));
            last = Some(a);
        }
        let a = last.unwrap();
        let r = Row {
            name: zones.list[i].zone.name.clone(),
            cells: a.n.iter().product(),
            members: a.members,
            loose: a.components.len(),
            failed: a.failed.len() + a.fallen.iter().map(|c| c.count as usize).sum::<usize>(),
            util: a.util,
            copy: med(&mut cp),
            analysis: med(&mut an),
            flood: med(&mut fl).0,
            round: med(&mut rd),
        };
        let u = &r.util;
        println!(
            "  {:<20} {:>7} celle {:>6} pieni | utilizzo {:.2} (carico {:.2} allo strato {}, momento {:.2} allo strato {}, sbalzo {:.2}, \
             ribaltamento {:.2}) cedono {} staccati {} | copia {:.3} ms, riempimento {:.3} ms, giro di statica {:.3} / {:.3} ms, analisi {:.3} / {:.3} ms",
            r.name, r.cells, r.members, u.worst(), u.crush, u.crush_y, u.moment, u.moment_y, u.span, u.tip, r.failed, r.loose,
            r.copy.0, r.flood, r.round.0, r.round.1, r.analysis.0, r.analysis.1
        );
        rows.push(r);
    }
    let standing = rows.iter().filter(|r| r.failed == 0 && r.loose == 0).count();
    let copy_worst = rows.iter().map(|r| r.copy.1).fold(0.0, f64::max);
    let round_worst = rows.iter().map(|r| r.round.1).fold(0.0, f64::max);
    let an_worst = rows.iter().map(|r| r.analysis.1).fold(0.0, f64::max);
    let biggest = rows.iter().filter(|r| r.name.starts_with("edificio")).max_by_key(|r| r.members).map(|r| r.name.clone()).unwrap_or_default();
    let fmt = |r: &Row| {
        format!(
            "{}: {} pieni, utilizzo {:.2} (carico {:.2}, momento {:.2}, sbalzo {:.2}, ribaltamento {:.2}), cedono {}, copia {:.3} ms, \
             riempimento {:.3} ms, giro di statica {:.3} ms (peggiore {:.3}), analisi {:.3} ms",
            r.name, r.members, r.util.worst(), r.util.crush, r.util.moment, r.util.span, r.util.tip, r.failed, r.copy.0, r.flood,
            r.round.0, r.round.1, r.analysis.0
        )
    };
    let named: Vec<String> = rows
        .iter()
        .filter(|r| r.name.starts_with("S4 ") || r.name == biggest)
        .map(|r| if r.name == biggest { format!("{} (il più grande)", fmt(r)) } else { fmt(r) })
        .collect();
    let failing: Vec<String> =
        rows.iter().filter(|r| r.failed > 0 || r.loose > 0).map(|r| format!("{} {:.2} ({} voxel)", r.name, r.util.worst(), r.failed)).collect();
    // The cuts: each one marks its zones; each zone due is copied, analysed and applied (no creak), again until it
    // stands or after 20 checks.
    world.track = true;
    let mut cut_notes = Vec::new();
    for k in cfg.cuts.as_ref().map(|c| c.cut.as_slice()).unwrap_or(&[]) {
        collapse::cut(&mut world, &zones, k, vm).unwrap_or_else(|| panic!("cut: no zone named {:?}", k.zone));
        world.flush_skip();
        world.commit();
        let edits = std::mem::take(&mut world.edits);
        zones.mark(&edits, 0.0);
        let due: Vec<usize> = (0..zones.list.len()).filter(|&i| zones.list[i].due == Due::Now).collect();
        for zi in due {
            zones.list[zi].due = Due::No;
            let (mut checks, mut removed, mut rounds) = (0, 0, Vec::new());
            loop {
                let a = analyse(&copy_zone(&world, &zones, zi), &params);
                checks += 1;
                rounds.extend(a.round_ms.iter().copied());
                let r1 = apply(&mut world, &mut zones, &a, &cc, Part::Loose, false).removed;
                let r2 = apply(&mut world, &mut zones, &a, &cc, Part::Statics, false).removed;
                world.commit();
                removed += r1 + r2;
                if r1 + r2 == 0 || checks >= 20 {
                    break;
                }
            }
            let line = format!(
                "taglio {:?} m in {}: {checks} controlli, {removed} voxel in polvere, giri di statica {}",
                k.band_m,
                zones.list[zi].zone.name,
                rounds.iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join("/")
            );
            println!("  {line}");
            cut_notes.push(line);
        }
    }
    let ram_mb = peak_ram_bytes() as f64 / 1048576.0;
    let note = format!(
        "solo CPU, un thread, nessuna finestra; pillar_m {}, pilastri interni sopra {} m; mediana e peggiore di {REPS} giri per zona; \
         {standing} zone su {} stanno in piedi da ferme{}; {}; tutte: copia peggiore {copy_worst:.3} ms, giro di statica peggiore \
         {round_worst:.3} ms, analisi peggiore {an_worst:.3} ms; {}; ram = working set di picco",
        cfg.map.pillar_m,
        cfg.map.inner_pillar_over_m,
        rows.len(),
        if failing.is_empty() { String::new() } else { format!(" (cedono: {})", failing.join(", ")) },
        named.join("; "),
        if cut_notes.is_empty() { "nessun taglio".to_string() } else { cut_notes.join("; ") }
    );
    let mc = &cfg.measure;
    let row = format!("{}\t{}\t{}\t-\t-\t-\t-\t{ram_mb:.0}\t{note}\n", today(), mc.phase, mc.scenario);
    append_perf_row(&mc.perf_tsv, &row);
    println!("{standing} of {} zones stand at rest; row written to {}", rows.len(), mc.perf_tsv);
}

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
