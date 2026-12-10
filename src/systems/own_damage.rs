//! Our tank's components and crew (js/armour.js `armourComp`, `cmpSpeedK`, `applyTankCmp`, `gunJamSay`, iteration
//! 195), kept small: the damage our tank takes is the one simple model on its hull's plates
//! ([`crate::systems::combat::own_take`], production/piano-armi.md step B). Only a direct hit of a Horde
//! vehicle's round rolls a component, with chance `arm_crit`, from the zone the face and the height pick
//! (`COMP_ZONES`); its effect is the prototype's on our tank:
//! - a broken track: speed x `arm_own_track_k` until the crew puts it back on (`arm_own_track_fix_s`);
//! - a hit engine: speed x `arm_engine_k`, and it may catch fire (`arm_engine_fire`); a hit fuel tank may too
//!   (`arm_fuel_fire`): `arm_burn_dps` for `arm_burn_s`;
//! - a hit gun: jammed for `arm_own_gun_jam_s` (the trigger does nothing, the gunner says so);
//! - a wounded driver, gunner or commander: steering, turret or radio at `arm_crew_k` (its square when grave);
//! - the ammunition: a third of the rounds lost (`arm_ammo_boom_own` is 0: no vehicle blows up).
//!
//! With `arm_own_wreck` 0 our engine and gun are only damaged, never wrecked. The commander's radio share is kept for
//! the panel; the radio's reach does not read it yet.

use bevy::prelude::*;

use super::{
    PlaySet,
    armour::{ArmRules, Comp, Comps, Face, crew_k, roll_comp_at},
    combat::{Battle, CombatCfg},
    gunnery::Gun,
    tank::{Tank, TankCfg, ang_diff},
};
use crate::content::data::Content;

/// The rules our tank's components read on top of [`ArmRules`] (`rules.damage.arm_own_*`, `arm_ammo_boom_own`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnRules {
    /// Speed share with a broken track.
    pub track_k: f32,
    /// Seconds to put a track back on.
    pub track_fix_s: f32,
    /// Seconds the gun stays jammed.
    pub gun_jam_s: f32,
    /// Whether the engine and the gun can be wrecked for good.
    pub wreck: bool,
    /// Chance a hit on the ammunition blows the tank up.
    pub ammo_boom: f32,
}

impl OwnRules {
    /// Read from `rules.damage`.
    pub fn from_content(c: &Content) -> Self {
        let d = |k: &str| c.rule("damage", k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32;
        Self { track_k: d("arm_own_track_k"), track_fix_s: d("arm_own_track_fix_s"), gun_jam_s: d("arm_own_gun_jam_s"), wreck: d("arm_own_wreck") > 0.5, ammo_boom: d("arm_ammo_boom_own") }
    }
}

/// A direct hit on our tank waiting for its roll: the face it met, on the turret or the hull, how high on it (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    /// See the type.
    pub face: Face,
    /// See the type.
    pub turret: bool,
    /// See the type.
    pub y: f32,
}

/// Our tank's components, the fight clock they count on, the hits still to roll.
#[derive(Resource, Clone, Debug, Default)]
pub struct OwnDamage {
    /// Levels and timers (as a Horde vehicle's, [`Comps`]).
    pub comps: Comps,
    /// Fight seconds.
    pub t: f32,
    /// Direct hits since the last step (`horde::fire`).
    pub struck: Vec<Struck>,
    /// The rules, read when the data are.
    pub arm: ArmRules,
    /// See `arm`.
    pub own: OwnRules,
    /// Whether `arm` and `own` were read.
    pub ready: bool,
    /// The share of a rocket's damage the cage stops (0 without it; `active::passive_step`).
    pub cage: f32,
    gun_said: f32,
    track_said: bool,
    dice: u32,
}

/// What a component's hit did, for the ammunition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It blew the tank up.
    Boom,
    /// A third of the rounds lost.
    AmmoLost,
    /// Anything else.
    Hurt,
}

/// The face of our tank a round from `from` meets: the arcs of `combat.armor_*` (`armour_k`).
pub fn face_of(c: &CombatCfg, pos: Vec2, heading: f32, from: Vec2) -> Face {
    let to = from - pos;
    let rel = ang_diff(heading, to.x.atan2(to.y)).abs();
    if rel < c.armor_front_arc_deg.to_radians() {
        Face::Front
    } else if rel > std::f32::consts::PI - c.armor_rear_arc_deg.to_radians() {
        Face::Rear
    } else {
        Face::Side
    }
}

impl OwnDamage {
    /// Component `c` hit (`armourComp` on our tank): its effect and the crew's word.
    pub fn hit(&mut self, c: Comp, roll: &mut impl FnMut() -> f32) -> (Outcome, &'static str) {
        let (r, o, now) = (&self.arm, &self.own, self.t);
        let top = if o.wreck { 2 } else { 1 };
        let m = &mut self.comps;
        m.hit = Some((c, now));
        let word = match c {
            Comp::Ammo => {
                return if roll() < o.ammo_boom { (Outcome::Boom, "SANTABARBARA!") } else { (Outcome::AmmoLost, "Colpite le munizioni! Ne abbiamo perse un terzo.") };
            }
            Comp::Fuel | Comp::Engine => {
                if c == Comp::Engine {
                    m.engine = (m.engine + 1).min(top);
                }
                if roll() < if c == Comp::Fuel { r.fuel_fire } else { r.engine_fire } {
                    m.burn_t = now + r.burn_s;
                }
                if c == Comp::Fuel {
                    "Serbatoio colpito!"
                } else if m.engine >= 2 {
                    "Motore distrutto, siamo fermi!"
                } else {
                    "Motore colpito, perdiamo potenza!"
                }
            }
            Comp::Tracks => {
                m.tracks = 1;
                m.tracks_t = now + o.track_fix_s;
                self.track_said = false;
                "Cingolo rotto! Andiamo piano finché non lo rimettiamo."
            }
            Comp::Gun => {
                m.gun = (m.gun + 1).min(top);
                m.gun_t = now + o.gun_jam_s;
                if m.gun >= 2 { "Cannone distrutto! Resta la coassiale." } else { "Cannone colpito, inceppato per qualche secondo." }
            }
            Comp::Driver => {
                m.driver = (m.driver + 1).min(2);
                "Pilota ferito: sterziamo piano."
            }
            Comp::Gunner => {
                m.gunner = (m.gunner + 1).min(2);
                "Cannoniere ferito: la torretta è lenta."
            }
            Comp::Commander => {
                m.commander = (m.commander + 1).min(2);
                "Capocarro ferito: la radio arriva meno lontano."
            }
        };
        (Outcome::Hurt, word)
    }

    /// Our speed share (`cmpSpeedK` on our tank): a broken track slows it, it does not stop it.
    pub fn speed_k(&self) -> f32 {
        let m = &self.comps;
        let trk = if m.tracks > 0 && self.t < m.tracks_t { self.own.track_k } else { 1.0 };
        let eng = match m.engine {
            0 => 1.0,
            1 => self.arm.engine_k,
            _ => 0.0,
        };
        trk * eng * if m.driver > 0 { 0.5 + 0.5 * crew_k(&self.arm, m.driver) } else { 1.0 }
    }

    /// The radio's share the commander leaves (`applyTankCmp`).
    pub fn radio_k(&self) -> f32 {
        if self.comps.commander > 0 { 0.5 + 0.5 * crew_k(&self.arm, self.comps.commander) } else { 1.0 }
    }

    /// The tank's numbers with the damage in (`applyTankCmp`): speed and reverse, steering, turret.
    pub fn scale(&self, tc: &TankCfg) -> TankCfg {
        let mut out = tc.clone();
        let k = self.speed_k();
        out.speed_m_s *= k;
        out.reverse_m_s *= k;
        out.turn_deg_s *= crew_k(&self.arm, self.comps.driver);
        out.turret_deg_s *= crew_k(&self.arm, self.comps.gunner);
        out
    }

    /// True while our gun cannot fire.
    pub fn gun_down(&self) -> bool {
        self.comps.gun_down(self.t)
    }

    /// Whether anything is damaged, so the drive reads [`OwnDamage::scale`] only then.
    pub fn any(&self) -> bool {
        let m = &self.comps;
        m.tracks + m.engine + m.gun + m.driver + m.gunner + m.commander > 0
    }

    /// The gunner's word when the trigger is pulled on a jammed gun (`gunJamSay`), now and then; true while it is down.
    pub fn gun_jam_say(&mut self, b: Option<&mut Battle>) -> bool {
        if !self.gun_down() {
            return false;
        }
        if self.t - self.gun_said > 2.5 {
            self.gun_said = self.t;
            let line = if self.comps.gun >= 2 { "Cannone distrutto.".to_owned() } else { format!("Cannone inceppato, {} s.", (self.comps.gun_t - self.t).ceil().max(0.0)) };
            if let Some(b) = b {
                b.say("Cannoniere", &line);
            }
        }
        true
    }
}

/// Each fixed step, before the tank drives: the clock, the direct hits rolled, the track back on, the fire.
fn own_step(time: Res<Time>, content: Option<Res<Content>>, mut od: ResMut<OwnDamage>, battle: Option<ResMut<Battle>>, mut guns: Query<&mut Gun>, fresh: Query<(), Added<Tank>>) {
    if !od.ready
        && let Some(c) = content.as_deref()
    {
        (od.arm, od.own, od.ready) = (ArmRules::from_content(c), OwnRules::from_content(c), true);
    }
    if !fresh.is_empty() {
        // a new sector, a new tank: whole again (the JS makes `cmp` on first need)
        (od.comps, od.t, od.struck) = (Comps::default(), 0.0, Vec::new());
    }
    let Some(mut b) = battle else { return };
    if !od.ready {
        od.struck.clear();
        return;
    }
    let dt = time.delta_secs();
    od.t += dt;
    let mut dice = od.dice.max(0x0d11a);
    let mut roll = || super::hittable::next(&mut dice);
    for s in std::mem::take(&mut od.struck) {
        if b.tank_hp <= 0.0 {
            break;
        }
        let Some(c) = roll_comp_at(&od.arm, s.turret, s.face, s.y, 1.0, &mut roll) else { continue };
        let (out, word) = od.hit(c, &mut roll);
        println!("rustline carro: colpito {c:?}: {word}");
        b.say("Equipaggio", word);
        match out {
            Outcome::Boom => b.tank_hp = 0.0,
            Outcome::AmmoLost => {
                for mut g in &mut guns {
                    for n in &mut g.ammo {
                        *n = (*n as f32 * 0.7).floor() as u32;
                    }
                }
            }
            Outcome::Hurt => {}
        }
    }
    od.dice = dice;
    let now = od.t;
    if od.comps.tracks > 0 && now >= od.comps.tracks_t {
        od.comps.tracks = 0;
        if !od.track_said {
            od.track_said = true;
            b.say("Equipaggio", "Cingolo a posto, possiamo muoverci.");
        }
    }
    if od.comps.burning(now) && b.tank_hp > 0.0 {
        b.tank_hp = (b.tank_hp - od.arm.burn_dps * dt).max(0.0);
    }
}

/// Our tank's components: rolled from the Horde's direct hits, read by the drive and the trigger, shown in STATO CARRO.
pub struct OwnDamagePlugin;

impl Plugin for OwnDamagePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(OwnDamage { gun_said: -99.0, ..Default::default() }).add_systems(FixedUpdate, own_step.before(PlaySet::Tank).run_if(crate::core::battle_runs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GameConfig;

    fn od() -> OwnDamage {
        let c = crate::content::data::load("data".as_ref()).unwrap().0;
        OwnDamage { arm: ArmRules::from_content(&c), own: OwnRules::from_content(&c), ready: true, gun_said: -99.0, ..Default::default() }
    }

    fn cfg() -> GameConfig {
        GameConfig::load("config/game.toml".as_ref()).unwrap()
    }

    #[test]
    fn a_broken_track_slows_our_tank_and_is_back_on_after_its_time() {
        let mut d = od();
        d.hit(Comp::Tracks, &mut || 0.9);
        assert!((d.speed_k() - d.own.track_k).abs() < 1e-5, "{}", d.speed_k());
        d.t += d.own.track_fix_s + 0.1;
        assert!((d.speed_k() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn our_gun_and_engine_are_only_damaged_however_often_they_are_hit() {
        let mut d = od();
        assert!(!d.own.wreck, "the data say arm_own_wreck = 0");
        for _ in 0..3 {
            d.hit(Comp::Gun, &mut || 0.99);
            d.hit(Comp::Engine, &mut || 0.99);
        }
        assert_eq!((d.comps.gun, d.comps.engine), (1, 1));
        assert!(d.gun_down());
        d.t += d.own.gun_jam_s + 0.1;
        assert!(!d.gun_down(), "the jam clears");
        assert!((d.speed_k() - d.arm.engine_k).abs() < 1e-5);
    }

    #[test]
    fn wounded_crew_slow_the_steering_and_the_turret() {
        let mut d = od();
        d.hit(Comp::Driver, &mut || 0.5);
        d.hit(Comp::Gunner, &mut || 0.5);
        let tc = cfg().tank;
        let s = d.scale(&tc);
        assert!((s.turn_deg_s - tc.turn_deg_s * d.arm.crew_k).abs() < 1e-4 && (s.turret_deg_s - tc.turret_deg_s * d.arm.crew_k).abs() < 1e-4);
        assert!(s.speed_m_s < tc.speed_m_s, "a wounded driver drives slower too");
    }

    #[test]
    fn a_hit_on_the_ammunition_loses_rounds_and_never_blows_us_up() {
        let mut d = od();
        assert_eq!(d.hit(Comp::Ammo, &mut || 0.9).0, Outcome::AmmoLost);
        assert_eq!(d.hit(Comp::Ammo, &mut || 0.0).0, Outcome::AmmoLost, "arm_ammo_boom_own 0 (production/piano-armi.md B)");
    }

    #[test]
    fn the_face_is_picked_by_the_same_arcs_as_the_damage() {
        let c = cfg().combat;
        assert_eq!(face_of(&c, Vec2::ZERO, 0.0, Vec2::new(0.0, 50.0)), Face::Front);
        assert_eq!(face_of(&c, Vec2::ZERO, 0.0, Vec2::new(0.0, -50.0)), Face::Rear);
        assert_eq!(face_of(&c, Vec2::ZERO, 0.0, Vec2::new(50.0, 0.0)), Face::Side);
    }
}
