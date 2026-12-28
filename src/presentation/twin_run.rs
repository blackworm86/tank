//! The mech's two arms played as a player does (`RUSTLINE_TWIN_RUN=<folder>`, with `--sandbox --hull mech`; the director,
//! 2026-12-28: the right arm's round with Shift+Tab or a click, two weapons alike; evidence in
//! production/qa/evidence/mech-due-armi/): the workshop's boxes and choices found with the pointer on the panel itself
//! and clicked, the rounds chosen with the keys pressed and with clicks on the bar's lower boxes, the mouse's buttons
//! held, the aim laid with the screen's cursor (reticle.rs `ScriptCursor`). Two 105s: every kind by key, then by click,
//! fired from the right arm, then the left alone, the right alone and both together; two rail guns, two lasers, two rocket salvos: the left alone, the
//! right alone, together; two gas cannons, the right one's gas and smoke switched. Photos of the workshop and of the bar with each pair. Each check is said; exit 0 when all hold.

use std::path::PathBuf;

use bevy::{
    prelude::*,
    window::{PrimaryWindow, WindowPosition},
};

use super::{
    interface::{RadioLog, Screen, UiState, open},
    paint::{Paint, ScriptPointer, Zone},
    reticle::ScriptCursor,
};
use crate::{
    config::GameConfig,
    systems::{
        gunnery::{Gun, Shell},
        heavy::Heavy,
        loadout::{Catalog, Loadout},
        mech::{ArmShell, MechArms},
        sandbox::Sandbox,
        tank::Tank,
    },
    world::VoxelMap,
};

/// Seconds before the first step: the map built, the camera on the mech.
const SETTLE_S: f32 = 14.0;
/// The most a search on the panel, or a wait for a round, takes, seconds.
const MOST_S: f32 = 20.0;
/// How far ahead the cursor is laid, metres (past the salvo's nearest).
const AIM_M: f32 = 60.0;

/// One thing the run does.
#[derive(Clone, Debug)]
enum Act {
    /// Seconds passed with nothing held.
    Wait(f32),
    /// Both arms loaded again.
    Ready,
    /// The workshop opened, or shut.
    Workshop(bool),
    /// The pointer moved over the panel till zone `.0` is under it, then clicked.
    Click(String),
    /// Weapon `.0` on the left arm, `.1` on the right: checked.
    Mounted(&'static str, &'static str),
    /// The right arm's next kind, Shift and Tab pressed; or the kind of box `.0` of the lower row clicked: checked.
    Key,
    /// See `Key`.
    Box(usize),
    /// The left (`.0`) and the right (`.1`) button held for `.2` seconds, then let go and `.3` seconds passed.
    Hold(bool, bool, f32, f32),
    /// The right button held till a round leaves the right arm: the kind chosen, checked.
    Fire,
    /// With Shift: `.0` points laid with the left button, `.1` with the right; Shift let go and the salvos flown.
    Marks(usize, usize),
    /// A photo.
    Photo(&'static str),
}

/// Where the run is.
#[derive(Default)]
pub struct TwinRun {
    acts: Vec<Act>,
    i: usize,
    t0: f32,
    /// The radio said the rounds ran low or out.
    radio_said: bool,
    /// Frames spent in the step.
    n: usize,
    ready: bool,
    faults: usize,
    /// The left arm's and the right arm's gas cannons on gas (not smoke) when the step began.
    gas: (bool, bool),
    /// The left arm's and the right arm's kinds when the step began, and their guns' shots.
    was: (usize, usize, u32, u32),
    /// The most charge, heat and beams each arm's heavy weapon showed in the step, and its pod at the start.
    most: [(f32, f32, usize); 2],
    pods: [Option<u32>; 2],
}

fn script() -> Vec<Act> {
    use Act::*;
    let mut s = Vec::new();
    let mount = |s: &mut Vec<Act>, w: &'static str, photo: Option<&'static str>| {
        s.push(Workshop(true));
        for slot in ["slot:0", "slot:1"] {
            s.extend([Click(slot.into()), Click(format!("w:{w}")), Wait(0.2)]);
        }
        s.push(Mounted(w, w));
        s.extend(photo.map(Photo));
        s.extend([Wait(0.4), Workshop(false), Wait(1.0)]);
    };
    mount(&mut s, "c105", Some("officina-due-105.png"));
    for _ in 0..4 {
        s.extend([Key, Fire]);
    }
    for j in [2, 1, 3, 0] {
        s.extend([Box(j), Fire]);
    }
    // the bar with the two arms on different kinds, then both fired together
    s.extend([Box(1), Ready, Photo("barra-due-105.png"), Hold(true, false, 0.6, 1.0), Photo("barra-due-105-sinistro.png"), Ready, Hold(false, true, 0.6, 1.0), Ready, Hold(true, true, 0.6, 1.0), Photo("barra-due-105-insieme.png")]);
    for (w, k, bar) in [("railgun", "officina-due-railgun.png", "barra-due-railgun.png"), ("laser", "officina-due-laser.png", "barra-due-laser.png")] {
        mount(&mut s, w, Some(k));
        s.extend([Ready, Hold(true, false, 2.6, 2.5), Hold(false, true, 2.6, 2.5), Ready, Hold(true, true, 2.0, 0.0), Photo(bar), Wait(1.0)]);
    }
    mount(&mut s, "mlrs", Some("officina-due-salve.png"));
    s.extend([Marks(2, 0), Marks(0, 3), Marks(1, 2), Photo("barra-due-salve.png"), Wait(1.0)]);
    // two gas cannons: Shift+Tab switches gas and smoke on the right one alone
    mount(&mut s, "gas", None);
    s.extend([Key, Photo("barra-due-lanciagas.png"), Key]);
    s
}

/// The run, step by step, the keys and buttons pressed after the frame's own are read (PreUpdate).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_twin_run(
    real: Res<Time<Real>>,
    (mut screen, mut ui, mut vt): (ResMut<Screen>, ResMut<UiState>, ResMut<Time<Virtual>>),
    (mut keys, mut buttons): (ResMut<ButtonInput<KeyCode>>, ResMut<ButtonInput<MouseButton>>),
    (cfg, cat, lo, arms, heavy): (Res<GameConfig>, Option<Res<Catalog>>, Option<Res<Loadout>>, Option<Res<MechArms>>, Option<Res<Heavy>>),
    (map, sandbox, paint, radio): (Option<Res<VoxelMap>>, Option<ResMut<Sandbox>>, Option<Res<Paint>>, Res<RadioLog>),
    tanks: Query<(&Tank, &Gun)>,
    fired: Query<(&Shell, Has<ArmShell>), Added<Shell>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut run: Local<TwinRun>,
) {
    let Ok(dir) = std::env::var("RUSTLINE_TWIN_RUN") else { return };
    let now = real.elapsed_secs();
    let (Some(cat), Some(lo), Some(arms), Some(heavy), Some(map), Some(paint), Ok((tank, gun))) = (cat, lo, arms, heavy, map, paint, tanks.single()) else { return };
    if !run.ready {
        if let Ok(mut win) = windows.single_mut()
            && (win.physical_width(), win.physical_height()) != (1280, 720)
        {
            win.decorations = false;
            win.position = WindowPosition::At(IVec2::ZERO);
            win.resolution.set_physical_resolution(1280, 720);
        }
        if now < SETTLE_S {
            return;
        }
        if let Some(mut sb) = sandbox {
            sb.panel = false;
        }
        (run.ready, run.acts, run.t0) = (true, script(), now);
    }
    // the rounds are not counted: the radio never says they run low or out (it keeps its last lines only: every frame)
    if !run.radio_said
        && let Some(m) = radio.0.iter().find(|m| m.text.starts_with("Colpi finiti") || m.text.starts_with("Restano"))
    {
        println!("rustline gemelle: FALLITO la radio dice «{}»", m.text);
        run.radio_said = true;
        run.faults += 1;
    }
    let Some(act) = run.acts.get(run.i).cloned() else {
        println!("rustline gemelle: fine, {} controlli falliti", run.faults);
        exit.write(if run.faults == 0 { AppExit::Success } else { AppExit::error() });
        return;
    };
    let (el, n) = (now - run.t0, run.n);
    run.n += 1;
    let shots = arms.gun.as_ref().map_or(0, |g| g.shots);
    let right_kind = arms.gun.as_ref().map_or(0, |g| g.loaded);
    if n == 0 {
        run.was = (gun.loaded, right_kind, gun.shots, shots);
        run.gas = (heavy.gas_on, arms.heavy.gas_on);
        run.most = default();
        run.pods = [heavy.pod, arms.heavy.pod];
    }
    for (k, h) in [&*heavy, &arms.heavy].into_iter().enumerate() {
        let m = &mut run.most[k];
        *m = (m.0.max(h.charge), m.1.max(h.heat), m.2.max(h.beams.iter().filter(|b| b.a.distance(b.b) > 4.0).count()));
    }
    let name = |k: usize| cfg.shell.get(k).map_or("?", |s| s.name.as_str());
    let aim = |ahead: f32, side: f32| {
        let (f, r) = (Vec2::new(tank.heading.sin(), tank.heading.cos()), Vec2::new(-tank.heading.cos(), tank.heading.sin()));
        let p = tank.pos + f * ahead + r * side;
        Vec3::new(p.x, map.height_at(p.x, p.y), p.y)
    };
    let check = |run: &mut TwinRun, ok: bool, what: String| {
        println!("rustline gemelle: {} {what}", if ok { "ok" } else { "FALLITO" });
        run.faults += usize::from(!ok);
    };
    // over the field, off the interface, the cursor ahead of the mech
    let field = *screen == Screen::Play;
    let mut pointer = ScriptPointer { at: Some(Vec2::new(paint.w * 0.5, paint.h * 0.45)), click: false };
    let mut world = field.then(|| aim(AIM_M, 0.0));
    let mut done = false;
    let mut press = |b: MouseButton, on: bool| {
        if on && !buttons.pressed(b) {
            buttons.press(b);
        } else if !on && buttons.pressed(b) {
            buttons.release(b);
        }
    };
    match act {
        Act::Wait(s) => done = el >= s,
        Act::Ready => {
            let left = gun.reload.max(arms.gun.as_ref().map_or(0.0, |g| g.reload));
            done = left <= 0.0;
            if !done && el > 2.0 * MOST_S {
                check(&mut run, false, format!("ancora {left:.1} s di ricarica dopo {el:.0} s"));
                done = true;
            }
        }
        Act::Workshop(on) => {
            if on {
                open(Screen::Workshop, &mut screen, &mut ui, &mut vt);
                ui.tab = 0;
            } else {
                *screen = Screen::Play;
                vt.unpause();
            }
            done = true;
        }
        Act::Click(zone) => {
            // one place a frame over the panel's columns; the zone the place before was on is the panel's own answer
            let xs = if zone.starts_with("slot") { [70.0, 100.0, 130.0, 160.0, 190.0, 220.0, 250.0] } else { [330.0, 420.0, 510.0, 600.0, 690.0, 800.0, 930.0] };
            let place = |k: usize| Vec2::new(xs[k % 7], 140.0 + ((k / 7) % 24) as f32 * 16.0);
            let hit = n >= 2 && ui.hot.as_deref() == Some(zone.as_str());
            pointer.at = Some(place(if hit { n - 1 } else { n }));
            if hit {
                pointer.click = true;
                println!("rustline gemelle: clic su {zone} a {:?}", pointer.at.unwrap_or_default());
                done = true;
            } else if el > MOST_S {
                check(&mut run, false, format!("{zone} non si trova nel menu K"));
                done = true;
            }
        }
        Act::Mounted(l, r) => {
            let got = (lo.weapon.as_str(), lo.extra.first().map_or("", String::as_str));
            check(&mut run, got == (l, r), format!("montate {got:?}, «{}»", ui.msg));
            check(&mut run, lo.weapons_owned.iter().filter(|w| *w == l).count() == 1, format!("{l} posseduta una volta"));
            done = true;
        }
        Act::Key => match n {
            0 => {
                keys.press(KeyCode::ShiftLeft);
                keys.press(KeyCode::Tab);
            }
            1 => {
                keys.release(KeyCode::Tab);
                keys.release(KeyCode::ShiftLeft);
            }
            4.. => {
                if arms.kind == Some("gas") {
                    let ok = heavy.gas_on == run.gas.0 && arms.heavy.gas_on != run.gas.1;
                    let of = |g: bool| if g { "gas" } else { "fumo" };
                    check(&mut run, ok, format!("Maiusc+Tab: lanciagas destro {}, sinistro {}", of(arms.heavy.gas_on), of(heavy.gas_on)));
                } else {
                    let ok = gun.loaded == run.was.0 && right_kind != run.was.1;
                    check(&mut run, ok, format!("Maiusc+Tab: destro {}, sinistro {}", name(right_kind), name(gun.loaded)));
                }
                done = true;
            }
            _ => {}
        },
        Act::Box(j) => {
            let [x, y, w, h] = super::v01::layout().slots.ammo[j].frame;
            pointer.at = Some(Vec2::new(x + w / 2.0, y + h / 2.0 + super::hud::tank_row_dy(&cat)) + paint.zone_off(Zone::Tank));
            // the real left button goes down as well: the click is the box's, the left arm must not fire
            pointer.click = n == 3;
            press(MouseButton::Left, n == 3 || n == 4);
            if n > 12 {
                let ok = gun.loaded == run.was.0 && right_kind == j && gun.shots == run.was.2 && shots == run.was.3;
                check(&mut run, ok, format!("clic sul riquadro {}: destro {}, sinistro {}, nessuno sparo", j + 1, name(right_kind), name(gun.loaded)));
                done = true;
            }
        }
        Act::Fire => {
            // the pointer first off the bar, as a hand moves it: a button pressed on a box is the box's, not the arm's
            press(MouseButton::Right, n >= 3);
            if let Some((s, _)) = fired.iter().find(|(_, arm)| *arm) {
                let k = run.was.1;
                check(&mut run, s.kind == k, format!("scelto {}, sparato dal destro {}", name(k), name(s.kind)));
                press(MouseButton::Right, false);
                done = true;
            } else if el > MOST_S {
                check(&mut run, false, format!("il destro non spara {}", name(right_kind)));
                press(MouseButton::Right, false);
                done = true;
            }
        }
        Act::Hold(l, r, s, rest) => {
            press(MouseButton::Left, l && el < s);
            press(MouseButton::Right, r && el < s);
            if el >= s + rest {
                // each arm worked when its button was held, and stood still when it was not
                let worked = |k: usize| {
                    let m = run.most[k];
                    let shot = if k == 0 { gun.shots > run.was.2 } else { shots > run.was.3 };
                    m.0 > 0.0 || m.1 > 0.05 || shot
                };
                let (wl, wr) = (worked(0), worked(1));
                let cold = |k: usize| run.most[k].2 == 0;
                let still = [gun.shots == run.was.2, shots == run.was.3];
                let ok = wl | !l && wr | !r && (l || cold(0) && still[0]) && (r || cold(1) && still[1]);
                let n = (gun.shots.wrapping_sub(run.was.2), shots.wrapping_sub(run.was.3));
                let (ml, mr) = (run.most[0], run.most[1]);
                let of = |m: (f32, f32, usize)| format!("carica {:.2}, calore {:.2}, raggi {}", m.0, m.1, m.2);
                check(&mut run, ok, format!("{} e {}: sinistro premuto {l} ({}, colpi {}), destro premuto {r} ({}, colpi {})", lo.weapon, lo.extra.first().map_or("", String::as_str), of(ml), n.0, of(mr), n.1));
                done = true;
            }
        }
        Act::Marks(l, r) => {
            // every fourth frame a click, the points side by side
            let k = n / 4;
            if k < l + r + 1 {
                if n == 0 {
                    keys.press(KeyCode::ShiftLeft);
                }
                let left = k < l;
                world = Some(aim(AIM_M + 4.0 * k as f32, if left { -6.0 } else { 6.0 }));
                let down = n % 4 == 2 && k < l + r;
                press(MouseButton::Left, down && left);
                press(MouseButton::Right, down && !left);
            } else if keys.pressed(KeyCode::ShiftLeft) {
                keys.release(KeyCode::ShiftLeft);
            } else if el > 4.0 {
                let gone = |a: Option<u32>, b: Option<u32>| a.unwrap_or(0) as i32 - b.unwrap_or(0) as i32;
                let (gl, gr) = (gone(run.pods[0], heavy.pod), gone(run.pods[1], arms.heavy.pod));
                check(&mut run, (gl, gr) == (l as i32, r as i32), format!("salve: segnati {l} a sinistra e {r} a destra, razzi partiti {gl} e {gr}"));
                done = true;
            }
        }
        Act::Photo(file) => {
            if n == 2 {
                let dir = PathBuf::from(&dir);
                let _ = std::fs::create_dir_all(&dir);
                commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(dir.join(file)));
                println!("rustline gemelle: foto {file}");
            }
            done = n > 8;
        }
    }
    commands.insert_resource(pointer);
    commands.insert_resource(ScriptCursor(world));
    if done {
        (run.i, run.t0, run.n) = (run.i + 1, now, 0);
    }
}
