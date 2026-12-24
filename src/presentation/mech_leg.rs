//! The redrawn mech's leg, solved (design/ratti-nuove-unita.md §1.1, the director 2026-12-24: «il rigging e
//! l'animazione devono essere ... adattabili al terreno irregolare del gioco»): three segments in the leg's plane, the
//! thigh, the shin and the metatarsus, and the foot on its ankle.
//!
//! The leg has one turn more than its ankle's place asks. It is spent on `delta`: how far the metatarsus leaves its
//! rest line on the thigh (0: the two stay as the sheet draws them, a pantograph). With `delta` given, the thigh and
//! the metatarsus are one bone, and the leg solves in closed form as two bones ([`Leg3::solve`]).
//!
//! The limits are inside the solution, not laid on it afterwards: [`Leg3::pose`] takes the `delta` nearest the wanted
//! one for which every joint is inside its range; where none is, [`Leg3::place`] moves the ankle's place to the
//! nearest the leg reaches. The ranges are measured on the model with the joints moved together
//! (tools/asset-pipeline/modelli/mano_src/ratti_mech_nuovo.py `JOINTS`, the HULL's `walker.joints_deg`): nothing
//! enters anything inside them.
//!
//! Angles in degrees. The plane's axes are the model's side view: forward and up; `alpha` is the ankle's way from the
//! hip, forward of straight down. The joints' signs are the model's turns about a node's own x: hip + swings the thigh
//! back, knee + folds, hock - folds, ankle + puts the toes down.

/// The joints' free ranges, degrees from rest ([`Leg3`]'s module docs give the signs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LegLimits {
    /// The thigh on the hip, in the leg's plane.
    pub hip: [f32; 2],
    /// The shin on the thigh.
    pub knee: [f32; 2],
    /// The metatarsus on the shin.
    pub hock: [f32; 2],
    /// The foot on the metatarsus.
    pub ankle: [f32; 2],
    /// Hock + ankle never under this: the front toe would meet the shin or the thigh.
    pub hock_ankle_min: f32,
    /// Hip + knee never over this: the leg thrown up behind would bring the metatarsus to the gun pod.
    pub hip_knee_max: f32,
    /// How far the metatarsus may leave its rest line on the thigh.
    pub delta: [f32; 2],
}

/// One pose of the leg in its plane: the `delta` taken and the four joints' turns from rest, degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Planar {
    /// The metatarsus off its rest line on the thigh.
    pub delta: f32,
    /// The thigh on the hip.
    pub hip: f32,
    /// The shin on the thigh.
    pub knee: f32,
    /// The metatarsus on the shin.
    pub hock: f32,
    /// The foot on the metatarsus.
    pub ankle: f32,
}

/// The leg as the model builds it: its three lengths (metres), their directions at rest (degrees, the angle of
/// forward-and-up measured as `atan2(up, back)`, the model's side view) and the joints' ranges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg3 {
    /// Thigh, shin, metatarsus, metres.
    pub len: [f32; 3],
    /// Their rest directions, degrees.
    pub rest: [f32; 3],
    /// The joints' ranges.
    pub limits: LegLimits,
}

/// An angle brought into -180..180 degrees.
pub fn wrap_deg(d: f32) -> f32 {
    (d + 180.0).rem_euclid(360.0) - 180.0
}

impl Leg3 {
    /// The leg from the model's joints at rest in its side view (back, up; metres): hip, knee, hock, ankle.
    pub fn from_joints(hip: [f32; 2], knee: [f32; 2], hock: [f32; 2], ankle: [f32; 2], limits: LegLimits) -> Self {
        let seg = |a: [f32; 2], b: [f32; 2]| (((b[0] - a[0]).hypot(b[1] - a[1])), (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees());
        let (t, s, m) = (seg(hip, knee), seg(knee, hock), seg(hock, ankle));
        Self { len: [t.0, s.0, m.0], rest: [t.1, s.1, m.1], limits }
    }

    /// The ankle `length` metres from the hip, `alpha` degrees forward of straight down, the metatarsus `delta`
    /// degrees off its rest line on the thigh: the hip's, the knee's and the hock's turns from rest; `None` out of
    /// reach.
    pub fn solve(&self, alpha: f32, length: f32, delta: f32) -> Option<[f32; 3]> {
        let [l1, l2, l3] = self.len;
        let [t0, s0, m0] = self.rest;
        // the thigh and the metatarsus as one bone
        let eps = (wrap_deg(m0 - t0) + delta).to_radians();
        let (cx, cy) = (l1 + l3 * eps.cos(), l3 * eps.sin());
        let (lc, phic) = (cx.hypot(cy), cy.atan2(cx));
        let cg = (length * length - lc * lc - l2 * l2) / (2.0 * lc * l2);
        if !(-1.0..=1.0).contains(&cg) {
            return None;
        }
        let g = cg.acos(); // the shin's turn from that bone
        let at = (-90.0 - alpha).to_radians() - phic - (l2 * g.sin()).atan2(lc + l2 * g.cos());
        let a_t = at.to_degrees();
        let a_s = a_t + phic.to_degrees() + g.to_degrees();
        let a_m = a_t + eps.to_degrees();
        Some([wrap_deg(a_t - t0), wrap_deg((a_s - a_t) - (s0 - t0)), wrap_deg((a_m - a_s) - (m0 - s0))])
    }

    /// Whether the three joints, and the ankle that keeps the foot pitched `pitch` degrees (0 level, + toes down), are
    /// all inside their ranges.
    pub fn inside(&self, [hip, knee, hock]: [f32; 3], pitch: f32) -> bool {
        let l = &self.limits;
        let ankle = pitch - (hip + knee + hock);
        let within = |v: f32, r: [f32; 2]| r[0] <= v && v <= r[1];
        within(hip, l.hip)
            && within(knee, l.knee)
            && within(hock, l.hock)
            && within(ankle, l.ankle)
            && hock + ankle >= l.hock_ankle_min
            && hip + knee <= l.hip_knee_max
    }

    /// The pose that puts the ankle there with the foot pitched `pitch`: `delta` the nearest to the wanted one, looked
    /// for every `step` degrees, that keeps every joint in range. `None` where no `delta` does.
    pub fn pose(&self, alpha: f32, length: f32, delta: f32, pitch: f32, step: f32) -> Option<Planar> {
        let [lo, hi] = self.limits.delta;
        let n = ((hi - lo) / step) as i32 + 1;
        for i in 0..=n {
            for sg in [1.0, -1.0] {
                if i == 0 && sg < 0.0 {
                    continue;
                }
                let d = delta + sg * i as f32 * step;
                if d < lo || d > hi {
                    continue;
                }
                if let Some(j) = self.solve(alpha, length, d).filter(|j| self.inside(*j, pitch)) {
                    return Some(Planar { delta: d, hip: j[0], knee: j[1], hock: j[2], ankle: pitch - (j[0] + j[1] + j[2]) });
                }
            }
        }
        None
    }

    /// As [`Leg3::pose`], the ankle's place moved to the nearest the leg reaches when it does not reach the one asked:
    /// looked for on rings round it, 2.5 cm apart, sixteen ways round each, the way towards the point two metres under
    /// the hip first. The way and the distance taken, and the pose.
    pub fn place(&self, alpha: f32, length: f32, delta: f32, pitch: f32) -> Option<(f32, f32, Planar)> {
        if let Some(p) = self.pose(alpha, length, delta, pitch, 1.0) {
            return Some((alpha, length, p));
        }
        let (y0, z0) = (-length * alpha.to_radians().sin(), -length * alpha.to_radians().cos());
        let home = (-2.0 - z0).atan2(-y0);
        for k in 1..=160 {
            let r = 0.025 * k as f32;
            for i in 0..16 {
                let t = home + ((i + 1) / 2) as f32 * (std::f32::consts::PI / 8.0) * if i % 2 == 1 { 1.0 } else { -1.0 };
                let (y, z) = (y0 + r * t.cos(), z0 + r * t.sin());
                let ln = y.hypot(z);
                if ln < 0.5 {
                    continue;
                }
                let a = (-y).atan2(-z).to_degrees();
                if let Some(p) = self.pose(a, ln, delta, pitch, 2.0) {
                    return Some((a, ln, p));
                }
            }
        }
        None
    }

    /// Forward: where the ankle is from the hip (back, up; metres) under the three turns.
    pub fn ankle_at(&self, hip: f32, knee: f32, hock: f32) -> [f32; 2] {
        let [t0, s0, m0] = self.rest;
        let a_t = t0 + hip;
        let a_s = a_t + (s0 - t0) + knee;
        let a_m = a_s + (m0 - s0) + hock;
        let mut p = [0.0, 0.0];
        for (l, a) in self.len.iter().zip([a_t, a_s, a_m]) {
            p[0] += l * a.to_radians().cos();
            p[1] += l * a.to_radians().sin();
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The redrawn mech's leg as measured on its model (ratti_mech_nuovo.py: the joints' places and `JOINTS`).
    fn mech() -> Leg3 {
        Leg3 {
            len: [0.980, 1.644, 1.040],
            rest: [-140.8, -25.3, -139.0],
            limits: LegLimits {
                hip: [-42.0, 55.0],
                knee: [-37.0, 43.0],
                hock: [-31.0, 58.0],
                ankle: [-49.0, 18.0],
                hock_ankle_min: -46.0,
                hip_knee_max: 76.0,
                delta: [-40.0, 60.0],
            },
        }
    }

    fn close(a: f32, b: f32, tol: f32) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn the_ankle_at_its_rest_place_leaves_every_joint_at_rest() {
        // Arrange: the rest ankle is 2.004 m from the hip, 1.7 degrees forward of straight down
        let leg = mech();
        // Act
        let j = leg.solve(1.7, 2.004, 0.0).expect("the rest place is in reach");
        // Assert
        assert!(j.iter().all(|v| v.abs() < 0.1), "{j:?}");
    }

    #[test]
    fn the_solved_turns_put_the_ankle_where_it_was_asked() {
        let leg = mech();
        for (alpha, length, delta) in [(25.0f32, 2.2f32, 20.0f32), (-30.0, 1.6, -10.0), (0.0, 1.2, 0.0), (10.0, 2.8, 10.0)] {
            // Act
            let [hip, knee, hock] = leg.solve(alpha, length, delta).expect("in reach");
            let [back, up] = leg.ankle_at(hip, knee, hock);
            // Assert: forward is the negative of back
            assert!(close(back, -length * alpha.to_radians().sin(), 2e-3) && close(up, -length * alpha.to_radians().cos(), 2e-3), "{alpha} {length} {delta}: {back} {up}");
        }
    }

    #[test]
    fn the_solution_matches_the_reference_the_walk_was_drawn_with() {
        // Arrange: the values of the pipeline's reference (gamba3.py) for the same leg
        let leg = mech();
        let cases = [((25.0, 2.2, 20.0), [-31.345, 1.724, 18.276]), ((-30.0, 1.6, -10.0), [32.431, 9.648, -19.648]), ((0.0, 1.2, 0.0), [-4.601, 28.981, -28.981])];
        for ((alpha, length, delta), want) in cases {
            // Act
            let got = leg.solve(alpha, length, delta).expect("in reach");
            // Assert
            assert!(got.iter().zip(want).all(|(g, w)| close(*g, w, 0.02)), "{got:?} for {want:?}");
        }
    }

    #[test]
    fn a_place_past_the_reach_has_no_solution() {
        let leg = mech();
        assert_eq!(leg.solve(0.0, 3.8, 0.0), None);
        assert_eq!(leg.solve(0.0, 0.2, 0.0), None);
    }

    #[test]
    fn a_pose_keeps_the_wanted_delta_where_the_joints_allow_it() {
        let leg = mech();
        let p = leg.pose(0.0, 2.0, 0.0, 0.0, 1.0).expect("standing is in range");
        assert_eq!(p.delta, 0.0);
        assert!(close(p.hip, 1.595, 0.02) && close(p.ankle, -1.595, 0.02), "{p:?}");
    }

    #[test]
    fn a_pose_opens_the_hock_to_reach_forward_and_stays_in_range() {
        // Arrange: the leg at its rest length, 24 degrees forward: with the metatarsus on the thigh's line the level
        // foot asks the ankle for more than it has
        let leg = mech();
        // Act
        let p = leg.pose(24.0, 2.0, 0.0, 0.0, 1.0).expect("a delta reaches it");
        // Assert
        assert!(close(p.delta, 10.0, 0.01), "{p:?}");
        assert!(leg.inside([p.hip, p.knee, p.hock], 0.0), "{p:?}");
    }

    #[test]
    fn no_delta_reaches_a_level_foot_thirty_five_degrees_forward_at_two_metres() {
        let leg = mech();
        assert_eq!(leg.pose(35.0, 2.0, 0.0, 0.0, 1.0), None);
    }

    #[test]
    fn every_pose_found_over_the_legs_space_is_inside_every_limit() {
        let leg = mech();
        let mut found = 0;
        for a in (-60..=60).step_by(5) {
            for l in (10..=32).map(|k| k as f32 * 0.1) {
                for pitch in [-8.0, 0.0, 15.0, 30.0] {
                    if let Some(p) = leg.pose(a as f32, l, 0.0, pitch, 1.0) {
                        found += 1;
                        let lim = &leg.limits;
                        assert!(leg.inside([p.hip, p.knee, p.hock], pitch), "{a} {l} {pitch}: {p:?}");
                        assert!(p.hock + p.ankle >= lim.hock_ankle_min && p.hip + p.knee <= lim.hip_knee_max);
                        assert!(p.delta >= lim.delta[0] && p.delta <= lim.delta[1]);
                    }
                }
            }
        }
        assert!(found > 500, "only {found} poses found");
    }

    #[test]
    fn a_place_out_of_reach_is_moved_to_the_nearest_the_leg_reaches() {
        let leg = mech();
        for (alpha, length) in [(50.0f32, 3.4f32), (-50.0, 1.0), (0.0, 0.7), (40.0, 2.0)] {
            // Act
            let (a, l, p) = leg.place(alpha, length, 0.0, 0.0).expect("somewhere in reach");
            // Assert: inside the limits, and not far from what was asked
            assert!(leg.inside([p.hip, p.knee, p.hock], 0.0), "{p:?}");
            let (y0, z0) = (-length * alpha.to_radians().sin(), -length * alpha.to_radians().cos());
            let (y1, z1) = (-l * a.to_radians().sin(), -l * a.to_radians().cos());
            assert!((y1 - y0).hypot(z1 - z0) < 0.75, "{alpha} {length} moved to {a} {l}");
        }
    }

    #[test]
    fn a_place_in_reach_is_left_where_it_is() {
        let leg = mech();
        let (a, l, p) = leg.place(0.0, 2.0, 0.0, 0.0).expect("in reach");
        assert_eq!((a, l, p.delta), (0.0, 2.0, 0.0));
    }

    #[test]
    fn the_leg_read_from_the_models_joints_has_its_measured_lengths() {
        // Arrange: the model's joints, side view (back, up), metres
        let leg = Leg3::from_joints([-0.0034, 2.3549], [-0.7628, 1.7355], [0.7235, 1.0341], [-0.0614, 0.3515], mech().limits);
        // Assert
        assert!(close(leg.len[0], 0.980, 2e-3) && close(leg.len[1], 1.6435, 2e-3) && close(leg.len[2], 1.0403, 2e-3), "{:?}", leg.len);
        assert!(close(leg.rest[0], -140.8, 0.1) && close(leg.rest[1], -25.3, 0.1) && close(leg.rest[2], -139.0, 0.1), "{:?}", leg.rest);
    }
}
