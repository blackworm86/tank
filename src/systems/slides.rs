//! Rockslides (S6, design/montagna.md): the generator marks the slopes that can come down
//! ([`crate::world::mountain::slide_marks`]: one over a road's climb, one on a shoulder's scree), loose blocks perched
//! over their tops. A blast of the cannon's HE or of a charge near a mark's top brings it down: a scar torn out up
//! there, a heap of earth and rock blocks at its foot (over the road: past a hull's step, so the road is cut until an
//! HE digs through it; the men climb over it), and whoever stands in its way, men and vehicles of both sides, is
//! swept and hurt. Each slide comes down once.

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    Blast,
    combat::Battle,
    debris::Debris,
    fx::Fx,
    hittable::{Burst, Hulls},
    infantry::{Infantry, Side},
};
use crate::{
    config::GameConfig,
    world::{MapLand, VoxelMap, mountain},
};

/// `[slides]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct SlideCfg {
    /// A blast this near a mark's top brings it down, metres ...
    pub trigger_m: f32,
    /// ... if its crater is this wide at least, metres (a cannon's HE, a charge; not a rifle grenade).
    pub min_r_m: f32,
    /// The scar torn out at the top: its length down the slope and its depth in its middle, metres.
    pub scar_l_m: f32,
    /// See `scar_l_m`.
    pub scar_depth_m: f32,
    /// The heap at the foot: its length down the slope and its height in its middle, metres ...
    pub heap_l_m: f32,
    /// See `heap_l_m`.
    pub heap_h_m: f32,
    /// ... and the rock blocks on it.
    pub blocks: u32,
    /// The harm to a man in its way.
    pub men_dmg: f32,
    /// The harm to a vehicle in its way.
    pub hull_dmg: f32,
    /// Seconds from the scar torn out to the heap at the foot (the slide on its way down).
    #[serde(default = "fall_default")]
    pub fall_s: f32,
}

fn fall_default() -> f32 {
    0.9
}

/// Which of the map's slides have come down (by their index in [`MapLand::slides`]), and those torn loose and still
/// on their way down (their index, the seconds to their heap).
#[derive(Resource, Clone, Debug, Default)]
pub struct SlidesDown(pub Vec<bool>, pub Vec<(usize, f32)>);

/// The index of the first slide still up whose top a blast at `at` with crater `r` brings down, if any.
pub fn triggered(marks: &[mountain::SlideMark], down: &[bool], cfg: &SlideCfg, at: Vec3, r: f32, pierce: bool) -> Option<usize> {
    if pierce || r < cfg.min_r_m {
        return None;
    }
    marks.iter().enumerate().position(|(i, m)| !down.get(i).copied().unwrap_or(false) && m.top.distance(at.xz()) <= cfg.trigger_m + r)
}

/// The blasts of the frame near a mark's top tear its slide loose: the scar, its chips flying down the slope, the
/// dust; `fall_s` later the heap at its foot, the harm on whoever is in its way and the radio.
#[allow(clippy::too_many_arguments)]
pub fn watch_slides(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    land: Option<Res<MapLand>>,
    map: Option<ResMut<VoxelMap>>,
    mut blasts: MessageReader<Blast>,
    mut down: ResMut<SlidesDown>,
    mut parts: (Option<ResMut<Fx>>, Option<ResMut<Debris>>),
    mut foes: (Option<ResMut<Battle>>, Option<ResMut<Infantry>>, Option<ResMut<Hulls>>),
    mut gone: Local<Vec<(IVec3, u8)>>,
) {
    let (Some(land), Some(mut map)) = (land, map) else {
        blasts.clear();
        return;
    };
    if land.slides.is_empty() {
        blasts.clear();
        return;
    }
    if down.0.len() != land.slides.len() {
        down.0 = vec![false; land.slides.len()];
    }
    let sc = &cfg.slides;
    let (fx, debris) = &mut parts;
    let vm = map.voxel_m;
    let ids = map.ids.clone();
    let mut edited = false;
    for b in blasts.read() {
        let Some(i) = triggered(&land.slides, &down.0, sc, b.at, b.radius_m, b.pierce) else { continue };
        down.0[i] = true;
        edited = true;
        let mark = &land.slides[i];
        gone.clear();
        mountain::tear_scar(&mut map.world, vm, &ids, mark, sc.scar_l_m, sc.scar_depth_m, &mut gone);
        // the chips fly from a point up beyond the scar, so down the slope
        let u = (mark.top - mark.foot).normalize_or(Vec2::Y);
        let n = land.land.n;
        let h = land.land.hf[(mark.top.x.max(0.0) as usize).min(n - 1) + n * (mark.top.y.max(0.0) as usize).min(n - 1)];
        let up = mark.top + u * 4.0;
        if let Some(d) = debris.as_mut() {
            d.spawn(&cfg.debris, &gone, Vec3::new(up.x, h + 1.0, up.y), vm);
        }
        if let Some(f) = fx.as_mut() {
            for k in 0..4 {
                let p = mark.top.lerp(mark.foot, k as f32 / 3.0);
                f.dust(&cfg.fx, Vec3::new(p.x, h - k as f32 * 1.5, p.y));
            }
        }
        down.1.push((i, sc.fall_s));
    }
    let dt = time.delta_secs();
    for p in &mut down.1 {
        p.1 -= dt;
    }
    let due: Vec<usize> = down.1.iter().filter(|p| p.1 <= 0.0).map(|p| p.0).collect();
    down.1.retain(|p| p.1 > 0.0);
    for i in due {
        edited = true;
        let mark = &land.slides[i];
        let seed = map.seed ^ i as u32;
        let way = mountain::lay_heap(&mut map.world, vm, &ids, mark, sc.heap_l_m, sc.heap_h_m, sc.blocks, seed);
        let r = mark.w / 2.0 + 1.0;
        let (battle, inf, hulls) = &mut foes;
        for (k, p) in way.iter().enumerate() {
            if let Some(f) = fx.as_mut() {
                f.dust(&cfg.fx, *p);
            }
            if let (Some(bt), Some(inf)) = (battle.as_mut(), inf.as_mut()) {
                for side in [Side::Raider, Side::Player] {
                    bt.blast_side(&cfg.ai, inf, side, *p, r, sc.men_dmg, mark.top);
                }
            }
            if let Some(h) = hulls.as_mut()
                && k % 2 == 0
            {
                h.bursts.push(Burst { at: *p, on: None, vel: Vec3::ZERO, range: 0.0, pierce: false, dmg: Some(sc.hull_dmg), blast: Some(r), horde: false, shot: None, shock: None, own: None });
            }
        }
        if let Some(bt) = battle.as_mut() {
            bt.say("Radio", if mark.road { "Frana! La strada è chiusa: serve l'HE per riaprirla." } else { "Frana sul ghiaione! Chi saliva è travolto." });
        }
    }
    if edited {
        map.world.commit(cfg.world.skip_boxes_per_commit);
    }
}

/// The rockslides: watched in `Update` after the blasts of the frame (shells and charges).
pub struct SlidesPlugin;

impl Plugin for SlidesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SlidesDown>().add_systems(Update, watch_slides.after(super::charges::blow_charges).after(super::hittable::HitSet::Take));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> SlideCfg {
        SlideCfg { trigger_m: 5.0, min_r_m: 0.5, scar_l_m: 10.0, scar_depth_m: 1.5, heap_l_m: 12.0, heap_h_m: 2.8, blocks: 6, men_dmg: 150.0, hull_dmg: 180.0, fall_s: 0.9 }
    }

    /// A cannon's HE or a charge near a mark's top brings it down, once; an AP round, a small blast or one far off
    /// does not.
    #[test]
    fn an_he_blast_near_a_marks_top_brings_it_down_once_and_nothing_else_does() {
        // Arrange
        let marks = vec![mountain::SlideMark { top: Vec2::new(50.0, 80.0), foot: Vec2::new(50.0, 66.0), w: 9.0, road: true }];
        let c = cfg();
        let near = Vec3::new(53.0, 20.0, 82.0);
        // Act / Assert
        assert_eq!(triggered(&marks, &[false], &c, near, 1.0, false), Some(0));
        assert_eq!(triggered(&marks, &[true], &c, near, 1.0, false), None, "down already");
        assert_eq!(triggered(&marks, &[false], &c, near, 1.0, true), None, "an AP round");
        assert_eq!(triggered(&marks, &[false], &c, near, 0.2, false), None, "a small blast");
        assert_eq!(triggered(&marks, &[false], &c, Vec3::new(50.0, 20.0, 66.0), 1.0, false), None, "at its foot, 14 m off");
    }
}
