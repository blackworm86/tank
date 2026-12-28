//! The tank's heavy weapons (porting, "armi pesanti"): the four main weapons that are not a gun with counted rounds,
//! each fired its own way. The JS at commit 35266ce: js/systems/heavyweapons.js (`updateHeavy`, `fireRail`,
//! `unitAtPoint`, `revealTank`, `beamFx`, `heavyHudLine`, `heavyAimR`), js/loadout.js `weaponStats` and
//! js/systems/vehicle.js `tankStats`. The numbers come from `data/` (ADR-0002): `weapon.<id>` and
//! `rules/tank_weapons.toml` (`rail_*`, `laser_*`, `how_*`, `salvo_*`).
//!
//! H1, the railgun: it charges while the left button is held (slower on the move below level 3 of the Arma
//! principale), holds a full charge `rail_hold` seconds before the capacitors overheat and the charge is lost, and on
//! release (at least `rail_min` of a charge) it bores a straight line from the muzzle toward the aim point, as far as
//! the charge throws it. Every unit on the line takes the full hit (any armour), every metre of solid it crosses and
//! every vehicle spends its bite, and it leaves a tunnel through what it crosses. The flash alerts the raiders round
//! the tank.
//!
//! H2, the laser: a beam along the gun line (two side by side at level 3) while the left button is held, stopped by
//! the first unit or solid cell. It heats while it fires and locks when hot until it cools to `laser_unlock`; a unit
//! takes `laser_dps` times a factor that grows while the beam stays on it, a vehicle's plates against `laser_pen`
//! times the same factor; a cell held under it for `laser_cut` seconds is cut; it lights fires where it touches, and a
//! ground fire on its line lets only `laser_smoke` of it through.
//!
//! H3, the howitzer: a shell dropped on the aim point from a high arc of `how_flight` seconds, within `how_scatter`,
//! only standing still, never nearer than its least distance nor past its range, and only on a point the tank or a
//! friend in radio reach sees now (the fog). After a shot the hull stays in battery `how_lock` seconds. The crew says
//! why it cannot fire.
//!
//! H4, the rocket salvo: with Shift held each left click lays a mark (a right click takes the last back); letting
//! Shift go ripples one rocket at each, `salvo_ripple` apart, on a high arc, each within `salvo_scatter` (at level 3 a
//! mark on a raider's vehicle makes a guided rocket that steers to it). An empty pod reloads whole, standing still.
//! The launch alerts the raiders round the tank; the back-blast hurts our men behind only with friendly fire on.
//!
//! H5, the flamethrower (js/systems/tank.js `fireFlame`): while the left button is held a stream of burning liquid
//! along the turret, as far as `range_m` or the first solid; whoever stands in its cone of `flamer_cone` degrees burns,
//! ours too, and the men in it are suppressed; vehicles in it take fire on their plates; where the stream ends it lights
//! a fire every `flamer_ignite` seconds. It burns `flamer_fuel` seconds of fuel, which comes back at `flamer_regen` a
//! second once it has rested `flamer_wait`.
//!
//! F (production/piano-armi.md), the mortar and the mine layer: the mortar lobs its round on a very high arc onto
//! a point seen, never nearer than its least distance, on the move too; the mine layer lobs a canister that lays
//! `mines_n` mines of ours round where it lands, in a field whose radius grows with the level. The howitzer, the
//! mortar and the mine layer spend the racks' Colpi ([`spend_colpo`]); the howitzer at level 3 fires where nobody sees.
//!
//! G, the missiles: the wire-guided one flies where the mouse points, as long as it flies (one at a time, its wire
//! drawn back to the tank); the seeker locks on the vehicle the left button is held on for its lock time, then flies
//! to it, climbing over what stands in its way. Both cruise low over the ground, powered (no fall), and strike with a
//! shaped charge; they carry their own missiles, refilled each stage.
//!
//! The gun's own systems are untouched but for one rule: [`take_trigger`] runs before them and gives the left button
//! to the heavy weapon mounted, and the gun's step then leaves the button alone (systems/mod.rs); [`fire_heavy`] runs
//! after them with the gun's aim point. A hit on a vehicle or an
//! obstacle goes through [`crate::systems::hittable`] as a [`Burst`] with its own numbers ([`OwnHit`]); a raider takes
//! it as a blast on his own body (`Battle::blast`).

use bevy::prelude::*;

use crate::presentation::sound::{Sfx, SfxKind};

use super::{
    PlayerControls, PlaySet,
    ai::NoiseKind,
    armour::DType,
    combat::Battle,
    debris::Debris,
    fx::Fx,
    gunnery::{Gun, Sight},
    hittable::{Burst, Hulls, Mark, OwnHit},
    infantry::{Infantry, Side},
    loadout::{Catalog, Loadout},
    mission::{Mission, Outcome},
    tank::Tank,
};
use crate::{
    config::GameConfig,
    content::data::Content,
    world::{
        VoxelMap,
        damage::{he_sphere, strength},
    },
};

/// The weapon kinds this file fires (js `HEAVY_KINDS`).
pub const HEAVY_KINDS: [&str; 11] = ["rail", "laser", "howitzer", "salvo", "flame", "mortar", "mines", "wire", "seeker", "arc", "gas"];
/// The heavy kinds ported so far: the others still cannot be mounted.
pub const PORTED: [&str; 11] = ["rail", "laser", "howitzer", "salvo", "flame", "mortar", "mines", "wire", "seeker", "arc", "gas"];
/// js `fireFlame`: the stream leaves the hull this high (m) and is followed from 2 m in steps of 0.5 m, falling to
/// `FLAME_DROP` m over the hull's ground where it comes down.
const FLAME_Y_M: f32 = 1.6;
/// See [`FLAME_Y_M`].
const FLAME_FROM_M: f32 = 2.0;
/// See [`FLAME_Y_M`].
const FLAME_STEP_M: f32 = 0.5;
/// See [`FLAME_Y_M`].
const FLAME_DROP: f32 = 0.4;
/// js `fireFlame`: the fire lit where the stream ends, its radius (m).
const FLAME_IGNITE_R: f32 = 1.6;
/// js `hullStill`: the hull is (nearly) standing still under this speed, m/s.
const STILL_M_S: f32 = 0.3;
/// js `fireRail`: the line is followed in steps of this many metres, from the first metre.
const RAIL_STEP_M: f32 = 0.5;
/// js `fireRail`: a tunnel is bored at most every this many metres of solid.
const RAIL_BORE_GAP_M: f32 = 0.9;
/// The speed the burst on a vehicle is given (its direction is what counts: the face it meets).
const RAIL_SPEED: f32 = 600.0;
/// A man's chest over his feet, where a blow on him is dealt.
const MAN_CHEST_M: f32 = 0.9;
/// js `unitAtPoint`: a vehicle's body from 0.3 m under its ground to 3 m over it.
const VEH_FOOT_M: f32 = 0.3;
/// See [`VEH_FOOT_M`].
const VEH_TOP_M: f32 = 3.0;
/// The blast that carries the hit to a man: small enough to touch him alone.
const MAN_HIT_R: f32 = 0.35;
/// js `fireRail`: the rod's colours and look (iteration 110): electric blue, fading over a second.
const RAIL_COL: [f32; 3] = [0.55, 0.85, 1.0];
/// See [`RAIL_COL`]: the glow, the halo and the core, the rod's width factor, its life.
const RAIL_ROD: Rod = Rod { w: 1.0, gc: 0x2a8cff, hc: 0x4fb8ff, cc: 0xf4fbff, rw: 1.35 };
/// The railgun's charge on its rails (sheet m46): arcs jumping between the two rails (the model's two muzzles; without
/// them this far either side of the barrel's line, metres), from the turret out to the muzzle; up to this many a step at a full charge, living
/// this long, seconds; a blue glow at the muzzle this big at a full charge.
const RAIL_CHARGE_GAP_M: f32 = 0.16;
/// See [`RAIL_CHARGE_GAP_M`].
const RAIL_CHARGE_ARCS: f32 = 5.0;
/// See [`RAIL_CHARGE_GAP_M`].
const RAIL_CHARGE_LIFE: f32 = 0.12;
/// See [`RAIL_CHARGE_GAP_M`].
const RAIL_CHARGE_GLOW: f32 = 0.9;
/// See [`RAIL_CHARGE_GAP_M`]: how far an arc bows out of the rails' plane, metres.
const RAIL_CHARGE_BOW_M: f32 = 0.5;
/// The small arcs' rod (the charge's on the rails, the stun's on a vehicle): thin, with a blue glow, to be seen at the
/// game's distance where a line of one pixel is lost.
const SPARK_ROD: Rod = Rod { w: 0.7, gc: 0x2a8cff, hc: 0x4fb8ff, cc: 0xeef8ff, rw: 0.4 };
/// The holes it bores glow blue a while (life, size, colour), and white smoke hangs along its line, a puff every
/// this many metres (life, size, rise, colour).
const RAIL_HOLE: (f32, f32, u32) = (1.4, 1.1, 0x5a_c0ff);
/// See [`RAIL_HOLE`].
const RAIL_SMOKE_EVERY_M: f32 = 2.5;
/// See [`RAIL_HOLE`].
const RAIL_SMOKE: (f32, f32, f32, u32) = (1.8, 0.45, 0.8, 0xe6_ecf0);
/// See [`RAIL_COL`].
const RAIL_LIFE: f32 = 1.0;
/// js `fireRail`: the crackling arcs along the rod: at most 14 stretches, one every 4 m, three jagged pieces each,
/// thrown 0.9 m about, living 0.18-0.38 s, starting up to 0.4 s late.
const ARC_MAX: usize = 14;
/// See [`ARC_MAX`].
const ARC_EVERY_M: f32 = 4.0;
/// See [`ARC_MAX`].
const ARC_JAG_M: f32 = 0.9;
/// See [`ARC_MAX`].
const ARC_COL: [f32; 3] = [0.55, 0.8, 1.0];
/// The electric arc's bolt (production/piano-armi.md H): a white-blue core and its jagged arms, a stretch every 1.5 m
/// thrown 0.6 m about, living 0.35 s; the flash at each target.
const BOLT_COL: [f32; 3] = [0.8, 0.92, 1.0];
/// See [`BOLT_COL`].
const BOLT_EVERY_M: f32 = 1.5;
/// See [`BOLT_COL`].
const BOLT_JAG_M: f32 = 0.6;
/// See [`BOLT_COL`].
const BOLT_LIFE: f32 = 0.35;
/// See [`BOLT_COL`].
const BOLT_FLASH: (f32, f32) = (0.2, 1.1);
/// The arc's look (sheet m52): forks off each bolt, this many at most, this long, metres; the flash at the muzzle
/// (life, size); a man it strikes glows (life, size, colour); a vehicle it stuns crackles with small arcs over its
/// body while stunned, this many a step at most.
const BOLT_FORKS: usize = 3;
/// See [`BOLT_FORKS`].
const BOLT_FORK_M: f32 = 1.6;
/// See [`BOLT_FORKS`].
const BOLT_MUZZLE: (f32, f32) = (0.12, 1.3);
/// See [`BOLT_FORKS`].
const BOLT_MAN_GLOW: (f32, f32, u32) = (0.45, 1.0, 0xbf_e4ff);
/// See [`BOLT_FORKS`].
const STUN_ARCS: f32 = 1.6;
/// The gas cannon's bursts: smoke grey as the systems' curtain, gas the sheet's glowing green; the flash's life and
/// size, and its sparks.
const SMOKE_COL: u32 = 0xcf_c8bd;
/// See [`SMOKE_COL`].
const GAS_COL: u32 = 0xa8_ff4a;
/// See [`SMOKE_COL`].
const GAS_FLASH: (f32, f32) = (0.25, 2.4);
/// See [`SMOKE_COL`].
const GAS_SPARKS: usize = 10;
/// js `fireRail`: the flashes at the muzzle and at the end (life, size, colour).
const RAIL_FLASH: [(f32, f32); 2] = [(0.18, 1.6), (0.22, 1.2)];
/// See [`RAIL_FLASH`].
const RAIL_FLASH_COL: u32 = 0x8f_d8ff;

/// js `laserBeam`: the beam is followed from 0.6 m in steps of 0.4 m.
const LASER_FROM_M: f32 = 0.6;
/// See [`LASER_FROM_M`].
const LASER_STEP_M: f32 = 0.4;
/// js `laserBeam`: the same target if the beam was on it within this many seconds.
const LASER_SAME_S: f32 = 0.2;
/// js `fireLaser`: two beams share the damage, 0.6 each.
const LASER_TWIN_SHARE: f32 = 0.6;
/// js `laserBeam`: a beam drawn for 0.07 s each step, red-orange, dull red through smoke; its rod's colours.
const LASER_LIFE: f32 = 0.07;
/// See [`LASER_LIFE`].
const LASER_COL: [f32; 3] = [1.0, 0.12, 0.04];
/// See [`LASER_LIFE`].
const LASER_DIM_COL: [f32; 3] = [0.6, 0.12, 0.06];
/// See [`LASER_LIFE`].
const LASER_ROD: Rod = Rod { w: 1.0, gc: 0xff1a08, hc: 0xff3018, cc: 0xfff4ec, rw: 1.0 };
/// The laser's radiator (sheet m45, node `FX.heat`; without it, this far behind the turret's middle and this high
/// over the muzzle, metres): it glows from this heat up, 0-1, and smokes when locked.
const LASER_HEAT_BACK_M: f32 = 1.1;
/// See [`LASER_HEAT_BACK_M`].
const LASER_HEAT_UP_M: f32 = 0.25;
/// See [`LASER_HEAT_BACK_M`].
const LASER_GLOW_FROM: f32 = 0.45;
/// The radiator's glow: its flash's life, size at full heat and colour; its smoke's chance a step while locked
/// (and a tenth of it while only hot), life, size, rise and colour.
const LASER_GLOW: (f32, f32, u32) = (0.08, 0.7, 0xff_4a1a);
/// See [`LASER_GLOW`].
const LASER_VENT: (f32, f32, f32, f32, u32) = (0.55, 1.4, 0.45, 2.2, 0x5a_5450);
/// js `laserBeam`: a cut is a blast of 0.6 m, fire, 40 damage, 0.35 m into the cell.
const LASER_CUT_R: f32 = 0.6;
/// See [`LASER_CUT_R`].
const LASER_CUT_DMG: f32 = 133.3;
/// See [`LASER_CUT_R`].
const LASER_CUT_IN: f32 = 0.35;
/// js `laserBeam`: the fires it lights are 0.9 m round; a ground fire 1.2 m from its line dims it.
const LASER_IGNITE_R: f32 = 0.9;
/// See [`LASER_IGNITE_R`].
const LASER_FIRE_NEAR: f32 = 1.2;
/// js `laserBeam`: the flash where it touches (seven steps in ten): life, size on a unit and on a wall, colour.
const LASER_FLASH: (f32, f32, f32, u32) = (0.1, 0.75, 0.5, 0xff7040);

/// js `fireHowitzer`: the muzzle's flash; js `updateHeavy`: the crew says why it cannot fire at most every 2 s.
const HOW_MUZZLE: f32 = 2.4;
/// See [`HOW_MUZZLE`].
const HOW_SAY_S: f32 = 2.0;
/// js `fireHowitzer`: the shell's crater is its blast times 1.1 on the ground.
const HOW_GROUND_K: f32 = 1.1;
/// A heavy round: steps of at most this many metres; it lives its flight plus this many seconds.
const ROUND_STEP_M: f32 = 0.5;
/// See [`ROUND_STEP_M`].
const ROUND_EXTRA_S: f32 = 3.0;
/// A heavy round's trail: a puff about every this many metres of its flight (js projTrail runs each frame).
const TRAIL_STEP_M: f32 = 1.5;

/// js `fireSalvoRocket`: the launch's flash, its smoke 2 m behind the pod, the back-blast's half-angle (radians).
const SALVO_MUZZLE: f32 = 0.9;
/// See [`SALVO_MUZZLE`].
const SALVO_SMOKE_BACK_M: f32 = 2.0;
/// See [`SALVO_MUZZLE`].
const SALVO_BACK_ANG: f32 = 0.9;
/// js `fireSalvoRocket`: a rocket's strength on walls.
const SALVO_BLD: f32 = 1.2;
/// The seeker locks on a body whose middle is within its radius and this many metres of the mouse.
const SEEK_GRACE_M: f32 = 1.5;
/// A wire's colour and how long each frame's stretch of it stays drawn.
const WIRE_COL: [f32; 3] = [0.85, 0.85, 0.78];
/// See `WIRE_COL`.
const WIRE_LIFE: f32 = 0.05;
/// The wire-guided missile's wire (sheet m48): a point laid every this many metres of its flight; each point sinks to
/// the ground over this many seconds, the wire waving this far sideways, metres; once the missile is gone the wire
/// stays on the ground this many seconds, fading.
const WIRE_STEP_M: f32 = 1.2;
/// See [`WIRE_STEP_M`].
const WIRE_SAG_S: f32 = 1.6;
/// See [`WIRE_STEP_M`].
const WIRE_WAVE_M: f32 = 0.14;
/// See [`WIRE_STEP_M`].
const WIRE_STAY_S: f32 = 6.0;
/// A guided missile's motor (sheets m48-m49): its glow each step (life, size, colour), behind its nose this far,
/// metres.
const MOTOR_GLOW: (f32, f32, u32) = (0.05, 0.45, 0xff_c060);
/// See [`MOTOR_GLOW`].
const MOTOR_BACK_M: f32 = 0.8;
/// The launch's white back puff (from node `FX.exhaust`, or without it from half this far behind the muzzle, and
/// spread back over this far, metres): this many puffs, their life, size, rise and colour.
const EXHAUST_BACK_M: f32 = 2.2;
/// See [`EXHAUST_BACK_M`].
const EXHAUST_PUFFS: usize = 4;
/// See [`EXHAUST_BACK_M`].
const EXHAUST: (f32, f32, f32, u32) = (1.6, 1.0, 1.2, 0xf0_eee8);

/// The heavy weapons' numbers (`rules/tank_weapons.toml`).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct HeavyCfg {
    /// Seconds to a full charge standing still; times this on the move; the least charge a release fires; seconds a
    /// full charge is held before it is lost.
    pub rail_charge: f32,
    /// See `rail_charge`.
    pub rail_charge_move: f32,
    /// See `rail_charge`.
    pub rail_min: f32,
    /// See `rail_charge`.
    pub rail_hold: f32,
    /// Metres of solid a full charge bores through; what a vehicle costs of it; the tunnel's radius, metres.
    pub rail_pierce: f32,
    /// See `rail_pierce`.
    pub rail_veh_cost: f32,
    /// See `rail_pierce`.
    pub rail_bore: f32,
    /// Raiders this near are alerted by the flash, metres.
    pub rail_reveal: f32,
    /// Arma principale level 1: charge time times this; level 2: solid bored times this.
    pub rail_l1: f32,
    /// See `rail_l1`.
    pub rail_l2: f32,
    /// The sheet's railgun (production/piano-armi.md H): damage and penetration of the least charge, and the share a
    /// hit keeps past each obstacle.
    pub rail_dmg_from: f32,
    /// See `rail_dmg_from`.
    pub rail_pen_from: f32,
    /// See `rail_dmg_from`.
    pub rail_keep: f32,
    /// The electric arc (production/piano-armi.md H): how far from the mouse its first target may stand, metres, and
    /// the seconds a vehicle it strikes stands stunned.
    pub arc_pick_m: f32,
    /// See `arc_pick_m`.
    pub arc_stun_s: f32,
    /// The gas cannon (production/piano-armi.md H): its shell's gravity, the cloud's radius (m) and life (s), the
    /// suppression and the damage a second to whoever stands in its gas.
    pub gas_g: f32,
    /// See `gas_g`.
    pub gas_r: f32,
    /// See `gas_g`.
    pub gas_s: f32,
    /// See `gas_g`.
    pub gas_sup: f32,
    /// See `gas_g`.
    pub gas_dps: f32,
    /// The laser: damage factor growth a second on the same target and its top; seconds from cold to locked, heat
    /// shed a second, the heat it unlocks at; seconds to cut a cell; seconds between the fires it lights; the share
    /// through smoke; level 1 heat time times, level 2 build-up times (and more through smoke); sparks a step;
    /// metres between the twin beams (level 3).
    pub laser_build: f32,
    /// See `laser_build`.
    pub laser_build_max: f32,
    /// See `laser_build`.
    pub laser_heat: f32,
    /// See `laser_build`.
    pub laser_cool: f32,
    /// See `laser_build`.
    pub laser_unlock: f32,
    /// See `laser_build`.
    pub laser_cut: f32,
    /// See `laser_build`.
    pub laser_ignite: f32,
    /// See `laser_build`.
    pub laser_smoke: f32,
    /// See `laser_build`.
    pub laser_l1: f32,
    /// See `laser_build`.
    pub laser_l2: f32,
    /// See `laser_build`.
    pub laser_sparks: f32,
    /// See `laser_build`.
    pub laser_twin: f32,
    /// The flamethrower: half the stream's width (degrees), seconds of fuel in the tank, fuel back a second once it
    /// has rested `flamer_wait` seconds, seconds between the fires it lights where it ends.
    pub flamer_cone: f32,
    /// See `flamer_cone`.
    pub flamer_fuel: f32,
    /// See `flamer_cone`.
    pub flamer_regen: f32,
    /// See `flamer_cone`.
    pub flamer_wait: f32,
    /// See `flamer_cone`.
    pub flamer_ignite: f32,
    /// The stream never wider than `flamer_half_m` either side; an emptied tank fires again once `flamer_restart` of
    /// it is back; the fuel splashes `flamer_splash_m` round where it comes down; each splash keeps a burning pool
    /// `flamer_pool_s` longer (at most `flamer_pool_max_s` ahead) and `flamer_pool_grow` bigger (at most
    /// `flamer_pool_max`) (the director 2026-12-18).
    pub flamer_half_m: f32,
    /// See `flamer_half_m`.
    pub flamer_restart: f32,
    /// See `flamer_half_m`.
    pub flamer_splash_m: f32,
    /// See `flamer_half_m`.
    pub flamer_pool_s: f32,
    /// See `flamer_half_m`.
    pub flamer_pool_max_s: f32,
    /// See `flamer_half_m`.
    pub flamer_pool_grow: f32,
    /// See `flamer_half_m`.
    pub flamer_pool_max: f32,
    /// The howitzer: its strength on walls; seconds in the air; its gravity; landing error (m); seconds in battery
    /// after a shot; level 1 reload times, level 2 least distance times, level 3 scatter times.
    pub how_bld: f32,
    /// See `how_bld`.
    pub how_flight: f32,
    /// See `how_bld`.
    pub how_g: f32,
    /// See `how_bld`.
    pub how_scatter: f32,
    /// See `how_bld`.
    pub how_lock: f32,
    /// See `how_bld`.
    pub how_l1: f32,
    /// See `how_bld`.
    pub how_l2: f32,
    /// See `how_bld`.
    pub how_l3: f32,
    /// The rocket salvo: rockets in a pod, more at level 2; seconds between rockets; each one's landing error (m);
    /// speed over the ground on its arc, the arc's top as a share of the distance and at least; seconds to reload an
    /// empty pod standing still, times level 1's; how far behind the back-blast reaches and what it does; raiders
    /// this near are alerted; how hard a guided rocket steers.
    pub salvo_pod: f32,
    /// See `salvo_pod`.
    pub salvo_pod2: f32,
    /// See `salvo_pod`.
    pub salvo_ripple: f32,
    /// See `salvo_pod`.
    pub salvo_scatter: f32,
    /// See `salvo_pod`.
    pub salvo_hspeed: f32,
    /// See `salvo_pod`.
    pub salvo_loft: f32,
    /// See `salvo_pod`.
    pub salvo_apex_min: f32,
    /// See `salvo_pod`.
    pub salvo_reload: f32,
    /// See `salvo_pod`.
    pub salvo_l1: f32,
    /// See `salvo_pod`.
    pub salvo_back: f32,
    /// See `salvo_pod`.
    pub salvo_back_dmg: f32,
    /// See `salvo_pod`.
    pub salvo_reveal: f32,
    /// See `salvo_pod`.
    pub salvo_turn: f32,
    /// `rules.tactics.friendly_fire`: our own blasts hurt our men (the salvo's back-blast).
    pub friendly_fire: bool,
    /// The mortar's arc: its top as a share of the distance and at least, its gravity (step F).
    pub mortar_loft: f32,
    /// See `mortar_loft`.
    pub mortar_apex_min: f32,
    /// See `mortar_loft`.
    pub mortar_g: f32,
    /// The missiles (step G): how hard the wire steers, a second; their height over the ground in flight, metres; the
    /// share of their speed they climb or dive at; the salvo's pod at level 3 (the sheet: 6, 9, 12).
    pub wire_turn: f32,
    /// See `wire_turn`.
    pub missile_cruise: f32,
    /// See `wire_turn`.
    pub missile_climb: f32,
    /// See `wire_turn`.
    pub salvo_pod3: f32,
    /// The mine layer: mines a Colpo lays, its canister's speed over the ground and gravity (step F).
    pub mines_n: f32,
    /// See `mines_n`.
    pub mines_hspeed: f32,
    /// See `mines_n`.
    pub mines_g: f32,
    /// A beam's glow and core radius, metres (the rods: `laser_beam_w`, `laser_core_w`).
    pub beam_w: f32,
    /// See `beam_w`.
    pub core_w: f32,
}

impl HeavyCfg {
    /// The numbers from the data.
    pub fn from_content(c: &Content) -> Result<Self, String> {
        let n = |k: &str| {
            c.rule("tank_weapons", k)
                .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
                .map(|v| v as f32)
                .ok_or_else(|| format!("data/: manca la regola tank_weapons.{k}"))
        };
        Ok(Self {
            rail_charge: n("rail_charge")?,
            rail_charge_move: n("rail_charge_move")?,
            rail_min: n("rail_min")?,
            rail_hold: n("rail_hold")?,
            rail_pierce: n("rail_pierce")?,
            rail_veh_cost: n("rail_veh_cost")?,
            rail_bore: n("rail_bore")?,
            rail_reveal: n("rail_reveal")?,
            rail_l1: n("rail_l1")?,
            rail_l2: n("rail_l2")?,
            rail_dmg_from: n("rail_dmg_from")?,
            rail_pen_from: n("rail_pen_from")?,
            rail_keep: n("rail_keep")?,
            arc_pick_m: n("arc_pick_m")?,
            arc_stun_s: n("arc_stun_s")?,
            gas_g: n("gas_g")?,
            gas_r: n("gas_r")?,
            gas_s: n("gas_s")?,
            gas_sup: n("gas_sup")?,
            gas_dps: n("gas_dps")?,
            laser_build: n("laser_build")?,
            laser_build_max: n("laser_build_max")?,
            laser_heat: n("laser_heat")?,
            laser_cool: n("laser_cool")?,
            laser_unlock: n("laser_unlock")?,
            laser_cut: n("laser_cut")?,
            laser_ignite: n("laser_ignite")?,
            laser_smoke: n("laser_smoke")?,
            laser_l1: n("laser_l1")?,
            laser_l2: n("laser_l2")?,
            laser_sparks: n("laser_sparks")?,
            laser_twin: n("laser_twin")?,
            flamer_cone: n("flamer_cone")?,
            flamer_fuel: n("flamer_fuel")?,
            flamer_regen: n("flamer_regen")?,
            flamer_wait: n("flamer_wait")?,
            flamer_ignite: n("flamer_ignite")?,
            flamer_half_m: n("flamer_half_m")?,
            flamer_restart: n("flamer_restart")?,
            flamer_splash_m: n("flamer_splash_m")?,
            flamer_pool_s: n("flamer_pool_s")?,
            flamer_pool_max_s: n("flamer_pool_max_s")?,
            flamer_pool_grow: n("flamer_pool_grow")?,
            flamer_pool_max: n("flamer_pool_max")?,
            how_bld: n("how_bld")?,
            how_flight: n("how_flight")?,
            how_g: n("how_g")?,
            how_scatter: n("how_scatter")?,
            how_lock: n("how_lock")?,
            how_l1: n("how_l1")?,
            how_l2: n("how_l2")?,
            how_l3: n("how_l3")?,
            salvo_pod: n("salvo_pod")?,
            salvo_pod2: n("salvo_pod2")?,
            salvo_ripple: n("salvo_ripple")?,
            salvo_scatter: n("salvo_scatter")?,
            salvo_hspeed: n("salvo_hspeed")?,
            salvo_loft: n("salvo_loft")?,
            salvo_apex_min: n("salvo_apex_min")?,
            salvo_reload: n("salvo_reload")?,
            salvo_l1: n("salvo_l1")?,
            salvo_back: n("salvo_back")?,
            salvo_back_dmg: n("salvo_back_dmg")?,
            salvo_reveal: n("salvo_reveal")?,
            salvo_turn: n("salvo_turn")?,
            friendly_fire: c.rule("tactics", "friendly_fire").and_then(|v| v.as_integer().or_else(|| v.as_float().map(|f| f as i64))).unwrap_or(0) != 0,
            mortar_loft: n("mortar_loft")?,
            mortar_apex_min: n("mortar_apex_min")?,
            mortar_g: n("mortar_g")?,
            wire_turn: n("wire_turn")?,
            missile_cruise: n("missile_cruise")?,
            missile_climb: n("missile_climb")?,
            salvo_pod3: n("salvo_pod3")?,
            mines_n: n("mines_n")?,
            mines_hspeed: n("mines_hspeed")?,
            mines_g: n("mines_g")?,
            beam_w: n("laser_beam_w")?,
            core_w: n("laser_core_w")?,
        })
    }

    /// Rockets in a full pod: the sheet's 6, 9 at level 2 (`salvo_pod2` more), 12 at level 3 (`salvo_pod3` more).
    pub fn pod_max(&self, gun_lvl: u32) -> u32 {
        (self.salvo_pod + if gun_lvl >= 2 { self.salvo_pod2 } else { 0.0 } + if gun_lvl >= 3 { self.salvo_pod3 } else { 0.0 }) as u32
    }

    /// Seconds to reload an empty pod (js `salvoReload`): level 1's rack makes it quicker.
    pub fn salvo_reload_s(&self, gun_lvl: u32) -> f32 {
        self.salvo_reload * if gun_lvl >= 1 { self.salvo_l1 } else { 1.0 }
    }

    /// A salvo rocket's high arc to a point `d` metres away (js `salvoArc`): its top is `salvo_loft` of the distance
    /// (at least `salvo_apex_min`) and it comes down almost straight. Returns the seconds in flight and the gravity.
    pub fn salvo_arc(&self, d: f32) -> (f32, f32) {
        let h = self.salvo_apex_min.max(d * self.salvo_loft);
        let t = (d / self.salvo_hspeed).max(0.6);
        (t, 8.0 * h / (t * t))
    }

    /// The howitzer's landing error, metres (js `fireHowitzer`): the same at every level since step F (the sheet's
    /// level 3 fires without a line of sight instead).
    pub fn how_scatter_m(&self, _gun_lvl: u32) -> f32 {
        self.how_scatter
    }

    /// The mortar's very high arc to a point `d` metres away (the sheet: «parabola altissima»): its top
    /// `mortar_loft` of the distance, at least `mortar_apex_min`, under `mortar_g`. Returns the seconds in flight and
    /// the gravity.
    pub fn mortar_arc(&self, d: f32) -> (f32, f32) {
        let h = self.mortar_apex_min.max(d * self.mortar_loft);
        (2.0 * (2.0 * h / self.mortar_g.max(0.1)).sqrt(), self.mortar_g)
    }

    /// The mine layer's canister to a point `d` metres away: seconds in flight and gravity.
    pub fn mines_arc(&self, d: f32) -> (f32, f32) {
        ((d / self.mines_hspeed.max(1.0)).max(0.6), self.mines_g)
    }

    /// The gas cannon's shell (production/piano-armi.md H): it flies the `d` metres at `speed` over the ground, on
    /// `gas_g` of gravity.
    pub fn gas_arc(&self, d: f32, speed: f32) -> (f32, f32) {
        ((d / speed.max(1.0)).max(0.4), self.gas_g)
    }

    /// Seconds of beam from cold to locked (js `updateHeavy`): level 1's radiators make it longer.
    pub fn laser_heat_s(&self, gun_lvl: u32) -> f32 {
        self.laser_heat * if gun_lvl >= 1 { self.laser_l1 } else { 1.0 }
    }

    /// The share of the beam through smoke or a fire (js `laserBeam`): level 2's second lens lets more through.
    pub fn laser_through(&self, gun_lvl: u32) -> f32 {
        (self.laser_smoke * if gun_lvl >= 2 { self.laser_l2 } else { 1.0 }).min(1.0)
    }

    /// Seconds to a full charge (js `updateHeavy`): level 1 cools it faster, on the move it is slower (the sheet's
    /// levels 2 and 3 are its reload, production/piano-armi.md H).
    pub fn rail_charge_s(&self, gun_lvl: u32, still: bool) -> f32 {
        self.rail_charge * if gun_lvl >= 1 { self.rail_l1 } else { 1.0 } * if !still { self.rail_charge_move } else { 1.0 }
    }
}

/// A thick glowing rod's look (js/view.js: `w`, `gc`, `hc`, `cc`, `rw`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rod {
    /// Its strength, 0-1 (the opacity's share).
    pub w: f32,
    /// The glow's, the halo's and the core's colours.
    pub gc: u32,
    /// See `gc`.
    pub hc: u32,
    /// See `gc`.
    pub cc: u32,
    /// Its width factor.
    pub rw: f32,
}

/// The mounted weapon's effect points: its model's `FX.*` nodes (production/piano-armi.md) in the world, metres,
/// each with the way it looks (the barrel's way), written each frame by the presentation. Empty, or of another
/// weapon, while the mounted one has no model with points: the effects then keep their fixed points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxPoints {
    /// The weapon whose model they are.
    pub weapon: String,
    /// The points by name: where, and the way they look.
    pub at: Vec<(String, Vec3, Vec3)>,
}

impl FxPoints {
    /// The point named `name` (`FX.exhaust`, `FX.wire`, `FX.heat`), whatever weapon is mounted.
    pub fn get(&self, name: &str) -> Option<(Vec3, Vec3)> {
        self.at.iter().find(|p| p.0 == name).map(|p| (p.1, p.2))
    }

    /// The numbered points `base`, `base.2`, `base.3` … of `weapon` in order (`FX.muzzle`, `FX.launch.1` …), none if
    /// another weapon's.
    pub fn numbered(&self, weapon: &str, base: &str) -> Vec<(Vec3, Vec3)> {
        if self.weapon != weapon {
            return Vec::new();
        }
        let mut v: Vec<(u32, Vec3, Vec3)> = self
            .at
            .iter()
            .filter_map(|(n, p, d)| {
                let rest = n.strip_prefix(base)?;
                let k = if rest.is_empty() { 1 } else { rest.strip_prefix('.')?.parse().ok()? };
                Some((k, *p, *d))
            })
            .collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| (x.1, x.2)).collect()
    }

    /// Point `i` of the numbered points `base` of `weapon`, taking turns; else `fixed`.
    pub fn nth(&self, weapon: &str, base: &str, i: usize, fixed: Vec3) -> Vec3 {
        let v = self.numbered(weapon, base);
        if v.is_empty() { fixed } else { v[i % v.len()].0 }
    }

    /// The middle of the numbered points `base` of `weapon` (a two-railed or two-barrelled gun's line); else `fixed`.
    pub fn mid(&self, weapon: &str, base: &str, fixed: Vec3) -> Vec3 {
        let v = self.numbered(weapon, base);
        if v.is_empty() { fixed } else { v.iter().map(|x| x.0).sum::<Vec3>() / v.len() as f32 }
    }
}

/// A beam drawn whole from end to end for its life, fading (js `beamFx`, a tracer with `beam` set).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    /// From, to, metres.
    pub a: Vec3,
    /// See `a`.
    pub b: Vec3,
    /// Its colour, 0-1 (a thin line's).
    pub col: [f32; 3],
    /// Seconds since it was laid (below 0: not yet), and how long it lives.
    pub t: f32,
    /// See `t`.
    pub life: f32,
    /// A thick rod, or `None` for a thin line.
    pub rod: Option<Rod>,
}

/// What the railgun's trigger did this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RailStep {
    /// Nothing went.
    Wait,
    /// A full charge held too long: lost.
    Overheat,
    /// Released with this charge (0-1): it fires.
    Fire(f32),
}

/// What a beam touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tgt {
    /// A body (a vehicle, an obstacle) by id.
    Body(u32),
    /// A man: squad and index.
    Man(usize, usize),
}

/// Why the howitzer cannot fire (js `howBlocked`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The point is nearer than its least distance.
    Near,
    /// Past its range.
    Far,
    /// The hull moves.
    Moving,
    /// Nobody sees the point.
    Blind,
}

impl Why {
    /// What the crew says (js `howWhyText`), with the least distance and the range.
    pub fn say(self, min: f32, range: f32) -> String {
        match self {
            Why::Near => format!("Troppo vicino: l'obice non spara sotto i {} m.", min.round()),
            Why::Far => format!("Fuori gittata: al massimo {} m.", range.round()),
            Why::Moving => "Fermati: l'obice spara solo in batteria.".into(),
            Why::Blind => "Nessuno vede quel punto: manda avanti una squadra in contatto radio.".into(),
        }
    }

    /// Its HUD line (js `heavyHudLine`).
    pub fn tag(self) -> &'static str {
        match self {
            Why::Near => "Troppo vicino",
            Why::Far => "Fuori gittata",
            Why::Moving => "Fermati per sparare",
            Why::Blind => "Punto non visto",
        }
    }
}

/// Why the howitzer cannot fire at `aim` (js `howBlocked`): its horizontal distance against `min` and `range` (the
/// aim stops at the range and says it is out), the hull still, the point `seen`.
pub fn how_blocked(aim: Option<&super::gunnery::AimPoint>, min: f32, range: f32, still: bool, seen: impl FnOnce(Vec3) -> bool) -> Option<Why> {
    let Some(a) = aim else { return Some(Why::Blind) };
    if a.dist < min {
        return Some(Why::Near);
    }
    if a.out_of_range && a.dist >= range - 0.01 {
        return Some(Why::Far);
    }
    if !still {
        return Some(Why::Moving);
    }
    if !seen(a.p) {
        return Some(Why::Blind);
    }
    None
}

/// The launch velocity of a lobbed round from `m` to land at `t` after `flight` seconds under gravity `g` (js
/// `launch`: across at a constant speed, up and down).
pub fn lob(m: Vec3, t: Vec3, flight: f32, g: f32) -> Vec3 {
    let f = flight.max(0.1);
    let d = (t - m).xz() / f;
    Vec3::new(d.x, (t.y - m.y + 0.5 * g * f * f) / f, d.y)
}

/// A heavy weapon's round in flight (the howitzer's shell).
#[derive(Component, Clone, Debug, PartialEq)]
pub struct HeavyRound {
    /// Position and velocity, metres and m/s; its gravity, m/s².
    pub pos: Vec3,
    /// See `pos`.
    pub vel: Vec3,
    /// See `pos`.
    pub g: f32,
    /// Its damage, its blast (m), its strength on walls (times its damage).
    pub dmg: f32,
    /// See `dmg`.
    pub blast: f32,
    /// See `dmg`.
    pub bld_k: f32,
    /// Where it was fired from and where it will land, metres (the ring on the ground).
    pub from: Vec3,
    /// See `from`.
    pub to: Vec3,
    /// Seconds it has left.
    pub life: f32,
    /// Its crater on the ground, times its blast; a tall column of dust (the howitzer's).
    pub ground_k: f32,
    /// See `ground_k`.
    pub column: bool,
    /// A guided rocket: the body it steers to (js `p.home`).
    pub home: Option<u32>,
    /// How hard it steers, 1/s.
    pub turn: f32,
    /// A shaped charge's type and penetration on the vehicle it strikes (our anti-tank man's rocket: HEAT at
    /// `weapon.bazooka.pen_mm`); `None`: a burst like the gun's splash.
    pub shot: Option<(super::armour::DType, f32)>,
    /// A mine layer's canister: the mines it lays where it lands, in place of a burst.
    pub lay: Option<Lay>,
    /// A wire-guided missile: it steers to where the mouse points while it flies (step G).
    pub wire: bool,
    /// The gas cannon's round: where it lands it opens a cloud, of gas (`true`) or of smoke (step H).
    pub cloud: Option<bool>,
}

/// A cloud of the gas cannon on the ground (production/piano-armi.md H): its middle, radius, until when (the
/// heavy weapons' clock) and whether it is gas (it hurts and pins down) or smoke (it blinds, in the systems' clouds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GasCloud {
    /// See the type.
    pub at: Vec2,
    /// See the type.
    pub r: f32,
    /// See the type.
    pub until: f32,
    /// When it opened (the heavy weapons' clock) and the ground's height there, for its look (plumes.rs).
    pub born: f32,
    /// See `born`.
    pub y: f32,
    /// Gas, that hurts and pins down; else smoke, only seen (its sight-blocking cloud is the systems' one).
    pub gas: bool,
}

/// A powered missile's horizontal velocity turned toward `goal` (x, z) at `turn` a second, its speed kept (the
/// seeker's and the wire's steering, step G).
pub fn steer(vel: Vec3, pos: Vec3, goal: Vec2, turn: f32, dt: f32) -> Vec3 {
    let to = (goal - pos.xz()).normalize_or_zero();
    let hs = vel.xz().length();
    let k = (turn * dt).min(1.0);
    let v = vel.xz() + (to * hs - vel.xz()) * k;
    let v = v.normalize_or_zero() * hs;
    Vec3::new(v.x, vel.y, v.y)
}

/// A powered missile's climb, m/s: up hard when something stands `blocked` ahead, else toward `want` metres high,
/// at most `share` of its `speed` either way.
pub fn climb(y: f32, want: f32, blocked: bool, speed: f32, share: f32) -> f32 {
    if blocked { speed * share } else { ((want - y) * 2.0).clamp(-speed * share, speed * share) }
}

/// The seeker's lock (step G): the left button `held` on body `under` keeps the lock growing on it, another body
/// starts it again, nothing held or nothing under ends it. Returns the body and seconds locked, and whether the lock
/// is complete (`lock_s`).
pub fn seek_step(cur: Option<u32>, t: f32, under: Option<u32>, held: bool, lock_s: f32, dt: f32) -> (Option<u32>, f32, bool) {
    match (held, under) {
        (true, Some(id)) if cur == Some(id) => {
            let t = t + dt;
            (cur, t, t >= lock_s)
        }
        (true, Some(id)) => (Some(id), 0.0, false),
        _ => (None, 0.0, false),
    }
}

/// What a mine layer's canister lays where it lands (step F).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lay {
    /// Mines, the field's radius (m), each mine's harm and penetration from below (mm).
    pub n: u32,
    /// See `n`.
    pub r: f32,
    /// See `n`.
    pub dmg: f32,
    /// See `n`.
    pub pen: f32,
}

/// One Colpo out of the racks for a heavy weapon that fires them (the howitzer, the mortar, the mine layer: the
/// sheet's «Colpi»): the kind loaded, else any with some left, which is loaded then; `None` with every rack dry. Not
/// `counted` (the director's trial, `rules.tank_weapons.ammo_limited` 0): the same kind, the racks left as they are.
pub fn spend_colpo(ammo: &mut [u32], loaded: &mut usize, counted: bool) -> Option<usize> {
    let i = if ammo.get(*loaded).is_some_and(|&n| n > 0) { *loaded } else { (0..ammo.len()).find(|&i| ammo[i] > 0)? };
    if counted {
        ammo[i] -= 1;
    }
    *loaded = i;
    Some(i)
}

/// Where a canister's `n` mines fall round `at`, in a field of radius `r`: one in the middle, the others on a ring at
/// two thirds of it, turned `turn` radians.
pub fn lay_mines(at: Vec2, n: u32, r: f32, turn: f32) -> Vec<Vec2> {
    (0..n)
        .map(|i| {
            if i == 0 {
                at
            } else {
                let a = turn + (i - 1) as f32 * std::f32::consts::TAU / (n - 1).max(1) as f32;
                at + Vec2::new(a.cos(), a.sin()) * r * 0.67
            }
        })
        .collect()
}

/// Why a salvo's mark is refused (js `updateHeavy`, salvo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkNo {
    /// The pod is empty.
    Empty,
    /// Every rocket left has a mark.
    Full,
    /// Nearer than the least distance.
    Near,
}

impl MarkNo {
    /// What the crew says.
    pub fn say(self, min: f32) -> String {
        match self {
            MarkNo::Empty => "Cassone vuoto: fermati per ricaricarlo.".into(),
            MarkNo::Full => "Tutti i razzi hanno un bersaglio.".into(),
            MarkNo::Near => format!("Troppo vicino: i razzi non scendono sotto i {} m.", min.round()),
        }
    }
}

/// A salvo's mark at the point `m` under the mouse, from the tank at `at` (js `updateHeavy`): refused with the pod
/// empty, every rocket left marked, or nearer than `min`; past `range` it is laid at the range's edge, on the ground
/// there (`ground(x, z)`).
#[allow(clippy::too_many_arguments)]
pub fn salvo_mark(at: Vec2, m: Vec3, pod: u32, pod_max: u32, laid: usize, min: f32, range: f32, ground: impl Fn(f32, f32) -> f32) -> Result<Vec3, MarkNo> {
    if pod == 0 {
        return Err(MarkNo::Empty);
    }
    if laid >= pod.min(pod_max) as usize {
        return Err(MarkNo::Full);
    }
    let d = m.xz().distance(at);
    if d < min {
        return Err(MarkNo::Near);
    }
    let k = (range / d.max(1e-3)).min(1.0);
    if k >= 1.0 {
        return Ok(m);
    }
    let p = at + (m.xz() - at) * k;
    Ok(Vec3::new(p.x, ground(p.x, p.y), p.y))
}

/// What the laser did this step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaserStep {
    /// It fires this step.
    pub fire: bool,
    /// It just locked.
    pub locked: bool,
}

/// The heavy weapon's state on the tank (js `tk.charge`, `tk.holdT`) and its beams on screen.
#[derive(Resource, Clone, Debug, Default)]
pub struct Heavy {
    /// The heavy kind mounted, if any.
    pub kind: Option<&'static str>,
    /// The left button is held for the main weapon (js `mainHeld`).
    pub held: bool,
    /// The railgun's charge, 0-1, and how long a full one has been held.
    pub charge: f32,
    /// See `charge`.
    pub hold_t: f32,
    /// The laser's heat, 0-1, and whether it is locked until it cools.
    pub heat: f32,
    /// See `heat`.
    pub lock: bool,
    /// The heavy weapons' clock, seconds; when the laser last lit a fire.
    pub t: f32,
    /// See `t`.
    pub ign_t: f32,
    /// Each beam's cell under it (metres, floored) and how long it has been held there.
    pub cut: [(IVec3, f32); 2],
    /// The laser's targets: each with its damage factor and when the beam was last on it.
    pub burns: Vec<(Tgt, f32, f32)>,
    /// The howitzer: the clock time the hull leaves battery; why it cannot fire now; when the crew last said why.
    pub lock_t: f32,
    /// See `lock_t`.
    pub why: Option<Why>,
    /// See `lock_t`.
    pub why_t: f32,
    /// The rocket salvo: Shift held (read each frame), the left clicks laid with it (points under the mouse) and the
    /// right clicks, not yet taken; the rockets in the pod (`None` until first seen); the marks laid; the marks
    /// queued to fire and the seconds to the next; the seconds an empty pod has been reloading.
    pub shift: bool,
    /// See `shift`.
    pub clicks: Vec<Vec3>,
    /// See `shift`.
    pub unclicks: u32,
    /// See `shift`.
    pub pod: Option<u32>,
    /// See `shift`.
    pub marks: Vec<Vec3>,
    /// See `shift`.
    pub queue: Vec<Vec3>,
    /// See `shift`.
    pub q_t: f32,
    /// See `shift`.
    pub pod_t: f32,
    /// The hull stands still, and the Arma principale's level, this step (for the HUD).
    pub still: bool,
    /// See `still`.
    pub lvl: u32,
    /// The flamethrower's fuel, seconds of stream (`None` until first seen: a full tank), and when it last fired.
    pub fuel: Option<f32>,
    /// See `fuel`.
    pub flame_t: f32,
    /// The flamethrower's tank ran dry and is not yet back to `flamer_restart` of it.
    pub flame_dry: bool,
    /// The beams on screen.
    pub beams: Vec<Beam>,
    /// The missiles left this stage (`None` until first seen: the weapon's `ammo`), a wire-guided one in flight, the
    /// seeker's body locked and for how long; the mouse's point (step G).
    pub missiles: Option<u32>,
    /// See `missiles`.
    pub wire_on: bool,
    /// The wire-guided missile's wire: its points as laid (where, the ground's height under it, when, by `t`), and
    /// seconds since its missile was gone.
    pub wire_pts: Vec<(Vec3, f32, f32)>,
    /// See `wire_pts`.
    pub wire_cut: f32,
    /// The vehicles the arc stunned, by id, and until when (by `t`): arcs run over them till then.
    pub stunned: Vec<(u32, f32)>,
    /// The mounted weapon's effect points, from its model (presentation/vehicle_model.rs track_fx_nodes).
    pub fx_points: FxPoints,
    /// See `missiles`: each missile weapon's own count this stage, by its id.
    pub missile_racks: Vec<(String, u32)>,
    /// See `missiles`.
    pub seek: Option<u32>,
    /// See `missiles`.
    pub seek_t: f32,
    /// See `missiles`: the seconds the lock takes at this level.
    pub seek_need: f32,
    /// See `missiles`.
    pub mouse: Option<Vec3>,
    /// The gas cannon loads gas (`true`) or smoke (Tab switches them), and its gas clouds on the ground (step H).
    pub gas_on: bool,
    /// See `gas_on`.
    pub gas: Vec<GasCloud>,
    /// The Colpi left in the racks, for the gas cannon's line.
    pub colpi: u32,
    /// The director's trial (`rules.tank_weapons.ammo_limited` 0): no round counted, the HUD lines show none.
    pub free: bool,
    /// The automatic run's aim (`RUSTLINE_AUTO_HEAVY`): the mouse is put here and the trigger held.
    pub auto_aim: Option<Vec3>,
    /// See `auto_aim`.
    pub auto_hold: bool,
    /// See `auto_aim`: Shift held for the salvo's marks.
    pub auto_shift: bool,
    dice: u32,
}

impl Heavy {
    /// A number in 0..1.
    pub fn roll(&mut self) -> f32 {
        super::hittable::next(&mut self.dice)
    }

    /// One step of the railgun's trigger (js `updateHeavy`, `rail`): held with the gun loaded it charges over
    /// `t_charge` seconds; a full charge held past `hold_s` is lost; released, a charge of at least `min` fires when
    /// `can_fire` (in the tank's view, an aim point).
    #[allow(clippy::too_many_arguments)]
    pub fn rail_step(&mut self, held: bool, loaded: bool, t_charge: f32, hold_s: f32, min: f32, can_fire: bool, dt: f32) -> RailStep {
        if held && loaded {
            self.charge = (self.charge + dt / t_charge.max(1e-3)).min(1.0);
            if self.charge >= 1.0 {
                self.hold_t += dt;
                if self.hold_t > hold_s {
                    self.charge = 0.0;
                    self.hold_t = 0.0;
                    return RailStep::Overheat;
                }
            }
        } else if !held && self.charge > 0.0 {
            let c = self.charge;
            self.charge = 0.0;
            self.hold_t = 0.0;
            if c >= min && can_fire {
                return RailStep::Fire(c);
            }
        }
        RailStep::Wait
    }
}

impl Heavy {
    /// One step of the laser's heat (js `updateHeavy`, `laser`): a locked laser unlocks once cooled to `unlock`; held
    /// and not locked it fires and heats over `t_heat` seconds, locking when hot; else it cools `cool` a second.
    pub fn laser_step(&mut self, held: bool, t_heat: f32, cool: f32, unlock: f32, dt: f32) -> LaserStep {
        if self.lock && self.heat <= unlock {
            self.lock = false;
        }
        if held && !self.lock {
            self.heat = (self.heat + dt / t_heat.max(1e-3)).min(1.0);
            let locked = self.heat >= 1.0;
            self.lock = locked;
            LaserStep { fire: true, locked }
        } else {
            self.heat = (self.heat - cool * dt).max(0.0);
            LaserStep { fire: false, locked: false }
        }
    }

    /// The damage factor on `tgt` this step (js `laserBeam` `_lzK`): it grows `build` a second while the beam stays
    /// on it (seen within [`LASER_SAME_S`]), up to `max`; a new target starts at 1.
    pub fn burn_k(&mut self, tgt: Tgt, build: f32, max: f32, dt: f32) -> f32 {
        let now = self.t;
        self.burns.retain(|b| now - b.2 < 1.0);
        match self.burns.iter_mut().find(|b| b.0 == tgt) {
            Some(b) => {
                b.1 = if now - b.2 < LASER_SAME_S { (b.1 + build * dt).min(max) } else { 1.0 };
                b.2 = now;
                b.1
            }
            None => {
                self.burns.push((tgt, 1.0, now));
                1.0
            }
        }
    }
}

/// Where a beam from `m` along the unit `d` stops within `range` (js `laserBeam`): the first solid cell or unit;
/// returns the distance, what it touched and whether it is solid.
pub fn laser_reach(m: Vec3, d: Vec3, range: f32, solid: impl Fn(Vec3) -> Option<bool>, marks: &[Mark], men: &[ManAt]) -> (f32, Option<Tgt>, bool) {
    let man = men.iter().filter_map(|u| Some((u.met(m, d, range)?, u))).min_by(|a, b| a.0.total_cmp(&b.0));
    let mut dd = LASER_FROM_M;
    while dd <= range {
        let p = m + d * dd;
        if let Some((t, u)) = man.filter(|(t, _)| *t <= dd) {
            return (t, Some(Tgt::Man(u.squad, u.man)), false);
        }
        match solid(p) {
            None => return (dd, None, false),
            Some(true) => return (dd, None, true),
            Some(false) => {}
        }
        if let Some(mk) = marks.iter().find(|mk| mk.pos.distance_squared(p.xz()) < mk.rad * mk.rad && p.y > mk.y - VEH_FOOT_M && p.y < mk.y + VEH_TOP_M.min(mk.top + VEH_FOOT_M)) {
            return (dd, Some(Tgt::Body(mk.id)), false);
        }
        dd += LASER_STEP_M;
    }
    (range, None, false)
}

/// Whether a ground fire burns within [`LASER_FIRE_NEAR`] of the line from `a` to `b` (js `laserDimmed`, its fires).
pub fn laser_dimmed(a: Vec3, b: Vec3, fires: impl IntoIterator<Item = Vec3>) -> bool {
    let (a2, ab) = (a.xz(), (b - a).xz());
    let l2 = ab.length_squared().max(1e-6);
    fires.into_iter().any(|f| {
        let t = ((f.xz() - a2).dot(ab) / l2).clamp(0.0, 1.0);
        (a2 + ab * t).distance_squared(f.xz()) < LASER_FIRE_NEAR * LASER_FIRE_NEAR
    })
}

/// A man the line may meet: his squad and index, his chest, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ManAt {
    /// His squad.
    pub squad: usize,
    /// His index in it.
    pub man: usize,
    /// His chest ([`MAN_CHEST_M`] over his feet).
    pub at: Vec3,
    /// His figure as drawn: what the cross covers is what the line strikes (the director, 2026-12-28).
    pub fig: super::gunnery::DrawnMan,
}

impl ManAt {
    /// How far along the line from `m` along the unit `d` it enters his figure, within `range`: exact, whatever the steps
    /// the line is walked in (a step of half a metre would jump over his side).
    fn met(&self, m: Vec3, d: Vec3, range: f32) -> Option<f32> {
        super::gunnery::figure_under_ray(m, d, range, &[self.fig]).map(|(_, t, _)| t)
    }
}

/// The electric arc's chain (production/piano-armi.md H): the first target the one nearest the mouse within `pick` of
/// it and `range` of the hull at `from`, then from each the nearest not yet struck within `jump`, `n` at most.
/// Returns the targets' indices in `pts`, in order.
pub fn arc_chain(from: Vec2, mouse: Vec2, pts: &[Vec3], range: f32, pick: f32, n: usize, jump: f32) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let first = (0..pts.len()).filter(|&i| pts[i].xz().distance(from) <= range && pts[i].xz().distance(mouse) <= pick).min_by(|&a, &b| pts[a].xz().distance(mouse).total_cmp(&pts[b].xz().distance(mouse)));
    let Some(mut at) = first else { return out };
    out.push(at);
    while out.len() < n {
        let here = pts[at];
        let next = (0..pts.len()).filter(|i| !out.contains(i) && pts[*i].distance(here) <= jump).min_by(|&a, &b| pts[a].distance(here).total_cmp(&pts[b].distance(here)));
        let Some(i) = next else { break };
        out.push(i);
        at = i;
    }
    out
}

/// The railgun's line: where it ended (metres along it), the points it bored, the bodies and the men it struck.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RailTrace {
    /// Metres from the muzzle.
    pub end: f32,
    /// Where a tunnel is bored.
    pub bores: Vec<Vec3>,
    /// The bodies struck, where, and the obstacles (walls and vehicles) the line crossed before it.
    pub bodies: Vec<(u32, Vec3, u32)>,
    /// The men struck: squad, index, and the obstacles crossed before him.
    pub men: Vec<(usize, usize, u32)>,
}

/// What a hit of the railgun is left after `crossed` obstacles: the sheet's −20% each (production/piano-armi.md H).
pub fn rail_after(dmg: f32, crossed: u32, keep: f32) -> f32 {
    dmg * keep.powi(crossed as i32)
}

/// The railgun's damage and penetration at a charge `c` of 0-1 (the sheet: from `from` to the full, 150 → 900 and
/// 80 → 300 mm).
pub fn rail_at(c: f32, from: f32, full: f32) -> f32 {
    from + (full - from) * c.clamp(0.0, 1.0)
}

/// The railgun's line from `m` along the unit `d` for `range` metres with `power` metres of solid to bore (js
/// `fireRail`): `solid(p)` is `None` off the map, else whether `p` is in solid. Every body and man on the line is
/// struck once; a vehicle costs `veh_cost`; the line ends where the power runs out.
#[allow(clippy::too_many_arguments)]
pub fn rail_trace(m: Vec3, d: Vec3, range: f32, mut power: f32, veh_cost: f32, solid: impl Fn(Vec3) -> Option<bool>, marks: &[Mark], men: &[ManAt]) -> RailTrace {
    let mut out = RailTrace { end: range, ..Default::default() };
    let mut last_bore = -9.0;
    let (mut crossed, mut in_solid) = (0u32, false);
    let mut ahead: Vec<(f32, &ManAt)> = men.iter().filter_map(|u| Some((u.met(m, d, range)?, u))).collect();
    ahead.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut dd = 1.0;
    while dd <= range {
        let p = m + d * dd;
        while let Some((_, u)) = ahead.pop_if(|(t, _)| *t <= dd) {
            out.men.push((u.squad, u.man, crossed + u32::from(in_solid)));
        }
        match solid(p) {
            None => {
                out.end = dd;
                break;
            }
            Some(true) => {
                in_solid = true;
                if dd - last_bore >= RAIL_BORE_GAP_M {
                    last_bore = dd;
                    out.bores.push(p);
                }
                power -= RAIL_STEP_M;
            }
            Some(false) => {
                if in_solid {
                    crossed += 1;
                    in_solid = false;
                }
            }
        }
        for mk in marks {
            let top = mk.y + VEH_TOP_M.min(mk.top + VEH_FOOT_M);
            let on = mk.pos.distance_squared(p.xz()) < mk.rad * mk.rad && p.y > mk.y - VEH_FOOT_M && p.y < top;
            if on && !out.bodies.iter().any(|(id, _, _)| *id == mk.id) {
                out.bodies.push((mk.id, p, crossed));
                crossed += 1;
                power -= veh_cost;
            }
        }
        if power <= 0.0 {
            out.end = dd;
            break;
        }
        dd += RAIL_STEP_M;
    }
    out
}

/// Where the railgun's beam, drawn from the model's muzzle `look`, ends: the shot flew from `m` along the unit `d` for
/// `end` metres through the point `to` it was aimed at. A shot that goes on past that point is drawn through it, so the
/// beam crosses the player's cross whatever the model's muzzle (a mech's arm holds it over a metre from the one the
/// rules know); one that stops short ends where it stopped.
pub fn drawn_end(look: Vec3, m: Vec3, to: Vec3, d: Vec3, end: f32) -> Vec3 {
    let past = end - (to - m).length();
    if past <= 0.0 { m + d * end } else { to + (to - look).normalize_or(d) * past }
}

/// How far the flamethrower's stream reaches along `yaw` from the hull at `pos` toward a point `range` metres off
/// (js `fireFlame`): the first solid point from 2 m on, in steps of 0.5 m, the stream falling from `y` to
/// [`FLAME_DROP`] over the hull's ground (`y` less [`FLAME_Y_M`]) at `range`; `range` when none.
pub fn flame_reach(pos: Vec2, y: f32, yaw: f32, range: f32, solid: impl Fn(Vec3) -> bool) -> f32 {
    let (sx, cz) = (yaw.sin(), yaw.cos());
    let fall = (FLAME_Y_M - FLAME_DROP) / range.max(1.0);
    let mut d = FLAME_FROM_M;
    while d <= range {
        if solid(Vec3::new(pos.x + sx * d, y - d * fall, pos.y + cz * d)) {
            return d;
        }
        d += FLAME_STEP_M;
    }
    range
}

/// Whether something at `at` with body radius `rad` (0 for a man) is in the stream from `pos` along `yaw`, `reach`
/// metres long and `half` radians either side (js `fireFlame`: a man 0.5 m wide, a vehicle its radius).
pub fn in_flame(pos: Vec2, yaw: f32, reach: f32, half: f32, at: Vec2, rad: f32) -> bool {
    let off = at - pos;
    let d = off.length();
    let (pad, widen) = if rad > 0.0 { (rad, rad / d.max(0.01)) } else { (0.5, 0.4 / d.max(0.01)) };
    d >= 1.0 && d <= reach + pad && super::tank::ang_diff(yaw, off.x.atan2(off.y)).abs() <= half + widen
}

/// The HUD line under the weapon's bar (js `heavyHudLine`): text, its colour, a bar 0-1 and the bar's colour.
pub fn hud_line(h: &Heavy, cfg: &HeavyCfg, reload: f32) -> Option<(String, &'static str, Option<f32>, &'static str)> {
    match h.kind? {
        "rail" if reload > 0.0 => Some(("Condensatori in ricarica".into(), "#8fd8ff", None, "#8fd8ff")),
        "rail" => Some((
            "Carica (tieni premuto)".into(),
            if h.charge >= 1.0 { "#ffffff" } else { "#8fd8ff" },
            Some(h.charge),
            if h.hold_t > cfg.rail_hold * 0.6 { "#ff7a5a" } else { "#8fd8ff" },
        )),
        "howitzer" if h.t < h.lock_t => Some(("In batteria".into(), "#ffe08a", None, "#ffe08a")),
        "howitzer" => Some((h.why.map_or("Pronto: punto visto", Why::tag).into(), if h.why.is_some() { "#e0a070" } else { "#b6d77a" }, None, "#b6d77a")),
        "salvo" if h.pod == Some(0) => Some((
            if h.still { "Ricarica cassone" } else { "Fermati per ricaricare" }.into(),
            "#e0a070",
            Some((h.pod_t / cfg.salvo_reload_s(h.lvl)).clamp(0.0, 1.0)),
            "#c9a35a",
        )),
        "salvo" => Some((
            format!("Razzi {}{}", h.pod.unwrap_or(0), if h.marks.is_empty() { String::new() } else { format!(" · segnati {}", h.marks.len()) }),
            "#ffe08a",
            None,
            "#ffe08a",
        )),
        "flame" => {
            let f = h.fuel.unwrap_or(cfg.flamer_fuel) / cfg.flamer_fuel.max(0.01);
            let text = if h.flame_dry { "Carburante: serbatoio vuoto" } else { "Carburante" };
            Some((text.into(), if h.flame_dry || f <= 0.05 { "#ff7a5a" } else { "#ffb070" }, Some(f), "#ff8a3a"))
        }
        "arc" => Some((if reload > 0.0 { "Batterie in ricarica".into() } else { "Arco pronto".into() }, if reload > 0.0 { "#8fd8ff" } else { "#eef8ff" }, None, "#8fd8ff")),
        "gas" => Some((
            if h.free { format!("{} · Tab: {}", if h.gas_on { "Gas" } else { "Fumo" }, if h.gas_on { "fumo" } else { "gas" }) } else { format!("{} · Colpi {} · Tab: {}", if h.gas_on { "Gas" } else { "Fumo" }, h.colpi, if h.gas_on { "fumo" } else { "gas" }) },
            if h.gas_on { "#c8d46a" } else { "#d8d2c8" },
            None,
            "#c8d46a",
        )),
        "wire" | "seeker" if h.missiles == Some(0) => Some(("Missili finiti".into(), "#e0a070", None, "#e0a070")),
        "seeker" if h.seek.is_some() => Some(("Aggancio".into(), "#ffe08a", Some((h.seek_t / h.seek_need.max(0.1)).min(1.0)), "#ffe08a")),
        // the director's trial (no round limit): the missiles are not counted, only their reload
        "wire" | "seeker" if h.free => Some((if reload > 0.0 { "Missile in ricarica" } else { "Missile pronto" }.into(), if reload > 0.0 { "#e0a070" } else { "#b6d77a" }, None, "#b6d77a")),
        "wire" | "seeker" => Some((format!("Missili {}", h.missiles.unwrap_or(0)), if reload > 0.0 { "#e0a070" } else { "#b6d77a" }, None, "#b6d77a")),
        "laser" => Some((
            if h.lock { "LASER BLOCCATO" } else { "Calore" }.into(),
            if h.lock { "#ff7a5a" } else { "#ffb070" },
            Some(h.heat),
            if h.lock { "#ff5a3a" } else { "#ff8a3a" },
        )),
        _ => None,
    }
}

/// The heavy kind of the weapon mounted, if it is one.
pub fn mounted(cat: Option<&Catalog>, lo: Option<&Loadout>) -> Option<&'static str> {
    let w = cat?.weapon(&lo?.weapon)?;
    HEAVY_KINDS.iter().copied().find(|k| *k == w.kind)
}

/// The heavy kind of weapon `weapon`, if it is one (the mech's right arm, arm_heavy.rs).
pub fn kind_of(cat: &Catalog, weapon: &str) -> Option<&'static str> {
    let w = cat.weapon(weapon)?;
    HEAVY_KINDS.iter().copied().find(|k| *k == w.kind)
}

/// Once the data are in (and on a reload): the numbers.
pub fn setup_heavy(mut commands: Commands, content: Option<Res<Content>>, have: Option<Res<HeavyCfg>>) {
    let Some(c) = content else { return };
    if have.is_some() && !c.is_changed() {
        return;
    }
    match HeavyCfg::from_content(&c) {
        Ok(h) => commands.insert_resource(h),
        Err(e) => eprintln!("rustline armi pesanti: {e}"),
    }
}

/// Each fixed step, before the gun: with a heavy weapon mounted the left button is the heavy weapon's (js
/// `mainHeld`: not with Shift held); the gun's step leaves it alone (systems/mod.rs). The button is read once a frame
/// and left as it is: a frame that runs two fixed steps (under 60 fps, or a hitch) holds it for both (the coordinator,
/// 2026-12-25: a rail gun let go at every second step never charged, tests/heavy_frames.rs).
pub fn take_trigger(cat: Option<Res<Catalog>>, lo: Option<Res<Loadout>>, keys: Option<Res<ButtonInput<KeyCode>>>, mut controls: ResMut<PlayerControls>, mut h: ResMut<Heavy>) {
    h.kind = mounted(cat.as_deref(), lo.as_deref());
    if h.kind.is_none() {
        h.held = false;
        return;
    }
    if let Some(a) = h.auto_aim {
        controls.mouse = Some(a);
    }
    // The howitzer's hull stays in battery after a shot (js tank.js: no drive before `lockT`).
    if h.t < h.lock_t {
        controls.drive.fwd = 0.0;
        controls.drive.turn = 0.0;
    }
    let shift = keys.is_some_and(|k| k.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]));
    h.held = (controls.trigger && !shift) || h.auto_hold;
    h.mouse = controls.mouse;
}

/// The world's parts a heavy weapon's shot touches.
type Strike<'w> = (ResMut<'w, VoxelMap>, ResMut<'w, Debris>, ResMut<'w, Fx>, MessageWriter<'w, super::Blast>);
/// The rest a heavy weapon's shot touches: the fires, the fog, new rounds, the sounds.
type Aside<'w, 's> = (
    ResMut<'w, super::fire::Fires>,
    Option<Res<'w, super::fog::Fog>>,
    Commands<'w, 's>,
    (Option<ResMut<'w, Messages<Sfx>>>, Option<ResMut<'w, crate::presentation::camera::CamShake>>),
);
/// The fight's parts a heavy weapon's shot touches.
type Foes<'w> = (Option<ResMut<'w, Battle>>, Option<ResMut<'w, Infantry>>, Option<ResMut<'w, Hulls>>, Option<Res<'w, Mission>>);

/// Each fixed step, after the gun: the beams age, and the heavy weapon mounted charges and fires (js `updateHeavy`).
#[allow(clippy::too_many_arguments)]
pub fn fire_heavy(
    cfg: Res<GameConfig>,
    hcfg: Option<Res<HeavyCfg>>,
    (cat, lo): (Option<Res<Catalog>>, Option<Res<Loadout>>),
    time: Res<Time>,
    mut h: ResMut<Heavy>,
    (mut map, mut debris, mut fx, mut blasts): Strike,
    (mut battle, mut inf, mut hulls, mission): Foes,
    (mut fires, fog, mut commands, (mut sfx, mut shake)): Aside,
    mut gone: Local<Vec<(IVec3, u8)>>,
    mut q: Query<(&Tank, &mut Gun, &Sight)>,
) {
    // a sound where the tank fires (js heavyweapons.js: `sfx('rpg')` for each rocket, `sfx('cannon')` for the
    // howitzer and the rail gun; the laser hums in the JS, a sound the port has not)
    let mut hear = |k: SfxKind, at: Vec2| {
        if let Some(s) = sfx.as_deref_mut() {
            s.write(Sfx::at(k, at));
        }
    };
    let dt = time.delta_secs();
    for b in &mut h.beams {
        b.t += dt;
    }
    h.beams.retain(|b| b.t < b.life);
    h.t += dt;
    h.free = !cfg.gun.counted();
    // a new stage: the missiles of every missile weapon back in full (step G)
    if mission.as_ref().is_some_and(|m| m.is_added()) {
        h.missile_racks.clear();
    }
    let (Some(hc), Some(cat), Some(lo)) = (hcfg, cat, lo) else { return };
    // the gas clouds on the ground, whatever is mounted now: who stands in the gas is pinned down and hurt (step H)
    let now = h.t;
    h.gas.retain(|c| now < c.until);
    if h.gas.iter().any(|c| c.gas)
        && let (Some(b), Some(i)) = (battle.as_deref_mut(), inf.as_deref_mut())
    {
        for c in h.gas.iter().filter(|c| c.gas) {
            b.gassed(&cfg.ai, i, c.at, c.r, hc.gas_sup * dt, hc.gas_dps * dt);
        }
    }
    let Some(kind) = h.kind else { return };
    let Ok((tank, mut gun, sight)) = q.single_mut() else { return };
    if mission.as_ref().is_some_and(|m| m.outcome != Outcome::Playing) {
        h.charge = 0.0;
        return;
    }
    let lvl = lo.lvl("gun");
    let still = tank.speed.abs() < STILL_M_S;
    h.still = still;
    h.lvl = lvl;
    let barrel = cat.weapon(&lo.weapon).map_or(cfg.gun.barrel_m, |w| w.barrel_m);
    let vm = map.voxel_m;
    let water = map.ids.water;
    if kind == "salvo" {
        let pod_max = hc.pod_max(lvl);
        let pod = *h.pod.get_or_insert(pod_max);
        if pod > pod_max {
            h.pod = Some(pod_max);
        }
        let min = cat.weapon(&lo.weapon).map_or(0.0, |w| w.min_m);
        let range = cfg.gun.range_m;
        // Shift held: each left click lays a mark, a right click takes the last back
        if h.shift && h.queue.is_empty() {
            for m in std::mem::take(&mut h.clicks) {
                let pod = h.pod.unwrap_or(0);
                match salvo_mark(tank.pos, m, pod, pod_max, h.marks.len(), min, range, |x, z| map.height_at(x, z)) {
                    Ok(p) => h.marks.push(p),
                    Err(no) => {
                        if let Some(b) = battle.as_deref_mut() {
                            b.say("Equipaggio", &no.say(min));
                        }
                    }
                }
            }
            for _ in 0..std::mem::take(&mut h.unclicks) {
                h.marks.pop();
            }
        } else if !h.shift && !h.marks.is_empty() {
            // Shift let go: the salvo goes
            h.queue = std::mem::take(&mut h.marks);
            h.q_t = 0.0;
            if let Some(b) = battle.as_deref_mut() {
                b.hear(NoiseKind::Gun, tank.pos);
            }
        }
        h.clicks.clear();
        h.unclicks = 0;
        if !h.queue.is_empty() {
            h.q_t -= dt;
            let off = cfg.gun.muzzle_ahead_m + barrel;
            let m0 = Vec3::new(tank.pos.x + tank.turret_yaw.sin() * off, tank.vy + tank.lift_m + cfg.gun.muzzle_y_m, tank.pos.y + tank.turret_yaw.cos() * off);
            while h.q_t <= 0.0 && !h.queue.is_empty() && h.pod.unwrap_or(0) > 0 {
                // each rocket from its own tube (the model's FX.launch.N), the pod emptied in turn
                let m = h.fx_points.nth(&lo.weapon, "FX.launch", h.pod.unwrap_or(0) as usize, m0);
                let mk = h.queue.remove(0);
                // the sheet: the rockets never follow a moving target (the old level-3 guidance is gone)
                let (ang, rr) = (h.roll() * std::f32::consts::TAU, h.roll().sqrt() * hc.salvo_scatter);
                let (tx, tz) = (mk.x + ang.cos() * rr, mk.z + ang.sin() * rr);
                let to = Vec3::new(tx, map.height_at(tx, tz), tz);
                let (t, g) = hc.salvo_arc((to - m).xz().length());
                let vel = lob(m, to, t, g);
                commands.spawn(HeavyRound { cloud: None, wire: false, lay: None, pos: m, vel, g, dmg: cfg.gun.damage, blast: cfg.gun.blast_m, bld_k: SALVO_BLD, from: m, to, life: t + ROUND_EXTRA_S, ground_k: 1.0, column: false, home: None, turn: hc.salvo_turn, shot: None });
                // the back-blast: our men behind the pod, only with friendly fire on (iteration 170)
                if hc.friendly_fire
                    && let Some(i) = inf.as_deref_mut()
                {
                    let back = tank.turret_yaw + std::f32::consts::PI;
                    for q in i.squads.iter_mut().filter(|q| q.side == Side::Player) {
                        for man in q.soldiers.iter_mut().filter(|m| m.alive()) {
                            let d = man.pos - tank.pos;
                            if d.length() < hc.salvo_back && super::tank::ang_diff(back, d.x.atan2(d.y)).abs() < SALVO_BACK_ANG {
                                man.hp -= hc.salvo_back_dmg;
                            }
                        }
                    }
                }
                let smoke = super::fx::Puff {
                    kind: super::fx::Kind::Smoke,
                    at: Vec3::new(m.x - tank.turret_yaw.sin() * SALVO_SMOKE_BACK_M, m.y, m.z - tank.turret_yaw.cos() * SALVO_SMOKE_BACK_M),
                    t: 0.0,
                    life: 1.6,
                    s: 1.4,
                    rise: 1.5,
                    col: 0xbdb3a6,
                    heat: 0.0,
                    v: Vec2::ZERO,
                };
                if fx.puffs.len() < cfg.fx.max {
                    fx.puffs.push(smoke);
                }
                let back = Vec3::new(tank.turret_yaw.sin(), 0.0, tank.turret_yaw.cos());
                let from = h.fx_points.get("FX.exhaust").filter(|_| h.fx_points.weapon == lo.weapon).map_or(m - back * EXHAUST_BACK_M * 0.5, |e| e.0);
                exhaust_look(&mut h, &cfg, &mut fx, from, back);
                fx.muzzle(&cfg.fx, m, SALVO_MUZZLE);
                hear(SfxKind::Rpg, tank.pos);
                gun.recoil = 0.3;
                h.pod = Some(h.pod.unwrap_or(1) - 1);
                h.q_t += hc.salvo_ripple;
            }
            if h.pod == Some(0) {
                h.queue.clear();
            }
        }
        // an empty pod reloads whole, standing still
        if h.pod == Some(0) && h.queue.is_empty() {
            if still {
                h.pod_t += dt;
                if h.pod_t >= hc.salvo_reload_s(lvl) {
                    h.pod = Some(pod_max);
                    h.pod_t = 0.0;
                    if let Some(b) = battle.as_deref_mut() {
                        b.say("Equipaggio", "Cassone ricaricato.");
                    }
                }
            }
        } else {
            h.pod_t = 0.0;
        }
        return;
    }
    if kind == "howitzer" {
        let min = cat.weapon(&lo.weapon).map_or(0.0, |w| w.min_m) * if lvl >= 2 { hc.how_l2 } else { 1.0 };
        let range = cfg.gun.range_m;
        // the sheet's level 3: no line of sight needed, its own or the infantry's
        h.why = how_blocked(sight.aim.as_ref(), min, range, still, |p| lvl >= 3 || fog.as_deref().is_none_or(|f| f.seen_at(p.xz())));
        if !(h.held && gun.reload <= 0.0) {
            return;
        }
        if let Some(w) = h.why {
            if h.t - h.why_t > HOW_SAY_S {
                h.why_t = h.t;
                if let Some(b) = battle.as_deref_mut() {
                    b.say("Equipaggio", &w.say(min, range));
                }
            }
            return;
        }
        let Some(aim) = sight.aim else { return };
        // a Colpo from the racks (the sheet: 12)
        let g = &mut *gun;
        let Some(k) = spend_colpo(&mut g.ammo, &mut g.loaded, cfg.gun.counted()) else {
            gun.reload = cfg.gun.dry_reload_s;
            if let Some(b) = battle.as_deref_mut() {
                b.say("Equipaggio", "Colpi finiti.");
            }
            return;
        };
        let dmg = cfg.gun.damage * cfg.shell.get(k).map_or(1.0, |d| d.damage_k);
        let off = cfg.gun.muzzle_ahead_m + barrel;
        let m = Vec3::new(tank.pos.x + tank.turret_yaw.sin() * off, tank.vy + tank.lift_m + cfg.gun.muzzle_y_m, tank.pos.y + tank.turret_yaw.cos() * off);
        let m = h.fx_points.nth(&lo.weapon, "FX.muzzle", 0, m);
        let sc = hc.how_scatter_m(lvl);
        let (ang, rr) = (h.roll() * std::f32::consts::TAU, h.roll().sqrt() * sc);
        let (tx, tz) = (aim.p.x + ang.cos() * rr, aim.p.z + ang.sin() * rr);
        let to = Vec3::new(tx, map.height_at(tx, tz), tz);
        let vel = lob(m, to, hc.how_flight, hc.how_g);
        commands.spawn(HeavyRound { cloud: None, wire: false, lay: None, pos: m, vel, g: hc.how_g, dmg, blast: cfg.gun.blast_m, bld_k: hc.how_bld, from: m, to, life: hc.how_flight + ROUND_EXTRA_S, ground_k: HOW_GROUND_K, column: true, home: None, turn: 0.0, shot: None });
        gun.reload = cfg.gun.reload_s * if lvl >= 1 { hc.how_l1 } else { 1.0 };
        gun.recoil = 1.0;
        h.lock_t = h.t + hc.how_lock;
        fx.muzzle(&cfg.fx, m, HOW_MUZZLE);
        hear(SfxKind::Cannon, tank.pos);
        // js heavyweapons.js:239: the howitzer shakes the camera a full `shake`
        if let Some(s) = shake.as_deref_mut() {
            s.kick(cfg.camera_shake.shake_m);
        }
        if let Some(b) = battle.as_deref_mut() {
            b.hear(NoiseKind::Gun, tank.pos);
        }
        return;
    }
    if kind == "wire" || kind == "seeker" {
        // step G: the missiles, their own, refilled each stage (missile_racks cleared at its start)
        let w = cat.weapon(&lo.weapon);
        // each missile weapon its own (the wire-guided's 6, the seeker's 8), kept while the other is mounted
        let left = match h.missile_racks.iter().find(|(id, _)| *id == lo.weapon) {
            Some(&(_, n)) => n,
            None => {
                let n = w.map_or(0, |w| w.ammo);
                h.missile_racks.push((lo.weapon.clone(), n));
                n
            }
        };
        // the director's trial: with no round limit the missiles are never spent, each waits for its reload
        let free = h.free;
        let left = if free { left.max(1) } else { left };
        h.missiles = if free { None } else { Some(left) };
        let seeker = kind == "seeker";
        let ready = gun.reload <= 0.0 && left > 0;
        let home = if seeker {
            // the body under the mouse, the left button held on it till the lock
            let under = h.mouse.and_then(|p| {
                hulls.as_deref().and_then(|hl| {
                    hl.marks.iter().filter(|m| m.id < super::hittable::PROP_BASE && m.pos.distance(p.xz()) < m.rad + SEEK_GRACE_M).min_by(|a, b| a.pos.distance(p.xz()).total_cmp(&b.pos.distance(p.xz()))).map(|m| m.id)
                })
            });
            let lock_s = w.map_or(2.5, |w| w.at_or("lock_s", lvl, 2.5));
            h.seek_need = lock_s;
            let (id, t, done) = seek_step(h.seek, h.seek_t, under, h.held && ready, lock_s, dt);
            (h.seek, h.seek_t) = (id, t);
            if !done {
                return;
            }
            id
        } else {
            if !(h.held && ready && !h.wire_on) {
                if h.held && left == 0 && h.t - h.why_t > HOW_SAY_S {
                    h.why_t = h.t;
                    if let Some(b) = battle.as_deref_mut() {
                        b.say("Equipaggio", "Missili finiti per questa tappa.");
                    }
                }
                return;
            }
            None
        };
        (h.seek, h.seek_t) = (None, 0.0);
        let Some(aim) = sight.aim else { return };
        let off = cfg.gun.muzzle_ahead_m + barrel;
        let m = Vec3::new(tank.pos.x + tank.turret_yaw.sin() * off, tank.vy + tank.lift_m + cfg.gun.muzzle_y_m, tank.pos.y + tank.turret_yaw.cos() * off);
        // from its tube (the model's FX.launch.N), the tubes in turn
        let m = h.fx_points.nth(&lo.weapon, "FX.launch", if free { gun.shots as usize } else { left as usize }, m);
        let speed = cfg.gun.shell_speed;
        let d = (aim.p - m).xz().normalize_or(Vec2::new(tank.turret_yaw.sin(), tank.turret_yaw.cos()));
        let vel = Vec3::new(d.x, 0.15, d.y).normalize() * speed;
        let turn = if seeker { w.map_or(2.0, |w| w.at_or("turn", lvl, 2.0)) } else { hc.wire_turn };
        let life = cfg.gun.range_m / speed.max(1.0) * 1.8 + 1.0;
        commands.spawn(HeavyRound { cloud: None, wire: !seeker, lay: None, pos: m, vel, g: 0.0, dmg: cfg.gun.damage, blast: cfg.gun.blast_m, bld_k: 1.0, from: m, to: aim.p, life, ground_k: 1.0, column: false, home, turn, shot: Some((DType::Heat, cfg.gun.pen_mm)) });
        if free {
            gun.shots += 1;
        } else {
            h.missiles = Some(left - 1);
            if let Some(r) = h.missile_racks.iter_mut().find(|(id, _)| *id == lo.weapon) {
                r.1 = left - 1;
            }
        }
        h.wire_on = !seeker;
        if !seeker {
            h.wire_pts.clear();
        }
        gun.reload = cfg.gun.reload_s;
        gun.recoil = 0.3;
        fx.muzzle(&cfg.fx, m, SALVO_MUZZLE);
        let back = Vec3::new(tank.turret_yaw.sin(), 0.0, tank.turret_yaw.cos());
        let from = h.fx_points.get("FX.exhaust").filter(|_| h.fx_points.weapon == lo.weapon).map_or(m - back * EXHAUST_BACK_M * 0.5, |e| e.0);
        exhaust_look(&mut h, &cfg, &mut fx, from, back);
        hear(SfxKind::Rpg, tank.pos);
        if let Some(b) = battle.as_deref_mut() {
            b.hear(NoiseKind::Gun, tank.pos);
            if seeker {
                b.say("Equipaggio", "Agganciato: missile in volo.");
            }
        }
        return;
    }
    h.colpi = gun.ammo.iter().sum();
    if kind == "mortar" || kind == "mines" || kind == "gas" {
        // step F: the mortar's very high arc on a point seen, on the move too; the mine layer's canister anywhere in
        // range, laying its field where it lands
        let w = cat.weapon(&lo.weapon);
        let min = w.map_or(0.0, |w| w.min_m);
        let range = cfg.gun.range_m;
        let mines = kind == "mines" || kind == "gas";
        let gas = kind == "gas";
        h.why = how_blocked(sight.aim.as_ref(), min, range, true, |p| mines || fog.as_deref().is_none_or(|f| f.seen_at(p.xz())));
        if !(h.held && gun.reload <= 0.0) {
            return;
        }
        if let Some(why) = h.why {
            if h.t - h.why_t > HOW_SAY_S {
                h.why_t = h.t;
                if let Some(b) = battle.as_deref_mut() {
                    b.say("Equipaggio", &why.say(min, range));
                }
            }
            return;
        }
        let Some(aim) = sight.aim else { return };
        let g = &mut *gun;
        let Some(k) = spend_colpo(&mut g.ammo, &mut g.loaded, cfg.gun.counted()) else {
            gun.reload = cfg.gun.dry_reload_s;
            if let Some(b) = battle.as_deref_mut() {
                b.say("Equipaggio", "Colpi finiti.");
            }
            return;
        };
        let off = cfg.gun.muzzle_ahead_m + barrel;
        let m = Vec3::new(tank.pos.x + tank.turret_yaw.sin() * off, tank.vy + tank.lift_m + cfg.gun.muzzle_y_m, tank.pos.y + tank.turret_yaw.cos() * off);
        // the mine layer's tubes in turn (FX.launch.N), the mortar's and the gas cannon's muzzle (FX.muzzle)
        let m = if mines { h.fx_points.nth(&lo.weapon, "FX.launch", gun.shots as usize, m) } else { h.fx_points.nth(&lo.weapon, "FX.muzzle", 0, m) };
        // the gun's own scatter, as a shell's
        let r = gun.spread * aim.dist;
        let (ang, rr) = (h.roll() * std::f32::consts::TAU, h.roll().sqrt() * r);
        let (tx, tz) = (aim.p.x + ang.cos() * rr, aim.p.z + ang.sin() * rr);
        let to = Vec3::new(tx, map.height_at(tx, tz), tz);
        let d = (to - m).xz().length();
        let (t, g) = if gas {
            hc.gas_arc(d, cfg.gun.shell_speed)
        } else if mines {
            hc.mines_arc(d)
        } else {
            hc.mortar_arc(d)
        };
        let lay = (mines && !gas).then(|| Lay { n: hc.mines_n as u32, r: w.map_or(6.0, |w| w.at_or("field_r_m", lvl, 6.0)), dmg: cfg.gun.damage, pen: cfg.gun.pen_mm });
        let dmg = cfg.gun.damage * cfg.shell.get(k).map_or(1.0, |d| d.damage_k);
        commands.spawn(HeavyRound { cloud: gas.then_some(h.gas_on), wire: false, lay, pos: m, vel: lob(m, to, t, g), g, dmg, blast: cfg.gun.blast_m, bld_k: 1.0, from: m, to, life: t + ROUND_EXTRA_S, ground_k: 1.0, column: !mines, home: None, turn: 0.0, shot: None });
        gun.reload = cfg.gun.reload_s;
        gun.recoil = if mines { 0.3 } else { 0.6 };
        gun.spread += cfg.gun.spread_fire * cfg.gun.spread_k;
        fx.muzzle(&cfg.fx, m, if mines { 0.7 } else { 1.3 });
        hear(if mines { SfxKind::Rpg } else { SfxKind::Cannon }, tank.pos);
        if let Some(b) = battle.as_deref_mut() {
            b.hear(NoiseKind::Gun, tank.pos);
        }
        return;
    }
    if kind == "flame" {
        // the fuel comes back once the stream has rested; an emptied tank waits for `flamer_restart` of it (the
        // director 2026-12-18: it fired «a raffica, non a getto continuo»)
        let full = hc.flamer_fuel;
        let fuel = *h.fuel.get_or_insert(full);
        if h.t - h.flame_t > hc.flamer_wait {
            h.fuel = Some((fuel + hc.flamer_regen * dt).min(full));
        }
        if h.flame_dry && h.fuel.unwrap_or(full) >= full * hc.flamer_restart {
            h.flame_dry = false;
        }
        if !h.held || h.flame_dry {
            return;
        }
        let Some(aim) = sight.aim else { return };
        let fuel = h.fuel.unwrap_or(full);
        if fuel <= 0.0 {
            h.flame_dry = true;
            return;
        }
        // a stream, every step: not the gun's reload (the Arma principale's levels keep every gun at 0.3 s or more)
        let step = dt;
        h.fuel = Some((fuel - step).max(0.0));
        h.flame_t = h.t;
        // from the turret's ring (an arm's, on the mech) to the point aimed at, where the sight's ring lies (the director,
        // 2026-12-28): it comes down there, never past the range (the director: «fisso a un punto davanti al mezzo»)
        let from = tank.pivot();
        let to = aim.p.xz() - from;
        let yaw = to.x.atan2(to.y);
        let reach = {
            let w = &map.world;
            flame_reach(from, tank.vy + FLAME_Y_M, yaw, to.length().clamp(FLAME_FROM_M, cfg.gun.range_m), |p| solid_at(w, water, vm, p) == Some(true))
        };
        let half = hc.flamer_cone.to_radians().min((hc.flamer_half_m / reach.max(1.0)).atan());
        let amt = cfg.gun.damage * step;
        // whoever stands in it burns, ours too, and the men in it keep their heads down
        if let (Some(b), Some(i)) = (battle.as_deref_mut(), inf.as_deref_mut()) {
            let mut caught = Vec::new();
            for (s, q) in i.squads.iter().enumerate() {
                for (n, m) in q.soldiers.iter().enumerate().filter(|(_, m)| m.alive() && !m.inside()) {
                    if in_flame(from, yaw, reach, half, m.pos, 0.0) {
                        caught.push((s, n));
                    }
                }
            }
            for (s, n) in caught {
                if let Some(m) = i.squads.get_mut(s).and_then(|q| q.soldiers.get_mut(n)) {
                    m.sup = (m.sup + cfg.ai.sup.gain(cfg.ai.sup.mg, m.cover)).min(100.0);
                    m.sup_quiet = 0.0;
                }
                burn_man(&cfg, b, i, s, n, amt, tank.pos);
            }
        }
        if let Some(hl) = hulls.as_deref_mut() {
            let d = Vec3::new(yaw.sin(), 0.0, yaw.cos());
            let hit: Vec<(u32, Vec3)> = hl.marks.iter().filter(|v| v.id < super::hittable::PROP_BASE && in_flame(from, yaw, reach, half, v.pos, v.rad)).map(|v| (v.id, Vec3::new(v.pos.x, v.y + 1.0, v.pos.y))).collect();
            for (id, at) in hit {
                let own = OwnHit { damage: amt, pen: 0.0, dtype: DType::Fire, stun_s: 0.0 };
                hl.bursts.push(Burst { at, on: Some(id), vel: d * RAIL_SPEED, range: (at.xz() - from).length(), pierce: false, dmg: None, blast: None, horde: false, shot: None, shock: None, own: Some(own) });
            }
        }
        let end = Vec3::new(from.x + yaw.sin() * reach, 0.0, from.y + yaw.cos() * reach);
        let end = Vec3::new(end.x, map.height_at(end.x, end.z) + 0.5, end.z);
        if h.t - h.ign_t > hc.flamer_ignite {
            h.ign_t = h.t;
            // the fuel splashes round where it comes down and soaks the ground: held on a spot, the pools there
            // burn longer and bigger (fire.rs `napalm`)
            let sp = hc.flamer_splash_m;
            let (a, r) = (h.roll() * std::f32::consts::TAU, h.roll().sqrt() * sp);
            let (b, q) = (a + std::f32::consts::PI * (0.6 + 0.8 * h.roll()), h.roll().sqrt() * sp);
            for (x, z) in [(end.x, end.z), (end.x + a.cos() * r, end.z + a.sin() * r), (end.x + b.cos() * q, end.z + b.sin() * q)] {
                fires.napalm(&map, &cfg.fire, x, z, hc.flamer_pool_s, hc.flamer_pool_max_s, hc.flamer_pool_grow, hc.flamer_pool_max);
            }
            let (burn, _) = super::fire::burn_tables(&map);
            fires.ignite(&map, &burn, &cfg.fire, end, FLAME_IGNITE_R);
        }
        let off = cfg.gun.muzzle_ahead_m + barrel;
        let m = Vec3::new(from.x + yaw.sin() * off, tank.vy + tank.lift_m + cfg.gun.muzzle_y_m, from.y + yaw.cos() * off);
        let m = h.fx_points.nth(&lo.weapon, "FX.muzzle", 0, m);
        flame_look(&mut h, &cfg, &mut fx, m, end, yaw);
        if let Some(b) = battle.as_deref_mut() {
            b.hear(NoiseKind::Gun, tank.pos);
        }
        return;
    }
    if kind == "laser" {
        let held = h.held && sight.aim.is_some();
        let st = h.laser_step(held, hc.laser_heat_s(lvl), hc.laser_cool, hc.laser_unlock, dt);
        if st.locked
            && let Some(b) = battle.as_deref_mut()
        {
            b.say("Equipaggio", "Laser surriscaldato: aspetta che si raffreddi.");
        }
        let heat_at = Vec3::new(tank.pos.x - tank.turret_yaw.sin() * LASER_HEAT_BACK_M, tank.vy + tank.lift_m + cfg.gun.muzzle_y_m + LASER_HEAT_UP_M, tank.pos.y - tank.turret_yaw.cos() * LASER_HEAT_BACK_M);
        let heat_at = h.fx_points.get("FX.heat").filter(|_| h.fx_points.weapon == lo.weapon).map_or(heat_at, |p| p.0);
        radiator_look(&mut h, &cfg, &mut fx, heat_at);
        let Some(aim) = sight.aim.filter(|_| st.fire) else { return };
        let off = cfg.gun.muzzle_ahead_m + barrel;
        let pv = tank.pivot();
        let m0 = Vec3::new(pv.x + tank.turret_yaw.sin() * off, tank.vy + tank.lift_m + cfg.gun.muzzle_y_m, pv.y + tank.turret_yaw.cos() * off);
        let d = (aim.p - m0).normalize_or(Vec3::Z);
        // the beam drawn out of the model's muzzle (FX.muzzle), traced from the fixed one
        let look0 = h.fx_points.nth(&lo.weapon, "FX.muzzle", 0, m0);
        let side = Vec3::new(tank.turret_yaw.cos(), 0.0, -tank.turret_yaw.sin());
        let offs: &[f32] = if lvl >= 3 { &[-0.5, 0.5] } else { &[0.0] };
        let share = if offs.len() > 1 { LASER_TWIN_SHARE } else { 1.0 };
        let men = raiders(&cfg.infantry, inf.as_deref());
        let marks: Vec<Mark> = hulls.as_deref().map(|hl| hl.marks.clone()).unwrap_or_default();
        let fire_spots: Vec<Vec3> = fires.list.iter().filter(|f| f.voxel.is_none() && f.until > fires.t).map(|f| f.at).collect();
        let mut cut_any = false;
        for (slot, o) in offs.iter().enumerate() {
            let m = m0 + side * o * hc.laser_twin;
            let (end, tgt, solid) = {
                let w = &map.world;
                laser_reach(m, d, cfg.gun.range_m, |p| solid_at(w, water, vm, p), &marks, &men)
            };
            let b = m + d * end;
            let dim = laser_dimmed(m, b, fire_spots.iter().copied());
            let att = if dim { hc.laser_through(lvl) } else { 1.0 };
            match tgt {
                Some(t) => {
                    let k = h.burn_k(t, hc.laser_build * if lvl >= 2 { hc.laser_l2 } else { 1.0 }, hc.laser_build_max, dt);
                    let amt = cfg.gun.damage * k * dt * att * share;
                    match t {
                        Tgt::Body(id) => {
                            if let Some(hl) = hulls.as_deref_mut() {
                                let own = OwnHit { damage: amt, pen: cfg.gun.pen_mm * k * att, dtype: DType::Heat, stun_s: 0.0 };
                                hl.bursts.push(Burst { at: b, on: Some(id), vel: d * RAIL_SPEED, range: end, pierce: false, dmg: None, blast: None, horde: false, shot: None, shock: None, own: Some(own) });
                            }
                        }
                        Tgt::Man(s, n) => {
                            if let (Some(bt), Some(i)) = (battle.as_deref_mut(), inf.as_deref_mut()) {
                                burn_man(&cfg, bt, i, s, n, amt, tank.pos);
                            }
                        }
                    }
                }
                None if solid => {
                    let c = b + d * LASER_CUT_IN;
                    let key = c.floor().as_ivec3();
                    let cut = &mut h.cut[slot];
                    if cut.0 == key {
                        cut.1 += dt * att;
                    } else {
                        *cut = (key, 0.0);
                    }
                    if cut.1 >= hc.laser_cut {
                        cut.1 = 0.0;
                        gone.clear();
                        let map = &mut *map;
                        he_sphere(&mut map.world, &map.props, &cfg.damage, c / vm, LASER_CUT_R / vm, strength(&cfg.damage, LASER_CUT_DMG), &mut gone);
                        debris.spawn(&cfg.debris, &gone, c, vm);
                        blasts.write(super::Blast { at: c, radius_m: LASER_CUT_R, pierce: false });
                        cut_any = true;
                    }
                }
                None => {}
            }
            if (solid || tgt.is_some()) && h.t - h.ign_t > hc.laser_ignite {
                h.ign_t = h.t;
                let (burn, _) = super::fire::burn_tables(&map);
                fires.ignite(&map, &burn, &cfg.fire, b, LASER_IGNITE_R);
            }
            laser_look(&mut h, &hc, &cfg, &mut fx, (look0 + (m - m0), b, d), tgt.is_some(), solid, dim, att);
        }
        if cut_any {
            map.world.commit(cfg.world.skip_boxes_per_commit);
        }
        return;
    }
    if kind == "arc" {
        // step H: a bolt to the foe nearest the mouse, jumping on from foe to foe; men burnt, vehicles stunned
        if !(h.held && gun.reload <= 0.0) {
            return;
        }
        let w = cat.weapon(&lo.weapon);
        let n = w.map_or(3.0, |w| w.at_or("arc_n", lvl, 3.0)) as usize;
        let jump = w.map_or(8.0, |w| w.at_or("arc_jump_m", lvl, 8.0));
        let men = raiders(&cfg.infantry, inf.as_deref());
        let marks: Vec<Mark> = hulls.as_deref().map(|hl| hl.marks.iter().filter(|m| m.id < super::hittable::PROP_BASE).cloned().collect()).unwrap_or_default();
        let mut pts: Vec<Vec3> = men.iter().map(|u| u.at).collect();
        pts.extend(marks.iter().map(|m| Vec3::new(m.pos.x, m.y + m.aim, m.pos.y)));
        let mouse = h.mouse.or(sight.aim.as_ref().map(|a| a.p)).map_or(tank.pos, |p| p.xz());
        let chain = arc_chain(tank.pos, mouse, &pts, cfg.gun.range_m, hc.arc_pick_m, n, jump);
        if chain.is_empty() {
            if h.t - h.why_t > HOW_SAY_S {
                h.why_t = h.t;
                if let Some(b) = battle.as_deref_mut() {
                    b.say("Equipaggio", &format!("Nessun nemico vicino al mirino entro {:.0} m.", cfg.gun.range_m));
                }
            }
            return;
        }
        let off = cfg.gun.muzzle_ahead_m + barrel;
        let m = Vec3::new(tank.pos.x + tank.turret_yaw.sin() * off, tank.vy + tank.lift_m + cfg.gun.muzzle_y_m, tank.pos.y + tank.turret_yaw.cos() * off);
        let m = h.fx_points.nth(&lo.weapon, "FX.muzzle", gun.shots as usize, m);
        let mut from = m;
        fx.flash(&cfg.fx, m, BOLT_MUZZLE.0, BOLT_MUZZLE.1, RAIL_FLASH_COL);
        for &i in &chain {
            let at = pts[i];
            bolt_look(&mut h, &cfg, &mut fx, from, at);
            if i < men.len() {
                fx.flash(&cfg.fx, at, BOLT_MAN_GLOW.0, BOLT_MAN_GLOW.1, BOLT_MAN_GLOW.2);
                if let (Some(b), Some(inf)) = (battle.as_deref_mut(), inf.as_deref_mut()) {
                    b.blast(&cfg.ai, inf, at, MAN_HIT_R, cfg.gun.damage, tank.pos);
                }
            } else if let Some(hl) = hulls.as_deref_mut() {
                let own = OwnHit { damage: 0.0, pen: 0.0, dtype: DType::He, stun_s: hc.arc_stun_s };
                let (id, until) = (marks[i - men.len()].id, h.t + hc.arc_stun_s);
                h.stunned.retain(|s| s.0 != id);
                h.stunned.push((id, until));
                hl.bursts.push(Burst { at, on: Some(marks[i - men.len()].id), vel: (at - from).normalize_or(Vec3::Z), range: (at - from).length(), pierce: false, dmg: None, blast: None, horde: false, shot: None, shock: None, own: Some(own) });
            }
            from = at;
        }
        hear(SfxKind::Cannon, tank.pos);
        if let Some(b) = battle.as_deref_mut() {
            b.hear(NoiseKind::Gun, tank.pos);
        }
        gun.reload = cfg.gun.reload_s;
        gun.recoil = 0.2;
        return;
    }
    if kind != "rail" {
        return;
    }
    let held = h.held;
    match h.rail_step(held, gun.reload <= 0.0, hc.rail_charge_s(lvl, still), hc.rail_hold, hc.rail_min, sight.aim.is_some(), dt) {
        RailStep::Wait => {
            if held && h.charge > 0.0 {
                let off = cfg.gun.muzzle_ahead_m + barrel;
                let (fwd, y) = (Vec3::new(tank.turret_yaw.sin(), 0.0, tank.turret_yaw.cos()), tank.vy + tank.lift_m + cfg.gun.muzzle_y_m);
                // the two rails' muzzles (FX.muzzle, FX.muzzle.2): the arcs jump between them, back along the barrel
                let rails = h.fx_points.numbered(&lo.weapon, "FX.muzzle");
                let (c, side, fwd) = match rails.as_slice() {
                    [a, b, ..] => ((a.0 + b.0) * 0.5 - a.1 * off, (b.0 - a.0) * 0.5, a.1),
                    _ => (Vec3::new(tank.pos.x, y, tank.pos.y), Vec3::new(fwd.z, 0.0, -fwd.x) * RAIL_CHARGE_GAP_M, fwd),
                };
                charge_look(&mut h, &cfg, &mut fx, c, fwd, off, side);
            }
        }
        RailStep::Overheat => {
            gun.reload = cfg.gun.reload_s * 0.5;
            if let Some(b) = battle.as_deref_mut() {
                b.say("Equipaggio", "Condensatori surriscaldati: carica persa!");
            }
        }
        RailStep::Fire(c) => {
            let Some(aim) = sight.aim else { return };
            hear(SfxKind::Cannon, tank.pos);
            // js heavyweapons.js:150: the rail gun, 0.8 of it
            if let Some(s) = shake.as_deref_mut() {
                s.kick(cfg.camera_shake.shake_m * 0.8);
            }
            let off = cfg.gun.muzzle_ahead_m + barrel;
            let pv = tank.pivot();
            let m = Vec3::new(pv.x + tank.turret_yaw.sin() * off, tank.vy + tank.lift_m + cfg.gun.muzzle_y_m, pv.y + tank.turret_yaw.cos() * off);
            let r = gun.spread * aim.dist * 0.5;
            let (ang, rr) = (h.roll() * std::f32::consts::TAU, h.roll().sqrt() * r);
            let to = Vec3::new(aim.p.x + ang.cos() * rr, aim.p.y, aim.p.z + ang.sin() * rr);
            let d = (to - m).normalize_or(Vec3::Z);
            let range = cfg.gun.range_m * (0.5 + 0.5 * c);
            // the sheet (production/piano-armi.md H): 150 → 900 and 80 → 300 mm over the charge; the long rails gone
            let power = hc.rail_pierce * c;
            let base = cat.weapon(&lo.weapon).map_or(cfg.gun.damage, |w| w.damage).max(1.0);
            let dmg = cfg.gun.damage * rail_at(c, hc.rail_dmg_from / base, 1.0);
            let pen = rail_at(c, hc.rail_pen_from, cfg.gun.pen_mm);
            let men = raiders(&cfg.infantry, inf.as_deref());
            let marks: Vec<Mark> = hulls.as_deref().map(|hl| hl.marks.clone()).unwrap_or_default();
            let tr = {
                let w = &map.world;
                rail_trace(m, d, range, power, hc.rail_veh_cost, |p| solid_at(w, water, vm, p), &marks, &men)
            };
            // The tunnel through what it crossed (js blastVoxels with an AP hit), its chips and the collapses.
            let k = strength(&cfg.damage, dmg);
            for &p in &tr.bores {
                gone.clear();
                let map = &mut *map;
                he_sphere(&mut map.world, &map.props, &cfg.damage, p / vm, hc.rail_bore / vm, k, &mut gone);
                debris.spawn(&cfg.debris, &gone, p, vm);
                blasts.write(super::Blast { at: p, radius_m: hc.rail_bore, pierce: true });
            }
            if !tr.bores.is_empty() {
                map.world.commit(cfg.world.skip_boxes_per_commit);
            }
            // Every body on the line takes the full hit through any plate.
            if let Some(hl) = hulls.as_deref_mut() {
                for &(id, at, n) in &tr.bodies {
                    let own = OwnHit { damage: rail_after(dmg, n, hc.rail_keep), pen: rail_after(pen, n, hc.rail_keep), dtype: DType::Ap, stun_s: 0.0 };
                    hl.bursts.push(Burst { at, on: Some(id), vel: d * RAIL_SPEED, range: (at - m).length(), pierce: true, dmg: None, blast: None, horde: false, shot: None, shock: None, own: Some(own) });
                }
            }
            if let (Some(b), Some(i)) = (battle.as_deref_mut(), inf.as_deref_mut()) {
                for &(s, n, x) in &tr.men {
                    let Some(man) = i.squads.get(s).and_then(|q| q.soldiers.get(n)) else { continue };
                    let at = Vec3::new(man.pos.x, man.y + MAN_CHEST_M, man.pos.y);
                    b.blast(&cfg.ai, i, at, MAN_HIT_R, rail_after(dmg, x, hc.rail_keep), tank.pos);
                }
                // The flash: the raiders round the tank know where it is (js revealTank).
                b.hear(NoiseKind::Gun, tank.pos);
            }
            let look = h.fx_points.mid(&lo.weapon, "FX.muzzle", m);
            let end = drawn_end(look, m, to, d, tr.end);
            rail_look(&mut h, &cfg, &mut fx, look, end, &tr.bores);
            gun.reload = cfg.gun.reload_s;
            gun.recoil = 1.0;
            gun.spread += cfg.gun.spread_fire * cfg.gun.spread_k;
        }
    }
}

/// Each fixed step: the heavy rounds fly; one that meets the ground or a body bursts there (js combat.js `explode` with
/// the howitzer's `groundR`, `bldK`): its crater, its chips, its blast on the raiders and on the bodies round it, its
/// fireball and a tall column of dust.
#[allow(clippy::too_many_arguments)]
pub fn fly_heavy(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    time: Res<Time>,
    (mut map, mut debris, mut fx, mut blasts): Strike,
    (mut battle, mut inf, mut hulls, _): Foes,
    mut gone: Local<Vec<(IVec3, u8)>>,
    (tanks, mut mines): (Query<&Tank>, Option<ResMut<super::minefield::Mines>>),
    (mut heavy, hcfg, controls, mut actives, mut arms): (ResMut<Heavy>, Option<Res<HeavyCfg>>, Res<PlayerControls>, Option<ResMut<super::active::Actives>>, Option<ResMut<super::mech::MechArms>>),
    mut q: Query<(Entity, &mut HeavyRound, Option<&mut super::infantry::FiredBy>, Has<super::mech::ArmShell>)>,
) {
    let dt = time.delta_secs();
    let vm = map.voxel_m;
    let mut burst_any = false;
    // the wires, the tank's (the mech's left arm's) and the mech's right arm's: a missile flying, and where it is
    let mut wires: [(bool, Option<Vec3>); 2] = [(false, None); 2];
    for (e, mut r, mut by, arm) in &mut q {
        r.life -= dt;
        // a man's rocket leaving his hands: drawn from his tube's muzzle, the gap to its flight closing; none of its
        // trail while still in them (crate::horde::fire::Show)
        if let Some(b) = by.as_deref_mut()
            && !b.show.held
        {
            b.show.off *= 1.0 - (dt / crate::horde::fire::SHOW_CLOSE_S).min(1.0);
        }
        let drawn = by.as_deref().map_or(Vec3::ZERO, |b| b.show.off);
        let in_hands = by.as_deref().is_some_and(|b| b.show.held);
        // a powered missile (step G): the wire's steers to the mouse, the seeker's to its body (below); both cruise
        // low over the ground and climb over what stands ahead
        if r.g == 0.0 {
            let goal = if r.wire {
                wires[usize::from(arm)].0 = true;
                // a metre over the ground under the cross; on a man or a vehicle, the point itself
                controls.mouse.map(|p| p + Vec3::Y * (1.0 - (p.y - map.height_at(p.x, p.z)).clamp(0.0, 1.0)))
            } else {
                r.home.and_then(|id| hulls.as_deref().and_then(|hl| hl.marks.iter().find(|m| m.id == id)).map(|m| Vec3::new(m.pos.x, m.y + m.aim, m.pos.y)))
            }
            .unwrap_or(r.to + Vec3::Y);
            if r.wire {
                let (pos, vel, turn) = (r.pos, r.vel, r.turn);
                r.vel = steer(vel, pos, goal.xz(), turn, dt);
                // its own arm's wire; none for a missile whose arm has changed weapon meanwhile
                let own = if arm { arms.as_deref_mut().filter(|a| a.kind.is_some()).map(|a| &mut a.heavy) } else { Some(&mut *heavy) };
                if let (Ok(t), Some(heavy)) = (tanks.single(), own) {
                    let spool = heavy.fx_points.get("FX.wire").map_or(Vec3::new(t.pos.x, t.vy + 2.0, t.pos.y), |w| w.0);
                    let now = heavy.t;
                    if heavy.wire_pts.is_empty() {
                        heavy.wire_pts.push((spool, map.height_at(spool.x, spool.z), now));
                    }
                    // the wire runs out of the tank: its first point where the launcher is now
                    heavy.wire_pts[0].0 = spool;
                    if heavy.wire_pts.last().is_some_and(|w| w.0.distance(r.pos) > WIRE_STEP_M) {
                        heavy.wire_pts.push((r.pos, map.height_at(r.pos.x, r.pos.z), now));
                    }
                    wires[usize::from(arm)].1 = Some(r.pos);
                }
            }
            let speed = r.vel.length().max(1.0);
            let ground = map.height_at(r.pos.x, r.pos.z);
            let (cruise, share) = hcfg.as_deref().map_or((2.0, 0.6), |c| (c.missile_cruise, c.missile_climb));
            let near = (goal.xz() - r.pos.xz()).length() < 6.0;
            let want = if near { goal.y } else { (ground + cruise).max(goal.y.min(ground + cruise * 3.0)) };
            let ahead = r.pos + Vec3::new(r.vel.x, 0.0, r.vel.z).normalize_or_zero() * 3.0;
            let av = (ahead / vm).floor().as_ivec3();
            let blocked = !near && map.world.in_bounds(av.x, av.y, av.z) && map.world.get(av.x, av.y, av.z).0 != 0;
            let vy = climb(r.pos.y, want, blocked, speed, share);
            let hz = r.vel.xz().normalize_or_zero() * (speed * speed - vy * vy).max(0.0).sqrt();
            r.vel = Vec3::new(hz.x, vy, hz.y);
        }
        // a guided rocket steers to the vehicle it was marked on (js combat.js, iteration 105), and so the seeker
        if let Some(t) = r.home.and_then(|id| hulls.as_deref().and_then(|hl| hl.marks.iter().find(|m| m.id == id)).map(|m| m.pos)) {
            let to = (t - r.pos.xz()).normalize_or_zero();
            let hs = r.vel.xz().length();
            let k = (r.turn * dt).min(1.0);
            let v = r.vel.xz() + (to * hs - r.vel.xz()) * k;
            r.vel.x = v.x;
            r.vel.z = v.y;
        }
        let n = ((r.vel.length() * dt) / ROUND_STEP_M).ceil().max(1.0) as usize;
        let sdt = dt / n as f32;
        let from = r.pos;
        let mut hit: Option<(Vec3, Option<u32>)> = None;
        for _ in 0..n {
            let g = r.g;
            r.vel.y -= g * sdt;
            let d = r.vel * sdt;
            let p = r.pos + d;
            let v = (p / vm).floor().as_ivec3();
            // off the map's sides it is gone; above the world's top it flies on
            if !map.world.in_bounds(v.x, 0, v.z) || p.y < -1.0 {
                r.life = 0.0;
                break;
            }
            // a pulse shield's dome (ours or a Rats hull's): fired from outside it stops on the skin, no burst
            if battle.as_deref_mut().is_some_and(|b| b.dome_cut(r.pos, p)) {
                r.life = 0.0;
                break;
            }
            // a body it passes through on the way down
            if let Some(mk) = hulls.as_deref().and_then(|hl| hl.marks.iter().find(|mk| mk.pos.distance_squared(p.xz()) < mk.rad * mk.rad && p.y > mk.y - 0.2 && p.y < mk.y + mk.top)) {
                hit = Some((p, Some(mk.id)));
                break;
            }
            if map.world.in_bounds(v.x, v.y, v.z) && map.world.get(v.x, v.y, v.z).0 != 0 {
                hit = Some((r.pos, None));
                break;
            }
            r.pos = p;
        }
        // its trail (js projTrail): a pale one off a salvo's rocket, a thin one off a howitzer's shell, a puff every
        // metre or so of the way it flew this frame
        if r.pos != from && !in_hands {
            let guided = r.g == 0.0;
            let kind = match (r.cloud, r.column) {
                (Some(true), _) => super::fx::Trail::Gas,
                (_, true) => super::fx::Trail::Howitzer,
                _ if guided => super::fx::Trail::Rocket,
                _ => super::fx::Trail::Salvo,
            };
            // a missile's or a rocket's motor glows behind it
            if r.cloud.is_none() && !r.column && r.lay.is_none() {
                let tail = r.pos + drawn - r.vel.normalize_or_zero() * MOTOR_BACK_M;
                fx.flash(&cfg.fx, tail, MOTOR_GLOW.0, MOTOR_GLOW.1, MOTOR_GLOW.2);
            }
            let n = (from.distance(r.pos) / TRAIL_STEP_M).ceil().clamp(1.0, 8.0) as usize;
            for k in 1..=n {
                fx.trail(&cfg.fx, from.lerp(r.pos, k as f32 / n as f32) + drawn, kind, false, false);
            }
        }
        let Some((at, on)) = hit else {
            if r.life <= 0.0 {
                commands.entity(e).despawn();
            }
            continue;
        };
        commands.entity(e).despawn();
        // the gas cannon's shell opens its cloud where it lands (step H): smoke into the systems' clouds, gas ours
        if let Some(is_gas) = r.cloud {
            if let Some(c) = hcfg.as_deref() {
                let at2 = at.xz();
                let (born, until) = (heavy.t, heavy.t + c.gas_s);
                heavy.gas.push(GasCloud { at: at2, r: c.gas_r, until, born, y: at.y, gas: is_gas });
                if !is_gas && let Some(a) = actives.as_deref_mut() {
                    let until = a.t + c.gas_s;
                    a.clouds.push(super::active::Cloud { at: at2, r: c.gas_r, until });
                }
                cloud_burst(&mut heavy, &cfg, &mut fx, at, is_gas);
            }
            if let Some(b) = battle.as_deref_mut() {
                b.say("Equipaggio", if is_gas { "Nube di gas a terra." } else { "Cortina di fumo a terra." });
            }
            continue;
        }
        // a mine layer's canister lays its field where it lands: our mines, marked on the ground (step F)
        if let Some(l) = r.lay {
            let turn = (at.x * 12.9898 + at.z * 78.233).sin() * std::f32::consts::PI;
            if let Some(ms) = mines.as_deref_mut() {
                for p in lay_mines(at.xz(), l.n, l.r, turn) {
                    ms.mines.push(super::minefield::Mine::ours(p, l.dmg, l.pen));
                }
            }
            fx.blast(&cfg.fx, at, 0.6);
            if let Some(b) = battle.as_deref_mut() {
                b.say("Equipaggio", &format!("Campo minato posato: {} mine.", l.n));
            }
            continue;
        }
        gone.clear();
        {
            let map = &mut *map;
            // its charge the one that digs its crater of today (production/piano-armi.md C2, until steps F-H)
            super::gunnery::blast_crater(map, &cfg.damage, at, crate::world::damage::kg_for_ground_r(&cfg.damage, r.blast * r.ground_k), &mut gone);
        }
        debris.spawn(&cfg.debris, &gone, at, vm);
        fx.blast(&cfg.fx, at, r.blast);
        // a howitzer's shell throws up a tall column of dust (js combat.js `blastFx`)
        if r.column {
            fx.column(&cfg.fx, at);
        }
        blasts.write(super::Blast { at, radius_m: r.blast * r.ground_k, pierce: false });
        burst_any = true;
        if let Some(hl) = hulls.as_deref_mut() {
            hl.bursts.push(Burst { at, on, vel: r.vel, range: (at - r.from).xz().length(), pierce: false, dmg: Some(r.dmg), blast: Some(r.blast), horde: false, shot: r.shot, shock: None, own: None });
        }
        if let (Some(b), Some(i), Ok(t)) = (battle.as_deref_mut(), inf.as_deref_mut(), tanks.single()) {
            let c = &cfg.combat;
            b.blast(&cfg.ai, i, at, r.blast * c.blast_k, r.dmg * c.he_inf_k, t.pos);
        }
    }
    // each arm's own wire and stunned vehicles
    let hl = hulls.as_deref();
    let look = |h: &mut Heavy, (alive, head): (bool, Option<Vec3>)| {
        h.wire_on = alive;
        wire_look(h, head, dt);
        if !h.stunned.is_empty() {
            stun_look(h, |id| hl.and_then(|hl| hl.marks.iter().find(|m| m.id == id)).map(|m| (Vec3::new(m.pos.x, m.y, m.pos.y), m.rad, m.top)));
        }
    };
    look(&mut heavy, wires[0]);
    if let Some(a) = arms.as_deref_mut().filter(|a| a.kind.is_some()) {
        look(&mut a.heavy, wires[1]);
    }
    if burst_any {
        map.world.commit(cfg.world.skip_boxes_per_commit);
    }
}

/// Solid for a beam at `p` (metres): `None` off the map, else any voxel but air and water.
fn solid_at(w: &crate::world::brickmap::VoxelWorld, water: u8, vm: f32, p: Vec3) -> Option<bool> {
    let v = (p / vm).floor().as_ivec3();
    if p.y < -1.0 || !w.in_bounds(v.x, v.y, v.z) {
        return None;
    }
    let mat = w.get(v.x, v.y, v.z).0;
    Some(mat != 0 && mat != water)
}

/// The raiders alive, by their chests.
fn raiders(ic: &super::infantry::InfantryCfg, inf: Option<&Infantry>) -> Vec<ManAt> {
    let Some(i) = inf else { return Vec::new() };
    i.squads
        .iter()
        .enumerate()
        .filter(|(_, s)| s.side == Side::Raider)
        .flat_map(|(si, s)| s.soldiers.iter().enumerate().filter(|(_, m)| m.alive()).map(move |(mi, m)| ManAt { squad: si, man: mi, at: Vec3::new(m.pos.x, m.y + MAN_CHEST_M, m.pos.y), fig: super::gunnery::DrawnMan::of(ic, m) }))
        .collect()
}

/// The laser burning man `n` of squad `s` by `amt` (js `dmgTo` 'fire'): a burn short of his death takes his hit points
/// quietly, step by step; the one that kills him is a blast on his body, so the battle counts him and his band learns.
fn burn_man(cfg: &GameConfig, b: &mut Battle, i: &mut Infantry, s: usize, n: usize, amt: f32, tank_pos: Vec2) {
    let Some(m) = i.squads.get_mut(s).and_then(|q| q.soldiers.get_mut(n)) else { return };
    if m.hp - amt > 0.0 {
        m.hp -= amt;
        return;
    }
    let at = Vec3::new(m.pos.x, m.y + MAN_CHEST_M, m.pos.y);
    b.blast(&cfg.ai, i, at, MAN_HIT_R, amt.max(1.0), tank_pos);
}

/// A laser beam's look this step (js `laserBeam`): the rod (dull through smoke), a flash where it touches seven steps
/// in ten, sparks thrown back off what it burns (more off a unit), now and then a wisp of smoke.
#[allow(clippy::too_many_arguments)]
fn laser_look(h: &mut Heavy, hc: &HeavyCfg, cfg: &GameConfig, fx: &mut Fx, (m, b, d): (Vec3, Vec3, Vec3), unit: bool, solid: bool, dim: bool, att: f32) {
    use super::fx::{Kind, Puff};
    h.beams.push(Beam { a: m, b, col: if dim { LASER_DIM_COL } else { LASER_COL }, t: 0.0, life: LASER_LIFE, rod: Some(Rod { w: att, ..LASER_ROD }) });
    if h.roll() < 0.7 {
        fx.flash(&cfg.fx, b, LASER_FLASH.0, if unit { LASER_FLASH.1 } else { LASER_FLASH.2 } * att + 0.2, LASER_FLASH.3);
    }
    let ns = if solid || unit { (hc.laser_sparks * if unit { 1.0 } else { 0.5 } * att + h.roll() * 0.6).round() as usize } else { 0 };
    for _ in 0..ns {
        let (a, v) = (h.roll() * std::f32::consts::TAU, 2.0 + h.roll() * 5.0);
        let p = Puff {
            kind: Kind::Ember,
            at: Vec3::new(b.x - d.x * 0.2, b.y, b.z - d.z * 0.2),
            t: 0.0,
            life: 0.25 + h.roll() * 0.4,
            s: 0.07 + h.roll() * 0.06,
            rise: 0.4 + h.roll() * 1.6,
            col: 0,
            heat: 0.0,
            v: Vec2::new(a.cos() * v - d.x * 3.0, a.sin() * v - d.z * 3.0),
        };
        if fx.puffs.len() < cfg.fx.max {
            fx.puffs.push(p);
        }
    }
    if h.roll() < 0.2 && fx.puffs.len() < cfg.fx.max {
        fx.puffs.push(Puff { kind: Kind::Smoke, at: b, t: 0.0, life: 0.9, s: 0.35, rise: 1.2, col: 0x4a3a30, heat: 0.0, v: Vec2::ZERO });
    }
}

/// The laser's radiator this step (sheet m45): it glows red as the laser heats past [`LASER_GLOW_FROM`], and smokes
/// thick while locked, thin while only hot.
fn radiator_look(h: &mut Heavy, cfg: &GameConfig, fx: &mut Fx, at: Vec3) {
    use super::fx::{Kind, Puff};
    let hot = ((h.heat - LASER_GLOW_FROM) / (1.0 - LASER_GLOW_FROM)).clamp(0.0, 1.0);
    if hot > 0.0 && h.roll() < 0.5 {
        fx.flash(&cfg.fx, at, LASER_GLOW.0, LASER_GLOW.1 * hot, LASER_GLOW.2);
    }
    let (chance, life, s, rise, col) = LASER_VENT;
    let chance = if h.lock { chance } else { chance * 0.1 * hot };
    if h.roll() < chance && fx.puffs.len() < cfg.fx.max {
        let v = Vec2::new(h.roll() - 0.5, h.roll() - 0.5) * 0.6;
        fx.puffs.push(Puff { kind: Kind::Smoke, at, t: 0.0, life: life * (0.8 + h.roll() * 0.4), s, rise, col, heat: 0.4 * hot, v });
    }
}

/// The stream's look this step (js `napalmEmit`): the stream from the nozzle to where it comes down, drawn as a
/// burning jet by the plumes (presentation/plumes.rs), and now and then a spark off it.
fn flame_look(h: &mut Heavy, cfg: &GameConfig, fx: &mut Fx, m: Vec3, end: Vec3, yaw: f32) {
    use super::fx::{Kind, Puff};
    fx.jet(m, end);
    if h.roll() < 0.3 && fx.puffs.len() < cfg.fx.max {
        let f = h.roll();
        let at = m.lerp(end, f) + Vec3::Y * (f * (1.0 - f) * 1.6);
        let dir = Vec2::new(yaw.sin(), yaw.cos());
        fx.puffs.push(Puff { kind: Kind::Ember, at, t: 0.0, life: 0.25 + h.roll() * 0.3, s: 0.07, rise: 0.8 + h.roll() * 1.2, col: 0, heat: 1.0, v: dir * 4.0 });
    }
}

/// A gas cannon's shell bursting (the Studio's sheet m52): a flash, green for gas and pale for smoke, and a spray of
/// sparks of its colour; the cloud itself is plumes (plumes.rs, from [`Heavy::gas`]).
fn cloud_burst(h: &mut Heavy, cfg: &GameConfig, fx: &mut Fx, at: Vec3, gas: bool) {
    let col = if gas { GAS_COL } else { SMOKE_COL };
    fx.flash(&cfg.fx, at + Vec3::Y * 0.8, GAS_FLASH.0, GAS_FLASH.1, col);
    for _ in 0..GAS_SPARKS {
        let a = h.roll() * std::f32::consts::TAU;
        let v = Vec2::new(a.cos(), a.sin()) * (3.0 + h.roll() * 5.0);
        fx.puffs.push(super::fx::Puff { kind: super::fx::Kind::Ember, at: at + Vec3::Y * 0.6, t: 0.0, life: 0.35 + h.roll() * 0.3, s: 0.1, rise: 1.5 + h.roll() * 2.0, col, heat: 0.0, v });
    }
}

/// The electric arc's bolt from `a` to `b` (production/piano-armi.md H): a bright thin core and jagged white-blue
/// arms along it, a flash where it strikes.
fn bolt_look(h: &mut Heavy, cfg: &GameConfig, fx: &mut Fx, a: Vec3, b: Vec3) {
    let n = (((b - a).length() / BOLT_EVERY_M).ceil() as usize).clamp(2, 40);
    for strand in 0..2 {
        let mut p = a;
        for i in 1..=n {
            let f = i as f32 / n as f32;
            let jag = if i == n { Vec3::ZERO } else { Vec3::new(h.roll() - 0.5, h.roll() - 0.5, h.roll() - 0.5) * BOLT_JAG_M * if strand == 0 { 1.0 } else { 1.6 } };
            let q = a.lerp(b, f) + jag;
            let col = if strand == 0 { BOLT_COL } else { ARC_COL };
            h.beams.push(Beam { a: p, b: q, col, t: 0.0, life: BOLT_LIFE * if strand == 0 { 1.0 } else { 0.6 }, rod: None });
            p = q;
        }
    }
    // forks: short jagged arms thrown off the bolt's way
    let way = b - a;
    let side = way.cross(Vec3::Y).normalize_or(Vec3::X);
    for _ in 0..BOLT_FORKS {
        if h.roll() < 0.3 {
            continue;
        }
        let mut p = a + way * (0.2 + 0.7 * h.roll());
        let out = (side * (h.roll() - 0.5) * 2.0 + way.normalize_or_zero() * 0.6 + Vec3::Y * (h.roll() - 0.4)).normalize_or(Vec3::Y);
        for k in 1..=3 {
            let q = p + out * BOLT_FORK_M / 3.0 + Vec3::new(h.roll() - 0.5, h.roll() - 0.5, h.roll() - 0.5) * BOLT_JAG_M * 0.5;
            h.beams.push(Beam { a: p, b: q, col: ARC_COL, t: 0.0, life: BOLT_LIFE * 0.5 / k as f32 + 0.05, rod: None });
            p = q;
        }
    }
    fx.flash(&cfg.fx, b, BOLT_FLASH.0, BOLT_FLASH.1, RAIL_FLASH_COL);
}

/// Each step: small arcs crackle over the vehicles the arc stunned (sheet m52), from one point of the body to another
/// in two jagged pieces, until the stun ends; `body` gives a vehicle's ground point, radius and height by its id.
fn stun_look(h: &mut Heavy, body: impl Fn(u32) -> Option<(Vec3, f32, f32)>) {
    let now = h.t;
    h.stunned.retain(|s| s.1 > now);
    let ids: Vec<u32> = h.stunned.iter().map(|s| s.0).collect();
    for id in ids {
        let Some((c, rad, top)) = body(id) else { continue };
        let n = (STUN_ARCS * h.roll() + 0.3).floor() as usize;
        for _ in 0..n {
            let on = |h: &mut Heavy| {
                let a = h.roll() * std::f32::consts::TAU;
                c + Vec3::new(a.cos() * rad * 0.8, top * (0.3 + 0.7 * h.roll()), a.sin() * rad * 0.8)
            };
            let (p, q) = (on(h), on(h));
            let mid = p.lerp(q, 0.5) + Vec3::new(h.roll() - 0.5, h.roll(), h.roll() - 0.5) * 0.5;
            let life = 0.06 + h.roll() * 0.08;
            h.beams.push(Beam { a: p, b: mid, col: ARC_COL, t: 0.0, life, rod: Some(SPARK_ROD) });
            h.beams.push(Beam { a: mid, b: q, col: BOLT_COL, t: 0.0, life, rod: Some(SPARK_ROD) });
        }
    }
}

/// The railgun's look (js `fireRail`, iteration 110): an electric blue rod fading over a second, arcs crackling
/// along it, a flash at each end.
fn rail_look(h: &mut Heavy, cfg: &GameConfig, fx: &mut Fx, m: Vec3, b: Vec3, bores: &[Vec3]) {
    use super::fx::{Kind, Puff};
    h.beams.push(Beam { a: m, b, col: RAIL_COL, t: 0.0, life: RAIL_LIFE, rod: Some(RAIL_ROD) });
    for &p in bores {
        fx.flash(&cfg.fx, p, RAIL_HOLE.0, RAIL_HOLE.1, RAIL_HOLE.2);
    }
    let (life, size, rise, col) = RAIL_SMOKE;
    let n = ((b - m).length() / RAIL_SMOKE_EVERY_M) as usize;
    for i in 0..n {
        if fx.puffs.len() >= cfg.fx.max {
            break;
        }
        let at = m.lerp(b, (i as f32 + h.roll()) / n.max(1) as f32);
        fx.puffs.push(Puff { kind: Kind::Smoke, at, t: -h.roll() * 0.15, life: life * (0.7 + h.roll() * 0.6), s: size, rise, col, heat: 0.0, v: Vec2::ZERO });
    }
    let n = (((b - m).length() / ARC_EVERY_M).ceil() as usize).min(ARC_MAX);
    for i in 0..n {
        let mut p = m.lerp(b, i as f32 / n as f32);
        for j in 0..3 {
            let f = (i as f32 + (j + 1) as f32 / 3.0) / n as f32;
            let jag = Vec3::new(h.roll() - 0.5, h.roll() - 0.5, h.roll() - 0.5) * ARC_JAG_M;
            let q = m.lerp(b, f) + jag;
            let (t, life) = (-h.roll() * 0.4, 0.18 + h.roll() * 0.2);
            h.beams.push(Beam { a: p, b: q, col: ARC_COL, t, life, rod: None });
            p = q;
        }
    }
    fx.flash(&cfg.fx, m, RAIL_FLASH[0].0, RAIL_FLASH[0].1, RAIL_FLASH_COL);
    fx.flash(&cfg.fx, b, RAIL_FLASH[1].0, RAIL_FLASH[1].1, RAIL_FLASH_COL);
}

/// The railgun charging this step (sheet m46): blue arcs jump between its two rails, more and longer as the charge
/// grows, and the muzzle glows. `c` is the rails' back at the turret, `fwd` the barrel's way, `off` the muzzle's
/// distance, `side` half the way from one rail to the other.
fn charge_look(h: &mut Heavy, cfg: &GameConfig, fx: &mut Fx, c: Vec3, fwd: Vec3, off: f32, side: Vec3) {
    let n = (RAIL_CHARGE_ARCS * h.charge + h.roll()).floor() as usize;
    for _ in 0..n {
        // an arc somewhere along the rails' outer two thirds, in two jagged pieces from one rail to the other
        let at = c + fwd * off * (0.35 + 0.65 * h.roll());
        // the arc bows out of the rails' plane, so it reads however the rails stand (side by side or one over the other)
        let bow = fwd.cross(side).normalize_or(Vec3::Y) * (h.roll() - 0.5) * RAIL_CHARGE_BOW_M;
        let mid = at + fwd * (h.roll() - 0.5) * 0.3 + bow;
        let life = RAIL_CHARGE_LIFE * (0.6 + h.charge);
        h.beams.push(Beam { a: at - side, b: mid, col: ARC_COL, t: 0.0, life, rod: Some(SPARK_ROD) });
        let end = at + side + fwd * (h.roll() - 0.5) * 0.2;
        h.beams.push(Beam { a: mid, b: end, col: ARC_COL, t: 0.0, life, rod: Some(SPARK_ROD) });
    }
    if h.roll() < 0.5 {
        fx.flash(&cfg.fx, c + fwd * off, 0.06, RAIL_CHARGE_GLOW * h.charge, RAIL_FLASH_COL);
    }
}

/// A launch's white back puff (node `FX.exhaust`): puffs spread back from `from`, `back` the barrel's way.
fn exhaust_look(h: &mut Heavy, cfg: &GameConfig, fx: &mut Fx, from: Vec3, back: Vec3) {
    use super::fx::{Kind, Puff};
    let (life, s, rise, col) = EXHAUST;
    for i in 0..EXHAUST_PUFFS {
        if fx.puffs.len() >= cfg.fx.max {
            break;
        }
        let side = Vec3::new(back.z, 0.0, -back.x) * (h.roll() - 0.5) * 1.6;
        let at = from - back * (EXHAUST_BACK_M * i as f32 * 0.4) + side;
        fx.puffs.push(Puff { kind: Kind::Smoke, at, t: -(i as f32) * 0.04, life: life * (0.8 + h.roll() * 0.4), s: s * (0.8 + h.roll() * 0.5), rise, col, heat: 0.0, v: Vec2::ZERO });
    }
}

/// The wire-guided missile's wire this step (sheet m48): a thin white line through the points it laid, each sinking
/// to the ground as it ages and waving a little, out to the missile while it flies; once it is gone the wire lies on
/// the ground and fades over [`WIRE_STAY_S`].
fn wire_look(h: &mut Heavy, head: Option<Vec3>, dt: f32) {
    if h.wire_pts.is_empty() {
        return;
    }
    h.wire_cut = if head.is_some() { 0.0 } else { h.wire_cut + dt };
    if h.wire_cut > WIRE_STAY_S {
        h.wire_pts.clear();
        return;
    }
    let fade = 1.0 - h.wire_cut / WIRE_STAY_S;
    let col = WIRE_COL.map(|c| c * fade);
    let now = h.t;
    let at = |i: usize, (p, ground, born): (Vec3, f32, f32)| {
        let f = ((now - born) / WIRE_SAG_S).clamp(0.0, 1.0);
        let wave = Vec3::new((i as f32 * 1.7 + born * 3.0).sin(), 0.0, (i as f32 * 1.3 + born * 2.0).cos()) * WIRE_WAVE_M;
        Vec3::new(p.x, p.y + (ground + 0.06 - p.y) * f * f, p.z) + wave * f
    };
    let mut pts: Vec<Vec3> = h.wire_pts.iter().enumerate().map(|(i, &w)| if i == 0 { w.0 } else { at(i, w) }).collect();
    if let Some(p) = head {
        pts.push(p);
    }
    for w in pts.windows(2) {
        h.beams.push(Beam { a: w[0], b: w[1], col, t: 0.0, life: WIRE_LIFE, rod: None });
    }
}

/// The heavy weapons: their numbers, their state, the trigger taken before the gun and the shot after it.
pub struct HeavyPlugin;

impl Plugin for HeavyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Heavy { dice: 0x4ea71, ..Default::default() })
            .add_systems(Update, setup_heavy)
            .add_systems(FixedUpdate, take_trigger.before(PlaySet::Tank).run_if(crate::core::battle_runs))
            // a hull with arms fires its heavy weapons each from its own arm (arm_heavy.rs fire_arms)
            .add_systems(FixedUpdate, fire_heavy.run_if(crate::core::battle_runs).after(PlaySet::Tank).before(PlaySet::Shells).run_if(resource_exists::<VoxelMap>).run_if(not(super::arm_heavy::has_arms)))
            .add_systems(FixedUpdate, fly_heavy.in_set(PlaySet::Shells).run_if(resource_exists::<VoxelMap>));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_effect_points_come_in_order_and_only_for_their_weapon() {
        let p = FxPoints {
            weapon: "mlrs".into(),
            at: vec![
                ("FX.launch.10".into(), Vec3::X * 10.0, Vec3::Z),
                ("FX.launch.2".into(), Vec3::X * 2.0, Vec3::Z),
                ("FX.launch.1".into(), Vec3::X, Vec3::Z),
                ("FX.exhaust".into(), Vec3::Y, Vec3::Z),
                ("FX.launcher".into(), Vec3::Y * 9.0, Vec3::Z),
            ],
        };
        let l: Vec<f32> = p.numbered("mlrs", "FX.launch").iter().map(|x| x.0.x).collect();
        assert_eq!(l, vec![1.0, 2.0, 10.0], "by number, not by name; FX.launcher is not one");
        assert!(p.numbered("rl", "FX.launch").is_empty(), "another weapon's points are not taken");
        assert_eq!(p.nth("mlrs", "FX.launch", 4, Vec3::ZERO), Vec3::X * 2.0, "the tubes in turn");
        assert_eq!(p.nth("mlrs", "FX.muzzle", 0, Vec3::NEG_ONE), Vec3::NEG_ONE, "none: the fixed point");
        assert_eq!(p.get("FX.exhaust").map(|e| e.0), Some(Vec3::Y));
        let twin = FxPoints { weapon: "twin".into(), at: vec![("FX.muzzle".into(), Vec3::X, Vec3::Z), ("FX.muzzle.2".into(), -Vec3::X, Vec3::Z)] };
        assert_eq!(twin.mid("twin", "FX.muzzle", Vec3::ONE), Vec3::ZERO);
    }

    fn hc() -> HeavyCfg {
        let c = crate::content::data::load("data".as_ref()).unwrap().0;
        HeavyCfg::from_content(&c).unwrap()
    }

    #[test]
    fn the_stream_comes_down_at_the_aim_on_flat_ground_however_far() {
        // Arrange: flat ground at the hull's own level (y 0), the stream leaving 1.6 m over it
        let ground = |p: Vec3| p.y < 0.0;
        // Act: aimed at 10 m, and at the 45 m of a level-3 flamethrower
        let near = flame_reach(Vec2::ZERO, FLAME_Y_M, 0.0, 10.0, ground);
        let far = flame_reach(Vec2::ZERO, FLAME_Y_M, 0.0, 45.0, ground);
        // Assert: it reaches the aim, not the ground before it (the director 2026-12-18: «fisso a un punto»)
        assert_eq!(near, 10.0);
        assert_eq!(far, 45.0);
    }

    #[test]
    fn the_flame_stops_at_the_first_wall_and_burns_whoever_stands_in_its_cone() {
        // Arrange: the stream north (+z) from the origin, a wall from z 9 on.
        let wall = |p: Vec3| p.z >= 9.0;
        // Act
        let reach = flame_reach(Vec2::ZERO, 1.6, 0.0, 20.0, wall);
        let open = flame_reach(Vec2::ZERO, 1.6, 0.0, 20.0, |_| false);
        // Assert: stopped at the wall (js fireFlame: 0.5 m steps from 2 m), the whole range in the open.
        assert_eq!(reach, 9.0);
        assert_eq!(open, 20.0);
        let half = 12f32.to_radians();
        assert!(in_flame(Vec2::ZERO, 0.0, reach, half, Vec2::new(0.0, 8.0), 0.0), "a man in the stream");
        assert!(in_flame(Vec2::ZERO, 0.0, reach, half, Vec2::new(0.0, 9.4), 0.0), "his body half a metre past the end");
        assert!(!in_flame(Vec2::ZERO, 0.0, reach, half, Vec2::new(0.0, 12.0), 0.0), "behind the wall");
        assert!(!in_flame(Vec2::ZERO, 0.0, reach, half, Vec2::new(4.0, 8.0), 0.0), "26 degrees off");
        assert!(in_flame(Vec2::ZERO, 0.0, reach, half, Vec2::new(4.0, 8.0), 2.5), "a vehicle's flank reaches into it");
        assert!(!in_flame(Vec2::ZERO, 0.0, reach, half, Vec2::new(0.0, 0.5), 0.0), "not the tank's own spot");
    }

    #[test]
    fn the_rail_charges_slower_on_the_move_and_faster_with_the_fins() {
        let c = hc();
        assert_eq!(c.rail_charge_s(0, true), c.rail_charge);
        assert!((c.rail_charge_s(0, false) - c.rail_charge * c.rail_charge_move).abs() < 1e-4);
        assert!((c.rail_charge_s(1, true) - c.rail_charge * c.rail_l1).abs() < 1e-4);
        assert!((c.rail_charge_s(3, false) - c.rail_charge * c.rail_l1 * c.rail_charge_move).abs() < 1e-4, "the sheet: level 3 is its reload");
    }

    #[test]
    fn a_full_charge_held_too_long_is_lost_and_a_release_fires_it() {
        let c = hc();
        let mut h = Heavy::default();
        let step = |h: &mut Heavy, held: bool| h.rail_step(held, true, c.rail_charge, c.rail_hold, c.rail_min, true, 0.1);
        // a short tap: below the least charge, nothing goes
        assert_eq!(step(&mut h, true), RailStep::Wait);
        assert_eq!(step(&mut h, false), RailStep::Wait);
        // held to full (the sheet's 3 s), then released: it fires a whole charge
        for _ in 0..(c.rail_charge / 0.1).ceil() as usize + 1 {
            assert_eq!(step(&mut h, true), RailStep::Wait);
        }
        assert_eq!(h.charge, 1.0);
        assert_eq!(step(&mut h, false), RailStep::Fire(1.0));
        // held past the hold: lost
        let mut lost = false;
        for _ in 0..60 {
            lost |= step(&mut h, true) == RailStep::Overheat;
        }
        assert!(lost, "the capacitors overheat");
        // not loaded: it does not charge
        let mut h = Heavy::default();
        assert_eq!(h.rail_step(true, false, c.rail_charge, c.rail_hold, c.rail_min, true, 0.5), RailStep::Wait);
        assert_eq!(h.charge, 0.0);
    }

    #[test]
    fn the_line_bores_its_metres_of_solid_and_strikes_everyone_on_it_once() {
        // a wall 2 m thick at x 10..12, a vehicle at x 20, a man at x 25, all on the line y = 1
        let wall = |p: Vec3| if p.x > 40.0 { None } else { Some((10.0..12.0).contains(&p.x)) };
        let veh = Mark { id: 9, pos: Vec2::new(20.0, 0.0), y: 0.0, rad: 1.8, top: 2.6, aim: 1.0, moving: false, mm: [0.0; 3], yaw: 0.0 };
        let man = ManAt { squad: 1, man: 2, at: Vec3::new(25.0, 0.9, 0.0), fig: crate::systems::gunnery::DrawnMan { feet: Vec3::new(25.0, 0.0, 0.0), h: 1.8, r: 0.4 } };
        let t = rail_trace(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 60.0, 7.0, 2.0, wall, &[veh], &[man]);
        assert_eq!(t.bodies.len(), 1, "the vehicle once");
        assert_eq!(t.bodies[0].2, 1, "behind the wall");
        assert_eq!(t.men, vec![(1, 2, 2)], "behind the wall and the vehicle");
        assert_eq!(t.bores.len(), 2, "a tunnel every 0.9 m through 2 m of wall, sampled every 0.5 m: {:?}", t.bores);
        assert!((t.end - 40.5).abs() < 0.01, "it leaves the map: {}", t.end);
        // a weak charge stops in the wall and strikes nothing past it
        let t = rail_trace(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 60.0, 1.0, 2.0, wall, &[veh], &[man]);
        assert!(t.end < 12.0 && t.bodies.is_empty() && t.men.is_empty(), "{t:?}");
        // a vehicle spends its bite: 3 m of power, 2 of wall, the vehicle's 2 ends it there
        let t = rail_trace(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 60.0, 3.0, 2.0, wall, &[veh], &[man]);
        assert_eq!(t.bodies.len(), 1);
        assert!(t.men.is_empty(), "stopped in the vehicle: {t:?}");
    }

    #[test]
    fn the_laser_heats_locks_when_hot_and_unlocks_once_cooled() {
        let c = hc();
        let mut h = Heavy::default();
        let t = c.laser_heat_s(0);
        let n = (t / 0.1).ceil() as usize;
        let mut locked = 0;
        for _ in 0..n + 2 {
            let st = h.laser_step(true, t, c.laser_cool, c.laser_unlock, 0.1);
            locked += usize::from(st.locked);
        }
        assert_eq!(locked, 1, "it locks once");
        assert!(h.lock && !h.laser_step(true, t, c.laser_cool, c.laser_unlock, 0.1).fire, "locked: it does not fire");
        // it cools back to the unlock heat, then fires again
        let mut steps = 0;
        while h.lock {
            h.laser_step(true, t, c.laser_cool, c.laser_unlock, 0.1);
            steps += 1;
            assert!(steps < 1000);
        }
        assert!(h.laser_step(true, t, c.laser_cool, c.laser_unlock, 0.1).fire);
        assert!((c.laser_heat_s(1) - c.laser_heat * c.laser_l1).abs() < 1e-4, "level 1: bigger radiators");
    }

    #[test]
    fn the_laser_burns_harder_the_longer_it_stays_on_one_target() {
        let c = hc();
        let mut h = Heavy::default();
        let a = Tgt::Man(1, 0);
        // the burn's rule (js laserBeam): growing to its top; the sheet's laser keeps it at 1 (laser_build 0)
        let (build, max) = (1.6, 3.0);
        let mut k = 0.0;
        for _ in 0..30 {
            h.t += 0.05;
            k = h.burn_k(a, build, max, 0.05);
        }
        assert!(k > 2.0 && k <= max, "grows to its top: {k}");
        let mut flat = Heavy::default();
        for _ in 0..30 {
            flat.t += 0.05;
            k = flat.burn_k(a, c.laser_build, c.laser_build_max, 0.05);
        }
        assert_eq!(k, 1.0, "the sheet: 150 a second, no build-up");
        h.t += 0.05;
        assert_eq!(h.burn_k(Tgt::Body(4), c.laser_build, c.laser_build_max, 0.05), 1.0, "a new target starts at 1");
        h.t += 1.0;
        assert_eq!(h.burn_k(a, c.laser_build, c.laser_build_max, 0.05), 1.0, "left a while: it starts over");
    }

    #[test]
    fn the_beam_stops_on_the_first_unit_or_wall_and_a_fire_on_its_line_dims_it() {
        let wall = |p: Vec3| if p.x > 40.0 { None } else { Some(p.x >= 20.0) };
        let man = ManAt { squad: 2, man: 1, at: Vec3::new(12.0, 0.9, 0.0), fig: crate::systems::gunnery::DrawnMan { feet: Vec3::new(12.0, 0.0, 0.0), h: 1.8, r: 0.4 } };
        let (e, t, s) = laser_reach(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 45.0, wall, &[], &[man]);
        assert_eq!((t, s), (Some(Tgt::Man(2, 1)), false));
        assert!((11.0..12.5).contains(&e), "{e}");
        let (e, t, s) = laser_reach(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 45.0, wall, &[], &[]);
        assert_eq!((t, s), (None, true));
        assert!((20.0..20.5).contains(&e), "{e}");
        let (e, _, s) = laser_reach(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 15.0, |_| Some(false), &[], &[]);
        assert_eq!((e, s), (15.0, false), "nothing in reach: its full range");
        assert!(laser_dimmed(Vec3::ZERO, Vec3::new(20.0, 0.0, 0.0), [Vec3::new(8.0, 0.0, 0.8)]));
        assert!(!laser_dimmed(Vec3::ZERO, Vec3::new(20.0, 0.0, 0.0), [Vec3::new(8.0, 0.0, 3.0)]));
        let c = hc();
        assert!((c.laser_through(0) - c.laser_smoke).abs() < 1e-5 && c.laser_through(2) > c.laser_through(0));
    }

    /// The rail gun's beam as drawn goes through the point under the cross from wherever the model's muzzle is.
    #[test]
    fn the_rail_guns_drawn_beam_goes_through_the_point_aimed_at() {
        let (m, look, to) = (Vec3::new(0.0, 2.0, 0.0), Vec3::new(1.0, 3.2, 0.5), Vec3::new(0.0, 1.0, 15.0));
        let d = (to - m).normalize();
        let b = drawn_end(look, m, to, d, 60.0);
        let t = (to - look).dot(b - look) / (b - look).length_squared();
        assert!((look + (b - look) * t).distance(to) < 1e-3, "past the point: through it");
        assert!((b.distance(to) - (60.0 - m.distance(to))).abs() < 1e-3, "as far past it as the shot");
        assert_eq!(drawn_end(look, m, to, d, 8.0), m + d * 8.0, "stopped short: where it stopped");
    }

    /// A beam strikes a man where it meets his figure as drawn, as the cannon's and the coax's rounds do (the director,
    /// 2026-12-28), not a beam that passes beside him.
    #[test]
    fn a_beam_beside_a_man_misses_him() {
        let man = |z: f32| ManAt { squad: 1, man: 0, at: Vec3::new(20.0, 0.9, z), fig: crate::systems::gunnery::DrawnMan { feet: Vec3::new(20.0, 0.0, z), h: 1.8, r: 0.4 } };
        for (z, y, hit) in [(0.0, 1.0, true), (0.35, 1.0, true), (0.35, 0.2, true), (0.55, 1.0, false), (-0.6, 0.9, false), (0.0, 1.85, false)] {
            let m = Vec3::new(0.0, y, 0.0);
            let men = [man(z)];
            assert_eq!(laser_reach(m, Vec3::X, 45.0, |_| Some(false), &[], &men).1.is_some(), hit, "the laser {y} m up, the man {z} m aside");
            assert_eq!(!rail_trace(m, Vec3::X, 60.0, 7.0, 2.0, |_| Some(false), &[], &men).men.is_empty(), hit, "the rail gun {y} m up, the man {z} m aside");
        }
    }

    #[test]
    fn the_howitzer_fires_only_still_in_range_on_a_point_seen() {
        use crate::systems::gunnery::AimPoint;
        let a = |dist: f32, out: bool| AimPoint { p: Vec3::new(dist, 0.0, 0.0), dist, out_of_range: out };
        assert_eq!(how_blocked(None, 22.0, 70.0, true, |_| true), Some(Why::Blind));
        assert_eq!(how_blocked(Some(&a(15.0, false)), 22.0, 70.0, true, |_| true), Some(Why::Near));
        assert_eq!(how_blocked(Some(&a(70.0, true)), 22.0, 70.0, true, |_| true), Some(Why::Far));
        assert_eq!(how_blocked(Some(&a(40.0, false)), 22.0, 70.0, false, |_| true), Some(Why::Moving));
        assert_eq!(how_blocked(Some(&a(40.0, false)), 22.0, 70.0, true, |_| false), Some(Why::Blind));
        assert_eq!(how_blocked(Some(&a(40.0, false)), 22.0, 70.0, true, |_| true), None);
        assert_eq!(Why::Near.say(22.0, 70.0), "Troppo vicino: l'obice non spara sotto i 22 m.");
    }

    #[test]
    fn a_lobbed_shell_lands_on_its_mark_after_its_flight() {
        let c = hc();
        let (m, t) = (Vec3::new(0.0, 3.0, 0.0), Vec3::new(40.0, 1.0, 25.0));
        let mut v = lob(m, t, c.how_flight, c.how_g);
        let (mut p, dt) = (m, 0.001);
        let mut top: f32 = 0.0;
        for _ in 0..(c.how_flight / dt).round() as usize {
            v.y -= c.how_g * dt;
            p += v * dt;
            top = top.max(p.y);
        }
        assert!(p.distance(t) < 0.2, "{p} vs {t}");
        assert!(top > 20.0, "a high arc: {top}");
        // since step F the error is the same at every level: the sheet's level 3 fires without a line of sight instead
        assert_eq!(c.how_scatter_m(3), c.how_scatter);
    }

    #[test]
    fn a_salvo_mark_is_laid_refused_or_brought_to_the_range() {
        let flat = |_: f32, _: f32| 2.0;
        let at = Vec2::ZERO;
        assert_eq!(salvo_mark(at, Vec3::new(30.0, 1.0, 0.0), 12, 12, 0, 10.0, 65.0, flat), Ok(Vec3::new(30.0, 1.0, 0.0)));
        assert_eq!(salvo_mark(at, Vec3::new(5.0, 1.0, 0.0), 12, 12, 0, 10.0, 65.0, flat), Err(MarkNo::Near));
        assert_eq!(salvo_mark(at, Vec3::new(30.0, 1.0, 0.0), 0, 12, 0, 10.0, 65.0, flat), Err(MarkNo::Empty));
        assert_eq!(salvo_mark(at, Vec3::new(30.0, 1.0, 0.0), 3, 12, 3, 10.0, 65.0, flat), Err(MarkNo::Full), "three rockets left, three marks");
        let far = salvo_mark(at, Vec3::new(100.0, 1.0, 0.0), 12, 12, 0, 10.0, 65.0, flat).unwrap();
        assert!((far.x - 65.0).abs() < 1e-3 && far.y == 2.0, "at the range's edge, on its ground: {far}");
    }

    #[test]
    fn a_salvo_rocket_climbs_high_and_comes_down_on_its_mark() {
        let c = hc();
        let (m, t) = (Vec3::new(0.0, 2.0, 0.0), Vec3::new(50.0, 1.0, 0.0));
        let (ft, g) = c.salvo_arc(50.0);
        let mut v = lob(m, t, ft, g);
        let (mut p, dt) = (m, 0.0005);
        let mut top: f32 = 0.0;
        for _ in 0..(ft / dt).round() as usize {
            v.y -= g * dt;
            p += v * dt;
            top = top.max(p.y);
        }
        assert!(p.distance(t) < 0.2, "{p}");
        assert!(top - 2.0 > 50.0 * c.salvo_loft * 0.9, "top {top}");
        assert!(v.y < -1.5 * v.x.abs(), "it comes down steeply, past 55 degrees: {v}");
        assert_eq!(c.pod_max(0), c.salvo_pod as u32);
        assert_eq!(c.pod_max(2), (c.salvo_pod + c.salvo_pod2) as u32);
    }

    #[test]
    fn a_heavy_weapon_spends_the_colpo_loaded_then_any_left_then_none() {
        // Arrange: racks of AP 1, FRAG 2, the AP loaded
        let (mut ammo, mut loaded) = (vec![1, 0, 2], 0);
        // Act / Assert
        assert_eq!(spend_colpo(&mut ammo, &mut loaded, true), Some(0));
        assert_eq!(spend_colpo(&mut ammo, &mut loaded, true), Some(2), "the AP spent: the FRAG");
        assert_eq!(loaded, 2);
        assert_eq!(spend_colpo(&mut ammo, &mut loaded, true), Some(2));
        assert_eq!(spend_colpo(&mut ammo, &mut loaded, true), None, "every rack dry");
    }

    #[test]
    fn with_no_round_limit_a_heavy_weapon_fires_its_colpo_and_keeps_the_racks() {
        // Arrange: the director's trial (rules.tank_weapons.ammo_limited 0), racks of AP 1, FRAG 2, the AP loaded
        let (mut ammo, mut loaded) = (vec![1, 0, 2], 0);
        // Act: more Colpi than the racks hold
        let kinds: Vec<_> = (0..10).map(|_| spend_colpo(&mut ammo, &mut loaded, false)).collect();
        // Assert: always the AP, the racks as they were
        assert!(kinds.iter().all(|k| *k == Some(0)), "{kinds:?}");
        assert_eq!(ammo, vec![1, 0, 2]);
    }

    #[test]
    fn a_canister_lays_its_mines_inside_the_field_of_its_level() {
        // Arrange: the sheet's field radii, 6, 9 and 12 m
        for r in [6.0, 9.0, 12.0] {
            // Act
            let pts = lay_mines(Vec2::new(50.0, 50.0), 5, r, 0.3);
            // Assert: five mines, one in the middle, none past the radius, the ring as wide as two thirds of it
            assert_eq!(pts.len(), 5);
            assert_eq!(pts[0], Vec2::new(50.0, 50.0));
            assert!(pts.iter().all(|p| p.distance(Vec2::new(50.0, 50.0)) <= r), "{pts:?}");
            let far = pts.iter().map(|p| p.distance(Vec2::new(50.0, 50.0))).fold(0.0, f32::max);
            assert!(far > r * 0.6, "the ring at {far} of {r}");
        }
    }

    #[test]
    fn the_mortar_lobs_far_higher_than_a_salvo_and_lands_on_its_mark() {
        // Arrange
        let c = hc();
        let (m, to) = (Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 0.0, 40.0));
        // Act
        let (t, g) = c.mortar_arc(40.0);
        let mut p = m;
        let mut v = lob(m, to, t, g);
        let mut top: f32 = 0.0;
        let dt = 0.01;
        let mut k = 0.0;
        while k < t {
            v.y -= g * dt;
            p += v * dt;
            top = top.max(p.y);
            k += dt;
        }
        // Assert: its top at least `mortar_apex_min` and as high as most of the distance; it lands on the mark
        assert!(top >= c.mortar_apex_min && top >= 40.0 * c.mortar_loft * 0.95, "top {top}");
        assert!(top > c.salvo_arc(40.0).1 * c.salvo_arc(40.0).0.powi(2) / 8.0, "higher than a salvo's arc");
        assert!(p.distance(to) < 0.8, "landed at {p:?}");
    }

    #[test]
    fn the_howitzer_at_level_3_fires_where_nobody_sees() {
        // Arrange: a point in range, standing still, nobody seeing it
        let aim = super::super::gunnery::AimPoint { p: Vec3::new(0.0, 0.0, 40.0), dist: 40.0, out_of_range: false };
        // Act / Assert: the same rule fire_heavy applies, `lvl >= 3 || seen`
        for lvl in 0..=3u32 {
            let why = how_blocked(Some(&aim), 22.0, 67.0, true, |_| lvl >= 3 || false);
            assert_eq!(why, if lvl >= 3 { None } else { Some(Why::Blind) }, "level {lvl}");
        }
    }

    #[test]
    fn with_no_round_limit_the_hud_counts_no_missiles_and_no_colpi() {
        // Arrange: the director's trial (rules.tank_weapons.ammo_limited 0) and the counted racks as before
        let c = hc();
        let free = Heavy { kind: Some("wire"), free: true, ..Default::default() };
        let counted = Heavy { kind: Some("wire"), missiles: Some(4), ..Default::default() };
        let gas = Heavy { kind: Some("gas"), free: true, colpi: 12, ..Default::default() };
        // Act / Assert
        assert_eq!(hud_line(&free, &c, 0.0).unwrap().0, "Missile pronto");
        assert_eq!(hud_line(&free, &c, 2.0).unwrap().0, "Missile in ricarica");
        assert_eq!(hud_line(&counted, &c, 0.0).unwrap().0, "Missili 4");
        assert!(!hud_line(&gas, &c, 0.0).unwrap().0.contains("Colpi"));
    }

    #[test]
    fn the_hud_says_charge_or_recharge() {
        let c = hc();
        let mut h = Heavy { kind: Some("rail"), charge: 0.5, ..Default::default() };
        let (s, _, bar, _) = hud_line(&h, &c, 0.0).unwrap();
        assert_eq!((s.as_str(), bar), ("Carica (tieni premuto)", Some(0.5)));
        assert_eq!(hud_line(&h, &c, 1.0).unwrap().0, "Condensatori in ricarica");
        let l = Heavy { kind: Some("laser"), heat: 0.4, lock: true, ..Default::default() };
        assert_eq!(hud_line(&l, &c, 0.0).unwrap().0, "LASER BLOCCATO");
        let o = Heavy { kind: Some("howitzer"), t: 1.0, lock_t: 2.0, ..Default::default() };
        assert_eq!(hud_line(&o, &c, 0.0).unwrap().0, "In batteria");
        let o = Heavy { kind: Some("howitzer"), why: Some(Why::Blind), ..Default::default() };
        assert_eq!(hud_line(&o, &c, 0.0).unwrap().0, "Punto non visto");
        let r = Heavy { kind: Some("salvo"), pod: Some(9), marks: vec![Vec3::ZERO; 2], ..Default::default() };
        assert_eq!(hud_line(&r, &c, 0.0).unwrap().0, "Razzi 9 · segnati 2");
        let r = Heavy { kind: Some("salvo"), pod: Some(0), still: false, ..Default::default() };
        assert_eq!(hud_line(&r, &c, 0.0).unwrap().0, "Fermati per ricaricare");
        h.kind = None;
        assert!(hud_line(&h, &c, 0.0).is_none());
    }

    #[test]
    fn the_salvo_holds_six_rockets_then_nine_then_twelve() {
        let c = hc();
        // the sheet (production/piano-armi.md G): 6 / 9 / 12, level 1 as level 0
        assert_eq!([c.pod_max(0), c.pod_max(1), c.pod_max(2), c.pod_max(3)], [6, 6, 9, 12]);
        assert_eq!(c.salvo_reload, 25.0);
    }

    #[test]
    fn a_guided_missile_turns_to_its_goal_and_keeps_its_speed() {
        // Arrange: flying east at 30 m/s, its goal due north
        let (mut v, mut p) = (Vec3::new(30.0, 0.0, 0.0), Vec3::ZERO);
        let goal = Vec2::new(0.0, 100.0);
        // Act: two seconds at 3 a second
        for _ in 0..120 {
            v = steer(v, p, goal, 3.0, 1.0 / 60.0);
            p += v / 60.0;
        }
        // Assert: heading at the goal, the speed unchanged, height untouched
        let to = (goal - p.xz()).normalize();
        assert!(v.xz().normalize().dot(to) > 0.99, "{v} {p}");
        assert!((v.xz().length() - 30.0).abs() < 1e-3);
        assert_eq!(v.y, 0.0);
        // a slower turn bends less in the same time
        let slow = steer(Vec3::new(30.0, 0.0, 0.0), Vec3::ZERO, goal, 1.0, 0.1);
        let fast = steer(Vec3::new(30.0, 0.0, 0.0), Vec3::ZERO, goal, 4.0, 0.1);
        assert!(fast.z > slow.z && slow.z > 0.0);
    }

    #[test]
    fn a_missile_climbs_over_what_stands_ahead_and_keeps_to_its_cruise_height() {
        // blocked: up hard at the share of its speed
        assert_eq!(climb(2.0, 2.0, true, 40.0, 0.6), 24.0);
        // too high: down, at most the same share
        assert_eq!(climb(30.0, 2.0, false, 40.0, 0.6), -24.0);
        // a little low: gently up; on its height: level
        assert_eq!(climb(1.5, 2.0, false, 40.0, 0.6), 1.0);
        assert_eq!(climb(2.0, 2.0, false, 40.0, 0.6), 0.0);
    }

    #[test]
    fn the_seeker_locks_only_while_held_on_the_same_body_for_its_time() {
        let (lock, dt) = (1.5, 0.25);
        let (mut cur, mut t, mut done) = (None, 0.0, false);
        let mut steps = 0;
        // held on body 7 until it locks
        while !done {
            (cur, t, done) = seek_step(cur, t, Some(7), true, lock, dt);
            steps += 1;
            assert!(steps < 20);
        }
        assert_eq!(cur, Some(7));
        assert_eq!(steps, 7, "the first frame takes the body, six quarters of a second lock it");
        // another body starts again
        let (c2, t2, d2) = seek_step(Some(7), 1.0, Some(9), true, lock, dt);
        assert_eq!((c2, t2, d2), (Some(9), 0.0, false));
        // released, or off every body: no lock
        assert_eq!(seek_step(Some(7), 1.0, Some(7), false, lock, dt), (None, 0.0, false));
        assert_eq!(seek_step(Some(7), 1.0, None, true, lock, dt), (None, 0.0, false));
    }

    #[test]
    fn the_seeker_locks_faster_and_turns_harder_at_levels_2_and_3() {
        let content = crate::content::data::load("data".as_ref()).unwrap().0;
        let c = crate::systems::loadout::Catalog::from_content(&content, "light", "c75").unwrap();
        let w = c.weapon("seeker").expect("seeker");
        let at = |f: &str| (0..4).map(|l| w.at(f, l).unwrap()).collect::<Vec<_>>();
        assert_eq!(at("lock_s"), [2.5, 2.5, 2.0, 1.5], "the sheet");
        let turn = at("turn");
        assert!(turn[3] > turn[2] && turn[2] > turn[1]);
        assert_eq!(w.kind, "seeker");
        let a = c.weapon("atgm").expect("atgm");
        assert_eq!(a.kind, "wire");
        assert!(a.pen_mm >= 220.0, "it pierces any armour, the Boss's front included");
    }

    #[test]
    fn the_rail_grows_from_150_to_900_over_its_charge_and_loses_a_fifth_past_each_obstacle() {
        let c = hc();
        assert_eq!(c.rail_charge, 3.0, "the sheet: 0 to 3 s");
        assert_eq!(rail_at(0.0, c.rail_dmg_from, 900.0), 150.0);
        assert_eq!(rail_at(1.0, c.rail_dmg_from, 900.0), 900.0);
        assert_eq!(rail_at(0.5, c.rail_pen_from, 300.0), 190.0);
        assert!((rail_after(900.0, 2, c.rail_keep) - 576.0).abs() < 1e-3, "two obstacles: 900 x 0.8 x 0.8");
    }

    #[test]
    fn the_arc_strikes_the_foe_nearest_the_mouse_then_jumps_from_foe_to_foe_within_its_reach() {
        // Arrange: four foes in a row 6 m apart from x 10, one far off at x 60
        let pts: Vec<Vec3> = [10.0, 16.0, 22.0, 28.0, 60.0].iter().map(|&x| Vec3::new(x, 1.0, 0.0)).collect();
        let (from, range, pick) = (Vec2::ZERO, 30.0, 6.0);
        // Act / Assert: the mouse on the first; 3 targets within 8 m jumps, each from the last
        assert_eq!(arc_chain(from, Vec2::new(9.0, 1.0), &pts, range, pick, 3, 8.0), vec![0, 1, 2]);
        // from the second the bolt jumps to a neighbour, then cannot cross back 12 m
        assert_eq!(arc_chain(from, Vec2::new(17.0, 1.0), &pts, range, pick, 3, 8.0), vec![1, 0]);
        // 7 targets within 8 m: the row only, never the far one
        assert_eq!(arc_chain(from, Vec2::new(10.0, 0.0), &pts, range, pick, 7, 8.0), vec![0, 1, 2, 3]);
        // jumps of 5 m cannot cross the 6 m gaps
        assert_eq!(arc_chain(from, Vec2::new(10.0, 0.0), &pts, range, pick, 7, 5.0), vec![0]);
        // nobody near the mouse, or the foe past the range: nothing
        assert!(arc_chain(from, Vec2::new(40.0, 0.0), &pts, range, pick, 3, 8.0).is_empty());
        assert!(arc_chain(from, Vec2::new(60.0, 0.0), &pts, range, pick, 3, 8.0).is_empty());
    }

    #[test]
    fn the_arc_reaches_3_5_7_foes_within_8_16_24_m_by_level() {
        let content = crate::content::data::load("data".as_ref()).unwrap().0;
        let c = crate::systems::loadout::Catalog::from_content(&content, "light", "c75").unwrap();
        let w = c.weapon("arc").expect("the electric arc");
        let at = |f: &str| (0..4).map(|l| w.at(f, l).unwrap()).collect::<Vec<_>>();
        assert_eq!(at("arc_n"), [3.0, 3.0, 5.0, 7.0]);
        assert_eq!(at("arc_jump_m"), [8.0, 8.0, 16.0, 24.0]);
        assert_eq!((w.damage, w.reload_s, w.range_m), (120.0, 5.0, 30.0));
        assert_eq!(hc().arc_stun_s, 3.0);
    }

    #[test]
    fn the_gas_cannon_lobs_its_shell_and_opens_an_8_m_cloud_for_20_s() {
        let c = hc();
        assert_eq!((c.gas_r, c.gas_s, c.gas_sup, c.gas_dps), (8.0, 20.0, 20.0, 5.0), "the sheet");
        // its shell at 37.5 m/s (the sheet's 150 at a quarter) over 30 m
        let (t, g) = c.gas_arc(30.0, 37.5);
        assert!((t - 0.8).abs() < 1e-4 && g == c.gas_g);
        let (m, to) = (Vec3::new(0.0, 2.0, 0.0), Vec3::new(30.0, 0.0, 0.0));
        let mut v = lob(m, to, t, g);
        let (mut p, dt) = (m, 0.001);
        for _ in 0..(t / dt).round() as usize {
            v.y -= g * dt;
            p += v * dt;
        }
        assert!(p.distance(to) < 0.1, "{p}");
    }
}
