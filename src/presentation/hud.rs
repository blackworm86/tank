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
    paint::{Align, Paint, alpha, hc, hex, rgba},
};
use crate::{
    config::GameConfig,
    content::data::Content,
    core::RunMode,
    systems::{
        PlayerControls, TankPrev,
        combat::Battle,
        fog::Fog,
        formation::TankFormation,
        gunnery::{Gun, Sight},
        infantry::{Infantry, OrderKind, OrderRequest, Side, SquadOrders},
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
pub const SQ_COLORS: [&str; 4] = ["#2e7bff", "#ff3fd0", "#16d9c5", "#a35cff"];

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

    /// The tooltip (the director's: black, a thin white frame, small pixel letters) to the right of the command's box,
    /// or to its left when it would leave the screen.
    pub fn tooltip(p: &mut Paint, text: &str, at: bevy::math::Rect, t: &crate::presentation::ui_layout::Bx, pal: &Pal) {
        let w = Paint::measure_px(text, t.size) + 2.0 * t.pad + 2.0;
        let mut x = at.max.x + t.gap;
        if x + w > p.w - 4.0 {
            x = at.min.x - t.gap - w;
        }
        let y = (at.center().y - t.h / 2.0).round().clamp(2.0, p.h - t.h - 2.0);
        p.frame1(x.round(), y, w.round(), t.h, pal.text, pal.bg);
        p.text_px(text, (x + t.pad + 1.0).round(), (y + t.h / 2.0).round(), t.size, pal.text, Align::Left);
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
    /// Each of our squads' suppression state the frame before (0 free, 1 suppressed, 2 pinned).
    pub sup: Vec<u8>,
    /// The rounds left and the kind loaded the frame before.
    pub ammo: Option<(u32, usize)>,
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
        // A weapon without counted rounds (the heavy weapons: `ammo` 0) says nothing of them.
        if let Some((t0, l0)) = watch.ammo.filter(|_| cfg.gun.ammo > 0) {
            let max = cfg.gun.ammo;
            if tot < t0 && tot == (max as f32 * 0.2).ceil() as u32 {
                log.say("Equipaggio", &format!("Restano {tot} colpi!"), hex("#e0a070"), now);
            }
            if tot == 0 && t0 > 0 {
                log.say("Equipaggio", "Colpi finiti! Cerca casse di munizioni o comprale all'officina.", hex("#ff9a7a"), now);
            }
            if g.loaded != l0 && tot > 0 {
                let name = cfg.shell.get(g.loaded).map_or(String::new(), |s| s.name.to_lowercase());
                log.say("Equipaggio", &format!("Carico {name} ({}).", g.ammo.get(g.loaded).copied().unwrap_or(0)), hex("#ffe08a"), now);
            }
        }
        watch.ammo = Some((tot, g.loaded));
    }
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

fn command_mode(vt: &Time<Virtual>, screen: Screen, mission: Option<&Mission>) -> bool {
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

/// Over the world: the hurt men's bars, our men's icons, the squads' numbers in the command mode, the floating texts,
/// the command mode's tint and frame, and the red edge when the tank is hit (js/hud.js `drawHUD`, first part).
#[allow(clippy::too_many_arguments)]
pub fn draw_world_marks(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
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
) -> Result<(), String> {
    if *screen != Screen::Play {
        return Ok(());
    }
    let Some((cam, gt)) = cams.iter().next() else { return Ok(()) };
    let s = paint.scale;
    let (w, h) = (paint.w, paint.h);
    let cmd = command_mode(&vt, *screen, mission.as_deref());
    let tank = tanks.single().ok();
    if let Some(inf) = &inf {
        seen_men(&cfg, content.as_deref(), cat.as_deref(), lo.as_deref(), inf, fog.as_deref(), tank, &mut seen);
        // Every soldier of ours wears his icon over his head, framed in the squad's colour (iteration 114).
        for (si, sq) in inf.squads.iter().enumerate() {
            if sq.side != Side::Player {
                continue;
            }
            // the refugees we escort: a green dot over each (js missions.js escort `tags`)
            if sq.ward {
                for m in sq.soldiers.iter().filter(|m| m.alive()) {
                    if let Some(p) = to_screen(cam, gt, Vec3::new(m.pos.x, m.y + 2.6, m.pos.y), s) {
                        paint.circle(p.x, p.y, 3.0, Some(hex("#c8f07a")), None);
                    }
                }
                continue;
            }
            // the director's 16 px symbol (Units_Small, interface v01) over his head, its foot above it so it never
            // covers him, see-through where it lies over another man or another symbol
            let heads: Vec<Vec2> = inf
                .squads
                .iter()
                .flat_map(|q| q.soldiers.iter())
                .filter(|m| m.alive())
                .filter_map(|m| to_screen(cam, gt, Vec3::new(m.pos.x, m.y + 1.0, m.pos.y), s))
                .collect();
            let icons: Vec<(usize, Rect)> = sq
                .soldiers
                .iter()
                .enumerate()
                .filter(|(_, m)| m.alive())
                .filter_map(|(j, m)| to_screen(cam, gt, Vec3::new(m.pos.x, m.y + 0.7 + 1.8, m.pos.y), s).map(|p| (j, Rect::new(p.x.round() - 8.0, p.y.round() - 16.0, p.x.round() + 8.0, p.y.round()))))
                .collect();
            for (k, &(j, r)) in icons.iter().enumerate() {
                let m = &sq.soldiers[j];
                let role = cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str());
                let over = icons.iter().enumerate().any(|(o, (_, q))| o != k && !r.intersect(*q).is_empty()) || heads.iter().any(|hp| r.contains(*hp));
                let tint = Color::WHITE.with_alpha(if over { 0.35 } else { 1.0 });
                match super::v01::role_cell(role) {
                    Some(cell) => paint.v01_sprite("Units_Small", Some(Rect::new(cell as f32 * 16.0, 0.0, cell as f32 * 16.0 + 16.0, 16.0)), r.min.x, r.min.y, 16.0, 16.0, tint),
                    None => unit_icon(&mut paint, role, r.center().x, r.center().y, 13.0, alpha(hex("#a8d870"), 0.9), alpha(sq_color(inf.number(si) - 1), 0.9), false),
                }
                rank_pips(&mut paint, r.center().x, r.min.y - 3.0, soldier_rank(run.as_deref(), link.as_deref(), si, j), 0.85);
                if m.morale < cfg.ai.morale.shaken {
                    paint.text("!", r.max.x + 3.0, r.center().y, 11.0, hex("#f0a040"), Align::Center);
                }
            }
        }
        // Bars over units: hurt or selected; a raider only while seen.
        for (si, sq) in inf.squads.iter().enumerate() {
            let selected = inf.selected == Some(si);
            for (mi, m) in sq.soldiers.iter().enumerate() {
                if !m.alive() || !seen.get(si).and_then(|v| v.get(mi)).copied().unwrap_or(true) {
                    continue;
                }
                if !(selected || m.hp < m.max_hp - 0.5) {
                    continue;
                }
                let Some(p) = to_screen(cam, gt, Vec3::new(m.pos.x, m.y + 2.6, m.pos.y), s) else { continue };
                let col = if sq.side == Side::Raider { hex("#e0503a") } else { hex("#8fd86a") };
                paint.bar(p.x - 11.0, p.y, 22.0, 4.0, m.hp / m.max_hp, col, None);
            }
        }
        // Bars over the Horde's vehicles (P15 (e), hud.js): a hurt one's, 36 px; the Chief's long bar, 80 px, once his
        // band is alert; a warlord's name over his.
        if let Some(fleet) = &fleet {
            for v in fleet.vehs.iter().filter(|v| v.hit.alive() && seen_vehs.as_deref().is_none_or(|sv| sv.shows(v.d.id))) {
                let big = fleet.defs.get(v.kind).is_some_and(|d| d.has("big_bar"));
                let alert = v.band.and_then(|bi| battle.as_ref().and_then(|b| b.bands.get(bi))).is_some_and(|b| b.state != crate::systems::ai::BandState::Calm) || v.foe.is_some();
                if !(v.hit.hp < v.hit.max_hp - 0.5 || (big && alert) || v.title.is_some()) {
                    continue;
                }
                let Some(p) = to_screen(cam, gt, Vec3::new(v.d.pos.x, v.y + 3.6, v.d.pos.y), s) else { continue };
                let w = if big { 80.0 } else { 36.0 };
                paint.bar(p.x - w / 2.0, p.y, w, if big { 7.0 } else { 4.0 }, v.hit.hp / v.hit.max_hp, hex("#e0503a"), None);
                if let Some(t) = &v.title {
                    paint.text(t.to_uppercase(), p.x, p.y - 8.0, 12.0, hex("#ff8a6a"), Align::Center);
                }
            }
        }
        // In the command mode each squad's number over its first man.
        if cmd {
            for (si, sq) in inf.squads.iter().enumerate() {
                if sq.side != Side::Player || sq.ward {
                    continue;
                }
                // its own number (Infantry::number), the card's
                let k = inf.number(si);
                let col0 = sq_color(k - 1);
                let Some(m) = sq.soldiers.iter().find(|m| m.alive()) else { continue };
                let Some(p) = to_screen(cam, gt, Vec3::new(m.pos.x, m.y + 3.4, m.pos.y), s) else { continue };
                let heard = tank.is_none_or(|t| inf.in_radio(si, t.pos, &cfg.infantry));
                let col = if heard { col0 } else { hex("#8a7a68") };
                let sel = inf.selected == Some(si);
                paint.rrect(p.x - 9.0, p.y - 9.0, 18.0, 18.0, 4.0, Some(if sel { col } else { rgba(16, 14, 12, 0.8) }), Some(col));
                paint.text((k).to_string(), p.x, p.y + 1.0, 12.0, if sel { hex("#101010") } else { col }, Align::Center);
            }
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
type TankParts<'w> = (Option<Res<'w, crate::systems::heavy::Heavy>>, Option<Res<'w, crate::systems::heavy::HeavyCfg>>, Option<Res<'w, crate::systems::own_damage::OwnDamage>>, Option<Res<'w, crate::systems::active::Actives>>);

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
    (heavy, hcfg, _, actives): TankParts,
    lay: Res<super::ui_layout::UiLayout>,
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
    p.command(ix0, iy0, iw0, ih0, format!("Integrità del carro: {:.0} su {:.0}", hp.max(0.0), max));
    // the workshop's button with the scrap (its gear still the old one) and the game menu's wrench (interface v01)
    let (sx, sy) = super::v01::WORKSHOP_SHIFT;
    let ws = &v.slots.workshop;
    for (i, name) in ["WORKSHOP_BUTTON_0", "WORKSHOP_BUTTON_1"].into_iter().enumerate() {
        let [x, y, _, _] = v.pieces[name];
        p.piece_at(name, x + sx, y + sy, Color::WHITE);
        if i == 0
            && let Some(art) = p.art.clone()
        {
            p.image(&art.gear, x + sx + 8.0, y + sy + 6.0, 20.0, 22.0, Color::WHITE, 0.0);
        }
    }
    p.ink_text(scrap.map_or(0, |s| s.0).to_string(), ws.num[0] + ws.num[2] - 1.0 + sx, ws.num[1] + sy, Color::BLACK, Align::Right);
    let [bx, by, bw, bh] = ws.scrap;
    p.command(bx + sx, by + sy, bw, bh, "Apri l'officina del carro (K)");
    if p.hover(bx + sx, by + sy, bw, bh) && p.click {
        p.click = false;
        ui.want_tank = true;
    }
    let [bx, by, bw, bh] = ws.menu;
    p.command(bx + sx, by + sy, bw, bh, "Apri il menù del gioco (Esc)");
    if p.hover(bx + sx, by + sy, bw, bh) && p.click {
        p.click = false;
        ui.want_pause = true;
    }
    // the raiders' cones (design/percezione-informazione.md §7, P5): a cone drawn in the white button, struck out when
    // they are off
    let cn = &t.cones;
    let on = cones.as_deref().is_none_or(|c| c.0);
    ftl::white_box(p, cn.x, cn.y, cn.w, cn.h, pal);
    let (ax, ay) = (cn.x + 7.0, cn.y + cn.h / 2.0);
    let (bx, top, bot) = (cn.x + cn.w - 7.0, cn.y + 7.0, cn.y + cn.h - 7.0);
    p.line(ax, ay, bx, top, pal.bg, 2.0);
    p.line(ax, ay, bx, bot, pal.bg, 2.0);
    p.line(bx, top, bx, bot, pal.bg, 2.0);
    if !on {
        p.line(cn.x + 5.0, cn.y + cn.h - 5.0, cn.x + cn.w - 5.0, cn.y + 5.0, pal.bad, 2.0);
    }
    p.command(cn.x, cn.y, cn.w, cn.h, if on { "Nascondi i coni dei predoni visti (L)" } else { "Mostra i coni dei predoni visti (L)" });
    if p.hover(cn.x, cn.y, cn.w, cn.h) && p.click {
        p.click = false;
        ui.want_cones = true;
    }
    // the reload: a bar filling in the white frame, the coax's heat a thin line at its foot
    let reload = cfg.gun.reload_s;
    let rk = if gun.reload > 0.0 { 1.0 - gun.reload / reload } else { 1.0 };
    let (ht, jam) = battle.as_deref().map_or((0.0, false), |b| (b.coax_heat, b.coax_jam));
    // the director's loading bar (interface v01): full and green when loaded, grey filling while reloading
    p.piece("LOADING_AMMO", Color::WHITE);
    let [ix, iy, iw, ih] = v.slots.reload_fill;
    if gun.reload > 0.0 {
        p.fill_rect(ix, iy, iw, ih, pal.bg);
        p.fill_rect(ix, iy, (iw * rk).round(), ih, pal.dim);
    }
    if ht > 0.0 {
        p.fill_rect(ix, iy + ih - 2.0, (iw * ht).round(), 2.0, if jam { pal.bad } else { pal.level });
    }
    let [rx, ry, rw, rh] = v.pieces["LOADING_AMMO"];
    p.command(rx, ry, rw, rh, if gun.reload > 0.0 { "Cannone in ricarica" } else { "Cannone carico" });
    // A heavy weapon: its charge, heat, battery or rockets (js/systems/heavyweapons.js `heavyHudLine`) in place of the
    // rounds; else the rounds, up to four kinds: the loaded one filled with its colour (Tab changes it).
    let heavy_line = heavy.as_deref().zip(hcfg.as_deref()).filter(|(h, _)| h.kind.is_some()).and_then(|(h, c)| crate::systems::heavy::hud_line(h, c, gun.reload));
    if let Some((s, col, f, bc)) = heavy_line {
        let [ax, ay, aw, ah] = v.pieces["AMMO"];
        p.text(s, ax + 4.0, ay + ah / 2.0, 12.0, hex(col), Align::Left);
        if let Some(f) = f {
            p.bar(ax + aw - 60.0, ay + ah / 2.0 - 4.0, 60.0, 9.0, f.clamp(0.0, 1.0), hex(bc), None);
        }
    } else {
        let kinds: Vec<usize> = (0..cfg.shell.len()).filter(|&i| gun.ammo.get(i).copied().unwrap_or(0) > 0 || gun.loaded == i || cfg.shell[i].id != "inc").take(ftl::ROUNDS).collect();
        // the director's four boxes (interface v01), each in its round's colour: loaded, filled with it, the letters
        // black and the count on black; else framed in it, the letters in it; grey when spent
        for (j, &i) in kinds.iter().enumerate() {
            let (Some(off), Some(on)) = (v.slots.ammo.get(j), v.slots.ammo_selected.get(j)) else { break };
            let sh = &cfg.shell[i];
            let n = gun.ammo.get(i).copied().unwrap_or(0);
            let col = if n > 0 { pal.shell(&sh.id) } else { pal.dim };
            let tag = round_tag(&cfg.shell, i);
            let num_col = if n > 0 { pal.text } else { pal.dim };
            let slot = if gun.loaded == i {
                p.piece(&format!("AMMO_SELECTED_{j}"), col);
                p.ink_text(tag, on.tag[0], on.tag[1], Color::BLACK, Align::Left);
                on
            } else {
                p.piece(&format!("AMMO_{j}"), col);
                p.ink_text(tag, off.tag[0], off.tag[1], col, Align::Left);
                off
            };
            p.ink_text(n.to_string(), slot.num[0] + slot.num[2] - 1.0, slot.num[1], num_col, Align::Right);
            let [cx, cy, cw, ch] = slot.frame;
            p.command(cx, cy, cw, ch, format!("{}: {} colpi (clic o Tab)", sh.name, n));
            if p.hover(cx, cy, cw, ch) && p.click {
                p.click = false;
                controls.pick = Some(i);
            }
        }
    }
    // the pace: walking with the infantry or full speed (Caps Lock), a click switches it
    let fast = controls.drive.fast;
    let sp = &t.speed;
    if ftl::button(p, sp.x, sp.y, sp.w, sp.h, if fast { "MASSIMA" } else { "PASSO" }, sp.size, pal.level, false, true, pal, "Velocità del carro: passo della fanteria o massima (Bloc Maiusc)") {
        controls.drive.fast = !fast;
    }
    // The advanced systems: key, name, recharge (an active one fills as it gets ready again, js `sysWait`).
    let sy = &t.systems;
    for (i, id) in lo.systems.iter().enumerate() {
        let Some(sd) = cat.system(id) else { continue };
        let bw = ((sy.w - sy.gap * 5.0) / 6.0).floor();
        let (bx, by) = (sy.x + i as f32 * (bw + sy.gap), sy.y);
        let wait = if sd.active { actives.as_deref().map_or(0.0, |a| a.wait(id)) } else { 0.0 };
        let armed = actives.as_deref().is_some_and(|a| a.armed.as_ref().is_some_and(|x| &x.0 == id));
        let edge = if armed { pal.xp } else if sd.active { pal.text } else { pal.dim };
        p.frame1(bx, by, bw, sy.h, edge, pal.bg);
        if wait > 0.0 && sd.cd > 0.0 {
            p.fill_rect(bx + 1.0, by + 1.0, ((bw - 2.0) * (1.0 - wait / sd.cd)).round(), sy.h - 2.0, pal.empty);
        }
        let key = if sd.active { lo.sys_key(&cat, id) } else { None };
        let short: String = sd.short.chars().take(if key.is_some() { 3 } else { 4 }).collect::<String>().to_uppercase();
        let label = key.map_or(short.clone(), |k| format!("{k}{short}"));
        p.text_px(label, (bx + bw / 2.0).round(), (by + sy.h / 2.0).round(), sy.size, edge, Align::Center);
        p.command(bx, by, bw, sy.h, match key {
            Some(k) => format!("{} ({k})", sd.name),
            None => sd.name.clone(),
        });
    }
    // The mode tag: none while an encounter's window is open (the game is paused but Space does not resume).
    let w = p.w;
    let Some(cmd) = mode_tag(cmd, enc.is_some_and(|e| e.open.is_some())) else { return Ok(()) };
    if cmd && super::aids::radio_on(&vt) {
        // the radio's own banner (aids.rs draw_radio_aids)
    } else if cmd {
        // over the squads' row, the radio having the top (interface v01; the banner is not drawn yet)
        p.rrect(w / 2.0 - 170.0, BANNER_Y, 340.0, 26.0, 6.0, Some(rgba(70, 52, 16, 0.94)), Some(hex("#ffd27a")));
        p.text("PAUSA TATTICA · ordini · WASD vista · Spazio riprende", w / 2.0, BANNER_Y + 13.0, 13.0, hex("#ffd27a"), Align::Center);
    } else {
        p.rrect(w / 2.0 - 140.0, BANNER_Y, 280.0, 26.0, 6.0, Some(if cmd { rgba(18, 56, 58, 0.88) } else { rgba(60, 40, 22, 0.88) }), Some(hex("#d9a35a")));
        p.text("CARRO · F tenuto: radio · Spazio: pausa", w / 2.0, BANNER_Y + 13.0, 13.0, hex("#ffd9a0"), Align::Center);
    }
    Ok(())
}

/// The mode's banner's top: over the squads' row of cards (interface v01), the radio having the top of the screen.
pub const BANNER_Y: f32 = 590.0;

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
    Option<ResMut<'w, crate::systems::solo::GoSolo>>,
);

/// The squads' cards, the radio log, the keys and the end screen (js/hud.js `drawHUD`, second part, and `drawEnd`).
#[allow(clippy::too_many_arguments)]
pub fn draw_cards_and_log(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
    vt: Res<Time<Virtual>>,
    real: Res<Time<Real>>,
    mut ui: ResMut<UiState>,
    lo: Option<Res<Loadout>>,
    (mut inf, mission, mut battle, scrap): CardsFight,
    log: Res<RadioLog>,
    (run, link): RankSrc,
    (jobs, content, mut jfloats, mut sfx, mut solo): CardsJobs,
    tanks: Query<&Tank>,
    mut form: Option<ResMut<TankFormation>>,
    mut pick: Option<ResMut<crate::systems::jobs::JobPick>>,
    (recon, following, mut ask): (Option<Res<crate::campaign::recon::Recon>>, Option<Res<super::ordermenu::Following>>, Option<ResMut<CardAsk>>),
    lay: Res<super::ui_layout::UiLayout>,
) -> Result<(), String> {
    if *screen != Screen::Play {
        return Ok(());
    }
    let p = &mut *paint;
    let (w, h) = (p.w, p.h);
    let cmd = command_mode(&vt, *screen, mission.as_deref());
    let tank = tanks.single().ok();
    // a soldier's line under the mouse (js `drawXpTip`) and a Job taken on the choice (js `jobPickInput`)
    let mut tip: Option<(String, bool, f32)> = None;
    let mut take: Option<(usize, usize, String)> = None;
    // a click on a card: its posture tag cycles the posture, the rest selects the squad (js squads.js:1060)
    let (mut cycle, mut choose): (Option<usize>, Option<(usize, bool, bool)>) = (None, None);
    let mut cards: Vec<Rect> = Vec::new();
    // The squads' cards of the FTL-like panel (design/interfaccia.md, the director's prototype of 2026-12-07), under
    // the tank's block: the formation's button beside the pace's, then a card a squad with its buttons on the right.
    let mut hot: Option<(usize, usize, f32)> = None;
    if let Some(inf) = inf.as_deref() {
        // The squads' cards (the director's drawing; the numbers in config/interfaccia.json), the card's pieces from
        // its corner; the formation's button sits in the tank's rows.
        let (lt, c, pal) = (&lay.l.tank, &lay.l.card, &lay.pal);
        let nsys = lo.as_ref().map_or(0, |l| l.systems.len());
        let mut y = lay.l.cards_y(nsys > 0);
        let key = |id: &str| cfg.infantry.orders.rows.iter().find(|r| r.id == id).map(|r| r.key.clone()).filter(|k| !k.is_empty());
        let hint = |text: &str, k: Option<String>| k.map_or(text.to_owned(), |k| format!("{text} ({k})"));
        // Phase 6, slice 3 (js hud.js:417-420): the formation of the squads following the tank; a click, the next.
        if let Some(f) = form.as_mut() {
            f.button = None;
        }
        if let Some(f) = form.as_mut().filter(|_| !inf.ours().is_empty()) {
            let lab = f.name(cfg.infantry.form.posts > 0).to_uppercase();
            let b = &lt.formation;
            let fi = crate::systems::formation::Formation::ALL.iter().position(|x| *x == f.form).unwrap_or(0);
            if ftl::button(p, b.x, b.y, b.w, b.h, &lab, b.size, pal.form(fi), false, true, pal, "Formazione delle squadre che seguono il carro: un clic la cambia") {
                f.cycle();
            }
            f.button = Some(Rect::new(b.x, b.y, b.x + b.w, b.y + b.h));
        }
        let orders = super::aids::orders_on(&vt);
        for (si, sq) in inf.squads.iter().enumerate() {
            // a squad emptied by a regroup keeps its place in the list and shows no card
            if sq.side != Side::Player || sq.ward || sq.soldiers.is_empty() {
                continue;
            }
            // its own number (Infantry::number): another squad gone does not change it
            let k = inf.number(si);
            let col = pal.squad(k - 1);
            let heard = tank.is_none_or(|t| inf.in_radio(si, t.pos, &cfg.infantry));
            let alive = sq.soldiers.iter().filter(|m| m.alive()).count();
            let sel = sq.picked || inf.selected == Some(si);
            let (ox, oy) = (c.panel.x, y);
            let ink = if heard && alive > 0 { col } else { pal.dim };
            p.frame2(ox, oy, c.panel.w, c.panel.h, ink, pal.card_bg);
            if sel {
                p.pframe(ox + c.strip.x, oy + c.strip.y, c.strip.w, c.strip.h, 0.0, &[1.0], &[], col, col);
            }
            p.text_px(format!("{k} {}", sq.name.to_uppercase()), ox + c.name.x, oy + c.name.y, c.name.size, ink, Align::Left);
            let tag = posture_tags(p, sq, ox, oy, c, pal);
            p.command(tag.min.x, tag.min.y, tag.width(), tag.height(), "Postura della squadra: un clic la cambia (X)");
            if p.click && tag.contains(p.mouse) {
                p.click = false;
                cycle = Some(si);
            }
            let mm = &c.men;
            for (j, m) in sq.soldiers.iter().enumerate() {
                let (ix, iy) = (ox + mm.x + j as f32 * mm.step, oy + mm.y);
                let role = cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str());
                let level = m.job.rank.max(soldier_rank(run.as_deref(), link.as_deref(), si, j)).min(3) * u32::from(role != "recruit");
                // experience toward the next level, gold when a new Job waits; a click on him opens the choice
                let prog = (m.alive() && !m.inside()).then(|| jobs.as_deref().and_then(|jb| jb.rules.progress(role, cfg.role.get(m.role).map_or("", |r| r.name.as_str()), &m.job))).flatten();
                let ready = prog.as_ref().is_some_and(|g| g.1);
                let st = if !m.alive() {
                    ftl::ManState::Dead
                } else if m.sup >= cfg.ai.sup.pinned {
                    ftl::ManState::Pinned
                } else if m.sup >= cfg.ai.sup.suppressed {
                    ftl::ManState::Suppressed
                } else if ready {
                    ftl::ManState::Ready
                } else {
                    ftl::ManState::Well
                };
                let f = (m.hp / m.max_hp).max(0.0);
                ftl::soldier(p, mm, role, ix, iy, st, level, m.morale / 100.0, m.morale < cfg.ai.morale.shaken, f, prog.as_ref().map(|g| g.0), pal);
                if !m.alive() {
                    continue;
                }
                let mid = iy + mm.size / 2.0;
                if p.hover(ix, iy, mm.size, mm.size) {
                    hot = Some((si, j, mid));
                    if let Some((_, ready, line)) = prog {
                        tip = Some((line, ready, mid));
                        if ready
                            && p.click
                            && let Some(pk) = pick.as_deref_mut()
                        {
                            p.click = false;
                            pk.0 = Some((si, j, mid));
                        }
                    }
                }
            }
            let moving = sq.soldiers.iter().any(|m| m.alive() && !m.path.is_empty());
            // the order line in the JS's words (js hud.js:467-468, porting-gaps/ui-comandi.md row 11)
            let on_recon = recon.as_deref().and_then(|r| r.on.get(si)).and_then(|o| o.as_ref()).map(|o| o.halt);
            let follows = following.as_deref().is_some_and(|f| f.on(si));
            let ord = super::cards::order_label(sq, follows, on_recon, moving);
            p.text_px(if heard { ord.to_uppercase() } else { "FUORI PORTATA".to_owned() }, ox + c.status.x, oy + c.status.y, c.status.size, if heard { pal.dim } else { pal.bad }, Align::Right);
            // its buttons (the director's drawing): ▲ get on, ▼ get off with anyone aboard; ▶ follow the tank. They
            // give the orders as their keys do, in the pause or with the radio (F), to a squad in reach.
            let live = orders && heard && alive > 0;
            let aboard = sq.soldiers.iter().any(|m| m.alive() && !m.afoot());
            let sd = &c.side;
            let buttons = [
                (if aboard { 1 } else { 0 }, "board", false, hint(if aboard { "Scendi dal mezzo" } else { "Sali sul mezzo" }, key("board"))),
                (2, "follow", follows, hint("Segui il carro", key("follow"))),
            ];
            for (b, (dir, id, on, why)) in buttons.into_iter().enumerate() {
                let (bx, by) = (ox + sd.x, oy + sd.y + b as f32 * (sd.h + sd.gap));
                let why = if live { why } else if !heard { "Fuori portata radio".to_owned() } else { format!("{why}: in pausa tattica o tenendo F") };
                if ftl::button(p, bx, by, sd.w, sd.h, "", 0.0, col, on, live, pal, &why) {
                    if let Some(a) = ask.as_deref_mut() {
                        a.0.push((si, id));
                    }
                }
                if !live {
                    p.command(bx, by, sd.w, sd.h, why);
                }
                ftl::arrow(p, bx + sd.w / 2.0, by + sd.h / 2.0, sd.size, dir, if on { Color::BLACK } else if live { col } else { pal.dim });
            }
            let card = Rect::new(ox, oy, ox + c.panel.w, oy + c.panel.h);
            p.solid(ox, oy, c.panel.w, c.panel.h);
            if p.click && card.contains(p.mouse) {
                p.click = false;
                choose = Some((si, heard, alive > 0));
            }
            cards.push(card);
            y += c.panel.h + c.panel.gap;
        }
        // The squads' row (interface v01, design/interfaccia-v01.md): at the foot, four cards a squad in its colour,
        // each the role, the rank's pips, the portrait (a test one till they are made) and the health bar emptying
        // from the top (orange under 75%, red under 25%); an empty place the card alone. A click selects the squad.
        let cv = &super::v01::layout().slots.cards;
        // the card under the mouse: its corner, its squad's tint and whether its soldier lives
        let mut over: Option<(f32, f32, Color, bool)> = None;
        for (si, sq) in inf.squads.iter().enumerate() {
            if sq.side != Side::Player || sq.ward || sq.soldiers.is_empty() {
                continue;
            }
            let k = inf.number(si);
            let heard = tank.is_none_or(|t| inf.in_radio(si, t.pos, &cfg.infantry));
            let alive = sq.soldiers.iter().filter(|m| m.alive()).count();
            let tint = if heard && alive > 0 { pal.squad(k - 1) } else { pal.dim };
            let mut row: Option<Rect> = None;
            for j in 0..super::v01::Cards::PER_SQUAD {
                let Some((bx, cx)) = cv.slot(k - 1, j) else { break };
                let y = cv.y;
                p.v01_sprite("HEALTH_BAR", None, bx, y, cv.bar_w, cv.h, Color::WHITE);
                p.v01_sprite("CARD", None, cx, y, cv.card_w, cv.h, tint);
                let r = Rect::new(bx, y, cx + cv.card_w, y + cv.h);
                row = Some(row.map_or(r, |o| o.union(r)));
                let Some(m) = sq.soldiers.get(j) else { continue };
                let role = cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str());
                let f = if m.alive() { (m.hp / m.max_hp).clamp(0.0, 1.0) } else { 0.0 };
                let [ix, iy, iw, ih] = cv.bar_inner;
                let lit = (ih * f).round();
                let band = match super::v01::health_band(f) {
                    super::v01::HealthBand::Good => pal.ok,
                    super::v01::HealthBand::Hurt => pal.level,
                    super::v01::HealthBand::Bad => pal.bad,
                };
                p.fill_rect(bx + ix, y + iy + ih - lit, iw, lit, band);
                if m.alive()
                    && let Some(cell) = super::v01::role_cell(role)
                {
                    let [sx, sy, sw, sh] = cv.icon;
                    let src = Rect::new(cell as f32 * sw, 0.0, (cell + 1) as f32 * sw, sh);
                    p.v01_sprite("UNIT_SYMBOLS", Some(src), cx + sx, y + sy, sw, sh, Color::WHITE);
                }
                let level = m.job.rank.max(soldier_rank(run.as_deref(), link.as_deref(), si, j)).min(3) * u32::from(role != "recruit");
                for [px, py] in cv.pips.iter().take(level as usize) {
                    p.v01_sprite("PIP", None, cx + px, y + py, 8.0, 8.0, Color::WHITE);
                }
                let [qx, qy, qw, qh] = cv.portrait;
                p.v01_sprite("PORTRAIT_TEST", None, cx + qx, y + qy, qw, qh, if m.alive() { Color::WHITE } else { pal.dim });
                if Rect::new(cx, y, cx + cv.card_w, y + cv.h).contains(p.mouse) {
                    over = Some((cx, y, tint, m.alive()));
                }
            }
            if let Some(r) = row {
                p.solid(r.min.x, r.min.y, r.width(), r.height());
                p.command(r.min.x, r.min.y, r.width(), r.height(), format!("{}: un clic la sceglie", super::ordermenu::squad_label(&sq.name)));
                if p.click && r.contains(p.mouse) {
                    p.click = false;
                    choose = Some((si, heard, alive > 0));
                }
            }
        }
        // the detail card (SQUAD_Soldier_Detail, the director's answer R20): over the card under the mouse, from its
        // corner rightwards over the cards beside it, the big portrait (a test one till they are made) and the black
        // box the director will fill
        if let Some((cx, y, tint, alive)) = over {
            let d = &super::v01::layout().slots.detail;
            p.v01_sprite("DETAIL", None, cx, y, d.w, d.h, tint);
            let [qx, qy, qw, qh] = d.portrait;
            p.v01_sprite("PORTRAIT_DETAIL_TEST", None, cx + qx, y + qy, qw, qh, if alive { Color::WHITE } else { pal.dim });
        }
        // the soldier under the mouse: his card, level with him, right of the card's buttons
        if let Some((si, j, mid)) = hot.filter(|_| pick.as_deref().is_none_or(|k| k.0.is_none()))
            && let Some(m) = inf.squads.get(si).and_then(|q| q.soldiers.get(j))
        {
            let sc = &lay.l.soldier;
            let col = pal.squad(inf.number(si) - 1);
            let role = cfg.role.get(m.role);
            let kind = role.map_or("rifle", |r| r.id.as_str());
            let (cx, cy) = (c.panel.x + c.side.x + c.side.w + sc.panel.x, (mid - sc.panel.h / 2.0).round());
            p.frame2(cx, cy, sc.panel.w, sc.panel.h, col, pal.bg);
            p.icon(kind, cx + sc.icon.x, cy + sc.icon.y, 24.0, pal.text, false);
            p.text_px(role.map_or(String::new(), |r| r.name.to_uppercase()), cx + sc.name.x, cy + sc.name.y, sc.name.size, pal.text, Align::Left);
            let line = |p: &mut Paint, b: &super::ui_layout::Bx, label: &str, k: f32, c: Color| {
                if sc.labels.size > 0.0 {
                    p.text_px(label, cx + sc.labels.x, (cy + b.y + b.h / 2.0).round(), sc.labels.size, pal.dim, Align::Left);
                }
                let lit = (b.w * k.clamp(0.0, 1.0)).round();
                p.fill_rect(cx + b.x, cy + b.y, lit, b.h, c);
                p.fill_rect(cx + b.x + lit, cy + b.y, b.w - lit, b.h, pal.empty);
            };
            let hk = (m.hp / m.max_hp).max(0.0);
            line(p, &sc.health, "SALUTE", hk, if hk > 0.3 { pal.ok } else { pal.bad });
            line(p, &sc.morale, "MORALE", m.morale / 100.0, if m.morale < cfg.ai.morale.shaken { pal.bad } else { pal.morale });
            if let Some((f, ..)) = jobs.as_deref().and_then(|jb| jb.rules.progress(kind, role.map_or("", |r| r.name.as_str()), &m.job)) {
                line(p, &sc.xp, "ESPERIENZA", f, pal.xp);
            }
        }
    }
    if let Some(inf) = inf.as_deref() {
        // the open choice: a row per Job it offers, with what it does or why not (js `drawJobPick`)
        if let Some((si, j, py)) = pick.as_deref().and_then(|k| k.0)
            && let Some(jb) = jobs.as_deref()
        {
            let m = inf.squads.get(si).and_then(|q| q.soldiers.get(j));
            let kind = m.and_then(|m| cfg.role.get(m.role)).map_or("", |r| r.id.as_str());
            let opts: Vec<String> = m.filter(|m| m.alive()).map_or(Vec::new(), |m| jb.rules.options(kind, m.job.rank).to_vec());
            if opts.is_empty() {
                if let Some(k) = pick.as_deref_mut() {
                    k.0 = None;
                }
            } else if let Some(m) = m {
                let name_of = |k: &str| cfg.role.iter().find(|r| r.id == k).map_or(k.to_owned(), |r| r.name.clone());
                let (pw, rh) = (330.0, 40.0);
                let ph = 30.0 + opts.len() as f32 * rh;
                let (px, py) = (lay.l.card.panel.x + lay.l.card.side.x + lay.l.card.side.w + lay.l.soldier.panel.x, (py - 20.0).min(h - ph - 8.0).max(8.0));
                p.rrect(px, py, pw, ph, 6.0, Some(rgba(24, 18, 14, 0.96)), Some(hex("#ffd36a")));
                p.text(format!("{} {}: scegli il nuovo incarico", name_of(kind), crate::systems::jobs::JOB_LEVELS[m.job.rank.min(3) as usize]), px + 12.0, py + 15.0, 12.0, hex("#ffd9a0"), Align::Left);
                let kinds: Vec<String> = inf.squads[si].soldiers.iter().enumerate().filter(|(i, o)| *i != j && o.alive()).map(|(_, o)| cfg.role.get(o.role).map_or(String::new(), |r| r.id.clone())).collect();
                let ours = inf.squads.iter().filter(|q| q.side == Side::Player && !q.ward).count();
                let mut chosen = None;
                for (i, k) in opts.iter().enumerate() {
                    // a new sniper in a big squad leaves it for one of his own (js `jobBlock`; crate::systems::solo)
                    let why = crate::systems::jobs::job_block(&jb.trade, &kinds, k, ours, name_of);
                    let leaves = k == "sniper" && kinds.len() + 1 > jb.trade.sniper_team;
                    let (rx, ry, rw, rhh) = (px + 6.0, py + 26.0 + i as f32 * rh, pw - 12.0, rh - 4.0);
                    let on = p.hover(rx, ry, rw, rhh);
                    p.rrect(rx, ry, rw, rhh, 4.0, Some(if on && why.is_none() { rgba(255, 211, 106, 0.18) } else { rgba(0, 0, 0, 0.3) }), Some(if on && why.is_none() { hex("#ffd36a") } else { hex("#5a4030") }));
                    unit_icon(p, k, rx + 18.0, ry + rhh / 2.0, 20.0, if why.is_some() { hex("#6a5a50") } else { hex("#a8d870") }, hex("#5a4030"), false);
                    p.text(name_of(k), rx + 36.0, ry + 11.0, 13.0, if why.is_some() { hc::DIM } else { hc::TEXT }, Align::Left);
                    let desc = why.clone().unwrap_or_else(|| {
                        if leaves {
                            "Lascia la squadra: battitore libero, con al più un compagno.".to_owned()
                        } else {
                            content.as_deref().and_then(|c| c.text(&format!("unit.{k}.desc"))).unwrap_or_default().to_owned()
                        }
                    });
                    let line = Paint::wrap(&desc, rw - 44.0, 11.0).into_iter().next().unwrap_or_default();
                    p.text(line, rx + 36.0, ry + 26.0, 11.0, if why.is_some() { hex("#e0a070") } else { hc::DIM }, Align::Left);
                    if on && p.click {
                        chosen = Some((k.clone(), why));
                    }
                }
                if p.click {
                    p.click = false;
                    match chosen {
                        Some((k, None)) => take = Some((si, j, k)),
                        Some((_, Some(why))) => {
                            if let Some(b) = battle.as_deref_mut() {
                                b.say("Radio", &why);
                            }
                        }
                        None => {}
                    }
                    if let Some(k) = pick.as_deref_mut() {
                        k.0 = None;
                    }
                }
            }
        } else if let Some((line, ready, iy)) = tip {
            let tw = Paint::measure(&line, 12.0, false) + 20.0;
            let tx = lay.l.card.panel.x + lay.l.card.side.x + lay.l.card.side.w + lay.l.soldier.panel.x;
            p.fill_rect(tx, iy + 30.0, tw, 22.0, lay.pal.bg);
            p.stroke_rect(tx + 1.0, iy + 31.0, tw - 2.0, 20.0, if ready { lay.pal.xp } else { lay.pal.dim }, 2.0);
            p.text(line, tx + 10.0, iy + 41.0, 12.0, lay.pal.text, Align::Left);
        }
    }
    p.cards = cards;
    if let Some(inf) = inf.as_deref_mut() {
        if let Some(si) = cycle {
            let next = inf.squads[si].posture.next();
            inf.squads[si].posture = next;
            if let Some(b) = battle.as_deref_mut() {
                b.say(&inf.squads[si].name, &format!("Regola di fuoco: {}.", next.names().0.to_lowercase()));
            }
        }
        // js `selectSquad`: nobody left answers, out of the radio's reach it does not hear
        if let Some((si, heard, alive)) = choose {
            let name = inf.squads[si].name.clone();
            if !alive {
                if let Some(b) = battle.as_deref_mut() {
                    b.say("Radio", &format!("{name}: nessuno risponde."));
                }
            } else if !heard {
                if let Some(b) = battle.as_deref_mut() {
                    b.say(&name, "Fuori portata radio.");
                }
            } else {
                inf.pick(Some(si), false);
            }
        }
    }
    // the Job taken (js `setJob`): the new Job's weapon and look at level 0, the share of health he had
    if let (Some((si, j, k)), Some(inf), Some(jb)) = (take, inf.as_deref_mut(), jobs.as_deref())
        && let Some(r) = cfg.role.iter().position(|d| d.id == k)
    {
        let squad = inf.squads[si].name.clone();
        let foot = inf.squads[si].soldiers.iter().filter(|o| o.alive()).count();
        let m = &mut inf.squads[si].soldiers[j];
        let mut kind = cfg.role.get(m.role).map_or(String::new(), |d| d.id.clone());
        if jb.rules.set_job(&mut kind, &mut m.job, &k) {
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
            // a sniper in a squad too big for him leaves it for one of his own (js jobs.js:38; crate::systems::solo)
            if k == "sniper" && foot > jb.trade.sniper_team
                && let Some(g) = solo.as_deref_mut()
            {
                g.0.push((si, j));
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
    let rv = &super::v01::layout().slots.radio;
    let open = ui.radio_open;
    p.piece(if open { "RADIO_EXP" } else { "RADIO" }, Color::WHITE);
    let [px0, py0, pw0, ph0] = if open { rv.panel_open } else { rv.panel };
    p.solid(px0, py0, pw0, ph0);
    let [tx, ty, tw, th] = if open { rv.tab_open } else { rv.tab };
    p.solid(tx, ty, tw, th);
    p.command(tx, ty, tw, th, if open { "Chiudi la radio" } else { "Apri la radio: le ultime righe" });
    if p.hover(tx, ty, tw, th) && p.click {
        p.click = false;
        ui.radio_open = !open;
    }
    let now = real.elapsed_secs();
    let fit = rv.lines(open);
    let right = px0 + pw0 - (rv.text_x - px0);
    let msgs: Vec<_> = log.0.iter().collect();
    let msgs = &msgs[msgs.len().saturating_sub(fit)..];
    for (i, m) in msgs.iter().enumerate() {
        let a = if now - m.t < 8.0 { 1.0 } else { 0.55 };
        let top = rv.line_top + i as f32 * rv.line_step;
        let mut x = rv.text_x;
        if !m.who.is_empty() {
            let who = format!("{}:", m.who);
            x += Paint::measure_px(&who, 14.0) + 4.0;
            p.ink_text(who, rv.text_x, top, alpha(m.col, a), Align::Left);
        }
        let mut line = m.text.clone();
        while x + Paint::measure_px(&line, 14.0) > right && line.pop().is_some() {}
        if line.len() < m.text.len() {
            line.push_str("...");
        }
        p.ink_text(line, x, top, alpha(lay.pal.text, a), Align::Left);
    }
    // The keys (F1).
    let keys_lines = super::squad_view::keys_help(&cfg.infantry.orders);
    let cmd_lines: Vec<&str> = ["WASD vista   Q/E ruota   Rotella zoom   Spazio riprende", "Tasto centrale tenuto: ruota la vista libera", "1-9 squadra   Click sinistro: scegli   Click destro: ordina", "Destro tenuto: menu   Maiusc + destro: tappa"]
        .into_iter()
        .chain(keys_lines.iter().map(String::as_str))
        .chain(["X postura   V tenuto: ordini al mio via (V: via!)"])
        .collect();
    let lines: &[&str] = if cmd {
        &cmd_lines
    } else {
        // js/hud.js drawHUD's lines (the workshop opens at the sector's exit, F3 is a development key: neither here)
        &[
            "WASD: guida   Bloc Maiusc: passo fanteria / massima",
            "Mouse: punta   Click: cannone   Destro: coassiale",
            "Maiusc tenuto + click: segna bersagli (destro toglie)",
            "Tab: proiettile   1-6: sistemi attivi",
            "X: cambia postura (tutte le squadre)",
            "F tenuto: radio, ordini senza fermarsi (F + 1-9 squadra)",
            "V tenuto + ordine: al mio via, V da solo: via",
            "Spazio: modo comando (pausa, ordini)",
            "Q/E: ruota camera   Rotella: zoom   K: carro",
            "Tasto centrale tenuto: ruota la vista libera",
            "G: mappa del settore, poi della regione   P o Esc: pausa",
        ]
    };
    if !ui.help {
        // the way to the keys, where the eye finds it (production/stato-gioco-2026-12-06.md problem 6)
        p.rrect(w - 214.0, h - 38.0, 200.0, 26.0, 5.0, Some(rgba(24, 18, 14, 0.82)), Some(hc::EDGE));
        p.text("F1: comandi   P: pausa", w - 114.0, h - 25.0, 14.0, hc::TEXT, Align::Center);
    } else {
        // the measure runs a little short of the drawn line: a tenth more, so the longest line stays in the panel
        let pw = lines.iter().map(|l| Paint::measure(l, 13.0, false) * 1.1 + 20.0).fold(286.0, f32::max);
        let ph = lines.len() as f32 * 18.0 + 14.0;
        p.panel(w - pw - 14.0, h - ph - 14.0, pw, ph);
        for (i, l) in lines.iter().enumerate() {
            p.text(l.to_string(), w - pw - 4.0, h - ph + 3.0 + i as f32 * 18.0, 13.0, hc::DIM, Align::Left);
        }
    }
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
    (view, real): (Option<Res<super::squad_view::CommandView>>, Res<Time<Real>>),
) {
    let p = &mut *paint;
    if let Some((text, at)) = p.tip.clone() {
        ftl::tooltip(p, &text, at, &lay.l.tooltip, &lay.pal);
    }
    let field = *screen == Screen::Play && super::reticle::on_field(state.as_deref()) && mission.as_deref().is_none_or(|m| m.outcome == Outcome::Playing);
    let command = super::reticle::command_cursor(&vt, menu.as_deref());
    if !field || p.mouse.x < -1e5 || !(command || p.over_ui()) {
        return;
    }
    // an enemy under the mouse, in the world: a raider within a metre and a half, a Horde vehicle within its size
    let enemy = !p.over_ui()
        && controls.mouse.is_some_and(|at| {
            let at = at.xz();
            inf.as_deref().is_some_and(|i| i.squads.iter().filter(|q| q.side == Side::Raider).any(|q| q.soldiers.iter().any(|m| m.alive() && m.pos.distance(at) < 1.5)))
                || fleet.as_deref().is_some_and(|f| f.vehs.iter().any(|v| v.hit.alive() && v.d.pos.distance(at) < v.d.rad + 0.5))
        });
    // the director's cursors (interface v01, design/interfaccia-v01.md): the arrow, hollow over something to click,
    // red with the sight over an enemy; with Shift held (add to the selection, queue the orders) the ⊕ beside it
    let add = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    // the order a right click would give, on the map only: going in (a building, the bay, a vehicle) or out
    let aim = if p.over_ui() { None } else { view.as_deref().and_then(|v| v.aim.as_ref()) };
    let name = cursor_name(enemy, p.hot_ui(), add, aim);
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

fn posture_tags(p: &mut Paint, sq: &crate::systems::infantry::Squad, ox: f32, oy: f32, c: &super::ui_layout::Card, pal: &super::ui_layout::Pal) -> Rect {
    // the director's drawing: the posture a filled tag, black letters; the gait under it
    let (_, short, _) = sq.posture.names();
    let t = &c.posture;
    let pw = Paint::measure_px(short, t.size) + 2.0 * t.pad + 1.0;
    let (px, py) = ((ox + t.x - pw).round(), oy + t.y);
    p.pframe(px, py, pw, t.h, 0.0, &[1.0], &[], pal.posture, pal.posture);
    p.text_px(short.to_uppercase(), (px + t.pad + 1.0).round(), (py + t.h / 2.0).round(), t.size, Color::BLACK, Align::Left);
    let (gs, _) = sq.pace.tag();
    p.text_px(gs.to_uppercase(), ox + c.gait.x, oy + c.gait.y, c.gait.size, pal.gait, Align::Right);
    Rect::new(px, py, px + pw, py + t.h)
}

/// A round's two letters on the rack: the first two of its short name, or its first and last when another round's
/// first two are the same (HEAT beside HE reads "HT", not a second "HE").
///
/// ```
/// use rustline::{content::shells::ShellDef, presentation::hud::round_tag};
/// let d = |id: &str, short: &str| ShellDef { id: id.into(), short: short.into(), name: id.into(), fill: 0.1, frag: 0.0, pierce: false, rack_share: 0.2, fire_k: 0.0, dtype: id.into(), damage_k: 1.0, pen_k: 1.0, inf_k: 1.0, pen_drop_k: 0.0, fuze: "impact".into() };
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
}
