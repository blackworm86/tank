//! The two new hulls' sounds (the coordinator, 2026-12-24: «In gioco il mech salta e cammina in silenzio»): the mech's
//! heavy step at each foot set down, louder running, its torso's servo, its Jump Jets lit, roaring up, braking and its
//! landing's thud; the hovertank's fans, higher as it goes faster, and a puff of air as it sets off and brakes. Made as
//! the game's other sounds are (src/presentation/sound.rs, synthesised, no recordings), their numbers in
//! `[sound.hull]` (config/game.toml).

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::sound::{self, Footfall, HullEar, HullNow, LoopKind, Motion, RATE, Sfx, SfxKind},
    systems::mech::JumpPhase,
};

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// The root mean square of a stretch of samples.
fn rms(s: &[f32]) -> f32 {
    (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt()
}

/// A hull standing at the origin, its torso still, no jump.
fn still(motion: Motion) -> HullNow {
    HullNow { motion, at: Vec2::ZERO, speed: 0.0, turn: 0.0, jump: None }
}

/// The one-shot sounds a run of frames made (60 a second), each frame's `now` given by `at(frame)`.
fn run(cfg: &GameConfig, frames: usize, at: impl Fn(usize) -> HullNow) -> (Vec<(usize, SfxKind)>, Vec<Vec<(LoopKind, f32, f32)>>) {
    let mut ear = HullEar::default();
    let (mut shots, mut loops) = (Vec::new(), Vec::new());
    for i in 0..frames {
        let out = sound::hull_hear(&cfg.sound.hull, &mut ear, &at(i), 1.0 / 60.0);
        shots.extend(out.shots.into_iter().map(|k| (i, k)));
        loops.push(out.loops);
    }
    (shots, loops)
}

#[test]
fn which_hulls_walk_hover_or_roll_on_tracks_by_the_data() {
    // Arrange
    let content = rustline::content::data::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    // Act and assert
    assert_eq!(sound::motion_of(&content, "mech"), Motion::Walks);
    assert_eq!(sound::motion_of(&content, "hovertank"), Motion::Hovers);
    for tracked in ["apc", "light", "mbt", "carro_modulare"] {
        assert_eq!(sound::motion_of(&content, tracked), Motion::Tracks, "{tracked}");
    }
}

#[test]
fn a_foot_set_down_thuds_a_walking_step_and_running_a_heavier_one_where_it_landed() {
    // Arrange: the mech walk's two feet set down, one walking, one running, written as the walk writes them.
    let cfg = shipped_config();
    let run_mps = cfg.sound.hull.run_mps;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).insert_resource(cfg.clone()).add_message::<Footfall>().add_message::<Sfx>().add_systems(Update, sound::hear_footfalls);
    app.world_mut().write_message(Footfall { at: Vec2::new(3.0, 4.0), speed_mps: run_mps * 0.4 });
    app.world_mut().write_message(Footfall { at: Vec2::new(5.0, 6.0), speed_mps: run_mps * 1.2 });
    // Act
    app.update();
    // Assert: a step, then a running step, each where its foot landed.
    let heard: Vec<Sfx> = app.world_mut().resource_mut::<Messages<Sfx>>().drain().collect();
    assert_eq!(heard, vec![Sfx::at(SfxKind::Step, Vec2::new(3.0, 4.0)), Sfx::at(SfxKind::StepRun, Vec2::new(5.0, 6.0))]);
    // and the running step is the louder, both low thuds, not a gun's crack
    let (step, step_run) = (sound::render_hull(&cfg.sound.hull, SfxKind::Step), sound::render_hull(&cfg.sound.hull, SfxKind::StepRun));
    let head = |s: &[f32]| rms(&s[..s.len() / 4]);
    assert!(!step.is_empty() && head(&step) > 0.01, "a step is heard: {}", head(&step));
    assert!(head(&step_run) > head(&step) * 1.2, "running {} over walking {}", head(&step_run), head(&step));
    let crossings = |s: &[f32]| s.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count() as f32 / (s.len() as f32 / RATE as f32);
    let mg = sound::render(SfxKind::Mg);
    assert!(crossings(&step[..step.len() / 4]) * 3.0 < crossings(&mg), "a step rumbles far lower than a machine gun");
}

#[test]
fn in_the_air_of_a_jump_our_mechs_swinging_feet_make_no_steps_another_hulls_still_do() {
    // Arrange: our mech in the air of a jump, a foot "set down" under it and one of a Rats' mech 40 m off.
    let cfg = shipped_config();
    let map = rustline::world::generate_map(&cfg, 1).expect("the map generates");
    let mid = Vec2::splat(map.side_m() * 0.5);
    let tank = rustline::systems::tank::Tank::new(&cfg.tank, &map, mid, 0.0);
    let jump = rustline::systems::mech::Jump { phase: JumpPhase::Flight, t: 0.5, frac: 0.4, from: mid, to: mid + Vec2::Y * 20.0, y_from: 0.0, y_to: 0.0, lift: 6.0, heading: 0.0, touched: false };
    let mut arms = rustline::systems::mech::MechArms::default();
    arms.jump = Some(jump);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).insert_resource(cfg.clone()).insert_resource(arms).add_message::<Footfall>().add_message::<Sfx>().add_systems(Update, sound::hear_footfalls);
    app.world_mut().spawn(tank);
    app.world_mut().write_message(Footfall { at: mid + Vec2::X, speed_mps: 8.0 });
    app.world_mut().write_message(Footfall { at: mid + Vec2::X * 40.0, speed_mps: 1.0 });
    // Act
    app.update();
    // Assert: only the far one's step.
    let heard: Vec<Sfx> = app.world_mut().resource_mut::<Messages<Sfx>>().drain().collect();
    assert_eq!(heard, vec![Sfx::at(SfxKind::Step, mid + Vec2::X * 40.0)]);
}

#[test]
fn a_jump_lights_its_jets_roars_while_it_flies_brakes_before_it_lands_and_thuds_down() {
    // Arrange: a jump as the Jump Jets run it, a fifth of a second crouched, a second and a half in the air, half a
    // second landing.
    let cfg = shipped_config();
    let c = &cfg.sound.hull;
    let phase = |i: usize| -> Option<(JumpPhase, f32)> {
        match i {
            0..10 => None,
            10..22 => Some((JumpPhase::Crouch, (i - 10) as f32 / 12.0)),
            22..112 => Some((JumpPhase::Flight, (i - 22) as f32 / 90.0)),
            112..142 => Some((JumpPhase::Land, (i - 112) as f32 / 30.0)),
            _ => None,
        }
    };
    // Act
    let (shots, loops) = run(&cfg, 160, |i| HullNow { jump: phase(i), ..still(Motion::Walks) });
    // Assert: the jets lit late in the crouch, as the drawing lights their flames (the mech session, 2026-12-24:
    // at 0.35 of it), braked once late in the flight, the thud as it lands, nothing else.
    let kinds: Vec<SfxKind> = shots.iter().map(|&(_, k)| k).collect();
    assert_eq!(kinds, vec![SfxKind::JetOn, SfxKind::JetBrake, SfxKind::Land], "{shots:?}");
    let lit_at = 10 + (c.jet_crouch[0][0] * 12.0).ceil() as usize;
    assert_eq!(shots[0].0, lit_at, "lit in the crouch");
    let brake_at = 22 + (c.brake_frac * 90.0).ceil() as usize;
    assert!(shots[1].0.abs_diff(brake_at) <= 1, "braked at {} not {brake_at}", shots[1].0);
    assert_eq!(shots[2].0, 112, "the thud as it lands");
    // the roar: none on its feet nor early in the crouch, rising to the take-off, full on the climb, eased in the
    // middle of the flight, full again as it brakes, gone soon after it lands
    let jet = |i: usize| loops[i].iter().find(|l| l.0 == LoopKind::Jet).map_or(0.0, |l| l.1);
    assert_eq!(jet(5), 0.0, "on its feet");
    assert_eq!(jet(12), 0.0, "early in the crouch");
    assert!(jet(16) > 0.0 && jet(16) < jet(21), "rising through the crouch: {} then {}", jet(16), jet(21));
    assert!((jet(30) - c.jet_vol).abs() < 1e-4, "full on the climb: {}", jet(30));
    assert!(jet(76) < jet(30) * 0.7, "eased mid-flight: {}", jet(76));
    assert!(jet(100) > jet(76) * 1.5, "full again braking: {}", jet(100));
    assert!(jet(113) > 0.0, "still on as it touches down");
    assert_eq!(jet(125), 0.0, "out soon after");
    assert_eq!(jet(150), 0.0, "landed");
    // its pitch climbs with the roar
    let pitch = |i: usize| loops[i].iter().find(|l| l.0 == LoopKind::Jet).map_or(0.0, |l| l.2);
    assert!(pitch(30) > pitch(16), "higher at full roar");
}

#[test]
fn the_mechs_torso_whines_softly_only_while_it_turns() {
    // Arrange
    let cfg = shipped_config();
    let c = &cfg.sound.hull;
    // Act
    let (_, standing) = run(&cfg, 3, |_| still(Motion::Walks));
    let (_, turning) = run(&cfg, 3, |_| HullNow { turn: c.servo_ref, ..still(Motion::Walks) });
    let (_, tank) = run(&cfg, 3, |_| HullNow { turn: c.servo_ref, ..still(Motion::Tracks) });
    // Assert: none still; soft turning (under the fans' quietest); none on a tracked hull, whose turret is not the
    // mech's torso.
    let servo = |f: &Vec<(LoopKind, f32, f32)>| f.iter().find(|l| l.0 == LoopKind::Servo).map_or(0.0, |l| l.1);
    assert_eq!(servo(&standing[2]), 0.0);
    assert!(servo(&turning[2]) > 0.0 && servo(&turning[2]) <= c.fan_vol[0], "{}", servo(&turning[2]));
    assert_eq!(servo(&tank[2]), 0.0);
}

#[test]
fn the_hovertanks_fans_hum_standing_rise_in_pitch_with_its_speed_and_puff_as_it_sets_off_and_brakes() {
    // Arrange: standing a second, setting off to its full speed in half a second, cruising two seconds, braking to a
    // stop in half a second, standing.
    let cfg = shipped_config();
    let c = &cfg.sound.hull;
    let top = c.fan_ref_mps;
    let speed = |i: usize| -> f32 {
        match i {
            0..60 => 0.0,
            60..90 => top * (i - 60) as f32 / 30.0,
            90..210 => top,
            210..240 => top * (240 - i) as f32 / 30.0,
            _ => 0.0,
        }
    };
    // Act
    let (shots, loops) = run(&cfg, 300, |i| HullNow { speed: speed(i), ..still(Motion::Hovers) });
    // Assert: a puff setting off and one braking, none standing or cruising, nothing else.
    let puffs: Vec<usize> = shots.iter().filter(|s| s.1 == SfxKind::Puff).map(|s| s.0).collect();
    assert_eq!(shots.len(), puffs.len(), "only puffs: {shots:?}");
    assert_eq!(puffs.len(), 2, "{puffs:?}");
    assert!((60..90).contains(&puffs[0]), "setting off: {puffs:?}");
    assert!((210..240).contains(&puffs[1]), "braking: {puffs:?}");
    // the fans always, higher and louder at speed
    let fans = |f: &Vec<(LoopKind, f32, f32)>| *f.iter().find(|l| l.0 == LoopKind::Fans).expect("the fans hum");
    let (rest, cruise) = (fans(&loops[30]), fans(&loops[180]));
    assert!(rest.1 > 0.0, "standing they hum");
    assert!(cruise.1 > rest.1, "louder at speed: {} over {}", cruise.1, rest.1);
    assert!(cruise.2 > rest.2 * 1.2, "higher at speed: {} over {}", cruise.2, rest.2);
    assert!((fans(&loops[290]).2 - rest.2).abs() < 0.05, "down again once stopped");
    // no jets, no servo, and nothing from tracks on the hovertank
    assert!(loops.iter().flatten().all(|l| l.0 == LoopKind::Fans), "only its fans");
}

#[test]
fn a_tracked_tank_keeps_quiet_as_before_and_its_puffs_are_the_hovertanks_only() {
    // Arrange: the battle tank setting off and braking as the hovertank did.
    let cfg = shipped_config();
    let top = cfg.sound.hull.fan_ref_mps;
    // Act
    let (shots, loops) = run(&cfg, 120, |i| HullNow { speed: if (20..80).contains(&i) { top } else { 0.0 }, ..still(Motion::Tracks) });
    // Assert
    assert!(shots.is_empty(), "{shots:?}");
    assert!(loops.iter().all(|f| f.is_empty()));
}

#[test]
fn every_new_sound_is_heard_and_none_clips_its_loops_join_without_a_click() {
    // Arrange
    let cfg = shipped_config();
    let c = &cfg.sound.hull;
    // Act and assert: each one-shot starts loud and fades.
    for k in SfxKind::HULL {
        let s = sound::render_hull(c, k);
        assert!(s.len() > RATE as usize / 20, "{k:?} lasts");
        assert!(s.iter().all(|x| x.is_finite() && x.abs() < 1.5), "{k:?} clips");
        let tenth = s.len() / 10;
        assert!(rms(&s[..tenth * 3]) > 0.01 && rms(&s[s.len() - tenth..]) < rms(&s[..tenth * 3]) * 0.2, "{k:?} fades");
    }
    // each loop is steady and its end meets its start
    for k in LoopKind::ALL {
        let s = sound::render_loop(c, k);
        assert_eq!(s.len(), RATE as usize, "{k:?}: a second");
        assert!(s.iter().all(|x| x.is_finite() && x.abs() < 1.5), "{k:?} clips");
        let half = s.len() / 2;
        let (a, b) = (rms(&s[..half]), rms(&s[half..]));
        assert!(a > 0.005 && (a - b).abs() < a * 0.25, "{k:?} steady: {a} then {b}");
        let step = (s[0] - s[s.len() - 1]).abs();
        let typical = s.windows(2).map(|w| (w[0] - w[1]).abs()).fold(0.0f32, f32::max);
        assert!(step <= typical, "{k:?}: the seam jumps {step}, the largest step inside is {typical}");
    }
}

#[test]
fn a_rats_mechs_jump_lights_its_jets_and_thuds_as_ours_does() {
    // Arrange: the Rats' mech on the field (data/base/units.toml ratti_mech), a jump of its Jump Jets in its kit, just
    // off the ground; no tank of ours.
    use rustline::horde::{Fleet, Veh, VehDef, drive::Drive};
    let cfg = shipped_config();
    let content = rustline::content::data::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")).expect("data/ loads").0;
    let def = VehDef::from_content(&content, "ratti_mech").expect("the Rats' mech in data/");
    let at = Vec2::new(40.0, 60.0);
    let v = Veh {
        kind: 0,
        d: Drive { id: 4, pos: at, heading: 0.0, rad: def.rad, ..Default::default() },
        y: 4.0,
        vy: 4.0,
        pitch: 0.0,
        roll: 0.0,
        turret_yaw: 0.0,
        hit: rustline::systems::hittable::Hittable::new(4, &def.id, def.tracked(), def.hp, def.rad, 2.8),
        tier: 2,
        band: None,
        wps: vec![at],
        wp_i: 0,
        alert: None,
        dest: None,
        path_t: -9.0,
        think: 0.0,
        cool: 9.0,
        foe: None,
        unloaded: false,
        hd_t: -99.0,
        hd_go: false,
        crest_at: None,
        title: None,
        last_foe: None,
        alert_t: 0.0,
        notice: 100.0,
        notice_rate: 0.0,
        notice_t: 0.0,
    };
    let mut fleet = Fleet::default();
    fleet.defs.push(def);
    fleet.vehs.push(v);
    let jump = |phase, frac| rustline::systems::mech::Jump { phase, t: 0.0, frac, from: at, to: at + Vec2::Y * 20.0, y_from: 4.0, y_to: 4.0, lift: 6.0, heading: 0.0, touched: false };
    fleet.kit.start_jump(4, jump(JumpPhase::Flight, 0.1));
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).insert_resource(cfg.clone()).insert_resource(content).insert_resource(fleet).init_resource::<sound::HullLoops>().add_message::<Sfx>().add_systems(Update, sound::hear_hulls);
    // Act: a frame in the air, then one landed
    app.update();
    let lit: Vec<Sfx> = app.world_mut().resource_mut::<Messages<Sfx>>().drain().collect();
    let roar = app.world().resource::<sound::HullLoops>().want.iter().find(|w| w.1 == LoopKind::Jet).copied();
    app.world_mut().resource_mut::<Fleet>().kit.start_jump(4, jump(JumpPhase::Land, 0.05));
    app.update();
    let landed: Vec<Sfx> = app.world_mut().resource_mut::<Messages<Sfx>>().drain().collect();
    // Assert: its jets lit where it is, roaring, then its thud
    assert_eq!(lit, vec![Sfx::at(SfxKind::JetOn, at)]);
    let roar = roar.expect("its jets roar in the air");
    assert!(roar.3 > 0.0 && roar.2 == at, "{roar:?}");
    assert_eq!(landed, vec![Sfx::at(SfxKind::Land, at)]);
}
