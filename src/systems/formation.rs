//! Formations (phase 6, slice 3; js/systems/formation.js at commit 35266ce, iterations 68, 183, 184).
//!
//! Two levels, as in the JS. A squad of ours on a move order marches as one body: the first man alive leads and walks
//! his own path a little slower, the others keep a wedge round him where the ground is open and file along his steps
//! where it is not, and within `join_m` of his end each goes to the place the order gave him (`formMarch`,
//! `bodyOpen`, `trailPoint`). The tank's formation places the squads on "Seguimi": round the hull on five posts
//! (Protezione), or on the slots of a column, a line, a wedge or an echelon with the tank at the head; on the march
//! each squad keeps a small wedge on its post, and once the tank has stood `escort_settle_s` they take the cover nearest
//! the post, facing the nearest raider or the gun (`escortPoint`, `escortAssign`, `escortPosts`).
//!
//! At 35266ce a squad's own formation is always Libera (`setPosture` sets `sq.form = 'free'`, and nothing else sets it):
//! the column's speed, the line's aim and flank, the wedge's aim are not reached and are not ported.

use std::collections::VecDeque;

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    infantry::{Infantry, InfantryCfg, Side, claim_spot},
    pathing::{NavGrid, PathCfg},
};

/// The formations' numbers, `[infantry.form]` (most from data/base/rules/tactics.toml, rules_map.rs).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FormationCfg {
    /// Metres between soldiers in a formation (js `form_gap`).
    pub gap_m: f32,
    /// Metres between the squads following the tank in its formation (js `form_sq_gap`).
    pub sq_gap_m: f32,
    /// The march slots are set this far ahead of the leader, so the men keep pace with him (js `form_lead`).
    pub lead_m: f32,
    /// The tank's formation fits within this share of the radio's reach (js `form_radio_k`).
    pub radio_k: f32,
    /// A following man this far from his place hurries, by `catch_k` (js `form_catch_d`, `form_catch_speed`).
    pub catch_m: f32,
    /// See `catch_m`.
    pub catch_k: f32,
    /// The leader this close to his end: the body breaks and each goes to his place (js `form_join`).
    pub join_m: f32,
    /// The leader's pace on the march, and while a man is more than `wait_lag_m` off his slot (js `form_lead_speed`,
    /// `form_wait_lag`, `form_wait_speed`).
    pub lead_k: f32,
    /// See `lead_k`.
    pub wait_lag_m: f32,
    /// See `lead_k`.
    pub wait_k: f32,
    /// 1: a squad marches as one body; 0: each man his own path (js `squad_body`).
    pub body: u8,
    /// Metres between men filing along the leader's steps (js `body_file_gap`).
    pub file_gap_m: f32,
    /// A rise this high between the leader and a slot: not open, file instead (js `body_step_h`).
    pub body_step_m: f32,
    /// 1: "Seguimi" puts the squads on posts round the tank (js `escort_posts`).
    pub posts: u8,
    /// Metres from the hull's edge to a post (js `escort_off`).
    pub escort_off_m: f32,
    /// Metres between the men at a post (js `escort_gap`).
    pub escort_gap_m: f32,
    /// A second squad on the same post stands this much further out (js `escort_stack`).
    pub escort_stack_m: f32,
    /// The cover looked for this far from the post (js `escort_cover_r`).
    pub escort_cover_m: f32,
    /// Seconds the tank stands before they go to cover (js `escort_settle`).
    pub escort_settle_s: f32,
    /// The march looks again this often while the slots move with the leader (js formMarch `sq.tick` 0.5).
    pub march_tick_s: f32,
    /// The posts are looked after this often (js escortPosts `sq.tick` 0.4).
    pub escort_tick_s: f32,
    /// A man more than this off his march slot is sent to it again (js formMarch 0.8).
    pub slot_m: f32,
    /// The leader's steps are kept this far apart, for the men filing behind him (port: the JS has his path).
    pub trail_step_m: f32,
    /// A squad that fought within this many seconds stays where it is till the tank stands (js escortPosts 6).
    pub busy_s: f32,
    /// The nearest raider within this of the tank sets the way the squads face at their posts (js 60).
    pub foe_m: f32,
    /// The tank moved more than `moved_m` or turned more than `turned_rad`: the posts are new (js 0.6, 0.12).
    pub moved_m: f32,
    /// See `moved_m`.
    pub turned_rad: f32,
    /// A man more than `redest_m` off his place walks to it, if he stands, has walked `redest_s` or walks somewhere
    /// `dest_off_m` from it (js escortPosts `put`).
    pub redest_m: f32,
    /// See `redest_m`.
    pub redest_s: f32,
    /// See `redest_m`.
    pub dest_off_m: f32,
    /// In a line the squads stand this far back from the hull (js escortPoint 3).
    pub line_back_m: f32,
}

/// A formation (js `FORMS`), in the order the button cycles them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Formation {
    /// None: the posts round the hull for the tank, cover at the end for a squad.
    #[default]
    Free,
    /// One behind the other.
    Column,
    /// Abreast.
    Line,
    /// A V behind the leader.
    Wedge,
    /// A diagonal back to the right.
    EchR,
    /// A diagonal back to the left.
    EchL,
}

impl Formation {
    /// Every formation, in the order the button cycles them.
    pub const ALL: [Formation; 6] = [Formation::Free, Formation::Column, Formation::Line, Formation::Wedge, Formation::EchR, Formation::EchL];

    /// Its name, its colour (hex) and its description (js `FORMS`).
    pub fn names(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Formation::Free => ("Libera", "#8cc818", "Nessuna formazione: all'arrivo cercano copertura, come sempre."),
            Formation::Column => ("Colonna", "#689c00", "Uno dietro l'altro: più veloci in marcia, ottima per strade e gole."),
            Formation::Line => ("Riga", "#ecb4fc", "Affiancati: più fuoco in avanti, ma più esposti sui fianchi."),
            Formation::Wedge => ("Cuneo", "#d0a0a8", "A V dietro al capo: equilibrata, mira un po' migliore."),
            Formation::EchR => ("Scaglione dx", "#8878c8", "In diagonale indietro a destra: copre il fianco destro, mira un po' migliore."),
            Formation::EchL => ("Scaglione sx", "#08a48c", "In diagonale indietro a sinistra: copre il fianco sinistro, mira un po' migliore."),
        }
    }

    /// The next one, round (js `nextOf(FORMS, …)`).
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&f| f == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    /// Slot `i` (0 the leader) in the leader's frame, `gap` apart: x metres to his right, y ahead (js `formOffset`).
    pub fn offset(self, i: usize, gap: f32) -> Vec2 {
        if i == 0 {
            return Vec2::ZERO;
        }
        let (fi, c) = (i as f32, i.div_ceil(2) as f32);
        let side = if i % 2 == 1 { 1.0 } else { -1.0 };
        match self {
            Formation::Free => Vec2::ZERO,
            Formation::Column => Vec2::new(0.0, -fi * gap),
            Formation::Line => Vec2::new(side * c * gap, 0.0),
            Formation::Wedge => Vec2::new(side * c * gap, -c * gap),
            Formation::EchR => Vec2::new(fi * gap * 0.8, -fi * gap * 0.8),
            Formation::EchL => Vec2::new(-fi * gap * 0.8, -fi * gap * 0.8),
        }
    }

    /// Slot `i` round `at` facing `h` (0 toward +z), in world metres (js `formPoint`).
    pub fn point(self, i: usize, gap: f32, at: Vec2, h: f32) -> Vec2 {
        frame(at, h, self.offset(i, gap))
    }
}

/// The point `o` (x to the right, y ahead, as the JS writes them) of a frame at `at` facing `h`, in world metres.
pub fn frame(at: Vec2, h: f32, o: Vec2) -> Vec2 {
    let (s, c) = h.sin_cos();
    Vec2::new(at.x + s * o.y + c * o.x, at.y + c * o.y - s * o.x)
}

/// The formation of the squads that follow the tank (js `state.tankForm`), whether it changed since the radio said so,
/// and where the HUD drew its button last (a click there is the button's, not an order's).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct TankFormation {
    /// The formation.
    pub form: Formation,
    /// Changed, not yet said on the radio.
    pub changed: bool,
    /// The button over the squads' cards, logical pixels.
    pub button: Option<Rect>,
}

impl TankFormation {
    /// Its name: Libera, round the hull on the posts, is Protezione (js `tankFormName`).
    pub fn name(self, posts: bool) -> &'static str {
        if self.form == Formation::Free && posts { "Protezione" } else { self.form.names().0 }
    }

    /// The next formation, to be said on the radio (js `cycleTankForm`).
    pub fn cycle(&mut self) {
        self.form = self.form.next();
        self.changed = true;
    }
}

/// The posts round the hull, in the tank's frame as shares of (half length + `escort_off_m`): to its right, ahead, and
/// their names (js `ESCORT_POSTS`).
pub const ESCORT_POSTS: [(f32, f32, &str); 5] =
    [(0.85, 0.8, "avanti sinistra"), (-0.85, 0.8, "avanti destra"), (0.0, -1.25, "dietro"), (1.2, -0.35, "fianco sinistro"), (-1.2, -0.35, "fianco destro")];

/// A squad's escort, as it was last set (js `sq.esc`): where the tank stood and how it faced, since when, whether the
/// men went to cover, the post (post × 16 + place on it) and the formation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Escort {
    /// The tank's position then.
    pub at: Vec2,
    /// Its heading then.
    pub h: f32,
    /// The fight seconds it last moved.
    pub moved_t: f32,
    /// The men went to cover.
    pub cover: bool,
    /// Post × 16 + the squad's place on it.
    pub key: usize,
    /// The tank's formation then.
    pub form: Formation,
}

/// A post of the tank's formation in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Post {
    /// Where, metres.
    pub at: Vec2,
    /// Facing (the tank's heading).
    pub h: f32,
    /// Its name on the radio and the menu.
    pub name: String,
}

/// The tank as the posts read it: position, heading, half length, the gun's bearing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TankAt {
    /// Position, metres.
    pub pos: Vec2,
    /// Heading (0 toward +z).
    pub heading: f32,
    /// Half its length, metres.
    pub half: f32,
    /// The gun's bearing.
    pub gun: f32,
}

/// How many posts the tank's formation has: five round the hull; in the others one per squad, five at least (js
/// `escortPostCount`).
pub fn post_count(form: Formation, squads: usize) -> usize {
    if form == Formation::Free { ESCORT_POSTS.len() } else { ESCORT_POSTS.len().max(squads) }
}

/// The name of post `j` (js `escortPoint(...).name`).
pub fn post_name(j: usize, form: Formation) -> String {
    if form == Formation::Free { ESCORT_POSTS[j % ESCORT_POSTS.len()].2.to_string() } else { format!("{} {}", form.names().0.to_lowercase(), j + 1) }
}

/// Post `j` of the tank's formation in the world, for the `k`-th squad on it (further out by `escort_stack_m` each);
/// `n` posts, `radio_m` the radio's reach (js `escortPoint`). Protezione: the five posts round the hull. The others:
/// slot j + 1 of that formation with the tank in slot 0, spaced so the farthest stays well inside the radio's reach.
pub fn escort_point(j: usize, k: usize, tank: TankAt, form: Formation, n: usize, radio_m: f32, cfg: &FormationCfg) -> Post {
    let h = tank.heading;
    if form == Formation::Free {
        let (r, f, _) = ESCORT_POSTS[j % ESCORT_POSTS.len()];
        let l = r.hypot(f).max(1e-6);
        let reach = tank.half + cfg.escort_off_m + k as f32 * cfg.escort_stack_m / l;
        return Post { at: frame(tank.pos, h, Vec2::new(r, f) * reach), h, name: post_name(j, form) };
    }
    let far = form.offset(n, 1.0).length() * cfg.sq_gap_m;
    let gap = (cfg.gap_m * 3.0).max(cfg.sq_gap_m * (radio_m * cfg.radio_k / far.max(1e-6)).min(1.0));
    let o = form.offset(j + 1, gap);
    let mut o = o * (1.0 + k as f32 * cfg.escort_stack_m / o.length().max(1e-6));
    if form == Formation::Line {
        o.y -= cfg.line_back_m;
    }
    Post { at: frame(tank.pos, h, o), h, name: post_name(j, form) }
}

/// Who is on which post (js `escortAssign`): the squads on "Seguimi", each (squad, post, its place on the post). A squad
/// given a post keeps it; the others take the posts nobody holds, in order, then share from the first.
pub fn escort_assign(inf: &Infantry, n: usize) -> Vec<(usize, usize, usize)> {
    let following: Vec<usize> =
        (0..inf.squads.len()).filter(|&s| inf.squads[s].side == Side::Player && inf.squads[s].follows && inf.squads[s].soldiers.iter().any(|m| m.alive())).collect();
    let n = n.max(1);
    let mut count = vec![0usize; n];
    let mut out = Vec::new();
    for &s in &following {
        if let Some(p) = inf.squads[s].post {
            let j = p % n;
            out.push((s, j, count[j]));
            count[j] += 1;
        }
    }
    let mut free = 0;
    for &s in &following {
        if inf.squads[s].post.is_some() {
            continue;
        }
        let j = (0..n).map(|t| (free + t) % n).find(|&j| count[j] == 0).unwrap_or(free % n);
        free = j + 1;
        out.push((s, j, count[j]));
        count[j] += 1;
    }
    out
}

/// Whether a man can walk straight from `a` to `b`: ground all the way, no rise over `step_m` (js `bodyOpen`).
pub fn body_open(nav: &NavGrid, pc: &PathCfg, a: Vec2, b: Vec2, step_m: f32) -> bool {
    let n = (a.distance(b) / 0.5).ceil().max(1.0) as i32;
    let top = |c: IVec2| nav.top[c.x as usize + nav.n[0] * c.y as usize];
    let Some(c0) = nav.cell_at(a) else { return false };
    let mut h0 = top(c0);
    for k in 1..=n {
        let Some(c) = nav.cell_at(a.lerp(b, k as f32 / n as f32)) else { return false };
        if !nav.standable(c, pc) {
            return false;
        }
        let h = top(c);
        if (h - h0).abs() > step_m {
            return false;
        }
        h0 = h;
    }
    true
}

/// The point `s` metres back along the way the leader at `from` has walked (`trail`, newest last), or its start (js
/// `trailPoint`).
pub fn trail_point(trail: &VecDeque<Vec2>, from: Vec2, mut s: f32) -> Vec2 {
    let mut p = from;
    for &q in trail.iter().rev() {
        let d = q.distance(p);
        if d >= s {
            return p + (q - p) * (s / d.max(1e-6));
        }
        s -= d;
        p = q;
    }
    p
}

/// One look at squad `s` marching as one body (js `formMarch` on Libera with `squad_body`): the leader's pace, the
/// others' slots in a wedge a step ahead of him, or filing along his steps where the slot is not open; within
/// `join_m` of his end each to his own place.
pub fn march(inf: &mut Infantry, s: usize, cfg: &InfantryCfg, pc: &PathCfg) {
    let fc = &cfg.form;
    let Infantry { squads, nav, .. } = inf;
    let Some(q) = squads.get_mut(s) else { return };
    // the men on their feet: those aboard ride (transport.rs); one on an order of his own goes his way (orders::Solo)
    let men: Vec<usize> = (0..q.soldiers.len()).filter(|&i| q.soldiers[i].afoot() && q.soldiers[i].solo.is_none()).collect();
    for &i in &men {
        q.soldiers[i].march_k = 1.0;
    }
    if fc.body == 0 || men.len() < 2 {
        return;
    }
    let lead = &q.soldiers[men[0]];
    let Some(end) = lead.fdest.or(lead.dest) else { return };
    let lp = lead.pos;
    if lp.distance(end) < fc.join_m {
        // There: everyone to his own place.
        for &i in &men {
            let m = &mut q.soldiers[i];
            if let Some(fd) = m.fdest
                && m.dest != Some(fd)
            {
                m.go_to_anew(nav, pc, fd);
            }
        }
        q.trail.clear();
        return;
    }
    let next = lead.path.get(1).or(lead.path.front()).copied().unwrap_or(end);
    let to = next - lp;
    let h = if to.length_squared() > 1e-6 { to.x.atan2(to.y) } else { lead.heading };
    if q.trail.back().is_none_or(|b| b.distance(lp) >= fc.trail_step_m) {
        q.trail.push_back(lp);
        if q.trail.len() > 64 {
            q.trail.pop_front();
        }
    }
    // A step ahead of him: they walk into their slots, not behind them.
    let head = lp + Vec2::new(h.sin(), h.cos()) * fc.lead_m;
    let (mut lag, mut filed) = (0.0f32, 0);
    for (n, &i) in men.iter().enumerate().skip(1) {
        let mut p = Formation::Wedge.point(n, fc.gap_m, head, h);
        // A slot he cannot walk straight to from the leader is no slot: he files along the leader's steps.
        if !body_open(nav, pc, lp, p, fc.body_step_m) {
            filed += 1;
            p = trail_point(&q.trail, lp, filed as f32 * fc.file_gap_m);
        }
        if !nav.cell_at(p).is_some_and(|c| nav.standable(c, pc)) {
            continue;
        }
        let m = &mut q.soldiers[i];
        let d = m.pos.distance(p);
        lag = lag.max(d - fc.lead_m);
        if d > fc.slot_m {
            m.go_to(nav, pc, p);
        }
    }
    // A man far off his slot: the leader all but waits.
    q.soldiers[men[0]].march_k = if lag > fc.wait_lag_m { fc.wait_k } else { fc.lead_k };
    q.tick = q.tick.min(fc.march_tick_s);
}

/// A man sent back to his place who has stood this many seconds short of it (a place he cannot reach) gives it up and
/// is his own again.
const REJOIN_GIVE_S: f32 = 20.0;

/// The angle from `a` to `b`, in (-π, π].
fn ang_diff(a: f32, b: f32) -> f32 {
    (b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// The squads on "Seguimi", `dt` seconds on, at fight second `t` (js `escortPosts` for each, every `escort_tick_s`):
/// on the march each keeps a small wedge on its post (the tank's formation's shape), its men hurrying when far; once
/// the tank has stood `escort_settle_s` they take the cover nearest the post, facing the nearest raider or the gun.
/// `fighting(s)`: squad `s` fought within `busy_s`, and keeps its cover till the tank stands. `own_post(role)`: a man of
/// that role keeps a post of his own and the escort leaves him be (js formation.js: the sniper, crate::systems::tactics).
#[allow(clippy::too_many_arguments)]
pub fn escort_upkeep(
    inf: &mut Infantry,
    form: Formation,
    tank: TankAt,
    t: f32,
    dt: f32,
    fighting: impl Fn(usize) -> bool,
    own_post: impl Fn(usize) -> bool,
    cfg: &InfantryCfg,
    pc: &PathCfg,
) {
    let fc = &cfg.form;
    let n = post_count(form, inf.ours().len());
    let assign = escort_assign(inf, n);
    let foe = inf
        .squads
        .iter()
        .filter(|q| q.side == Side::Raider)
        .flat_map(|q| q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos))
        .filter(|p| p.distance(tank.pos) < fc.foe_m)
        .min_by(|a, b| a.distance(tank.pos).total_cmp(&b.distance(tank.pos)));
    let mk = if form == Formation::Free { Formation::Wedge } else { form };
    for (s, j, k) in assign {
        let busy = fighting(s);
        let Infantry { squads, nav, .. } = &mut *inf;
        let q = &mut squads[s];
        q.tick -= dt;
        if q.tick > 0.0 {
            continue;
        }
        q.tick = fc.escort_tick_s;
        let key = j * 16 + k;
        let fresh = Escort { at: tank.pos, h: tank.heading, moved_t: t, cover: false, key, form };
        let mut e = q.esc.unwrap_or(fresh);
        if tank.pos.distance(e.at) > fc.moved_m || ang_diff(e.h, tank.heading).abs() > fc.turned_rad || e.key != key || e.form != form {
            e = fresh;
        }
        let settled = t - e.moved_t > fc.escort_settle_s;
        let post = escort_point(j, k, tank, form, n, cfg.radio_range_m, fc);
        // the men on their feet: those aboard ride where their vehicle goes (transport.rs); the sniper on his own post;
        // one on an order of his own goes his way (orders::Solo)
        let men: Vec<usize> = (0..q.soldiers.len()).filter(|&i| q.soldiers[i].afoot() && !own_post(q.soldiers[i].role) && q.soldiers[i].solo.is_none()).collect();
        for m in q.soldiers.iter_mut().filter(|m| m.rejoin) {
            // sent back to his place: there (or stopped short of a place he cannot reach), his own moves again
            let there = m.fdest.is_some_and(|f| m.pos.distance(f) <= fc.redest_m);
            if !m.afoot() || own_post(m.role) || (!m.moving() && (there || m.walked_s() > REJOIN_GIVE_S)) {
                m.rejoin = false;
            }
        }
        if !settled {
            // On the march: the formation's shape on the post, turned with the hull; fighting, only the men sent back
            // to it ("Seguimi" wins over the fight till each is there).
            for (i, &mi) in men.iter().enumerate() {
                let p = mk.point(i, fc.escort_gap_m, post.at, post.h);
                let m = &mut q.soldiers[mi];
                if busy && !m.rejoin {
                    continue;
                }
                let d = m.pos.distance(p);
                m.march_k = if d > fc.catch_m { fc.catch_k } else { 1.0 };
                if d > fc.redest_m && (!m.moving() || m.walked_s() > fc.redest_s || m.dest.is_none_or(|x| x.distance(p) > fc.dest_off_m)) {
                    m.go_to(nav, pc, p);
                    m.fdest = Some(p);
                } else if m.rejoin && d <= fc.redest_m {
                    m.rejoin = false;
                }
            }
        } else if !e.cover {
            // The tank stands: the cover nearest the post, against the threat or the gun's way.
            e.cover = true;
            let ax = foe.map_or(Vec2::new(tank.gun.sin(), tank.gun.cos()), |f| f - post.at).normalize_or(Vec2::Y);
            let fh = ax.x.atan2(ax.y);
            let spots: Vec<Vec2> = nav
                .cover_spots(post.at, Some(ax), cfg.cover_radius, cfg.cover_gap_m, men.len(), pc)
                .into_iter()
                .map(|(p, _)| p)
                .filter(|p| p.distance(post.at) <= fc.escort_cover_m)
                .collect();
            let mut taken = spots.clone();
            let mut next = spots.iter();
            for (i, &mi) in men.iter().enumerate() {
                let to = match next.next() {
                    Some(&sp) => sp,
                    None => {
                        let p = Formation::Line.point(i, fc.escort_gap_m, post.at, fh);
                        let c = claim_spot(nav, pc, p, &taken, cfg).unwrap_or(p);
                        taken.push(c);
                        c
                    }
                };
                let m = &mut q.soldiers[mi];
                m.go_to_anew(nav, pc, to);
                m.fdest = Some(to);
                m.march_k = 1.0;
            }
        }
        q.esc = Some(e);
    }
}

/// Squad `s` follows the tank or stops following (js `orderFollow`): following, a plain order ends any other it had.
pub fn set_follow(inf: &mut Infantry, s: usize, on: bool) {
    if inf.squads.get(s).is_none_or(|q| q.follows == on) {
        return;
    }
    // "Seguimi" is an order: the old one goes whole (orders::clear: its task, stops, sector, last order, bounds, the
    // men's ways)
    if on {
        super::orders::clear(inf, s);
    }
    let q = &mut inf.squads[s];
    q.follows = on;
    q.esc = None;
    // every man makes for his place first, nothing of his own on the way (escort_upkeep clears it there)
    for m in q.soldiers.iter_mut().filter(|m| m.afoot()) {
        m.rejoin = on;
    }
    if !on {
        q.post = None;
        for m in &mut q.soldiers {
            m.march_k = 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shapes_put_slot_i_where_the_js_puts_it() {
        // js formOffset, gap 2: column straight behind, line alternating right and left, wedge a V, echelons a diagonal.
        assert_eq!(Formation::Column.offset(2, 2.0), Vec2::new(0.0, -4.0));
        assert_eq!(Formation::Line.offset(1, 2.0), Vec2::new(2.0, 0.0));
        assert_eq!(Formation::Line.offset(2, 2.0), Vec2::new(-2.0, 0.0));
        assert_eq!(Formation::Line.offset(3, 2.0), Vec2::new(4.0, 0.0));
        assert_eq!(Formation::Wedge.offset(2, 2.0), Vec2::new(-2.0, -2.0));
        assert!((Formation::EchR.offset(1, 2.0) - Vec2::new(1.6, -1.6)).length() < 1e-6);
        assert!((Formation::EchL.offset(1, 2.0) - Vec2::new(-1.6, -1.6)).length() < 1e-6);
        assert_eq!(Formation::Wedge.offset(0, 2.0), Vec2::ZERO);
        // formPoint: facing +x (h = π/2) "ahead" is +x and "right" is -z.
        let p = Formation::Column.point(1, 2.0, Vec2::new(10.0, 10.0), std::f32::consts::FRAC_PI_2);
        assert!((p - Vec2::new(8.0, 10.0)).length() < 1e-5, "one behind: {p}");
        let p = Formation::Line.point(1, 2.0, Vec2::new(10.0, 10.0), std::f32::consts::FRAC_PI_2);
        assert!((p - Vec2::new(10.0, 8.0)).length() < 1e-5, "one aside: {p}");
    }

    #[test]
    fn the_button_cycles_the_formations_and_libera_round_the_hull_is_protezione() {
        let mut f = TankFormation::default();
        assert_eq!(f.name(true), "Protezione");
        assert_eq!(f.name(false), "Libera");
        for want in [Formation::Column, Formation::Line, Formation::Wedge, Formation::EchR, Formation::EchL, Formation::Free] {
            f.cycle();
            assert_eq!(f.form, want);
        }
        assert!(f.changed);
    }

    #[test]
    fn trail_point_walks_back_along_the_leaders_steps() {
        // He came from (0,0) through (0,4) to (3,4).
        let trail: VecDeque<Vec2> = [Vec2::new(0.0, 0.0), Vec2::new(0.0, 4.0)].into();
        let at = Vec2::new(3.0, 4.0);
        assert!((trail_point(&trail, at, 1.0) - Vec2::new(2.0, 4.0)).length() < 1e-5);
        assert!((trail_point(&trail, at, 5.0) - Vec2::new(0.0, 2.0)).length() < 1e-5, "round the corner");
        assert_eq!(trail_point(&trail, at, 50.0), Vec2::ZERO, "past its start: the start");
    }

    #[test]
    fn a_slot_behind_a_wall_or_over_a_ledge_is_not_open() {
        let pc = crate::systems::infantry::tests_pc();
        let mut nav = NavGrid::flat(20, 1.0);
        assert!(body_open(&nav, &pc, Vec2::new(2.5, 2.5), Vec2::new(8.5, 2.5), 1.1));
        nav.top[5 + 20 * 2] += 1.5; // a 1.5 m rise across the way
        assert!(!body_open(&nav, &pc, Vec2::new(2.5, 2.5), Vec2::new(8.5, 2.5), 1.1));
        assert!(body_open(&nav, &pc, Vec2::new(2.5, 2.5), Vec2::new(8.5, 2.5), 2.0), "a body that steps 2 m");
    }
}
