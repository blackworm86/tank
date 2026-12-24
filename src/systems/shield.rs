//! The Rats' pulse shield for the tank (design/ratti-nuove-unita.md §3, «Scudo a impulsi»): worked with its key, a dome
//! stands over the tank for `shield_s` (10 s), `shield_r_m` (15 m) round it, and moves with it; then it waits its
//! `cooldown_s` (2 minutes). What is fired from outside stops on its skin (a rifle's round, a vehicle's gun, a rocket, a
//! mortar's bomb, a bottle, a blast's splash and a flame); a man who walks in fights as ever, and from inside one fires
//! out. A round already inside when the dome moves stays inside: a round is stopped only on the step it crosses the
//! skin inward ([`Dome::entry`]). The fight holds the dome ([`crate::systems::combat::Battle::dome`]) and the points
//! where rounds stopped (`dome_stops`), which the drawing flashes.

use bevy::prelude::*;

/// The dome: its middle on the ground under the tank, and its radius, metres. Below its middle's height it is a
/// cylinder, so a man a little down a slope beside the tank is under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dome {
    /// See the type.
    pub at: Vec3,
    /// See the type.
    pub r: f32,
}

impl Dome {
    /// How far `p` is from the middle, the height below the middle not counted.
    fn reach(&self, p: Vec3) -> f32 {
        let d = p - self.at;
        Vec3::new(d.x, d.y.max(0.0), d.z).length()
    }

    /// Whether `p` is under the dome.
    pub fn inside(&self, p: Vec3) -> bool {
        self.reach(p) < self.r
    }

    /// Where a round going from `a` to `b` meets the skin on its way in: `None` unless `a` is outside and `b` inside
    /// (fired from inside, or already inside, it is not stopped).
    pub fn entry(&self, a: Vec3, b: Vec3) -> Option<Vec3> {
        if self.inside(a) || !self.inside(b) {
            return None;
        }
        // the skin between the two, halved till a few centimetres
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for _ in 0..16 {
            let mid = (lo + hi) * 0.5;
            if self.inside(a.lerp(b, mid)) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Some(a.lerp(b, hi))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skin_is_found_between_a_point_outside_and_one_inside() {
        let d = Dome { at: Vec3::ZERO, r: 10.0 };
        let p = d.entry(Vec3::new(30.0, 1.0, 0.0), Vec3::new(0.0, 1.0, 0.0)).unwrap();
        assert!((p.length() - 10.0).abs() < 0.05, "{p}");
        assert_eq!(d.entry(Vec3::new(30.0, 1.0, 0.0), Vec3::new(20.0, 1.0, 0.0)), None, "outside to outside");
    }
}
