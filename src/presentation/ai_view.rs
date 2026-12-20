//! The Horde's perception on screen (design/enemy-ai.md A1, §9): the symbol over each band's leader — a yellow `?`
//! suspicious, a red `!` engaged, a red `?` searching, a white arrow falling back — and, with F3 (a development
//! panel), each band's spheres: its sight and the cone of each man at ease, the quiet foe's notice ring, the reach of
//! the gun, the coax and the engine, its leash round its route, the contact it knows with its error, the Horde's
//! board. Then `--ai <folder>`: the run that walks a band through its states and keeps a screenshot of each.

use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    config::GameConfig,
    core::RunMode,
    presentation::camera::RtsCamera,
    systems::{
        ai::{BandState, NoiseKind, fov, gaze, look_of},
        combat::{Battle, TargetId},
        infantry::{Infantry, OrderKind, OrderRequest, Pace, Side, SquadOrders},
        mission::Mission,
        tank::Tank,
    },
    world::VoxelMap,
};

/// How the symbols and spheres are drawn, `[ai_view]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AiViewCfg {
    /// The symbol's height over the leader's feet and its size, metres: no longer read since the signs stand over
    /// each figure as drawn (unit_marks.rs, 2026-12-20); kept for the config files running games still read.
    pub symbol_y_m: f32,
    /// See `symbol_y_m`.
    pub symbol_m: f32,
    /// A man's suppression bar: its height over his feet and its length at 100, metres.
    pub bar_y_m: f32,
    /// See `bar_y_m`.
    pub bar_m: f32,
    /// A raider lost from sight leaves a ghost this many seconds (design/percezione-informazione.md §7,
    /// [`super::notice_view::Ghosts`]).
    pub ghost_s: f32,
    /// An unseen shot heard leaves its "?" this many seconds ([`super::notice_view::Heard`]).
    pub heard_s: f32,
    /// The arc round one of ours toward whoever notices it, degrees.
    pub notice_arc_deg: f32,
    /// A seen raider's cone is drawn full within this many times his sight of the nearest of ours ...
    pub cone_full_k: f32,
    /// ... and this strong (0 to 1) farther out.
    pub cone_dim: f32,
}

/// The automatic run of A1 (`--ai <folder>`), `[ai_run]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AiRunCfg {
    /// Real seconds before it starts (the map drawn, the camera settled).
    pub start_s: f32,
    /// The gun is fired this far from the band, metres (within `[ai] hear_gun_m`).
    pub noise_m: f32,
    /// The camera's distance and yaw, metres and degrees.
    pub cam_dist_m: f32,
    /// See `cam_dist_m`.
    pub cam_yaw_deg: f32,
    /// Game seconds after a state is reached that its screenshot is taken.
    pub shot_s: f32,
    /// Game seconds a state may take to come before the run fails.
    pub timeout_s: f32,
    /// A3: the camera's distance for the suppression, the retreat and the regroup, metres (close, to read the bars).
    pub a3_cam_dist_m: f32,
    /// A3: how many shells the tank fires at the band, `sup_shot_s` apart ...
    pub blasts: u32,
    /// ... each landing this far from the band's centre, toward the tank, metres ...
    pub blast_m: f32,
    /// ... with this radius, metres, and no damage.
    pub blast_r_m: f32,
    /// A3: game seconds between the shells, and from the last one to the screenshot (before the meters recover).
    pub sup_shot_s: f32,
    /// A4: our squad set this far from a band, on the tank's side, holding its fire, metres.
    pub a4_ours_m: f32,
    /// A4: the camera's distance, metres.
    pub a4_cam_dist_m: f32,
    /// The sniper on "Seguimi" out of a fight: game seconds before his post is looked at.
    pub sniper_post_s: f32,
    /// A4: the hit from the flank must come within this many game seconds of the fix.
    pub a4_flank_max_s: f32,
    /// The run's seed, the same world every time (0: `[sim] seed`, a fresh one).
    pub seed: u64,
}

/// The F3 panel is on.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiDebug(pub bool);

/// The F11 view of the buildings' elements is on (production/piano-correzioni-collaudo.md A1).
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElemDebug(pub bool);

/// F11 turns the elements' view on and off.
pub fn toggle_elem_debug(keys: Res<ButtonInput<KeyCode>>, mut debug: ResMut<ElemDebug>) {
    if keys.just_pressed(KeyCode::F11) {
        debug.0 = !debug.0;
    }
}

/// With F11 on, every element of every house standing as a box: grey the foundation, its colour by its use (green
/// at half its capacity, yellow nearer, red at the limit), the gone left out.
pub fn draw_elements(debug: Res<ElemDebug>, d: Option<Res<crate::systems::destruction::Destruction>>, map: Option<Res<crate::world::VoxelMap>>, mut gizmos: Gizmos) {
    let (true, Some(d), Some(map)) = (debug.0, d, map) else { return };
    let vm = map.voxel_m;
    for s in &d.col.zones.list {
        let (Some(bill), Some(plan)) = (s.bill.as_deref(), s.zone.plan.as_deref()) else { continue };
        let r = crate::world::elements::Reader::new(plan);
        for e in 0..bill.at0.n.len() {
            if bill.at0.n[e] == 0 {
                continue;
            }
            let u = s.elem_util.get(e).copied().unwrap_or(0.5);
            if u <= 0.0 && e != 0 {
                continue;
            }
            let (lo, hi) = (bill.at0.lo[e].as_vec3() * vm, bill.at0.hi[e].as_vec3() * vm);
            let kind = plan.kind(e as u32, r.pil.len()).0;
            let col = if kind == crate::world::elements::Kind::Foundation {
                Color::srgb(0.5, 0.5, 0.5)
            } else {
                let k = ((u - 0.5) / 0.5).clamp(0.0, 1.0);
                Color::srgb(0.2 + 0.8 * k, 0.9 - 0.7 * k, 0.2)
            };
            let c = (lo + hi) * 0.5;
            gizmos.cube(Transform::from_translation(c).with_scale((hi - lo - Vec3::splat(0.04)).max(Vec3::splat(0.05))), col);
        }
    }
}

/// F10 turns the spheres on and off (F1-F4 are the squads', interface v03).
pub fn toggle_ai_debug(keys: Res<ButtonInput<KeyCode>>, mut debug: ResMut<AiDebug>) {
    if keys.just_pressed(KeyCode::F10) {
        debug.0 = !debug.0;
    }
}

/// A band's sign, the director's 16 x 16 icon (design/icone-unita-16.md): `indaga` («?» yellow) suspicious,
/// `indaga_cerca` (the same red) searching (and a shot heard), `allerta` («!») engaged, `ritirata` retreating turned
/// toward where he flees, `inchiodato` when he is pinned; the white flag, `resa`, once the band surrendered and while it
/// is led away; nothing calm. The icon's name and its turn, radians.
fn band_icon(p: &crate::presentation::paint::Paint, camera: &Camera, cam: &GlobalTransform, band: &crate::systems::combat::Band, lead: &crate::systems::infantry::Soldier, pinned: f32) -> Option<(&'static str, f32)> {
    if band.yielded.is_some_and(|y| y.leaving != Some(false)) {
        return Some(("resa", 0.0));
    }
    let state = band.state;
    if state != BandState::Calm && lead.sup >= pinned {
        return Some(("inchiodato", 0.0));
    }
    Some(match state {
        BandState::Calm => return None,
        BandState::Suspicious => ("indaga", 0.0),
        BandState::Searching => ("indaga_cerca", 0.0),
        BandState::Engaged => ("allerta", 0.0),
        BandState::Retreating => {
            // the drawn arrow points left; turned to the screen's way from him to the end of his path
            let rot = lead
                .path
                .back()
                .filter(|to| to.distance(lead.pos) > 0.5)
                .and_then(|to| {
                    let y = lead.y + 1.0;
                    let far = crate::presentation::interface::to_screen(camera, cam, Vec3::new(to.x, y, to.y), p.scale)?;
                    let here = crate::presentation::interface::to_screen(camera, cam, Vec3::new(lead.pos.x, y, lead.pos.y), p.scale)?;
                    let d = far - here;
                    (d.length() > 1.0).then(|| d.y.atan2(d.x) - std::f32::consts::PI)
                })
                .unwrap_or(0.0);
            ("ritirata", rot)
        }
    })
}

/// While one of ours stands by a band that surrendered, how much of the taking time has passed (`k`, 0-1): a white bar
/// on a dark ground in `r`, under its leader's health bar (the director, 2026-12-20: «una barra a parte, bianca, sotto
/// la barra della salute»).
fn taking_bar(p: &mut crate::presentation::paint::Paint, r: Rect, k: f32) {
    p.fill_rect(r.min.x - 1.0, r.min.y - 1.0, r.width() + 2.0, r.height() + 2.0, Color::srgb(0.1, 0.1, 0.12));
    p.fill_rect(r.min.x, r.min.y, (r.width() * k.clamp(0.0, 1.0)).round(), r.height(), Color::WHITE);
}

/// Each band's symbol over its leader (its first living man) and the fan of its blind fire, while one of its men is
/// seen (design/percezione-informazione.md §6.3 F6); with F3, of every band, and its spheres.
#[allow(clippy::too_many_arguments)]
pub fn draw_ai(
    cfg: Res<GameConfig>,
    debug: Res<AiDebug>,
    seen: Option<Res<crate::presentation::interface::SeenMen>>,
    battle: Option<Res<Battle>>,
    inf: Option<Res<Infantry>>,
    map: Res<VoxelMap>,
    tanks: Query<&Tank>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut gizmos: Gizmos,
    (mut paint, real): (ResMut<crate::presentation::paint::Paint>, Res<Time<Real>>),
    (fig_size, lay, vols): (Option<Res<crate::presentation::aids::BigFigures>>, Res<crate::presentation::ui_layout::UiLayout>, Option<Res<crate::presentation::unit_marks::Volumes>>),
    (vt, screen, mission): (Res<Time<Virtual>>, Option<Res<crate::presentation::interface::Screen>>, Option<Res<crate::systems::mission::Mission>>),
) {
    let (Some(b), Some(inf)) = (battle, inf) else { return };
    let Ok((camera, cam)) = cams.single() else { return };
    let mk = crate::presentation::unit_marks::Marker::new(camera, cam, paint.scale, &cfg, vols.as_deref(), fig_size.as_deref(), lay.l.marks.gap);
    let (right, up) = (cam.right().as_vec3(), cam.up().as_vec3());
    // With F3 (the JS drew them only in its debug view): over every man under fire, ours and theirs (§9), his meter,
    // yellow suppressed, red pinned.
    let sc = &cfg.ai.sup;
    for m in inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| debug.0 && m.alive() && m.sup > 1.0) {
        let a = Vec3::new(m.pos.x, m.y + cfg.ai_view.bar_y_m, m.pos.y) - right * cfg.ai_view.bar_m * 0.5;
        let col = match sc.level(m.sup) {
            crate::systems::ai::SupLevel::Pinned => Color::srgb(1.0, 0.2, 0.15),
            crate::systems::ai::SupLevel::Suppressed => Color::srgb(1.0, 0.8, 0.1),
            crate::systems::ai::SupLevel::Normal => Color::srgba(0.9, 0.9, 0.9, 0.6),
        };
        gizmos.line(a, a + right * cfg.ai_view.bar_m * (m.sup / 100.0), col);
        gizmos.line(a + up * 0.03, a + up * 0.03 + right * cfg.ai_view.bar_m * (m.sup / 100.0), col);
    }
    let ai = &cfg.ai;
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let ground = |p: Vec2| crate::systems::infantry::ground_y(&map, p) + 0.12;
    let ring = |g: &mut Gizmos, c: Vec2, y: f32, r: f32, col: Color| {
        g.circle(Isometry3d::new(Vec3::new(c.x, y, c.y), flat), r, col);
    };
    let all = crate::presentation::interface::SeenMen::default();
    let seen = seen.as_deref().unwrap_or(&all);
    // each band's leader and whether his sign shows (seen, and not calm or surrendered)
    let lead_of = |k: usize, band: &crate::systems::combat::Band| -> Option<(usize, usize, bool)> {
        let squad = inf.squads.get(band.squad)?;
        let i = squad.soldiers.get(band.leader).filter(|m| m.alive()).map(|_| band.leader).or_else(|| squad.soldiers.iter().position(|m| m.alive()))?;
        let shows = crate::presentation::notice_view::band_draw(crate::presentation::notice_view::band_seen(&b, &inf, seen, k), false, debug.0).symbol;
        let sign = band.state != BandState::Calm || band.yielded.is_some_and(|y| y.leaving != Some(false));
        Some((band.squad, i, shows && sign))
    };
    let signed: Vec<(usize, usize)> = b.bands.iter().enumerate().filter_map(|(k, band)| lead_of(k, band)).filter(|l| l.2).map(|l| (l.0, l.1)).collect();
    // a raider's row over his figure (the director, 2026-12-20: the states in a row, right of the type): his type's icon
    // first in the tactical pause (hud.rs `draw_world_marks` draws it), his band's sign when he leads it, his radio
    let mc = &lay.l.marks;
    let cmd = screen.as_deref().is_some_and(|sc| crate::presentation::hud::command_mode(&vt, *sc, mission.as_deref()));
    let typed = |m: &crate::systems::infantry::Soldier| cmd && cfg.role.get(m.role).and_then(|r| crate::presentation::unit_marks::type_icon(&r.id)).is_some();
    let slot = |f: crate::presentation::unit_marks::Figure, row: &[crate::presentation::unit_marks::Status], of: crate::presentation::unit_marks::Status| -> Option<Rect> {
        let k = row.iter().position(|s| *s == of)?;
        f.row(mk.gap, mc.icon_gap, &vec![mc.icon; row.len()]).get(k).copied()
    };
    // the radio men seen (P7): `radio_0` while he only carries the radio, its waves going round (radio_0-3, a frame
    // each 100 ms) while he sends
    let mut radio_men: Vec<(usize, usize)> = Vec::new();
    for rm in crate::presentation::notice_view::radio_marks(&b, &inf, seen, ai.perception.report_s) {
        let crate::presentation::notice_view::RadioMark::Antenna { at, progress } = rm else { continue };
        let feet = crate::presentation::notice_view::radio_feet(at);
        let man = inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider).find_map(|(si, q)| q.soldiers.iter().position(|m| m.alive() && m.pos.distance(feet.xz()) < 0.01).map(|mi| (si, mi)));
        let (fig, row) = match man {
            Some((si, mi)) => {
                radio_men.push((si, mi));
                let m = &inf.squads[si].soldiers[mi];
                let band = signed.contains(&(si, mi)).then_some(crate::presentation::unit_marks::Status::Band);
                (mk.man(si, mi, m), crate::presentation::unit_marks::raider_row(typed(m), band, true, mc.row_max))
            }
            None => (mk.volume(crate::presentation::unit_marks::Volume::upright(feet, mk.man_h(), mk.ic.body_r_m * mk.k), feet), vec![crate::presentation::unit_marks::Status::Radio]),
        };
        let Some(r) = fig.and_then(|f| slot(f, &row, crate::presentation::unit_marks::Status::Radio)) else { continue };
        let frame = if progress.is_some() { (real.elapsed_secs() * 10.0) as u32 % 4 } else { 0 };
        crate::presentation::unit_marks::draw_icon(&mut paint, ["radio_0", "radio_1", "radio_2", "radio_3"][frame as usize], r);
    }
    for (k, band) in b.bands.iter().enumerate() {
        let Some(squad) = inf.squads.get(band.squad) else { continue };
        let Some((lead_i, lead)) = squad.soldiers.get(band.leader).filter(|m| m.alive()).map(|m| (band.leader, m)).or_else(|| squad.soldiers.iter().enumerate().find(|(_, m)| m.alive())) else { continue };
        let shows = crate::presentation::notice_view::band_draw(crate::presentation::notice_view::band_seen(&b, &inf, seen, k), false, debug.0);
        // the band's sign in the leader's row, over his figure as drawn, right of his type's icon (the director,
        // 2026-12-20: every sign over the head, in a row); while one of ours takes a band that surrendered, the
        // taking's white bar under the leader's health bar
        if shows.symbol
            && let Some(f) = mk.man(band.squad, lead_i, lead)
            && let Some((name, rot)) = band_icon(&paint, camera, cam, band, lead, ai.sup.pinned)
        {
            use crate::presentation::unit_marks::Status;
            let of = if name == "resa" { Status::Yielded } else { Status::Band };
            let row = crate::presentation::unit_marks::raider_row(typed(lead), Some(of), radio_men.contains(&(band.squad, lead_i)), mc.row_max);
            if let Some(r) = slot(f, &row, of) {
                if rot == 0.0 {
                    crate::presentation::unit_marks::draw_icon(&mut paint, name, r);
                } else {
                    paint.v01_sprite_turned(&format!("icone16/{name}"), r.min.x, r.min.y, r.width(), r.height(), Color::WHITE, rot);
                }
            }
            if let Some(y) = band.yielded
                && y.leaving.is_none()
                && y.held_s > 0.0
            {
                let health = f.bar(mc.gap, mc.man_bar.w, mc.man_bar.h);
                taking_bar(&mut paint, mc.take_under(health), y.held_s / ai.command.surrender_take_s.max(0.01));
            }
        }
        // A4 (§9): the manoeuvre's way to its flank point, a red dashed arrow, once our men have seen it move (always
        // with F3); the fire base's blind fire, an orange fan on the area it keeps down.
        let centre = |ix: &[usize]| -> Option<Vec2> {
            let alive: Vec<Vec2> = ix.iter().filter_map(|&i| squad.soldiers.get(i)).filter(|m| m.alive()).map(|m| m.pos).collect();
            (!alive.is_empty()).then(|| alive.iter().sum::<Vec2>() / alive.len() as f32)
        };
        if let Some(p) = &band.plan
            && let (Some(pt), Some(from)) = (p.pt, centre(&p.man))
            && p.phase != crate::systems::ai::Phase::Fix
            && (p.said || debug.0)
        {
            let red = Color::srgb(1.0, 0.2, 0.15);
            let (a, z) = (Vec3::new(from.x, ground(from) + 0.3, from.y), Vec3::new(pt.at.x, ground(pt.at) + 0.3, pt.at.y));
            let n = (a.distance(z) / 1.5).ceil().max(1.0) as usize;
            for k in (0..n).step_by(2) {
                gizmos.line(a.lerp(z, k as f32 / n as f32), a.lerp(z, ((k + 1) as f32 / n as f32).min(1.0)), red);
            }
            let dir = (z - a).normalize_or_zero();
            let side = Vec3::new(-dir.z, 0.0, dir.x);
            gizmos.line(z, z - dir * 1.5 + side * 0.8, red);
            gizmos.line(z, z - dir * 1.5 - side * 0.8, red);
        }
        if let (true, Some((to, t)), Some(p)) = (shows.fan, band.fan, &band.plan)
            && b.t - t <= 1.5
            && let Some(from) = centre(&p.base)
        {
            let orange = Color::srgb(1.0, 0.6, 0.1);
            let r = ai.doctrine.area_r_m;
            let a = Vec3::new(from.x, ground(from) + 0.3, from.y);
            let dir = (to - from).normalize_or(Vec2::Y);
            for s in [-1.0f32, 1.0] {
                let e = to + Vec2::new(-dir.y, dir.x) * r * s;
                gizmos.line(a, Vec3::new(e.x, ground(e) + 0.3, e.y), orange);
            }
            ring(&mut gizmos, to, ground(to), r, orange);
        }
        if debug.0 && let Some(pt) = band.plan.as_ref().and_then(|p| p.pt) {
            ring(&mut gizmos, pt.at, ground(pt.at), ai.doctrine.there_m, Color::srgb(1.0, 0.35, 0.3));
        }
        if !debug.0 {
            continue;
        }
        let y = lead.y + 0.12;
        ring(&mut gizmos, lead.pos, y, ai.sight_m, Color::srgba(1.0, 1.0, 1.0, 0.8));
        for (kind, col) in [
            (NoiseKind::Gun, Color::srgba(1.0, 0.5, 0.1, 0.6)),
            (NoiseKind::Mg, Color::srgba(1.0, 0.7, 0.4, 0.6)),
            (NoiseKind::Engine, Color::srgba(0.7, 0.7, 0.7, 0.6)),
            (NoiseKind::Dust, Color::srgba(0.85, 0.7, 0.45, 0.6)),
        ] {
            ring(&mut gizmos, lead.pos, y, ai.hearing(kind).0, col);
        }
        // Each man's cone as his band's state makes it (design/percezione-informazione.md §2.1): its two edges and the
        // arc at the end of his sight; the touch ring round him.
        let n = squad.soldiers.len().max(1);
        for (i, m) in squad.soldiers.iter().enumerate().filter(|(_, m)| m.alive()) {
            let look = look_of(band.state, band.post, m.moving());
            let g = gaze(ai, look, m.heading, band.contact.map(|c| c.at - m.pos), b.t, i as f32 / n as f32);
            let w = fov(ai, look);
            let eye = Vec3::new(m.pos.x, m.y + 0.3, m.pos.y);
            let col = Color::srgba(1.0, 1.0, 1.0, 0.45);
            let dir = |a: f32| Vec3::new(a.sin(), 0.0, a.cos()) * ai.sight_m;
            for side in [-0.5f32, 0.5] {
                gizmos.line(eye, eye + dir(g + w * side), col);
            }
            let k = 12;
            for j in 0..k {
                let (a0, a1) = (g - w * 0.5 + w * j as f32 / k as f32, g - w * 0.5 + w * (j + 1) as f32 / k as f32);
                gizmos.line(eye + dir(a0), eye + dir(a1), col);
            }
            ring(&mut gizmos, m.pos, m.y + 0.12, ai.perception.touch_m, Color::srgba(1.0, 1.0, 1.0, 0.25));
        }
        // The route and its leash.
        if let Some(l) = band.post.leash(ai) {
            let col = Color::srgba(0.4, 0.8, 1.0, 0.7);
            for (k, wp) in band.wps.iter().enumerate() {
                ring(&mut gizmos, *wp, ground(*wp), l, col);
                if let Some(next) = band.wps.get((k + 1) % band.wps.len()).filter(|_| band.wps.len() > 1) {
                    gizmos.line(Vec3::new(wp.x, ground(*wp), wp.y), Vec3::new(next.x, ground(*next), next.y), col);
                }
            }
        }
        // The contact, with its error.
        if let Some(c) = band.contact {
            let col = if c.seen { Color::srgb(1.0, 0.2, 0.2) } else { Color::srgb(1.0, 0.85, 0.15) };
            let at = Vec3::new(c.at.x, ground(c.at), c.at.y);
            gizmos.line(at - Vec3::X, at + Vec3::X, col);
            gizmos.line(at - Vec3::Z, at + Vec3::Z, col);
            ring(&mut gizmos, c.at, at.y, c.err_m.max(0.6), col);
            gizmos.line(Vec3::new(lead.pos.x, y, lead.pos.y), at, col.with_alpha(0.5));
        }
    }
    if debug.0 {
        for c in &b.board {
            let at = Vec3::new(c.at.x, ground(c.at) + 0.2, c.at.y);
            gizmos.circle(Isometry3d::new(at, flat), 1.2, Color::srgb(0.8, 0.4, 1.0));
        }
        // Where the tank really is, to compare with what the bands believe.
        if let Ok(t) = tanks.single() {
            gizmos.circle(Isometry3d::new(Vec3::new(t.pos.x, t.y + 0.15, t.pos.y), flat), 2.5, Color::srgb(0.3, 1.0, 0.4));
        }
    }
}

/// Where the A1 run is.
#[derive(Default)]
pub struct AiRun {
    phase: u8,
    t0: f32,
    shot: bool,
    exit_at: u32,
    pass: bool,
    times: Vec<f32>,
    wedge_done: bool,
    shells: u32,
    fix_t: Option<f32>,
    /// P1's cones: 0 not begun, 1 the march taken, 2 the first rest taken, 3 done.
    cones: u8,
    /// When the last cone photo was taken, game seconds.
    cone_t: f32,
    /// The band's post, homes and target before it was halted for the rest photos, given back after.
    camp: Option<(crate::systems::ai::Post, Vec<Vec2>, Option<Vec2>)>,
    /// P3's counter: 0 not begun, 1 our squad sent, 2 taken at notice_sus, 3 taken at 100 (the squad back), 4 the band
    /// calm again.
    count: u8,
    /// When our squad was sent, and when the counter was last printed, game seconds.
    count_t: f32,
    /// See `count_t`.
    count_print: f32,
    /// P4's veils: 0 not begun, 1 the hedge planted, 2 taken from 20 m, 3 taken from 10 m (all set back).
    veil: u8,
    /// When the hedge was planted or the tank moved, game seconds.
    veil_t: f32,
    /// The hedge's middle, and the way from the tank to it.
    veil_at: (Vec2, Vec2),
    /// Where the raiders put in the hedge stood before, and our first squad's sector: set back after.
    veil_saved: (Vec<(usize, usize, Vec2, f32)>, Option<crate::systems::orders::Sector>),
    /// A step of the run failed (the A1 and A3 steps keep `pass` for themselves).
    fail: bool,
    /// P5's legibility: 0 not begun, 1 the raider behind our squad, 2 seen, 3 the cones off, 4 the ghost, 5 waiting for
    /// calm, 6 the stealthy approach filmed, 7 waiting for calm again, 8 done.
    legible: u8,
    /// When the step began, game seconds; the next frame of the film.
    leg_t: f32,
    /// See `leg_t`.
    leg_frame: u32,
    /// Where our squad stands and the way from it to the raider behind it; the raider (squad, man) and where he stood.
    leg_at: (Vec2, Vec2),
    /// See `leg_at`.
    leg_man: Option<(usize, usize, Vec2, f32)>,
    /// P7's reports (with `RUSTLINE_AI_P7`): 0 not begun, 1 the runner on his way, 2 his report on the board, 3 the
    /// patrol with its radio watching, 4 its 30 s filmed, 9 done.
    p7: u8,
    /// See `p7`: when its step began (fight seconds), the frame filmed, the radio band put down for the runner.
    p7_t: f32,
    /// See `p7_t`.
    p7_frame: u32,
    /// See `p7_t`.
    p7_radio: Option<usize>,
    /// See `p7_t`: where the patrol was set down and the way to our squad.
    p7_at: (Vec2, Vec2),
}

/// `--ai <folder>`: first P1's cones with F3 on (design/percezione-informazione.md §12): the patrol band on the march,
/// then halted where it stands and taken at rest twice a quarter scan apart, its men's cones turned; the fight's cone
/// is taken with A1's engagement. Then P3's counter (§12): our squad sent at the walk toward the band, the band's counter
/// on it printed every half second and taken with F3 at 0, at notice_sus and at 100, the squad taken back till the band
/// is calm again. Then P4's veils (§12): a hedge planted 45 m from the tank (beyond a third of its crew's sight), three
/// raiders of the band set in it, still and silent (the raiders held still); our first squad set 20 m before it,
/// watching it (a sector), the others behind the tank; taken from 20 m (unseen), then from 10 m (seen); all set back.
/// Then the patrol band at ease (a screenshot with F3 on), then the gun fired `noise_m` from it (it is
/// suspicious), then the squad sent at it (engaged), then the squad taken away out of sight (it searches, then goes
/// back); a screenshot of each state. Before them, with `RUSTLINE_AI_P7` set (and then the run ends there), P7's
/// reports (§12): the patrol without a radio sends its runner to a band with one 55 m off (a shot of him on his way,
/// his report's arrival on the log), then with its radio again it sees our squad and its radio man is killed at the
/// sixth second: 30 s filmed, the board (F3) empty. With `RUSTLINE_AI_P5` set (and then the run ends there), P5's legibility (§12): a raider of the band 15 m behind our first
/// squad, far from the tank, watching it: noticed by him unseen (the arc, no line), then seen (the line, his cone
/// coloured), the cones off (L), and the ghost where he was last seen once our squad looks away; then 20 s of our squad
/// creeping up on the band at the slow pace, a frame every half second (`p5-avvicinamento-f*.png`). Then A3: a shell beside the band (its men suppressed, their bars up), the band's
/// morale set under `band_retreat` (it falls back to its rally point), and the regroup there (calm, holding it). It
/// exits with an error if a state does not come within `timeout_s`.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_ai_run(
    (mode, cfg, vt, frames, stats): (Res<RunMode>, Res<GameConfig>, Res<Time<Virtual>>, Res<bevy::diagnostic::FrameCount>, Res<crate::core::FrameStats>),
    real: Res<Time<Real>>,
    map: Option<Res<VoxelMap>>,
    (inf, battle, mission): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<Res<Mission>>),
    (mut orders, mut follow): (ResMut<SquadOrders>, ResMut<crate::presentation::ordermenu::Following>),
    mut debug: ResMut<AiDebug>,
    tanks: Query<&Tank>,
    (mut meshes, mut mats, mut bushes, fog): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, Option<ResMut<crate::systems::bushes::Bushes>>, Option<Res<crate::systems::fog::Fog>>),
    mut rigs: Query<&mut RtsCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    (mut show, seen): (ResMut<crate::presentation::notice_view::ShowCones>, Option<Res<crate::presentation::interface::SeenMen>>),
    mut st: Local<AiRun>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    // the showcase of the signs and P9's proof take this run's place
    if super::vetrina::on() || super::focus_run::on() {
        return;
    }
    let RunMode::Ai { dir, exit_after } = &*mode else { return };
    let (Some(map), Some(mut inf), Some(mut battle), Some(mission)) = (map, inf, battle, mission) else { return };
    let Ok(tank) = tanks.single() else { return };
    let tank = tank.clone();
    let r = &cfg.ai_run;
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    let Some(band) = battle.bands.first().cloned() else { return };
    let lead = inf.squads.get(band.squad).and_then(|s| s.soldiers.iter().find(|m| m.alive())).map(|m| m.pos);
    let mut focus = lead.unwrap_or(mission.patrol);
    // A2 first: the second band on its round, its two cores in their wedges (when the mission has one).
    let wedge = battle.bands.get(1).filter(|_| !st.wedge_done).and_then(|b| inf.squads.get(b.squad)).map(|q| {
        let alive: Vec<_> = q.soldiers.iter().filter(|m| m.alive()).collect();
        let c = alive.iter().map(|m| m.pos).sum::<Vec2>() / alive.len().max(1) as f32;
        (c, alive.iter().all(|m| m.moving()))
    });
    if let Some((c, _)) = wedge {
        focus = c;
    }
    // A3: close on the band's centre for the shells and the retreat, so each man's bar reads (the regroup, wide).
    let a3 = (5..8).contains(&st.phase);
    // A4: on our squad and the band it faces.
    let a4 = (10..15).contains(&st.phase);
    let mut look = focus;
    if a3 && let Some(q) = inf.squads.get(band.squad) {
        let alive: Vec<Vec2> = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
        if !alive.is_empty() {
            look = alive.iter().sum::<Vec2>() / alive.len() as f32;
        }
    }
    if a4 && let Some(q) = inf.squads.iter().find(|q| q.side == Side::Player) {
        let alive: Vec<Vec2> = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
        let foe = battle.bands.get(if st.phase >= 13 { 0 } else { 1 }).and_then(|b| inf.squads.get(b.squad)).and_then(|q| q.soldiers.iter().find(|m| m.alive())).map(|m| m.pos);
        if let (false, Some(f)) = (alive.is_empty(), foe) {
            look = (alive.iter().sum::<Vec2>() / alive.len() as f32).lerp(f, 0.5);
        }
    }
    // The sniper on "Seguimi": close on the tank and its squad.
    let sniper_look = st.phase >= 15;
    if sniper_look && let Some(q) = inf.squads.iter().find(|q| q.follows) {
        let alive: Vec<Vec2> = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
        look = (alive.iter().sum::<Vec2>() + tank.pos) / (alive.len() + 1) as f32;
    }
    for mut rig in &mut rigs {
        rig.focus = look;
        rig.focus_y = crate::systems::infantry::ground_y(&map, look);
        rig.dist = if a4 { r.a4_cam_dist_m } else if a3 || sniper_look { r.a3_cam_dist_m } else { r.cam_dist_m };
        rig.yaw = r.cam_yaw_deg.to_radians();
        rig.yaw_target = rig.yaw;
    }
    let g = vt.elapsed_secs();
    let (shot_s, timeout_s) = (r.shot_s, r.timeout_s);
    let state = band.state;
    let exit_after = *exit_after;
    let now_frame = frames.0;
    // Waits for `want`, then a screenshot `shot_s` later; true once taken.
    let reach = |st: &mut AiRun, commands: &mut Commands, want: BandState, name: &str| -> bool {
        if state == want && !st.shot {
            st.shot = true;
            st.times.push(g - st.t0);
            st.t0 = g;
        }
        if st.shot && g - st.t0 >= shot_s {
            shot(commands, name);
            st.shot = false;
            st.t0 = g;
            return true;
        }
        if !st.shot && g - st.t0 > timeout_s {
            eprintln!("rustline ia: lo stato {want:?} non è arrivato in {timeout_s:.0} s (la banda è {state:?})");
            st.phase = 9;
            st.exit_at = now_frame + exit_after;
        }
        false
    };
    if let Some((_, all_moving)) = wedge {
        debug.0 = true;
        if real.elapsed_secs() >= r.start_s && all_moving {
            shot(&mut commands, "porting-a2-wedge.png");
            st.wedge_done = true;
        } else if real.elapsed_secs() >= r.start_s + r.timeout_s {
            st.wedge_done = true;
        }
        return;
    }
    // A1: our squad is there to be seen, not to fight: it holds its fire (its own sense would open fire first and rout
    // the band before it could search for it).
    if (1..=3).contains(&st.phase) {
        for m in inf.squads.iter_mut().filter(|s| s.side == Side::Player).flat_map(|s| s.soldiers.iter_mut()) {
            m.cool = 1e9;
        }
    }
    if st.phase == 0 && st.cones < 3 {
        // F3 on before the first photo: its lines are drawn the frame after it is turned on
        debug.0 = true;
    }
    if st.phase == 0 && real.elapsed_secs() >= r.start_s && st.cones < 3 {
        let sq = band.squad;
        let marching = inf.squads[sq].soldiers.iter().any(|m| m.alive() && m.moving());
        let gazes = |inf: &Infantry, battle: &Battle| -> String {
            let b0 = &battle.bands[0];
            let q = &inf.squads[sq];
            let n = q.soldiers.len().max(1);
            let v: Vec<String> = q
                .soldiers
                .iter()
                .enumerate()
                .filter(|(_, m)| m.alive())
                .map(|(i, m)| {
                    let look = look_of(b0.state, b0.post, m.moving());
                    let g = gaze(&cfg.ai, look, m.heading, b0.contact.map(|c| c.at - m.pos), battle.t, i as f32 / n as f32);
                    format!("{look:?} {:.0}°/{:.0}°", g.to_degrees().rem_euclid(360.0), fov(&cfg.ai, look).to_degrees())
                })
                .collect();
            v.join(", ")
        };
        match st.cones {
            0 if marching || real.elapsed_secs() >= r.start_s + r.timeout_s => {
                if !marching {
                    eprintln!("rustline ia: coni, la pattuglia non è in marcia");
                    st.fail = true;
                }
                shot(&mut commands, "p1-coni-marcia.png");
                println!("rustline ia: coni in marcia [{}]", gazes(&inf, &battle));
                // halted where it stands: a camp at ease, each man's post his own spot
                let homes: Vec<Vec2> = inf.squads[sq].soldiers.iter().map(|m| m.pos).collect();
                let bd = &mut battle.bands[0];
                st.camp = Some((bd.post, std::mem::replace(&mut bd.homes, homes), bd.target.take()));
                bd.post = crate::systems::ai::Post::Camp;
                for m in &mut inf.squads[sq].soldiers {
                    m.path.clear();
                    m.dest = None;
                }
                (st.cone_t, st.cones) = (g, 1);
            }
            1 if g - st.cone_t >= r.shot_s => {
                shot(&mut commands, "p1-coni-riposo-a.png");
                println!("rustline ia: coni a riposo, primo istante [{}]", gazes(&inf, &battle));
                (st.cone_t, st.cones) = (g, 2);
            }
            2 if g - st.cone_t >= cfg.ai.perception.scan_rest_s * 0.25 => {
                shot(&mut commands, "p1-coni-riposo-b.png");
                println!("rustline ia: coni a riposo, {:.0} s dopo [{}]", g - st.cone_t, gazes(&inf, &battle));
                if let Some((post, homes, target)) = st.camp.take() {
                    let bd = &mut battle.bands[0];
                    (bd.post, bd.homes, bd.target) = (post, homes, target);
                }
                st.cones = 3;
            }
            _ => {}
        }
        return;
    }
    if st.phase == 0 && st.cones >= 3 && st.count < 4 {
        debug.0 = true;
        for m in inf.squads.iter_mut().filter(|s| s.side == Side::Player).flat_map(|s| s.soldiers.iter_mut()) {
            m.cool = 1e9;
        }
        let m = battle.notice_m(0, TargetId::Squad(0));
        if (1..3).contains(&st.count) && g - st.count_print >= 0.5 {
            println!("rustline ia: contatore {m:.0} a {:.1} s, la banda è {state:?}", g - st.count_t);
            st.count_print = g;
        }
        if (1..3).contains(&st.count) {
            // the camera between the band and our squad
            let ours = inf.squads.first().and_then(|q| q.soldiers.iter().find(|m| m.alive())).map_or(focus, |m| m.pos);
            for mut rig in &mut rigs {
                rig.focus = focus.lerp(ours, 0.5);
                rig.focus_y = crate::systems::infantry::ground_y(&map, rig.focus);
            }
        }
        let take_back = |inf: &mut Infantry| {
            let back = tank.pos + (tank.pos - focus).normalize_or(Vec2::Y) * 6.0;
            stand_down(inf);
            for m in inf.squads.iter_mut().filter(|s| s.side == Side::Player).flat_map(|s| s.soldiers.iter_mut()) {
                (m.pos, m.prev, m.y, m.dest) = (back, back, crate::systems::infantry::ground_y(&map, back), None);
                m.path.clear();
            }
        };
        match st.count {
            0 => {
                shot(&mut commands, "p3-contatore-0.png");
                println!("rustline ia: contatore {m:.0}, la squadra parte al passo verso la banda");
                let toward = (tank.pos - focus).normalize_or(Vec2::Y);
                if let Some(q) = inf.squads.get_mut(0) {
                    q.pace = Pace::Walk;
                }
                orders.0.push(OrderRequest { squad: 0, kind: OrderKind::Cover, at: focus + toward * cfg.mission_run.order_short_m });
                (st.count_t, st.count_print, st.count) = (g, g, 1);
            }
            1 if m >= cfg.ai.perception.notice_sus => {
                shot(&mut commands, "p3-contatore-35.png");
                println!("rustline ia: contatore {m:.0} dopo {:.1} s: la banda è {state:?}", g - st.count_t);
                st.count = 2;
            }
            2 if m >= 100.0 => {
                shot(&mut commands, "p3-contatore-100.png");
                println!("rustline ia: contatore {m:.0} dopo {:.1} s: la banda è {state:?}", g - st.count_t);
                take_back(&mut inf);
                (st.count_t, st.count) = (g, 3);
            }
            1 | 2 if g - st.count_t > r.timeout_s => {
                eprintln!("rustline ia: il contatore è fermo a {m:.0} dopo {:.0} s", r.timeout_s);
                st.fail = true;
                take_back(&mut inf);
                (st.count_t, st.count) = (g, 3);
            }
            3 if state == BandState::Calm || g - st.count_t > r.timeout_s => {
                (st.t0, st.count) = (g, 4);
            }
            _ => {}
        }
        return;
    }
    if st.phase == 0 && st.count >= 4 && st.veil < 3 {
        debug.0 = false;
        let band0 = battle.bands[0].squad;
        // the hedge's men: who of them is hidden, and who an eye of ours sees (the fog's own question)
        let count = |inf: &Infantry, st: &AiRun| -> (usize, usize) {
            let Some(f) = fog.as_deref() else { return (0, 0) };
            let (mut hid, mut seen) = (0, 0);
            for &(s, i, _, _) in &st.veil_saved.0 {
                let m = &inf.squads[s].soldiers[i];
                let h = f.hidden.get(s).and_then(|v| v.get(i)).copied().unwrap_or(false);
                hid += usize::from(h);
                seen += usize::from(f.sees(&battle.eyes, m.pos, m.y + crate::systems::combat::MAN_HEAD_M, h));
            }
            (hid, seen)
        };
        let (spot, dir) = st.veil_at;
        // our first squad set `d` before the hedge at `spot` (the way to it `dir`), watching it
        let watch = |inf: &mut Infantry, spot: Vec2, dir: Vec2, d: f32| {
            let side = Vec2::new(-dir.y, dir.x);
            let at = spot - dir * d;
            let face = dir.x.atan2(dir.y);
            if let Some(q) = inf.squads.get_mut(0) {
                for (k, m) in q.soldiers.iter_mut().enumerate() {
                    let p = at + side * (k as f32 * 1.2 - 1.2);
                    (m.pos, m.prev, m.y, m.dest, m.cool, m.heading) = (p, p, crate::systems::infantry::ground_y(&map, p), None, 1e9, face);
                    m.path.clear();
                }
                q.sector = Some(crate::systems::orders::Sector { at, face, arc: std::f32::consts::FRAC_PI_2, depth: d + 10.0 });
            }
        };
        let ours = inf.squads.first().and_then(|q| q.soldiers.first()).map_or(tank.pos, |m| m.pos);
        for mut rig in &mut rigs {
            // wide enough for the squad and the hedge 20 m apart
            rig.focus = ours.lerp(spot, 0.55);
            rig.focus_y = crate::systems::infantry::ground_y(&map, rig.focus);
            rig.dist = r.a4_cam_dist_m;
        }
        match st.veil {
            0 => {
                // a spot 45 m off on open ground, seen from 20 m and from 10 m before it
                let eye = |p: Vec2| Vec3::new(p.x, crate::systems::infantry::ground_y(&map, p) + 1.8, p.y);
                let ok = |p: Vec2| {
                    inf.nav.cell_at(p).is_some_and(|c| inf.nav.bld_at(c) == 0) && map.ground_at(p.x, p.y).is_some_and(|gs| gs.water_m < 0.2)
                };
                let pick = (0..24).map(|k| k as f32 * std::f32::consts::TAU / 24.0).map(|a| Vec2::new(a.sin(), a.cos())).find(|&d| {
                    let p = tank.pos + d * 45.0;
                    [45.0, 25.0, 35.0].iter().all(|&k| ok(tank.pos + d * k))
                        && [25.0, 35.0].iter().all(|&k| crate::systems::combat::sees(&inf.nav, eye(tank.pos + d * k), eye(p)))
                });
                let Some(dir) = pick else {
                    eprintln!("rustline ia: veli, nessun posto per la siepe a 45 m dal carro");
                    (st.fail, st.veil) = (true, 3);
                    return;
                };
                let spot = tank.pos + dir * 45.0;
                let side = Vec2::new(-dir.y, dir.x);
                let cells: Vec<[i32; 2]> = (-4..=4).map(|k| crate::systems::bushes::Bushes::cell(spot + side * k as f32)).collect();
                if let Some(b) = bushes.as_deref_mut() {
                    b.standing.extend(cells.iter().copied());
                    b.veil(&mut inf.nav, &cfg.bushes);
                }
                crate::presentation::bushes_view::draw_bushes(&mut commands, cells.iter().copied(), &map, &mut meshes, &mut mats);
                // three raiders of the band in it, facing the tank; our men 8 m behind the tank, holding their fire
                let men: Vec<usize> = inf.squads[band0].soldiers.iter().enumerate().filter(|(_, m)| m.alive()).map(|(i, _)| i).take(3).collect();
                let mut saved = Vec::new();
                for (j, &i) in men.iter().enumerate() {
                    let c = cells[2 + 2 * j];
                    let p = Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5);
                    let m = &mut inf.squads[band0].soldiers[i];
                    saved.push((band0, i, m.pos, m.y));
                    (m.pos, m.prev, m.y, m.dest, m.heading) = (p, p, crate::systems::infantry::ground_y(&map, p), None, (-dir.x).atan2(-dir.y));
                    m.path.clear();
                }
                let back = tank.pos - dir * 8.0;
                for (k, m) in inf.squads.iter_mut().skip(1).filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter_mut()).enumerate() {
                    let p = back + side * (k as f32 % 5.0 - 2.0);
                    (m.pos, m.prev, m.y, m.dest, m.cool) = (p, p, crate::systems::infantry::ground_y(&map, p), None, 1e9);
                    m.path.clear();
                }
                let sector = inf.squads.first().and_then(|q| q.sector);
                st.veil_at = (spot, dir);
                watch(&mut inf, spot, dir, 20.0);
                battle.raiders_still = true;
                (st.veil_saved, st.veil_t, st.veil) = ((saved, sector), g, 1);
                println!("rustline ia: veli, siepe di {} celle a 45 m dal carro, {} predoni dentro, la squadra a 20 m", cells.len(), men.len());
            }
            1 if g - st.veil_t >= cfg.ai.perception.hide_still_s + 1.5 => {
                let (hid, seen) = count(&inf, &st);
                shot(&mut commands, "p4-siepe-20m.png");
                println!("rustline ia: veli, la squadra a 20 m: {hid} nascosti, {seen} visti");
                st.fail |= seen > 0 || hid == 0;
                watch(&mut inf, spot, dir, 10.0);
                (st.veil_t, st.veil) = (g, 2);
            }
            2 if g - st.veil_t >= 1.0 => {
                let (hid, seen) = count(&inf, &st);
                shot(&mut commands, "p4-siepe-10m.png");
                println!("rustline ia: veli, la squadra a 10 m: {hid} nascosti, {seen} visti");
                st.fail |= seen == 0;
                // all set back as it was
                let (saved, sector) = std::mem::take(&mut st.veil_saved);
                for (s, i, p, y) in saved {
                    let m = &mut inf.squads[s].soldiers[i];
                    (m.pos, m.prev, m.y) = (p, p, y);
                }
                if let Some(q) = inf.squads.get_mut(0) {
                    q.sector = sector;
                }
                let back = tank.pos + (tank.pos - focus).normalize_or(Vec2::Y) * 6.0;
                for m in inf.squads.iter_mut().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter_mut()) {
                    (m.pos, m.prev, m.y) = (back, back, crate::systems::infantry::ground_y(&map, back));
                }
                battle.raiders_still = false;
                (st.t0, st.veil) = (g, 3);
            }
            _ => {}
        }
        return;
    }
    if st.phase == 0 && st.veil >= 3 && st.p7 < 9 {
        // P7's reports (design/percezione-informazione.md §12), only with RUSTLINE_AI_P7 set: then the run ends after it
        if st.p7 == 0 && std::env::var_os("RUSTLINE_AI_P7").is_none() {
            st.p7 = 9;
            return;
        }
        let band0 = battle.bands[0].squad;
        let (lead, d) = st.p7_at;
        // the scene across the camera (it looks along -z at yaw 0), close
        for mut rig in &mut rigs {
            (rig.dist, rig.yaw, rig.yaw_target) = (22.0, 0.0, 0.0);
        }
        // our first squad 8 m before the patrol, walking on the spot, holding its fire
        let stand = |inf: &mut Infantry| {
            let spot = lead + d * 8.0;
            let side = Vec2::new(-d.y, d.x);
            if let Some(q) = inf.squads.get_mut(0) {
                q.pace = Pace::Walk;
                for (k, m) in q.soldiers.iter_mut().enumerate() {
                    let p = spot + side * (k as f32 * 1.2 - 1.2);
                    (m.pos, m.prev, m.y, m.dest, m.cool) = (p, p, crate::systems::infantry::ground_y(&map, p), None, 1e9);
                    m.path = vec![p + side * 3.0].into();
                }
            }
        };
        debug.0 = true;
        let bt = battle.t;
        let rp = &cfg.ai.perception;
        let calm = |b: &mut Battle| {
            let bd = &mut b.bands[0];
            (bd.state, bd.since, bd.contact, bd.target, bd.runner) = (BandState::Calm, bt, None, None, None);
            bd.notice.clear();
            b.board.clear();
            b.reports.clear();
        };
        match st.p7 {
            0 => {
                // the other raiders out of it; a band of two with a radio 55 m behind the patrol, beyond its voice and
                // our squad's sight; the patrol without one (it has three men: it sends a runner)
                for (k, q) in inf.squads.iter_mut().enumerate() {
                    if q.side == Side::Raider && k != band0 {
                        q.soldiers.iter_mut().for_each(|m| m.hp = 0.0);
                    }
                }
                // a spot on open level dry ground, beyond the tank crew's sight, the way to our squad across the screen
                let eye = |p: Vec2| Vec3::new(p.x, crate::systems::infantry::ground_y(&map, p) + 1.6, p.y);
                let gy = |p: Vec2| crate::systems::infantry::ground_y(&map, p);
                let ok = |p: Vec2| inf.nav.cell_at(p).is_some_and(|c| inf.nav.standable(c, &cfg.pathing) && inf.nav.bld_at(c) == 0 && inf.nav.veil_at(c) == 0.0) && map.ground_at(p.x, p.y).is_some_and(|gs| gs.water_m < 0.2);
                let dirs = [Vec2::X, Vec2::NEG_X].into_iter().chain((0..24).map(|j| Vec2::from_angle(j as f32 * std::f32::consts::TAU / 24.0)));
                let found = dirs.flat_map(|dd| [60.0f32, 75.0, 90.0, 45.0].map(move |k| (dd, k))).find_map(|(dd, k)| {
                    (0..24).map(|j| tank.pos + Vec2::from_angle(j as f32 * std::f32::consts::TAU / 24.0) * k).find(|&at| {
                        let side = Vec2::new(-dd.y, dd.x);
                        let ours = at + dd * 8.0;
                        let near = [at - side * 1.2, at, at + side * 1.2, ours - side * 1.2, ours, ours + side * 1.2, at + dd * 4.0];
                        near.iter().all(|&p| ok(p) && (gy(p) - gy(at)).abs() < 0.5) && (1..=11).all(|j| ok(at - dd * (j as f32 * 5.0))) && (0..=11).all(|j| {
                            // toward the camera (+z), neither a building nor a rise to hide the way
                            let q = at - dd * (j as f32 * 5.0);
                            // nothing over the way either (a roof, an arch): the map's top is the ground the men walk
                            inf.nav.cell_at(q).is_some_and(|k| (inf.nav.top_at(k) - gy(q)).abs() < 0.6) && (1..=4).all(|z| {
                                let c = q + Vec2::Y * (z as f32 * 5.0);
                                inf.nav.cell_at(c).is_some_and(|k| inf.nav.bld_at(k) == 0) && gy(c) - gy(q) < 2.0
                            })
                        }) && crate::systems::combat::sees_into(&inf.nav, eye(at), eye(ours))
                    }).map(|at| (at, dd))
                });
                let Some((at0, dd)) = found else {
                    eprintln!("rustline ia: rapporti, nessun posto piano e libero");
                    (st.fail, st.p7) = (true, 9);
                    (st.pass, st.phase, st.exit_at) = (false, 9, now_frame + exit_after);
                    return;
                };
                // the patrol set down there, its round on the spot
                let side = Vec2::new(-dd.y, dd.x);
                for (k, m) in inf.squads[band0].soldiers.iter_mut().enumerate() {
                    let p = at0 + side * (k as f32 * 1.2 - 1.2);
                    (m.pos, m.prev, m.y, m.dest, m.heading) = (p, p, gy(p), None, dd.x.atan2(dd.y));
                    m.path.clear();
                }
                (battle.bands[0].wps, battle.bands[0].wp) = (vec![at0], 0);
                battle.bands[0].homes.clear();
                st.p7_at = (at0, dd);
                let (lead, d) = (at0, dd);
                let at = lead - d * 55.0;
                let Ok(s) = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, at, &cfg.enemy.role, 2, cfg.enemy.hp, Side::Raider) else {
                    eprintln!("rustline ia: rapporti, nessun posto per la banda con la radio");
                    (st.fail, st.p7) = (true, 9);
                    return;
                };
                battle.add_band(&cfg.ai, s, 2, 1, vec![at]);
                let k = battle.bands.len() - 1;
                battle.bands[k].radio = Some(1);
                battle.bands[0].radio = None;
                calm(&mut battle);
                st.p7_radio = Some(k);
                let spot = lead + d * 8.0;
                let sd = Vec2::new(-d.y, d.x);
                if let Some(q) = inf.squads.get_mut(0) {
                    for (j, m) in q.soldiers.iter_mut().enumerate() {
                        let p = spot + sd * (j as f32 * 1.2 - 1.2);
                        (m.pos, m.prev, m.y, m.dest, m.cool) = (p, p, gy(p), None, 1e9);
                        m.path.clear();
                    }
                }
                (st.p7_t, st.p7) = (bt, 1);
                println!("rustline ia: rapporti, la pattuglia di {} senza radio, una radio a {:.0} m", inf.squads[band0].soldiers.iter().filter(|m| m.alive()).count(), at.distance(lead));
            }
            1 => {
                stand(&mut inf);
                if let Some(e) = battle.bands[0].runner.clone() {
                    let m = &inf.squads[band0].soldiers[e.man];
                    // on him, from the other side (the buildings of that side hide him)
                    for mut rig in &mut rigs {
                        (rig.focus, rig.dist, rig.yaw, rig.yaw_target) = (m.pos, 24.0, std::f32::consts::PI, std::f32::consts::PI);
                        rig.focus_y = crate::systems::infantry::ground_y(&map, m.pos);
                    }
                    if m.pos.distance(lead) > 10.0 {
                        shot(&mut commands, "p7-staffetta.png");
                        println!("rustline ia: rapporti, la staffetta (uomo {}) corre alla radio, a {:.0} m dalla sua banda, a {:.1} {:.1}; lavagna {}", e.man, m.pos.distance(lead), m.pos, m.y, battle.board.len());
                        st.fail |= !battle.board.is_empty();
                        (st.p7_t, st.p7) = (bt, 2);
                    }
                } else if bt - st.p7_t > r.timeout_s {
                    eprintln!("rustline ia: rapporti, nessuna staffetta in {:.0} s (la banda è {:?})", r.timeout_s, battle.bands[0].state);
                    (st.fail, st.p7_t, st.p7) = (true, bt, 2);
                }
            }
            2 => {
                stand(&mut inf);
                if !battle.board.is_empty() || bt - st.p7_t > 60.0 {
                    let ours = inf.squads[0].soldiers[0].pos;
                    match battle.board.first() {
                        Some(c) => println!("rustline ia: rapporti, il rapporto della staffetta sulla lavagna dopo {:.1} s, a {:.1} m (errore {:.0})", bt - st.p7_t, c.at.distance(ours), c.err_m),
                        None => {
                            eprintln!("rustline ia: rapporti, il rapporto della staffetta non è arrivato");
                            st.fail = true;
                        }
                    }
                    // the patrol with its own radio again, at ease; the other band gone
                    if let Some(k) = st.p7_radio
                        && let Some(q) = inf.squads.get_mut(battle.bands[k].squad)
                    {
                        q.soldiers.iter_mut().for_each(|m| m.hp = 0.0);
                    }
                    battle.bands[0].radio = inf.squads[band0].soldiers.iter().enumerate().skip(1).find(|(_, m)| m.alive()).map(|(i, _)| i);
                    calm(&mut battle);
                    (st.p7_t, st.p7) = (bt, 3);
                }
            }
            3 => {
                stand(&mut inf);
                if battle.bands[0].contact.is_some_and(|c| c.seen) {
                    println!("rustline ia: rapporti, la pattuglia con la radio (uomo {:?}) ci vede", battle.bands[0].radio);
                    (st.p7_t, st.p7_frame, st.p7) = (bt, 0, 4);
                } else if bt - st.p7_t > r.timeout_s {
                    eprintln!("rustline ia: rapporti, la pattuglia non ci vede in {:.0} s", r.timeout_s);
                    (st.fail, st.p7) = (true, 9);
                    (st.pass, st.phase, st.exit_at) = (false, 9, now_frame + exit_after);
                }
            }
            4 => {
                stand(&mut inf);
                // on the radio man while he lives, then on the band
                let on = battle.bands[0].radio.and_then(|i| inf.squads[band0].soldiers.get(i)).filter(|m| m.alive()).or_else(|| inf.squads[band0].soldiers.iter().find(|m| m.alive())).map_or(lead, |m| m.pos);
                for mut rig in &mut rigs {
                    (rig.focus, rig.dist) = (on, 16.0);
                    rig.focus_y = crate::systems::infantry::ground_y(&map, on);
                }
                let since = bt - st.p7_t;
                // the radio man killed at the sixth second, before his report is through (`report_s`)
                if since >= 6.0
                    && let Some(i) = battle.bands[0].radio
                    && inf.squads[band0].soldiers[i].alive()
                {
                    inf.squads[band0].soldiers[i].hp = 0.0;
                    println!("rustline ia: rapporti, il radiofonista ucciso a {since:.1} s ({:.0} s di rapporto)", rp.report_s);
                }
                if since >= st.p7_frame as f32 * 0.5 {
                    shot(&mut commands, &format!("p7-radio-f{:03}.png", st.p7_frame));
                    if st.p7_frame % 4 == 0 {
                        let all = crate::presentation::interface::SeenMen::default();
                        let marks = crate::presentation::notice_view::radio_marks(&battle, &inf, seen.as_deref().unwrap_or(&all), rp.report_s);
                        println!("rustline ia: rapporti {since:.1} s, lavagna {}, rapporti in viaggio {}, segni {marks:?}", battle.board.len(), battle.reports.len());
                    }
                    st.p7_frame += 1;
                }
                if st.p7_frame > 60 {
                    let empty = battle.board.is_empty() && battle.reports.is_empty();
                    println!("rustline ia: rapporti, dopo 30 s la lavagna è {}", if empty { "vuota" } else { "piena" });
                    st.fail |= !empty;
                    st.p7 = 9;
                    (st.pass, st.phase, st.exit_at) = (!st.fail, 9, now_frame + exit_after);
                }
            }
            _ => {}
        }
        return;
    }
    if st.phase == 0 && st.veil >= 3 && st.legible < 8 {
        // only with RUSTLINE_AI_P5 set: then the run ends after it (the steps after it were tuned on a world it leaves
        // changed)
        if st.legible == 0 && std::env::var_os("RUSTLINE_AI_P5").is_none() {
            st.legible = 8;
            return;
        }
        debug.0 = false;
        let band0 = battle.bands[0].squad;
        let (spot, dir) = st.leg_at;
        // our first squad at `spot`, looking along `face`, holding its fire and its place, at the walk on the spot (a
        // man standing still at 15 m is under the counter's least rate, §3.2)
        let stand = |inf: &mut Infantry, spot: Vec2, face: Vec2| {
            let side = Vec2::new(-face.y, face.x);
            let f = face.x.atan2(face.y);
            if let Some(q) = inf.squads.get_mut(0) {
                q.pace = Pace::Walk;
                for (k, m) in q.soldiers.iter_mut().enumerate() {
                    let p = spot + side * (k as f32 * 1.2 - 1.2);
                    (m.pos, m.prev, m.y, m.dest, m.cool, m.heading) = (p, p, crate::systems::infantry::ground_y(&map, p), None, 1e9, f);
                    m.path = vec![p + side * 3.0].into();
                }
                q.sector = Some(crate::systems::orders::Sector { at: spot, face: f, arc: std::f32::consts::FRAC_PI_2, depth: 30.0 });
            }
        };
        // the raider behind it stays where he is, facing our squad
        if let Some((s, i, _, _)) = st.leg_man
            && (1..=4).contains(&st.legible)
        {
            let at = spot + dir * 15.0;
            let m = &mut inf.squads[s].soldiers[i];
            (m.pos, m.prev, m.y, m.dest, m.heading) = (at, at, crate::systems::infantry::ground_y(&map, at), None, (-dir.x).atan2(-dir.y));
            m.path.clear();
        }
        if (1..=4).contains(&st.legible) {
            for mut rig in &mut rigs {
                rig.focus = spot + dir * 7.5;
                rig.focus_y = crate::systems::infantry::ground_y(&map, rig.focus);
                rig.dist = r.a4_cam_dist_m;
            }
        }
        let m = battle.notice_m(0, TargetId::Squad(0));
        let ours_at = inf.squads.first().and_then(|q| q.soldiers.first()).map_or(spot, |m| m.pos);
        let all = crate::presentation::interface::SeenMen::default();
        let seen_now = seen.as_deref().unwrap_or(&all);
        let mk = crate::presentation::notice_view::mark(&battle, &inf, seen_now, TargetId::Squad(0), ours_at);
        let take_back = |inf: &mut Infantry, st: &mut AiRun| {
            if let Some((s, i, p, y)) = st.leg_man.take() {
                let m = &mut inf.squads[s].soldiers[i];
                (m.pos, m.prev, m.y) = (p, p, y);
            }
            let back = tank.pos + (tank.pos - focus).normalize_or(Vec2::Y) * 6.0;
            stand_down(inf);
            for m in inf.squads.iter_mut().filter(|s| s.side == Side::Player).flat_map(|s| s.soldiers.iter_mut()) {
                (m.pos, m.prev, m.y, m.dest) = (back, back, crate::systems::infantry::ground_y(&map, back), None);
                m.path.clear();
            }
            if let Some(q) = inf.squads.get_mut(0) {
                q.sector = None;
            }
        };
        match st.legible {
            0 => {
                // a spot far from the tank (beyond its crew's sight), on open dry ground, with a clear line 15 m on
                let eye = |p: Vec2| Vec3::new(p.x, crate::systems::infantry::ground_y(&map, p) + 1.8, p.y);
                let ok = |p: Vec2| inf.nav.cell_at(p).is_some_and(|c| inf.nav.bld_at(c) == 0 && inf.nav.veil_at(c) == 0.0) && map.ground_at(p.x, p.y).is_some_and(|gs| gs.water_m < 0.2);
                let found = [85.0f32, 75.0, 95.0].iter().find_map(|&k| {
                    (0..24).map(|j| j as f32 * std::f32::consts::TAU / 24.0).map(|a| Vec2::new(a.sin(), a.cos())).find_map(|d| {
                        let at = tank.pos + d * k;
                        let behind = at + d * 15.0;
                        // level ground (a terrace's step hides a man), and a clear line to each of our three men
                        let side = Vec2::new(d.y, -d.x);
                        let men = [at - side * 1.2, at, at + side * 1.2];
                        let gy = |p: Vec2| crate::systems::infantry::ground_y(&map, p);
                        let level = men.iter().chain([behind, at + d * 7.5].iter()).all(|&p| (gy(p) - gy(at)).abs() < 0.5);
                        (level && ok(at) && ok(behind) && ok(at + d * 7.5) && men.iter().all(|&p| ok(p) && crate::systems::combat::sees_into(&inf.nav, eye(behind), eye(p)))).then_some((at, d))
                    })
                });
                let Some((at, d)) = found else {
                    eprintln!("rustline ia: leggibilità, nessun posto lontano dal carro");
                    (st.fail, st.legible) = (true, 8);
                    return;
                };
                let Some(i) = inf.squads[band0].soldiers.iter().position(|m| m.alive()) else {
                    (st.fail, st.legible) = (true, 8);
                    return;
                };
                let man = &inf.squads[band0].soldiers[i];
                st.leg_man = Some((band0, i, man.pos, man.y));
                st.leg_at = (at, d);
                // our squad looks away from him, toward the tank
                stand(&mut inf, at, -d);
                show.0 = true;
                (st.leg_t, st.legible) = (g, 1);
                println!("rustline ia: leggibilità, la squadra a {:.0} m dal carro, un predone 15 m alle sue spalle", at.distance(tank.pos));
            }
            1 => {
                stand(&mut inf, spot, -dir);
                if m >= cfg.ai.perception.notice_sus * 0.5 && mk.is_some_and(|k| !k.line) {
                    shot(&mut commands, "p5-notato-da-non-visto.png");
                    println!("rustline ia: leggibilità, notati a {m:.0} da un predone non visto: {mk:?}");
                    stand(&mut inf, spot, dir);
                    (st.leg_t, st.legible) = (g, 2);
                } else if g - st.leg_t > r.timeout_s {
                    eprintln!("rustline ia: leggibilità, il contatore è a {m:.0} dopo {:.0} s ({mk:?})", r.timeout_s);
                    st.fail = true;
                    stand(&mut inf, spot, dir);
                    (st.leg_t, st.legible) = (g, 2);
                }
            }
            2 => {
                stand(&mut inf, spot, dir);
                if g - st.leg_t >= 1.0 {
                    shot(&mut commands, "p5-notato-da-visto-coni-accesi.png");
                    println!("rustline ia: leggibilità, il predone visto: {mk:?}");
                    st.fail |= !mk.is_some_and(|k| k.line);
                    show.0 = false;
                    (st.leg_t, st.legible) = (g, 3);
                }
            }
            3 => {
                stand(&mut inf, spot, dir);
                if g - st.leg_t >= 0.3 {
                    shot(&mut commands, "p5-coni-spenti.png");
                    show.0 = true;
                    stand(&mut inf, spot, -dir);
                    (st.leg_t, st.legible) = (g, 4);
                }
            }
            4 => {
                stand(&mut inf, spot, -dir);
                if g - st.leg_t >= 2.0 {
                    shot(&mut commands, "p5-sagoma.png");
                    println!("rustline ia: leggibilità, la squadra guarda altrove: il predone non visto, la sua sagoma resta");
                    take_back(&mut inf, &mut st);
                    (st.leg_t, st.legible) = (g, 5);
                }
            }
            5 if state == BandState::Calm || g - st.leg_t > r.timeout_s * 2.0 => {
                // the approach: our first squad set 35 m from the band on the tank's side, then at the slow pace toward it
                // the start: 35 m from the band's leader, toward the tank if the leader sees it, else the first bearing he does
                let eye = |p: Vec2| Vec3::new(p.x, crate::systems::infantry::ground_y(&map, p) + 1.6, p.y);
                let first = (tank.pos - focus).normalize_or(Vec2::Y);
                let toward = (0..24)
                    .map(|j| Vec2::from_angle(j as f32 * std::f32::consts::TAU / 24.0).rotate(first))
                    .find(|d| {
                        let p = focus + *d * 35.0;
                        (1..=7).all(|k| {
                            let q = focus + *d * (k as f32 * 5.0);
                            inf.nav.cell_at(q).is_some_and(|c| inf.nav.bld_at(c) == 0 && inf.nav.veil_at(c) == 0.0)
                        }) && crate::systems::combat::sees_into(&inf.nav, eye(focus), eye(p))
                    })
                    .unwrap_or(first);
                let from = focus + toward * 35.0;
                if let Some(q) = inf.squads.get_mut(0) {
                    q.pace = Pace::Slow;
                    for (k, m) in q.soldiers.iter_mut().enumerate() {
                        let p = from + Vec2::new(-toward.y, toward.x) * (k as f32 * 1.2 - 1.2);
                        (m.pos, m.prev, m.y, m.dest) = (p, p, crate::systems::infantry::ground_y(&map, p), None);
                        m.path.clear();
                    }
                }
                orders.0.push(OrderRequest { squad: 0, kind: OrderKind::Cover, at: focus + toward * cfg.mission_run.order_short_m });
                (st.leg_t, st.leg_frame, st.legible) = (g, 0, 6);
            }
            6 => {
                for m in inf.squads.iter_mut().filter(|s| s.side == Side::Player).flat_map(|s| s.soldiers.iter_mut()) {
                    m.cool = 1e9;
                }
                let ours = inf.squads.first().and_then(|q| q.soldiers.iter().find(|m| m.alive())).map_or(focus, |m| m.pos);
                for mut rig in &mut rigs {
                    rig.focus = focus.lerp(ours, 0.5);
                    rig.focus_y = crate::systems::infantry::ground_y(&map, rig.focus);
                    rig.dist = r.a4_cam_dist_m;
                }
                if g - st.leg_t >= st.leg_frame as f32 * 0.5 {
                    shot(&mut commands, &format!("p5-avvicinamento-f{:03}.png", st.leg_frame));
                    if st.leg_frame % 4 == 0 {
                        println!("rustline ia: avvicinamento {:.1} s, contatore {m:.0}, la banda è {state:?}", g - st.leg_t);
                    }
                    st.leg_frame += 1;
                }
                if st.leg_frame > 40 {
                    take_back(&mut inf, &mut st);
                    if let Some(q) = inf.squads.get_mut(0) {
                        q.pace = Pace::Walk;
                    }
                    (st.leg_t, st.legible) = (g, 7);
                }
            }
            7 => {
                // the band put back at ease, knowing nothing, for A1 after (it would hunt our squad by the tank)
                let bt = battle.t;
                let bd = &mut battle.bands[0];
                (bd.state, bd.since, bd.contact, bd.target) = (BandState::Calm, bt, None, None);
                bd.notice.clear();
                (st.t0, st.legible) = (g, 8);
                // the run ends here, its verdict P1-P5's
                (st.pass, st.phase, st.exit_at) = (!st.fail, 9, now_frame + exit_after);
            }
            _ => {}
        }
        return;
    }
    match st.phase {
        0 if real.elapsed_secs() >= r.start_s => {
            debug.0 = true;
            shot(&mut commands, "porting-a1-calm.png");
            // The gun, fired from the side away from the tank, inside earshot.
            let away = (focus - tank.pos).normalize_or(Vec2::X);
            battle.hear(NoiseKind::Gun, focus + away * r.noise_m);
            st.t0 = g;
            st.phase = 1;
        }
        1 => {
            if reach(&mut st, &mut commands, BandState::Suspicious, "porting-a1-suspicious.png") {
                let toward = (tank.pos - focus).normalize_or(Vec2::Y);
                orders.0.push(OrderRequest { squad: 0, kind: OrderKind::Cover, at: focus + toward * cfg.mission_run.order_short_m });
                st.phase = 2;
            }
        }
        2 => {
            // P1: the fight's cone, 180 degrees toward the contact, halfway to A1's own shot (one screenshot a frame)
            if st.shot && st.cones == 3 && g - st.t0 >= shot_s * 0.5 {
                shot(&mut commands, "p1-coni-combattimento.png");
                st.cones = 4;
            }
            if reach(&mut st, &mut commands, BandState::Engaged, "porting-a1-engaged.png") {
                // The squad taken away, behind the tank and out of every raider's sight.
                let back = tank.pos + (tank.pos - focus).normalize_or(Vec2::Y) * 6.0;
                stand_down(&mut inf);
                for m in inf.squads.iter_mut().filter(|s| s.side == Side::Player).flat_map(|s| s.soldiers.iter_mut()) {
                    m.pos = back;
                    m.prev = back;
                    m.y = crate::systems::infantry::ground_y(&map, back);
                    m.path.clear();
                    m.dest = None;
                }
                st.phase = 3;
            }
        }
        3 => {
            if reach(&mut st, &mut commands, BandState::Searching, "porting-a1-search.png") {
                st.phase = 4;
            }
        }
        4 if band.state == BandState::Calm || g - st.t0 > r.timeout_s => {
            let calm = band.state == BandState::Calm;
            let dt = g - st.t0;
            st.times.push(dt);
            println!(
                "rustline ia: sospetto dopo {:.1} s, ingaggio {:.1} s, ricerca {:.1} s, di nuovo tranquilla {:.1} s; lavagna {} contatti; {}",
                st.times.first().copied().unwrap_or(0.0),
                st.times.get(1).copied().unwrap_or(0.0),
                st.times.get(2).copied().unwrap_or(0.0),
                st.times.get(3).copied().unwrap_or(0.0) + r.shot_s,
                battle.board.len(),
                if calm { "tutti gli stati" } else { "non è tornata tranquilla" }
            );
            st.t0 = g;
            if calm {
                st.phase = 5;
            } else {
                st.exit_at = frames.0 + exit_after;
                st.phase = 9;
            }
        }
        5 if st.shells == 0 || g - st.t0 >= r.sup_shot_s => {
            // A3: shells beside the band, toward the tank, that hurt nobody: its men are suppressed.
            let alive: Vec<Vec2> = inf.squads[band.squad].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
            let c = alive.iter().sum::<Vec2>() / alive.len().max(1) as f32;
            let at = c + (tank.pos - c).normalize_or(Vec2::Y) * r.blast_m;
            let y = crate::systems::infantry::ground_y(&map, at);
            battle.blast(&cfg.ai, &mut inf, Vec3::new(at.x, y, at.y), r.blast_r_m, 0.0, tank.pos);
            st.shells += 1;
            st.t0 = g;
            if st.shells >= r.blasts {
                st.phase = 6;
            }
        }
        6 if g - st.t0 >= r.sup_shot_s => {
            shot(&mut commands, "porting-a3-suppressed.png");
            let sups: Vec<String> = inf.squads[band.squad].soldiers.iter().filter(|m| m.alive()).map(|m| format!("{:.0}", m.sup)).collect();
            println!("rustline ia: dopo {} colpi la soppressione nella banda è [{}]", st.shells, sups.join(", "));
            // The band's heart broken by hand, under `band_retreat` and over `band_rout`: it falls back.
            let low = (cfg.ai.morale.band_retreat + cfg.ai.morale.band_rout) * 0.5;
            for m in inf.squads[band.squad].soldiers.iter_mut().filter(|m| m.alive()) {
                m.morale = m.morale.min(low);
            }
            st.t0 = g;
            st.phase = 7;
        }
        7 => {
            if reach(&mut st, &mut commands, BandState::Retreating, "porting-a3-retreat.png") {
                st.phase = 8;
            }
        }
        8 if (band.state == BandState::Calm && band.post == crate::systems::ai::Post::Fort) || g - st.t0 > r.timeout_s => {
            st.pass = band.state == BandState::Calm;
            if st.pass {
                shot(&mut commands, "porting-a3-regroup.png");
            }
            println!(
                "rustline ia: ripiegata, {} dopo {:.1} s al punto di raccolta {:?}",
                if st.pass { "riorganizzata" } else { "NON riorganizzata" },
                g - st.t0,
                band.rally
            );
            st.t0 = g;
            if st.pass && battle.bands.len() > 1 {
                // A4: our squad facing the trained band.
                set_ours(&mut inf, &map, &battle, 1, tank.pos, r.a4_ours_m, cfg.infantry.hp, cfg.combat.eye_m);
                battle.radio.clear();
                st.phase = 10;
            } else {
                println!("{}", crate::core::summary_line("ai", &stats.summary(), cfg.measure.budget_ms));
                st.exit_at = frames.0 + exit_after;
                st.phase = 9;
            }
        }
        10..=14 => {
            // Our men hold their fire: what is tested is the raiders' doctrine.
            for m in inf.squads.iter_mut().filter(|s| s.side == Side::Player).flat_map(|s| s.soldiers.iter_mut()) {
                m.cool = 1e9;
            }
            let b1 = battle.bands.get(1).cloned();
            let phase = b1.as_ref().and_then(|b| b.plan.as_ref()).map(|p| p.phase);
            if st.phase == 10 && phase.is_some() {
                st.fix_t.get_or_insert(g);
            }
            let fail = |st: &mut AiRun, what: &str| {
                eprintln!("rustline ia: A4, {what} non è arrivato in tempo");
                st.pass = false;
                st.phase = 9;
                st.exit_at = now_frame + exit_after;
            };
            match st.phase {
                10 if matches!(phase, Some(crate::systems::ai::Phase::Flank)) => {
                    debug.0 = false;
                    shot(&mut commands, "porting-a4-flank.png");
                    st.phase = 11;
                }
                10 if g - st.t0 > timeout_s => fail(&mut st, "l'aggiramento"),
                11 if battle.flank_hit_t.is_some() => {
                    shot(&mut commands, "porting-a4-finish.png");
                    let fix = st.fix_t.unwrap_or(st.t0);
                    let dt = battle.flank_hit_t.unwrap_or(g) - fix;
                    st.pass = dt <= r.a4_flank_max_s;
                    let p = b1.as_ref().and_then(|b| b.plan.clone());
                    println!(
                        "rustline ia: A4, la banda di qualità {} inchioda e colpisce dal fianco dopo {dt:.1} s (al massimo {:.0}); base {:?}, manovra {:?}, punto {:?}; {} colpi ciechi; radio {:?}",
                        b1.as_ref().map_or(0, |b| b.quality),
                        r.a4_flank_max_s,
                        p.as_ref().map(|p| p.base.clone()),
                        p.as_ref().map(|p| p.man.clone()),
                        p.as_ref().and_then(|p| p.pt).map(|f| (f.at, f.score, f.left)),
                        battle.blind_shots,
                        battle.radio.iter().map(|l| format!("{}: {}", l.who, l.text)).collect::<Vec<_>>()
                    );
                    // Then the rabble, its heart whole again (A3 broke it by hand).
                    set_ours(&mut inf, &map, &battle, 0, tank.pos, r.a4_ours_m, cfg.infantry.hp, cfg.combat.eye_m);
                    let s0 = battle.bands[0].squad;
                    for m in inf.squads[s0].soldiers.iter_mut().filter(|m| m.alive()) {
                        m.morale = m.morale_max;
                    }
                    // The radio is kept: the two bands are near, and the rabble may have charged us already.
                    st.t0 = g;
                    st.phase = 13;
                }
                11 if g - st.t0 > timeout_s * 2.0 => {
                    if let Some(b) = &b1 {
                        let q = &inf.squads[b.squad];
                        let men: Vec<String> = q.soldiers.iter().enumerate().map(|(i, m)| format!("{i}:{:?} {:.0},{:.0} hp{:.0} sup{:.0} cool{:.1}", b.parts.get(i), m.pos.x, m.pos.y, m.hp, m.sup, m.cool)).collect();
                        let ours: Vec<String> = inf.squads.iter().filter(|s| s.side == Side::Player).flat_map(|s| s.soldiers.iter()).map(|m| format!("{:.0},{:.0}", m.pos.x, m.pos.y)).collect();
                        eprintln!("rustline ia: A4, banda {:?} «{}» piano {:?}; uomini {men:?}; i nostri {ours:?}; colpi {} a segno {}", b.state, b.task, b.plan, battle.shots, battle.hits);
                    }
                    fail(&mut st, "il colpo dal fianco");
                }
                13 if battle.bands[0].parts.contains(&crate::systems::ai::Part::Charge) => {
                    st.t0 = g;
                    st.phase = 14;
                }
                13 if g - st.t0 > timeout_s => {
                    let b = &battle.bands[0];
                    let q = &inf.squads[b.squad];
                    let men: Vec<String> = q.soldiers.iter().enumerate().map(|(i, m)| format!("{i}:{:?} {:.0},{:.0} hp{:.0} mor{:.0} sup{:.0}", b.parts.get(i), m.pos.x, m.pos.y, m.hp, m.morale, m.sup)).collect();
                    let ours: Vec<String> = inf.squads.iter().filter(|s| s.side == Side::Player).flat_map(|s| s.soldiers.iter()).map(|m| format!("{:.0},{:.0}", m.pos.x, m.pos.y)).collect();
                    eprintln!("rustline ia: A4, marmaglia {:?} {:?} «{}» contatto {:?} morale {:.0}; uomini {men:?}; i nostri {ours:?}", b.state, b.post, b.task, b.contact, b.morale);
                    fail(&mut st, "la carica della marmaglia");
                }
                14 if g - st.t0 >= shot_s => {
                    shot(&mut commands, "porting-a4-charge.png");
                    let said = battle.radio.iter().any(|l| l.text == "Caricano!");
                    st.pass &= said;
                    println!("rustline ia: A4, la marmaglia carica; radio {:?}", battle.radio.iter().map(|l| format!("{}: {}", l.who, l.text)).collect::<Vec<_>>());
                    println!("{}", crate::core::summary_line("ai", &stats.summary(), cfg.measure.budget_ms));
                    st.phase = 15;
                }
                _ => {}
            }
        }
        // The sniper out of a fight (production/porting-gaps/ia-fanteria.md, js squads.js sniperUpkeep): the raiders
        // gone, our first squad by the tank on "Seguimi", one man of it a sniper; the escort leaves him be, and he takes
        // a post of his own within 12 m of the point 14 m behind the tank.
        15 => {
            for q in inf.squads.iter_mut().filter(|q| q.side != Side::Player) {
                for m in &mut q.soldiers {
                    m.hp = 0.0;
                }
            }
            stand_down(&mut inf);
            let sniper = cfg.role.iter().position(|d| d.id == "sniper");
            let s = inf.squads.iter().position(|q| q.side == Side::Player && q.soldiers.iter().filter(|m| m.alive()).count() >= 2);
            let (Some(s), Some(sniper)) = (s, sniper) else {
                println!("rustline ia: cecchino, nessuna squadra con due uomini vivi");
                st.pass = false;
                st.exit_at = frames.0 + exit_after;
                st.phase = 9;
                return;
            };
            let side = Vec2::new(tank.heading.cos(), -tank.heading.sin());
            let Infantry { squads, nav, .. } = &mut *inf;
            let mut k = 0.0;
            for m in squads[s].soldiers.iter_mut().filter(|m| m.alive()) {
                let want = tank.pos + side * (5.0 + k * 1.5);
                let p = nav.cell_at(want).map_or(want, |c| nav.centre(c));
                (m.pos, m.prev, m.y, m.dest, m.hold) = (p, p, crate::systems::infantry::ground_y(&map, p), None, false);
                m.path.clear();
                k += 1.0;
            }
            if let Some(m) = squads[s].soldiers.iter_mut().filter(|m| m.alive()).last() {
                m.role = sniper;
            }
            // "Seguimi" as the order menu gives it (ordermenu.rs `follow_tank` keeps the infantry in step with it)
            follow.set(s, true);
            crate::systems::formation::set_follow(&mut inf, s, true);
            (st.t0, st.phase) = (g, 16);
        }
        16 if g - st.t0 >= r.sniper_post_s => {
            let s = inf.squads.iter().position(|q| q.follows);
            let sniper = cfg.role.iter().position(|d| d.id == "sniper");
            let m = s.and_then(|s| inf.squads[s].soldiers.iter().find(|m| m.alive() && Some(m.role) == sniper));
            let anchor = tank.pos - Vec2::new(tank.heading.sin(), tank.heading.cos()) * 14.0;
            let d = m.map_or(f32::INFINITY, |m| m.pos.distance(anchor));
            let ok = d <= 12.0 + 1.5;
            st.pass &= ok;
            if !ok {
                for q in inf.squads.iter().filter(|q| q.side == Side::Player) {
                    eprintln!("rustline ia: cecchino, squadra {} segue {} compito {:?} uomini {:?}", q.name, q.follows, q.task, q.soldiers.iter().map(|m| (m.role, m.alive(), m.pos)).collect::<Vec<_>>());
                }
            }
            println!("rustline ia: cecchino su Seguimi, a {d:.1} m dal punto 14 m dietro il carro (entro 12: {ok}); in moto {:?}", m.map(|m| m.moving()));
            // the shot a moment later, the camera settled on the tank and the squad
            (st.t0, st.phase) = (g, 17);
        }
        17 if g - st.t0 >= 1.0 => {
            shot(&mut commands, "porting-cecchino-seguimi.png");
            st.exit_at = frames.0 + exit_after;
            st.phase = 9;
        }
        9 if frames.0 >= st.exit_at => {
            exit.write(if st.pass && !st.fail { AppExit::Success } else { AppExit::error() });
        }
        _ => {}
    }
}

/// A4: the player's squads set `dist_m` from band `b`'s living men, on the tank's side, a man every 1.5 m, standing
/// still; unhurt by what follows (hp × 50). The band's men turned toward them. The tank's side is tried first, then
/// the bearings round the band 30° apart, until one where the band's centre sees the spot: a wall between them would
/// test nothing.
#[allow(clippy::too_many_arguments)]
/// Our squads, set down somewhere by the run, forget the order they had: no move to finish, no bounds to resume
/// (crate::systems::tactics would send them back to its point once the fight is over), no fall back on the tank.
fn stand_down(inf: &mut Infantry) {
    for q in inf.squads.iter_mut().filter(|s| s.side == Side::Player) {
        (q.order, q.bounding, q.task, q.quiet_leg) = (None, false, crate::systems::orders::Task::Free, false);
        q.stops.clear();
    }
}

fn set_ours(inf: &mut Infantry, map: &VoxelMap, battle: &Battle, b: usize, tank: Vec2, dist_m: f32, hp: f32, eye_m: f32) {
    let Some(band) = battle.bands.get(b) else { return };
    let alive: Vec<Vec2> = inf.squads[band.squad].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
    let c = alive.iter().sum::<Vec2>() / alive.len().max(1) as f32;
    let first = (tank - c).normalize_or(Vec2::Y);
    let eye = |p: Vec2| Vec3::new(p.x, crate::systems::infantry::ground_y(map, p) + eye_m, p.y);
    let dir = (0..12)
        .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 12.0).rotate(first))
        .find(|d| {
            let p = c + *d * dist_m;
            inf.nav.cell_at(p).is_some() && crate::systems::combat::sees(&inf.nav, eye(c), eye(p))
        })
        .unwrap_or(first);
    let side = Vec2::new(-dir.y, dir.x);
    stand_down(inf);
    let mut k = 0usize;
    let Infantry { squads, nav, .. } = inf;
    for m in squads.iter_mut().filter(|s| s.side == Side::Player).flat_map(|s| s.soldiers.iter_mut()).filter(|m| m.alive()) {
        let want = c + dir * dist_m + side * (k as f32 - 1.0) * 1.5;
        let p = nav.cell_at(want).map_or(want, |cell| nav.centre(cell));
        m.pos = p;
        m.prev = p;
        m.y = crate::systems::infantry::ground_y(map, p);
        m.path.clear();
        m.dest = None;
        m.hp = hp * 50.0;
        m.heading = (-dir.x).atan2(-dir.y);
        // he stays where he is put: what A4 tests is the raiders' doctrine against men who hold (not his own sense,
        // crate::systems::tactics, taking him into cover out of their sight)
        m.hold = true;
        k += 1;
    }
    // The band faces us: it saw us come.
    for m in squads[band.squad].soldiers.iter_mut().filter(|m| m.alive()) {
        m.heading = dir.x.atan2(dir.y);
    }
}

/// The Horde's radio lines (design/enemy-ai.md §9, A4) into the HUD's radio log, each once, in the prototype's
/// colours (bandai.js `say`): warnings of the enemy's moves in salmon, our men pinned in amber.
pub fn relay_radio(battle: Option<Res<Battle>>, real: Res<Time<Real>>, mut log: ResMut<crate::presentation::interface::RadioLog>, mut heard: Local<(u64, u64)>) {
    let Some(b) = battle else { return };
    for l in unheard(&b, &mut heard) {
        // an intercepted message (P11) in the director's teal (`#16d9c5`, a stand-in: no colour of its own yet)
        let col = if l.text.starts_with("Intercettato") {
            Color::srgb_u8(0x16, 0xd9, 0xc5)
        } else if l.text.starts_with("Siamo") {
            Color::srgb_u8(0xe0, 0xa0, 0x70)
        } else {
            Color::srgb_u8(0xff, 0x9a, 0x7a)
        };
        log.say(&l.who, &l.text, col, real.elapsed_secs());
    }
}

/// The battle's radio lines not yet passed on, oldest first. `heard` is (the battle's serial, the lines passed on so
/// far): counted, not timed, since two frames can share a battle second; a new battle starts the count again.
pub fn unheard<'a>(b: &'a Battle, heard: &mut (u64, u64)) -> Vec<&'a crate::systems::combat::Radio> {
    if heard.0 != b.serial {
        *heard = (b.serial, 0);
    }
    let new = b.radio_said.saturating_sub(heard.1).min(b.radio.len() as u64) as usize;
    heard.1 = b.radio_said;
    b.radio[b.radio.len() - new..].iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battle() -> Battle {
        let cfg = GameConfig::load(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml").as_path()).expect("config/game.toml loads");
        Battle::new(&cfg.combat, 7)
    }

    #[test]
    fn a_line_said_in_a_later_frame_at_the_same_battle_second_still_reaches_the_hud() {
        let mut b = battle();
        let mut heard = Default::default();
        b.say("Radio", "Caricano!");
        assert_eq!(unheard(&b, &mut heard).len(), 1);
        // The next frame, no fixed step between: the battle's clock has not moved.
        b.say("Squadra 1", "Siamo inchiodati!");
        let next: Vec<&str> = unheard(&b, &mut heard).iter().map(|l| l.text.as_str()).collect();
        assert_eq!(next, ["Siamo inchiodati!"]);
        assert!(unheard(&b, &mut heard).is_empty(), "each line once");
    }

    #[test]
    fn a_new_battle_is_heard_from_its_first_line() {
        let mut b = battle();
        let mut heard = Default::default();
        for _ in 0..3 {
            b.say("Radio", "Ripiegano!");
        }
        assert_eq!(unheard(&b, &mut heard).len(), 3);
        let mut fresh = battle();
        fresh.say("Radio", "Caricano!");
        assert_eq!(unheard(&fresh, &mut heard).len(), 1, "a new battle's line is not taken for an old one");
    }
}
