//! The Rats' modules' proof (`RUSTLINE_RATTI=<prefix>`, with `--campaign` on a stage with raiders,
//! design/ratti-nuove-unita.md §3).
//!
//! The pulse shield (`RUSTLINE_RATTI_PROVA` unset or `scudo`): the shield mounted alone, our first squad set round the
//! tank, the two nearest bands of raiders set 30 m off in the open and told where the tank is (whole bands, no dogs nor bombers, our squad holding its fire); six seconds of the fight
//! as it is, then the shield's key pressed as a player presses it (the key into Bevy's input, read by
//! `heavy_view::active_input`); while the dome stands, `<prefix>-scudo.png` at 3 s and, the pixel filter switched on with
//! F12, `<prefix>-scudo-filtro.png` at 6 s; `<prefix>-scudo-lampo.png` the frame a round first stops on it after its
//! first second. The verdict in the log: the dome stood about `shield_s`, rounds stopped on
//! it, none of ours under it hurt by a raider outside it; the frame times before and while it stands (mean, 99th
//! percentile, worst). The exit code 1 if not. The tank is kept whole.
//!
//! The automatic turret (`RUSTLINE_RATTI_PROVA=torretta`): the same scene with the turret mounted alone; its key pressed,
//! then the real cursor ([`ScriptCursor`], read by the controls as the mouse) put on open ground beside the tank and
//! the left button clicked there, as a player sets it down. `<prefix>-torretta.png` 0.8 s after it stands,
//! `<prefix>-torretta-filtro.png` with the pixel filter at 1.6 s, `<prefix>-torretta-relitto.png` if it is destroyed.
//! The verdict: it stood near the point clicked, fired, the raiders hit it, and it went (destroyed, or its time up).
//!
//! The scout drone (`RUSTLINE_RATTI_PROVA=drone`, with the fog on): the same scene with the drone mounted alone; its key
//! pressed; in the tactical pause a squad picked, then the real cursor put on the drone in the air and the left button
//! clicked (it must pick the drone alone), the right button on a point 55 m ahead past the bands, Shift and the right
//! button 25 m aside (its path); the pause let go. `<prefix>-drone-scelto.png` when it is picked, `<prefix>-drone.png` 3 s on, `<prefix>-drone-filtro.png` with the
//! pixel filter at 6 s, `<prefix>-drone-relitto.png` a second after it blows up. The verdict: picked alone, its path of
//! two stops flown in order, the fog under its first stop shown, blown up after `drone_s`, its wreck on the ground. Its
//! flight runs four times as fast (the fight's seconds, not the screen's), so it ends inside the campaign's automatic
//! run.

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    config::GameConfig,
    presentation::{command_run::P10Look, reticle::ScriptCursor},
    systems::{
        active::Actives,
        auto_turret::Turrets,
        drone::Drones,
        fog::Fog,
        ai::{Contact, Why},
        combat::Battle,
        command::BandRole,
        infantry::{Infantry, Posture, Side, ground_y},
        loadout::{Catalog, Loadout},
        tank::Tank,
    },
    world::VoxelMap,
};

/// Whether the proof is the turret's (`RUSTLINE_RATTI_PROVA=torretta`) rather than the shield's.
pub fn turret_proof() -> bool {
    std::env::var("RUSTLINE_RATTI_PROVA").is_ok_and(|s| s == "torretta")
}

/// Whether the proof is the drone's (`RUSTLINE_RATTI_PROVA=drone`).
pub fn drone_proof() -> bool {
    std::env::var("RUSTLINE_RATTI_PROVA").is_ok_and(|s| s == "drone")
}

/// The module the proof mounts.
fn module() -> &'static str {
    if turret_proof() {
        "auto_turret"
    } else if drone_proof() {
        "scout_drone"
    } else {
        "pulse_shield"
    }
}

/// The proof's prefix (`RUSTLINE_RATTI`), if it runs.
pub fn prefix() -> Option<String> {
    std::env::var("RUSTLINE_RATTI").ok().filter(|s| !s.is_empty())
}

/// A key the proof presses as a player would, put into Bevy's input after the window's own reading ([`press_key`]),
/// and let go the frame after.
#[derive(Resource, Default)]
pub struct RatsKey {
    /// The key to press next.
    pub press: Option<KeyCode>,
    held: Option<KeyCode>,
    /// The mouse button to click next (pressed one frame, let go the next).
    pub click: Option<MouseButton>,
    clicked: Option<MouseButton>,
}

/// The proof's key into the input, in PreUpdate after Bevy reads the keyboard.
pub fn press_key(mut k: ResMut<RatsKey>, mut keys: ResMut<ButtonInput<KeyCode>>, mut buttons: ResMut<ButtonInput<MouseButton>>) {
    if let Some(b) = k.clicked.take() {
        buttons.release(b);
    }
    if let Some(b) = k.click.take() {
        buttons.press(b);
        k.clicked = Some(b);
    }
    if let Some(h) = k.held.take() {
        keys.release(h);
    }
    if let Some(p) = k.press.take() {
        keys.press(p);
        k.held = Some(p);
    }
}

/// Frame times, milliseconds.
#[derive(Default)]
struct Times(Vec<f32>);

impl Times {
    /// Mean, 99th percentile and worst.
    fn sum(&self) -> (f32, f32, f32) {
        if self.0.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let mut v = self.0.clone();
        v.sort_by(f32::total_cmp);
        let p99 = v[((v.len() as f32 * 0.99) as usize).min(v.len() - 1)];
        (v.iter().sum::<f32>() / v.len() as f32, p99, *v.last().unwrap_or(&0.0))
    }
}

/// Where the proof is.
#[derive(Default)]
pub struct RatsRun {
    step: u8,
    /// Real seconds when the step began.
    t: f32,
    /// Frame times before and while the dome stands.
    before: Times,
    /// See `before`.
    during: Times,
    /// Rounds stopped on the dome when it was raised.
    hits0: u32,
    /// Real seconds the dome stood.
    stood: f32,
    /// Hit points our men under the dome lost to a raider outside it (on the steps no raider was under it).
    lost: f32,
    /// Our men's hit points last frame.
    hp: Vec<f32>,
    /// The photos taken, the filter switched on.
    shots: u8,
    /// The shield's photo of a round stopping on the dome, taken.
    flash_shot: bool,
    /// The rounds stopped on the dome by the last frame.
    seen_hits: u32,
    /// The turret's proof: the point clicked, where it stood, its hit points lost, whether it was destroyed, the
    /// fight seconds it stood.
    clicked_at: Vec2,
    stood_at: Option<Vec2>,
    turret_lost: f32,
    destroyed: bool,
    turret_s: f32,
    /// The drone's proof: picked alone by the click, its path as laid, its stops reached, the fog at its first stop
    /// before and after, the fight seconds it took off and blew up.
    drone_picked: bool,
    drone_path: bool,
    stops: [Vec2; 2],
    reached: [bool; 2],
    fog_before: bool,
    fog_after: bool,
    up_t: f32,
    blown_t: Option<f32>,
    wreck: bool,
}

/// The proof, in Last (see the module).
#[allow(clippy::too_many_arguments)]
pub fn drive_rats_run(
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    (inf, battle, map): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<Res<VoxelMap>>),
    (cat, lo): (Option<Res<Catalog>>, Option<ResMut<Loadout>>),
    (actives, turrets, mut cursor): (Res<Actives>, Option<Res<Turrets>>, Option<ResMut<ScriptCursor>>),
    (mut vt, drones, fog): (ResMut<Time<Virtual>>, Option<Res<Drones>>, Option<Res<Fog>>),
    (tanks, cams): (Query<&Tank>, Query<&GlobalTransform, With<super::camera::RtsCamera>>),
    mut key: ResMut<RatsKey>,
    mut held: ResMut<P10Look>,
    mut debug: ResMut<crate::presentation::ai_view::AiDebug>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut run: Local<RatsRun>,
) {
    let Some(prefix) = prefix() else { return };
    if run.step == 9 {
        return;
    }
    let (Some(mut inf), Some(mut b), Some(map), Some(cat), Some(mut lo), Ok(tk)) = (inf, battle, map, cat, lo, tanks.single()) else { return };
    let now = real.elapsed_secs();
    let ms = real.delta_secs() * 1000.0;
    b.tank_hp = b.tank_max;
    // no F3 lines over the photos
    debug.0 = false;
    let ours = inf.squads.iter().position(|q| q.side == Side::Player && !q.ward && q.soldiers.iter().any(|m| m.alive()));
    match run.step {
        0 => {
            run.t = now;
            run.step = 1;
        }
        // the scene: the shield alone, our squad round the tank, two bands 35 m off told where it is
        1 if now - run.t > 2.0 && actives.ready_rules => {
            let module = module();
            lo.systems = vec![module.into()];
            if !lo.owned.iter().any(|o| o == module) {
                lo.owned.push(module.into());
            }
            let Some(s) = ours else {
                println!("rustline ratti: nessuna squadra nostra sulla tappa");
                exit.write(AppExit::from_code(1));
                run.step = 9;
                return;
            };
            let side = Vec2::new(tk.heading.cos(), -tk.heading.sin());
            let ahead = Vec2::new(tk.heading.sin(), tk.heading.cos());
            for (i, m) in inf.squads[s].soldiers.iter_mut().enumerate() {
                let p = tk.pos + side * (4.0 + i as f32 * 1.5) - ahead * 3.0;
                (m.pos, m.prev, m.dest, m.y) = (p, p, None, ground_y(&map, p));
                m.path.clear();
            }
            // our squad holds its fire, so the fight lasts
            inf.squads[s].posture = Posture::Hold;
            // the bands whole enough to fight: not a wave's, not falling back, three men alive or more, no dogs nor
            // bombers (who walk in), the nearest first
            let never = BandRole::Pack.specialists();
            let mut bands: Vec<(usize, f32)> = (0..b.bands.len())
                .filter(|&bi| {
                    let band = &b.bands[bi];
                    let men: Vec<_> = inf.squads.get(band.squad).map(|q| q.soldiers.iter().filter(|m| m.alive()).collect()).unwrap_or_default();
                    !band.wave && !band.routed && men.len() >= 3 && !men.iter().any(|m| cfg.role.get(m.role).is_some_and(|d| never.contains(&d.id.as_str())))
                })
                .filter_map(|bi| Some((bi, b.rep(&inf, bi)?.distance(tk.pos))))
                .collect();
            bands.sort_by(|x, y| x.1.total_cmp(&y.1));
            // the turret's proof: four bands, so some of them fight it before it has them down
            // (`RUSTLINE_RATTI_BANDE` sets another count, to measure one band against it)
            let n = std::env::var("RUSTLINE_RATTI_BANDE").ok().and_then(|s| s.parse().ok()).unwrap_or(if turret_proof() { 4 } else { 2 });
            bands.truncate(n);
            for (k, &(bi, _)) in bands.iter().enumerate() {
                let sq = b.bands[bi].squad;
                for (i, m) in inf.squads[sq].soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
                    m.morale = 100.0;
                    let a = (k as f32 - (n as f32 - 1.0) / 2.0) * 0.9 + (i as f32 - 2.0) * 0.08;
                    let p = tk.pos + Vec2::new(ahead.x * a.cos() - ahead.y * a.sin(), ahead.x * a.sin() + ahead.y * a.cos()) * 30.0;
                    (m.pos, m.prev, m.dest, m.y) = (p, p, None, ground_y(&map, p));
                    m.path.clear();
                }
                let t = b.t;
                b.sense(&cfg.ai, bi, Contact { at: tk.pos, err_m: 0.0, t, seen: true, why: Why::Seen });
            }
            held.0 = Some((tk.pos + ahead * 12.0, 52.0));
            // the turret's spot: open ground on the tank's other side from our squad, ahead
            if turret_proof() {
                run.clicked_at = tk.pos - side * 3.0 + ahead * 10.0;
                if let Some(c) = cursor.as_deref_mut() {
                    c.0 = Some(Vec3::new(run.clicked_at.x, ground_y(&map, run.clicked_at), run.clicked_at.y));
                }
            }
            println!("rustline ratti: {} montato, squadra {s} attorno al carro, bande {:?} a 30 m", lo.systems[0], bands.iter().map(|x| x.0).collect::<Vec<_>>());
            (run.step, run.t) = (2, now);
        }
        // the fight as it is, six seconds
        2 => {
            run.before.0.push(ms);
            if now - run.t > 6.0 {
                let module = module();
                let Some(k) = lo.sys_key(&cat, module) else {
                    println!("rustline ratti: {module} non ha un tasto");
                    exit.write(AppExit::from_code(1));
                    run.step = 9;
                    return;
                };
                key.press = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4].get(k as usize - 1).copied();
                run.hits0 = b.dome_hits;
                println!("rustline ratti: tasto {k} premuto dopo {:.1} s di scontro, {} colpi sparati finora", now - run.t, b.shots);
                run.up_t = b.t;
                (run.step, run.t) = (if turret_proof() { 5 } else if drone_proof() { 10 } else { 3 }, now);
            }
        }
        // the dome up: the photos, the hurt to ours under it from outside, the times
        3 => {
            let Some(d) = b.dome else {
                if run.stood > 0.0 {
                    run.step = 4;
                } else if now - run.t > 1.5 {
                    println!("rustline ratti: la cupola non si è alzata");
                    exit.write(AppExit::from_code(1));
                    run.step = 9;
                }
                return;
            };
            run.during.0.push(ms);
            run.stood += real.delta_secs();
            let raider_in = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| &q.soldiers).any(|m| m.alive() && d.inside(Vec3::new(m.pos.x, m.y + 1.0, m.pos.y)));
            if let Some(s) = ours {
                let hp: Vec<f32> = inf.squads[s].soldiers.iter().map(|m| m.hp).collect();
                if !raider_in && hp.len() == run.hp.len() {
                    for (i, m) in inf.squads[s].soldiers.iter().enumerate() {
                        if d.inside(Vec3::new(m.pos.x, m.y + 1.0, m.pos.y)) {
                            run.lost += (run.hp[i] - m.hp).max(0.0);
                        }
                    }
                }
                run.hp = hp;
            }
            let up = now - run.t;
            // the first round stopped on the dome after a second up: its flash, the frame it stops
            if !run.flash_shot && up > 1.0 && b.dome_hits > run.seen_hits.max(run.hits0) {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-scudo-lampo.png")));
                run.flash_shot = true;
            }
            run.seen_hits = b.dome_hits;
            if run.shots == 0 && up > 3.0 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-scudo.png")));
                key.press = Some(KeyCode::F12);
                run.shots = 1;
            } else if run.shots == 1 && up > 6.0 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-scudo-filtro.png")));
                run.shots = 2;
            }
        }
        4 => {
            let stops = b.dome_hits - run.hits0;
            let want = actives.rules.shield_s;
            let ok = (run.stood - want).abs() < 1.0 && stops > 0 && run.lost == 0.0;
            let (b0, b1) = (run.before.sum(), run.during.sum());
            println!(
                "rustline ratti: verdetto scudo {ok} (in piedi {:.1} s su {want:.0}, colpi fermati {stops}, ferite ai nostri da fuori {:.0}); tempi prima media {:.1} ms p99 {:.1} peggiore {:.1}, con lo scudo media {:.1} ms p99 {:.1} peggiore {:.1}",
                run.stood, run.lost, b0.0, b0.1, b0.2, b1.0, b1.1, b1.2
            );
            exit.write(if ok { AppExit::Success } else { AppExit::from_code(1) });
            run.step = 9;
        }
        // the turret's key pressed: the click on the cursor's point half a second on
        5 if now - run.t > 0.5 => {
            key.click = Some(MouseButton::Left);
            println!("rustline ratti: clic sul terreno a {:.0} {:.0}", run.clicked_at.x, run.clicked_at.y);
            (run.step, run.t) = (6, now);
        }
        // the turret on the field: the photos, its hurt, till it is gone
        6 => {
            let Some(tr) = turrets.as_deref() else { return };
            let Some(r) = tr.rules.clone() else { return };
            let t = tr.list.first();
            match (t, run.stood_at) {
                (None, None) => {
                    if now - run.t > 2.0 {
                        println!("rustline ratti: la torretta non è stata posata");
                        exit.write(AppExit::from_code(1));
                        run.step = 9;
                    }
                    return;
                }
                (Some(t), None) => {
                    run.stood_at = Some(t.at);
                    run.t = now;
                    // the camera nearer, over the turret and the bands
                    held.0 = Some((t.at.lerp(tk.pos, 0.2), 30.0));
                    println!("rustline ratti: torretta posata a {:.1} m dal clic", t.at.distance(run.clicked_at));
                }
                (Some(t), Some(_)) => {
                    run.turret_lost = r.hp - t.hp.max(0.0);
                    if t.alive() {
                        run.turret_s = tr.t - (t.until - r.life_s);
                    } else if !run.destroyed {
                        run.destroyed = true;
                        run.t = now;
                        run.shots = 2;
                    }
                }
                (None, Some(_)) => {
                    run.step = 7;
                    return;
                }
            }
            let up = now - run.t;
            if std::env::var("RUSTLINE_RATTI_DEBUG").is_ok() && (up * 2.0) as u32 != ((up - real.delta_secs()) * 2.0) as u32 {
                let marked = b.carriers.iter().filter(|h| h.id >= crate::systems::auto_turret::TURRET_BASE).count();
                println!("rustline ratti debug: {up:.1} s segnata {marked} su {}, colpi presi {}, sparati {}, vita {:.0}", b.carriers.len(), tr.took, tr.fired, r.hp - run.turret_lost);
            }
            if run.shots == 0 && up > 0.8 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-torretta.png")));
                key.press = Some(KeyCode::F12);
                run.shots = 1;
            } else if run.shots == 1 && up > 1.6 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-torretta-filtro.png")));
                run.shots = 2;
            } else if run.destroyed && run.shots == 2 && up > 1.0 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-torretta-relitto.png")));
                run.shots = 3;
            }
            if up > r.life_s + r.wreck_s + 5.0 {
                println!("rustline ratti: la torretta non se ne va");
                exit.write(AppExit::from_code(1));
                run.step = 9;
            }
        }
        7 => {
            let (Some(tr), Some(at)) = (turrets.as_deref(), run.stood_at) else { return };
            let life = tr.rules.as_ref().map_or(0.0, |r| r.life_s);
            let near = at.distance(run.clicked_at) < 3.5;
            let ok = near && tr.fired > 0 && run.turret_lost > 0.0 && (run.destroyed || (run.turret_s - life).abs() < 1.0);
            println!(
                "rustline ratti: verdetto torretta {ok} (vicina al clic {near}, colpi sparati {}, ferite subite {:.0}, distrutta {}, in piedi {:.1} s su {life:.0})",
                tr.fired, run.turret_lost, run.destroyed, run.turret_s
            );
            exit.write(if ok { AppExit::Success } else { AppExit::from_code(1) });
            run.step = 9;
        }
        // the drone up: the pause, a squad picked, the cursor on the drone
        10 => {
            let Some(d) = drones.as_deref().and_then(|d| d.drone.as_ref()) else {
                if now - run.t > 1.5 {
                    println!("rustline ratti: il drone non si è alzato");
                    exit.write(AppExit::from_code(1));
                    run.step = 9;
                }
                return;
            };
            if now - run.t < 1.0 {
                return;
            }
            vt.pause();
            inf.pick(ours, false);
            if let Some(c) = cursor.as_deref_mut() {
                c.0 = Some(Vec3::new(d.at.x, d.y, d.at.y));
            }
            held.0 = Some((d.at, 40.0));
            println!("rustline ratti: drone in volo a {:.1} m, pausa, squadra {:?} scelta, cursore sul drone", d.y - ground_y(&map, d.at), inf.selected);
            (run.step, run.t) = (11, now);
        }
        11 if now - run.t > 0.4 => {
            key.click = Some(MouseButton::Left);
            (run.step, run.t) = (12, now);
        }
        // picked alone? then the first stop, past the bands
        12 if now - run.t > 0.3 => {
            let Some(d) = drones.as_deref().and_then(|d| d.drone.as_ref()) else { return };
            run.drone_picked = d.picked && inf.selected.is_none() && !inf.squads.iter().any(|q| q.picked);
            println!("rustline ratti: clic sul drone: scelto {}, squadre scelte {:?}", d.picked, inf.selected);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-drone-scelto.png")));
            let ahead = Vec2::new(tk.heading.sin(), tk.heading.cos());
            let side = Vec2::new(tk.heading.cos(), -tk.heading.sin());
            run.stops = [tk.pos + ahead * 55.0, tk.pos + ahead * 55.0 + side * 25.0];
            run.fog_before = fog.as_deref().is_some_and(|f| f.explored(run.stops[0]));
            if let Some(c) = cursor.as_deref_mut() {
                c.0 = Some(Vec3::new(run.stops[0].x, ground_y(&map, run.stops[0]), run.stops[0].y));
            }
            held.0 = Some((run.stops[0].lerp(tk.pos, 0.5), 60.0));
            (run.step, run.t) = (13, now);
        }
        13 if now - run.t > 0.4 => {
            key.click = Some(MouseButton::Right);
            (run.step, run.t) = (14, now);
        }
        14 if now - run.t > 0.3 => {
            if let Some(c) = cursor.as_deref_mut() {
                c.0 = Some(Vec3::new(run.stops[1].x, ground_y(&map, run.stops[1]), run.stops[1].y));
            }
            (run.step, run.t) = (15, now);
        }
        15 if now - run.t > 0.4 => {
            key.press = Some(KeyCode::ShiftLeft);
            key.click = Some(MouseButton::Right);
            (run.step, run.t) = (16, now);
        }
        // the path as laid; the pause let go
        16 if now - run.t > 0.3 => {
            let Some(d) = drones.as_deref().and_then(|d| d.drone.as_ref()) else { return };
            run.drone_path = d.path.len() == 2 && d.path[0].distance(run.stops[0]) < 2.0 && d.path[1].distance(run.stops[1]) < 2.0;
            println!("rustline ratti: percorso del drone {:?}", d.path.iter().map(|p| (p.x.round(), p.y.round())).collect::<Vec<_>>());
            vt.unpause();
            // its 60 fight seconds four times as fast, inside the campaign's automatic run
            vt.set_relative_speed(4.0);
            (run.step, run.t) = (17, now);
        }
        // the flight: the camera with it, its stops, the fog, the photos; till it blows up
        17 => {
            let Some(dr) = drones.as_deref() else { return };
            match dr.drone.as_ref() {
                Some(d) => {
                    // the camera on the ground point behind the drone along its line of view, so the drone is in
                    // the middle of the photo and not far above its shadow
                    let focus = match cams.single() {
                        Ok(c) if c.forward().y < -0.1 => {
                            let f = c.forward();
                            d.at + f.xz() * ((d.y - ground_y(&map, d.at)) / -f.y)
                        }
                        _ => d.at,
                    };
                    held.0 = Some((focus, 30.0));
                    // again each frame: the radio's aid sets the speed back to 1 while its key is up (aids.rs), here
                    // in Last the next frame's clock runs at 4
                    vt.set_relative_speed(4.0);
                    if std::env::var("RUSTLINE_RATTI_DEBUG").is_ok() && (now * 2.0) as u32 != ((now - real.delta_secs()) * 2.0) as u32 {
                        println!("rustline ratti debug: drone a {:.1} {:.1} alto {:.1} (terreno {:.1}), tappe {}", d.at.x, d.at.y, d.y, ground_y(&map, d.at), d.path.len());
                    }
                    if d.path.len() <= 1 && d.at.distance(run.stops[0]) < 30.0 {
                        run.reached[0] = true;
                    }
                    if run.reached[0] && d.path.is_empty() && d.at.distance(run.stops[1]) < 0.5 {
                        run.reached[1] = true;
                    }
                    run.fog_after |= fog.as_deref().is_some_and(|f| f.explored(run.stops[0]));
                }
                None => {
                    vt.set_relative_speed(1.0);
                    run.blown_t = Some(b.t);
                    run.wreck = dr.wreck.is_some();
                    if let Some(w) = dr.wreck.as_ref() {
                        held.0 = Some((w.at, 30.0));
                    }
                    (run.step, run.t) = (18, now);
                    return;
                }
            }
            let up = now - run.t;
            if run.shots == 0 && up > 3.0 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-drone.png")));
                key.press = Some(KeyCode::F12);
                run.shots = 1;
            } else if run.shots == 1 && up > 6.0 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-drone-filtro.png")));
                run.shots = 2;
            }
            if up > 90.0 {
                println!("rustline ratti: il drone non esplode");
                exit.write(AppExit::from_code(1));
                run.step = 9;
            }
        }
        18 if now - run.t > 1.0 => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-drone-relitto.png")));
            (run.step, run.t) = (19, now);
        }
        19 if now - run.t > 0.5 => {
            let life = drones.as_deref().and_then(|d| d.rules.as_ref()).map_or(0.0, |r| r.life_s);
            let flew = run.blown_t.map_or(0.0, |t| t - run.up_t);
            let fog_ok = run.fog_before || run.fog_after;
            let ok = run.drone_picked && run.drone_path && run.reached == [true, true] && fog_ok && (flew - life).abs() < 1.5 && run.wreck;
            println!(
                "rustline ratti: verdetto drone {ok} (scelto da solo {}, percorso {}, tappe {:?}, nebbia alla prima tappa prima {} dopo {}, in volo {flew:.1} s su {life:.0}, relitto {})",
                run.drone_picked, run.drone_path, run.reached, run.fog_before, run.fog_after, run.wreck
            );
            exit.write(if ok { AppExit::Success } else { AppExit::from_code(1) });
            run.step = 9;
        }
        _ => {}
    }
}
