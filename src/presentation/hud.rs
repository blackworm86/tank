//! The HUD in the mission (porting phase 4, sub-phase a): js/hud.js `drawHUD`, `drawArmor`, `unitIcon`, `partIcon`,
//! `gearIcon`, `drawEnd` and js/systems/combat.js `say`, `floatText` at commit 35266ce, drawn on the
//! [`paint`](super::paint) layer.
//!
//! What the port has, the HUD shows as the JS does: the tank's panel (hull, scrap, integrity, reload and the gun's
//! state, the rounds by kind, the coax, the advanced systems, the pace), the STATO CARRO panel, the mode tag, the
//! squad's card with its men, the marks over the men (icon, bar, number), the floating texts, the radio log, the keys
//! and the end screen. What the port does not have yet stays out until its phase: a soldier's level shows as gold ticks
//! from the campaign's carry; there are no jobs, XP bars, garrisons or radio operators.
//!
//! The tracers and the exit are still world gizmos (P5), and the mission's automatic run is here (`--mission`).

use bevy::{math::Isometry3d, prelude::*};
use serde::Deserialize;

use super::{
    camera::RtsCamera,
    interface::{Floats, RadioLog, Screen, UiState, seen_men, to_screen},
    paint::{Align, Paint, Zone, alpha, hc, hex, rgba},
};
use crate::{
    config::GameConfig,
    content::data::Content,
    core::RunMode,
    systems::{
        PlayerControls, TankPrev,
        combat::Battle,
        fog::Fog,
        formation::{Formation, TankFormation},
        gunnery::{Gun, Sight},
        infantry::{Infantry, OrderKind, OrderRequest, Pace, Posture, Side, SquadOrders},
        jobs::{JobFloats, Jobs},
        loadout::{Base, Catalog, Loadout, Scrap},
        mission::{Mission, Outcome},
        tank::{Tank, ang_diff},
    },
    world::VoxelMap,
};

/// The HUD's values, `[hud]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HudCfg {
    /// The P5 tank's bar: width and height, pixels (the JS panel's bar is 210 x 13 now); at or under `low_k` of its
    /// integrity the bar turns red (hud.js: 35 %).
    pub bar_w_px: f32,
    /// See `bar_w_px`.
    pub bar_h_px: f32,
    /// See `bar_w_px`.
    pub low_k: f32,
    /// A hurt man's bar in P5: its length and its height over his feet, metres (now a 2D bar as in the JS).
    pub unit_bar_m: f32,
    /// See `unit_bar_m`.
    pub unit_bar_y_m: f32,
    /// The exit's pole, metres.
    pub exit_pole_m: f32,
    /// The minimap: the metres it shows round the tank on a map bigger than that (a smaller one whole); the map rows
    /// its image makes again a frame; seconds between whole sweeps while the map changes.
    pub minimap_span_m: f32,
    /// See `minimap_span_m`.
    pub minimap_rows: u32,
    /// See `minimap_span_m`.
    pub minimap_full_s: f32,
    /// The sector map (G): the closest the mouse wheel zooms in, metres across.
    pub sector_zoom_min_m: f32,
    /// Real seconds a fallen soldier's card stays in his squad's row before his place shows empty ([`shown_men`]).
    pub dead_card_s: f32,
}

/// The automatic mission run, `[mission_run]` in config/game.toml (`--mission <folder>`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MissionRunCfg {
    /// Real seconds after the start before the first screenshot and the order.
    pub start_after_s: f32,
    /// The squad is sent to cover this many metres short of the patrol, on the tank's side.
    pub order_short_m: f32,
    /// The fight's screenshot comes once this many rounds have hit.
    pub fight_shot_hits: u32,
    /// Game seconds the fight may last before the run moves on.
    pub fight_s: f32,
    /// Real seconds between an end screen showing and its screenshot.
    pub end_shot_s: f32,
    /// The camera: distance and yaw (degrees) while it follows the fight.
    pub cam_dist_m: f32,
    /// See `cam_dist_m`.
    pub cam_yaw_deg: f32,
}

/// The squads' colours, by squad index (design/interfaccia.md, the palette of 2026-12-07): blues, magentas and
/// violets only, so no squad shares a colour with a state (health green, experience yellow, level orange, harm red).
/// The fourth is a light lilac, not the first violet `#a35cff`: that one and squad 1's blue were one colour to a
/// player blind to red or green (legibility test of 2026-12-15, ΔE 7; the lilac stays at least 17 from every squad).
pub const SQ_COLORS: [&str; 4] = ["#2e7bff", "#ff3fd0", "#16d9c5", "#c9a0ff"];

/// How much larger than drawn the ▼ tabs (radio, minimap, big map) take a click, logical pixels.
pub const TAB_PAD: f32 = 6.0;

/// The letters on a squad's colour (the chosen squad's name): white as drawn, black on the light colours (squad 3's
/// cyan, squad 4's lilac) where white would fall under 2.5:1 against them.
///
/// ```
/// use rustline::presentation::hud::{ink_on, SQ_COLORS};
/// use rustline::presentation::paint::hex;
/// let inks: Vec<_> = SQ_COLORS.iter().map(|c| ink_on(hex(c)) == bevy::color::Color::WHITE).collect();
/// assert_eq!(inks, [true, true, false, false], "white on blue and magenta, black on cyan and lilac");
/// ```
pub fn ink_on(fill: Color) -> Color {
    let c = fill.to_linear();
    let l = 0.2126 * c.red + 0.7152 * c.green + 0.0722 * c.blue;
    if 1.05 / (l + 0.05) < 2.5 { Color::BLACK } else { Color::WHITE }
}

/// The FTL-like panel (design/interfaccia.md, the director's prototype of 2026-12-07): its palette, its sizes and
/// the few pieces it is drawn with. Three families of colour that never cross: the interface (black, white, grey),
/// the squads ([`SQ_COLORS`]), the states (below).
pub mod ftl {
    use super::{Align, Color, Paint, Vec2};
    use crate::presentation::ui_layout::{Men, Pal};

    /// The most kinds of round a vehicle carries (the director: four at most).
    pub const ROUNDS: usize = 4;

    /// A framed button (the director's frame: 2 pixels, stepped corners): black, its frame and label in `col`, filled
    /// with it when `on`; grey when not `live`. Its tooltip shows under the mouse. True on a click (taken).
    #[allow(clippy::too_many_arguments)]
    pub fn button(p: &mut Paint, x: f32, y: f32, w: f32, h: f32, label: &str, size: f32, col: Color, on: bool, live: bool, pal: &Pal, tip: &str) -> bool {
        let c = if live { col } else { pal.dim };
        p.frame2(x, y, w, h, c, if on { c } else { pal.bg });
        if !label.is_empty() {
            p.text_px(label, (x + w / 2.0).round(), (y + h / 2.0).round(), size, if on { Color::BLACK } else { c }, Align::Center);
        }
        if live {
            p.command(x, y, w, h, tip);
        } else {
            p.solid(x, y, w, h);
        }
        if live && p.hover(x, y, w, h) && p.click {
            p.click = false;
            return true;
        }
        false
    }

    /// The white button (scrap, options): a white frame, a black ring, white inside.
    pub fn white_box(p: &mut Paint, x: f32, y: f32, w: f32, h: f32, pal: &Pal) {
        p.frame2(x, y, w, h, pal.text, pal.bg);
        p.pframe(x + 3.0, y + 3.0, w - 6.0, h - 6.0, 0.0, &[2.0, 1.0], &[], pal.text, pal.text);
    }

    /// A bar of `n` segments `gap` apart, `k` of it lit, in the white frame; the end segments' outer corners cut.
    #[allow(clippy::too_many_arguments)]
    pub fn seg_bar(p: &mut Paint, x: f32, y: f32, w: f32, h: f32, n: usize, gap: f32, k: f32, col: Color, pal: &Pal) {
        p.frame2(x, y, w, h, pal.text, pal.bg);
        let n = n.max(1);
        let (ix, iy, iw, ih) = (x + 3.0, y + 3.0, w - 6.0, h - 6.0);
        let sw = ((iw - gap * (n as f32 - 1.0)) / n as f32).floor();
        let lit = (k.clamp(0.0, 1.0) * n as f32).ceil() as usize;
        for s in 0..n {
            p.fill_rect(ix + s as f32 * (sw + gap), iy, sw, ih, if s < lit { col } else { pal.empty });
        }
        corners(p, ix, iy, iw, ih, pal.bg);
    }

    /// The inside corners of a framed box, cut 2-1 pixels in `bg` (the director's rounding inside the frame).
    pub fn corners(p: &mut Paint, x: f32, y: f32, w: f32, h: f32, bg: Color) {
        for (dy, n) in [(0.0, 2.0), (1.0, 1.0)] {
            p.fill_rect(x, y + dy, n, 1.0, bg);
            p.fill_rect(x + w - n, y + dy, n, 1.0, bg);
            p.fill_rect(x, y + h - 1.0 - dy, n, 1.0, bg);
            p.fill_rect(x + w - n, y + h - 1.0 - dy, n, 1.0, bg);
        }
    }

    /// A filled triangle pointing up, down or right (`dir` 0, 1, 2) in a box of side `s` round (cx, cy).
    pub fn arrow(p: &mut Paint, cx: f32, cy: f32, s: f32, dir: u8, col: Color) {
        let h = s / 2.0;
        let pts = match dir {
            0 => [Vec2::new(cx, cy - h), Vec2::new(cx + h, cy + h * 0.8), Vec2::new(cx - h, cy + h * 0.8)],
            1 => [Vec2::new(cx, cy + h), Vec2::new(cx - h, cy - h * 0.8), Vec2::new(cx + h, cy - h * 0.8)],
            _ => [Vec2::new(cx + h, cy), Vec2::new(cx - h * 0.8, cy - h), Vec2::new(cx - h * 0.8, cy + h)],
        };
        p.triangle(pts[0], pts[1], pts[2], col);
    }

    /// How a soldier shows on his card, in order of weight: dead, pinned, suppressed, ready for a new level, well.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ManState {
        /// Fallen: the filled red icon.
        Dead,
        /// Pinned down.
        Pinned,
        /// Suppressed.
        Suppressed,
        /// Enough experience for a new level or Job.
        Ready,
        /// None of those.
        Well,
    }

    /// A soldier on his card (the director's drawing): his icon with its corner at (x, y), its white tinted by his
    /// state; his level as squares over it, morale a bar on the left, health on the right, experience under it.
    #[allow(clippy::too_many_arguments)]
    pub fn soldier(p: &mut Paint, m: &Men, kind: &str, x: f32, y: f32, st: ManState, level: u32, morale: f32, shaken: bool, health: f32, xp: Option<f32>, pal: &Pal) {
        let s = m.size;
        let tint = match st {
            ManState::Dead => pal.bad,
            ManState::Pinned => pal.pinned,
            ManState::Suppressed => pal.suppressed,
            ManState::Ready => pal.xp,
            ManState::Well => pal.text,
        };
        if st == ManState::Dead {
            // the dead one: a red frame round his place, his icon filled red
            let e = m.bar_gap + m.bar_w;
            p.frame2(x - e + 2.0, y - 3.0, s + 2.0 * e - 4.0, s + 6.0, pal.bad, Color::NONE);
            if !p.icon(kind, x + 1.0, y + 1.0, s - 2.0, pal.bad, true) {
                p.fill_rect(x, y, s, s, pal.bad);
            }
            return;
        }
        if !p.icon(kind, x, y, s, tint, false) {
            p.frame2(x, y, s, s, tint, pal.bg);
        }
        for k in 0..level {
            p.fill_rect(x + k as f32 * m.pip_step, y - m.pip_gap - m.pip, m.pip, m.pip, pal.level);
        }
        let bar = |p: &mut Paint, bx: f32, k: f32, col: Color| {
            let lit = (s * k.clamp(0.0, 1.0)).round();
            p.fill_rect(bx, y, m.bar_w, s - lit, pal.empty);
            p.fill_rect(bx, y + s - lit, m.bar_w, lit, col);
        };
        bar(p, x - m.bar_gap - m.bar_w, morale, if shaken { pal.bad } else { pal.morale });
        bar(p, x + s + m.bar_gap, health, if health > 0.3 { pal.ok } else { pal.bad });
        if let Some(f) = xp {
            let lit = (s * f.clamp(0.0, 1.0)).round();
            p.fill_rect(x, y + s + m.xp_gap, lit, m.xp_h, pal.xp);
            p.fill_rect(x + lit, y + s + m.xp_gap, s - lit, m.xp_h, pal.empty);
        }
    }

    /// The tooltip (the director's: black, a thin white frame, pixel letters) to the right of the command's box, or to
    /// its left when it would leave the screen; a text wider than `t.w` goes on in lines under it.
    pub fn tooltip(p: &mut Paint, text: &str, at: bevy::math::Rect, t: &crate::presentation::ui_layout::Bx, pal: &Pal) {
        let lines = wrap_px(text, t.size, (t.w - 2.0 * t.pad - 2.0).max(40.0));
        let step = t.size + 4.0;
        let inner = lines.iter().map(|l| Paint::measure_px(l, t.size)).fold(0.0, f32::max);
        let w = inner + 2.0 * t.pad + 2.0;
        let h = t.h + step * (lines.len().max(1) - 1) as f32;
        let mut x = at.max.x + t.gap;
        if x + w > p.w - 4.0 {
            x = at.min.x - t.gap - w;
        }
        let x = x.clamp(2.0, (p.w - w - 2.0).max(2.0));
        let y = (at.center().y - h / 2.0).round().clamp(2.0, (p.h - h - 2.0).max(2.0));
        p.frame1(x.round(), y, w.round(), h, pal.text, pal.bg);
        for (i, l) in lines.iter().enumerate() {
            p.text_px(l.clone(), (x + t.pad + 1.0).round(), (y + t.h / 2.0 + step * i as f32).round(), t.size, pal.text, Align::Left);
        }
    }

    /// `text` broken at spaces into lines no wider than `max` in the pixel letters of `size` (a word wider alone
    /// stays whole on its line).
    ///
    /// ```
    /// use rustline::presentation::hud::ftl::wrap_px;
    /// assert_eq!(wrap_px("Pausa tattica: ordini a gioco fermo (Spazio)", 14.0, 1000.0).len(), 1);
    /// assert!(wrap_px("una frase lunga da spezzare in più righe", 14.0, 120.0).len() > 2);
    /// ```
    pub fn wrap_px(text: &str, size: f32, max: f32) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut cur = String::new();
        for word in text.split(' ').filter(|w| !w.is_empty()) {
            let next = if cur.is_empty() { word.to_owned() } else { format!("{cur} {word}") };
            if !cur.is_empty() && Paint::measure_px(&next, size) > max {
                out.push(std::mem::replace(&mut cur, word.to_owned()));
            } else {
                cur = next;
            }
        }
        if !cur.is_empty() || out.is_empty() {
            out.push(cur);
        }
        out
    }
}

/// The colour of squad `i` (`sqColor`).
pub fn sq_color(i: usize) -> Color {
    hex(SQ_COLORS[i % SQ_COLORS.len()])
}

/// What the HUD watches from frame to frame to say things (js `say`, `floatText`, `state.hurtT`).
#[derive(Resource, Clone, Debug, Default)]
pub struct HudWatch {
    /// The tank's integrity the frame before, and the real second it last went down (the red vignette).
    pub hp: Option<f32>,
    /// See `hp`.
    pub hurt_t: f32,
    /// Who was alive the frame before, by squad and man.
    pub alive: Vec<Vec<bool>>,
    /// Our men seen alive, by squad and face (a man keeps his face as he changes place in his squad; a squad keeps
    /// its index in the list).
    pub living: std::collections::HashSet<(usize, u64)>,
    /// Our men seen to fall, by squad and face: the real second each fell ([`shown_men`]: his card stays a few
    /// seconds).
    pub fell: std::collections::HashMap<(usize, u64), f32>,
    /// Each of our squads' suppression state the frame before (0 free, 1 suppressed, 2 pinned).
    pub sup: Vec<u8>,
    /// The rounds left and the kind loaded the frame before.
    pub ammo: Option<(u32, usize)>,
    /// The main weapon those rounds were of.
    pub weapon: Option<String>,
    /// The mech's right arm's gun the frame before: its weapon and the kind loaded.
    pub right: Option<(String, usize)>,
    /// The last order line the squad view showed.
    pub status: Option<String>,
}

/// Marks the end screen of P5 (kept hidden: the end screen is drawn on the paint layer now).
#[derive(Component)]
pub struct EndScreen;

/// Starts the HUD's watch.
pub fn spawn_hud(mut commands: Commands) {
    commands.insert_resource(HudWatch::default());
}

/// The floating texts age (js: they rise 1.5 m a second and fade in 1.6 s) and go.
pub fn update_hud(time: Res<Time>, mut floats: ResMut<Floats>, jobs: Option<ResMut<crate::systems::jobs::JobFloats>>) {
    let dt = time.delta_secs();
    // the trades' texts (crate::systems::jobs): a level, "+N", "+N riparato"
    if let Some(mut j) = jobs {
        for (at, s, col) in j.0.drain(..) {
            floats.add(at, s, Color::srgb_u8((col >> 16) as u8, (col >> 8) as u8, col as u8));
        }
    }
    for f in &mut floats.0 {
        f.t += dt;
    }
    floats.0.retain(|f| f.t < 1.6);
}


/// The old P5 pause frame and squad line give way to the JS's (the tint, the frame and the mode tag of `drawHUD`,
/// the squad's card): they stay hidden.
pub fn quiet_old_hud(mut q: Query<&mut Visibility, Or<(With<super::squad_view::PauseFrame>, With<super::squad_view::SquadLine>)>>) {
    for mut v in &mut q {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
}

/// Watches the fight for what the JS says and floats: the tank hit (the red edge), a raider down (in a campaign the
/// `+N` scrap the campaign pays for it, `kill_scrap`, js/systems/combat.js), a squad suppressed or pinned (js/systems/morale.js), the rounds running
/// low or out and the kind loaded (js/loadout.js `useRound`, `cycleShell`), the squad view's order line.
#[allow(clippy::too_many_arguments)]
pub fn watch_events(
    cfg: Res<GameConfig>,
    battle: Option<Res<Battle>>,
    inf: Option<Res<Infantry>>,
    guns: Query<&Gun>,
    view: Res<super::squad_view::CommandView>,
    real: Res<Time<Real>>,
    mut watch: ResMut<HudWatch>,
    mut floats: ResMut<Floats>,
    mut log: ResMut<RadioLog>,
    run: Option<Res<crate::campaign::CampaignRun>>,
    arms: Option<Res<crate::systems::mech::MechArms>>,
    loadout: Option<Res<crate::systems::loadout::Loadout>>,
) {
    let now = real.elapsed_secs();
    if let Some(b) = &battle {
        if watch.hp.is_some_and(|h| b.tank_hp < h - 0.01) {
            watch.hurt_t = now;
        }
        watch.hp = Some(b.tank_hp);
    }
    if let Some(inf) = &inf {
        // The campaign pays the kills (`pay_kills`); outside a campaign nobody does, so no float promises it.
        let per_kill = run.as_ref().map(|r| crate::campaign::economy::kill_scrap(&r.cat, false));
        if watch.alive.len() != inf.squads.len() {
            watch.alive = inf.squads.iter().map(|s| s.soldiers.iter().map(|m| m.alive()).collect()).collect();
        }
        for (si, s) in inf.squads.iter().enumerate() {
            watch.alive[si].resize(s.soldiers.len(), true);
            for (mi, m) in s.soldiers.iter().enumerate() {
                let was = watch.alive[si][mi];
                if was && !m.alive() && s.side == Side::Raider {
                    if let Some(n) = per_kill {
                        floats.add(Vec3::new(m.pos.x, m.y + 2.2, m.pos.y), format!("+{n}"), hc::GOLD);
                    }
                }
                watch.alive[si][mi] = m.alive();
            }
        }
        // our men falling: when, for their cards (the director, 2026-12-22: «i morti dovrebbero sparire dopo qualche
        // secondo»); by face, as a man keeps his when he changes squad. One never seen alive leaves no card.
        note_falls(&mut watch, inf, now, cfg.hud.dead_card_s);
        let ours: Vec<usize> = inf.squads.iter().enumerate().filter(|(_, s)| s.side == Side::Player).map(|(i, _)| i).collect();
        watch.sup.resize(ours.len(), 0);
        for (k, &si) in ours.iter().enumerate() {
            let s = &inf.squads[si];
            let st = s.soldiers.iter().filter(|m| m.alive()).map(|m| if m.sup >= cfg.ai.sup.pinned { 2 } else { u8::from(m.sup >= cfg.ai.sup.suppressed) }).max().unwrap_or(0);
            if st > watch.sup[k] {
                let alive: Vec<_> = s.soldiers.iter().filter(|m| m.alive()).collect();
                let c = alive.iter().map(|m| Vec3::new(m.pos.x, m.y, m.pos.y)).sum::<Vec3>() / alive.len().max(1) as f32;
                floats.add(c + Vec3::Y * 2.4, if st == 2 { "inchiodato" } else { "soppresso" }, if st == 2 { hex("#ff8a6a") } else { hex("#f0c040") });
            }
            watch.sup[k] = st;
        }
    }
    if let Ok(g) = guns.single() {
        let tot: u32 = g.ammo.iter().sum();
        let weapon = loadout.map(|l| l.weapon.clone());
        // A weapon without counted rounds (the heavy weapons: `ammo` 0) says nothing of them.
        if let Some((t0, l0)) = watch.ammo.filter(|_| cfg.gun.ammo > 0) {
            // said of counted rounds only, and of the same weapon's: the workshop scales the racks to a new weapon's (to
            // none for a heavy one) at once with the change, the numbers still the old one's
            let fired = cfg.gun.counted() && watch.weapon == weapon && tot < t0;
            if fired && tot == (cfg.gun.ammo as f32 * 0.2).ceil() as u32 {
                log.say("Equipaggio", &format!("Restano {tot} colpi!"), hex("#e0a070"), now);
            }
            if fired && tot == 0 {
                log.say("Equipaggio", "Colpi finiti! Cerca casse di munizioni o comprale all'officina.", hex("#ff9a7a"), now);
            }
            if g.loaded != l0 && tot > 0 {
                let name = cfg.shell.get(g.loaded).map_or(String::new(), |s| s.name.to_lowercase());
                // the director's trial (no round limit): the kind only, no count
                let line = if cfg.gun.counted() { format!("Carico {name} ({}).", g.ammo.get(g.loaded).copied().unwrap_or(0)) } else { format!("Carico {name}.") };
                log.say("Equipaggio", &line, hex("#ffe08a"), now);
            }
        }
        watch.ammo = Some((tot, g.loaded));
        watch.weapon = weapon;
    }
    // the mech's right arm's kind changed (Shift+Tab, a click on its box), said as the left's
    let right = arms.as_deref().filter(|a| a.kind.is_none()).and_then(|a| Some((a.weapon.clone()?, a.gun.as_ref()?.loaded, a.cfg.as_ref()?)));
    if let Some((w, l, c)) = &right
        && watch.right.as_ref().is_some_and(|(w0, l0)| w0 == w && l0 != l)
        && let Some(sh) = c.shell.get(*l)
    {
        log.say("Equipaggio", &format!("Braccio destro: carico {}.", sh.name.to_lowercase()), hex("#ffe08a"), now);
    }
    watch.right = right.map(|(w, l, _)| (w, l));
    let st = view.status.as_ref().map(|(s, _)| s.clone());
    if st.is_some() && st != watch.status {
        if let Some(s) = &st {
            log.say("Comando", s, hc::CYAN, now);
        }
    }
    watch.status = st;
}

/// The command mode: the tactical pause in the field (js `ordersOn`).
/// Which mode tag the HUD shows: `Some(true)` the tactical pause, `Some(false)` the tank, `None` while an encounter's
/// window holds the pause (Space does not resume it, the window does).
pub fn mode_tag(cmd: bool, encounter_open: bool) -> Option<bool> {
    (!encounter_open).then_some(cmd)
}

/// The tactical pause is on in play while the mission goes on (the orders' mode).
pub fn command_mode(vt: &Time<Virtual>, screen: Screen, mission: Option<&Mission>) -> bool {
    super::aids::orders_on(vt) && screen == Screen::Play && mission.is_none_or(|m| m.outcome == Outcome::Playing)
}

/// The campaign's run and which of the map's squads is which carried one: where a soldier's level comes from.
type RankSrc<'w> = (Option<Res<'w, crate::campaign::CampaignRun>>, Option<Res<'w, crate::campaign::squads::SquadLink>>);

/// A soldier's level 0-3 (js `m.rank`), shown unless he is a recruit: the man carried into the sector as the map's
/// squad `si`'s soldier `j`, or the level a squad that joined in the sector came with. Out of a campaign: 0.
pub fn soldier_rank(run: Option<&crate::campaign::CampaignRun>, link: Option<&crate::campaign::squads::SquadLink>, si: usize, j: usize) -> u32 {
    let (Some(run), Some(link)) = (run, link) else { return 0 };
    if let Some((_, _, kinds)) = link.joined.iter().find(|q| q.0 == si) {
        let recruit = kinds.get(j).is_none_or(|k| k == "recruit");
        return if recruit { 0 } else { link.ranks.iter().find(|r| r.0 == si).map_or(0, |r| r.1) };
    }
    let Some(carry) = run.save.carry.as_ref() else { return 0 };
    link.links
        .iter()
        .find(|l| l.0 == si)
        .and_then(|l| {
            let at = l.2.iter().position(|x| *x == Some(j))?;
            carry.squads.get(l.1)?.mem.get(at)
        })
        .filter(|m| m.kind != "recruit")
        .map_or(0, |m| m.rank.min(3))
}

/// js/hud.js `rankPips`: a soldier's level as gold ticks over his icon, centred on x, bottom at y.
pub fn rank_pips(p: &mut Paint, x: f32, y: f32, n: u32, s: f32) {
    let (w, g) = (3.0 * s, 1.6 * s);
    let all = n as f32 * w + n.saturating_sub(1) as f32 * g;
    for k in 0..n {
        p.fill_rect(x - all / 2.0 + k as f32 * (w + g), y - 2.4 * s, w, 2.4 * s, hex("#ffd36a"));
    }
}

/// js/hud.js `unitIcon`: a square after the NATO symbols, its frame in the squad's colour, the role's symbol inside;
/// fallen: greyed and crossed out.
pub fn unit_icon(p: &mut Paint, kind: &str, x: f32, y: f32, s: f32, col: Color, frame: Color, dead: bool) {
    // the director's icons (assets/ui) wherever they cover the kind, at their own shape: a vehicle is wider
    let veh = super::paint::icon_cell(kind).is_some_and(|c| c.0);
    let w = if veh { s * 1.5 } else { s };
    if p.icon(kind, x - w / 2.0, y - s / 2.0, w, if dead { hex("#ff2424") } else { col }, dead) {
        return;
    }
    let h = s / 2.0;
    let lw = (s * 0.09).max(1.2);
    let a = h * 0.6;
    p.fill_rect(x - h, y - h, s, s, rgba(28, 26, 22, 0.92));
    p.stroke_rect(x - h + lw / 2.0, y - h + lw / 2.0, s - lw, s - lw, if dead { hex("#5a3a32") } else { frame }, lw);
    let ink = if dead { hex("#6a5a50") } else if col == hex("#a8d870") { hex("#ece6d6") } else { col };
    let w = (s * 0.1).max(1.3);
    let x_mark = |p: &mut Paint, k: f32, dy: f32| {
        p.line(x - a * k, y - a * k + dy, x + a * k, y + a * k + dy, ink, w);
        p.line(x + a * k, y - a * k + dy, x - a * k, y + a * k + dy, ink, w);
    };
    match kind {
        "mg" => {
            x_mark(p, 1.0, 0.0);
            p.fill_rect(x - a * 0.85, y - a * 0.28, a * 1.7, a * 0.56, rgba(28, 26, 22, 1.0));
            p.stroke_rect(x - a * 0.85, y - a * 0.28, a * 1.7, a * 0.56, ink, w * 0.8);
        }
        "sniper" => {
            p.circle(x, y, a * 0.58, None, Some((ink, w)));
            p.line(x, y - a, x, y - a * 0.3, ink, w);
            p.line(x, y + a, x, y + a * 0.3, ink, w);
            p.line(x - a, y, x - a * 0.3, y, ink, w);
            p.line(x + a, y, x + a * 0.3, y, ink, w);
        }
        "scout" => p.line(x - a, y + a, x + a, y - a, ink, w),
        "medic" => {
            let c = if dead { ink } else { hex("#ff6a5a") };
            p.line(x, y - a, x, y + a, c, s * 0.2);
            p.line(x - a, y, x + a, y, c, s * 0.2);
        }
        _ => x_mark(p, 1.0, 0.0),
    }
    if dead {
        let red = hex("#c0392b");
        p.line(x - h + 2.0, y - h + 2.0, x + h - 2.0, y + h - 2.0, red, 2.0);
        p.line(x + h - 2.0, y - h + 2.0, x - h + 2.0, y + h - 2.0, red, 2.0);
    }
}

/// js/hud.js `gearIcon`: the scrap's cog.
pub fn gear_icon(p: &mut Paint, x: f32, y: f32, r: f32, col: Color) {
    for i in 0..8 {
        let a = (i + 1) as f32 * std::f32::consts::FRAC_PI_4;
        // A tooth: a box r*0.44 wide from r*0.5 to r out from the centre, turned by a.
        let c = Vec2::new(x, y) + Vec2::new(a.sin(), -a.cos()) * r * 0.75;
        p.rot_rect(c.x, c.y, r * 0.44, r * 0.5, a, col);
    }
    p.circle(x, y, r * 0.68, Some(col), None);
    p.circle(x, y, r * 0.28, Some(hex("#2a1e18")), None);
}

/// js/hud.js `partIcon`: a standard system's small drawing, `s` pixels (the JS draws it on a 24 px grid).
pub fn part_icon(p: &mut Paint, slot: &str, x: f32, y: f32, s: f32) {
    let k = s / 24.0;
    let col = hex("#d8c6a4");
    let dark = hex("#5b3a28");
    let r = |p: &mut Paint, x0: f32, y0: f32, w: f32, h: f32, c: Color| p.fill_rect(x + x0 * k, y + y0 * k, w * k, h * k, c);
    match slot {
        "cannon" => {
            r(p, -10.0, -3.0, 20.0, 6.0, col);
            r(p, 6.0, -5.0, 5.0, 10.0, col);
            r(p, -12.0, -6.0, 6.0, 12.0, col);
        }
        "tracks" => {
            p.rrect(x - 11.0 * k, y - 6.0 * k, 22.0 * k, 12.0 * k, 6.0 * k, None, Some(col));
            for i in [-7.0, -2.4, 2.2, 6.8] {
                p.circle(x + i * k, y, 2.2 * k, Some(col), None);
            }
        }
        "armor" => {
            r(p, -9.0, -9.0, 18.0, 11.0, col);
            p.triangle(Vec2::new(x, y + 10.0 * k), Vec2::new(x - 9.0 * k, y + 2.0 * k), Vec2::new(x + 9.0 * k, y + 2.0 * k), col);
            r(p, -1.5, -6.0, 3.0, 10.0, dark);
        }
        "radio" => {
            r(p, -8.0, 0.0, 16.0, 9.0, col);
            r(p, 4.0, -11.0, 2.0, 11.0, col);
            p.arc(x + 5.0 * k, y - 11.0 * k, 4.0 * k, -2.4, -0.7, col, 1.5);
            p.arc(x + 5.0 * k, y - 11.0 * k, 7.0 * k, -2.4, -0.7, col, 1.5);
        }
        "engine" => {
            r(p, -9.0, -6.0, 14.0, 12.0, col);
            r(p, 5.0, -3.0, 5.0, 6.0, col);
            r(p, -7.0, -10.0, 3.0, 4.0, col);
            r(p, -2.0, -10.0, 3.0, 4.0, col);
            r(p, -6.0, -3.0, 8.0, 2.0, dark);
            r(p, -6.0, 1.0, 8.0, 2.0, dark);
        }
        "turret" => {
            p.rrect(x - 8.0 * k, y - 6.0 * k, 16.0 * k, 9.0 * k, 8.0 * k, Some(col), None);
            r(p, -10.0, 2.0, 20.0, 5.0, col);
            r(p, 4.0, -3.0, 9.0, 3.0, col);
        }
        "seats" => {
            for sx in [-7.0, 0.0, 7.0] {
                r(p, sx - 2.0, -9.0, 4.0, 4.0, col);
                r(p, sx - 3.0, -4.0, 6.0, 7.0, col);
            }
            r(p, -11.0, 4.0, 22.0, 4.0, col);
        }
        "coax" => {
            r(p, -11.0, -2.0, 18.0, 4.0, col);
            r(p, -11.0, -5.0, 6.0, 10.0, col);
            for i in [-3.0, 0.0, 3.0] {
                r(p, i, -4.0, 1.5, 8.0, col);
            }
            r(p, 7.0, -1.0, 5.0, 2.0, col);
        }
        "stab" => {
            p.circle(x, y, 9.0 * k, None, Some((col, 1.5)));
            p.rot_rect(x, y, 18.0 * k, 3.0 * k, 0.5, col);
            p.circle(x, y, 2.5 * k, Some(col), None);
        }
        _ => r(p, -8.0, -8.0, 16.0, 16.0, col),
    }
}

/// A squad's state on its sign over the field (design/loop.md §11: "morale e soppressione si mostrano sulla squadra,
/// con un'icona e una barra").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SignState {
    /// The living men's mean morale, each as a share of the most he comes back to, 0-1.
    pub morale: f32,
    /// One of them is shaken (under `shaken_at`).
    pub shaken: bool,
    /// The most suppressed man's meter, 0-1.
    pub sup: f32,
    /// He is suppressed (`SupCfg::suppressed`).
    pub suppressed: bool,
    /// He is pinned (`SupCfg::pinned`).
    pub pinned: bool,
}

/// Squad `q`'s [`SignState`]; `None` when nobody in it lives. A man whose morale the fight has not set yet (its most
/// still 0) counts whole and never shaken.
pub fn sign_state(q: &crate::systems::infantry::Squad, shaken_at: f32, sup: &crate::systems::ai::SupCfg) -> Option<SignState> {
    let men: Vec<&crate::systems::infantry::Soldier> = q.soldiers.iter().filter(|m| m.alive()).collect();
    if men.is_empty() {
        return None;
    }
    let set = |m: &&crate::systems::infantry::Soldier| m.morale_max > 0.0;
    let morale = men.iter().map(|m| if set(m) { (m.morale / m.morale_max).clamp(0.0, 1.0) } else { 1.0 }).sum::<f32>() / men.len() as f32;
    let shaken = men.iter().any(|m| set(m) && m.morale < shaken_at);
    let worst = men.iter().map(|m| m.sup).fold(0.0, f32::max);
    Some(SignState { morale, shaken, sup: (worst / 100.0).clamp(0.0, 1.0), suppressed: worst >= sup.suppressed, pinned: worst >= sup.pinned })
}

/// The man a squad's sign stands over, with his place: its first man on his feet (`None` when all are aboard or dead,
/// as the director's eye). The sign's foot is the point over his figure ([`super::unit_marks::Figure::head`]).
pub fn sign_man(q: &crate::systems::infantry::Squad) -> Option<(usize, &crate::systems::infantry::Soldier)> {
    q.soldiers.iter().enumerate().find(|(_, m)| m.afoot())
}

/// The sign's number box on the screen, its foot on `p` (the point over [`sign_man`]'s figure), lifted `b.pad` when
/// the men's own icons show under it (`lifted`).
pub fn sign_box(p: Vec2, b: &super::ui_layout::Bx, lifted: bool) -> Rect {
    let foot = p.y.round() - if lifted { b.pad } else { 0.0 };
    let x0 = p.x.round() - (b.w * 0.5).round();
    Rect::new(x0, foot - b.h, x0 + b.w, foot)
}

/// A squad's sign (a stand-in in the palette till the director draws one): its number `k` in a box framed in its
/// colour, filled with it when it is the squad chosen; the morale bar on the left (red once a man is shaken), the
/// suppression bar on the right (the cards' colours: suppressed, pinned), both filled from the foot like the cards'.
#[allow(clippy::too_many_arguments)]
fn draw_sign(p: &mut Paint, r: Rect, b: &super::ui_layout::Bx, col: Color, chosen: bool, k: usize, st: SignState, pal: &super::ui_layout::Pal) {
    let (x, y, w, h) = (r.min.x, r.min.y, r.width(), r.height());
    // a dark ground under the whole sign, a pixel round it, so it reads on sand and snow
    let bw = b.step;
    p.fill_rect(x - b.gap - bw - 1.0, y - 1.0, w + 2.0 * (b.gap + bw) + 2.0, h + 2.0, rgba(0, 0, 0, 0.75));
    if chosen {
        p.fill_rect(x, y, w, h, col);
    } else {
        for (fx, fy, fw, fh) in [(x, y, w, 1.0), (x, y + h - 1.0, w, 1.0), (x, y, 1.0, h), (x + w - 1.0, y, 1.0, h)] {
            p.fill_rect(fx, fy, fw, fh, col);
        }
    }
    let ink = if chosen { ink_on(col) } else { col };
    p.text_px(k.to_string(), x + w * 0.5, y + h * 0.5, b.size, ink, Align::Center);
    let bar = |p: &mut Paint, bx: f32, f: f32, c: Color| {
        let lit = (h * f.clamp(0.0, 1.0)).round();
        p.fill_rect(bx, y, bw, h - lit, pal.empty);
        p.fill_rect(bx, y + h - lit, bw, lit, c);
    };
    bar(p, x - b.gap - bw, st.morale, if st.shaken { pal.bad } else { pal.morale });
    bar(p, x + w + b.gap, st.sup, if st.pinned { pal.pinned } else { pal.suppressed });
}

/// The wedge toward a shooter on the screen: `dir` the shooter's bearing on the screen (from the tank, y down), `field`
/// the box it stays in; its tip on the box's edge where the ray from the box's middle along `dir` leaves it, pointing
/// out, `size` long and as wide. `None` for no bearing.
pub fn hit_wedge(dir: Vec2, field: Rect, size: f32) -> Option<[Vec2; 3]> {
    let d = dir.try_normalize()?;
    let (c, half) = (field.center(), field.half_size());
    let t = [(half.x, d.x), (half.y, d.y)].iter().filter(|(_, v)| v.abs() > 1e-6).map(|(h, v)| h / v.abs()).fold(f32::INFINITY, f32::min);
    let tip = c + d * t;
    let back = tip - d * size;
    let side = Vec2::new(-d.y, d.x) * size * 0.5;
    Some([tip, back + side, back - side])
}

/// Over the world: the squads' signs, the men's icons of the squad chosen (of all in the tactical pause), every unit's
/// health bar, the floating texts, the command mode's tint and frame, and the red edge when the tank is hit (js/hud.js
/// `drawHUD`, first part). The icons stand over each figure as drawn, the bars under it (unit_marks.rs; the director,
/// 2026-12-20: «SOPRA la testa … la barra della vita SOTTO al modello», ours and the tank's too).
#[allow(clippy::too_many_arguments)]
pub fn draw_world_marks(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
    lay: Res<super::ui_layout::UiLayout>,
    vt: Res<Time<Virtual>>,
    real: Res<Time<Real>>,
    (content, cat, lo): (Option<Res<Content>>, Option<Res<Catalog>>, Option<Res<Loadout>>),
    (inf, mission, fog): (Option<Res<Infantry>>, Option<Res<Mission>>, Option<Res<Fog>>),
    (fleet, battle, seen_vehs): (Option<Res<crate::horde::Fleet>>, Option<Res<crate::systems::combat::Battle>>, Option<Res<super::interface::SeenVehs>>),
    floats: Res<Floats>,
    watch: Res<HudWatch>,
    (run, link): RankSrc,
    tanks: Query<&Tank>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut seen: Local<Vec<Vec<bool>>>,
    (fig_size, vols, heal, enc, trs): (
        Option<Res<super::aids::BigFigures>>,
        Option<Res<super::unit_marks::Volumes>>,
        Option<Res<super::unit_marks::Healing>>,
        Option<Res<crate::campaign::encounters::Encounters>>,
        Option<Res<crate::systems::transport::Transports>>,
    ),
) -> Result<(), String> {
    if *screen != Screen::Play {
        return Ok(());
    }
    let Some((cam, gt)) = cams.iter().next() else { return Ok(()) };
    let s = paint.scale;
    let (w, h) = (paint.w, paint.h);
    let cmd = command_mode(&vt, *screen, mission.as_deref());
    let tank = tanks.single().ok();
    let mk = super::unit_marks::Marker::new(cam, gt, s, &cfg, vols.as_deref(), fig_size.as_deref(), lay.l.marks.gap);
    let gap = mk.gap;
    let mb = lay.l.marks;
    let now = real.elapsed_secs();
    let tended = |si: usize, mi: usize| heal.as_deref().is_some_and(|h| h.on(si, mi, now));
    if let Some(inf) = &inf {
        seen_men(&cfg, content.as_deref(), cat.as_deref(), lo.as_deref(), inf, fog.as_deref(), tank, &mut seen);
        // The men's own icons show over the squad chosen, and over every squad in the tactical pause; the other squads
        // wear one sign each (the director, 2026-12-17: fewer signs in a fight).
        let icons_on = |si: usize| cmd || inf.selected == Some(si);
        // the type's icon: the first of the man's row over his figure (super::unit_marks::Figure::row)
        let icon_box = |si: usize, mi: usize, m: &crate::systems::infantry::Soldier| mk.man(si, mi, m).map(|f| f.over(gap, mb.icon, mb.icon, 0.0));
        // all our symbols and signs, every squad's: one over another's is see-through whatever squad they are in
        let mut all_icons: Vec<Rect> = inf
            .squads
            .iter()
            .enumerate()
            .filter(|(si, q)| q.side == Side::Player && !q.ward && icons_on(*si))
            .flat_map(|(si, q)| q.soldiers.iter().enumerate().map(move |(mi, m)| (si, mi, m)))
            .filter(|(_, _, m)| m.alive())
            .filter_map(|(si, mi, m)| icon_box(si, mi, m))
            .collect();
        let sign_cfg = lay.l.sign;
        let signs: Vec<(usize, Rect)> = inf
            .squads
            .iter()
            .enumerate()
            .filter(|(_, q)| q.side == Side::Player && !q.ward)
            .filter_map(|(si, q)| sign_man(q).and_then(|(mi, m)| mk.man(si, mi, m)).map(|f| (si, sign_box(f.head(gap), &sign_cfg, icons_on(si)))))
            .collect();
        all_icons.extend(signs.iter().map(|(_, r)| *r));
        paint.marks.extend(all_icons.iter().copied());
        for &(si, r) in &signs {
            let sq = &inf.squads[si];
            let Some(st) = sign_state(sq, cfg.ai.morale.shaken, &cfg.ai.sup) else { continue };
            let k = inf.number(si);
            let heard = tank.is_none_or(|t| inf.in_radio(si, t.pos, &cfg.infantry));
            let col = if heard { lay.pal.squad(k - 1) } else { hex("#8a7a68") };
            draw_sign(&mut paint, r, &sign_cfg, col, inf.selected == Some(si), k, st, &lay.pal);
        }
        // every man's figure on the screen, for the symbols that lie over one
        let figures: Vec<Rect> = inf
            .squads
            .iter()
            .enumerate()
            .flat_map(|(qi, q)| q.soldiers.iter().enumerate().map(move |(mi, m)| (qi, mi, m)))
            .filter(|(_, _, m)| m.alive() && m.afoot())
            .filter_map(|(qi, mi, m)| mk.man(qi, mi, m).map(|f| f.rect()))
            .collect();
        for (si, sq) in inf.squads.iter().enumerate() {
            if sq.side == Side::Player && !sq.ward && !icons_on(si) {
                continue;
            }
            if sq.side != Side::Player {
                continue;
            }
            // the wards over their figures: a faction's people who do not fight their type's icon (the healer, the
            // merchant, the reader), a faction's militia its trade's (no icon for the faction: its clothes say it),
            // the green cross while one is tended; the refugees we escort a green dot (js missions.js escort `tags`)
            if sq.ward {
                let person = enc.as_deref().and_then(|e| e.people.iter().find(|(s, _)| *s == si)).and_then(|(_, f)| super::unit_marks::person_icon(f));
                for (mi, m) in sq.soldiers.iter().enumerate().filter(|(_, m)| m.alive() && m.afoot()) {
                    let Some(f) = mk.man(si, mi, m) else { continue };
                    let ty = person.or_else(|| sq.faction.as_ref().and_then(|_| cfg.role.get(m.role)).and_then(|r| super::unit_marks::type_icon(&r.id)));
                    let Some(ty) = ty else {
                        let p = f.head(gap);
                        paint.circle(p.x, p.y - 3.0, 3.0, Some(hex("#c8f07a")), None);
                        continue;
                    };
                    let row = super::unit_marks::row_of(&[super::unit_marks::Status::Type].into_iter().chain(tended(si, mi).then_some(super::unit_marks::Status::Healing)).collect::<Vec<_>>(), mb.row_max);
                    let rects = f.row(gap, mb.icon_gap, &vec![mb.icon; row.len()]);
                    super::unit_marks::draw_type(&mut paint, ty, rects[0], Color::WHITE);
                    if let Some(r) = rects.get(1) {
                        super::unit_marks::draw_icon(&mut paint, "in_cura", *r);
                    }
                }
                continue;
            }
            // each man's row over his figure as drawn, so it never covers him (the director, 2026-12-20: the type's icon
            // first, its states in a row on its right): the director's 16 px symbol (Units_Small, interface v01),
            // see-through where it lies over another man's figure or another symbol; «!» when he is shaken; his cover
            // shield last (aids.rs `draw_cover_shields` draws it in its slot)
            let icons: Vec<(usize, Vec<Rect>, Vec<super::unit_marks::Status>)> = sq
                .soldiers
                .iter()
                .enumerate()
                .filter(|(_, m)| m.alive())
                .filter_map(|(j, m)| {
                    let row = super::unit_marks::man_row(m, cfg.ai.morale.shaken, tended(si, j), cmd && cfg.aids.cover_shields && m.afoot() && m.held.is_none(), mb.row_max);
                    let rects = mk.man(si, j, m)?.row(gap, mb.icon_gap, &vec![mb.icon; row.len()]);
                    Some((j, rects, row))
                })
                .collect();
            for (j, rects, row) in &icons {
                let (j, r) = (*j, rects[0]);
                let m = &sq.soldiers[j];
                let role = cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str());
                let over = all_icons.iter().filter(|q| **q != r).any(|q| !r.intersect(*q).is_empty()) || figures.iter().any(|f| !r.intersect(*f).is_empty());
                let tint = Color::WHITE.with_alpha(if over { 0.35 } else { 1.0 });
                match super::unit_marks::type_icon(role) {
                    Some(t) => super::unit_marks::draw_type(&mut paint, t, r, tint),
                    None => unit_icon(&mut paint, role, r.center().x, r.center().y, 13.0, alpha(hex("#a8d870"), 0.9), alpha(sq_color(inf.number(si) - 1), 0.9), false),
                }
                if let Some(k) = row.iter().position(|s| *s == super::unit_marks::Status::Healing) {
                    super::unit_marks::draw_icon(&mut paint, "in_cura", rects[k]);
                }
                rank_pips(&mut paint, r.center().x, r.min.y - 3.0, soldier_rank(run.as_deref(), link.as_deref(), si, j), 0.85);
                // «!» in its slot, in pixels as the director's state icons are drawn (design/icone-unita-16.md: a 2 px
                // stem and a 2 x 2 dot, a black edge), orange, a stand-in till his 16 px icon
                if let Some(k) = row.iter().position(|s| *s == super::unit_marks::Status::Shaken) {
                    let (x, y) = (rects[k].center().x.round() - 1.0, rects[k].min.y + 2.0);
                    let (ink, edge) = (hex("#f0a040"), Color::BLACK);
                    paint.fill_rect(x - 1.0, y - 1.0, 4.0, 10.0, edge);
                    paint.fill_rect(x - 1.0, y + 10.0, 4.0, 4.0, edge);
                    paint.fill_rect(x, y, 2.0, 8.0, ink);
                    paint.fill_rect(x, y + 11.0, 2.0, 2.0, ink);
                }
            }
        }
        // The Horde's men in the tactical pause, as ours: each one seen his type's icon, the first of his row (his
        // band's sign and his radio follow it: ai_view.rs `draw_ai`)
        if cmd {
            for (si, sq) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider) {
                for (mi, m) in sq.soldiers.iter().enumerate() {
                    if !m.alive() || !m.afoot() || m.inside() || !seen.get(si).and_then(|v| v.get(mi)).copied().unwrap_or(true) {
                        continue;
                    }
                    let Some(t) = cfg.role.get(m.role).and_then(|r| super::unit_marks::type_icon(&r.id)) else { continue };
                    if let Some(f) = mk.man(si, mi, m) {
                        super::unit_marks::draw_type(&mut paint, t, f.over(gap, mb.icon, mb.icon, 0.0), Color::WHITE);
                    }
                }
            }
        }
        // Every man's health bar under his figure (the director, 2026-12-20: ours too): ours and the refugees, a
        // faction's men and every raider while seen, each on his feet and out of the buildings.
        for (si, sq) in inf.squads.iter().enumerate() {
            for (mi, m) in sq.soldiers.iter().enumerate() {
                if !m.alive() || !m.afoot() || m.inside() || !seen.get(si).and_then(|v| v.get(mi)).copied().unwrap_or(true) {
                    continue;
                }
                let Some(r) = mk.man(si, mi, m).map(|f| f.bar(gap, mb.man_bar.w, mb.man_bar.h)) else { continue };
                let col = if sq.side == Side::Raider { hex("#e0503a") } else { hex("#8fd86a") };
                paint.bar(r.min.x, r.min.y, r.width(), r.height(), m.hp / m.max_hp.max(1e-3), col, None);
            }
        }
        // The Horde's vehicles' bars under them (P15 (e), hud.js), each seen: the Chief's long one; a warlord's name
        // over his.
        if let Some(fleet) = &fleet {
            for v in fleet.vehs.iter().filter(|v| v.hit.alive() && seen_vehs.as_deref().is_none_or(|sv| sv.shows(v.d.id))) {
                let def = fleet.defs.get(v.kind);
                let big = def.is_some_and(|d| d.has("big_bar"));
                let feet = Vec3::new(v.d.pos.x, v.y, v.d.pos.y);
                let Some(f) = mk.veh(v.d.id, feet, def.map_or(1.5, |d| d.rad)) else { continue };
                let b = if big { mb.big_bar } else { mb.veh_bar };
                let r = f.bar(gap, b.w, b.h);
                // red, or green for one beside us (an allied Rats hull: unit_marks::fleet_foe)
                let col = super::unit_marks::bar_colour(super::unit_marks::fleet_foe(fleet, v));
                paint.bar(r.min.x, r.min.y, r.width(), r.height(), v.hit.hp / v.hit.max_hp.max(1e-3), col, None);
                // its type's icon over it (a warlord's the crown, a depot or the radio post none: unit_marks.rs
                // `veh_icon`), his name over the icon
                let ty = def.and_then(|d| super::unit_marks::veh_icon(&d.id, super::unit_marks::warlord(v.title.as_deref()), d.has("inert")));
                if let Some(ty) = ty {
                    super::unit_marks::draw_type(&mut paint, ty, f.over(gap, mb.icon, mb.icon, 0.0), Color::WHITE);
                }
                if let Some(t) = &v.title {
                    let p = f.head(gap);
                    paint.text(t.to_uppercase(), p.x, p.y - mb.icon - 8.0, 12.0, hex("#ff8a6a"), Align::Center);
                }
            }
        }
    }
    // Our transports, and the factions' while seen: their type's icon over them, their bar under them, green.
    if let Some(trs) = trs.as_deref() {
        for v in trs.list.iter().filter(|v| v.hit.alive() && seen_vehs.as_deref().is_none_or(|sv| sv.shows_transport(v))) {
            let def = trs.defs.get(v.kind);
            let feet = Vec3::new(v.d.pos.x, v.y, v.d.pos.y);
            let Some(f) = mk.transport(v.d.id, feet, def.map_or(2.0, |d| d.rad)) else { continue };
            if let Some(ty) = def.and_then(|d| super::unit_marks::type_icon(&d.id)) {
                super::unit_marks::draw_type(&mut paint, ty, f.over(gap, mb.icon, mb.icon, 0.0), Color::WHITE);
            }
            let r = f.bar(gap, mb.veh_bar.w, mb.veh_bar.h);
            // (a trailer has its tractor's life: one bar for the two)
            if v.towed_by.is_none() {
                paint.bar(r.min.x, r.min.y, r.width(), r.height(), v.hit.hp / v.hit.max_hp.max(1e-3), super::unit_marks::bar_colour(false), None);
            }
        }
    }
    // Our tank's bar under it (the director, 2026-12-20: «e al carro del giocatore»); no icon over it (design/
    // icone-unita-16.md 6).
    if let (Some(b), Some(t)) = (battle.as_deref(), tank)
        && b.tank_hp > 0.0
    {
        let feet = Vec3::new(t.pos.x, t.y, t.pos.y);
        if let Some(f) = mk.tank(feet, cfg.tank.half_length_m) {
            let r = f.bar(gap, mb.tank_bar.w, mb.tank_bar.h);
            paint.bar(r.min.x, r.min.y, r.width(), r.height(), b.tank_hp / b.tank_max.max(1e-3), hex("#8fd86a"), None);
        }
    }
    for f in &floats.0 {
        let Some(p) = to_screen(cam, gt, f.at + Vec3::Y * f.t * 1.5, s) else { continue };
        paint.text(f.s.clone(), p.x, p.y, 16.0, alpha(f.col, (1.0 - f.t / 1.6).max(0.0)), Align::Center);
    }
    if cmd {
        paint.fill_rect(0.0, 0.0, w, h, rgba(10, 22, 34, 0.22));
        paint.stroke_rect(2.0, 2.0, w - 4.0, h - 4.0, rgba(255, 210, 122, 0.55), 4.0);
    }
    // The tank hit: a red wedge on the field's edge toward the shooter, `hit_s` of the fight, fading (the director,
    // 2026-12-17: where the hit came from)
    if let (Some(b), Some(t)) = (battle.as_deref(), tank)
        && let Some((from, at)) = b.tank_hit_from
        && b.t - at < lay.l.hit_s
    {
        let k = (1.0 - (b.t - at) / lay.l.hit_s.max(1e-3)).clamp(0.0, 1.0);
        let base = Vec3::new(t.pos.x, t.y + 1.0, t.pos.y);
        let toward = (from - t.pos).normalize_or_zero();
        let hb = &lay.l.hit;
        if let (Some(p0), Some(p1)) = (to_screen(cam, gt, base, s), to_screen(cam, gt, base + Vec3::new(toward.x, 0.0, toward.y) * 5.0, s))
            && let Some([a, b2, c]) = hit_wedge(p1 - p0, Rect::new(hb.x, hb.y, w - hb.x, h - hb.pad), hb.size)
        {
            paint.triangle(a, b2, c, rgba(230, 30, 20, 0.9 * k));
        }
    }
    // The tank hit: the window's edge reddens and fades in 0.4 s (a ring of bands standing in for the radial gradient).
    let hurt = (1.0 - (real.elapsed_secs() - watch.hurt_t) * 2.5).max(0.0);
    if hurt > 0.0 && watch.hp.is_some() {
        for i in 0..8 {
            let k = 1.0 - i as f32 / 8.0;
            let b = i as f32 * 14.0;
            paint.stroke_rect(b + 7.0, b + 7.0, w - 2.0 * b - 14.0, h - 2.0 * b - 14.0, rgba(160, 20, 10, 0.45 * hurt * k * k), 14.0);
        }
    }
    Ok(())
}

/// js/hud.js `drawArmor` (iteration 195): our tank's state, always on show: the hull from above with its tracks,
/// engine and gun coloured by their state (green whole, yellow damaged or jammed, red broken), the part just hit
/// blinking; beside it one line a part with what is wrong and the seconds to the repair (`own_damage.rs`).
pub fn draw_armor(p: &mut Paint, x: f32, y: f32, tank: &Tank, mm: Option<(f32, f32)>, seats: u32, own: Option<&crate::systems::own_damage::OwnDamage>, aboard: usize) {
    use crate::systems::armour::Comp;
    let (w, hh) = (196.0, 128.0);
    p.panel(x, y, w, hh);
    p.text("STATO CARRO", x + w / 2.0, y + 14.0, 11.0, hc::DIM, Align::Center);
    let (ok, dmg, bad) = (hex("#8fd86a"), hex("#f2d04a"), hex("#e0503a"));
    let c = own.map(|o| o.comps).unwrap_or_default();
    let (now, engine_k) = own.map_or((0.0, 0.4), |o| (o.t, o.arm.engine_k));
    let track_bad = c.tracks > 0 && now < c.tracks_t;
    let gun_jam = c.gun == 1 && now < c.gun_t;
    let col_track = if track_bad { bad } else { ok };
    let col_engine = match c.engine {
        0 => ok,
        1 => dmg,
        _ => bad,
    };
    let col_gun = if c.gun >= 2 { bad } else if gun_jam { dmg } else { ok };
    // the part just hit blinks white for 1.2 s
    let recent = c.hit.filter(|(_, t)| now - t < 1.2 && (now * 8.0).floor() as i32 % 2 == 0).map(|h| h.0);
    let blink = |part: Comp, col: Color| if recent == Some(part) { Color::WHITE } else { col };
    let (cx, cy, hw, hh2) = (x + 40.0, y + 66.0, 13.0, 24.0);
    p.fill_rect(cx - hw, cy - hh2, hw * 2.0, hh2 * 2.0, hex("#2a2420"));
    p.fill_rect(cx - hw, cy - hh2 - 3.0, hw * 2.0, 4.0, hex("#6b6152"));
    p.fill_rect(cx - hw, cy + hh2 - 1.0, hw * 2.0, 4.0, hex("#6b6152"));
    p.fill_rect(cx - hw - 6.0, cy - hh2, 5.0, hh2 * 2.0, blink(Comp::Tracks, col_track));
    p.fill_rect(cx + hw + 1.0, cy - hh2, 5.0, hh2 * 2.0, blink(Comp::Tracks, col_track));
    p.fill_rect(cx - hw + 4.0, cy + hh2 - 13.0, hw * 2.0 - 8.0, 9.0, blink(Comp::Engine, col_engine));
    // The turret and gun, turned as they are on the hull.
    let a = ang_diff(tank.heading, tank.turret_yaw);
    let th = -a;
    let rot = |v: Vec2| Vec2::new(v.x * th.cos() - v.y * th.sin(), v.x * th.sin() + v.y * th.cos());
    let o = Vec2::new(cx, cy - 3.0);
    p.rot_rect(o.x, o.y, 14.0, 14.0, th, hex("#6f7f47"));
    let g = o + rot(Vec2::new(0.0, -15.5));
    p.rot_rect(g.x, g.y, 3.0, 19.0, th, blink(Comp::Gun, col_gun));
    if let Some((f, r)) = mm {
        p.text(format!("{f:.0} mm"), cx, y + 30.0, 10.0, hex("#b9f59a"), Align::Center);
        p.text(format!("{r:.0} mm"), cx, y + hh - 12.0, 10.0, hex("#f0a070"), Align::Center);
    }
    // one line a part: what is wrong, and the seconds left
    let left = |t: f32| format!("{} s", (t - now).ceil().max(0.0));
    let crew = |lv: u8| match lv {
        0 => ("ok".to_owned(), ok),
        1 => ("FERITO".to_owned(), dmg),
        _ => ("GRAVE".to_owned(), bad),
    };
    let mut rows: Vec<(&str, String, Color, Comp)> = vec![
        ("Cingoli", if track_bad { format!("ROTTO, piano {}", left(c.tracks_t)) } else { "ok".into() }, col_track, Comp::Tracks),
        (
            "Motore",
            match c.engine {
                0 => "ok".into(),
                1 => format!("COLPITO, -{:.0}%", (1.0 - engine_k) * 100.0),
                _ => "DISTRUTTO".into(),
            },
            col_engine,
            Comp::Engine,
        ),
        ("Cannone", if c.gun >= 2 { "DISTRUTTO".into() } else if gun_jam { format!("INCEPPATO {}", left(c.gun_t)) } else { "ok".into() }, col_gun, Comp::Gun),
    ];
    for (name, lv, part) in [("Pilota", c.driver, Comp::Driver), ("Cannoniere", c.gunner, Comp::Gunner), ("Capocarro", c.commander, Comp::Commander)] {
        let (st, col) = crew(lv);
        rows.push((name, st, col, part));
    }
    if c.burning(now) {
        rows.push(("Fuoco", format!("IN FIAMME {}", left(c.burn_t)), bad, Comp::Fuel));
    }
    let mut ry = y + 32.0;
    for (name, st, col, part) in rows {
        p.text(name, x + 78.0, ry, 10.0, if recent == Some(part) { Color::WHITE } else { hc::DIM }, Align::Left);
        p.text(st, x + w - 8.0, ry, 10.0, col, Align::Right);
        ry += 14.0;
    }
    if seats > 0 {
        p.text(format!("Posti {aboard}/{seats}"), x + 78.0, ry, 10.0, hc::DIM, Align::Left);
    }
}

/// The heavy weapon, its rules and our tank's components, for the panels.
type TankParts<'w> = (Option<Res<'w, crate::systems::heavy::Heavy>>, Option<Res<'w, crate::systems::heavy::HeavyCfg>>, Option<Res<'w, crate::systems::own_damage::OwnDamage>>, Option<ResMut<'w, crate::systems::active::Actives>>);

/// The Desert Rats' hulls' parts the tank's block shows: the mech's right arm and Jump Jets, the modular tank's robot
/// arm, the drone and the turrets (their systems' state).
type RatsParts<'w> = (
    Option<Res<'w, crate::systems::mech::MechArms>>,
    Option<Res<'w, crate::systems::arsenal::Arsenal>>,
    Option<Res<'w, crate::systems::drone::Drones>>,
    Option<Res<'w, crate::systems::auto_turret::Turrets>>,
);

/// How far one row of the tank's block is from the next (interface v01: the loading bar's row at 60, the systems' at
/// 94, each 26 to 38 high).
pub const TANK_ROW: f32 = 32.0;

/// How far the tank's block's last row (the formation, the pace, the systems) goes down: a row more on a hull carrying
/// more than one main weapon, for the mech's right arm or the modular tank's three weapons; 0 on the others, whose
/// block stays as drawn.
///
/// ```
/// use rustline::{presentation::hud::{TANK_ROW, tank_row_dy}, systems::loadout::Catalog};
/// assert_eq!(tank_row_dy(&Catalog::default()), 0.0);
/// assert_eq!(tank_row_dy(&Catalog { extra_max: 2, ..Default::default() }), TANK_ROW);
/// ```
pub fn tank_row_dy(cat: &Catalog) -> f32 {
    if cat.extra_max > 0 { TANK_ROW } else { 0.0 }
}

/// A weapon's tag in the small boxes of the tank's block: its calibre (75, 105), or a few letters where the calibre does
/// not tell it (the Super Gatling, the grenade and rocket launchers) or there is none (the heavy weapons).
///
/// ```
/// use rustline::presentation::hud::weapon_tag;
/// assert_eq!(weapon_tag("c105", "shell", 105.0), "105");
/// assert_eq!(weapon_tag("gat40", "shell", 40.0), "G40");
/// assert_eq!(weapon_tag("railgun", "rail", 0.0), "RAIL");
/// ```
pub fn weapon_tag(id: &str, kind: &str, calibre: f32) -> String {
    let by_id = match id {
        "gat40" => "G40",
        "gl" => "GL",
        "rl" => "RL",
        _ => "",
    };
    if !by_id.is_empty() {
        return by_id.into();
    }
    if kind == "shell" && calibre > 0.0 {
        return format!("{calibre:.0}");
    }
    match kind {
        "flame" => "FIAM",
        "rail" => "RAIL",
        "laser" => "LAS",
        "howitzer" => "OBI",
        "salvo" => "MLRS",
        "mortar" => "MORT",
        "mines" => "MINE",
        "wire" => "FILO",
        "seeker" => "CERC",
        "arc" => "ARCO",
        "gas" => "GAS",
        _ => "?",
    }
    .into()
}

/// A heavy weapon's state on an arm's row, in the director's pixel letters, where the rounds' boxes are on a gun: its
/// words (crate::systems::heavy::hud_line: charge, heat, battery, rockets, fuel, missiles, wire) in their colour and,
/// when it has one, its bar at the row's right end. The same for the tank's weapon (the mech's left arm) and the mech's
/// right one (the coordinator, 2026-12-24: «stessa barra, stesso testo, nello stile pixel v01»).
fn heavy_row(p: &mut Paint, line: (String, &'static str, Option<f32>, &'static str), dy: f32, tip: &str) {
    let v = super::v01::layout();
    let [ax, ay, aw, ah] = v.pieces["AMMO"];
    let (mut words, col, f, bc) = line;
    let bar_w = 60.0;
    let room = aw - 8.0 - if f.is_some() { bar_w + 8.0 } else { 0.0 };
    // too long: first the words in brackets go (the tooltip keeps them), then whole words, never half a word
    if Paint::measure_px(&words, 14.0) > room {
        if let Some(i) = words.find(" (") {
            words.truncate(i);
        }
    }
    while Paint::measure_px(&words, 14.0) > room {
        match words.trim_end().rfind(' ') {
            Some(i) => words.truncate(i),
            None => {
                words.pop();
            }
        }
    }
    p.ink_text(words.trim_end().to_string(), ax + 4.0, ay + 4.0 + dy, hex(col), Align::Left);
    if let Some(f) = f {
        let (bx, by) = (ax + aw - bar_w - 4.0, ay + 5.0 + dy);
        p.fill_rect(bx, by, bar_w, 10.0, Color::WHITE);
        p.fill_rect(bx + 1.0, by + 1.0, bar_w - 2.0, 8.0, Color::BLACK);
        p.fill_rect(bx + 2.0, by + 2.0, ((bar_w - 4.0) * f.clamp(0.0, 1.0)).round(), 6.0, hex(bc));
    }
    p.command(ax, ay + dy, aw, ah, tip.to_string());
}

/// The letter of an arm on its loading bar's left end (S the left, fired with the left button; D the right), white on
/// black.
fn arm_letter(p: &mut Paint, letter: &str, x: f32, y: f32, h: f32) {
    p.fill_rect(x, y, 13.0, h, Color::BLACK);
    p.ink_text(letter, x + 2.0, y, Color::WHITE, Align::Left);
}

/// The mech's right arm on the row under the left's, drawn as the left's (design/ratti-nuove-unita.md §1.1): its reload
/// in the director's loading bar, its heat a thin line at the bar's foot, its rounds in the four boxes; the letters S and
/// D on the two bars say which arm each is. A box clicked is the kind the right arm loads (`pick`).
fn draw_right_arm(p: &mut Paint, pal: &super::ui_layout::Pal, arms: &crate::systems::mech::MechArms, hcfg: Option<&crate::systems::heavy::HeavyCfg>, dy: f32, pick: &mut Option<usize>) {
    let v = super::v01::layout();
    let [ix, iy, iw, ih] = v.slots.reload_fill;
    arm_letter(p, "S", ix, iy, ih);
    let [lx, ly, lw, lh] = v.pieces["LOADING_AMMO"];
    p.piece_at("LOADING_AMMO", lx, ly + dy, Color::WHITE);
    let (Some(g), Some(c)) = (arms.gun.as_ref(), arms.cfg.as_ref()) else {
        p.command(lx, ly + dy, lw, lh, "Braccio destro (clic destro): nessuna arma");
        return;
    };
    let iy = iy + dy;
    if g.reload > 0.0 {
        let rk = 1.0 - (g.reload / c.gun.reload_s.max(0.01)).clamp(0.0, 1.0);
        p.fill_rect(ix, iy, iw, ih, pal.bg);
        p.fill_rect(ix, iy, (iw * rk).round(), ih, pal.dim);
    } else if let Some(sh) = c.shell.get(g.loaded) {
        p.fill_rect(ix, iy, iw, ih, pal.shell(&sh.id));
    }
    let own = &c.gun.own;
    if own.heat_s > 0.0 && g.heat > 0.0 {
        p.fill_rect(ix, iy + ih - 2.0, (iw * (g.heat / own.heat_s).clamp(0.0, 1.0)).round(), 2.0, if g.lock > 0.0 { pal.bad } else { pal.level });
    }
    arm_letter(p, "D", ix, iy, ih);
    p.command(lx, ly + dy, lw, lh, if g.reload > 0.0 { "Braccio destro (clic destro): in ricarica" } else { "Braccio destro (clic destro): carico" });
    // a heavy weapon on the right arm (crate::systems::arm_heavy): its own state, drawn as the left arm's
    if arms.kind.is_some() {
        if let Some(mut line) = hcfg.and_then(|hc| crate::systems::heavy::hud_line(&arms.heavy, hc, g.reload)) {
            // the gas cannon's key is this arm's
            line.0 = line.0.replace("Tab:", &format!("{RIGHT_ROUND_KEY}:"));
            let tip = format!("Braccio destro (clic destro): {}", line.0);
            heavy_row(p, line, dy, &tip);
        }
        return;
    }
    if let Some(i) = rounds_row(p, pal, &c.shell, g, c.gun.counted(), dy, "Braccio destro, ", RIGHT_ROUND_KEY) {
        *pick = Some(i);
    }
}

/// The key of the mech's right arm's next round (tank_view.rs `read_controls`), as the boxes' tooltips say it.
const RIGHT_ROUND_KEY: &str = "Maiusc+Tab";

/// A gun's rounds in the director's four boxes (interface v01), `dy` under the drawn row: the loaded one filled with its
/// colour, the letters black and the count on black; the others framed in theirs; grey when spent. With no round limit
/// (`counted` false: the director's trial) the box says the kind, no count. `who` begins the tooltip (the mech's arm),
/// `key` is the key of the next kind. Returns the kind whose box was clicked; the click is the box's alone.
#[allow(clippy::too_many_arguments)]
pub fn rounds_row(p: &mut Paint, pal: &super::ui_layout::Pal, shells: &[crate::content::shells::ShellDef], gun: &Gun, counted: bool, dy: f32, who: &str, key: &str) -> Option<usize> {
    let v = super::v01::layout();
    let left = |i: usize| gun.ammo.get(i).copied().unwrap_or(0);
    let kinds: Vec<usize> = (0..shells.len()).filter(|&i| left(i) > 0 || gun.loaded == i || shells[i].id != "inc").take(ftl::ROUNDS).collect();
    let mut chosen = None;
    for (j, &i) in kinds.iter().enumerate() {
        let (Some(off), Some(on)) = (v.slots.ammo.get(j), v.slots.ammo_selected.get(j)) else { break };
        let (sh, n) = (&shells[i], left(i));
        let col = if n > 0 { pal.shell(&sh.id) } else { pal.dim };
        let (name, slot, ink) = if gun.loaded == i { (format!("AMMO_SELECTED_{j}"), on, Color::BLACK) } else { (format!("AMMO_{j}"), off, col) };
        let [px, py, ..] = v.pieces[&name];
        p.piece_at(&name, px, py + dy, col);
        p.ink_text(round_tag(shells, i), slot.tag[0], slot.tag[1] + dy, ink, Align::Left);
        let [cx, cy, cw, ch] = slot.frame;
        let cy = cy + dy;
        let mut what = format!("{who}{}", sh.name);
        if counted {
            p.ink_text(n.to_string(), slot.num[0] + slot.num[2] - 1.0, slot.num[1] + dy, if n > 0 { pal.text } else { pal.dim }, Align::Right);
            what = format!("{what}: {n} colpi");
        }
        p.command(cx, cy, cw, ch, format!("{what}. Clic per caricarlo, {key} per il successivo"));
        if p.hover(cx, cy, cw, ch) && p.click {
            p.click = false;
            chosen = Some(i);
        }
    }
    chosen
}

/// The modular tank's three weapons on the row under the gun's (design/ratti-nuove-unita.md §1.3): the robot arm in the
/// director's loading bar (its swap, 3 s, filling yellow; its key getting ready again, 10 s, grey; full yellow when its
/// key would take the next weapon), then the three weapons framed: the one in use in white, the next in yellow.
#[allow(clippy::too_many_arguments)]
fn draw_reserves(p: &mut Paint, pal: &super::ui_layout::Pal, cat: &Catalog, lo: &Loadout, ars: Option<&crate::systems::arsenal::Arsenal>, actives: Option<&crate::systems::active::Actives>, hcfg: Option<&crate::systems::heavy::HeavyCfg>, dy: f32) {
    use super::tankscreen::{slot_label, slot_weapon, weapon_slots};
    let v = super::v01::layout();
    let [lx, ly, lw, lh] = v.pieces["LOADING_AMMO"];
    p.piece_at("LOADING_AMMO", lx, ly + dy, Color::WHITE);
    let [ix, iy, iw, ih] = v.slots.reload_fill;
    let iy = iy + dy;
    let name = |id: &str| cat.weapon(id).map_or_else(|| id.to_string(), |w| w.name.clone());
    let swap = ars.and_then(|a| a.swap_state());
    let cd = cat.system("robot_arm").map_or(0.0, |s| s.cd);
    let wait = actives.map_or(0.0, |a| a.wait("robot_arm"));
    p.fill_rect(ix, iy, iw, ih, pal.bg);
    let tip = if let Some(s) = &swap {
        p.fill_rect(ix, iy, (iw * s.frac.clamp(0.0, 1.0)).round(), ih, pal.xp);
        format!("Braccio robotizzato: cambia {} con {}", name(&s.from), name(&s.to))
    } else if lo.extra.is_empty() {
        "Braccio robotizzato: nessuna arma di riserva, si montano nel menu K".to_string()
    } else if wait > 0.0 && cd > 0.0 {
        p.fill_rect(ix, iy, (iw * (1.0 - wait / cd).clamp(0.0, 1.0)).round(), ih, pal.dim);
        format!("Braccio robotizzato: di nuovo pronto fra {wait:.0} s")
    } else {
        p.fill_rect(ix, iy, iw, ih, pal.xp);
        "Braccio robotizzato pronto: il suo tasto prende la prossima arma".to_string()
    };
    p.command(lx, ly + dy, lw, lh, tip);
    for j in 0..weapon_slots(cat).min(v.slots.ammo.len()) {
        let Some(off) = v.slots.ammo.get(j) else { break };
        let w = slot_weapon(lo, j).and_then(|id| cat.weapon(id));
        let col = match (j, w.is_some()) {
            (_, false) => pal.empty,
            (0, _) => pal.text,
            (1, _) => pal.xp,
            _ => pal.dim,
        };
        // framed, all three: a filled box keeps its right end black for a count, where a three-figure calibre (105)
        // would be cut; the one in use in white, the next in yellow, the last in grey
        let piece = format!("AMMO_{j}");
        let (slot, ink) = (off, col);
        let [px, py, ..] = v.pieces[&piece];
        p.piece_at(&piece, px, py + dy, col);
        let tag = w.map_or_else(|| "-".to_string(), |w| weapon_tag(&w.id, &w.kind, w.calibre_mm));
        p.ink_text(tag, slot.tag[0], slot.tag[1] + dy, ink, Align::Left);
        let [cx, cy, cw, ch] = slot.frame;
        // a reserve keeps its state on the rack (crate::systems::arsenal): its heat, a heavy weapon's charge or fuel,
        // its reload, as a line at the box's foot
        if j > 0
            && let (Some(w), Some(a)) = (w, ars)
            && let Some((k, c)) = reserve_state(a, hcfg, w, pal)
        {
            p.fill_rect(cx + 3.0, cy + dy + ch - 4.0, ((cw - 6.0) * k.clamp(0.0, 1.0)).round(), 2.0, c);
        }
        let what = w.map_or_else(|| "vuota (si monta nel menu K)".to_string(), |w| w.name.clone());
        let next = if j == 1 && w.is_some() { " · la prossima" } else { "" };
        p.command(cx, cy + dy, cw, ch, format!("{}: {what}{next}", slot_label(cat, j)));
    }
}

/// A weapon in reserve's state as the rack keeps it, for the line at its box's foot: its heat (red once it locks), a
/// heavy weapon's charge, fuel or pod (crate::systems::heavy::hud_line's bar), or how far its reload had gone; `None`
/// for a weapon fresh and ready (never used in the sector).
fn reserve_state(a: &crate::systems::arsenal::Arsenal, hcfg: Option<&crate::systems::heavy::HeavyCfg>, w: &crate::systems::loadout::WeaponDef, pal: &super::ui_layout::Pal) -> Option<(f32, Color)> {
    let gun = a.stash.peek(&w.id);
    if let Some(g) = gun
        && w.own.heat_s > 0.0
        && g.heat > 0.0
    {
        return Some((g.heat / w.own.heat_s, if g.lock > 0.0 { pal.bad } else { pal.level }));
    }
    if let (Some(h), Some(hc)) = (a.heavy.get(&w.id), hcfg)
        && let Some((_, _, Some(f), bc)) = crate::systems::heavy::hud_line(h, hc, gun.map_or(0.0, |g| g.reload))
    {
        return Some((f, hex(bc)));
    }
    gun.filter(|g| g.reload > 0.0 && w.reload_s > 0.0).map(|g| (1.0 - g.reload / w.reload_s, pal.dim))
}

/// Whether an active system is at work now, past its key (design/ratti-nuove-unita.md §3): armed for its point, the
/// Unità medica on, the pulse shield standing, the drone flying, a turret standing, the mech in the air, the robot arm
/// swapping.
fn system_on(id: &str, a: Option<&crate::systems::active::Actives>, arms: Option<&crate::systems::mech::MechArms>, ars: Option<&crate::systems::arsenal::Arsenal>, drones: Option<&crate::systems::drone::Drones>, turrets: Option<&crate::systems::auto_turret::Turrets>) -> bool {
    let armed = a.is_some_and(|a| a.armed.as_ref().is_some_and(|x| x.0 == id) || (id == "medbay" && a.medbay_on));
    armed
        || match id {
            "pulse_shield" => a.is_some_and(|a| a.shield_until > a.t),
            "scout_drone" => drones.is_some_and(|d| d.drone.is_some()),
            "auto_turret" => turrets.is_some_and(|t| t.list.iter().any(|x| x.alive())),
            "jump_jets" => arms.is_some_and(|m| m.jump.is_some()),
            "robot_arm" => ars.is_some_and(|r| r.swap.is_some()),
            _ => false,
        }
}
/// The tank's panel, the STATO CARRO panel and the mode tag (js/hud.js `drawHUD`, the panels).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn draw_panels(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
    vt: Res<Time<Virtual>>,
    (cat, lo, link, scrap, cones): (Option<Res<Catalog>>, Option<Res<Loadout>>, Option<Res<super::interface::LoadoutLink>>, Option<Res<Scrap>>, Option<Res<super::notice_view::ShowCones>>),
    battle: Option<Res<Battle>>,
    mission: Option<Res<Mission>>,
    mut controls: ResMut<PlayerControls>,
    mut ui: ResMut<UiState>,
    tanks: Query<(&Tank, &Gun, Option<&Sight>)>,
    enc: Option<Res<crate::campaign::encounters::Encounters>>,
    (heavy, hcfg, _, mut actives): TankParts,
    lay: Res<super::ui_layout::UiLayout>,
    (arms, ars, drones, turrets): RatsParts,
) -> Result<(), String> {
    if *screen != Screen::Play {
        return Ok(());
    }
    let Ok((_, gun, _)) = tanks.single() else { return Ok(()) };
    let (Some(cat), Some(lo)) = (cat, lo) else { return Ok(()) };
    let base = link.as_ref().map_or_else(|| Base::from_config(&cfg), |l| l.base);
    let st = lo.stats(&base, &cat);
    let cmd = command_mode(&vt, *screen, mission.as_deref());
    let p = &mut *paint;
    // the tank's block, top left (the director's four blocks, 2026-12-17: paint.rs `Zone`)
    p.zone(Zone::Tank);
    // The tank's rows (the director's drawing, Interface.aseprite; the numbers in config/interfaccia.json): the
    // integrity, the scrap (it opens the tank's screen) and the options; the reload and up to four rounds; the pace and
    // the formation; the systems, if any.
    let (t, pal) = (&lay.l.tank, &lay.pal);
    let (hp, max) = battle.as_ref().map_or((st.live.hp, st.live.hp), |b| (b.tank_hp, b.tank_max));
    let k = hp / max.max(1.0);
    // the integrity: the director's bar (interface v01), its segments lit left to right, red when low
    let v = super::v01::layout();
    p.piece("TANK_HEALT_BAR", Color::WHITE);
    let segs = &v.slots.health_segs;
    let lit = super::v01::lit_segments(k, segs.len());
    let low = k <= cfg.hud.low_k;
    for (i, s) in segs.iter().enumerate() {
        if i >= lit {
            p.fill_rect(s[0], s[1], s[2], s[3], pal.empty);
        } else if low {
            p.fill_rect(s[0], s[1], s[2], s[3], pal.bad);
        }
    }
    let [ix0, iy0, iw0, ih0] = v.pieces["TANK_HEALT_BAR"];
    p.command(ix0, iy0, iw0, ih0, format!("Salute del carro: {:.0} su {:.0}", hp.max(0.0), max));
    // interface v03 (design/interfaccia-v01.md section 6): the workshop's button, gear and scrap (K), and the
    // settings' wrench (Esc), where the director drew them
    let ws = &v.slots.workshop;
    p.piece("WORKSHOP_BUTTON", Color::WHITE);
    p.ink_text(scrap.map_or(0, |s| s.0).to_string(), ws.num[0] + ws.num[2] - 1.0, ws.num[1], Color::BLACK, Align::Right);
    let [bx, by, bw, bh] = ws.scrap;
    p.solid(bx, by, bw, bh);
    p.command(bx, by, bw, bh, "Officina: rottami, riparazioni e modifiche del carro (K)");
    if p.hover(bx, by, bw, bh) && p.click {
        p.click = false;
        ui.want_tank = true;
    }
    // the view's block, top right: the settings, the cones, the view's turns
    p.zone(Zone::View);
    p.piece("SETTINGS_BUTTON", Color::WHITE);
    let [bx, by, bw, bh] = ws.menu;
    p.solid(bx, by, bw, bh);
    p.command(bx, by, bw, bh, "Menu del gioco: impostazioni, salva ed esci (Esc). Tieni premuto Alt per vedere i tasti");
    if p.hover(bx, by, bw, bh) && p.click {
        p.click = false;
        ui.want_pause = true;
    }
    // the raiders' cones (T), the second state struck out; the view turned a quarter (Q counter-clockwise, E
    // clockwise: the director swapped the icons, the keys kept)
    let on = cones.as_deref().is_none_or(|c| c.0);
    if super::v03::state_button(p, "CONES", 2, usize::from(!on), 0.0, 0.0, Color::WHITE, if on { "Solo i coni di chi ci nota (T)" } else { "Tutti i coni visivi (T)" }).is_some() {
        ui.want_cones = true;
    }
    for (sprite, at, turn, tip) in [("ROT_CCW", "ROT_CW", -1, "Ruota la vista in senso antiorario (Q)"), ("ROT_CW", "ROT_CCW", 1, "Ruota la vista in senso orario (E)")] {
        if super::v03::button_at(p, sprite, at, tip) {
            ui.turn += turn;
        }
    }
    p.zone(Zone::Tank);
    // the reload: a bar filling in the white frame, the coax's heat a thin line at its foot
    let reload = cfg.gun.reload_s;
    let rk = if gun.reload > 0.0 { 1.0 - gun.reload / reload } else { 1.0 };
    let (ht, jam) = battle.as_deref().map_or((0.0, false), |b| (b.coax_heat, b.coax_jam));
    // the director's loading bar (interface v01): grey filling while reloading; loaded, full in the loaded round's
    // colour, not the drawing's green, that read as a second health bar (legibility test of 2026-12-15)
    p.piece("LOADING_AMMO", Color::WHITE);
    let [ix, iy, iw, ih] = v.slots.reload_fill;
    if gun.reload > 0.0 {
        p.fill_rect(ix, iy, iw, ih, pal.bg);
        p.fill_rect(ix, iy, (iw * rk).round(), ih, pal.dim);
    } else if let Some(sh) = cfg.shell.get(gun.loaded) {
        p.fill_rect(ix, iy, iw, ih, pal.shell(&sh.id));
    }
    if ht > 0.0 {
        p.fill_rect(ix, iy + ih - 2.0, (iw * ht).round(), 2.0, if jam { pal.bad } else { pal.level });
    }
    let [rx, ry, rw, rh] = v.pieces["LOADING_AMMO"];
    p.command(rx, ry, rw, rh, if gun.reload > 0.0 { "Cannone in ricarica" } else { "Cannone carico" });
    // A heavy weapon: its charge, heat, battery or rockets (js/systems/heavyweapons.js `heavyHudLine`) in place of the
    // rounds; else the rounds, up to four kinds: the loaded one filled with its colour (Tab changes it).
    let heavy_line = heavy.as_deref().zip(hcfg.as_deref()).filter(|(h, _)| h.kind.is_some()).and_then(|(h, c)| crate::systems::heavy::hud_line(h, c, gun.reload));
    if let Some(line) = heavy_line {
        let tip = format!("{}: {}", if cat.hull_arms { "Braccio sinistro (clic sinistro)" } else { "Arma pesante" }, line.0);
        heavy_row(p, line, 0.0, &tip);
    } else {
        // the director's four boxes (interface v01), each in its round's colour; a click loads it, Tab the next
        let who = if cat.hull_arms { "Braccio sinistro, " } else { "" };
        if let Some(i) = rounds_row(p, pal, &cfg.shell, gun, cfg.gun.counted(), 0.0, who, "Tab") {
            controls.pick = Some(i);
        }
    }
    // the Desert Rats' hulls carrying more main weapons: a row more under the gun's, and the last row lower
    let dy = tank_row_dy(&cat);
    if cat.hull_arms {
        if let Some(a) = arms.as_deref() {
            draw_right_arm(p, pal, a, hcfg.as_deref(), dy, &mut controls.pick_right);
        }
    } else if cat.extra_max > 0 {
        draw_reserves(p, pal, &cat, &lo, ars.as_deref(), actives.as_deref(), hcfg.as_deref(), dy);
    }
    // the tank's speed (Caps Lock): with the infantry or full, a click switches it
    let fast = controls.drive.fast;
    if super::v03::state_button(p, "SPEED", 2, usize::from(fast), 0.0, dy, Color::WHITE, if fast { "Velocità massima (Bloc Maiusc)" } else { "Al passo della fanteria (Bloc Maiusc)" }).is_some() {
        controls.drive.fast = !fast;
    }
    // the active systems on keys 1 to 6, a box each, shown only when the tank carries them: a module drawn for the
    // purpose its icon (moduli/, design/ratti-nuove-unita.md §3), the others the name's first letters; the box
    // darkening while it gets ready again, framed yellow while it works, the icon grey with a lock while it cannot; a
    // click works it as its key does
    let sys0 = super::v03::box_of("SYSTEM");
    for id in &lo.systems {
        let Some(sd) = cat.system(id) else { continue };
        let Some(k) = lo.sys_key(&cat, id).filter(|_| sd.active) else { continue };
        let (Some(&[x, y]), Some([x0, y0, bw, bh])) = (v.blocks.systems.get(k as usize - 1), sys0) else { continue };
        let y = y + dy;
        super::v03::sprite(p, "SYSTEM", x - x0, y - y0, Color::WHITE);
        let wait = actives.as_deref().map_or(0.0, |a| a.wait(id));
        let on = system_on(id, actives.as_deref(), arms.as_deref(), ars.as_deref(), drones.as_deref(), turrets.as_deref());
        // the robot arm with nothing in reserve has nothing to take
        let off = id == "robot_arm" && lo.extra.is_empty();
        let icon = super::v01::MODULE_ICONS.contains(&id.as_str());
        if icon {
            if off || (wait > 0.0 && !on) {
                p.v01_sprite(&format!("moduli/{id}_spento"), None, x + 3.0, y + 3.0, 28.0, 28.0, pal.dim);
            } else {
                p.v01_sprite(&format!("moduli/{id}"), None, x + 3.0, y + 3.0, 28.0, 28.0, Color::WHITE);
            }
        }
        if wait > 0.0 && sd.cd > 0.0 {
            let hh = ((bh - 8.0) * (wait / sd.cd).clamp(0.0, 1.0)).round();
            p.fill_rect(x + 2.0, y + 2.0, bw - 8.0, hh, rgba(0, 0, 0, 0.5));
        } else if id == "medbay"
            && let Some(a) = actives.as_deref()
        {
            // its charge, a bar along the box's foot (a stand-in till the director draws one: da-disegnare.md)
            p.bar(x + 3.0, y + bh - 9.0, bw - 10.0, 3.0, a.medbay_left(), pal.ok, None);
        }
        if !icon {
            let short: String = sd.short.chars().take(3).collect::<String>().to_uppercase();
            p.ink_text(short, x + (bw - 2.0) / 2.0, y + 11.0, if on { pal.xp } else { Color::WHITE }, Align::Center);
        } else if on {
            // at work: a yellow frame inside the box's white one
            let (fx, fy, fw, fh) = (x + 2.0, y + 2.0, bw - 8.0, bh - 8.0);
            for (rx, ry, rw, rh) in [(fx, fy, fw, 2.0), (fx, fy + fh - 2.0, fw, 2.0), (fx, fy, 2.0, fh), (fx + fw - 2.0, fy, 2.0, fh)] {
                p.fill_rect(rx, ry, rw, rh, pal.xp);
            }
        }
        if off {
            p.v01_sprite("poteri/lock", None, x + bw - 20.0, y + bh - 20.0, 14.0, 14.0, Color::WHITE);
        }
        let state = if off {
            "non disponibile, nessuna arma di riserva (si montano nel menu K)".to_string()
        } else if on {
            "in funzione".to_string()
        } else if wait > 0.0 {
            format!("di nuovo pronto fra {wait:.0} s")
        } else {
            "pronto".to_string()
        };
        p.solid(x, y, bw, bh);
        p.command(x, y, bw, bh, format!("{} ({k}): {state}", sd.name));
        if p.hover(x, y, bw, bh)
            && p.click
            && let Some(a) = actives.as_deref_mut()
        {
            p.click = false;
            a.press.push(id.clone());
        }
    }
    let _ = (cmd, &enc, &t);
    p.zone(Zone::Screen);
    Ok(())
}

/// The radio's columns all alike in the director's drawing (RADIO and RADIO_EXP, measured on assets/ui/v01: 6 to 544
/// of 570): drawn longer as the radio widens ([`Paint::piece_wide`]); its ends, the corners and the tab, as drawn.
pub const RADIO_ALIKE: (f32, f32) = (6.0, 544.0);

/// The mode's banner's top: over the squads' row of cards (interface v01), the radio having the top of the screen.
pub const BANNER_Y: f32 = 590.0;

/// The squads' blocks drawn (interface v03): four, one a squad numbered 1 to 4.
pub const BLOCKS: usize = 4;

/// Two clicks on a squad's name this close, seconds: a double click, the name to write (R13).
const NAME_DOUBLE_S: f32 = 0.4;

/// How clear a dragged soldier's card shows where he was taken and where he would go (the director, 2026-12-15: the
/// card moving full, those two places greyed).
const GHOST_ALPHA: f32 = 0.35;

/// For the photos of the portraits (`RUSTLINE_DETAIL=1`, production/qa/evidence/ritratti): the first card's detail
/// card open without the mouse.
static DETAIL_PHOTO: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("RUSTLINE_DETAIL").is_some());

/// `c` with its alpha times `k`.
fn fade(c: Color, k: f32) -> Color {
    c.with_alpha(c.alpha() * k)
}

/// A soldier's card as the squads' blocks draw it, everything at `alpha`: his health bar at `bx` (none: the card
/// alone, as under the mouse), the card at `cx`, the role, `level` rank pips, his portrait `face` (design/ritratti.md;
/// none yet: the test one) and the health emptying from the top (orange under 75%, red under 25%).
#[allow(clippy::too_many_arguments)]
fn soldier_card(p: &mut Paint, pal: &super::ui_layout::Pal, role: &str, m: &crate::systems::infantry::Soldier, level: u32, tint: Color, bx: Option<f32>, cx: f32, y: f32, alpha: f32, face: Option<super::portrait::FaceDraw>) {
    let cv = &super::v01::layout().slots.cards;
    if let Some(bx) = bx {
        p.v01_sprite("HEALTH_BAR", None, bx, y, cv.bar_w, cv.h, fade(Color::WHITE, alpha));
        let f = if m.alive() { (m.hp / m.max_hp).clamp(0.0, 1.0) } else { 0.0 };
        let [ix, iy, iw, ih] = cv.bar_inner;
        let lit = (ih * f).round();
        let band = match super::v01::health_band(f) {
            super::v01::HealthBand::Good => pal.ok,
            super::v01::HealthBand::Hurt => pal.level,
            super::v01::HealthBand::Bad => pal.bad,
        };
        p.fill_rect(bx + ix, y + iy + ih - lit, iw, lit, fade(band, alpha));
    }
    p.v01_sprite("CARD", None, cx, y, cv.card_w, cv.h, fade(tint, alpha));
    if m.alive()
        && let Some(cell) = super::v01::role_cell(role)
    {
        let [sx, sy, sw, sh] = cv.icon;
        let src = Rect::new(cell as f32 * sw, 0.0, (cell + 1) as f32 * sw, sh);
        p.v01_sprite("UNIT_SYMBOLS", Some(src), cx + sx, y + sy, sw, sh, fade(Color::WHITE, alpha));
    }
    for [px, py] in cv.pips.iter().take(level as usize) {
        p.v01_sprite("PIP", None, cx + px, y + py, 8.0, 8.0, fade(Color::WHITE, alpha));
    }
    let [qx, qy, qw, qh] = cv.portrait;
    match face {
        Some(f) => p.sprite(&f.img, f.src, (cx + qx + f.dx).round(), (y + qy).round(), qw, qh, fade(f.tint, alpha)),
        None => p.v01_sprite("PORTRAIT_TEST", None, cx + qx, y + qy, qw, qh, fade(if m.alive() { Color::WHITE } else { pal.dim }, alpha)),
    }
}

/// The mark of a card whose man waits for a new Job (the radio says so: «clic sulla sua scheda, con la freccia
/// dorata»): a gold frame round the card (corner `x`, `y`, `w` × `h`), slowly pulsing with the clock `now`, and a gold
/// arrow pointing up on its top edge, over the rank pips' corner.
fn ready_arrow(p: &mut Paint, x: f32, y: f32, w: f32, h: f32, now: f32) {
    let (gold, ink) = (hex("#ffd36a"), hex("#2a1a10"));
    let pulse = 0.65 + 0.35 * (now * std::f32::consts::TAU * 0.8).sin().abs();
    p.stroke_rect(x - 2.0, y - 2.0, w + 4.0, h + 4.0, ink, 1.0);
    p.stroke_rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, gold.with_alpha(pulse), 2.0);
    let ax = x + w - 9.0;
    p.triangle(Vec2::new(ax, y - 16.0), Vec2::new(ax - 9.0, y - 5.0), Vec2::new(ax + 9.0, y - 5.0), ink);
    p.fill_rect(ax - 4.0, y - 6.0, 8.0, 9.0, ink);
    p.triangle(Vec2::new(ax, y - 14.0), Vec2::new(ax - 7.0, y - 6.0), Vec2::new(ax + 7.0, y - 6.0), gold);
    p.fill_rect(ax - 2.0, y - 6.5, 4.0, 8.0, gold);
}

/// The director's empty place (`EMPTY_SLOT`, half clear) at card corner (`x`, `y`) in `tint`: where it is drawn.
fn empty_slot(p: &mut Paint, x: f32, y: f32, tint: Color) -> Option<Rect> {
    let [_, _, w, h] = super::v03::box_of("EMPTY_SLOT")?;
    p.v01_sprite("EMPTY_SLOT", None, x, y, w, h, tint);
    Some(Rect::new(x, y, x + w, y + h))
}

/// The formations in the order the director's buttons show them (design/interfaccia-v01.md section 6): the diagonal
/// "/" (back to the left), "\" (back to the right), the wedge, the line, the column, the four of the free one.
pub const FORM_ORDER: [Formation; 6] = [Formation::EchL, Formation::EchR, Formation::Wedge, Formation::Line, Formation::Column, Formation::Free];

/// What a click on the squads' blocks asks (interface v03), done once the drawing is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardAct {
    /// Pick squad `s` (heard, any alive, Shift adds it).
    Pick(usize, bool, bool, bool),
    /// Pick every squad in radio reach (H).
    All,
    /// A squad's pace (heard).
    Pace(usize, Pace, bool),
    /// A squad's fire rule (heard).
    Roe(usize, Posture, bool),
    /// An order from a squad's button (`follow`, `hold`, `board`), heard.
    Ask(usize, &'static str, bool),
    /// Every squad in reach: follow, or stop if they all follow (C).
    FollowAll,
    /// Every squad in reach: the next pace after the first's (Z).
    PaceAll,
    /// Every squad in reach: the next fire rule after the first's (X).
    RoeAll,
}

/// Does the clicks on the squads' blocks: picks, paces, fire rules, the buttons' orders (through [`CardAsk`]); a squad
/// out of the radio's reach does not hear, one with nobody alive does not answer (js `selectSquad`).
pub fn apply_card_acts(
    inf: &mut Infantry,
    acts: Vec<CardAct>,
    mut battle: Option<&mut Battle>,
    mut ask: Option<&mut CardAsk>,
    following: Option<&super::ordermenu::Following>,
    tank: Option<Vec2>,
    cfg: &crate::systems::infantry::InfantryCfg,
) {
    let heard = |inf: &Infantry, s: usize| tank.is_none_or(|p| inf.in_radio(s, p, cfg));
    let mut say = |who: &str, line: &str| {
        if let Some(b) = battle.as_deref_mut() {
            b.say(who, line);
        }
    };
    let reach: Vec<usize> = inf.ours().into_iter().filter(|&s| heard(inf, s) && inf.squads[s].soldiers.iter().any(|m| m.alive())).collect();
    for a in acts {
        match a {
            CardAct::Pick(si, heard, alive, add) => {
                let name = inf.squads[si].name.clone();
                if !alive {
                    say("Radio", &format!("{name}: nessuno risponde."));
                } else if !heard {
                    say(&name, "Fuori portata radio.");
                } else {
                    inf.pick(Some(si), add);
                }
            }
            CardAct::All => {
                inf.pick(None, false);
                for &s in &reach {
                    inf.pick(Some(s), true);
                }
            }
            CardAct::Pace(si, pace, true) => {
                inf.squads[si].pace = pace;
                say("Radio", &super::squad_view::pace_line(&inf.squads[si].name, 1, pace));
            }
            CardAct::Roe(si, roe, true) => {
                inf.squads[si].posture = roe;
                say("Radio", &super::squad_view::posture_line(&inf.squads[si].name, 1, roe));
            }
            CardAct::Ask(si, id, true) => {
                if let Some(a) = ask.as_deref_mut() {
                    a.0.push((si, id));
                }
            }
            CardAct::Pace(si, ..) | CardAct::Roe(si, ..) | CardAct::Ask(si, ..) => {
                let name = inf.squads[si].name.clone();
                say(&name, "Fuori portata radio.");
            }
            CardAct::FollowAll => {
                let all = !reach.is_empty() && reach.iter().all(|&s| following.is_some_and(|f| f.on(s)));
                if let Some(a) = ask.as_deref_mut() {
                    a.0.extend(reach.iter().map(|&s| (s, if all { "hold" } else { "follow" })));
                }
            }
            CardAct::PaceAll => {
                if let Some(&first) = reach.first() {
                    let next = inf.squads[first].pace.next();
                    for &s in &reach {
                        inf.squads[s].pace = next;
                    }
                    say("Radio", &super::squad_view::pace_line(&inf.squads[first].name, reach.len(), next));
                }
            }
            CardAct::RoeAll => {
                if let Some(&first) = reach.first() {
                    let next = inf.squads[first].posture.next();
                    for &s in &reach {
                        inf.squads[s].posture = next;
                    }
                    say("Radio", &super::squad_view::posture_line(&inf.squads[first].name, reach.len(), next));
                }
            }
        }
    }
}

/// The orders the squads' card buttons give, read by [`super::squad_view::card_orders`]: (squad, the order's id in
/// the orders' table: `board` gets on or off, `follow` follows the tank).
#[derive(Resource, Clone, Debug, Default)]
pub struct CardAsk(pub Vec<(usize, &'static str)>);

/// The fight the cards show and change: the men (a new Job), the mission, the radio, the scrap.
type CardsFight<'w> = (Option<ResMut<'w, Infantry>>, Option<Res<'w, Mission>>, Option<ResMut<'w, Battle>>, Option<Res<'w, Scrap>>);
/// The Jobs' rules, the descriptions, the floating texts.
type CardsJobs<'w> = (
    Option<Res<'w, Jobs>>,
    Option<Res<'w, Content>>,
    Option<ResMut<'w, JobFloats>>,
    Option<ResMut<'w, Messages<super::sound::Sfx>>>,
);

/// The squads' cards, the radio log, the keys and the end screen (js/hud.js `drawHUD`, second part, and `drawEnd`).
#[allow(clippy::too_many_arguments)]
/// Our men falling, seen frame by frame (by squad and face: a man keeps his face as he changes place in his squad, a
/// squad its index; a man joining another squad is seen alive in it before he can fall there): the real second `now`
/// each one seen alive before is first seen fallen goes into `watch.fell`; one never seen alive gets none, so leaves no
/// card. Falls older than `linger_s` and a minute are forgotten.
pub fn note_falls(watch: &mut HudWatch, inf: &crate::systems::infantry::Infantry, now: f32, linger_s: f32) {
    for (si, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player) {
        for m in &q.soldiers {
            if m.alive() {
                watch.living.insert((si, m.face));
            } else if watch.living.remove(&(si, m.face)) {
                watch.fell.insert((si, m.face), now);
            }
        }
    }
    let keep = linger_s.max(0.0) + 60.0;
    watch.fell.retain(|_, t| now - *t < keep);
}

/// The men squad `si`'s row of cards shows, by their index in it (the director, 2026-12-22: «i soldati morti
/// rimangono bloccati nella squadra. i morti dovrebbero sparire dopo qualche secondo, lasciando spazio per nuovi
/// soldati»): in their order, the living and those seen to fall less than `linger_s` ago (`fell`, by face, real
/// seconds; [`HudWatch::fell`]), at most [`super::v01::Cards::PER_SQUAD`]; with no room for all, the living first and
/// the longest fallen gone first. `live_only` (a soldier being dragged): the living alone, a fallen man's place free.
/// The cards drawn, the clicks on them and where a dragged soldier goes all read it: place `k` is man `shown[k]`. The
/// fallen stay in the squad's list (the campaign's carry, the buildings and the orders hold their indices).
pub fn shown_men(inf: &crate::systems::infantry::Infantry, si: usize, fell: &std::collections::HashMap<(usize, u64), f32>, now: f32, linger_s: f32, live_only: bool) -> Vec<usize> {
    let Some(sq) = inf.squads.get(si) else { return Vec::new() };
    let men = &sq.soldiers;
    let since = |j: usize| fell.get(&(si, men[j].face)).map(|t| now - t);
    let mut shown: Vec<usize> = (0..men.len()).filter(|&j| men[j].alive() || (!live_only && since(j).is_some_and(|s| s < linger_s))).collect();
    while shown.len() > super::v01::Cards::PER_SQUAD {
        let oldest = shown.iter().enumerate().filter(|(_, j)| !men[**j].alive()).max_by(|a, b| since(*a.1).unwrap_or(0.0).total_cmp(&since(*b.1).unwrap_or(0.0))).map(|(k, _)| k);
        match oldest {
            Some(k) => {
                shown.remove(k);
            }
            None => shown.truncate(super::v01::Cards::PER_SQUAD),
        }
    }
    shown
}

/// Whether squad `sq` has no room for one more man: as many alive as a squad's places (the fallen leave theirs free
/// at once, as crate::systems::solo counts them).
pub fn squad_full(sq: &crate::systems::infantry::Squad) -> bool {
    sq.soldiers.iter().filter(|m| m.alive()).count() >= super::v01::Cards::PER_SQUAD
}

pub fn draw_cards_and_log(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
    real: Res<Time<Real>>,
    mut ui: ResMut<UiState>,
    (mut inf, mission, mut battle, scrap): CardsFight,
    log: Res<RadioLog>,
    (run, link): RankSrc,
    (jobs, content, mut jfloats, mut sfx): CardsJobs,
    tanks: Query<&Tank>,
    mut form: Option<ResMut<TankFormation>>,
    mut pick: Option<ResMut<crate::systems::jobs::JobPick>>,
    (following, mut ask, keys, buttons, mut cards): (
        Option<Res<super::ordermenu::Following>>,
        Option<ResMut<CardAsk>>,
        Res<ButtonInput<KeyCode>>,
        Res<ButtonInput<MouseButton>>,
        Option<ResMut<super::cards::Cards>>,
    ),
    (lay, faces, watch, mut xc, houses, lcat): (Res<super::ui_layout::UiLayout>, Res<super::portrait::Faces>, Res<HudWatch>, ResMut<super::expanded_card::Expanded>, Option<Res<crate::systems::garrison::Buildings>>, Option<Res<Catalog>>),
) -> Result<(), String> {
    if *screen != Screen::Play {
        return Ok(());
    }
    let p = &mut *paint;
    let (w, h) = (p.w, p.h);
    // the squads' and orders' block, bottom left (paint.rs `Zone`); the formation's button in the tank's, the radio in
    // its own
    p.zone(Zone::Squads);
    let tank = tanks.single().ok();
    // a soldier's line under the mouse (js `drawXpTip`) and a Job taken on the choice (js `jobPickInput`)
    let mut take: Option<(usize, usize, String)> = None;
    // a soldier who stays in his Job on the choice's last row
    let mut keep: Option<(usize, usize)> = None;
    // Interface v03 (design/interfaccia-v01.md section 6): the formation's button in the tank's rows (G); at the foot a
    // block a squad (its name, F1-F4; its pace Z, fire rule X, follow C, get on or off V; its four cards); on the left
    // the block for everyone (the tactical pause, Space; all the squads, H; C, Z and X for all).
    let mut acts: Vec<CardAct> = Vec::new();
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let cv = &super::v01::layout().slots.cards;
    let now = real.elapsed_secs();
    // a soldier's card held (design/interfaccia-v01.md section 6): past a few pixels it is dragged, the empty blocks
    // and the "+" places of the squads with room show, and where it is let go it goes
    if let Some(h) = cards.as_deref_mut().and_then(|c| c.hold.as_mut())
        && p.mouse.distance(h.from) > super::cards::DRAG_MAN_PX
    {
        h.moved = true;
    }
    let dragged = cards.as_deref().and_then(|c| c.hold).filter(|h| h.moved);
    let mut target: Option<super::cards::DropOn> = None;
    let renaming = cards.as_deref().and_then(|c| c.rename.clone());
    if let Some(inf) = inf.as_deref() {
        let pal = &lay.pal;
        if let Some(f) = form.as_mut() {
            f.button = None;
        }
        if let Some(f) = form.as_mut().filter(|_| !inf.ours().is_empty()) {
            p.zone(Zone::Tank);
            let cur = FORM_ORDER.iter().position(|x| *x == f.form).unwrap_or(0);
            let tip = format!("Formazione delle squadre che seguono il carro: {} (G)", f.name(cfg.infantry.form.posts > 0));
            // lower on a hull with a row more (tank_row_dy)
            let dy = lcat.as_deref().map_or(0.0, tank_row_dy);
            if let Some(k) = super::v03::state_button(p, "FORM", FORM_ORDER.len(), cur, 0.0, dy, Color::WHITE, &tip) {
                f.form = FORM_ORDER[k];
                f.changed = true;
            }
            f.button = super::v03::box_of("FORM_0").map(|[x, y, w, h]| p.zoned(Rect::new(x, y, x + w, y + h)));
            p.zone(Zone::Squads);
        }
        // the block for everyone
        if super::v03::button(p, "PAUSE_BTN", 0.0, 0.0, Color::WHITE, "Pausa tattica: ordini a gioco fermo (Spazio)") {
            ui.want_tactical = true;
        }
        for (name, act, tip) in [
            ("ALL_SELECT", CardAct::All, "Seleziona tutte le squadre (H)"),
            ("ALL_FOLLOW", CardAct::FollowAll, "Tutte le squadre: seguitemi, o fermatevi se seguono già (C)"),
            ("ALL_GAIT", CardAct::PaceAll, "Tutte le squadre: andatura successiva (Z)"),
            ("ALL_ROE", CardAct::RoeAll, "Tutte le squadre: regola d'ingaggio successiva (X)"),
        ] {
            if super::v03::button(p, name, 0.0, 0.0, Color::WHITE, tip) {
                acts.push(act);
            }
        }
        // "TUTTI" down the strip left of those four, a letter a line: they act on every squad, not on one (legibility
        // test of 2026-12-15: the same icons as a squad's, nothing said whose)
        if let (Some([x0, y0, _, _]), Some([_, y1, _, h1])) = (super::v03::box_of("ALL_SELECT"), super::v03::box_of("ALL_GAIT")) {
            let step = (y1 + h1 - y0) / 5.0;
            for (i, c) in "TUTTI".chars().enumerate() {
                let (x, y) = (x0 / 2.0, y0 + step * (i as f32 + 0.5));
                // white with a black edge of one font pixel: readable over any ground
                for (ox, oy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
                    p.text_px(c.to_string(), x + ox, y + oy, 14.0, Color::BLACK, Align::Center);
                }
                p.text_px(c.to_string(), x, y, 14.0, Color::WHITE, Align::Center);
            }
        }
        let bl = &super::v01::layout().blocks;
        // the card under the mouse: its corner, its squad's tint, whether its soldier lives, his face and whether he
        // speaks on the radio
        let mut over: Option<(f32, f32, Color, bool, u64, bool)> = None;
        // the living men the row shows, for the expanded card (super::expanded_card), and the one under the mouse
        let mut seen: Vec<SeenMan> = Vec::new();
        // a squad's first man alive speaks its radio lines: his mouth moves for `talk_s` after one (design/ritratti.md)
        let talk_s = super::portrait::PortraitCfg::builtin().anim.talk_s;
        let speaks = |name: &str| log.0.iter().rev().take(8).any(|l| l.who == name && (0.0..talk_s).contains(&(now - l.t)));
        for (si, sq) in inf.squads.iter().enumerate() {
            if sq.side != Side::Player || sq.ward || sq.soldiers.is_empty() {
                continue;
            }
            // its own number (Infantry::number), the card's: four blocks, four squads
            let k = inf.number(si);
            if !(1..=BLOCKS).contains(&k) {
                continue;
            }
            let s = k - 1;
            let dx = super::v03::block_dx(s);
            let heard = tank.is_none_or(|t| inf.in_radio(si, t.pos, &cfg.infantry));
            let alive = sq.soldiers.iter().filter(|m| m.alive()).count();
            // the men its cards show: the living and the fallen of the last seconds (a soldier dragged: the living
            // alone, the fallen's places free); a squad all fallen that long, or whose number a squad alive took, no
            // more block
            let shown = shown_men(inf, si, &watch.fell, now, cfg.hud.dead_card_s, dragged.is_some());
            if shown.is_empty() || (alive == 0 && inf.by_number(k).is_some_and(|o| o != si)) {
                continue;
            }
            let tint = if heard && alive > 0 { pal.squad(s) } else { pal.dim };
            let sel = sq.picked || inf.selected == Some(si);
            let label = super::ordermenu::squad_label(&sq.name);
            // the name: the chosen squad's button filled with its colour; a click picks it, Shift adds it (F1-F4)
            let (ox, oy) = if sel { super::v03::selected_offset() } else { (0.0, 0.0) };
            let name_sprite = if sel { "SQ_NAME_SEL" } else { "SQ_NAME" };
            if let Some(r) = super::v03::sprite_at(p, name_sprite, "SQ_NAME", dx + ox, oy, tint) {
                let [tx, ty] = if sel { bl.name_text_sel } else { bl.name_text };
                let room = r.width() - 2.0 * tx;
                // the name being written (a double click on it, R13): its end, with the cursor blinking
                let writing = renaming.as_ref().filter(|(rs, _)| *rs == si).map(|(_, t)| t.clone());
                let name = match &writing {
                    Some(t) => {
                        let mut t = format!("{t}{}", if now.fract() < 0.5 { "_" } else { " " });
                        while Paint::measure_px(&t, 14.0) > room && !t.is_empty() {
                            t.remove(0);
                        }
                        t
                    }
                    None => {
                        let mut n = sq.name.clone();
                        while Paint::measure_px(&n, 14.0) > room && n.pop().is_some() {}
                        n
                    }
                };
                p.ink_text(name, r.min.x + tx, r.min.y + ty, if sel { ink_on(tint) } else { Color::WHITE }, Align::Left);
                p.solid(r.min.x, r.min.y, r.width(), r.height());
                let tip = if writing.is_some() { "Scrivi il nome: Invio lo tiene, Esc lo lascia".to_owned() } else { format!("{label}: clic per sceglierla, Maiusc+clic per aggiungerla (F{k}). Doppio clic per rinominarla") };
                p.command(r.min.x, r.min.y, r.width(), r.height(), tip);
                if p.hover(r.min.x, r.min.y, r.width(), r.height()) && p.click && writing.is_none() {
                    p.click = false;
                    acts.push(CardAct::Pick(si, heard, alive > 0, shift));
                    if let Some(c) = cards.as_deref_mut() {
                        match c.name_click {
                            Some((cs, t)) if cs == si && now - t <= NAME_DOUBLE_S => {
                                c.rename = Some((si, sq.name.clone()));
                                c.name_click = None;
                            }
                            _ => c.name_click = Some((si, now)),
                        }
                    }
                }
            }
            // its four buttons
            let follows = following.as_deref().is_some_and(|f| f.on(si));
            let aboard = sq.soldiers.iter().any(|m| m.alive() && !m.afoot());
            if let Some(n) = super::v03::state_button(p, "SQ_GAIT", Pace::ALL.len(), sq.pace.index(), dx, 0.0, tint, &format!("Andatura: {} (Z)", sq.pace.name())) {
                acts.push(CardAct::Pace(si, Pace::ALL[n], heard));
            }
            let roe = Posture::ALL.iter().position(|x| *x == sq.posture).unwrap_or(0);
            if let Some(n) = super::v03::state_button(p, "SQ_ROE", Posture::ALL.len(), roe, dx, 0.0, tint, &format!("Regola d'ingaggio: {} (X)", sq.posture.names().0)) {
                acts.push(CardAct::Roe(si, Posture::ALL[n], heard));
            }
            if super::v03::state_button(p, "SQ_FOLLOW", 2, usize::from(follows), dx, 0.0, tint, if follows { "Fermatevi (C)" } else { "Seguitemi (C)" }).is_some() {
                acts.push(CardAct::Ask(si, if follows { "hold" } else { "follow" }, heard));
            }
            if super::v03::state_button(p, "SQ_MOUNT", 2, usize::from(aboard), dx, 0.0, tint, if aboard { "Scendete dal mezzo (V)" } else { "Salite sul mezzo (V)" }).is_some() {
                acts.push(CardAct::Ask(si, "board", heard));
            }
            // its cards: the role, the rank's pips, the portrait (a test one till they are made) and the health bar
            // emptying from the top (orange under 75%, red under 25%); an empty place, the card alone
            let mut row: Option<Rect> = None;
            for (place, &j) in shown.iter().enumerate() {
                let Some((bx, cx)) = cv.slot(s, place) else { break };
                let y = cv.y;
                let m = &sq.soldiers[j];
                let r = Rect::new(bx, y, cx + cv.card_w, y + cv.h);
                row = Some(row.map_or(r, |o| o.union(r)));
                let role = cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str());
                let level = m.job.rank.max(soldier_rank(run.as_deref(), link.as_deref(), si, j)).min(3) * u32::from(role != "recruit");
                // the soldier being dragged: greyed where he was taken
                let alpha = if dragged.is_some_and(|h| h.s == si && h.j == j) { GHOST_ALPHA } else { 1.0 };
                let talking = speaks(&sq.name) && sq.soldiers.iter().position(|o| o.alive()) == Some(j);
                soldier_card(p, pal, role, m, level, tint, Some(bx), cx, y, alpha, faces.draw(m.face, m.alive(), talking, now, true));
                let card = Rect::new(cx, y, cx + cv.card_w, y + cv.h);
                if (card.contains(p.mouse) || (*DETAIL_PHOTO && over.is_none())) && dragged.is_none() && m.alive() {
                    over = Some((cx, y, tint, m.alive(), m.face, talking));
                }
                // taken: it may become a drag (a soldier on his feet)
                if p.click
                    && card.contains(p.mouse)
                    && m.alive()
                    && m.afoot()
                    && let Some(c) = cards.as_deref_mut()
                {
                    c.hold = Some(super::cards::Hold { s: si, j, from: p.mouse, off: p.mouse - Vec2::new(cx, y), moved: false });
                }
                // dragged over another squad's soldier: into his squad, or the two change places when it is full
                if let Some(h) = dragged
                    && h.s != si
                    && m.alive()
                    && m.afoot()
                    && Rect::new(bx, y, cx + cv.card_w, y + cv.h).contains(p.mouse)
                {
                    let full = squad_full(sq);
                    target = Some(if full { super::cards::DropOn::Swap(si, j) } else { super::cards::DropOn::Into(si) });
                    p.stroke_rect(cx - 1.0, y - 1.0, cv.card_w + 2.0, cv.h + 2.0, Color::WHITE, 2.0);
                }
                // the experience toward the next level under the mouse; a new Job waiting, a click opens the choice
                // (a man in a building or a vehicle too: the choice is the player's wherever his man is)
                let prog = m.alive().then(|| jobs.as_deref().and_then(|jb| jb.rules.progress(role, cfg.role.get(m.role).map_or("", |r| r.name.as_str()), &m.job))).flatten();
                if m.alive() {
                    let (xp, ready) = prog.as_ref().map_or((0.0, false), |g| (g.0, g.1));
                    seen.push(SeenMan { man: (si, j), block: s, tint, heard, level, role: role.to_owned(), xp, ready, under: card.contains(p.mouse) });
                }
                if let Some((_, ready, _line)) = prog {
                    if ready {
                        ready_arrow(p, cx, y, cv.card_w, cv.h, now);
                    }
                    // the card is the interface's; what the old tooltip said (the experience) the expanded card shows
                    p.solid(card.min.x, card.min.y, card.width(), card.height());
                    if ready
                        && p.click
                        && card.contains(p.mouse)
                        && let Some(pk) = pick.as_deref_mut()
                    {
                        p.click = false;
                        pk.0 = Some((si, j, y));
                    }
                }
            }
            // the "+" place of a squad with room, while a soldier of another squad is dragged
            if let Some(h) = dragged
                && h.s != si
                && !squad_full(sq)
                && let Some((_, cx)) = cv.slot(s, shown.len())
                && let Some(r) = empty_slot(p, cx, cv.y, tint)
            {
                row = Some(row.map_or(r, |o| o.union(r)));
                if r.contains(p.mouse) {
                    target = Some(super::cards::DropOn::Into(si));
                    p.stroke_rect(r.min.x - 1.0, r.min.y - 1.0, r.width() + 2.0, r.height() + 2.0, Color::WHITE, 2.0);
                }
            }
            if let Some(r) = row {
                p.solid(r.min.x, r.min.y, r.width(), r.height());
                if p.click && r.contains(p.mouse) {
                    p.click = false;
                    acts.push(CardAct::Pick(si, heard, alive > 0, shift));
                }
            }
        }
        // while a soldier is dragged, the blocks with no squad show, their name dim and a "+" place: a new squad there
        if let Some(h) = dragged {
            for k in 1..=BLOCKS {
                if inf.by_number(k).is_some() {
                    continue;
                }
                let s = k - 1;
                let dx = super::v03::block_dx(s);
                if let Some(r) = super::v03::sprite_at(p, "SQ_NAME", "SQ_NAME", dx, 0.0, pal.dim) {
                    let [tx, ty] = bl.name_text;
                    p.ink_text(format!("Squadra {k}"), r.min.x + tx, r.min.y + ty, pal.dim, Align::Left);
                    p.solid(r.min.x, r.min.y, r.width(), r.height());
                }
                if let Some((_, cx)) = cv.slot(s, 0)
                    && let Some(r) = empty_slot(p, cx, cv.y, pal.squad(s))
                {
                    p.solid(r.min.x, r.min.y, r.width(), r.height());
                    p.command(r.min.x, r.min.y, r.width(), r.height(), format!("Lascialo qui: nasce la squadra {k}"));
                    if r.contains(p.mouse) {
                        target = Some(super::cards::DropOn::New(k as u32));
                        p.stroke_rect(r.min.x - 1.0, r.min.y - 1.0, r.width() + 2.0, r.height() + 2.0, Color::WHITE, 2.0);
                    }
                }
            }
            // where he would go, greyed: the free place of the squad he goes into, the new squad's first place, or,
            // two men changing places, each greyed in the other's place
            let slot_of = |s: usize, j: usize| cv.slot(s, j);
            // a man's place among his squad's cards while one is dragged (the living alone: [`shown_men`])
            let place = |si: usize, j: usize| shown_men(inf, si, &watch.fell, now, cfg.hud.dead_card_s, true).iter().position(|&x| x == j).unwrap_or(j);
            let block = |si: usize| inf.number(si).saturating_sub(1).min(BLOCKS - 1);
            let ghost = |p: &mut Paint, si: usize, j: usize, at: Option<(f32, f32)>, cover: bool| {
                let (Some(m), Some((bx, cx))) = (inf.squads.get(si).and_then(|q| q.soldiers.get(j)), at) else { return };
                if cover {
                    p.fill_rect(bx, cv.y, cx + cv.card_w - bx, cv.h, pal.bg);
                }
                let role = cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str());
                let level = m.job.rank.max(soldier_rank(run.as_deref(), link.as_deref(), si, j)).min(3) * u32::from(role != "recruit");
                soldier_card(p, pal, role, m, level, pal.squad(block(si)), Some(bx), cx, cv.y, GHOST_ALPHA, faces.draw(m.face, m.alive(), false, now, true));
            };
            match target {
                Some(super::cards::DropOn::Into(ts)) => {
                    let n = shown_men(inf, ts, &watch.fell, now, cfg.hud.dead_card_s, true).len();
                    ghost(p, h.s, h.j, slot_of(block(ts), n), false);
                }
                Some(super::cards::DropOn::New(k)) => ghost(p, h.s, h.j, slot_of((k as usize).saturating_sub(1), 0), false),
                Some(super::cards::DropOn::Swap(ts, tj)) => {
                    ghost(p, h.s, h.j, slot_of(block(ts), place(ts, tj)), true);
                    ghost(p, ts, tj, slot_of(block(h.s), place(h.s, h.j)), true);
                }
                None => {}
            }
            // the card itself under the mouse, full, where it was taken
            if let Some(m) = inf.squads.get(h.s).and_then(|q| q.soldiers.get(h.j)) {
                let (cx, y) = (p.mouse.x - h.off.x, p.mouse.y - h.off.y);
                let role = cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str());
                let level = m.job.rank.max(soldier_rank(run.as_deref(), link.as_deref(), h.s, h.j)).min(3) * u32::from(role != "recruit");
                soldier_card(p, pal, role, m, level, pal.squad(block(h.s)), None, cx, y, 1.0, faces.draw(m.face, m.alive(), false, now, true));
            }
        }
        // let go: where it can go, it goes (cards.rs does it next frame); the button up, nothing held
        if let Some(c) = cards.as_deref_mut() {
            if buttons.just_released(MouseButton::Left)
                && let (Some(h), Some(on)) = (dragged, target)
            {
                c.drop = Some((h.s, h.j, on));
            }
            if !buttons.pressed(MouseButton::Left) && !buttons.just_pressed(MouseButton::Left) {
                c.hold = None;
            }
        }
        // the soldier's expanded card (the director, 2026-12-22; super::expanded_card) in place of the old detail card:
        // over the row of cards, as wide as his squad's block, opening once the mouse rested on his card
        let _ = over;
        let under = seen.iter().find(|x| x.under).map(|x| x.man);
        let on_card = xc.grabs(p.mouse_screen());
        let choosing = pick.as_deref().is_some_and(|k| k.0.is_some());
        let blocked = dragged.is_some() || xc.aim.is_some() || choosing;
        xc.tick(under, on_card, blocked, now, &lay.l.card_open);
        if *DETAIL_PHOTO && xc.open.is_none() {
            xc.open = seen.first().map(|x| x.man);
        }
        match xc.open.and_then(|o| seen.iter().find(|x| x.man == o)) {
            None => {
                if xc.open.is_some() {
                    xc.close();
                }
            }
            Some(x) => {
                use super::expanded_card::{self as ec, Hot, KeyState};
                let (si, j) = x.man;
                let m = &inf.squads[si].soldiers[j];
                let job = cfg.role.iter().find(|r| r.id == x.role).map_or(x.role.clone(), |r| r.name.clone());
                // a name too long for the card's line gives its short one (the super specialists', unit.<id>.short)
                let job = if ec::job_fits(&job) { job } else { content.as_deref().and_then(|c| c.text(&format!("unit.{}.short", x.role))).map_or(job, str::to_owned) };
                let at = ec::corner(cv.slot(x.block, 0).map_or(0.0, |c| c.1), cv.y);
                let rows = content.as_deref().map(|c| ec::power_rows(c, &cfg.infantry.orders)).unwrap_or_default();
                let mut keys = ec::keys_of(&rows, &x.role, x.level, x.heard, |_| None);
                // each key as the game reads his power (Armi's jobs::power_state): waiting, finished, aboard, fallen
                if let Some(jb) = jobs.as_deref() {
                    let t = battle.as_deref().map_or(0.0, |b| b.t);
                    for k in &mut keys {
                        k.state = ec::from_power(k.press, crate::systems::jobs::power_state(&cfg, jb, &inf, (si, j), &k.id, x.heard, t, houses.as_deref()));
                    }
                }
                let view = ec::CardView {
                    name: if m.name.is_empty() { job.clone() } else { m.name.clone() },
                    kind: x.role.clone(),
                    job,
                    level: x.level,
                    hp: if m.max_hp > 0.0 { (m.hp / m.max_hp).clamp(0.0, 1.0) } else { 0.0 },
                    xp: x.xp,
                    ready: x.ready,
                    tint: x.tint,
                    keys,
                };
                let hot = ec::hot_at(at, p.mouse, view.keys.len(), view.ready);
                if hot.is_some() {
                    p.mark_hot();
                }
                // a click on it: a ready key goes down a moment, then its power is used; the golden key opens the
                // choice of a new Job (the old one); anywhere else on it, nothing
                if p.card_click {
                    match hot {
                        Some(Hot::Key(i)) if view.keys[i].press && view.keys[i].state == KeyState::Ready => xc.down = Some((i, now + ec::PRESS_S)),
                        Some(Hot::Promo) => {
                            if let Some(pk) = pick.as_deref_mut() {
                                pk.0 = Some((si, j, cv.y));
                            }
                            xc.close();
                        }
                        _ => {}
                    }
                }
                let face = faces.draw(m.face, true, false, now, false).map(|f| (f.img, f.src, f.tint, f.dx));
                let symbol = super::v01::role_cell(&x.role).map(|cell| {
                    let [_, _, sw, sh] = cv.icon;
                    (Rect::new(cell as f32 * sw, 0.0, (cell + 1) as f32 * sw, sh), sw)
                });
                ec::draw(p, at, &view, hot, xc.down.map(|d| d.0), face, symbol);
                xc.grab = Some(p.zoned(ec::grab_box(at)));
                // the key let go: its power used, by him alone
                if let Some((i, t)) = xc.down
                    && now >= t
                {
                    xc.down = None;
                    if let (Some(k), true) = (view.keys.get(i), xc.open.is_some()) {
                        if let Some(r) = rows.iter().find(|r| r.id == k.id) {
                            xc.use_power((si, j), &view.name, r);
                        }
                    }
                }
            }
        }
    }
    if let Some(inf) = inf.as_deref() {
        // the open choice: a row per Job it offers, with what it does or why not (js `drawJobPick`)
        if let Some((si, j, _)) = pick.as_deref().and_then(|k| k.0)
            && let Some(jb) = jobs.as_deref()
        {
            let m = inf.squads.get(si).and_then(|q| q.soldiers.get(j));
            let kind = m.and_then(|m| cfg.role.get(m.role)).map_or("", |r| r.id.as_str());
            let opts: Vec<String> = m.filter(|m| m.alive()).map_or(Vec::new(), |m| jb.rules.offer(kind, &m.job, m.face));
            // the row to stay in his Job, last (design/soldati.md §5: «può restare nel suo mestiere»)
            let may_stay = m.is_some_and(|m| jb.rules.may_stay(kind, &m.job));
            if opts.is_empty() {
                if let Some(k) = pick.as_deref_mut() {
                    k.0 = None;
                }
            } else if let Some(m) = m {
                let name_of = |k: &str| cfg.role.iter().find(|r| r.id == k).map_or(k.to_owned(), |r| r.name.clone());
                let (pw, rh) = (330.0, 40.0);
                let ph = 30.0 + (opts.len() + usize::from(may_stay)) as f32 * rh;
                // over the soldier's card, inside the screen
                let at = shown_men(inf, si, &watch.fell, now, cfg.hud.dead_card_s, false).iter().position(|&x| x == j).unwrap_or(j);
                let cx = cv.slot(inf.number(si).saturating_sub(1), at).map_or(8.0, |c| c.1);
                let (px, py) = (cx.min(w - pw - 8.0).max(8.0), (cv.y - ph - 8.0).max(8.0));
                p.rrect(px, py, pw, ph, 6.0, Some(rgba(24, 18, 14, 0.96)), Some(hex("#ffd36a")));
                p.text(format!("{} {}: scegli il nuovo incarico", name_of(kind), crate::systems::jobs::JOB_LEVELS[m.job.rank.min(3) as usize]), px + 12.0, py + 15.0, 12.0, hex("#ffd9a0"), Align::Left);
                // every Job offered may be taken, whatever the squad holds (the director, 2026-12-21: four snipers make a
                // squad too); he stays in his squad
                let mut chosen = None;
                for (i, k) in opts.iter().enumerate() {
                    let (rx, ry, rw, rhh) = (px + 6.0, py + 26.0 + i as f32 * rh, pw - 12.0, rh - 4.0);
                    let on = p.hover(rx, ry, rw, rhh);
                    p.rrect(rx, ry, rw, rhh, 4.0, Some(if on { rgba(255, 211, 106, 0.18) } else { rgba(0, 0, 0, 0.3) }), Some(if on { hex("#ffd36a") } else { hex("#5a4030") }));
                    unit_icon(p, k, rx + 18.0, ry + rhh / 2.0, 20.0, hex("#a8d870"), hex("#5a4030"), false);
                    p.text(name_of(k), rx + 36.0, ry + 11.0, 13.0, hc::TEXT, Align::Left);
                    let desc = content.as_deref().and_then(|c| c.text(&format!("unit.{k}.desc"))).unwrap_or_default().to_owned();
                    let line = Paint::wrap(&desc, rw - 44.0, 11.0).into_iter().next().unwrap_or_default();
                    p.text(line, rx + 36.0, ry + 26.0, 11.0, hc::DIM, Align::Left);
                    if on && p.click {
                        chosen = Some(k.clone());
                    }
                }
                let mut stays = false;
                if may_stay {
                    let (rx, ry, rw, rhh) = (px + 6.0, py + 26.0 + opts.len() as f32 * rh, pw - 12.0, rh - 4.0);
                    let on = p.hover(rx, ry, rw, rhh);
                    p.rrect(rx, ry, rw, rhh, 4.0, Some(if on { rgba(255, 211, 106, 0.18) } else { rgba(0, 0, 0, 0.3) }), Some(if on { hex("#ffd36a") } else { hex("#5a4030") }));
                    unit_icon(p, kind, rx + 18.0, ry + rhh / 2.0, 20.0, hex("#a8d870"), hex("#5a4030"), false);
                    p.text(format!("Resta {}", name_of(kind).to_lowercase()), rx + 36.0, ry + 11.0, 13.0, hc::TEXT, Align::Left);
                    p.text("Sale nel suo mestiere fino a Élite; nessun'altra offerta.", rx + 36.0, ry + 26.0, 11.0, hc::DIM, Align::Left);
                    stays = on && p.click;
                }
                if p.click {
                    p.click = false;
                    if stays {
                        keep = Some((si, j));
                    }
                    if let Some(k) = chosen {
                        take = Some((si, j, k));
                    }
                    if let Some(k) = pick.as_deref_mut() {
                        k.0 = None;
                    }
                }
            }
        }
    }
    // the old panel's cards are gone: nothing for its drags (cards.rs) to hold
    p.cards = Vec::new();
    if let Some(inf) = inf.as_deref_mut() {
        apply_card_acts(inf, acts, battle.as_deref_mut(), ask.as_deref_mut(), following.as_deref(), tank.map(|t| t.pos), &cfg.infantry);
    }
    // he stays in his Job: kept as he is, offered nothing more
    if let (Some((si, j)), Some(inf), Some(jb)) = (keep, inf.as_deref_mut(), jobs.as_deref())
        && let Some(m) = inf.squads.get_mut(si).and_then(|q| q.soldiers.get_mut(j))
        && let Some(d) = cfg.role.get(m.role)
        && jb.rules.stay_in_job(&d.id, &mut m.job)
    {
        let name = d.name.clone();
        if let Some(fl) = jfloats.as_deref_mut() {
            fl.0.push((Vec3::new(m.pos.x, m.y + 2.6, m.pos.y), format!("{name}!"), 0xffd36a));
        }
        if let Some(b) = battle.as_deref_mut() {
            b.say(&inf.squads[si].name.clone(), &format!("Resta {}.", name.to_lowercase()));
        }
    }
    // the Job taken (js `setJob`): the new Job's weapon and look at level 0, the share of health he had
    if let (Some((si, j, k)), Some(inf), Some(jb)) = (take, inf.as_deref_mut(), jobs.as_deref())
        && let Some(r) = cfg.role.iter().position(|d| d.id == k)
    {
        let squad = inf.squads[si].name.clone();
        let m = &mut inf.squads[si].soldiers[j];
        let mut kind = cfg.role.get(m.role).map_or(String::new(), |d| d.id.clone());
        if jb.rules.set_job(&mut kind, &mut m.job, &k, m.face) {
            let f = m.hp / m.max_hp.max(1.0);
            m.role = r;
            m.max_hp = cfg.infantry.hp * jb.rules.rank_k(&kind, m.job.rank, jb.rules.rank_hp);
            m.hp = (m.max_hp * f).max(1.0);
            let name = cfg.role[r].name.clone();
            if let Some(fl) = jfloats.as_deref_mut() {
                fl.0.push((Vec3::new(m.pos.x, m.y + 2.6, m.pos.y), format!("{name}!"), 0xffd36a));
            }
            if let Some(b) = battle.as_deref_mut() {
                b.say(&squad, &format!("Nuovo incarico: {name}."));
            }
            // js jobs.js:39
            if let Some(o) = sfx.as_deref_mut() {
                o.write(super::sound::Sfx::ui(super::sound::SfxKind::Coin));
            }
        }
    }
    // The radio (interface v01): at the top, closed the last line, open the last lines that fit; the tab under its
    // right end opens and closes it. The caller in their squad's colour, the message 6 px after the colon, as drawn;
    // a line older than 8 s fades.
    // Closed, it stays (radio_hide_s 0, the director's four blocks: always between the two top ones); under the
    // drawing's half-black inside a second half-black, the lines readable over any ground.
    // between the two top blocks, all the spare width its own (the director, 2026-12-17): its alike columns drawn longer
    p.zone(Zone::Radio);
    let ex = p.radio_extra();
    let rv = &super::v01::layout().slots.radio;
    let open = ui.radio_open;
    let now = real.elapsed_secs();
    let shown = lay.l.radio_shown(open, log.0.last().map(|m| m.t), now);
    let name = if open { "RADIO_EXP" } else { "RADIO" };
    let [px0, py0, pw0, ph0] = if open { rv.panel_open } else { rv.panel };
    let pw0 = pw0 + ex;
    let [tx0, ty, tw, th] = if open { rv.tab_open } else { rv.tab };
    let tx = tx0 + ex;
    if shown > 0.0 {
        p.fill_rect(px0 + 4.0, py0 + 4.0, pw0 - 8.0, ph0 - 8.0, Color::srgba(0.0, 0.0, 0.0, 0.5 * shown));
        p.piece_wide(name, ex, RADIO_ALIKE, Color::srgba(1.0, 1.0, 1.0, shown));
        p.solid(px0, py0, pw0, ph0);
    }
    if shown < 1.0
        && let Some(&[x0, y0, _, _]) = super::v01::layout().pieces.get(name)
    {
        p.v01_sprite(name, Some(Rect::new(tx0 - x0, ty - y0, tx0 - x0 + tw, ty - y0 + th)), tx, ty, tw, th, Color::srgba(1.0, 1.0, 1.0, 1.0 - shown));
    }
    let [tx, ty, tw, th] = Paint::tab_zone([tx, ty, tw, th], TAB_PAD);
    p.solid(tx, ty, tw, th);
    p.command(tx, ty, tw, th, if open { "Chiudi la radio (R)" } else { "Radio: le ultime comunicazioni (R)" });
    if p.hover(tx, ty, tw, th) && p.click {
        p.click = false;
        ui.radio_open = !open;
    }
    let fit = rv.lines(open);
    let right = px0 + pw0 - (rv.text_x - px0);
    let msgs: Vec<_> = log.0.iter().collect();
    let msgs = &msgs[msgs.len().saturating_sub(fit)..];
    // each message wrapped to the radio's width, its sender on its first row and the rest under its text (the review
    // of 2026-12-17: the first advice came cut); the newest rows that fit are shown
    let mut rows: Vec<(usize, bool, String, f32)> = Vec::new();
    for (i, m) in msgs.iter().enumerate() {
        let x = rv.text_x + if m.who.is_empty() { 0.0 } else { Paint::measure_px(&format!("{}:", m.who), 14.0) + 4.0 };
        for (k, r) in wrap_words(&m.text, (right - x).max(40.0), |t| Paint::measure_px(t, 14.0)).into_iter().enumerate() {
            rows.push((i, k == 0, r, x));
        }
    }
    let rows = &rows[rows.len().saturating_sub(fit)..];
    for (j, (i, first, line, x)) in rows.iter().enumerate() {
        let m = msgs[*i];
        let a = if now - m.t < 8.0 { 1.0 } else { 0.55 } * shown;
        let top = rv.line_top + j as f32 * rv.line_step;
        if *first && !m.who.is_empty() {
            p.ink_text(format!("{}:", m.who), rv.text_x, top, alpha(m.col, a), Align::Left);
        }
        p.ink_text(line.clone(), *x, top, alpha(lay.pal.text, a), Align::Left);
    }
    p.zone(Zone::Screen);
    // The end screen (drawEnd): the fight's numbers, R or Enter starts again.
    if let (Some(m), Some(b)) = (&mission, &battle) {
        if m.outcome != Outcome::Playing {
            let win = m.outcome == Outcome::Won;
            p.fill_rect(0.0, 0.0, w, h, rgba(14, 10, 8, 0.7));
            p.panel(w / 2.0 - 360.0, 80.0, 720.0, 420.0);
            p.text(if win { "Missione compiuta" } else { "Carro comando perduto" }, w / 2.0, 130.0, 44.0, if win { hex("#b6f08a") } else { hex("#ff9a7a") }, Align::Center);
            let secs = m.t as u32;
            let rows = [
                ("Predoni abbattuti", b.kills.to_string()),
                ("Perdite", b.losses.to_string()),
                ("Rottami in tasca", scrap.as_ref().map_or(0, |s| s.0).to_string()),
                ("Integrità del carro", format!("{:.0} / {:.0}", b.tank_hp.max(0.0), b.tank_max)),
                ("Colpi (a segno)", format!("{} ({})", b.shots, b.hits)),
                ("Durata", format!("{} min {} s", secs / 60, secs % 60)),
            ];
            for (i, (k, v)) in rows.iter().enumerate() {
                let yy = 186.0 + i as f32 * 28.0;
                p.text(*k, w / 2.0 - 300.0, yy, 18.0, hc::TEXT, Align::Left);
                p.text(v.clone(), w / 2.0 + 300.0, yy, 18.0, hc::TEXT, Align::Right);
            }
            let by = 436.0;
            p.rrect(w / 2.0 - 330.0, by, 320.0, 46.0, 5.0, Some(rgba(70, 46, 32, 0.92)), Some(hc::EDGE));
            p.text("Nuova partita  (R / Invio)", w / 2.0 - 170.0, by + 23.0, 15.0, hc::TEXT, Align::Center);
        }
    }
    Ok(())
}

/// A living man the row of cards shows, as the expanded card needs him (super::expanded_card).
#[derive(Clone, Debug)]
struct SeenMan {
    /// His squad and place.
    man: (usize, usize),
    /// His squad's block, 0-3.
    block: usize,
    /// His squad's colour, grey out of the radio, and whether the tank's radio reaches it.
    tint: Color,
    /// See `tint`.
    heard: bool,
    /// His level and his Job's unit kind.
    level: u32,
    /// See `level`.
    role: String,
    /// The share of the way to his next level, and a new Job waiting for him.
    xp: f32,
    /// See `xp`.
    ready: bool,
    /// The mouse on his card.
    under: bool,
}

/// `text` in rows no wider than `w` by `measure`, broken between words (a word wider than a row is cut by letters).
///
/// ```
/// let rows = rustline::presentation::hud::wrap_words("uno due tre quattro", 9.0, |t| t.chars().count() as f32);
/// assert_eq!(rows, ["uno due", "tre", "quattro"]);
/// ```
pub fn wrap_words(text: &str, w: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let next = if cur.is_empty() { word.to_owned() } else { format!("{cur} {word}") };
        if measure(&next) <= w || cur.is_empty() && measure(word) <= w {
            cur = next;
            continue;
        }
        if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        // a word alone wider than the row: cut by letters
        let mut piece = String::new();
        for ch in word.chars() {
            piece.push(ch);
            if measure(&piece) > w && piece.chars().count() > 1 {
                piece.pop();
                out.push(std::mem::take(&mut piece));
                piece.push(ch);
            }
        }
        cur = piece;
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur);
    }
    out
}

/// The exit (a world gizmo, P5); the rounds are glowing rods since the visual parity V4 (tracer_view.rs).
pub fn draw_battle(cfg: Res<GameConfig>, mission: Option<Res<Mission>>, map: Res<VoxelMap>, tanks: Query<&Tank>, mut gizmos: Gizmos) {
    if let Some(m) = &mission {
        let y = crate::systems::infantry::ground_y(&map, m.exit) + 0.15;
        let at = tanks.single().is_ok_and(|t| m.at_exit(t.pos));
        let col = if at { Color::srgb(0.5, 1.0, 0.5) } else { Color::srgb(0.3, 0.85, 0.4) };
        let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let c = Vec3::new(m.exit.x, y, m.exit.y);
        gizmos.circle(Isometry3d::new(c, flat), m.exit_r, col);
        gizmos.line(c, c + Vec3::Y * cfg.hud.exit_pole_m, col);
        gizmos.line(c + Vec3::Y * cfg.hud.exit_pole_m, c + Vec3::new(1.6, cfg.hud.exit_pole_m - 0.5, 0.0), col);
    }
}

/// The end of the mission: time stopped; R or Enter starts the game again (a new process with the same arguments, in
/// play only). The end screen itself is drawn by [`draw_cards_and_log`].
pub fn end_of_mission(mode: Res<RunMode>, keys: Res<ButtonInput<KeyCode>>, mission: Option<Res<Mission>>, screen: Res<Screen>, mut vt: ResMut<Time<Virtual>>, mut exit: MessageWriter<AppExit>) {
    let Some(m) = mission else { return };
    if m.outcome == Outcome::Playing {
        return;
    }
    if !vt.is_paused() {
        vt.pause();
    }
    if matches!(*mode, RunMode::Play) && *screen == Screen::Play && keys.any_just_pressed([KeyCode::KeyR, KeyCode::Enter, KeyCode::NumpadEnter]) {
        match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(std::env::args_os().skip(1)).spawn()) {
            Ok(_) => {
                exit.write(AppExit::Success);
            }
            Err(e) => eprintln!("rustline: non riparte, {e}"),
        }
    }
}

/// Where the mission run is.
#[derive(Default)]
pub struct MissionRun {
    phase: u8,
    t0: f32,
    g0: f32,
    fight_shot: bool,
    exit_at: u32,
    won: bool,
}

/// `--mission`: the start on screen, the squad sent at the patrol with the coax firing at the nearest raider, the
/// fight on screen, then the tank set down at the exit and Enter (the victory screen), then the defeat screen; prints
/// the fight's numbers and exits (an error if no round hit or the victory did not come).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_mission_run(
    (mode, cfg, real, frames, stats): (Res<RunMode>, Res<GameConfig>, Res<Time<Real>>, Res<bevy::diagnostic::FrameCount>, Res<crate::core::FrameStats>),
    vt: Res<Time<Virtual>>,
    map: Option<Res<VoxelMap>>,
    (inf, battle, mission): (Option<Res<Infantry>>, Option<ResMut<Battle>>, Option<ResMut<Mission>>),
    (mut orders, mut controls): (ResMut<SquadOrders>, ResMut<PlayerControls>),
    mut tanks: Query<(&mut Tank, &mut TankPrev)>,
    mut rigs: Query<&mut RtsCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<MissionRun>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let RunMode::Mission { dir, exit_after } = &*mode else { return };
    let (Some(map), Some(inf), Some(mut battle), Some(mut mission)) = (map, inf, battle, mission) else { return };
    let Ok((mut tank, mut prev)) = tanks.single_mut() else { return };
    let r = &cfg.mission_run;
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
    };
    let centre = |side: Side| -> Option<Vec2> {
        let alive: Vec<Vec2> = inf.squads.iter().filter(|s| s.side == side).flat_map(|s| s.soldiers.iter()).filter(|m| m.alive()).map(|m| m.pos).collect();
        (!alive.is_empty()).then(|| alive.iter().copied().sum::<Vec2>() / alive.len() as f32)
    };
    let mut frame = |focus: Vec2, dist: f32| {
        for mut rig in &mut rigs {
            rig.focus = focus;
            rig.focus_y = crate::systems::infantry::ground_y(&map, focus);
            rig.dist = dist;
            rig.yaw = r.cam_yaw_deg.to_radians();
            rig.yaw_target = rig.yaw;
        }
    };
    let t = real.elapsed_secs();
    match st.phase {
        0 => {
            frame(mission.patrol, r.cam_dist_m);
            if t >= r.start_after_s {
                shot(&mut commands, "porting-p5-start.png");
                let toward = (tank.pos - mission.patrol).normalize_or(Vec2::Y);
                orders.0.push(OrderRequest { squad: 0, kind: OrderKind::Cover, at: mission.patrol + toward * r.order_short_m });
                st.g0 = vt.elapsed_secs();
                st.phase = 1;
            }
        }
        1 => {
            let ours = centre(Side::Player).unwrap_or(tank.pos);
            let theirs = centre(Side::Raider);
            frame(theirs.map_or(ours, |p| ours.lerp(p, 0.5)), r.cam_dist_m);
            // The coax at the nearest raider in its range.
            let near = inf
                .squads
                .iter()
                .filter(|s| s.side == Side::Raider)
                .flat_map(|s| s.soldiers.iter())
                .filter(|m| m.alive() && m.pos.distance(tank.pos) <= cfg.combat.coax_range_m)
                .min_by(|a, b| a.pos.distance(tank.pos).total_cmp(&b.pos.distance(tank.pos)));
            controls.coax = near.is_some();
            controls.mouse = near.map(|m| Vec3::new(m.pos.x, m.y + cfg.combat.eye_m, m.pos.y));
            if !st.fight_shot && battle.hits >= r.fight_shot_hits {
                shot(&mut commands, "porting-p5-fight.png");
                st.fight_shot = true;
            }
            let g = vt.elapsed_secs() - st.g0;
            if theirs.is_none() || g > r.fight_s {
                if !st.fight_shot {
                    shot(&mut commands, "porting-p5-fight.png");
                    st.fight_shot = true;
                }
                println!(
                    "rustline missione: scontro finito dopo {g:.1} s; {} predoni uccisi, {} perdite, colpi {} (a segno {}), carro {:.0}/{:.0}",
                    battle.kills, battle.losses, battle.shots, battle.hits, battle.tank_hp, battle.tank_max
                );
                controls.coax = false;
                // The tank set down at the exit, as if driven there.
                let mut tc = cfg.tank.clone();
                tc.spawn_at = (mission.exit / map.side_m()).into();
                if let Some(at) = Tank::spawn(&tc, &*map, map.side_m()) {
                    *tank = at;
                    prev.0.clone_from(&tank);
                }
                frame(mission.exit, r.cam_dist_m * 1.3);
                st.phase = 2;
                st.t0 = t;
            }
        }
        2 => {
            frame(mission.exit, r.cam_dist_m * 1.3);
            if mission.outcome == Outcome::Playing {
                controls.leaves += 1;
                if t - st.t0 > 5.0 {
                    eprintln!("rustline missione: Invio all'uscita non ha chiuso la missione");
                    st.phase = 4;
                    st.exit_at = frames.0 + exit_after;
                }
            } else if st.won || mission.outcome == Outcome::Won {
                if !st.won {
                    st.won = true;
                    st.t0 = t;
                }
                if t - st.t0 >= r.end_shot_s {
                    shot(&mut commands, "porting-p5-won.png");
                    println!("rustline missione: vittoria dopo {:.1} s di gioco", mission.t);
                    // The defeat screen, shown by hand: the tank destroyed.
                    battle.tank_hp = 0.0;
                    mission.outcome = Outcome::Lost;
                    st.t0 = t;
                    st.phase = 3;
                }
            }
        }
        3 if t - st.t0 >= r.end_shot_s => {
            shot(&mut commands, "porting-p5-lost.png");
            println!("{}", crate::core::summary_line("mission", &stats.summary(), cfg.measure.budget_ms));
            st.exit_at = frames.0 + exit_after;
            st.phase = 4;
        }
        4 if frames.0 >= st.exit_at => {
            let pass = st.won && battle.hits > 0;
            exit.write(if pass { AppExit::Success } else { AppExit::error() });
        }
        _ => {}
    }
}

/// A squad card's posture tag at the top right, and its gait's to the left of it for men on foot (js hud.js:434-438,
/// iterations 115 and 121; phase 6, the squads' session).
/// The pointer and the tooltip (the director's drawing, 2026-12-08). Over the interface and in the tactical pause his
/// arrow: white over a command, red over an enemy (an order there attacks), else the plain one; in the fight over the
/// world the gun's sight stays (reticle.rs). The tooltip of the command under the mouse beside it, with its key.
#[allow(clippy::too_many_arguments)]
pub fn draw_pointer(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    vt: Res<Time<Virtual>>,
    (menu, state, mission): (Option<Res<super::ordermenu::OrderMenu>>, Option<Res<State<crate::core::GameState>>>, Option<Res<Mission>>),
    lay: Res<super::ui_layout::UiLayout>,
    (controls, inf, fleet): (Res<PlayerControls>, Option<Res<Infantry>>, Option<Res<crate::horde::Fleet>>),
    keys: Res<ButtonInput<KeyCode>>,
    (view, real, xc): (Option<Res<super::squad_view::CommandView>>, Res<Time<Real>>, Option<Res<super::expanded_card::Expanded>>),
) {
    let p = &mut *paint;
    // a power of the expanded card waiting for its point (super::expanded_card): the red pointer over the field
    let aiming = xc.as_deref().is_some_and(|x| x.aim.is_some());
    // the tooltip once the mouse has rested on the command (hover_delay_s)
    if let Some((text, at)) = p.tip.clone()
        && p.rested(Paint::key(("tip", at.min.x.to_bits(), at.min.y.to_bits())), at, at)
    {
        ftl::tooltip(p, &text, at, &lay.l.tooltip, &lay.pal);
    }
    // Alt held: every command shows its key on its top left corner (legibility test of 2026-12-15: the keys were
    // only in the tooltips, a second away)
    if keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]) {
        for (r, k) in std::mem::take(&mut p.keyed) {
            let w = Paint::measure_px(&k, 14.0) + 8.0;
            let (x, y) = ((r.min.x - 3.0).max(0.0), (r.min.y - 6.0).max(0.0));
            p.fill_rect(x, y, w, 20.0, Color::WHITE);
            p.fill_rect(x + 1.0, y + 1.0, w - 2.0, 18.0, Color::BLACK);
            p.text_px(k, x + 4.0, y + 10.0, 14.0, Color::WHITE, Align::Left);
        }
    }
    let field = *screen == Screen::Play && super::reticle::on_field(state.as_deref()) && mission.as_deref().is_none_or(|m| m.outcome == Outcome::Playing);
    let command = super::reticle::command_cursor(&vt, menu.as_deref()) || aiming;
    if !field || p.mouse.x < -1e5 || !(command || p.over_ui()) {
        return;
    }
    // an enemy under the mouse, in the world: a raider within a metre and a half, a Horde vehicle within its size
    let enemy = !p.over_ui()
        && controls.mouse.is_some_and(|at| {
            let at = at.xz();
            inf.as_deref().is_some_and(|i| i.squads.iter().filter(|q| q.side == Side::Raider).any(|q| q.soldiers.iter().any(|m| m.alive() && m.pos.distance(at) < 1.5)))
                || fleet.as_deref().is_some_and(|f| f.vehs.iter().any(|v| v.hit.alive() && super::unit_marks::fleet_foe(f, v) && v.d.pos.distance(at) < v.d.rad + 0.5))
        });
    // the director's cursors (interface v01, design/interfaccia-v01.md): the arrow, hollow over something to click,
    // red with the sight over an enemy; with Shift held (add to the selection, queue the orders) the ⊕ beside it
    let add = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    // the order a right click would give, on the map only: going in (a building, the bay, a vehicle) or out
    let aim = if p.over_ui() { None } else { view.as_deref().and_then(|v| v.aim.as_ref()) };
    let name = if aiming && !p.over_ui() { "Cursor_Attack" } else { cursor_name(enemy, p.hot_ui(), add, aim) };
    let (x, y) = (p.mouse.x.round(), p.mouse.y.round());
    if p.art.as_ref().is_some_and(|a| a.v01.contains_key(name)) {
        // Load and Unload are strips of three 32 x 48 frames, 100 ms each (Cursor_Load.aseprite)
        let src = matches!(name, "Cursor_Load" | "Cursor_Unload").then(|| {
            let f = (real.elapsed_secs() * 10.0) as u32 % 3;
            Rect::new(f as f32 * 32.0, 0.0, (f + 1) as f32 * 32.0, 48.0)
        });
        p.v01_sprite(name, src, x, y, 32.0, 48.0, Color::WHITE);
    } else {
        super::reticle::arrow(p, Vec2::new(x, y));
    }
}

/// The director's cursor (interface v01, design/interfaccia-v01.md) for the pointer: red with the sight over an enemy;
/// over the map, the arrow going in when a right click would send the squad into a building, the tank's bay or a
/// vehicle (`Cursor_Load`) and coming out when it would get them out (`Cursor_Unload`); hollow over something to
/// click; with Shift held (add to the selection, queue the orders) the ⊕ beside it.
///
/// ```
/// use rustline::presentation::hud::cursor_name;
/// use rustline::systems::orders::Command;
/// assert_eq!(cursor_name(false, false, false, Some(&Command::Garrison(3, None))), "Cursor_Load");
/// assert_eq!(cursor_name(false, false, false, Some(&Command::Ride(7))), "Cursor_Load");
/// assert_eq!(cursor_name(false, false, false, Some(&Command::Board)), "Cursor_Load");
/// assert_eq!(cursor_name(false, false, false, Some(&Command::Unload)), "Cursor_Unload");
/// assert_eq!(cursor_name(true, false, false, Some(&Command::Unload)), "Cursor_Attack", "an enemy first");
/// assert_eq!(cursor_name(false, false, true, Some(&Command::Hold)), "Cursor_Multi_Idle");
/// assert_eq!(cursor_name(false, true, false, None), "Cursor_Select");
/// ```
pub fn cursor_name(enemy: bool, hot: bool, add: bool, aim: Option<&crate::systems::orders::Command>) -> &'static str {
    use crate::systems::orders::Command;
    if enemy {
        return "Cursor_Attack";
    }
    match aim {
        Some(Command::Garrison(..) | Command::Board | Command::Ride(_)) => return "Cursor_Load",
        Some(Command::Unload) => return "Cursor_Unload",
        _ => {}
    }
    match (hot, add) {
        (true, false) => "Cursor_Select",
        (true, true) => "Cursor_Multi_Select",
        (false, true) => "Cursor_Multi_Idle",
        (false, false) => "Cursor_Idle",
    }
}

/// A round's two letters on the rack: the first two of its short name, or its first and last when another round's
/// first two are the same (HEAT beside HE reads "HT", not a second "HE").
///
/// ```
/// use rustline::{content::shells::ShellDef, presentation::hud::round_tag};
/// let d = |id: &str, short: &str| ShellDef { id: id.into(), short: short.into(), name: id.into(), fill: 0.1, frag: 0.0, pierce: false, rack_share: 0.2, fire_k: 0.0, dtype: id.into(), damage_k: 1.0, pen_k: 1.0, inf_k: 1.0, pen_drop_k: 0.0, fuze: "impact".into(), only: false };
/// let shells = [d("he", "HE"), d("ap", "AP"), d("heat", "HEAT"), d("frag", "FRAG")];
/// assert_eq!((round_tag(&shells, 0).as_str(), round_tag(&shells, 2).as_str(), round_tag(&shells, 3).as_str()), ("HE", "HT", "FR"));
/// ```
pub fn round_tag(shells: &[crate::content::shells::ShellDef], i: usize) -> String {
    let letters = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_uppercase();
    let me = letters(&shells[i].short);
    let two: String = me.chars().take(2).collect();
    let clash = shells.iter().enumerate().any(|(j, o)| j != i && letters(&o.short).chars().take(2).collect::<String>() == two && letters(&o.short).len() <= me.len() && letters(&o.short) != me);
    if clash && me.len() > 2 { format!("{}{}", me.chars().next().unwrap_or(' '), me.chars().last().unwrap_or(' ')) } else { two }
}

#[cfg(test)]
mod tests {
    use super::mode_tag;

    #[test]
    fn an_open_encounter_hides_the_pause_tag() {
        assert_eq!(mode_tag(true, false), Some(true));
        assert_eq!(mode_tag(false, false), Some(false));
        assert_eq!(mode_tag(true, true), None);
        assert_eq!(mode_tag(false, true), None);
    }

    /// Our squad's men with their own faces, `n` a squad, on flat ground.
    fn ours(n: &[u64]) -> crate::systems::infantry::Infantry {
        use crate::systems::infantry::{Side, Soldier, Squad};
        let mut next = 0;
        let mut man = || {
            next += 1;
            let mut m = Soldier::new(0, bevy::prelude::Vec2::new(next as f32, 2.0), 0.0, 0.0, 100.0);
            m.face = next;
            m
        };
        let squads = n.iter().map(|&k| Squad::new(Side::Player, (0..k).map(|_| man()).collect())).collect();
        crate::systems::infantry::Infantry { squads, nav: crate::systems::pathing::NavGrid::flat(16, 1.0), selected: None, links: Default::default() }
    }

    /// The director, 2026-12-22: «i soldati morti rimangono bloccati nella squadra. i morti dovrebbero sparire dopo
    /// qualche secondo, lasciando spazio per nuovi soldati».
    #[test]
    fn a_fallen_mans_card_stays_a_few_seconds_his_place_free_at_once_and_a_new_man_takes_it() {
        use super::{HudWatch, note_falls, shown_men, squad_full};
        // Arrange: a squad of four, another of one; the shipped config
        let cfg = crate::config::GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).expect("the shipped config");
        let linger = 4.0;
        let mut inf = ours(&[4, 1]);
        let mut w = HudWatch::default();
        note_falls(&mut w, &inf, 0.0, linger);
        // Act: its fourth man falls at second 10
        inf.squads[0].soldiers[3].hp = 0.0;
        note_falls(&mut w, &inf, 10.0, linger);
        let during = shown_men(&inf, 0, &w.fell, 11.0, linger, false);
        let dragging = shown_men(&inf, 0, &w.fell, 11.0, linger, true);
        let after = shown_men(&inf, 0, &w.fell, 10.0 + linger, linger, false);
        let full = squad_full(&inf.squads[0]);
        // the other squad's man joins it while the fallen's card is still there (a drag, Alt+1, a reinforcement)
        let lim = crate::systems::solo::Regroup { max_squads: 4, max_size: 4 };
        let joined = crate::systems::solo::move_men(&mut inf, None, &cfg, &[(1, 0)], Some(0), &lim, |_| None);
        note_falls(&mut w, &inf, 11.0, linger);
        let with_new = shown_men(&inf, 0, &w.fell, 11.0, linger, false);
        // Assert: his card stays its seconds, his place free at once (not full; while a soldier is dragged no card of
        // his), then the place shows empty
        assert_eq!(during, [0, 1, 2, 3]);
        assert_eq!(dragging, [0, 1, 2]);
        assert_eq!(after, [0, 1, 2]);
        assert!(!full, "three alive and a fallen: room for one");
        // the new man takes the fallen's place at once: four places, the fourth his (a click there is on him)
        assert_eq!(joined, Ok(0));
        assert_eq!(with_new, [0, 1, 2, 4]);
        assert_eq!(inf.squads[0].soldiers[with_new[3]].face, 5, "the man who joined");
        assert!(squad_full(&inf.squads[0]));
        // the fallen stays in the squad's list, where the campaign's carry finds him by his index: fallen
        assert_eq!((inf.squads[0].soldiers[3].face, inf.squads[0].soldiers[3].alive()), (4, false));
    }

    #[test]
    fn a_squad_shows_at_most_four_places_and_one_all_fallen_none_after_the_seconds() {
        use super::{HudWatch, note_falls, shown_men};
        // Arrange: five men in squad 0 (one more than its places), two in squad 1, and a man fallen before he was seen
        let linger = 4.0;
        let mut inf = ours(&[5, 2, 2]);
        inf.squads[2].soldiers[1].hp = 0.0;
        let mut w = HudWatch::default();
        note_falls(&mut w, &inf, 0.0, linger);
        // Act: squad 0's second man and all of squad 1 fall at second 10
        inf.squads[0].soldiers[1].hp = 0.0;
        inf.squads[1].soldiers.iter_mut().for_each(|m| m.hp = 0.0);
        note_falls(&mut w, &inf, 10.0, linger);
        // Assert: never more than four places, the living first
        for t in [10.0, 11.0, 13.9, 14.0, 30.0] {
            assert!(shown_men(&inf, 0, &w.fell, t, linger, false).len() <= 4, "at {t} s");
        }
        assert_eq!(shown_men(&inf, 0, &w.fell, 11.0, linger, false), [0, 2, 3, 4], "the living before the fallen");
        // a squad all fallen: its cards for the seconds, then none (its block goes, its number free)
        assert_eq!(shown_men(&inf, 1, &w.fell, 11.0, linger, false), [0, 1]);
        assert!(shown_men(&inf, 1, &w.fell, 10.0 + linger, linger, false).is_empty());
        assert_eq!(inf.free_number(), 1, "no squad numbered yet holds a number");
        // a man fallen before the cards ever saw him alive leaves no card
        assert_eq!(shown_men(&inf, 2, &w.fell, 0.5, linger, false), [0]);
    }
}
