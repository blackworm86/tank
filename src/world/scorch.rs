//! Scorched ground (architecture rule A4, js/world.js `world.scorch`): a byte a metre of the map, how burnt the ground is
//! there. Every blast that digs adds to the cells round it (js/world.js blastVoxels); the voxels' shader darkens the
//! ground under it and blackens the walls standing on it, more near their foot (js/ground.js, js/structs.js soot).

use bevy::prelude::*;

/// How burnt each metre of the map is, 0 clean to 255, row by row (z), and the rows changed since the shader last had
/// them.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Scorch {
    /// Cells a side (x, z).
    pub size: UVec2,
    /// One byte a cell, `x + size.x * z`.
    pub cells: Vec<u8>,
    /// The first and last row changed and not yet sent, if any.
    pub dirty: Option<(u32, u32)>,
}

impl Scorch {
    /// A clean map `w` × `d` metres (cells).
    pub fn new(w: u32, d: u32) -> Self {
        Self { size: UVec2::new(w, d), cells: vec![0; (w * d) as usize], dirty: None }
    }

    /// A blast of radius `r` metres at `at` (x, z, metres) burns the ground round it: each cell whose centre is within
    /// r + 1.2 m gains 90 × (1 - d / (r + 1.2)) + 20, rounded, up to 255 (js/world.js blastVoxels).
    ///
    /// ```
    /// use rustline::world::scorch::Scorch;
    /// let mut s = Scorch::new(16, 16);
    /// s.burn(bevy::math::Vec2::new(8.0, 8.0), 2.0);
    /// assert!(s.at(8, 8) > 80 && s.at(0, 0) == 0 && s.dirty.is_some());
    /// ```
    pub fn burn(&mut self, at: Vec2, r: f32) {
        let reach = r + 1.2;
        let (w, d) = (self.size.x as i32, self.size.y as i32);
        let (x0, x1) = ((at.x - reach).floor() as i32, (at.x + reach).floor() as i32);
        let (z0, z1) = ((at.y - reach).floor() as i32, (at.y + reach).floor() as i32);
        let mut rows: Option<(u32, u32)> = None;
        for z in z0.max(0)..=z1.min(d - 1) {
            for x in x0.max(0)..=x1.min(w - 1) {
                let dist = Vec2::new(x as f32 + 0.5 - at.x, z as f32 + 0.5 - at.y).length();
                if dist > reach {
                    continue;
                }
                let add = (90.0 * (1.0 - dist / reach) + 20.0).round() as u32;
                let c = &mut self.cells[(x + w * z) as usize];
                *c = (*c as u32 + add).min(255) as u8;
                let z = z as u32;
                rows = Some(rows.map_or((z, z), |(a, b)| (a.min(z), b.max(z))));
            }
        }
        if let Some((a, b)) = rows {
            self.dirty = Some(self.dirty.map_or((a, b), |(da, db)| (da.min(a), db.max(b))));
        }
    }

    /// How burnt the cell (x, z) is; 0 outside the map.
    pub fn at(&self, x: u32, z: u32) -> u8 {
        if x < self.size.x && z < self.size.y { self.cells[(x + self.size.x * z) as usize] } else { 0 }
    }

    /// The rows changed since the last call, as the first row and their bytes, and none changed from then on.
    pub fn take_rows(&mut self) -> Option<(u32, Vec<u8>)> {
        let (a, b) = self.dirty.take()?;
        let w = self.size.x as usize;
        Some((a, self.cells[a as usize * w..(b as usize + 1) * w].to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blast_burns_most_at_its_centre_and_nothing_past_its_reach() {
        let mut s = Scorch::new(32, 32);
        s.burn(Vec2::new(16.0, 16.0), 3.0);
        // the cell whose centre is 0.71 m away: 90 × (1 - 0.71 / 4.2) + 20
        assert_eq!(s.at(16, 16), (90.0 * (1.0 - 0.5f32.hypot(0.5) / 4.2) + 20.0).round() as u8);
        assert!(s.at(16, 16) > s.at(18, 16) && s.at(18, 16) > 0);
        assert_eq!(s.at(21, 16), 0, "4.5 m off is past 3 + 1.2 m");
        assert_eq!(s.dirty, Some((12, 19)));
    }

    #[test]
    fn blasts_add_up_to_black_and_no_further() {
        let mut s = Scorch::new(8, 8);
        for _ in 0..5 {
            s.burn(Vec2::new(4.0, 4.0), 2.0);
        }
        assert_eq!(s.at(4, 4), 255);
    }

    #[test]
    fn a_blast_off_the_edge_burns_only_what_is_on_the_map() {
        let mut s = Scorch::new(8, 8);
        s.burn(Vec2::new(0.2, 7.8), 2.0);
        assert!(s.at(0, 7) > 0);
        let (first, rows) = s.take_rows().expect("rows changed");
        // row 4 has its centre 3.3 m off, past 2 + 1.2 m: rows 5 to 7
        assert_eq!((first, rows.len()), (5, 3 * 8));
        assert!(s.take_rows().is_none(), "sent once");
    }
}
