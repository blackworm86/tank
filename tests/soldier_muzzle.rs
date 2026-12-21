//! A soldier's shot leaves his weapon's muzzle, and only once he is turned and aimed (the director, 2026-12-19: «i
//! proiettili non partono dalla loro arma; a volte il proiettile parte dalla schiena, oppure parte prima che
//! l'animazione del soldato dello sparo cominci»).
//!
//! Every role with a model, ours and the Horde's, is read from its real `.glb` in a window-less app with the
//! soldiers' own systems (src/presentation/soldier_model.rs): one man of each stands facing away from his target and
//! takes his aim as the fight has him take it each step (`Soldier::take_aim`, the director's «A»); the step his weapon is
//! on the target and raised, the battle's shot is handed to him as the fight hands it (a held shot, from his eye), and
//! the frames run at 60 a second till the round shows. Measured in the frame it shows: where it starts against his
//! `FX.muzzle` there, his figure against the line to the target, and the time since he began to aim against his turn.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{
    animation::AnimationPlugin, asset::AssetPlugin, gltf::GltfPlugin, mesh::MeshPlugin, prelude::*,
    time::TimeUpdateStrategy, world_serialization::WorldSerializationPlugin,
};
use rustline::{
    config::GameConfig,
    presentation::{
        soldier_model::{Held, HeldShot, HeldShots, SoldierModelPlugin, SoldierRig},
        squad_view::SoldierModel,
        tank_view::StandIn,
        tracer_view::Streaks,
    },
    horde::fire::{Round, Volley, WKind},
    systems::{
        fx::Fx,
        heavy::HeavyRound,
        infantry::{FiredBy, Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
    },
};

/// The frame time, seconds.
const FRAME_S: f32 = 1.0 / 60.0;
/// The most a shot may start off the muzzle drawn in its frame, metres («oltre pochi centimetri»).
const MUZZLE_TOL_M: f32 = 0.03;
/// The most his figure may point off the line to his target when his shot shows, degrees.
const FACE_TOL_DEG: f32 = 25.0;
/// Where the target stands from each man: right behind him (he faces +z, it is at -z), 15 m off, at eye height.
const TARGET_BACK_M: f32 = 15.0;
/// The men's spacing along x, metres.
const SPACING_M: f32 = 6.0;

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// The roles with a model, by their index in `[[role]]`, ours and the Horde's.
fn modelled_roles(cfg: &GameConfig) -> Vec<(usize, String)> {
    let mut v: Vec<(usize, String)> = cfg.role.iter().enumerate().filter(|(_, r)| cfg.soldier_model.models.contains_key(&r.id)).map(|(i, r)| (i, r.id.clone())).collect();
    v.sort_by(|a, b| a.1.cmp(&b.1));
    v
}

/// The app: the asset reader on assets/, the glTF loader, the animation and transform systems, the soldiers' models;
/// one squad per side, a man of each modelled role in it, 6 m apart, facing +z.
fn app(cfg: &GameConfig, roles: &[(usize, String)]) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").to_string_lossy().into_owned(), ..default() },
        TransformPlugin,
        WorldSerializationPlugin,
        MeshPlugin,
        GltfPlugin::default(),
        AnimationPlugin,
    ));
    app.init_asset::<StandardMaterial>().init_asset::<Image>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME_S)));
    app.insert_resource(cfg.clone());
    app.init_resource::<Streaks>().init_resource::<Fx>();
    let mut ours = Vec::new();
    let mut theirs = Vec::new();
    for (k, (role, id)) in roles.iter().enumerate() {
        let m = Soldier::new(*role, Vec2::new(10.0 + k as f32 * SPACING_M, 20.0), 0.0, 0.0, 100.0);
        if id.starts_with("r_") { theirs.push(m) } else { ours.push(m) }
    }
    let squads = vec![Squad::new(Side::Player, ours), Squad::new(Side::Raider, theirs)];
    app.insert_resource(Infantry { squads, nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() });
    app.add_plugins(SoldierModelPlugin);
    app.finish();
    app.cleanup();
    // each man as the squads' drawing makes him: his root at his feet facing his heading, a stand-in box under it
    let inf = app.world().resource::<Infantry>().clone();
    for (s, q) in inf.squads.iter().enumerate() {
        for (i, m) in q.soldiers.iter().enumerate() {
            let e = app.world_mut().spawn((SoldierModel(s, i), Transform::from_xyz(m.pos.x, m.y, m.pos.y).with_rotation(Quat::from_rotation_y(m.heading)), Visibility::default())).id();
            let box_ = app.world_mut().spawn((StandIn, Transform::default(), Visibility::default())).id();
            app.world_mut().entity_mut(e).add_child(box_);
        }
    }
    app
}

/// How long, in real time, the men's `.glb`s may take to be read from disk and rigged: the frames carry a fixed game
/// time, so on a loaded machine the asset tasks lag behind any count of frames; only the real clock bounds them.
const LOAD_LIMIT: Duration = Duration::from_secs(180);

/// Runs frames till every man is rigged (his model read and his scene in), however many it takes, within `LOAD_LIMIT`
/// of real time.
fn till_rigged(app: &mut App, men: usize) {
    let start = Instant::now();
    while start.elapsed() < LOAD_LIMIT {
        app.update();
        if app.world_mut().query::<&SoldierRig>().iter(app.world()).count() >= men {
            // a few more for the idle clip to settle
            for _ in 0..10 {
                app.update();
            }
            return;
        }
        // leave the asset tasks the processor between frames
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the soldiers' models were not rigged in {LOAD_LIMIT:?}");
}

/// What a man's shot looked like when it showed.
struct Shown {
    role: String,
    /// Where the streak started, and his muzzle drawn in that frame.
    start: Vec3,
    muzzle: Vec3,
    /// His figure's bearing off the line to his target, degrees, and where his muzzle is against his feet along it.
    face_off_deg: f32,
    muzzle_along_m: f32,
    /// Seconds from the shot to the frame it showed.
    after_s: f32,
}

/// Every modelled man fires at a target right behind him: the frames run till each round shows.
fn fire_behind() -> Vec<Shown> {
    let cfg = shipped_config();
    let roles = modelled_roles(&cfg);
    assert!(roles.len() >= 10, "the modelled roles, ours and the Horde's: {roles:?}");
    let mut app = app(&cfg, &roles);
    till_rigged(&mut app, roles.len());
    // each man's target right behind him
    let inf = app.world().resource::<Infantry>().clone();
    let mut who = Vec::new();
    for (s, q) in inf.squads.iter().enumerate() {
        for (i, m) in q.soldiers.iter().enumerate() {
            let eye = Vec3::new(m.pos.x, m.y + cfg.combat.eye_m, m.pos.y);
            who.push(((s, i), cfg.role[m.role].id.clone(), m.pos, eye - Vec3::Z * TARGET_BACK_M));
        }
    }
    let mut fired = vec![false; who.len()];
    let mut shown: Vec<Shown> = Vec::new();
    let mut seen = 0;
    for f in 1..=120 {
        // the fight's step: each man aims, and the step he is on it his shot is handed over from his eye
        let now = app.world().resource::<Time>().elapsed_secs();
        for (k, ((s, i), _, _, to)) in who.iter().enumerate() {
            if fired[k] {
                continue;
            }
            let ready = app.world_mut().resource_mut::<Infantry>().squads[*s].soldiers[*i].take_aim(to.xz(), &cfg.combat, FRAME_S);
            if ready {
                fired[k] = true;
                let eye = Vec3::new(to.x, to.y, to.z + TARGET_BACK_M);
                app.world_mut().resource_mut::<HeldShots>().list.push(HeldShot { by: (*s, *i), from: eye, to: *to, what: Held::Tracer([1.0, 0.5, 0.2], None), since: now, out_at: None });
            }
        }
        app.update();
        let list = app.world().resource::<Streaks>().list.clone();
        for st in list.iter().skip(seen) {
            // whose: the man whose target it went at
            let ((s, i), role, pos, to) = who.iter().find(|w| w.3.distance(st.to) < 1e-3).expect("a streak of one of the men").clone();
            let w = app.world_mut();
            let (muzzle, face) = w.query::<(&SoldierModel, &SoldierRig)>().iter(w).find(|(k, _)| k.0 == s && k.1 == i).map(|(_, r)| (r.muzzle, r.face)).expect("his rig");
            let muzzle = muzzle.unwrap_or_else(|| panic!("{role}: the model has no FX.muzzle"));
            let muzzle = w.get::<GlobalTransform>(muzzle).expect("the muzzle's place").translation();
            let line = (to.xz() - pos).normalize();
            // his heading is 0 (+z): his figure faces it turned by `face`
            let fig = Vec2::new(face.sin(), face.cos());
            shown.push(Shown {
                role,
                start: st.from,
                muzzle,
                face_off_deg: fig.angle_to(line).abs().to_degrees(),
                muzzle_along_m: (muzzle.xz() - pos).dot(line),
                after_s: f as f32 * FRAME_S,
            });
        }
        seen = list.len();
        if shown.len() == who.len() {
            break;
        }
    }
    assert_eq!(shown.len(), who.len(), "every man's round showed within two seconds");
    for s in &shown {
        eprintln!("{:>10}: start {:?} muzzle {:?} figure {:.0} deg off, muzzle {:.2} m ahead, after {:.3} s", s.role, s.start, s.muzzle, s.face_off_deg, s.muzzle_along_m, s.after_s);
    }
    shown
}

#[test]
fn every_soldiers_round_starts_at_his_weapons_muzzle_in_the_frame_it_shows() {
    let cfg = shipped_config();
    for s in fire_behind() {
        let d = s.start.distance(s.muzzle);
        assert!(d <= MUZZLE_TOL_M, "{}: the round starts {d:.3} m from his muzzle ({:?} against {:?})", s.role, s.start, s.muzzle);
        // and the muzzle is his weapon's, not his eye: off the battle's point by the gun's reach (a dog bites with its
        // mouth, under a man's hands: its FX.muzzle is the nose's tip)
        assert!(s.role == "dog" || s.muzzle.y > cfg.combat.eye_m * 0.8, "{}: muzzle {:?} too low for a weapon in his hands", s.role, s.muzzle);
    }
}

#[test]
fn no_soldiers_round_shows_before_he_is_turned_to_his_target_and_his_clip_fires() {
    let cfg = shipped_config();
    // turning round to a target right behind him takes the battle's half turn (`aim_max_s`, less its tolerance)
    let turn_s = rustline::systems::infantry::aim_time(&cfg.combat, std::f32::consts::PI);
    for s in fire_behind() {
        assert!(s.face_off_deg <= FACE_TOL_DEG, "{}: his figure is {:.0} degrees off his target when his round shows", s.role, s.face_off_deg);
        assert!(s.muzzle_along_m > 0.0, "{}: his muzzle is {:.2} m behind him on the line to his target: the round left his back", s.role, s.muzzle_along_m);
        assert!(s.after_s >= turn_s, "{}: his round showed {:.3} s after he began to aim, before he could turn ({turn_s:.3} s)", s.role, s.after_s);
    }
}

/// A rocket's launch point as the battle has it: 0.6 m toward the target, at shoulder height (garrison.rs
/// `rocket_muzzle`), and its speed, m/s.
fn battle_rocket(at: Vec2, to: Vec3) -> (Vec3, Vec3) {
    let from = Vec3::new(at.x, 1.3, at.y) + (to - Vec3::new(at.x, 1.3, at.y)).normalize() * 0.6;
    (from, (to - from).normalize() * 26.0)
}

#[test]
fn a_rocket_ours_or_the_hordes_shows_out_of_its_mans_tube_and_only_at_his_fire_frame() {
    let cfg = shipped_config();
    let roles: Vec<(usize, String)> = modelled_roles(&cfg).into_iter().filter(|(_, id)| id == "at" || id == "r_rpg").collect();
    assert_eq!(roles.len(), 2, "our anti-tank man and the Horde's rocket man have models");
    let mut app = app(&cfg, &roles);
    app.init_resource::<Volley>();
    till_rigged(&mut app, 2);
    let inf = app.world().resource::<Infantry>().clone();
    // ours (squad 0) and theirs (squad 1), each one man, a hull right behind him
    let (ours, theirs) = (inf.squads[0].soldiers[0].pos, inf.squads[1].soldiers[0].pos);
    let (to_o, to_t) = (Vec3::new(ours.x, 1.5, ours.y - 20.0), Vec3::new(theirs.x, 1.5, theirs.y - 20.0));
    // each turns his tube on his hull as the fight has him do, and launches the step he is on it
    let mut t_aim = 0.0;
    loop {
        let w = app.world_mut();
        let mut inf = w.resource_mut::<Infantry>();
        let a = inf.squads[0].soldiers[0].take_aim(to_o.xz(), &cfg.combat, FRAME_S);
        let b = inf.squads[1].soldiers[0].take_aim(to_t.xz(), &cfg.combat, FRAME_S);
        if a && b {
            break;
        }
        app.update();
        t_aim += FRAME_S;
        assert!(t_aim < 2.0, "they never got their tubes on the hulls");
    }
    let (from_t, vel_t) = battle_rocket(theirs, to_t);
    app.world_mut().resource_mut::<Volley>().shoot_by(Round { id: 0, pos: from_t, vel: vel_t, g: 3.0, kind: WKind::Rocket, damage: 1.0, blast: 1.0, origin: from_t, life: 3.0 }, (1, 0), to_t);
    let (from_o, vel_o) = battle_rocket(ours, to_o);
    let rocket = app
        .world_mut()
        .spawn((
            FiredBy { by: (0, 0), to: to_o, show: rustline::horde::fire::Show { held: true, off: Vec3::ZERO } },
            HeavyRound { cloud: None, wire: false, lay: None, pos: from_o, vel: vel_o, g: 3.0, dmg: 1.0, blast: 1.0, bld_k: 1.0, from: from_o, to: to_o, life: 3.0, ground_k: 1.0, column: false, home: None, turn: 0.0, shot: None },
        ))
        .id();
    let muzzle_of = |app: &mut App, s: usize| {
        let w = app.world_mut();
        let m = w.query::<(&SoldierModel, &SoldierRig)>().iter(w).find(|(k, _)| k.0 == s).and_then(|(_, r)| r.muzzle).expect("his FX.muzzle");
        w.get::<GlobalTransform>(m).expect("its place").translation()
    };
    let (mut out_t, mut out_o) = (None, None);
    for f in 1..=120 {
        app.update();
        let t = t_aim + f as f32 * FRAME_S;
        let v = app.world().resource::<Volley>();
        let r = v.rounds[0];
        if out_t.is_none()
            && let Some(at) = v.drawn_at(&r)
        {
            out_t = Some((t, at, muzzle_of(&mut app, 1)));
        }
        let f = *app.world().get::<FiredBy>(rocket).expect("our rocket");
        if out_o.is_none() && !f.show.held {
            let at = app.world().get::<HeavyRound>(rocket).expect("our rocket").pos + f.show.off;
            out_o = Some((t, at, muzzle_of(&mut app, 0)));
        }
        if out_t.is_some() && out_o.is_some() {
            break;
        }
    }
    let turn_s = rustline::systems::infantry::aim_time(&cfg.combat, std::f32::consts::PI);
    for (who, out) in [("r_rpg", out_t), ("at", out_o)] {
        let (t, at, muzzle) = out.unwrap_or_else(|| panic!("{who}: his rocket never left his hands"));
        eprintln!("{who}: rocket shown at {at:?}, muzzle {muzzle:?}, after {t:.3} s");
        assert!(at.distance(muzzle) <= MUZZLE_TOL_M, "{who}: the rocket shows {:.3} m from his tube's muzzle", at.distance(muzzle));
        assert!(t >= turn_s, "{who}: his rocket showed {t:.3} s after he began to aim, before he could turn round ({turn_s:.3} s)");
    }
}
