//! The gunner's sight and the game's own cursor, drawn on the HUD (js/hud.js `drawReticle`, `drawCursor`,
//! `retCross`, `retStroke`, `retFrom` and js/view.js `surfScreen`, iteration 181, at commit 35266ce).
//!
//! One intent and one solution: the mouse is a small cream cross; on the surface the round would meet there is one ring,
//! as big as the gun's scatter, where the gun would hit now. A wall, a roof or a slope in the way carries the ring
//! (js view.js `surfaceHit`, [`crate::systems::gunnery::surface_hit`]). The reload fills an arc round the ring; while
//! the turret swings a thin line ties the cross to the ring, and past `traverse_deg` an arc round the turret shows the
//! swing; when the gun comes on line the ring swells, settles and turns white (the click is in sound.rs). A lobbed
//! round shows its arc and its top, a blocked one the red stretch past what is in the way; the least range shows as the
//! mouse comes near it. Holding the coax dims the gun's ring and shows the coax's own, with its heat round it.
//!
//! Every point is projected from the world and drawn on the [`Paint`] layer, so the lines keep their width at every
//! zoom. In the tactical pause, or with the order menu open, the cursor is the command arrow instead; the system's own
//! pointer is hidden while the field is on screen.

use std::f32::consts::{PI, TAU};

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    window::{CursorOptions, PrimaryWindow},
};

use super::{
    interface::{Screen, to_screen},
    ordermenu::OrderMenu,
    paint::{Align, CANVAS_MARGIN, Paint, alpha, clip_segment, hc, hex, rgba},
};
use crate::core::GameState;
use crate::{
    config::GameConfig,
    horde::Fleet,
    systems::{
        PlayerControls,
        armour::{Body, DType, Face, face_name, geom, odds},
        combat::Battle,
        gunnery::{Gun, Sight},
        heavy::{Heavy, HeavyCfg},
        loadout::{Catalog, Loadout},
        mission::{Mission, Outcome},
        tank::{Tank, ang_diff},
    },
    world::VoxelMap,
};

/// The sight's colours (js hud.js `RET`).
mod ret {
    use super::{Color, hex, rgba};
    pub fn amber() -> Color {
        hex("#f0a64a")
    }
    pub fn ready() -> Color {
        hex("#f4f7f2")
    }
    pub fn bad() -> Color {
        hex("#ff6b55")
    }
    pub fn grey() -> Color {
        hex("#9a9a9a")
    }
    pub fn cream() -> Color {
        hex("#ffe6a0")
    }
    pub fn dark() -> Color {
        rgba(15, 13, 11, 0.6)
    }
    pub fn part() -> Color {
        hex("#f2c15a")
    }
}

/// A dash pattern: on and off, pixels.
type Dash = Option<[f32; 2]>;

/// The pieces of a polyline, cut into dashes when `dash` is set (the canvas' `setLineDash`), and only within `clip`
/// when given: a point of the sight projected far off the screen (a far aim on open ground) would otherwise make one
/// dash every few pixels of the whole line, hundreds of thousands of shapes in one frame.
pub fn dash_pieces(pts: &[Vec2], dash: Dash, clip: Option<Rect>) -> Vec<(Vec2, Vec2)> {
    let segs = pts.windows(2).map(|w| (w[0], w[1]));
    let cut = |a: Vec2, b: Vec2| match clip {
        Some(r) => clip_segment(a, b, r),
        None => Some((0.0, 1.0)),
    };
    let Some([on, off]) = dash else {
        return segs.filter_map(|(a, b)| cut(a, b).map(|(t0, t1)| (a.lerp(b, t0), a.lerp(b, t1)))).collect();
    };
    let period = (on + off).max(0.1);
    let mut out = Vec::new();
    let mut walked = 0.0;
    for (a, b) in segs {
        let len = a.distance(b);
        if len < 1e-4 {
            continue;
        }
        let Some((t0, t1)) = cut(a, b) else {
            walked += len;
            continue;
        };
        let u = (b - a) / len;
        let mut t = t0 * len;
        let len_in = t1 * len;
        while t < len_in {
            let phase = (walked + t) % period;
            if phase < on {
                let e = (t + on - phase).min(len_in);
                out.push((a + u * t, a + u * e));
                t = e;
            } else {
                t += period - phase;
            }
        }
        walked += len;
    }
    out
}

/// A line with the dark halo under it (js `retStroke`): `w` wide, dashed or not, closed or not.
pub fn stroke(p: &mut Paint, pts: &[Vec2], col: Color, w: f32, dash: Dash, close: bool) {
    if pts.len() < 2 {
        return;
    }
    let mut all = pts.to_vec();
    if close {
        all.push(pts[0]);
    }
    let pieces = dash_pieces(&all, dash, Some(p.canvas(CANVAS_MARGIN)));
    let halo = alpha(ret::dark(), col.alpha());
    for &(a, b) in &pieces {
        p.line(a.x, a.y, b.x, b.y, halo, w + 3.0);
    }
    for &(a, b) in &pieces {
        p.line(a.x, a.y, b.x, b.y, col, w);
    }
}

/// A dot with a dark rim (js `retDot`).
pub fn dot(p: &mut Paint, at: Vec2, r: f32, col: Color) {
    p.circle(at.x, at.y, r + 1.2, Some(alpha(ret::dark(), col.alpha())), None);
    p.circle(at.x, at.y, r, Some(col), None);
}

/// The part of a closed ring of screen points that the share `f` covers, from its top point clockwise on screen
/// (js `retFrom`).
pub fn ret_from(pts: &[Vec2], f: f32) -> Vec<Vec2> {
    if pts.len() < 3 || f <= 0.0 {
        return Vec::new();
    }
    let top = (0..pts.len()).min_by(|&a, &b| pts[a].y.total_cmp(&pts[b].y)).unwrap_or(0);
    let n = pts.len() - 1;
    let cw: isize = if pts[(top + 1) % n].x - pts[top].x >= 0.0 { 1 } else { -1 };
    let steps = (n as f32 * f.min(1.0)).round() as isize;
    (0..=steps).map(|k| pts[((top as isize + cw * k).rem_euclid(n as isize)) as usize]).collect()
}

/// The small cross at the mouse: where the player wants to fire (js `retCross`).
pub fn cross(p: &mut Paint, at: Vec2, gap: f32, len: f32) {
    for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
        let (a, b) = (at + d * gap, at + d * (gap + len));
        p.line(a.x, a.y, b.x, b.y, ret::dark(), 4.0);
        p.line(a.x, a.y, b.x, b.y, ret::cream(), 1.6);
    }
}

/// The command arrow (js `drawCursor`, command mode).
pub fn arrow(p: &mut Paint, at: Vec2) {
    let q = |x: f32, y: f32| at + Vec2::new(x, y);
    let pts = [q(0.0, 0.0), q(13.0, 5.0), q(6.0, 7.0), q(4.0, 14.0)];
    p.triangle(pts[0], pts[1], pts[2], hc::CYAN);
    p.triangle(pts[0], pts[2], pts[3], hc::CYAN);
    let mut ring = pts.to_vec();
    ring.push(pts[0]);
    p.polyline(&ring, hex("#0c1a1a"), 1.5);
}

/// The scatter ring's radius for a heavy weapon (js heavyweapons.js `heavyAimR`); `None`: the gun's own spread.
pub fn heavy_radius(h: &Heavy, c: &HeavyCfg, spread: f32, d: f32) -> Option<f32> {
    match h.kind? {
        "laser" => Some(0.35),
        "howitzer" => Some(if h.lvl >= 3 { c.how_scatter * c.how_l3 } else { 0.9 }),
        "salvo" => Some(c.salvo_scatter),
        "rail" => Some((spread * d * 0.5).max(0.3)),
        _ => None,
    }
}

/// What the sight remembers between frames: the gun on line last frame, and when it came on line (js `state.retH`).
#[derive(Resource, Default)]
pub struct RetMemory {
    aligned: bool,
    lock_t: f32,
}

/// Whether the field is in command mode (js `ordersOn() || state.menu`): the tactical pause, the radio held (F), or
/// the order menu.
pub fn command_cursor(vt: &Time<Virtual>, menu: Option<&OrderMenu>) -> bool {
    super::aids::orders_on(vt) || menu.is_some_and(|m| m.open.is_some())
}

/// Whether the game's state is the field (no state: a run without screens, always the field).
pub fn on_field(state: Option<&State<GameState>>) -> bool {
    state.is_none_or(|s| *s.get() == GameState::Play)
}

/// The system's pointer is hidden while the field is on screen and playing: the game draws its own (js canvas
/// `cursor: none`). On every menu (the title, the campaign's map, the workshop, the screens over a stopped field) the
/// pointer shows.
pub fn hide_pointer(screen: Res<Screen>, state: Option<Res<State<GameState>>>, mission: Option<Res<Mission>>, mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    let field = *screen == Screen::Play && on_field(state.as_deref()) && mission.is_none_or(|m| m.outcome == Outcome::Playing);
    for mut c in &mut cursors {
        if c.visible == field {
            c.visible = !field;
        }
    }
}

/// What the sight draws from: the tank and its aim, its weapons, what is in the field. Drawn with [`Self::draw`]
/// through any projection of the world, so another view of the field (a lens round the cursor) shows the same sight.
#[derive(SystemParam)]
pub struct SightScene<'w, 's> {
    cfg: Res<'w, GameConfig>,
    vt: Res<'w, Time<Virtual>>,
    controls: Res<'w, PlayerControls>,
    mem: Res<'w, RetMemory>,
    map: Option<Res<'w, VoxelMap>>,
    battle: Option<Res<'w, Battle>>,
    fleet: Option<Res<'w, Fleet>>,
    seen: Option<Res<'w, super::interface::SeenVehs>>,
    heavy: Option<Res<'w, Heavy>>,
    hcfg: Option<Res<'w, HeavyCfg>>,
    cat: Option<Res<'w, Catalog>>,
    lo: Option<Res<'w, Loadout>>,
    tanks: Query<'w, 's, (&'static Tank, &'static Gun, &'static Sight)>,
}

/// A Horde vehicle under the ring, or (a flat round) the first one across the gun's line on its way there (js
/// `retFaces`): its four faces round it, the one this shot meets lit, the plate, its thickness and the odds of the
/// loaded round (js `retRoundOn`, `armourOdds`, iteration 193). The gun's rounds only: a heavy weapon shows none.
#[allow(clippy::too_many_arguments)]
fn draw_faces(p: &mut Paint, proj: &dyn Fn(Vec3) -> Option<Vec2>, map: &VoxelMap, cfg: &GameConfig, tk: &Tank, gun: &Gun, fleet: &Fleet, seen: Option<&super::interface::SeenVehs>, c: Vec3, flat: bool) {
    let Some(r) = fleet.arm.as_ref() else { return };
    let p0 = tk.pos;
    let l = c.xz() - p0;
    let l2 = l.length_squared().max(1.0);
    let mut best: Option<(f32, usize)> = None;
    // one the fog hides shows nothing (C2)
    // nor one beside us (an allied Rats hull: unit_marks::fleet_foe)
    for (i, v) in fleet.vehs.iter().enumerate().filter(|(_, v)| v.hit.alive() && super::unit_marks::fleet_foe(fleet, v) && seen.is_none_or(|sv| sv.shows(v.d.id))) {
        let d = v.d.pos.distance(c.xz());
        let score = if d < v.d.rad + 0.8 {
            d - 1e3
        } else if flat {
            let t = ((v.d.pos - p0).dot(l) / l2).clamp(0.0, 1.0);
            if (p0 + l * t).distance(v.d.pos) >= v.d.rad + 0.2 {
                continue;
            }
            t
        } else {
            continue;
        };
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, i));
        }
    }
    let Some((_, i)) = best else { return };
    let v = &fleet.vehs[i];
    let Some(pl) = fleet.plates.get(v.kind) else { return };
    let at = Vec3::new(v.d.pos.x, v.y, v.d.pos.y);
    let body = Body { at, heading: v.d.heading, turret_yaw: v.turret_yaw, rad: v.d.rad, plates: pl };
    // the round from the gun as it is now at the hull's middle; hull-down toward the tank, the turret takes it
    let from = Vec3::new(p0.x, tk.y + 2.4, p0.y);
    let aim = body.centre(false);
    let mut g = geom(&body, aim, aim - from, r.scale);
    if !g.turret && g.face != Face::Top && pl.turret.is_some() && v.hit.crest.covers(p0 - v.d.pos) {
        let t = body.centre(true);
        let tg = geom(&body, t, t - from, r.scale);
        if tg.turret {
            g = tg;
        }
    }
    let range = (v.d.pos - p0).length();
    // the loaded Colpo's type and penetration (production/piano-armi.md step C)
    let (dt, pen) = match cfg.shell.get(gun.loaded).map(|s| crate::systems::hittable::colpo(s, &cfg.gun, range)) {
        Some((dt, pen)) if pen >= 0.0 => (dt, pen),
        Some((dt, _)) => (dt, r.pen_he),
        None => (DType::He, r.pen_he),
    };
    let pierce = matches!(dt, DType::Ap | DType::Heat);
    let o = odds(r, &g, dt, pen, 75.0);
    let col = if o.p_pen >= 0.8 {
        hex("#8fd18a")
    } else if o.p_pen >= 0.2 {
        ret::part()
    } else {
        ret::bad()
    };
    // the four faces round it; of the two sides the one facing the tank is lit
    let (fa, ra) = (cfg.combat.armor_front_arc_deg.to_radians(), cfg.combat.armor_rear_arc_deg.to_radians());
    let (rr, h, gap) = (v.d.rad + 1.1, v.d.heading, 0.07);
    let to_tank = ang_diff(h, (p0.x - v.d.pos.x).atan2(p0.y - v.d.pos.y));
    let faces = [(Face::Front, -fa, fa), (Face::Side, fa, PI - ra), (Face::Rear, PI - ra, PI + ra), (Face::Side, PI + ra, TAU - fa)];
    for (k, a0, a1) in faces {
        let mid = ang_diff(0.0, (a0 + a1) / 2.0);
        let lit = k == g.face && (k != Face::Side || mid.signum() == to_tank.signum());
        let arc: Vec<Vec2> = ground_arc(map, v.d.pos, rr, h + a0 + gap, h + a1 - gap, 16, 0.35).into_iter().filter_map(proj).collect();
        if lit {
            stroke(p, &arc, col, 4.0, None, false);
        } else {
            stroke(p, &arc, alpha(rgba(230, 225, 214, 0.7), 0.45), 1.6, None, false);
        }
    }
    if let Some(q) = proj(at + Vec3::Y * 3.4) {
        let pct = |x: f32| format!("{}%", (x * 100.0).round());
        let line = if pierce {
            format!("perfora {}{}", pct(o.p_pen), if o.p_ric > 0.05 { format!(" · rimbalza {}", pct(o.p_ric)) } else { String::new() })
        } else if o.p_pen > 0.0 {
            "perfora".to_string()
        } else {
            "non perfora, graffia".to_string()
        };
        p.text(format!("{}{} {} mm", if g.turret { "torretta, " } else { "" }, face_name(g.face), g.mm.round()), q.x, q.y - 16.0, 13.0, col, Align::Center);
        p.text(line, q.x, q.y, 14.0, col, Align::Center);
    }
}

/// The cursor: the command arrow in command mode, the convergence sight while driving (js `drawCursor`,
/// `drawReticle`).
#[allow(clippy::too_many_arguments)]
pub fn draw_reticle(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    scene: SightScene,
    (mission, menu): (Option<Res<Mission>>, Option<Res<OrderMenu>>),
    cams: Query<(&Camera, &GlobalTransform), With<super::camera::RtsCamera>>,
    script: Res<ScriptCursor>,
    (state, xc, actives): (Option<Res<State<GameState>>>, Option<Res<super::expanded_card::Expanded>>, Option<Res<crate::systems::active::Actives>>),
) -> Result<(), String> {
    if *screen != Screen::Play || !on_field(state.as_deref()) || mission.as_ref().is_some_and(|m| m.outcome != Outcome::Playing) {
        return Ok(());
    }
    let p = &mut *paint;
    let scale = p.scale;
    let cam = cams.iter().next();
    let proj = |w: Vec3| cam.and_then(|(cam, gt)| to_screen(cam, gt, w, scale));
    // an automatic run puts the mouse on a point of the world
    let scripted = script.0.and_then(proj);
    let mouse = scripted.unwrap_or(p.mouse);
    if mouse.x < -1e5 {
        return Ok(());
    }
    // over the interface, and in the tactical pause, the director's pointer (hud.rs `draw_pointer`), not the sight
    // an ability waiting for its point: the pointer and its preview (super::aim_preview)
    let aiming = super::aim_preview::picking(actives.as_deref(), xc.as_deref());
    if command_cursor(&scene.vt, menu.as_deref()) || aiming || (scripted.is_none() && p.over_ui()) {
        return Ok(());
    }
    scene.draw(p, &proj, mouse);
    Ok(())
}

/// Each frame, before the sight is drawn: when the gun comes on line ([`RetMemory`]; its swell in [`SightScene::draw`]).
pub fn mark_lock(vt: Res<Time<Virtual>>, tanks: Query<(&Tank, &Sight)>, mut mem: ResMut<RetMemory>) {
    let Ok((tk, sight)) = tanks.single() else { return };
    let Some(a) = sight.aim else { return };
    if tk.aligned && !mem.aligned && !a.out_of_range {
        mem.lock_t = vt.elapsed_secs();
    }
    mem.aligned = tk.aligned;
}

impl SightScene<'_, '_> {
    /// The sight on `p`: every point of the world through `proj` (its place on the layer, `None` off it), the cross at
    /// `mouse`. Lines and texts keep their pixels whatever the projection's scale. Without a tank or an aim, the cross only.
    pub fn draw(&self, p: &mut Paint, proj: &dyn Fn(Vec3) -> Option<Vec2>, mouse: Vec2) {
        let (cfg, vt, controls, mem) = (&*self.cfg, &*self.vt, &*self.controls, &*self.mem);
        let (battle, fleet, seen_vehs) = (&self.battle, &self.fleet, &self.seen);
        let (heavy, hcfg, cat, lo) = (&self.heavy, &self.hcfg, &self.cat, &self.lo);
        let tm = &cfg.tank_model;
        let alive = battle.as_ref().is_none_or(|b| b.tank_hp > 0.0);
        let (Ok((tk, gun, sight)), Some(map)) = (self.tanks.single(), self.map.as_deref()) else {
            cross(p, mouse, tm.cross_gap_px, tm.cross_len_px);
            return;
        };
        let (Some(a), Some(surf), true) = (sight.aim, sight.surface, alive) else {
            cross(p, mouse, tm.cross_gap_px, tm.cross_len_px);
            return;
        };
        let projs = |it: &mut dyn Iterator<Item = Vec3>| it.filter_map(proj).collect::<Vec<_>>();
        let t = vt.elapsed_secs();
        let ready = gun.reload <= 0.0;
        let h = heavy.as_deref().filter(|h| h.kind.is_some());
        let kind = h.and_then(|h| h.kind);
        let grey = h.is_some_and(|h| (h.kind == Some("howitzer") && h.why.is_some()) || (h.kind == Some("laser") && h.lock));
        let line = &sight.line;
        let hit = line.obstructed().is_some();
        let coax = controls.coax;
        let col = if a.out_of_range || grey {
            ret::grey()
        } else if hit {
            ret::bad()
        } else if tk.aligned && ready {
            ret::ready()
        } else {
            ret::amber()
        };
        // the swell as the gun comes on line (the click is sound.rs's)
        let snap = (1.0 - (t - mem.lock_t) / tm.snap_s.max(1e-3)).max(0.0) * tm.snap;
        let sc = 1.0 + snap + gun.recoil * 0.12;
        let dim = if coax { tm.coax_dim } else { 1.0 };
        let fade = |c: Color| alpha(c, dim);
        // a lobbed round's arc, red past what is in the way, its top marked, its least range round the tank
        let n = line.pts.len().saturating_sub(1);
        if line.curved && n > 0 {
            let end = line.block.unwrap_or(n);
            let (mut aa, mut bb) = (Vec::new(), Vec::new());
            let mut top = 0;
            for (k, q) in line.pts.iter().enumerate() {
                if q.y > line.pts[top].y {
                    top = k;
                }
                if let Some(s) = proj(*q + Vec3::Y * 0.05) {
                    if k <= end { aa.push(s) } else { bb.push(s) }
                }
            }
            if let (Some(&last), false) = (aa.last(), bb.is_empty()) {
                bb.insert(0, last);
            }
            stroke(p, &aa, fade(if a.out_of_range { ret::grey() } else { rgba(240, 166, 74, 0.85) }), 1.5, Some([3.0, 5.0]), false);
            if !bb.is_empty() {
                stroke(p, &bb, fade(ret::bad()), 1.8, Some([3.0, 4.0]), false);
            }
            if top > 0 && top < n
                && let Some(s) = proj(line.pts[top])
            {
                dot(p, s, 2.6, fade(ret::amber()));
            }
            // the least range: only as the mouse comes near it, a stretch of it facing the mouse, stronger the closer
            let least = cat.as_deref().zip(lo.as_deref()).and_then(|(c, l)| c.weapon(&l.weapon)).map_or(0.0, |w| w.min_m);
            if least > 0.0
                && let Some(m3) = controls.mouse
            {
                let dm = (m3.xz() - tk.pos).length();
                let near = 1.0 - (dm - least) / (least * 0.6);
                if near > 0.0 {
                    let am = (m3.x - tk.pos.x).atan2(m3.z - tk.pos.y);
                    let arc = ground_arc(map, tk.pos, least, am - 0.8, am + 0.8, 24, 0.3);
                    let c = if dm < least { ret::bad() } else { ret::amber() };
                    stroke(p, &projs(&mut arc.into_iter()), alpha(c, dim * near.min(1.0) * 0.8), 1.6, Some([4.0, 5.0]), false);
                }
            }
        } else if let Some(b) = line.obstructed() {
            // a straight round: only the stretch past what blocks it
            let bb = projs(&mut line.pts[b..].iter().map(|q| *q + Vec3::Y * 0.05));
            stroke(p, &bb, fade(ret::bad()), 1.8, Some([5.0, 4.0]), false);
        }
        if hit && let Some(s) = proj(surf.c) {
            for (u, v) in [(Vec2::new(-7.0, -7.0), Vec2::new(7.0, 7.0)), (Vec2::new(-7.0, 7.0), Vec2::new(7.0, -7.0))] {
                stroke(p, &[s + u, s + v], fade(ret::bad()), 2.4, None, false);
            }
        }
        // the ring: where the gun would hit now, as big as its scatter, lying on what the round meets
        let dd = (surf.c.xz() - tk.pos).length();
        let hr = h.zip(hcfg.as_deref()).and_then(|(h, c)| heavy_radius(h, c, gun.spread, dd));
        let r = hr.unwrap_or_else(|| (gun.spread * dd).max(tm.ring_min_m));
        let kl = if hr.is_some() || matches!(kind, Some("rail" | "laser")) { 1.0 } else { cfg.gun.spread_long.sqrt() };
        let (ra, rb) = (r * kl * sc, r / kl * sc);
        // (on the point itself, not lifted off it: drawn over the picture, a lift only moved it up from the cross)
        let ring = projs(&mut surf.ellipse(ra, rb, 0.0, 56, 0.0, TAU));
        let on = tk.aligned && ready && !a.out_of_range && !hit && !grey;
        if on {
            // the glow when ready (the canvas' shadowBlur): a soft wide stroke under the line
            let mut closed = ring.clone();
            closed.extend(ring.first());
            p.polyline(&closed, alpha(rgba(244, 247, 242, 0.22), dim), tm.ring_w_px + 4.0);
            stroke(p, &ring, fade(col), tm.ring_w_px + 0.6, None, true);
        } else {
            stroke(p, &ring, fade(col), tm.ring_w_px, a.out_of_range.then_some([5.0, 5.0]), true);
        }
        // the reload: an arc round the ring filling clockwise from its top
        if !ready {
            let f = (1.0 - gun.reload / cfg.gun.reload_s.max(0.01)).clamp(0.0, 1.0);
            let pad = tm.reload_pad_m;
            let outer = projs(&mut surf.ellipse(ra + pad, rb + pad, 0.0, 64, 0.0, TAU));
            stroke(p, &ret_from(&outer, f), fade(ret::amber()), 3.2, None, false);
        }
        let cp = proj(surf.c);
        if let Some(s) = cp {
            dot(p, s, 2.2, fade(col));
        }
        // the swing: past traverse_deg an arc round the turret from where it points to where it is going
        let err = tk.aim_want.map_or(0.0, |w| ang_diff(tk.turret_yaw, w));
        if !tk.aligned && err.abs() > tm.traverse_deg.to_radians() {
            let steps = ((err.abs() * 20.0).round() as usize).max(6);
            let arc = projs(&mut ground_arc(map, tk.pos, tm.traverse_r_m, tk.turret_yaw, tk.turret_yaw + err, steps, 0.5).into_iter());
            stroke(p, &arc, fade(rgba(240, 166, 74, 0.85)), 2.6, None, false);
            if let Some(&e) = arc.last() {
                dot(p, e, 3.2, fade(ret::cream()));
            }
        }
        // the tether from the cross to the ring while the turret turns, fading as they meet
        if tm.tether && !tk.aligned
            && let Some(s) = cp
        {
            let k = (err.abs() / 0.3).min(1.0);
            p.line(mouse.x, mouse.y, s.x, s.y, alpha(ret::amber(), dim * (0.25 + 0.5 * k)), 1.2);
        }
        // a vehicle under the ring: its faces and what this round would do (not with the coax held, nor a heavy weapon)
        if !coax
            && h.is_none()
            && let Some(f) = fleet.as_deref()
        {
            draw_faces(p, proj, map, cfg, tk, gun, f, seen_vehs.as_deref(), surf.c, !line.curved);
        }
        // the coax held: its own dashed ring where its rounds go now, on the turret's line (it swings with the turret, not
        // with the cursor: the coax fires at once, gunnery::coax_sight), its heat round it, and the line to it
        if coax && let Some(s) = &sight.coax {
            let (heat, jam) = battle.as_deref().map_or((0.0, false), |b| (b.coax_heat, b.coax_jam));
            let blink = (t * 6.0).floor() as i64 % 2 == 1;
            let s_hit = s.blocked;
            let c2 = s.surface.c;
            let d2 = (s.p.xz() - tk.pos).length();
            // past its useful range the rounds still fly but hit weaker (B3): the ring goes grey and says so
            let far = d2 > cfg.combat.coax_range_m;
            let cc = if jam {
                ret::bad()
            } else if s_hit {
                hex("#ff9a7a")
            } else if s.short || far {
                hex("#b0a090")
            } else {
                ret::cream()
            };
            // the ring is the coax's own cone at that distance (B3): wider hot and on the move
            let moving = if tk.speed.abs() > 0.5 { cfg.combat.coax_move_k } else { 1.0 };
            let r2 = cfg.combat.coax_spread_mrad * 0.001 * (1.0 + heat * cfg.combat.mg_heat_spread) * moving * d2 + 0.25;
            stroke(p, &projs(&mut s.surface.ellipse(r2, r2, 0.0, 40, 0.0, TAU)), cc, 1.8, Some([4.0, 4.0]), true);
            // the rounds' line from the muzzle, and a cross where they come down (on what stands in the way, if anything)
            if let (Some(&a0), Some(&a1)) = (s.line.pts.first(), s.line.pts.last()) {
                stroke(p, &projs(&mut [a0, a1].into_iter()), cc.with_alpha(0.55), 1.0, Some([2.0, 5.0]), false);
                if let Some(q) = proj(s.surface.c) {
                    let k = if s_hit { 5.0 } else { 3.0 };
                    stroke(p, &[q + Vec2::new(-k, -k), q + Vec2::new(k, k)], cc, 1.4, None, false);
                    stroke(p, &[q + Vec2::new(-k, k), q + Vec2::new(k, -k)], cc, 1.4, None, false);
                }
            }
            let hcol = if jam {
                if blink { ret::bad() } else { hex("#7a2a1a") }
            } else if heat > 0.75 {
                ret::bad()
            } else if heat > 0.45 {
                ret::amber()
            } else {
                ret::part()
            };
            let band = projs(&mut s.surface.ellipse(r2 + 0.45, r2 + 0.45, 0.0, 48, 0.0, TAU));
            stroke(p, &ret_from(&band, if jam { 1.0 } else { heat }), hcol, 3.0, None, false);
            if let Some(q) = proj(c2 + Vec3::Y * 0.6) {
                if jam {
                    p.text("INCEPPATA", q.x, q.y - 14.0, 12.0, ret::bad(), Align::Center);
                } else if s.short {
                    p.text("MG fuori portata", q.x, q.y - 14.0, 11.0, hex("#d8c8a8"), Align::Center);
                } else if far {
                    p.text("MG lontana: colpi deboli", q.x, q.y - 14.0, 11.0, hex("#d8c8a8"), Align::Center);
                }
            }
        }
        // the gunner's own target when he fires the coax alone (js loadout.js `tankSystems`): a chevron over him
        if let Some(q) = battle.as_deref().and_then(|b| b.coax_auto).and_then(|ca| proj(ca + Vec3::Y * 0.8)) {
            stroke(p, &[q + Vec2::new(-6.0, -5.0), q + Vec2::new(0.0, 1.0), q + Vec2::new(6.0, -5.0)], ret::cream(), 1.6, None, false);
        }
        cross(p, mouse, tm.cross_gap_px, tm.cross_len_px);
    }
}

/// The mouse of an automatic run, a point of the world (`--sight`): the sight is drawn there instead of at the
/// system's pointer.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct ScriptCursor(pub Option<Vec3>);

/// Where the `--sight` run is.
#[derive(Default)]
pub struct SightRun {
    phase: u8,
    t0: f32,
    exit_at: u32,
    wall: Option<Vec3>,
    clear: Option<Vec3>,
    foe: Option<Vec2>,
}

/// A point `d` metres from the tank on bearing `yaw`, on the ground.
fn ground_point(map: &VoxelMap, tank: &Tank, yaw: f32, d: f32) -> Vec3 {
    let (x, z) = (tank.pos.x + yaw.sin() * d, tank.pos.y + yaw.cos() * d);
    Vec3::new(x, map.height_at(x, z), z)
}

/// What a point the `--sight` run looks for must show.
#[derive(Clone, Copy, PartialEq)]
enum Want {
    /// A clear line to open ground, at least `min_off` radians off the turret.
    Clear { min_off: f32 },
    /// A wall in the way: the line stopped at least 8 m out by something standing 1.5 m over the point's ground.
    Wall,
}

/// The first point on the ground round the tank (bearings every 5 degrees, 14 to 40 m out) that shows `want` and that
/// `seen` says is well inside the screen.
fn pick(cfg: &GameConfig, map: &VoxelMap, tank: &Tank, want: Want, seen: &dyn Fn(Vec3) -> bool) -> Option<Vec3> {
    for k in 0..72 {
        let yaw = tank.turret_yaw + (k as f32 * 5.0).to_radians();
        let mut t = tank.clone();
        t.turret_yaw = yaw;
        t.aligned = true;
        for d in [14.0, 18.0, 22.0, 26.0, 30.0, 34.0, 40.0] {
            let to = ground_point(map, &t, yaw, d);
            if !seen(to) {
                continue;
            }
            let line = crate::systems::gunnery::line_of_fire(&cfg.gun, map, &t, to);
            let ok = match (want, line.obstructed()) {
                (Want::Clear { min_off }, None) => ang_diff(tank.turret_yaw, yaw).abs() >= min_off,
                (Want::Wall, Some(b)) => {
                    let q = line.pts[b];
                    (q.xz() - t.pos).length() > 8.0 && map.height_at(q.x, q.z) > to.y + 1.5
                }
                _ => false,
            };
            if ok {
                return Some(to);
            }
        }
    }
    None
}

/// `--sight`: the gunner's sight in each of its states, a screenshot of each (porting gaps, "carro e puntamento"):
/// the turret swinging after a shot (the reload arc, the tether, the traverse arc), on line and loaded, a wall in the
/// way, the coax held, a Horde vehicle under the ring, and the tactical pause with the command arrow. Every point is
/// picked on screen, clear of the HUD's panels.
#[allow(clippy::too_many_arguments)]
pub fn drive_sight_run(
    (mode, cfg, real, frames): (Res<crate::core::RunMode>, Res<GameConfig>, Res<Time<Real>>, Res<bevy::diagnostic::FrameCount>),
    map: Option<Res<VoxelMap>>,
    mut vt: ResMut<Time<Virtual>>,
    (mut controls, mut cursor, paint): (ResMut<PlayerControls>, ResMut<ScriptCursor>, Res<Paint>),
    fleet: Option<ResMut<Fleet>>,
    tanks: Query<(&Tank, &Gun)>,
    cams: Query<(&Camera, &GlobalTransform), With<super::camera::RtsCamera>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<SightRun>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let crate::core::RunMode::Sight { dir, exit_after } = &*mode else { return };
    let (Some(map), Ok((tank, gun)), Some((cam, gt))) = (map, tanks.single(), cams.iter().next()) else { return };
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
        println!("rustline mirino: {name}");
    };
    let (w, h, scale) = (paint.w, paint.h, paint.scale);
    let seen = |p: Vec3| to_screen(cam, gt, p, scale).is_some_and(|s| s.x > 420.0 && s.x < w - 330.0 && s.y > 240.0 && s.y < h - 80.0);
    let t = real.elapsed_secs();
    let aim = |c: &mut PlayerControls, cur: &mut ScriptCursor, p: Vec3| {
        c.mouse = Some(p);
        cur.0 = Some(p);
    };
    match st.phase {
        0 if t >= cfg.mission_run.start_after_s => {
            let Some(p) = pick(&cfg, &map, tank, Want::Clear { min_off: 70f32.to_radians() }, &seen) else { return };
            st.wall = pick(&cfg, &map, tank, Want::Wall, &seen);
            st.clear = Some(p);
            aim(&mut controls, &mut cursor, p);
            controls.trigger = true;
            (st.t0, st.phase) = (t, 1);
        }
        1 if t - st.t0 >= 0.6 => {
            controls.trigger = false;
            shot(&mut commands, "carro-mirino-a-brandeggio.png");
            (st.t0, st.phase) = (t, 2);
        }
        2 if t - st.t0 >= 1.0 && tank.aligned && gun.reload <= 0.0 => {
            shot(&mut commands, "carro-mirino-b-pronto.png");
            if let Some(w) = st.wall {
                aim(&mut controls, &mut cursor, w);
            }
            (st.t0, st.phase) = (t, 3);
        }
        3 if t - st.t0 >= 1.5 && tank.aligned => {
            if st.wall.is_some() {
                shot(&mut commands, "carro-mirino-c-muro.png");
            } else {
                println!("rustline mirino: nessun muro intorno al carro, scena saltata");
            }
            if let Some(p) = st.clear {
                aim(&mut controls, &mut cursor, p);
            }
            controls.coax = true;
            (st.t0, st.phase) = (t, 4);
        }
        4 if t - st.t0 >= 1.6 => {
            shot(&mut commands, "carro-mirino-d-coassiale.png");
            controls.coax = false;
            // a Horde tank on open ground in view
            if let (Some(mut f), Some(p)) = (fleet, pick(&cfg, &map, tank, Want::Clear { min_off: 0.0 }, &seen)) {
                f.ask(crate::horde::Spawn { kind: "r_tank".into(), at: p.xz(), spread: 0.0, tier: 1, band: None, wps: Vec::new(), alert: None, hp_k: 1.0, title: None });
                st.foe = Some(p.xz());
            }
            (st.t0, st.phase) = (t, 5);
        }
        5 | 6 => {
            // the vehicle asked for, followed while it moves
            let near = st.foe.zip(fleet.as_deref()).and_then(|(p, f)| f.vehs.iter().filter(|v| v.hit.alive() && v.d.pos.distance(p) < 12.0).min_by(|a, b| a.d.pos.distance(p).total_cmp(&b.d.pos.distance(p))));
            if let Some(v) = near {
                aim(&mut controls, &mut cursor, Vec3::new(v.d.pos.x, v.y, v.d.pos.y));
            }
            if st.phase == 5 && (near.is_some() || t - st.t0 >= 3.0) {
                if near.is_none() {
                    println!("rustline mirino: nessun mezzo della Horde in vista");
                }
                (st.t0, st.phase) = (t, 6);
            } else if st.phase == 6 && t - st.t0 >= 2.0 {
                shot(&mut commands, "carro-mirino-e-corazza.png");
                vt.pause();
                (st.t0, st.phase) = (t, 7);
            }
        }
        7 if t - st.t0 >= 1.0 => {
            shot(&mut commands, "carro-mirino-f-comando.png");
            st.exit_at = frames.0 + exit_after;
            st.phase = 8;
        }
        8 if frames.0 >= st.exit_at => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

/// Points of a ring on the ground round `c` (x, z) at radius `r` from bearing `a0` to `a1` (0 along +z), lifted
/// `lift` off the ground (js `retGroundArc`).
pub fn ground_arc(map: &VoxelMap, c: Vec2, r: f32, a0: f32, a1: f32, n: usize, lift: f32) -> Vec<Vec3> {
    let n = n.max(1);
    (0..=n)
        .map(|i| {
            let t = a0 + (a1 - a0) * i as f32 / n as f32;
            let (x, z) = (c.x + t.sin() * r, c.y + t.cos() * r);
            Vec3::new(x, map.height_at(x, z) + lift, z)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_cut_a_line_into_on_and_off_stretches_across_its_corners() {
        // Arrange: an L of 10 + 10 px, dashes of 4 on and 4 off.
        let pts = [Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0)];
        // Act
        let d = dash_pieces(&pts, Some([4.0, 4.0]), None);
        let on: f32 = d.iter().map(|(a, b)| a.distance(*b)).sum();
        // Assert: 0-4, 8-12 and 16-20 are drawn, the dash over the corner (8-12) in two pieces.
        assert!((on - 12.0).abs() < 1e-3, "drawn {on}");
        assert_eq!(d.len(), 4);
        assert_eq!(dash_pieces(&pts, None, None).len(), 2);
    }

    #[test]
    fn a_point_far_off_the_screen_gives_dashes_only_where_the_line_crosses_it() {
        // Arrange: the desert's case, a ring point projected some 570 000 px away and one near the middle.
        let pts = [Vec2::new(-361_382.0, 444_166.0), Vec2::new(640.0, 360.0)];
        let screen = Rect::new(-64.0, -64.0, 1344.0, 784.0);
        // Act
        let d = dash_pieces(&pts, Some([5.0, 5.0]), Some(screen));
        // Assert: a screen's worth of dashes, all on it, instead of some 57 000
        assert!(!d.is_empty() && d.len() < 200, "{} dashes", d.len());
        assert!(d.iter().all(|(a, b)| screen.contains(*a) && screen.contains(*b)));
        assert!(dash_pieces(&[Vec2::new(-9e5, -9e5), Vec2::new(-8e5, 9e5)], None, Some(screen)).is_empty());
    }

    #[test]
    fn the_reload_arc_starts_at_the_top_and_runs_clockwise_on_screen() {
        // Arrange: a circle of 8 screen points, closed (the first again at the end), y down as on screen.
        let mut ring: Vec<Vec2> = (0..8).map(|i| {
            let a = i as f32 / 8.0 * TAU;
            Vec2::new(a.cos(), a.sin()) * 10.0
        }).collect();
        ring.push(ring[0]);
        // Act
        let quarter = ret_from(&ring, 0.25);
        // Assert: from the top (least y) toward +x, a quarter of the way round.
        assert_eq!(quarter.len(), 3);
        assert!(quarter[0].y < -9.9, "starts at the top: {:?}", quarter[0]);
        assert!(quarter[2].x > 9.9, "ends at the right: {:?}", quarter[2]);
        assert!(ret_from(&ring, 0.0).is_empty());
    }
}
