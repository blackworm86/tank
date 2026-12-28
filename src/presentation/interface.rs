//! The interface (porting phases 4 and 5): the HUD in the mission, the minimap and the fog, the tank screen and the
//! workshop, drawn on the [`paint`](super::paint) layer like the JS canvas.
//!
//! The JS at commit 35266ce: js/hud.js, js/systems/fog.js, js/systems/tankscreen.js, js/systems/workshop.js,
//! index.html (the scenes, the draw loop and the i196 error line). One plugin holds the screens, the resources the HUD
//! reads (the radio log, the floating texts, the last error) and the link from the loadout to the tank's numbers.

use bevy::prelude::*;

use super::paint::{self, Paint};
use crate::{
    config::GameConfig,
    content::data::Content,
    core::{GameState, RunMode},
    systems::{
        combat::Battle,
        fog::{Eye, Fog, FogCfg},
        gunnery::Gun,
        infantry::{Infantry, Side},
        loadout::{self, Base, Catalog, Loadout, Scrap},
        mission::{Mission, Outcome},
        tank::Tank,
    },
    world::VoxelMap,
};

/// The screen on show (index.html `scene`): the field, the tank screen (K), the workshop, the sector map (G).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    /// The field: the HUD.
    #[default]
    Play,
    /// The tank screen in the field: it only shows; the game waits.
    Tank,
    /// The workshop between missions: buys and mounts; the game waits.
    Workshop,
    /// The sector from above (iteration 161); the game waits.
    SectorMap,
    /// P or Esc (index.html scene `pause`): the game stops, P or Esc goes on, Q goes out to the title.
    Pause,
}

/// What the screens remember between frames (the JS's `state.shopTab`, `state.tsPick`, `state.shopMsg`,
/// `state.confirm`, `state.help`, `state.dev`).
#[derive(Resource, Clone, Debug, Default)]
pub struct UiState {
    /// The workshop opened at the sector's exit (js `state.leaving`): Enter or Esc leaves for the campaign's map,
    /// Backspace stays in the sector.
    pub leaving: bool,
    /// The workshop's tab (0: Mezzo, 1: Caserma, 2: Riparazioni).
    pub tab: usize,
    /// The tank screen's choice open in the workshop: the main weapon or the systems' store.
    pub pick: Option<Pick>,
    /// The workshop's last line.
    pub msg: String,
    /// The sandbox (the test map's workshop): everything free, levels go down too (iteration 73).
    pub sandbox: bool,
    /// F1: the keys' panel.
    pub help: bool,
    /// F2: the development overlay.
    pub dev: bool,
    /// Time was running when a screen opened: it runs again when the screen closes.
    pub paused_by_us: bool,
    /// The detail card's hover target, the frame before (js/systems/tankscreen.js `TSZ.last`).
    pub hot: Option<String>,
    /// The panel's K button was clicked: the tank's screen opens as with K.
    pub want_tank: bool,
    /// The options button was clicked: the pause opens as with Esc.
    pub want_pause: bool,
    /// The cones' button was clicked: the raiders' cones go on or off as with L (design/percezione-informazione.md
    /// §7, P5).
    pub want_cones: bool,
    /// The radio's panel is open: the last lines that fit, not only the last (design/interfaccia-v01.md).
    pub radio_open: bool,
    /// The minimap's tab was clicked: the big map opens as with M.
    pub want_map: bool,
    /// The view's buttons were clicked: quarters to turn it, clockwise positive (as E; interface v03).
    pub turn: i32,
    /// The tactical pause's button was clicked: the pause goes on or off as with Space (interface v03).
    pub want_tactical: bool,
    /// The settings' sound line was clicked: the sound goes off or on (interface v03: M is the big map).
    pub want_mute: bool,
}

/// The raiders our eyes see this frame, by squad and man (our men always true; all true with the fog off): what
/// [`seen_men`] found for [`hide_unseen_raiders`], kept for the views that draw only what is seen (P5).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct SeenMen(pub Vec<Vec<bool>>);

impl SeenMen {
    /// Whether man `i` of squad `s` is seen (false for one not yet looked at).
    pub fn sees(&self, s: usize, i: usize) -> bool {
        self.0.get(s).and_then(|q| q.get(i)).copied().unwrap_or(false)
    }
}

/// Leaving the sector in a campaign goes through the field workshop first (js/campaign.js `leaveSector`): `gate` is up
/// while a campaign's mission is played, and then Enter at the exit (tank_view.rs `read_controls`) or a mission done
/// (campaign/sector.rs) only asks; [`screen_keys`] opens the workshop on the ask.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct LeaveAsk {
    /// A campaign's mission is played: leaving asks for the workshop.
    pub gate: bool,
    /// Asked this frame: at the exit (`exit`) or from anywhere, the mission done.
    pub asked: bool,
    /// The ask came at the exit (Enter there): the workshop opens only if the tank is still in its reach.
    pub exit: bool,
}

/// The tank screen's choice (js/systems/tankscreen.js `state.tsPick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The main weapons.
    Weapon,
    /// The store and this garage's stock.
    System,
    /// The main weapons for one weapon box of a hull carrying more than one (design/ratti-nuove-unita.md §1.1, §1.3):
    /// 0 the weapon in use (the mech's left arm, the modular tank's in the robot arm's hold), 1 on the others
    /// ([`crate::systems::loadout::Loadout::extra`]).
    Slot(usize),
}

/// One line of the radio log (js/systems/combat.js `say`): who, what, when (real seconds), its colour.
#[derive(Clone, Debug, PartialEq)]
pub struct RadioMsg {
    /// Who speaks.
    pub who: String,
    /// What.
    pub text: String,
    /// When, real seconds.
    pub t: f32,
    /// The speaker's colour.
    pub col: Color,
    /// The line as said, and how many times in a row (the director's test 2026-12-10: "Coassiale surriscaldata!" five
    /// times one under the other): `text` shows it with "×n".
    pub said: String,
    /// See `said`.
    pub n: u32,
}

/// Seconds within which the same line said again by the same speaker joins the last one ("×2") instead of a new line.
pub const RADIO_SAME_S: f32 = 30.0;

/// The radio log: the last lines (at most 7, js `say`).
#[derive(Resource, Clone, Debug, Default)]
pub struct RadioLog(pub Vec<RadioMsg>);

impl RadioLog {
    /// Adds a line (js `say`); the same line from the same speaker within [`RADIO_SAME_S`] counts on the last one.
    ///
    /// ```
    /// use bevy::color::Color;
    /// use rustline::presentation::interface::RadioLog;
    /// let mut log = RadioLog::default();
    /// for t in 0..3 {
    ///     log.say("Equipaggio", "Coassiale surriscaldata!", Color::WHITE, t as f32 * 5.0);
    /// }
    /// assert_eq!(log.0.len(), 1);
    /// assert_eq!(log.0[0].text, "Coassiale surriscaldata! ×3");
    /// ```
    pub fn say(&mut self, who: &str, text: &str, col: Color, t: f32) {
        if let Some(last) = self.0.last_mut()
            && last.who == who
            && last.said == text
            && t - last.t <= RADIO_SAME_S
        {
            last.n += 1;
            last.text = format!("{text} ×{}", last.n);
            last.t = t;
            return;
        }
        self.0.push(RadioMsg { who: who.into(), text: text.into(), t, col, said: text.into(), n: 1 });
        if self.0.len() > 7 {
            self.0.remove(0);
        }
    }
}

/// A text rising over the world (js/systems/combat.js `floatText`): where, what, colour, its age in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Float {
    /// Where, metres.
    pub at: Vec3,
    /// What.
    pub s: String,
    /// Its colour.
    pub col: Color,
    /// Seconds since it appeared (it rises 1.5 m a second and fades in 1.6 s).
    pub t: f32,
}

/// The floating texts.
#[derive(Resource, Clone, Debug, Default)]
pub struct Floats(pub Vec<Float>);

impl Floats {
    /// Adds a text over `at` (js `floatText`).
    pub fn add(&mut self, at: Vec3, s: impl Into<String>, col: Color) {
        self.0.push(Float { at, s: s.into(), col, t: 0.0 });
    }
}

/// The last error of a part of the interface (index.html `reportError`, iteration 196): its text with the file and
/// line, when (real seconds) and how many times in a row. One part failing does not take the others with it.
#[derive(Resource, Clone, Debug, Default)]
pub struct HudError {
    /// The message and where.
    pub s: String,
    /// When, real seconds.
    pub t: f32,
    /// How many times in a row.
    pub n: u32,
}

/// An interface error with the file and line it came from.
#[macro_export]
macro_rules! hud_err {
    ($($arg:tt)*) => { format!("{} ({}:{})", format!($($arg)*), file!(), line!()) };
}

/// Records a part's error (index.html `reportError`): the same error again counts up, a new one replaces it.
pub fn report(In(r): In<Result<(), String>>, real: Res<Time<Real>>, mut err: ResMut<HudError>) {
    if let Err(s) = r {
        if err.s == s {
            err.n += 1;
        } else {
            eprintln!("rustline interfaccia: {s}");
            err.s = s;
            err.n = 1;
        }
        err.t = real.elapsed_secs();
    }
}

/// index.html `drawLastError`: the last error in a red line at the bottom left, for 20 s; a data reload that failed
/// shows there too (ADR-0002 §5).
/// What [`order_radio`] saw last: each squad picked, following the tank, its posture; the orders waiting.
#[derive(Default)]
pub struct RadioSeen {
    squads: Vec<(bool, bool, crate::systems::infantry::Posture)>,
    tasks: usize,
}

/// What of our squads the player commands: picked, following the tank, the posture (index: the squad).
pub fn radio_state(inf: &Infantry, follow: &super::ordermenu::Following) -> Vec<(bool, bool, crate::systems::infantry::Posture)> {
    inf.squads.iter().enumerate().map(|(s, q)| (q.picked && q.side == crate::systems::infantry::Side::Player, follow.on(s), q.posture)).collect()
}

/// Whether the player gave the squads something this frame: a squad newly picked, an order sent, follow or hold, a
/// new posture (js `sfx('radio')` in `selectSquad`, `issueOrder`, `quickFollow`, `quickStop`, `quickPosture`,
/// `unloadSelected`, the order menu). A new sector (another number of squads) is no order.
pub fn radio_heard(was: &[(bool, bool, crate::systems::infantry::Posture)], now: &[(bool, bool, crate::systems::infantry::Posture)], tasks_was: usize, tasks: usize) -> bool {
    if was.len() != now.len() {
        return false;
    }
    tasks > tasks_was || was.iter().zip(now).any(|(a, b)| (b.0 && !a.0) || a.1 != b.1 || a.2 != b.2)
}

/// Each frame: the radio's click when the player commands the squads (see [`radio_heard`]).
pub fn order_radio(
    inf: Option<Res<Infantry>>,
    tasks: Option<Res<crate::systems::orders::SquadTasks>>,
    follow: Option<Res<super::ordermenu::Following>>,
    out: Option<ResMut<Messages<super::sound::Sfx>>>,
    mut seen: Local<RadioSeen>,
) {
    let (Some(inf), Some(follow)) = (inf, follow) else { return };
    let now = radio_state(&inf, &follow);
    let n = tasks.map_or(0, |t| t.0.len());
    if radio_heard(&seen.squads, &now, seen.tasks, n)
        && let Some(mut o) = out
    {
        o.write(super::sound::Sfx::ui(super::sound::SfxKind::Radio));
    }
    *seen = RadioSeen { squads: now, tasks: n };
}

/// Each frame: the coax overheated and locked, a crunch at the tank (js loadout.js:286 `sfx('crunch')`).
pub fn coax_jam_sound(
    battle: Option<Res<crate::systems::combat::Battle>>,
    tanks: Query<&crate::systems::tank::Tank>,
    out: Option<ResMut<Messages<super::sound::Sfx>>>,
    mut was: Local<bool>,
) {
    let jam = battle.is_some_and(|b| b.coax_jam);
    if jam
        && !*was
        && let (Ok(t), Some(mut o)) = (tanks.single(), out)
    {
        o.write(super::sound::Sfx::at(super::sound::SfxKind::Crunch, t.pos));
    }
    *was = jam;
}

pub fn draw_error_line(mut paint: ResMut<Paint>, err: Res<HudError>, real: Res<Time<Real>>, problem: Option<Res<crate::content::DataProblem>>) {
    let mut s = None;
    if !err.s.is_empty() && real.elapsed_secs() - err.t < 20.0 {
        s = Some(format!("Errore: {}{}", err.s, if err.n > 1 { format!(" x{}", err.n) } else { String::new() }));
    }
    if s.is_none() {
        if let Some(p) = problem.as_ref().and_then(|p| p.0.as_ref()) {
            s = Some(format!("Errore: {}", p.lines().next().unwrap_or("")));
        }
    }
    let Some(s) = s else { return };
    let w = Paint::measure(&s, 12.0, true);
    let h = paint.h;
    paint.fill_rect(8.0, h - 30.0, w + 16.0, 22.0, paint::rgba(60, 8, 4, 0.88));
    paint.text_b(s, 16.0, h - 19.0, 12.0, paint::hex("#ffb0a0"), paint::Align::Left);
}

/// The factory vehicle and what was last written on the values file, to tell a data reload from our own write.
#[derive(Resource, Clone, Debug, Default)]
pub struct LoadoutLink {
    /// The factory vehicle.
    pub base: Base,
    /// The numbers last written and the loadout they came from.
    pub applied: Option<(Base, Loadout)>,
    /// The share of the radio's reach the commander's wound left in the numbers last written (js armour.js
    /// `applyTankCmp`: `s.radio *= 0.5 + 0.5 * crewK(commander)`).
    pub radio_k: Option<f32>,
    /// The racks' size under the last weapon that fires Colpi: a weapon without (railgun, laser, arc, flamer, salvo,
    /// missiles) leaves the racks as they were, and the next one with Colpi takes them from this size.
    pub rack_max: Option<u32>,
}

/// The interface's plugin.
///
/// ```no_run
/// let mut app = bevy::prelude::App::new();
/// app.add_plugins(rustline::presentation::interface::InterfacePlugin);
/// ```
pub struct InterfacePlugin;

impl Plugin for InterfacePlugin {
    fn build(&self, app: &mut App) {
        use super::{hud, minimap, squad_view, tankscreen, workshop};
        app.init_resource::<Paint>()
            .init_resource::<paint::PaintPool>()
            .init_resource::<Screen>()
            .init_resource::<UiState>()
            .init_resource::<LeaveAsk>()
            .init_resource::<RadioLog>()
            .init_resource::<Floats>()
            .init_resource::<HudError>()
            .init_resource::<minimap::MinimapImages>()
            .init_resource::<hud::HudWatch>()
            .init_resource::<super::ui_layout::UiLayout>()
            .init_resource::<super::ordermenu::OrderMenu>()
            .init_resource::<super::ordermenu::Following>()
            .init_resource::<hud::CardAsk>()
            .add_systems(Update, super::ui_layout::reload_layout)
            .add_systems(Update, squad_view::card_orders.before(squad_view::squad_input).run_if(resource_exists::<Infantry>))
            .add_systems(Update, (super::ordermenu::follow_tank, super::ordermenu::auto_menu))
            .add_systems(Update, (super::heavy_view::draw_beams, super::heavy_view::draw_landings, super::heavy_view::draw_marks, super::heavy_view::draw_blips, super::heavy_view::auto_heavy, super::heavy_view::auto_damage, super::heavy_view::auto_jobs, super::heavy_view::auto_active))
            .add_systems(Startup, (paint::load_fonts, paint::spawn_paint_root))
            .add_systems(Update, (setup_loadout, apply_loadout).chain())
            .add_systems(Update, (update_fog, hide_unseen_raiders.after(squad_view::draw_soldiers), hide_unseen_vehicles.after(update_fog).after(crate::horde::view::sync).after(super::transport_view::pose_models)).run_if(resource_exists::<Infantry>))
            .init_resource::<SeenVehs>()
            .init_resource::<SeenMen>()
            .init_state::<GameState>()
            .add_systems(PreUpdate, (sync_game_state, minimap::clear_marks))
            .init_resource::<minimap::MiniMarks>()
            .init_resource::<super::portrait::Faces>()
            .add_systems(Update, super::portrait::prepare_faces.before(paint::begin_paint))
            .add_systems(Update, (screen_keys.run_if(crate::core::field_keys).before(squad_view::squad_input), hud::watch_events, super::minimap::auto_bigmap.before(screen_keys)))
            .add_systems(Last, drive_hud_run)
            .add_systems(Update, open_help_first)
            .add_systems(Update, super::reticle::hide_pointer)
            .init_resource::<super::reticle::ScriptCursor>()
            .init_resource::<super::reticle::RetMemory>()
            .add_systems(Update, super::reticle::mark_lock.before(paint::begin_paint))
            .init_resource::<paint::ScriptPointer>()
            .add_systems(Last, super::reticle::drive_sight_run)
            .add_systems(Update, hud::quiet_old_hud.after(squad_view::show_pause_frame))
            .add_systems(Update, workshop::workshop_coin.after(paint::flush_paint))
            .add_systems(Update, (order_radio.after(paint::flush_paint).after(squad_view::squad_input), coax_jam_sound))
            .add_systems(
                Update,
                (
                    paint::begin_paint,
                    hud::draw_world_marks.pipe(report).run_if(crate::core::field_keys),
                    super::aids::draw_site_markers.run_if(crate::core::field_keys),
                    super::aids::draw_order_fans.run_if(crate::core::field_keys),
                    // The sight is a sign on the ground: it goes under the director's panels, never over them.
                    super::reticle::draw_reticle.pipe(report),
                    // the lens over the field's signs, under the panels
                    super::lens::place_lens,
                    hud::draw_panels.pipe(report),
                    minimap::draw_minimap_hud.pipe(report),
                    hud::draw_cards_and_log.pipe(report),
                    super::cards::draw_cards_extra,
                    super::ordermenu::draw_order_menu.pipe(report),
                    minimap::draw_sector_map.pipe(report),
                    tankscreen::draw_tank_screen.pipe(report),
                    workshop::draw_workshop.pipe(report),
                    draw_pause,
                    super::aids::draw_settings,
                    draw_error_line,
                    hud::draw_pointer,
                    paint::flush_paint,
                )
                    .chain(),
            );
    }
}

/// Once the data are in: the catalogue, the loadout (the factory vehicle with the port's gun), the scrap the run
/// starts with (`start_scrap`), and the link to the values file. A data reload reads the catalogue again.
#[allow(clippy::too_many_arguments)]
pub fn setup_loadout(
    mut commands: Commands,
    content: Option<Res<Content>>,
    cat: Option<Res<Catalog>>,
    cfg: Res<GameConfig>,
    mut err: ResMut<HudError>,
    real: Res<Time<Real>>,
    scrap: Option<ResMut<Scrap>>,
    run: Option<Res<crate::campaign::CampaignRun>>,
    pick: Option<Res<crate::systems::hull::HullPick>>,
) {
    let Some(content) = content else { return };
    if cat.is_some() && !content.is_changed() {
        return;
    }
    // the hull of the run: its slots, seats and name; the values file's gun is the factory 75 mm it swaps from
    let hull = pick.map_or_else(|| crate::systems::hull::CONFIG_HULL.to_string(), |p| p.0.clone());
    match Catalog::from_content(&content, &hull, crate::systems::hull::CONFIG_WEAPON) {
        Ok(c) => {
            if cat.is_none() {
                let start = content.rule("economy", "start_scrap").and_then(|v| v.as_integer()).unwrap_or(0) as i32;
                // The campaign's scrap: a campaign fills it from the run; outside one it starts at `start_scrap`.
                match scrap {
                    Some(mut s) if run.is_none() && s.0 == 0 => s.0 = start,
                    Some(_) => {}
                    None => commands.insert_resource(Scrap(start)),
                }
                // the hull's own weapon (run.js: `weapon: HULLS[hull].weapon`, `weaponsOwned: [it]`)
                let weapon = content.entry("hull", &hull).and_then(|e| e.text("weapon")).unwrap_or(&c.base_weapon).to_string();
                commands.insert_resource(Loadout::factory(&c, &weapon));
                commands.insert_resource(LoadoutLink { base: Base::from_config(&cfg), applied: None, radio_k: None, rack_max: None });
            }
            commands.insert_resource(c);
        }
        Err(e) => {
            err.s = crate::hud_err!("{e}");
            err.t = real.elapsed_secs();
            err.n = 1;
        }
    }
}

/// The loadout on the tank (js `state.stats = null`): when the loadout or the values file changed, the numbers go
/// into `[tank]`, `[gun]`, `[combat]` and `[infantry]`; the integrity a level adds comes whole (`raiseStd`); the racks
/// follow the weapon (`equipWeapon`, `unmountSystem`).
#[allow(clippy::too_many_arguments)]
pub fn apply_loadout(
    cat: Option<Res<Catalog>>,
    lo: Option<Res<Loadout>>,
    link: Option<ResMut<LoadoutLink>>,
    mut cfg: ResMut<GameConfig>,
    battle: Option<ResMut<Battle>>,
    own: Option<Res<crate::systems::own_damage::OwnDamage>>,
    mut guns: Query<&mut Gun>,
) {
    let (Some(cat), Some(lo), Some(mut link)) = (cat, lo, link) else { return };
    let now = Base::from_config(cfg.bypass_change_detection());
    // the commander hurt: the radio reaches less far (js armour.js `applyTankCmp`)
    let radio_k = own.as_deref().map_or(1.0, |o| o.radio_k());
    if let Some((applied, prev)) = &link.applied {
        if *applied == now && *prev == *lo && !cat.is_changed() && link.radio_k == Some(radio_k) {
            return;
        }
        if *applied != now {
            // The values file was read again (a data reload): its numbers are the new factory vehicle, the radio
            // without the wound in it.
            let mut b = now;
            b.radio /= link.radio_k.unwrap_or(1.0).max(1e-3);
            link.base = b;
        }
    }
    let mut st = lo.stats(&link.base, &cat);
    st.live.radio *= radio_k;
    link.radio_k = Some(radio_k);
    let (old_hp, old_ammo, old_weapon) = link.applied.as_ref().map_or((link.base.hp, link.base.ammo, cat.base_weapon.clone()), |(b, l)| (b.hp, b.ammo, l.weapon.clone()));
    st.live.write(&mut cfg);
    if let Some(mut b) = battle {
        if st.live.hp > old_hp {
            b.tank_hp += st.live.hp - old_hp;
        }
        b.tank_max = st.live.hp;
        b.tank_hp = b.tank_hp.min(b.tank_max);
        (b.coax_bear, b.coax_cool_k) = (st.mg_heat, st.mg_cool);
        b.radio_level = lo.lvl("radio");
    }
    // the Colpi the weapon loads (production/piano-armi.md F: the grenade launcher's FRAG and INC)
    let ids: Vec<&str> = cfg.shell.iter().map(|d| d.id.as_str()).collect();
    let only: Vec<&str> = cfg.shell.iter().filter(|d| d.only).map(|d| d.id.as_str()).collect();
    let allowed = cat.weapon(&lo.weapon).map(|w| w.rounds.clone()).unwrap_or_default();
    for mut g in &mut guns {
        if st.live.ammo == 0 {
            // no Colpi of its own: the racks wait, untouched, for the next weapon that fires them
        } else if !cat.counted {
            // the director's trial (no round limit): every kind the weapon loads, always there
            g.ammo = crate::content::shells::rack(&cfg.shell, st.live.ammo);
        } else if lo.weapon != old_weapon {
            let from = if old_ammo > 0 { old_ammo } else { link.rack_max.unwrap_or(link.base.ammo) };
            loadout::scale_ammo(&mut g.ammo, from, st.live.ammo);
        } else {
            loadout::trim_ammo(&mut g.ammo, st.live.ammo);
        }
        let g = &mut *g;
        loadout::fit_rounds(&mut g.ammo, &mut g.loaded, &ids, &only, &allowed);
    }
    if st.live.ammo > 0 {
        link.rack_max = Some(st.live.ammo);
    }
    link.applied = Some((st.live, lo.clone()));
}

/// The fog's rules from the data; the crew's sight from the loadout (the thermal sight).
pub fn fog_cfg(content: &Content, cat: Option<&Catalog>, lo: Option<&Loadout>) -> FogCfg {
    let n = |a: &str, k: &str, d: f32| content.rule(a, k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).map_or(d, |v| v as f32);
    let tank_sight = match (cat, lo) {
        (Some(c), Some(l)) => l.stats(&Base::default(), c).sight,
        _ => n("sight", "tank_sight", 50.0),
    };
    FogCfg {
        // `RUSTLINE_FOG=0`: off for the map's pictures from above (the overview of a stage, `--map --moduli`)
        on: n("sight", "fog", 1.0) > 0.5 && std::env::var("RUSTLINE_FOG").map_or(true, |v| v != "0"),
        tank_sight,
        sight: n("sight", "sight_range", 34.0),
        scout_sight: n("jobs", "scout_sight", 54.0),
        sniper_sight: n("soldiers", "sniper_sight", 54.0),
        radio_op_range: n("jobs", "radio_op_range", 18.0),
        eye_h: n("tactics", "eye_h", 1.5),
        tank_eye_h: 2.4,
        every_s: 0.2,
        thermal: lo.is_some_and(|l| l.mod_on("thermal")),
    }
}

/// Our men's cones (design/percezione-informazione.md §2.1), by squad and man: where each points and how wide, radians.
/// On the move he marches (120 degrees along his way); still, his squad having neither fired nor been hit for `fight_s`,
/// he rests (120 degrees turning all round, each man at his own phase); else he fights, 180 degrees the way he faces
/// (his target's). A squad holding a sector (*Presidia*, the sniper's watch) looks along it, as wide as it, at most 180
/// degrees. With no fight going on (`battle` none) they look all round.
pub fn our_cones(cfg: &GameConfig, inf: &Infantry, battle: Option<&crate::systems::combat::Battle>) -> Vec<Vec<(f32, f32)>> {
    use crate::systems::ai::{Look, fov, gaze};
    let tau = std::f32::consts::TAU;
    inf.squads
        .iter()
        .enumerate()
        .map(|(s, q)| {
            let n = q.soldiers.len().max(1);
            q.soldiers
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    let Some(b) = battle.filter(|_| q.side == Side::Player) else { return (0.0, tau) };
                    if !m.moving()
                        && let Some(sec) = q.sector.as_ref()
                    {
                        return (sec.face, sec.arc.min(std::f32::consts::PI));
                    }
                    let look = if m.moving() {
                        Look::March
                    } else if b.fighting(s, cfg.ai.perception.fight_s) {
                        Look::Fight
                    } else {
                        Look::Rest
                    };
                    (gaze(&cfg.ai, look, m.heading, None, b.t, i as f32 / n as f32), fov(&cfg.ai, look))
                })
                .collect()
        })
        .collect()
}

/// The eyes: the tank's, and those of our men the tank hears (`heardAt`: scouts and snipers always, the others inside
/// the radio ring), each as far as it sees (`sightOf`), our men each in his cone of `cones` ([`our_cones`]), the tank
/// all round; each sees a raider hidden in a veil only within its `hide_k` of its reach (design/percezione-
/// informazione.md §2.3: a scout's `hide_see_scout_k`, everyone else's `hide_see_k`; the tank's crew with the thermal
/// sight, `fc.thermal`, as far as it sees, P8). Each of our men's eyes knows whose it is (`Eye::by`). The Horde's
/// prisoners held in its cage are ours but see nothing for us till they are free; a local faction's men never do
/// ([`crate::systems::infantry::Squad::our_eyes`]).
pub fn fog_eyes(cfg: &GameConfig, fc: &FogCfg, inf: &Infantry, tank: Option<&Tank>, cones: &[Vec<(f32, f32)>]) -> Vec<Eye> {
    let p = &cfg.ai.perception;
    let mut eyes = Vec::new();
    if let Some(t) = tank {
        let hide_k = if fc.thermal { 1.0 } else { p.hide_see_k };
        eyes.push(Eye { hide_k, ..Eye::all_round(t.pos, t.y + fc.tank_eye_h, fc.tank_sight) });
    }
    // the radio operators linked to the tank stretch its ring (js `relays`, `heardAt`)
    let links = tank.map(|t| crate::systems::jobs::relays(&crate::systems::jobs::radio_ops(cfg, inf), t.pos, cfg.infantry.radio_range_m, fc.radio_op_range)).unwrap_or_default();
    for (si, s) in inf.squads.iter().enumerate().filter(|(_, s)| s.our_eyes()) {
        // (not a prisoner of the Horde's still in its cage, `yielded`: he is no lookout of ours, design/ia-generale.md §4)
        for (mi, m) in s.soldiers.iter().enumerate().filter(|(_, m)| m.alive() && !m.inside() && !m.yielded) {
            let Some(role) = cfg.role.get(m.role) else { continue };
            let heard = tank.is_none_or(|t| crate::systems::jobs::heard_at(crate::systems::jobs::hears_far(role), m.pos, t.pos, cfg.infantry.radio_range_m, &links, fc.radio_op_range));
            if heard {
                // a scout's long sight is his binoculars (level 2), his eye for the hidden his thermal sight (level 3):
                // design/soldati.md §5, crate::systems::jobs::Power; a super specialist sees as the trades he joins
                use crate::systems::jobs::Power;
                let r = crate::systems::jobs::reach_of(role, &m.job, fc.sight, fc.scout_sight, fc.sniper_sight);
                let hide_k = match (role.is("scout"), m.job.has(Power::Thermal)) {
                    (true, true) => 1.0,
                    (true, false) => p.hide_see_scout_k,
                    _ => p.hide_see_k,
                };
                let (face, arc) = cones.get(si).and_then(|c| c.get(mi)).copied().unwrap_or((0.0, std::f32::consts::TAU));
                eyes.push(Eye { pos: m.pos, y: m.y + fc.eye_h, r, face, arc, hide_k, by: Some((si, mi)) });
            }
        }
    }
    eyes
}

/// Keeps the fog: made with the map, a look every 0.2 game seconds (js/systems/unitstep.js), the heights read again
/// every second (the ground changes under the shells).
#[allow(clippy::too_many_arguments)]
pub fn update_fog(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    cat: Option<Res<Catalog>>,
    lo: Option<Res<Loadout>>,
    map: Option<Res<VoxelMap>>,
    inf: Res<Infantry>,
    fog: Option<ResMut<Fog>>,
    tanks: Query<&Tank>,
    time: Res<Time>,
    battle: Option<ResMut<crate::systems::combat::Battle>>,
) {
    let (Some(map), Some(content)) = (map, content) else { return };
    // The ground the fog sees over is the raiders' own: the walkable tops of the infantry's grid, and its buildings
    // (problem 8 of production/stato-gioco-2026-12-06.md); the voxel columns before the grid is read.
    let nav = &inf.nav;
    let top = |x: f32, z: f32| nav.cell_at(Vec2::new(x, z)).map_or_else(|| map.height_at(x, z), |c| nav.top_at(c));
    let bld = |x: f32, z: f32| nav.cell_at(Vec2::new(x, z)).map_or(0, |c| nav.bld_at(c));
    let veil = |x: f32, z: f32| nav.cell_at(Vec2::new(x, z)).map_or(0.0, |c| nav.veil_at(c));
    let Some(mut fog) = fog else {
        let mut f = Fog::new(map.side_m());
        f.set_heights(top);
        f.set_blds(bld);
        f.set_veils(veil);
        f.veil_see_m = nav.veil_see_m;
        (f.high_per_m, f.high_max) = (cfg.combat.high_sight_per_m, cfg.combat.high_sight_max);
        f.touch_m = cfg.ai.perception.touch_m;
        commands.insert_resource(f);
        return;
    };
    fog.heights_wait_s -= time.delta_secs();
    if fog.heights_wait_s <= 0.0 {
        fog.heights_wait_s = 1.0;
        fog.set_heights(top);
        fog.set_blds(bld);
        fog.set_veils(veil);
        fog.veil_see_m = nav.veil_see_m;
    }
    fog.wait_s -= time.delta_secs();
    if fog.wait_s > 0.0 && fog.looks > 0 {
        return;
    }
    let fc = fog_cfg(&content, cat.as_deref(), lo.as_deref());
    fog.wait_s = fc.every_s;
    // our men's cones (§2.1): kept on the fog, so whoever asks who is seen until the next look asks the same eyes
    fog.cones = our_cones(&cfg, &inf, battle.as_deref());
    // the raiders hidden in a veil, still and silent (§2.3): kept on the fog too
    let hidden: Vec<Vec<bool>> = inf
        .squads
        .iter()
        .enumerate()
        .map(|(s, q)| {
            (0..q.soldiers.len())
                .map(|i| {
                    let m = &q.soldiers[i];
                    let veiled = nav.cell_at(m.pos).is_some_and(|c| nav.veil_at(c) > 0.0);
                    let ago = battle.as_deref().map_or(f32::INFINITY, |b| b.fired_ago(s, i));
                    // (or in his optical camouflage: the Rats' hostile covert operative)
                    let cloaked = battle.as_deref().is_some_and(|b| b.cloaked.contains_key(&(s, i)));
                    q.side != Side::Player && (cloaked || crate::systems::ai::hidden(&cfg.ai.perception, veiled, m.still_s, ago, cfg.combat.fired_seen_s))
                })
                .collect()
        })
        .collect();
    fog.hidden = hidden;
    let mut eyes = fog_eyes(&cfg, &fc, &inf, tanks.single().ok(), &fog.cones);
    // D4: a sandstorm shortens our eyes as it does the raiders'
    let k = battle.as_deref().map_or(1.0, |b| b.sight_k);
    eyes.iter_mut().for_each(|e| e.r *= k);
    fog.look(&eyes, fc.on);
    // the fight asks the same eyes who is seen (the radio, the arrows: combat::seen_by_player)
    if let Some(mut b) = battle {
        b.eyes = eyes;
    }
}

/// The raiders and the local factions' men an eye of ours sees now, by squad and man (our men always true). With the
/// fog off, all true.
#[allow(clippy::too_many_arguments)]
pub fn seen_men(cfg: &GameConfig, content: Option<&Content>, cat: Option<&Catalog>, lo: Option<&Loadout>, inf: &Infantry, fog: Option<&Fog>, tank: Option<&Tank>, out: &mut Vec<Vec<bool>>) {
    let fc = content.map(|c| fog_cfg(c, cat, lo));
    let on = fc.is_some_and(|f| f.on) && fog.is_some();
    let eyes = match (fc, on) {
        (Some(fc), true) => fog_eyes(cfg, &fc, inf, tank, fog.map_or(&[][..], |f| &f.cones)),
        _ => Vec::new(),
    };
    out.resize(inf.squads.len(), Vec::new());
    for (si, s) in inf.squads.iter().enumerate() {
        out[si].clear();
        for (mi, m) in s.soldiers.iter().enumerate() {
            // a raider hidden in a veil, still and silent, only close (design/percezione-informazione.md §2.3)
            let hid = fog.and_then(|f| f.hidden.get(si)).and_then(|h| h.get(mi)).copied().unwrap_or(false);
            out[si].push(!on || s.our_eyes() || fog.is_some_and(|f| f.sees(&eyes, m.pos, m.y + crate::systems::combat::MAN_HEAD_M, hid)));
        }
    }
}

/// js `hiddenFoe`: the raiders no eye sees are not drawn (their models hidden after the squad view placed them).
#[allow(clippy::too_many_arguments)]
pub fn hide_unseen_raiders(
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    cat: Option<Res<Catalog>>,
    lo: Option<Res<Loadout>>,
    inf: Res<Infantry>,
    fog: Option<Res<Fog>>,
    tanks: Query<&Tank>,
    mut models: Query<(&super::squad_view::SoldierModel, &mut Visibility)>,
    mut seen: ResMut<SeenMen>,
) {
    seen_men(&cfg, content.as_deref(), cat.as_deref(), lo.as_deref(), &inf, fog.as_deref(), tanks.single().ok(), &mut seen.0);
    for (key, mut v) in &mut models {
        let shown = seen.0.get(key.0).and_then(|s| s.get(key.1)).copied().unwrap_or(true);
        if !shown && *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
}

/// The Horde's vehicles an eye of ours sees now, by id (C2: the fog hides them as it hides the raiders afoot). With
/// the fog off, all of them; a wreck is "seen" where its cell was ever explored, so the remembered zones keep it. The
/// local factions' vehicles, among our transports, the same (the Merchants' road-train, design/fazioni.md §4.4 rule 5).
#[derive(Resource, Clone, Debug, Default)]
pub struct SeenVehs {
    /// Whether the fog is on at all.
    pub fog: bool,
    /// The ids seen.
    pub ids: std::collections::HashSet<u32>,
    /// The ids of the factions' transports seen.
    pub theirs: std::collections::HashSet<u32>,
}

impl SeenVehs {
    /// Whether vehicle `id` is shown: always with the fog off.
    pub fn shows(&self, id: u32) -> bool {
        !self.fog || self.ids.contains(&id)
    }

    /// Whether transport `t` is shown: ours always, a faction's only while seen.
    pub fn shows_transport(&self, t: &crate::systems::transport::Transport) -> bool {
        !self.fog || t.faction.is_none() || self.theirs.contains(&t.d.id)
    }
}

/// Each frame after the vehicles are placed: which the fog lets us see ([`SeenVehs`]), and the others' models hidden
/// (their see-through twins are their children and go with them).
#[allow(clippy::too_many_arguments)]
pub fn hide_unseen_vehicles(
    cfg: Res<GameConfig>,
    (content, cat, lo): (Option<Res<Content>>, Option<Res<Catalog>>, Option<Res<Loadout>>),
    inf: Res<Infantry>,
    fog: Option<Res<Fog>>,
    (fleet, transports): (Option<Res<crate::horde::Fleet>>, Option<Res<crate::systems::transport::Transports>>),
    tanks: Query<&Tank>,
    mut seen: ResMut<SeenVehs>,
    mut boxes: Query<(&crate::horde::view::VehBox, &mut Visibility)>,
    mut models: Query<(&super::transport_view::TransportModel, &mut Visibility), Without<crate::horde::view::VehBox>>,
) {
    let fc = content.as_deref().map(|c| fog_cfg(c, cat.as_deref(), lo.as_deref()));
    let on = fc.is_some_and(|f| f.on) && fog.is_some();
    seen.fog = on;
    seen.ids.clear();
    seen.theirs.clear();
    if !on {
        return;
    }
    let (Some(fc), Some(fog)) = (fc, fog.as_deref()) else { return };
    let eyes = fog_eyes(&cfg, &fc, &inf, tanks.single().ok(), &fog.cones);
    let shown = |alive: bool, at: Vec2, y: f32| if alive { fog.sees(&eyes, at, y + 2.0, false) } else { fog.explored(at) };
    for v in fleet.iter().flat_map(|f| &f.vehs).filter(|v| shown(v.hit.alive(), v.d.pos, v.y)) {
        seen.ids.insert(v.d.id);
    }
    for t in transports.iter().flat_map(|t| &t.list).filter(|t| t.faction.is_some() && shown(t.hit.alive(), t.d.pos, t.y)) {
        seen.theirs.insert(t.d.id);
    }
    for (m, mut vis) in &mut models {
        if *vis != Visibility::Hidden && transports.as_ref().and_then(|t| t.by_id(m.id)).is_some_and(|t| !seen.shows_transport(t)) {
            *vis = Visibility::Hidden;
        }
    }
    for (b, mut vis) in &mut boxes {
        if !seen.ids.contains(&b.0) && *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }
}

/// The screens' keys (index.html scenes; interface v03, design/interfaccia-v01.md section 6): K the tank screen (the
/// free workshop in the sandbox), M the sector map, Esc the settings and back, 1-3 the workshop's tabs, F9 the
/// development overlay. A screen stops the game's time and gives it
/// back on closing.
#[allow(clippy::too_many_arguments)]
pub fn screen_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<RunMode>,
    mut screen: ResMut<Screen>,
    mut ui: ResMut<UiState>,
    mut vt: ResMut<Time<Virtual>>,
    mut mission: Option<ResMut<Mission>>,
    mut overlay: Query<(&mut Node, &mut Visibility), With<super::OverlayText>>,
    mut campaign: Option<ResMut<crate::campaign::CampaignRun>>,
    (inf, view): (Option<Res<crate::systems::infantry::Infantry>>, Option<Res<super::squad_view::CommandView>>),
    (menu, enc): (Option<Res<super::ordermenu::OrderMenu>>, Option<Res<crate::campaign::encounters::Encounters>>),
    (mut ask, tanks): (ResMut<LeaveAsk>, Query<&Tank>),
) {
    use crate::campaign::ScreenMode;
    // Esc is the pause's only when nothing else on the field takes it (index.html: not with the order menu open): the
    // order menu, a special armed, the window of the people met
    let esc_free = menu.as_ref().is_none_or(|m| m.open.is_none()) && view.as_ref().is_none_or(|v| v.armed.is_none()) && enc.as_ref().is_none_or(|e| e.open.is_none());
    let _ = &inf;
    // The development overlay sits on the right under the minimap, clear of the squads' cards; F9 shows or hides it
    // in play (F1-F4 are the squads').
    if keys.just_pressed(KeyCode::F9) {
        ui.dev = !ui.dev;
    }
    for (mut n, mut v) in &mut overlay {
        if n.left != Val::Auto {
            n.left = Val::Auto;
            n.right = Val::Px(12.0);
            n.top = Val::Px(360.0);
        }
        let want = if ui.dev || !matches!(*mode, RunMode::Play | RunMode::Hud { .. } | RunMode::Aids { .. } | RunMode::Sight { .. }) { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if !matches!(*mode, RunMode::Play) {
        return;
    }
    let ended = mission.as_ref().is_some_and(|m| m.outcome != Outcome::Playing);
    let won = mission.as_ref().is_some_and(|m| m.outcome == Outcome::Won);
    // Leaving the sector (js `leaveSector`): the field workshop first, on what the run carries out.
    let asked = std::mem::take(&mut ask.asked);
    let at_exit = matches!((mission.as_deref(), tanks.single()), (Some(m), Ok(t)) if m.at_exit(t.pos));
    ask.gate = campaign.as_deref().is_some_and(|r| r.screen == ScreenMode::Shut && r.auto.is_none()) && !ended;
    if asked && *screen == Screen::Play && !ended && (!ask.exit || at_exit) {
        open(Screen::Workshop, &mut screen, &mut ui, &mut vt);
        ui.leaving = true;
        ui.tab = 0;
        return;
    }
    // The region opened from a sector (index.html `bigmap`, iteration 161): M or Esc back to play.
    if let Some(run) = campaign.as_deref_mut()
        && run.screen == ScreenMode::View
    {
        if keys.any_just_pressed([KeyCode::KeyM, KeyCode::Escape]) {
            run.screen = ScreenMode::Shut;
            run.dirty = true;
            close(&mut screen, &mut ui, &mut vt, ended);
        } else if !vt.is_paused() {
            vt.pause();
        }
        return;
    }
    // M cycles the big maps: the sector, then in a campaign the region, then play.
    let region = campaign.as_deref().is_some_and(|r| r.screen == ScreenMode::Shut && !r.camp().nodes.is_empty());
    match *screen {
        Screen::Play if !ended || won => {
            if (keys.just_pressed(KeyCode::KeyK) || std::mem::take(&mut ui.want_tank)) && !ended {
                // the sandbox (src/systems/sandbox.rs): K opens the free workshop, where weapons and levels change
                if ui.sandbox {
                    open(Screen::Workshop, &mut screen, &mut ui, &mut vt);
                    ui.tab = 0;
                } else {
                    open(Screen::Tank, &mut screen, &mut ui, &mut vt);
                }
            } else if (keys.just_pressed(KeyCode::KeyM) || std::mem::take(&mut ui.want_map)) && !ended && campaign.as_deref().is_none_or(|r| r.screen == ScreenMode::Shut) {
                open(Screen::SectorMap, &mut screen, &mut ui, &mut vt);
            } else if !ended && (keys.just_pressed(KeyCode::KeyP) || (keys.just_pressed(KeyCode::Escape) && esc_free) || std::mem::take(&mut ui.want_pause)) {
                open(Screen::Pause, &mut screen, &mut ui, &mut vt);
            }
        }
        Screen::Play => {}
        Screen::Pause => {
            if keys.any_just_pressed([KeyCode::KeyP, KeyCode::Escape]) {
                close(&mut screen, &mut ui, &mut vt, ended);
            } else if !vt.is_paused() {
                vt.pause();
            }
        }
        Screen::Tank | Screen::SectorMap => {
            let again = match *screen {
                Screen::Tank => KeyCode::KeyK,
                _ => KeyCode::KeyM,
            };
            if *screen == Screen::SectorMap && keys.just_pressed(KeyCode::KeyM) && region {
                // The time stays stopped: the region's screen gives it back when it shuts.
                if let Some(run) = campaign.as_deref_mut() {
                    run.screen = ScreenMode::View;
                    run.dirty = true;
                }
                *screen = Screen::Play;
            } else if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(again) || (*screen == Screen::SectorMap && std::mem::take(&mut ui.want_map)) {
                close(&mut screen, &mut ui, &mut vt, ended);
            } else if !vt.is_paused() {
                vt.pause();
            }
        }
        Screen::Workshop => {
            if ui.leaving && keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Escape]) {
                // off to the campaign's map: the mission won, what the run carries is taken as the workshop left it
                ui.leaving = false;
                close(&mut screen, &mut ui, &mut vt, ended);
                if let Some(m) = mission.as_deref_mut() {
                    m.outcome = Outcome::Won;
                }
            } else if ui.leaving && keys.just_pressed(KeyCode::Backspace) {
                ui.leaving = false;
                close(&mut screen, &mut ui, &mut vt, ended);
            } else if !ui.leaving && (keys.just_pressed(KeyCode::Escape) || (ui.sandbox && keys.just_pressed(KeyCode::KeyK))) {
                close(&mut screen, &mut ui, &mut vt, ended);
            } else {
                for (i, k) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3].into_iter().enumerate() {
                    if keys.just_pressed(k) {
                        ui.tab = i;
                        ui.msg.clear();
                    }
                }
                if !vt.is_paused() {
                    vt.pause();
                }
            }
        }
    }
}

/// The game's state from the screens on show: the campaign's title and map first, then the screens over the field
/// (the workshop; the tank screen and the maps, where the game waits), else the field.
///
/// ```
/// use rustline::campaign::ScreenMode;
/// use rustline::core::GameState;
/// use rustline::presentation::interface::{Screen, game_state_of};
/// assert_eq!(game_state_of(Some(ScreenMode::Title), Screen::Play), GameState::Title);
/// assert_eq!(game_state_of(Some(ScreenMode::Travel), Screen::Play), GameState::Travel);
/// assert_eq!(game_state_of(Some(ScreenMode::View), Screen::Play), GameState::Pause);
/// assert_eq!(game_state_of(None, Screen::Workshop), GameState::Workshop);
/// assert_eq!(game_state_of(Some(ScreenMode::Shut), Screen::Tank), GameState::Pause);
/// assert_eq!(game_state_of(None, Screen::Play), GameState::Play);
/// ```
pub fn game_state_of(campaign: Option<crate::campaign::ScreenMode>, screen: Screen) -> GameState {
    use crate::campaign::ScreenMode as M;
    match (campaign, screen) {
        (Some(M::Title), _) => GameState::Title,
        (Some(M::Travel), _) => GameState::Travel,
        (Some(M::View), _) | (_, Screen::Tank | Screen::SectorMap | Screen::Pause) => GameState::Pause,
        (_, Screen::Workshop) => GameState::Workshop,
        _ => GameState::Play,
    }
}

/// Every frame, before the game's systems: the state from the screens. Off the field the game's time is held still
/// (a run resumed on the campaign's map built its sector live, and nothing else stopped it); back on the field from
/// the title or the map it runs again, unless the mission is over. The screens over the field give the time back
/// themselves on closing ([`close`]), as they took it.
pub fn sync_game_state(
    campaign: Option<Res<crate::campaign::CampaignRun>>,
    screen: Res<Screen>,
    mission: Option<Res<Mission>>,
    state: Res<State<GameState>>,
    mut next: ResMut<NextState<GameState>>,
    mut vt: ResMut<Time<Virtual>>,
    mut gizmos: ResMut<GizmoConfigStore>,
    (lay, mut paint, world): (Res<crate::presentation::ui_layout::UiLayout>, ResMut<crate::presentation::paint::Paint>, Option<Res<crate::presentation::quality::WorldScale>>),
) {
    let now = game_state_of(campaign.map(|r| r.screen), *screen);
    let was = *state.get();
    if now != GameState::Play {
        if !vt.is_paused() {
            vt.pause();
        }
    } else if matches!(was, GameState::Title | GameState::Travel) && mission.is_none_or(|m| m.outcome == Outcome::Playing) {
        vt.unpause();
    }
    if now != was {
        next.set(now);
    }
    // nothing of the field's marks on the title or the campaign's map (the field behind is not the game's there)
    let marks = !matches!(now, GameState::Title | GameState::Travel);
    let (gc, _) = gizmos.config_mut::<DefaultGizmoConfigGroup>();
    if gc.enabled != marks {
        gc.enabled = marks;
    }
    // the least width of the lines over the field (0: Bevy's 2 screen pixels and each stroke's own)
    let px = lay.line_px();
    // the lines are drawn in the 3D world's pixels: at a smaller render scale (quality.rs) as many fewer, so they keep
    // their width on the screen
    let share = world.and_then(|w| w.applied).map_or(1.0, |a| a.0).clamp(0.25, 1.0);
    let width = if px > 0.0 { px * paint.scale.max(0.1) } else { 2.0 } * share;
    if gc.line.width != width {
        gc.line.width = width;
        gc.line.joints = if px > 0.0 { bevy::gizmos::config::GizmoLineJoint::Round(4) } else { bevy::gizmos::config::GizmoLineJoint::None };
    }
    if paint.min_lw != px {
        paint.min_lw = px;
    }
}

/// The keys' panel (F1) opens by itself on the first sector of a run, so the player meets the keys at once; F1 shuts
/// it. Once a process.
pub fn open_help_first(campaign: Option<Res<crate::campaign::CampaignRun>>, mission: Option<Res<Mission>>, mut ui: ResMut<UiState>, mut done: Local<bool>) {
    if *done || mission.is_none() {
        return;
    }
    *done = true;
    if campaign.is_some_and(|r| r.save.camp.sector <= 1) {
        ui.help = true;
    }
}

/// The pause (index.html scene `pause`): the field dimmed under "Pausa", P or Esc to go on, and in a campaign the way
/// out to the title (Q or the button), the run taken up again from the entry of the sector.
pub fn draw_pause(mut p: ResMut<Paint>, screen: Res<Screen>, keys: Res<ButtonInput<KeyCode>>, campaign: Option<Res<crate::campaign::CampaignRun>>, mut exit: MessageWriter<AppExit>) {
    use super::paint::{Align, ButtonOpts, hc, hex, rgba};
    if *screen != Screen::Pause {
        return;
    }
    let (w, h) = (p.w, p.h);
    // the field well dimmed: the camera keeps the tank in the middle, under the words (legibility test of 2026-12-15;
    // blended in linear light, 0.75 still left the field half as bright, 0.85 as the tank's screen)
    p.fill_rect(0.0, 0.0, w, h, rgba(14, 10, 8, 0.85));
    p.text("Pausa", w / 2.0, h / 2.0 - 40.0, 52.0, hex("#fff2d8"), Align::Center);
    p.text("P o Esc per riprendere", w / 2.0, h / 2.0 + 10.0, 20.0, hex("#e8dcc8"), Align::Center);
    if let Some(run) = campaign.filter(|r| r.auto.is_none()) {
        let out = p.button(w / 2.0 - 170.0, h / 2.0 + 40.0, 340.0, 42.0, "Salva ed esci al menu  (Q)", ButtonOpts::size(15.0));
        p.text(format!("La run riprenderà dall'ingresso del settore {}/8.", run.save.camp.sector), w / 2.0, h / 2.0 + 102.0, 14.0, hc::DIM, Align::Center);
        if out || keys.just_pressed(KeyCode::KeyQ) {
            crate::campaign::relaunch_title(&mut exit);
        }
    }
}

/// Opens a screen over the field: the game's time stops (and runs again on closing if it was running).
pub fn open(s: Screen, screen: &mut Screen, ui: &mut UiState, vt: &mut Time<Virtual>) {
    if *screen == Screen::Play {
        ui.paused_by_us = !vt.is_paused();
        vt.pause();
    }
    *screen = s;
    ui.msg.clear();
    ui.pick = None;
}

fn close(screen: &mut Screen, ui: &mut UiState, vt: &mut Time<Virtual>, ended: bool) {
    *screen = Screen::Play;
    if ui.paused_by_us && !ended {
        vt.unpause();
    }
    ui.paused_by_us = false;
}

/// Where a world point falls on the canvas (logical pixels), `None` behind the camera.
pub fn to_screen(cam: &Camera, gt: &GlobalTransform, p: Vec3, scale: f32) -> Option<Vec2> {
    cam.world_to_viewport(gt, p).ok().map(|v| v / scale)
}

/// Where the interface run is.
#[derive(Default)]
pub struct HudRun {
    phase: u8,
    t0: f32,
    exit_at: u32,
}

/// `--hud`: the squad sent toward the patrol, then a screenshot of the HUD, the sector map (M), the tank screen (K),
/// the workshop's Mezzo tab with the store open and its Riparazioni tab with the tank hurt, the pause's settings; prints the frame times and
/// exits. The waits are `[mission_run]`'s (`start_after_s` before the order, `end_shot_s` per screen).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_hud_run(
    (mode, cfg, real, frames, stats): (Res<RunMode>, Res<GameConfig>, Res<Time<Real>>, Res<bevy::diagnostic::FrameCount>, Res<crate::core::FrameStats>),
    (mut screen, mut ui, mut vt): (ResMut<Screen>, ResMut<UiState>, ResMut<Time<Virtual>>),
    mission: Option<Res<Mission>>,
    battle: Option<ResMut<Battle>>,
    mut orders: ResMut<crate::systems::infantry::SquadOrders>,
    tanks: Query<&Tank>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<HudRun>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let RunMode::Hud { dir, exit_after } = &*mode else { return };
    let (Some(mission), Some(mut battle)) = (mission, battle) else { return };
    let Ok(tank) = tanks.single() else { return };
    let r = &cfg.mission_run;
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    let t = real.elapsed_secs();
    let wait = r.end_shot_s.max(1.0);
    match st.phase {
        0 if t >= r.start_after_s => {
            let toward = (mission.patrol - tank.pos).normalize_or(Vec2::Y);
            orders.0.push(crate::systems::infantry::OrderRequest { squad: 0, kind: crate::systems::infantry::OrderKind::Move, at: tank.pos + toward * r.order_short_m });
            st.t0 = t;
            st.phase = 1;
        }
        1 if t - st.t0 >= 3.0 => {
            shot(&mut commands, "porting-interfaccia-a-hud.png");
            st.t0 = t;
            st.phase = 2;
        }
        2 if t - st.t0 >= wait => {
            open(Screen::SectorMap, &mut screen, &mut ui, &mut vt);
            st.t0 = t;
            st.phase = 3;
        }
        3 if t - st.t0 >= wait => {
            shot(&mut commands, "porting-interfaccia-b-minimap.png");
            open(Screen::Tank, &mut screen, &mut ui, &mut vt);
            st.t0 = t;
            st.phase = 4;
        }
        4 if t - st.t0 >= wait => {
            shot(&mut commands, "porting-interfaccia-c-tank.png");
            open(Screen::Workshop, &mut screen, &mut ui, &mut vt);
            ui.tab = 0;
            ui.pick = Some(Pick::System);
            st.t0 = t;
            st.phase = 5;
        }
        5 if t - st.t0 >= wait => {
            shot(&mut commands, "porting-interfaccia-d-workshop.png");
            ui.tab = 2;
            ui.pick = None;
            battle.tank_hp = (battle.tank_max * 0.55).round();
            st.t0 = t;
            st.phase = 6;
        }
        6 if t - st.t0 >= wait => {
            shot(&mut commands, "porting-interfaccia-d-repairs.png");
            ui.tab = 1;
            st.t0 = t;
            st.phase = 8;
        }
        8 if t - st.t0 >= wait => {
            shot(&mut commands, "porting-interfaccia-d-caserma.png");
            // the settings on the pause screen (interface v03): the sound and the figures' scale
            close(&mut screen, &mut ui, &mut vt, false);
            open(Screen::Pause, &mut screen, &mut ui, &mut vt);
            st.t0 = t;
            st.phase = 9;
        }
        9 if t - st.t0 >= wait => {
            shot(&mut commands, "porting-interfaccia-e-impostazioni.png");
            println!("{}", crate::core::summary_line("hud", &stats.summary(), cfg.measure.budget_ms));
            st.exit_at = frames.0 + exit_after;
            st.phase = 7;
        }
        7 if frames.0 >= st.exit_at => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::GameConfig, systems::own_damage::OwnDamage};
    use std::path::Path;

    #[test]
    fn a_scouts_long_sight_is_his_level_2_and_his_eye_for_the_hidden_his_level_3() {
        // Arrange: a scout of ours alone, no tank (every man heard); the shipped roles and powers
        use crate::systems::{
            infantry::{Infantry, Side, Soldier, Squad},
            jobs::JobRules,
        };
        let cfg = GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).expect("the shipped config");
        let (content, _) = crate::content::data::load(Path::new("data")).expect("the base data load");
        let rules = JobRules::from_content(&content);
        let fc = crate::systems::fog::FogCfg { on: true, tank_sight: 50.0, sight: 34.0, scout_sight: 54.0, sniper_sight: 54.0, radio_op_range: 18.0, eye_h: 1.5, tank_eye_h: 2.4, every_s: 0.2, thermal: false };
        let mut man = Soldier::new(0, Vec2::ZERO, 1.0, 0.0, 30.0);
        man.role = cfg.role.iter().position(|r| r.id == "scout").expect("a scout");
        let mut inf = Infantry { squads: vec![Squad::new(Side::Player, vec![man])], nav: crate::systems::pathing::NavGrid::flat(8, 1.0), selected: None, links: Default::default() };
        let p = &cfg.ai.perception;
        let eye = |inf: &mut Infantry, rank: u32| {
            let j = &mut inf.squads[0].soldiers[0].job;
            (j.rank, j.open, j.gated) = (rank, rules.open_mask("scout", rank), true);
            let e = fog_eyes(&cfg, &fc, inf, None, &[]);
            (e[0].r, e[0].hide_k)
        };
        // Act / Assert: level 1 sees as far as any man; level 2 with the binoculars; level 3 the hidden farther
        assert_eq!(eye(&mut inf, 1), (fc.sight, p.hide_see_scout_k), "a scout sees the hidden farther than any man");
        assert_eq!(eye(&mut inf, 2), (fc.scout_sight, p.hide_see_scout_k));
        assert_eq!(eye(&mut inf, 3), (fc.scout_sight, 1.0), "the thermal sight: the hidden as far as he sees, as the tank's");
    }

    #[test]
    fn the_radio_clicks_on_a_pick_an_order_follow_or_posture_and_not_on_a_new_sector() {
        use crate::systems::infantry::Posture::{Free, Hold};
        let was = vec![(false, false, Free), (true, false, Free)];
        assert!(!radio_heard(&was, &was, 0, 0), "nothing changed");
        assert!(radio_heard(&was, &[(true, false, Free), (true, false, Free)], 0, 0), "a squad picked");
        assert!(!radio_heard(&was, &[(false, false, Free), (false, false, Free)], 0, 0), "a pick dropped is silent");
        assert!(radio_heard(&was, &was, 0, 1), "an order sent");
        assert!(!radio_heard(&was, &was, 2, 0), "the orders given out of the queue are silent");
        assert!(radio_heard(&was, &[(false, true, Free), (true, false, Free)], 0, 0), "follow the tank");
        assert!(radio_heard(&was, &[(false, false, Hold), (true, false, Free)], 0, 0), "a posture");
        assert!(!radio_heard(&was, &[(true, true, Hold)], 0, 0), "another sector's squads");
    }

    #[test]
    fn a_wounded_commander_shortens_the_radio_and_healed_it_comes_back() {
        let (content, _) = crate::content::data::load(Path::new("data")).unwrap();
        let cfg = GameConfig::load(Path::new("config/game.toml")).unwrap();
        let cat = Catalog::from_content(&content, "light", "c75").unwrap();
        let mut app = App::new();
        app.insert_resource(LoadoutLink { base: Base::from_config(&cfg), applied: None, radio_k: None, rack_max: None })
            .insert_resource(cfg)
            .insert_resource(cat)
            .insert_resource(Loadout::default())
            .insert_resource({
                let mut o = OwnDamage::default();
                o.arm = crate::systems::armour::ArmRules::from_content(&content);
                o
            })
            .add_systems(Update, apply_loadout);
        app.update();
        let whole = app.world().resource::<GameConfig>().infantry.radio_range_m;
        app.world_mut().resource_mut::<OwnDamage>().comps.commander = 1;
        app.update();
        let hurt = app.world().resource::<GameConfig>().infantry.radio_range_m;
        let k = app.world().resource::<OwnDamage>().radio_k();
        assert!(k < 1.0 && (hurt - whole * k).abs() < 1e-3, "whole {whole}, hurt {hurt}, k {k}");
        app.world_mut().resource_mut::<OwnDamage>().comps.commander = 0;
        app.update();
        assert!((app.world().resource::<GameConfig>().infantry.radio_range_m - whole).abs() < 1e-3);
    }
}
