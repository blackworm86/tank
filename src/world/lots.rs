//! The lots (map redesign, phase 2; XCOM 2's plots and parcels, `reports/Mappe semi procedurali alla XCOM 2.md`): the
//! land outside the city is cut into lots `lot_m` metres a side with a strip of `lot_gap` metres between them,
//! "tic-tac-toe with thick lines". A block (a farm, a village, a settlement, an industrial yard, a hut) takes one lot,
//! two side by side or a square of four: 24, 24 x 48 and 48 x 48 m with the rule's numbers. Nothing built stands in a
//! strip, so the wall of one block never is the wall of another and a shot that breaks one does not open its neighbour.
//!
//! Phase 8 (T7): lots only in the built zones, a road near but none on them, off the banks and off a crossing's
//! straight run ([`Lots::close`]); each block a square of one lot or four, 24 or 48 m with their strips, a piece of
//! the catalogue; the strips 4-6 m wide.
//!
//! The city keeps its own grid of blocks and streets (src/world/kit.rs `city_grid`), lots of the same kind already.
//! The sites (start, exit, outposts, camps, fortress) stand where the route puts them: the lots under their pads are
//! taken before the blocks are placed.

use super::plot::Site;

/// A lot's interior, metres: `[x0, z0, x1, z1)`.
pub type Rect = [i32; 4];

/// The lot grid of a map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lots {
    /// A lot's side with its strip, metres.
    pub pitch: i32,
    /// The strip between two lots, metres.
    pub gap: i32,
    /// The grid's corner, metres.
    pub ox: i32,
    /// See `ox`.
    pub oz: i32,
    /// Lots a side.
    pub nx: i32,
    /// See `nx`.
    pub nz: i32,
    /// Whether each lot is taken, `i + nx * j`.
    pub used: Vec<bool>,
    /// The blocks placed, each its lots' interior.
    pub taken: Vec<Rect>,
    /// Phase 8: the lots closed as off the built zones, `i + nx * j`.
    pub closed: Vec<bool>,
    /// Phase 8: the lots a road cuts, shortened to the interior left clear of it (taken alone, never in a square of
    /// four), `i + nx * j`.
    pub cut: Vec<Option<Rect>>,
}

impl Lots {
    /// The grid over a map `n` metres a side, kept `edge` metres off its edge.
    #[must_use]
    pub fn new(n: i32, pitch: i32, gap: i32, edge: i32) -> Self {
        let pitch = pitch.max(gap + 4);
        let k = ((n - 2 * edge) / pitch).max(0);
        let ox = (n - k * pitch) / 2;
        Self { pitch, gap, ox, oz: ox, nx: k, nz: k, used: vec![false; (k * k) as usize], taken: Vec::new(), closed: vec![false; (k * k) as usize], cut: vec![None; (k * k) as usize] }
    }

    /// The interior a block of `si` x `sj` lots from (i, j) is drawn in: a cut lot's shortened interior when it is one
    /// lot, [`Self::rect`] otherwise.
    #[must_use]
    pub fn interior(&self, i: i32, j: i32, si: i32, sj: i32) -> Rect {
        if si == 1 && sj == 1 && i >= 0 && j >= 0 && i < self.nx && j < self.nz {
            if let Some(r) = self.cut[(i + self.nx * j) as usize] {
                return r;
            }
        }
        self.rect(i, j, si, sj)
    }

    /// The free lots, and the free squares of four (the blocks of 48 m).
    #[must_use]
    pub fn open(&self) -> (usize, usize) {
        (self.used.iter().filter(|u| !**u).count(), self.groups(2, 2).len())
    }

    /// Phase 8 (T7): the grid moved by (`dx`, `dz`) metres from [`Self::new`]'s, its lots still `edge` metres off the
    /// map's edge (a lot fewer a side where the move pushes the last one out).
    #[must_use]
    pub fn shifted(n: i32, pitch: i32, gap: i32, edge: i32, dx: i32, dz: i32) -> Self {
        let mut l = Self::new(n, pitch, gap, edge);
        let (ox, oz) = (l.ox + dx, l.oz + dz);
        let fit = |o: i32| {
            let mut o = o;
            while o - l.pitch >= edge {
                o -= l.pitch;
            }
            (o, ((n - edge - o) / l.pitch).max(0))
        };
        let ((ox, nx), (oz, nz)) = (fit(ox), fit(oz));
        l.ox = ox;
        l.oz = oz;
        l.nx = nx;
        l.nz = nz;
        l.used = vec![false; (nx * nz) as usize];
        l.closed = l.used.clone();
        l.cut = vec![None; (nx * nz) as usize];
        l
    }

    /// How many lots a side `len` metres long needs: one, two, or none fits it.
    #[must_use]
    pub fn span(&self, len: i32) -> Option<i32> {
        (1..=2).find(|&s| len <= s * self.pitch - self.gap)
    }

    /// The interior of the `si` x `sj` lots from lot (i, j).
    #[must_use]
    pub fn rect(&self, i: i32, j: i32, si: i32, sj: i32) -> Rect {
        let h = self.gap / 2;
        [self.ox + i * self.pitch + h, self.oz + j * self.pitch + h, self.ox + (i + si) * self.pitch - (self.gap - h), self.oz + (j + sj) * self.pitch - (self.gap - h)]
    }

    /// Whether the `si` x `sj` lots from (i, j) are on the grid and all free (a cut lot only alone).
    #[must_use]
    pub fn free(&self, i: i32, j: i32, si: i32, sj: i32) -> bool {
        let alone = si == 1 && sj == 1;
        i >= 0
            && j >= 0
            && i + si <= self.nx
            && j + sj <= self.nz
            && (j..j + sj).all(|b| (i..i + si).all(|a| !self.used[(a + self.nx * b) as usize] && (alone || self.cut[(a + self.nx * b) as usize].is_none())))
    }

    /// Takes the `si` x `sj` lots from (i, j) for a block.
    pub fn take(&mut self, i: i32, j: i32, si: i32, sj: i32) -> Rect {
        for b in j..j + sj {
            for a in i..i + si {
                self.used[(a + self.nx * b) as usize] = true;
            }
        }
        let r = self.interior(i, j, si, sj);
        self.taken.push(r);
        r
    }

    /// Takes every lot a site's pad (and `pad_r() + margin` round its centre) reaches into.
    pub fn take_sites(&mut self, sites: &[Site], margin: i32) {
        for j in 0..self.nz {
            for i in 0..self.nx {
                let r = self.rect(i, j, 1, 1);
                if sites.iter().any(|s| {
                    let (cx, cz) = (s.x.clamp(r[0], r[2]), s.z.clamp(r[1], r[3]));
                    f64::from(cx - s.x).hypot(f64::from(cz - s.z)) < f64::from(s.pad_r() + margin)
                }) {
                    self.used[(i + self.nx * j) as usize] = true;
                }
            }
        }
    }

    /// Phase 8 (T7): closes every free lot whose interior `open` refuses (off the built zones); returns how many.
    pub fn close(&mut self, open: impl Fn(&Rect) -> bool) -> usize {
        let mut k = 0;
        for j in 0..self.nz {
            for i in 0..self.nx {
                let c = (i + self.nx * j) as usize;
                if !self.used[c] && !open(&self.rect(i, j, 1, 1)) {
                    self.used[c] = true;
                    self.closed[c] = true;
                    k += 1;
                }
            }
        }
        k
    }

    /// Phase 8 (T7): opens again each closed lot `shorten` finds a shorter interior for (a lot a road cuts, kept
    /// clear of it); returns how many.
    pub fn shorten(&mut self, shorten: impl Fn(&Rect) -> Option<Rect>) -> usize {
        let mut k = 0;
        for j in 0..self.nz {
            for i in 0..self.nx {
                let c = (i + self.nx * j) as usize;
                if self.closed[c]
                    && let Some(r) = shorten(&self.rect(i, j, 1, 1))
                {
                    self.used[c] = false;
                    self.closed[c] = false;
                    self.cut[c] = Some(r);
                    k += 1;
                }
            }
        }
        k
    }

    /// The groups of `si` x `sj` free lots, by their first lot.
    #[must_use]
    pub fn groups(&self, si: i32, sj: i32) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        for j in 0..self.nz {
            for i in 0..self.nx {
                if self.free(i, j, si, sj) {
                    out.push((i, j));
                }
            }
        }
        out
    }

    /// Whether the box from (x, z), `w` x `d` metres, lies inside one lot's interior (any lot, taken or not).
    #[must_use]
    pub fn inside_one(&self, x: i32, z: i32, w: i32, d: i32) -> bool {
        if self.nx == 0 {
            return false;
        }
        let i = (x - self.ox).div_euclid(self.pitch);
        let j = (z - self.oz).div_euclid(self.pitch);
        if i < 0 || j < 0 || i >= self.nx || j >= self.nz {
            return false;
        }
        within(&self.rect(i, j, 1, 1), x, z, w, d)
    }
}

/// The gap between two rects, metres: across the strip where they face each other, 0 where they touch or overlap,
/// None where they do not face each other (corner to corner).
#[must_use]
pub fn facing_gap(a: &Rect, b: &Rect) -> Option<i32> {
    let gx = (b[0] - a[2]).max(a[0] - b[2]);
    let gz = (b[1] - a[3]).max(a[1] - b[3]);
    match (gx > 0, gz > 0) {
        (true, true) => None,
        (true, false) => Some(gx),
        (false, true) => Some(gz),
        (false, false) => Some(0),
    }
}

/// Whether the box from (x, z), `w` x `d` metres, lies inside rect `r`.
#[must_use]
pub fn within(r: &Rect, x: i32, z: i32, w: i32, d: i32) -> bool {
    x >= r[0] && z >= r[1] && x + w <= r[2] && z + d <= r[3]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lot_is_its_pitch_less_the_strip_and_two_lots_hold_their_strip() {
        // Arrange: the rule's 24 m lots with 2 m strips on a 192 m map
        let l = Lots::new(192, 24, 2, 5);
        // Act
        let one = l.rect(0, 0, 1, 1);
        let two = l.rect(0, 0, 2, 1);
        // Assert: 22 m inside, 46 m for two side by side; spans by length
        assert_eq!(one[2] - one[0], 22);
        assert_eq!(two[2] - two[0], 46);
        assert_eq!((l.span(22), l.span(23), l.span(46), l.span(47)), (Some(1), Some(2), Some(2), None));
        assert_eq!(l.nx, 7);
    }

    #[test]
    fn a_taken_lot_is_no_longer_free_and_its_neighbours_are() {
        // Arrange
        let mut l = Lots::new(192, 24, 2, 5);
        // Act
        l.take(1, 1, 2, 2);
        // Assert
        assert!(!l.free(1, 1, 1, 1) && !l.free(2, 2, 1, 1) && !l.free(0, 0, 2, 2));
        assert!(l.free(3, 1, 1, 1) && l.free(0, 0, 1, 1));
        assert_eq!(l.taken.len(), 1);
    }

    #[test]
    fn the_rules_strip_of_five_metres_leaves_lots_of_nineteen_and_forty_three() {
        // Arrange: phase 8's 5 m strips on the 24 m pitch
        let l = Lots::new(192, 24, 5, 5);
        // Act
        let (one, four) = (l.rect(0, 0, 1, 1), l.rect(2, 0, 2, 2));
        let next = l.rect(1, 0, 1, 1);
        // Assert: 19 and 43 m inside, 5 m of strip between two neighbours
        assert_eq!((one[2] - one[0], four[2] - four[0]), (19, 43));
        assert_eq!(facing_gap(&one, &next), Some(5));
        assert_eq!(facing_gap(&one, &l.rect(1, 1, 1, 1)), None, "corner to corner");
    }

    #[test]
    fn a_shifted_grid_keeps_its_lots_on_the_map_and_its_pitch() {
        // Arrange, act: the grid moved 12 m east and 20 m north on a 192 m map
        let l = Lots::shifted(192, 24, 5, 5, 12, 20);
        // Assert: every lot inside the edge, the pitch kept
        let last = l.rect(l.nx - 1, l.nz - 1, 1, 1);
        assert!(l.ox >= 5 && l.oz >= 5 && last[2] <= 187 && last[3] <= 187, "{:?} {:?}", (l.ox, l.oz), last);
        assert_eq!(l.rect(1, 0, 1, 1)[0] - l.rect(0, 0, 1, 1)[0], 24);
        assert_eq!(l.used.len(), (l.nx * l.nz) as usize);
    }

    #[test]
    fn a_closed_lot_takes_no_block() {
        // Arrange
        let mut l = Lots::new(192, 24, 5, 5);
        // Act: every lot west of x = 60 closed
        let k = l.close(|r| r[0] >= 60);
        // Assert: those lots are neither free nor taken
        assert!(k > 0 && !l.free(0, 0, 1, 1) && l.closed[0]);
        assert!(l.free(l.nx - 1, 0, 1, 1));
        assert!(l.taken.is_empty());
    }

    #[test]
    fn a_cut_lot_is_taken_alone_by_its_shorter_interior() {
        // Arrange: every lot closed, then the first one cut to its east part
        let mut l = Lots::new(192, 24, 5, 5);
        l.close(|_| false);
        let r = l.rect(0, 0, 1, 1);
        // Act
        let k = l.shorten(|q| (q == &r).then_some([r[0] + 6, r[1], r[2], r[3]]));
        // Assert: open alone, never in a square of four, and taken by its cut interior
        assert_eq!(k, 1);
        assert!(l.free(0, 0, 1, 1));
        l.used[1] = false;
        l.used[l.nx as usize] = false;
        l.used[l.nx as usize + 1] = false;
        assert!(!l.free(0, 0, 2, 2), "a cut lot in a square of four");
        assert_eq!(l.take(0, 0, 1, 1), [r[0] + 6, r[1], r[2], r[3]]);
    }
}
