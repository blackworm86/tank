//! «Scorta alla carovana» (design/fazioni.md §4.1, §6.1; step F4): the Merchants' caravan ([`super`]) calls on the
//! radio, and beyond its market the Horde lies in wait for it by the road. It is a faction's objective like the others
//! ([`crate::campaign::factobj`], [`FKind::Escort`]), found from the start, when the stage has room for one more.
//!
//! - The ambush is a band of the Horde's `escort_off_m` metres off the road, about `escort_k` of the way from the market
//!   to the exit, where it sees the road best, `escort_clear_m` from any friend of ours where it can ([`spot`]). It stands there,
//!   calm, from the stage's start: it can be found and dealt with beforehand.
//! - The road-train that comes within `escort_halt_m` of its men, in their sight, stops ([`halts`]): it is pinned, and
//!   calls where it is, till they are down, have not seen it for `escort_hold_s` seconds, or `escort_halt_s` seconds
//!   have passed in all.
//! - Out of the stage with the tank having come near it or the ambush ([`verdict`]): scrap, the Merchants' discount for
//!   `escort_disc_stages` stages, what they know of the Horde. Out alone: nothing, either way.
//! - Destroyed, or left behind on the stage: its cargo is the Horde's, as a convoy of supplies arrived
//!   ([`hooks::cargo_lost`]). Robbed, or the Merchants hostile by then: closed, no prize.

use bevy::prelude::*;

use super::{Caravan, Caravans, MERCHANTS, Phase, rule};
use crate::{
    campaign::{
        CampaignRun,
        catalog::Catalog,
        dice::Dice,
        doctrine::foe_quality,
        encounters::Encounters,
        factobj::{self, FKind, FacObjs, hooks},
        hidden::HiddenObjs,
        sector::horde_band,
    },
    config::GameConfig,
    horde::trades::{hunters, squad_kinds},
    systems::{
        combat::{Battle, sees},
        infantry::{Infantry, Side},
        pathing::NavGrid,
    },
    world::VoxelMap,
};

/// The salt of the ambush's dice, beside the sector's seed.
const ESCORT_ROLL: u32 = 0x5c02_7a11;

/// Where a hull is looked at, metres over its ground: the road-train's side.
const HULL_MID_M: f32 = 1.5;

/// The escort asked of the tank.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Escort {
    /// The ambush's squad, and where it lies.
    pub squad: usize,
    /// See `squad`.
    pub at: Vec2,
    /// The tank has come near the caravan on its way out, or near the ambush.
    pub came: bool,
    /// The caravan is pinned now, and for how long it has been, seconds.
    pub halted: bool,
    /// See `halted`.
    pub halted_s: f32,
    /// Seconds it still keeps its head down though nobody sees it.
    pub hold_s: f32,
    /// How it ended is told already.
    pub told: bool,
}

/// The escort's distances and times (`factions.escort_*`).
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The tank this near is there, metres.
    pub near_m: f32,
    /// A man of the ambush this near who sees it pins the caravan, metres.
    pub halt_m: f32,
    /// It stays pinned this long after it was last seen, seconds.
    pub hold_s: f32,
    /// It is pinned this long at most, seconds in all.
    pub max_s: f32,
}

impl Limits {
    /// Those of the shipped rules.
    pub fn read(cat: &Catalog) -> Self {
        Self { near_m: rule(cat, "escort_near_m"), halt_m: rule(cat, "escort_halt_m"), hold_s: rule(cat, "escort_hold_s"), max_s: rule(cat, "escort_halt_s") }
    }
}

/// How the escort ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Out of the stage, the tank with it: it pays.
    Paid,
    /// Out of the stage by itself: nothing paid, nothing lost.
    Alone,
    /// Destroyed: the cargo is the Horde's.
    Lost,
    /// Robbed, or the Merchants hostile to us by now: no more asked of us.
    Off,
}

impl End {
    /// What it tells the factions' objectives ([`Encounters::acts`]).
    pub fn act(self) -> &'static str {
        match self {
            End::Paid => "scorta_salva",
            End::Alone => "scorta_sola",
            End::Lost => "scorta_persa",
            End::Off => "scorta_chiusa",
        }
    }
}

/// How the escort ends with the caravan at `phase`, the tank having `came` or not, the Merchants `wary` of us or not.
/// `None` while it goes on.
pub fn verdict(phase: Phase, came: bool, wary: bool) -> Option<End> {
    match phase {
        Phase::Lost if wary => Some(End::Off),
        Phase::Lost => Some(End::Lost),
        _ if wary => Some(End::Off),
        Phase::Gone if came => Some(End::Paid),
        Phase::Gone => Some(End::Alone),
        _ => None,
    }
}

/// Whether the caravan at `truck` stands pinned: a man of the ambush who sees it (`foes`) within `halt_m`, and not pinned for
/// `max_s` already (`halted_s`).
pub fn halts(truck: Vec2, foes: impl IntoIterator<Item = Vec2>, halt_m: f32, halted_s: f32, max_s: f32) -> bool {
    halted_s < max_s && foes.into_iter().any(|p| p.distance(truck) <= halt_m)
}

/// The point at `k` (0-1) of the way from the market (point `stop` of `way`) to its end, and the way's direction there.
pub fn beyond(way: &[Vec2], stop: usize, k: f32) -> Option<(Vec2, Vec2)> {
    let left = way.get(stop..).filter(|w| w.len() > 1)?;
    let whole: f32 = left.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut run = whole * k.clamp(0.0, 1.0);
    for w in left.windows(2) {
        let d = w[0].distance(w[1]);
        if run <= d {
            let dir = (w[1] - w[0]).normalize_or(Vec2::Y);
            return Some((w[0] + dir * run, dir));
        }
        run -= d;
    }
    let n = left.len();
    Some((left[n - 1], (left[n - 1] - left[n - 2]).normalize_or(Vec2::Y)))
}

/// Whether a man standing at `from` sees a hull standing at `to`, `eye_m` his eye over his ground: the line to it over
/// the ground, the walls and the bushes.
pub fn in_sight(nav: &NavGrid, from: Vec2, to: Vec2, eye_m: f32) -> bool {
    let up = |p: Vec2, h: f32| nav.cell_at(p).map(|c| Vec3::new(p.x, nav.top_at(c) + h, p.y));
    matches!((up(from, eye_m), up(to, HULL_MID_M)), (Some(a), Some(b)) if sees(nav, a, b))
}

/// Where the ambush lies: `off_m` metres off the road on either side, at `k` of the way from the market or a little
/// before or after, out of the buildings, `clear_m` from any of our `friends`, where it sees the most of the last
/// `halt_m` metres of road before it (of two alike, the nearest to `k`). With friends of ours all along the road, the
/// place the farthest from them. `None` with no place that sees the road.
#[allow(clippy::too_many_arguments)]
pub fn spot(nav: &NavGrid, way: &[Vec2], stop: usize, k: f32, off_m: f32, halt_m: f32, eye_m: f32, friends: &[Vec2], clear_m: f32) -> Option<Vec2> {
    let left: f32 = way.get(stop..)?.windows(2).map(|w| w[0].distance(w[1])).sum();
    // (how far from our friends, up to `clear_m`; the share of the road seen; where)
    let mut best: Option<(f32, f32, Vec2)> = None;
    for dk in [0.0, -0.08, 0.08, -0.16, 0.16, -0.24, 0.24] {
        let Some((p, dir)) = beyond(way, stop, k + dk) else { continue };
        for side in [dir.perp(), -dir.perp()] {
            let at = p + side * off_m;
            if nav.cell_at(at).is_none_or(|c| nav.bld_at(c) != 0 || nav.water[nav.idx_of(c)] > 0.0) {
                continue;
            }
            let clear = friends.iter().map(|f| f.distance(at)).fold(clear_m, f32::min);
            // the road before it, every two metres
            let n = (halt_m / 2.0).ceil().max(1.0) as i32;
            let back = |i: i32| k + dk - i as f32 * 2.0 / left.max(1.0);
            let seen = (0..n).filter(|&i| back(i) >= 0.0 && beyond(way, stop, back(i)).is_some_and(|(q, _)| q.distance(at) <= halt_m && in_sight(nav, at, q, eye_m))).count();
            let share = seen as f32 / n as f32;
            if seen > 0 && best.is_none_or(|b| clear > b.0 + 1e-3 || (clear > b.0 - 1e-3 && share > b.1 + 1e-3)) {
                best = Some((clear, share, at));
            }
        }
    }
    best.map(|b| b.2)
}

/// Once the stage has its caravan and the factions' objectives are placed: the escort joins them if there is room for
/// one more, and the ambush is set down by the road.
#[allow(clippy::too_many_arguments)]
pub fn setup(
    cfg: Res<GameConfig>,
    mut run: ResMut<CampaignRun>,
    mut cs: ResMut<Caravans>,
    enc: Res<Encounters>,
    (mut hid, mut fo): (ResMut<HiddenObjs>, ResMut<FacObjs>),
    (map, battle, inf): (Option<Res<VoxelMap>>, Option<ResMut<Battle>>, Option<ResMut<Infantry>>),
) {
    let (Some(map), Some(mut b), Some(mut inf)) = (map, battle, inf) else { return };
    let Some(c) = cs.c.as_mut().filter(|c| !c.asked) else { return };
    if !fo.ready {
        return;
    }
    c.asked = true;
    let cat = run.cat.clone();
    let node = run.save.camp.nodes[run.save.node].clone();
    // (`RUSTLINE_AUTO_CARAVAN`, the look at it: asked for whatever the stage has)
    if std::env::var_os("RUSTLINE_AUTO_CARAVAN").is_none() && !factobj::has_room(&cat, &fo, &enc, node.faction.as_deref()) {
        println!("rustline campagna: scorta alla carovana, la tappa ha già i suoi obiettivi di fazione");
        return;
    }
    let friends: Vec<Vec2> = inf.squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter()).filter(|x| x.alive()).map(|x| x.pos).collect();
    let Some(at) = spot(&inf.nav, &c.way, c.stop, rule(&cat, "escort_k"), rule(&cat, "escort_off_m"), rule(&cat, "escort_halt_m"), cfg.combat.eye_m, &friends, rule(&cat, "escort_clear_m")) else {
        println!("rustline campagna: scorta alla carovana, l'agguato non trova posto");
        return;
    };
    let mut dice = Dice::new(run.save.sector_seed() as u32 ^ ESCORT_ROLL);
    let men = (rule(&cat, "escort_men") + f32::from(node.col) * rule(&cat, "escort_men_col")).round().max(1.0) as usize;
    let tier = (1 + (node.col >> 1)).min(3);
    let q = foe_quality(&cat, tier, &run.doc, node.col, dice.next());
    let mut kinds = squad_kinds(q, &run.doc, men, &mut || dice.next() as f32);
    hunters(&mut kinds, rule(&cat, "escort_rpg"));
    let Some((_, squad)) = horde_band(&cfg, &cat, &map, &mut inf, &mut b, at, &kinds, q, tier, vec![at]) else { return };
    c.escort = Some(Escort { squad, at, ..Escort::default() });
    factobj::join_escort(&cat, &mut hid, &mut fo, c.way[c.stop], node.col);
    hooks::escort_asked(&mut run.save.camp);
    b.say(&cat.t(&format!("faction.{MERCHANTS}.short")), "Oltre il mercato l'Orda ci aspetta sulla strada. Accompagnateci fino all'uscita: paghiamo bene.");
    b.say("Radio", &format!("Obiettivo: {} ({}).", FKind::Escort.name(), FKind::Escort.prize()));
    println!("rustline campagna: scorta alla carovana, agguato di {} uomini a {at:.0}", kinds.len());
}

/// A frame of the escort: the tank near or not, the caravan pinned or not (`dt` seconds on), how it ends. Returns the
/// end the frame it comes. `truck` is where the tractor is, `foes` the ambush's men still fighting who see it,
/// `standing` whether any of them, seeing it or not, still fights.
#[allow(clippy::too_many_arguments)]
pub fn step(c: &mut Caravan, truck: Vec2, tank: Vec2, foes: &[Vec2], standing: bool, wary: bool, dt: f32, l: &Limits) -> Option<End> {
    let phase = c.phase;
    let e = c.escort.as_mut().filter(|e| !e.told)?;
    e.came |= tank.distance(e.at) <= l.near_m || (phase == Phase::Leaving && tank.distance(truck) <= l.near_m);
    let seen = phase == Phase::Leaving && halts(truck, foes.iter().copied(), l.halt_m, e.halted_s, l.max_s);
    e.hold_s = if seen { l.hold_s } else { (e.hold_s - dt).max(0.0) };
    e.halted = seen || (phase == Phase::Leaving && standing && e.hold_s > 0.0 && e.halted_s < l.max_s);
    if e.halted {
        e.halted_s += dt;
    }
    let end = verdict(phase, e.came, wary)?;
    (e.told, e.halted) = (true, false);
    Some(end)
}
