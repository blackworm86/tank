//! The campaign's dice: one seeded generator for everything the campaign rolls (the JS's `rng()`, mulberry32).
//!
//! The campaign keeps its dice in the save, so a run picked up again rolls on as it would have.

use serde::{Deserialize, Serialize};

/// A seeded generator of numbers in [0, 1) (mulberry32, as js/core.js `rng`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dice {
    /// The generator's state.
    pub state: u32,
}

impl Dice {
    /// Dice seeded with `seed`.
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    /// The next number in [0, 1).
    ///
    /// ```
    /// use rustline::campaign::dice::Dice;
    /// let mut d = Dice::new(7);
    /// let x = d.next();
    /// assert!((0.0..1.0).contains(&x));
    /// assert_ne!(x, d.next());
    /// ```
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    /// A whole number in `0..n` (`Math.floor(rng() * n)`); 0 when `n` is 0.
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n.saturating_sub(1))
    }

    /// One of `items` at random, or `None` for none.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() { None } else { Some(&items[self.below(items.len())]) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_rolls_the_same_numbers() {
        let (mut a, mut b) = (Dice::new(1955), Dice::new(1955));
        for _ in 0..50 {
            assert_eq!(a.next(), b.next());
        }
    }

    #[test]
    fn below_stays_in_range_and_covers_it() {
        let mut d = Dice::new(3);
        let mut seen = [false; 5];
        for _ in 0..500 {
            let k = d.below(5);
            assert!(k < 5);
            seen[k] = true;
        }
        assert!(seen.iter().all(|&s| s));
        assert_eq!(d.below(0), 0);
    }
}
