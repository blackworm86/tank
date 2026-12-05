//! How the Horde's vehicles drive (js/systems/unitstep.js @35266ce `driveAlong`, `vehCanGo`, `vehFits`, `hullFree`,
//! `vehLine`, `vehUnwedge`, `tiltVehicle`): a driver steers its nose toward the farthest point of its path, up to
//! `veh_lookahead` ahead, that its whole hull reaches in a straight line; it moves only along its nose, gaining and
//! losing speed by `veh_accel`, slower into a turn and to a stop at the end. Tracks pivot on the spot, wheels turn only
//! as they roll. Blocked, it slides along the obstacle; still blocked, it backs up and asks for another way. It gives
//! way to the vehicle ahead (`veh_gap`).
//!
//! The JS tells a wall from the ground by its voxel; the port's ground (`VoxelMap::ground_at`) already stands on the
//! walls, so a wall is a step taller than `tank_step_max` as for the command tank. Trees do not stop a raider's hull
//! yet (js/trees.js `treeBlocks`): the port's trees stop nothing.

use bevy::prelude::*;

use crate::systems::tank::{Ground, ang_diff, turn_toward};

/// The rules of the drive (`[vehicles]`, `[tactics]`, `[tank]`, `[soldiers]` in data/).
#[derive(Clone, Debug, PartialEq)]
pub struct DriveRules {
    /// `veh_lookahead`, metres.
    pub lookahead: f32,
    /// `veh_accel`, m/s².
    pub accel: f32,
    /// `veh_wheel_turn`: a wheeled hull's turn at a standstill, share of its full rate.
    pub wheel_turn: f32,
    /// `veh_gap`, metres.
    pub gap: f32,
    /// `veh_yield_max`, seconds.
    pub yield_max: f32,
    /// `veh_exact_time`, seconds.
    pub exact_time: f32,
    /// `veh_unwedge`, metres.
    pub unwedge: f32,
    /// `veh_pivot_wait`, seconds.
    pub pivot_wait: f32,
    /// `unstick_time`, seconds.
    pub unstick: f32,
    /// `tank_step_max`, metres.
    pub step_max: f32,
    /// `water_deep`, metres.
    pub deep: f32,
    /// `ford_depth`: water from this deep slows a hull to 0.55 (`shallow`).
    pub shallow: f32,
}

/// One hull as the others see it: where, how wide, whether it is under way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Other {
    /// Its id (the lower has the way); the command tank is 0.
    pub id: u32,
    /// Where, metres.
    pub pos: Vec2,
    /// Its radius, metres.
    pub rad: f32,
    /// Driving (`moving && |vs| > 0.2`, the tank `|speed| > 0.3`).
    pub going: bool,
    /// Under way somewhere (a path left): `vehUnderway`.
    pub underway: bool,
    /// The command tank (it never yields).
    pub tank: bool,
}

/// The driving state of a hull.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    /// Its id (see [`Other::id`]).
    pub id: u32,
    /// Where, metres, and heading (radians, 0 toward +z).
    pub pos: Vec2,
    /// See `pos`.
    pub heading: f32,
    /// Its radius, metres.
    pub rad: f32,
    /// Speed along the nose, m/s (negative backing).
    pub vs: f32,
    /// The way and the next point on it.
    pub path: Vec<Vec2>,
    /// See `path`.
    pub pi: usize,
    /// Moving this step.
    pub moving: bool,
    /// Seconds backing out of a jam (`backT`), following the new way cell by cell (`exactT`), pivoting against a wall
    /// (`pivotT`), blocked (`blockT`), without headway (`stuckT`), waiting for another hull (`yieldT`).
    pub back_t: f32,
    /// See `back_t`.
    pub exact_t: f32,
    /// See `back_t`.
    pub pivot_t: f32,
    /// See `back_t`.
    pub block_t: f32,
    /// See `back_t`.
    pub stuck_t: f32,
    /// See `back_t`.
    pub yield_t: f32,
    /// The last point steered at and how far it was (`lastWp`, `lastD`).
    pub last: Option<(usize, f32)>,
    /// Corners where the hull could not turn (`avoidPts`): the new way keeps off them.
    pub avoid: Vec<Vec2>,
}

/// What the drive asks of the world after a step.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Ask {
    /// Nothing.
    #[default]
    None,
    /// A new way to its goal (after backing out, or no headway).
    Repath,
    /// A new way to a point near its goal (`unstick_time` without headway).
    RepathNear,
    /// Here will do: stop.
    Stop,
}

fn sample(g: &impl Ground, p: Vec2) -> Option<(f32, f32)> {
    g.sample(p.x, p.y)
}

/// `vehCanGo`: the centre may go from `from` to `to`: on the map, no deep water, no step taller than `step_max`.
pub fn can_go(g: &impl Ground, r: &DriveRules, from: Vec2, to: Vec2) -> bool {
    let (Some((h1, w)), Some((h0, _))) = (sample(g, to), sample(g, from)) else { return false };
    // and the columns themselves (Ground::top): a thin wall is no ramp
    let column = match (g.top(to.x, to.y), g.top(from.x, from.y)) {
        (Some(t1), Some(t0)) => (t1 - t0).abs() <= r.step_max,
        _ => true,
    };
    w < r.deep && (h1 - h0).abs() <= r.step_max && column
}

/// `vehFits`: the whole hull at `at` turned to `hd`: the centre may go there and its four corners stand on the map, out
/// of deep water and within `step_max + 0.5` of the centre.
pub fn fits(g: &impl Ground, r: &DriveRules, from: Vec2, at: Vec2, hd: f32, rad: f32) -> bool {
    if !can_go(g, r, from, at) {
        return false;
    }
    let Some((h0, _)) = sample(g, at) else { return false };
    let (s, c) = hd.sin_cos();
    let (l, w) = (rad * 0.85, rad * 0.5);
    [(-w, l), (w, l), (-w, -l), (w, -l)].iter().all(|&(lx, lz)| {
        let p = Vec2::new(at.x + c * lx + s * lz, at.y - s * lx + c * lz);
        sample(g, p).is_some_and(|(h, wt)| wt < r.deep && (h - h0).abs() <= r.step_max + 0.5)
    })
}

/// `hullFree`: moving the hull at `from` (radius `rad`, id `id`) to `to` would not push it further into another's.
pub fn hull_free(id: u32, from: Vec2, rad: f32, to: Vec2, others: &[Other]) -> bool {
    blocker(id, from, rad, to, others).is_none()
}

/// `hullBlocker`: the hull that keeps it from `to`.
pub fn blocker(id: u32, from: Vec2, rad: f32, to: Vec2, others: &[Other]) -> Option<Other> {
    others
        .iter()
        .find(|o| {
            let rr = rad + o.rad + 0.05;
            let dn = o.pos.distance_squared(to);
            o.id != id && dn < rr * rr && dn < o.pos.distance_squared(from)
        })
        .copied()
}

/// `vehLine`: the hull drives straight from `from` to `to`.
pub fn line(g: &impl Ground, r: &DriveRules, from: Vec2, to: Vec2, rad: f32) -> bool {
    let d = to - from;
    let n = (d.length() / 0.7).ceil().max(1.0) as usize;
    let hd = d.x.atan2(d.y);
    let mut prev = from;
    for k in 1..=n {
        let p = from + d * (k as f32 / n as f32);
        if !fits(g, r, prev, p, hd, rad) {
            return false;
        }
        prev = p;
    }
    true
}

/// `vehUnwedge`: a hull that does not fit where it stands eases to the nearest pose within `veh_unwedge` where it does,
/// its own heading first, then turned toward its next point.
pub fn unwedge(g: &impl Ground, r: &DriveRules, d: &mut Drive, others: &[Other]) -> bool {
    if fits(g, r, d.pos, d.pos, d.heading, d.rad) {
        return false;
    }
    let mut hs = vec![d.heading];
    if let Some(wp) = d.path.get(d.pi.min(d.path.len().saturating_sub(1))) {
        hs.push((wp.x - d.pos.x).atan2(wp.y - d.pos.y));
    }
    let mut rr = 0.3;
    while rr <= r.unwedge + 1e-6 {
        for &h in &hs {
            for k in 0..16 {
                let a = k as f32 / 16.0 * std::f32::consts::TAU;
                let p = d.pos + Vec2::new(a.sin(), a.cos()) * rr;
                if fits(g, r, p, p, h, d.rad) && hull_free(d.id, d.pos, d.rad, p, others) {
                    d.pos = p;
                    d.heading = h;
                    return true;
                }
            }
        }
        rr += 0.3;
    }
    false
}

/// What drives a hull this step: its top speed (`unitSpeed`), its full turn while moving (rad/s), and tracks or wheels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hull {
    /// Top speed, m/s.
    pub top: f32,
    /// Its full turn while driving, rad/s (`hullTurnMove`, else max(60, hull_turn x 1.4)).
    pub turn: f32,
    /// Tracks: it pivots on the spot and stops to turn.
    pub tracked: bool,
}

/// `driveAlong`: one step along its path. Returns what it asks of the world and the hull it made back off (`o.backT`).
pub fn drive_along(g: &impl Ground, r: &DriveRules, d: &mut Drive, hull: Hull, others: &[Other], dt: f32) -> (Ask, Option<u32>) {
    let last = d.path.len().saturating_sub(1);
    if d.path.is_empty() || d.pi > last {
        d.moving = false;
        d.vs = 0.0;
        return (Ask::None, None);
    }
    let la = r.lookahead + d.rad * 0.5;
    if d.back_t > 0.0 {
        // backing out of a jam, then a new way
        d.back_t -= dt;
        let v = 1.6;
        let n = d.pos - Vec2::new(d.heading.sin(), d.heading.cos()) * v * dt;
        if can_go(g, r, d.pos, n) {
            d.pos = n;
            d.vs = -v;
        } else {
            d.back_t = 0.0;
            unwedge(g, r, d, others);
        }
        d.moving = true;
        if d.back_t <= 0.0 {
            d.vs = 0.0;
            d.exact_t = r.exact_time;
            return (Ask::Repath, None);
        }
        return (Ask::None, None);
    }
    if d.exact_t > 0.0 {
        d.exact_t -= dt;
    }
    // a point it is already on is always passed; farther ones while it reaches the next in a straight line
    while d.pi < last && {
        let dp = d.path[d.pi].distance(d.pos);
        dp < 1.0 || (d.exact_t <= 0.0 && dp < la && line(g, r, d.pos, d.path[d.pi + 1], d.rad))
    } {
        d.pi += 1;
    }
    let wp = d.path[d.pi];
    let to = wp - d.pos;
    let dist = to.length();
    let shallow = sample(g, d.pos).is_some_and(|(_, w)| w >= r.shallow);
    let top = hull.top * if shallow { 0.55 } else { 1.0 };
    let want = to.x.atan2(to.y);
    let off = ang_diff(d.heading, want).abs();
    let sp0 = d.vs.abs();
    // there, or so near that turning round to reach the very point would only spin it
    if d.pi == last && (dist < (d.rad * 0.5).max(0.7) || (dist < d.rad + 1.2 && off > 1.2)) {
        stop(d);
        return (Ask::None, None);
    }
    let roll = if hull.tracked { 1.0 } else { (r.wheel_turn + sp0 / top.max(0.1) * (1.0 - r.wheel_turn) * 1.5).min(1.0) };
    // a turn that would swing a corner into a wall waits: it drives on straight a little first
    let mut turn_blocked = false;
    let nh = turn_toward(d.heading, want, hull.turn * roll * dt);
    if !fits(g, r, d.pos, d.pos, d.heading, d.rad) || fits(g, r, d.pos, d.pos, nh, d.rad) {
        d.heading = nh;
    } else {
        turn_blocked = off > 0.05;
    }
    let mut aim = top * (if hull.tracked { 0.0 } else { 0.35_f32 }).max(off.min(std::f32::consts::FRAC_PI_2).cos());
    if turn_blocked {
        aim = aim.max(top * 0.3);
        d.pivot_t += dt;
        if d.pivot_t > r.pivot_wait {
            d.pivot_t = 0.0;
            d.back_t = 0.9;
            d.avoid.push(wp);
            if d.avoid.len() > 8 {
                d.avoid.remove(0);
            }
        }
    } else {
        d.pivot_t = 0.0;
    }
    if d.pi == last {
        aim = aim.min(0.6 + dist * 0.9);
    }
    // give way: a hull just ahead stops it (the command tank, or a moving one with the lower id); one further slows it
    let (hs, hc) = d.heading.sin_cos();
    let mut yielded = false;
    for o in others.iter().filter(|o| o.id != d.id) {
        let ov = o.pos - d.pos;
        let od = ov.length();
        let rr = d.rad + o.rad + r.gap;
        let fw = ov.x * hs + ov.y * hc;
        let lat = (ov.x * hc - ov.y * hs).abs();
        if od > rr + 3.0 || fw <= 0.0 || lat > d.rad + o.rad || !o.going {
            continue;
        }
        if od < rr {
            if o.tank || o.id < d.id {
                aim = 0.0;
                yielded = true;
            }
        } else {
            aim = aim.min(top * (0.3 + (od - rr) / 3.0 * 0.7));
        }
    }
    let v = (sp0 + (aim - sp0).clamp(-r.accel * 2.0 * dt, r.accel * dt)).max(0.0);
    // the hull must fit where it goes (only the centre while it is still wedged); blocked, it slides along
    let strict = fits(g, r, d.pos, d.pos, d.heading, d.rad);
    let side = if ang_diff(d.heading, want) > 0.0 { 1.0 } else { -1.0 };
    let mut went = v < 1e-4;
    for (da, k) in [(0.0, 1.0), (0.6 * side, 0.6), (-0.6 * side, 0.6), (1.2 * side, 0.35), (-1.2 * side, 0.35)] {
        if went {
            break;
        }
        let a = d.heading + da;
        let n = d.pos + Vec2::new(a.sin(), a.cos()) * v * k * dt;
        let ok = if strict { fits(g, r, d.pos, n, d.heading, d.rad) } else { can_go(g, r, d.pos, n) };
        if ok && hull_free(d.id, d.pos, d.rad, n, others) {
            d.pos = n;
            went = true;
        }
    }
    let mut back_off = None;
    if went {
        d.vs = v;
        d.block_t = (d.block_t - dt).max(0.0);
    } else {
        d.vs = 0.0;
        // stopped by another hull on its way: the lower id has the way; only a parked hull is a wall to back from
        let ahead = d.pos + Vec2::new(hs, hc) * 0.6;
        let o = if fits(g, r, d.pos, ahead, d.heading, d.rad) { blocker(d.id, d.pos, d.rad, ahead, others) } else { None };
        if let Some(o) = o.filter(|o| o.underway) {
            yielded = true;
            d.block_t = 0.0;
            if !o.tank && o.id > d.id && !o.going {
                back_off = Some(o.id);
            }
        } else {
            d.block_t += dt;
            if d.block_t > 0.6 {
                d.block_t = 0.0;
                d.back_t = 0.9;
            }
        }
    }
    d.yield_t = if yielded { d.yield_t + dt } else { 0.0 };
    d.moving = true;
    // no headway for a while (not waiting for another): think again about the way
    let now = wp.distance(d.pos);
    let d0 = d.last.filter(|l| l.0 == d.pi).map_or(dist, |l| l.1);
    d.stuck_t = if !yielded && d0 - now < top * dt * 0.1 && (off < 0.5 || aim == 0.0) { d.stuck_t + dt } else { (d.stuck_t - dt * 2.0).max(0.0) };
    d.last = Some((d.pi, now));
    let goal = d.path[last];
    if d.yield_t > r.yield_max {
        d.yield_t = 0.0;
        if goal.distance(d.pos) < 6.0 {
            stop(d);
            return (Ask::Stop, back_off);
        }
        return (Ask::Repath, back_off);
    }
    if d.stuck_t > r.unstick {
        d.stuck_t = 0.0;
        if goal.distance(d.pos) < 5.0 {
            stop(d);
            return (Ask::Stop, back_off);
        }
        return (Ask::RepathNear, back_off);
    }
    (Ask::None, back_off)
}

fn stop(d: &mut Drive) {
    d.pi = d.path.len();
    d.vs = 0.0;
    d.moving = false;
    d.stuck_t = 0.0;
}

/// The height a hull rides at (js unitstep.js `surfaceY`, the drawn ground smoothed under it): the mean of the ground
/// at its centre and half its radius ahead, behind and to either side, each held within a metre of the centre's (a
/// wall's top beside it does not lift it); `None` off the map.
pub fn ride_height(g: &impl Ground, pos: Vec2, heading: f32, rad: f32) -> Option<f32> {
    let h0 = sample(g, pos)?.0;
    let (s, c) = heading.sin_cos();
    let k = rad * 0.5;
    let pts = [Vec2::new(s, c), Vec2::new(-s, -c), Vec2::new(c, -s), Vec2::new(-c, s)];
    let sum: f32 = pts.iter().map(|d| sample(g, pos + *d * k).map_or(h0, |x| x.0.clamp(h0 - 1.0, h0 + 1.0))).sum();
    Some((h0 + sum) / 5.0)
}

/// `tiltVehicle`: pitch and roll from the ground at the hull's four corners, eased.
pub fn tilt(g: &impl Ground, pos: Vec2, heading: f32, rad: f32, pitch: &mut f32, roll: &mut f32, dt: f32) {
    let (s, c) = heading.sin_cos();
    let (l, w) = (rad * 1.05, rad * 0.6);
    let h = |lx: f32, lz: f32| sample(g, Vec2::new(pos.x + c * lx + s * lz, pos.y - s * lx + c * lz)).map_or(0.0, |x| x.0);
    let f = (h(-w, l) + h(w, l)) / 2.0;
    let b = (h(-w, -l) + h(w, -l)) / 2.0;
    let lf = (h(w, l) + h(w, -l)) / 2.0;
    let rt = (h(-w, l) + h(-w, -l)) / 2.0;
    let k = (dt * 6.0).min(1.0);
    *pitch += ((-(f - b) / (2.0 * l)).clamp(-0.45, 0.45) - *pitch) * k;
    *roll += (((lf - rt) / (2.0 * w)).clamp(-0.45, 0.45) - *roll) * k;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat ground 100 m a side with a wall (5 m high) on x in 40..42 for z < 60, and deep water for z > 90.
    struct Land;
    impl Ground for Land {
        fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
            if !(0.0..=100.0).contains(&x) || !(0.0..=100.0).contains(&z) {
                return None;
            }
            let wall = (40.0..42.0).contains(&x) && z < 60.0;
            Some((if wall { 5.0 } else { 0.0 }, if z > 90.0 { 2.0 } else { 0.0 }))
        }
    }

    fn rules() -> DriveRules {
        DriveRules { lookahead: 3.5, accel: 4.0, wheel_turn: 0.35, gap: 1.2, yield_max: 5.0, exact_time: 4.0, unwedge: 1.5, pivot_wait: 1.2, unstick: 1.6, step_max: 1.5, deep: 1.3, shallow: 0.6 }
    }

    fn hull() -> Hull {
        Hull { top: 10.0, turn: 90f32.to_radians() * 1.4, tracked: false }
    }

    #[test]
    fn a_hull_does_not_fit_on_a_wall_or_in_deep_water() {
        let r = rules();
        assert!(fits(&Land, &r, Vec2::new(30.0, 30.0), Vec2::new(30.0, 30.0), 0.0, 2.0));
        assert!(!fits(&Land, &r, Vec2::new(38.0, 30.0), Vec2::new(39.0, 30.0), 0.0, 2.0), "a corner on the wall");
        assert!(!can_go(&Land, &r, Vec2::new(30.0, 89.0), Vec2::new(30.0, 91.0)), "deep water");
        assert!(line(&Land, &r, Vec2::new(10.0, 10.0), Vec2::new(30.0, 10.0), 1.6));
        assert!(!line(&Land, &r, Vec2::new(30.0, 10.0), Vec2::new(50.0, 10.0), 1.6), "through the wall");
    }

    #[test]
    fn a_buggy_drives_its_way_round_the_wall_and_stops_at_the_end() {
        let r = rules();
        let path: Vec<Vec2> = (0..=30)
            .map(|k| Vec2::new(30.0, 30.0 + k as f32))
            .chain((1..=20).map(|k| Vec2::new(30.0 + k as f32, 62.0)))
            .chain((1..=30).map(|k| Vec2::new(50.0, 62.0 - k as f32)))
            .collect();
        let mut d = Drive { id: 1, pos: Vec2::new(30.0, 30.0), heading: 0.0, rad: 1.6, path, ..Default::default() };
        let mut t = 0.0;
        while d.pi < d.path.len() && t < 60.0 {
            drive_along(&Land, &r, &mut d, hull(), &[], 1.0 / 30.0);
            assert!(!(40.0..42.0).contains(&d.pos.x) || d.pos.y >= 60.0, "never on the wall: {:?}", d.pos);
            t += 1.0 / 30.0;
        }
        assert!(d.pos.distance(Vec2::new(50.0, 32.0)) < 2.0, "at the end: {:?} after {t} s", d.pos);
        assert!(t < 20.0, "about 60 m at up to 10 m/s: {t} s");
        assert_eq!(d.vs, 0.0);
    }

    #[test]
    fn a_hull_gives_way_to_a_moving_one_with_the_lower_id_just_ahead() {
        let r = rules();
        let mut d = Drive { id: 5, pos: Vec2::new(20.0, 20.0), heading: 0.0, rad: 1.6, path: vec![Vec2::new(20.0, 40.0)], vs: 5.0, ..Default::default() };
        let ahead = Other { id: 2, pos: Vec2::new(20.0, 23.5), rad: 1.6, going: true, underway: true, tank: false };
        drive_along(&Land, &r, &mut d, hull(), &[ahead], 0.1);
        assert!(d.vs < 5.0, "it brakes: {}", d.vs);
        assert!(d.yield_t > 0.0);
    }
}
