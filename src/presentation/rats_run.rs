//! The Rats' modules' proof (`RUSTLINE_RATTI=<prefix>`, with `--campaign` on a stage with raiders,
//! design/ratti-nuove-unita.md §3).
//!
//! The pulse shield (`RUSTLINE_RATTI_PROVA` unset or `scudo`): the shield mounted alone, our first squad set round the
//! tank, the two nearest bands of raiders set 30 m off in the open and told where the tank is (whole bands, no dogs nor bombers, our squad holding its fire); six seconds of the fight
//! as it is, then the shield's key pressed as a player presses it (the key into Bevy's input, read by
//! `heavy_view::active_input`); while the dome stands, `<prefix>-scudo.png` at 3 s and, the pixel filter switched on with
//! F12, `<prefix>-scudo-filtro.png` at 6 s. The verdict in the log: the dome stood about `shield_s`, rounds stopped on
//! it, none of ours under it hurt by a raider outside it; the frame times before and while it stands (mean, 99th
//! percentile, worst). The exit code 1 if not. The tank is kept whole.

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    config::GameConfig,
    presentation::command_run::P10Look,
    systems::{
        active::Actives,
        ai::{Contact, Why},
        combat::Battle,
        command::BandRole,
        infantry::{Infantry, Posture, Side, ground_y},
        loadout::{Catalog, Loadout},
        tank::Tank,
    },
    world::VoxelMap,
};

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
}

/// The proof's key into the input, in PreUpdate after Bevy reads the keyboard.
pub fn press_key(mut k: ResMut<RatsKey>, mut keys: ResMut<ButtonInput<KeyCode>>) {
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
}

/// The proof, in Last (see the module).
#[allow(clippy::too_many_arguments)]
pub fn drive_rats_run(
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    (inf, battle, map): (Option<ResMut<Infantry>>, Option<ResMut<Battle>>, Option<Res<VoxelMap>>),
    (cat, lo): (Option<Res<Catalog>>, Option<ResMut<Loadout>>),
    actives: Res<Actives>,
    tanks: Query<&Tank>,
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
            lo.systems = vec!["pulse_shield".into()];
            if !lo.owned.iter().any(|o| o == "pulse_shield") {
                lo.owned.push("pulse_shield".into());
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
            for (k, &(bi, _)) in bands.iter().take(2).enumerate() {
                let sq = b.bands[bi].squad;
                for (i, m) in inf.squads[sq].soldiers.iter_mut().enumerate().filter(|(_, m)| m.alive()) {
                    m.morale = 100.0;
                    let a = (k as f32 - 0.5) * 0.9 + (i as f32 - 2.0) * 0.08;
                    let p = tk.pos + Vec2::new(ahead.x * a.cos() - ahead.y * a.sin(), ahead.x * a.sin() + ahead.y * a.cos()) * 30.0;
                    (m.pos, m.prev, m.dest, m.y) = (p, p, None, ground_y(&map, p));
                    m.path.clear();
                }
                let t = b.t;
                b.sense(&cfg.ai, bi, Contact { at: tk.pos, err_m: 0.0, t, seen: true, why: Why::Seen });
            }
            held.0 = Some((tk.pos + ahead * 12.0, 52.0));
            println!("rustline ratti: scudo montato, squadra {s} attorno al carro, bande {:?} a 30 m", bands.iter().take(2).map(|x| x.0).collect::<Vec<_>>());
            (run.step, run.t) = (2, now);
        }
        // the fight as it is, six seconds
        2 => {
            run.before.0.push(ms);
            if now - run.t > 6.0 {
                let Some(k) = lo.sys_key(&cat, "pulse_shield") else {
                    println!("rustline ratti: lo scudo non ha un tasto");
                    exit.write(AppExit::from_code(1));
                    run.step = 9;
                    return;
                };
                key.press = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4].get(k as usize - 1).copied();
                run.hits0 = b.dome_hits;
                println!("rustline ratti: tasto {k} premuto dopo {:.1} s di scontro, {} colpi sparati finora", now - run.t, b.shots);
                (run.step, run.t) = (3, now);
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
        _ => {}
    }
}
