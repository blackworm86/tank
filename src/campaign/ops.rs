//! The Horde's operations from stage to stage (design/ia-generale.md §3, step G6): the skeleton.
//!
//! The Horde has a plan for the campaign. At each move of the tank on the region ([`turn`], from
//! [`Camp::travel_to`]) the operations under way count a move down, and `ops_per_move` new ones start on the sectors
//! ahead of the tank, within `ops_reach` moves. One that reaches its end raises the Horde's **pressure** by a point;
//! one stopped, or a base of the Horde's destroyed, lowers it. The pressure, 0 to `ops_pressure_max`, brings the
//! hunters `ops_pressure_s` seconds sooner a point ([`clock_cut`]), gives each of their waves `ops_pressure_men` more
//! men a point ([`wave_more`]) and raises the general's cap ([`crate::systems::command::commit_cap`]).
//!
//! An operation shows on the region only once it is **known** ([`reveal`]): before, no sign at all. The stage tells
//! of one when the Horde's radio post is taken whole, when a band that surrendered is taken and when its prisoners
//! are freed ([`field_step`]).
//!
//! Two operations put no new objective on the stage (step G6b):
//! - the **front's reinforcement**, once at its end, holds its sector: `ops_reinforce_patrols` more patrols there
//!   ([`patrols`]), till the sector is played or the tank has gone past it by another road ([`advance`]);
//! - the **hunt for the tank**, once on our track, follows the tank: the hunters come `ops_hunt_s` sooner on every
//!   stage ([`stage_clock`]), and its leader, a raider with a name ([`hunt_name`]), comes in with the first wave
//!   ([`super::sector::hunt_leader`]). Seen, the hunt is known; dead, the hunt is over ([`hunt_step`], [`hunt_over`]).
//!
//! The **siege of a settlement** starts with the factions' rules ([`super::factobj::hooks`], design/fazioni.md
//! §4.5): only where a settlement can be taken, those in crisis first, and its faction calls ([`start`]); at its end
//! the Horde holds the settlement ([`advance`], [`horde_holds`]) and has its base there ([`super::base_on`]). The
//! friends tell of the operations at each move ([`turn`]); the Free Peoples' hiding gives the next stage more time
//! ([`carry_delay`]).
//!
//! The **radio relay** (step G6c): in force, the hunters come `ops_relay_s` sooner on its sector and on the ones
//! beside it ([`relay_cut`]), unless the rats' deal silences it ([`hooks::JAM_KEY`]); the stage of its sector has the
//! relay, a radio post under a high antenna ([`relay_here`], [`super::sector_stage`]); the post destroyed or taken,
//! the relay is over and the hunters come `ops_relay_late_s` later for `ops_relay_late_stages` stages
//! ([`relay_step`], [`relay_down`], [`carry_delay`]).
//!
//! The **outpost** (step G6c): being built, the stage of its sector has the building site by the outpost's camp and
//! its engineers at work ([`site_here`]); their deaths or the camp's fall stop it ([`site_step`], [`site_down`]): no
//! base, and the Horde's front a move behind. Built, it is a base on its sector ([`fob_built`],
//! [`super::base_on`]); its sector and the ones beside it have `ops_fob_camps` camps more and the general
//! `ops_fob_level` levels higher ([`fob_camps`], [`stage_level`]); its base fallen takes it with it ([`fob_fallen`]).
//!
//! The **convoys** (step G6c): under way, the stage of their sector has the truck and its escort on the main road
//! ([`convoy_here`], [`super::convoy`]); taken or destroyed, the convoy is stopped. The convoy of prisoners goes a
//! sector a move behind the front ([`convoy_next`], [`advance`]).
//!
//! The convoy of supplies at its end gives the hunters more rockets on the next stages ([`SUPPLY_KEY`],
//! [`rocket_share`]).
//!
//! What the siege puts on its stage comes with G6d. Until then an operation still under way on a sector, the
//! convoys apart, is stopped by that stage's mission done (`ops_stop_mission`, [`stop_here`]).

use std::collections::VecDeque;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{CampaignRun, ScreenMode, catalog::Catalog, dice::Dice, factobj::hooks, region::Camp, sector::SectorPlay};
use crate::{
    horde::Fleet,
    presentation::interface::SeenVehs,
    systems::combat::{Battle, PrisonEnd},
};

/// What the operations' dice are seeded with, beside the campaign's seed and the move.
const OPS_ROLL: u32 = 0x0f5e_11a7;
/// The colour of the Horde's news on the region.
const NEWS_COL: &str = "#ff7a6a";
/// The colour of our own good news there.
const GOOD_COL: &str = "#9fe3a0";
/// The leaders of the hunts for the tank: a campaign's first by its seed, then one after the other.
const HUNT_NAMES: [&str; 12] = [
    "Dente di Ferro", "La Iena", "Il Becchino", "Mano Rossa", "Il Corvo", "La Sega", "Occhio Morto", "Il Fabbro", "La Vedova", "Il Mastino", "Catena", "Il Sarto",
];

/// A kind of operation (§3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpKind {
    /// An outpost being built: done, the sector has a base of the Horde's.
    Fob,
    /// A convoy of prisoners on its way behind the front.
    Prisoners,
    /// A convoy of supplies for the hunters.
    Supply,
    /// The front reinforced: more patrols on the sector.
    Reinforce,
    /// A hunt for the tank, under a leader with a name.
    Hunt,
    /// A radio relay: the sectors round it act together.
    Relay,
    /// The siege of a faction's settlement: it starts only where there is one to take ([`hooks::siege_spots`]).
    Siege,
}

impl OpKind {
    /// The kinds the Horde starts on any sector ahead: all but the siege, which needs a settlement.
    pub const STARTS: [OpKind; 6] = [OpKind::Fob, OpKind::Prisoners, OpKind::Supply, OpKind::Reinforce, OpKind::Hunt, OpKind::Relay];

    /// Its id in the rules (`ops_moves_<id>`).
    pub fn id(self) -> &'static str {
        match self {
            OpKind::Fob => "fob",
            OpKind::Prisoners => "prisoners",
            OpKind::Supply => "supply",
            OpKind::Reinforce => "reinforce",
            OpKind::Hunt => "hunt",
            OpKind::Relay => "relay",
            OpKind::Siege => "siege",
        }
    }

    /// Its name on the region and on the radio.
    pub fn name(self) -> &'static str {
        match self {
            OpKind::Fob => "avamposto in costruzione",
            OpKind::Prisoners => "convoglio di prigionieri",
            OpKind::Supply => "convoglio di rifornimenti",
            OpKind::Reinforce => "rinforzo del fronte",
            OpKind::Hunt => "caccia al carro",
            OpKind::Relay => "ponte radio",
            OpKind::Siege => "assedio a un insediamento",
        }
    }

    /// Its name in a word, for the sign over its sector on the region.
    pub fn short(self) -> &'static str {
        match self {
            OpKind::Fob => "avamposto",
            OpKind::Prisoners => "prigionieri",
            OpKind::Supply => "rifornimenti",
            OpKind::Reinforce => "rinforzi",
            OpKind::Hunt => "caccia",
            OpKind::Relay => "ponte radio",
            OpKind::Siege => "assedio",
        }
    }

    /// Once at its end it stays, in force: the outpost built, the hunt and the relay till they are stopped, the
    /// front's reinforcement till its sector is played or left behind. The others are over and leave the list.
    pub fn stands(self) -> bool {
        matches!(self, OpKind::Fob | OpKind::Hunt | OpKind::Relay | OpKind::Reinforce)
    }
}

/// An operation of the Horde's on the region, as the save keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Op {
    /// What it is.
    pub kind: OpKind,
    /// The sector it is on.
    pub node: usize,
    /// Moves to its end.
    pub left: u32,
    /// The player knows of it: it shows on the region.
    #[serde(default)]
    pub known: bool,
    /// It reached its end and stays in force (see [`OpKind::stands`]).
    #[serde(default)]
    pub up: bool,
}

/// The moves operation `kind` takes (`ops_moves_<id>`), one at least.
pub fn moves(cat: &Catalog, kind: OpKind) -> u32 {
    cat.r(&format!("campaign.ops_moves_{}", kind.id())).round().max(1.0) as u32
}

/// The moves on the roads from sector `a` to sector `b`, `None` with no road between them.
pub fn steps(c: &Camp, a: usize, b: usize) -> Option<u32> {
    let mut d: Vec<Option<u32>> = vec![None; c.nodes.len()];
    *d.get_mut(a)? = Some(0);
    let mut q = VecDeque::from([a]);
    while let Some(n) = q.pop_front() {
        if n == b {
            return d[n];
        }
        for &m in &c.nodes[n].next {
            if d.get(m).is_some_and(Option::is_none) {
                d[m] = d[n].map(|x| x + 1);
                q.push_back(m);
            }
        }
    }
    None
}

/// The sectors an operation can start on, seen from sector `from`: within `reach` moves of it, ahead of it (not a
/// column behind), not played, not the army's camp, not behind the front already, and with no operation on them.
pub fn ahead(c: &Camp, from: usize, reach: u32) -> Vec<usize> {
    let Some(col) = c.nodes.get(from).map(|n| n.col) else { return Vec::new() };
    c.nodes
        .iter()
        .filter(|n| n.id != from && !n.fin && n.col >= col && !c.visited.contains(&n.id) && !c.overrun(n.id, None))
        .filter(|n| c.ops.iter().all(|o| o.node != n.id))
        .filter(|n| steps(c, from, n.id).is_some_and(|d| (1..=reach).contains(&d)))
        .map(|n| n.id)
        .collect()
}

/// A move of the tank on the region: the operations under way count it ([`advance`]), new ones start ([`start`]),
/// and the factions friendly to the tank tell of those next to their sectors ([`hooks::friends_tell`]).
pub fn turn(c: &mut Camp, cat: &Catalog) {
    advance(c, cat);
    start(c, cat);
    hooks::friends_tell(cat, c);
}

/// The operations under way count a move down. One at its end raises the pressure by a point, to
/// `ops_pressure_max` at most; it stays in force if its kind does ([`OpKind::stands`]), else it leaves the list. The
/// region's news tell of the known ones. A reinforcement in force leaves the list once its sector is played, or
/// once it is a column behind where the tank goes: avoided, not stopped, so the pressure stays. A siege at its end
/// takes its settlement ([`hooks::siege_fallen`], which tells the news itself).
pub fn advance(c: &mut Camp, cat: &Catalog) {
    let top = cat.r("campaign.ops_pressure_max").round().clamp(0.0, 255.0) as u8;
    let from = c.dest.unwrap_or(c.cur);
    let col = c.nodes.get(from).map_or(0, |n| n.col);
    let gone: Vec<usize> = c.ops.iter().filter(|o| o.kind == OpKind::Reinforce && o.up).map(|o| o.node).filter(|&n| c.visited.contains(&n) || c.nodes[n].col < col).collect();
    c.ops.retain(|o| !(o.kind == OpKind::Reinforce && o.up && gone.contains(&o.node)));
    let mut ended: Vec<Op> = Vec::new();
    for o in c.ops.iter_mut().filter(|o| !o.up) {
        o.left = o.left.saturating_sub(1);
        if o.left == 0 {
            o.up = true;
            ended.push(o.clone());
        }
    }
    c.ops.retain(|o| !o.up || o.kind.stands());
    // the convoys of prisoners still on their way go a sector behind the front; the one on the sector the tank goes to
    // waits there for it
    for i in 0..c.ops.len() {
        if c.ops[i].kind == OpKind::Prisoners
            && !c.ops[i].up
            && c.ops[i].node != from
            && let Some(to) = convoy_next(c, c.ops[i].node)
        {
            c.ops[i].node = to;
        }
    }
    for o in ended {
        c.pressure = c.pressure.saturating_add(1).min(top);
        // the supplies arrived: the hunters carry more rockets on the next stages (step G6c)
        if o.kind == OpKind::Supply {
            c.q.insert(SUPPLY_KEY.into(), cat.r("campaign.ops_supply_stages").round().max(0.0) as i32);
        }
        println!("rustline campagna: operazione dell'Orda riuscita, {} sul settore {}: pressione {}", o.kind.name(), o.node, c.pressure);
        if o.kind == OpKind::Siege {
            hooks::siege_fallen(cat, c, o.node);
        } else if o.known {
            let place = c.region_name(cat, o.node);
            c.say_news(format!("L'Orda ha portato a termine: {} verso {place}.", o.kind.name()), NEWS_COL);
        }
    }
}

/// `ops_per_move` new operations, each on a sector [`ahead`] of where the tank is going, of a kind the Horde starts
/// by itself; one hunt at a time. A siege is among the kinds only while a settlement ahead can be taken
/// ([`hooks::siege_spots`]), and goes to the first of them, those in crisis first; its faction calls as it starts
/// ([`hooks::siege_started`]). The dice are the campaign's seed and the move's, so a campaign replays the same.
pub fn start(c: &mut Camp, cat: &Catalog) {
    let per = cat.r("campaign.ops_per_move").round().max(0.0) as usize;
    let reach = cat.r("campaign.ops_reach").round().max(0.0) as u32;
    let from = c.dest.unwrap_or(c.cur);
    let mut dice = Dice::new(c.seed ^ OPS_ROLL ^ c.moves.wrapping_mul(0x9e37_79b9));
    for _ in 0..per {
        let spots = ahead(c, from, reach);
        if spots.is_empty() {
            break;
        }
        let node = spots[dice.below(spots.len())];
        let hunting = c.ops.iter().any(|o| o.kind == OpKind::Hunt);
        let siege = hooks::siege_spots(c, from, reach);
        let kinds: Vec<OpKind> = OpKind::STARTS.into_iter().filter(|&k| k != OpKind::Hunt || !hunting).chain((!siege.is_empty()).then_some(OpKind::Siege)).collect();
        let kind = kinds[dice.below(kinds.len())];
        let node = if kind == OpKind::Siege { siege[0] } else { node };
        println!("rustline campagna: operazione dell'Orda avviata, {} sul settore {node}", kind.name());
        c.ops.push(Op { kind, node, left: moves(cat, kind), known: false, up: false });
        if kind == OpKind::Siege {
            hooks::siege_started(cat, c, node);
        }
    }
}

/// The Horde's pressure loses a point: a base of its destroyed, an operation stopped.
pub fn ease(c: &mut Camp) {
    c.pressure = c.pressure.saturating_sub(1);
}

/// The operation still under way on sector `node` is stopped: off the list, and the pressure loses a point. Returns
/// its kind, `None` with none under way there (one in force already is not stopped so).
pub fn stop(c: &mut Camp, node: usize) -> Option<OpKind> {
    let i = c.ops.iter().position(|o| o.node == node && !o.up)?;
    let kind = c.ops.remove(i).kind;
    ease(c);
    // an outpost stopped leaves the Horde's front a move behind (§3.1)
    if kind == OpKind::Fob {
        c.front -= c.front_step;
    }
    Some(kind)
}

/// The outpost still being built on sector `n`: its stage has the building site and its engineers.
pub fn site_here(c: &Camp, n: usize) -> Option<&Op> {
    c.ops.iter().find(|o| o.kind == OpKind::Fob && !o.up && o.node == n)
}

/// Whether the Horde's outpost on sector `n` is built: a base on its stage ([`super::base_on`]).
pub fn fob_built(c: &Camp, n: usize) -> bool {
    c.ops.iter().any(|o| o.kind == OpKind::Fob && o.up && o.node == n)
}

/// Whether an outpost built stands on sector `n` or beside it, the last stand apart.
fn fob_near(c: &Camp, n: usize) -> bool {
    !c.nodes.get(n).is_some_and(|x| x.fin) && c.ops.iter().any(|o| o.kind == OpKind::Fob && o.up && beside(c, n, o.node))
}

/// The general's level on the stage of sector `n`, `level` by its column: `ops_fob_level` higher where an outpost
/// built stands on it or beside it, once however many, never over `ops_fob_level_max` (nor lowered by it).
pub fn stage_level(cat: &Catalog, c: &Camp, n: usize, level: u8) -> u8 {
    if !fob_near(c, n) {
        return level;
    }
    let up = cat.r("campaign.ops_fob_level").round().clamp(0.0, 5.0) as u8;
    let top = cat.r("campaign.ops_fob_level_max").round().clamp(1.0, 5.0) as u8;
    level.max(level.saturating_add(up).min(top))
}

/// The camps more on the stage of sector `n`: `ops_fob_camps` where an outpost built stands on it or beside it.
pub fn fob_camps(cat: &Catalog, c: &Camp, n: usize) -> usize {
    if fob_near(c, n) { cat.r("campaign.ops_fob_camps").round().max(0.0) as usize } else { 0 }
}

/// A known outpost built that raises sector `n`, as its SITREP says it.
pub fn fob_sign(cat: &Catalog, c: &Camp, n: usize) -> Option<String> {
    let known = c.ops.iter().any(|o| o.kind == OpKind::Fob && o.up && o.known && beside(c, n, o.node));
    (known && fob_near(c, n) && (fob_camps(cat, c, n) > 0 || stage_level(cat, c, n, 1) > 1)).then(|| "avamposto vicino: comandante più forte".to_owned())
}

/// The building site on sector `n` stopped: the outpost being built off the list, the pressure a point down and the
/// Horde's front a move behind ([`stop`]). `false` with no outpost being built there.
pub fn site_down(c: &mut Camp, n: usize) -> bool {
    site_here(c, n).is_some() && stop(c, n) == Some(OpKind::Fob)
}

/// On the stage of sector `n`: its building site `down` (its engineers dead or its camp fallen), the outpost being
/// built stops ([`site_down`]). Returns whether it stopped now.
pub fn site_field(c: &mut Camp, n: usize, down: bool) -> bool {
    down && site_down(c, n)
}

/// The base of the outpost built on sector `n` fallen: the outpost is gone with it (the base's fall eases the Horde
/// and puts its front back by itself). `false` with no outpost built there.
pub fn fob_fallen(c: &mut Camp, n: usize) -> bool {
    let Some(i) = c.ops.iter().position(|o| o.kind == OpKind::Fob && o.up && o.node == n) else { return false };
    c.ops.remove(i);
    true
}

/// On the stage of an outpost being built: the engineers of its site all dead, or the camp it stands by fallen, stop
/// it ([`site_field`]); the radio and the region's news say what it earns.
pub fn site_step(mut run: ResMut<CampaignRun>, play: Option<Res<SectorPlay>>, battle: Option<ResMut<Battle>>, inf: Option<Res<crate::systems::infantry::Infantry>>) {
    let (Some(play), Some(mut b), Some(inf)) = (play, battle, inf) else { return };
    if run.screen != ScreenMode::Shut {
        return;
    }
    let Some(band) = play.site_band else { return };
    let dead = b.bands.get(band).and_then(|x| inf.squads.get(x.squad)).is_none_or(|q| q.soldiers.iter().all(|m| !m.alive()));
    let fallen = play.site_camp.and_then(|i| play.camps.get(i)).is_some_and(|c| c.how.is_some());
    let node = run.save.camp.cur;
    if site_field(&mut run.save.camp, node, dead || fallen) {
        println!("rustline campagna: cantiere dell'Orda fermato ({}): pressione {}, il fronte perde una mossa", if dead { "genieri morti" } else { "campo caduto" }, run.save.camp.pressure);
        b.say("Radio", "Il cantiere dell'Orda è fermo: niente avamposto su questo settore, e il suo fronte perde una mossa.");
        run.save.camp.say_news("Fermato il cantiere di un avamposto dell'Orda: il fronte perde una mossa.".to_owned(), GOOD_COL);
        // by a village of the Free Peoples', their thanks (design/fazioni.md §4.2)
        let (cat, mut lines) = (run.cat.clone(), Vec::new());
        hooks::outpost_gone(&cat, &mut run.save.camp, node, &mut lines);
        for (who, what) in lines {
            b.say(&who, &what);
        }
    }
}

/// The stage's mission done stops the operation still under way on sector `node` ([`stop`]); a siege broken so
/// leaves its settlement quiet and its faction grateful ([`hooks::siege_stopped`], the radio's lines of the standing
/// in `lines`), an outpost being built stopped so is thanked for as on the stage ([`hooks::outpost_gone`]). Returns its kind, `None` with none under way there.
pub fn stop_here(cat: &Catalog, c: &mut Camp, node: usize, lines: &mut Vec<(String, String)>) -> Option<OpKind> {
    match running_at(c, node)? {
        OpKind::Siege => hooks::siege_stopped(cat, c, node, lines).map(|_| OpKind::Siege),
        // a convoy has its own objective on the stage, its truck (step G6c)
        OpKind::Prisoners | OpKind::Supply => None,
        OpKind::Fob => {
            let kind = stop(c, node);
            hooks::outpost_gone(cat, c, node, lines);
            kind
        }
        _ => stop(c, node),
    }
}

/// The convoy still under way on sector `n`, of prisoners or of supplies: its stage has the truck and its escort on
/// the main road ([`super::convoy`]).
pub fn convoy_here(c: &Camp, n: usize) -> Option<OpKind> {
    c.ops.iter().find(|o| o.node == n && !o.up && matches!(o.kind, OpKind::Prisoners | OpKind::Supply)).map(|o| o.kind)
}

/// Where a convoy of prisoners on sector `n` goes at the next move, behind the front: a sector a road away from it,
/// in its column or one behind, not played, not where the tank is or goes, not the last stand, with no operation on
/// it; the farthest behind first, then the lowest. `None` with nowhere to go: it stays.
pub fn convoy_next(c: &Camp, n: usize) -> Option<usize> {
    let col = c.nodes.get(n)?.col;
    let here = [c.cur, c.dest.unwrap_or(c.cur)];
    c.nodes
        .iter()
        .filter(|x| x.id != n && beside(c, n, x.id) && x.col <= col && !x.fin && !c.visited.contains(&x.id) && !here.contains(&x.id))
        .filter(|x| c.ops.iter().all(|o| o.node != x.id))
        .min_by_key(|x| (x.col, x.id))
        .map(|x| x.id)
}

/// Whether the Horde holds the settlement of sector `n`: taken by a siege ([`hooks::siege_fallen`]), occupied and
/// no other faction's. One a faction took from another is occupied too, but held by the taker.
pub fn horde_holds(c: &Camp, n: usize) -> bool {
    c.nodes.get(n).is_some_and(|x| x.st.as_deref() == Some("occupato") && x.faction.is_some() && x.orig == x.faction)
}

/// As a stage is left: what the next stage's Horde comes late by ([`Camp::wave_delay_s`]): the `radio_s` seconds its
/// radio post destroyed on this one earned, or `ops_relay_late_s` while a relay brought down still counts
/// ([`RELAY_LATE_KEY`], a stage fewer each time), the longer of the two; and the Free Peoples' hiding dealt for
/// ([`hooks::HIDE_KEY`]), which is spent. A stage of the rats' silence on the relays is spent too
/// ([`hooks::JAM_KEY`]).
pub fn carry_delay(cat: &Catalog, c: &mut Camp, radio_s: f64) {
    // a relay brought down still counts: its lateness and the radio post's do not add up, the longer one holds
    let relay_s = if c.q.get(RELAY_LATE_KEY).copied().unwrap_or(0) > 0 { cat.r("campaign.ops_relay_late_s").max(0.0) } else { 0.0 };
    spend(c, RELAY_LATE_KEY);
    // and a stage of the rats' silence on the relays is spent, and one of the supplies the Horde has had
    spend(c, hooks::JAM_KEY);
    spend(c, SUPPLY_KEY);
    // the merchants' toll that took the patrols in more off this stage is spent as it is left ([`toll_stage`])
    if let Some(n) = c.q.remove(TOLL_USED_KEY) {
        toll_here(c, (n - 1).max(0) as usize);
    }
    // the merchants' toll paid on this stage waits for the next stage of the great road ([`toll_here`])
    if c.q.remove(hooks::TOLL_KEY).is_some() {
        c.q.insert(TOLL_ROAD_KEY.into(), 1);
    }
    c.wave_delay_s = radio_s.max(0.0).max(relay_s) + f64::from(c.q.remove(hooks::HIDE_KEY).unwrap_or(0).max(0));
}

/// The save's mark of the merchants' toll paid (design/fazioni.md §4.3, [`hooks::TOLL_KEY`]) once its stage is left:
/// it waits for the next stage of the great road ([`toll_here`]).
pub const TOLL_ROAD_KEY: &str = "toll_road";

/// Whether the merchants' toll paid takes the Horde's patrols in more off sector `node`'s stage (step G6d): a sector
/// of the great road with the mark waiting ([`TOLL_ROAD_KEY`]), which is spent so. Its patrols are then the sector's
/// own share, without the front's reinforcement ([`patrols`]).
pub fn toll_here(c: &mut Camp, node: usize) -> bool {
    c.nodes.get(node).is_some_and(|n| n.road) && c.q.remove(TOLL_ROAD_KEY).is_some()
}

/// The save's mark of the stage the merchants' toll is working on ([`toll_stage`]): its sector, plus one. The toll
/// waiting ([`TOLL_ROAD_KEY`]) is spent only as that stage is left ([`carry_delay`]), so a stage resumed from the save
/// keeps it.
pub const TOLL_USED_KEY: &str = "toll_used";

/// Whether the merchants' toll takes the Horde's patrols in more off sector `node`'s stage as it starts, `k` the
/// sector's own share of patrols: the stage it is working on already ([`TOLL_USED_KEY`], a stage resumed), or a stage
/// of the great road with the toll waiting ([`TOLL_ROAD_KEY`]) that has patrols in more ([`patrols`]). A stage of the
/// great road without any does not spend it: it waits for one that has. The stage is marked; the toll is spent as it is
/// left ([`carry_delay`]).
pub fn toll_stage(cat: &Catalog, c: &mut Camp, node: usize, k: f64) -> bool {
    let mark = i32::try_from(node).map_or(i32::MAX, |n| n.saturating_add(1));
    let road = c.nodes.get(node).is_some_and(|n| n.road);
    let due = c.q.get(TOLL_USED_KEY) == Some(&mark) || (road && c.q.contains_key(TOLL_ROAD_KEY) && patrols(cat, c, node, k) > k);
    if due {
        c.q.insert(TOLL_USED_KEY.into(), mark);
    }
    due
}

/// One of the stages a mark of the save counts is spent; at none left the mark is gone.
fn spend(c: &mut Camp, key: &str) {
    match c.q.get(key).copied() {
        Some(k) if k > 1 => {
            c.q.insert(key.into(), k - 1);
        }
        Some(_) => {
            c.q.remove(key);
        }
        None => {}
    }
}

/// The operation still under way on sector `node`, if there is one: what the stage's mission done stops
/// (`ops_stop_mission`). One in force already is not.
pub fn running_at(c: &Camp, node: usize) -> Option<OpKind> {
    c.ops.iter().find(|o| o.node == node && !o.up).map(|o| o.kind)
}

/// Somebody tells of an operation: the one not known yet the fewest moves from sector `from` is known; a hunt on
/// our track is on us, nearer than any sector. Returns its place in the list.
pub fn reveal(c: &mut Camp, from: usize) -> Option<usize> {
    let far = |o: &Op| if o.kind == OpKind::Hunt && o.up { 0 } else { steps(c, from, o.node).unwrap_or(u32::MAX) };
    let i = (0..c.ops.len()).filter(|&i| !c.ops[i].known).min_by_key(|&i| (far(&c.ops[i]), i))?;
    c.ops[i].known = true;
    Some(i)
}

/// The known operation on sector `node`: what the region shows there. A hunt on our track is not on the sector it
/// began on any more: it follows the tank ([`hunt_sign`]).
pub fn known_at(c: &Camp, node: usize) -> Option<&Op> {
    c.ops.iter().find(|o| o.node == node && o.known && !(o.kind == OpKind::Hunt && o.up))
}

/// A known operation's sign: what it is and the moves left, or that it is in force.
pub fn label(o: &Op) -> String {
    if o.up {
        format!("{}, in atto", o.kind.name())
    } else {
        format!("{}, {} {}", o.kind.name(), o.left, if o.left == 1 { "mossa" } else { "mosse" })
    }
}

/// A known operation's sign over its sector on the region: its name in a word and the moves left, the name alone
/// once it is in force.
pub fn tag(o: &Op) -> String {
    if o.up { o.kind.short().to_owned() } else { format!("{} {}", o.kind.short(), o.left) }
}

/// The seconds the pressure takes off the Horde's clock (`ops_pressure_s` a point, §3.2).
pub fn clock_cut(cat: &Catalog, pressure: u8) -> f64 {
    cat.r("campaign.ops_pressure_s") * f64::from(pressure)
}

/// The men the pressure adds to each wave of hunters (`ops_pressure_men` a point, §3.2).
pub fn wave_more(cat: &Catalog, pressure: u8) -> f64 {
    cat.r("campaign.ops_pressure_men") * f64::from(pressure)
}

/// Whether the Horde's front is reinforced on sector `node`: a reinforcement in force there.
pub fn reinforced(c: &Camp, node: usize) -> bool {
    c.ops.iter().any(|o| o.kind == OpKind::Reinforce && o.up && o.node == node)
}

/// The patrols' share `k` of sector `node` ([`super::region::SectorSpec::patrol_k`]) as the Horde's operations leave
/// it: reinforced (§3.1), `ops_reinforce_patrols` more of it and `ops_reinforce_floor` at least.
pub fn patrols(cat: &Catalog, c: &Camp, node: usize, k: f64) -> f64 {
    if reinforced(c, node) { (k * (1.0 + cat.r("campaign.ops_reinforce_patrols"))).max(cat.r("campaign.ops_reinforce_floor")) } else { k }
}

/// The hunt on the tank's track: the one at its end and in force. One still setting off is not yet.
pub fn hunt(c: &Camp) -> Option<&Op> {
    c.ops.iter().find(|o| o.kind == OpKind::Hunt && o.up)
}

/// The name of the leader of the campaign's hunt, the one running or the next: by the campaign's seed, and another
/// after each hunt that is over.
pub fn hunt_name(c: &Camp) -> &'static str {
    HUNT_NAMES[((c.seed.wrapping_mul(0x9e37_79b9) >> 24) as usize + c.hunts as usize) % HUNT_NAMES.len()]
}

/// The seconds a hunt on our track takes off the Horde's clock (`ops_hunt_s`, §3.1), none without one.
pub fn hunt_cut(cat: &Catalog, c: &Camp) -> f64 {
    if hunt(c).is_some() { cat.r("campaign.ops_hunt_s").max(0.0) } else { 0.0 }
}

/// The save's mark of a relay brought down: the stages on which the hunters still come late for it.
pub const RELAY_LATE_KEY: &str = "relay_late_stages";

/// The save's mark of a convoy of supplies arrived: the stages on which the hunters carry more rockets
/// ([`rocket_share`]), a stage spent each time one is left ([`carry_delay`]).
pub const SUPPLY_KEY: &str = "supply_stages";

/// The share of the hunters' men who carry rockets (`horde.hunter_rpg`), `ops_supply_rpg` more of it while the
/// supplies of a convoy arrived last ([`SUPPLY_KEY`]).
pub fn rocket_share(cat: &Catalog, c: &Camp) -> f32 {
    let more = if c.q.get(SUPPLY_KEY).copied().unwrap_or(0) > 0 { cat.r("campaign.ops_supply_rpg").max(0.0) } else { 0.0 };
    (cat.r("horde.hunter_rpg") * (1.0 + more)) as f32
}

/// The radio relay on sector `n`, in force or still being set up: what that stage has under its high antenna.
pub fn relay_here(c: &Camp, n: usize) -> Option<&Op> {
    c.ops.iter().find(|o| o.kind == OpKind::Relay && o.node == n)
}

/// Whether sectors `a` and `b` are the same or have a road between them.
pub fn beside(c: &Camp, a: usize, b: usize) -> bool {
    a == b || c.nodes.get(a).is_some_and(|x| x.next.contains(&b)) || c.nodes.get(b).is_some_and(|x| x.next.contains(&a))
}

/// Whether a relay in force coordinates sector `n`: one on it or on a sector beside it, and not silenced by the
/// rats' deal ([`hooks::JAM_KEY`]).
pub fn relay_near(c: &Camp, n: usize) -> bool {
    c.q.get(hooks::JAM_KEY).copied().unwrap_or(0) <= 0 && c.ops.iter().any(|o| o.kind == OpKind::Relay && o.up && beside(c, n, o.node))
}

/// The seconds a relay in force takes off the Horde's clock on sector `n` (`ops_relay_s`, §3.1), once however many
/// relays stand round it.
pub fn relay_cut(cat: &Catalog, c: &Camp, n: usize) -> f64 {
    if relay_near(c, n) { cat.r("campaign.ops_relay_s").max(0.0) } else { 0.0 }
}

/// A known relay that weighs on sector `n`, as its SITREP says it.
pub fn relay_sign(cat: &Catalog, c: &Camp, n: usize) -> Option<String> {
    let known = c.ops.iter().any(|o| o.kind == OpKind::Relay && o.up && o.known && beside(c, n, o.node));
    (known && relay_cut(cat, c, n) > 0.0).then(|| "ponte radio vicino: l'Orda arriva prima".to_owned())
}

/// The relay of sector `n` is brought down, its post destroyed or taken: off the list, the pressure a point down,
/// and the hunters late on the next `ops_relay_late_stages` stages ([`carry_delay`]). `false` with no relay there.
pub fn relay_down(cat: &Catalog, c: &mut Camp, n: usize) -> bool {
    let Some(i) = c.ops.iter().position(|o| o.kind == OpKind::Relay && o.node == n) else { return false };
    c.ops.remove(i);
    ease(c);
    c.q.insert(RELAY_LATE_KEY.into(), cat.r("campaign.ops_relay_late_stages").round().max(0.0) as i32);
    true
}

/// On the stage of sector `n`: its radio post `down` (destroyed or taken), the relay there falls with it
/// ([`relay_down`]). Returns whether it fell now.
pub fn relay_field(cat: &Catalog, c: &mut Camp, n: usize, down: bool) -> bool {
    down && relay_down(cat, c, n)
}

/// The seconds before the Horde finds the tank on the stage of sector `n`: [`super::horde_time`] by the sector, the
/// delay the stage before earned and the pressure, less the hunt's cut ([`hunt_cut`]) and a relay's
/// ([`relay_cut`]), and with them never under `ops_clock_min_s`. The last stand keeps its own time.
pub fn stage_clock(cat: &Catalog, c: &Camp, n: usize) -> f64 {
    let node = &c.nodes[n];
    let t = super::horde_time(cat, node.fin, node.caught, c.wave_delay_s, c.pressure);
    if node.fin {
        return t;
    }
    (t - hunt_cut(cat, c) - relay_cut(cat, c, n)).max(cat.r("campaign.ops_clock_min_s").max(0.0).min(t))
}

/// The hunt's leader is dead: the hunt on our track is over, off the list, and the pressure loses a point. Returns
/// his name, `None` with no hunt on our track.
pub fn hunt_over(c: &mut Camp) -> Option<&'static str> {
    let i = c.ops.iter().position(|o| o.kind == OpKind::Hunt && o.up)?;
    let name = hunt_name(c);
    c.ops.remove(i);
    c.hunts += 1;
    ease(c);
    Some(name)
}

/// A known hunt on our track, as the region writes it over the tank's sector: its leader's name.
pub fn hunt_sign(c: &Camp) -> Option<String> {
    hunt(c).filter(|o| o.known).map(|_| format!("caccia: {}", hunt_name(c)))
}

/// What the hunt's leader on the stage brings about ([`hunt_field`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HuntTurn {
    /// One of ours has seen him: the hunt is known.
    Seen,
    /// His vehicle is destroyed: the hunt is over.
    Dead,
}

/// The hunt's leader on the stage, `boss` his name while he is there: his vehicle `fallen`, he is on the stage no
/// more and the hunt is over ([`hunt_over`]); `shown` to one of ours, a hunt not known yet is known. `None` with
/// nobody on the stage or nothing new.
pub fn hunt_field(c: &mut Camp, boss: &mut Option<String>, fallen: bool, shown: bool) -> Option<HuntTurn> {
    boss.as_ref()?;
    if fallen {
        *boss = None;
        return hunt_over(c).map(|_| HuntTurn::Dead);
    }
    let o = c.ops.iter_mut().find(|o| o.kind == OpKind::Hunt && o.up && !o.known).filter(|_| shown)?;
    o.known = true;
    Some(HuntTurn::Seen)
}

/// On the stage, while the hunt's leader is there ([`super::sector::hunt_leader`]): seen by one of ours, the hunt is
/// known and the radio says who he is; his vehicle destroyed, the hunt is over ([`hunt_field`]).
pub fn hunt_step(mut run: ResMut<CampaignRun>, play: Option<ResMut<SectorPlay>>, battle: Option<ResMut<Battle>>, fleet: Option<Res<Fleet>>, seen: Option<Res<SeenVehs>>) {
    let (Some(mut play), Some(mut b), Some(fleet)) = (play, battle, fleet) else { return };
    if run.screen != ScreenMode::Shut {
        return;
    }
    let Some(name) = play.hunt_boss.clone() else { return };
    let shown = fleet.vehs.iter().any(|v| v.title.as_deref() == Some(name.as_str()) && v.hit.alive() && seen.as_deref().is_some_and(|s| s.shows(v.d.id)));
    match hunt_field(&mut run.save.camp, &mut play.hunt_boss, fleet.fallen(&name), shown) {
        Some(HuntTurn::Dead) => {
            println!("rustline campagna: {name} è morto, la caccia al carro è finita: pressione {}", run.save.camp.pressure);
            b.say("Radio", &format!("{name} è morto: la caccia al carro è finita. Nelle prossime tappe l'Orda non arriverà più in anticipo."));
            run.save.camp.say_news(format!("Ucciso {name}: la caccia al carro è finita."), GOOD_COL);
        }
        Some(HuntTurn::Seen) => {
            println!("rustline campagna: visto {name}, il capo della caccia al carro");
            b.say("Radio", &format!("Quello è {name}: guida la caccia al carro e ci segue di tappa in tappa. Morto lui, la caccia finisce."));
            run.save.camp.say_news(format!("Scoperta un'operazione dell'Orda: caccia al carro, guidata da {name}."), NEWS_COL);
        }
        None => {}
    }
}

/// On the stage of a relay: the radio post destroyed or taken brings the relay down ([`relay_field`]); the radio and
/// the region's news say what it earns. A stage whose map has no outpost has no antenna ([`crate::world::kit::Made`]'s
/// `relay`): its radio post is no relay's, and the relay cannot be brought down there.
pub fn relay_step(mut run: ResMut<CampaignRun>, battle: Option<ResMut<Battle>>, land: Option<Res<crate::world::MapLand>>) {
    let Some(mut b) = battle else { return };
    if run.screen != ScreenMode::Shut || !land.is_some_and(|l| l.made.relay.is_some()) {
        return;
    }
    let (node, cat) = (run.save.camp.cur, run.cat.clone());
    let down = b.command.as_ref().is_some_and(|c| c.cut || c.radio_taken());
    let whole = b.command.as_ref().is_some_and(|c| c.radio_taken() && !c.cut);
    if relay_field(&cat, &mut run.save.camp, node, down) {
        let (late, stages) = (cat.r("campaign.ops_relay_late_s"), cat.r("campaign.ops_relay_late_stages").round() as u32);
        println!("rustline campagna: ponte radio dell'Orda abbattuto: pressione {}, cacciatori in ritardo di {late:.0} s per {stages} tappe", run.save.camp.pressure);
        b.say("Radio", &format!("Il ponte radio dell'Orda tace: per le prossime {stages} tappe i cacciatori arriveranno {late:.0} secondi più tardi."));
        run.save.camp.say_news(format!("Abbattuto il ponte radio dell'Orda: cacciatori in ritardo per {stages} tappe."), GOOD_COL);
        // taken whole, what the army wants (design/fazioni.md §4.2)
        let mut lines = Vec::new();
        hooks::relay_whole(&cat, &mut run.save.camp, whole, &mut lines);
        for (who, what) in lines {
            b.say(&who, &what);
        }
    }
}

/// What the stage being played has already told of the Horde's operations.
#[derive(Default)]
pub struct Told {
    /// The sector it is about.
    node: Option<usize>,
    /// Its radio post taken, the bands taken and its prisoners freed are dealt with.
    radio: bool,
    /// See `radio`.
    taken: usize,
    /// See `radio`.
    freed: bool,
}

/// On the stage: the Horde's radio post taken whole, a band taken after it surrendered and the prisoners freed each
/// tell of one operation, the nearest not known yet ([`reveal`]); the radio says which and where.
pub fn field_step(mut run: ResMut<CampaignRun>, battle: Option<ResMut<Battle>>, mut told: Local<Told>) {
    let Some(mut b) = battle else { return };
    if run.screen != ScreenMode::Shut {
        return;
    }
    let node = run.save.camp.cur;
    if told.node != Some(node) {
        *told = Told { node: Some(node), ..Default::default() };
    }
    let mut who: Vec<&str> = Vec::new();
    if !told.radio && b.command.as_ref().is_some_and(|c| c.radio_taken()) {
        told.radio = true;
        who.push("Dalle carte del posto radio");
    }
    while told.taken < b.taken.len() {
        told.taken += 1;
        who.push("La banda arresa parla");
    }
    if !told.freed && b.prison.as_ref().is_some_and(|p| p.end == Some(PrisonEnd::Freed)) {
        told.freed = true;
        who.push("I prigionieri liberati raccontano");
    }
    for w in who {
        let Some(i) = reveal(&mut run.save.camp, node) else { break };
        let (place, what) = (run.save.camp.region_name(&run.cat, run.save.camp.ops[i].node), label(&run.save.camp.ops[i]));
        let line = format!("{w}: operazione dell'Orda verso {place}: {what}. È segnata sulla carta.");
        println!("rustline campagna: {line}");
        b.say("Radio", &line);
        // and the region's news of this move say it again once the stage is left
        run.save.camp.say_news(format!("Scoperta un'operazione dell'Orda verso {place}: {what}."), NEWS_COL);
    }
}
