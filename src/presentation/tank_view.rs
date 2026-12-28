//! The tank on screen: the keys and the mouse into [`PlayerControls`], the model (boxes and cylinders until the Blender
//! model, P6+), the shells and the blasts' flashes. The gunner's sight is drawn on the HUD (src/presentation/reticle.rs).
//! The numbers are `[tank_model]` of config/game.toml.
//!
//! The automatic runs (`--smoke`, `--shot`) have no player: [`script_controls`] aims ahead of the tank and holds the
//! trigger, so they draw and measure the shots too.

use bevy::{prelude::*, window::PrimaryWindow};
use serde::Deserialize;

use crate::{
    config::GameConfig,
    core::RunMode,
    systems::{
        PlayerControls, TankPrev,
        fog::Fog,
        gunnery::{DrawnMan, Gun, Shell, cursor_aim, slide_aim},
        infantry::{Infantry, Side},
        tank::Tank,
    },
    world::{MapLand, VoxelMap, damage::ray_hit},
};

/// A fitted module of `[tank_model] modules`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ModuleCfg {
    /// Its model, `{hull}` standing for the hull model's file name.
    pub model: String,
    /// The socket types it fits, in order of preference.
    pub fits: Vec<String>,
    /// Its size: across, up, out (m).
    pub size: [f32; 3],
}

/// `[tank_model] pilot_flame`: the small flame always lit at a flamethrower's nozzle, as on a real one (director,
/// 2026-12-18): a tongue of fire made of the same plumes as every fire in the game (plumes.rs), at the weapon model's
/// `PILOT` point, flickering.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PilotFlameCfg {
    /// How far the tongue reaches ahead of the nozzle (m).
    pub length_m: f32,
    /// Its radius at the nozzle (m).
    pub radius_m: f32,
    /// How hot it burns (the plumes' 0 smoke only .. 1.5 white-hot).
    pub heat: f32,
    /// How fast it flickers (Hz).
    pub flicker_hz: f32,
    /// How much it flickers: its length swings by this share, its width by half.
    pub flicker_k: f32,
}

/// `[tank_model]` of config/game.toml: the drawn tank and the sight's colours.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TankModelCfg {
    /// The Blender model under assets/ (visual parity V3, src/presentation/vehicle_model.rs); the boxes below stand in
    /// until it is read, or when it cannot be. Empty: the boxes only.
    pub model: String,
    /// The main weapon drawn on the model in place of the plain barrel (js/assets.js WEAPON_TAG: the c75 is WC75).
    pub weapon_tag: String,
    /// Each hull's model (js/assets.js `assetFor('hull:' + id)`): the hull picked sets `model` from it.
    #[serde(default)]
    pub models: std::collections::HashMap<String, String>,
    /// The hulls' wrecks, by hull id (the Rats' `ratti_<id>_distrutto.glb`, design/ratti-nuove-unita.md §5): drawn in
    /// the hull's place when it dies (src/presentation/hull_wreck.rs). A hull without one blows up as before.
    #[serde(default)]
    pub wrecks: std::collections::HashMap<String, String>,
    /// The springs of a hull on wheels of its own (the Rats' modular tank) and the hovertank's flight
    /// (src/presentation/suspension.rs, design/ratti-nuove-unita.md 1.2, 1.3).
    #[serde(default)]
    pub sprung: super::suspension::SprungCfg,
    #[serde(default)]
    pub hover: super::suspension::HoverCfg,
    /// The hovertank's dust, spray and glow under it, to show it flies (hover_fx.rs).
    #[serde(default)]
    pub hover_fx: super::hover_fx::HoverFxCfg,
    /// The main weapons drawn in Blender and their level groups' tag (js/assets.js WEAPON_TAG): the weapon mounted
    /// picks the one shown on the model.
    #[serde(default)]
    pub weapon_tags: std::collections::HashMap<String, String>,
    /// The main weapons made as assets of their own on the standard mount (design/pipeline-modelli.md 4.1), by weapon
    /// id: their model (MANT, GUN, FX.muzzle). A hull with the mount (`SOCK.gun.1`) shows the one mounted there.
    #[serde(default)]
    pub weapon_models: std::collections::HashMap<String, String>,
    /// The polygonal rounds by weapon id (the Studio's phase 9 sheets): their model, its pieces `BODY_*` merged into
    /// one body, the nose along +z, drawn at scale 1. A weapon without one keeps its glowing capsule.
    #[serde(default)]
    pub projectile_models: std::collections::HashMap<String, String>,
    /// A weapon model's pilot flame (its `PILOT` part, the flamethrower's): always lit, flickering. Absent: not drawn.
    #[serde(default)]
    pub pilot_flame: Option<PilotFlameCfg>,
    /// The Horde's vehicles' models by kind (js/assets.js RAIDER_ROLE, `raider:<kind>`); a kind without one is drawn as
    /// boxes.
    #[serde(default)]
    pub units: std::collections::HashMap<String, String>,
    /// The riders the Horde's vehicles carry in sight, by kind (the bike's biker): his model, at the vehicle's origin,
    /// its clip `guida` made on the vehicle's saddle (src/presentation/rider_view.rs). A kind without one carries none.
    #[serde(default)]
    pub riders: std::collections::HashMap<String, String>,
    /// The Horde's structures modelled by hand (the Studio's phase 18, tools/asset-pipeline/modelli/mano_src/
    /// orda_strutture.py), by id: the whole one (`gabbia`) and its second state (`gabbia_aperta`, `palo_radio_abbattuto`,
    /// `deposito_distrutto` ...), polygonal and destroyed whole. The viewer shows them; play keeps its stand-ins until
    /// they are linked.
    #[serde(default)]
    pub structures: std::collections::HashMap<String, String>,
    /// The flags and drapes of the occupied villages (tools/asset-pipeline/modelli/mano_src/bandiere.py), by id: the
    /// factions' flag (`bandiera`, its seven cloths the meshes `TELO.<faction>`, one shown at a time), the Horde's
    /// drape (`drappo`) and their second states (`bandiera_abbattuta`, `drappo_bruciato`). The viewer shows them.
    #[serde(default)]
    pub banners: std::collections::HashMap<String, String>,
    /// The Merchants' vehicles modelled by hand (tools/asset-pipeline/modelli/mano_src/mercanti_*.py), by id: the
    /// road-train's tractor (`motrice`, its pin `FX.hitch`) and trailer (`rimorchio`, its drawbar `TIMONE`) apart, the
    /// trailer parked as a shop (`rimorchio_negozio`), their wrecks (`_distrutta`, `_distrutto`). The vehicle
    /// contract's nodes; the viewer shows them, play links them with the Merchants (F4).
    #[serde(default)]
    pub merchants: std::collections::HashMap<String, String>,
    /// The other factions' vehicles modelled by hand (tools/asset-pipeline/modelli/mano_src/coloni_furgone.py ...),
    /// by faction id then by id: the whole one and its wreck (`furgone`, `furgone_distrutto`), with the vehicle
    /// contract's nodes. The viewer shows them in «Fazioni / <id> / mezzi»; play keeps its stand-ins until they are
    /// linked.
    #[serde(default)]
    pub faction_vehicles: std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    /// The other factions' structures and objects modelled by hand (a tent, a totem, a generator ...), by faction id
    /// then by id, with their second state (`tenda_distrutta`), polygonal and destroyed whole. The viewer shows them in
    /// «Fazioni / <id> / oggetti».
    #[serde(default)]
    pub faction_things: std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    /// The fitted modules (design/asset-pipeline.md, Modules), by look id: their model (`{hull}` the hull model's
    /// name), the socket types they fit and their size (assets/specs/<id>.json `fits`, `size`).
    #[serde(default)]
    pub modules: std::collections::HashMap<String, ModuleCfg>,
    /// The looks mounted on the sockets. Empty in play as in the JS (js/modules.js SHOW_UPGRADE_LOOKS: the systems
    /// with Blender levels show those); a look named here shows its module.
    #[serde(default)]
    pub looks: Vec<String>,
    /// The model's metres to the world's (data/ world.model_veh_scale).
    pub model_scale: f32,
    /// How often the tank blowing up throws its turret (data/ world.veh_turret_toss).
    pub turret_toss: f32,
    /// The hull's box: width, height, length (m), its bottom above the ground (m), its colour.
    pub hull_size_m: [f32; 3],
    pub hull_y_m: f32,
    pub hull_color: u32,
    /// The tracks: a box each side (width, height, length), its centre this far off the middle, its colour.
    pub track_size_m: [f32; 3],
    pub track_x_m: f32,
    pub track_color: u32,
    /// The turret: radius, height, sides, its centre this far forward of the hull's, its colour.
    pub turret_radius_m: f32,
    pub turret_height_m: f32,
    pub turret_sides: u32,
    pub turret_z_m: f32,
    pub turret_color: u32,
    /// The gun's mount this far forward of the turret's centre; the barrel's radius. The barrel reaches the gun's
    /// muzzle (`[gun]`), so the line of fire starts at its tip.
    pub mount_z_m: f32,
    pub barrel_radius_m: f32,
    /// The drawn gun's limits relative to the hull, degrees up and down (js/view.js; the shot ignores them).
    pub elev_max_deg: f32,
    pub depress_deg: f32,
    /// A shell in flight: radius and colour (emissive).
    pub shell_radius_m: f32,
    pub shell_color: u32,
    /// The sight (js hud.js `drawReticle`, iteration 181): the scatter ring's least radius (m); the cross's clear
    /// centre and arms (px); the ring's line (px); the reload arc's gap out of the ring (m); how much the ring swells
    /// as the gun comes on line and how fast it settles (s); the tether; the swing past which the traverse arc shows
    /// (degrees) and its radius (m); the gun's ring while the coax is held (opacity).
    pub ring_min_m: f32,
    pub cross_gap_px: f32,
    pub cross_len_px: f32,
    pub ring_w_px: f32,
    pub reload_pad_m: f32,
    pub snap: f32,
    pub snap_s: f32,
    pub tether: bool,
    pub traverse_deg: f32,
    pub traverse_r_m: f32,
    pub coax_dim: f32,
    /// Farthest the mouse's ray looks for the ground, metres.
    pub pick_max_m: f32,
    /// The aim passing a man's edge, the turret laid: it slides along the cross's ray at this share of the turret's
    /// speed (`gunnery::slide_aim`), for a turn of at most `aim_slide_deg` degrees; past it, or at 0, it jumps.
    pub aim_slide_k: f32,
    /// See `aim_slide_k`.
    pub aim_slide_deg: f32,
}

/// sRGB 0xRRGGBB as a colour.
/// A colour from `0xRRGGBB` (sRGB).
pub fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Keys and mouse into the controls: W/S, A/D, Caps Lock the pace, the left button the trigger, Tab the round, the
/// right button the coax (neither while Shift is held, the multi-target aim) and Enter to leave by the exit (outside the tactical pause, where the right button gives
/// orders), and the point under the mouse, found by marching the camera's ray through the voxels (js/view.js
/// pickWorld) and through the figures of the men and the vehicles the player sees ([`aim_figures`]): the point of the
/// ray on the first thing it meets, for every weapon alike ([`cursor_aim`]; the director, 2026-12-28), so it is always
/// under the cross.
#[allow(clippy::too_many_arguments)]
pub fn read_controls(
    cfg: Res<GameConfig>,
    mode: Res<RunMode>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    // the 3D camera only: the cover camera that lays the world over the window (quality.rs) is a camera too
    cams: Query<(&Camera, &GlobalTransform), With<super::camera::RtsCamera>>,
    map: Res<VoxelMap>,
    vt: Res<Time<Virtual>>,
    mut c: ResMut<PlayerControls>,
    (form, mut block, ask, paint): (Option<Res<crate::systems::formation::TankFormation>>, Local<bool>, Option<ResMut<super::interface::LeaveAsk>>, Res<super::paint::Paint>),
    (inf, fog, script): (Option<Res<Infantry>>, Option<Res<Fog>>, Option<Res<super::reticle::ScriptCursor>>),
    (hulls, seen): (Option<Res<crate::systems::hittable::Hulls>>, Option<Res<super::interface::SeenVehs>>),
    tanks: Query<&Tank>,
) {
    if !matches!(*mode, RunMode::Play) {
        return;
    }
    // Shift held is the multi-target aim: the cannon and the coax keep still (js tank.js `shiftHeld`)
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    c.coax = !vt.is_paused() && !shift && buttons.pressed(MouseButton::Right);
    if !vt.is_paused() && keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        match ask {
            // a campaign: leaving opens the field workshop first (js `leaveSector`)
            Some(mut a) if a.gate => {
                a.asked = true;
                a.exit = true;
            }
            _ => c.leaves += 1,
        }
    }
    let axis = |pos: [KeyCode; 2], neg: [KeyCode; 2]| f32::from(u8::from(keys.any_pressed(pos))) - f32::from(u8::from(keys.any_pressed(neg)));
    c.drive.fwd = axis([KeyCode::KeyW, KeyCode::ArrowUp], [KeyCode::KeyS, KeyCode::ArrowDown]);
    c.drive.turn = axis([KeyCode::KeyA, KeyCode::ArrowLeft], [KeyCode::KeyD, KeyCode::ArrowRight]);
    if keys.just_pressed(KeyCode::CapsLock) {
        c.drive.fast = !c.drive.fast;
    }
    // Tab: the next round; with Shift the mech's right arm's (systems/mod.rs `choose_round`)
    if keys.just_pressed(KeyCode::Tab) {
        if shift {
            c.cycles_right += 1;
        } else {
            c.cycles += 1;
        }
    }
    let (Ok(window), Ok((camera, at))) = (windows.single(), cams.single()) else {
        c.trigger = !shift && buttons.pressed(MouseButton::Left);
        return;
    };
    // A left click on the tank formation's button over the cards (hud.rs) is the button's, not the gun's, till the
    // button is up (js `state.menuBlock`).
    // A press on the interface (the panel, the cards, the radio: hud.rs `Paint::solid`) is the interface's: neither the
    // cannon nor the coax fires till both buttons are up (the director, 2026-12-08).
    let (pw, ph) = (window.physical_width() as f32, window.physical_height() as f32);
    let on_button = on_formation_button(form.as_ref().and_then(|f| f.button), window.physical_cursor_position(), pw, ph) || paint.over_ui();
    if buttons.any_just_pressed([MouseButton::Left, MouseButton::Right]) && on_button {
        *block = true;
    }
    if !buttons.any_pressed([MouseButton::Left, MouseButton::Right]) {
        *block = false;
    }
    c.trigger = !shift && buttons.pressed(MouseButton::Left) && !*block;
    c.coax = c.coax && !*block;
    // an automatic run's cursor (reticle::ScriptCursor, the sandbox's player): the screen's pixel over its world point,
    // then the same ray as the mouse's
    let cursor = match script.as_deref().and_then(|s| s.0) {
        Some(w) => camera.world_to_viewport(at, w).ok(),
        None => window.cursor_position(),
    };
    let Some(cursor) = cursor else { return };
    let Ok(ray) = camera.viewport_to_world(at, cursor) else { return };
    let vm = map.voxel_m;
    let hit = ray_hit(&map.world, ray.origin / vm, *ray.direction, cfg.tank_model.pick_max_m / vm, |_| true).map(|(_, p)| p * vm);
    c.ground = hit;
    // the men and the vehicles as drawn, in the field and not in the tactical pause (its orders read the ground)
    let figs = if vt.is_paused() { Vec::new() } else { aim_figures(&cfg, inf.as_deref(), fog.as_deref(), hulls.as_deref(), seen.as_deref()) };
    if let Some(p) = cursor_aim(ray.origin, *ray.direction, hit, &figs) {
        let tm = &cfg.tank_model;
        let step = cfg.tank.turret_deg_s.to_radians() * tm.aim_slide_k * vt.delta_secs();
        c.mouse = Some(match (c.mouse, tanks.single()) {
            (Some(last), Ok(t)) if t.aligned && step > 0.0 => slide_aim(last, ray.origin, *ray.direction, p, t.pivot(), step, tm.aim_slide_deg.to_radians()),
            _ => p,
        });
    }
}

/// What the player can aim at besides the ground and the walls, where the fog shows it: the raiders as they are drawn
/// ([`DrawnMan`]), alive, afoot and out of the buildings; the Horde's vehicles and the obstacles by the bodies the
/// rounds burst on ([`crate::systems::hittable::Mark`]).
pub fn aim_figures(cfg: &GameConfig, inf: Option<&Infantry>, fog: Option<&Fog>, hulls: Option<&crate::systems::hittable::Hulls>, seen: Option<&super::interface::SeenVehs>) -> Vec<DrawnMan> {
    let men = inf
        .into_iter()
        .flat_map(|i| i.squads.iter())
        .filter(|q| q.side == Side::Raider)
        .flat_map(|q| q.soldiers.iter())
        .filter(|m| m.alive() && m.afoot() && !m.inside() && fog.is_none_or(|f| f.seen_at(m.pos)))
        .map(|m| DrawnMan::of(&cfg.infantry, m));
    let bodies = hulls
        .into_iter()
        .flat_map(|h| h.marks.iter())
        .filter(|m| m.id >= crate::systems::hittable::PROP_BASE || seen.is_none_or(|s| s.shows(m.id)))
        .map(DrawnMan::of_mark);
    men.chain(bodies).collect()
}

/// The automatic runs: the mouse `script_aim_m` ahead of the tank, `script_aim_deg` off its heading, on the ground;
/// the trigger held from `script_fire_after_s`.
pub fn script_controls(
    cfg: Res<GameConfig>,
    mode: Res<RunMode>,
    time: Res<Time>,
    map: Res<VoxelMap>,
    tanks: Query<&Tank>,
    mut c: ResMut<PlayerControls>,
) {
    if !matches!(*mode, RunMode::Smoke { .. } | RunMode::Shot { .. }) {
        return;
    }
    let Ok(tank) = tanks.single() else { return };
    let r = &cfg.run;
    let a = tank.heading + r.script_aim_deg.to_radians();
    let p = tank.pos + Vec2::new(a.sin(), a.cos()) * r.script_aim_m;
    c.mouse = Some(Vec3::new(p.x, map.height_at(p.x, p.y), p.y));
    c.trigger = time.elapsed_secs() > r.script_fire_after_s;
}

/// The treads' film (`RUSTLINE_TREAD_DEMO=<seconds>`, design/deserto.md D3): the tank drives itself at full speed in
/// long S-bends, its turn swapping every `<seconds>`, the gun looking ahead, and the camera close over it, so its
/// tread marks and its dust show behind it.
pub fn tread_demo(time: Res<Time>, map: Res<VoxelMap>, tanks: Query<&Tank>, mut rigs: Query<&mut super::camera::RtsCamera>, mut c: ResMut<PlayerControls>) {
    let Some(swap) = std::env::var("RUSTLINE_TREAD_DEMO").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    let Ok(tank) = tanks.single() else { return };
    let t = time.elapsed_secs();
    let turn = if (t / swap.max(0.5)) as u32 % 2 == 0 { 0.55 } else { -0.55 };
    c.drive = crate::systems::tank::DriveInput { fwd: 1.0, turn, fast: true };
    let p = tank.pos + Vec2::new(tank.heading.sin(), tank.heading.cos()) * 30.0;
    c.mouse = Some(Vec3::new(p.x, map.height_at(p.x, p.y), p.y));
    c.trigger = false;
    for mut rig in &mut rigs {
        rig.dist = 46.0;
    }
}

/// The minefield's film (`RUSTLINE_MINE_DEMO=1`, design/deserto.md D5): once, the tank set 20 m short of the stage's
/// minefield on its side toward the start, its nose to the field; then it drives straight in at a crawl, the gun ahead,
/// the camera close over it, until a mine goes off under it.
pub fn mine_demo(land: Option<Res<MapLand>>, map: Res<VoxelMap>, mut tanks: Query<(&mut Tank, &mut TankPrev)>, mut rigs: Query<&mut super::camera::RtsCamera>, mut c: ResMut<PlayerControls>, mut done: Local<bool>) {
    if std::env::var_os("RUSTLINE_MINE_DEMO").is_none() {
        return;
    }
    let Some(f) = land.as_ref().and_then(|l| l.minefields.first().cloned()) else { return };
    let Ok((mut t, mut prev)) = tanks.single_mut() else { return };
    if !*done {
        *done = true;
        t.pos = f.at - Vec2::Y * (f.half.y + 20.0);
        t.heading = 0.0;
        t.speed = 0.0;
        prev.0 = t.clone();
    }
    c.drive = crate::systems::tank::DriveInput { fwd: 0.45, turn: 0.0, fast: false };
    let p = t.pos + Vec2::new(t.heading.sin(), t.heading.cos()) * 30.0;
    c.mouse = Some(Vec3::new(p.x, map.height_at(p.x, p.y), p.y));
    c.trigger = false;
    for mut rig in &mut rigs {
        rig.dist = 40.0;
    }
}

/// The slope's proof (`RUSTLINE_TANK_SLOPE=1` with `--shot`, the evidence of production/qa/evidence): once, the tank set
/// on the steepest dry ground within 40 m of where it starts, its nose 45 degrees off the fall line so it both pitches
/// and rolls; then the turret held 90 degrees to the right of the hull and the trigger off.
pub fn slope_shot(map: Res<VoxelMap>, mut tanks: Query<(&mut Tank, &mut TankPrev)>, mut c: ResMut<PlayerControls>, mut done: Local<bool>) {
    if std::env::var_os("RUSTLINE_TANK_SLOPE").is_none() {
        return;
    }
    let Ok((mut t, mut prev)) = tanks.single_mut() else { return };
    if !*done {
        *done = true;
        let [nx, _, nz] = map.world.dims();
        let dry = |x: f32, z: f32| {
            let (ix, iz) = ((x / map.voxel_m) as isize, (z / map.voxel_m) as isize);
            ix >= 0 && iz >= 0 && (ix as usize) < nx && (iz as usize) < nz && {
                let (g, top) = map.column(ix as usize, iz as usize);
                g == top
            }
        };
        let fall = |p: Vec2| Vec2::new(map.height_at(p.x + 4.0, p.y) - map.height_at(p.x - 4.0, p.y), map.height_at(p.x, p.y + 4.0) - map.height_at(p.x, p.y - 4.0)) / 8.0;
        // the ground 12 m round a plane within 0.6 m: an open slope, no wall, building or bank in it
        let even = |p: Vec2, g: Vec2| {
            let h0 = map.height_at(p.x, p.y);
            (-4..=4).all(|i| {
                (-4..=4).all(|j| {
                    let d = Vec2::new(i as f32, j as f32) * 1.5;
                    dry(p.x + d.x, p.y + d.y) && (map.height_at(p.x + d.x, p.y + d.y) - h0 - g.dot(d)).abs() < 0.6
                })
            })
        };
        let mut best: Option<(f32, Vec2, Vec2)> = None;
        for i in -40..=40 {
            for j in -40..=40 {
                let p = t.pos + Vec2::new(i as f32, j as f32);
                let g = fall(p);
                // a slope the tank stands on (under 23 degrees)
                let steep = g.length();
                if steep > 0.42 || best.is_some_and(|b| steep <= b.0) || !even(p, g) {
                    continue;
                }
                if best.is_none_or(|b| steep > b.0) {
                    best = Some((steep, p, g));
                }
            }
        }
        if let Some((_, p, g)) = best {
            t.pos = p;
            t.heading = g.x.atan2(g.y) + std::f32::consts::FRAC_PI_4;
            t.speed = 0.0;
            prev.0 = t.clone();
        }
    }
    let a = t.heading + std::f32::consts::FRAC_PI_2;
    let p = t.pos + Vec2::new(a.sin(), a.cos()) * 30.0;
    c.mouse = Some(Vec3::new(p.x, map.height_at(p.x, p.y), p.y));
    c.trigger = false;
}

/// The slope's proof, the view: the camera close on the tank from its left rear quarter and the interface hidden, so the
/// hull, the turret turned across it and its ring are seen.
pub fn slope_shot_view(cfg: Res<GameConfig>, tanks: Query<&Tank>, mut cams: Query<&mut super::camera::RtsCamera>) {
    if std::env::var_os("RUSTLINE_TANK_SLOPE").is_none() {
        return;
    }
    let Ok(t) = tanks.single() else { return };
    for mut c in &mut cams {
        c.dist = cfg.camera.dist_min_m; // the closest the game's camera comes
        c.focus = t.pos;
        c.focus_y = t.vy;
        c.yaw = t.heading + 2.4;
        c.yaw_target = c.yaw;
    }
}

/// The slope's proof: the interface hidden, after the game's own systems have set it.
pub fn slope_shot_hide(mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>)>) {
    if std::env::var_os("RUSTLINE_TANK_SLOPE").is_none() {
        return;
    }
    for mut v in &mut roots {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
}

/// Marks the drawn tank's parts.
#[derive(Component)]
pub struct TankModel;
#[derive(Component)]
pub struct TurretModel;
#[derive(Component)]
pub struct GunModel;
#[derive(Component)]
pub struct BarrelModel;
/// A part of the boxes that stand in for the Blender model until it is read (src/presentation/vehicle_model.rs).
#[derive(Component)]
pub struct StandIn;
/// The barrel's place along the gun at rest (m): the recoil pulls it back from there.
#[derive(Component)]
pub struct BarrelRest(pub f32);

/// A new tank gets its model: hull and tracks, the turret on the roof, the gun in the turret, the barrel on the gun.
pub fn spawn_tank_model(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    added: Query<Entity, Added<Tank>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let m = &cfg.tank_model;
    for _ in &added {
        let paint = |c: u32, materials: &mut Assets<StandardMaterial>| {
            materials.add(StandardMaterial { base_color: rgb(c), perceptual_roughness: 0.85, ..default() })
        };
        let [hw, hh, hl] = m.hull_size_m;
        let [tw, th, tl] = m.track_size_m;
        let roof = m.hull_y_m + hh;
        let barrel_len = (cfg.gun.muzzle_ahead_m + cfg.gun.barrel_m - m.turret_z_m - m.mount_z_m).max(0.1);
        let hull_mat = paint(m.hull_color, &mut materials);
        let track_mat = paint(m.track_color, &mut materials);
        let turret_mat = paint(m.turret_color, &mut materials);
        let barrel = commands
            .spawn((BarrelModel, BarrelRest(barrel_len * 0.5), Transform::from_xyz(0.0, 0.0, barrel_len * 0.5), Visibility::default()))
            .with_children(|b| {
                b.spawn((
                    StandIn,
                    Mesh3d(meshes.add(Cylinder::new(m.barrel_radius_m, barrel_len))),
                    MeshMaterial3d(turret_mat.clone()),
                    Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                ));
            })
            .id();
        let gun = commands
            .spawn((GunModel, Transform::from_xyz(0.0, cfg.gun.muzzle_y_m - roof, m.mount_z_m), Visibility::default()))
            .add_child(barrel)
            .id();
        let turret_mesh = meshes.add(Cylinder::new(m.turret_radius_m, m.turret_height_m).mesh().resolution(m.turret_sides));
        let turret = commands
            .spawn((TurretModel, Transform::from_xyz(0.0, roof, m.turret_z_m), Visibility::default()))
            .with_children(|t| {
                t.spawn((StandIn, Mesh3d(turret_mesh), MeshMaterial3d(turret_mat.clone()), Transform::from_xyz(0.0, m.turret_height_m * 0.5, 0.0)));
            })
            .add_child(gun)
            .id();
        commands
            .spawn((TankModel, Transform::default(), Visibility::default()))
            .with_children(|root| {
                root.spawn((StandIn, Mesh3d(meshes.add(Cuboid::new(hw, hh, hl))), MeshMaterial3d(hull_mat), Transform::from_xyz(0.0, m.hull_y_m + hh * 0.5, 0.0)));
                for side in [-1.0, 1.0] {
                    root.spawn((
                        StandIn,
                        Mesh3d(meshes.add(Cuboid::new(tw, th, tl))),
                        MeshMaterial3d(track_mat.clone()),
                        Transform::from_xyz(side * m.track_x_m, th * 0.5, 0.0),
                    ));
                }
            })
            .add_child(turret);
    }
}

/// The model follows the tank, placed between its last two fixed steps.
#[allow(clippy::type_complexity)]
pub fn pose_tank_model(
    cfg: Res<GameConfig>,
    fixed: Res<Time<Fixed>>,
    tanks: Query<(&Tank, &TankPrev, &Gun)>,
    mut root: Query<&mut Transform, (With<TankModel>, Without<TurretModel>, Without<GunModel>, Without<BarrelModel>)>,
    mut turret: Query<&mut Transform, (With<TurretModel>, Without<GunModel>, Without<BarrelModel>)>,
    mut gun: Query<&mut Transform, (With<GunModel>, Without<BarrelModel>)>,
    mut barrel: Query<(&mut Transform, &BarrelRest), With<BarrelModel>>,
    (ramps, map): (Option<Res<super::ramps::RampField>>, Option<Res<VoxelMap>>),
) {
    let Ok((t, prev, g)) = tanks.single() else { return };
    let a = fixed.overstep_fraction();
    let p = &prev.0;
    let lerp = |x: f32, y: f32| x + (y - x) * a;
    let ang = |x: f32, y: f32| x + crate::systems::tank::ang_diff(x, y) * a;
    let pos = p.pos.lerp(t.pos, a);
    let heading = ang(p.heading, t.heading);
    for mut tr in &mut root {
        // the hull rides the blend of the columns' tops; where the ground is drawn as a ramp it is drawn on it
        let over = ramps.as_deref().zip(map.as_deref()).map_or(0.0, |(f, m)| f.over_blend_m(m, pos));
        tr.translation = Vec3::new(pos.x, lerp(p.vy, t.vy) + over, pos.y);
        tr.rotation = Quat::from_rotation_y(heading) * Quat::from_rotation_x(lerp(p.pitch, t.pitch)) * Quat::from_rotation_z(lerp(p.roll, t.roll));
    }
    let yaw = ang(p.turret_yaw, t.turret_yaw);
    for mut tr in &mut turret {
        tr.rotation = Quat::from_rotation_y(crate::systems::tank::ang_diff(heading, yaw));
    }
    // The drawn elevation within its limits, the hull's own tilt along the turret taken off.
    let m = &cfg.tank_model;
    let tilt = -t.pitch * (yaw - heading).cos() + t.roll * (yaw - heading).sin();
    let el = (g.elev - tilt).clamp(-m.depress_deg.to_radians(), m.elev_max_deg.to_radians());
    for mut tr in &mut gun {
        tr.rotation = Quat::from_rotation_x(-el);
    }
    for (mut tr, rest) in &mut barrel {
        tr.translation.z = rest.0 - g.recoil * cfg.gun.recoil_m;
    }
}

/// Marks a shell's drawn body.
#[derive(Component)]
pub struct ShellModel;

/// A shell's body as long as this many seconds of its flight (a streak the eye can follow), within
/// [`SHELL_LEN_M`].
const SHELL_STREAK_S: f32 = 0.012;
/// A shell's body's shortest and longest, metres.
const SHELL_LEN_M: (f32, f32) = (0.7, 9.0);
/// How much brighter than white a shell burns (it blooms).
const SHELL_HDR: f32 = 3.0;

/// Shells get a solid glowing body, a polygon drawn with the units (it lets a trace of light through, pixel_units.rs),
/// so the pixel filter draws it in blocks as it does them (the director, 2026-12-17: «i proiettili dell'arma
/// principale devono essere gestiti come poligoni»): a capsule along its flight, its head on the shell, stretched to
/// the way it flies in [`SHELL_STREAK_S`]. One mesh and one material for all of them.
pub fn show_shells(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    added: Query<(Entity, Option<&crate::systems::gunnery::Tracer>), (Added<Shell>, Without<ShellModel>)>,
    mut shells: Query<(&Shell, Option<&crate::systems::gunnery::Tracer>, &mut Transform,
            Has<RoundBody>,),
        ( With<ShellModel>, Without<ShellStreak>),
    >,
    mut streaks: Query<(&ChildOf, &mut Transform), (With<ShellStreak>, Without<ShellModel>)>,
    flying: Query<(&Shell, Option<&crate::systems::gunnery::Tracer>)>,
    (lo, models): (
        Option<Res<crate::systems::loadout::Loadout>>,
        Res<super::vehicle_model::VehicleModels>,
    ),
    mut look: Local<Option<Handle<Mesh>>>,
    mut mats: Local<std::collections::HashMap<u32, Handle<StandardMaterial>>>,
    mut body_mat: Local<Option< Handle<StandardMaterial>>>,
) {
    let m = &cfg.tank_model;
    let r = m.shell_radius_m;
    let mesh = look.get_or_insert_with(|| meshes.add(Capsule3d::new(r, 1.0))).clone();
    let body = lo
        .as_deref()
        .and_then(|l| round_body(m, &models, &l.weapon));
    for (e, tr) in &added {
        // each weapon's tracer its own colour (production/piano-armi.md, «Modelli ed effetti»); 0: the shell's
        let col = tr.map_or(0, |t| t.col);
        let col = if col == 0 { m.shell_color } else { col };
        let mat = mats
            .entry(col)
            .or_insert_with(|| {
                let glow = rgb(col).to_linear() * SHELL_HDR;
                materials.add(StandardMaterial {
                    base_color: Color::LinearRgba(glow.with_alpha(1.0)),
                    unlit: true,
                    fog_enabled: false,
                    specular_transmission: super::pixel_units::PIXEL_TRANSMISSION,
                    ..default()
                })
            })
            .clone();
        // the weapon's polygonal round at the head (only the tank's own shells, the tracer-less ones and the
        // tracers of the weapon mounted), its glowing streak behind it
        if let Some(b) = body.clone() {
            let bm = body_mat
                .get_or_insert_with(|| materials.add(round_material()))
                .clone();
            commands
                .entity(e)
                .insert((
                    ShellModel,
                    RoundBody,
                    Mesh3d(b),
                    MeshMaterial3d(bm),
                    Transform::default(),
                    Visibility::default(),
                    bevy::light::NotShadowCaster,
                ))
                .with_child((
                    ShellStreak,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::default(),
                    bevy::light::NotShadowCaster,
                ));
            continue;
        }
        commands.entity(e).insert((ShellModel, Mesh3d(mesh.clone()), MeshMaterial3d(mat), Transform::default(), Visibility::default(), bevy::light::NotShadowCaster,
        ));
    }
    for (c, mut t) in &mut streaks {
        let Ok((s, tr)) = flying.get(c.parent()) else {
            continue;
        };
        let k = tr.map_or(1.0, |t| t.r_k) * STREAK_THIN;
        let len = (s.vel.length() * SHELL_STREAK_S).clamp(SHELL_LEN_M.0, SHELL_LEN_M.1);
        // in the body's frame (its nose along +z): the capsule (along its y) laid back along -z behind the nose
        *t = Transform::from_xyz(0.0, 0.0, -len * 0.5)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, Vec3::NEG_Z))
            .with_scale(Vec3::new(k, len / (1.0 + 2.0 * r * k), k));
    }
    for (s, tr, mut t, has_body) in &mut shells {
        if has_body {
            let dir = s.vel.normalize_or(Vec3::Z);
            *t = Transform::from_translation(s.pos)
                .with_rotation(Quat::from_rotation_arc(Vec3::Z, dir));
            continue;
        }
        let k = tr.map_or(1.0, |t| t.r_k);
        let speed = s.vel.length();
        let dir = if speed > 1e-3 { s.vel / speed } else { Vec3::Y };
        let len = (speed * SHELL_STREAK_S).clamp(SHELL_LEN_M.0, SHELL_LEN_M.1);
        t.translation = s.pos - dir * (len * 0.5 - r * k);
        t.rotation = Quat::from_rotation_arc(Vec3::Y, dir);
        t.scale = Vec3::new(k, len / (1.0 + 2.0 * r * k), k);
    }
}

/// A shell's glowing streak behind its polygonal body ([`show_shells`]).
#[derive(Component)]
pub struct ShellStreak;

/// A round drawn as its weapon's polygonal model ([`round_body`]).
#[derive(Component)]
pub struct RoundBody;

/// The streak behind a polygonal round is this much thinner than a bare shell's, so the body reads.
const STREAK_THIN: f32 = 0.55;

/// The weapon whose polygonal round a man's rocket takes (`[tank_model] projectile_models`): the rocket launcher's.
pub const MAN_ROCKET: &str = "rl";

/// The body of weapon `weapon`'s round: its projectile model's merged `BODY_*` pieces, once read; `None` for a weapon
/// without one or a model still loading.
pub fn round_body(
    m: &TankModelCfg,
    models: &super::vehicle_model::VehicleModels,
    weapon: &str,
) -> Option<Handle<Mesh>> {
    m.projectile_models
        .get(weapon)
        .and_then(|p| models.built.get(p))
        .and_then(|v| v.parts.get("BODY"))
        .and_then(|b| b.mesh.clone())
}

/// The polygonal rounds' material: the colour in the vertices as the vehicles', unlit a little so they read in flight,
/// and in the pixel filter's blocks as the shells.
fn round_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        metallic: 0.0,
        reflectance: 0.0,
        double_sided: true,
        cull_mode: None,
        emissive: LinearRgba::rgb(ROUND_GLOW, ROUND_GLOW, ROUND_GLOW),
        specular_transmission: super::pixel_units::PIXEL_TRANSMISSION,
        ..default()
    }
}

/// How much a polygonal round lights itself (its emissive, linear), so it reads in shade and at dusk.
const ROUND_GLOW: f32 = 0.15;


/// A heavy weapon's round given its body (production/piano-armi.md, effects).
#[derive(Component)]
pub struct HeavyRoundModel;

/// What a heavy round looks like in flight, by what it carries (the Studio's sheets m42-m52): its glowing body's
/// colour (sRGB), radius and length, metres. Gas: the sheet's glowing green capsule; a missile or a rocket: a pale
/// body (its motor and trail are plumes and puffs); a shell lobbed by the howitzer, the mortar or the mine layer: a
/// small dull-hot slug.
pub fn round_look(r: &crate::systems::heavy::HeavyRound) -> (u32, f32, f32) {
    if r.cloud.is_some() {
        (0xa8_ff4a, 0.16, 0.55)
    } else if r.wire || r.home.is_some() || (!r.column && r.lay.is_none()) {
        (0xf2_eee4, 0.12, 0.8)
    } else {
        (0xff_9a40, 0.11, 0.35)
    }
}

/// Each frame: a heavy round in the air gets its body, a capsule of its [`round_look`], laid along its flight and in
/// the pixel filter's blocks as the shells are.
pub fn show_heavy_rounds(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    added: Query<(Entity, &crate::systems::heavy::HeavyRound, Has<crate::systems::infantry::FiredBy>), Without<HeavyRoundModel>>,
    mut rounds: Query<(&crate::systems::heavy::HeavyRound, &mut Transform,
            Has<RoundBody>, Option<&crate::systems::infantry::FiredBy>, &mut Visibility), With<HeavyRoundModel>>,
    (cfg, lo, models): (
        Res<GameConfig>,
        Option<Res<crate::systems::loadout::Loadout>>,
        Res<super::vehicle_model::VehicleModels>,
    ),
    mut look: Local<Option<Handle<Mesh>>>,
    mut mats: Local<std::collections::HashMap<u32, Handle<StandardMaterial>>>,
    mut body_mat: Local<Option< Handle<StandardMaterial>>>,
) {
    let mesh = look.get_or_insert_with(|| meshes.add(Capsule3d::new(0.5, 1.0))).clone();
    let body = lo
        .as_deref()
        .and_then(|l| round_body(&cfg.tank_model, &models, &l.weapon));
    // a man's rocket is his bazooka's, not the tank's weapon's round
    let man_body = round_body(&cfg.tank_model, &models, MAN_ROCKET);
    for (e, r, by_man) in &added {
        // the weapon's polygonal round, when its model is read
        if let Some(b) = if by_man { man_body.clone() } else { body.clone() } {
            let bm = body_mat
                .get_or_insert_with(|| materials.add(round_material()))
                .clone();
            commands.entity(e).insert((
                HeavyRoundModel,
                RoundBody,
                Mesh3d(b),
                MeshMaterial3d(bm),
                Transform::from_translation(r.pos),
                Visibility::default(),
                bevy::light::NotShadowCaster,
            ));
            continue;
        }
        let (col, _, _) = round_look(r);
        let mat = mats
            .entry(col)
            .or_insert_with(|| {
                let glow = rgb(col).to_linear() * SHELL_HDR;
                materials.add(StandardMaterial { base_color: Color::LinearRgba(glow.with_alpha(1.0)), unlit: true, fog_enabled: false, specular_transmission: super::pixel_units::PIXEL_TRANSMISSION, ..default() })
            })
            .clone();
        commands.entity(e).insert((HeavyRoundModel, Mesh3d(mesh.clone()), MeshMaterial3d(mat), Transform::from_translation(r.pos), Visibility::default(), bevy::light::NotShadowCaster));
    }
    for (r, mut t, has_body, by, mut vis) in &mut rounds {
        // a man's rocket: not drawn while still in his hands, then out of his tube's muzzle (FiredBy)
        let held = by.is_some_and(|b| b.show.held);
        let shown = if held { Visibility::Hidden } else { Visibility::Inherited };
        if *vis != shown {
            *vis = shown;
        }
        let pos = r.pos + by.map_or(Vec3::ZERO, |b| b.show.off);
        if has_body {
            *t = Transform::from_translation(pos).with_rotation(Quat::from_rotation_arc(
                Vec3::Z,
                r.vel.normalize_or(Vec3::Z),
            ));
            continue;
        }
        let (_, rad, len) = round_look(r);
        let dir = r.vel.normalize_or(Vec3::Y);
        t.translation = pos - dir * len * 0.5;
        t.rotation = Quat::from_rotation_arc(Vec3::Y, dir);
        // the capsule is 0.5 m round and 2 m long: its radius and its length scaled to the look
        t.scale = Vec3::new(rad * 2.0, len / 2.0, rad * 2.0);
    }
}

/// Whether the cursor, in the window's physical pixels in a window `win_w` by `win_h` of them, is on the tank formation's button, whose
/// rectangle hud.rs keeps in the canvas' logical pixels, where it shows on the screen.
pub fn on_formation_button(button: Option<Rect>, cursor: Option<Vec2>, win_w: f32, win_h: f32) -> bool {
    button.zip(cursor).is_some_and(|(r, p)| r.contains(super::paint::to_logical(win_w, win_h, p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_the_formation_button_is_on_it_in_a_window_of_any_height() {
        // Arrange: the button where hud.rs puts it, 14 px from the left; a window twice the canvas' height.
        let button = Some(Rect::new(14.0, 600.0, 114.0, 618.0));
        let (win_w, win_h) = (super::super::paint::LOGICAL_W * 2.0, super::super::paint::LOGICAL_H * 2.0);
        // Act: the cursor on the button's middle, in the window's pixels, and on the same pixels of the canvas.
        let on = on_formation_button(button, Some(Vec2::new(64.0, 609.0) * 2.0), win_w, win_h);
        let off = on_formation_button(button, Some(Vec2::new(64.0, 609.0)), win_w, win_h);
        // Assert
        assert!(on, "the button's middle, scaled to the window");
        assert!(!off, "half way up the window is above the button");
        assert!(on_formation_button(button, Some(Vec2::new(64.0, 609.0)), super::super::paint::LOGICAL_W, super::super::paint::LOGICAL_H), "scale 1");
        assert!(!on_formation_button(button, None, win_w, win_h), "no cursor");
    }
}
