//! What a sector shows before a fight (js/systems/intel.js @35266ce, iterations 148, 150 and 152: "una esplorazione
//! ragionata"):
//! - **Smoke**: a column over every camp still held, seen over the trees from far away (`campSmoke`).
//! - **Voices**: a band not yet alerted, and not seen, is heard first (`interceptStep`). The tank or one of our men in
//!   radio reach within `intel_hear` of it hears it (a camp's at full reach, a patrol's at 0.75; a scout hears
//!   `intel_scout_k` farther). The radio says what and at what hour, and a "?" is kept for the minimap ([`Intel::hints`]).
//!
//! - **The tactical map** ([`TacMap`], js/systems/tacmap.js `world.tac`) is read once the sector is laid out
//!   ([`build_tac`]), with the roads and trees of porting-mappe's 9d: the chokepoints and the mines lie on the roads.
//! - **Overlooks**: the tank or one of our men in radio on an overlook's top for `overlook_time` explores the land
//!   `overlook_reveal` round it and marks the camps (to 1.3 times it), the calm groups and the caches in it.
//! - **Caches**: off the roads, `cache_scrap` and six rounds to whoever of ours walks over one (the JS's pickup).
//! - **Mines**: a scout or an engineer sees one first (`mine_spot_*`, with a line to it); an engineer with no fight
//!   about walks to a seen one and makes it safe in `mine_disarm`; the tank over an anti-tank mine, or a man over a
//!   bomb, sets it off (`mine_dmg`, `ied_dmg`) and digs its crater as a round digs its own (`gunnery::blast_crater`).
//!
//! The Horde's ambushes on the chokepoints (crate::campaign::sector::place_ambushes) are heard only by a scout, at
//! 0.45 of `intel_hear`, and an overlook shows one only to a scout's eye (js intel.js, iteration 151). The JS's
//! experience to the one man who climbs or spots is not given: the port's experience goes to the whole squad at the
//! sector's end.

use bevy::prelude::*;

use super::{CampaignRun, ScreenMode, catalog::Catalog, economy::Scrap, sector::{SectorPlay, sector_tier}};
use crate::{
    config::GameConfig,
    systems::{
        ai::BandState,
        combat::{Battle, sees},
        fog::Fog,
        fx::{Fx, Kind, Puff},
        debris::Debris,
        gunnery::{self, Gun},
        infantry::{Infantry, Side, ground_y},
        loadout::{Catalog as LCatalog, Loadout, trim_ammo},
        mission::{Mission, Outcome},
        tank::{Tank, ang_diff},
    },
    world::{
        MapLand, VoxelMap,
        plot::Building,
        tacmap::{self, TacInput, TacMap, TacRules},
    },
};

/// Something heard: where (roughly), the band, when, sure (seen from an overlook).
#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
    /// Where, metres (within 6 m of the band's middle).
    pub at: Vec2,
    /// The band in [`Battle::bands`].
    pub band: usize,
    /// Mission seconds.
    pub t: f32,
    /// Seen, not only heard.
    pub sure: bool,
}

/// The sector's intelligence (`state.intel`).
#[derive(Resource, Default, Clone, Debug)]
pub struct Intel {
    /// The "?" for the minimap: what was heard and not yet met.
    pub hints: Vec<Hint>,
    /// Bands already heard.
    pub heard: Vec<bool>,
    /// The hidden caches of the tactical map.
    pub caches: Vec<Cache>,
    /// The wrecks on the map, to strip (js `state.pickups` with `wreck`, and what `dropLoot`, `dropAmmo` hide by them).
    pub wrecks: Vec<Wreck>,
    /// Its mines and roadside bombs.
    pub mines: Vec<Mine>,
    /// Each overlook's seconds with one of ours on top, and whether it was surveyed.
    pub over_t: Vec<f32>,
    /// See `over_t`.
    pub used: Vec<bool>,
    /// The tactical map was read.
    pub built: bool,
    /// By camp of the sector: it fell and its crate of rounds was rolled.
    camp_drop: Vec<bool>,
    smoke_t: f32,
    hear_t: f32,
    mine_t: f32,
    rng: u32,
}

/// A hidden cache off the roads (`state.intel.caches`).
#[derive(Clone, Debug, PartialEq)]
pub struct Cache {
    /// Where, metres.
    pub at: Vec2,
    /// Marked from an overlook.
    pub found: bool,
    /// Taken by one of ours.
    pub taken: bool,
}

/// A mine (anti-tank) or a roadside bomb on a road.
#[derive(Clone, Debug, PartialEq)]
pub struct Mine {
    /// Where, metres.
    pub at: Vec2,
    /// An anti-tank mine (only a hull sets it off); else a bomb anyone of ours sets off.
    pub anti_tank: bool,
    /// Seen and marked.
    pub seen: bool,
    /// Gone off or made safe.
    pub dead: bool,
    dis_t: f32,
    go_t: f32,
}

impl Intel {
    fn roll(&mut self) -> f32 {
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// The hour on the clock from a tank at `from` heading `heading` to `to`, its nose at 12 (`clockTo`).
pub fn clock_to(from: Vec2, heading: f32, to: Vec2) -> u32 {
    let d = to - from;
    let rel = ang_diff(heading, d.x.atan2(d.y));
    let h = ((-rel / (std::f32::consts::PI / 6.0)).round() as i32).rem_euclid(12);
    if h == 0 { 12 } else { h as u32 }
}

/// What a band sounds like (`interceptStep`): a camp's voices and generator, a patrol's steps and voices.
pub fn sound_of(camp: bool) -> &'static str {
    if camp { "voci e un generatore" } else { "passi e voci" }
}

/// How far an ambush of the Horde is heard, and only by a scout (js intel.js `interceptStep`): `intel_hear` × 0.45 ×
/// `intel_scout_k`; by anyone else, not at all.
pub fn hear_ambush(hear: f32, scout_k: f32, scout: bool) -> f32 {
    if scout { hear * 0.45 * scout_k } else { 0.0 }
}

/// What a scout hears of an ambush.
pub const AMBUSH_SOUND: &str = "qualcuno appostato, in silenzio";

/// How far a band is heard: `intel_hear`, a patrol 0.75 of it; a scout `intel_scout_k` farther.
pub fn hear_range(hear: f32, scout_k: f32, camp: bool, scout: bool) -> f32 {
    hear * if camp { 1.0 } else { 0.75 } * if scout { scout_k } else { 1.0 }
}

/// Each frame of play: the camps' smoke every `camp_smoke_t`, the bands heard twice a second.
#[allow(clippy::too_many_arguments)]
pub fn step(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    mut intel: ResMut<Intel>,
    (map, mission, battle, inf): (Option<Res<VoxelMap>>, Option<Res<Mission>>, Option<ResMut<Battle>>, Option<Res<Infantry>>),
    (fog, fx): (Option<Res<Fog>>, Option<ResMut<Fx>>),
    tanks: Query<&Tank>,
) {
    let (Some(map), Some(m), Some(mut b), Some(inf)) = (map, mission, battle, inf) else { return };
    if !play.ready || m.outcome != Outcome::Playing || run.screen != ScreenMode::Shut {
        return;
    }
    let Ok(t) = tanks.single() else { return };
    let dt = time.delta_secs();
    let cat = &run.cat;
    if intel.rng == 0 {
        intel.rng = run.save.sector_seed() as u32 | 1;
    }
    // smoke over every camp still held
    intel.smoke_t -= dt;
    if intel.smoke_t <= 0.0 {
        intel.smoke_t = cat.r("world.camp_smoke_t").max(0.1) as f32;
        if let Some(mut fx) = fx {
            for c in play.camps.iter().filter(|c| c.how.is_none()) {
                let alive = c.bands.iter().filter_map(|&k| b.bands.get(k)).filter_map(|band| inf.squads.get(band.squad)).any(|q| q.soldiers.iter().any(|x| x.alive()));
                if !alive || fx.puffs.len() >= cfg.fx.max {
                    continue;
                }
                let at = c.at + Vec2::new(intel.roll() - 0.5, intel.roll() - 0.5) * 2.0;
                let y = ground_y(&map, at) + 2.5;
                fx.puffs.push(Puff { kind: Kind::Smoke, at: Vec3::new(at.x, y, at.y), t: 0.0, life: 7.0, s: 2.2, rise: 3.2, col: 0x4e4a44, heat: 0.0, v: Vec2::ZERO });
            }
        }
    }
    // voices before contact, twice a second
    intel.hear_t -= dt;
    if intel.hear_t > 0.0 {
        return;
    }
    intel.hear_t = 0.5;
    let (roles, icfg) = (&cfg.role, &cfg.infantry);
    let eyes: Vec<(Vec2, bool, String)> = std::iter::once((t.pos, false, "Radio".to_owned()))
        .chain(inf.squads.iter().enumerate().filter(|(s, q)| q.side == Side::Player && !q.ward && inf.in_radio(*s, t.pos, icfg)).flat_map(|(_, q)| {
            q.soldiers.iter().filter(|x| x.alive()).map(move |x| (x.pos, roles.get(x.role).is_some_and(|r| r.id == "scout"), q.name.clone()))
        }))
        .collect();
    let (hear, scout_k) = (cat.r("world.intel_hear") as f32, cat.r("world.intel_scout_k") as f32);
    let n = b.bands.len();
    intel.heard.resize(n, false);
    let mut lines = Vec::new();
    for bi in 0..n {
        let band = &b.bands[bi];
        if intel.heard[bi] || band.state != BandState::Calm {
            continue;
        }
        let Some(q) = inf.squads.get(band.squad).filter(|q| q.side == Side::Raider) else { continue };
        let ms: Vec<Vec2> = q.soldiers.iter().filter(|x| x.alive()).map(|x| x.pos).collect();
        if ms.is_empty() || fog.as_ref().is_some_and(|f| ms.iter().any(|p| f.seen_at(*p))) {
            continue;
        }
        let c = ms.iter().sum::<Vec2>() / ms.len() as f32;
        let camp = play.camps.iter().any(|k| k.bands.contains(&bi));
        let ambush = band.post == crate::systems::ai::Post::Ambush;
        let reach = |scout: bool| if ambush { hear_ambush(hear, scout_k, scout) } else { hear_range(hear, scout_k, camp, scout) };
        let Some(who) = eyes.iter().find(|e| e.0.distance(c) < reach(e.1)) else { continue };
        intel.heard[bi] = true;
        let h = c + Vec2::new(intel.roll() - 0.5, intel.roll() - 0.5) * 12.0;
        let d = (h.distance(t.pos) / 10.0).round() * 10.0;
        let now = b.t;
        intel.hints.push(Hint { at: h, band: bi, t: now, sure: false });
        let what = if ambush { AMBUSH_SOUND } else { sound_of(camp) };
        lines.push((who.2.clone(), format!("Sento {what} a ore {}, circa {d} m.", clock_to(t.pos, t.heading, h))));
    }
    for (w, l) in lines {
        println!("rustline campagna: intel, {w}: {l}");
        b.say(&w, &l);
    }
    // a "?" stays while its band is calm, alive and unseen
    let keep: Vec<bool> = intel
        .hints
        .iter()
        .map(|h| {
            b.bands.get(h.band).is_some_and(|band| {
                band.state == BandState::Calm && inf.squads.get(band.squad).is_some_and(|q| q.soldiers.iter().any(|x| x.alive() && fog.as_ref().is_none_or(|f| !f.seen_at(x.pos))))
            })
        })
        .collect();
    let mut k = keep.into_iter();
    intel.hints.retain(|_| k.next().unwrap_or(false));
}

/// The "?" of what was heard, on the minimap (js/systems/intel.js `intelMinimap`): orange when sure, gold when not.
pub fn draw(intel: Res<Intel>, marks: Option<ResMut<crate::presentation::minimap::MiniMarks>>) {
    use crate::presentation::minimap::MiniMark;
    let Some(mut marks) = marks else { return };
    for h in &intel.hints {
        let col = if h.sure { Color::srgb(1.0, 0.6, 0.42) } else { Color::srgb(1.0, 0.83, 0.42) };
        marks.next.push(MiniMark::Tag { at: h.at, text: "?", col });
    }
}

/// The buildings' footprints on the 1 m grid of a map `n` metres a side: 1 under a building.
pub fn building_mask(n: usize, bld: &[Building]) -> Vec<u8> {
    let mut m = vec![0u8; n * n];
    for b in bld {
        for z in b.z0.max(0)..(b.z0 + b.d).min(n as i32) {
            for x in b.x0.max(0)..(b.x0 + b.w).min(n as i32) {
                m[x as usize + n * z as usize] = 1;
            }
        }
    }
    m
}

/// Cells on the 1 m grid of a map `n` metres a side (the trees' trunks): 1 on each, the ones off the map left out.
pub fn cell_mask(n: usize, cells: &[[i32; 2]]) -> Vec<u8> {
    let mut m = vec![0u8; n * n];
    for &[x, z] in cells {
        if (0..n as i32).contains(&x) && (0..n as i32).contains(&z) {
            m[x as usize + n * z as usize] = 1;
        }
    }
    m
}

/// The tactical map's rules from `[world] tac_*`, `map_cliff` and the paths' ford and deep water.
pub fn tac_rules(cat: &Catalog, cfg: &GameConfig) -> TacRules {
    TacRules {
        high_q: cat.r("world.tac_high_q") as f32,
        overlook_prom: cat.r("world.tac_overlook_prom") as f32,
        overlooks: cat.r("world.tac_overlooks").max(0.0) as usize,
        overlook_gap: cat.r("world.tac_overlook_gap") as f32,
        choke_w: cat.r("world.tac_choke_w") as f32,
        cache_road: cat.r("world.tac_cache_road") as f32,
        caches: cat.r("world.tac_caches").max(0.0) as usize,
        cliff: cat.r("world.map_cliff") as f32,
        ford_m: cfg.pathing.ford_m,
        deep_m: cfg.pathing.deep_water_m,
    }
}

/// The fog's cells (`g` a side, `cell_m` each) whose middle lies within `r` of `at` (`revealAround`).
pub fn cells_within(g: usize, cell_m: f32, at: Vec2, r: f32) -> Vec<usize> {
    if g == 0 || cell_m <= 0.0 {
        return Vec::new();
    }
    let lo = |v: f32| ((v - r) / cell_m).floor().max(0.0) as usize;
    let hi = |v: f32| (((v + r) / cell_m).ceil().max(0.0) as usize).min(g - 1);
    let mut out = Vec::new();
    for z in lo(at.y)..=hi(at.y) {
        for x in lo(at.x)..=hi(at.x) {
            if Vec2::new((x as f32 + 0.5) * cell_m, (z as f32 + 0.5) * cell_m).distance(at) <= r {
                out.push(x + g * z);
            }
        }
    }
    out
}

/// How near a mine sets it off: the tank's hull over any of them, a man only over a bomb (`mineStep`).
pub fn mine_trigger(tank: bool, anti_tank: bool) -> f32 {
    if tank {
        2.35
    } else if anti_tank {
        0.0
    } else {
        1.2
    }
}

/// Once the sector is laid out: the tactical map is read from the land and the camps, its caches and mines set out.
#[allow(clippy::too_many_arguments)]
pub fn build_tac(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    mut intel: ResMut<Intel>,
    land: Option<Res<MapLand>>,
    mission: Option<Res<Mission>>,
    tanks: Query<&Tank>,
    (lo, lcat): (Option<Res<Loadout>>, Option<Res<LCatalog>>),
) {
    if intel.built || !play.ready {
        return;
    }
    let (Some(land), Some(m), Ok(t)) = (land, mission, tanks.single()) else { return };
    intel.built = true;
    let l = &land.land;
    let bld = building_mask(l.n, &land.buildings);
    let camps: Vec<([f32; 2], f32)> = play.camps.iter().map(|c| ([c.at.x, c.at.y], 10.0)).collect();
    let tier = run.save.camp.nodes.get(run.save.node).map_or(1, |n| sector_tier(n.col));
    let trees = cell_mask(l.n, &land.trees);
    let inp = TacInput { n: l.n, hf: &l.hf, wt: &l.wt, bld: &bld, trees: &trees, road: &land.roads.mask, road_paths: &land.roads.paths, start: [t.pos.x, t.pos.y], exit: [m.exit.x, m.exit.y], camps: &camps, tier };
    let tac = tacmap::build(&inp, &tac_rules(&run.cat, &cfg), run.save.sector_seed() as u32);
    intel.over_t = vec![0.0; tac.overlooks.len()];
    intel.used = vec![false; tac.overlooks.len()];
    // each wreck may hide a system the tank has not got (none twice) and a few rounds (js `dropLoot`, `dropAmmo`)
    let mut d = super::dice::Dice::new(run.save.sector_seed() as u32 ^ 0x0e1e_c7ed);
    let (p_loot, p_ammo) = (run.cat.r("economy.loot_wreck"), run.cat.r("tank_weapons.ammo_drop_wreck"));
    let mut pool: Vec<String> = match (lo.as_deref(), lcat.as_deref()) {
        (Some(lo), Some(lc)) => lc.systems.iter().map(|s| s.id.clone()).filter(|id| !lo.owned.contains(id)).collect(),
        _ => Vec::new(),
    };
    intel.wrecks = land
        .wrecks
        .iter()
        .map(|w| {
            let loot = (d.next() < p_loot && !pool.is_empty()).then(|| pool.remove(d.below(pool.len())));
            // the director's trial (no round limit): no rounds hidden
            let rounds = if d.next() < p_ammo && run.cat.counted() { 4 } else { 0 };
            Wreck { at: Vec2::from(*w), stripped: false, loot, rounds, scrap: run.cat.r("economy.scrap_wreck").round() as i32 }
        })
        .collect();
    intel.camp_drop = Vec::new();
    intel.caches = tac.caches.iter().map(|c| Cache { at: Vec2::new(c[0], c[1]), found: false, taken: false }).collect();
    intel.mines = tac.mines.iter().map(|x| Mine { at: Vec2::new(x.x, x.z), anti_tank: x.at, seen: false, dead: false, dis_t: 0.0, go_t: -9.0 }).collect();
    println!(
        "rustline campagna: mappa tattica, {} alture, {} strettoie, {} depositi nascosti, {} mine, sentiero di {} punti",
        tac.overlooks.len(),
        tac.chokes.len(),
        tac.caches.len(),
        tac.mines.len(),
        tac.trail.len()
    );
    commands.insert_resource(tac);
}

/// A wreck to strip (js run.js: its scrap pickup, the system `loot_wreck` of them hide and the rounds
/// `ammo_drop_wreck` of them hide).
#[derive(Clone, Debug, PartialEq)]
pub struct Wreck {
    /// Where it lies, metres.
    pub at: Vec2,
    /// Its scrap is taken.
    pub stripped: bool,
    /// The advanced system hidden by it, not yet taken.
    pub loot: Option<String>,
    /// The rounds hidden by it, not yet taken (they stay while the racks are full).
    pub rounds: u32,
    /// Its scrap, stripped by the tank driven up to it: `scrap_wreck` for the map's wrecks, `scrap_vehicle` for a Horde
    /// vehicle destroyed (js combat.js `kill`: the pickup of `scrap_vehicle`).
    pub scrap: i32,
}

/// A Horde vehicle destroyed leaves its wreck (js combat.js `kill`, :66-70): `scrap_vehicle` to strip, three rounds
/// by it at `ammo_drop_veh`, a system at `loot_technical`; and it is paid as a wreck, not as a man (the kill already
/// counted in the battle is marked paid, so `pay_kills` does not pay it as infantry). A vehicle of the clock's waves
/// leaves nothing to strip and no mark on the map (design/ia-generale.md §4.3): its wreck is cover and no more.
pub fn vehicle_wrecks(
    mut dead: MessageReader<crate::systems::hittable::Destroyed>,
    mut run: ResMut<CampaignRun>,
    mut intel: ResMut<Intel>,
    lo: Option<Res<Loadout>>,
    lcat: Option<Res<LCatalog>>,
    fleet: Option<Res<crate::horde::Fleet>>,
    battle: Option<Res<crate::systems::combat::Battle>>,
) {
    for d in dead.read() {
        // the Horde's vehicles only (a barrel or a cheval-de-frise sends its end too)
        let Some(v) = fleet.as_ref().and_then(|f| f.vehs.iter().find(|v| v.hit.id == d.id)) else { continue };
        if battle.as_ref().is_some_and(|b| b.hunter_vehicle(v.band)) {
            println!("rustline campagna: {} dei cacciatori distrutto, niente da recuperare", d.kind);
            continue;
        }
        let roll = |k: u32| super::dice::Dice::new(run.save.sector_seed() as u32 ^ d.id.wrapping_mul(0x9e37_79b9) ^ k).next();
        let (p_ammo, p_loot) = (run.cat.r("tank_weapons.ammo_drop_veh"), run.cat.r("economy.loot_technical"));
        let taken: Vec<&String> = intel.wrecks.iter().filter_map(|w| w.loot.as_ref()).collect();
        let pool: Vec<String> = match (lo.as_deref(), lcat.as_deref()) {
            (Some(lo), Some(lc)) => lc.systems.iter().map(|s| s.id.clone()).filter(|id| !lo.owned.contains(id) && !taken.contains(&id)).collect(),
            _ => Vec::new(),
        };
        let loot = (roll(1) < p_loot && !pool.is_empty()).then(|| pool[((roll(2) * pool.len() as f64) as usize).min(pool.len() - 1)].clone());
        let rounds = if roll(3) < p_ammo && run.cat.counted() { 3 } else { 0 };
        let scrap = run.cat.r("economy.scrap_vehicle").round() as i32;
        let has_loot = loot.is_some();
        intel.wrecks.push(Wreck { at: Vec2::new(d.at.x, d.at.z), stripped: false, loot, rounds, scrap });
        run.kills_paid += 1;
        println!("rustline campagna: {} distrutto, relitto da {scrap} rottami{}{}", d.kind, if rounds > 0 { ", colpi" } else { "" }, if has_loot { ", un sistema" } else { "" });
    }
}

/// One of ours for the overlooks, the caches and the mines: the tank, or a man.
struct Ours {
    pos: Vec2,
    y: f32,
    role: String,
    /// `(squad, man)`; `None` for the tank.
    man: Option<(usize, usize)>,
    /// His squad's number (Infantry::number).
    num: usize,
    radio: bool,
    idle: bool,
}

impl Ours {
    fn name(&self) -> String {
        self.man.map_or("Radio".to_owned(), |(s, _)| format!("Squadra {}", if self.num > 0 { self.num } else { s + 1 }))
    }
}

/// What a mine is on the radio.
fn mine_word(anti_tank: bool) -> &'static str {
    if anti_tank { "Mina anticarro" } else { "Ordigno" }
}

/// Each frame of play: the overlooks climbed, the caches taken, the mines seen, made safe or set off.
#[allow(clippy::too_many_arguments)]
pub fn field_step(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    mut intel: ResMut<Intel>,
    tac: Option<Res<TacMap>>,
    (map, mission, battle, inf): (Option<ResMut<VoxelMap>>, Option<Res<Mission>>, Option<ResMut<Battle>>, Option<ResMut<Infantry>>),
    (mut fog, mut fx, mut scrap, mut debris): (Option<ResMut<Fog>>, Option<ResMut<Fx>>, ResMut<Scrap>, Option<ResMut<Debris>>),
    tanks: Query<&Tank>,
    (mut guns, mut hulls, mut sfx): (Query<&mut Gun>, Option<ResMut<crate::systems::hittable::Hulls>>, ResMut<super::CampaignSfx>),
    (mut loadout, lcat): (Option<ResMut<Loadout>>, Option<Res<LCatalog>>),
) {
    let (Some(tac), Some(mut map), Some(m), Some(mut b), Some(mut inf)) = (tac, map, mission, battle, inf) else { return };
    if !play.ready || m.outcome != Outcome::Playing || run.screen != ScreenMode::Shut {
        return;
    }
    let Ok(t) = tanks.single() else { return };
    let dt = time.delta_secs();
    let cat = &run.cat;
    let icfg = &cfg.infantry;
    let mut ours = vec![Ours { pos: t.pos, y: t.y, role: "tank".into(), man: None, num: 0, radio: true, idle: false }];
    for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player) {
        let radio = inf.in_radio(s, t.pos, icfg);
        let num = inf.number(s);
        for (i, x) in q.soldiers.iter().enumerate().filter(|(_, x)| x.alive()) {
            let role = cfg.role.get(x.role).map_or(String::new(), |r| r.id.clone());
            ours.push(Ours { pos: x.pos, y: x.y, role, man: Some((s, i)), num, radio, idle: x.dest.is_none() && x.path.is_empty() });
        }
    }
    let mut lines: Vec<(String, String)> = Vec::new();
    // ---- the overlooks
    let (top_r, top_t, reveal) = (cat.r("world.overlook_r") as f32, cat.r("world.overlook_time") as f32, cat.r("world.overlook_reveal") as f32);
    for (oi, o) in tac.overlooks.iter().enumerate() {
        if intel.used.get(oi).copied().unwrap_or(true) {
            continue;
        }
        let top = Vec2::new(o.x, o.z);
        let g = ground_y(&map, top);
        let on = ours.iter().find(|e| e.radio && e.pos.distance(top) < top_r && e.y >= g - 1.2);
        intel.over_t[oi] = if on.is_some() { intel.over_t[oi] + dt } else { 0.0 };
        let Some(on) = on else { continue };
        if intel.over_t[oi] < top_t {
            continue;
        }
        intel.used[oi] = true;
        if let Some(f) = fog.as_deref_mut() {
            let cell_m = f.side_m / f.g as f32;
            for i in cells_within(f.g, cell_m, top, reveal) {
                f.exp_t[i] = 1;
                f.exp[i] = 1.0;
            }
            f.looks += 1;
        }
        let now = b.t;
        let (mut camps, mut groups, mut caches) = (0, 0, 0);
        intel.heard.resize(b.bands.len(), false);
        for c in play.camps.iter().filter(|c| c.how.is_none() && c.at.distance(top) < reveal * 1.3) {
            camps += 1;
            if !intel.hints.iter().any(|h| h.band == c.band) {
                intel.hints.push(Hint { at: c.at, band: c.band, t: now, sure: true });
            }
            if let Some(h) = intel.heard.get_mut(c.band) {
                *h = true;
            }
        }
        for (bi, band) in b.bands.iter().enumerate() {
            if band.state != BandState::Calm || play.camps.iter().any(|c| c.bands.contains(&bi)) {
                continue;
            }
            // a hidden post shows only to a scout's eye (js intel.js overlookStep)
            if band.post == crate::systems::ai::Post::Ambush && on.role != "scout" {
                continue;
            }
            let Some(x) = inf.squads.get(band.squad).filter(|q| q.side == Side::Raider).and_then(|q| q.soldiers.iter().find(|x| x.alive())) else { continue };
            if x.pos.distance(top) > reveal {
                continue;
            }
            groups += 1;
            intel.heard[bi] = true;
            intel.hints.retain(|h| h.band != bi);
            intel.hints.push(Hint { at: x.pos, band: bi, t: now, sure: true });
        }
        for c in intel.caches.iter_mut().filter(|c| !c.found && !c.taken && c.at.distance(top) < reveal) {
            c.found = true;
            caches += 1;
        }
        let scout = on.role == "scout";
        let who = on.name();
        for mn in intel.mines.iter_mut().filter(|mn| scout && !mn.seen && !mn.dead && mn.at.distance(top) < reveal * 0.6) {
            mn.seen = true;
            lines.push((who.clone(), format!("{} sulla strada a ore {}! Segnato.", mine_word(mn.anti_tank), clock_to(t.pos, t.heading, mn.at))));
        }
        let many = |k: usize, one: &str, more: &str| (k > 0).then(|| format!("{k} {}", if k > 1 { more } else { one }));
        let parts: Vec<String> = [many(camps, "campo", "campi"), many(groups, "gruppo in movimento", "gruppi in movimento"), many(caches, "deposito nascosto", "depositi nascosti")].into_iter().flatten().collect();
        let l = if parts.is_empty() { "nessuno in vista, la zona è tranquilla.".to_owned() } else { format!("{} {} sulla mappa.", parts.join(", "), if camps + groups + caches == 1 { "segnato" } else { "segnati" }) };
        lines.push((who, format!("Ricognizione dall'altura: {l}")));
        sfx.0.push(crate::presentation::sound::SfxKind::Radio); // js intel.js:97
    }
    // ---- the caches: whoever of ours walks over one takes it
    for c in intel.caches.iter_mut().filter(|c| !c.taken) {
        if ours.iter().any(|e| e.pos.distance(c.at) < if e.man.is_none() { 3.5 } else { 1.5 }) {
            c.taken = true;
            c.found = true;
            scrap.0 += cat.r("world.cache_scrap").round() as i32;
            sfx.0.push(crate::presentation::sound::SfxKind::Coin); // js economy.js:15
            // the director's trial (no round limit): the racks need nothing
            if cfg.gun.counted() {
                for mut g in &mut guns {
                    if let Some(a) = g.ammo.get_mut(1) {
                        *a += 6;
                    }
                    trim_ammo(&mut g.ammo, cfg.gun.ammo);
                }
            }
            lines.push(("Radio".into(), if cfg.gun.counted() { "Un deposito nascosto: rottami, colpi e roba utile." } else { "Un deposito nascosto: rottami e roba utile." }.into()));
        }
    }
    // ---- the camps fallen: each may leave a crate of rounds by its middle, taken as a wreck's (js camps.js
    // `campNeutralize`)
    intel.camp_drop.resize(play.camps.len(), false);
    for (i, c) in play.camps.iter().enumerate() {
        let Some(how) = c.how else { continue };
        if intel.camp_drop[i] {
            continue;
        }
        intel.camp_drop[i] = true;
        let r = super::dice::Dice::new(run.save.sector_seed() as u32 ^ 0xca3b_5000 ^ i as u32).next();
        let n = super::economy::camp_rounds(cat, how, r);
        if n > 0 {
            intel.wrecks.push(Wreck { at: c.at + Vec2::new(-2.0, -1.0), stripped: true, loot: None, rounds: n, scrap: 0 });
            lines.push(("Radio".into(), format!("{}: i predoni hanno lasciato una cassa di colpi. Passaci col carro.", super::sector::capital(&c.name))));
        }
        // the Horde's base fallen may leave a system the tank has not got, by its middle (design/ia-generale.md §4)
        if c.base {
            let seed = run.save.sector_seed() as u32 ^ i as u32;
            let hidden: Vec<String> = intel.wrecks.iter().filter_map(|w| w.loot.clone()).collect();
            let pool: Vec<String> = match (loadout.as_deref(), lcat.as_deref()) {
                (Some(lo), Some(lc)) => lc.systems.iter().map(|s| s.id.clone()).filter(|id| !lo.owned.contains(id) && !hidden.contains(id)).collect(),
                _ => Vec::new(),
            };
            if !pool.is_empty() && super::dice::Dice::new(seed ^ 0xba5e_100f).next() < cat.r("economy.loot_base") {
                let id = pool[super::dice::Dice::new(seed ^ 0xba5e_2000).below(pool.len())].clone();
                intel.wrecks.push(Wreck { at: c.at + Vec2::new(2.0, 1.0), stripped: true, loot: Some(id), rounds: 0, scrap: 0 });
                lines.push(("Radio".into(), format!("{}: tra i rottami c'è un sistema per il carro. Passaci col carro.", super::sector::capital(&c.name))));
            }
        }
    }
    // ---- the wrecks: the tank driven up to one strips it (js economy.js `updateRun`, 3.6 m), and takes what lies
    // hidden by it (js loadout.js `takeCrate`): the rounds while the racks have room, the system mounted if a slot
    // is free
    let tank_at = t.pos;
    for w in intel.wrecks.iter_mut().filter(|w| w.at.distance(tank_at) < 3.6) {
        if !w.stripped {
            w.stripped = true;
            let v = w.scrap;
            scrap.0 += v;
            sfx.0.push(crate::presentation::sound::SfxKind::Coin);
            lines.push(("Radio".into(), format!("Relitto smontato: {v} rottami.")));
        }
        if w.rounds > 0
            && let Some(mut g) = guns.iter_mut().next()
        {
            let room = cfg.gun.ammo.saturating_sub(g.ammo.iter().sum::<u32>());
            if room > 0 {
                let k = room.min(w.rounds);
                // the JS's kind: HE half the time, else AP 60 %, else its third round
                let r = (w.at.x * 7.3 + w.at.y * 3.1).fract().abs();
                let i = (if r < 0.5 { 0 } else if r < 0.8 { 1 } else { 2 }).min(g.ammo.len().saturating_sub(1));
                if let Some(a) = g.ammo.get_mut(i) {
                    *a += k;
                }
                w.rounds = 0;
                let name = cfg.shell.get(i).map_or("colpi", |s| s.id.as_str()).to_uppercase();
                sfx.0.push(crate::presentation::sound::SfxKind::Coin);
                lines.push(("Equipaggio".into(), format!("Cassa di munizioni: +{k} {name}.")));
            }
        }
        if let (Some(id), Some(lo), Some(lc)) = (w.loot.take(), loadout.as_deref_mut(), lcat.as_deref()) {
            let name = lc.systems.iter().find(|s| s.id == id).map_or(id.clone(), |s| s.name.clone());
            lo.owned.push(id.clone());
            let line = if (lo.systems.len() as u32) < lc.slots && lo.mount(lc, &id).is_ok() { format!("Trovato e montato: {name}.") } else { format!("Trovato: {name}, nel magazzino.") };
            sfx.0.push(crate::presentation::sound::SfxKind::Coin);
            lines.push(("Equipaggio".into(), line));
        }
    }
    // ---- the mines, five times a second
    intel.mine_t -= dt;
    if intel.mine_t <= 0.0 {
        intel.mine_t = 0.2;
        let sight = cfg.ai.sight_m;
        let hot: Vec<Vec2> = b
            .bands
            .iter()
            .filter(|band| band.state != BandState::Calm)
            .filter_map(|band| inf.squads.get(band.squad))
            .flat_map(|q| q.soldiers.iter().filter(|x| x.alive()).map(|x| x.pos))
            .collect();
        let (spot_s, spot_e) = (cat.r("world.mine_spot_scout") as f32, cat.r("world.mine_spot_eng") as f32);
        let (go_r, disarm) = (cat.r("world.mine_eng_go") as f32, cat.r("world.mine_disarm") as f32);
        let eye = cfg.combat.eye_m;
        let now = b.t;
        let mut walks: Vec<((usize, usize), Vec2)> = Vec::new();
        let mut blows: Vec<(usize, bool)> = Vec::new();
        for (mi, mn) in intel.mines.iter_mut().enumerate() {
            if mn.dead {
                continue;
            }
            let g = ground_y(&map, mn.at);
            for e in &ours {
                let d = e.pos.distance(mn.at);
                let spot = match e.role.as_str() {
                    "scout" => spot_s,
                    "eng" => spot_e,
                    _ => 0.0,
                };
                if !mn.seen && d < spot && sees(&inf.nav, Vec3::new(e.pos.x, e.y + eye, e.pos.y), Vec3::new(mn.at.x, g + 0.3, mn.at.y)) {
                    mn.seen = true;
                    lines.push((e.name(), format!("{} sulla strada a ore {}! Segnato.", mine_word(mn.anti_tank), clock_to(t.pos, t.heading, mn.at))));
                }
                let trig = mine_trigger(e.man.is_none(), mn.anti_tank);
                if trig > 0.0 && d < trig {
                    mn.dead = true;
                    blows.push((mi, e.man.is_none()));
                    break;
                }
                let calm = !hot.iter().any(|h| h.distance(e.pos) < sight);
                if let (true, "eng", true, Some(man)) = (mn.seen, e.role.as_str(), calm, e.man) {
                    if d < 1.6 {
                        mn.dis_t += 0.2;
                        if mn.dis_t >= disarm {
                            mn.dead = true;
                            lines.push((e.name(), "Disinnescato.".into()));
                            break;
                        }
                    } else if d < go_r && e.idle && now - mn.go_t > 3.0 {
                        mn.go_t = now;
                        walks.push((man, mn.at + Vec2::new(0.8, 0.0)));
                    }
                }
            }
        }
        let pc = &cfg.pathing;
        {
            let Infantry { squads, nav, .. } = &mut *inf;
            for ((s, i), at) in walks {
                if let Some(x) = squads.get_mut(s).and_then(|q| q.soldiers.get_mut(i)) {
                    x.go_to(nav, pc, at);
                }
            }
        }
        for (mi, by_tank) in blows {
            let mn = &intel.mines[mi];
            let at = Vec3::new(mn.at.x, ground_y(&map, mn.at) + 0.3, mn.at.y);
            let (r, dmg) = if mn.anti_tank { (2.4, cat.r("world.mine_dmg") as f32) } else { (1.8, cat.r("world.ied_dmg") as f32) };
            // its crater, dug as a round digs its own (js intel.js: explode with groundR 1.8, a bomb's 1.2), the
            // ground it throws up as chips
            let ground_r = if mn.anti_tank { 1.8 } else { 1.2 };
            let mut gone = Vec::new();
            // its charge the one that digs that crater (production/piano-armi.md C2)
            gunnery::blast_crater(&mut map, &cfg.damage, at, crate::world::damage::kg_for_ground_r(&cfg.damage, ground_r), &mut gone);
            if let Some(d) = debris.as_deref_mut() {
                d.spawn(&cfg.debris, &gone, at, map.voxel_m);
            }
            // its blast on the vehicles and the obstacles round it, with the mine's own damage (P15 (c); js intel.js
            // explode passes mine_dmg / ied_dmg to the hulls too)
            if let Some(h) = hulls.as_deref_mut() {
                h.bursts.push(crate::systems::hittable::Burst { at, on: None, vel: Vec3::ZERO, range: 0.0, pierce: false, dmg: Some(dmg), blast: Some(r / cfg.combat.blast_k.max(0.1)), horde: false, shot: None, shock: None, own: None });
            }
            map.world.commit(cfg.world.skip_boxes_per_commit);
            if let Some(f) = fx.as_deref_mut() {
                f.blast(&cfg.fx, at, r);
            }
            b.blast(&cfg.ai, &mut inf, at, r, dmg, t.pos);
            if by_tank {
                b.hurt_tank(dmg);
            }
            lines.push(("Radio".into(), if mn.anti_tank { "Mina! Abbiamo preso una mina!" } else { "Ordigno sulla strada!" }.into()));
        }
    }
    for (w, l) in lines {
        println!("rustline campagna: intel, {w}: {l}");
        b.say(&w, &l);
    }
}

/// On the minimap (js/systems/intel.js `intelMinimap`): the hidden trail where it is explored, the overlooks near or
/// explored (a triangle), the caches near (a "?") or found (a diamond), the mines seen (a cross). On the ground only
/// the mines seen, a red cross in a ring, as the JS also marked them there.
#[allow(clippy::too_many_arguments)]
pub fn field_draw(
    intel: Res<Intel>,
    run: Res<CampaignRun>,
    tac: Option<Res<TacMap>>,
    map: Option<Res<VoxelMap>>,
    fog: Option<Res<Fog>>,
    tanks: Query<&Tank>,
    marks: Option<ResMut<crate::presentation::minimap::MiniMarks>>,
    mut gizmos: Gizmos,
) {
    use crate::presentation::minimap::MiniMark;
    let (Some(tac), Some(map), Ok(t)) = (tac, map, tanks.single()) else { return };
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let red = Color::srgb(1.0, 0.35, 0.25);
    for mn in intel.mines.iter().filter(|mn| mn.seen && !mn.dead) {
        let g = Vec3::new(mn.at.x, ground_y(&map, mn.at) + 0.3, mn.at.y);
        gizmos.line(g + Vec3::new(-1.0, 0.0, -1.0), g + Vec3::new(1.0, 0.0, 1.0), red);
        gizmos.line(g + Vec3::new(-1.0, 0.0, 1.0), g + Vec3::new(1.0, 0.0, -1.0), red);
        gizmos.circle(Isometry3d::new(g, flat), 1.8, red);
    }
    let Some(mut marks) = marks else { return };
    let explored = |p: Vec2| fog.as_ref().is_none_or(|f| f.explored(p));
    for p in tac.trail.iter().step_by(2).map(|p| Vec2::new(p[0], p[1])).filter(|&p| explored(p)) {
        marks.next.push(MiniMark::Dot { at: p, r: 0.8, col: Color::srgba(0.75, 0.9, 0.59, 0.8) });
    }
    let (o_hint, c_hint) = (run.cat.r("world.overlook_hint") as f32, run.cat.r("world.cache_hint") as f32);
    for (oi, o) in tac.overlooks.iter().enumerate() {
        let p = Vec2::new(o.x, o.z);
        if !intel.used.get(oi).copied().unwrap_or(true) && (explored(p) || p.distance(t.pos) < o_hint) {
            marks.next.push(MiniMark::Tri { at: p, col: Color::srgb(0.75, 0.91, 1.0) });
        }
    }
    let gold = Color::srgb(1.0, 0.88, 0.54);
    for c in intel.caches.iter().filter(|c| !c.taken && (c.found || c.at.distance(t.pos) < c_hint)) {
        marks.next.push(if c.found { MiniMark::Diamond { at: c.at, col: gold } } else { MiniMark::Tag { at: c.at, text: "?", col: gold } });
    }
    for mn in intel.mines.iter().filter(|mn| mn.seen && !mn.dead) {
        marks.next.push(MiniMark::Cross { at: mn.at, col: Color::srgb(1.0, 0.35, 0.25) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hour_is_read_from_the_tanks_nose() {
        let o = Vec2::ZERO;
        assert_eq!(clock_to(o, 0.0, Vec2::new(0.0, 10.0)), 12, "ahead");
        assert_eq!(clock_to(o, 0.0, Vec2::new(0.0, -10.0)), 6, "behind");
        let right = clock_to(o, 0.0, Vec2::new(10.0, 0.0));
        let left = clock_to(o, 0.0, Vec2::new(-10.0, 0.0));
        assert_eq!((right + left) % 12, 0, "3 and 9: {right} {left}");
        assert_eq!(clock_to(o, std::f32::consts::FRAC_PI_2, Vec2::new(10.0, 0.0)), 12, "turned toward it");
    }

    #[test]
    fn a_camp_is_heard_farther_than_a_patrol_and_a_scout_hears_farther() {
        assert_eq!(hear_range(75.0, 1.35, true, false), 75.0);
        assert_eq!(hear_range(75.0, 1.35, false, false), 56.25);
        assert!((hear_range(75.0, 1.35, true, true) - 101.25).abs() < 1e-3);
        assert_eq!(sound_of(true), "voci e un generatore");
        // an ambush: a scout only, at 0.45 of the reach
        assert_eq!(hear_ambush(75.0, 1.35, false), 0.0);
        assert!((hear_ambush(75.0, 1.35, true) - 75.0 * 0.45 * 1.35).abs() < 1e-3);
    }

    #[test]
    fn a_building_covers_its_footprint_and_the_map_edge_cuts_it() {
        let b = Building { x0: 8, z0: 2, w: 4, d: 3, g: 0, floors: 1, door: [8, 2] };
        let m = building_mask(10, &[b]);
        assert_eq!(m.iter().filter(|&&c| c == 1).count(), 2 * 3, "x 8..10, z 2..5");
        assert_eq!(m[8 + 10 * 2], 1);
        assert_eq!(m[7 + 10 * 2], 0);
        let t = cell_mask(4, &[[1, 2], [-1, 0], [3, 4]]);
        assert_eq!(t.iter().filter(|&&c| c == 1).count(), 1, "only the cell on the map");
        assert_eq!(t[1 + 4 * 2], 1);
    }

    #[test]
    fn an_overlook_explores_a_round_of_cells_and_the_mines_take_their_weight() {
        let cells = cells_within(50, 2.0, Vec2::new(50.0, 50.0), 10.0);
        assert!((70..=82).contains(&cells.len()), "about pi 5 squared: {}", cells.len());
        assert!(cells.contains(&(25 + 50 * 25)));
        assert!(cells_within(50, 2.0, Vec2::ZERO, 3.0).iter().all(|&i| i < 50 * 2 + 2));
        assert!(mine_trigger(true, true) > 2.0);
        assert_eq!(mine_trigger(false, true), 0.0, "a man walks over an anti-tank mine");
        assert_eq!(mine_trigger(false, false), 1.2);
    }
}
