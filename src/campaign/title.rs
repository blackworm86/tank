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
//!
//! **Sviluppo: mappe (M)** (the director, 2026-12-13: "un sotto menù dal menu principale, solo per lo sviluppo, da cui
//! posso selezionare una mappa da testare, ogni volta che si aggiorni con le opzioni nuove"): the stages of modules to
//! try, their look, impianto and seed picked by buttons, started in a new process as `--moduli` would. The looks come
//! from config/modules.toml and the impianti from [`crate::world::modular::LAYOUTS`], the list `--layout` reads too:
//! a new look or impianto shows here by itself, the newest marked NUOVO.
//!
//! **Visore modelli (V)**, marked NUOVO (the director, 2026-12-21: «solo per la fase di sviluppo, un viewer di mezzi e
//! soldati, così che possa vederli in 3d»): every model of the game turned with the mouse, in a window of its own
//! (`--visore`, src/presentation/visore.rs); the title stays open behind it.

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
    /// Development: the model viewer in a new window (`--visore`, src/presentation/visore.rs).
    Viewer,
    /// Development: open the maps' menu ([`DevMaps`]) ...
    DevOpen,
    /// ... back to the title ...
    DevBack,
    /// ... a look (`None`: the seed picks) ...
    DevLook(Option<usize>),
    /// ... an impianto of the look's grammar (`None`: the seed picks) ...
    DevLayout(Option<usize>),
    /// ... the Horde's base and its cage on or off ...
    DevBase(bool),
    /// ... the Horde's radio relay on or off ...
    DevRelay(bool),
    /// ... the building site of the Horde's outpost on or off ...
    DevSite(bool),
    /// ... the seed moved by this much ...
    DevSeed(i32),
    /// ... a seed at random ...
    DevSeedRandom,
    /// ... and the stage started with the hull picked.
    DevLaunch,
}

/// The development menu of the maps: what is picked.
#[derive(Clone, Debug)]
pub struct DevMaps {
    /// config/modules.toml (its looks and impianti), or why it could not be read.
    pub cfg: Result<crate::world::modular::ModCfg, String>,
    /// The look picked, an index of its looks (`None`: the seed picks).
    pub look: Option<usize>,
    /// The impianto picked, an index of the look's impianti (`None`: the seed picks).
    pub layout: Option<usize>,
    /// The seed.
    pub seed: u32,
    /// The stage has the Horde's base and its cage where it has an outpost of the raiders' (`--base`,
    /// design/ia-generale.md §4).
    pub base: bool,
    /// The stage has the Horde's radio relay by its outpost's camp (`--relay`, design/ia-generale.md §3.1).
    pub relay: bool,
    /// The stage has the building site of the Horde's outpost by its outpost's camp (`--cantiere`, §3.1).
    pub site: bool,
}

impl DevMaps {
    /// The menu on `cfg` (config/modules.toml read), seed 1, nothing else picked.
    pub fn new(cfg: Result<crate::world::modular::ModCfg, String>) -> Self {
        Self { cfg, look: None, layout: None, seed: 1, base: false, relay: false, site: false }
    }

    /// The menu on the game's config/modules.toml.
    pub fn load() -> Self {
        let cwd = std::env::current_dir().unwrap_or_default();
        let exe = std::env::current_exe().ok();
        let cfg = crate::config::find_config(&cwd, exe.as_deref().and_then(std::path::Path::parent), std::path::Path::is_file)
            .ok_or_else(|| "config/game.toml non trovato".to_string())
            .map(|p| crate::config::game_root(&p).join("config/modules.toml"))
            .and_then(|p| std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display())))
            .and_then(|t| toml::from_str(&t).map_err(|e| format!("config/modules.toml: {e}")));
        Self::new(cfg)
    }

    /// The impianti of the look picked (none for no look, or a look without a grammar).
    pub fn layouts(&self) -> Vec<crate::world::modular::LayoutChoice> {
        match (&self.cfg, self.look) {
            (Ok(c), Some(l)) => crate::world::modular::layouts_of(c, l),
            _ => Vec::new(),
        }
    }

    /// The game's arguments for the stage picked with hull `hull`.
    pub fn args(&self, hull: &str) -> Vec<String> {
        let mut a = vec!["--moduli".to_string()];
        if let (Ok(c), Some(l)) = (&self.cfg, self.look)
            && let Some(look) = c.looks.get(l)
        {
            a.extend(["--biome".to_string(), look.id.clone()]);
        }
        if let Some(lay) = self.layout.and_then(|k| self.layouts().get(k).copied()) {
            a.extend(["--layout".to_string(), lay.id.to_string()]);
        }
        if self.base {
            a.push("--base".to_string());
        }
        if self.relay {
            a.push("--relay".to_string());
        }
        if self.site {
            a.push("--cantiere".to_string());
        }
        a.extend(["--seed".to_string(), self.seed.to_string(), "--hull".to_string(), hull.to_string()]);
        a
    }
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
    /// The development menu of the maps, while it is open.
    pub dev: Option<DevMaps>,
}

impl Title {
    /// The cards' hulls open now, in order.
    fn open_ids(&self) -> Vec<String> {
        self.cards.iter().filter(|c| self.meta.open(&c.def.id)).map(|c| c.def.id.clone()).collect()
    }

    /// The hull a row down (`d` = 1) or up (-1) from the one picked, in the picker's rows of three, when it is open;
    /// else the pick stays.
    pub fn step_row(&mut self, d: i32) {
        let Some(i) = self.cards.iter().position(|c| c.def.id == self.pick) else { return };
        let j = i as i32 + d * PICK_COLS as i32;
        if let Some(c) = usize::try_from(j).ok().and_then(|j| self.cards.get(j))
            && self.meta.open(&c.def.id)
        {
            self.pick = c.def.id.clone();
            self.dirty = true;
        }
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
    // the maps' menu: Enter starts the stage, Esc goes back, the arrows move the seed
    if t.dev.is_some() {
        if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
            acts.push(TitleAct::DevLaunch);
        }
        if keys.just_pressed(KeyCode::Escape) {
            acts.push(TitleAct::DevBack);
        }
        if keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::ArrowUp]) {
            acts.push(TitleAct::DevSeed(1));
        }
        if keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::ArrowDown]) {
            acts.push(TitleAct::DevSeed(-1));
        }
        for a in acts {
            act(&mut run, a, &mut vt, &mut exit);
        }
        return;
    }
    if keys.just_pressed(KeyCode::KeyM) {
        acts.push(TitleAct::DevOpen);
    }
    if keys.just_pressed(KeyCode::ArrowRight) {
        t.step(1);
    }
    if keys.just_pressed(KeyCode::ArrowLeft) {
        t.step(-1);
    }
    // the picker's rows: down to the Rats' hulls and up again
    if keys.just_pressed(KeyCode::ArrowDown) {
        t.step_row(1);
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        t.step_row(-1);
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
    if keys.just_pressed(KeyCode::KeyV) {
        acts.push(TitleAct::Viewer);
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
        TitleAct::DevOpen => t.dev = Some(DevMaps::load()),
        TitleAct::DevBack => t.dev = None,
        TitleAct::DevLook(l) => {
            if let Some(d) = t.dev.as_mut() {
                d.look = l;
                d.layout = None;
            }
        }
        TitleAct::DevLayout(k) => {
            if let Some(d) = t.dev.as_mut() {
                d.layout = k;
            }
        }
        TitleAct::DevBase(on) => {
            if let Some(d) = t.dev.as_mut() {
                d.base = on;
            }
        }
        TitleAct::DevRelay(on) => {
            if let Some(d) = t.dev.as_mut() {
                d.relay = on;
            }
        }
        TitleAct::DevSite(on) => {
            if let Some(d) = t.dev.as_mut() {
                d.site = on;
            }
        }
        TitleAct::DevSeed(by) => {
            if let Some(d) = t.dev.as_mut() {
                d.seed = (i64::from(d.seed) + i64::from(by)).clamp(1, i64::from(u32::MAX)) as u32;
            }
        }
        TitleAct::DevSeedRandom => {
            if let Some(d) = t.dev.as_mut() {
                let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.subsec_nanos());
                d.seed = 1 + n % 9999;
            }
        }
        TitleAct::DevLaunch => {
            // a new process on the stage picked, straight to play (as `--moduli` from the command line)
            if let Some(d) = t.dev.as_ref() {
                let args = d.args(&t.pick);
                match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(&args).env("RUSTLINE_NO_TITLE", "1").spawn()) {
                    Ok(_) => {
                        exit.write(AppExit::Success);
                    }
                    Err(e) => t.msg = format!("La mappa non parte: {e}"),
                }
            }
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
        TitleAct::Viewer => {
            // a window of its own: the title stays where it is
            match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg("--visore").env_remove("RUSTLINE_NO_TITLE").spawn()) {
                Ok(_) => t.msg = "Visore modelli aperto in un'altra finestra.".into(),
                Err(e) => t.msg = format!("Il visore non parte: {e}"),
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
            // `RUSTLINE_TITLE_DEV=<look>,<impianto>,<seed>[,base][,relay][,site]`: the maps' menu open on that pick (its evidence)
            if let Ok(v) = std::env::var("RUSTLINE_TITLE_DEV") {
                let mut d = DevMaps::load();
                let parts: Vec<&str> = v.split(',').collect();
                if let Ok(c) = &d.cfg {
                    d.look = parts.first().and_then(|id| c.looks.iter().position(|l| l.id == *id));
                }
                d.layout = parts.get(1).and_then(|id| d.layouts().iter().position(|l| l.id == *id));
                d.seed = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
                d.base = parts.iter().skip(3).any(|x| *x == "base");
                d.relay = parts.iter().skip(3).any(|x| *x == "relay");
                d.site = parts.iter().skip(3).any(|x| *x == "site");
                t.dev = Some(d);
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
        band.contact = Some(crate::systems::ai::Contact { at: t.pos, err_m: 0.0, t: now_b, seen: true, why: crate::systems::ai::Why::Order });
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
        // the mech on its two legs, the torso and the guns on its arms; no tracks
        "mech" => {
            r(p, -9.0, -16.0, 18.0, 12.0, col);
            r(p, 2.0, -13.0, 26.0, 3.0, col);
            r(p, 2.0, -8.0, 22.0, 3.0, col);
            r(p, -8.0, -4.0, 5.0, 8.0, col);
            r(p, 3.0, -4.0, 5.0, 8.0, col);
            r(p, -10.0, 4.0, 5.0, 8.0, col);
            r(p, 5.0, 4.0, 5.0, 8.0, col);
            r(p, -14.0, 12.0, 11.0, 3.0, dark);
            r(p, 3.0, 12.0, 11.0, 3.0, dark);
            return;
        }
        // the hovertank: a low heavy hull over its side plates, a gap of air under them
        "hovertank" => {
            r(p, -30.0, -2.0, 60.0, 9.0, col);
            r(p, -12.0, -11.0, 22.0, 9.0, col);
            r(p, 10.0, -8.0, 30.0, 3.0, col);
            r(p, -28.0, 7.0, 56.0, 4.0, dark);
            r(p, -34.0, 0.0, 4.0, 5.0, hex("#d89a5a", 1.0));
            return;
        }
        // the modular tank on eight wheels, the arm over its turret
        "carro_modulare" => {
            r(p, -30.0, -5.0, 60.0, 12.0, col);
            r(p, -8.0, -13.0, 18.0, 8.0, col);
            r(p, 10.0, -11.0, 24.0, 3.0, col);
            r(p, -20.0, -17.0, 3.0, 6.0, col);
            r(p, -20.0, -18.0, 10.0, 2.0, col);
            for k in 0..4 {
                r(p, -27.0 + k as f32 * 15.0, 7.0, 9.0, 8.0, dark);
            }
            return;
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
    if let Some(d) = &t.dev {
        draw_dev(p, hits, t, d, w, h);
        return;
    }
    let cx = w * 0.5;
    // the lower half darker, as the JS's gradient
    rect(p, 0.0, h * 0.45, w, h * 0.55, Color::srgba(0.118, 0.063, 0.039, 0.6));
    rect(p, cx - 430.0, 70.0, 860.0, 120.0, Color::srgba(0.11, 0.078, 0.063, 0.8));
    text_c(p, cx, 80.0, "RUSTLINE COMMANDER", 62.0, hex("#ffcf8a", 1.0));
    text_c(p, cx, 154.0, "Un carro, una radio, poche squadre di disperati. La terra bruciata cambia a ogni run.", 14.0, hex(TEXT, 1.0));
    // the hull picked: what it is (in the JS's level test's place)
    let (lx, ly) = (cx - 470.0, 220.0);
    panel(p, lx, ly, 450.0, 300.0);
    if let Some(c) = t.cards.iter().find(|c| c.def.id == t.pick) {
        text(p, lx + 20.0, ly + 12.0, &format!("Mezzo scelto: {}", c.def.name), 20.0, hex(HEAD, 1.0));
        hull_icon(p, &c.def.id, lx + 380.0, ly + 70.0, hex("#b6d77a", 1.0));
        let fords = if c.def.swims && c.def.swim_slow >= 1.0 {
            "vola sopra l'acqua".to_string()
        } else if c.def.swims {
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
            let y = ly + 110.0 + i as f32 * 26.0;
            text(p, lx + 24.0, y, k, 15.0, hex(DIM, 1.0));
            text_w(p, lx + 180.0, y, 255.0, v, 14.0, hex(TEXT, 1.0));
        }
        for (i, l) in c.def.desc.iter().enumerate() {
            text(p, lx + 24.0, ly + 50.0 + i as f32 * 20.0, l, 14.0, hex(TEXT, 1.0));
        }
    }
    // the hull picker (`drawHullPicker`): six hulls in two rows of three (the Rats' three under the JS's)
    let (px, py) = (cx + 20.0, 220.0);
    let rows = t.cards.len().div_ceil(PICK_COLS).max(1);
    let pick_h = 34.0 + rows as f32 * (CARD_H + 6.0) + 4.0;
    panel(p, px, py, 450.0, pick_h);
    text(p, px + 20.0, py + 8.0, "Mezzo di comando  (click o frecce)", 16.0, hex(HEAD, 1.0));
    for (i, c) in t.cards.iter().enumerate() {
        let (bx, by) = card_at(px, py, i);
        let on = t.pick == c.def.id;
        let open = t.meta.open(&c.def.id);
        button(p, hits, bx, by, 138.0, CARD_H, "", 12.0, TitleAct::Pick(i), on && open);
        hull_icon(p, &c.def.id, bx + 69.0, by + 22.0, hex(if !open { "#4a4038" } else if on { "#b6d77a" } else { "#8a9a6a" }, 1.0));
        // a long name a little smaller, on one line
        let name_size = if c.def.name.chars().count() > 18 { 10.5 } else { 12.0 };
        text_in(p, bx, by + 42.0, &c.def.name, name_size, hex(if on { "#eaf7d0" } else if open { TEXT } else { "#7a6a58" }, 1.0));
        if open {
            // the description as one paragraph, wrapped inside the card
            text_in(p, bx, by + 58.0, &c.def.desc.join(" "), 9.0, hex(DIM, 1.0));
        } else {
            text_in(p, bx, by + 60.0, "BLOCCATO", 12.0, hex("#e08a6a", 1.0));
            for (k, a) in ACHIEVEMENTS.iter().filter(|a| a.unlock == c.def.id).enumerate() {
                text_in(p, bx, by + 76.0 + k as f32 * 11.0, a.name, 9.0, hex(DIM, 1.0));
            }
        }
    }
    // the achievements (`drawAchievements`), under the picker
    let (ax, ay) = (cx + 20.0, py + pick_h + 8.0);
    panel(p, ax, ay, 450.0, 34.0 + ACHIEVEMENTS.len() as f32 * 20.0);
    let won = ACHIEVEMENTS.iter().filter(|a| t.meta.ach.iter().any(|x| x == a.id)).count();
    // while every hull is open (the Rats' six, 2026-12-23) no achievement unlocks anything: no «> Leggero» beside them
    let all_open = t.cards.iter().all(|c| t.meta.open(&c.def.id));
    text(p, ax + 20.0, ay + 8.0, &format!("Achievement  ({won} / {})", ACHIEVEMENTS.len()), 15.0, hex(HEAD, 1.0));
    for (i, a) in ACHIEVEMENTS.iter().enumerate() {
        let y = ay + 32.0 + i as f32 * 20.0;
        let done = t.meta.ach.iter().any(|x| x == a.id);
        text(p, ax + 20.0, y, &format!("{} {}", if done { "+" } else { "·" }, a.name), 12.0, hex(if done { "#9fe07a" } else { TEXT }, 1.0));
        let desc = achievement_line(a.desc, (!all_open).then(|| t.cards.iter().find(|c| c.def.id == a.unlock).map_or(a.unlock, |c| c.def.short.as_str())));
        text_w(p, ax + 180.0, y + 1.0, 260.0, &desc, line_size(&desc), hex(if done { "#8fa87a" } else { DIM }, 1.0));
    }
    // the run's buttons in one band under the panels (on the 1280 x 720 window too): the saved run left, the new run
    // right, or the new run alone in the middle
    let bar = (h - 112.0).max(BAR_TOP);
    if let Some(line) = &t.saved {
        button(p, hits, cx - 470.0, bar, 450.0, 44.0, "Continua la run  (C)", 20.0, TitleAct::Resume, false);
        text_c(p, cx - 245.0, bar + 50.0, line, 12.0, hex("#e8dcc8", 1.0));
    } else if t.old {
        text_w(p, cx - 470.0, bar + 4.0, 450.0, "La run salvata è di una versione precedente (la mappa della campagna è cambiata): non si può riprendere.", 13.0, hex("#c8a888", 1.0));
    }
    let start = if t.saved.is_some() { "Invio: nuova run (sovrascrive quella salvata)" } else { "Invio per iniziare" };
    if t.saved.is_some() || t.old {
        button(p, hits, cx + 20.0, bar, 450.0, 44.0, start, 16.0, TitleAct::Start, true);
    } else {
        button(p, hits, cx - 280.0, bar, 560.0, 50.0, start, 24.0, TitleAct::Start, true);
    }
    // the sandbox: hulls, weapons, upgrades and soldiers on the test map, its enemies still till F5 (the director,
    // 2026-12-10: "un tasto apposta nel menu principale")
    button(p, hits, 16.0, 16.0, LEFT_W, 40.0, "Sandbox di prova  (T)", 14.0, TitleAct::Prova, true);
    // the stages of modules to try, the newest options with them (the director, 2026-12-13)
    button(p, hits, 16.0, 62.0, LEFT_W, 40.0, "Sviluppo: mappe  (M)", 14.0, TitleAct::DevOpen, true);
    // every model of the game in 3D, for development (the director, 2026-12-21)
    button(p, hits, 16.0, 108.0, LEFT_W, 40.0, "Visore modelli  (V)  NUOVO", 14.0, TitleAct::Viewer, true);
    let foot = if !t.msg.is_empty() { t.msg.as_str() } else { foot_line(all_open) };
    text_c(p, cx, (bar + 70.0).min(h - 38.0), foot, 12.0, hex(if t.msg.is_empty() { TEXT } else { GOLD }, 1.0));
    // development only: wipes achievements and unlocked hulls; opens every hull
    if cfg!(feature = "dev") {
        button(p, hits, w - 170.0, 16.0, 150.0, 32.0, "RESET dati", 13.0, TitleAct::Reset, false);
        button(p, hits, w - 330.0, 16.0, 150.0, 32.0, "Sblocca mezzi", 13.0, TitleAct::UnlockAll, false);
    }
}

/// The development menu of the maps: the looks, the impianti of the look picked, the seed, the hull, the command line it
/// stands for and the button that starts it.
fn draw_dev(p: &mut ChildSpawnerCommands, hits: &mut Vec<(Rect, TitleAct)>, t: &Title, d: &DevMaps, w: f32, h: f32) {
    let cx = w * 0.5;
    let (x0, y0, pw) = (cx - 470.0, 70.0, 940.0);
    panel(p, x0, y0, pw, (h - 140.0).max(520.0));
    text(p, x0 + 24.0, y0 + 14.0, "Sviluppo: prova delle mappe", 26.0, hex(HEAD, 1.0));
    text(p, x0 + 24.0, y0 + 52.0, "Aspetto, impianto e seme della tappa a moduli. Le opzioni nuove compaiono qui da sole.", 13.0, hex(DIM, 1.0));
    let c = match &d.cfg {
        Ok(c) => c,
        Err(e) => {
            text_w(p, x0 + 24.0, y0 + 100.0, pw - 48.0, &format!("Non riesco a leggere le mappe: {e}"), 15.0, hex("#e08a6a", 1.0));
            button(p, hits, x0 + 24.0, y0 + 160.0, 220.0, 40.0, "Indietro  (Esc)", 16.0, TitleAct::DevBack, false);
            return;
        }
    };
    // the looks
    let mut y = y0 + 92.0;
    text(p, x0 + 24.0, y + 10.0, "Aspetto", 16.0, hex(TEXT, 1.0));
    let mut x = x0 + 150.0;
    button(p, hits, x, y, 120.0, 38.0, "a caso", 14.0, TitleAct::DevLook(None), d.look.is_none());
    x += 128.0;
    for (i, l) in c.looks.iter().enumerate() {
        button(p, hits, x, y, 150.0, 38.0, &l.name, 14.0, TitleAct::DevLook(Some(i)), d.look == Some(i));
        x += 158.0;
    }
    // the impianti of the look picked
    y += 62.0;
    text(p, x0 + 24.0, y + 10.0, "Impianto", 16.0, hex(TEXT, 1.0));
    let lays = d.layouts();
    if d.look.is_none() {
        text(p, x0 + 150.0, y + 10.0, "scegli prima un aspetto (a caso: anche l'impianto lo sceglie il seme)", 13.0, hex(DIM, 1.0));
    } else if lays.is_empty() {
        text(p, x0 + 150.0, y + 10.0, "questo aspetto non ha impianti: la tappa a lotti della campagna", 13.0, hex(DIM, 1.0));
    } else {
        let mut x = x0 + 150.0;
        button(p, hits, x, y, 120.0, 38.0, "a caso", 14.0, TitleAct::DevLayout(None), d.layout.is_none());
        x += 128.0;
        for (k, l) in lays.iter().enumerate() {
            let label = if l.new { format!("{}  NUOVO", l.name) } else { l.name.to_string() };
            button(p, hits, x, y, 190.0, 38.0, &label, 13.0, TitleAct::DevLayout(Some(k)), d.layout == Some(k));
            x += 198.0;
        }
    }
    // the Horde's structures the stage may have (design/ia-generale.md §4)
    y += 62.0;
    text(p, x0 + 24.0, y + 10.0, "Orda", 16.0, hex(TEXT, 1.0));
    button(p, hits, x0 + 150.0, y, 120.0, 38.0, "solo campi", 14.0, TitleAct::DevBase(false), !d.base);
    button(p, hits, x0 + 278.0, y, 230.0, 38.0, "Base e prigione  NUOVO", 13.0, TitleAct::DevBase(true), d.base);
    // the Horde's radio relay (§3.1, step G6c), with or without the base
    button(p, hits, x0 + 516.0, y, 190.0, 38.0, "Ponte radio  NUOVO", 13.0, TitleAct::DevRelay(!d.relay), d.relay);
    // the building site of the Horde's outpost (§3.1, step G6c), on a stage with no base
    button(p, hits, x0 + 714.0, y, 170.0, 38.0, "Cantiere  NUOVO", 13.0, TitleAct::DevSite(!d.site), d.site);
    text(p, x0 + 278.0, y + 42.0, "(dove la tappa ha un avamposto dei predoni)", 12.0, hex(DIM, 1.0));
    // the seed
    y += 62.0;
    text(p, x0 + 24.0, y + 10.0, "Seme", 16.0, hex(TEXT, 1.0));
    let mut x = x0 + 150.0;
    for (label, by) in [("-10", -10), ("-1", -1)] {
        button(p, hits, x, y, 56.0, 38.0, label, 15.0, TitleAct::DevSeed(by), false);
        x += 62.0;
    }
    text_c(p, x + 45.0, y + 8.0, &d.seed.to_string(), 20.0, hex(GOLD, 1.0));
    x += 96.0;
    for (label, by) in [("+1", 1), ("+10", 10)] {
        button(p, hits, x, y, 56.0, 38.0, label, 15.0, TitleAct::DevSeed(by), false);
        x += 62.0;
    }
    button(p, hits, x + 8.0, y, 120.0, 38.0, "a caso", 14.0, TitleAct::DevSeedRandom, false);
    text(p, x + 140.0, y + 10.0, "(frecce: seme +1 / -1)", 12.0, hex(DIM, 1.0));
    // the hull (picked on the title)
    y += 62.0;
    text(p, x0 + 24.0, y + 4.0, "Mezzo", 16.0, hex(TEXT, 1.0));
    let hull = t.cards.iter().find(|c| c.def.id == t.pick).map_or(t.pick.clone(), |c| c.def.name.clone());
    text(p, x0 + 150.0, y + 4.0, &format!("{hull}  (si cambia nel menu principale)"), 14.0, hex(TEXT, 1.0));
    // the command line it stands for
    y += 44.0;
    text(p, x0 + 24.0, y, "Da riga di comando:", 13.0, hex(DIM, 1.0));
    text_w(p, x0 + 24.0, y + 22.0, pw - 48.0, &format!("cargo run --release -- {}", d.args(&t.pick).join(" ")), 14.0, hex("#cfe6a8", 1.0));
    // start, back
    y += 70.0;
    button(p, hits, x0 + 230.0, y, 560.0, 50.0, "Avvia la mappa  (Invio)", 22.0, TitleAct::DevLaunch, true);
    button(p, hits, x0 + 24.0, y + 6.0, 180.0, 38.0, "Indietro  (Esc)", 15.0, TitleAct::DevBack, false);
    if !t.msg.is_empty() {
        text_c(p, cx, y + 64.0, &t.msg, 13.0, hex(GOLD, 1.0));
    }
}

/// The hull cards in a row, and a card's height.
const PICK_COLS: usize = 3;
/// See [`PICK_COLS`].
const CARD_H: f32 = 98.0;

/// The top of the run's buttons at the least, under both columns of panels (the left 220 + 300, the right 220 + the
/// picker's 250 + 8 + the achievements' 114).
const BAR_TOP: f32 = 600.0;
/// The width of the three buttons top left: on the 1280 x 720 window they end before the title's R (x ~ 308).
const LEFT_W: f32 = 236.0;
/// An achievement's line fits its 260 px at 10 px up to this many characters; a longer one is drawn at 9 px.
const ACH_CHARS: usize = 43;

/// An achievement's description, with the hull it unlocks after « > » while some hull is still locked.
fn achievement_line(desc: &str, unlock: Option<&str>) -> String {
    match unlock {
        Some(u) => format!("{desc} > {u}"),
        None => desc.to_string(),
    }
}

/// The size of an achievement's line: smaller when it would wrap onto the row below.
fn line_size(s: &str) -> f32 {
    if s.chars().count() > ACH_CHARS { 9.0 } else { 10.0 }
}

/// The title's foot: the run's goal, and that new hulls come with the achievements only while some hull is locked.
fn foot_line(all_open: bool) -> &'static str {
    if all_open { "Fuggi per 8 settori fino all'esercito e resisti all'ultimo assalto dell'Orda." } else { "Fuggi per 8 settori fino all'esercito e resisti all'ultimo assalto dell'Orda. Nuovi mezzi solo con gli achievement." }
}

/// Card `i`'s top left in the picker at (px, py): rows of [`PICK_COLS`].
fn card_at(px: f32, py: f32, i: usize) -> (f32, f32) {
    (px + 14.0 + (i % PICK_COLS) as f32 * 144.0, py + 34.0 + (i / PICK_COLS) as f32 * (CARD_H + 6.0))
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
        Title { cards, pick: "apc".into(), meta: Meta::default(), meta_path: std::path::PathBuf::new(), saved: None, after: ScreenMode::Shut, old: false, msg: String::new(), dirty: false, hits: Vec::new(), dev: None }
    }

    #[test]
    fn the_arrows_pick_only_the_open_hulls_in_turn() {
        let mut t = title();
        assert_eq!(t.cards.iter().map(|c| c.def.id.as_str()).collect::<Vec<_>>(), ["apc", "light", "mbt", "mech", "hovertank", "carro_modulare"]);
        t.step(1);
        assert_eq!(t.pick, "apc", "the APC alone is open");
        t.step_row(1);
        assert_eq!(t.pick, "apc", "the locked mech under it is not picked");
        t.meta.unlocked.push("mbt".into());
        t.step(1);
        assert_eq!(t.pick, "mbt", "the locked light hull is skipped");
        t.step(1);
        assert_eq!(t.pick, "apc");
        t.step(-1);
        assert_eq!(t.pick, "mbt");
    }

    /// Every hull open at a campaign's start (`campaign.all_hulls_open`, the director, 2026-12-23): the arrows go
    /// through all six, left and right along a row and on to the next, up and down between the two rows.
    #[test]
    fn with_every_hull_open_the_arrows_reach_all_six_and_the_rows() {
        let mut t = title();
        t.meta.open_all(&crate::systems::hull::HULL_IDS);
        let mut seen = vec![t.pick.clone()];
        for _ in 0..5 {
            t.step(1);
            seen.push(t.pick.clone());
        }
        assert_eq!(seen, ["apc", "light", "mbt", "mech", "hovertank", "carro_modulare"]);
        t.step(1);
        assert_eq!(t.pick, "apc", "round again");
        t.pick = "light".into();
        t.step_row(1);
        assert_eq!(t.pick, "hovertank", "down a row");
        t.step_row(1);
        assert_eq!(t.pick, "hovertank", "no third row");
        t.step_row(-1);
        assert_eq!(t.pick, "light", "up again");
        // the cards in two rows of three, apart, inside the picker's 450 px
        let at: Vec<(f32, f32)> = (0..6).map(|i| card_at(0.0, 0.0, i)).collect();
        assert_eq!(at[3].0, at[0].0, "the fourth card under the first");
        assert!(at[3].1 >= at[0].1 + CARD_H, "rows do not overlap");
        assert!(at[2].0 + 138.0 <= 450.0, "the third card inside the panel");
    }

    /// The maps' menu (the director, 2026-12-13): its looks are config/modules.toml's, its impianti the look's
    /// grammar's from the one list `--layout` reads, so every look and impianto can be picked; what is picked becomes
    /// the arguments `--moduli` takes; nothing picked leaves the look and the impianto to the seed.
    #[test]
    fn the_maps_menu_offers_every_look_and_impianto_and_starts_what_is_picked() {
        // Arrange
        let c: crate::world::modular::ModCfg = toml::from_str(&std::fs::read_to_string("config/modules.toml").unwrap()).unwrap();
        let mut d = DevMaps::new(Ok(c.clone()));
        // Act, Assert: nothing picked
        assert_eq!(d.args("apc"), ["--moduli", "--seed", "1", "--hull", "apc"]);
        // every impianto under its look
        let mut offered = Vec::new();
        for (i, _) in c.looks.iter().enumerate() {
            d.look = Some(i);
            offered.extend(d.layouts().iter().map(|l| l.id));
        }
        let mut all: Vec<&str> = crate::world::modular::LAYOUTS.iter().map(|l| l.id).collect();
        offered.sort_unstable();
        all.sort_unstable();
        assert_eq!(offered, all, "ogni impianto sotto il suo aspetto");
        // a look, an impianto and a seed picked
        let desert = c.looks.iter().position(|l| l.id == "deserto").expect("the desert's look");
        d.look = Some(desert);
        d.layout = d.layouts().iter().position(|l| l.id == "uadi");
        d.seed = 4;
        assert_eq!(d.args("mbt"), ["--moduli", "--biome", "deserto", "--layout", "uadi", "--seed", "4", "--hull", "mbt"]);
        // the Horde's base and its cage asked for
        d.base = true;
        assert_eq!(d.args("mbt"), ["--moduli", "--biome", "deserto", "--layout", "uadi", "--base", "--seed", "4", "--hull", "mbt"]);
        // and its radio relay
        d.relay = true;
        assert_eq!(d.args("mbt"), ["--moduli", "--biome", "deserto", "--layout", "uadi", "--base", "--relay", "--seed", "4", "--hull", "mbt"]);
        // and the building site
        d.site = true;
        assert_eq!(d.args("mbt"), ["--moduli", "--biome", "deserto", "--layout", "uadi", "--base", "--relay", "--cantiere", "--seed", "4", "--hull", "mbt"]);
        // and every impianto is one `--layout` takes
        for l in crate::world::modular::LAYOUTS {
            let mut cc = c.clone();
            assert!(crate::world::modular::force_layout(&mut cc, l.id).is_ok(), "--layout {}", l.id);
        }
    }

    /// With every hull open no achievement line names a hull and the foot does not promise new hulls; while one is
    /// locked both say it, and the longest achievement line with its hull fits one row (it once ran onto the next).
    #[test]
    fn with_every_hull_open_the_title_does_not_promise_hulls_from_achievements() {
        let t = title();
        assert_eq!(achievement_line("Distruggi 6 tecniche in un solo run.", None), "Distruggi 6 tecniche in un solo run.");
        assert!(!foot_line(true).contains("achievement"));
        assert!(foot_line(false).contains("Nuovi mezzi solo con gli achievement"));
        for a in ACHIEVEMENTS {
            let unlock = t.cards.iter().find(|c| c.def.id == a.unlock).map_or(a.unlock, |c| c.def.short.as_str());
            let full = achievement_line(a.desc, Some(unlock));
            assert!(full.ends_with(&format!(" > {unlock}")));
            assert_eq!(line_size(a.desc), 10.0, "{}: alone at the full size", a.desc);
            // 9 px is ~5.4 px a character: 48 of them in the 260 px
            assert!(line_size(&full) == 10.0 || full.chars().count() <= 48, "{full}: wraps even at 9 px");
        }
        assert_eq!(line_size(&achievement_line("Distruggi 6 tecniche in un solo run.", Some("Leggero"))), 9.0);
        assert!(16.0 + LEFT_W < 308.0, "the buttons top left end before the title's R on 1280 x 720");
    }
}
