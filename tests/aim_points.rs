//! The abilities that ask for a point, all worked the same way (the director, 2026-12-28): the key picks one, the left
//! button gives its point, the right button, Esc or the key again call it off; the module's salvo takes a point a
//! click, goes at the last one or when its key is pressed again, and the right button takes the last one back. And what
//! the preview under the cursor shows is what happens: the cloud, the landing, the turret, each where it was drawn.
//! Without a window.

use std::{path::PathBuf, time::Duration};

use bevy::{prelude::*, time::TimeUpdateStrategy};
use rustline::{
    config::GameConfig,
    content::data,
    core::{GameSeed, RunMode},
    headless_app,
    presentation::{
        aids,
        aim_preview::{self, Preview, Scene, Sign},
        expanded_card,
        interface::{RadioLog, Screen},
        paint::Paint,
        point_gate::PointGatePlugin,
    },
    systems::{
        PlayerControls,
        active::{Actives, within},
        auto_turret::Turrets,
        combat::HullMark,
        garrison::Buildings,
        hull::{self, HullPick},
        infantry::{Infantry, Side},
        loadout::{Catalog, Loadout},
        mech::{self, MechArms, MechRules},
        obstacles::{Blockers, Over},
        orders::{PowerWaits, Solo, Task},
        tank::{Ground, Tank, TopKind},
    },
    world::{VoxelMap, collapse::Zone},
};

/// The Escape presses still new after the abilities took theirs: the pause's.
#[derive(Resource, Default)]
struct Pauses(u32);

fn play(hull: &str, system: &str) -> App {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads");
    let content = data::load(&root.join("data")).expect("data/ loads").0;
    let cat = Catalog::from_content(&content, hull, hull::CONFIG_WEAPON).unwrap();
    let mut lo = Loadout::factory(&cat, "c75");
    lo.systems = vec![system.to_string()];
    let mut app = headless_app(cfg.clone(), RunMode::Play, GameSeed(7));
    app.insert_resource(HullPick(hull.to_string()))
        .insert_resource(content)
        .insert_resource(cat)
        .insert_resource(lo)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / cfg.sim.fixed_hz)))
        .init_resource::<Paint>()
        .init_resource::<Screen>()
        .init_resource::<Pauses>()
        .init_resource::<aids::RadioHold>()
        .init_resource::<expanded_card::Expanded>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_systems(PreUpdate, expanded_card::drive_aim)
        .add_plugins(PointGatePlugin)
        .add_systems(Update, |k: Res<ButtonInput<KeyCode>>, mut n: ResMut<Pauses>| n.0 += u32::from(k.just_pressed(KeyCode::Escape)));
    for _ in 0..10 {
        frame(&mut app);
    }
    app
}

fn frame(app: &mut App) {
    app.update();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
}

fn tank(app: &mut App) -> Tank {
    let mut q = app.world_mut().query::<&Tank>();
    q.iter(app.world()).next().expect("our tank").clone()
}

/// The cursor on the ground `d` metres from the tank, `a` radians off its heading.
fn point(app: &mut App, d: f32, a: f32) -> Vec2 {
    let t = tank(app);
    let p = t.pos + Vec2::new((t.heading + a).sin(), (t.heading + a).cos()) * d;
    let y = app.world().resource::<VoxelMap>().height_at(p.x, p.y);
    app.world_mut().resource_mut::<PlayerControls>().ground = Some(Vec3::new(p.x, y, p.y));
    p
}

fn tap(app: &mut App, k: KeyCode) {
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(k);
    frame(app);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(k);
    frame(app);
}

fn click(app: &mut App, b: MouseButton) {
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(b);
    frame(app);
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(b);
    frame(app);
}

fn armed(app: &App) -> bool {
    app.world().resource::<Actives>().armed.is_some()
}

fn laid(app: &App) -> usize {
    app.world().resource::<Actives>().pts.len()
}

/// The preview as drawn now.
fn preview(app: &mut App) -> Preview {
    let t = tank(app);
    let w = app.world();
    let a = w.resource::<Actives>();
    let (id, n) = a.armed.clone().expect("an ability waits");
    let s = Scene {
        cfg: w.resource::<GameConfig>(),
        map: w.resource::<VoxelMap>(),
        blockers: w.get_resource::<Blockers>(),
        inf: w.get_resource::<Infantry>(),
        battle: None,
        arms: w.get_resource::<MechArms>(),
        turrets: w.get_resource::<Turrets>(),
        jobs: None,
    };
    aim_preview::of_system(&id, n, a, &t, w.resource::<PlayerControls>().ground.expect("the cursor").xz(), &s)
}

#[test]
fn every_ability_is_called_off_by_the_right_button_by_escape_and_by_its_key() {
    for (hull, id) in [("mbt", "smoke"), ("mbt", "auto_turret"), ("mbt", "salvo"), ("mech", "jump_jets")] {
        let mut app = play(hull, id);
        point(&mut app, 15.0, 0.0);
        for off in ["right", "escape", "key"] {
            tap(&mut app, KeyCode::Digit1);
            assert!(armed(&app), "{id}: picked");
            match off {
                "right" => click(&mut app, MouseButton::Right),
                "escape" => tap(&mut app, KeyCode::Escape),
                _ => tap(&mut app, KeyCode::Digit1),
            }
            assert!(!armed(&app), "{id}: called off by {off}");
            assert_eq!(app.world().resource::<Actives>().wait(id), 0.0, "{id}: not used by {off}");
        }
        assert_eq!(app.world().resource::<Pauses>().0, 0, "{id}: its Escape does not open the pause");
        tap(&mut app, KeyCode::Escape);
        assert_eq!(app.world().resource::<Pauses>().0, 1, "with nothing waiting Escape is the pause's");
    }
}

#[test]
fn escape_calls_a_soldiers_power_off_and_opens_no_pause() {
    let mut app = play("mbt", "smoke");
    app.world_mut().resource_mut::<expanded_card::Expanded>().aim = Some(expanded_card::Aim { man: (0, 0), power: "mines".into(), order: "mines".into() });
    tap(&mut app, KeyCode::Escape);
    assert!(app.world().resource::<expanded_card::Expanded>().aim.is_none());
    assert_eq!(app.world().resource::<Pauses>().0, 0);
}

#[test]
fn a_shot_at_a_vehicle_takes_the_body_under_the_cursor_when_the_ground_is_behind_it() {
    let (ground, body) = (Vec2::new(20.0, 0.0), Vec3::new(10.0, 1.5, 0.0));
    assert_eq!(expanded_card::power_point("rpg", ground, Some(body), &[], 3.0), ground, "no vehicle there");
    let hulls = [HullMark { id: 1, at: Vec3::new(10.5, 1.0, 0.0), moving: false }];
    assert_eq!(expanded_card::power_point("rpg", ground, Some(body), &hulls, 3.0), body.xz(), "on its body");
    assert_eq!(expanded_card::power_point("mines", ground, Some(body), &hulls, 3.0), ground, "a mine goes on the ground");
}

#[test]
fn a_power_whose_man_falls_waits_no_more() {
    let mut app = play("mbt", "smoke");
    let man = {
        let mut inf = app.world_mut().resource_mut::<Infantry>();
        let s = inf.squads.iter().position(|q| q.soldiers.iter().any(|m| m.alive())).expect("a squad on the field");
        let j = inf.squads[s].soldiers.iter().position(|m| m.alive()).unwrap();
        inf.squads[s].soldiers[j].hp = inf.squads[s].soldiers[j].max_hp;
        (s, j)
    };
    app.world_mut().resource_mut::<expanded_card::Expanded>().aim = Some(expanded_card::Aim { man, power: "mines".into(), order: "mines".into() });
    frame(&mut app);
    assert!(app.world().resource::<expanded_card::Expanded>().aim.is_some(), "alive: it waits");
    app.world_mut().resource_mut::<Infantry>().squads[man.0].soldiers[man.1].hp = 0.0;
    frame(&mut app);
    assert!(app.world().resource::<expanded_card::Expanded>().aim.is_none(), "fallen: nothing waits");
}

#[test]
fn a_power_and_a_system_never_wait_together() {
    let mut app = play("mbt", "smoke");
    let aim = expanded_card::Aim { man: (0, 0), power: "mines".into(), order: "mines".into() };
    app.world_mut().resource_mut::<expanded_card::Expanded>().aim = Some(aim.clone());
    tap(&mut app, KeyCode::Digit1);
    assert!(armed(&app) && app.world().resource::<expanded_card::Expanded>().aim.is_none(), "the system asked for last");
    app.world_mut().resource_mut::<expanded_card::Expanded>().aim = Some(aim);
    frame(&mut app);
    assert!(!armed(&app) && app.world().resource::<expanded_card::Expanded>().aim.is_some(), "the power asked for last");
}

#[test]
fn the_salvo_takes_a_point_a_click_and_goes_at_the_fourth_or_at_its_key() {
    // four clicks
    let mut app = play("mbt", "salvo");
    tap(&mut app, KeyCode::Digit1);
    for i in 0..4 {
        assert_eq!(laid(&app), i);
        point(&mut app, 20.0 + i as f32 * 3.0, 0.0);
        click(&mut app, MouseButton::Left);
    }
    assert!(!armed(&app) && app.world().resource::<Actives>().wait("salvo") > 0.0, "gone at the fourth");
    // two, one taken back, then its key
    let mut app = play("mbt", "salvo");
    tap(&mut app, KeyCode::Digit1);
    for _ in 0..2 {
        point(&mut app, 20.0, 0.0);
        click(&mut app, MouseButton::Left);
    }
    click(&mut app, MouseButton::Right);
    assert_eq!((laid(&app), armed(&app)), (1, true), "the right button takes the last back");
    tap(&mut app, KeyCode::Digit1);
    assert!(!armed(&app) && app.world().resource::<Actives>().wait("salvo") > 0.0, "gone with the one");
}

#[test]
fn the_cloud_rises_where_the_preview_shows_it() {
    // on open ground, past its reach, and at several bearings: walls and slopes too
    for (d, a) in [(12.0, 0.0), (45.0, 0.0), (18.0, 1.6), (18.0, 3.1), (18.0, -1.6)] {
        let mut app = play("mbt", "smoke");
        point(&mut app, d, a);
        tap(&mut app, KeyCode::Digit1);
        let v = preview(&mut app);
        assert!(v.signs.contains(&Sign::Area(v.at, app.world().resource::<Actives>().rules.smoke_r)), "its true size");
        click(&mut app, MouseButton::Left);
        for _ in 0..300 {
            frame(&mut app);
        }
        let c = app.world().resource::<Actives>().clouds.first().copied().expect("a cloud");
        assert!(c.at.distance(v.at) < 0.3, "at {d} m, {a} rad: shown {} risen {}", v.at, c.at);
    }
}

#[test]
fn the_turret_stands_where_the_preview_shows_it() {
    for (d, a) in [(8.0, 0.0), (60.0, 0.5), (9.0, 2.0)] {
        let mut app = play("mbt", "auto_turret");
        point(&mut app, d, a);
        tap(&mut app, KeyCode::Digit1);
        let v = preview(&mut app);
        click(&mut app, MouseButton::Left);
        frame(&mut app);
        let stood = app.world().resource::<Turrets>().list.first().map(|t| t.at);
        assert_eq!(stood.is_some(), v.fault.is_none(), "at {d} m: {:?}", v.fault);
        if let Some(at) = stood {
            assert!(at.distance(v.at) < 0.01, "shown {} stood {at}", v.at);
        }
    }
}

#[test]
fn the_mech_lands_where_the_preview_shows_it_or_not_at_all() {
    let (mut can, mut cannot) = (0, 0);
    for k in 0..12 {
        let mut app = play("mech", "jump_jets");
        let p = point(&mut app, 22.0 + (k % 3) as f32 * 20.0, k as f32 * 0.52);
        tap(&mut app, KeyCode::Digit1);
        let v = preview(&mut app);
        let t = tank(&mut app);
        assert!(v.at.distance(within(t.pos, p, app.world().resource::<Actives>().rules.jump_range)) < 0.01, "within its reach");
        click(&mut app, MouseButton::Left);
        let jump = app.world().resource::<MechArms>().jump.clone();
        assert_eq!(jump.is_some(), v.fault.is_none(), "{:?}", v.fault);
        let Some(j) = jump else {
            cannot += 1;
            continue;
        };
        can += 1;
        let Some(Sign::Flight(path)) = v.signs.iter().find(|s| matches!(s, Sign::Flight(_))) else { panic!("its arc") };
        assert!(path[12].distance(j.flight_at(0.5)) < 0.05, "the arc it flies");
        for _ in 0..400 {
            frame(&mut app);
        }
        assert!(tank(&mut app).pos.distance(v.at) < 0.5, "landed at the point shown");
    }
    assert!(can > 0 && cannot > 0, "both seen: {can} landings, {cannot} refusals");
    // the reasons are the landing's own
    let mut app = play("mech", "jump_jets");
    tap(&mut app, KeyCode::Digit1);
    point(&mut app, 30.0, 0.0);
    let v = preview(&mut app);
    let w = app.world();
    let r = w.resource::<MechArms>().rules.clone().unwrap();
    let why = mech::landing_fault(&w.resource::<GameConfig>().tank, &r, &Over(w.resource::<VoxelMap>(), w.get_resource::<Blockers>()), v.at);
    assert_eq!(v.fault.as_deref(), why);
}

#[test]
fn a_landing_refused_says_what_really_stands_there() {
    // Arrange: the stage's ground, and a free place on it
    let mut app = play("mech", "jump_jets");
    let r = app.world().resource::<MechArms>().rules.clone().unwrap();
    let cfg = app.world().resource::<GameConfig>().tank.clone();
    let map = app.world_mut().remove_resource::<VoxelMap>().unwrap();
    let t = tank(&mut app).pos;
    let at = (0..4000)
        .map(|k| t + Vec2::from_angle(k as f32 * 2.4) * (12.0 + k as f32 * 0.02))
        .find(|p| mech::landing_fault(&cfg, &MechRules { clear_m: r.clear_m + 2.0, ..r.clone() }, &map, *p).is_none() && map.top_kind(p.x, p.y) == TopKind::Land)
        .expect("a free place");
    let per = |m: f32| (m / map.voxel_m).round() as i32;
    let (cx, cz) = (per(at.x), per(at.y));
    let g = i32::from(map.column(cx as usize, cz as usize).0);
    let id = |n: &str| map.materials.id_of(n).unwrap_or_else(|| panic!("no {n}"));
    let zone = |name: &str, slabs: Vec<[i32; 2]>| Zone { name: name.into(), lo: [cx - 8, g - 2, cz - 8], hi: [cx + 8, g + 14, cz + 8], base: g, slabs, plan: None };
    let cases = [
        ("ROCK", None, "roccia"),
        ("RED", None, "roccia"),
        ("DIRT", None, "terreno ripido"),
        ("RUBB", None, "macerie"),
        ("RUBC", Some(zone("casa", vec![[g, g + 1]])), "macerie"),
        ("BAG", None, "sacchi di sabbia"),
        ("CONC", Some(zone("casa", vec![[g, g + 1]])), "edificio"),
        ("CONC", Some(zone("ponte", Vec::new())), "ponte"),
        ("PAVE", None, "terreno ripido"),
        ("BRICK", None, "costruzione"),
    ]
    .map(|(m, z, why)| (id(m), z, why));
    let wall = id("CONC");
    // Act: a block 2 m wide and 3 m high of each, its middle where the mech would come down
    for (m, z, why) in cases {
        let mut site = map.clone();
        site.zones.extend(z);
        let half = per(1.0);
        for x in cx - half..cx + half {
            for z in cz - half..cz + half {
                for y in g..g + per(3.0) {
                    site.world.set(x, y, z, m, 0).unwrap();
                }
            }
        }
        site.world.commit(1);
        // Assert: its own name
        assert_eq!(mech::landing_fault(&cfg, &r, &site, at), Some(why));
        // a wall of a house 2.5 m off does not hide what is under the cursor
        for z in cz - 4..cz + 4 {
            for y in g..g + per(3.0) {
                site.world.set(cx + per(2.75), y, z, wall, 0).unwrap();
            }
        }
        site.world.commit(1);
        assert_eq!(mech::landing_fault(&cfg, &r, &site, at), Some(why));
    }
    // low sandbags behind a rock: the rock, which is what the player sees
    let mut site = map.clone();
    let (rock, bag) = (id("ROCK"), id("BAG"));
    for x in cx - per(2.0)..cx + per(2.0) {
        for z in cz - per(2.0)..cz + per(2.0) {
            let (m, top) = if x < cx - per(0.5) { (rock, 3.0) } else if x > cx + per(0.5) { (bag, 1.0) } else { continue };
            for y in g..g + per(top) {
                site.world.set(x, y, z, m, 0).unwrap();
            }
        }
    }
    site.world.commit(1);
    assert_eq!(mech::landing_fault(&cfg, &r, &site, at), Some("roccia"));
    // flat ground, a voxel of it laid: a pavement with its kerb is landed on, a floor, a deck and a slab are not
    let flat = |m: &str, z: Option<Zone>| {
        let mut site = map.clone();
        site.zones.extend(z);
        for x in cx - per(4.0)..cx + per(4.0) {
            for z in cz - per(4.0)..cz + per(4.0) {
                let y = i32::from(map.column(x as usize, z as usize).0);
                // the kerb runs along x = cx - 8, the edge of the zone's box
                site.world.set(x, y, z, if m == "PAVE" && x == cx - 8 { id("CONC") } else { id(m) }, 0).unwrap();
            }
        }
        site.world.commit(1);
        mech::landing_fault(&cfg, &r, &site, at)
    };
    assert_eq!(flat("PAVE", Some(zone("marciapiede", Vec::new()))), None, "a pavement and its kerb");
    assert_eq!(flat("PAVE", Some(zone("ponte", Vec::new()))), Some("ponte"), "a stone bridge's deck");
    assert_eq!(flat("CONC", Some(zone("casa", vec![[g, g + 1]]))), Some("edificio"), "a house's floor");
    assert_eq!(flat("CONC", None), Some("costruzione"));
    // what stands on the ground: a tree, a wreck; off the map
    let mut b = Blockers { wall_m: 2.5, ..default() };
    b.trees.insert([at.x.floor() as i32, at.y.floor() as i32]);
    assert_eq!(mech::landing_fault(&cfg, &r, &Over(&map, Some(&b)), at), Some("albero"));
    assert_eq!(mech::landing_fault(&cfg, &r, &map, Vec2::new(-5.0, 20.0)), Some("fuori mappa"));
}

#[test]
fn a_man_his_squad_keeps_says_so_before_and_after_the_click() {
    // Arrange: an engineer of ours, his charge picked, the cursor on the ground
    let mut app = play("mbt", "smoke");
    app.init_resource::<RadioLog>().add_systems(Update, expanded_card::give_asked);
    let p = point(&mut app, 15.0, 0.4);
    let s = {
        let eng = app.world().resource::<GameConfig>().role.iter().position(|r| r.id == "eng").unwrap();
        let mut inf = app.world_mut().resource_mut::<Infantry>();
        let s = inf.squads.iter().position(|q| q.side == Side::Player && q.soldiers.iter().any(|m| m.alive())).expect("a squad of ours");
        inf.squads[s].soldiers[0].role = eng;
        s
    };
    let house = Task::Garrison { b: 0, walked_s: 0.0, focus: None };
    for (task, why) in [(house, Some("la squadra sta entrando in un edificio")), (Task::Inside, Some("la squadra è a bordo")), (Task::Free, None)] {
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        {
            let q = &mut app.world_mut().resource_mut::<Infantry>().squads[s];
            (q.task, q.soldiers[0].job.gated) = (task, false);
            assert!(q.soldiers[0].afoot(), "on his feet");
        }
        // Act: what the preview says, then the click
        let w = app.world();
        let scene = Scene { cfg: w.resource(), map: w.resource(), blockers: None, inf: w.get_resource(), battle: None, arms: None, turrets: None, jobs: None };
        let shown = aim_preview::of_power((s, 0), "charge", p, &scene).expect("a preview");
        app.world_mut().resource_mut::<expanded_card::Expanded>().aim = Some(expanded_card::Aim { man: (s, 0), power: "satchel".into(), order: "charge".into() });
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        frame(&mut app);
        frame(&mut app);
        let solo = app.world().resource::<Infantry>().squads[s].soldiers[0].solo;
        let given = usize::from(matches!(solo, Some(Solo::Charge { .. })));
        // Assert
        assert_eq!(shown.fault.as_deref(), why);
        assert_eq!(given, usize::from(why.is_none()), "{why:?}");
        let radio = app.world().resource::<RadioLog>().0.iter().map(|l| l.text.clone()).collect::<Vec<_>>();
        let last = radio.last().expect("a line");
        assert!(last.contains(why.unwrap_or("ricevuto")), "{why:?}: {radio:?}");
        assert_eq!(radio.iter().filter(|l| l.contains("ricevuto")).count(), given, "never «ricevuto» for nothing: {radio:?}");
    }
}

#[test]
fn a_squad_on_its_way_into_a_house_by_itself_gives_it_up_for_its_mans_power() {
    // Arrange: an engineer of ours, his squad off to a house of its own choice; the game paused, as in the tactical pause
    let mut app = play("mbt", "smoke");
    app.init_resource::<RadioLog>().add_systems(Update, expanded_card::give_asked);
    point(&mut app, 15.0, 0.4);
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    let eng = app.world().resource::<GameConfig>().role.iter().position(|r| r.id == "eng").unwrap();
    let (s, n) = {
        let mut inf = app.world_mut().resource_mut::<Infantry>();
        let s = inf.squads.iter().position(|q| q.side == Side::Player && q.soldiers.iter().any(|m| m.alive())).expect("a squad of ours");
        let q = &mut inf.squads[s];
        (q.soldiers[0].role, q.soldiers[0].job.gated) = (eng, false);
        q.task = Task::Garrison { b: 0, walked_s: 0.0, focus: None };
        (s, q.orders_n)
    };
    app.world_mut().resource_mut::<Buildings>().own.insert(s, n);
    // Act: his power picked
    app.world_mut().resource_mut::<expanded_card::Expanded>().aim = Some(expanded_card::Aim { man: (s, 0), power: "satchel".into(), order: "charge".into() });
    frame(&mut app);
    // Assert: the squad stays, and waits for him; the point given is his order
    assert_eq!(app.world().resource::<Infantry>().squads[s].task, Task::Free);
    assert_eq!(app.world().resource::<PowerWaits>().0, Some(s));
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
    for _ in 0..3 {
        frame(&mut app);
    }
    assert!(matches!(app.world().resource::<Infantry>().squads[s].soldiers[0].solo, Some(Solo::Charge { .. })));
    assert_eq!(app.world().resource::<PowerWaits>().0, None);
}
