//! The Horde's commander under F3 (design/percezione-informazione.md P10, «Prova»): the places marked on the stage, a
//! diamond on the ground by kind with its name and worth; each band's task, a line from the band to its place and the
//! task's name over it; the board of the tank's reports, orange rings; the orders on their way, a dashed line from the
//! radio post (or the runner) to the band, with the task and how it travels; over the radio's log, the commander's line: its
//! level, its places, its orders, its board, and whether its radio post has fallen. Nothing of it without F3 (but in
//! P10's proof, [`super::command_run`]), except a structure in the taking (design/ia-generale.md §4.1): a depot or the
//! radio post with one of ours inside and no defender left has a white bar over it, as a band that surrenders has,
//! always drawn.

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    presentation::{
        ai_view::AiDebug,
        interface::to_screen,
        paint::{Align, Paint, hex},
    },
    systems::{
        combat::Battle,
        command::{OrderVia, PlaceKind, Task},
        infantry::{Infantry, ground_y},
    },
    world::VoxelMap,
};

/// The colour of a place's kind.
fn kind_color(k: PlaceKind) -> Color {
    match k {
        PlaceKind::Ambush => hex("#ff5a3a"),
        PlaceKind::Choke | PlaceKind::Checkpoint => hex("#ffb02e"),
        PlaceKind::Rise => hex("#8fd0ff"),
        PlaceKind::Camp => hex("#c58bff"),
        PlaceKind::Depot | PlaceKind::Town | PlaceKind::Dam => hex("#d8d8d8"),
    }
}

/// The Italian name of a place's kind, for the F3 labels.
pub fn kind_name(k: PlaceKind) -> &'static str {
    match k {
        PlaceKind::Ambush => "agguato",
        PlaceKind::Choke => "strettoia",
        PlaceKind::Rise => "altura",
        PlaceKind::Camp => "campo",
        PlaceKind::Checkpoint => "posto di blocco",
        PlaceKind::Depot => "deposito",
        PlaceKind::Town => "borgo",
        PlaceKind::Dam => "diga",
    }
}

/// The colour of a task: holding grey-blue, lying in wait red, moving (reserve sent, hunt, flank) yellow, falling back
/// white.
fn task_color(t: Task) -> Color {
    match t {
        Task::Ambush(_) => hex("#ff5a3a"),
        Task::Reinforce(_) | Task::Hunt(_) | Task::Flank(..) => hex("#ffe14a"),
        Task::FallBack(_) => hex("#ffffff"),
        Task::Patrol(..) => hex("#7ee0a0"),
        _ => hex("#9fb4d8"),
    }
}

/// The bar over a structure in the taking: its width and height on the screen, and how high over the ground it is
/// drawn, metres. Only the look.
const TAKE_BAR: (f32, f32) = (64.0, 6.0);
/// See [`TAKE_BAR`].
const TAKE_BAR_UP_M: f32 = 4.0;
/// See [`TAKE_BAR`]: the bar is lifted this much on the screen, clear of the structure's own title.
const TAKE_BAR_LIFT: f32 = 30.0;

/// The commander's signs with F3 (see the module's doc), and the structures in the taking, always.
#[allow(clippy::too_many_arguments)]
pub fn draw_command(
    cfg: Res<GameConfig>,
    debug: Res<AiDebug>,
    battle: Option<Res<Battle>>,
    inf: Option<Res<Infantry>>,
    map: Res<VoxelMap>,
    cams: Query<(&Camera, &GlobalTransform), With<super::camera::RtsCamera>>,
    mut paint: ResMut<Paint>,
    mut gizmos: Gizmos,
) {
    let (Some(b), Some(inf)) = (battle, inf) else { return };
    let Some(c) = b.command.as_ref() else { return };
    let Ok((cam, gt)) = cams.single() else { return };
    let s = paint.scale;
    let ground = |p: Vec2| ground_y(&map, p) + 0.25;
    let at3 = |p: Vec2| Vec3::new(p.x, ground(p), p.y);
    // a structure in the taking, the Horde's cage in the opening: its name and how much of the take's time has passed,
    // always
    let mut bars: Vec<(Vec2, f32, &str)> =
        c.places.iter().enumerate().map(|(i, p)| (p.at, b.take_t.get(i).copied().unwrap_or(0.0), if c.radio_post == Some(i) { "presa del posto radio" } else { "presa del deposito" })).collect();
    if let Some(pr) = b.prison.as_ref().filter(|p| p.end.is_none()) {
        bars.push((pr.at, pr.take_s, "apertura della gabbia"));
    }
    for (at, held, label) in bars {
        if held <= 0.0 {
            continue;
        }
        let Some(q) = to_screen(cam, gt, at3(at) + Vec3::Y * TAKE_BAR_UP_M, s).map(|q| q - Vec2::Y * TAKE_BAR_LIFT) else { continue };
        let (w, h) = TAKE_BAR;
        let k = (held / cfg.ai.command.struct_take_s.max(0.01)).clamp(0.0, 1.0);
        paint.fill_rect(q.x - w * 0.5 - 1.0, q.y - 1.0, w + 2.0, h + 2.0, Color::srgb(0.1, 0.1, 0.12));
        paint.fill_rect(q.x - w * 0.5, q.y, (w * k).round(), h, Color::WHITE);
        paint.text_b(label, q.x, q.y - 16.0, 12.0, Color::WHITE, Align::Center);
    }
    if !debug.0 && super::command_run::prefix().is_none() {
        return;
    }
    // the places
    for (i, p) in c.places.iter().enumerate() {
        let col = kind_color(p.kind);
        let o = at3(p.at);
        let r = 1.6;
        let pts = [o + Vec3::X * r, o + Vec3::Z * r, o - Vec3::X * r, o - Vec3::Z * r];
        for k in 0..4 {
            gizmos.line(pts[k], pts[(k + 1) % 4], col);
        }
        gizmos.line(o, o + Vec3::new(p.face.sin(), 0.0, p.face.cos()) * 3.0, col.with_alpha(0.6));
        if c.radio_post == Some(i) {
            gizmos.line(o, o + Vec3::Y * 5.0, hex("#ff8a6a"));
        }
        if let Some(q) = to_screen(cam, gt, o + Vec3::Y * 1.2, s) {
            let post = if c.radio_post == Some(i) { " · radio" } else { "" };
            let fate = if c.taken(i) { " · preso" } else if c.lost(i) { " · perso" } else { "" };
            paint.text(format!("{} {:.2}{post}{fate}", kind_name(p.kind), p.value), q.x, q.y, 11.0, col, Align::Center);
        }
    }
    // each band's task
    for (bi, t) in c.tasks.iter().enumerate() {
        let (Some(t), Some(from)) = (*t, b.rep(&inf, bi)) else { continue };
        let col = task_color(t);
        let to = match t {
            Task::Hunt(p) | Task::Flank(p, _) => Some(p),
            _ => t.place().and_then(|p| c.places.get(p)).map(|p| p.at),
        };
        if let Some(to) = to {
            gizmos.line(at3(from) + Vec3::Y * 0.4, at3(to) + Vec3::Y * 0.4, col.with_alpha(0.7));
        }
        if let Some(q) = to_screen(cam, gt, at3(from) + Vec3::Y * 3.0, s) {
            paint.text(t.name(), q.x, q.y, 12.0, col, Align::Center);
        }
    }
    // the tank's reports
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for h in &b.hull_board {
        gizmos.circle(Isometry3d::new(at3(h.at), flat), 2.0, hex("#ff8a2a"));
        gizmos.circle(Isometry3d::new(at3(h.at), flat), 2.6, hex("#ff8a2a"));
    }
    // the orders on their way
    let post = c.radio_post.and_then(|p| c.places.get(p)).map(|p| p.at);
    for o in &c.orders {
        let Some(to) = b.rep(&inf, o.band) else { continue };
        let (from, how) = match o.via {
            OrderVia::Radio => (post, format!("radio {:.0} s", (o.due_t - b.t).max(0.0))),
            OrderVia::Voice => (post, format!("voce {:.0} s", (o.due_t - b.t).max(0.0))),
            OrderVia::Runner(rb, m) => (b.bands.get(rb).and_then(|band| inf.squads.get(band.squad)).and_then(|q| q.soldiers.get(m)).map(|m| m.pos), "staffetta".to_string()),
        };
        let col = hex("#ffe14a");
        if let Some(from) = from {
            let (a, z) = (at3(from) + Vec3::Y * 1.0, at3(to) + Vec3::Y * 1.0);
            let n = ((a.distance(z) / 2.0) as usize).max(1);
            for k in (0..n).step_by(2) {
                gizmos.line(a.lerp(z, k as f32 / n as f32), a.lerp(z, ((k + 1) as f32 / n as f32).min(1.0)), col);
            }
        }
        if let Some(q) = to_screen(cam, gt, at3(to) + Vec3::Y * 4.0, s) {
            paint.text(format!("ordine: {} ({how})", o.task.name()), q.x, q.y, 12.0, col, Align::Center);
        }
    }
    // the commander's line
    let line = format!(
        "COMANDANTE ORDA · livello {} · {} luoghi · {} ordini in viaggio · lavagna {} + carro {}{}",
        c.level,
        c.places.len(),
        c.orders.len(),
        b.board.len(),
        b.hull_board.len(),
        if c.cut { " · POSTO RADIO DISTRUTTO" } else { "" }
    );
    let (w, h) = (paint.w, paint.h);
    paint.text_b(line, w * 0.5, h - 102.0, 13.0, if c.cut { hex("#ff5a3a") } else { hex("#ffe14a") }, Align::Center);
    // its picture at the last thought (design/ia-generale.md §2.2-2.3): the alert, our men it knows of, the cap, its groups
    let p = &c.picture;
    let groups = if c.groups.is_empty() { String::new() } else { format!(" · gruppi: {}", c.groups.iter().map(|g| format!("{} {}", g.name, g.bands.len())).collect::<Vec<_>>().join(", ")) };
    // the attacks repulsed on this stage, and the fights it leaves alone for now (§2.4)
    let repulsed = if c.repulsed == 0 { String::new() } else { format!(" · respinti {}, in pausa {}", c.repulsed, c.lulls.len()) };
    let picture = format!("allerta: {} · noti {} uomini · tetto {:.1} · al più {} predoni per scontro{repulsed}{groups}", p.alert.name(), p.known_men, p.cap, p.cap_men);
    paint.text_b(picture, w * 0.5, h - 86.0, 12.0, hex("#ffe14a"), Align::Center);
}
