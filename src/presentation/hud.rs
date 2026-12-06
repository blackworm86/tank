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

/// js/systems/squads.js `SQ_COLORS`: the squads' colours, by squad index.
pub const SQ_COLORS: [&str; 6] = ["#4fe3e0", "#ffd36a", "#ff8ad8", "#9fe35a", "#b48cff", "#ff9a4a"];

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
    (fleet, battle): (Option<Res<crate::horde::Fleet>>, Option<Res<crate::systems::combat::Battle>>),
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
            // its colour by its number (Infantry::number), the same on the card, the badge and the minimap
            let col = sq_color(inf.number(si) - 1);
            for (j, m) in sq.soldiers.iter().enumerate().filter(|(_, m)| m.alive()) {
                let Some(p) = to_screen(cam, gt, Vec3::new(m.pos.x, m.y + 0.7 + 1.8, m.pos.y), s) else { continue };
                let role = cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str());
                unit_icon(&mut paint, role, p.x, p.y, 13.0, alpha(hex("#a8d870"), 0.9), alpha(col, 0.9), false);
                rank_pips(&mut paint, p.x, p.y - 8.5, soldier_rank(run.as_deref(), link.as_deref(), si, j), 0.85);
                if m.morale < cfg.ai.morale.shaken {
                    paint.text("!", p.x + 10.0, p.y - 2.0, 11.0, hex("#f0a040"), Align::Center);
                }
            }
            let _ = si;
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
            for v in fleet.vehs.iter().filter(|v| v.hit.alive()) {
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
    (content, pick): (Option<Res<Content>>, Option<Res<crate::systems::hull::HullPick>>),
    (cat, lo, link, scrap): (Option<Res<Catalog>>, Option<Res<Loadout>>, Option<Res<super::interface::LoadoutLink>>, Option<Res<Scrap>>),
    battle: Option<Res<Battle>>,
    mission: Option<Res<Mission>>,
    controls: Res<PlayerControls>,
    tanks: Query<(&Tank, &Gun, Option<&Sight>)>,
    enc: Option<Res<crate::campaign::encounters::Encounters>>,
    (heavy, hcfg, own, actives): TankParts,
    inf: Option<Res<Infantry>>,
) -> Result<(), String> {
    if *screen != Screen::Play {
        return Ok(());
    }
    let Ok((tank, gun, sight)) = tanks.single() else { return Ok(()) };
    let (Some(cat), Some(lo)) = (cat, lo) else { return Ok(()) };
    let base = link.as_ref().map_or_else(|| Base::from_config(&cfg), |l| l.base);
    let st = lo.stats(&base, &cat);
    let cmd = command_mode(&vt, *screen, mission.as_deref());
    let p = &mut *paint;
    // STATO CARRO beside the tank's panel.
    let mm = content.as_ref().and_then(|c| {
        let id = pick.as_ref().map_or(crate::systems::hull::CONFIG_HULL, |p| p.0.as_str());
        let e = c.entry("armour", c.entry("hull", id).and_then(|h| h.text("armour")).unwrap_or(id))?;
        let scale = c.rule("damage", "arm_scale").and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(1.0) as f32;
        let first = |f: &str| e.fields.get(f).and_then(|v| v.as_array()).and_then(|a| a.first()).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).map(|v| v as f32 * scale);
        Some((first("hull_front")?, first("hull_rear")?))
    });
    // the men in the bay (phase 6, slice 4, js hud.js passengers)
    let aboard = inf.as_ref().map_or(0, |i| crate::systems::transport::inside(i));
    draw_armor(p, 252.0, 14.0, tank, mm, st.seats, own.as_deref(), aboard);
    let nsys = lo.systems.len();
    let pb = if nsys > 0 { 110.0 } else { 88.0 };
    p.panel(14.0, 14.0, 230.0, pb + 18.0);
    // The pace (iteration 58): infantry or full speed; Caps Lock switches.
    let fast = controls.drive.fast;
    let py = 14.0 + pb + 6.0;
    p.text("Andatura", 24.0, py, 11.0, hc::DIM, Align::Left);
    p.rrect(80.0, py - 8.0, 78.0, 16.0, 4.0, Some(if fast { rgba(90, 60, 20, 0.85) } else { rgba(40, 70, 30, 0.85) }), Some(if fast { hex("#ffb040") } else { hex("#a8d870") }));
    p.text(if fast { "MASSIMA" } else { "FANTERIA" }, 119.0, py, 10.0, if fast { hex("#ffd27a") } else { hex("#cfeeb0") }, Align::Center);
    p.text("Bloc Maiusc", 234.0, py, 10.0, hc::DIM, Align::Right);
    p.text(cat.hull_short.to_uppercase(), 24.0, 29.0, 12.0, hc::DIM, Align::Left);
    gear_icon(p, 184.0, 29.0, 6.0, hc::GOLD);
    p.text(scrap.map_or(0, |s| s.0).to_string(), 194.0, 29.0, 13.0, hc::GOLD, Align::Left);
    let (hp, max) = battle.as_ref().map_or((st.live.hp, st.live.hp), |b| (b.tank_hp, b.tank_max));
    let k = hp / max.max(1.0);
    p.bar(24.0, 40.0, 210.0, 13.0, k, if k > cfg.hud.low_k { hex("#8fd86a") } else { hex("#e0503a") }, None);
    p.text(format!("{} / {}", hp.max(0.0).ceil(), max.round()), 129.0, 47.0, 11.0, hex("#10140c"), Align::Center);
    let reload = cfg.gun.reload_s;
    p.bar(24.0, 58.0, 210.0, 13.0, if gun.reload > 0.0 { 1.0 - gun.reload / reload } else { 1.0 }, if gun.reload > 0.0 { hex("#c9a35a") } else { hex("#ffe08a") }, None);
    let out = sight.and_then(|s| s.aim.as_ref()).is_some_and(|a| a.out_of_range);
    let state = if gun.reload > 0.0 {
        "RICARICA".to_string()
    } else if cmd {
        st.wname.clone()
    } else {
        format!("{}{}", st.wname, if out { " · FUORI GITTATA" } else if tank.aligned { " · IN LINEA" } else { " · ALLINEA" })
    };
    p.text(state, 129.0, 65.0, 11.0, hex("#1a120c"), Align::Center);
    // A heavy weapon: its charge, heat, battery or rockets (js/systems/heavyweapons.js `heavyHudLine`).
    let heavy_line = heavy.as_deref().zip(hcfg.as_deref()).filter(|(h, _)| h.kind.is_some()).and_then(|(h, c)| crate::systems::heavy::hud_line(h, c, gun.reload));
    if let Some((s, col, f, bc)) = heavy_line {
        let tw = Paint::measure(&s, 12.0, true);
        p.text(s, 24.0, 86.0, 12.0, hex(col), Align::Left);
        if let Some(f) = f {
            p.bar((30.0 + tw).min(150.0), 81.0, 60.0, 9.0, f.clamp(0.0, 1.0), hex(bc), None);
        }
    }
    // The rounds by kind (Tab changes the loaded one), the coax on the right button.
    let mut tx = 24.0;
    for (i, sh) in cfg.shell.iter().enumerate().filter(|_| heavy.as_deref().is_none_or(|h| h.kind.is_none())) {
        let n = gun.ammo.get(i).copied().unwrap_or(0);
        if sh.id == "inc" && n == 0 && gun.loaded != i {
            continue;
        }
        let s = format!("{} {n}", sh.short);
        let on = gun.loaded == i;
        let tw = Paint::measure(&s, 12.0, true);
        if on {
            p.rrect(tx - 3.0, 78.0, tw + 6.0, 16.0, 3.0, Some(rgba(255, 224, 138, 0.18)), Some(hex("#ffe08a")));
        }
        p.text_b(s, tx, 86.0, 12.0, if on { hex("#ffe08a") } else if n > 0 { hc::TEXT } else { hex("#7a6a58") }, Align::Left);
        tx += tw + 10.0;
    }
    if heavy.as_deref().is_none_or(|h| h.kind.is_none()) {
        p.text("Tab", tx + 2.0, 86.0, 11.0, hc::DIM, Align::Left);
    }
    // The coax's heat (hud.js): it locks when full.
    let (ht, jam) = battle.as_deref().map_or((0.0, false), |b| (b.coax_heat, b.coax_jam));
    p.text(if jam { "COASS. CALDA" } else { "Dx coass." }, 234.0, 82.0, 10.0, if jam { hex("#ff7a5a") } else { hex("#8fe0ff") }, Align::Right);
    p.fill_rect(184.0, 89.0, 50.0, 4.0, rgba(255, 255, 255, 0.14));
    p.fill_rect(184.0, 89.0, 50.0 * ht, 4.0, if jam { hex("#ff5a3a") } else if ht > 0.7 { hex("#ffb040") } else { hex("#8fe0ff") });
    // The advanced systems: key, name, recharge (an active one fills as it gets ready again, js `sysWait`).
    for (i, id) in lo.systems.iter().enumerate() {
        let Some(sd) = cat.system(id) else { continue };
        let bx = 24.0 + i as f32 * 42.0;
        let wait = if sd.active { actives.as_deref().map_or(0.0, |a| a.wait(id)) } else { 0.0 };
        let armed = actives.as_deref().is_some_and(|a| a.armed.as_ref().is_some_and(|x| &x.0 == id));
        let fill = if wait > 0.0 { rgba(60, 40, 30, 0.9) } else if sd.active { rgba(30, 70, 80, 0.9) } else { rgba(40, 40, 36, 0.8) };
        p.rrect(bx, 96.0, 39.0, 16.0, 3.0, Some(fill), Some(if armed { hex("#ffe08a") } else if sd.active { hex("#8fe0ff") } else { hex("#6a6458") }));
        if wait > 0.0 && sd.cd > 0.0 {
            p.fill_rect(bx, 96.0, 39.0 * (1.0 - wait / sd.cd), 16.0, rgba(143, 224, 255, 0.35));
        }
        let key = if sd.active { lo.sys_key(&cat, id) } else { None };
        let short: String = sd.short.chars().take(if key.is_some() { 4 } else { 6 }).collect();
        let label = key.map_or(short.clone(), |k| format!("{k} {short}"));
        p.text(label, bx + 19.5, 104.0, 9.0, if sd.active { hex("#eaf7ff") } else { hex("#b8b0a0") }, Align::Center);
    }
    // The mode tag: none while an encounter's window is open (the game is paused but Space does not resume).
    let w = p.w;
    let Some(cmd) = mode_tag(cmd, enc.is_some_and(|e| e.open.is_some())) else { return Ok(()) };
    if cmd && super::aids::radio_on(&vt) {
        // the radio's own banner (aids.rs draw_radio_aids)
    } else if cmd {
        p.rrect(w / 2.0 - 170.0, 10.0, 340.0, 26.0, 6.0, Some(rgba(70, 52, 16, 0.94)), Some(hex("#ffd27a")));
        p.text("PAUSA TATTICA · ordini · WASD vista · Spazio riprende", w / 2.0, 23.0, 13.0, hex("#ffd27a"), Align::Center);
    } else {
        p.rrect(w / 2.0 - 140.0, 10.0, 280.0, 26.0, 6.0, Some(if cmd { rgba(18, 56, 58, 0.88) } else { rgba(60, 40, 22, 0.88) }), Some(hex("#d9a35a")));
        p.text("CARRO · F tenuto: radio · Spazio: pausa", w / 2.0, 23.0, 13.0, hex("#ffd9a0"), Align::Center);
    }
    Ok(())
}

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
    ui: Res<UiState>,
    lo: Option<Res<Loadout>>,
    (mut inf, mission, mut battle, scrap): CardsFight,
    log: Res<RadioLog>,
    (run, link): RankSrc,
    (jobs, content, mut jfloats, mut sfx, mut solo): CardsJobs,
    tanks: Query<&Tank>,
    mut form: Option<ResMut<TankFormation>>,
    mut pick: Option<ResMut<crate::systems::jobs::JobPick>>,
    (recon, following): (Option<Res<crate::campaign::recon::Recon>>, Option<Res<super::ordermenu::Following>>),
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
    let pulse = 0.6 + 0.4 * (real.elapsed_secs() * 1000.0 / 180.0).sin();
    // The squads' cards, under the tank's panel and its pace row.
    if let Some(inf) = inf.as_deref() {
        let nsys = lo.as_ref().map_or(0, |l| l.systems.len());
        let mut y = if nsys > 0 { 134.0 } else { 112.0 } + 18.0;
        // Phase 6, slice 3 (js hud.js:417-420): the formation of the squads following the tank; a click, the next.
        if let Some(f) = form.as_mut() {
            f.button = None;
        }
        if let Some(f) = form.as_mut().filter(|_| !inf.ours().is_empty()) {
            let col = hex(f.form.names().1);
            let lab = format!("Col carro: {} ›", f.name(cfg.infantry.form.posts > 0));
            let fw = Paint::measure(&lab, 11.0, true) + 20.0;
            p.rrect(14.0, y, fw, 18.0, 4.0, Some(rgba(24, 18, 14, 0.8)), Some(col));
            p.text_b(lab, 24.0, y + 9.0, 11.0, col, Align::Left);
            if p.hover(14.0, y, fw, 18.0) && p.click {
                p.click = false;
                f.cycle();
            }
            f.button = Some(Rect::new(14.0, y, 14.0 + fw, y + 18.0));
            y += 24.0;
        }
        for (si, sq) in inf.squads.iter().enumerate() {
            // a squad emptied by a regroup keeps its place in the list and shows no card
            if sq.side != Side::Player || sq.ward || sq.soldiers.is_empty() {
                continue;
            }
            // its own number (Infantry::number): another squad gone does not change it
            let k = inf.number(si);
            let col = sq_color(k - 1);
            let heard = tank.is_none_or(|t| inf.in_radio(si, t.pos, &cfg.infantry));
            let alive = sq.soldiers.iter().filter(|m| m.alive()).count();
            let sel = sq.picked || inf.selected == Some(si);
            let ch = 52.0;
            p.rrect(14.0, y, 230.0, ch, 6.0, Some(if sel { rgba(32, 36, 32, 0.92) } else { rgba(24, 18, 14, 0.72) }), Some(if sel { col } else { rgba(142, 75, 39, 0.55) }));
            p.fill_rect(15.0, y + 4.0, 4.0, ch - 8.0, col);
            p.text(k.to_string(), 29.0, y + 14.0, 13.0, if heard { col } else { hex("#8a7a68") }, Align::Center);
            p.text_b(sq.name.clone(), 44.0, y + 14.0, 13.0, if alive > 0 { hc::TEXT } else { hex("#8a7a68") }, Align::Left);
            let tag = posture_tags(p, sq, y);
            if p.click && tag.contains(p.mouse) {
                p.click = false;
                cycle = Some(si);
            }
            for (j, m) in sq.soldiers.iter().enumerate() {
                let (ix, iy) = (32.0 + j as f32 * 25.0, y + 36.0);
                let role = cfg.role.get(m.role).map_or("rifle", |r| r.id.as_str());
                unit_icon(p, role, ix, iy, 20.0, if m.alive() { hex("#a8d870") } else { hex("#5a3a32") }, col, !m.alive());
                if m.alive() {
                    rank_pips(p, ix, iy - 11.5, m.job.rank.max(soldier_rank(run.as_deref(), link.as_deref(), si, j)).min(3) * u32::from(role != "recruit"), 0.9);
                }
                // experience toward the next level, gold when a new Job waits; the gold corner opens the choice
                if m.alive()
                    && !m.inside()
                    && let Some(jb) = jobs.as_deref()
                    && let Some((f, ready, line)) = jb.rules.progress(role, cfg.role.get(m.role).map_or("", |r| r.name.as_str()), &m.job)
                {
                    p.fill_rect(ix - 8.0, iy + 14.0, 16.0, 2.0, rgba(0, 0, 0, 0.5));
                    p.fill_rect(ix - 8.0, iy + 14.0, 16.0 * f, 2.0, if ready { hex("#ffd36a") } else { hex("#e0b860") });
                    if ready {
                        p.triangle(Vec2::new(ix + 10.0, iy - 10.0), Vec2::new(ix + 10.0, iy - 1.0), Vec2::new(ix + 1.0, iy - 10.0), rgba(255, 211, 106, pulse));
                    }
                    if p.hover(ix - 10.0, iy - 11.0, 20.0, 22.0) {
                        tip = Some((line, ready, iy));
                        if ready
                            && p.click
                            && let Some(pk) = pick.as_deref_mut()
                        {
                            p.click = false;
                            pk.0 = Some((si, j, iy));
                        }
                    }
                }
                if m.alive() && m.sup >= cfg.ai.sup.suppressed {
                    p.fill_rect(ix - 10.0, iy - 10.0, 20.0, 20.0, if m.sup >= cfg.ai.sup.pinned { rgba(255, 90, 60, 0.4) } else { rgba(240, 192, 64, 0.3) });
                }
                if m.alive() {
                    let f = (m.hp / m.max_hp).max(0.0);
                    p.fill_rect(ix - 13.5, iy - 10.0, 3.0, 20.0, rgba(0, 0, 0, 0.6));
                    p.fill_rect(ix - 13.5, iy + 10.0 - 20.0 * f, 3.0, 20.0 * f, if f > 0.6 { hex("#7bd36a") } else if f > 0.3 { hex("#f0c040") } else { hex("#e0503a") });
                    // Morale (iteration 117): a thin bar at the right, blue, amber when shaken.
                    let fm = (m.morale / 100.0).clamp(0.0, 1.0);
                    p.fill_rect(ix + 10.0, iy - 10.0, 2.0, 20.0, rgba(0, 0, 0, 0.6));
                    p.fill_rect(ix + 10.0, iy + 10.0 - 20.0 * fm, 2.0, 20.0 * fm, if m.morale < cfg.ai.morale.shaken { hex("#f0a040") } else { hex("#6ab0ff") });
                } else {
                    let red = hex("#ff4a3a");
                    p.line(ix - 7.0, iy - 8.0, ix + 7.0, iy + 8.0, red, 3.0);
                    p.line(ix + 7.0, iy - 8.0, ix - 7.0, iy + 8.0, red, 3.0);
                }
            }
            let moving = sq.soldiers.iter().any(|m| m.alive() && !m.path.is_empty());
            // the order line in the JS's words (js hud.js:467-468, porting-gaps/ui-comandi.md row 11)
            let on_recon = recon.as_deref().and_then(|r| r.on.get(si)).and_then(|o| o.as_ref()).map(|o| o.halt);
            let follows = following.as_deref().is_some_and(|f| f.on(si));
            let ord = super::cards::order_label(sq, follows, on_recon, moving);
            p.text(if heard { ord } else { "Fuori portata" }, 238.0, y + 39.0, 11.0, if heard { hc::DIM } else { hc::WARN }, Align::Right);
            let card = Rect::new(14.0, y, 244.0, y + ch);
            if p.click && card.contains(p.mouse) {
                p.click = false;
                choose = Some((si, heard, alive > 0));
            }
            cards.push(card);
            y += ch + 5.0;
        }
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
                let (px, py) = (252.0, (py - 20.0).min(h - ph - 8.0).max(8.0));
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
            p.rrect(252.0, iy - 12.0, tw, 24.0, 5.0, Some(rgba(24, 18, 14, 0.94)), Some(if ready { hex("#ffd36a") } else { hex("#8a7050") }));
            p.text(line, 262.0, iy, 12.0, hc::TEXT, Align::Left);
        }
    }
    p.cards = cards;
    if let Some(inf) = inf.as_deref_mut() {
        if let Some(si) = cycle {
            let next = inf.squads[si].posture.next();
            inf.squads[si].posture = next;
            if let Some(b) = battle.as_deref_mut() {
                b.say(&inf.squads[si].name, &format!("Postura {}.", next.names().0.to_lowercase()));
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
    // The radio log: the last three lines of the last 8 s.
    let now = real.elapsed_secs();
    let msgs: Vec<_> = log.0.iter().filter(|m| now - m.t < 8.0).collect();
    let msgs = &msgs[msgs.len().saturating_sub(3)..];
    if !msgs.is_empty() {
        let bw = 560.0;
        let bx0 = (w - bw) / 2.0;
        let by = h - 24.0 - msgs.len() as f32 * 22.0;
        p.rrect(bx0, by - 12.0, bw, msgs.len() as f32 * 22.0 + 14.0, 6.0, Some(rgba(20, 14, 10, 0.78)), None);
        for (i, m) in msgs.iter().enumerate() {
            let a = ((8.0 - (now - m.t)) / 2.0).clamp(0.15, 1.0);
            let yy = by + 3.0 + i as f32 * 22.0;
            let who = format!("{}:", m.who);
            p.text_b(who.clone(), bx0 + 12.0, yy, 14.0, alpha(m.col, a), Align::Left);
            let ww = Paint::measure(&format!("{who} "), 14.0, true);
            let lines = Paint::wrap(&m.text, bw - 30.0 - ww, 14.0);
            let line = lines.first().cloned().unwrap_or_default();
            let more = line.len() < m.text.len();
            p.text(format!("{line}{}", if more { "..." } else { "" }), bx0 + 12.0 + ww, yy, 14.0, alpha(hc::TEXT, a), Align::Left);
        }
    }
    // The keys (F1).
    let keys_lines = super::squad_view::keys_help(&cfg.infantry.orders);
    let cmd_lines: Vec<&str> = ["WASD vista   Q/E ruota   Rotella zoom   Spazio riprende", "1-9 squadra   Click sinistro: scegli   Click destro: ordina", "Destro tenuto: menu   Maiusc + destro: tappa"]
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
            if win {
                p.rrect(w / 2.0 + 10.0, by, 320.0, 46.0, 5.0, Some(rgba(70, 46, 32, 0.92)), Some(hc::EDGE));
                p.text("Officina da campo  (O)", w / 2.0 + 170.0, by + 23.0, 15.0, hc::TEXT, Align::Center);
            }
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
fn posture_tags(p: &mut Paint, sq: &crate::systems::infantry::Squad, y: f32) -> Rect {
    let (_, short, col) = sq.posture.names();
    let pw = Paint::measure(short, 10.0, true) + 12.0;
    let px = 238.0 - pw;
    p.rrect(px, y + 5.0, pw, 17.0, 4.0, Some(rgba(0, 0, 0, 0.45)), Some(hex(col)));
    p.text_b(short, px + pw / 2.0, y + 14.0, 10.0, hex(col), Align::Center);
    let (gs, gcol) = sq.posture.gait().tag();
    let gw = Paint::measure(gs, 10.0, true) + 10.0;
    p.rrect(px - gw - 4.0, y + 5.0, gw, 17.0, 4.0, Some(rgba(0, 0, 0, 0.3)), None);
    p.text_b(gs, px - gw / 2.0 - 4.0, y + 14.0, 10.0, hex(gcol), Align::Center);
    Rect::new(px, y + 5.0, px + pw, y + 22.0)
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
