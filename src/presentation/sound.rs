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

use std::{num::NonZero, sync::Arc, time::Duration};

use bevy::{
    audio::{AddAudioSource, Decodable, Source, Volume},
    prelude::*,
};
use serde::Deserialize;

use crate::{
    config::GameConfig,
    presentation::camera::{CamShake, RtsCamera},
    systems::{
        Blast,
        combat::{Battle, Tracer},
        destruction::Destruction,
        gunnery::{Gun, fires_rockets},
        loadout::Loadout,
        infantry::{Infantry, RoleDef, Side},
        tank::Tank,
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

/// At start: every kind rendered.
fn render_bank(mut clips: ResMut<Assets<SfxClip>>, mut bank: ResMut<SfxBank>) {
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
            .add_systems(Update, (toggle_mute, (hear_gun_and_blasts, hear_falls).run_if(crate::core::battle_runs), play).chain());
    }
}
