//! The lens played (`RUSTLINE_LENS_RUN=<folder>` with `--sandbox`; the director, 2026-12-28, super::lens): the middle
//! button's presses go in as the window's own events, each at its own instant and read by the frame after it, at the
//! game's pace and at a few frames a second; twenty taps and twenty turns, none taken for the other, the view still in
//! a tap; the aimed point the same with the lens on and off; photos. `RUSTLINE_LENS_ACTS` picks the parts:
//! `gesti`, `mira`, `uomo` (best with `RUSTLINE_FOG=0`), `nebbia`, `anteprima:<system>` (an ability under its arrow),
//! `misura` (with `[window] vsync` off). Exit 0 when
//! every check holds.

use std::path::PathBuf;

use bevy::{
    input::{
        ButtonState,
        mouse::{MouseButtonInput, MouseMotion},
    },
    prelude::*,
    window::{CursorMoved, PrimaryWindow, WindowEvent},
};

use super::{
    camera::RtsCamera,
    lens::{Lens, LensCanvas, LensCamera, MouseStep},
    paint::ScriptPointer,
    reticle::ScriptCursor,
};
use crate::{
    config::GameConfig,
    systems::{
        PlayerControls,
        combat::Battle,
        fog::Fog,
        infantry::{Infantry, Side, ground_y},
        pathing::NavGrid,
        sandbox::Sandbox,
        tank::Tank,
    },
    world::{VoxelMap, damage::ray_hit},
};

/// Seconds before the first step: the map built, the camera on the tank.
const SETTLE_S: f32 = 14.0;
/// A slow frame, seconds: about eight a second.
const SLOW_S: f32 = 0.12;
/// How far ahead of the tank the cursor lies when nothing else says, metres.
const AIM_M: f32 = 22.0;
/// Seconds the measure warms, and lasts, at each turn.
const WARM_S: f32 = 1.5;
/// See [`WARM_S`].
const MEASURE_S: f32 = 4.0;

/// One thing the run does.
#[derive(Clone, Debug)]
enum Act {
    /// Seconds passed.
    Wait(f32),
    /// The frames made slow, or not.
    Slow(bool),
    /// A press of the middle button: held this long, the cursor drawn this far, this long into the frame; is it a tap?
    Press { hold: f32, px: f32, tap: bool },
    /// The lens on or off, by its switch.
    Lens(bool),
    /// The tactical pause.
    Pause(bool),
    /// The cursor here, metres ahead and aside of the tank.
    Point(f32, f32),
    /// The mouse here on the screen, the interface's pixels, or the cursor on the world again.
    Mouse(Option<Vec2>),
    /// The aimed point here, metres ahead and aside of the tank, with the lens off and then on.
    Aim(f32, f32),
    /// A man standing this far to the screen's right, the camera this far, the cursor on his chest.
    Man(f32, f32),
    /// The cursor on the edge of what is seen, a raider standing past it.
    FogEdge,
    /// This ability waiting for its point (`None`: called off).
    Arm(Option<&'static str>),
    /// A photo.
    Photo(&'static str),
    /// The frame's time with the lens off and on, in turns.
    Measure,
}

/// Where the run is.
#[derive(Default)]
pub struct LensRun {
    acts: Vec<Act>,
    ready: bool,
    i: usize,
    t0: f32,
    n: usize,
    slow: bool,
    faults: usize,
    taps: (usize, usize),
    turns: (usize, usize),
    /// The press's steps still to give, each at its second.
    todo: Vec<(f32, MouseStep)>,
    was: (bool, f32),
    at: Option<Vec3>,
    aimed: Option<Vec3>,
    mouse: Option<Vec2>,
    /// The measure: milliseconds a frame off and on, the sum and count now.
    ms: [Vec<f64>; 2],
    sum: (f64, u32),
}

fn script() -> Vec<Act> {
    use Act::*;
    let want = std::env::var("RUSTLINE_LENS_ACTS").unwrap_or_else(|_| "gesti,mira".into());
    let has = |k: &str| want.split(',').any(|w| w.trim() == k);
    let mut s = Vec::new();
    if has("gesti") {
        for slow in [false, true] {
            s.extend([Slow(slow), Wait(1.0)]);
            for k in 0..20 {
                // a tap from a hundredth to a fifth of a second, up to 5 px of a hand's shake
                s.push(Press { hold: 0.01 + 0.01 * k as f32, px: (k % 6) as f32, tap: true });
                // a turn: a flick of a few pixels, a long drag, a still hold
                let (hold, px) = match k % 5 {
                    0 => (0.03, 9.0),
                    1 => (0.12, 25.0),
                    2 => (0.8, 160.0),
                    3 => (0.06, -60.0),
                    _ => (if slow { 0.6 } else { 0.35 }, 0.0),
                };
                s.push(Press { hold, px, tap: false });
            }
        }
        s.push(Slow(false));
    }
    if has("mira") {
        s.extend([Lens(false), Pause(true), Wait(0.5)]);
        for a in [8.0, 15.0, 22.0, 30.0] {
            s.extend([Aim(a, -9.0), Aim(a, 0.0), Aim(a, 7.5)]);
        }
        s.extend([Point(12.0, 5.0), Lens(true), Wait(1.0), Mouse(Some(Vec2::new(668.0, 398.0))), Wait(1.0), Photo("lente-pausa.png"), Wait(0.5), Mouse(None), Pause(false), Point(16.0, 0.0), Wait(2.0), Photo("lente-guida.png"), Wait(0.5)]);
    }
    if has("uomo") {
        for (m, d, off, on) in [(80.0, 160.0, "uomo-80m-senza.png", "uomo-80m-lente.png"), (35.0, 84.0, "uomo-35m-senza.png", "uomo-35m-lente.png")] {
            s.extend([Lens(false), Man(m, d), Photo(off), Wait(0.5), Lens(true), Wait(1.0), Photo(on), Wait(0.5)]);
        }
    }
    if has("nebbia") {
        s.extend([Lens(false), FogEdge, Photo("nebbia-senza.png"), Wait(0.5), Lens(true), Wait(1.0), Photo("nebbia-lente.png"), Wait(0.5)]);
    }
    // what an ability will do, under its arrow: `anteprima:<id>`
    for id in want.split(',').filter_map(|w| w.trim().strip_prefix("anteprima:")) {
        let name = |k: &str| &*Box::leak(format!("anteprima-{id}-{k}.png").into_boxed_str());
        let id = &*Box::leak(id.to_string().into_boxed_str());
        s.extend([Lens(false), Point(18.0, 5.0), Wait(1.0), Mouse(Some(Vec2::new(692.0, 255.0))), Wait(1.0), Arm(Some(id)), Wait(1.0), Photo(name("senza")), Wait(0.5), Lens(true), Wait(1.0), Photo(name("lente")), Wait(0.5), Arm(None), Mouse(None)]);
    }
    if has("misura") {
        s.extend([Lens(false), Measure]);
    }
    s
}

/// The run's frame: before the input is read, its events in with the window's.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_lens_run(
    (real, cfg, map): (Res<Time<Real>>, Res<GameConfig>, Option<Res<VoxelMap>>),
    (mut vt, mut lens, mut script_at, mut pointer, mut battle, actives): (ResMut<Time<Virtual>>, ResMut<Lens>, ResMut<ScriptCursor>, ResMut<ScriptPointer>, Option<ResMut<Battle>>, Option<ResMut<crate::systems::active::Actives>>),
    (controls, fog, mut inf, sandbox): (Res<PlayerControls>, Option<Res<Fog>>, Option<ResMut<Infantry>>, Option<ResMut<Sandbox>>),
    tanks: Query<&Tank>,
    mut rigs: Query<&mut RtsCamera>,
    lens_cams: Query<(&Camera, &GlobalTransform), (With<LensCamera>, Without<LensCanvas>)>,
    windows: Query<Entity, With<PrimaryWindow>>,
    (mut events, mut presses, mut motions): (MessageWriter<WindowEvent>, MessageWriter<MouseButtonInput>, MessageWriter<MouseMotion>),
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut run: Local<LensRun>,
) {
    let Ok(dir) = std::env::var("RUSTLINE_LENS_RUN").map(PathBuf::from) else { return };
    let now = real.elapsed_secs();
    let (Some(map), Ok(tank), Ok(window), Ok(mut rig)) = (map, tanks.single(), windows.single(), rigs.single_mut()) else { return };
    if !run.ready {
        if now < SETTLE_S {
            return;
        }
        if let Some(mut sb) = sandbox {
            sb.panel = false;
        }
        let _ = std::fs::create_dir_all(&dir);
        (run.ready, run.acts, run.t0) = (true, script(), now);
        run.at = Some(ahead(&map, tank, AIM_M, 0.0));
    }
    if let Some(b) = battle.as_deref_mut() {
        (b.raiders_still, b.tank_hp) = (true, b.tank_max);
    }
    if run.slow {
        std::thread::sleep(std::time::Duration::from_secs_f32(SLOW_S));
    }
    let Some(act) = run.acts.get(run.i).cloned() else {
        println!("rustline lente: tocchi {}/{}, rotazioni {}/{}, {} controlli falliti", run.taps.0, run.taps.1, run.turns.0, run.turns.1, run.faults);
        exit.write(if run.faults == 0 { AppExit::Success } else { AppExit::error() });
        return;
    };
    let (el, n) = (now - run.t0, run.n);
    run.n += 1;
    let mut done = false;
    match act {
        Act::Wait(s) => done = el >= s,
        Act::Slow(on) => (run.slow, done) = (on, true),
        Act::Lens(on) => (lens.on, done) = (on, true),
        Act::Arm(id) => {
            if let Some(mut a) = actives {
                a.armed = id.map(|i| (i.to_string(), 1));
            }
            done = true;
        }
        Act::Pause(on) => {
            if on { vt.pause() } else { vt.unpause() }
            done = true;
        }
        Act::Point(a, side) => {
            run.at = Some(ahead(&map, tank, a, side));
            done = true;
        }
        Act::Mouse(at) => {
            run.mouse = at;
            done = true;
        }
        Act::Photo(name) => {
            if n == 0 {
                commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(dir.join(name)));
                println!("rustline lente: foto {name}");
            }
            done = n > 2;
        }
        Act::Press { hold, px, tap } => {
            if n == 0 {
                let base = Vec2::new(640.0, 360.0);
                // somewhere in the frame, a different place each time
                let t0 = 0.037 * ((run.i * 7) % 5) as f32;
                run.todo = vec![(0.0, MouseStep::Cursor(base)), (t0, MouseStep::Down)];
                let steps = px.abs().ceil() as usize;
                for k in 1..=steps {
                    let at = t0 + hold * k as f32 / (steps + 1) as f32;
                    run.todo.push((at, MouseStep::Counts(Vec2::new(px / steps as f32, 0.0))));
                    run.todo.push((at, MouseStep::Cursor(base + Vec2::X * px * k as f32 / steps as f32)));
                }
                run.todo.push((t0 + hold, MouseStep::Up));
                // the hand goes on after it has let go: nothing of it is the press's
                run.todo.push((t0 + hold + 0.004, MouseStep::Counts(Vec2::new(30.0, 0.0))));
                run.todo.push((t0 + hold + 0.004, MouseStep::Cursor(base + Vec2::X * (px + 30.0))));
                run.was = (lens.on, rig.yaw);
            }
            let due = run.todo.iter().take_while(|(t, _)| *t <= el).count();
            for (_, s) in run.todo.drain(..due).collect::<Vec<_>>() {
                match s {
                    MouseStep::Down | MouseStep::Up => {
                        let b = MouseButtonInput { button: MouseButton::Middle, state: if s == MouseStep::Down { ButtonState::Pressed } else { ButtonState::Released }, window };
                        events.write(b.into());
                        presses.write(b);
                    }
                    MouseStep::Counts(delta) => {
                        events.write(MouseMotion { delta }.into());
                        motions.write(MouseMotion { delta });
                    }
                    MouseStep::Cursor(position) => {
                        events.write(CursorMoved { window, position, delta: None }.into());
                    }
                }
            }
            if run.todo.is_empty() {
                // two frames for the switch and the view to answer
                run.sum.1 += 1;
                if run.sum.1 > 3 {
                    run.sum.1 = 0;
                    let (was, yaw) = run.was;
                    let turned = (rig.yaw - yaw).to_degrees();
                    let ok = if tap { lens.on != was && turned == 0.0 } else { lens.on == was && (turned != 0.0) == (px != 0.0) };
                    let slot = if tap { &mut run.taps } else { &mut run.turns };
                    slot.0 += usize::from(ok);
                    slot.1 += 1;
                    if !ok {
                        run.faults += 1;
                    }
                    println!(
                        "rustline lente: {} {} di {:.0} ms e {px:.0} px{}: lente {} -> {}, vista girata di {turned:.2} gradi",
                        if ok { "ok" } else { "FALLITO" },
                        if tap { "tocco" } else { "rotazione" },
                        hold * 1000.0,
                        if run.slow { ", pochi fotogrammi" } else { "" },
                        was,
                        lens.on
                    );
                    done = true;
                }
            }
        }
        Act::Aim(a, side) => {
            run.at = Some(ahead(&map, tank, a, side));
            match n {
                0 => lens.on = false,
                6 => {
                    run.aimed = controls.mouse;
                    lens.on = true;
                }
                14 => {
                    let (off, on) = (run.aimed, controls.mouse);
                    // where the lens shows the aimed point, pixels of its picture from its middle
                    let mid = on.and_then(|p| {
                        let (cam, gt) = lens_cams.single().ok()?;
                        Some(cam.world_to_viewport(gt, p).ok()?.distance(cam.logical_viewport_size()? / 2.0))
                    });
                    let ok = off.is_some() && off == on && (lens.at.is_none() || mid.is_some_and(|m| m <= 1.0));
                    run.faults += usize::from(!ok);
                    println!("rustline lente: {} mira a {a:.0} m, {side:.1} di lato: spenta {off:?}, accesa {on:?}, a {:.2} px dal centro della lente", if ok { "ok" } else { "FALLITO" }, mid.unwrap_or(-1.0));
                }
                15.. => {
                    lens.on = false;
                    done = true;
                }
                _ => {}
            }
        }
        Act::Man(m_off, dist) => {
            if n == 0 {
                let Some((a, spot)) = man_spot(&map, tank, inf.as_deref().map(|i| &i.nav), m_off) else {
                    println!("rustline lente: FALLITO nessun posto per l'uomo a {m_off} m");
                    run.faults += 1;
                    (run.i, run.n, run.t0) = (run.i + 1, 0, now);
                    return;
                };
                if let Some(inf) = inf.as_deref_mut() {
                    let s = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, spot, &cfg.enemy.role, 1, 1.0e6, Side::Raider).ok();
                    if let Some(m) = s.and_then(|s| inf.squads.get_mut(s)).and_then(|q| q.soldiers.first_mut()) {
                        (m.pos, m.prev, m.y) = (spot, spot, ground_y(&map, spot));
                    }
                }
                // the line to him along the screen's width
                rig.yaw = a - std::f32::consts::FRAC_PI_2;
                (rig.yaw_target, rig.dist) = (rig.yaw, dist);
                run.at = Some(Vec3::new(spot.x, ground_y(&map, spot) + 1.2, spot.y));
            }
            done = el > 4.0;
        }
        Act::FogEdge => {
            if n == 0
                && let Some(fog) = fog.as_deref()
            {
                // the nearest edge of what was never seen on open ground, ahead of the tank: seen ground on one side,
                // metres of black on the other, nothing standing about it nor between it and the camera
                let low = |p: Vec2| inf.as_deref().is_none_or(|i| i.nav.cell_at(p).is_some_and(|k| i.nav.top_at(k) < ground_y(&map, p) + 0.6));
                let ahead = Vec2::new(tank.heading.sin(), tank.heading.cos());
                let clear = |p: Vec2, r: i32| (-r..=r).flat_map(|a| (-r..=r).map(move |b| p + Vec2::new(a as f32, b as f32))).all(low) && (0..=2 * r).all(|k| low(p - ahead * k as f32));
                let edges: Vec<(Vec2, Vec2)> = (0..=34)
                    .flat_map(|a| (-26..=26).map(move |b| tank.pos + ahead * a as f32 + ahead.perp() * b as f32))
                    .filter(|p| p.distance(tank.pos) > 9.0 && fog.explored(*p))
                    .filter_map(|p| {
                        (0..8).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4)).find(|f| (2..=8).all(|k| !fog.explored(p + *f * k as f32 * 0.5)) && fog.explored(p - *f * 2.0)).map(|f| (p, f))
                    })
                    .collect();
                // the most open ground there is, then the nearest
                let found = (1..=4).rev().find_map(|r| edges.iter().filter(|(p, _)| clear(*p, r)).min_by(|a, b| a.0.distance(tank.pos).total_cmp(&b.0.distance(tank.pos))).copied());
                println!("rustline lente: {} punti sul bordo della nebbia", edges.len());
                if found.is_none() {
                    println!("rustline lente: nessun bordo della nebbia in vista");
                    run.faults += 1;
                }
                let (edge, f) = found.unwrap_or((tank.pos + Vec2::new(tank.heading.sin(), tank.heading.cos()) * 30.0, Vec2::X));
                let past = edge + f * 2.5;
                if let Some(inf) = inf.as_deref_mut() {
                    let _ = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, past, &cfg.enemy.role, 1, 1.0e6, Side::Raider);
                }
                println!("rustline lente: bordo della nebbia a {:.0} m, un predone a {:.0} m", edge.distance(tank.pos), past.distance(tank.pos));
                run.at = Some(Vec3::new(edge.x, ground_y(&map, edge), edge.y));
            }
            done = el > 2.5;
        }
        Act::Measure => {
            // off, on, off, on ...: each warmed, then timed
            let turn = run.ms[0].len() + run.ms[1].len();
            let on = turn % 2 == 1;
            lens.on = on;
            if el > WARM_S {
                run.sum.0 += f64::from(real.delta_secs()) * 1000.0;
                run.sum.1 += 1;
            }
            if el > WARM_S + MEASURE_S {
                let ms = run.sum.0 / f64::from(run.sum.1.max(1));
                run.ms[usize::from(on)].push(ms);
                (run.sum, run.t0) = ((0.0, 0), now);
                if turn == 9 {
                    let mid = |v: &[f64]| {
                        let mut v = v.to_vec();
                        v.sort_by(f64::total_cmp);
                        v[v.len() / 2]
                    };
                    let (a, b) = (mid(&run.ms[0]), mid(&run.ms[1]));
                    println!("rustline lente: spenta {a:.2} ms, accesa {b:.2} ms, costo {:.2} ms; spenta {:.2?}, accesa {:.2?}", b - a, run.ms[0], run.ms[1]);
                    done = true;
                }
            }
        }
    }
    pointer.at = run.mouse;
    script_at.0 = run.at.filter(|_| run.mouse.is_none());
    if done {
        (run.i, run.n, run.t0) = (run.i + 1, 0, now);
    }
}

/// The ground `a` metres ahead of the tank and `side` to its right.
fn ahead(map: &VoxelMap, tank: &Tank, a: f32, side: f32) -> Vec3 {
    let (f, r) = (Vec2::new(tank.heading.sin(), tank.heading.cos()), Vec2::new(-tank.heading.cos(), tank.heading.sin()));
    let p = tank.pos + f * a + r * side;
    Vec3::new(p.x, map.height_at(p.x, p.y), p.y)
}

/// A place `far` metres from the tank on even ground the gun sees, no tree nor wall about it, and its bearing.
fn man_spot(map: &VoxelMap, tank: &Tank, nav: Option<&NavGrid>, far: f32) -> Option<(f32, Vec2)> {
    let vm = map.voxel_m;
    let gun = Vec3::new(tank.pos.x, tank.vy + 2.2, tank.pos.y);
    (0..180).map(|k| k as f32 * std::f32::consts::TAU / 180.0).find_map(|a| {
        let p = tank.pos + Vec2::new(a.sin(), a.cos()) * far;
        if p.min_element() < 12.0 || p.max_element() > map.side_m() - 12.0 {
            return None;
        }
        let to = Vec3::new(p.x, map.height_at(p.x, p.y) + 1.0, p.y);
        let flat = [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y].iter().all(|o| (map.height_at(p.x + o.x * 2.0, p.y + o.y * 2.0) - to.y + 1.0).abs() < 0.3);
        let clear = ray_hit(&map.world, gun / vm, (to - gun).normalize(), (gun.distance(to) - 1.0) / vm, |_| true).is_none();
        let open = nav.is_none_or(|n| (-5..=5).flat_map(|i| (-5..=5).map(move |j| p + Vec2::new(i as f32, j as f32))).all(|q| n.cell_at(q).is_some_and(|k| n.top_at(k) < to.y)));
        (flat && clear && open).then_some((a, p))
    })
}
