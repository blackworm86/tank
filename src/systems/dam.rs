//! The dam's flood (S4, design/montagna.md M7): on a stage of «Gola e diga», the sluice gate gives way once a charge
//! (crate::systems::charges) or the shells have taken enough of its steel, the radio says so, and the lake runs into
//! the gorge (src/world/flood.rs). The water carries off and hurts the men in its current and drowns those in it over
//! their heads, of both sides.

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    combat::Battle,
    destruction::Destruction,
    infantry::{Infantry, Side},
};
use crate::{
    config::GameConfig,
    world::{MapLand, VoxelMap, mountain},
};

/// `[flood_men]` in config/game.toml: what the water does to the men in it.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct FloodMenCfg {
    /// Water deeper than this over a man's feet and running faster than `carry_mps` carries him off, metres ...
    pub wade_m: f32,
    /// ... metres a second ...
    pub carry_mps: f32,
    /// ... at this share of its speed ...
    pub carry_k: f32,
    /// ... hurting him this much a second.
    pub carry_hp_s: f32,
    /// Water deeper than this over his feet drowns him, metres ...
    pub drown_m: f32,
    /// ... this much a second.
    pub drown_hp_s: f32,
    /// How often the dam's gate is looked at, seconds.
    pub check_s: f32,
}

/// What the water does in `dt` seconds to a man with `depth` metres of it over his feet in a current of `current`
/// metres a second: how far it carries him and how much it hurts him.
pub fn swept(depth: f32, current: Vec2, cfg: &FloodMenCfg, dt: f32) -> (Vec2, f32) {
    let mut hurt = 0.0;
    let mut carry = Vec2::ZERO;
    if depth > cfg.wade_m && current.length() > cfg.carry_mps {
        carry = current * cfg.carry_k * dt;
        hurt += cfg.carry_hp_s * dt;
    }
    if depth > cfg.drown_m {
        hurt += cfg.drown_hp_s * dt;
    }
    (carry, hurt)
}

/// The dam's gate as the game watches it: its steel at the start, whether it has given way, the seconds to the next
/// look.
#[derive(Resource, Clone, Debug, Default)]
pub struct DamWatch {
    /// The gate's voxels when first looked at.
    pub full: Option<u32>,
    /// It has given way.
    pub broken: bool,
    /// Seconds to the next look.
    pub next_s: f32,
}

/// The gate looked at every `check_s`: past its share gone, the lake's push tears the rest of it out (the slot opens
/// foot to crest, before the world's commit, so the water wakes on it) and the radio warns.
pub fn watch_dam(cfg: Res<GameConfig>, time: Res<Time>, land: Option<Res<MapLand>>, mut map: ResMut<VoxelMap>, mut watch: ResMut<DamWatch>, mut battle: Option<ResMut<Battle>>) {
    let Some(mark) = land.as_ref().and_then(|l| l.dam.as_ref()) else { return };
    if watch.broken {
        return;
    }
    watch.next_s -= time.delta_secs();
    if watch.next_s > 0.0 {
        return;
    }
    watch.next_s = cfg.flood_men.check_s;
    let vm = map.voxel_m;
    let now = mountain::gate_voxels(&map.world, vm, mark);
    let full = *watch.full.get_or_insert(now);
    if mark.gives_way(full, now) {
        mountain::open_gate(&mut map.world, vm, mark);
        watch.broken = true;
        if let Some(b) = battle.as_mut() {
            b.say("Radio", "La diga cede! La piena scende nella gola: via dall'acqua!");
        }
    }
}

/// The men in the water's current carried off and hurt, those in it over their heads drowned (both sides).
pub fn flood_men(cfg: Res<GameConfig>, time: Res<Time>, d: Res<Destruction>, map: Res<VoxelMap>, mut inf: ResMut<Infantry>, mut battle: Option<ResMut<Battle>>) {
    if !d.flood.busy() {
        return;
    }
    let (vm, dt, fc) = (map.voxel_m, time.delta_secs(), &cfg.flood_men);
    let col = |p: Vec2| ((p.x / vm).max(0.0) as usize, (p.y / vm).max(0.0) as usize);
    for s in 0..inf.squads.len() {
        let side = inf.squads[s].side;
        for i in 0..inf.squads[s].soldiers.len() {
            let m = &inf.squads[s].soldiers[i];
            if !m.afoot() {
                continue;
            }
            let (x, z) = col(m.pos);
            let Some(level) = d.flood.level_at(x, z) else { continue };
            let current = d.flood.current_at(x, z).unwrap_or(Vec2::ZERO);
            let (carry, hurt) = swept(level - m.y, current, fc, dt);
            if hurt <= 0.0 {
                continue;
            }
            // carried only where the water goes on (not into a wall)
            let to = m.pos + carry;
            let (tx, tz) = col(to);
            let on = d.flood.level_at(tx, tz).is_some();
            let m = &mut inf.squads[s].soldiers[i];
            if on {
                m.pos = to;
            }
            m.hp -= hurt;
            if !m.alive() {
                m.path.clear();
                if let Some(b) = battle.as_mut() {
                    if side == Side::Raider {
                        b.kills += 1;
                    } else {
                        b.losses += 1;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> FloodMenCfg {
        FloodMenCfg { wade_m: 0.5, carry_mps: 0.5, carry_k: 0.7, carry_hp_s: 8.0, drown_m: 1.3, drown_hp_s: 20.0, check_s: 0.25 }
    }

    #[test]
    fn the_current_carries_off_and_hurts_a_man_in_it_and_deep_water_drowns_him() {
        // Arrange
        let c = cfg();
        // Act: knee deep in still water, waist deep in a current, over his head, a fast trickle
        let still = swept(0.6, Vec2::ZERO, &c, 1.0);
        let running = swept(0.8, Vec2::new(2.0, 0.0), &c, 1.0);
        let deep = swept(1.6, Vec2::ZERO, &c, 1.0);
        let shallow = swept(0.3, Vec2::new(3.0, 0.0), &c, 1.0);
        // Assert
        assert_eq!(still, (Vec2::ZERO, 0.0), "still water knee deep does nothing");
        assert_eq!(running, (Vec2::new(1.4, 0.0), 8.0), "carried at 0.7 of the current, hurt");
        assert_eq!(deep, (Vec2::ZERO, 20.0), "drowning");
        assert_eq!(shallow, (Vec2::ZERO, 0.0), "a fast trickle under the knee does nothing");
    }
}
