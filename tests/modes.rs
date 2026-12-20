//! The perception's rules (design/percezione-informazione.md P1-P9) in each of the game's three modes, the director
//! 2026-12-14: «serve che tutte le modifiche si applichino al gioco, alla modalità sandbox e alla modalità test mappe».
//! Each mode's world is made as that mode makes it: a sector of the game on the procedural maps, the sandbox on its
//! own map with its range put down by its own system (F5 pressed), a stage of modules (`--moduli`). On each the same
//! checks: a band sees in its cone and not behind it, its counter fills on what it sees (P1, P3), a still raider in one
//! of the map's bushes is hidden from an eye that sees him in the open (P4), and the eye over our squad shows that
//! counter with its arc toward the watcher, while nothing of the unseen band is drawn (P5); and in a fight of its own no
//! band knows what it never learnt: every contact has its origin (P6); and what a band sees reaches the Horde's board
//! only by a report, `report_s` later (P7); a band picks the target it can beat (P9); the Horde's commander deploys
//! its bands on the places the mode's map marks and sends a reserve where a report says a held place is reached (P10);
//! a scout watching a band opens its card, a sniper marks its radio man and his shot gives only a direction (P8); a report the Horde sends by radio is heard on
//! ours when the tank is within reach of it (P11).

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::recon::Recon,
    config::GameConfig,
    content::data::{Content, load},
    horde::{Fleet, command::{places, take_command}},
    presentation::{
        cards::band_card,
        interface::{SeenMen, UiState},
        notice_view::{band_draw, band_seen, mark},
    },
    systems::{
        StartPos,
        bushes::Bushes,
        ai::{Contact, Why},
        command::Task,
        combat::{Battle, Rules, TargetId, seen_by_player, sees_into},
        fog::Eye,
        hull::HullPick,
        infantry::{Infantry, Posture, Side},
        mission::{self, Places, Setup},
        sandbox::{Sandbox, SandboxPlugin},
        start_pose,
        tank::Tank,
    },
    world::{
        MapLand, VoxelMap, generate_map_with,
        geography::MapPick,
        map_seed,
        modular::{self, ModCfg},
    },
};

const DT: f32 = 1.0 / 60.0;
/// The seed of the game's sector and of the stage of modules.
const SEED: u32 = 1955;
/// How far from the raider our men stand, ahead or behind: past touch, well inside a march's sight.
const PROBE_M: f32 = 12.0;
/// The fewest bushes a map of each mode bears: enough for a hedge or a patch of scrub to hide in.
const MIN_BUSHES: usize = 300;

fn shipped() -> (GameConfig, Content) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (GameConfig::load(&root.join("config/game.toml")).expect("config/game.toml loads"), load(&root.join("data")).expect("data/ loads").0)
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// One mode's world as the mode makes it: the map and its land, the tank, the squads, the fight, the band to probe.
struct World {
    cfg: GameConfig,
    land: MapLand,
    tank: Tank,
    inf: Infantry,
    b: Battle,
    band: usize,
    map: VoxelMap,
    exit: Vec2,
}

/// The tank at the map's start, our squads behind it, the mission's raiders (as `start_mission` makes them), the
/// map's bushes on the soldiers' grid (as `bushes_step` lays them).
fn on_map(cfg: &GameConfig, map: &VoxelMap, land: &MapLand) -> (Tank, Infantry, Battle, mission::Mission) {
    let (at, heading) = start_pose(&cfg.tank, Some(land), map.side_m());
    let tank = Tank::spawn_near(&cfg.tank, map, at, heading).expect("the tank at its start");
    let mut inf = Infantry::spawn(map, &cfg.infantry, &cfg.role, &cfg.pathing, tank.pos, tank.heading).expect("our squads");
    let s = Setup { mission: &cfg.mission, enemy: &cfg.enemy, combat: &cfg.combat, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, ai: &cfg.ai };
    let places = Places { ambush: land.ambushes.clone(), ..Default::default() };
    let (m, b) = mission::start(map, &mut inf, tank.pos, &s, 77, &places).expect("the mission starts");
    let bushes = Bushes { standing: land.bushes.iter().copied().collect(), planted: true, ..Default::default() };
    bushes.veil(&mut inf.nav, &cfg.bushes);
    (tank, inf, b, m)
}

/// The game: a sector of the campaign's procedural maps (woods, villages, a river).
fn game() -> World {
    let (cfg, _) = shipped();
    let pick = MapPick::from_ids(Some("forest"), Some("villages"), Some("river"), Some("open"), None).expect("the sector's pick");
    let (map, land) = generate_map_with(&cfg, SEED, &pick).expect("the sector's map generates");
    let (tank, inf, b, m) = on_map(&cfg, &map, &land);
    World { cfg, land, tank, inf, b, band: 0, map, exit: m.exit }
}

/// The sandbox (`--sandbox`): its own map, the mission as the game starts it, then the range put down by the sandbox's
/// own system on a real app, and F5 pressed (the enemies act). The band probed is the range's first.
fn sandbox() -> World {
    let (cfg, content) = shipped();
    let (map, land) = generate_map_with(&cfg, map_seed(cfg.sandbox.seed), &cfg.sandbox.pick()).expect("the sandbox's map generates");
    let (tank, inf, b, m) = on_map(&cfg, &map, &land);
    let before = b.bands.len();
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(SandboxPlugin)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<UiState>()
        .insert_resource(Sandbox::new(cfg.clone()))
        .insert_resource(HullPick("light".into()))
        .insert_resource(StartPos(tank.pos))
        .insert_resource(m)
        .insert_resource(inf)
        .insert_resource(b)
        .insert_resource(Fleet::default())
        .insert_resource(map)
        .insert_resource(land)
        .insert_resource(content)
        .insert_resource(cfg.clone());
    app.world_mut().spawn(tank.clone());
    app.update();
    let w = app.world_mut();
    let mut b = w.remove_resource::<Battle>().expect("the fight");
    let inf = w.remove_resource::<Infantry>().expect("the squads");
    let land = w.remove_resource::<MapLand>().expect("the land");
    let map = w.remove_resource::<VoxelMap>().expect("the map");
    let exit = w.resource::<mission::Mission>().exit;
    assert!(b.bands.len() > before, "the range put down: {} bands, {before} before", b.bands.len());
    // F5: the enemies act
    b.raiders_still = false;
    World { cfg, land, tank, inf, b, band: before, map, exit }
}

/// The stages of modules (`--moduli`, the title's «Sviluppo: mappe»).
fn modules() -> World {
    let (cfg, _) = shipped();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mc: ModCfg = toml::from_str(&std::fs::read_to_string(root.join("config/modules.toml")).expect("modules.toml")).expect("modules.toml parses");
    let (map, land) = modular::build(&cfg, &mc, SEED, &mut |_| {}).expect("the stage generates");
    let (tank, inf, b, m) = on_map(&cfg, &map, &land);
    World { cfg, land, tank, inf, b, band: 0, map, exit: m.exit }
}

/// A spot on open ground where a raider sees `PROBE_M` ahead and behind him: the spot and the way he faces.
fn open_spot(w: &World) -> (Vec2, Vec2) {
    open_spot_at(w, PROBE_M)
}

/// A spot on open ground where a raider sees `probe_m` ahead and behind him: the spot and the way he faces.
fn open_spot_at(w: &World, probe_m: f32) -> (Vec2, Vec2) {
    let nav = &w.inf.nav;
    let eye_m = w.cfg.combat.eye_m;
    let at = |p: Vec2| nav.cell_at(p).filter(|&c| nav.standable(c, &w.cfg.pathing) && nav.veil_at(c) == 0.0);
    let head = |p: Vec2, c: IVec2| Vec3::new(p.x, nav.top_at(c) + eye_m, p.y);
    let n = nav.n[0] as i32;
    for z in (20..n - 20).step_by(7) {
        for x in (20..n - 20).step_by(7) {
            let p = nav.centre(IVec2::new(x, z));
            let Some(c) = at(p) else { continue };
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(a.sin(), a.cos());
                let (f, bk) = (p + dir * probe_m, p - dir * probe_m);
                let (Some(cf), Some(cb)) = (at(f), at(bk)) else { continue };
                if sees_into(nav, head(p, c), head(f, cf)) && sees_into(nav, head(p, c), head(bk, cb)) {
                    return (p, dir);
                }
            }
        }
    }
    panic!("no open spot on the map");
}

/// Our squad `ours` stood still round `at`, its men holding their fire.
fn stand_ours(inf: &mut Infantry, ours: usize, at: Vec2) {
    let nav_top = |inf: &Infantry, p: Vec2| inf.nav.cell_at(p).map_or(0.0, |c| inf.nav.top_at(c));
    let n = inf.squads[ours].soldiers.len();
    for i in 0..n {
        let p = at + Vec2::new((i as f32 - n as f32 / 2.0) * 0.5, 0.0);
        let y = nav_top(inf, p);
        let m = &mut inf.squads[ours].soldiers[i];
        m.pos = p;
        m.y = y;
        m.path.clear();
    }
}

/// P1, P3 and P5 in this mode: the probed band's men march (their cone ahead of them); our squad stands still behind them
/// for four seconds and the band's counter on it stays at 0; then ahead of them, and it fills.
fn cones_and_counter(w: &mut World) {
    let r = rules(&w.cfg);
    let s = w.b.bands[w.band].squad;
    let ours = w.inf.squads.iter().position(|q| q.side == Side::Player).expect("a squad of ours");
    // the probe alone: the other raiders and our other squads out of the fight, the tank too
    for (k, q) in w.inf.squads.iter_mut().enumerate() {
        if k != s && k != ours {
            for m in &mut q.soldiers {
                m.hp = 0.0;
            }
        }
    }
    w.inf.squads[ours].posture = Posture::Hold;
    w.b.tank_hp = 0.0;
    let (p, dir) = open_spot(w);
    let top = w.inf.nav.cell_at(p).map_or(0.0, |c| w.inf.nav.top_at(c));
    let heading = dir.x.atan2(dir.y);
    let side = Vec2::new(dir.y, -dir.x);
    let march = |inf: &mut Infantry| {
        for (i, m) in inf.squads[s].soldiers.iter_mut().enumerate() {
            m.pos = p + side * (i as f32 * 0.4 - 0.6);
            m.y = top;
            m.heading = heading;
            m.path = vec![p + dir * 40.0].into();
        }
    };
    // Act: behind them
    stand_ours(&mut w.inf, ours, p - dir * PROBE_M);
    for _ in 0..240 {
        march(&mut w.inf);
        w.b.step(&r, &mut w.inf, &w.tank, None, DT);
    }
    // Assert: not seen
    assert_eq!(w.b.notice_m(w.band, TargetId::Squad(ours)), 0.0, "behind the march's cone: not seen");
    // Act: ahead of them
    stand_ours(&mut w.inf, ours, p + dir * PROBE_M);
    for _ in 0..240 {
        march(&mut w.inf);
        w.b.step(&r, &mut w.inf, &w.tank, None, DT);
    }
    // Assert: the counter fills
    let m = w.b.notice_m(w.band, TargetId::Squad(ours));
    assert!(m > 0.0, "ahead, inside the cone: the counter fills, {m}");
    // P5: the eye over our squad, its arc toward the watcher though no eye of ours sees him; nothing of his band drawn
    let unseen = SeenMen(w.inf.squads.iter().map(|q| vec![q.side == Side::Player; q.soldiers.len()]).collect());
    let at = w.inf.squads[ours].soldiers[0].pos;
    let mk = mark(&w.b, &w.inf, &unseen, TargetId::Squad(ours), at).expect("the eye over our squad");
    assert!(mk.m > 0.0 && !mk.line, "{mk:?}");
    let (ws, wi) = mk.watcher.expect("the watcher");
    assert_eq!(ws, s, "a man of the probed band");
    let to = w.inf.squads[s].soldiers[wi].pos - at;
    assert!((mk.arc.expect("the arc") - to.x.atan2(to.y)).abs() < 1e-3, "the arc toward him");
    let d = band_draw(band_seen(&w.b, &w.inf, &unseen, w.band), true, false);
    assert!(!d.symbol && !d.fan && !d.cones, "the band unseen: nothing drawn, {d:?}");
}

/// P4 in this mode: the map bears bushes; a raider of the probed band still in one of them is hidden, and an eye of
/// ours that sees him from 30 m when he is not hidden sees him no more, while from 10 m it still does.
fn bushes_hide(w: &mut World) {
    println!("cespugli: {}", w.land.bushes.len());
    assert!(w.land.bushes.len() >= MIN_BUSHES, "the map's bushes: {}", w.land.bushes.len());
    let r = rules(&w.cfg);
    let pc = &w.cfg.ai.perception;
    let s = w.b.bands[w.band].squad;
    let eye_r = 40.0;
    let (far, near) = (eye_r * 0.75, eye_r * 0.25);
    let eye_m = w.cfg.combat.eye_m;
    let nav = &w.inf.nav;
    let stand = |p: Vec2| nav.cell_at(p).filter(|&c| nav.standable(c, &w.cfg.pathing));
    let eye = |p: Vec2| {
        let c = stand(p)?;
        Some(Eye { hide_k: pc.hide_see_k, ..Eye::all_round(p, nav.top_at(c) + eye_m, eye_r) })
    };
    let mut found = None;
    'bush: for b in &w.land.bushes {
        let p = Vec2::new(b[0] as f32 + 0.5, b[1] as f32 + 0.5);
        let Some(c) = stand(p) else { continue };
        if nav.veil_at(c) == 0.0 {
            continue;
        }
        let y = nav.top_at(c);
        for k in 0..16 {
            let a = k as f32 * std::f32::consts::TAU / 16.0;
            let dir = Vec2::new(a.sin(), a.cos());
            let (Some(ef), Some(en)) = (eye(p + dir * far), eye(p + dir * near)) else { continue };
            let sees = |e: &Eye, hidden: bool| seen_by_player(&r, &w.inf, &w.tank, false, std::slice::from_ref(e), p, y, hidden);
            if sees(&ef, false) && sees(&en, false) {
                found = Some((p, y, ef, en));
                break 'bush;
            }
        }
    }
    let (p, y, ef, en) = found.expect("a bush an eye sees into from 30 m and from 10 m");
    // the raider still in it, never having fired
    let m = &mut w.inf.squads[s].soldiers[0];
    m.pos = p;
    m.y = y;
    m.path.clear();
    m.still_s = pc.hide_still_s + 1.0;
    let hidden = w.b.hidden(&r, &w.inf, s, 0);
    assert!(hidden, "still in a bush: hidden");
    let sees = |e: &Eye, hidden: bool| seen_by_player(&r, &w.inf, &w.tank, false, std::slice::from_ref(e), p, y, hidden);
    assert!(!sees(&ef, hidden), "hidden: unseen from {far} m");
    assert!(sees(&en, hidden), "hidden: seen from {near} m, within a third of the eye's sight");
    // moving, he shows again
    w.inf.squads[s].soldiers[0].still_s = 0.0;
    assert!(!w.b.hidden(&r, &w.inf, s, 0), "moving: not hidden");
}

/// P6 in this mode: fifteen seconds of the mode's own fight, our squads holding their fire, the tank where it starts;
/// every contact a band makes has its origin (`Contact::why`): seen with a counter at 100, a noise with its error, a hit
/// from the dark off by `hit_err_m`.
fn origins(w: &mut World) {
    let r = rules(&w.cfg);
    let p = &w.cfg.ai.perception;
    for q in w.inf.squads.iter_mut().filter(|q| q.side == Side::Player) {
        q.posture = Posture::Hold;
    }
    let mut last: Vec<Option<(f32, Vec2)>> = vec![None; w.b.bands.len()];
    let mut made = 0;
    for _ in 0..60 * 15 {
        w.b.step(&r, &mut w.inf, &w.tank, None, DT);
        for (bi, band) in w.b.bands.iter().enumerate() {
            let Some(c) = band.contact else { continue };
            if last[bi] == Some((c.t, c.at)) {
                continue;
            }
            last[bi] = Some((c.t, c.at));
            made += 1;
            match c.why {
                Why::Seen => assert!(band.notice.iter().any(|n| n.m >= 100.0) || (!c.seen && c.err_m > 0.0), "band {bi} sees with no counter at 100: {c:?}"),
                Why::Heard => assert!(c.err_m > 0.0, "band {bi}: a noise has its error: {c:?}"),
                Why::Hit => assert!(!c.seen && (c.err_m - p.hit_err_m).abs() < 1e-4, "band {bi}: a hit from the dark: {c:?}"),
                Why::Bearing => assert!(!c.seen && c.err_m > 0.0, "a sniper's shot: a direction only: {c:?}"),
                Why::Shout | Why::Order => {}
            }
        }
    }
    println!("contatti controllati: {made}");
}

/// P7 in this mode: the probed band, with a radio, sees our squad within touch on the mode's own ground; the Horde's
/// board stays empty while its radio man speaks and has the report after `report_s`, off by `report_err_m`; a band of
/// the mode at ease within `hear_voice_m` of it hears its shout.
fn reports(w: &mut World) {
    let r = rules(&w.cfg);
    let p = &w.cfg.ai.perception;
    let s = w.b.bands[w.band].squad;
    let ours = w.inf.squads.iter().position(|q| q.side == Side::Player).expect("a squad of ours");
    for (k, q) in w.inf.squads.iter_mut().enumerate() {
        if k != s && k != ours {
            for m in &mut q.soldiers {
                m.hp = 0.0;
            }
        }
    }
    w.inf.squads[ours].posture = Posture::Hold;
    w.b.tank_hp = 0.0;
    w.b.board.clear();
    assert!(w.inf.squads[s].soldiers.len() >= 2, "a band of two at least");
    w.b.bands[w.band].radio = Some(1);
    let (at, dir) = open_spot(w);
    let top = w.inf.nav.cell_at(at).map_or(0.0, |c| w.inf.nav.top_at(c));
    for (i, m) in w.inf.squads[s].soldiers.iter_mut().enumerate() {
        (m.pos, m.y) = (at + Vec2::new(i as f32 * 0.4, 0.0), top);
        m.path.clear();
    }
    stand_ours(&mut w.inf, ours, at + dir * 2.0);
    let target = w.inf.squads[ours].soldiers[0].pos;
    // Act: it sees
    let mut seen = None;
    let mut got = None;
    for _ in 0..60 * 12 {
        w.b.step(&r, &mut w.inf, &w.tank, None, DT);
        if seen.is_none() && w.b.bands[w.band].contact.is_some_and(|c| c.seen) {
            seen = Some(w.b.t);
        }
        if got.is_none() && !w.b.board.is_empty() {
            got = Some(w.b.t);
        }
    }
    // Assert
    let seen = seen.expect("our squad within touch: seen");
    let got = got.expect("the report on the board");
    assert!((got - seen - p.report_s).abs() < 0.25, "on the board {:.2} s after the sighting, not {}", got - seen, p.report_s);
    let c = w.b.board[0];
    assert!(c.at.distance(target) <= p.report_err_m + 3.0, "off by the report's error: {c:?} from {target}");
    println!("rapporto: visto a {seen:.2} s, sulla lavagna a {got:.2} s, a {:.1} m", c.at.distance(target));
}

/// P9 in this mode: the probed band, all rifles, fighting on the mode's own ground, has seen our squad 12 m off and the
/// tank 8 m off: its target is the squad (it cannot beat the hull); with a rocket among them, the tank.
fn focus(w: &mut World) {
    let r = rules(&w.cfg);
    let s = w.b.bands[w.band].squad;
    let ours = w.inf.squads.iter().position(|q| q.side == Side::Player).expect("a squad of ours");
    let (at, dir) = open_spot(w);
    let top = w.inf.nav.cell_at(at).map_or(0.0, |c| w.inf.nav.top_at(c));
    let role = |id: &str| w.cfg.role.iter().position(|d| d.id == id).expect("the role");
    let (rifle, rpg) = (role("r_rifle"), role("r_rpg"));
    // the probe alone: the other raiders out, our squads holding their fire
    for (k, q) in w.inf.squads.iter_mut().enumerate() {
        if q.side == Side::Raider && k != s {
            q.soldiers.iter_mut().for_each(|m| m.hp = 0.0);
        }
        if q.side == Side::Player {
            q.posture = Posture::Hold;
        }
    }
    for (want, rocket) in [(TargetId::Squad(ours), false), (TargetId::Tank, true)] {
        for (i, m) in w.inf.squads[s].soldiers.iter_mut().enumerate() {
            (m.pos, m.y, m.role, m.cool) = (at + Vec2::new(i as f32 * 0.4, 0.0), top, if rocket && i == 1 { rpg } else { rifle }, 1e9);
            m.path.clear();
        }
        stand_ours(&mut w.inf, ours, at + dir * 12.0);
        w.tank.pos = at - dir * 8.0;
        let t = w.b.t;
        let band = &mut w.b.bands[w.band];
        band.notice.retain(|n| !matches!(n.target, TargetId::Tank | TargetId::Squad(_)));
        for target in [TargetId::Squad(ours), TargetId::Tank] {
            band.notice.push(rustline::systems::combat::Notice { target, m: 100.0, rate: 0.0, rate_t: t, from: None, at });
        }
        (band.state, band.since) = (rustline::systems::ai::BandState::Engaged, t);
        band.contact = Some(rustline::systems::ai::Contact { at: at + dir * 12.0, err_m: 0.0, t, seen: true, why: Why::Seen });
        for _ in 0..60 {
            let t = w.b.t;
            for n in &mut w.b.bands[w.band].notice {
                (n.m, n.rate_t) = (100.0, t);
            }
            w.b.step(&r, &mut w.inf, &w.tank, None, DT);
        }
        let band = &w.b.bands[w.band];
        assert_eq!(band.focus, Some(want), "rocket {rocket}: the band's target ({:?}, {:?})", band.state, band.contact);
    }
}

/// P10 in this mode: a level 5 commander takes the mode's bands on the places its map marks (each band a task, its radio
/// post on one of them); a report within `break_m` of a place held sends a reserve to it, by radio, voice or runner.
fn commander(w: &mut World) {
    let r = rules(&w.cfg);
    let start = w.tank.pos;
    let marked = places(&w.cfg, &w.land, &w.map, &w.inf.nav, start, w.exit, &[]);
    let kinds: std::collections::BTreeSet<String> = marked.iter().map(|p| format!("{:?}", p.kind)).collect();
    println!("luoghi: {} {kinds:?}", marked.len());
    assert!(marked.len() >= 3, "the map's places: {}", marked.len());
    for q in w.inf.squads.iter_mut().filter(|q| q.side == Side::Player) {
        q.posture = Posture::Hold;
    }
    // a sector's Horde has more bands than its mission's (its camps and outposts, `sector::setup`): four at least,
    // the others down on the marked places
    for p in marked.iter().map(|p| p.at).cycle().take(4usize.saturating_sub(w.b.bands.len())) {
        let s = w.inf.spawn_band(&w.map, &w.cfg.infantry, &w.cfg.role, &w.cfg.pathing, p, &w.cfg.enemy.role, 4, w.cfg.enemy.hp, Side::Raider).expect("a band down");
        w.b.add_band(&w.cfg.ai, s, 4, 3, vec![p]);
    }
    w.b.set_level(&w.cfg.ai, &w.inf, 5);
    // Act: the deployment
    let post = take_command(&w.cfg, &mut w.b, &mut w.inf, marked, start, w.exit);
    // Assert
    assert!(post.is_some(), "the radio post on a place");
    let c = w.b.command.as_ref().expect("the commander");
    let alive = |b: usize| w.inf.squads[w.b.bands[b].squad].soldiers.iter().any(|m| m.alive());
    for b in (0..w.b.bands.len()).filter(|&b| alive(b)) {
        assert!(c.tasks[b].is_some(), "band {b} deployed with no task");
    }
    let held = c.tasks.iter().flatten().find(|t| t.holds()).and_then(|t| t.place()).expect("a place held");
    assert!(c.tasks.iter().flatten().any(|t| matches!(t, Task::Reserve(_))), "a reserve kept: {:?}", c.tasks);
    let at = c.places[held].at;
    // Act: a report beside the held place
    w.b.step(&r, &mut w.inf, &w.tank, None, DT);
    let t = w.b.t;
    w.b.board.push(Contact { at: at + Vec2::new(5.0, 0.0), err_m: 0.0, t, seen: true, why: Why::Seen });
    let mut sent = false;
    for _ in 0..60 * 10 {
        w.b.step(&r, &mut w.inf, &w.tank, None, DT);
        let c = w.b.command.as_ref().expect("the commander");
        sent |= c.orders.iter().any(|o| o.task == Task::Reinforce(held)) || c.tasks.contains(&Some(Task::Reinforce(held)));
    }
    // Assert
    assert!(sent, "a reserve sent to the place held: {:?}", w.b.command.as_ref().map(|c| &c.tasks));
}

/// P8 in this mode, on its own ground: our squad, all scouts, watching the probed band from `PROBE_M` behind for
/// `scout_watch_s` opens its card; made snipers, they mark its radio man; then one sniper `SNIPE_M` behind it hits
/// or is heard, and the band has only his direction, off by up to `sniper_dir_err_deg`, and has not seen him.
fn scouts(w: &mut World) {
    const SNIPE_M: f32 = 40.0;
    let r = rules(&w.cfg);
    let p = &w.cfg.ai.perception;
    let s = w.b.bands[w.band].squad;
    let ours = w.inf.squads.iter().position(|q| q.side == Side::Player).expect("a squad of ours");
    let role = |id: &str| w.cfg.role.iter().position(|d| d.id == id).expect("the role");
    let (scout, sniper) = (role("scout"), role("sniper"));
    // the probe alone: the other raiders and our other squads out of it, the tank too
    for (k, q) in w.inf.squads.iter_mut().enumerate() {
        if k != s && k != ours {
            q.soldiers.iter_mut().for_each(|m| m.hp = 0.0);
        }
    }
    w.b.tank_hp = 0.0;
    assert!(w.inf.squads[s].soldiers.len() >= 2, "a band of two at least");
    w.b.bands[w.band].radio = Some(1);
    let (at, dir) = open_spot_at(w, SNIPE_M);
    let top = w.inf.nav.cell_at(at).map_or(0.0, |c| w.inf.nav.top_at(c));
    let heading = dir.x.atan2(dir.y);
    for (i, m) in w.inf.squads[s].soldiers.iter_mut().enumerate() {
        (m.pos, m.y, m.heading, m.hp, m.cool) = (at + Vec2::new(dir.y, -dir.x) * (i as f32 * 0.4), top, heading, 1e6, 1e9);
        m.path.clear();
    }
    let men = w.inf.squads[s].soldiers.len();
    w.inf.squads[ours].posture = Posture::Hold;
    stand_ours(&mut w.inf, ours, at - dir * PROBE_M);
    for m in &mut w.inf.squads[ours].soldiers {
        (m.role, m.hp, m.cool) = (scout, 1e6, 1e9);
    }
    // Act: the scouts watch
    let mut recon = Recon::default();
    for _ in 0..((p.scout_watch_s + 0.3) / DT) as usize {
        w.b.step(&r, &mut w.inf, &w.tank, None, DT);
        recon.watched(&r, &w.b, &w.inf, &w.tank, false, DT);
    }
    // Assert: its card
    assert!(recon.card_open(w.band), "the card after {} s of watching", p.scout_watch_s);
    let card = band_card(&w.cfg.role, &w.b, &w.inf, w.band);
    assert_eq!(card.men, men, "{card:?}");
    assert!(card.radio, "{card:?}");
    // Act: snipers now, they mark its radio man
    for m in &mut w.inf.squads[ours].soldiers {
        m.role = sniper;
    }
    let mut recon = Recon::default();
    for _ in 0..10 {
        w.b.step(&r, &mut w.inf, &w.tank, None, DT);
        recon.watched(&r, &w.b, &w.inf, &w.tank, false, DT);
    }
    assert!(recon.marked.contains(&(s, 1)), "the radio man marked: {:?}", recon.marked);
    // Act: one sniper far behind it fires till he hits; the others out of it
    for (i, m) in w.inf.squads[ours].soldiers.iter_mut().enumerate() {
        if i > 0 {
            m.hp = 0.0;
        }
    }
    let far = at - dir * SNIPE_M;
    let far_y = w.inf.nav.cell_at(far).map_or(0.0, |c| w.inf.nav.top_at(c));
    {
        let m = &mut w.inf.squads[ours].soldiers[0];
        (m.pos, m.y, m.cool) = (far, far_y, 0.0);
        m.path.clear();
    }
    w.inf.squads[ours].posture = Posture::Free;
    w.b.bands[w.band].contact = None;
    // till he hits: a minute at most (20 s before the aim before the shot, the director's «A», took six misses once)
    let mut hit = false;
    for _ in 0..60 * 60 {
        w.b.step(&r, &mut w.inf, &w.tank, None, DT);
        if w.inf.squads[s].soldiers.iter().any(|m| m.hp < 1e6) {
            hit = true;
            break;
        }
    }
    // Assert
    assert!(hit, "the sniper hit one of them");
    let c = w.b.bands[w.band].contact.expect("a contact from the shot");
    assert_eq!(c.why, Why::Bearing, "{c:?}");
    assert!(!c.seen, "{c:?}");
    let off = w.inf.squads[s].soldiers.iter().map(|m| (far - m.pos).angle_to(c.at - m.pos).abs().to_degrees()).fold(f32::INFINITY, f32::min);
    assert!(off <= p.sniper_dir_err_deg + 0.01, "the direction off by {off:.1} degrees");
    assert!(w.b.notice_m(w.band, TargetId::Squad(ours)) < 100.0, "the band has not seen him");
    println!("cecchino: direzione sbagliata di {off:.1} gradi, scheda {card:?}");
}

/// P11 in this mode, on its own ground: the probed band, with a radio, sees our squad within touch and opens a report; the
/// tank 50 m off hears it on our radio with its wind, and with the tank 200 m off the same report is not heard.
fn tapped(w: &mut World) {
    let r = rules(&w.cfg);
    let reach = w.cfg.ai.command.intercept_m;
    let s = w.b.bands[w.band].squad;
    let ours = w.inf.squads.iter().position(|q| q.side == Side::Player).expect("a squad of ours");
    for (k, q) in w.inf.squads.iter_mut().enumerate() {
        if k != s && k != ours {
            q.soldiers.iter_mut().for_each(|m| m.hp = 0.0);
        }
    }
    w.inf.squads[ours].posture = Posture::Hold;
    w.b.board.clear();
    w.b.bands[w.band].radio = Some(1);
    let (at, dir) = open_spot(w);
    let top = w.inf.nav.cell_at(at).map_or(0.0, |c| w.inf.nav.top_at(c));
    for (i, m) in w.inf.squads[s].soldiers.iter_mut().enumerate() {
        (m.pos, m.y) = (at + Vec2::new(i as f32 * 0.4, 0.0), top);
        m.path.clear();
    }
    stand_ours(&mut w.inf, ours, at + dir * 2.0);
    // no scout among them: a scout's own ear would hear it at once
    let rifle = w.cfg.role.iter().position(|d| d.id == "rifle").expect("the role");
    w.inf.squads[ours].soldiers.iter_mut().for_each(|m| m.role = rifle);
    for (far, hears) in [(200.0, false), (50.0, true)] {
        w.b.radio.clear();
        w.b.reports.clear();
        w.b.bands[w.band].contact = None;
        w.b.bands[w.band].notice.clear();
        w.tank.pos = at + Vec2::new(far, 0.0);
        w.b.tank_hp = w.b.tank_max.max(1.0);
        for _ in 0..60 * 3 {
            w.b.step(&r, &mut w.inf, &w.tank, None, DT);
        }
        let heard: Vec<&str> = w.b.radio.iter().filter(|l| l.text.starts_with("Intercettato")).map(|l| l.text.as_str()).collect();
        assert_eq!(heard.iter().any(|l| l.contains("rapporto")), hears, "tank {far} m off (reach {reach}): {heard:?}");
        println!("intercettato a {far} m: {heard:?}");
    }
}

#[test]
fn the_game_s_sectors_apply_the_cones_the_counter_the_bushes_the_eye_what_the_bands_know_their_reports_targets_commander_scouts_and_intercepts() {
    let mut w = game();
    bushes_hide(&mut w);
    let mut w = game();
    cones_and_counter(&mut w);
    let mut w = game();
    origins(&mut w);
    let mut w = game();
    reports(&mut w);
    let mut w = game();
    focus(&mut w);
    let mut w = game();
    commander(&mut w);
    let mut w = game();
    scouts(&mut w);
    let mut w = game();
    tapped(&mut w);
}

#[test]
fn the_sandbox_applies_the_cones_the_counter_the_bushes_the_eye_what_the_bands_know_their_reports_targets_commander_scouts_and_intercepts() {
    let mut w = sandbox();
    bushes_hide(&mut w);
    let mut w = sandbox();
    cones_and_counter(&mut w);
    let mut w = sandbox();
    origins(&mut w);
    let mut w = sandbox();
    reports(&mut w);
    let mut w = sandbox();
    focus(&mut w);
    let mut w = sandbox();
    commander(&mut w);
    let mut w = sandbox();
    scouts(&mut w);
    let mut w = sandbox();
    tapped(&mut w);
}

#[test]
fn the_module_stages_apply_the_cones_the_counter_the_bushes_the_eye_what_the_bands_know_their_reports_targets_commander_scouts_and_intercepts() {
    let mut w = modules();
    bushes_hide(&mut w);
    let mut w = modules();
    cones_and_counter(&mut w);
    let mut w = modules();
    origins(&mut w);
    let mut w = modules();
    reports(&mut w);
    let mut w = modules();
    focus(&mut w);
    let mut w = modules();
    commander(&mut w);
    let mut w = modules();
    scouts(&mut w);
    let mut w = modules();
    tapped(&mut w);
}
