//! The stage's unlockable objectives (design/ia-generale.md §4.2, step G5b): beside the mission, a few things worth
//! going for that the player does not know of when the stage begins. Each is **hidden** (nothing shown), a **rumour**
//! (a «?» on the map in a zone `obj_zone_m` wide, not saying what it is) or **found** (its exact mark, its name and
//! its prize in the list under the minimap), and **done** once it is taken, destroyed or emptied.
//!
//! They are picked among what the stage has: the Horde's structures (the base, the prison, the depots, the radio
//! post, the camps the mission is not about) and the finds (the hidden caches, a wreck with a system in it); as many
//! as the sector's tier gives (`obj_hidden_1..3`), no two within `obj_apart_m` of each other.
//!
//! What unlocks them (§4.2): one of ours sees it; an order intercepted that names its place (a rumour, found with
//! the better radio or with an exact report); a band taken after it surrendered; the prisoners freed (the depots and
//! the caches first); the radio post destroyed or taken (every structure of the Horde's); an overlook held (a rumour
//! for each within `obj_rumour_m`); a settlement's scouts hired (one found).

use bevy::prelude::*;

use super::{
    CampaignRun, ScreenMode,
    dice::Dice,
    encounters::Encounters,
    intel::Intel,
    sector::{SectorPlay, base_fall_scrap, base_prisoners},
};
use crate::{
    presentation::minimap::{MiniMark, MiniMarks},
    systems::{
        combat::{Battle, PrisonEnd},
        command::PlaceKind,
        fog::Fog,
        tank::Tank,
    },
    world::tacmap::TacMap,
};

/// What an unlockable objective is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The Horde's base.
    Base,
    /// The Horde's cage with its prisoners.
    Prison,
    /// A depot of the Horde's.
    Depot,
    /// The general's radio post.
    Radio,
    /// A hidden cache.
    Cache,
    /// A wreck with a system for the tank in it.
    Wreck,
    /// A camp of the raiders'.
    Camp,
    /// A faction's objective (design/fazioni.md §4.1, step F2): [`super::factobj`] places it, ends it and pays it.
    Faction,
}

impl Kind {
    /// A structure of the Horde's (the radio post's fall or capture finds them all).
    pub fn horde(self) -> bool {
        !matches!(self, Self::Cache | Self::Wreck | Self::Faction)
    }

    /// The order they are picked in: what is rarest and worth most first, the camps last.
    const PICK: [Kind; 7] = [Kind::Base, Kind::Prison, Kind::Depot, Kind::Radio, Kind::Cache, Kind::Wreck, Kind::Camp];
}

/// Where an unlockable objective stands for the player (§4.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Nothing shown.
    #[default]
    Hidden,
    /// A «?» in a zone on the map.
    Rumour,
    /// Its exact mark, its name and its prize.
    Found,
    /// Taken, destroyed or emptied: off the map, counted in the list.
    Done,
}

/// One unlockable objective.
#[derive(Clone, Debug, PartialEq)]
pub struct Hid {
    /// What it is.
    pub kind: Kind,
    /// Where it is, metres.
    pub at: Vec2,
    /// Its name in the list.
    pub name: String,
    /// What it gives, in the list.
    pub prize: String,
    /// Where it stands for the player.
    pub state: State,
    /// The middle of its rumour's zone: off the spot, so the «?» does not point at it.
    pub zone: Vec2,
    /// Its index in what it comes from: the sector's camp, the general's place, the cache, the wreck.
    pub link: usize,
    /// The stage's mission is about it already (its camp, its cage; the director, 2026-12-21): it is picked last, only
    /// if the stage has nothing else for the count, it is known from the start, it has no mark of its own on the map
    /// and it is done when the mission is.
    pub mission: bool,
}

impl Hid {
    /// An objective of `kind` at `at`, hidden, its zone on the spot until [`HiddenObjs::pick`] moves it.
    pub fn new(kind: Kind, at: Vec2, name: &str, prize: &str, link: usize) -> Self {
        Self { kind, at, name: name.into(), prize: prize.into(), state: State::Hidden, zone: at, link, mission: false }
    }

    /// The same, of the stage's mission (see [`Hid::mission`]).
    pub fn of_mission(mut self) -> Self {
        self.mission = true;
        self
    }
}

/// The stage's unlockable objectives, and what the unlocking has already taken account of.
#[derive(Resource, Clone, Debug, Default)]
pub struct HiddenObjs {
    /// The objectives.
    pub list: Vec<Hid>,
    /// They are picked.
    pub ready: bool,
    /// The fight's second of the last intercept heard.
    heard_t: f32,
    /// The bands taken, the overlooks used and the settlements' reveals counted so far.
    taken: usize,
    /// See `taken`.
    used: Vec<bool>,
    /// The radio post's fall and the prisoners' freeing are dealt with.
    radio: bool,
    /// See `radio`.
    freed: bool,
    /// The evidence's look (`RUSTLINE_OBJ_SHOW=1`): the states set at the start stay as they are.
    held: bool,
}

impl HiddenObjs {
    /// `n` of the candidates `cands`, in the kinds' order ([`Kind::PICK`]; among a kind, as they come; the mission's
    /// own after all the others, and found from the start), none within `apart_m` of one picked already; each rumour's zone `zone_m` wide, its middle off the spot by `dice`.
    pub fn pick(cands: Vec<Hid>, n: usize, apart_m: f32, zone_m: f32, dice: &mut Dice) -> Self {
        let mut list: Vec<Hid> = Vec::new();
        // the mission's own (its camp, its cage) only after all the others, if the stage has nothing else
        for mission in [false, true] {
            for kind in Kind::PICK {
                for c in cands.iter().filter(|c| c.kind == kind && c.mission == mission) {
                    if list.len() < n && list.iter().all(|x| x.at.distance(c.at) >= apart_m) {
                        list.push(c.clone());
                    }
                }
            }
        }
        for h in &mut list {
            let (a, r) = (dice.next() as f32 * std::f32::consts::TAU, dice.next() as f32 * zone_m * 0.3);
            h.zone = h.at + Vec2::from_angle(a) * r;
            // the mission's own is on the map already: known from the start
            if h.mission {
                h.state = State::Found;
            }
        }
        Self { list, ready: true, ..Default::default() }
    }

    /// Objective `i` is heard of: hidden, it is a rumour. `true` if that changed it.
    pub fn rumour(&mut self, i: usize) -> bool {
        match self.list.get_mut(i) {
            Some(h) if h.state == State::Hidden => {
                h.state = State::Rumour;
                true
            }
            _ => false,
        }
    }

    /// Objective `i` is found: hidden or a rumour, it has its mark, name and prize. `true` if that changed it.
    pub fn find(&mut self, i: usize) -> bool {
        match self.list.get_mut(i) {
            Some(h) if matches!(h.state, State::Hidden | State::Rumour) => {
                h.state = State::Found;
                true
            }
            _ => false,
        }
    }

    /// Every objective `seen` by our side now is found. Returns those newly found.
    pub fn see(&mut self, seen: impl Fn(Vec2) -> bool) -> Vec<usize> {
        let hits: Vec<usize> = (0..self.list.len()).filter(|&i| seen(self.list[i].at)).collect();
        hits.into_iter().filter(|&i| self.find(i)).collect()
    }

    /// A report heard that names a place `at`, `err_m` wide (0: exact): the objective nearest it within the wider of
    /// `err_m` and `hear_m` is a rumour, or found when the report is exact or the radio is the better one (`exact`).
    /// Returns it and whether it is found.
    pub fn heard(&mut self, at: Vec2, err_m: f32, hear_m: f32, exact: bool) -> Option<(usize, bool)> {
        let reach = err_m.max(hear_m);
        let i = (0..self.list.len())
            .filter(|&i| matches!(self.list[i].state, State::Hidden | State::Rumour) && self.list[i].at.distance(at) <= reach)
            .min_by(|&a, &b| self.list[a].at.distance(at).total_cmp(&self.list[b].at.distance(at)))?;
        if err_m <= 0.0 || exact { self.find(i).then_some((i, true)) } else { self.rumour(i).then_some((i, false)) }
    }

    /// Somebody tells of one objective (a band taken, a prisoner freed, a settlement's scouts): the nearest `from`
    /// not found yet among the kinds `first`, else among those `any` allows. Returns it.
    pub fn tell(&mut self, from: Vec2, first: &[Kind], any: impl Fn(Kind) -> bool) -> Option<usize> {
        let open = |h: &Hid| matches!(h.state, State::Hidden | State::Rumour);
        let nearest = |ok: &dyn Fn(Kind) -> bool| {
            (0..self.list.len()).filter(|&i| open(&self.list[i]) && ok(self.list[i].kind)).min_by(|&a, &b| self.list[a].at.distance(from).total_cmp(&self.list[b].at.distance(from)))
        };
        let i = nearest(&|k| first.contains(&k)).or_else(|| nearest(&any))?;
        self.find(i);
        Some(i)
    }

    /// Every structure of the Horde's is found (its radio post destroyed or taken). Returns those newly found.
    pub fn find_horde(&mut self) -> Vec<usize> {
        let all: Vec<usize> = (0..self.list.len()).filter(|&i| self.list[i].kind.horde()).collect();
        all.into_iter().filter(|&i| self.find(i)).collect()
    }

    /// From a height at `at`: every hidden objective within `r` metres is a rumour. Returns how many.
    pub fn rumours_within(&mut self, at: Vec2, r: f32) -> usize {
        let near: Vec<usize> = (0..self.list.len()).filter(|&i| self.list[i].at.distance(at) <= r).collect();
        near.into_iter().filter(|&i| self.rumour(i)).count()
    }

    /// The objectives with a mark of their own on the map: the rumours and those found, but not the mission's own,
    /// whose place the mission marks already.
    pub fn marked(&self) -> impl Iterator<Item = &Hid> {
        self.list.iter().filter(|h| matches!(h.state, State::Rumour | State::Found) && !h.mission)
    }

    /// The stage's mission is done: so are the objectives that are its own.
    pub fn mission_done(&mut self) {
        for h in self.list.iter_mut().filter(|h| h.mission) {
            h.state = State::Done;
        }
    }

    /// Objective `i` is done: off the map, counted in the list.
    pub fn done(&mut self, i: usize) {
        if let Some(h) = self.list.get_mut(i) {
            h.state = State::Done;
        }
    }

    /// The list under the minimap, seen from `tank`: how many are found or done of how many, then a line for each
    /// one found (name, prize, distance) and for each rumour (a «?» and the distance of its zone). Nothing with no
    /// objective.
    pub fn lines(&self, tank: Vec2) -> Vec<String> {
        if self.list.is_empty() {
            return Vec::new();
        }
        let known = self.list.iter().filter(|h| matches!(h.state, State::Found | State::Done)).count();
        let done = self.list.iter().filter(|h| h.state == State::Done).count();
        let mut out = vec![format!("Obiettivi: scoperti {known} su {}, fatti {done}", self.list.len())];
        for h in &self.list {
            match h.state {
                State::Found => out.push(format!("{} - {} - {:.0} m", h.name, h.prize, h.at.distance(tank))),
                State::Rumour => out.push(format!("? una voce - {:.0} m", h.zone.distance(tank))),
                State::Hidden | State::Done => {}
            }
        }
        out
    }
}

/// How many unlockable objectives a sector of tier `tier` has (`obj_hidden_1..3`).
pub fn count(cat: &super::catalog::Catalog, tier: u8) -> usize {
    cat.r(&format!("campaign.obj_hidden_{}", tier.clamp(1, 3))).round().max(0.0) as usize
}

/// Once the sector is set up, its general deployed and its tactical map read: the stage's unlockable objectives are
/// picked among its structures of the Horde's and its finds.
pub fn setup(run: Res<CampaignRun>, play: Res<SectorPlay>, intel: Res<Intel>, tac: Option<Res<TacMap>>, battle: Option<Res<Battle>>, land: Option<Res<crate::world::MapLand>>, mut hid: ResMut<HiddenObjs>) {
    let (Some(b), Some(_)) = (battle, tac) else { return };
    let Some(cmd) = b.command.as_ref() else { return };
    if hid.ready || !play.ready {
        return;
    }
    let cat = &run.cat;
    let node = &run.camp().nodes[run.camp().cur];
    let mut cands: Vec<Hid> = Vec::new();
    // (the mission's own camp and cage too, picked last and known from the start: [`Hid::mission`])
    let own = |h: Hid, mission: bool| if mission { h.of_mission() } else { h };
    for (i, c) in play.camps.iter().enumerate() {
        let h = if c.base {
            let scrap = base_fall_scrap(cat, base_prisoners(cat, run.save.sector_seed()).is_none());
            Hid::new(Kind::Base, c.at, &capital(&c.name), &format!("{scrap} rottami, forse un sistema, l'Orda in ritardo"), i)
        } else {
            Hid::new(Kind::Camp, c.at, &capital(&c.name), "rottami e colpi", i)
        };
        cands.push(own(h, play.obj.camp == Some(i)));
    }
    if let Some(pr) = b.prison.as_ref() {
        let recruits = play.prison_kinds.iter().filter(|k| *k == "recruit").count();
        let prize = match (recruits, play.prison_kinds.len() > recruits) {
            (0, _) => "uno specialista".to_owned(),
            (1, true) => "una recluta e uno specialista".to_owned(),
            (r, true) => format!("{r} reclute e uno specialista"),
            (1, false) => "una recluta".to_owned(),
            (r, false) => format!("{r} reclute"),
        };
        cands.push(own(Hid::new(Kind::Prison, pr.at, "Prigionieri dell'Orda", &prize, 0), play.obj.kind == "rescue"));
    }
    for (p, place) in cmd.places.iter().enumerate() {
        if place.kind == PlaceKind::Depot {
            cands.push(Hid::new(Kind::Depot, place.at, "Deposito dell'Orda", "rottami e colpi, o meno mezzi ai cacciatori", p));
        }
    }
    if let Some(p) = cmd.radio_post {
        // on the stage of a radio relay the post under its antenna is the relay (design/ia-generale.md §3.1, step G6c)
        let (name, prize) = if land.is_some_and(|l| l.made.relay.is_some()) && super::ops::relay_here(&run.save.camp, run.save.camp.cur).is_some() { ("Ponte radio dell'Orda", "il generale zittito e i cacciatori in ritardo per le prossime tappe") } else { ("Posto radio dell'Orda", "il generale zittito, o le sue strutture svelate") };
        cands.push(Hid::new(Kind::Radio, cmd.places[p].at, name, prize, p));
    }
    for (i, c) in intel.caches.iter().enumerate().filter(|(_, c)| !c.taken) {
        cands.push(Hid::new(Kind::Cache, c.at, "Deposito nascosto", "colpi per il carro", i));
    }
    for (i, w) in intel.wrecks.iter().enumerate().filter(|(_, w)| w.loot.is_some()) {
        cands.push(Hid::new(Kind::Wreck, w.at, "Relitto", "un sistema per il carro", i));
    }
    let n = count(cat, super::sector::sector_tier(node.col));
    let mut dice = Dice::new(run.save.sector_seed() as u32 ^ 0x0b1e_c71f);
    let (apart, zone) = (cat.r("campaign.obj_apart_m") as f32, cat.r("campaign.obj_zone_m") as f32);
    *hid = HiddenObjs::pick(cands, n, apart, zone, &mut dice);
    hid.used = intel.used.clone();
    hid.taken = b.taken.len();
    // a look at them all (`RUSTLINE_OBJ_SHOW=1`, the evidence's): the first found, the second a rumour, and they stay
    // so whatever the player's men see (the photo is taken with the fog off)
    if std::env::var("RUSTLINE_OBJ_SHOW").is_ok_and(|v| v == "1") {
        hid.find(0);
        hid.rumour(1);
        hid.held = true;
    }
    println!("rustline campagna: {} obiettivi nascosti: {}", hid.list.len(), hid.list.iter().map(|h| h.name.as_str()).collect::<Vec<_>>().join(", "));
}

/// A name with its first letter a capital.
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// Each frame of the stage: what the player did unlocks the objectives (see the module), what is taken, destroyed or
/// emptied is done, and the radio tells of each one found.
#[allow(clippy::too_many_arguments)]
pub fn step(
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    intel: Res<Intel>,
    tac: Option<Res<TacMap>>,
    fog: Option<Res<Fog>>,
    battle: Option<ResMut<Battle>>,
    mut enc: ResMut<Encounters>,
    mut hid: ResMut<HiddenObjs>,
    tanks: Query<&Tank>,
) {
    let Some(mut b) = battle else { return };
    if !hid.ready || hid.held || run.screen != ScreenMode::Shut {
        return;
    }
    let cat = &run.cat;
    let tank = tanks.single().map_or(Vec2::ZERO, |t| t.pos);
    let mut found: Vec<usize> = Vec::new();
    let mut rumours = 0;
    // one of ours sees it
    if let Some(f) = fog.as_deref() {
        found.extend(hid.see(|p| f.seen_at(p)));
    }
    let mut why = vec![("vista", found.len())];
    // an order or a report heard that names a place
    let (last, hear, better) = (hid.heard_t, cat.r("campaign.obj_hear_m") as f32, b.radio_level >= 2);
    for i in b.intercepts.iter().filter(|i| i.t > last) {
        match hid.heard(i.at, i.err_m, hear, better) {
            Some((k, true)) => found.push(k),
            Some((_, false)) => rumours += 1,
            None => {}
        }
        hid.heard_t = hid.heard_t.max(i.t);
    }
    why.push(("intercettazione", found.len()));
    // a band taken after it surrendered tells of a structure of the Horde's
    while hid.taken < b.taken.len() {
        hid.taken += 1;
        found.extend(hid.tell(tank, &[], Kind::horde));
    }
    why.push(("banda arresa", found.len()));
    // the prisoners freed tell of what they saw filled: the depots and the caches first
    if !hid.freed
        && let Some(pr) = b.prison.as_ref().filter(|p| p.end == Some(PrisonEnd::Freed))
    {
        hid.freed = true;
        let at = pr.at;
        found.extend(hid.tell(at, &[Kind::Depot, Kind::Cache, Kind::Wreck], |_| true));
    }
    why.push(("prigionieri", found.len()));
    // the radio post destroyed or taken: every structure of the Horde's
    if !hid.radio && b.command.as_ref().is_some_and(|c| c.cut || c.radio_taken()) {
        hid.radio = true;
        found.extend(hid.find_horde());
    }
    why.push(("posto radio", found.len()));
    // an overlook held: a rumour for each within reach
    if let Some(tac) = tac.as_deref() {
        let r = cat.r("campaign.obj_rumour_m") as f32;
        hid.used.resize(intel.used.len(), false);
        for (oi, o) in tac.overlooks.iter().enumerate() {
            if intel.used.get(oi).copied().unwrap_or(false) && !hid.used[oi] {
                hid.used[oi] = true;
                rumours += hid.rumours_within(Vec2::new(o.x, o.z), r);
            }
        }
    }
    // a settlement's scouts hired: one, the nearest them
    for at in std::mem::take(&mut enc.reveals) {
        found.extend(hid.tell(at, &[], |_| true));
    }
    why.push(("esploratori", found.len()));
    // the mission done: so are the objectives that are its own
    if play.obj.done {
        hid.mission_done();
    }
    // what is taken, destroyed or emptied is done
    for i in 0..hid.list.len() {
        let h = &hid.list[i];
        if h.state == State::Done {
            continue;
        }
        let over = match h.kind {
            Kind::Base | Kind::Camp => play.camps.get(h.link).is_some_and(|c| c.how.is_some()),
            Kind::Prison => b.prison.as_ref().is_some_and(|p| p.end.is_some()),
            Kind::Depot => b.command.as_ref().is_some_and(|c| c.lost(h.link)),
            Kind::Radio => b.command.as_ref().is_some_and(|c| c.cut || c.radio_taken()),
            Kind::Cache => intel.caches.get(h.link).is_some_and(|c| c.taken),
            Kind::Wreck => intel.wrecks.get(h.link).is_none_or(|w| w.loot.is_none()),
            // a faction's: its own module says when it is over
            Kind::Faction => false,
        };
        if over {
            hid.done(i);
        }
    }
    for (k, &i) in found.iter().enumerate() {
        // said on the console with what found it
        let cause = why.iter().find(|(_, n)| k < *n).map_or("", |(w, _)| w);
        println!("rustline campagna: obiettivo scoperto ({cause}): {}", hid.list.get(i).map_or("", |h| h.name.as_str()));
    }
    for i in found {
        if let Some(h) = hid.list.get(i).filter(|h| h.state == State::Found) {
            b.say("Radio", &format!("Obiettivo scoperto: {} ({}).", h.name, h.prize));
        }
    }
    if rumours > 0 {
        b.say("Radio", if rumours == 1 { "Una voce: c'è qualcosa da quelle parti. Guarda la mappa." } else { "Più voci: c'è qualcosa da quelle parti. Guarda la mappa." });
    }
}

/// The objectives on the minimap and on the sector's map: a rumour is a «?» in its zone, one found its mark.
pub fn draw(run: Res<CampaignRun>, hid: Res<HiddenObjs>, mut marks: ResMut<MiniMarks>) {
    if !hid.ready || run.screen != ScreenMode::Shut {
        return;
    }
    let zone = run.cat.r("campaign.obj_zone_m") as f32 * 0.5;
    let gold = Color::srgb(1.0, 0.82, 0.25);
    for h in hid.marked() {
        match h.state {
            State::Rumour => {
                marks.next.push(MiniMark::Zone { at: h.zone, r: zone, col: gold.with_alpha(0.22) });
                marks.next.push(MiniMark::Tag { at: h.zone, text: "?", col: gold });
            }
            State::Found => marks.next.push(MiniMark::Diamond { at: h.at, col: gold }),
            State::Hidden | State::Done => {}
        }
    }
}
