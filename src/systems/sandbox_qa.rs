//! The sandbox's automatic player (`RUSTLINE_SANDBOX_QA=<folder>`, the director 2026-12-10: "Esegui un test accurato
//! anche tu, provando scafi, armi e nemici"): a script that plays the sandbox as a player would, with the mouse and
//! the buttons (it writes [`PlayerControls`] after the window's own reading), and measures what happens:
//!
//! - the coax: where its tracers end against where the cursor is (empty ground, a cursor short of, beside and past a
//!   raider, a vehicle, behind a wall);
//! - the cannon: where each Colpo bursts against the aim point, on open ground;
//! - every Horde vehicle hit by AP, HEAT and FRAG from 25 m (the hit points it lost);
//! - every building of the sandbox's map hit by FRAG, HEAT and AP from 30 m with the 105 (voxels gone, collapses),
//!   a photo before and after each;
//! - FRAG on a band of raiders (men down), then the enemies let act for a while.
//!
//! Each line it prints starts with `rustline qa:`. To save time it empties the gun's reload before each shot and
//! moves the tank by hand (the drive is not what it tests). It quits when done.

use bevy::prelude::*;

use super::{
    Blast, PlayerControls, ShotStats, TankPrev,
    combat::Battle,
    destruction::Destruction,
    gunnery::Gun,
    infantry::{Infantry, Side},
    tank::Tank,
};
use crate::{
    config::GameConfig,
    horde::Fleet,
    world::{VoxelMap, gis::GisMap},
};

/// What the script aims at; resolved when its step begins.
#[derive(Clone, Debug)]
enum At {
    /// The ground `ahead` metres along the tank's heading and `right` to its right.
    Ground(f32, f32),
    /// On the line to the nearest live raider, at `k` of his distance (1: his chest; 1.3: past him, on the ground).
    LineToRaider(f32),
    /// The ground `m` metres beside the nearest live raider, across the line to him.
    BesideRaider(f32),
    /// The live Horde vehicle of this kind, at its middle's height.
    Veh(&'static str),
    /// The building `i` of the map's pack: its face toward the tank, `dx` metres from its middle, 2 m up; `behind`
    /// metres inside it.
    Bld(usize, f32, f32),
}

/// One step of the script.
#[derive(Clone, Debug)]
enum Step {
    Wait(f32),
    Shot(String),
    Key(KeyCode),
    /// The tank back at the map's start, facing south.
    Home,
    /// In front of building `i`, `back` metres off its face, facing it.
    FaceBld(usize, f32),
    /// 25 m from the vehicle of this kind (on the side toward the map's start), facing it.
    FaceVeh(&'static str),
    Coax(&'static str, At, f32),
    Fire(&'static str, &'static str, At),
    Note(String),
    /// What a shot did, written once its effects have had time: what, Colpo, voxels and falls and raiders before,
    /// the vehicle's kind and hit points before.
    Report(&'static str, &'static str, usize, u32, usize, Option<(&'static str, f32)>),
}

/// The script's state.
#[derive(Default)]
pub(super) struct Qa {
    steps: Vec<Step>,
    i: usize,
    t: f32,
    started: bool,
    mouse: Option<Vec3>,
    tracers: Vec<Vec3>,
    fired: bool,
    shots0: u32,
    aim: Vec3,
    done: bool,
}

fn script(n_bld: usize) -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Note("scafo leggero, 75 mm".into())];
    // the coax
    s.push(Coax("terreno vuoto 15 m avanti, 25 m a destra", At::Ground(15.0, 25.0), 3.0));
    s.push(Shot("qa-coax-vuoto.png".into()));
    s.push(Coax("cursore a metà strada verso un predone", At::LineToRaider(0.4), 3.0));
    s.push(Shot("qa-coax-meta.png".into()));
    s.push(Coax("cursore 4 m di fianco a un predone", At::BesideRaider(4.0), 3.0));
    s.push(Coax("cursore 10 m oltre un predone", At::LineToRaider(1.3), 3.0));
    s.push(Coax("cursore sul buggy", At::Veh("buggy"), 3.0));
    // the cannon on open ground
    for c in ["ap", "heat", "frag"] {
        for (a, r) in [(20.0, 25.0), (45.0, 30.0)] {
            s.push(Fire("mira a terra", c, At::Ground(a, r)));
        }
    }
    s.push(Shot("qa-cannone-terra.png".into()));
    // every Horde vehicle, from 25 m
    for k in ["bike", "buggy", "technical", "truck", "r_spg", "r_tank", "boss", "depot"] {
        s.push(FaceVeh(k));
        s.push(Wait(0.5));
        for c in ["ap", "heat", "frag"] {
            s.push(Fire("mezzo", c, At::Veh(k)));
        }
    }
    s.push(Shot("qa-mezzi.png".into()));
    // the 105 on every building
    s.push(Key(KeyCode::F8));
    s.push(Wait(3.0));
    s.push(Note("carro da battaglia, 105 mm".into()));
    for b in 0..n_bld {
        s.push(FaceBld(b, 30.0));
        s.push(Wait(1.0));
        s.push(Shot(format!("qa-edificio-{b}-prima.png")));
        s.push(Fire("edificio", "frag", At::Bld(b, -3.0, 0.0)));
        s.push(Fire("edificio", "heat", At::Bld(b, 0.0, 0.0)));
        s.push(Fire("edificio", "ap", At::Bld(b, 3.0, 0.0)));
        s.push(Wait(3.0));
        s.push(Shot(format!("qa-edificio-{b}-dopo.png")));
        if b == 0 {
            s.push(Coax("cursore 6 m dentro l'edificio, dietro il muro", At::Bld(b, 0.0, 6.0), 2.0));
        }
    }
    // a band of raiders, the 105's FRAG, then the 25 mm's
    s.push(Home);
    s.push(Wait(1.0));
    s.push(Fire("squadra", "frag", At::LineToRaider(1.0)));
    s.push(Key(KeyCode::F8));
    s.push(Wait(3.0));
    s.push(Note("APC, 25 mm".into()));
    s.push(Fire("squadra", "frag", At::LineToRaider(1.0)));
    s.push(Fire("squadra", "frag", At::LineToRaider(1.0)));
    s.push(Shot("qa-fanteria.png".into()));
    // the enemies let act
    s.push(Key(KeyCode::F5));
    s.push(Wait(15.0));
    s.push(Shot("qa-attivi.png".into()));
    s
}

/// The nearest live raider to `p`: his position and ground height.
fn nearest_raider(inf: &Infantry, p: Vec2) -> Option<(Vec2, f32)> {
    inf.squads
        .iter()
        .filter(|q| q.side == Side::Raider)
        .flat_map(|q| q.soldiers.iter().filter(|m| m.alive()))
        .map(|m| (m.pos, m.y))
        .min_by(|a, b| a.0.distance(p).total_cmp(&b.0.distance(p)))
}

fn raiders_alive(inf: &Infantry) -> usize {
    inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive()).count()
}

/// The live vehicle of kind `k`: its position, its middle's height, its hit points.
fn veh(fleet: &Fleet, k: &str) -> Option<(Vec2, f32, f32)> {
    fleet.vehs.iter().find(|v| v.hit.alive() && fleet.defs.get(v.kind).is_some_and(|d| d.id == k)).map(|v| (v.d.pos, v.y + v.hit.top * 0.5, v.hit.hp))
}

/// The bounding box of building `i` of the pack: west, north, east, south (x, z), and its kind.
fn bld(gis: &GisMap, i: usize) -> Option<([f32; 4], String)> {
    gis.0.vectors.buildings.get(i).map(|b| (b.bbox.map(|v| v as f32), b.kind.clone()))
}

/// Puts the tank at `p` facing `face` (radians), on the first pose that fits.
fn put(cfg: &GameConfig, map: &VoxelMap, tank: &mut Tank, prev: &mut TankPrev, p: Vec2, face: f32) {
    if let Some(t) = Tank::spawn_near(&cfg.tank, map, p, face) {
        *tank = t.clone();
        prev.0 = t;
    }
}

/// The script, one frame: after the window's reading of the controls, before the fixed step.
#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut qa: Local<Qa>,
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    (map, gis, inf, fleet, battle, destr, start): (
        Option<Res<VoxelMap>>,
        Option<Res<GisMap>>,
        Option<Res<Infantry>>,
        Option<Res<Fleet>>,
        Option<Res<Battle>>,
        Option<Res<Destruction>>,
        Option<Res<super::StartPos>>,
    ),
    stats: Res<ShotStats>,
    mut c: ResMut<PlayerControls>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut blasts: MessageReader<Blast>,
    mut tanks: Query<(&mut Tank, &mut TankPrev, &mut Gun)>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(dir) = std::env::var_os("RUSTLINE_SANDBOX_QA").map(std::path::PathBuf::from) else { return };
    let bursts: Vec<Vec3> = blasts.read().map(|b| b.at).collect();
    if qa.done {
        return;
    }
    let (Some(map), Some(inf), Some(fleet), Some(battle), Some(start)) = (map, inf, fleet, battle, start) else { return };
    let Ok((mut tank, mut prev, mut gun)) = tanks.single_mut() else { return };
    if !qa.started {
        qa.started = true;
        qa.steps = script(gis.as_ref().map_or(0, |g| g.0.vectors.buildings.len()));
        let _ = std::fs::create_dir_all(&dir);
    }
    let dt = real.delta_secs();
    let first = qa.t == 0.0;
    qa.t += dt;
    c.trigger = false;
    c.coax = false;
    if let Some(m) = qa.mouse {
        c.mouse = Some(m);
    }
    let Some(step) = qa.steps.get(qa.i).cloned() else {
        qa.done = true;
        println!("rustline qa: fine");
        exit.write(AppExit::Success);
        return;
    };
    let ground = |p: Vec2| Vec3::new(p.x, map.height_at(p.x, p.y), p.y);
    let falls = || destr.as_ref().map_or(0, |d| d.stats.falls);
    let resolve = |at: &At, tank: &Tank| -> Option<Vec3> {
        let fwd = Vec2::new(tank.heading.sin(), tank.heading.cos());
        let right = Vec2::new(-fwd.y, fwd.x);
        match *at {
            At::Ground(a, r) => Some(ground(tank.pos + fwd * a + right * r)),
            At::LineToRaider(k) => nearest_raider(&inf, tank.pos).map(|(p, y)| {
                if (k - 1.0).abs() < 1e-3 { Vec3::new(p.x, y + 1.0, p.y) } else { ground(tank.pos + (p - tank.pos) * k) }
            }),
            At::BesideRaider(m) => nearest_raider(&inf, tank.pos).map(|(p, _)| {
                let d = (p - tank.pos).normalize_or_zero();
                ground(p + Vec2::new(-d.y, d.x) * m)
            }),
            At::Veh(k) => veh(&fleet, k).map(|(p, y, _)| Vec3::new(p.x, y, p.y)),
            At::Bld(i, dx, behind) => gis.as_ref().and_then(|g| bld(g, i)).map(|(b, _)| {
                let cx = (b[0] + b[2]) * 0.5 + dx;
                Vec3::new(cx, map.height_at(cx, b[1] - 1.0) + 2.0, b[1] + behind)
            }),
        }
    };
    let mut advance = false;
    match step {
        Step::Wait(s) => advance = qa.t >= s,
        Step::Note(n) => {
            println!("rustline qa: --- {n}");
            advance = true;
        }
        Step::Shot(name) => {
            use bevy::render::view::screenshot::{Screenshot, save_to_disk};
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(&name)));
            println!("rustline qa: foto {name}");
            advance = true;
        }
        Step::Key(k) => {
            if first {
                keys.press(k);
            } else {
                keys.release(k);
                advance = true;
            }
        }
        Step::Home => {
            put(&cfg, &map, &mut tank, &mut prev, start.0, 0.0);
            advance = true;
        }
        Step::FaceBld(i, back) => {
            if let Some((b, kind)) = gis.as_ref().and_then(|g| bld(g, i)) {
                put(&cfg, &map, &mut tank, &mut prev, Vec2::new((b[0] + b[2]) * 0.5, b[1] - back), 0.0);
                println!("rustline qa: edificio {i} «{kind}» {:.0}x{:.0} m, il carro a {back:.0} m dalla facciata", b[2] - b[0], b[3] - b[1]);
            }
            advance = true;
        }
        Step::FaceVeh(k) => {
            match veh(&fleet, k) {
                Some((p, _, hp)) => {
                    let d = (start.0 - p).normalize_or(Vec2::NEG_Y);
                    put(&cfg, &map, &mut tank, &mut prev, p + d * 25.0, (-d.x).atan2(-d.y));
                    println!("rustline qa: mezzo {k}: {hp:.0} pv");
                }
                None => println!("rustline qa: mezzo {k}: non c'è (già distrutto o mai nato)"),
            }
            advance = true;
        }
        Step::Coax(what, at, secs) => {
            if first {
                qa.mouse = resolve(&at, &tank);
                qa.tracers.clear();
                if qa.mouse.is_none() {
                    println!("rustline qa: coassiale, {what}: bersaglio non trovato");
                    advance = true;
                }
            } else {
                c.coax = true;
                // the coax's new tracers (from the hull's middle, fired by nobody)
                // a tracer is new while younger than this frame (the fixed steps age it)
                let new = battle.tracers.iter().filter(|t| t.side == Side::Player && t.by.0 == usize::MAX && t.age < dt * 0.999).map(|t| t.to);
                qa.tracers.extend(new);
                if qa.t >= secs {
                    let m = qa.mouse.unwrap_or_default();
                    let from = Vec3::new(tank.pos.x, tank.y + cfg.combat.tank_mid_m, tank.pos.y);
                    let dm = (m.xz() - from.xz()).length();
                    let n = qa.tracers.len().max(1) as f32;
                    let dist: Vec<f32> = qa.tracers.iter().map(|t| t.xz().distance(m.xz())).collect();
                    let mean = dist.iter().sum::<f32>() / n;
                    let max = dist.iter().copied().fold(0.0, f32::max);
                    let past = qa.tracers.iter().filter(|t| (t.xz() - from.xz()).length() > dm + 1.0).count();
                    let short = qa.tracers.iter().filter(|t| (t.xz() - from.xz()).length() < dm - 1.0).count();
                    let up = qa.tracers.iter().filter(|t| t.y > map.height_at(t.x, t.z) + 0.6).count();
                    println!(
                        "rustline qa: coassiale, {what}: cursore a {dm:.1} m; {} traccianti, distanza dal cursore media {mean:.1} m, max {max:.1} m; {past} oltre il cursore, {short} prima, {up} finiti in aria (oltre 0,6 m dal suolo)",
                        qa.tracers.len()
                    );
                    qa.mouse = None;
                    advance = true;
                }
            }
        }
        Step::Fire(what, colpo, at) => {
            if first {
                qa.mouse = resolve(&at, &tank);
                qa.fired = false;
                qa.shots0 = gun.shots;
                if let Some(i) = cfg.shell.iter().position(|s| s.id == colpo) {
                    gun.loaded = i;
                }
                if qa.mouse.is_none() {
                    println!("rustline qa: {what} {colpo}: bersaglio non trovato");
                    advance = true;
                }
            } else if !qa.fired {
                // the trigger held from the turret on the aim till the round leaves; the reload emptied only before
                // it, so one round goes
                if gun.shots == qa.shots0 {
                    gun.reload = 0.0;
                    if tank.aligned && qa.t > 0.3 {
                        c.trigger = true;
                    }
                }
                if gun.shots > qa.shots0 {
                    qa.fired = true;
                    qa.aim = qa.mouse.unwrap_or_default();
                    let hp = if let At::Veh(k) = at { veh(&fleet, k).map(|v| (k, v.2)) } else { None };
                    let report = Step::Report(what, colpo, stats.voxels_gone, falls(), raiders_alive(&inf), hp);
                    let i = qa.i;
                    qa.steps.insert(i + 1, Step::Wait(2.0));
                    qa.steps.insert(i + 2, report);
                } else if qa.t > 8.0 {
                    println!("rustline qa: {what} {colpo}: la torretta non si è allineata in 8 s");
                    advance = true;
                }
            } else if let Some(b) = bursts.first() {
                let d = (tank.pos - qa.aim.xz()).length();
                let off = b.xz().distance(qa.aim.xz());
                let long = (b.xz() - tank.pos).length() - d;
                println!(
                    "rustline qa: {what} {colpo}: mira a {d:.1} m, scoppio a {off:.2} m dal punto mirato ({long:+.2} m in lunghezza, {:+.2} m in quota)",
                    b.y - qa.aim.y
                );
                qa.mouse = None;
                advance = true;
            } else if qa.t > 14.0 {
                println!("rustline qa: {what} {colpo}: nessuno scoppio entro 6 s dallo sparo");
                qa.mouse = None;
                advance = true;
            }
        }
        Step::Report(what, colpo, vox, fl, men, hp) => {
            let vox = stats.voxels_gone.saturating_sub(vox);
            let fl = falls().saturating_sub(fl);
            let men = men.saturating_sub(raiders_alive(&inf));
            let veh_txt = hp.map_or(String::new(), |(k, h)| format!(", {k}: {h:.0} → {:.0} pv", veh(&fleet, k).map_or(0.0, |v| v.2)));
            println!("rustline qa:   effetto {what} {colpo}: {vox} voxel tolti, {fl} crolli, {men} predoni giù{veh_txt}");
            advance = true;
        }
    }
    if advance {
        qa.i += 1;
        qa.t = 0.0;
    }
}
