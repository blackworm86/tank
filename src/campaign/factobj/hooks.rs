//! The factions' hooks on the Horde's operations (design/fazioni.md §4.2 and §4.3, step F3): the rules alone, on the
//! campaign's save. The general's operations ([`crate::campaign::ops`]), the convoys, the sieges and the settlements'
//! windows call them (design/fazioni.md §4.5).
//!
//! - **The siege of a settlement** (the seventh operation, D7): it starts only on a sector ahead with a settlement of
//!   a faction that has one to lose (the Free Peoples, the cult, the rats, the deserters), those in crisis first.
//!   Done, the settlement is occupied and its faction loses a point of strength; stopped, it is quiet again, the
//!   faction thanks the tank and the Horde's pressure drops.
//! - **Who calls for help**: a faction besieged tells the tank if it is a friend (the operation known), whispers it if
//!   neutral (a line of news), says nothing if hostile.
//! - **The convoys**: the prisoners are people of the faction holding the sector the convoy is on (the Free Peoples
//!   where none does); the supplies are the merchants', and taken back to them pay a ransom.
//! - **The deals**: the deserters sabotage an operation known, the Free Peoples hide the tank, the rats silence a radio
//!   relay, the merchants pay the Horde's toll; each at its price, each with its effect on the save.
//! - **The news**: a friendly faction holding a sector next to an operation tells of it; the merchants sell what they
//!   know of the nearest one ([`Tip::News`]), the deserters know who leads the hunt for the tank ([`Tip::Leader`]).
//! - **What the tank does to the Horde's works**: an outpost stopped or destroyed by a village of the Free Peoples' is
//!   thanked for ([`outpost_gone`]), a radio relay taken whole is what the army wants ([`relay_whole`]).

use super::super::{
    catalog::Catalog,
    factions::{add_rep, rep_label},
    ops::{self, OpKind},
    region::Camp,
    territory::{add_str, fac_alive, fac_of, place_name, set_settle},
};

/// The factions with a settlement for the Horde to take (design/fazioni.md §4.2): the merchants move on, the army has
/// no land.
pub const SIEGE_FACS: [&str; 4] = ["coloni", "culto", "ratti", "disertori"];

/// The colour of the Horde's news on the region (as [`ops`]'s).
const NEWS_COL: &str = "#ff7a6a";

/// A sector `n` has a settlement the Horde can besiege: held by one of [`SIEGE_FACS`] still in the region, not
/// occupied or burnt already, not the last stand.
pub fn besiegeable(c: &Camp, n: usize) -> bool {
    let Some(node) = c.nodes.get(n) else { return false };
    let Some(f) = node.faction.as_deref() else { return false };
    !node.fin && SIEGE_FACS.contains(&f) && fac_alive(c, f) && !matches!(node.st.as_deref(), Some("occupato" | "distrutto"))
}

/// The sectors a siege can start on, seen from sector `from`: those [`ops::ahead`] within `reach` moves that are
/// [`besiegeable`], the settlements in crisis first, then the nearest.
pub fn siege_spots(c: &Camp, from: usize, reach: u32) -> Vec<usize> {
    let mut v: Vec<usize> = ops::ahead(c, from, reach).into_iter().filter(|&n| besiegeable(c, n)).collect();
    v.sort_by_key(|&n| (c.nodes[n].st.as_deref() != Some("crisi"), ops::steps(c, from, n).unwrap_or(u32::MAX), n));
    v
}

/// How a faction besieged tells the tank (§4.2 «Come si scopre»).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    /// A friend calls for help: the operation is known.
    Known,
    /// A neutral one lets it be heard: a line of news, the operation not marked.
    Rumour,
    /// A hostile one says nothing.
    Silent,
}

/// How faction `f`, besieged, tells the tank, by its standing.
pub fn siege_call(cat: &Catalog, c: &Camp, f: &str) -> Call {
    match rep_label(cat, c, f) {
        "amici" => Call::Known,
        "ostili" => Call::Silent,
        _ => Call::Rumour,
    }
}

/// The siege on sector `n` has started: its faction calls as [`siege_call`] says; known, the operation shows on the
/// region. Returns the call.
pub fn siege_started(cat: &Catalog, c: &mut Camp, n: usize) -> Call {
    let Some(f) = c.nodes.get(n).and_then(|x| x.faction.clone()) else { return Call::Silent };
    let call = siege_call(cat, c, &f);
    let place = c.region_name(cat, n);
    match call {
        Call::Known => {
            if let Some(o) = c.ops.iter_mut().find(|o| o.node == n && o.kind == OpKind::Siege) {
                o.known = true;
            }
            c.say_news(format!("{}: «L'Orda assedia {place}! Venite ad aiutarci.»", cat.t(&format!("faction.{f}.short"))), NEWS_COL);
        }
        Call::Rumour => c.say_news(format!("Si dice che l'Orda stia stringendo {place}."), NEWS_COL),
        Call::Silent => {}
    }
    call
}

/// The siege on sector `n` done (§4.2 «Se riesce»): the settlement occupied, the Horde holding it, its faction a
/// point weaker. Returns the faction that lost it.
pub fn siege_fallen(cat: &Catalog, c: &mut Camp, n: usize) -> Option<String> {
    let f = c.nodes.get(n)?.faction.clone()?;
    let why = format!("L'Orda ha preso {} {}: ora e' occupato.", place_name(&c.nodes[n]), fac_of(cat, &f));
    set_settle(c, n, "occupato", Some(why));
    c.nodes[n].orig = Some(f.clone());
    c.nodes[n].crisis_t = 0;
    add_str(c, cat, &f, -1, "un insediamento preso dall'Orda");
    Some(f)
}

/// The siege on sector `n` stopped by the tank (§4.2 «Se il giocatore la ferma»): the operation off the list and the
/// pressure a point down ([`ops::stop`]), the settlement quiet again, its faction `siege_rep` the better. The radio's
/// lines of the standing are added to `lines`. Returns the faction, `None` with no siege there.
pub fn siege_stopped(cat: &Catalog, c: &mut Camp, n: usize, lines: &mut Vec<(String, String)>) -> Option<String> {
    if !c.ops.iter().any(|o| o.node == n && o.kind == OpKind::Siege) {
        return None;
    }
    ops::stop(c, n);
    let f = c.nodes.get(n)?.faction.clone()?;
    let why = format!("Hai spezzato l'assedio dell'Orda: {} respira.", place_name(&c.nodes[n]));
    set_settle(c, n, "tranquillo", Some(why));
    c.nodes[n].crisis_t = 0;
    add_rep(cat, c, &f, cat.r("factions.siege_rep").round() as i32, true, lines);
    Some(f)
}

/// The faction the prisoners of a convoy on sector `n` are of (§4.2): the one holding it, the Free Peoples where no
/// one does (or a faction with no people to carry off: the merchants, the army). The sector is the one the convoy set
/// off from: on its two moves (`ops_moves_prisoners`) a convoy the tank does not go to is gone before it can be met.
pub fn convoy_people(c: &Camp, n: usize) -> String {
    c.nodes.get(n).and_then(|x| x.faction.clone()).filter(|f| SIEGE_FACS.contains(&f.as_str())).unwrap_or_else(|| "coloni".into())
}

/// The prisoners of faction `f` freed from a convoy: the standing they bring (`freed_rep`), a third of it lost with
/// its foes. Called once a convoy, by [`super::super::convoy::convoy_end`] as its truck is taken: nothing else pays
/// for them.
pub fn prisoners_freed(cat: &Catalog, c: &mut Camp, f: &str, lines: &mut Vec<(String, String)>) {
    add_rep(cat, c, f, cat.r("factions.freed_rep").round() as i32, true, lines);
}

/// What the merchants' cargo taken from a supply convoy is worth (§4.1 «Il carico rubato»): given back, the ransom
/// (`cargo_ransom`) and `cargo_rep` with them; kept, `cargo_keep_scrap` and `cargo_keep_rep` with them. Returns the
/// scrap and the change of standing.
pub fn cargo(cat: &Catalog, given_back: bool) -> (i64, i32) {
    let n = |k: &str| cat.r(&format!("factions.{k}")).round();
    if given_back { (n("cargo_ransom") as i64, n("cargo_rep") as i32) } else { (n("cargo_keep_scrap") as i64, n("cargo_keep_rep") as i32) }
}

/// The save's mark of the Merchants' caravan asking for an escort on the stage being played (§4.1 «Scorta alla
/// carovana»): still there as the stage is left, the caravan was left to the Horde ([`stage_left`]).
pub const ESCORT_KEY: &str = "scorta_aperta";
/// The save's mark of the Merchants' lower prices: the stages they still hold for, the one being played counted
/// ([`merchants_k`], a stage spent each time one is left, [`stage_left`]).
pub const DISCOUNT_KEY: &str = "mercanti_sconto";

/// The caravan has asked for an escort ([`ESCORT_KEY`]).
pub fn escort_asked(c: &mut Camp) {
    c.q.insert(ESCORT_KEY.into(), 1);
}

/// The escort is over, however it ended ([`ESCORT_KEY`]).
pub fn escort_closed(c: &mut Camp) {
    c.q.remove(ESCORT_KEY);
}

/// The caravan seen out of the stage: the Merchants' prices are lower for the next `stages` stages, and for what is left
/// of this one.
pub fn escort_paid(c: &mut Camp, stages: i32) {
    c.q.insert(DISCOUNT_KEY.into(), stages.max(0) + 1);
}

/// What the escort's discount makes of a price at faction `f`'s: `escort_disc_k` less at the Merchants' while it holds
/// ([`DISCOUNT_KEY`]), 1 otherwise.
pub fn merchants_k(cat: &Catalog, c: &Camp, f: &str) -> f64 {
    if f == "mercanti" && c.q.get(DISCOUNT_KEY).copied().unwrap_or(0) > 0 { 1.0 - cat.r("factions.escort_disc_k") } else { 1.0 }
}

/// The caravan's cargo is the Horde's (§4.1 «Se lo ignora»): as a convoy of supplies arrived, a point of pressure and
/// more rockets for the hunters on the next stages ([`ops::SUPPLY_KEY`]); `playing`, the stage being played is counted
/// on top, as it is spent when it is left.
pub fn cargo_lost(cat: &Catalog, c: &mut Camp, playing: bool) {
    let top = cat.r("campaign.ops_pressure_max").round().clamp(0.0, 255.0) as u8;
    c.pressure = c.pressure.saturating_add(1).min(top);
    let stages = cat.r("campaign.ops_supply_stages").round().max(0.0) as i32 + i32::from(playing);
    let k = c.q.entry(ops::SUPPLY_KEY.into()).or_insert(0);
    *k = (*k).max(stages);
}

/// As a stage is left: a stage of the Merchants' discount is spent, and a caravan still waiting for its escort is lost
/// ([`cargo_lost`]). Returns whether it was. Called after [`ops::carry_delay`], which spends the stage's supplies.
pub fn stage_left(cat: &Catalog, c: &mut Camp) -> bool {
    if let Some(k) = c.q.remove(DISCOUNT_KEY).filter(|k| *k > 1) {
        c.q.insert(DISCOUNT_KEY.into(), k - 1);
    }
    let lost = c.q.remove(ESCORT_KEY).is_some();
    if lost {
        cargo_lost(cat, c, false);
        c.say_news("La carovana dei Mercanti, lasciata sola, è caduta nell'agguato: il carico è dell'Orda.".into(), NEWS_COL);
    }
    lost
}

/// A deal to slow the Horde (§4.3, design/nemici.md §1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deal {
    /// The deserters sabotage an operation known on another sector: it fails, the pressure drops.
    Sabotage,
    /// The Free Peoples hide the tank: more time on the Horde's clock in their stage.
    Hide,
    /// The rats silence a radio relay for a stage.
    Jam,
    /// The merchants pay the Horde's toll: no more patrols on the next stage of the main road.
    Toll,
}

impl Deal {
    /// The faction that makes it.
    pub fn faction(self) -> &'static str {
        match self {
            Deal::Sabotage => "disertori",
            Deal::Hide => "coloni",
            Deal::Jam => "ratti",
            Deal::Toll => "mercanti",
        }
    }

    /// Its price in scrap (`deal_sabotage`, `deal_jam`, `deal_toll`); the Free Peoples ask none of a friend.
    pub fn price(self, cat: &Catalog) -> i64 {
        let k = match self {
            Deal::Sabotage => "deal_sabotage",
            Deal::Hide => return 0,
            Deal::Jam => "deal_jam",
            Deal::Toll => "deal_toll",
        };
        cat.r(&format!("factions.{k}")).round() as i64
    }
}

/// The sector of the operation the deserters would sabotage, asked from sector `here`: the nearest known and not yet in
/// force, never the one on `here` itself. That one is before the tank's eyes and its men and vehicles are on the stage
/// already: the player stops it there. `None` with no other.
fn sabotage_spot(c: &Camp, here: usize) -> Option<usize> {
    c.ops.iter().filter(|o| o.known && !o.up && o.node != here).min_by_key(|o| (ops::steps(c, here, o.node).unwrap_or(u32::MAX), o.node)).map(|o| o.node)
}

/// Whether the merchants' toll has a stage to work on: no toll paid already waits for its own ([`TOLL_KEY`],
/// [`ops::TOLL_ROAD_KEY`]: the mark is one, a second would be paid for nothing), and a sector of the great road is
/// still to be played, not behind the tank.
fn toll_ahead(c: &Camp) -> bool {
    let waits = [TOLL_KEY, ops::TOLL_ROAD_KEY].iter().any(|k| c.q.get(*k).copied().unwrap_or(0) > 0);
    let col = c.nodes.get(c.cur).map_or(0, |n| n.col);
    !waits && c.nodes.iter().any(|n| n.road && !n.fin && n.id != c.cur && n.col >= col && !c.visited.contains(&n.id) && ops::steps(c, c.cur, n.id).is_some())
}

/// Whether deal `d` can be made now: its faction not hostile (the Free Peoples only as friends), and something for it
/// to work on (an operation known and not yet in force on another sector to sabotage, a radio relay known and in force
/// to silence, a stage of the great road still ahead for the toll).
pub fn deal_open(cat: &Catalog, c: &Camp, d: Deal) -> bool {
    let st = rep_label(cat, c, d.faction());
    let willing = if d == Deal::Hide { st == "amici" } else { st != "ostili" };
    willing
        && match d {
            Deal::Sabotage => sabotage_spot(c, c.cur).is_some(),
            Deal::Jam => c.ops.iter().any(|o| o.kind == OpKind::Relay && o.known && o.up),
            Deal::Toll => toll_ahead(c),
            Deal::Hide => true,
        }
}

/// The save's mark of the Free Peoples' hiding: seconds more on the Horde's clock in the next stage.
pub const HIDE_KEY: &str = "deal_hide_s";
/// The save's mark of the rats' jamming: stages the radio relays are silent, the one being played counted
/// ([`ops::relay_near`], a stage spent each time one is left, [`ops::carry_delay`]).
pub const JAM_KEY: &str = "deal_jam_stages";
/// The save's mark of the merchants' toll, on the stage of the deal; left, it waits for the next stage of the great road
/// ([`ops::TOLL_ROAD_KEY`]), which has none of the patrols in more ([`ops::toll_here`]).
pub const TOLL_KEY: &str = "deal_toll";

/// Deal `d` made from sector `here`: the sabotage stops the known operation nearest it on another sector
/// ([`ops::stop`], the pressure a point down), the others leave their mark in the save. The rats' silence holds for
/// the next `jam_stages` stages: the one being played, whose clock is already set, is counted on top. Returns the
/// sector of the operation sabotaged.
pub fn deal_made(cat: &Catalog, c: &mut Camp, d: Deal, here: usize) -> Option<usize> {
    match d {
        Deal::Sabotage => {
            let n = sabotage_spot(c, here)?;
            ops::stop(c, n);
            Some(n)
        }
        Deal::Hide => {
            c.q.insert(HIDE_KEY.into(), cat.r("factions.hide_s").round() as i32);
            None
        }
        Deal::Jam => {
            let stages = cat.r("factions.jam_stages").round().max(0.0) as i32;
            let left = c.q.get(JAM_KEY).copied().unwrap_or(0);
            c.q.insert(JAM_KEY.into(), (stages + 1).max(left));
            None
        }
        Deal::Toll => {
            c.q.insert(TOLL_KEY.into(), 1);
            None
        }
    }
}

/// The village of the Free Peoples' an outpost of the Horde's on sector `n` weighs on (§4.2): on that sector, else on
/// one a road away from it (the lowest); not one the Horde holds or burnt down.
fn village_by(c: &Camp, n: usize) -> Option<usize> {
    let lives = |m: usize| {
        let x = &c.nodes[m];
        !x.fin && x.faction.as_deref() == Some("coloni") && x.st.as_deref() != Some("distrutto") && !ops::horde_holds(c, m)
    };
    c.nodes.get(n)?;
    std::iter::once(n).chain((0..c.nodes.len()).filter(|&m| m != n)).find(|&m| ops::beside(c, n, m) && lives(m))
}

/// The Horde's outpost on sector `n` is no more by the tank's hand, its building site stopped or its base fallen
/// (§4.2): by a village of the Free Peoples' ([`village_by`]) it is worth `outpost_rep` with them, a third of it lost
/// with their foes. Called once an outpost, as it leaves the list. The radio's lines are added to `lines`. Returns the
/// village's sector, `None` with none near.
pub fn outpost_gone(cat: &Catalog, c: &mut Camp, n: usize, lines: &mut Vec<(String, String)>) -> Option<usize> {
    let v = village_by(c, n)?;
    lines.push((cat.t("faction.coloni.short"), format!("Quell'avamposto era addosso a {}. Grazie a voi si torna ai campi.", place_name(&c.nodes[v]))));
    add_rep(cat, c, "coloni", cat.r("factions.outpost_rep").round() as i32, true, lines);
    Some(v)
}

/// The Horde's radio relay brought down on its stage, `whole` when its post was taken and not destroyed: the army
/// wants it whole (§4.2), `relay_rep` with it, a third of it lost with its foes. Called once a relay, as it leaves the
/// list ([`ops::relay_field`]).
pub fn relay_whole(cat: &Catalog, c: &mut Camp, whole: bool, lines: &mut Vec<(String, String)>) {
    if !whole {
        return;
    }
    lines.push((cat.t("faction.esercito.short"), "Il loro ponte radio intero nelle nostre mani: adesso li ascoltiamo noi. Ben fatto.".into()));
    add_rep(cat, c, "esercito", cat.r("factions.relay_rep").round() as i32, true, lines);
}

/// What a faction tells the tank at its settlement (§4.2, §4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tip {
    /// The deserters know the leader of the hunt on the tank's track: his name, his vehicle, where he comes in from.
    /// Free to a friend, `tip_leader` scrap to the others.
    Leader,
    /// The merchants sell the news of the Horde's operation nearest the tank, `tip_news` scrap.
    News,
}

impl Tip {
    /// The faction that knows.
    pub fn faction(self) -> &'static str {
        match self {
            Tip::Leader => "disertori",
            Tip::News => "mercanti",
        }
    }
}

/// Whether `t` can be told now: its faction not hostile, and something to tell. Of the leader, with a hunt on the
/// tank's track and himself still to come on this stage (`wave_ahead`: he enters with its first wave); of the
/// operations, with one not known yet.
pub fn tip_open(cat: &Catalog, c: &Camp, t: Tip, wave_ahead: bool) -> bool {
    rep_label(cat, c, t.faction()) != "ostili"
        && match t {
            Tip::Leader => wave_ahead && ops::hunt(c).is_some(),
            Tip::News => c.ops.iter().any(|o| !o.known),
        }
}

/// The deserters have told of the hunt's leader: the hunt on the tank's track is known. Returns his name, `None` with
/// no hunt.
pub fn leader_told(c: &mut Camp) -> Option<&'static str> {
    c.ops.iter_mut().find(|o| o.kind == OpKind::Hunt && o.up)?.known = true;
    Some(ops::hunt_name(c))
}

/// Where operation `i` of the list is and what it is, in words: a hunt on the tank's track is where the tank is (or is
/// going), not on the sector it began on.
fn told_of(cat: &Catalog, c: &Camp, i: usize) -> (String, String) {
    let o = &c.ops[i];
    let n = if o.kind == OpKind::Hunt && o.up { c.dest.unwrap_or(c.cur) } else { o.node };
    (c.region_name(cat, n), ops::label(o))
}

/// The merchants have sold their news, asked from sector `here`: the operation nearest it not known yet is known
/// ([`ops::reveal`]) and the region's news say it. Returns where it is and what it is, `None` with nothing to tell.
pub fn news_told(cat: &Catalog, c: &mut Camp, here: usize) -> Option<(String, String)> {
    let i = ops::reveal(c, here)?;
    let (place, what) = told_of(cat, c, i);
    c.say_news(format!("{}: «L'Orda prepara qualcosa verso {place}: {what}.»", cat.t("faction.mercanti.short")), NEWS_COL);
    Some((place, what))
}

/// The news of the friends (§4.3 «Notizie»): a faction friendly to the tank, holding the sector of an operation not
/// known yet or one next to it, tells of it. A hunt on the tank's track is where the tank is (or is going), not on
/// the sector it began on. Returns the operations made known, by their place in the list.
pub fn friends_tell(cat: &Catalog, c: &mut Camp) -> Vec<usize> {
    let mut told = Vec::new();
    for i in 0..c.ops.len() {
        if c.ops[i].known {
            continue;
        }
        let n = if c.ops[i].kind == OpKind::Hunt && c.ops[i].up { c.dest.unwrap_or(c.cur) } else { c.ops[i].node };
        let friend = std::iter::once(n).chain(c.nodes[n].next.iter().copied()).filter_map(|m| c.nodes[m].faction.clone()).find(|f| rep_label(cat, c, f) == "amici");
        if let Some(f) = friend {
            c.ops[i].known = true;
            let (place, what) = (c.region_name(cat, n), ops::label(&c.ops[i]));
            c.say_news(format!("{}: «L'Orda prepara qualcosa verso {place}: {what}.»", cat.t(&format!("faction.{f}.short"))), NEWS_COL);
            told.push(i);
        }
    }
    told
}
