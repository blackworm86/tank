//! The balance bench (production/piano-ia-bilanciamento.md, step 1): fights played again and again without a window,
//! on the fight's own rules ([`Battle::step`], the Horde's trades), each run on its own seed, and the tables of who
//! wins, how fast and at what cost. `rustline --banco <folder>` writes them; `config/banco.toml` says which fights.
//!
//! What it plays: every man fires his own gun; the bands see, think, move and lose heart as in the game; the Horde's
//! trades fire theirs (the flame and the bite land at once; the rockets, the mortar's bombs and the kamikaze's charge
//! fly over the flat field and burst as `crate::horde::fire::fly_rounds` bursts them, without craters or flames).
//! What it does not play yet, because it takes the whole world's schedule: our men's own trades (the medic's bag, the
//! sandbags, the nest, the grenade, the anti-tank man's rocket), our men's own search for cover (they stand where the
//! fight puts them), the vehicles and the tank's gun. A fight with the
//! tank has its coax only: the turret swings at its own speed to the raider the gunner would pick, and fires once it
//! is on him.
//!
//! The same file of values and the same seed give the same tables, byte for byte.

use std::{
    fmt::Write as _,
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use bevy::math::{Vec2, Vec3, Vec3Swizzles};
use serde::Deserialize;

pub mod run;
pub mod stage;

use crate::{
    config::GameConfig,
    content::data::Content,
    horde::{
        fire::{Volley, WKind},
        trades::{self, Ctx, Trade, Trades},
    },
    systems::{
        ai::{BandState, Contact, Part, Phase, Post, Why},
        armour::{ArmRules, DType},
        combat::{Battle, Notice, Rules, TargetId, own_take},
        infantry::{Infantry, OrderKind, Side, Soldier, Squad},
        jobs::{JOB_LEVELS, JobRules},
        pathing::{NavGrid, PathCfg},
        tank::{Ground, Tank},
    },
};

/// The height of the flat field's ground, metres ([`NavGrid::flat`]'s own).
const GROUND_M: f32 = 1.0;
/// The doctrine whose bands the bench makes: the Horde's own, no faction's.
const DOCTRINE: &str = "orda";
/// The coax's gunner looks all round.
const ALL_ROUND_DEG: f32 = 180.0;
/// The covers' names in the tables.
const COVER: [&str; 3] = ["nessuno", "leggero", "pesante"];

/// How a fight starts.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Both lines face each other `start_m` apart, the band already engaged on us.
    #[default]
    Stand,
    /// We hold our line; the band, at ease, walks its route through it from `start_m` away and must notice us.
    Hold,
    /// The band holds its place as a fort; our squad is ordered at it, firing as it goes.
    Assault,
}

impl Mode {
    /// Its name in the tables.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Stand => "fermi",
            Mode::Hold => "teniamo",
            Mode::Assault => "assaltiamo",
        }
    }
}

/// One fight of `config/banco.toml`, played against each band size of `foes_n`.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FightDef {
    /// Its name in the tables.
    pub id: String,
    /// Our men's roles, one squad (none: the tank alone).
    pub ours: Vec<String>,
    /// Their level in their Job, 0 Base to 3 Élite.
    #[serde(default)]
    pub rank: u32,
    /// The cover each of ours stands behind: 0 none, 1 light, 2 heavy.
    #[serde(default)]
    pub cover: u8,
    /// The same for the raiders (not when they walk at us, [`Mode::Hold`]).
    #[serde(default)]
    pub foe_cover: u8,
    /// Every raider of this trade; without it, the trades a band of `quality` has in the game.
    #[serde(default)]
    pub foe: Option<String>,
    /// The band's quality, 1 to 5: its morale, its doctrine and, without `foe`, its trades.
    pub quality: u8,
    /// The band's sizes, one row of the table each.
    pub foes_n: Vec<usize>,
    /// The distance between the two lines at the start, metres.
    pub start_m: f32,
    /// How it starts.
    #[serde(default)]
    pub mode: Mode,
    /// Our tank stands on our line and fires its coax.
    #[serde(default)]
    pub tank: bool,
    /// The tank's coax fires (false: it stands silent, a target only).
    #[serde(default = "yes")]
    pub coax: bool,
    /// Without `foe`, the band is a hunter wave's: `horde.hunter_rpg` of its men carry rockets
    /// ([`trades::hunters`]).
    #[serde(default)]
    pub hunters: bool,
    /// Above 0, the field round the band is strewn with blocks of light cover, about one every `scatter_m` metres
    /// each way (a jittered grid on the run's seed, none on a man): what a band fired on in the open can run to.
    #[serde(default)]
    pub scatter_m: f32,
    /// Each of our men's level, in the order of `ours`, in place of `rank` (the run's veterans and recruits).
    #[serde(default)]
    pub ranks: Vec<u32>,
    /// The band's trades, one a man, in place of `foe` and the doctrine's (a sector's camp, wave or ambush as the
    /// campaign makes it); `foes_n` is then their number.
    #[serde(default)]
    pub kinds: Vec<String>,
    /// The share of its integrity our tank has already lost when the fight starts.
    #[serde(default)]
    pub tank_hurt: f32,
    /// With the tank, its gun's rounds on the band, one id of `round.<id>` a round in the order they are fired (the
    /// rack the run has left): every `gun.reload_s` the gunner sends the next at the thickest knot of raiders he sees
    /// within `gun.range_m`, scattered as at rest, its burst on men the game's ([`crate::systems::combat::Battle::blast`]).
    /// Empty: the gun is silent.
    #[serde(default)]
    pub gun: Vec<String>,
}

fn yes() -> bool {
    true
}

/// `config/banco.toml`: how many times each fight is played and which fights.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BenchCfg {
    /// Times each fight is played, each on its own seed.
    pub runs: u32,
    /// The seed all the runs' seeds come from.
    pub seed: u64,
    /// Steps a second.
    pub step_hz: f32,
    /// A fight not over after this many seconds is a draw ("bloccato").
    pub max_s: f32,
    /// The flat field's side, metres.
    pub field_m: usize,
    /// Metres between two men of a line, and between two ranks.
    pub gap_m: f32,
    /// The raiders stand in ranks of this many.
    pub rank_n: usize,
    /// How high the cover in front of a man rises, metres: over `[pathing] cover_min_m`, under the eye.
    pub cover_h_m: f32,
    /// The duels' distances, metres.
    pub duel_m: Vec<f32>,
    /// The duels' covers, the same for both men: 0 none, 1 light, 2 heavy.
    pub duel_cover: Vec<u8>,
    /// The levels of ours the duels are played at.
    pub duel_ranks: Vec<u32>,
    /// The quality of the one-man band of a duel: its morale.
    pub duel_quality: u8,
    /// Our roles in the duels.
    pub ours: Vec<String>,
    /// The raiders' trades in the duels.
    pub foes: Vec<String>,
    /// The band's behaviour (production/piano-ia-bilanciamento.md, «IA»): the seconds a band fired on in the open has
    /// to go to ground (`riparo`), a trained band to send its manoeuvre (`aggira`), and how long an engaged band may
    /// stand without a man moving or a round fired before the fight counts as stalled (`stallo`).
    #[serde(default)]
    pub ai: AiWatch,
    /// The fights.
    #[serde(default)]
    pub fight: Vec<FightDef>,
    /// Our command vehicle against the Horde's armour, gun to gun ([`tank_duel`]).
    #[serde(default)]
    pub tank_duel: Vec<TankDuelDef>,
    /// The run simulated ([`run`]), if it is played.
    #[serde(default)]
    pub run: Option<run::RunCfg>,
    /// The stages the Horde plays whole ([`stage`]), if they are played.
    #[serde(default)]
    pub stage: Option<stage::StageCfg>,
    /// The balance's targets the tables are checked against (design/bilanciamento.md).
    #[serde(default)]
    pub target: Vec<TargetDef>,
}

/// One duel of `[[tank_duel]]`: our command vehicle on `hull` with its starting gun, against `n` of the Horde's
/// vehicles of `kind` (`unit.<kind>`), their hit points times `hp_k` (a warlord's, `campaign.warlord_hp`), `dist_m`
/// apart, each showing the other its front.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TankDuelDef {
    /// Its name in the tables.
    pub id: String,
    /// Our hull (`apc`, `light`, `mbt`).
    pub hull: String,
    /// The Horde's vehicle, how many, how much tougher than its kind.
    pub kind: String,
    /// See `kind`.
    pub n: usize,
    /// See `kind`.
    #[serde(default = "one")]
    pub hp_k: f32,
    /// Metres between us and them.
    pub dist_m: f32,
    /// Our round: a `round.<id>` of the gun's (`ap` the usual against armour).
    #[serde(default = "ap")]
    pub round: String,
}

fn one() -> f32 {
    1.0
}

fn ap() -> String {
    "ap".into()
}

/// How a `[[tank_duel]]` went over its runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TankDuel {
    /// Shares of the runs won (all of theirs destroyed), lost (ours destroyed), not over by `max_s`.
    pub won: f32,
    /// See `won`.
    pub lost: f32,
    /// See `won`.
    pub draw: f32,
    /// The mean seconds a run lasted, and the share of our hull lost.
    pub secs: f32,
    /// See `secs`.
    pub hull_lost: f32,
    /// Our rounds that hit, per vehicle of theirs destroyed (when one was).
    pub hits_per_kill: f32,
}

/// The seconds the band's behaviour is read in ([`BenchCfg::ai`]).
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AiWatch {
    /// A band fired on with most of its men in the open has this long to put most of them down or in cover.
    pub react_s: f32,
    /// A trained band (quality 3 or more) sends its manoeuvre to the flank within this long of its first contact.
    pub flank_s: f32,
    /// An engaged band with no man moving and no round fired for this long has stalled.
    pub stall_s: f32,
}

impl Default for AiWatch {
    fn default() -> Self {
        AiWatch { react_s: 3.0, flank_s: 40.0, stall_s: 20.0 }
    }
}

/// What a target reads off the tables.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    /// The band size at which a fight's score crosses one half ([`even`]).
    Pareggio,
    /// Our score, 0 to 1, against `foes` raiders.
    Punteggio,
    /// The mean seconds a fight against `foes` raiders lasts.
    Durata,
    /// The share of the fights against `foes` raiders still on at `max_s`.
    Bloccate,
    /// Our men dead, a fight against `foes` raiders.
    NostriCaduti,
    /// Raiders dead, a fight against `foes` raiders.
    PredoniCaduti,
    /// The share of its integrity our tank lost, a fight against `foes` raiders.
    CarroPerso,
    /// The best score of a type in its duels at `rank` and `cover`: one of ours (`ours`), or a trade of the Horde
    /// (`foe`, its score the one we do not make).
    Migliore,
    /// The worst score of a type in its duels (see `Migliore`).
    Peggiore,
    /// The Horde's rockets that destroy our command vehicle on `hull` (`apc`, `light`, `mbt`), all on its `face`
    /// (`fronte`, `fianco`, `retro`): its integrity over one rocket's share on that plate (`own_take`).
    Razzi,
    /// Of the runs where the band was fired on with most of its men in the open, the share where most of its living
    /// men were down (crouched), in cover or on their way to a cover cell within `ai.react_s`.
    Riparo,
    /// The share of the runs where the band sent a manoeuvre to the flank within `ai.flank_s` of its first contact.
    Aggira,
    /// The share of the runs where the band charged (the rabble's way: quality 1-2).
    Carica,
    /// The share of the runs where the engaged band stood, no man moving and no round fired, past `ai.stall_s`.
    Stallo,
    /// The share of a `[[tank_duel]]`'s runs we win (`duel`).
    Carri,
    /// The mean seconds a `[[tank_duel]]` lasts (`duel`).
    CarriDurata,
    /// Our hits per vehicle of theirs destroyed in a `[[tank_duel]]` (`duel`).
    CarriColpi,
    /// Our anti-tank man's rockets that destroy one of the Horde's vehicles of `vehicle`, all on its `face`
    /// ([`at_rockets`]).
    Anticarro,
    /// The run: the share of the runs entering `sector` (from 1) that leave it with the tank.
    CorsaPassa,
    /// The run: the share of the runs that pass sector `sector` for the middle player, the mean of the gunner at his
    /// best and of the gun silent on men; not measured where fewer than a tenth of either's runs enter the sector.
    CorsaMedia,
    /// The run: the median sector (from 1) a man of the first squad reaches `rank` (1-3) in.
    CorsaGrado,
    /// The run: how much less often sector `run.loss_at` is passed when it starts without our biggest squad.
    CorsaPerdita,
    /// The run: the share of the runs that pass sector `run.loss_at` with the tank alone, every squad lost.
    CorsaSoloCarro,
}

impl Measure {
    /// Its name in the tables.
    pub fn name(self) -> &'static str {
        match self {
            Measure::Pareggio => "pareggio (predoni)",
            Measure::Punteggio => "punteggio",
            Measure::Durata => "durata (s)",
            Measure::Bloccate => "bloccate",
            Measure::NostriCaduti => "nostri caduti",
            Measure::PredoniCaduti => "predoni caduti",
            Measure::CarroPerso => "carro perso",
            Measure::Migliore => "duello migliore",
            Measure::Peggiore => "duello peggiore",
            Measure::Razzi => "razzi",
            Measure::Riparo => "a terra o al riparo",
            Measure::Aggira => "aggira",
            Measure::Carica => "carica",
            Measure::Stallo => "stallo",
            Measure::Carri => "duello di carri vinto",
            Measure::CarriDurata => "duello di carri (s)",
            Measure::CarriColpi => "colpi per mezzo distrutto",
            Measure::Anticarro => "razzi dell'anticarro",
            Measure::CorsaPassa => "settore passato",
            Measure::CorsaMedia => "settore passato, giocatore medio",
            Measure::CorsaGrado => "settore del grado",
            Measure::CorsaPerdita => "settore passato, in meno",
            Measure::CorsaSoloCarro => "settore passato col solo carro",
        }
    }

    /// Whether it is a share, shown as a percentage.
    fn share(self) -> bool {
        matches!(
            self,
            Measure::Punteggio | Measure::Bloccate | Measure::CarroPerso | Measure::Migliore | Measure::Peggiore | Measure::Riparo | Measure::Aggira | Measure::Carica | Measure::Stallo | Measure::Carri | Measure::CorsaPassa | Measure::CorsaMedia | Measure::CorsaPerdita | Measure::CorsaSoloCarro
        )
    }
}

/// One target of the balance (design/bilanciamento.md): a measure of one row, one fight or one type's duels, and the
/// range it must fall in.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TargetDef {
    /// Its id in design/bilanciamento.md.
    pub id: String,
    /// What it says, in words.
    pub what: String,
    /// What it reads.
    pub measure: Measure,
    /// The fight (or duel) it reads, by its id; not for `migliore` and `peggiore`.
    #[serde(default)]
    pub fight: Option<String>,
    /// The fight's row, its band size; for the measures of one row.
    #[serde(default)]
    pub foes: Option<usize>,
    /// The type whose duels `migliore` and `peggiore` read: one of ours, or a trade of the Horde.
    #[serde(default)]
    pub ours: Option<String>,
    /// See `ours`.
    #[serde(default)]
    pub foe: Option<String>,
    /// The duels' level and cover for `migliore` and `peggiore`.
    #[serde(default)]
    pub rank: u32,
    /// See `rank`.
    #[serde(default)]
    pub cover: u8,
    /// The range, either end or both.
    #[serde(default)]
    pub min: Option<f32>,
    /// See `min`.
    #[serde(default)]
    pub max: Option<f32>,
    /// For `razzi`: the hull (`upgrades.toml [hull.<id>]`) and its face, `fronte`, `fianco` or `retro`.
    #[serde(default)]
    pub hull: Option<String>,
    /// See `hull`.
    #[serde(default)]
    pub face: Option<String>,
    /// The `[[tank_duel]]` it reads (`carri`, `carri_durata`, `carri_colpi`).
    #[serde(default)]
    pub duel: Option<String>,
    /// The Horde's vehicle (`unit.<id>`) an `anticarro` target reads, on its `face`.
    #[serde(default)]
    pub vehicle: Option<String>,
    /// The run's sector (from 1) a `corsa_passa` target reads.
    #[serde(default)]
    pub sector: Option<u8>,
}

/// The faces of our hull a `razzi` target names, in [`own_face`]'s order.
pub const FACES: [&str; 3] = ["fronte", "fianco", "retro"];

impl BenchCfg {
    /// Parses the text of a `banco.toml` and checks its numbers.
    ///
    /// ```
    /// let t = "runs = 2\nseed = 1\nstep_hz = 60.0\nmax_s = 30.0\nfield_m = 120\ngap_m = 3.0\nrank_n = 5\ncover_h_m = 1.2\n\
    ///          duel_m = [15.0]\nduel_cover = [0]\nduel_ranks = [0]\nduel_quality = 3\nours = [\"rifle\"]\nfoes = [\"r_rifle\"]\n";
    /// let b = rustline::bench::BenchCfg::parse(t).unwrap();
    /// assert_eq!((b.runs, b.fight.len()), (2, 0));
    /// assert!(rustline::bench::BenchCfg::parse(&t.replace("runs = 2", "runs = 0")).is_err());
    /// ```
    pub fn parse(text: &str) -> Result<Self, String> {
        let b: Self = toml::from_str(text).map_err(|e| format!("banco: {e}"))?;
        let bad = |what: &str| Err(format!("banco: {what}"));
        if b.runs == 0 {
            return bad("runs deve essere almeno 1");
        }
        if !(b.step_hz.is_finite() && b.step_hz >= 10.0) {
            return bad("step_hz deve essere almeno 10");
        }
        if !(b.max_s.is_finite() && b.max_s > 0.0) || !(b.gap_m.is_finite() && b.gap_m >= 1.0) || b.rank_n == 0 {
            return bad("max_s sopra 0, gap_m almeno 1, rank_n almeno 1");
        }
        if b.field_m < 60 {
            return bad("field_m deve essere almeno 60");
        }
        let lengths = || b.duel_m.iter().chain(b.fight.iter().map(|f| &f.start_m)).copied();
        if lengths().any(|d| !(d.is_finite() && d >= 2.0)) {
            return bad("le distanze devono essere almeno 2 m");
        }
        if lengths().fold(0.0, f32::max) + 40.0 > b.field_m as f32 {
            return bad("field_m deve superare di 40 m la distanza più lunga");
        }
        if b.duel_cover.iter().chain(b.fight.iter().flat_map(|f| [&f.cover, &f.foe_cover])).any(|c| *c > 2) {
            return bad("i ripari vanno da 0 a 2");
        }
        if b.duel_ranks.iter().chain(b.fight.iter().map(|f| &f.rank)).any(|r| *r > 3) {
            return bad("i gradi vanno da 0 a 3");
        }
        if !(1..=5).contains(&b.duel_quality) || b.fight.iter().any(|f| !(1..=5).contains(&f.quality)) {
            return bad("la qualità va da 1 a 5");
        }
        if b.fight.iter().any(|f| f.foes_n.is_empty() || f.foes_n.contains(&0) || (f.ours.is_empty() && !f.tank)) {
            return bad("ogni [[fight]] vuole foes_n (da 1 in su) e qualcuno dei nostri, o il carro");
        }
        if let Some(s) = &b.stage {
            s.check()?;
        }
        for t in &b.target {
            let what = |m: &str| Err(format!("banco: l'obiettivo {} {m}", t.id));
            if t.min.is_none() && t.max.is_none() {
                return what("vuole min, max o tutti e due");
            }
            if let (Some(a), Some(z)) = (t.min, t.max)
                && a > z
            {
                return what("ha min sopra max");
            }
            if matches!(t.measure, Measure::CorsaPassa | Measure::CorsaMedia | Measure::CorsaGrado | Measure::CorsaPerdita | Measure::CorsaSoloCarro) {
                if b.run.is_none() || t.fight.is_some() || (matches!(t.measure, Measure::CorsaPassa | Measure::CorsaMedia) && t.sector.is_none()) || (t.measure == Measure::CorsaGrado && !(1..=3).contains(&t.rank)) {
                    return what("legge la corsa: vuole [run], nessun fight; corsa_passa vuole sector, corsa_grado rank da 1 a 3");
                }
                continue;
            }
            if t.measure == Measure::Anticarro {
                if t.vehicle.is_none() || !t.face.as_deref().is_some_and(|f| FACES.contains(&f)) || t.fight.is_some() {
                    return what("anticarro vuole vehicle e face (fronte, fianco, retro), e nessun fight");
                }
                continue;
            }
            if matches!(t.measure, Measure::Carri | Measure::CarriDurata | Measure::CarriColpi) {
                if !t.duel.as_ref().is_some_and(|id| b.tank_duel.iter().any(|d| &d.id == id)) || t.fight.is_some() {
                    return what("legge un [[tank_duel]]: vuole duel, uno che c'è, e nessun fight");
                }
                continue;
            }
            if t.measure == Measure::Razzi {
                if t.hull.is_none() || !t.face.as_deref().is_some_and(|f| FACES.contains(&f)) || t.fight.is_some() {
                    return what("razzi vuole hull e face (fronte, fianco, retro), e nessun fight");
                }
                continue;
            }
            let by_type = matches!(t.measure, Measure::Migliore | Measure::Peggiore);
            if by_type && (t.ours.is_some() == t.foe.is_some() || t.fight.is_some()) {
                return what("legge i duelli di un tipo: vuole ours o foe, uno solo, e nessun fight");
            }
            if !by_type && t.fight.is_none() {
                return what("vuole fight");
            }
            if !by_type && t.measure != Measure::Pareggio && t.foes.is_none() {
                return what("legge una riga: vuole foes");
            }
        }
        Ok(b)
    }

    /// Reads the file at `path`.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("non riesco a leggere {}: {e}", path.display()))?;
        Self::parse(&text)
    }
}

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Every raider is dead.
    Won,
    /// The band fell back or broke with men still alive: our men hold the field.
    Repelled,
    /// Our men are all dead (and the tank, if it was there).
    Lost,
    /// Still on at `max_s`.
    Draw,
}

/// One run.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// How it ended.
    pub end: End,
    /// After how many seconds.
    pub secs: f32,
    /// Our men dead, the raiders dead.
    pub ours_lost: u32,
    /// See `ours_lost`.
    pub foes_lost: u32,
    /// The share of its integrity the tank lost (0 without one).
    pub tank_lost: f32,
    /// Rounds fired and rounds that hit, both sides.
    pub shots: u32,
    /// See `shots`.
    pub hits: u32,
    /// The band's behaviour ([`AiWatch`]): fired on in the open (`None` if never), and then down or in cover in time.
    pub ground: Option<bool>,
    /// It sent a manoeuvre to the flank in time.
    pub flanked: bool,
    /// It charged.
    pub charged: bool,
    /// It stalled.
    pub stalled: bool,
    /// Each of our men, in the order of `ours`: alive at the end, and the experience his hits and kills gave him.
    pub alive: Vec<bool>,
    /// See `alive`.
    pub xp: Vec<f32>,
    /// The gun's rounds fired, from the front of [`FightDef::gun`].
    pub gun_used: usize,
}

/// One row of a table: a fight against one band size, over all its runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    /// The fight's name, our men (their roles joined with `+`, `carro` for the tank), their level and cover.
    pub fight: String,
    /// See `fight`.
    pub ours: String,
    /// See `fight`.
    pub rank: u32,
    /// See `fight`.
    pub cover: u8,
    /// The raiders: their trade, or `q<quality>` for a band of the game's own trades; how many; their cover.
    pub foes: String,
    /// See `foes`.
    pub foes_n: usize,
    /// See `foes`.
    pub foe_cover: u8,
    /// The distance at the start, and how it starts.
    pub start_m: f32,
    /// See `start_m`.
    pub mode: Mode,
    /// Runs played, and how they ended.
    pub runs: u32,
    /// See `runs`.
    pub won: u32,
    /// See `runs`.
    pub repelled: u32,
    /// See `runs`.
    pub lost: u32,
    /// See `runs`.
    pub draw: u32,
    /// Means over the runs: seconds, our dead, their dead, the tank's integrity lost (a share).
    pub secs: f32,
    /// See `secs`.
    pub ours_lost: f32,
    /// See `secs`.
    pub foes_lost: f32,
    /// See `secs`.
    pub tank_lost: f32,
    /// Rounds that hit over rounds fired, both sides, all runs.
    pub hit_share: f32,
    /// The band's behaviour, in runs ([`Outcome`]): fired on in the open, and of those down or in cover in time.
    pub hit_open: u32,
    /// See `hit_open`.
    pub grounded: u32,
    /// Runs it flanked, charged, stalled.
    pub flanked: u32,
    /// See `flanked`.
    pub charged: u32,
    /// See `flanked`.
    pub stalled: u32,
}

impl Cell {
    /// Our score, 0 to 1: a fight won or a band driven off counts 1, a draw a half.
    pub fn score(&self) -> f32 {
        ((self.won + self.repelled) as f32 + 0.5 * self.draw as f32) / self.runs.max(1) as f32
    }
}

/// The tables of a bench run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// The duels, one man each side.
    pub duels: Vec<Cell>,
    /// The fights of `[[fight]]`.
    pub fights: Vec<Cell>,
    /// The Horde's rockets that destroy our command vehicle, by hull, on its front, side and rear (the hulls the
    /// targets name).
    pub rockets: Vec<(String, [f32; 3])>,
    /// The `[[tank_duel]]`s, by id.
    pub tank_duels: Vec<(String, TankDuel)>,
    /// Our anti-tank man's rockets that destroy each of the Horde's vehicles the targets name, on its front, side
    /// and rear ([`at_rockets`]).
    pub at_rockets: Vec<(String, [f32; 3])>,
    /// The run simulated, played three ways ([`run::Runs`]), when `[run]` is there.
    pub runs: Option<run::Runs>,
}

/// The band's behaviour watched over one run ([`AiWatch`]).
#[derive(Default)]
struct Watch {
    /// When it was first fired on with most of its men in the open.
    hit: Option<f32>,
    /// Most of its living men down, in cover or on their way to a cover cell within `react_s` of `hit`.
    ground: bool,
    /// Its first contact.
    contact: Option<f32>,
    flanked: bool,
    charged: bool,
    /// The last time a man of it moved or a round was fired, and the rounds fired then.
    busy: f32,
    shots: u32,
    stalled: bool,
}

impl Watch {
    /// Reads band `s` (the squad of the band) at time `t`, after the step.
    /// `flying`: a round of the trades (a rocket, a bomb, a bottle) is in the air: the band is not idle.
    fn step(&mut self, w: &AiWatch, pc: &PathCfg, b: &Battle, inf: &Infantry, s: usize, t: f32, flying: bool) {
        let Some(band) = b.bands.iter().find(|x| x.squad == s) else { return };
        let men: Vec<&Soldier> = inf.squads[s].soldiers.iter().filter(|m| m.alive()).collect();
        if men.is_empty() {
            return;
        }
        let half = |n: usize| 2 * n >= men.len();
        if self.hit.is_none() && band.hit_t > 0.0 && half(men.iter().filter(|m| m.cover == 0).count()) {
            self.hit = Some(t);
        }
        if let Some(h) = self.hit
            && !self.ground
            && t - h <= w.react_s
            && half(men.iter().filter(|m| m.cover > 0 || m.crouch || m.dest.is_some_and(|d| inf.nav.cell_at(d).is_some_and(|c| inf.nav.cover_at(c, None, pc) > 0))).count())
        {
            self.ground = true;
        }
        if band.state == BandState::Engaged {
            let c0 = *self.contact.get_or_insert(t);
            if band.plan.as_ref().is_some_and(|p| p.phase != Phase::Fix) && t - c0 <= w.flank_s {
                self.flanked = true;
            }
            if band.parts.iter().any(|p| *p == Part::Charge) {
                self.charged = true;
            }
            let moved = men.iter().any(|m| m.pos.distance(m.prev) > 1e-4);
            if moved || flying || b.shots != self.shots || self.busy == 0.0 {
                (self.busy, self.shots) = (t, b.shots);
            } else if t - self.busy > w.stall_s {
                self.stalled = true;
            }
        } else {
            (self.busy, self.shots) = (t, b.shots);
        }
    }
}

/// The flat field as the ground a tank stands on.
struct Field(f32);

impl Ground for Field {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        ((0.0..self.0).contains(&x) && (0.0..self.0).contains(&z)).then_some((GROUND_M, 0.0))
    }
}

/// A number mixed well (splitmix64).
fn mix(x: u64) -> u64 {
    let mut x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// The seed of run `i` of fight `id` against `n` raiders.
fn seed_of(base: u64, id: &str, n: usize, i: u32) -> u64 {
    let mut h = mix(base);
    for b in id.bytes() {
        h = mix(h ^ u64::from(b));
    }
    mix(mix(h ^ n as u64) ^ u64::from(i))
}

/// The bench over the game's values and data.
pub struct Bench<'a> {
    cfg: &'a GameConfig,
    content: &'a Content,
    bench: &'a BenchCfg,
    jobs: JobRules,
    trades: Trades,
    /// The plates' rules and the share of a burst near a hull it takes (`damage.splash_veh`), for the rounds' bursts.
    arm: ArmRules,
    splash_veh: f32,
    /// See [`Report::rockets`].
    rockets: Vec<(String, [f32; 3])>,
    /// See [`Report::tank_duels`].
    tank_duels: Vec<(String, TankDuel)>,
    /// See [`Report::at_rockets`].
    at_rockets: Vec<(String, [f32; 3])>,
    /// `horde.hunter_rpg` and `hunter_steady`, for the fights of hunters.
    hunter_rpg: f32,
    /// See `hunter_rpg`.
    hunter_steady: f32,
    /// The command vehicle's own ability, and its Unità medica's rules when it starts with one (the run's hull,
    /// [`Self::with_hull`]): the fights' tank stands still, so the MBT's Torretta Fortificata holds once 2 s are
    /// gone; the APC's men near it walk faster and are hit less; its Unità medica, on from the start, heals them
    /// and is switched on again as soon as it is ready.
    hull: Option<(crate::systems::hull_ability::HullAbility, Option<(crate::systems::active::ActiveRules, f32)>)>,
}

impl<'a> Bench<'a> {
    /// The bench with hull `id`'s own ability and starting Unità medica in its fights.
    pub fn with_hull(mut self, id: &str) -> Self {
        let ab = crate::systems::hull_ability::HullAbility::from_content(self.content, id);
        let starts = self.content.entry("hull", id).and_then(|e| e.fields.get("start")).and_then(|v| v.as_array()).is_some_and(|a| a.iter().any(|v| v.as_str() == Some("medbay")));
        let cd = self.content.entry("system", "medbay").and_then(|e| e.num("cooldown_s")).unwrap_or(0.0) as f32;
        let med = starts.then(|| (crate::systems::active::ActiveRules::from_content(self.content), cd));
        self.hull = Some((ab, med));
        self
    }

    /// The bench, once every role `bench` names is one of the game's and one it can play. Errors say which is not.
    pub fn new(cfg: &'a GameConfig, content: &'a Content, bench: &'a BenchCfg) -> Result<Self, String> {
        let role = |id: &str| cfg.role.iter().find(|r| r.id == id).ok_or_else(|| format!("banco: il ruolo «{id}» non è tra quelli del gioco"));
        for id in bench.ours.iter().chain(bench.fight.iter().flat_map(|f| f.ours.iter())) {
            let r = role(id)?;
            if r.id.starts_with("r_") || r.id == "dog" {
                return Err(format!("banco: «{id}» è dell'Orda, non dei nostri"));
            }
            if r.special {
                return Err(format!("banco: l'arma di «{id}» la spara il suo mestiere, che il banco non gioca ancora"));
            }
        }
        for id in bench.foes.iter().chain(bench.fight.iter().filter_map(|f| f.foe.as_ref())) {
            role(id)?;
            if Trade::of(content, id).is_none() {
                return Err(format!("banco: «{id}» non ha un'arma dell'Orda in data/"));
            }
        }
        let (arm, splash_veh) = (ArmRules::from_content(content), crate::horde::rule(content, "damage", "splash_veh"));
        let rockets = rockets(cfg, content, &arm, bench.target.iter().filter_map(|t| t.hull.clone()))?;
        let tank_duels = bench.tank_duel.iter().map(|d| tank_duel(cfg, content, &arm, d, bench.runs, bench.seed, bench.max_s).map(|o| (d.id.clone(), o))).collect::<Result<Vec<_>, String>>()?;
        let at_rockets = at_rockets(cfg, content, &arm, bench.target.iter().filter_map(|t| t.vehicle.clone()), bench.runs, bench.seed)?;
        let me = Self { cfg, content, bench, jobs: JobRules::from_content(content), trades: Trades::new(content, &cfg.role), arm, splash_veh, rockets, tank_duels, at_rockets, hunter_rpg: crate::horde::rule(content, "horde", "hunter_rpg"), hunter_steady: crate::horde::rule(content, "horde", "hunter_steady"), hull: None };
        // every target reads a fight there is, a row it has, a type the duels play
        let duels = me.duels();
        for t in &bench.target {
            let what = |m: String| Err(format!("banco: l'obiettivo {} {m}", t.id));
            if let Some(id) = &t.fight {
                let Some(f) = bench.fight.iter().chain(duels.iter()).find(|f| &f.id == id) else { return what(format!("legge «{id}», che non è né un [[fight]] né un duello")) };
                if let Some(n) = t.foes
                    && !f.foes_n.contains(&n)
                {
                    return what(format!("legge la riga da {n} predoni, che «{id}» non ha"));
                }
            }
            if let Some(o) = &t.ours
                && !bench.ours.contains(o)
            {
                return what(format!("legge i duelli di «{o}», che non è tra gli ours dei duelli"));
            }
            if let Some(o) = &t.foe
                && !bench.foes.contains(o)
            {
                return what(format!("legge i duelli di «{o}», che non è tra i foes dei duelli"));
            }
            if matches!(t.measure, Measure::Migliore | Measure::Peggiore) && (!bench.duel_ranks.contains(&t.rank) || !bench.duel_cover.contains(&t.cover)) {
                return what(format!("legge i duelli di grado {} e riparo {}, che i duelli non giocano", t.rank, t.cover));
            }
        }
        Ok(me)
    }

    fn role(&self, id: &str) -> usize {
        self.cfg.role.iter().position(|r| r.id == id).unwrap_or(0)
    }

    /// The duels of `config/banco.toml` as fights: each of `ours` against each of `foes`, at each distance, cover and
    /// level.
    pub fn duels(&self) -> Vec<FightDef> {
        let b = self.bench;
        let mut out = Vec::new();
        for &rank in &b.duel_ranks {
            for &cover in &b.duel_cover {
                for &d in &b.duel_m {
                    for ours in &b.ours {
                        for foe in &b.foes {
                            out.push(FightDef {
                                id: format!("duello {ours} g{rank} r{cover} {foe} {d:.0}m"),
                                ours: vec![ours.clone()],
                                rank,
                                cover,
                                foe_cover: cover,
                                foe: Some(foe.clone()),
                                quality: b.duel_quality,
                                foes_n: vec![1],
                                start_m: d,
                                mode: Mode::Stand,
                                tank: false,
                                coax: true,
                                hunters: false,
                                scatter_m: 0.0,
                                ..Default::default()
                            });
                        }
                    }
                }
            }
        }
        out
    }

    /// The field of fight `f` against `n` raiders: our squad (if any) and the band, the fight seeded with `seed`,
    /// the tank on our line or parked far off. Returns our squad's index and the band's.
    fn stage(&self, f: &FightDef, n: usize, seed: u64) -> Option<(Infantry, Battle, Tank, Option<usize>, usize)> {
        let (cfg, b) = (self.cfg, self.bench);
        let side = b.field_m as f32;
        let mid = (side / 2.0).floor() + 0.5;
        let cell = |p: Vec2| Vec2::new(p.x.floor() + 0.5, p.y.floor() + 0.5);
        let (our_z, foe_z) = (mid - f.start_m / 2.0, mid + f.start_m / 2.0);
        let in_line = |i: usize, k: usize| (i as f32 - (k as f32 - 1.0) / 2.0) * b.gap_m;
        let mut nav = NavGrid::flat(b.field_m, 1.0);
        // ours: one line facing +z, each behind his cover
        let k = f.ours.len();
        let j = &self.jobs;
        let mut ours = Vec::with_capacity(k);
        for (i, id) in f.ours.iter().enumerate() {
            let pos = cell(Vec2::new(mid + in_line(i, k), our_z));
            let mut m = Soldier::new(self.role(id), pos, GROUND_M, 0.0, cfg.infantry.hp);
            let rank = f.ranks.get(i).copied().unwrap_or(f.rank);
            m.job.rank = rank;
            m.max_hp = cfg.infantry.hp * j.rank_k(id, rank, j.rank_hp);
            m.hp = m.max_hp;
            // his level's bonuses, as the trades' step gives them each step (crate::systems::jobs)
            (m.job.speed_b, m.job.acc_b) = (j.rank_k(id, rank, j.rank_speed) - 1.0, j.rank_k(id, rank, j.rank_acc) - 1.0);
            m.job.rate_b = if j.stage(id) == Some(0) { 0.0 } else { (rank as f32 * j.rank_rate).min(0.9) };
            if f.cover > 0 {
                nav.stamp(pos + Vec2::Y, Vec2::ONE, 0.0, b.cover_h_m, f.cover);
            }
            ours.push(m);
        }
        // the raiders: ranks of `rank_n` facing -z, the first rank nearest us
        let kinds: Vec<&str> = match &f.foe {
            _ if !f.kinds.is_empty() => f.kinds.iter().map(String::as_str).collect(),
            Some(id) => vec![id.as_str(); n],
            None => {
                let mut s = mix(seed) | 1;
                let mut roll = || {
                    s ^= s << 13;
                    s ^= s >> 7;
                    s ^= s << 17;
                    (s >> 40) as f32 / (1u64 << 24) as f32
                };
                let mut k = trades::squad_kinds(f.quality, DOCTRINE, n, &mut roll);
                if f.hunters {
                    trades::hunters(&mut k, self.hunter_rpg);
                }
                k
            }
        };
        let n = kinds.len();
        let rifle = self.role("r_rifle");
        let mut foes = Vec::with_capacity(n);
        for i in 0..n {
            let (row, col) = (i / b.rank_n, i % b.rank_n);
            let in_row = b.rank_n.min(n - row * b.rank_n);
            let pos = cell(Vec2::new(mid + in_line(col, in_row), foe_z + row as f32 * b.gap_m));
            if f.foe_cover > 0 && f.mode != Mode::Hold {
                nav.stamp(pos - Vec2::Y, Vec2::ONE, 0.0, b.cover_h_m, f.foe_cover);
            }
            foes.push(Soldier::new(rifle, pos, GROUND_M, std::f32::consts::PI, cfg.enemy.hp));
        }
        if f.scatter_m > 0.0 {
            // light cover strewn from midway between the lines to past the band's back, a block in each square of
            // the grid at a place the seed picks, none where a man stands
            let mut r = mix(seed ^ 0x5ca7);
            let mut roll = || {
                r = mix(r);
                (r >> 40) as f32 / (1u64 << 24) as f32
            };
            let step = f.scatter_m.max(2.0);
            let taken: Vec<Vec2> = foes.iter().map(|m| m.pos).collect();
            let (z0, z1) = ((our_z + foe_z) / 2.0, foe_z + (n / b.rank_n.max(1)) as f32 * b.gap_m + 2.0 * step);
            let mut z = z0;
            while z < z1.min(side - 2.0) {
                let mut x = 2.0;
                while x < side - 2.0 {
                    let p = cell(Vec2::new(x + roll() * step, z + roll() * step));
                    if taken.iter().all(|t| t.distance(p) > 1.5) && p.y < side - 1.0 && p.x < side - 1.0 {
                        nav.stamp(p, Vec2::ONE, 0.0, b.cover_h_m, 1);
                    }
                    x += step;
                }
                z += step;
            }
        }
        let (our_at, foe_at) = (cell(Vec2::new(mid, our_z)), cell(Vec2::new(mid, foe_z)));
        let mut squads = Vec::new();
        let our_s = (!ours.is_empty()).then(|| {
            let mut q = Squad::new(Side::Player, ours);
            (q.name, q.num) = ("Squadra 1".into(), 1);
            squads.push(q);
            0
        });
        let mut q = Squad::new(Side::Raider, foes);
        q.name = "Predoni".into();
        squads.push(q);
        let band_s = squads.len() - 1;
        let mut inf = Infantry { squads, nav, selected: None, links: Default::default() };
        trades::assign(&cfg.role, &mut inf, band_s, &kinds);
        let mut battle = Battle::new(&cfg.combat, seed);
        battle.tank_hp = battle.tank_max * (1.0 - f.tank_hurt.clamp(0.0, 1.0));
        let mut tank = Tank::spawn(&cfg.tank, &Field(side), side)?;
        (tank.y, tank.speed, tank.heading, tank.turret_yaw) = (GROUND_M, 0.0, 0.0, 0.0);
        // on our line's left, or in the field's corner where nobody sees or hears it
        tank.pos = if f.tank {
            let left = if k > 0 { in_line(0, k) - b.gap_m - cfg.tank.half_width_m } else { 0.0 };
            cell(Vec2::new(mid + left, our_z))
        } else {
            Vec2::splat(cfg.tank.half_length_m + 2.0)
        };
        let wps = match f.mode {
            Mode::Hold => vec![our_at],
            _ => vec![foe_at],
        };
        battle.add_band(&cfg.ai, band_s, n, f.quality, wps);
        if f.hunters {
            let k = battle.bands.len() - 1;
            battle.bands[k].steady = self.hunter_steady;
        }
        let band = &mut battle.bands[0];
        match f.mode {
            Mode::Stand => {
                band.state = BandState::Engaged;
                band.contact = Some(Contact { at: our_at, err_m: 0.0, t: 0.0, seen: true, why: Why::Order });
                let target = our_s.map_or(TargetId::Tank, TargetId::Squad);
                band.notice.push(Notice { target, m: 100.0, rate: 0.0, rate_t: 0.0, from: None, at: our_at });
            }
            Mode::Hold => band.post = Post::Free,
            Mode::Assault => {
                band.post = Post::Fort;
                if let Some(s) = our_s {
                    inf.order_on_grid(s, OrderKind::Assault, foe_at, Some(Vec2::Y), &cfg.infantry, &cfg.pathing);
                }
            }
        }
        Some((inf, battle, tank, our_s, band_s))
    }

    /// Plays fight `f` against `n` raiders once, on `seed`.
    pub fn play(&self, f: &FightDef, n: usize, seed: u64) -> Outcome {
        let (cfg, bench) = (self.cfg, self.bench);
        let none = Outcome { end: End::Draw, secs: 0.0, ours_lost: 0, foes_lost: 0, tank_lost: 0.0, shots: 0, hits: 0, ground: None, flanked: false, charged: false, stalled: false, alive: Vec::new(), xp: Vec::new(), gun_used: 0 };
        let Some((mut inf, mut b, mut tank, our_s, band_s)) = self.stage(f, n, seed) else { return none };
        let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
        let ctx = Ctx { ai: &cfg.ai, pc: &cfg.pathing, fx: &cfg.fx, eye_m: cfg.combat.eye_m, tank_half_w: cfg.tank.half_width_m, map: None, clear_end: cfg.infantry.garrison.rocket_clear_end, combat: &cfg.combat };
        let mut tr = self.trades.clone();
        let mut volley = Volley::default();
        let dt = 1.0 / bench.step_hz;
        let alive = |inf: &Infantry, s: usize| inf.squads[s].soldiers.iter().filter(|m| m.alive()).count() as u32;
        let (ours_n, foes_n) = (our_s.map_or(0, |s| alive(&inf, s)), alive(&inf, band_s));
        let mut t = 0.0;
        let mut watch = Watch::default();
        let mut xp = vec![0.0f32; f.ours.len()];
        let (mut gun_used, mut gun_t) = (0usize, 0.0f32);
        let mut gun_rng = mix(seed ^ 0x6a7);
        // the director's trial (no round limit): the factory gun's reload times its `free_reload_k`, as in the game
        let gun_reload = cfg.gun.reload_s
            * if cfg.gun.counted() { 1.0 } else { self.content.entry("weapon", crate::systems::hull::CONFIG_WEAPON).and_then(|e| e.num("free_reload_k")).map_or(1.0, |k| k as f32) };
        // the hull's own ability (the tank stands still: long enough for the Torretta Fortificata) and its Unità medica
        let mut med = self.hull.as_ref().and_then(|h| h.1.clone()).map(|(rules, cd)| {
            let mut a = crate::systems::active::Actives::default();
            (a.rules, a.medbay_on) = (rules, true);
            (a, cd)
        });
        if let Some((ab, _)) = &self.hull {
            b.hull_aid = ab.aid(tank.pos, f32::MAX);
            for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player) {
                for m in q.soldiers.iter_mut() {
                    m.hull_k = crate::systems::hull_ability::within_k(b.hull_aid.march, m.pos);
                }
            }
        }
        let end = loop {
            if self.hull.is_some() {
                let march = b.hull_aid.march;
                for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player) {
                    for m in q.soldiers.iter_mut() {
                        m.hull_k = crate::systems::hull_ability::within_k(march, m.pos);
                    }
                }
            }
            if let Some((a, cd)) = med.as_mut() {
                a.t += dt;
                if !a.medbay_on && a.wait("medbay") <= 0.0 {
                    a.medbay_on = true;
                }
                let mut men: Vec<(Vec2, &mut f32, f32)> = inf.squads.iter_mut().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter_mut()).map(|m| (m.pos, &mut m.hp, m.max_hp)).collect();
                a.medbay_step(tank.pos, &mut men, dt, *cd);
            }
            inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| GROUND_M, dt);
            // the gunner: the turret swings at its own speed to the raider he would pick, and the coax fires once on him
            let mut coax = None;
            if f.tank && f.coax {
                let pick = b.coax_target(&r, &inf, &tank, ALL_ROUND_DEG);
                tank.aim_turret(&cfg.tank, pick, dt);
                coax = pick.filter(|_| tank.aligned);
            }
            b.step(&r, &mut inf, &tank, coax, dt);
            // the gun on the band: the next round of the rack at the thickest knot of raiders in sight
            gun_t -= dt;
            // the director's trial (no round limit): the rack's kinds again and again, only the reload between them
            let free = !cfg.gun.counted();
            if f.tank && b.tank_hp > 0.0 && gun_t <= 0.0 && !f.gun.is_empty() && (free || gun_used < f.gun.len()) {
                gun_t = self.fire_gun(&mut b, &mut inf, &tank, band_s, &f.gun[gun_used % f.gun.len()], &mut gun_rng).map_or(0.5, |()| {
                    gun_used += 1;
                    gun_reload
                });
            }
            trades::step(&mut tr, &ctx, &mut b, &mut inf, f.tank.then_some(&tank), &mut volley, None, dt);
            self.fly(&mut volley, &mut b, &mut inf, f.tank.then_some(&tank), dt);
            t += dt;
            watch.step(&bench.ai, &cfg.pathing, &b, &inf, band_s, t, !volley.rounds.is_empty());
            // our men's experience, as the trades' step gives it (crate::systems::jobs): a hit, and a kill on top
            for h in b.xp.drain(..) {
                if Some(h.by.0) != our_s || h.by.1 >= xp.len() {
                    continue;
                }
                let (kind, rank) = (f.ours[h.by.1].as_str(), f.ranks.get(h.by.1).copied().unwrap_or(f.rank));
                xp[h.by.1] += self.jobs.xp_hit * self.jobs.xp_factor(kind, rank, h.foe_hp, false) + if h.kill { self.jobs.kill_xp(kind, rank, h.foe_hp, false) } else { 0.0 };
            }
            if t >= bench.max_s {
                break End::Draw;
            }
            // a round still in the air (a kamikaze's charge going off as he falls) lands before the fight is told
            if !volley.rounds.is_empty() {
                continue;
            }
            // our men all dead is a fight lost, even when the last raider fell with them (a kamikaze's trade)
            if our_s.map_or(0, |s| alive(&inf, s)) == 0 && !(f.tank && b.tank_hp > 0.0) {
                break End::Lost;
            }
            if alive(&inf, band_s) == 0 {
                break End::Won;
            }
            if b.bands.iter().all(|x| x.routed || x.state == BandState::Retreating) {
                break End::Repelled;
            }
        };
        Outcome {
            end,
            secs: t,
            ours_lost: ours_n - our_s.map_or(0, |s| alive(&inf, s)),
            foes_lost: foes_n - alive(&inf, band_s),
            tank_lost: if f.tank { 1.0 - (b.tank_hp / b.tank_max.max(1e-3)).clamp(0.0, 1.0) } else { 0.0 },
            shots: b.shots,
            hits: b.hits,
            ground: watch.hit.map(|_| watch.ground),
            flanked: watch.flanked,
            charged: watch.charged,
            stalled: watch.stalled,
            alive: our_s.map_or_else(Vec::new, |s| inf.squads[s].soldiers.iter().map(|m| m.alive()).collect()),
            xp,
            gun_used,
        }
    }

    /// One round of kind `kind` from our tank's gun at the thickest knot of the band's living raiders in sight within
    /// `gun.range_m` (the raider with most others within the round's reach on men), scattered as `Gun::try_fire` at
    /// rest, its burst on the raiders round where it lands as the game's (`src/systems/mod.rs`: `men_reach_m` of its
    /// charge, `gun.damage` × `damage_k` × `inf_k`). `None`: nobody to fire at, or a kind the gun does not load.
    fn fire_gun(&self, b: &mut Battle, inf: &mut Infantry, tank: &Tank, band_s: usize, kind: &str, rng: &mut u64) -> Option<()> {
        let cfg = self.cfg;
        let def = cfg.shell.iter().find(|d| d.id == kind)?;
        let gun = &cfg.gun;
        let kg = def.kg(gun.calibre_mm, cfg.damage.charge_shell_k);
        let reach = crate::world::damage::men_reach_m(&cfg.damage, kg, def.frag);
        let eye = Vec3::new(tank.pos.x, tank.y + cfg.combat.eye_m + 1.0, tank.pos.y);
        let men: Vec<Vec2> = inf.squads[band_s].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
        let seen: Vec<Vec2> = men
            .iter()
            .copied()
            .filter(|p| p.distance(tank.pos) <= gun.range_m && crate::systems::combat::sees(&inf.nav, eye, Vec3::new(p.x, GROUND_M + 1.0, p.y)))
            .collect();
        let aim = seen.iter().copied().max_by_key(|p| men.iter().filter(|q| q.distance(*p) <= reach).count())?;
        let mut roll = || {
            *rng = mix(*rng);
            (*rng >> 40) as f32 / (1u64 << 24) as f32
        };
        let dist = aim.distance(tank.pos);
        let r = gun.spread_min * gun.spread_k * dist;
        let (a, rr) = (roll() * std::f32::consts::TAU, roll().sqrt());
        let k = gun.spread_long.sqrt();
        let (along, across) = (a.cos() * rr * r * k, a.sin() * rr * r / k);
        let u = (aim - tank.pos).normalize_or(Vec2::Y);
        let at = aim + u * along + u.perp() * across;
        b.blast(&cfg.ai, inf, Vec3::new(at.x, GROUND_M, at.y), reach, gun.damage * def.damage_k * def.inf_k, tank.pos);
        Some(())
    }

    /// The Horde's rounds in the air flown one step over the flat field: each bursts on the ground or a cover block,
    /// on our tank or on one of our men, as `crate::horde::fire::fly_rounds` bursts them on the voxels (the man struck
    /// takes the round, the blast hurts our men round it, our tank by the face it took or by its share of a burst
    /// near); no craters, flames, effects, cage or hull-down. The vehicles' bottles and rings are not the trades'.
    fn fly(&self, volley: &mut Volley, b: &mut Battle, inf: &mut Infantry, tank: Option<&Tank>, dt: f32) {
        let (cfg, cc) = (self.cfg, &self.cfg.combat);
        let tank_rad = cfg.tank.half_length_m;
        let side = self.bench.field_m as f32;
        let mut bursts: Vec<(Vec3, crate::horde::fire::Round, bool, Option<(usize, usize)>)> = Vec::new();
        let nav = &inf.nav;
        let mut rounds = std::mem::take(&mut volley.rounds);
        rounds.retain_mut(|r| {
            let n = (r.vel.length() * dt / 0.2).ceil().max(1.0) as usize;
            let h = dt / n as f32;
            for _ in 0..n {
                r.vel.y -= r.g * h;
                r.pos += r.vel * h;
                let p = r.pos;
                if p.x < 0.0 || p.z < 0.0 || p.x > side || p.z > side || p.y < -2.0 {
                    return false;
                }
                // the ground, or a cover block, under it
                if nav.cell_at(p.xz()).is_some_and(|c| p.y < nav.top[c.x as usize + nav.n[0] * c.y as usize]) {
                    bursts.push((p - r.vel * h * 0.5, *r, false, None));
                    return false;
                }
                // a lobbed round meets nobody on its way up
                if r.kind == WKind::Mortar && r.vel.y > 0.0 {
                    continue;
                }
                if let Some(t) = tank
                    && b.tank_hp > 0.0
                    && t.pos.distance_squared(p.xz()) < tank_rad * tank_rad
                    && p.y > t.y - 0.2
                    && p.y < t.y + 2.8
                {
                    bursts.push((p, *r, true, None));
                    return false;
                }
                if let Some(m) = inf.struck_at_but(p, &cfg.infantry, Some(Side::Raider)) {
                    bursts.push((p, *r, false, Some(m)));
                    return false;
                }
            }
            r.life -= dt;
            r.life > 0.0
        });
        volley.rounds = rounds;
        volley.throws.clear();
        volley.rings.clear();
        for (at, r, on_tank, man) in bursts {
            if let Some((ms, mi)) = man {
                b.strike_man(&cfg.ai, inf, ms, mi, r.damage, r.origin.xz());
            }
            let reach = r.blast * cc.blast_k;
            b.blast_side(&cfg.ai, inf, Side::Player, at, reach, r.damage * cc.he_inf_k, r.origin.xz());
            if let Some(t) = tank
                && b.tank_hp > 0.0
            {
                let (dt, pen) = match r.kind {
                    _ if !on_tank => (DType::He, self.arm.pen_he),
                    WKind::Rocket => (DType::Heat, self.arm.pen_heat),
                    _ => (DType::He, self.arm.pen_he),
                };
                let k = own_take(cc, &self.arm, t.pos, t.heading, r.origin.xz(), dt, pen) * self.arm.dk(dt);
                let lost = if on_tank {
                    r.damage * k
                } else {
                    let (d, reach2) = (Vec3::new(t.pos.x, t.y + 0.9, t.pos.y).distance(at), reach + tank_rad * 0.6);
                    if d < reach2 { r.damage * (1.0 - d / reach2) * self.splash_veh * k } else { 0.0 }
                };
                let lost = b.hurt_tank(lost);
                b.hit_tank_from(r.origin.xz(), lost);
            }
        }
    }

    /// Fight `f` against `n` raiders, played `runs` times.
    pub fn cell(&self, f: &FightDef, n: usize) -> Cell {
        let runs = self.bench.runs;
        let mut c = Cell {
            fight: f.id.clone(),
            ours: match (f.ours.is_empty(), f.tank) {
                (true, _) => "carro".into(),
                (false, true) => format!("carro+{}", f.ours.join("+")),
                (false, false) => f.ours.join("+"),
            },
            rank: f.rank,
            cover: f.cover,
            foes: f.foe.clone().unwrap_or_else(|| format!("q{}", f.quality)),
            foes_n: n,
            foe_cover: f.foe_cover,
            start_m: f.start_m,
            mode: f.mode,
            runs,
            won: 0,
            repelled: 0,
            lost: 0,
            draw: 0,
            secs: 0.0,
            ours_lost: 0.0,
            foes_lost: 0.0,
            tank_lost: 0.0,
            hit_share: 0.0,
            hit_open: 0,
            grounded: 0,
            flanked: 0,
            charged: 0,
            stalled: 0,
        };
        let (mut shots, mut hits) = (0u64, 0u64);
        for i in 0..runs {
            let o = self.play(f, n, seed_of(self.bench.seed, &f.id, n, i));
            match o.end {
                End::Won => c.won += 1,
                End::Repelled => c.repelled += 1,
                End::Lost => c.lost += 1,
                End::Draw => c.draw += 1,
            }
            c.secs += o.secs;
            c.ours_lost += o.ours_lost as f32;
            c.foes_lost += o.foes_lost as f32;
            c.tank_lost += o.tank_lost;
            shots += u64::from(o.shots);
            hits += u64::from(o.hits);
            c.hit_open += u32::from(o.ground.is_some());
            c.grounded += u32::from(o.ground == Some(true));
            c.flanked += u32::from(o.flanked);
            c.charged += u32::from(o.charged);
            c.stalled += u32::from(o.stalled);
        }
        let k = runs.max(1) as f32;
        (c.secs, c.ours_lost, c.foes_lost, c.tank_lost) = (c.secs / k, c.ours_lost / k, c.foes_lost / k, c.tank_lost / k);
        c.hit_share = hits as f32 / shots.max(1) as f32;
        c
    }

    /// Every row of `fights`, each fight against each of its band sizes, on all the machine's cores; the rows in the
    /// order of `fights`.
    pub fn cells(&self, fights: &[FightDef]) -> Vec<Cell> {
        let jobs: Vec<(&FightDef, usize)> = fights.iter().flat_map(|f| f.foes_n.iter().map(move |&n| (f, n))).collect();
        let out: Mutex<Vec<Option<Cell>>> = Mutex::new(vec![None; jobs.len()]);
        let next = AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(jobs.len().max(1));
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&(f, n)) = jobs.get(i) else { break };
                        let c = self.cell(f, n);
                        if let Ok(mut o) = out.lock() {
                            o[i] = Some(c);
                        }
                    }
                });
            }
        });
        out.into_inner().unwrap_or_default().into_iter().flatten().collect()
    }

    /// The duels and the fights of `config/banco.toml`.
    pub fn run(&self) -> Report {
        Report { duels: self.cells(&self.duels()), fights: self.cells(&self.bench.fight), rockets: self.rockets.clone(), tank_duels: self.tank_duels.clone(), at_rockets: self.at_rockets.clone(), runs: self.runs() }
    }

    /// The run of `[run]` played four ways (as it comes, the gun silent, losing a squad, losing all of them) on a bench over the
    /// config with `run.hull` applied; `None` without `[run]` or with a hull not in `data/`.
    pub fn runs(&self) -> Option<run::Runs> {
        let rc = self.bench.run.as_ref()?;
        let mut cfg = self.cfg.clone();
        crate::systems::hull::apply(&mut cfg, self.content, &rc.hull).ok()?;
        let mut file = self.bench.clone();
        (file.tank_duel, file.target) = (Vec::new(), Vec::new());
        let b = Bench::new(&cfg, self.content, &file).ok()?.with_hull(&rc.hull);
        let seed = self.bench.seed;
        let play = |loss, gun| run::play_runs(&b, self.content, rc, seed, loss, gun);
        Some(run::Runs { base: play(run::Loss::None, true), no_gun: play(run::Loss::None, false), one: play(run::Loss::One, true), all: play(run::Loss::All, true), loss_at: rc.loss_at })
    }

    /// What each target of `config/banco.toml` reads off `rep`, and whether it is in its range.
    pub fn checks(&self, rep: &Report) -> Vec<Check> {
        self.bench.target.iter().map(|t| check(t, rep)).collect()
    }

    /// The targets as Markdown: green or red, the value read and the range.
    pub fn targets_md(&self, rep: &Report) -> String {
        let checks = self.checks(rep);
        let ok = checks.iter().filter(|c| c.ok).count();
        let mut s = String::new();
        let _ = writeln!(s, "# Banco di prova: obiettivi\n");
        let _ = writeln!(s, "Gli obiettivi di `design/bilanciamento.md` che il banco misura, letti da queste tabelle ({} partite per riga, seme {}; errore di circa {:.0} punti).\n", self.bench.runs, self.bench.seed, 98.0 / (self.bench.runs as f32).sqrt());
        let _ = writeln!(s, "**{ok} verdi, {} rossi su {}.**\n", checks.len() - ok, checks.len());
        let _ = writeln!(s, "| | Id | Obiettivo | Misura | Valore | Atteso |");
        let _ = writeln!(s, "|---|---|---|---|---:|---|");
        for c in &checks {
            let t = &c.target;
            let fmt = |v: f32| if t.measure.share() { format!("{:.0}%", v * 100.0) } else { format!("{v:.1}").replace('.', ",") };
            let range = match (t.min, t.max) {
                (Some(a), Some(z)) => format!("{} – {}", fmt(a), fmt(z)),
                (Some(a), None) => format!("almeno {}", fmt(a)),
                (None, Some(z)) => format!("al più {}", fmt(z)),
                (None, None) => String::new(),
            };
            let value = c.value.map_or_else(|| c.note.clone(), |v| if c.note.is_empty() { fmt(v) } else { format!("{} ({})", fmt(v), c.note) });
            let _ = writeln!(s, "| {} | {} | {} | {} | {value} | {range} |", if c.ok { "🟢" } else { "🔴" }, t.id, t.what, t.measure.name());
        }
        s
    }

    fn name(&self, id: &str) -> String {
        self.cfg.role.iter().find(|r| r.id == id).map_or_else(|| id.to_owned(), |r| r.name.clone())
    }

    fn names(&self, ids: &str) -> String {
        ids.split('+').map(|p| if p == "carro" { "carro".to_owned() } else { self.name(p) }).collect::<Vec<_>>().join(" + ")
    }

    /// The duels as Markdown: a table for each level, cover and distance, our roles down, the raiders' trades across,
    /// each cell our score over the runs as a percentage (`*`: more than one run in five was a draw).
    pub fn duels_md(&self, rep: &Report) -> String {
        let b = self.bench;
        let mut s = String::new();
        let _ = writeln!(s, "# Banco di prova: duelli\n");
        let _ = writeln!(s, "Un nostro uomo contro un predone, fermi uno di fronte all'altro alla distanza detta, il predone già in ingaggio.");
        let _ = writeln!(s, "Ogni casella: quante volte su 100 vince il nostro (predone abbattuto o messo in fuga; un pareggio vale mezzo).");
        let _ = writeln!(s, "`*`: più di una partita su cinque non è finita entro {:.0} s.\n", b.max_s);
        let _ = writeln!(s, "{} partite per casella, seme {}; errore di circa {:.0} punti.\n", b.runs, b.seed, 98.0 / (b.runs as f32).sqrt());
        let _ = writeln!(s, "Non giocati qui: i mestieri dei nostri (cure, sacchi, nido, granate, razzo dell'anticarro), la loro ricerca del riparo, mezzi. Vedi `src/bench.rs`.\n");
        for &rank in &b.duel_ranks {
            for &cover in &b.duel_cover {
                for &d in &b.duel_m {
                    let _ = writeln!(s, "## Grado {} · riparo {} · {d:.0} m\n", JOB_LEVELS[rank.min(3) as usize], COVER[cover.min(2) as usize]);
                    let _ = write!(s, "| Nostro |");
                    for foe in &b.foes {
                        let _ = write!(s, " {} |", self.name(foe));
                    }
                    let _ = write!(s, "\n|---|");
                    for _ in &b.foes {
                        let _ = write!(s, "---:|");
                    }
                    let _ = writeln!(s);
                    for ours in &b.ours {
                        let _ = write!(s, "| {} |", self.name(ours));
                        for foe in &b.foes {
                            let cell = rep.duels.iter().find(|c| c.rank == rank && c.cover == cover && c.start_m == d && &c.ours == ours && &c.foes == foe);
                            let _ = match cell {
                                Some(c) => write!(s, " {:.0}{} |", c.score() * 100.0, if c.draw * 5 > c.runs { "*" } else { "" }),
                                None => write!(s, " — |"),
                            };
                        }
                        let _ = writeln!(s);
                    }
                    let _ = writeln!(s);
                }
            }
        }
        s
    }

    /// The fights as Markdown: a table each, a row for each band size, and the band size at which the score crosses
    /// one half.
    pub fn fights_md(&self, rep: &Report) -> String {
        let b = self.bench;
        let mut s = String::new();
        let _ = writeln!(s, "# Banco di prova: scontri\n");
        let _ = writeln!(s, "{} partite per riga, seme {}; errore di circa {:.0} punti. Una partita non finita entro {:.0} s è «bloccata».", b.runs, b.seed, 98.0 / (b.runs as f32).sqrt(), b.max_s);
        let _ = writeln!(s, "«Respinte»: la banda ripiega o va in rotta con uomini ancora vivi. «Pareggio»: quanti predoni servono perché il nostro punteggio scenda a metà.\n");
        let _ = writeln!(s, "Non giocati qui: i mestieri dei nostri (cure, sacchi, nido, granate, razzo dell'anticarro), la loro ricerca del riparo, mezzi, cannone. Il carro sta fermo e ha solo la coassiale: la torretta gira alla sua velocità sul predone che il mitragliere sceglierebbe.\n");
        for f in &b.fight {
            let rows: Vec<&Cell> = rep.fights.iter().filter(|c| c.fight == f.id).collect();
            let Some(first) = rows.first() else { continue };
            let _ = writeln!(s, "## {}\n", f.id);
            let _ = writeln!(
                s,
                "Nostri: {} · grado {} · riparo {}. Orda: {} · riparo {}. Partenza a {:.0} m, {}.\n",
                self.names(&first.ours),
                JOB_LEVELS[f.rank.min(3) as usize],
                COVER[f.cover.min(2) as usize],
                f.foe.as_ref().map_or_else(|| format!("banda di qualità {} con i suoi mestieri", f.quality), |id| format!("tutti {} (qualità {})", self.name(id), f.quality)),
                COVER[f.foe_cover.min(2) as usize],
                f.start_m,
                f.mode.name()
            );
            let _ = writeln!(s, "| Predoni | Vinte | Respinte | Perse | Bloccate | Punteggio | Durata (s) | Nostri caduti | Predoni caduti |{}", if f.tank { " Carro perso |" } else { "" });
            let _ = writeln!(s, "|---:|---:|---:|---:|---:|---:|---:|---:|---:|{}", if f.tank { "---:|" } else { "" });
            let pct = |n: u32, c: &Cell| n as f32 * 100.0 / c.runs.max(1) as f32;
            for c in &rows {
                let _ = write!(s, "| {} | {:.0}% | {:.0}% | {:.0}% | {:.0}% | {:.0} | {:.0} | {:.1} | {:.1} |", c.foes_n, pct(c.won, c), pct(c.repelled, c), pct(c.lost, c), pct(c.draw, c), c.score() * 100.0, c.secs, c.ours_lost, c.foes_lost);
                if f.tank {
                    let _ = write!(s, " {:.0}% |", c.tank_lost * 100.0);
                }
                let _ = writeln!(s);
            }
            let _ = writeln!(s, "\nPareggio: {}.\n", break_even(&rows));
        }
        if !rep.tank_duels.is_empty() {
            let _ = writeln!(s, "## Duelli di carri\n");
            let _ = writeln!(s, "Il nostro carro e i mezzi dell'Orda fermi, di fronte, cannone contro cannone ({} partite ognuno; `tank_duel` in `src/bench.rs`). Niente guida, scafo coperto né errori dei serventi.\n", b.runs);
            let _ = writeln!(s, "| Duello | Vinti | Persi | Bloccati | Durata (s) | Scafo nostro perso | Colpi a segno per mezzo distrutto |");
            let _ = writeln!(s, "|---|---:|---:|---:|---:|---:|---:|");
            for (id, d) in &rep.tank_duels {
                let _ = writeln!(s, "| {id} | {:.0}% | {:.0}% | {:.0}% | {:.0} | {:.0}% | {:.1} |", d.won * 100.0, d.lost * 100.0, d.draw * 100.0, d.secs, d.hull_lost * 100.0, d.hits_per_kill);
            }
            let _ = writeln!(s);
        }
        if !rep.at_rockets.is_empty() {
            let _ = writeln!(s, "## Razzi del nostro anticarro\n");
            let _ = writeln!(s, "Quanti razzi a segno dell'anticarro distruggono un mezzo dell'Orda, tutti sulla stessa faccia (`at_rockets` in `src/bench.rs`).\n");
            let _ = writeln!(s, "| Mezzo | Di fronte | Di fianco | Da dietro |");
            let _ = writeln!(s, "|---|---:|---:|---:|");
            for (id, n) in &rep.at_rockets {
                let _ = writeln!(s, "| {id} | {:.1} | {:.1} | {:.1} |", n[0], n[1], n[2]);
            }
            let _ = writeln!(s);
        }
        s
    }

    /// Every row, the duels then the fights, as CSV.
    pub fn csv(&self, rep: &Report) -> String {
        let mut s = String::from("famiglia,scontro,nostri,grado,riparo,orda,predoni,riparo_orda,distanza_m,avvio,partite,vinte,respinte,perse,bloccate,punteggio,durata_s,nostri_caduti,predoni_caduti,carro_perso,colpi_a_segno,colpita_scoperta,a_terra,aggira,carica,stallo\n");
        for (kind, cells) in [("duello", &rep.duels), ("scontro", &rep.fights)] {
            for c in cells {
                let _ = writeln!(
                    s,
                    "{kind},{},{},{},{},{},{},{},{:.0},{},{},{},{},{},{},{:.3},{:.1},{:.2},{:.2},{:.3},{:.3},{},{},{},{},{}",
                    c.fight,
                    c.ours,
                    c.rank,
                    c.cover,
                    c.foes,
                    c.foes_n,
                    c.foe_cover,
                    c.start_m,
                    c.mode.name(),
                    c.runs,
                    c.won,
                    c.repelled,
                    c.lost,
                    c.draw,
                    c.score(),
                    c.secs,
                    c.ours_lost,
                    c.foes_lost,
                    c.tank_lost,
                    c.hit_share,
                    c.hit_open,
                    c.grounded,
                    c.flanked,
                    c.charged,
                    c.stalled
                );
            }
        }
        s
    }
}

/// The band size at which a fight's score crosses one half, between the two rows where it does, in words.
///
/// ```
/// use rustline::bench::{break_even, Cell, Mode};
/// let row = |n: usize, won: u32| Cell { fight: "x".into(), ours: "rifle".into(), rank: 0, cover: 0, foes: "r_rifle".into(), foes_n: n, foe_cover: 0, start_m: 15.0,
///     mode: Mode::Stand, runs: 100, won, repelled: 0, lost: 100 - won, draw: 0, secs: 0.0, ours_lost: 0.0, foes_lost: 0.0, tank_lost: 0.0, hit_share: 0.0,
///     hit_open: 0, grounded: 0, flanked: 0, charged: 0, stalled: 0 };
/// let (a, b) = (row(1, 80), row(2, 20));
/// assert_eq!(break_even(&[&a, &b]), "circa 1,5 predoni");
/// assert_eq!(break_even(&[&a]), "oltre 1 predoni (il nostro punteggio resta sopra metà)");
/// ```
pub fn break_even(rows: &[&Cell]) -> String {
    match even(rows) {
        None => "nessuna riga".into(),
        Some(Even::Below(n)) => format!("sotto {n} predoni (il nostro punteggio è già sotto metà)"),
        Some(Even::At(n)) => format!("circa {} predoni", format!("{n:.1}").replace('.', ",")),
        Some(Even::Above(n)) => format!("oltre {n} predoni (il nostro punteggio resta sopra metà)"),
    }
}

/// Where a fight's score crosses one half ([`even`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Even {
    /// Already under one half at the first row, its band size.
    Below(usize),
    /// Between two rows, at this band size (straight between them).
    At(f32),
    /// Still over one half at the last row, its band size.
    Above(usize),
}

/// The band size at which the score of a fight's rows (in the order of their band sizes) crosses one half; `None`
/// with no rows.
///
/// ```
/// use rustline::bench::{even, Cell, Even, Mode};
/// let row = |n: usize, won: u32| Cell { fight: "x".into(), ours: "rifle".into(), rank: 0, cover: 0, foes: "r_rifle".into(), foes_n: n, foe_cover: 0, start_m: 15.0,
///     mode: Mode::Stand, runs: 100, won, repelled: 0, lost: 100 - won, draw: 0, secs: 0.0, ours_lost: 0.0, foes_lost: 0.0, tank_lost: 0.0, hit_share: 0.0,
///     hit_open: 0, grounded: 0, flanked: 0, charged: 0, stalled: 0 };
/// let (a, b, c) = (row(2, 90), row(4, 30), row(6, 10));
/// assert_eq!(even(&[&a, &b, &c]), Some(Even::At(2.0 + 2.0 * 40.0 / 60.0)));
/// assert_eq!(even(&[&b, &c]), Some(Even::Below(4)));
/// assert_eq!(even(&[&a]), Some(Even::Above(2)));
/// ```
pub fn even(rows: &[&Cell]) -> Option<Even> {
    let first = rows.first()?;
    if first.score() < 0.5 {
        return Some(Even::Below(first.foes_n));
    }
    for w in rows.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a.score() >= 0.5 && b.score() < 0.5 {
            let t = (a.score() - 0.5) / (a.score() - b.score()).max(1e-6);
            return Some(Even::At(a.foes_n as f32 + t * (b.foes_n as f32 - a.foes_n as f32)));
        }
    }
    rows.last().map(|c| Even::Above(c.foes_n))
}

/// A target read off the tables.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    /// The target.
    pub target: TargetDef,
    /// The value read, if the tables give one.
    pub value: Option<f32>,
    /// What else to say of it: the duel it came from, why there is none.
    pub note: String,
    /// It is in its range.
    pub ok: bool,
}

/// Reads target `t` off `rep` ([`Bench::checks`]).
///
/// ```
/// use rustline::bench::{check, Cell, Measure, Mode, Report, TargetDef};
/// let row = |n: usize, won: u32| Cell { fight: "x".into(), ours: "rifle".into(), rank: 0, cover: 0, foes: "r_rifle".into(), foes_n: n, foe_cover: 0, start_m: 15.0,
///     mode: Mode::Stand, runs: 100, won, repelled: 0, lost: 100 - won, draw: 0, secs: 20.0, ours_lost: 0.0, foes_lost: 0.0, tank_lost: 0.0, hit_share: 0.0,
///     hit_open: 0, grounded: 0, flanked: 0, charged: 0, stalled: 0 };
/// let rep = Report { duels: Vec::new(), fights: vec![row(1, 90), row(3, 10)], rockets: Vec::new(), tank_duels: Vec::new(), at_rockets: Vec::new(), runs: None };
/// let t = TargetDef { id: "U".into(), what: "w".into(), measure: Measure::Pareggio, fight: Some("x".into()), foes: None, ours: None, foe: None, rank: 0, cover: 0, min: Some(1.8), max: Some(2.2), hull: None, face: None, duel: None, vehicle: None, sector: None };
/// let c = check(&t, &rep);
/// assert!(c.ok && (c.value.unwrap() - 2.0).abs() < 1e-5);
/// let t = TargetDef { measure: Measure::Punteggio, foes: Some(3), min: Some(0.4), max: None, ..t };
/// assert!(!check(&t, &rep).ok);
/// ```
pub fn check(t: &TargetDef, rep: &Report) -> Check {
    let out = |value: Option<f32>, note: String| {
        let ok = value.is_some_and(|v| t.min.is_none_or(|a| v >= a - 1e-6) && t.max.is_none_or(|z| v <= z + 1e-6));
        Check { target: t.clone(), value, note, ok }
    };
    if matches!(t.measure, Measure::CorsaPassa | Measure::CorsaMedia | Measure::CorsaGrado | Measure::CorsaPerdita | Measure::CorsaSoloCarro) {
        let Some(r) = &rep.runs else { return out(None, "corsa non giocata".into()) };
        let at = usize::from(r.loss_at.max(1)) - 1;
        let v = match t.measure {
            Measure::CorsaPassa => r.base.pass(usize::from(t.sector.unwrap_or(1).max(1)) - 1),
            Measure::CorsaMedia => r.middle(usize::from(t.sector.unwrap_or(1).max(1)) - 1),
            Measure::CorsaGrado => r.base.rank_sector(t.rank as usize).map(|v| v.0),
            Measure::CorsaPerdita => r.base.pass(at).zip(r.one.pass(at)).map(|(a, b)| a - b),
            _ => r.all.pass(at),
        };
        return out(v, if v.is_none() { "nessuna corsa ci arriva".into() } else { String::new() });
    }
    if t.measure == Measure::Anticarro {
        let face = t.face.as_deref().and_then(|f| FACES.iter().position(|x| *x == f));
        return match (rep.at_rockets.iter().find(|r| Some(&r.0) == t.vehicle.as_ref()), face) {
            (Some(r), Some(k)) => out(Some(r.1[k]), String::new()),
            _ => out(None, "mezzo non misurato".into()),
        };
    }
    if matches!(t.measure, Measure::Carri | Measure::CarriDurata | Measure::CarriColpi) {
        return match rep.tank_duels.iter().find(|d| Some(&d.0) == t.duel.as_ref()) {
            Some((_, d)) => out(Some(match t.measure { Measure::Carri => d.won, Measure::CarriDurata => d.secs, _ => d.hits_per_kill }), String::new()),
            None => out(None, "duello di carri non giocato".into()),
        };
    }
    if t.measure == Measure::Razzi {
        let face = t.face.as_deref().and_then(|f| FACES.iter().position(|x| *x == f));
        return match (rep.rockets.iter().find(|r| Some(&r.0) == t.hull.as_ref()), face) {
            (Some(r), Some(k)) => out(Some(r.1[k]), String::new()),
            _ => out(None, "scafo non misurato".into()),
        };
    }
    if let Some(id) = &t.fight {
        let mut rows: Vec<&Cell> = rep.fights.iter().chain(rep.duels.iter()).filter(|c| &c.fight == id).collect();
        rows.sort_by_key(|c| c.foes_n);
        if t.measure == Measure::Pareggio {
            return match even(&rows) {
                None => out(None, "nessuna riga".into()),
                Some(Even::At(n)) => out(Some(n), String::new()),
                Some(Even::Below(n)) => out(None, format!("sotto {n}: servono righe più piccole")),
                Some(Even::Above(n)) => out(None, format!("oltre {n}: servono righe più grandi")),
            };
        }
        let Some(c) = rows.iter().find(|c| Some(c.foes_n) == t.foes) else { return out(None, "nessuna riga".into()) };
        let k = c.runs.max(1) as f32;
        let v = match t.measure {
            Measure::Punteggio => c.score(),
            Measure::Durata => c.secs,
            Measure::Bloccate => c.draw as f32 / k,
            Measure::NostriCaduti => c.ours_lost,
            Measure::PredoniCaduti => c.foes_lost,
            Measure::CarroPerso => c.tank_lost,
            Measure::Riparo if c.hit_open == 0 => return out(None, "mai colpita allo scoperto".into()),
            Measure::Riparo => c.grounded as f32 / c.hit_open as f32,
            Measure::Aggira => c.flanked as f32 / k,
            Measure::Carica => c.charged as f32 / k,
            Measure::Stallo => c.stalled as f32 / k,
            _ => return out(None, "misura sbagliata per una riga".into()),
        };
        return out(Some(v), String::new());
    }
    // a type's duels at its level and cover: its scores, the Horde's the ones we do not make
    let duels: Vec<(f32, &Cell)> = rep
        .duels
        .iter()
        .filter(|c| c.rank == t.rank && c.cover == t.cover)
        .filter_map(|c| match (&t.ours, &t.foe) {
            (Some(o), _) if &c.ours == o => Some((c.score(), c)),
            (_, Some(f)) if &c.foes == f => Some((1.0 - c.score(), c)),
            _ => None,
        })
        .collect();
    let pick = match t.measure {
        Measure::Migliore => duels.iter().max_by(|a, b| a.0.total_cmp(&b.0)),
        _ => duels.iter().min_by(|a, b| a.0.total_cmp(&b.0)),
    };
    match pick {
        Some((v, c)) => out(Some(*v), format!("contro {}, {:.0} m", if t.ours.is_some() { &c.foes } else { &c.ours }, c.start_m)),
        None => out(None, "nessun duello".into()),
    }
}

/// One `[[tank_duel]]` played `runs` times on seeds from `seed`, each run at most `max_s` seconds: gun against gun, both
/// standing, as the game resolves a shot.
///
/// - Ours (`hull::apply` on `hull`, the starting gun of `[gun]`, round `d.round`): every `gun.reload_s`, on the
///   nearest of theirs within `gun.range_m`, a round scattered as `Gun::try_fire` scatters it at rest (`spread_min` x
///   `spread_k` of the range, `spread_long` along the shot), a hit when it passes within the vehicle's radius; the
///   hit goes through its plates as a shell's burst does (`hit_body`, `colpo`).
/// - Theirs (`unit.<kind>`'s weapon): every `interval_s`, within `range_m`, a round scattered within
///   `horde.shell_scatter` of the range (`src/horde/fire.rs`), a hit within our half width; our hull takes
///   `own_take` of it times `horde.shell_hull_k`, AP at `damage.pen_ap`. A miss's burst beside us is left out.
/// - Who is loaded first is chance: each side starts with a reload drawn between none and a whole one.
///
/// Not played: driving, hull-down, the turret's traverse, the crew's mistakes, our components. Errors name what is
/// not in `data/`.
pub fn tank_duel(cfg: &GameConfig, content: &Content, arm: &ArmRules, d: &TankDuelDef, runs: u32, seed: u64, max_s: f32) -> Result<TankDuel, String> {
    use crate::systems::{
        armour::{Body, Plates},
        hittable::{Burst, HitCtx, HitIn, Hittable, colpo, hit_body},
    };
    let bad = |m: String| format!("banco: il duello «{}»: {m}", d.id);
    let mut g = cfg.clone();
    crate::systems::hull::apply(&mut g, content, &d.hull).map_err(|e| bad(format!("lo scafo «{}»: {e}", d.hull)))?;
    let def = crate::horde::VehDef::from_content(content, &d.kind).ok_or_else(|| bad(format!("«{}» non è un mezzo dell'Orda in data/", d.kind)))?;
    let armour = content.entry("unit", &d.kind).and_then(|e| e.text("armour")).unwrap_or(&d.kind).to_owned();
    let plates = Plates::of(content, &armour, def.tracked());
    let w = content.entry("weapon", &def.weapon).ok_or_else(|| bad(format!("l'arma «{}» non è in data/", def.weapon)))?;
    let num = |k: &str| w.num(k).map(|v| v as f32).ok_or_else(|| bad(format!("l'arma «{}» non ha {k}", def.weapon)));
    let (w_dmg, w_every, w_range) = (num("damage")?, num("interval_s")?, num("range_m")?);
    let sd = g.shell.iter().find(|s| s.id == d.round).ok_or_else(|| bad(format!("il colpo «{}» non è tra quelli del cannone", d.round)))?.clone();
    let scatter = crate::horde::rule(content, "horde", "shell_scatter");
    let pen_ap = crate::horde::rule(content, "damage", "pen_ap");
    let hull_k = crate::horde::rule(content, "horde", "shell_hull_k");
    let gun = &g.gun;
    let kg = sd.kg(gun.calibre_mm, g.damage.charge_shell_k);
    let (s_dmg, s_blast, s_shock) = (gun.damage * sd.damage_k, crate::world::damage::men_reach_m(&g.damage, kg, sd.frag), crate::world::damage::shock_pen_mm(&g.damage, kg));
    let cx = HitCtx { r: arm, gun, combat: &g.combat };
    let our_r = g.tank.half_width_m;
    let dt = 0.05;
    let n = d.n.max(1);
    let mut out = TankDuel::default();
    let (mut hits, mut kills) = (0u32, 0u32);
    for run in 0..runs {
        let mut rng = mix(seed ^ mix(u64::from(run) ^ 0x7a2c));
        let mut roll = move || {
            rng = mix(rng);
            (rng >> 40) as f32 / (1u64 << 24) as f32
        };
        // ours at the origin facing +z; theirs in a line `dist_m` off, 8 m apart, facing us
        let foes: Vec<Vec2> = (0..n).map(|i| Vec2::new((i as f32 - (n - 1) as f32 / 2.0) * 8.0, d.dist_m)).collect();
        let mut hulls: Vec<Hittable> = (0..n).map(|i| Hittable::new(i as u32 + 1, &armour, def.tracked(), def.hp * d.hp_k, def.rad, plates.height)).collect();
        let mut cool: Vec<f32> = (0..n).map(|_| roll() * w_every).collect();
        let mut reload = roll() * gun.reload_s;
        let mut hp = g.combat.tank_hp;
        let mut t = 0.0;
        let end = loop {
            if hp <= 0.0 {
                break End::Lost;
            }
            if hulls.iter().all(|h| !h.alive()) {
                break End::Won;
            }
            if t >= max_s {
                break End::Draw;
            }
            reload -= dt;
            let target = (0..n).filter(|&i| hulls[i].alive() && foes[i].length() <= gun.range_m).min_by(|&a, &b| foes[a].length().total_cmp(&foes[b].length()));
            if reload <= 0.0
                && let Some(i) = target
            {
                reload = gun.reload_s;
                let dist = foes[i].length();
                let r = gun.spread_min * gun.spread_k * dist;
                let (a, rr) = (roll() * std::f32::consts::TAU, roll().sqrt());
                let k = gun.spread_long.sqrt();
                let (along, across) = (a.cos() * rr * r * k, a.sin() * rr * r / k);
                if across.abs() < def.rad && along > -def.rad {
                    hits += 1;
                    let dir = foes[i].normalize_or(Vec2::Y);
                    let at2 = foes[i] - dir * def.rad * 0.9;
                    let at = Vec3::new(at2.x, GROUND_M + plates.height * 0.6, at2.y);
                    let burst = Burst { at, on: Some(i as u32 + 1), vel: Vec3::new(dir.x, 0.0, dir.y) * gun.shell_speed, range: dist, pierce: sd.pierce, dmg: Some(s_dmg), blast: Some(s_blast), horde: false, shot: Some(colpo(&sd, gun, dist)), shock: Some(s_shock), own: None };
                    for (j, h) in hulls.iter_mut().enumerate() {
                        let was = h.alive();
                        let body = Body { at: Vec3::new(foes[j].x, GROUND_M, foes[j].y), heading: std::f32::consts::PI, turret_yaw: std::f32::consts::PI, rad: def.rad, plates: &plates };
                        hit_body(&cx, h, &body, &HitIn::Burst(burst), t, &mut roll);
                        if was && !h.alive() {
                            kills += 1;
                        }
                    }
                }
            }
            for i in 0..n {
                if !hulls[i].alive() {
                    continue;
                }
                hulls[i].tick(arm, t, dt);
                if !hulls[i].alive() {
                    kills += 1;
                    continue;
                }
                cool[i] -= dt;
                if cool[i] <= 0.0 && foes[i].length() <= w_range {
                    cool[i] = w_every;
                    if roll().sqrt() * scatter * foes[i].length() < our_r {
                        hp -= w_dmg * hull_k * own_take(&g.combat, arm, Vec2::ZERO, 0.0, foes[i], DType::Ap, pen_ap) * arm.dk(DType::Ap);
                    }
                }
            }
            t += dt;
        };
        match end {
            End::Won | End::Repelled => out.won += 1.0,
            End::Lost => out.lost += 1.0,
            End::Draw => out.draw += 1.0,
        }
        out.secs += t;
        out.hull_lost += 1.0 - (hp / g.combat.tank_hp.max(1e-3)).clamp(0.0, 1.0);
    }
    let k = runs.max(1) as f32;
    (out.won, out.lost, out.draw, out.secs, out.hull_lost) = (out.won / k, out.lost / k, out.draw / k, out.secs / k, out.hull_lost / k);
    out.hits_per_kill = if kills > 0 { hits as f32 / kills as f32 } else { f32::INFINITY };
    Ok(out)
}

/// Our anti-tank man's rockets (`unit.at`'s weapon, the bazooka) that destroy one of the Horde's vehicles of each of
/// `kinds`, all on its front, side and rear: each rocket a direct hit at the middle of that face, the burst the game
/// makes of it (`src/systems/heavy.rs`: its damage and `blast_m`, HEAT at `weapon.bazooka.pen_mm`) through the vehicle's
/// plates (`hit_body`), counted till it is destroyed; the mean over `runs` (the plates' rolls). Errors name what is not in
/// `data/`.
pub fn at_rockets(cfg: &GameConfig, content: &Content, arm: &ArmRules, kinds: impl Iterator<Item = String>, runs: u32, seed: u64) -> Result<Vec<(String, [f32; 3])>, String> {
    use crate::systems::{
        armour::{Body, Plates},
        hittable::{Burst, HitCtx, HitIn, Hittable, hit_body},
    };
    let w = content.entry("weapon", "bazooka").ok_or("banco: l'arma «bazooka» dell'anticarro non è in data/")?;
    let (dmg, blast) = (w.num("damage").unwrap_or(0.0) as f32, w.num("blast_m").unwrap_or(0.0) as f32);
    let pen = crate::systems::jobs::TradeRules::from_content(content).at_pen;
    let cx = HitCtx { r: arm, gun: &cfg.gun, combat: &cfg.combat };
    let mut out: Vec<(String, [f32; 3])> = Vec::new();
    for kind in kinds {
        if out.iter().any(|r| r.0 == kind) {
            continue;
        }
        let def = crate::horde::VehDef::from_content(content, &kind).ok_or_else(|| format!("banco: «{kind}» non è un mezzo dell'Orda in data/"))?;
        let armour = content.entry("unit", &kind).and_then(|e| e.text("armour")).unwrap_or(&kind).to_owned();
        let plates = Plates::of(content, &armour, def.tracked());
        let mut n = [0.0f32; 3];
        // the vehicle at the origin facing +z; the rocket from in front, the side, behind
        for (f, from) in [Vec2::new(0.0, 20.0), Vec2::new(20.0, 0.0), Vec2::new(0.0, -20.0)].into_iter().enumerate() {
            let mut total = 0u32;
            for run in 0..runs {
                let mut rng = mix(seed ^ mix(u64::from(run) ^ 0xa7 ^ (f as u64) << 8));
                let mut roll = move || {
                    rng = mix(rng);
                    (rng >> 40) as f32 / (1u64 << 24) as f32
                };
                let mut h = Hittable::new(1, &armour, def.tracked(), def.hp, def.rad, plates.height);
                let body = Body { at: Vec3::new(0.0, GROUND_M, 0.0), heading: 0.0, turret_yaw: 0.0, rad: def.rad, plates: &plates };
                let dir = (-from).normalize_or(Vec2::Y);
                let at2 = -dir * def.rad * 0.9;
                let at = Vec3::new(at2.x, GROUND_M + plates.height * 0.6, at2.y);
                let burst = Burst { at, on: Some(1), vel: Vec3::new(dir.x, 0.0, dir.y) * 20.0, range: from.length(), pierce: false, dmg: Some(dmg), blast: Some(blast), horde: false, shot: Some((DType::Heat, pen)), shock: None, own: None };
                let mut k = 0u32;
                while h.alive() && k < 200 {
                    k += 1;
                    hit_body(&cx, &mut h, &body, &HitIn::Burst(burst), k as f32, &mut roll);
                }
                total += k;
            }
            n[f] = total as f32 / runs.max(1) as f32;
        }
        out.push((kind, n));
    }
    Ok(out)
}

/// The Horde's rockets (`unit.r_rpg`'s weapon) that destroy our command vehicle on each of `hulls`, all on its front,
/// side and rear: its integrity over one rocket's share on that face's plate, as a rocket's direct hit takes it in the
/// game (`own_take`, HEAT, `damage.pen_heat`, `dk_heat_veh`), rounded up. Errors name a hull that is not in `data/`.
///
/// ```
/// use std::path::Path;
/// use rustline::{bench::rockets, config::GameConfig, content::data::load, systems::armour::ArmRules};
/// let root = Path::new(env!("CARGO_MANIFEST_DIR"));
/// let cfg = GameConfig::load(&root.join("config/game.toml")).unwrap();
/// let c = load(&root.join("data")).unwrap().0;
/// let r = rockets(&cfg, &c, &ArmRules::from_content(&c), ["mbt".to_string()].into_iter()).unwrap();
/// assert!(r[0].1[0] >= r[0].1[2], "never fewer from the front than from the rear: {:?}", r[0].1);
/// ```
pub fn rockets(cfg: &GameConfig, content: &Content, arm: &ArmRules, hulls: impl Iterator<Item = String>) -> Result<Vec<(String, [f32; 3])>, String> {
    let dmg = Trade::of(content, "r_rpg").map_or(0.0, |t| t.damage);
    let mut out: Vec<(String, [f32; 3])> = Vec::new();
    for id in hulls {
        if out.iter().any(|r| r.0 == id) {
            continue;
        }
        let mut c = cfg.clone();
        crate::systems::hull::apply(&mut c, content, &id).map_err(|e| format!("banco: lo scafo «{id}»: {e}"))?;
        let cc = &c.combat;
        let mut n = [0.0; 3];
        for from in [Vec2::new(0.0, 10.0), Vec2::new(10.0, 0.0), Vec2::new(0.0, -10.0)] {
            let face = crate::systems::combat::own_face(cc, Vec2::ZERO, 0.0, from);
            let hit = dmg * own_take(cc, arm, Vec2::ZERO, 0.0, from, DType::Heat, arm.pen_heat) * arm.dk(DType::Heat);
            n[face] = if hit > 0.0 { (cc.tank_hp / hit).ceil() } else { f32::INFINITY };
        }
        out.push((id, n));
    }
    Ok(out)
}
