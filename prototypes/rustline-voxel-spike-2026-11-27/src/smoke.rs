// PROTOTYPE - NOT FOR PRODUCTION
// S3.6, smoke (DESIGN.md section 11): a density volume of 1 m cells over the whole map (256 x 64 x 256 for the 256 m
// map: 4 MiB as an R8 texture; DESIGN.md said 16 cells tall, 64 cover the relief and what rises above it). It is
// stepped on the CPU a few times a second, only inside the box where there is smoke:
// - sources add density: a smoke grenade's cloud (radius and time from config.js smoke_nade_*), every fire a little;
// - it spreads to its six neighbours, the wind carries it (config.js fx_wind_*), it rises a little, and it thins out;
// - the voxel pass marches the box along each ray up to the first voxel and blends grey by the density crossed;
// - line of sight: `optical_depth(a, b)` sums density x metres between two points; past `los_block` the view is
//   blocked. A unit's sight check calls it next to its wall check (one walk over 1 m cells, a few dozen reads).

use bevy::math::{IVec3, UVec3, Vec3};
use serde::Deserialize;

/// spike.toml `[smoke]`.
#[derive(Deserialize, Clone, Debug)]
pub struct SmokeCfg {
    pub enabled: bool,
    /// Cell side (m).
    pub cell_m: f32,
    /// Seconds between two steps.
    pub tick_s: f32,
    /// Share of a cell exchanged with its neighbours a second.
    pub spread_s: f32,
    /// Seconds for the density to fall to 1/e.
    pub fade_s: f32,
    /// Wind (x, z) and rise, metres a second.
    pub wind_m_s: [f32; 2],
    pub rise_m_s: f32,
    /// A grenade's cloud: radius (m), seconds it is fed, density a second at its heart.
    pub grenade_r_m: f32,
    pub grenade_s: f32,
    pub grenade_rate: f32,
    /// Density a second a fire feeds into the cell above it.
    pub fire_rate: f32,
    /// Density x metres past which a line of sight is blocked.
    pub los_block: f32,
    /// Below this density a cell counts as clear (the box shrinks past it).
    pub clear: f32,
    /// Drawing: density x metres that make the smoke fully opaque, step along the ray (cells), most steps.
    pub draw_opaque: f32,
    pub draw_step: f32,
    pub draw_steps: u32,
    /// Smoke colour (sRGB).
    pub color: u32,
}

#[derive(Clone, Debug)]
pub struct Source {
    /// Centre in cells, radius in cells.
    pub c: Vec3,
    pub r: f32,
    pub until: f32,
    pub rate: f32,
}

pub struct Smoke {
    pub dims: UVec3,
    pub cell_m: f32,
    pub d: Vec<f32>,
    tmp: Vec<f32>,
    /// The box with smoke in it (cells, inclusive); None = no smoke.
    pub bx: Option<(IVec3, IVec3)>,
    /// The box last sent to the GPU, so cells that cleared are sent as zero.
    pub sent: Option<(IVec3, IVec3)>,
    pub sources: Vec<Source>,
    pub t: f32,
    acc: f32,
}

impl Smoke {
    /// A volume over a world of `world_m` metres.
    pub fn new(cfg: &SmokeCfg, world_m: Vec3) -> Self {
        let dims = (world_m / cfg.cell_m).ceil().as_uvec3().max(UVec3::ONE);
        let n = (dims.x * dims.y * dims.z) as usize;
        Self { dims, cell_m: cfg.cell_m, d: vec![0.0; n], tmp: vec![0.0; n], bx: None, sent: None, sources: Vec::new(), t: 0.0, acc: 0.0 }
    }

    #[inline]
    fn idx(&self, x: i32, y: i32, z: i32) -> usize {
        x as usize + self.dims.x as usize * (y as usize + self.dims.y as usize * z as usize)
    }

    #[inline]
    fn inside(&self, c: IVec3) -> bool {
        c.cmpge(IVec3::ZERO).all() && c.cmplt(self.dims.as_ivec3()).all()
    }

    /// Density at a cell (0 outside).
    pub fn at(&self, c: IVec3) -> f32 {
        if self.inside(c) { self.d[self.idx(c.x, c.y, c.z)] } else { 0.0 }
    }

    fn grow(&mut self, lo: IVec3, hi: IVec3) {
        let max = self.dims.as_ivec3() - IVec3::ONE;
        let (lo, hi) = (lo.clamp(IVec3::ZERO, max), hi.clamp(IVec3::ZERO, max));
        self.bx = Some(match self.bx {
            Some((a, b)) => (a.min(lo), b.max(hi)),
            None => (lo, hi),
        });
    }

    /// A smoke grenade bursts at `at_m` (metres).
    pub fn grenade(&mut self, cfg: &SmokeCfg, at_m: Vec3) {
        let c = at_m / self.cell_m;
        let r = cfg.grenade_r_m / self.cell_m;
        self.sources.push(Source { c, r, until: self.t + cfg.grenade_s, rate: cfg.grenade_rate });
        self.grow((c - Vec3::splat(r + 1.0)).floor().as_ivec3(), (c + Vec3::splat(r + 1.0)).ceil().as_ivec3());
    }

    /// Adds `amount` of density to the cell holding `at_m` (a fire's puff).
    pub fn puff(&mut self, at_m: Vec3, amount: f32) {
        let c = (at_m / self.cell_m).floor().as_ivec3();
        if self.inside(c) {
            let i = self.idx(c.x, c.y, c.z);
            self.d[i] = (self.d[i] + amount).min(1.0);
            self.grow(c, c);
        }
    }

    /// Advances by dt; `fires_m` are the burning points (metres). Returns true when a step ran (the box changed).
    pub fn update(&mut self, cfg: &SmokeCfg, dt: f32, fires_m: &[Vec3]) -> bool {
        self.t += dt;
        self.acc += dt;
        if self.acc < cfg.tick_s {
            return false;
        }
        let h = self.acc;
        self.acc = 0.0;
        // Sources.
        let t = self.t;
        self.sources.retain(|s| s.until > t);
        let srcs = self.sources.clone();
        for s in &srcs {
            let lo = (s.c - Vec3::splat(s.r)).floor().as_ivec3();
            let hi = (s.c + Vec3::splat(s.r)).ceil().as_ivec3();
            for z in lo.z..=hi.z {
                for y in lo.y..=hi.y {
                    for x in lo.x..=hi.x {
                        let c = IVec3::new(x, y, z);
                        let q = (c.as_vec3() + Vec3::splat(0.5) - s.c).length() / s.r.max(1e-3);
                        if q < 1.0 && self.inside(c) {
                            let i = self.idx(x, y, z);
                            self.d[i] = (self.d[i] + s.rate * h * (1.0 - q)).min(1.0);
                        }
                    }
                }
            }
        }
        for f in fires_m {
            self.puff(*f + Vec3::Y * self.cell_m, cfg.fire_rate * h);
        }
        let Some((lo, hi)) = self.bx else { return false };
        // The box grows by one cell for the spread and the drift, then each cell takes from its neighbours, is carried
        // by the wind (upwind, a share of a cell a step) and thins out.
        let max = self.dims.as_ivec3() - IVec3::ONE;
        let (lo, hi) = ((lo - IVec3::ONE).max(IVec3::ZERO), (hi + IVec3::ONE).min(max));
        let k = (cfg.spread_s * h).min(0.9);
        let v = Vec3::new(cfg.wind_m_s[0], cfg.rise_m_s, cfg.wind_m_s[1]) * h / self.cell_m;
        let v = v.clamp(Vec3::splat(-1.0), Vec3::splat(1.0));
        let fade = (-h / cfg.fade_s.max(1e-3)).exp();
        // Row by row: the six neighbours' rows are found once a row (None past the volume's edge = no smoke there).
        let (sx, sy) = (self.dims.x as usize, (self.dims.x * self.dims.y) as usize);
        let (d, tmp) = (&self.d, &mut self.tmp);
        let (ax, ay, az) = (v.x.abs(), v.y.abs(), v.z.abs());
        let k6 = k / 6.0;
        let clear = cfg.clear;
        let (mut nlo, mut nhi) = (IVec3::splat(i32::MAX), IVec3::splat(i32::MIN));
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                let row = |dy: i32, dz: i32| -> Option<usize> {
                    let (yy, zz) = (y + dy, z + dz);
                    (yy >= 0 && zz >= 0 && yy <= max.y && zz <= max.z).then(|| yy as usize * sx + zz as usize * sy)
                };
                let r = y as usize * sx + z as usize * sy;
                let (ym, yp, zm, zp) = (row(-1, 0), row(1, 0), row(0, -1), row(0, 1));
                // Upwind: the rows the wind and the rise come from.
                let (uy, uz) = (if v.y > 0.0 { ym } else { yp }, if v.z > 0.0 { zm } else { zp });
                let (mut xlo, mut xhi) = (i32::MAX, i32::MIN);
                for x in lo.x..=hi.x {
                    let xi = x as usize;
                    let at = |o: Option<usize>| o.map_or(0.0, |b| d[b + xi]);
                    let c = d[r + xi];
                    let xm = if x > 0 { d[r + xi - 1] } else { 0.0 };
                    let xp = if x < max.x { d[r + xi + 1] } else { 0.0 };
                    let sum = xm + xp + at(ym) + at(yp) + at(zm) + at(zp);
                    let ux = if v.x > 0.0 { xm } else { xp };
                    // Spread to the neighbours, then what flows in from upwind less what flows out, then the fade.
                    let mut n = c + k6 * sum - k * c + ax * (ux - c) + ay * (at(uy) - c) + az * (at(uz) - c);
                    n = (n * fade).clamp(0.0, 1.0);
                    // Below `clear` a cell is empty, so nothing is left behind outside the box.
                    if n <= clear {
                        n = 0.0;
                    } else {
                        xlo = xlo.min(x);
                        xhi = xhi.max(x);
                    }
                    tmp[r + xi] = n;
                }
                if xlo <= xhi {
                    nlo = nlo.min(IVec3::new(xlo, y, z));
                    nhi = nhi.max(IVec3::new(xhi, y, z));
                }
            }
        }
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                let a = self.idx(lo.x, y, z);
                let b = self.idx(hi.x, y, z);
                self.d[a..=b].copy_from_slice(&self.tmp[a..=b]);
            }
        }
        if nlo.x > nhi.x && self.sources.is_empty() {
            for z in lo.z..=hi.z {
                for y in lo.y..=hi.y {
                    let a = self.idx(lo.x, y, z);
                    let b = self.idx(hi.x, y, z);
                    self.d[a..=b].iter_mut().for_each(|v| *v = 0.0);
                }
            }
            self.bx = None;
        } else if nlo.x <= nhi.x {
            self.bx = Some((nlo, nhi));
        }
        for s in &srcs {
            if s.until > self.t {
                self.grow((s.c - Vec3::splat(s.r + 1.0)).floor().as_ivec3(), (s.c + Vec3::splat(s.r + 1.0)).ceil().as_ivec3());
            }
        }
        true
    }

    /// Density x metres along the segment a-b (metres): half a cell a step.
    pub fn optical_depth(&self, a: Vec3, b: Vec3) -> f32 {
        let len = (b - a).length();
        if len <= 0.0 || self.bx.is_none() {
            return 0.0;
        }
        let step = self.cell_m * 0.5;
        let n = (len / step).ceil() as usize;
        let mut sum = 0.0;
        for i in 0..n {
            let p = a + (b - a) * ((i as f32 + 0.5) / n as f32);
            sum += self.at((p / self.cell_m).floor().as_ivec3());
        }
        sum * len / n as f32
    }

    /// Is the line of sight from a to b (metres) blocked by smoke?
    pub fn blocks(&self, cfg: &SmokeCfg, a: Vec3, b: Vec3) -> bool {
        self.optical_depth(a, b) > cfg.los_block
    }

    /// The box to send to the GPU now (the union of the smoke's box and the last one sent), as bytes 0-255, and
    /// remembers it. None when there is nothing to send.
    pub fn take_upload(&mut self) -> Option<(UVec3, UVec3, Vec<u8>)> {
        let (lo, hi) = match (self.bx, self.sent) {
            (Some((a, b)), Some((c, d))) => (a.min(c), b.max(d)),
            (Some(x), None) | (None, Some(x)) => x,
            (None, None) => return None,
        };
        self.sent = self.bx;
        let size = (hi - lo + IVec3::ONE).as_uvec3();
        let mut bytes = Vec::with_capacity((size.x * size.y * size.z) as usize);
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    bytes.push((self.d[self.idx(x, y, z)] * 255.0).round() as u8);
                }
            }
        }
        Some((lo.as_uvec3(), size, bytes))
    }

    /// Cells in the box (for the measurement row).
    pub fn box_cells(&self) -> usize {
        self.bx.map(|(a, b)| ((b - a + IVec3::ONE).as_uvec3().element_product()) as usize).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> SmokeCfg {
        let c = crate::load_config_from(&std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/spike.toml")));
        c.smoke.expect("[smoke]")
    }

    fn run(s: &mut Smoke, c: &SmokeCfg, secs: f32) {
        for _ in 0..(secs / 0.05) as usize {
            s.update(c, 0.05, &[]);
        }
    }

    #[test]
    fn a_grenade_screen_blocks_the_view_then_thins_out() {
        let c = cfg();
        let mut s = Smoke::new(&c, Vec3::new(128.0, 32.0, 128.0));
        let (a, b) = (Vec3::new(40.0, 3.0, 64.0), Vec3::new(90.0, 3.0, 64.0));
        assert!(!s.blocks(&c, a, b), "clear before");
        s.grenade(&c, Vec3::new(64.0, 3.0, 64.0));
        run(&mut s, &c, 6.0);
        eprintln!("screen after 6 s: {:.1} density x m across, box {} cells", s.optical_depth(a, b), s.box_cells());
        assert!(s.blocks(&c, a, b), "the screen blocks the line of sight");
        assert!(!s.blocks(&c, a + Vec3::Y * 25.0, b + Vec3::Y * 25.0), "but not 25 m above it");
        run(&mut s, &c, c.grenade_s + 4.0 * c.fade_s);
        eprintln!("after it is spent: {:.2}", s.optical_depth(a, b));
        assert!(!s.blocks(&c, a, b), "it thins out once the grenade is spent");
    }

    #[test]
    fn the_wind_carries_it_downwind() {
        let c = cfg();
        let mut s = Smoke::new(&c, Vec3::new(128.0, 32.0, 128.0));
        for z in 63..66 {
            for y in 4..7 {
                for x in 63..66 {
                    s.puff(Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5), 1.0);
                }
            }
        }
        run(&mut s, &c, 6.0);
        // The centre of the density, along the wind (x, z).
        let (mut m, mut w) = (Vec3::ZERO, 0.0);
        for z in 0..s.dims.z as i32 {
            for y in 0..s.dims.y as i32 {
                for x in 0..s.dims.x as i32 {
                    let d = s.at(IVec3::new(x, y, z));
                    m += (IVec3::new(x, y, z).as_vec3() + Vec3::splat(0.5)) * d;
                    w += d;
                }
            }
        }
        assert!(w > 0.0, "some smoke left after 6 s");
        let centre = m / w;
        let wind = Vec3::new(c.wind_m_s[0], 0.0, c.wind_m_s[1]).normalize();
        let moved = (centre - Vec3::new(64.5, 5.5, 64.5)).dot(wind);
        eprintln!("puff centre moved {moved:.2} m downwind in 6 s");
        assert!(moved > 1.0);
    }

    #[test]
    fn the_upload_covers_the_cleared_cells_too() {
        let c = cfg();
        let mut s = Smoke::new(&c, Vec3::new(64.0, 16.0, 64.0));
        s.puff(Vec3::new(10.0, 2.0, 10.0), 1.0);
        let (lo, size, bytes) = s.take_upload().unwrap();
        assert_eq!((lo, size), (UVec3::new(10, 2, 10), UVec3::ONE));
        assert_eq!(bytes, vec![255]);
        s.d.iter_mut().for_each(|v| *v = 0.0);
        s.bx = None;
        let (lo, _, bytes) = s.take_upload().expect("the old box goes up once more, as zero");
        assert_eq!((lo, bytes), (UVec3::new(10, 2, 10), vec![0]));
        assert!(s.take_upload().is_none());
    }
}
