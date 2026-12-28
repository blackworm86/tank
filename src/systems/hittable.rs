//! Things that are hit and destroyed whole (P15 (b2)): the Horde's vehicles and the map's polygonal obstacles (car
//! wrecks, barrels, hay bales, cheval-de-frise, bins: the director's rule, voxels only for terrain, buildings and
//! cover). One damage for all, from js/systems/combat.js `explode`/`dmgTo` and js/armour.js @35266ce.
//!
//! - A [`Hittable`]: id, hit points, its plates (`armour.<id>`, else its class's fallback), body radius and height,
//!   components, when it died. The Horde keeps one in each vehicle; an obstacle is an entity with a `Hittable` and
//!   a `Transform` (its foot on the ground, turned by its heading), its id from [`PROP_BASE`] up.
//! - Each owner sets its live bodies as [`Mark`]s in [`Hulls`] ([`Hulls::set_marks`]). The gun's flight
//!   ([`shell_meets`], one line in `fly_shells`) bursts on a body it passes through and queues every burst; the
//!   player's men and the coax fire at the marked bodies they see (`Battle::hulls`, filled by [`relay`]).
//! - [`relay`] passes the bursts and the men's hits on as messages ([`Burst`], [`SmallHit`]); each owner reads them
//!   and runs [`hit_body`] on its own: the plate the hit meets, what gets through, a component, the hit points.
//! - When one has no hit points left its owner sends [`Destroyed`]; what it becomes is the owner's (the vehicle a
//!   burning wreck, the obstacle its broken model or nothing). [`props_take_hits`] does it all for the obstacles.

use std::collections::HashMap;

use bevy::prelude::*;

use super::{
    armour::{ArmRules, Body, Comp, Comps, DType, Face, Plates, Res as Got, geom, strike},
    combat::{Battle, CombatCfg, HullMark},
    gunnery::{Flight, GunCfg, Shell},
};
use crate::{
    config::GameConfig,
    content::{data::Content, shells::ShellDef},
};

/// The first id of an obstacle: the vehicles' ids stay under it.
pub const PROP_BASE: u32 = 1 << 20;

/// Something hit and destroyed whole.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct Hittable {
    /// Its id: a vehicle's under [`PROP_BASE`], an obstacle's from it up.
    pub id: u32,
    /// Its plates' entry (`armour.<id>`); with none, the class fallback (`heavy`: a tank's class).
    pub armour: String,
    /// See `armour`.
    pub heavy: bool,
    /// Hit points, and the most.
    pub hp: f32,
    /// See `hp`.
    pub max_hp: f32,
    /// Body radius (m) and its height over the ground a round passes through (m).
    pub rad: f32,
    /// See `rad`.
    pub top: f32,
    /// Its components and its fire.
    pub comps: Comps,
    /// When it was destroyed (fight seconds).
    pub dead_t: Option<f32>,
    /// The bearings it stands hull-down toward (empty while it moves; P15 (d), js/systems/hulldown.js).
    pub crest: crate::systems::hulldown::Crest,
}

impl Hittable {
    /// A whole one.
    pub fn new(id: u32, armour: &str, heavy: bool, hp: f32, rad: f32, top: f32) -> Self {
        Self { id, armour: armour.to_owned(), heavy, hp, max_hp: hp, rad, top, comps: Comps::default(), dead_t: None, crest: Default::default() }
    }

    /// Not destroyed.
    pub fn alive(&self) -> bool {
        self.hp > 0.0
    }

    /// A wreck on the field at `now`: destroyed less than `wreck_s` ago.
    pub fn wreck(&self, now: f32, wreck_s: f32) -> bool {
        self.dead_t.is_some_and(|t| now - t < wreck_s)
    }

    /// Each step while alive: a track back on when mended; burning, it loses `arm_burn_dps`. True while it burns.
    pub fn tick(&mut self, r: &ArmRules, now: f32, dt: f32) -> bool {
        if !self.alive() {
            return false;
        }
        self.comps.mend(now);
        let burning = self.comps.burning(now);
        if burning {
            self.hp -= r.burn_dps * dt;
        }
        burning
    }

    /// Marks it dead at `now` if it has no hit points left and was not yet: true then (send [`Destroyed`]).
    pub fn settle(&mut self, now: f32) -> bool {
        if self.hp <= 0.0 && self.dead_t.is_none() {
            self.hp = 0.0;
            self.dead_t = Some(now);
            return true;
        }
        false
    }
}

/// A live body as the gun and the men see it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// Its id.
    pub id: u32,
    /// Where it stands (x, z), its ground's height, metres.
    pub pos: Vec2,
    /// See `pos`.
    pub y: f32,
    /// Body radius and height, metres: a round inside the cylinder bursts on it.
    pub rad: f32,
    /// See `rad`.
    pub top: f32,
    /// The height aimed at over its ground, metres.
    pub aim: f32,
    /// Whether it drives.
    pub moving: bool,
    /// Its hull's front, side and rear plates, mm (0 for an obstacle), and its heading (forward is (sin, cos)): what
    /// an AP round meets on the way through (the 105's, production/piano-armi.md D).
    pub mm: [f32; 3],
    /// See `mm`.
    pub yaw: f32,
}

impl Mark {
    /// The plate, mm, a round flying along `d` meets: the front within 45° of the nose, the rear within 45° of the
    /// tail, a side otherwise.
    pub fn mm_facing(&self, d: Vec3) -> f32 {
        let fwd = Vec2::new(self.yaw.sin(), self.yaw.cos());
        let c = fwd.dot(-d.xz().normalize_or_zero());
        let half = std::f32::consts::FRAC_1_SQRT_2;
        if c > half {
            self.mm[0]
        } else if c < -half {
            self.mm[2]
        } else {
            self.mm[1]
        }
    }
}

/// One of the tank's rounds bursting: on a body (a direct hit) or anywhere (its splash).
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    /// Where, metres.
    pub at: Vec3,
    /// The body it struck, if it struck one.
    pub on: Option<u32>,
    /// Its flight's velocity, m/s.
    pub vel: Vec3,
    /// How far it flew (x, z), metres: a piercing round's bite falls with it.
    pub range: f32,
    /// A piercing round.
    pub pierce: bool,
    /// Its own damage and blast (m), when it is not the tank's gun's: a mine, a raider's round.
    pub dmg: Option<f32>,
    /// See `dmg`.
    pub blast: Option<f32>,
    /// Fired by the Horde: its own vehicles take none of it (no friendly fire, `friendly_fire` 0).
    pub horde: bool,
    /// The gun's round (a Colpo, production/piano-armi.md step C): its damage type and penetration on the body it
    /// struck; its damage and blast are `dmg` and `blast`. `None` for the others.
    pub shot: Option<(DType, f32)>,
    /// A Colpo's blast wave: its penetration, mm, on a vehicle near it (production/piano-armi.md C2); `None`: the
    /// splash's `pen_he`.
    pub shock: Option<f32>,
    /// A heavy weapon's direct hit (js/systems/heavyweapons.js): its own damage, penetration and type in place of the
    /// gun's, and no splash on the others. `None` for the gun's rounds.
    pub own: Option<OwnHit>,
}

/// A heavy weapon's own numbers on a body it strikes (the railgun's line, the laser's beam).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnHit {
    /// Damage before the plates.
    pub damage: f32,
    /// Penetration, mm.
    pub pen: f32,
    /// The type of the hit.
    pub dtype: DType,
    /// Seconds a vehicle it strikes stands stunned, its engine and gun dead (the electric arc, production/piano-armi.md
    /// H); 0 for the others. A stunning hit with no damage leaves the plates alone.
    pub stun_s: f32,
}

/// A rifle or coax round of the player's side that hit body `id`.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct SmallHit {
    /// The body.
    pub id: u32,
    /// From the muzzle, metres.
    pub from: Vec3,
    /// Its damage before the plates.
    pub damage: f32,
    /// The armour it goes through and its calibre, mm: a heavy small arm's (the plasma, the railgun, design/
    /// ratti-nuove-unita.md §2); 0 a rifle round's.
    pub pen: f32,
    /// See `pen`.
    pub cal: f32,
}

/// A body destroyed: its id, where (its foot), its plates' entry.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Destroyed {
    /// Its id.
    pub id: u32,
    /// Where it stood, metres.
    pub at: Vec3,
    /// Its `armour` entry (its kind).
    pub kind: String,
}

/// The live bodies, the bursts not yet passed on, the plates read and the armour's rules.
#[derive(Resource, Clone, Debug, Default)]
pub struct Hulls {
    /// The live bodies, set by their owners each frame.
    pub marks: Vec<Mark>,
    /// Bursts not yet passed on (by [`relay`]).
    pub bursts: Vec<Burst>,
    /// The armour's rules, read at the first step with the content.
    pub arm: Option<ArmRules>,
    plates: HashMap<String, Plates>,
    dice: u32,
}

impl Hulls {
    /// The owner's live bodies: the marks whose id `mine` takes are replaced by `marks`.
    pub fn set_marks(&mut self, mine: impl Fn(u32) -> bool, marks: impl IntoIterator<Item = Mark>) {
        self.marks.retain(|m| !mine(m.id));
        self.marks.extend(marks);
    }

    /// The plates of entry `id` (read once).
    pub fn plates(&mut self, c: &Content, id: &str, heavy: bool) -> &Plates {
        self.plates.entry(id.to_owned()).or_insert_with(|| Plates::of(c, id, heavy))
    }

    /// The armour's rules, read once.
    pub fn rules(&mut self, c: &Content) -> ArmRules {
        self.arm.get_or_insert_with(|| ArmRules::from_content(c)).clone()
    }

    /// A number in 0..1.
    pub fn roll(&mut self) -> f32 {
        next(&mut self.dice)
    }
}

/// A number in 0..1 from a xorshift state.
pub fn next(x: &mut u32) -> f32 {
    let mut v = (*x).max(1);
    v ^= v << 13;
    v ^= v >> 17;
    v ^= v << 5;
    *x = v;
    (v >> 8) as f32 / (1u32 << 24) as f32
}

/// After a round's flight step from `from`: if it passed through a marked body before its end, it bursts there (a
/// direct hit). Every burst is queued in `hulls`. Returns the flight as it ends: `Hit` at the body, or as it was.
pub fn shell_meets(hulls: Option<&mut Hulls>, cfg: &GameConfig, from: Vec3, shell: &Shell, flight: Flight) -> Flight {
    let Some(h) = hulls else { return flight };
    let end = match flight {
        Flight::Hit(p) => p,
        _ => shell.pos,
    };
    let def = cfg.shell.get(shell.kind);
    let pierce = def.is_some_and(|d| d.pierce);
    let range = |p: Vec3| (p.xz() - shell.origin).length();
    // the Colpo's multipliers on the gun's damage and penetration (the COLPI sheet), its charge's reach on men and
    // vehicles and its blast wave's penetration (production/piano-armi.md C2)
    let kg = def.map(|d| d.kg(cfg.gun.calibre_mm, cfg.damage.charge_shell_k));
    let dmg = def.map(|d| cfg.gun.damage * d.damage_k * shell.dmg_k);
    let blast = def.zip(kg).map(|(d, kg)| crate::world::damage::men_reach_m(&cfg.damage, kg, d.frag));
    let shock = kg.map(|kg| crate::world::damage::shock_pen_mm(&cfg.damage, kg));
    let shot = |p: Vec3| def.map(|d| colpo(d, &cfg.gun, range(p)));
    let n = ((end - from).length() / 0.25).ceil().max(1.0) as usize;
    for i in 1..=n {
        let p = from.lerp(end, i as f32 / n as f32);
        if let Some(m) = h.marks.iter().find(|m| m.pos.distance_squared(p.xz()) < m.rad * m.rad && p.y > m.y - 0.2 && p.y < m.y + m.top) {
            h.bursts.push(Burst { at: p, on: Some(m.id), vel: shell.vel, range: range(p), pierce, dmg, blast, horde: false, shot: shot(p), shock, own: None });
            return Flight::Hit(p);
        }
    }
    if let Flight::Hit(p) = flight {
        h.bursts.push(Burst { at: p, on: None, vel: shell.vel, range: range(p), pierce, dmg, blast, horde: false, shot: shot(p), shock, own: None });
    }
    flight
}

/// Whether a piercing round of `pen` mm flying along `vel` goes through body `m` (its plate on that side is no
/// thicker): the 105's AP flies on past it (production/piano-armi.md D).
pub fn goes_through(m: &Mark, pen: f32, vel: Vec3) -> bool {
    pen >= m.mm_facing(vel)
}

/// A Colpo's damage type and penetration from the gun `gun` at `range` metres (production/piano-armi.md step C): AP
/// and HEAT pierce with the gun's penetration times theirs (AP losing `pen_drop_k` a 100 m), FRAG bursts with its
/// share of it, INC burns; an HE round bursts with `rules.damage.pen_he` (`None`: the caller's).
pub fn colpo(def: &ShellDef, gun: &GunCfg, range: f32) -> (DType, f32) {
    let pen = def.pen(gun.pen_mm, range, gun.ap_falloff_min);
    match def.dtype.as_str() {
        "ap" => (DType::Ap, pen),
        "heat" => (DType::Heat, pen),
        "fire" => (DType::Fire, 0.0),
        "frag" => (DType::He, pen),
        _ => (DType::He, -1.0),
    }
}

/// What hits a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitIn {
    /// One of the tank's rounds: on it, or its splash.
    Burst(Burst),
    /// A rifle or coax round, from the muzzle, with its damage before the plates, and three rolls for the point of
    /// the silhouette it struck.
    Bullet {
        /// From the muzzle, metres.
        from: Vec3,
        /// Damage before the plates.
        damage: f32,
        /// The rolls.
        k: [f32; 3],
        /// The armour it goes through and its calibre, mm (a heavy small arm's); 0 a rifle round's, `pen_bullet`.
        pen: f32,
        /// See `pen`.
        cal: f32,
    },
}

/// The numbers a hit needs: the armour's, the gun's and the blast's.
#[derive(Clone, Copy, Debug)]
pub struct HitCtx<'a> {
    /// `rules.damage.arm_*`, `pen_*`, `dk_*`, `splash_*`.
    pub r: &'a ArmRules,
    /// The tank's gun: its damage, blast, penetration and its fall with range.
    pub gun: &'a GunCfg,
    /// `blast_k`, `ap_blast_k`.
    pub combat: &'a CombatCfg,
}

/// What a hit did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    /// Hit points taken.
    pub amt: f32,
    /// Through, stopped, glanced off.
    pub res: Got,
    /// The type of the hit.
    pub dtype: DType,
    /// The face and box it met, the plate's effective mm.
    pub face: Face,
    /// See `face`.
    pub turret: bool,
    /// See `face`.
    pub eff: f32,
    /// The component it broke, and whether the ammunition blew up.
    pub comp: Option<Comp>,
    /// See `comp`.
    pub boom: bool,
    /// Where it came from (x, z), when it knows.
    pub from: Option<Vec2>,
}

/// Hit `hit` on the live body `h` (`body`: where it stands, how turned, its plates) at `now`: `None` when it is out
/// of the hit's reach (a burst on another, too far for its splash). The plate, what gets through (`dk_<type>_veh`
/// times its share), a component; the hit points taken (`dmgTo` with `armourStrike`, `explode`'s splash).
pub fn hit_body(cx: &HitCtx, h: &mut Hittable, body: &Body, hit: &HitIn, now: f32, roll: &mut dyn FnMut() -> f32) -> Option<Outcome> {
    if !h.alive() {
        return None;
    }
    let (r, gun) = (cx.r, cx.gun);
    let (aim, d, dt, pen, cal, dmg, from) = match *hit {
        // A heavy weapon's hit: its own numbers on the body it struck, nothing on the others.
        HitIn::Burst(Burst { own: Some(o), on, at, vel, range, .. }) => {
            if on != Some(h.id) {
                return None;
            }
            if o.stun_s > 0.0 {
                h.comps.stun_t = h.comps.stun_t.max(now + o.stun_s);
                if o.damage <= 0.0 {
                    return None;
                }
            }
            (at, vel, o.dtype, o.pen, 75.0, o.damage, Some(at.xz() - vel.xz().normalize_or_zero() * range.max(1.0)))
        }
        HitIn::Burst(b) if b.on == Some(h.id) => {
            let (dt, pen) = match b.shot {
                Some((dt, pen)) if pen >= 0.0 => (dt, pen),
                Some((dt, _)) => (dt, r.pen_he),
                None if b.pierce => (DType::Ap, gun.pen_mm * (1.0 - b.range / gun.ap_falloff_m.max(1.0)).max(gun.ap_falloff_min)),
                None => (DType::He, r.pen_he),
            };
            (b.at, b.vel, dt, pen, 75.0, b.dmg.unwrap_or(gun.damage), Some(b.at.xz() - b.vel.xz().normalize_or_zero() * b.range))
        }
        HitIn::Burst(b) => {
            // a Colpo's reach is its charge's already (piano-armi.md C2); another piercing round's the AP share
            let ap = b.pierce && b.shot.is_none();
            let reach = if b.shot.is_some() {
                b.blast.unwrap_or(gun.blast_m)
            } else {
                b.blast.unwrap_or(gun.blast_m) * cx.combat.blast_k * if ap { cx.combat.ap_blast_k } else { 1.0 }
            };
            let centre = body.at + Vec3::Y * 0.9;
            let (dd, rr) = (centre.distance(b.at), reach + h.rad * 0.6);
            if dd >= rr {
                return None;
            }
            let a = b.dmg.unwrap_or(gun.damage) * (1.0 - dd / rr) * r.splash_veh * if ap { r.splash_pierce } else { 1.0 };
            (centre, centre - b.at, DType::He, b.shock.unwrap_or(r.pen_he), 75.0, a, None)
        }
        HitIn::Bullet { from, damage, k, pen, cal } => {
            let aim = body.silhouette(k);
            let (pen, cal) = (if pen > 0.0 { pen } else { r.pen_bullet }, if cal > 0.0 { cal } else { 8.0 });
            (aim, aim - from, DType::Bullet, pen, cal, damage, Some(from.xz()))
        }
    };
    let mut g = geom(body, aim, d, r.scale);
    // hull-down toward the shooter (js/armour.js armourGeom): the crest hides the hull, the turret takes the hit, or
    // with no turret the hull takes `hd_taken` of it
    let mut hd = false;
    if let Some(src) = from
        && !g.turret
        && g.face != Face::Top
        && h.crest.covers(src - body.at.xz())
    {
        let t = body.centre(true);
        let tg = geom(body, t, t - Vec3::new(src.x, t.y, src.y), r.scale);
        if body.plates.turret.is_some() && tg.turret { g = tg } else { hd = true }
    }
    let mut rl = || roll();
    let s = strike(r, &g, dt, pen, cal, &mut rl);
    let amt = dmg * r.dk(dt) * s.k * if hd { r.hd_taken } else { 1.0 };
    h.hp -= amt;
    let mut boom = false;
    if let Some(c) = s.comp
        && h.alive()
    {
        boom = h.comps.hit(r, c, now, &mut rl);
        if boom {
            h.hp = 0.0;
        }
    }
    Some(Outcome { amt, res: s.res, dtype: dt, face: g.face, turret: g.turret, eff: s.eff, comp: s.comp, boom, from })
}

/// Each frame: the bursts the gun's flight queued and the men's hits on the bodies go out as messages; the marked
/// bodies are given to the men's fire (`Battle::hulls`).
pub fn relay(hulls: Option<ResMut<Hulls>>, battle: Option<ResMut<Battle>>, mut bursts: MessageWriter<Burst>, mut smalls: MessageWriter<SmallHit>) {
    let Some(mut hulls) = hulls else { return };
    bursts.write_batch(std::mem::take(&mut hulls.bursts));
    let Some(mut b) = battle else { return };
    smalls.write_batch(b.hull_hits.drain(..).map(|h| SmallHit { id: h.id, from: h.from, damage: h.damage, pen: 0.0, cal: 0.0 }));
    smalls.write_batch(b.hull_bolts.drain(..).map(|(h, pen, cal)| SmallHit { id: h.id, from: h.from, damage: h.damage, pen, cal }));
    b.hulls = targets(&hulls.marks);
    b.bodies.clear();
    b.bodies.extend(hulls.marks.iter().filter(|m| m.id < PROP_BASE).map(|m| (m.id, crate::systems::gunnery::DrawnMan::of_mark(m))));
}

/// The bodies our side picks to fire at by itself (`Battle::hulls`: the men, the coax, the transports' guns, the
/// retreat's count of the foes): the Horde's vehicles only. An obstacle of the map ([`PROP_BASE`] up: cheval-de-frise,
/// a barrel, a wreck) is never a target of its own (the director, 6 December 2026: "i target sono sempre i nemici");
/// a round that meets one on its way still bursts on it.
pub fn targets(marks: &[Mark]) -> Vec<HullMark> {
    marks.iter().filter(|m| m.id < PROP_BASE).map(|m| HullMark { id: m.id, at: Vec3::new(m.pos.x, m.y + m.aim, m.pos.y), moving: m.moving }).collect()
}

/// The obstacles' side, each frame: the hits on them, their fire, their deaths ([`Destroyed`]); the live ones marked.
#[allow(clippy::too_many_arguments)]
pub fn props_take_hits(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    battle: Option<Res<Battle>>,
    hulls: Option<ResMut<Hulls>>,
    mut bursts: MessageReader<Burst>,
    mut smalls: MessageReader<SmallHit>,
    mut dead: MessageWriter<Destroyed>,
    mut q: Query<(&mut Hittable, &Transform)>,
) {
    let (Some(c), Some(mut hulls)) = (content, hulls) else { return };
    let bs: Vec<Burst> = bursts.read().copied().collect();
    let ss: Vec<SmallHit> = smalls.read().copied().filter(|s| s.id >= PROP_BASE).collect();
    if q.is_empty() {
        return;
    }
    let r = hulls.rules(&c);
    let cx = HitCtx { r: &r, gun: &cfg.gun, combat: &cfg.combat };
    let now = battle.map_or(time.elapsed_secs(), |b| b.t);
    let dt = time.delta_secs();
    let mut marks = Vec::new();
    for (mut h, tr) in &mut q {
        if !h.alive() {
            continue;
        }
        let plates = hulls.plates(&c, &h.armour.clone(), h.heavy).clone();
        let body = Body { at: tr.translation, heading: tr.rotation.to_euler(EulerRot::YXZ).0, turret_yaw: 0.0, rad: h.rad, plates: &plates };
        let body = Body { turret_yaw: body.heading, ..body };
        for b in &bs {
            let mut roll = || hulls.roll();
            hit_body(&cx, &mut h, &body, &HitIn::Burst(*b), now, &mut roll);
        }
        let me = h.id;
        for s in ss.iter().filter(|s| s.id == me) {
            let k = [hulls.roll(), hulls.roll(), hulls.roll()];
            let mut roll = || hulls.roll();
            hit_body(&cx, &mut h, &body, &HitIn::Bullet { from: s.from, damage: s.damage, k, pen: s.pen, cal: s.cal }, now, &mut roll);
        }
        h.tick(&r, now, dt);
        if h.settle(now) {
            dead.write(Destroyed { id: h.id, at: tr.translation, kind: h.armour.clone() });
        } else {
            marks.push(Mark { id: h.id, pos: tr.translation.xz(), y: tr.translation.y, rad: h.rad, top: h.top, aim: h.top * 0.5, moving: false, mm: [0.0; 3], yaw: 0.0 });
        }
    }
    hulls.set_marks(|id| id >= PROP_BASE, marks);
}

/// The ordering of the hits: [`relay`] first, then the owners.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HitSet {
    /// [`relay`].
    Relay,
    /// The owners: they read the hits.
    Take,
}

/// The shared "hit and destroyed": the resource, the messages, the relay and the obstacles' side.
pub struct HittablePlugin;

impl Plugin for HittablePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hulls>()
            .add_message::<Burst>()
            .add_message::<SmallHit>()
            .add_message::<Destroyed>()
            .configure_sets(Update, HitSet::Relay.before(HitSet::Take))
            .add_systems(Update, relay.in_set(HitSet::Relay))
            .add_systems(Update, props_take_hits.in_set(HitSet::Take));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heavy_hit_takes_its_own_numbers_on_its_body_and_splashes_nobody() {
        use crate::systems::armour::{ArmRules, Body, Plates};
        let cfg = GameConfig::load("config/game.toml".as_ref()).unwrap();
        let c = crate::content::data::load("data".as_ref()).unwrap().0;
        let r = ArmRules::from_content(&c);
        let cx = HitCtx { r: &r, gun: &cfg.gun, combat: &cfg.combat };
        let plates = Plates::of(&c, "r_tank", true);
        let body = Body { at: Vec3::ZERO, heading: 0.0, turret_yaw: 0.0, rad: 2.0, plates: &plates };
        let own = OwnHit { damage: 270.0, pen: 320.0, dtype: DType::Ap, stun_s: 0.0 };
        let hit = HitIn::Burst(Burst { at: Vec3::new(0.0, 1.0, -1.5), on: Some(3), vel: Vec3::Z * 600.0, range: 20.0, pierce: true, dmg: None, blast: None, horde: false, shot: None, shock: None, own: Some(own) });
        let mut roll = || 0.5;
        let mut a = Hittable::new(3, "x", false, 500.0, 2.0, 2.8);
        let o = hit_body(&cx, &mut a, &body, &hit, 0.0, &mut roll).expect("struck");
        assert_eq!(o.dtype, DType::Ap);
        let mut b = Hittable::new(4, "x", false, 500.0, 2.0, 2.8);
        assert!(hit_body(&cx, &mut b, &body, &hit, 0.0, &mut roll).is_none(), "the one beside it takes no splash");
    }

    #[test]
    fn a_round_flying_through_a_body_bursts_on_it_and_one_on_the_ground_only_splashes() {
        let cfg = GameConfig::load("config/game.toml".as_ref()).unwrap();
        let mut h = Hulls { marks: vec![Mark { id: 7, pos: Vec2::new(10.0, 0.0), y: 0.0, rad: 2.0, top: 2.8, aim: 1.0, moving: false, mm: [0.0; 3], yaw: 0.0 }], ..Default::default() };
        let shell = Shell { pos: Vec3::new(14.0, 1.0, 0.0), vel: Vec3::new(400.0, 0.0, 0.0), origin: Vec2::ZERO, life: 3.0, kind: 0, dmg_k: 1.0 };
        let f = shell_meets(Some(&mut h), &cfg, Vec3::new(4.0, 1.0, 0.0), &shell, Flight::Flying);
        let Flight::Hit(p) = f else { panic!("no burst: {f:?}") };
        assert!((p.x - 8.0).abs() < 0.3, "at the body's near edge: {p}");
        assert_eq!(h.bursts[0].on, Some(7));
        // over it (3 m above its ground): it flies on
        let high = Shell { pos: Vec3::new(14.0, 3.5, 0.0), ..shell.clone() };
        assert_eq!(shell_meets(Some(&mut h), &cfg, Vec3::new(4.0, 3.5, 0.0), &high, Flight::Flying), Flight::Flying);
        // a burst on the ground near it: queued for the splash, on nobody
        let g = shell_meets(Some(&mut h), &cfg, Vec3::new(0.0, 1.0, 5.0), &shell, Flight::Hit(Vec3::new(1.0, 0.0, 5.0)));
        assert_eq!(g, Flight::Hit(Vec3::new(1.0, 0.0, 5.0)));
        assert_eq!(h.bursts.last().unwrap().on, None);
    }

    #[test]
    fn an_ap_round_goes_through_a_body_only_where_it_pierces_the_plate_it_meets() {
        // Arrange: a medium tank of the SCALA sheet (100 / 60 / 30 mm) heading +z; the 105's AP, 120 mm
        let m = Mark { id: 1, pos: Vec2::ZERO, y: 0.0, rad: 2.0, top: 2.5, aim: 1.0, moving: false, mm: [100.0, 60.0, 30.0], yaw: 0.0 };
        // Act / Assert: into its nose (flying -z) 100, its side (flying +x) 60, its tail (flying +z) 30
        assert_eq!(m.mm_facing(Vec3::NEG_Z), 100.0);
        assert_eq!(m.mm_facing(Vec3::X), 60.0);
        assert_eq!(m.mm_facing(Vec3::Z), 30.0);
        assert!(goes_through(&m, 120.0, Vec3::NEG_Z), "120 mm through the 100 mm front");
        let heavy = Mark { mm: [160.0, 90.0, 40.0], ..m };
        assert!(!goes_through(&heavy, 120.0, Vec3::NEG_Z), "not through a heavy tank's front");
        assert!(goes_through(&heavy, 120.0, Vec3::X), "through its side");
    }

    #[test]
    fn each_owner_sets_only_its_own_marks() {
        let mut h = Hulls::default();
        let m = |id| Mark { id, pos: Vec2::ZERO, y: 0.0, rad: 1.0, top: 1.0, aim: 0.5, moving: false, mm: [0.0; 3], yaw: 0.0 };
        h.set_marks(|id| id < PROP_BASE, [m(1), m(2)]);
        h.set_marks(|id| id >= PROP_BASE, [m(PROP_BASE)]);
        h.set_marks(|id| id < PROP_BASE, [m(3)]);
        let ids: Vec<u32> = h.marks.iter().map(|m| m.id).collect();
        assert_eq!(ids, vec![PROP_BASE, 3]);
    }
}
