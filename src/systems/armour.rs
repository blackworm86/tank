//! The plates of a vehicle or an obstacle and what a hit does at them (js/armour.js @35266ce, design/armour-model.md).
//!
//! - A vehicle is two boxes: the hull (turned by its heading) and, on the armed tanks, the turret (by its turret's
//!   bearing), sized from the body's radius and `hull_height_m` of its `armour.<id>` entry.
//! - A hit comes along a direction (the round's own flight, or from the shooter's eye to a point on the silhouette);
//!   the first face it enters sets the plate: its mm (`hull_front = [mm, slope]` ...) and the angle to its normal.
//! - The one simple model (production/piano-armi.md step B, the director: "Sì, unico semplice"): the plate counts
//!   its mm, no slope thickening; penetration at least the plate gets through with the whole damage, less does a
//!   share ([`pass_k`]). A piercing round (AP, a shaped charge) may glance off at a grazing angle. Our tank takes
//!   the same rule on its hull's plates.
//! - What got through may break a component behind the plate (`COMP_ZONES`): tracks (the vehicle stops for
//!   `arm_track_fix_s`), engine (slower, may burn), fuel (burns), gun (jams), ammunition (may blow up), crew.

use bevy::prelude::*;

use crate::content::data::Content;

/// A number rule of `rules.<area>`, 0 when missing.
fn rule(c: &Content, area: &str, key: &str) -> f32 {
    c.rule(area, key).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32
}

/// A plate: thickness (mm) and slope (degrees from upright).
pub type Plate = [f32; 2];

/// The faces of a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// Front.
    Front,
    /// Either side.
    Side,
    /// Rear.
    Rear,
    /// Roof.
    Top,
    /// Belly.
    Bottom,
}

impl Face {
    fn i(self) -> usize {
        self as usize
    }
}

/// A vehicle's plates: the hull's five faces, the turret's (if it has one), the hull's height.
#[derive(Clone, Debug, PartialEq)]
pub struct Plates {
    /// Front, side, rear, top, bottom.
    pub hull: [Plate; 5],
    /// The turret's, when it has one.
    pub turret: Option<[Plate; 5]>,
    /// The hull's height, metres.
    pub height: f32,
}

impl Plates {
    /// The plates of `kind` from `armour.<kind>`; a kind with none gets the JS's fallback (`armourFallback`: the
    /// class's front mm, the other faces a share of it, height 1.4).
    pub fn of(c: &Content, kind: &str, heavy: bool) -> Self {
        let Some(e) = c.entry("armour", kind) else {
            let class = if heavy { "heavy" } else if matches!(kind, "truck" | "r_spg") { "medium" } else { "light" };
            let f = rule(c, "damage", &format!("armor_mm_{class}"));
            let k = |s: &str| [f * rule(c, "damage", &format!("armor_mm_{s}")), 0.0];
            return Self { hull: [[f, 0.0], k("side"), k("rear"), k("top"), k("top")], turret: None, height: 1.4 };
        };
        let plate = |key: &str| -> Option<Plate> {
            let a = e.fields.get(key)?.as_array()?;
            let n = |i: usize| a.get(i).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|x| x as f64))).unwrap_or(0.0) as f32;
            Some([n(0), n(1)])
        };
        let set = |part: &str| -> Option<[Plate; 5]> {
            let f = plate(&format!("{part}_front"))?;
            let get = |s: &str| plate(&format!("{part}_{s}")).unwrap_or([10.0, 0.0]);
            Some([f, get("side"), get("rear"), get("top"), get("bottom")])
        };
        Self {
            hull: set("hull").unwrap_or([[10.0, 0.0]; 5]),
            turret: set("turret"),
            height: e.num("hull_height_m").unwrap_or(1.4) as f32,
        }
    }
}

/// One of a vehicle's boxes, in its own frame: half width `x`, half length `z`, bottom and top over the ground under
/// the vehicle, its centre `oz` along the hull, turned by `yaw`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmBox {
    /// The turret's box.
    pub turret: bool,
    /// Its bearing, radians.
    pub yaw: f32,
    /// Half width, half length, metres.
    pub x: f32,
    /// See `x`.
    pub z: f32,
    /// Bottom and top, metres over the vehicle's ground.
    pub y0: f32,
    /// See `y0`.
    pub y1: f32,
    /// Its centre's offset along the hull, metres.
    pub oz: f32,
}

/// A vehicle as the armour sees it: where it stands, its heading and turret, its body radius, its plates.
#[derive(Clone, Copy, Debug)]
pub struct Body<'a> {
    /// The ground under it (x, ground y, z), metres.
    pub at: Vec3,
    /// Heading and turret bearing, radians.
    pub heading: f32,
    /// See `heading`.
    pub turret_yaw: f32,
    /// Body radius, metres.
    pub rad: f32,
    /// Its plates.
    pub plates: &'a Plates,
}

impl Body<'_> {
    /// Its boxes (`armourBoxes`): hull L = rad x 1.8, W = rad x 1.15, from min(0.35, H/4) up H; the turret on top,
    /// 0.62 W wide, 0.42 L long, 0.8 m high, set back L/20.
    pub fn boxes(&self) -> Vec<ArmBox> {
        let (l, w) = (self.rad * 1.8, self.rad * 1.15);
        let y0 = (self.plates.height * 0.25).min(0.35);
        let y1 = y0 + self.plates.height;
        let mut out = vec![ArmBox { turret: false, yaw: self.heading, x: w / 2.0, z: l / 2.0, y0, y1, oz: 0.0 }];
        if self.plates.turret.is_some() {
            out.push(ArmBox { turret: true, yaw: self.turret_yaw, x: w * 0.31, z: l * 0.21, y0: y1, y1: y1 + 0.8, oz: -l * 0.05 });
        }
        out
    }

    /// The centre of the hull (or the turret's) box in the world.
    pub fn centre(&self, turret: bool) -> Vec3 {
        let bs = self.boxes();
        let b = bs.iter().find(|b| b.turret == turret).unwrap_or(&bs[0]);
        Vec3::new(self.at.x + self.heading.sin() * b.oz, self.at.y + (b.y0 + b.y1) / 2.0, self.at.z + self.heading.cos() * b.oz)
    }

    /// A point on its silhouette, from three rolls in 0..1: a box, across it, up it (`armourGeom` for a round with no
    /// flight of its own).
    pub fn silhouette(&self, k: [f32; 3]) -> Vec3 {
        let bs = self.boxes();
        let b = bs[((k[0] * bs.len() as f32) as usize).min(bs.len() - 1)];
        let ox = (k[1] - 0.5) * 1.6 * b.x;
        let oy = b.y0 + k[2] * (b.y1 - b.y0);
        let (hs, hc, rs, rc) = (self.heading.sin(), self.heading.cos(), b.yaw.sin(), b.yaw.cos());
        Vec3::new(self.at.x + hs * b.oz + rc * ox, self.at.y + oy, self.at.z + hc * b.oz - rs * ox)
    }
}

/// A world vector in a frame turned by `yaw`: (right, up, forward).
fn to_local(yaw: f32, v: Vec3) -> Vec3 {
    let (s, c) = yaw.sin_cos();
    Vec3::new(v.x * c - v.z * s, v.y, v.x * s + v.z * c)
}

/// Where a ray enters a box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    /// Distance along the ray.
    pub t: f32,
    /// The face entered.
    pub face: Face,
    /// Height on the box, 0 bottom .. 1 top.
    pub y: f32,
    /// The side it came from (+1 or -1 along the box's right).
    pub sx: f32,
    /// The ray's direction in the box's frame.
    pub d: Vec3,
}

/// Where the ray `o + d t` enters box `b` of `body`, if it does (`boxRay`).
pub fn box_ray(body: &Body, b: &ArmBox, o: Vec3, d: Vec3) -> Option<RayHit> {
    let c = Vec3::new(body.at.x + body.heading.sin() * b.oz, body.at.y, body.at.z + body.heading.cos() * b.oz);
    let (lo, dd) = (to_local(b.yaw, o - c), to_local(b.yaw, d));
    let (min, max) = ([-b.x, b.y0, -b.z], [b.x, b.y1, b.z]);
    let (oo, da) = (lo.to_array(), dd.to_array());
    let (mut tmin, mut tmax, mut ax) = (-1e9_f32, 1e9_f32, usize::MAX);
    for i in 0..3 {
        if da[i].abs() < 1e-9 {
            if oo[i] < min[i] || oo[i] > max[i] {
                return None;
            }
            continue;
        }
        let (mut t1, mut t2) = ((min[i] - oo[i]) / da[i], (max[i] - oo[i]) / da[i]);
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        if t1 > tmin {
            (tmin, ax) = (t1, i);
        }
        tmax = tmax.min(t2);
        if tmin > tmax {
            return None;
        }
    }
    if tmax < 0.0 || ax == usize::MAX {
        return None;
    }
    let face = match ax {
        2 if da[2] < 0.0 => Face::Front,
        2 => Face::Rear,
        0 => Face::Side,
        _ if da[1] < 0.0 => Face::Top,
        _ => Face::Bottom,
    };
    Some(RayHit { t: tmin, face, y: (oo[1] + da[1] * tmin - b.y0) / (b.y1 - b.y0), sx: if da[0] > 0.0 { -1.0 } else { 1.0 }, d: dd })
}

/// A plate's normal in its box's frame: a front plate sloped `a` leans back, its normal up (`plateNormal`).
pub fn plate_normal(face: Face, a: f32, sx: f32) -> Vec3 {
    let (s, c) = a.sin_cos();
    match face {
        Face::Front => Vec3::new(0.0, s, c),
        Face::Rear => Vec3::new(0.0, s, -c),
        Face::Side => Vec3::new(sx * c, s, 0.0),
        Face::Top => Vec3::Y,
        Face::Bottom => Vec3::NEG_Y,
    }
}

/// The plate a hit meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geom {
    /// On the turret.
    pub turret: bool,
    /// The face.
    pub face: Face,
    /// Its thickness (x `arm_scale`), mm, and slope, degrees.
    pub mm: f32,
    /// See `mm`.
    pub slope: f32,
    /// The angle between the round and the plate's normal, radians.
    pub theta: f32,
    /// Height on the box, 0..1.
    pub y: f32,
}

/// The plate a round flying along `d` at the point `aim` meets on `body` (`armourGeom` without hull-down: (d)).
pub fn geom(body: &Body, aim: Vec3, d: Vec3, arm_scale: f32) -> Geom {
    let d = d.normalize_or(Vec3::NEG_Z);
    let first = |o: Vec3| -> Option<(ArmBox, RayHit)> {
        body.boxes().into_iter().filter_map(|b| box_ray(body, &b, o, d).map(|h| (b, h))).min_by(|a, b| a.1.t.total_cmp(&b.1.t))
    };
    let back = |p: Vec3| p - d * 12.0;
    let (b, h) = first(back(aim)).or_else(|| first(back(body.centre(false)))).unwrap_or_else(|| {
        let b = body.boxes()[0];
        (b, RayHit { t: 0.0, face: Face::Side, y: 0.5, sx: 1.0, d: to_local(body.heading, d) })
    });
    let set = if b.turret { body.plates.turret.unwrap_or(body.plates.hull) } else { body.plates.hull };
    let pl = set[h.face.i()];
    let n = plate_normal(h.face, pl[1].to_radians(), h.sx);
    let cos = h.d.dot(n).abs().min(1.0);
    Geom { turret: b.turret, face: h.face, mm: pl[0] * arm_scale, slope: pl[1], theta: cos.acos(), y: h.y }
}

/// A round's damage type (js/damage.js `DTYPES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DType {
    /// Rifles, machine guns.
    Bullet,
    /// Blast and splinters.
    He,
    /// Armour piercing.
    Ap,
    /// A shaped charge.
    Heat,
    /// Flames.
    Fire,
}

impl DType {
    /// Its key in `dk_<type>_veh`.
    pub fn key(self) -> &'static str {
        match self {
            DType::Bullet => "bullet",
            DType::He => "he",
            DType::Ap => "ap",
            DType::Heat => "heat",
            DType::Fire => "fire",
        }
    }
}

/// What came of a hit on a plate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Res {
    /// Through.
    Pen,
    /// Stopped by the plate.
    NoPen,
    /// Glanced off.
    Ricochet,
    /// Flames: their own share, no plate.
    Partial,
}

/// A component behind the plates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comp {
    /// Tracks or wheels.
    Tracks,
    /// Engine.
    Engine,
    /// Fuel tank.
    Fuel,
    /// The gun.
    Gun,
    /// Ammunition.
    Ammo,
    /// Driver.
    Driver,
    /// Gunner.
    Gunner,
    /// Commander.
    Commander,
}

/// The armour's rules (`rules.damage.arm_*`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmRules {
    /// `arm_scale`, `arm_pen_var`, `arm_norm_ap`, `arm_ric_ap`, `arm_ric_heat` (degrees), `arm_nopen_ap`,
    /// `arm_nopen_heat`, `arm_he_k`, `arm_graze`, `arm_crit`, `arm_ext_ap`, `arm_ext_he`.
    pub scale: f32,
    /// See `scale`.
    pub pen_var: f32,
    /// See `scale`.
    pub norm_ap: f32,
    /// See `scale`.
    pub ric_ap: f32,
    /// See `scale`.
    pub ric_heat: f32,
    /// See `scale`.
    pub nopen_ap: f32,
    /// See `scale`.
    pub nopen_heat: f32,
    /// See `scale`.
    pub he_k: f32,
    /// See `scale`.
    pub graze: f32,
    /// See `scale`.
    pub crit: f32,
    /// See `scale`.
    pub ext_ap: f32,
    /// See `scale`.
    pub ext_he: f32,
    /// `arm_track_fix_s`, `arm_gun_jam_s`, `arm_engine_k`, `arm_engine_fire`, `arm_fuel_fire`, `arm_burn_s`,
    /// `arm_burn_dps`, `arm_ammo_boom`, `arm_crew_k`.
    pub track_fix_s: f32,
    /// See `track_fix_s`.
    pub gun_jam_s: f32,
    /// See `track_fix_s`.
    pub engine_k: f32,
    /// See `track_fix_s`.
    pub engine_fire: f32,
    /// See `track_fix_s`.
    pub fuel_fire: f32,
    /// See `track_fix_s`.
    pub burn_s: f32,
    /// See `track_fix_s`.
    pub burn_dps: f32,
    /// See `track_fix_s`.
    pub ammo_boom: f32,
    /// See `track_fix_s`.
    pub crew_k: f32,
    /// `pen_bullet`, `pen_heavy`, `pen_he`, `pen_heat`; `dk_<type>_veh` by [`DType`] (bullet, he, ap, heat, fire).
    pub pen_bullet: f32,
    /// See `pen_bullet`.
    pub pen_heavy: f32,
    /// See `pen_bullet`.
    pub pen_he: f32,
    /// See `pen_bullet`.
    pub pen_heat: f32,
    /// See `pen_bullet`.
    pub dk: [f32; 5],
    /// `splash_veh`, `splash_pierce`.
    pub splash_veh: f32,
    /// See `splash_veh`.
    pub splash_pierce: f32,
    /// `tactics.hd_taken`: the share a hull-down hull with no turret takes from the covered side.
    pub hd_taken: f32,
}

impl ArmRules {
    /// Read from `rules.damage`.
    pub fn from_content(c: &Content) -> Self {
        let d = |k: &str| rule(c, "damage", k);
        Self {
            scale: d("arm_scale"),
            pen_var: d("arm_pen_var"),
            norm_ap: d("arm_norm_ap"),
            ric_ap: d("arm_ric_ap"),
            ric_heat: d("arm_ric_heat"),
            nopen_ap: d("arm_nopen_ap"),
            nopen_heat: d("arm_nopen_heat"),
            he_k: d("arm_he_k"),
            graze: d("arm_graze"),
            crit: d("arm_crit"),
            ext_ap: d("arm_ext_ap"),
            ext_he: d("arm_ext_he"),
            track_fix_s: d("arm_track_fix_s"),
            gun_jam_s: d("arm_gun_jam_s"),
            engine_k: d("arm_engine_k"),
            engine_fire: d("arm_engine_fire"),
            fuel_fire: d("arm_fuel_fire"),
            burn_s: d("arm_burn_s"),
            burn_dps: d("arm_burn_dps"),
            ammo_boom: d("arm_ammo_boom"),
            crew_k: d("arm_crew_k"),
            pen_bullet: d("pen_bullet"),
            pen_heavy: d("pen_heavy"),
            pen_he: d("pen_he"),
            pen_heat: d("pen_heat"),
            dk: ["bullet", "he", "ap", "heat", "fire"].map(|t| d(&format!("dk_{t}_veh"))),
            splash_veh: d("splash_veh"),
            splash_pierce: d("splash_pierce"),
            hd_taken: rule(c, "tactics", "hd_taken"),
        }
    }

    /// The share of a type's damage that counts on a vehicle (`dtypeK`).
    pub fn dk(&self, t: DType) -> f32 {
        self.dk[t as usize]
    }
}

/// What a hit did at the plate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// Through, stopped, glanced off.
    pub res: Res,
    /// The share of the damage that counts.
    pub k: f32,
    /// The component it broke, if any.
    pub comp: Option<Comp>,
    /// The effective thickness, mm.
    pub eff: f32,
}

/// A hit of type `dt` with penetration `pen` (mm) and calibre `cal` (mm) on the plate `g` (`armourStrike`, the
/// Horde's side: no cage, no reactive blocks). `roll` gives numbers in 0..1.
pub fn strike(r: &ArmRules, g: &Geom, dt: DType, pen: f32, cal: f32, roll: &mut impl FnMut() -> f32) -> Strike {
    let mut out = Strike { res: Res::Pen, k: 1.0, comp: None, eff: g.mm };
    if dt == DType::Fire {
        out.res = Res::Partial;
        return out;
    }
    let mm = g.mm;
    let pierce = matches!(dt, DType::Ap | DType::Heat);
    if pierce {
        let pr = p_glance(r, g, dt, cal);
        if pr > 0.0 && roll() < pr {
            out.res = Res::Ricochet;
            out.k = 0.0;
            return out;
        }
        let pe = pen * (1.0 + (roll() - 0.5) * 2.0 * r.pen_var);
        out.k = pass_k(r, dt, pe, mm);
        if pe >= mm {
            out.comp = roll_comp(r, g, out.k, roll);
            return out;
        }
        out.res = Res::NoPen;
        if roll() < r.ext_ap {
            out.comp = ext_comp(g);
        }
        return out;
    }
    out.k = pass_k(r, dt, pen, mm);
    if pen >= mm {
        out.comp = roll_comp(r, g, if dt == DType::He { 1.0 } else { 0.4 }, roll);
        return out;
    }
    out.res = Res::NoPen;
    if dt == DType::He && roll() < r.ext_he {
        out.comp = ext_comp(g);
    }
    out
}

/// The share of a hit's damage a plate of `mm` lets through, by the one simple model: penetration `pen` at least the
/// plate, all of it; less, a piercing round `arm_nopen_*`, a blast `arm_he_k` times its bite over the plate, a
/// bullet the square of that bite, never under `arm_graze`. Fire is not stopped by plate (its share is `dk_fire_veh`).
///
/// ```
/// use rustline::systems::armour::{ArmRules, DType, pass_k};
/// let r = ArmRules { nopen_ap: 0.05, graze: 0.05, he_k: 0.3, ..Default::default() };
/// assert_eq!(pass_k(&r, DType::Ap, 90.0, 60.0), 1.0);
/// assert_eq!(pass_k(&r, DType::Ap, 90.0, 100.0), 0.05);
/// assert!((pass_k(&r, DType::He, 15.0, 30.0) - 0.15).abs() < 1e-6);
/// ```
pub fn pass_k(r: &ArmRules, dt: DType, pen: f32, mm: f32) -> f32 {
    if dt == DType::Fire || pen >= mm {
        return 1.0;
    }
    let q = pen / mm;
    match dt {
        DType::Ap => r.nopen_ap,
        DType::Heat => r.nopen_heat,
        DType::He => r.graze.max(r.he_k * q),
        _ => r.graze.max(q * q),
    }
}

/// The chance a piercing round of calibre `cal` glances off plate `g`: none square on, all of it past `arm_ric_*`
/// (± 5°), none when the round is three times the plate.
fn p_glance(r: &ArmRules, g: &Geom, dt: DType, cal: f32) -> f32 {
    let ang = if dt == DType::Ap { r.ric_ap } else { r.ric_heat }.to_radians();
    let w = 5f32.to_radians();
    if cal >= 3.0 * g.mm { 0.0 } else { ((g.theta - (ang - w)) / (2.0 * w)).clamp(0.0, 1.0) }
}

/// What a round would do to a plate before it is fired (js/armour.js `armourOdds`, iteration 193): the plate's
/// effective thickness, the chance it glances off and the chance it gets through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Odds {
    /// The effective thickness, mm.
    pub eff: f32,
    /// The chance it glances off (piercing rounds only).
    pub p_ric: f32,
    /// The chance it gets through, the glance taken off.
    pub p_pen: f32,
}

/// The odds of a hit of type `dt` with penetration `pen` (mm) and calibre `cal` (mm) on the plate `g`: the same
/// rules as [`strike`], without the dice.
pub fn odds(r: &ArmRules, g: &Geom, dt: DType, pen: f32, cal: f32) -> Odds {
    let pierce = matches!(dt, DType::Ap | DType::Heat);
    let eff = g.mm;
    if !pierce {
        return Odds { eff, p_ric: 0.0, p_pen: if pen >= eff { 1.0 } else { 0.0 } };
    }
    let p_ric = p_glance(r, g, dt, cal);
    let v = r.pen_var;
    let p = if v > 0.0 { ((pen * (1.0 + v) - eff) / (2.0 * v * pen)).clamp(0.0, 1.0) } else if pen >= eff { 1.0 } else { 0.0 };
    Odds { eff, p_ric, p_pen: (1.0 - p_ric) * p }
}

/// A face's name on the sight (js/armour.js `FACE_NAME`).
pub fn face_name(f: Face) -> &'static str {
    match f {
        Face::Front => "fronte",
        Face::Side => "fianco",
        Face::Rear => "retro",
        Face::Top => "tetto",
        Face::Bottom => "fondo",
    }
}

/// A component behind the plate, with chance `arm_crit x k` (`rollComp`, `COMP_ZONES`).
fn roll_comp(r: &ArmRules, g: &Geom, k: f32, roll: &mut impl FnMut() -> f32) -> Option<Comp> {
    use Comp::*;
    if roll() >= r.crit * k {
        return None;
    }
    // None: one of the crew, which the JS rolls among the three
    const C: Option<Comp> = None;
    let zone: &[(Option<Comp>, f32)] = if g.turret {
        &[(Some(Gun), 2.0), (Some(Gunner), 2.0), (Some(Commander), 1.0), (Some(Ammo), 1.0)]
    } else {
        match g.face {
            Face::Side if g.y < 0.4 => &[(Some(Tracks), 4.0)],
            Face::Side => &[(Some(Ammo), 2.0), (C, 2.0), (Some(Engine), 1.0)],
            Face::Front => &[(Some(Driver), 3.0), (Some(Tracks), 2.0), (Some(Ammo), 1.0)],
            Face::Rear => &[(Some(Engine), 4.0), (Some(Fuel), 1.0)],
            Face::Top => &[(Some(Engine), 2.0), (C, 2.0), (Some(Ammo), 1.0)],
            Face::Bottom => &[(Some(Tracks), 2.0), (C, 2.0), (Some(Engine), 1.0)],
        }
    };
    let sum: f32 = zone.iter().map(|z| z.1).sum();
    let mut x = roll() * sum;
    let pick = zone.iter().find(|(_, w)| {
        x -= w;
        x <= 0.0
    });
    let c = pick.unwrap_or(&zone[0]).0;
    Some(c.unwrap_or_else(|| [Driver, Gunner, Commander][((roll() * 3.0) as usize).min(2)]))
}

/// [`roll_comp`] where only the face, turret or hull and the height on it are known (our tank, whose damage keeps
/// the per-face share: `own_damage`).
pub fn roll_comp_at(r: &ArmRules, turret: bool, face: Face, y: f32, k: f32, roll: &mut impl FnMut() -> f32) -> Option<Comp> {
    roll_comp(r, &Geom { turret, face, mm: 0.0, slope: 0.0, theta: 0.0, y }, k, roll)
}

/// An outside part a round that did not get through can still break: the gun on the turret, the tracks low on the
/// hull's front or side (`extComp`).
fn ext_comp(g: &Geom) -> Option<Comp> {
    if g.turret {
        Some(Comp::Gun)
    } else if matches!(g.face, Face::Side | Face::Front) && g.y < 0.45 {
        Some(Comp::Tracks)
    } else {
        None
    }
}

/// A vehicle's components: 0 whole, 1 damaged, 2 wrecked; until when a track is off, the gun jammed, it burns.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Comps {
    /// Levels.
    pub tracks: u8,
    /// See `tracks`.
    pub engine: u8,
    /// See `tracks`.
    pub gun: u8,
    /// See `tracks`.
    pub driver: u8,
    /// See `tracks`.
    pub gunner: u8,
    /// See `tracks`.
    pub commander: u8,
    /// Fight seconds until the track is back on, the gun unjammed, the fire out.
    pub tracks_t: f32,
    /// See `tracks_t`.
    pub gun_t: f32,
    /// See `tracks_t`.
    pub burn_t: f32,
    /// Fight seconds until an electric arc's stun wears off: it neither moves nor fires till then (production/piano-armi.md H).
    pub stun_t: f32,
    /// The last component hit and when, for the label over it.
    pub hit: Option<(Comp, f32)>,
    /// Fight seconds until a sniper's anti-materiel shot wears off (design/soldati.md §5): its speed × `slow_k` till
    /// then ([`Comps::slow`]).
    pub slow_t: f32,
    /// See `slow_t`.
    pub slow_k: f32,
}

impl Comps {
    /// Component `c` hit at `now` (`armourComp`, a Horde vehicle): its effect. True when the ammunition blew it up.
    pub fn hit(&mut self, r: &ArmRules, c: Comp, now: f32, roll: &mut impl FnMut() -> f32) -> bool {
        self.hit = Some((c, now));
        match c {
            Comp::Ammo => return roll() < r.ammo_boom,
            Comp::Fuel | Comp::Engine => {
                if c == Comp::Engine {
                    self.engine = (self.engine + 1).min(2);
                }
                if roll() < if c == Comp::Fuel { r.fuel_fire } else { r.engine_fire } {
                    self.burn_t = now + r.burn_s;
                }
            }
            Comp::Tracks => {
                self.tracks = 1;
                self.tracks_t = now + r.track_fix_s;
            }
            Comp::Gun => {
                self.gun = (self.gun + 1).min(2);
                self.gun_t = now + r.gun_jam_s;
            }
            Comp::Driver => self.driver = (self.driver + 1).min(2),
            Comp::Gunner => self.gunner = (self.gunner + 1).min(2),
            Comp::Commander => self.commander = (self.commander + 1).min(2),
        }
        false
    }

    /// Slowed by a sniper's anti-materiel shot at `now`: × `k` of its speed for `secs` seconds (design/soldati.md §5).
    pub fn slow(&mut self, now: f32, k: f32, secs: f32) {
        (self.slow_t, self.slow_k) = (now + secs, k);
    }

    /// The speed share its components leave (`cmpSpeedK`): none with a track off, none with the engine wrecked, the
    /// engine's share when damaged, less with the driver hurt; × `slow_k` while a sniper's shot slows it.
    pub fn speed_k(&self, r: &ArmRules, now: f32) -> f32 {
        if now < self.stun_t || (self.tracks > 0 && now < self.tracks_t) {
            return 0.0;
        }
        let eng = match self.engine {
            0 => 1.0,
            1 => r.engine_k,
            _ => 0.0,
        };
        let k = eng * if self.driver > 0 { 0.5 + 0.5 * crew_k(r, self.driver) } else { 1.0 };
        if now < self.slow_t { k * self.slow_k } else { k }
    }

    /// True while its gun cannot fire (`gunDown`).
    pub fn gun_down(&self, now: f32) -> bool {
        now < self.stun_t || self.gun >= 2 || (self.gun == 1 && now < self.gun_t)
    }

    /// True while it burns.
    pub fn burning(&self, now: f32) -> bool {
        now < self.burn_t
    }

    /// Each step: a track back on when its time is up.
    pub fn mend(&mut self, now: f32) {
        if self.tracks > 0 && now >= self.tracks_t {
            self.tracks = 0;
        }
    }
}

/// A crewman's share of his job left (`crewK`).
pub fn crew_k(r: &ArmRules, lv: u8) -> f32 {
    match lv {
        0 => 1.0,
        1 => r.crew_k,
        _ => r.crew_k * r.crew_k,
    }
}

/// The label of a component hit (`COMP_NAME`).
pub fn comp_name(c: Comp) -> &'static str {
    match c {
        Comp::Tracks => "CINGOLO!",
        Comp::Engine => "MOTORE!",
        Comp::Fuel => "SERBATOIO!",
        Comp::Gun => "CANNONE!",
        Comp::Ammo => "MUNIZIONI!",
        Comp::Driver => "PILOTA FERITO",
        Comp::Gunner => "CANNONIERE FERITO",
        Comp::Commander => "CAPOCARRO FERITO",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Content {
        crate::content::data::load("data".as_ref()).unwrap().0
    }

    /// A numbers source that always gives `x`.
    fn fixed(x: f32) -> impl FnMut() -> f32 {
        move || x
    }

    #[test]
    fn the_plates_are_read_and_a_kind_without_any_falls_back_on_its_class() {
        let c = data();
        let t = Plates::of(&c, "r_tank", true);
        // the SCALA sheet's medium tank, no slope (production/piano-armi.md step B)
        assert_eq!(t.hull[0], [100.0, 0.0]);
        assert_eq!(t.turret.unwrap()[0], [100.0, 0.0]);
        assert_eq!(t.turret.unwrap()[4], [10.0, 0.0], "no turret_bottom: 10 mm, as the JS's [10, 0]");
        assert!(Plates::of(&c, "bike", false).turret.is_none());
        let none = Plates::of(&c, "nothing", true);
        assert_eq!(none.hull[0][0], 100.0);
        assert!((none.hull[1][0] - 60.0).abs() < 1e-3);
    }

    #[test]
    fn a_round_meets_the_face_it_flies_into_square_on_a_plate_without_slope() {
        let c = data();
        let p = Plates::of(&c, "r_tank", true);
        // heading 0: the hull's front looks along +z; turret turned away so a level shot meets the hull
        let body = Body { at: Vec3::ZERO, heading: 0.0, turret_yaw: 0.0, rad: 2.5, plates: &p };
        let mid = body.centre(false);
        let front = geom(&body, mid, Vec3::NEG_Z, 1.0);
        assert_eq!((front.face, front.turret), (Face::Front, false));
        assert!(front.theta < 0.01, "a level round on an upright plate: {}", front.theta.to_degrees());
        let side = geom(&body, mid, Vec3::X, 1.0);
        assert_eq!(side.face, Face::Side);
        assert!(side.theta < 0.01);
        let rear = geom(&body, mid, Vec3::Z, 1.0);
        assert_eq!(rear.face, Face::Rear);
        let top = geom(&body, body.centre(true), Vec3::NEG_Y, 1.0);
        assert!(top.turret && top.face == Face::Top);
        // the turret's front when the round comes high from ahead
        let tf = geom(&body, body.centre(true), Vec3::NEG_Z, 1.0);
        assert!(tf.turret && tf.face == Face::Front && (tf.mm - 100.0).abs() < 1e-3);
    }

    #[test]
    fn piercing_rounds_get_through_plate_under_their_pen_glance_off_grazing_and_bullets_only_scratch_a_tank() {
        let r = ArmRules::from_content(&data());
        let g = |mm: f32, deg: f32| Geom { turret: false, face: Face::Side, mm, slope: 0.0, theta: deg.to_radians(), y: 0.6 };
        // AP 110 mm on a 35 mm side, square on: through, and cleanly
        let s = strike(&r, &g(35.0, 0.0), DType::Ap, 110.0, 75.0, &mut fixed(0.5));
        assert_eq!(s.res, Res::Pen);
        assert!((s.k - 1.0).abs() < 1e-4);
        // on 120 mm it does not, at any angle short of a glance: the plate counts its mm, no slope
        let s = strike(&r, &g(120.0, 40.0), DType::Ap, 110.0, 75.0, &mut fixed(0.99));
        assert_eq!(s.res, Res::NoPen);
        assert!((s.k - r.nopen_ap).abs() < 1e-4);
        // at 85° from the normal it glances off
        let s = strike(&r, &g(70.0, 85.0), DType::Ap, 110.0, 75.0, &mut fixed(0.1));
        assert_eq!(s.res, Res::Ricochet);
        assert_eq!(s.k, 0.0);
        // a rifle round (4 mm) on 35 mm: the graze
        let s = strike(&r, &g(35.0, 0.0), DType::Bullet, r.pen_bullet, 8.0, &mut fixed(0.99));
        assert_eq!(s.res, Res::NoPen);
        assert!((s.k - r.graze).abs() < 1e-4);
        // and on a bike's 4 mm: through
        let s = strike(&r, &g(4.0, 0.0), DType::Bullet, r.pen_bullet, 8.0, &mut fixed(0.99));
        assert_eq!(s.res, Res::Pen);
        // blast on a plate it cannot break: arm_he_k x its bite over the plate
        let s = strike(&r, &g(30.0, 0.0), DType::He, r.pen_he, 75.0, &mut fixed(0.99));
        assert!((s.k - (r.he_k * r.pen_he / 30.0).max(r.graze)).abs() < 1e-4);
    }

    #[test]
    fn the_odds_say_through_on_thin_plate_glance_off_steep_and_never_for_a_blast_it_cannot_break() {
        // Arrange
        let r = ArmRules::from_content(&data());
        let g = |mm: f32, deg: f32| Geom { turret: false, face: Face::Side, mm, slope: 0.0, theta: deg.to_radians(), y: 0.6 };
        // Act, assert: AP 110 mm on a 35 mm side square on: surely through
        let o = odds(&r, &g(35.0, 0.0), DType::Ap, 110.0, 75.0);
        assert_eq!((o.p_ric, o.p_pen), (0.0, 1.0));
        // on 120 mm: never, and the plate counts its own mm at any angle
        let o = odds(&r, &g(120.0, 40.0), DType::Ap, 110.0, 75.0);
        assert!(o.eff == 120.0 && o.p_pen == 0.0, "{o:?}");
        // on 100 mm at 40°: through, no slope thickening
        assert_eq!(odds(&r, &g(100.0, 40.0), DType::Ap, 110.0, 75.0).p_pen, 1.0);
        // at 85° from the normal it glances off
        let o = odds(&r, &g(70.0, 85.0), DType::Ap, 110.0, 75.0);
        assert_eq!(o.p_ric, 1.0);
        assert_eq!(o.p_pen, 0.0);
        // a blast: all or nothing
        assert_eq!(odds(&r, &g(30.0, 0.0), DType::He, r.pen_he, 75.0).p_pen, if r.pen_he >= 30.0 { 1.0 } else { 0.0 });
        // the odds and the dice agree: where the odds say surely through, the strike gets through at any roll
        for x in [0.01, 0.5, 0.99] {
            assert_eq!(strike(&r, &g(35.0, 0.0), DType::Ap, 110.0, 75.0, &mut fixed(x)).res, Res::Pen);
        }
    }

    #[test]
    fn a_vehicle_a_sniper_slowed_goes_at_its_share_of_speed_till_the_shot_wears_off() {
        // Arrange
        let r = ArmRules::from_content(&data());
        let mut cm = Comps::default();
        // Act
        cm.slow(20.0, 0.5, 10.0);
        // Assert
        assert_eq!(cm.speed_k(&r, 19.0), 0.5, "slowed from the shot");
        assert_eq!(cm.speed_k(&r, 29.9), 0.5);
        assert_eq!(cm.speed_k(&r, 30.1), 1.0, "its full speed again 10 s on");
    }

    #[test]
    fn a_track_stops_a_vehicle_till_it_is_mended_and_an_engine_slows_it() {
        let r = ArmRules::from_content(&data());
        let mut cm = Comps::default();
        assert!(!cm.hit(&r, Comp::Tracks, 10.0, &mut fixed(0.99)));
        assert_eq!(cm.speed_k(&r, 12.0), 0.0);
        cm.mend(10.0 + r.track_fix_s + 0.1);
        assert_eq!(cm.speed_k(&r, 10.0 + r.track_fix_s + 0.1), 1.0);
        cm.hit(&r, Comp::Engine, 40.0, &mut fixed(0.99));
        assert!((cm.speed_k(&r, 41.0) - r.engine_k).abs() < 1e-4);
        assert!(!cm.burning(41.0), "0.99 is over the engine's fire chance");
        cm.hit(&r, Comp::Fuel, 42.0, &mut fixed(0.01));
        assert!(cm.burning(43.0) && !cm.burning(42.0 + r.burn_s + 0.1));
        cm.hit(&r, Comp::Gun, 50.0, &mut fixed(0.5));
        assert!(cm.gun_down(51.0) && !cm.gun_down(50.0 + r.gun_jam_s + 0.1));
        assert!(!cm.hit(&r, Comp::Ammo, 60.0, &mut fixed(0.0)), "arm_ammo_boom 0: no vehicle blows up (production/piano-armi.md B)");
    }
}
