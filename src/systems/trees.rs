//! The trees as obstacles, cover and targets (js/trees.js at commit 35266ce, its first half; the port draws them as
//! models, `crate::presentation::trees_view`, never voxels).
//!
//! In the JS a tree is a column ending in two TREE voxels: whatever meets the voxels meets the tree. Here each tree
//! of the map ([`MapLand::trees`], a 1 m cell) is a trunk [`TRUNK_M`] tall on its cell:
//! - standing, it stops every vehicle (a wall in [`Blockers`], js `treeBlocks`): the command tank, the Horde's hulls,
//!   our transports;
//! - it rises over the soldiers' grid ([`NavGrid::stamp`]): no man walks through it, it is heavy cover to one beside
//!   it (js `treeCover`), and nobody sees or shoots through it below its top;
//! - a shell or a round that meets it bursts there (the tank's `Shell::fly_past`, the Horde's `fly_rounds`);
//! - a blast fells the trees round it, away from the blast (js `treeBlast`): an HE (or HEAT) burst at once, an AP
//!   round after `tree_hits` hits. A felled tree lies on the ground: it stops nothing and covers nobody, and the
//!   drawing lays it down ([`Trees::felled`]).
//!
//! Not ported yet: the heavy hulls that push the thin trees over (js `vehHeavy`, `treeThin`), the fallen trunk's light
//! cover, the crowns that hide a man from a vehicle (`leavesHide`), the trees that burn (`treeIgnite`).

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use super::{
    Blast,
    infantry::Infantry,
    obstacles::Blockers,
    pathing::{NavGrid, NavStamp},
};
use crate::{
    content::data::Content,
    horde::rule,
    world::{MapLand, VoxelMap},
};

/// How tall a trunk stands over its ground, metres (the JS's two voxels).
pub const TRUNK_M: f32 = 2.0;

/// One standing tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// The ground under it, metres.
    pub ground: f32,
    /// AP hits taken.
    pub hits: u8,
    /// What it raised on the soldiers' grid, while it stands.
    pub stamp: Option<NavStamp>,
}

/// The trees of the map, by their 1 m cell.
#[derive(Resource, Clone, Debug, Default)]
pub struct Trees {
    /// The standing ones.
    pub standing: HashMap<[i32; 2], Tree>,
    /// Felled since the drawing last looked: the cell and the bearing it fell along (radians, 0 toward +z).
    pub felled: Vec<([i32; 2], f32)>,
    /// Bursts to apply at the next step (the Horde's rounds): where, the blast's radius, whether it only chips (AP).
    pub blasts: Vec<(Vec3, f32, bool)>,
    /// `tree_hits`: AP hits that fell a tree.
    pub hits_to_fell: u8,
    /// Read from the map.
    pub planted: bool,
}

impl Trees {
    /// The cell under (x, z) metres.
    pub fn cell(p: Vec2) -> [i32; 2] {
        [p.x.floor() as i32, p.y.floor() as i32]
    }

    /// Whether a standing trunk fills the point `p` (metres): on its cell, between its ground and [`TRUNK_M`] over it.
    pub fn stands(&self, p: Vec3) -> bool {
        self.standing.get(&Self::cell(p.xz())).is_some_and(|t| p.y >= t.ground - 0.5 && p.y <= t.ground + TRUNK_M)
    }

    /// A blast at `at` of radius `r` metres on the trees round it (js `treeBlast`): an HE one fells them, away from the
    /// blast; an AP one (`chip`) counts a hit, and `hits_to_fell` hits fell one. Returns the trees felled (their
    /// stamps still on the grid).
    pub fn blast(&mut self, at: Vec3, r: f32, chip: bool) -> Vec<Tree> {
        let reach = (r + 0.5).ceil() as i32;
        let c = Self::cell(at.xz());
        let mut down = Vec::new();
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let k = [c[0] + dx, c[1] + dz];
                let Some(t) = self.standing.get_mut(&k) else { continue };
                let d = Vec2::new(k[0] as f32 + 0.5, k[1] as f32 + 0.5) - at.xz();
                if d.length() > r + 0.5 || at.y > t.ground + TRUNK_M + 1.5 || at.y < t.ground - 1.5 {
                    continue;
                }
                if chip {
                    t.hits += 1;
                    if t.hits < self.hits_to_fell.max(1) {
                        continue;
                    }
                }
                let yaw = if d.length() > 0.05 { d.x.atan2(d.y) } else { (k[0] * 7 + k[1] * 13) as f32 };
                down.push((k, yaw));
            }
        }
        let mut out = Vec::new();
        for (k, yaw) in down {
            if let Some(t) = self.standing.remove(&k) {
                out.push(t);
                self.felled.push((k, yaw));
            }
        }
        out
    }
}

/// Once, when the map is there: the map's trees stand, `tree_hits` read from the content.
pub fn plant_trees(land: Option<Res<MapLand>>, map: Option<Res<VoxelMap>>, content: Option<Res<Content>>, mut trees: ResMut<Trees>) {
    if trees.planted {
        return;
    }
    let (Some(land), Some(map)) = (land, map) else { return };
    trees.planted = true;
    trees.hits_to_fell = content.as_deref().map_or(3.0, |c| rule(c, "world", "tree_hits")).max(1.0) as u8;
    for &[x, z] in &land.trees {
        let ground = map.ground_at(x as f32 + 0.5, z as f32 + 0.5).map_or(0.0, |g| g.ground_m);
        trees.standing.insert([x, z], Tree { ground, hits: 0, stamp: None });
    }
}

/// Each step: the blasts since the last (the tank's shells, the heavy weapons, the Horde's rounds) fell the trees round
/// them; a felled tree comes off the soldiers' grid; every standing one stands on it again where the grid read its
/// cells anew; the vehicles' blockers follow.
pub fn trees_step(mut trees: ResMut<Trees>, mut blasts: MessageReader<Blast>, inf: Option<ResMut<Infantry>>, blockers: Option<ResMut<Blockers>>) {
    if !trees.planted {
        blasts.clear();
        return;
    }
    let mut todo: Vec<(Vec3, f32, bool)> = blasts.read().map(|b| (b.at, b.radius_m, b.pierce)).collect();
    todo.append(&mut trees.blasts);
    let mut down = Vec::new();
    for (at, r, chip) in todo {
        down.extend(trees.blast(at, r, chip));
    }
    if let Some(mut inf) = inf {
        for t in &down {
            if let Some(s) = &t.stamp {
                inf.nav.unstamp(s);
            }
        }
        stamp_all(&mut trees, &mut inf.nav);
    }
    if let Some(mut b) = blockers
        && (!down.is_empty() || b.trees.len() != trees.standing.len())
    {
        b.trees = trees.standing.keys().copied().collect::<HashSet<_>>();
    }
}

/// Every standing tree on the soldiers' grid, stamped again where the grid read its cells anew.
fn stamp_all(trees: &mut Trees, nav: &mut NavGrid) {
    for (k, t) in trees.standing.iter_mut() {
        if let Some(s) = &t.stamp
            && nav.stamp_holds(s)
        {
            continue;
        }
        let at = Vec2::new(k[0] as f32 + 0.5, k[1] as f32 + 0.5);
        t.stamp = Some(nav.stamp(at, Vec2::splat(0.9), 0.0, TRUNK_M, 2));
    }
}

/// The trees' side: planted from the map, felled by the blasts, on the grid and in the vehicles' way.
pub struct TreesPlugin;

impl Plugin for TreesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Trees>().add_systems(FixedUpdate, (plant_trees, trees_step).chain().in_set(super::PlaySet::Destruction));
    }
}
