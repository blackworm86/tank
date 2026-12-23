//! «Scorta alla carovana» (design/fazioni.md §4.1, §6.1, step F4; `campaign::caravan::escort`): the rules alone. When
//! the caravan stands pinned and for how long, where the ambush lies, how the escort ends and what each end pays or
//! costs on the save. The whole trip with an ambush on its road is in tests/faction_caravan.rs. The amounts are the
//! shipped `factions.escort_*`.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::{
        caravan::{
            Caravan, Phase,
            escort::{End, Escort, Limits, beyond, halts, in_sight, spot, step, verdict},
        },
        catalog::Catalog,
        encounters::Encounters,
        factions::fprice,
        factobj::{FKind, FacObjs, How, Pay, act_of, first_state, has_room, hooks, join_escort, pays},
        hidden::{Hid, HiddenObjs, Kind, State},
        ops::{SUPPLY_KEY, carry_delay},
        region::Camp,
    },
    content::data::load,
    systems::pathing::NavGrid,
};

fn catalog() -> Catalog {
    Catalog::from_content(&load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0)
}

#[test]
fn the_caravan_is_pinned_by_a_man_near_it_and_never_longer_than_the_rule() {
    let (near, far) = (Vec2::new(30.0, 0.0), Vec2::new(40.0, 0.0));
    assert!(halts(Vec2::ZERO, [far, near], 35.0, 0.0, 90.0));
    assert!(!halts(Vec2::ZERO, [far], 35.0, 0.0, 90.0), "nobody near");
    assert!(!halts(Vec2::ZERO, [], 35.0, 0.0, 90.0), "nobody left");
    assert!(!halts(Vec2::ZERO, [near], 35.0, 90.0, 90.0), "long enough: it breaks through");
}

#[test]
fn the_ambush_lies_beyond_the_market_by_its_share_of_the_way_left() {
    let way = [Vec2::ZERO, Vec2::new(0.0, 100.0), Vec2::new(0.0, 160.0), Vec2::new(40.0, 160.0)];
    // from the market (the second point) 100 m are left: 60 up, 40 across
    assert_eq!(beyond(&way, 1, 0.5), Some((Vec2::new(0.0, 150.0), Vec2::Y)));
    assert_eq!(beyond(&way, 1, 0.8), Some((Vec2::new(20.0, 160.0), Vec2::X)));
    assert_eq!(beyond(&way, 3, 0.5), None, "no way left");
}

#[test]
fn the_ambush_lies_where_it_sees_the_road_and_away_from_our_friends() {
    // Arrange: a straight road up the middle of flat ground, 100 m from the market to the exit, the ambush asked for
    // half way and 12 m off it
    let way = [Vec2::new(60.5, 10.5), Vec2::new(60.5, 60.5), Vec2::new(60.5, 110.5)];
    let find = |nav: &NavGrid, friends: &[Vec2]| spot(nav, &way, 0, 0.5, 12.0, 30.0, 1.7, friends, 40.0);
    let mut nav = NavGrid::flat(120, 1.0);

    // Act, assert: open ground, half way
    let open = find(&nav, &[]).expect("a place on open ground");
    assert!((open.y - 60.5).abs() < 0.1 && ((open.x - 60.5).abs() - 12.0).abs() < 0.1, "{open}");
    // a wall between that side and the road: the other side
    let wall_x = if open.x < 60.5 { 54 } else { 66 };
    for z in 0..120 {
        let i = nav.idx_of(IVec2::new(wall_x, z));
        nav.top[i] = 6.0;
    }
    assert!(!in_sight(&nav, open, way[1], 1.7));
    let other = find(&nav, &[]).expect("the other side");
    assert!((other.x < 60.5) != (open.x < 60.5) && in_sight(&nav, other, way[1], 1.7), "{open} then {other}");
    // a friend of ours at the market: it keeps `clear_m` from him; friends all along the road: the farthest from them
    let nav = NavGrid::flat(120, 1.0);
    let friend = Vec2::new(60.5, 30.5);
    assert!(find(&nav, &[friend]).expect("up the road").distance(friend) >= 40.0);
    let near = |p: Vec2, f: &[Vec2]| f.iter().map(|x| x.distance(p)).fold(f32::INFINITY, f32::min);
    let all: Vec<Vec2> = (0..6).map(|i| Vec2::new(50.5, 10.5 + 20.0 * i as f32)).collect();
    let p = find(&nav, &all).expect("still an ambush");
    assert!(p.x > 60.5 && near(p, &all) < 40.0, "across the road from them: {p}");
}

#[test]
fn how_the_escort_ends() {
    assert_eq!(verdict(Phase::Leaving, true, false), None, "still on the stage");
    assert_eq!(verdict(Phase::Gone, true, false), Some(End::Paid));
    assert_eq!(verdict(Phase::Gone, false, false), Some(End::Alone));
    assert_eq!(verdict(Phase::Lost, true, false), Some(End::Lost));
    for p in [Phase::Market(1.0), Phase::Leaving, Phase::Gone, Phase::Lost] {
        assert_eq!(verdict(p, true, true), Some(End::Off), "robbed: {p:?}");
    }
}

#[test]
fn the_tank_is_its_escort_by_the_ambush_or_by_the_caravan_on_its_way_out() {
    // Arrange: the ambush 100 m up, the caravan at the origin; near is 60 m, pinned at 35
    let far = Vec2::new(500.0, 0.0);
    let l = Limits { near_m: 60.0, halt_m: 35.0, hold_s: 2.0, max_s: 90.0 };
    let run = |phase: Phase, tank: Vec2| {
        let mut c = Caravan { phase, escort: Some(Escort { at: Vec2::new(0.0, 100.0), ..Default::default() }), ..Default::default() };
        let end = step(&mut c, Vec2::ZERO, tank, &[Vec2::new(0.0, 30.0)], true, false, 0.5, &l);
        (c.escort.unwrap(), end)
    };

    // Act, assert: at the market the tank beside it is a customer, not its escort; nor is the caravan pinned there
    let (e, end) = run(Phase::Market(9.0), Vec2::new(5.0, 0.0));
    assert!(!e.came && !e.halted && end.is_none());
    // on its way out: pinned, its time counted, the tank by it
    let (e, _) = run(Phase::Leaving, Vec2::new(5.0, 0.0));
    assert!(e.came && e.halted && (e.halted_s - 0.5).abs() < 1e-6);
    // the ambush looked for before the caravan leaves
    assert!(run(Phase::Waiting, Vec2::new(0.0, 60.0)).0.came);
    assert!(!run(Phase::Leaving, far).0.came);
    // the end is told once
    let mut c = Caravan { phase: Phase::Gone, escort: Some(Escort { came: true, at: far, ..Default::default() }), ..Default::default() };
    let mut once = || step(&mut c, Vec2::ZERO, Vec2::ZERO, &[], false, false, 0.5, &l);
    assert_eq!((once(), once()), (Some(End::Paid), None));
    // out of their sight it keeps its head down for `hold_s` more, not a moment with none of them left
    let pinned = || Caravan { phase: Phase::Leaving, escort: Some(Escort { at: far, hold_s: 2.0, halted: true, ..Default::default() }), ..Default::default() };
    let mut frames = |standing: bool| {
        let mut c = pinned();
        (0..10).take_while(|_| step(&mut c, Vec2::ZERO, Vec2::ZERO, &[], standing, false, 0.5, &l).is_none() && c.escort.unwrap().halted).count()
    };
    assert_eq!((frames(true), frames(false)), (3, 0));
}

#[test]
fn seen_through_it_pays_scrap_lower_prices_and_news() {
    let cat = catalog();
    assert_eq!(first_state(FKind::Escort, None), State::Found, "it calls on the radio");
    assert_eq!(act_of(End::Paid.act()), Some((FKind::Escort, How::Won)));
    for e in [End::Alone, End::Lost, End::Off] {
        assert_eq!(act_of(e.act()), None, "{e:?} pays nothing");
    }
    let p = pays(&cat, FKind::Escort, How::Won);
    assert!(p.iter().any(|x| matches!(x, Pay::Scrap(v) if *v > 0)) && p.contains(&Pay::News), "{p:?}");
    assert!(p.contains(&Pay::Cheaper(3)), "for three stages: {p:?}");
}

#[test]
fn the_merchants_prices_are_a_tenth_lower_for_three_stages_and_only_theirs() {
    // Arrange: a sector of nobody's, the Merchants neutral
    let cat = catalog();
    let mut c = Camp::new(&cat, 7);
    let mut n = c.nodes[1].clone();
    (n.faction, n.st, n.road) = (None, None, false);
    for f in ["mercanti", "coloni"] {
        c.rep.insert(f.into(), 0);
    }
    assert_eq!(fprice(&cat, &c, &n, "mercanti", 100), 100);

    // Act
    hooks::escort_paid(&mut c, cat.r("factions.escort_disc_stages") as i32);

    // Assert: what is left of this stage, then three more
    for stage in 0..4 {
        assert_eq!((fprice(&cat, &c, &n, "mercanti", 100), fprice(&cat, &c, &n, "coloni", 100)), (90, 100), "stage {stage}");
        assert!(!hooks::stage_left(&cat, &mut c));
    }
    assert_eq!(fprice(&cat, &c, &n, "mercanti", 100), 100);
}

#[test]
fn a_caravan_lost_or_left_behind_is_a_convoy_of_supplies_for_the_horde() {
    let cat = catalog();
    let stages = cat.r("campaign.ops_supply_stages") as i32;
    let fresh = || {
        let mut c = Camp::new(&cat, 7);
        c.pressure = 0;
        c.q.remove(SUPPLY_KEY);
        hooks::escort_asked(&mut c);
        c
    };
    // a stage left as the game leaves it
    let leave = |c: &mut Camp| {
        carry_delay(&cat, c, 0.0);
        hooks::stage_left(&cat, c)
    };

    // Act, assert: destroyed on the stage, the next stages have the rockets in full
    let mut c = fresh();
    hooks::cargo_lost(&cat, &mut c, true);
    hooks::escort_closed(&mut c);
    assert!(!leave(&mut c), "lost once only");
    assert_eq!((c.pressure, c.q.get(SUPPLY_KEY).copied()), (1, Some(stages)));
    // left behind: the same
    let mut c = fresh();
    assert!(leave(&mut c));
    assert_eq!((c.pressure, c.q.get(SUPPLY_KEY).copied()), (1, Some(stages)));
    assert!(!leave(&mut c), "told once");
    // seen through: nothing for the Horde
    let mut c = fresh();
    hooks::escort_closed(&mut c);
    assert!(!leave(&mut c));
    assert_eq!((c.pressure, c.q.get(SUPPLY_KEY)), (0, None));
}

#[test]
fn the_escort_takes_a_place_among_the_stages_objectives_only_if_there_is_one() {
    let cat = catalog();
    let enc = Encounters::default();
    let (mut hid, mut fo) = (HiddenObjs::default(), FacObjs::default());
    let n = rustline::campaign::hidden::count(&cat, rustline::campaign::sector::sector_tier(1));
    hid.list = (0..n).map(|i| Hid::new(Kind::Camp, Vec2::ZERO, "campo", "", i)).collect();
    assert!(has_room(&cat, &fo, &enc, None));

    // Act
    join_escort(&cat, &mut hid, &mut fo, Vec2::new(50.0, 60.0), 1);

    // Assert: in place of the last camp, found, at the market; and no room for another on the road
    assert_eq!(hid.list.len(), n);
    let h = hid.list.last().unwrap();
    assert_eq!((h.kind, h.state, h.at, h.name.as_str()), (Kind::Faction, State::Found, Vec2::new(50.0, 60.0), FKind::Escort.name()));
    assert_eq!((fo.list[0].kind, fo.list[0].hid), (FKind::Escort, n - 1));
    assert!(!has_room(&cat, &fo, &enc, None), "obj_fac_max is one on the road");
}
