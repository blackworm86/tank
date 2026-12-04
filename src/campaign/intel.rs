//! What a sector shows before a fight (js/systems/intel.js @35266ce, iterations 148, 150 and 152: "una esplorazione
//! ragionata"):
//! - **Smoke**: a column over every camp still held, seen over the trees from far away (`campSmoke`).
//! - **Voices**: a band not yet alerted, and not seen, is heard first (`interceptStep`). The tank or one of our men in
//!   radio reach within `intel_hear` of it hears it (a camp's at full reach, a patrol's at 0.75; a scout hears
//!   `intel_scout_k` farther). The radio says what and at what hour, and a "?" is kept for the minimap ([`Intel::hints`]).
//!
//! The overlooks, the hidden caches and the mines read the tactical map (js/systems/tacmap.js `world.tac`): they wait
//! for it (porting: mappe grandi). Ambush posts are only heard by a scout: the port has none yet.

use bevy::prelude::*;

use super::{CampaignRun, ScreenMode, sector::SectorPlay};
use crate::{
    config::GameConfig,
    systems::{
        ai::BandState,
        combat::Battle,
        fog::Fog,
        fx::{Fx, Kind, Puff},
        infantry::{Infantry, Side, ground_y},
        mission::{Mission, Outcome},
        tank::{Tank, ang_diff},
    },
    world::VoxelMap,
};

/// Something heard: where (roughly), the band, when, sure (seen from an overlook).
#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
    /// Where, metres (within 6 m of the band's middle).
    pub at: Vec2,
    /// The band in [`Battle::bands`].
    pub band: usize,
    /// Mission seconds.
    pub t: f32,
    /// Seen, not only heard.
    pub sure: bool,
}

/// The sector's intelligence (`state.intel`).
#[derive(Resource, Default, Clone, Debug)]
pub struct Intel {
    /// The "?" for the minimap: what was heard and not yet met.
    pub hints: Vec<Hint>,
    /// Bands already heard.
    pub heard: Vec<bool>,
    smoke_t: f32,
    hear_t: f32,
    rng: u32,
}

impl Intel {
    fn roll(&mut self) -> f32 {
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// The hour on the clock from a tank at `from` heading `heading` to `to`, its nose at 12 (`clockTo`).
pub fn clock_to(from: Vec2, heading: f32, to: Vec2) -> u32 {
    let d = to - from;
    let rel = ang_diff(heading, d.x.atan2(d.y));
    let h = ((-rel / (std::f32::consts::PI / 6.0)).round() as i32).rem_euclid(12);
    if h == 0 { 12 } else { h as u32 }
}

/// What a band sounds like (`interceptStep`): a camp's voices and generator, a patrol's steps and voices.
pub fn sound_of(camp: bool) -> &'static str {
    if camp { "voci e un generatore" } else { "passi e voci" }
}

/// How far a band is heard: `intel_hear`, a patrol 0.75 of it; a scout `intel_scout_k` farther.
pub fn hear_range(hear: f32, scout_k: f32, camp: bool, scout: bool) -> f32 {
    hear * if camp { 1.0 } else { 0.75 } * if scout { scout_k } else { 1.0 }
}

/// Each frame of play: the camps' smoke every `camp_smoke_t`, the bands heard twice a second.
#[allow(clippy::too_many_arguments)]
pub fn step(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    mut intel: ResMut<Intel>,
    (map, mission, battle, inf): (Option<Res<VoxelMap>>, Option<Res<Mission>>, Option<ResMut<Battle>>, Option<Res<Infantry>>),
    (fog, fx): (Option<Res<Fog>>, Option<ResMut<Fx>>),
    tanks: Query<&Tank>,
) {
    let (Some(map), Some(m), Some(mut b), Some(inf)) = (map, mission, battle, inf) else { return };
    if !play.ready || m.outcome != Outcome::Playing || run.screen != ScreenMode::Shut {
        return;
    }
    let Ok(t) = tanks.single() else { return };
    let dt = time.delta_secs();
    let cat = &run.cat;
    if intel.rng == 0 {
        intel.rng = run.save.sector_seed() as u32 | 1;
    }
    // smoke over every camp still held
    intel.smoke_t -= dt;
    if intel.smoke_t <= 0.0 {
        intel.smoke_t = cat.r("world.camp_smoke_t").max(0.1) as f32;
        if let Some(mut fx) = fx {
            for c in play.camps.iter().filter(|c| c.how.is_none()) {
                let alive = b.bands.get(c.band).and_then(|band| inf.squads.get(band.squad)).is_some_and(|q| q.soldiers.iter().any(|x| x.alive()));
                if !alive || fx.puffs.len() >= cfg.fx.max {
                    continue;
                }
                let at = c.at + Vec2::new(intel.roll() - 0.5, intel.roll() - 0.5) * 2.0;
                let y = ground_y(&map, at) + 2.5;
                fx.puffs.push(Puff { kind: Kind::Smoke, at: Vec3::new(at.x, y, at.y), t: 0.0, life: 7.0, s: 2.2, rise: 3.2, col: 0x4e4a44, heat: 0.0, v: Vec2::ZERO });
            }
        }
    }
    // voices before contact, twice a second
    intel.hear_t -= dt;
    if intel.hear_t > 0.0 {
        return;
    }
    intel.hear_t = 0.5;
    let (roles, icfg) = (&cfg.role, &cfg.infantry);
    let eyes: Vec<(Vec2, bool, String)> = std::iter::once((t.pos, false, "Radio".to_owned()))
        .chain(inf.squads.iter().enumerate().filter(|(s, q)| q.side == Side::Player && inf.in_radio(*s, t.pos, icfg)).flat_map(|(s, q)| {
            q.soldiers.iter().filter(|x| x.alive()).map(move |x| (x.pos, roles.get(x.role).is_some_and(|r| r.id == "scout"), format!("Squadra {}", s + 1)))
        }))
        .collect();
    let (hear, scout_k) = (cat.r("world.intel_hear") as f32, cat.r("world.intel_scout_k") as f32);
    let n = b.bands.len();
    intel.heard.resize(n, false);
    let mut lines = Vec::new();
    for bi in 0..n {
        let band = &b.bands[bi];
        if intel.heard[bi] || band.state != BandState::Calm {
            continue;
        }
        let Some(q) = inf.squads.get(band.squad).filter(|q| q.side == Side::Raider) else { continue };
        let ms: Vec<Vec2> = q.soldiers.iter().filter(|x| x.alive()).map(|x| x.pos).collect();
        if ms.is_empty() || fog.as_ref().is_some_and(|f| ms.iter().any(|p| f.seen_at(*p))) {
            continue;
        }
        let c = ms.iter().sum::<Vec2>() / ms.len() as f32;
        let camp = play.camps.iter().any(|k| k.band == bi);
        let Some(who) = eyes.iter().find(|e| e.0.distance(c) < hear_range(hear, scout_k, camp, e.1)) else { continue };
        intel.heard[bi] = true;
        let h = c + Vec2::new(intel.roll() - 0.5, intel.roll() - 0.5) * 12.0;
        let d = (h.distance(t.pos) / 10.0).round() * 10.0;
        let now = b.t;
        intel.hints.push(Hint { at: h, band: bi, t: now, sure: false });
        lines.push((who.2.clone(), format!("Sento {} a ore {}, circa {d} m.", sound_of(camp), clock_to(t.pos, t.heading, h))));
    }
    for (w, l) in lines {
        println!("rustline campagna: intel, {w}: {l}");
        b.say(&w, &l);
    }
    // a "?" stays while its band is calm, alive and unseen
    let keep: Vec<bool> = intel
        .hints
        .iter()
        .map(|h| {
            b.bands.get(h.band).is_some_and(|band| {
                band.state == BandState::Calm && inf.squads.get(band.squad).is_some_and(|q| q.soldiers.iter().any(|x| x.alive() && fog.as_ref().is_none_or(|f| !f.seen_at(x.pos))))
            })
        })
        .collect();
    let mut k = keep.into_iter();
    intel.hints.retain(|_| k.next().unwrap_or(false));
}

/// The "?" of what was heard, on the ground: a gold ring where the voices came from.
pub fn draw(intel: Res<Intel>, map: Option<Res<VoxelMap>>, mut gizmos: Gizmos) {
    let Some(map) = map else { return };
    for h in &intel.hints {
        let g = ground_y(&map, h.at);
        gizmos.circle(Isometry3d::new(Vec3::new(h.at.x, g + 0.3, h.at.y), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)), 6.0, Color::srgba(1.0, 0.83, 0.42, 0.6));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hour_is_read_from_the_tanks_nose() {
        let o = Vec2::ZERO;
        assert_eq!(clock_to(o, 0.0, Vec2::new(0.0, 10.0)), 12, "ahead");
        assert_eq!(clock_to(o, 0.0, Vec2::new(0.0, -10.0)), 6, "behind");
        let right = clock_to(o, 0.0, Vec2::new(10.0, 0.0));
        let left = clock_to(o, 0.0, Vec2::new(-10.0, 0.0));
        assert_eq!((right + left) % 12, 0, "3 and 9: {right} {left}");
        assert_eq!(clock_to(o, std::f32::consts::FRAC_PI_2, Vec2::new(10.0, 0.0)), 12, "turned toward it");
    }

    #[test]
    fn a_camp_is_heard_farther_than_a_patrol_and_a_scout_hears_farther() {
        assert_eq!(hear_range(75.0, 1.35, true, false), 75.0);
        assert_eq!(hear_range(75.0, 1.35, false, false), 56.25);
        assert!((hear_range(75.0, 1.35, true, true) - 101.25).abs() < 1e-3);
        assert_eq!(sound_of(true), "voci e un generatore");
    }
}
