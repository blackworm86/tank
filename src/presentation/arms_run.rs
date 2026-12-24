//! The weapon boxes' photo run (`RUSTLINE_ARMS_RUN=<folder>`, with `--sandbox --hull <id>`; the evidence of
//! production/qa/evidence/menu-k-armi/, the coordinator's task of 2026-12-24: «schermate vere a 1280×720 e 1920×1080
//! dei sei scafi nel K e in gioco»). The window is set to `RUSTLINE_ARMS_RES` (`1280x720`, the default, or
//! `1920x1080`), borderless at the screen's corner. When the map has settled, on the Desert Rats' hulls the boxes are
//! given what a player would give them in the workshop: the mech a 105 on its right arm, the modular tank a 105 and a
//! 60 in reserve, and the modules mounted in the free slots (pulse shield, turret, drone), so their icons show. The
//! shield's key and the robot arm's are pressed as a click on their boxes presses them; the mech fires its right arm
//! (the right button held) and its Jump Jets are set recharging. Then the photos: the tank's block in play
//! (`gioco.png`), on the modular tank with its reserves taken off as well (`gioco-senza-riserve.png`: the robot arm
//! unavailable), the tank's screen of the field (`k.png`), the workshop's tab of the vehicle (`officina.png`) and, on
//! a hull with more weapons, the choice for its second box (`scelta.png`). The old three hulls get nothing: their
//! photos show them as before. `RUSTLINE_ARMS_MECH=<left>,<right>` puts those two weapons on the mech's arms instead
//! (railgun,laser: two heavy ones, each with its own state). The sandbox's test panel is shut and its test lines taken
//! off the radio, so the photos show the game's own screen. Exit 0 at the end; the log says each photo.

use bevy::{
    prelude::*,
    window::{PrimaryWindow, WindowPosition},
};

use super::interface::{Pick, Screen, UiState, open};
use crate::{
    systems::{
        PlayerControls,
        active::Actives,
        loadout::{Catalog, Loadout},
    },
    world::VoxelMap,
};

/// Seconds after the start before the stage is set: the map built, the camera on the tank.
const SETTLE_S: f32 = 14.0;
/// Seconds between one step and the next (the screens drawn, the keys taken).
const STEP_S: f32 = 0.8;

/// Where the run is.
#[derive(Default)]
pub struct ArmsRun {
    step: u8,
    t0: f32,
    /// The mech's right arm put half way through its reload, a few frames before the photo (the bar is drawn before
    /// this run in the frame).
    primed: bool,
    /// The reserves as they were when taken off for the photo without them (the robot arm has turned them since the
    /// stage), put back after it.
    kept: Vec<String>,
}

/// The window's size asked, physical pixels (`RUSTLINE_ARMS_RES`, `<w>x<h>`).
fn asked_size() -> (u32, u32) {
    std::env::var("RUSTLINE_ARMS_RES").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?)))).unwrap_or((1280, 720))
}

/// A photo of the window into `dir/name`.
fn shot(commands: &mut Commands, dir: &std::path::Path, name: &str) {
    let _ = std::fs::create_dir_all(dir);
    commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(dir.join(name)));
    println!("rustline armi: foto {name}");
}

/// What a player would give the Desert Rats' hull in the workshop before the photos: weapons in its boxes, the modules
/// in its free slots.
fn stage(cat: &Catalog, lo: &mut Loadout) {
    let own = |lo: &mut Loadout, w: &str| {
        if !lo.weapons_owned.iter().any(|o| o == w) {
            lo.weapons_owned.push(w.to_string());
        }
    };
    if cat.hull_arms {
        let (l, r) = std::env::var("RUSTLINE_ARMS_MECH").ok().and_then(|v| v.split_once(',').map(|(a, b)| (a.to_string(), b.to_string()))).unwrap_or_else(|| (lo.weapon.clone(), "c105".into()));
        for w in [&l, &r] {
            own(lo, w);
        }
        (lo.weapon, lo.extra) = (l, vec![r]);
    } else if cat.extra_max > 1 {
        own(lo, "c105");
        own(lo, "hv");
        lo.extra = vec!["c105".into(), "hv".into()];
    }
    for id in ["pulse_shield", "auto_turret", "scout_drone"] {
        if (lo.systems.len() as u32) < cat.slots && cat.system(id).is_some() && !lo.mod_on(id) {
            lo.owned.push(id.to_string());
            lo.systems.push(id.to_string());
        }
    }
}

/// The run, step by step (see the module).
#[allow(clippy::too_many_arguments)]
pub fn drive_arms_run(
    real: Res<Time<Real>>,
    (mut screen, mut ui, mut vt): (ResMut<Screen>, ResMut<UiState>, ResMut<Time<Virtual>>),
    (cat, lo, actives, arms): (Option<Res<Catalog>>, Option<ResMut<Loadout>>, Option<ResMut<Actives>>, Option<ResMut<crate::systems::mech::MechArms>>),
    mut controls: ResMut<PlayerControls>,
    (map, sandbox, log): (Option<Res<VoxelMap>>, Option<ResMut<crate::systems::sandbox::Sandbox>>, Option<ResMut<super::interface::RadioLog>>),
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut run: Local<ArmsRun>,
) {
    let Ok(dir) = std::env::var("RUSTLINE_ARMS_RUN") else { return };
    let dir = std::path::PathBuf::from(dir);
    let now = real.elapsed_secs();
    let (Some(cat), Some(mut lo)) = (cat, lo) else { return };
    let rats = cat.extra_max > 0;
    // the mech's right arm fires while the play lasts (the right button held)
    if cat.hull_arms && *screen == Screen::Play && run.step >= 1 {
        controls.coax = true;
    }
    let wait = now - run.t0;
    // the size asked, again until the window has it: taking the frame off leaves the outer size to the client area
    if run.step == 1
        && let Ok(mut win) = windows.single_mut()
    {
        let (w, h) = asked_size();
        if (win.physical_width(), win.physical_height()) != (w, h) {
            win.resolution.set_physical_resolution(w, h);
        }
    }
    if run.step == 2 && wait >= STEP_S && !run.primed {
        run.primed = true;
        if let Some(mut m) = arms {
            let reload = m.cfg.as_ref().map_or(0.0, |c| c.gun.reload_s);
            if let Some(g) = m.gun.as_mut() {
                g.reload = reload * 0.55;
            }
        }
        return;
    }
    match run.step {
        0 => {
            if let Ok(mut win) = windows.single_mut() {
                let (w, h) = asked_size();
                win.decorations = false;
                win.position = WindowPosition::At(IVec2::ZERO);
                win.resolution.set_physical_resolution(w, h);
                println!("rustline armi: finestra {w}x{h}");
            }
            (run.step, run.t0) = (1, now);
        }
        1 if wait >= SETTLE_S && map.is_some() => {
            // the game's own screen: the sandbox's panel shut, its test lines off the radio
            if let Some(mut sb) = sandbox {
                sb.panel = false;
            }
            if let Some(mut log) = log {
                log.0.retain(|m| m.who != "Prova");
            }
            if rats {
                stage(&cat, &mut lo);
            }
            if let Some(mut a) = actives {
                for id in ["pulse_shield", "robot_arm"] {
                    if lo.mod_on(id) {
                        a.press.push(id.to_string());
                    }
                }
                if let Some(cd) = cat.system("jump_jets").filter(|_| lo.mod_on("jump_jets")).map(|s| s.cd) {
                    a.used("jump_jets", cd);
                }
            }
            (run.step, run.t0) = (2, now);
        }
        2 if wait >= STEP_S * 1.5 => {
            shot(&mut commands, &dir, "gioco.png");
            (run.step, run.t0) = (if rats && !cat.hull_arms { 3 } else { 5 }, now);
        }
        // the reserves taken off once the swap pressed for the first photo is over (3 s)
        3 if wait >= 4.0 => {
            run.kept = std::mem::take(&mut lo.extra);
            (run.step, run.t0) = (4, now);
        }
        4 if wait >= STEP_S => {
            shot(&mut commands, &dir, "gioco-senza-riserve.png");
            lo.extra = std::mem::take(&mut run.kept);
            (run.step, run.t0) = (5, now);
        }
        5 if wait >= STEP_S => {
            controls.coax = false;
            open(Screen::Tank, &mut screen, &mut ui, &mut vt);
            (run.step, run.t0) = (6, now);
        }
        6 if wait >= STEP_S => {
            shot(&mut commands, &dir, "k.png");
            open(Screen::Workshop, &mut screen, &mut ui, &mut vt);
            ui.tab = 0;
            (run.step, run.t0) = (7, now);
        }
        7 if wait >= STEP_S => {
            shot(&mut commands, &dir, "officina.png");
            if rats {
                ui.pick = Some(Pick::Slot(1));
            }
            (run.step, run.t0) = (8, now);
        }
        8 if wait >= STEP_S => {
            if rats {
                shot(&mut commands, &dir, "scelta.png");
            }
            (run.step, run.t0) = (9, now);
        }
        9 if wait >= STEP_S * 1.5 => {
            println!("rustline armi: fine");
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}
