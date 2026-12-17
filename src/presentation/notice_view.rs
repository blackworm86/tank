//! Being seen, made readable (design/percezione-informazione.md §7, step P5).
//!
//! - **Being noticed**: over each squad of ours and over the tank, the director's eye (Eye_Detection, 32 px) showing
//!   the highest of the bands' counters on it ([`noticed`]): shut, then a step wider every 25 % ([`eye_frame`]); at
//!   100 it turns red and a sound plays once.
//! - **From where**: an arc of `notice_arc_deg` round it, toward the man noticing it, whether he is seen or not.
//! - **Who**: a thin line to that man, and his cone coloured, only when he is seen ([`mark`]).
//! - **The raiders' cones**: the cone of the seen raider noticing one of ours, always; every seen raider's cone while
//!   [`ShowCones`] is on (key **T** or the cones' button), full within `cone_full_k` times his sight of the nearest of
//!   ours and faint farther out.
//! - **Last known places**: a raider lost from sight leaves a grey ghost where he was last seen, fading over `ghost_s`
//!   ([`Ghosts`]). It shows on the minimap too.
//! - **Noises**: an unseen raider's shot within our men's hearing leaves a "?" with its error circle for `heard_s`
//!   ([`Heard`]).
//!
//! The pure parts are public for tests/legibility.rs; the systems run in every mode where the fight is (the game, the
//! sandbox, the stages of modules).

use std::collections::HashMap;

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    presentation::{
        ai_view::AiDebug,
        interface::{SeenMen, UiState},
        minimap::{MiniMark, MiniMarks},
        sound::{Sfx, SfxKind},
        ui_layout::UiLayout,
    },
    systems::{
        ai::{NoiseKind, fov, gaze, look_of},
        combat::{Battle, TargetId},
        infantry::{Infantry, Side},
        tank::Tank,
    },
    world::VoxelMap,
};

/// Every seen raider's cone is drawn (key T, the cones' button); off at the start, when only the cones of the raiders
/// noticing one of ours show ([`man_cone`], the director's choice of 17 December 2026: fewer signs in a fight).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShowCones(pub bool);

/// Whether a seen raider's cone is drawn: his band is seen, F3 is not drawing its own, and either every cone is on
/// (`show_all`) or he is the man noticing one of ours (`noticing`).
pub fn man_cone(band_seen: bool, show_all: bool, noticing: bool, debug: bool) -> bool {
    band_seen && !debug && (show_all || noticing)
}

/// The most any band notices one of ours: its counter, the band, and the man looking (`None`: one of its crews).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noticed {
    /// The counter, 0 to 100.
    pub m: f32,
    /// The band, in [`Battle::bands`].
    pub band: usize,
    /// The man of the band's squad who gives it.
    pub from: Option<usize>,
}

/// The highest of the bands' counters on `t`, and who gives it; `None` while nobody notices it.
pub fn noticed(b: &Battle, t: TargetId) -> Option<Noticed> {
    let mut best: Option<Noticed> = None;
    for (k, band) in b.bands.iter().enumerate() {
        for n in band.notice.iter().filter(|n| n.target == t && n.m > 0.0) {
            if best.is_none_or(|x| n.m > x.m) {
                best = Some(Noticed { m: n.m, band: k, from: n.from });
            }
        }
    }
    best
}

/// What is drawn over one of ours: its counter, the bearing from it to the man noticing it (radians, 0 is +z), that
/// man (squad, index), and whether the line and his coloured cone show (he is seen).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// The counter, 0 to 100.
    pub m: f32,
    /// The arc's middle: the bearing toward the watcher, seen or not.
    pub arc: Option<f32>,
    /// The watcher, squad and man; for a crew, its band's first living man.
    pub watcher: Option<(usize, usize)>,
    /// The watcher is seen: the line to him and his cone coloured.
    pub line: bool,
}

/// The mark over one of ours (`t`, standing at `at`): `None` while no band notices it.
pub fn mark(b: &Battle, inf: &Infantry, seen: &SeenMen, t: TargetId, at: Vec2) -> Option<Mark> {
    let n = noticed(b, t)?;
    let s = b.bands.get(n.band)?.squad;
    let q = inf.squads.get(s)?;
    let man = n.from.filter(|&i| q.soldiers.get(i).is_some_and(|m| m.alive())).or_else(|| q.soldiers.iter().position(|m| m.alive()));
    let watcher = man.map(|i| (s, i));
    let arc = man.map(|i| {
        let d = q.soldiers[i].pos - at;
        d.x.atan2(d.y)
    });
    let line = watcher.is_some_and(|(s, i)| seen.sees(s, i));
    Some(Mark { m: n.m, arc, watcher, line })
}

/// Whether any living man of band `k` is seen by our eyes.
pub fn band_seen(b: &Battle, inf: &Infantry, seen: &SeenMen, k: usize) -> bool {
    let Some(s) = b.bands.get(k).map(|band| band.squad) else { return false };
    inf.squads.get(s).is_some_and(|q| q.soldiers.iter().enumerate().any(|(i, m)| m.alive() && seen.sees(s, i)))
}

/// A radio's mark over a raider our eyes see (design/percezione-informazione.md §6.2, step P7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RadioMark {
    /// A radio man: his antenna's foot, over his back; `progress`, how far through the report he is sending (0-1), if
    /// he is sending one.
    Antenna { at: Vec3, progress: Option<f32> },
    /// A runner: over his head, and the radio man he runs to.
    Runner { at: Vec3, to: Vec2 },
}

/// The radios' marks over the raiders our eyes see (§6.2, P7): each living radio man's antenna, the wave of the report
/// he sends filled by its time (`report_s` a report); each runner's mark toward his radio.
pub fn radio_marks(b: &Battle, inf: &Infantry, seen: &SeenMen, report_s: f32) -> Vec<RadioMark> {
    let man = |k: usize, i: usize| b.bands.get(k).and_then(|band| inf.squads.get(band.squad)).and_then(|q| q.soldiers.get(i)).filter(|m| m.alive());
    let head = |m: &crate::systems::infantry::Soldier| Vec3::new(m.pos.x, m.y + 1.8, m.pos.y);
    let mut out = Vec::new();
    for (k, band) in b.bands.iter().enumerate() {
        if let Some(i) = band.radio
            && let Some(m) = man(k, i)
            && seen.sees(band.squad, i)
        {
            let progress = b.reports.iter().find(|r| r.band == k).map(|r| (1.0 - (r.due_t - b.t) / report_s.max(1e-3)).clamp(0.0, 1.0));
            out.push(RadioMark::Antenna { at: head(m), progress });
        }
        if let Some(e) = &band.runner
            && let Some(m) = man(k, e.man)
            && seen.sees(band.squad, e.man)
            && let Some(to) = b.bands.get(e.to).and_then(|o| o.radio).and_then(|r| man(e.to, r))
        {
            out.push(RadioMark::Runner { at: head(m), to: to.pos });
        }
    }
    out
}

/// What of a band is drawn: its state's symbol and its blind fire's fan only when one of its men is seen (or with F3),
/// a man's cone when he is seen and the cones are on (F3 draws its own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BandDraw {
    /// The state's symbol over its leader.
    pub symbol: bool,
    /// The fan of its blind fire.
    pub fan: bool,
    /// Its seen men's cones.
    pub cones: bool,
}

/// See [`BandDraw`]: `seen` one of its men is seen, `show` the cones are on, `debug` the F3 panel.
pub fn band_draw(seen: bool, show: bool, debug: bool) -> BandDraw {
    BandDraw { symbol: seen || debug, fan: seen || debug, cones: seen && show && !debug }
}

/// A cone's strength: full while the raider stands within `full_k` times his `sight_m` of the nearest of ours
/// (`d_ours`), `dim` farther out.
pub fn cone_alpha(d_ours: f32, sight_m: f32, full_k: f32, dim: f32) -> f32 {
    if d_ours <= sight_m * full_k { 1.0 } else { dim }
}

/// A raider's last known place: where and how high he was last seen, and when (the fight's seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ghost {
    /// His squad.
    pub squad: usize,
    /// His index in it.
    pub man: usize,
    /// Where he was last seen.
    pub at: Vec2,
    /// His feet's height there.
    pub y: f32,
    /// When he was lost from sight.
    pub t: f32,
}

/// The ghosts of the raiders lost from sight (design §7, «Ultima posizione nota»).
#[derive(Resource, Default, Clone, Debug)]
pub struct Ghosts {
    /// The ghosts showing.
    pub list: Vec<Ghost>,
    /// The raiders seen at the last update, and where.
    was: HashMap<(usize, usize), (Vec2, f32)>,
}

impl Ghosts {
    /// One update at the fight's time `now`: a living raider seen before and not now leaves a ghost where he was last
    /// seen; one seen again loses his; ghosts older than `ghost_s` go.
    pub fn update(&mut self, inf: &Infantry, seen: &SeenMen, now: f32, ghost_s: f32) {
        let mut is = HashMap::new();
        for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider) {
            for (i, m) in q.soldiers.iter().enumerate().filter(|(_, m)| m.alive()) {
                if seen.sees(s, i) {
                    is.insert((s, i), (m.pos, m.y));
                }
            }
        }
        let alive = |s: usize, i: usize| inf.squads.get(s).and_then(|q| q.soldiers.get(i)).is_some_and(|m| m.alive());
        for (&(s, i), &(at, y)) in &self.was {
            if alive(s, i) && !is.contains_key(&(s, i)) && !self.list.iter().any(|g| (g.squad, g.man) == (s, i)) {
                self.list.push(Ghost { squad: s, man: i, at, y, t: now });
            }
        }
        self.list.retain(|g| now - g.t < ghost_s && !is.contains_key(&(g.squad, g.man)) && alive(g.squad, g.man));
        self.was = is;
    }

    /// A ghost's strength at `now`: from 1 when lost to 0 at `ghost_s`.
    pub fn alpha(g: &Ghost, now: f32, ghost_s: f32) -> f32 {
        (1.0 - (now - g.t) / ghost_s.max(1e-3)).clamp(0.0, 1.0)
    }
}

/// An unseen shot heard: roughly where, its error, when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeardShot {
    /// Where we think it came from.
    pub at: Vec2,
    /// The error circle's radius, metres.
    pub err_m: f32,
    /// When, the fight's seconds.
    pub t: f32,
    /// The raider who fired (squad, man): one "?" each.
    pub by: (usize, usize),
}

/// The "?" of the shots our men heard and did not see (design §7, «Rumori»).
#[derive(Resource, Default, Clone, Debug)]
pub struct Heard {
    /// The shots heard, the newest of each raider.
    pub list: Vec<HeardShot>,
    /// Each raider's last shot already looked at.
    last: HashMap<(usize, usize), f32>,
}

impl Heard {
    /// One update: each raider's new shot, if no eye of ours sees him and one of our men afoot is within `hear_m`,
    /// leaves a "?" off by up to half of `err_m` (a fixed scatter of his name and the time); shots older than
    /// `keep_s` go.
    pub fn update(&mut self, b: &Battle, inf: &Infantry, seen: &SeenMen, hear_m: f32, err_m: f32, keep_s: f32) {
        let ours: Vec<Vec2> = inf.squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter()).filter(|m| m.afoot()).map(|m| m.pos).collect();
        for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider) {
            for (i, m) in q.soldiers.iter().enumerate() {
                let ago = b.fired_ago(s, i);
                if !ago.is_finite() {
                    continue;
                }
                let t = b.t - ago;
                if self.last.get(&(s, i)).is_some_and(|&l| t <= l + 1e-4) {
                    continue;
                }
                self.last.insert((s, i), t);
                if seen.sees(s, i) || !ours.iter().any(|o| o.distance(m.pos) <= hear_m) {
                    continue;
                }
                let k = (s * 131 + i * 31) as f32 + t * 7.0;
                let off = Vec2::new((k * 12.9898).sin(), (k * 78.233).cos()) * err_m * 0.5;
                self.list.retain(|h| h.by != (s, i));
                self.list.push(HeardShot { at: m.pos + off, err_m, t, by: (s, i) });
            }
        }
        self.list.retain(|h| b.t - h.t < keep_s);
    }
}

/// Key T and the cones' button turn the raiders' cones on and off (interface v03).
pub fn toggle_cones(keys: Res<ButtonInput<KeyCode>>, ui: Option<ResMut<UiState>>, mut show: ResMut<ShowCones>) {
    let clicked = ui.is_some_and(|mut ui| std::mem::take(&mut ui.want_cones));
    if keys.just_pressed(KeyCode::KeyT) || clicked {
        show.0 = !show.0;
    }
}

/// Each frame: the ghosts and the shots heard brought up to date, on the fight's clock.
pub fn track_sight(cfg: Res<GameConfig>, battle: Option<Res<Battle>>, inf: Option<Res<Infantry>>, seen: Res<SeenMen>, mut ghosts: ResMut<Ghosts>, mut heard: ResMut<Heard>) {
    let (Some(b), Some(inf)) = (battle, inf) else { return };
    let v = &cfg.ai_view;
    ghosts.update(&inf, &seen, b.t, v.ghost_s);
    let (hear_m, err_m) = cfg.ai.hearing(NoiseKind::Rifle);
    heard.update(&b, &inf, &seen, hear_m, err_m, v.heard_s);
}

/// The plane facing the camera, for circles drawn upright.
fn facing(right: Vec3, up: Vec3) -> Quat {
    Quat::from_mat3(&Mat3::from_cols(right, up, right.cross(up)))
}

/// How far above the point over the head the eye's cell starts: its lowest drawn row (28 of 32, wide open) plus a
/// 10 px gap, so it clears the role icon and its frame under it.
const EYE_FOOT_PX: f32 = 38.0;

/// Which frame of the director's eye (0 shut … 4 wide open) shows a counter at `m` (0-1): a step every 25 %.
pub fn eye_frame(m: f32) -> usize {
    ((m * 4.0).floor() as i32).clamp(0, 4) as usize
}

/// The eye, the arc and the line over each of ours; the cones of the raiders seen; the ghosts and the "?" heard; the
/// sound when a counter reaches 100.
#[allow(clippy::too_many_arguments)]
pub fn draw_notice(
    cfg: Res<GameConfig>,
    lay: Res<UiLayout>,
    (show, debug): (Res<ShowCones>, Res<AiDebug>),
    (battle, inf, seen): (Option<Res<Battle>>, Option<Res<Infantry>>, Res<SeenMen>),
    (ghosts, heard): (Res<Ghosts>, Res<Heard>),
    map: Res<VoxelMap>,
    tanks: Query<&Tank>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut marks: Option<ResMut<MiniMarks>>,
    mut sfx: MessageWriter<Sfx>,
    mut spotted: Local<HashMap<Option<usize>, bool>>,
    (mut gizmos, mut paint): (Gizmos, ResMut<crate::presentation::paint::Paint>),
    (vt, screen, mission): (Res<Time<Virtual>>, Res<crate::presentation::interface::Screen>, Option<Res<crate::systems::mission::Mission>>),
) {
    let (Some(b), Some(inf)) = (battle, inf) else { return };
    let Ok((camera, cam)) = cams.single() else { return };
    let (right, up) = (cam.right().as_vec3(), cam.up().as_vec3());
    let (v, ai, pal) = (&cfg.ai_view, &cfg.ai, &lay.pal);
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let cmd = crate::presentation::hud::command_mode(&vt, *screen, mission.as_deref());
    let ground = |p: Vec2| crate::systems::infantry::ground_y(&map, p) + 0.12;
    // our squads and the tank: where each stands, where its eye goes
    let mut over: Vec<(TargetId, Vec2, Vec3)> = Vec::new();
    for (si, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player) {
        if let Some(m) = q.soldiers.iter().find(|m| m.afoot()) {
            over.push((TargetId::Squad(si), m.pos, Vec3::new(m.pos.x, m.y + v.symbol_y_m, m.pos.y)));
        }
    }
    if let Ok(t) = tanks.single()
        && b.tank_hp > 0.0
    {
        over.push((TargetId::Tank, t.pos, Vec3::new(t.pos.x, t.y + v.symbol_y_m + 1.0, t.pos.y)));
    }
    let mut watched: Vec<(usize, usize)> = Vec::new();
    for &(t, pos, at) in &over {
        // whether each of ours was at 100 last frame, by squad (None: the tank)
        let key = match t {
            TargetId::Squad(s) => Some(s),
            TargetId::Tank => None,
        };
        let Some(mk) = mark(&b, &inf, &seen, t, pos) else {
            spotted.insert(key, false);
            continue;
        };
        let m = mk.m / 100.0;
        let full = m >= 1.0;
        let col = if full { pal.spotted } else { pal.notice };
        // the sound once, when it reaches 100
        let was = spotted.insert(key, full).unwrap_or(false);
        if full && !was {
            sfx.write(Sfx::ui(SfxKind::Spotted));
        }
        // the eye: the director's drawing (Eye_Detection, five 32 px frames, shut to wide open), its drawn foot on the
        // point over the head so it clears the role icons under it; it opens a step every 25 %, and turns red at 100
        // over a squad it stands beside the squad's sign, right of its suppression bar, so the two never overlap
        let f = eye_frame(m) as f32 * 32.0;
        let tint = if full { pal.spotted } else { Color::WHITE };
        let cell = match t {
            TargetId::Squad(s) => inf.squads.get(s).and_then(crate::presentation::hud::sign_anchor).and_then(|a| crate::presentation::interface::to_screen(camera, cam, a, paint.scale)).map(|p| {
                let sg = &lay.l.sign;
                let lifted = cmd || inf.selected == Some(s);
                let r = crate::presentation::hud::sign_box(p, sg, lifted);
                Vec2::new(r.max.x + sg.gap + sg.step + 3.0, r.center().y - 16.0)
            }),
            TargetId::Tank => crate::presentation::interface::to_screen(camera, cam, at, paint.scale).map(|sp| Vec2::new(sp.x - 16.0, sp.y - EYE_FOOT_PX)),
        };
        if let Some(c) = cell {
            paint.v01_sprite("Eye_Detection", Some(Rect::new(f, 0.0, f + 32.0, 32.0)), c.x, c.y, 32.0, 32.0, tint);
        }
        // the arc toward the watcher, on the ground round the squad
        if let Some(g) = mk.arc {
            let r = 2.5;
            let half = v.notice_arc_deg.to_radians() * 0.5;
            let y = ground(pos) + 0.1;
            let pts: Vec<Vec3> = (0..=8)
                .map(|k| {
                    let a = g - half + 2.0 * half * k as f32 / 8.0;
                    Vec3::new(pos.x + a.sin() * r, y, pos.y + a.cos() * r)
                })
                .collect();
            gizmos.linestrip(pts, col);
        }
        // the line to him, when he is seen
        if let (true, Some((ws, wi))) = (mk.line, mk.watcher)
            && let Some(w) = inf.squads.get(ws).and_then(|q| q.soldiers.get(wi))
        {
            gizmos.line(Vec3::new(pos.x, ground(pos) + 1.0, pos.y), Vec3::new(w.pos.x, w.y + 1.0, w.pos.y), col.with_alpha(0.7));
            watched.push((ws, wi));
        }
    }
    // the cones of the raiders seen (F3 draws all of them its own way)
    let ours: Vec<Vec2> = over.iter().map(|o| o.1).collect();
    for (k, band) in b.bands.iter().enumerate() {
        let shown = band_seen(&b, &inf, &seen, k);
        if !man_cone(shown, true, false, debug.0) {
            continue;
        }
        let Some(q) = inf.squads.get(band.squad) else { continue };
        let n = q.soldiers.len().max(1);
        for (i, m) in q.soldiers.iter().enumerate().filter(|(i, m)| m.alive() && seen.sees(band.squad, *i) && man_cone(shown, show.0, watched.contains(&(band.squad, *i)), debug.0)) {
            let look = look_of(band.state, band.post, m.moving());
            let g = gaze(ai, look, m.heading, band.contact.map(|c| c.at - m.pos), b.t, i as f32 / n as f32);
            let w = fov(ai, look);
            let near = ours.iter().map(|o| o.distance(m.pos)).fold(f32::INFINITY, f32::min);
            let alpha = cone_alpha(near, ai.sight_m, v.cone_full_k, v.cone_dim);
            let col = if watched.contains(&(band.squad, i)) { pal.notice } else { pal.cone };
            let col = col.with_alpha(col.alpha() * alpha);
            let eye = Vec3::new(m.pos.x, m.y + 0.3, m.pos.y);
            let dir = |a: f32| Vec3::new(a.sin(), 0.0, a.cos()) * ai.sight_m;
            if w < std::f32::consts::TAU - 1e-3 {
                for side in [-0.5f32, 0.5] {
                    gizmos.line(eye, eye + dir(g + w * side), col);
                }
            }
            let steps = 16;
            for j in 0..steps {
                let (a0, a1) = (g - w * 0.5 + w * j as f32 / steps as f32, g - w * 0.5 + w * (j + 1) as f32 / steps as f32);
                gizmos.line(eye + dir(a0), eye + dir(a1), col);
            }
        }
    }
    // the radios (P7): over a runner seen, two chevrons toward the radio he runs to
    for mk in radio_marks(&b, &inf, &seen, ai.perception.report_s) {
        match mk {
            // the antenna is the director's sprite now, drawn with the bands' signs (ai_view.rs `draw_ai`)
            RadioMark::Antenna { .. } => {}
            RadioMark::Runner { at, to } => {
                let d = (to - at.xz()).normalize_or(Vec2::Y);
                let (f, s) = (Vec3::new(d.x, 0.0, d.y) * 0.35, Vec3::new(-d.y, 0.0, d.x) * 0.3);
                for k in 0..2 {
                    let c = at + Vec3::Y * 0.3 + f * k as f32;
                    gizmos.line(c - f * 0.5 + s, c + f * 0.5, pal.notice);
                    gizmos.line(c - f * 0.5 - s, c + f * 0.5, pal.notice);
                }
            }
        }
    }
    // the ghosts: a grey man standing where he was last seen, fading
    for g in &ghosts.list {
        let a = Ghosts::alpha(g, b.t, v.ghost_s);
        let col = pal.ghost.with_alpha(pal.ghost.alpha() * a);
        let foot = Vec3::new(g.at.x, g.y, g.at.y);
        let hip = foot + Vec3::Y * 0.9;
        let head = foot + Vec3::Y * 1.6;
        gizmos.line(foot + right * 0.25, hip, col);
        gizmos.line(foot - right * 0.25, hip, col);
        gizmos.line(hip, head - Vec3::Y * 0.25, col);
        gizmos.line(head - Vec3::Y * 0.6 - right * 0.35, head - Vec3::Y * 0.6 + right * 0.35, col);
        gizmos.circle(Isometry3d::new(head, facing(right, up)), 0.22, col);
        if let Some(mk) = marks.as_mut() {
            mk.next.push(MiniMark::Dot { at: g.at, r: 1.5, col });
        }
    }
    // the shots heard: a "?" over the guess and its error circle
    for h in &heard.list {
        let y = ground(h.at);
        gizmos.circle(Isometry3d::new(Vec3::new(h.at.x, y, h.at.y), flat), h.err_m.max(0.6), pal.noise);
        let at = Vec3::new(h.at.x, y + 2.0, h.at.y);
        let p = |x: f32, yy: f32| at + right * x * 0.8 + up * yy * 0.8;
        let arc: Vec<Vec3> = (0..=8)
            .map(|k| {
                let a = std::f32::consts::PI * (1.0 - k as f32 / 8.0 * 1.3);
                p(a.cos() * 0.3, 0.75 + a.sin() * 0.25)
            })
            .collect();
        gizmos.linestrip(arc, pal.noise);
        gizmos.line(p(0.0, 0.5), p(0.0, 0.3), pal.noise);
        gizmos.line(p(0.0, 0.12), p(0.0, 0.0), pal.noise);
        if let Some(mk) = marks.as_mut() {
            mk.next.push(MiniMark::Tag { at: h.at, text: "?", col: pal.noise });
        }
    }
    // the places the tank's radio intercepted (P11): an error circle, its own colour, fading with the report's keep
    let tap = pal.notice;
    for i in &b.intercepts {
        let a = (1.0 - (b.t - i.t) / cfg.ai.perception.report_keep_s.max(1e-3)).clamp(0.0, 1.0);
        let col = tap.with_alpha(tap.alpha() * a);
        gizmos.circle(Isometry3d::new(Vec3::new(i.at.x, ground(i.at), i.at.y), flat), i.err_m, col);
        if let Some(mk) = marks.as_mut() {
            mk.next.push(MiniMark::Ring { at: i.at, r: i.err_m, col });
        }
    }
}

#[cfg(test)]
mod eye_tests {
    #[test]
    fn the_eye_opens_a_step_every_quarter_and_stays_wide_at_100() {
        let f: Vec<usize> = [0.0, 0.24, 0.25, 0.5, 0.74, 0.75, 0.99, 1.0, 1.3].iter().map(|&m| super::eye_frame(m)).collect();
        assert_eq!(f, vec![0, 0, 1, 2, 2, 3, 3, 4, 4]);
    }
}
