//! Sound: the prototype's synthesised effects (js/systems/sound.js, index.html `tone` and the mute on M @35266ce).
//!
//! The JS made no use of recordings: each effect is a burst of noise through a low-pass whose cut falls to 50 Hz
//! (`boom`) and/or a plain oscillator (`tone`), both fading exponentially to a thousandth. Here each kind is rendered
//! once at start into a mono clip, by the same formulas, and played as an [`AudioPlayer`] that despawns when done.
//!
//! Anyone writes an [`Sfx`]; [`play`] plays at most `per_frame` a frame, as loud as `1 - distance / hear_m` from the
//! camera's focus (`sfx`'s `cam.x, cam.z`), times the master `volume` (data `core.volume`). What the presentation
//! already sees is heard here: the gun's shots, the infantry's and the coax's rounds, the bursts, the gun coming on
//! line and its round loaded. Other systems' own shots (rockets, mortars, the shop's coin) write an [`Sfx`] where
//! they fire.
//!
//! The walking and flying hulls have their own (the coordinator, 2026-12-24), none of the JS's, their voices and
//! numbers in `[sound.hull]`: the mech's step at each foot set down ([`Footfall`], heavier running), its torso's servo
//! while it turns on its legs, its Jump Jets lit, roaring in the air, braking and its landing's thud (read from its
//! jump's phases); the hovertank's fans, louder and higher with its speed, and a puff as it sets off or brakes. The
//! ones that go on are loops whose loudness and pitch are set each frame ([`HullLoops`]). Ours and the Rats', heard as
//! their shots are. The tanks on tracks still have no sound of their own.

use std::{collections::HashMap, num::NonZero, sync::Arc, time::Duration};

use bevy::{
    audio::{AddAudioSource, AudioSinkPlayback, Decodable, Source, Volume},
    prelude::*,
};
use serde::Deserialize;

use crate::{
    config::GameConfig,
    content::data::Content,
    horde::Fleet,
    presentation::{
        camera::{CamShake, RtsCamera},
        vehicle_model::Walker,
        walker::Jump as WalkJump,
    },
    systems::{
        Blast,
        combat::{Battle, Tracer},
        destruction::Destruction,
        gunnery::{Gun, fires_rockets},
        hull::HullPick,
        loadout::Loadout,
        infantry::{Infantry, RoleDef, Side},
        mech::{JumpPhase, MechArms, MechRules},
        tank::{Tank, ang_diff},
    },
};

/// The sound's numbers, `[sound]`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SoundCfg {
    /// The master volume, 0-1 (js `tune.volume`, data `core.volume`).
    pub volume: f32,
    /// A sound this far from the camera's focus is not heard, metres (js `sfx`: 110).
    pub hear_m: f32,
    /// Sounds started in one frame at most (js `state.snd > 8`).
    pub per_frame: u32,
    /// A burst at least this wide (or an AP round's) is a full boom, metres; js combat.js: a shell `boom`.
    pub boom_m: f32,
    /// A burst at least this wide is a small boom (a rocket's, js `boomS`); a smaller one (a laser's cut) is silent.
    pub boom_small_m: f32,
    /// The roles whose rounds sound as a machine gun (js weapon `snd: 'mg'`).
    pub mg_roles: Vec<String>,
    /// The roles whose rounds sound as a sniper's rifle (js `snd: 'sniper'`).
    pub sniper_roles: Vec<String>,
    /// Seconds at least between two sounds of falls: a collapse is a crunch now and then, not one a frame (the JS
    /// sounds one a collapse and one a big piece landed).
    pub fall_gap_s: f32,
    /// The walking and the flying hulls' own sounds, `[sound.hull]`: the mech's steps, torso and Jump Jets, the
    /// hovertank's fans (the coordinator, 2026-12-24). None of the JS's.
    #[serde(default)]
    pub hull: HullSoundCfg,
}

/// One voice of a hull's sound (`[sound.hull.voices]`).
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    /// `boom`: noise through a low-pass falling from `freq` to 50 Hz, as the JS's; `whoosh`: noise through a
    /// low-pass rising from a quarter of `freq` to `freq`, swelling then fading; `sine`, `square`, `triangle`: a
    /// tone at `freq`, fading. In a loop each holds steady (the noise at its cut `freq`, a tone at `freq` rounded to
    /// a whole hertz so the loop joins) and `dur` is not used.
    pub part: String,
    /// Its loudness at the start (a loop's, all along), 0-1.
    pub vol: f32,
    /// How long, seconds.
    #[serde(default)]
    pub dur: f32,
    /// Hertz: the noise's cut, the tone's pitch.
    pub freq: f32,
}

/// The voices of each hull sound (`[sound.hull.voices]`).
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields, default)]
pub struct HullVoices {
    /// A walking hull's foot set down, walking ...
    pub step: Vec<Voice>,
    /// ... and running.
    pub step_run: Vec<Voice>,
    /// The Jump Jets lit, as it leaves the ground.
    pub jet_on: Vec<Voice>,
    /// The Jump Jets' braking burst before it lands.
    pub jet_brake: Vec<Voice>,
    /// Its landing's thud.
    pub land: Vec<Voice>,
    /// A hovering hull's puff of air as it sets off or brakes.
    pub puff: Vec<Voice>,
    /// The Jump Jets' roar in the air (a loop).
    pub jet: Vec<Voice>,
    /// The hovertank's fans (a loop).
    pub fans: Vec<Voice>,
    /// The mech's torso turning (a loop).
    pub servo: Vec<Voice>,
}

/// `[sound.hull]`: when the walking and flying hulls' sounds play and how loud, their voices. Every number a
/// «Proposta» (2026-12-24).
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields, default)]
pub struct HullSoundCfg {
    /// A foot set down at this speed or faster (m/s) is a running step.
    pub run_mps: f32,
    /// While our mech jumps, no step from a foot within this far of it (metres).
    pub jump_feet_m: f32,
    /// The Jump Jets' braking burst this far through the flight (0-1).
    pub brake_frac: f32,
    /// The Jump Jets' roar, 0-1, and its share left as it lands.
    pub jet_vol: f32,
    /// The roar's share of `jet_vol` through the crouch, the flight and the landing: (how far into the phase, share)
    /// points, straight between them; none before the crouch's first, which is when the jets light, as the drawing
    /// lights their flames (the mech session, 2026-12-24).
    pub jet_crouch: Vec<[f32; 2]>,
    /// See `jet_crouch`.
    pub jet_fly: Vec<[f32; 2]>,
    /// See `jet_crouch`.
    pub jet_land: Vec<[f32; 2]>,
    /// The roar's pitch (playback speed) at the least and at the full of its loudness.
    pub jet_pitch: [f32; 2],
    /// The fans' loudness and pitch standing and at `fan_ref_mps` and over.
    pub fan_vol: [f32; 2],
    /// See `fan_vol`.
    pub fan_pitch: [f32; 2],
    /// See `fan_vol`, m/s.
    pub fan_ref_mps: f32,
    /// A hovering hull changing its speed this fast (m/s², eased) puffs ...
    pub puff_accel: f32,
    /// ... at most once in this many seconds.
    pub puff_gap_s: f32,
    /// How quickly the speed change is eased (1/s).
    pub accel_ease: f32,
    /// The mech's torso turning on its legs at `servo_ref` rad/s or faster: the servo's loudness and pitch (from the
    /// first pitch at a crawl to the second at `servo_ref`).
    pub servo_vol: f32,
    /// See `servo_vol`.
    pub servo_ref: f32,
    /// See `servo_vol`.
    pub servo_pitch: [f32; 2],
    /// The voices.
    pub voices: HullVoices,
}

/// The kinds of sound, as js `sfx` names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SfxKind {
    /// The tank's gun, a vehicle's cannon.
    Cannon,
    /// A shell's burst.
    Boom,
    /// A small burst: a rocket's, a grenade's.
    BoomS,
    /// A rifle's shot.
    Small,
    /// A sniper's shot.
    Sniper,
    /// A machine gun's round.
    Mg,
    /// A rocket launched.
    Rpg,
    /// A mortar's round sent.
    Mortar,
    /// Something crushed or built.
    Crunch,
    /// An order on the radio.
    Radio,
    /// Scrap gained or spent.
    Coin,
    /// The gun comes on line (js iteration 181).
    Lock,
    /// The gun's round is loaded.
    Ready,
    /// One of ours is seen: a band's counter on it reached 100 (design/percezione-informazione.md §7).
    Spotted,
    /// A walking hull's foot set down, walking ([`Footfall`]).
    Step,
    /// ... running.
    StepRun,
    /// The Jump Jets lit.
    JetOn,
    /// The Jump Jets braking before the landing.
    JetBrake,
    /// A jump's landing.
    Land,
    /// A hovering hull's puff of air, setting off or braking.
    Puff,
}

/// The hulls' sounds that go on (looped, their loudness and pitch set each frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LoopKind {
    /// The Jump Jets in the air.
    Jet,
    /// The hovertank's fans.
    Fans,
    /// The mech's torso turning.
    Servo,
}

impl LoopKind {
    /// Every loop.
    pub const ALL: [LoopKind; 3] = [LoopKind::Jet, LoopKind::Fans, LoopKind::Servo];
}

impl SfxKind {
    /// Every kind.
    pub const ALL: [SfxKind; 14] = [
        SfxKind::Cannon,
        SfxKind::Boom,
        SfxKind::BoomS,
        SfxKind::Small,
        SfxKind::Sniper,
        SfxKind::Mg,
        SfxKind::Rpg,
        SfxKind::Mortar,
        SfxKind::Crunch,
        SfxKind::Radio,
        SfxKind::Coin,
        SfxKind::Lock,
        SfxKind::Ready,
        SfxKind::Spotted,
    ];

    /// The hulls' own, their voices in the config ([`HullVoices`]).
    pub const HULL: [SfxKind; 6] = [SfxKind::Step, SfxKind::StepRun, SfxKind::JetOn, SfxKind::JetBrake, SfxKind::Land, SfxKind::Puff];
}

/// A sound to play: write one where it happens.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Sfx {
    /// Which.
    pub kind: SfxKind,
    /// Where on the ground (x, z metres): it fades with the distance from the camera's focus. None: the interface's
    /// own sounds (radio, coin), heard at full volume.
    pub at: Option<Vec2>,
}

impl Sfx {
    /// A sound in the world, at `at`.
    pub fn at(kind: SfxKind, at: Vec2) -> Self {
        Self { kind, at: Some(at) }
    }

    /// A sound of the interface, at full volume.
    pub fn ui(kind: SfxKind) -> Self {
        Self { kind, at: None }
    }
}

/// The clips' sample rate, per second.
pub const RATE: u32 = 44_100;

/// An oscillator's wave (js `OscillatorNode.type`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wave {
    Sine,
    Square,
    Triangle,
}

/// One voice of a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    /// js `boom(vol, dur, freq)`: noise through a low-pass falling from `freq` to 50 Hz over `dur` seconds.
    Boom { vol: f32, dur: f32, freq: f32 },
    /// js `tone(freq, dur, type, vol)`.
    Tone {
        freq: f32,
        dur: f32,
        wave: Wave,
        vol: f32,
    },
}

/// js `sfx`'s switch, at full volume (`v` = 1).
fn recipe(kind: SfxKind) -> &'static [Part] {
    use Part::{Boom, Tone};
    use Wave::{Sine, Square, Triangle};
    match kind {
        SfxKind::Cannon => &[
            Boom {
                vol: 1.0,
                dur: 1.0,
                freq: 1600.0,
            },
            Tone {
                freq: 48.0,
                dur: 0.45,
                wave: Sine,
                vol: 0.45,
            },
        ],
        SfxKind::Boom => &[
            Boom {
                vol: 0.9,
                dur: 1.3,
                freq: 900.0,
            },
            Tone {
                freq: 40.0,
                dur: 0.6,
                wave: Sine,
                vol: 0.35,
            },
        ],
        SfxKind::BoomS => &[Boom {
            vol: 0.6,
            dur: 0.8,
            freq: 1400.0,
        }],
        SfxKind::Small => &[Boom {
            vol: 0.22,
            dur: 0.1,
            freq: 4200.0,
        }],
        SfxKind::Sniper => &[Boom {
            vol: 0.4,
            dur: 0.25,
            freq: 3000.0,
        }],
        SfxKind::Mg => &[Boom {
            vol: 0.16,
            dur: 0.06,
            freq: 5200.0,
        }],
        SfxKind::Rpg => &[Boom {
            vol: 0.35,
            dur: 0.5,
            freq: 2600.0,
        }],
        SfxKind::Mortar => &[
            Boom {
                vol: 0.3,
                dur: 0.35,
                freq: 700.0,
            },
            Tone {
                freq: 220.0,
                dur: 0.2,
                wave: Sine,
                vol: 0.2,
            },
        ],
        SfxKind::Crunch => &[Boom {
            vol: 0.35,
            dur: 0.25,
            freq: 1200.0,
        }],
        SfxKind::Radio => &[
            Tone {
                freq: 1250.0,
                dur: 0.05,
                wave: Square,
                vol: 0.08,
            },
            Tone {
                freq: 1650.0,
                dur: 0.08,
                wave: Square,
                vol: 0.06,
            },
        ],
        SfxKind::Coin => &[
            Tone {
                freq: 880.0,
                dur: 0.08,
                wave: Triangle,
                vol: 0.18,
            },
            Tone {
                freq: 1320.0,
                dur: 0.14,
                wave: Triangle,
                vol: 0.14,
            },
        ],
        SfxKind::Lock => &[
            Tone {
                freq: 1900.0,
                dur: 0.025,
                wave: Square,
                vol: 0.04,
            },
            Tone {
                freq: 1150.0,
                dur: 0.06,
                wave: Triangle,
                vol: 0.07,
            },
        ],
        SfxKind::Ready => &[
            Tone {
                freq: 640.0,
                dur: 0.05,
                wave: Triangle,
                vol: 0.07,
            },
            Tone {
                freq: 960.0,
                dur: 0.09,
                wave: Triangle,
                vol: 0.06,
            },
        ],
        // a short, sharp warning, apart from every weapon: a square and a triangle a fifth apart
        SfxKind::Spotted => &[
            Tone {
                freq: 880.0,
                dur: 0.22,
                wave: Square,
                vol: 0.05,
            },
            Tone {
                freq: 1320.0,
                dur: 0.3,
                wave: Triangle,
                vol: 0.08,
            },
        ],
        // the hulls' own: their voices are the config's (render_hull)
        SfxKind::Step | SfxKind::StepRun | SfxKind::JetOn | SfxKind::JetBrake | SfxKind::Land | SfxKind::Puff => &[],
    }
}

/// js `hash2`: 0-1 from three integers.
pub fn hash2(x: i32, z: i32, s: i32) -> f32 {
    let mut h = x
        .wrapping_mul(374_761_393)
        .wrapping_add(z.wrapping_mul(668_265_263))
        .wrapping_add(s.wrapping_mul(1_442_695_041));
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    h ^= ((h as u32) >> 16) as i32;
    (h as u32) as f32 / 4_294_967_296.0
}

/// An exponential ramp from `a` to `b` (both above 0), at `k` of the way (js `exponentialRampToValueAtTime`).
fn ramp(a: f32, b: f32, k: f32) -> f32 {
    a * (b / a).powf(k.clamp(0.0, 1.0))
}

/// js `boom`, added into `out`: the noise buffer (`hash2(i, 7, 9)`, one second long) through Web Audio's low-pass
/// biquad (Q 1 dB) whose cut falls exponentially from `freq` to 50 Hz, its gain falling from `vol` to 0.001.
fn add_boom(out: &mut [f32], vol: f32, dur: f32, freq: f32) {
    let n = ((dur * RATE as f32) as usize).min(out.len());
    let q = 10f32.powf(1.0 / 20.0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (i, o) in out.iter_mut().enumerate().take(n) {
        let k = i as f32 / n as f32;
        let w0 = std::f32::consts::TAU * ramp(freq, 50.0, k) / RATE as f32;
        let (sn, cs) = w0.sin_cos();
        let alpha = sn / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b1 = (1.0 - cs) / a0;
        let b0 = b1 * 0.5;
        let (a1, a2) = (-2.0 * cs / a0, (1.0 - alpha) / a0);
        let x = hash2((i % RATE as usize) as i32, 7, 9) * 2.0 - 1.0;
        let y = b0 * x + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2;
        (x2, x1, y2, y1) = (x1, x, y1, y);
        *o += y * ramp(vol, 0.001, k);
    }
}

/// js `tone`, added into `out`.
fn add_tone(out: &mut [f32], freq: f32, dur: f32, wave: Wave, vol: f32) {
    let n = ((dur * RATE as f32) as usize).min(out.len());
    for (i, o) in out.iter_mut().enumerate().take(n) {
        let p = (i as f32 * freq / RATE as f32).fract();
        let s = match wave {
            Wave::Sine => (p * std::f32::consts::TAU).sin(),
            Wave::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Wave::Triangle => 1.0 - 4.0 * ((p + 0.25).fract() - 0.5).abs(),
        };
        *o += s * ramp(vol, 0.001, i as f32 / n as f32);
    }
}

/// A kind's samples at full volume, mono at [`RATE`]: as long as its longest voice.
pub fn render(kind: SfxKind) -> Vec<f32> {
    let parts = recipe(kind);
    let dur = parts.iter().map(|p| match *p {
        Part::Boom { dur, .. } | Part::Tone { dur, .. } => dur,
    });
    let mut out = vec![0.0; (dur.fold(0.0, f32::max) * RATE as f32) as usize];
    for p in parts {
        match *p {
            Part::Boom { vol, dur, freq } => add_boom(&mut out, vol, dur, freq),
            Part::Tone {
                freq,
                dur,
                wave,
                vol,
            } => add_tone(&mut out, freq, dur, wave, vol),
        }
    }
    out
}

/// A tone's wave by its name in the config.
fn wave_of(part: &str) -> Option<Wave> {
    match part {
        "sine" => Some(Wave::Sine),
        "square" => Some(Wave::Square),
        "triangle" => Some(Wave::Triangle),
        _ => None,
    }
}

/// Noise (the JS's buffer, `hash2(i, 7, 9)`, a second long and repeating) through a low-pass of Q 1 dB whose cut at
/// each sample is `cut(i)`, its gain `gain(i)`, added into `out` from `skip` samples in.
fn add_noise(out: &mut [f32], skip: usize, cut: impl Fn(usize) -> f32, gain: impl Fn(usize) -> f32) {
    let q = 10f32.powf(1.0 / 20.0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for i in 0..skip + out.len() {
        let w0 = std::f32::consts::TAU * cut(i).clamp(20.0, RATE as f32 * 0.45) / RATE as f32;
        let (sn, cs) = w0.sin_cos();
        let alpha = sn / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b1 = (1.0 - cs) / a0;
        let b0 = b1 * 0.5;
        let (a1, a2) = (-2.0 * cs / a0, (1.0 - alpha) / a0);
        let x = hash2((i % RATE as usize) as i32, 7, 9) * 2.0 - 1.0;
        let y = b0 * x + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2;
        (x2, x1, y2, y1) = (x1, x, y1, y);
        if i >= skip {
            out[i - skip] += y * gain(i - skip);
        }
    }
}

/// Voices rendered once, mono at [`RATE`], as long as the longest: a `boom` as the JS's, a `whoosh` (its cut rising
/// from a quarter of `freq` to `freq`, its gain swelling over the first fifth then fading), the tones as the JS's.
pub fn render_voices(voices: &[Voice]) -> Vec<f32> {
    let len = voices.iter().map(|v| v.dur).fold(0.0, f32::max);
    let mut out = vec![0.0; (len * RATE as f32) as usize];
    for v in voices {
        let n = ((v.dur * RATE as f32) as usize).min(out.len());
        match v.part.as_str() {
            "boom" => add_boom(&mut out, v.vol, v.dur, v.freq),
            "whoosh" => {
                let k = |i: usize| i as f32 / n.max(1) as f32;
                let swell = |i: usize| if k(i) < 0.2 { v.vol * k(i) / 0.2 } else { ramp(v.vol, 0.001, (k(i) - 0.2) / 0.8) };
                add_noise(&mut out[..n], 0, |i| ramp(v.freq * 0.25, v.freq, (k(i) / 0.3).min(1.0)), swell);
            }
            part => {
                if let Some(w) = wave_of(part) {
                    add_tone(&mut out, v.freq, v.dur, w, v.vol);
                }
            }
        }
    }
    out
}

/// A hull's one-shot sound ([`SfxKind::HULL`]) as its config's voices make it; empty for the JS's kinds.
pub fn render_hull(c: &HullSoundCfg, kind: SfxKind) -> Vec<f32> {
    let v = &c.voices;
    render_voices(match kind {
        SfxKind::Step => &v.step,
        SfxKind::StepRun => &v.step_run,
        SfxKind::JetOn => &v.jet_on,
        SfxKind::JetBrake => &v.jet_brake,
        SfxKind::Land => &v.land,
        SfxKind::Puff => &v.puff,
        _ => &[],
    })
}

/// A hull's loop, a second long, mono at [`RATE`]: its voices held steady, the noise warmed a second through its
/// filter first and the tones at whole hertz, so its end runs on into its start without a click.
pub fn render_loop(c: &HullSoundCfg, kind: LoopKind) -> Vec<f32> {
    let voices = match kind {
        LoopKind::Jet => &c.voices.jet,
        LoopKind::Fans => &c.voices.fans,
        LoopKind::Servo => &c.voices.servo,
    };
    let n = RATE as usize;
    let mut out = vec![0.0; n];
    for v in voices {
        if let Some(w) = wave_of(&v.part) {
            let f = v.freq.round().max(1.0);
            for (i, o) in out.iter_mut().enumerate() {
                let p = (i as f32 * f / RATE as f32).fract();
                *o += v.vol
                    * match w {
                        Wave::Sine => (p * std::f32::consts::TAU).sin(),
                        Wave::Square => {
                            if p < 0.5 {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                        Wave::Triangle => 1.0 - 4.0 * ((p + 0.25).fract() - 0.5).abs(),
                    };
            }
        } else {
            add_noise(&mut out, n, |_| v.freq, |_| v.vol);
        }
    }
    out
}

/// How a hull goes over the ground, for its sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Motion {
    /// On tracks or wheels: none of these sounds (the tanks have none of their own yet).
    #[default]
    Tracks,
    /// On legs (a hull with arms, the mech): its steps, its torso's servo, its Jump Jets.
    Walks,
    /// Over its fans (a hull that hovers): its fans and its puffs.
    Hovers,
}

/// How the hull `hull` goes, by the data: it hovers (`hull.<id>.hover`), walks (it has arms, [`MechRules`]) or rolls.
pub fn motion_of(c: &Content, hull: &str) -> Motion {
    if c.entry("hull", hull).and_then(|e| e.fields.get("hover")).and_then(|v| v.as_bool()).unwrap_or(false) {
        Motion::Hovers
    } else if MechRules::from_content(c, hull).is_some() {
        Motion::Walks
    } else {
        Motion::Tracks
    }
}

/// A hull as its sounds read it this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HullNow {
    /// How it goes.
    pub motion: Motion,
    /// Where, x and z metres.
    pub at: Vec2,
    /// Its speed, m/s (backing too).
    pub speed: f32,
    /// Its torso's turn on its legs, rad/s.
    pub turn: f32,
    /// Its jump (the Jump Jets): the phase and how far into it, 0-1; `None` on its feet.
    pub jump: Option<(JumpPhase, f32)>,
}

/// What a hull's sounds remember between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HullEar {
    /// Read once.
    pub set: bool,
    /// Its speed last frame and its change, eased (m/s²).
    pub speed: f32,
    /// See `speed`.
    pub accel: f32,
    /// Seconds before it may puff again.
    pub puff_cool: f32,
    /// The jump's phase last frame, and whether its jets braked in this flight.
    pub jump: JumpPhase,
    /// See `jump`.
    pub braked: bool,
    /// Its jets are lit in this jump.
    pub lit: bool,
}

/// A curve's value at `x`: straight between its (x, value) points, its last value past them, nothing before the first.
pub fn curve(points: &[[f32; 2]], x: f32) -> f32 {
    let Some(first) = points.first() else { return 0.0 };
    if x < first[0] {
        return 0.0;
    }
    for w in points.windows(2) {
        if x <= w[1][0] {
            let k = if w[1][0] > w[0][0] { (x - w[0][0]) / (w[1][0] - w[0][0]) } else { 1.0 };
            return w[0][1] + (w[1][1] - w[0][1]) * k;
        }
    }
    points.last().map_or(0.0, |p| p[1])
}

/// What a hull makes heard this frame: the sounds that start, and the loops that go on with their loudness (0-1,
/// before the distance and the master volume) and pitch (playback speed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HullOut {
    /// See the type.
    pub shots: Vec<SfxKind>,
    /// See the type.
    pub loops: Vec<(LoopKind, f32, f32)>,
}

/// A hull's sounds this frame (`dt` seconds since the last): the Jump Jets lit late in the crouch, roaring by their
/// curves through the crouch, the flight and the landing, their braking burst at `brake_frac` of the flight, the
/// thud as it lands; its torso's servo
/// while it turns (a walking hull); its fans by its speed and a puff as it sets off or brakes (a hovering hull).
pub fn hull_hear(c: &HullSoundCfg, ear: &mut HullEar, now: &HullNow, dt: f32) -> HullOut {
    let mut out = HullOut::default();
    let lerp = |r: [f32; 2], k: f32| r[0] + (r[1] - r[0]) * k.clamp(0.0, 1.0);
    // the Jump Jets
    let (phase, frac) = now.jump.unwrap_or((JumpPhase::Idle, 0.0));
    let level = match phase {
        JumpPhase::Crouch => curve(&c.jet_crouch, frac),
        JumpPhase::Flight => curve(&c.jet_fly, frac),
        JumpPhase::Land => curve(&c.jet_land, frac),
        JumpPhase::Idle => 0.0,
    };
    if phase == JumpPhase::Idle {
        ear.lit = false;
    } else if !ear.lit && (level > 0.0 || phase == JumpPhase::Flight) {
        out.shots.push(SfxKind::JetOn);
        (ear.lit, ear.braked) = (true, false);
    }
    if phase == JumpPhase::Flight && !ear.braked && frac >= c.brake_frac {
        out.shots.push(SfxKind::JetBrake);
        ear.braked = true;
    }
    if level > 0.0 {
        out.loops.push((LoopKind::Jet, c.jet_vol * level, lerp(c.jet_pitch, level)));
    }
    if phase == JumpPhase::Land && ear.jump != JumpPhase::Land {
        out.shots.push(SfxKind::Land);
    }
    ear.jump = phase;
    // the torso's servo
    if now.motion == Motion::Walks && now.turn.abs() > 0.02 {
        let k = (now.turn.abs() / c.servo_ref.max(0.01)).min(1.0);
        out.loops.push((LoopKind::Servo, c.servo_vol * k, lerp(c.servo_pitch, k)));
    }
    // the fans and their puffs
    let speed = now.speed.abs();
    if now.motion == Motion::Hovers {
        let k = speed / c.fan_ref_mps.max(0.01);
        out.loops.push((LoopKind::Fans, lerp(c.fan_vol, k), lerp(c.fan_pitch, k)));
        if ear.set && dt > 0.0 {
            let a = (speed - ear.speed) / dt;
            ear.accel += (a - ear.accel) * (dt * c.accel_ease).min(1.0);
        }
        ear.puff_cool = (ear.puff_cool - dt).max(0.0);
        if ear.accel.abs() >= c.puff_accel && ear.puff_cool <= 0.0 {
            out.shots.push(SfxKind::Puff);
            ear.puff_cool = c.puff_gap_s;
        }
    }
    ear.speed = speed;
    ear.set = true;
    out
}

/// The step a foot set down at `speed_mps` makes: a running one from `run_mps`.
pub fn step_sound(c: &HullSoundCfg, speed_mps: f32) -> SfxKind {
    if speed_mps.abs() >= c.run_mps { SfxKind::StepRun } else { SfxKind::Step }
}

/// A walking hull's foot set down: whoever walks the legs writes one at the moment a foot meets the ground (the
/// walk of the drawn legs, ours or the Rats').
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Footfall {
    /// Where it landed, x and z metres.
    pub at: Vec2,
    /// The hull's speed then, m/s: a running step is the heavier.
    pub speed_mps: f32,
}

/// Each frame: a step for each foot set down; none from our mech's feet while it jumps (its legs swing in the air,
/// and its landing has its own thud).
pub fn hear_footfalls(cfg: Res<GameConfig>, arms: Option<Res<MechArms>>, tanks: Query<&Tank>, mut feet: MessageReader<Footfall>, mut out: MessageWriter<Sfx>) {
    let jumping = arms.as_deref().and_then(MechArms::jump_state).filter(|j| j.phase != JumpPhase::Idle).and(tanks.single().ok()).map(|t| t.pos);
    for f in feet.read() {
        if jumping.is_some_and(|p| p.distance(f.at) <= cfg.sound.hull.jump_feet_m) {
            continue;
        }
        out.write(Sfx::at(step_sound(&cfg.sound.hull, f.speed_mps), f.at));
    }
}

/// Each frame: the walking hulls' feet set down, as the drawn legs' walk ([`Walker`]) moves them: a foot whose step
/// ended since the last frame.
fn walker_footfalls(time: Res<Time>, walkers: Query<(Entity, &Walker, &GlobalTransform)>, mut seen: Local<HashMap<Entity, ([bool; 2], Vec3)>>, mut out: MessageWriter<Footfall>) {
    let dt = time.delta_secs();
    let mut now = HashMap::new();
    for (e, w, g) in &walkers {
        // in a jump its feet are not walking
        let lifted = if matches!(w.jump, WalkJump::Ground) { [w.state.feet[0].swing.is_some(), w.state.feet[1].swing.is_some()] } else { [true; 2] };
        let at = g.translation();
        if let Some((was, from)) = seen.get(&e) {
            let speed = if dt > 0.0 { (at - *from).xz().length() / dt } else { 0.0 };
            for i in 0..2 {
                if was[i] && !lifted[i] {
                    out.write(Footfall { at: w.state.feet[i].at.xz(), speed_mps: speed });
                }
            }
        }
        now.insert(e, (lifted, at));
    }
    *seen = now;
}

/// The loops the hulls want this frame and what each hull's sounds remember, by hull (0 ours, 1 + its id a Rats').
#[derive(Resource, Default)]
pub struct HullLoops {
    /// Each loop wanted: its hull, kind, where, loudness and pitch ([`HullOut`]).
    pub want: Vec<(u32, LoopKind, Vec2, f32, f32)>,
    /// Each hull's memory and its torso's bearing on its legs last frame.
    ears: HashMap<u32, (HullEar, Option<f32>)>,
    /// The hull in play and how it goes.
    motion: Option<(String, Motion)>,
}

/// A loop playing: its hull and kind.
#[derive(Component)]
struct HullLoop {
    key: u32,
    kind: LoopKind,
}

/// Each frame of play: our hull's sounds (its jump from the Jump Jets) and the Rats' walking and hovering hulls' (their
/// mech's jumps too), heard as any of their shots is, fog or not.
#[allow(clippy::too_many_arguments)]
fn hear_hulls(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    (content, pick, arms, battle, fleet): (Option<Res<Content>>, Option<Res<HullPick>>, Option<Res<MechArms>>, Option<Res<Battle>>, Option<Res<Fleet>>),
    tanks: Query<&Tank>,
    mut hl: ResMut<HullLoops>,
    mut out: MessageWriter<Sfx>,
) {
    let dt = time.delta_secs();
    let mut now: Vec<(u32, HullNow, f32, f32)> = Vec::new();
    // ours, whole
    if let (Some(c), Some(pick), Ok(t)) = (content.as_deref(), pick.as_deref(), tanks.single())
        && battle.as_ref().is_none_or(|b| b.tank_hp > 0.0)
    {
        if hl.motion.as_ref().is_none_or(|(h, _)| *h != pick.0) {
            hl.motion = Some((pick.0.clone(), motion_of(c, &pick.0)));
        }
        let motion = hl.motion.as_ref().map_or(Motion::Tracks, |m| m.1);
        let jump = arms.as_deref().and_then(MechArms::jump_state).map(|j| (j.phase, j.frac));
        now.push((0, HullNow { motion, at: t.pos, speed: t.speed, turn: 0.0, jump }, t.heading, t.turret_yaw));
    }
    // the Rats' that walk or hover, alive
    if let Some(f) = fleet.as_deref() {
        for v in f.vehs.iter().filter(|v| v.hit.alive()) {
            let Some(d) = f.defs.get(v.kind) else { continue };
            let motion = if d.hover {
                Motion::Hovers
            } else if let (Some(c), Some(h)) = (content.as_deref(), d.hull.as_deref())
                && motion_of(c, h) == Motion::Walks
            {
                Motion::Walks
            } else {
                continue;
            };
            // its Jump Jets' jump, as ours
            let jump = f.kit.jump_of(v.d.id).map(|j| (j.phase, j.frac));
            now.push((1 + v.d.id, HullNow { motion, at: v.d.pos, speed: v.d.vs, turn: 0.0, jump }, v.d.heading, v.turret_yaw));
        }
    }
    hl.ears.retain(|k, _| now.iter().any(|n| n.0 == *k));
    hl.want.clear();
    for (key, mut n, heading, yaw) in now {
        let (mut ear, last) = hl.ears.remove(&key).unwrap_or_default();
        // the torso's turn on its legs
        let rel = ang_diff(heading, yaw);
        if let Some(l) = last
            && dt > 0.0
        {
            n.turn = ang_diff(l, rel) / dt;
        }
        let o = hull_hear(&cfg.sound.hull, &mut ear, &n, dt);
        for k in o.shots {
            out.write(Sfx::at(k, n.at));
        }
        for (k, vol, pitch) in o.loops {
            hl.want.push((key, k, n.at, vol, pitch));
        }
        hl.ears.insert(key, (ear, Some(rel)));
    }
}

/// Out of play (the pause, the screens): no loop goes on.
fn quiet_hulls(mut hl: ResMut<HullLoops>) {
    hl.want.clear();
    hl.ears.clear();
}

/// Each frame: the loops wanted played from the camera's focus, as loud as a sound there would be ([`loudness`],
/// the master volume, none muted), at their pitch; the others stopped.
fn play_loops(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    time: Res<Time>,
    bank: Res<SfxBank>,
    hl: Res<HullLoops>,
    cams: Query<&RtsCamera>,
    mut playing: Query<(Entity, &HullLoop, Option<&mut AudioSink>)>,
) {
    let ear = cams.iter().next().map_or(Vec2::ZERO, |c| c.focus);
    let master = if bank.muted { 0.0 } else { cfg.sound.volume };
    // the proof's line (`RUSTLINE_SOUND_LOG`): every half second, the loops going on
    if std::env::var_os("RUSTLINE_SOUND_LOG").is_some() && (time.elapsed_secs() * 2.0).floor() != ((time.elapsed_secs() - time.delta_secs()) * 2.0).floor() {
        for &(key, kind, at, vol, pitch) in &hl.want {
            println!("rustline suono continuo {key}: {kind:?} a {:.2}, tono {pitch:.2}", loudness(&cfg.sound, Some(at), ear) * master * vol);
        }
    }
    let mut kept = Vec::new();
    for &(key, kind, at, vol, pitch) in &hl.want {
        let v = loudness(&cfg.sound, Some(at), ear) * master * vol;
        if let Some((e, _, sink)) = playing.iter_mut().find(|(_, l, _)| l.key == key && l.kind == kind) {
            if let Some(mut s) = sink {
                s.set_volume(Volume::Linear(v));
                s.set_speed(pitch.max(0.05));
            }
            kept.push(e);
        } else if v > 0.0
            && let Some((_, clip)) = bank.loops.iter().find(|(k, _)| *k == kind)
        {
            commands.spawn((
                HullLoop { key, kind },
                AudioPlayer::<SfxClip>(clip.clone()),
                PlaybackSettings::LOOP.with_volume(Volume::Linear(v)).with_speed(pitch.max(0.05)),
            ));
        }
    }
    for (e, _, _) in &playing {
        if !kept.contains(&e) {
            commands.entity(e).despawn();
        }
    }
}

/// How loud a sound at `at` is with the camera on `ear`, before the master volume (js `sfx`'s `v`): none past
/// `hear_m`, or when it would barely be heard (0.02).
pub fn loudness(cfg: &SoundCfg, at: Option<Vec2>, ear: Vec2) -> f32 {
    let v = at.map_or(1.0, |p| (1.0 - p.distance(ear) / cfg.hear_m).max(0.0));
    if v <= 0.02 { 0.0 } else { v }
}

/// The sound of a round (js weapon `snd`, `small` when it has none): a man's by his role, the coax's and the men
/// aboard a vehicle a machine gun's, a raider vehicle's a rifle's.
pub fn shot_sound(cfg: &SoundCfg, roles: &[RoleDef], inf: &Infantry, tr: &Tracer) -> SfxKind {
    let role = inf
        .squads
        .get(tr.by.0)
        .and_then(|q| q.soldiers.get(tr.by.1))
        .and_then(|m| roles.get(m.role));
    match role {
        Some(r) if cfg.mg_roles.contains(&r.id) => SfxKind::Mg,
        Some(r) if cfg.sniper_roles.contains(&r.id) => SfxKind::Sniper,
        Some(_) => SfxKind::Small,
        None if tr.side == Side::Player => SfxKind::Mg,
        None => SfxKind::Small,
    }
}

/// The sound of a burst `radius_m` wide.
pub fn blast_sound(cfg: &SoundCfg, b: &Blast) -> Option<SfxKind> {
    if b.pierce || b.radius_m >= cfg.boom_m {
        Some(SfxKind::Boom)
    } else if b.radius_m >= cfg.boom_small_m {
        Some(SfxKind::BoomS)
    } else {
        None
    }
}

/// A rendered sound.
#[derive(Asset, TypePath, Clone, Debug)]
pub struct SfxClip {
    /// Mono samples at [`RATE`].
    pub samples: Arc<[f32]>,
}

/// Plays an [`SfxClip`] once.
pub struct ClipDecoder {
    samples: Arc<[f32]>,
    pos: usize,
}

impl Iterator for ClipDecoder {
    type Item = bevy::audio::Sample;

    fn next(&mut self) -> Option<Self::Item> {
        let s = *self.samples.get(self.pos)?;
        self.pos += 1;
        Some(s as bevy::audio::Sample)
    }
}

impl Source for ClipDecoder {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.samples.len() - self.pos.min(self.samples.len()))
    }

    fn channels(&self) -> bevy::audio::ChannelCount {
        NonZero::<u16>::MIN
    }

    fn sample_rate(&self) -> bevy::audio::SampleRate {
        NonZero::new(RATE).expect("a rate above 0")
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(
            self.samples.len() as f64 / RATE as f64,
        ))
    }
}

impl Decodable for SfxClip {
    type Decoder = ClipDecoder;

    fn decoder(&self) -> Self::Decoder {
        ClipDecoder {
            samples: self.samples.clone(),
            pos: 0,
        }
    }
}

/// The rendered clips, and the mute (M).
#[derive(Resource, Default)]
pub struct SfxBank {
    clips: Vec<(SfxKind, Handle<SfxClip>)>,
    /// The hulls' loops.
    loops: Vec<(LoopKind, Handle<SfxClip>)>,
    /// M: no sound (js `setMuted`).
    pub muted: bool,
}

/// What the listeners saw last: the gun's shots, whether it was on line and loaded.
#[derive(Resource, Default)]
struct Heard {
    shots: Option<u32>,
    aligned: bool,
    ready: bool,
}

/// At start: every kind rendered, the JS's by its formulas, the hulls' and their loops by the config's voices.
fn render_bank(cfg: Res<GameConfig>, mut clips: ResMut<Assets<SfxClip>>, mut bank: ResMut<SfxBank>) {
    bank.clips = SfxKind::ALL
        .iter()
        .map(|&k| {
            (
                k,
                clips.add(SfxClip {
                    samples: render(k).into(),
                }),
            )
        })
        .collect();
    let h = &cfg.sound.hull;
    for k in SfxKind::HULL {
        bank.clips.push((k, clips.add(SfxClip { samples: render_hull(h, k).into() })));
    }
    bank.loops = LoopKind::ALL.iter().map(|&k| (k, clips.add(SfxClip { samples: render_loop(h, k).into() }))).collect();
}

/// The settings mute and unmute (interface v03: M is the big map).
fn toggle_mute(ui: Option<ResMut<super::interface::UiState>>, mut bank: ResMut<SfxBank>) {
    if ui.is_some_and(|mut u| std::mem::take(&mut u.want_mute)) {
        bank.muted = !bank.muted;
    }
}

/// Each fixed step, after the fire: a sound for each round fired in it (their tracers are a step old at most).
fn hear_rounds(
    cfg: Res<GameConfig>,
    battle: Option<Res<Battle>>,
    inf: Option<Res<Infantry>>,
    mut out: MessageWriter<Sfx>,
) {
    let (Some(b), Some(inf)) = (battle, inf) else {
        return;
    };
    for tr in b.tracers.iter().filter(|t| t.age == 0.0) {
        out.write(Sfx::at(
            shot_sound(&cfg.sound, &cfg.role, &inf, tr),
            tr.from.xz(),
        ));
    }
}

/// Each fixed step: a flashbang thrown through a door, a radio's click; gone off inside, a small boom (js garrison.js
/// `throwFlash`, `flashAt`: `sfx('radio')`, `sfx('boomS')`).
fn hear_flashbangs(bl: Option<ResMut<crate::systems::garrison::Buildings>>, mut out: MessageWriter<Sfx>) {
    let Some(mut bl) = bl else { return };
    for (at, off) in bl.bangs.drain(..) {
        out.write(Sfx::at(if off { SfxKind::BoomS } else { SfxKind::Radio }, at));
    }
}

/// Each frame: the gun's shot, on line, loaded (js hud.js: `lock`, `ready`), and the bursts.
fn hear_gun_and_blasts(
    cfg: Res<GameConfig>,
    tanks: Query<(&Tank, &Gun)>,
    lo: Option<Res<Loadout>>,
    mut blasts: MessageReader<Blast>,
    mut heard: ResMut<Heard>,
    mut out: MessageWriter<Sfx>,
) {
    if let Some((t, gun)) = tanks.iter().next() {
        if heard.shots.is_some_and(|n| gun.shots > n) {
            // the rocket launcher whooshes (js loadout.js:185), a gun booms
            let rocket = lo.as_ref().is_some_and(|l| fires_rockets(&l.weapon));
            out.write(Sfx::at(if rocket { SfxKind::Rpg } else { SfxKind::Cannon }, t.pos));
        }
        let ready = gun.reload <= 0.0;
        if t.aligned && !heard.aligned {
            out.write(Sfx::ui(SfxKind::Lock));
        }
        if ready && !heard.ready && heard.shots.is_some() {
            out.write(Sfx::ui(SfxKind::Ready));
        }
        *heard = Heard {
            shots: Some(gun.shots),
            aligned: t.aligned,
            ready,
        };
    }
    for b in blasts.read() {
        if let Some(k) = blast_sound(&cfg.sound, b) {
            out.write(Sfx::at(k, b.at.xz()));
        }
    }
}

/// The sounds of the falls since the last frame (`thuds`, where they struck): one crunch where the first struck (js
/// structs.js:407 and :1459), and a small boom when a storey came down on the one under it (structs.js:771).
pub fn fall_sounds(thuds: &[Vec3], storey: bool) -> Vec<Sfx> {
    let Some(at) = thuds.first().map(|p| p.xz()) else { return Vec::new() };
    let mut out = vec![Sfx::at(SfxKind::Crunch, at)];
    if storey {
        out.push(Sfx::at(SfxKind::BoomS, at));
    }
    out
}

/// What the fall listener saw last: storeys crushed, raiders run over.
#[derive(Resource, Default)]
struct FallsHeard {
    storeys: u32,
    crushed: u32,
    last_t: Option<f32>,
}

/// Each frame: the falls of the destruction (a crunch, a storey's boom and its jolt) and the raiders the tank ran
/// over (js unitstep.js:141).
fn hear_falls(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    d: Option<ResMut<Destruction>>,
    battle: Option<Res<Battle>>,
    tanks: Query<&Tank>,
    mut seen: ResMut<FallsHeard>,
    mut shake: ResMut<CamShake>,
    mut out: MessageWriter<Sfx>,
) {
    let tank = tanks.iter().next().map(|t| t.pos);
    if let Some(mut d) = d {
        let storeys = d.stats.storeys_crushed;
        let storey = storeys > seen.storeys;
        seen.storeys = storeys;
        if let (true, Some(at), Some(tank)) = (storey, d.thuds.first(), tank) {
            // js structs.js:772: a storey's fall jolts the camera near the tank
            let c = &cfg.camera_shake;
            shake.kick(c.shake_m * c.storey_k * (1.0 - at.xz().distance(tank) / c.storey_near_m).max(0.0));
        }
        let now = time.elapsed_secs();
        let sounds = fall_sounds(&d.thuds, storey);
        if !sounds.is_empty() && seen.last_t.is_none_or(|t| now - t >= cfg.sound.fall_gap_s) {
            seen.last_t = Some(now);
            for s in sounds {
                out.write(s);
            }
        }
        d.thuds.clear();
    }
    if let (Some(b), Some(tank)) = (battle, tank) {
        if b.crushed > seen.crushed {
            out.write(Sfx::at(SfxKind::Crunch, tank));
        }
        seen.crushed = b.crushed;
    }
}

/// The frame's sounds that are played and how loud (master volume in): the first `per_frame` heard, in the order
/// written; none when muted.
pub fn pick<'a>(
    cfg: &SoundCfg,
    muted: bool,
    sfx: impl IntoIterator<Item = &'a Sfx>,
    ear: Vec2,
) -> Vec<(SfxKind, f32)> {
    if muted {
        return Vec::new();
    }
    sfx.into_iter()
        .map(|s| (s.kind, loudness(cfg, s.at, ear) * cfg.volume))
        .filter(|&(_, v)| v > 0.0)
        .take(cfg.per_frame as usize)
        .collect()
}

/// Plays the frame's sounds ([`pick`]) from the camera's focus.
pub fn play(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    bank: Res<SfxBank>,
    cams: Query<&RtsCamera>,
    mut sfx: MessageReader<Sfx>,
) {
    let ear = cams.iter().next().map_or(Vec2::ZERO, |c| c.focus);
    for (kind, v) in pick(&cfg.sound, bank.muted, sfx.read(), ear) {
        if let Some((_, clip)) = bank.clips.iter().find(|(k, _)| *k == kind) {
            debug!("sound: {kind:?} at {v:.2}");
            if std::env::var_os("RUSTLINE_SOUND_LOG").is_some() {
                println!("rustline suono: {kind:?} a {v:.2}");
            }
            commands.spawn((
                AudioPlayer::<SfxClip>(clip.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::Linear(v)),
            ));
        }
    }
}

/// The sound: the clips, the listeners, the player.
pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<SfxClip>()
            .add_message::<Sfx>()
            .init_resource::<SfxBank>()
            .init_resource::<Heard>()
            .add_systems(Startup, render_bank)
            .add_systems(
                FixedUpdate,
                (hear_rounds, hear_flashbangs)
                    .run_if(crate::core::battle_runs)
                    .after(crate::systems::PlaySet::Combat)
                    .before(crate::systems::PlaySet::Shells),
            )
            .init_resource::<FallsHeard>()
            // the walking and flying hulls (the coordinator, 2026-12-24): the feet set down, the jets, the fans
            .add_message::<Footfall>()
            .init_resource::<HullLoops>()
            .add_systems(
                Update,
                (
                    toggle_mute,
                    (hear_gun_and_blasts, hear_falls, walker_footfalls, hear_footfalls, hear_hulls).chain().run_if(crate::core::battle_runs),
                    quiet_hulls.run_if(not(crate::core::battle_runs)),
                    play,
                    play_loops,
                )
                    .chain(),
            );
    }
}
