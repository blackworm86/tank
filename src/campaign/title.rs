//! The title screen and the hull picker (js/hud.js @35266ce `drawTitle`, `drawHullPicker`, `hullIcon`,
//! `drawAchievements`; js/systems/run.js `HULL_PICK`; js/systems/vehicle.js `meta`).
//!
//! `--run` opens on it, over the sector the run would play: the command vehicle to pick among the hulls the
//! achievements opened (click or arrows), each with what it is; the achievements won; "Continua la run (C)" when there
//! is a save; Enter starts a new run with the hull picked (it overwrites the saved one). A new run is saved at its
//! first sector's entry with its hull and the game starts again on it, as entering a sector does
//! ([`super::relaunch`]); that new process goes straight to play (`RUSTLINE_NO_TITLE`). Picking the hull already on
//! the sector behind the title just closes it.
//!
//! Left out from the JS's title: its level test panel and the development scenes (test map, vehicle test, firing
//! range, model bench), which the port reaches from the command line.

use bevy::{prelude::*, window::PrimaryWindow};

use super::{
    CampaignRun, ScreenMode,
    runsave::{self, SaveAt},
    screen::{DIM, GOLD, HEAD, TEXT, hex, panel, plain, rect, text, text_c, text_w},
};
use crate::systems::hull::{ACHIEVEMENTS, HullDef, Meta};

/// One hull's card: the hull and its numbers as it would start (integrity, top speed, weapon, slots, seats, fords).
#[derive(Clone, Debug)]
pub struct HullCard {
    /// The hull.
    pub def: HullDef,
    /// Its integrity and top speed (m/s) at the start, its weapon's name, its advanced slots and seats.
    pub hp: f32,
    /// See `hp`.
    pub speed: f32,
    /// See `hp`.
    pub weapon: String,
    /// See `hp`.
    pub slots: u32,
    /// See `hp`.
    pub seats: u32,
}

/// What the title can do on a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleAct {
    /// Pick hull `i` (of [`Title::cards`]).
    Pick(usize),
    /// Go on with the saved run.
    Resume,
    /// A new run with the hull picked.
    Start,
    /// Development: wipe the achievements and the unlocked hulls.
    Reset,
    /// Development: open every hull.
    UnlockAll,
    /// The sandbox with the hull picked (src/systems/sandbox.rs): the test map, outside the campaign.
    Prova,
}

/// The title's state, while it is open.
#[derive(Clone, Debug)]
pub struct Title {
    /// The hulls in the title's order.
    pub cards: Vec<HullCard>,
    /// The hull picked (`HULL_PICK.id`).
    pub pick: String,
    /// What lasts between runs and where it is kept.
    pub meta: Meta,
    /// See `meta`.
    pub meta_path: std::path::PathBuf,
    /// The saved run behind the title, if any: its line (`runSaveLine`); the screen it goes on with.
    pub saved: Option<String>,
    /// See `saved`.
    pub after: ScreenMode,
    /// A save of an older version could not be read (`oldRunSave`).
    pub old: bool,
    /// The line under the buttons (`state.titleMsg`).
    pub msg: String,
    /// Drawn again; the buttons on screen.
    pub dirty: bool,
    /// See `dirty`.
    pub hits: Vec<(Rect, TitleAct)>,
}

impl Title {
    /// The cards' hulls open now, in order.
    fn open_ids(&self) -> Vec<String> {
        self.cards.iter().filter(|c| self.meta.open(&c.def.id)).map(|c| c.def.id.clone()).collect()
    }

    /// The next (`d` = 1) or previous (-1) open hull from the one picked.
    pub fn step(&mut self, d: i32) {
        let ids = self.open_ids();
        if ids.is_empty() {
            return;
        }
        let i = ids.iter().position(|id| *id == self.pick).unwrap_or(0) as i32;
        self.pick = ids[(i + d).rem_euclid(ids.len() as i32) as usize].clone();
        self.dirty = true;
    }
}

/// The title's root node.
#[derive(Component)]
pub struct TitleScreen;

/// The keys and the mouse on the title (`titleInput`): arrows or a click pick an open hull, Enter starts a new run, C
/// goes on with the saved one. The game's time stands while it is open.
pub fn title_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut run: ResMut<CampaignRun>,
    mut vt: ResMut<Time<Virtual>>,
    mut exit: MessageWriter<AppExit>,
) {
    if run.screen != ScreenMode::Title {
        return;
    }
    if !vt.is_paused() {
        vt.pause();
    }
    let Some(t) = run.title.as_mut() else { return };
    let mut acts = Vec::new();
    if mouse.just_pressed(MouseButton::Left)
        && let Some(m) = windows.single().ok().and_then(Window::cursor_position)
    {
        acts.extend(t.hits.iter().rev().find(|(r, _)| r.contains(m)).map(|(_, a)| *a));
    }
    if keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::ArrowDown]) {
        t.step(1);
    }
    if keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::ArrowUp]) {
        t.step(-1);
    }
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        acts.push(TitleAct::Start);
    }
    if keys.just_pressed(KeyCode::KeyC) && t.saved.is_some() {
        acts.push(TitleAct::Resume);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        acts.push(TitleAct::Prova);
    }
    for a in acts {
        act(&mut run, a, &mut vt, &mut exit);
    }
}

/// One act on the title.
fn act(run: &mut CampaignRun, a: TitleAct, vt: &mut Time<Virtual>, exit: &mut MessageWriter<AppExit>) {
    let Some(t) = run.title.as_mut() else { return };
    match a {
        TitleAct::Pick(i) => {
            if let Some(c) = t.cards.get(i)
                && t.meta.open(&c.def.id)
            {
                t.pick = c.def.id.clone();
            }
        }
        TitleAct::Reset => {
            t.meta.reset();
            t.meta.save(&t.meta_path);
            t.pick = "apc".into();
            t.msg = "Achievement e mezzi sbloccati azzerati.".into();
        }
        TitleAct::UnlockAll => {
            for c in &t.cards {
                if !t.meta.open(&c.def.id) {
                    t.meta.unlocked.push(c.def.id.clone());
                }
            }
            t.meta.save(&t.meta_path);
            t.msg = "Sviluppo: tutti i mezzi sbloccati.".into();
        }
        TitleAct::Resume => {
            let after = t.after;
            close(run, after, vt);
            return;
        }
        TitleAct::Start => {
            start(run, vt, exit);
            return;
        }
        TitleAct::Prova => {
            // a new process on the test map: the campaign's arguments would refuse `--sandbox` (one run at a time)
            let hull = t.pick.clone();
            match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(["--sandbox", "--hull", hull.as_str()]).env_remove("RUSTLINE_NO_TITLE").spawn()) {
                Ok(_) => {
                    exit.write(AppExit::Success);
                }
                Err(e) => t.msg = format!("La prova non parte: {e}"),
            }
        }
    }
    t.dirty = true;
}

/// Shuts the title onto `after`: the game's time runs again only onto the field; onto the campaign's map (a run saved
/// there) the field stays still (index.html: only the scene `play` steps the world).
fn close(run: &mut CampaignRun, after: ScreenMode, vt: &mut Time<Virtual>) {
    run.title = None;
    run.screen = after;
    run.dirty = true;
    if after == ScreenMode::Shut {
        vt.unpause();
    }
}

/// A new run with the hull picked (`newRun`): on the sector behind the title when that is a new campaign with this
/// hull already, else a new campaign saved at its first sector and the game started again on it.
fn start(run: &mut CampaignRun, vt: &mut Time<Virtual>, exit: &mut MessageWriter<AppExit>) {
    let Some(t) = run.title.as_ref() else { return };
    let hull = t.pick.clone();
    let fresh = t.saved.is_none();
    if fresh && run.save.hull == hull {
        close(run, ScreenMode::Shut, vt);
        return;
    }
    let cat = run.cat.clone();
    run.save = if fresh {
        // the campaign behind the title, with the hull picked
        let carry = run.save.carry.clone();
        super::new_save(&cat, run.save.camp.clone(), carry, SaveAt::Sector, run.save.node, &hull)
    } else {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        let mut camp = super::region::Camp::new(&cat, (seed ^ (seed >> 32)) as u32 | 1);
        super::trails::seed_chains(&cat, &mut camp);
        camp.enter(camp.cur);
        let node = camp.cur;
        super::new_save(&cat, camp, Some(super::run::Carry::fresh(&cat)), SaveAt::Sector, node, &hull)
    };
    if let Err(e) = runsave::write_save(&run.path, &run.save) {
        eprintln!("rustline campagna: {e}");
    }
    println!("rustline campagna: nuova run con {}", crate::systems::hull::hull_name(&hull));
    super::relaunch(exit);
}

/// The title's proof (`RUSTLINE_TITLE_SHOT=<file.png>`, the evidence of production/qa/evidence): a few seconds after
/// it opens, with the hulls `RUSTLINE_TITLE_OPEN` names open (`apc,light`) and the one `RUSTLINE_TITLE_PICK` names
/// picked, a screenshot, then the game shuts. The meta on disk is not touched.
pub fn title_shot(mut commands: Commands, mut run: ResMut<CampaignRun>, real: Res<Time<Real>>, mut state: Local<(u8, f32)>, mut exit: MessageWriter<AppExit>) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(path) = std::env::var_os("RUSTLINE_TITLE_SHOT") else { return };
    let now = real.elapsed_secs();
    match state.0 {
        0 => {
            let Some(t) = run.title.as_mut() else { return };
            if let Ok(open) = std::env::var("RUSTLINE_TITLE_OPEN") {
                t.meta.unlocked = open.split(',').map(str::to_string).collect();
            }
            if let Ok(p) = std::env::var("RUSTLINE_TITLE_PICK") {
                t.pick = p;
            }
            t.dirty = true;
            *state = (1, now);
        }
        1 if now - state.1 > 6.0 => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(std::path::PathBuf::from(path)));
            *state = (2, now);
        }
        2 if now - state.1 > 2.0 => {
            exit.write(AppExit::Success);
            *state = (3, now);
        }
        _ => {}
    }
}

/// The proof of the game's states (`RUSTLINE_STATE_SHOT=<file.png>`, production/stato-gioco-2026-12-06.md problem
/// 7): on the title the field's keys (Space, K, G, O) are pressed and must change nothing; then the title shuts onto
/// the campaign's map as a run saved there does, and the field behind must stay still. The console says the state, the
/// screen, the game's time and the pointer at each step; a screenshot of the map, then the game shuts. The save on
/// disk is not touched.
#[allow(clippy::too_many_arguments)]
pub fn state_shot(
    mut commands: Commands,
    mut run: ResMut<CampaignRun>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    real: Res<Time<Real>>,
    mut vt: ResMut<Time<Virtual>>,
    fixed: Res<Time<Fixed>>,
    screen: Res<crate::presentation::interface::Screen>,
    game: Option<Res<State<crate::core::GameState>>>,
    cursors: Query<&bevy::window::CursorOptions, With<PrimaryWindow>>,
    mut st: Local<(u8, f32, f32, f32)>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(path) = std::env::var_os("RUSTLINE_STATE_SHOT") else { return };
    let now = real.elapsed_secs();
    let pointer = cursors.iter().next().is_some_and(|c| c.visible);
    let state = game.map(|g| *g.get());
    match st.0 {
        0 if run.screen == ScreenMode::Title && now > 4.0 => {
            keys.press(KeyCode::Space);
            keys.press(KeyCode::KeyK);
            keys.press(KeyCode::KeyG);
            keys.press(KeyCode::KeyO);
            *st = (1, now, 0.0, 0.0);
        }
        1 => {
            for k in [KeyCode::Space, KeyCode::KeyK, KeyCode::KeyG, KeyCode::KeyO] {
                keys.release(k);
            }
            if now - st.1 > 1.5 {
                println!("rustline stati: titolo dopo Spazio, K, G, O: stato {state:?}, schermo {:?}, tempo fermo {}, puntatore visibile {pointer}", *screen, vt.is_paused());
                close(&mut run, ScreenMode::Travel, &mut vt);
                *st = (2, now, vt.elapsed_secs(), fixed.elapsed_secs());
            }
        }
        2 if now - st.1 > 4.0 => {
            println!(
                "rustline stati: viaggio dopo 4 s: stato {state:?}, tempo fermo {}, tempo di gioco passato {:.3} s, passi fissi {:.3} s, puntatore visibile {pointer}",
                vt.is_paused(),
                vt.elapsed_secs() - st.2,
                fixed.elapsed_secs() - st.3
            );
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(std::path::PathBuf::from(path)));
            st.0 = 3;
            st.1 = now;
        }
        3 if now - st.1 > 2.0 => {
            exit.write(AppExit::Success);
            st.0 = 4;
        }
        _ => {}
    }
}

/// The proof of a field (`RUSTLINE_PLAY_SHOT=<file.png>`, with `RUSTLINE_NO_TITLE=1`): `RUSTLINE_PLAY_SHOT_S` seconds
/// (10 by default) after the sector's field is on, a screenshot, then the game shuts. The save is not touched.
pub fn play_shot(mut commands: Commands, run: Res<CampaignRun>, real: Res<Time<Real>>, mut st: Local<(u8, f32)>, mut exit: MessageWriter<AppExit>) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(path) = std::env::var_os("RUSTLINE_PLAY_SHOT") else { return };
    let wait = std::env::var("RUSTLINE_PLAY_SHOT_S").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(10.0);
    let now = real.elapsed_secs();
    match st.0 {
        0 if run.screen == ScreenMode::Shut => *st = (1, now),
        1 if now - st.1 > wait => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(std::path::PathBuf::from(path)));
            *st = (2, now);
        }
        2 if now - st.1 > 2.0 => {
            exit.write(AppExit::Success);
            *st = (3, now);
        }
        _ => {}
    }
}

/// The proof of leaving through the workshop (`RUSTLINE_LEAVE_SHOT=<file.png>`, with `RUSTLINE_NO_TITLE=1`): 8 s
/// into the field the sector is left as a mission done leaves it (Enter from anywhere); the field workshop must open
/// (a screenshot); then Enter, and the campaign's map must follow with what the run carries (on the console). The
/// save is written as a real departure writes it: keep a copy.
#[allow(clippy::too_many_arguments)]
pub fn leave_shot(
    mut commands: Commands,
    run: Res<CampaignRun>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    real: Res<Time<Real>>,
    mut ask: Option<ResMut<crate::presentation::interface::LeaveAsk>>,
    screen: Res<crate::presentation::interface::Screen>,
    game: Option<Res<State<crate::core::GameState>>>,
    mut st: Local<(u8, f32)>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(path) = std::env::var_os("RUSTLINE_LEAVE_SHOT") else { return };
    let now = real.elapsed_secs();
    let state = game.map(|g| *g.get());
    match st.0 {
        0 if run.screen == ScreenMode::Shut => *st = (1, now),
        1 if now - st.1 > 8.0 => {
            if let Some(a) = ask.as_deref_mut() {
                a.asked = true;
                a.exit = false;
            }
            *st = (2, now);
        }
        2 if now - st.1 > 3.0 => {
            println!("rustline officina: chiesta l'uscita: schermo {:?}, stato {state:?}", *screen);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(std::path::PathBuf::from(path)));
            *st = (3, now);
        }
        3 if now - st.1 > 2.0 => {
            keys.press(KeyCode::Enter);
            *st = (4, now);
        }
        4 => {
            keys.release(KeyCode::Enter);
            if now - st.1 > 4.0 {
                let c = run.carry();
                println!(
                    "rustline officina: dopo Invio: campagna {:?}, stato {state:?}, carico: {} rottami, integrità {:.0}%, arma {}",
                    run.screen,
                    c.scrap,
                    c.hp * 100.0,
                    c.loadout.as_ref().map_or("nessuna".to_string(), |l| l.weapon.clone())
                );
                exit.write(AppExit::Success);
                *st = (5, now);
            }
        }
        _ => {}
    }
}

/// The proof of a Horde vehicle's wreck (`RUSTLINE_SCRAP_SHOT=<file.png>`, with `RUSTLINE_NO_TITLE=1`): 8 s into the
/// field the first Horde vehicle on the map is destroyed (its hit points taken), the tank set 3 m from where it stood;
/// the scrap before and after on the console (a wreck pays `scrap_vehicle`, not a man's), a screenshot, the game
/// shuts. The save is not touched.
#[allow(clippy::too_many_arguments)]
pub fn scrap_shot(
    mut commands: Commands,
    run: Res<CampaignRun>,
    real: Res<Time<Real>>,
    scrap: Res<super::economy::Scrap>,
    mut fleet: ResMut<crate::horde::Fleet>,
    intel: Res<super::intel::Intel>,
    mut tanks: Query<(&mut crate::systems::tank::Tank, &mut crate::systems::TankPrev)>,
    mut st: Local<(u8, f32, i32, Option<Vec2>)>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(path) = std::env::var_os("RUSTLINE_SCRAP_SHOT") else { return };
    let now = real.elapsed_secs();
    match st.0 {
        0 if run.screen == ScreenMode::Shut => *st = (1, now, 0, None),
        1 if now - st.1 > 8.0 => {
            let kinds: Vec<String> = fleet.vehs.iter().filter(|v| v.hit.alive()).map(|v| fleet.defs[v.kind].id.clone()).collect();
            println!("rustline rottami: mezzi dell'Orda nel settore: {}", if kinds.is_empty() { "nessuno".into() } else { kinds.join(", ") });
            let Some(v) = fleet.vehs.iter_mut().find(|v| v.hit.alive()) else {
                exit.write(AppExit::Success);
                st.0 = 9;
                return;
            };
            v.hit.hp = 0.0;
            *st = (2, now, scrap.0, Some(v.d.pos));
        }
        2 if now - st.1 > 2.0 => {
            let at = st.3.unwrap_or_default();
            println!("rustline rottami: distrutto, rottami {} -> {}, relitti da spogliare {}", st.2, scrap.0, intel.wrecks.iter().filter(|w| !w.stripped).count());
            if let Ok((mut t, mut prev)) = tanks.single_mut() {
                let to = (at - t.pos).normalize_or(Vec2::X);
                t.pos = at - to * 3.0;
                t.speed = 0.0;
                prev.0 = t.clone();
            }
            st.0 = 3;
            st.1 = now;
        }
        3 if now - st.1 > 3.0 => {
            println!("rustline rottami: carro sul relitto, rottami {} (prima della distruzione {})", scrap.0, st.2);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(std::path::PathBuf::from(path)));
            st.0 = 4;
            st.1 = now;
        }
        4 if now - st.1 > 2.0 => {
            exit.write(AppExit::Success);
            st.0 = 5;
        }
        _ => {}
    }
}

/// The proof of a camp's guard (`RUSTLINE_CAMP_SHOT=<file.png>`, with `RUSTLINE_NO_TITLE=1`): 6 s into the field
/// the tank is set 30 m from the nearest camp, outside `guard_counter`, and the camp alerted on it; on the console where each of its men stands at
/// once and 12 s later (from the camp's middle, from his own post, from the nearest comrade), a screenshot, the game
/// shuts. The save is not touched.
#[allow(clippy::too_many_arguments)]
pub fn camp_shot(
    mut commands: Commands,
    run: Res<CampaignRun>,
    real: Res<Time<Real>>,
    play: Res<super::sector::SectorPlay>,
    battle: Option<ResMut<crate::systems::combat::Battle>>,
    inf: Option<Res<crate::systems::infantry::Infantry>>,
    mut tanks: Query<(&mut crate::systems::tank::Tank, &mut crate::systems::TankPrev)>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    ui: Option<ResMut<crate::presentation::interface::UiState>>,
    mut st: Local<(u8, f32)>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(path) = std::env::var_os("RUSTLINE_CAMP_SHOT") else { return };
    let (Some(mut b), Some(inf)) = (battle, inf) else { return };
    let now = real.elapsed_secs();
    let Ok((mut t, mut prev)) = tanks.single_mut() else { return };
    let Some(camp) = play.camps.iter().min_by(|a, c| a.at.distance(t.pos).total_cmp(&c.at.distance(t.pos))) else { return };
    if st.0 == 1 && now - st.1 > 6.0 {
        let mid = b.bands[camp.band].wps.first().copied().unwrap_or(camp.at);
        let to = (t.pos - mid).normalize_or(Vec2::X);
        t.pos = mid + to * 30.0;
        t.heading = (-to.x).atan2(-to.y);
        t.speed = 0.0;
        prev.0 = t.clone();
        let now_b = b.t;
        let band = &mut b.bands[camp.band];
        band.state = crate::systems::ai::BandState::Engaged;
        band.since = now_b;
        band.seen_t = now_b;
        band.contact = Some(crate::systems::ai::Contact { at: t.pos, err_m: 0.0, t: now_b, seen: true });
    }
    if st.0 >= 2 {
        // the camera over the camp, the keys' panel shut
        let mid = b.bands[camp.band].wps.first().copied().unwrap_or(camp.at);
        for mut cam in &mut cams {
            cam.focus = mid;
            cam.dist = 40.0;
        }
        if let Some(mut ui) = ui {
            ui.help = false;
        }
    }
    let band = &b.bands[camp.band];
    let report = |when: &str, tp: Vec2| {
        let men: Vec<Vec2> = inf.squads[band.squad].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
        let line: Vec<String> = inf.squads[band.squad]
            .soldiers
            .iter()
            .enumerate()
            .filter(|(_, m)| m.alive())
            .map(|(k, m)| {
                let post = band.homes.get(k).map_or(-1.0, |h| h.distance(m.pos));
                let mate = men.iter().filter(|p| **p != m.pos).map(|p| p.distance(m.pos)).fold(f32::INFINITY, f32::min);
                format!("{:.1}/{:.1}/{:.1}{}", m.pos.distance(camp.at), post, mate, if m.cover > 0 { "R" } else { "" })
            })
            .collect();
        println!("rustline campo {when}: stato {:?}, carro a {:.0} m; uomini (dal centro/dal posto/dal compagno, R al riparo): {}", band.state, tp.distance(camp.at), line.join("  "));
    };
    match st.0 {
        0 if run.screen == ScreenMode::Shut => *st = (1, now),
        1 if now - st.1 > 6.0 => {
            report("subito", t.pos);
            *st = (2, now);
        }
        2 if now - st.1 > 12.0 => {
            report("dopo 12 s", t.pos);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(std::path::PathBuf::from(path)));
            *st = (3, now);
        }
        3 if now - st.1 > 2.0 => {
            exit.write(AppExit::Success);
            st.0 = 4;
        }
        _ => {}
    }
}

/// The proof of the cover in the open ground (`RUSTLINE_COVER_SHOT=<file.png>`, with `RUSTLINE_NO_TITLE=1`): 5 s into
/// the field the tank is set 12 m short of the group of cover nearest it, the camera over the group; on the console how
/// many groups and lone ruins the map holds and how many cells round the group give a man cover, a screenshot, the game
/// shuts. The save is not touched.
#[allow(clippy::too_many_arguments)]
pub fn cover_shot(
    mut commands: Commands,
    run: Res<CampaignRun>,
    real: Res<Time<Real>>,
    land: Option<Res<crate::world::MapLand>>,
    inf: Option<Res<crate::systems::infantry::Infantry>>,
    cfg: Res<crate::config::GameConfig>,
    mut tanks: Query<(&mut crate::systems::tank::Tank, &mut crate::systems::TankPrev)>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    ui: Option<ResMut<crate::presentation::interface::UiState>>,
    mut st: Local<(u8, f32, Vec2)>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(path) = std::env::var_os("RUSTLINE_COVER_SHOT") else { return };
    let (Some(land), Some(inf)) = (land, inf) else { return };
    let now = real.elapsed_secs();
    let Ok((mut t, mut prev)) = tanks.single_mut() else { return };
    match st.0 {
        0 if run.screen == ScreenMode::Shut => *st = (1, now, Vec2::ZERO),
        1 if now - st.1 > 5.0 => {
            let Some(g) = land.cover.iter().map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5)).min_by(|a, b| a.distance(t.pos).total_cmp(&b.distance(t.pos))) else {
                println!("rustline ripari: nessun gruppo sulla mappa");
                exit.write(AppExit::Success);
                st.0 = 9;
                return;
            };
            let to = (t.pos - g).normalize_or(Vec2::X);
            t.pos = g + to * 12.0;
            t.heading = (-to.x).atan2(-to.y);
            t.speed = 0.0;
            prev.0 = t.clone();
            let nav = &inf.nav;
            let mut cells = 0;
            for dz in -6..=6 {
                for dx in -6..=6 {
                    let p = g + Vec2::new(dx as f32, dz as f32);
                    if nav.cover_from(p, t.pos, &cfg.pathing) > 0 {
                        cells += 1;
                    }
                }
            }
            println!(
                "rustline ripari: {} gruppi di ripari, {} rovine isolate; il gruppo a {:.0} {:.0}: {cells} celle entro 6 m al riparo dal carro",
                land.cover.len(),
                land.lone_ruins.len(),
                g.x,
                g.y
            );
            *st = (2, now, g);
        }
        2 if now - st.1 > 3.0 => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(std::path::PathBuf::from(path)));
            st.0 = 3;
            st.1 = now;
        }
        3 if now - st.1 > 2.0 => {
            exit.write(AppExit::Success);
            st.0 = 4;
        }
        _ => {}
    }
    if st.0 >= 2 && st.0 < 9 {
        for mut cam in &mut cams {
            cam.focus = st.2;
            cam.dist = 30.0;
        }
        if let Some(mut ui) = ui {
            ui.help = false;
        }
    }
}

/// Draws the title again when it changed (`drawTitle`).
pub fn draw_title(mut commands: Commands, mut run: ResMut<CampaignRun>, roots: Query<Entity, With<TitleScreen>>, windows: Query<&Window, With<PrimaryWindow>>) {
    let open = run.screen == ScreenMode::Title;
    let Ok(win) = windows.single() else { return };
    if !open {
        for e in &roots {
            commands.entity(e).despawn();
        }
        return;
    }
    let Some(t) = run.title.as_mut() else { return };
    if !t.dirty && !roots.is_empty() {
        return;
    }
    t.dirty = false;
    for e in &roots {
        commands.entity(e).despawn();
    }
    let (w, h) = (win.width(), win.height());
    let mut hits = Vec::new();
    let t = &*t;
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            BackgroundColor(Color::srgba(0.118, 0.063, 0.039, 0.72)),
            GlobalZIndex(110),
            TitleScreen,
        ))
        .with_children(|p| draw(p, &mut hits, t, w, h));
    if let Some(t) = run.title.as_mut() {
        t.hits = hits;
    }
}

/// A button: a frame, its label centred, highlighted when `on`.
#[allow(clippy::too_many_arguments)]
fn button(p: &mut ChildSpawnerCommands, hits: &mut Vec<(Rect, TitleAct)>, x: f32, y: f32, w: f32, h: f32, label: &str, size: f32, a: TitleAct, on: bool) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(x),
            top: Val::Px(y),
            width: Val::Px(w),
            height: Val::Px(h),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(if on { hex("#6a4a22", 0.95) } else { hex("#3c2816", 0.92) }),
        BorderColor::all(hex(if on { "#ffd27a" } else { "#c08040" }, 1.0)),
    ))
    .with_children(|q| {
        q.spawn((Text::new(plain(label)), TextFont { font_size: bevy::text::FontSize::Px(size), ..default() }, TextColor(hex(TEXT, 1.0))));
    });
    hits.push((Rect::new(x, y, x + w, y + h), a));
}

/// A hull seen from the side, small (`hullIcon`), centred on (x, y).
fn hull_icon(p: &mut ChildSpawnerCommands, id: &str, x: f32, y: f32, col: Color) {
    let dark = hex("#1d1b1a", 1.0);
    let r = |p: &mut ChildSpawnerCommands, a: f32, b: f32, w: f32, h: f32, c: Color| rect(p, x + a, y + b, w, h, c);
    match id {
        "mbt" => {
            r(p, -30.0, -2.0, 60.0, 12.0, col);
            r(p, -14.0, -12.0, 28.0, 10.0, col);
            r(p, 14.0, -9.0, 30.0, 4.0, col);
        }
        "light" => {
            r(p, -24.0, 0.0, 48.0, 10.0, col);
            r(p, -10.0, -9.0, 20.0, 9.0, col);
            r(p, 10.0, -6.0, 20.0, 3.0, col);
        }
        _ => {
            r(p, -30.0, -8.0, 60.0, 18.0, col);
            r(p, -4.0, -14.0, 12.0, 6.0, col);
            r(p, 8.0, -12.0, 14.0, 2.0, col);
            r(p, -26.0, -4.0, 6.0, 6.0, dark);
            r(p, -16.0, -4.0, 6.0, 6.0, dark);
        }
    }
    let (a, wd) = if id == "light" { (-24.0, 48.0) } else { (-30.0, 60.0) };
    r(p, a, 10.0, wd, 5.0, dark);
}

/// Everything on the title.
fn draw(p: &mut ChildSpawnerCommands, hits: &mut Vec<(Rect, TitleAct)>, t: &Title, w: f32, h: f32) {
    let cx = w * 0.5;
    // the lower half darker, as the JS's gradient
    rect(p, 0.0, h * 0.45, w, h * 0.55, Color::srgba(0.118, 0.063, 0.039, 0.6));
    rect(p, cx - 430.0, 70.0, 860.0, 120.0, Color::srgba(0.11, 0.078, 0.063, 0.8));
    text_c(p, cx, 80.0, "RUSTLINE COMMANDER", 62.0, hex("#ffcf8a", 1.0));
    text_c(p, cx, 154.0, "Un carro, una radio, poche squadre di disperati. La terra bruciata cambia a ogni run.", 14.0, hex(TEXT, 1.0));
    // the hull picked: what it is (in the JS's level test's place)
    let (lx, ly) = (cx - 470.0, 220.0);
    panel(p, lx, ly, 450.0, 384.0);
    if let Some(c) = t.cards.iter().find(|c| c.def.id == t.pick) {
        text(p, lx + 20.0, ly + 12.0, &format!("Mezzo scelto: {}", c.def.name), 20.0, hex(HEAD, 1.0));
        hull_icon(p, &c.def.id, lx + 380.0, ly + 70.0, hex("#b6d77a", 1.0));
        let fords = if c.def.swims {
            format!("anfibio: nuota oltre {:.1} m", c.def.deep_water_m)
        } else {
            format!("guada fino a {:.1} m", c.def.deep_water_m)
        };
        let rows = [
            ("Integrità", format!("{:.0}", c.hp)),
            ("Velocità", format!("{:.0} km/h", c.speed * 3.6)),
            ("Arma principale", c.weapon.clone()),
            ("Sistemi avanzati", c.slots.to_string()),
            ("Posti a bordo", c.seats.to_string()),
            ("Acqua", fords),
            ("Squadra iniziale", if c.def.kit.is_empty() { "quella di sempre".into() } else { c.def.kit.iter().map(|k| kit_name(k)).collect::<Vec<_>>().join(", ") }),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = ly + 120.0 + i as f32 * 30.0;
            text(p, lx + 24.0, y, k, 15.0, hex(DIM, 1.0));
            text_w(p, lx + 180.0, y, 255.0, v, 14.0, hex(TEXT, 1.0));
        }
        for (i, l) in c.def.desc.iter().enumerate() {
            text(p, lx + 24.0, ly + 50.0 + i as f32 * 20.0, l, 14.0, hex(TEXT, 1.0));
        }
    }
    // the achievements (`drawAchievements`)
    let (ax, ay) = (cx + 20.0, 220.0);
    panel(p, ax, ay, 450.0, 190.0);
    let won = ACHIEVEMENTS.iter().filter(|a| t.meta.ach.iter().any(|x| x == a.id)).count();
    text(p, ax + 20.0, ay + 12.0, &format!("Achievement  ({won} / {})", ACHIEVEMENTS.len()), 18.0, hex(HEAD, 1.0));
    for (i, a) in ACHIEVEMENTS.iter().enumerate() {
        let y = ay + 46.0 + i as f32 * 30.0;
        let done = t.meta.ach.iter().any(|x| x == a.id);
        text(p, ax + 20.0, y, &format!("{} {}", if done { "+" } else { "·" }, a.name), 14.0, hex(if done { "#9fe07a" } else { TEXT }, 1.0));
        let unlock = t.cards.iter().find(|c| c.def.id == a.unlock).map_or(a.unlock, |c| c.def.short.as_str());
        text_w(p, ax + 180.0, y + 2.0, 260.0, &format!("{} > {unlock}", a.desc), 10.0, hex(if done { "#8fa87a" } else { DIM }, 1.0));
    }
    // the hull picker (`drawHullPicker`)
    let (px, py) = (cx + 20.0, 420.0);
    panel(p, px, py, 450.0, 184.0);
    text(p, px + 20.0, py + 8.0, "Mezzo di comando  (click o frecce)", 16.0, hex(HEAD, 1.0));
    for (i, c) in t.cards.iter().enumerate() {
        let bx = px + 14.0 + i as f32 * 144.0;
        let on = t.pick == c.def.id;
        let open = t.meta.open(&c.def.id);
        button(p, hits, bx, py + 34.0, 138.0, 140.0, "", 12.0, TitleAct::Pick(i), on && open);
        hull_icon(p, &c.def.id, bx + 69.0, py + 66.0, hex(if !open { "#4a4038" } else if on { "#b6d77a" } else { "#8a9a6a" }, 1.0));
        text_in(p, bx, py + 88.0, &c.def.name, 12.0, hex(if on { "#eaf7d0" } else if open { TEXT } else { "#7a6a58" }, 1.0));
        if open {
            for (k, l) in c.def.desc.iter().enumerate() {
                text_in(p, bx, py + 108.0 + k as f32 * 20.0, l, 9.0, hex(DIM, 1.0));
            }
        } else {
            text_in(p, bx, py + 112.0, "BLOCCATO", 12.0, hex("#e08a6a", 1.0));
            for (k, a) in ACHIEVEMENTS.iter().filter(|a| a.unlock == c.def.id).enumerate() {
                text_in(p, bx, py + 130.0 + k as f32 * 14.0, a.name, 10.0, hex(DIM, 1.0));
            }
        }
    }
    // the saved run (`loadRunSave`, `runSaveLine`)
    if let Some(line) = &t.saved {
        button(p, hits, cx - 470.0, h - 250.0, 450.0, 44.0, "Continua la run  (C)", 20.0, TitleAct::Resume, false);
        text_c(p, cx - 245.0, h - 198.0, line, 12.0, hex("#e8dcc8", 1.0));
    } else if t.old {
        text_c(p, cx - 245.0, h - 210.0, "La run salvata è di una versione precedente (la mappa della campagna è cambiata): non si può riprendere.", 13.0, hex("#c8a888", 1.0));
    }
    let start = if t.saved.is_some() { "Invio: nuova run (sovrascrive quella salvata)" } else { "Invio per iniziare" };
    button(p, hits, cx - 280.0, h - 160.0, 560.0, 50.0, start, if t.saved.is_some() { 16.0 } else { 24.0 }, TitleAct::Start, true);
    // the sandbox: hulls, weapons, upgrades and soldiers on the test map, its enemies still till F5 (the director,
    // 2026-12-10: "un tasto apposta nel menu principale")
    button(p, hits, 16.0, 16.0, 300.0, 40.0, "Sandbox di prova  (T)", 18.0, TitleAct::Prova, true);
    let foot = if t.msg.is_empty() { "Fuggi per 8 settori fino all'esercito e resisti all'ultimo assalto dell'Orda. Nuovi mezzi solo con gli achievement." } else { t.msg.as_str() };
    text_c(p, cx, h - 96.0, foot, 12.0, hex(if t.msg.is_empty() { TEXT } else { GOLD }, 1.0));
    // development only: wipes achievements and unlocked hulls; opens every hull
    if cfg!(feature = "dev") {
        button(p, hits, w - 170.0, 16.0, 150.0, 32.0, "RESET dati", 13.0, TitleAct::Reset, false);
        button(p, hits, w - 330.0, 16.0, 150.0, 32.0, "Sblocca mezzi", 13.0, TitleAct::UnlockAll, false);
    }
}

/// Text centred in a hull card 138 px wide.
fn text_in(p: &mut ChildSpawnerCommands, x: f32, y: f32, s: &str, size: f32, col: Color) {
    p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(x), width: Val::Px(138.0), top: Val::Px(y), justify_content: JustifyContent::Center, ..default() },))
        .with_children(|q| {
            q.spawn((Text::new(plain(s)), TextFont { font_size: bevy::text::FontSize::Px(size), ..default() }, TextColor(col), TextLayout::justify(bevy::text::Justify::Center), Node { max_width: Val::Px(130.0), ..default() }));
        });
}

/// A soldier's role in a few words, for the starting squad.
fn kit_name(k: &str) -> &str {
    match k {
        "rifle" => "fuciliere",
        "mg" => "mitragliere",
        "scout" => "esploratore",
        "sniper" => "tiratore",
        "at" => "anticarro",
        "medic" => "medico",
        "eng" => "geniere",
        _ => k,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title() -> Title {
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).unwrap();
        let cards = HullDef::all(&content).into_iter().map(|def| HullCard { def, hp: 0.0, speed: 0.0, weapon: String::new(), slots: 0, seats: 0 }).collect();
        Title { cards, pick: "apc".into(), meta: Meta::default(), meta_path: std::path::PathBuf::new(), saved: None, after: ScreenMode::Shut, old: false, msg: String::new(), dirty: false, hits: Vec::new() }
    }

    #[test]
    fn the_arrows_pick_only_the_open_hulls_in_turn() {
        let mut t = title();
        assert_eq!(t.cards.iter().map(|c| c.def.id.as_str()).collect::<Vec<_>>(), ["apc", "light", "mbt"]);
        t.step(1);
        assert_eq!(t.pick, "apc", "the APC alone is open");
        t.meta.unlocked.push("mbt".into());
        t.step(1);
        assert_eq!(t.pick, "mbt", "the locked light hull is skipped");
        t.step(1);
        assert_eq!(t.pick, "apc");
        t.step(-1);
        assert_eq!(t.pick, "mbt");
    }
}
