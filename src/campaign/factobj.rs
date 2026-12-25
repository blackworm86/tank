//! The factions' objectives on the stage (design/fazioni.md §4.1, step F2): what a faction asks of the tank, among the
//! stage's unlockable objectives of the general ([`super::hidden`], design/ia-generale.md §4.2). Each stands in that
//! list as a [`Kind::Faction`], with its three states (hidden, a rumour, found): the general's seven ways find it as
//! they find the others, and this module says how it begins, how it ends and what it pays.
//!
//! - **Borgo sotto attacco** (the Free Peoples' village): the Horde raids it `fobj_raid_at_s` seconds in, or as soon as
//!   the tank comes within `fobj_raid_near_m`. With the tank there, the raid driven off (its band down, or the
//!   village held `raid_hold_s`) pays standing, a recruit and our wounded tended; left alone the village falls into
//!   crisis.
//! - **Il posto di blocco** (the deserters): pay the toll, break through, or strike a deal: a band of their veterans
//!   goes at the nearest structure of the Horde's with the tank.
//! - **Il santuario** (the cult): a system of the tank's given to the pyre, for standing and a power for a squad (the
//!   powers themselves come with step F6: the gift is kept in the save). Passed by, the cult lies in wait by the way
//!   out.
//! - **Il relitto conteso** (the cult or the rats, in their sector): a prototype in a wreck. Taken intact to the rats,
//!   an energy weapon at a friend's price; burnt on the cult's pyre, a power. The other faction takes it ill.
//! - **La pattuglia dispersa** (the army): one of its squads cut off far up the stage. Reached before the hunters, it
//!   comes along as a veteran squad of ours; once they are in, it is lost.
//! - **Il disertore ricercato** (the army): a deserter among our men handed to the army's patrol, for its standing and
//!   supplies; the deserters do not forgive it.
//!
//! The rules are pure ([`offers`], [`first_state`], [`raid_end`], [`pays`], [`act_of`]): tests/faction_objectives.rs.

use bevy::prelude::*;

pub mod hooks;

use super::{
    CampaignRun, ScreenMode,
    catalog::Catalog,
    dice::Dice,
    economy::Scrap,
    encounters::{Encounters, Stance, faction_attack, join, militia, stance},
    factions::add_rep,
    gifts::Gift,
    hidden::{Hid, HiddenObjs, Kind, State},
    intel::Intel,
    ops,
    sector::{SectorPlay, along, horde_band, ours_at, warlord_kind, wave_start, wave_tier},
    squads::SquadLink,
    storylets::Npc,
    territory::set_settle,
};
use crate::{
    config::GameConfig,
    horde::trades::squad_kinds,
    systems::{
        combat::Battle,
        command::wind,
        infantry::{Infantry, OrderKind, Posture, Side},
        loadout::{Catalog as LCatalog, Loadout},
        mission::{Mission, Outcome},
        tank::Tank,
    },
    world::VoxelMap,
};

/// What a faction's objective is (design/fazioni.md §4.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FKind {
    /// The Free Peoples' village raided by the Horde.
    Raid,
    /// The deserters' checkpoint: the toll, the fight or the deal.
    Checkpoint,
    /// The cult's shrine: a system for the pyre.
    Shrine,
    /// A prototype in a wreck, wanted whole by the rats and burnt by the cult.
    Relic,
    /// The army's squad cut off, to reach before the hunters.
    Patrol,
    /// A deserter among our men, wanted by the army.
    Wanted,
    /// The Merchants' caravan to see out of the stage, the Horde in wait for it ([`super::caravan::escort`]).
    Escort,
}

impl FKind {
    /// Its name in the list under the minimap.
    pub fn name(self) -> &'static str {
        match self {
            FKind::Raid => "Borgo sotto attacco",
            FKind::Checkpoint => "Il posto di blocco",
            FKind::Shrine => "Il santuario",
            FKind::Relic => "Il relitto conteso",
            FKind::Patrol => "La pattuglia dispersa",
            FKind::Wanted => "Il disertore ricercato",
            FKind::Escort => "Scorta alla carovana",
        }
    }

    /// What it gives, in the list.
    pub fn prize(self) -> &'static str {
        match self {
            FKind::Raid => "reputazione, una recluta, cure",
            FKind::Checkpoint => "il passaggio, o i loro veterani contro l'Orda",
            FKind::Shrine => "un potere per una squadra, reputazione",
            FKind::Relic => "ai Ratti un'arma a energia scontata, al Culto un potere",
            FKind::Patrol => "una squadra veterana fino al campo",
            FKind::Wanted => "reputazione con l'Esercito, rifornimenti",
            FKind::Escort => "rottami, sconto dai Mercanti, notizie sull'Orda",
        }
    }
}

/// What the stage holds that the factions' objectives need: who holds the sector and whether its settlement stands
/// on the field, a wreck to hide a prototype in, the army's patrol on the road and its standing, a deserter among our
/// men, the last stand, and a roll of the dice (0-1) for the lost patrol.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    /// The faction holding the sector.
    pub holder: Option<String>,
    /// Its settlement stands on the field.
    pub settled: bool,
    /// See [`Stage`].
    pub wreck: bool,
    /// See [`Stage`].
    pub army_patrol: bool,
    /// The army is hostile to the tank.
    pub army_hostile: bool,
    /// See [`Stage`].
    pub deserter: bool,
    /// See [`Stage`].
    pub fin: bool,
    /// See [`Stage`].
    pub roll: f64,
    /// A siege of the Horde's under way on the sector (design/ia-generale.md §3.1, step G6d): the settlement is
    /// attacked already, so no raid on it is offered.
    pub siege: bool,
}

/// The factions' objectives stage `s` offers, the faction each is of: the holder's own first (the village, the
/// checkpoint, the shrine; the relic in the cult's or the rats' sector with a wreck), then the deserter wanted by the
/// army's patrol, then the lost patrol (`fobj_patrol_p` of the stages). At most `obj_fac_max` a stage,
/// `obj_fac_max_home` in a sector of a faction with its settlement. None at the last stand.
pub fn offers(cat: &Catalog, s: &Stage) -> Vec<(FKind, String)> {
    if s.fin {
        return Vec::new();
    }
    let home = s.holder.as_deref().filter(|_| s.settled);
    let mut v: Vec<(FKind, String)> = Vec::new();
    match home {
        Some("coloni") if !s.siege => v.push((FKind::Raid, "coloni".into())),
        Some("disertori") => v.push((FKind::Checkpoint, "disertori".into())),
        Some("culto") => v.push((FKind::Shrine, "culto".into())),
        _ => {}
    }
    if let Some(f @ ("culto" | "ratti")) = home
        && s.wreck
    {
        v.push((FKind::Relic, f.into()));
    }
    if s.army_patrol && s.deserter {
        v.push((FKind::Wanted, "esercito".into()));
    }
    if !s.army_hostile && s.roll < cat.r("factions.fobj_patrol_p") {
        v.push((FKind::Patrol, "esercito".into()));
    }
    let max = cat.r(if home.is_some() { "factions.obj_fac_max_home" } else { "factions.obj_fac_max" }).round().max(0.0) as usize;
    v.truncate(max);
    v
}

/// Where a faction's objective stands at the stage's start (§4.1 «Si sblocca»): the village found if it is in crisis
/// already, else a rumour on the radio; the checkpoint found, it is on the road; the shrine hidden till it is seen or
/// talked to; the relic and the lost patrol a rumour (a scout, the army's radio); the deserter wanted found, the
/// patrol asks for him.
pub fn first_state(kind: FKind, settle_st: Option<&str>) -> State {
    match kind {
        FKind::Raid if settle_st == Some("crisi") => State::Found,
        FKind::Raid | FKind::Relic | FKind::Patrol => State::Rumour,
        FKind::Checkpoint | FKind::Wanted | FKind::Escort => State::Found,
        FKind::Shrine => State::Hidden,
    }
}

/// How the raid on the village ends (§4.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaidEnd {
    /// Driven off with the tank there: it pays.
    Repelled,
    /// Driven off by the militia alone: nothing paid, nothing lost.
    Held,
    /// The militia down, or the tank never there while the raid lasted: the village falls into crisis.
    Fallen,
}

/// The raid `held_s` seconds on (`hold_s` to hold it): its band down or not, the militia standing or not, the tank
/// come within reach while it lasted or not. `None` while it goes on.
pub fn raid_end(held_s: f32, hold_s: f32, band_down: bool, militia_up: bool, came: bool) -> Option<RaidEnd> {
    if !militia_up {
        return Some(RaidEnd::Fallen);
    }
    match (band_down, held_s >= hold_s, came) {
        (true, _, true) | (false, true, true) => Some(RaidEnd::Repelled),
        (true, _, false) => Some(RaidEnd::Held),
        (false, true, false) => Some(RaidEnd::Fallen),
        (false, false, _) => None,
    }
}

/// How a faction's objective was done, for what it pays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// The village driven off, the patrol reached, the shrine given its system, the deserter handed over.
    Won,
    /// The deal at the checkpoint.
    Deal,
    /// The toll paid at the checkpoint, or its men beaten.
    Passed,
    /// The prototype taken intact to the rats.
    ToRats,
    /// The prototype burnt on the cult's pyre.
    Burnt,
}

/// What a faction's objective pays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pay {
    /// Standing with a faction: the faction, the change, whether a third goes to its friends and against its foes.
    Rep(String, i32, bool),
    /// Recruits who join.
    Recruits(u32),
    /// Our wounded tended.
    Heal,
    /// Scrap.
    Scrap(i64),
    /// A power of the cult's for a squad (kept in the save till step F6 makes it usable).
    Power,
    /// An energy weapon at a friend's price at the rats' (kept in the save).
    Discount,
    /// The cut-off squad comes along, a veteran one of ours.
    Join,
    /// A band of the deserters' veterans goes at the Horde with the tank.
    Band,
    /// The Merchants' prices lower for these stages, the one being played apart ([`hooks::escort_paid`]).
    Cheaper(i32),
    /// What the Merchants know of the Horde ([`hooks::news_told`]).
    News,
}

/// The village of sector `n` did not hold against the raid: it falls into crisis, unless a siege has given it to the
/// Horde meanwhile (`ops::horde_holds`), whose it stays. Returns what the radio says.
pub fn raid_lost(c: &mut super::region::Camp, n: usize) -> &'static str {
    if ops::horde_holds(c, n) {
        return "Il borgo non ha retto: ora è dell'Orda.";
    }
    let why = format!("{} non ha retto alla razzia dell'Orda: ora e' in crisi.", super::territory::place_name(&c.nodes[n]));
    set_settle(c, n, "crisi", Some(why));
    "Il borgo non ha retto: ora è in crisi."
}

/// What `kind` done `how` pays, from the shipped numbers (`factions.fobj_*`).
pub fn pays(cat: &Catalog, kind: FKind, how: How) -> Vec<Pay> {
    let n = |k: &str| cat.r(&format!("factions.{k}")).round() as i32;
    match (kind, how) {
        (FKind::Raid, How::Won) => vec![Pay::Rep("coloni".into(), n("fobj_raid_rep"), true), Pay::Recruits(n("fobj_raid_recruits").max(0) as u32), Pay::Heal],
        (FKind::Checkpoint, How::Deal) => vec![Pay::Band],
        (FKind::Shrine, How::Won) => vec![Pay::Rep("culto".into(), n("fobj_shrine_rep"), true), Pay::Rep("ratti".into(), n("fobj_shrine_rats"), false), Pay::Power],
        (FKind::Relic, How::ToRats) => vec![Pay::Rep("ratti".into(), n("fobj_relic_rep"), true), Pay::Rep("culto".into(), n("fobj_relic_other"), false), Pay::Discount],
        (FKind::Relic, How::Burnt) => vec![Pay::Rep("culto".into(), n("fobj_relic_rep"), true), Pay::Rep("ratti".into(), n("fobj_relic_other"), false), Pay::Power],
        (FKind::Patrol, How::Won) => vec![Pay::Join],
        (FKind::Wanted, How::Won) => vec![Pay::Rep("esercito".into(), n("fobj_wanted_rep"), true), Pay::Rep("disertori".into(), n("fobj_wanted_dis"), false), Pay::Scrap(i64::from(n("fobj_wanted_scrap")))],
        (FKind::Escort, How::Won) => vec![Pay::Scrap(i64::from(n("escort_scrap"))), Pay::Cheaper(n("escort_disc_stages")), Pay::News],
        _ => Vec::new(),
    }
}

/// What a scheda's choice tells this module (the `obiettivo` effect, design/fazioni.md §4.1): the deal at the
/// checkpoint, a system to the pyre, the prototype to the rats or to the pyre, the deserter handed over.
pub fn act_of(id: &str) -> Option<(FKind, How)> {
    match id {
        "patto" => Some((FKind::Checkpoint, How::Deal)),
        "pira" => Some((FKind::Shrine, How::Won)),
        "proto_ratti" => Some((FKind::Relic, How::ToRats)),
        "proto_pira" => Some((FKind::Relic, How::Burnt)),
        "ricercato" => Some((FKind::Wanted, How::Won)),
        "scorta_salva" => Some((FKind::Escort, How::Won)),
        _ => None,
    }
}

/// The deals to slow the Horde offered in the settlements' windows (design/fazioni.md §4.3, thread 6 of step F3): the
/// deserters' sabotage, the Free Peoples' hiding, the rats' silence on the radio relays and the merchants' toll.
pub const DEALS: [hooks::Deal; 4] = [hooks::Deal::Sabotage, hooks::Deal::Hide, hooks::Deal::Jam, hooks::Deal::Toll];

/// The deal a scheda's choice makes (the `obiettivo` effect with an `accordo_` id).
pub fn deal_of(id: &str) -> Option<hooks::Deal> {
    match id {
        "accordo_sabotaggio" => Some(hooks::Deal::Sabotage),
        "accordo_nascondiglio" => Some(hooks::Deal::Hide),
        "accordo_silenzio" => Some(hooks::Deal::Jam),
        "accordo_pedaggio" => Some(hooks::Deal::Toll),
        _ => None,
    }
}

/// What the factions tell at their settlements (design/fazioni.md §4.2, §4.3): the deserters the hunt's leader, the
/// merchants their news of the Horde.
pub const TIPS: [hooks::Tip; 2] = [hooks::Tip::Leader, hooks::Tip::News];

/// What a scheda's choice asks to be told (the `obiettivo` effect with a `sapere_` id).
pub fn tip_of(id: &str) -> Option<hooks::Tip> {
    match id {
        "sapere_capo" => Some(hooks::Tip::Leader),
        "sapere_notizie" => Some(hooks::Tip::News),
        _ => None,
    }
}

/// The mark a settlement's people get while `t` can be told there ([`hooks::tip_open`]).
pub fn tip_mark(t: hooks::Tip) -> &'static str {
    match t {
        hooks::Tip::Leader => "fo_capo",
        hooks::Tip::News => "fo_notizie",
    }
}

/// The mark a settlement's people get while deal `d` can be made there ([`hooks::deal_open`]).
pub fn deal_mark(d: hooks::Deal) -> &'static str {
    match d {
        hooks::Deal::Sabotage => "fo_sabotaggio",
        hooks::Deal::Hide => "fo_nascondiglio",
        hooks::Deal::Jam => "fo_silenzio",
        hooks::Deal::Toll => "fo_pedaggio",
    }
}

/// The mark a settlement's people get while a choice of an objective is open there (the schede's `fatto`).
pub fn mark_of(kind: FKind) -> &'static str {
    match kind {
        FKind::Checkpoint => "fo_patto",
        FKind::Shrine => "fo_pira",
        FKind::Relic => "fo_proto",
        FKind::Wanted => "fo_dis",
        FKind::Raid | FKind::Patrol | FKind::Escort => "",
    }
}

/// A squad of ours is a deserter's (the road's «Disertori dell'Orda», the checkpoint's veterans).
pub fn deserters(name: &str) -> bool {
    name.starts_with("Disertori") || name.starts_with("Veterani della 4")
}

/// One faction's objective on the stage.
#[derive(Clone, Debug)]
pub struct FObj {
    /// What it is.
    pub kind: FKind,
    /// Whose.
    pub fac: String,
    /// Where, metres.
    pub at: Vec2,
    /// Its place in the general's list ([`HiddenObjs::list`]).
    pub hid: usize,
    /// The people it is talked over with ([`Encounters::npcs`]).
    pub npc: Option<usize>,
    /// The raid's start (fight seconds).
    pub t0: Option<f32>,
    /// The raid's band of the Horde's ([`Battle::bands`]), or the deal's veterans' squad.
    pub band: Option<usize>,
    /// The tank came near while the raid lasted.
    pub came: bool,
    /// The cut-off squad, or the army's patrol asking for the deserter.
    pub squad: Option<usize>,
    /// The wreck the prototype is in ([`Intel::wrecks`]).
    pub wreck: Option<usize>,
    /// The prototype is aboard.
    pub carried: bool,
    /// Over: done, lost or ignored.
    pub over: bool,
}

impl FObj {
    fn new(kind: FKind, fac: &str, at: Vec2, hid: usize) -> Self {
        Self { kind, fac: fac.into(), at, hid, npc: None, t0: None, band: None, came: false, squad: None, wreck: None, carried: false, over: false }
    }
}

/// The stage's factions' objectives.
#[derive(Resource, Clone, Debug, Default)]
pub struct FacObjs {
    /// See the type.
    pub list: Vec<FObj>,
    /// They are placed.
    pub ready: bool,
}

/// Whether the stage has room for one more objective of a faction's: `obj_fac_max` of them, `obj_fac_max_home` with the
/// settlement of the sector's faction `holder` on the field.
pub fn has_room(cat: &Catalog, fo: &FacObjs, enc: &Encounters, holder: Option<&str>) -> bool {
    let home = holder.is_some_and(|f| enc.npcs.iter().any(|p| p.settle && p.fac.as_deref() == Some(f)) && enc.militia.iter().any(|(_, g)| g == f));
    (fo.list.len() as f64) < cat.r(if home { "factions.obj_fac_max_home" } else { "factions.obj_fac_max" }).round()
}

/// The escort of the caravan joins the stage's objectives, found, its mark at the market `at`, in a sector of column
/// `col`: in the general's list its last one (the camps go last) gives way if the list is full.
pub fn join_escort(cat: &Catalog, hid: &mut HiddenObjs, fo: &mut FacObjs, at: Vec2, col: u8) {
    let n = super::hidden::count(cat, super::sector::sector_tier(col));
    if hid.list.len() >= n && hid.list.last().is_some_and(|h| h.kind != Kind::Faction) {
        hid.list.pop();
    }
    let kind = FKind::Escort;
    let mut h = Hid::new(Kind::Faction, at, kind.name(), kind.prize(), fo.list.len());
    h.state = first_state(kind, None);
    hid.list.push(h);
    fo.list.push(FObj::new(kind, super::caravan::MERCHANTS, at, hid.list.len() - 1));
}

/// The seed of the factions' objectives' dice, beside the sector's.
const ROLL: u32 = 0x0fac_0b15;

/// The parts of the stage the factions' objectives move.
type Field<'w> = (Option<Res<'w, VoxelMap>>, Option<Res<'w, Mission>>, Option<ResMut<'w, Battle>>, Option<ResMut<'w, Infantry>>);

/// Once the general's objectives are picked and the sector's people placed: the factions' objectives the stage offers
/// ([`offers`]) join the general's list, each in place of its last (the camps) when the list is full; the lost patrol
/// is placed, the army's patrol made someone to talk to.
#[allow(clippy::too_many_arguments)]
pub fn setup(
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    intel: Res<Intel>,
    mut enc: ResMut<Encounters>,
    mut hid: ResMut<HiddenObjs>,
    mut fo: ResMut<FacObjs>,
    (map, mission, battle, inf): Field,
    tanks: Query<&Tank>,
) {
    let (Some(map), Some(m), Some(mut b), Some(mut inf)) = (map, mission, battle, inf) else { return };
    if fo.ready || !hid.ready || !enc.ready || !play.ready {
        return;
    }
    fo.ready = true;
    let cat = &run.cat;
    let node = &run.camp().nodes[run.camp().cur];
    let start = tanks.single().map_or(Vec2::ZERO, |t| t.pos);
    let mut dice = Dice::new(run.save.sector_seed() as u32 ^ ROLL);
    let holder = node.faction.clone();
    let settler = enc.npcs.iter().position(|p| p.settle && p.fac == holder);
    // the prototype's wreck: one the general's list has not, the farthest from the start
    let used: Vec<usize> = hid.list.iter().filter(|h| h.kind == Kind::Wreck).map(|h| h.link).collect();
    let far = |free: bool| (0..intel.wrecks.len()).filter(|i| !free || !used.contains(i)).max_by(|&a, &c| intel.wrecks[a].at.distance(start).total_cmp(&intel.wrecks[c].at.distance(start)));
    // (the prototype the region told of is always there, in a wreck of the general's list if there is no other)
    let told = super::gifts::offers(cat, run.camp(), run.camp().cur).contains(&Gift::Training).then(|| Gift::Training.kind(run.camp()));
    let wreck = far(true).or_else(|| told.and_then(|_| far(false)));
    let patrol = enc.militia.iter().find(|(s, f)| f == "esercito" && inf.squads.get(*s).is_some_and(|q| q.side == Side::Player)).map(|x| x.0);
    let deserter = inf.squads.iter().any(|q| q.side == Side::Player && !q.ward && deserters(&q.name) && q.soldiers.iter().any(|x| x.alive()));
    let st = Stage {
        holder: holder.clone(),
        settled: settler.is_some() && enc.militia.iter().any(|(_, f)| Some(f) == holder.as_ref()),
        wreck: wreck.is_some(),
        army_patrol: patrol.is_some(),
        army_hostile: stance(cat, run.camp(), "esercito") == Stance::Hostile,
        deserter,
        fin: node.fin,
        roll: dice.next(),
        siege: super::ops::running_at(run.camp(), run.camp().cur) == Some(super::ops::OpKind::Siege),
    };
    let want = offers(cat, &st);
    if want.is_empty() {
        return;
    }
    let n = super::hidden::count(cat, super::sector::sector_tier(node.col));
    let zone = cat.r("campaign.obj_zone_m") as f32;
    for (kind, f) in want {
        let at = match kind {
            FKind::Raid | FKind::Checkpoint | FKind::Shrine => settler.map(|i| enc.npcs[i].at),
            FKind::Relic => wreck.map(|w| intel.wrecks[w].at),
            FKind::Wanted => patrol.and_then(|s| inf.squads[s].soldiers.first()).map(|x| x.pos),
            // (the caravan's own: super::caravan::escort)
            FKind::Escort => None,
            FKind::Patrol => Some(along(start, m.exit, 0.82, if dice.next() < 0.5 { 16.0 } else { -16.0 }, map.side_m())),
        };
        let Some(at) = at else { continue };
        // room in the general's list: its last one (the camps go last) gives way
        if hid.list.len() >= n && hid.list.last().is_some_and(|h| h.kind != Kind::Faction) {
            hid.list.pop();
        }
        // the Rats' special training for the prototype, once a campaign (super::gifts)
        let prize = match told.filter(|_| kind == FKind::Relic) {
            Some(k) => format!("ai Ratti: {}; al Culto: un potere", Gift::Training.prize(k)),
            None => kind.prize().to_owned(),
        };
        let mut h = Hid::new(Kind::Faction, at, kind.name(), &prize, fo.list.len());
        h.state = first_state(kind, node.st.as_deref());
        let (a, r) = (dice.next() as f32 * std::f32::consts::TAU, dice.next() as f32 * zone * 0.3);
        h.zone = at + Vec2::from_angle(a) * r;
        hid.list.push(h);
        let mut o = FObj::new(kind, &f, at, hid.list.len() - 1);
        match kind {
            FKind::Escort => {}
            FKind::Raid | FKind::Checkpoint | FKind::Shrine | FKind::Relic => o.npc = settler,
            FKind::Wanted => {
                o.squad = patrol;
                enc.npcs.push(Npc { at, scheda: Some("esercito_ricercato".into()), fac: Some("esercito".into()), kind: "rifle".into(), n: 0, marks: [mark_of(kind).to_owned()].into(), ..Npc::default() });
                o.npc = Some(enc.npcs.len() - 1);
            }
            FKind::Patrol => {
                // one squad of the army's, standing where it was cut off (our models: the army wears ours)
                let (squads, _, _) = militia(&cfg, cat, &mut inf, &map, &mut b, "esercito", at, 0, Stance::Friend, None);
                o.squad = squads.first().copied();
                enc.militia.extend(squads.into_iter().map(|s| (s, "esercito".to_owned())));
            }
        }
        if kind == FKind::Relic {
            o.wreck = wreck;
        }
        if kind == FKind::Checkpoint {
            set_mark(&mut enc, settler, mark_of(kind), true);
        }
        match hid.list[o.hid].state {
            State::Found => b.say("Radio", &format!("Obiettivo: {} ({prize}).", kind.name())),
            State::Rumour => b.say("Radio", &rumour_line(cat, kind, &f)),
            _ => {}
        }
        println!("rustline campagna: obiettivo di fazione, {} ({f}) a {:.0} {:.0}, {:?}", kind.name(), at.x, at.y, hid.list[o.hid].state);
        fo.list.push(o);
    }
}

/// The radio's line for a faction's objective that starts as a rumour.
fn rumour_line(cat: &Catalog, kind: FKind, f: &str) -> String {
    let who = cat.t(&format!("faction.{f}.short"));
    match kind {
        FKind::Raid => format!("{who}: «L'Orda gira attorno al borgo. Se passate di qua, ci serve aiuto.»"),
        FKind::Relic => format!("{who}: «C'è un relitto con dentro qualcosa di antico, da queste parti.» Guarda la mappa."),
        FKind::Patrol => format!("{who}: «Una nostra squadra è tagliata fuori, più avanti. Raggiungetela prima dei cacciatori.»"),
        _ => format!("Una voce: {}.", kind.name()),
    }
}

/// Each frame of the stage: the raid on the village starts and ends, the checkpoint's toll or fight, the prototype
/// taken aboard, the patrol reached or lost, the cult's ambush for the shrine passed by; what the schede's choices
/// told ([`Encounters::acts`]); what is done pays and is done in the general's list.
#[allow(clippy::too_many_arguments)]
pub fn step(
    cfg: Res<GameConfig>,
    mut run: ResMut<CampaignRun>,
    mut enc: ResMut<Encounters>,
    mut hid: ResMut<HiddenObjs>,
    mut fo: ResMut<FacObjs>,
    mut scrap: ResMut<Scrap>,
    (map, mission, battle, inf): Field,
    mut link: ResMut<SquadLink>,
    (intel, play, land): (Res<Intel>, Res<SectorPlay>, Option<Res<crate::world::MapLand>>),
    (mut lo, lcat): (Option<ResMut<Loadout>>, Option<Res<LCatalog>>),
    tanks: Query<&Tank>,
) {
    let (Some(map), Some(m), Some(mut b), Some(mut inf)) = (map, mission, battle, inf) else { return };
    if !fo.ready || run.screen != ScreenMode::Shut || m.outcome != Outcome::Playing {
        return;
    }
    let Ok(tank) = tanks.single().map(|t| t.pos) else { return };
    let cat = run.cat.clone();
    let r = |k: &str| cat.r(&format!("factions.{k}")) as f32;
    let acts: Vec<String> = std::mem::take(&mut enc.acts);
    // the deals (§4.3): open at the settlement of the faction that makes them while it is willing and has something
    // to work on (the Free Peoples' hiding while the hunters are still to come); made, they work at once
    for d in DEALS {
        let open = hooks::deal_open(&cat, run.camp(), d) && (d != hooks::Deal::Hide || run.horde_t > 0.0);
        for i in 0..enc.npcs.len() {
            if enc.npcs[i].settle && enc.npcs[i].fac.as_deref() == Some(d.faction()) {
                set_mark(&mut enc, Some(i), deal_mark(d), open);
            }
        }
    }
    // a super specialist earned and not picked yet: asked for again at any settlement of the Rats' (super::gifts)
    for g in [Gift::Training, Gift::Man] {
        let open = super::gifts::at(run.camp(), g) == super::gifts::At::Waiting;
        for i in 0..enc.npcs.len() {
            if enc.npcs[i].settle && enc.npcs[i].fac.as_deref() == Some(super::gifts::RATS) {
                set_mark(&mut enc, Some(i), g.mark(), open);
            }
        }
    }
    if let Some(g) = acts.iter().find_map(|a| Gift::of_act(a)) {
        enc.ask = Some(g);
    }
    // what they tell: the hunt's leader while he is still to come in, with the stage's first wave; the operations not
    // known yet
    let wave_ahead = play.wave_n == 0;
    for t in TIPS {
        let open = hooks::tip_open(&cat, run.camp(), t, wave_ahead);
        for i in 0..enc.npcs.len() {
            if (enc.npcs[i].settle || enc.npcs[i].shop) && enc.npcs[i].fac.as_deref() == Some(t.faction()) {
                set_mark(&mut enc, Some(i), tip_mark(t), open);
            }
        }
    }
    // where the leader told of would come in, were it now: by the road's end the waves come from
    let entry = || {
        let road: Vec<Vec2> = land.as_ref().map_or(Vec::new(), |l| l.roads.main.iter().map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5)).collect());
        wave_start(map.side_m(), &road, m.exit, &[], b.t, &cfg.ai.perception, &ours_at(&inf, tank)).0
    };
    if enc.leader_at.is_some() {
        enc.leader_at = (wave_ahead && ops::hunt(run.camp()).is_some()).then(entry);
    }
    let told_at = acts.iter().any(|a| tip_of(a) == Some(hooks::Tip::Leader)).then(entry);
    for t in acts.iter().filter_map(|a| tip_of(a)) {
        let who = cat.t(&format!("faction.{}.short", t.faction()));
        match t {
            hooks::Tip::Leader => {
                let (Some(at), Some(name)) = (told_at, hooks::leader_told(&mut run.save.camp)) else { continue };
                let veh = cat.t(&format!("unit.{}.name", warlord_kind(wave_tier(&cat, run.camp().nodes[run.save.node].col, 1)))).to_lowercase();
                let side = wind(Vec2::splat(map.side_m() * 0.5), at);
                enc.leader_at = Some(at);
                b.say(&who, &format!("Vi dà la caccia {name}. Mezzo: {veh}, con due moto. Arriva con la prima ondata, da {side}: ve lo segniamo sulla mappa."));
                println!("rustline campagna: i Disertori raccontano il capo della caccia: {name}, {veh}, da {side} ({at:.0})");
            }
            hooks::Tip::News => {
                let here = run.save.node;
                if let Some((place, what)) = hooks::news_told(&cat, &mut run.save.camp, here) {
                    b.say(&who, &format!("L'Orda verso {place}: {what}. È segnata sulla carta."));
                    println!("rustline campagna: i Mercanti vendono una notizia: {what} verso {place}");
                }
            }
        }
    }
    for d in acts.iter().filter_map(|a| deal_of(a)) {
        let who = cat.t(&format!("faction.{}.short", d.faction()));
        match d {
            hooks::Deal::Sabotage => {
                let here = run.save.node;
                let ops_before = run.save.camp.ops.clone();
                if let Some(n) = hooks::deal_made(&cat, &mut run.save.camp, d, here) {
                    let what = ops_before.iter().find(|o| o.node == n).map_or_else(String::new, |o| o.kind.name().to_owned());
                    let place = run.save.camp.region_name(&cat, n);
                    b.say(&who, &format!("Fatto: {what} verso {place} non andrà in porto. L'Orda perde la presa."));
                    println!("rustline campagna: accordo, i Disertori sabotano {what} sul settore {n}: pressione {}", run.save.camp.pressure);
                }
            }
            // their stage: the hunters come `hide_s` later (design/fazioni.md §4.3: «nella loro tappa»)
            hooks::Deal::Hide => {
                run.horde_t += cat.r("factions.hide_s");
                b.say(&who, "Cancelliamo le vostre tracce: i cacciatori ci metteranno di più a trovarvi.");
                println!("rustline campagna: accordo, i Popoli Liberi nascondono il carro: orologio dell'Orda {:.0} s", run.horde_t);
            }
            // the next stage: its clock is set without the relays (this one's is set already)
            hooks::Deal::Jam => {
                let here = run.save.node;
                hooks::deal_made(&cat, &mut run.save.camp, d, here);
                b.say(&who, "Disturbiamo le loro frequenze: nella prossima tappa il ponte radio dell'Orda non chiamerà nessuno.");
                println!("rustline campagna: accordo, i Ratti zittiscono i ponti radio: {:?} tappe", run.save.camp.q.get(hooks::JAM_KEY));
            }
            // the next stage of the great road, whenever it comes (`ops::toll_here`)
            hooks::Deal::Toll => {
                let here = run.save.node;
                hooks::deal_made(&cat, &mut run.save.camp, d, here);
                b.say(&who, "Paghiamo noi l'Orda: alla prima tappa della strada grande con pattuglie in più, quelle guarderanno altrove.");
                println!("rustline campagna: accordo, i Mercanti pagano il pedaggio: {} = {:?}", hooks::TOLL_KEY, run.save.camp.q.get(hooks::TOLL_KEY));
            }
        }
    }
    if fo.list.is_empty() {
        return;
    }
    let mut done: Vec<(usize, How)> = Vec::new();
    let mut lost: Vec<(usize, &'static str)> = Vec::new();
    for k in 0..fo.list.len() {
        let o = fo.list[k].clone();
        if o.over {
            continue;
        }
        match o.kind {
            FKind::Raid => {
                let Some(t0) = o.t0 else {
                    if b.t >= r("fobj_raid_at_s") || tank.distance(o.at) <= r("fobj_raid_near_m") {
                        // the raid: from `fobj_raid_from_m` off, at the village, of the sector's kinds
                        let col = run.save.camp.nodes[run.save.node].col;
                        let men = (r("fobj_raid_men") + f32::from(col) * r("fobj_raid_men_col")).round().max(1.0) as usize;
                        let tier = (1 + (col >> 1)).min(3);
                        let mut dice = Dice::new(run.save.sector_seed() as u32 ^ ROLL ^ 0x7a1d);
                        let a = dice.next() as f32 * std::f32::consts::TAU;
                        let from = (o.at + Vec2::from_angle(a) * r("fobj_raid_from_m")).clamp(Vec2::splat(8.0), Vec2::splat(map.side_m() - 8.0));
                        let q = super::doctrine::foe_quality(&cat, tier, &run.doc, col, dice.next());
                        let kinds = squad_kinds(q, &run.doc, men, &mut || dice.next() as f32);
                        fo.list[k].band = horde_band(&cfg, &cat, &map, &mut inf, &mut b, from, &kinds, q, tier, vec![from, o.at]).map(|x| x.0);
                        fo.list[k].t0 = Some(b.t);
                        fo.list[k].came = tank.distance(o.at) <= r("fobj_raid_near_m");
                        if hid.find(o.hid) {
                            b.say("Radio", &format!("Obiettivo scoperto: {} ({}).", o.kind.name(), o.kind.prize()));
                        }
                        b.say(&cat.t("faction.coloni.short"), "L'Orda attacca il borgo! Aiutateci!");
                        println!("rustline campagna: razzia sul borgo, {men} uomini");
                    }
                    continue;
                };
                let came = o.came || tank.distance(o.at) <= r("fobj_raid_near_m");
                fo.list[k].came = came;
                let band_down = o.band.and_then(|bi| b.bands.get(bi)).and_then(|bd| inf.squads.get(bd.squad)).is_none_or(|q| q.soldiers.iter().all(|x| !x.alive()));
                let militia_up = enc.militia.iter().filter(|(_, f)| f == &o.fac).any(|(s, _)| inf.squads.get(*s).is_some_and(|q| q.soldiers.iter().any(|x| x.alive())));
                match raid_end(b.t - t0, r("raid_hold_s"), band_down, militia_up, came) {
                    Some(RaidEnd::Repelled) => done.push((k, How::Won)),
                    Some(RaidEnd::Held) => lost.push((k, "La milizia ha respinto da sola i predoni.")),
                    Some(RaidEnd::Fallen) => {
                        let n = run.save.node;
                        lost.push((k, raid_lost(&mut run.save.camp, n)));
                    }
                    None => {}
                }
            }
            FKind::Checkpoint => {
                let beaten = enc.militia.iter().filter(|(_, f)| f == &o.fac).all(|(s, _)| inf.squads.get(*s).is_none_or(|q| q.soldiers.iter().all(|x| !x.alive())));
                if acts.iter().any(|a| a == "patto") {
                    done.push((k, How::Deal));
                } else if enc.barrier_up || beaten {
                    done.push((k, How::Passed));
                }
            }
            FKind::Shrine => {
                // a system to give: the choice is open at the shrine
                let has = lo.as_deref().is_some_and(|l| !l.owned.is_empty());
                set_mark(&mut enc, o.npc, mark_of(o.kind), has);
                if acts.iter().any(|a| a == "pira") {
                    if let (Some(l), Some(lc)) = (lo.as_deref_mut(), lcat.as_deref())
                        && let Some(id) = l.owned.last().cloned()
                    {
                        let _ = l.unmount(lc, &id);
                        l.owned.retain(|x| x != &id);
                        println!("rustline campagna: il sistema {id} sulla pira");
                    }
                    done.push((k, How::Won));
                } else if hid.list.get(o.hid).is_some_and(|h| h.state == State::Found) && stance(&cat, run.camp(), &o.fac) != Stance::Friend && tank.distance(m.exit) <= m.exit_r.max(8.0) + r("fobj_ambush_exit_m") {
                    // passed by: the cult lies in wait by the way out
                    let mut dice = Dice::new(run.save.sector_seed() as u32 ^ ROLL ^ 0x5a17);
                    let from = (tank + Vec2::new(18.0, -12.0)).clamp(Vec2::splat(8.0), Vec2::splat(map.side_m() - 8.0));
                    if let Some((bi, _, _)) = faction_attack(&cfg, &run, &mut inf, &map, &mut b, &o.fac, from, r("fobj_ambush_men") as i32, tank, &mut dice) {
                        enc.groups.push((bi, o.fac.clone(), false));
                    }
                    lost.push((k, "Il Culto non perdona chi passa senza un'offerta: un agguato!"));
                }
            }
            FKind::Relic => {
                let w = o.wreck.and_then(|w| intel.wrecks.get(w)).map(|x| x.at);
                if !o.carried && w.is_some_and(|p| tank.distance(p) <= r("fobj_relic_take_m")) {
                    fo.list[k].carried = true;
                    if hid.find(o.hid) {
                        b.say("Radio", &format!("Obiettivo scoperto: {} ({}).", o.kind.name(), hid.list[o.hid].prize));
                    }
                    set_mark(&mut enc, o.npc, mark_of(o.kind), true);
                    b.say("Radio", "Il prototipo è a bordo. I Ratti lo vogliono intatto, il Culto sulla pira.");
                } else if let Some(how) = acts.iter().filter_map(|a| act_of(a)).find(|(kk, _)| *kk == FKind::Relic).map(|x| x.1) {
                    done.push((k, how));
                }
            }
            FKind::Patrol => {
                let at = o.squad.and_then(|s| inf.squads.get(s)).and_then(|q| q.soldiers.iter().find(|x| x.alive())).map(|x| x.pos);
                match at {
                    Some(p) if run.horde_t > 0.0 && tank.distance(p) <= r("fobj_patrol_reach_m") => done.push((k, How::Won)),
                    Some(_) if run.horde_t > 0.0 => {}
                    _ => lost.push((k, "La pattuglia dell'Esercito è perduta: i cacciatori sono arrivati prima.")),
                }
            }
            // the caravan tells how it ended (super::caravan::escort::End)
            FKind::Escort => {
                let told = |a: &str| acts.iter().any(|x| x == a);
                if told("scorta_salva") {
                    done.push((k, How::Won));
                } else if told("scorta_persa") {
                    hooks::cargo_lost(&cat, &mut run.save.camp, true);
                    lost.push((k, "La carovana è perduta e il suo carico va all'Orda: i cacciatori avranno più razzi."));
                } else if told("scorta_sola") {
                    lost.push((k, "La carovana è uscita da sola. Niente scorta, niente premio."));
                } else if told("scorta_chiusa") {
                    lost.push((k, "I Mercanti non si fidano più: niente scorta."));
                }
                if done.iter().any(|d| d.0 == k) || lost.iter().any(|l| l.0 == k) {
                    hooks::escort_closed(&mut run.save.camp);
                }
            }
            FKind::Wanted => {
                if acts.iter().any(|a| a == "ricercato") {
                    // one deserter of ours goes over to the army's patrol
                    let from = (0..inf.squads.len()).find(|&s| {
                        let q = &inf.squads[s];
                        q.side == Side::Player && !q.ward && deserters(&q.name) && q.soldiers.iter().any(|x| x.alive())
                    });
                    if let (Some(s), Some(to)) = (from, o.squad)
                        && let Some(i) = inf.squads[s].soldiers.iter().position(|x| x.alive())
                    {
                        let x = inf.squads[s].soldiers.remove(i);
                        inf.squads[to].soldiers.push(x);
                    }
                    done.push((k, How::Won));
                }
            }
        }
    }
    for (k, how) in done {
        let o = fo.list[k].clone();
        fo.list[k].over = true;
        hid.done(o.hid);
        set_mark(&mut enc, o.npc, mark_of(o.kind), false);
        let mut lines = Vec::new();
        for p in pays(&cat, o.kind, how) {
            match p {
                Pay::Rep(f, d, spread) => add_rep(&cat, &mut run.save.camp, &f, d, spread, &mut lines),
                Pay::Recruits(n) => {
                    let kinds = vec!["recruit".to_owned(); n as usize];
                    let name = format!("Volontari ({})", cat.t(&format!("faction.{}.short", o.fac)));
                    scrap.0 += join(&cfg, &run, &mut inf, &map, &mut link, &mut b, &kinds, &name, o.at, 0, 0) as i32;
                }
                Pay::Heal => {
                    let hp = cfg.infantry.hp;
                    for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player && !q.ward) {
                        for x in q.soldiers.iter_mut().filter(|x| x.alive()) {
                            x.hp = x.hp.max(hp);
                        }
                    }
                }
                Pay::Scrap(v) => scrap.0 += v as i32,
                Pay::Cheaper(stages) => {
                    hooks::escort_paid(&mut run.save.camp, stages);
                    lines.push((cat.t("faction.mercanti.short"), format!("Avete la nostra parola: per {stages} tappe, prezzi più bassi.")));
                }
                Pay::News => {
                    let here = run.save.node;
                    if let Some((place, what)) = hooks::news_told(&cat, &mut run.save.camp, here) {
                        lines.push((cat.t("faction.mercanti.short"), format!("L'Orda verso {place}: {what}. È segnata sulla carta.")));
                    }
                }
                Pay::Power => *run.save.camp.q.entry("culto_poteri".into()).or_insert(0) += 1,
                Pay::Discount => {
                    run.save.camp.q.insert("ratti_sconto_energia".into(), 1);
                }
                Pay::Join => {
                    if let Some(s) = o.squad
                        && let Some(q) = inf.squads.get_mut(s)
                    {
                        // ours now: a card, a number, our orders; it stays to the army's camp
                        (q.ward, q.ally, q.faction, q.posture, q.named) = (false, false, None, Posture::Free, true);
                        q.name = "Pattuglia dell'Esercito".into();
                        let kinds: Vec<String> = q.soldiers.iter().map(|x| cfg.role.get(x.role).map_or_else(String::new, |r| r.id.clone())).collect();
                        let name = q.name.clone();
                        enc.militia.retain(|x| x.0 != s);
                        link.joined.push((s, name, kinds));
                        link.ranks.push((s, cat.r("factions.fobj_patrol_rank").round().max(0.0) as u32));
                    }
                }
                Pay::Band => {
                    // their veterans, at the nearest structure of the Horde's not yet done
                    let target = hid.list.iter().filter(|h| h.kind.horde() && h.state != State::Done).map(|h| h.at).min_by(|a, c| a.distance(o.at).total_cmp(&c.distance(o.at)));
                    let at = o.at + Vec2::new(6.0, 6.0);
                    let (squads, _, _) = militia(&cfg, &cat, &mut inf, &map, &mut b, "disertori", at, 1, Stance::Friend, None);
                    for &s in &squads {
                        inf.squads[s].posture = Posture::Free;
                        if let Some(t) = target {
                            inf.order(&map, s, OrderKind::Assault, t, None, &cfg.infantry, &cfg.pathing);
                        }
                    }
                    fo.list[k].band = squads.first().copied();
                    enc.militia.extend(squads.into_iter().map(|s| (s, "disertori".to_owned())));
                    let line = if target.is_some() { "Affare fatto. I nostri veterani vanno all'attacco con voi." } else { "Affare fatto. I nostri veterani vi coprono le spalle." };
                    b.say(&cat.t("faction.disertori.short"), line);
                }
            }
        }
        for (w, l) in lines {
            b.say(&w, &l);
        }
        // the prototype intact at the Rats': the special training of one of ours, and the Horde after it
        if (o.kind, how) == (FKind::Relic, How::ToRats) {
            let here = run.save.node;
            let (won, siege) = super::gifts::delivered(&cat, &mut run.save.camp, here);
            if won {
                enc.ask = Some(Gift::Training);
            }
            if let Some(n) = siege {
                let place = run.save.camp.region_name(&cat, n);
                b.say("Radio", &format!("L'Orda vuole il prototipo: assedia un'altra enclave dei Ratti, {place}. È segnata sulla carta."));
                println!("rustline campagna: il prototipo richiama l'Orda, assedio all'enclave del settore {n}");
            }
        }
        b.say("Radio", &format!("Obiettivo compiuto: {}.", o.kind.name()));
        println!("rustline campagna: obiettivo di fazione compiuto, {} ({how:?})", o.kind.name());
    }
    for (k, why) in lost {
        let o = fo.list[k].clone();
        fo.list[k].over = true;
        hid.done(o.hid);
        set_mark(&mut enc, o.npc, mark_of(o.kind), false);
        b.say("Radio", why);
        println!("rustline campagna: obiettivo di fazione chiuso, {}: {why}", o.kind.name());
    }
}

/// The mark `mark` on the people `npc`, on or off; set on, their window opens again (it may have been spent).
fn set_mark(enc: &mut Encounters, npc: Option<usize>, mark: &str, on: bool) {
    let Some(p) = npc.and_then(|i| enc.npcs.get_mut(i)) else { return };
    if mark.is_empty() || p.marks.contains(mark) == on {
        return;
    }
    if on {
        p.marks.insert(mark.to_owned());
        p.spent = false;
    } else {
        p.marks.remove(mark);
    }
}
