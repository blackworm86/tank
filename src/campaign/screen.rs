//! The campaign screen (js/campaign.js `drawCampaign`, `drawPolitics`, `campaignInput` @35266ce) and the SITREP line
//! in a sector (`drawMapHUD`'s top line).
//!
//! The region in its box: the biome patches, the great road under the other roads, the front (the lost land, and where
//! it reaches with the next move), the sectors (here, reachable with their number, visited, lost, the army's camp),
//! who holds each and how its settlement is; beside it the commander, the factions' ambitions and the wars; under it
//! the SITREP of the sector under the mouse (or the news of this move), the factions' standing and strength, and what
//! the tank carries. Keys 1-9 or a click take a road; G (or Esc) in a sector opens it to look, the game paused.
//!
//! The overlay's font has no accented letters: [`plain`] writes them with an apostrophe, as the HUD does.

use bevy::{prelude::*, text::FontSize, window::PrimaryWindow};

use super::{
    CampaignRun, ScreenMode,
    region::Camp,
    territory::{self, clock_name, commander_title, fac_alive, fac_col, fac_str, fac_ui_col, settle_state},
};

/// The screen's root node.
#[derive(Component)]
pub struct CampaignScreen;

/// The sector under the mouse on the campaign screen.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hover(pub Option<usize>);

/// The region's box on a screen `w` by `h` (`regionBox`): the politics panel on the right, the panels below.
pub fn region_box(w: f32, h: f32) -> Rect {
    Rect::new(30.0, 84.0, w - 30.0 - 232.0, h - 162.0)
}

/// A sector's place on the screen.
pub fn camp_pos(b: Rect, u: f64, v: f64) -> Vec2 {
    Vec2::new(b.min.x + u as f32 * b.width(), b.min.y + v as f32 * b.height())
}

/// `s` in the letters the overlay's font has: accents as apostrophes, the JS's signs as plain ones.
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'à' | 'á' => out.push_str("a'"),
            'è' | 'é' => out.push_str("e'"),
            'ì' | 'í' => out.push_str("i'"),
            'ò' | 'ó' => out.push_str("o'"),
            'ù' | 'ú' => out.push_str("u'"),
            'È' | 'É' => out.push_str("E'"),
            'À' => out.push_str("A'"),
            'ª' => out.push('a'),
            '·' => out.push('-'),
            '’' => out.push('\''),
            c if c.is_ascii() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

/// A colour from `#rrggbb` (grey when it is not one), with alpha `a`.
pub fn hex(s: &str, a: f32) -> Color {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0x00a0_a0a0);
    Color::srgba(((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, a)
}

/// The biomes' colours on the campaign screen (`BIOME_MAPCOL`, iteration 158).
pub fn biome_mapcol(b: &str) -> &'static str {
    match b {
        "desert" => "#6e5532",
        "forest" => "#34492c",
        "ice" => "#5c6874",
        "ash" => "#463e38",
        _ => "#4a3c30",
    }
}

/// Minutes and seconds (`fmtT`).
pub fn fmt_t(t: f64) -> String {
    let t = t.max(0.0).ceil() as u64;
    format!("{}:{:02}", t / 60, t % 60)
}

pub(super) const TEXT: &str = "#e8dcc4";
pub(super) const DIM: &str = "#a89878";
pub(super) const GOLD: &str = "#ffd36a";
pub(super) const HEAD: &str = "#ffd9a0";

pub(super) fn rect(p: &mut ChildSpawnerCommands, x: f32, y: f32, w: f32, h: f32, col: Color) {
    p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(x), top: Val::Px(y), width: Val::Px(w), height: Val::Px(h), ..default() }, BackgroundColor(col)));
}

pub(super) fn panel(p: &mut ChildSpawnerCommands, x: f32, y: f32, w: f32, h: f32) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(x),
            top: Val::Px(y),
            width: Val::Px(w),
            height: Val::Px(h),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.12, 0.08, 0.06, 0.92)),
        BorderColor::all(hex("#7a5a3a", 1.0)),
    ));
}

pub(super) fn text(p: &mut ChildSpawnerCommands, x: f32, y: f32, s: &str, size: f32, col: Color) {
    p.spawn((
        Text::new(plain(s)),
        TextFont { font_size: FontSize::Px(size), ..default() },
        TextColor(col),
        Node { position_type: PositionType::Absolute, left: Val::Px(x), top: Val::Px(y), ..default() },
    ));
}

/// Text wrapped to `w` pixels.
pub(super) fn text_w(p: &mut ChildSpawnerCommands, x: f32, y: f32, w: f32, s: &str, size: f32, col: Color) {
    p.spawn((
        Text::new(plain(s)),
        TextFont { font_size: FontSize::Px(size), ..default() },
        TextColor(col),
        Node { position_type: PositionType::Absolute, left: Val::Px(x), top: Val::Px(y), max_width: Val::Px(w), ..default() },
    ));
}

/// Text centred on `cx`.
pub(super) fn text_c(p: &mut ChildSpawnerCommands, cx: f32, y: f32, s: &str, size: f32, col: Color) {
    p.spawn((
        Node { position_type: PositionType::Absolute, left: Val::Px(cx - 400.0), width: Val::Px(800.0), top: Val::Px(y), justify_content: JustifyContent::Center, ..default() },
    ))
    .with_children(|q| {
        q.spawn((Text::new(plain(s)), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(col)));
    });
}

/// A line from `a` to `b`, `th` pixels thick.
fn line(p: &mut ChildSpawnerCommands, a: Vec2, b: Vec2, th: f32, col: Color) {
    let d = b - a;
    let len = d.length();
    if len < 0.5 {
        return;
    }
    let mid = (a + b) * 0.5;
    p.spawn((
        Node { position_type: PositionType::Absolute, left: Val::Px(mid.x - len * 0.5), top: Val::Px(mid.y - th * 0.5), width: Val::Px(len), height: Val::Px(th), ..default() },
        BackgroundColor(col),
        UiTransform::from_rotation(Rot2::radians(d.y.atan2(d.x))),
    ));
}

/// A dashed line (dashes of `on`, gaps of `off` pixels).
fn dashed(p: &mut ChildSpawnerCommands, a: Vec2, b: Vec2, th: f32, col: Color, on: f32, off: f32) {
    let len = a.distance(b);
    let dir = (b - a) / len.max(1e-3);
    let mut s = 0.0;
    while s < len {
        line(p, a + dir * s, a + dir * (s + on).min(len), th, col);
        s += on + off;
    }
}

/// A disc of radius `r` with a border.
fn disc(p: &mut ChildSpawnerCommands, c: Vec2, r: f32, fill: Color, border: Color, bw: f32) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(c.x - r),
            top: Val::Px(c.y - r),
            width: Val::Px(r * 2.0),
            height: Val::Px(r * 2.0),
            border: UiRect::all(Val::Px(bw)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(fill),
        BorderColor::all(border),
    ));
}

/// The front as a line down the region at its place `f` (it bends with the jag).
fn front_path(c: &Camp, b: Rect, f: f64) -> Vec<Vec2> {
    (0..=50).map(|k| k as f64 / 50.0).map(|v| Vec2::new(b.min.x + ((f - c.front_jag(v)).clamp(0.0, 1.0)) as f32 * b.width(), b.min.y + v as f32 * b.height())).collect()
}

/// The keys and the mouse on the region's screen: 1-9 or a click take a road; the mouse over a sector shows its
/// SITREP. (G opens it from a sector after the sector map: `presentation::interface::screen_keys`.)
pub fn screen_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut run: ResMut<CampaignRun>,
    mut hover: ResMut<Hover>,
) {
    // G opens the region from a sector after the sector map, and G or Esc shuts it: the screens' keys do both
    // (presentation/interface.rs `screen_keys`, index.html `bigmap`), with the game's time.
    if matches!(run.screen, ScreenMode::Shut | ScreenMode::Title) {
        return;
    }
    let Ok(win) = windows.single() else { return };
    let b = region_box(win.width(), win.height());
    let near = win.cursor_position().and_then(|m| {
        run.camp().nodes.iter().find(|n| camp_pos(b, n.u, n.v).distance(m) < 20.0).map(|n| n.id)
    });
    if near != hover.0 {
        hover.0 = near;
        run.dirty = true;
    }
    if run.screen != ScreenMode::Travel || run.enter.is_some() || run.shop {
        return;
    }
    let r = run.camp().reachable();
    let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9];
    for (i, k) in digits.iter().enumerate() {
        if keys.just_pressed(*k)
            && let Some(&n) = r.get(i)
        {
            run.enter = Some(n);
            return;
        }
    }
    if mouse.just_pressed(MouseButton::Left)
        && let Some(n) = near
        && r.contains(&n)
    {
        run.enter = Some(n);
    }
}

/// Draws the screen again when it changed (`drawCampaign`).
pub fn draw_screen(
    mut commands: Commands,
    mut run: ResMut<CampaignRun>,
    roots: Query<Entity, With<CampaignScreen>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    hover: Res<Hover>,
    mut hits: ResMut<super::field::Hits>,
) {
    if !run.dirty {
        return;
    }
    let Ok(win) = windows.single() else { return };
    run.dirty = false;
    for e in &roots {
        commands.entity(e).despawn();
    }
    hits.0.clear();
    if matches!(run.screen, ScreenMode::Shut | ScreenMode::Title) {
        return;
    }
    let (w, h) = (win.width(), win.height());
    let hits = &mut hits.0;
    let run = &*run;
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            BackgroundColor(Color::srgb(0.063, 0.043, 0.031)),
            GlobalZIndex(100),
            CampaignScreen,
        ))
        .with_children(|p| draw_region(p, hits, run, w, h, hover.0));
}

/// Everything on the campaign screen.
fn draw_region(p: &mut ChildSpawnerCommands, hits: &mut Vec<(Rect, super::field::Act)>, run: &CampaignRun, w: f32, h: f32, hover: Option<usize>) {
    let cat = &run.cat;
    let c = run.camp();
    let view = run.screen == ScreenMode::View;
    let r = if view { Vec::new() } else { c.reachable() };
    let b = region_box(w, h);
    let fn_next = c.front + c.front_step;
    text_c(p, w * 0.5, 10.0, "LA RITIRATA", 30.0, hex("#ffcf8a", 1.0));
    // opened from a sector the line says where we are and how to go back, in the subtitle's place (the subtitle
    // takes two lines and the line under it would sit on its second)
    if !view {
        text_c(
            p,
            w * 0.5,
            46.0,
            "Raggiungi quello che resta dell'esercito, a destra. Il fronte dell'Orda avanza di un passo a ogni mossa: i settori che raggiunge sono perduti.",
            14.0,
            hex(DIM, 1.0),
        );
    }
    if view {
        text_c(p, w * 0.5, 46.0, "Sei nel settore azzurro. G o Esc: torna al gioco (il gioco è in pausa).", 13.0, hex(GOLD, 1.0));
    } else if !run.msg.is_empty() {
        text_c(p, w * 0.5, 64.0, &run.msg, 13.0, hex(GOLD, 1.0));
    }
    // the land
    let cell = 24.0;
    let mut y = b.min.y;
    while y < b.max.y {
        let mut x = b.min.x;
        while x < b.max.x {
            let (u, v) = (f64::from((x + cell * 0.5 - b.min.x) / b.width()), f64::from((y + cell * 0.5 - b.min.y) / b.height()));
            let bio = super::region::region_biome(&c.seeds, u, v);
            let col = biome_mapcol(&bio);
            rect(p, x, y, cell.min(b.max.x - x), cell.min(b.max.y - y), hex(col, 0.55));
            x += cell;
        }
        y += cell;
    }
    // the great road under the others, then every road
    let pos = |n: usize| camp_pos(b, c.nodes[n].u, c.nodes[n].v);
    for n in &c.nodes {
        for &m in &n.next {
            if m > n.id && n.road && c.nodes[m].road {
                line(p, pos(n.id), pos(m), 7.0, hex("#966e46", 0.75));
            }
        }
    }
    for n in &c.nodes {
        for &m in &n.next {
            if m < n.id {
                continue;
            }
            let here = (n.id == c.cur && r.contains(&m)) || (m == c.cur && r.contains(&n.id));
            let been = c.visited.contains(&n.id) && c.visited.contains(&m);
            let dead = c.overrun(n.id, None) || c.overrun(m, None);
            if here {
                line(p, pos(n.id), pos(m), 3.0, hex(GOLD, 0.9));
            } else if been {
                line(p, pos(n.id), pos(m), 1.5, hex(GOLD, 0.45));
            } else {
                dashed(p, pos(n.id), pos(m), 1.5, if dead { hex("#783c32", 0.35) } else { hex("#e1cdaa", 0.35) }, 5.0, 5.0);
            }
        }
    }
    // the front: the lost land, its line, and where it reaches with the next move
    let fp = front_path(c, b, c.front);
    for k in 0..fp.len() - 1 {
        let (a, z) = (fp[k], fp[k + 1]);
        rect(p, b.min.x, a.y, (a.x.max(z.x) - b.min.x).max(0.0), z.y - a.y, Color::srgba(0.43, 0.07, 0.04, 0.5));
        line(p, a, z, 3.0, hex("#ff5a3a", 1.0));
    }
    let fq = front_path(c, b, fn_next);
    for k in (0..fq.len() - 1).step_by(2) {
        line(p, fq[k], fq[k + 1], 1.5, Color::srgba(1.0, 0.47, 0.35, 0.7));
    }
    // the sectors
    for n in &c.nodes {
        let at = pos(n.id);
        let on = r.contains(&n.id);
        let visited = c.visited.contains(&n.id);
        let here = n.id == c.cur;
        let lost = c.overrun(n.id, None) && !here;
        let rad = if n.fin { 20.0 } else { 12.0 };
        if let Some((id, step)) = &n.chain
            && c.chains.get(id).is_some_and(|s| !s.done && s.step == *step)
            && !lost
        {
            text(p, at.x + 12.0, at.y - 26.0, "*", 15.0, hex(GOLD, 1.0)); // a trail goes on here
        }
        // an operation of the Horde's the player knows of (design/ia-generale.md §3.1): what it is in a word and
        // the moves left, in the Horde's red over the sector (the legend's line has no room for one more sign)
        if let Some(op) = super::ops::known_at(c, n.id) {
            text(p, at.x - 30.0, at.y - 34.0, &super::ops::tag(op), 11.0, hex("#ff5a3a", 1.0));
        }
        // a known hunt on our track follows the tank: its leader's name over the sector the tank is on (step G6b)
        if n.id == c.cur
            && let Some(sign) = super::ops::hunt_sign(c)
        {
            text(p, at.x - 30.0, at.y - 46.0, &sign, 11.0, hex("#ff5a3a", 1.0));
        }
        if let Some(f) = &n.faction
            && !lost
            && !n.fin
        {
            disc(p, at, rad + 5.0, Color::NONE, hex(&fac_col(cat, f), 1.0), 2.5); // who holds it (iteration 159)
        }
        let fill = if here {
            "#4fe3e0"
        } else if lost {
            "#2a2220"
        } else if on {
            GOLD
        } else if visited {
            "#6a5a4a"
        } else if n.fin {
            "#8a2f28"
        } else {
            "#3a2c22"
        };
        let edge = if n.fin {
            "#ff7a6a"
        } else if lost {
            "#7a3a30"
        } else if on {
            "#fff2d8"
        } else {
            "#a8743f"
        };
        let bw = if on || hover == Some(n.id) { 3.0 } else { 1.5 };
        disc(p, at, rad, hex(fill, 1.0), hex(edge, 1.0), bw);
        if let Some((_, col, mark)) = n.st.as_deref().and_then(settle_state)
            && !mark.is_empty()
            && !lost
        {
            text(p, at.x + 12.0, at.y + 4.0, mark, 13.0, hex(col, 1.0)); // and how its settlement is
        }
        if lost {
            text(p, at.x - 4.0, at.y - 9.0, "x", 15.0, hex("#ff5a3a", 1.0));
        }
        let mark = if n.city {
            Some(("#", "#d8c8b0"))
        } else if n.wells {
            Some(("~", "#8fd0ff"))
        } else if n.pass {
            Some(("^", "#c8b89a"))
        } else {
            None
        };
        if let Some((m, col)) = mark
            && !n.fin
        {
            text(p, at.x - 22.0, at.y + 4.0, m, 13.0, hex(if lost { "#6a5040" } else { col }, 1.0));
        }
        if on {
            let k = r.iter().position(|&x| x == n.id).unwrap_or(0) + 1;
            text(p, at.x - 4.0, at.y - 9.0, &k.to_string(), 13.0, hex("#1a120c", 1.0));
        }
        if n.fin {
            text_c(p, at.x, at.y + 22.0, "ESERCITO", 12.0, hex("#ff9a7a", 1.0));
        }
        if here {
            text_c(p, at.x, at.y - 32.0, "SEI QUI", 11.0, hex("#4fe3e0", 1.0));
        }
    }
    draw_politics(p, run, b, w);
    text(
        p,
        b.min.x,
        b.max.y + 6.0,
        &format!(
            "# citta'  ~ pozzi  ^ passo  - strada grande  .. fronte alla prossima mossa  O colore di chi lo tiene  + fiorente  ! in crisi  ^ occupato  x distrutto  -  settori giocati {}, mosse {}",
            c.played, c.moves
        ),
        11.0,
        hex(DIM, 1.0),
    );
    // the SITREP of the sector under the mouse, or the news of this move
    let sel = match hover {
        Some(hv) if r.contains(&hv) || (view && hv != c.cur) => Some(hv),
        _ if r.len() == 1 => Some(r[0]),
        _ => None,
    };
    // (a line more for each super specialist the Rats' missions there give: super::gifts)
    let gifts = sel.filter(|s| !c.visited.contains(s)).map_or(Vec::new(), |s| super::gifts::signs(cat, c, s));
    let up = if gifts.is_empty() { 0.0 } else { gifts.len() as f32 * 32.0 + 4.0 };
    let (bx, by) = (w - 460.0, h - 140.0 - up);
    panel(p, bx, by, 440.0, 124.0 + up);
    if let Some(s) = sel {
        draw_sitrep(p, run, s, bx, by, fn_next, &gifts);
    } else {
        let nw = c.news_now();
        text(
            p,
            bx + 16.0,
            by + 8.0,
            &if nw.is_empty() { "Passa il mouse su un settore giallo per il SITREP.".into() } else { format!("NOTIZIE - mossa {}", c.moves) },
            if nw.is_empty() { 13.0 } else { 14.0 },
            hex(if nw.is_empty() { DIM } else { HEAD }, 1.0),
        );
        let mut yy = by + 28.0;
        for e in nw.iter().take(5) {
            text_w(p, bx + 16.0, yy, 410.0, &e.t, 12.0, hex(&e.col, 1.0));
            yy += 16.0 * (1.0 + (e.t.len() / 70) as f32);
            if yy > by + 112.0 {
                break;
            }
        }
    }
    // the factions' standing and strength (iteration 159)
    let (rx, ry) = (575.0, h - 140.0);
    panel(p, rx, ry, 262.0, 124.0);
    text(p, rx + 12.0, ry + 8.0, "Reputazione - forza", 13.0, hex(HEAD, 1.0));
    let friend = f64::from(run.cat.r("factions.rep_friend") as i32);
    for (i, f) in cat.factions.iter().enumerate() {
        let yy = ry + 30.0 + i as f32 * 18.0;
        let gone = !fac_alive(c, f);
        let col = fac_ui_col(cat, f);
        text(p, rx + 12.0, yy - 7.0, &cat.t(&format!("faction.{f}.short")), 12.0, if gone { hex("#6a5a4a", 1.0) } else { hex(&col, 1.0) });
        if gone {
            text(p, rx + 176.0, yy - 7.0, "sparita", 11.0, hex("#8a7a6a", 1.0));
            continue;
        }
        let rep = f64::from(c.rep.get(f).copied().unwrap_or(0));
        let (label, lcol) = rep_label(rep, friend);
        rect(p, rx + 90.0, yy - 4.0, 60.0, 8.0, Color::srgba(1.0, 1.0, 1.0, 0.12));
        let wbar = (rep * 0.3) as f32;
        rect(p, if wbar < 0.0 { rx + 120.0 + wbar } else { rx + 120.0 }, yy - 4.0, wbar.abs(), 8.0, hex(lcol, 1.0));
        for k in 0..5 {
            rect(p, rx + 156.0 + k as f32 * 7.0, yy - 3.0, 5.0, 6.0, if k < fac_str(c, f) { hex(&col, 1.0) } else { Color::srgba(1.0, 1.0, 1.0, 0.15) });
        }
        text(p, rx + 196.0, yy - 7.0, label, 11.0, hex(lcol, 1.0));
    }
    // the tank and what it carries
    let (cx, cy) = (20.0, h - 140.0);
    panel(p, cx, cy, 540.0, 124.0);
    let ca = run.carry();
    text(p, cx + 16.0, cy + 12.0, "Carro - integrita'", 14.0, hex(TEXT, 1.0));
    rect(p, cx + 190.0, cy + 14.0, 190.0, 13.0, Color::srgba(0.0, 0.0, 0.0, 0.5));
    rect(p, cx + 190.0, cy + 14.0, 190.0 * ca.hp as f32, 13.0, hex(if ca.hp > 0.35 { "#8fd86a" } else { "#e0503a" }, 1.0));
    text(p, cx + 400.0, cy + 12.0, &format!("{} rottami", ca.scrap), 14.0, hex(GOLD, 1.0));
    let sq = if ca.squads.is_empty() {
        "Nessuna squadra con te.".to_owned()
    } else {
        format!("Squadre: {}", ca.squads.iter().map(|q| format!("{} ({})", q.name, q.mem.len())).collect::<Vec<_>>().join(", "))
    };
    text_w(p, cx + 16.0, cy + 38.0, 505.0, &sq, 13.0, hex(TEXT, 1.0));
    if c.lost > 0 {
        text(p, cx + 16.0, cy + 76.0, &format!("{} uomini sono rimasti indietro nell'ultimo settore.", c.lost), 13.0, hex("#ffb060", 1.0));
    }
    // (a super specialist of the Rats' waiting for his man, in the place of the advice)
    match super::field::gift_line(run).filter(|_| run.screen == ScreenMode::Travel) {
        Some(line) => text_w(p, cx + 16.0, cy + 92.0, 505.0, &line, 12.0, hex(GOLD, 1.0)),
        None => text_w(p, cx + 16.0, cy + 92.0, 505.0, "I feriti guariscono in marcia. Il carro si ripara solo all'officina, all'uscita da un settore, o dai mercanti.", 11.0, hex(DIM, 1.0)),
    }
    // the field barracks (C), over everything
    if run.screen == ScreenMode::Travel {
        super::field::draw_open_button(p, hits, w, h);
        if run.shop {
            super::field::draw_shop(p, hits, run, w, h);
        }
    }
}

/// The label and colour of a standing `rep` (`repLabel`, `repCol`): friends from `friend` up, enemies from `-friend`.
pub fn rep_label(rep: f64, friend: f64) -> (&'static str, &'static str) {
    if rep >= friend {
        ("amici", "#9fe3a0")
    } else if rep <= -friend {
        ("ostili", "#ff7a6a")
    } else {
        ("neutrali", "#e8d8c0")
    }
}

/// A sector's SITREP in the panel at (`bx`, `by`).
fn draw_sitrep(p: &mut ChildSpawnerCommands, run: &CampaignRun, s: usize, bx: f32, by: f32, fn_next: f64, gifts: &[String]) {
    let (cat, c) = (&run.cat, run.camp());
    let n = &c.nodes[s];
    let view = run.screen == ScreenMode::View;
    let r = c.reachable();
    let nm = c.region_name(cat, s);
    let seen = c.visited.contains(&s);
    let mut cap = nm.chars();
    let nm = cap.next().map(|f| f.to_uppercase().collect::<String>() + cap.as_str()).unwrap_or_default();
    text(p, bx + 16.0, by + 8.0, &format!("SITREP - {nm} - profondita' {}/8{}", n.col + 1, if n.fin { " - ULTIMA DIFESA" } else { "" }), 14.0, hex(HEAD, 1.0));
    let geos: Vec<String> = std::iter::once(&n.geo).chain(n.geo2.as_ref()).map(|g| cat.t(&format!("geo.{g}.name"))).collect();
    let mut land = format!("{} - {} - {}", cat.t(&format!("biome.{}.name", n.biome)), cat.t(&format!("layout.{}.name", n.layout)), geos.join(" + "));
    if n.shape != "open" {
        land += &format!(", {}", cat.t(&format!("shape.{}.name", n.shape)));
    }
    if n.road {
        land += " - strada grande";
    }
    text(p, bx + 16.0, by + 28.0, &land, 12.0, hex("#9fd8ff", 1.0));
    if n.fin {
        text_w(p, bx + 16.0, by + 48.0, 410.0, "Il campo dell'esercito. L'Orda attaccherà con tutto quello che ha: ondate su ondate, poi il Carro del Capo.", 13.0, hex(TEXT, 1.0));
    } else if seen {
        text_w(p, bx + 16.0, by + 48.0, 410.0, "Ci sei già passato: lo attraversi senza fermarti, ma la mossa conta e il fronte avanza.", 13.0, hex(TEXT, 1.0));
    } else {
        let level = ["", "bassa", "media", "alta"][usize::from(n.enemy.min(3))];
        let lcol = ["#e8dcc4", "#9fe3a0", "#ffb060", "#ff7a6a"][usize::from(n.enemy.min(3))];
        text(p, bx + 16.0, by + 46.0, &format!("Presenza nemica: {level}"), 13.0, hex(lcol, 1.0));
        text(p, bx + 240.0, by + 46.0, &format!("Rottami: {}", ["", "pochi", "discreti", "molti"][usize::from(n.scrap.min(3))]), 13.0, hex(GOLD, 1.0));
        let mut signs = Vec::new();
        if let Some(f) = &n.faction {
            let friend = cat.r("factions.rep_friend");
            let (label, _) = rep_label(f64::from(c.rep.get(f).copied().unwrap_or(0)), friend);
            let st = match n.st.as_deref() {
                Some(st) if st != "tranquillo" => format!(", {}", settle_state(st).map_or(st, |x| x.0)),
                _ => String::new(),
            };
            signs.push(format!("{} ({label}{st}, forza {})", cat.t(&format!("faction.{f}.sign")), fac_str(c, f)));
        } else if n.st.as_deref() == Some("distrutto") {
            signs.push("rovine di un insediamento".into());
        }
        let sign = cat.t(&format!("mission.{}.sign", n.mission));
        if !sign.starts_with("mission.") {
            signs.push(sign);
        }
        if let Some(op) = super::ops::known_at(c, n.id) {
            signs.push(format!("operazione dell'Orda: {}", super::ops::label(op)));
        }
        // a known outpost built raises its sector and the ones beside it (step G6c)
        if !n.fin
            && !c.visited.contains(&n.id)
            && let Some(sign) = super::ops::fob_sign(cat, c, n.id)
        {
            signs.push(sign);
        }
        // a known radio relay in force weighs on its sector and on the ones beside it (step G6c)
        if !n.fin
            && !c.visited.contains(&n.id)
            && let Some(sign) = super::ops::relay_sign(cat, c, n.id)
        {
            signs.push(sign);
        }
        // a known hunt weighs on whatever stage is played next, the last stand apart (step G6b)
        if !n.fin
            && !c.visited.contains(&n.id)
            && let Some(sign) = super::ops::hunt_sign(c)
        {
            signs.push(format!("{sign} ci segue, l'Orda arriva prima"));
        }
        let mission = cat.t(&format!("mission.{}.name", n.mission)).to_lowercase();
        text_w(
            p,
            bx + 16.0,
            by + 64.0,
            412.0,
            &format!("Missione: {mission}. Segnali: {}", if signs.is_empty() { "nessuno".into() } else { signs.join(", ") }),
            12.0,
            hex(TEXT, 1.0),
        );
        for (i, g) in gifts.iter().enumerate() {
            text_w(p, bx + 16.0, by + 108.0 + i as f32 * 32.0, 412.0, &format!("Dai Ratti: {g}"), 12.0, hex(GOLD, 1.0));
        }
    }
    let by = by + if gifts.is_empty() { 0.0 } else { gifts.len() as f32 * 32.0 + 4.0 };
    let k = r.iter().position(|&x| x == s).map_or(0, |i| i + 1);
    let (line, col) = if view {
        (
            if c.overrun(s, None) {
                "Perduto: l'Orda è passata di qui.".into()
            } else if seen {
                "Già visitato.".into()
            } else {
                "Da qui si vede solo il SITREP: si sceglie la strada all'uscita dal settore.".into()
            },
            DIM,
        )
    } else if !n.fin && c.overrun(s, Some(fn_next)) {
        (format!("Il fronte ci arriva con te: l'Orda sarà già lì. Tasto {k} per partire"), "#ff7a6a")
    } else {
        (format!("Click o tasto {k}{}", if seen { " per attraversarlo" } else { " per partire" }), DIM)
    };
    text(p, bx + 16.0, by + 104.0, &line, 12.0, hex(col, 1.0));
}

/// The commander's name and deeds, the factions' ambition clocks, the wars (`drawPolitics`), right of the region.
fn draw_politics(p: &mut ChildSpawnerCommands, run: &CampaignRun, b: Rect, w: f32) {
    let (cat, c) = (&run.cat, run.camp());
    let x = b.max.x + 12.0;
    let pw = w - 30.0 - x;
    panel(p, x, b.min.y, pw, b.height());
    let mut y = b.min.y + 8.0;
    text(p, x + 12.0, y, "IL COMANDANTE", 13.0, hex(HEAD, 1.0));
    y += 18.0;
    text(p, x + 12.0, y, commander_title(c), 13.0, hex(TEXT, 1.0));
    y += 18.0;
    let deeds: Vec<String> = territory::DEEDS.iter().filter_map(|d| c.deeds.get(d.0).filter(|&&v| v > 0).map(|v| format!("{} {v}", d.1))).collect();
    text_w(p, x + 12.0, y, pw - 24.0, &if deeds.is_empty() { "nessuna gesta, per ora".into() } else { deeds.join(", ") }, 11.0, hex(DIM, 1.0));
    y += 32.0;
    text(p, x + 12.0, y, "AMBIZIONI", 13.0, hex(HEAD, 1.0));
    y += 20.0;
    for f in &cat.factions {
        let col = fac_ui_col(cat, f);
        let alive = fac_alive(c, f);
        text(p, x + 12.0, y, &cat.t(&format!("faction.{f}.short")), 12.0, if alive { hex(&col, 1.0) } else { hex("#6a5a4a", 1.0) });
        let k = c.clocks.get(f);
        let nm = clock_name(c, cat, f);
        if let (Some(k), Some(_)) = (k, &nm) {
            for i in 0..k.max {
                rect(p, x + 100.0 + i as f32 * 14.0, y + 3.0, 11.0, 9.0, if i < k.seg { hex(&col, 1.0) } else { Color::srgba(1.0, 1.0, 1.0, 0.1) });
            }
        }
        let line = if !alive {
            "sparita".to_owned()
        } else if let (Some(k), Some(nm)) = (k, nm) {
            format!("{nm} - {}/{}", k.seg, k.max)
        } else {
            "ambizione compiuta".into()
        };
        text(p, x + 12.0, y + 15.0, &line, 11.0, hex(DIM, 1.0));
        y += 34.0;
    }
    y += 4.0;
    text(p, x + 12.0, y, "GUERRE", 13.0, hex(HEAD, 1.0));
    y += 18.0;
    if c.wars.is_empty() {
        text(p, x + 12.0, y, "nessuna", 11.0, hex(DIM, 1.0));
    }
    for wr in &c.wars {
        text(p, x + 12.0, y, &format!("{} contro {}", cat.t(&format!("faction.{}.short", wr.a)), cat.t(&format!("faction.{}.short", wr.b))), 12.0, hex("#ff9a7a", 1.0));
        y += 15.0;
    }
}

/// The sector's own lines (`drawMapHUD`, the first `say('SITREP', ...)`), written for the interface to draw under the
/// minimap in the pixel letters ([`crate::presentation::minimap::ObjectiveLines`]; the director, 2026-12-17: the
/// objective out of the radio's corner). Short, in play: the Horde's clock and the mission's progress (or its brief);
/// whole, in the tactical pause: the stage, the land, the mission, the trail and the jobs taken. Empty off the field.
pub fn sector_line(
    run: Res<CampaignRun>,
    play: Res<super::sector::SectorPlay>,
    (enc, battle, trail): (Res<super::encounters::Encounters>, Option<Res<crate::systems::combat::Battle>>, Res<super::trails::SideTrail>),
    tanks: Query<&crate::systems::tank::Tank>,
    hid: Res<super::hidden::HiddenObjs>,
    out: Option<ResMut<crate::presentation::minimap::ObjectiveLines>>,
) {
    let Some(mut out) = out else { return };
    out.short.clear();
    out.full.clear();
    // shown on the field only: not under the region (the sector map, the tank screen, the workshop and the pause are
    // the interface's own screens, which do not draw it)
    if run.screen != ScreenMode::Shut {
        return;
    }
    let (cat, c) = (&run.cat, run.camp());
    let n = &c.nodes[c.cur];
    let clock = if let Some(l) = super::sector::final_line(&play, cat, run.horde_t) {
        l
    } else if run.horde_t > 0.0 { format!("l'Orda ci trovera' tra {}", fmt_t(run.horde_t)) } else { "CACCIATORI DELL'ORDA".into() };
    let caught = if n.caught { " - L'ORDA E' GIA' QUI" } else { "" };
    let clock = plain(&format!("{clock}{caught}"));
    let brief = plain(&cat.t(&format!("mission.{}.brief", n.mission)));
    let tank = tanks.single().ok().map(|tk| tk.pos);
    // the mission's progress (its `line`)
    let progress = tank.and_then(|p| super::sector::objective_line(&play, cat, p)).map(|l| plain(&l));
    out.short.push(clock.clone());
    out.short.push(progress.clone().unwrap_or_else(|| brief.clone()));
    out.full.push(plain(&format!("Tappa {} - {clock}  (M: la mappa)", c.sector)));
    out.full.push(plain(&format!("Profondita' {}/8 - {}, {}", n.col + 1, cat.t(&format!("biome.{}.name", n.biome)), cat.t(&format!("layout.{}.name", n.layout)))));
    out.full.push(brief);
    out.full.extend(progress);
    // the trail's step (`chainHudLine`)
    out.full.extend(tank.and_then(|p| super::trails::trail_line(&trail, cat, p)).map(|l| plain(&l)));
    // the side jobs taken (`Incarico: ...`)
    out.full.extend(super::encounters::job_lines(&enc, battle.map_or(0, |b| b.kills)).iter().map(|l| plain(l)));
    // the unlockable objectives found or heard of (design/ia-generale.md §4.2): always under the minimap
    let hidden: Vec<String> = tank.map_or(Vec::new(), |p| hid.lines(p)).iter().map(|l| plain(l)).collect();
    out.short.extend(hidden.iter().cloned());
    out.full.extend(hidden);
}

/// Where the automatic run is.
#[derive(Default)]
pub struct AutoRun {
    phase: u8,
    t0: f32,
    /// P6's two shots of the first hunters taken.
    p6: u8,
    /// When the recon proof ended (its crater shot): the sector shot waits half a second after it, or the two clash.
    recon_t: f32,
}

/// `--campaign <dir>`: the region on screen (a screenshot); the barracks opened, men and a vehicle bought, the tank
/// repaired (a screenshot); the first road taken, the save written at the sector's entry read back and checked, the
/// sector's line on screen (a screenshot), then exit. Run again on the same folder it plays the sector it entered: the
/// squads carried on the ground (a screenshot), then exit.
#[allow(clippy::too_many_arguments)]
pub fn auto_run(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut run: ResMut<CampaignRun>,
    mut st: Local<AutoRun>,
    mut exit: MessageWriter<AppExit>,
    inf: Option<Res<crate::systems::infantry::Infantry>>,
    link: Res<super::squads::SquadLink>,
    mut scrap: ResMut<super::economy::Scrap>,
    welcome: Res<super::Welcome>,
    play: Res<super::sector::SectorPlay>,
    recon: Res<super::recon::Recon>,
    (battle, mut rigs, mut debug): (Option<Res<crate::systems::combat::Battle>>, Query<&mut crate::presentation::camera::RtsCamera>, ResMut<crate::presentation::ai_view::AiDebug>),
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    let now = real.elapsed_secs();
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(&dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
        println!("rustline campagna: screenshot {}", dir.join(name).display());
    };
    // the look at a faction's settlement (`RUSTLINE_AUTO_FAC`, design/fazioni.md F0) keeps the camera on the village and
    // runs till the pixel filter's photo run ends it
    if run.screen == ScreenMode::Shut && std::env::var_os("RUSTLINE_AUTO_FAC").is_some() {
        return;
    }
    if run.screen == ScreenMode::Shut && st.phase == 0 {
        // the second run: the sector entered, its squads on the ground
        // the hunters' waves, or the last stand's
        let waves = play.wave_n.max(play.last.as_ref().map_or(0, |l| l.bands.len() as u32));
        if waves > 0 && st.t0 == 0.0 {
            st.t0 = now; // the first hunters are down: the fight in a few seconds
        }
        // P6 (design/percezione-informazione.md §12): the first hunters with F3 on, as they come in by the map's edge
        // and 12 s later walking up the road, knowing nothing of the tank; what they know on the log
        if play.wave_n > 0
            && let (Some(&bi), Some(b), Some(inf)) = (play.hunters.first(), battle.as_deref(), inf.as_deref())
            && let Some(band) = b.bands.get(bi)
        {
            let lead = inf.squads.get(band.squad).and_then(|q| q.soldiers.iter().find(|m| m.alive())).map(|m| m.pos);
            if let Some(at) = lead
                && st.p6 < 2
            {
                debug.0 = true;
                for mut rig in &mut rigs {
                    rig.focus = at;
                    rig.dist = 70.0;
                }
                let due = if st.p6 == 0 { 1.0 } else { 12.0 };
                if now - st.t0 > due {
                    let name = if st.p6 == 0 { "p6-ondata-entra.png" } else { "p6-ondata-strada.png" };
                    println!("rustline campagna: P6 {name}: la banda {bi} a {at:.0}, {:?}, contatto {:?}, punti {:?}", band.state, band.contact, band.wps);
                    shot(&mut commands, name);
                    st.p6 += 1;
                }
            }
        }
        let ready = if waves > 0 { now - st.t0 > 13.0 && st.p6 >= 2 || now - st.t0 > 30.0 } else { now > 40.0 };
        if recon.auto_done && st.recon_t == 0.0 {
            st.recon_t = now;
        }
        // (the engineers' proof, step G2b, needs its minutes: it ends the run itself)
        if now > 5.0 && link.placed && ready && (recon.auto_done && now - st.recon_t > 0.5 || now > 60.0) && std::env::var_os("RUSTLINE_SAPPER").is_none() {
            let inf = inf.as_deref();
            let player: Vec<usize> = inf.map(|i| i.squads.iter().filter(|q| q.side == crate::systems::infantry::Side::Player).map(|q| q.soldiers.len()).collect()).unwrap_or_default();
            println!("rustline campagna: settore {} ripreso dal salvataggio, squadre a terra {:?}, {} rottami", run.save.node, player, scrap.0);
            println!(
                "rustline campagna: {} campi {:?}, missione {} ({}), ondate {}",
                play.camps.len(),
                play.camps.iter().map(|c| c.tier).collect::<Vec<_>>(),
                play.obj.kind,
                if play.obj.done { "compiuta" } else { "in corso" },
                play.wave_n
            );
            let _ = &welcome;
            shot(&mut commands, if play.last.is_some() { "porting-campagna-d3-difesa.png" } else { "porting-campagna-d1-settore.png" });
            st.phase = 3;
            st.t0 = now;
        }
        return;
    }
    match st.phase {
        0 if now > 3.0 => {
            shot(&mut commands, "porting-campagna-a-regione.png");
            st.phase = 10;
            st.t0 = now;
        }
        10 if now - st.t0 > 1.0 => {
            use super::field::{Act, do_act};
            // RUSTLINE_AUTO_JOBS: the first squad's men past the level that opens a new Job, for the barracks' promotions
            if std::env::var_os("RUSTLINE_AUTO_JOBS").is_some() {
                let mut c = run.carry();
                for m in c.squads.iter_mut().take(1).flat_map(|q| q.mem.iter_mut()) {
                    (m.rank, m.xp) = (if m.kind == "recruit" { 1 } else { 2 }, 60.0);
                }
                run.save.carry = Some(c);
            }
            for a in [Act::Toggle, Act::Reinforce(0), Act::Recruit, Act::Vehicle(0), Act::Repair(false)] {
                do_act(&mut run, a);
                if !run.shop_msg.is_empty() {
                    println!("rustline campagna: caserma, {}", run.shop_msg);
                }
            }
            scrap.0 = run.carry().scrap as i32;
            st.phase = 11;
            st.t0 = now;
        }
        11 if now - st.t0 > 1.0 => {
            shot(&mut commands, "porting-campagna-b-caserma.png");
            st.phase = 12;
            st.t0 = now;
        }
        // RUSTLINE_AUTO_JOBS: the promotions taken, the first man his first offer, the second stays in his Job
        12 if now - st.t0 > 1.0 && std::env::var_os("RUSTLINE_AUTO_JOBS").is_some() => {
            for a in [super::field::Act::Job(0, 0, 0), super::field::Act::Job(0, 1, 9)] {
                super::field::do_act(&mut run, a);
                println!("rustline campagna: caserma, {}", run.shop_msg);
            }
            st.phase = 13;
            st.t0 = now;
        }
        13 if now - st.t0 > 1.0 => {
            shot(&mut commands, "porting-campagna-b2-promozioni.png");
            st.phase = 14;
            st.t0 = now;
        }
        12 | 14 if now - st.t0 > 1.0 => {
            super::field::do_act(&mut run, super::field::Act::Toggle);
            st.phase = 1;
            st.t0 = now;
        }
        1 if now - st.t0 > 1.0 => {
            let r = run.camp().reachable();
            // a road to a faction's zone if there is one, its holder hostile: the test of the armed welcome
            let pick = super::auto_road(run.camp());
            if let Some(n) = pick
                && run.camp().nodes[n].faction.is_none()
                && !run.camp().nodes[n].fin
            {
                run.save.camp.nodes[n].faction = Some("disertori".into());
                println!("rustline campagna: prova, nessuna strada porta a una fazione: il settore {n} va ai Disertori");
            }
            // (not for the siege's test, step G6d: its settlement's militia stands with the tank)
            if let Some(f) = pick.and_then(|n| run.camp().nodes[n].faction.clone()).filter(|_| !std::env::var("RUSTLINE_AUTO_OPS").is_ok_and(|v| v == "siege")) {
                run.save.camp.rep.insert(f.clone(), -40);
                println!("rustline campagna: prova, i {} ostili (reputazione -40)", run.cat.t(&format!("faction.{f}.short")));
            }
            println!("rustline campagna: {} strade aperte, si va a {}", r.len(), pick.map_or("nessuno".into(), |n| run.camp().region_name(&run.cat, n)));
            run.enter = pick;
            st.phase = 2;
            st.t0 = now;
        }
        2 if now - st.t0 > 1.0 => {
            let back = super::runsave::load_save(&run.path);
            let ok = back.as_ref() == Some(&run.save);
            println!(
                "rustline campagna: salvataggio all'ingresso del settore {} riletto {}: tappa {}, mosse {}, fronte {:.3}",
                run.save.node,
                if ok { "uguale" } else { "DIVERSO" },
                run.camp().sector,
                run.camp().moves,
                run.camp().front
            );
            shot(&mut commands, "porting-campagna-a-settore.png");
            st.phase = 3;
            st.t0 = now;
        }
        // the interface's tests in the field (heavy_view: RUSTLINE_AUTO_DAMAGE, _ACTIVE, _PASSIVE) need the field a while
        3 if now - st.t0 > if ["RUSTLINE_AUTO_DAMAGE", "RUSTLINE_AUTO_ACTIVE", "RUSTLINE_AUTO_PASSIVE", "RUSTLINE_AUTO_JOBS"].iter().any(|k| std::env::var_os(k).is_some()) { 12.0 } else { 1.5 } => {
            exit.write(AppExit::Success);
            st.phase = 4;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_keeps_ascii_and_writes_accents_with_an_apostrophe() {
        assert_eq!(plain("Città · più"), "Citta' - piu'");
        assert_eq!(plain("4ª Divisione"), "4a Divisione");
    }

    #[test]
    fn colours_and_times_read_as_the_js() {
        assert_eq!(hex("#ff0000", 1.0), Color::srgba(1.0, 0.0, 0.0, 1.0));
        assert_eq!(fmt_t(65.2), "1:06");
        assert_eq!(rep_label(30.0, 30.0).0, "amici");
        assert_eq!(rep_label(-31.0, 30.0).0, "ostili");
    }

    #[test]
    fn the_region_box_leaves_room_for_the_panels() {
        let b = region_box(1600.0, 900.0);
        assert_eq!((b.min.x, b.min.y, b.max.x, b.max.y), (30.0, 84.0, 1338.0, 738.0));
        assert_eq!(camp_pos(b, 0.5, 0.5), Vec2::new(684.0, 411.0));
    }
}
