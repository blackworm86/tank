//! The men's far bodies (`BODY_LOD1`, `BODY_LOD2`; design/pipeline-modelli.md): no triangle of theirs joins a hand or a
//! forearm to the hips or a leg. The voxel remesh that makes them had welded the hands, hanging by the thighs, to the
//! thighs: from 55 m on, a man who raised or swung his arms drew them out like wings (2026-12-24). On the shipped models.

use std::path::Path;

use bevy::gltf::gltf;

/// The share of a corner's weights past which it belongs to a limb.
const MOSTLY: f32 = 0.6;
/// How many models have far bodies, at least: the men of every faction and the Horde's dog (2026-12-24).
const MEN: usize = 38;

/// Of a triangle's three corners, each given as (share held by the forearms and hands, share held by the hips and legs):
/// does it join a hand to a leg?
fn joins(corners: [(f32, f32); 3]) -> bool {
    corners.iter().any(|c| c.0 > MOSTLY) && corners.iter().any(|c| c.1 > MOSTLY)
}

/// Every far body of a model: its name, its triangles, and how many of them join a hand to a leg.
fn far_bodies(path: &Path) -> Vec<(String, usize, usize)> {
    let g = gltf::Gltf::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let blob = g.blob.as_deref().expect("the glb's own buffer");
    let far = g.nodes().filter(|n| n.name().is_some_and(|n| n.starts_with("BODY_LOD")));
    far.map(|node| {
        let bones: Vec<&str> = node.skin().expect("a far body has its skeleton").joints().map(|j| j.name().unwrap_or("")).collect();
        let held = |keys: &[&str]| bones.iter().map(|b| keys.iter().any(|k| b.starts_with(k))).collect::<Vec<bool>>();
        let (hand, leg) = (held(&["forearm", "hand"]), held(&["hips", "thigh", "shin", "foot"]));
        let (mut all, mut welded) = (0, 0);
        for p in node.mesh().expect("a far body has a mesh").primitives() {
            let r = p.reader(|_| Some(blob));
            let joints = r.read_joints(0).expect("joints").into_u16();
            let weights = r.read_weights(0).expect("weights").into_f32();
            let corners: Vec<(f32, f32)> = joints
                .zip(weights)
                .map(|(j, w)| {
                    let of = |set: &[bool]| (0..4).filter(|&i| set[j[i] as usize]).map(|i| w[i]).sum::<f32>();
                    (of(&hand), of(&leg))
                })
                .collect();
            let index: Vec<u32> = r.read_indices().expect("indices").into_u32().collect();
            for t in index.chunks_exact(3) {
                all += 1;
                welded += usize::from(joins([corners[t[0] as usize], corners[t[1] as usize], corners[t[2] as usize]]));
            }
        }
        (node.name().unwrap_or("").to_owned(), all, welded)
    })
    .collect()
}

#[test]
fn a_triangle_joins_only_when_one_corner_is_the_hands_and_another_the_legs() {
    let (hand, leg, chest) = ((1.0, 0.0), (0.0, 1.0), (0.0, 0.0));
    assert!(joins([hand, chest, leg]));
    assert!(!joins([hand, hand, chest]));
    assert!(!joins([leg, chest, leg]));
    assert!(!joins([(0.5, 0.5), (0.5, 0.5), chest]), "a corner shared by the two is nobody's limb");
}

#[test]
fn no_mans_far_body_has_his_hands_welded_to_his_thighs() {
    // Arrange
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/models");
    let (mut men, mut wrong) = (0, Vec::new());

    // Act
    for e in std::fs::read_dir(&models).expect("assets/models") {
        let path = e.expect("a model").path();
        let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_owned();
        if path.extension().is_none_or(|x| x != "glb") {
            continue;
        }
        let bodies = far_bodies(&path);
        men += usize::from(!bodies.is_empty());
        let welded: usize = bodies.iter().map(|b| b.2).sum();
        if welded > 0 {
            wrong.push(format!("{id}: {bodies:?}"));
        }
    }

    // Assert
    assert!(men >= MEN, "only {men} men with far bodies found in {}", models.display());
    assert!(wrong.is_empty(), "hands welded to the thighs (name, triangles, welded): {wrong:#?}");
}
