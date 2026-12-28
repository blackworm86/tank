//! What an ability waiting for its point will do there, drawn on the ground under the cursor (the director,
//! 2026-12-28: «con la previe di cosa succederà sotto al cursore (lancio di fumogeni, salto del mech ecc.)»). Each
//! preview is worked out by the very functions of the effect: the canister's flight and the cloud it ends in
//! ([`active::smoke_flight`]), the jump's landing point, its fault and its arc ([`mech::jump_target`],
//! [`mech::landing_fault`], [`Jump::start`]), the turret's free spot ([`auto_turret::free_spot`]), the salvo's rockets
//! and their scatter, the order a soldier's power becomes ([`expanded_card::power_command`]) with its radius. Green
//! where it can be done, red with the reason where it cannot. Meanwhile the cursor is the arrow (hud.rs
//! `draw_pointer`), the sights are off (reticle.rs, mech_view.rs) and the guns keep still (point_gate.rs).

use bevy::prelude::*;

use super::{
    expanded_card::{Expanded, power_command, power_point},
    interface::{Screen, to_screen},
    paint::{Align, Paint, alpha, hex},
};
use crate::{
    config::GameConfig,
    systems::{
        PlayerControls,
        active::{self, Actives, SALVO, SmokeNade},
        auto_turret::{self, Turrets},
        combat::Battle,
        infantry::{Infantry, ground_y},
        jobs::Jobs,
        mech::{self, Jump, MechArms},
        obstacles::{Blockers, Over},
        orders::{Command, keeps_men},
        tank::Tank,
    },
    world::{VoxelMap, damage::men_reach_m},
};

/// One sign of a preview on the ground.
#[derive(Clone, Debug, PartialEq)]
pub enum Sign {
    /// How far it reaches: a thin ring round whoever does it.
    Reach(Vec2, f32),
    /// What it covers: a hatched disc.
    Area(Vec2, f32),
    /// A plain ring: what it may touch.
    Ring(Vec2, f32),
    /// A vehicle's plan: its middle, half its width and length, its bearing.
    Plan(Vec2, Vec2, f32),
    /// A sector: its apex, bearing, width (radians) and depth.
    Sector(Vec2, f32, f32, f32),
    /// A flight through the air.
    Flight(Vec<Vec3>),
    /// The way from the man to the point.
    Way(Vec2, Vec2),
    /// A point already laid, with its number.
    Mark(Vec2, usize),
}

/// What an ability would do where the cursor is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    /// Its signs.
    pub signs: Vec<Sign>,
    /// Where it happens.
    pub at: Vec2,
    /// Why it cannot be done there; `None`: it can.
    pub fault: Option<String>,
    /// A line beside the cursor.
    pub label: String,
}

/// Whether an ability waits for a point: a system armed or a soldier's power. The cursor is the arrow and the sights
/// are off.
pub fn picking(actives: Option<&Actives>, card: Option<&Expanded>) -> bool {
    actives.is_some_and(|a| a.armed.is_some()) || card.is_some_and(|x| x.aim.is_some())
}

/// The world a preview is worked out on.
pub struct Scene<'a> {
    /// The game's numbers.
    pub cfg: &'a GameConfig,
    /// The ground.
    pub map: &'a VoxelMap,
    /// The obstacles on it.
    pub blockers: Option<&'a Blockers>,
    /// The men.
    pub inf: Option<&'a Infantry>,
    /// The fight: the raiders' vehicles.
    pub battle: Option<&'a Battle>,
    /// The mech's rules.
    pub arms: Option<&'a MechArms>,
    /// The automatic turrets' rules.
    pub turrets: Option<&'a Turrets>,
    /// The trades' rules.
    pub jobs: Option<&'a Jobs>,
}

/// The preview of the system `id` armed, its cursor over `m`, on the tank `tk`; `a` the systems (the points already
/// laid, the rules).
pub fn of_system(id: &str, n: usize, a: &Actives, tk: &Tank, m: Vec2, w: &Scene) -> Preview {
    let reach = a.rules.reach(id);
    let p = active::within(tk.pos, m, reach);
    let mut v = Preview { signs: vec![Sign::Reach(tk.pos, reach)], at: p, ..default() };
    match id {
        "smoke" => {
            let nade = SmokeNade::thrown(tk.pos, tk.y, Vec3::new(p.x, ground_y(w.map, p), p.y));
            let path = active::smoke_flight(nade, 1.0 / w.cfg.sim.fixed_hz as f32, |x, z| w.map.height_at(x, z));
            v.at = path.last().map_or(p, |q| q.xz());
            v.signs.push(Sign::Flight(path));
            v.signs.push(Sign::Area(v.at, a.rules.smoke_r));
            v.label = format!("Fumo largo {:.0} m", a.rules.smoke_r * 2.0);
        }
        mech::JUMP_ID => {
            let Some(r) = w.arms.and_then(|x| x.rules.as_ref()) else { return v };
            let ground = Over(w.map, w.blockers);
            let to = mech::jump_target(r, tk.pos, m);
            v.at = to;
            v.fault = mech::landing_fault(&w.cfg.tank, r, &ground, to).map(str::to_string);
            let j = Jump::start(r, &ground, tk.pos, tk.y, to, tk.heading);
            v.signs.push(Sign::Flight((0..=24).map(|k| j.flight_at(k as f32 / 24.0)).collect()));
            v.signs.push(Sign::Plan(to, Vec2::new(w.cfg.tank.half_width_m, w.cfg.tank.half_length_m), tk.heading));
            v.signs.push(Sign::Ring(to, r.clear_m));
            v.label = "Atterra qui".into();
        }
        "auto_turret" => {
            let (Some(r), Some(inf)) = (w.turrets.and_then(|t| t.rules.as_ref()), w.inf) else { return v };
            match auto_turret::free_spot(&inf.nav, &w.cfg.pathing, p, r.free_m) {
                Some(s) => {
                    v.at = s;
                    v.signs.push(Sign::Plan(s, Vec2::splat(TURRET_HALF_M), 0.0));
                    // the arrow covers so small a plan: a ring round it
                    v.signs.push(Sign::Ring(s, TURRET_HALF_M * 2.0));
                    v.signs.push(Sign::Ring(s, r.range_m));
                    v.label = format!("Torretta: tira a {:.0} m", r.range_m);
                }
                None => {
                    v.signs.push(Sign::Plan(p, Vec2::splat(TURRET_HALF_M), 0.0));
                    v.fault = Some("terreno non libero".into());
                }
            }
        }
        _ => {
            // where the rockets may burst: their scatter and the burst past it
            let r = a.rules.rocket_scatter + SALVO.2;
            for (i, q) in a.pts.iter().enumerate() {
                v.signs.push(Sign::Area(q.xz(), r));
                v.signs.push(Sign::Mark(q.xz(), i + 1));
            }
            v.signs.push(Sign::Area(p, r));
            v.label = format!("Salva: punto {} di {n}", (a.pts.len() + 1).min(n));
        }
    }
    v
}

/// The automatic turret's plan, half a side, metres (its model's tripod).
const TURRET_HALF_M: f32 = 0.8;

/// The preview of the power `power` of man `(s, j)`, its order `order`, its cursor over `m`; `None` with the man gone.
pub fn of_power((s, j): (usize, usize), order: &str, m: Vec2, w: &Scene) -> Option<Preview> {
    let inf = w.inf?;
    let man = inf.squads.get(s)?.soldiers.get(j)?;
    let role = w.cfg.role.get(man.role)?;
    let mut v = Preview { at: m, ..default() };
    let reach = |v: &mut Preview| v.signs.push(Sign::Reach(man.pos, role.range_m));
    match power_command(order, (s, j), m, inf, w.battle, w.cfg) {
        Some(Command::Recon { at }) => {
            v.signs.push(Sign::Way(man.pos, at));
            v.signs.push(Sign::Ring(at, POINT_M));
            v.label = "Ricognizione fin qui".into();
        }
        Some(Command::Charge { at }) => {
            let r = men_reach_m(&w.cfg.damage, w.cfg.charge.kg, 0.0);
            v.signs.push(Sign::Way(man.pos, at));
            v.signs.push(Sign::Area(at, r));
            v.label = format!("Carica esplosiva, scoppio {r:.0} m");
        }
        Some(Command::Mines { at }) => {
            let t = &w.jobs?.trade;
            v.signs.push(Sign::Way(man.pos, at));
            v.signs.push(Sign::Area(at, t.mines_r_m));
            v.label = format!("{} mine", t.mines_n);
        }
        Some(Command::Heal { at }) => {
            let t = &w.jobs?.trade;
            v.signs.push(Sign::Way(man.pos, at));
            v.signs.push(Sign::Area(at, t.medic_radius));
            v.label = format!("Cura entro {:.0} m", t.medic_radius);
        }
        Some(Command::SuppArea { at, tip, face }) => {
            let o = &w.cfg.infantry.orders;
            let roles = std::iter::once(role.id.as_str()).chain(role.joins.iter().map(String::as_str));
            let (arc, depth) = o.sector_for(o.row(order), roles);
            v.signs.push(Sign::Sector(at, face, arc, depth));
            // he fires at the raider nearest the point within this of it (combat.rs, `Task::Area`), if it is in his reach
            v.signs.push(Sign::Ring(tip, w.cfg.ai.doctrine.area_r_m));
            v.label = "Fuoco di soppressione".into();
            if man.pos.distance(tip) > role.range_m {
                v.fault = Some(format!("oltre il suo tiro, {:.0} m", role.range_m));
            }
        }
        Some(Command::Rpg(id) | Command::AntiMat(id)) => {
            reach(&mut v);
            let hull = w.battle.and_then(|b| b.hulls.iter().find(|h| h.id == id))?;
            v.at = hull.at.xz();
            v.signs.push(Sign::Way(man.pos, v.at));
            v.signs.push(Sign::Ring(v.at, w.cfg.infantry.ride.pick_m));
            v.label = if order == "rpg" { "Razzo su questo mezzo".into() } else { "Colpo su questo mezzo".into() };
        }
        _ => {
            if matches!(order, "rpg" | "anti_mat") {
                reach(&mut v);
            }
            v.signs.push(Sign::Ring(m, POINT_M));
            v.fault = Some(if matches!(order, "rpg" | "anti_mat") { "indica un mezzo nemico" } else { "qui non si può" }.into());
        }
    }
    if let Some(why) = keeps_men(&inf.squads[s]) {
        v.fault = Some(why.into());
    }
    Some(v)
}

/// A point's ring, metres.
const POINT_M: f32 = 0.9;

/// It can be done here; it cannot.
const GOOD: &str = "#7dff6a";
/// See [`GOOD`].
const BAD: &str = "#ff4a38";
/// The same said in words: lighter, to be read on the dark box as well as the green is.
const BAD_TEXT: &str = "#ffa08c";
/// How far an area's edge may rise or fall from its middle's height, the share of its radius.
const EDGE_K: f32 = 0.3;
/// Hatching: metres between two lines of an area.
const HATCH_M: f32 = 1.1;

/// Each frame, under the panels: the preview of the ability waiting for its point.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn draw_preview(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
    map: Option<Res<VoxelMap>>,
    controls: Res<PlayerControls>,
    (actives, card): (Option<Res<Actives>>, Option<Res<Expanded>>),
    (blockers, inf, battle): (Option<Res<Blockers>>, Option<Res<Infantry>>, Option<Res<Battle>>),
    (arms, turrets, jobs): (Option<Res<MechArms>>, Option<Res<Turrets>>, Option<Res<Jobs>>),
    tanks: Query<&Tank>,
    cams: Query<(&Camera, &GlobalTransform), With<super::camera::RtsCamera>>,
) {
    let (Some(map), Some(m), Some((cam, gt))) = (map, controls.ground, cams.iter().next()) else { return };
    if *screen != Screen::Play || !picking(actives.as_deref(), card.as_deref()) {
        return;
    }
    let w = Scene {
        cfg: &cfg,
        map: &map,
        blockers: blockers.as_deref(),
        inf: inf.as_deref(),
        battle: battle.as_deref(),
        arms: arms.as_deref(),
        turrets: turrets.as_deref(),
        jobs: jobs.as_deref(),
    };
    let v = match (card.as_deref().and_then(|x| x.aim.as_ref()), actives.as_deref().and_then(|a| Some((a, a.armed.as_ref()?))), tanks.single()) {
        (Some(aim), ..) => {
            let at = power_point(&aim.order, m.xz(), controls.mouse, w.battle.map_or(&[], |b| &b.hulls), cfg.infantry.ride.pick_m);
            of_power(aim.man, &aim.order, at, &w)
        }
        (None, Some((a, (id, n))), Ok(tk)) => Some(of_system(id, *n, a, tk, m.xz(), &w)),
        _ => None,
    };
    let Some(v) = v else { return };
    let p = &mut *paint;
    // over the interface the click is the interface's: only what is already laid stays drawn
    if p.over_ui() {
        return;
    }
    let scale = p.scale;
    draw(p, &v, |q| to_screen(cam, gt, q, scale), |q| ground_y(&map, q));
}

/// A line of a sign, dark under its colour so it reads on any ground.
fn stroke(p: &mut Paint, a: Vec2, b: Vec2, col: Color, lw: f32) {
    p.line(a.x, a.y, b.x, b.y, alpha(Color::BLACK, 0.55), lw + 2.0);
    p.line(a.x, a.y, b.x, b.y, col, lw);
}

/// Draws a preview: `to` a world point on the screen, `top` the ground's height at a point.
fn draw(p: &mut Paint, v: &Preview, to: impl Fn(Vec3) -> Option<Vec2>, top: impl Fn(Vec2) -> f32) {
    let col = hex(if v.fault.is_some() { BAD } else { GOOD });
    let on = |q: Vec2| to(Vec3::new(q.x, top(q) + 0.2, q.y));
    // an area's edge follows the ground, not the roofs and walls it crosses: near its middle's height
    let near = |mid: Vec2, r: f32| {
        let y0 = top(mid);
        let (lo, hi) = (y0 - r * EDGE_K, y0 + r * EDGE_K);
        move |y: f32| y.clamp(lo, hi)
    };
    let trace = |p: &mut Paint, s: &[Option<Vec2>], col: Color, lw: f32| {
        // the dark first, all along, so no joint is cut
        for (c, w) in [(alpha(Color::BLACK, 0.55), lw + 2.0), (col, lw)] {
            for q in s.windows(2) {
                if let [Some(a), Some(b)] = q {
                    p.line(a.x, a.y, b.x, b.y, c, w);
                }
            }
        }
    };
    let chain = |p: &mut Paint, pts: &[Vec2], col: Color, lw: f32| {
        let s: Vec<Option<Vec2>> = pts.iter().map(|q| on(*q)).collect();
        trace(p, &s, col, lw);
    };
    let round = |at: Vec2, r: f32, n: usize| (0..=n).map(|k| at + Vec2::from_angle(k as f32 * std::f32::consts::TAU / n as f32) * r).collect::<Vec<_>>();
    for s in &v.signs {
        match s {
            Sign::Reach(at, r) => chain(p, &round(*at, *r, 72), alpha(Color::WHITE, 0.55), 1.0),
            Sign::Ring(at, r) => chain(p, &round(*at, *r, 48), col, 2.0),
            Sign::Area(at, r) => {
                let level = near(*at, *r);
                let on = |q: Vec2| to(Vec3::new(q.x, level(top(q)) + 0.2, q.y));
                let n = (2.0 * r / HATCH_M).floor().max(2.0) as i32;
                for k in 1..n {
                    let d = -r + 2.0 * r * k as f32 / n as f32;
                    let h = (r * r - d * d).max(0.0).sqrt();
                    let dir = Vec2::new(0.707, 0.707);
                    let mid = *at + Vec2::new(-dir.y, dir.x) * d;
                    // in steps, so the hatching lies on uneven ground
                    let m = (h / 1.5).ceil().max(1.0) as i32;
                    let pts: Vec<Option<Vec2>> = (0..=m).map(|i| on(mid + dir * (h * (2.0 * i as f32 / m as f32 - 1.0)))).collect();
                    for q in pts.windows(2) {
                        if let [Some(a), Some(b)] = q {
                            p.line(a.x, a.y, b.x, b.y, alpha(col, 0.4), 1.5);
                        }
                    }
                }
                let edge: Vec<Option<Vec2>> = round(*at, *r, 48).into_iter().map(on).collect();
                trace(p, &edge, col, 3.0);
            }
            Sign::Plan(at, half, yaw) => {
                let (f, r) = (Vec2::new(yaw.sin(), yaw.cos()), Vec2::new(yaw.cos(), -yaw.sin()));
                let c = |x: f32, z: f32| *at + r * (half.x * x) + f * (half.y * z);
                chain(p, &[c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0), c(-1.0, -1.0)], col, 3.0);
                // which way it faces
                chain(p, &[c(-0.6, 0.4), c(0.0, 0.9), c(0.6, 0.4)], col, 2.0);
            }
            Sign::Sector(at, face, arc, depth) => {
                let rim = |k: f32| (0..=24).map(|i| { let a = face - arc / 2.0 + arc * i as f32 / 24.0; *at + Vec2::new(a.sin(), a.cos()) * depth * k }).collect::<Vec<_>>();
                for k in [0.25, 0.5, 0.75] {
                    chain(p, &rim(k), alpha(col, 0.5), 1.0);
                }
                let mut edge = vec![*at];
                edge.extend(rim(1.0));
                edge.push(*at);
                // its sides in steps, on uneven ground
                let pts: Vec<Vec2> = edge.windows(2).flat_map(|q| (0..8).map(move |i| q[0].lerp(q[1], i as f32 / 8.0))).chain([*at]).collect();
                chain(p, &pts, col, 3.0);
            }
            Sign::Flight(path) => {
                let s: Vec<Option<Vec2>> = path.iter().map(|q| to(*q)).collect();
                for (i, q) in s.windows(2).enumerate().filter(|(i, _)| s.len() < 40 || i % 4 < 3) {
                    let _ = i;
                    if let [Some(a), Some(b)] = q {
                        stroke(p, *a, *b, col, 2.0);
                    }
                }
            }
            Sign::Way(a, b) => {
                let n = (a.distance(*b) / 1.5).ceil().max(1.0) as usize;
                for i in (0..n).step_by(2) {
                    chain(p, &[a.lerp(*b, i as f32 / n as f32), a.lerp(*b, (i + 1) as f32 / n as f32)], alpha(col, 0.8), 1.5);
                }
            }
            Sign::Mark(at, k) => {
                if let Some(q) = on(*at) {
                    let t = k.to_string();
                    p.fill_rect(q.x - 8.0, q.y - 9.0, 16.0, 18.0, Color::BLACK);
                    p.text_px(t, q.x, q.y, 14.0, col, Align::Center);
                }
            }
        }
    }
    // the line beside the cursor: what it does there, or why not
    let text = v.fault.as_deref().map_or_else(|| v.label.clone(), |f| format!("No: {f}"));
    if !text.is_empty() {
        let w = Paint::measure_px(&text, 14.0) + 12.0;
        // with the lens on, outside its ring
        let Some(at) = p.tag_at(p.mouse, Vec2::new(26.0, 22.0), Vec2::new(w, 22.0)) else { return };
        let (x, y) = (at.x.min(p.w - w), at.y);
        p.fill_rect(x, y, w, 22.0, alpha(Color::BLACK, 0.8));
        p.text_px(text, x + 6.0, y + 11.0, 14.0, hex(if v.fault.is_some() { BAD_TEXT } else { GOOD }), Align::Left);
    }
}
