//! The bushes: hedgerows, undergrowth and reeds (the director, 2026-12-12: "cespugli e siepi, alte abbastanza per
//! nascondere le unità, ma che il carro del giocatore e i carri nemici possano attraversare o schiacciare").
//!
//! Each bush of the map ([`MapLand::bushes`], a 1 m cell) is a veil [`BushCfg::height_m`] tall over its cell on the
//! soldiers' grid ([`NavGrid::veil`]):
//! - it hides a man standing in it, and what is behind it, from an eye farther than [`BushCfg::see_through_m`] (the
//!   raiders' sight, [`crate::systems::combat::sees`], and ours, [`crate::systems::fog::Fog::sees`]);
//! - it stops no bullet, no shell and no man: it is concealment, not cover;
//! - a hull drives through it and crushes it: the command tank, the Horde's vehicles and our transports. A crushed bush
//!   hides nothing more, and the drawing lays it flat ([`Bushes::crushed`]).

use std::collections::HashSet;

use bevy::prelude::*;
use serde::Deserialize;

use super::{infantry::Infantry, pathing::NavGrid, tank::Tank, transport::Transports};
use crate::{config::GameConfig, horde::Fleet, world::MapLand};

/// The bushes' values (`[bushes]` in config/game.toml).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct BushCfg {
    /// How tall a bush stands over its ground, metres: it hides a man (1.8 m) standing in it.
    pub height_m: f32,
    /// Within this many metres an eye sees through a bush.
    pub see_through_m: f32,
    /// A hull crushes the bushes within its half length plus this many metres of its centre, metres.
    pub crush_pad_m: f32,
}

impl Default for BushCfg {
    fn default() -> Self {
        Self { height_m: 2.0, see_through_m: 7.0, crush_pad_m: 0.3 }
    }
}

/// The bushes of the map, by their 1 m cell.
#[derive(Resource, Clone, Debug, Default)]
pub struct Bushes {
    /// The standing ones.
    pub standing: HashSet<[i32; 2]>,
    /// Crushed since the drawing last looked.
    pub crushed: Vec<[i32; 2]>,
    /// Read from the map.
    pub planted: bool,
}

impl Bushes {
    /// The cell of a point, metres.
    pub fn cell(p: Vec2) -> [i32; 2] {
        [p.x.floor() as i32, p.y.floor() as i32]
    }

    /// Crushes the standing bushes within `r` metres of `at`; returns them.
    pub fn crush(&mut self, at: Vec2, r: f32) -> Vec<[i32; 2]> {
        let mut out = Vec::new();
        let k = r.ceil() as i32;
        let c = Self::cell(at);
        for dz in -k..=k {
            for dx in -k..=k {
                let b = [c[0] + dx, c[1] + dz];
                if Vec2::new(b[0] as f32 + 0.5, b[1] as f32 + 0.5).distance(at) <= r && self.standing.remove(&b) {
                    out.push(b);
                }
            }
        }
        self.crushed.extend(out.iter().copied());
        out
    }

    /// Lays every standing bush's veil on the soldiers' grid, and clears the rest.
    pub fn veil(&self, nav: &mut NavGrid, cfg: &BushCfg) {
        nav.veil = vec![0.0; nav.top.len()];
        nav.veil_see_m = cfg.see_through_m;
        for b in &self.standing {
            if let Some(c) = nav.cell_at(Vec2::new(b[0] as f32 + 0.5, b[1] as f32 + 0.5)) {
                let i = c.x as usize + nav.n[0] * c.y as usize;
                nav.veil[i] = cfg.height_m;
            }
        }
    }
}

/// Once, when the map is there: the map's bushes stand.
pub fn plant_bushes(land: Option<Res<MapLand>>, mut bushes: ResMut<Bushes>) {
    if bushes.planted {
        return;
    }
    let Some(land) = land else { return };
    bushes.planted = true;
    bushes.standing = land.bushes.iter().copied().collect();
}

/// Each step: the hulls on the field crush the bushes under them, and the soldiers' grid carries the standing ones'
/// veil (laid again when the grid was made anew).
pub fn bushes_step(
    cfg: Res<GameConfig>,
    mut bushes: ResMut<Bushes>,
    inf: Option<ResMut<Infantry>>,
    tanks: Query<&Tank>,
    fleet: Option<Res<Fleet>>,
    transports: Option<Res<Transports>>,
) {
    if !bushes.planted || bushes.standing.is_empty() {
        return;
    }
    let r = cfg.tank.half_length_m.max(cfg.tank.half_width_m) + cfg.bushes.crush_pad_m;
    let mut hulls: Vec<Vec2> = tanks.iter().map(|t| t.pos).collect();
    if let Some(f) = &fleet {
        hulls.extend(f.vehs.iter().filter(|v| v.hit.alive()).map(|v| v.d.pos));
    }
    if let Some(t) = &transports {
        hulls.extend(t.list.iter().filter(|v| v.hit.alive()).map(|v| v.d.pos));
    }
    let mut gone = false;
    for h in hulls {
        gone |= !bushes.crush(h, r).is_empty();
    }
    if let Some(mut inf) = inf
        && (gone || inf.nav.veil.len() != inf.nav.top.len())
    {
        bushes.veil(&mut inf.nav, &cfg.bushes);
    }
}

/// The bushes' side: planted from the map, on the soldiers' grid, crushed by the hulls.
pub struct BushesPlugin;

impl Plugin for BushesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bushes>().add_systems(FixedUpdate, (plant_bushes, bushes_step).chain().in_set(super::PlaySet::Destruction));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hedge between two men: the far eye does not see the man behind it, the near one does; crushed, it hides
    /// nothing.
    #[test]
    fn a_bush_hides_from_afar_and_a_hull_crushes_it() {
        let cfg = BushCfg::default();
        let mut nav = NavGrid::flat(40, 1.0);
        let mut b = Bushes { planted: true, ..Default::default() };
        for z in 0..40 {
            b.standing.insert([20, z]);
        }
        b.veil(&mut nav, &cfg);
        let man = Vec3::new(21.5, 2.6, 20.5);
        let far = Vec3::new(5.5, 2.6, 20.5);
        let near = Vec3::new(17.5, 2.6, 20.5);
        assert!(!crate::systems::combat::sees(&nav, far, man), "the hedge hides the man from 16 m");
        assert!(crate::systems::combat::sees(&nav, near, man), "from 4 m he is seen through it");
        // a man standing in a bush is hidden too
        assert!(!crate::systems::combat::sees(&nav, Vec3::new(5.5, 2.6, 30.5), Vec3::new(20.5, 2.6, 30.5)));
        // a hull drives through and crushes the cells it passes
        let crushed = b.crush(Vec2::new(20.5, 20.5), 3.0);
        assert!(crushed.len() >= 6 && !b.standing.contains(&[20, 20]));
        b.veil(&mut nav, &cfg);
        assert!(crate::systems::combat::sees(&nav, far, man), "the crushed gap hides nothing");
    }

    /// A bush is no wall: the grid's tops and what they are made of stay as they were.
    #[test]
    fn a_bush_stops_no_man() {
        let mut nav = NavGrid::flat(10, 1.0);
        let before = (nav.top.clone(), nav.made.clone());
        let b = Bushes { standing: [[5, 5]].into_iter().collect(), planted: true, ..Default::default() };
        b.veil(&mut nav, &BushCfg::default());
        assert_eq!((nav.top.clone(), nav.made.clone()), before);
        assert!(nav.veil_at(IVec2::new(5, 5)) > 1.8);
    }
}
