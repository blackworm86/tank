//! The Horde's perception (design/enemy-ai.md, step A1, §4-§5): the states of a band, what its men see and hear, the
//! contacts it knows and how sure it is of them, how long it remembers a foe it lost, how far it follows one. The
//! rules here are pure; `combat.rs` runs them for each band.
//!
//! - **Sight** (§4.2): `sight_m` whatever the rifle's range; a band at ease looks in a cone of `fov_deg` ahead of each
//!   man, a band fighting or searching all round (D2). A quiet foe (the tank at the infantry's pace, a man crouched and
//!   still) is noticed only within `notice_k` of the sight: beyond it he makes the band suspicious, not engaged.
//! - **Hearing**: the gun, the coax and a fast engine carry `hear_*_m`; what is heard is a point off by up to
//!   `hear_*_err_m` — a suspicion, never a contact.
//! - **Memory**: an engaged band that has seen no foe for `lose_s` searches the last point it knew for `search_s`,
//!   then the whole band goes back to its post. A suspicion with nothing more fades after `suspect_s`.
//! - **Leashes** (§4.4): one table, how far a band follows a foe from its post.

use bevy::math::Vec2;
use serde::Deserialize;

/// How far a band follows a foe from its post, metres, by post (`[ai.leash_m]`; design §4.2, one table).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LeashCfg {
    /// A camp's band.
    pub camp: f32,
    /// A fort's.
    pub fort: f32,
    /// An ambush's.
    pub ambush: f32,
    /// A patrol's, from its route.
    pub patrol: f32,
}

/// The Horde's perception, `[ai]` in config/game.toml (design/enemy-ai.md §4.2, §11).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AiCfg {
    /// How far a raider sees, metres, not cut by his weapon's range.
    pub sight_m: f32,
    /// The cone a band at ease looks in, degrees (all round once it fights or searches).
    pub fov_deg: f32,
    /// A quiet foe is noticed within this share of the sight; beyond it, only suspected.
    pub notice_k: f32,
    /// The gun is heard this far, metres, at a point off by up to `hear_gun_err_m`.
    pub hear_gun_m: f32,
    /// See `hear_gun_m`.
    pub hear_gun_err_m: f32,
    /// The coax, likewise.
    pub hear_mg_m: f32,
    /// See `hear_mg_m`.
    pub hear_mg_err_m: f32,
    /// The engine of a tank driving faster than the infantry's pace, likewise.
    pub hear_engine_m: f32,
    /// See `hear_engine_m`.
    pub hear_engine_err_m: f32,
    /// An engaged band that has seen nobody for `lose_s` searches for `search_s`, then goes back.
    pub lose_s: f32,
    /// See `lose_s`.
    pub search_s: f32,
    /// A suspicion with nothing more fades after this long.
    pub suspect_s: f32,
    /// How many men a suspicious band sends to look.
    pub scouts: usize,
    /// Two contacts closer than their errors plus this are one on the board, metres.
    pub board_merge_m: f32,
    /// A band of at least `core_min` men moves as two cores, a fire base and a manoeuvre (§5.2, A2); fewer, as one.
    pub core_min: usize,
    /// The spacing of a core's wedge, metres: each row `slot_m` behind the one before and `slot_m` wider each side.
    pub slot_m: f32,
    /// A core's head waits while one of his men is more than this behind his slot, metres: the band arrives together.
    pub compact_m: f32,
    /// After its leader dies a band holds where it is for `lead_wait_s[0]` seconds at quality 1 down to
    /// `lead_wait_s[1]` at quality 5, then another takes command (§5.2, as the JS).
    pub lead_wait_s: [f32; 2],
    /// The leashes.
    pub leash_m: LeashCfg,
}

/// What a band is doing (§4.1). The symbol over its leader says which.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandState {
    /// At its post or on its round, looking at its sector. No symbol.
    Calm,
    /// It heard or glimpsed something: it stops, takes cover and sends `scouts` to look. A yellow `?`.
    Suspicious,
    /// It has a real contact and fights. A red `!`.
    Engaged,
    /// It lost the contact: it goes to the last point it knew, for `search_s`. A red `?`.
    Searching,
    /// It falls back. A white arrow.
    Retreating,
}

impl BandState {
    /// Whether its men look all round (fighting or searching) rather than in the cone ahead.
    pub fn all_round(self) -> bool {
        matches!(self, Self::Engaged | Self::Searching | Self::Retreating)
    }
}

/// Where a band belongs, which sets its leash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Post {
    /// A camp.
    Camp,
    /// A fort.
    Fort,
    /// An ambush.
    Ambush,
    /// A patrol: its leash runs from its route.
    Patrol,
    /// A hunt or a reinforcement: no leash.
    Free,
}

impl Post {
    /// The leash in metres, `None` for none.
    pub fn leash(self, cfg: &AiCfg) -> Option<f32> {
        match self {
            Self::Camp => Some(cfg.leash_m.camp),
            Self::Fort => Some(cfg.leash_m.fort),
            Self::Ambush => Some(cfg.leash_m.ambush),
            Self::Patrol => Some(cfg.leash_m.patrol),
            Self::Free => None,
        }
    }
}

/// Something a band knows about a foe: where (give or take `err_m`), since when, whether it was seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// Where, metres.
    pub at: Vec2,
    /// How far off it may be, metres (0 for a foe seen).
    pub err_m: f32,
    /// Game seconds when it was last known.
    pub t: f32,
    /// Seen, not only heard or glimpsed.
    pub seen: bool,
}

/// What made a noise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseKind {
    /// The tank's gun.
    Gun,
    /// The coax.
    Mg,
    /// The tank's engine, driving faster than the infantry's pace.
    Engine,
}

/// A noise, where it was made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    /// Where, metres.
    pub at: Vec2,
    /// What.
    pub kind: NoiseKind,
}

impl AiCfg {
    /// How far a noise carries and how far off its point is heard, metres.
    pub fn hearing(&self, kind: NoiseKind) -> (f32, f32) {
        match kind {
            NoiseKind::Gun => (self.hear_gun_m, self.hear_gun_err_m),
            NoiseKind::Mg => (self.hear_mg_m, self.hear_mg_err_m),
            NoiseKind::Engine => (self.hear_engine_m, self.hear_engine_err_m),
        }
    }
}

/// Whether a man facing `heading` (radians, 0 is +z, as `Soldier::heading`) has a foe `off` metres away within his
/// sight: within `sight_m`, and inside his cone unless his band looks all round. The line of sight is the caller's.
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::systems::ai::{AiCfg, BandState, LeashCfg, in_view};
/// let cfg = AiCfg { sight_m: 32.0, fov_deg: 140.0, notice_k: 0.65, hear_gun_m: 90.0, hear_gun_err_m: 12.0,
///     hear_mg_m: 55.0, hear_mg_err_m: 8.0, hear_engine_m: 35.0, hear_engine_err_m: 6.0, lose_s: 8.0, search_s: 20.0,
///     suspect_s: 12.0, scouts: 2, board_merge_m: 5.0, core_min: 4, slot_m: 2.5, compact_m: 6.0,
///     lead_wait_s: [12.0, 3.0], leash_m: LeashCfg { camp: 30.0, fort: 15.0, ambush: 18.0, patrol: 40.0 } };
/// assert!(in_view(&cfg, BandState::Calm, 0.0, Vec2::new(0.0, 32.0)));
/// assert!(!in_view(&cfg, BandState::Calm, 0.0, Vec2::new(0.0, 33.0)), "beyond the sight");
/// assert!(!in_view(&cfg, BandState::Calm, 0.0, Vec2::new(0.0, -10.0)), "behind him, at ease");
/// assert!(in_view(&cfg, BandState::Engaged, 0.0, Vec2::new(0.0, -10.0)), "fighting he looks all round");
/// ```
pub fn in_view(cfg: &AiCfg, state: BandState, heading: f32, off: Vec2) -> bool {
    let d = off.length();
    if d > cfg.sight_m {
        return false;
    }
    if state.all_round() || d < 1e-3 {
        return true;
    }
    let ahead = Vec2::new(heading.sin(), heading.cos());
    off.dot(ahead) / d >= (cfg.fov_deg.to_radians() * 0.5).cos()
}

/// Whether a foe in view `d` metres away is noticed (a contact) or only glimpsed (a suspicion): a quiet one only within
/// `notice_k` of the sight.
pub fn noticed(cfg: &AiCfg, d: f32, quiet: bool) -> bool {
    !quiet || d <= cfg.notice_k * cfg.sight_m
}

/// The state the clock moves a band to, if any: `since` when it entered its state, `seen_t` when it last saw a foe,
/// `t` now. Engaged with nobody seen for `lose_s` searches; searching for `search_s` goes back; a suspicion fades
/// after `suspect_s`.
pub fn timed(cfg: &AiCfg, state: BandState, since: f32, seen_t: f32, t: f32) -> Option<BandState> {
    match state {
        BandState::Engaged if t - seen_t > cfg.lose_s => Some(BandState::Searching),
        BandState::Searching if t - since > cfg.search_s => Some(BandState::Calm),
        BandState::Suspicious if t - since > cfg.suspect_s => Some(BandState::Calm),
        _ => None,
    }
}

/// The point nearest `p` on a route (a closed loop of points; one point is a post).
pub fn nearest_on_route(route: &[Vec2], p: Vec2) -> Option<Vec2> {
    let n = route.len();
    if n < 2 {
        return route.first().copied();
    }
    (0..n)
        .map(|i| {
            let (a, b) = (route[i], route[(i + 1) % n]);
            let ab = b - a;
            let k = if ab.length_squared() > 1e-6 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
            a + ab * k
        })
        .min_by(|x, y| x.distance_squared(p).total_cmp(&y.distance_squared(p)))
}

/// `want` held on the leash: no farther than `leash` from the route (unchanged with no leash or no route).
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::systems::ai::leashed;
/// let route = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0)];
/// assert_eq!(leashed(&route, Some(40.0), Vec2::new(5.0, 30.0)), Vec2::new(5.0, 30.0));
/// assert_eq!(leashed(&route, Some(40.0), Vec2::new(5.0, 70.0)), Vec2::new(5.0, 40.0), "held at the leash's end");
/// ```
pub fn leashed(route: &[Vec2], leash: Option<f32>, want: Vec2) -> Vec2 {
    match (leash, nearest_on_route(route, want)) {
        (Some(l), Some(near)) => near + (want - near).clamp_length_max(l),
        _ => want,
    }
}

/// A band of `n` men in its cores, as man indices: at least `core_min` men make a fire base (the first half, rounded
/// up) and a manoeuvre (the rest); fewer, one core of all. (Every raider is a rifleman for now; A6 sorts the machine
/// gun into the base and the rocket into the manoeuvre.)
///
/// ```
/// use rustline::systems::ai::cores;
/// assert_eq!(cores(3, 4), vec![vec![0, 1, 2]]);
/// assert_eq!(cores(5, 4), vec![vec![0, 1, 2], vec![3, 4]]);
/// ```
pub fn cores(n: usize, core_min: usize) -> Vec<Vec<usize>> {
    if n < core_min {
        return vec![(0..n).collect()];
    }
    let base = n.div_ceil(2);
    vec![(0..base).collect(), (base..n).collect()]
}

/// Slot `k` of a wedge in the core head's frame (x to his right, y ahead), metres: the head at 0, then the men in rows
/// behind him, one each side, `slot_m` apart.
pub fn wedge_slot(k: usize, slot_m: f32) -> Vec2 {
    if k == 0 {
        return Vec2::ZERO;
    }
    let row = k.div_ceil(2) as f32;
    let side = if k % 2 == 1 { -1.0 } else { 1.0 };
    Vec2::new(side * row * slot_m, -row * slot_m)
}

/// A point of a head's frame (x right, y ahead) in the world, the head going `dir` (a unit vector).
pub fn to_world(local: Vec2, dir: Vec2) -> Vec2 {
    Vec2::new(dir.y, -dir.x) * local.x + dir * local.y
}

/// How long a band of `quality` (1-5) holds after its leader dies.
pub fn lead_wait(cfg: &AiCfg, quality: u8) -> f32 {
    let k = (f32::from(quality.clamp(1, 5)) - 1.0) / 4.0;
    cfg.lead_wait_s[0] + (cfg.lead_wait_s[1] - cfg.lead_wait_s[0]) * k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_band_of_four_or_more_splits_into_a_fire_base_and_a_manoeuvre() {
        let c = cfg();
        assert_eq!(cores(c.core_min - 1, c.core_min).len(), 1);
        let two = cores(6, c.core_min);
        assert_eq!(two, vec![vec![0, 1, 2], vec![3, 4, 5]]);
    }

    #[test]
    fn the_wedge_opens_behind_the_head_one_man_each_side_a_row() {
        assert_eq!(wedge_slot(0, 2.5), Vec2::ZERO);
        assert_eq!(wedge_slot(1, 2.5), Vec2::new(-2.5, -2.5));
        assert_eq!(wedge_slot(2, 2.5), Vec2::new(2.5, -2.5));
        assert_eq!(wedge_slot(3, 2.5), Vec2::new(-5.0, -5.0));
        // Going +x, "behind" is -x.
        let w = to_world(wedge_slot(1, 2.5), Vec2::X);
        assert!(w.x < 0.0, "{w}");
    }

    #[test]
    fn a_better_band_finds_a_new_leader_sooner() {
        let c = cfg();
        assert_eq!(lead_wait(&c, 1), c.lead_wait_s[0]);
        assert_eq!(lead_wait(&c, 5), c.lead_wait_s[1]);
        assert!(lead_wait(&c, 3) < lead_wait(&c, 2));
    }

    fn cfg() -> AiCfg {
        let all: toml::Table = toml::from_str(include_str!("../../config/game.toml")).unwrap();
        all["ai"].clone().try_into().unwrap()
    }

    #[test]
    fn a_band_notices_at_its_sight_and_not_a_metre_beyond_whatever_its_rifles_reach() {
        let c = cfg();
        assert_eq!(c.sight_m, 32.0, "design §4.2");
        for state in [BandState::Calm, BandState::Engaged] {
            assert!(in_view(&c, state, 0.0, Vec2::new(0.0, 32.0)) && noticed(&c, 32.0, false));
            assert!(!in_view(&c, state, 0.0, Vec2::new(0.0, 33.0)));
        }
    }

    #[test]
    fn a_quiet_foe_is_noticed_only_near_beyond_it_he_is_suspected() {
        let c = cfg();
        let near = c.notice_k * c.sight_m;
        assert!(noticed(&c, near - 0.1, true));
        assert!(!noticed(&c, near + 0.1, true), "glimpsed: a suspicion");
        assert!(noticed(&c, near + 0.1, false), "a loud one is noticed all the way");
    }

    #[test]
    fn the_cone_at_ease_is_fov_wide() {
        let c = cfg();
        let half = (c.fov_deg * 0.5).to_radians();
        let at = |a: f32| Vec2::new(a.sin(), a.cos()) * 10.0;
        assert!(in_view(&c, BandState::Calm, 0.0, at(half - 0.02)));
        assert!(!in_view(&c, BandState::Calm, 0.0, at(half + 0.02)));
        assert!(!in_view(&c, BandState::Suspicious, 0.0, at(half + 0.02)));
        assert!(in_view(&c, BandState::Searching, 0.0, at(half + 0.02)));
    }

    #[test]
    fn the_clock_moves_a_band_from_engaged_to_search_to_calm() {
        let c = cfg();
        assert_eq!(timed(&c, BandState::Engaged, 0.0, 0.0, c.lose_s - 0.1), None);
        assert_eq!(timed(&c, BandState::Engaged, 0.0, 0.0, c.lose_s + 0.1), Some(BandState::Searching));
        let s = c.lose_s + 0.1;
        assert_eq!(timed(&c, BandState::Searching, s, 0.0, s + c.search_s - 0.1), None);
        assert_eq!(timed(&c, BandState::Searching, s, 0.0, s + c.search_s + 0.1), Some(BandState::Calm));
        assert_eq!(timed(&c, BandState::Suspicious, 0.0, 0.0, c.suspect_s + 0.1), Some(BandState::Calm));
        assert_eq!(timed(&c, BandState::Retreating, 0.0, 0.0, 1e6), None, "A3 ends the retreat");
    }

    #[test]
    fn the_leash_holds_a_patrol_within_its_length_of_its_route() {
        let c = cfg();
        let route = [Vec2::new(0.0, 0.0), Vec2::new(20.0, 0.0), Vec2::new(20.0, 20.0), Vec2::new(0.0, 20.0)];
        let l = Post::Patrol.leash(&c);
        let p = leashed(&route, l, Vec2::new(10.0, -100.0));
        assert!((p - Vec2::new(10.0, -c.leash_m.patrol)).length() < 1e-4, "{p}");
        assert_eq!(leashed(&route, l, Vec2::new(10.0, 10.0)), Vec2::new(10.0, 10.0), "inside its round");
        assert_eq!(leashed(&route, Post::Free.leash(&c), Vec2::new(10.0, -100.0)), Vec2::new(10.0, -100.0));
    }
}
