//! The trees as obstacles, cover and targets (production/porting-gaps/ia-mezzi.md, js trees.js at 35266ce): a
//! standing trunk stops a hull, a shell, a man's step; an HE blast fells it at once, an AP round after `tree_hits`.

use bevy::prelude::*;
use rustline::systems::{
    obstacles::Blockers,
    pathing::NavGrid,
    trees::{TRUNK_M, Tree, Trees},
};

/// A wood of the given 1 m cells on flat ground, three AP hits to fell one.
fn wood(cells: &[[i32; 2]]) -> Trees {
    let mut t = Trees { hits_to_fell: 3, planted: true, ..Default::default() };
    for &c in cells {
        t.standing.insert(c, Tree { ground: 0.0, hits: 0, stamp: None });
    }
    t
}

#[test]
fn a_standing_trunk_is_a_wall_to_a_hull_and_nothing_off_its_cell() {
    let b = Blockers { list: vec![], wall_m: 2.5, trees: [[10, 10]].into_iter().collect() };
    assert!(b.rise(10.5, 10.5) >= TRUNK_M.max(2.5));
    assert_eq!(b.rise(11.5, 10.5), 0.0);
}

#[test]
fn a_trunk_fills_its_cell_up_to_its_height() {
    let t = wood(&[[5, 5]]);
    assert!(t.stands(Vec3::new(5.5, 1.0, 5.5)));
    assert!(!t.stands(Vec3::new(5.5, TRUNK_M + 1.0, 5.5)), "a shell over the trunk flies on");
    assert!(!t.stands(Vec3::new(6.5, 1.0, 5.5)));
}

#[test]
fn an_he_blast_fells_the_trees_round_it_away_from_it() {
    let mut t = wood(&[[5, 5], [6, 5], [20, 20]]);
    let down = t.blast(Vec3::new(5.0, 0.5, 5.5), 2.0, false);
    assert_eq!(down.len(), 2);
    assert!(t.standing.contains_key(&[20, 20]), "a tree out of reach stands");
    let (_, yaw) = t.felled.iter().find(|(k, _)| *k == [6, 5]).copied().unwrap();
    assert!(yaw.sin() > 0.9, "the tree east of the blast falls east, yaw {yaw}");
}

#[test]
fn an_ap_round_fells_a_tree_only_at_the_third_hit() {
    let mut t = wood(&[[5, 5]]);
    for _ in 0..2 {
        assert!(t.blast(Vec3::new(5.5, 1.0, 5.5), 0.2, true).is_empty());
    }
    assert_eq!(t.blast(Vec3::new(5.5, 1.0, 5.5), 0.2, true).len(), 1);
    assert!(t.standing.is_empty());
}

#[test]
fn a_trunk_rises_over_the_soldiers_grid_and_comes_off_when_felled() {
    let mut nav = NavGrid::flat(30, 1.0);
    let c = IVec2::new(10, 10);
    let before = nav.top[nav.idx_of(c)];
    let s = nav.stamp(Vec2::new(10.5, 10.5), Vec2::splat(0.9), 0.0, TRUNK_M, 2);
    assert!(nav.top[nav.idx_of(c)] >= before + TRUNK_M - 0.01, "no man walks through it");
    nav.unstamp(&s);
    assert_eq!(nav.top[nav.idx_of(c)], before);
}
