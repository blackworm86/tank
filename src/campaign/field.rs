//! The field barracks on the campaign map (js/systems/barracks.js `drawBarracks` and the repair tab, js/shop.js
//! @35266ce): the squads with their replacements and transports, a new squad of recruits, the combat vehicles, the
//! tank's repair. The JS opens them in the field workshop at a sector's exit; the port's in-mission workshop belongs
//! to the interface (porting: interfaccia e officina), so the campaign opens its barracks on the map, before the next
//! road, on what the tank carried out (the [`Carry`]). C (or the button) opens and shuts it.
//!
//! Every purchase is saved at once: the save on the map holds the carry as it is now.

use bevy::{prelude::*, window::PrimaryWindow};

use super::{
    CampaignRun, ScreenMode,
    barracks::{self, TRANSPORTS, cost, max_squads, missing_hp, reinforce_cost, repair_cost, transport_of},
    economy::Scrap,
    gifts::{self, Gift, Spot},
    run::Carry,
    runsave,
    screen::{DIM, GOLD, HEAD, TEXT, hex, panel, plain, rect, text, text_w},
};

/// What a barracks button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Open or shut the barracks.
    Toggle,
    /// Replace squad `i`'s fallen.
    Reinforce(usize),
    /// A jeep (0) or a half-track (1) for squad `i`.
    Transport(usize, usize),
    /// One recruit fewer or more in the new squad.
    Fewer,
    /// See `Fewer`.
    More,
    /// The new squad of recruits.
    Recruit,
    /// A light tank (0) or a tank destroyer (1).
    Vehicle(usize),
    /// 50 points of the tank, or all.
    Repair(bool),
    /// Out to the title, the run saved (js campaign.js:538 "Salva ed esci al menu  (Esc)").
    Title,
    /// Man `j` of squad `i` takes the `k`-th Job he is offered, or stays in his own (`k` past the offer).
    Job(usize, usize, usize),
    /// The super specialist of the Rats' waiting goes there ([`gifts::spots`]).
    Gift(Spot),
}

/// The buttons on screen now: where each is and what it does (drawn by the screen, read by [`shop_input`]).
#[derive(Resource, Default, Clone, Debug)]
pub struct Hits(pub Vec<(Rect, Act)>);

/// The combat vehicles for sale, each a squad of its own (`buyVehicle`).
pub const VEHICLES: [(&str, &str); 2] = [("ltank", "Carro leggero"), ("td", "Cacciacarri")];
/// Whether the barracks sells them: not while no sector puts them on the ground (a light tank or a tank destroyer
/// bought stays with the tank, `squads::role_for`; the playability review of 2026-12-17 found the scrap lost).
pub const VEHICLES_ON_SALE: bool = false;
/// The transports for sale, beside a squad's soldiers (`buyTransport`).
pub const TRANSPORT_NAMES: [&str; 2] = ["Jeep", "Half Track"];

/// What a button does to the carry: the line for the barracks, empty when nothing changed. The last stand is not
/// in the port yet (`false`).
pub fn apply(run: &mut CampaignRun, act: Act, max_hp: f64) -> String {
    let cat = run.cat.clone();
    let mut c = run.carry();
    let line = match act {
        Act::Toggle | Act::Title => return String::new(),
        Act::Fewer => {
            run.recruit_n = run.recruit_n.saturating_sub(1).max(1);
            return String::new();
        }
        Act::More => {
            run.recruit_n = (run.recruit_n + 1).min(cat.r("economy.squad_max_size").round().max(1.0) as usize);
            return String::new();
        }
        Act::Reinforce(i) => barracks::reinforce(&cat, &mut c, i),
        Act::Transport(i, k) => barracks::buy_transport(&cat, &mut c, i, TRANSPORTS[k.min(1)]),
        Act::Recruit => barracks::recruit(&cat, &mut c, run.recruit_n, false),
        Act::Vehicle(k) => barracks::buy_vehicle(&cat, &mut c, VEHICLES[k.min(1)].0, false),
        Act::Repair(all) => barracks::repair(&cat, &mut c, max_hp, all),
        Act::Job(i, j, k) => {
            let offer = c.squads.get(i).and_then(|q| q.mem.get(j)).map_or(Vec::new(), |m| barracks::job_offer(&cat, m).0);
            barracks::take_job(&cat, &mut c, i, j, offer.get(k).map(String::as_str))
        }
        Act::Gift(spot) => {
            let Some(g) = gifts::waiting(run.camp()) else { return String::new() };
            let line = gifts::give(&cat, &mut c, g, g.kind(run.camp()), spot);
            if !line.is_empty() {
                run.save.camp.q.insert(g.key().into(), 2);
            }
            line
        }
    };
    run.save.carry = Some(c);
    line
}

/// A button: dimmed and dead when `off`.
#[allow(clippy::too_many_arguments)]
fn button(p: &mut ChildSpawnerCommands, hits: &mut Vec<(Rect, Act)>, x: f32, y: f32, w: f32, h: f32, label: &str, size: f32, act: Act, off: bool) {
    let mut e = p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(x),
            top: Val::Px(y),
            width: Val::Px(w),
            height: Val::Px(h),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(5.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(if off { Color::srgba(0.2, 0.17, 0.14, 0.8) } else { hex("#5a3a20", 1.0) }),
        BorderColor::all(if off { hex("#4a3a2a", 1.0) } else { hex("#c08040", 1.0) }),
    ));
    if !off {
        hits.push((Rect::new(x, y, x + w, y + h), act));
    }
    e.with_children(|q| {
        q.spawn((Text::new(plain(label)), TextFont { font_size: bevy::text::FontSize::Px(size), ..default() }, TextColor(if off { hex(DIM, 1.0) } else { hex(TEXT, 1.0) })));
    });
}

/// The button on the map that opens the barracks, and the one out to the title at the top right.
pub fn draw_open_button(p: &mut ChildSpawnerCommands, hits: &mut Vec<(Rect, Act)>, w: f32, h: f32) {
    button(p, hits, 852.0, h - 140.0, 190.0, 44.0, "Caserma e officina (C)", 14.0, Act::Toggle, false);
    button(p, hits, w - 250.0, 12.0, 230.0, 32.0, "Salva ed esci al menu  (Esc)", 13.0, Act::Title, false);
}

/// A super specialist of the Rats' earned and not picked yet, under the squads' numbers at (`x`, `y`), 470 px wide: who
/// is trained, or which squad the formed man goes to, or whose place he takes (a row for each squad).
fn draw_gift(p: &mut ChildSpawnerCommands, hits: &mut Vec<(Rect, Act)>, run: &CampaignRun, c: &Carry, g: Gift, (x, y): (f32, f32)) {
    let kind = unit_short(run, g.kind(run.camp())).to_lowercase();
    let spots = gifts::spots(&run.cat, c, g);
    let men = spots.iter().any(|s| matches!(s, Spot::Man(..)));
    let ask = match g {
        Gift::Training => format!("Addestramento ({kind}): chi?"),
        Gift::Man if men => format!("Dai Ratti ({kind}): al posto di chi?"),
        Gift::Man => format!("Dai Ratti ({kind}): in quale squadra?"),
    };
    text(p, x, y, &ask, 14.0, hex(GOLD, 1.0));
    if spots.is_empty() {
        text(p, x, y + 24.0, "Nessun soldato con te: aspetta la prossima squadra.", 12.0, hex(DIM, 1.0));
    }
    let mut k = 0;
    let mut row = 0;
    let mut last = usize::MAX;
    for s in spots {
        let (at, w, label) = match s {
            Spot::Man(i, j) => {
                if last != i {
                    row += usize::from(last != usize::MAX);
                    last = i;
                    text(p, x, y + 32.0 + row as f32 * 34.0, &format!("{}.", i + 1), 12.0, hex(DIM, 1.0));
                }
                let m = &c.squads[i].mem[j];
                let who = if m.name.is_empty() { unit_short(run, &m.kind) } else { m.name.clone() };
                let short: String = who.chars().take(17).collect();
                ((x + 18.0 + (j % 4) as f32 * 113.0, y + 24.0 + row as f32 * 34.0), 110.0, short)
            }
            Spot::Squad(_) | Spot::New | Spot::Later => {
                let label = if let Spot::Squad(i) = s { format!("{}. {} ({})", i + 1, c.squads[i].name, c.squads[i].mem.len()) } else { "Una squadra nuova".into() };
                let at = (x + (k % 2) as f32 * 235.0, y + 24.0 + (k / 2) as f32 * 40.0);
                k += 1;
                (at, 227.0, label)
            }
        };
        button(p, hits, at.0, at.1, w, if w > 200.0 { 34.0 } else { 30.0 }, &label, 11.0, Act::Gift(s), false);
    }
}

/// The barracks over the region (`drawBarracks` and the repair tab).
pub fn draw_shop(p: &mut ChildSpawnerCommands, hits: &mut Vec<(Rect, Act)>, run: &CampaignRun, w: f32, h: f32) {
    let cat = &run.cat;
    let c: Carry = run.carry();
    let (pw, ph) = (1040.0_f32, 620.0_f32);
    let (x0, y0) = (((w - pw) * 0.5).max(10.0), ((h - ph) * 0.5).max(10.0));
    panel(p, x0, y0, pw, ph);
    text(p, x0 + 24.0, y0 + 14.0, "OFFICINA DA CAMPO - la caserma", 20.0, hex("#ffcf8a", 1.0));
    text(p, x0 + pw - 220.0, y0 + 16.0, &format!("{} rottami", c.scrap), 18.0, hex(GOLD, 1.0));
    button(p, hits, x0 + pw - 70.0, y0 + 10.0, 54.0, 32.0, "X", 15.0, Act::Toggle, false);
    let cy = y0 + 56.0;
    // the squads: replacements, else a transport, else whole
    text(p, x0 + 24.0, cy, "Le tue squadre", 17.0, hex(HEAD, 1.0));
    for (i, sq) in c.squads.iter().enumerate() {
        let yy = cy + 30.0 + i as f32 * 58.0;
        rect(p, x0 + 24.0, yy, 480.0, 50.0, Color::srgba(1.0, 1.0, 1.0, 0.05));
        text(p, x0 + 34.0, yy + 6.0, &format!("{}. {}", i + 1, sq.name), 15.0, hex(TEXT, 1.0));
        let kinds: Vec<String> = sq.mem.iter().map(|m| unit_short(run, &m.kind)).collect();
        let fallen = if sq.fallen.is_empty() { String::new() } else { format!("  - caduti: {}", sq.fallen.len()) };
        text(p, x0 + 34.0, yy + 28.0, &format!("{}{fallen}", kinds.join(", ")), 11.0, hex(DIM, 1.0));
        let miss = sq.fallen.len();
        if miss > 0 {
            let price = reinforce_cost(cat, sq);
            button(p, hits, x0 + 300.0, yy + 8.0, 194.0, 34.0, &format!("Rimpiazza {miss} ({price})"), 13.0, Act::Reinforce(i), c.scrap < price);
        } else if transport_of(sq).is_none() && sq.mem.iter().any(|m| !barracks::is_vehicle(cat, &m.kind)) {
            for (k, d) in TRANSPORT_NAMES.iter().enumerate() {
                let price = cost(cat, TRANSPORTS[k]);
                button(p, hits, x0 + 300.0 + k as f32 * 98.0, yy + 8.0, 94.0, 34.0, &format!("{d} {price}"), 11.0, Act::Transport(i, k), c.scrap < price);
            }
        } else {
            text(p, x0 + 400.0, yy + 16.0, "Al completo", 14.0, hex("#8fd86a", 1.0));
        }
    }
    if c.squads.is_empty() {
        text(p, x0 + 24.0, cy + 34.0, "Nessuna squadra.", 15.0, hex(DIM, 1.0));
    }
    // the men waiting for a new Job: the same choice as on their card in the field, "Resta" last
    let ready: Vec<(usize, usize, Vec<String>, bool)> = c
        .squads
        .iter()
        .enumerate()
        .flat_map(|(i, q)| q.mem.iter().enumerate().map(move |(j, m)| (i, j, m)))
        .filter_map(|(i, j, m)| {
            let (offer, stay) = barracks::job_offer(cat, m);
            (!offer.is_empty()).then_some((i, j, offer, stay))
        })
        .collect();
    if !ready.is_empty() {
        let py = cy + 30.0 + c.squads.len().max(1) as f32 * 58.0 + 6.0;
        let rows = (((y0 + ph - 162.0 - py - 24.0) / 36.0).floor().max(1.0)) as usize;
        text(p, x0 + 24.0, py, "Promozioni: scegli il nuovo incarico", 15.0, hex(HEAD, 1.0));
        for (n, (i, j, offer, stay)) in ready.iter().take(rows).enumerate() {
            let yy = py + 24.0 + n as f32 * 36.0;
            let m = &c.squads[*i].mem[*j];
            let level = crate::systems::jobs::JOB_LEVELS[m.rank.min(3) as usize];
            text(p, x0 + 24.0, yy + 8.0, &format!("{}. {} {level}", i + 1, unit_short(run, &m.kind)), 11.0, hex(TEXT, 1.0));
            let mut bx = x0 + 204.0;
            for (k, o) in offer.iter().enumerate() {
                button(p, hits, bx, yy, 76.0, 30.0, &unit_short(run, o), 11.0, Act::Job(*i, *j, k), false);
                bx += 80.0;
            }
            if *stay {
                button(p, hits, bx, yy, 76.0, 30.0, "Resta", 11.0, Act::Job(*i, *j, offer.len()), false);
            }
        }
        if ready.len() > rows {
            text(p, x0 + 24.0, py + 24.0 + rows as f32 * 36.0, &format!("... e altri {}", ready.len() - rows), 12.0, hex(DIM, 1.0));
        }
    }
    // a new squad of recruits
    let rx = x0 + 540.0;
    let n = run.recruit_n;
    let full = c.squads.len() >= max_squads(cat, false);
    text(p, rx, cy, "Nuova squadra di reclute", 17.0, hex(HEAD, 1.0));
    text_w(p, rx, cy + 26.0, 470.0, "Tutti partono da Recluta: con l'esperienza ognuno sceglie il suo incarico (Fuciliere, Esploratore, Medico, Geniere, poi le specializzazioni).", 12.0, hex(DIM, 1.0));
    let max_n = cat.r("economy.squad_max_size").round().max(1.0) as usize;
    button(p, hits, rx, cy + 80.0, 44.0, 40.0, "-", 18.0, Act::Fewer, n <= 1);
    text(p, rx + 66.0, cy + 90.0, &format!("{n} reclute"), 15.0, hex(TEXT, 1.0));
    button(p, hits, rx + 170.0, cy + 80.0, 44.0, 40.0, "+", 18.0, Act::More, n >= max_n);
    let rc = cost(cat, "recruit") * n as i64;
    button(p, hits, rx + 230.0, cy + 80.0, 230.0, 40.0, &format!("Arruola {n} ({rc})"), 14.0, Act::Recruit, c.scrap < rc || full);
    // the combat vehicles (only while they take the field, VEHICLES_ON_SALE)
    let mut vy = cy + 140.0;
    if VEHICLES_ON_SALE {
        text(p, rx, vy, "Mezzi da combattimento (una squadra ciascuno)", 15.0, hex(HEAD, 1.0));
        for (k, (id, d)) in VEHICLES.iter().enumerate() {
            let price = cost(cat, id);
            button(p, hits, rx + k as f32 * 158.0, vy + 24.0, 148.0, 46.0, &format!("{d} - {price}"), 12.0, Act::Vehicle(k), c.scrap < price || full);
        }
    } else {
        vy -= 82.0;
    }
    text(p, rx, vy + 82.0, &format!("Squadre: {} / {}  -  al massimo {max_n} soldati per squadra", c.squads.len(), max_squads(cat, false)), 13.0, hex(DIM, 1.0));
    text_w(p, rx, vy + 104.0, 470.0, "Jeep (4 posti) e Half Track (6 posti, mitragliatrice pesante) si assegnano a una squadra dalla sua riga: non occupano uno slot.", 12.0, hex(DIM, 1.0));
    if let Some(g) = gifts::waiting(run.camp()) {
        draw_gift(p, hits, run, &c, g, (rx, vy + 142.0));
    }
    // the tank's repair
    let ty = y0 + ph - 150.0;
    rect(p, x0 + 24.0, ty - 12.0, pw - 48.0, 1.0, hex("#7a5a3a", 1.0));
    let max_hp = run.tank_max;
    let miss = missing_hp(&c, max_hp);
    text(p, x0 + 24.0, ty, "Integrita' del carro", 17.0, hex(TEXT, 1.0));
    rect(p, x0 + 24.0, ty + 28.0, 520.0, 18.0, Color::srgba(0.0, 0.0, 0.0, 0.5));
    rect(p, x0 + 24.0, ty + 28.0, 520.0 * c.hp as f32, 18.0, hex(if c.hp > 0.35 { "#8fd86a" } else { "#e0503a" }, 1.0));
    text(p, x0 + 560.0, ty + 28.0, &format!("{} / {}", (c.hp * max_hp).ceil(), max_hp.round()), 14.0, hex(TEXT, 1.0));
    button(p, hits, x0 + 24.0, ty + 56.0, 250.0, 40.0, &format!("Ripara 50 ({})", repair_cost(cat, miss.min(50.0))), 14.0, Act::Repair(false), miss <= 0.0);
    button(p, hits, x0 + 294.0, ty + 56.0, 250.0, 40.0, &format!("Ripara tutto ({})", repair_cost(cat, miss)), 14.0, Act::Repair(true), miss <= 0.0);
    text(p, x0 + 24.0, ty + 108.0, "Il carro si ripara qui, tra un settore e l'altro. Ogni rottame conta.", 13.0, hex(DIM, 1.0));
    if !run.shop_msg.is_empty() {
        text(p, x0 + 580.0, ty + 66.0, &run.shop_msg, 15.0, hex(GOLD, 1.0));
    }
}

/// What the region says while a super specialist of the Rats' waits for his man ([`gifts::waiting`]).
pub fn gift_line(run: &CampaignRun) -> Option<String> {
    let g = gifts::waiting(run.camp())?;
    let what = unit_short(run, g.kind(run.camp())).to_lowercase();
    Some(match g {
        Gift::Training => format!("I Ratti addestrano uno dei nostri ({what}): scegli chi in caserma (C)."),
        Gift::Man => format!("Un soldato dei Ratti ({what}) aspetta un posto: scegli la squadra in caserma (C)."),
    })
}

/// A unit's name (`unit.<id>.name` in the language), else its id.
fn unit_short(run: &CampaignRun, k: &str) -> String {
    let key = format!("unit.{k}.name");
    let t = run.cat.t(&key);
    if t == key { k.to_owned() } else { t }
}

/// C (or a button) opens and shuts the barracks on the map; a button pressed buys, the carry is saved, the scrap shown
/// everywhere follows.
pub fn shop_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    hits: Res<Hits>,
    mut run: ResMut<CampaignRun>,
    (mut scrap, mut sfx): (ResMut<Scrap>, ResMut<super::CampaignSfx>),
    mut exit: MessageWriter<AppExit>,
) {
    if run.screen != ScreenMode::Travel || run.enter.is_some() {
        return;
    }
    let mut acts: Vec<Act> = Vec::new();
    if mouse.just_pressed(MouseButton::Left)
        && let Some(m) = windows.single().ok().and_then(Window::cursor_position)
    {
        // the last drawn on top: the barracks over the button that opens it
        acts.extend(hits.0.iter().rev().find(|(r, _)| r.contains(m)).map(|(_, a)| *a));
    }
    if keys.just_pressed(KeyCode::KeyC) || (run.shop && keys.just_pressed(KeyCode::Escape)) {
        acts.push(Act::Toggle);
    } else if !run.shop && keys.just_pressed(KeyCode::Escape) {
        acts.push(Act::Title);
    }
    // out to the title: the run is saved on the map already (`departSector`); the automatic run has no title
    if acts.contains(&Act::Title) {
        if run.auto.is_none() {
            super::relaunch_title(&mut exit);
        }
        return;
    }
    let before = run.carry().scrap;
    for act in acts {
        do_act(&mut run, act);
    }
    // a purchase at the barracks: the coin (js barracks.js:28-64)
    if run.carry().scrap != before {
        sfx.0.push(crate::presentation::sound::SfxKind::Coin);
    }
    let now = run.carry().scrap as i32;
    if scrap.0 != now {
        scrap.0 = now;
    }
}

/// One act on the barracks, saved (the automatic run uses it too).
pub fn do_act(run: &mut CampaignRun, act: Act) {
    if act == Act::Toggle {
        run.shop = !run.shop;
        run.shop_msg.clear();
        run.dirty = true;
        return;
    }
    let max_hp = run.tank_max;
    let line = apply(run, act, max_hp);
    if !line.is_empty() {
        run.shop_msg = line;
        if run.auto.is_none()
            && let Err(e) = runsave::write_save(&run.path, &run.save)
        {
            eprintln!("rustline campagna: {e}");
        }
    }
    run.dirty = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_spend_the_carrys_scrap_and_the_recruits_stay_within_the_squad_size() {
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).unwrap();
        let mut cfg = crate::config::GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        let mut seed = crate::core::GameSeed(7);
        let dir = std::env::temp_dir().join(format!("rustline_field_{}", std::process::id()));
        let cli = crate::core::Cli::parse(&["--campaign".to_owned(), dir.display().to_string()]).unwrap();
        let mut run = super::super::prepare_run(&cli, std::path::Path::new("."), &content, &mut cfg, &mut seed).unwrap().unwrap();
        let mut c = run.carry();
        c.scrap = 1000;
        c.hp = 0.5;
        c.squads.clear();
        run.save.carry = Some(c);
        run.tank_max = 300.0;
        for _ in 0..20 {
            apply(&mut run, Act::More, 300.0);
        }
        let max_n = run.cat.r("economy.squad_max_size").round() as usize;
        assert_eq!(run.recruit_n, max_n);
        let line = apply(&mut run, Act::Recruit, 300.0);
        assert!(line.contains("arruolata"), "{line}");
        let c = run.carry();
        assert_eq!(c.squads.len(), 1);
        let spent = cost(&run.cat, "recruit") * max_n as i64;
        assert_eq!(c.scrap, 1000 - spent);
        apply(&mut run, Act::Repair(true), 300.0);
        let c = run.carry();
        assert_eq!(c.hp, 1.0);
        assert_eq!(c.scrap, 1000 - spent - repair_cost(&run.cat, 150.0));
        apply(&mut run, Act::Transport(0, 1), 300.0);
        assert!(transport_of(&run.carry().squads[0]).is_some_and(|m| m.kind == "htrack"));
    }
}
