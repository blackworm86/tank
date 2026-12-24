//! Where the men's weapons point (design/pipeline-modelli.md; the director, 2026-12-24: «non mirano bene, la canna è
//! rivolta verso l'alto»): in the aiming clips the barrel is on the line of the shot, level and straight ahead, the shot's
//! kick over before its clip ends; a pistol carried and not aimed never points up; and the far weapon (`ARMA_LOD1`,
//! `ARMA_LOD2`, from 55 m on) lies where the near one does. On every shipped model with a weapon in its hand.

use std::{collections::HashMap, path::Path};

use bevy::{gltf::gltf, prelude::*};

/// How far the barrel may stray from the line of the shot, up, down or to a side, degrees.
const ON_LINE_DEG: f32 = 3.0;
/// The share of the `fire` clip by whose end the shot's kick is over.
const KICK_OVER: f32 = 0.8;
/// How far each side of the far weapon's box may lie from the near one's, as a share of the weapon's length.
const FAR_SLACK: f32 = 0.12;
/// What a man holds that has no barrel: a detonator.
const NO_BARREL: &[&str] = &["orda_kamikaze", "culto_portatore"];
/// Who carries a pistol, which points down or ahead when it is not aimed.
const PISTOL: &[&str] = &["soldato_medico", "orda_straccione"];
/// The machine's far gun has not the thin bar of its left handle, 0.43 m to a side: it is judged along the barrel alone.
const LOSES_A_BAR: &[&str] = &["ratti_armatura"];

/// A clip's keys on one node: times, and the node's rotations or translations at them.
#[derive(Default)]
struct Keys {
    turn: Option<(Vec<f32>, Vec<Quat>)>,
    place: Option<(Vec<f32>, Vec<Vec3>)>,
}

/// A model with a weapon: its nodes, its clips, the weapon's bodies as the right hand holds them.
struct Armed {
    rest: Vec<Transform>,
    parent: HashMap<usize, usize>,
    hand: usize,
    /// The weapon's triangles' corners, near and far, in the hand's own frame.
    weapon: HashMap<String, Vec<Vec3>>,
    /// The barrel in the hand's own frame.
    barrel: Vec3,
    clips: HashMap<String, HashMap<usize, Keys>>,
}

/// The key at `t`, or the first after it: the clips have one at every frame.
fn at<T: Copy>(keys: &(Vec<f32>, Vec<T>), t: f32) -> T {
    let i = keys.0.partition_point(|&k| k < t - 1e-4).min(keys.1.len() - 1);
    keys.1[i]
}

/// The direction most of the weapon's edges run along, toward its muzzle: a barrel, a slide, a receiver are all along it.
fn long_axis(corners: &[Vec3], toward: Vec3) -> Vec3 {
    let edges: Vec<(Vec3, f32)> = corners
        .chunks_exact(3)
        .flat_map(|t| [t[1] - t[0], t[2] - t[1], t[0] - t[2]])
        .filter(|e| e.length() > 1e-5)
        .map(|e| (e.normalize() * if e.dot(toward) < 0.0 { -1.0 } else { 1.0 }, e.length()))
        .collect();
    let near = 3f32.to_radians().cos();
    let length_along = |a: Vec3| edges.iter().filter(|e| e.0.dot(a) > near).map(|e| e.1).sum::<f32>();
    let best = edges.iter().map(|e| e.0).max_by(|a, b| length_along(*a).total_cmp(&length_along(*b))).expect("the weapon has edges");
    edges.iter().filter(|e| e.0.dot(best) > near).map(|e| e.0 * e.1).sum::<Vec3>().normalize()
}

impl Armed {
    /// The model at `path`, or `None` when it has no weapon in its hand.
    fn read(path: &Path) -> Option<Self> {
        let g = gltf::Gltf::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let blob = g.blob.as_deref()?;
        let node = |n: &str| g.nodes().find(|x| x.name() == Some(n));
        let (hand, muzzle, near) = (node("hand.R")?.index(), node("FX.muzzle")?.index(), node("ARMA")?);
        let rest: Vec<Transform> = g
            .nodes()
            .map(|n| {
                let (t, r, s) = n.transform().decomposed();
                Transform { translation: t.into(), rotation: Quat::from_array(r), scale: s.into() }
            })
            .collect();
        let parent = g.nodes().flat_map(|n| n.children().map(move |c| (c.index(), n.index())).collect::<Vec<_>>()).collect();
        let mut clips: HashMap<String, HashMap<usize, Keys>> = HashMap::new();
        for a in g.animations() {
            let clip = clips.entry(a.name()?.to_owned()).or_default();
            for ch in a.channels() {
                let r = ch.reader(|_| Some(blob));
                let times: Vec<f32> = r.read_inputs()?.collect();
                let keys = clip.entry(ch.target().node().index()).or_default();
                match r.read_outputs()? {
                    gltf::animation::util::ReadOutputs::Rotations(q) => keys.turn = Some((times, q.into_f32().map(Quat::from_array).collect())),
                    gltf::animation::util::ReadOutputs::Translations(v) => keys.place = Some((times, v.map(Vec3::from).collect())),
                    _ => {}
                }
            }
        }
        let skin = near.skin()?;
        let k = skin.joints().position(|j| j.index() == hand)?;
        let bind = Mat4::from_cols_array_2d(&skin.reader(|_| Some(blob)).read_inverse_bind_matrices()?.nth(k)?);
        let mut weapon = HashMap::new();
        for n in g.nodes().filter(|n| n.name().is_some_and(|n| n.starts_with("ARMA"))) {
            let mut corners = Vec::new();
            for p in n.mesh()?.primitives() {
                let r = p.reader(|_| Some(blob));
                let v: Vec<Vec3> = r.read_positions()?.map(|p| bind.transform_point3(p.into())).collect();
                corners.extend(r.read_indices()?.into_u32().map(|i| v[i as usize]));
            }
            weapon.insert(n.name()?.to_owned(), corners);
        }
        let mut m = Self { rest, parent, hand, weapon, barrel: Vec3::Z, clips };
        let near = &m.weapon["ARMA"];
        let middle = near.iter().sum::<Vec3>() / near.len() as f32;
        let muzzle = m.global(None, 0.0, hand).inverse().transform_point3(m.global(None, 0.0, muzzle).w_axis.truncate());
        m.barrel = long_axis(near, muzzle - middle);
        Some(m)
    }

    /// Node `n`'s place in the model at time `t` of a clip (none: at rest).
    fn global(&self, clip: Option<&str>, t: f32, n: usize) -> Mat4 {
        let mut x = self.rest[n];
        if let Some(k) = clip.and_then(|c| self.clips[c].get(&n)) {
            if let Some(q) = &k.turn {
                x.rotation = at(q, t);
            }
            if let Some(p) = &k.place {
                x.translation = at(p, t);
            }
        }
        let own = x.to_matrix();
        self.parent.get(&n).map_or(own, |&p| self.global(clip, t, p) * own)
    }

    /// At each frame of a clip: the share of the clip gone, the barrel's elevation and its turn from straight ahead (the
    /// model faces +z), degrees.
    fn barrel_in(&self, clip: &str) -> Vec<(f32, f32, f32)> {
        let Some(times) = self.clips.get(clip).and_then(|c| c.get(&self.hand)).and_then(|k| k.turn.as_ref()).map(|q| &q.0) else { return Vec::new() };
        let last = times.last().copied().unwrap_or(1.0).max(1e-3);
        times
            .iter()
            .map(|&t| {
                let b = self.global(Some(clip), t, self.hand).transform_vector3(self.barrel).normalize();
                (t / last, b.y.asin().to_degrees(), b.x.atan2(b.z).to_degrees())
            })
            .collect()
    }

    /// The box of one of the weapon's bodies in the weapon's own axes: along the barrel and across it.
    fn bounds(&self, body: &str) -> (Vec3, Vec3) {
        let side = self.barrel.any_orthonormal_vector();
        let frame = Mat3::from_cols(self.barrel, side, self.barrel.cross(side)).transpose();
        self.weapon[body].iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(frame * *p), hi.max(frame * *p)))
    }
}

/// Every shipped model with a weapon in its hand, by its name.
fn armed() -> Vec<(String, Armed)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/models");
    let mut out: Vec<(String, Armed)> = std::fs::read_dir(&dir)
        .expect("assets/models")
        .map(|e| e.expect("a model").path())
        .filter(|p| p.extension().is_some_and(|x| x == "glb"))
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_owned(), Armed::read(&p)?)))
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    for id in PISTOL.iter().chain(NO_BARREL).chain(LOSES_A_BAR) {
        assert!(out.iter().any(|(n, _)| n == id), "{id} is not among the armed men of {}", dir.display());
    }
    out
}

#[test]
fn an_aimed_weapon_is_on_the_line_of_the_shot() {
    let mut wrong = Vec::new();
    for (id, m) in armed().iter().filter(|(id, _)| !NO_BARREL.contains(&id.as_str())) {
        for clip in ["aim", "crouch_aim", "fire"] {
            let held: Vec<_> = m.barrel_in(clip).into_iter().filter(|b| clip != "fire" || b.0 >= KICK_OVER).collect();
            assert!(!held.is_empty() || !m.clips.contains_key(clip), "{id}: no frame of «{clip}»");
            let worst = held.iter().map(|b| b.1.abs().max(b.2.abs())).fold(0.0, f32::max);
            if worst > ON_LINE_DEG {
                wrong.push(format!("{id} «{clip}»: {worst:.1} degrees off"));
            }
        }
    }
    assert!(wrong.is_empty(), "barrels off the line of the shot: {wrong:#?}");
}

#[test]
fn a_pistol_carried_and_not_aimed_never_points_up() {
    for (id, m) in armed().iter().filter(|(id, _)| PISTOL.contains(&id.as_str())) {
        for clip in ["idle", "walk", "run", "crouch", "crouch_walk"] {
            let held = m.barrel_in(clip);
            assert!(!held.is_empty(), "{id}: no frame of «{clip}»");
            let top = held.iter().map(|b| b.1).fold(f32::MIN, f32::max);
            assert!(top <= 0.0, "{id} «{clip}»: the barrel {top:.1} degrees up");
        }
    }
}

#[test]
fn the_far_weapon_lies_where_the_near_one_does() {
    let mut wrong = Vec::new();
    for (id, m) in &armed() {
        let near = m.bounds("ARMA");
        let slack = (near.1 - near.0).max_element() * FAR_SLACK;
        for body in ["ARMA_LOD1", "ARMA_LOD2"] {
            let far = m.bounds(body);
            let (lo, hi) = ((far.0 - near.0).abs(), (far.1 - near.1).abs());
            let off = if LOSES_A_BAR.contains(&id.as_str()) { lo.x.max(hi.x) } else { lo.max_element().max(hi.max_element()) };
            if off > slack {
                wrong.push(format!("{id} {body}: {off:.2} m off, {slack:.2} allowed"));
            }
        }
    }
    assert!(wrong.is_empty(), "far weapons out of the hand's hold: {wrong:#?}");
}
