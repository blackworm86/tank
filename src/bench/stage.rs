//! The bench's stage (design/ia-generale.md §7, step G0): the Horde playing whole stages of modules against a scripted
//! player, and what its general does with them, measured. `[stage]` of `config/banco.toml` says which stages and which
//! targets; `rustline --banco <folder>` writes `tappa.md`, and `rustline --banco-tappa <folder>` plays the stages alone.
//!
//! What it plays: a stage built by [`modular::build`], the mission's bands, the camps as `campaign::sector` makes them,
//! the commander of the sector's level ([`take_command`]), the hunters' waves once the Horde's clock is out. The
//! player is a script and cannot die: the tank goes up the main road, halts while a band fights near it and fires its
//! coax; our squads follow it in cover. So the peaks read here are the most the Horde ever brings, not a fight's fair
//! outcome: this scenario judges how the Horde moves and what its general orders, not who wins.
//!
//! The same values and the same seed give the same table, byte for byte.

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use bevy::math::Vec2;
use serde::Deserialize;

use crate::{
    campaign::sector::{wave_lane, wave_start},
    config::GameConfig,
    horde::{
        bands::{Group, engineer_bands, engineers, form, wanted},
        command::{places, take_command},
        trades::{assign, camp_extras, hunters, squad_kinds},
    },
    systems::{
        ai::{BandState, Part, Post},
        bushes::Bushes,
        combat::{Battle, Rules},
        command::{BandRole, PlaceKind, Task, commit_cap, commit_men},
        garrison::{self, Buildings},
        infantry::{Infantry, OrderKind, Side, ground_y},
        mission::{self, Places, Setup},
        start_pose,
        tank::Tank,
    },
    world::{
        modular::{self, ModCfg},
        plot::{Site, SiteKind},
    },
};

/// The doctrine whose bands the stage makes: the Horde's own.
const DOCTRINE: &str = "orda";
/// The mission's seed, the same for every stage: the stage's own seed is the map's.
const MISSION_SEED: u64 = 77;
/// A camp without a site of its own stands this far to the side of the way to the exit, metres.
const CAMP_SIDE_M: f32 = 22.0;
/// The coax's gunner looks all round.
const ALL_ROUND_DEG: f32 = 180.0;
/// A band has moved once its middle is this far from where it started, metres.
const MOVED_M: f32 = 15.0;
/// A band at ease near the tank during a fight is a spectator within this distance, metres.
const SPECTATOR_M: f32 = 80.0;

/// What a target of the stage reads.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StageMeasure {
    /// The men of the largest band, at the start or coming in as a wave.
    BandaMax,
    /// The most men charging at the same instant.
    CaricaMax,
    /// The most men of the bands the general deployed charging at the same instant (the waves of the clock apart).
    CaricaTappaMax,
    /// The most raiders within `near_m` of the tank.
    ViciniMax,
    /// The stages where `stack_bands` or more bands at ease stood within `stack_m` of one another.
    Ammassi,
    /// The fewest orders the general gave in a stage with a fight.
    OrdiniMin,
    /// The longest a band sent to hunt, reinforce or flank stood still, seconds.
    FermiMaxS,
    /// The orders to flank given to bands of fewer than `flank_min` men.
    AggiraPochi,
    /// The bands of a camp or a wave born without a specialist.
    SenzaSpecialista,
    /// The patrols at ease that stood `stuck_s` on one spot of a round of two points or more.
    PattuglieFerme,
    /// Of the retreats that ended while a structure of the Horde stood, the share that ended within `rally_m` of one.
    RitirateAStruttura,
    /// The shortest time from an attack repulsed to the next band the general sent to hunt or flank at that fight,
    /// seconds.
    PausaMinS,
    /// The most raiders the general had sent to the fight at the tank over the cap of the moment and a band more.
    OltreTetto,
    /// The bands of the clock's waves that surrendered: they never do (design/ia-generale.md §2.5).
    ReseOndata,
}

impl StageMeasure {
    /// Its name in the table.
    pub fn name(self) -> &'static str {
        match self {
            Self::BandaMax => "uomini nella banda più grande",
            Self::CaricaMax => "uomini in carica insieme",
            Self::CaricaTappaMax => "uomini delle bande della tappa in carica insieme",
            Self::ViciniMax => "predoni vicini al carro",
            Self::Ammassi => "tappe con un ammasso",
            Self::OrdiniMin => "ordini, la tappa che ne ha meno",
            Self::FermiMaxS => "secondi fermi in caccia o rinforzo",
            Self::AggiraPochi => "«aggira» a bande piccole",
            Self::SenzaSpecialista => "bande di campo o d'ondata senza specialista",
            Self::PattuglieFerme => "pattuglie bloccate sul giro",
            Self::RitirateAStruttura => "ritirate finite a una struttura in piedi, la parte",
            Self::PausaMinS => "secondi senza attacchi dopo un attacco respinto, la pausa più corta",
            Self::OltreTetto => "predoni mandati allo scontro oltre il tetto del momento e una banda",
            Self::ReseOndata => "bande di ondata che si arrendono",
        }
    }
}

/// One target of `[[stage.target]]`: `measure` read over the stages of `level` (all of them without it), in
/// `min`..=`max`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StageTarget {
    /// Its id in the table.
    pub id: String,
    /// What it asks, in plain words.
    pub what: String,
    /// What it reads.
    pub measure: StageMeasure,
    /// The commander's level it is read at; every level without it.
    #[serde(default)]
    pub level: Option<u8>,
    /// The least it may be.
    #[serde(default)]
    pub min: Option<f32>,
    /// The most it may be.
    #[serde(default)]
    pub max: Option<f32>,
}

/// `[stage]` of `config/banco.toml`: the stages played and how the scripted player plays them.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StageCfg {
    /// The looks of `config/modules.toml` played.
    pub looks: Vec<String>,
    /// The maps' seeds.
    pub seeds: Vec<u32>,
    /// The commander's levels, 1 to 3: the sector's level.
    pub levels: Vec<u8>,
    /// Seconds a stage is played.
    pub run_s: f32,
    /// Steps a second.
    pub step_hz: f32,
    /// The Horde's clock: seconds before the first wave of hunters.
    pub wave_s: f32,
    /// Seconds between two waves.
    pub wave_every_s: f32,
    /// The men of a wave, plus one for each wave before it.
    pub wave_men: usize,
    /// The share of a wave's men who carry rockets.
    pub wave_rpg: f32,
    /// The men of a camp, by its level.
    pub camp_men: [usize; 3],
    /// The share of the map's patrols a sector of each level has.
    pub patrol_k: [f64; 3],
    /// The tank's pace up the road, metres a second.
    pub tank_mps: f32,
    /// The tank halts while a band fights within this distance of it, metres.
    pub halt_m: f32,
    /// Our squads are told to follow every this many seconds.
    pub follow_every_s: f32,
    /// ... to this far behind the tank, metres.
    pub follow_m: f32,
    /// A raider is near the tank within this distance, metres.
    pub near_m: f32,
    /// Bands at ease stack when their middles lie within this distance, metres.
    pub stack_m: f32,
    /// ... and this many of them or more.
    pub stack_bands: usize,
    /// A band of fewer men than this is too small to flank.
    pub flank_min: usize,
    /// A patrol at ease whose middle stays within `stuck_m` metres for this many seconds is stuck on its round.
    pub stuck_s: f32,
    /// See `stuck_s`.
    pub stuck_m: f32,
    /// A retreat ends at a structure of the Horde when the band regroups within this distance of it, metres.
    pub rally_m: f32,
    /// The targets.
    #[serde(default)]
    pub target: Vec<StageTarget>,
}

impl StageCfg {
    /// Checks its numbers.
    pub fn check(&self) -> Result<(), String> {
        let bad = |what: &str| Err(format!("banco: [stage] {what}"));
        if self.looks.is_empty() || self.seeds.is_empty() || self.levels.is_empty() {
            return bad("vuole almeno un aspetto, un seme e un livello");
        }
        if self.levels.iter().any(|l| !(1..=3).contains(l)) {
            return bad("i livelli vanno da 1 a 3");
        }
        if !(self.step_hz.is_finite() && self.step_hz >= 10.0) || !(self.run_s.is_finite() && self.run_s > 0.0) {
            return bad("step_hz almeno 10, run_s sopra 0");
        }
        if !(self.wave_every_s.is_finite() && self.wave_every_s >= 1.0) || !(self.follow_every_s.is_finite() && self.follow_every_s >= 0.5) {
            return bad("wave_every_s almeno 1, follow_every_s almeno 0,5");
        }
        if self.wave_men == 0 || self.camp_men.contains(&0) || self.stack_bands < 2 {
            return bad("wave_men e camp_men almeno 1, stack_bands almeno 2");
        }
        for t in &self.target {
            if t.min.is_none() && t.max.is_none() {
                return Err(format!("banco: l'obiettivo {} vuole min, max o tutti e due", t.id));
            }
            if t.level.is_some_and(|l| !self.levels.contains(&l)) {
                return Err(format!("banco: l'obiettivo {} legge un livello che [stage] non gioca", t.id));
            }
        }
        Ok(())
    }

    /// The stages it plays, as (look, seed, level), in the table's order.
    pub fn stages(&self) -> Vec<(&str, u32, u8)> {
        let mut out = Vec::new();
        for look in &self.looks {
            for &level in &self.levels {
                for &seed in &self.seeds {
                    out.push((look.as_str(), seed, level));
                }
            }
        }
        out
    }
}

/// One stage played.
#[derive(Clone, Debug, PartialEq)]
pub struct StagePlay {
    /// The look.
    pub look: String,
    /// The map's seed.
    pub seed: u32,
    /// The commander's level.
    pub level: u8,
    /// The map's side, metres.
    pub side_m: f32,
    /// The places the general knows.
    pub places: usize,
    /// The bands at the start.
    pub bands: usize,
    /// The raiders at the start.
    pub men: usize,
    /// The men of the largest band, the waves' too.
    pub band_max: usize,
    /// The orders the general gave, by task.
    pub orders: BTreeMap<&'static str, usize>,
    /// Seconds to the first fight.
    pub first_fight: Option<f32>,
    /// Seconds with a band engaged.
    pub fight_s: f32,
    /// The most bands engaged at once.
    pub engaged_max: usize,
    /// The most raiders near the tank.
    pub near_max: usize,
    /// The most men charging at once.
    pub charge_max: usize,
    /// The most men of the bands deployed at the start charging at once (the waves apart).
    pub charge_stage_max: usize,
    /// The largest stack of bands at ease: bands and men.
    pub stack: (usize, usize),
    /// Seconds with a stack of two bands or more.
    pub stacked_s: f32,
    /// Of the bands' seconds during a fight, the share spent at ease and still near the tank.
    pub spectators: f32,
    /// Of the seconds of the bands sent to hunt, reinforce or flank, the share spent still.
    pub idle: f32,
    /// The longest one of them stood still, seconds.
    pub idle_max_s: f32,
    /// The orders to flank given to bands too small for it.
    pub flank_small: usize,
    /// The bands of a camp or a wave born without a specialist.
    pub plain_born: usize,
    /// The patrols that stood stuck on their round.
    pub stuck: usize,
    /// The attacks of the general's groups that were repulsed.
    pub repulsed: u32,
    /// The retreats that ended while a structure of the Horde stood, and those of them that ended by one.
    pub retreats: (usize, usize),
    /// The shortest time from an attack repulsed to the next band sent to hunt or flank at that fight, seconds.
    pub lull_min_s: Option<f32>,
    /// The most raiders the general had sent to the fight at the tank (hunt, flank, reinforce; never the waves) over
    /// the cap of the moment and a band's men more.
    pub over_cap: usize,
    /// The bands that surrendered (design/ia-generale.md §2.5): of the stage, and of the clock's waves (never).
    pub gave_up: (usize, usize),
    /// The bands of the clock's waves that, beaten with no structure to fall back on, left the map by its edge (§2.5).
    pub wave_out: usize,
    /// The bands deployed that never moved nor fought.
    pub never: usize,
    /// The waves that came in.
    pub waves: u32,
    /// The raiders alive at the end, the waves' too.
    pub alive: usize,
}

impl StagePlay {
    /// The orders the general gave.
    pub fn orders_n(&self) -> usize {
        self.orders.values().sum()
    }

    fn label(&self) -> String {
        format!("{} {}, livello {}", self.look, self.seed, self.level)
    }
}

/// The stages played, in the order of [`StageCfg::stages`]; a stage that could not be built is left out and named in
/// `failed`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct StageReport {
    /// The stages.
    pub plays: Vec<StagePlay>,
    /// The stages that were not born, and why.
    pub failed: Vec<String>,
}

/// A target read off the stages.
#[derive(Clone, Debug, PartialEq)]
pub struct StageCheck {
    /// The target.
    pub target: StageTarget,
    /// The value read, if the stages give one.
    pub value: Option<f32>,
    /// The stage it came from, or why there is none.
    pub note: String,
    /// It is in its range.
    pub ok: bool,
}

/// The dice of a stage: the camps' and the waves' men.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
}

/// Band `k`'s middle, its men alive and those of them moving; `None` once it is dead.
fn band_at(inf: &Infantry, b: &Battle, k: usize) -> Option<(Vec2, usize, usize)> {
    let men: Vec<_> = inf.squads.get(b.bands[k].squad)?.soldiers.iter().filter(|m| m.alive()).collect();
    if men.is_empty() {
        return None;
    }
    let at = men.iter().map(|m| m.pos).sum::<Vec2>() / men.len() as f32;
    Some((at, men.len(), men.iter().filter(|m| m.moving()).count()))
}

/// Plays the stage of `look` on `seed` with the commander of `level` and reads it; `Err` when the map is not born.
#[allow(clippy::too_many_lines)]
pub fn play_stage(cfg: &GameConfig, mc: &ModCfg, sc: &StageCfg, look: &str, seed: u32, level: u8) -> Result<StagePlay, String> {
    let level = level.clamp(1, 3);
    let dt = 1.0 / sc.step_hz;
    let mut mc = mc.clone();
    if !mc.looks.iter().any(|l| l.id == look) {
        return Err(format!("{look}: config/modules.toml non ha questo aspetto"));
    }
    mc.force_look = Some(look.to_owned());
    let (map, land) = modular::build(cfg, &mc, seed, &mut |_| {}).map_err(|e| format!("{look} {seed}: {e}"))?;
    let (at, heading) = start_pose(&cfg.tank, Some(&land), map.side_m());
    let mut tank = Tank::spawn_near(&cfg.tank, &map, at, heading).ok_or_else(|| format!("{look} {seed}: il carro non trova posto"))?;
    let mut inf = Infantry::spawn(&map, &cfg.infantry, &cfg.role, &cfg.pathing, tank.pos, tank.heading).map_err(|e| format!("{look} {seed}: {e}"))?;
    // the houses as the game has them: a band in wait in a palazzo is lodged in it and comes out by its door
    let mut houses = Buildings::new(&map, &land.buildings, &cfg.infantry.garrison);
    houses.mark(&mut inf.nav);
    let s = Setup { mission: &cfg.mission, enemy: &cfg.enemy, combat: &cfg.combat, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, ai: &cfg.ai };
    let centre = |s: &Site| Vec2::new(s.x as f32 + 0.5, s.z as f32 + 0.5);
    let li = usize::from(level) - 1;
    let pl = Places {
        exit: land.sites.iter().find(|s| matches!(s.kind, SiteKind::Exit | SiteKind::Fortress)).map(centre),
        first: land.first_wall.map(|w| Vec2::from(w.patrol)),
        roam: land.sites.iter().find(|s| s.kind == SiteKind::Start).map(|s| (centre(s), (cfg.build.patrol_count * sc.patrol_k[li]).round().max(0.0) as u32)),
        ambush: land.ambushes.clone(),
    };
    let (m, mut b) = mission::start(&map, &mut inf, tank.pos, &s, MISSION_SEED, &pl).map_err(|e| format!("{look} {seed}: {e}"))?;
    let bushes = Bushes { standing: land.bushes.iter().copied().collect(), planted: true, ..Default::default() };
    bushes.veil(&mut inf.nav, &cfg.bushes);
    let mut d = Lcg(u64::from(seed) ^ 0x5ec7);
    // the camps, as campaign::sector::setup makes them: level + 1 of them, nearest the start first
    let mut sites: Vec<Vec2> = land.sites.iter().filter(|s| s.kind == SiteKind::Camp).map(centre).collect();
    sites.sort_by(|a, c| a.distance(tank.pos).total_cmp(&c.distance(tank.pos)));
    let n_camps = usize::from(level) + 1;
    let gen_k = &cfg.ai.command;
    let r = Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let (mut camps, mut plain_born): (Vec<Vec2>, usize) = (Vec::new(), 0);
    for i in 0..n_camps {
        let ct = (level + (i * 2 / n_camps) as u8).min(3);
        let k = 0.35 + 0.5 * (i as f32 + 0.5) / n_camps as f32;
        let side = if i % 2 == 0 { CAMP_SIDE_M } else { -CAMP_SIDE_M };
        let dir = (m.exit - tank.pos).normalize_or_zero();
        let at = sites.get(i).copied().unwrap_or_else(|| (tank.pos + (m.exit - tank.pos) * k + Vec2::new(dir.y, -dir.x) * side).clamp(Vec2::splat(8.0), Vec2::splat(map.side_m() - 8.0)));
        let mut kinds = squad_kinds(ct, DOCTRINE, sc.camp_men[usize::from(ct) - 1], &mut || d.next());
        kinds.extend(camp_extras(ct, &mut || d.next()));
        // parted into small bands as the campaign parts them: the garrison on the camp, the others round it
        let mut first = true;
        for f in form(&kinds, &wanted(Group::Camp, ct, d.next()), gen_k.band_max as usize, gen_k.at_per_band as usize) {
            let post = if first { at } else { b.rest_post(&r, &inf, usize::MAX, at) };
            let Ok(sq) = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, post, &cfg.enemy.role, f.kinds.len(), cfg.enemy.hp, Side::Raider) else { continue };
            assign(&cfg.role, &mut inf, sq, &f.kinds);
            b.add_band(&cfg.ai, sq, f.kinds.len(), ct, vec![post]);
            let bi = b.bands.len() - 1;
            (b.bands[bi].post, b.bands[bi].role) = (Post::Camp, f.role);
            b.bands[bi].homes = inf.squads[sq].soldiers.iter().map(|x| x.pos).collect();
            plain_born += usize::from(f.role == BandRole::Rifles);
            first = false;
        }
        camps.push(at);
    }
    // the engineers, by the commander's level, on a post of rest by the last camp
    for _ in 0..engineer_bands(gen_k.eng_bands[li], d.next()) {
        let post = b.rest_post(&r, &inf, usize::MAX, camps.last().copied().unwrap_or(m.exit));
        let kinds = engineers(gen_k.eng_men as usize);
        let Ok(sq) = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, post, &cfg.enemy.role, kinds.len(), cfg.enemy.hp, Side::Raider) else { continue };
        assign(&cfg.role, &mut inf, sq, &kinds);
        b.add_band(&cfg.ai, sq, kinds.len(), level, vec![post]);
        let bi = b.bands.len() - 1;
        (b.bands[bi].post, b.bands[bi].role) = (Post::Fort, BandRole::Engineers);
    }
    b.set_level(&cfg.ai, &inf, level);
    let start = tank.pos;
    let marked = places(cfg, &land, &map, &inf.nav, start, m.exit, &camps);
    let n_places = marked.len();
    take_command(cfg, &mut b, &mut inf, marked, start, m.exit);
    let base: Vec<Option<Task>> = b.command.as_ref().map(|c| c.tasks.clone()).unwrap_or_default();
    let sizes: Vec<usize> = (0..b.bands.len()).filter_map(|k| band_at(&inf, &b, k)).map(|x| x.1).collect();
    let road: Vec<Vec2> = land.roads.main.iter().map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5)).collect();
    let start0: Vec<Option<Vec2>> = (0..b.bands.len()).map(|k| band_at(&inf, &b, k).map(|x| x.0)).collect();
    let mut out = StagePlay {
        look: look.to_owned(),
        seed,
        level,
        side_m: map.side_m(),
        places: n_places,
        bands: b.bands.len(),
        men: sizes.iter().sum(),
        band_max: sizes.iter().copied().max().unwrap_or(0),
        orders: BTreeMap::new(),
        first_fight: None,
        fight_s: 0.0,
        engaged_max: 0,
        near_max: 0,
        charge_max: 0,
        charge_stage_max: 0,
        stack: (0, 0),
        stacked_s: 0.0,
        spectators: 0.0,
        idle: 0.0,
        idle_max_s: 0.0,
        flank_small: 0,
        plain_born,
        stuck: 0,
        repulsed: 0,
        retreats: (0, 0),
        lull_min_s: None,
        over_cap: 0,
        gave_up: (0, 0),
        wave_out: 0,
        never: 0,
        waves: 0,
        alive: 0,
    };
    let (mut t, mut road_i) = (0.0f32, 0usize);
    let mut seen_orders: Vec<(usize, &'static str, i64)> = Vec::new();
    let (mut spect_bs, mut alive_bs, mut sent_bs, mut sent_idle_bs) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut engaged_ever, mut moved_ever, mut idle_run): (Vec<bool>, Vec<bool>, Vec<f32>) = (Vec::new(), Vec::new(), Vec::new());
    let mut gave_up: Vec<bool> = Vec::new();
    // each patrol's anchor: where its middle was when it last moved, since when, and whether it has been counted stuck
    let mut anchors: Vec<(Vec2, f32, bool)> = Vec::new();
    // who was falling back at the last sample; the fights an attack was repulsed at, and when
    let mut falling: Vec<bool> = Vec::new();
    let mut repulses: Vec<(Vec2, f32)> = Vec::new();
    // the cap in raiders for the fight at the tank, at each sample of the last `known_s`
    let mut caps: Vec<(f32, usize)> = Vec::new();
    let (mut next_sample, mut next_follow) = (0.0f32, 0.0f32);
    while t < sc.run_s {
        // the player cannot die; the tank goes up the road while no band fights near it, the squads behind it
        for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player) {
            for man in &mut q.soldiers {
                man.hp = man.max_hp;
            }
        }
        b.tank_hp = b.tank_max;
        let fighting_near = (0..b.bands.len()).any(|k| b.bands[k].state == BandState::Engaged && band_at(&inf, &b, k).is_some_and(|x| x.0.distance(tank.pos) < sc.halt_m));
        tank.speed = 0.0;
        if !fighting_near && !road.is_empty() {
            while road_i + 1 < road.len() && road[road_i].distance(tank.pos) < 1.0 {
                road_i += 1;
            }
            let to = road[road_i] - tank.pos;
            if to.length() > 0.5 {
                let step = to.normalize() * sc.tank_mps * dt;
                tank.pos += step;
                tank.heading = step.x.atan2(step.y);
                tank.y = ground_y(&map, tank.pos);
                tank.speed = sc.tank_mps;
            }
        }
        if t >= next_follow {
            next_follow = t + sc.follow_every_s;
            let back = tank.pos - Vec2::new(tank.heading.sin(), tank.heading.cos()) * sc.follow_m;
            for q in 0..inf.squads.len() {
                if inf.squads[q].side == Side::Player {
                    inf.order_on_grid(q, OrderKind::Cover, back, None, &cfg.infantry, &cfg.pathing);
                }
            }
        }
        // the hunters' waves, as campaign::sector sends them
        if t >= sc.wave_s + out.waves as f32 * sc.wave_every_s {
            out.waves += 1;
            let ours: Vec<Vec2> = std::iter::once(tank.pos).chain(inf.squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter().map(|x| x.pos))).collect();
            let (at, wps) = wave_start(map.side_m(), &road, m.exit, &b.board, b.t, &cfg.ai.perception, &ours);
            let n = sc.wave_men + out.waves as usize;
            let mut kinds = squad_kinds(1, DOCTRINE, n, &mut || d.next());
            hunters(&mut kinds, sc.wave_rpg);
            // parted into small bands as the campaign parts them, side by side where they come in
            for (j, f) in form(&kinds, &wanted(Group::Wave, level, d.next()), gen_k.band_max as usize, gen_k.at_per_wave_band as usize).iter().enumerate() {
                let lane = wave_lane(&inf.nav, &cfg.pathing, &wps, j, gen_k.rest_gap_m);
                let from = wave_lane(&inf.nav, &cfg.pathing, &[at, wps.iter().copied().find(|w| w.distance(at) > 2.0).unwrap_or(m.exit)], j, gen_k.rest_gap_m)[0];
                let Ok(sq) = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, from, &cfg.enemy.role, f.kinds.len(), cfg.enemy.hp, Side::Raider) else { continue };
                assign(&cfg.role, &mut inf, sq, &f.kinds);
                let hunt = lane.last().copied().unwrap_or(at);
                b.add_band(&cfg.ai, sq, f.kinds.len(), 1, lane);
                let bi = b.bands.len() - 1;
                b.bands[bi].role = f.role;
                b.wave_enters(&r, &mut inf, bi, hunt);
                out.band_max = out.band_max.max(f.kinds.len());
                out.plain_born += usize::from(f.role == BandRole::Rifles);
            }
        }
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |p| ground_y(&map, p), dt);
        let coax = b.coax_target(&r, &inf, &tank, ALL_ROUND_DEG);
        b.step(&r, &mut inf, &tank, coax, dt);
        garrison::tick(&mut inf, &mut houses, &map, None, cfg, &mut b, dt);
        t += dt;
        // the orders that set off
        if let Some(c) = b.command.as_ref() {
            // an attack repulsed: where, and when
            if c.repulsed > out.repulsed {
                out.repulsed = c.repulsed;
                if let Some(l) = c.lulls.last() {
                    repulses.push((l.0, t));
                }
            }
            for o in &c.orders {
                let key = (o.band, o.task.name(), if o.due_t.is_finite() { (o.due_t * 10.0) as i64 } else { -1 - o.band as i64 });
                if !seen_orders.contains(&key) {
                    seen_orders.push(key);
                    *out.orders.entry(o.task.name()).or_default() += 1;
                    // the next band sent against a fight where an attack was repulsed: how long after
                    if let Task::Hunt(p) | Task::Flank(p, _) = o.task
                        && let Some(k) = repulses.iter().position(|x| x.0.distance(p) <= gen_k.fight_m)
                    {
                        let gap = t - repulses.remove(k).1;
                        out.lull_min_s = Some(out.lull_min_s.map_or(gap, |x| x.min(gap)));
                    }
                    if matches!(o.task, Task::Flank(..)) && band_at(&inf, &b, o.band).is_some_and(|x| x.1 < sc.flank_min) {
                        out.flank_small += 1;
                    }
                }
            }
        }
        if t < next_sample {
            continue;
        }
        // once a second: who fights, who is near, who charges, who stands about
        next_sample = t + 1.0;
        let n = b.bands.len();
        engaged_ever.resize(n, false);
        gave_up.resize(n, false);
        moved_ever.resize(n, false);
        idle_run.resize(n, 0.0);
        anchors.resize(n, (Vec2::ZERO, t, false));
        falling.resize(n, false);
        let views: Vec<Option<(Vec2, usize, usize)>> = (0..n).map(|k| band_at(&inf, &b, k)).collect();
        let engaged = (0..n).filter(|&k| views[k].is_some() && b.bands[k].state == BandState::Engaged).count();
        let near = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter()).filter(|x| x.alive() && x.pos.distance(tank.pos) < sc.near_m).count();
        let charge: usize = (0..n)
            .filter(|&k| views[k].is_some())
            .map(|k| b.bands[k].parts.iter().enumerate().filter(|(i, p)| **p == Part::Charge && inf.squads[b.bands[k].squad].soldiers.get(*i).is_some_and(|x| x.alive())).count())
            .sum();
        (out.near_max, out.engaged_max, out.charge_max) = (out.near_max.max(near), out.engaged_max.max(engaged), out.charge_max.max(charge));
        let charge_stage: usize = (0..n.min(start0.len()))
            .filter(|&k| views[k].is_some())
            .map(|k| b.bands[k].parts.iter().enumerate().filter(|(i, p)| **p == Part::Charge && inf.squads[b.bands[k].squad].soldiers.get(*i).is_some_and(|x| x.alive())).count())
            .sum();
        out.charge_stage_max = out.charge_stage_max.max(charge_stage);
        if engaged > 0 {
            out.first_fight.get_or_insert(t);
            out.fight_s += 1.0;
        }
        let tasks: Vec<Option<Task>> = b.command.as_ref().map(|c| c.tasks.clone()).unwrap_or_default();
        // the stage's bands the general has sent to the fight at the tank, against the cap of the moment (§2.3)
        if let Some(c) = b.command.as_ref() {
            let here = |p: Vec2| p.distance(tank.pos) <= gen_k.fight_m;
            let sent: usize = (0..n.min(start0.len()))
                .filter(|&k| match tasks.get(k).copied().flatten() {
                    Some(Task::Hunt(p) | Task::Flank(p, _)) => here(p),
                    Some(Task::Reinforce(p)) => c.places.get(p).is_some_and(|x| here(x.at)),
                    _ => false,
                })
                .filter_map(|k| views[k].map(|v| v.1))
                .sum();
            let defending = c.places.iter().enumerate().any(|(i, p)| (matches!(p.kind, PlaceKind::Camp | PlaceKind::Depot) || Some(i) == c.radio_post) && p.at.distance(tank.pos) <= gen_k.commit_defend_m);
            let cap = commit_men(gen_k, commit_cap(gen_k, c.level, c.pressure, defending, c.repulsed), c.picture.known_men.max(gen_k.squad_men as usize));
            // the cap they were sent under: the highest of the last `known_s`, while the reports it counted still held
            caps.retain(|x| t - x.0 <= gen_k.known_s);
            caps.push((t, cap));
            let cap = caps.iter().map(|x| x.1).max().unwrap_or(cap);
            out.over_cap = out.over_cap.max(sent.saturating_sub(cap + gen_k.band_max as usize));
        }
        for k in 0..n {
            let Some((at, _, moving)) = views[k] else { continue };
            engaged_ever[k] |= b.bands[k].state == BandState::Engaged;
            gave_up[k] |= b.bands[k].yielded.is_some();
            // a retreat that ends: by a structure of the Horde, when one stands?
            let falls = b.bands[k].state == BandState::Retreating;
            if falling[k] && !falls
                && let Some(c) = b.command.as_ref()
            {
                let standing: Vec<Vec2> = (0..c.places.len()).filter(|&p| c.standing(p)).map(|p| c.places[p].at).collect();
                if !standing.is_empty() {
                    out.retreats.0 += 1;
                    out.retreats.1 += usize::from(standing.iter().any(|s| s.distance(at) <= sc.rally_m));
                }
            }
            falling[k] = falls;
            moved_ever[k] |= k >= start0.len() || start0[k].is_some_and(|p| p.distance(at) > MOVED_M);
            let still = b.bands[k].state == BandState::Calm && moving == 0;
            if engaged > 0 {
                alive_bs += 1.0;
                if still && at.distance(tank.pos) < SPECTATOR_M {
                    spect_bs += 1.0;
                }
            }
            // a patrol at ease on a round of two points or more that does not leave its spot
            let a = &mut anchors[k];
            if b.bands[k].state == BandState::Calm && b.bands[k].post == Post::Patrol && b.bands[k].wps.len() >= 2 && at.distance(a.0) <= sc.stuck_m {
                if !a.2 && t - a.1 >= sc.stuck_s {
                    a.2 = true;
                    out.stuck += 1;
                }
            } else {
                (a.0, a.1) = (at, t);
            }
            let sent = matches!(tasks.get(k).copied().flatten(), Some(Task::Hunt(_) | Task::Reinforce(_) | Task::Flank(..)));
            if sent {
                sent_bs += 1.0;
            }
            if sent && still {
                sent_idle_bs += 1.0;
                idle_run[k] += 1.0;
                out.idle_max_s = out.idle_max_s.max(idle_run[k]);
            } else {
                idle_run[k] = 0.0;
            }
        }
        // the stacks: bands at ease whose middles lie within stack_m of one's
        let calm: Vec<(Vec2, usize)> = (0..n).filter(|&k| b.bands[k].state == BandState::Calm).filter_map(|k| views[k].map(|v| (v.0, v.1))).collect();
        let mut best = (0usize, 0usize);
        for a in &calm {
            let group: Vec<&(Vec2, usize)> = calm.iter().filter(|c| c.0.distance(a.0) < sc.stack_m).collect();
            let found = (group.len(), group.iter().map(|c| c.1).sum::<usize>());
            if found > best {
                best = found;
            }
        }
        if best.0 >= 2 {
            out.stacked_s += 1.0;
        }
        if best > out.stack {
            out.stack = best;
        }
    }
    out.alive = (0..b.bands.len()).filter_map(|k| band_at(&inf, &b, k)).map(|x| x.1).sum();
    let surrendered = |wave: bool| (0..gave_up.len()).filter(|&k| gave_up[k] && b.bands.get(k).is_some_and(|x| x.wave == wave)).count();
    out.gave_up = (surrendered(false), surrendered(true));
    out.wave_out = b.bands.iter().filter(|x| x.wave && x.leaving.is_some()).count();
    out.never = (0..base.len()).filter(|&k| base[k].is_some() && !engaged_ever.get(k).copied().unwrap_or(false) && !moved_ever.get(k).copied().unwrap_or(false)).count();
    out.spectators = spect_bs / alive_bs.max(1.0);
    out.idle = sent_idle_bs / sent_bs.max(1.0);
    Ok(out)
}

/// Every stage of `sc`, on all the machine's cores; the stages in the order of [`StageCfg::stages`].
pub fn play_stages(cfg: &GameConfig, mc: &ModCfg, sc: &StageCfg) -> StageReport {
    let jobs = sc.stages();
    let out: Mutex<Vec<Option<Result<StagePlay, String>>>> = Mutex::new(vec![None; jobs.len()]);
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(jobs.len().max(1));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(look, seed, level)) = jobs.get(i) else { break };
                    let p = play_stage(cfg, mc, sc, look, seed, level);
                    if let Ok(mut o) = out.lock() {
                        o[i] = Some(p);
                    }
                }
            });
        }
    });
    let mut rep = StageReport::default();
    for p in out.into_inner().unwrap_or_default().into_iter().flatten() {
        match p {
            Ok(p) => rep.plays.push(p),
            Err(e) => rep.failed.push(e),
        }
    }
    rep
}

/// Reads target `t` off `rep`.
///
/// ```
/// use rustline::bench::stage::{check, StageMeasure, StagePlay, StageReport, StageTarget};
/// let play = |level: u8, near: usize| StagePlay { look: "verde".into(), seed: 3, level, side_m: 200.0, places: 9, bands: 5, men: 60, band_max: 20,
///     orders: [("caccia", 2)].into(), first_fight: Some(40.0), fight_s: 90.0, engaged_max: 3, near_max: near, charge_max: 12, charge_stage_max: 6, stack: (3, 40),
///     stacked_s: 100.0, spectators: 0.2, idle: 0.3, idle_max_s: 50.0, flank_small: 0, plain_born: 0, stuck: 0, repulsed: 1, retreats: (4, 4),
///     lull_min_s: Some(45.0), over_cap: 0, gave_up: (1, 0), wave_out: 2, never: 1, waves: 4, alive: 30 };
/// let rep = StageReport { plays: vec![play(1, 39), play(3, 70)], failed: Vec::new() };
/// let t = StageTarget { id: "G3".into(), what: "w".into(), measure: StageMeasure::ViciniMax, level: Some(1), min: None, max: Some(24.0) };
/// let c = check(&t, &rep, 3);
/// assert!(!c.ok && c.value == Some(39.0));
/// let c = check(&StageTarget { level: Some(3), max: Some(70.0), ..t.clone() }, &rep, 3);
/// assert!(c.ok);
/// let c = check(&StageTarget { measure: StageMeasure::OrdiniMin, level: None, min: Some(2.0), max: None, ..t }, &rep, 3);
/// assert!(c.ok && c.value == Some(2.0));
/// ```
pub fn check(t: &StageTarget, rep: &StageReport, stack_bands: usize) -> StageCheck {
    let plays: Vec<&StagePlay> = rep.plays.iter().filter(|p| t.level.is_none_or(|l| p.level == l)).collect();
    let top = |f: &dyn Fn(&StagePlay) -> f32| plays.iter().map(|p| (f(p), p.label())).max_by(|a, b| a.0.total_cmp(&b.0));
    let found: Option<(f32, String)> = match t.measure {
        StageMeasure::BandaMax => top(&|p| p.band_max as f32),
        StageMeasure::CaricaMax => top(&|p| p.charge_max as f32),
        StageMeasure::CaricaTappaMax => top(&|p| p.charge_stage_max as f32),
        StageMeasure::ViciniMax => top(&|p| p.near_max as f32),
        StageMeasure::FermiMaxS => top(&|p| p.idle_max_s),
        StageMeasure::Ammassi => (!plays.is_empty()).then(|| (plays.iter().filter(|p| p.stack.0 >= stack_bands).count() as f32, format!("su {}", plays.len()))),
        StageMeasure::AggiraPochi => (!plays.is_empty()).then(|| (plays.iter().map(|p| p.flank_small).sum::<usize>() as f32, format!("su {} tappe", plays.len()))),
        StageMeasure::SenzaSpecialista => (!plays.is_empty()).then(|| (plays.iter().map(|p| p.plain_born).sum::<usize>() as f32, format!("su {} tappe", plays.len()))),
        StageMeasure::PattuglieFerme => (!plays.is_empty()).then(|| (plays.iter().map(|p| p.stuck).sum::<usize>() as f32, format!("su {} tappe", plays.len()))),
        StageMeasure::RitirateAStruttura => {
            let (ended, home) = plays.iter().fold((0, 0), |a, p| (a.0 + p.retreats.0, a.1 + p.retreats.1));
            (ended > 0).then(|| (home as f32 / ended as f32, format!("{home} su {ended} ritirate")))
        }
        StageMeasure::OltreTetto => top(&|p| p.over_cap as f32),
        StageMeasure::ReseOndata => top(&|p| p.gave_up.1 as f32),
        StageMeasure::PausaMinS => plays.iter().filter_map(|p| p.lull_min_s.map(|s| (s, p.label()))).min_by(|a, b| a.0.total_cmp(&b.0)),
        StageMeasure::OrdiniMin => {
            let met: Vec<&&StagePlay> = plays.iter().filter(|p| p.first_fight.is_some()).collect();
            let none = met.iter().filter(|p| p.orders_n() == 0).count();
            met.iter().map(|p| (p.orders_n() as f32, format!("{}; senza ordini {none} tappe su {}", p.label(), met.len()))).min_by(|a, b| a.0.total_cmp(&b.0))
        }
    };
    let (value, note) = match found {
        Some((v, n)) => (Some(v), n),
        None => (None, "nessuna tappa da leggere".to_owned()),
    };
    let ok = value.is_some_and(|v| t.min.is_none_or(|a| v >= a - 1e-6) && t.max.is_none_or(|z| v <= z + 1e-6));
    StageCheck { target: t.clone(), value, note, ok }
}

/// What each target of `[stage]` reads off `rep`.
pub fn checks(sc: &StageCfg, rep: &StageReport) -> Vec<StageCheck> {
    sc.target.iter().map(|t| check(t, rep, sc.stack_bands)).collect()
}

/// The stages as Markdown: the targets, green or red, then a row for each stage.
pub fn stage_md(sc: &StageCfg, rep: &StageReport) -> String {
    let checks = checks(sc, rep);
    let ok = checks.iter().filter(|c| c.ok).count();
    let num = |v: f32| if (v - v.round()).abs() < 1e-4 { format!("{v:.0}") } else { format!("{v:.1}").replace('.', ",") };
    let mut s = String::new();
    let _ = writeln!(s, "# Banco di prova: la tappa\n");
    let _ = writeln!(
        s,
        "L'Orda gioca {} tappe a moduli intere ({} s l'una, {} passi al secondo) contro un giocatore che non può morire: il carro risale la strada, si ferma se una banda combatte entro {} m, le squadre lo seguono. Misura come si muove l'Orda e che cosa ordina il generale, non chi vince (`design/ia-generale.md` §7).\n",
        rep.plays.len(),
        num(sc.run_s),
        num(sc.step_hz),
        num(sc.halt_m)
    );
    let _ = writeln!(s, "**{ok} verdi, {} rossi su {}.**\n", checks.len() - ok, checks.len());
    let _ = writeln!(s, "| | Id | Obiettivo | Misura | Livello | Valore | Atteso |");
    let _ = writeln!(s, "|---|---|---|---|---|---:|---|");
    for c in &checks {
        let t = &c.target;
        let range = match (t.min, t.max) {
            (Some(a), Some(z)) => format!("{} – {}", num(a), num(z)),
            (Some(a), None) => format!("almeno {}", num(a)),
            (None, Some(z)) => format!("al più {}", num(z)),
            (None, None) => String::new(),
        };
        let value = c.value.map_or_else(|| c.note.clone(), |v| format!("{} ({})", num(v), c.note));
        let level = t.level.map_or_else(|| "tutti".to_owned(), |l| l.to_string());
        let _ = writeln!(s, "| {} | {} | {} | {} | {level} | {value} | {range} |", if c.ok { "🟢" } else { "🔴" }, t.id, t.what, t.measure.name());
    }
    let _ = writeln!(s, "\n## Le tappe\n");
    let _ = writeln!(
        s,
        "| Aspetto | Seme | Liv. | Bande | Predoni | Banda più grande | Ordini | Primo scontro s | Bande in scontro | Entro {} m | In carica | In carica, bande della tappa | Ammasso: bande, uomini | Ammasso s | Spettatrici | Mandate e ferme | Ferme al più s | Aggira a pochi | Senza specialista | Pattuglie bloccate | Attacchi respinti | Ritirate: finite, a una struttura | Pausa più corta s | Oltre il tetto | Rese: tappa, ondata | Ondate uscite dal bordo | Mai mosse | Vivi alla fine |",
        num(sc.near_m)
    );
    let _ = writeln!(s, "|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---|---:|---:|---:|");
    for p in &rep.plays {
        let orders = if p.orders.is_empty() { "0".to_owned() } else { format!("{} ({})", p.orders_n(), p.orders.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")) };
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} | {} | {orders} | {} | {} | {} | {} | {} | {}, {} | {} | {:.0}% | {:.0}% | {} | {} | {} | {} | {} | {}, {} | {} | {} | {}, {} | {} | {} | {} |",
            p.look,
            p.seed,
            p.level,
            p.bands,
            p.men,
            p.band_max,
            p.first_fight.map_or_else(|| "mai".to_owned(), |t| format!("{t:.0}")),
            p.engaged_max,
            p.near_max,
            p.charge_max,
            p.charge_stage_max,
            p.stack.0,
            p.stack.1,
            num(p.stacked_s),
            p.spectators * 100.0,
            p.idle * 100.0,
            num(p.idle_max_s),
            p.flank_small,
            p.plain_born,
            p.stuck,
            p.repulsed,
            p.retreats.0,
            p.retreats.1,
            p.lull_min_s.map_or_else(|| "—".to_owned(), |s| format!("{s:.0}")),
            p.over_cap,
            p.gave_up.0,
            p.gave_up.1,
            p.wave_out,
            p.never,
            p.alive
        );
    }
    if !rep.failed.is_empty() {
        let _ = writeln!(s, "\nTappe non nate: {}.", rep.failed.join("; "));
    }
    s
}
