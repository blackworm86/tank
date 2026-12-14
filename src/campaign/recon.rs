//! The tank and its infantry look after each other (js/systems/recon.js @35266ce, iteration 153; the director: "la
//! fanteria va in esplorazione davanti, protegge il carro; il carro protegge la fanteria"):
//! - **Avanti in ricognizione**: a squad goes `recon_ahead` metres before the tank, cover to cover, a new point each
//!   time the tank has moved `recon_step`; at the first enemy one of its men sees, it stops in cover and says what and
//!   where; after `recon_resume` seconds with none seen it goes on. Any other order to the squad ends it.
//! - **Chiamata di fuoco**: a squad in radio with half its men or more pinned asks the tank for fire on who pins it
//!   (the raider whose tracer ends among them), every `callfire_cd` at most; a red ring stays on him `callfire_keep`.
//!
//! The order is given with V on the selected squad until the order menu (porting: interfaccia) has its entry: it calls
//! [`Recon::start`]. The fight's own code takes the rest from [`step`]: a squad on recon moves quietly
//! (`Battle::quiet_squads`, js squads.js `stealthy`), and our men weigh the called enemy nearer (`Battle::called`,
//! `callfire_k`).

use bevy::prelude::*;

use super::{CampaignRun, ScreenMode, intel::clock_to, sector::SectorPlay};
use crate::{
    config::GameConfig,
    systems::{
        ai::SupLevel,
        combat::{Battle, Rules, eye_sees, field_eyes, sees},
        fog::Eye,
        infantry::{Infantry, OrderKind, Side, ground_y},
        mission::{Mission, Outcome},
        tank::Tank,
    },
    world::VoxelMap,
};

/// One squad on recon (`sq.order = { t: 'recon' }`).
#[derive(Clone, Debug, PartialEq)]
pub struct OnRecon {
    /// Stopped at a contact.
    pub halt: bool,
    /// Mission seconds an enemy was last seen.
    pub seen_t: f32,
    /// The point ahead it was last sent to.
    pub ahead: Option<Vec2>,
    /// The order it was given last: if the squad's order is another, the player gave it one.
    given: Option<(OrderKind, Vec2)>,
    /// The squad's [`crate::systems::infantry::Squad::orders_n`] when it set off: another order given since ends it.
    orders_n: u32,
}

/// An enemy marked on the ground: a contact (gold) or a call for fire (red) on one raider.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// The raider: squad, man.
    pub foe: (usize, usize),
    /// Mission seconds it was marked.
    pub t: f32,
    /// A call for fire (else a contact).
    pub fire: bool,
    /// The squad that called.
    pub by: usize,
}

/// The squads on recon and the calls for fire.
#[derive(Resource, Default, Clone, Debug)]
pub struct Recon {
    /// By squad: on recon or not.
    pub on: Vec<Option<OnRecon>>,
    /// By squad: mission seconds of its last call for fire.
    pub call_t: Vec<f32>,
    /// The marks on the ground.
    pub marks: Vec<Mark>,
    /// Squads to send on recon at the next step (the order menu or the key).
    pub asked: Vec<usize>,
    /// The automatic run's recon test is over (the run waits for it before it ends).
    pub auto_done: bool,
    /// By band of the fight: how long a scout of ours has watched it without a break, seconds (design/percezione-
    /// informazione.md §5, P8).
    pub watch_s: Vec<f32>,
    /// By band: its card is open, a scout having watched it `scout_watch_s` (men, arms, radio, task).
    pub cards: Vec<bool>,
    /// The radio men and runners a sniper of ours has seen, squad and man: marked till they fall (§5, P8).
    pub marked: Vec<(usize, usize)>,
    /// The fight the watches and marks belong to ([`Battle::serial`]): a new one starts them again.
    serial: Option<u64>,
    tick: f32,
}

/// Each frame of any fight, the game's, the sandbox's, a stage of modules' (design/percezione-informazione.md P8): what
/// our scouts and snipers learn ([`Recon::watched`]), on the fog's eyes.
pub fn watch_step(time: Res<Time>, cfg: Res<GameConfig>, mut recon: ResMut<Recon>, battle: Option<Res<Battle>>, inf: Option<Res<Infantry>>, tanks: Query<&Tank>) {
    let (Some(b), Some(inf), Ok(t)) = (battle, inf, tanks.single()) else { return };
    if recon.serial != Some(b.serial) {
        (recon.watch_s, recon.cards, recon.marked, recon.serial) = (Vec::new(), Vec::new(), Vec::new(), Some(b.serial));
    }
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    recon.watched(&r, &b, &inf, t, b.tank_hp > 0.0, time.delta_secs());
}

impl Recon {
    /// "Avanti in ricognizione" for squad `s` (`orderRecon`): taken at the next step.
    pub fn start(&mut self, s: usize) {
        self.asked.push(s);
    }

    /// Whether band `b`'s card is open (P8).
    pub fn card_open(&self, b: usize) -> bool {
        self.cards.get(b).copied().unwrap_or(false)
    }

    /// What our scouts and snipers learn in `dt` seconds (design/percezione-informazione.md §5, P8). A band a scout of
    /// ours sees (one living man of it, in the scout's eye: [`Battle::eyes`], else [`field_eyes`]) keeps its watch
    /// going; unseen by any scout, its watch starts again; watched `scout_watch_s`, its card opens and stays open. A
    /// band's radio man or runner a sniper of ours sees is marked; a mark goes when its man falls.
    pub fn watched(&mut self, r: &Rules, b: &Battle, inf: &Infantry, tank: &Tank, tank_alive: bool, dt: f32) {
        let n = b.bands.len();
        self.watch_s.resize(n, 0.0);
        self.cards.resize(n, false);
        let own;
        let eyes = if b.eyes.is_empty() {
            own = field_eyes(r, inf, tank, tank_alive);
            &own[..]
        } else {
            &b.eyes[..]
        };
        let trade = |e: &Eye| e.by.and_then(|(s, i)| inf.squads.get(s)?.soldiers.get(i)).filter(|m| m.alive()).and_then(|m| r.roles.get(m.role)).map(|d| d.id.as_str());
        let scouts: Vec<&Eye> = eyes.iter().filter(|e| trade(e) == Some("scout")).collect();
        let snipers: Vec<&Eye> = eyes.iter().filter(|e| trade(e) == Some("sniper")).collect();
        let man = |s: usize, i: usize| inf.squads.get(s).and_then(|q| q.soldiers.get(i)).filter(|m| m.alive());
        let seen_by = |list: &[&Eye], s: usize, i: usize| man(s, i).is_some_and(|m| list.iter().any(|e| eye_sees(r, inf, e, m.pos, m.y, b.hidden(r, inf, s, i))));
        for (k, band) in b.bands.iter().enumerate() {
            let s = band.squad;
            let men = inf.squads.get(s).map_or(0, |q| q.soldiers.len());
            if (0..men).any(|i| seen_by(&scouts, s, i)) {
                self.watch_s[k] += dt;
                if self.watch_s[k] >= r.ai.perception.scout_watch_s - 1e-4 {
                    self.cards[k] = true;
                }
            } else {
                self.watch_s[k] = 0.0;
            }
            for i in band.radio.into_iter().chain(band.runner.as_ref().map(|e| e.man)) {
                if !self.marked.contains(&(s, i)) && seen_by(&snipers, s, i) {
                    self.marked.push((s, i));
                }
            }
        }
        self.marked.retain(|&(s, i)| man(s, i).is_some());
    }
}

/// The point ahead of a tank at `pos` heading `heading` (`recon_ahead` metres, its nose's way).
pub fn ahead_of(pos: Vec2, heading: f32, ahead: f32) -> Vec2 {
    pos + Vec2::new(heading.sin(), heading.cos()) * ahead
}

/// Whether a squad with `pinned` of its `men` pinned asks for fire: half of them or more.
pub fn pinned_down(pinned: usize, men: usize) -> bool {
    men > 0 && pinned >= men.div_ceil(2)
}

/// Distances on the radio, to 5 m.
fn to5(d: f32) -> i32 {
    ((d / 5.0).round() * 5.0) as i32
}

/// Each frame of play, twice a second: the squads on recon and the calls for fire.
#[allow(clippy::too_many_arguments)]
pub fn step(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    mut recon: ResMut<Recon>,
    (map, mission, battle, inf): (Option<Res<VoxelMap>>, Option<Res<Mission>>, Option<ResMut<Battle>>, Option<ResMut<Infantry>>),
    (tanks, mut sfx): (Query<&Tank>, ResMut<super::CampaignSfx>),
) {
    let (Some(map), Some(m), Some(mut b), Some(mut inf)) = (map, mission, battle, inf) else { return };
    if !play.ready || m.outcome != Outcome::Playing || run.screen != ScreenMode::Shut {
        return;
    }
    let Ok(t) = tanks.single() else { return };
    let cat = &run.cat;
    let n = inf.squads.len();
    recon.on.resize(n, None);
    recon.call_t.resize(n, -99.0);
    let mut lines: Vec<(String, String)> = Vec::new();
    for s in std::mem::take(&mut recon.asked) {
        if inf.squads.get(s).is_some_and(|q| q.side == Side::Player && !q.ward && q.soldiers.iter().any(|x| x.alive())) {
            // the recon is an order: the old one goes (crate::systems::orders::clear), and any order after it ends it
            crate::systems::orders::clear(&mut inf, s);
            recon.on[s] = Some(OnRecon { halt: false, seen_t: -99.0, ahead: None, given: None, orders_n: inf.squads[s].orders_n });
            lines.push((inf.squads[s].name.clone(), "Ricevuto, andiamo avanti in ricognizione. Vi diciamo cosa troviamo.".into()));
        }
    }
    recon.tick -= time.delta_secs();
    let now = b.t;
    let keep = cat.r("tactics.callfire_keep") as f32;
    if recon.tick > 0.0 {
        flush(&mut b, lines);
        return;
    }
    recon.tick = 0.5;
    let (ahead, step_m, resume) = (cat.r("tactics.recon_ahead") as f32, cat.r("tactics.recon_step") as f32, cat.r("tactics.recon_resume") as f32);
    let (sight, eye) = (cfg.ai.sight_m, cfg.combat.eye_m);
    let (icfg, pc) = (&cfg.infantry, &cfg.pathing);
    // the raiders alive: squad, man, where, how high
    let foes: Vec<((usize, usize), Vec2, f32)> = inf
        .squads
        .iter()
        .enumerate()
        .filter(|(_, q)| q.side == Side::Raider)
        .flat_map(|(s, q)| q.soldiers.iter().enumerate().filter(|(_, x)| x.alive()).map(move |(i, x)| ((s, i), x.pos, x.y)))
        .collect();
    // ---- the squads on recon
    for s in 0..n {
        let Some(mut o) = recon.on[s].clone() else { continue };
        let q = &inf.squads[s];
        let men: Vec<(Vec2, f32)> = q.soldiers.iter().filter(|x| x.alive()).map(|x| (x.pos, x.y)).collect();
        if men.is_empty() || (o.given.is_some() && q.order != o.given) || q.orders_n != o.orders_n {
            recon.on[s] = None; // gone, or another order
            continue;
        }
        let name = q.name.clone();
        // the nearest enemy one of them sees
        let mut foe: Option<(((usize, usize), Vec2, f32), f32)> = None;
        for f in &foes {
            for &(p, y) in &men {
                let d = p.distance(f.1);
                if d < sight && foe.is_none_or(|(_, fd)| d < fd) && sees(&inf.nav, Vec3::new(p.x, y + eye, p.y), Vec3::new(f.1.x, f.2 + eye, f.1.y)) {
                    foe = Some((*f, d));
                }
            }
        }
        let centre = centre_of(&men.iter().map(|m| m.0).collect::<Vec<_>>());
        if let Some((f, _)) = foe {
            o.seen_t = now;
            if !o.halt {
                o.halt = true;
                let near = foes.iter().filter(|g| g.1.distance(f.1) < 25.0).count();
                let what = if near > 1 { format!("{near} nemici") } else { "un nemico".to_owned() };
                lines.push((name, format!("Contatto! {what} a ore {}, {} m dal carro. Ci fermiamo al coperto.", clock_to(t.pos, t.heading, f.1), to5(f.1.distance(t.pos)))));
                sfx.0.push(crate::presentation::sound::SfxKind::Radio); // js recon.js:36
                recon.marks.retain(|k| k.foe != f.0);
                recon.marks.push(Mark { foe: f.0, t: now, fire: false, by: s });
                inf.order(&map, s, OrderKind::Cover, centre, Some(f.1), icfg, pc);
                o.given = inf.squads[s].order;
            }
            recon.on[s] = Some(o);
            continue;
        }
        if o.halt {
            if now - o.seen_t < resume {
                recon.on[s] = Some(o);
                continue;
            }
            o.halt = false;
            o.ahead = None;
            lines.push((name, "Zona libera, proseguiamo.".into()));
        }
        let p = ahead_of(t.pos, t.heading, ahead);
        if o.ahead.is_none_or(|a| a.distance(p) >= step_m) {
            o.ahead = Some(p);
            let threat = ahead_of(p, t.heading, ahead);
            inf.order(&map, s, OrderKind::Cover, p, Some(threat), icfg, pc);
            o.given = inf.squads[s].order;
        }
        recon.on[s] = Some(o);
    }
    // ---- the calls for fire
    let cd = cat.r("tactics.callfire_cd") as f32;
    for s in 0..n {
        let q = &inf.squads[s];
        if q.side != Side::Player || q.ward || now - recon.call_t[s] < cd || !inf.in_radio(s, t.pos, icfg) {
            continue;
        }
        let men: Vec<Vec2> = q.soldiers.iter().filter(|x| x.alive()).map(|x| x.pos).collect();
        let pinned = q.soldiers.iter().filter(|x| x.alive() && cfg.ai.sup.level(x.sup) == SupLevel::Pinned).count();
        if !pinned_down(pinned, men.len()) {
            continue;
        }
        // who pins them: the raider at the start of a tracer that ends among them, the nearest
        let centre = centre_of(&men);
        let mut best: Option<(((usize, usize), Vec2, f32), f32)> = None;
        for tr in b.tracers.iter().filter(|tr| tr.side == Side::Raider) {
            let to = tr.to.xz();
            if !men.iter().any(|p| p.distance(to) < 3.0) {
                continue;
            }
            let from = tr.from.xz();
            if let Some(f) = foes.iter().filter(|f| f.1.distance(from) < 3.0).min_by(|a, c| a.1.distance(from).total_cmp(&c.1.distance(from))) {
                let d = f.1.distance(centre);
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((*f, d));
                }
            }
        }
        let Some((f, _)) = best else { continue };
        recon.call_t[s] = now;
        recon.marks.retain(|k| k.foe != f.0);
        recon.marks.push(Mark { foe: f.0, t: now, fire: true, by: s });
        lines.push((inf.squads[s].name.clone(), format!("Siamo inchiodati! Chiediamo fuoco su un nemico, ore {}, {} m.", clock_to(t.pos, t.heading, f.1), to5(f.1.distance(t.pos)))));
    }
    // a called enemy down: the fire asked for, answered
    let mut answered = Vec::new();
    recon.marks.retain(|k| {
        let alive = inf.squads.get(k.foe.0).and_then(|q| q.soldiers.get(k.foe.1)).is_some_and(|x| x.alive());
        if !alive && k.fire && now - k.t <= keep {
            answered.push(k.by);
        }
        alive && now - k.t <= keep
    });
    for s in answered {
        lines.push((inf.squads.get(s).map_or_else(|| format!("Squadra {}", inf.number(s)), |q| q.name.clone()), "Colpito! Grazie, carro.".into()));
    }
    // for the fight (systems::combat): a squad on recon, not halted, moves quietly (js onRecon, squads.js stealthy);
    // the raiders called for fire are weighed nearer by our men (callfire_k)
    b.quiet_squads = (0..n).map(|s| recon.on[s].as_ref().is_some_and(|o| !o.halt)).collect();
    b.called = recon.marks.iter().filter(|k| k.fire).map(|k| k.foe).collect();
    flush(&mut b, lines);
}

/// The middle of some men.
fn centre_of(men: &[Vec2]) -> Vec2 {
    men.iter().sum::<Vec2>() / men.len().max(1) as f32
}

/// The radio lines, said and printed.
fn flush(b: &mut Battle, lines: Vec<(String, String)>) {
    for (w, l) in lines {
        println!("rustline campagna: ricognizione, {w}: {l}");
        b.say(&w, &l);
    }
}

/// On the minimap: a red ring, pulsing, on each enemy a squad called fire on (js/systems/recon.js `callFireMinimap`).
pub fn draw(recon: Res<Recon>, inf: Option<Res<Infantry>>, battle: Option<Res<Battle>>, marks: Option<ResMut<crate::presentation::minimap::MiniMarks>>) {
    let (Some(inf), Some(b), Some(mut marks)) = (inf, battle, marks) else { return };
    for k in recon.marks.iter().filter(|k| k.fire) {
        let Some(x) = inf.squads.get(k.foe.0).and_then(|q| q.soldiers.get(k.foe.1)).filter(|x| x.alive()) else { continue };
        marks.next.push(crate::presentation::minimap::MiniMark::Ring { at: x.pos, r: 5.0 + (b.t * 8.0).sin() * 1.5, col: Color::srgb(1.0, 0.42, 0.29) });
    }
}

/// The automatic run (`--campaign`): squad 1 walks to the overlook nearest the tank, one man staying by the tank for the
/// radio (the survey on the console), then
/// goes on recon ahead of the tank; a screenshot, `porting-campagna-d4-ricognizione.png`; then the road's mines within
/// 70 m of the tank are marked (the test only) and shot with the camera pulled back, `porting-campagna-d4-mine.png`;
/// then the nearest is made a bomb, set 10 m from the tank, and one of ours put on it (the test only): its crater,
/// `porting-campagna-mina-cratere.png`.
#[allow(clippy::too_many_arguments)]
pub fn auto_recon(
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    mut intel: ResMut<super::intel::Intel>,
    tac: Option<Res<crate::world::tacmap::TacMap>>,
    (map, inf): (Option<Res<VoxelMap>>, Option<ResMut<Infantry>>),
    mut recon: ResMut<Recon>,
    tanks: Query<&Tank>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    mut st: Local<(u8, f32, usize)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    let (Some(tac), Some(map), Some(mut inf), Ok(t)) = (tac, map, inf, tanks.single()) else { return };
    // the look at a squad going into a house (sector.rs auto_garrison) wants the squad to itself
    if run.screen != ScreenMode::Shut || !play.ready || std::env::var_os("RUSTLINE_AUTO_GARRISON").is_some() || std::env::var_os("RUSTLINE_AUTO_SCENERY").is_some() || std::env::var_os("RUSTLINE_AUTO_TABLE").is_some() || std::env::var_os("RUSTLINE_AUTO_KEYS").is_some() || std::env::var_os("RUSTLINE_AUTO_MARKS").is_some() || std::env::var_os("RUSTLINE_AUTO_SECTOR").is_some() || std::env::var_os("RUSTLINE_AUTO_SPECIALS").is_some() || std::env::var_os("RUSTLINE_AUTO_VEHICLES").is_some() {
        return;
    }
    let now = real.elapsed_secs();
    let Some(s) = inf.squads.iter().position(|q| q.side == Side::Player && !q.ward && q.soldiers.iter().any(|x| x.alive())) else { return };
    match st.0 {
        0 if now > 9.0 => {
            (st.0, recon.auto_done) = (9, true);
            let Some((oi, o)) = tac.overlooks.iter().enumerate().min_by(|a, b| Vec2::new(a.1.x, a.1.z).distance(t.pos).total_cmp(&Vec2::new(b.1.x, b.1.z).distance(t.pos))) else { return };
            let top = Vec2::new(o.x, o.z);
            println!("rustline campagna: prova, la squadra {} sale sull'altura a {:.0} m dal carro", s + 1, top.distance(t.pos));
            inf.order(&map, s, OrderKind::Move, top, None, &cfg.infantry, &cfg.pathing);
            // one man stays by the tank: the squad keeps the radio (`radio_range_m`), as the survey needs
            let Infantry { squads, nav, .. } = &mut *inf;
            if let Some(x) = squads[s].soldiers.iter_mut().rev().find(|x| x.alive()) {
                x.go_to(nav, &cfg.pathing, t.pos + Vec2::new(4.0, 0.0));
            }
            *st = (1, now, oi);
            recon.auto_done = false;
        }
        1 if intel.used.get(st.2).copied().unwrap_or(false) || now - st.1 > 25.0 => {
            let top = tac.overlooks.get(st.2).map_or(Vec2::ZERO, |o| Vec2::new(o.x, o.z));
            let near = inf.squads[s].soldiers.iter().filter(|x| x.alive()).map(|x| x.pos.distance(top)).fold(f32::INFINITY, f32::min);
            let y = inf.squads[s].soldiers.iter().filter(|x| x.alive()).map(|x| x.y).fold(f32::NEG_INFINITY, f32::max);
            println!(
                "rustline campagna: prova, altura {} (il piu' vicino a {near:.1} m dalla cima, quota {y:.1} su {:.1}, {:.0} s di gioco)",
                if intel.used.get(st.2).copied().unwrap_or(false) { "esplorata" } else { "non raggiunta" },
                ground_y(&map, top),
                now - st.1
            );
            recon.start(s);
            (st.0, st.1) = (2, now);
        }
        2 if now - st.1 > 9.0 => {
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("porting-campagna-d4-ricognizione.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline campagna: screenshot {}", path.display());
            println!("rustline campagna: prova, in ricognizione: {:?}", recon.on.get(s).cloned().flatten().map(|o| (o.halt, o.ahead)));
            (st.0, st.1) = (3, now);
        }
        3 if now - st.1 > 1.0 => {
            // the road's mines near the tank marked, as a scout would (the test only): their crosses on the ground
            println!("rustline campagna: prova, {} strettoie, mine sulle strade a {:?} m dal carro", tac.chokes.len(), intel.mines.iter().map(|m| m.at.distance(t.pos).round()).collect::<Vec<_>>());
            let mut k = 0;
            for mn in intel.mines.iter_mut().filter(|mn| !mn.dead && mn.at.distance(t.pos) < 70.0) {
                mn.seen = true;
                k += 1;
            }
            println!("rustline campagna: prova, {k} mine segnate entro 70 m");
            // the camera pulled back (as the wheel would) to take them in with the tank
            for mut c in &mut cams {
                c.dist = cfg.camera.dist_max_m.min(130.0);
            }
            (st.0, st.1) = (4, now);
        }
        4 if now - st.1 > 1.5 => {
            let path = dir.join("porting-campagna-d4-mine.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline campagna: screenshot {}", path.display());
            (st.0, st.1) = (5, now);
        }
        5 if now - st.1 > 1.0 => {
            // the nearest live mine made a bomb, set 10 m from the tank where the camera looks, and one of ours put on
            // it (the test only): it goes off and digs its crater as a round does (intel::field_step,
            // gunnery::blast_crater)
            let near = intel.mines.iter_mut().filter(|mn| !mn.dead).min_by(|a, b| a.at.distance(t.pos).total_cmp(&b.at.distance(t.pos)));
            if let Some(mn) = near {
                mn.anti_tank = false;
                mn.at = t.pos + Vec2::new(10.0, 6.0);
                let at = mn.at;
                for mut c in &mut cams {
                    c.dist = 45.0;
                }
                let y = ground_y(&map, at);
                if let Some(x) = inf.squads[s].soldiers.iter_mut().find(|x| x.alive()) {
                    (x.pos, x.prev, x.y, x.dest) = (at, at, y, None);
                    x.path.clear();
                }
                println!("rustline campagna: prova, un nostro sulla mina a {:.0} m dal carro", at.distance(t.pos));
            }
            (st.0, st.1) = (6, now);
        }
        6 if now - st.1 > 2.0 => {
            let path = dir.join("porting-campagna-mina-cratere.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline campagna: screenshot {}", path.display());
            println!("rustline campagna: prova, mine saltate: {}", intel.mines.iter().filter(|mn| mn.dead).count());
            st.0 = 9;
            recon.auto_done = true;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_point_ahead_is_on_the_tanks_nose() {
        let p = ahead_of(Vec2::new(10.0, 10.0), 0.0, 30.0);
        assert!((p - Vec2::new(10.0, 40.0)).length() < 1e-4);
        let q = ahead_of(Vec2::ZERO, std::f32::consts::FRAC_PI_2, 30.0);
        assert!((q - Vec2::new(30.0, 0.0)).length() < 1e-3);
    }

    #[test]
    fn half_the_squad_pinned_asks_for_fire() {
        assert!(pinned_down(2, 4));
        assert!(pinned_down(2, 3));
        assert!(!pinned_down(1, 3));
        assert!(pinned_down(1, 1));
        assert!(!pinned_down(0, 0));
        assert_eq!(to5(23.0), 25);
    }
}
