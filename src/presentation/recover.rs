//! The graphics card lost while playing (the driver out of memory, or the window left on an integrated GPU): the
//! renderer starts again and the battle goes on, where Bevy's own answer is to quit. The engine makes its pipelines and
//! sends its assets again by itself, those the main world still holds; what the game writes straight into textures (the
//! voxels, the burnt ground, the tread marks, the ramps) is sent again as it is now ([`super::voxel_render::resend_after_loss`]).
//! Each loss is added to `saves/crolli.txt` with the memory in use, the reason the player's log cannot show.

use std::{
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use bevy::{
    mesh::skinning::SkinnedMesh,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        error_handler::{ErrorType, RenderError, RenderErrorHandler, RenderErrorPolicy},
        render_resource::PollType,
        renderer::RenderDevice,
        settings::{MemoryHints, WgpuFeatures, WgpuSettings},
        view::{ExtractedWindow, SurfaceData},
    },
};

/// `RUSTLINE_LOSE_GPU=8,20`: the device is destroyed those seconds after the start, to see the game come back.
pub const LOSE_GPU_ENV: &str = "RUSTLINE_LOSE_GPU";

/// `RUSTLINE_GPU_TIME`: the GPU's time of each render pass is measured (src/lib.rs).
pub const GPU_TIME_ENV: &str = "RUSTLINE_GPU_TIME";

/// How the renderer is asked for, at the start and after a loss: the card's memory taken in small blocks (Bevy's own
/// choice reserves 128 to 256 MB at a time, most of it unused, and an integrated GPU shares it with the whole PC); the
/// lost card's blocks then go back too, all but those the engine's passes still hold.
pub fn gpu_settings() -> WgpuSettings {
    let mut s = WgpuSettings { memory_hints: MemoryHints::MemoryUsage, ..default() };
    if std::env::var_os(GPU_TIME_ENV).is_some() {
        s.features = WgpuFeatures::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
            | WgpuFeatures::TIMESTAMP_QUERY
            | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_ENCODERS
            | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_PASSES;
    }
    s
}

/// More losses than this within [`WINDOW_S`] and the game quits as before: a card that cannot hold it would flash on
/// and off for ever.
pub const MOST: usize = 3;
/// See [`MOST`], seconds.
pub const WINDOW_S: f64 = 60.0;

/// When the program started, for the losses' times.
static START: LazyLock<Instant> = LazyLock::new(Instant::now);

/// When the card was lost, seconds from the start, the newest last.
#[derive(Resource, Default, Debug)]
pub struct GpuLosses(pub Vec<f64>);

impl GpuLosses {
    /// Notes a loss at `now_s`: whether the renderer may start again.
    ///
    /// ```
    /// use rustline::presentation::recover::GpuLosses;
    /// let mut l = GpuLosses::default();
    /// assert!(l.lost(10.0) && l.lost(20.0) && l.lost(30.0), "three in a minute");
    /// assert!(!l.lost(40.0), "the fourth is too many");
    /// assert!(l.lost(200.0), "long after, it may again");
    /// ```
    pub fn lost(&mut self, now_s: f64) -> bool {
        self.0.retain(|t| now_s - t < WINDOW_S);
        self.0.push(now_s);
        self.0.len() <= MOST
    }
}

/// Between a loss and the renderer's new start: on from the loss, off once the render world says it started.
#[derive(Resource, Default)]
struct Waiting(bool);

/// What the render world tells the main one: it has started (again).
#[derive(Resource, Clone, Default)]
struct Started(Arc<AtomicBool>);

/// Main world, while the renderer is away: every skin counts as changed. The new renderer has none and takes only those
/// that changed (bevy_pbr skin.rs `extract_skins`), and a soldier drawn without his skin is an error that quits the game.
fn skins_again(mut waiting: ResMut<Waiting>, started: Res<Started>, mut skins: Query<&mut SkinnedMesh>) {
    if !waiting.0 {
        return;
    }
    waiting.0 = !started.0.swap(false, Ordering::Relaxed);
    for mut s in &mut skins {
        s.set_changed();
    }
}

/// The memory line of the report: the game's on the card, the program's, the PC's free and all of it (bytes; `None`:
/// the driver does not say).
///
/// ```
/// use rustline::presentation::recover::memory_line;
/// let mb = 1 << 20;
/// assert_eq!(memory_line(Some(700 * mb), 1300 * mb, 900 * mb, 16000 * mb, 0), "scheda 700 MB, gioco 1300 MB, liberi sul PC 900 di 16000 MB, file di paging libero 0 MB");
/// ```
pub fn memory_line(card: Option<u64>, game: u64, free: u64, all: u64, swap_free: u64) -> String {
    let mb = |b: u64| b >> 20;
    let card = card.map_or_else(|| "ignota".to_string(), |b| format!("{} MB", mb(b)));
    format!("scheda {card}, gioco {} MB, liberi sul PC {} di {} MB, file di paging libero {} MB", mb(game), mb(free), mb(all), mb(swap_free))
}

/// The memory now ([`memory_line`]).
fn memory_now(device: Option<&RenderDevice>) -> String {
    use sysinfo::{ProcessesToUpdate, System};
    let card = device.and_then(|d| d.wgpu_device().generate_allocator_report()).map(|r| r.total_reserved_bytes);
    let mut s = System::new();
    s.refresh_memory();
    let me = sysinfo::get_current_pid().ok();
    if let Some(p) = me {
        s.refresh_processes(ProcessesToUpdate::Some(&[p]), false);
    }
    let game = me.and_then(|p| s.process(p)).map_or(0, sysinfo::Process::memory);
    memory_line(card, game, s.available_memory(), s.total_memory(), s.free_swap())
}

/// The answer to a renderer's error: a lost card or one out of memory starts again, anything else (the game using it
/// wrongly) quits as Bevy does.
fn answer(error: &RenderError, main_world: &mut World, render_world: &mut World) -> RenderErrorPolicy {
    let ours = matches!(error.ty, ErrorType::DeviceLost | ErrorType::OutOfMemory);
    let now = START.elapsed().as_secs_f64();
    let again = ours && main_world.get_resource_or_init::<GpuLosses>().lost(now);
    let memory = memory_now(render_world.get_resource::<RenderDevice>());
    let focused = main_world.query::<&Window>().iter(main_world).next().map_or("ignota", |w| if w.focused { "davanti" } else { "dietro" });
    let what = if again { "la grafica riparte" } else { "il gioco si chiude" };
    println!("rustline grafica: scheda persa ({:?} {}), {what}; {memory}", error.ty, error.description);
    crate::core::crash::note(&format!("scheda grafica persa ({:?} {}), {what}", error.ty, error.description), &format!("dopo {now:.0} s, finestra {focused}; {memory}"));
    if again {
        if let Some(s) = main_world.get_resource::<Started>() {
            s.0.store(false, Ordering::Relaxed);
        }
        main_world.insert_resource(Waiting(true));
        return RenderErrorPolicy::Recover(gpu_settings().into());
    }
    main_world.write_message(AppExit::error());
    RenderErrorPolicy::StopRendering
}

/// Render world, each time the renderer starts: the window is taken again, and what the game writes by itself into the
/// textures must go again.
fn ask_resend(mut commands: Commands, windows: Query<Entity, With<ExtractedWindow>>, uploads: Option<Res<super::voxel_render::UploadQueue>>, started: Res<Started>) {
    // the window's surface belongs to the old card and the engine keeps it: dropped here, it makes another
    for w in &windows {
        commands.entity(w).remove::<(ExtractedWindow, SurfaceData)>();
    }
    started.0.store(true, Ordering::Relaxed);
    // (none in the viewer, visore.rs: it has no map)
    if let Some(uploads) = uploads {
        let mut u = uploads.lock();
        u.resend = u.textures.is_some();
    }
}

/// Render world, with [`LOSE_GPU_ENV`]: the device destroyed at the seconds asked.
fn lose_on_purpose(device: Res<RenderDevice>, mut left: Local<Option<Vec<f64>>>) {
    let left = left.get_or_insert_with(|| {
        let mut v: Vec<f64> = std::env::var(LOSE_GPU_ENV).unwrap_or_default().split(',').filter_map(|s| s.trim().parse().ok()).collect();
        v.sort_by(|a, b| b.total_cmp(a));
        v
    });
    if left.last().is_some_and(|t| START.elapsed().as_secs_f64() >= *t) {
        left.pop();
        println!("rustline prova: la scheda grafica viene persa apposta");
        // what is being read back is finished first: it would find its buffer gone, which a refused frame does not do
        let _ = device.poll(PollType::wait_indefinitely());
        device.wgpu_device().destroy();
        // a destroyed device tells it is lost only when polled, a refused frame at once
        let _ = device.poll(PollType::wait_indefinitely());
    }
}

/// The renderer that starts again.
pub struct RecoverPlugin;

impl Plugin for RecoverPlugin {
    fn build(&self, app: &mut App) {
        LazyLock::force(&START);
        let started = Started::default();
        app.init_resource::<GpuLosses>()
            .init_resource::<Waiting>()
            .insert_resource(started.clone())
            .insert_resource(RenderErrorHandler(answer))
            .add_systems(Last, skins_again);
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.insert_resource(started).add_systems(RenderStartup, ask_resend);
        if std::env::var_os(LOSE_GPU_ENV).is_some() {
            // after the frame is sent, as when the driver refuses it
            render.add_systems(Render, lose_on_purpose.after(RenderSystems::PostCleanup));
        }
    }
}
