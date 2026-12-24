//! The player's command aids that the port first left out (production/porting-gaps/ui-comandi.md), each from the JS
//! prototype at commit 35266ce.
//!
//! - **X-ray** (row 1, js/view.js `addXray`): every unit has a see-through twin of each of its meshes, drawn in a flat
//!   colour only where the map stands in front of it (the voxel ground and buildings, a tree, a prop), green for the
//!   player's units and red for the raiders, so a man behind a house still shows. Units, vehicles, weapons and the
//!   unit's own parts never light it: the twins are drawn after the map and before any unit (the units' materials go
//!   to the transmissive pass, [`units_after_twins`]). The twin goes out when the unit dies.
//! - **Radio hold** (row 2, js/systems/play.js `radioUpkeep`, iteration 182): F held while driving gives orders as in
//!   the tactical pause (the mouse, F+1-9 picks a squad), WASD still drives, the turret holds its bearing, the gun
//!   does not fire, and time runs at `radio_slow`. The radio is the only thing that slows time: [`radio_on`] reads it
//!   from `Time<Virtual>`, so the HUD and the order menu know the radio is on without another resource.
//! - **Plan and go** (rows 3-4, js `goKey`, squads.js `releaseGo`, iteration 182-184): an order given with V held
//!   waits ("Pronti, aspettiamo il via"); with Shift it adds a stop to the plan; a tap of V with no order given sends
//!   every waiting squad together ("Via!"). While V is held the pointer and the order's marker are grey, and the
//!   waiting orders show grey on the ground until the go.
//! - **Order preview** (rows 7-10, js hud.js `drawOrderAids`, `drawCoverShields`, iteration 183): while orders are
//!   given, a man-shaped ghost on each spot where the picked squads' men will stand on the cover order being aimed,
//!   with the cover of each spot; while the right button is held, the cover map round the point (green heavy, yellow
//!   light); before it, a badge by the mouse with the cover of the point ("Copertura pesante", "Allo scoperto"), or
//!   "Entra nell'edificio" over a house. Each man of ours wears a shield of the cover he has (one per squad while
//!   driving), with a tick toward the raider it is reckoned against, blinking when the cover crumbles under him.
//! - **Fire sights** (row 5, js/systems/sectors.js `paintSight`, `sectorEyes`, `drawSectors`, `drawDragSight`,
//!   iteration 132): the sector a picked squad holds (in position, in ambush) is painted on the world from where its men
//!   look (up to four eyes): rays over the arc out to the squad's reach, each square of ground or roof an eye sees
//!   tinted in the squad's colour and fading with the distance, and the faces of the walls turned to the eyes. While a
//!   bearing is dragged, the same from the spots the men will take.
//! - **Halt** (row 14, js `quickStop`): "Fermi qui" is the orders' table's (Z, squad_view.rs `key_command`).

use bevy::{
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    math::Isometry3d,
    mesh::{MeshVertexBufferLayoutRef, skinning::SkinnedMesh},
    pbr::{MaterialPipeline, MaterialPipelineKey, MaterialPlugin},
    prelude::*,
    render::render_resource::{AsBindGroup, CompareFunction, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use serde::Deserialize;

use super::{
    camera::RtsCamera,
    interface::Screen,
    ordermenu::Following,
    paint::{Align, Paint, hex, rgba},
    squad_view::{CommandView, SoldierModel},
    tank_view::TankModel,
    transport_view::TransportModel,
};
use crate::{
    config::GameConfig,
    core::RunMode,
    horde::{Fleet, view::VehBox},
    systems::{
        PlayerControls,
        combat::Battle,
        infantry::{Infantry, Side},
        mission::{Mission, Outcome},
        orders::{Command, SquadTasks, TaskRequest},
        tank::Tank,
        transport::Transports,
    },
    world::VoxelMap,
};

/// The command aids' values, `[aids]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AidsCfg {
    /// The x-ray twins drawn at all (js addXray, always on).
    pub xray: bool,
    /// The twin's colour for the player's units and for the raiders, 0xRRGGBB (js 0x58ff5a, 0xff4030).
    pub xray_ours: u32,
    /// See `xray_ours`.
    pub xray_foes: u32,
    /// How far a twin is pulled toward the camera for its depth test against the map, metres, for a man and for a
    /// vehicle (js polygonOffset gave a little slack too: a hull dipping into a slope is not hidden).
    pub xray_pull_man: f32,
    /// See `xray_pull_man`.
    pub xray_pull_veh: f32,
    /// The twins' colour times this, over white for the bloom (the JS's flat colour read brighter than the port's
    /// tone mapping leaves it).
    pub xray_gain: f32,
    /// Our units hidden in smoke show green too (the director, 2026-12-11): the smoke's opacity between the eye and the
    /// unit at which the green is full (it starts at a quarter).
    pub xray_smoke_full: f32,
    /// F held while driving is the radio (js `radio_hold`, on).
    pub radio_hold: bool,
    /// How fast time runs while F is held, of the normal (js `radio_slow` 0.4). Below 1: the radio is told from the
    /// slowed time ([`radio_on`]).
    pub radio_slow: f32,
    /// The cover shields over the men (js `cover_shields`, on).
    pub cover_shields: bool,
    /// Seconds a shield blinks after its cover crumbles under a man standing still (js `cover_blink`).
    pub cover_blink_s: f32,
    /// Metres round the point the cover map shows while an order is given (js `cover_show`).
    pub cover_show_m: f32,
    /// A raider within this many metres of the point (or of a man) is the threat the cover is reckoned against (js
    /// `nearestEnemyTo` 45 m for the point, `nearestSeenFoe` 60 m for a man).
    pub threat_point_m: f32,
    /// See `threat_point_m`.
    pub threat_man_m: f32,
    /// The painted sight: metres between the steps along a ray, at most this many rays an eye, how strong the paint is
    /// near the eye (a third of it at the reach), seconds between two workings-out while it changes (js `sight_step`,
    /// `sight_rays`, `sight_alpha`, `sight_redraw`; the squares are the paths' cells).
    pub sight_step_m: f32,
    /// See `sight_step_m`.
    pub sight_rays: usize,
    /// See `sight_step_m`.
    pub sight_alpha: f32,
    /// See `sight_step_m`.
    pub sight_redraw_s: f32,
    /// The sight painted on the world at every moment (the director, 2026-12-17; view_paint.rs): on at all; our
    /// squad's paint within each man's weapon reach and past it; a raider's cone; at most this many raiders' cones;
    /// seconds between two workings-out of one painted sight.
    pub view_paint: bool,
    /// See `view_paint`.
    pub view_near_alpha: f32,
    /// See `view_paint`.
    pub view_far_alpha: f32,
    /// See `view_paint`.
    pub view_foe_alpha: f32,
    /// See `view_paint`.
    pub view_max_foes: usize,
    /// See `view_paint`.
    pub view_redraw_s: f32,
    /// A man's eye over what he stands on, metres (js `eye_h`); how far any man sees (js `sight_range`), the reach of a
    /// squad's sector but a sniper's own rifle; a sniper squad's sector, degrees (js `sector_arc_sniper`).
    pub eye_h_m: f32,
    /// See `eye_h_m`.
    pub sight_range_m: f32,
    /// See `eye_h_m`.
    pub sniper_arc_deg: f32,
    /// A man farther than this from his sector's apex does not look from it yet (js sectorEyes, 8 m).
    pub eye_near_m: f32,
    /// The radio rings' alpha driving and while orders are given (js 0.6 and 1).
    pub radio_ring_alpha: f32,
    /// See `radio_ring_alpha`.
    pub radio_ring_alpha_cmd: f32,
    /// The rings' dash and gap, metres along the ring, and their lift over the ground (js 1.4/0.9, 0.35).
    pub radio_dash_m: f32,
    /// See `radio_dash_m`.
    pub radio_lift_m: f32,
    /// The men's size, two states picked in the settings (the director, 2026-12-17, in place of the JS's growth with
    /// the zoom): large at the start or not, and how much larger than their base size (`soldier_model.fig_scale`) the
    /// large ones are drawn, the same at every zoom.
    pub fig_big: bool,
    /// See `fig_big`.
    pub fig_big_scale: f32,
    /// The places' floating labels over the map (js `site_markers`): on or off, and their height over the ground,
    /// metres (js 8 + 4 at the default zoom).
    pub site_markers: bool,
    /// See `site_markers`.
    pub site_marker_h_m: f32,
}

/// The twins' shader.
const XRAY_SHADER: &str = "embedded://rustline/shaders/spatial_unit_xray.wesl";
/// A twin's values (the shader's `XrayParams`).
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct XrayParams {
    /// The flat colour, linear.
    pub color: LinearRgba,
    /// Metres the twin is pulled toward the camera for the depth test against the map: feet and tracks sunk a little in
    /// the ground are not taken for hidden.
    pub pull: f32,
}

/// A twin's material.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct XrayMaterial {
    /// The values.
    #[uniform(0)]
    pub p: XrayParams,
}

impl Material for XrayMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(XRAY_SHADER.into())
    }

    /// In the alpha-mask pass: after the map's solid things have written their depth (the opaque pass), before any
    /// unit (theirs is the transmissive pass, [`units_after_twins`]), so only the map's depth is in the buffer.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.5)
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// Drawn only behind what is already there (Bevy's depth is reversed: nearer is greater, so behind is `Less`), and
    /// writing no depth (js `depthFunc: GreaterDepth`, `depthWrite: false`). The colour's alpha is left as the map
    /// wrote it: with the pixel filter on it marks what is built (pixel_units.rs), so a twin over a wall goes in
    /// blocks with the wall.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(ds) = descriptor.depth_stencil.as_mut() {
            ds.depth_write_enabled = Some(false);
            ds.depth_compare = Some(CompareFunction::Less);
        }
        if let Some(f) = descriptor.fragment.as_mut() {
            for t in f.targets.iter_mut().flatten() {
                t.write_mask = bevy::render::render_resource::ColorWrites::COLOR;
            }
        }
        Ok(())
    }
}

/// The smoke twins' shader.
const SMOKE_XRAY_SHADER: &str = "embedded://rustline/shaders/spatial_unit_smoke_xray.wesl";
/// A smoke twin's values (the shader's `SmokeXrayParams`).
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct SmokeXrayParams {
    /// The flat colour, linear (our units' twins' green).
    pub color: LinearRgba,
    /// How many plumes (x); the smoke's opacity that gives the full colour (y, `xray_smoke_full`).
    pub count: Vec4,
    /// The plumes, three rows each (plumes.rs `Plume::rows`).
    pub plumes: [Vec4; 192],
}

/// The material of our units' smoke twins: the green as strong as the smoke between the eye and the unit is thick.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct SmokeXrayMaterial {
    /// The values.
    #[uniform(0)]
    pub p: SmokeXrayParams,
}

impl Material for SmokeXrayMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(SMOKE_XRAY_SHADER.into())
    }

    /// In the transparent pass: after the plumes' pass (plumes_pass.rs), so the green lies over the smoke.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// Drawn where the unit itself is seen (its own depth or nearer: Bevy's depth is reversed, nearer is greater), and
    /// writing no depth.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(ds) = descriptor.depth_stencil.as_mut() {
            ds.depth_write_enabled = Some(false);
            ds.depth_compare = Some(CompareFunction::GreaterEqual);
        }
        Ok(())
    }
}

/// Our units' smoke twins' one material, its plumes refreshed each frame (plumes.rs `feed`).
#[derive(Resource, Clone)]
pub struct SmokeXrayMat(pub Handle<SmokeXrayMaterial>);

/// A unit's root: its twins' colour (a raider's red) and whether they show (not once it is dead).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Xray {
    /// The raiders' colour.
    pub raider: bool,
    /// A vehicle: pulled farther (its far side is farther behind its near one).
    pub veh: bool,
    /// The twins show.
    pub on: bool,
}

/// A see-through twin of a unit's mesh, and the unit's root.
#[derive(Component, Clone, Copy, Debug)]
pub struct XrayTwin(pub Entity);

/// A mesh already looked at for a twin.
#[derive(Component)]
pub struct XrayChecked;

/// The twins' materials: [raider][vehicle], green and red, a man's pull and a vehicle's.
#[derive(Resource, Clone)]
pub struct XrayMats(pub [[Handle<XrayMaterial>; 2]; 2]);

/// The command aids.
pub struct AidsPlugin;

impl Plugin for AidsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<XrayMaterial>::default())
            .add_plugins(MaterialPlugin::<SmokeXrayMaterial>::default())
            .add_systems(Startup, make_xray_mats)
            .add_systems(Update, (tint_units, twin_meshes, switch_twins, units_after_twins).chain())
            .init_resource::<RadioHold>()
            .init_resource::<BigFigures>()
            .add_systems(
                RunFixedMainLoop,
                radio_hold.after(super::tank_view::read_controls).in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            )
            .add_systems(Update, go_key.after(super::squad_view::squad_input).run_if(resource_exists::<Infantry>))
            .add_systems(
                Update,
                (draw_order_aids, draw_order_cursor, draw_cover_shields, draw_radio_aids).chain().after(super::paint::begin_paint).before(super::paint::flush_paint),
            )
            .add_systems(Update, (draw_plans, draw_radio_rings, size_figures))
            .add_systems(Update, paint_sights.run_if(resource_exists::<Infantry>))
            .add_systems(Last, drive_aids_run);
    }
}

/// 0xRRGGBB as a linear colour.
fn linear(hex: u32) -> LinearRgba {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_linear()
}

fn make_xray_mats(mut commands: Commands, cfg: Res<GameConfig>, mut mats: ResMut<Assets<XrayMaterial>>, mut smoke: ResMut<Assets<SmokeXrayMaterial>>) {
    let a = &cfg.aids;
    let mut make = |hex: u32, pull: f32| {
        let c = linear(hex) * a.xray_gain;
        mats.add(XrayMaterial { p: XrayParams { color: LinearRgba { alpha: 1.0, ..c }, pull } })
    };
    let set = [
        [make(a.xray_ours, a.xray_pull_man), make(a.xray_ours, a.xray_pull_veh)],
        [make(a.xray_foes, a.xray_pull_man), make(a.xray_foes, a.xray_pull_veh)],
    ];
    commands.insert_resource(XrayMats(set));
    let green = linear(a.xray_ours) * a.xray_gain;
    let p = SmokeXrayParams { color: LinearRgba { alpha: 1.0, ..green }, count: Vec4::new(0.0, a.xray_smoke_full, 0.0, 0.0), plumes: [Vec4::ZERO; 192] };
    commands.insert_resource(SmokeXrayMat(smoke.add(SmokeXrayMaterial { p })));
}

/// Marks each unit's root as it comes, with its side: the men by their squad's side, the tank and our transports
/// green, the Horde's vehicles red, one beside us green (an allied Rats hull: unit_marks::fleet_foe).
#[allow(clippy::type_complexity)]
fn tint_units(
    mut commands: Commands,
    inf: Option<Res<Infantry>>,
    fleet: Option<Res<crate::horde::Fleet>>,
    men: Query<(Entity, &SoldierModel), Without<Xray>>,
    ours: Query<Entity, (Or<(With<TankModel>, With<TransportModel>)>, Without<Xray>)>,
    foes: Query<(Entity, &VehBox), Without<Xray>>,
) {
    for (e, key) in &men {
        let raider = inf.as_deref().and_then(|i| i.squads.get(key.0)).is_some_and(|q| q.side != Side::Player);
        commands.entity(e).insert(Xray { raider, veh: false, on: true });
    }
    for e in &ours {
        commands.entity(e).insert(Xray { raider: false, veh: true, on: true });
    }
    for (e, b) in &foes {
        let raider = fleet.as_deref().and_then(|f| f.vehs.iter().find(|v| v.d.id == b.0).map(|v| super::unit_marks::fleet_foe(f, v))).unwrap_or(true);
        commands.entity(e).insert(Xray { raider, veh: true, on: true });
    }
}

/// A twin for each new solid mesh under a unit's root: the same mesh (bent by the same bones for a soldier's model),
/// the side's flat colour, a child of the mesh so it moves and hides with it.
#[allow(clippy::type_complexity)]
fn twin_meshes(
    mut commands: Commands,
    mats: Option<Res<XrayMats>>,
    smoke: Option<Res<SmokeXrayMat>>,
    new: Query<(Entity, &Mesh3d, Option<&SkinnedMesh>), (With<MeshMaterial3d<StandardMaterial>>, Without<XrayChecked>, Without<XrayTwin>)>,
    parents: Query<&ChildOf>,
    roots: Query<&Xray>,
) {
    let (Some(mats), Some(smoke)) = (mats, smoke) else { return };
    for (e, mesh, skin) in &new {
        let root = std::iter::once(e).chain(parents.iter_ancestors(e)).find(|a| roots.contains(*a));
        let twin = root.map(|root| {
            let x = roots.get(root).copied().unwrap_or(Xray { raider: false, veh: false, on: true });
            let mat = mats.0[usize::from(x.raider)][usize::from(x.veh)].clone();
            let base = (Mesh3d(mesh.0.clone()), Transform::IDENTITY, Visibility::Inherited, NotShadowCaster, NotShadowReceiver, NoFrustumCulling, XrayTwin(root));
            // ours get a second twin, green where the smoke hides them
            let in_smoke = (!x.raider).then(|| (base.clone(), MeshMaterial3d(smoke.0.clone())));
            ((base, MeshMaterial3d(mat)), in_smoke)
        });
        let skin = skin.cloned();
        // a stand-in may be gone by the time the commands run (its model came): then nothing is done
        commands.entity(e).queue_silenced(move |mut ew: EntityWorldMut| {
            ew.insert(XrayChecked);
            let Some((t, in_smoke)) = twin else { return };
            match skin {
                Some(s) => {
                    ew.with_child((t, s.clone()));
                    if let Some(m) = in_smoke {
                        ew.with_child((m, s));
                    }
                }
                None => {
                    ew.with_child(t);
                    if let Some(m) = in_smoke {
                        ew.with_child(m);
                    }
                }
            }
        });
    }
}

/// How much light a unit's material lets through: none to see, but enough for Bevy to draw it in the transmissive
/// pass, after the twins (bevy_pbr `reads_view_transmission_texture`).
const UNIT_TRANSMISSION: f32 = 1e-4;

/// Each solid mesh of a unit (a man, the tank, a transport, a Horde vehicle, their weapons and kit) drawn after the
/// twins: its material set to let a trace of light through ([`UNIT_TRANSMISSION`]), so Bevy draws it in the
/// transmissive pass (the camera has `ScreenSpaceTransmission`, voxel_render.rs). The twins then meet only the map's
/// depth, so a unit's own parts or another unit in front never light them (the director, 2026-12-06). The units'
/// materials are theirs alone (the vehicles' shared one, the soldiers' model's, the stand-ins'), so each is set once,
/// in place; a material given later (a wreck charred) is set when it comes.
#[allow(clippy::type_complexity)]
pub fn units_after_twins(
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut done: Local<std::collections::HashSet<AssetId<StandardMaterial>>>,
    meshes: Query<(Entity, &MeshMaterial3d<StandardMaterial>), (Changed<MeshMaterial3d<StandardMaterial>>, Without<XrayTwin>)>,
    parents: Query<&ChildOf>,
    roots: Query<(), With<Xray>>,
) {
    for (e, mat) in &meshes {
        let id = mat.0.id();
        if done.contains(&id) || !parents.iter_ancestors(e).chain(std::iter::once(e)).any(|a| roots.contains(a)) {
            continue;
        }
        let Some(mut m) = materials.get_mut(id) else { continue };
        done.insert(id);
        if m.alpha_mode == AlphaMode::Opaque && m.specular_transmission <= 0.0 {
            m.specular_transmission = UNIT_TRANSMISSION;
        }
    }
}

/// Each unit's twins on while it lives (js: a dead unit's twins go out), all off with `aids.xray` false; a mesh
/// swapped (a nearer or farther body) gives its twin the new one.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn switch_twins(
    cfg: Res<GameConfig>,
    inf: Option<Res<Infantry>>,
    fleet: Option<Res<Fleet>>,
    tr: Option<Res<Transports>>,
    mut roots: Query<(&mut Xray, Option<&SoldierModel>, Option<&VehBox>, Option<&TransportModel>)>,
    mut twins: Query<(&XrayTwin, &mut Visibility, &mut Mesh3d, &ChildOf)>,
    meshes: Query<&Mesh3d, (Without<XrayTwin>, Changed<Mesh3d>)>,
) {
    for (mut x, man, veh, trm) in &mut roots {
        let on = if let Some(k) = man {
            inf.as_deref().and_then(|i| i.squads.get(k.0)).and_then(|q| q.soldiers.get(k.1)).is_some_and(|m| m.alive())
        } else if let Some(v) = veh {
            fleet.as_deref().and_then(|f| f.vehs.iter().find(|w| w.d.id == v.0)).is_some_and(|w| w.hit.alive())
        } else if let Some(t) = trm {
            tr.as_deref().and_then(|r| r.list.iter().find(|w| w.d.id == t.id)).is_some_and(|w| w.hit.alive())
        } else {
            true
        };
        if x.on != on {
            x.on = on;
        }
    }
    for (twin, mut vis, mut mesh, parent) in &mut twins {
        let on = cfg.aids.xray && roots.get(twin.0).is_ok_and(|r| r.0.on);
        let want = if on { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
        if let Ok(m) = meshes.get(parent.parent())
            && m.0 != mesh.0
        {
            mesh.0 = m.0.clone();
        }
    }
}

/// The aids run's men stand this far past the house's far wall, metres, ours on the left of the camera's view and
/// the raiders on its right.
const RUN_BEHIND_M: f32 = 4.0;
/// See [`RUN_BEHIND_M`]: how far left and right of the house's middle.
const RUN_SIDE_M: f32 = 2.5;
/// The plan's first point, this many metres from the band toward the camera, the stop as far again to the right.
const RUN_PLAN_M: f32 = 16.0;
/// The preview's point: this many metres off the house's near wall, toward the camera.
const RUN_WALL_M: f32 = 1.5;
/// The bearing dragged from it, metres (away from the camera, over the house).
const RUN_DRAG_M: f32 = 6.0;
/// Real seconds the first squad walks to its sector before the screenshot.
const RUN_SECTOR_S: f32 = 4.0;
/// Real seconds the squad walks after the go before its screenshot.
const RUN_GO_S: f32 = 1.5;
/// Real seconds of play after the men are set down, for the fog of war to see the raiders.
const RUN_FOG_S: f32 = 0.6;
/// The aids run's camera this many times farther than the squad run's.
const RUN_ZOOM: f32 = 1.6;
/// The order preview's camera, nearer, of the squad run's.
const RUN_ZOOM_NEAR: f32 = 0.8;
/// Real seconds the scene is left to settle (the men's models read, posed) before its screenshot.
const RUN_SETTLE_S: f32 = 2.5;

/// Where the aids run is.
#[derive(Default)]
pub struct AidsRun {
    phase: u8,
    t0: f32,
    exit_at: u32,
    pass: bool,
    /// The bands the run set down, kept where they stand.
    bands: Vec<usize>,
    /// The camera's point when not the house.
    focus: Option<Vec2>,
}

/// `--aids <dir>`: the command aids' scenes one after the other, a screenshot of each. X-ray: a squad of ours and a
/// raider band behind the brick house of the squad run (`[squad_run]` focus_zone), the camera on the near side, time
/// stopped; fails when no twin shows.
#[allow(clippy::too_many_arguments)]
pub fn drive_aids_run(
    mode: Res<RunMode>,
    cfg: Res<GameConfig>,
    real: Res<Time<Real>>,
    mut vt: ResMut<Time<Virtual>>,
    frames: Res<bevy::diagnostic::FrameCount>,
    map: Option<Res<VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    mut rigs: Query<&mut RtsCamera>,
    twins: Query<&InheritedVisibility, With<XrayTwin>>,
    tanks: Query<&Tank>,
    (mut radio, mut tasks, mut cards_run): (ResMut<RadioHold>, ResMut<SquadTasks>, ResMut<super::cards::CardsRun>),
    (mut controls, mut menu, mut view): (ResMut<PlayerControls>, ResMut<super::ordermenu::OrderMenu>, ResMut<CommandView>),
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<AidsRun>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let RunMode::Aids { dir, exit_after } = &*mode else { return };
    let (Some(map), Some(mut inf)) = (map, inf) else { return };
    let r = &cfg.squad_run;
    let Some(z) = map.zones.iter().find(|z| z.name == r.focus_zone) else {
        eprintln!("rustline aiuti: manca la zona {:?}", r.focus_zone);
        exit.write(AppExit::error());
        return;
    };
    let vm = map.voxel_m;
    let mid = Vec2::new((z.lo[0] + z.hi[0]) as f32, (z.lo[2] + z.hi[2]) as f32) * 0.5 * vm;
    let half = Vec2::new((z.hi[0] - z.lo[0]) as f32, (z.hi[2] - z.lo[2]) as f32) * 0.5 * vm;
    let yaw = r.cam_yaw_deg.to_radians();
    // the camera looks along `fwd`; `right` is its right on screen
    let (fwd, right) = (Vec2::new(-yaw.sin(), -yaw.cos()), Vec2::new(yaw.cos(), -yaw.sin()));
    for mut rig in &mut rigs {
        rig.focus = st.focus.unwrap_or(mid);
        rig.focus_y = z.base as f32 * vm;
        rig.dist = r.cam_dist_m * if (8..=13).contains(&st.phase) { RUN_ZOOM_NEAR } else { RUN_ZOOM };
        let yaw = yaw + if st.phase == 97 { cards_run.yaw_off } else { 0.0 };
        rig.yaw = yaw;
        rig.yaw_target = yaw;
    }
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    let t = real.elapsed_secs();
    match st.phase {
        0 if t >= r.order_after_s => {
            let behind = mid + fwd * (half.abs().dot(fwd.abs()) + RUN_BEHIND_M);
            for (side, role, n, k) in [(Side::Player, "rifle", 4, -1.0), (Side::Raider, "r_rifle", 3, 0.6)] {
                match inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, behind + right * RUN_SIDE_M * k, role, n, cfg.infantry.hp, side) {
                    Ok(b) => {
                        for m in &mut inf.squads[b].soldiers {
                            m.cool = f32::INFINITY;
                        }
                        st.bands.push(b);
                    }
                    Err(e) => eprintln!("rustline aiuti: {e}"),
                }
            }
            // a moment of play so the fog of war sees the raiders (it is worked out in the fixed steps)
            st.t0 = t;
            st.phase = 1;
        }
        1 => {
            for &b in &st.bands {
                for m in &mut inf.squads[b].soldiers {
                    m.path.clear();
                }
            }
            if t < st.t0 + RUN_FOG_S {
                return;
            }
            vt.pause();
            st.t0 = t;
            st.phase = 2;
        }
        2 if t >= st.t0 + RUN_SETTLE_S => {
            shot(&mut commands, "porting-gap-xray.png");
            let shown = twins.iter().filter(|v| v.get()).count();
            println!("rustline aiuti: x-ray, {shown} sagome di {} pronte", twins.iter().count());
            st.pass = shown > 0;
            st.t0 = t;
            st.phase = 3;
        }
        3 => {
            if let Ok(tk) = tanks.single() {
                st.focus = Some(tk.pos);
            }
            st.t0 = t;
            st.phase = 4;
        }
        4 if t >= st.t0 + 0.5 => {
            shot(&mut commands, "porting-gap-xray-scoperto.png");
            st.t0 = t;
            st.phase = 5;
        }
        // Radio and plan: time running at radio_slow, our band's plan laid with V (a sector, then a stop), grey on the
        // ground under the radio's banner; then the go.
        5 if t >= st.t0 + 0.3 => {
            let Some(&ours) = st.bands.first() else {
                st.phase = 98;
                return;
            };
            let near = inf.squads[ours].soldiers.iter().find(|m| m.alive()).map_or(mid, |m| m.pos);
            st.focus = Some(near);
            vt.unpause();
            vt.set_relative_speed(cfg.aids.radio_slow);
            radio.go = Some(0);
            let first = Command::Ground { kind: crate::systems::infantry::OrderKind::Cover, at: near - fwd * RUN_PLAN_M, face: Some(yaw + std::f32::consts::PI), quiet: false, append: false };
            let then = Command::Ground { kind: crate::systems::infantry::OrderKind::Move, at: near - fwd * RUN_PLAN_M + right * RUN_PLAN_M, face: None, quiet: false, append: true };
            for cmd in [first, then] {
                send(&mut tasks, &mut radio, ours, cmd);
            }
            inf.pick(Some(ours), false);
            st.t0 = t;
            st.phase = 6;
        }
        6 if t >= st.t0 + RUN_SETTLE_S => {
            shot(&mut commands, "porting-gap-radio-piano.png");
            println!("rustline aiuti: radio, tempo al {:.0}%, {} ordini in attesa del via", vt.relative_speed() * 100.0, radio.wait.len());
            st.pass &= radio_on(&vt) && radio.wait.len() == 2 && tasks.0.is_empty();
            radio.go = None;
            let sent = release(&mut radio, &mut tasks);
            st.pass &= sent.len() == 1;
            vt.set_relative_speed(1.0);
            st.t0 = t;
            st.phase = 7;
        }
        7 if t >= st.t0 + RUN_GO_S => {
            vt.pause();
            shot(&mut commands, "porting-gap-via.png");
            if let Some(&ours) = st.bands.first() {
                let q = &inf.squads[ours];
                let moving = q.soldiers.iter().filter(|m| m.alive() && !m.path.is_empty()).count();
                println!("rustline aiuti: via, {moving} uomini in marcia, {} tappe", q.stops.len());
                st.pass &= moving > 0;
            }
            st.t0 = t;
            st.phase = 8;
        }
        // The order's preview: the band picked, the mouse by the house's near wall; then the button held with a
        // bearing dragged (the cover map); then time running (one shield per squad).
        8 if t >= st.t0 + 0.5 => {
            let point = mid - fwd * (half.abs().dot(fwd.abs()) + RUN_WALL_M);
            st.focus = Some(point);
            controls.mouse = Some(Vec3::new(point.x, crate::systems::infantry::ground_y(&map, point), point.y));
            // the first squad of ours: in radio reach (the band behind the house is out of it)
            let first = inf.ours().first().copied();
            inf.pick(first, false);
            st.t0 = t;
            st.phase = 9;
        }
        9 if t >= st.t0 + 1.0 => {
            shot(&mut commands, "porting-gap-anteprima.png");
            if let Some(m) = controls.mouse {
                let point = m.xz();
                menu.hold = Some((t, point));
                view.arrow = Some((point, point + fwd * RUN_DRAG_M));
            }
            st.t0 = t;
            st.phase = 10;
        }
        10 if t >= st.t0 + 1.0 => {
            shot(&mut commands, "porting-gap-mappa-coperture.png");
            menu.hold = None;
            view.arrow = None;
            st.focus = st.bands.first().and_then(|&b| inf.squads[b].soldiers.iter().find(|m| m.alive())).map(|m| m.pos);
            vt.unpause();
            st.t0 = t;
            st.phase = 11;
        }
        11 if t >= st.t0 + 1.0 => {
            shot(&mut commands, "porting-gap-scudi-squadra.png");
            // the first squad to a sector facing away from the camera, by the house
            let point = mid - fwd * (half.abs().dot(fwd.abs()) + RUN_WALL_M);
            if let Some(&first) = inf.ours().first() {
                tasks.0.push(TaskRequest { squad: first, cmd: Command::Ground { kind: crate::systems::infantry::OrderKind::Cover, at: point, face: Some(yaw + std::f32::consts::PI * 0.75), quiet: false, append: false } });
                inf.pick(Some(first), false);
            }
            st.focus = Some(point);
            st.t0 = t;
            st.phase = 12;
        }
        12 if t >= st.t0 + RUN_SECTOR_S => {
            vt.pause();
            st.t0 = t;
            st.phase = 13;
        }
        13 if t >= st.t0 + 1.0 => {
            shot(&mut commands, "porting-gap-settore.png");
            let held = inf.ours().first().is_some_and(|&s| inf.squads[s].sector.is_some());
            println!("rustline aiuti: settore {}", if held { "tenuto" } else { "assente" });
            st.pass &= held;
            // the squads' cards next (cards.rs): a soldier dragged, a name, a card on a post, the box
            cards_run.start = true;
            st.phase = 97;
        }
        97 => {
            st.focus = cards_run.focus.or(st.focus);
            if cards_run.done {
                st.pass &= cards_run.pass;
                st.phase = 98;
            }
        }
        98 => {
            st.exit_at = frames.0 + exit_after;
            st.phase = 99;
        }
        99 if frames.0 >= st.exit_at => {
            exit.write(if st.pass { AppExit::Success } else { AppExit::error() });
        }
        _ => {}
    }
}

/// The radio (F) and the plan (V): what the radio's pointer is on, the turret's bearing held, the plan's orders.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct RadioHold {
    /// F is held: orders by the mouse while driving.
    pub on: bool,
    /// The point under the mouse while the radio is on (the tank's own pointer holds the turret's bearing).
    pub mouse: Option<Vec3>,
    /// The tank's pointer when F went down: the turret keeps it.
    aim: Option<Vec3>,
    /// The left button was held when F was let go: it is not a shot till it is up (js `menuBlock`).
    block: bool,
    /// V is held: the orders given wait for the go; how many were laid since it went down.
    pub go: Option<u32>,
    /// The orders waiting for the go, squad by squad in the order they were given (js `sq.goWait`).
    pub wait: Vec<(usize, Command)>,
}

/// The radio is on: time runs slowed and not stopped (only [`radio_hold`] slows it).
pub fn radio_on(vt: &Time<Virtual>) -> bool {
    !vt.is_paused() && vt.relative_speed() < 1.0
}

/// Orders are given now (js `ordersOn`): in the tactical pause, or with the radio held.
pub fn orders_on(vt: &Time<Virtual>) -> bool {
    vt.is_paused() || radio_on(vt)
}

/// Sends `cmd` to squad `squad`, or, with V held, lays it in the plan for the go: a plain order starts the squad's
/// plan again, a stop (Shift) is added to it (js issueOrder with `goHeld`). True when sent now.
pub fn send(tasks: &mut SquadTasks, radio: &mut RadioHold, squad: usize, cmd: Command) -> bool {
    let Some(n) = radio.go.as_mut() else {
        tasks.0.push(TaskRequest { squad, cmd });
        return true;
    };
    *n += 1;
    if !matches!(cmd, Command::Ground { append: true, .. }) {
        radio.wait.retain(|w| w.0 != squad);
    }
    radio.wait.push((squad, cmd));
    false
}

/// The orders of the plan, sent: each squad's in the order given, the first as it was and the rest as stops after it
/// (js `releaseGo`). Returns the squads sent.
pub fn release(radio: &mut RadioHold, tasks: &mut SquadTasks) -> Vec<usize> {
    let mut sent: Vec<usize> = Vec::new();
    for (squad, mut cmd) in std::mem::take(&mut radio.wait) {
        if sent.contains(&squad) {
            if let Command::Ground { append, .. } = &mut cmd {
                *append = true;
            }
        } else {
            sent.push(squad);
        }
        tasks.0.push(TaskRequest { squad, cmd });
    }
    sent
}

/// F held while driving (js `radioUpkeep`): the radio on, time slowed, the tank's pointer held where it was (the
/// turret keeps its bearing, the camera does not lean to the mouse), the gun and the coax quiet; let go, the left
/// button held is not a shot till it is up.
#[allow(clippy::too_many_arguments)]
pub fn radio_hold(
    cfg: Res<GameConfig>,
    mode: Res<RunMode>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    screen: Option<Res<Screen>>,
    mut vt: ResMut<Time<Virtual>>,
    mut radio: ResMut<RadioHold>,
    mut c: ResMut<PlayerControls>,
    (tanks, battle, mission): (Query<&Tank>, Option<Res<Battle>>, Option<Res<Mission>>),
) {
    if !matches!(*mode, RunMode::Play) {
        return;
    }
    let alive = tanks.single().is_ok() && battle.is_none_or(|b| b.tank_hp > 0.0);
    let playing = mission.is_none_or(|m| m.outcome == Outcome::Playing) && screen.is_none_or(|s| *s == Screen::Play);
    let on = cfg.aids.radio_hold && alive && playing && !vt.is_paused() && keys.pressed(KeyCode::KeyF);
    if on && !radio.on {
        radio.aim = c.mouse;
    }
    if !on && radio.on {
        radio.block = buttons.pressed(MouseButton::Left);
        radio.mouse = None;
    }
    radio.on = on;
    // the pause keeps its own clock: the speed is set only while time runs
    if !vt.is_paused() {
        let k = if on { cfg.aids.radio_slow } else { 1.0 };
        if vt.relative_speed() != k {
            vt.set_relative_speed(k);
        }
    }
    if on {
        radio.mouse = c.mouse;
        c.mouse = radio.aim;
        c.trigger = false;
        c.coax = false;
    } else if radio.block {
        if buttons.pressed(MouseButton::Left) {
            c.trigger = false;
        } else {
            radio.block = false;
        }
    }
}

/// V (js `goKey`): down, the orders given wait; up with none given, the waiting squads go together ("Via!"). A plan
/// laid is said on the radio; a squad that is gone loses its plan.
#[allow(clippy::too_many_arguments)]
pub fn go_key(
    mode: Res<RunMode>,
    keys: Res<ButtonInput<KeyCode>>,
    inf: Res<Infantry>,
    mut radio: ResMut<RadioHold>,
    mut tasks: ResMut<SquadTasks>,
    mut follow: ResMut<Following>,
    mut battle: Option<ResMut<Battle>>,
    tanks: Query<&Tank>,
    mut laid: Local<u32>,
) {
    if !matches!(*mode, RunMode::Play) || tanks.single().is_err() {
        return;
    }
    radio.wait.retain(|w| inf.squads.get(w.0).is_some_and(|q| q.soldiers.iter().any(|m| m.alive())));
    // Ctrl held: the orders wait for the go (interface v03: V gets on and off)
    let ctrl = [KeyCode::ControlLeft, KeyCode::ControlRight];
    if keys.any_just_pressed(ctrl) {
        radio.go = Some(0);
        *laid = 0;
    }
    // the orders laid this frame, said once (js issueOrder: one squad, or how many)
    if let Some(n) = radio.go
        && n > *laid
    {
        let mut who: Vec<usize> = radio.wait.iter().map(|w| w.0).collect();
        who.dedup();
        let line = if who.len() > 1 { format!("{} squadre pronte: partono al via (Ctrl).", who.len()) } else { "Pronti, aspettiamo il via (Ctrl).".to_owned() };
        let name = if who.len() > 1 { "Radio".to_owned() } else { who.first().and_then(|&s| inf.squads.get(s)).map_or_else(|| "Radio".to_owned(), |q| q.name.clone()) };
        if let Some(b) = battle.as_mut() {
            b.say(&name, &line);
        }
        *laid = n;
    }
    if radio.go.is_some() && !keys.any_pressed(ctrl) {
        let n = radio.go.take().unwrap_or(0);
        if n == 0 {
            let sent = release(&mut radio, &mut tasks);
            for &s in &sent {
                let post = tasks.0.iter().rev().find(|t| t.squad == s).is_some_and(|t| matches!(t.cmd, Command::Post { .. }));
                follow.set(s, post);
            }
            let line = match sent.len() {
                0 => "Nessuna squadra aspetta il via. Tieni V mentre dai un ordine.".to_owned(),
                1 => "Via!".to_owned(),
                k => format!("Via! {k} squadre partono insieme."),
            };
            if let Some(b) = battle.as_mut() {
                b.say("Radio", &line);
            }
        }
    }
}

/// The planning pointer's tag "PIANIFICA · Ctrl" (js drawCursor, iteration 184); the radio's old banner is gone with
/// interface v03.
pub fn draw_radio_aids(vt: Res<Time<Virtual>>, radio: Res<RadioHold>, screen: Option<Res<Screen>>, mut paint: ResMut<Paint>) {
    if screen.is_some_and(|s| *s != Screen::Play) {
        return;
    }
    let p = &mut *paint;
    if radio.go.is_some() && orders_on(&vt) {
        let (x, y) = (p.mouse.x, p.mouse.y);
        let lab = "PIANIFICA · Ctrl";
        let w = Paint::measure_px(lab, LABEL_PX) + 16.0;
        p.rrect(x + 14.0, y + 12.0, w, 26.0, 4.0, Some(rgba(46, 44, 40, 0.94)), Some(hex("#c8c2b4")));
        p.text_px(lab, x + 22.0, y + 25.0, LABEL_PX, hex("#e0dace"), Align::Left);
    }
}

/// What a place's floating label shows (js biomes.js `markerSprite` icons).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteIcon {
    /// A raiders' camp, the Horde's gate.
    Skull,
    /// The sector's exit.
    Arrow,
}

/// The places' labels to draw: where, the words, the colour, the icon (js biomes.js `buildPropsView` markers): each
/// camp not yet fallen "CAMPO PREDONI", the exit "USCITA", in the last stand the Horde's gate.
pub fn site_marks(play: Option<&crate::campaign::sector::SectorPlay>, mission: Option<&Mission>) -> Vec<(Vec2, &'static str, Color, SiteIcon)> {
    let mut out = Vec::new();
    for c in play.map_or(&[][..], |p| &p.camps[..]).iter().filter(|c| c.how.is_none()) {
        out.push((c.at, "CAMPO PREDONI", hex("#ff6a50"), SiteIcon::Skull));
    }
    match (play.and_then(|p| p.last.as_ref()), mission) {
        (Some(l), _) => out.push((l.gate, "CANCELLO DELL'ORDA", hex("#ff5a40"), SiteIcon::Skull)),
        (None, Some(m)) => out.push((m.exit, "USCITA", hex("#8cff6a"), SiteIcon::Arrow)),
        _ => {}
    }
    out
}

/// The places' labels floating over the map once explored (js biomes.js `updatePropsView`, the markers drawn over
/// everything): a dark pill in the place's colour, its icon in a disc, its name.
#[allow(clippy::too_many_arguments)]
pub fn draw_site_markers(
    cfg: Res<GameConfig>,
    screen: Res<Screen>,
    map: Option<Res<VoxelMap>>,
    fog: Option<Res<crate::systems::fog::Fog>>,
    (play, mission): (Option<Res<crate::campaign::sector::SectorPlay>>, Option<Res<Mission>>),
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut paint: ResMut<Paint>,
) {
    let Some(map) = map else { return };
    if *screen != Screen::Play || !cfg.aids.site_markers {
        return;
    }
    let Some((cam, gt)) = cams.iter().find(|(c, _)| c.is_active) else { return };
    let p = &mut *paint;
    for (at, txt, col, icon) in site_marks(play.as_deref(), mission.as_deref()) {
        if fog.as_deref().is_some_and(|f| !f.explored(at)) {
            continue;
        }
        let w3 = Vec3::new(at.x, crate::systems::infantry::ground_y(&map, at) + cfg.aids.site_marker_h_m, at.y);
        let Some(q) = super::interface::to_screen(cam, gt, w3, p.scale) else { continue };
        let tw = Paint::measure(txt, SITE_FONT, true);
        let (w, h) = (tw + 40.0, 22.0);
        let (x0, y0) = (q.x - w / 2.0, q.y - h / 2.0);
        p.rrect(x0, y0, w, h, h / 2.0, Some(rgba(16, 11, 8, 0.8)), Some(col));
        let (cx, cy) = (x0 + 11.0, q.y);
        p.circle(cx, cy, 7.5, Some(col), None);
        let ink = hex("#1a120c");
        match icon {
            SiteIcon::Skull => {
                p.circle(cx, cy - 1.0, 4.0, Some(ink), None);
                p.fill_rect(cx - 2.5, cy + 1.5, 5.0, 3.0, ink);
            }
            SiteIcon::Arrow => p.triangle(Vec2::new(cx - 3.0, cy - 4.0), Vec2::new(cx + 4.5, cy), Vec2::new(cx - 3.0, cy + 4.0), ink),
        }
        p.text_b(txt, x0 + 24.0, q.y, SITE_FONT, hex("#fff2d8"), Align::Left);
    }
}

/// The places' labels' text size, logical pixels.
const SITE_FONT: f32 = 12.0;

/// The men's size picked in the settings: large ("Unità grandi") or not ("Nessuno zoom"); `None` until the config's
/// `fig_big` is read.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BigFigures(pub Option<bool>);

/// How much a man's model is scaled: its base size, `big_scale` times as much when the large figures are picked. The
/// same at every zoom.
///
/// ```
/// use rustline::presentation::aids::figure_scale;
/// assert_eq!(figure_scale(1.3, false, 1.4), 1.3);
/// assert!((figure_scale(1.3, true, 1.4) - 1.82).abs() < 1e-6);
/// ```
pub fn figure_scale(base: f32, big: bool, big_scale: f32) -> f32 {
    if big { base * big_scale } else { base }
}

/// The men's models at the size the settings pick ([`figure_scale`]). Only the drawing.
pub fn size_figures(cfg: Res<GameConfig>, mut fig: ResMut<BigFigures>, mut roots: Query<&mut Transform, With<super::soldier_model::FigRoot>>) {
    let big = *fig.0.get_or_insert(cfg.aids.fig_big);
    let s = figure_scale(cfg.soldier_model.man_scale * cfg.soldier_model.fig_scale, big, cfg.aids.fig_big_scale);
    for mut tr in &mut roots {
        if (tr.scale.x - s).abs() > 1e-4 {
            tr.scale = Vec3::splat(s);
        }
    }
}

/// The settings on the pause screen (Esc; interface v03, design/interfaccia-v01.md section 6): the sound on or off,
/// the men's size, "Nessuno zoom" or "Unità grandi" (the director, 2026-12-17; it was the JS's "Figure con lo zoom",
/// hud.js iteration 188), the graphics quality (quality.rs: automatic, or a level fixed for this GPU) and the pixel
/// filter's blocks, «normale» or «fine» (pixel_units.rs, the director 2026-12-21; F12 still turns the filter on and
/// off), each a click to change it, said on the radio line. The first two left the field's panels for here, as the
/// director chose.
#[allow(clippy::too_many_arguments)]
pub fn draw_settings(
    mut quality: ResMut<super::quality::Quality>,
    mut pixel: ResMut<super::pixel_units::PixelUnits>,
    cfg: Res<GameConfig>,
    screen: Res<Screen>,
    mut fig: ResMut<BigFigures>,
    mut paint: ResMut<Paint>,
    mut ui: ResMut<super::interface::UiState>,
    bank: Option<Res<super::sound::SfxBank>>,
    mut battle: Option<ResMut<Battle>>,
) {
    if *screen != Screen::Pause {
        return;
    }
    let p = &mut *paint;
    let big = fig.0.unwrap_or(cfg.aids.fig_big);
    let muted = bank.is_some_and(|b| b.muted) != ui.want_mute;
    let (w, bw, bh) = (SETTINGS_W, SETTINGS_W, 28.0);
    let x = p.w / 2.0 - w / 2.0;
    let mut y = p.h / 2.0 + 130.0;
    let green = hex("#b6d77a");
    let line = |p: &mut Paint, y: f32, lab: String, lit: bool| -> bool {
        p.rrect(x, y, bw, bh, 4.0, Some(rgba(24, 18, 14, 0.85)), Some(if lit { green } else { rgba(142, 75, 39, 0.55) }));
        p.text(lab, x + bw / 2.0, y + bh / 2.0, 13.0, if lit { green } else { hex("#e8dcc0") }, Align::Center);
        let hit = p.click && p.hover(x, y, bw, bh);
        if hit {
            p.click = false;
        }
        hit
    };
    let sound = if muted { "Audio: spento ›" } else { "Audio: acceso ›" };
    if line(p, y, sound.to_string(), !muted) {
        ui.want_mute = !ui.want_mute;
    }
    y += bh + 8.0;
    let lab = if big { "Fanteria: unità grandi ›" } else { "Fanteria: nessuno zoom ›" };
    if line(p, y, lab.to_string(), big) {
        fig.0 = Some(!big);
        let said = if big { "Fanteria: nessuno zoom." } else { "Fanteria: unità grandi." };
        if let Some(b) = battle.as_deref_mut() {
            b.say("Grafica", said);
        }
    }
    y += bh + 8.0;
    if quality.rules.is_some() && line(p, y, format!("Grafica: {} ›", quality.label()), false) {
        quality.cycle();
        if let Some(b) = battle.as_deref_mut() {
            b.say("Grafica", &format!("qualità {}.", quality.label()));
        }
    }
    y += bh + 8.0;
    let fine = pixel.fine;
    let lab = if fine { "Filtro pixel: fine ›" } else { "Filtro pixel: normale ›" };
    if line(p, y, lab.to_string(), fine) {
        pixel.fine = !fine;
        super::pixel_units::save_fine(pixel.fine);
        if let Some(b) = battle.as_deref_mut() {
            b.say("Grafica", if pixel.fine { "filtro pixel fine." } else { "filtro pixel normale." });
        }
    }
}

/// The settings' lines' width, logical pixels.
const SETTINGS_W: f32 = 340.0;

/// The radio's rings on the ground (js view.js `R3.radio`, `R3.opRings`): the tank's, dashed cyan round it, and each
/// linked radio operator's own; brighter while orders are given. Each dash lies on the ground under it.
#[allow(clippy::too_many_arguments)]
pub fn draw_radio_rings(
    cfg: Res<GameConfig>,
    vt: Res<Time<Virtual>>,
    inf: Option<Res<Infantry>>,
    map: Option<Res<VoxelMap>>,
    battle: Option<Res<crate::systems::combat::Battle>>,
    tanks: Query<&Tank>,
    mut gizmos: Gizmos,
) {
    let (Some(inf), Some(map)) = (inf, map) else { return };
    let Ok(tk) = tanks.single() else { return };
    if battle.is_some_and(|b| b.tank_hp <= 0.0) {
        return;
    }
    let a = &cfg.aids;
    let col = Color::srgba(0.31, 0.89, 0.88, if orders_on(&vt) { a.radio_ring_alpha_cmd } else { a.radio_ring_alpha });
    let ring = |gizmos: &mut Gizmos, at: Vec2, r: f32| {
        // dashes about `radio_dash_m` long with gaps of the same, as the JS's 1.4 / 0.9
        let n = ((std::f32::consts::TAU * r / a.radio_dash_m) as usize).clamp(16, 512) & !1;
        let pt = |i: usize| {
            let ang = i as f32 / n as f32 * std::f32::consts::TAU;
            let p = at + Vec2::new(ang.cos(), ang.sin()) * r;
            Vec3::new(p.x, crate::systems::infantry::ground_y(&map, p) + a.radio_lift_m, p.y)
        };
        for i in (0..n).step_by(2) {
            gizmos.line(pt(i), pt(i + 1), col);
        }
    };
    ring(&mut gizmos, tk.pos, cfg.infantry.radio_range_m);
    for &o in &inf.links.relays {
        ring(&mut gizmos, o, inf.links.op_range);
    }
}

/// The orders waiting for the go, grey on the ground (js iteration 184: a plan is grey till the go): a ring where
/// each goes, a line between a squad's stops, the dragged bearing as a short arrow.
pub fn draw_plans(radio: Res<RadioHold>, inf: Option<Res<Infantry>>, map: Option<Res<VoxelMap>>, mut gizmos: Gizmos) {
    let (Some(inf), Some(map)) = (inf, map) else { return };
    let grey = Color::srgba(0.6, 0.59, 0.56, 0.9);
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let at3 = |p: Vec2| Vec3::new(p.x, crate::systems::infantry::ground_y(&map, p) + 0.35, p.y);
    let mut last: Option<(usize, Vec2)> = None;
    for &(s, cmd) in &radio.wait {
        let (to, face) = match cmd {
            Command::Ground { at, face, .. } | Command::Ambush { at, face } => (Some(at), face),
            Command::Attack((fs, fi)) | Command::Suppress((fs, fi)) => (inf.squads.get(fs).and_then(|q| q.soldiers.get(fi)).map(|m| m.pos), None),
            _ => (None, None),
        };
        let Some(to) = to else { continue };
        let from = match last {
            Some((ls, p)) if ls == s => Some(p),
            _ => inf.squads.get(s).and_then(|q| q.soldiers.iter().find(|m| m.alive())).map(|m| m.pos),
        };
        if let Some(f) = from {
            gizmos.line(at3(f), at3(to), grey);
        }
        gizmos.circle(Isometry3d::new(at3(to), flat), 0.7, grey);
        if let Some(a) = face {
            gizmos.arrow(at3(to), at3(to + Vec2::new(a.sin(), a.cos()) * 3.0), grey);
        }
        last = Some((s, to));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_men_are_their_base_size_or_the_large_one_and_nothing_between() {
        // Arrange: the shipped values
        let all: toml::Table = toml::from_str(include_str!("../../config/game.toml")).unwrap();
        let aids = all["aids"].as_table().unwrap();
        let big_scale = aids["fig_big_scale"].as_float().unwrap() as f32;
        let base = 1.3;
        // Act, Assert: two sizes, whatever the zoom (the function takes none)
        assert_eq!(super::figure_scale(base, false, big_scale), base);
        assert!((super::figure_scale(base, true, big_scale) - base * big_scale).abs() < 1e-6);
        assert!(big_scale > 1.0, "the large men are larger");
        assert!(aids["fig_big"].as_bool().unwrap(), "the game starts with the large men (the director, 2026-12-20)");
        assert!(!aids.contains_key("fig_far") && !aids.contains_key("fig_far_max") && !aids.contains_key("fig_far_steps"), "the growth with the zoom is gone");
    }

    use super::*;
    use crate::systems::infantry::OrderKind;

    fn go_to(x: f32, append: bool) -> Command {
        Command::Ground { kind: OrderKind::Cover, at: Vec2::new(x, 0.0), face: None, quiet: false, append }
    }

    #[test]
    fn without_v_an_order_goes_at_once() {
        let (mut tasks, mut radio) = (SquadTasks::default(), RadioHold::default());
        assert!(send(&mut tasks, &mut radio, 0, go_to(1.0, false)));
        assert_eq!(tasks.0.len(), 1);
        assert!(radio.wait.is_empty());
    }

    #[test]
    fn with_v_held_orders_wait_a_stop_adds_a_plain_order_starts_again_and_the_go_sends_them_in_order() {
        // Arrange: V down
        let (mut tasks, mut radio) = (SquadTasks::default(), RadioHold { go: Some(0), ..default() });
        // Act: squad 0 an order and a stop, squad 1 one order then another in its place
        send(&mut tasks, &mut radio, 0, go_to(1.0, false));
        send(&mut tasks, &mut radio, 0, go_to(2.0, true));
        send(&mut tasks, &mut radio, 1, go_to(3.0, false));
        send(&mut tasks, &mut radio, 1, go_to(4.0, false));
        // Assert: nothing sent, the plan as laid (js goWait: append concatenates, a plain order replaces)
        assert!(tasks.0.is_empty());
        assert_eq!(radio.go, Some(4));
        let plan: Vec<(usize, f32)> = radio.wait.iter().map(|(s, c)| (*s, if let Command::Ground { at, .. } = c { at.x } else { -1.0 })).collect();
        assert_eq!(plan, [(0, 1.0), (0, 2.0), (1, 4.0)]);
        // the go: both squads, the first order as given and the stop after it
        let sent = release(&mut radio, &mut tasks);
        assert_eq!(sent, [0, 1]);
        assert!(radio.wait.is_empty());
        let appends: Vec<bool> = tasks.0.iter().map(|t| matches!(t.cmd, Command::Ground { append: true, .. })).collect();
        assert_eq!(appends, [false, true, false]);
    }

    #[test]
    fn the_radio_is_told_from_the_slowed_time_and_orders_are_on_in_the_pause_too() {
        let mut vt = Time::<Virtual>::default();
        assert!(!radio_on(&vt) && !orders_on(&vt));
        vt.set_relative_speed(0.4);
        assert!(radio_on(&vt) && orders_on(&vt));
        vt.pause();
        assert!(!radio_on(&vt) && orders_on(&vt), "the pause is not the radio, though orders are on");
    }
}

/// A cover's colour from the palette: green (`ok`) heavy, yellow (`xp`) light, red (`bad`) in the open (the director's
/// shields, 2026-12-17).
fn cover_col(q: u8, pal: &super::ui_layout::Pal) -> Color {
    match q {
        2 => pal.ok,
        1 => pal.xp,
        _ => pal.bad,
    }
}

/// The director's cover shield (assets/ui/v01/COVER_q.png, 16 x 16, design/interfaccia-v01/scudi-copertura.png): red
/// and broken in the open, yellow with a bar light, green with a cross heavy; its centre at (x, y), one pixel of the
/// drawing one pixel of the canvas, `a` its opacity.
fn shield(p: &mut Paint, x: f32, y: f32, q: u8, a: f32, pal: &super::ui_layout::Pal) {
    let name = ["COVER_0", "COVER_1", "COVER_2"][q.min(2) as usize];
    p.v01_sprite(name, None, (x - SHIELD_HALF).round(), (y - SHIELD_HALF).round(), 2.0 * SHIELD_HALF, 2.0 * SHIELD_HALF, super::paint::alpha(cover_col(q, pal), a));
}

/// Half the shield's side, canvas pixels (the drawing is 16 x 16).
const SHIELD_HALF: f32 = 8.0;

/// The nearest raider seen within `r` metres of `at`, as a direction from it.
fn threat_from(inf: &Infantry, at: Vec2, r: f32) -> Option<Vec2> {
    inf.squads
        .iter()
        .filter(|q| q.side == Side::Raider)
        .flat_map(|q| q.soldiers.iter())
        .filter(|m| m.alive() && m.pos.distance(at) <= r)
        .min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at)))
        .map(|m| (m.pos - at).normalize_or_zero())
}

/// The order being aimed at the point under the mouse, or where the right button went down (js `drawOrderAids`):
/// over a house, its badge; over the ground, the ghost men where the picked squads' men will stand on the cover order
/// with each spot's cover, the cover map round the point while the button is held, the badge of the point's own cover
/// before it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
/// The cursor shows the order a right click would give before the click (design/orders.md section 1): its icon and
/// short name from the orders' table, by the pointer (with the pointer off the window, the automatic runs, by the
/// point on the ground).
#[allow(clippy::too_many_arguments)]
pub fn draw_order_cursor(
    cfg: Res<GameConfig>,
    vt: Res<Time<Virtual>>,
    screen: Option<Res<Screen>>,
    map: Option<Res<VoxelMap>>,
    controls: Res<PlayerControls>,
    (radio, view, menu): (Res<RadioHold>, Res<CommandView>, Res<super::ordermenu::OrderMenu>),
    cards: Res<super::cards::Cards>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut paint: ResMut<Paint>,
) {
    let Some(cmd) = view.aim else { return };
    if !orders_on(&vt) || screen.is_some_and(|s| *s != Screen::Play) || menu.open.is_some() || cards.drag.is_some() || cards.boxsel.is_some() {
        return;
    }
    let p = &mut *paint;
    if menu.hold.is_none() && p.over_ui() {
        return;
    }
    let off = p.mouse.x < 0.0 || p.mouse.y < 0.0 || p.mouse.x > p.w || p.mouse.y > p.h;
    let (mx, my) = if off {
        let mouse = if radio.on { radio.mouse } else { controls.mouse };
        let (Some(m), Some(map), Some((cam, gt))) = (mouse, map, cams.iter().next()) else { return };
        let q = m.xz();
        let Some(g) = super::interface::to_screen(cam, gt, Vec3::new(q.x, crate::systems::infantry::ground_y(&map, q), q.y), p.scale) else { return };
        (g.x, g.y)
    } else {
        (p.mouse.x, p.mouse.y)
    };
    let row = cfg.infantry.orders.row(cmd.id());
    let col = hex(&row.color);
    let short = row.short_for(view.aim_vehicles).to_owned();
    let w = Paint::measure(&short, 13.0, true) * 1.1 + 40.0;
    let (x, y) = (mx + 16.0, my + 8.0);
    p.rrect(x, y, w, 24.0, 5.0, Some(rgba(12, 10, 8, 0.88)), Some(col));
    order_icon(p, row.icon, x + 13.0, y + 12.0, col);
    p.text_b(short, x + 28.0, y + 12.0, 13.0, col, Align::Left);
}

/// The sectors' fans outlined on the ground while orders are given (design/orders.md section 4): each squad's sector
/// mark in its colour (the picked squads' stronger), and the one being dragged in gold, as wide and deep as the first
/// squad picked holds it. Their edges are drawn always (squad_view.rs `draw_mark`). Painted with the world's marks,
/// under the panels (interface.rs).
#[allow(clippy::too_many_arguments)]
pub fn draw_order_fans(
    cfg: Res<GameConfig>,
    vt: Res<Time<Virtual>>,
    screen: Option<Res<Screen>>,
    (inf, map, view): (Option<Res<Infantry>>, Option<Res<VoxelMap>>, Res<CommandView>),
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut paint: ResMut<Paint>,
) {
    use crate::systems::infantry::OrderMark;
    let (Some(inf), Some(map), Some((cam, gt))) = (inf, map, cams.iter().next()) else { return };
    if !orders_on(&vt) || screen.is_some_and(|s| *s != Screen::Play) {
        return;
    }
    let p = &mut *paint;
    let sc = p.scale;
    let mut fans: Vec<(Vec2, f32, f32, f32, Color)> = Vec::new();
    for s in inf.ours() {
        let q = &inf.squads[s];
        if let Some(OrderMark::Sector { at, face, arc, depth }) = q.mark {
            let k = if q.picked { 0.95 } else { 0.55 };
            fans.push((at, face, arc, depth, super::hud::sq_color(inf.number(s) - 1).with_alpha(k)));
        }
    }
    if let (Some((a, b)), Some(s)) = (view.arrow, inf.selected) {
        let (arc, depth) = super::squad_view::drag_sector(&cfg, &inf, s);
        fans.push((a, (b - a).x.atan2((b - a).y), arc, depth, rgba(255, 216, 51, 0.95)));
    }
    const SEGS: usize = 24;
    for (at, face, arc, depth, col) in fans {
        let pt = |q: Vec2| super::interface::to_screen(cam, gt, Vec3::new(q.x, crate::systems::infantry::ground_y(&map, q) + 0.3, q.y), sc);
        let Some(apex) = pt(at) else { continue };
        // its two sides, its rim at full depth and a fainter one at half
        for (ring, lw, k) in [(depth, 3.0, 1.0), (depth * 0.5, 1.5, 0.5)] {
            let rim: Vec<Option<Vec2>> = (0..=SEGS)
                .map(|i| {
                    let a = face - arc / 2.0 + arc * i as f32 / SEGS as f32;
                    pt(at + Vec2::new(a.sin(), a.cos()) * ring)
                })
                .collect();
            for w in rim.windows(2) {
                if let [Some(x), Some(y)] = w {
                    p.line(x.x, x.y, y.x, y.y, super::paint::alpha(col, k), lw);
                }
            }
            if ring == depth {
                for end in [rim.first(), rim.last()].into_iter().flatten().flatten() {
                    p.line(apex.x, apex.y, end.x, end.y, col, lw);
                }
            }
        }
    }
}

/// A table order's icon (config/orders.toml `icon`), 14 px, centred on (`x`, `y`).
pub fn order_icon(p: &mut Paint, icon: crate::systems::order_table::Icon, x: f32, y: f32, col: Color) {
    use crate::systems::order_table::Icon;
    let lw = 2.0;
    match icon {
        Icon::Arrow => {
            p.line(x - 6.0, y + 5.0, x + 5.0, y - 5.0, col, lw);
            p.triangle(Vec2::new(x + 7.0, y - 7.0), Vec2::new(x + 0.5, y - 5.5), Vec2::new(x + 5.5, y - 0.5), col);
        }
        Icon::Cross => {
            p.circle(x, y, 5.5, None, Some((col, lw)));
            p.line(x - 8.0, y, x + 8.0, y, col, lw);
            p.line(x, y - 8.0, x, y + 8.0, col, lw);
        }
        Icon::House => {
            p.triangle(Vec2::new(x - 7.0, y - 1.0), Vec2::new(x, y - 7.0), Vec2::new(x + 7.0, y - 1.0), col);
            p.rrect(x - 5.0, y - 1.0, 10.0, 7.0, 0.0, None, Some(col));
        }
        Icon::Chevron => {
            for dy in [-3.0, 3.0] {
                p.line(x - 6.0, y + dy + 3.0, x, y + dy - 3.0, col, lw);
                p.line(x, y + dy - 3.0, x + 6.0, y + dy + 3.0, col, lw);
            }
        }
        Icon::Wheel => {
            p.circle(x, y, 6.0, None, Some((col, lw)));
            p.circle(x, y, 2.0, Some(col), None);
        }
        Icon::Square => p.rrect(x - 5.0, y - 5.0, 10.0, 10.0, 1.0, Some(col), None),
        Icon::Fan => {
            p.line(x - 6.0, y + 6.0, x - 1.0, y - 7.0, col, lw);
            p.line(x - 6.0, y + 6.0, x + 7.0, y + 1.0, col, lw);
            p.line(x - 1.0, y - 7.0, x + 7.0, y + 1.0, col, lw);
        }
        Icon::Eye => {
            p.line(x - 7.0, y, x, y - 4.0, col, lw);
            p.line(x, y - 4.0, x + 7.0, y, col, lw);
            p.line(x - 7.0, y, x, y + 4.0, col, lw);
            p.line(x, y + 4.0, x + 7.0, y, col, lw);
            p.circle(x, y, 1.8, Some(col), None);
        }
    }
}

pub fn draw_order_aids(
    cfg: Res<GameConfig>,
    vt: Res<Time<Virtual>>,
    screen: Option<Res<Screen>>,
    inf: Option<Res<Infantry>>,
    map: Option<Res<VoxelMap>>,
    controls: Res<PlayerControls>,
    (radio, view, menu): (Res<RadioHold>, Res<CommandView>, Res<super::ordermenu::OrderMenu>),
    (bl, tanks, cards, lay): (Option<Res<crate::systems::garrison::Buildings>>, Query<&Tank>, Res<super::cards::Cards>, Res<super::ui_layout::UiLayout>),
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut paint: ResMut<Paint>,
) {
    let pal = &lay.pal;
    let (Some(inf), Some(map)) = (inf, map) else { return };
    if !orders_on(&vt) || screen.is_some_and(|s| *s != Screen::Play) || menu.open.is_some() {
        return;
    }
    // a card or a soldier dragged, the box, the mouse over the cards: no order is being aimed
    let on_cards = menu.hold.is_none() && paint.over_ui();
    if cards.drag.is_some() || cards.boxsel.is_some() || cards.rename.is_some() || on_cards {
        return;
    }
    let Some((cam, gt)) = cams.iter().next() else { return };
    let tank = tanks.single().ok().map(|t| t.pos);
    let picked: Vec<usize> = inf.picked().into_iter().filter(|&s| tank.is_some_and(|t| inf.in_radio(s, t, &cfg.infantry))).collect();
    let men = picked.iter().flat_map(|&s| inf.squads[s].soldiers.iter()).filter(|m| m.afoot()).count();
    if men == 0 {
        return;
    }
    let held = menu.hold.map(|(_, p)| p);
    let mouse = if radio.on { radio.mouse } else { controls.mouse };
    let Some(at) = held.or(mouse.map(|m| m.xz())) else { return };
    let p = &mut *paint;
    let sc = p.scale;
    let ground = |q: Vec2, up: f32| super::interface::to_screen(cam, gt, Vec3::new(q.x, crate::systems::infantry::ground_y(&map, q) + up, q.y), sc);
    // the badges by the mouse; with the cursor off the window (the automatic runs), by the point
    let off = p.mouse.x < 0.0 || p.mouse.y < 0.0 || p.mouse.x > p.w || p.mouse.y > p.h;
    let (mx, my) = match ground(at, 0.0) {
        Some(g) if off => (g.x, g.y),
        _ => (p.mouse.x, p.mouse.y),
    };
    // a raider under the point: the order is about him, no cover shows (js `enemyUnderMouse`)
    if threat_from(&inf, at, cfg.command.pick_foe_m).is_some() {
        return;
    }
    // a house under the point: going in
    if let Some(b) = bl.as_deref().and_then(|bl| bl.at(at).map(|b| &bl.list[b])) {
        if held.is_none() {
            let lab = if b.ruined { "Edificio crollato".to_owned() } else { format!("Entra nell'edificio  {}/{}", b.occ.len(), b.cap) };
            if !b.ruined
                && let Some(d) = ground(b.door, PIP_UP_M)
            {
                shield(p, d.x, d.y, 2, 0.95, pal);
            }
            let w = Paint::measure_px(&lab, LABEL_PX) + 16.0;
            let col = if b.ruined { hex("#e05a4a") } else { hex("#7fe35a") };
            p.rrect(mx + 16.0, my - 34.0, w, 26.0, 4.0, Some(rgba(10, 14, 12, 0.92)), Some(col));
            p.text_px(lab, mx + 24.0, my - 21.0, LABEL_PX, if b.ruined { hex("#f0a090") } else { hex("#b9f59a") }, Align::Left);
        }
        return;
    }
    let face = view.arrow.map(|(a, b)| (b - a).x.atan2((b - a).y));
    let order_threat = face.map(|f| Vec2::new(f.sin(), f.cos()));
    let threat = order_threat.or_else(|| threat_from(&inf, at, cfg.aids.threat_point_m));
    let nav = &inf.nav;
    let pc = &cfg.pathing;
    // the cover map round the point, while the order is being given (js iteration 183)
    if held.is_some()
        && let Some(c0) = nav.cell_at(at)
    {
        let r = (cfg.aids.cover_show_m / nav.cell_m).ceil() as i32;
        for dz in -r..=r {
            for dx in -r..=r {
                let c = c0 + IVec2::new(dx, dz);
                let centre = nav.centre(c);
                let d = centre.distance(at);
                if d > cfg.aids.cover_show_m || nav.cell_at(centre).is_none() || !nav.standable(c, pc) {
                    continue;
                }
                let q = nav.cover_at(c, threat, pc);
                if q == 0 {
                    continue;
                }
                let h = nav.cell_m * 0.42;
                let corners = [Vec2::new(-h, -h), Vec2::new(h, -h), Vec2::new(h, h), Vec2::new(-h, h)].map(|o| ground(centre + o, 0.05));
                let [Some(a), Some(b), Some(e), Some(f)] = corners else { continue };
                let col = super::paint::alpha(cover_col(q, pal), 0.3 + 0.4 * (1.0 - d / cfg.aids.cover_show_m));
                p.triangle(a, b, e, col);
                p.triangle(a, e, f, col);
            }
        }
    }
    // the ghosts: where each man will stand on the cover order
    {
        let col = picked.first().and_then(|&s| inf.ours().iter().position(|&o| o == s)).map_or(hex("#8fe36a"), super::hud::sq_color);
        let spots = crate::systems::infantry::order_spots(nav, crate::systems::infantry::OrderKind::Cover, at, order_threat, men, &cfg.infantry, pc);
        for (spot, q) in spots {
            let (Some(a), Some(b), Some(c)) = (ground(spot, 0.15), ground(spot, 1.45), ground(spot, 1.75)) else { continue };
            let tall = (a.y - c.y).max(1.0);
            let ghost = super::paint::alpha(col, 0.5);
            p.line(a.x, a.y, b.x, b.y, ghost, (tall * 0.28).max(3.0));
            p.circle(c.x, c.y, (tall * 0.16).max(2.5), Some(ghost), None);
            if q > 0
                && let Some(d) = ground(spot, PIP_UP_M)
            {
                shield(p, d.x, d.y, q, 0.95, pal);
            }
        }
    }
    // the badge by the mouse: the cover of the point itself (js iteration 183); not over the interface, whose bar of
    // squads it covered (the director's photo, 2026-12-22)
    if held.is_none()
        && !p.over_ui()
        && let Some(c) = nav.cell_at(at)
    {
        let q = nav.cover_at(c, threat, pc);
        let base = match q {
            2 => "Copertura pesante",
            1 => "Copertura leggera",
            _ => "Allo scoperto",
        };
        let lab = if threat.is_some() { base.to_owned() } else { format!("{base} (da qualche lato)") };
        let w = Paint::measure_px(&lab, LABEL_PX) + 36.0;
        p.rrect(mx + 16.0, my - 34.0, w, 26.0, 4.0, Some(rgba(10, 14, 12, 0.92)), Some(cover_col(q, pal)));
        shield(p, mx + 29.0, my - 21.0, q, 1.0, pal);
        let ink = match q {
            2 => hex("#b9f59a"),
            1 => hex("#f7e39a"),
            _ => hex("#ffb0a0"),
        };
        p.text_px(lab, mx + 42.0, my - 21.0, LABEL_PX, ink, Align::Left);
    }
}

/// The labels by the mouse pointer (the cover under it, a house to go into, the plan): the interface's pixel letters,
/// as large as the tooltips' (the legibility test of 2026-12-15 found the old 11-12 px smooth letters too small).
const LABEL_PX: f32 = 14.0;

/// A cover pip stands this far over the ground, metres (js coverPip `hAt + 0.3`).
const PIP_UP_M: f32 = 0.3;

/// Where a man's cover was last seen and when it last crumbled under him.
#[derive(Clone, Copy, Debug, Default)]
pub struct CoverSeen {
    at: Vec2,
    q: u8,
    drop_t: Option<f32>,
}

/// js `drawCoverShields`: while orders are given, a shield by each man of ours with the cover he has, a tick toward
/// the raider it is reckoned against; driving, one for the squad chosen beside its sign (the cover most of its men
/// have at least; the director, 2026-12-17: the other squads wear none). A
/// cover that drops under a man standing still has crumbled: his shield (and his squad's) blinks for `cover_blink_s`.
#[allow(clippy::too_many_arguments)]
pub fn draw_cover_shields(
    cfg: Res<GameConfig>,
    vt: Res<Time<Virtual>>,
    real: Res<Time<Real>>,
    screen: Option<Res<Screen>>,
    inf: Option<Res<Infantry>>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut seen: Local<std::collections::HashMap<(usize, usize), CoverSeen>>,
    mut paint: ResMut<Paint>,
    lay: Res<super::ui_layout::UiLayout>,
    (fig_size, vols, heal): (Option<Res<BigFigures>>, Option<Res<super::unit_marks::Volumes>>, Option<Res<super::unit_marks::Healing>>),
) {
    let Some(inf) = inf else { return };
    if !cfg.aids.cover_shields || screen.is_some_and(|s| *s != Screen::Play) {
        return;
    }
    let Some((cam, gt)) = cams.iter().next() else { return };
    let now = real.elapsed_secs();
    let blink_on = |drop_t: Option<f32>| drop_t.is_some_and(|t| now - t < cfg.aids.cover_blink_s);
    // each man's cover, and whether it crumbled under him
    for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player) {
        for (i, m) in q.soldiers.iter().enumerate() {
            let e = seen.entry((s, i)).or_default();
            if m.alive() && m.pos.distance(e.at) < STILL_M && m.cover < e.q {
                e.drop_t = Some(now);
            }
            (e.at, e.q) = (m.pos, m.cover);
        }
    }
    let p = &mut *paint;
    let sc = p.scale;
    let mk = super::unit_marks::Marker::new(cam, gt, sc, &cfg, vols.as_deref(), fig_size.as_deref(), lay.l.marks.gap);
    let shown = |m: &crate::systems::infantry::Soldier| m.alive() && m.afoot() && m.held.is_none();
    let cmd = orders_on(&vt);
    for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player && !q.ward) {
        let men: Vec<(usize, &crate::systems::infantry::Soldier)> = q.soldiers.iter().enumerate().filter(|(_, m)| shown(m)).collect();
        if men.is_empty() {
            continue;
        }
        if cmd {
            for (i, m) in men {
                // its slot in his row over his figure as drawn, right of his type's icon and his states (the row:
                // hud.rs `draw_world_marks`, unit_marks.rs `man_row`)
                let mc = &lay.l.marks;
                let row = super::unit_marks::man_row(m, cfg.ai.morale.shaken, heal.as_deref().is_some_and(|h| h.on(s, i, real.elapsed_secs())), true, mc.row_max);
                let Some(k) = row.iter().position(|s| *s == super::unit_marks::Status::Cover) else { continue };
                let Some(slot) = mk.man(s, i, m).map(|f| f.row(mk.gap, mc.icon_gap, &vec![mc.icon; row.len()])[k]) else { continue };
                let drop = seen.get(&(s, i)).and_then(|e| e.drop_t);
                let th = threat_from(&inf, m.pos, cfg.aids.threat_man_m);
                cover_shield(p, (cam, gt, sc), (slot.center().x, slot.center().y), m.cover, th.map(|d| (m.pos, m.y, d)), (blink_on(drop), now), &lay.pal);
            }
            continue;
        }
        // in play only the squad chosen wears its shield (the director, 2026-12-17: fewer signs in a fight), left of its
        // sign over the field
        if inf.selected != Some(s) {
            continue;
        }
        let mut qs: Vec<u8> = men.iter().map(|(_, m)| m.cover).collect();
        qs.sort_unstable();
        let mid = qs[(qs.len() - 1) / 2];
        let n = men.len() as f32;
        let c = men.iter().map(|(_, m)| m.pos).sum::<Vec2>() / n;
        let top = men.iter().map(|(_, m)| m.y).fold(f32::MIN, f32::max);
        let sg = &lay.l.sign;
        let Some(r) = super::hud::sign_man(q).and_then(|(i, m)| mk.man(s, i, m)).map(|f| super::hud::sign_box(f.head(mk.gap), sg, true)) else { continue };
        let at = Vec2::new(r.min.x - sg.gap - sg.step - 3.0 - SHIELD_HALF, r.center().y);
        let drop = men.iter().filter_map(|(i, _)| seen.get(&(s, *i)).and_then(|e| e.drop_t)).fold(None, |a: Option<f32>, t| Some(a.map_or(t, |a| a.max(t))));
        let th = threat_from(&inf, c, cfg.aids.threat_man_m);
        cover_shield(p, (cam, gt, sc), (at.x, at.y), mid, th.map(|d| (c, top, d)), (blink_on(drop), now), &lay.pal);
    }
}

/// A man standing still moves less than this, metres, between two looks (js `covX`, 0.3).
const STILL_M: f32 = 0.3;

/// js `coverShield`: the director's shield of cover `q` at `xy` with its bar toward the threat (from the world point and
/// its direction: the director, 2026-12-17, "la barretta di direzione dei nemici"), the shield's colour edged in
/// black, at least `line_px` wide; blinking with a red ring when its cover crumbled.
#[allow(clippy::too_many_arguments)]
fn cover_shield(p: &mut Paint, view: (&Camera, &GlobalTransform, f32), xy: (f32, f32), q: u8, th: Option<(Vec2, f32, Vec2)>, (blink, now): (bool, f32), pal: &super::ui_layout::Pal) {
    let (cam, gt, sc) = view;
    let (x, y) = (xy.0.round(), xy.1.round());
    let a: f32 = if blink && (now * 6.0).floor() as i32 % 2 == 1 { 0.25 } else { 1.0 };
    // see-through over another mark (a man's symbol, another shield): the director's rule R21
    let rect = Rect::new(x - SHIELD_HALF, y - SHIELD_HALF, x + SHIELD_HALF, y + SHIELD_HALF);
    let over = p.marks.iter().chain(&p.marks_was).chain(&p.shields).any(|m| !m.intersect(rect).is_empty());
    p.shields.push(rect);
    let a = if over { a.min(0.35) } else { a };
    if let Some((w, wy, d)) = th
        && let (Some(s0), Some(s1)) = (
            super::interface::to_screen(cam, gt, Vec3::new(w.x, wy + 1.0, w.y), sc),
            super::interface::to_screen(cam, gt, Vec3::new(w.x + d.x * 3.0, wy + 1.0, w.y + d.y * 3.0), sc),
        )
    {
        let u = (s1 - s0).normalize_or_zero();
        let c = Vec2::new(x, y);
        let lw = p.min_lw;
        let (from, to) = (c + u * (SHIELD_HALF + 2.0), c + u * (SHIELD_HALF + 2.0 + BAR_LEN));
        let (f0, t0) = (from - u * 2.0, to + u * 2.0);
        p.line(f0.x, f0.y, t0.x, t0.y, super::paint::alpha(pal.bg, a), lw + 4.0);
        p.line(from.x, from.y, to.x, to.y, super::paint::alpha(cover_col(q, pal), a), lw);
    }
    shield(p, x, y, q, a, pal);
    if blink {
        p.circle(x, y, 14.0 + 4.0 * ((now * 3.0) % 1.0), None, Some((pal.bad, 2.5)));
    }
}

/// The bar toward the threat is this long past its gap off the shield, canvas pixels.
const BAR_LEN: f32 = 8.0;

/// js `fewEyes`: at most four eyes, none within 2 m and 1 m of height of another, the highest first.
pub fn few_eyes(mut es: Vec<Vec3>) -> Vec<Vec3> {
    es.sort_by(|a, b| b.y.total_cmp(&a.y));
    let mut out: Vec<Vec3> = Vec::new();
    for e in es {
        if out.len() >= MAX_EYES {
            break;
        }
        if !out.iter().any(|o| o.xz().distance(e.xz()) < EYE_APART_M && (o.y - e.y).abs() < EYE_APART_Y) {
            out.push(e);
        }
    }
    out
}

/// See [`few_eyes`].
const MAX_EYES: usize = 4;
/// See [`few_eyes`].
const EYE_APART_M: f32 = 2.0;
/// See [`few_eyes`].
const EYE_APART_Y: f32 = 1.0;
/// A painted square lies this far over its ground, metres; a step up of more than this over the last is a wall's face.
const SIGHT_LIFT_M: f32 = 0.06;
/// See [`SIGHT_LIFT_M`].
const WALL_STEP_M: f32 = 0.6;
/// A wall's painted face stops this far over the eye, metres (the JS painted it to the wall's top).
const WALL_OVER_EYE_M: f32 = 1.5;
/// js sightGeom: the ground counts as seen up to this much under the line of sight, metres.
const SEEN_SLACK_M: f32 = 0.2;

/// js `sightGeom`: what `eyes` see along `face`, `arc` wide, `reach` long, over the grid's tops (`top` the height of a
/// cell's surface, `None` off the map): the squares seen, each with its distance from the nearest eye that sees it,
/// and the faces of the walls turned to an eye (where, its bottom and top, the ray's bearing, its half width, the
/// distance).
#[allow(clippy::type_complexity)]
pub fn sight_cells(eyes: &[Vec3], face: f32, arc: f32, reach: f32, cell: f32, step: f32, rays: usize, top: impl Fn(Vec2) -> Option<f32>) -> (Vec<(IVec2, f32, f32)>, Vec<(Vec2, f32, f32, f32, f32, f32)>) {
    let mut grid: std::collections::HashMap<IVec2, (f32, f32)> = std::collections::HashMap::new();
    let mut walls = Vec::new();
    for e in eyes {
        let n = rays.min(((arc * reach / cell).ceil() as usize).max(8));
        for i in 0..n {
            let a = face - arc / 2.0 + arc * i as f32 / (n - 1) as f32;
            let dir = Vec2::new(a.sin(), a.cos());
            let wd = (reach * arc / n as f32).max(cell) * 0.5;
            let Some(mut hp) = top(e.xz()) else { continue };
            let mut slope = f32::NEG_INFINITY;
            let mut r = step;
            while r <= reach {
                let p = e.xz() + dir * r;
                let Some(h) = top(p) else { break };
                let line = e.y + slope * r;
                if h > hp + WALL_STEP_M && h > line {
                    // a tall wall is painted only a little over the eye: the port's houses rise far higher than the JS's
                    walls.push((p - dir * step * 0.5, hp.max(line), h.min(e.y + WALL_OVER_EYE_M), a, wd, r));
                }
                if (h + SEEN_SLACK_M - e.y) / r >= slope {
                    let c = (p / cell).floor().as_ivec2();
                    let o = grid.entry(c).or_insert((r, h));
                    if r < o.0 {
                        *o = (r, h);
                    }
                }
                slope = slope.max((h - e.y) / r);
                hp = h;
                r += step;
            }
        }
    }
    (grid.into_iter().map(|(c, (r, h))| (c, h, r)).collect(), walls)
}

/// A painted sight on the world: its mesh, what it was worked out from and when.
pub struct SightPaint {
    entity: Entity,
    mesh: Handle<Mesh>,
    key: String,
    t: f32,
}

/// js `drawSectors`, `drawDragSight`: while orders are given, each picked squad's sector painted from its men's eyes;
/// while a bearing is dragged, the sight from the spots the men will take. Worked out again when the eyes, the bearing
/// or the reach change (at most every `sight_redraw_s`) and each second (the world breaks).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn paint_sights(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    vt: Res<Time<Virtual>>,
    real: Res<Time<Real>>,
    inf: Res<Infantry>,
    map: Option<Res<VoxelMap>>,
    (view, menu, tanks): (Res<CommandView>, Res<super::ordermenu::OrderMenu>, Query<&Tank>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut vis: Query<&mut Visibility>,
    (mut made, mut mat): (Local<std::collections::HashMap<String, SightPaint>>, Local<Option<Handle<StandardMaterial>>>),
    ramps: Option<Res<super::ramps::RampField>>,
) {
    let flat = super::ramps::RampField::default();
    let ramps = ramps.as_deref().unwrap_or(&flat);
    let Some(map) = map else { return };
    let a = &cfg.aids;
    let nav = &inf.nav;
    let mat = mat
        .get_or_insert_with(|| {
            mats.add(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                double_sided: true,
                cull_mode: None,
                fog_enabled: false,
                depth_bias: SIGHT_DEPTH_BIAS,
                ..default()
            })
        })
        .clone();
    let top = |p: Vec2| nav.cell_at(p).map(|c| nav.top_at(c));
    let colour = |s: usize| super::hud::sq_color(inf.number(s) - 1).to_linear();
    // a squad's reach: its longest weapon within sight, a sniper as far as his rifle (js `squadReach`)
    let reach = |ss: &[usize]| {
        let r = ss
            .iter()
            .flat_map(|&s| inf.squads[s].soldiers.iter())
            .filter(|m| m.alive() && !m.inside())
            .filter_map(|m| cfg.role.get(m.role))
            .map(|d| if d.id == "sniper" { d.range_m } else { d.range_m.min(a.sight_range_m) })
            .fold(0.0, f32::max);
        if r > 0.0 { r } else { a.sight_range_m }
    };
    let mut want: Vec<(String, Vec<Vec3>, f32, f32, f32, LinearRgba)> = Vec::new();
    let tank = tanks.single().ok().map(|t| t.pos);
    let picked: Vec<usize> = inf.picked().into_iter().filter(|&s| tank.is_some_and(|t| inf.in_radio(s, t, &cfg.infantry))).collect();
    let dragging = view.arrow.is_some() && menu.hold.is_some();
    if orders_on(&vt) && menu.open.is_none() {
        if let (Some((p0, p1)), true) = (view.arrow, dragging) {
            // the drag: from the spots the men will take (js `gestEyes` on open ground)
            let face = (p1 - p0).x.atan2((p1 - p0).y);
            let men = picked.iter().flat_map(|&s| inf.squads[s].soldiers.iter()).filter(|m| m.afoot()).count();
            let spots = crate::systems::infantry::order_spots(nav, crate::systems::infantry::OrderKind::Cover, p0, Some(Vec2::new(face.sin(), face.cos())), men, &cfg.infantry, &cfg.pathing);
            let mut eyes: Vec<Vec3> = spots.iter().filter_map(|(q, _)| top(*q).map(|h| Vec3::new(q.x, h + a.eye_h_m, q.y))).collect();
            if eyes.is_empty()
                && let Some(h) = top(p0)
            {
                eyes.push(Vec3::new(p0.x, h + a.eye_h_m, p0.y));
            }
            let arc = picked.iter().map(|&s| sector_arc(&cfg, &inf, s)).fold(0.0, f32::max);
            if let Some(&s0) = picked.first() {
                want.push(("drag".into(), few_eyes(eyes), face, arc, reach(&picked), colour(s0)));
            }
        } else if !dragging {
            for &s in &picked {
                let q = &inf.squads[s];
                let Some(w) = q.sector else { continue };
                // where the men look from: each where he stands near the apex, at his floor in a house (js `sectorEyes`)
                let mut eyes: Vec<Vec3> = q
                    .soldiers
                    .iter()
                    .filter(|m| m.alive() && !m.inside() && m.riding().is_none())
                    .filter(|m| m.held.is_some() || m.pos.distance(w.at) < a.eye_near_m)
                    .map(|m| Vec3::new(m.pos.x, m.y + a.eye_h_m, m.pos.y))
                    .collect();
                if eyes.is_empty()
                    && let Some(h) = top(w.at)
                {
                    eyes.push(Vec3::new(w.at.x, h + a.eye_h_m, w.at.y));
                }
                want.push((format!("sq{s}"), few_eyes(eyes), w.face, w.arc, reach(&[s]), colour(s)));
            }
        }
    }
    let now = real.elapsed_secs();
    for (_, sp) in made.iter() {
        if let Ok(mut v) = vis.get_mut(sp.entity)
            && !want.iter().any(|w| made.get(&w.0).is_some_and(|m| m.entity == sp.entity))
        {
            *v = Visibility::Hidden;
        }
    }
    for (id, eyes, face, arc, r, col) in want {
        if eyes.is_empty() {
            continue;
        }
        let key = format!(
            "{}|{face:.3}|{arc:.2}|{r:.0}|{}",
            eyes.iter().map(|e| format!("{:.1},{:.1},{:.1}", e.x, e.z, e.y)).collect::<Vec<_>>().join(";"),
            now.floor()
        );
        let sp = made.entry(id).or_insert_with(|| {
            let mesh = meshes.add(Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default()));
            let entity = commands
                .spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster, NotShadowReceiver, NoFrustumCulling))
                .id();
            SightPaint { entity, mesh, key: String::new(), t: f32::NEG_INFINITY }
        });
        if let Ok(mut v) = vis.get_mut(sp.entity) {
            *v = Visibility::Inherited;
        }
        if sp.key == key || now - sp.t < a.sight_redraw_s {
            continue;
        }
        sp.key = key;
        sp.t = now;
        let cell = nav.cell_m;
        let (cells, walls) = sight_cells(&eyes, face, arc, r, cell, a.sight_step_m, a.sight_rays, top);
        let alpha = |d: f32| a.sight_alpha * (1.0 - 0.65 * (d / r).min(1.0));
        let (mut pos, mut cols): (Vec<[f32; 3]>, Vec<[f32; 4]>) = (Vec::new(), Vec::new());
        let mut quad = |v: [Vec3; 4], al: f32| {
            for k in [0, 1, 2, 0, 2, 3] {
                pos.push(v[k].to_array());
                cols.push([col.red, col.green, col.blue, al]);
            }
        };
        // the squares on the drawn ground: on the slope where it ramps (super::ramps)
        for (c, h, d) in cells {
            let al = alpha(d);
            ramps.cell_quads(c.x as f32 * cell, c.y as f32 * cell, cell, h, SIGHT_LIFT_M, |v| quad(v, al));
        }
        for (p, lo, hi, ang, wd, d) in walls {
            if ramps.step_drawn_as_slope(lo, hi, p) {
                continue;
            }
            let t = Vec2::new(ang.cos(), -ang.sin()) * wd;
            quad([Vec3::new(p.x - t.x, lo, p.y - t.y), Vec3::new(p.x + t.x, lo, p.y + t.y), Vec3::new(p.x + t.x, hi, p.y + t.y), Vec3::new(p.x - t.x, hi, p.y - t.y)], (alpha(d) * 1.2).min(1.0));
        }
        if let Some(mut m) = meshes.get_mut(&sp.mesh) {
            m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, cols);
        }
    }
    let _ = &map;
}

/// The painted sight drawn a little over the ground it lies on (js polygonOffset -2, -4).
const SIGHT_DEPTH_BIAS: f32 = 4.0;

/// A squad's sector width, radians: its narrowest role's in the orders' table (design/orders.md section 4; js
/// `sectorArc` had the sniper's narrower).
fn sector_arc(cfg: &GameConfig, inf: &Infantry, s: usize) -> f32 {
    let t = &cfg.infantry.orders;
    let roles = inf.squads[s].soldiers.iter().filter(|m| m.alive()).filter_map(|m| cfg.role.get(m.role)).map(|d| d.id.as_str());
    t.sector_for(t.row("move_watch"), roles).0
}
