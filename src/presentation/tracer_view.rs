//! The tracers as glowing rods and the guns' muzzle flashes (visual parity V4; js/view.js iteration 192, the tracer
//! rods; js/systems/combat.js muzzle, tracer and sideCol; js/systems/tank.js coaxFx and COAX_LOOK @35266ce).
//!
//! A round the battle fires this step is caught once, right after the fight: its streak gets its side's colour (the
//! coax's own: every round, its tracers brighter), and the tank's gun and its coax flash at the muzzle; where a round
//! strikes, a puff of what it struck or a spark on a man or a hull. On screen each streak is a rod whose head flies the
//! path in the first 1/2.2 of `fx_tracer_life`, `fx_tracer_len` of the path long (at least `fx_tracer_min_m`), as wide
//! as `fx_tracer_px` pixels at any distance, then it draws in where it struck: a solid core brighter than white, in
//! blocks with the pixel filter ([`draw_tracers`]), and a coloured glow with the filter off. The battle's own list (`Battle::tracers`, the rules'
//! `tracer_s`) is not touched: its readers keep it as it was.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    config::GameConfig,
    presentation::camera::RtsCamera,
    systems::{
        combat::Battle,
        fx::{Fx, FxCfg, struck_at},
        gunnery::{Gun, muzzle},
        infantry::Side,
        tank::Tank,
    },
};

/// js/systems/combat.js sideCol: ours amber, the Horde red.
pub const SIDE_COL: [[f32; 3]; 2] = [[1.0, 0.75, 0.3], [1.0, 0.25, 0.15]];
/// How the coax's stream looks at each level of the Coassiale (js/systems/tank.js COAX_LOOK, iteration 192): a tracer
/// every `n` rounds, its colour, the muzzle flash's size. Brighter and denser as the level rises.
pub struct CoaxLook {
    /// A tracer every this many rounds.
    pub n: u32,
    /// The tracer's colour, linear 0-1.
    pub col: [f32; 3],
    /// The flash's size.
    pub flash: f32,
}

/// See [`CoaxLook`]: levels 0 to 3.
pub const COAX_LOOK: [CoaxLook; 4] = [
    CoaxLook { n: 3, col: [1.0, 0.55, 0.2], flash: 0.2 },
    CoaxLook { n: 2, col: [1.0, 0.68, 0.28], flash: 0.26 },
    CoaxLook { n: 2, col: [1.0, 0.8, 0.4], flash: 0.32 },
    CoaxLook { n: 1, col: [1.0, 0.92, 0.55], flash: 0.4 },
];

/// A coax tracer's colour at level `lvl` with the barrel at `heat` (0-1): past half heat it reddens (js coaxFx).
pub fn coax_color(lvl: u32, heat: f32) -> [f32; 3] {
    let c = COAX_LOOK[lvl.min(3) as usize].col;
    let hk = (heat - 0.5).max(0.0) * 2.0;
    [c[0], c[1] * (1.0 - hk * 0.45), c[2] * (1.0 - hk * 0.7)]
}
/// The spark where a round strikes a man or a hull: its life, seconds, its size, metres, and its tint.
const HIT_SPARK_S: f32 = 0.07;
/// See [`HIT_SPARK_S`].
const HIT_SPARK_M: f32 = 0.22;
/// See [`HIT_SPARK_S`].
const HIT_SPARK_COL: u32 = 0xfff0c8;
/// js/systems/tank.js: the coax's flash lives 0.05 s.
const COAX_FLASH_S: f32 = 0.05;
/// js/systems/tank.js fire: the 75 mm's muzzle is size 1.3.
const GUN_MUZZLE: f32 = 1.3;
/// js/systems/combat.js: tracers kept at most; js/view.js: rods drawn at most.
const MAX_STREAKS: usize = 600;
/// js/view.js: the head flies the path in the first 1/2.2 of the life.
const HEAD_SHARE: f32 = 2.2;
/// js/view.js: the core is 0.35 of the glow's width and 0.9 of its length; the glow's opacity.
const CORE_W: f32 = 0.35;
/// See [`CORE_W`].
const CORE_L: f32 = 0.9;
/// See [`CORE_W`].
const GLOW_A: f32 = 0.55;

/// One round's streak on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Streak {
    /// From the muzzle to where it struck, metres.
    pub from: Vec3,
    /// See `from`.
    pub to: Vec3,
    /// Its colour, 0-1 (squared for the glow so the bloom keeps its hue).
    pub col: [f32; 3],
    /// Seconds since it was fired.
    pub t: f32,
    /// Seconds its head takes to fly the path, and its whole life on screen (the flight, then the fade).
    pub flight: f32,
    /// See `flight`.
    pub life: f32,
    /// Its glow's width, pixels, and its shortest streak, metres.
    pub px: f32,
    /// See `px`.
    pub min_m: f32,
    /// What it throws where it lands, once its head gets there (the coax's: its picture is slower than its hit).
    pub land: Option<Land>,
}

/// What a round throws where it lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Land {
    /// A puff of what it struck.
    Puff(Vec3, crate::systems::fx::Struck),
    /// A spark on a man or a hull: at, life, size.
    Spark(Vec3, f32, f32),
    /// A splash in the water.
    Splash(Vec3),
}

impl Streak {
    /// A round's streak as every gun's: its head flies the path in the first 1/2.2 of `fx_tracer_life`.
    pub fn new(cfg: &FxCfg, from: Vec3, to: Vec3, col: [f32; 3], t: f32) -> Self {
        let life = cfg.tracer_life.max(1e-3);
        Self { from, to, col, t, flight: life / HEAD_SHARE, life, px: cfg.tracer_px, min_m: cfg.tracer_min_m, land: None }
    }

    /// The coax's: slower on screen (`fx_coax_speed`), wider and longer, and what it throws where it lands kept
    /// until its head gets there.
    pub fn coax(cfg: &FxCfg, from: Vec3, to: Vec3, col: [f32; 3], land: Option<Land>) -> Self {
        let flight = (from.distance(to) / cfg.coax_speed.max(1.0)).max(0.02);
        Self { from, to, col, t: 0.0, flight, life: flight + cfg.coax_fade_s.max(0.01), px: cfg.coax_px, min_m: cfg.coax_len_m, land }
    }
}

/// The streaks on screen and what the catch remembers between steps.
#[derive(Resource, Default, Debug)]
pub struct Streaks {
    /// The streaks, oldest first.
    pub list: Vec<Streak>,
    coax_n: u32,
    shots: Option<u32>,
    /// The mech's right arm's own gun's rounds fired, as last seen.
    arm_shots: Option<u32>,
}

impl Streaks {
    /// A streak on screen, the oldest one going past [`MAX_STREAKS`].
    pub fn push(&mut self, s: Streak) {
        if self.list.len() >= MAX_STREAKS {
            self.list.remove(0);
        }
        self.list.push(s);
    }
}

/// A rod this frame: its middle, its direction, its length and its fade (js/view.js), or `None` when there is
/// nothing to draw (too short, or faded out).
pub fn rod(cfg: &FxCfg, s: &Streak) -> Option<(Vec3, Vec3, f32, f32)> {
    let d = s.to - s.from;
    let l = d.length();
    if l < 0.05 {
        return None;
    }
    let h = (s.t / s.flight.max(1e-3)).min(1.0);
    let len = (h * l).min(s.min_m.max(cfg.tracer_len * l));
    let fade = if h < 1.0 { 1.0 } else { ((s.life - s.t) / (s.life - s.flight).max(1e-3)).max(0.0) };
    if len < 0.02 || fade <= 0.0 {
        return None;
    }
    let u = d / l;
    Some((s.from + d * h - u * len * 0.5, u, len, fade))
}

/// How many bullets draw one coax round fired every `rate_s` seconds, for about `bullets_s` on screen a second
/// (fx_coax_bullets_s), one at least: the coax's rate grows with its level, the bullets seen stay about the same.
///
/// ```
/// use rustline::presentation::tracer_view::coax_burst;
/// assert_eq!(coax_burst(13.0, 0.23), 3);
/// assert_eq!(coax_burst(13.0, 0.15), 2);
/// assert_eq!(coax_burst(13.0, 0.09), 1);
/// ```
pub fn coax_burst(bullets_s: f32, rate_s: f32) -> u32 {
    (bullets_s * rate_s).round().max(1.0) as u32
}

/// The gun's flash at the muzzle by its calibre (production/piano-armi.md I): the 75 mm's [`GUN_MUZZLE`], smaller for
/// the 25 mm, bigger for the 120 mm.
pub fn muzzle_size(calibre_mm: f32) -> f32 {
    if calibre_mm <= 0.0 { GUN_MUZZLE } else { (GUN_MUZZLE * (calibre_mm / 75.0).powf(0.7)).clamp(0.55, 1.8) }
}

/// Each fixed step, right after the fight: the rounds fired this step become streaks, the coax and the gun flash.
pub fn catch_rounds(
    cfg: Res<GameConfig>,
    battle: Option<Res<Battle>>,
    tanks: Query<(&Tank, &Gun)>,
    mut streaks: ResMut<Streaks>,
    mut fx: ResMut<Fx>,
    map: Option<Res<crate::world::VoxelMap>>,
    lo: Option<Res<crate::systems::loadout::Loadout>>,
    heavy: Option<Res<crate::systems::heavy::Heavy>>,
    (mut held, clock, arms): (Option<ResMut<super::soldier_model::HeldShots>>, Res<Time<Virtual>>, Option<Res<crate::systems::mech::MechArms>>),
) {
    let tank = tanks.iter().next();
    let now = clock.elapsed_secs();
    // the mech's right arm's own gun (mech.rs, a weapon that is not a heavy one): its flash and smoke at that arm's
    // muzzle as the main gun's at its own, out of its drawn barrel (the points named `.R`, arm_heavy.rs) else that
    // arm's fixed muzzle
    let arm = arms.as_deref().filter(|a| a.kind.is_none());
    let arm_gun = arm.and_then(|a| Some((a, a.gun.as_ref()?, a.cfg.as_deref()?, a.rules.as_ref()?)));
    if let (Some((t, _)), Some((a, g, ac, r))) = (tank, arm_gun)
        && streaks.arm_shots.is_some_and(|n| g.shots > n)
    {
        let fixed = muzzle(&ac.gun, &crate::systems::mech::arm_tank(t, r, 1.0));
        let w = a.weapon.as_deref().unwrap_or_default();
        let at = heavy.as_deref().map_or(fixed, |h| crate::systems::arm_heavy::right_points(&h.fx_points, w).nth(w, "FX.muzzle", g.shots as usize, fixed));
        let size = muzzle_size(ac.gun.calibre_mm);
        fx.muzzle(&cfg.fx, at, size);
        fx.muzzle_ring(&cfg.fx, at, Vec2::new(t.turret_yaw.sin(), t.turret_yaw.cos()), size);
    }
    streaks.arm_shots = arm_gun.map(|(_, g, _, _)| g.shots);
    if let Some((t, gun)) = tank {
        if streaks.shots.is_some_and(|n| gun.shots > n) {
            // out of the model's muzzle (FX.muzzle, a twin's two in turn), else the fixed one
            let fixed = muzzle(&cfg.gun, t);
            let at = match (&heavy, &lo) {
                (Some(h), Some(l)) => {
                    h.fx_points
                        .nth(&l.weapon, "FX.muzzle", gun.shots as usize, fixed)
                }
                _ => fixed,
            };
            let size = muzzle_size(cfg.gun.calibre_mm);
            fx.muzzle(&cfg.fx, at, size);
            fx.muzzle_ring(&cfg.fx, at, Vec2::new(t.turret_yaw.sin(), t.turret_yaw.cos()), size);
        }
        streaks.shots = Some(gun.shots);
    }
    let Some(b) = battle else { return };
    let lvl = lo.as_deref().map_or(0, |l| l.lvl("coax")).min(3);
    let look = &COAX_LOOK[lvl as usize];
    for tr in b.tracers.iter().filter(|t| t.age == 0.0) {
        let coax = tr.side == Side::Player && tr.by == crate::systems::combat::COAX_BY;
        // where it struck the ground or a wall, a puff of what it struck (V4c, js tracer: bulletPuff); on a man or a
        // hull, a spark; in the water a splash (js combat.js:238, tank.js:297): every round shows where it landed,
        // the coax's too (the director, 2026-12-17: «il feedback è insoddisfacente»), the coax's once its tracer
        // gets there, with a bigger spark (2026-12-19)
        let dir = (tr.to - tr.from).normalize_or_zero();
        let (spark_s, spark_m) = if coax { (cfg.fx.coax_spark_s, cfg.fx.coax_spark_m) } else { (HIT_SPARK_S, HIT_SPARK_M) };
        let land = map.as_deref().and_then(|m| match (crate::systems::fx::water_at(m, tr.to), struck_at(m, &cfg.fx, tr.to, dir)) {
            (Some(wl), _) => Some(Land::Splash(Vec3::new(tr.to.x, wl, tr.to.z))),
            (None, Some(s)) => Some(Land::Puff(tr.to, s)),
            (None, None) => Some(Land::Spark(tr.to - dir * 0.1, spark_s, spark_m)),
        });
        if coax {
            // one round of the battle drawn as bullets over its interval, about `fx_coax_bullets_s` a second whatever
            // the coax's rate by level, each landing a little apart (the hit and the damage are the round's, once):
            // every bullet drawn, the tracer ones (one in `n`) brighter
            let burst = coax_burst(cfg.fx.coax_bullets_s, cfg.combat.coax_rate_s);
            let gap = cfg.combat.coax_rate_s / burst as f32;
            let c = coax_color(lvl, b.coax_heat);
            for k in 0..burst {
                streaks.coax_n += 1;
                let n = streaks.coax_n;
                if k == 0 {
                    fx.flash(&cfg.fx, tr.from, COAX_FLASH_S, look.flash * (0.8 + 0.4 * (n as f32 * 0.618_034).fract()), 0);
                }
                let col = if n.is_multiple_of(look.n) { c } else { c.map(|v| v * cfg.fx.coax_ball) };
                let a = n as f32 * 2.399_963;
                let r = if k == 0 { 0.0 } else { cfg.fx.coax_jitter_m * (n as f32 * 0.618_034).fract().sqrt() };
                let off = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
                let land_k = land.map(|l| match l {
                    Land::Puff(p, s) => Land::Puff(p + off, s),
                    Land::Spark(p, life, size) => Land::Spark(p + off * 0.5, life, size),
                    Land::Splash(p) => Land::Splash(p + off),
                });
                let mut s = Streak::coax(&cfg.fx, tr.from, tr.to + off, col, land_k);
                s.t = -(k as f32) * gap;
                if streaks.list.len() >= MAX_STREAKS {
                    streaks.list.remove(0);
                }
                streaks.list.push(s);
            }
            continue;
        }
        let col = SIDE_COL[match tr.side {
            Side::Player => 0,
            Side::Raider => 1,
        }];
        // a man's round waits for his fire frame and leaves his weapon's muzzle (soldier_model::release_shots), what
        // it throws where it lands with its streak's head; a vehicle's gunner's, the men aboard's, at once
        if tr.by.0 != usize::MAX
            && let Some(h) = held.as_deref_mut()
        {
            h.list.push(super::soldier_model::HeldShot { by: tr.by, from: tr.from, to: tr.to, what: super::soldier_model::Held::Tracer(col, land), since: now, out_at: None });
            continue;
        }
        if let Some(l) = land {
            throw(&mut fx, &cfg.fx, l);
        }
        streaks.push(Streak::new(&cfg.fx, tr.from, tr.to, col, 0.0));
    }
}

/// What a round throws where it lands, into the effects.
fn throw(fx: &mut Fx, cfg: &FxCfg, l: Land) {
    match l {
        Land::Puff(at, s) => fx.bullet_puff(cfg, at, s),
        Land::Spark(at, life, size) => fx.flash(cfg, at, life, size, HIT_SPARK_COL),
        Land::Splash(at) => fx.bullet_splash(cfg, at),
    }
}

/// Each frame: the streaks age, the ones whose head got where they struck throw what they kept there, the spent ones
/// go.
pub fn age_streaks(cfg: Res<GameConfig>, time: Res<Time>, mut streaks: ResMut<Streaks>, mut fx: ResMut<Fx>) {
    let dt = time.delta_secs();
    for s in &mut streaks.list {
        s.t += dt;
        if s.t >= s.flight
            && let Some(l) = s.land.take()
        {
            throw(&mut fx, &cfg.fx, l);
        }
    }
    streaks.list.retain(|s| s.t < s.life);
}

/// Marks the two meshes of the rods.
#[derive(Component)]
pub struct TracerLayer;

/// The glow's and the core's meshes, replaced each frame.
#[derive(Default)]
pub struct RodMeshes {
    glow: Option<Handle<Mesh>>,
    core: Option<Handle<Mesh>>,
}

/// A flat rod facing the camera: four corners round `mid`, `len` long along `u`, `half` wide each side.
fn ribbon(pos: &mut Vec<[f32; 3]>, mid: Vec3, u: Vec3, len: f32, half: f32, eye: Vec3, right: Vec3) {
    let side = u.cross(eye - mid).try_normalize().unwrap_or(right) * half;
    let a = u * len * 0.5;
    for p in [mid - a - side, mid - a + side, mid + a + side, mid + a - side] {
        pos.push(p.to_array());
    }
}

/// A mesh of quads from corners and one colour per quad; with none, one quad of no size and no light (Bevy warns
/// every frame about a mesh without vertices).
fn quads(mut pos: Vec<[f32; 3]>, cols: &[[f32; 4]]) -> Mesh {
    let none = [[0.0; 4]];
    let cols = if cols.is_empty() {
        pos = vec![[0.0; 3]; 4];
        &none[..]
    } else {
        cols
    };
    let mut col = Vec::with_capacity(pos.len());
    let mut idx = Vec::with_capacity(cols.len() * 6);
    for (i, c) in cols.iter().enumerate() {
        col.extend_from_slice(&[*c; 4]);
        let b = (4 * i) as u32;
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// Each frame: the rods into two meshes. The core is solid, lit by nothing and brighter than white (it blooms), drawn
/// with the units (it lets a trace of light through, pixel_units.rs), so with the pixel filter on it goes in blocks
/// as they do and is at least a block wide, never lost between two; after it struck it shrinks into where it struck.
/// The soft glow round it is added to what is behind, and only with the filter off (a glow is not a pixel).
#[allow(clippy::too_many_arguments)]
pub fn draw_tracers(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    streaks: Res<Streaks>,
    cams: Query<(&GlobalTransform, &Projection, &Camera, Option<&super::pixel_units::PixelView>), With<RtsCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut layers: Local<RodMeshes>,
    (ramps, map): (Option<Res<super::ramps::RampField>>, Option<Res<crate::world::VoxelMap>>),
) {
    let Ok((cam, proj, camera, pv)) = cams.single() else { return };
    if layers.glow.is_none() {
        for core in [false, true] {
            let mesh = meshes.add(quads(Vec::new(), &[]));
            let mat = if core {
                StandardMaterial {
                    unlit: true,
                    double_sided: true,
                    cull_mode: None,
                    fog_enabled: false,
                    specular_transmission: super::pixel_units::PIXEL_TRANSMISSION,
                    ..default()
                }
            } else {
                StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, double_sided: true, cull_mode: None, fog_enabled: false, ..default() }
            };
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(materials.add(mat)), Transform::default(), NoFrustumCulling, NotShadowCaster, NotShadowReceiver, TracerLayer));
            if core {
                layers.core = Some(mesh);
            } else {
                layers.glow = Some(mesh);
            }
        }
    }
    let fov = match proj {
        Projection::Perspective(p) => p.fov,
        _ => 1.0,
    };
    let height = camera.logical_viewport_size().map_or(800.0, |s| s.y).max(200.0);
    let ppx = 2.0 * (fov * 0.5).tan() / height;
    // a block of the pixel filter, metres a metre away (its side is in the view's own pixels); blocks of one pixel (the
    // fine filter far out) are no blocks: the rounds keep their glow and width, as the smoke and the sparks do
    let blocks = pv.and_then(|v| v.blocks()).filter(|n| *n > 1.5);
    let phys = camera.physical_viewport_size().map_or(height, |s| s.y as f32).max(1.0);
    let block_m = blocks.map(|n| n * 2.0 * (fov * 0.5).tan() / phys);
    let (eye, right) = (cam.translation(), cam.right().as_vec3());
    let f = &cfg.fx;
    let hdr = f.tracer_hdr;
    let (mut gp, mut gc, mut cp, mut cc) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for s in &streaks.list {
        let Some((mut mid, mut u, mut len, fade)) = rod(f, s) else { continue };
        // an end on the ground sits on the drawn ground, not the column's top (src/presentation/ramps.rs)
        if let (Some(r), Some(map)) = (ramps.as_deref(), map.as_deref())
            && r.on()
        {
            let (mut a, mut b) = (mid - u * len * 0.5, mid + u * len * 0.5);
            let top = |p: Vec3| crate::systems::infantry::ground_y(map, Vec2::new(p.x, p.z));
            a.y -= r.sit_m(a, top(a));
            b.y -= r.sit_m(b, top(b));
            if a.distance(b) > 1e-4 {
                (mid, u, len) = ((a + b) * 0.5, (b - a).normalize(), a.distance(b));
            }
        }
        let dist = mid.distance(eye);
        let w = dist * ppx * s.px * 0.5;
        let c = s.col;
        if block_m.is_none() {
            ribbon(&mut gp, mid, u, len, w, eye, right);
            gc.push([c[0] * c[0] * hdr * fade, c[1] * c[1] * hdr * fade, c[2] * c[2] * hdr * fade, GLOW_A]);
        }
        // the core: whole while it flies, then drawn in to where it struck
        let (clen, cw) = (len * CORE_L * fade, block_m.map_or(w * CORE_W, |b| (w * CORE_W).max(dist * b * 0.5)));
        let head = mid + u * len * 0.5;
        ribbon(&mut cp, head - u * clen * 0.5, u, clen, cw, eye, right);
        cc.push([(0.3 + c[0] * 0.7) * hdr, (0.25 + c[1] * 0.7) * hdr, (0.2 + c[2] * 0.7) * hdr, 1.0]);
    }
    if let Some(h) = &layers.glow {
        let _ = meshes.insert(h, quads(gp, &gc));
    }
    if let Some(h) = &layers.core {
        let _ = meshes.insert(h, quads(cp, &cc));
    }
}

/// The effects run's look at the tracers (`--fx`, visual parity V4): half a second after the camera reaches the bank,
/// before the first round, a burst of streaks of both sides and the coax's crosses the view at a man's height, the
/// tank's gun flashes beside it, and two frames later the picture is saved as `porting-v4-tracers.png`.
pub fn tracer_shot(
    mode: Res<crate::core::RunMode>,
    cfg: Res<GameConfig>,
    time: Res<Time>,
    cams: Query<&GlobalTransform, With<RtsCamera>>,
    mut streaks: ResMut<Streaks>,
    mut fx: ResMut<Fx>,
    mut commands: Commands,
    mut step: Local<u32>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let crate::core::RunMode::Fx { dir, .. } = &*mode else { return };
    let Ok(cam) = cams.single() else { return };
    match *step {
        0 if time.elapsed_secs() >= cfg.fx_run.start_s + 0.5 => {
            // Halfway between the eye and what it looks at, in the open air where no slope hides them.
            let eye = cam.translation();
            let at = eye + cam.forward().as_vec3() * cfg.fx_run.cam_dist_m * 0.5;
            let (right, up) = (cam.right().as_vec3(), cam.up().as_vec3());
            let life = cfg.fx.tracer_life;
            for i in 0..9 {
                let k = i as f32;
                let from = at - right * 9.0 + up * (k - 4.0) * 0.55;
                let to = at + right * 9.0 + up * (k - 4.0) * 0.35;
                let col = [SIDE_COL[0], SIDE_COL[1], COAX_LOOK[0].col][i % 3];
                streaks.list.push(Streak::new(&cfg.fx, from, to, col, life * (0.12 + 0.05 * k)));
            }
            fx.muzzle(&cfg.fx, at - right * 5.0 - up * 2.5, GUN_MUZZLE);
            *step = 1;
        }
        1 | 2 => *step += 1,
        3 => {
            let _ = std::fs::create_dir_all(dir);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join("porting-v4-tracers.png")));
            *step = 4;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> FxCfg {
        toml::from_str(
            "max = 1\nwind = [0.0, 0.0]\nsmoke_alpha = 1.0\nblack_smoke = 1.0\nembers = 1.0\nglow = 1.0\nfire_cluster_m = 3.0\nfire_puffs = 40.0\nblast_min_k = 0.35\nbloom = 1.0\nbloom_threshold = 1.0\ntracer_life = 0.24\ntracer_len = 0.22\ntracer_min_m = 1.4\ntracer_px = 3.5\ntracer_hdr = 2.6\nfire_light = 30.0\nfire_occlude = 0.35
bullet_puff = 0.75
he_ring = 1.0
rocket_smoke = 1.8
puff_hard = []
puff_soft = []
water = 1.0",
        )
        .expect("fx config")
    }

    #[test]
    fn a_tracer_flies_its_path_then_fades_where_it_struck() {
        let c = cfg();
        let at = |t: f32| rod(&c, &Streak::new(&c, Vec3::ZERO, Vec3::Z * 50.0, [1.0; 3], t));
        // Born: nothing yet. A quarter into the flight: the head at 12.5 m, 11 m of streak behind it, full bright.
        assert!(at(0.0).is_none());
        let (mid, _, len, fade) = at(0.24 / 2.2 * 0.25).expect("flying");
        assert!((len - 11.0).abs() < 1e-3 && fade == 1.0, "{len} {fade}");
        assert!((mid.z - (12.5 - len / 2.0)).abs() < 1e-3);
        // Struck: the head at the end, fading over the rest of the life, gone at its end.
        let (_, _, _, f1) = at(0.18).expect("fading");
        assert!(f1 > 0.0 && f1 < 1.0);
        assert!(at(0.24).is_none());
    }

    #[test]
    fn a_short_shot_keeps_the_shortest_streak() {
        let c = cfg();
        let (_, _, len, _) = rod(&c, &Streak::new(&c, Vec3::ZERO, Vec3::X * 3.0, [1.0; 3], 0.2)).expect("drawn");
        assert!((len - 1.4).abs() < 1e-3, "0.22 x 3 m is under the 1.4 m floor: {len}");
    }

    #[test]
    fn a_coax_tracer_flies_slower_and_lands_its_puff_when_it_gets_there() {
        let c = cfg();
        let spark = Land::Spark(Vec3::Z * 48.0, 0.1, 0.4);
        let s = Streak::coax(&c, Vec3::ZERO, Vec3::Z * 48.0, [1.0; 3], Some(spark));
        // 48 m at 120 m/s: 0.4 s of flight, then 0.1 s of fade; a gun's round flies it in 0.11 s
        assert!((s.flight - 0.4).abs() < 1e-4 && (s.life - 0.5).abs() < 1e-4, "{} {}", s.flight, s.life);
        assert!(s.flight > Streak::new(&c, Vec3::ZERO, Vec3::Z * 48.0, [1.0; 3], 0.0).flight);
        // halfway the head is at 24 m, the streak its shortest 2.6 m or 22 % of the path (10.6 m) at most
        let (mid, _, len, fade) = rod(&c, &Streak { t: 0.2, ..s }).expect("flying");
        assert!(fade == 1.0 && (mid.z + len / 2.0 - 24.0).abs() < 1e-3, "{mid} {len}");
        assert!(rod(&c, &Streak { t: 0.5, ..s }).is_none(), "gone at the end of its life");
        assert!(rod(&c, &Streak { t: -0.05, ..s }).is_none(), "a bullet of the burst not fired yet is not drawn");
        assert_eq!(s.land, Some(spark), "kept till the head gets there");
    }

    #[test]
    fn the_muzzle_flash_grows_with_the_calibre() {
        assert_eq!(muzzle_size(75.0), GUN_MUZZLE);
        assert!(muzzle_size(25.0) < muzzle_size(75.0) && muzzle_size(120.0) > muzzle_size(105.0));
        assert_eq!(muzzle_size(0.0), GUN_MUZZLE, "a weapon with no calibre: the 75 mm's");
    }
}
