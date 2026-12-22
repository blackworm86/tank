//! The expanded card's photo run (`RUSTLINE_CARD_RUN=<folder>`, the evidence of production/qa/evidence/carta-espansa/;
//! design/interfaccia-v01.md, the soldier's expanded card): two squads of ours, one man of each Job at a level of his
//! own, the game paused; the window's own cursor, moved there, rests on each man's card and the card is photographed
//! (`carta-<job>.png`); then a power not opened yet under the mouse (`potere-chiuso.png`), a power pressed and waiting
//! for its point (`potere-in-attesa.png`), its point given on the field (`potere-dato.png`), a squad out of the tank's
//! radio (`fuori-radio.png`) and the engineer ready for a Job (`promozione-carta-eng.png`, the golden key). The clicks
//! are the window's own mouse buttons (the input messages the game reads), so every system that reads the mouse sees
//! them, not only the interface (the coordinator, 2026-12-22: tried with the real cursor). Two checks, in the log as
//! `PROVA … ok` or `PROVA … FALLITA`: a left and a right click on an empty part of the open card give no squad an order,
//! pick none and open no menu; the charge pressed on the engineer's card and given on the field is his alone. The log
//! says each photo; exit 0 at the end.

use bevy::prelude::*;

use super::expanded_card::{self as ec, Expanded};
use super::paint::Paint;
use bevy::input::{ButtonState, mouse::MouseButtonInput};
use crate::{
    config::GameConfig,
    systems::infantry::{Infantry, Side},
    world::VoxelMap,
};

/// The men's Jobs and levels, squad by squad (the engineer of level 2 ready for a Job).
const MEN: [[(&str, u32); 4]; 2] = [[("recruit", 0), ("rifle", 1), ("scout", 2), ("medic", 3)], [("eng", 2), ("mg", 1), ("sniper", 2), ("at", 2)]];

/// Real seconds the run waits for the map and the squads; the mouse's rest before a photo (the card opens at 0.3 s).
const SETTLE_S: f32 = 10.0;
const REST_S: f32 = 0.8;

/// One move of the window's cursor: where, a click there (none, the left or the right button), the photo once it has
/// rested (none: no photo), and a check then.
struct Move {
    at: Vec2,
    click: Option<MouseButton>,
    photo: Option<String>,
    check: Check,
}

/// What a move checks once it has rested.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Check {
    #[default]
    None,
    /// Keep the squads' orders and picks, to compare.
    Keep,
    /// The squads' orders and picks as kept, no menu open, the card still open.
    Untouched,
    /// The engineer alone on his own order, his mates not.
    Alone,
    /// The control: the same click with no card there reaches the field (an order given, or the menu open).
    Reached,
}

/// The squads' orders and picks, to compare: each squad's orders given, order and task, and the squads picked.
fn orders_of(inf: &Infantry) -> String {
    let each: Vec<String> = inf.squads.iter().map(|q| format!("{} {:?} {:?}", q.orders_n, q.order, q.task)).collect();
    format!("{each:?} {:?}", inf.picked())
}

/// Where the run is.
#[derive(Default)]
pub struct CardRun {
    step: usize,
    t0: f32,
    moves: Vec<Move>,
    /// The photo to take once the mouse has rested, and the check.
    due: Option<String>,
    /// See `due`.
    check: Check,
    /// A button to let go of on the next frame.
    up: Option<MouseButton>,
    /// The squads' orders and picks kept ([`orders_of`]).
    kept: String,
}

/// `RUSTLINE_CARD_RUN=<folder>`: see the module.
#[allow(clippy::too_many_arguments)]
pub fn drive_card_run(
    (real, cfg): (Res<Time<Real>>, Res<GameConfig>),
    map: Option<Res<VoxelMap>>,
    (inf, jobs): (Option<ResMut<Infantry>>, Option<Res<crate::systems::jobs::Jobs>>),
    tanks: Query<&crate::systems::tank::Tank>,
    mut vt: ResMut<Time<Virtual>>,
    (mut xc, paint, menu): (ResMut<Expanded>, Res<Paint>, Option<Res<super::ordermenu::OrderMenu>>),
    (mut windows, mut buttons): (Query<(Entity, &mut Window), With<bevy::window::PrimaryWindow>>, MessageWriter<MouseButtonInput>),
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut run: Local<CardRun>,
) {
    let Ok(dir) = std::env::var("RUSTLINE_CARD_RUN") else { return };
    let dir = std::path::PathBuf::from(dir);
    let (Some(map), Some(mut inf)) = (map, inf) else { return };
    let Ok(t) = tanks.single() else { return };
    let Ok((win_e, mut win)) = windows.single_mut() else { return };
    let now = real.elapsed_secs();
    if let Some(b) = run.up.take() {
        buttons.write(MouseButtonInput { button: b, state: ButtonState::Released, window: win_e });
    }
    let cv = &super::v01::layout().slots.cards;
    // a man's card on the screen (1280 x 720: the squads' block has no offset), its middle
    let card = |s: usize, k: usize| cv.slot(s, k).map(|(_, cx)| Vec2::new(cx + cv.card_w / 2.0, cv.y + cv.h / 2.0));
    let ours = |inf: &Infantry| -> Vec<usize> { (0..inf.squads.len()).filter(|&s| inf.squads[s].side == Side::Player && !inf.squads[s].ward).collect() };
    match run.step {
        0 => (run.step, run.t0) = (1, now),
        // two squads of ours, one man of each Job, the game paused
        1 if now - run.t0 >= SETTLE_S => {
            for _ in ours(&inf).len()..2 {
                let at = t.pos + Vec2::new(-6.0, -6.0);
                let _ = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, at, "rifle", 4, cfg.infantry.hp, Side::Player);
            }
            inf.number_squads();
            for (q, si) in ours(&inf).into_iter().take(2).enumerate() {
                let sq = &mut inf.squads[si];
                sq.soldiers.truncate(4);
                // four men a squad: one more like the first where it has fewer
                while sq.soldiers.len() < 4 {
                    let k = sq.soldiers.len();
                    let mut x = sq.soldiers[0].clone();
                    (x.face, x.name) = (super::portrait::face_seed(&[0xCA7D, q as u64, k as u64]), String::new());
                    x.pos += Vec2::new(1.0, 0.0) * k as f32;
                    sq.soldiers.push(x);
                }
                for (k, (role, level)) in MEN[q].iter().enumerate() {
                    let Some(m) = sq.soldiers.get_mut(k) else { continue };
                    if let Some(r) = cfg.role.iter().position(|d| d.id == *role) {
                        m.role = r;
                    }
                    (m.job.rank, m.job.xp) = (*level, if *role == "recruit" { 1000.0 } else { 0.0 });
                    // the powers his Job and level open, as the Jobs' step opens them while time runs (paused here)
                    if let Some(jb) = jobs.as_deref() {
                        (m.job.open, m.job.gated) = (jb.rules.open_mask(role, *level), true);
                    }
                }
            }
            // the first squad picked: a right click on the field would give it an order
            inf.selected = ours(&inf).first().copied();
            vt.pause();
            let mut moves = Vec::new();
            // each man's card, the mouse resting on it
            for (q, men) in MEN.iter().enumerate() {
                for (k, (role, _)) in men.iter().enumerate() {
                    if let Some(at) = card(q, k) {
                        // the engineer of level 2 is offered the anti-tank: his card shows the golden key
                        let photo = if *role == "eng" { "promozione-carta-eng.png".to_owned() } else { format!("carta-{role}.png") };
                        moves.push(Move { at, click: None, photo: Some(photo), check: Check::None });
                    }
                }
            }
            // the rifleman's flashbang (level 2) under the mouse: a power not opened yet; then a left and a right click on
            // the card's empty middle, which must reach nothing under it
            if let (Some(c), Some((_, cx))) = (card(0, 1), cv.slot(0, 0)) {
                let at = ec::corner(cx, cv.y);
                moves.push(Move { at: c, click: None, photo: None, check: Check::None });
                moves.push(Move { at: at + Vec2::new(9.0 + 84.0 + 18.0, 88.0 + 18.0), click: None, photo: Some("potere-chiuso.png".into()), check: Check::Keep });
                // an empty corner of the card (over the pips), with the field under it once the card is closed
                let empty = at + Vec2::new(ec::W - 16.0, 12.0);
                moves.push(Move { at: empty, click: Some(MouseButton::Left), photo: None, check: Check::Untouched });
                moves.push(Move { at: empty, click: Some(MouseButton::Right), photo: None, check: Check::Untouched });
                // the control: the card closed (the mouse off it), the same right click there reaches the field
                moves.push(Move { at: Vec2::new(640.0, 200.0), click: None, photo: None, check: Check::None });
                moves.push(Move { at: empty, click: Some(MouseButton::Right), photo: Some("controllo-clic-sul-campo.png".into()), check: Check::Reached });
                moves.push(Move { at: Vec2::new(640.0, 200.0), click: Some(MouseButton::Right), photo: None, check: Check::None });
            }
            // the engineer's charge pressed: the card closes, the pointer waits for the point over the field; the point
            // given there, the charge goes to him alone
            if let (Some(c), Some((_, cx))) = (card(1, 0), cv.slot(1, 0)) {
                let at = ec::corner(cx, cv.y);
                let field = Vec2::new(640.0, 300.0);
                moves.push(Move { at: c, click: None, photo: None, check: Check::None });
                moves.push(Move { at: at + Vec2::new(9.0 + 18.0, 88.0 + 18.0), click: Some(MouseButton::Left), photo: None, check: Check::None });
                moves.push(Move { at: field, click: None, photo: Some("potere-in-attesa.png".into()), check: Check::None });
                moves.push(Move { at: field, click: Some(MouseButton::Left), photo: Some("potere-dato.png".into()), check: Check::Alone });
            }
            run.moves = moves;
            (run.step, run.t0) = (2, now);
        }
        // a move every REST_S, its photo once the mouse has rested
        2 if now - run.t0 >= REST_S => {
            if let Some(name) = run.due.take() {
                shot(&mut commands, &dir, &name);
                println!("rustline carta: {name}, carta aperta {:?}, potere in attesa {}", xc.open, xc.aim.is_some());
            }
            match std::mem::replace(&mut run.check, Check::None) {
                Check::Keep => run.kept = orders_of(&inf),
                Check::Untouched => {
                    let (same, shut, open) = (orders_of(&inf) == run.kept, menu.as_deref().is_none_or(|m| m.open.is_none()), xc.open.is_some());
                    let ok = same && shut && open;
                    println!("PROVA clic nella carta: {} (ordini e scelte uguali {same}, nessun menu {shut}, carta aperta {open})", if ok { "ok" } else { "FALLITA" });
                }
                Check::Reached => {
                    let (changed, menu_open) = (orders_of(&inf) != run.kept, menu.as_deref().is_some_and(|m| m.open.is_some()));
                    let ok = (changed || menu_open) && xc.open.is_none();
                    println!("PROVA controllo, lo stesso clic senza carta: {} (ordini o scelte cambiati {changed}, menu aperto {menu_open})", if ok { "arriva al campo" } else { "NON ARRIVA: la prova di cattura non dimostra nulla" });
                }
                Check::Alone => {
                    let q = ours(&inf).get(1).map(|&si| &inf.squads[si]);
                    let solo: Vec<bool> = q.map(|q| q.soldiers.iter().map(|m| m.solo.is_some()).collect()).unwrap_or_default();
                    let ok = solo.first() == Some(&true) && solo.iter().skip(1).all(|s| !s);
                    println!("PROVA potere al solo soldato: {} (uomini con un ordine loro {solo:?})", if ok { "ok" } else { "FALLITA" });
                }
                Check::None => {}
            }
            if run.moves.is_empty() {
                // the second squad far from the tank, out of its radio: its card grey (no sniper: he is heard
                // anywhere), the power waiting for its point given up
                xc.aim = None;
                let far = [Vec2::splat(map.side_m() - 10.0), Vec2::splat(10.0)].into_iter().max_by(|a, b| a.distance(t.pos).total_cmp(&b.distance(t.pos))).unwrap_or_default();
                if let Some(&si) = ours(&inf).get(1) {
                    let mg = cfg.role.iter().position(|d| d.id == "mg");
                    for m in &mut inf.squads[si].soldiers {
                        (m.pos, m.prev) = (far, far);
                        if cfg.role.get(m.role).is_some_and(|r| r.id == "sniper" || r.id == "scout") {
                            m.role = mg.unwrap_or(m.role);
                        }
                    }
                }
                if let Some(c) = card(1, 0) {
                    win.set_cursor_position(Some(c * paint.scale));
                }
                (run.step, run.t0) = (3, now);
                return;
            }
            let m = run.moves.remove(0);
            win.set_cursor_position(Some(m.at * paint.scale));
            if let Some(b) = m.click {
                buttons.write(MouseButtonInput { button: b, state: ButtonState::Pressed, window: win_e });
                run.up = Some(b);
            }
            (run.due, run.check) = (m.photo, m.check);
            run.t0 = now;
        }
        3 if now - run.t0 >= REST_S * 2.0 => {
            shot(&mut commands, &dir, "fuori-radio.png");
            (run.step, run.t0) = (4, now);
        }
        4 if now - run.t0 >= REST_S => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

/// A photo of the window into `dir/name`.
fn shot(commands: &mut Commands, dir: &std::path::Path, name: &str) {
    let _ = std::fs::create_dir_all(dir);
    commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(dir.join(name)));
    println!("rustline carta: foto {name}");
}
