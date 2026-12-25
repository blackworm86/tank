//! Tread marks and dust (design/deserto.md D3; the director, 2026-12-13: "aggiungi anche un effetto dei cingoli
//! lasciati sui vari tipi di terreno (non solo sabbia e polvere)").
//!
//! - **Tread marks:** every hull on the field (the tank, the Horde's vehicles, our transports) leaves two treads behind
//!   it on the ground. They are a texture over the map, a texel each `texel_m`, holding when it was marked and which
//!   way the hull drove; the world's shader darkens or crushes the ground's top under them by its kind (sand and dirt
//!   grooves, grass flattened browner, snow shadowed blue, asphalt barely scuffed) and fades them over `fade_s`.
//!   A hull that flies or walks (`unmarked_hulls`: the hovertank, ours or the Rats', and the mech) lays none.
//! - **Dust (D3):** a hull driving faster than `dust_speed_m_s` on dry ground (`dust_materials`) throws dust up behind
//!   it, a puff every `dust_every_s`. The puffs show through the fog of war, so a vehicle racing across the sand gives
//!   itself away; the tank's dust is a noise the Horde hears from farther than its engine. A hull that raises its own
//!   dust (`own_dust_hulls`: the hovertank's ring, src/presentation/hover_fx.rs) throws none of these, but is heard.

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use super::{ai::NoiseKind, combat::Battle, fx::Fx, hull::HullPick, tank::Tank, transport::Transports};
use crate::{config::GameConfig, horde::Fleet, world::VoxelMap};

/// `[treads]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TreadCfg {
    /// The marks' texel, metres.
    pub texel_m: f32,
    /// A mark fades over this long, seconds.
    pub fade_s: f32,
    /// The treads' middles this far either side of the hull's, metres ...
    pub half_gauge_m: f32,
    /// ... each this wide, metres.
    pub tread_w_m: f32,
    /// A hull lays its marks each time it has moved this far, metres (farther at once: a jump, not a drive).
    pub step_m: f32,
    /// How dark the marks go (the shader's share; 0: none).
    pub strength: f32,
    /// D3: a hull faster than this throws dust up on dry ground, m/s ...
    pub dust_speed_m_s: f32,
    /// ... a puff each this long, seconds ...
    pub dust_every_s: f32,
    /// ... on the ground of these materials (and their shades) ...
    pub dust_materials: Vec<String>,
    /// ... and in these biomes on these as well (the desert's soil and dry scrub: in the green lands the same soil is a
    /// meadow's patches, and no dust rises off a meadow).
    pub dust_biomes: Vec<String>,
    /// See `dust_biomes`.
    pub dust_biome_materials: Vec<String>,
    /// The tank's dust is a noise the Horde hears, once each this long, seconds.
    pub dust_noise_every_s: f32,
    /// The hulls (the player's hull ids, ours or the Rats') that lay no marks: they fly or walk.
    #[serde(default)]
    pub unmarked_hulls: Vec<String>,
    /// The hulls whose dust is their own effect: no D3 puff behind them (their dust is still heard).
    #[serde(default)]
    pub own_dust_hulls: Vec<String>,
}

impl TreadCfg {
    /// Whether a hull of the player's hull `hull` (`None`: a Horde's vehicle, a transport) lays marks, and whether it
    /// throws the D3 puffs.
    pub fn lays(&self, hull: Option<&str>) -> (bool, bool) {
        let named = |l: &[String]| hull.is_some_and(|h| l.iter().any(|n| n == h));
        (!named(&self.unmarked_hulls), !named(&self.own_dust_hulls))
    }
}

/// What a hull was last seen doing.
#[derive(Clone, Copy, Debug)]
struct Seen {
    /// Where it laid its last marks, metres.
    at: Vec2,
    /// When, seconds.
    t: f32,
    /// Its speed between its last two marks, m/s.
    speed: f32,
    /// When it last threw dust up and made it heard, seconds.
    dust_t: f32,
    noise_t: f32,
}

/// The marks on the ground: when each texel was marked (0 never) and the way the hull drove, radians.
#[derive(Resource, Default)]
pub struct Treads {
    /// Texels across and down.
    pub w: usize,
    /// See `w`.
    pub h: usize,
    /// A texel, metres.
    pub texel_m: f32,
    /// Per texel, row by row: [when marked, heading].
    pub cells: Vec<[f32; 2]>,
    /// The texels marked since the texture was last written: each stamp's box, texels `[x0, z0, x1, z1)`.
    dirty: Vec<[u32; 4]>,
    seen: HashMap<(u8, usize), Seen>,
}

impl Treads {
    /// Unmarked ground over a map `side_m` metres a side.
    pub fn new(side_m: f32, texel_m: f32) -> Self {
        let w = (side_m / texel_m).ceil().max(1.0) as usize;
        Self { w, h: w, texel_m, cells: vec![[0.0; 2]; w * w], ..Default::default() }
    }

    /// The mark at `p`, metres (`None` off the map).
    pub fn at(&self, p: Vec2) -> Option<[f32; 2]> {
        let (x, z) = ((p.x / self.texel_m).floor(), (p.y / self.texel_m).floor());
        (x >= 0.0 && z >= 0.0 && (x as usize) < self.w && (z as usize) < self.h).then(|| self.cells[x as usize + self.w * z as usize])
    }

    /// The two treads of a hull driven from `a` to `b`, marked at `now`.
    pub fn stamp(&mut self, a: Vec2, b: Vec2, now: f32, half_gauge_m: f32, tread_w_m: f32) {
        let d = b - a;
        let len = d.length();
        if len < 1e-4 {
            return;
        }
        let u = d / len;
        let heading = u.x.atan2(u.y);
        let side = u.perp();
        let r = tread_w_m / 2.0 / self.texel_m;
        let steps = (len / (self.texel_m * 0.5)).ceil() as usize;
        let mut boxed = [u32::MAX, u32::MAX, 0, 0];
        for s in [-1.0f32, 1.0] {
            let off = side * s * half_gauge_m;
            for k in 0..=steps {
                let c = (a + off + d * (k as f32 / steps as f32)) / self.texel_m;
                let (x0, x1) = ((c.x - r).floor().max(0.0) as usize, ((c.x + r).ceil() as usize).min(self.w));
                let (z0, z1) = ((c.y - r).floor().max(0.0) as usize, ((c.y + r).ceil() as usize).min(self.h));
                for z in z0..z1 {
                    for x in x0..x1 {
                        if Vec2::new(x as f32 + 0.5, z as f32 + 0.5).distance(c) <= r + 0.25 {
                            self.cells[x + self.w * z] = [now, heading];
                            boxed = [boxed[0].min(x as u32), boxed[1].min(z as u32), boxed[2].max(x as u32 + 1), boxed[3].max(z as u32 + 1)];
                        }
                    }
                }
            }
        }
        if boxed[2] > boxed[0] {
            self.dirty.push(boxed);
        }
    }

    /// How many texels the world's shader still draws a mark on at `now`, the marks fading over `fade_s` (its own
    /// rule, voxel_env_world.wesl `tread_ground`: drawn while `1 - (now - marked) / fade_s` is above 0).
    pub fn drawn(&self, now: f32, fade_s: f32) -> usize {
        self.cells.iter().filter(|c| c[0] > 0.0 && 1.0 - (now - c[0]) / fade_s.max(1.0) > 0.0).count()
    }

    /// The boxes marked since the last call, each as its corner and size, texels, and its bytes row by row (two
    /// little-endian f32 a texel), for the texture.
    pub fn take_boxes(&mut self) -> Vec<(UVec2, UVec2, Vec<u8>)> {
        std::mem::take(&mut self.dirty)
            .into_iter()
            .map(|[x0, z0, x1, z1]| {
                let bytes = (z0..z1)
                    .flat_map(|z| self.cells[(x0 + z * self.w as u32) as usize..(x1 + z * self.w as u32) as usize].iter())
                    .flat_map(|c| c.iter().flat_map(|v| v.to_le_bytes()))
                    .collect();
                (UVec2::new(x0, z0), UVec2::new(x1 - x0, z1 - z0), bytes)
            })
            .collect()
    }

    /// One hull's step at `now`: its marks laid each `step_m` it drove (with `mark`); its speed over its last stretch,
    /// and whether its dust and the dust's noise are due (it races past `dust_speed_m_s`); `None` the first time it is
    /// seen.
    fn drive(&mut self, cfg: &TreadCfg, key: (u8, usize), pos: Vec2, now: f32, mark: bool) -> Option<(f32, bool, bool)> {
        let Some(s) = self.seen.get(&key).copied() else {
            self.seen.insert(key, Seen { at: pos, t: now, speed: 0.0, dust_t: -1e9, noise_t: -1e9 });
            return None;
        };
        let d = s.at.distance(pos);
        if d < cfg.step_m {
            return Some((s.speed, false, false));
        }
        // (farther at once than a hull drives in a frame or two: it was put there, it did not drive)
        let jump = d > (cfg.step_m * 4.0).max(6.0);
        if !jump && mark {
            self.stamp(s.at, pos, now, cfg.half_gauge_m, cfg.tread_w_m);
        }
        let speed = if jump { 0.0 } else { d / (now - s.t).max(1e-3) };
        let dust = speed >= cfg.dust_speed_m_s && now - s.dust_t >= cfg.dust_every_s;
        let noise = dust && now - s.noise_t >= cfg.dust_noise_every_s;
        self.seen.insert(key, Seen { at: pos, t: now, speed, dust_t: if dust { now } else { s.dust_t }, noise_t: if noise { now } else { s.noise_t } });
        Some((speed, dust, noise))
    }
}

/// Whether the ground's top at `p` is one of the dusty materials.
fn dusty(map: &VoxelMap, ids: &[u8], p: Vec2) -> bool {
    let [nx, _, nz] = map.world.dims();
    let (ix, iz) = ((p.x / map.voxel_m) as isize, (p.y / map.voxel_m) as isize);
    if ix < 0 || iz < 0 || ix as usize >= nx || iz as usize >= nz {
        return false;
    }
    let h = i32::from(map.world.heights()[ix as usize + nx * iz as usize]);
    h > 0 && ids.contains(&map.world.get(ix as i32, h - 1, iz as i32).0)
}

/// Each step: the hulls on the field lay their treads; the racing ones on dry ground throw dust up, the tank's heard
/// by the Horde.
#[allow(clippy::too_many_arguments)]
pub fn treads_step(
    cfg: Res<GameConfig>,
    time: Res<Time<Virtual>>,
    map: Option<Res<VoxelMap>>,
    land: Option<Res<crate::world::MapLand>>,
    mut treads: ResMut<Treads>,
    tanks: Query<&Tank>,
    pick: Option<Res<HullPick>>,
    fleet: Option<Res<Fleet>>,
    transports: Option<Res<Transports>>,
    mut fx: Option<ResMut<Fx>>,
    mut battle: Option<ResMut<Battle>>,
    mut dust_ids: Local<Vec<u8>>,
) {
    let Some(map) = map else { return };
    let c = &cfg.treads;
    let w = (map.side_m() / c.texel_m).ceil().max(1.0) as usize;
    // a new map: fresh ground (its texture is made new with it) and its own dusty grounds
    let fresh = land.as_ref().is_some_and(|l| l.is_added());
    if fresh || treads.w != w || treads.texel_m != c.texel_m {
        *treads = Treads::new(map.side_m(), c.texel_m);
        // (the materials named and their shades: a wadi's floor is a shade of the soil)
        let arid = land.as_ref().and_then(|l| l.land.spec.biome.as_ref()).is_some_and(|b| c.dust_biomes.contains(&b.id));
        let names: Vec<&String> = c.dust_materials.iter().chain(c.dust_biome_materials.iter().filter(|_| arid)).collect();
        *dust_ids = (1..=255u8)
            .filter(|&i| map.materials.get(i).is_some_and(|d| names.iter().any(|n| d.name == **n || d.name.strip_prefix(n.as_str()).is_some_and(|r| r.starts_with('~')))))
            .collect();
    }
    let now = time.elapsed_secs();
    // each hull, with whether it lays marks and throws the D3 puffs (by its hull: ours the one picked, a Rats' its own)
    let ours = c.lays(pick.as_ref().map(|p| p.0.as_str()));
    let mut hulls: Vec<((u8, usize), Vec2, (bool, bool))> = tanks.iter().enumerate().map(|(i, t)| ((0, i), t.pos, ours)).collect();
    if let Some(f) = &fleet {
        let lays = |k: usize| c.lays(f.defs.get(k).and_then(|d| d.hull.as_deref()));
        hulls.extend(f.vehs.iter().enumerate().filter(|(_, v)| v.hit.alive()).map(|(i, v)| ((1, i), v.d.pos, lays(v.kind))));
    }
    if let Some(t) = &transports {
        hulls.extend(t.list.iter().enumerate().filter(|(_, v)| v.hit.alive()).map(|(i, v)| ((2, i), v.d.pos, (true, true))));
    }
    for (key, pos, (mark, puffs)) in hulls {
        let Some((_, dust, noise)) = treads.drive(c, key, pos, now, mark) else { continue };
        if !dust || !dusty(&map, &dust_ids, pos) {
            continue;
        }
        if puffs && let Some(fx) = fx.as_deref_mut() {
            fx.dust(&cfg.fx, Vec3::new(pos.x, map.height_at(pos.x, pos.y) + 0.4, pos.y));
        }
        if noise
            && key.0 == 0
            && let Some(b) = battle.as_deref_mut()
        {
            b.hear(NoiseKind::Dust, pos);
        }
    }
}

/// The treads' side.
pub struct TreadsPlugin;

impl Plugin for TreadsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Treads>().add_systems(FixedUpdate, treads_step.in_set(super::PlaySet::Destruction));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> TreadCfg {
        crate::config::GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).expect("the shipped config").treads
    }

    /// A hull driven 10 m along +z leaves two treads `half_gauge_m` either side of its line, marked when it drove,
    /// heading 0; between them, beyond them and ahead of it the ground is unmarked; the boxes it marked come out once.
    #[test]
    fn a_hull_leaves_two_treads_either_side_of_its_line() {
        // Arrange
        let c = cfg();
        let mut t = Treads::new(40.0, c.texel_m);
        // Act
        let _ = t.drive(&c, (0, 0), Vec2::new(20.0, 10.0), 1.0, true);
        for k in 1..=40 {
            let _ = t.drive(&c, (0, 0), Vec2::new(20.0, 10.0 + k as f32 * 0.25), 1.0 + k as f32 * 0.05, true);
        }
        // Assert
        for s in [-1.0f32, 1.0] {
            let m = t.at(Vec2::new(20.0 + s * c.half_gauge_m, 15.0)).expect("on the map");
            assert!(m[0] > 1.0, "tread {s}: unmarked");
            assert!(m[1].abs() < 1e-3, "tread {s}: heading {}", m[1]);
        }
        assert_eq!(t.at(Vec2::new(20.0, 15.0)).expect("on the map")[0], 0.0, "between the treads");
        assert_eq!(t.at(Vec2::new(20.0 + c.half_gauge_m + c.tread_w_m + 0.5, 15.0)).expect("on the map")[0], 0.0, "beyond a tread");
        assert_eq!(t.at(Vec2::new(20.0 - c.half_gauge_m, 25.0)).expect("on the map")[0], 0.0, "ahead of the hull");
        let boxes = t.take_boxes();
        assert!(!boxes.is_empty() && boxes.iter().all(|(_, size, b)| b.len() == 8 * (size.x * size.y) as usize));
        assert!(boxes.iter().all(|(at, size, _)| size.x < 20 && at.x + size.x <= t.w as u32), "a stamp's box is small");
        assert!(t.take_boxes().is_empty(), "the boxes come out once");
    }

    /// The director, 2026-12-20 («anche le tracce nel terreno dei veicoli devono sparire dopo un po'»): the treads a
    /// hull leaves are drawn no more a minute after it drove by, though they show while it drives.
    #[test]
    fn a_hulls_treads_are_gone_a_minute_after_it_drove_by() {
        // Arrange
        let c = cfg();
        let mut t = Treads::new(40.0, c.texel_m);
        // Act: 10 m driven in two seconds
        for k in 0..=40 {
            let _ = t.drive(&c, (0, 0), Vec2::new(20.0, 10.0 + k as f32 * 0.25), 1.0 + k as f32 * 0.05, true);
        }
        // Assert
        assert!(t.drawn(3.0, c.fade_s) > 0, "no treads drawn as it drives");
        assert_eq!(t.drawn(3.0 + 60.0, c.fade_s), 0, "treads still drawn a minute on (fade_s {} s)", c.fade_s);
    }

    /// A hull put down far from where it stood leaves no tread across the gap; one racing past `dust_speed_m_s`
    /// raises dust (and its noise), one at a walk does not.
    #[test]
    fn a_jump_leaves_no_tread_and_only_a_racing_hull_raises_dust() {
        // Arrange
        let c = cfg();
        let mut t = Treads::new(60.0, c.texel_m);
        // Act: put down at 10 m, then 30 m on
        let _ = t.drive(&c, (1, 0), Vec2::new(10.0, 10.0), 1.0, true);
        let _ = t.drive(&c, (1, 0), Vec2::new(10.0, 40.0), 1.1, true);
        // Assert
        assert_eq!(t.at(Vec2::new(10.0 + c.half_gauge_m, 25.0)).expect("on the map")[0], 0.0, "a tread across the jump");
        // a walk, then a race
        let walk = t.drive(&c, (1, 0), Vec2::new(10.0, 41.0), 2.1, true).expect("it moved");
        assert!(!walk.1, "dust at {} m/s", walk.0);
        let race = t.drive(&c, (1, 0), Vec2::new(10.0, 42.0), 2.2, true).expect("it moved");
        assert!(race.0 >= c.dust_speed_m_s && race.1 && race.2, "no dust at {} m/s", race.0);
    }
}
