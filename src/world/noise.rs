//! The noise and random draws of the map generator, ported from the JS prototype at commit 2d9cd4d:
//! `hash2`, `vnoise`, `fbm`, `smooth` (js/world.js) and `landRng` (js/land.js). Same arithmetic, same results: the
//! tests hold values computed by the JS itself.

/// Integer hash of a lattice point to [0, 1) (js/world.js `hash2`).
///
/// ```
/// assert_eq!(rustline::world::noise::hash2(0, 0, 0), 0.0);
/// ```
pub fn hash2(x: i32, z: i32, s: i32) -> f64 {
    let mut h = x.wrapping_mul(374_761_393).wrapping_add(z.wrapping_mul(668_265_263)).wrapping_add(s.wrapping_mul(1_442_695_041));
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    h ^= ((h as u32) >> 16) as i32;
    f64::from(h as u32) / 4_294_967_296.0
}

/// Smooth value noise in [0, 1) (js/world.js `vnoise`).
pub fn vnoise(x: f64, z: f64, s: i32) -> f64 {
    let (ix, iz) = (x.floor(), z.floor());
    let (fx, fz) = (x - ix, z - iz);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let (ix, iz) = (ix as i32, iz as i32);
    let a = hash2(ix, iz, s);
    let b = hash2(ix + 1, iz, s);
    let c = hash2(ix, iz + 1, s);
    let d = hash2(ix + 1, iz + 1, s);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

/// `oct` octaves of value noise, normalised to [0, 1) (js/world.js `fbm`).
pub fn fbm(x: f64, z: f64, s: i32, oct: u32) -> f64 {
    let (mut t, mut amp, mut f, mut n) = (0.0, 0.5, 1.0, 0.0);
    for i in 0..oct as i32 {
        t += amp * vnoise(x * f, z * f, s + i * 31);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    t / n
}

/// Smoothstep from `a` to `b`; `a` may be above `b` (js/world.js `smooth`).
///
/// ```
/// use rustline::world::noise::smooth;
/// assert_eq!(smooth(0.0, 1.0, 0.5), 0.5);
/// assert_eq!(smooth(13.0, 9.0, 20.0), 0.0);
/// ```
pub fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A seeded generator of floats in [0, 1) (js/land.js `landRng`, mulberry32). The generator draws everything from
/// it, so a seed gives the same map every time.
#[derive(Debug, Clone)]
pub struct LandRng(i32);

impl LandRng {
    /// A generator from a seed (0 counts as 1, as in the JS).
    pub fn new(seed: u32) -> Self {
        LandRng(if seed == 0 { 1 } else { seed as i32 })
    }

    /// The next draw in [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let s = self.0;
        let mut t = (s ^ ((s as u32) >> 15) as i32).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ ((t as u32) >> 7) as i32).wrapping_mul(61 | t)) ^ t;
        f64::from((t ^ ((t as u32) >> 14) as i32) as u32) / 4_294_967_296.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values printed by the JS functions of js/world.js and js/land.js @2d9cd4d under node 24.
    const JS_HASH: [((i32, i32, i32), f64); 3] =
        [((0, 0, 0), 0.0), ((3, -7, 123_457), 0.188_173_759_030_178_2), ((-1000, 2500, 999_999), 0.496_299_568_098_038_43)];

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn hash2_matches_the_js() {
        for ((x, z, s), want) in JS_HASH {
            assert!(close(hash2(x, z, s), want), "hash2({x}, {z}, {s}) = {} not {want}", hash2(x, z, s));
        }
    }

    #[test]
    fn vnoise_matches_the_js() {
        assert!(close(vnoise(1.3, 2.7, 5), 0.559_735_510_322_72));
        assert!(close(vnoise(-4.25, 10.5, 77), 0.543_285_813_670_081_6));
    }

    #[test]
    fn fbm_matches_the_js() {
        assert!(close(fbm(12.5 / 36.0, 40.25 / 36.0, 4242, 4), 0.510_714_147_092_078_1));
        assert!(close(fbm(-3.1, 7.9, 9, 3), 0.544_318_059_071_123_6));
    }

    #[test]
    fn land_rng_matches_the_js() {
        let mut r = LandRng::new(77);
        for want in [0.425_601_355_731_487_3, 0.042_219_757_800_921_8, 0.696_006_729_733_198_9] {
            assert!(close(r.next_f64(), want));
        }
    }

    #[test]
    fn smooth_runs_both_ways_and_clamps() {
        assert_eq!(smooth(0.0, 1.0, -1.0), 0.0);
        assert_eq!(smooth(0.0, 1.0, 2.0), 1.0);
        assert_eq!(smooth(13.0, 9.0, 9.0), 1.0);
    }
}
