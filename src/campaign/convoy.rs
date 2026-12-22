//! The Horde's convoys on their stage (design/ia-generale.md §3.1, step G6c): an armoured truck of the Horde's, its
//! men aboard, and `ops_convoy_bikes` bikes of escort, which set off from the exit's end of the main road
//! `ops_convoy_start_s` after the stage begins and drive it to the other end ([`route`]).
//!
//! How it ends ([`judge`]): the truck **taken**, once one of ours is within `ops_convoy_take_m` of it with nobody of
//! the Horde's alive within `ops_convoy_guard_m` but the truck itself (its escort taken by surprise if the first
//! blow to the convoy came while the truck knew nothing of us, [`surprise`]); **destroyed**; or **gone**, within `ops_convoy_gone_m` of the far end of its way. Taken or destroyed, the
//! operation is stopped ([`convoy_end`]); taken, a convoy of prisoners frees them: `ops_convoy_recruits` recruits, or
//! a specialist when its escort was taken by surprise ([`prisoners`]), and their faction's standing
//! ([`hooks::prisoners_freed`]). Gone, the operation goes on.
//!
//! A convoy of supplies is the same truck and escort; taken, its cargo is the merchants' ([`supply_taken`]): their
//! friends give it back for the ransom, the others keep its scrap and a crate of rounds and lose standing with them.
//! Destroyed, the cargo burns with it.
//!
//! One of ours seeing the truck makes the convoy known ([`step`]).

use bevy::prelude::*;

use super::{CampaignRun, ScreenMode, catalog::Catalog, factobj::hooks, ops::{self, OpKind}, region::Camp, sector::SectorPlay, squads::SquadLink};
use crate::{
    config::GameConfig,
    horde::Fleet,
    presentation::interface::SeenVehs,
    systems::{
        combat::Battle,
        infantry::{Infantry, Side},
        tank::Tank,
    },
    world::VoxelMap,
};

/// The name the convoy's truck carries over it, and what the stage finds it by.
pub const TRUCK_TITLE: &str = "CONVOGLIO";
/// The colour of our own good news on the region (as [`ops`]'s).
const GOOD_COL: &str = "#9fe3a0";
/// The colour of the Horde's news there.
const NEWS_COL: &str = "#ff7a6a";

/// How a convoy's truck ends on its stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Stopped and taken whole; its escort taken by surprise or not ([`surprise`]).
    Taken {
        /// Its escort was taken by surprise: the first blow came while the truck knew nothing of us.
        surprised: bool,
    },
    /// Destroyed.
    Destroyed,
    /// At the far end of its way: gone.
    Escaped,
}

/// The truck as the stage sees it at a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// It is not destroyed.
    pub alive: bool,
    /// Where it is, metres.
    pub at: Vec2,
    /// Its escort was taken by surprise ([`surprise`]).
    pub surprised: bool,
    /// The Horde's men and vehicles alive within `ops_convoy_guard_m` of it, itself apart.
    pub guards: usize,
    /// The nearest of ours, the tank or a man, metres away.
    pub ours_d: f32,
}

/// The convoy's way: the main road's points `road` from the end nearer the exit `exit` to the other end, a point
/// every `step_m` metres at most, both ends among them. Empty with no road.
pub fn route(road: &[Vec2], exit: Vec2, step_m: f32) -> Vec<Vec2> {
    let (Some(&a), Some(&b)) = (road.first(), road.last()) else { return Vec::new() };
    let pts: Vec<Vec2> = if b.distance(exit) < a.distance(exit) { road.iter().rev().copied().collect() } else { road.to_vec() };
    let mut way = vec![pts[0]];
    let mut run = 0.0;
    for w in pts.windows(2) {
        run += w[0].distance(w[1]);
        if run >= step_m - 1e-3 {
            way.push(w[1]);
            run = 0.0;
        }
    }
    if way.last() != pts.last() {
        way.push(pts[pts.len() - 1]);
    }
    way
}

/// How the truck `t` ends, `end` the far end of its way: destroyed; gone within `gone_m` of the end; taken with one of
/// ours within `take_m` and none of the Horde's by it; `None` while it is none of these.
pub fn judge(t: &Look, end: Vec2, take_m: f32, gone_m: f32) -> Option<End> {
    if !t.alive {
        return Some(End::Destroyed);
    }
    if t.at.distance(end) <= gone_m {
        return Some(End::Escaped);
    }
    (t.ours_d <= take_m && t.guards == 0).then_some(End::Taken { surprised: t.surprised })
}

/// Whether the convoy's escort was taken by surprise: the first blow to it (to the truck or one of its bikes) came
/// while the truck knew nothing of us, `calm` at the step before. `seen` is what was settled already, which holds;
/// `None` while no blow has come.
pub fn surprise(seen: Option<bool>, calm: bool, hurt: bool) -> Option<bool> {
    seen.or(hurt.then_some(calm))
}

/// The convoy on sector `n` ended `end`: taken or destroyed, the operation is stopped ([`ops::stop`]: off the list,
/// the pressure a point down); taken, a convoy of prisoners frees them, and their faction's standing rises
/// ([`hooks::prisoners_freed`], the radio's lines in `lines`). Gone, nothing changes. Returns the kind stopped.
pub fn convoy_end(cat: &Catalog, c: &mut Camp, n: usize, end: End, lines: &mut Vec<(String, String)>) -> Option<OpKind> {
    if end == End::Escaped {
        return None;
    }
    let kind = ops::convoy_here(c, n)?;
    ops::stop(c, n)?;
    if kind == OpKind::Prisoners && matches!(end, End::Taken { .. }) {
        let people = hooks::convoy_people(c, n);
        hooks::prisoners_freed(cat, c, &people, lines);
    }
    Some(kind)
}

/// The kinds of the prisoners a convoy frees: `ops_convoy_recruits` recruits, or the one `specialist` when its escort
/// was taken by surprise.
pub fn prisoners(cat: &Catalog, surprised: bool, specialist: &str) -> Vec<String> {
    if surprised {
        return vec![specialist.to_owned()];
    }
    vec!["recruit".to_owned(); cat.r("campaign.ops_convoy_recruits").round().max(0.0) as usize]
}

/// The merchants, whose cargo a convoy of supplies carries (design/fazioni.md §4.1).
const MERCHANTS: &str = "mercanti";

/// What the cargo of a convoy of supplies taken brings ([`supply_taken`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cargo {
    /// Scrap: the merchants' ransom, or what the cargo kept is worth.
    pub scrap: i64,
    /// A crate of rounds by the truck, for the tank: the cargo kept.
    pub rounds: bool,
    /// The cargo went back to the merchants.
    pub back: bool,
}

/// The cargo of a convoy of supplies taken: it is the merchants' (design/fazioni.md §4.1 «Il carico rubato»). Their
/// friends give it back, for the ransom and their standing ([`hooks::cargo`] given back); the others keep it, its
/// scrap and a crate of rounds, and the merchants think the worse of them. The radio's lines of the standing in
/// `lines`.
pub fn supply_taken(cat: &Catalog, c: &mut Camp, lines: &mut Vec<(String, String)>) -> Cargo {
    let back = super::factions::rep_label(cat, c, MERCHANTS) == "amici";
    let (scrap, rep) = hooks::cargo(cat, back);
    super::factions::add_rep(cat, c, MERCHANTS, rep, true, lines);
    Cargo { scrap, rounds: !back, back }
}

/// A convoy on the stage being played.
#[derive(Clone, Debug, Default)]
pub struct Convoy {
    /// Which convoy.
    pub kind: Option<OpKind>,
    /// Its way along the main road ([`route`]).
    pub way: Vec<Vec2>,
    /// When it sets off, fight seconds.
    pub start_t: f32,
    /// It has been asked for.
    pub set_off: bool,
    /// It has ended, and how.
    pub end: Option<End>,
    /// The specialist among its prisoners, by the sector's dice.
    pub specialist: String,
    /// The truck knew nothing of us at the last step, and whether its escort was taken by surprise ([`surprise`]).
    pub calm: bool,
    /// See `calm`.
    pub surprised: Option<bool>,
}

/// The convoy on sector `n` of campaign `c`, if one is under way there and the stage has a road for it: its way
/// along `road` from `exit`'s end, setting off `ops_convoy_start_s` into the fight; `specialist` the one freed by a
/// surprise.
pub fn plan(cat: &Catalog, c: &Camp, n: usize, road: &[Vec2], exit: Vec2, specialist: &str) -> Option<Convoy> {
    let kind = ops::convoy_here(c, n)?;
    let way = route(road, exit, cat.r("campaign.ops_convoy_step_m").max(1.0) as f32);
    (way.len() >= 2).then(|| Convoy { kind: Some(kind), way, start_t: cat.r("campaign.ops_convoy_start_s").max(0.0) as f32, set_off: false, end: None, specialist: specialist.to_owned(), calm: true, surprised: None })
}

/// What the Comando says of a known convoy as the stage begins.
pub fn briefing(kind: OpKind, start_s: f32) -> String {
    let what = if kind == OpKind::Prisoners { "fermalo senza distruggere il camion: i prigionieri si uniranno a noi" } else { "fermalo: il suo carico è nostro" };
    format!("Un {} dell'Orda partirà fra {start_s:.0} s dall'uscita, lungo la strada verso di noi: {what}.", kind.name())
}

/// On the stage of a convoy ([`SectorPlay::convoy`]): at its time the truck and its bikes set off along its way; seen
/// by one of ours, an unknown convoy is known; then the truck is watched until it ends ([`judge`]): taken, its
/// prisoners join us as a squad (two recruits, or a specialist taken by surprise), destroyed, nobody is freed, gone,
/// it leaves the map; taken or destroyed, the operation is stopped ([`convoy_end`]). The radio and the region's news
/// say each.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn step(
    cfg: Res<GameConfig>,
    mut run: ResMut<CampaignRun>,
    play: Option<ResMut<SectorPlay>>,
    battle: Option<ResMut<Battle>>,
    (fleet, inf, map, seen): (Option<ResMut<Fleet>>, Option<ResMut<Infantry>>, Option<Res<VoxelMap>>, Option<Res<SeenVehs>>),
    mut link: ResMut<SquadLink>,
    (mut scrap, mut intel): (ResMut<super::economy::Scrap>, Option<ResMut<super::intel::Intel>>),
    tanks: Query<&Tank>,
) {
    let (Some(mut play), Some(mut b), Some(mut fleet), Some(mut inf), Some(map)) = (play, battle, fleet, inf, map) else { return };
    if run.screen != ScreenMode::Shut {
        return;
    }
    let Some(mut cv) = play.convoy.take() else { return };
    let cat = run.cat.clone();
    let node = run.save.camp.cur;
    let kind = cv.kind.unwrap_or(OpKind::Prisoners);
    if cv.end.is_none() && !cv.set_off && b.t >= cv.start_t {
        cv.set_off = true;
        let tier = super::sector::sector_tier(run.camp().nodes[node].col);
        let at = cv.way[0];
        fleet.ask(crate::horde::Spawn { kind: "truck".into(), at, spread: 4.0, tier, band: None, wps: cv.way.clone(), alert: None, hp_k: 1.0, title: Some(TRUCK_TITLE.into()) });
        for _ in 0..cat.r("campaign.ops_convoy_bikes").round().max(0.0) as usize {
            fleet.ask(crate::horde::Spawn { kind: "bike".into(), at, spread: 10.0, tier, band: None, wps: cv.way.clone(), alert: None, hp_k: 1.0, title: None });
        }
        println!("rustline campagna: il {} dell'Orda parte da {at:.0}, {} punti di passaggio", kind.name(), cv.way.len());
        if ops::convoy_here(&run.save.camp, node).is_some_and(|_| run.save.camp.ops.iter().any(|o| o.node == node && o.known)) {
            b.say("Radio", &format!("Il {} dell'Orda è partito dall'uscita.", kind.name()));
        }
    }
    if cv.end.is_some() || !cv.set_off || fleet.asked.iter().any(|s| s.title.as_deref() == Some(TRUCK_TITLE)) {
        play.convoy = Some(cv);
        return;
    }
    let Some(truck) = fleet.vehs.iter().find(|v| v.title.as_deref() == Some(TRUCK_TITLE)).cloned() else {
        // it found no place to stand: no convoy on this stage
        cv.end = Some(End::Escaped);
        play.convoy = Some(cv);
        return;
    };
    // seen by one of ours: the convoy is known
    if truck.hit.alive()
        && seen.as_deref().is_some_and(|s| s.shows(truck.d.id))
        && let Some(o) = run.save.camp.ops.iter_mut().find(|o| o.node == node && !o.up && !o.known && o.kind == kind)
    {
        o.known = true;
        b.say("Radio", &format!("Quel camion è un {} dell'Orda: {}.", kind.name(), if kind == OpKind::Prisoners { "fermalo senza distruggerlo, dentro ci sono prigionieri" } else { "fermalo e il carico è nostro" }));
        run.save.camp.say_news(format!("Scoperta un'operazione dell'Orda: {}.", kind.name()), NEWS_COL);
    }
    let (guard_m, take_m, gone_m) = (cat.r("campaign.ops_convoy_guard_m") as f32, cat.r("campaign.ops_convoy_take_m") as f32, cat.r("campaign.ops_convoy_gone_m") as f32);
    let at = truck.d.pos;
    let men = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive() && m.on_field() && m.pos.distance(at) <= guard_m).count();
    let vehs = fleet.vehs.iter().filter(|v| v.d.id != truck.d.id && v.hit.alive() && v.d.pos.distance(at) <= guard_m).count();
    let ours = inf.ours().into_iter().filter_map(|s| inf.squads.get(s)).filter(|q| !q.ward).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive() && m.on_field()).map(|m| m.pos.distance(at));
    let ours_d = tanks.iter().map(|t| t.pos.distance(at)).chain(ours).fold(f32::INFINITY, f32::min);
    // the first blow to the convoy settles whether its escort was taken by surprise: the truck still unaware of us
    let calm = truck.alert.is_none() && truck.foe.is_none() && truck.notice < 100.0 && !truck.unloaded;
    let bike_down = fleet.vehs.iter().any(|v| v.title.is_none() && v.wps == cv.way && !v.hit.alive());
    cv.surprised = surprise(cv.surprised, cv.calm, truck.hit.hp < truck.hit.max_hp || bike_down);
    cv.calm = calm;
    let look = Look { alive: truck.hit.alive(), at, surprised: cv.surprised.unwrap_or(calm), guards: men + vehs, ours_d };
    let Some(end) = judge(&look, *cv.way.last().unwrap_or(&at), take_m, gone_m) else {
        play.convoy = Some(cv);
        return;
    };
    cv.end = Some(end);
    let mut lines = Vec::new();
    let stopped = convoy_end(&cat, &mut run.save.camp, node, end, &mut lines);
    println!("rustline campagna: il {} dell'Orda: {end:?}, pressione {}", kind.name(), run.save.camp.pressure);
    match end {
        End::Taken { surprised } => {
            fleet.vehs.retain(|v| v.d.id != truck.d.id);
            b.say("Radio", &format!("Il camion del convoglio è nostro{}: l'autista scappa a piedi.", if surprised { ", preso di sorpresa" } else { "" }));
            if kind == OpKind::Prisoners {
                free(&cfg, &cat, &mut inf, &map, &mut b, &mut link, at, &prisoners(&cat, surprised, &cv.specialist));
            } else {
                // the supplies: the merchants' cargo, given back to their friends or kept
                let cargo = supply_taken(&cat, &mut run.save.camp, &mut lines);
                scrap.0 += cargo.scrap as i32;
                let rounds = if cargo.rounds { super::economy::depot_loot(&cat).1 } else { 0 };
                if let Some(i) = intel.as_mut().filter(|_| rounds > 0) {
                    i.wrecks.push(super::intel::Wreck { at: at + Vec2::new(-3.0, -3.0), stripped: true, loot: None, rounds, scrap: 0 });
                }
                b.say("Radio", &if cargo.back {
                    format!("Il carico era dei Mercanti: glielo rendiamo, ci pagano {} rottami di riscatto.", cargo.scrap)
                } else if rounds > 0 {
                    format!("Il carico è nostro: +{} rottami e una cassa di colpi. Passaci col carro. I Mercanti non gradiranno.", cargo.scrap)
                } else {
                    format!("Il carico è nostro: +{} rottami. I Mercanti non gradiranno.", cargo.scrap)
                });
                println!("rustline campagna: carico del convoglio di rifornimenti {}, {} rottami", if cargo.back { "reso ai Mercanti" } else { "tenuto" }, cargo.scrap);
            }
        }
        End::Destroyed if kind == OpKind::Prisoners => b.say("Radio", "Il camion del convoglio è distrutto: i prigionieri non ce l'hanno fatta. Il convoglio però è fermato."),
        End::Destroyed => b.say("Radio", "Il camion del convoglio è distrutto con il suo carico: il convoglio è fermato, i cacciatori non avranno i suoi razzi."),
        End::Escaped => {
            fleet.vehs.retain(|v| v.d.id != truck.d.id);
            b.say("Radio", &format!("Il {} dell'Orda ha lasciato la mappa: è passato.", kind.name()));
        }
    }
    for (who, line) in lines {
        b.say(&who, &line);
    }
    if stopped.is_some() {
        run.save.camp.say_news(format!("Fermato un {} dell'Orda.", kind.name()), GOOD_COL);
    }
    play.convoy = Some(cv);
}

/// The prisoners of the convoy freed at `at`, of kinds `kinds`, join us as a squad; with no room for another squad
/// they go their way.
#[allow(clippy::too_many_arguments)]
fn free(cfg: &GameConfig, cat: &Catalog, inf: &mut Infantry, map: &VoxelMap, b: &mut Battle, link: &mut SquadLink, at: Vec2, kinds: &[String]) {
    if kinds.is_empty() {
        return;
    }
    if inf.ours().len() > super::barracks::max_squads(cat, false) {
        b.say("Radio", "Non abbiamo posto per altre squadre: i prigionieri liberati vanno per la loro strada.");
        return;
    }
    match inf.spawn_band(map, &cfg.infantry, &cfg.role, &cfg.pathing, at, "rifle", kinds.len(), cfg.infantry.hp, Side::Player) {
        Ok(s) => {
            let roles: Vec<&str> = cfg.role.iter().map(|r| r.id.as_str()).collect();
            let cap = super::doctrine::morale_cap(cat, "raider", 0);
            for (x, k) in inf.squads[s].soldiers.iter_mut().zip(kinds) {
                if let Some(r) = super::squads::role_for(cat, k, &roles).and_then(|id| cfg.role.iter().position(|d| d.id == id)) {
                    x.role = r;
                }
                (x.morale, x.morale_max) = (cap, cap);
            }
            link.joined.push((s, "Ex prigionieri".into(), kinds.to_vec()));
            link.deeds.push("liberati".into());
            b.say("Ex prigionieri", "Grazie, comandante! Siamo con te.");
            println!("rustline campagna: liberati dal convoglio {} prigionieri: {}", kinds.len(), kinds.join(", "));
        }
        Err(e) => eprintln!("rustline campagna: i prigionieri del convoglio non scendono, {e}"),
    }
}
