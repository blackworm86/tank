//! Step F2 of design/fazioni.md (§4.1): the factions' objectives on the stage, among the general's unlockable ones
//! (design/ia-generale.md §4.2). Which a stage offers, where each starts (hidden, a rumour, found), how the raid on the
//! village ends, what each pays, the schede's choices that tell of them, and how one stands in the general's list.
//! The rules called alone, on the shipped `factions.*` values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::{
        catalog::Catalog,
        dice::Dice,
        encounters::{defence_over, peopled, settlement},
        factobj::{DEALS, FKind, How, Pay, RaidEnd, Stage, TIPS, act_of, deal_mark, deal_of, deserters, first_state, hooks::{Deal, Tip}, mark_of, offers, pays, raid_end, raid_lost, tip_mark, tip_of},
        hidden::{Hid, HiddenObjs, Kind, State},
        region::Camp,
        storylets::{Npc, Order, Scheda, Sv, act, settlement_scheda, window},
    },
    content::data::load,
};

fn catalog() -> Catalog {
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    Catalog::from_content(&content)
}

/// A sector held by `f` with its settlement on the field, nothing else.
fn home(f: &str) -> Stage {
    Stage { holder: Some(f.into()), settled: true, roll: 1.0, ..Stage::default() }
}

fn kinds(v: &[(FKind, String)]) -> Vec<FKind> {
    v.iter().map(|x| x.0).collect()
}

#[test]
fn each_faction_sector_offers_its_own_objective() {
    let cat = catalog();
    assert_eq!(offers(&cat, &home("coloni")), vec![(FKind::Raid, "coloni".to_owned())]);
    assert_eq!(offers(&cat, &home("disertori")), vec![(FKind::Checkpoint, "disertori".to_owned())]);
    assert_eq!(offers(&cat, &home("culto")), vec![(FKind::Shrine, "culto".to_owned())]);
    assert!(offers(&cat, &home("mercanti")).is_empty(), "the merchants' convoy objectives come with step F4");
    assert!(offers(&cat, &home("ratti")).is_empty(), "no wreck, no prototype");
    let no_place = Stage { settled: false, ..home("coloni") };
    assert!(offers(&cat, &no_place).is_empty(), "a faction's objective needs its settlement on the field");
    let last = Stage { fin: true, ..home("coloni") };
    assert!(offers(&cat, &last).is_empty(), "none at the last stand");
}

#[test]
fn the_prototype_lies_in_a_wreck_of_the_cults_or_the_rats_sector() {
    let cat = catalog();
    let rats = Stage { wreck: true, ..home("ratti") };
    assert_eq!(offers(&cat, &rats), vec![(FKind::Relic, "ratti".to_owned())]);
    let cult = Stage { wreck: true, ..home("culto") };
    assert_eq!(kinds(&offers(&cat, &cult)), vec![FKind::Shrine, FKind::Relic], "two in a sector of the faction's own");
    let free = Stage { wreck: true, ..home("coloni") };
    assert_eq!(kinds(&offers(&cat, &free)), vec![FKind::Raid], "the Free Peoples have no use for a prototype");
}

#[test]
fn the_army_asks_for_its_deserter_and_its_cut_off_squad() {
    let cat = catalog();
    let road = Stage { army_patrol: true, deserter: true, roll: 1.0, ..Stage::default() };
    assert_eq!(offers(&cat, &road), vec![(FKind::Wanted, "esercito".to_owned())]);
    let no_deserter = Stage { deserter: false, ..road.clone() };
    assert!(offers(&cat, &no_deserter).is_empty());
    let p = cat.r("factions.fobj_patrol_p");
    assert!(p > 0.0 && p < 1.0, "the lost patrol in a share of the stages: {p}");
    let cut = Stage { roll: p - 0.01, ..Stage::default() };
    assert_eq!(kinds(&offers(&cat, &cut)), vec![FKind::Patrol]);
    let not_cut = Stage { roll: p + 0.01, ..Stage::default() };
    assert!(offers(&cat, &not_cut).is_empty());
    let hostile = Stage { army_hostile: true, ..cut };
    assert!(offers(&cat, &hostile).is_empty(), "no squad of a hostile army to go and save");
}

#[test]
fn one_faction_objective_a_stage_two_in_a_factions_own_sector() {
    let cat = catalog();
    assert_eq!((cat.r("factions.obj_fac_max"), cat.r("factions.obj_fac_max_home")), (1.0, 2.0));
    let road = Stage { army_patrol: true, deserter: true, roll: 0.0, ..Stage::default() };
    assert_eq!(kinds(&offers(&cat, &road)), vec![FKind::Wanted], "one only on the road: the deserter first");
    let village = Stage { army_patrol: true, deserter: true, roll: 0.0, ..home("coloni") };
    assert_eq!(kinds(&offers(&cat, &village)), vec![FKind::Raid, FKind::Wanted], "the faction's own first, then one more");
}

#[test]
fn where_each_objective_starts() {
    assert_eq!(first_state(FKind::Raid, Some("crisi")), State::Found, "a village in crisis calls for help at once");
    assert_eq!(first_state(FKind::Raid, Some("tranquillo")), State::Rumour);
    assert_eq!(first_state(FKind::Raid, None), State::Rumour);
    assert_eq!(first_state(FKind::Checkpoint, None), State::Found, "it is on the road");
    assert_eq!(first_state(FKind::Shrine, None), State::Hidden, "seen or talked to");
    assert_eq!(first_state(FKind::Relic, None), State::Rumour);
    assert_eq!(first_state(FKind::Patrol, None), State::Rumour, "the army's radio");
    assert_eq!(first_state(FKind::Wanted, None), State::Found, "the patrol asks");
}

#[test]
fn the_raid_pays_only_with_the_tank_there_and_left_alone_the_village_falls() {
    let hold = catalog().r("factions.raid_hold_s") as f32;
    assert_eq!(hold, 120.0);
    // going on
    assert_eq!(raid_end(30.0, hold, false, true, true), None);
    assert_eq!(raid_end(30.0, hold, false, true, false), None);
    // driven off with the tank: its band down, or held to the end
    assert_eq!(raid_end(30.0, hold, true, true, true), Some(RaidEnd::Repelled));
    assert_eq!(raid_end(hold, hold, false, true, true), Some(RaidEnd::Repelled));
    // the militia alone beat them: nothing paid, nothing lost
    assert_eq!(raid_end(30.0, hold, true, true, false), Some(RaidEnd::Held));
    // the tank never came, or the militia fell
    assert_eq!(raid_end(hold, hold, false, true, false), Some(RaidEnd::Fallen));
    assert_eq!(raid_end(10.0, hold, false, false, true), Some(RaidEnd::Fallen));
}

#[test]
fn what_each_objective_pays() {
    let cat = catalog();
    let rep = |v: &[Pay], f: &str| v.iter().find_map(|p| if let Pay::Rep(g, d, _) = p { (g == f).then_some(*d) } else { None });
    let raid = pays(&cat, FKind::Raid, How::Won);
    assert_eq!(rep(&raid, "coloni"), Some(15));
    assert!(raid.contains(&Pay::Recruits(1)) && raid.contains(&Pay::Heal), "{raid:?}");
    assert_eq!(pays(&cat, FKind::Checkpoint, How::Deal), vec![Pay::Band]);
    assert!(pays(&cat, FKind::Checkpoint, How::Passed).is_empty(), "the toll or the fight is the way through, no more");
    let shrine = pays(&cat, FKind::Shrine, How::Won);
    assert_eq!((rep(&shrine, "culto"), rep(&shrine, "ratti")), (Some(20), Some(-10)));
    assert!(shrine.contains(&Pay::Power));
    let rats = pays(&cat, FKind::Relic, How::ToRats);
    assert!(rep(&rats, "ratti").is_some_and(|d| d > 0) && rep(&rats, "culto") == Some(-15) && rats.contains(&Pay::Discount), "{rats:?}");
    let burnt = pays(&cat, FKind::Relic, How::Burnt);
    assert!(rep(&burnt, "culto").is_some_and(|d| d > 0) && rep(&burnt, "ratti") == Some(-15) && burnt.contains(&Pay::Power), "{burnt:?}");
    assert_eq!(pays(&cat, FKind::Patrol, How::Won), vec![Pay::Join]);
    let wanted = pays(&cat, FKind::Wanted, How::Won);
    assert_eq!((rep(&wanted, "esercito"), rep(&wanted, "disertori")), (Some(15), Some(-20)));
    assert!(wanted.iter().any(|p| matches!(p, Pay::Scrap(v) if *v > 0)));
}

#[test]
fn the_schede_choices_tell_the_objectives_what_was_done() {
    assert_eq!(act_of("patto"), Some((FKind::Checkpoint, How::Deal)));
    assert_eq!(act_of("pira"), Some((FKind::Shrine, How::Won)));
    assert_eq!(act_of("proto_ratti"), Some((FKind::Relic, How::ToRats)));
    assert_eq!(act_of("proto_pira"), Some((FKind::Relic, How::Burnt)));
    assert_eq!(act_of("ricercato"), Some((FKind::Wanted, How::Won)));
    assert_eq!(act_of("altro"), None);
    assert!(deserters("Disertori") && deserters("Veterani della 4ª") && !deserters("Volontari (Popoli)"));
}

/// The sector's view of the schede, as the map fills it.
fn sv<'a>(cat: &'a Catalog, camp: &'a mut Camp) -> Sv<'a> {
    Sv {
        cat,
        camp,
        node: 1,
        scrap: 200,
        hp: 300.0,
        max_hp: 300.0,
        ammo: vec![("he".into(), 10), ("ap".into(), 10)],
        ammo_max: 30,
        weapons: vec!["c50".into()],
        systems: Vec::new(),
        slot_free: true,
        std: Vec::new(),
        std_max: 3,
        men: Vec::new(),
        camp_near: None,
        kills: 0,
        t: 10.0,
        dice: Dice::new(5),
        out: Vec::new(),
        radio: Vec::new(),
    }
}

/// The settlement's window of `f`, with the marks `marks` on its people: the choices shown, index and label.
fn labels(cat: &Catalog, f: &str, marks: &[&str]) -> (Scheda, Npc, Vec<(usize, String)>) {
    labels_at(cat, f, marks, 0)
}

/// [`labels`], with the tank's standing `rep` with `f`.
fn labels_at(cat: &Catalog, f: &str, marks: &[&str], rep: i32) -> (Scheda, Npc, Vec<(usize, String)>) {
    let mut camp = Camp::new(cat, 11);
    camp.nodes[1].faction = Some(f.into());
    camp.nodes[1].st = None;
    camp.rep.insert(f.into(), rep);
    let mut s = sv(cat, &mut camp);
    let mut p = Npc { fac: Some(f.into()), settle: true, marks: marks.iter().map(|m| (*m).to_owned()).collect(), ..Npc::default() };
    let sch = settlement_scheda(cat, &mut s, &mut p).expect("the settlement's scheda").clone();
    let w = window(&sch, &mut s, &mut p);
    (sch, p, w.choices.into_iter().map(|c| (c.i, c.label)).collect())
}

/// Choice `i` of `sch` made through `p`: the objectives it told of.
fn told(cat: &Catalog, sch: &Scheda, i: usize, p: &mut Npc) -> Vec<String> {
    let mut camp = Camp::new(cat, 11);
    camp.nodes[1].faction = p.fac.clone();
    let mut s = sv(cat, &mut camp);
    act(sch, i, &mut s, p);
    s.out.into_iter().filter_map(|o| if let Order::Objective(k) = o { Some(k) } else { None }).collect()
}

#[test]
fn a_choice_of_an_objective_shows_only_while_it_is_open() {
    let cat = catalog();
    for (f, mark, starts, id) in [
        ("disertori", mark_of(FKind::Checkpoint), "Accordo", "patto"),
        ("culto", mark_of(FKind::Shrine), "Consegna un sistema", "pira"),
        ("culto", mark_of(FKind::Relic), "Brucia il prototipo", "proto_pira"),
        ("ratti", mark_of(FKind::Relic), "Consegna il prototipo", "proto_ratti"),
    ] {
        let (_, _, shut) = labels(&cat, f, &[]);
        assert!(!shut.iter().any(|(_, l)| l.starts_with(starts)), "{f}: «{starts}» with no objective open: {shut:?}");
        let (sch, mut p, open) = labels(&cat, f, &[mark]);
        let (i, _) = open.iter().find(|(_, l)| l.starts_with(starts)).unwrap_or_else(|| panic!("{f}: no «{starts}» in {open:?}"));
        assert_eq!(told(&cat, &sch, *i, &mut p), vec![id.to_owned()], "{f}: «{starts}»");
    }
}

#[test]
fn the_armys_patrol_asks_for_the_deserter() {
    let cat = catalog();
    let sch = cat.schede.iter().find(|s| s.id == "esercito_ricercato").cloned().expect("the army's scheda");
    assert!(!sch.road(), "never met by chance on the road");
    let mut camp = Camp::new(&cat, 11);
    let mut s = sv(&cat, &mut camp);
    let mut p = Npc { scheda: Some(sch.id.clone()), fac: Some("esercito".into()), marks: [mark_of(FKind::Wanted).to_owned()].into(), ..Npc::default() };
    let w = window(&sch, &mut s, &mut p);
    let give = w.choices.iter().find(|c| c.label.starts_with("Consegna")).expect("the hand-over").i;
    assert_eq!(told(&cat, &sch, give, &mut p), vec!["ricercato".to_owned()]);
    let mut none = Npc { scheda: Some(sch.id.clone()), fac: Some("esercito".into()), ..Npc::default() };
    assert!(!window(&sch, &mut s, &mut none).choices.iter().any(|c| c.label.starts_with("Consegna")), "no deserter, nothing to hand over");
}

#[test]
fn a_faction_objective_in_the_generals_list() {
    let mut h = HiddenObjs::pick(
        vec![Hid::new(Kind::Depot, Vec2::new(60.0, 40.0), "Deposito dell'Orda", "rottami e colpi", 0), Hid::new(Kind::Camp, Vec2::new(160.0, 160.0), "Il campo Lupo", "rottami e colpi", 1)],
        4,
        20.0,
        40.0,
        &mut Dice::new(3),
    );
    h.list.push(Hid::new(Kind::Faction, Vec2::new(100.0, 100.0), FKind::Raid.name(), FKind::Raid.prize(), 0));
    let f = h.list.len() - 1;
    assert!(!Kind::Faction.horde(), "not a structure of the Horde's");
    assert!(!h.find_horde().contains(&f), "the radio post's papers do not tell of it");
    assert_ne!(h.tell(Vec2::new(100.0, 100.0), &[], Kind::horde), Some(f), "a band taken tells of the Horde's own");
    // a prisoner freed tells of his faction's: the nearest of any kind
    assert_eq!(h.tell(Vec2::new(101.0, 99.0), &[], |_| true), Some(f));
    assert_eq!(h.list[f].state, State::Found);
    let lines = h.lines(Vec2::new(100.0, 130.0));
    assert!(lines.iter().any(|l| l.starts_with("Borgo sotto attacco - reputazione, una recluta, cure - 30 m")), "{lines:?}");
    h.done(f);
    assert!(h.lines(Vec2::ZERO)[0].ends_with("fatti 1"), "{:?}", h.lines(Vec2::ZERO));
}

#[test]
fn the_deals_offered_in_the_windows_are_the_four_of_the_design() {
    assert_eq!(DEALS, [Deal::Sabotage, Deal::Hide, Deal::Jam, Deal::Toll]);
    for d in [Deal::Sabotage, Deal::Hide, Deal::Jam, Deal::Toll] {
        let id = format!("accordo_{}", deal_mark(d).trim_start_matches("fo_"));
        assert_eq!(deal_of(&id), Some(d), "{id}");
    }
    assert_eq!(deal_of("patto"), None, "the checkpoint's deal is an objective, not one of these");
}

#[test]
fn the_deserters_sabotage_shows_at_its_price_only_while_it_can_be_made() {
    let cat = catalog();
    let (_, _, shut) = labels(&cat, "disertori", &[]);
    assert!(!shut.iter().any(|(_, l)| l.contains("sabotate")), "nothing to sabotage: {shut:?}");
    let (sch, mut p, open) = labels(&cat, "disertori", &[deal_mark(Deal::Sabotage)]);
    let (i, label) = open.iter().find(|(_, l)| l.contains("sabotate")).unwrap_or_else(|| panic!("no sabotage in {open:?}"));
    assert!(label.contains(&format!("({} rottami)", Deal::Sabotage.price(&cat))), "{label}");
    assert_eq!(told(&cat, &sch, *i, &mut p), vec!["accordo_sabotaggio".to_owned()]);
}

#[test]
fn the_rats_silence_shows_at_its_price_only_while_it_can_be_made() {
    let cat = catalog();
    let (_, _, shut) = labels(&cat, "ratti", &[]);
    assert!(!shut.iter().any(|(_, l)| l.contains("zittite")), "no relay to silence: {shut:?}");
    let (sch, mut p, open) = labels(&cat, "ratti", &[deal_mark(Deal::Jam)]);
    let (i, label) = open.iter().find(|(_, l)| l.contains("zittite")).unwrap_or_else(|| panic!("no silence in {open:?}"));
    assert!(label.contains(&format!("({} rottami)", Deal::Jam.price(&cat))), "{label}");
    assert_eq!(told(&cat, &sch, *i, &mut p), vec!["accordo_silenzio".to_owned()]);
}

#[test]
fn the_merchants_toll_shows_at_its_price_only_while_it_can_be_made() {
    let cat = catalog();
    let (_, _, shut) = labels(&cat, "mercanti", &[]);
    assert!(!shut.iter().any(|(_, l)| l.contains("pedaggio")), "no stage for it to work on: {shut:?}");
    let (sch, mut p, open) = labels(&cat, "mercanti", &[deal_mark(Deal::Toll)]);
    let (i, label) = open.iter().find(|(_, l)| l.contains("pedaggio")).unwrap_or_else(|| panic!("no toll in {open:?}"));
    assert!(label.contains(&format!("({} rottami)", Deal::Toll.price(&cat))), "{label}");
    assert_eq!(told(&cat, &sch, *i, &mut p), vec!["accordo_pedaggio".to_owned()]);
}

#[test]
fn the_free_peoples_hide_only_a_friend_and_only_while_it_can_be_made() {
    let cat = catalog();
    let friend = cat.r("factions.rep_friend") as i32;
    let hide = deal_mark(Deal::Hide);
    let (_, _, neutral) = labels_at(&cat, "coloni", &[hide], 0);
    assert!(!neutral.iter().any(|(_, l)| l.starts_with("Chiedi di nascondere")), "only for a friend: {neutral:?}");
    let (_, _, closed) = labels_at(&cat, "coloni", &[], friend);
    assert!(!closed.iter().any(|(_, l)| l.starts_with("Chiedi di nascondere")), "the hunters here already: {closed:?}");
    let (sch, mut p, open) = labels_at(&cat, "coloni", &[hide], friend);
    let (i, _) = open.iter().find(|(_, l)| l.starts_with("Chiedi di nascondere")).unwrap_or_else(|| panic!("no hiding in {open:?}"));
    assert_eq!(told(&cat, &sch, *i, &mut p), vec!["accordo_nascondiglio".to_owned()]);
}

/// Sector 1's settlement of `f` in state `st`, first held by `orig`: its people as the stage sets them up, their
/// window, and the choices other than leaving.
fn held(cat: &Catalog, camp: &mut Camp, f: &str, orig: &str, st: &str) -> (Npc, String, Vec<String>) {
    (camp.nodes[1].faction, camp.nodes[1].orig, camp.nodes[1].st) = (Some(f.into()), Some(orig.into()), Some(st.into()));
    camp.nodes[1].fin = false;
    let mut p = settlement(cat, camp, 1, Vec2::ZERO, true).expect("a settlement on the stage");
    p.marks = DEALS.iter().map(|d| deal_mark(*d).to_owned()).collect();
    let mut s = sv(cat, camp);
    let sch = settlement_scheda(cat, &mut s, &mut p).expect("the settlement's scheda").clone();
    let w = window(&sch, &mut s, &mut p);
    let todo = w.choices.iter().filter(|c| !c.leave).map(|c| c.label.clone()).collect();
    (p, w.id, todo)
}

const SETTLED: [&str; 5] = ["mercanti", "coloni", "disertori", "culto", "ratti"];

#[test]
fn a_settlement_the_horde_holds_says_so_and_offers_nothing() {
    let cat = catalog();
    for f in SETTLED {
        for rep in [-60, 0, 60] {
            let mut camp = Camp::new(&cat, 11);
            camp.rep.insert(f.into(), rep);
            let (p, id, todo) = held(&cat, &mut camp, f, f, "occupato");
            assert_eq!((id.as_str(), &todo), ("ins_occupato", &Vec::new()), "{f}, standing {rep}");
            assert!(!p.done && !p.hostile, "{f}, standing {rep}: whoever they were, the place says it is the Horde's");
            assert_eq!(p.r, None, "{f}: no checkpoint of theirs stops the tank there");
            assert!(!peopled(&cat, &camp, 1), "{f}: none of its people or armed men stand there");
        }
    }
}

#[test]
fn a_settlement_a_faction_took_from_another_keeps_its_new_holders_window() {
    let cat = catalog();
    for f in SETTLED {
        let orig = if f == "coloni" { "ratti" } else { "coloni" };
        let mut camp = Camp::new(&cat, 11);
        camp.rep.insert(f.into(), 40);
        let (_, id, todo) = held(&cat, &mut camp, f, orig, "occupato");
        assert_eq!(id, format!("ins_{f}"), "{f} holds what was the {orig}'s");
        assert!(!todo.is_empty(), "{f}: its trade and deals are there");
        assert!(peopled(&cat, &camp, 1), "{f}: its people are there");
    }
}

#[test]
fn a_settlement_that_falls_on_the_stage_shuts_its_window_at_once() {
    let cat = catalog();
    let mut camp = Camp::new(&cat, 11);
    let (mut p, id, todo) = held(&cat, &mut camp, "coloni", "coloni", "tranquillo");
    assert_eq!(id, "ins_coloni");
    assert!(!todo.is_empty() && peopled(&cat, &camp, 1));
    assert!(!defence_over(&camp, 1), "standing, it can still be defended");
    // the same people on the map, the settlement the Horde's by now
    camp.nodes[1].st = Some("occupato".into());
    let mut s = sv(&cat, &mut camp);
    let id = settlement_scheda(&cat, &mut s, &mut p).expect("a scheda").id.clone();
    assert_eq!(id, "ins_occupato");
    assert!(defence_over(&camp, 1), "nothing left to defend, nothing to be paid for");
}

#[test]
fn a_hostile_factions_settlement_and_the_last_stand_as_before() {
    let cat = catalog();
    let mut camp = Camp::new(&cat, 11);
    (camp.nodes[1].faction, camp.nodes[1].orig, camp.nodes[1].st) = (Some("disertori".into()), Some("disertori".into()), Some("tranquillo".into()));
    camp.rep.insert("disertori".into(), -60);
    let p = settlement(&cat, &camp, 1, Vec2::ZERO, true).expect("a settlement");
    assert!(p.done && p.hostile, "hostile, its window stays shut");
    assert_eq!(p.r, Some(12.0), "and the checkpoint is there");
    camp.nodes[1].fin = true;
    assert!(settlement(&cat, &camp, 1, Vec2::ZERO, true).is_none() && !peopled(&cat, &camp, 1), "none at the last stand");
}

#[test]
fn the_deserters_tell_of_the_hunts_leader_free_to_a_friend_only_while_he_is_to_come() {
    let cat = catalog();
    let start = "Chi ci dà la caccia?";
    for (rep, label) in [(40, start.to_owned()), (0, format!("{start} ({} rottami)", cat.r("factions.tip_leader") as i64))] {
        let (_, _, shut) = labels_at(&cat, "disertori", &[], rep);
        assert!(!shut.iter().any(|(_, l)| l.starts_with(start)), "standing {rep}: nothing to tell, {shut:?}");
        let (sch, mut p, open) = labels_at(&cat, "disertori", &[tip_mark(Tip::Leader)], rep);
        let asks: Vec<&(usize, String)> = open.iter().filter(|(_, l)| l.starts_with(start)).collect();
        assert_eq!(asks.len(), 1, "standing {rep}: asked in one way, {open:?}");
        assert_eq!(asks[0].1, label);
        let said = told(&cat, &sch, asks[0].0, &mut p);
        assert_eq!(said.iter().map(|a| tip_of(a)).collect::<Vec<_>>(), vec![Some(Tip::Leader)]);
    }
}

#[test]
fn the_merchants_sell_the_news_only_while_there_is_some() {
    let cat = catalog();
    let start = "Che cosa prepara l'Orda?";
    let (_, _, shut) = labels(&cat, "mercanti", &[]);
    assert!(!shut.iter().any(|(_, l)| l.starts_with(start)), "nothing to sell: {shut:?}");
    let (sch, mut p, open) = labels(&cat, "mercanti", &[tip_mark(Tip::News)]);
    let (i, l) = open.iter().find(|(_, l)| l.starts_with(start)).expect("the news for sale");
    assert_eq!(l, &format!("{start} ({} rottami)", cat.r("factions.tip_news") as i64));
    assert_eq!(told(&cat, &sch, *i, &mut p).iter().map(|a| tip_of(a)).collect::<Vec<_>>(), vec![Some(Tip::News)]);
}

#[test]
fn what_the_factions_tell_is_no_deal_nor_an_objective() {
    for t in TIPS {
        let id = match t {
            Tip::Leader => "sapere_capo",
            Tip::News => "sapere_notizie",
        };
        assert_eq!(tip_of(id), Some(t));
        assert!(deal_of(id).is_none() && act_of(id).is_none(), "{id}");
        assert!(DEALS.iter().all(|d| deal_mark(*d) != tip_mark(t)), "{id}: a mark of its own");
    }
    assert_eq!(tip_of("accordo_pedaggio"), None);
}

#[test]
fn a_raid_lost_puts_the_village_in_crisis_but_never_takes_it_back_from_the_horde() {
    let cat = catalog();
    for (st, after) in [("tranquillo", "crisi"), ("crisi", "crisi"), ("occupato", "occupato")] {
        let mut camp = Camp::new(&cat, 11);
        (camp.nodes[1].faction, camp.nodes[1].orig, camp.nodes[1].st) = (Some("coloni".into()), Some("coloni".into()), Some(st.into()));
        let said = raid_lost(&mut camp, 1);
        assert_eq!(camp.nodes[1].st.as_deref(), Some(after), "from {st}");
        assert_eq!(said.contains("dell'Orda"), st == "occupato", "from {st}: «{said}»");
    }
}
