//! The Merchants' caravan on its stage (design/fazioni.md §6.1, step F4, `campaign::caravan`): which stages have one,
//! its way and its stop, the trailer drawn along behind the tractor, its trip's phases, the one life of the two, and a
//! whole trip on a stage of the great road of a shipped campaign: off, half way its market with the merchant behind
//! the counter, then out. The amounts are the shipped `factions.caravan_*`.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use bevy::prelude::*;
use rustline::{
    campaign::{
        CampaignRun, ScreenMode,
        caravan::{self, Caravan, Caravans, MERCHANTS, Phase, SHOP, TRAILER, TRUCK, WINDOW},
        catalog::Catalog,
        encounters::Encounters,
        factobj::FacObjs,
        hidden::HiddenObjs,
        new_save,
        region::Camp,
        runsave::{SaveAt, sector_seed},
        sector_stage,
    },
    config::GameConfig,
    content::data::{Content, load},
    presentation::transport_view::{look_key, model_of},
    systems::{
        combat::{Battle, ForeignRound, Rules, Target, field_eyes},
        infantry::{Infantry, Side, Soldier, Squad},
        mission::{Mission, Outcome},
        pathing::NavGrid,
        tank::{Ground, Tank},
        transport::{self, Transports},
    },
    world::{MapLand, VoxelMap, geography::MapPick, modular},
};

const DT: f32 = 1.0 / 60.0;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn shipped() -> (GameConfig, Content, Catalog) {
    let c = load(&root().join("data")).expect("data/ loads").0;
    let cat = Catalog::from_content(&c);
    (GameConfig::load(&root().join("config/game.toml")).expect("config/game.toml loads"), c, cat)
}

/// A campaign, and one of its sectors on the great road (not the last stand, no convoy of the Horde's).
fn on_the_road(cat: &Catalog) -> (Camp, usize) {
    let c = Camp::new(cat, 7);
    let n = (1..c.nodes.len()).find(|&n| c.nodes[n].road && !c.nodes[n].fin).expect("a sector on the great road");
    (c, n)
}

#[test]
fn a_caravan_is_met_only_on_the_great_road_with_the_merchants_alive_and_not_hostile() {
    let (_, _, cat) = shipped();
    let (c, n) = on_the_road(&cat);
    let p = cat.r("factions.caravan_p");
    assert!(p > 0.0 && p < 1.0, "some stages of the road, not all: {p}");
    assert!(caravan::met(&cat, &c, n, p - 0.01));
    assert!(!caravan::met(&cat, &c, n, p), "past its share of the stages: none");
    let off = (1..c.nodes.len()).find(|&n| !c.nodes[n].road && !c.nodes[n].fin).expect("a sector off the road");
    assert!(!caravan::met(&cat, &c, off, 0.0), "off the great road");
    let mut hostile = c.clone();
    hostile.rep.insert(MERCHANTS.into(), -100);
    assert!(!caravan::met(&cat, &hostile, n, 0.0), "the Merchants hostile");
    let mut dead = c.clone();
    dead.fac.get_mut(MERCHANTS).expect("the Merchants' strength").alive = false;
    assert!(!caravan::met(&cat, &dead, n, 0.0), "no Merchants left");
}

#[test]
fn its_way_goes_to_the_exit_and_its_stop_is_near_the_middle_where_there_is_level_ground() {
    let road: Vec<Vec2> = (0..=160).map(|k| Vec2::new(20.0, 20.0 + k as f32)).collect();
    let way = caravan::way(&road, Vec2::new(20.0, 180.0), 10.0);
    assert_eq!((way[0], way[way.len() - 1]), (Vec2::new(20.0, 20.0), Vec2::new(20.0, 180.0)));
    // the road the other way round: the same way
    let back: Vec<Vec2> = road.iter().rev().copied().collect();
    assert_eq!(caravan::way(&back, Vec2::new(20.0, 180.0), 10.0)[0], Vec2::new(20.0, 20.0));
    // level all along: its middle; a scarp there: the nearest point clear of it
    let mut nav = NavGrid::flat(200, 1.0);
    let mid = caravan::stop_at(&nav, &way, 4.0);
    assert!((way[mid].y - 100.0).abs() <= 5.0, "{}", way[mid]);
    for z in 90..112 {
        for x in 21..26 {
            let c = nav.cell_at(Vec2::new(x as f32 + 0.5, z as f32 + 0.5)).unwrap();
            let i = nav.idx_of(c);
            nav.top[i] += 2.0;
        }
    }
    let clear = caravan::stop_at(&nav, &way, 4.0);
    assert!(way[clear].y < 90.0 - 3.0 || way[clear].y > 111.0 + 3.0, "by the scarp at {}", way[clear]);
    assert!((50.0..=150.0).contains(&way[clear].y), "{}", way[clear]);
}

#[test]
fn the_trailer_follows_the_pin_at_its_bars_length_and_cuts_the_corner() {
    // Arrange: hitched straight behind a tractor going +z, which then turns a right angle to +x
    let straight = caravan::pin(Vec2::new(50.0, 50.0), 0.0);
    let (mut f, mut r) = (straight - Vec2::Y * caravan::BAR_M, straight - Vec2::Y * (caravan::BAR_M + caravan::FRONT_M + caravan::REAR_M));
    let mut side = f32::MIN;
    for k in 0..600 {
        let s = k as f32 * 0.1;
        let pin = if s < 20.0 { straight + Vec2::Y * s } else { straight + Vec2::new(s - 20.0, 20.0) };
        // Act
        (f, r) = caravan::tow(pin, f, r);
        // Assert: never longer nor shorter than its bars
        assert!((f.distance(pin) - caravan::BAR_M).abs() < 1e-3 && (f.distance(r) - caravan::FRONT_M - caravan::REAR_M).abs() < 1e-3);
        side = side.max(r.x - straight.x);
        if s < 20.0 {
            assert!((r.x - straight.x).abs() < 1e-3, "straight behind it");
        } else if s < 24.0 {
            assert!(r.y <= pin.y + 1e-3, "inside the corner, never past it");
        }
    }
    let (at, hd) = caravan::trailer_pose(f, r);
    assert!((hd - std::f32::consts::FRAC_PI_2).abs() < 0.02, "round the corner and straight again: {hd}");
    assert!((at.y - (straight.y + 20.0)).abs() < 0.1 && side > 20.0);
}

#[test]
fn the_trip_goes_off_stops_for_its_market_and_leaves_and_a_loss_ends_it() {
    use Phase::*;
    let n = |p, now, stop, end, wary, alive| caravan::next(p, now, 45.0, 90.0, stop, end, wary, alive);
    assert_eq!(n(Waiting, 44.0, false, false, false, true), Waiting);
    assert_eq!(n(Waiting, 45.0, false, false, false, true), Going);
    assert_eq!(n(Going, 100.0, false, false, false, true), Going);
    assert_eq!(n(Going, 100.0, true, false, false, true), Market(190.0));
    assert_eq!(n(Going, 100.0, true, false, true, true), Leaving, "hostile by now: no market");
    assert_eq!(n(Market(190.0), 189.0, true, false, false, true), Market(190.0));
    assert_eq!(n(Market(190.0), 190.0, true, false, false, true), Leaving);
    assert_eq!(n(Market(190.0), 120.0, true, false, true, true), Leaving, "robbed: it goes at once");
    assert_eq!(n(Leaving, 200.0, false, true, false, true), Gone);
    for p in [Waiting, Going, Market(190.0), Leaving] {
        assert_eq!(n(p, 100.0, false, false, false, false), Lost);
    }
    assert_eq!(n(Gone, 100.0, false, false, false, false), Gone, "off the stage it cannot be lost");
}

#[test]
fn the_road_trains_models_are_in_the_game_and_a_wreck_has_its_own() {
    let (cfg, content, _) = shipped();
    let mut tr = Transports::default();
    tr.read(&content, &cfg.infantry.ride);
    for id in [TRUCK, TRAILER] {
        let d = tr.defs.iter().find(|d| d.id == id).unwrap_or_else(|| panic!("{id} in the data"));
        assert!(d.seats_at.is_empty(), "no riders of ours on {id}");
        assert_eq!(d.range > 0.0, id == TRUCK, "the gun is the tractor's");
        assert_ne!(look_key(&cfg.infantry.ride, id, None, true), look_key(&cfg.infantry.ride, id, None, false));
        for alive in [true, false] {
            for look in [None, Some(SHOP)] {
                let key = look_key(&cfg.infantry.ride, id, look, alive);
                let path = model_of(&cfg, &key).unwrap_or_else(|| panic!("no model for {key}"));
                assert!(root().join("assets").join(path).exists(), "{path}");
            }
        }
    }
    // our jeep has no wreck of its own: its model charred, as before
    assert_eq!(look_key(&cfg.infantry.ride, "jeep", None, false), "jeep");
}

struct Flat;
impl Ground for Flat {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..200.0).contains(&x) && (0.0..200.0).contains(&z)).then_some((1.0, 0.0))
    }
}

#[test]
fn the_road_trains_gun_tells_the_horde_of_nobody_of_ours_and_the_road_train_is_no_eye_of_ours() {
    // Arrange: two raiders, the tank out of their sight, a round of a mounted gun that hits one of them
    let (cfg, ..) = shipped();
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let told = |faction: bool| {
        let at = Vec2::new(190.0, 190.0);
        let man = |p: Vec2| Soldier::new(0, p, 1.0, 0.0, 1e6);
        let mut inf = Infantry { squads: vec![Squad::new(Side::Raider, vec![man(at), man(at + Vec2::X)])], nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
        let mut b = Battle::new(&cfg.combat, 7);
        b.add_band(&cfg.ai, 0, 2, 2, vec![at]);
        let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
        (tank.pos, tank.speed) = (Vec2::splat(10.0), 0.0);
        let from = Vec3::new(160.0, 3.0, 190.0);
        b.carried.push(ForeignRound { from, to: Vec3::new(at.x, 2.0, at.y), target: Target::Man(0, 0), hit: true, damage: 5.0, sup: 0.0, faction });
        b.step(&r, &mut inf, &tank, None, DT);
        assert!(inf.squads[0].soldiers[0].hp < 1e6, "the round hits");
        // our eyes: the tank alone, whatever the transports
        assert_eq!(field_eyes(&r, &inf, &tank, true).len(), 1);
        b.bands[0].contact.is_some()
    };

    // Act, assert
    assert!(told(false), "one of our transports' guns gives us away");
    assert!(!told(true), "the Merchants' gun does not");
}

/// A stage of the great road of a shipped campaign with the caravan set down on it, the tank 20 m from the road's start.
fn stage(cfg: &GameConfig, content: &Content, cat: &Catalog, tr: &mut Transports) -> (Camp, usize, VoxelMap, MapLand, NavGrid, Caravan, Vec2) {
    for seed in 1..=10u32 {
        let camp = Camp::new(cat, seed * 7919 | 1);
        for n in (1..camp.nodes.len()).filter(|&n| camp.nodes[n].road && !camp.nodes[n].fin) {
            let Some(c) = sector_stage(Path::new(&root()), cat, &camp, n).unwrap() else { continue };
            let Ok((map, land)) = modular::generate(cfg, &c, sector_seed(camp.seed, n) as u32, &mut |_| {}) else { continue };
            let road: Vec<Vec2> = land.roads.main.iter().map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5)).collect();
            let Some(&exit) = road.last() else { continue };
            let nav = NavGrid::from_map(&map, &cfg.pathing);
            let way = caravan::way(&road, exit, cat.r("factions.caravan_step_m") as f32);
            if let Some(cv) = caravan::set_down(cfg, content, &map, &nav, tr, way, road[0], &[], cat.r("factions.caravan_room_m") as f32) {
                println!("tappa {n} della campagna {seed}: {} punti di strada, mercato al {}", cv.way.len(), cv.stop);
                return (camp, n, map, land, nav, cv, exit);
            }
        }
    }
    panic!("no stage with a caravan in ten campaigns");
}

/// The stage of [`stage`] as the game holds it while it is played, nobody on it but the caravan (and its schedule).
fn played(cfg: &GameConfig, content: Content, cat: &Catalog) -> (World, Schedule) {
    let mut tr = Transports::default();
    let (camp, n, map, land, nav, cv, exit) = stage(cfg, &content, cat, &mut tr);
    let run = CampaignRun {
        save: new_save(&cat, camp, None, SaveAt::Sector, n, "light"),
        cat: cat.clone(),
        path: PathBuf::new(),
        auto: None,
        screen: ScreenMode::Shut,
        dirty: false,
        msg: String::new(),
        scrap: 0,
        kills_paid: 0,
        horde_t: 0.0,
        hp_set: true,
        departed: false,
        ended: false,
        enter: None,
        pick: MapPick::default(),
        modules: None,
        shop: false,
        shop_msg: String::new(),
        recruit_n: 0,
        tank_max: f64::from(cfg.combat.tank_hp),
        doc: String::new(),
        foes: Vec::new(),
        title: None,
    };
    let mut w = World::new();
    w.insert_resource(Battle::new(&cfg.combat, 7));
    w.insert_resource(cfg.clone());
    w.insert_resource(content);
    w.insert_resource(run);
    w.insert_resource(map);
    w.insert_resource(land);
    w.insert_resource(Mission { exit, exit_r: 1.0, patrol: Vec2::ZERO, outcome: Outcome::Playing, t: 0.0, vehicles: Vec::new() });
    w.insert_resource(Infantry { squads: Vec::new(), nav, selected: None, links: Default::default() });
    w.insert_resource(Encounters::default());
    w.insert_resource(Caravans { asked: true, c: Some(cv) });
    w.insert_resource(tr);
    w.insert_resource(Time::<()>::default());
    let mut s = Schedule::default();
    s.add_systems((caravan::lead, transport::drive_all, caravan::draw_trailer, caravan::step).chain());
    (w, s)
}

/// A fixed step of `w`.
fn tick(w: &mut World, s: &mut Schedule) {
    w.resource_mut::<Time>().advance_by(Duration::from_secs_f32(DT));
    w.resource_mut::<Battle>().t += DT;
    s.run(w);
}

#[test]
fn the_ambush_beyond_the_market_pins_the_caravan_till_it_is_beaten_and_the_escort_is_paid() {
    // (`near`: the tank by the ambush; otherwise far from everything)
    let trip = |near: bool| {
        // Arrange: the escort asked for and its ambush set down, the market already over
        let (cfg, content, cat) = shipped();
        let (mut w, mut s) = played(&cfg, content, &cat);
        w.insert_resource(HiddenObjs::default());
        w.insert_resource(FacObjs { ready: true, ..Default::default() });
        let mut ask = Schedule::default();
        ask.add_systems(caravan::escort::setup);
        ask.run(&mut w);
        let e = w.resource::<Caravans>().c.as_ref().unwrap().escort.expect("room for the escort: it is asked");
        assert_eq!(w.resource::<FacObjs>().list.len(), 1);
        assert!(w.resource::<Infantry>().squads[e.squad].soldiers.len() >= cat.r("factions.escort_men") as usize);
        // it sees the road before it
        let c = w.resource::<Caravans>().c.clone().unwrap();
        let nav = &w.resource::<Infantry>().nav;
        let halt = cat.r("factions.escort_halt_m") as f32;
        let road = c.way[c.stop..].iter().filter(|p| p.distance(e.at) <= halt).collect::<Vec<_>>();
        assert!(road.iter().any(|p| caravan::escort::in_sight(nav, e.at, **p, cfg.combat.eye_m)), "{:?} sees none of {road:?}", e.at);
        let mut tank = Tank::spawn(&cfg.tank, &Flat, 200.0).expect("the tank on flat ground");
        tank.pos = if near { e.at } else { Vec2::splat(-900.0) };
        w.spawn(tank);
        w.resource_mut::<Caravans>().c.as_mut().unwrap().phase = Phase::Leaving;
        let at = |w: &World| {
            let c = w.resource::<Caravans>().c.clone().unwrap();
            (c.clone(), w.resource::<Transports>().by_id(c.truck).map(|t| t.d.pos))
        };

        // Act, assert: it drives up to the ambush and stands there, far from the exit
        let mut n = 0;
        while !at(&w).0.escort.unwrap().halted {
            tick(&mut w, &mut s);
            n += 1;
            assert!(n < (240.0 / DT) as u32, "never pinned: {:?}", at(&w).1);
        }
        // (it may roll on out of their sight, and stop again where they see it)
        let mut stands = false;
        for _ in 0..8 {
            let from = at(&w).1.unwrap();
            (0..(5.0 / DT) as u32).for_each(|_| tick(&mut w, &mut s));
            stands = at(&w).0.escort.unwrap().halted && at(&w).1.unwrap().distance(from) < 0.5;
            if stands {
                break;
            }
        }
        assert!(stands, "it stands pinned");
        assert!(at(&w).1.unwrap().distance(e.at) < halt + 6.0, "by the ambush");
        assert!(at(&w).0.escort.unwrap().halted_s > 5.0 && w.resource::<Encounters>().acts.is_empty());

        // Act: the ambush beaten; it goes on and out
        w.resource_mut::<Infantry>().squads[e.squad].soldiers.iter_mut().for_each(|m| m.hp = 0.0);
        let mut n = 0;
        while at(&w).0.phase == Phase::Leaving {
            tick(&mut w, &mut s);
            n += 1;
            assert!(n < (240.0 / DT) as u32, "never out: {:?}", at(&w).1);
        }
        assert_eq!(at(&w).0.phase, Phase::Gone);
        w.resource::<Encounters>().acts.clone()
    };

    // Assert
    assert_eq!(trip(true), ["scorta_salva"]);
    assert_eq!(trip(false), ["scorta_sola"], "nobody saw it through");
}

#[test]
fn a_caravan_drives_its_road_holds_its_market_half_way_and_leaves_the_stage() {
    // Arrange: the stage, the caravan by the road's start
    let (cfg, content, cat) = shipped();
    let (mut w, mut s) = played(&cfg, content, &cat);
    let cv = w.resource::<Caravans>().c.clone().unwrap();
    let (stop, start) = (cv.way[cv.stop], w.resource::<Transports>().by_id(cv.truck).unwrap().d.pos);

    // Act: up to ten minutes of the stage
    let (mut met, mut left, mut gone) = (None, None, None);
    let mut apart: f32 = 0.0;
    for k in 0..(600.0 / DT) as u32 {
        tick(&mut w, &mut s);
        let now = k as f32 * DT;
        let c = w.resource::<Caravans>().c.clone().unwrap();
        let tr = w.resource::<Transports>();
        if let (Some(a), Some(b)) = (tr.by_id(c.truck), tr.by_id(c.trailer)) {
            apart = apart.max((a.d.pos.distance(b.d.pos) - caravan::PIN_M - caravan::BAR_M - caravan::FRONT_M).max(0.0));
        }
        match c.phase {
            Phase::Market(_) if met.is_none() => {
                met = Some(now);
                // Assert: at its stop, open, the merchant by the trailer and his window open
                let (a, b) = (tr.by_id(c.truck).unwrap(), tr.by_id(c.trailer).unwrap());
                println!("mercato a {now:.0} s, a {:.1} m dal posto", a.d.pos.distance(stop));
                assert!(a.d.pos.distance(stop) < 6.0, "{} m off its stop", a.d.pos.distance(stop));
                assert_eq!(b.look, Some(SHOP));
                let enc = w.resource::<Encounters>();
                let p = enc.npcs.last().expect("its market among the people");
                assert!(p.shop && !p.done && p.scheda.as_deref() == Some(WINDOW));
                // the tank by the trailer, on whichever side of it, is near enough to talk
                let far = b.d.pos * 2.0 - p.at;
                assert!(p.r.expect("its own reach") > far.distance(p.at), "{:?} to {far}", p.r);
                let inf = w.resource::<Infantry>();
                let q = &inf.squads[c.man.expect("the merchant off it")];
                assert_eq!(q.faction.as_deref(), Some(MERCHANTS));
                assert!(q.soldiers.iter().all(|m| m.pos.distance(b.d.pos) < 8.0));
            }
            Phase::Leaving if left.is_none() => {
                left = Some(now);
                assert_eq!(tr.by_id(c.trailer).unwrap().look, None, "the shop shut");
                let p = w.resource::<Encounters>().npcs.last().unwrap().clone();
                assert!(p.done && !p.shop, "its window shut for good");
            }
            Phase::Gone => {
                gone = Some(now);
                break;
            }
            Phase::Lost => panic!("lost with no foe on the stage"),
            _ => {}
        }
    }

    // Assert: the whole trip, the market as long as the rule says, nothing of it left on the stage
    let (met, left, gone) = (met.expect("it never held its market"), left.expect("it never left"), gone.expect("it never got out"));
    println!("partita da {start}, mercato {met:.0} s, via {left:.0} s, uscita {gone:.0} s, scarto del gancio {apart:.2} m");
    assert!((left - met - cat.r("factions.caravan_market_s") as f32).abs() < 1.0);
    assert!(apart < 0.05, "the bar never stretches");
    assert!(w.resource::<Transports>().list.is_empty());
    assert!(w.resource::<Infantry>().squads.iter().all(|q| q.soldiers.iter().all(|m| !m.alive())), "the merchant went with it");
}

#[test]
fn the_tractor_and_its_trailer_have_one_life() {
    let (cfg, content, cat) = shipped();
    let mut tr = Transports::default();
    let (.., cv, _) = stage(&cfg, &content, &cat, &mut tr);
    let i = |tr: &Transports, id: u32| tr.list.iter().position(|t| t.d.id == id).unwrap();
    let (a, b) = (i(&tr, cv.truck), i(&tr, cv.trailer));
    assert!(tr.list[a].faction.is_some() && tr.list[b].towed_by == Some(cv.truck));
    assert!(tr.at_point(tr.list[a].d.pos, 1.0).is_none(), "not ours to pick");
    let full = tr.list[a].hit.hp;
    // a hit on the trailer costs the tractor
    tr.list[b].hit.hp -= 300.0;
    let [t, r] = tr.list.get_disjoint_mut([a, b]).unwrap();
    caravan::share_life(t, r);
    assert_eq!((t.hit.hp, r.hit.hp), (full - 300.0, r.hit.max_hp));
    // all of it gone on the trailer: both lost
    r.hit.hp = -5000.0;
    caravan::share_life(t, r);
    assert!(!t.hit.alive() && !r.hit.alive());
}
