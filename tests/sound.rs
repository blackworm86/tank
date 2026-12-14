//! The sound (js/systems/sound.js @35266ce, src/presentation/sound.rs): each kind rendered by the JS's formulas,
//! heard less far from the camera, at most eight a frame, and each round with its weapon's sound.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    presentation::sound::{self, RATE, Sfx, SfxKind},
    systems::{
        Blast,
        combat::Tracer,
        infantry::{Infantry, Side},
    },
    world::generate_map,
};

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml"))
        .expect("config/game.toml loads")
}

/// The root mean square of a stretch of samples.
fn rms(s: &[f32]) -> f32 {
    (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
}

/// Sign changes in a stretch of samples.
fn crossings(s: &[f32]) -> usize {
    s.windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count()
}

#[test]
fn the_noise_is_the_js_hash() {
    // Arrange: hash2(i, 7, 9) as node computes it.
    let js = [
        (0, 0.376_098_6),
        (1, 0.724_000_2),
        (12_345, 0.381_591_4),
        (44_099, 0.322_553_45),
    ];
    // Act and assert
    for (i, want) in js {
        assert!(
            (sound::hash2(i, 7, 9) - want).abs() < 1e-6,
            "{i}: {} not {want}",
            sound::hash2(i, 7, 9)
        );
    }
}

#[test]
fn each_sound_lasts_its_longest_voice_starts_loud_and_fades_to_nothing() {
    // Arrange: the JS's longest voice of each kind, seconds.
    let lasts = [
        (SfxKind::Cannon, 1.0),
        (SfxKind::Boom, 1.3),
        (SfxKind::BoomS, 0.8),
        (SfxKind::Small, 0.1),
        (SfxKind::Sniper, 0.25),
        (SfxKind::Mg, 0.06),
        (SfxKind::Rpg, 0.5),
        (SfxKind::Mortar, 0.35),
        (SfxKind::Crunch, 0.25),
        (SfxKind::Radio, 0.08),
        (SfxKind::Coin, 0.14),
        (SfxKind::Lock, 0.06),
        (SfxKind::Ready, 0.09),
        // not the JS's: one of ours seen (design/percezione-informazione.md §7)
        (SfxKind::Spotted, 0.3),
    ];
    assert_eq!(lasts.len(), SfxKind::ALL.len());
    for (kind, secs) in lasts {
        // Act
        let s = sound::render(kind);
        // Assert: its length, no clipping, the head louder than the tail by far.
        assert_eq!(s.len(), (secs * RATE as f32) as usize, "{kind:?}");
        assert!(
            s.iter().all(|x| x.is_finite() && x.abs() < 1.5),
            "{kind:?} clips"
        );
        let tenth = s.len() / 10;
        let (head, tail) = (rms(&s[..tenth]), rms(&s[s.len() - tenth..]));
        assert!(
            head > 0.005 && tail < head * 0.1,
            "{kind:?}: head {head}, tail {tail}"
        );
    }
}

#[test]
fn the_gun_rumbles_lower_than_a_machine_gun_rattles() {
    // Arrange: the gun's noise starts low-passed at 1600 Hz, the machine gun's at 5200 Hz.
    let (gun, mg) = (sound::render(SfxKind::Cannon), sound::render(SfxKind::Mg));
    let n = (0.005 * RATE as f32) as usize;
    // Act: sign changes in the first 5 ms, before either cut has fallen far (the machine gun's falls to 50 Hz in
    // 0.06 s, the gun's in 1 s).
    let (cg, cm) = (crossings(&gun[..n]), crossings(&mg[..n]));
    // Assert
    assert!(cg * 3 < cm * 2, "gun {cg} crossings, machine gun {cm}");
}

#[test]
fn the_radio_beeps_at_its_tones() {
    // Arrange: its first 0.05 s are two square waves, 1250 and 1650 Hz; then the 1650 Hz one alone.
    let radio = sound::render(SfxKind::Radio);
    let n = (0.05 * RATE as f32) as usize;
    // Act and assert: the 1650 Hz wave, alone after 0.05 s, crosses 2 x 1650 times a second.
    let alone = &radio[n..];
    let rate = crossings(alone) as f32 / (alone.len() as f32 / RATE as f32);
    assert!(
        (rate - 3300.0).abs() < 200.0,
        "{rate} sign changes a second"
    );
    // and a square wave is up half the time and down half: its mean is about nothing.
    let mean = alone.iter().sum::<f32>() / alone.len() as f32;
    assert!(
        mean.abs() < 0.1 * rms(alone),
        "mean {mean}, rms {}",
        rms(alone)
    );
}

#[test]
fn a_sound_is_heard_less_far_from_the_camera_and_not_past_110_m() {
    // Arrange
    let cfg = shipped_config();
    let ear = Vec2::new(100.0, 100.0);
    // Act and assert
    assert_eq!(sound::loudness(&cfg.sound, Some(ear), ear), 1.0);
    assert!((sound::loudness(&cfg.sound, Some(ear + Vec2::X * 55.0), ear) - 0.5).abs() < 1e-5);
    assert_eq!(
        sound::loudness(&cfg.sound, Some(ear + Vec2::Y * 108.0), ear),
        0.0,
        "barely heard: not played"
    );
    assert_eq!(
        sound::loudness(&cfg.sound, Some(ear + Vec2::Y * 200.0), ear),
        0.0
    );
    assert_eq!(
        sound::loudness(&cfg.sound, None, ear),
        1.0,
        "the interface's own: full"
    );
}

#[test]
fn at_most_eight_sounds_start_in_a_frame_the_far_ones_skipped_and_none_when_muted() {
    // Arrange: twelve shots near, two far ones among them.
    let cfg = shipped_config();
    let mut sfx: Vec<Sfx> = (0..12)
        .map(|i| Sfx::at(SfxKind::Small, Vec2::new(i as f32, 0.0)))
        .collect();
    sfx[0] = Sfx::at(SfxKind::Boom, Vec2::new(500.0, 0.0));
    sfx[1] = Sfx::at(SfxKind::Boom, Vec2::new(0.0, 500.0));
    // Act
    let played = sound::pick(&cfg.sound, false, &sfx, Vec2::ZERO);
    // Assert: eight, all near ones, as loud as the master volume times their nearness.
    assert_eq!(played.len(), cfg.sound.per_frame as usize);
    assert_eq!(cfg.sound.per_frame, 8);
    assert!(played.iter().all(|&(k, _)| k == SfxKind::Small));
    assert!((played[0].1 - cfg.sound.volume * (1.0 - 2.0 / 110.0)).abs() < 1e-5);
    assert_eq!(cfg.sound.volume, 0.5, "data core.volume, js tune.volume");
    // Act and assert: muted (M).
    assert!(sound::pick(&cfg.sound, true, &sfx, Vec2::ZERO).is_empty());
}

#[test]
fn a_shell_booms_a_rocket_booms_small_and_a_lasers_cut_is_silent() {
    // Arrange
    let cfg = shipped_config();
    let blast = |radius_m, pierce| Blast {
        at: Vec3::ZERO,
        radius_m,
        pierce,
    };
    // Act and assert: the gun's HE (2.1 m), its AP round's small crater, a mortar's (1.9), a rocket's (1.2), a cut.
    assert_eq!(
        sound::blast_sound(&cfg.sound, &blast(cfg.gun.blast_m, false)),
        Some(SfxKind::Boom)
    );
    assert_eq!(
        sound::blast_sound(&cfg.sound, &blast(cfg.gun.blast_m * 0.35, true)),
        Some(SfxKind::Boom)
    );
    assert_eq!(
        sound::blast_sound(&cfg.sound, &blast(1.9, false)),
        Some(SfxKind::Boom)
    );
    assert_eq!(
        sound::blast_sound(&cfg.sound, &blast(1.2, false)),
        Some(SfxKind::BoomS)
    );
    assert_eq!(sound::blast_sound(&cfg.sound, &blast(0.6, false)), None);
}

#[test]
fn each_round_sounds_as_its_weapon_a_machine_gunner_rattles_a_sniper_cracks() {
    // Arrange: our squad, a rifleman, a machine gunner and a sniper in it.
    let cfg = shipped_config();
    let map = generate_map(&cfg, 1).expect("the map generates");
    let mid = Vec2::splat(map.side_m() * 0.5);
    let mut inf =
        Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, mid, 0.0).expect("our squad");
    let id = |name: &str| cfg.role.iter().position(|r| r.id == name).expect(name);
    let tracer = |by, side| Tracer {
        from: Vec3::ZERO,
        to: Vec3::X,
        side,
        by,
        age: 0.0,
    };
    for m in &mut inf.squads[0].soldiers {
        m.role = id("rifle");
    }
    inf.squads[0].soldiers[1].role = id("mg");
    inf.squads[0].soldiers[2].role = id("r_sniper");
    // Act
    let of = |by, side| sound::shot_sound(&cfg.sound, &cfg.role, &inf, &tracer(by, side));
    // Assert
    assert_eq!(of((0, 0), Side::Player), SfxKind::Small);
    assert_eq!(of((0, 1), Side::Player), SfxKind::Mg);
    assert_eq!(of((0, 2), Side::Player), SfxKind::Sniper);
    assert_eq!(of((usize::MAX, 0), Side::Player), SfxKind::Mg, "the coax");
    assert_eq!(
        of((usize::MAX, 0), Side::Raider),
        SfxKind::Small,
        "a raider vehicle's gunner"
    );
}

#[test]
fn a_fall_crunches_once_where_it_first_struck_and_a_crushed_storey_also_booms() {
    // Arrange: three falls struck in the frame.
    let thuds = [Vec3::new(10.0, 4.0, 20.0), Vec3::new(12.0, 4.0, 20.0), Vec3::new(14.0, 4.0, 20.0)];
    // Act and assert
    assert_eq!(sound::fall_sounds(&thuds, false), vec![Sfx::at(SfxKind::Crunch, Vec2::new(10.0, 20.0))]);
    assert_eq!(
        sound::fall_sounds(&thuds, true),
        vec![Sfx::at(SfxKind::Crunch, Vec2::new(10.0, 20.0)), Sfx::at(SfxKind::BoomS, Vec2::new(10.0, 20.0))]
    );
    assert!(sound::fall_sounds(&[], true).is_empty(), "nothing fell");
    // and the rocket launcher fires rockets, the guns shells (js loadout.js:185)
    assert!(rustline::systems::gunnery::fires_rockets("rl"));
    assert!(!rustline::systems::gunnery::fires_rockets("c75"));
}
