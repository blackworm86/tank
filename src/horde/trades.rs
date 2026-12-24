//! The Horde's trades (P15, the director: "Sì, i mestieri, e ne aggiungeremo altri dopo aver finito il porting";
//! js/content/base/enemies.js `HORDE_SPECIAL`, `enemyThink`, `bombFire`, `flameFire`, `biteFire`, `enemyOnKill`,
//! js/systems/unitstep.js `fire` for the rocket and the mortar @35266ce).
//!
//! A trade is a unit of `data/base/units.toml` (`unit.r_*`, `unit.dog`) a raider of a band is given
//! ([`assign`]): its colour, pace and integrity, its weapon (`weapon.<id>`) and its traits. Nothing here asks a man
//! for his unit's name: what he does comes from his weapon's `kind` and his unit's `traits` (ADR-0002 §5), so a trade
//! added to `data/` with known traits and a known kind of weapon works with no code.
//!
//! - **The weapon.** A rifle or a machine gun (`bullet`: the machine gunner, the sniper, the rabble's pistol) is fired by
//!   the fight like any raider's. The others are fired here, each fixed step, standing (unless the weapon has
//!   `fires_moving`), every `interval_s` ±15 %:
//!   - `rpg`: a rocket at `rpg_speed` toward the foe's chest ±0.75 m, our tank first (its distance counts 0.15 of a
//!     man's), bursting where it meets something ([`super::fire::Volley`]: our men round it, our tank by its face);
//!   - `mortar`: a bomb lobbed on call, `mortar_scatter` off, on the nearest foe between `min_range_m` and its reach
//!     that a man of its band sees (design/enemy-ai.md §5.3);
//!   - `bomb`: within its reach of a foe (our tank's hull, or a man) the charge goes off on him: he dies, the blast
//!     hurts round him; killed before, it still goes off, `bomb_dead_k` of it in `bomb_dead_blast`;
//!   - `flame`: a cone of `flame_cone` each side of the foe, its reach long: our men in it burn (less toward its end)
//!     and are pinned, our tank takes `flame_veh_k`;
//!   - `bite`: one of our men within its reach (never a hull, `no_vehicles`).
//! - **The moves** (once his band fights, `BandState::Engaged` or `Searching`; before that he walks with it):
//!   - `charge`: straight at the foe, a kamikaze at our tank when it is within 45 m; with `beast` (the dogs) the
//!     nearest of our men its side sees within `dog_hunt` or smells within `dog_nose`, and with none only hulls about
//!     it keeps `dog_keep` off them;
//!   - `close_m`: to that distance of the foe, then it stands;
//!   - `perch`: a high post within `perch_r` of home that sees the foe, and there it stays and shoots;
//!   - `stay`: at home (within 5 m), whatever happens.
//!
//! The fight's own plan leaves such a man be (`RoleDef::own_moves`); a hull bearing down on him he still dives from.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use super::fire::{Round, Volley, WKind, launch};
use crate::presentation::sound::{Sfx, SfxKind};
use super::rule;
use crate::{
    config::GameConfig,
    content::data::Content,
    systems::{
        ai::{AiCfg, BandState},
        combat::{Battle, sees},
        fx::{Fx, FxCfg},
        garrison::{rocket_clear, rocket_muzzle},
        infantry::{Infantry, RoleDef, Side},
        pathing::{NavGrid, PathCfg},
        tank::Tank,
    },
    world::VoxelMap,
};

/// The traits that move a man on their own once his band fights (with `close_m`): the fight's plan leaves him be.
pub const OWN_MOVES: [&str; 4] = ["charge", "perch", "stay", "beast"];

/// How far a kamikaze looks for our tank to run at, metres (js `nearestFriendVeh(e, 45)`).
const BOMBER_HULL_M: f32 = 45.0;
/// How far from home a man that stays may stand, metres (js enemyThink `stay`).
const STAY_M: f32 = 5.0;

/// The weapon a trade fires itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arm {
    /// A rifle or a machine gun: the fight fires it.
    Gun,
    /// A rocket from the shoulder.
    Rocket,
    /// A mortar.
    Mortar,
    /// A charge on his chest.
    Bomb,
    /// A flamethrower.
    Flame,
    /// Teeth.
    Bite,
}

/// A trade: what its weapon and its traits make of a man (`unit.<id>`, `weapon.<id>`).
#[derive(Clone, Debug, PartialEq)]
pub struct Trade {
    /// Its unit's id.
    pub id: String,
    /// Its weapon.
    pub arm: Arm,
    /// The weapon's reach and least range, metres.
    pub range: f32,
    /// See `range`.
    pub min: f32,
    /// Its damage, seconds between shots, its blast (m).
    pub damage: f32,
    /// See `damage`.
    pub interval: f32,
    /// See `damage`.
    pub blast: f32,
    /// It fires on the move, never at a hull.
    pub fires_moving: bool,
    /// See `fires_moving`.
    pub no_vehicles: bool,
    /// Its traits: it charges, hunts as a beast, perches, stays; the distance it closes to.
    pub charge: bool,
    /// See `charge`.
    pub beast: bool,
    /// See `charge`.
    pub perch: bool,
    /// See `charge`.
    pub stay: bool,
    /// See `charge`.
    pub close: Option<f32>,
}

impl Trade {
    /// `unit.<id>` and its weapon; `None` for a unit that is not in `data/` or has no weapon there.
    pub fn of(c: &Content, id: &str) -> Option<Self> {
        let u = c.entry("unit", id)?;
        let w = c.entry("weapon", u.text("weapon")?)?;
        let arm = match w.text("kind")? {
            "rpg" => Arm::Rocket,
            "mortar" => Arm::Mortar,
            "bomb" => Arm::Bomb,
            "flame" => Arm::Flame,
            "bite" => Arm::Bite,
            _ => Arm::Gun,
        };
        let traits: Vec<&str> = u.fields.get("traits").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|t| t.as_str()).collect()).unwrap_or_default();
        let has = |t: &str| traits.contains(&t);
        let n = |k: &str| w.num(k).unwrap_or(0.0) as f32;
        let flag = |k: &str| w.fields.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        Some(Self {
            id: id.into(),
            arm,
            range: n("range_m"),
            min: n("min_range_m"),
            damage: n("damage"),
            interval: n("interval_s").max(0.1),
            blast: n("blast_m"),
            fires_moving: flag("fires_moving"),
            no_vehicles: flag("no_vehicles"),
            charge: has("charge"),
            beast: has("beast"),
            perch: has("perch"),
            stay: has("stay"),
            close: u.num("close_m").map(|v| v as f32),
        })
    }

    /// Whether it moves on its own once its band fights.
    pub fn own_moves(&self) -> bool {
        self.charge || self.perch || self.stay || self.close.is_some()
    }
}

/// The trades' rules (`rules.horde`, `rules.jobs`, `rules.soldiers`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TradeRules {
    /// `dog_hunt`, `dog_nose`, `dog_keep`.
    pub dog_hunt: f32,
    /// See `dog_hunt`.
    pub dog_nose: f32,
    /// See `dog_hunt`.
    pub dog_keep: f32,
    /// `rpg_speed`, `mortar_scatter`.
    pub rpg_speed: f32,
    /// See `rpg_speed`.
    pub mortar_scatter: f32,
    /// `bomb_dead_k`, `bomb_dead_blast`.
    pub bomb_dead_k: f32,
    /// See `bomb_dead_k`.
    pub bomb_dead_blast: f32,
    /// `flame_cone`, `flame_veh_k`.
    pub flame_cone: f32,
    /// See `flame_cone`.
    pub flame_veh_k: f32,
    /// A flamethrower needs a sight of a foe this far over his chest, metres: the flame is thrown over a wall.
    pub flame_over_m: f32,
    /// `perch_r`.
    pub perch_r: f32,
}

impl TradeRules {
    /// Read from the content.
    pub fn from_content(c: &Content) -> Self {
        Self {
            dog_hunt: rule(c, "jobs", "dog_hunt"),
            dog_nose: rule(c, "jobs", "dog_nose"),
            dog_keep: rule(c, "jobs", "dog_keep"),
            rpg_speed: rule(c, "horde", "rpg_speed"),
            mortar_scatter: rule(c, "soldiers", "mortar_scatter"),
            bomb_dead_k: rule(c, "horde", "bomb_dead_k"),
            bomb_dead_blast: rule(c, "horde", "bomb_dead_blast"),
            flame_cone: rule(c, "horde", "flame_cone"),
            flame_veh_k: rule(c, "horde", "flame_veh_k"),
            flame_over_m: rule(c, "horde", "flame_over_m"),
            perch_r: rule(c, "horde", "perch_r"),
        }
    }
}

/// A tradesman's own state: his home (where he was first seen), his high post, when he last looked for his way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Man {
    home: Vec2,
    post: Option<Vec2>,
    post_t: f32,
    path_t: f32,
}

/// The trades of the roles (by their index in `[[role]]`), the rules, each tradesman's state.
#[derive(Resource, Clone, Debug, Default)]
pub struct Trades {
    /// The trade of each role; `None` for a role of ours or one with no unit in `data/`.
    pub by_role: Vec<Option<Trade>>,
    /// See [`TradeRules`].
    pub rules: TradeRules,
    men: HashMap<(usize, usize), Man>,
    gone: HashSet<(usize, usize)>,
    t: f32,
    dice: u32,
    /// Charges gone off, rockets and bombs fired, flames, bites (for the tests and the console).
    pub fired: [u32; 5],
    /// The sounds of this step, where they were made: a rocket launched, a mortar's round sent (js unitstep.js:728,
    /// :733), for [`work`] to play.
    pub sounds: Vec<(SfxKind, Vec2)>,
}

impl Trades {
    /// The roles' trades from the content.
    pub fn new(c: &Content, roles: &[RoleDef]) -> Self {
        let by_role = roles.iter().map(|r| if r.id.starts_with("r_") || r.id == "dog" { Trade::of(c, &r.id) } else { None }).collect();
        Self { by_role, rules: TradeRules::from_content(c), dice: 0x7ade_5eed, ..Default::default() }
    }

    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// Gives the men of squad `s` the trades `kinds`, the first man the first (the rest keep theirs): his role and his
/// integrity, the trade's share of a rifleman's (`RoleDef::hp_k`). A trade not among the `[[role]]` is left out, with
/// a line on the console.
pub fn assign(roles: &[RoleDef], inf: &mut Infantry, s: usize, kinds: &[&str]) {
    let Some(q) = inf.squads.get_mut(s) else { return };
    for (m, kind) in q.soldiers.iter_mut().zip(kinds) {
        let Some(role) = roles.iter().position(|r| r.id == *kind) else {
            eprintln!("rustline orda: il mestiere {kind} non è tra i [[role]] di config/game.toml");
            continue;
        };
        let k = roles[role].hp_k / roles[m.role].hp_k.max(0.01);
        m.role = role;
        m.max_hp *= k;
        m.hp *= k;
    }
}

/// The men of a squad of quality `q` (1-5) under doctrine `doc`, `n` of them, the leader first (js doctrine.js
/// `squadKinds`): the rabble a mob with a few rifles; the raiders rifles, a machine gun, rockets; the veterans a
/// sniper; the élite flamers. The Rats mix in rabble and bring two dogs most times, the Cult kamikazes and flamers.
pub fn squad_kinds(q: u8, doc: &str, n: usize, roll: &mut impl FnMut() -> f32) -> Vec<&'static str> {
    let t: &[&'static str] = match q {
        1 => &["r_rabble", "r_rifle", "r_rabble", "r_rabble", "r_rifle", "r_rabble", "r_rabble", "r_rifle"],
        2 => &["r_mg", "r_rifle", "r_rpg", "r_rifle", "r_rifle", "r_rifle", "r_rpg", "r_rifle"],
        3 => &["r_mg", "r_rifle", "r_rifle", "r_rpg", "r_rifle", "r_mg", "r_rifle", "r_rpg"],
        4 => &["r_mg", "r_rifle", "r_rpg", "r_sniper", "r_rifle", "r_rpg", "r_mg", "r_rifle"],
        5 => &["r_mg", "r_flame", "r_rpg", "r_rifle", "r_rpg", "r_sniper", "r_rifle", "r_flame"],
        _ => &[],
    };
    let (rab, bomb, flame, dogs) = match doc {
        "ratti" => (0.4, false, false, true),
        "culto" => (0.0, true, true, false),
        _ => (0.0, false, false, false),
    };
    let mut out = vec!["r_rifle"];
    for i in 1..n {
        let mut k = t.get((i - 1) % t.len().max(1)).copied().unwrap_or("r_rifle");
        if rab > 0.0 && k == "r_rifle" && roll() < rab {
            k = "r_rabble";
        }
        if bomb && k == "r_rifle" && q <= 3 && roll() < 0.3 {
            k = "r_bomber";
        }
        if flame && k == "r_rifle" && q >= 3 && roll() < 0.25 {
            k = "r_flame";
        }
        out.push(k);
    }
    if dogs && roll() < 0.6 {
        out.extend(["dog", "dog"]);
    }
    out
}

/// A squad sent to hunt our tank (the hunter waves): rifles past the leader become rocket men, from the back, till
/// `share` of its men carry rockets (`horde.hunter_rpg`; the director, 2026-12-17: the tank alone must fear them).
///
/// ```
/// use rustline::horde::trades::hunters;
/// let mut k = vec!["r_rifle", "r_mg", "r_rifle", "r_rpg", "r_rifle", "r_rifle"];
/// hunters(&mut k, 0.5);
/// assert_eq!(k, ["r_rifle", "r_mg", "r_rifle", "r_rpg", "r_rpg", "r_rpg"]);
/// ```
///
/// The riflemen first, then the rabble: a band of the lowest quality is mostly rabble, and by its riflemen alone a
/// wave of 8 carried 2 rockets, not 5 (the run's first sectors, design/bilanciamento.md «La curva dei settori»).
///
/// ```
/// use rustline::horde::trades::hunters;
/// let mut k = vec!["r_rifle", "r_rabble", "r_rifle", "r_rabble", "r_rabble", "r_rifle", "r_rabble", "r_rabble"];
/// hunters(&mut k, 0.6);
/// assert_eq!(k.iter().filter(|k| **k == "r_rpg").count(), 5);
/// assert_eq!(k[0], "r_rifle", "the leader keeps his rifle");
/// ```
pub fn hunters(kinds: &mut [&'static str], share: f32) {
    let want = (kinds.len() as f32 * share).round() as usize;
    let mut have = kinds.iter().filter(|k| **k == "r_rpg").count();
    for from in ["r_rifle", "r_rabble"] {
        for k in kinds.iter_mut().skip(1).rev() {
            if have >= want {
                return;
            }
            if *k == from {
                *k = "r_rpg";
                have += 1;
            }
        }
    }
}

/// The men a camp of tier `tier` adds to its squad (js enemies.js `campExtras`, its vehicles apart): a pack of dogs
/// half the time, a kamikaze, a sniper, from tier 2 a mortar and most times a flamer.
pub fn camp_extras(tier: u8, roll: &mut impl FnMut() -> f32) -> Vec<&'static str> {
    let t = f32::from(tier.max(1));
    let mut out = Vec::new();
    if roll() < 0.5 {
        out.extend(std::iter::repeat_n("dog", 2 + tier.max(1) as usize));
    }
    if roll() < 0.3 + t * 0.15 {
        out.push("r_bomber");
    }
    if roll() < 0.35 + t * 0.15 {
        out.push("r_sniper");
    }
    if tier >= 2 {
        out.push("r_mortar");
        if roll() < 0.6 {
            out.push("r_flame");
        }
    }
    out
}

/// A roaming patrol's men and their quality (js enemies.js `patrolKinds`, its vehicles apart:
/// [`crate::horde::patrol_vehicles`] with the same `r`): the first patrol plain riflemen; else by `r` a bike gang (no men),
/// a rifleman and a pack of dogs or a mob of rabble (quality 1), from tier 2 an assault squad, from tier 3 two riflemen
/// with their scrap tank; else a squad of the tier's quality, one man more than `n`.
///
/// ```
/// use rustline::horde::trades::patrol_kinds;
/// let mut roll = || 0.5_f32;
/// assert!(patrol_kinds(1, 0.1, false, 2, &mut roll).0.is_empty(), "a bike gang goes without men");
/// assert_eq!(patrol_kinds(1, 0.2, false, 2, &mut roll), (vec!["r_rifle", "dog", "dog", "dog", "dog"], 1));
/// assert_eq!(patrol_kinds(2, 0.5, false, 2, &mut roll).0, vec!["r_rifle", "r_rifle", "r_flame", "r_bomber", "r_rpg"]);
/// assert_eq!(patrol_kinds(3, 0.65, false, 2, &mut roll).0, vec!["r_rifle", "r_rifle"]);
/// assert_eq!(patrol_kinds(1, 0.9, false, 2, &mut roll).0.len(), 3);
/// assert_eq!(patrol_kinds(1, 0.1, true, 3, &mut roll).0, vec!["r_rifle"; 3]);
/// ```
pub fn patrol_kinds(tier: u8, r: f64, first: bool, n: usize, roll: &mut impl FnMut() -> f32) -> (Vec<&'static str>, u8) {
    let t = tier.max(1) as usize;
    if first {
        return (vec!["r_rifle"; n], tier);
    }
    if r < 0.18 {
        return (Vec::new(), tier);
    }
    if r < 0.34 {
        let mut v = vec!["r_rifle"];
        v.extend(std::iter::repeat_n("dog", 3 + t));
        return (v, 1);
    }
    if r < 0.48 {
        let mut v = vec!["r_rifle"];
        v.extend(std::iter::repeat_n("r_rabble", 4 + 2 * t));
        return (v, 1);
    }
    if r < 0.62 && tier >= 2 {
        return (vec!["r_rifle", "r_rifle", "r_flame", "r_bomber", "r_rpg"], tier);
    }
    if r < 0.7 && tier >= 3 {
        return (vec!["r_rifle", "r_rifle"], tier);
    }
    (squad_kinds(tier, "orda", n + 1, roll), tier)
}

/// A hunter wave's men (js enemies.js `waveKinds`, its vehicles apart: `crate::horde::wave_vehicles` with the same
/// `r`): a squad of its quality, and by the wave's flavour a pack of dogs, a mob of rabble or, from tier 2, a flamer.
pub fn wave_kinds(q: u8, doc: &str, n: usize, wave_n: u32, tier: u8, r: f64, roll: &mut impl FnMut() -> f32) -> Vec<&'static str> {
    let mut out = squad_kinds(q, doc, n, roll);
    match (wave_n + (r * 3.0).floor() as u32) % 5 {
        0 => out.extend(std::iter::repeat_n("dog", 3 + tier as usize)),
        2 => out.extend(std::iter::repeat_n("r_rabble", 4 + 2 * tier as usize)),
        4 if tier >= 2 => out.push("r_flame"),
        _ => {}
    }
    out
}

/// What the work of a step reads.
pub struct Ctx<'a> {
    /// `[ai]`, `[pathing]`, `[fx]`.
    pub ai: &'a AiCfg,
    /// See `ai`.
    pub pc: &'a PathCfg,
    /// See `ai`.
    pub fx: &'a FxCfg,
    /// The eye's height over the feet, metres.
    pub eye_m: f32,
    /// Our tank's half width, metres (a charge goes off this much nearer its middle).
    pub tank_half_w: f32,
    /// The voxels a rocket must clear on its way out (its own building's walls), and how near the target it may
    /// strike something (`[infantry.garrison] rocket_clear_end`); none, no check.
    pub map: Option<&'a VoxelMap>,
    /// See `map`.
    pub clear_end: f32,
    /// `[combat]`: the aim a man takes before he fires (crate::systems::infantry::Soldier::take_aim).
    pub combat: &'a crate::systems::combat::CombatCfg,
}

/// One of our own the trades can reach: where, his chest, whether a hull, and whether that hull is our tank (else
/// one of our transports, `Battle::carriers`).
#[derive(Clone, Copy, Debug)]
struct Foe {
    at: Vec2,
    chest: Vec3,
    hull: bool,
    tank: bool,
    /// Seen only within this, metres: one of ours in his optical camouflage (design/ratti-nuove-unita.md §2).
    veil_m: f32,
}

/// Each fixed step, after the fight: the tradesmen move as their trades say, fire their weapons, and a killed
/// kamikaze's charge goes off.
#[allow(clippy::too_many_arguments)]
pub fn work(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    mut trades: ResMut<Trades>,
    battle: Option<ResMut<Battle>>,
    inf: Option<ResMut<Infantry>>,
    mut volley: ResMut<Volley>,
    (tanks, fx, sfx, map): (Query<&Tank>, Option<ResMut<Fx>>, Option<ResMut<Messages<Sfx>>>, Option<Res<VoxelMap>>),
) {
    let (Some(c), Some(mut b), Some(mut inf)) = (content, battle, inf) else { return };
    if trades.by_role.len() != cfg.role.len() {
        *trades = Trades::new(&c, &cfg.role);
    }
    let ctx = Ctx {
        ai: &cfg.ai,
        pc: &cfg.pathing,
        fx: &cfg.fx,
        eye_m: cfg.combat.eye_m,
        tank_half_w: cfg.tank.half_width_m,
        map: map.as_deref(),
        clear_end: cfg.infantry.garrison.rocket_clear_end,
        combat: &cfg.combat,
    };
    let mut fx = fx;
    step(&mut trades, &ctx, &mut b, &mut inf, tanks.single().ok(), &mut volley, fx.as_deref_mut(), time.delta_secs());
    let sounds = std::mem::take(&mut trades.sounds);
    if let Some(mut out) = sfx {
        for (k, at) in sounds {
            out.write(Sfx::at(k, at));
        }
    }
}

/// The work of one step (see [`work`]).
#[allow(clippy::too_many_arguments)]
pub fn step(tr: &mut Trades, r: &Ctx, b: &mut Battle, inf: &mut Infantry, tank: Option<&Tank>, volley: &mut Volley, mut fx: Option<&mut Fx>, dt: f32) {
    tr.t += dt;
    let now = tr.t;
    // the bands told to support (design/ia-generale.md §2.1): their squad and the point, while the task lasts
    let supports: Vec<(usize, Vec2)> = b.bands.iter().filter_map(|x| x.support.filter(|p| b.t <= p.1).map(|p| (x.squad, p.0))).collect();
    // our own: the men alive, the tank while it lives
    let mut foes: Vec<Foe> = Vec::new();
    for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player) {
        for (i, m) in q.soldiers.iter().enumerate().filter(|(_, m)| m.on_field()) {
            let veil_m = b.cloaked.get(&(s, i)).copied().unwrap_or(f32::INFINITY);
            foes.push(Foe { at: m.pos, chest: Vec3::new(m.pos.x, m.y + 1.1, m.pos.y), hull: false, tank: false, veil_m });
        }
    }
    if let Some(t) = tank.filter(|_| b.tank_hp > 0.0) {
        foes.push(Foe { at: t.pos, chest: Vec3::new(t.pos.x, t.y + 1.2, t.pos.y), hull: true, tank: true, veil_m: f32::INFINITY });
    }
    // our transports: the rocket's and the kamikaze's too (their bursts reach the hull through `fire::fly_rounds`)
    for h in &b.carriers {
        foes.push(Foe { at: h.at.xz(), chest: h.at, hull: true, tank: false, veil_m: f32::INFINITY });
    }
    for s in 0..inf.squads.len() {
        if inf.squads[s].side != Side::Raider {
            continue;
        }
        let band = b.bands.iter().find(|bd| bd.squad == s);
        let fights = band.is_some_and(|bd| matches!(bd.state, BandState::Engaged | BandState::Searching));
        let known = band.and_then(|bd| bd.contact).map(|c| c.at);
        let known_err = band.and_then(|bd| bd.contact).map_or(0.0, |c| c.err_m);
        for i in 0..inf.squads[s].soldiers.len() {
            let role = inf.squads[s].soldiers[i].role;
            let Some(trade) = tr.by_role.get(role).cloned().flatten() else { continue };
            if trade.arm == Arm::Gun && !trade.own_moves() {
                continue;
            }
            let m = &inf.squads[s].soldiers[i];
            // a man who has surrendered plies no trade (design/ia-generale.md §2.5)
            if m.yielded {
                continue;
            }
            let (pos, y, moving, alive) = (m.pos, m.y, m.moving(), m.alive());
            // killed: a charge still goes off (js enemyOnKill), once
            if !alive {
                if trade.arm == Arm::Bomb && tr.gone.insert((s, i)) {
                    let (dmg, blast) = (trade.damage * tr.rules.bomb_dead_k, tr.rules.bomb_dead_blast);
                    go_off(volley, Vec3::new(pos.x, y + 0.9, pos.y), dmg, blast);
                    tr.fired[0] += 1;
                    println!("rustline orda: un kamikaze ucciso, la carica scoppia a {:.0} {:.0}", pos.x, pos.y);
                }
                continue;
            }
            let me = *tr.men.entry((s, i)).or_insert(Man { home: pos, post: None, post_t: -99.0, path_t: -99.0 });
            let eye = Vec3::new(pos.x, y + r.eye_m, pos.y);
            let nav = &inf.nav;
            // the flame is thrown over a wall: its man needs a sight of the foe's head-high, not his chest (design/
            // bilanciamento.md R14)
            let over = if trade.arm == Arm::Flame { Vec3::Y * tr.rules.flame_over_m } else { Vec3::ZERO };
            let seen = |f: &Foe| f.at.distance(pos) <= f.veil_m && sees(nav, eye, f.chest + over);
            // the foe it sees nearest (a rocket man counts our tank's distance 0.15 of a man's)
            let k = |f: &Foe| f.at.distance_squared(pos) * if trade.arm == Arm::Rocket && f.hull { 0.15 } else { 1.0 };
            let target = foes.iter().filter(|f| !(trade.no_vehicles && f.hull) && !(trade.arm == Arm::Flame && f.hull && !f.tank) && seen(f)).min_by(|a, c| k(a).total_cmp(&k(c))).copied();
            // ---- the moves
            let mut want: Option<Vec2> = None;
            let mut halt = false;
            if fights && trade.own_moves() {
                let goal = target.map(|f| f.at).or(known);
                if trade.charge {
                    let mut t = goal;
                    let mut keep_off = None;
                    if trade.arm == Arm::Bomb {
                        // F5 (design/percezione-informazione.md §6.3): a hull he sees, or the one his band's contact
                        // points at (within its error and the hull's length), never one nobody told him of
                        let told = |f: &Foe| known.is_some_and(|k| k.distance(f.at) <= known_err + r.ai.perception.bomber_told_m);
                        if let Some(h) = foes.iter().find(|f| f.hull && f.at.distance(pos) < BOMBER_HULL_M && (seen(f) || told(f))) {
                            t = Some(h.at);
                        }
                    } else if trade.beast {
                        // the nearest of our men its side sees within dog_hunt, or it smells within dog_nose
                        let prey = foes
                            .iter()
                            .filter(|f| !f.hull)
                            .filter(|f| {
                                let d = f.at.distance(pos);
                                d < tr.rules.dog_hunt && (d <= tr.rules.dog_nose || seen(f))
                            })
                            .min_by(|a, c| a.at.distance_squared(pos).total_cmp(&c.at.distance_squared(pos)));
                        match prey {
                            Some(p) => t = Some(p.at),
                            None => {
                                // only hulls about: it keeps dog_keep off them, nose toward the last sighting
                                t = None;
                                keep_off = foes.iter().find(|f| f.hull && f.at.distance(pos) < tr.rules.dog_keep).map(|f| f.at);
                                if keep_off.is_none()
                                    && let Some(g) = goal
                                {
                                    let d = g.distance(pos);
                                    if d > tr.rules.dog_keep + 2.0 {
                                        want = Some(pos + (g - pos) * ((d - tr.rules.dog_keep) / d));
                                    } else {
                                        halt = true;
                                    }
                                }
                            }
                        }
                    }
                    if let Some(h) = keep_off {
                        want = Some(h + (pos - h).normalize_or(Vec2::X) * (tr.rules.dog_keep + 3.0));
                    } else if let Some(t) = t
                        && t.distance(pos) > 1.2
                    {
                        want = Some(t);
                    }
                } else if let Some(cl) = trade.close {
                    match goal {
                        Some(g) if g.distance(pos) > cl => want = Some(g),
                        Some(_) => halt = true,
                        None => {}
                    }
                } else if trade.perch {
                    let mut post = me.post;
                    if let Some(g) = goal
                        && (post.is_none() || (now - me.post_t > 8.0 && post.is_some_and(|p| p.distance(g) > trade.range)))
                    {
                        post = Some(perch_spot(nav, r, me.home, tr.rules.perch_r, g).unwrap_or(me.home));
                        if let Some(mm) = tr.men.get_mut(&(s, i)) {
                            mm.post = post;
                            mm.post_t = now;
                        }
                    }
                    if target.is_some_and(|f| f.at.distance(pos) <= trade.range) {
                        halt = true;
                    } else if let Some(p) = post.filter(|p| p.distance(pos) > 1.5) {
                        want = Some(p);
                    }
                } else if trade.stay {
                    if me.home.distance(pos) > STAY_M {
                        want = Some(me.home);
                    } else {
                        halt = true;
                    }
                }
            }
            let repath = if trade.charge {
                0.9
            } else if trade.stay || trade.perch {
                3.0
            } else {
                1.2
            };
            let Infantry { squads, nav, .. } = &mut *inf;
            let man = &mut squads[s].soldiers[i];
            if halt && moving {
                man.path.clear();
                man.dest = None;
            } else if let Some(w) = want
                && (now - me.path_t > repath || man.path.is_empty())
                && man.dest.is_none_or(|d| d.distance(w) > 0.8 || man.path.is_empty())
            {
                man.hold = false;
                man.go_to(nav, r.pc, w);
                if let Some(mm) = tr.men.get_mut(&(s, i)) {
                    mm.path_t = now;
                }
            }
            // ---- the weapon
            if trade.arm == Arm::Gun || man.cool > 0.0 || (moving && !trade.fires_moving) {
                continue;
            }
            // the mortar fires on call: on the nearest foe in its reach that a man of its band sees now (design/
            // enemy-ai.md §5.3; js unitstep.js:480, an `indirect` weapon on whom his side sees)
            let called = if trade.arm == Arm::Mortar {
                let eyes: Vec<Vec3> = squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| Vec3::new(m.pos.x, m.y + r.eye_m, m.pos.y)).collect();
                foes.iter()
                    .filter(|f| (trade.min..=trade.range).contains(&f.at.distance(pos)) && eyes.iter().any(|&e| sees(nav, e, f.chest)))
                    .min_by(|a, c| a.at.distance_squared(pos).total_cmp(&c.at.distance_squared(pos)))
                    .map(|f| f.at)
                    // *Appoggia* (design/ia-generale.md §2.1): nobody in sight, the point the general gave its band
                    .or_else(|| supports.iter().find(|x| x.0 == s).map(|x| x.1).filter(|p| (trade.min..=trade.range).contains(&p.distance(pos))))
            } else {
                None
            };
            let man = &mut squads[s].soldiers[i];
            let jitter = 0.85 + 0.3 * tr.roll();
            match trade.arm {
                Arm::Gun => {}
                Arm::Bomb => {
                    // within its reach of a hull's side or of a man: it goes off on him
                    let near = foes.iter().any(|f| f.at.distance(pos) - if f.hull { r.tank_half_w } else { 0.0 } <= trade.range);
                    if near {
                        man.hp = 0.0;
                        // (his own charge on his body: nothing of him is left)
                        man.fell = crate::systems::infantry::Fell::Blast(f32::MAX);
                        man.path.clear();
                        man.dest = None;
                        tr.gone.insert((s, i));
                        go_off(volley, Vec3::new(pos.x, y + 0.9, pos.y), trade.damage, trade.blast);
                        tr.fired[0] += 1;
                        println!("rustline orda: un kamikaze si fa saltare a {:.0} {:.0}", pos.x, pos.y);
                    }
                }
                Arm::Rocket => {
                    // never on a man within `min_range_m` (the blast is his too: design/bilanciamento.md R16)
                    let Some(f) = target.filter(|f| f.at.distance(pos) <= trade.range && (f.hull || f.at.distance(pos) >= trade.min)) else { continue };
                    // inside, he fires from his window, not on his way to it (js unitstep.js `blastClear`)
                    if man.held.is_some_and(|h| h.go.is_some()) {
                        continue;
                    }
                    // his tube turned on it and raised first (Soldier::take_aim)
                    if !man.take_aim(f.at, r.combat, dt) {
                        continue;
                    }
                    let (a, c2) = (tr.roll(), tr.roll());
                    let from = rocket_muzzle(pos, y, r.eye_m, f.at);
                    let aim = f.chest + Vec3::new((a - 0.5) * 1.5, 0.0, (c2 - 0.5) * 1.5);
                    // a rocket that would strike a wall on its way (his own building's) is held
                    if r.map.is_some_and(|map| !rocket_clear(map, from, aim, r.clear_end)) {
                        continue;
                    }
                    let (vel, tt) = launch(from, aim, tr.rules.rpg_speed, 3.0);
                    // drawn out of his tube's muzzle at his fire frame, its flash and its back-blast with it
                    // (src/presentation/soldier_model.rs); the rocket flies from `from` all the same
                    volley.shoot_by(Round { id: 0, pos: from, vel, g: 3.0, kind: WKind::Rocket, damage: trade.damage, blast: trade.blast, origin: from, life: tt + 2.0 }, (s, i), aim);
                    man.cool = trade.interval * jitter;
                    tr.fired[1] += 1;
                    tr.sounds.push((SfxKind::Rpg, pos));
                    println!("rustline orda: un razziere spara a {:.0} m{}", f.at.distance(pos), if f.hull { ", sul carro" } else { "" });
                }
                Arm::Mortar => {
                    let Some(g) = called else { continue };
                    if !man.take_aim(g, r.combat, dt) {
                        continue;
                    }
                    let sc = tr.rules.mortar_scatter;
                    let (a, c2) = (tr.roll(), tr.roll());
                    let to = g + Vec2::new((a - 0.5) * 2.0 * sc, (c2 - 0.5) * 2.0 * sc);
                    man.cool = trade.interval * jitter;
                    let ty = nav.cell_at(to).map_or(y, |c| nav.top[c.x as usize + nav.n[0] * c.y as usize]);
                    let from = Vec3::new(pos.x, y + 0.6, pos.y);
                    let dd = to.distance(pos);
                    let (vel, tt) = launch(from, Vec3::new(to.x, ty, to.y), dd / (2.4 + dd / 25.0), 14.0);
                    volley.shoot_by(Round { id: 0, pos: from, vel, g: 14.0, kind: WKind::Mortar, damage: trade.damage, blast: trade.blast, origin: from, life: tt + 2.0 }, (s, i), Vec3::new(to.x, ty, to.y));
                    tr.fired[2] += 1;
                    tr.sounds.push((SfxKind::Mortar, pos));
                    println!("rustline orda: un mortaio tira a {dd:.0} m");
                }
                Arm::Flame => {
                    let Some(f) = target.filter(|f| f.at.distance(pos) <= trade.range) else { continue };
                    if !man.take_aim(f.at, r.combat, dt) {
                        continue;
                    }
                    man.cool = trade.interval * jitter;
                    let dir = (f.at - pos).normalize_or(Vec2::Y);
                    let yaw = dir.x.atan2(dir.y);
                    tr.fired[3] += 1;
                    for o in &foes {
                        let off = o.at - pos;
                        let d = off.length();
                        if d > trade.range || (d > 0.3 && angle(yaw, off.x.atan2(off.y)) > tr.rules.flame_cone) {
                            continue;
                        }
                        let dmg = trade.damage * (1.0 - d / trade.range * 0.4);
                        if o.tank {
                            b.hurt_tank(dmg * tr.rules.flame_veh_k);
                        } else if !o.hull {
                            b.blast_side(r.ai, inf, Side::Player, o.chest, 0.5, dmg, pos);
                        }
                    }
                    if let Some(x) = fx.as_deref_mut() {
                        for k in 1..=6 {
                            let rr = k as f32 * trade.range / 6.0;
                            let at = Vec3::new(pos.x + yaw.sin() * rr, y + 1.0, pos.y + yaw.cos() * rr);
                            x.flash(r.fx, at, 0.35, 0.4 + rr * 0.08, 0xff7a20);
                        }
                    }
                }
                Arm::Bite => {
                    let Some(f) = target.filter(|f| !f.hull && f.at.distance(pos) <= trade.range) else { continue };
                    man.cool = trade.interval * jitter;
                    tr.fired[4] += 1;
                    b.blast_side(r.ai, inf, Side::Player, f.chest, 0.4, trade.damage, pos);
                }
            }
        }
    }
}

/// The smaller angle between two bearings, radians.
fn angle(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(std::f32::consts::TAU);
    d.min(std::f32::consts::TAU - d)
}

/// A charge going off at `at`: a round that bursts there at once (the Horde's rounds hurt our men and our tank round
/// a burst, [`super::fire::fly_rounds`]).
fn go_off(volley: &mut Volley, at: Vec3, damage: f32, blast: f32) {
    volley.shoot(Round { id: 0, pos: at, vel: Vec3::new(0.0, -30.0, 0.0), g: 0.0, kind: WKind::Rocket, damage, blast, origin: at, life: 0.5 });
}

/// A sniper's high post (js `overwatchSpot`): the highest standable cell within `r_m` of `home` from which a man's eye
/// sees `toward`; `None` when none does.
fn perch_spot(nav: &NavGrid, r: &Ctx, home: Vec2, r_m: f32, toward: Vec2) -> Option<Vec2> {
    let c0 = nav.cell_at(home)?;
    let n = (r_m / nav.cell_m).ceil() as i32;
    let ty = nav.cell_at(toward).map_or(0.0, |c| nav.top[c.x as usize + nav.n[0] * c.y as usize]);
    let mut best: Option<(f32, Vec2)> = None;
    for dz in -n..=n {
        for dx in -n..=n {
            let c = c0 + IVec2::new(dx, dz);
            if !nav.standable(c, r.pc) {
                continue;
            }
            let p = nav.centre(c);
            if p.distance(home) > r_m {
                continue;
            }
            let h = nav.top[c.x as usize + nav.n[0] * c.y as usize];
            if best.is_some_and(|b| b.0 >= h) {
                continue;
            }
            if sees(nav, Vec3::new(p.x, h + r.eye_m, p.y), Vec3::new(toward.x, ty + 1.2, toward.y)) {
                best = Some((h, p));
            }
        }
    }
    best.map(|b| b.1)
}

/// The automatic look at the trades (`RUSTLINE_AUTO_TRADES` set to a folder): once the fight is on, a band of every
/// trade (a kamikaze, a flamer, two dogs, a rocket man, a mortar, a sniper, a machine gunner) is set down 30 m ahead
/// of our tank, already fighting, the camera pulled back; two photos in that folder (`porting-orda-mestieri.png` at
/// 4 s, `porting-orda-mestieri-fuoco.png` at 9 s, `porting-orda-razzo-scia.png` 0.3 s after the first rocket), and what the trades did on the console each second.
#[allow(clippy::too_many_arguments)]
pub fn auto_trades(
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    map: Option<Res<crate::world::VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    battle: Option<ResMut<Battle>>,
    trades: Res<Trades>,
    (tanks, mut cams): (Query<&Tank>, Query<&mut crate::presentation::camera::RtsCamera>),
    mut st: Local<(u8, f32, u32, f32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = std::env::var_os("RUSTLINE_AUTO_TRADES").map(std::path::PathBuf::from) else { return };
    let (Some(map), Some(mut inf), Some(mut b), Ok(t)) = (map, inf, battle, tanks.single()) else { return };
    let now = real.elapsed_secs();
    if st.0 == 0 {
        if now < 3.0 {
            return;
        }
        let fwd = Vec2::new(t.heading.sin(), t.heading.cos());
        let at = t.pos + fwd * 30.0;
        let kinds = ["r_rifle", "r_bomber", "r_flame", "dog", "dog", "r_rpg", "r_mortar", "r_sniper", "r_mg"];
        let s = match inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, at, &cfg.enemy.role, kinds.len(), cfg.enemy.hp, Side::Raider) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("rustline orda: la prova dei mestieri non scende, {e}");
                st.0 = 9;
                return;
            }
        };
        assign(&cfg.role, &mut inf, s, &kinds);
        b.add_band(&cfg.ai, s, kinds.len(), 3, vec![at, t.pos]);
        let tt = b.t;
        if let Some(band) = b.bands.last_mut() {
            band.state = BandState::Engaged;
            band.contact = Some(crate::systems::ai::Contact { at: t.pos, err_m: 0.0, t: tt, seen: true, why: crate::systems::ai::Why::Order });
        }
        for mut c in &mut cams {
            c.dist = 60.0;
        }
        println!("rustline orda: prova dei mestieri, una banda di {} a 30 m dal carro", kinds.len());
        (st.0, st.1) = (1, now);
        return;
    }
    // the first rocket in flight, 0.3 s after it leaves: its trail (`porting-orda-razzo-scia.png`)
    if st.0 == 1 && trades.fired[1] > 0 && st.3 >= 0.0 {
        if st.3 == 0.0 {
            st.3 = now;
        } else if now - st.3 > 0.3 {
            st.3 = -1.0;
            let path = dir.join("porting-orda-razzo-scia.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline orda: screenshot {}", path.display());
        }
    }
    if st.0 == 1 && now - st.1 > 1.0 {
        st.1 = now;
        st.2 += 1;
        let alive = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive()).count();
        println!("rustline orda: prova dei mestieri, {} s: cariche {}, razzi {}, mortaio {}, fiamme {}, morsi {}; predoni vivi {alive}, carro {:.0}", st.2, trades.fired[0], trades.fired[1], trades.fired[2], trades.fired[3], trades.fired[4], b.tank_hp);
        for (k, name) in [(4, "porting-orda-mestieri.png"), (9, "porting-orda-mestieri-fuoco.png")] {
            if st.2 == k {
                let _ = std::fs::create_dir_all(&dir);
                let path = dir.join(name);
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
                println!("rustline orda: screenshot {}", path.display());
            }
        }
        if st.2 >= 14 {
            st.0 = 9;
        }
    }
}

/// The automatic look at the climb (`RUSTLINE_AUTO_CLIMB` set to a folder): once the fight is on, the nearest natural
/// rock face 3.5 m to `climb_max_m` tall with open ground at its foot, within 150 m of our tank, is found and a raiders'
/// sniper set down 3 m from its foot and sent up it; when he starts up the face he takes (the cheapest way up), our tank
/// is set 6 m out from it so its crew sees him. Two photos in that folder, `porting-campagna-cecchino-parete.png` on the
/// face and `porting-campagna-cecchino-cima.png` on its top, and his height on the console each second.
#[allow(clippy::too_many_arguments)]
pub fn auto_climb(
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    map: Option<Res<crate::world::VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    mut tanks: Query<&mut Tank>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    mut st: Local<(u8, f32, usize, f32, f32, u8, f32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = std::env::var_os("RUSTLINE_AUTO_CLIMB").map(std::path::PathBuf::from) else { return };
    let (Some(map), Some(mut inf), Ok(mut t)) = (map, inf, tanks.single_mut()) else { return };
    let now = real.elapsed_secs();
    if st.0 == 9 {
        return;
    }
    if st.0 == 0 {
        if now < 3.0 {
            return;
        }
        let (nav, pc) = (&inf.nav, &cfg.pathing);
        let c0 = nav.cell_at(t.pos).unwrap_or_default();
        let mut best: Option<(i32, IVec2, IVec2)> = None;
        for dz in -150..=150 {
            for dx in -150..=150 {
                let a = c0 + IVec2::new(dx, dz);
                if !nav.standable(a, pc) || nav.water[nav.idx_of(a)] > 0.0 || nav.made[nav.idx_of(a)] != crate::systems::pathing::TOP_GROUND {
                    continue;
                }
                for d in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                    let b = a + d;
                    if !nav.standable(b, pc) || nav.made[nav.idx_of(b)] != crate::systems::pathing::TOP_GROUND {
                        continue;
                    }
                    // a face with ground to stand on above it
                    let (ha, hb, hc) = (nav.top_at(a), nav.top_at(b), nav.top_at(b + d));
                    // open ground at its foot, three cells out and one to each side, and ground to stand on above it
                    let open = (1..=3).all(|k| (-1..=1).all(|w| {
                        let q = a - d * k + IVec2::new(d.y, d.x) * w;
                        nav.standable(q, pc) && (nav.top_at(q) - ha).abs() < 1.5
                    }));
                    if open && hb - ha >= 3.5 && hb - ha <= pc.climb_max_m && hc - hb > -1.0 && best.is_none_or(|x| dx * dx + dz * dz < x.0) {
                        best = Some((dx * dx + dz * dz, a, b));
                    }
                }
            }
        }
        let Some((_, a, b)) = best else {
            println!("rustline campagna: prova scalata, nessuna parete di roccia entro 150 m");
            st.0 = 9;
            return;
        };
        let (foot, top) = (nav.centre(a), nav.centre(b + (b - a) * 3));
        let start = nav.centre(a - (b - a) * 3);
        let s = match inf.spawn_band(&map, &cfg.infantry, &cfg.role, pc, start, "r_sniper", 1, cfg.enemy.hp, Side::Raider) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("rustline campagna: prova scalata, il cecchino non scende, {e}");
                st.0 = 9;
                return;
            }
        };
        let nav = inf.nav.clone();
        if let Some(m) = inf.squads[s].soldiers.first_mut() {
            m.climber = true;
            m.go_to_anew(&nav, &cfg.pathing, top);
        }
        let side = Vec2::new(-(b - a).y as f32, (b - a).x as f32);
        t.pos = foot - (b - a).as_vec2() * 5.0 + side * 4.0;
        let look = foot - t.pos;
        t.heading = look.x.atan2(look.y);
        t.turret_yaw = t.heading;
        t.speed = 0.0;
        for mut cam in &mut cams {
            // the camera beside the face, on its low side
            let back = side * 0.6 - (b - a).as_vec2();
            (cam.dist, cam.yaw) = (32.0, back.x.atan2(back.y));
            cam.yaw_target = cam.yaw;
        }
        println!("rustline campagna: prova scalata, parete di {:.1} m a {:.0} {:.0}, il cecchino a 3 m dai suoi piedi", nav.top_at(b) - nav.top_at(a), foot.x, foot.y);
        (st.0, st.1, st.2, st.3, st.4) = (1, now, s, nav.top_at(a), nav.top_at(b));
        return;
    }
    let Some(m) = inf.squads.get(st.2).and_then(|q| q.soldiers.first()) else { return };
    let (y, climbing) = (m.y, m.climbing.is_some());
    // the face he took (the cheapest way up, not always the one found): our tank 6 m out from it, facing it, so its
    // crew sees him
    if let Some((to, _)) = m.climbing
        && st.5 == 0
        && !t.pos.is_nan()
        && (t.pos - m.pos).length() > 6.5
    {
        let out = (m.pos - to).normalize_or(Vec2::Y);
        t.pos = m.pos + out * 6.0;
        st.6 = now;
        t.heading = (-out.x).atan2(-out.y);
        t.turret_yaw = t.heading;
        for mut cam in &mut cams {
            let back = out + Vec2::new(-out.y, out.x) * 0.5;
            (cam.yaw, cam.yaw_target) = (back.x.atan2(back.y), back.x.atan2(back.y));
        }
    }
    let shot = |name: &str, commands: &mut Commands| {
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(name);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
        println!("rustline campagna: screenshot {}", path.display());
    };
    if st.5 == 0 && climbing && st.6 > 0.0 && now - st.6 > 0.5 {
        st.5 = 1;
        shot("porting-campagna-cecchino-parete.png", &mut commands);
    }
    if st.5 == 1 && !climbing && m.path.is_empty() {
        st.5 = 2;
        shot("porting-campagna-cecchino-cima.png", &mut commands);
    }
    if now - st.1 > 1.0 {
        st.1 = now;
        println!("rustline campagna: prova scalata, il cecchino a {:.1} m (piede {:.1}, cima {:.1}) in {:.1} {:.1}, il carro in {:.1} {:.1}{}", y, st.3, st.4, m.pos.x, m.pos.y, t.pos.x, t.pos.y, if climbing { ", sulla parete" } else { "" });
        if st.5 == 2 || now > 60.0 {
            st.0 = 9;
        }
    }
}
