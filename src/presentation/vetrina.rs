//! The showcase (`--ai` with `RUSTLINE_AI_VETRINA=1`): six frames at 1280x720 with as many of the game's real signs
//! on the map as fit together, for the director's redrawing of the interface in pixel art (design/icone-mappa.md, its
//! sections A-F). No development sign (F3, the dev text): only what a player sees.
//!
//! - `vetrina-2.png`, at the wheel: the gun's sight on a vehicle of the Horde, the coax on a raider, the bands' symbols
//!   and the radio's marks;
//! - `vetrina-3.png`, the same pause with the order menu open on our squad, its second row chosen (the director's
//!   interface v01, design/interfaccia-v01.md);
//! - `vetrina-4.png`, the pointer over our squad's second card, its detail card open;
//! - `vetrina-5.png`, the pointer on the map where a right click would send the squad into a building: the Load cursor;
//! - `vetrina-6.png`, the big map in the director's frame, the game paused;
//! - `vetrina-1.png`, the tactical pause: the squad picked (its rings, diamonds, paths, queued stops, its order's mark
//!   and the sector it watches), the arrow being dragged, the click's pulse, the radio's circle, the cover shields, the
//!   roles' icons, the health bars, a shaken man's «!», the eye with its bar on one of ours and the arc to who notices
//!   us, bands in their states (the yellow and the red «?», the «!», the retreat's arrow) with their cones, the ghost of
//!   a raider lost, the «?» of a shot heard, a radio man sending and a runner, a mine seen, a text rising, the cursor
//!   with its order's label.
//!
//! The scene is staged on the most open level ground of the map, the tank moved beside it: our squad there, four bands
//! of two 16 m before it, the raiders held still (`Battle::raiders_still`) and our squads holding their fire. While this runs
//! `drive_ai_run` does nothing.

use std::collections::VecDeque;

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    config::GameConfig,
    core::RunMode,
    horde::{Fleet, Spawn},
    presentation::{
        ai_view::AiDebug,
        camera::RtsCamera,
        interface::Floats,
        notice_view::{Ghost, Ghosts, Heard, HeardShot, ShowCones},
        paint::Paint,
        reticle::ScriptCursor,
        squad_view::{CommandView, ground_order},
    },
    systems::{
        PlayerControls,
        ai::{BandState, Contact, Errand, Report, Via, Why},
        combat::{Battle, Notice, TargetId, Yielded},
        infantry::{Infantry, OrderKind, OrderMark, Posture, Side, ground_y},
        minefield::Mines,
        mission::Mission,
        orders::{Sector, Stop},
        tank::Tank,
    },
    world::VoxelMap,
};

/// Whether the showcase runs (`RUSTLINE_AI_VETRINA` set, with `--ai`).
pub fn on() -> bool {
    std::env::var_os("RUSTLINE_AI_VETRINA").is_some()
}

/// Where the showcase puts the game's own pointer (the screen's mouse is not ours to move): a point of the world, or a
/// point of the 1280 x 720 canvas, which wins (over the cards of the interface v01).
#[derive(Resource, Default)]
pub struct VetrinaMouse(pub Option<Vec3>, pub Option<Vec2>);

/// Where the showcase is.
#[derive(Default)]
pub struct VetrinaRun {
    step: u8,
    t: f32,
    /// The scene: its spot, the way to the bands, across.
    at: Vec2,
    fwd: Vec2,
    side: Vec2,
    /// The bands put down: suspicious (its radio man sending), searching (its runner on his way), engaged (it notices
    /// us), retreating, the lost one's.
    bands: Vec<usize>,
    /// The band that has surrendered.
    yielded: Option<usize>,
}

/// The game's pointer where the showcase wants it: after the paint begins, before the pointer is drawn.
pub fn vetrina_mouse(
    want: Res<VetrinaMouse>,
    mut paint: ResMut<Paint>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
) {
    if let Some(s) = want.1 {
        paint.mouse = s;
        return;
    }
    let (Some(p), Ok((cam, gt))) = (want.0, cams.single()) else {
        return;
    };
    if let Ok(v) = cam.world_to_viewport(gt, p) {
        paint.mouse = v;
    }
}

/// The most open level ground of the map for a staged scene, and the way it faces: the most of 63 points round it
/// open, dry, level and on the ground (not a roof), with the fewest buildings or rises in the strip toward the camera,
/// which looks along that way. `None` when no spot has 34 such points.
pub fn open_spot(
    map: &VoxelMap,
    inf: &Infantry,
    pathing: &crate::systems::pathing::PathCfg,
) -> Option<(Vec2, Vec2)> {
    // open, dry, no building, no bush
    let ok = |p: Vec2| {
        inf.nav.cell_at(p).is_some_and(|c| {
            inf.nav.standable(c, pathing) && inf.nav.bld_at(c) == 0 && inf.nav.veil_at(c) == 0.0
        }) && map.ground_at(p.x, p.y).is_some_and(|g| g.water_m < 0.2)
    };
    // the top of a cell and whether it is the ground (not a roof, a wall, a heap)
    let top = |p: Vec2| inf.nav.cell_at(p).map_or(99.0, |c| inf.nav.top_at(c));
    let earth = |p: Vec2| {
        inf.nav.cell_at(p).is_some_and(|c| {
            inf.nav.made[inf.nav.idx_of(c)] == crate::systems::pathing::TOP_GROUND
                && inf.nav.bld_at(c) == 0
        })
    };
    let score = |at: Vec2, d: Vec2| {
        let side = Vec2::new(-d.y, d.x);
        let h = top(at);
        let bad = (-4..=4)
            .flat_map(|x| {
                (-8..=1).map(move |z| at + side * (x as f32 * 4.0) + d * (z as f32 * 4.0))
            })
            .filter(|&p| !earth(p) || top(p) > h + 2.5)
            .count() as i32;
        let good = (-3..=3)
            .flat_map(|x| {
                (-3..=5).map(move |z| at + side * (x as f32 * 6.0) + d * (z as f32 * 5.0))
            })
            .filter(|&p| ok(p) && earth(p) && (top(p) - h).abs() < 1.2)
            .count() as i32;
        (good * 2 - bad * 6, good)
    };
    let side_m = map.side_m();
    (0..(side_m / 8.0) as i32)
        .flat_map(|i| {
            (0..(side_m / 8.0) as i32)
                .map(move |j| Vec2::new(i as f32 * 8.0 + 4.0, j as f32 * 8.0 + 4.0))
        })
        .flat_map(|at| {
            (0..8).map(move |k| (at, Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4)))
        })
        .map(|(at, d)| (score(at, d), at, d))
        .max_by_key(|x| x.0.0)
        .filter(|x| x.0.1 >= 34)
        .map(|((n, g), at, d)| {
            println!("rustline: il posto aperto con {g} punti buoni su 63, punteggio {n}");
            (at, d)
        })
}

/// The development text hidden, after `interface::screen_keys` shows it in every proof run: in the showcase and in
/// P9's proof ([`super::focus_run`]).
pub fn vetrina_hide(mut overlay: Query<&mut Visibility, With<crate::presentation::OverlayText>>) {
    if on() || super::focus_run::on() {
        for mut v in &mut overlay {
            *v = Visibility::Hidden;
        }
    }
}

/// The showcase's run, in Last (see the module).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_vetrina(
    (mode, cfg, real, mut vt): (
        Res<RunMode>,
        Res<GameConfig>,
        Res<Time<Real>>,
        ResMut<Time<Virtual>>,
    ),
    (map, inf, battle, mission): (
        Option<Res<VoxelMap>>,
        Option<ResMut<Infantry>>,
        Option<ResMut<Battle>>,
        Option<Res<Mission>>,
    ),
    (mut fleet, mut ghosts, mut heard, mut floats, mut mines): (
        ResMut<Fleet>,
        ResMut<Ghosts>,
        ResMut<Heard>,
        ResMut<Floats>,
        Option<ResMut<Mines>>,
    ),
    (mut view, mut controls, mut script, mut debug, mut mouse, mut cones): (
        ResMut<CommandView>,
        ResMut<PlayerControls>,
        ResMut<ScriptCursor>,
        ResMut<AiDebug>,
        ResMut<VetrinaMouse>,
        ResMut<ShowCones>,
    ),
    mut tanks: Query<(&mut Tank, &mut crate::systems::TankPrev)>,
    mut rigs: Query<&mut RtsCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut st: Local<VetrinaRun>,
    (mut menu, mut screen, mut fig): (ResMut<crate::presentation::ordermenu::OrderMenu>, ResMut<crate::presentation::interface::Screen>, ResMut<crate::presentation::aids::BigFigures>),
) {
    if !on() || st.step == 9 {
        return;
    }
    let RunMode::Ai { dir, .. } = &*mode else {
        return;
    };
    let (Some(map), Some(mut inf), Some(mut b), Some(mission)) = (map, inf, battle, mission) else {
        return;
    };
    let Ok((mut tank, mut prev)) = tanks.single_mut() else {
        return;
    };
    let now = real.elapsed_secs();
    // no development sign: F3 off (the dev text goes in `vetrina_hide`); the raiders' cones on
    debug.0 = false;
    cones.0 = true;
    let gy = |p: Vec2| ground_y(&map, p);
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(dir.join(name)));
        println!("rustline vetrina: {}", dir.join(name).display());
    };
    if st.step == 0 {
        if now < cfg.ai_run.start_s {
            return;
        }
        let found = open_spot(&map, &inf, &cfg.pathing);
        let Some((at, fwd)) = found else {
            eprintln!("rustline vetrina: nessun posto piano e libero");
            exit.write(AppExit::from_code(1));
            st.step = 9;
            return;
        };
        let side = Vec2::new(-fwd.y, fwd.x);
        (st.at, st.fwd, st.side) = (at, fwd, side);
        // the tank on the left of our squads, its nose to the bands
        tank.pos = at - side * 15.0 - fwd * 2.0;
        tank.heading = fwd.x.atan2(fwd.y);
        tank.speed = 0.0;
        (tank.y, tank.vy) = (gy(tank.pos), gy(tank.pos));
        prev.0 = tank.clone();
        // the other raiders out of it; ours (the run has one squad) on the spot, holding their fire, watching the bands
        for q in inf.squads.iter_mut() {
            if q.side == Side::Raider {
                q.soldiers.iter_mut().for_each(|m| m.hp = 0.0);
            }
        }
        let face = fwd.x.atan2(fwd.y);
        let ours: Vec<usize> = inf
            .squads
            .iter()
            .enumerate()
            .filter(|(_, q)| q.side == Side::Player && !q.ward)
            .map(|(k, _)| k)
            .take(2)
            .collect();
        for (n, &s) in ours.iter().enumerate() {
            let c = at + side * (n as f32 * 10.0 - 5.0);
            let q = &mut inf.squads[s];
            q.posture = Posture::Hold;
            q.sector = Some(Sector {
                at: c,
                face,
                arc: 2.2,
                depth: 12.0,
            });
            let k = q.soldiers.len();
            for (i, m) in q.soldiers.iter_mut().enumerate() {
                let p = c + side * (i as f32 * 1.4 - k as f32 * 0.7);
                (m.pos, m.prev, m.y, m.dest, m.heading) = (p, p, gy(p), None, face);
                m.path.clear();
            }
        }
        // four bands of two, 16 m on, side by side, one for each state's symbol (the first with a radio, the second
        // with a runner); one man far off, the lost one
        let mut bands = Vec::new();
        for k in 0..4 {
            let c = at + fwd * 16.0 + side * (k as f32 * 4.0 - 13.5);
            let Ok(s) = inf.spawn_band(
                &map,
                &cfg.infantry,
                &cfg.role,
                &cfg.pathing,
                c,
                &cfg.enemy.role,
                2,
                cfg.enemy.hp,
                Side::Raider,
            ) else {
                continue;
            };
            b.add_band(&cfg.ai, s, 2, 3, vec![c]);
            let bi = b.bands.len() - 1;
            b.bands[bi].radio = None;
            for (i, m) in inf.squads[s].soldiers.iter_mut().enumerate() {
                let p = c + side * (i as f32 * 1.6 - 0.8);
                (m.pos, m.prev, m.y, m.heading) = (p, p, gy(p), face + std::f32::consts::PI);
                m.path.clear();
            }
            bands.push(bi);
        }
        let lost = at + fwd * 160.0;
        if let Ok(s) = inf.spawn_band(
            &map,
            &cfg.infantry,
            &cfg.role,
            &cfg.pathing,
            lost,
            &cfg.enemy.role,
            1,
            cfg.enemy.hp,
            Side::Raider,
        ) {
            b.add_band(&cfg.ai, s, 1, 1, vec![lost]);
            bands.push(b.bands.len() - 1);
        }
        // a band of three that has surrendered, in the open between the four and our squad (the white flag and the
        // taking's bar)
        let yc = at + fwd * 9.0 - side * 9.0;
        if let Ok(s) = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, yc, &cfg.enemy.role, 3, cfg.enemy.hp, Side::Raider) {
            b.add_band(&cfg.ai, s, 3, 3, vec![yc]);
            let bi = b.bands.len() - 1;
            b.bands[bi].radio = None;
            for (i, m) in inf.squads[s].soldiers.iter_mut().enumerate() {
                let p = yc + side * (i as f32 * 1.6 - 1.6);
                (m.pos, m.prev, m.y, m.heading, m.yielded) = (p, p, gy(p), face + std::f32::consts::PI, true);
                m.path.clear();
            }
            st.yielded = Some(bi);
        } else {
            eprintln!("rustline vetrina: nessun posto per la banda arresa");
        }
        st.bands = bands;
        b.raiders_still = true;
        // a vehicle of the Horde 28 m on, for the sight
        fleet.ask(Spawn {
            kind: "r_tank".into(),
            at: at + fwd * 28.0 + side * 1.0,
            spread: 0.0,
            tier: 1,
            band: None,
            wps: Vec::new(),
            alert: None,
            hp_k: 1.0,
            title: None,
        });
        println!(
            "rustline vetrina: la scena a {:.0} m dal carro, {} bande",
            at.distance(tank.pos),
            st.bands.len()
        );
        (st.t, st.step) = (now, 1);
        return;
    }
    let (at, fwd, side) = (st.at, st.fwd, st.side);
    let t = b.t;
    // the bands in their states, each frame (nothing moves them: the raiders are held still)
    let states = [
        BandState::Suspicious,
        BandState::Searching,
        BandState::Engaged,
        BandState::Retreating,
    ];
    let ours0 = inf
        .squads
        .iter()
        .position(|q| q.side == Side::Player && !q.ward)
        .unwrap_or(0);
    let watch = at + fwd * 2.0;
    for (k, &bi) in st.bands.iter().take(4).enumerate() {
        let band = &mut b.bands[bi];
        band.state = states[k];
        let seen = band.state == BandState::Engaged;
        band.contact = Some(Contact {
            at: watch,
            err_m: if seen { 0.0 } else { 6.0 },
            t,
            seen,
            why: Why::Seen,
        });
    }
    // the engaged band's first man notices our first squad, his counter at 60
    if let Some(&bi) = st.bands.get(2) {
        let band = &mut b.bands[bi];
        band.notice.clear();
        band.notice.push(Notice {
            target: TargetId::Squad(ours0),
            m: 60.0,
            rate: 0.0,
            rate_t: t,
            from: Some(0),
            at: watch,
        });
    }
    // the radio band sending (half through), the runner's band's last man running to it
    if let (Some(&radio), Some(&run)) = (st.bands.first(), st.bands.get(1)) {
        b.bands[radio].radio = Some(1);
        let c = Contact {
            at: watch,
            err_m: 0.0,
            t,
            seen: true,
            why: Why::Seen,
        };
        b.reports.retain(|r| r.band != radio);
        b.reports.push(Report {
            band: radio,
            from: radio,
            contact: c,
            due_t: t + cfg.ai.perception.report_s * 0.5,
            via: Via::Radio,
            hull: false,
            err_m: cfg.ai.perception.report_err_m,
        });
        b.bands[run].runner = Some(Errand {
            man: 1,
            to: radio,
            contact: c,
            pinned_s: 0.0,
            hull: false,
        });
    }
    // a mine seen, before our squads
    if let Some(m) = mines.as_mut() {
        let p = at + side * 5.0 - fwd * 6.0;
        m.mines.retain(|x| x.at.distance(p) > 0.1);
        m.mines
            .push(crate::systems::minefield::Mine::seen_at(p, true));
    }
    // the Horde's vehicle hurt, for its bar
    if let Some(v) = fleet.vehs.first_mut() {
        v.hit.hp = v.hit.max_hp * 0.6;
    }
    // the lost raider's ghost where he was last seen, a shot heard from the dark
    if let Some(&lost) = st.bands.get(4) {
        let s = b.bands[lost].squad;
        let g = at + fwd * 12.0 - side * 24.0;
        ghosts.list.retain(|x| x.squad != s);
        ghosts.list.push(Ghost {
            squad: s,
            man: 0,
            at: g,
            y: gy(g),
            t,
        });
        heard.list.retain(|x| x.by.0 != s);
        heard.list.push(HeardShot {
            at: at + fwd * 3.0 - side * 22.0,
            err_m: 6.0,
            t,
            by: (s, 0),
        });
    }
    // the band that gave up, half taken; the tank hurt, for its bar
    if let Some(bi) = st.yielded {
        let take = cfg.ai.command.surrender_take_s;
        let band = &mut b.bands[bi];
        band.state = BandState::Retreating;
        let mut y = Yielded::new(t, 0.0);
        y.held_s = take * 0.5;
        band.yielded = Some(y);
    }
    b.tank_hp = b.tank_max * 0.7;
    // a man shaken and hurt, another hurt, a raider hurt
    if let Some(m) = inf.squads[ours0].soldiers.last_mut() {
        m.morale = cfg.ai.morale.shaken * 0.5;
        m.hp = m.max_hp * 0.55;
    }
    // tended: his health rising all the time (in_cura shows while it rises, unit_marks.rs `Healing`)
    if let Some(m) = inf.squads[ours0].soldiers.get_mut(1) {
        m.hp = m.max_hp * (0.6 + 0.1 * now.fract());
    }
    if let Some(&bi) = st.bands.get(3)
        && let Some(m) = inf
            .squads
            .get_mut(b.bands[bi].squad)
            .and_then(|q| q.soldiers.get_mut(0))
    {
        m.hp = m.max_hp * 0.5;
    }
    match st.step {
        1 => {
            // at the wheel: the sight on the vehicle, the coax on a raider of the engaged band
            let veh = fleet
                .vehs
                .first()
                .map(|v| Vec3::new(v.d.pos.x, v.y + 1.0, v.d.pos.y));
            let aim = at + fwd * 28.0 + side * 1.0;
            script.0 = Some(veh.unwrap_or(Vec3::new(aim.x, gy(aim) + 1.0, aim.y)));
            controls.mouse = script.0;
            mouse.0 = script.0;
            if let Some(&bi) = st.bands.get(2)
                && let Some(m) = inf
                    .squads
                    .get(b.bands[bi].squad)
                    .and_then(|q| q.soldiers.first())
            {
                b.coax_auto = Some(Vec3::new(m.pos.x, m.y + 1.0, m.pos.y));
            }
            for mut rig in &mut rigs {
                let f = at + fwd * 6.0 - side * 6.0;
                (rig.focus, rig.dist) = (f, 46.0);
                rig.focus_y = gy(f);
                rig.yaw = (-fwd).x.atan2((-fwd).y);
                rig.yaw_target = rig.yaw;
            }
            if now - st.t > 3.0 {
                println!(
                    "rustline vetrina: alla guida, mezzi dell'Orda {}",
                    fleet.vehs.len()
                );
                shot(&mut commands, "vetrina-2.png");
                (st.t, st.step) = (now, 2);
            }
        }
        2 => {
            // the tactical pause, with the first squad picked and an order being given
            script.0 = None;
            b.coax_auto = None;
            vt.pause();
            inf.pick(Some(ours0), false);
            let face = fwd.x.atan2(fwd.y);
            let go = at + fwd * 7.0 - side * 3.0;
            let q = &mut inf.squads[ours0];
            q.mark = Some(OrderMark::Sector {
                at: go,
                face,
                arc: 1.6,
                depth: 18.0,
            });
            q.stops.clear();
            q.stops.push_back(Stop {
                kind: OrderKind::Cover,
                at: go + side * 6.0,
                quiet: false,
            });
            q.stops.push_back(Stop {
                kind: OrderKind::Move,
                at: go + side * 6.0 - fwd * 5.0,
                quiet: false,
            });
            for (i, m) in q.soldiers.iter_mut().enumerate() {
                let d = go + side * (i as f32 * 1.4 - 2.0);
                m.dest = Some(d);
                m.path = VecDeque::from(vec![m.pos.lerp(d, 0.5) + side * 0.8, d]);
            }
            // the arrow being dragged, the click's pulse, the order under the cursor
            let cur = at + fwd * 9.0 + side * 9.0;
            view.arrow = Some((at + side * 14.0 - fwd * 3.0, at + side * 15.0 + fwd * 1.0));
            view.marker = Some((Vec3::new(go.x, gy(go), go.y), OrderKind::Cover, 0.3));
            view.aim = ground_order("move_cover", cur, None);
            controls.mouse = Some(Vec3::new(cur.x, gy(cur), cur.y));
            mouse.0 = controls.mouse;
            if floats.0.is_empty() {
                let p = inf.squads[ours0].soldiers.first().map_or(at, |m| m.pos);
                floats.add(
                    Vec3::new(p.x, gy(p) + 2.4, p.y),
                    "+12 rottami",
                    Color::srgb(1.0, 0.85, 0.3),
                );
            }
            for mut rig in &mut rigs {
                let f = at + fwd * 4.0 - side * 3.0;
                (rig.focus, rig.dist) = (f, 44.0);
                rig.focus_y = gy(f);
                rig.yaw = (-fwd).x.atan2((-fwd).y);
                rig.yaw_target = rig.yaw;
            }
            if now - st.t > 1.0 {
                shot(&mut commands, "vetrina-1.png");
                (st.t, st.step) = (now, 3);
            }
        }
        // the third frame (interface v01, design/interfaccia-v01.md): the order menu open on our squad, its second row
        // chosen, as in the director's drawing
        3 if now - st.t > 1.0 => {
            if menu.open.is_none() {
                menu.want = Some(ours0);
            } else if let Some(m) = menu.open.as_mut() {
                m.sel = Some(1);
            }
            if menu.open.is_some() && now - st.t > 1.6 {
                shot(&mut commands, "vetrina-3.png");
                (st.t, st.step) = (now, 4);
            }
        }
        // the fourth: the menu shut, the pointer over our squad's second card, its detail card open (answer R20)
        4 => {
            menu.open = None;
            menu.want = None;
            let cv = &crate::presentation::v01::layout().slots.cards;
            let k = inf.number(ours0);
            if let Some((_, cx)) = cv.slot(k - 1, 1) {
                mouse.1 = Some(Vec2::new(cx + cv.card_w / 2.0, cv.y + cv.h / 2.0));
            }
            if now - st.t > 1.0 {
                shot(&mut commands, "vetrina-4.png");
                (st.t, st.step) = (now, 5);
            }
        }
        // the fifth: the pointer back on the map, a right click there would send the squad into a building: the
        // director's Load cursor
        5 => {
            mouse.1 = None;
            let cur = at + fwd * 9.0 + side * 9.0;
            controls.mouse = Some(Vec3::new(cur.x, gy(cur), cur.y));
            mouse.0 = controls.mouse;
            view.aim = Some(crate::systems::orders::Command::Garrison(0, None));
            if now - st.t > 1.0 {
                shot(&mut commands, "vetrina-5.png");
                (st.t, st.step) = (now, 6);
            }
        }
        // the sixth: the big map in the director's frame (MAP_EXPANDED), the game paused
        6 => {
            view.aim = None;
            *screen = crate::presentation::interface::Screen::SectorMap;
            if now - st.t > 1.0 {
                shot(&mut commands, "vetrina-6.png");
                (st.t, st.step) = (now, 7);
            }
        }
        // the marks on each unit (the director, 2026-12-20: icons over the head, the health bar under the feet, ours
        // and the tank's too), the tactical pause: near with «unità grandi», far, near without, near on the tank
        7 if now - st.t > 1.0 => {
            *screen = crate::presentation::interface::Screen::Play;
            (st.t, st.step) = (now, 10);
        }
        10..=13 => {
            let (name, dist, big) = match st.step {
                10 => ("segni-vicino-grandi.png", cfg.camera.dist_min_m, true),
                11 => ("segni-lontano-grandi.png", cfg.camera.dist_max_m, true),
                12 => ("segni-vicino-normali.png", cfg.camera.dist_min_m, false),
                _ => ("segni-carro-vicino.png", cfg.camera.dist_min_m, true),
            };
            let f = if st.step == 13 { tank.pos + side * 4.0 } else { at + fwd * 3.0 - side * 5.0 };
            fig.0 = Some(big);
            view.arrow = None;
            view.marker = None;
            for mut rig in &mut rigs {
                (rig.focus, rig.dist) = (f, dist);
                rig.focus_y = gy(f);
                rig.yaw = (-fwd).x.atan2((-fwd).y);
                rig.yaw_target = rig.yaw;
            }
            if now - st.t > 1.5 {
                shot(&mut commands, name);
                (st.t, st.step) = (now, st.step + 1);
            }
        }
        14 if now - st.t > 1.0 => {
            println!(
                "rustline vetrina: fatta, l'uscita a {:.0} m dalla scena",
                mission.exit.distance(at)
            );
            exit.write(AppExit::Success);
            st.step = 9;
        }
        _ => {}
    }
}
