//! What a campaign sector holds beyond the exit (js/campaign.js `spawnWave` and the Horde's clock, js/systems/camps.js,
//! js/systems/run.js's camps, js/content/base/missions.js @35266ce): the Horde's camps and their capture, the sector's
//! mission, the hunters when the clock runs out.
//!
//! - **Camps**: `camps` of them (the sector's SITREP), each a band of `(camp_men_base + camp_men_tier tier) camp_men_k` (× `tier_men_k`) raiders and a man on
//!   its tower, of the sector's doctrine and tier, on the map's camp sites round their concrete house (with none, along
//!   the way to the exit, off to a side). Our soldiers in its ring
//!   (`cap_r`) with none of its men left there fill its bar (`cap_time`, faster with more men, back down with nobody);
//!   full, the camp is captured; every man down, cleared. Either pays `scrap_camp` x tier (x `camp_cap_k` captured)
//!   and experience to our men, and its last men run. Its house down under `camp_destroy_frac` of its walls, the camp
//!   is destroyed ([`Bunker`]), for `camp_destroy_k` of the pay.
//! - **Missions**: camp (a camp falls), rescue (and two freed prisoners join), cache (the tank on the spot), hold (the
//!   tank in the ring for `hold_time` while the Horde attacks; the exit stays shut), hunt (the warlord falls), exit.
//!   Done, they pay `mission_scrap` and Enter leaves the sector at once. Sabotage: the Horde's fuel depot by the last
//!   camp (or guarded by four by the way) goes up ([`DEPOT`]). Escort: `escort_count` refugees, a squad nobody
//!   commands (`Squad::ward`), follow the tank and wait for it; all alive at the exit pay `escort_pay` each.
//! - **Hunters**: past the Horde's clock, a wave every `wave_every` seconds, `wave_size` + `wave_grow` a wave, from
//!   58-72 m off, alerted on the tank.

use crate::horde::{
    bands::{Group, engineer_bands, engineers, form, wanted},
    trades::{camp_extras, squad_kinds, wave_kinds},
};
use bevy::prelude::*;

use super::{
    CampaignRun, ScreenMode,
    dice::Dice,
    doctrine::{foe_quality, morale_cap},
    economy::{Scrap, camp_bonus},
    squads::SquadLink,
};
use crate::{
    config::GameConfig,
    systems::{
        ai::{BandState, Contact},
        combat::Battle,
        infantry::{Infantry, Side, ground_y},
        mission::{Mission, Outcome},
        tank::Tank,
    },
    world::{
        MapLand, VoxelMap,
        plot::{Site, SiteKind},
    },
};

/// How a camp's capture stands (`capState`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Cap {
    /// Nobody of ours in the ring.
    #[default]
    Idle,
    /// Ours in the ring, none of theirs: the bar fills.
    Taking,
    /// Both: it stays.
    Contested,
    /// Ours gone: it empties.
    Losing,
}

/// A camp of the Horde on the sector's map.
#[derive(Clone, Debug)]
pub struct CampSite {
    /// Its centre, metres.
    pub at: Vec2,
    /// Its tier, 1-3.
    pub tier: u8,
    /// Its garrison in [`Battle::bands`]: the band on its ring.
    pub band: usize,
    /// All its bands, the garrison first (design/ia-generale.md §2.1: a camp is two to four small bands).
    pub bands: Vec<usize>,
    /// The capture bar, 0-1, and how it stands.
    pub cap: f32,
    /// See `cap`.
    pub st: Cap,
    /// How it fell: "captured", "destroyed" or "cleared".
    pub how: Option<&'static str>,
    /// Its name on the radio.
    pub name: String,
    said_t: f32,
    /// Its bunker, the concrete house at its centre, when it stands on one of the map's camp sites.
    pub bunker: Option<Bunker>,
    /// The Horde's base on this stage (design/ia-generale.md §4, step G5c): walled, three bands and a vehicle at
    /// least, the radio post and a depot in its yard; fallen it pays `scrap_base` and delays the waves and the front.
    pub base: bool,
}

/// A camp's bunker (js/systems/camps.js `campHouse`): the box of the concrete house at its centre, in voxels, and how
/// many solid voxels stood in it when the sector began. Under `camp_destroy_frac` of them the camp is destroyed.
#[derive(Clone, Debug, PartialEq)]
pub struct Bunker {
    /// The box's low corner, voxels (above the pad's floor).
    pub lo: [i32; 3],
    /// Its high corner, voxels, not included.
    pub hi: [i32; 3],
    /// The solid voxels in it at the start.
    pub walls0: u32,
}

impl Bunker {
    /// The bunker of a camp site (js/biomes.js `buildCamp`: a 5 × 5 m house from 2 m before the centre), from half a
    /// metre over its pad to 6 m up, as `map` has it now; `None` when nothing stands there.
    pub fn of(map: &VoxelMap, s: &Site) -> Option<Self> {
        let v = |m: f32| (m / map.voxel_m).floor() as i32;
        let g = s.g as f32;
        let lo = [v((s.x - 2) as f32), v(g + 0.5), v((s.z - 2) as f32)];
        let hi = [v((s.x + 3) as f32), v(g + 6.0), v((s.z + 3) as f32)];
        let mut b = Self { lo, hi, walls0: 0 };
        b.walls0 = b.walls(map);
        (b.walls0 > 0).then_some(b)
    }

    /// The solid voxels in the box now.
    pub fn walls(&self, map: &VoxelMap) -> u32 {
        let mut n = 0;
        for y in self.lo[1]..self.hi[1] {
            for z in self.lo[2]..self.hi[2] {
                for x in self.lo[0]..self.hi[0] {
                    n += u32::from(map.world.is_solid(map.world.get(x, y, z).0));
                }
            }
        }
        n
    }

    /// Whether it has fallen: fewer than `frac` of its voxels stand.
    pub fn fallen(&self, map: &VoxelMap, frac: f64) -> bool {
        f64::from(self.walls(map)) < f64::from(self.walls0) * frac
    }
}

/// The sector's mission as it is played.
#[derive(Clone, Debug, Default)]
pub struct Objective {
    /// The mission's id (`mission.<id>`).
    pub kind: String,
    /// Its spot (the cache, the spot to hold), metres.
    pub target: Option<Vec2>,
    /// The camp it is about.
    pub camp: Option<usize>,
    /// The warlord's name: his vehicle carries it ([`crate::horde::Fleet::fallen`]).
    pub boss: Option<String>,
    /// Done, failed, the hold started.
    pub done: bool,
    /// See `done`.
    pub failed: bool,
    /// See `done`.
    pub started: bool,
    /// The hold: seconds held and needed, the next attack, attacks so far.
    pub prog: f32,
    /// See `prog`.
    pub need: f32,
    /// See `prog`.
    pub wave_t: f32,
    /// See `prog`.
    pub waves: u32,
    /// The exit's radius, kept while the hold shuts it.
    pub exit_r: f32,
    /// Not in the port yet.
    pub missing: bool,
    /// The escort: the refugees' squad, how many set out, the next time they look for the tank.
    pub civs: Option<usize>,
    /// See `civs`.
    pub n0: usize,
    /// See `civs`.
    pub civ_t: f32,
    /// See `civs`: how many live, and the exit they go to.
    pub civs_alive: usize,
    /// See `civs_alive`.
    pub exit: Vec2,
    out_say: f32,
    exit_say: f32,
}

/// What the sector holds and how it goes.
#[derive(Resource, Default, Clone, Debug)]
pub struct SectorPlay {
    /// The camps, the mission, the waves are set down.
    pub ready: bool,
    /// See the type.
    pub camps: Vec<CampSite>,
    /// See the type.
    pub obj: Objective,
    /// The next hunter wave, seconds, and waves so far.
    pub wave_t: f32,
    /// See `wave_t`.
    pub wave_n: u32,
    /// Experience for every man of ours who leaves the sector with the tank, and camps taken.
    pub xp: f64,
    /// See `xp`.
    pub camps_taken: u32,
    /// The last stand (`state.final`): the Horde's gate the waves come from, the army's camp they go for, each wave's
    /// band, the stand won.
    pub last: Option<LastStand>,
    /// The ambush groups are set down on their posts ([`place_ambushes`]), and their bands.
    pub ambushed: bool,
    /// See `ambushed`.
    pub ambushes: Vec<usize>,
    /// The hunters' bands (the waves after the Horde's clock), and whether one of them has seen us yet (§6.3 F1).
    pub hunters: Vec<usize>,
    /// See `hunters`.
    pub found: bool,
    /// The Horde's base fell on this stage: the front loses a move as the stage is left (§4).
    pub base_fell: bool,
    /// The leader of the hunt for the tank, once he has come in with the first wave ([`hunt_leader`]): his name, which
    /// his vehicle carries.
    pub hunt_boss: Option<String>,
    /// The band of engineers at the building site of the Horde's outpost, and the camp it stands by, on the stage of
    /// an outpost being built (design/ia-generale.md §3.1, step G6c): all dead or the camp fallen, it stops.
    pub site_band: Option<usize>,
    /// See `site_band`.
    pub site_camp: Option<usize>,
    /// The camp the Horde's cage stands by, the kinds its prisoners join as, and whether its end is dealt with
    /// (design/ia-generale.md §4, step G5d).
    pub prison_camp: Option<usize>,
    /// See `prison_camp`.
    pub prison_kinds: Vec<String>,
    /// See `prison_camp`.
    pub prison_paid: bool,
    /// The convoy of the Horde's on its way across the stage, if one is under way on its sector (design/ia-generale.md
    /// §3.1, step G6c, [`super::convoy`]).
    pub convoy: Option<super::convoy::Convoy>,
    /// The siege of the stage's settlement, if one is under way on its sector (design/ia-generale.md §3.1, step G6d,
    /// [`super::siege`]).
    pub siege: Option<super::siege::Siege>,
    /// The Rats' super specialist on the stage, if they field one ([`super::rats_men`]).
    pub rats_man: Option<super::rats_men::RatsMan>,
    cap_t: f32,
    dice: Option<Dice>,
}

/// The last stand at the army's camp (js/campaign.js `finalUpdate`).
#[derive(Clone, Debug, Default)]
pub struct LastStand {
    /// The Horde's gate (the map's exit), metres.
    pub gate: Vec2,
    /// The army's camp (where the tank starts), metres.
    pub base: Vec2,
    /// Each wave's band in [`Battle::bands`].
    pub bands: Vec<usize>,
    /// The last wave is beaten.
    pub won: bool,
}

/// Men in last-stand wave `n` (1 the first): `final_size` and `final_grow` a wave (the JS: `wave_size` + 2, and 2 a
/// wave).
pub fn final_men(cat: &super::catalog::Catalog, n: u32) -> usize {
    (cat.r("campaign.final_size") + f64::from(n) * cat.r("campaign.final_grow")).round().max(1.0) as usize
}

/// The camp site at `at` (within [`crate::horde::command::CAMP_SAME_M`]) is among the `n` manned, the camps nearest
/// the start: one farther takes the last of their places, and with no camp manned it is the one. Returns how many
/// are manned.
pub fn keep_manned(sites: &mut Vec<Site>, n: usize, at: Vec2) -> usize {
    let Some(k) = sites.iter().position(|s| Vec2::new(s.x as f32 + 0.5, s.z as f32 + 0.5).distance(at) <= crate::horde::command::CAMP_SAME_M) else { return n };
    let n = n.max(1);
    if k >= n {
        let s = sites.remove(k);
        sites.insert(n - 1, s);
    }
    n
}

/// The leader of the hunt for the tank comes in with a stage's first wave (design/ia-generale.md §3.1, step G6b):
/// with a hunt on our track on campaign `c` ([`super::ops::hunt`]) and `wave_n` the first, a [`warlord`] of his name
/// ([`super::ops::hunt_name`]) at `at`, in the wave's band `band`, on its way `wps`. Returns his name, `None` when
/// nobody comes.
#[allow(clippy::too_many_arguments)]
pub fn hunt_leader(fleet: &mut crate::horde::Fleet, cat: &super::catalog::Catalog, c: &super::region::Camp, wave_n: u32, at: Vec2, tier: u8, band: usize, wps: Vec<Vec2>) -> Option<String> {
    if wave_n != 1 {
        return None;
    }
    super::ops::hunt(c)?;
    let name = super::ops::hunt_name(c);
    warlord(fleet, cat, at, tier, band, wps, name);
    Some(name.to_owned())
}

/// The Horde's base fallen (design/ia-generale.md §4): the stage's next hunters come `late_s` later, on the Horde's
/// clock `horde_t` while it still runs, else on the wait for the next wave `wave_t`. Returns `late_s`.
pub fn base_delay(horde_t: &mut f64, wave_t: &mut f32, late_s: f32) -> f32 {
    if *horde_t > 0.0 {
        *horde_t += f64::from(late_s);
    } else {
        *wave_t += late_s;
    }
    late_s
}

/// What the specialist among a base's prisoners may be (design/ia-generale.md §4): a unit's kind of
/// data/base/units.toml, one by the sector's dice.
pub const PRISON_SPECIALISTS: [&str; 6] = ["medic", "eng", "sniper", "mg", "scout", "at"];

/// What the dice of [`base_prisoners`] are seeded with, beside the sector's seed.
const PRISON_ROLL: u32 = 0x9a15_0e77;
/// ... and the dice of the specialist a convoy frees, taken by surprise.
const CONVOY_ROLL: u32 = 0xc0_7e11;

/// Whether the base of the Horde's on the sector of seed `seed` holds prisoners, and how many (the director,
/// 2026-12-21: a base has a reward of its own, for now prisoners or scrap): with chance `base_prison_chance` a cage
/// with `base_prison_min` to `base_prison_max` of them, the specialist among them; else `None`, and the base pays
/// its hoard when it falls ([`base_fall_scrap`]).
pub fn base_prisoners(cat: &super::catalog::Catalog, seed: u64) -> Option<usize> {
    let mut d = Dice::new(seed as u32 ^ PRISON_ROLL);
    let lo = cat.r("campaign.base_prison_min").round().max(1.0) as usize;
    let hi = (cat.r("campaign.base_prison_max").round().max(1.0) as usize).max(lo);
    (d.next() < cat.r("campaign.base_prison_chance")).then(|| lo + d.below(hi - lo + 1))
}

/// The kinds of the `n` prisoners held in a base: recruits and, the last of them, the `specialist`.
pub fn base_kinds(n: usize, specialist: &str) -> Vec<String> {
    let mut kinds = vec!["recruit".to_string(); n.max(1) - 1];
    kinds.push(specialist.to_owned());
    kinds
}

/// The scrap a base of the Horde's pays when it falls: `economy.scrap_base`, and `economy.scrap_base_hoard` more
/// when it held no prisoners (`hoard`).
pub fn base_fall_scrap(cat: &super::catalog::Catalog, hoard: bool) -> i32 {
    (cat.r("economy.scrap_base") + if hoard { cat.r("economy.scrap_base_hoard") } else { 0.0 }).round() as i32
}

/// The level each freed prisoner joins at, by his kind (the director, 2026-12-21: «Solo lo specialista»): from a
/// base the specialist at `base_rank` and the recruits with none; from a camp nobody has one.
pub fn freed_ranks(kinds: &[String], base: bool, base_rank: u32) -> Vec<u32> {
    kinds.iter().map(|k| if base && k != "recruit" { base_rank } else { 0 }).collect()
}

/// A sector's tier by its column (`sectorTier`).
pub fn sector_tier(col: u8) -> u8 {
    (1 + col / 3).min(3)
}

/// Men in hunter wave `n` (1 the first) of column `col`: `wave_size`, `wave_grow` more a wave and `wave_col_grow`
/// more a sector (the Horde grows by number along the run, the director's D-2).
pub fn wave_men(cat: &super::catalog::Catalog, col: u8, n: u32) -> usize {
    (cat.r("campaign.wave_size") + f64::from(n) * cat.r("campaign.wave_grow") + f64::from(col) * cat.r("campaign.wave_col_grow")).round().max(1.0) as usize
}

/// The tier of hunter wave `n` in column `col`: one more every `wave_tier_cols` sectors (the JS: 2), one more past
/// the fourth wave.
pub fn wave_tier(cat: &super::catalog::Catalog, col: u8, n: u32) -> u8 {
    let cols = cat.r("campaign.wave_tier_cols").round().max(1.0) as u8;
    (col / cols + 1 + u8::from(n > 3)).min(3)
}

/// The Horde's men for `men` at `tier`: × (1 + `tier_men_k` (tier − 1)). The Horde grows by number, not by health
/// (the director's D-2, design/bilanciamento.md): a tier once gave its men `tier_scale` more health each.
pub fn tier_men(cat: &super::catalog::Catalog, men: f64, tier: u8) -> f64 {
    men * (1.0 + cat.r("horde.tier_men_k") * f64::from(tier.max(1) - 1))
}

/// A camp's raiders for its tier: `(camp_men_base + camp_men_tier · tier) camp_men_k`, more by [`tier_men`], and
/// the man on its tower.
pub fn camp_men(cat: &super::catalog::Catalog, tier: u8) -> usize {
    tier_men(cat, (cat.r("horde.camp_men_base") + cat.r("horde.camp_men_tier") * f64::from(tier)) * cat.r("horde.camp_men_k"), tier).round() as usize + 1
}

/// One `step` of a camp's bar with `us` of ours and `them` of its men in the ring (`campStep`).
pub fn cap_step(cat: &super::catalog::Catalog, cap: f32, us: usize, them: usize, step: f32) -> (f32, Cap) {
    let t = cat.r("horde.cap_time").max(0.1) as f32;
    if us > 0 && them == 0 {
        let k = (1.0 + (us as f32 - 1.0) * cat.r("horde.cap_per_man") as f32).min(cat.r("horde.cap_max_k") as f32);
        ((cap + step / t * k).min(1.0), Cap::Taking)
    } else if us > 0 {
        (cap, Cap::Contested)
    } else if cap > 0.0 {
        ((cap - step / t * cat.r("horde.cap_decay") as f32).max(0.0), Cap::Losing)
    } else {
        (cap, Cap::Idle)
    }
}

/// A point `k` along the way from `a` to `b`, `side` metres to its right, within the map.
pub(super) fn along(a: Vec2, b: Vec2, k: f32, side: f32, map_m: f32) -> Vec2 {
    let d = (b - a).normalize_or_zero();
    (a + (b - a) * k + Vec2::new(d.y, -d.x) * side).clamp(Vec2::splat(8.0), Vec2::splat(map_m - 8.0))
}

/// The way `wps` of a wave's band `j` (design/ia-generale.md §2.1: never two bands on one spot): the first band's is the
/// road's; the others go beside it, `gap_m` apart, alternately left and right, each point on the nearest ground a man
/// stands on within `LANE_SNAP` cells of its lane, else on the road's own point.
pub fn wave_lane(nav: &crate::systems::pathing::NavGrid, pc: &crate::systems::pathing::PathCfg, wps: &[Vec2], j: usize, gap_m: f32) -> Vec<Vec2> {
    /// Cells searched for standable ground round a lane's point.
    const LANE_SNAP: i32 = 4;
    let off = gap_m * j.div_ceil(2) as f32 * if j % 2 == 0 { 1.0 } else { -1.0 };
    if off == 0.0 {
        return wps.to_vec();
    }
    (0..wps.len())
        .map(|i| {
            let way = (wps[(i + 1).min(wps.len() - 1)] - wps[i.saturating_sub(1)]).normalize_or_zero();
            crate::systems::mission::standable_near(nav, pc, wps[i] + Vec2::new(-way.y, way.x) * off, LANE_SNAP).unwrap_or(wps[i])
        })
        .collect()
}

/// A band of the Horde set down round `centre`: a raider of each trade of `kinds` (`crate::horde::trades`), of quality
/// `q` and tier `tier`, waypoints `wps`. It comes down calm, knowing nothing (design/percezione-informazione.md §6.3
/// F1): what it learns, it learns by its eyes, its ears, a report or an order. Returns its band and squad.
#[allow(clippy::too_many_arguments)]
pub fn horde_band(cfg: &GameConfig, cat: &super::catalog::Catalog, map: &VoxelMap, inf: &mut Infantry, b: &mut Battle, centre: Vec2, kinds: &[&str], q: u8, tier: u8, wps: Vec<Vec2>) -> Option<(usize, usize)> {
    let men = kinds.len();
    let hp = cfg.enemy.hp * (1.0 + cat.r("horde.tier_scale") as f32 * f32::from(tier.saturating_sub(1)));
    let s = match inf.spawn_band(map, &cfg.infantry, &cfg.role, &cfg.pathing, centre, &cfg.enemy.role, men, hp, Side::Raider) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("rustline campagna: una banda dell'Orda non scende, {e}");
            return None;
        }
    };
    crate::horde::trades::assign(&cfg.role, inf, s, kinds);
    b.add_band(&cfg.ai, s, men, q, wps);
    Some((b.bands.len() - 1, s))
}

/// Where the Horde's hunters come into a sector and the way they take (design/percezione-informazione.md §6.3 F1, F2):
/// from the map's edge on the road (`road`, its points), at the end farthest from the `exit` (behind the player, the way
/// he came), or from the edge nearest that end when the road stops short of it; then [`hunt_wps`]. A map `side_m` metres a side, a road's end within `p.wave_edge_m` of
/// its edge on it; `board`, the Horde's reports at `now`. Never within `p.wave_clear_m` of `ours` (our tank and our
/// men): then the road's other end, else the point of the map's edge farthest from them.
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::campaign::sector::wave_start;
/// let road: Vec<Vec2> = (0..200).map(|k| Vec2::new(100.0, 1.0 + k as f32)).collect();
/// let cfg = rustline::config::GameConfig::load(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml"))).unwrap();
/// let (at, wps) = wave_start(200.0, &road, Vec2::new(100.0, 199.0), &[], 0.0, &cfg.ai.perception, &[]);
/// assert_eq!(at, Vec2::new(100.0, 1.0), "the road's end on the edge, away from the exit");
/// assert!(wps.last().unwrap().y > 180.0, "up the road");
/// // our tank still by that end: the wave comes in by the other
/// let (at, _) = wave_start(200.0, &road, Vec2::new(100.0, 199.0), &[], 0.0, &cfg.ai.perception, &[Vec2::new(100.0, 20.0)]);
/// assert!(at.y > 180.0 && at.distance(Vec2::new(100.0, 20.0)) >= cfg.ai.perception.wave_clear_m);
/// ```
#[allow(clippy::too_many_arguments)]
pub fn wave_start(side_m: f32, road: &[Vec2], exit: Vec2, board: &[Contact], now: f32, p: &crate::systems::ai::PerceptionCfg, ours: &[Vec2]) -> (Vec2, Vec<Vec2>) {
    let edge_m = p.wave_edge_m;
    let h = edge_m * 0.5;
    let edge = |p: &Vec2| p.x.min(p.y).min(side_m - p.x).min(side_m - p.y);
    let on_edge: Vec<Vec2> = road.iter().copied().filter(|p| edge(p) <= edge_m).collect();
    let mut ends: Vec<Vec2> = if on_edge.is_empty() { road.first().into_iter().chain(road.last()).copied().collect() } else { on_edge };
    // the ends farthest from the exit first (behind the player)
    ends.sort_by(|a, b| b.distance(exit).total_cmp(&a.distance(exit)));
    // a road that stops short of the edge: in from the edge's nearest point, half `edge_m` in, straight to its end
    let entry_of = |end: Vec2| {
        if edge(&end) <= edge_m {
            end
        } else {
            [Vec2::new(h, end.y), Vec2::new(side_m - h, end.y), Vec2::new(end.x, h), Vec2::new(end.x, side_m - h)].into_iter().min_by(|a, b| a.distance(end).total_cmp(&b.distance(end))).unwrap_or(end)
        }
    };
    let mut cands: Vec<Vec2> = ends.into_iter().map(entry_of).collect();
    if cands.is_empty() {
        cands.push(Vec2::splat(edge_m));
    }
    let gap = |q: Vec2| ours.iter().map(|o| o.distance(q)).fold(f32::INFINITY, f32::min);
    let entry = match cands.iter().copied().find(|&q| gap(q) >= p.wave_clear_m) {
        Some(q) => q,
        None => {
            // every road end too near us: the point of the edge farthest from us, a point every `hunt_step_m` round it
            let step = p.hunt_step_m.max(5.0);
            let n = ((side_m - 2.0 * h) / step).ceil().max(1.0) as usize;
            let along = (0..=n).map(|k| h + (side_m - 2.0 * h) * k as f32 / n as f32);
            let rim: Vec<Vec2> = along.flat_map(|a| [Vec2::new(a, h), Vec2::new(a, side_m - h), Vec2::new(h, a), Vec2::new(side_m - h, a)]).collect();
            rim.into_iter().chain(cands).max_by(|a, b| gap(*a).total_cmp(&gap(*b))).unwrap_or(Vec2::splat(edge_m))
        }
    };
    (entry, hunt_wps(entry, road, board, now, p))
}

/// Where we are, that a wave keeps away from ([`wave_start`]): the tank at `tank`, and our living men.
pub(super) fn ours_at(inf: &Infantry, tank: Vec2) -> Vec<Vec2> {
    let men = inf.squads.iter().filter(|q| q.side == crate::systems::infantry::Side::Player).flat_map(|q| q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos));
    std::iter::once(tank).chain(men).collect()
}

/// The way of a band of hunters setting off from `from` (§6.3 F1): to the freshest report on the `board` (younger than
/// `p.report_keep_s` at `now`), if any; else up the `road` from its point nearest `from` to its farther end, a point
/// every `p.hunt_step_m`.
pub fn hunt_wps(from: Vec2, road: &[Vec2], board: &[Contact], now: f32, p: &crate::systems::ai::PerceptionCfg) -> Vec<Vec2> {
    if let Some(r) = board.iter().filter(|c| now - c.t <= p.report_keep_s).max_by(|a, b| a.t.total_cmp(&b.t)) {
        return vec![from, r.at];
    }
    let Some(k) = (0..road.len()).min_by(|&a, &b| road[a].distance(from).total_cmp(&road[b].distance(from))) else { return vec![from] };
    let way: Vec<Vec2> = if k < road.len() / 2 { road[k..].to_vec() } else { road[..=k].iter().rev().copied().collect() };
    let mut wps = vec![from];
    let mut last = from;
    for q in way {
        if q.distance(last) >= p.hunt_step_m {
            wps.push(q);
            last = q;
        }
    }
    if let Some(&end) = road.get(if k < road.len() / 2 { road.len() - 1 } else { 0 })
        && wps.last() != Some(&end)
    {
        wps.push(end);
    }
    wps
}

/// The fuel depot's name, the Horde's vehicle the sabotage blows up (js missions.js `sabotage`).
pub const DEPOT: &str = "Deposito di carburante";

/// A depot of the Horde's in a depot yard of the map that no mission is about (design/ia-generale.md §4): its title.
pub const STORES: &str = "DEPOSITO";

/// The vehicle the Horde's base keeps in its yard when its tier brings none.
const BASE_VEHICLE: &str = "technical";

/// The four who guard a depot no camp stands by.
const DEPOT_GUARD: [&str; 4] = ["r_rifle", "r_rifle", "r_mg", "r_rifle"];

/// A depot yard's reach from its depot, metres: the stores lying in it go up with the depot (half a map tile).
pub const DEPOT_YARD_M: f32 = 16.0;

/// A warlord's escort on foot (js missions.js `warlord`: two rifles, a rocket, a kamikaze; two bikes ride with him).
pub const ESCORT: [&str; 4] = ["r_rifle", "r_rifle", "r_rpg", "r_bomber"];

/// The vehicle of a raider warlord of `tier`: a scrap tank from tier 2, a technical below.
pub fn warlord_kind(tier: u8) -> &'static str {
    if tier >= 2 { "r_tank" } else { "technical" }
}

/// A raider warlord in his vehicle with his escort (missions.js `warlord`): a scrap tank from tier 2, a technical
/// below, `warlord_hp` times its hit points and his name, in band `band` (the escort's men) with two bikes beside him.
pub fn warlord(fleet: &mut crate::horde::Fleet, cat: &super::catalog::Catalog, at: Vec2, tier: u8, band: usize, wps: Vec<Vec2>, title: &str) {
    let kind = warlord_kind(tier);
    let spawn = |kind: &str, hp_k: f32, title: Option<String>| crate::horde::Spawn { kind: kind.into(), at, spread: 6.0, tier, band: Some(band), wps: wps.clone(), alert: None, hp_k, title };
    fleet.ask(spawn(kind, cat.r("campaign.warlord_hp") as f32, Some(title.into())));
    fleet.ask(spawn("bike", 1.0, None));
    fleet.ask(spawn("bike", 1.0, None));
    println!("rustline campagna: {title} nel suo {kind}, tier {tier}, con due moto");
}

/// The men of an ambush group of a sector of `tier` (js run.js: two rifles and a machine gun, a rocket from tier 2, a
/// third rifle from tier 3).
pub fn ambush_kinds(tier: u8) -> Vec<&'static str> {
    let mut k = vec!["r_rifle", "r_rifle", "r_mg"];
    if tier >= 2 {
        k.push("r_rpg");
    }
    if tier >= 3 {
        k.push("r_rifle");
    }
    k
}

/// How many ambush groups a sector of `tier` lies in wait with, of `posts` posts and at most `most` (js run.js,
/// iteration 151, `ambush_groups`): none in the first sector, one, two from tier 3.
pub fn ambush_count(tier: u8, posts: usize, most: usize) -> usize {
    if tier <= 1 { 0 } else { most.min(posts).min(if tier >= 3 { 2 } else { 1 }) }
}

/// Once the tactical map is read (crate::campaign::intel::build_tac): from sector 2 on, the Horde's ambush groups on
/// the best posts over the chokepoints (js run.js, iteration 151, the approved posture "imboscata": a group hidden on a
/// chokepoint that opens fire all together). Each is a band of its own with the ambush's post (crate::systems::ai::Post),
/// its men facing the road; how it waits, holds its fire and shows is the Horde's (crate::systems::combat).
#[allow(clippy::too_many_arguments)]
pub fn place_ambushes(
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    mut play: ResMut<SectorPlay>,
    tac: Option<Res<crate::world::tacmap::TacMap>>,
    map: Option<Res<VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    battle: Option<ResMut<Battle>>,
) {
    let (Some(tac), Some(map), Some(mut inf), Some(mut b)) = (tac, map, inf, battle) else { return };
    if play.ambushed || !play.ready {
        return;
    }
    play.ambushed = true;
    let cat = &run.cat;
    let node = &run.camp().nodes[run.save.node];
    if node.fin {
        return;
    }
    let tier = sector_tier(node.col);
    let n = ambush_count(tier, tac.ambush.len(), cat.r("tactics.ambush_groups").max(0.0) as usize);
    let mut posts = tac.ambush.clone();
    posts.sort_by(|a, c| c.s.total_cmp(&a.s));
    let mut d = Dice::new(run.save.sector_seed() as u32 ^ 0x0a3b_05e7);
    for p in posts.into_iter().take(n) {
        let at = Vec2::new(p.x, p.z);
        let q = foe_quality(cat, tier, &run.doc, node.col, d.next());
        let kinds = ambush_kinds(tier);
        let Some((bi, s)) = horde_band(&cfg, cat, &map, &mut inf, &mut b, at, &kinds, q, tier, vec![at]) else { continue };
        b.bands[bi].post = crate::systems::ai::Post::Ambush;
        for m in &mut inf.squads[s].soldiers {
            m.heading = p.face;
        }
        play.ambushes.push(bi);
        println!("rustline campagna: un'imboscata di {} uomini sulla strettoia presso ({:.0}, {:.0})", kinds.len(), p.choke[0], p.choke[1]);
    }
}

/// Once the mission stands: the camps, the mission's objective, the Horde's clock for the waves.
#[allow(clippy::too_many_arguments)]
pub fn setup(
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    mut play: ResMut<SectorPlay>,
    map: Option<Res<VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    battle: Option<ResMut<Battle>>,
    mission: Option<ResMut<Mission>>,
    tanks: Query<&Tank>,
    link: Res<SquadLink>,
    mut fleet: ResMut<crate::horde::Fleet>,
    land: Option<Res<MapLand>>,
    content: Option<Res<crate::content::data::Content>>,
) {
    let (Some(map), Some(mut inf), Some(mut b), Some(mut m)) = (map, inf, battle, mission) else { return };
    if play.ready || !link.placed {
        return;
    }
    let Ok(t) = tanks.single() else { return };
    play.ready = true;
    let cat = &run.cat;
    let camp = run.camp();
    let node = &camp.nodes[run.save.node];
    let spec = camp.node_spec(run.save.node);
    let mut d = Dice::new(run.save.sector_seed() as u32 ^ 0x5ec7_0c1e);
    let side_m = map.side_m();
    let tier = sector_tier(node.col);
    // the Horde's commander's level (design/ia-generale.md §2.7): by the column, 5 for the last battle;
    // the share of its bands with a radio (P7)
    // (a level higher by an outpost of the Horde's built on the sector or beside it, step G6c)
    b.set_level(&cfg.ai, &inf, super::ops::stage_level(cat, camp, run.save.node, crate::systems::command::level_for(&cfg.ai.command, node.col, node.fin)));
    // and the Horde's pressure on the campaign (§3.2): it raises the general's cap
    b.cmd_pressure = run.save.camp.pressure;
    // the camps: on the map's camp sites, each round its bunker (js run.js, world.js wgSites), the nearest the start
    // first; with none, along the way to the exit, off to alternate sides
    // (and a camp more by an outpost of the Horde's built on the sector or beside it, step G6c)
    let mut n = if node.fin { 0 } else { spec.camps as usize + super::ops::fob_camps(cat, camp, run.save.node) };
    let rules = crate::systems::combat::Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
    let mut sites: Vec<Site> = land.as_ref().map(|l| l.sites.iter().filter(|s| s.kind == SiteKind::Camp).copied().collect()).unwrap_or_default();
    // nearest the start first (js world.js:253), so the grade climbs on the way
    sites.sort_by(|a, b| Vec2::new(a.x as f32, a.z as f32).distance(t.pos).total_cmp(&Vec2::new(b.x as f32, b.z as f32).distance(t.pos)));
    // the Horde's base (design/ia-generale.md §4, step G5c): its site is always manned, the last of the camps the
    // sector has and so the highest grade
    let base_at = land.as_ref().and_then(|l| l.made.base).filter(|_| !node.fin).map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5));
    let on_base = |s: &Site| base_at.is_some_and(|at| Vec2::new(s.x as f32 + 0.5, s.z as f32 + 0.5).distance(at) <= crate::horde::command::CAMP_SAME_M);
    if let Some(k) = sites.iter().position(on_base) {
        n = n.max(1);
        let s = sites.remove(k);
        sites.insert((n - 1).min(sites.len()), s);
    }
    // the camp of the Horde's radio relay is always manned too (§3.1, step G6c): the radio post stands in it
    let relay_at = land.as_ref().and_then(|l| l.made.relay).filter(|_| !node.fin && base_at.is_none()).map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5));
    if let Some(at) = relay_at {
        n = keep_manned(&mut sites, n, at);
    }
    // and the camp the Horde's outpost is being built by (§3.1, step G6c): its engineers work there
    let site_at = land.as_ref().and_then(|l| l.made.site).filter(|_| !node.fin && base_at.is_none()).map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5));
    if let Some(at) = site_at {
        n = keep_manned(&mut sites, n, at);
    }
    // F1: the cult's shrine and the rats' enclave, and how far the camps with no site of their own keep from them (the
    // map keeps them off the camps that have one; the coordinator's note, 2026-12-20)
    let away = match (node.faction.as_deref(), land.as_ref().and_then(|l| l.made.settle), run.modules.as_ref()) {
        (Some("culto" | "ratti"), Some(sp), Some(mc)) => Some((Vec2::new(sp.at[0] as f32, sp.at[1] as f32) / 10.0, mc.settle_clear_m)),
        _ => None,
    };
    // the bands' posts of rest and the general's places keep as far (the factions' note, 2026-12-21)
    b.keep_off = away;
    for i in 0..n {
        // the camps nearer the start first, each a grade higher than the last as the JS's (world.js:254)
        let tier = camp_tier(tier, i, n);
        let k = 0.35 + 0.5 * (i as f32 + 0.5) / n as f32;
        let side = if i % 2 == 0 { 22.0 } else { -22.0 } + (d.next() as f32 - 0.5) * 8.0;
        let site = sites.get(i);
        // the base is manned as a camp of `base_tier` at least: three bands
        let is_base = site.is_some_and(on_base);
        let tier = if is_base { tier.max(cfg.ai.command.base_tier) } else { tier };
        let centre = site.map_or_else(
            || {
                // by a faction's place (`away`): the first of these spots that far from it, else the farthest
                let spots = [(0.0, 1.0), (0.0, -1.0), (0.0, 2.0), (0.0, -2.0), (0.12, 1.0), (0.12, -1.0), (-0.12, 1.0), (-0.12, -1.0)].map(|(dk, s)| along(t.pos, m.exit, (k + dk).clamp(0.2, 0.95), side * s, side_m));
                match away {
                    Some((sp, clear)) => spots.iter().copied().find(|c| c.distance(sp) >= clear).unwrap_or_else(|| spots.iter().copied().max_by(|a, b| a.distance(sp).total_cmp(&b.distance(sp))).unwrap_or(spots[0])),
                    None => spots[0],
                }
            },
            |s| Vec2::new(s.x as f32 + 0.5, s.z as f32 + 0.5),
        );
        let bunker = site.and_then(|s| Bunker::of(&map, s));
        let q = foe_quality(cat, tier, &run.doc, node.col, d.next());
        // its men (`squadKinds` of its quality, a machine gun on its tower from tier 2, `campExtras`)
        let mut kinds = squad_kinds(q, &run.doc, camp_men(cat, tier), &mut || d.next() as f32);
        kinds.extend(camp_extras(tier, &mut || d.next() as f32));
        // parted into small bands, each with its specialist (design/ia-generale.md §2.1): the first is the garrison, on
        // the camp's ring; the others stand on their own posts of rest round it, and all of them hold the camp
        let gen_k = &cfg.ai.command;
        let formed = form(&kinds, &wanted(Group::Camp, tier, d.next() as f32), gen_k.band_max as usize, gen_k.at_per_band as usize);
        let mut bands: Vec<(usize, usize)> = Vec::new();
        for f in &formed {
            let at = if bands.is_empty() { centre } else { b.rest_post(&rules, &inf, usize::MAX, centre) };
            let Some((band, s)) = horde_band(&cfg, cat, &map, &mut inf, &mut b, at, &f.kinds, q, tier, vec![at]) else { continue };
            b.bands[band].role = f.role;
            b.bands[band].post = crate::systems::ai::Post::Camp;
            if !bands.is_empty() {
                b.bands[band].homes = inf.squads[s].soldiers.iter().map(|x| x.pos).collect();
            }
            bands.push((band, s));
        }
        let Some(&(band, s)) = bands.first() else { continue };
        // each man of the garrison on a post of the camp's ring, the i x 3rd (js run.js:43), or the nearest he can stand on along its
        // ray (a wall or a ditch where the ring runs), never on another's; his own post, to guard
        let spots = camp_spots(centre);
        let mut homes: Vec<Vec2> = Vec::new();
        for k in 0..inf.squads[s].soldiers.len() {
            let nav = &inf.nav;
            let ok = |p: Vec2, homes: &[Vec2]| {
                nav.cell_at(p).is_some_and(|c| nav.standable(c, &cfg.pathing) && nav.water[nav.idx_of(c)] <= cfg.pathing.ford_m && !nav.perch(c))
                    && homes.iter().all(|h| h.distance(p) >= cfg.infantry.separation_m)
            };
            let post = (0..spots.len()).flat_map(|j| [0.0, -1.0, 1.0, -2.0, 2.0, 3.0].map(move |dr| (j, dr))).find_map(|(j, dr)| {
                let p = centre + (spots[(k * 3 + j) % spots.len()] - centre) * (1.0 + dr / 5.2);
                ok(p, &homes).then_some(p)
            });
            let m = &mut inf.squads[s].soldiers[k];
            if let Some(p) = post {
                m.pos = p;
                m.y = ground_y(&map, p);
            }
            homes.push(m.pos);
        }
        b.bands[band].post = crate::systems::ai::Post::Camp;
        b.bands[band].homes = homes;
        // its lookout on the lookout's place, 3.5 m east and 6.5 m north of the middle (js biomes.js `c.tower`, run.js
        // `addRaider(..., fixed)`): a machine gunner from tier 2, a rifleman below, holding his post
        // (the base: one by each of its two towers, in opposite corners of its yard)
        let looks = if is_base { vec![centre + Vec2::new(-9.0, -6.0), centre + Vec2::new(9.0, 6.0)] } else { vec![centre + Vec2::new(3.0, -7.0)] };
        let lk = if tier >= 2 { "r_mg" } else { "r_rifle" };
        for look in looks {
            if horde_band(&cfg, cat, &map, &mut inf, &mut b, look, &[lk], q, tier, vec![look]).is_some() {
                let bi = b.bands.len() - 1;
                b.bands[bi].post = crate::systems::ai::Post::Fort;
            }
        }
        let alive: Vec<Vec2> = inf.squads[s].soldiers.iter().map(|x| x.pos).collect();
        let at = alive.iter().sum::<Vec2>() / alive.len().max(1) as f32;
        const NAMES: [&str; 8] = ["Teschio", "Ruggine", "Corvo", "Lamiera", "Cenere", "Chiodo", "Sciacallo", "Fango"];
        let name = format!("{} {}", if is_base { "la base" } else { "il campo" }, NAMES[i % NAMES.len()]);
        play.camps.push(CampSite { at, tier, band, bands: bands.iter().map(|x| x.0).collect(), cap: 0.0, st: Cap::Idle, how: None, name, said_t: -99.0, bunker, base: is_base });
        // its vehicles (`campExtras`): bikes or a buggy from tier 2, a scrap tank or a truck and a gun from tier 3;
        // the base keeps one at least in its yard
        let mut vehicles = crate::horde::camp_vehicles(tier, || d.next());
        if is_base && vehicles.is_empty() {
            vehicles.push((BASE_VEHICLE, 8.0));
        }
        if is_base {
            println!("rustline campagna: la base dell'Orda a {centre:.0}: {} bande, {} mezzi", bands.len(), vehicles.len());
        }
        for (kind, spread) in vehicles {
            fleet.ask(crate::horde::Spawn { kind: kind.into(), at: centre, spread, tier, band: Some(band), wps: vec![centre], alert: None, hp_k: 1.0, title: None });
        }
    }
    // the building site of the outpost the Horde is building (§3.1, step G6c): a band of engineers at work on it, by
    // the camp's garrison
    if let Some(at) = site_at {
        let post = b.rest_post(&rules, &inf, usize::MAX, at);
        let q = foe_quality(cat, tier, &run.doc, node.col, d.next());
        if let Some((band, _)) = horde_band(&cfg, cat, &map, &mut inf, &mut b, post, &engineers(cfg.ai.command.eng_men as usize), q, tier, vec![post]) {
            b.bands[band].role = crate::systems::command::BandRole::Engineers;
            b.bands[band].post = crate::systems::ai::Post::Fort;
            play.site_band = Some(band);
            play.site_camp = play.camps.iter().position(|c| c.at.distance(at) <= crate::horde::command::CAMP_SAME_M);
            println!("rustline campagna: il cantiere dell'Orda a {at:.0}, genieri della banda {band}, campo {:?}", play.site_camp);
        }
    }
    // the engineers (design/ia-generale.md §2.9): a band or two by the commander's level, on a post of rest by the camp
    // farthest from the start, else by the way to the exit; no work of their own yet, they fight as riflemen
    if !node.fin {
        for _ in 0..engineer_bands(cfg.ai.command.eng_bands[usize::from(tier.clamp(1, 5)) - 1], d.next() as f32) {
            let by = play.camps.last().map_or_else(|| along(t.pos, m.exit, 0.7, 0.0, side_m), |c| c.at);
            let at = b.rest_post(&rules, &inf, usize::MAX, by);
            let q = foe_quality(cat, tier, &run.doc, node.col, d.next());
            if let Some((band, _)) = horde_band(&cfg, cat, &map, &mut inf, &mut b, at, &engineers(cfg.ai.command.eng_men as usize), q, tier, vec![at]) {
                b.bands[band].role = crate::systems::command::BandRole::Engineers;
                b.bands[band].post = crate::systems::ai::Post::Fort;
            }
        }
    }
    // the roaming patrols' vehicles (`patrolKinds`: a bike gang, a scrap tank with its riflemen)
    for v in &m.vehicles {
        fleet.ask(crate::horde::Spawn { kind: v.kind.into(), at: v.at, spread: 10.0, tier: v.tier, band: v.band, wps: v.wps.clone(), alert: None, hp_k: 1.0, title: None });
    }
    if !m.vehicles.is_empty() {
        println!("rustline campagna: pattuglie con mezzi: {}", m.vehicles.iter().map(|v| v.kind).collect::<Vec<_>>().join(", "));
    }
    // one of the Rats' hulls, rare, by their stance toward us: an ally's by our tank, a foe's toward the exit
    // (src/horde/rats.rs; its own dice, the rolls above stay as they were); or, in a hull's place, one of their super
    // specialists (super::rats_men)
    let main: Vec<Vec2> = land.as_ref().map_or(Vec::new(), |l| l.roads.main.iter().map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5)).collect());
    if let Some(c) = content.as_deref()
        && !node.fin
        && super::rats_men::set_down(&cfg, &run, c, &map, &mut inf, &mut b, &mut play, &main, t.pos, m.exit)
    {
        use super::encounters::{Stance, stance};
        let ally = match stance(cat, camp, "ratti") {
            Stance::Friend => Some(true),
            Stance::Hostile => Some(false),
            Stance::Neutral => None,
        };
        crate::horde::rats::field_in_sector(c, &mut fleet, u32::from(node.col), node.faction.as_deref() == Some("ratti"), ally, run.save.sector_seed() as u32, t.pos, m.exit, tier);
    }
    // the mission
    // an automatic run may ask for a mission (`RUSTLINE_AUTO_MISSION=<id>`, to look at it)
    let kind = run.auto.as_ref().and_then(|_| std::env::var("RUSTLINE_AUTO_MISSION").ok()).filter(|k| cat.mission(k).is_some()).unwrap_or_else(|| node.mission.clone());
    let def = cat.mission(&kind).cloned();
    let mut o = Objective { kind: kind.clone(), done: def.as_ref().is_some_and(|x| x.starts_done), ..Objective::default() };
    // the Horde's depots (design/ia-generale.md §4): one in each depot yard of the map, guarded by the camp whose men
    // stand by it, else by four of its own who hold the yard
    let mut depots: Vec<(Vec2, Option<usize>)> = Vec::new();
    for dp in land.as_ref().filter(|_| !node.fin).map_or(&[][..], |l| &l.depots[..]) {
        let at = Vec2::from(*dp);
        let by_camp = play.camps.iter().find(|c| c.at.distance(at) <= cfg.ai.command.struct_guard_m).map(|c| c.band);
        let band = by_camp.or_else(|| {
            let q = foe_quality(cat, tier, &run.doc, node.col, d.next());
            let (bi, _) = horde_band(&cfg, cat, &map, &mut inf, &mut b, at + Vec2::new(4.0, 0.0), &DEPOT_GUARD, q, tier, vec![at])?;
            b.bands[bi].post = crate::systems::ai::Post::Fort;
            Some(bi)
        });
        depots.push((at, band));
    }
    let depot = |fleet: &mut crate::horde::Fleet, at: Vec2, band: Option<usize>, title: &str| {
        fleet.ask(crate::horde::Spawn { kind: "depot".into(), at, spread: 4.0, tier, band, wps: vec![at], alert: None, hp_k: 1.0, title: Some(title.into()) });
    };
    // the Horde's prisoners (design/ia-generale.md §4, step G5d): in the cage the map built by a camp, on the rescue's
    // stage and in a base; from a base a specialist is among them
    let cage = land.as_ref().and_then(|l| l.made.prison).map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5));
    if let Some(cage) = cage
        && let Some(i) = play.camps.iter().position(|c| c.at.distance(cage) <= crate::horde::command::CAMP_SAME_M)
        && (kind == "rescue" || play.camps[i].base)
    {
        let base = play.camps[i].base;
        let men = cat.r("campaign.prison_men").round().max(1.0) as usize;
        // a base holds one to three, the specialist among them (one that rolled its hoard of scrap has a cage only
        // on the rescue's stage: the mission's prisoners, as many as a camp's)
        let kinds = if base {
            base_kinds(base_prisoners(cat, run.save.sector_seed()).unwrap_or(men), PRISON_SPECIALISTS[d.below(PRISON_SPECIALISTS.len())])
        } else {
            vec!["recruit".to_string(); men]
        };
        let roles: Vec<&str> = cfg.role.iter().map(|r| r.id.as_str()).collect();
        match inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, cage, "rifle", kinds.len(), cfg.infantry.hp, Side::Player) {
            Ok(s) => {
                for (x, k) in inf.squads[s].soldiers.iter_mut().zip(&kinds) {
                    if let Some(r) = super::squads::role_for(cat, k, &roles).and_then(|id| cfg.role.iter().position(|d| d.id == id)) {
                        x.role = r;
                    }
                }
                (inf.squads[s].name, inf.squads[s].named) = ("Prigionieri".into(), true);
                b.set_prison(&mut inf, cage, s, base);
                (play.prison_camp, play.prison_kinds) = (Some(i), kinds);
                println!("rustline campagna: {} prigionieri dell'Orda nella gabbia di {}", inf.squads[s].soldiers.len(), play.camps[i].name);
            }
            Err(e) => eprintln!("rustline campagna: i prigionieri non stanno nella gabbia, {e}"),
        }
    }
    match kind.as_str() {
        "camp" | "rescue" => {
            if play.camps.is_empty() {
                o.kind = "exit".into();
                o.done = true;
            } else {
                // the rescue is of the cage's camp, where the stage has a cage
                o.camp = Some(play.prison_camp.filter(|_| kind == "rescue").unwrap_or_else(|| d.below(play.camps.len())));
            }
        }
        "cache" => o.target = Some(along(t.pos, m.exit, 0.45 + 0.25 * d.next() as f32, 6.0, side_m)),
        "hold" => {
            o.target = Some(along(t.pos, m.exit, 0.45 + 0.15 * d.next() as f32, 0.0, side_m));
            o.need = cat.r("campaign.hold_time") as f32;
            o.wave_t = 6.0;
            o.exit_r = m.exit_r;
            m.exit_r = 0.0; // the exit stays shut until the spot is held (`exitShut`)
        }
        "hunt" => {
            let at = along(t.pos, m.exit, 0.55 + 0.2 * d.next() as f32, 10.0, side_m);
            let wps: Vec<Vec2> = (0..3).map(|k| at + Vec2::from_angle(k as f32 * 2.1) * 14.0).collect();
            let q = foe_quality(cat, tier + 1, &run.doc, node.col, d.next());
            if let Some((bi, _)) = horde_band(&cfg, cat, &map, &mut inf, &mut b, at, &ESCORT, q, tier, wps.clone()) {
                warlord(&mut fleet, cat, at, tier, bi, wps, "Il Rasoio");
                o.boss = Some("Il Rasoio".into());
            }
        }
        "sabotage" => {
            // the Horde's fuel depot (`sabotage`): the one in the map's depot yard; with none, by the last camp in its
            // band, else by the way with four to guard it
            let (at, band) = match (depots.is_empty(), play.camps.last()) {
                (false, _) => depots.remove(0),
                (true, Some(c)) => (c.at + Vec2::new(6.0, 6.0), Some(c.band)),
                (true, None) => {
                    let p = along(t.pos, m.exit, 0.6, 8.0, side_m);
                    let q = foe_quality(cat, tier, &run.doc, node.col, d.next());
                    (p, horde_band(&cfg, cat, &map, &mut inf, &mut b, p + Vec2::new(4.0, 0.0), &DEPOT_GUARD, q, tier, vec![p]).map(|x| x.0))
                }
            };
            depot(&mut fleet, at, band, DEPOT);
            o.target = Some(at);
            o.boss = Some(DEPOT.into());
        }
        // the refugees (`escort`): escort_count of them 7 m behind the tank, a squad of ours nobody commands
        "escort" => {
            let n = cat.r("campaign.escort_count").round().max(1.0) as usize;
            let back = t.pos - Vec2::new(t.heading.sin(), t.heading.cos()) * 7.0;
            if let Ok(s) = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, back, "civ", n, cfg.infantry.hp, Side::Player) {
                inf.squads[s].ward = true;
                inf.squads[s].name = "Profughi".into();
                (o.civs, o.n0, o.civs_alive, o.exit) = (Some(s), n, n, m.exit);
            } else {
                o.kind = "exit".into();
                o.done = true;
            }
        }
        // the last stand (`setupFinal`): the exit is the Horde's gate, nobody leaves
        "defend" => {
            o.exit_r = m.exit_r;
            m.exit_r = 0.0;
            play.last = Some(LastStand { gate: m.exit, base: t.pos, ..LastStand::default() });
            b.say("Comando", &format!("Il campo dell'esercito. L'Orda arriva dal suo cancello: {} ondate, l'ultima con il Capo. Prepara le difese.", cat.r("campaign.final_waves")));
        }
        _ => {}
    }
    // the depots the mission is not about
    for &(at, band) in &depots {
        depot(&mut fleet, at, band, STORES);
    }
    if !depots.is_empty() {
        println!("rustline campagna: {} depositi dell'Orda nei cortili della mappa", depots.len());
    }
    play.obj = o;
    play.wave_t = 0.0;
    play.dice = Some(d);
    // the Horde's operations the player knows of that weigh on this stage (design/ia-generale.md §3.1, step G6b)
    if play.last.is_none() {
        let c = &run.save.camp;
        if c.ops.iter().any(|x| x.kind == super::ops::OpKind::Reinforce && x.up && x.known && x.node == run.save.node) {
            b.say("Comando", "L'Orda ha rinforzato il fronte su questo settore: aspettati più pattuglie.");
        }
        if let Some(sign) = super::ops::hunt_sign(c) {
            b.say("Comando", &format!("Ci danno la {sign}. I cacciatori arriveranno prima del solito, e lui con la prima ondata."));
        }
        if super::ops::site_here(c, run.save.node).is_some_and(|x| x.known) && land.as_ref().is_some_and(|l| l.made.site.is_some()) {
            b.say("Comando", "Su questo settore l'Orda sta costruendo un avamposto. Uccidi i suoi genieri al cantiere o prendi il campo: niente base, e il suo fronte perde una mossa.");
        }
        if super::ops::relay_here(c, run.save.node).is_some_and(|x| x.known) && land.as_ref().is_some_and(|l| l.made.relay.is_some()) {
            b.say("Comando", "Su questo settore c'è il ponte radio dell'Orda, sotto l'antenna alta. Abbattilo o prendilo: i cacciatori arriveranno in ritardo per le prossime tappe.");
        }
        // the supplies of a convoy arrived: the hunters carry more rockets (§3.1, step G6c)
        if c.q.get(super::ops::SUPPLY_KEY).copied().unwrap_or(0) > 0 {
            b.say("Comando", "I rifornimenti dell'Orda sono arrivati: i suoi cacciatori portano più razzi.");
        }
        // a convoy of the Horde's on its way across this stage (§3.1, step G6c): its truck and escort on the main road
        let road: Vec<Vec2> = land.as_ref().map_or(Vec::new(), |l| l.roads.main.iter().map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5)).collect());
        if super::ops::convoy_here(c, run.save.node).is_some() {
            let mut d = Dice::new(run.save.sector_seed() as u32 ^ CONVOY_ROLL);
            play.convoy = super::convoy::plan(cat, c, run.save.node, &road, m.exit, PRISON_SPECIALISTS[d.below(PRISON_SPECIALISTS.len())]);
            if let Some(cv) = &play.convoy {
                println!("rustline campagna: un convoglio dell'Orda su questa tappa, parte a {:.0} s da {:.0}", cv.start_t, cv.way[0]);
                if let Some(kind) = cv.kind.filter(|_| c.ops.iter().any(|x| x.node == run.save.node && !x.up && x.known)) {
                    b.say("Comando", &super::convoy::briefing(kind, cv.start_t));
                }
            }
        }
    }
    println!(
        "rustline campagna: settore con {} campi, missione {}{}",
        play.camps.len(),
        play.obj.kind,
        if play.obj.missing { " (non ancora nel porting)" } else { "" }
    );
}

/// Each frame of play: the hunter waves, the camps' bars, the mission; Enter leaves once the mission is done.
#[allow(clippy::too_many_arguments)]
pub fn step(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    cfg: Res<GameConfig>,
    mut run: ResMut<CampaignRun>,
    mut play: ResMut<SectorPlay>,
    mut scrap: ResMut<Scrap>,
    map: Option<Res<VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    battle: Option<ResMut<Battle>>,
    mission: Option<ResMut<Mission>>,
    tanks: Query<&Tank>,
    mut link: ResMut<SquadLink>,
    (mut fleet, mut sfx, ask, land): (ResMut<crate::horde::Fleet>, ResMut<super::CampaignSfx>, Option<ResMut<crate::presentation::interface::LeaveAsk>>, Option<Res<MapLand>>),
) {
    let (Some(map), Some(mut inf), Some(mut b), Some(mut m)) = (map, inf, battle, mission) else { return };
    if !play.ready || m.outcome != Outcome::Playing || run.screen != ScreenMode::Shut {
        return;
    }
    // the main road's cells as points: where the Horde's waves come in (§6.3 F2)
    let road: Vec<Vec2> = land.as_ref().map_or(Vec::new(), |l| l.roads.main.iter().map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5)).collect());
    // a camp fallen or a mission done pays: the coin (js camps.js:38, missions.js:21, :77, :130)
    let scrap0 = scrap.0;
    let Ok(t) = tanks.single() else { return };
    let dt = time.delta_secs();
    let cat = run.cat.clone();
    let node = run.camp().nodes[run.save.node].clone();
    let mut d = play.dice.take().unwrap_or_else(|| Dice::new(7));
    // the last stand: its waves instead of the hunters
    if let Some(mut last) = play.last.take() {
        final_update(&cfg, &cat, &mut run, &mut last, &map, &mut inf, &mut b, &mut m, &mut d, &mut fleet);
        play.last = Some(last);
        play.dice = Some(d);
        return;
    }
    // the hunters, once the Horde has found the tank
    if run.horde_t <= 0.0 {
        play.wave_t -= dt;
        if play.wave_t <= 0.0 {
            play.wave_n += 1;
            play.wave_t = cat.r("campaign.wave_every") as f32;
            let tier = wave_tier(&cat, node.col, play.wave_n);
            // the Horde's pressure gives each wave more men (design/ia-generale.md §3.2)
            let n = tier_men(&cat, wave_men(&cat, node.col, play.wave_n) as f64 + super::ops::wave_more(&cat, run.save.camp.pressure), tier).round() as usize;
            // F1, F2 (design/percezione-informazione.md §6.3): from the map's edge on the road behind the player, calm,
            // up the road or to the freshest report on the Horde's board
            let (at, wps) = wave_start(map.side_m(), &road, m.exit, &b.board, b.t, &cfg.ai.perception, &ours_at(&inf, t.pos));
            let q = foe_quality(&cat, tier, &run.doc, node.col, d.next());
            // its men and its vehicles (`waveKinds`): a squad of its quality, and by the wave's flavour dogs, bikes,
            // rabble, a truck, a buggy or a scrap tank with a flamer
            let flavour = d.next();
            let mut kinds = wave_kinds(q, &run.doc, n, play.wave_n, tier, flavour, &mut || d.next() as f32);
            // they hunt the tank: more of them carry rockets (horde.hunter_rpg, design/bilanciamento.md C1), more
            // still after a convoy of supplies arrived (design/ia-generale.md §3.1, step G6c)
            crate::horde::trades::hunters(&mut kinds, super::ops::rocket_share(&cat, &run.save.camp));
            // parted into small bands, the anti-tank band first (design/ia-generale.md §2.1), side by side where they
            // come in
            let gen_k = &cfg.ai.command;
            let formed = form(&kinds, &wanted(Group::Wave, tier, d.next() as f32), gen_k.band_max as usize, gen_k.at_per_wave_band as usize);
            let mut band = None;
            for (j, f) in formed.iter().enumerate() {
                let lane = wave_lane(&inf.nav, &cfg.pathing, &wps, j, gen_k.rest_gap_m);
                let from = wave_lane(&inf.nav, &cfg.pathing, &[at, wps.iter().copied().find(|w| w.distance(at) > 2.0).unwrap_or(m.exit)], j, gen_k.rest_gap_m)[0];
                let hunt = lane.last().copied().unwrap_or(at);
                let Some((bi, _)) = horde_band(&cfg, &cat, &map, &mut inf, &mut b, from, &f.kinds, q, tier, lane) else { continue };
                b.bands[bi].role = f.role;
                b.bands[bi].steady = cat.r("horde.hunter_steady") as f32;
                play.hunters.push(bi);
                band.get_or_insert(bi);
                // a wave of the clock, and its task from the commander as it comes in (design/ia-generale.md §2.6):
                // the hunt toward the report or up the road, a structure to reinforce, the way out to bar
                let rules = crate::systems::combat::Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank };
                b.wave_enters(&rules, &mut inf, bi, hunt);
            }
            // fewer of them for each depot of the Horde's blown up on the stage (design/ia-generale.md §4)
            let vehs = crate::horde::wave_vehicles(play.wave_n, tier, flavour);
            let kept = crate::systems::command::wave_vehicles_kept(&cfg.ai.command, vehs.len(), b.fuel_lost);
            for kind in vehs.into_iter().take(kept) {
                fleet.ask(crate::horde::Spawn { kind: kind.into(), at, spread: 12.0, tier, band, wps: wps.clone(), alert: None, hp_k: 1.0, title: None });
            }
            let line = if play.wave_n == 1 { "L'Orda è entrata nella mappa: i cacciatori risalgono la strada.".to_owned() } else { format!("Altri cacciatori dell'Orda sono entrati nella mappa (ondata {}).", play.wave_n) };
            b.say("Radio", &line);
            // a hunt on our track: its leader comes in with the first wave (design/ia-generale.md §3.1, step G6b); the
            // radio names him only if the hunt is known already, else once he is seen ([`super::ops::hunt_step`])
            if let Some(bi) = band
                && let Some(name) = hunt_leader(&mut fleet, &cat, &run.save.camp, play.wave_n, at, tier, bi, wps.clone())
            {
                if super::ops::hunt(&run.save.camp).is_some_and(|o| o.known) {
                    b.say("Radio", &format!("Con loro c'è {name}, il capo della caccia al carro. Morto lui, la caccia finisce."));
                }
                play.hunt_boss = Some(name);
            }
            println!("rustline campagna: ondata {} di {n} cacciatori, qualità {q}, entra dal bordo a {at:.0} ({:.0} m dal carro), {} punti di passaggio, senza contatto", play.wave_n, at.distance(t.pos), wps.len());
        }
    }
    // the Horde has found us only once a report on the tank has reached its board (§8.4, P10; it used to be said as
    // soon as a hunter band saw us)
    if !play.found && !b.hull_board.is_empty() {
        play.found = true;
        b.say("Radio", "L'Orda ci ha trovati! Muoviti verso l'uscita.");
    }
    // the camps' bars, each cap_tick
    play.cap_t -= dt;
    if play.cap_t <= 0.0 {
        let step = cat.r("horde.cap_tick").max(0.05) as f32;
        play.cap_t = step;
        let r = cat.r("horde.cap_r") as f32;
        for i in 0..play.camps.len() {
            let c = play.camps[i].clone();
            if c.how.is_some() {
                continue;
            }
            // the men of all its bands: the garrison on its ring and the bands round it
            let theirs: Vec<&crate::systems::infantry::Soldier> = c.bands.iter().filter_map(|&k| b.bands.get(k)).filter_map(|band| inf.squads.get(band.squad)).flat_map(|q| q.soldiers.iter()).collect();
            if theirs.is_empty() {
                continue;
            }
            // its bunker down under camp_destroy_frac of its walls: destroyed (js camps.js campStep)
            let how = if c.bunker.as_ref().is_some_and(|k| k.fallen(&map, cat.r("horde.camp_destroy_frac"))) {
                Some("destroyed")
            } else if theirs.iter().all(|x| !x.alive()) {
                Some("cleared")
            } else {
                let them = theirs.iter().filter(|x| x.alive() && x.morale > 0.0 && x.pos.distance(c.at) < r + 2.0).count();
                let us = inf.squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter()).filter(|x| x.alive() && x.morale > 0.0 && x.pos.distance(c.at) < r).count();
                let (cap, st) = cap_step(&cat, c.cap, us, them, step);
                let now = b.t;
                if st != c.st && now - c.said_t > 10.0 {
                    match st {
                        Cap::Taking => b.say("Radio", &format!("Stiamo prendendo {}: tenete la posizione!", c.name)),
                        Cap::Contested => b.say("Radio", &format!("{}: campo conteso, ci sono ancora difensori.", capital(&c.name))),
                        _ => {}
                    }
                    if matches!(st, Cap::Taking | Cap::Contested) {
                        play.camps[i].said_t = now;
                    }
                }
                play.camps[i].cap = cap;
                play.camps[i].st = st;
                (cap >= 1.0).then_some("captured")
            };
            if let Some(how) = how {
                // the camp falls (`campNeutralize`)
                play.camps[i].how = Some(how);
                play.camps_taken += 1;
                // no longer a place the Horde falls back on (design/ia-generale.md §4.1)
                b.structure_down(c.at, crate::horde::command::CAMP_SAME_M);
                // (the base pays its own price, whatever the way it fell: design/ia-generale.md §4)
                let bonus = if c.base { base_fall_scrap(&cat, base_prisoners(&cat, run.save.sector_seed()).is_none()) } else { camp_bonus(&cat, c.tier, how) };
                scrap.0 += bonus;
                play.xp += cat.r("progression.xp_camp") * if how == "captured" { 1.5 } else { 1.0 };
                let what = match (how, c.base) {
                    ("captured", false) => "catturato!",
                    ("destroyed", false) => "distrutto!",
                    (_, false) => "ripulito!",
                    ("captured", true) => "catturata!",
                    ("destroyed", true) => "distrutta!",
                    (_, true) => "ripulita!",
                };
                b.say("Radio", &format!("{} {what} +{bonus} rottami. Spendili all'officina, all'uscita dal settore.", capital(&c.name)));
                if c.base {
                    // the Horde's reinforcements come later, and its front loses a move as we leave
                    play.base_fell = true;
                    let late = base_delay(&mut run.horde_t, &mut play.wave_t, cfg.ai.command.base_wave_delay_s);
                    b.say("Radio", &format!("Senza la base i cacciatori dell'Orda tardano di {late:.0} s, e il suo fronte perde una mossa."));
                }
                let mut fled = false;
                for &k in &c.bands {
                    let squad = b.bands[k].squad;
                    if inf.squads[squad].soldiers.iter().any(|x| x.alive()) {
                        for x in inf.squads[squad].soldiers.iter_mut().filter(|x| x.alive()) {
                            x.morale = 0.0;
                        }
                        b.bands[k].state = BandState::Retreating;
                        fled = true;
                    }
                }
                if fled {
                    b.say("Radio", "I predoni rimasti scappano!");
                }
                println!("rustline campagna: {} {what} +{bonus} rottami", c.name);
            }
        }
    }
    // the mission
    let pay = cat.r("campaign.mission_scrap").round() as i32;
    let mut o = play.obj.clone();
    // the Horde's prison (design/ia-generale.md §4, step G5d): its camp fallen opens the cage; freed, the prisoners
    // join as a squad; taken away or dead, a rescue has failed
    if play.prison_camp.and_then(|i| play.camps.get(i)).is_some_and(|c| c.how.is_some()) {
        b.prison_open(&mut inf);
    }
    if !play.prison_paid
        && let Some(pr) = b.prison.clone()
        && let Some(end) = pr.end
    {
        play.prison_paid = true;
        let freed = end == crate::systems::combat::PrisonEnd::Freed;
        if freed {
            let men = inf.squads.get(pr.squad).map_or(0, |q| q.soldiers.iter().filter(|x| x.alive()).count());
            if inf.ours().len() > super::barracks::max_squads(&cat, false) {
                // no room for another squad: they go their way and leave what they can
                let v = 10 * men as i32;
                if let Some(q) = inf.squads.get_mut(pr.squad) {
                    q.ward = true;
                    for x in q.soldiers.iter_mut().filter(|x| x.alive()) {
                        (x.hp, x.dead_s, x.dest) = (0.0, f32::MAX, None);
                    }
                }
                scrap.0 += v;
                b.say("Radio", &format!("Non abbiamo posto per altre squadre: i prigionieri liberati ci lasciano {v} rottami."));
            } else {
                // from a base only the specialist joins with a level (the director, 2026-12-21)
                let ranks = freed_ranks(&play.prison_kinds, pr.base, cat.r("campaign.prison_base_rank").round().max(0.0) as u32);
                if let Some(q) = inf.squads.get_mut(pr.squad) {
                    for (x, &rank) in q.soldiers.iter_mut().zip(&ranks) {
                        let cap = morale_cap(&cat, "raider", rank);
                        (x.morale, x.morale_max) = (cap, cap);
                    }
                }
                link.joined.push((pr.squad, "Ex prigionieri".into(), play.prison_kinds.clone()));
                if ranks.iter().any(|&r| r > 0) {
                    link.man_ranks.push((pr.squad, ranks));
                }
                b.say("Ex prigionieri", "Grazie, comandante! Siamo con te.");
            }
            link.deeds.push("liberati".into());
        }
        if o.kind == "rescue" && !o.done {
            o.done = true;
            if freed {
                b.say("Radio", "Missione compiuta! Invio per lasciare il settore subito, o prosegui verso l'uscita.");
            } else {
                o.kind = "exit".into();
                b.say("Radio", "Missione fallita: i prigionieri non ci sono più. Prosegui verso l'uscita.");
            }
        }
    }
    if !o.done && !o.missing {
        match o.kind.as_str() {
            "camp" | "rescue" => {
                if let Some(c) = o.camp.and_then(|i| play.camps.get(i))
                    && c.how.is_some()
                {
                    o.done = true;
                    if o.kind == "camp" {
                        scrap.0 += pay;
                        b.say("Radio", &format!("Campo distrutto: +{pay} rottami."));
                    } else if b.prison.is_none() {
                        // a stage with no cage: two prisoners join as a squad of recruits (`joinSquad`)
                        let at = c.at;
                        if let Ok(s) = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, at, "rifle", 2, cfg.infantry.hp, Side::Player) {
                            let cap = morale_cap(&cat, "raider", 0);
                            for x in &mut inf.squads[s].soldiers {
                                (x.morale, x.morale_max) = (cap, cap);
                            }
                            link.joined.push((s, "Ex prigionieri".into(), vec!["recruit".into(), "recruit".into()]));
                        }
                        b.say("Ex prigionieri", "Grazie, comandante! Siamo con te.");
                        link.deeds.push("liberati".into());
                    }
                    b.say("Radio", "Missione compiuta! Invio per lasciare il settore subito, o prosegui verso l'uscita.");
                }
            }
            "cache" => {
                if let Some(p) = o.target
                    && p.distance(t.pos) < 4.5
                {
                    o.done = true;
                    let v = pay + cat.r("campaign.cache_bonus").round() as i32;
                    scrap.0 += v;
                    b.tank_hp = (b.tank_hp + b.tank_max * 0.3).min(b.tank_max);
                    b.say("Radio", &format!("Deposito aperto: {v} rottami e materiale per le riparazioni."));
                    b.say("Radio", "Missione compiuta! Invio per lasciare il settore subito, o prosegui verso l'uscita.");
                }
            }
            "hold" => {
                if let Some(p) = o.target {
                    let in_zone = p.distance(t.pos) < cat.r("campaign.hold_radius") as f32;
                    if in_zone && !o.started {
                        o.started = true;
                        b.say("Genieri", &format!("Siamo al lavoro! Tienili lontani per {}.", super::screen::fmt_t(f64::from(o.need))));
                    }
                    if o.started {
                        if in_zone {
                            o.prog += dt;
                        } else if b.t - o.out_say > 12.0 {
                            o.out_say = b.t;
                            b.say("Genieri", "Comandante, senza di te qui non lavoriamo! Torna al punto.");
                        }
                        o.wave_t -= dt;
                        if o.wave_t <= 0.0 {
                            o.wave_t = cat.r("campaign.hold_wave") as f32;
                            o.waves += 1;
                            let n = (cat.r("campaign.wave_size") + f64::from(o.waves)).round() as usize;
                            let tier = sector_tier(node.col);
                            // F1, F2: from the map's edge on the road, sent at the point (an order: a place, not the
                            // tank), calm till they see
                            let (at, _) = wave_start(map.side_m(), &road, m.exit, &[], b.t, &cfg.ai.perception, &ours_at(&inf, t.pos));
                            let q = foe_quality(&cat, tier, &run.doc, node.col, d.next());
                            let kinds = squad_kinds(q, &run.doc, n, &mut || d.next() as f32);
                            horde_band(&cfg, &cat, &map, &mut inf, &mut b, at, &kinds, q, tier, vec![at, p]);
                            b.say("Radio", &format!("Nemici in arrivo sul punto (attacco {})!", o.waves));
                        }
                        if o.prog >= o.need {
                            o.done = true;
                            m.exit_r = o.exit_r;
                            scrap.0 += pay;
                            b.say("Radio", &format!("Il varco è aperto! +{pay} rottami. Invio per lasciare il settore, o prosegui verso l'uscita."));
                        }
                    }
                    if !o.done && t.pos.distance(m.exit) < o.exit_r && b.t - o.exit_say > 10.0 {
                        o.exit_say = b.t;
                        b.say("Radio", "L'uscita è bloccata: prima tieni il punto segnato per i genieri.");
                    }
                }
            }
            "sabotage" if o.boss.as_deref().is_some_and(|n| fleet.fallen(n)) => {
                o.done = true;
                scrap.0 += pay;
                b.say("Radio", &format!("Il deposito di carburante dell'Orda è saltato: +{pay} rottami. Invio per lasciare il settore."));
            }
            "escort" => {
                if let Some(s) = o.civs {
                    // they follow the tank, a little behind, and wait when it stops (js missions.js escort update)
                    let alive: Vec<usize> = (0..inf.squads[s].soldiers.len()).filter(|&i| inf.squads[s].soldiers[i].alive()).collect();
                    o.civ_t -= dt;
                    let look = o.civ_t <= 0.0;
                    if look {
                        o.civ_t = 1.5;
                    }
                    let Infantry { squads, nav, .. } = &mut *inf;
                    for (k, &i) in alive.iter().enumerate() {
                        let x = &mut squads[s].soldiers[i];
                        let dd = x.pos.distance(t.pos);
                        if dd > 6.0 && (look || x.path.is_empty()) {
                            let a = t.heading + std::f32::consts::PI + (k as f32 - alive.len() as f32 / 2.0) * 0.35;
                            x.go_to(nav, &cfg.pathing, t.pos + Vec2::new(a.sin(), a.cos()) * 4.5);
                        } else if dd < 3.5 && !x.path.is_empty() {
                            x.path.clear();
                            x.dest = None;
                        }
                    }
                    let n = alive.len();
                    o.civs_alive = n;
                    let near = cat.r("campaign.exit_radius") as f32 + 6.0;
                    if n == 0 {
                        (o.done, o.failed) = (true, true);
                        b.say("Radio", "I profughi sono tutti morti. Non c'è più niente da fare qui.");
                    } else if alive.iter().all(|&i| squads[s].soldiers[i].pos.distance(m.exit) < near) {
                        o.done = true;
                        let v = n as i32 * cat.r("campaign.escort_pay").round() as i32;
                        scrap.0 += v;
                        let mut lines = Vec::new();
                        super::factions::add_rep(&cat, &mut run.save.camp, "coloni", n as i32 * 3, false, &mut lines);
                        for (who, what) in lines {
                            b.say(&who, &what);
                        }
                        link.deeds.push("accolti".into());
                        b.say("Profughi", &format!("Siamo salvi! Grazie, comandante. ({n}/{} vivi, +{v} rottami)", o.n0));
                        // three or more saved: one of them takes a rifle (`joinSquad(['recruit'], 'Profugo armato')`)
                        if n >= 3
                            && let Ok(j) = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, t.pos - Vec2::splat(4.0), "rifle", 1, cfg.infantry.hp, Side::Player)
                        {
                            inf.squads[j].name = "Profugo armato".into();
                            link.joined.push((j, "Profugo armato".into(), vec!["recruit".into()]));
                        }
                    }
                }
            }
            "hunt" if o.boss.as_deref().is_some_and(|n| fleet.fallen(n)) => {
                o.done = true;
                scrap.0 += pay;
                b.say("Radio", &format!("Il Rasoio è morto! +{pay} rottami. Invio per lasciare il settore, o prosegui verso l'uscita."));
            }
            _ => {}
        }
    }
    let exit_only = run.cat.mission(&o.kind).is_some_and(|x| x.exit_only);
    if o.done && !exit_only && !o.missing && keys.just_pressed(KeyCode::Enter) && !m.at_exit(t.pos) {
        // a mission done: Enter leaves the sector from anywhere (`leaveOK`), through the field workshop (`leaveSector`)
        match ask {
            Some(mut a) if a.gate => {
                a.asked = true;
                a.exit = false;
            }
            _ => m.outcome = Outcome::Won,
        }
    }
    play.obj = o;
    play.dice = Some(d);
    if scrap.0 > scrap0 {
        sfx.0.push(crate::presentation::sound::SfxKind::Coin);
    }
}

/// A camp's men's posts round its middle `centre` (js biomes.js `buildCamp`, `c.spots`): every fifth of 64 points on
/// a ring of 5.2 m, but for the four ways in (the first three of each sixteen).
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::campaign::sector::camp_spots;
/// let s = camp_spots(Vec2::new(50.0, 50.0));
/// assert_eq!(s.len(), 11);
/// assert!(s.iter().all(|p| (p.distance(Vec2::new(50.0, 50.0)) - 5.2).abs() < 1e-3));
/// ```
pub fn camp_spots(centre: Vec2) -> Vec<Vec2> {
    (0..64)
        .filter(|a| a % 16 >= 3 && a % 5 == 0)
        .map(|a| {
            let ang = a as f32 / 64.0 * std::f32::consts::TAU;
            centre + Vec2::new(ang.cos(), ang.sin()) * 5.2
        })
        .collect()
}

/// The grade of camp `i` of `n` in a sector of grade `sector` (js world.js:254: `min(3, S.tier + floor(i x 2 / max(2,
/// n)))`): the camps are taken nearest the start first, and the later ones are stronger, so the second camp of the
/// first sector already has its bikes or its buggy.
///
/// ```
/// use rustline::campaign::sector::camp_tier;
/// assert_eq!((camp_tier(1, 0, 2), camp_tier(1, 1, 2)), (1, 2));
/// assert_eq!((camp_tier(1, 0, 3), camp_tier(1, 1, 3), camp_tier(1, 2, 3)), (1, 1, 2));
/// assert_eq!(camp_tier(3, 1, 2), 3);
/// ```
pub fn camp_tier(sector: u8, i: usize, n: usize) -> u8 {
    (sector as usize + i * 2 / n.max(2)).min(3) as u8
}

/// The vehicles wave `k` of `waves` brings from the gate (`finalUpdate`): a technical from the third, 6 m aside; the
/// Chief's tank with the last, 5 m in front (`spotNear` within 9).
pub fn final_vehicles(k: u32, waves: u32) -> Vec<(&'static str, Vec2, f32)> {
    let mut v = Vec::new();
    if k >= 3 {
        v.push(("technical", Vec2::new(6.0, 0.0), 6.0));
    }
    if k == waves {
        v.push(("boss", Vec2::new(0.0, 5.0), 18.0));
    }
    v
}

/// The last stand each frame (`finalUpdate`): a wave from the Horde's gate every `final_gap` seconds after
/// `final_prep`, `final_men` of tier 1 + the wave's number, with a technical from the third wave; the last brings the
/// Chief's tank (`boss`, tier 3) in front of the gate. A wave beaten (its men and its vehicles) with more than 12 s
/// left brings the next in 12 s. The last beaten, the Chief's tank with it, the stand is won.
#[allow(clippy::too_many_arguments)]
fn final_update(cfg: &GameConfig, cat: &super::catalog::Catalog, run: &mut CampaignRun, last: &mut LastStand, map: &VoxelMap, inf: &mut Infantry, b: &mut Battle, m: &mut Mission, d: &mut Dice, fleet: &mut crate::horde::Fleet) {
    let waves = cat.r("campaign.final_waves").round() as u32;
    let n = last.bands.len() as u32;
    let men_left: usize = last.bands.iter().filter_map(|&bi| b.bands.get(bi)).map(|band| inf.squads[band.squad].soldiers.iter().filter(|x| x.alive()).count()).sum();
    let left = men_left + fleet.left_in(&last.bands);
    if n > 0 && n < waves && left == 0 && run.horde_t > 12.0 {
        run.horde_t = 12.0;
        b.say("Comando", "Ondata respinta! La prossima tra pochi secondi.");
    }
    if n < waves && run.horde_t <= 0.0 {
        let k = n + 1;
        run.horde_t = cat.r("campaign.final_gap");
        let lastw = k == waves;
        let men = final_men(cat, k);
        let tier = (1 + k).min(3) as u8;
        let q = foe_quality(cat, tier, &run.doc, run.save.camp.nodes[run.save.node].col, d.next());
        let kinds = squad_kinds(q, &run.doc, men, &mut || d.next() as f32);
        if let Some((bi, _)) = horde_band(cfg, cat, map, inf, b, last.gate, &kinds, q, tier, vec![last.gate, last.base]) {
            last.bands.push(bi);
            let ask = |kind: &str, at: Vec2, spread: f32| crate::horde::Spawn { kind: kind.into(), at, spread, tier: 3, band: Some(bi), wps: vec![last.gate, last.base], alert: None, hp_k: 1.0, title: None };
            for (kind, off, spread) in final_vehicles(k, waves) {
                fleet.ask(ask(kind, last.gate + off, spread));
            }
            if lastw {
                b.say("Radio", "Il Carro del Capo guida l'ultimo assalto!");
            }
        } else {
            last.bands.push(usize::MAX);
        }
        b.say("Comando", &format!("Ondata {k} di {waves} in arrivo dal cancello dell'Orda!"));
        println!("rustline campagna: ultima difesa, ondata {k} di {waves}: {men} uomini, qualita' {q}");
    }
    if n >= waves && left == 0 && !last.won {
        last.won = true;
        b.say("Comando", "L'Orda si ritira! Abbiamo tenuto la linea, comandante.");
        m.outcome = Outcome::Won;
    }
}

/// The last stand's line (`drawMapHUD`): the wave and the next, or the Horde's arrival.
pub fn final_line(play: &SectorPlay, cat: &super::catalog::Catalog, horde_t: f64) -> Option<String> {
    let last = play.last.as_ref()?;
    let waves = cat.r("campaign.final_waves").round() as usize;
    let n = last.bands.len();
    Some(if last.won {
        "ULTIMA DIFESA - L'ORDA E' RESPINTA!".to_owned()
    } else if n == 0 {
        format!("ULTIMA DIFESA - l'Orda arriva tra {}", super::screen::fmt_t(horde_t))
    } else if n < waves {
        format!("ULTIMA DIFESA - ondata {n}/{waves} - prossima tra {}", super::screen::fmt_t(horde_t))
    } else {
        format!("ULTIMA DIFESA - ondata {n}/{waves}")
    })
}

/// The first letter in capitals.
pub(crate) fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The line of the mission's progress under the sector's SITREP (the mission's `line`).
pub fn objective_line(play: &SectorPlay, cat: &super::catalog::Catalog, tank: Vec2) -> Option<String> {
    let o = &play.obj;
    if o.missing {
        return Some(format!("{}: non disponibile, raggiungi l'uscita.", cat.t(&format!("mission.{}.name", o.kind))));
    }
    if o.done {
        return (o.kind != "exit").then(|| "Missione compiuta: Invio per lasciare il settore.".to_owned());
    }
    let m = |p: Vec2| tank.distance(p).round();
    match o.kind.as_str() {
        "camp" | "rescue" => o.camp.and_then(|i| play.camps.get(i)).map(|c| format!("{} - {} m - presa {}%", capital(&c.name), m(c.at), (c.cap * 100.0).round())),
        "cache" => o.target.map(|p| format!("Deposito - {} m", m(p))),
        "sabotage" => o.target.map(|p| format!("Deposito di carburante - {} m", m(p))),
        "hold" => o.target.map(|p| {
            if o.started {
                format!("Resisti - {}{}", super::screen::fmt_t(f64::from(o.need - o.prog)), if m(p) < cat.r("campaign.hold_radius") as f32 { "" } else { " - torna al punto!" })
            } else {
                format!("Raggiungi il punto da tenere - {} m", m(p))
            }
        }),
        "hunt" => Some("Il Rasoio e la sua scorta: abbattilo".to_owned()),
        "escort" => o.civs.map(|_| format!("Profughi {}/{} - uscita {} m", o.civs_alive, o.n0, m(o.exit))),
        "defend" => Some("Difendi il campo dell'esercito".to_owned()),
        _ => None,
    }
}

/// The rings on the ground: a camp's capture ring only while one of our men on foot is within `cap_r` + 12 m of it or
/// it is being taken (js/systems/camps.js `drawCampCapture`: gold taking, red contested), the spot to hold, the cache.
/// On the minimap (js/hud.js `drawMinimap`, js/campaign.js `minimapMarks`): each camp once found or known, red, grey
/// when fallen; the mission's target, a ring.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    play: Res<SectorPlay>,
    run: Res<CampaignRun>,
    map: Option<Res<VoxelMap>>,
    inf: Option<Res<Infantry>>,
    fog: Option<Res<crate::systems::fog::Fog>>,
    enc: Option<Res<super::encounters::Encounters>>,
    marks: Option<ResMut<crate::presentation::minimap::MiniMarks>>,
    mut gizmos: Gizmos,
) {
    use crate::presentation::minimap::MiniMark;
    let Some(map) = map else { return };
    if !play.ready || run.screen != ScreenMode::Shut {
        return;
    }
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let ring = |g: &mut Gizmos, c: Vec2, r: f32, col: Color| {
        g.circle(Isometry3d::new(Vec3::new(c.x, ground_y(&map, c) + 0.15, c.y), flat), r, col);
    };
    let r = run.cat.r("horde.cap_r") as f32;
    let near = |c: Vec2| {
        inf.as_ref().is_some_and(|inf| {
            inf.squads.iter().filter(|q| q.side == Side::Player).flat_map(|q| q.soldiers.iter()).any(|m| m.alive() && m.aboard == crate::systems::infantry::Aboard::Foot && m.pos.distance(c) < r + 12.0)
        })
    };
    for c in play.camps.iter().filter(|c| c.how.is_none() && (c.cap > 0.0 || near(c.at))) {
        let col = match c.st {
            Cap::Taking => Color::srgb(1.0, 0.83, 0.42),
            Cap::Contested => Color::srgb(1.0, 0.45, 0.35),
            _ => Color::srgba(0.91, 0.86, 0.77, 0.55),
        };
        ring(&mut gizmos, c.at, r, col);
        if c.cap > 0.0 {
            ring(&mut gizmos, c.at, r * c.cap, Color::srgb(1.0, 0.83, 0.42));
        }
    }
    let o = &play.obj;
    if !o.done
        && let Some(p) = o.target
    {
        let (rr, col) = if o.kind == "hold" { (run.cat.r("campaign.hold_radius") as f32, if o.started { Color::srgb(1.0, 0.83, 0.42) } else { Color::srgb(1.0, 0.54, 0.42) }) } else { (4.5, Color::srgb(1.0, 0.83, 0.42)) };
        ring(&mut gizmos, p, rr, col);
    }
    let Some(mut marks) = marks else { return };
    let known = enc.as_ref().is_some_and(|e| e.camps_known);
    for c in play.camps.iter().filter(|c| known || fog.as_ref().is_none_or(|f| f.explored(c.at))) {
        marks.next.push(MiniMark::Flag { at: c.at, col: if c.how.is_some() { Color::srgb(0.54, 0.51, 0.47) } else { Color::srgb(0.82, 0.25, 0.18) } });
    }
    if !o.done
        && let Some(p) = o.target
    {
        marks.next.push(MiniMark::Ring { at: p, r: 7.0, col: Color::srgb(1.0, 0.54, 0.42) });
    }
}

/// The automatic run (`--campaign` with `RUSTLINE_AUTO_FLEET=1`): the Horde's seven vehicles set down in a row 30 m
/// ahead of the tank and sent 40 m further on (a gang on its own, the tank not seen); after 10 s how far each drove on
/// the console and a screenshot, `porting-orda-a-mezzi.png`.
#[allow(clippy::too_many_arguments)]
pub fn auto_fleet(mut commands: Commands, real: Res<Time<Real>>, run: Res<CampaignRun>, play: Res<SectorPlay>, mut fleet: ResMut<crate::horde::Fleet>, tanks: Query<&Tank>, mut cams: Query<&mut crate::presentation::camera::RtsCamera>, mut st: Local<(u8, f32, Vec<Vec2>)>) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var("RUSTLINE_AUTO_FLEET").map_or(true, |v| v != "1") || !play.ready || run.screen != ScreenMode::Shut {
        return;
    }
    let Ok(t) = tanks.single() else { return };
    let now = real.elapsed_secs();
    let fwd = Vec2::new(t.heading.sin(), t.heading.cos());
    let side = Vec2::new(fwd.y, -fwd.x);
    match st.0 {
        0 if now > 3.0 => {
            for (i, kind) in crate::horde::KINDS.iter().take(7).enumerate() {
                let at = t.pos + fwd * 30.0 + side * ((i as f32 - 3.0) * 7.0);
                fleet.ask(crate::horde::Spawn { kind: (*kind).into(), at, spread: 2.0, tier: 2, band: None, wps: vec![at, at + fwd * 40.0], alert: None, hp_k: 1.0, title: None });
            }
            println!("rustline orda: prova, i sette mezzi a 30 m davanti al carro");
            (st.0, st.1) = (1, now);
        }
        1 if now - st.1 > 1.0 => {
            st.2 = fleet.vehs.iter().map(|v| v.d.pos).collect();
            (st.0, st.1) = (2, now);
        }
        2 if now - st.1 > 9.0 => {
            for (v, p0) in fleet.vehs.iter().zip(st.2.iter()) {
                let def = &fleet.defs[v.kind];
                println!(
                    "rustline orda: prova, {} ha guidato {:.1} m (velocita' {:.1}, massima {:.1}), a {:.0} m dal carro, allerta {}, via {}/{} punti, indietro {:.1}, fermo {:.1}",
                    def.id,
                    v.d.pos.distance(*p0),
                    v.d.vs,
                    def.speed,
                    v.d.pos.distance(t.pos),
                    v.alert.is_some(),
                    v.d.pi,
                    v.d.path.len(),
                    v.d.back_t,
                    v.d.stuck_t
                );
            }
            for mut c in &mut cams {
                c.dist = 120.0;
            }
            (st.0, st.1) = (3, now);
        }
        3 if now - st.1 > 1.0 => {
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("porting-orda-a-mezzi.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline campagna: screenshot {}", path.display());
            st.0 = 9;
        }
        _ => {}
    }
}

/// The automatic run of P15 (b) (`--campaign` twice, `RUSTLINE_AUTO_FLEET=b`, best with `RUSTLINE_AUTO_COL` on a column
/// of tier 2 or 3): the sector's own vehicles, those of its camps and of the hunter waves, listed on the console; the
/// tank set down 34-42 m from the nearest camp's vehicle with a clear line to it, facing it, and a photo (`porting-orda-b-campo.png`); then the
/// gun fires at the nearest vehicle every 2.2 s, HE and AP in turn, real rounds through the gun's flight, a dozen at
/// most; each hit on the console (`rustline orda: ... colpito`), and a photo of the wrecks
/// (`porting-orda-b-relitti.png`). With `RUSTLINE_AUTO_FLEET=c` (P15 (c)) the tank holds still there instead and the
/// camp fires on it: each second the tank's integrity, our losses, the rounds in the air and what each vehicle aims at
/// on the console, photos at 14 s (`porting-orda-c-fuoco.png`) and 30 s (`porting-orda-c-dopo.png`).
#[allow(clippy::too_many_arguments)]
pub fn auto_fleet_b(
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    fleet: Res<crate::horde::Fleet>,
    (volley, battle): (Res<crate::horde::fire::Volley>, Option<Res<Battle>>),
    map: Res<VoxelMap>,
    inf: Option<Res<crate::systems::infantry::Infantry>>,
    mut tanks: Query<&mut Tank>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    mut st: Local<(u8, f32, u32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    let mode = std::env::var("RUSTLINE_AUTO_FLEET").unwrap_or_default();
    if !(mode == "b" || mode == "c" || mode == "d") || !play.ready || run.screen != ScreenMode::Shut {
        return;
    }
    let fire_back = mode == "b";
    let Ok(mut t) = tanks.single_mut() else { return };
    let now = real.elapsed_secs();
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(name);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
        println!("rustline campagna: screenshot {}", path.display());
    };
    let camp_bands: Vec<usize> = play.camps.iter().flat_map(|c| c.bands.iter().copied()).collect();
    match st.0 {
        0 if now > 4.0 => {
            for v in &fleet.vehs {
                let whose = match v.band {
                    Some(b) if camp_bands.contains(&b) => "campo",
                    Some(_) => "ondata o pattuglia",
                    None => "banda di moto",
                };
                println!("rustline orda: prova b, {} ({whose}, tier {}, {:.0} pv) a {:.0} m dal carro", fleet.defs[v.kind].id, v.tier, v.hit.hp, v.d.pos.distance(t.pos));
            }
            // the camps' vehicles, nearest first; for each a spot 26-46 m off on open ground near its height, on
            // the ground's mesh (no roof), with a clear line from the gun to it
            let Some(inf) = inf else { return };
            let mut cands: Vec<&crate::horde::Veh> = fleet.vehs.iter().filter(|v| v.hit.alive() && v.band.is_some_and(|b| camp_bands.contains(&b))).collect();
            if cands.is_empty() {
                cands = fleet.vehs.iter().filter(|v| v.hit.alive()).collect();
            }
            cands.sort_by(|a, b| a.d.pos.distance(t.pos).total_cmp(&b.d.pos.distance(t.pos)));
            let ground = |p: Vec2| map.ground_at(p.x, p.y).map(|g| g.ground_m);
            let hard = |p: Vec2| inf.nav.cell_at(p).is_none_or(|c| inf.nav.made[c.x as usize + inf.nav.n[0] * c.y as usize] == crate::systems::pathing::TOP_HARD);
            let found = cands.iter().find_map(|v| {
                let aim = Vec3::new(v.d.pos.x, v.y + 1.0, v.d.pos.y);
                (0..96)
                    .map(|i| (i as f32 * std::f32::consts::FRAC_PI_8, 26.0 + (i % 6) as f32 * 4.0))
                    .map(|(a, r)| v.d.pos + Vec2::new(a.sin(), a.cos()) * r)
                    .filter(|p| !hard(*p) && ground(*p).is_some_and(|y| (y - v.y).abs() < 4.0 && crate::systems::combat::sees(&inf.nav, Vec3::new(p.x, y + 2.4, p.y), aim)))
                    .min_by(|a, b| a.distance(t.pos).total_cmp(&b.distance(t.pos)))
                    .map(|p| (*v, p))
            });
            let Some((v, spot)) = found else {
                println!("rustline orda: prova b, nessun mezzo con un posto di tiro libero ({} nel settore)", fleet.vehs.len());
                st.0 = 9;
                return;
            };
            let from = (spot - v.d.pos).normalize_or(Vec2::Y);
            t.pos = spot;
            t.heading = (-from.x).atan2(-from.y);
            t.turret_yaw = t.heading;
            t.speed = 0.0;
            println!("rustline orda: prova b, il carro a {:.0} m dal {} del campo", spot.distance(v.d.pos), fleet.defs[v.kind].id);
            for mut c in &mut cams {
                c.dist = if fire_back { 58.0 } else { 80.0 };
            }
            (st.0, st.1) = (1, now);
        }
        1 | 3 => {
            if st.0 == 1 && now - st.1 > 7.0 && fire_back {
                shot(&mut commands, "porting-orda-b-campo.png");
                (st.0, st.1) = (2, now);
            }
            if st.0 == 1 && !fire_back {
                (st.0, st.1) = (4, now);
            }
            if st.0 == 3 && now - st.1 > 3.0 {
                for v in &fleet.vehs {
                    println!("rustline orda: prova b, {}: {:.0}/{:.0} pv, {}, componenti {:?}", fleet.defs[v.kind].id, v.hit.hp, v.hit.max_hp, if v.hit.dead_t.is_some() { "relitto" } else { "vivo" }, v.hit.comps);
                }
                shot(&mut commands, "porting-orda-b-relitti.png");
                st.0 = 9;
            }
        }
        // P15 (c): the tank holds still; every second the camp's fire on the console; a photo at 14 s and at 30 s
        4 if now - st.1 > 1.0 => {
            let Some(battle) = battle else { return };
            st.1 = now;
            st.2 += 1;
            let foes: Vec<String> = fleet.vehs.iter().filter(|v| v.hit.alive() && v.foe.is_some()).map(|v| format!("{} -> {:?}", fleet.defs[v.kind].id, v.foe.unwrap())).collect();
            println!("rustline orda: prova c, {} s: carro {:.0}/{:.0}, perdite {}, colpi in aria {}, cerchi {}, mirano: {}", st.2, battle.tank_hp, battle.tank_max, battle.losses, volley.rounds.len(), volley.rings.len(), foes.join(", "));
            // P15 (d): what each one does, and the photos of the circling, the unloading, the crest
            if mode == "d" {
                for v in fleet.vehs.iter().filter(|v| v.hit.alive()) {
                    println!(
                        "rustline orda: prova d, {} a {:.0} m dal carro, verso {:?}, {}{}{}",
                        fleet.defs[v.kind].id,
                        v.d.pos.distance(t.pos),
                        v.dest.map(|d| (d.distance(t.pos) as i32, d.x as i32, d.y as i32)),
                        if v.d.moving { "in moto" } else { "fermo" },
                        if v.unloaded { ", scaricato" } else { "" },
                        if v.hit.crest.0 != 0 && v.hit.crest.covers(t.pos - v.d.pos) { ", scafo coperto verso il carro" } else if v.hd_go { ", va a una cresta" } else { "" }
                    );
                }
                for r in battle.radio.iter().filter(|r| battle.t - r.t < 1.0) {
                    println!("rustline orda: prova d, radio {}: {}", r.who, r.text);
                }
                for (k, name) in [(10, "porting-orda-d-giro.png"), (22, "porting-orda-d-scarico.png"), (40, "porting-orda-d-dopo.png")] {
                    if st.2 == k {
                        shot(&mut commands, name);
                    }
                }
                if st.2 == 40 {
                    st.0 = 9;
                }
                return;
            }
            if st.2 == 14 {
                shot(&mut commands, "porting-orda-c-fuoco.png");
            }
            if st.2 == 30 {
                shot(&mut commands, "porting-orda-c-dopo.png");
                st.0 = 9;
            }
        }
        2 if now - st.1 > 2.2 => {
            st.1 = now;
            let target = fleet.vehs.iter().filter(|v| v.hit.alive() && v.d.pos.distance(t.pos) < 90.0).min_by(|a, b| a.d.pos.distance(t.pos).total_cmp(&b.d.pos.distance(t.pos)));
            let Some(v) = target.filter(|_| st.2 < 12) else {
                println!("rustline orda: prova b, {} colpi sparati, nessun bersaglio rimasto", st.2);
                st.0 = 3;
                return;
            };
            let off = v.d.pos - t.pos;
            t.turret_yaw = off.x.atan2(off.y);
            let from = crate::systems::gunnery::muzzle(&cfg.gun, &t);
            let to = Vec3::new(v.d.pos.x, v.y + 1.0, v.d.pos.y);
            let d = (to - from).xz();
            let tt = d.length().max(0.5) / cfg.gun.shell_speed;
            let vy = (to.y - from.y + 0.5 * cfg.gun.shell_gravity * tt * tt) / tt;
            let ap = cfg.shell.iter().position(|s| s.pierce).unwrap_or(0);
            let kind = if st.2.is_multiple_of(2) { 0 } else { ap };
            println!("rustline orda: prova b, colpo {} ({}) al {} a {:.0} m", st.2 + 1, cfg.shell[kind].id, fleet.defs[v.kind].id, d.length());
            commands.spawn(crate::systems::gunnery::Shell {
                dmg_k: 1.0,
                pos: from,
                vel: Vec3::new(d.x / tt, vy, d.y / tt),
                origin: from.xz(),
                life: tt + cfg.gun.life_extra_s,
                kind,
            });
            st.2 += 1;
        }
        _ => {}
    }
}

/// The automatic run's last stand (`--campaign` with `RUSTLINE_AUTO_FINAL=1 RUSTLINE_AUTO_FLEET=e`, P15 (e)): the
/// waves come one on the other's heels until the last; once the Chief's tank stands, the tank is set 28 m off facing
/// it, the camera pulled back, and two photos (`porting-orda-e-capo.png` at 6 s, `porting-orda-e-capo-dopo.png` at
/// 16 s); each second the Chief's integrity and what is left of the waves on the console.
#[allow(clippy::too_many_arguments)]
pub fn auto_boss(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut run: ResMut<CampaignRun>,
    play: Res<SectorPlay>,
    fleet: Res<crate::horde::Fleet>,
    mut tanks: Query<&mut Tank>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    battle: Option<ResMut<Battle>>,
    mut st: Local<(u8, f32, u32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var("RUSTLINE_AUTO_FLEET").as_deref() != Ok("e") || !play.ready || run.screen != ScreenMode::Shut {
        return;
    }
    // a look at the Chief, not a fight to win: the six waves at once would end it before he comes; the tank holds
    if let Some(mut b) = battle {
        b.tank_hp = b.tank_hp.max(b.tank_max * 0.5);
    }
    let Some(last) = play.last.as_ref() else { return };
    let waves = run.cat.r("campaign.final_waves").round() as usize;
    if last.bands.len() < waves && run.horde_t > 1.0 {
        run.horde_t = 1.0; // the next wave now
    }
    let now = real.elapsed_secs();
    let Ok(mut t) = tanks.single_mut() else { return };
    let Some(boss) = fleet.vehs.iter().find(|v| fleet.defs[v.kind].id == "boss") else { return };
    if st.0 == 0 {
        let off = (t.pos - boss.d.pos).normalize_or(Vec2::Y);
        t.pos = boss.d.pos + off * 28.0;
        t.heading = (-off.x).atan2(-off.y);
        t.turret_yaw = t.heading;
        t.speed = 0.0;
        for mut c in &mut cams {
            c.dist = 70.0;
        }
        println!("rustline orda: prova e, il Carro del Capo ({:.0} pv) a {:.0} {:.0}, il carro a 28 m", boss.hit.hp, boss.d.pos.x, boss.d.pos.y);
        (st.0, st.1) = (1, now);
        return;
    }
    if st.0 == 1 && now - st.1 > 1.0 {
        st.1 = now;
        st.2 += 1;
        let others: Vec<String> = fleet.vehs.iter().filter(|v| v.hit.alive() && v.band.is_some_and(|b| last.bands.contains(&b))).map(|v| fleet.defs[v.kind].id.clone()).collect();
        println!("rustline orda: prova e, {} s: Capo {:.0}/{:.0} a {:.0} m, {}, verso {:?}, mira {:?}, mezzi delle ondate {:?}; a {:.1} {:.1}, via {}/{}, vel {:.1}", st.2, boss.hit.hp, boss.hit.max_hp, boss.d.pos.distance(t.pos), if boss.d.moving { "in moto" } else { "fermo" }, boss.dest.map(|d| (d.x as i32, d.y as i32)), boss.foe, others, boss.d.pos.x, boss.d.pos.y, boss.d.pi, boss.d.path.len(), boss.d.vs);
        for (k, name) in [(6, "porting-orda-e-capo.png"), (16, "porting-orda-e-capo-dopo.png")] {
            if st.2 == k {
                let _ = std::fs::create_dir_all(&dir);
                let path = dir.join(name);
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
                println!("rustline campagna: screenshot {}", path.display());
            }
        }
        if st.2 >= 16 {
            st.0 = 9;
        }
    }
}

/// The automatic look at the sabotage (`--campaign` with `RUSTLINE_AUTO_MISSION=sabotage`): once the fuel depot
/// stands, the tank is set 24 m off facing it, a photo (`porting-campagna-sabotaggio.png`) at 3 s; at 4 s the depot
/// is destroyed as by the tank's gun, and a photo of it going up (`porting-campagna-sabotaggio-scoppio.png`) at 5 s.
#[allow(clippy::too_many_arguments)]
pub fn auto_sabotage(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    mut fleet: ResMut<crate::horde::Fleet>,
    mut tanks: Query<&mut Tank>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    mut st: Local<(u8, f32, u32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var("RUSTLINE_AUTO_MISSION").as_deref() != Ok("sabotage") || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let Ok(mut t) = tanks.single_mut() else { return };
    let Some(i) = fleet.vehs.iter().position(|v| v.title.as_deref() == Some(DEPOT)) else { return };
    let now = real.elapsed_secs();
    if st.0 == 0 {
        let p = fleet.vehs[i].d.pos;
        let off = (t.pos - p).normalize_or(Vec2::Y);
        t.pos = p + off * 24.0;
        t.heading = (-off.x).atan2(-off.y);
        t.turret_yaw = t.heading;
        t.speed = 0.0;
        for mut c in &mut cams {
            c.dist = 55.0;
        }
        println!("rustline campagna: prova sabotaggio, il deposito a {:.0} {:.0}, il carro a 24 m", p.x, p.y);
        (st.0, st.1) = (1, now);
        return;
    }
    if now - st.1 > 1.0 {
        st.1 = now;
        st.2 += 1;
        if st.2 == 4 {
            fleet.vehs[i].hit.hp = 0.0;
        }
        for (k, name) in [(3, "porting-campagna-sabotaggio.png"), (5, "porting-campagna-sabotaggio-scoppio.png")] {
            if st.2 == k {
                let path = dir.join(name);
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
                println!("rustline campagna: screenshot {}", path.display());
            }
        }
        println!("rustline campagna: prova sabotaggio, {} s: deposito {:.0} pv, missione {}", st.2, fleet.vehs[i].hit.hp, if play.obj.done { "compiuta" } else { "in corso" });
        if st.2 >= 7 {
            st.0 = 9;
        }
    }
}

/// The automatic look at an ambush (`--campaign` with `RUSTLINE_AUTO_AMBUSH` set, a sector from column 3 with
/// `RUSTLINE_AUTO_COL`): once the first ambush lies on its post, the tank is set 40 m off it on dry ground, beyond the
/// band's sight, a photo at 2 s (`porting-imboscata-attesa.png`: nothing shows); at 3 s the tank 18 m off, and a photo
/// 1.5 s after it springs (`porting-imboscata-scatta.png`: all firing). Its state, what it shows and who fired are
/// printed each half second, for 15 s at most.
#[allow(clippy::too_many_arguments)]
pub fn auto_ambush(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    map: Option<Res<VoxelMap>>,
    (inf, battle): (Option<Res<Infantry>>, Option<Res<Battle>>),
    cfg: Res<crate::config::GameConfig>,
    mut tanks: Query<&mut Tank>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    mut st: Local<(u8, f32, u32, u32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var_os("RUSTLINE_AUTO_AMBUSH").is_none() || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let (Ok(mut t), Some(map), Some(inf), Some(b)) = (tanks.single_mut(), map, inf, battle) else { return };
    let Some(&bi) = play.ambushes.first() else { return };
    let Some(band) = b.bands.get(bi) else { return };
    let q = &inf.squads[band.squad];
    let men: Vec<Vec2> = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
    let post = band.wps.first().copied().unwrap_or_default();
    // the tank `d` metres off the post, on dry ground in the post's sight, the bearing its men face (the chokepoint)
    // first
    let face = q.soldiers.iter().find(|m| m.alive()).map_or(0.0, |m| m.heading);
    let eye = |p: Vec2| Vec3::new(p.x, ground_y(&map, p) + 1.6, p.y);
    let set = |t: &mut Tank, d: f32| {
        let mut ks: Vec<i32> = (0..24).collect();
        ks.sort_by_key(|&k| (k.min(24 - k), k));
        let at = ks
            .iter()
            .map(|&k| post + Vec2::new((face + k as f32 * std::f32::consts::TAU / 24.0).sin(), (face + k as f32 * std::f32::consts::TAU / 24.0).cos()) * d)
            .find(|&p| map.ground_at(p.x, p.y).is_some_and(|g| g.water_m < 0.2) && crate::systems::combat::sees(&inf.nav, eye(post), eye(p)))
            .unwrap_or(post + Vec2::Y * d);
        let off = (at - post).normalize_or(Vec2::Y);
        (t.pos, t.heading, t.speed) = (at, (-off.x).atan2(-off.y), 0.0);
        t.turret_yaw = t.heading;
    };
    let now = real.elapsed_secs();
    if st.0 == 0 {
        set(&mut t, 40.0);
        for mut cam in &mut cams {
            cam.dist = 55.0;
        }
        println!("rustline campagna: prova imboscata, {} uomini sul posto presso {:.0} {:.0}, il carro a 40 m", men.len(), post.x, post.y);
        (st.0, st.1) = (1, now);
        return;
    }
    if now - st.1 < 0.5 {
        return;
    }
    st.1 = now;
    st.2 += 1;
    if st.2 == 6 {
        set(&mut t, 18.0);
    }
    let fired = (0..q.soldiers.len()).filter(|&i| b.fired.contains_key(&(band.squad, i))).count();
    let tank_at = Vec3::new(t.pos.x, t.y + 1.5, t.pos.y);
    let lines = q.soldiers.iter().filter(|m| m.alive() && crate::systems::combat::sees(&inf.nav, Vec3::new(m.pos.x, m.y + 1.6, m.pos.y), tank_at)).count();
    if st.2 % 4 == 0 {
        println!("rustline campagna: prova imboscata, {lines} uomini vedono il carro, pv del carro {}", b.tank_hp);
    }
    println!(
        "rustline campagna: prova imboscata, {:.1} s (battaglia {:.1} s): banda {:?}, {} nascosti, carro a {:.0} m, {fired} hanno sparato",
        st.2 as f32 * 0.5,
        b.t,
        band.state,
        (0..q.soldiers.len())
            .filter(|&i| {
                let m = &q.soldiers[i];
                let veiled = inf.nav.cell_at(m.pos).is_some_and(|c| inf.nav.veil_at(c) > 0.0);
                m.alive() && crate::systems::ai::hidden(&cfg.ai.perception, veiled, m.still_s, b.fired_ago(band.squad, i), cfg.combat.fired_seen_s)
            })
            .count(),
        men.iter().map(|m| m.distance(t.pos)).fold(f32::INFINITY, f32::min)
    );
    // st.3: the half-second it sprang, once the tank came close
    if st.3 == 0 && st.2 > 6 && matches!(band.state, crate::systems::ai::BandState::Engaged | crate::systems::ai::BandState::Searching | crate::systems::ai::BandState::Retreating) {
        st.3 = st.2;
        println!("rustline campagna: prova imboscata, scattata dopo {:.1} s col carro vicino", (st.2 - 6) as f32 * 0.5);
    }
    let photo = |commands: &mut Commands, name: &str| {
        let path = dir.join(name);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
        println!("rustline campagna: screenshot {}", path.display());
    };
    if st.2 == 4 {
        photo(&mut commands, "porting-imboscata-attesa.png");
    }
    if st.3 > 0 && st.2 == st.3 + 3 {
        photo(&mut commands, "porting-imboscata-scatta.png");
    }
    if st.2 >= 30 || (st.3 > 0 && st.2 >= st.3 + 5) {
        st.0 = 9;
    }
}

/// The automatic look at a squad going into a house (`--campaign` with `RUSTLINE_AUTO_GARRISON` set): once the sector
/// is in play, our first squad is picked and the house nearest it that holds it all is read under the pointer as the
/// order gesture reads it (`squad_view::on_building`, `primary`); the order goes through the orders' queue as a click
/// sends it. Each half second the squad's task and its men inside are printed, for 40 s at most; a photo
/// (`porting-presidio.png`) 2 s after all are in, the camera on the house.
#[allow(clippy::too_many_arguments)]
pub fn auto_garrison(
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    (mut inf, bl, mut tasks): (Option<ResMut<Infantry>>, Option<Res<crate::systems::garrison::Buildings>>, ResMut<crate::systems::orders::SquadTasks>),
    (mut battle, mut follow): (Option<ResMut<Battle>>, ResMut<crate::presentation::ordermenu::Following>),
    mut tanks: Query<&mut Tank>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    mut st: Local<(u8, f32, u32, u32, usize, usize)>,
) {
    use crate::presentation::squad_view::{Under, on_building, primary};
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var_os("RUSTLINE_AUTO_GARRISON").is_none() || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let (Some(inf), Some(bl), Ok(mut t)) = (inf.as_deref_mut(), bl, tanks.single_mut()) else { return };
    // the tank kept whole while the squad goes in: the look is at the house, not at the fight round it
    if let Some(b) = battle.as_deref_mut() {
        b.tank_hp = b.tank_max;
    }
    // and the squad: the look is at its men going in, not at them falling on the way
    if st.0 == 1 {
        for m in inf.squads[st.4].soldiers.iter_mut().filter(|m| m.alive()) {
            m.hp = m.max_hp;
        }
    }
    let now = real.elapsed_secs();
    if st.0 == 0 {
        let Some(s) = inf.ours().into_iter().find(|&s| inf.squads[s].soldiers.iter().any(|m| m.alive())) else { return };
        let men = inf.squads[s].soldiers.iter().filter(|m| m.alive()).count();
        let afoot = inf.squads[s].soldiers.iter().filter(|m| m.alive() && m.afoot()).count();
        let at = inf.squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).sum::<Vec2>() / men.max(1) as f32;
        println!("rustline campagna: prova presidio, il carro e la squadra tenuti interi per la prova");
        println!("rustline campagna: prova presidio, {} edifici, squadra {s} di {men} uomini ({afoot} a piedi) presso {:.0} {:.0}", bl.list.len(), at.x, at.y);
        // a quiet house: no raider within 45 m of its door
        let foes: Vec<Vec2> = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos)).collect();
        let quiet = |b: usize| foes.iter().all(|f| f.distance(bl.list[b].out) > 45.0);
        let Some(b) = (0..bl.list.len()).filter(|&b| !bl.list[b].ruined && bl.list[b].cap >= men && bl.list[b].h > 3.5 && quiet(b)).min_by(|&a, &c| bl.list[a].out.distance(at).total_cmp(&bl.list[c].out.distance(at))) else {
            println!("rustline campagna: prova presidio, nessun edificio che tenga la squadra");
            st.0 = 9;
            return;
        };
        inf.pick(Some(s), false);
        let picked = inf.picked();
        // the point the pointer meets on the wall facing +x (or +z), just outside the footprint, as the pointer's ray reads it
        let hb = &bl.list[b];
        let on_wall = Vec2::new((hb.x0 + hb.w) as f32 + 0.01, hb.centre().y);
        let what = on_building(inf, &bl, &cfg.infantry.garrison, Under::Ground, on_wall, &picked);
        let cmd = primary(&cfg.infantry.orders, inf, what, on_wall, None, &picked);
        println!("rustline campagna: prova presidio, edificio {b} a {:.0} m (porta {:.0} {:.0}, {} piani, posti {}): sotto il puntatore {what:?}, ordine {cmd:?}", bl.list[b].out.distance(at), bl.list[b].door.x, bl.list[b].door.y, (bl.list[b].h / 3.0).round(), bl.list[b].cap);
        // the tank beside the house, so the camera that follows it frames the house
        let off = (bl.list[b].out - bl.list[b].centre()).normalize_or(Vec2::Y);
        t.pos = bl.list[b].out + off * 14.0 + Vec2::new(-off.y, off.x) * 6.0;
        t.speed = 0.0;
        for mut cam in &mut cams {
            cam.dist = 48.0;
        }
        match cmd {
            Some(cmd) => {
                // as the click sends it (squad_view.rs): the order, and "Seguimi" off
                tasks.0.push(crate::systems::orders::TaskRequest { squad: s, cmd });
                follow.set(s, false);
            }
            None => println!("rustline campagna: prova presidio, il gesto non dà alcun ordine"),
        }
        (st.0, st.1, st.4, st.5) = (1, now, s, b);
        return;
    }
    if now - st.1 < 0.5 {
        return;
    }
    st.1 = now;
    st.2 += 1;
    let (s, b) = (st.4, st.5);
    let q = &inf.squads[s];
    let inside: Vec<f32> = q.soldiers.iter().filter_map(|m| m.held.filter(|h| h.b == b).map(|h| h.y - bl.list[b].g)).collect();
    let near = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos.distance(bl.list[b].out)).fold(f32::INFINITY, f32::min);
    println!("rustline campagna: prova presidio, {:.1} s: {:?}, dentro {} (altezze {:?}), il più vicino a {near:.1} m dalla porta", st.2 as f32 * 0.5, q.task, inside.len(), inside.iter().map(|y| (y * 10.0).round() / 10.0).collect::<Vec<_>>());
    for (i, m) in q.soldiers.iter().enumerate() {
        println!("rustline campagna: prova presidio,   uomo {i}: vivo {} {:?} dentro {:?} a {:.1} {:.1} y {:.1}, percorso {}", m.alive(), m.aboard, m.held.map(|h| (h.b, h.y)), m.pos.x, m.pos.y, m.y, m.path.len());
    }
    if let Some(b) = battle.as_deref() {
        for r in b.radio.iter().rev().take(3) {
            println!("rustline campagna: prova presidio,   radio {}: {}", r.who, r.text);
        }
    }
    let all = matches!(q.task, crate::systems::orders::Task::Garrisoned { .. });
    if all && st.3 == 0 {
        st.3 = st.2;
        println!("rustline campagna: prova presidio, tutti dentro dopo {:.1} s, {} sopra il piano terra", st.2 as f32 * 0.5, inside.iter().filter(|&&y| y > 1.0).count());
    }
    if st.3 > 0 && st.2 == st.3 + 4 {
        let path = dir.join("porting-presidio.png");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
        println!("rustline campagna: screenshot {}", path.display());
    }
    if st.2 >= 80 || (st.3 > 0 && st.2 >= st.3 + 6) {
        if st.3 == 0 {
            println!("rustline campagna: prova presidio, la squadra non è entrata in 40 s");
        }
        st.0 = 9;
    }
}

/// The automatic look at the squads' numbers (`--campaign` with `RUSTLINE_AUTO_NUMBERS` set): once the sector is in
/// play with three squads of ours or more, the second is wiped out (its men's health to nothing), and a second later the
/// pause (the command mode) shows the cards and the badges over the men: `ordini-numeri.png`. The numbers each display
/// reads (Infantry::number) are printed, before and after.
pub fn auto_numbers(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    (cfg, map): (Res<GameConfig>, Option<Res<VoxelMap>>),
    mut inf: Option<ResMut<Infantry>>,
    mut vt: ResMut<Time<Virtual>>,
    mut st: Local<(u8, f32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var_os("RUSTLINE_AUTO_NUMBERS").is_none() || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let Some(inf) = inf.as_deref_mut() else { return };
    let now = real.elapsed_secs();
    let ours = inf.ours();
    let say = |inf: &Infantry, when: &str| {
        let list: Vec<String> = inf.ours().iter().map(|&s| format!("{} = {} ({} vivi)", inf.squads[s].name, inf.number(s), inf.squads[s].soldiers.iter().filter(|m| m.alive()).count())).collect();
        println!("rustline campagna: prova numeri, {when}: {}", list.join(", "));
    };
    match st.0 {
        0 if now > 3.0 && ours.len() < 3 => {
            // a third squad of two riflemen beside the first, as the barracks would send it
            let at = inf.squads[ours[0]].soldiers.iter().find(|m| m.alive()).map_or(Vec2::ZERO, |m| m.pos) + Vec2::new(4.0, 4.0);
            let Some(map) = map.as_deref() else { return };
            if let Err(e) = inf.spawn_band(map, &cfg.infantry, &cfg.role, &cfg.pathing, at, "rifle", 2, cfg.infantry.hp, Side::Player) {
                println!("rustline campagna: prova numeri, la terza squadra non scende: {e}");
                st.0 = 9;
            }
        }
        0 if now > 3.0 => {
            say(inf, "prima");
            for m in &mut inf.squads[ours[1]].soldiers {
                m.hp = 0.0;
            }
            say(inf, "la seconda eliminata");
            (st.0, st.1) = (1, now);
        }
        1 if now - st.1 > 1.0 => {
            vt.pause();
            (st.0, st.1) = (2, now);
        }
        2 if now - st.1 > 1.0 => {
            let path = dir.join("ordini-numeri.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline campagna: screenshot {}", path.display());
            say(inf, "nella pausa");
            st.0 = 9;
        }
        _ => {}
    }
}

/// The automatic look at the orders' table (`--campaign` with `RUSTLINE_AUTO_TABLE` set; design/orders.md step a):
/// once the sector is in play, the pause, our first squad picked and the menu held open on the ground 12 m off it,
/// its rows built from config/orders.toml (squad_view.rs `menu_rows_fill`); a photo (`ordini-tabella.png`) and the
/// rows printed.
pub fn auto_table(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    cfg: Res<GameConfig>,
    mut inf: Option<ResMut<Infantry>>,
    mut menu: ResMut<crate::presentation::ordermenu::OrderMenu>,
    mut vt: ResMut<Time<Virtual>>,
    mut st: Local<(u8, f32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};

    use crate::presentation::squad_view::{Fill, Under, menu_rows_fill};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var_os("RUSTLINE_AUTO_TABLE").is_none() || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let Some(inf) = inf.as_deref_mut() else { return };
    let now = real.elapsed_secs();
    match st.0 {
        0 if now > 3.0 => {
            let Some(&s) = inf.ours().first() else { return };
            vt.pause();
            inf.pick(Some(s), false);
            let at = inf.squads[s].soldiers.iter().find(|m| m.alive()).map_or(Vec2::ZERO, |m| m.pos) + Vec2::new(10.0, 7.0);
            let gc = &cfg.infantry.garrison;
            let fill = Fill { flash_s: gc.flash_time_s, flashes: gc.flashes, area_r: cfg.ai.doctrine.area_r_m, roles: Vec::new() };
            let picked = inf.picked();
            menu.want_items = Some(menu_rows_fill(&cfg.infantry.orders, inf, Under::Ground, at, None, &picked, |_| String::new(), fill));
            menu.want = Some(s);
            (st.0, st.1) = (1, now);
        }
        1 if now - st.1 > 1.0 => {
            if let Some(m) = menu.open.as_mut() {
                m.sel = Some(0);
            }
            if now - st.1 > 1.5 {
                let path = dir.join("ordini-tabella.png");
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
                println!("rustline campagna: screenshot {}", path.display());
                let rows: Vec<String> = menu.open.as_ref().map(|m| m.items.iter().map(|i| format!("{} {}", i.key, i.label)).collect()).unwrap_or_default();
                println!("rustline campagna: menu dalla tabella degli ordini: [{}]", rows.join(", "));
                st.0 = 9;
            }
        }
        _ => {}
    }
}

/// The automatic look at the sectors by role (`--campaign` with `RUSTLINE_AUTO_SECTOR` set; design/orders.md step d):
/// once the sector is in play, the pause; the first squad's last man made a sniper and the second's a machine gunner
/// (so the photo shows their widths); each of our squads sent 12 m off holding a sector dragged outward, as wide
/// and deep as its narrowest role says (the orders' table's `[[sector]]`); the first picked and a third sector being
/// dragged from beside it, its fan shown from where the button went down; a photo (`ordini-settore.png`) and the
/// sectors printed.
#[allow(clippy::too_many_arguments)]
pub fn auto_sector(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    mut inf: Option<ResMut<Infantry>>,
    (cfg, mut tasks): (Res<GameConfig>, ResMut<crate::systems::orders::SquadTasks>),
    mut view: ResMut<crate::presentation::squad_view::CommandView>,
    (mut vt, mut cams): (ResMut<Time<Virtual>>, Query<&mut crate::presentation::camera::RtsCamera>),
    mut st: Local<(u8, f32, Vec2, Vec2)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};

    use crate::systems::{
        infantry::OrderKind,
        orders::{Command, TaskRequest},
    };
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var_os("RUSTLINE_AUTO_SECTOR").is_none() || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let Some(inf) = inf.as_deref_mut() else { return };
    let now = real.elapsed_secs();
    let centre = |inf: &Infantry, s: usize| {
        let men: Vec<Vec2> = inf.squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
        men.iter().copied().sum::<Vec2>() / men.len().max(1) as f32
    };
    // the drag held: from where the button went down to the pointer
    if st.0 >= 1 {
        view.arrow = Some((st.2, st.3));
    }
    match st.0 {
        0 if now > 3.0 => {
            let ours = inf.ours();
            let Some(&a) = ours.first() else { return };
            vt.pause();
            for (k, id) in ["sniper", "mg"].iter().enumerate() {
                let r = cfg.role.iter().position(|d| d.id == *id);
                if let (Some(&s), Some(r)) = (ours.get(k), r)
                    && let Some(m) = inf.squads[s].soldiers.iter_mut().filter(|m| m.alive()).last()
                {
                    m.role = r;
                }
            }
            let all: Vec<Vec2> = ours.iter().map(|&s| centre(inf, s)).collect();
            let mid = all.iter().copied().sum::<Vec2>() / all.len() as f32;
            for (k, &s) in ours.iter().enumerate() {
                let out = (all[k] - mid).normalize_or(Vec2::new((k as f32 * 2.4).sin(), (k as f32 * 2.4).cos()));
                let at = all[k] + out * 12.0;
                tasks.0.push(TaskRequest { squad: s, cmd: Command::Ground { kind: OrderKind::Cover, at, face: Some(out.x.atan2(out.y)), quiet: false, append: false } });
            }
            inf.pick(Some(a), false);
            // far enough to see the fans whole
            for mut rig in &mut cams {
                rig.dist *= 2.6;
            }
            let from = all[0] + Vec2::new(-6.0, -8.0);
            (st.0, st.1, st.2, st.3) = (1, now, from, from + Vec2::new(-9.0, -5.0));
        }
        1 if now - st.1 > 2.0 => {
            let path = dir.join("ordini-settore.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline campagna: screenshot {}", path.display());
            for s in inf.ours() {
                let q = &inf.squads[s];
                let sec = q.sector.map(|x| format!("{:.0} gradi, {:.0} m", x.arc.to_degrees(), x.depth)).unwrap_or_else(|| "nessuno".into());
                println!("rustline campagna: settore di {} ({} uomini): {sec}", q.name, q.soldiers.iter().filter(|m| m.alive()).count());
            }
            st.0 = 9;
        }
        _ => {}
    }
}

/// The automatic look at our vehicles' orders (`--campaign` with `RUSTLINE_AUTO_VEHICLES` set; design/orders.md step
/// f): once the sector is in play, a half-track for our first squad, set down beside it; the squad put on it; the
/// half-track alone picked and sent 25 m ahead to watch a sector (dragged), the time let run 4 s so it drives with
/// them, then the pause with the pointer on the ground beside it; a photo (`ordini-mezzi.png`) and where the
/// half-track and its riders are printed.
#[allow(clippy::too_many_arguments)]
pub fn auto_vehicles(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    map: Option<Res<VoxelMap>>,
    mut inf: Option<ResMut<Infantry>>,
    mut controls: ResMut<crate::systems::PlayerControls>,
    (mut view, mut tr, mut vtasks): (ResMut<crate::presentation::squad_view::CommandView>, ResMut<crate::systems::transport::Transports>, ResMut<crate::systems::transport::VehTasks>),
    mut vt: ResMut<Time<Virtual>>,
    mut st: Local<(u8, f32, Vec2, usize, u32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};

    use crate::systems::{
        infantry::{Aboard, OrderKind},
        orders::Command,
    };
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var_os("RUSTLINE_AUTO_VEHICLES").is_none() || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let (Some(inf), Some(map)) = (inf.as_deref_mut(), map.as_deref()) else { return };
    let now = real.elapsed_secs();
    let centre = |inf: &Infantry, s: usize| {
        let men: Vec<Vec2> = inf.squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
        men.iter().copied().sum::<Vec2>() / men.len().max(1) as f32
    };
    if st.0 >= 3 {
        controls.mouse = Some(Vec3::new(st.2.x, crate::systems::infantry::ground_y(map, st.2), st.2.y));
    }
    match st.0 {
        0 if now > 3.0 => {
            let Some(&a) = inf.ours().first() else { return };
            vt.pause();
            tr.ask(a, "htrack");
            (st.0, st.1, st.3) = (1, now, a);
        }
        1 => {
            let a = st.3;
            let Some(id) = tr.of_squad(a).map(|t| t.d.id) else {
                if now - st.1 > 5.0 {
                    println!("rustline campagna: nessun semicingolato");
                    st.0 = 9;
                }
                return;
            };
            let seats = tr.by_id(id).map_or(0, |t| tr.def(t).seats_at.len());
            for (k, m) in inf.squads[a].soldiers.iter_mut().filter(|m| m.alive()).take(seats).enumerate() {
                (m.aboard, m.dest, m.fdest) = (Aboard::Seat { veh: id, seat: k }, None, None);
                m.path.clear();
            }
            let at = centre(inf, a) + Vec2::new(0.0, 25.0);
            vtasks.0.push((id, Command::Ground { kind: OrderKind::Cover, at, face: Some(0.3), quiet: false, append: false }));
            inf.pick(None, false);
            view.vehicles = vec![id];
            vt.unpause();
            (st.0, st.1, st.4) = (2, now, id);
        }
        2 if now - st.1 > 9.0 => {
            vt.pause();
            let p = tr.by_id(st.4).map_or(Vec2::ZERO, |t| t.d.pos);
            (st.0, st.1, st.2) = (3, now, p + Vec2::new(9.0, 6.0));
        }
        3 if now - st.1 > 1.5 => {
            let path = dir.join("ordini-mezzi.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline campagna: screenshot {}", path.display());
            if let Some(t) = tr.by_id(st.4) {
                let riders = crate::systems::transport::riders(inf, t.d.id);
                let near = inf.squads[st.3].soldiers.iter().filter(|m| m.riding() == Some(t.d.id)).all(|m| m.pos.distance(t.d.pos) < 4.0);
                println!("rustline campagna: {} a ({:.1}, {:.1}), ordine {:?}, {riders} a bordo, con il mezzo: {near}", tr.def(t).name, t.d.pos.x, t.d.pos.y, t.order);
            }
            println!("rustline campagna: mezzi scelti {:?}, mirino {:?}", view.vehicles, view.aim);
            st.0 = 9;
        }
        _ => {}
    }
}

/// The automatic look at the roles' specials (`--campaign` with `RUSTLINE_AUTO_SPECIALS` set; design/orders.md step
/// e): once the sector is in play, the pause; our first squad made snipers, the second (if any) anti-tank men lying in
/// wait for vehicles 12 m ahead; the first picked, E pressed and the pointer held ahead of it, so the cursor shows the
/// special armed; a photo (`ordini-speciali.png`), then the special given (its sector) and what each squad does printed.
#[allow(clippy::too_many_arguments)]
pub fn auto_specials(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    map: Option<Res<VoxelMap>>,
    mut inf: Option<ResMut<Infantry>>,
    (cfg, mut tasks, mut controls): (Res<GameConfig>, ResMut<crate::systems::orders::SquadTasks>, ResMut<crate::systems::PlayerControls>),
    view: Res<crate::presentation::squad_view::CommandView>,
    mut vt: ResMut<Time<Virtual>>,
    mut st: Local<(u8, f32, Vec2, usize)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};

    use crate::systems::orders::{Command, TaskRequest};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var_os("RUSTLINE_AUTO_SPECIALS").is_none() || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let (Some(inf), Some(map)) = (inf.as_deref_mut(), map.as_deref()) else { return };
    let now = real.elapsed_secs();
    let centre = |inf: &Infantry, s: usize| {
        let men: Vec<Vec2> = inf.squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
        men.iter().copied().sum::<Vec2>() / men.len().max(1) as f32
    };
    // the pointer held on the ground ahead of the first squad, every frame (read_controls writes it before)
    if st.0 >= 1 {
        controls.mouse = Some(Vec3::new(st.2.x, crate::systems::infantry::ground_y(map, st.2), st.2.y));
    }
    match st.0 {
        0 if now > 3.0 => {
            let ours = inf.ours();
            let Some(&a) = ours.first() else { return };
            vt.pause();
            for (k, id) in ["sniper", "at"].iter().enumerate() {
                let r = cfg.role.iter().position(|d| d.id == *id);
                if let (Some(&s), Some(r)) = (ours.get(k), r) {
                    for m in inf.squads[s].soldiers.iter_mut().filter(|m| m.alive()) {
                        m.role = r;
                    }
                }
            }
            if let Some(&b) = ours.get(1) {
                let cb = centre(inf, b);
                tasks.0.push(TaskRequest { squad: b, cmd: Command::AmbushVehicles { at: cb + Vec2::new(0.0, 12.0), face: 0.0 } });
            }
            inf.pick(Some(a), false);
            (st.0, st.1, st.2, st.3) = (1, now, centre(inf, a) + Vec2::new(-6.0, 14.0), a);
        }
        1 if now - st.1 > 0.5 => {
            // the specials have no key: the order menu held on the ground ahead gives them
            let rows = crate::presentation::squad_view::menu_rows(&cfg.infantry.orders, inf, crate::presentation::squad_view::Under::Ground, st.2, None, &[st.3], |_| String::new());
            println!("rustline campagna: menu {:?}", rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>());
            (st.0, st.1) = (2, now);
        }
        2 => {
            if now - st.1 > 1.5 {
                let path = dir.join("ordini-speciali.png");
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
                println!("rustline campagna: screenshot {}", path.display());
                println!("rustline campagna: armato {:?}, mirino {:?}", view.armed, view.aim);
                let a = st.3;
                tasks.0.push(TaskRequest { squad: a, cmd: Command::Overwatch { at: st.2, face: 0.3 } });
                (st.0, st.1) = (3, now);
            }
        }
        3 if now - st.1 > 0.5 => {
            for s in inf.ours() {
                let q = &inf.squads[s];
                let sec = q.sector.map(|x| format!("{:.0} gradi, {:.0} m", x.arc.to_degrees(), x.depth)).unwrap_or_else(|| "nessuno".into());
                println!("rustline campagna: {}: {:?}, spara a {:?}, settore {sec}", q.name, q.task, q.only);
            }
            st.0 = 9;
        }
        _ => {}
    }
}

/// The automatic look at the orders' marks and the cursor (`--campaign` with `RUSTLINE_AUTO_MARKS` set; design/orders.md
/// step c): once the sector is in play, the pause; our first squad sent 14 m off to hold a sector dragged ahead, the
/// second (if any) on the nearest raider, else into cover; the first picked and the pointer held on the ground beside
/// it, so the cursor shows the order a click would give; a photo (`ordini-cursore-segni.png`) and the marks printed.
#[allow(clippy::too_many_arguments)]
pub fn auto_marks(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    map: Option<Res<VoxelMap>>,
    mut inf: Option<ResMut<Infantry>>,
    (mut tasks, mut controls): (ResMut<crate::systems::orders::SquadTasks>, ResMut<crate::systems::PlayerControls>),
    mut vt: ResMut<Time<Virtual>>,
    mut st: Local<(u8, f32, Vec2)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};

    use crate::systems::{
        infantry::OrderKind,
        orders::{Command, TaskRequest},
    };
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var_os("RUSTLINE_AUTO_MARKS").is_none() || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let (Some(inf), Some(map)) = (inf.as_deref_mut(), map.as_deref()) else { return };
    let now = real.elapsed_secs();
    let centre = |inf: &Infantry, s: usize| {
        let men: Vec<Vec2> = inf.squads[s].soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
        men.iter().copied().sum::<Vec2>() / men.len().max(1) as f32
    };
    // the pointer held on the ground beside the first squad, every frame (read_controls writes it before)
    if st.0 >= 1 {
        controls.mouse = Some(Vec3::new(st.2.x, crate::systems::infantry::ground_y(map, st.2), st.2.y));
    }
    match st.0 {
        0 if now > 3.0 => {
            let ours = inf.ours();
            let Some(&a) = ours.first() else { return };
            vt.pause();
            let c = centre(inf, a);
            tasks.0.push(TaskRequest { squad: a, cmd: Command::Ground { kind: OrderKind::Cover, at: c + Vec2::new(14.0, 0.0), face: Some(0.6), quiet: false, append: false } });
            if let Some(&b) = ours.get(1) {
                let cb = centre(inf, b);
                let foe = inf
                    .squads
                    .iter()
                    .enumerate()
                    .filter(|(_, q)| q.side == Side::Raider)
                    .flat_map(|(s, q)| q.soldiers.iter().enumerate().filter(|(_, m)| m.alive()).map(move |(i, m)| ((s, i), m.pos)))
                    .min_by(|x, y| x.1.distance(cb).total_cmp(&y.1.distance(cb)));
                let cmd = match foe {
                    Some((f, _)) => Command::Attack(f),
                    None => Command::Ground { kind: OrderKind::Cover, at: cb + Vec2::new(-10.0, 6.0), face: None, quiet: false, append: false },
                };
                tasks.0.push(TaskRequest { squad: b, cmd });
            }
            inf.pick(Some(a), false);
            (st.0, st.1, st.2) = (1, now, c + Vec2::new(-8.0, 6.0));
        }
        1 if now - st.1 > 2.0 => {
            let path = dir.join("ordini-cursore-segni.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline campagna: screenshot {}", path.display());
            for s in inf.ours() {
                println!("rustline campagna: segno di {}: {:?}", inf.squads[s].name, inf.squads[s].mark);
            }
            st.0 = 9;
        }
        _ => {}
    }
}

/// The automatic look at the orders' keys (`--campaign` with `RUSTLINE_AUTO_KEYS` set; design/orders.md step b): once
/// the sector is in play, the pause, our first squad picked, the keys' help (F1) open, and R pressed: the squad lies
/// in ambush where it stands; a photo (`ordini-tasti.png`) and the squad's task printed. Then Z: it holds.
#[allow(clippy::too_many_arguments)]
pub fn auto_keys(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    mut inf: Option<ResMut<Infantry>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut ui: ResMut<crate::presentation::interface::UiState>,
    mut vt: ResMut<Time<Virtual>>,
    mut st: Local<(u8, f32, usize)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var_os("RUSTLINE_AUTO_KEYS").is_none() || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let Some(inf) = inf.as_deref_mut() else { return };
    let now = real.elapsed_secs();
    let task = |inf: &Infantry, s: usize| format!("{:?}, segue {}", inf.squads[s].task, inf.squads[s].follows);
    match st.0 {
        0 if now > 3.0 => {
            let Some(&s) = inf.ours().first() else { return };
            vt.pause();
            inf.pick(Some(s), false);
            ui.help = true;
            (st.0, st.1, st.2) = (1, now, s);
        }
        1 if now - st.1 > 0.5 => {
            keys.press(KeyCode::KeyR);
            (st.0, st.1) = (2, now);
        }
        2 => {
            keys.release(KeyCode::KeyR);
            (st.0, st.1) = (3, now);
        }
        3 if now - st.1 > 1.5 => {
            let path = dir.join("ordini-tasti.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline campagna: screenshot {}", path.display());
            println!("rustline campagna: tasti, dopo R: {}", task(inf, st.2));
            keys.press(KeyCode::KeyZ);
            (st.0, st.1) = (4, now);
        }
        4 => {
            keys.release(KeyCode::KeyZ);
            (st.0, st.1) = (5, now);
        }
        5 if now - st.1 > 0.5 => {
            println!("rustline campagna: tasti, dopo Z: {}", task(inf, st.2));
            st.0 = 9;
        }
        _ => {}
    }
}

/// The automatic look at our men beside a cheval-de-frise (`--campaign` with `RUSTLINE_AUTO_SCENERY` set): once the
/// sector is in play, our first squad is set 6-9 m round the cheval-de-frise farthest from the raiders, the tank
/// beside it; for 8 s the rounds our side fires are counted (none should go: the obstacle is no target, hittable.rs
/// `targets`), and a photo at 6 s (`ordini-niente-scenario.png`).
#[allow(clippy::too_many_arguments)]
pub fn auto_scenery(
    mut commands: Commands,
    real: Res<Time<Real>>,
    time: Res<Time>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    blockers: Option<Res<crate::systems::obstacles::Blockers>>,
    (mut inf, battle): (Option<ResMut<Infantry>>, Option<Res<Battle>>),
    mut tanks: Query<&mut Tank>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    mut st: Local<(u8, f32, usize, Vec2, f32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var_os("RUSTLINE_AUTO_SCENERY").is_none() || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let (Some(inf), Some(b), Some(bl), Ok(mut t)) = (inf.as_deref_mut(), battle, blockers, tanks.single_mut()) else { return };
    let now = real.elapsed_secs();
    let raiders: Vec<Vec2> = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos)).collect();
    let far = |p: Vec2| raiders.iter().map(|r| r.distance(p)).fold(f32::INFINITY, f32::min);
    if st.0 == 0 {
        let hogs: Vec<Vec2> = bl.list.iter().filter(|o| o.kind == crate::world::plot::PropKind::Hedgehog).map(|o| o.at.xz()).collect();
        let Some(at) = hogs.iter().copied().max_by(|a, c| far(*a).total_cmp(&far(*c))) else {
            println!("rustline campagna: prova scenario, nessun cavallo di frisia sulla mappa");
            st.0 = 9;
            return;
        };
        let Some(s) = inf.ours().first().copied() else { return };
        // no enemy anywhere near: the raiders within 60 m of it are taken off (their camps stand behind such obstacles)
        let mut gone = 0;
        for q in inf.squads.iter_mut().filter(|q| q.side == Side::Raider) {
            for m in q.soldiers.iter_mut().filter(|m| m.alive() && m.pos.distance(at) < 60.0) {
                m.hp = 0.0;
                gone += 1;
            }
        }
        println!("rustline campagna: prova scenario, tolti {gone} predoni entro 60 m dal cavallo di frisia");
        for (k, m) in inf.squads[s].soldiers.iter_mut().filter(|m| m.afoot()).enumerate() {
            let a = k as f32 * 0.7;
            let p = at + Vec2::new(a.cos(), a.sin()) * (6.0 + k as f32);
            m.drop_way();
            (m.pos, m.prev) = (p, p);
        }
        (t.pos, t.speed) = (at + Vec2::new(-14.0, 6.0), 0.0);
        for mut cam in &mut cams {
            cam.dist = 40.0;
        }
        println!("rustline campagna: prova scenario, squadra {} accanto al cavallo di frisia a {:.0} {:.0}, il predone più vicino a {:.0} m", inf.number(s), at.x, at.y, far(at));
        (st.0, st.1, st.2, st.3) = (1, now, s, at);
        return;
    }
    // our side's rounds fired since the last frame
    let dt = time.delta_secs().max(1.0 / 60.0);
    st.4 += b.tracers.iter().filter(|r| r.side == Side::Player && r.age <= dt).count() as f32;
    if st.0 == 1 && now - st.1 > 6.0 {
        let path = dir.join("ordini-niente-scenario.png");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
        println!("rustline campagna: screenshot {}", path.display());
        st.0 = 2;
    }
    if now - st.1 > 8.0 {
        println!("rustline campagna: prova scenario, in 8 s la nostra parte ha sparato {} colpi, il predone più vicino a {:.0} m", st.4, far(st.3));
        st.0 = 9;
    }
}

/// The automatic look at a camp's bunker (`--campaign` with `RUSTLINE_AUTO_BUNKER` set): once the camps stand, the
/// tank is set 14 m off the first camp's bunker facing it, a photo (`porting-campagna-bunker.png`) at 3 s; from 4 s a
/// heavy round's crater on the house each second until the camp falls, and a photo of it destroyed
/// (`porting-campagna-bunker-distrutto.png`) a second after.
#[allow(clippy::too_many_arguments)]
pub fn auto_bunker(
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    map: Option<ResMut<VoxelMap>>,
    mut tanks: Query<&mut Tank>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    mut st: Local<(u8, f32, u32, u32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var_os("RUSTLINE_AUTO_BUNKER").is_none() || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let (Ok(mut t), Some(mut map)) = (tanks.single_mut(), map) else { return };
    let Some(c) = play.camps.iter().find(|c| c.bunker.is_some()) else { return };
    let k = c.bunker.clone().expect("a bunker");
    let vm = map.voxel_m;
    let mid = Vec3::new((k.lo[0] + k.hi[0]) as f32 * 0.5 * vm, k.lo[1] as f32 * vm + 1.5, (k.lo[2] + k.hi[2]) as f32 * 0.5 * vm);
    let now = real.elapsed_secs();
    if st.0 == 0 {
        let p = mid.xz();
        let off = (t.pos - p).normalize_or(Vec2::Y);
        t.pos = p + off * 14.0;
        t.heading = (-off.x).atan2(-off.y);
        t.turret_yaw = t.heading;
        t.speed = 0.0;
        for mut cam in &mut cams {
            cam.dist = 40.0;
        }
        println!("rustline campagna: prova bunker, {} a {:.0} {:.0}, {} voxel di muri, il carro a 14 m", c.name, p.x, p.y, k.walls0);
        (st.0, st.1) = (1, now);
        return;
    }
    if now - st.1 > 1.0 {
        st.1 = now;
        st.2 += 1;
        if st.2 >= 4 && c.how.is_none() {
            // a heavy round on the house, at a corner each time
            let corner = [(-1.6, -1.6), (1.6, -1.6), (1.6, 1.6), (-1.6, 1.6)][(st.2 % 4) as usize];
            let at = mid + Vec3::new(corner.0, 0.0, corner.1);
            let mut gone = Vec::new();
            crate::systems::gunnery::blast_crater(&mut map, &cfg.damage, at, crate::world::damage::kg_for_ground_r(&cfg.damage, 3.0), &mut gone);
            map.world.commit(cfg.world.skip_boxes_per_commit);
        }
        if c.how.is_some() && st.3 == 0 {
            st.3 = st.2 + 1;
        }
        for (when, name) in [(3, "porting-campagna-bunker.png"), (st.3, "porting-campagna-bunker-distrutto.png")] {
            if when > 0 && st.2 == when {
                let path = dir.join(name);
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
                println!("rustline campagna: screenshot {}", path.display());
            }
        }
        println!("rustline campagna: prova bunker, {} s: muri {} di {}, campo {}", st.2, k.walls(&map), k.walls0, c.how.unwrap_or("in piedi"));
        if (st.3 > 0 && st.2 > st.3) || st.2 > 30 {
            st.0 = 9;
        }
    }
}

/// The automatic look at the escort (`--campaign` with `RUSTLINE_AUTO_MISSION=escort`): a photo of the refugees behind
/// the tank at 3 s (`porting-campagna-scorta.png`); then the tank rolls 3 m a second toward the exit, and from 25 s it
/// is set at the exit with the refugees beside it, a photo of the end at 27 s (`porting-campagna-scorta-uscita.png`).
#[allow(clippy::too_many_arguments)]
pub fn auto_escort(
    mut commands: Commands,
    real: Res<Time<Real>>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    mission: Option<Res<Mission>>,
    inf: Option<ResMut<Infantry>>,
    mut tanks: Query<&mut Tank>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    mut st: Local<(u8, f32, u32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = run.auto.clone() else { return };
    if std::env::var("RUSTLINE_AUTO_MISSION").as_deref() != Ok("escort") || !play.ready || run.screen != ScreenMode::Shut || st.0 == 9 {
        return;
    }
    let (Ok(mut t), Some(m), Some(mut inf)) = (tanks.single_mut(), mission, inf) else { return };
    let Some(s) = play.obj.civs else { return };
    let now = real.elapsed_secs();
    if st.0 == 0 {
        for mut c in &mut cams {
            c.dist = 40.0;
        }
        (st.0, st.1) = (1, now);
        return;
    }
    if now - st.1 > 1.0 {
        st.1 = now;
        st.2 += 1;
        let to = (m.exit - t.pos).normalize_or(Vec2::Y);
        if (4..25).contains(&st.2) {
            t.pos += to * 3.0;
            t.heading = to.x.atan2(to.y);
            t.turret_yaw = t.heading;
        }
        if st.2 == 25 {
            t.pos = m.exit - to * 4.0;
            for (k, x) in inf.squads[s].soldiers.iter_mut().filter(|x| x.alive()).enumerate() {
                x.pos = m.exit - to * 7.0 + Vec2::new(k as f32 - 2.0, 0.0);
                x.path.clear();
            }
        }
        for (k, name) in [(3, "porting-campagna-scorta.png"), (27, "porting-campagna-scorta-uscita.png")] {
            if st.2 == k {
                let path = dir.join(name);
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
                println!("rustline campagna: screenshot {}", path.display());
            }
        }
        let gap = inf.squads[s].soldiers.iter().filter(|x| x.alive()).map(|x| x.pos.distance(t.pos)).fold(0.0f32, f32::max);
        println!("rustline campagna: prova scorta, {} s: profughi {}/{}, il piu' lontano a {gap:.0} m dal carro, missione {}", st.2, play.obj.civs_alive, play.obj.n0, if play.obj.done { "compiuta" } else { "in corso" });
        if st.2 >= 28 {
            st.0 = 9;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::catalog::tests::base;

    #[test]
    fn the_ambushes_lie_on_the_chokepoints_from_sector_2_one_then_two() {
        // js run.js, iteration 151: none in the first sector, one, two from tier 3, never more than the posts
        let most = 2; // data/base/rules/tactics.toml ambush_groups
        assert_eq!(ambush_count(1, 4, most), 0);
        assert_eq!(ambush_count(2, 4, most), 1);
        assert_eq!(ambush_count(3, 4, most), 2);
        assert_eq!(ambush_count(3, 4, 1), 1, "no more than ambush_groups");
        assert_eq!(ambush_count(3, 1, most), 1, "one post, one group");
        assert_eq!(ambush_count(3, 0, most), 0);
        assert_eq!(ambush_kinds(1), ["r_rifle", "r_rifle", "r_mg"]);
        assert_eq!(ambush_kinds(2), ["r_rifle", "r_rifle", "r_mg", "r_rpg"]);
        assert_eq!(ambush_kinds(3), ["r_rifle", "r_rifle", "r_mg", "r_rpg", "r_rifle"]);
    }

    #[test]
    fn the_last_stand_brings_a_technical_from_the_third_wave_and_the_chiefs_tank_with_the_last() {
        let kinds = |k| final_vehicles(k, 5).into_iter().map(|v| v.0).collect::<Vec<_>>();
        assert!(kinds(1).is_empty() && kinds(2).is_empty());
        assert_eq!(kinds(3), ["technical"]);
        assert_eq!(kinds(4), ["technical"]);
        assert_eq!(kinds(5), ["technical", "boss"], "the last wave: the Chief");
    }

    fn cat() -> super::super::catalog::Catalog {
        let mut c = base();
        for (k, v) in [
            ("campaign.wave_size", 4.0),
            ("campaign.wave_grow", 1.0),
            ("campaign.wave_tier_cols", 2.0),
            ("campaign.final_size", 6.0),
            ("campaign.final_grow", 2.0),
            ("horde.camp_men_k", 1.3),
            ("horde.camp_men_base", 4.0),
            ("horde.camp_men_tier", 2.0),
            ("horde.tier_men_k", 0.11),
            ("horde.cap_time", 20.0),
            ("horde.cap_per_man", 0.25),
            ("horde.cap_max_k", 2.0),
            ("horde.cap_decay", 0.5),
        ] {
            c.rules.insert(k.into(), v);
        }
        c
    }

    #[test]
    fn waves_grow_and_harden_and_camps_hold_more_men_by_tier() {
        let c = cat();
        assert_eq!((wave_men(&c, 0, 1), wave_men(&c, 0, 3), wave_men(&c, 7, 1)), (5, 7, 5), "no growth by sector unless the data say so");
        let mut wide = c.clone();
        wide.rules.insert("campaign.wave_col_grow".into(), 0.5);
        assert_eq!((wave_men(&wide, 0, 1), wave_men(&wide, 2, 1), wave_men(&wide, 7, 1)), (5, 6, 9), "half a man more a sector, rounded");
        assert_eq!((wave_tier(&c, 0, 1), wave_tier(&c, 0, 4), wave_tier(&c, 5, 1), wave_tier(&c, 7, 9)), (1, 2, 3, 3));
        let mut slow = c.clone();
        slow.rules.insert("campaign.wave_tier_cols".into(), 3.0);
        assert_eq!((wave_tier(&slow, 2, 1), wave_tier(&slow, 3, 1), wave_tier(&slow, 5, 1), wave_tier(&slow, 6, 1)), (1, 2, 2, 3), "a tier every three sectors");
        assert_eq!((final_men(&c, 1), final_men(&c, 6)), (8, 18), "the last stand: 6 and 2 a wave");
        assert_eq!((camp_men(&c, 1), camp_men(&c, 3)), (9, 17), "(4 + 2 tier) x 1.3, x 1.22 at tier 3 (D-2), and the tower");
        assert_eq!((tier_men(&c, 10.0, 1), tier_men(&c, 10.0, 3).round()), (10.0, 12.0), "the Horde grows by number");
        assert_eq!((sector_tier(0), sector_tier(3), sector_tier(7)), (1, 2, 3));
    }

    #[test]
    fn a_camps_bar_fills_with_our_men_alone_stays_contested_and_ebbs_when_left() {
        let c = cat();
        let (cap, st) = cap_step(&c, 0.0, 1, 0, 1.0);
        assert_eq!(st, Cap::Taking);
        assert!((cap - 0.05).abs() < 1e-6, "one man: 20 s");
        let (cap5, _) = cap_step(&c, 0.0, 5, 0, 1.0);
        assert!((cap5 - 0.1).abs() < 1e-6, "five men: at most twice as fast");
        assert_eq!(cap_step(&c, 0.4, 2, 1, 1.0), (0.4, Cap::Contested));
        let (back, st) = cap_step(&c, 0.4, 0, 0, 1.0);
        assert_eq!(st, Cap::Losing);
        assert!((back - 0.375).abs() < 1e-6);
        assert_eq!(cap_step(&c, 0.0, 0, 3, 1.0), (0.0, Cap::Idle));
        let mut cap = 0.0;
        for _ in 0..40 {
            cap = cap_step(&c, cap, 1, 0, 0.5).0;
        }
        assert!(cap > 0.9999, "full in cap_time: {cap}");
        assert_eq!(cap_step(&c, cap, 1, 0, 0.5).0, 1.0, "and never over");
    }

    #[test]
    fn points_along_the_way_stay_on_the_map() {
        let p = along(Vec2::new(10.0, 10.0), Vec2::new(150.0, 10.0), 0.5, 22.0, 160.0);
        assert_eq!(p, Vec2::new(80.0, 8.0), "to the right of the way, kept 8 m in");
        assert_eq!(capital("il campo Corvo"), "Il campo Corvo");
    }
}
