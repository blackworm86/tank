//! The heavy weapons on screen (porting, "armi pesanti"; js/view.js @35266ce, the beams): a railgun's or a laser's
//! beam drawn whole from end to end while it fades, as a thick glowing rod (a halo, a glow and a white-hot core, each
//! of its own colour, `laser_beam_w` and `laser_core_w` wide times the rod's factor) or a thin line (the rail's
//! crackling arcs), both brighter than white so they bloom; and the automatic run's look at them
//! (`RUSTLINE_AUTO_HEAVY=<weapon id>`).

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    campaign::CampaignRun,
    config::GameConfig,
    presentation::camera::RtsCamera,
    systems::{
        combat::Battle,
        gunnery::Gun,
        heavy::{Beam, Heavy, HeavyCfg, HeavyRound},
        hittable::Hulls,
        infantry::{Infantry, Side},
        loadout::{Catalog, Loadout},
        tank::Tank,
    },
};

/// js/view.js: the halo is 2.2 times the glow's width; the halo's, the glow's and the core's opacities.
const HALO_K: f32 = 2.2;
/// See [`HALO_K`].
const OPACITY: [f32; 3] = [0.22, 0.6, 0.95];
/// A thin line's width on screen, pixels.
const LINE_PX: f32 = 1.6;

/// Marks the beams' mesh.
#[derive(Component)]
pub struct BeamLayer;

/// A 0xRRGGBB colour as 0-1.
fn rgb(c: u32) -> [f32; 3] {
    [((c >> 16) & 0xff) as f32 / 255.0, ((c >> 8) & 0xff) as f32 / 255.0, (c & 0xff) as f32 / 255.0]
}

/// The quads of one beam this frame (js/view.js): (middle, direction, length, half width, colour with its strength),
/// none before it starts.
pub fn beam_quads(b: &Beam, hc: &HeavyCfg, now: f32, px_m: f32, hdr: f32) -> Vec<(Vec3, Vec3, f32, f32, [f32; 3])> {
    if b.t < 0.0 {
        return Vec::new();
    }
    let d = b.b - b.a;
    let l = d.length();
    if l < 0.02 {
        return Vec::new();
    }
    let (mid, u, k) = ((b.a + b.b) * 0.5, d / l, (1.0 - b.t / b.life).max(0.0));
    match b.rod {
        None => vec![(mid, u, l, px_m * LINE_PX * 0.5, b.col.map(|c| c * k * hdr))],
        Some(r) => {
            let fl = 0.85 + 0.15 * (now * 70.0 + b.a.x).sin();
            let w = [hc.beam_w * HALO_K * fl * r.rw, hc.beam_w * fl * r.rw, hc.core_w * r.rw];
            [r.hc, r.gc, r.cc]
                .iter()
                .enumerate()
                .map(|(i, &c)| {
                    let a = OPACITY[i] * k * (0.35 + 0.65 * r.w) * hdr;
                    (mid, u, l, w[i].max(px_m * 0.5), rgb(c).map(|v| v * a))
                })
                .collect()
        }
    }
}

/// Each frame: the beams into one mesh, added to what is behind them.
#[allow(clippy::too_many_arguments)]
pub fn draw_beams(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    time: Res<Time>,
    heavy: Res<Heavy>,
    hc: Option<Res<HeavyCfg>>,
    // rats5: the mech's right arm's beams too (arm_heavy.rs)
    arms: Option<Res<crate::systems::mech::MechArms>>,
    cams: Query<(&GlobalTransform, &Projection, &Camera), With<RtsCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut layer: Local<Option<Handle<Mesh>>>,
) {
    let (Some(hc), Ok((cam, proj, camera))) = (hc, cams.single()) else { return };
    if layer.is_none() {
        let mesh = meshes.add(quads(Vec::new(), &[]));
        let mat = materials.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, double_sided: true, cull_mode: None, fog_enabled: false, ..default() });
        commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat), Transform::default(), NoFrustumCulling, NotShadowCaster, NotShadowReceiver, BeamLayer));
        *layer = Some(mesh);
    }
    let fov = match proj {
        Projection::Perspective(p) => p.fov,
        _ => 1.0,
    };
    let height = camera.logical_viewport_size().map_or(800.0, |s| s.y).max(200.0);
    let ppx = 2.0 * (fov * 0.5).tan() / height;
    let (eye, right) = (cam.translation(), cam.right().as_vec3());
    let (mut pos, mut col) = (Vec::new(), Vec::new());
    let now = time.elapsed_secs();
    for b in heavy.beams.iter().chain(arms.iter().flat_map(|a| a.heavy.beams.iter())) {
        let px_m = ((b.a + b.b) * 0.5).distance(eye) * ppx;
        for (mid, u, len, half, c) in beam_quads(b, &hc, now, px_m, cfg.fx.tracer_hdr) {
            let side = u.cross(eye - mid).try_normalize().unwrap_or(right) * half;
            let a = u * len * 0.5;
            for p in [mid - a - side, mid - a + side, mid + a + side, mid + a - side] {
                pos.push(p.to_array());
            }
            col.push([c[0], c[1], c[2], 1.0]);
        }
    }
    if let Some(h) = &*layer {
        let _ = meshes.insert(h, quads(pos, &col));
    }
}

/// Each frame, after the controls: with the rocket salvo mounted and the game running, Shift held is the marking
/// (js `updateHeavy`: each left click lays a mark at the point under the mouse, a right click takes the last back),
/// and the right button does not fire the coax while Shift is held.
pub fn salvo_input(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    paint: Res<super::paint::Paint>,
    vt: Res<Time<Virtual>>,
    mut controls: ResMut<crate::systems::PlayerControls>,
    mut heavy: ResMut<Heavy>,
    actives: Option<Res<crate::systems::active::Actives>>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    // the gas cannon: Tab switches gas and smoke (production/piano-armi.md H)
    if heavy.kind == Some("gas") && !vt.is_paused() && keys.just_pressed(KeyCode::Tab) {
        heavy.gas_on = !heavy.gas_on;
    }
    // an armed active system takes Shift (active_input)
    if heavy.kind != Some("salvo") || vt.is_paused() || actives.is_some_and(|a| a.armed.is_some()) {
        heavy.shift = heavy.auto_shift;
        return;
    }
    heavy.shift = shift || heavy.auto_shift;
    if !shift {
        return;
    }
    controls.coax = false;
    if buttons.just_pressed(MouseButton::Left)
        && !paint.over_ui()
        && let Some(m) = controls.mouse
    {
        heavy.clicks.push(m);
    }
    if buttons.just_pressed(MouseButton::Right) {
        heavy.unclicks += 1;
    }
}

/// The seeker's lock ring: this far outside the body, metres; this many dashes; turning this fast, radians a second.
const SEEK_RING_OUT_M: f32 = 0.8;
/// See [`SEEK_RING_OUT_M`].
const SEEK_DASHES: usize = 12;
/// See [`SEEK_RING_OUT_M`].
const SEEK_RING_SPIN: f32 = 1.2;

/// Each frame: the salvo's marks laid and queued (rings on the ground, js `state.marks`); an armed active system's
/// points, the smoke's with the cloud it will make (js `aim.cloud`), the rockets' with how far they may miss.
pub fn draw_marks(
    heavy: Res<Heavy>,
    // rats5: the mech's right arm's salvo marks too (arm_heavy.rs)
    arms: Option<Res<crate::systems::mech::MechArms>>,
    actives: Option<Res<crate::systems::active::Actives>>,
    controls: Res<crate::systems::PlayerControls>,
    tanks: Query<&Tank>,
    hulls: Option<Res<crate::systems::hittable::Hulls>>,
    mut gizmos: Gizmos,
) {
    let flat = |p: Vec3| Isometry3d::new(p + Vec3::Y * 0.15, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
    let right = arms.iter().flat_map(|a| a.heavy.marks.iter().chain(a.heavy.queue.iter())).collect::<Vec<_>>();
    for &p in heavy.marks.iter().chain(heavy.queue.iter()).chain(right) {
        gizmos.circle(flat(p), 1.0, Color::srgb(1.0, 0.69, 0.25)).resolution(32);
        gizmos.circle(flat(p), 0.25, Color::srgb(1.0, 0.69, 0.25)).resolution(12);
    }
    // the seeker's lock (sheet m49): a dashed orange ring round the body it is locking, its dashes lit as the lock
    // grows and turning; whole and bright once locked
    if let (Some(id), Some(hl)) = (heavy.seek, hulls.as_deref())
        && let Some(m) = hl.marks.iter().find(|m| m.id == id)
    {
        let k = (heavy.seek_t / heavy.seek_need.max(0.1)).min(1.0);
        let (c, r) = (Vec3::new(m.pos.x, m.y + 0.2, m.pos.y), m.rad + SEEK_RING_OUT_M);
        let spin = heavy.t * SEEK_RING_SPIN;
        let at = |a: f32| c + Vec3::new(a.cos(), 0.0, a.sin()) * r;
        let step = std::f32::consts::TAU / SEEK_DASHES as f32;
        for i in 0..SEEK_DASHES {
            let lit = (i as f32 + 0.5) / SEEK_DASHES as f32 <= k;
            let col = Color::srgb(1.0, 0.63, 0.19).with_alpha(if lit { 1.0 } else { 0.3 });
            let a0 = spin + i as f32 * step;
            let a1 = a0 + step * if k >= 1.0 { 0.95 } else { 0.55 };
            gizmos.line(at(a0), at((a0 + a1) * 0.5), col);
            gizmos.line(at((a0 + a1) * 0.5), at(a1), col);
        }
    }
    let Some(a) = actives else { return };
    let Some((id, _)) = &a.armed else { return };
    let smoke = id == "smoke";
    let (col, r) = if smoke { (Color::srgb(0.81, 0.78, 0.74), a.rules.smoke_r) } else { (Color::srgb(1.0, 0.69, 0.25), a.rules.rocket_scatter + 1.5) };
    // a smoke grenade picked by a click: its reach round the tank, and its cloud where the mouse would throw it
    if smoke
        && a.pts.is_empty()
        && let (Some(m), Ok(tk)) = (controls.mouse, tanks.single())
    {
        let reach = a.rules.reach(id);
        gizmos.circle(flat(Vec3::new(tk.pos.x, tk.y, tk.pos.y)), reach, col.with_alpha(0.35)).resolution(64);
        let p = crate::systems::active::within(tk.pos, m.xz(), reach);
        let at = Vec3::new(p.x, if p.distance(m.xz()) > 0.5 { tk.y } else { m.y }, p.y);
        gizmos.circle(flat(at), r, col.with_alpha(0.5)).resolution(64);
        gizmos.circle(flat(at), 0.25, col).resolution(12);
    }
    for &p in &a.pts {
        gizmos.circle(flat(p), if smoke { 1.2 } else { r }, col).resolution(32);
        if smoke {
            gizmos.circle(flat(p), r, col.with_alpha(0.5)).resolution(64);
        }
        gizmos.circle(flat(p), 0.25, col).resolution(12);
    }
}

/// Each frame: the radar's blips on the ground, pulsing red rings that fade before the next sweep (js `drawBlips3D`).
pub fn draw_blips(radar: Option<Res<crate::systems::active::Passives>>, map: Option<Res<crate::world::VoxelMap>>, mut gizmos: Gizmos) {
    let (Some(r), Some(map)) = (radar, map) else { return };
    if r.radar <= 0.0 {
        return;
    }
    let a = (1.0 - r.age * 0.8).max(0.15);
    let col = Color::srgba(1.0, 0.42, 0.29, a);
    for &b in &r.blips {
        let p = Vec3::new(b.x, map.height_at(b.x, b.y) + 0.5, b.y);
        let flat = Isometry3d::new(p, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
        gizmos.circle(flat, 1.2 + (r.age * 2.4) % 1.8, col).resolution(24);
        gizmos.circle(flat, 0.25, col).resolution(8);
    }
}

/// Each frame, after the controls are read: keys 1-6 fire the active systems in the order of their slots
/// (js `sysKey`, only while driving: not in the pause, not over a screen or the order menu); with one armed that is
/// aimed by a click (`aim.click`, the smoke), the left button fires it at that point and the right calls it off, the
/// gun and the coax keeping still till the button is up; with another armed, Shift held lays its points with the left
/// button (taking the gun's and the coax's clicks) and takes the last back with the right, and letting Shift go fires
/// it (js `sysAiming`).
#[allow(clippy::too_many_arguments)]
pub fn active_input(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    paint: Res<super::paint::Paint>,
    vt: Res<Time<Virtual>>,
    screen: Res<super::interface::Screen>,
    menu: Option<Res<super::ordermenu::OrderMenu>>,
    mut controls: ResMut<crate::systems::PlayerControls>,
    mut a: ResMut<crate::systems::active::Actives>,
    (cat, lo): (Option<Res<Catalog>>, Option<Res<Loadout>>),
    tanks: Query<&Tank>,
    mut hold: Local<bool>,
) {
    // a click that threw a system holds the gun and the coax till the buttons are up
    if *hold {
        if buttons.any_pressed([MouseButton::Left, MouseButton::Right]) {
            controls.trigger = false;
            controls.coax = false;
        } else {
            *hold = false;
        }
    }
    let driving = !vt.is_paused() && *screen == super::interface::Screen::Play && menu.as_ref().is_none_or(|m| m.open.is_none());
    if !driving {
        a.shift = false;
        return;
    }
    if let (Some(cat), Some(lo)) = (cat.as_deref(), lo.as_deref()) {
        // interface v03: the systems' boxes, keys 1 to 6 (the modular tank's six slots, design/ratti-nuove-unita.md
        // §1.3; with Alt the digits regroup the men picked, cards.rs)
        const KEYS: [KeyCode; 6] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];
        for id in &lo.systems {
            if let Some(k) = lo.sys_key(cat, id)
                && KEYS.get(k as usize - 1).is_some_and(|key| keys.just_pressed(*key))
            {
                a.press.push(id.clone());
            }
        }
    }
    let Some((id, _)) = a.armed.clone() else {
        a.shift = false;
        return;
    };
    if cat.as_deref().and_then(|c| c.system(&id)).is_some_and(|s| s.aim_click) {
        controls.trigger = false;
        controls.coax = false;
        a.shift = false;
        if buttons.just_pressed(MouseButton::Left)
            && !paint.over_ui()
            && let (Some(m), Ok(tk)) = (controls.mouse, tanks.single())
        {
            let p = crate::systems::active::within(tk.pos, m.xz(), a.rules.reach(&id));
            let y = if p.distance(m.xz()) > 0.5 { tk.y } else { m.y };
            a.armed = None;
            a.pts.clear();
            a.fire.push((id, vec![Vec3::new(p.x, y, p.y)]));
            *hold = true;
        } else if buttons.just_pressed(MouseButton::Right) && !paint.over_ui() {
            // called off: the next press of its key arms it again
            a.press.push(id);
            *hold = true;
        }
        return;
    }
    if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        a.shift = true;
        controls.trigger = false;
        controls.coax = false;
        if buttons.just_pressed(MouseButton::Left)
            && !paint.over_ui()
            && let (Some(m), Ok(tk)) = (controls.mouse, tanks.single())
        {
            let p = crate::systems::active::within(tk.pos, m.xz(), a.rules.reach(&id));
            let y = if p.distance(m.xz()) > 0.5 { tk.y } else { m.y };
            a.lay(Vec3::new(p.x, y, p.y));
        }
        if buttons.just_pressed(MouseButton::Right) {
            a.pts.pop();
        }
    } else if a.shift {
        a.shift = false;
        let pts = std::mem::take(&mut a.pts);
        a.armed = None;
        a.fire.push((id, pts));
    }
}

/// Each frame: a ring where each heavy round will land (js tank.js `launch`: the mortar's mark), shrinking as it
/// falls.
pub fn draw_landings(rounds: Query<&HeavyRound>, mut gizmos: Gizmos) {
    for r in &rounds {
        let k = (r.life / 4.0).clamp(0.3, 1.0);
        let flat = Isometry3d::new(r.to + Vec3::Y * 0.15, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
        gizmos.circle(flat, r.blast * k, Color::srgb(1.0, 0.69, 0.25)).resolution(40);
    }
}

/// A mesh of quads from corners and one colour per quad; with none, one quad of no size (Bevy warns about a mesh
/// without vertices).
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

/// What the automatic run looks at for a target and a count.
type Seen<'w> = (Option<Res<'w, Infantry>>, Option<Res<'w, Hulls>>, Option<Res<'w, Battle>>);

/// The tank, the heavy rounds in the air and the camera, for the automatic run.
type Views<'w, 's> = (Query<'w, 's, (&'static Tank, &'static Gun)>, Query<'w, 's, &'static HeavyRound>, Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<RtsCamera>>);

/// The automatic run's look at a heavy weapon (`RUSTLINE_AUTO_HEAVY=<weapon id>`, with `--campaign`): 2 s into the
/// sector the weapon is mounted; the turret is laid on the nearest raider or vehicle in range (else straight ahead),
/// and once on line the trigger is held to a full charge and let go (the laser: held 1.2 s, the beam on); with the shot on screen the game is paused, the
/// picture saved as `porting-armi-<id>.png`, the game resumed, and the run says what the shot struck.
#[allow(clippy::too_many_arguments)]
pub fn auto_heavy(
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    run: Option<Res<CampaignRun>>,
    play: Option<Res<crate::campaign::sector::SectorPlay>>,
    (cat, lo): (Option<Res<Catalog>>, Option<ResMut<Loadout>>),
    mut heavy: ResMut<Heavy>,
    mut vt: ResMut<Time<Virtual>>,
    (inf, hulls, battle): Seen,
    (tanks, rounds, cams): Views,
    mut st: Local<(u8, f32, u32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.as_ref().and_then(|r| r.auto.clone()) else { return };
    let Some(id) = std::env::var_os("RUSTLINE_AUTO_HEAVY").and_then(|v| v.into_string().ok()) else { return };
    // only in the sector, the campaign's screen shut (the first launch shows the region only)
    if !play.is_some_and(|p| p.ready) || run.as_ref().is_some_and(|r| r.screen != crate::campaign::ScreenMode::Shut) {
        return;
    }
    let (Some(cat), Some(mut lo)) = (cat, lo) else { return };
    let Ok((tank, gun)) = tanks.single() else { return };
    let now = real.elapsed_secs();
    match st.0 {
        0 => *st = (1, now, 0),
        1 if now - st.1 > 2.0 => {
            if cat.weapon(&id).is_none() {
                eprintln!("rustline armi pesanti: {id}: arma sconosciuta");
                *st = (9, now, 0);
                return;
            }
            lo.weapon = id.clone();
            if !lo.weapons_owned.contains(&id) {
                lo.weapons_owned.push(id.clone());
            }
            // the target: the nearest raider or vehicle within the weapon's range, else 30 m ahead
            let range = cat.weapon(&id).map_or(60.0, |w| w.range_m);
            let near = cat.weapon(&id).map_or(8.0, |w| (w.min_m + 3.0).max(8.0));
            let mut best: Option<(f32, Vec3)> = None;
            // on screen, clear of the HUD's panels (the picture must show it)
            let shown = |p: Vec3| {
                cams.single().ok().and_then(|(c, g)| c.world_to_viewport(g, p).ok()).is_some_and(|v| {
                    let size = cams.single().ok().and_then(|(c, _)| c.logical_viewport_size()).unwrap_or(Vec2::new(1920.0, 1080.0));
                    v.x > size.x * 0.25 && v.x < size.x * 0.8 && v.y > size.y * 0.2 && v.y < size.y * 0.8
                })
            };
            let mut take = |p: Vec3| {
                let d = p.xz().distance(tank.pos);
                if d > near && d < range * 0.9 && shown(p) && best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, p));
                }
            };
            for s in inf.iter().flat_map(|i| i.squads.iter()).filter(|s| s.side == Side::Raider) {
                for m in s.soldiers.iter().filter(|m| m.alive()) {
                    take(Vec3::new(m.pos.x, m.y, m.pos.y));
                }
            }
            // the Horde's vehicles, never an obstacle of the map (crate::systems::hittable::targets)
            for m in hulls.iter().flat_map(|h| h.marks.iter()).filter(|m| m.id < crate::systems::hittable::PROP_BASE) {
                take(Vec3::new(m.pos.x, m.y, m.pos.y));
            }
            // none: a point on screen 35 m (past the least distance) from the tank
            let r = 35.0_f32.max(near + 2.0).min(range * 0.85);
            let ring = (0..16).map(|i| {
                let a = i as f32 / 16.0 * std::f32::consts::TAU;
                Vec3::new(tank.pos.x + a.sin() * r, tank.y, tank.pos.y + a.cos() * r)
            });
            let ahead = Vec3::new(tank.pos.x + tank.heading.sin() * r, tank.y, tank.pos.y + tank.heading.cos() * r);
            let at = best.map(|(_, p)| p).or_else(|| ring.clone().find(|p| shown(*p))).unwrap_or(ahead);
            println!("rustline armi pesanti: {id} montata, bersaglio a {:.0} m", at.xz().distance(tank.pos));
            heavy.auto_aim = Some(at);
            *st = (2, now, 0);
        }
        2 if now - st.1 > 4.0 && st.2 == 0 => {
            println!("rustline armi pesanti: in attesa, torretta in linea {}, ricarica {:.1}, mira {:?}", tank.aligned, gun.reload, heavy.auto_aim);
            st.2 = 1;
        }
        // the salvo: four marks round the target, Shift let go, a look once the first rocket bursts
        2 if heavy.kind == Some("salvo") && now - st.1 > 1.5 => {
            let at = heavy.auto_aim.unwrap_or(Vec3::new(tank.pos.x, tank.y, tank.pos.y));
            heavy.auto_shift = true;
            heavy.clicks = [Vec3::ZERO, Vec3::X * 4.0, Vec3::Z * 4.0, Vec3::new(-3.0, 0.0, -3.0)].iter().map(|o| at + *o).collect();
            *st = (50, now, 0);
        }
        50 if now - st.1 > 0.3 => {
            println!("rustline armi pesanti: {} segni, razzi {:?}", heavy.marks.len(), heavy.pod);
            heavy.auto_shift = false;
            *st = (51, now, 0);
        }
        51 => {
            let n = rounds.iter().count() as u32;
            if n < st.2 {
                *st = (41, now, battle.as_ref().map_or(0, |b| b.kills));
            } else {
                st.2 = n;
            }
        }
        2 if tank.aligned && gun.reload <= 0.0 && now - st.1 > 1.5 => {
            heavy.auto_hold = true;
            *st = (3, now, 0);
        }
        // the howitzer: let go once the shell is away, and look when it bursts
        3 if heavy.kind == Some("howitzer") && !rounds.is_empty() => {
            heavy.auto_hold = false;
            *st = (40, now, battle.as_ref().map_or(0, |b| b.kills));
        }
        3 if heavy.kind == Some("howitzer") && now - st.1 > 3.0 && st.2 == 0 => {
            println!("rustline armi pesanti: l'obice non spara: {:?}", heavy.why);
            st.2 = 1;
        }
        40 if rounds.is_empty() => *st = (41, now, st.2),
        41 if now - st.1 > 0.9 => {
            vt.pause();
            *st = (5, now, st.2);
        }
        // the railgun: let go at a full charge; the laser: keep the beam on a while
        3 if heavy.kind != Some("howitzer") && (heavy.kind == Some("rail") && heavy.charge >= 1.0) || (heavy.kind != Some("rail") && now - st.1 > 1.2) => {
            heavy.auto_hold = heavy.kind != Some("rail");
            *st = (4, now, battle.as_ref().map_or(0, |b| b.kills));
        }
        4 if heavy.beams.iter().any(|b| b.rod.is_some_and(|r| r.rw >= 0.5) && (b.t > 0.05 || heavy.kind != Some("rail"))) => {
            // the shot is on screen: hold the world still for the picture
            vt.pause();
            *st = (5, now, st.2);
        }
        5 if now - st.1 > 0.4 => {
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join(format!("porting-armi-{id}.png"));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            let rods = heavy.beams.iter().filter(|b| b.rod.is_some()).count();
            println!("rustline armi pesanti: sparato, {} raggi e {} archi a schermo, calore {:.2}, screenshot {}", rods, heavy.beams.len() - rods, heavy.heat, path.display());
            *st = (6, now, st.2);
        }
        6 if now - st.1 > 0.6 => {
            vt.unpause();
            heavy.auto_hold = false;
            let kills = battle.as_ref().map_or(0, |b| b.kills);
            println!("rustline armi pesanti: predoni uccisi dal colpo {}, ricarica {:.1} s su {:.1}", kills.saturating_sub(st.2), gun.reload, cfg.gun.reload_s);
            heavy.auto_aim = None;
            *st = (7, now, 0);
        }
        _ => {}
    }
}

/// The automatic run of the soldiers' Jobs (`--campaign` with `RUSTLINE_AUTO_JOBS=1`): once the field is laid, a
/// recruit gets the XP of a level and a rifleman the XP of two, the recruit's choice of a new Job opens on his card, and
/// after a moment the picture is saved as `porting-interfaccia-mestieri.png`; the run says each man's Job, level, XP
/// and what his card would offer.
/// The field the Jobs run works on: the infantry, the battle, the map.
type JobsField<'w> = (Option<ResMut<'w, Infantry>>, Option<ResMut<'w, Battle>>, Option<ResMut<'w, crate::world::VoxelMap>>);

#[allow(clippy::too_many_arguments)]
pub fn auto_jobs(
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    run: Option<Res<CampaignRun>>,
    play: Option<Res<crate::campaign::sector::SectorPlay>>,
    (jobs, mut floats, mut pick): (Option<Res<crate::systems::jobs::Jobs>>, ResMut<crate::systems::jobs::JobFloats>, ResMut<crate::systems::jobs::JobPick>),
    (inf, battle, map): JobsField,
    mut st: Local<(u8, f32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.as_ref().and_then(|r| r.auto.clone()) else { return };
    if std::env::var_os("RUSTLINE_AUTO_JOBS").is_none() || !play.is_some_and(|p| p.ready) || run.as_ref().is_some_and(|r| r.screen != crate::campaign::ScreenMode::Shut) {
        return;
    }
    let (Some(jobs), Some(mut inf), Some(mut b)) = (jobs, inf, battle) else { return };
    if !jobs.ready {
        return;
    }
    let now = real.elapsed_secs();
    let find = |inf: &Infantry, kind: &str| {
        inf.squads.iter().enumerate().filter(|(_, q)| q.side == crate::systems::infantry::Side::Player).find_map(|(s, q)| {
            q.soldiers.iter().position(|m| m.alive() && cfg.role.get(m.role).is_some_and(|r| r.id == kind)).map(|i| (s, i))
        })
    };
    match st.0 {
        0 => *st = (1, now),
        1 if now - st.1 > 0.3 => {
            let r = &jobs.rules;
            if let Some(at) = find(&inf, "recruit") {
                crate::systems::jobs::give(&jobs, &cfg, &mut inf, Some(&mut b), &mut floats, at, r.rank_xp[0] + 2.0);
                pick.0 = Some((at.0, at.1, 300.0));
            }
            if let Some(at) = find(&inf, "rifle") {
                crate::systems::jobs::give(&jobs, &cfg, &mut inf, Some(&mut b), &mut floats, at, r.rank_xp[1] + 1.0);
                if pick.0.is_none() {
                    pick.0 = Some((at.0, at.1, 300.0));
                }
            }
            *st = (2, now);
        }
        2 if now - st.1 > 0.5 => {
            let path = std::path::Path::new(&dir).join("porting-interfaccia-mestieri.png");
            let men: Vec<String> = inf
                .squads
                .iter()
                .filter(|q| q.side == crate::systems::infantry::Side::Player)
                .flat_map(|q| q.soldiers.iter())
                .map(|m| {
                    let k = cfg.role.get(m.role).map_or("", |r| r.id.as_str());
                    format!("{k} {} xp {:.0} vita {:.0}/{:.0} scelte {:?}", m.job.rank, m.job.xp, m.hp, m.max_hp, jobs.rules.options(k, m.job.rank))
                })
                .collect();
            eprintln!("rustline mestieri: {}; screenshot {}", men.join("; "), path.display());
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            *st = (3, now);
        }
        // the trades' works: an engineer's row of sandbags and a machine gunner's nest beside the first squad
        3 if now - st.1 > 0.6 => {
            pick.0 = None;
            if let Some(mut map) = map
                && let Some(bag) = map.materials.id_of("BAG")
                && let Some(q) = inf.squads.iter().find(|q| q.side == crate::systems::infantry::Side::Player && q.soldiers.iter().any(|m| m.alive()))
                && let Some(m) = q.soldiers.iter().find(|m| m.alive())
            {
                let men: Vec<Vec2> = inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.alive()).map(|m| m.pos).collect();
                let (at, y) = (m.pos, m.y);
                let skip = cfg.world.skip_boxes_per_commit;
                let row = crate::systems::jobs::place_bags(&mut map, bag, at + Vec2::new(-4.0, 0.0), std::f32::consts::PI, None, &men, skip);
                let nest = crate::systems::jobs::place_bags(&mut map, bag, at + Vec2::new(4.0, 0.0), std::f32::consts::PI, Some((jobs.trade.nest_arc, jobs.trade.nest_radius)), &men, skip);
                floats.0.push((Vec3::new(at.x - 4.0, y + 2.2, at.y), "sacchi di sabbia".into(), 0xe0c890));
                floats.0.push((Vec3::new(at.x + 4.0, y + 2.2, at.y), "nido di mitragliatrice".into(), 0xe0c890));
                eprintln!("rustline sacchi: fila {row} celle, nido {nest} celle presso ({:.1}, {:.1})", at.x, at.y);
            }
            *st = (4, now);
        }
        4 if now - st.1 > 0.8 => {
            let path = std::path::Path::new(&dir).join("porting-interfaccia-sacchi.png");
            eprintln!("rustline sacchi: screenshot {}", path.display());
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            *st = (5, now);
        }
        _ => {}
    }
}

/// The automatic run's look at our tank's damage (`RUSTLINE_AUTO_DAMAGE=1`, with `--campaign`): 2 s into the sector a
/// track is broken, the gun jammed and the gunner wounded (`own_damage.rs`) and the coax heated to 0.85; 0.6 s later
/// the picture is saved as `porting-interfaccia-danni.png` and the run says what the panel reads and how fast the
/// tank may now go.
#[allow(clippy::too_many_arguments)]
pub fn auto_damage(
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    run: Option<Res<CampaignRun>>,
    play: Option<Res<crate::campaign::sector::SectorPlay>>,
    own: Option<ResMut<crate::systems::own_damage::OwnDamage>>,
    battle: Option<ResMut<Battle>>,
    mut st: Local<(u8, f32)>,
) {
    use crate::systems::armour::Comp;
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.as_ref().and_then(|r| r.auto.clone()) else { return };
    if std::env::var_os("RUSTLINE_AUTO_DAMAGE").is_none() || !play.is_some_and(|p| p.ready) || run.as_ref().is_some_and(|r| r.screen != crate::campaign::ScreenMode::Shut) {
        return;
    }
    let (Some(mut od), Some(mut b)) = (own, battle) else { return };
    let now = real.elapsed_secs();
    match st.0 {
        0 => *st = (1, now),
        1 if now - st.1 > 0.3 && od.ready => {
            for c in [Comp::Tracks, Comp::Gun, Comp::Gunner, Comp::Commander] {
                let (_, word) = od.hit(c, &mut || 0.99);
                b.say("Equipaggio", word);
            }
            b.coax_heat = 0.85;
            *st = (2, now);
        }
        2 if now - st.1 > 0.4 => {
            let path = std::path::Path::new(&dir).join("porting-interfaccia-danni.png");
            let s = od.scale(&cfg.tank);
            eprintln!(
                "rustline danni: cingolo {} motore {} cannone {} (giù {}), cannoniere {}; velocità {:.1} su {:.1} m/s, torretta {:.0} su {:.0} gradi/s; calore coassiale {:.2}; radio {:.0} m (capocarro {}); screenshot {}",
                od.comps.tracks, od.comps.engine, od.comps.gun, od.gun_down(), od.comps.gunner, s.speed_m_s, cfg.tank.speed_m_s, s.turret_deg_s, cfg.tank.turret_deg_s, b.coax_heat, cfg.infantry.radio_range_m, od.comps.commander, path.display()
            );
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            *st = (3, now);
        }
        _ => {}
    }
}

/// What the active systems' automatic run reads to report: the men, the fog, the radar.
type Looked<'w> = (Option<Res<'w, Infantry>>, Option<Res<'w, crate::systems::fog::Fog>>, Option<Res<'w, crate::systems::active::Passives>>);

/// The automatic run's look at the active systems (`RUSTLINE_AUTO_ACTIVE=1`, with `--campaign`): 0.3 s into the sector
/// the five are mounted, turbo, repair and ping fired, the smoke thrown 25 m ahead and the salvo's four rockets laid
/// round a point 35 m ahead; 3 fight seconds later the picture is saved as `porting-interfaccia-sistemi.png` and the run says
/// what runs, how long each waits, and whether a raider's line to the tank crosses the cloud. With `RUSTLINE_AUTO_HULL=1`
/// too, the hulls' first systems instead (the director, 2026-12-18): the Unità medica, the smoke, the NOS and the blade
/// mounted, the three worked, the smoke thrown 15 m ahead; the picture is `abilita-scafi-sistemi.png`.
#[allow(clippy::too_many_arguments)]
pub fn auto_active(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Option<Res<CampaignRun>>,
    play: Option<Res<crate::campaign::sector::SectorPlay>>,
    mut lo: Option<ResMut<Loadout>>,
    mut a: ResMut<crate::systems::active::Actives>,
    (inf, fog, radar): Looked,
    tanks: Query<&Tank>,
    mut st: Local<(u8, f32)>,
) {
    let passive = std::env::var_os("RUSTLINE_AUTO_PASSIVE").is_some();
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.as_ref().and_then(|r| r.auto.clone()) else { return };
    if (std::env::var_os("RUSTLINE_AUTO_ACTIVE").is_none() && !passive) || !play.is_some_and(|p| p.ready) || run.as_ref().is_some_and(|r| r.screen != crate::campaign::ScreenMode::Shut) {
        return;
    }
    let Ok(tk) = tanks.single() else { return };
    let now = real.elapsed_secs();
    let ahead = |d: f32| Vec3::new(tk.pos.x + tk.heading.sin() * d, tk.y, tk.pos.y + tk.heading.cos() * d);
    match st.0 {
        0 => *st = (1, now),
        1 if now - st.1 > 0.3 && a.ready_rules => {
            if passive {
                if let Some(lo) = lo.as_deref_mut() {
                    lo.systems = ["radar", "medbay", "autorep", "cage"].map(String::from).to_vec();
                }
                let known = fog.as_deref().map_or(0, |f| f.exp_t.iter().filter(|e| **e == 1).count());
                eprintln!("rustline passivi: montati radar, infermeria, autoriparante, gabbia; celle esplorate {known}");
                *st = (2, a.t);
                return;
            }
            if std::env::var_os("RUSTLINE_AUTO_HULL").is_some() {
                if let Some(lo) = lo.as_deref_mut() {
                    lo.systems = ["medbay", "smoke", "turbo", "blade"].map(String::from).to_vec();
                }
                for id in ["medbay", "turbo", "blade"] {
                    a.press.push(id.into());
                }
                a.fire.push(("smoke".into(), vec![ahead(15.0)]));
                *st = (6, a.t);
                return;
            }
            if let Some(lo) = lo.as_deref_mut() {
                lo.systems = ["smoke", "turbo", "repair", "ping", "salvo"].map(String::from).to_vec();
            }
            for id in ["turbo", "repair", "ping"] {
                a.press.push(id.into());
            }
            a.fire.push(("smoke".into(), vec![ahead(25.0)]));
            let c = ahead(35.0);
            a.fire.push(("salvo".into(), [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z].map(|d| c + d * 4.0).to_vec()));
            *st = (6, a.t);
        }
        // the rockets and the canister in the air, their trails behind them (Fx::trail)
        6 if a.t - st.1 > 0.9 => {
            let path = std::path::Path::new(&dir).join("porting-interfaccia-scie.png");
            eprintln!("rustline sistemi: razzi e fumogeno in volo; screenshot {}", path.display());
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            *st = (2, st.1);
        }
        2 if passive && (a.t - st.1 > 6.0 || now > 90.0) => {
            let path = std::path::Path::new(&dir).join("porting-interfaccia-passivi.png");
            let known = fog.as_deref().map_or(0, |f| f.exp_t.iter().filter(|e| **e == 1).count());
            let r = radar.as_deref();
            eprintln!(
                "rustline passivi: radar {} m, blip {}, età {:.2}; celle esplorate {known}; screenshot {}",
                r.map_or(0.0, |r| r.radar),
                r.map_or(0, |r| r.blips.len()),
                r.map_or(0.0, |r| r.age),
                path.display()
            );
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            *st = (3, now);
        }
        2 if !passive && std::env::var_os("RUSTLINE_AUTO_HULL").is_some() && (a.t - st.1 > 3.0 || now > 90.0) => {
            let path = std::path::Path::new(&dir).join("abilita-scafi-sistemi.png");
            let waits: Vec<String> = ["medbay", "smoke", "turbo", "blade"].iter().map(|id| format!("{id} {:.0}", a.wait(id))).collect();
            eprintln!(
                "rustline sistemi: unità medica {} (carica {:.0}%), NOS {}, lama {}, nuvole {}, attese [{}]; screenshot {}",
                if a.medbay_on { "accesa" } else { "spenta" },
                a.medbay_left() * 100.0,
                a.turbo(),
                a.t < a.blade_until,
                a.clouds.len(),
                waits.join(", "),
                path.display()
            );
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            *st = (3, now);
        }
        2 if !passive && (a.t - st.1 > 3.0 || now > 90.0) => {
            let path = std::path::Path::new(&dir).join("porting-interfaccia-sistemi.png");
            let waits: Vec<String> = ["smoke", "turbo", "repair", "ping", "salvo"].iter().map(|id| format!("{id} {:.0}", a.wait(id))).collect();
            let behind = inf.as_deref().map_or(0, |i| {
                let eye = Vec3::new(tk.pos.x, tk.y + 2.0, tk.pos.y);
                let far = ahead(60.0) + Vec3::Y * 1.6;
                usize::from(!crate::systems::combat::sees(&i.nav, eye, far))
            });
            eprintln!(
                "rustline sistemi: turbo {}, riparazione {}, impulso {} (nebbia: {} cerchi), nuvole {} (griglia di vista: {}, nebbia: {}), razzi in coda {}, attese [{}], la linea a 60 m davanti attraverso la cortina: {}; screenshot {}",
                a.turbo(),
                a.t < a.repair_until,
                a.t < a.ping_until,
                fog.as_deref().map_or(0, |f| f.pinged.len()),
                a.clouds.len(),
                inf.as_deref().map_or(0, |i| i.nav.smokes.len()),
                fog.as_deref().map_or(0, |f| f.smokes.len()),
                a.salvo.as_ref().map_or(0, |s| s.1),
                waits.join(", "),
                if behind == 1 { "bloccata" } else { "libera" },
                path.display()
            );
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            *st = (3, now);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::heavy::Rod;

    fn hc() -> HeavyCfg {
        HeavyCfg { beam_w: 0.16, core_w: 0.06, ..Default::default() }
    }

    #[test]
    fn a_rod_has_three_layers_and_fades_and_a_late_arc_waits() {
        let rod = Rod { w: 1.0, gc: 0x2a8cff, hc: 0x4fb8ff, cc: 0xeef8ff, rw: 0.8 };
        let mut b = Beam { a: Vec3::ZERO, b: Vec3::new(10.0, 0.0, 0.0), col: [0.5, 0.8, 1.0], t: 0.0, life: 1.0, rod: Some(rod) };
        let q = beam_quads(&b, &hc(), 0.0, 0.001, 1.0);
        assert_eq!(q.len(), 3);
        assert!(q[0].3 > q[1].3 && q[1].3 > q[2].3, "halo wider than glow wider than core");
        b.t = 0.5;
        let half = beam_quads(&b, &hc(), 0.0, 0.001, 1.0);
        assert!(half[2].4[2] < q[2].4[2], "it fades");
        let arc = Beam { t: -0.1, rod: None, ..b };
        assert!(beam_quads(&arc, &hc(), 0.0, 0.001, 1.0).is_empty());
    }
}
