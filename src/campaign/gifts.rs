//! The Desert Rats' two super specialists in the campaign (design/ratti-nuove-unita.md §2, design/fazioni.md §4.1; the
//! director, 2026-12-24: «Lo decide la missione», «Approvo»). Two missions of theirs give one each, once a campaign:
//!
//! - **Il relitto conteso**, the prototype taken to them intact: the **special training** of one of our men. It is
//!   enough not to be hostile to them.
//! - **The siege of their enclave** broken with the tank there: one of their men **already formed**, if they are our
//!   friends as it is broken.
//!
//! Which of the two super specialists each gives, the powered armour or the covert operative, the campaign says from its
//! seed ([`kinds`]): the training one, the siege the other. The player reads it on the region before leaving
//! ([`signs`]), and on the sector told of the prototype is always in a wreck ([`super::factobj::setup`]; every stage has
//! some: tests/rats_gifts.rs). The prototype delivered draws the Horde on their next enclave ahead ([`delivered`]).
//!
//! The man is picked in a window over the stage ([`ask_window`], [`choose`]): who is trained; for the formed man, a
//! squad with room, a new squad, or with no room anywhere the man whose place he takes. Put off, or with no one to
//! pick, it waits in the save ([`Gift::key`]) and is picked at the field workshop between two stages
//! ([`spots`], [`give`], [`super::field`]). Dead, he is lost for good (`gift_dead_for_good`): with that rule off, his
//! mission is offered again ([`forget_dead`]).

use bevy::prelude::*;

use super::{
    barracks::{is_vehicle, max_squads, squad_name},
    catalog::Catalog,
    dice::Dice,
    doctrine::{exp_of, morale_cap, train_of},
    encounters::{Stance, stance},
    factobj::hooks::besiegeable,
    ops::{self, Op, OpKind},
    region::Camp,
    run::{Carry, CarryMan, CarrySquad},
    squads::SquadLink,
    storylets::{ChoiceView, Window},
    territory::fac_alive,
};
use crate::{
    config::GameConfig,
    systems::{
        garrison::{self, Buildings},
        infantry::{Infantry, Side, Soldier, Squad, claim_spot, ground_y},
        jobs::{JOB_LEVELS, formed, special_training, super_specialist},
    },
    world::VoxelMap,
};

/// The Rats' faction id.
pub const RATS: &str = "ratti";
/// The two super specialists: the powered armour, the covert operative.
pub const KINDS: [&str; 2] = ["exo", "cloak"];
/// The salt of the campaign's roll for which mission gives which.
const KIND_ROLL: u32 = 0x0e0a_c10c;
/// The colour of the Horde's news on the region (as [`ops`]'s).
const NEWS_COL: &str = "#ff7a6a";

/// What a mission of the Rats' gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gift {
    /// The special training of one of our men.
    Training,
    /// One of their men, already formed.
    Man,
}

/// Where a gift stands in the campaign.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    /// Its mission is still to be done.
    Open,
    /// Earned, no man picked yet.
    Waiting,
    /// Given: once a campaign.
    Given,
}

impl Gift {
    /// Its mark in the save ([`Camp::q`]): 0 or none [`At::Open`], 1 [`At::Waiting`], 2 [`At::Given`].
    pub fn key(self) -> &'static str {
        match self {
            Gift::Training => "ratti_addestra",
            Gift::Man => "ratti_uomo",
        }
    }

    /// The mark the Rats' people get on the stage while it waits (the schede's `fatto`).
    pub fn mark(self) -> &'static str {
        match self {
            Gift::Training => "fo_addestra",
            Gift::Man => "fo_uomo",
        }
    }

    /// The gift a scheda's choice asks for (the `obiettivo` effect).
    pub fn of_act(id: &str) -> Option<Gift> {
        [Gift::Training, Gift::Man].into_iter().find(|g| g.key() == id)
    }

    /// The super specialist it gives in campaign `c`.
    pub fn kind(self, c: &Camp) -> &'static str {
        let (train, man) = kinds(c.seed);
        if self == Gift::Training { train } else { man }
    }

    /// What its mission gives, in the stage's list of objectives and on the region, for super specialist `kind`.
    pub fn prize(self, kind: &str) -> &'static str {
        match (self, kind) {
            (Gift::Training, "exo") => "addestramento speciale: armatura potenziata",
            (Gift::Training, _) => "addestramento speciale: operativo mimetico",
            (Gift::Man, "exo") => "un loro soldato in armatura potenziata",
            (Gift::Man, _) => "un loro operativo mimetico",
        }
    }
}

/// The super specialist the training gives and the one the siege gives, in the campaign of seed `seed`: always one of
/// each.
///
/// ```
/// use rustline::campaign::gifts::kinds;
/// let (train, man) = kinds(7);
/// assert_ne!(train, man);
/// assert_eq!(kinds(7), (train, man));
/// ```
pub fn kinds(seed: u32) -> (&'static str, &'static str) {
    if Dice::new(seed ^ KIND_ROLL).next() < 0.5 { (KINDS[0], KINDS[1]) } else { (KINDS[1], KINDS[0]) }
}

/// Where gift `g` stands in campaign `c`.
pub fn at(c: &Camp, g: Gift) -> At {
    match c.q.get(g.key()).copied().unwrap_or(0) {
        0 => At::Open,
        1 => At::Waiting,
        _ => At::Given,
    }
}

/// The gifts waiting for their man, the training first.
pub fn waiting(c: &Camp) -> Option<Gift> {
    [Gift::Training, Gift::Man].into_iter().find(|&g| at(c, g) == At::Waiting)
}

/// Whether sector `n` has an enclave of the Rats' that can offer something: theirs and standing, still to be played or
/// being played, from column `gift_col_min` on, the Rats not hostile.
fn enclave(cat: &Catalog, c: &Camp, n: usize) -> bool {
    let Some(x) = c.nodes.get(n) else { return false };
    !x.fin
        && x.faction.as_deref() == Some(RATS)
        && fac_alive(c, RATS)
        && !ops::horde_holds(c, n)
        && !matches!(x.st.as_deref(), Some("occupato" | "distrutto"))
        && (n == c.cur || !c.visited.contains(&n))
        && f64::from(x.col) >= cat.r("factions.gift_col_min")
        && stance(cat, c, RATS) != Stance::Hostile
}

/// What the missions of sector `n` give, each its own: the prototype's wreck the training, a siege of the Horde's under
/// way there the formed man. Nothing already earned in the campaign is offered again.
pub fn offers(cat: &Catalog, c: &Camp, n: usize) -> Vec<Gift> {
    if !enclave(cat, c, n) {
        return Vec::new();
    }
    let siege = ops::running_at(c, n) == Some(OpKind::Siege);
    [(Gift::Training, true), (Gift::Man, siege)].into_iter().filter(|&(g, on)| on && at(c, g) == At::Open).map(|x| x.0).collect()
}

/// What the region says of sector `n`'s missions before the tank leaves for it: each and its prize; the siege only
/// while it is known, and that it asks for friends while they are not.
pub fn signs(cat: &Catalog, c: &Camp, n: usize) -> Vec<String> {
    offers(cat, c, n)
        .into_iter()
        .filter(|&g| g == Gift::Training || ops::known_at(c, n).is_some_and(|o| o.kind == OpKind::Siege))
        .map(|g| {
            let prize = g.prize(g.kind(c));
            match g {
                Gift::Training => format!("il relitto conteso ({prize})"),
                Gift::Man if stance(cat, c, RATS) == Stance::Friend => format!("rompi l'assedio all'enclave ({prize})"),
                Gift::Man => format!("rompi l'assedio all'enclave ({prize}, solo se amici dei Ratti)"),
            }
        })
        .collect()
}

/// The prototype taken to the Rats intact on sector `here`: the training is earned, once a campaign, and the Horde, who
/// wants it, lays siege to their nearest enclave ahead (known, `gift_siege_late` moves more than a siege takes, so that
/// the tank can be there). Whether it was earned, and the sector besieged, if any.
pub fn delivered(cat: &Catalog, c: &mut Camp, here: usize) -> (bool, Option<usize>) {
    if at(c, Gift::Training) != At::Open || !enclave(cat, c, here) {
        return (false, None);
    }
    c.q.insert(Gift::Training.key().into(), 1);
    if at(c, Gift::Man) != At::Open || c.ops.iter().any(|o| o.kind == OpKind::Siege && !o.up && enclave(cat, c, o.node)) {
        return (true, None);
    }
    let reach = cat.r("campaign.ops_reach").round().max(0.0) as u32;
    let mut v: Vec<usize> = ops::ahead(c, here, reach).into_iter().filter(|&n| besiegeable(c, n) && enclave(cat, c, n)).collect();
    v.sort_by_key(|&n| (ops::steps(c, here, n).unwrap_or(u32::MAX), n));
    let Some(&n) = v.first() else { return (true, None) };
    let left = ops::moves(cat, OpKind::Siege) + cat.r("factions.gift_siege_late").round().max(0.0) as u32;
    c.ops.push(Op { kind: OpKind::Siege, node: n, left, known: true, up: false });
    let place = c.region_name(cat, n);
    c.say_news(format!("L'Orda vuole il prototipo: assedia l'enclave dei Ratti, {place}."), NEWS_COL);
    (true, Some(n))
}

/// The siege of the enclave on sector `n` is being broken by the tank: the formed man is earned if the Rats are friends
/// already (their thanks come after) and he is not had yet. Called before the siege is taken off the list.
pub fn siege_broken(cat: &Catalog, c: &mut Camp, n: usize) -> bool {
    let ok = offers(cat, c, n).contains(&Gift::Man) && stance(cat, c, RATS) == Stance::Friend;
    if ok {
        c.q.insert(Gift::Man.key().into(), 1);
    }
    ok
}

/// A stage left: with the rule `gift_dead_for_good` off, a super specialist given and no longer with the tank (dead, or
/// left behind) can be earned again by his mission. The gifts opened again.
pub fn forget_dead(cat: &Catalog, c: &mut Camp, carry: &Carry) -> Vec<Gift> {
    if cat.r("factions.gift_dead_for_good") > 0.5 {
        return Vec::new();
    }
    let gone: Vec<Gift> = [Gift::Training, Gift::Man].into_iter().filter(|&g| at(c, g) == At::Given && !carry.squads.iter().flat_map(|q| &q.mem).any(|m| m.kind == g.kind(c))).collect();
    for g in &gone {
        c.q.remove(g.key());
    }
    gone
}

/// Who a gift goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// The formed man in squad `i`, which has room.
    Squad(usize),
    /// The formed man in a new squad.
    New,
    /// Man (squad, man): the one trained, or the one whose place the formed man takes.
    Man(usize, usize),
    /// Not now: it waits at the field workshop.
    Later,
}

/// The spots of a gift, from the squads as (their place, their men as (place, whether he may be picked)), `n` squads
/// held in all: for the training each man who may; for the formed man the squads with room for one more and a new one,
/// and only with no room anywhere the men whose place he may take.
fn spots_of(cat: &Catalog, g: Gift, squads: &[(usize, Vec<(usize, bool)>)], n: usize) -> Vec<Spot> {
    let men = || squads.iter().flat_map(|(i, m)| m.iter().filter(|x| x.1).map(move |x| Spot::Man(*i, x.0))).collect::<Vec<_>>();
    if g == Gift::Training {
        return men();
    }
    let size = cat.r("economy.squad_max_size").round().max(1.0) as usize;
    let mut v: Vec<Spot> = squads.iter().filter(|(_, m)| !m.is_empty() && m.len() < size).map(|(i, _)| Spot::Squad(*i)).collect();
    if n < max_squads(cat, false) {
        v.push(Spot::New);
    }
    if v.is_empty() { men() } else { v }
}

/// The spots of gift `g` among the men the tank carries, at the field workshop.
pub fn spots(cat: &Catalog, c: &Carry, g: Gift) -> Vec<Spot> {
    let men = |q: &CarrySquad| q.mem.iter().enumerate().filter(|(_, m)| !is_vehicle(cat, &m.kind)).map(|(j, m)| (j, !super_specialist(&cat.jobs, &m.kind))).collect();
    let squads: Vec<(usize, Vec<(usize, bool)>)> = c.squads.iter().enumerate().map(|(i, q)| (i, men(q))).collect();
    spots_of(cat, g, &squads, c.squads.len())
}

/// Gift `g`, a super specialist `kind`, given at `spot` among the men the tank carries: at level 1, the trained man with
/// his name and face, the formed man new. The line for the workshop; empty, and nothing changed, when the spot is not
/// one of its ([`spots`]).
pub fn give(cat: &Catalog, c: &mut Carry, g: Gift, kind: &str, spot: Spot) -> String {
    if !spots(cat, c, g).contains(&spot) {
        return String::new();
    }
    let what = cat.t(&format!("unit.{kind}.name"));
    let xp = cat.rank_xp.get(&1).copied().unwrap_or(0.0);
    let man = CarryMan { kind: kind.into(), rank: 1, xp, hp: 1.0, ..CarryMan::default() };
    let i = match spot {
        Spot::Later => return String::new(),
        Spot::Squad(i) => {
            c.squads[i].slots.push(kind.into());
            c.squads[i].mem.push(man);
            i
        }
        Spot::New => {
            c.squads.push(CarrySquad { slots: vec![kind.into()], mem: vec![man], ..CarrySquad::default() });
            c.squads.len() - 1
        }
        Spot::Man(i, j) => {
            let q = &mut c.squads[i];
            let old = q.mem[j].clone();
            q.mem[j] = if g == Gift::Training { CarryMan { name: old.name.clone(), face: old.face, ..man } } else { man };
            // his slot follows: at his place when each man has one, else the first of his old kind
            let k = if q.slots.len() == q.mem.len() { Some(j) } else { q.slots.iter().position(|s| *s == old.kind) };
            if let Some(s) = k.and_then(|k| q.slots.get_mut(k)) {
                *s = kind.into();
            }
            i
        }
    };
    let q = &mut c.squads[i];
    if !q.named {
        q.name = squad_name(cat, &q.slots);
    }
    if g == Gift::Training { format!("Squadra {}: addestramento finito, {}.", i + 1, what.to_lowercase()) } else { format!("Squadra {}: è arrivato il rinforzo dei Ratti, {}.", i + 1, what.to_lowercase()) }
}

/// The spots of gift `g` among the men on the stage: our squads, their living men (not a faction's, not a super
/// specialist already).
pub fn field_spots(cat: &Catalog, cfg: &GameConfig, inf: &Infantry, g: Gift) -> Vec<Spot> {
    let ours = inf.ours();
    let squads: Vec<(usize, Vec<(usize, bool)>)> = ours
        .iter()
        .copied()
        .filter(|&s| inf.squads[s].faction.is_none() && inf.squads[s].soldiers.iter().any(Soldier::alive))
        .map(|s| {
            let men = inf.squads[s].soldiers.iter().enumerate().filter(|(_, m)| m.alive() && !m.yielded);
            (s, men.map(|(j, m)| (j, !cfg.role.get(m.role).is_some_and(|r| super_specialist(&cat.jobs, &r.id)))).collect())
        })
        .collect();
    spots_of(cat, g, &squads, ours.len())
}

/// The window over the stage for gift `g`: its spots, each a choice, «not now» last.
pub fn ask_window(cat: &Catalog, cfg: &GameConfig, c: &Camp, inf: &Infantry, g: Gift) -> (Window, Vec<Spot>) {
    let kind = g.kind(c);
    let what = cat.t(&format!("unit.{kind}.name"));
    let desc = cat.t(&format!("unit.{kind}.desc"));
    let mut list = field_spots(cat, cfg, inf, g);
    let full = list.iter().any(|s| matches!(s, Spot::Man(..)));
    list.push(Spot::Later);
    let label = |s: &Spot| match *s {
        Spot::Squad(s) => format!("Squadra {} ({} su {})", inf.number(s), inf.squads[s].soldiers.iter().filter(|m| m.alive()).count(), cat.r("economy.squad_max_size").round()),
        Spot::New => "Una squadra nuova".into(),
        Spot::Man(s, j) => {
            let m = &inf.squads[s].soldiers[j];
            let role = cfg.role.get(m.role).map_or_else(String::new, |r| cat.t(&format!("unit.{}.name", r.id)));
            let who = if m.name.is_empty() { role } else { format!("{}, {}", m.name, role.to_lowercase()) };
            format!("Sq. {}: {who} ({})", inf.number(s), JOB_LEVELS[m.job.rank.min(3) as usize].to_lowercase())
        }
        Spot::Later => "Non ora: si decide al campo".into(),
    };
    let text = match g {
        Gift::Training => format!("\"Uno dei vostri, e il prototipo diventa suo.\" {desc} Riparte dal primo livello e lascia il suo mestiere. Chi viene addestrato?"),
        Gift::Man if full => format!("\"Uno dei nostri viene con voi.\" {desc} Le squadre sono piene: di chi prende il posto? Chi lascia il posto resta con i Ratti."),
        Gift::Man => format!("\"Uno dei nostri viene con voi.\" {desc} In quale squadra?"),
    };
    let title = match g {
        Gift::Training => format!("Addestramento: {}", what.to_lowercase()),
        Gift::Man => format!("Dai Ratti: {}", what.to_lowercase()),
    };
    let choices = list.iter().enumerate().map(|(i, s)| ChoiceView { i, label: label(s), leave: *s == Spot::Later, can: true }).collect();
    (Window { id: g.key().into(), title, text, choices }, list)
}

/// The parts of the stage a gift's man is made on.
pub struct Field<'a> {
    /// The settings.
    pub cfg: &'a GameConfig,
    /// The map.
    pub map: &'a VoxelMap,
    /// The men.
    pub inf: &'a mut Infantry,
    /// The buildings, whose rolls a man picked inside one is on.
    pub bl: Option<&'a mut Buildings>,
    /// Which man on the stage is which carried.
    pub link: &'a mut SquadLink,
}

/// Gift `g` given on the stage at `spot`, the formed man coming down by `by`: the trained man where he stands (out of
/// the building he holds), at level 1; the formed man in his squad, in a new one, or where the man stood whose place he
/// takes (on his seat, if he was aboard). The gift's mark in the save follows. What the window says; `None`, and nothing
/// changed, when the spot is no longer one of its.
pub fn choose(cat: &Catalog, c: &mut Camp, f: &mut Field, g: Gift, spot: Spot, by: Vec2) -> Option<String> {
    if at(c, g) != At::Waiting {
        return None;
    }
    if spot == Spot::Later {
        return Some("Va bene. Si decide al campo, prima della prossima strada.".into());
    }
    if !field_spots(cat, f.cfg, f.inf, g).contains(&spot) {
        return None;
    }
    let (cfg, seed, kind) = (f.cfg, c.seed, g.kind(c));
    let what = cat.t(&format!("unit.{kind}.name"));
    let cap = morale_cap(cat, train_of(kind, false, None), exp_of(kind, 1));
    // the formed man: his own face, by the campaign's seed
    let fresh = |pos: Vec2, y: f32, heading: f32| {
        let mut m = formed(cfg, &cat.jobs, kind, pos, y, heading)?;
        m.face = crate::presentation::portrait::face_seed(&[0xFACE, u64::from(seed), 0x0a77]);
        (m.morale, m.morale_max) = (cap, cap);
        Some(m)
    };
    let who = |m: &Soldier| if m.name.is_empty() { "Il vostro soldato".to_owned() } else { m.name.clone() };
    let (s, j, said) = match spot {
        Spot::Man(s, j) if g == Gift::Training => {
            step_out(f, (s, j));
            let m = &mut f.inf.squads[s].soldiers[j];
            if !special_training(cfg, &cat.jobs, m, kind) {
                return None;
            }
            (m.morale, m.morale_max) = (m.morale.max(cap), cap);
            (s, j, format!("{} finisce l'addestramento: {}. Riparte dal primo livello.", who(m), what.to_lowercase()))
        }
        Spot::Man(s, j) => {
            step_out(f, (s, j));
            let old = f.inf.squads[s].soldiers[j].clone();
            let mut m = fresh(old.pos, old.y, old.heading)?;
            m.aboard = old.aboard;
            f.inf.squads[s].soldiers[j] = m;
            (s, j, format!("{what}: nella squadra {}. {} resta con i Ratti.", f.inf.number(s), who(&old)))
        }
        Spot::Squad(_) | Spot::New => {
            let taken: Vec<Vec2> = f.inf.squads.iter().flat_map(|q| q.soldiers.iter().filter(|m| m.afoot()).map(|m| m.pos)).collect();
            let at = claim_spot(&f.inf.nav, &cfg.pathing, by, &taken, &cfg.infantry).unwrap_or(by);
            let m = fresh(at, ground_y(f.map, at), 0.0)?;
            let s = if let Spot::Squad(s) = spot {
                f.inf.squads[s].soldiers.push(m);
                s
            } else {
                f.inf.number_squads();
                let n = f.inf.free_number();
                let mut q = Squad::new(Side::Player, vec![m]);
                (q.name, q.num) = (what.clone(), n);
                f.inf.squads.push(q);
                f.inf.squads.len() - 1
            };
            (s, f.inf.squads[s].soldiers.len() - 1, format!("{what}: nella squadra {}.", f.inf.number(s)))
        }
        Spot::Later => return None,
    };
    let q = &mut f.inf.squads[s];
    // its men changed: what it remembered of them goes (crate::systems::tactics)
    q.orders_n = q.orders_n.wrapping_add(1);
    if !q.named {
        let slots: Vec<String> = q.soldiers.iter().filter_map(|m| cfg.role.get(m.role)).map(|r| r.id.clone()).collect();
        q.name = squad_name(cat, &slots);
    }
    relink(f.link, s, j, kind);
    c.q.insert(g.key().into(), 2);
    Some(said)
}

/// Man (`s`, `j`) out of the building he holds, if any.
fn step_out(f: &mut Field, (s, j): (usize, usize)) {
    if f.inf.squads[s].soldiers[j].held.is_none() {
        return;
    }
    match f.bl.as_deref_mut() {
        Some(bl) => garrison::exit(f.inf, bl, &f.cfg.pathing, &f.cfg.infantry, (s, j), 0),
        None => f.inf.squads[s].soldiers[j].held = None,
    }
}

/// Man `j` of squad `s` is now a `kind` at level 1: a squad that joined on the stage goes out with the kinds and the
/// levels it joined with ([`SquadLink::joined`]), so his are set right there.
fn relink(link: &mut SquadLink, s: usize, j: usize, kind: &str) {
    let Some(q) = link.joined.iter_mut().find(|q| q.0 == s) else { return };
    let rank = link.ranks.iter().find(|r| r.0 == s).map_or(0, |r| r.1);
    if j < q.2.len() {
        q.2[j] = kind.to_owned();
    } else if j == q.2.len() {
        q.2.push(kind.to_owned());
    }
    let n = q.2.len();
    if !link.man_ranks.iter().any(|r| r.0 == s) {
        link.man_ranks.push((s, vec![rank; n]));
    }
    if let Some(r) = link.man_ranks.iter_mut().find(|r| r.0 == s) {
        r.1.resize(n.max(r.1.len()), rank);
        if let Some(x) = r.1.get_mut(j) {
            *x = 1;
        }
    }
}
