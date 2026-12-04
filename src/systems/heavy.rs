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
//! The gun's own systems are untouched: [`take_trigger`] runs before them and keeps the left button for itself while
//! a heavy weapon is mounted, [`fire_heavy`] runs after them with the gun's aim point. A hit on a vehicle or an
//! obstacle goes through [`crate::systems::hittable`] as a [`Burst`] with its own numbers ([`OwnHit`]); a raider takes
//! it as a blast on his own body (`Battle::blast`).

use bevy::prelude::*;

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
pub const HEAVY_KINDS: [&str; 4] = ["rail", "laser", "howitzer", "salvo"];
/// The heavy kinds ported so far: the others still cannot be mounted.
pub const PORTED: [&str; 1] = ["rail"];
/// js `hullStill`: the hull is (nearly) standing still under this speed, m/s.
const STILL_M_S: f32 = 0.3;
/// js `fireRail`: the line is followed in steps of this many metres, from the first metre.
const RAIL_STEP_M: f32 = 0.5;
/// js `fireRail`: a tunnel is bored at most every this many metres of solid.
const RAIL_BORE_GAP_M: f32 = 0.9;
/// js `fireRail`: the shot aims this far above the aim point (a man's chest, a vehicle's side).
const AIM_UP_M: f32 = 1.0;
/// The speed the burst on a vehicle is given (its direction is what counts: the face it meets).
const RAIL_SPEED: f32 = 600.0;
/// js `unitAtPoint`: a man's body is round his chest, `MAN_CHEST_M` over his feet, within `MAN_R2` (squared metres,
/// the height weighed `MAN_Y_K`).
const MAN_CHEST_M: f32 = 0.9;
/// See [`MAN_CHEST_M`].
const MAN_R2: f32 = 0.45;
/// See [`MAN_CHEST_M`].
const MAN_Y_K: f32 = 0.7;
/// js `unitAtPoint`: a vehicle's body from 0.3 m under its ground to 3 m over it.
const VEH_FOOT_M: f32 = 0.3;
/// See [`VEH_FOOT_M`].
const VEH_TOP_M: f32 = 3.0;
/// The blast that carries the hit to a man: small enough to touch him alone.
const MAN_HIT_R: f32 = 0.35;
/// js `fireRail`: the rod's colours and look (iteration 110): electric blue, fading over a second.
const RAIL_COL: [f32; 3] = [0.55, 0.85, 1.0];
/// See [`RAIL_COL`]: the glow, the halo and the core, the rod's width factor, its life.
const RAIL_ROD: Rod = Rod { w: 1.0, gc: 0x2a8cff, hc: 0x4fb8ff, cc: 0xeef8ff, rw: 0.8 };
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
/// js `fireRail`: the flashes at the muzzle and at the end (life, size, colour).
const RAIL_FLASH: [(f32, f32); 2] = [(0.18, 1.6), (0.22, 1.2)];
/// See [`RAIL_FLASH`].
const RAIL_FLASH_COL: u32 = 0x8f_d8ff;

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
            beam_w: n("laser_beam_w")?,
            core_w: n("laser_core_w")?,
        })
    }

    /// Seconds to a full charge (js `updateHeavy`): level 1 cools it faster, on the move it is slower below level 3.
    pub fn rail_charge_s(&self, gun_lvl: u32, still: bool) -> f32 {
        self.rail_charge * if gun_lvl >= 1 { self.rail_l1 } else { 1.0 } * if !still && gun_lvl < 3 { self.rail_charge_move } else { 1.0 }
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
    /// The beams on screen.
    pub beams: Vec<Beam>,
    /// The automatic run's aim (`RUSTLINE_AUTO_HEAVY`): the mouse is put here and the trigger held.
    pub auto_aim: Option<Vec3>,
    /// See `auto_aim`.
    pub auto_hold: bool,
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

/// A man the line may meet: his squad and index, his chest, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ManAt {
    /// His squad.
    pub squad: usize,
    /// His index in it.
    pub man: usize,
    /// His chest ([`MAN_CHEST_M`] over his feet).
    pub at: Vec3,
}

/// The railgun's line: where it ended (metres along it), the points it bored, the bodies and the men it struck.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RailTrace {
    /// Metres from the muzzle.
    pub end: f32,
    /// Where a tunnel is bored.
    pub bores: Vec<Vec3>,
    /// The bodies struck and where.
    pub bodies: Vec<(u32, Vec3)>,
    /// The men struck: squad and index.
    pub men: Vec<(usize, usize)>,
}

/// The railgun's line from `m` along the unit `d` for `range` metres with `power` metres of solid to bore (js
/// `fireRail`): `solid(p)` is `None` off the map, else whether `p` is in solid. Every body and man on the line is
/// struck once; a vehicle costs `veh_cost`; the line ends where the power runs out.
#[allow(clippy::too_many_arguments)]
pub fn rail_trace(m: Vec3, d: Vec3, range: f32, mut power: f32, veh_cost: f32, solid: impl Fn(Vec3) -> Option<bool>, marks: &[Mark], men: &[ManAt]) -> RailTrace {
    let mut out = RailTrace { end: range, ..Default::default() };
    let mut last_bore = -9.0;
    let mut dd = 1.0;
    while dd <= range {
        let p = m + d * dd;
        match solid(p) {
            None => {
                out.end = dd;
                break;
            }
            Some(true) => {
                if dd - last_bore >= RAIL_BORE_GAP_M {
                    last_bore = dd;
                    out.bores.push(p);
                }
                power -= RAIL_STEP_M;
            }
            Some(false) => {}
        }
        for mk in marks {
            let top = mk.y + VEH_TOP_M.min(mk.top + VEH_FOOT_M);
            let on = mk.pos.distance_squared(p.xz()) < mk.rad * mk.rad && p.y > mk.y - VEH_FOOT_M && p.y < top;
            if on && !out.bodies.iter().any(|(id, _)| *id == mk.id) {
                out.bodies.push((mk.id, p));
                power -= veh_cost;
            }
        }
        for u in men {
            let k = (u.at.x - p.x).powi(2) + ((u.at.y - p.y) * MAN_Y_K).powi(2) + (u.at.z - p.z).powi(2);
            if k < MAN_R2 && !out.men.contains(&(u.squad, u.man)) {
                out.men.push((u.squad, u.man));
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
        _ => None,
    }
}

/// The heavy kind of the weapon mounted, if it is one.
pub fn mounted(cat: Option<&Catalog>, lo: Option<&Loadout>) -> Option<&'static str> {
    let w = cat?.weapon(&lo?.weapon)?;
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
/// `mainHeld`: not with Shift held), and the gun's trigger stays up.
pub fn take_trigger(cat: Option<Res<Catalog>>, lo: Option<Res<Loadout>>, keys: Option<Res<ButtonInput<KeyCode>>>, mut controls: ResMut<PlayerControls>, mut h: ResMut<Heavy>) {
    h.kind = mounted(cat.as_deref(), lo.as_deref());
    if h.kind.is_none() {
        h.held = false;
        return;
    }
    if let Some(a) = h.auto_aim {
        controls.mouse = Some(a);
    }
    let shift = keys.is_some_and(|k| k.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]));
    h.held = (controls.trigger && !shift) || h.auto_hold;
    controls.trigger = false;
}

/// The world's parts a heavy weapon's shot touches.
type Strike<'w> = (ResMut<'w, VoxelMap>, ResMut<'w, Debris>, ResMut<'w, Fx>, MessageWriter<'w, super::Blast>);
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
    mut gone: Local<Vec<(IVec3, u8)>>,
    mut q: Query<(&Tank, &mut Gun, &Sight)>,
) {
    let dt = time.delta_secs();
    for b in &mut h.beams {
        b.t += dt;
    }
    h.beams.retain(|b| b.t < b.life);
    let (Some(hc), Some(cat), Some(lo)) = (hcfg, cat, lo) else { return };
    let Some(kind) = h.kind else { return };
    let Ok((tank, mut gun, sight)) = q.single_mut() else { return };
    if mission.is_some_and(|m| m.outcome != Outcome::Playing) {
        h.charge = 0.0;
        return;
    }
    let lvl = lo.lvl("gun");
    let still = tank.speed.abs() < STILL_M_S;
    let barrel = cat.weapon(&lo.weapon).map_or(cfg.gun.barrel_m, |w| w.barrel_m);
    if kind != "rail" {
        return;
    }
    let held = h.held;
    match h.rail_step(held, gun.reload <= 0.0, hc.rail_charge_s(lvl, still), hc.rail_hold, hc.rail_min, sight.aim.is_some(), dt) {
        RailStep::Wait => {}
        RailStep::Overheat => {
            gun.reload = cfg.gun.reload_s * 0.5;
            if let Some(b) = battle.as_deref_mut() {
                b.say("Equipaggio", "Condensatori surriscaldati: carica persa!");
            }
        }
        RailStep::Fire(c) => {
            let Some(aim) = sight.aim else { return };
            let off = cfg.gun.muzzle_ahead_m + barrel;
            let m = Vec3::new(tank.pos.x + tank.turret_yaw.sin() * off, tank.vy + cfg.gun.muzzle_y_m, tank.pos.y + tank.turret_yaw.cos() * off);
            let r = gun.spread * aim.dist * 0.5;
            let (ang, rr) = (h.roll() * std::f32::consts::TAU, h.roll().sqrt() * r);
            let to = Vec3::new(aim.p.x + ang.cos() * rr, aim.p.y + AIM_UP_M, aim.p.z + ang.sin() * rr);
            let d = (to - m).normalize_or(Vec3::Z);
            let range = cfg.gun.range_m * (0.5 + 0.5 * c);
            let power = hc.rail_pierce * if lvl >= 2 { hc.rail_l2 } else { 1.0 } * c;
            let (dmg, pen) = (cfg.gun.damage * c, cfg.gun.pen_mm);
            let vm = map.voxel_m;
            let water = map.ids.water;
            let men: Vec<ManAt> = inf
                .as_deref()
                .map(|i| {
                    i.squads
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| s.side == Side::Raider)
                        .flat_map(|(si, s)| s.soldiers.iter().enumerate().filter(|(_, m)| m.alive()).map(move |(mi, m)| ManAt { squad: si, man: mi, at: Vec3::new(m.pos.x, m.y + MAN_CHEST_M, m.pos.y) }))
                        .collect()
                })
                .unwrap_or_default();
            let marks: Vec<Mark> = hulls.as_deref().map(|hl| hl.marks.clone()).unwrap_or_default();
            let tr = {
                let w = &map.world;
                let solid = |p: Vec3| {
                    let v = (p / vm).floor().as_ivec3();
                    if p.y < -1.0 || !w.in_bounds(v.x, v.y, v.z) {
                        return None;
                    }
                    let mat = w.get(v.x, v.y, v.z).0;
                    Some(mat != 0 && mat != water)
                };
                rail_trace(m, d, range, power, hc.rail_veh_cost, solid, &marks, &men)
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
                for &(id, at) in &tr.bodies {
                    let own = OwnHit { damage: dmg, pen, dtype: DType::Ap };
                    hl.bursts.push(Burst { at, on: Some(id), vel: d * RAIL_SPEED, range: (at - m).length(), pierce: true, dmg: None, blast: None, horde: false, own: Some(own) });
                }
            }
            if let (Some(b), Some(i)) = (battle.as_deref_mut(), inf.as_deref_mut()) {
                for &(s, n) in &tr.men {
                    let Some(man) = i.squads.get(s).and_then(|q| q.soldiers.get(n)) else { continue };
                    let at = Vec3::new(man.pos.x, man.y + MAN_CHEST_M, man.pos.y);
                    b.blast(&cfg.ai, i, at, MAN_HIT_R, dmg, tank.pos);
                }
                // The flash: the raiders round the tank know where it is (js revealTank).
                b.hear(NoiseKind::Gun, tank.pos);
            }
            let end = m + d * tr.end;
            rail_look(&mut h, &cfg, &mut fx, m, end);
            gun.reload = cfg.gun.reload_s;
            gun.recoil = 1.0;
            gun.spread += cfg.gun.spread_fire * cfg.gun.spread_k;
        }
    }
}

/// The railgun's look (js `fireRail`, iteration 110): an electric blue rod fading over a second, arcs crackling
/// along it, a flash at each end.
fn rail_look(h: &mut Heavy, cfg: &GameConfig, fx: &mut Fx, m: Vec3, b: Vec3) {
    h.beams.push(Beam { a: m, b, col: RAIL_COL, t: 0.0, life: RAIL_LIFE, rod: Some(RAIL_ROD) });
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

/// The heavy weapons: their numbers, their state, the trigger taken before the gun and the shot after it.
pub struct HeavyPlugin;

impl Plugin for HeavyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Heavy { dice: 0x4ea71, ..Default::default() })
            .add_systems(Update, setup_heavy)
            .add_systems(FixedUpdate, take_trigger.before(PlaySet::Tank))
            .add_systems(FixedUpdate, fire_heavy.after(PlaySet::Tank).before(PlaySet::Shells).run_if(resource_exists::<VoxelMap>));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hc() -> HeavyCfg {
        let c = crate::content::data::load("data".as_ref()).unwrap().0;
        HeavyCfg::from_content(&c).unwrap()
    }

    #[test]
    fn the_rail_charges_slower_on_the_move_and_faster_with_the_fins() {
        let c = hc();
        assert_eq!(c.rail_charge_s(0, true), c.rail_charge);
        assert!((c.rail_charge_s(0, false) - c.rail_charge * c.rail_charge_move).abs() < 1e-4);
        assert!((c.rail_charge_s(1, true) - c.rail_charge * c.rail_l1).abs() < 1e-4);
        assert!((c.rail_charge_s(3, false) - c.rail_charge * c.rail_l1).abs() < 1e-4, "level 3 charges on the move as standing");
    }

    #[test]
    fn a_full_charge_held_too_long_is_lost_and_a_release_fires_it() {
        let c = hc();
        let mut h = Heavy::default();
        let step = |h: &mut Heavy, held: bool| h.rail_step(held, true, c.rail_charge, c.rail_hold, c.rail_min, true, 0.1);
        // a short tap: below the least charge, nothing goes
        assert_eq!(step(&mut h, true), RailStep::Wait);
        assert_eq!(step(&mut h, false), RailStep::Wait);
        // held to full, then released: it fires a whole charge
        for _ in 0..20 {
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
        let veh = Mark { id: 9, pos: Vec2::new(20.0, 0.0), y: 0.0, rad: 1.8, top: 2.6, aim: 1.0, moving: false };
        let man = ManAt { squad: 1, man: 2, at: Vec3::new(25.0, 0.9, 0.0) };
        let t = rail_trace(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 60.0, 7.0, 2.0, wall, &[veh], &[man]);
        assert_eq!(t.bodies.len(), 1, "the vehicle once");
        assert_eq!(t.men, vec![(1, 2)]);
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
    fn the_hud_says_charge_or_recharge() {
        let c = hc();
        let mut h = Heavy { kind: Some("rail"), charge: 0.5, ..Default::default() };
        let (s, _, bar, _) = hud_line(&h, &c, 0.0).unwrap();
        assert_eq!((s.as_str(), bar), ("Carica (tieni premuto)", Some(0.5)));
        assert_eq!(hud_line(&h, &c, 1.0).unwrap().0, "Condensatori in ricarica");
        h.kind = None;
        assert!(hud_line(&h, &c, 0.0).is_none());
    }
}
