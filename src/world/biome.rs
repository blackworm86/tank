//! A biome's look on the voxels (porting phase 9b): the ground's colours tinted as js/ground.js `groundPaint` tints
//! them (dry grass in patches over sand and soil, the soil's own tint, the rock's, the muddy bed under the water) and
//! the water's colour, from the biome's entry in `data/base/lands.toml` (js/content/base/lands.js @35266ce).
//!
//! The JS paints each 25 cm column's top with a mix that changes in noise patches; the voxels hold one colour a
//! material, so the patches of grass are two materials of their own (GRASS at the heart of a patch, GRASS_THIN at half
//! the mix on its edge, chosen by the same noise in [`super::columns`]), the soil's tint takes its patches' mean, and the bed under the water is MUD. The mixes are made
//! in linear light, as the JS's colours are.

use super::{
    geography::BiomeDef,
    materials::{GroundIds, MaterialTable},
};

/// The two ground materials a biome map adds to the generator's: grass patches and the muddy bed under water.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiomeGround {
    /// Dry grass in patches over sand and soil: the patch's heart.
    pub grass: u8,
    /// The patch's edge: half the grass's mix.
    pub grass_thin: u8,
    /// The ground under the water.
    pub mud: u8,
}

/// The mean of the soil tint's patches, `smooth(0.5, 0.7, fbm(x / 5, z / 5))` over a map, which the voxels take
/// whole.
pub const DIRT_PATCH_MEAN: f32 = 0.25;

/// An sRGB colour, 0xRRGGBB, to linear light.
pub fn linear(c: u32) -> [f32; 3] {
    let ch = |s: u32| {
        let v = ((c >> s) & 0xff) as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    [ch(16), ch(8), ch(0)]
}

/// Linear light to an sRGB colour, 0xRRGGBB.
pub fn srgb(l: [f32; 3]) -> u32 {
    let ch = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        let v = if x <= 0.003_130_8 { 12.92 * x } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
        (v * 255.0).round() as u32
    };
    (ch(l[0]) << 16) | (ch(l[1]) << 8) | ch(l[2])
}

/// `a` moved toward `b` by `k` (0 to 1), in linear light (the JS's `mix`).
///
/// ```
/// use rustline::world::biome::mix;
/// assert_eq!(mix(0x102030, 0xffffff, 0.0), 0x102030);
/// assert_eq!(mix(0x102030, 0xffffff, 1.0), 0xffffff);
/// ```
pub fn mix(a: u32, b: u32, k: f32) -> u32 {
    let (la, lb) = (linear(a), linear(b));
    srgb([0, 1, 2].map(|i| la[i] + (lb[i] - la[i]) * k))
}

/// A colour times `k` in linear light (the JS's brightness factor).
pub fn shade(c: u32, k: f32) -> u32 {
    srgb(linear(c).map(|v| v * k))
}

/// Tints the ground materials of `t` for biome `b` and returns the grass and mud ids. The error names a material the
/// table lacks.
pub fn tint(t: &mut MaterialTable, g: GroundIds, b: &BiomeDef) -> Result<BiomeGround, String> {
    let id = |name: &str| t.id_of(name).ok_or_else(|| format!("no material named {name}"));
    let (grass, grass_thin, mud) = (id("GRASS")?, id("GRASS_THIN")?, id("MUD")?);
    let color = |id: u8| t.get(id).map_or(0, |d| d.color);
    let k = |v: f64| v as f32;
    // soil and sand: the soil's tint at its patches' mean
    let soil = |c: u32| mix(c, b.tint_dirt, DIRT_PATCH_MEAN * k(b.tint_dirt_k) * 0.5);
    let (sand_c, dirt_c) = (soil(color(g.sand)), soil(color(g.dirt)));
    // rock: mix(tr, sr * 0.6)
    let rock = |c: u32| mix(c, b.tint_rock, k(b.tint_rock_k) * 0.6);
    let (rock_c, red_c) = (rock(color(g.rock)), rock(color(g.red)));
    // dry grass over the soil: mix(tg, patch * sg * 0.85) where the patch is whole
    let grass_c = mix(dirt_c, b.tint_grass, k(b.tint_grass_k) * 0.85);
    let thin_c = mix(dirt_c, b.tint_grass, k(b.tint_grass_k) * 0.85 * 0.5);
    // under the water: mix(tm, 0.45 + sm * 0.3), darkened to 0.72
    let mud_c = shade(mix(dirt_c, b.tint_mud, 0.45 + k(b.tint_mud_k) * 0.3), 0.72);
    for (i, c) in [(g.sand, sand_c), (g.dirt, dirt_c), (g.rock, rock_c), (g.red, red_c), (grass, grass_c), (grass_thin, thin_c), (mud, mud_c), (g.water, b.water_color)] {
        t.set_color(i, c);
    }
    Ok(BiomeGround { grass, grass_thin, mud })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{geography::tests::map_cfg, materials::MaterialDef};

    fn table() -> (MaterialTable, GroundIds) {
        let d = |id: u8, name: &str, color: u32| MaterialDef { id, name: name.into(), color, ..Default::default() };
        let t = MaterialTable::new(&[
            d(1, "BED", 0x3b2b22),
            d(2, "SAND", 0xd8a560),
            d(3, "DIRT", 0x9e6c47),
            d(4, "ROCK", 0x91624a),
            d(5, "RED", 0xb4573b),
            d(7, "WATER", 0x3d6e8c),
            d(8, "GRASS", 0x9e6c47),
            d(9, "MUD", 0x9e6c47),
            d(10, "GRASS_THIN", 0x9e6c47),
        ])
        .unwrap();
        let g = GroundIds::resolve(&t).unwrap();
        (t, g)
    }

    #[test]
    fn the_colours_go_to_linear_and_back() {
        for c in [0x000000, 0xffffff, 0x9e6c47, 0x5a7e36] {
            assert_eq!(srgb(linear(c)), c);
        }
    }

    #[test]
    fn a_forest_greens_its_grass_and_darkens_its_water() {
        let (mut t, g) = table();
        let mut forest = map_cfg().biome[1].clone();
        forest.tint_grass = 0x5a7e36;
        forest.tint_grass_k = 0.62;
        forest.water_color = 0x2e4c42;
        let bg = tint(&mut t, g, &forest).unwrap();
        let c = t.colors();
        // half of the green tint over the brown soil (0.85 x 0.62): an olive, greener than the soil
        let (grass, soil) = (linear(c[bg.grass as usize]), linear(c[g.dirt as usize]));
        assert!(grass[1] / grass[0] > soil[1] / soil[0] + 0.2, "the grass is greener than the soil: {:06x}", c[bg.grass as usize]);
        assert_eq!(c[g.water as usize], 0x2e4c42);
        let (mud, dirt) = (linear(c[bg.mud as usize]), linear(c[g.dirt as usize]));
        assert!(mud.iter().sum::<f32>() < dirt.iter().sum::<f32>(), "the mud is darker than the soil");
        assert_eq!(c[g.bed as usize], 0x3b2b22, "the bedrock keeps its colour");
    }

    #[test]
    fn a_table_without_grass_names_it() {
        let d = |id: u8, name: &str| MaterialDef { id, name: name.into(), ..Default::default() };
        let mut t = MaterialTable::new(&[d(1, "BED"), d(2, "SAND"), d(3, "DIRT"), d(4, "ROCK"), d(5, "RED"), d(7, "WATER")]).unwrap();
        let g = GroundIds::resolve(&t).unwrap();
        assert!(tint(&mut t, g, &map_cfg().biome[0]).unwrap_err().contains("GRASS"));
    }
}
