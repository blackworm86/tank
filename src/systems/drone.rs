//! The Rats' scout drone for the tank (`scout_drone`, design/ratti-nuove-unita.md §3): its key launches it over the
//! tank; it flies `drone_alt_m` over what is under it (the ground, a roof), unseen by the enemies (it is no body they
//! fire at, nor does an eye of theirs see it: it is never in `Battle::carriers` nor among the men); picked with a click
//! on it or on its shadow and steered with the movement orders (the right click sends it, with Shift a stop of its path
//! is added: `presentation::drone_view`), it takes no order to fire. Its eye shows the fog under it, all round, as far
//! as `drone_sight_m` (`Fog::extra`). After `drone_s` it blows up in the air, for the scene only
//! (no damage, nothing the raiders hear): its wreck lies on the ground under it `drone_wreck_s`.

use bevy::prelude::*;

use super::{
    PlaySet,
    combat::Battle,
    fog::{Eye, Fog},
    fx::Fx,
    infantry::Infantry,
    tank::Tank,
};
use crate::{config::GameConfig, content::data::Content};

/// The drone's numbers (`upgrades.drone_*`).
#[derive(Clone, Debug, PartialEq)]
pub struct DroneRules {
    /// Seconds it flies (`drone_s`).
    pub life_s: f32,
    /// Metres a second it flies.
    pub speed_mps: f32,
    /// Metres it flies over what is under it.
    pub alt_m: f32,
    /// Metres a second it climbs or comes down to its height.
    pub climb_mps: f32,
    /// How far its eye sees, metres.
    pub sight_m: f32,
    /// How near its body or its shadow a click picks it, metres.
    pub pick_m: f32,
    /// Seconds its wreck lies on the ground.
    pub wreck_s: f32,
}

impl DroneRules {
    /// The rules from the data.
    pub fn from_content(c: &Content) -> Self {
        let n = |k: &str| c.rule("upgrades", k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32;
        Self {
            life_s: n("drone_s"),
            speed_mps: n("drone_speed_mps"),
            alt_m: n("drone_alt_m"),
            climb_mps: n("drone_climb_mps"),
            sight_m: n("drone_sight_m"),
            pick_m: n("drone_pick_m"),
            wreck_s: n("drone_wreck_s"),
        }
    }
}

/// The drone in the air.
#[derive(Clone, Debug, PartialEq)]
pub struct Drone {
    /// Where it is over the map, metres.
    pub at: Vec2,
    /// Its height, metres.
    pub y: f32,
    /// Where it faces, radians (0 toward +z, as the tank).
    pub yaw: f32,
    /// The points it flies to, in order (the first its next).
    pub path: Vec<Vec2>,
    /// Fight seconds it flies till.
    pub until: f32,
    /// Whether the player has it picked: the movement orders are its.
    pub picked: bool,
}

/// The drone's wreck on the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Wreck {
    /// Where it lies, metres.
    pub at: Vec2,
    /// The ground's height there.
    pub y: f32,
    /// Where it faced.
    pub yaw: f32,
    /// Fight seconds it lies till.
    pub until: f32,
}

/// What the drone did, for the radio and the scene.
#[derive(Clone, Debug, PartialEq)]
pub enum DroneNews {
    /// It took off.
    Up,
    /// It blew up there, in the air.
    Blown(Vec3),
}

/// The drone and its wreck, and the fight's clock at the last step.
#[derive(Resource, Clone, Debug, Default)]
pub struct Drones {
    /// The drone flying, if one is.
    pub drone: Option<Drone>,
    /// The last one's wreck, while it lies.
    pub wreck: Option<Wreck>,
    /// The rules, read when the data are.
    pub rules: Option<DroneRules>,
    /// The fight second of the last step.
    pub t: f32,
    /// What happened since the last look.
    pub said: Vec<DroneNews>,
    /// The eyes of the drones of our allies (the Rats' hulls beside us, `crate::horde::rats::modules`), set each step:
    /// they open the fog with this one's.
    pub others: Vec<Eye>,
}

impl Drones {
    /// A drone launched over the tank at `at` (the tank standing at height `y`) at fight second `now`: it rises from
    /// there to its height. One drone at a time: a new one takes the old one's place.
    pub fn launch(&mut self, at: Vec2, y: f32, now: f32, r: &DroneRules) {
        self.drone = Some(Drone { at, y, yaw: 0.0, path: Vec::new(), until: now + r.life_s, picked: false });
        self.said.push(DroneNews::Up);
    }

    /// The drone sent to `to`: a new path, or with `append` (Shift) one more stop on its path.
    pub fn order(&mut self, to: Vec2, append: bool) {
        let Some(d) = self.drone.as_mut() else { return };
        if !append {
            d.path.clear();
        }
        d.path.push(to);
    }

    /// One step of `dt` seconds at fight second `now`: the drone flies its path at its speed and climbs or comes down
    /// to `alt_m` over `ground` (the top under it: the ground, a roof); its time up, it blows up and its wreck falls
    /// under it; the wreck goes after `wreck_s`.
    pub fn step(&mut self, r: &DroneRules, now: f32, dt: f32, ground: impl Fn(Vec2) -> f32) {
        self.t = now;
        if self.wreck.as_ref().is_some_and(|w| now >= w.until) {
            self.wreck = None;
        }
        let Some(d) = self.drone.as_mut() else { return };
        if now >= d.until {
            self.said.push(DroneNews::Blown(Vec3::new(d.at.x, d.y, d.at.y)));
            self.wreck = Some(Wreck { at: d.at, y: ground(d.at), yaw: d.yaw, until: now + r.wreck_s });
            self.drone = None;
            return;
        }
        let mut left = r.speed_mps * dt;
        while left > 0.0
            && let Some(&to) = d.path.first()
        {
            let gap = to - d.at;
            let len = gap.length();
            if len > 1e-4 {
                d.yaw = gap.x.atan2(gap.y);
            }
            if len <= left {
                d.at = to;
                d.path.remove(0);
                left -= len;
            } else {
                d.at += gap / len * left;
                left = 0.0;
            }
        }
        // its height over what is under it and, while it flies, over the next metres ahead, so a wall does not meet it
        let ahead = if d.path.is_empty() { Vec2::ZERO } else { Vec2::new(d.yaw.sin(), d.yaw.cos()) };
        let top = [0.0, 2.0, 4.0].iter().map(|k| ground(d.at + ahead * *k)).fold(f32::MIN, f32::max);
        let climb = r.climb_mps * dt;
        d.y += (top + r.alt_m - d.y).clamp(-climb, climb);
    }

    /// The drone's eye for the fog, while it flies: all round, from its height, as far as `sight_m`.
    pub fn eye(&self, r: &DroneRules) -> Option<Eye> {
        self.drone.as_ref().map(|d| Eye::all_round(d.at, d.y, r.sight_m))
    }
}

/// Whether a click's ray (from `origin` along `dir`) picks the drone: it passes within `r` of its `body`, or meets the
/// ground within `r` of its `shadow` (the point under it).
pub fn picks(origin: Vec3, dir: Vec3, body: Vec3, shadow: Vec3, r: f32) -> bool {
    let dir = dir.normalize_or_zero();
    let t = (body - origin).dot(dir).max(0.0);
    if (origin + dir * t).distance(body) <= r {
        return true;
    }
    if dir.y.abs() < 1e-4 {
        return false;
    }
    let t = (shadow.y - origin.y) / dir.y;
    t > 0.0 && (origin + dir * t).distance(shadow) <= r
}

/// The drone each fixed step of the fight: its rules read with the data, none at a new sector; it flies over the
/// infantry grid's tops; its eye given to the fog (`Fog::extra`); the radio, and the blast for the scene.
pub fn drone_step(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    mut dr: ResMut<Drones>,
    (inf, battle, mut fx, fog): (Option<Res<Infantry>>, Option<ResMut<Battle>>, Option<ResMut<Fx>>, Option<ResMut<Fog>>),
    fresh: Query<(), Added<Tank>>,
) {
    if dr.rules.is_none()
        && let Some(c) = content.as_deref()
    {
        dr.rules = Some(DroneRules::from_content(c));
    }
    if !fresh.is_empty() {
        // a new sector: none in the air
        (dr.drone, dr.wreck, dr.said) = (None, None, Vec::new());
    }
    let (Some(r), Some(inf), Some(mut b)) = (dr.rules.clone(), inf, battle) else { return };
    let nav = &inf.nav;
    let now = b.t;
    dr.step(&r, now, time.delta_secs(), |p| nav.cell_at(p).map_or(0.0, |c| nav.top_at(c)));
    let eyes: Vec<Eye> = dr.eye(&r).into_iter().chain(dr.others.iter().cloned()).collect();
    if let Some(mut f) = fog
        && f.extra != eyes
    {
        f.extra = eyes;
    }
    for news in std::mem::take(&mut dr.said) {
        match news {
            DroneNews::Up => b.say("Equipaggio", "Drone in volo: cliccalo e mandalo col destro (Maiusc: un percorso)."),
            DroneNews::Blown(p) => {
                b.say("Equipaggio", "Drone: fine autonomia, si è autodistrutto.");
                if let Some(f) = fx.as_deref_mut() {
                    f.blast(&cfg.fx, p, 0.8);
                }
            }
        }
    }
}

/// The drone: its step with the fight, after the tank's systems are pressed, before the fight looks.
pub struct DronePlugin;

impl Plugin for DronePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drones>().add_systems(FixedUpdate, drone_step.after(PlaySet::Tank).before(PlaySet::Combat).run_if(crate::core::battle_runs));
    }
}
