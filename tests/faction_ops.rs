//! Step F3 of design/fazioni.md (§4.2-4.3): the factions' hooks on the Horde's operations, the rules alone on the
//! campaign's save. The siege of a settlement (where it can start, who calls for help, done and stopped), the
//! convoys' people and cargo, the four deals, the news of the friends and of the merchants, the hunt's leader told by
//! the deserters, and who thanks the tank for an outpost gone or a relay taken whole.

use std::path::PathBuf;

use rustline::{
    campaign::{
        catalog::Catalog,
        convoy::{End, convoy_end},
        factions::rep,
        factobj::hooks::{self, Call, Deal, HIDE_KEY, JAM_KEY, SIEGE_FACS, TOLL_KEY, besiegeable, cargo, convoy_people, deal_made, deal_open, friends_tell, siege_call, siege_fallen, siege_spots, siege_started, siege_stopped},
        ops::{self, Op, OpKind},
        region::Camp,
        siege,
        territory::{fac_str, foes_of, world_turn},
    },
    content::data::load,
};

/// The tests' campaign.
const SEED: u32 = 20_261_221;

fn catalog() -> Catalog {
    let content = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    Catalog::from_content(&content)
}

/// A campaign whose sectors hold nothing, and the sectors ahead of the tank, nearest first.
fn bare() -> (Catalog, Camp, Vec<usize>) {
    let cat = catalog();
    let mut c = Camp::new(&cat, SEED);
    for n in &mut c.nodes {
        (n.faction, n.st) = (None, None);
    }
    let mut ahead = ops::ahead(&c, c.cur, 2);
    ahead.sort_by_key(|&n| (ops::steps(&c, c.cur, n), n));
    assert!(ahead.len() >= 3, "the campaign has sectors ahead: {ahead:?}");
    (cat, c, ahead)
}

/// Sector `n` held by `f`, its settlement in state `st`.
fn settle(c: &mut Camp, n: usize, f: &str, st: &str) {
    (c.nodes[n].faction, c.nodes[n].st, c.nodes[n].orig) = (Some(f.into()), Some(st.into()), Some(f.into()));
}

/// A siege under way on sector `n`.
fn siege(c: &mut Camp, n: usize) {
    c.ops.push(Op { kind: OpKind::Siege, node: n, left: 2, known: false, up: false });
}

#[test]
fn a_siege_starts_only_on_a_settlement_with_something_to_lose_those_in_crisis_first() {
    let (_, mut c, ahead) = bare();
    let (a, b, m) = (ahead[0], ahead[1], ahead[2]);
    assert!(siege_spots(&c, c.cur, 2).is_empty(), "no settlement, no siege");
    settle(&mut c, a, "coloni", "tranquillo");
    settle(&mut c, b, "culto", "crisi");
    settle(&mut c, m, "mercanti", "tranquillo");
    assert!(!besiegeable(&c, m), "the merchants move on");
    assert_eq!(siege_spots(&c, c.cur, 2), vec![b, a], "the one in crisis first");
    c.nodes[a].st = Some("occupato".into());
    assert_eq!(siege_spots(&c, c.cur, 2), vec![b], "one occupied already has nothing left to take");
    assert_eq!(SIEGE_FACS, ["coloni", "culto", "ratti", "disertori"]);
}

#[test]
fn a_besieged_friend_calls_for_help_a_neutral_one_whispers_a_foe_says_nothing() {
    let (cat, mut c, ahead) = bare();
    let n = ahead[0];
    settle(&mut c, n, "coloni", "tranquillo");
    siege(&mut c, n);
    let friend = cat.r("factions.rep_friend") as i32;
    for (r, call) in [(friend, Call::Known), (0, Call::Rumour), (-friend, Call::Silent)] {
        c.rep.insert("coloni".into(), r);
        assert_eq!(siege_call(&cat, &c, "coloni"), call, "standing {r}");
    }
    c.rep.insert("coloni".into(), 0);
    assert_eq!(siege_started(&cat, &mut c, n), Call::Rumour);
    assert!(!c.ops[0].known, "a neutral one's word does not mark it");
    c.rep.insert("coloni".into(), friend);
    assert_eq!(siege_started(&cat, &mut c, n), Call::Known);
    assert!(c.ops[0].known, "a friend's call marks it on the region");
}

#[test]
fn a_siege_done_takes_the_settlement_and_weakens_its_faction() {
    let (cat, mut c, ahead) = bare();
    let n = ahead[0];
    settle(&mut c, n, "ratti", "crisi");
    let before = fac_str(&c, "ratti");
    assert_eq!(siege_fallen(&cat, &mut c, n).as_deref(), Some("ratti"));
    assert_eq!(c.nodes[n].st.as_deref(), Some("occupato"));
    assert_eq!(fac_str(&c, "ratti"), before - 1);
    assert!(!besiegeable(&c, n));
}

#[test]
fn a_siege_stopped_frees_the_settlement_thanks_the_tank_and_eases_the_horde() {
    let (cat, mut c, ahead) = bare();
    let n = ahead[0];
    settle(&mut c, n, "disertori", "crisi");
    siege(&mut c, n);
    (c.pressure, c.rep) = (3, Default::default());
    let mut lines = Vec::new();
    assert_eq!(siege_stopped(&cat, &mut c, n, &mut lines).as_deref(), Some("disertori"));
    assert!(c.ops.is_empty() && c.pressure == 2, "off the list, pressure a point down");
    assert_eq!(c.nodes[n].st.as_deref(), Some("tranquillo"));
    assert_eq!(rep(&c, "disertori"), cat.r("factions.siege_rep") as i32);
    assert_eq!(siege_stopped(&cat, &mut c, n, &mut lines), None, "no siege left there to stop");
}

#[test]
fn a_siege_broken_on_its_stage_pays_the_faction_once_and_its_foes_lose_a_third() {
    // Arrange: thread 4, the siege played on the stage of a village of the Free Peoples'
    let (cat, mut c, ahead) = bare();
    let n = ahead[0];
    settle(&mut c, n, "coloni", "crisi");
    siege(&mut c, n);
    (c.pressure, c.rep) = (3, Default::default());
    let mut lines = Vec::new();

    // Act: the attack broken with the tank there, and the same end told again
    let first = siege::close(&cat, &mut c, n, siege::End::Broken, &mut lines);
    let again = siege::close(&cat, &mut c, n, siege::End::Broken, &mut lines);

    // Assert
    assert_eq!((first.as_deref(), again), (Some("coloni"), None), "one siege, one end");
    assert_eq!((rep(&c, "coloni"), rep(&c, "mercanti"), c.pressure), (20, -6, 2), "the design's thanks, the merchants a third less, a point of pressure");
    assert_eq!(c.nodes[n].st.as_deref(), Some("tranquillo"));
}

#[test]
fn a_convoys_prisoners_are_the_people_of_the_sector_it_is_on() {
    let (_, mut c, ahead) = bare();
    settle(&mut c, ahead[0], "ratti", "tranquillo");
    settle(&mut c, ahead[1], "mercanti", "tranquillo");
    assert_eq!(convoy_people(&c, ahead[0]), "ratti", "a rats' technician");
    assert_eq!(convoy_people(&c, ahead[1]), "coloni", "the merchants are not carried off: the Free Peoples");
    assert_eq!(convoy_people(&c, ahead[2]), "coloni", "nobody's land: the Free Peoples");
}

#[test]
fn the_prisoners_of_a_convoy_pay_their_faction_once_and_their_foes_lose_a_third() {
    // Arrange: a convoy of prisoners on a rats' sector, nobody's standing moved yet
    let (cat, mut c, ahead) = bare();
    let n = ahead[0];
    settle(&mut c, n, "ratti", "tranquillo");
    c.rep.clear();
    c.ops = vec![Op { kind: OpKind::Prisoners, node: n, left: 1, known: true, up: false }];
    let freed = cat.r("factions.freed_rep").round() as i32;
    let foes: Vec<String> = foes_of(&cat, "ratti").iter().filter(|g| cat.factions.contains(g)).map(|g| g.to_string()).collect();
    assert!(freed >= 3 && !foes.is_empty(), "the shipped rules give something to share ({freed}, {foes:?})");

    // Act: the truck taken, and the same end told again
    let mut lines = Vec::new();
    let first = convoy_end(&cat, &mut c, n, End::Taken { surprised: true }, &mut lines);
    let told = lines.len();
    let again = convoy_end(&cat, &mut c, n, End::Taken { surprised: true }, &mut lines);

    // Assert
    assert_eq!((first, again), (Some(OpKind::Prisoners), None), "one convoy, one end");
    assert_eq!(rep(&c, "ratti"), freed, "their standing once");
    for g in &foes {
        assert_eq!(rep(&c, g), -freed / 3, "{g}, a foe of theirs");
    }
    assert_eq!((told, lines.len()), (1 + foes.len(), 1 + foes.len()), "the radio says each once");
}

#[test]
fn a_convoy_of_prisoners_is_only_met_on_the_sector_it_set_off_from() {
    // Arrange: a convoy just started two columns ahead, that goes back a sector if the tank goes elsewhere
    let (cat, mut c, _) = bare();
    let (n, back) = c.nodes.iter().filter(|x| x.col == 2 && !x.fin).find_map(|x| ops::convoy_next(&c, x.id).map(|b| (x.id, b))).expect("a sector with one behind it");
    let start = Op { kind: OpKind::Prisoners, node: n, left: ops::moves(&cat, OpKind::Prisoners), known: true, up: false };
    let convoy = |c: &Camp| c.ops.iter().find(|o| o.kind == OpKind::Prisoners).map(|o| o.node);

    // Act, assert: the tank goes to it, it waits there
    let mut met = c.clone();
    (met.ops, met.dest) = (vec![start.clone()], Some(n));
    ops::advance(&mut met, &cat);
    assert_eq!(ops::convoy_here(&met, n), Some(OpKind::Prisoners), "met where it set off");

    // Act, assert: the tank goes elsewhere, it moves; followed there, it is gone. A longer way (`ops_moves_prisoners`)
    // would have to keep the sector it set off from, whose people it carries
    c.ops = vec![start];
    ops::advance(&mut c, &cat);
    assert_eq!(convoy(&c), Some(back), "a sector behind");
    c.dest = Some(back);
    ops::advance(&mut c, &cat);
    assert_eq!(convoy(&c), None, "gone before the tank gets there");
}

#[test]
fn the_merchants_cargo_is_worth_more_to_their_friendship_given_back() {
    let cat = catalog();
    let (back_scrap, back_rep) = cargo(&cat, true);
    let (kept_scrap, kept_rep) = cargo(&cat, false);
    assert_eq!((back_scrap, back_rep), (50, 15));
    assert_eq!((kept_scrap, kept_rep), (70, -10));
    assert!(kept_scrap > back_scrap && kept_rep < 0, "kept: more scrap, their standing lost ({kept_scrap}, {kept_rep})");
}

#[test]
fn the_deals_have_their_price_and_their_faction() {
    let cat = catalog();
    assert_eq!([Deal::Sabotage, Deal::Jam, Deal::Toll].map(|d| d.price(&cat)), [60, 80, 50]);
    assert_eq!(Deal::Hide.price(&cat), 0, "the Free Peoples ask nothing of a friend");
    assert_eq!([Deal::Sabotage, Deal::Hide, Deal::Jam, Deal::Toll].map(Deal::faction), ["disertori", "coloni", "ratti", "mercanti"]);
}

#[test]
fn a_deal_needs_a_willing_faction_and_something_to_work_on() {
    let (cat, mut c, ahead) = bare();
    let friend = cat.r("factions.rep_friend") as i32;
    c.rep.clear();
    assert!(!deal_open(&cat, &c, Deal::Sabotage), "no operation known to sabotage");
    c.ops.push(Op { kind: OpKind::Fob, node: ahead[0], left: 2, known: true, up: false });
    assert!(deal_open(&cat, &c, Deal::Sabotage));
    c.rep.insert("disertori".into(), -friend);
    assert!(!deal_open(&cat, &c, Deal::Sabotage), "hostile deserters make no deal");
    assert!(!deal_open(&cat, &c, Deal::Hide), "the Free Peoples hide only a friend");
    c.rep.insert("coloni".into(), friend);
    assert!(deal_open(&cat, &c, Deal::Hide));
    assert!(!deal_open(&cat, &c, Deal::Jam), "no radio relay to silence");
    c.ops.push(Op { kind: OpKind::Relay, node: ahead[1], left: 1, known: true, up: false });
    assert!(!deal_open(&cat, &c, Deal::Jam), "a relay still being set up calls nobody yet");
    c.ops.last_mut().expect("the relay").up = true;
    assert!(deal_open(&cat, &c, Deal::Jam));
    c.ops.last_mut().expect("the relay").known = false;
    assert!(!deal_open(&cat, &c, Deal::Jam), "a relay nobody knows of is not offered");
    c.ops.last_mut().expect("the relay").known = true;
    c.rep.insert("ratti".into(), -friend);
    assert!(!deal_open(&cat, &c, Deal::Jam), "hostile rats make no deal");
    assert!(deal_open(&cat, &c, Deal::Toll));
}

#[test]
fn the_merchants_pay_the_toll_once_at_a_time_and_only_with_a_stage_of_the_great_road_ahead() {
    let (cat, mut c, _) = bare();
    c.rep.clear();
    assert!(deal_open(&cat, &c, Deal::Toll), "the great road is ahead");

    // paid, on the stage of the deal and then waiting for its own: not sold twice
    let here = c.cur;
    deal_made(&cat, &mut c, Deal::Toll, here);
    assert!(!deal_open(&cat, &c, Deal::Toll), "just paid");
    ops::carry_delay(&cat, &mut c, 0.0);
    assert!(!deal_open(&cat, &c, Deal::Toll), "paid, its stage still to come");
    let road: Vec<usize> = c.nodes.iter().filter(|n| n.road && !n.fin && n.id != here).map(|n| n.id).collect();
    assert!(ops::toll_here(&mut c, road[0]), "spent on its stage");
    assert!(deal_open(&cat, &c, Deal::Toll), "and to be paid again");

    // hostile, or with the great road all played, no deal
    let mut hostile = c.clone();
    hostile.rep.insert("mercanti".into(), -(cat.r("factions.rep_friend") as i32));
    assert!(!deal_open(&cat, &hostile, Deal::Toll), "hostile merchants make no deal");
    c.visited.extend(road);
    assert!(!deal_open(&cat, &c, Deal::Toll), "no stage of the great road left to play");
}

#[test]
fn the_merchants_toll_paid_takes_the_patrols_in_more_off_the_next_stage_of_the_great_road_alone() {
    // Arrange: the front reinforced on a sector off the great road and on two of the road
    let (cat, mut c, _) = bare();
    let road: Vec<usize> = c.nodes.iter().filter(|n| n.road && !n.fin && n.id != c.cur).map(|n| n.id).collect();
    let off = c.nodes.iter().find(|n| !n.road && !n.fin && n.id != c.cur).expect("a sector off the road").id;
    c.ops = [off, road[0], road[1]].map(|node| Op { kind: OpKind::Reinforce, node, left: 0, known: true, up: true }).to_vec();
    let plain = 0.4;
    let more = ops::patrols(&cat, &c, road[0], plain);
    assert!(more > plain, "reinforced, more patrols ({more})");
    // a stage's patrols, as the run sets them at its start (`campaign::prepare_run`)
    let stage = |c: &mut Camp, n: usize| if ops::toll_here(c, n) { plain } else { ops::patrols(&cat, c, n, plain) };

    // Act: the deal made on a stage, and that stage left
    let here = c.cur;
    deal_made(&cat, &mut c, Deal::Toll, here);
    ops::carry_delay(&cat, &mut c, 0.0);

    // Assert
    assert_eq!(stage(&mut c, off), more, "off the great road the toll does nothing, and waits");
    assert_eq!(stage(&mut c, road[0]), plain, "the next one of the great road: none in more");
    assert_eq!(stage(&mut c, road[1]), more, "that one alone");
}

#[test]
fn the_deserters_never_sabotage_the_operation_on_the_stage_being_played() {
    // Arrange: every kind of operation, known and under way
    for kind in OpKind::STARTS.into_iter().chain([OpKind::Siege]) {
        let (cat, mut c, ahead) = bare();
        c.rep.clear();
        c.pressure = 3;
        let (here, far) = (c.cur, *ahead.last().expect("a sector ahead"));
        let on = |node: usize| Op { kind, node, left: 2, known: true, up: false };

        // Act, assert: the only one known is before the tank's eyes, no deal and nothing stopped
        c.ops = vec![on(here)];
        assert!(!deal_open(&cat, &c, Deal::Sabotage), "{kind:?} on this stage alone: not offered");
        assert_eq!(deal_made(&cat, &mut c, Deal::Sabotage, here), None, "{kind:?}: nothing to sabotage");
        assert_eq!((c.ops.clone(), c.pressure), (vec![on(here)], 3), "{kind:?}: still under way");

        // Act, assert: another one on a sector farther on, that is the one sabotaged
        c.ops.push(on(far));
        assert!(deal_open(&cat, &c, Deal::Sabotage), "{kind:?} on another sector: offered");
        assert_eq!(deal_made(&cat, &mut c, Deal::Sabotage, here), Some(far), "{kind:?}: the other one");
        assert_eq!((c.ops.clone(), c.pressure), (vec![on(here)], 2), "{kind:?}: this stage's untouched");
    }
}

#[test]
fn the_deals_work_on_the_save() {
    let (cat, mut c, ahead) = bare();
    c.ops.push(Op { kind: OpKind::Supply, node: ahead[1], left: 2, known: true, up: false });
    c.ops.push(Op { kind: OpKind::Fob, node: ahead[0], left: 2, known: true, up: false });
    c.ops.push(Op { kind: OpKind::Prisoners, node: ahead[2], left: 2, known: false, up: false });
    c.pressure = 2;
    let here = c.cur;
    assert_eq!(deal_made(&cat, &mut c, Deal::Sabotage, here), Some(ahead[0]), "the nearest known one");
    assert_eq!(c.pressure, 1);
    assert!(c.ops.iter().all(|o| o.node != ahead[0]));
    deal_made(&cat, &mut c, Deal::Hide, here);
    deal_made(&cat, &mut c, Deal::Jam, here);
    deal_made(&cat, &mut c, Deal::Toll, here);
    assert_eq!(c.q.get(HIDE_KEY).copied(), Some(cat.r("factions.hide_s") as i32));
    let jam = cat.r("factions.jam_stages") as i32;
    assert_eq!((c.q.get(JAM_KEY).copied(), c.q.get(TOLL_KEY).copied()), (Some(jam + 1), Some(1)), "the stage being played counted on top");
}

#[test]
fn the_rats_silence_the_relays_on_the_next_stage_and_no_longer() {
    // Arrange: a known relay in force on the next sector, whose stage it brings the hunters sooner on
    let (cat, mut c, ahead) = bare();
    assert_eq!(cat.r("factions.jam_stages"), 1.0, "the test follows one stage of silence");
    c.wave_delay_s = 0.0;
    let n = ahead[0];
    let plain = ops::stage_clock(&cat, &c, n);
    c.ops.push(Op { kind: OpKind::Relay, node: n, left: 0, known: true, up: true });
    let cut = ops::stage_clock(&cat, &c, n);
    assert!(cut < plain, "the relay brings the hunters sooner ({cut} < {plain})");

    // Act: the deal made on the stage being played, and that stage left
    let here = c.cur;
    deal_made(&cat, &mut c, Deal::Jam, here);
    ops::carry_delay(&cat, &mut c, 0.0);

    // Assert: the next stage's clock without the relay
    assert_eq!(ops::stage_clock(&cat, &c, n), plain, "silenced on the next stage");

    // Act, assert: that one left too, the relay is heard again
    ops::carry_delay(&cat, &mut c, 0.0);
    assert_eq!(ops::stage_clock(&cat, &c, n), cut, "a stage only");
}

#[test]
fn a_friend_next_to_an_operation_tells_of_it() {
    let (cat, mut c, ahead) = bare();
    let n = ahead[0];
    c.ops.push(Op { kind: OpKind::Relay, node: n, left: 1, known: false, up: false });
    c.rep.clear();
    let m = c.nodes[n].next[0];
    settle(&mut c, m, "mercanti", "tranquillo");
    assert!(friends_tell(&cat, &mut c).is_empty(), "a neutral faction keeps it to itself");
    c.rep.insert("mercanti".into(), cat.r("factions.rep_friend") as i32);
    assert_eq!(friends_tell(&cat, &mut c), vec![0]);
    assert!(c.ops[0].known);
    assert!(friends_tell(&cat, &mut c).is_empty(), "told once");
}

/// A world of quiet factions, all of middle strength (none spreads, none pulls back), the Horde's front far behind.
fn quiet_world() -> (Catalog, Camp, Vec<usize>) {
    let (cat, mut c, ahead) = bare();
    for x in c.fac.values_mut() {
        (x.str, x.alive, x.lost) = (3, true, 0);
    }
    c.front = -1.0e9;
    (cat, c, ahead)
}

#[test]
fn a_settlement_the_horde_can_besiege_falls_only_to_its_siege_not_by_its_crisis() {
    let (cat, mut c, ahead) = quiet_world();
    let turns = cat.r("campaign.crisis_turns") as u32 + 2;
    let (free, stalls) = (ahead[0], ahead[1]);
    settle(&mut c, free, "coloni", "crisi");
    settle(&mut c, stalls, "mercanti", "crisi");
    for _ in 0..turns {
        world_turn(&mut c, &cat);
    }
    assert_eq!((c.nodes[free].st.as_deref(), c.nodes[free].faction.as_deref()), (Some("crisi"), Some("coloni")), "still standing, still theirs");
    assert_eq!(fac_str(&c, "coloni"), 3, "no strength lost to a crisis alone");
    assert!(matches!(c.nodes[stalls].st.as_deref(), Some("occupato" | "distrutto")), "the merchants' stalls still fall: {:?}", c.nodes[stalls].st);
}

#[test]
fn a_settlement_the_horde_holds_is_not_lost_again_when_the_front_reaches_it() {
    let (cat, mut c, ahead) = quiet_world();
    let n = ahead[0];
    settle(&mut c, n, "ratti", "crisi");
    siege_fallen(&cat, &mut c, n);
    let (str0, lost0) = (fac_str(&c, "ratti"), c.fac["ratti"].lost);
    c.front = 1.0e9;
    world_turn(&mut c, &cat);
    assert!(c.nodes[n].lost, "behind the front");
    assert_eq!((fac_str(&c, "ratti"), c.fac["ratti"].lost), (str0, lost0), "the rats paid for it once, at the siege");
    assert!(!c.news.iter().any(|x| x.t.contains("L'Orda ha travolto")), "nothing razed: the Horde held it already");
}

#[test]
fn a_strong_faction_does_not_raid_a_settlement_the_horde_holds() {
    let (cat, mut c, ahead) = quiet_world();
    let held = ahead[0];
    let next = c.nodes[held].next.iter().copied().find(|&m| m != c.cur && Some(m) != c.dest && !c.nodes[m].fin).expect("a neighbour");
    settle(&mut c, held, "coloni", "crisi");
    siege_fallen(&cat, &mut c, held);
    settle(&mut c, next, "mercanti", "tranquillo");
    c.fac.get_mut("mercanti").expect("the merchants").str = 5;
    for _ in 0..60 {
        world_turn(&mut c, &cat);
        assert_eq!(c.nodes[held].st.as_deref(), Some("occupato"), "the Horde's, not raided back into a crisis");
        assert!(ops::horde_holds(&c, held));
    }
}

/// A campaign with nothing on it, a village of the Free Peoples' (`st`) on sector `v` and an outpost of the Horde's,
/// built or not, on sector `n`.
fn outpost_by(n: usize, v: usize, st: &str, up: bool) -> (Catalog, Camp) {
    let (cat, mut c, _) = bare();
    c.rep.clear();
    c.ops.clear();
    settle(&mut c, v, "coloni", st);
    c.ops.push(Op { kind: OpKind::Fob, node: n, left: u32::from(!up), known: true, up });
    (cat, c)
}

#[test]
fn an_outpost_gone_by_a_village_of_the_free_peoples_is_thanked_for_and_its_foes_lose_a_third() {
    let (cat, _, ahead) = bare();
    let n = ahead[0];
    let next = bare().1.nodes[n].next[0];
    let far = ahead.iter().copied().find(|&m| !ops::beside(&bare().1, n, m)).expect("a sector ahead not beside it");
    let rep = cat.r("factions.outpost_rep").round() as i32;
    assert!(rep > 0);
    for (v, st, paid) in [(n, "tranquillo", true), (next, "tranquillo", true), (next, "crisi", true), (far, "tranquillo", false), (next, "distrutto", false), (next, "occupato", false)] {
        let (cat, mut c) = outpost_by(n, v, st, true);
        let mut lines = Vec::new();
        let got = hooks::outpost_gone(&cat, &mut c, n, &mut lines);
        assert_eq!(got, paid.then_some(v), "village on {v}, {st}");
        assert_eq!(c.rep.get("coloni").copied().unwrap_or(0), if paid { rep } else { 0 }, "village on {v}, {st}");
        assert_eq!(c.rep.get("mercanti").copied().unwrap_or(0), if paid { -rep / 3 } else { 0 }, "their foes, village on {v}, {st}");
        assert_eq!(lines.is_empty(), !paid);
    }
    // another faction's settlement beside it thanks nobody
    let (cat, mut c) = outpost_by(n, next, "tranquillo", true);
    settle(&mut c, next, "ratti", "tranquillo");
    assert_eq!(hooks::outpost_gone(&cat, &mut c, n, &mut Vec::new()), None);
}

#[test]
fn an_outpost_stopped_by_the_stages_mission_is_thanked_for_once() {
    let n = bare().2[0];
    let (cat, mut c) = outpost_by(n, n, "tranquillo", false);
    let mut lines = Vec::new();
    assert_eq!(ops::stop_here(&cat, &mut c, n, &mut lines), Some(OpKind::Fob));
    let rep = cat.r("factions.outpost_rep").round() as i32;
    assert_eq!(c.rep.get("coloni").copied(), Some(rep));
    assert_eq!(ops::stop_here(&cat, &mut c, n, &mut lines), None, "off the list, nothing more to stop");
    assert_eq!(c.rep.get("coloni").copied(), Some(rep), "thanked for once");
}

#[test]
fn the_army_thanks_only_for_a_relay_taken_whole() {
    let (cat, mut c, _) = bare();
    c.rep.clear();
    let mut lines = Vec::new();
    hooks::relay_whole(&cat, &mut c, false, &mut lines);
    assert!(c.rep.values().all(|v| *v == 0) && lines.is_empty(), "destroyed, no thanks");
    hooks::relay_whole(&cat, &mut c, true, &mut lines);
    let rep = cat.r("factions.relay_rep").round() as i32;
    assert!(rep > 0);
    assert_eq!((c.rep.get("esercito").copied(), c.rep.get("disertori").copied()), (Some(rep), Some(-rep / 3)));
    assert!(!lines.is_empty());
}

#[test]
fn the_deserters_know_the_leader_only_with_a_hunt_on_our_track_and_himself_to_come() {
    let (cat, mut c, ahead) = bare();
    c.rep.clear();
    c.ops.clear();
    let open = |c: &Camp, wave: bool| hooks::tip_open(&cat, c, hooks::Tip::Leader, wave);
    assert!(!open(&c, true), "no hunt");
    c.ops.push(Op { kind: OpKind::Hunt, node: ahead[0], left: 1, known: true, up: false });
    assert!(!open(&c, true), "a hunt still setting off is not on our track");
    assert_eq!(hooks::leader_told(&mut c), None);
    (c.ops[0].up, c.ops[0].known) = (true, false);
    assert!(open(&c, true));
    assert!(!open(&c, false), "he is on the stage already");
    assert_eq!(hooks::leader_told(&mut c), Some(ops::hunt_name(&c)));
    assert!(c.ops[0].known, "told, the hunt is known");
    assert!(open(&c, true), "known, there is still where he comes in from");
    c.rep.insert("disertori".into(), -60);
    assert!(!open(&c, true), "hostile, they say nothing");
}

#[test]
fn the_merchants_news_make_known_the_nearest_operation_not_known_yet() {
    let (cat, mut c, ahead) = bare();
    c.rep.clear();
    c.ops.clear();
    let here = c.cur;
    let far = *ahead.iter().max_by_key(|&&n| ops::steps(&c, here, n)).expect("a sector ahead");
    assert!(ops::steps(&c, here, far) > ops::steps(&c, here, ahead[0]));
    let op = |node, known| Op { kind: OpKind::Relay, node, left: 0, known, up: true };
    c.ops.push(op(ahead[1], true));
    assert!(!hooks::tip_open(&cat, &c, hooks::Tip::News, true), "all known, nothing to sell");
    assert_eq!(hooks::news_told(&cat, &mut c, here), None);
    c.ops.extend([op(far, false), op(ahead[0], false)]);
    assert!(hooks::tip_open(&cat, &c, hooks::Tip::News, false), "whatever the stage's waves");
    let (place, what) = hooks::news_told(&cat, &mut c, here).expect("news");
    assert_eq!(place, c.region_name(&cat, ahead[0]));
    assert!(what.contains(OpKind::Relay.name()), "{what}");
    assert_eq!(c.ops.iter().map(|o| o.known).collect::<Vec<_>>(), [true, false, true], "one operation a purchase, the nearest");
    c.rep.insert("mercanti".into(), -60);
    assert!(!hooks::tip_open(&cat, &c, hooks::Tip::News, true), "hostile, they sell nothing");
}
