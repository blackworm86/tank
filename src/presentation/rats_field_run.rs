//! The proof of the Rats' hulls on the field (`RUSTLINE_RATTI_MEZZO_PROVA=<prefix>`, with `--sandbox` and
//! `RUSTLINE_RATTI_MEZZO=<kind>[:alleato]`, src/horde/rats.rs): the sandbox's scene puts the hull down at the start;
//! two seconds on the enemies are let act (F5's switch); the camera held over the hull. Each second the log says
//! where it is, how far from our tank, over water or not, what it fires at and its shots; `<prefix>-mezzo-1.png` at
//! 4 s, `<prefix>-mezzo-2.png` at 10 s, `<prefix>-mezzo-3.png` at 16 s, an ally's `<prefix>-mezzo-insieme.png` the
//! first time a foe's hull is within 40 m of it (the camera holds the two); at 20 s the verdict: it moved, it fired, a foe
//! went for our tank from off the line to it (the hovertank), an ally fired only at the raiders and the Horde's hulls,
//! a hull with a robot arm put on more than one weapon (the modular tank), a hull with its pulse shield raised it when
//! hit and, a foe, our rounds stopped on it (our gun fires one at it every 2 s from 5 s on; a hull with the automatic
//! turret set one down and it fired, `<prefix>-mezzo-torretta.png` two seconds after it stood; a hull with the scout
//! drone launched it, `<prefix>-mezzo-drone.png` two seconds after it rose; `<prefix>-mezzo-scudo.png` half a
//! second after the dome rose). The tank is kept whole. The exit code 1 if not. With `RUSTLINE_RATTI_MURO=1` (a wall
//! across the way, src/horde/rats.rs `proof_wall`) a hull with the Jump Jets must have jumped, a photo every tenth of
//! a second from its crouch to its landing (`<prefix>-salto-NN.png`, a short film). The frames' times from 3 s on are
//! printed at the verdict, average and slow (`fotogrammi`), for the measure with more hulls (`RUSTLINE_RATTI_QUANTI`).

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    horde::{Fleet, fire::Foe, rats::TEAM},
    presentation::command_run::P10Look,
    systems::{combat::Battle, sandbox::Sandbox, tank::Tank},
};

/// The proof's prefix, when it runs.
pub fn prefix() -> Option<String> {
    std::env::var("RUSTLINE_RATTI_MEZZO_PROVA").ok().filter(|s| !s.is_empty())
}

/// What the proof has seen so far.
#[derive(Default)]
pub struct FieldRun {
    t0: Option<f32>,
    said: u32,
    shots: u32,
    start: Option<Vec2>,
    moved: f32,
    off_line: f32,
    wet: bool,
    foes_ok: bool,
    foes_bad: bool,
    photos: u8,
    done: bool,
    guns: Vec<String>,
    cool: f32,
    saw_men: bool,
    pair: bool,
    domed: Option<f32>,
    stops0: Option<u32>,
    fired: f32,
    shells: u32,
    turret: Option<(u32, f32)>,
    turret_cool: f32,
    turret_shots: u32,
    drone: Option<f32>,
    arm_cool: f32,
    arm_shots: u32,
    jumps: u32,
    jumping: bool,
    film: u32,
    film_t: f32,
    frames: Vec<f32>,
}

/// The proof, in Last (see the module).
#[allow(clippy::too_many_arguments)]
pub fn drive_field_run(
    real: Res<Time<Real>>,
    fleet: Res<Fleet>,
    battle: Option<ResMut<Battle>>,
    sb: Option<ResMut<Sandbox>>,
    inf: Option<Res<crate::systems::infantry::Infantry>>,
    tanks: Query<&Tank>,
    rigs: Query<&crate::presentation::camera::RtsCamera>,
    mut held: ResMut<P10Look>,
    cfg: Res<crate::config::GameConfig>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut run: Local<FieldRun>,
) {
    let Some(prefix) = prefix() else { return };
    let (Some(mut b), Some(mut sb), Ok(tk)) = (battle, sb, tanks.single()) else { return };
    if run.done {
        return;
    }
    b.tank_hp = b.tank_max;
    let now = real.elapsed_secs();
    let Some(v) = fleet.vehs.iter().find(|v| fleet.defs.get(v.kind).is_some_and(|d| d.team == TEAM && d.module.is_none())) else { return };
    let t0 = *run.t0.get_or_insert(now);
    let up = now - t0;
    let ally = fleet.ally(v);
    if up > 2.0 && !sb.active {
        sb.active = true;
        println!("rustline ratti mezzo: nemici attivi");
    }
    let start = *run.start.get_or_insert(v.d.pos);
    run.moved = run.moved.max(v.d.pos.distance(start));
    // the camera over it and, an ally, the nearest foe's hull within 40 m too: the two marks side by side
    let foe_hull = fleet.vehs.iter().filter(|o| ally && o.hit.alive() && !fleet.ally(o) && o.d.pos.distance(v.d.pos) < 40.0).min_by(|a, b| a.d.pos.distance(v.d.pos).total_cmp(&b.d.pos.distance(v.d.pos)));
    held.0 = Some(match foe_hull {
        Some(o) => (v.d.pos.lerp(o.d.pos, 0.5), (o.d.pos.distance(v.d.pos) * 1.1).max(34.0)),
        None => (v.d.pos.lerp(tk.pos, 0.25), 34.0),
    });
    // a shot: its gun's reload begun again (the cooldown up from where it was)
    if v.cool > run.cool + 0.05 {
        run.shots += 1;
    }
    run.cool = v.cool;
    // a hull with two arms (the mech): its right arm's shots; its jumps (rats::modules)
    let ac = fleet.arm_cool.get(&v.d.id).copied().unwrap_or(0.0);
    if ac > run.arm_cool + 0.05 {
        run.arm_shots += 1;
    }
    run.arm_cool = ac;
    // any of ours that jumps (with more than one, the first to)
    let jumper = fleet.vehs.iter().find(|o| fleet.kit.jump_of(o.d.id).is_some());
    let jumping = jumper.is_some();
    if let Some(j) = jumper.filter(|_| !run.jumping) {
        run.jumps += 1;
        let jj = fleet.kit.jump_of(j.d.id).unwrap();
        println!("rustline ratti mezzo: salto a {up:.1} s, da {:.0} {:.0} a {:.0} {:.0}", jj.from.x, jj.from.y, jj.to.x, jj.to.y);
    }
    run.jumping = jumping;
    // the first jump filmed: the camera on the mech, a photo every tenth of a second
    if let Some((who, j)) = jumper.and_then(|o| fleet.kit.jump_of(o.d.id).map(|j| (o, j))).filter(|_| run.jumps == 1) {
        // on the mech in the air: the focus (on the ground) moved on along the camera's look by its height over the
        // ground, so the mech itself is in the middle of the frame at the top of its arc
        let dist = 50.0;
        let pitch = crate::presentation::camera::pitch_for(&cfg.camera, dist);
        let yaw = rigs.iter().next().map_or(0.0, |r| r.yaw);
        let up_m = (who.y - j.y_from.min(j.y_to)).max(0.0);
        let look = -Vec2::new(yaw.sin(), yaw.cos());
        held.0 = Some((who.d.pos + look * up_m / pitch.tan().max(0.2), dist));
        if up - run.film_t >= 0.1 {
            run.film_t = up;
            run.film += 1;
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-salto-{:02}.png", run.film)));
        }
    }
    if up > 3.0 {
        run.frames.push(real.delta_secs() * 1000.0);
    }
    run.saw_men |= matches!(v.foe, Some(Foe::Man(..)));
    // its pulse shield (rats::modules): when its dome rose, how many rounds stopped on a dome since the start
    let stops0 = *run.stops0.get_or_insert(b.dome_hits);
    let dome = b.domes.iter().find(|d| d.0.at.xz().distance(v.d.pos) < 0.5).copied();
    if dome.is_some() && run.domed.is_none() {
        run.domed = Some(up);
        println!("rustline ratti mezzo: scudo alzato a {up:.1} s, {:.0} pv", v.hit.hp);
    }
    if run.domed.is_some_and(|t| up > t + 0.5 && up < t + 0.6) {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-mezzo-scudo.png")));
        run.domed = Some(-9.0);
    }
    // its automatic turret (rats::modules): when it stood, its shots, a photo
    if let Some(t) = fleet.vehs.iter().find(|t| t.hit.alive() && fleet.defs.get(t.kind).is_some_and(|d| d.module.as_deref() == Some(crate::horde::rats::TURRET))) {
        if run.turret.is_none() {
            run.turret = Some((t.d.id, up));
            println!("rustline ratti mezzo: torretta posata a {up:.1} s, {:.0} m da lui", t.d.pos.distance(v.d.pos));
        }
        if t.cool > run.turret_cool + 0.05 {
            run.turret_shots += 1;
        }
        run.turret_cool = t.cool;
        // the camera on it for its photo (the sandbox's panel covers the screen's right)
        if run.turret.is_some_and(|(_, at)| up > at + 1.0 && up < at + 2.2) {
            held.0 = Some((t.d.pos, 26.0));
        }
        if run.turret.is_some_and(|(_, at)| up > at + 2.0 && up < at + 2.1) {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-mezzo-torretta.png")));
        }
    }
    // its scout drone (rats::modules): when it rose, the camera on it for its photo
    if let Some(d) = fleet.kit.drone_of(v.d.id) {
        if run.drone.is_none() {
            run.drone = Some(up);
            println!("rustline ratti mezzo: drone in volo a {up:.1} s");
        }
        if run.drone.is_some_and(|at| up > at + 1.0 && up < at + 2.2) {
            // far enough back that it shows, 9 m over the point under it
            held.0 = Some((d.at, 48.0));
        }
        if run.drone.is_some_and(|at| up > at + 2.0 && up < at + 2.1) {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-mezzo-drone.png")));
            println!("rustline ratti mezzo: drone a {:.0} {:.0}, quota {:.1}", d.at.x, d.at.y, d.y);
        }
    }
    // a foe with the pulse shield: our gun's round at it every 2 s, from 5 s on (to raise its dome)
    let shielded = fleet.defs.get(v.kind).is_some_and(|d| d.systems.iter().any(|s| s == crate::horde::rats::SHIELD));
    if !ally && shielded && up > 5.0 && up < 18.0 && up - run.fired > 2.0 {
        run.fired = up;
        run.shells += 1;
        let from = crate::systems::gunnery::muzzle(&cfg.gun, tk);
        let to = Vec3::new(v.d.pos.x, v.y + 1.2, v.d.pos.y);
        // straight at its speed: over 30-40 m it drops a few centimetres
        let vel = (to - from).normalize_or_zero() * cfg.gun.shell_speed;
        let life = from.distance(to) / cfg.gun.shell_speed.max(1.0) + 1.0;
        commands.spawn(crate::systems::gunnery::Shell { pos: from, vel, origin: from.xz(), life, kind: 0, dmg_k: 1.0 });
    }
    // the weapons its robot arm put on (the modular tank)
    if let Some(g) = fleet.gun_of(v)
        && !run.guns.iter().any(|x| x == g)
    {
        run.guns.push(g.to_owned());
        println!("rustline ratti mezzo: arma in uso {g} a {up:.1} s");
    }
    let wet = inf.as_deref().is_some_and(|i| crate::horde::rats::wet(&i.nav, v.d.pos));
    run.wet |= wet;
    match v.foe {
        Some(Foe::Tank) if ally => run.foes_bad = true,
        Some(Foe::Man(s, _)) if ally && inf.as_deref().is_some_and(|i| i.squads.get(s).is_some_and(|q| q.side != crate::systems::infantry::Side::Raider)) => run.foes_bad = true,
        Some(Foe::Tank) => {
            // off the line from our tank to where it started: it went round
            let a = (v.d.pos - tk.pos).angle_to(start - tk.pos).abs().to_degrees();
            run.off_line = run.off_line.max(a);
            run.foes_ok = true;
        }
        Some(_) if ally => run.foes_ok = true,
        _ => {}
    }
    if up as u32 > run.said {
        run.said = up as u32;
        println!(
            "rustline ratti mezzo: {:.0} s, {} a {:.0} {:.0} (y {:.1}), {:.0} m dal carro, {}acqua, mira {:?}, colpi {}, {:.0} pv",
            up,
            if ally { "alleato" } else { "nemico" },
            v.d.pos.x,
            v.d.pos.y,
            v.y,
            v.d.pos.distance(tk.pos),
            if wet { "sull'" } else { "fuori dall'" },
            v.foe,
            run.shots,
            v.hit.hp
        );
    }
    // an ally beside a foe's hull, the two in one frame: `<prefix>-mezzo-insieme.png`, once
    if let Some(o) = foe_hull.filter(|_| !run.pair && up > 3.0) {
        run.pair = true;
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-mezzo-insieme.png")));
        println!("rustline ratti mezzo: foto insieme a {} ({:.0} m)", fleet.defs.get(o.kind).map_or("?", |d| d.id.as_str()), o.d.pos.distance(v.d.pos));
    }
    for (k, at) in [4.0f32, 10.0, 16.0].into_iter().enumerate() {
        if run.photos as usize == k && up > at {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{prefix}-mezzo-{}.png", k + 1)));
            run.photos += 1;
        }
    }
    if up > 20.0 {
        run.done = true;
        let def = fleet.defs.get(v.kind);
        let flanks = def.is_some_and(|d| d.has("flank_water"));
        let racked = def.is_some_and(|d| !d.rack.is_empty());
        let shielded = def.is_some_and(|d| d.systems.iter().any(|s| s == crate::horde::rats::SHIELD));
        let turreted = def.is_some_and(|d| d.systems.iter().any(|s| s == crate::horde::rats::TURRET));
        let droned = def.is_some_and(|d| d.systems.iter().any(|s| s == crate::horde::rats::DRONE));
        let stops = b.dome_hits - stops0;
        let walled = std::env::var("RUSTLINE_RATTI_MURO").is_ok_and(|v| v == "1");
        let jumper = def.is_some_and(|d| d.systems.iter().any(|s| s == crate::horde::rats::JUMP));
        let mut f = run.frames.clone();
        f.sort_by(f32::total_cmp);
        let at = |q: f32| f.get(((f.len() as f32 * q) as usize).min(f.len().saturating_sub(1))).copied().unwrap_or(0.0);
        let rats = fleet.vehs.iter().filter(|o| o.hit.alive() && fleet.defs.get(o.kind).is_some_and(|d| d.team == TEAM && d.module.is_none())).count();
        let horde = fleet.vehs.iter().filter(|o| o.hit.alive() && fleet.defs.get(o.kind).is_some_and(|d| d.team != TEAM)).count();
        println!(
            "rustline ratti mezzo: fotogrammi {} medio {:.2} ms, lento (99%) {:.2} ms, peggiore {:.2} ms; mezzi dei Ratti {rats}, dell'Orda {horde}",
            f.len(),
            f.iter().sum::<f32>() / f.len().max(1) as f32,
            at(0.99),
            f.last().copied().unwrap_or(0.0)
        );
        let ok = (!walled || !jumper || run.jumps > 0) && (!droned || run.drone.is_some()) && (!turreted || (run.turret.is_some() && run.turret_shots > 0)) && (!shielded || (run.domed.is_some() && (ally || stops > 0))) && run.shots > 0 && run.foes_ok && !run.foes_bad && (!flanks || (run.moved > 5.0 && (ally || run.off_line > 30.0))) && (!racked || !run.saw_men || run.guns.len() > 1);
        println!(
            "rustline ratti mezzo: verdetto {ok} ({}, si è mosso {:.0} m, colpi {}, bersagli giusti {}, sbagliati {}, fuori linea {:.0}°, acqua {}, armi {:?}, scudo {}, fermati {stops}, nostri colpi {}, {:.0} pv, torretta {:?}, suoi colpi {}, drone {:?}, braccio destro {}, salti {})",
            if ally { "alleato" } else { "nemico" },
            run.moved,
            run.shots,
            run.foes_ok,
            run.foes_bad,
            run.off_line,
            run.wet,
            run.guns,
            run.domed.is_some(),
            run.shells,
            v.hit.hp,
            run.turret.map(|t| t.1),
            run.turret_shots,
            run.drone,
            run.arm_shots,
            run.jumps
        );
        exit.write(if ok { AppExit::Success } else { AppExit::from_code(1) });
    }
}
